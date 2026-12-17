//! tmux / screen 焦点事件检测层（FOCUS-1）。
//!
//! 只做只读探测：tmux 的 `focus-events` 是服务器级选项、默认 off，未开启时
//! tmux 不转发焦点事件（`\e[O` / `\e[I`），下游的 `probe=focused` 因此拿不到
//! 焦点结论。本模块不修改 tmux / screen 状态、不执行 `tmux set`、不写任何
//! 配置文件；查询失败一律降级为 [`FocusState::Unknown`]，不报错、不 panic。
//! 不引入新 crate，只用 `std::process::Command`。

use std::{
    ffi::OsString,
    io::{self, Read},
    process::{Child, Command, Stdio},
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU8, Ordering},
    },
    time::{Duration, Instant},
};

use crate::config::ImeProbe;

/// `tmux show-options -gqv focus-events` 的判定结果。
///
/// `Unknown` 同时覆盖「不在 tmux 内」「tmux 不可用 / 超时 / 非零退出码 /
/// 输出无法解析」——下游按无法依赖焦点事件处理。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusState {
    On,
    Off,
    Unknown,
}

/// 查询超时。超过即视为 `Unknown`，并杀掉子进程，避免无响应的 tmux 阻塞启动。
const SHOW_OPTIONS_TIMEOUT: Duration = Duration::from_millis(200);
/// 轮询 `try_wait` 的间隔（10ms × 20 次 = 上限 200ms）。
const POLL_INTERVAL: Duration = Duration::from_millis(10);

/// 环境变量是否「存在且有值」。空值视同未设置（tmux / screen 不会这样设置，
/// 但测试或异常环境里空串不应被当成复用器）。
fn env_present(value: Option<OsString>) -> bool {
    value.is_some_and(|v| !v.is_empty())
}

/// 是否运行在 tmux 内（读取 `$TMUX`）。
pub fn in_tmux() -> bool {
    env_present(std::env::var_os("TMUX"))
}

/// 是否运行在 screen 内（读取 `$STY`）。仅用于提示，不探测 screen 的焦点报告细节。
pub fn in_screen() -> bool {
    env_present(std::env::var_os("STY"))
}

/// 解析 `show-options -gqv focus-events` 的输出。大小写与首尾空白不敏感。
pub fn parse_focus_events(output: &str) -> FocusState {
    match output.trim().to_ascii_lowercase().as_str() {
        "on" | "true" | "yes" | "1" => FocusState::On,
        "off" | "false" | "no" | "0" => FocusState::Off,
        _ => FocusState::Unknown,
    }
}

/// 只读查询 tmux 的 `focus-events`（带 200ms 超时）。
///
/// 仅在启动阶段或首次需要 focused 能力时调用一次，不进热路径。子进程在
/// 后台/启动线程上执行；任何失败都静默返回 [`FocusState::Unknown`]。
pub fn tmux_focus_events() -> FocusState {
    focus_events_with(|| {
        Command::new("tmux")
            .args(["show-options", "-gqv", "focus-events"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
    })
}

/// 可注入子进程的查询实现，便于测试 spawn 失败等分支（不依赖宿主 tmux）。
fn focus_events_with<F>(spawn: F) -> FocusState
where
    F: FnOnce() -> io::Result<Child>,
{
    let Ok(mut child) = spawn() else {
        return FocusState::Unknown;
    };
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    return FocusState::Unknown;
                }
                let mut output = String::new();
                let Ok(true) = child
                    .stdout
                    .take()
                    .map(|mut stdout| stdout.read_to_string(&mut output).map(|_| true))
                    .unwrap_or(Ok(false))
                else {
                    return FocusState::Unknown;
                };
                return parse_focus_events(&output);
            }
            Ok(None) => {
                if started.elapsed() >= SHOW_OPTIONS_TIMEOUT {
                    let _ = child.kill();
                    let _ = child.wait();
                    return FocusState::Unknown;
                }
                std::thread::sleep(POLL_INTERVAL);
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return FocusState::Unknown;
            }
        }
    }
}

/// FLICKER-1：tmux `focus-events` 是否已确认开启（0=未知/查询中，1=开启，2=未开启或查询失败）。
static TMUX_FOCUS_EVENTS_FWD: AtomicU8 = AtomicU8::new(0);

