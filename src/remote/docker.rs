//! DOCKER-1：Docker 容器 VFS 连接层（DOCKER-CONTRACT）。
//!
//! Docker 容器复用现有 [`super::RemoteFs`] 抽象，remote 标识为
//! `docker:<container-name>`，不新增 `Location` 变体。本模块先落地 daemon
//! 连接与权限探测；列表/预览/复制/编辑在后续任务填充。
//!
//! 同步 `RemoteFs` 方法与异步 bollard API 之间用内部 tokio Runtime
//! `block_on` + 5 秒超时桥接（DOCKER-ASYNC-2；与 SFTP actor 的运行时模式一致）。
// DOCKER-2 已接入入口与基础列表；exec 优化/上限在 DOCKER-3/4 填充。
#![allow(dead_code)] // DOCKER-3/4 接线前部分项仅测试使用

use super::{RemoteEntry, RemoteError, RemoteFs, RemoteMeta};
use bollard::Docker;
use bollard::container::LogOutput;
use bollard::exec::StartExecResults;
use bollard::models::ExecConfig;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// remote 标识前缀：`docker:<container-name>`（常规）与
/// `sudo-docker:<container-name>`（DOCKER-UI-11：sudo/root 来源）。
pub(crate) const DOCKER_PREFIX: &str = "docker:";
pub(crate) const SUDO_DOCKER_PREFIX: &str = "sudo-docker:";

/// DOCKER-ASYNC-2：单次 Docker API 调用上限（秒）；超时降级为可读错误而非挂起 UI。
pub(crate) const DOCKER_CALL_TIMEOUT_SECS: u64 = 5;

/// DOCKER-UPLOAD-UX-5：archive tar 流单独放宽（停止容器大镜像根 tar 需更多余量）。
pub(crate) const DOCKER_ARCHIVE_TIMEOUT_SECS: u64 = 15;

/// DOCKER-PREVIEW-FIX-1：`stat -c` 格式串——必须传字面 `\0` 转义（由 stat 输出 NUL），
/// 不能传真实 NUL 字节（argv C 字符串在 NUL 处截断导致解析恒失败）。
pub(crate) const STAT_FORMAT: &str = r"%s\0%Y\0%F\0";

/// DOCKER-PREVIEW-FIX-3：远端 `w` 预览临时副本上限（16 MiB）；
/// 大于 `PREVIEW_LIMIT`（512 KiB）的图片等文件也可生成临时副本走常规预览。
pub(crate) const PREVIEW_COPY_LIMIT: usize = 16 * 1024 * 1024;

/// DOCKER-CONTRACT §3：archive 列表 tar 流上限（16 MiB）。
pub(crate) const LIST_CAP: usize = 16 * 1024 * 1024;

/// DOCKER-CONTRACT §3：exec 列表条目数上限（复用 :find/:grep 的 1 万条口径）。
pub(crate) const EXEC_LIST_CAP: usize = 10_000;

/// DOCKER-CONTRACT §4：预览读取上限（512 KiB）。
pub(crate) const PREVIEW_LIMIT: usize = 512 * 1024;

/// DOCKER-HARDEN-1：归档副本超限的可读提示（含上限值与操作建议）。
pub(crate) fn archive_cap_truncated_error(limit: usize) -> RemoteError {
    let mib = limit as f64 / (1024.0 * 1024.0);
    let cap = if mib.fract() == 0.0 {
        format!("{} MiB", mib as usize)
    } else {
        format!("{mib:.1} MiB")
    };
    RemoteError::Other(format!(
        "文件大小超过预览副本上限 ({cap})，无法生成预览副本，仅显示元数据"
    ))
}

/// DOCKER-CONTRACT §8：可撤销写入的大小上限（超过则标记不可撤销并提示）。
pub(crate) const UNDO_MAX_BYTES: u64 = 128 * 1024 * 1024;

/// DOCKER-5：该 remote 的写入是否可入撤销栈（Docker 超过上限即不可撤销；
/// 其它后端保持既有行为）。
pub(crate) fn undo_eligible(remote: &str, size: u64) -> bool {
    !is_docker_remote(remote) || size <= UNDO_MAX_BYTES
}

/// 容器状态分类（DOCKER-CONTRACT §10.1）：仅用于单字符图标/辅助色。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ContainerRunState {
    Running,
    #[default]
    Stopped,
    Other,
}

impl ContainerRunState {
    pub(crate) fn icon(self) -> &'static str {
        match self {
            Self::Running => "●",
            Self::Stopped => "○",
            Self::Other => "◌",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Stopped => "stopped",
            Self::Other => "other",
        }
    }

    pub(crate) fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "running" => Self::Running,
            "exited" | "dead" | "created" | "stopped" | "stopping" | "removing" => Self::Stopped,
            _ => Self::Other,
        }
    }
}

/// DOCKER-UI-10：`docker` 容器列表读取模式（命令参数选择）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DockerListMode {
    /// 常规：当前 `DOCKER_HOST`/用户上下文（rootless podman 或普通 docker）。
    #[default]
    Regular,
    /// sudo 读取 root 侧列表（rootful podman/docker）。
    Sudo,
    /// 合并读取：常规列表在前、sudo 列表在后。
    Merge,
}

impl DockerListMode {
    pub(crate) fn parse_arg(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "regular" | "--regular" => Some(Self::Regular),
            "sudo" | "--sudo" => Some(Self::Sudo),
            "merge" | "--merge" => Some(Self::Merge),
            _ => None,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Regular => "常规",
            Self::Sudo => "sudo",
            Self::Merge => "合并",
        }
    }
}

/// DOCKER-UI-10：容器列表条目来源（状态列文本标识区分，不只靠颜色）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ContainerSource {
    /// 常规加载（当前用户上下文）。
    #[default]
    Regular,
    /// sudo 读取（root 侧列表）。
    Sudo,
}

impl ContainerSource {
    /// 状态列来源标识单字符：常规 `U` / sudo `S`。
    pub(crate) fn marker(self) -> &'static str {
        match self {
            Self::Regular => "U",
            Self::Sudo => "S",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Regular => "常规",
            Self::Sudo => "sudo",
        }
    }
}

/// DOCKER-UI-10：后台列表加载结果（Ready = 可进入列表；SudoPasswordRequired = 转 AskPass）。
pub(crate) enum DockerLoadOutcome {
    Ready {
        mode: DockerListMode,
        containers: Vec<DockerContainer>,
    },
    SudoPasswordRequired {
        mode: DockerListMode,
    },
}

/// `:docker` 选择器条目（DOCKER-CONTRACT §10.1 列数据）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DockerContainer {
    pub name: String,
    /// Docker 完整 ID（列表通常为 64 位十六进制；未知为空串）。
    pub id: String,
    pub status: String,
    pub image: String,
    pub created: i64,
    /// 容器可写层大小（`SizeRw`）；未知 None。
    pub size_rw: Option<i64>,
    pub run_state: ContainerRunState,
    /// DOCKER-UI-10：来源（常规 / sudo）。
    pub source: ContainerSource,
}

impl DockerContainer {
    /// 默认 12 位短 ID；ID 缺失时回退名称，保证复制/展示可用。
    pub(crate) fn short_id(&self) -> String {
        if self.id.is_empty() {
            return self.name.clone();
        }
        self.id.chars().take(12).collect()
    }

    pub(crate) fn display_name(&self) -> String {
        if self.image.is_empty() {
            self.name.clone()
        } else {
            format!("{} ({})", self.name, self.image)
        }
    }
}

impl ContainerRunState {
    pub(crate) fn display_name(&self) -> &'static str {
        self.label()
    }
}

/// 挂载信息（`w` 预览 Mounts 分区）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DockerMountInfo {
    pub source: String,
    pub target: String,
    pub typ: String,
    pub rw: bool,
}

/// 端口映射（`w` 预览 Ports 分区）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DockerPortInfo {
    pub host_ip: String,
    pub host_port: String,
    pub container_port: u16,
    pub proto: String,
}

/// 网络信息（`w` 预览 Networks 分区）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DockerNetworkInfo {
    pub name: String,
    pub ip: String,
    pub gateway: String,
}

/// Docker stats 短采样结果（DOCKER-UI-4-2，CPU% 与 I/O 速率需两次样本差值）。
#[derive(Debug, Clone, Default)]
pub(crate) struct DockerStatsSnapshot {
    pub cpu_percent: Option<f64>,
    pub mem_used: Option<u64>,
    pub mem_limit: Option<u64>,
    pub pids: Option<u64>,
    pub net_rx_rate: Option<u64>,
    pub net_tx_rate: Option<u64>,
    pub blk_read_rate: Option<u64>,
    pub blk_write_rate: Option<u64>,
    pub throttled: Option<u64>,
}

/// 容器只读详情（`w` 预览 / 日志兜底）。
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct DockerContainerDetail {
    pub name: String,
    pub id: String,
    pub status: String,
    pub run_state: ContainerRunState,
    pub image: String,
    pub created: i64,
    pub size_rw: Option<i64>,
    pub restart_policy: String,
    pub restart_count: i64,
    pub exit_code: Option<i64>,
    pub command: String,
    pub health: Option<String>,
    pub oom_killed: bool,
    pub cpu_percent: Option<f64>,
    pub mem_used: Option<u64>,
    pub mem_limit: Option<u64>,
    pub pids: Option<u64>,
    pub net_rx_rate: Option<u64>,
    pub net_tx_rate: Option<u64>,
    pub blk_read_rate: Option<u64>,
    pub blk_write_rate: Option<u64>,
    pub throttled: Option<u64>,
    pub mounts: Vec<DockerMountInfo>,
    pub ports: Vec<DockerPortInfo>,
    pub networks: Vec<DockerNetworkInfo>,
    pub logs: Vec<String>,
}

impl DockerContainerDetail {
    pub(crate) fn short_id(&self) -> String {
        if self.id.is_empty() {
            return self.name.clone();
        }
        self.id.chars().take(12).collect()
    }
}

