//! SCROLL-PERF 可观测性：`RVIFM_PERF_LOG=<path>` 开启后记录性能事件到指定文件。
//!
//! 设计原则（见 NOTES 2026-12-09）：
//! - 不设置环境变量时，热路径插桩零额外开销（仅一次 `enabled()` 内存读，
//!   闭包/字符串格式化不执行）。
//! - 每行一条 JSON，字段固定，便于用户回传后分析。
//! - 取消/丢弃次数用原子计数器累计，定期 flush（退出时强制 flush）。

use std::sync::{Mutex, OnceLock, atomic::AtomicU64, atomic::Ordering};

/// 日志文件句柄（OnceLock 懒初始化）。None = 未开启或创建失败。
static FILE: OnceLock<Option<Mutex<std::fs::File>>> = OnceLock::new();
/// PERF-OBS-5：进程启动时刻——每行日志带 `ts_ms`，用于计算相邻帧的空隙。
static START: OnceLock<std::time::Instant> = OnceLock::new();
/// 预览 generation 取消次数（worker 已 spawn 但结果因代次过期被丢弃）。
static PREVIEW_CANCELLED: AtomicU64 = AtomicU64::new(0);
/// 预览结果已完成但被丢弃（generation 不匹配）次数。
static PREVIEW_DROPPED: AtomicU64 = AtomicU64::new(0);

/// 启动时调用一次：读 `RVIFM_PERF_LOG` 环境变量并打开文件。
/// 幂等；重复调用无副作用（OnceLock）。
///
/// `#[allow(dead_code)]`：lib-only clippy 不检查 binary crate（main.rs）的调用点，
/// 实际由 `main.rs` 在 `ratatui::init()` 前后各调用一次。`pub` 是因为 binary crate
/// 不是 lib 的内部 crate（`pub(crate)` 跨 crate root 不可见）。
#[allow(dead_code)]
pub fn init() {
    let _ = FILE.get_or_init(|| {
        std::env::var_os("RVIFM_PERF_LOG")
            .and_then(|p| std::fs::File::create(p).ok())
            .map(Mutex::new)
    });
}

/// 是否已开启性能日志。热路径调用；OnceLock::get 是原子读（纳秒级）。
#[inline]
pub(crate) fn enabled() -> bool {
    FILE.get().is_some_and(|f| f.is_some())
}

/// 写一行 JSON 到日志文件。内部加锁；写失败静默忽略（不能因日志影响主流程）。
/// PERF-OBS-5：在每行前面插入 `ts_ms`（进程启动后的单调毫秒数），使相邻
/// `frame` 事件的时间差能反映未被 span 覆盖的帧间空隙。
fn write_line(line: &str) {
    if let Some(Some(file)) = FILE.get()
        && let Ok(mut f) = file.lock()
    {
        use std::io::Write as _;
        let ts = START
            .get_or_init(std::time::Instant::now)
            .elapsed()
            .as_millis();
        // line 形如 `{"event":"...",...}`——在第一个 `{` 后插入 ts_ms 字段。
        let _ = writeln!(f, "{{\"ts_ms\":{ts},{}", &line[1..]);
    }
}

/// 记录一条带 lazy 字段的事件。disabled 时闭包不执行（零开销）。
///
/// `event` 为固定标识符（如 `"key"`/`"frame"`/`"fill_attrs"`/`"preview_spawn"`）。
/// `f` 返回 JSON 对象的 body 部分（不含外层花括号），如 `"code":"Char('j')","dur_ms":1.23"`。
#[inline]
pub(crate) fn record<F: FnOnce() -> String>(event: &str, f: F) {
    if !enabled() {
        return;
    }
    let body = f();
    write_line(&format!("{{\"event\":\"{event}\",{body}}}"));
}

/// RAII span：进入时记录 start，drop 时算耗时并写行。
/// disabled 时 `span()` 返回 None，Option<Span> 的 drop 是 no-op（零开销）。
pub(crate) struct Span {
    event: &'static str,
    start: std::time::Instant,
}

impl Span {
    /// 创建 span；disabled 时返回 None。
    #[inline]
    pub(crate) fn new(event: &'static str) -> Option<Self> {
        enabled().then(|| Span {
            event,
            start: std::time::Instant::now(),
        })
    }
}

impl Drop for Span {
    fn drop(&mut self) {
        let elapsed_ms = self.start.elapsed().as_secs_f64() * 1000.0;
        write_line(&format!(
            "{{\"event\":\"{}\",\"dur_ms\":{elapsed_ms:.3}}}",
            self.event
        ));
    }
}