/// 后台一次性探测 tmux `focus-events`（只读查询，不阻塞启动/热路径；非 tmux 跳过）。
pub fn spawn_tmux_focus_events_probe() {
    if !in_tmux() {
        return;
    }
    let _ = std::thread::spawn(|| {
        let code = match tmux_focus_events() {
            FocusState::On => 1,
            _ => 2,
        };
        TMUX_FOCUS_EVENTS_FWD.store(code, Ordering::Relaxed);
    });
}

/// tmux 是否已确认会转发焦点事件（`focus-events on`）。未知/未开启一律 false。
pub fn tmux_focus_events_confirmed_on() -> bool {
    TMUX_FOCUS_EVENTS_FWD.load(Ordering::Relaxed) == 1
}

/// FLICKER-1：是否需要 tmux 周期兜底全量重绘——仅 tmux 且焦点事件未确认开启时。
/// 全量重绘只重置后备缓冲、不物理清屏，故周期兜底也不会闪烁。
pub fn needs_periodic_tmux_repaint(in_tmux: bool, focus_events_confirmed_on: bool) -> bool {
    in_tmux && !focus_events_confirmed_on
}

/// `probe=focused` 的有效状态。进程内最多解析一次（见 [`ensure_focus_probe`]）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusProbeStatus {
    /// 尚未解析（未使用 focused 能力，或启动检测线程尚未执行）。
    Unchecked,
    /// 焦点事件通道可用，focused 探测按 IME-FOCUS-2 正常工作。
    Enabled,
    /// 焦点事件通道不可信：已降级，回退到不依赖焦点事件的探测。
    Degraded,
}

/// 降级原因（只用于 trace / 诊断 / 提示文案选择，不影响探测策略）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DegradeReason {
    TmuxOff,
    TmuxUnknown,
    Screen,
}

const STATUS_UNCHECKED: u8 = 0;
const STATUS_ENABLED: u8 = 1;
const STATUS_DEGRADED: u8 = 2;
static FOCUS_PROBE_STATUS: AtomicU8 = AtomicU8::new(STATUS_UNCHECKED);
static DEGRADE_REASON: AtomicU8 = AtomicU8::new(0);

fn status_code(status: FocusProbeStatus) -> u8 {
    match status {
        FocusProbeStatus::Unchecked => STATUS_UNCHECKED,
        FocusProbeStatus::Enabled => STATUS_ENABLED,
        FocusProbeStatus::Degraded => STATUS_DEGRADED,
    }
}

fn reason_code(reason: DegradeReason) -> u8 {
    match reason {
        DegradeReason::TmuxOff => 1,
        DegradeReason::TmuxUnknown => 2,
        DegradeReason::Screen => 3,
    }
}

pub fn focus_probe_status() -> FocusProbeStatus {
    match FOCUS_PROBE_STATUS.load(Ordering::Relaxed) {
        STATUS_ENABLED => FocusProbeStatus::Enabled,
        STATUS_DEGRADED => FocusProbeStatus::Degraded,
        _ => FocusProbeStatus::Unchecked,
    }
}

/// 内部状态是否与「focused 能力不可用」一致。降级后不得保留「已启用」标记。
pub fn focus_probe_degraded() -> bool {
    focus_probe_status() == FocusProbeStatus::Degraded
}

pub fn focus_degrade_reason() -> Option<DegradeReason> {
    match DEGRADE_REASON.load(Ordering::Relaxed) {
        1 => Some(DegradeReason::TmuxOff),
        2 => Some(DegradeReason::TmuxUnknown),
        3 => Some(DegradeReason::Screen),
        _ => None,
    }
}

/// 纯判定：tmux/screen 环境下何时应降级。tmux 优先于 screen（`$TMUX` 与
/// `$STY` 同时存在时按 tmux 处理）。
pub fn degrade_reason_for(
    in_tmux: bool,
    in_screen: bool,
    state: FocusState,
) -> Option<DegradeReason> {
    if in_tmux {
        match state {
            FocusState::On => None,
            FocusState::Off => Some(DegradeReason::TmuxOff),
            FocusState::Unknown => Some(DegradeReason::TmuxUnknown),
        }
    } else if in_screen {
        Some(DegradeReason::Screen)
    } else {
        None
    }
}