/// 容器名 / ID 校验：Docker 名称 `[a-zA-Z0-9][a-zA-Z0-9_.-]{0,127}`。
/// 拒绝空白、分号、引号、shell 元字符，供 `L`/`s` 等命令路径使用。
pub(crate) fn valid_container_ref(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if name.len() > 128 || !first.is_ascii_alphanumeric() {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

/// 复制到剪贴板前的文本清洗：移除 ANSI 转义、换行与控制字符，保留可读单行。
pub(crate) fn sanitize_clipboard_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => {
                // ESC [ ... final / ESC ] ... BEL(ST) / 其它两字符转义。
                match chars.peek().copied() {
                    Some('[') => {
                        chars.next();
                        for n in chars.by_ref() {
                            if ('@'..='~').contains(&n) {
                                break;
                            }
                        }
                    }
                    Some(']') => {
                        chars.next();
                        for n in chars.by_ref() {
                            if n == '\u{7}' || n == '\u{1b}' {
                                break;
                            }
                        }
                    }
                    Some(_) => {
                        chars.next();
                    }
                    None => {}
                }
            }
            '\u{9b}' => {
                for n in chars.by_ref() {
                    if ('@'..='~').contains(&n) {
                        break;
                    }
                }
            }
            '\n' | '\r' | '\t' => out.push(' '),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out.trim().to_owned()
}

/// 日志 tail 行数校验（1..=10000）。
pub(crate) fn validate_log_tail(n: usize) -> Result<usize, String> {
    if (1..=10_000).contains(&n) {
        Ok(n)
    } else {
        Err(format!("日志行数需在 1..=10000 之间（当前 {n}）"))
    }
}

/// `docker logs` argv（无 shell 拼接）：`--timestamps --tail N [--follow] <name>`。
pub(crate) fn docker_logs_cli_args(
    container: &str,
    tail: usize,
    follow: bool,
) -> Result<Vec<String>, String> {
    if !valid_container_ref(container) {
        return Err(format!("非法容器名: {container:?}"));
    }
    let tail = validate_log_tail(tail)?;
    let mut args = vec![
        "logs".to_owned(),
        "--timestamps".to_owned(),
        "--tail".to_owned(),
        tail.to_string(),
    ];
    if follow {
        args.push("--follow".to_owned());
    }
    args.push(container.to_owned());
    Ok(args)
}

fn shell_join_docker_cmd(source: ContainerSource, args: &[String]) -> String {
    let mut cmd: Vec<String> = match source {
        ContainerSource::Regular => vec!["docker".to_owned()],
        ContainerSource::Sudo => vec!["sudo".to_owned(), "-n".to_owned(), "docker".to_owned()],
    };
    cmd.extend(args.iter().cloned());
    cmd.iter()
        .map(|a| {
            if a.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
            {
                a.clone()
            } else {
                crate::opener::shell_quote(a)
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// 以 shell 安全引用拼出 `docker logs ...` 单行命令（供 tmux/外部终端）。
pub(crate) fn docker_logs_shell_command(
    container: &str,
    tail: usize,
    follow: bool,
) -> Result<String, String> {
    docker_logs_shell_command_for_source(ContainerSource::Regular, container, tail, follow)
}

pub(crate) fn docker_logs_shell_command_for_source(
    source: ContainerSource,
    container: &str,
    tail: usize,
    follow: bool,
) -> Result<String, String> {
    let args = docker_logs_cli_args(container, tail, follow)?;
    Ok(shell_join_docker_cmd(source, &args))
}

/// 容器内交互 shell argv（自动检测 bash → sh，禁止 eval/未转义插值）。
pub(crate) fn docker_shell_argv(container: &str) -> Result<Vec<String>, String> {
    if !valid_container_ref(container) {
        return Err(format!("非法容器名: {container:?}"));
    }
    Ok(vec![
        "exec".to_owned(),
        "-it".to_owned(),
        container.to_owned(),
        "sh".to_owned(),
        "-c".to_owned(),
        "if command -v bash >/dev/null 2>&1; then exec bash; else exec sh; fi".to_owned(),
    ])
}

/// DOCKER-UI-11：按来源返回 shell 可执行程序与参数（sudo 来源走 `sudo -n docker`）。
pub(crate) fn docker_shell_command_for_source(
    source: ContainerSource,
    container: &str,
) -> Result<(String, Vec<String>), String> {
    let base = docker_shell_argv(container)?;
    match source {
        ContainerSource::Regular => Ok(("docker".to_owned(), base)),
        ContainerSource::Sudo => {
            let mut args = vec!["-n".to_owned(), "docker".to_owned()];
            args.extend(base);
            Ok(("sudo".to_owned(), args))
        }
    }
}

/// DOCKER-UI-11：shell 安全引用的单行 shell 命令（tmux 新窗口用）。
pub(crate) fn docker_shell_shell_command_for_source(
    source: ContainerSource,
    container: &str,
) -> Result<String, String> {
    let (program, args) = docker_shell_command_for_source(source, container)?;
    let mut parts = vec![program];
    parts.extend(args.iter().map(|a| {
        if a.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
        {
            a.clone()
        } else {
            crate::opener::shell_quote(a)
        }
    }));
    Ok(parts.join(" "))
}

/// 外部日志窗口启动计划（纯函数便于测试优先级）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LogsLaunchPlan {
    Tmux(Vec<String>),
    Terminal { program: String, args: Vec<String> },
}

fn terminal_launch_plan(term: &str, cmd: &str) -> LogsLaunchPlan {
    let mut parts = term.split_whitespace();
    let program = parts.next().unwrap_or("x-terminal-emulator").to_owned();
    let mut args: Vec<String> = parts.map(str::to_owned).collect();
    args.extend(["sh".to_owned(), "-c".to_owned(), cmd.to_owned()]);
    LogsLaunchPlan::Terminal { program, args }
}

/// 终端候选优先级：tmux 新窗口（标题 `logs:<container>`）→ `$TERMINAL` → `x-terminal-emulator`。
pub(crate) fn logs_launch_plans(
    tmux: bool,
    terminal_env: Option<&str>,
    container: &str,
    tail: usize,
) -> Result<Vec<LogsLaunchPlan>, String> {
    logs_launch_plans_for_source(
        ContainerSource::Regular,
        tmux,
        terminal_env,
        container,
        tail,
    )
}

pub(crate) fn logs_launch_plans_for_source(
    source: ContainerSource,
    tmux: bool,
    terminal_env: Option<&str>,
    container: &str,
    tail: usize,
) -> Result<Vec<LogsLaunchPlan>, String> {
    let cmd = docker_logs_shell_command_for_source(source, container, tail, true)?;
    let mut plans = Vec::new();
    if tmux {
        plans.push(LogsLaunchPlan::Tmux(vec![
            "new-window".to_owned(),
            "-n".to_owned(),
            format!("logs:{container}"),
            "sh".to_owned(),
            "-c".to_owned(),
            cmd.clone(),
        ]));
    }
    let term = terminal_env.map(str::trim).filter(|s| !s.is_empty());
    if let Some(t) = term {
        plans.push(terminal_launch_plan(t, &cmd));
    }
    if term != Some("x-terminal-emulator") {
        plans.push(terminal_launch_plan("x-terminal-emulator", &cmd));
    }
    Ok(plans)
}

/// 首选外部日志窗口计划（纯函数便于测试优先级）。
pub(crate) fn logs_launch_plan(
    tmux: bool,
    terminal_env: Option<&str>,
    container: &str,
    tail: usize,
) -> Result<LogsLaunchPlan, String> {
    let plans = logs_launch_plans(tmux, terminal_env, container, tail)?;
    plans
        .into_iter()
        .next()
        .ok_or_else(|| "无可用外部终端".to_owned())
}

/// 启动外部日志窗口（按优先级尝试；全部失败交给调用方进入内嵌只读快照兜底）。
pub(crate) fn launch_logs_terminal(container: &str, tail: usize) -> Result<(), String> {
    launch_logs_terminal_for_source(ContainerSource::Regular, container, tail)
}

pub(crate) fn launch_logs_terminal_for_source(
    source: ContainerSource,
    container: &str,
    tail: usize,
) -> Result<(), String> {
    let tmux = std::env::var_os("TMUX").is_some();
    let term = std::env::var("TERMINAL").ok();
    let plans = logs_launch_plans_for_source(source, tmux, term.as_deref(), container, tail)?;
    // 测试构建不得真实 spawn 复用器/终端窗口（外部副作用）。
    #[cfg(test)]
    {
        let _ = plans;
        Err("test environment: external terminal disabled".to_owned())
    }
    #[cfg(not(test))]
    {
        let mut last_err = String::from("无可用外部终端");
        for plan in plans {
            let status = match &plan {
                LogsLaunchPlan::Tmux(args) => {
                    std::process::Command::new("tmux").args(args).status()
                }
                LogsLaunchPlan::Terminal { program, args } => {
                    std::process::Command::new(program).args(args).status()
                }
            };
            match status {
                Ok(st) if st.success() => return Ok(()),
                Ok(st) => last_err = format!("外部终端启动失败（退出码 {:?}）", st.code()),
                Err(e) => last_err = format!("外部终端启动失败: {e}"),
            }
        }
        Err(last_err)
    }
}

/// DOCKER-UI-3：连接 Docker 并读取只读日志快照（`L` 兜底）。
pub(crate) fn fetch_logs_snapshot(name: &str, tail: usize) -> Result<Vec<String>, RemoteError> {
    DockerClient::connect()?.logs_snapshot(name, tail)
}

pub(crate) fn fetch_logs_snapshot_for_source(
    source: ContainerSource,
    name: &str,
    tail: usize,
) -> Result<Vec<String>, RemoteError> {
    match source {
        ContainerSource::Regular => fetch_logs_snapshot(name, tail),
        ContainerSource::Sudo => sudo_container_logs_snapshot(name, tail),
    }
}

fn cpu_percent_from_stats(
    first: &bollard::models::ContainerStatsResponse,
    second: &bollard::models::ContainerStatsResponse,
) -> Option<f64> {
    let c1 = first.cpu_stats.as_ref()?.cpu_usage.as_ref()?.total_usage?;
    let c2 = second.cpu_stats.as_ref()?.cpu_usage.as_ref()?.total_usage?;
    let s1 = first.cpu_stats.as_ref()?.system_cpu_usage?;
    let s2 = second.cpu_stats.as_ref()?.system_cpu_usage?;
    let delta_cpu = c2.saturating_sub(c1) as f64;
    let delta_sys = s2.saturating_sub(s1) as f64;
    if delta_sys <= 0.0 {
        return Some(0.0);
    }
    let cpus = second.cpu_stats.as_ref()?.online_cpus.unwrap_or(1).max(1) as f64;
    Some(delta_cpu / delta_sys * cpus * 100.0)
}

fn mem_used_from_stats(stats: &bollard::models::ContainerStatsResponse) -> Option<u64> {
    let m = stats.memory_stats.as_ref()?;
    let usage = m.usage.unwrap_or(0);
    let cache = m
        .stats
        .as_ref()
        .and_then(|hm| hm.get("cache").or_else(|| hm.get("inactive_file")))
        .copied()
        .unwrap_or(0);
    Some(usage.saturating_sub(cache))
}

fn sum_net_bytes(stats: &bollard::models::ContainerStatsResponse, rx: bool) -> u64 {
    stats
        .networks
        .as_ref()
        .map(|hm| {
            hm.values()
                .map(|n| {
                    if rx {
                        n.rx_bytes.unwrap_or(0)
                    } else {
                        n.tx_bytes.unwrap_or(0)
                    }
                })
                .sum()
        })
        .unwrap_or(0)
}

fn net_rate_from_stats(
    first: &bollard::models::ContainerStatsResponse,
    second: &bollard::models::ContainerStatsResponse,
    rx: bool,
) -> Option<u64> {
    let a = sum_net_bytes(first, rx);
    let b = sum_net_bytes(second, rx);
    Some(b.saturating_sub(a))
}

fn sum_blk_bytes(stats: &bollard::models::ContainerStatsResponse, op: &str) -> u64 {
    stats
        .blkio_stats
        .as_ref()
        .and_then(|b| b.io_service_bytes_recursive.as_ref())
        .map(|entries| {
            entries
                .iter()
                .filter(|e| e.op.as_deref() == Some(op))
                .map(|e| e.value.unwrap_or(0))
                .sum()
        })
        .unwrap_or(0)
}

fn blk_rate_from_stats(
    first: &bollard::models::ContainerStatsResponse,
    second: &bollard::models::ContainerStatsResponse,
    op: &str,
) -> Option<u64> {
    let a = sum_blk_bytes(first, op);
    let b = sum_blk_bytes(second, op);
    Some(b.saturating_sub(a))
}

fn parse_created_secs(raw: &str) -> i64 {
    raw.parse::<jiff::Timestamp>()
        .map(|t| t.as_second())
        .unwrap_or(0)
}

fn classify_state_str(raw: &str) -> ContainerRunState {
    ContainerRunState::parse(raw)
}

/// 日志流 → 行列表（拆分多行消息，保留时间戳前缀，最多保留 `limit` 行）。
fn collect_log_lines(outputs: Vec<String>, limit: usize) -> Vec<String> {
    let mut lines: Vec<String> = outputs
        .into_iter()
        .flat_map(|msg| {
            msg.lines()
                .map(|l| l.trim_end_matches('\r').to_owned())
                .collect::<Vec<_>>()
        })
        .collect();
    if lines.len() > limit {
        lines = lines.split_off(lines.len() - limit);
    }
    lines
}

/// Docker 容器 VFS：挂在 `Location::Remote { remote: "docker:<name>" }` 下。
pub(crate) struct DockerFs {
    client: DockerClient,
    container: String,
    running: bool,
    /// DOCKER-3：最近一次 archive 列表是否因 LIST_CAP 截断。
    truncated: AtomicBool,
}

impl std::fmt::Debug for DockerFs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DockerFs")
            .field("container", &self.container)
            .field("running", &self.running)
            .finish_non_exhaustive()
    }
}

impl DockerFs {
    /// 连接 daemon 并解析容器（不存在 → NotFound；daemon 失败 → 可读错误）。
    pub(crate) fn connect(name: &str) -> Result<Self, RemoteError> {
        let client = DockerClient::connect()?;
        let info = client
            .timed(
                "docker_inspect_container",
                client.docker().inspect_container(name, None),
            )?
            .map_err(|e| match &e {
                bollard::errors::Error::DockerResponseServerError {
                    status_code: 404, ..
                } => RemoteError::NotFound(format!("容器不存在: {name}")),
                _ => classify_docker_error(&e),
            })?;
        let running = info.state.and_then(|state| state.running).unwrap_or(false);
        Ok(Self {
            client,
            container: name.to_owned(),
            running,
            truncated: AtomicBool::new(false),
        })
    }

    /// DOCKER-PREVIEW-FIX-3：供远端 `w` 预览生成临时副本——绕过 `read()` 的
    /// 512 KiB `PREVIEW_LIMIT`，走二进制安全的 archive tar 流（上限 16 MiB）。
    pub(crate) fn read_preview_cap(
        &self,
        path: &Path,
        limit: usize,
    ) -> Result<Vec<u8>, RemoteError> {
        let meta = self.metadata(path)?;
        preview_cap_guard(&meta, limit)?;
        let data = self.read_archive_cap(path, limit)?;
        if data.len() > limit {
            return Err(RemoteError::Other("预览副本被截断".to_owned()));
        }
        Ok(data)
    }

    pub(crate) fn container(&self) -> &str {
        &self.container
    }

    pub(crate) fn is_running(&self) -> bool {
        self.running
    }

    /// archive API：下载 `path` 的 tar 流；超过 `cap` 时截断并标记
    /// `truncated`（DOCKER-CONTRACT §3 `complete:false` 等价状态）。
    /// DOCKER-VIEW-POLISH-1：返回 `(数据, 本次是否截断)`；截断标记不写入共享
    /// `Cell`，避免一次超限污染后续所有读/预览请求（原「预览副本被截断」粘滞 bug）。
    fn download_tar(&self, path: &Path, cap: usize) -> Result<(Vec<u8>, bool), RemoteError> {
        use bollard::query_parameters::DownloadFromContainerOptionsBuilder;
        use futures_util::StreamExt;
        let path_str = path.to_string_lossy().replace('\\', "/");
        let options = DownloadFromContainerOptionsBuilder::default()
            .path(&path_str)
            .build();
        let mut stream = self
            .client
            .docker()
            .download_from_container(&self.container, Some(options));
        self.client
            .timed_secs("docker_download_tar", DOCKER_ARCHIVE_TIMEOUT_SECS, async {
                let mut chunks = Vec::new();
                while let Some(chunk) = stream.next().await {
                    chunks.push(chunk.map_err(|e| classify_docker_error(&e))?.to_vec());
                }
                Ok::<(Vec<u8>, bool), RemoteError>(collect_capped_chunks(chunks, cap))
            })?
    }

    fn list_archive(&self, path: &Path) -> Result<Vec<RemoteEntry>, RemoteError> {
        let (bytes, truncated) = self.download_tar(path, LIST_CAP)?;
        // 仅列表路径保留 list_truncated() 口径；读/预览不读该粘滞标志。
        self.truncated.store(truncated, Ordering::Relaxed);
        // 截断时尾部条目可能不完整：保留已解析条目并容忍 EOF。
        parse_tar_listing_impl(&bytes, path, truncated)
    }

    /// DOCKER-EXEC-PORTABLE-2：BusyBox/GNU 通用的 `find -exec stat` 格式，
    /// 字面 `\0` 两字符分隔（argv 不含真实 NUL）。
    fn find_stat_format() -> &'static str {
        r"%n\0%s\0%Y\0%F\0%l\0"
    }

    /// DOCKER-3 / DOCKER-EXEC-PORTABLE-2：exec 优先——GNU find `-printf` 先试；
    /// BusyBox/distroless 无 `-printf` 时回退 `find -exec stat`（不退化整目录 tar）。
    fn list_exec(&self, path: &Path) -> Result<Vec<RemoteEntry>, RemoteError> {
        let dir = path.to_string_lossy().replace('\\', "/");
        let (stdout, code) = self.exec_capture(&[
            "find",
            &dir,
            "-mindepth",
            "1",
            "-maxdepth",
            "1",
            "-printf",
            r"%f\0%y\0%s\0%T@\0%m\0%l\0",
        ])?;
        if code == 0
            && let Ok(entries) = parse_find_printf(&String::from_utf8_lossy(&stdout))
        {
            return Ok(entries);
        }
        let (stdout, code) = self.exec_capture(&[
            "find",
            &dir,
            "-mindepth",
            "1",
            "-maxdepth",
            "1",
            "-exec",
            "stat",
            "-c",
            Self::find_stat_format(),
            "{}",
            "+",
        ])?;
        if code != 0 {
            return Err(RemoteError::Other(format!("exec find/stat 退出码 {code}")));
        }
        parse_find_stat(&String::from_utf8_lossy(&stdout))
    }

    /// DOCKER-5：容器内执行命令并要求退出码 0（参数直传，不经 shell，
    /// 路径含空格安全）。
    fn exec_ok(&self, cmd: &[&str]) -> Result<(), RemoteError> {
        let (_, code) = self.exec_capture(cmd)?;
        if code == 0 {
            Ok(())
        } else {
            Err(RemoteError::Other(format!(
                "exec `{}` 退出码 {code}",
                cmd.join(" ")
            )))
        }
    }

    /// DOCKER-5：写操作前置条件——非运行容器只读（DOCKER-CONTRACT §7）。
    fn ensure_writable(&self) -> Result<(), RemoteError> {
        if self.running {
            Ok(())
        } else {
            Err(RemoteError::PermissionDenied(
                "容器未运行：只读浏览（DOCKER-CONTRACT §7）".to_owned(),
            ))
        }
    }

    /// DOCKER-5：单文件 tar 流（upload_to_container 解压到目标目录）。
    fn upload_file(&self, path: &Path, data: &[u8]) -> Result<(), RemoteError> {
        use bollard::query_parameters::UploadToContainerOptionsBuilder;
        self.ensure_writable()?;
        let name = path
            .file_name()
            .ok_or_else(|| RemoteError::Other(format!("无效路径: {}", path.display())))?
            .to_string_lossy()
            .into_owned();
        let mut builder = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_mtime(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        );
        header.set_entry_type(tar::EntryType::Regular);
        header.set_cksum();
        builder
            .append_data(&mut header, &name, data)
            .map_err(|e| RemoteError::Other(format!("tar 打包失败: {e}")))?;
        let tar = builder
            .into_inner()
            .map_err(|e| RemoteError::Other(format!("tar 打包失败: {e}")))?;
        let parent = path.parent().unwrap_or(Path::new("/"));
        let parent_str = parent.to_string_lossy().replace('\\', "/");
        let options = UploadToContainerOptionsBuilder::default()
            .path(&parent_str)
            .build();
        self.client.timed_call(
            "docker_upload",
            self.client.docker().upload_to_container(
                &self.container,
                Some(options),
                bollard::body_full(tar.into()),
            ),
        )
    }

    /// DOCKER-4：exec 元数据（GNU/busybox stat）。
    fn metadata_exec(&self, path: &Path) -> Result<RemoteMeta, RemoteError> {
        let p = path.to_string_lossy().replace('\\', "/");
        let (out, code) = self.exec_capture(&["stat", "-c", STAT_FORMAT, &p])?;
        if code != 0 {
            return Err(RemoteError::Other(format!("exec stat 退出码 {code}")));
        }
        // DOCKER-EXEC-PORTABLE-1：GNU/BusyBox `stat -c` 对 `\0` 输出字面反斜杠零，
        // 而非真实 NUL 字节；按字面 "\\0" 切分（末尾额外换行需 trim）。
        let text = String::from_utf8_lossy(&out);
        let mut fields = text.split("\\0");
        let size: u64 = fields
            .next()
            .and_then(|f| f.trim().parse().ok())
            .ok_or_else(|| RemoteError::Other("exec stat 大小解析失败".to_owned()))?;
        let mtime: u64 = fields
            .next()
            .and_then(|f| f.trim().parse().ok())
            .ok_or_else(|| RemoteError::Other("exec stat mtime 解析失败".to_owned()))?;
        let kind = fields.next().unwrap_or("");
        Ok(RemoteMeta {
            size,
            mtime,
            is_dir: kind.starts_with("directory"),
        })
    }

    /// DOCKER-4：archive 元数据——tar 首条目头即目标本身。
    fn metadata_archive(&self, path: &Path) -> Result<RemoteMeta, RemoteError> {
        let (bytes, _) = self.download_tar(path, 1024 * 1024)?;
        let mut ar = tar::Archive::new(bytes.as_slice());
        let entries = ar
            .entries()
            .map_err(|e| RemoteError::Other(format!("tar 解析失败: {e}")))?;
        if let Some(entry) = entries.into_iter().next() {
            let entry = entry.map_err(|e| RemoteError::Other(format!("tar 条目解析失败: {e}")))?;
            let header = entry.header();
            return Ok(RemoteMeta {
                size: header.size().unwrap_or(0),
                mtime: header.mtime().unwrap_or(0),
                is_dir: header.entry_type().is_dir(),
            });
        }
        Err(RemoteError::NotFound(format!(
            "容器内路径不存在: {}",
            path.display()
        )))
    }

    /// DOCKER-HARDEN-1：exec 读取复用 `dd` 路径（二进制安全，无 `head -c` 依赖）。
    fn read_exec(&self, path: &Path) -> Result<Vec<u8>, RemoteError> {
        self.read_range_exec(path, 0, (PREVIEW_LIMIT + 1) as u64)
    }

    /// DOCKER-4：archive 读取单个成员（受 `limit` 字节约束）。
    fn read_archive_cap(&self, path: &Path, limit: usize) -> Result<Vec<u8>, RemoteError> {
        use std::io::Read;
        let cap = limit.saturating_add(4096);
        let (bytes, truncated) = self.download_tar(path, cap)?;
        if truncated {
            return Err(archive_cap_truncated_error(limit));
        }
        let mut ar = tar::Archive::new(bytes.as_slice());
        let entries = ar
            .entries()
            .map_err(|e| RemoteError::Other(format!("tar 解析失败: {e}")))?;
        for entry in entries {
            let entry = match entry {
                Ok(e) => e,
                Err(_) => break,
            };
            if entry.header().entry_type().is_dir() {
                continue;
            }
            let mut data = Vec::new();
            entry
                .take(limit as u64)
                .read_to_end(&mut data)
                .map_err(|e| RemoteError::Other(format!("tar 成员读取失败: {e}")))?;
            return Ok(data);
        }
        Err(RemoteError::NotFound(format!(
            "容器内文件不存在: {}",
            path.display()
        )))
    }

    fn read_archive(&self, path: &Path) -> Result<Vec<u8>, RemoteError> {
        self.read_archive_cap(path, PREVIEW_LIMIT)
    }

    /// DOCKER-5：exec 范围读取（dd；优先 1 MiB 块，未对齐时按字节跳过）。
    fn read_range_exec(&self, path: &Path, offset: u64, len: u64) -> Result<Vec<u8>, RemoteError> {
        if len == 0 {
            return Ok(Vec::new());
        }
        let p = path.to_string_lossy().replace('\\', "/");
        const BS: u64 = 1024 * 1024;
        let (bs, skip, count) = if offset.is_multiple_of(BS) {
            (BS, offset / BS, len.div_ceil(BS))
        } else {
            (1, offset, len)
        };
        let if_arg = format!("if={p}");
        let bs_arg = format!("bs={bs}");
        let skip_arg = format!("skip={skip}");
        let count_arg = format!("count={count}");
        let (out, code) = self.exec_capture(&["dd", &if_arg, &bs_arg, &skip_arg, &count_arg])?;
        if code != 0 {
            return Err(RemoteError::Other(format!("exec dd 退出码 {code}")));
        }
        let out = out.into_iter().take(len as usize).collect();
        Ok(out)
    }

    /// 在容器内执行命令并捕获 stdout 与退出码。
    fn exec_capture(&self, cmd: &[&str]) -> Result<(Vec<u8>, i64), RemoteError> {
        use futures_util::StreamExt;
        let config = ExecConfig {
            cmd: Some(cmd.iter().map(|c| (*c).to_owned()).collect()),
            attach_stdout: Some(true),
            attach_stderr: Some(true),
            ..Default::default()
        };
        let created = self.client.timed_call(
            "docker_exec_create",
            self.client.docker().create_exec(&self.container, config),
        )?;
        let started = self.client.timed_call(
            "docker_exec_start",
            self.client.docker().start_exec(&created.id, None),
        )?;
        let mut stdout = Vec::new();
        if let StartExecResults::Attached { mut output, .. } = started {
            self.client.timed("docker_exec_output", async {
                while let Some(chunk) = output.next().await {
                    match chunk.map_err(|e| classify_docker_error(&e))? {
                        LogOutput::StdOut { message } | LogOutput::Console { message } => {
                            stdout.extend_from_slice(&message);
                        }
                        _ => {}
                    }
                }
                Ok::<(), RemoteError>(())
            })??;
        }
        let inspect = self.client.timed_call(
            "docker_exec_inspect",
            self.client.docker().inspect_exec(&created.id),
        )?;
        Ok((stdout, inspect.exit_code.unwrap_or(-1)))
    }
}

/// 从 archive tar 流解析 `base` 目录的直接子项（纯函数，便于回归）。
/// Docker 返回的成员路径含基准目录名（如 `etc/passwd`）；根目录为相对路径。
pub(crate) fn parse_tar_listing(
    bytes: &[u8],
    base: &Path,
) -> Result<Vec<RemoteEntry>, RemoteError> {
    parse_tar_listing_impl(bytes, base, false)
}

/// `tolerate_eof`：流被上限截断时容忍尾部不完整条目（保留已解析部分）。
fn parse_tar_listing_impl(
    bytes: &[u8],
    base: &Path,
    tolerate_eof: bool,
) -> Result<Vec<RemoteEntry>, RemoteError> {
    let base_name = base.file_name().map(|n| n.to_owned());
    let mut ar = tar::Archive::new(bytes);
    let entries = ar
        .entries()
        .map_err(|e| RemoteError::Other(format!("tar 解析失败: {e}")))?;
    let mut out: Vec<RemoteEntry> = Vec::new();
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) if tolerate_eof => break,
            Err(e) => return Err(RemoteError::Other(format!("tar 条目解析失败: {e}"))),
        };
        let path = entry
            .path()
            .map_err(|e| RemoteError::Other(format!("tar 路径解析失败: {e}")))?;
        let comps: Vec<String> = path
            .components()
            .filter_map(|c| match c {
                Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect();
        let rest: &[String] = match (&base_name, comps.as_slice()) {
            (Some(base), [first, rest @ ..]) if first == &base.to_string_lossy() => rest,
            (Some(_), _) => continue,
            (None, all) => all,
        };
        if rest.len() != 1 {
            continue;
        }
        let header = entry.header();
        out.push(RemoteEntry {
            name: rest[0].clone(),
            is_dir: header.entry_type().is_dir(),
            size: header.size().unwrap_or(0),
            mtime: header.mtime().unwrap_or(0),
        });
    }
    out.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.cmp(&b.name)));
    out.dedup_by(|a, b| a.name == b.name);
    Ok(out)
}

