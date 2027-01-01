//! `AppState`：tabs 列表 + active 索引 + 全局撤销栈（SPEC §4.2 / §4.3）。

use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::tab::Tab;

/// M117：图片解码超时窗口（超过即提示「解码超时」，不无限等待）。
pub const IMAGE_DECODE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// PERF-FIX P2：preview worker 全局并发上限——快速滚动会为每个经过的文件 spawn
/// 一个解压线程（实测 65 个堆积，单次 12.5s 被抢到 40s）。限流到 2 个活跃 worker，
/// 超出则跳过本次 spawn（generation 已使旧结果作废，用户停下后下一帧会补触发）。
const PREVIEW_MAX_CONCURRENT: usize = 2;
static PREVIEW_ACTIVE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// RAII 并发占位：`acquire` 成功即持有一个 preview slot，`Drop` 自动释放。
struct PreviewSlot;

impl PreviewSlot {
    fn acquire() -> Option<Self> {
        use std::sync::atomic::Ordering::SeqCst;
        let mut cur = PREVIEW_ACTIVE.load(SeqCst);
        loop {
            if cur >= PREVIEW_MAX_CONCURRENT {
                return None;
            }
            match PREVIEW_ACTIVE.compare_exchange_weak(cur, cur + 1, SeqCst, SeqCst) {
                Ok(_) => return Some(PreviewSlot),
                Err(actual) => cur = actual,
            }
        }
    }
}

impl Drop for PreviewSlot {
    fn drop(&mut self) {
        PREVIEW_ACTIVE.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

/// M117：图片预览状态——渲染层据此显示「解码中/超时/失败」。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImagePreviewStatus {
    Ready,
    Decoding,
    TimedOut,
    Failed,
}

/// M116：裁掉 mdcat Ratatui 渲染器在文末追加的 `[n]: target` 链接引用块。
/// Ratatui span 不能携带超链接，mdcat 会把链接目标集中列在末尾；文件预览
/// 中这些目标既不可点击也不是正文，`G` 到末尾时只剩噪声。只裁剪「结尾处
/// 由空行分隔、全部形如 `[数字]: 目标`」的连续块，正文/代码块不受影响。
pub(crate) fn strip_mdcat_reference_block(
    mut lines: Vec<ratatui::text::Line<'static>>,
) -> Vec<ratatui::text::Line<'static>> {
    fn blank(line: &ratatui::text::Line<'static>) -> bool {
        line.spans.iter().all(|s| s.content.trim().is_empty())
    }
    fn reference(line: &ratatui::text::Line<'static>) -> bool {
        let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
        let Some(rest) = text.trim_start().strip_prefix('[') else {
            return false;
        };
        let Some((index, target)) = rest.split_once("]: ") else {
            return false;
        };
        !index.is_empty() && index.chars().all(|c| c.is_ascii_digit()) && !target.trim().is_empty()
    }
    let mut end = lines.len();
    while end > 0 && blank(&lines[end - 1]) {
        end -= 1;
    }
    let mut start = end;
    while start > 0 && reference(&lines[start - 1]) {
        start -= 1;
    }
    if start == end {
        return lines;
    }
    let mut cut = start;
    while cut > 0 && blank(&lines[cut - 1]) {
        cut -= 1;
    }
    lines.truncate(cut);
    lines
}

/// MD-CHECKBOX：mdcat 仅对 GFM 任务列表项输出 `[ ]` / `[✓]`，表格单元格里的
/// `[ ]` / `[x]` / `[X]` 只是普通文本。渲染前仅对真实 GFM 表格行做源码规范化：
/// 跳过围栏代码块与行内代码，把单元格内联代码之外的 `[x]` / `[X]` 换成 `[✓]`。
/// 普通段落、列表项正文与代码块保持原样。
pub(crate) fn normalize_markdown_table_task_markers(markdown: &str) -> std::borrow::Cow<'_, str> {
    if !markdown.contains('|') || !markdown.contains('[') {
        return std::borrow::Cow::Borrowed(markdown);
    }
    let raw_lines: Vec<&str> = markdown.split_inclusive('\n').collect();
    let mut out = String::with_capacity(markdown.len());
    let mut changed = false;
    let mut fence: Option<(char, usize)> = None;
    let mut i = 0;
    while i < raw_lines.len() {
        let line = raw_lines[i];
        let body = md_line_body(line);
        if let Some((marker, count)) = fence {
            out.push_str(line);
            if md_fence_closes(body, marker, count) {
                fence = None;
            }
            i += 1;
            continue;
        }
        if let Some((marker, count)) = md_fence_open(body) {
            out.push_str(line);
            fence = Some((marker, count));
            i += 1;
            continue;
        }
        let next_is_delimiter =
            i + 1 < raw_lines.len() && md_is_table_delimiter(md_line_body(raw_lines[i + 1]));
        if body.contains('|') && next_is_delimiter {
            // 表头行 + 分隔行 + 连续含 `|` 的表体行。
            let ending = &line[body.len()..];
            if let Some(row) = md_normalize_table_row(body) {
                changed = true;
                out.push_str(&row);
                out.push_str(ending);
            } else {
                out.push_str(line);
            }
            i += 1;
            out.push_str(raw_lines[i]);
            i += 1;
            while i < raw_lines.len() {
                let row_line = raw_lines[i];
                let row_body = md_line_body(row_line);
                if row_body.trim().is_empty() || !row_body.contains('|') {
                    break;
                }
                let ending = &row_line[row_body.len()..];
                if let Some(row) = md_normalize_table_row(row_body) {
                    changed = true;
                    out.push_str(&row);
                    out.push_str(ending);
                } else {
                    out.push_str(row_line);
                }
                i += 1;
            }
            continue;
        }
        out.push_str(line);
        i += 1;
    }
    if changed {
        std::borrow::Cow::Owned(out)
    } else {
        std::borrow::Cow::Borrowed(markdown)
    }
}

fn md_line_body(line: &str) -> &str {
    let s = line.strip_suffix('\n').unwrap_or(line);
    s.strip_suffix('\r').unwrap_or(s)
}

fn md_fence_open(body: &str) -> Option<(char, usize)> {
    let trimmed = body.trim_start_matches(' ');
    if body.len() - trimmed.len() > 3 {
        return None;
    }
    let marker = trimmed.chars().next()?;
    if marker != '`' && marker != '~' {
        return None;
    }
    let count = trimmed.chars().take_while(|&c| c == marker).count();
    if count < 3 {
        return None;
    }
    if marker == '`' && trimmed[count..].contains('`') {
        return None;
    }
    Some((marker, count))
}

fn md_fence_closes(body: &str, marker: char, count: usize) -> bool {
    let trimmed = body.trim_start_matches(' ');
    if body.len() - trimmed.len() > 3 {
        return false;
    }
    let run = trimmed.chars().take_while(|&c| c == marker).count();
    run >= count && trimmed[run..].trim().is_empty()
}

fn md_is_table_delimiter(body: &str) -> bool {
    let trimmed = body.trim();
    if !trimmed.contains('|') {
        return false;
    }
    let inner = trimmed.strip_prefix('|').unwrap_or(trimmed);
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    let cells: Vec<&str> = inner.split('|').map(str::trim).collect();
    !cells.is_empty()
        && cells.iter().all(|cell| {
            if cell.is_empty() {
                return false;
            }
            let c = cell.strip_prefix(':').unwrap_or(cell);
            let c = c.strip_suffix(':').unwrap_or(c);
            !c.is_empty() && c.bytes().all(|b| b == b'-')
        })
}

/// 规范化一行表格：按未转义、且不在行内代码 span 中的 `|` 切分单元格。
fn md_normalize_table_row(row: &str) -> Option<String> {
    let mut out = String::with_capacity(row.len());
    let mut changed = false;
    let mut cell = String::new();
    let mut chars = row.char_indices().peekable();
    let mut in_code: Option<usize> = None;
    while let Some((_, ch)) = chars.next() {
        if ch == '\\' {
            cell.push(ch);
            if let Some((_, next)) = chars.next() {
                cell.push(next);
            }
            continue;
        }
        if ch == '`' {
            let mut ticks = 1;
            while chars.peek().is_some_and(|&(_, c)| c == '`') {
                chars.next();
                ticks += 1;
            }
            for _ in 0..ticks {
                cell.push('`');
            }
            if in_code == Some(ticks) {
                in_code = None;
            } else if in_code.is_none() {
                in_code = Some(ticks);
            }
            continue;
        }
        if ch == '|' && in_code.is_none() {
            if let Some(replaced) = md_normalize_table_cell_markers(&cell) {
                changed = true;
                out.push_str(&replaced);
            } else {
                out.push_str(&cell);
            }
            cell.clear();
            out.push('|');
        } else {
            cell.push(ch);
        }
    }
    if let Some(replaced) = md_normalize_table_cell_markers(&cell) {
        changed = true;
        out.push_str(&replaced);
    } else {
        out.push_str(&cell);
    }
    changed.then_some(out)
}

fn md_normalize_table_cell_markers(cell: &str) -> Option<String> {
    let mut out = String::with_capacity(cell.len());
    let mut changed = false;
    let mut chars = cell.char_indices().peekable();
    let mut in_code: Option<usize> = None;
    while let Some((idx, ch)) = chars.next() {
        if ch == '\\' {
            out.push(ch);
            if let Some((_, next)) = chars.next() {
                out.push(next);
            }
            continue;
        }
        if ch == '`' {
            let mut ticks = 1;
            while chars.peek().is_some_and(|&(_, c)| c == '`') {
                chars.next();
                ticks += 1;
            }
            for _ in 0..ticks {
                out.push('`');
            }
            if in_code == Some(ticks) {
                in_code = None;
            } else if in_code.is_none() {
                in_code = Some(ticks);
            }
            continue;
        }
        if in_code.is_none() && ch == '[' {
            let rest = &cell[idx..];
            if rest.starts_with("[x]") || rest.starts_with("[X]") {
                chars.next();
                chars.next();
                out.push_str("[✓]");
                changed = true;
                continue;
            }
        }
        out.push(ch);
    }
    changed.then_some(out)
}

/// M83：文本预览/高亮缓存键（路径 + mtime 秒 + 字节数）。
pub type HighlightCacheKey = (PathBuf, u64, u64);

/// M85：图片 resize+encode 结果（Err 表示编码失败，需节流重试）。
pub type ResizeResult = Result<ratatui_image::thread::ResizeResponse, ()>;

/// 可逆操作记录（M2-1）。每条都携带所属 tab 与路径（ACCEPTANCE §4），
/// 撤销栈全局共享，跨 tab 撤销据此定位。
/// 各操作的构造与 `u` 执行逻辑随 M2-2～M2-5 接入，此前仅结构落地。
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
pub enum UndoableOp {
    /// 删除（可恢复）：`path` 为原路径，`staged` 为应用内暂存路径（undo 移回）。
    Delete {
        tab_id: usize,
        path: PathBuf,
        staged: PathBuf,
        /// UX-FIX-1219：删除时同步移除的 frecency 条目，撤销成功时恢复。
        removed_frecency: Vec<(String, String)>,
    },
    /// 重命名：`from` → `to`（undo 反向）。
    Rename {
        tab_id: usize,
        from: PathBuf,
        to: PathBuf,
    },
    /// 移动：`from` → `to`（undo 反向）。
    Move {
        tab_id: usize,
        from: PathBuf,
        to: PathBuf,
    },
    /// 新建目录/文件：undo 即移除 `path`。`recursive` 标记目录树整体为新建产物
    /// （copy 目录，M2-4b），undo 可整树移除；mkdir 只允许移除空目录（保护内容）。
    Create {
        tab_id: usize,
        path: PathBuf,
        recursive: bool,
    },
    /// M20-1：远端写操作（`remote` 为会话名；undo 经远端会话执行）。
    Remote {
        tab_id: usize,
        remote: String,
        kind: RemoteUndo,
    },
    /// REMOTE-CONTRACT §7.4：远端配置保存/删除的原始文件快照（`u` 逆序还原）。
    RemoteConfig {
        tab_id: usize,
        primary: PathBuf,
        files: RemoteConfigFiles,
    },
    /// REPLACE-4：一次 `:replace` 会话的全部替换作为**一个**撤销单元
    /// （undo = 逐文件写回进入会话时的原始内容）。`path` 为首个被改文件。
    ReplaceSession {
        tab_id: usize,
        path: PathBuf,
        files: ReplaceFiles,
        /// 已替换的处数（描述文案用）。
        count: usize,
        /// 会话发生的列表（撤销后按列表类型刷新）。
        context: crate::replace::ReplaceContext,
        /// 发生在 `:grep` 结果列表时：会话 id 与被移除 / 改过行内容的条目
        /// （撤销时列表仍开着则一并恢复）。
        grep: Option<ReplaceGrepUndo>,
    },
}

/// REMOTE-CONTRACT §7.4：远端配置文件原始字节（`None` = 原本不存在）。
/// Debug 只打印路径，避免 `:undolist` 倾倒配置内容。
#[derive(Clone, PartialEq, Eq)]
pub struct RemoteConfigFiles(pub Vec<(PathBuf, Option<Vec<u8>>)>);

impl std::fmt::Debug for RemoteConfigFiles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let list: Vec<String> = self
            .0
            .iter()
            .map(|(p, _)| p.display().to_string())
            .collect();
        f.debug_tuple("RemoteConfigFiles").field(&list).finish()
    }
}

/// REPLACE-4：被 `:replace` 改动的文件及其原始字节（撤销还原用）。
/// Debug 只打印路径——`:undolist` 不应倾倒文件内容。
#[derive(Clone, PartialEq, Eq)]
pub struct ReplaceFiles(pub Vec<(PathBuf, Vec<u8>)>);

impl std::fmt::Debug for ReplaceFiles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut list = f.debug_list();
        for (path, _) in &self.0 {
            list.entry(&path.display().to_string());
        }
        list.finish()
    }
}

/// REPLACE-4：`:replace` 对 `:grep` 结果列表造成的变化（撤销恢复用）。
/// 下标均为 `LiveFindState.all` 下标；`session` 用于核对「还是同一个结果列表」。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplaceGrepUndo {
    pub session: u64,
    /// 行内容被更新但仍留在列表里的条目 (下标, 原行文本)。
    pub updated: Vec<(usize, String)>,
    /// 替换后不再匹配 grep 模式、已从列表移除的条目 (下标, 原行文本)。
    pub removed: Vec<(usize, String)>,
}

/// M20-1：远端撤销的种类（路径均为远端绝对路径）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteUndo {
    /// dd 可恢复删除：undo = trash 路径移回原位。
    Delete { path: PathBuf, trash_path: PathBuf },
    /// 新建（p 粘贴/:mkdir/:touch/:copy）：undo = 远端永久删除。
    Create { path: PathBuf, is_dir: bool },
    /// 重命名/移动：undo = 反向 rename。
    Rename { from: PathBuf, to: PathBuf },
}

#[allow(dead_code)] // 消费方：M2-2 起的撤销执行路径
impl UndoableOp {
    /// 所属 tab（跨 tab 撤销定位用）。
    pub fn tab_id(&self) -> usize {
        match self {
            UndoableOp::Delete { tab_id, .. }
            | UndoableOp::Rename { tab_id, .. }
            | UndoableOp::Move { tab_id, .. }
            | UndoableOp::Create { tab_id, .. }
            | UndoableOp::Remote { tab_id, .. }
            | UndoableOp::RemoteConfig { tab_id, .. }
            | UndoableOp::ReplaceSession { tab_id, .. } => *tab_id,
        }
    }

    /// 主路径（提示与定位用）。
    pub fn primary_path(&self) -> &PathBuf {
        match self {
            UndoableOp::Delete { path, .. } | UndoableOp::Create { path, .. } => path,
            UndoableOp::Rename { from, .. } | UndoableOp::Move { from, .. } => from,
            UndoableOp::ReplaceSession { path, .. } => path,
            UndoableOp::RemoteConfig { primary, .. } => primary,
            UndoableOp::Remote { kind, .. } => match kind {
                RemoteUndo::Delete { path, .. } | RemoteUndo::Create { path, .. } => path,
                RemoteUndo::Rename { from, .. } => from,
            },
        }
    }

    /// 人类可读描述（`u` 成功后的状态栏提示，M2-6）。
    pub fn describe(&self) -> String {
        match self {
            UndoableOp::Delete { path, .. } => format!("删除 {}", path.display()),
            UndoableOp::Rename { from, to, .. } => {
                format!("重命名 {} -> {}", from.display(), to.display())
            }
            UndoableOp::Move { from, to, .. } => {
                format!("移动 {} -> {}", from.display(), to.display())
            }
            UndoableOp::Create { path, .. } => format!("新建 {}", path.display()),
            UndoableOp::ReplaceSession { count, files, .. } => {
                format!("替换 {} 处（{} 个文件）", count, files.0.len())
            }
            UndoableOp::RemoteConfig { primary, files, .. } => {
                format!(
                    "远端配置变更 {}（{} 个文件）",
                    primary.display(),
                    files.0.len()
                )
            }
            UndoableOp::Remote { remote, kind, .. } => match kind {
                RemoteUndo::Delete { path, .. } => {
                    format!("远端删除 [{remote}] {}", path.display())
                }
                RemoteUndo::Create { path, .. } => {
                    format!("远端新建 [{remote}] {}", path.display())
                }
                RemoteUndo::Rename { from, to } => {
                    format!(
                        "远端重命名 [{remote}] {} -> {}",
                        from.display(),
                        to.display()
                    )
                }
            },
        }
    }
}

/// 全局撤销栈（不是 per-tab，SPEC §4.3）。LIFO：`u` 逆序弹出最近操作。
#[derive(Debug, Default)]
#[allow(dead_code)] // ops 由 M2-2 起写入、`u`（M2-2）读取
pub struct UndoStack {
    ops: Vec<UndoableOp>,
}

#[allow(dead_code)] // 消费方：M2-2 起的 `u` 键处理
impl UndoStack {
    /// 记录一次已完成的操作。
    pub fn push(&mut self, op: UndoableOp) {
        self.ops.push(op);
    }

    /// 弹出最近一次操作（`u` 消费；空栈返回 None）。
    /// M95-6：只读取消栈（供 `:undolist` 展示，最近在后）。
    pub fn list(&self) -> &[UndoableOp] {
        &self.ops
    }

    pub fn pop(&mut self) -> Option<UndoableOp> {
        self.ops.pop()
    }

    /// 栈内操作数（测试与提示用）。
    pub fn len(&self) -> usize {
        self.ops.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ops.is_empty()
    }
}

/// 后台作业状态（M13-8）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobStatus {
    Running,
    Done {
        summary: String,
    },
    Failed {
        err: String,
    },
    /// M24-9：用户请求取消后的终态（已完成项仍入撤销栈，`u` 可逆）。
    Cancelled {
        summary: String,
    },
}

/// M28-3：作业进度计数与采样（线程共享；detail 覆盖层读取）。
/// `record` 节流采样（500ms）；`rate_bytes_per_sec` 取最近 5 秒窗口的
/// 滑动平均速率。锁中毒降级：unwrap_or_else 取守卫数据（AUDIT-8 口径）。
#[derive(Debug, Default)]
pub struct JobProgress {
    pub processed: std::sync::atomic::AtomicU64,
    pub bytes: std::sync::atomic::AtomicU64,
    samples: std::sync::Mutex<Vec<(std::time::Instant, u64, u64)>>,
}

impl JobProgress {
    /// M36-1：空进度实例（同步复制路径的 no-op 控制句柄；函数形态规避
    /// interior-mutable const lint——每次调用产生独立零值实例）。
    pub(crate) fn empty() -> JobProgress {
        JobProgress::default()
    }

    pub(crate) fn record(&self) {
        use std::sync::atomic::Ordering;
        let now = std::time::Instant::now();
        if let Ok(mut v) = self.samples.lock() {
            let due = v
                .last()
                .map(|(t, _, _)| now.duration_since(*t).as_millis() >= 500)
                .unwrap_or(true);
            if due {
                v.push((
                    now,
                    self.processed.load(Ordering::Relaxed),
                    self.bytes.load(Ordering::Relaxed),
                ));
                let len = v.len();
                if len > 64 {
                    v.drain(..len - 64);
                }
            }
        }
    }

    /// 滑动窗口速率（字节/秒）——最近 5 秒窗口首尾样本差；样本不足 → None。
    pub fn rate_bytes_per_sec(&self) -> Option<f64> {
        let v = self.samples.lock().unwrap_or_else(|e| e.into_inner());
        let cutoff = std::time::Instant::now() - std::time::Duration::from_secs(5);
        let (t0, _, b0) = *v.iter().find(|(t, _, _)| *t >= cutoff)?;
        let (t1, _, b1) = *v.last()?;
        let dt = t1.duration_since(t0).as_secs_f64();
        if dt <= 0.0 {
            return None;
        }
        Some((b1.saturating_sub(b0)) as f64 / dt)
    }

    pub(crate) fn processed(&self) -> u64 {
        self.processed.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub(crate) fn bytes(&self) -> u64 {
        self.bytes.load(std::sync::atomic::Ordering::Relaxed)
    }
}

/// 后台作业记录（M13-8）：`:jobs` 菜单展示。M24-9 增协作式取消标志——
/// `cancel_requested` 由覆盖层 `x` 置位，后台线程在文件边界检查后终止。
/// M28-3 增暂停标志（文件边界等待）、进度计数/采样（详情覆盖层）、
/// 启动时刻与来源目录（详情显示）。
#[derive(Debug, Clone)]
pub struct Job {
    pub id: usize,
    pub kind: String,
    pub src_count: usize,
    pub src: String,
    pub target: String,
    pub status: JobStatus,
    pub cancel_requested: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub pause: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub progress: std::sync::Arc<JobProgress>,
    pub started: std::time::Instant,
}

/// M28-3：作业执行控制束——取消/暂停标志与进度计数（降低
/// execute_job_body 参数量；生命周期同调用方）。
pub struct JobControls<'a> {
    pub cancel: &'a std::sync::atomic::AtomicBool,
    pub pause: &'a std::sync::atomic::AtomicBool,
    pub progress: &'a JobProgress,
}

/// 后台线程完成后的更新包（主线程收包后入撤销栈并刷新）。
pub struct JobUpdate {
    pub job_id: usize,
    pub tab_id: usize,
    pub ops: Vec<UndoableOp>,
    pub status: JobStatus,
    /// FIX-BMARK-TAG-2：`:tag copy/move` 完成时需清空标记的来源 pane；
    /// 其它作业为 None。
    pub clear_tags_pane: Option<crate::tab::Focus>,
}

/// yank 缓冲区（FIX-2，SPEC §4.8）：`yy` 放入 copy 缓冲、`dd` 放入 cut 缓冲
/// （cut 接线待后续：dd 先经暂存删除，p 需从暂存恢复到任意目录）。
/// `p`（PutCopy）/`P`（PutMove）消费缓冲区，复制还是移动由类型与键位决定。
#[derive(Debug, Clone)]
pub struct YankBuffer {
    pub paths: Vec<PathBuf>,
    pub cut: bool,
    /// M20-3：来源（Local = 本地路径；Remote(会话名) = 远端路径）。
    pub source: YankSource,
}