/// 纯判定：在给定环境下 `probe=focused` 的有效状态。
pub fn resolve_focus_status(in_tmux: bool, in_screen: bool, state: FocusState) -> FocusProbeStatus {
    if degrade_reason_for(in_tmux, in_screen, state).is_some() {
        FocusProbeStatus::Degraded
    } else {
        FocusProbeStatus::Enabled
    }
}

/// 焦点事件通道是否可信。降级后 IME 的焦点快照必须按「未知」处理，
/// 使探测回退到 X11 活动窗口比对 / 不做后台强制的默认路径。
pub fn focus_events_trusted(status: FocusProbeStatus) -> bool {
    status != FocusProbeStatus::Degraded
}

/// 一次性解析 focused 能力（只在实际需要 focused 时调用）。CAS 保证并发
/// 调用只执行一次查询；`Off` / `Always` 不查询、不改状态。
pub fn ensure_focus_probe(configured: ImeProbe) -> FocusProbeStatus {
    if configured != ImeProbe::Focused || focus_probe_status() != FocusProbeStatus::Unchecked {
        return focus_probe_status();
    }
    let tmux = in_tmux();
    let screen = in_screen();
    let state = if tmux {
        tmux_focus_events()
    } else {
        FocusState::Unknown
    };
    let reason = degrade_reason_for(tmux, screen, state);
    let resolved = if reason.is_some() {
        FocusProbeStatus::Degraded
    } else {
        FocusProbeStatus::Enabled
    };
    if FOCUS_PROBE_STATUS
        .compare_exchange(
            STATUS_UNCHECKED,
            status_code(resolved),
            Ordering::AcqRel,
            Ordering::Relaxed,
        )
        .is_ok()
        && let Some(reason) = reason
    {
        DEGRADE_REASON.store(reason_code(reason), Ordering::Relaxed);
        crate::ime::trace(format!("focus probe degraded: {reason:?}"));
        // 不再把此前收到的焦点事件当作「focused 已启用」的证据。
        crate::ime::clear_focus_events();
        queue_hint(hint_for(reason));
    }
    focus_probe_status()
}

/// FOCUS-3：降级提示文案。只给出手动配置方法，不暗示有任何一键修复命令。
pub fn hint_for(reason: DegradeReason) -> &'static str {
    match reason {
        DegradeReason::TmuxOff => {
            "tmux focus-events 未开启，focused 探测已降级；请在 ~/.tmux.conf 中加入 set -g focus-events on，重新 attach 后生效"
        }
        DegradeReason::TmuxUnknown => {
            "tmux focus-events 状态未知（查询失败或超时），focused 探测已降级；请在 ~/.tmux.conf 中加入 set -g focus-events on，重新 attach 后生效"
        }
        DegradeReason::Screen => {
            "screen 下 focused 探测已降级；焦点报告需你在 screen 配置中自行启用（rvifm 不自动修改配置）"
        }
    }
}

static HINT_SHOWN: AtomicBool = AtomicBool::new(false);
static PENDING_HINT: Mutex<Option<String>> = Mutex::new(None);

/// 同一进程内同一提示最多排队一次；UI 线程用 [`take_pending_hint`] 非阻塞取走。
fn queue_hint(text: &str) {
    if HINT_SHOWN.swap(true, Ordering::AcqRel) {
        return;
    }
    if let Ok(mut pending) = PENDING_HINT.lock() {
        *pending = Some(text.to_owned());
    }
}