/// DOCKER-3：解析 GNU find `-printf '%f\\0%y\\0%s\\0%T@\\0%m\\0%l\\0'` 输出。
/// 字段数不完整/非法即报错（调用方回退 archive，不产出错误条目）。
pub(crate) fn parse_find_printf(out: &str) -> Result<Vec<RemoteEntry>, RemoteError> {
    let fields: Vec<&str> = out.split('\0').collect();
    // 末尾 NUL 产生一个空尾字段。
    let fields = fields.strip_suffix(&[""]).unwrap_or(&fields);
    if !fields.len().is_multiple_of(6) {
        return Err(RemoteError::Other(format!(
            "exec 输出字段数 {} 不是 6 的倍数",
            fields.len()
        )));
    }
    let mut entries = Vec::with_capacity(fields.len() / 6);
    for chunk in fields.chunks(6) {
        let name = chunk[0];
        if name.is_empty() {
            return Err(RemoteError::Other("exec 输出空文件名".to_owned()));
        }
        let kind = chunk[1];
        let size: u64 = chunk[2]
            .parse()
            .map_err(|e| RemoteError::Other(format!("exec 大小解析失败: {e}")))?;
        let mtime: u64 = chunk[3]
            .split('.')
            .next()
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| RemoteError::Other("exec mtime 解析失败".to_owned()))?;
        entries.push(RemoteEntry {
            name: name.to_owned(),
            is_dir: kind == "d",
            size,
            mtime,
        });
    }
    entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.cmp(&b.name)));
    Ok(entries)
}

/// DOCKER-EXEC-PORTABLE-2：解析 `find -exec stat -c r"%n\0%s\0%Y\0%F\0%l\0" {} +`
/// 的字面 `\0` 分隔输出（GNU/BusyBox 通用；空目录输出为空 → 空列表）。
pub(crate) fn parse_find_stat(out: &str) -> Result<Vec<RemoteEntry>, RemoteError> {
    let mut entries = Vec::new();
    for line in out.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split("\\0").collect();
        let fields = fields.strip_suffix(&[""]).unwrap_or(&fields);
        if fields.len() != 5 {
            return Err(RemoteError::Other(format!(
                "exec stat 字段数 {} 不是 5",
                fields.len()
            )));
        }
        let full = fields[0];
        let name = std::path::Path::new(full)
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(full);
        let size: u64 = fields[1]
            .parse()
            .map_err(|e| RemoteError::Other(format!("exec stat 大小解析失败: {e}")))?;
        let mtime: u64 = fields[2]
            .parse()
            .map_err(|e| RemoteError::Other(format!("exec stat mtime 解析失败: {e}")))?;
        entries.push(RemoteEntry {
            name: name.to_owned(),
            is_dir: fields[3].starts_with("directory"),
            size,
            mtime,
        });
    }
    entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.cmp(&b.name)));
    Ok(entries)
}

/// DOCKER-CONTRACT §3：exec 列表超条目上限时截断，返回是否截断（纯函数便于回归）。
pub(crate) fn cap_list_entries(entries: &mut Vec<RemoteEntry>, cap: usize) -> bool {
    if entries.len() > cap {
        entries.truncate(cap);
        true
    } else {
        false
    }
}

/// DOCKER-UPLOAD-UX-1：按偏移拼装分块内容（纯函数便于回归）。
fn apply_range_write(cur: &mut Vec<u8>, offset: u64, data: &[u8]) {
    let start = (offset as usize).min(cur.len());
    cur.resize(start, 0);
    let end = start + data.len();
    cur.resize(end, 0);
    cur[start..end].copy_from_slice(data);
}

/// DOCKER-VIEW-POLISH-1：按单次调用收集 tar 流并给出局部截断标记。
fn collect_capped_chunks(chunks: Vec<Vec<u8>>, cap: usize) -> (Vec<u8>, bool) {
    let mut buf = Vec::new();
    for chunk in chunks {
        if buf.len() + chunk.len() > cap {
            return (buf, true);
        }
        buf.extend_from_slice(&chunk);
    }
    (buf, false)
}

fn preview_cap_guard(meta: &RemoteMeta, limit: usize) -> Result<(), RemoteError> {
    if meta.is_dir {
        return Err(RemoteError::Other("是目录，不能预览为文件".to_owned()));
    }
    if meta.size > limit as u64 {
        return Err(RemoteError::Other(format!(
            "预览文件 {} 字节超过上限 {}",
            meta.size, limit
        )));
    }
    Ok(())
}

impl RemoteFs for DockerFs {
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn list(&self, path: &Path) -> Result<Vec<RemoteEntry>, RemoteError> {
        self.truncated.store(false, Ordering::Relaxed);
        if self.running
            && let Ok(mut entries) = self.list_exec(path)
        {
            // DOCKER-CONTRACT §3：exec 列表同样有 1 万条上限，超出截断并提示不完整。
            if cap_list_entries(&mut entries, EXEC_LIST_CAP) {
                self.truncated.store(true, Ordering::Relaxed);
            }
            return Ok(entries);
        }
        self.list_archive(path)
    }

    fn write(&self, path: &Path, data: &[u8]) -> Result<(), RemoteError> {
        self.upload_file(path, data)
    }

    /// DOCKER-UPLOAD-UX-1：覆盖默认 `write_range`——默认实现在 offset>0 时
    /// 调 `self.read()`，被 DockerFs 的 512 KiB `PREVIEW_LIMIT` 拒绝后从空 Vec
    /// 覆盖写，导致 1 MiB 分块上传只保留最后一块。此处用不受预览上限限制的
    /// archive 读取已有内容（上限 UNDO_MAX_BYTES）并按偏移拼装后整写。
    fn write_range(&self, path: &Path, offset: u64, data: &[u8]) -> Result<(), RemoteError> {
        if offset == 0 {
            return self.upload_file(path, data);
        }
        let mut cur = self
            .read_archive_cap(path, UNDO_MAX_BYTES as usize)
            .unwrap_or_default();
        apply_range_write(&mut cur, offset, data);
        self.upload_file(path, &cur)
    }

    fn create_dir(&self, path: &Path) -> Result<(), RemoteError> {
        self.ensure_writable()?;
        let p = path.to_string_lossy().replace('\\', "/");
        self.exec_ok(&["mkdir", "-p", &p])
    }

    fn remove_permanent(&self, path: &Path) -> Result<(), RemoteError> {
        self.ensure_writable()?;
        let p = path.to_string_lossy().replace('\\', "/");
        self.exec_ok(&["rm", "-f", &p])
    }

    fn remove_dir(&self, path: &Path) -> Result<(), RemoteError> {
        self.ensure_writable()?;
        let p = path.to_string_lossy().replace('\\', "/");
        self.exec_ok(&["rmdir", &p])
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<(), RemoteError> {
        self.ensure_writable()?;
        let a = from.to_string_lossy().replace('\\', "/");
        let b = to.to_string_lossy().replace('\\', "/");
        self.exec_ok(&["mv", &a, &b])
    }

    /// DOCKER-3：archive 列表因 LIST_CAP 截断时为 true（调用方提示不完整）。
    fn list_truncated(&self) -> bool {
        self.truncated.load(Ordering::Relaxed)
    }

    fn read(&self, path: &Path) -> Result<Vec<u8>, RemoteError> {
        // DOCKER-4：先看元数据——超过 PREVIEW_LIMIT 只给可读错误（仅元数据可用），
        // 不静默截断也不拉取全文。
        let meta = self.metadata(path)?;
        if meta.is_dir {
            return Err(RemoteError::Other(format!(
                "是目录，不能读取: {}",
                path.display()
            )));
        }
        if meta.size > PREVIEW_LIMIT as u64 {
            return Err(RemoteError::Other(format!(
                "文件大小 {} 超过预览上限 {} 字节（仅显示元数据）",
                meta.size, PREVIEW_LIMIT
            )));
        }
        if self.running
            && let Ok(data) = self.read_exec(path)
        {
            return Ok(data);
        }
        self.read_archive(path)
    }

    fn read_range(&self, path: &Path, offset: u64, len: u64) -> Result<Vec<u8>, RemoteError> {
        if len == 0 {
            return Ok(Vec::new());
        }
        let meta = self.metadata(path)?;
        if meta.is_dir {
            return Err(RemoteError::Other(format!(
                "是目录，不能读取: {}",
                path.display()
            )));
        }
        if self.running
            && let Ok(chunk) = self.read_range_exec(path, offset, len)
        {
            return Ok(chunk);
        }
        // archive 回退：整成员读取有上限（不静默截断）。
        if meta.size > UNDO_MAX_BYTES {
            return Err(RemoteError::Other(format!(
                "只读容器文件 {} 字节超过上限 {}（无法范围读取）",
                meta.size, UNDO_MAX_BYTES
            )));
        }
        let data = self.read_archive_cap(path, meta.size as usize)?;
        let start = (offset as usize).min(data.len());
        let end = start.saturating_add(len as usize).min(data.len());
        Ok(data[start..end].to_vec())
    }

    fn metadata(&self, path: &Path) -> Result<RemoteMeta, RemoteError> {
        if self.running
            && let Ok(meta) = self.metadata_exec(path)
        {
            return Ok(meta);
        }
        self.metadata_archive(path)
    }

    fn is_read_only(&self) -> bool {
        !self.running
    }

    fn move_to_trash(&self, path: &Path) -> Result<std::path::PathBuf, RemoteError> {
        // DOCKER-5：远端 dd 可恢复删除——容器内 /tmp/rvifm-trash 暂存。
        self.ensure_writable()?;
        let base = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "item".to_owned());
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let trash = PathBuf::from(format!("/tmp/rvifm-trash/{base}.rvt{nanos}"));
        let dir = trash.parent().unwrap_or(Path::new("/tmp/rvifm-trash"));
        let dir_s = dir.to_string_lossy().replace('\\', "/");
        self.exec_ok(&["mkdir", "-p", &dir_s])?;
        let from = path.to_string_lossy().replace('\\', "/");
        let to = trash.to_string_lossy().replace('\\', "/");
        self.exec_ok(&["mv", &from, &to])?;
        Ok(trash)
    }

    fn restore_from_trash(&self, trash_path: &Path, orig: &Path) -> Result<(), RemoteError> {
        self.ensure_writable()?;
        let from = trash_path.to_string_lossy().replace('\\', "/");
        let to = orig.to_string_lossy().replace('\\', "/");
        self.exec_ok(&["mv", &from, &to])
    }
}

/// DOCKER-UI-11：sudo 来源容器的 CLI 执行辅助——统一 `sudo -n docker ...`，
/// 不提升 rvifm 主进程、不经 shell；sudo 授权依赖既有 sudo 凭据缓存
/// （首次 `:docker sudo/merge` 的 AskPass 已认证），过期时返回可读提示。
fn sudo_docker_command(args: &[&str]) -> std::process::Command {
    let mut cmd = std::process::Command::new("sudo");
    cmd.arg("-n")
        .arg("docker")
        .args(args)
        .env("LC_ALL", "C")
        .env("LANG", "C")
        // 继承终端 fd 以保持 sudo 凭据缓存按 tty 复用（-n 不会读 stdin 提示）。
        .stdin(std::process::Stdio::inherit());
    cmd
}

fn classify_sudo_cli_error(stderr: &str, code: Option<i32>) -> RemoteError {
    let text = stderr.trim();
    let low = text.to_ascii_lowercase();
    if sudo_needs_password(text) {
        return RemoteError::PermissionDenied(
            "sudo 授权已过期或仍需密码：请重新执行 :docker sudo / :docker merge 认证（或先 sudo -v）"
                .to_owned(),
        );
    }
    if low.contains("no such container")
        || low.contains("no container")
        || low.contains("not found")
        || low.contains("no such object")
    {
        return RemoteError::NotFound(format!("容器不存在或不可见: {}", compact_stderr(text)));
    }
    if low.contains("permission denied") {
        return RemoteError::PermissionDenied(format!(
            "sudo docker 权限不足: {}",
            compact_stderr(text)
        ));
    }
    if low.contains("is not running") || low.contains("not running") {
        return RemoteError::Other("容器未运行（只读，不能执行该操作）".to_owned());
    }
    RemoteError::Other(format!(
        "sudo docker 失败（退出码 {}）: {}",
        code.map(|c| c.to_string())
            .unwrap_or_else(|| "?".to_owned()),
        compact_stderr(text)
    ))
}

/// 执行 `sudo -n docker ...` 并要求退出码 0；失败分类为可读 RemoteError。
fn sudo_docker_checked(args: &[&str]) -> Result<std::process::Output, RemoteError> {
    let out = sudo_docker_command(args)
        .output()
        .map_err(|e| RemoteError::Connect(format!("sudo docker 启动失败: {e}")))?;
    if out.status.success() {
        Ok(out)
    } else {
        Err(classify_sudo_cli_error(
            &String::from_utf8_lossy(&out.stderr),
            out.status.code(),
        ))
    }
}

/// 需要 stdin 的 sudo docker 调用（`docker cp - container:dest` 上传 tar）。
fn sudo_docker_with_stdin(
    args: &[&str],
    input: &[u8],
) -> Result<std::process::Output, RemoteError> {
    use std::io::Write;
    let mut cmd = sudo_docker_command(args);
    cmd.stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| RemoteError::Connect(format!("sudo docker 启动失败: {e}")))?;
    if let Some(mut stdin) = child.stdin.take() {
        let data = input.to_vec();
        std::thread::spawn(move || {
            let _ = stdin.write_all(&data);
        });
    }
    let out = child
        .wait_with_output()
        .map_err(|e| RemoteError::Other(format!("sudo docker 等待失败: {e}")))?;
    if out.status.success() {
        Ok(out)
    } else {
        Err(classify_sudo_cli_error(
            &String::from_utf8_lossy(&out.stderr),
            out.status.code(),
        ))
    }
}