/// M20-3：yank 来源（跨 VFS 粘贴方向选择）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum YankSource {
    Local,
    Remote(String),
    /// M45-7b：归档虚拟目录内 yy——`host` 为归档文件，`YankBuffer.paths`
    /// 为归档内成员路径（非物理路径）；粘贴时按成员解压到焦点 pane。
    Archive {
        host: PathBuf,
    },
}

/// M91-1：传输任务状态机（队列条目携带进度与重试次数）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TransferState {
    #[default]
    Pending,
    Running,
    Paused,
    Done,
    Failed,
    Cancelled,
}

/// M36-7：传输队列条目（粘贴入队；顺序消费）。
#[derive(Debug, Clone)]
pub struct TransferQueueEntry {
    pub direction: crate::app::TransferDirection,
    /// 上传 = 本地源路径；下载 = 远端源路径。
    pub src: PathBuf,
    /// 目标（远端路径 / 本地路径）。
    pub dest: PathBuf,
    pub tab_id: usize,
    /// 远端会话名（下载用；上传空）。
    pub remote: String,
    /// M91-1：任务状态、已传字节、重试次数与最近错误。
    pub state: TransferState,
    pub transferred: u64,
    pub retries: u32,
    pub error: Option<String>,
    /// M103-1：已投递 worker，等待结果；避免同条目重复派发。
    pub in_flight: bool,
}

/// M32-1/M36：no-op 控制标志（同步粘贴路径的取消/暂停句柄——恒 false）。
pub static NO_CANCEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static NO_PAUSE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// M36-5：冲突策略（`[transfer] conflict_policy`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConflictPolicy {
    /// 逐项询问（首期：覆盖确认对话框）。
    #[default]
    Ask,
    /// 直接覆盖。
    Overwrite,
    /// 跳过冲突条目。
    Skip,
    /// 自动改名（`name (1).ext` 起递增找空闲）。
    RenameAuto,
    /// 保留较新（源 mtime 较新 → 覆盖；否则跳过）。
    KeepNewer,
}

impl ConflictPolicy {
    /// TOML 字符串解析（未知值回退 Ask 并由调用方提示）。
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "ask" => Self::Ask,
            "overwrite" => Self::Overwrite,
            "skip" => Self::Skip,
            "rename" => Self::RenameAuto,
            "newer" => Self::KeepNewer,
            _ => return None,
        })
    }
}

/// M36-5：冲突消解结果。
#[derive(Debug, PartialEq)]
pub enum ConflictDecision {
    /// 继续复制/写入目标。
    Proceed,
    /// 跳过该条目。
    Skip,
    /// 用自动改名后的路径继续。
    UseName(PathBuf),
}

/// M36-5：冲突消解纯函数——`src_mtime`（源条目 mtime，秒；不可得 None）、
/// `dest_exists`（目标已存在）、`dest_mtime`（目标 mtime，秒；不可得 None）。
/// `dest` 仅 RenameAuto 用（在此生成空闲名，调用方传探名闭包-free 形态：
/// 生成 `name (N).ext` 递增直到 `free_check` 返回 false）。
pub fn resolve_conflict(
    policy: ConflictPolicy,
    src_mtime: Option<u64>,
    dest_exists: bool,
    dest_mtime: Option<u64>,
) -> ConflictDecision {
    if !dest_exists {
        return ConflictDecision::Proceed;
    }
    match policy {
        ConflictPolicy::Overwrite | ConflictPolicy::Ask => ConflictDecision::Proceed,
        ConflictPolicy::Skip => ConflictDecision::Skip,
        ConflictPolicy::KeepNewer => match (src_mtime, dest_mtime) {
            (Some(s), Some(d)) if s > d => ConflictDecision::Proceed,
            _ => ConflictDecision::Skip,
        },
        ConflictPolicy::RenameAuto => ConflictDecision::UseName(PathBuf::new()), // 占位：调用方生成
    }
}

/// PERF-DRAW-2：目录树预览快照缓存——`Arc` 包裹使渲染每帧只克隆引用计数。
pub type DirectoryPreviewCache = std::cell::RefCell<
    std::collections::HashMap<(PathBuf, u64), std::sync::Arc<Vec<crate::tab::FileItem>>>,
>;

/// 应用状态：所有标签 + 当前标签索引 + 全局撤销栈 + 用户配置。
/// DOCKER-6：副本上传请求（remote 名、临时副本、远端路径、下载时基线
/// `(mtime, size)` 用于覆盖冲突检测）。
pub type UploadRequest = (
    String,
    std::path::PathBuf,
    std::path::PathBuf,
    Option<(u64, u64)>,
);

/// Debug 手工实现（remote_sessions 的 Box<dyn RemoteFs> 无 Debug）。
/// ARCHIVE-OP：索引未完成时暂存的读取意图，索引完成后自动执行。
#[derive(Debug, Clone)]
pub enum PendingArchiveAction {
    /// l/Enter 打开归档成员（host + 成员路径 + 显示名）。
    OpenMember {
        host: PathBuf,
        inner: String,
        name: String,
    },
    /// w 打开预览（索引完成后切换 view）。
    Preview,
    /// 归档成员粘贴/解压（yy 后的 p/P）。
    Paste,
}

/// DOCKER-UI-9：后台远端预览请求类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemotePreviewKind {
    Directory,
    File,
}

/// DOCKER-UI-9：后台远端预览载荷。
#[derive(Debug)]
pub enum RemotePreviewPayload {
    Directory {
        entries: Vec<crate::tab::FileItem>,
        truncated: bool,
    },
    File(PathBuf),
}

/// DOCKER-UI-9：后台远端预览回传结果（携带请求 tab 与逻辑 key 供主循环校验）。
pub struct RemotePreviewResult {
    pub(crate) tab_idx: usize,
    pub(crate) remote: String,
    pub(crate) key: String,
    pub(crate) kind: RemotePreviewKind,
    pub(crate) result: Result<RemotePreviewPayload, String>,
    pub(crate) reconnected: Option<std::sync::Arc<dyn crate::remote::RemoteFs>>,
}

/// FIX-LONG-LINE-WRAP-1：软换行缓存 = (文本缓存键, 内容宽度, 显示行, (物理行, 段序号) 映射)。
pub(crate) type PreviewWrapCache = (HighlightCacheKey, u16, Vec<String>, Vec<(usize, usize)>);

