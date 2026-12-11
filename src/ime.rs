//! Linux 输入法命令适配层（FIX-9）。
//!
//! 只调用桌面已有命令，不链接输入法库或 D-Bus crate。事件循环通过后台线程
//! 调用本模块，命令探测和 IPC 不占用 TUI 事件循环。

use crate::config::{ImeConfig, ImeProbe};

/// M51-1：IME 强制切换暂停标志（桌面输入法状态是全局的）。rvifm 打开外部
/// 终端窗口或失去焦点时置位，避免周期探测把别的程序（vim 等）的中文输入法
/// 瞬间切回英文；回到 rvifm 并收到按键/FocusGained 时清除。
static IME_SUSPENDED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// IME-FOCUS-1：本会话是否收到过终端焦点事件。tmux / byobu 默认不转发焦点
/// 事件时保持 false，此时“最后一次按键”不能证明窗口现在仍有焦点，焦点判定
/// 只能交给 X11 活动窗口比对或视为未知。
static FOCUS_EVENTS_SEEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// IME-FOCUS-1：最近一次焦点事件的结论；仅在 `FOCUS_EVENTS_SEEN` 为真时有意义。
static FOCUS_FOCUSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// IME-FOCUS-1：收到 FocusGained（终端支持并转发了焦点事件）。
pub fn note_focus_gained() {
    FOCUS_EVENTS_SEEN.store(true, std::sync::atomic::Ordering::Relaxed);
    FOCUS_FOCUSED.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// IME-FOCUS-1：收到 FocusLost。
pub fn note_focus_lost() {
    FOCUS_EVENTS_SEEN.store(true, std::sync::atomic::Ordering::Relaxed);
    FOCUS_FOCUSED.store(false, std::sync::atomic::Ordering::Relaxed);
}

/// IME-FOCUS-1：收到按键/鼠标。焦点事件可用时视为已回到 rvifm；从未收到
/// 焦点事件时（tmux 未开 focus-events）不能据此断定焦点状态。
pub fn note_user_input() {
    if FOCUS_EVENTS_SEEN.load(std::sync::atomic::Ordering::Relaxed) {
        FOCUS_FOCUSED.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// FOCUS-2：降级时清掉已收到的焦点事件证据，内部状态不再保留「focused 已启用」。
pub fn clear_focus_events() {
    FOCUS_EVENTS_SEEN.store(false, std::sync::atomic::Ordering::Relaxed);
    FOCUS_FOCUSED.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// IME-FOCUS-1：终端焦点事件结论。`None` 表示本会话从未收到焦点事件
/// （事件通道不可信），`Some(true/false)` 表示明确聚焦/失焦。
/// FOCUS-2：tmux focus-events 关闭 / 查询失败或在 screen 内导致降级后，
/// 即使事件通道曾收到事件也按「未知」处理，回退到不依赖焦点事件的探测。
pub fn focus_event_snapshot() -> Option<bool> {
    if !crate::focus::focus_events_trusted(crate::focus::focus_probe_status()) {
        return None;
    }
    FOCUS_EVENTS_SEEN
        .load(std::sync::atomic::Ordering::Relaxed)
        .then(|| FOCUS_FOCUSED.load(std::sync::atomic::Ordering::Relaxed))
}

/// M78-2：`RVIFM_IME_TRACE=1` 时输出状态迁移，便于定位偶发无法切中文。
pub(crate) fn trace(message: impl AsRef<str>) {
    if std::env::var_os("RVIFM_IME_TRACE").is_some() {
        eprintln!("[ime] {}", message.as_ref());
    }
}

pub fn suspend_ime() {
    trace("suspend");
    IME_SUSPENDED.store(true, std::sync::atomic::Ordering::Relaxed);
}

pub fn resume_ime() {
    trace("resume");
    IME_SUSPENDED.store(false, std::sync::atomic::Ordering::Relaxed);
}

pub fn ime_suspended() -> bool {
    IME_SUSPENDED.load(std::sync::atomic::Ordering::Relaxed)
}

/// M51-1：是否允许强制切英文的纯判定（便于测试隔离全局标志）。
/// 只有 Linux 的 IME 实现和 Linux 测试会调用——其它平台不编译（否则是
/// dead_code，`-D warnings` 下 clippy 在 Windows / macOS 上失败）。
#[cfg(target_os = "linux")]
fn ime_force_allowed(suspended: bool, enabled: bool, linux: bool) -> bool {
    !suspended && enabled && linux
}
#[cfg(target_os = "linux")]
use std::process::Command;
#[cfg(target_os = "linux")]
use std::sync::mpsc::{self, Sender};
#[cfg(target_os = "linux")]
use std::thread::JoinHandle;

#[cfg(target_os = "linux")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CommandResult {
    pub success: bool,
    pub stdout: Vec<u8>,
}

#[cfg(target_os = "linux")]
pub(crate) trait CommandRunner {
    fn run(&self, program: &str, args: &[&str]) -> Result<CommandResult, ()>;
}

#[cfg(target_os = "linux")]
pub(crate) struct SystemRunner;

#[cfg(target_os = "linux")]
impl CommandRunner for SystemRunner {
    fn run(&self, program: &str, args: &[&str]) -> Result<CommandResult, ()> {
        let output = Command::new(program).args(args).output().map_err(|_| ())?;
        Ok(CommandResult {
            success: output.status.success(),
            stdout: output.stdout,
        })
    }
}

#[cfg(target_os = "linux")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Backend {
    Fcitx5,
    Fcitx,
    Ibus,
}

#[cfg(target_os = "linux")]
#[derive(Debug, Clone, PartialEq, Eq)]
enum SavedState {
    FcitxActive,
    IbusEngine(String),
}

#[cfg(target_os = "linux")]
pub(crate) struct ImeManager<R> {
    runner: R,
    config: ImeConfig,
    backend: Option<Backend>,
    saved: Option<SavedState>,
    /// M47-6：防御性激活的节流窗口（避免每次 Esc 都探测/切换）。
    last_force: Option<std::time::Instant>,
    /// FOCUS-IME-1：是否运行在 tmux / screen 内（焦点事件不足以证明 OS 焦点）。
    mux: bool,
    /// FOCUS-IME-2：是否在 tmux 内（决定 X11 比对时如何定位客户端进程）。
    tmux: bool,
    /// FOCUS-IME-2：mux 内 X11 佐证不可用时记住结果，避免每秒重复 spawn。
    x11_unavailable: bool,
}

#[cfg(target_os = "linux")]
impl<R: CommandRunner> ImeManager<R> {
    pub(crate) fn new(runner: R, config: ImeConfig) -> Self {
        Self {
            runner,
            config,
            backend: None,
            saved: None,
            last_force: None,
            mux: crate::focus::in_tmux() || crate::focus::in_screen(),
            tmux: crate::focus::in_tmux(),
            x11_unavailable: false,
        }
    }

    /// FOCUS-IME-2：测试注入复用器环境（不修改宿主 `TMUX` / `STY`）。
    #[cfg(test)]
    pub(crate) fn with_mux(mut self, mux: bool, tmux: bool) -> Self {
        self.mux = mux;
        self.tmux = tmux;
        self
    }

    /// 离开可编辑模式时切到英文；重复调用不会覆盖首次保存的状态。
    pub(crate) fn enter_normal(&mut self) {
        if !self.config.enabled || self.saved.is_some() {
            return;
        }
        if !cfg!(target_os = "linux") {
            return;
        }

        if self.try_fcitx(Backend::Fcitx5, "fcitx5-remote")
            || self.try_fcitx(Backend::Fcitx, "fcitx-remote")
        {
            return;
        }
        self.try_ibus();
    }

    /// M47-6：防御性切英文——从其它窗口/应用切回、Normal 模式 Esc 时调用。
    /// 与 `enter_normal` 不同：不保存/覆盖原状态（否则会破坏进入文本输入模式
    /// 后的恢复语义），仅在检测到非英文时发一次切换命令。节流避免连按 Esc
    /// 反复探测/IPC。
    pub(crate) fn force_english(&mut self) {
        // M51-1：外部窗口拥有焦点/会话期间不得干扰全局输入法状态。
        if !ime_force_allowed(
            ime_suspended(),
            self.config.enabled,
            cfg!(target_os = "linux"),
        ) {
            return;
        }
        // M78-2：首次强制前保存用户当前输入法，否则恢复时无从得知中文状态。
        if self.saved.is_none() {
            self.enter_normal();
        }
        const FORCE_THROTTLE: std::time::Duration = std::time::Duration::from_millis(250);
        let now = std::time::Instant::now();
        if self
            .last_force
            .is_some_and(|at| now.duration_since(at) < FORCE_THROTTLE)
        {
            return;
        }
        self.last_force = Some(now);

        for (backend, program) in [
            (Backend::Fcitx5, "fcitx5-remote"),
            (Backend::Fcitx, "fcitx-remote"),
        ] {
            let Ok(result) = self.runner.run(program, &[]) else {
                continue;
            };
            if !result.success {
                continue;
            }
            let Some(status @ (1 | 2)) = parse_fcitx_status(&result.stdout) else {
                continue;
            };
            if self.backend.is_none() {
                self.backend = Some(backend);
            }
            if status == 2 && self.runner.run(program, &["-c"]).is_ok_and(|r| r.success) {
                // 不写 saved：外部窗口切回时用户并未经过 rvifm 的可编辑模式。
            }
            return;
        }

        let Ok(current) = self.runner.run("ibus", &["engine"]) else {
            return;
        };
        if !current.success {
            return;
        }
        let engine = String::from_utf8_lossy(&current.stdout).trim().to_owned();
        if self.backend.is_none() {
            self.backend = Some(Backend::Ibus);
        }
        if engine.is_empty() || engine == self.config.ibus_english_engine {
            return;
        }
        let _ = self
            .runner
            .run("ibus", &["engine", &self.config.ibus_english_engine]);
    }

    /// IME-FOCUS-2：周期探测入口。`off` 不探测；`always` 与旧行为一致；
    /// `focused` 先确认当前确实是非英文，再做焦点判定——焦点未知时才执行
    /// X11 活动窗口比对（不每秒拉起进程），确认聚焦才真正切换。
    pub(crate) fn probe_english(&mut self) {
        if !ime_force_allowed(
            ime_suspended(),
            self.config.enabled,
            cfg!(target_os = "linux"),
        ) {
            return;
        }
        match self.config.probe {
            ImeProbe::Off => {}
            ImeProbe::Always => self.force_english(),
            ImeProbe::Focused => {
                if !self.needs_english() {
                    return;
                }
                let events = focus_event_snapshot();
                // FOCUS-IME-1：原生终端仅在焦点未知时查 X11；复用器内焦点事件
                // 只代表 pane 焦点，即使事件称聚焦也要查 X11 做 OS 级佐证。
                // X11 一旦判定不可用，本进程不再重复拉起 xprop / tmux。
                let x11 = if !self.x11_unavailable && (events.is_none() || self.mux) {
                    let result = x11_focus_match(&self.runner, self.tmux);
                    if self.mux && result.is_none() {
                        self.x11_unavailable = true;
                    }
                    result
                } else {
                    None
                };
                if crate::app::ime_focus_verdict_for(events, x11, self.mux)
                    == crate::app::ImeFocus::Focused
                {
                    self.force_english();
                }
            }
        }
    }

    /// IME-FOCUS-1：只读判断当前输入法是否处于非英文（不发切换命令）。
    fn needs_english(&mut self) -> bool {
        for (backend, program) in [
            (Backend::Fcitx5, "fcitx5-remote"),
            (Backend::Fcitx, "fcitx-remote"),
        ] {
            let Ok(result) = self.runner.run(program, &[]) else {
                continue;
            };
            if !result.success {
                continue;
            }
            let Some(status) = parse_fcitx_status(&result.stdout) else {
                continue;
            };
            if status == 0 {
                continue;
            }
            if self.backend.is_none() {
                self.backend = Some(backend);
            }
            return status == 2;
        }
        let Ok(current) = self.runner.run("ibus", &["engine"]) else {
            return false;
        };
        if !current.success {
            return false;
        }
        let engine = String::from_utf8_lossy(&current.stdout).trim().to_owned();
        if self.backend.is_none() {
            self.backend = Some(Backend::Ibus);
        }
        !(engine.is_empty() || engine == self.config.ibus_english_engine)
    }

    /// 重新进入可编辑模式时恢复进入 Normal 前捕获的状态。
    pub(crate) fn enter_editable(&mut self) {
        let Some(saved) = self.saved.as_ref() else {
            return;
        };
        let result = match (self.backend, saved) {
            (Some(Backend::Fcitx5), SavedState::FcitxActive) => {
                self.runner.run("fcitx5-remote", &["-o"])
            }
            (Some(Backend::Fcitx), SavedState::FcitxActive) => {
                self.runner.run("fcitx-remote", &["-o"])
            }
            (Some(Backend::Ibus), SavedState::IbusEngine(engine)) => {
                self.runner.run("ibus", &["engine", engine])
            }
            _ => return,
        };
        if result.is_ok_and(|r| r.success) {
            self.saved = None;
        }
    }

    fn try_fcitx(&mut self, backend: Backend, program: &str) -> bool {
        let Ok(result) = self.runner.run(program, &[]) else {
            return false;
        };
        if !result.success {
            return false;
        }
        let Some(status @ (1 | 2)) = parse_fcitx_status(&result.stdout) else {
            // `0` 表示守护进程没有连接到当前会话，不应阻止后端回退。
            return false;
        };
        self.backend = Some(backend);
        if status == 2 && self.runner.run(program, &["-c"]).is_ok_and(|r| r.success) {
            self.saved = Some(SavedState::FcitxActive);
        }
        // 找到可用 Fcitx 后，不再向其他后端发命令；状态为 inactive 时无须切换。
        true
    }

    fn try_ibus(&mut self) {
        let Ok(current) = self.runner.run("ibus", &["engine"]) else {
            return;
        };
        if !current.success {
            return;
        }
        let engine = String::from_utf8_lossy(&current.stdout).trim().to_owned();
        if engine.is_empty() || engine == self.config.ibus_english_engine {
            if self.backend.is_none() {
                self.backend = Some(Backend::Ibus);
            }
            return;
        }
        if self
            .runner
            .run("ibus", &["engine", &self.config.ibus_english_engine])
            .is_ok_and(|r| r.success)
        {
            if self.backend.is_none() {
                self.backend = Some(Backend::Ibus);
            }
            self.saved = Some(SavedState::IbusEngine(engine));
        }
    }
}

#[cfg(target_os = "linux")]
fn parse_fcitx_status(stdout: &[u8]) -> Option<u8> {
    String::from_utf8_lossy(stdout).trim().parse().ok()
}

/// IME-FOCUS-1：X11 活动窗口是否就是 rvifm 所在终端。
/// 依赖可选的 `xprop`；不可用时返回 `None`（视为焦点未知）。
/// tmux 内通过 `#{client_pid}` 定位客户端，再沿父进程链比对窗口 PID。
#[cfg(target_os = "linux")]
fn x11_focus_match<R: CommandRunner>(runner: &R, tmux: bool) -> Option<bool> {
    let active = active_window_pid(runner)?;
    let client = client_pid(runner, tmux)?;
    Some(pid_ancestors(client).contains(&active))
}

#[cfg(target_os = "linux")]
fn active_window_pid<R: CommandRunner>(runner: &R) -> Option<u32> {
    let root = runner.run("xprop", &["-root", "_NET_ACTIVE_WINDOW"]).ok()?;
    if !root.success {
        return None;
    }
    let window = parse_active_window(&root.stdout)?;
    let info = runner.run("xprop", &["-id", &window, "_NET_WM_PID"]).ok()?;
    if !info.success {
        return None;
    }
    parse_wm_pid(&info.stdout)
}

#[cfg(target_os = "linux")]
fn client_pid<R: CommandRunner>(runner: &R, tmux: bool) -> Option<u32> {
    if tmux {
        let out = runner
            .run("tmux", &["display-message", "-p", "#{client_pid}"])
            .ok()?;
        if !out.success {
            return None;
        }
        return String::from_utf8_lossy(&out.stdout).trim().parse().ok();
    }
    Some(std::process::id())
}

#[cfg(target_os = "linux")]
fn parse_active_window(stdout: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(stdout);
    let line = text
        .lines()
        .find(|line| line.contains("_NET_ACTIVE_WINDOW"))?;
    let token = line
        .split_whitespace()
        .find(|token| token.starts_with("0x"))?
        .trim_end_matches(',');
    (token != "0x0").then(|| token.to_owned())
}

#[cfg(target_os = "linux")]
fn parse_wm_pid(stdout: &[u8]) -> Option<u32> {
    let text = String::from_utf8_lossy(stdout);
    let line = text.lines().find(|line| line.contains("_NET_WM_PID"))?;
    line.split_whitespace().last()?.parse().ok()
}

/// 从 `/proc/<pid>/stat` 解析父进程 PID（comm 字段在括号内，可能含空格）。
#[cfg(target_os = "linux")]
fn parse_ppid(stat: &str) -> Option<u32> {
    let rest = stat.rsplit_once(')')?.1;
    let mut fields = rest.split_whitespace();
    let _state = fields.next()?;
    fields.next()?.parse().ok()
}

#[cfg(target_os = "linux")]
fn pid_ancestors(pid: u32) -> Vec<u32> {
    let mut chain = vec![pid];
    let mut current = pid;
    for _ in 0..64 {
        let Ok(stat) = std::fs::read_to_string(format!("/proc/{current}/stat")) else {
            break;
        };
        let Some(ppid) = parse_ppid(&stat) else {
            break;
        };
        if ppid == 0 || chain.contains(&ppid) {
            break;
        }
        chain.push(ppid);
        current = ppid;
    }
    chain
}

#[cfg(target_os = "linux")]
fn detect_backend_name<R: CommandRunner>(runner: &R) -> Option<&'static str> {
    for (program, name) in [("fcitx5-remote", "fcitx5"), ("fcitx-remote", "fcitx")] {
        if let Ok(result) = runner.run(program, &[])
            && result.success
            && parse_fcitx_status(&result.stdout).is_some_and(|status| status != 0)
        {
            return Some(name);
        }
    }
    let result = runner.run("ibus", &["engine"]).ok()?;
    if result.success && !String::from_utf8_lossy(&result.stdout).trim().is_empty() {
        return Some("ibus");
    }
    None
}

/// IME-FOCUS-3：`rvifm doctor` 的 IME 诊断行（只读探测，不切换输入法）。
pub fn doctor_report(config: &ImeConfig) -> Vec<String> {
    let probe = match config.probe {
        ImeProbe::Focused => "focused",
        ImeProbe::Always => "always",
        ImeProbe::Off => "off",
    };
    let mut lines = vec![format!(
        "IME: {}（probe={probe}）",
        if config.enabled {
            "已启用"
        } else {
            "已关闭"
        }
    )];
    #[cfg(target_os = "linux")]
    {
        if config.enabled {
            let runner = SystemRunner;
            lines.push(format!(
                "IME 后端: {}",
                detect_backend_name(&runner).unwrap_or("未探测到（fcitx5 / fcitx / ibus）")
            ));
            let tmux = std::env::var_os("TMUX").is_some();
            let screen = std::env::var_os("STY").is_some();
            lines.push(format!(
                "终端复用: {}",
                if tmux {
                    "tmux"
                } else if screen {
                    "screen"
                } else {
                    "无"
                }
            ));
            // FOCUS-IME-2：让用户能确认当前生效的焦点策略——复用器内焦点事件
            // 只作提示，必须有 X11 活动窗口佐证才后台切英文。
            lines.push(format!(
                "焦点判定策略: {}",
                if tmux || screen {
                    "复用器内：焦点事件仅作提示，需 X11 活动窗口佐证；不可判定时不做后台强制"
                } else {
                    "原生终端：焦点事件优先"
                }
            ));
            lines.push("焦点事件: 诊断进程未收到（TUI 会话内依赖终端是否转发焦点事件）".to_owned());
            lines.push(format!(
                "X11 活动窗口: {}",
                match x11_focus_match(&runner, tmux) {
                    Some(true) => "与 rvifm 所在终端匹配",
                    Some(false) => "不是 rvifm 所在终端",
                    None => "不可判定（xprop 缺失 / Wayland / 定位不到终端）",
                }
            ));
            // doctor 是用户显式触发的诊断，允许做一次只读查询（同样带 200ms 上限）。
            let focus_state = if tmux {
                Some(crate::focus::tmux_focus_events())
            } else {
                None
            };
            if let Some(state) = focus_state {
                lines.push(format!(
                    "tmux focus-events: {}",
                    match state {
                        crate::focus::FocusState::On => "on",
                        crate::focus::FocusState::Off => "off",
                        crate::focus::FocusState::Unknown => "未知（命令不可用 / 超时）",
                    }
                ));
                if state != crate::focus::FocusState::On {
                    let reason = if state == crate::focus::FocusState::Off {
                        crate::focus::DegradeReason::TmuxOff
                    } else {
                        crate::focus::DegradeReason::TmuxUnknown
                    };
                    lines.push(crate::focus::hint_for(reason).to_owned());
                }
            } else if screen {
                lines.push(crate::focus::hint_for(crate::focus::DegradeReason::Screen).to_owned());
            }
            lines.push(format!(
                "focused 探测状态（诊断进程推断）: {}",
                match config.probe {
                    ImeProbe::Focused if screen => "已降级（screen 焦点报告需自行配置）",
                    ImeProbe::Focused
                        if focus_state.is_some_and(|s| s != crate::focus::FocusState::On) =>
                    {
                        "已降级（tmux focus-events 未开启或不可查询）"
                    }
                    ImeProbe::Focused => "启用（复用器内需 X11 佐证）",
                    ImeProbe::Always => "未使用（probe=always）",
                    ImeProbe::Off => "未使用（probe=off）",
                }
            ));
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        lines.push("IME 后端: 当前平台不启用输入法强制（Windows / macOS 为空操作）".to_owned());
    }
    lines
}

#[cfg(target_os = "linux")]
enum WorkerCommand {
    EnterNormal,
    EnterEditable,
    /// M47-6：防御性切英文（不覆盖已保存状态）。
    ForceEnglish,
    /// IME-FOCUS-2：周期探测（受 `[ime] probe` 与焦点判定约束）。
    ProbeEnglish,
    Shutdown,
}

/// 将可能阻塞的输入法命令放在专用线程执行，避免停顿 TUI 事件循环。
pub(crate) struct ImeWorker {
    #[cfg(target_os = "linux")]
    tx: Option<Sender<WorkerCommand>>,
    #[cfg(target_os = "linux")]
    thread: Option<JoinHandle<()>>,
}

impl ImeWorker {
    pub(crate) fn start(config: ImeConfig) -> Self {
        #[cfg(target_os = "linux")]
        if config.enabled {
            let (tx, rx) = mpsc::channel();
            let thread = std::thread::spawn(move || {
                let mut manager = ImeManager::new(SystemRunner, config);
                while let Ok(command) = rx.recv() {
                    match command {
                        WorkerCommand::EnterNormal => manager.enter_normal(),
                        WorkerCommand::EnterEditable => manager.enter_editable(),
                        WorkerCommand::ForceEnglish => manager.force_english(),
                        WorkerCommand::ProbeEnglish => manager.probe_english(),
                        WorkerCommand::Shutdown => {
                            manager.enter_editable();
                            break;
                        }
                    }
                }
            });
            let _ = tx.send(WorkerCommand::EnterNormal);
            return Self {
                tx: Some(tx),
                thread: Some(thread),
            };
        }

        #[cfg(not(target_os = "linux"))]
        let _ = config;

        Self {
            #[cfg(target_os = "linux")]
            tx: None,
            #[cfg(target_os = "linux")]
            thread: None,
        }
    }

    pub(crate) fn enter_normal(&self) {
        #[cfg(target_os = "linux")]
        if let Some(tx) = &self.tx {
            let _ = tx.send(WorkerCommand::EnterNormal);
        }
    }

    pub(crate) fn enter_editable(&self) {
        #[cfg(target_os = "linux")]
        if let Some(tx) = &self.tx {
            let _ = tx.send(WorkerCommand::EnterEditable);
        }
    }

    /// M47-6：请求防御性切英文（Normal 模式 Esc / 终端 FocusGained）。
    pub(crate) fn force_english(&self) {
        #[cfg(target_os = "linux")]
        if let Some(tx) = &self.tx {
            let _ = tx.send(WorkerCommand::ForceEnglish);
        }
    }

    /// IME-FOCUS-2：请求一次周期探测（策略与焦点判定在 worker 内完成）。
    pub(crate) fn probe_english(&self) {
        #[cfg(target_os = "linux")]
        if let Some(tx) = &self.tx {
            let _ = tx.send(WorkerCommand::ProbeEnglish);
        }
    }
}

impl Drop for ImeWorker {
    fn drop(&mut self) {
        #[cfg(target_os = "linux")]
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(WorkerCommand::Shutdown);
        }
        #[cfg(target_os = "linux")]
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
#[cfg(target_os = "linux")]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::VecDeque;

    struct FakeRunner {
        results: RefCell<VecDeque<Result<CommandResult, ()>>>,
        calls: RefCell<Vec<(String, Vec<String>)>>,
    }

    impl FakeRunner {
        fn new(results: impl IntoIterator<Item = Result<CommandResult, ()>>) -> Self {
            Self {
                results: RefCell::new(results.into_iter().collect()),
                calls: RefCell::new(Vec::new()),
            }
        }
    }

    impl CommandRunner for FakeRunner {
        fn run(&self, program: &str, args: &[&str]) -> Result<CommandResult, ()> {
            self.calls.borrow_mut().push((
                program.to_owned(),
                args.iter().map(|s| (*s).to_owned()).collect(),
            ));
            self.results.borrow_mut().pop_front().unwrap_or(Err(()))
        }
    }

    fn ok(stdout: &str) -> Result<CommandResult, ()> {
        Ok(CommandResult {
            success: true,
            stdout: stdout.as_bytes().to_vec(),
        })
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn fcitx_active_state_is_deactivated_and_restored_once() {
        let runner = FakeRunner::new([ok("2\n"), ok(""), ok("")]);
        let mut manager = ImeManager::new(runner, ImeConfig::default());
        manager.enter_normal();
        manager.enter_normal();
        manager.enter_editable();
        manager.enter_editable();
        let calls = manager.runner.calls.borrow();
        assert_eq!(calls[0], ("fcitx5-remote".into(), vec![]));
        assert_eq!(calls[1], ("fcitx5-remote".into(), vec!["-c".into()]));
        assert_eq!(calls[2], ("fcitx5-remote".into(), vec!["-o".into()]));
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn ibus_engine_is_saved_switched_and_restored() {
        let runner = FakeRunner::new([Err(()), Err(()), ok("rime\n"), ok(""), ok("")]);
        let mut manager = ImeManager::new(runner, ImeConfig::default());
        manager.enter_normal();
        manager.enter_editable();
        let calls = manager.runner.calls.borrow();
        assert_eq!(calls[2], ("ibus".into(), vec!["engine".into()]));
        assert_eq!(
            calls[3],
            ("ibus".into(), vec!["engine".into(), "xkb:us::eng".into()])
        );
        assert_eq!(
            calls[4],
            ("ibus".into(), vec!["engine".into(), "rime".into()])
        );
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn unavailable_fcitx_daemons_fall_back_to_ibus() {
        let runner = FakeRunner::new([ok("0\n"), Err(()), ok("rime\n"), ok(""), ok("")]);
        let mut manager = ImeManager::new(runner, ImeConfig::default());
        manager.enter_normal();
        manager.enter_editable();
        let calls = manager.runner.calls.borrow();
        assert_eq!(calls[0].0, "fcitx5-remote");
        assert_eq!(calls[1].0, "fcitx-remote");
        assert_eq!(calls[2], ("ibus".into(), vec!["engine".into()]));
        assert_eq!(calls[3].0, "ibus");
        assert_eq!(
            calls[4],
            ("ibus".into(), vec!["engine".into(), "rime".into()])
        );
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn inactive_fcitx_state_is_not_activated_on_return_to_editable() {
        let runner = FakeRunner::new([ok("1\n")]);
        let mut manager = ImeManager::new(runner, ImeConfig::default());
        manager.enter_normal();
        manager.enter_editable();
        let calls = manager.runner.calls.borrow();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0], ("fcitx5-remote".into(), vec![]));
    }

    #[test]
    fn disabled_configuration_does_not_spawn_commands() {
        let runner = FakeRunner::new([]);
        let mut manager = ImeManager::new(
            runner,
            ImeConfig {
                enabled: false,
                ..ImeConfig::default()
            },
        );
        manager.enter_normal();
        manager.force_english();
        assert!(manager.runner.calls.borrow().is_empty());
    }

    #[test]
    fn m476_force_english_does_not_overwrite_saved_state() {
        // enter_normal 保存了中文态；随后 Esc/切回触发 force_english 时不得覆盖它，
        // 回到可编辑模式仍须恢复（-o）。
        let runner = FakeRunner::new([ok("2\n"), ok(""), ok("1\n"), ok("")]);
        let mut manager = ImeManager::new(runner, ImeConfig::default());
        manager.enter_normal();
        manager.force_english();
        manager.enter_editable();
        let calls = manager.runner.calls.borrow();
        assert_eq!(calls[1], ("fcitx5-remote".into(), vec!["-c".into()]));
        assert_eq!(calls[2], ("fcitx5-remote".into(), vec![]));
        assert_eq!(calls[3], ("fcitx5-remote".into(), vec!["-o".into()]));
    }

    #[test]
    fn m511_force_english_disallowed_while_suspended() {
        assert!(!ime_force_allowed(true, true, true), "暂停时不强制");
        assert!(ime_force_allowed(false, true, true), "恢复后允许");
        assert!(!ime_force_allowed(false, false, true), "配置关闭时不强制");
        assert!(!ime_force_allowed(false, true, false), "非 Linux 不强制");
    }

    #[test]
    fn cmdext1_command_force_english_keeps_saved_state_for_restore() {
        // CMD-EXT-1：进入命令模式只发幂等 force_english（不覆盖 saved），
        // 退出后 saved 仍可恢复进入前的中文状态。
        let runner = FakeRunner::new([
            ok("2\n"), // enter_normal：保存激活态 + 切英文
            ok(""),    // force_english：查询
            ok("1\n"), // force_english：已英文，不再切换
            ok(""),    // enter_editable：恢复
        ]);
        let mut manager = ImeManager::new(runner, ImeConfig::default());
        manager.enter_normal();
        manager.force_english();
        manager.enter_editable();
        let calls = manager.runner.calls.borrow();
        assert_eq!(calls[1], ("fcitx5-remote".into(), vec!["-c".into()]));
        assert!(
            calls
                .iter()
                .any(|(p, a)| p == "fcitx5-remote" && a.is_empty())
        );
        assert_eq!(
            calls.last().unwrap(),
            &("fcitx5-remote".into(), vec!["-o".into()])
        );
    }

    #[test]
    fn imefocus1_parsers_handle_xprop_and_proc_stat() {
        assert_eq!(
            parse_active_window(b"_NET_ACTIVE_WINDOW(WINDOW): window id # 0x3600007, 0x0\n"),
            Some("0x3600007".to_owned())
        );
        assert_eq!(
            parse_active_window(b"_NET_ACTIVE_WINDOW(WINDOW): window id # 0x0\n"),
            None
        );
        assert_eq!(
            parse_wm_pid(b"_NET_WM_PID(CARDINAL) = 12345\n"),
            Some(12345)
        );
        assert_eq!(parse_wm_pid(b"_NET_WM_PID:  not found.\n"), None);
        // comm 字段在括号内且可能含空格：stat 形如 `pid (comm) state ppid ...`。
        assert_eq!(parse_ppid("42 (weird ) name) S 7 42 42"), Some(7));
        assert_eq!(parse_ppid("broken"), None);
    }

    #[test]
    fn imefocus1_probe_does_not_query_x11_when_ime_already_english() {
        let runner = FakeRunner::new([ok("1\n")]);
        let mut manager = ImeManager::new(runner, ImeConfig::default());
        manager.probe_english();
        let calls = manager.runner.calls.borrow();
        assert_eq!(calls.len(), 1, "已英文时不做焦点/X11 查询: {calls:?}");
        assert_eq!(calls[0], ("fcitx5-remote".into(), vec![]));
    }

    #[test]
    fn imefocus2_focused_probe_skips_switch_when_focus_unknown() {
        // fcitx 状态 2（非英文）→ 焦点未知（无焦点事件 + xprop 缺失）→ 不切换。
        let runner = FakeRunner::new([ok("2\n"), Err(())]);
        let mut manager = ImeManager::new(runner, ImeConfig::default());
        manager.probe_english();
        let calls = manager.runner.calls.borrow();
        assert_eq!(calls.len(), 2, "只探测 IME + xprop，不发切换: {calls:?}");
        assert_eq!(calls[0].0, "fcitx5-remote");
        assert_eq!(calls[1].0, "xprop");
    }

    #[test]
    fn imefocus2_off_probe_is_noop() {
        let runner = FakeRunner::new([]);
        let mut manager = ImeManager::new(
            runner,
            ImeConfig {
                probe: ImeProbe::Off,
                ..ImeConfig::default()
            },
        );
        manager.probe_english();
        assert!(manager.runner.calls.borrow().is_empty());
    }

    #[test]
    fn imefocus2_always_probe_forces_like_before() {
        let runner = FakeRunner::new([ok("2\n"), ok("")]);
        let mut manager = ImeManager::new(
            runner,
            ImeConfig {
                probe: ImeProbe::Always,
                ..ImeConfig::default()
            },
        );
        manager.probe_english();
        let calls = manager.runner.calls.borrow();
        assert_eq!(calls[0], ("fcitx5-remote".into(), vec![]));
        assert_eq!(calls[1], ("fcitx5-remote".into(), vec!["-c".into()]));
    }

    #[test]
    fn m476_force_english_switches_ibus_and_throttles() {
        let runner = FakeRunner::new([Err(()), Err(()), ok("rime\n"), ok("")]);
        let mut manager = ImeManager::new(runner, ImeConfig::default());
        manager.force_english();
        manager.force_english(); // 节流窗口内直接返回
        let calls = manager.runner.calls.borrow();
        // M78-2：首次 force 前先 enter_normal 保存状态（3 次探测），随后 4 次切换。
        assert_eq!(calls.len(), 7, "第二次调用被节流: {calls:?}");
        assert_eq!(
            calls[3],
            ("ibus".into(), vec!["engine".into(), "xkb:us::eng".into()])
        );
    }

    #[test]
    fn imefocus3_mux_no_force_when_x11_unavailable_and_no_respawn() {
        // fcitx 非英文 + X11 佐证不可用：连续两轮探测都不得全局切英文，
        // 且 X11 不可用只探测一次，避免每秒拉起失败的 xprop。
        let runner = FakeRunner::new([ok("2\n"), Err(()), ok("2\n")]);
        let mut manager = ImeManager::new(runner, ImeConfig::default()).with_mux(true, false);
        manager.probe_english();
        manager.probe_english();
        let calls = manager.runner.calls.borrow();
        assert!(
            !calls
                .iter()
                .any(|(p, a)| p == "fcitx5-remote" && a == &vec!["-c".to_owned()]),
            "X11 不可判定时不得强制切英文: {calls:?}"
        );
        assert_eq!(
            calls.iter().filter(|(p, _)| p == "xprop").count(),
            1,
            "X11 不可用后不得每秒重复 spawn: {calls:?}"
        );
    }

    #[test]
    fn imefocus3_mux_x11_mismatch_suppresses_force() {
        // 活动窗口 PID 不在 rvifm 所在进程祖先链里 → 明确失焦：即使 IME 非英文也不切。
        let runner = FakeRunner::new([
            ok("2\n"),
            ok("_NET_ACTIVE_WINDOW(WINDOW): window id # 0x3600007, 0x0\n"),
            ok("_NET_WM_PID(CARDINAL) = 999999\n"),
        ]);
        let mut manager = ImeManager::new(runner, ImeConfig::default()).with_mux(true, false);
        manager.probe_english();
        let calls = manager.runner.calls.borrow();
        assert!(
            !calls
                .iter()
                .any(|(p, a)| p == "fcitx5-remote" && a == &vec!["-c".to_owned()]),
            "X11 明确不匹配时不得强制切英文: {calls:?}"
        );
    }
}