/// DOCKER-UI-11：sudo 来源容器 VFS（CLI 后端）——覆盖常规 `DockerFs`
/// 同等能力：exec 列目录/元数据/读写、`docker cp` tar 流回退（停止容器只读）、
/// 上传/重命名/删除/暂存 trash。用于 `sudo-docker:<name>` 会话。
pub(crate) struct SudoDockerFs {
    container: String,
    running: bool,
    truncated: AtomicBool,
}

impl std::fmt::Debug for SudoDockerFs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SudoDockerFs")
            .field("container", &self.container)
            .field("running", &self.running)
            .finish_non_exhaustive()
    }
}

impl SudoDockerFs {
    pub(crate) fn new(container: &str, running: bool) -> Result<Self, RemoteError> {
        let container = container.trim();
        if container.is_empty() || !valid_container_ref(container) {
            return Err(RemoteError::Other(format!("非法容器名: {container:?}")));
        }
        Ok(Self {
            container: container.to_owned(),
            running,
            truncated: AtomicBool::new(false),
        })
    }

    pub(crate) fn container(&self) -> &str {
        &self.container
    }

    pub(crate) fn is_running(&self) -> bool {
        self.running
    }

    pub(crate) fn read_preview_cap(
        &self,
        path: &Path,
        limit: usize,
    ) -> Result<Vec<u8>, RemoteError> {
        let meta = self.metadata(path)?;
        preview_cap_guard(&meta, limit)?;
        let data = self.read_archive_cap(path, limit)?;
        if data.len() > limit {
            return Err(RemoteError::Other("预览副本被截断".to_owned()));
        }
        Ok(data)
    }

    fn exec_capture(&self, cmd: &[&str]) -> Result<(Vec<u8>, i64), RemoteError> {
        let mut args: Vec<&str> = vec!["exec", &self.container];
        args.extend_from_slice(cmd);
        let out = sudo_docker_command(&args)
            .output()
            .map_err(|e| RemoteError::Connect(format!("sudo docker 启动失败: {e}")))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            if sudo_needs_password(&stderr)
                || stderr.to_ascii_lowercase().contains("is not running")
            {
                // 保留退出码供调用方决定是否回退 archive（运行中容器 exec 失败回退）。
                return Ok((out.stdout, out.status.code().unwrap_or(-1).max(1) as i64));
            }
        }
        Ok((out.stdout, out.status.code().unwrap_or(-1) as i64))
    }

    fn exec_ok(&self, cmd: &[&str]) -> Result<(), RemoteError> {
        let mut args: Vec<&str> = vec!["exec", &self.container];
        args.extend_from_slice(cmd);
        sudo_docker_checked(&args).map(|_| ())
    }

    fn ensure_writable(&self) -> Result<(), RemoteError> {
        if self.running {
            Ok(())
        } else {
            Err(RemoteError::PermissionDenied(
                "容器未运行：只读浏览（DOCKER-CONTRACT §7）".to_owned(),
            ))
        }
    }

    fn download_tar(&self, path: &Path, cap: usize) -> Result<(Vec<u8>, bool), RemoteError> {
        use std::io::Read;
        let spec = format!(
            "{}:{}",
            self.container,
            path.to_string_lossy().replace('\\', "/")
        );
        let mut cmd = sudo_docker_command(&["cp", &spec, "-"]);
        cmd.stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        let mut child = cmd
            .spawn()
            .map_err(|e| RemoteError::Connect(format!("sudo docker 启动失败: {e}")))?;
        let mut stdout = child
            .stdout
            .take()
            .ok_or_else(|| RemoteError::Other("sudo docker cp 无 stdout".to_owned()))?;
        let stderr_h = child.stderr.take();
        let stderr_thread = std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(mut err) = stderr_h {
                let _ = err.read_to_end(&mut buf);
            }
            buf
        });
        let mut buf = Vec::new();
        let mut chunk = [0u8; 64 * 1024];
        let mut truncated = false;
        loop {
            let n = stdout
                .read(&mut chunk)
                .map_err(|e| RemoteError::Other(format!("sudo docker cp 读取失败: {e}")))?;
            if n == 0 {
                break;
            }
            if buf.len().saturating_add(n) > cap {
                let take = cap.saturating_sub(buf.len());
                buf.extend_from_slice(&chunk[..take.min(n)]);
                truncated = true;
                let _ = child.kill();
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
        }
        let status = child
            .wait()
            .map_err(|e| RemoteError::Other(format!("sudo docker cp 等待失败: {e}")))?;
        let stderr = stderr_thread.join().unwrap_or_default();
        if truncated {
            return Ok((buf, true));
        }
        if !status.success() {
            return Err(classify_sudo_cli_error(
                &String::from_utf8_lossy(&stderr),
                status.code(),
            ));
        }
        Ok((buf, false))
    }

    fn list_exec(&self, path: &Path) -> Result<Vec<RemoteEntry>, RemoteError> {
        let dir = path.to_string_lossy().replace('\\', "/");
        let (stdout, code) = self.exec_capture(&[
            "find",
            &dir,
            "-mindepth",
            "1",
            "-maxdepth",
            "1",
            "-printf",
            r"%f\0%y\0%s\0%T@\0%m\0%l\0",
        ])?;
        if code == 0
            && let Ok(entries) = parse_find_printf(&String::from_utf8_lossy(&stdout))
        {
            return Ok(entries);
        }
        let fmt = r"%n\0%s\0%Y\0%F\0%l\0";
        let (stdout, code) = self.exec_capture(&[
            "find",
            &dir,
            "-mindepth",
            "1",
            "-maxdepth",
            "1",
            "-exec",
            "stat",
            "-c",
            fmt,
            "{}",
            "+",
        ])?;
        if code != 0 {
            return Err(RemoteError::Other(format!("exec find/stat 退出码 {code}")));
        }
        parse_find_stat(&String::from_utf8_lossy(&stdout))
    }

    fn list_archive(&self, path: &Path) -> Result<Vec<RemoteEntry>, RemoteError> {
        let (bytes, truncated) = self.download_tar(path, LIST_CAP)?;
        self.truncated.store(truncated, Ordering::Relaxed);
        parse_tar_listing_impl(&bytes, path, truncated)
    }

    fn metadata_exec(&self, path: &Path) -> Result<RemoteMeta, RemoteError> {
        let p = path.to_string_lossy().replace('\\', "/");
        let (out, code) = self.exec_capture(&["stat", "-c", STAT_FORMAT, &p])?;
        if code != 0 {
            return Err(RemoteError::Other(format!("exec stat 退出码 {code}")));
        }
        let text = String::from_utf8_lossy(&out);
        let mut fields = text.split("\\0");
        let size: u64 = fields
            .next()
            .and_then(|f| f.trim().parse().ok())
            .ok_or_else(|| RemoteError::Other("exec stat 大小解析失败".to_owned()))?;
        let mtime: u64 = fields
            .next()
            .and_then(|f| f.trim().parse().ok())
            .ok_or_else(|| RemoteError::Other("exec stat mtime 解析失败".to_owned()))?;
        let kind = fields.next().unwrap_or("");
        Ok(RemoteMeta {
            size,
            mtime,
            is_dir: kind.starts_with("directory"),
        })
    }

    fn metadata_archive(&self, path: &Path) -> Result<RemoteMeta, RemoteError> {
        let (bytes, _) = self.download_tar(path, 1024 * 1024)?;
        let mut ar = tar::Archive::new(bytes.as_slice());
        let entries = ar
            .entries()
            .map_err(|e| RemoteError::Other(format!("tar 解析失败: {e}")))?;
        if let Some(entry) = entries.into_iter().next() {
            let entry = entry.map_err(|e| RemoteError::Other(format!("tar 条目解析失败: {e}")))?;
            let header = entry.header();
            return Ok(RemoteMeta {
                size: header.size().unwrap_or(0),
                mtime: header.mtime().unwrap_or(0),
                is_dir: header.entry_type().is_dir(),
            });
        }
        Err(RemoteError::NotFound(format!(
            "容器内路径不存在: {}",
            path.display()
        )))
    }

    /// DOCKER-HARDEN-1：sudo 来源 exec 读取同样复用 `dd` 路径。
    fn read_exec(&self, path: &Path) -> Result<Vec<u8>, RemoteError> {
        self.read_range_exec(path, 0, (PREVIEW_LIMIT + 1) as u64)
    }

    fn read_archive_cap(&self, path: &Path, limit: usize) -> Result<Vec<u8>, RemoteError> {
        use std::io::Read;
        let cap = limit.saturating_add(4096);
        let (bytes, truncated) = self.download_tar(path, cap)?;
        if truncated {
            return Err(archive_cap_truncated_error(limit));
        }
        let mut ar = tar::Archive::new(bytes.as_slice());
        let entries = ar
            .entries()
            .map_err(|e| RemoteError::Other(format!("tar 解析失败: {e}")))?;
        for entry in entries {
            let entry = match entry {
                Ok(e) => e,
                Err(_) => break,
            };
            if entry.header().entry_type().is_dir() {
                continue;
            }
            let mut data = Vec::new();
            entry
                .take(limit as u64)
                .read_to_end(&mut data)
                .map_err(|e| RemoteError::Other(format!("tar 成员读取失败: {e}")))?;
            return Ok(data);
        }
        Err(RemoteError::NotFound(format!(
            "容器内文件不存在: {}",
            path.display()
        )))
    }

    fn read_range_exec(&self, path: &Path, offset: u64, len: u64) -> Result<Vec<u8>, RemoteError> {
        if len == 0 {
            return Ok(Vec::new());
        }
        let p = path.to_string_lossy().replace('\\', "/");
        const BS: u64 = 1024 * 1024;
        let (bs, skip, count) = if offset.is_multiple_of(BS) {
            (BS, offset / BS, len.div_ceil(BS))
        } else {
            (1, offset, len)
        };
        let if_arg = format!("if={p}");
        let bs_arg = format!("bs={bs}");
        let skip_arg = format!("skip={skip}");
        let count_arg = format!("count={count}");
        let (out, code) = self.exec_capture(&["dd", &if_arg, &bs_arg, &skip_arg, &count_arg])?;
        if code != 0 {
            return Err(RemoteError::Other(format!("exec dd 退出码 {code}")));
        }
        Ok(out.into_iter().take(len as usize).collect())
    }

    fn upload_file(&self, path: &Path, data: &[u8]) -> Result<(), RemoteError> {
        self.ensure_writable()?;
        let name = path
            .file_name()
            .ok_or_else(|| RemoteError::Other(format!("无效路径: {}", path.display())))?
            .to_string_lossy()
            .into_owned();
        let mut builder = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_mtime(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        );
        header.set_entry_type(tar::EntryType::Regular);
        header.set_cksum();
        builder
            .append_data(&mut header, &name, data)
            .map_err(|e| RemoteError::Other(format!("tar 打包失败: {e}")))?;
        let tar = builder
            .into_inner()
            .map_err(|e| RemoteError::Other(format!("tar 打包失败: {e}")))?;
        let parent = path.parent().unwrap_or(Path::new("/"));
        let dest = format!(
            "{}:{}",
            self.container,
            parent.to_string_lossy().replace('\\', "/")
        );
        sudo_docker_with_stdin(&["cp", "-", &dest], &tar).map(|_| ())
    }
}

impl RemoteFs for SudoDockerFs {
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn list(&self, path: &Path) -> Result<Vec<RemoteEntry>, RemoteError> {
        self.truncated.store(false, Ordering::Relaxed);
        if self.running
            && let Ok(mut entries) = self.list_exec(path)
        {
            if cap_list_entries(&mut entries, EXEC_LIST_CAP) {
                self.truncated.store(true, Ordering::Relaxed);
            }
            return Ok(entries);
        }
        self.list_archive(path)
    }

    fn write(&self, path: &Path, data: &[u8]) -> Result<(), RemoteError> {
        self.upload_file(path, data)
    }

    fn write_range(&self, path: &Path, offset: u64, data: &[u8]) -> Result<(), RemoteError> {
        if offset == 0 {
            return self.upload_file(path, data);
        }
        let mut cur = self
            .read_archive_cap(path, UNDO_MAX_BYTES as usize)
            .unwrap_or_default();
        apply_range_write(&mut cur, offset, data);
        self.upload_file(path, &cur)
    }

    fn create_dir(&self, path: &Path) -> Result<(), RemoteError> {
        self.ensure_writable()?;
        let p = path.to_string_lossy().replace('\\', "/");
        self.exec_ok(&["mkdir", "-p", &p])
    }

    fn remove_permanent(&self, path: &Path) -> Result<(), RemoteError> {
        self.ensure_writable()?;
        let p = path.to_string_lossy().replace('\\', "/");
        self.exec_ok(&["rm", "-f", &p])
    }

    fn remove_dir(&self, path: &Path) -> Result<(), RemoteError> {
        self.ensure_writable()?;
        let p = path.to_string_lossy().replace('\\', "/");
        self.exec_ok(&["rmdir", &p])
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<(), RemoteError> {
        self.ensure_writable()?;
        let a = from.to_string_lossy().replace('\\', "/");
        let b = to.to_string_lossy().replace('\\', "/");
        self.exec_ok(&["mv", &a, &b])
    }

    fn list_truncated(&self) -> bool {
        self.truncated.load(Ordering::Relaxed)
    }

    fn read(&self, path: &Path) -> Result<Vec<u8>, RemoteError> {
        let meta = self.metadata(path)?;
        if meta.is_dir {
            return Err(RemoteError::Other(format!(
                "是目录，不能读取: {}",
                path.display()
            )));
        }
        if meta.size > PREVIEW_LIMIT as u64 {
            return Err(RemoteError::Other(format!(
                "文件大小 {} 超过预览上限 {} 字节（仅显示元数据）",
                meta.size, PREVIEW_LIMIT
            )));
        }
        if self.running
            && let Ok(data) = self.read_exec(path)
        {
            return Ok(data);
        }
        let data = self.read_archive_cap(path, PREVIEW_LIMIT)?;
        Ok(data)
    }

    fn read_range(&self, path: &Path, offset: u64, len: u64) -> Result<Vec<u8>, RemoteError> {
        if len == 0 {
            return Ok(Vec::new());
        }
        let meta = self.metadata(path)?;
        if meta.is_dir {
            return Err(RemoteError::Other(format!(
                "是目录，不能读取: {}",
                path.display()
            )));
        }
        if self.running
            && let Ok(chunk) = self.read_range_exec(path, offset, len)
        {
            return Ok(chunk);
        }
        if meta.size > UNDO_MAX_BYTES {
            return Err(RemoteError::Other(format!(
                "只读容器文件 {} 字节超过上限 {}（无法范围读取）",
                meta.size, UNDO_MAX_BYTES
            )));
        }
        let data = self.read_archive_cap(path, meta.size as usize)?;
        let start = (offset as usize).min(data.len());
        let end = start.saturating_add(len as usize).min(data.len());
        Ok(data[start..end].to_vec())
    }

    fn metadata(&self, path: &Path) -> Result<RemoteMeta, RemoteError> {
        if self.running
            && let Ok(meta) = self.metadata_exec(path)
        {
            return Ok(meta);
        }
        self.metadata_archive(path)
    }

    fn is_read_only(&self) -> bool {
        !self.running
    }

    fn move_to_trash(&self, path: &Path) -> Result<std::path::PathBuf, RemoteError> {
        self.ensure_writable()?;
        let base = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "item".to_owned());
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let trash = PathBuf::from(format!("/tmp/rvifm-trash/{base}.rvt{nanos}"));
        let dir = trash.parent().unwrap_or(Path::new("/tmp/rvifm-trash"));
        let dir_s = dir.to_string_lossy().replace('\\', "/");
        self.exec_ok(&["mkdir", "-p", &dir_s])?;
        let from = path.to_string_lossy().replace('\\', "/");
        let to = trash.to_string_lossy().replace('\\', "/");
        self.exec_ok(&["mv", &from, &to])?;
        Ok(trash)
    }

    fn restore_from_trash(&self, trash_path: &Path, orig: &Path) -> Result<(), RemoteError> {
        self.ensure_writable()?;
        let from = trash_path.to_string_lossy().replace('\\', "/");
        let to = orig.to_string_lossy().replace('\\', "/");
        self.exec_ok(&["mv", &from, &to])
    }
}

/// DOCKER-UI-11：sudo 容器管理操作（停止/重启/删除）——对齐常规确认操作。
pub(crate) fn sudo_container_action(name: &str, action: &str) -> Result<(), RemoteError> {
    if !valid_container_ref(name) {
        return Err(RemoteError::Other(format!("非法容器名: {name:?}")));
    }
    let args: Vec<&str> = match action {
        "stop" => vec!["stop", name],
        "restart" => vec!["restart", name],
        "remove" => vec!["rm", "-f", name],
        _ => return Err(RemoteError::Other(format!("未知容器操作: {action}"))),
    };
    sudo_docker_checked(&args).map(|_| ())
}

/// DOCKER-UI-11：sudo 容器只读详情（`docker inspect` JSON → 与常规同结构）。
pub(crate) fn sudo_container_detail_base(name: &str) -> Result<DockerContainerDetail, RemoteError> {
    if !valid_container_ref(name) {
        return Err(RemoteError::Other(format!("非法容器名: {name:?}")));
    }
    let out = sudo_docker_checked(&["inspect", name])?;
    parse_sudo_inspect(name, &String::from_utf8_lossy(&out.stdout))
}

pub(crate) fn fill_sudo_detail_runtime(detail: &mut DockerContainerDetail, name: &str) {
    if let Ok(lines) = sudo_container_logs_snapshot(name, 200) {
        detail.logs = lines;
    }
}