pub struct AppState {
    pub tabs: Vec<Tab>,
    pub active: usize,
    /// FIX-TAB-CLOSE-PANIC-1：每次关闭/移除 tab 递增；右栏投影借此判定
    /// `handle_key` 期间是否销毁了当前标签，避免 swap-back 越界或污染接替标签。
    pub(crate) tab_close_gen: u64,
    /// 写入（操作完成后记录）与读取（`u` 撤销）在 M2-2 起接入。
    #[allow(dead_code)]
    pub undo_stack: UndoStack,
    /// 用户配置（M5-1 加载；选项生效在 M5-2 接入）。
    #[allow(dead_code)]
    pub config: Config,
    /// 图片预览引擎（M11-2）：启动时探测一次协议，非 TTY 回退 halfblocks。
    pub image_engine: crate::image::ImageEngine,
    /// 后台作业列表（M13-8）：`:jobs` 菜单展示。
    pub jobs: Vec<Job>,
    /// yank 缓冲区（FIX-2）：`yy` 复制 / `P` 移动 / `p` 按缓冲类型粘贴。
    /// FIX-A4-4：frecency 面板 Visual `t` 提交的标记集合（按可见结果下标）。
    pub frecency_tags: std::collections::BTreeSet<usize>,
    pub yank: Option<YankBuffer>,
    /// REMOTE-CONTRACT §6.1：远端列表内部配置缓冲（与文件 yank 隔离，会话内跨 tab）。
    pub(crate) remote_yank: Option<crate::app::remote_list::RemoteYankBuffer>,
    /// REMOTE-CONTRACT §9：会话内临时连接（`:remote user@ip` 登记，不持久化）。
    pub(crate) remote_temp_entries: Vec<(String, crate::remote::config::RemoteEntry)>,
    /// REMOTE-UX-5：后台 SFTP 连接结果通道（过渡界面消费）。
    pub(crate) remote_connecting: Option<crate::app::remote_list::RemoteConnectingState>,
    /// ARCHIVE-OP：索引未完成时暂存的读取操作（完成后自动执行；Esc 取消）。
    pub pending_archive: Option<PendingArchiveAction>,
    /// M48-5：粘贴同名冲突的阻塞确认请求（冲突目标 + 是否移动）。
    pub pending_paste_conflicts: Vec<PathBuf>,
    pub pending_paste_move: bool,
    /// M49-7：`v` 多选 `D` 永久删除确认标记（由 ConfirmTagDelete 消费）。
    pub pending_permanent_delete: bool,
    /// M86-8：粘贴冲突选项列表（同路径/异路径选项集不同）。
    pub pending_paste_same_dir: bool,
    /// M87-4：外部命令 Normal 态 dd 删除后供 u 恢复。
    pub last_removed_external: Option<String>,
    /// M120-7：鼠标拖选起点（列, 行），释放后自动 OSC52 复制。
    pub mouse_drag: Option<(u16, u16)>,
    /// M126：文本选区（屏幕坐标）；纯文本区域渲染叠加高亮并复制所见文本。
    pub text_selection: Option<crate::app::selection::TextSelection>,
    /// M126：最近一帧渲染缓冲区快照（用于选区文本抽取）。
    pub screen_buf: Option<ratatui::buffer::Buffer>,
    /// PENDING-KEYS：Normal 类解析中的待决前缀（计数 + 已按键，如 `3d`）；
    /// 由 run 循环每轮从 `InputState` 投影，触发/丢弃/超时后归 None。
    pub pending_keys: Option<String>,
    /// M19-2：远端会话表（会话名 → 协议后端；`Arc<dyn RemoteFs>`，DOCKER-UI-9
    /// 起共享句柄给后台预览线程）。
    pub remote_sessions:
        std::collections::BTreeMap<String, std::sync::Arc<dyn crate::remote::RemoteFs>>,
    /// M36-7：传输队列（粘贴入队；`:queue` 覆盖层消费/取消）。
    pub transfer_queue: Vec<TransferQueueEntry>,
    /// M50-3：shell 历史完整命令行（仅内存补全候选，不入库）。
    pub history_commands: Vec<String>,
    /// FIX-CMD-SCORES-CACHE-1：命令模式只读 cmd 分数快照（None = 未初始化，
    /// 直接调用方按需只读重放；进入命令模式/命令执行成功后刷新）。
    pub cmd_scores_cache: Option<std::collections::HashMap<String, f64>>,
    /// M54 ZKEY-3：zR 保存的会话内过滤器快照（不写配置、退出不保留）。
    pub filter_snapshot: Option<crate::state::FilterSnapshot>,
    /// 测试注入：frecency 数据库路径（None = 平台默认；生产恒 None）。
    pub frecency_db_override: Option<PathBuf>,
    /// VIEW-LINE：查看区 `:` 行号输入缓冲（Some = 正在输入；任意时刻只可能有一个查看区获焦）。
    /// 不写会话、不进撤销栈；与 `InputMode::Command` 完全隔离。
    pub viewer_goto_line: Option<String>,
    /// M55-2：`O` 实时递归查找会话（仅内存，退出即丢弃）。
    pub live_find: Option<crate::state::LiveFindState>,
    /// FIX-GREP-FOCUS-1：LiveFind/`:grep` 查看区是否获焦（Tab 进入），
    /// 供预览标题/边框焦点样式与列表态一致判定。
    pub(crate) live_find_focus_viewer: bool,
    /// PASTE-RENAME-1：粘贴冲突交互式手动重命名上下文（当前冲突 + 后续冲突）。
    pub(crate) pending_paste_rename: Option<crate::app::PasteRenameContext>,
    /// FIX-GREP-PERF-2：非活动标签暂存的搜索视图（按 tab 下标），
    /// 切走标签不停止后台扫描，切回时原样恢复结果与模式。
    pub(crate) live_find_stashes:
        std::collections::HashMap<usize, (crate::state::LiveFindState, crate::app::InputMode)>,
    /// REPLACE-3：进行中的 `:replace` 流程（交互输入 / 逐一确认；仅内存）。
    pub replace: Option<crate::app::replace::ReplaceFlow>,
    /// M60-1：预览后台 worker 回传通道 + 代次（只接受当前代次的结果）。
    pub preview_tx: std::sync::mpsc::Sender<crate::state::PreviewJobResult>,
    pub preview_rx: std::sync::mpsc::Receiver<crate::state::PreviewJobResult>,
    pub preview_generation: u64,
    /// DOCKER-UI-9：远端文件/目录预览后台线程回传通道。
    pub remote_preview_tx: std::sync::mpsc::Sender<RemotePreviewResult>,
    pub remote_preview_rx: std::sync::mpsc::Receiver<RemotePreviewResult>,
    /// M93-1：`:du` 后台扫描通道与结果。
    pub du_tx: std::sync::mpsc::Sender<DuResult>,
    pub du_rx: std::sync::mpsc::Receiver<DuResult>,
    pub du_result: Option<DuResult>,
    /// DOCKER-ASYNC-1：`:docker` 后台连接/列举结果通道（Some = 加载中）。
    pub(crate) docker_load_rx:
        Option<std::sync::mpsc::Receiver<Result<crate::remote::docker::DockerLoadOutcome, String>>>,
    /// DOCKER-VIEW-POLISH-2：容器详情两阶段后台读取通道（Some = 加载中）。
    pub(crate) docker_detail_rx: Option<
        std::sync::mpsc::Receiver<Result<crate::app::docker_ui::DockerDetailUpdate, String>>,
    >,
    /// DOCKER-UPLOAD-UX-4：详情请求代次（丢弃过期异步结果）。
    pub(crate) docker_detail_gen: u64,
    /// M93-2：查重结果（复用 DuResult 的展示结构，entries 为重复组）。
    pub dup_result: Option<DuResult>,
    /// M92-1：目录异步加载通道与代次（UI 线程不阻塞 read_dir/stat）。
    pub dir_load_tx: std::sync::mpsc::Sender<DirLoadResult>,
    pub dir_load_rx: std::sync::mpsc::Receiver<DirLoadResult>,
    pub dir_generation: u64,
    /// M118-4：按 (tab_id, 右栏?) 记录目录加载代次——双栏并行请求时各自
    /// 只应用最新结果，避免互相顶掉导致列表不刷新。
    pub pane_generations: std::collections::HashMap<(usize, bool), u64>,
    /// FIX-1221：目录异步加载 / fs 刷新 / 属性预取改动了列表状态后置真；
    /// 主循环据此跳过 idle_skip 强制重绘，绘制后清零。
    pub list_dirty: bool,
    /// FIX-1221：`dispatch_right_pane` 投影期间为 true——此时 location/entries
    /// 已左右交换，异步 `refresh_tab_panes` 必须延后到 swap-back 后再投递。
    pub in_right_projection: bool,
    /// FIX-1221：投影期间请求过刷新，swap-back 后统一执行。
    pub pending_right_projection_refresh: bool,
    /// SORT-PREFETCH：后台元数据补齐通道与在飞标记（防同 pane 重复 worker）。
    pub attrs_tx: std::sync::mpsc::Sender<AttrsPrefetch>,
    pub attrs_rx: std::sync::mpsc::Receiver<AttrsPrefetch>,
    pub attrs_inflight: std::collections::HashSet<(usize, bool)>,
    /// M103-1：传输 worker 完成通道（UI 只消费事件，不阻塞等待）。
    pub transfer_tx: std::sync::mpsc::Sender<TransferDone>,
    pub transfer_rx: std::sync::mpsc::Receiver<TransferDone>,
    /// M61：当前大文件的只读 mmap 视口读取器（路径变化时重建）。
    pub viewport_text: Option<crate::viewport::ViewportText>,
    /// M63-1：目录树预览快照缓存（按目录 mtime 失效，避免每帧重扫）。
    /// PERF-DRAW-2：值用 `Arc` 包裹——渲染每帧只克隆引用计数，不再整棵 tree 拷贝。
    pub directory_preview_cache: DirectoryPreviewCache,
    /// M61-4/M83：同一文件跨帧复用 syntect 状态；key 含 mtime/size，内容
    /// 变化即重建，避免"高亮闪一下消失"后一直用旧语法。
    pub highlighter_cache:
        std::cell::RefCell<Option<(HighlightCacheKey, crate::highlight::Highlighter)>>,
    /// IMGUX：解码完成的图片 LRU（(路径, 页/帧) → 预缩放图；容量 4）。
    pub image_cache: PreviewCache<(PathBuf, u32), image::DynamicImage>,
    /// 主预览图片在途目标（路径 + 页/帧）。
    pub image_pending: Option<(PathBuf, u32)>,
    /// M117：在途解码的起始时刻——超过 5 秒在预览区提示「解码超时」。
    pub image_pending_since: Option<std::time::Instant>,
    /// M117：最近一次主预览解码失败（路径, 页/帧, 时刻）；5 秒冷却后允许重试。
    pub image_failed: Option<(PathBuf, u32, std::time::Instant)>,
    /// IMGUX：在途相邻图片预取任务（不计入后台工作/idle 重绘）。
    pub image_prefetching: std::collections::HashSet<(PathBuf, u32)>,
    /// M85：图片 job 独立代次——viewer job 递增不再丢弃在途图片结果。
    pub image_generation: u64,
    /// M85：当前图片的线程化协议（每图独立通道，避免 id 重置碰撞）。
    pub thread_preview: std::cell::RefCell<Option<ThreadPreview>>,
    /// PREVIEW-FIX：PDF 视觉页后台解码结果（(PDF 路径, 页, 解码图)）——渲染线程
    /// 只读，不在 UI 线程同步解码 PNG / 缩放 / 协议编码。
    pub pdf_preview: Option<(PathBuf, u32, image::DynamicImage)>,
    /// PREVIEW-FIX：PDF 视觉页解码/栅格化失败标记（(PDF 路径, 页)）——避免重复 spawn。
    pub pdf_preview_failed: Option<(PathBuf, u32)>,
    /// PREVIEW-FIX：PDF 视觉页线程化协议缓存（与图片独立槽；翻页/换图重建）。
    pub pdf_thread_preview: std::cell::RefCell<Option<ThreadPreview>>,
    /// THUMB-GRID：缩略图解码缓存（路径 → 图；满则整体清空）。
    pub thumb_cache: crate::thumbs::ThumbCache,
    /// IMGUX-FIX2：网格缩略图后台在途路径与代次（离开/重进网格递增丢弃旧结果）。
    pub thumb_pending: std::collections::HashSet<PathBuf>,
    pub thumb_generation: u64,
    /// M60-4：Office/归档/PDF 文本预览的后台行缓存（仅内存）。
    pub special_preview: PreviewCache<PathBuf, (PathBuf, Vec<String>)>,
    /// M97：Markdown 样式行后台渲染结果（与 viewer 同源导航）。
    pub md_preview: PreviewCache<PathBuf, (PathBuf, u16, Vec<ratatui::text::Line<'static>>)>,
    /// MSGLOG：进程内操作日志（内存环形缓冲，绝不落盘；退出即失）。
    pub(crate) messages: crate::app::message_log::MessageLog,
    /// M98-2：外部 statusline 生成器结果与通道（异步、不阻塞绘制）。
    pub statusline_text: Option<String>,
    pub statusline_tx: std::sync::mpsc::Sender<String>,
    pub statusline_rx: std::sync::mpsc::Receiver<String>,
    /// M97：Markdown 渲染结果通道（独立于 PreviewJobResult，避免改动所有构造点）。
    pub md_tx: std::sync::mpsc::Sender<(u64, PathBuf, u16, Vec<ratatui::text::Line<'static>>)>,
    pub md_rx: std::sync::mpsc::Receiver<(u64, PathBuf, u16, Vec<ratatui::text::Line<'static>>)>,
    pub md_preview_pending: Option<(PathBuf, u16)>,
    pub special_pending: Option<PathBuf>,
    /// PP-8-S2：PDF 视觉页在途目标（路径 + 0-based 页）；后台 worker 完成后由结果清空。
    pub pdf_page_pending: Option<(PathBuf, u32)>,
    /// PREVIEW-FIX：S1 PDF 视觉页导航防抖——上次看到的 (活动 tab, 预览目标)
    /// （离开 view 模式时清空；首次 `w` 进入/切到另一 tab 不等防抖，同 tab
    /// 导航换目标按 `preview_debounce_ms` 到期才派发）。
    pub pdf_visual_seen: Option<(usize, PathBuf)>,
    /// PREVIEW-FIX：S1 PDF 视觉页导航目标变更时刻（防抖窗口计时）。
    pub pdf_visual_nav_since: Option<std::time::Instant>,
    /// PERF-PREVIEW：协作式取消令牌——预览目标变更时递增，worker 在检查点退出。
    pub preview_cancel: crate::preview::PreviewCancelToken,
    /// M53-5/M83：文本预览行缓存（key = path+mtime+size），`Arc` 让命中
    /// 只克隆指针，避免每帧整文件 `Vec<String>` 拷贝。
    pub text_preview_cache:
        std::cell::RefCell<PreviewCache<HighlightCacheKey, std::sync::Arc<Vec<String>>>>,
    /// FIX-LONG-LINE-WRAP-1：文本预览软换行显示行及 (物理行, 段序号) 映射，
    /// 缓存键含 (path, mtime, size, 内容宽度)，仅在目标/宽度变化时重建。
    pub(crate) preview_wrap: std::cell::RefCell<Option<PreviewWrapCache>>,
    /// M21-F5：外部变更监听——watcher 持有监听目标（活动 tab 的物理目录），
    /// rx 承接事件。归档/远端视图不监听（None）；监听失败静默降级。
    pub watcher: Option<(Vec<std::path::PathBuf>, notify::RecommendedWatcher)>,
    pub watch_rx: Option<std::sync::mpsc::Receiver<notify::Event>>,
    /// M21-F9：l/Enter 已实时记录的访问次数（tab 序号 + 侧别 L/R + 归一化
    /// 路径）——退出批量刷写（GAP-2）据此按次数去重，同一访问不重复计分。
    pub live_recorded: std::collections::HashMap<(usize, char, String), usize>,
    /// M22-6：远端文件打开的临时副本路径——run 退出时统一清理。
    pub temp_opens: Vec<std::path::PathBuf>,
    /// M23-9：副本修改防抖后的上传请求通道（run 循环消费）。
    pub upload_tx: Option<std::sync::mpsc::Sender<UploadRequest>>,
    /// M24-6：命令行历史（会话内存，仅成功执行的命令；上限 [`CMD_HISTORY_MAX`]）。
    pub cmd_history: Vec<String>,
    /// M25-5：git 状态缓存（目录 → Some(快照) 就绪 / None 在途或非仓库）。
    pub git_cache: std::collections::HashMap<PathBuf, Option<crate::git::GitDirStatus>>,
    /// M79-2：git 缓存写入时刻（TTL 到期重新查询，覆盖外部终端提交）。
    pub git_cache_at: std::collections::HashMap<PathBuf, std::time::Instant>,
    /// M25-5：在途查询目录（防重复 spawn）。
    pub git_pending: std::collections::HashSet<PathBuf>,
    /// M25-5：git 查询回传通道（后台线程 → run 循环）。
    pub git_tx:
        Option<std::sync::mpsc::Sender<(PathBuf, std::io::Result<crate::git::GitDirStatus>)>>,
    /// AUDIT-7：block=true opener 待执行命令（open_selected 转交，
    /// run 循环取走并挂起 TUI 执行后清空）。
    pub pending_external: Option<String>,
    /// M38-5：命名搜索（`:find save <名>` / `:find load <名>`；仅内存
    /// 不跨会话，SPEC SIMPLIFIED；同名覆盖）。
    pub named_searches: std::collections::HashMap<String, crate::search::SearchResults>,
    /// M43-1：导师会话（覆盖层状态——不占 InputMode，任意模式切换不丢；
    /// None = 未激活。Panel 渲染与 Ctrl+Y/N/Q 前置拦截据此判断）。
    pub tutor: Option<crate::tutor::TutorSession>,
    /// M45-8d：导师学习进度缓存（列表左侧进度展示用；作答后即时刷新）。
    pub tutor_progress: crate::tutor::TutorProgress,
    /// M46-8：归档 `w` 预览成员列表缓存（内存态，按路径+mtime+size 复用，
    /// 避免每帧重新 `open_dispatch` / 全量解压压缩 tar）。
    pub archive_preview_cache: crate::preview::ArchivePreviewCache,
}

/// M24-6：命令历史上限（FIFO 淘汰最旧条目；无持久化）。
pub const CMD_HISTORY_MAX: usize = 100;

impl std::fmt::Debug for AppState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppState")
            .field("tabs", &self.tabs)
            .field("active", &self.active)
            .field("remotes", &self.remote_sessions.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

/// M54 ZKEY-3：zR 过滤器临时快照（隐藏开关 + 各 tab 左右过滤模式）。
#[derive(Debug, Clone)]
pub struct FilterSnapshot {
    pub show_hidden: bool,
    pub left: Vec<Option<String>>,
    pub right: Vec<Option<String>>,
    /// FILTER-ZDZF：类型过滤一并快照/恢复（每 tab 每 pane）。
    pub left_type: Vec<crate::tab::TypeFilter>,
    pub right_type: Vec<crate::tab::TypeFilter>,
}

/// M55-2/3 + SEARCH-5：实时递归查找会话（仅内存；后台流式扫描 + 增量子串过滤）
/// 或一次性 grep 结果。两者共享 S1/S2/S2' 状态机。
#[derive(Debug)]
pub struct LiveFindState {
    pub root: PathBuf,
    pub query: String,
    /// SEARCH-5：区分 Find（实时扫描/O）和 Grep（:grep 一次性内容搜索）。
    pub mode: crate::search::SearchKind,
    /// 已扫描到的全部条目（实时到达顺序 / grep 同步结果顺序）。
    pub all: Vec<crate::search::ResultItem>,
    /// 当前 query 命中的 `all` 下标。
    pub filtered: Vec<usize>,
    pub cursor: usize,
    pub scanning: bool,
    pub truncated: bool,
    /// 退出时置位，后台线程据此停止遍历。
    pub stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub rx: std::sync::mpsc::Receiver<crate::search::LiveFindUpdate>,
    /// SEARCH-4：v 进入 Visual 选择后的 anchor 下标（在 filtered 内）。None=非 Visual。
    pub visual: Option<usize>,
    /// SEARCH-4：t 标记的 filtered 条目下标集合。
    pub tags: std::collections::BTreeSet<usize>,
    /// SEARCH-4：yy 两键待决。
    pub y_pending: bool,
    /// YANK-ALIGN-3：y 序列的数字前缀（跨两键保存，y 首键写入、第二键消费）。
    pub y_count: Option<usize>,
    /// GREP-LAYER：`zc` 折叠开关（false = 展开：文件层 + 匹配行层）。
    pub folded: bool,
    /// FIND-KEYS：`d` 两键待决（dd 删除 find 结果）。
    pub d_pending: bool,
    /// GREP-LAYER：`z` 前缀待决（`zc` 两键序列），非 `c` 第二键即清空。
    pub z_pending: bool,
    /// SEARCH-VIEWER-KEYS：S2'/S3' 查看区渲染状态（滚动/搜索/选区/缩放）。
    pub preview: crate::tab::ViewerState,
    /// SEARCH-VIEWER-KEYS：当前选中条目的文本行缓存（查看区导航/复制用）。
    pub preview_lines: Vec<String>,
    /// FIX-GPENDING：`gg` / `gG` 两键序列待决；Some(n) 存储第一键 g 看到的 count
    /// （实现 `6gg` 跳第 6 项，对齐 vim / 目录列表）。
    pub g_pending: Option<usize>,
    /// SEARCH-VIEWER-KEYS：S3' 查看区搜索输入态（Some = 正在输入 query）。
    pub viewer_search: Option<String>,
    /// FIX-19：S2 浏览 pane 是否已开启（`w` 开启；`:find` 默认关、`:grep` 默认开）。
    pub preview_open: bool,
    /// REPLACE-2：按 `:` 进入命令模式时所在的标签（命令执行后判断是否退出搜索视图）。
    pub cmd_origin_tab: Option<usize>,
    /// SEARCH-UX-1：选中项重型预览（md / Office / PDF）的防抖计时（路径键），与
    /// frecency 面板的 `preview_debounce_since` 同构。
    pub preview_debounce_since: Option<(String, std::time::Instant)>,
    /// REPLACE-4：结果列表的会话 id（撤销记录据此核对「还是同一个结果列表」）。
    pub id: u64,
}

/// REPLACE-4：`LiveFindState` 会话 id 发号器（进程内单调递增）。
static LIVE_FIND_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn next_live_find_id() -> u64 {
    LIVE_FIND_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

impl LiveFindState {
    /// SEARCH-COUNT-N：在可见结果 `filtered` 中环绕查找下一个/上一个 query 匹配位置
    /// （路径 + grep 行文本，smart-case 子串）。返回 `filtered` 下标。
    pub(crate) fn find_result_match(
        &self,
        query: &str,
        start: usize,
        forward: bool,
    ) -> Option<usize> {
        let len = self.filtered.len();
        if len == 0 || query.is_empty() {
            return None;
        }
        let upper = query.chars().any(char::is_uppercase);
        let matches = |pos: usize| -> bool {
            let Some(item) = self.filtered.get(pos).and_then(|&i| self.all.get(i)) else {
                return false;
            };
            let path = item.path.to_string_lossy();
            let text = format!("{path}\n{}", item.text);
            if upper {
                text.contains(query)
            } else {
                text.to_lowercase().contains(&query.to_lowercase())
            }
        };
        for step in 0..len {
            let pos = if forward {
                (start + step) % len
            } else {
                (start + len - (step % len)) % len
            };
            if matches(pos) {
                return Some(pos);
            }
        }
        None
    }

    /// SEARCH-2：启动后台扫描（O 键触发），初始 query 为空 = 全部文件。
    pub fn new_find(root: PathBuf, show_hidden: bool) -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        crate::search::spawn_live_find(tx, root.clone(), show_hidden, stop.clone());
        Self {
            root,
            query: String::new(),
            mode: crate::search::SearchKind::Find,
            all: Vec::new(),
            filtered: Vec::new(),
            cursor: 0,
            scanning: true,
            truncated: false,
            stop,
            rx,
            visual: None,
            tags: std::collections::BTreeSet::new(),
            y_pending: false,
            y_count: None,
            folded: false,
            d_pending: false,
            z_pending: false,
            g_pending: None,
            preview: crate::tab::ViewerState::default(),
            preview_lines: Vec::new(),
            viewer_search: None,
            preview_open: false,
            cmd_origin_tab: None,
            preview_debounce_since: None,
            id: next_live_find_id(),
        }
    }

    /// FIND-UNIFY：`:find <pattern>` 一次性文件名搜索结果，直接进入 S2（无 S1 输入态）。
    pub fn new_find_with(
        root: PathBuf,
        pattern: String,
        items: Vec<crate::search::ResultItem>,
        truncated: bool,
    ) -> Self {
        let filtered: Vec<usize> = (0..items.len()).collect();
        let mut lf = Self {
            root,
            query: pattern,
            mode: crate::search::SearchKind::Find,
            all: items,
            filtered,
            cursor: 0,
            scanning: false,
            truncated,
            stop: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            rx: {
                let (_tx, rx) = std::sync::mpsc::channel();
                rx
            },
            visual: None,
            tags: std::collections::BTreeSet::new(),
            y_pending: false,
            y_count: None,
            folded: false,
            d_pending: false,
            z_pending: false,
            g_pending: None,
            preview: crate::tab::ViewerState::default(),
            preview_lines: Vec::new(),
            viewer_search: None,
            // FIX-19：:find 浏览默认未开启（w 开启后 Tab 进查看区）。
            preview_open: false,
            cmd_origin_tab: None,
            preview_debounce_since: None,
            id: next_live_find_id(),
        };
        lf.sync_preview_to_selection();
        lf
    }

    /// SEARCH-5：:grep 一次性内容搜索结果，直接进入 S2（无 S1 输入态）。
    pub fn new_grep(root: PathBuf, pattern: String, show_hidden: bool) -> Result<Self, String> {
        let (items, truncated) = crate::search::grep_files(&root, &pattern, show_hidden)?;
        Ok(Self::new_grep_with(root, pattern, items, truncated))
    }

    /// UX-FIX-1218：`:grep` 后台流式构造（不阻塞 UI）；结果经 rx 增量收割。
    pub fn new_grep_async(
        root: PathBuf,
        pattern: String,
        scope: crate::search::GrepScope,
        show_hidden: bool,
        max_file_bytes: u64,
    ) -> Result<Self, String> {
        let (tx, rx) = std::sync::mpsc::channel();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        crate::search::spawn_grep_scoped(
            tx,
            scope,
            pattern.clone(),
            show_hidden,
            max_file_bytes,
            stop.clone(),
        )?;
        Ok(Self {
            root,
            query: pattern,
            mode: crate::search::SearchKind::Grep,
            all: Vec::new(),
            filtered: Vec::new(),
            cursor: 0,
            scanning: true,
            truncated: false,
            stop,
            rx,
            visual: None,
            tags: std::collections::BTreeSet::new(),
            y_pending: false,
            y_count: None,
            folded: false,
            d_pending: false,
            z_pending: false,
            g_pending: None,
            preview: crate::tab::ViewerState::default(),
            preview_lines: Vec::new(),
            viewer_search: None,
            preview_open: true,
            cmd_origin_tab: None,
            preview_debounce_since: None,
            id: next_live_find_id(),
        })
    }

    /// SCOPE-1：由已算好的 grep 结果构造（范围判定与检索在 `:grep` 入口完成）。
    pub fn new_grep_with(
        root: PathBuf,
        pattern: String,
        items: Vec<crate::search::ResultItem>,
        truncated: bool,
    ) -> Self {
        let filtered: Vec<usize> = (0..items.len()).collect();
        let mut lf = Self {
            root,
            query: pattern,
            mode: crate::search::SearchKind::Grep,
            all: items,
            filtered,
            cursor: 0,
            scanning: false,
            truncated,
            stop: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            rx: {
                // grep 无后台线程——用一个永不会收到的 channel（stop 已置空）。
                let (_tx, rx) = std::sync::mpsc::channel();
                rx
            },
            visual: None,
            tags: std::collections::BTreeSet::new(),
            y_pending: false,
            y_count: None,
            folded: false,
            d_pending: false,
            z_pending: false,
            g_pending: None,
            preview: crate::tab::ViewerState::default(),
            preview_lines: Vec::new(),
            viewer_search: None,
            // FIX-19：:grep 浏览默认已开启（命中行上下文即结果主体）。
            preview_open: true,
            cmd_origin_tab: None,
            preview_debounce_since: None,
            id: next_live_find_id(),
        };
        // SEARCH-UX-1：`:grep` 直接进入 S2，首条结果先同步预览——此前要按一次
        // 键才会同步，进入后的第一帧查看区没有目标。
        lf.sync_preview_to_selection();
        lf
    }

    /// SEARCH-VIEWER-KEYS / GREP-HITLINE：查看区状态是否已对齐当前选中条目。
    pub fn preview_matches_selection(&self) -> bool {
        self.filtered
            .get(self.cursor)
            .and_then(|&i| self.all.get(i))
            .is_some_and(|it| self.preview.path.as_deref() == Some(it.path.as_path()))
    }

    /// SEARCH-VIEWER-KEYS / GREP-HITLINE：把查看区状态对齐到当前选中条目。
    /// grep 命中条目直接滚到命中行并以 query 高亮；其它从顶部开始。
    pub fn sync_preview_to_selection(&mut self) {
        // FIX-SA1-4 / SEARCH-CONTRACT §4.1：`O`/`:find` 预览未开启时，
        // 导航/多选/滚轮不读盘同步预览（大目录滚动不卡顿）。
        if self.mode == crate::search::SearchKind::Find && !self.preview_open {
            self.preview = crate::tab::ViewerState::default();
            self.preview_lines.clear();
            return;
        }
        let item = self
            .filtered
            .get(self.cursor)
            .and_then(|&i| self.all.get(i))
            .cloned();
        let Some(item) = item else {
            self.preview = crate::tab::ViewerState::default();
            self.preview_lines.clear();
            return;
        };
        self.preview_lines = std::fs::read_to_string(&item.path)
            .ok()
            .map(|s| {
                s.lines()
                    .take(100_000)
                    .map(|l| l.to_owned())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let mut v = crate::tab::ViewerState {
            path: Some(item.path.clone()),
            line_count: self.preview_lines.len(),
            total_lines: self.preview_lines.len(),
            ..Default::default()
        };
        if self.mode == crate::search::SearchKind::Grep
            && let Some(ln) = item.line
        {
            let idx = ln.saturating_sub(1).min(v.line_count.saturating_sub(1));
            v.scroll = idx;
            v.match_line = idx;
            v.query = Some(self.query.clone());
        }
        self.preview = v;
    }

    /// YANK-ALIGN-3：y 序列统一索引集合——Visual / tags 优先，否则光标起 N 条。
    pub fn yank_indices(&self, count: Option<usize>) -> Vec<usize> {
        if let Some(anchor) = self.visual {
            let lo = anchor.min(self.cursor);
            let hi = anchor.max(self.cursor);
            (lo..=hi).collect()
        } else if !self.tags.is_empty() {
            self.tags.iter().copied().collect()
        } else {
            let n = count.unwrap_or(1).max(1);
            (self.cursor..self.cursor.saturating_add(n)).collect()
        }
    }

    /// YANK-ALIGN-3：y 序列统一路径集合（yn/yf/yc 与 yy 同源）。
    pub fn yank_paths(&self, count: Option<usize>) -> Vec<std::path::PathBuf> {
        let mut paths: Vec<std::path::PathBuf> = self
            .yank_indices(count)
            .into_iter()
            .filter_map(|idx| {
                self.filtered
                    .get(idx)
                    .and_then(|all_idx| self.all.get(*all_idx))
                    .map(|i| i.path.clone())
            })
            .collect();
        paths.dedup();
        paths
    }

    /// GREP-LAYER：`yy` 复制内容——折叠时复制文件路径，不折叠的 grep 复制
    /// 匹配行文本；find 沿用路径。Visual / tags / 当前条目同源。
    pub fn yank_texts(&self, count: Option<usize>) -> Vec<String> {
        let mut texts: Vec<String> = self
            .yank_indices(count)
            .into_iter()
            .filter_map(|idx| {
                self.filtered
                    .get(idx)
                    .and_then(|all_idx| self.all.get(*all_idx))
                    .map(|i| {
                        if self.mode == crate::search::SearchKind::Grep && !self.folded {
                            i.text.clone()
                        } else {
                            i.path.to_string_lossy().replace('\\', "/")
                        }
                    })
            })
            .collect();
        texts.dedup();
        texts
    }

    /// GREP-LAYER：把命中下标按文件分组（保持原结果顺序），供层级渲染与
    /// 折叠导航共用；不改动 `all` / `filtered` 数据模型。
    pub fn grep_groups(&self) -> Vec<(std::path::PathBuf, Vec<usize>)> {
        let mut groups: Vec<(std::path::PathBuf, Vec<usize>)> = Vec::new();
        for &idx in &self.filtered {
            let Some(item) = self.all.get(idx) else {
                continue;
            };
            if groups.last().is_some_and(|(path, _)| *path == item.path) {
                if let Some((_, idxs)) = groups.last_mut() {
                    idxs.push(idx);
                }
            } else {
                groups.push((item.path.clone(), vec![idx]));
            }
        }
        groups
    }

    /// GREP-LAYER：折叠模式下当前光标所在文件组下标。
    pub fn folded_group(&self) -> usize {
        self.grep_groups()
            .iter()
            .position(|(_, idxs)| idxs.contains(&self.cursor))
            .unwrap_or(0)
    }

    /// GREP-LAYER：折叠导航跳到目标文件组的首个命中行下标（结果列表光标
    /// 始终仍是 `filtered` 下标，预览/打开行为不变）。
    pub fn folded_group_cursor(&self, group: usize) -> usize {
        self.grep_groups()
            .get(group)
            .and_then(|(_, idxs)| idxs.first().copied())
            .unwrap_or(0)
    }

    /// 大小写不敏感子串匹配（多词 AND；不做模糊评分/正则）。
    /// 只匹配**相对扫描根的路径**，避免根目录名（如临时目录的随机名）干扰命中。
    fn matches(item: &crate::search::ResultItem, query: &str, root: &std::path::Path) -> bool {
        let terms: Vec<String> = query
            .split_whitespace()
            .map(|t| t.to_lowercase())
            .filter(|t| !t.is_empty())
            .collect();
        if terms.is_empty() {
            return true;
        }
        let rel = item.path.strip_prefix(root).unwrap_or(&item.path);
        let hay = rel.to_string_lossy().to_lowercase();
        terms.iter().all(|t| hay.contains(t))
    }

    /// query 变更时从全量重建命中下标。
    pub fn refilter(&mut self) {
        self.filtered = self
            .all
            .iter()
            .enumerate()
            .filter_map(|(i, item)| Self::matches(item, &self.query, &self.root).then_some(i))
            .collect();
        self.cursor = self.cursor.min(self.filtered.len().saturating_sub(1));
    }

    /// 每帧抽干至多 `limit` 条扫描更新；新条目只追加命中项（增量过滤）。
    pub fn drain(&mut self, limit: usize) {
        let was_empty = self.all.is_empty();
        let mut got = 0;
        while got < limit {
            match self.rx.try_recv() {
                Ok(crate::search::LiveFindUpdate::Entry(item)) => {
                    // grep worker 已按正则过滤；find 扫描仍需路径词过滤。
                    let hit = self.mode == crate::search::SearchKind::Grep
                        || Self::matches(&item, &self.query, &self.root);
                    self.all.push(item);
                    if hit {
                        self.filtered.push(self.all.len() - 1);
                    }
                    got += 1;
                }
                Ok(crate::search::LiveFindUpdate::Done { truncated }) => {
                    self.scanning = false;
                    self.truncated = truncated;
                    break;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.scanning = false;
                    break;
                }
            }
        }
        if was_empty && !self.all.is_empty() {
            self.sync_preview_to_selection();
        }
    }

    /// 当前命中的条目（若列表非空）。
    pub fn selected(&self) -> Option<&crate::search::ResultItem> {
        self.filtered
            .get(self.cursor)
            .and_then(|i| self.all.get(*i))
    }
}

/// M60-1/3：后台预览结果（代次不匹配即丢弃，快速导航不渲染中间预览）。
#[derive(Debug)]
pub enum PreviewJobKind {
    Viewer,
    Image {
        page: u32,
    },
    /// IMGUX-FIX2：缩略图网格后台解码结果（写入 thumb_cache）。
    Thumb,
    Special,
    /// PP-8-S2：PDF 视觉页在后台栅格化完成（PNG 写入 PAGE_CACHE，结果只用于清 pending）。
    PdfPage {
        page: u32,
    },
}

#[derive(Debug)]
pub struct PreviewJobResult {
    pub generation: u64,
    pub kind: PreviewJobKind,
    pub payload: crate::preview::ViewerPayload,
    pub image: Option<image::DynamicImage>,
}

/// M96-2：有界 LRU 缓存（命中移到队尾，超容量淘汰最久未用项）。
#[derive(Debug)]
pub struct PreviewCache<K, V> {
    map: std::collections::HashMap<K, V>,
    order: std::collections::VecDeque<K>,
    cap: usize,
}

impl<K: Eq + std::hash::Hash + Clone, V: Clone> PreviewCache<K, V> {
    pub fn new(cap: usize) -> Self {
        Self {
            map: std::collections::HashMap::new(),
            order: std::collections::VecDeque::new(),
            cap: cap.max(1),
        }
    }

    pub fn peek(&self, key: &K) -> Option<&V> {
        self.map.get(key)
    }

    pub fn get_cloned(&mut self, key: &K) -> Option<V> {
        let value = self.map.get(key).cloned()?;
        if let Some(k) = self
            .order
            .iter()
            .position(|k| k == key)
            .and_then(|p| self.order.remove(p))
        {
            self.order.push_back(k);
        }
        Some(value)
    }

    pub fn insert(&mut self, key: K, value: V) {
        if !self.map.contains_key(&key)
            && self.order.len() >= self.cap
            && let Some(old) = self.order.pop_front()
        {
            self.map.remove(&old);
        }
        self.order.retain(|k| k != &key);
        self.order.push_back(key.clone());
        self.map.insert(key, value);
    }

    /// REPLACE-4：整体清空——同长替换在同一秒内完成时 (路径, mtime 秒, 大小)
    /// 缓存键不变，按 key 失效不可靠。
    pub fn clear(&mut self) {
        self.map.clear();
        self.order.clear();
    }
}

/// M94-5：错误类型化——状态栏区分「可重试 / 需确认 / 需提权」。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppErrorKind {
    Retryable,
    NeedsConfirm,
    NeedsPrivilege,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppError {
    pub kind: AppErrorKind,
    pub context: String,
    pub hint: Option<String>,
}

impl AppError {
    /// 从 git 写操作的字符串错误推断类别与提示。
    pub fn from_git(text: &str) -> Self {
        let lower = text.to_ascii_lowercase();
        let (kind, hint) = if lower.contains("permission") || lower.contains("eacces") {
            (
                AppErrorKind::NeedsPrivilege,
                Some("可尝试提权后重试".to_owned()),
            )
        } else if lower.contains("conflict") || lower.contains("dirty") {
            (
                AppErrorKind::NeedsConfirm,
                Some("先处理冲突/未提交修改再重试".to_owned()),
            )
        } else if lower.contains("timeout") || lower.contains("connection") {
            (AppErrorKind::Retryable, Some("可稍后重试".to_owned()))
        } else {
            (AppErrorKind::Other, None)
        };
        Self {
            kind,
            context: text.to_owned(),
            hint,
        }
    }

    pub fn render(&self) -> String {
        match &self.hint {
            Some(hint) => format!("{}（{hint}）", self.context),
            None => self.context.clone(),
        }
    }
}

/// M93-1：磁盘占用后台扫描结果。
pub struct DuResult {
    pub base: PathBuf,
    pub entries: Vec<(String, u64)>,
    pub total: u64,
    pub scanned: usize,
    /// M95-5：`:du --tree` 按路径层级缩进显示。
    pub tree: bool,
}

/// M92-1：异步目录加载结果（generation 丢弃过期结果）。
pub struct DirLoadResult {
    pub generation: u64,
    pub tab_id: usize,
    pub right: bool,
    pub path: PathBuf,
    pub entries: std::io::Result<Vec<crate::tab::FileItem>>,
}

/// SORT-PREFETCH：后台元数据补齐分块（generation 防过期；done 收尾）。
/// items 为 `Option<FileItem>`——stat 失败（条目已消失）保留原条目，
/// 索引对齐不因个别失败而错位。
pub struct AttrsPrefetch {
    pub generation: u64,
    pub tab_id: usize,
    pub right: bool,
    pub start: usize,
    pub total: usize,
    pub items: Vec<Option<crate::tab::FileItem>>,
    pub done: bool,
}

/// SORT-PREFETCH：后台补齐 worker——按名 stat 重建条目并分块回传
/// （chunk 4096；stat 失败回传 None，UI 侧保留原条目，索引不错位）。
fn spawn_attrs_worker(
    tx: std::sync::mpsc::Sender<AttrsPrefetch>,
    generation: u64,
    tab_id: usize,
    right: bool,
    root: std::path::PathBuf,
    names: Vec<String>,
) {
    std::thread::spawn(move || {
        const CHUNK: usize = 4096;
        let total = names.len();
        let mut start = 0usize;
        while start < total {
            let end = (start + CHUNK).min(total);
            let items: Vec<Option<crate::tab::FileItem>> = names[start..end]
                .iter()
                .map(|name| crate::tab::FileItem::from_path(&root, name))
                .collect();
            let _ = tx.send(AttrsPrefetch {
                generation,
                tab_id,
                right,
                start,
                total,
                items,
                done: false,
            });
            start = end;
        }
        let _ = tx.send(AttrsPrefetch {
            generation,
            tab_id,
            right,
            start: total,
            total,
            items: Vec::new(),
            done: true,
        });
    });
}

/// M103-1：传输 worker 完成事件（只含标识与结果，UI 据此更新队列）。
pub struct TransferDone {
    pub src: PathBuf,
    pub dest: PathBuf,
    pub remote: String,
    pub direction: crate::app::TransferDirection,
    pub result: Result<(), (u64, String)>,
}

/// M85：单张图片的线程化协议状态。每图独立请求/响应通道：切换图片时旧
/// `ThreadProtocol` 连同发送端被丢弃，在途的旧 id 请求无法串进新图（H3）。
pub struct ThreadPreview {
    pub path: PathBuf,
    /// PREVIEW-FIX/IMGUX：图片页/帧与 PDF 视觉页共用；与 path 共同构成协议缓存键。
    pub page: Option<u32>,
    pub rect: ratatui::layout::Rect,
    pub proto: ratatui_image::thread::ThreadProtocol,
    pub rx: std::sync::mpsc::Receiver<ResizeResult>,
    /// 编码失败后的节流重试时刻：一次失败不能永久空白。
    pub retry_after: Option<std::time::Instant>,
    /// PREVIEW-FIX：后台 resize+encode 请求在途（`ThreadProtocol` 已取走 inner）。
    /// 纳入 `has_pending_background_work`，避免 idle skip 吞掉结果帧。
    pub pending: bool,
    /// IMGUX-FIX3：当前渲染缩放比例（Sixel 超限自动缩小；路径/页切换重置 1.0）。
    pub scale: f32,
    /// IMGUX-FIX3：已尝试的 Sixel 自动缩放次数（达到上限仍超限才 halfblocks）。
    pub sixel_shrink_attempts: u8,
    /// IMGUX-FIX3：已耗尽自动缩放，最后回退 halfblocks。
    pub fallback_halfblocks: bool,
    /// IMGUX-FIX3：Sixel 超限后待下一帧按新 scale（或 halfblocks）重建协议
    /// （一次性标志，避免把编码在途的 protocol_type=None 误判为需重建）。
    pub pending_scale_rebuild: bool,
}

/// SEARCH-UX-1：面板类列表（frecency 面板 / 搜索视图）选中项变化后的防抖判定——
/// 目标变了就重新计时，稳定满 `debounce_ms` 才放行；首次或已稳定直接放行
/// （之后由 ensure 去重）。两个面板共用，避免同一套判定写两遍。
pub(crate) fn settled_preview_target(
    debounce: &mut Option<(String, std::time::Instant)>,
    path: &Path,
    debounce_ms: u64,
) -> Option<PathBuf> {
    let key = path.to_string_lossy().to_string();
    match debounce.as_ref() {
        Some((k, since)) if k == &key => {
            if crate::tab::preview_debounce_due(*since, debounce_ms) {
                *debounce = None;
                Some(path.to_path_buf())
            } else {
                None
            }
        }
        Some(_) => {
            *debounce = Some((key, std::time::Instant::now()));
            None
        }
        None => Some(path.to_path_buf()),
    }
}

/// 需要 worker 线程预计算的预览：Office / 归档、开启渲染的 Markdown、以及未开
/// 视觉页的 PDF（文本提取）。
pub(crate) fn is_heavy_preview(path: &Path, markdown_render: bool, pdf_image_pages: u32) -> bool {
    let _ = pdf_image_pages; // FIX-PDF-TEXT：PDF 文本 worker 不再限定 pdf_image_pages==0
    let kind = crate::preview::preview_kind(path);
    let is_md = path.extension().is_some_and(|e| {
        matches!(
            e.to_string_lossy().to_ascii_lowercase().as_str(),
            "md" | "markdown"
        )
    });
    matches!(
        kind,
        crate::preview::PreviewKind::Office | crate::preview::PreviewKind::Archive
    ) || (is_md && markdown_render)
        || kind == crate::preview::PreviewKind::Pdf
}

impl AppState {
    /// FIX-1222：当前实际操作侧别（'L'/'R'）。投影期 focus 临时为 Left，
    /// 但真实焦点是右栏——记录/历史/会话评分统一用它避免左右混淆。
    pub fn active_side(&self) -> char {
        if self.in_right_projection || self.active_tab().focus == crate::tab::Focus::Right {
            'R'
        } else {
            'L'
        }
    }

    /// PERF-IDLE：是否有后台工作进行中（有 pending 的解码/预览/传输/作业结果待收割）。
    /// 用于 run loop 静止时决定是否跳过重画——有后台结果即将到达时必须画。
    pub fn has_pending_background_work(&self) -> bool {
        let thread_pending = |slot: &std::cell::RefCell<Option<ThreadPreview>>| {
            slot.try_borrow()
                .ok()
                .is_some_and(|guard| guard.as_ref().is_some_and(|p| p.pending))
        };
        self.special_pending.is_some()
            || self.md_preview_pending.is_some()
            || self.image_pending.is_some()
            // IMGUX-FIX2：网格缩略图在途期间驱动 spinner 动画帧与结果重绘。
            || !self.thumb_pending.is_empty()
            // PDF-LIMIT：后台 PDF 视觉页结果到达时必须重画，否则 idle skip 吞掉帧。
            || self.pdf_page_pending.is_some()
            // PREVIEW-FIX：Viewer 文本载荷与线程化协议 resize 结果也属于后台工作。
            || self
                .tabs
                .get(self.active)
                .is_some_and(|t| t.viewer_pending.is_some())
            || thread_pending(&self.thread_preview)
            || thread_pending(&self.pdf_thread_preview)
            || self.transfer_queue.iter().any(|e| e.in_flight)
            || self.job_rx_try_ready()
    }

    /// 内部辅助：job channel 是否有就绪结果（try_recv 不阻塞）。
    fn job_rx_try_ready(&self) -> bool {
        // job_rx 是 mpsc Receiver，无公开 try_recv 访问器时通过 len 估算——
        // 简化：只要 transfer_queue 非空且 in_flight 已算入上面，这里返回 false。
        // 真正的 spinner 动画由 tick 驱动，静止时 spinner 停帧可接受。
        false
    }

    /// SEARCH-UX-1：搜索视图（`O` / `:grep` 结果）选中项的重型预览启动点——
    /// Markdown / Office / PDF 文本走与目录预览、frecency 面板同一条后台渲染链，
    /// 防抖判定与 frecency 面板共用 [`settled_preview_target`]。此前只有「目录
    /// 光标的预览目标」和 frecency 面板两个启动点，搜索视图的选中项从不触发，
    /// `.md` 一直停在「加载中」。
    pub fn ensure_live_find_preview(&mut self, markdown_width: u16) {
        let debounce_ms = self.config.ui.preview_debounce_ms;
        let markdown_render = self.config.preview.markdown_render;
        let pdf_image_pages = self.config.preview.pdf_image_pages;
        let external = self.config.preview.archive_external_listing;
        let target = match self.live_find.as_mut().filter(|lf| lf.preview_open) {
            Some(lf) => {
                let path = lf.selected().map(|item| item.path.clone());
                match path {
                    Some(path) => {
                        settled_preview_target(&mut lf.preview_debounce_since, &path, debounce_ms)
                    }
                    None => {
                        lf.preview_debounce_since = None;
                        None
                    }
                }
            }
            None => None,
        };
        let Some(path) = target else {
            return;
        };
        if is_heavy_preview(&path, markdown_render, pdf_image_pages) {
            self.ensure_special_preview_at_width(&path, external, markdown_width);
        }
    }

    /// M117：当前预览实际会渲染的图片目标，以及是否完整渲染。
    /// 搜索视图打开时以它的选中条目为准（SEARCH-UX-1，覆盖在上层、完整渲染）；
    /// frecency 面板打开时以选中条目为准（未聚焦只显示元数据，不需要解码）；
    /// 否则取 tab 的预览目标（普通侧栏与 `:view` 都要完整渲染）。
    pub fn rendered_image_target(&self) -> Option<(PathBuf, bool)> {
        if let Some(lf) = self.live_find.as_ref().filter(|lf| lf.preview_open) {
            let path = lf.selected().map(|item| item.path.clone())?;
            return Some((path, true));
        }
        let tab = self.active_tab();
        if let Some(pane) = tab.pane_frecency.as_ref() {
            if !(self.config.preview.frecency_preview || pane.preview_open) {
                return None;
            }
            let visible = crate::app::exec::filter_frecency_pane(pane);
            let path = visible.get(pane.cursor).map(|e| PathBuf::from(&e.path))?;
            return Some((path, pane.preview_focus));
        }
        tab.preview_target().map(|p| (p, true))
    }

    /// IMGUX：当前预览图片页/帧（与 viewer 路径一致时取 viewer.page，否则 0）。
    pub(crate) fn preview_image_page(&self, path: &std::path::Path) -> u32 {
        self.active_tab()
            .viewer
            .as_ref()
            .filter(|v| v.path.as_deref() == Some(path))
            .map(|v| v.page)
            .unwrap_or(0)
    }

    /// M117/IMGUX：图片预览状态（Ready / Decoding / TimedOut / Failed）。
    pub fn image_preview_status(&self, path: &std::path::Path) -> ImagePreviewStatus {
        self.image_preview_status_for(path, 0)
    }

    pub fn image_preview_status_for(
        &self,
        path: &std::path::Path,
        page: u32,
    ) -> ImagePreviewStatus {
        let key = (path.to_path_buf(), page);
        if self.image_cache.peek(&key).is_some() {
            return ImagePreviewStatus::Ready;
        }
        if self.image_pending.as_ref() == Some(&key) {
            if self
                .image_pending_since
                .is_some_and(|t| t.elapsed() >= IMAGE_DECODE_TIMEOUT)
            {
                return ImagePreviewStatus::TimedOut;
            }
            return ImagePreviewStatus::Decoding;
        }
        if self
            .image_failed
            .as_ref()
            .is_some_and(|(p, pg, _)| p == path && *pg == page)
        {
            return ImagePreviewStatus::Failed;
        }
        ImagePreviewStatus::Decoding
    }

    /// FIX-LONG-LINE-WRAP-1：文本预览缓存键（path + mtime + size）。
    pub(crate) fn text_preview_key(path: &std::path::Path) -> HighlightCacheKey {
        let meta = std::fs::metadata(path).ok();
        (
            path.to_path_buf(),
            meta.as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0),
            meta.as_ref().map(|m| m.len()).unwrap_or(0),
        )
    }

    /// FIX-LONG-LINE-WRAP-1：按当前宽与文本缓存构建/命中软换行显示行。
    pub(crate) fn ensure_preview_wrap(&self, path: &std::path::Path, content_width: u16) -> bool {
        if !self.config.preview.wrap_lines {
            if let Ok(mut guard) = self.preview_wrap.try_borrow_mut() {
                *guard = None;
            }
            return false;
        }
        let key = Self::text_preview_key(path);
        if let Ok(guard) = self.preview_wrap.try_borrow()
            && guard
                .as_ref()
                .is_some_and(|(k, w, _, _)| *k == key && *w == content_width)
        {
            return true;
        }
        let Some(lines) = self
            .text_preview_cache
            .try_borrow_mut()
            .ok()
            .and_then(|mut c| c.get_cloned(&key))
        else {
            return false;
        };
        let (display, map) = crate::app::wrap_plain_lines(&lines, content_width as usize);
        if let Ok(mut guard) = self.preview_wrap.try_borrow_mut() {
            *guard = Some((key, content_width, display, map));
        }
        true
    }

    /// M121：当前预览焦点下的显示行（Markdown 用缓存样式行去样式）。
    pub(crate) fn preview_focus_lines(&self) -> Option<Vec<String>> {
        let tab = self.active_tab();
        if tab.viewer.is_some() && tab.preview_focus {
            // FIX-LONG-LINE-PERF-1：优先命中文本预览缓存（含超大单行 HTML），
            // 避免每次 n/N 都重新整文件读取+解码。
            if let Some(md) = self.markdown_viewer_lines() {
                return Some(md);
            }
            // FIX-LONG-LINE-WRAP-1：软换行模式下导航/搜索按显示行进行。
            if self.config.preview.wrap_lines
                && let Some(path) = tab.preview_target()
                && let Ok(guard) = self.preview_wrap.try_borrow()
                && let Some((_, _, disp, _)) = guard.as_ref()
                && guard
                    .as_ref()
                    .is_some_and(|(k, _, _, _)| *k == Self::text_preview_key(&path))
            {
                return Some(disp.clone());
            }
            if let Some(path) = tab.preview_target() {
                let key = Self::text_preview_key(&path);
                if let Ok(mut cache) = self.text_preview_cache.try_borrow_mut()
                    && let Some(hit) = cache.get_cloned(&key)
                {
                    return Some((*hit).clone());
                }
            }
            return Some(tab.viewer_lines().map(|(l, _)| l).unwrap_or_default());
        }
        if tab.pane_frecency.as_ref().is_some_and(|p| p.preview_focus) {
            let pane = tab.pane_frecency.as_ref()?;
            let entry = crate::app::frecency_visible_entry(pane)?;
            let path = std::path::PathBuf::from(&entry.path);
            // 不存在的物理目标不产生占位行（避免把预览滚动钳到 0/1 行）。
            if !path.exists() && !path.is_dir() {
                return Some(Vec::new());
            }
            if matches!(
                path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()),
                Some(ext) if ext == "md" || ext == "markdown"
            ) && let Some((_, _, lines)) = self.md_preview.peek(&path)
            {
                return Some(
                    lines
                        .iter()
                        .map(|l| {
                            l.spans
                                .iter()
                                .map(|s| s.content.as_ref())
                                .collect::<String>()
                        })
                        .collect(),
                );
            }
            return Some(
                crate::preview::preview_lines(&path, 100_000)
                    .into_iter()
                    .map(|l| l.content.as_ref().to_owned())
                    .collect(),
            );
        }
        None
    }

    /// FIX-LONG-LINE-WRAP-1：软换行模式下把物理行号换算为显示行下标（`G` / `:N` 用）。
    pub(crate) fn wrap_phys_to_display_row(&self, phys_line: usize) -> Option<usize> {
        let tab = self.active_tab();
        tab.preview_target()?;
        if !self.config.preview.wrap_lines {
            return None;
        }
        let guard = self.preview_wrap.try_borrow().ok()?;
        let (_, _, _, map) = guard.as_ref()?;
        let target = phys_line.saturating_sub(1);
        map.iter()
            .position(|&(phys, chunk)| phys == target && chunk == 0)
    }

    /// FIX-LONG-LINE-WRAP-1：软换行显示行数与物理行数的状态栏口径同步。
    /// 返回 `(当前物理行号, 物理总行数)`（vim 口径），None = 未启用软换行。
    pub(crate) fn wrap_status_counts(&self) -> Option<(usize, usize)> {
        let tab = self.active_tab();
        if !tab.preview_focus || !self.config.preview.wrap_lines {
            return None;
        }
        let path = tab.preview_target()?;
        let v = tab.viewer.as_ref()?;
        let guard = self.preview_wrap.try_borrow().ok()?;
        let (_, _, disp, map) = guard.as_ref()?;
        if !guard
            .as_ref()
            .is_some_and(|(k, _, _, _)| *k == Self::text_preview_key(&path))
        {
            return None;
        }
        if disp.is_empty() || map.is_empty() {
            return None;
        }
        let idx = v.scroll.min(map.len() - 1);
        let physical_total = map.iter().map(|&(phys, _)| phys).max().unwrap_or(0) + 1;
        Some((map[idx].0 + 1, physical_total))
    }

    /// FIX-LONG-LINE-WRAP-1：把预览查看器的 `line_count` 同步为软换行显示行数，
    /// 避免 `G`/`j/k` 与滚动钳制仍使用物理行数（导致到不了末行）。
    pub(crate) fn sync_viewer_wrap_line_count(&mut self) {
        if let Some((cur, total)) = self.wrap_status_counts() {
            let _ = (cur, total);
        }
        let tab = self.active_tab();
        if !tab.preview_focus || !self.config.preview.wrap_lines {
            return;
        }
        let Some(path) = tab.preview_target() else {
            return;
        };
        let display_len = self.preview_wrap.try_borrow().ok().and_then(|g| {
            g.as_ref()
                .filter(|(k, _, _, _)| *k == Self::text_preview_key(&path))
                .map(|(_, _, d, _)| d.len())
        });
        if let Some(len) = display_len
            && let Some(v) = self.active_tab_mut().viewer.as_mut()
        {
            v.line_count = len;
        }
    }

    /// M121：`N/M` 三态——预览焦点时返回 (当前, 总数, 是否匹配计数)。
    pub(crate) fn preview_status_counts(&self) -> Option<(usize, usize, bool)> {
        let tab = self.active_tab();
        let (scroll, query, match_index) = if tab.preview_focus {
            let v = tab.viewer.as_ref()?;
            (v.scroll, v.query.as_deref(), v.match_line)
        } else {
            let p = tab.pane_frecency.as_ref()?;
            (
                p.preview_scroll,
                p.preview_query.as_deref(),
                p.preview_match,
            )
        };
        // FIX-SYNTAX-STATE-CACHE：无搜索查询时无需克隆整个软换行显示行集合。
        if let Some(q) = query.filter(|q| !q.is_empty()) {
            let lines = self.preview_focus_lines()?;
            // FIX-CURSEARCH-OCC：按出现次数计数（同行多个匹配分别计数）。
            let occ = crate::tab::all_match_occurrences(&lines, q);
            if !occ.is_empty() {
                let cur = if tab.preview_focus {
                    match_index.min(occ.len() - 1) + 1
                } else {
                    let line_ord = occ
                        .iter()
                        .position(|&(l, _, _)| l >= match_index)
                        .unwrap_or(0);
                    line_ord + 1
                };
                return Some((cur, occ.len(), true));
            }
        }
        if let Some((cur, total)) = self.preview_page_counts() {
            return Some((cur, total, false));
        }
        // FIX-LONG-LINE-WRAP-1：无搜索时状态栏显示 vim 口径物理行号/总行数。
        if let Some((cur, total)) = self.wrap_status_counts() {
            return Some((cur, total, false));
        }
        // 预览焦点可免克隆取总行数；frecency 面板预览仍沿用 preview_focus_lines 口径。
        let total = if tab.preview_focus {
            self.preview_focus_line_count().unwrap_or(1)
        } else {
            self.preview_focus_lines()?.len()
        };
        Some((scroll.saturating_add(1).min(total), total, false))
    }

    /// FIX-SYNTAX-STATE-CACHE：不克隆显示行集合的轻量总行数（默认状态栏用）。
    fn preview_focus_line_count(&self) -> Option<usize> {
        let tab = self.active_tab();
        if tab.viewer.is_some() && tab.preview_focus {
            if let Some(md) = self.markdown_viewer_lines() {
                return Some(md.len());
            }
            if self.config.preview.wrap_lines
                && let Some(path) = tab.preview_target()
                && let Ok(guard) = self.preview_wrap.try_borrow()
                && let Some((_, _, disp, _)) = guard.as_ref()
                && guard
                    .as_ref()
                    .is_some_and(|(k, _, _, _)| *k == Self::text_preview_key(&path))
            {
                return Some(disp.len());
            }
            if let Some(path) = tab.preview_target() {
                let key = Self::text_preview_key(&path);
                if let Some(hit) = self
                    .text_preview_cache
                    .try_borrow_mut()
                    .ok()
                    .and_then(|mut c| c.get_cloned(&key))
                {
                    return Some(hit.len());
                }
            }
            return Some(tab.viewer_lines().map(|(l, _)| l).unwrap_or_default().len());
        }
        None
    }

    /// IMGUX：S2 图片多页/PDF 视觉页的 `(当前页 1-based, 总页数)`；
    /// 仅在页码已知且无活动搜索时返回（状态栏页指示）。
    pub(crate) fn preview_page_counts(&self) -> Option<(usize, usize)> {
        let tab = self.active_tab();
        if !tab.preview_focus {
            return None;
        }
        let viewer = tab.viewer.as_ref()?;
        if viewer.query.as_deref().is_some_and(|q| !q.is_empty()) {
            return None;
        }
        let path = viewer.path.as_ref()?;
        match crate::preview::preview_kind(path) {
            crate::preview::PreviewKind::Image => {
                let total = crate::image::cached_frame_count(path).unwrap_or(0);
                if total > 1 {
                    let page = viewer.page.min(total - 1);
                    Some((page as usize + 1, total as usize))
                } else {
                    None
                }
            }
            crate::preview::PreviewKind::Pdf => {
                if self.config.preview.pdf_image_pages == 0 {
                    return None;
                }
                let total = if crate::pdf::is_oversized_pdf(path) {
                    1
                } else {
                    crate::pdf::cached_pdf_page_count(path).unwrap_or(0)
                };
                if total > 0 {
                    let page = viewer.page.min(total - 1);
                    Some((page as usize + 1, total as usize))
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    pub(crate) fn markdown_viewer_lines(&self) -> Option<Vec<String>> {
        if !self.config.preview.markdown_render {
            return None;
        }
        let path = self.active_tab().viewer.as_ref()?.path.as_ref()?;
        let is_markdown = path.extension().is_some_and(|e| {
            matches!(
                e.to_string_lossy().to_ascii_lowercase().as_str(),
                "md" | "markdown"
            )
        });
        // PDF-OPT-1：视觉失败/等待期文本回退同样复用文本查看器行集，
        // 使 `/` 搜索、`n/N`、`:N`、`j/k` 等查看器快捷键可用。
        if !is_markdown && crate::preview::preview_kind(path) == crate::preview::PreviewKind::Pdf {
            return self
                .special_preview
                .peek(path)
                .map(|(_, lines)| lines.to_vec());
        }
        if !is_markdown {
            return None;
        }
        let Some((_, _, lines)) = self.md_preview.peek(path) else {
            return Some(Vec::new());
        };
        Some(
            lines
                .iter()
                .map(|line| {
                    line.spans
                        .iter()
                        .map(|span| span.content.as_ref())
                        .collect::<String>()
                })
                .collect(),
        )
    }

    /// M60-1：目标稳定后投递后台预览任务（不阻塞 UI 线程）。
    /// M115：查看器行数校正。`toggle_view()`（`w`）用原始文本行数初始化
    /// `line_count`，但 Markdown 实际展示的是后台渲染的**样式行**（宽度换行后
    /// 常为源行数的 1.5–2 倍）。当该文件此前已在预览窗格渲染并命中缓存时，
    /// `ensure_special_preview_at_width` 直接返回，不会有异步结果来同步行数，
    /// 于是 `G` 用原文行数钳制滚动、停在文件中段。这里每帧按缓存校正。
    pub fn sync_markdown_viewer_line_count(&mut self, markdown_width: u16) {
        if !self.config.preview.markdown_render {
            return;
        }
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        if !tab.view_mode {
            return;
        }
        let Some(v) = tab.viewer.as_ref() else {
            return;
        };
        let Some(path) = v.path.clone() else {
            return;
        };
        let is_md = path.extension().is_some_and(|e| {
            matches!(
                e.to_string_lossy().to_ascii_lowercase().as_str(),
                "md" | "markdown"
            )
        });
        if !is_md {
            return;
        }
        let n = match self.md_preview.peek(&path) {
            Some((_, width, lines)) if *width == markdown_width => lines.len(),
            _ => return,
        };
        if n == 0 {
            return;
        }
        if let Some(tab) = self.tabs.get_mut(self.active)
            && let Some(v) = tab.viewer.as_mut()
            && v.path.as_deref() == Some(path.as_path())
        {
            v.line_count = n;
            v.total_lines = n;
            v.scroll = v.scroll.min(n.saturating_sub(1));
        }
    }

    pub fn refresh_viewer_async(&mut self, markdown_width: u16) {
        let debounce_ms = self.config.ui.preview_debounce_ms;
        // FIX-15：先算「目标是否已就绪」（md/special/image 缓存命中）——
        // 已就绪回访不进入 pending/「加载中」占位路径（borrow 顺序：先不可
        // 变借用算 ready，再可变借用刷新）。
        let target = self.active_tab().preview_target();
        let ready = target
            .as_ref()
            .is_some_and(|p| self.target_preview_ready(p, markdown_width));
        // SCROLL-FIX：Office/归档由 `special_preview` worker 独占（渲染层直接
        // 读 special_preview 或元数据面板）。不得投递通用文本 Viewer 载荷，
        // 否则其递增共享 `preview_generation` 会丢弃在途 special 结果、留下
        // `special_pending` 永真；也不得让 follow 对其反复重设 viewer_pending
        // （流式无索引归档走元数据分支时没有 Viewer 结果可提交 path）。
        let special_owner = target.as_ref().is_some_and(|p| {
            matches!(
                crate::preview::preview_kind(p),
                crate::preview::PreviewKind::Office | crate::preview::PreviewKind::Archive
            )
        });
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return;
        };
        if special_owner {
            let path = target.as_ref().expect("special_owner implies target");
            let lower_name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            let streaming_without_index = crate::preview::is_streaming_archive(&lower_name)
                && !crate::archive::index_ready(path);
            // 已就绪 / 已有在途 special / 流式无索引（只显示元数据）都不需要
            // 通用 Viewer 的 debounce pending；其余目标仅复用 follow 的防抖计时，
            // 到期后交回主循环的 special 启动点，绝不投递 Viewer 载荷。
            if ready
                || self.special_pending.as_deref() == Some(path.as_path())
                || streaming_without_index
            {
                tab.viewer_pending = None;
                return;
            }
            if tab.refresh_viewer_follow(debounce_ms, |_| false).is_some() {
                tab.viewer_pending = None;
            }
            return;
        }
        // FIX-16：follow 返回 None（同目标 / 防抖未到 / 缓存已就绪）时早退，
        // 恢复 FIX-15 前的门禁——否则已缓存的 Office/归档/图片每次刷新都会
        // 投递文本 Viewer 载荷，结果到达后整体替换 viewer 状态并丢 debounce。
        let Some(target) =
            tab.refresh_viewer_follow(debounce_ms, |p| target.as_ref() == Some(p) && ready)
        else {
            return;
        };
        // M114：Markdown 走专用异步渲染且行数是「渲染后样式行」，不能被原始
        // 文本 Viewer 载荷的行数覆盖——否则 G 用原文行数滚动，落在文件中段。
        let is_md = target.extension().is_some_and(|e| {
            matches!(
                e.to_string_lossy().to_ascii_lowercase().as_str(),
                "md" | "markdown"
            )
        });
        if is_md && self.config.preview.markdown_render {
            return;
        }
        // FIX-17：follow 在防抖到期时已清 pending，这里在发起异步加载前重新
        // 置回——时间戳故意设为「已过防抖期」（debounce_ms + 1ms 前），让渲染
        // 的 due 检查立即通过，给出真正加载期间的乐观反馈。防抖期间（follow
        // 内部设的 pending 时间戳在 now，due=false）不触发 loading 占位，
        // 避免快速 j/k 时每帧都闪「加载中…」。
        let loading_start = std::time::Instant::now()
            .checked_sub(std::time::Duration::from_millis(debounce_ms + 1))
            .unwrap_or(std::time::Instant::now());
        tab.viewer_pending = Some((target.clone(), loading_start));
        // SCROLL-PERF：递增前若已有在途 special worker（viewer_pending 刚被本次
        // 赋值，不能用），视为被取消。
        if self.special_pending.is_some() {
            crate::perf_log::inc_preview_cancelled();
        }
        self.preview_generation = self.preview_generation.wrapping_add(1);
        let generation = self.preview_generation;
        let cancel = crate::preview::PreviewCancel::capture(&self.preview_cancel);
        let tx = self.preview_tx.clone();
        let threshold = self.config.preview.virtual_text_threshold;
        // SCROLL-PERF：记录 worker spawn（disabled 时闭包不执行）。
        let spawn_path = target.clone();
        crate::perf_log::record("preview_spawn", || {
            format!(
                "\"path\":\"{}\",\"kind\":\"{}\",\"generation\":{generation}",
                spawn_path.display(),
                crate::perf_log::preview_kind(&spawn_path)
            )
        });
        std::thread::spawn(move || {
            if cancel.stale() {
                crate::preview::record_cancel_done(&target, "text", generation);
                return;
            }
            let started = std::time::Instant::now();
            let payload = crate::preview::load_viewer_payload_at(&target, threshold);
            if cancel.stale() {
                crate::preview::record_cancel_done(&target, "text", generation);
                return;
            }
            // SCROLL-PERF：记录 worker 完成耗时（结果发送前）。
            let dur_ms = started.elapsed().as_secs_f64() * 1000.0;
            crate::perf_log::record("preview_done", || {
                format!(
                    "\"path\":\"{}\",\"kind\":\"{}\",\"dur_ms\":{dur_ms:.3},\"generation\":{generation}",
                    target.display(),
                    crate::perf_log::preview_kind(&target)
                )
            });
            let _ = tx.send(PreviewJobResult {
                generation,
                kind: PreviewJobKind::Viewer,
                payload,
                image: None,
            });
        });
    }

    /// PP-8-S2 / PREVIEW-FIX：S1/S2 的 PDF 视觉页栅格化与 PNG 解码预缩放统一走
    /// 后台 worker——渲染线程只读 `pdf_preview` 与 `pdf_thread_preview`。
    /// `w` 首次开启 S1 即派发（不要求先 Tab 进 S2）；取消靠 `preview_cancel` token
    /// （目标文件变化才 bump，翻页不 bump）；pending 按 (path, page) 去重与清理，
    /// 故翻页时旧页 worker finishing 不会误清新页 pending。
    pub fn refresh_pdf_page_async(&mut self) {
        let (path, page, prefer) = {
            let Some(tab) = self.tabs.get(self.active) else {
                return;
            };
            if !tab.view_mode || tab.pane_frecency.is_some() || self.live_find.is_some() {
                self.pdf_visual_seen = None;
                self.pdf_visual_nav_since = None;
                return;
            }
            let Some(viewer) = tab.viewer.as_ref() else {
                return;
            };
            // S1 目标取当前光标文件（导航新目标）；S2 取查看器当前文件（翻页）。
            let path = if tab.preview_focus {
                let Some(p) = viewer.path.clone() else {
                    return;
                };
                p
            } else {
                match tab.preview_target().or_else(|| viewer.path.clone()) {
                    Some(p) => p,
                    None => return,
                }
            };
            let is_pdf = crate::preview::preview_kind(&path) == crate::preview::PreviewKind::Pdf;
            // PREVIEW-FIX：S1 视觉页导航防抖——首次 `w`/`:view` 进入立即派发
            // （seen=None），导航换目标记录时刻并在 `preview_debounce_ms` 到期前
            // 不派发（窗口内移动不生成中间页）。S2 翻页不走防抖。
            if !tab.preview_focus {
                let debounce_ms = self.config.ui.preview_debounce_ms;
                let active = self.active;
                let seen_same = self
                    .pdf_visual_seen
                    .as_ref()
                    .is_some_and(|(tab_idx, p)| *tab_idx == active && p == &path);
                if !seen_same {
                    let first_open = self.pdf_visual_seen.is_none()
                        || self
                            .pdf_visual_seen
                            .as_ref()
                            .is_some_and(|(tab_idx, _)| *tab_idx != active);
                    self.pdf_visual_seen = Some((active, path.clone()));
                    self.pdf_visual_nav_since = None;
                    if !first_open && debounce_ms > 0 && is_pdf {
                        self.pdf_visual_nav_since = Some(std::time::Instant::now());
                        return;
                    }
                }
                if !is_pdf {
                    self.pdf_visual_nav_since = None;
                    return;
                }
                if let Some(since) = self.pdf_visual_nav_since {
                    if since.elapsed() < std::time::Duration::from_millis(debounce_ms) {
                        return;
                    }
                    self.pdf_visual_nav_since = None;
                }
            }
            if !is_pdf || self.config.preview.pdf_image_pages == 0 {
                return;
            }
            // PREVIEW-FIX：S1 目标切换后，旧 viewer.path 可能仍指向上一个文件
            // （PAGE_CACHE 命中时 refresh_viewer_follow 不再投递 Viewer 文本载荷）；
            // 只有目标与 viewer.path 一致才沿用其页码，否则按新文件第 0 页处理。
            let same_viewer_path = viewer.path.as_deref() == Some(path.as_path());
            let viewer_page = if same_viewer_path { viewer.page } else { 0 };
            // PDF-LIMIT：大 PDF 只请求第 0 页（翻页键也被禁用）。
            let page = if crate::pdf::is_oversized_pdf(&path) {
                0
            } else {
                viewer_page
            };
            (path, page, self.config.preview.pdf_prefer_image)
        };
        let key = (path.clone(), page);
        // 已解码 / 已失败 / 同目标在途 → 不重复 spawn。
        if self.pdf_page_pending.as_ref() == Some(&key)
            || self
                .pdf_preview
                .as_ref()
                .is_some_and(|(p, pg, _)| p == &path && *pg == page)
            || self
                .pdf_preview_failed
                .as_ref()
                .is_some_and(|(p, pg)| p == &path && *pg == page)
        {
            return;
        }
        let Some(slot) = PreviewSlot::acquire() else {
            return;
        };
        if self.pdf_page_pending.is_some() {
            crate::perf_log::inc_preview_cancelled();
        }
        self.pdf_page_pending = Some(key);
        let cancel = crate::preview::PreviewCancel::capture(&self.preview_cancel);
        // PP-8-S2：不递增 `preview_generation`——它与 Viewer/Special 结果共用，
        // 抬高会误丢弃在途文本结果。PdfPage 结果不按代次判过期（pending 按 (path,page) 清），
        // 取消只靠 `preview_cancel` token（目标文件变化才 bump）。
        let generation = self.preview_generation;
        let tx = self.preview_tx.clone();
        let max_side = self.config.preview.image_max_side.clamp(1, 4096);
        crate::perf_log::record("preview_spawn", || {
            format!(
                "\"path\":\"{}\",\"kind\":\"pdf_page\",\"page\":{page},\"generation\":{generation}",
                path.display()
            )
        });
        let worker_path = path.clone();
        std::thread::spawn(move || {
            let _slot = slot;
            let started = std::time::Instant::now();
            let png = crate::pdf::cached_visual_page_png(&worker_path, page, prefer);
            // PREVIEW-FIX：PNG 解码与预缩放也留在后台；渲染线程只拿已解码图走
            // ThreadProtocol 编码缓存，绝不每帧 decode/new_protocol。
            let image = png
                .as_deref()
                .and_then(|p| crate::image::decode_for_preview(p, max_side).ok());
            // 取消检查点：目标文件变化则不报告完成（PNG 仍入缓存，渲染线程下次读新目标）。
            if cancel.stale() {
                crate::preview::record_cancel_done(&worker_path, "pdf_page", generation);
            } else {
                let dur_ms = started.elapsed().as_secs_f64() * 1000.0;
                crate::perf_log::record("preview_done", || {
                    format!(
                        "\"path\":\"{}\",\"kind\":\"pdf_page\",\"dur_ms\":{dur_ms:.3},\"generation\":{generation}",
                        worker_path.display()
                    )
                });
            }
            let _ = tx.send(PreviewJobResult {
                generation,
                kind: PreviewJobKind::PdfPage { page },
                payload: crate::preview::ViewerPayload {
                    path: worker_path.clone(),
                    lines: Vec::new(),
                    total: 0,
                    hex: false,
                },
                image,
            });
        });
    }

    /// FIX-15：预览目标内容是否已就绪——md 按 (路径, 宽度) 缓存、Office/归档/
    /// PDF(纯文本) 按 special 缓存、图片按解码缓存命中；文本走 Viewer worker
    /// （viewer.path 已更新，回访不闪）。就绪目标跳过 pending/占位，
    /// 避免「回访已预览过的 md/归档文件也反复闪加载中」。
    fn target_preview_ready(&self, path: &std::path::PathBuf, markdown_width: u16) -> bool {
        let is_md = path.extension().is_some_and(|e| {
            matches!(
                e.to_string_lossy().to_ascii_lowercase().as_str(),
                "md" | "markdown"
            )
        });
        if is_md {
            return self
                .md_preview
                .peek(path)
                .is_some_and(|(_, w, _)| *w == markdown_width);
        }
        match crate::preview::preview_kind(path) {
            crate::preview::PreviewKind::Office | crate::preview::PreviewKind::Archive => {
                self.special_preview.peek(path).is_some()
            }
            crate::preview::PreviewKind::Pdf => {
                // FIX-16：文本回退缓存或视觉页缓存命中算就绪（页 0 默认展示页）。
                // PP-8：视觉页只查 PAGE_CACHE——原 cached_visual_page_png 在 miss
                // 时同步跑 pdf-inspector + pdftoppm，S1 目录滚动落到 PDF 阻塞数秒；
                // 就绪判定不做任何渲染/外部进程调用（VIEW-CONTRACT §4.2）。
                self.special_preview.peek(path).is_some()
                    || crate::pdf::has_cached_visual_page(path, 0)
                    || self
                        .pdf_preview
                        .as_ref()
                        .is_some_and(|(p, pg, _)| p == path && *pg == 0)
            }
            crate::preview::PreviewKind::Image => {
                let page = self.preview_image_page(path);
                self.image_cache.peek(&(path.clone(), page)).is_some()
            }
            _ => false,
        }
    }

    /// M60-3/M85：图片解码投递后台；同路径已有解码或在途则跳过。
    /// M85：使用**独立代次**，viewer job 递增不会让图片结果被丢弃。
    pub fn ensure_image_preview(&mut self, path: &std::path::Path) {
        self.ensure_image_preview_page(path, 0);
    }

    /// IMGUX：按 (路径, 页/帧) 投递主预览图片解码；LRU 命中零解码。
    pub fn ensure_image_preview_page(&mut self, path: &std::path::Path, page: u32) {
        let key = (path.to_path_buf(), page);
        if self.image_cache.peek(&key).is_some() {
            return;
        }
        if self.image_pending.as_ref() == Some(&key) {
            return;
        }
        // IMGUX-FIX：目标正好命中在途预取 key——直接提升为当前主任务，等待该
        // 预取结果并按主结果处理（不重复解码、不 bump generation）。
        if self.image_prefetching.contains(&key) {
            self.image_pending = Some(key);
            self.image_pending_since = Some(std::time::Instant::now());
            return;
        }
        // PERF-FIX P2：图片解码也纳入并发限流（S1 快速滚动经过图片时
        // 每张 ~3s，不限流会堆积）。超限跳过本次 spawn（下一帧再试）。
        let Some(slot) = PreviewSlot::acquire() else {
            return;
        };
        // M117：失败后冷却 5 秒再重试，避免失败图每帧重解码、闪烁不停。
        if let Some((failed, failed_page, at)) = self.image_failed.as_ref()
            && failed == path
            && *failed_page == page
            && at.elapsed() < IMAGE_DECODE_TIMEOUT
        {
            return;
        }
        if self
            .image_failed
            .as_ref()
            .is_some_and(|(p, pg, _)| p == path && *pg == page)
        {
            self.image_failed = None;
        }
        // SCROLL-PERF：递增前若已有在途图片解码 worker，视为被取消。
        if self.image_pending.is_some() {
            crate::perf_log::inc_preview_cancelled();
        }
        self.image_pending = Some(key.clone());
        self.image_pending_since = Some(std::time::Instant::now());
        let target = path.to_path_buf();
        self.image_generation = self.image_generation.wrapping_add(1);
        // 目标变更使旧代次相邻预取结果作废。
        self.image_prefetching.clear();
        let generation = self.image_generation;
        let max_side = self.config.preview.image_max_side.clamp(1, 4096);
        let tx = self.preview_tx.clone();
        // SCROLL-PERF：记录图片解码 worker spawn（disabled 时闭包不执行）。
        crate::perf_log::record("preview_spawn", || {
            format!(
                "\"path\":\"{}\",\"kind\":\"image\",\"page\":{page},\"generation\":{generation}",
                target.display()
            )
        });
        std::thread::spawn(move || {
            let _slot = slot;
            let started = std::time::Instant::now();
            if page == 0 {
                crate::image::probe_frame_count(&target);
            }
            let image = crate::image::decode_frame_for_preview(&target, page, max_side).ok();
            // SCROLL-PERF：记录 worker 完成耗时。
            let dur_ms = started.elapsed().as_secs_f64() * 1000.0;
            crate::perf_log::record("preview_done", || {
                format!(
                    "\"path\":\"{}\",\"kind\":\"image\",\"page\":{page},\"dur_ms\":{dur_ms:.3},\"generation\":{generation}",
                    target.display()
                )
            });
            let _ = tx.send(PreviewJobResult {
                generation,
                kind: PreviewJobKind::Image { page },
                payload: crate::preview::ViewerPayload {
                    path: target,
                    lines: Vec::new(),
                    total: 0,
                    hex: false,
                },
                image,
            });
        });
    }

    /// IMGUX：当前预览图片稳定解码后，空闲槽位预取序列相邻一张图片的解码缓存。
    /// 仅预览态；快速滚动/防抖期内当前图未解码，因此不会触发预取。
    pub fn maybe_prefetch_adjacent_image(&mut self) {
        if !self.image_prefetching.is_empty() {
            return;
        }
        let tab = self.active_tab();
        if !tab.view_mode || tab.thumb_grid.is_some() || tab.viewer_pending.is_some() {
            return;
        }
        if self.live_find.is_some() || tab.pane_frecency.is_some() {
            return;
        }
        let Some((path, full)) = self.rendered_image_target() else {
            return;
        };
        if !full || crate::preview::preview_kind(&path) != crate::preview::PreviewKind::Image {
            return;
        }
        let page = self.preview_image_page(&path);
        let current_key = (path.clone(), page);
        // 当前主图必须已稳定解码且没有主解码在途（防抖已完成）。
        if self.image_cache.peek(&current_key).is_none() || self.image_pending.is_some() {
            return;
        }
        let seq = self.active_tab().focused_image_sequence();
        if seq.len() < 2 {
            return;
        }
        let Some(idx) = seq.iter().position(|p| p == &path) else {
            return;
        };
        let mut candidates: Vec<usize> = Vec::new();
        if idx + 1 < seq.len() {
            candidates.push(idx + 1);
        }
        if idx > 0 {
            candidates.push(idx - 1);
        }
        for cand_idx in candidates {
            let cand = seq[cand_idx].clone();
            let key = (cand.clone(), 0u32);
            if self.image_cache.peek(&key).is_some()
                || self.image_prefetching.contains(&key)
                || self.image_pending.as_ref() == Some(&key)
            {
                continue;
            }
            if self.image_failed.as_ref().is_some_and(|(p, pg, at)| {
                p == &cand && *pg == 0 && at.elapsed() < IMAGE_DECODE_TIMEOUT
            }) {
                continue;
            }
            let Some(slot) = PreviewSlot::acquire() else {
                return;
            };
            self.image_prefetching.insert(key.clone());
            let generation = self.image_generation;
            let max_side = self.config.preview.image_max_side.clamp(1, 4096);
            let tx = self.preview_tx.clone();
            let target = cand.clone();
            crate::perf_log::record("preview_spawn", || {
                format!(
                    "\"path\":\"{}\",\"kind\":\"image_prefetch\",\"page\":0,\"generation\":{generation}",
                    target.display()
                )
            });
            std::thread::spawn(move || {
                let _slot = slot;
                let started = std::time::Instant::now();
                crate::image::probe_frame_count(&target);
                let image = crate::image::decode_frame_for_preview(&target, 0, max_side).ok();
                let dur_ms = started.elapsed().as_secs_f64() * 1000.0;
                crate::perf_log::record("preview_done", || {
                    format!(
                        "\"path\":\"{}\",\"kind\":\"image_prefetch\",\"page\":0,\"dur_ms\":{dur_ms:.3},\"generation\":{generation}",
                        target.display()
                    )
                });
                let _ = tx.send(PreviewJobResult {
                    generation,
                    kind: PreviewJobKind::Image { page: 0 },
                    payload: crate::preview::ViewerPayload {
                        path: target,
                        lines: Vec::new(),
                        total: 0,
                        hex: false,
                    },
                    image,
                });
            });
            return;
        }
    }

    /// IMGUX-FIX2：进入/退出网格时重置缩略图加载代次并清空在途标记，
    /// 使旧 worker 结果被丢弃、spinner 状态不残留。
    pub fn reset_thumb_loads(&mut self) {
        self.thumb_generation = self.thumb_generation.wrapping_add(1);
        self.thumb_pending.clear();
    }

    /// IMGUX-FIX2：后台调度当前网格可见行的缩略图解码（渲染线程不同步解码）。
    /// 每轮最多占满 `PreviewSlot` 空闲槽位；缓存命中/已失败（零尺寸占位）跳过。
    pub fn schedule_visible_thumbs(&mut self) {
        let paths = match self.active_tab().thumb_grid.as_ref() {
            Some(grid) if self.active_tab().view_mode => grid.visible_paths(),
            Some(_) => return,
            None => {
                if !self.thumb_pending.is_empty() {
                    self.reset_thumb_loads();
                }
                return;
            }
        };
        if paths.is_empty() {
            return;
        }
        for path in paths {
            if self.thumb_cache.borrow().contains_key(&path) || self.thumb_pending.contains(&path) {
                continue;
            }
            let Some(slot) = PreviewSlot::acquire() else {
                break;
            };
            self.thumb_pending.insert(path.clone());
            let generation = self.thumb_generation;
            let tx = self.preview_tx.clone();
            std::thread::spawn(move || {
                let _slot = slot;
                let image =
                    crate::image::decode_for_preview(&path, crate::thumbs::THUMB_MAX_SIDE).ok();
                let _ = tx.send(PreviewJobResult {
                    generation,
                    kind: PreviewJobKind::Thumb,
                    payload: crate::preview::ViewerPayload {
                        path,
                        lines: Vec::new(),
                        total: 0,
                        hex: false,
                    },
                    image,
                });
            });
        }
    }

    /// M92-2：按可见行补齐 size/mtime/perm（懒加载属性第二阶段）。
    pub fn fill_visible_attrs(&mut self, tab_id: usize, right: bool, start: usize, count: usize) {
        // SCROLL-PERF：可观测性——批量 stat 条数与总耗时（disabled 时零开销）。
        let perf_enabled = crate::perf_log::enabled();
        let perf_start = perf_enabled.then(std::time::Instant::now);
        let mut perf_filled = 0usize;
        let Some(tab) = self.tabs.get_mut(tab_id) else {
            return;
        };
        let base = if right {
            &tab.right.location
        } else {
            &tab.location
        };
        let crate::tab::Location::Physical(dir) = base else {
            return;
        };
        let entries = if right {
            &mut tab.right.entries
        } else {
            &mut tab.entries
        };
        let len = entries.len();
        let begin = start.min(len);
        let end = start.saturating_add(count).min(len);
        // LARGE-DIR-4 / FIX-1221：可见行先 stat 补齐属性（含 is_exec），再按
        // 修正后的 is_exec 解析延后图标——原实现先按 is_exec=false 解析图标
        // 且从不回写 is_exec，导致可执行文件退化为二进制图标 + 无类型色。
        let icon_theme = crate::icons::active_theme();
        for item in entries[begin..end].iter_mut() {
            let path = dir.join(&item.name);
            if (item.mtime == 0 || item.perm.is_empty())
                && let Ok(meta) =
                    std::fs::metadata(&path).or_else(|_| std::fs::symlink_metadata(&path))
            {
                crate::tab::apply_meta_to_item(item, &meta);
                perf_filled += 1;
            }
            // lazy 期无扩展名普通文件（含可执行）的图标被延后；可见后按当前
            // is_exec/文本嗅探解析并缓存。已有扩展名/已知 devicons 图标不动。
            if !item.is_dir && !item.name.contains('.') {
                item.icon = crate::icons::resolve_deferred_icon(&path, item.is_exec, icon_theme);
            }
        }
        if perf_enabled && perf_filled > 0 {
            let elapsed_ms = perf_start.unwrap().elapsed().as_secs_f64() * 1000.0;
            crate::perf_log::record("fill_attrs", || {
                format!("\"filled\":{perf_filled},\"dur_ms\":{elapsed_ms:.3}")
            });
        }
    }

    /// M92-1：投递目录异步加载；UI 线程保留旧列表直到结果到达。
    pub fn request_dir_load(
        &mut self,
        tab_id: usize,
        right: bool,
        dir: &std::path::Path,
        config: Config,
    ) {
        // PERF-FREC-PREVIEW：定位「反复重载」来源——仅在 RVIFM_PERF_LOG 开启时
        // 记录调用栈（rvifm 帧），正常/发布运行零开销。
        crate::perf_log::record("dir_load_request", || {
            let bt = std::backtrace::Backtrace::force_capture().to_string();
            let stack: Vec<&str> = bt
                .lines()
                .filter(|l| l.contains("rvifm::"))
                .take(8)
                .collect();
            format!(
                "\"right\":{right},\"dir\":\"{}\",\"stack\":\"{}\"",
                crate::hooks::json_escape(&dir.display().to_string()),
                crate::hooks::json_escape(&stack.join(" <- "))
            )
        });
        self.dir_generation = self.dir_generation.wrapping_add(1);
        let generation = self.dir_generation;
        self.pane_generations.insert((tab_id, right), generation);
        let tx = self.dir_load_tx.clone();
        let path = dir.to_path_buf();
        #[cfg(test)]
        {
            // 测试保持同步语义，避免异步时序让断言不稳定。
            let entries = crate::tab::Tab::load_for(
                &crate::tab::Location::Physical(path.clone()),
                config.clone(),
            );
            let _ = tx.send(DirLoadResult {
                generation,
                tab_id,
                right,
                path,
                entries,
            });
            self.drain_dir_loads(&config);
        }
        #[cfg(not(test))]
        std::thread::spawn(move || {
            let entries =
                crate::tab::Tab::load_for(&crate::tab::Location::Physical(path.clone()), config);
            let _ = tx.send(DirLoadResult {
                generation,
                tab_id,
                right,
                path,
                entries,
            });
        });
        #[cfg(not(test))]
        let _ = tx;
    }

    /// M92-1：收割目录加载结果；仅当前代次且路径仍匹配才应用。
    pub fn drain_dir_loads(&mut self, config: &Config) {
        // SORT-PREFETCH：首屏落定后触发后台补齐（收集参数，循环外投递，
        // 避免与 tab 借用冲突）。
        let mut prefetch_triggers: Vec<(usize, bool, u64, PathBuf, Vec<String>)> = Vec::new();
        let mut changed = false;
        while let Ok(result) = self.dir_load_rx.try_recv() {
            let current = self
                .pane_generations
                .get(&(result.tab_id, result.right))
                .copied()
                .unwrap_or(0);
            if result.generation != current {
                continue;
            }
            let Some(tab) = self.tabs.get_mut(result.tab_id) else {
                continue;
            };
            // SORT-PREFETCH：换目录后旧挂起排序失效（按 pane 清除）。
            if let Some(p) = tab.pending_sort.as_ref()
                && p.right == result.right
            {
                tab.pending_sort = None;
            }
            let (
                loc,
                entries_ref,
                cursor_ref,
                on_parent_row_ref,
                filter_ref,
                type_filter,
                sort_ref,
                pending_focus,
            ) = if result.right {
                (
                    &tab.right.location,
                    &mut tab.right.entries,
                    &mut tab.right.cursor,
                    &mut tab.right.on_parent_row,
                    &tab.right.filter,
                    tab.right.type_filter,
                    &tab.right.sort,
                    &mut tab.right.pending_focus_name,
                )
            } else {
                (
                    &tab.location,
                    &mut tab.entries,
                    &mut tab.cursor,
                    &mut tab.on_parent_row,
                    &tab.filter,
                    tab.type_filter,
                    &tab.sort,
                    &mut tab.pending_focus_name,
                )
            };
            if loc.base_dir() != result.path.as_path() {
                continue;
            }
            let Ok(mut loaded) = result.entries else {
                continue;
            };
            // FILTER-ZDZF：先类型、后 glob（异步目录加载与同步刷新同源）。
            crate::tab::apply_type_filter_to(&mut loaded, type_filter);
            if let Some(pat) = filter_ref {
                loaded.retain(|item| crate::tab::filter_matches(pat, &item.name));
            }
            if let Some(specs) = sort_ref {
                // FIX-SNAPSHOT-1：lazy 异步加载的条目 size/mtime 全为 0，直接排序
                // 会平局退化为名称序（排序状态正确、渲染顺序错误）；先在 UI 线程
                // 补齐再排序，左右 pane 同源。
                if crate::tab::sort_needs_attr_fill(specs, config.ui.lazy_attrs) {
                    crate::tab::fill_attrs_from_root(result.path.as_path(), &mut loaded);
                }
                crate::tab::sort_entries_specs(&mut loaded, specs, config);
            }
            // SORT-PREFETCH：物理目录 + lazy_attrs + 非空 → 后台补齐全量
            // 元数据（:sort size/mtime 到达时数据已就绪，无同步 stat 阻塞）。
            let slot_loc = if result.right {
                &tab.right.location
            } else {
                &tab.location
            };
            let names = (config.ui.lazy_attrs
                && matches!(slot_loc, crate::tab::Location::Physical(_))
                && !loaded.is_empty())
            .then(|| loaded.iter().map(|i| i.name.clone()).collect::<Vec<_>>());
            let old_cursor_name = entries_ref.get(*cursor_ref).map(|i| i.name.clone());
            *entries_ref = loaded;
            changed = true;
            if let Some(name) = pending_focus.as_ref() {
                let found = crate::tab::post_paste_cursor(
                    std::slice::from_ref(name),
                    entries_ref.iter().map(|e| e.name.as_str()),
                )
                .or_else(|| entries_ref.iter().position(|i| i.name == name.as_str()));
                if let Some(idx) = found {
                    *cursor_ref = idx;
                    *on_parent_row_ref = false; // LIST-CURSOR-4：entries 内定位后清 on_parent_row
                    pending_focus.take();
                } else {
                    *cursor_ref = (*cursor_ref).min(entries_ref.len().saturating_sub(1));
                }
            } else if let Some(name) = old_cursor_name
                && let Some(idx) = entries_ref.iter().position(|i| i.name == name)
            {
                *cursor_ref = idx;
            } else {
                *cursor_ref = (*cursor_ref).min(entries_ref.len().saturating_sub(1));
            }
            if let Some(names) = names {
                prefetch_triggers.push((
                    result.tab_id,
                    result.right,
                    result.generation,
                    result.path.clone(),
                    names,
                ));
            }
        }
        if changed {
            self.list_dirty = true;
        }
        for (tab_id, right, generation, root, names) in prefetch_triggers {
            self.request_attrs_prefetch(tab_id, right, generation, root, names);
        }
    }

    /// SORT-PREFETCH：投递后台元数据补齐（同 pane 在飞时跳过，防重复 worker）。
    /// generation 取投递时该 pane 的目录代次——期间换目录即作废。
    pub fn request_attrs_prefetch(
        &mut self,
        tab_id: usize,
        right: bool,
        generation: u64,
        root: std::path::PathBuf,
        names: Vec<String>,
    ) {
        if !self.attrs_inflight.insert((tab_id, right)) {
            return;
        }
        let tx = self.attrs_tx.clone();
        spawn_attrs_worker(tx, generation, tab_id, right, root, names);
    }

    /// SORT-PREFETCH：收割补齐分块（代次校验，过期丢弃）；完成时应用挂起
    /// 排序。仅存在挂起排序时返回进度提示（FIX-ATTRS-PROGRESS-1）。
    pub fn drain_attrs_prefetch(&mut self, config: &Config) -> Option<String> {
        let mut progress: Option<String> = None;
        let mut changed = false;
        let mut completed_sort = false;
        while let Ok(chunk) = self.attrs_rx.try_recv() {
            let key = (chunk.tab_id, chunk.right);
            let current = self.pane_generations.get(&key).copied().unwrap_or(0);
            if chunk.generation != current {
                // 期间换过目录：作废（在飞标记一并清除）。
                self.attrs_inflight.remove(&key);
                continue;
            }
            let Some(tab) = self.tabs.get_mut(chunk.tab_id) else {
                continue;
            };
            let entries = if chunk.right {
                &mut tab.right.entries
            } else {
                &mut tab.entries
            };
            let n = chunk
                .items
                .len()
                .min(entries.len().saturating_sub(chunk.start));
            for (i, new) in chunk.items.iter().take(n).enumerate() {
                if let Some(item) = new {
                    entries[chunk.start + i] = item.clone();
                    changed = true;
                }
            }
            if chunk.done {
                self.attrs_inflight.remove(&key);
                if let Some(pending) = tab.pending_sort.take() {
                    let cfg = config.clone();
                    if pending.right {
                        tab.apply_sort_multi_focused(pending.specs, cfg);
                    } else {
                        tab.apply_sort_multi(pending.specs, cfg);
                    }
                    changed = true;
                    progress = Some("元数据补齐完成，已自动排序".to_owned());
                    completed_sort = true;
                } else if !completed_sort {
                    // FIX-ATTRS-PROGRESS-1：无挂起排序的常规预取全程静默，
                    // 完成时清除末块可能残留的「补齐元数据 k/n」。
                    progress = None;
                }
            } else if tab.pending_sort.is_some() {
                // 仅用户请求了 size/mtime 排序才展示后台补齐进度。
                progress = Some(format!("补齐元数据 {}/{}", chunk.start + n, chunk.total));
            }
        }
        if changed {
            self.list_dirty = true;
        }
        progress
    }

    /// M86-8 / PASTE-RENAME-1：粘贴冲突选项——同路径（原地粘贴）给
    /// rename（手动命名）/ numbered rename（自动数字序号）/ skip / skip all；
    /// 跨路径追加 append the tail / overwrite / overwrite all。
    pub fn paste_conflict_options(&self) -> Vec<&'static str> {
        if self.pending_paste_same_dir {
            vec!["rename", "numbered rename", "skip", "skip all"]
        } else {
            vec![
                "rename",
                "numbered rename",
                "skip",
                "skip all",
                "append the tail",
                "overwrite",
                "overwrite all",
            ]
        }
    }

    /// M85：收割当前图片 / PDF 视觉页的 resize+encode 结果；失败时清空协议并节流重试。
    /// 返回是否有协议状态更新（run loop 据此置 dirty，避免 idle skip 吞掉结果帧）。
    pub fn drain_image_resizes(&self) -> bool {
        fn drain_slot(slot: &std::cell::RefCell<Option<ThreadPreview>>) -> bool {
            let Ok(mut guard) = slot.try_borrow_mut() else {
                return false;
            };
            let Some(preview_state) = guard.as_mut() else {
                return false;
            };
            let mut changed = false;
            loop {
                match preview_state.rx.try_recv() {
                    Ok(Ok(response)) => {
                        let accepted = preview_state.proto.update_resized_protocol(response);
                        if accepted {
                            preview_state.retry_after = None;
                            // IMGUX-FIX3：Sixel 载荷超限先自动缩小 cell 矩形并重建
                            // 重编码（保留 Sixel 画质）；次数/最小比例耗尽才回退
                            // halfblocks。仅当前图片/PDF 协议槽受影响。
                            let payload_len = preview_state
                                .proto
                                .protocol_type()
                                .and_then(crate::image::stateful_protocol_sixel_payload_len);
                            let oversized = preview_state
                                .proto
                                .protocol_type()
                                .is_some_and(crate::image::stateful_protocol_sixel_oversized);
                            if oversized {
                                let next_scale = if preview_state.fallback_halfblocks
                                    || preview_state.sixel_shrink_attempts
                                        >= crate::image::SIXEL_SHRINK_MAX_ATTEMPTS
                                {
                                    None
                                } else {
                                    crate::image::next_sixel_shrink_scale(
                                        preview_state.scale,
                                        payload_len.unwrap_or(0),
                                    )
                                };
                                if let Some(next) = next_scale {
                                    preview_state.scale = next;
                                    preview_state.sixel_shrink_attempts =
                                        preview_state.sixel_shrink_attempts.saturating_add(1);
                                } else {
                                    preview_state.fallback_halfblocks = true;
                                    preview_state.scale = 1.0;
                                }
                                preview_state.pending_scale_rebuild = true;
                                preview_state.proto.empty_protocol();
                                preview_state.pending = false;
                            } else {
                                preview_state.pending =
                                    preview_state.proto.protocol_type().is_none();
                            }
                        } else {
                            if preview_state.proto.protocol_type().is_none() {
                                // 旧 id 响应被拒且当前无可用协议：保留 pending 进入
                                // 节流重试，避免 idle skip 让重试永不执行。
                                preview_state.retry_after = Some(
                                    std::time::Instant::now()
                                        + std::time::Duration::from_millis(1000),
                                );
                            }
                            preview_state.pending = preview_state.proto.protocol_type().is_none();
                        }
                        changed = true;
                    }
                    Ok(Err(())) => {
                        preview_state.proto.empty_protocol();
                        preview_state.retry_after = Some(
                            std::time::Instant::now() + std::time::Duration::from_millis(1000),
                        );
                        preview_state.pending = true;
                        changed = true;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        preview_state.pending = false;
                        break;
                    }
                }
            }
            changed
        }
        let image = drain_slot(&self.thread_preview);
        let pdf = drain_slot(&self.pdf_thread_preview);
        image || pdf
    }

    /// FIX-21：终端 cell 像素尺度变化后失效图片/PDF 线程化协议缓存；
    /// 下次渲染按新 Picker 字体重建协议并重新编码。返回是否有缓存被清除。
    pub fn invalidate_image_protocol_caches(&mut self) -> bool {
        let image = self.thread_preview.borrow_mut().take().is_some();
        let pdf = self.pdf_thread_preview.borrow_mut().take().is_some();
        image || pdf
    }

    /// M60-4：Office/归档/PDF 文本预览行后台计算（缓存未命中时）。
    pub fn ensure_special_preview(&mut self, path: &std::path::Path, external_enabled: bool) {
        self.ensure_special_preview_at_width(path, external_enabled, 100);
    }

    pub fn ensure_special_preview_at_width(
        &mut self,
        path: &std::path::Path,
        external_enabled: bool,
        markdown_width: u16,
    ) {
        let is_md = path.extension().is_some_and(|e| {
            matches!(
                e.to_string_lossy().to_ascii_lowercase().as_str(),
                "md" | "markdown"
            )
        });
        if is_md {
            if self
                .md_preview
                .peek(&path.to_path_buf())
                .is_some_and(|(_, width, _)| *width == markdown_width)
            {
                return;
            }
        } else if self.special_preview.peek(&path.to_path_buf()).is_some() {
            return;
        }
        if is_md && self.md_preview_pending.as_ref() == Some(&(path.to_path_buf(), markdown_width))
        {
            return;
        }
        if !is_md && self.special_pending.as_deref() == Some(path) {
            return;
        }
        // PERF-PREVIEW：流式压缩归档无索引 → 仅元数据，不派发 worker、不解码。
        // 渲染路径用同一判定直接显示元数据；两种路径共享 is_streaming_archive。
        let lower_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if !is_md
            && crate::preview::is_streaming_archive(&lower_name)
            && !crate::archive::index_ready(path)
        {
            if self.special_pending.as_deref() == Some(path) {
                self.special_pending = None;
            }
            return;
        }
        // PERF-FIX P2：并发满则跳过本次 spawn（不设 pending，下一帧再试）。
        let Some(slot) = PreviewSlot::acquire() else {
            return;
        };
        self.special_pending = Some(path.to_path_buf());
        let target = path.to_path_buf();
        // SCROLL-PERF：递增前若已有在途 viewer worker，视为被取消。
        if self.active_tab().viewer_pending.is_some() {
            crate::perf_log::inc_preview_cancelled();
        }
        self.preview_generation = self.preview_generation.wrapping_add(1);
        let generation = self.preview_generation;
        let cancel = crate::preview::PreviewCancel::capture(&self.preview_cancel);
        // SCROLL-PERF：记录 special worker spawn（disabled 时闭包不执行）。
        crate::perf_log::record("preview_spawn", || {
            format!(
                "\"path\":\"{}\",\"kind\":\"{}\",\"generation\":{generation}",
                target.display(),
                crate::perf_log::preview_kind(&target)
            )
        });
        if is_md {
            self.md_preview_pending = Some((target.clone(), markdown_width));
            let md_tx = self.md_tx.clone();
            std::thread::spawn(move || {
                let _slot = slot;
                if cancel.stale() {
                    crate::preview::record_cancel_done(&target, "markdown", generation);
                    return;
                }
                let started = std::time::Instant::now();
                let lines = std::fs::read_to_string(&target)
                    .ok()
                    .and_then(|text| {
                        let text = normalize_markdown_table_task_markers(&text);
                        pulldown_cmark_mdcat::ratatui::text_from_str(&text, markdown_width).ok()
                    })
                    .map(|text| strip_mdcat_reference_block(text.lines))
                    .unwrap_or_default();
                if cancel.stale() {
                    crate::preview::record_cancel_done(&target, "markdown", generation);
                    return;
                }
                // SCROLL-PERF：记录 worker 完成耗时。
                let dur_ms = started.elapsed().as_secs_f64() * 1000.0;
                crate::perf_log::record("preview_done", || {
                    format!(
                        "\"path\":\"{}\",\"kind\":\"markdown\",\"dur_ms\":{dur_ms:.3},\"generation\":{generation}",
                        target.display()
                    )
                });
                let _ = md_tx.send((generation, target, markdown_width, lines));
            });
            return;
        }
        let tx = self.preview_tx.clone();
        let providers = self.config.preview.providers.clone();
        std::thread::spawn(move || {
            let _slot = slot;
            if cancel.stale() {
                crate::preview::record_cancel_done(
                    &target,
                    crate::perf_log::preview_kind(&target),
                    generation,
                );
                return;
            }
            let started = std::time::Instant::now();
            let lines = crate::preview::load_special_preview_lines_with_cancel(
                &target,
                external_enabled,
                &providers,
                Some(&cancel),
            );
            if cancel.stale() {
                crate::preview::record_cancel_done(
                    &target,
                    crate::perf_log::preview_kind(&target),
                    generation,
                );
                return;
            }
            // SCROLL-PERF：记录 worker 完成耗时。
            let dur_ms = started.elapsed().as_secs_f64() * 1000.0;
            crate::perf_log::record("preview_done", || {
                format!(
                    "\"path\":\"{}\",\"kind\":\"{}\",\"dur_ms\":{dur_ms:.3},\"generation\":{generation}",
                    target.display(),
                    crate::perf_log::preview_kind(&target)
                )
            });
            let _ = tx.send(PreviewJobResult {
                generation,
                kind: PreviewJobKind::Special,
                payload: crate::preview::ViewerPayload {
                    path: target,
                    lines,
                    total: 0,
                    hex: false,
                },
                image: None,
            });
        });
    }

    /// M60-1/3/4/M85：收割后台结果。图片用独立代次（`image_generation`），
    /// viewer/特殊预览仍用 `preview_generation`；过期图片结果也会清 pending，
    /// 避免「图片解码中…」永久卡住。返回是否收割到结果（run loop 据此置 dirty
    /// 或强制绘制，保证后台结果到达后下一帧反映新内容，不被 idle skip 吞掉）。
    /// DOCKER-UI-9：收割后台远端预览结果。仅当请求 tab 仍处于预览态且当前
    /// 焦点条目的逻辑 key 与结果一致时应用；过期结果丢弃（文件临时副本立即
    /// 删除）；成功应用的文件临时副本登记 `temp_opens` 待退出清理。
    pub fn drain_remote_preview_results(&mut self) -> (bool, Option<String>) {
        let mut changed = false;
        let mut msg = None;
        let mut temp_to_register: Vec<PathBuf> = Vec::new();
        while let Ok(result) = self.remote_preview_rx.try_recv() {
            let RemotePreviewResult {
                tab_idx,
                remote,
                key,
                kind,
                result,
                reconnected,
            } = result;
            if let Some(nb) = reconnected
                && self.remote_sessions.contains_key(&remote)
            {
                self.remote_sessions.insert(remote.clone(), nb);
            }
            let Some(tab) = self.tabs.get_mut(tab_idx) else {
                if let Ok(RemotePreviewPayload::File(path)) = result {
                    let _ = std::fs::remove_file(path);
                }
                continue;
            };
            if tab.archive_preview_inflight.as_deref() == Some(key.as_str()) {
                tab.archive_preview_inflight = None;
            }
            let matches_current =
                tab.view_mode && tab.current_preview_key().as_deref() == Some(key.as_str());
            if !matches_current {
                if let Ok(RemotePreviewPayload::File(path)) = result {
                    let _ = std::fs::remove_file(path);
                }
                continue;
            }
            let out_msg = match (kind, result) {
                (
                    RemotePreviewKind::Directory,
                    Ok(RemotePreviewPayload::Directory { entries, truncated }),
                ) => tab.record_remote_dir_preview_result(key, Ok((entries, truncated))),
                (RemotePreviewKind::Directory, Ok(RemotePreviewPayload::File(path))) => {
                    let _ = std::fs::remove_file(path);
                    tab.record_remote_dir_preview_result(
                        key,
                        Err("远端预览结果类型不匹配".to_owned()),
                    )
                }
                (RemotePreviewKind::File, Ok(RemotePreviewPayload::File(path))) => {
                    temp_to_register.push(path.clone());
                    tab.record_preview_copy_result(key, Ok(path))
                }
                (RemotePreviewKind::File, Ok(RemotePreviewPayload::Directory { .. })) => {
                    tab.record_preview_copy_result(key, Err("远端预览结果类型不匹配".to_owned()))
                }
                (RemotePreviewKind::Directory, Err(e)) => {
                    tab.record_remote_dir_preview_result(key, Err(e))
                }
                (RemotePreviewKind::File, Err(e)) => tab.record_preview_copy_result(key, Err(e)),
            };
            if let Some(m) = out_msg {
                msg = Some(m);
            }
            changed = true;
        }
        if !temp_to_register.is_empty() {
            self.temp_opens.extend(temp_to_register);
        }
        (changed, msg)
    }

    pub fn drain_preview_results(&mut self) -> bool {
        let mut changed = false;
        while let Ok(result) = self.preview_rx.try_recv() {
            match result.kind {
                PreviewJobKind::PdfPage { page } => {
                    changed = true;
                    // PP-8-S2 / PREVIEW-FIX：PNG 已由 worker 写入 PAGE_CACHE 且在
                    // 后台完成解码；pending 仅按 (path,page) 匹配清理，旧页结果不
                    // 误清新页；解码图/失败标记供渲染线程只读使用。
                    let key = (result.payload.path.clone(), page);
                    if self.pdf_page_pending.as_ref() == Some(&key) {
                        self.pdf_page_pending = None;
                        match result.image {
                            Some(img) => {
                                self.pdf_preview_failed = None;
                                self.pdf_preview = Some((key.0, page, img));
                            }
                            None => {
                                self.pdf_preview_failed = Some(key.clone());
                                if self
                                    .pdf_preview
                                    .as_ref()
                                    .is_some_and(|(p, pg, _)| p == &key.0 && *pg == page)
                                {
                                    self.pdf_preview = None;
                                }
                            }
                        }
                    }
                }
                PreviewJobKind::Image { page } => {
                    let key = (result.payload.path.clone(), page);
                    let was_pending = self.image_pending.as_ref() == Some(&key);
                    let was_prefetch = self.image_prefetching.remove(&key);
                    // IMGUX-FIX：先校验代次再清 pending——旧代次结果不得清除
                    // 同 key 新主任务的 pending。
                    if result.generation != self.image_generation {
                        // SCROLL-PERF：已完成但被丢弃的图片结果计数。
                        crate::perf_log::inc_preview_dropped();
                        continue;
                    }
                    if was_pending {
                        self.image_pending = None;
                        self.image_pending_since = None;
                        changed = true;
                    }
                    match result.image {
                        Some(img) => {
                            if was_pending {
                                self.image_failed = None;
                            }
                            self.image_cache.insert(key, img);
                            // 主任务结果必重绘（即使 pending 已被异常覆盖）；
                            // 纯相邻预取结果不强制重绘。
                            if !was_prefetch || was_pending {
                                changed = true;
                            }
                        }
                        // M117：解码失败不再静默丢弃——主目标记录后显示失败提示，
                        // 冷却期结束再重试；预取失败同样进入冷却避免重试风暴。
                        None => {
                            if was_pending || was_prefetch {
                                self.image_failed =
                                    Some((result.payload.path, page, std::time::Instant::now()));
                            }
                            if !was_prefetch || was_pending {
                                changed = true;
                            }
                        }
                    }
                }
                PreviewJobKind::Thumb => {
                    let path = result.payload.path.clone();
                    if result.generation != self.thumb_generation {
                        crate::perf_log::inc_preview_dropped();
                        continue;
                    }
                    self.thumb_pending.remove(&path);
                    let img = result
                        .image
                        .unwrap_or_else(|| image::DynamicImage::new_rgba8(0, 0));
                    let mut borrow = self.thumb_cache.borrow_mut();
                    if borrow.len() >= crate::thumbs::THUMB_CACHE_CAP {
                        borrow.clear();
                    }
                    borrow.insert(path, img);
                    changed = true;
                }
                PreviewJobKind::Special => {
                    changed = true;
                    // FIX-PDF-STABLE-1：先按 path 清 pending，再判 generation——
                    // 视觉页 worker 等推进代次后结果被丢弃时不得让 special_pending 卡死。
                    if self.special_pending.as_deref() == Some(result.payload.path.as_path()) {
                        self.special_pending = None;
                    }
                    if result.generation != self.preview_generation {
                        // SCROLL-PERF：已完成但被丢弃的 special 结果计数。
                        crate::perf_log::inc_preview_dropped();
                        continue;
                    }
                    let lines_len = result.payload.lines.len();
                    let path = result.payload.path.clone();
                    self.special_preview
                        .insert(path.clone(), (result.payload.path, result.payload.lines));
                    // FIX-15：Office/归档结果到达后同步查看器目标（此前只入
                    // 缓存，viewer.path 冻结——回访已预览的归档成员也闪加载）。
                    if let Some(tab) = self.tabs.get_mut(self.active) {
                        tab.commit_viewer_target(path, lines_len, lines_len);
                    }
                }
                PreviewJobKind::Viewer => {
                    changed = true;
                    if result.generation != self.preview_generation {
                        // SCROLL-PERF：已完成但被丢弃的 viewer 结果计数。
                        crate::perf_log::inc_preview_dropped();
                        continue;
                    }
                    let Some(tab) = self.tabs.get_mut(self.active) else {
                        return changed;
                    };
                    if !tab.view_mode || tab.preview_focus {
                        continue;
                    }
                    tab.viewer = Some(crate::tab::ViewerState {
                        scroll: 0,
                        line_count: result.payload.lines.len(),
                        total_lines: result.payload.total,
                        query: None,
                        match_line: 0,
                        hex: result.payload.hex,
                        page: 0,
                        path: Some(result.payload.path),

                        g_pending: None,
                        z_pending: false,
                        zoom: false,
                        visual: None,
                        y_pending: false,
                    });
                }
            }
        }
        changed
    }

    /// 以一个初始标签启动（默认允许图片协议查询）。
    pub fn new(initial: Tab) -> Self {
        Self::new_with_image_query(initial, true)
    }

    /// M85：允许调用方在构造前按配置关闭图片协议查询（免去 2s 等待）。
    pub fn new_with_image_query(initial: Tab, allow_image_query: bool) -> Self {
        let t0 = std::time::Instant::now();
        let image_engine = crate::image::ImageEngine::detect_with(allow_image_query);
        if std::env::var_os("RVIFM_STARTUP_TRACE").is_some() {
            eprintln!("appstate image_engine: {:?}", t0.elapsed());
        }
        let tutor_progress = crate::tutor::load_progress();
        if std::env::var_os("RVIFM_STARTUP_TRACE").is_some() {
            eprintln!("appstate tutor_progress: {:?}", t0.elapsed());
        }
        let preview_channel = std::sync::mpsc::channel();
        let remote_preview_channel = std::sync::mpsc::channel();
        let transfer_channel = std::sync::mpsc::channel::<TransferDone>();
        let (dir_tx, dir_rx) = std::sync::mpsc::channel();
        let (attrs_tx, attrs_rx) = std::sync::mpsc::channel();
        let (du_tx, du_rx) = std::sync::mpsc::channel();
        let (md_tx, md_rx) = std::sync::mpsc::channel();
        let (statusline_tx, statusline_rx) = std::sync::mpsc::channel();
        Self {
            tabs: vec![initial],
            active: 0,
            undo_stack: UndoStack::default(),
            config: Config::default(),
            image_engine,
            jobs: Vec::new(),
            // FIX-A4-4：frecency 面板 Visual `t` 提交的标记集合（按可见结果下标）。
            // FrecencyPane 无 tags 字段，标记状态挂 AppState，避免改动 30+ 构造点。
            frecency_tags: std::collections::BTreeSet::new(),
            yank: None,
            remote_yank: None,
            remote_temp_entries: Vec::new(),
            remote_connecting: None,
            pending_archive: None,
            pending_paste_conflicts: Vec::new(),
            pending_paste_move: false,
            pending_permanent_delete: false,
            pending_paste_same_dir: false,
            last_removed_external: None,
            mouse_drag: None,
            text_selection: None,
            screen_buf: None,
            pending_keys: None,
            remote_sessions: std::collections::BTreeMap::new(),
            transfer_queue: Vec::new(),
            history_commands: Vec::new(),
            cmd_scores_cache: None,
            filter_snapshot: None,
            frecency_db_override: None,
            viewer_goto_line: None,
            live_find: None,
            live_find_stashes: std::collections::HashMap::new(),
            pending_paste_rename: None,
            live_find_focus_viewer: false,
            tab_close_gen: 0,
            replace: None,
            preview_tx: preview_channel.0,
            preview_rx: preview_channel.1,
            preview_generation: 0,
            remote_preview_tx: remote_preview_channel.0,
            remote_preview_rx: remote_preview_channel.1,
            dir_load_tx: dir_tx,
            dir_load_rx: dir_rx,
            dir_generation: 0,
            pane_generations: std::collections::HashMap::new(),
            list_dirty: false,
            in_right_projection: false,
            pending_right_projection_refresh: false,
            attrs_tx,
            attrs_rx,
            attrs_inflight: std::collections::HashSet::new(),
            transfer_tx: transfer_channel.0,
            transfer_rx: transfer_channel.1,
            du_tx,
            du_rx,
            du_result: None,
            docker_load_rx: None,
            docker_detail_rx: None,
            docker_detail_gen: 0,
            dup_result: None,
            viewport_text: None,
            directory_preview_cache: std::cell::RefCell::new(std::collections::HashMap::new()),
            highlighter_cache: std::cell::RefCell::new(None),
            image_cache: PreviewCache::new(4),
            image_pending: None,
            image_pending_since: None,
            image_failed: None,
            image_prefetching: std::collections::HashSet::new(),
            image_generation: 0,
            thread_preview: std::cell::RefCell::new(None),
            pdf_preview: None,
            pdf_preview_failed: None,
            pdf_thread_preview: std::cell::RefCell::new(None),
            thumb_cache: std::cell::RefCell::new(std::collections::HashMap::new()),
            thumb_pending: std::collections::HashSet::new(),
            thumb_generation: 0,
            special_preview: PreviewCache::new(8),
            messages: crate::app::message_log::MessageLog::new(
                crate::app::message_log::DEFAULT_MESSAGES_LIMIT,
            ),
            statusline_text: None,
            statusline_tx,
            statusline_rx,
            md_preview: PreviewCache::new(8),
            md_tx,
            md_rx,
            md_preview_pending: None,
            special_pending: None,
            pdf_page_pending: None,
            pdf_visual_seen: None,
            pdf_visual_nav_since: None,
            preview_cancel: crate::preview::new_preview_cancel_token(),
            text_preview_cache: std::cell::RefCell::new(PreviewCache::new(16)),
            preview_wrap: std::cell::RefCell::new(None),
            watcher: None,
            watch_rx: None,
            live_recorded: std::collections::HashMap::new(),
            temp_opens: Vec::new(),
            upload_tx: None,
            cmd_history: Vec::new(),
            git_cache: std::collections::HashMap::new(),
            git_cache_at: std::collections::HashMap::new(),
            git_pending: std::collections::HashSet::new(),
            git_tx: None,
            pending_external: None,
            named_searches: std::collections::HashMap::new(),
            tutor: None,
            // M45-8d：导师进度缓存（启动时读一次；作答后即时刷新）——列表
            // 左侧进度展示不必每帧读盘。
            tutor_progress,
            archive_preview_cache: std::cell::RefCell::new(std::collections::HashMap::new()),
        }
    }

    /// FIX-FISH-HISTORY-LIVE-1：进入命令模式时刷新 shell 历史候选（不写 redb）。
    pub fn refresh_history_commands(&mut self) {
        if self.config.command.scan_shell_history {
            self.history_commands = crate::shell_history::read_all_commands();
        }
    }

    /// FIX-CMD-SCORES-CACHE-1：刷新只读 cmd 分数快照（不得写 redb）。
    pub fn refresh_cmd_scores(&mut self) {
        self.cmd_scores_cache = Some(crate::frecency::cmd_scores());
    }

    /// FIX-CMD-SCORES-CACHE-1：命中缓存时返回内存快照，未初始化才只读重放。
    pub fn cmd_scores_snapshot(&self) -> std::collections::HashMap<String, f64> {
        self.cmd_scores_cache
            .clone()
            .unwrap_or_else(crate::frecency::cmd_scores)
    }

    /// M24-6：记录成功执行的命令行（去首尾空白；空命令不记；超上限淘汰最旧）。
    pub fn record_cmd_history(&mut self, line: &str) {
        let line = line.trim();
        if line.is_empty() {
            return;
        }
        if self.cmd_history.len() >= CMD_HISTORY_MAX {
            self.cmd_history.remove(0);
        }
        self.cmd_history.push(line.to_owned());
    }

    /// 登记新后台作业并返回其 id（M13-8）。
    pub fn add_job(&mut self, kind: &str, src_count: usize, src: &str, target: &str) -> usize {
        let id = self.jobs.len() + 1;
        self.jobs.push(Job {
            id,
            kind: kind.to_owned(),
            src_count,
            src: src.to_owned(),
            target: target.to_owned(),
            status: JobStatus::Running,
            cancel_requested: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            pause: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            progress: std::sync::Arc::new(JobProgress::default()),
            started: std::time::Instant::now(),
        });
        id
    }

    /// M28-3：暂停/恢复运行中作业（协作式——后台线程在文件边界等待）。
    /// 返回是否生效（越界 / 非 Running / 已请求取消 → false）。
    pub fn pause_job(&mut self, index: usize, pause: bool) -> bool {
        let Some(job) = self.jobs.get(index) else {
            return false;
        };
        if job.status != JobStatus::Running
            || job
                .cancel_requested
                .load(std::sync::atomic::Ordering::Relaxed)
        {
            return false;
        }
        job.pause.store(pause, std::sync::atomic::Ordering::Relaxed);
        true
    }

    /// M28-3：作业是否处于暂停态（Running 且标志置位）。
    pub fn job_paused(&self, index: usize) -> bool {
        self.jobs.get(index).is_some_and(|j| {
            j.status == JobStatus::Running && j.pause.load(std::sync::atomic::Ordering::Relaxed)
        })
    }

    /// M24-9：请求取消运行中作业（协作式——后台线程在文件边界检查标志）。
    /// 返回是否发出请求（索引越界 / 非 Running / 已请求过 → false）。
    pub fn cancel_job(&mut self, index: usize) -> bool {
        let Some(job) = self.jobs.get(index) else {
            return false;
        };
        if job.status != JobStatus::Running
            || job
                .cancel_requested
                .load(std::sync::atomic::Ordering::Relaxed)
        {
            return false;
        }
        job.cancel_requested
            .store(true, std::sync::atomic::Ordering::Relaxed);
        true
    }

    /// 应用后台作业更新包：收撤销栈 + 更新作业状态 + 刷新所在 tab。
    /// 返回是否产生了可撤销变更（供状态栏提示）。
    pub fn apply_job_update(&mut self, update: JobUpdate) -> bool {
        let changed = !update.ops.is_empty();
        for op in update.ops {
            self.undo_stack.push(op);
        }
        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == update.job_id) {
            job.status = update.status;
        }
        let cfg = self.config.clone();
        if let Some(tab) = self.tabs.get_mut(update.tab_id) {
            // FIX-BMARK-TAG-2：`:tag copy/move` 后台作业完成时清空来源 pane
            // 的标记（SPEC M3「批量操作后标记状态清空」）；另一 pane 保留。
            if let Some(pane) = update.clear_tags_pane {
                match pane {
                    crate::tab::Focus::Left => tab.tags.clear(),
                    crate::tab::Focus::Right => tab.right.tags.clear(),
                }
            }
            // M46-5：作业写入可能落在对侧 pane（如 :extract 到对侧），
            // 必须双侧刷新——旧实现只刷左 pane，对侧列表长期陈旧。
            let _ = tab.refresh(cfg.clone());
            let _ = tab.right.refresh(cfg);
        }
        changed
    }

    pub fn active_tab(&self) -> &Tab {
        &self.tabs[self.active]
    }

    /// 当前 tab 的可变访问（j/k、目录切换等动作使用）。
    pub fn active_tab_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }

    /// 新建标签并切换为 active（M1-5 `:tabnew`）。
    pub fn push_tab(&mut self, tab: Tab) {
        self.tabs.push(tab);
        self.active = self.tabs.len() - 1;
    }

    /// 切换到下一个 tab（循环；M1-5 `gt`）。
    pub fn next_tab(&mut self) {
        self.active = (self.active + 1) % self.tabs.len();
    }

    /// 切换到上一个 tab（循环；M1-5 `gT`）。
    pub fn prev_tab(&mut self) {
        self.active = (self.active + self.tabs.len() - 1) % self.tabs.len();
    }

    /// 跳到第 n 个 tab（1 起始，越界钳制；M1-5 `N gt`）。
    pub fn goto_tab(&mut self, n: usize) {
        if self.tabs.is_empty() {
            return;
        }
        self.active = n.saturating_sub(1).min(self.tabs.len() - 1);
    }

    /// 关闭当前 tab；若关闭的是最后一个 tab 返回 `true`（调用方退出应用）。
    pub fn close_tab(&mut self) -> bool {
        self.tab_close_gen = self.tab_close_gen.wrapping_add(1);
        // FIX-GREP-PERF-2：停止并移除被关闭标签的活动/暂存搜索会话，重映射后续下标。
        if let Some(lf) = self.live_find.take() {
            lf.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        if let Some((lf, _)) = self.live_find_stashes.remove(&self.active) {
            lf.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        let mut remapped = std::collections::HashMap::new();
        for (idx, stash) in self.live_find_stashes.drain() {
            remapped.insert(if idx > self.active { idx - 1 } else { idx }, stash);
        }
        self.live_find_stashes = remapped;
        self.tabs.remove(self.active);
        if self.tabs.is_empty() {
            return true;
        }
        if self.active >= self.tabs.len() {
            self.active = self.tabs.len() - 1;
        }
        false
    }

    /// 移动当前 tab 到 1 起始位置 `n`；`None` 表示移到末尾（M1-5 `:tabmove`）。
    pub fn move_tab(&mut self, n: Option<usize>) {
        let tab = self.tabs.remove(self.active);
        let idx = n
            .map(|n| n.saturating_sub(1).min(self.tabs.len()))
            .unwrap_or(self.tabs.len());
        self.tabs.insert(idx, tab);
        self.active = idx;
    }

    /// M1-5 `:tabnew` / M118-2：克隆当前标签——双栏路径、光标与滚动位置
    /// 原样继承；tag/搜索/过滤等瞬态不复制。
    pub fn new_tab_here(&mut self) -> bool {
        let tab = self.active_tab().cloned_view();
        self.push_tab(tab);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tab::{Location, SearchState, Tab};
    use std::collections::HashSet;
    use std::path::PathBuf;

    #[test]
    fn preview_slot_limits_concurrency() {
        use std::sync::atomic::Ordering::SeqCst;
        let s1 = PreviewSlot::acquire().expect("slot 1");
        let s2 = PreviewSlot::acquire().expect("slot 2");
        assert!(PreviewSlot::acquire().is_none(), "第 3 个应超限");
        drop(s1);
        let s3 = PreviewSlot::acquire().expect("释放后应可再占");
        drop(s2);
        drop(s3);
        assert_eq!(PREVIEW_ACTIVE.load(SeqCst), 0, "全部释放后应归零");
    }

    fn tab_at(path: &str) -> Tab {
        Tab {
            location: Location::Physical(PathBuf::from(path)),
            entries: Vec::new(),
            cursor: 0,
            scroll: 0,
            search: None,
            history: Vec::new(),
            hist_pos: 0,
            results: None,
            pending_rename: None,
            pending_focus_name: None,
            viewer: None,
            thumb_grid: None,
            pane_frecency: None,
            sort: None,
            pending_sort: None,
            pre_remote: None,
            visual: None,
            filter: None,
            type_filter: crate::tab::TypeFilter::All,
            tags: HashSet::new(),
            char_search: None,
            view_mode: false,
            preview_focus: false,
            archive_preview_key: None,
            docker_return: None,
            docker_dormant: None,
            archive_preview_tmp: None,
            viewer_pending: None,
            archive_preview_pending: None,
            archive_preview_inflight: None,
            archive_preview_failed: None,
            remote_dir_preview: None,
            tree: None,
            right: crate::tab::Pane::from_physical(std::path::Path::new("."), Config::default())
                .unwrap(),
            focus: crate::tab::Focus::Left,
            on_parent_row: false,
            name: None,
            cursor_memory: std::collections::HashMap::new(),
            scroll_memory: std::collections::HashMap::new(),
        }
    }

    fn tab(path: &str) -> Tab {
        Tab {
            location: Location::Physical(PathBuf::from(path)),
            entries: Vec::new(),
            cursor: 0,
            scroll: 0,
            search: None,
            history: Vec::new(),
            hist_pos: 0,
            results: None,
            pending_rename: None,
            pending_focus_name: None,
            viewer: None,
            thumb_grid: None,
            pane_frecency: None,
            sort: None,
            pending_sort: None,
            pre_remote: None,
            visual: None,
            filter: None,
            type_filter: crate::tab::TypeFilter::All,
            tags: HashSet::new(),
            char_search: None,
            view_mode: false,
            preview_focus: false,
            archive_preview_key: None,
            docker_return: None,
            docker_dormant: None,
            archive_preview_tmp: None,
            viewer_pending: None,
            archive_preview_pending: None,
            archive_preview_inflight: None,
            archive_preview_failed: None,
            remote_dir_preview: None,
            tree: None,
            right: crate::tab::Pane::from_physical(std::path::Path::new("."), Config::default())
                .unwrap(),
            focus: crate::tab::Focus::Left,
            on_parent_row: false,
            name: None,
            cursor_memory: std::collections::HashMap::new(),
            scroll_memory: std::collections::HashMap::new(),
        }
    }

    #[test]
    fn pp8_s2_pdf_page_result_clears_only_matching_pending() {
        // PP-8-S2：后台 PDF 页结果只清 (path, page) 完全一致的 pending，
        // 翻页时旧页 worker finishing 不误清新页 pending。
        let mut s = AppState::new(tab("C:/a"));
        let path = PathBuf::from("C:/a/book.pdf");
        s.pdf_page_pending = Some((path.clone(), 2));
        s.preview_tx
            .send(PreviewJobResult {
                generation: s.preview_generation,
                kind: PreviewJobKind::PdfPage { page: 2 },
                payload: crate::preview::ViewerPayload {
                    path: path.clone(),
                    lines: Vec::new(),
                    total: 0,
                    hex: false,
                },
                image: None,
            })
            .expect("send");
        s.drain_preview_results();
        assert!(s.pdf_page_pending.is_none());

        // 页不匹配：pending 保留。
        s.pdf_page_pending = Some((path.clone(), 3));
        s.preview_tx
            .send(PreviewJobResult {
                generation: s.preview_generation,
                kind: PreviewJobKind::PdfPage { page: 2 },
                payload: crate::preview::ViewerPayload {
                    path: path.clone(),
                    lines: Vec::new(),
                    total: 0,
                    hex: false,
                },
                image: None,
            })
            .expect("send");
        s.drain_preview_results();
        assert_eq!(s.pdf_page_pending, Some((path.clone(), 3)));
    }

    fn wait_pdf_result(state: &mut AppState) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while state.pdf_page_pending.is_some() && std::time::Instant::now() < deadline {
            state.drain_preview_results();
            if state.pdf_page_pending.is_some() {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        assert!(
            state.pdf_page_pending.is_none(),
            "background pdf_page worker did not finish: {:?}",
            state.pdf_page_pending
        );
    }

    fn pdf_state_with(files: &[&str]) -> (tempfile::TempDir, AppState) {
        let tmp = tempfile::TempDir::new().unwrap();
        for name in files {
            std::fs::write(tmp.path().join(name), b"%PDF-1.4\n%%EOF\n").unwrap();
        }
        let state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
        (tmp, state)
    }

    fn select_entry(state: &mut AppState, name: &str) {
        let idx = state
            .active_tab()
            .entries
            .iter()
            .position(|e| e.name == name)
            .unwrap_or_else(|| panic!("entry {name} not found"));
        state.active_tab_mut().cursor = idx;
    }

    #[test]
    fn preview_fix_s1_pdf_visual_dispatches_immediately_on_first_open() {
        // PREVIEW-FIX MUST 1：`w` 首次开启 S1 即派发当前 PDF 视觉页，不等 Tab/防抖。
        let (_tmp, mut state) = pdf_state_with(&["scan.pdf", "note.txt"]);
        select_entry(&mut state, "scan.pdf");
        state.active_tab_mut().toggle_view();
        assert!(state.active_tab().view_mode);
        assert!(!state.active_tab().preview_focus);
        assert_eq!(
            state
                .active_tab()
                .viewer
                .as_ref()
                .and_then(|v| v.path.clone()),
            Some(state.active_tab().preview_target().unwrap())
        );
        state.refresh_pdf_page_async();
        assert_eq!(
            state.pdf_page_pending,
            Some((state.active_tab().preview_target().unwrap(), 0)),
            "first `w` open must dispatch page 0 immediately"
        );
        assert!(state.has_pending_background_work());
        wait_pdf_result(&mut state);
    }

    #[test]
    fn preview_fix_s1_nav_debounces_and_clamps_effective_page() {
        // PREVIEW-FIX MUST 1：S1 导航 100ms 窗口内不派发中间页；窗口外派发最终页。
        // 同时验证换目标而 viewer.path 尚未追上时按新文件第 0 页处理。
        let (tmp, mut state) = pdf_state_with(&["a.pdf", "b.pdf", "c.pdf"]);
        let a = tmp.path().join("a.pdf");
        let c = tmp.path().join("c.pdf");
        select_entry(&mut state, "a.pdf");
        state.active_tab_mut().toggle_view();
        state.active_tab_mut().viewer.as_mut().unwrap().page = 2;
        state.pdf_visual_seen = Some((state.active, a.clone()));
        state.pdf_visual_nav_since = None;

        select_entry(&mut state, "b.pdf");
        state.refresh_pdf_page_async();
        assert!(
            state.pdf_page_pending.is_none(),
            "moving to another PDF in S1 must wait for debounce"
        );
        assert!(state.pdf_visual_nav_since.is_some());
        assert_eq!(
            state.pdf_visual_seen.as_ref().map(|(_, p)| p.as_path()),
            Some(tmp.path().join("b.pdf").as_path())
        );

        select_entry(&mut state, "c.pdf");
        state.refresh_pdf_page_async();
        assert!(
            state.pdf_page_pending.is_none(),
            "intermediate target must not dispatch while debounce window restarts"
        );
        // 模拟防抖窗到期：派发最终目标而不是中间页；viewer.path 仍为 a.pdf → 新文件 page 0。
        state.pdf_visual_nav_since =
            Some(std::time::Instant::now() - std::time::Duration::from_millis(500));
        state.refresh_pdf_page_async();
        assert_eq!(state.pdf_page_pending, Some((c.clone(), 0)));
        wait_pdf_result(&mut state);

        // viewer.path 与目标一致时保留其翻页页码（S2 翻页后回到 S1 同一文件）。
        select_entry(&mut state, "a.pdf");
        state.pdf_visual_seen = Some((state.active, a.clone()));
        state.pdf_visual_nav_since = None;
        state.pdf_page_pending = None;
        state.refresh_pdf_page_async();
        assert_eq!(state.pdf_page_pending, Some((a, 2)));
        wait_pdf_result(&mut state);
    }

    #[test]
    fn preview_fix_pdf_page_result_populates_decoded_preview_and_failure_marker() {
        let mut s = AppState::new(tab("C:/a"));
        let path = PathBuf::from("C:/a/book.pdf");
        s.pdf_page_pending = Some((path.clone(), 0));
        s.preview_tx
            .send(PreviewJobResult {
                generation: s.preview_generation,
                kind: PreviewJobKind::PdfPage { page: 0 },
                payload: crate::preview::ViewerPayload {
                    path: path.clone(),
                    lines: Vec::new(),
                    total: 0,
                    hex: false,
                },
                image: Some(image::DynamicImage::new_rgb8(2, 3)),
            })
            .expect("send");
        assert!(s.drain_preview_results(), "result must report redraw dirty");
        assert!(s.pdf_page_pending.is_none());
        let (p, page, img) = s.pdf_preview.as_ref().expect("decoded preview");
        assert_eq!(p, &path);
        assert_eq!(*page, 0);
        assert_eq!((img.width(), img.height()), (2, 3));
        assert!(s.pdf_preview_failed.is_none());

        // 同页解码失败：清掉旧图并记录失败标记，渲染回退文本/元数据占位。
        s.pdf_page_pending = Some((path.clone(), 0));
        s.preview_tx
            .send(PreviewJobResult {
                generation: s.preview_generation,
                kind: PreviewJobKind::PdfPage { page: 0 },
                payload: crate::preview::ViewerPayload {
                    path: path.clone(),
                    lines: Vec::new(),
                    total: 0,
                    hex: false,
                },
                image: None,
            })
            .expect("send");
        assert!(s.drain_preview_results());
        assert!(s.pdf_preview.is_none());
        assert_eq!(s.pdf_preview_failed, Some((path, 0)));
    }

    #[test]
    fn preview_fix_failed_page_marker_blocks_respawn_and_leave_view_resets_debounce() {
        let (tmp, mut state) = pdf_state_with(&["scan.pdf"]);
        let pdf = tmp.path().join("scan.pdf");
        select_entry(&mut state, "scan.pdf");
        state.active_tab_mut().toggle_view();
        state.pdf_preview_failed = Some((pdf.clone(), 0));
        state.refresh_pdf_page_async();
        assert!(
            state.pdf_page_pending.is_none(),
            "已失败页面不得每帧重复 spawn"
        );

        // 离开 view 模式清空 S1 导航防抖状态；再次开启按首次进入立即派发。
        state.pdf_visual_seen = Some((state.active, pdf.clone()));
        state.pdf_visual_nav_since = Some(std::time::Instant::now());
        state.active_tab_mut().toggle_view();
        assert!(!state.active_tab().view_mode);
        state.refresh_pdf_page_async();
        assert!(state.pdf_visual_seen.is_none());
        assert!(state.pdf_visual_nav_since.is_none());
        state.pdf_preview_failed = None;
        state.active_tab_mut().toggle_view();
        state.refresh_pdf_page_async();
        assert_eq!(
            state.pdf_page_pending,
            Some((pdf, 0)),
            "重新开启 w 应视为首次进入并立即派发"
        );
        wait_pdf_result(&mut state);
    }

    #[test]
    fn preview_fix_switching_tabs_does_not_debounce_pdf_visual() {
        let (tmp, mut state) = pdf_state_with(&["a.pdf", "b.pdf"]);
        let a = tmp.path().join("a.pdf");
        let b = tmp.path().join("b.pdf");
        select_entry(&mut state, "b.pdf");
        state.active_tab_mut().toggle_view();
        // 另一 tab 上视为首次进入：即便全局 seen 被上一 tab 的 a.pdf 占据也不等待防抖。
        state.pdf_visual_seen = Some((state.active + 1, a));
        state.refresh_pdf_page_async();
        assert_eq!(state.pdf_page_pending, Some((b, 0)));
        wait_pdf_result(&mut state);
    }

    #[test]
    fn preview_fix_page_cache_hit_revisit_still_dispatches_background_decode() {
        // PREVIEW-FIX：PAGE_CACHE 命中但内存无解码图时，回访仍派发后台 worker
        // 解码 PNG（不再因为 has_cached_visual_page 命中就停在无解码图状态）。
        let (tmp, mut state) = pdf_state_with(&["scan.pdf"]);
        let pdf = tmp.path().join("scan.pdf");
        let png = tmp.path().join("cached.png");
        image::DynamicImage::new_rgb8(2, 2).save(&png).unwrap();
        crate::pdf::test_put_visual_page_cache(&pdf, 0, Some(png));
        assert!(crate::pdf::has_cached_visual_page(&pdf, 0));

        select_entry(&mut state, "scan.pdf");
        state.active_tab_mut().toggle_view();
        state.refresh_pdf_page_async();
        assert_eq!(state.pdf_page_pending, Some((pdf.clone(), 0)));
        wait_pdf_result(&mut state);
        crate::pdf::test_clear_visual_page_cache(&pdf);
        let (p, page, img) = state.pdf_preview.as_ref().expect("decoded cached png");
        assert_eq!(p, &pdf);
        assert_eq!(*page, 0);
        assert_eq!((img.width(), img.height()), (2, 2));
    }

    #[test]
    fn starts_with_single_active_tab() {
        let s = AppState::new(tab("C:/a"));
        assert_eq!(s.tabs.len(), 1);
        assert_eq!(s.active, 0);
        assert_eq!(
            s.active_tab().location,
            Location::Physical(PathBuf::from("C:/a"))
        );
    }

    #[test]
    fn tabs_hold_independent_state() {
        let mut s = AppState::new(tab("C:/a"));
        s.active_tab_mut().cursor = 3;
        s.active_tab_mut().scroll = 5;

        s.push_tab(tab("C:/b"));
        assert_eq!(s.active, 1);
        assert_eq!(
            s.active_tab().location,
            Location::Physical(PathBuf::from("C:/b"))
        );
        // 切换后 tab 0 的光标与滚动独立保持。
        assert_eq!(s.tabs[0].cursor, 3);
        assert_eq!(s.tabs[0].scroll, 5);
    }

    #[test]
    fn per_tab_state_independent() {
        // M1-6 验收：两个 tab 打开不同目录，切换后各自状态独立保持。
        let mut s = AppState::new(tab_at("C:/a"));
        s.push_tab(tab_at("C:/b"));
        s.active = 0; // push_tab 会切到新 tab，归位到第一个

        s.active_tab_mut().cursor = 3;
        s.active_tab_mut().scroll = 5;
        s.active_tab_mut().search = Some(SearchState {
            query: "abc".to_owned(),
        });

        // 切到 tab b：未被 a 的状态污染。
        s.next_tab();
        assert_eq!(
            s.active_tab().location,
            Location::Physical(PathBuf::from("C:/b"))
        );
        assert_eq!(s.active_tab().cursor, 0);
        assert_eq!(s.active_tab().scroll, 0);
        assert!(s.active_tab().search.is_none());
        s.active_tab_mut().cursor = 7;
        s.active_tab_mut().scroll = 9;

        // 切回 tab a：光标、滚动、搜索状态全部保持。
        s.prev_tab();
        assert_eq!(
            s.active_tab().location,
            Location::Physical(PathBuf::from("C:/a"))
        );
        assert_eq!(s.active_tab().cursor, 3);
        assert_eq!(s.active_tab().scroll, 5);
        assert_eq!(s.active_tab().search.as_ref().unwrap().query, "abc");
    }

    #[test]
    fn undo_stack_lifo_with_tab_and_path() {
        use std::path::PathBuf;

        let mut s = AppState::new(tab_at("C:/a"));
        assert!(s.undo_stack.is_empty());

        // 两次操作：tab 0 删除、tab 1 移动。
        s.undo_stack.push(UndoableOp::Delete {
            tab_id: 0,
            path: PathBuf::from("C:/a/x.txt"),
            staged: PathBuf::from("C:/trash/1-x.txt"),
            removed_frecency: Vec::new(),
        });
        s.undo_stack.push(UndoableOp::Move {
            tab_id: 1,
            from: PathBuf::from("C:/b/y.txt"),
            to: PathBuf::from("C:/b/z/y.txt"),
        });
        assert_eq!(s.undo_stack.len(), 2);

        // LIFO：先弹 tab 1 的移动，再弹 tab 0 的删除（`u` 逆序撤销）。
        let op = s.undo_stack.pop().expect("stack should not be empty");
        assert_eq!(op.tab_id(), 1);
        assert_eq!(op.primary_path(), &PathBuf::from("C:/b/y.txt"));
        assert!(matches!(op, UndoableOp::Move { .. }));

        let op = s.undo_stack.pop().expect("stack should not be empty");
        assert_eq!(op.tab_id(), 0);
        assert!(matches!(op, UndoableOp::Delete { .. }));
        assert!(s.undo_stack.is_empty());
        assert_eq!(s.undo_stack.pop(), None);
    }

    #[test]
    fn job_update_completes_and_pushes_undo_ops() {
        // AUDIT-12：后台作业回包语义——ops 入撤销栈（可 u 撤销）、状态
        // 终态化、changed 反映"有撤销记录"。
        let mut s = AppState::new(tab("C:/a"));
        let id = s.add_job("copy", 1, "C:/a", "C:/b");
        assert!(matches!(s.jobs[0].status, JobStatus::Running));
        let changed = s.apply_job_update(crate::state::JobUpdate {
            job_id: id,
            tab_id: 0,
            ops: vec![UndoableOp::Create {
                tab_id: 0,
                path: PathBuf::from("C:/b/x.zip"),
                recursive: false,
            }],
            status: JobStatus::Done {
                summary: "copy: 完成".to_owned(),
            },
            clear_tags_pane: None,
        });
        assert!(changed, "带 ops 的回包 → changed");
        assert_eq!(s.undo_stack.len(), 1, "作业产物入撤销栈");
        assert!(matches!(&s.jobs[0].status, JobStatus::Done { .. }));
        // 取消终态（M24-9）：无 ops → 不入撤销栈、changed=false。
        let changed = s.apply_job_update(crate::state::JobUpdate {
            job_id: id,
            tab_id: 0,
            ops: Vec::new(),
            status: JobStatus::Cancelled {
                summary: "copy: 已取消".to_owned(),
            },
            clear_tags_pane: None,
        });
        assert!(!changed);
        assert!(matches!(&s.jobs[0].status, JobStatus::Cancelled { .. }));
        assert_eq!(s.undo_stack.len(), 1, "取消不追加撤销记录");
    }

    #[test]
    fn m365_resolve_conflict_policies() {
        use super::*;
        // 无冲突 → Proceed。
        assert!(matches!(
            resolve_conflict(ConflictPolicy::Ask, None, false, None),
            ConflictDecision::Proceed
        ));
        // Overwrite → 恒 Proceed。
        assert!(matches!(
            resolve_conflict(ConflictPolicy::Overwrite, None, true, None),
            ConflictDecision::Proceed
        ));
        // Skip → 恒 Skip。
        assert!(matches!(
            resolve_conflict(ConflictPolicy::Skip, Some(5), true, Some(1)),
            ConflictDecision::Skip
        ));
        // KeepNewer：源新 → Proceed；源旧/不可比 → Skip。
        assert!(matches!(
            resolve_conflict(ConflictPolicy::KeepNewer, Some(10), true, Some(5)),
            ConflictDecision::Proceed
        ));
        assert!(matches!(
            resolve_conflict(ConflictPolicy::KeepNewer, Some(5), true, Some(10)),
            ConflictDecision::Skip
        ));
        assert!(matches!(
            resolve_conflict(ConflictPolicy::KeepNewer, None, true, None),
            ConflictDecision::Skip
        ));
        // RenameAuto → UseName 占位（调用方生成空闲名）。
        assert!(matches!(
            resolve_conflict(ConflictPolicy::RenameAuto, None, true, None),
            ConflictDecision::UseName(_)
        ));
    }

    #[test]
    fn m365_conflict_policy_parse() {
        use super::*;
        assert_eq!(
            ConflictPolicy::parse("overwrite"),
            Some(ConflictPolicy::Overwrite)
        );
        assert_eq!(
            ConflictPolicy::parse("newer"),
            Some(ConflictPolicy::KeepNewer)
        );
        assert_eq!(ConflictPolicy::parse("bogus"), None);
    }

    /// PP-8：PDF 就绪判定只查缓存，不保留旧的「view 模式才检查」开关——
    /// `has_cached_visual_page` 本身不做任何同步渲染，故无需模式门控。
    #[test]
    fn pp8_pdf_ready_uses_cache_probe_only() {
        let path = std::path::PathBuf::from("/nonexistent/pp8.pdf");
        assert!(!crate::pdf::has_cached_visual_page(&path, 0));
    }
    /// FIX-SNAPSHOT-1：异步目录加载（M92 drain_dir_loads）在 lazy 元数据未补齐时
    /// 直接排序会退化为名称序；必须补齐后按 size/mtime 排序（左右 pane 同源）。
    #[test]
    fn fixsnap_async_dir_load_sorts_after_attr_fill() {
        use crate::tab::{Pane, SortField, SortSpec};
        let tmp = tempfile::TempDir::new().unwrap();
        for (name, size) in [
            ("a-small.txt", 10usize),
            ("b-large.txt", 300),
            ("c-mid.txt", 200),
        ] {
            std::fs::write(tmp.path().join(name), vec![0u8; size]).unwrap();
        }
        let cfg = Config::default();
        let mut tab = Tab::from_physical(tmp.path(), cfg.clone()).unwrap();
        tab.right = Pane::from_physical(tmp.path(), cfg.clone()).unwrap();
        tab.right.sort = Some(vec![SortSpec {
            field: SortField::Size,
            desc: true,
        }]);
        let mut state = AppState::new_with_image_query(tab, false);

        // 模拟真实 lazy 构建的异步加载结果：size/mtime/perm 全空。
        let mut loaded = crate::tab::load_entries(tmp.path(), &cfg).unwrap();
        for item in &mut loaded {
            item.size = 0;
            item.mtime = 0;
            item.perm.clear();
            item.is_exec = false;
        }
        let generation = 7;
        state.pane_generations.insert((0, true), generation);
        state
            .dir_load_tx
            .send(DirLoadResult {
                generation,
                tab_id: 0,
                right: true,
                path: tmp.path().to_path_buf(),
                entries: Ok(loaded),
            })
            .unwrap();
        state.drain_dir_loads(&cfg);

        let names: Vec<&str> = state.tabs[0]
            .right
            .entries
            .iter()
            .map(|e| e.name.as_str())
            .collect();
        assert_eq!(
            names,
            vec!["b-large.txt", "c-mid.txt", "a-small.txt"],
            "异步重载后应按 size desc 排序，而不是退化为名称序"
        );
    }
}