/// 预览 generation 取消计数（worker 已 spawn 但结果因代次过期被丢弃）。
pub(crate) fn inc_preview_cancelled() {
    PREVIEW_CANCELLED.fetch_add(1, Ordering::Relaxed);
}

/// 预览结果已完成但被丢弃（generation 不匹配）计数。
pub(crate) fn inc_preview_dropped() {
    PREVIEW_DROPPED.fetch_add(1, Ordering::Relaxed);
}

/// 退出时调用：把累计计数器 flush 到日志（用户回传时能看到总数）。
///
/// `#[allow(dead_code)]`：同 `init`——lib-only clippy 不检查 binary 调用点。`pub` 同 `init`。
#[allow(dead_code)]
pub fn flush_counters() {
    if !enabled() {
        return;
    }
    let cancelled = PREVIEW_CANCELLED.load(Ordering::Relaxed);
    let dropped = PREVIEW_DROPPED.load(Ordering::Relaxed);
    write_line(&format!(
        "{{\"event\":\"counters\",\"preview_cancelled\":{cancelled},\"preview_dropped\":{dropped}}}"
    ));
}

/// DOCKER-ASYNC-3：Docker API 阶段事件（stage / dur_ms / timeout）。
/// 未开启 `RVIFM_PERF_LOG` 时 `record` 的闭包不执行，零开销。
#[inline]
pub(crate) fn docker_stage(stage: &'static str, dur_ms: f64, timed_out: bool) {
    record("docker_call", || {
        docker_stage_json(stage, dur_ms, timed_out)
    });
}

fn docker_stage_json(stage: &str, dur_ms: f64, timed_out: bool) -> String {
    format!("\"stage\":\"{stage}\",\"dur_ms\":{dur_ms:.3},\"timeout\":{timed_out}")
}

/// 文件扩展名 → 预览类型分类（用于日志字段，不影响行为）。
pub(crate) fn preview_kind(path: &std::path::Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()) {
        Some(e)
            if matches!(
                e.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "svg"
            ) =>
        {
            "image"
        }
        Some(e) if matches!(e.to_ascii_lowercase().as_str(), "md" | "markdown") => "markdown",
        Some(e) if matches!(e.to_ascii_lowercase().as_str(), "pdf") => "pdf",
        Some(e)
            if matches!(
                e.to_ascii_lowercase().as_str(),
                "docx" | "xlsx" | "pptx" | "odt" | "ods" | "odp"
            ) =>
        {
            "office"
        }
        Some(e)
            if matches!(
                e.to_ascii_lowercase().as_str(),
                "zip" | "tar" | "gz" | "bz2" | "xz" | "7z" | "rar" | "deb"
            ) =>
        {
            "archive"
        }
        Some(_) => "text",
        None => "text",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn preview_kind_classifies_by_extension() {
        let cases = [
            ("a.png", "image"),
            ("b.JPG", "image"),
            ("c.md", "markdown"),
            ("d.Markdown", "markdown"),
            ("e.pdf", "pdf"),
            ("f.docx", "office"),
            ("g.xlsx", "office"),
            ("h.zip", "archive"),
            ("i.tar.gz", "archive"),
            ("j.txt", "text"),
            ("k", "text"),
            ("noext.", "text"),
        ];
        for (name, expect) in cases {
            assert_eq!(preview_kind(std::path::Path::new(name)), expect, "{name}");
        }
    }

    #[test]
    fn docker_stage_json_includes_stage_duration_and_timeout() {
        assert_eq!(
            docker_stage_json("docker_list_containers", 12.3456, false),
            "\"stage\":\"docker_list_containers\",\"dur_ms\":12.346,\"timeout\":false"
        );
        assert_eq!(
            docker_stage_json("docker_connect_ping", 5000.0, true),
            "\"stage\":\"docker_connect_ping\",\"dur_ms\":5000.000,\"timeout\":true"
        );
    }

    /// disabled 时 `record` 的闭包必须不执行（热路径零开销的核心保证）。
    /// 测试进程未设 `RVIFM_PERF_LOG`，且 `OnceLock` 不会被本测试触发 init，
    /// `FILE` 保持 None → `enabled() == false`。
    #[test]
    fn record_closure_skipped_when_disabled() {
        // 若同进程已被其它测试 init 且开启了日志，则跳过本断言（避免误判）。
        if enabled() {
            eprintln!("perf_log 已开启，跳过 disabled 路径断言");
            return;
        }
        let called = AtomicBool::new(false);
        super::record("test_event", || {
            called.store(true, Ordering::SeqCst);
            "\"unused\":0".to_string()
        });
        assert!(!called.load(Ordering::SeqCst), "disabled 时闭包被执行了");
    }
}