pub(crate) fn sudo_container_logs_snapshot(
    name: &str,
    tail: usize,
) -> Result<Vec<String>, RemoteError> {
    if !valid_container_ref(name) {
        return Err(RemoteError::Other(format!("非法容器名: {name:?}")));
    }
    let tail = validate_log_tail(tail).map_err(RemoteError::Other)?;
    let tail_s = tail.to_string();
    let out = sudo_docker_checked(&["logs", "--timestamps", "--tail", &tail_s, name])?;
    let mut combined = out.stdout;
    // docker/podman 日志 stderr 也是容器 stderr；保留顺序近似（合并后统一分行）。
    // podman-docker 包装器会在 stderr 打印 "Emulate Docker CLI using podman"，
    // 这不是容器日志，过滤掉避免污染内嵌日志快照。
    let stderr_text = String::from_utf8_lossy(&out.stderr);
    let stderr_filtered: String = stderr_text
        .lines()
        .filter(|l| !l.contains("Emulate Docker CLI using podman"))
        .collect::<Vec<_>>()
        .join("\n");
    if !stderr_filtered.is_empty() {
        if !combined.is_empty() && !combined.ends_with(b"\n") {
            combined.push(b'\n');
        }
        combined.extend_from_slice(stderr_filtered.as_bytes());
    }
    Ok(collect_log_lines(
        vec![String::from_utf8_lossy(&combined).into_owned()],
        tail,
    ))
}

fn json_nested<'a>(v: &'a serde_json::Value, keys: &[&str]) -> Option<&'a serde_json::Value> {
    let mut cur = v;
    for k in keys {
        cur = cur.get(*k)?;
    }
    Some(cur)
}

fn json_s(v: &serde_json::Value, keys: &[&str]) -> String {
    keys.iter()
        .find_map(|k| v.get(*k).and_then(|x| x.as_str()))
        .map(str::to_owned)
        .unwrap_or_default()
}

fn parse_sudo_inspect(name: &str, raw: &str) -> Result<DockerContainerDetail, RemoteError> {
    let val: serde_json::Value = serde_json::from_str(raw)
        .map_err(|e| RemoteError::Other(format!("sudo docker inspect JSON 解析失败: {e}")))?;
    let obj = if let serde_json::Value::Array(arr) = &val {
        arr.first()
            .ok_or_else(|| RemoteError::NotFound(format!("容器不存在: {name}")))?
    } else {
        &val
    };
    if !obj.is_object() {
        return Err(RemoteError::Other(
            "sudo docker inspect 输出非容器对象".to_owned(),
        ));
    }
    let id = json_s(obj, &["Id", "ID"]);
    let detail_name = {
        let s = json_s(obj, &["Name"]);
        let s = s.trim_start_matches('/');
        if s.is_empty() {
            name.to_owned()
        } else {
            s.to_owned()
        }
    };
    let state = obj.get("State").cloned().unwrap_or_default();
    let status_raw = json_s(&state, &["Status"]);
    let status = if status_raw.is_empty() {
        json_s(obj, &["Status"])
    } else {
        status_raw
    };
    let running = state
        .get("Running")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let exit_code = state.get("ExitCode").and_then(|v| v.as_i64());
    let oom_killed = state
        .get("OOMKilled")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let health = json_nested(&state, &["Health", "Status"])
        .and_then(|v| v.as_str())
        .map(str::to_owned);
    let config = obj.get("Config").cloned().unwrap_or_default();
    let image = json_s(&config, &["Image"]);
    let mut cmd_parts: Vec<String> = Vec::new();
    for key in ["Entrypoint", "Cmd"] {
        match config.get(key) {
            Some(serde_json::Value::Array(arr)) => {
                for x in arr {
                    if let Some(s) = x.as_str() {
                        cmd_parts.push(s.to_owned());
                    }
                }
            }
            Some(serde_json::Value::String(s)) => cmd_parts.push(s.clone()),
            _ => {}
        }
    }
    let host = obj.get("HostConfig").cloned().unwrap_or_default();
    let restart_policy = json_nested(&host, &["RestartPolicy", "Name"])
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("no")
        .to_owned();
    let restart_count = obj
        .get("RestartCount")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    let created = crate::remote::docker::parse_created_cli(&json_s(obj, &["Created"]));
    let size_rw = obj.get("SizeRw").and_then(|v| v.as_i64());
    let mounts = obj
        .get("Mounts")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .map(|m| DockerMountInfo {
                    source: json_s(m, &["Source"]),
                    target: json_s(m, &["Destination"]),
                    typ: json_s(m, &["Type"]),
                    rw: m.get("RW").and_then(|v| v.as_bool()).unwrap_or(true),
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let net = json_nested(obj, &["NetworkSettings"])
        .cloned()
        .unwrap_or_default();
    let mut ports: Vec<DockerPortInfo> = Vec::new();
    if let Some(serde_json::Value::Object(pm)) = net.get("Ports") {
        let mut keys: Vec<&String> = pm.keys().collect();
        keys.sort();
        for key in keys {
            let (cport, proto) = key
                .split_once('/')
                .map(|(p, proto)| (p.parse::<u16>().unwrap_or(0), proto.to_owned()))
                .unwrap_or((key.parse::<u16>().unwrap_or(0), "tcp".to_owned()));
            match pm.get(key).and_then(|v| v.as_array()) {
                Some(bindings) if !bindings.is_empty() => {
                    for b in bindings {
                        ports.push(DockerPortInfo {
                            host_ip: json_s(b, &["HostIp"]),
                            host_port: json_s(b, &["HostPort"]),
                            container_port: cport,
                            proto: proto.clone(),
                        });
                    }
                }
                _ => ports.push(DockerPortInfo {
                    host_ip: String::new(),
                    host_port: String::new(),
                    container_port: cport,
                    proto,
                }),
            }
        }
    }
    let mut networks: Vec<DockerNetworkInfo> = net
        .get("Networks")
        .and_then(|v| v.as_object())
        .map(|map| {
            map.iter()
                .map(|(n, ep)| DockerNetworkInfo {
                    name: n.clone(),
                    ip: json_s(ep, &["IPAddress"]),
                    gateway: json_s(ep, &["Gateway"]),
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    networks.sort_by(|a, b| a.name.cmp(&b.name));
    let state_text = if !status.is_empty() {
        status.clone()
    } else if running {
        "running".to_owned()
    } else {
        "exited".to_owned()
    };
    Ok(DockerContainerDetail {
        name: detail_name,
        id,
        status: state_text.clone(),
        run_state: classify_state_str(&state_text),
        image,
        created,
        size_rw,
        restart_policy,
        restart_count,
        exit_code,
        command: cmd_parts.join(" "),
        health,
        oom_killed,
        cpu_percent: None,
        mem_used: None,
        mem_limit: None,
        pids: None,
        net_rx_rate: None,
        net_tx_rate: None,
        blk_read_rate: None,
        blk_write_rate: None,
        throttled: None,
        mounts,
        ports,
        networks,
        logs: Vec::new(),
    })
}

/// 连接探测得到的 Docker 客户端与桥接运行时。
pub(crate) struct DockerClient {
    docker: Docker,
    runtime: tokio::runtime::Runtime,
}

impl std::fmt::Debug for DockerClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DockerClient").finish_non_exhaustive()
    }
}

impl DockerClient {
    /// 连接本机 Docker daemon 并 `ping` 探测可达性/权限。
    /// 失败返回可读 [`RemoteError`]（连接失败 / 权限不足）。
    pub(crate) fn connect() -> Result<Self, RemoteError> {
        let docker = Docker::connect_with_local_defaults().map_err(|e| {
            RemoteError::Connect(format!(
                "Docker daemon 客户端初始化失败（检查 DOCKER_HOST）: {e}"
            ))
        })?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| RemoteError::Other(format!("tokio runtime 启动失败: {e}")))?;
        let start = std::time::Instant::now();
        let res = runtime.block_on(async {
            tokio::time::timeout(
                std::time::Duration::from_secs(DOCKER_CALL_TIMEOUT_SECS),
                docker.ping(),
            )
            .await
        });
        let dur_ms = start.elapsed().as_secs_f64() * 1000.0;
        match res {
            Ok(Ok(_)) => crate::perf_log::docker_stage("docker_connect_ping", dur_ms, false),
            Ok(Err(e)) => {
                crate::perf_log::docker_stage("docker_connect_ping", dur_ms, false);
                return Err(classify_docker_error(&e));
            }
            Err(_) => {
                crate::perf_log::docker_stage("docker_connect_ping", dur_ms, true);
                return Err(RemoteError::Timeout(format!(
                    "Docker connect/ping 超时（{DOCKER_CALL_TIMEOUT_SECS}s）"
                )));
            }
        }
        Ok(Self { docker, runtime })
    }

    /// bollard 客户端句柄。
    pub(crate) fn docker(&self) -> &Docker {
        &self.docker
    }

    /// 在桥接运行时上执行异步 Docker 调用（无超时；仅保留给通用桥接）。
    pub(crate) fn block_on<F: std::future::Future>(&self, f: F) -> F::Output {
        self.runtime.block_on(f)
    }

    /// DOCKER-ASYNC-2/3：带统一超时与 `RVIFM_PERF_LOG` 阶段打点的调用。
    /// 超时返回 `RemoteError::Timeout`，不挂起 UI 线程。
    fn timed<F: std::future::Future>(
        &self,
        stage: &'static str,
        fut: F,
    ) -> Result<F::Output, RemoteError> {
        self.timed_secs(stage, DOCKER_CALL_TIMEOUT_SECS, fut)
    }

    fn timed_secs<F: std::future::Future>(
        &self,
        stage: &'static str,
        secs: u64,
        fut: F,
    ) -> Result<F::Output, RemoteError> {
        let start = std::time::Instant::now();
        // timeout 必须在 runtime 上下文内构造（tokio timer reactor 要求）。
        let res = self.runtime.block_on(async {
            tokio::time::timeout(std::time::Duration::from_secs(secs), fut).await
        });
        let dur_ms = start.elapsed().as_secs_f64() * 1000.0;
        match res {
            Ok(out) => {
                crate::perf_log::docker_stage(stage, dur_ms, false);
                Ok(out)
            }
            Err(_) => {
                crate::perf_log::docker_stage(stage, dur_ms, true);
                Err(RemoteError::Timeout(format!(
                    "Docker {stage} 超时（{secs}s）"
                )))
            }
        }
    }

    /// `timed` + bollard 错误分类（供直接返回 `Result<T, bollard::Error>` 的调用使用）。
    fn timed_call<T, F>(&self, stage: &'static str, fut: F) -> Result<T, RemoteError>
    where
        F: std::future::Future<Output = Result<T, bollard::errors::Error>>,
    {
        self.timed(stage, fut)?
            .map_err(|e| classify_docker_error(&e))
    }

    /// DOCKER-UI-2：停止容器（已停止按成功处理）。
    pub(crate) fn stop_container(&self, name: &str) -> Result<(), RemoteError> {
        let options = bollard::query_parameters::StopContainerOptionsBuilder::default().build();
        self.timed_call(
            "docker_stop",
            self.docker.stop_container(name, Some(options)),
        )
        .map(|_| ())
    }

    /// DOCKER-UI-3：重启容器。
    pub(crate) fn restart_container(&self, name: &str) -> Result<(), RemoteError> {
        let options = bollard::query_parameters::RestartContainerOptionsBuilder::default().build();
        self.timed_call(
            "docker_restart",
            self.docker.restart_container(name, Some(options)),
        )
        .map(|_| ())
    }

    /// DOCKER-UI-2：强制删除容器（调用方先 stop；不清理卷）。
    pub(crate) fn remove_container(&self, name: &str) -> Result<(), RemoteError> {
        let options = bollard::query_parameters::RemoveContainerOptionsBuilder::default()
            .force(true)
            .build();
        self.timed_call(
            "docker_remove",
            self.docker.remove_container(name, Some(options)),
        )
    }

    /// 列出全部容器（运行中 + 已停止），供 `:docker` 选择器使用。
    pub(crate) fn list_containers(&self) -> Result<Vec<DockerContainer>, RemoteError> {
        use bollard::query_parameters::ListContainersOptionsBuilder;
        let options = ListContainersOptionsBuilder::default()
            .all(true)
            .size(true)
            .build();
        let summaries = self.timed_call(
            "docker_list_containers",
            self.docker.list_containers(Some(options)),
        )?;
        Ok(summaries
            .into_iter()
            .map(|c| {
                let id = c.id.unwrap_or_default();
                let name = c
                    .names
                    .unwrap_or_default()
                    .first()
                    .map(|n| n.trim_start_matches('/').to_owned())
                    .unwrap_or_else(|| id.chars().take(12).collect());
                let state_text = c
                    .state
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| c.status.clone().unwrap_or_default());
                DockerContainer {
                    name,
                    id,
                    status: c.status.unwrap_or_else(|| "unknown".to_owned()),
                    image: c.image.unwrap_or_default(),
                    created: c.created.unwrap_or(0),
                    size_rw: c.size_rw,
                    run_state: classify_state_str(&state_text),
                    source: ContainerSource::Regular,
                }
            })
            .collect())
    }

    /// DOCKER-UI-3：读取最近 `tail` 行日志（含时间戳），供 `w` 预览与 `L` 兜底快照。
    pub(crate) fn logs_snapshot(
        &self,
        name: &str,
        tail: usize,
    ) -> Result<Vec<String>, RemoteError> {
        use bollard::query_parameters::LogsOptionsBuilder;
        use futures_util::StreamExt;
        let tail = validate_log_tail(tail).map_err(RemoteError::Other)?;
        let options = LogsOptionsBuilder::default()
            .stdout(true)
            .stderr(true)
            .timestamps(true)
            .follow(false)
            .tail(&tail.to_string())
            .build();
        let mut stream = self.docker.logs(name, Some(options));
        let msgs = self.timed("docker_logs_snapshot", async {
            let mut out = Vec::new();
            while let Some(item) = stream.next().await {
                let item = item.map_err(|e| classify_docker_error(&e))?;
                out.push(item.to_string());
            }
            Ok::<Vec<String>, RemoteError>(out)
        })??;
        Ok(collect_log_lines(msgs, tail))
    }

    /// DOCKER-UI-4-2：容器 stats 短采样（两次样本间隔约 1 秒），用于 CPU% 与瞬时 I/O 速率；
    /// 其余字段取第二样本。失败时调用方忽略，预览仍可用 inspect 数据。
    pub(crate) fn container_stats_snapshot(
        &self,
        name: &str,
    ) -> Result<DockerStatsSnapshot, RemoteError> {
        use bollard::query_parameters::StatsOptionsBuilder;
        use futures_util::StreamExt;
        let options = StatsOptionsBuilder::default()
            .stream(true)
            .one_shot(false)
            .build();
        let mut stream = self.docker.stats(name, Some(options));
        let start = std::time::Instant::now();
        let first = self
            .timed("docker_stats_sample", async { stream.next().await })?
            .ok_or_else(|| RemoteError::Other("stats 流为空".to_owned()))?
            .map_err(|e| classify_docker_error(&e))?;
        std::thread::sleep(std::time::Duration::from_millis(200));
        let second = self
            .timed("docker_stats_sample", async { stream.next().await })?
            .ok_or_else(|| RemoteError::Other("stats 第二样本缺失".to_owned()))?
            .map_err(|e| classify_docker_error(&e))?;
        let elapsed = start.elapsed().as_secs_f64().max(0.2);
        let net_rx_delta = sum_net_bytes(&second, true).saturating_sub(sum_net_bytes(&first, true));
        let net_tx_delta =
            sum_net_bytes(&second, false).saturating_sub(sum_net_bytes(&first, false));
        let blk_r_delta =
            sum_blk_bytes(&second, "Read").saturating_sub(sum_blk_bytes(&first, "Read"));
        let blk_w_delta =
            sum_blk_bytes(&second, "Write").saturating_sub(sum_blk_bytes(&first, "Write"));
        Ok(DockerStatsSnapshot {
            cpu_percent: cpu_percent_from_stats(&first, &second),
            mem_used: mem_used_from_stats(&second),
            mem_limit: second.memory_stats.as_ref().and_then(|m| m.limit),
            pids: second.pids_stats.as_ref().and_then(|p| p.current),
            net_rx_rate: Some((net_rx_delta as f64 / elapsed) as u64),
            net_tx_rate: Some((net_tx_delta as f64 / elapsed) as u64),
            blk_read_rate: Some((blk_r_delta as f64 / elapsed) as u64),
            blk_write_rate: Some((blk_w_delta as f64 / elapsed) as u64),
            throttled: second
                .cpu_stats
                .as_ref()
                .and_then(|c| c.throttling_data.as_ref())
                .and_then(|t| t.throttled_periods),
        })
    }

    /// DOCKER-VIEW-POLISH-2：仅 inspect 的基础详情（约 1ms），先出首屏。
    pub(crate) fn container_detail_base(
        &self,
        name: &str,
    ) -> Result<DockerContainerDetail, RemoteError> {
        let info = self
            .timed(
                "docker_inspect_container",
                self.docker.inspect_container(name, None),
            )?
            .map_err(|e| match &e {
                bollard::errors::Error::DockerResponseServerError {
                    status_code: 404, ..
                } => RemoteError::NotFound(format!("容器不存在: {name}")),
                _ => classify_docker_error(&e),
            })?;
        let state = info.state.clone().unwrap_or_default();
        let health = state
            .health
            .as_ref()
            .and_then(|h| h.status.map(|s| s.to_string()));
        let oom_killed = state.oom_killed.unwrap_or(false);
        let status_text = state
            .status
            .map(|s| s.to_string())
            .unwrap_or_else(|| "unknown".to_owned());
        let config = info.config.clone().unwrap_or_default();
        let host = info.host_config.clone().unwrap_or_default();
        let net = info.network_settings.clone().unwrap_or_default();
        let mut command_parts: Vec<String> = Vec::new();
        if let Some(ep) = config.entrypoint.as_ref() {
            command_parts.extend(ep.iter().cloned());
        }
        if let Some(cmd) = config.cmd.as_ref() {
            command_parts.extend(cmd.iter().cloned());
        }
        if command_parts.is_empty() {
            if let Some(p) = info.path.as_ref() {
                command_parts.push(p.clone());
            }
            if let Some(args) = info.args.as_ref() {
                command_parts.extend(args.iter().cloned());
            }
        }
        let mounts = info
            .mounts
            .unwrap_or_default()
            .into_iter()
            .map(|m| DockerMountInfo {
                source: m.source.unwrap_or_default(),
                target: m.destination.unwrap_or_default(),
                typ: m.typ.map(|t| t.to_string()).unwrap_or_default(),
                rw: m.rw.unwrap_or(true),
            })
            .collect::<Vec<_>>();
        let mut ports: Vec<DockerPortInfo> = Vec::new();
        if let Some(pm) = net.ports.as_ref() {
            let mut keys: Vec<&String> = pm.keys().collect();
            keys.sort();
            for key in keys {
                let (cport, proto) = key
                    .split_once('/')
                    .map(|(p, proto)| (p.parse::<u16>().unwrap_or(0), proto.to_owned()))
                    .unwrap_or((key.parse::<u16>().unwrap_or(0), "tcp".to_owned()));
                match pm.get(key).and_then(|v| v.as_ref()) {
                    Some(bindings) if !bindings.is_empty() => {
                        for b in bindings {
                            ports.push(DockerPortInfo {
                                host_ip: b.host_ip.clone().unwrap_or_default(),
                                host_port: b.host_port.clone().unwrap_or_default(),
                                container_port: cport,
                                proto: proto.clone(),
                            });
                        }
                    }
                    _ => ports.push(DockerPortInfo {
                        host_ip: String::new(),
                        host_port: String::new(),
                        container_port: cport,
                        proto,
                    }),
                }
            }
        }
        let mut networks: Vec<DockerNetworkInfo> = net
            .networks
            .unwrap_or_default()
            .into_iter()
            .map(|(n, ep)| DockerNetworkInfo {
                name: n,
                ip: ep.ip_address.unwrap_or_default(),
                gateway: ep.gateway.unwrap_or_default(),
            })
            .collect();
        networks.sort_by(|a, b| a.name.cmp(&b.name));
        let restart_policy = host
            .restart_policy
            .as_ref()
            .and_then(|p| p.name.map(|n| n.to_string()))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "no".to_owned());
        Ok(DockerContainerDetail {
            name: info
                .name
                .map(|n| n.trim_start_matches('/').to_owned())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| name.to_owned()),
            id: info.id.unwrap_or_default(),
            status: status_text.clone(),
            run_state: classify_state_str(&status_text),
            image: config.image.clone().unwrap_or_default(),
            created: parse_created_secs(&info.created.unwrap_or_default()),
            size_rw: info.size_rw,
            restart_policy,
            restart_count: info.restart_count.unwrap_or(0),
            exit_code: state.exit_code,
            command: command_parts.join(" "),
            health,
            oom_killed,
            cpu_percent: None,
            mem_used: None,
            mem_limit: None,
            pids: None,
            net_rx_rate: None,
            net_tx_rate: None,
            blk_read_rate: None,
            blk_write_rate: None,
            throttled: None,
            mounts,
            ports,
            networks,
            logs: Vec::new(),
        })
    }

    /// DOCKER-VIEW-POLISH-2：后台补齐 logs 快照与 stats（stats 约 1s，不阻塞首屏）。
    pub(crate) fn fill_detail_runtime(&self, detail: &mut DockerContainerDetail, name: &str) {
        detail.logs = self.logs_snapshot(name, 200).unwrap_or_default();
        let stats = if detail.run_state == ContainerRunState::Running {
            self.container_stats_snapshot(name).ok()
        } else {
            None
        };
        if let Some(s) = stats {
            detail.cpu_percent = s.cpu_percent;
            detail.mem_used = s.mem_used;
            detail.mem_limit = s.mem_limit;
            detail.pids = s.pids;
            detail.net_rx_rate = s.net_rx_rate;
            detail.net_tx_rate = s.net_tx_rate;
            detail.blk_read_rate = s.blk_read_rate;
            detail.blk_write_rate = s.blk_write_rate;
            detail.throttled = s.throttled;
        }
    }

    /// DOCKER-UI-3：完整只读详情（inspect + logs + stats）。
    pub(crate) fn container_detail(
        &self,
        name: &str,
    ) -> Result<DockerContainerDetail, RemoteError> {
        let mut detail = self.container_detail_base(name)?;
        self.fill_detail_runtime(&mut detail, name);
        Ok(detail)
    }
}

// ── DOCKER-UI-10：三种列表读取模式与 sudo CLI JSON 解析 ───────────────────

/// 固定 sudo CLI 参数（不经 shell、不拼接用户输入）。
fn sudo_ps_args() -> Vec<&'static str> {
    vec!["ps", "-a", "--no-trunc", "--size", "--format", "json"]
}