/// 非阻塞取出待显示的一次性提示（无提示或锁竞争时立即返回 `None`）。
pub fn take_pending_hint() -> Option<String> {
    PENDING_HINT
        .try_lock()
        .ok()
        .and_then(|mut pending| pending.take())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus1_parses_tmux_show_options_output() {
        assert_eq!(parse_focus_events("on\n"), FocusState::On);
        assert_eq!(parse_focus_events(" off \r\n"), FocusState::Off);
        assert_eq!(parse_focus_events("TRUE"), FocusState::On);
        assert_eq!(parse_focus_events("1"), FocusState::On);
        assert_eq!(parse_focus_events("no"), FocusState::Off);
        assert_eq!(parse_focus_events(""), FocusState::Unknown);
        assert_eq!(parse_focus_events("some other option"), FocusState::Unknown);
    }

    #[test]
    fn flicker1_periodic_repaint_only_when_focus_events_unconfirmed() {
        // FLICKER-1：tmux 已确认 focus-events on 时不做周期重绘；非 tmux 永不做。
        assert!(!needs_periodic_tmux_repaint(false, false));
        assert!(!needs_periodic_tmux_repaint(false, true));
        assert!(!needs_periodic_tmux_repaint(true, true));
        assert!(needs_periodic_tmux_repaint(true, false));
    }

    #[test]
    fn focus1_env_presence_ignores_missing_and_empty() {
        assert!(!env_present(None));
        assert!(!env_present(Some(OsString::new())));
        assert!(env_present(Some(OsString::from(
            "/tmp/tmux-1000/default,1234,0"
        ))));
        assert!(env_present(Some(OsString::from("1234.pts-0.host"))));
    }

    #[test]
    fn focus1_spawn_failure_is_unknown() {
        let state = focus_events_with(|| Err(io::Error::other("tmux unavailable")));
        assert_eq!(state, FocusState::Unknown);
    }

    #[test]
    fn focus2_tmux_off_and_unknown_degrade_on_but_non_mux_unchanged() {
        use FocusProbeStatus::{Degraded, Enabled};
        assert_eq!(resolve_focus_status(true, false, FocusState::On), Enabled);
        assert_eq!(resolve_focus_status(true, false, FocusState::Off), Degraded);
        assert_eq!(
            resolve_focus_status(true, false, FocusState::Unknown),
            Degraded
        );
        assert_eq!(resolve_focus_status(false, true, FocusState::On), Degraded);
        assert_eq!(
            resolve_focus_status(false, false, FocusState::Unknown),
            Enabled
        );
        assert_eq!(resolve_focus_status(true, true, FocusState::On), Enabled);
    }

    #[test]
    fn focus2_degrade_reason_distinguishes_tmux_off_unknown_and_screen() {
        assert_eq!(
            degrade_reason_for(true, false, FocusState::Off),
            Some(DegradeReason::TmuxOff)
        );
        assert_eq!(
            degrade_reason_for(true, false, FocusState::Unknown),
            Some(DegradeReason::TmuxUnknown)
        );
        assert_eq!(
            degrade_reason_for(false, true, FocusState::Unknown),
            Some(DegradeReason::Screen)
        );
        assert_eq!(degrade_reason_for(true, false, FocusState::On), None);
        assert_eq!(degrade_reason_for(false, false, FocusState::Unknown), None);
    }

    #[test]
    fn focus2_degraded_status_makes_focus_events_untrusted() {
        assert!(focus_events_trusted(FocusProbeStatus::Enabled));
        assert!(focus_events_trusted(FocusProbeStatus::Unchecked));
        assert!(!focus_events_trusted(FocusProbeStatus::Degraded));
    }

    #[test]
    fn focus3_hints_give_manual_configuration_only() {
        let tmux = hint_for(DegradeReason::TmuxOff);
        assert!(tmux.contains("~/.tmux.conf"));
        assert!(tmux.contains("set -g focus-events on"));
        assert!(tmux.contains("重新 attach"));
        assert!(hint_for(DegradeReason::TmuxUnknown).contains("未知"));
        let screen = hint_for(DegradeReason::Screen);
        assert!(screen.contains("screen"));
        assert!(screen.contains("自行"));
        for hint in [tmux, hint_for(DegradeReason::TmuxUnknown), screen] {
            assert!(
                !hint.contains("tmux-focus-on"),
                "不得暗示已移除命令: {hint}"
            );
        }
    }

    #[test]
    fn focus3_pending_hint_is_shown_at_most_once() {
        // 只操作提示专用全局量，不触碰 focus_probe_status（ime 测试也读它）。
        HINT_SHOWN.store(false, Ordering::Relaxed);
        *PENDING_HINT.lock().unwrap() = None;
        queue_hint(hint_for(DegradeReason::TmuxOff));
        assert!(take_pending_hint().is_some());
        assert!(take_pending_hint().is_none());
        queue_hint(hint_for(DegradeReason::TmuxOff));
        assert!(take_pending_hint().is_none(), "同一提示不得重复刷屏");
        HINT_SHOWN.store(false, Ordering::Relaxed);
        *PENDING_HINT.lock().unwrap() = None;
    }
}
