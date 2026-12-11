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
    time::{Duration, Instant},
};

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
}