/// sudo `-n` stderr 是否表示需要密码/交互终端（Locale 固定 C）。
pub(crate) fn sudo_needs_password(stderr: &str) -> bool {
    let s = stderr.to_ascii_lowercase();
    [
        "password is required",
        "a terminal is required",
        "no tty present",
        "askpass",
        "需要密码",
    ]
    .iter()
    .any(|m| s.contains(m))
}

fn compact_stderr(stderr: &str) -> String {
    let text = stderr.trim();
    if text.is_empty() {
        return "无错误输出".to_owned();
    }
    text.lines()
        .take(4)
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" | ")
}

enum SudoListResult {
    Ready(Vec<DockerContainer>),
    PasswordRequired,
}

#[cfg(unix)]
fn sudo_containers(password: Option<&str>) -> Result<SudoListResult, String> {
    let args = sudo_ps_args();
    let output = match password {
        Some(pw) => crate::privilege::sudo_capture_with_password("docker", &args, pw)?,
        None => std::process::Command::new("sudo")
            .arg("-n")
            .arg("docker")
            .args(&args)
            .env("LC_ALL", "C")
            .env("LANG", "C")
            .stdin(std::process::Stdio::inherit())
            .output()
            .map_err(|e| format!("docker: sudo 启动失败: {e}"))?,
    };
    if output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let containers = parse_ps_json(&stdout, ContainerSource::Sudo)?;
        Ok(SudoListResult::Ready(containers))
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        if password.is_none() && sudo_needs_password(&stderr) {
            Ok(SudoListResult::PasswordRequired)
        } else {
            Err(format!(
                "docker: sudo docker ps 失败（{}）: {}",
                output.status,
                compact_stderr(&stderr)
            ))
        }
    }
}

#[cfg(not(unix))]
fn sudo_containers(_password: Option<&str>) -> Result<SudoListResult, String> {
    Err("docker: sudo 读取容器列表仅支持 Unix（Linux/macOS）".to_owned())
}

fn regular_containers() -> Result<Vec<DockerContainer>, String> {
    DockerClient::connect()
        .and_then(|cl| cl.list_containers())
        .map_err(|e| format!("docker: {e}"))
}

/// DOCKER-UI-10：按模式后台加载容器列表（纯后端调用，可在工作线程执行）。
pub(crate) fn load_containers_for_mode(
    mode: DockerListMode,
    password: Option<&str>,
) -> Result<DockerLoadOutcome, String> {
    match mode {
        DockerListMode::Regular => {
            let containers = regular_containers()?;
            Ok(DockerLoadOutcome::Ready { mode, containers })
        }
        DockerListMode::Sudo => match sudo_containers(password)? {
            SudoListResult::Ready(containers) => Ok(DockerLoadOutcome::Ready { mode, containers }),
            SudoListResult::PasswordRequired => {
                Ok(DockerLoadOutcome::SudoPasswordRequired { mode })
            }
        },
        DockerListMode::Merge => {
            let containers = regular_containers()?;
            match sudo_containers(password)? {
                SudoListResult::Ready(sudo) => Ok(DockerLoadOutcome::Ready {
                    mode,
                    containers: merge_container_lists(containers, sudo),
                }),
                SudoListResult::PasswordRequired => {
                    Ok(DockerLoadOutcome::SudoPasswordRequired { mode })
                }
            }
        }
    }
}

/// FIX-DOCKER-MERGE-1：merge 按容器 `id`（空 ID 回退 `name`）去重，
/// Regular 在前且优先；Docker 同 daemon 不重复显示，Podman rootless/rootful
/// 各自独有的容器仍保留并带 `U`/`S` 来源标识。
pub(crate) fn merge_container_lists(
    regular: Vec<DockerContainer>,
    sudo: Vec<DockerContainer>,
) -> Vec<DockerContainer> {
    let dedupe_key = |c: &DockerContainer| -> String {
        if c.id.is_empty() {
            format!("name:{}", c.name)
        } else {
            format!("id:{}", c.id)
        }
    };
    let mut merged = regular;
    let mut seen: std::collections::HashSet<String> = merged.iter().map(dedupe_key).collect();
    for c in sudo {
        if seen.insert(dedupe_key(&c)) {
            merged.push(c);
        }
    }
    merged
}

fn json_field<'a>(value: &'a serde_json::Value, keys: &[&str]) -> Option<&'a serde_json::Value> {
    let obj = value.as_object()?;
    for key in keys {
        if let Some(v) = obj.get(*key) {
            return Some(v);
        }
    }
    obj.iter()
        .find(|(k, _)| keys.iter().any(|want| k.eq_ignore_ascii_case(want)))
        .map(|(_, v)| v)
}

fn json_field_string(value: &serde_json::Value, keys: &[&str]) -> Option<String> {
    match json_field(value, keys)? {
        serde_json::Value::String(s) => {
            let s = s.trim();
            (!s.is_empty()).then(|| s.to_owned())
        }
        serde_json::Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn json_field_name(value: &serde_json::Value) -> Option<String> {
    let raw = match json_field(value, &["Names", "Name"])? {
        serde_json::Value::Array(arr) => arr.iter().find_map(|x| x.as_str())?,
        serde_json::Value::String(s) => s.split(',').next().unwrap_or(""),
        _ => return None,
    };
    let name = raw.trim().trim_start_matches('/').trim();
    (!name.is_empty()).then(|| name.to_owned())
}

fn parse_created_cli(raw: &str) -> i64 {
    let s = raw.trim();
    if s.is_empty() {
        return 0;
    }
    if let Ok(ts) = s.parse::<jiff::Timestamp>() {
        return ts.as_second();
    }
    // Docker CLI `CreatedAt` 形态：`YYYY-MM-DD HH:MM:SS +ZZZZ TZ`。
    let mut parts = s.split_whitespace();
    let (Some(date), Some(time)) = (parts.next(), parts.next()) else {
        return 0;
    };
    let mut dp = date.split('-');
    let mut tp = time.split(':');
    let parsed = (
        dp.next().and_then(|x| x.parse::<i16>().ok()),
        dp.next().and_then(|x| x.parse::<i8>().ok()),
        dp.next().and_then(|x| x.parse::<i8>().ok()),
        tp.next().and_then(|x| x.parse::<i8>().ok()),
        tp.next().and_then(|x| x.parse::<i8>().ok()),
        tp.next().and_then(|x| x.parse::<i8>().ok()),
    );
    let (Some(y), Some(mo), Some(d), Some(h), Some(mi), Some(se)) = parsed else {
        return 0;
    };
    let offset_secs = parts.next().map(parse_tz_offset).unwrap_or(0);
    let Ok(dt) = jiff::civil::DateTime::new(y, mo, d, h, mi, se, 0) else {
        return 0;
    };
    let Ok(zoned) = dt.to_zoned(jiff::tz::TimeZone::UTC) else {
        return 0;
    };
    zoned.timestamp().as_second() - offset_secs
}

fn parse_tz_offset(raw: &str) -> i64 {
    let t = raw.trim();
    if t == "UTC" || t == "GMT" || t == "Z" {
        return 0;
    }
    let Some(sign) = t.chars().next().filter(|c| *c == '+' || *c == '-') else {
        return 0;
    };
    let digits: String = t
        .chars()
        .skip(1)
        .take_while(|c| c.is_ascii_digit())
        .collect();
    if digits.len() < 4 {
        return 0;
    }
    let hours: i64 = digits[0..2].parse().unwrap_or(0);
    let mins: i64 = digits[2..4].parse().unwrap_or(0);
    let secs = hours * 3600 + mins * 60;
    if sign == '-' { -secs } else { secs }
}

fn json_field_created(value: &serde_json::Value) -> i64 {
    let Some(v) = json_field(value, &["CreatedAt", "Created", "CreatedTime"]) else {
        return 0;
    };
    match v {
        serde_json::Value::Number(n) => {
            let raw = n.as_i64().unwrap_or(0);
            if raw > 100_000_000_000 {
                raw / 1_000_000_000
            } else {
                raw
            }
        }
        serde_json::Value::String(s) => parse_created_cli(s),
        _ => 0,
    }
}

fn parse_cli_size(raw: &str) -> Option<i64> {
    let first = raw.trim().trim_matches('"').split_whitespace().next()?;
    let mut num = String::new();
    let mut unit = String::new();
    for ch in first.chars() {
        if ch.is_ascii_digit() || ch == '.' || (ch == '-' && num.is_empty() && unit.is_empty()) {
            if unit.is_empty() {
                num.push(ch);
            }
        } else if ch.is_ascii_alphabetic() {
            unit.push(ch);
        }
    }
    let val: f64 = num.parse().ok()?;
    if val < 0.0 {
        return None;
    }
    let mult = match unit.to_ascii_lowercase().as_str() {
        "" | "b" => 1.0,
        "k" | "kb" => 1_000.0,
        "m" | "mb" => 1_000_000.0,
        "g" | "gb" => 1_000_000_000.0,
        "t" | "tb" => 1_000_000_000_000.0,
        "ki" | "kib" => 1024.0,
        "mi" | "mib" => 1024.0 * 1024.0,
        "gi" | "gib" => 1024.0 * 1024.0 * 1024.0,
        "ti" | "tib" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    Some((val * mult).round() as i64)
}

fn json_field_size(value: &serde_json::Value) -> Option<i64> {
    let v = json_field(value, &["SizeRw", "sizeRw", "Size", "size"])?;
    match v {
        serde_json::Value::Number(n) => n
            .as_u64()
            .map(|x| x as i64)
            .or_else(|| n.as_i64())
            .filter(|x| *x >= 0),
        serde_json::Value::String(s) => parse_cli_size(s),
        serde_json::Value::Object(obj) => {
            let nested = serde_json::Value::Object(obj.clone());
            json_field(&nested, &["RwSize", "rwSize", "Size", "size"]).and_then(|x| match x {
                serde_json::Value::Number(n) => n
                    .as_u64()
                    .map(|v| v as i64)
                    .or_else(|| n.as_i64())
                    .filter(|v| *v >= 0),
                serde_json::Value::String(s) => parse_cli_size(s),
                _ => None,
            })
        }
        _ => None,
    }
}

fn parse_ps_container(
    value: &serde_json::Value,
    source: ContainerSource,
) -> Option<DockerContainer> {
    let id = json_field_string(value, &["ID", "Id"]).unwrap_or_default();
    let name = json_field_name(value)
        .or_else(|| (!id.is_empty()).then(|| id.chars().take(12).collect()))
        .filter(|n: &String| !n.is_empty())?;
    let status_raw = json_field_string(value, &["Status", "status"]);
    let state_raw = json_field_string(value, &["State", "state"]);
    let status = status_raw
        .clone()
        .or_else(|| state_raw.clone())
        .unwrap_or_else(|| "unknown".to_owned());
    let run_state = if let Some(state) = state_raw.as_deref() {
        classify_state_str(state)
    } else if let Some(st) = status_raw.as_deref() {
        let low = st.trim().to_ascii_lowercase();
        if low.starts_with("up") || low.contains("running") {
            ContainerRunState::Running
        } else if low.starts_with("exited")
            || low.starts_with("created")
            || low.starts_with("dead")
            || low.starts_with("stopped")
        {
            ContainerRunState::Stopped
        } else {
            ContainerRunState::Other
        }
    } else {
        ContainerRunState::Other
    };
    Some(DockerContainer {
        name,
        id,
        status,
        image: json_field_string(value, &["Image", "image"]).unwrap_or_default(),
        created: json_field_created(value),
        size_rw: json_field_size(value),
        run_state,
        source,
    })
}

/// 解析 `docker ps --format json`（数组或逐行 JSON，兼容 Podman 字段差异）。
pub(crate) fn parse_ps_json(
    raw: &str,
    source: ContainerSource,
) -> Result<Vec<DockerContainer>, String> {
    let text = raw.trim();
    if text.is_empty() {
        return Ok(Vec::new());
    }
    let mut items: Vec<serde_json::Value> = Vec::new();
    match serde_json::from_str::<serde_json::Value>(text) {
        Ok(serde_json::Value::Array(arr)) => items = arr,
        Ok(obj @ serde_json::Value::Object(_)) => items.push(obj),
        Ok(_) => return Err("docker: docker ps JSON 顶层既非数组也非对象".to_owned()),
        Err(_) => {
            for (i, line) in text.lines().enumerate() {
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                let v: serde_json::Value = serde_json::from_str(line)
                    .map_err(|e| format!("docker: docker ps JSON 第 {} 行解析失败: {e}", i + 1))?;
                match v {
                    serde_json::Value::Object(_) => items.push(v),
                    serde_json::Value::Array(arr) => items.extend(arr),
                    _ => return Err("docker: docker ps 输出包含非对象 JSON".to_owned()),
                }
            }
        }
    }
    let parsed_count = items.len();
    let containers: Vec<DockerContainer> = items
        .iter()
        .filter_map(|v| parse_ps_container(v, source))
        .collect();
    if parsed_count > 0 && containers.is_empty() {
        return Err("docker: docker ps JSON 缺少可识别容器字段".to_owned());
    }
    Ok(containers)
}

/// 把 bollard 错误分类为可读 [`RemoteError`]（DOCKER-CONTRACT §7）。
pub(crate) fn classify_docker_error(e: &bollard::errors::Error) -> RemoteError {
    match e {
        bollard::errors::Error::IOError { err }
            if err.kind() == std::io::ErrorKind::PermissionDenied =>
        {
            RemoteError::PermissionDenied(format!(
                "Docker socket 权限不足（确认当前用户可访问 /var/run/docker.sock 或 DOCKER_HOST）: {err}"
            ))
        }
        bollard::errors::Error::IOError { err } => RemoteError::Connect(format!(
            "Docker daemon 不可达（检查 DOCKER_HOST 或 socket 是否存在）: {err}"
        )),
        bollard::errors::Error::DockerResponseServerError {
            status_code,
            message,
        } => match status_code {
            401 | 403 => {
                RemoteError::PermissionDenied(format!("Docker daemon 拒绝访问: {message}"))
            }
            404 => RemoteError::NotFound(format!("Docker 对象不存在: {message}")),
            _ => RemoteError::Other(format!("Docker daemon 错误 {status_code}: {message}")),
        },
        bollard::errors::Error::RequestTimeoutError => {
            RemoteError::Timeout("Docker daemon 请求超时".to_owned())
        }
        other => RemoteError::Connect(format!("Docker daemon 连接失败: {other}")),
    }
}

/// remote 标识是否属于 Docker（`docker:<name>` 或 `sudo-docker:<name>`）。
pub(crate) fn is_docker_remote(remote: &str) -> bool {
    remote.starts_with(DOCKER_PREFIX) || remote.starts_with(SUDO_DOCKER_PREFIX)
}

/// 从 `docker:<name>` / `sudo-docker:<name>` 取容器名。
pub(crate) fn container_name(remote: &str) -> Option<&str> {
    remote
        .strip_prefix(SUDO_DOCKER_PREFIX)
        .or_else(|| remote.strip_prefix(DOCKER_PREFIX))
        .map(str::trim)
        .filter(|n| !n.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn docker_apply_range_write_preserves_all_1mib_upload_chunks() {
        // DOCKER-UPLOAD-UX-1：2.3 MiB 图片按 1 MiB 分块上传后不能只剩最后一块。
        const CHUNK: usize = 1024 * 1024;
        let full: Vec<u8> = (0..2_304_070usize).map(|i| (i % 251) as u8).collect();
        let mut cur = Vec::new();
        for (i, chunk) in full.chunks(CHUNK).enumerate() {
            apply_range_write(&mut cur, (i * CHUNK) as u64, chunk);
        }
        assert_eq!(cur.len(), full.len());
        assert_eq!(cur, full, "分块上传后内容必须逐字节一致");
    }

    #[test]
    fn docker_collect_capped_chunks_truncation_is_per_call_not_sticky() {
        // DOCKER-VIEW-POLISH-1：一次超限不得污染后续读/预览。
        let (first, truncated1) =
            collect_capped_chunks(vec![b"aaaa".to_vec(), b"bbbb".to_vec()], 5);
        assert!(truncated1);
        assert_eq!(first, b"aaaa");
        let (second, truncated2) = collect_capped_chunks(vec![b"cc".to_vec()], 5);
        assert!(!truncated2);
        assert_eq!(second, b"cc");
    }

    #[test]
    fn docker_preview_cap_allows_600k_image_and_rejects_oversize_or_dir() {
        // DOCKER-PREVIEW-FIX-3：600 KiB 图片可通过 16 MiB 预览副本上限。
        let image = RemoteMeta {
            size: 650 * 1024,
            mtime: 0,
            is_dir: false,
        };
        assert!(preview_cap_guard(&image, PREVIEW_COPY_LIMIT).is_ok());
        let oversize = RemoteMeta {
            size: PREVIEW_COPY_LIMIT as u64 + 1,
            mtime: 0,
            is_dir: false,
        };
        assert!(matches!(
            preview_cap_guard(&oversize, PREVIEW_COPY_LIMIT),
            Err(RemoteError::Other(_))
        ));
        let dir = RemoteMeta {
            size: 0,
            mtime: 0,
            is_dir: true,
        };
        assert!(preview_cap_guard(&dir, PREVIEW_COPY_LIMIT).is_err());
    }

    #[test]
    fn docker_harden_1_archive_truncation_message_readable() {
        let err = archive_cap_truncated_error(16 * 1024 * 1024);
        let text = err.to_string();
        assert!(text.contains("16 MiB"), "{text}");
        assert!(text.contains("仅显示元数据"), "{text}");
        let small = archive_cap_truncated_error(PREVIEW_LIMIT).to_string();
        assert!(small.contains("0.5 MiB"), "{small}");
    }

    #[test]
    fn docker_stat_format_has_no_embedded_nul_and_parses_stat_output() {
        // DOCKER-PREVIEW-FIX-1：argv 不得含真实 NUL；stat 输出按 NUL 分隔三个字段。
        assert!(
            !STAT_FORMAT.contains('\0'),
            "argv 含真实 NUL 会被 execve 截断"
        );
        assert!(STAT_FORMAT.contains(r"\0"));
        // stat -c r"%s\0%Y\0%F\0" 在 GNU/BusyBox 均输出字面 `\0` 分隔。
        let out = b"612345\\01798157092\\0Regular File\\0\n";
        let text = String::from_utf8_lossy(out);
        let mut fields = text.split("\\0");
        assert_eq!(fields.next().unwrap().parse::<u64>().unwrap(), 612345);
        assert_eq!(fields.next().unwrap().parse::<u64>().unwrap(), 1798157092);
        assert!(!fields.next().unwrap().starts_with("directory"));
    }

    #[test]
    fn docker_async_timed_call_times_out_with_readable_error() {
        // DOCKER-ASYNC-2：永不返回的 Docker future 在 5s 上限内降级为 Timeout，
        // 不挂起调用线程（纯 future 测试无需 daemon；macOS 上
        // connect_with_local_defaults 会因缺少 docker.sock 在构造期失败，
        // 故用无 socket 依赖的 HTTP 客户端句柄）。
        let docker = Docker::connect_with_http("127.0.0.1:1", 5, bollard::API_DEFAULT_VERSION)
            .expect("构造测试 Docker HTTP 客户端");
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("构造测试 tokio runtime");
        let client = DockerClient { docker, runtime };
        let t0 = std::time::Instant::now();
        let err = client
            .timed("docker_test_timeout", std::future::pending::<()>())
            .expect_err(" pend 的 future 必须超时");
        let elapsed = t0.elapsed();
        assert!(
            matches!(err, RemoteError::Timeout(_)),
            "应返回 Timeout: {err:?}"
        );
        assert!(
            elapsed >= std::time::Duration::from_secs(DOCKER_CALL_TIMEOUT_SECS),
            "不得提前超时: {elapsed:?}"
        );
        assert!(
            elapsed < std::time::Duration::from_secs(DOCKER_CALL_TIMEOUT_SECS + 2),
            "超时后必须及时返回: {elapsed:?}"
        );
    }

    #[test]
    fn docker_1_remote_prefix_and_container_name() {
        assert!(is_docker_remote("docker:web"));
        assert!(!is_docker_remote("sftp-web"));
        assert_eq!(container_name("docker:web"), Some("web"));
        assert_eq!(container_name("docker:"), None);
        assert_eq!(container_name("docker:  "), None);
        assert_eq!(container_name("web"), None);
    }

    #[test]
    fn docker_1_error_classification_readable() {
        let perm = classify_docker_error(&bollard::errors::Error::IOError {
            err: std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied"),
        });
        assert!(matches!(perm, RemoteError::PermissionDenied(_)));
        assert!(perm.to_string().contains("权限不足"));

        let missing = classify_docker_error(&bollard::errors::Error::IOError {
            err: std::io::Error::new(std::io::ErrorKind::NotFound, "no socket"),
        });
        assert!(matches!(missing, RemoteError::Connect(_)));
        assert!(missing.to_string().contains("DOCKER_HOST"));

        let server = classify_docker_error(&bollard::errors::Error::DockerResponseServerError {
            status_code: 404,
            message: "no such container".to_owned(),
        });
        assert!(matches!(server, RemoteError::NotFound(_)));

        let timeout = classify_docker_error(&bollard::errors::Error::RequestTimeoutError);
        assert!(matches!(timeout, RemoteError::Timeout(_)));
    }

    #[test]
    fn docker_2_parse_tar_listing_direct_children_only() {
        // 构造 tar：base/、base/a.txt、base/sub/、base/sub/inner、base/sp ace、base/link -> a.txt
        let mut builder = tar::Builder::new(Vec::new());
        let mut add = |path: &str, data: &[u8], dir: bool, link: bool| {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mtime(1_700_000_000);
            header.set_mode(0o644);
            if dir {
                header.set_entry_type(tar::EntryType::Directory);
            } else if link {
                header.set_entry_type(tar::EntryType::Symlink);
                header.set_link_name("a.txt").unwrap();
            } else {
                header.set_entry_type(tar::EntryType::Regular);
            }
            header.set_cksum();
            builder.append_data(&mut header, path, data).unwrap();
        };
        add("etc/", b"", true, false);
        add("etc/a.txt", b"hello", false, false);
        add("etc/sub/", b"", true, false);
        add("etc/sub/inner", b"x", false, false);
        add("etc/sp ace", b"y", false, false);
        add("etc/link", b"", false, true);
        let bytes = builder.into_inner().unwrap();

        let entries = parse_tar_listing(&bytes, Path::new("/etc")).unwrap();
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["sub", "a.txt", "link", "sp ace"],
            "目录优先、仅直接子项"
        );
        let a = entries.iter().find(|e| e.name == "a.txt").unwrap();
        assert_eq!(a.size, 5);
        assert_eq!(a.mtime, 1_700_000_000);
        assert!(!a.is_dir);
        assert!(entries.iter().find(|e| e.name == "sub").unwrap().is_dir);
        let sp = entries.iter().find(|e| e.name == "sp ace").unwrap();
        assert_eq!(sp.size, 1, "含空格文件名不错乱");

        // 根目录：相对路径直接作为子项。
        let mut builder = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_size(0);
        header.set_entry_type(tar::EntryType::Directory);
        header.set_cksum();
        builder.append_data(&mut header, "bin/", &b""[..]).unwrap();
        let root_bytes = builder.into_inner().unwrap();
        let root = parse_tar_listing(&root_bytes, Path::new("/")).unwrap();
        assert_eq!(root.len(), 1);
        assert_eq!(root[0].name, "bin");
        assert!(root[0].is_dir);
    }

    #[test]
    fn docker_parse_find_stat_busybox_literal_nul() {
        // BusyBox `find -exec stat -c r"%n\0%s\0%Y\0%F\0%l\0" {} +` 输出样例。
        let out = concat!(
            "/sp ace\\05\\0",
            "1700000000",
            "\\0regular file\\0\\0\n",
            "/sub dir\\00\\0",
            "1700000001",
            "\\0directory\\0\\0\n",
            "/link\\03\\0",
            "1700000002",
            "\\0symbolic link\\0target\\0\n",
        );
        let entries = parse_find_stat(out).unwrap();
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["sub dir", "link", "sp ace"]);
        assert!(entries[0].is_dir);
        assert_eq!(entries[2].size, 5);
        assert_eq!(entries[2].mtime, 1_700_000_000);
        assert!(parse_find_stat("/bad\\0x\\0y\\0z\\0\n").is_err());
        assert!(parse_find_stat("").unwrap().is_empty());
    }

    #[test]
    fn docker_3_parse_find_printf_robust_names() {
        // GNU find 输出：名含空格/中文、目录、符号链接；NUL 分隔。
        let out = concat!(
            "sp ace\x00f\x005\x001700000000.123\x00644\x00\x00",
            "sub dir\x00d\x000\x001700000001.5\x00755\x00\x00",
            "link\x00l\x003\x001700000002\x00777\x00target\x00",
        );
        let entries = parse_find_printf(out).unwrap();
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["sub dir", "link", "sp ace"],
            "目录优先、名称原样"
        );
        let sp = entries.iter().find(|e| e.name == "sp ace").unwrap();
        assert_eq!(sp.size, 5);
        assert_eq!(sp.mtime, 1_700_000_000);
        assert!(!sp.is_dir);
        assert!(entries.iter().find(|e| e.name == "sub dir").unwrap().is_dir);
        // 字段数不合法 → Err（调用方回退 archive）。
        assert!(parse_find_printf("a\x00f\x001\x00").is_err());
    }

    /// DOCKER-3：有本地测试容器时验证 exec 优先或 archive 回退。
    /// 手动准备：`docker run -d --name rvifm-docker-test --entrypoint sleep caddy:2.9.1 300`
    /// （GNU find 走 exec）或 `busybox sleep 300`（无 -printf 走 archive）。
    #[test]
    fn docker_3_exec_or_archive_list_when_test_container_available() {
        let Ok(fs) = DockerFs::connect("rvifm-docker-test") else {
            return;
        };
        if !fs.is_running() {
            return;
        }
        match fs.list_exec(Path::new("/")) {
            Ok(entries) => {
                // GNU find：元数据完整（mtime 非零）。
                assert!(entries.iter().any(|e| e.name == "etc" && e.is_dir));
                assert!(entries.iter().any(|e| e.mtime > 0));
            }
            Err(_) => {
                // busybox/distroless：必须回退 archive 且可用。
                let entries = fs.list(Path::new("/")).expect("archive 回退");
                assert!(entries.iter().any(|e| e.name == "bin" || e.name == "etc"));
                // 大镜像的整树 tar 可能超 LIST_CAP：允许 truncated，但不得 panic
                // 且已解析条目仍可用（DOCKER-CONTRACT §3 complete:false 语义）。
            }
        }
    }

    /// DOCKER-5：有可写测试容器时 write/rename/remove 往返可用；否则跳过。
    /// 手动准备：`docker run -d --name rvifm-docker-test busybox sleep 300`
    #[test]
    fn docker_5_write_rename_remove_roundtrip_when_test_container_available() {
        let Ok(fs) = DockerFs::connect("rvifm-docker-test") else {
            return;
        };
        if !fs.is_running() {
            return;
        }
        let dir = Path::new("/tmp/rvifm-docker-test");
        fs.create_dir(dir).expect("mkdir");
        let file = dir.join("a b.txt");
        fs.write(&file, b"hello docker\n").expect("write");
        assert_eq!(fs.read(&file).unwrap(), b"hello docker\n");
        let renamed = dir.join("c.txt");
        fs.rename(&file, &renamed).expect("rename");
        assert!(fs.metadata(&renamed).unwrap().size > 0);
        fs.remove_permanent(&renamed).expect("rm");
        assert!(fs.metadata(&renamed).is_err());
        fs.remove_dir(dir).expect("rmdir");
    }

    /// DOCKER-5：容器内 dd 可恢复删除（move_to_trash → restore_from_trash）。
    #[test]
    fn docker_5_trash_roundtrip_when_test_container_available() {
        let Ok(fs) = DockerFs::connect("rvifm-docker-test") else {
            return;
        };
        if !fs.is_running() {
            return;
        }
        let dir = Path::new("/tmp/rvifm-docker-trash-test");
        fs.create_dir(dir).expect("mkdir");
        let file = dir.join("del.txt");
        fs.write(&file, b"bye\n").expect("write");
        let trash = fs.move_to_trash(&file).expect("move_to_trash");
        assert!(fs.metadata(&file).is_err(), "原路径已移走");
        assert!(fs.metadata(&trash).unwrap().size == 4);
        fs.restore_from_trash(&trash, &file).expect("restore");
        assert_eq!(fs.read(&file).unwrap(), b"bye\n");
        fs.remove_permanent(&file).expect("rm");
        fs.remove_dir(dir).expect("rmdir");
    }

    /// DOCKER-4/5：超过 PREVIEW_LIMIT 的 read 返回可读错误（不静默截断），
    /// read_range 仍可范围读取。
    #[test]
    fn docker_4_read_limit_and_range_when_test_container_available() {
        let Ok(fs) = DockerFs::connect("rvifm-docker-test") else {
            return;
        };
        if !fs.is_running() {
            return;
        }
        let dir = Path::new("/tmp/rvifm-docker-big-test");
        fs.create_dir(dir).expect("mkdir");
        let file = dir.join("big.bin");
        let data: Vec<u8> = (0..(PREVIEW_LIMIT + 4096))
            .map(|i| (i % 251) as u8)
            .collect();
        fs.write(&file, &data).expect("write big");
        assert!(fs.metadata(&file).unwrap().size > PREVIEW_LIMIT as u64);
        let err = fs.read(&file).unwrap_err();
        assert!(err.to_string().contains("预览上限"), "{err}");
        let chunk = fs.read_range(&file, 1024, 64).unwrap();
        assert_eq!(chunk, data[1024..1088]);
        fs.remove_permanent(&file).expect("rm");
        fs.remove_dir(dir).expect("rmdir");
    }

    /// 非运行容器写操作必须只读拒绝。
    #[test]
    fn docker_5_stopped_container_is_read_only() {
        // 用不存在的容器无法构造 DockerFs；此处用真实已停止容器（v2raya）
        // 可用时验证，否则跳过。
        let Ok(fs) = DockerFs::connect("v2raya") else {
            return;
        };
        if fs.is_running() {
            return;
        }
        assert!(matches!(
            fs.write(Path::new("/tmp/x"), b"x"),
            Err(RemoteError::PermissionDenied(_))
        ));
    }

    /// DOCKER-4：有本地测试容器时 read/metadata 可用；否则跳过。
    /// 手动准备：`docker run -d --name rvifm-docker-test busybox sleep 300`
    #[test]
    fn docker_4_read_and_metadata_when_test_container_available() {
        let Ok(fs) = DockerFs::connect("rvifm-docker-test") else {
            return;
        };
        if !fs.is_running() {
            return;
        }
        let meta = fs.metadata(Path::new("/etc")).expect("metadata /etc");
        assert!(meta.is_dir);
        let data = fs.read(Path::new("/etc/hostname")).expect("read hostname");
        assert!(!data.is_empty(), "hostname 非空");
        assert!(data.len() <= PREVIEW_LIMIT, "受 PREVIEW_LIMIT 约束");
        assert!(!String::from_utf8_lossy(&data).contains('\n') || data.len() < PREVIEW_LIMIT);
    }

    #[test]
    fn docker_5_undo_boundary_respects_size_limit() {
        assert!(undo_eligible("docker:web", UNDO_MAX_BYTES));
        assert!(!undo_eligible("docker:web", UNDO_MAX_BYTES + 1));
        // 非 Docker 后端不受该上限影响。
        assert!(undo_eligible("sftp-dev", u64::MAX));
    }

    /// DOCKER-CONTRACT §3：exec 列表超 1 万条截断并标记（纯函数，无需 daemon）。
    #[test]
    fn docker_3_exec_list_cap_truncates_and_signals() {
        let mk = |name: String| RemoteEntry {
            name,
            is_dir: false,
            size: 0,
            mtime: 0,
        };
        let mut entries: Vec<RemoteEntry> = (0..EXEC_LIST_CAP + 5)
            .map(|i| mk(format!("f{i}")))
            .collect();
        assert!(cap_list_entries(&mut entries, EXEC_LIST_CAP));
        assert_eq!(entries.len(), EXEC_LIST_CAP);
        // 未超上限不截断、不标记。
        let mut small: Vec<RemoteEntry> = vec![mk("a".to_owned())];
        assert!(!cap_list_entries(&mut small, EXEC_LIST_CAP));
        assert_eq!(small.len(), 1);
    }

    /// DOCKER-2：容器不存在 → NotFound（无 daemon 时跳过，CI 无 Docker）。
    #[test]
    fn docker_2_connect_unknown_container_is_not_found_when_daemon_available() {
        match DockerFs::connect("rvifm-no-such-container") {
            Err(RemoteError::NotFound(m)) => assert!(m.contains("容器不存在"), "{m}"),
            Err(
                RemoteError::Connect(_)
                | RemoteError::PermissionDenied(_)
                | RemoteError::Timeout(_),
            ) => {
                // 无 daemon / 无权限：跳过（错误分类已由 docker_1 覆盖）。
            }
            other => panic!("意外结果: {other:?}"),
        }
    }

    /// DOCKER-2：有本地测试容器时 archive 列表可用；否则跳过。
    /// 手动准备：`docker run -d --name rvifm-docker-test busybox sleep 300`
    #[test]
    fn docker_2_list_busybox_root_when_test_container_available() {
        let Ok(fs) = DockerFs::connect("rvifm-docker-test") else {
            return;
        };
        if !fs.is_running() {
            return;
        }
        let entries = fs.list(Path::new("/")).expect("列容器根目录");
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"bin"), "busybox 根目录应含 bin: {names:?}");
        assert!(
            entries.iter().find(|e| e.name == "bin").unwrap().is_dir,
            "bin 应为目录"
        );
    }

    /// 本机有 Docker daemon 时探测成功；无 daemon（CI/其它机器）时跳过，
    /// 不把宿主环境差异变成失败（连接失败分类已由上一测试覆盖）。
    #[test]
    fn docker_1_connect_probe_when_daemon_available() {
        match DockerClient::connect() {
            Ok(client) => {
                let info = client
                    .block_on(client.docker().ping())
                    .expect("ping after successful connect");
                assert!(!info.is_empty());
            }
            Err(e) => {
                assert!(
                    matches!(
                        e,
                        RemoteError::Connect(_)
                            | RemoteError::PermissionDenied(_)
                            | RemoteError::Timeout(_)
                    ),
                    "无 daemon 时应为可读连接类错误: {e}"
                );
            }
        }
    }

    #[test]
    fn docker_ui_3_validate_container_and_tail() {
        assert!(valid_container_ref("web"));
        assert!(valid_container_ref("my_app.1-test"));
        assert!(!valid_container_ref(""));
        assert!(!valid_container_ref("web;rm -rf /"));
        assert!(!valid_container_ref("../web"));
        assert!(!valid_container_ref("web name"));
        assert!(!valid_container_ref(&"a".repeat(129)));
        assert_eq!(validate_log_tail(1), Ok(1));
        assert_eq!(validate_log_tail(10_000), Ok(10_000));
        assert!(validate_log_tail(0).is_err());
        assert!(validate_log_tail(10_001).is_err());
    }

    #[test]
    fn docker_ui_3_logs_args_and_shell_argv_no_eval() {
        let args = docker_logs_cli_args("web", 200, true).unwrap();
        assert_eq!(
            args,
            vec!["logs", "--timestamps", "--tail", "200", "--follow", "web"]
        );
        let args = docker_logs_cli_args("web", 500, false).unwrap();
        assert!(!args.iter().any(|a| a == "--follow"));
        assert_eq!(args.last().map(String::as_str), Some("web"));
        assert!(docker_logs_cli_args("bad;name", 200, true).is_err());
        assert!(docker_logs_cli_args("web", 0, true).is_err());
        let shell = docker_logs_shell_command("web", 200, true).unwrap();
        assert!(shell.starts_with("docker logs --timestamps --tail 200 --follow web"));
        assert!(!shell.contains("eval"));

        let argv = docker_shell_argv("web").unwrap();
        assert_eq!(argv[0], "exec");
        assert_eq!(argv[1], "-it");
        assert_eq!(argv[2], "web");
        assert_eq!(argv[3], "sh");
        assert_eq!(argv[4], "-c");
        assert_eq!(
            argv[5],
            "if command -v bash >/dev/null 2>&1; then exec bash; else exec sh; fi"
        );
        assert!(docker_shell_argv("web && id").is_err());
    }

    #[test]
    fn docker_ui_3_logs_launch_priority_and_tmux_title() {
        let tmux = logs_launch_plan(true, Some("foot"), "web", 500).unwrap();
        match tmux {
            LogsLaunchPlan::Tmux(args) => {
                assert_eq!(args[0], "new-window");
                assert!(args.iter().any(|a| a == "logs:web"));
                let cmd = args.last().unwrap();
                assert!(cmd.contains("--timestamps"));
                assert!(cmd.contains("--tail 500"));
                assert!(cmd.contains("--follow"));
                assert!(cmd.ends_with("web"));
            }
            other => panic!("tmux 优先: {other:?}"),
        }
        let plans = logs_launch_plans(false, Some("foot --title=x"), "web", 200).unwrap();
        assert_eq!(plans.len(), 2, "TERMINAL 失败后再试 x-terminal-emulator");
        match &plans[0] {
            LogsLaunchPlan::Terminal { program, args } => {
                assert_eq!(program, "foot");
                assert_eq!(args[0], "--title=x");
                assert!(args.windows(2).any(|w| w == ["sh", "-c"]));
            }
            other => panic!("$TERMINAL: {other:?}"),
        }
        match &plans[1] {
            LogsLaunchPlan::Terminal { program, .. } => assert_eq!(program, "x-terminal-emulator"),
            other => panic!("回退 x-terminal-emulator: {other:?}"),
        }
        let fallback = logs_launch_plan(false, None, "web", 200).unwrap();
        match fallback {
            LogsLaunchPlan::Terminal { program, .. } => assert_eq!(program, "x-terminal-emulator"),
            other => panic!("缺省终端: {other:?}"),
        }
    }

    #[test]
    fn docker_ui_3_collect_and_sanitize() {
        let lines = collect_log_lines(vec!["a\n b\n".to_owned(), "c\r\n".to_owned()], 3);
        assert_eq!(lines, vec!["a", " b", "c"]);
        assert_eq!(
            sanitize_clipboard_text("x\u{1b}[31mred\u{1b}[0m\u{9b}31my\nz"),
            "xredy z"
        );
    }

    #[test]
    fn docker_ui_10_parse_ps_json_docker_podman_and_ndjson() {
        // Docker 数组 JSON（Names 字符串 / Size 人类可读）。
        let docker = r#"[
            {"ID":"aaaa1111bbbb2222","Names":"/alpha","Image":"busybox:latest","State":"running","Status":"Up 2 hours","CreatedAt":"2026-12-27T21:30:00Z","Size":"2.0kB"},
            {"ID":"cccc3333dddd4444","Names":["/beta"],"Image":"alpine:3","State":"exited","Status":"Exited (0) 1 hour ago","Created":1790000000,"SizeRw":2048}
        ]"#;
        let list = parse_ps_json(docker, ContainerSource::Sudo).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "alpha");
        assert_eq!(list[0].id, "aaaa1111bbbb2222");
        assert_eq!(list[0].image, "busybox:latest");
        assert_eq!(list[0].run_state, ContainerRunState::Running);
        assert_eq!(list[0].size_rw, Some(2000));
        assert!(list[0].created > 0, "RFC3339 创建时间应解析");
        assert_eq!(list[0].source, ContainerSource::Sudo);
        assert_eq!(list[1].name, "beta");
        assert_eq!(list[1].run_state, ContainerRunState::Stopped);
        assert_eq!(list[1].created, 1790000000);
        assert_eq!(list[1].size_rw, Some(2048));
        assert_eq!(list[1].source, ContainerSource::Sudo);

        // Podman 字段差异：Id 小写、Names 数组、逗号多名称取首个；常规来源。
        let podman = r#"[{"Id":"eeee5555ffff6666","Names":["/gamma","alias"],"Image":"nginx","State":"paused","Status":"Paused","CreatedAt":"2026-12-27T21:30:00+08:00","Size":null}]"#;
        let list = parse_ps_json(podman, ContainerSource::Regular).unwrap();
        assert_eq!(list[0].name, "gamma");
        assert_eq!(list[0].run_state, ContainerRunState::Other);
        assert_eq!(list[0].size_rw, None);
        assert_eq!(list[0].source, ContainerSource::Regular);
        let comma = parse_ps_json(
            r#"[{"ID":"123","Names":"one,two","Image":"img","State":"running","Status":"Up"}]"#,
            ContainerSource::Regular,
        )
        .unwrap();
        assert_eq!(comma[0].name, "one");

        // 逐行 JSON（NDJSON）回退 + 空输出。
        let nd = "{\"ID\":\"abc123\",\"Names\":\"/delta\",\"Image\":\"img\",\"State\":\"running\",\"Status\":\"Up\",\"Size\":\"0B\"}\n{\"ID\":\"def456\",\"Names\":\"\",\"State\":\"exited\",\"Status\":\"Exited\"}\n";
        let list = parse_ps_json(nd, ContainerSource::Sudo).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "delta");
        assert_eq!(list[0].size_rw, Some(0));
        assert_eq!(list[1].name, "def456", "名称缺失回退短 ID");
        assert_eq!(parse_ps_json("", ContainerSource::Sudo).unwrap().len(), 0);
        assert!(parse_ps_json("not json", ContainerSource::Sudo).is_err());
        assert!(
            parse_ps_json("[{}]", ContainerSource::Sudo).is_err(),
            "非空对象缺可识别字段应报错"
        );
    }

    #[test]
    fn docker_ui_10_cli_size_created_mode_and_password_detection() {
        assert_eq!(parse_cli_size("2.0kB"), Some(2000));
        assert_eq!(parse_cli_size("1.5MB"), Some(1_500_000));
        assert_eq!(parse_cli_size("1.0KiB"), Some(1024));
        assert_eq!(parse_cli_size("0B"), Some(0));
        assert_eq!(parse_cli_size("512b"), Some(512));
        assert_eq!(parse_cli_size("-1MB"), None);
        let utc = parse_created_cli("2026-12-27 21:30:00 +0000 UTC");
        let plus8 = parse_created_cli("2026-12-27 21:30:00 +0800 CST");
        assert!(utc > 0 && plus8 > 0);
        assert_eq!(utc - plus8, 8 * 3600, "时区偏移换算");
        assert_eq!(
            parse_created_cli("2026-12-27T21:30:00Z"),
            parse_created_cli("2026-12-27 21:30:00 +0000 UTC")
        );
        assert!(
            sudo_needs_password("sudo: a password is required"),
            "需要密码"
        );
        assert!(
            sudo_needs_password("sudo: no tty present and no askpass program specified"),
            "无 tty"
        );
        assert!(sudo_needs_password("sudo: 需要密码"));
        assert!(!sudo_needs_password("sudo: docker: command not found"));
        assert_eq!(
            sudo_ps_args(),
            vec!["ps", "-a", "--no-trunc", "--size", "--format", "json"]
        );
        assert_eq!(
            DockerListMode::parse_arg("regular"),
            Some(DockerListMode::Regular)
        );
        assert_eq!(
            DockerListMode::parse_arg("--regular"),
            Some(DockerListMode::Regular)
        );
        assert_eq!(
            DockerListMode::parse_arg("sudo"),
            Some(DockerListMode::Sudo)
        );
        assert_eq!(
            DockerListMode::parse_arg("--sudo"),
            Some(DockerListMode::Sudo)
        );
        assert_eq!(
            DockerListMode::parse_arg("merge"),
            Some(DockerListMode::Merge)
        );
        assert_eq!(
            DockerListMode::parse_arg("--merge"),
            Some(DockerListMode::Merge)
        );
        assert_eq!(DockerListMode::parse_arg("attach"), None);
        assert_eq!(ContainerSource::Regular.marker(), "U");
        assert_eq!(ContainerSource::Sudo.marker(), "S");
    }

    #[test]
    fn docker_ui_11_parse_sudo_inspect_alignment() {
        // DOCKER-UI-11：sudo docker inspect JSON → 与常规同结构的只读详情字段。
        let raw = r#"[{
            "Id":"abcdef0123456789",
            "Name":"/web",
            "Created":"2026-12-27T21:30:00Z",
            "State":{"Status":"running","Running":true,"ExitCode":0,"OOMKilled":false,"Health":{"Status":"healthy"}},
            "Config":{"Image":"nginx:latest","Entrypoint":["/docker-entrypoint.sh"],"Cmd":["nginx","-g","daemon off;"]},
            "HostConfig":{"RestartPolicy":{"Name":"unless-stopped"}},
            "RestartCount":2,
            "Mounts":[{"Source":"/host/data","Destination":"/data","Type":"bind","RW":true}],
            "NetworkSettings":{
                "Ports":{"80/tcp":[{"HostIp":"127.0.0.1","HostPort":"8080"}]},
                "Networks":{"bridge":{"IPAddress":"172.17.0.2","Gateway":"172.17.0.1"}}
            }
        }]"#;
        let d = parse_sudo_inspect("web", raw).unwrap();
        assert_eq!(d.name, "web");
        assert_eq!(d.id, "abcdef0123456789");
        assert_eq!(d.status, "running");
        assert_eq!(d.run_state, ContainerRunState::Running);
        assert_eq!(d.image, "nginx:latest");
        assert_eq!(d.command, "/docker-entrypoint.sh nginx -g daemon off;");
        assert_eq!(d.restart_policy, "unless-stopped");
        assert_eq!(d.restart_count, 2);
        assert_eq!(d.health.as_deref(), Some("healthy"));
        assert_eq!(d.mounts.len(), 1);
        assert_eq!(d.mounts[0].target, "/data");
        assert_eq!(d.ports.len(), 1);
        assert_eq!(d.ports[0].host_port, "8080");
        assert_eq!(d.networks.len(), 1);
        assert_eq!(d.networks[0].ip, "172.17.0.2");
        assert!(d.created > 0);
        assert!(parse_sudo_inspect("web", "not json").is_err());
        assert!(parse_sudo_inspect("web", "[]").is_err());
        assert!(
            crate::remote::docker::sudo_container_action("bad/name", "stop")
                .unwrap_err()
                .to_string()
                .contains("非法容器名")
        );
    }

    #[test]
    fn fix_docker_merge_1_dedupes_same_daemon_and_keeps_distinct_sources() {
        let mk = |name: &str, id: &str, source: ContainerSource| DockerContainer {
            name: name.to_owned(),
            id: id.to_owned(),
            status: "Up".to_owned(),
            image: "img:latest".to_owned(),
            created: 1,
            size_rw: None,
            run_state: ContainerRunState::Running,
            source,
        };
        // Docker 同 daemon：常规与 sudo 同 ID → 仅保留 Regular 条目。
        let regular = vec![mk("alpha", "aaa", ContainerSource::Regular)];
        let sudo_same = vec![mk("alpha", "aaa", ContainerSource::Sudo)];
        let merged = super::merge_container_lists(regular.clone(), sudo_same);
        assert_eq!(merged.len(), 1, "同 ID 不应重复读取两遍");
        assert_eq!(merged[0].source, ContainerSource::Regular);

        // Podman rootless/rootful：独有容器保留并带 U/S 标识。
        let sudo_distinct = vec![
            mk("alpha", "aaa", ContainerSource::Sudo),
            mk("rootful", "bbb", ContainerSource::Sudo),
        ];
        let merged = super::merge_container_lists(regular, sudo_distinct);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].name, "alpha");
        assert_eq!(merged[0].source, ContainerSource::Regular);
        assert_eq!(merged[1].name, "rootful");
        assert_eq!(merged[1].source, ContainerSource::Sudo);

        // 空 ID 回退 name 去重。
        let merged = super::merge_container_lists(
            vec![mk("noname", "", ContainerSource::Regular)],
            vec![mk("noname", "", ContainerSource::Sudo)],
        );
        assert_eq!(merged.len(), 1);
    }
}
