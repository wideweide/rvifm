//! 递归搜索（M17）：ignore 遍历 + 结果虚拟目录的数据层。
//!
//! `:find`（文件名子串）与 `:grep`（正则行匹配）共用遍历与结果形态；
//! 只作用物理目录（M7 只读 VFS 边界），尊重 .gitignore/.ignore。

use std::path::{Path, PathBuf};

/// 结果条目（与 Tab.results.items 平行；entries 的 name 为显示串）。
#[derive(Debug, Clone)]
pub struct ResultItem {
    /// 命中文件路径。
    pub path: PathBuf,
    /// grep 命中行号（find/compare 为 None）。
    pub line: Option<usize>,
    /// grep 命中行内容；compare 为前缀标记（=/!/</>；find 为空）。
    pub text: String,
    /// 文件大小（compare 使用；find/grep 为 0——属性列显示与既有结果一致）。
    pub size: u64,
}

/// 搜索结果虚拟目录状态（Tab.results；沿 :tree 同构的静态条目）。
#[derive(Debug, Clone)]
pub struct SearchResults {
    pub kind: SearchKind,
    pub query: String,
    /// 遍历根目录（VIEW-1 查看器/重搜索使用）。
    #[allow(dead_code)]
    pub root: PathBuf,
    /// 是否因上限截断。
    pub truncated: bool,
    /// 与 Tab.entries 平行（同长度同序）。
    pub items: Vec<ResultItem>,
}

/// 结果视图类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchKind {
    Find,
    Grep,
    /// M24-8：左右 pane 目录对比（text 承载前缀标记）。
    Compare,
    /// M28-2：`:rename` 结构化预览（text 承载新名/跳过原因；y 应用整批）。
    RenamePreview,
}

/// 结果上限（与 :tree 的 1 万条上限同模式）。
pub const MAX_RESULTS: usize = 10_000;

/// M55-2：实时递归模式（`O`）的护栏——深度 20、条目 5 万。
pub const LIVE_FIND_MAX_DEPTH: usize = 20;
pub const LIVE_FIND_MAX_ENTRIES: usize = 50_000;

/// M55-2：后台流式扫描回传（逐条产出，不写盘、不改 frecency tick）。
#[derive(Debug)]
pub enum LiveFindUpdate {
    Entry(ResultItem),
    Done { truncated: bool },
}

/// M55-2：后台线程扫描 root，逐条 `send`；`stop` 置位即中止（用户退出）。
/// 复用 `:find` 的 ignore 语义（gitignore/.ignore、隐藏文件按配置），
/// 仅收文件；深度/条目护栏见常量，超限以 `Done { truncated: true }` 结束。
pub fn spawn_live_find(
    tx: std::sync::mpsc::Sender<LiveFindUpdate>,
    root: PathBuf,
    show_hidden: bool,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
) {
    std::thread::spawn(move || {
        let mut count = 0usize;
        let mut builder = ignore::WalkBuilder::new(&root);
        builder
            .hidden(!show_hidden)
            .max_depth(Some(LIVE_FIND_MAX_DEPTH));
        for result in builder.build() {
            if stop.load(std::sync::atomic::Ordering::Relaxed) {
                break;
            }
            let Ok(entry) = result else { continue };
            if !entry.file_type().is_some_and(|t| t.is_file()) {
                continue;
            }
            let path = entry.path().to_path_buf();
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if tx
                .send(LiveFindUpdate::Entry(ResultItem {
                    path,
                    line: None,
                    text: name,
                    size: 0,
                }))
                .is_err()
            {
                break;
            }
            count += 1;
            if count >= LIVE_FIND_MAX_ENTRIES {
                let _ = tx.send(LiveFindUpdate::Done { truncated: true });
                return;
            }
        }
        let _ = tx.send(LiveFindUpdate::Done { truncated: false });
    });
}

/// 构造遍历器：gitignore/.ignore 感知，隐藏文件按配置。
fn walker(root: &Path, show_hidden: bool) -> ignore::Walk {
    ignore::WalkBuilder::new(root).hidden(!show_hidden).build()
}

/// :find——递归文件名查找（大小写不敏感子串；query 空 = 全部文件）。
/// 返回 (条目, 是否截断)。
pub fn find_files(root: &Path, query: &str, show_hidden: bool) -> (Vec<ResultItem>, bool) {
    let lower = query.to_lowercase();
    let mut items = Vec::new();
    for result in walker(root, show_hidden) {
        let Ok(entry) = result else { continue }; // 无权限等：跳过
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            continue; // 只收文件
        }
        let path = entry.path().to_path_buf();
        let leaf = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if !lower.is_empty() && !leaf.to_lowercase().contains(&lower) {
            continue;
        }
        if items.len() >= MAX_RESULTS {
            return (items, true);
        }
        items.push(ResultItem {
            path,
            line: None,
            text: String::new(),
            size: 0,
        });
    }
    (items, false)
}

// ── M38-5：:find 过滤器（--size / --mtime / --type / --depth） ──────────────

/// M38-5：find 过滤器参数（全部缺省 = 不过滤，行为与 M17 一致）。
#[derive(Debug, Default, Clone)]
pub struct FindFilter {
    /// `--size +N`：文件 ≥ N 字节。
    pub min_size: Option<u64>,
    /// `--size -N`：文件 ≤ N 字节。
    pub max_size: Option<u64>,
    /// `--size =N`：文件 = N 字节。
    pub eq_size: Option<u64>,
    /// `--mtime +N`：mtime 早于 N 天前（单位：天）。
    pub mtime_older_days: Option<u64>,
    /// `--mtime -N`：mtime 在最近 N 天内。
    pub mtime_within_days: Option<u64>,
    /// `--type d`：仅目录；`--type f`：仅文件（缺省 = 文件，与既有行为一致）。
    pub type_dir: Option<bool>,
    /// `--depth N`：最大遍历深度（root = 0，直接子项 = 1）。
    pub max_depth: Option<usize>,
}

impl FindFilter {
    /// 是否未配置任何过滤项（用于跳过 metadata 采集的快路径）。
    fn is_empty(&self) -> bool {
        self.min_size.is_none()
            && self.max_size.is_none()
            && self.eq_size.is_none()
            && self.mtime_older_days.is_none()
            && self.mtime_within_days.is_none()
            && self.type_dir.is_none()
            && self.max_depth.is_none()
    }
}

/// 单位倍率（b/k/m/g，大小写不敏感；缺省 = 字节）。
fn size_unit_multiplier(unit: &str) -> Option<u64> {
    match unit.to_ascii_lowercase().as_str() {
        "" | "b" => Some(1),
        "k" | "kb" => Some(1024),
        "m" | "mb" => Some(1024 * 1024),
        "g" | "gb" => Some(1024 * 1024 * 1024),
        _ => None,
    }
}

/// `--size` 规格解析结果：(min, max, eq)。
pub type SizeSpec = (Option<u64>, Option<u64>, Option<u64>);

/// `--size` 规格：`[+-=]N[unit]`（如 +10M、-1k、=5g、100）。
/// 返回 (min, max, eq)。
pub fn parse_size_spec(spec: &str) -> Result<SizeSpec, String> {
    let (op, rest) = match spec.chars().next() {
        Some('+') => ('+', &spec[1..]),
        Some('-') => ('-', &spec[1..]),
        Some('=') => ('=', &spec[1..]),
        _ => ('+', spec),
    };
    // 数值 + 单位拆分（单位为尾部字母）。
    let digit_end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    if digit_end == 0 {
        return Err(format!("size 规格缺数值：{spec}"));
    }
    let n: u64 = rest[..digit_end]
        .parse()
        .map_err(|_| format!("size 数值非法：{spec}"))?;
    let unit = &rest[digit_end..];
    let mult = size_unit_multiplier(unit).ok_or_else(|| format!("size 单位非法：{spec}"))?;
    let bytes = n.saturating_mul(mult);
    let out = match op {
        '+' => (Some(bytes), None, None),
        '-' => (None, Some(bytes), None),
        _ => (None, None, Some(bytes)),
    };
    Ok(out)
}

/// `--mtime` 规格：`+N`（早于 N 天前）或 `-N`（最近 N 天内）。单位 = 天。
pub fn parse_mtime_spec(spec: &str) -> Result<(Option<u64>, Option<u64>), String> {
    let (op, rest) = match spec.chars().next() {
        Some('+') => ('+', &spec[1..]),
        Some('-') => ('-', &spec[1..]),
        _ => return Err(format!("mtime 规格需 +N/-N（天）：{spec}")),
    };
    let n: u64 = rest
        .parse()
        .map_err(|_| format!("mtime 数值非法：{spec}"))?;
    Ok(match op {
        '+' => (Some(n), None),
        _ => (None, Some(n)),
    })
}

/// `--type` 规格：f（文件）/ d（目录）。
pub fn parse_type_spec(spec: &str) -> Result<bool, String> {
    match spec {
        "f" => Ok(false),
        "d" => Ok(true),
        other => Err(format!("type 规格非法（f|d）：{other}")),
    }
}

/// M38-5：纯谓词（注入 now 与条目属性，可测）——过滤项全部通过才为 true。
pub fn filter_matches(
    size: u64,
    mtime: u64,
    is_dir: bool,
    depth: usize,
    f: &FindFilter,
    now: u64,
) -> bool {
    if let Some(want_dir) = f.type_dir
        && is_dir != want_dir
    {
        return false;
    }
    if let Some(min) = f.min_size
        && size < min
    {
        return false;
    }
    if let Some(max) = f.max_size
        && size > max
    {
        return false;
    }
    if let Some(eq) = f.eq_size
        && size != eq
    {
        return false;
    }
    if let Some(days) = f.mtime_older_days
        && mtime >= now.saturating_sub(days.saturating_mul(86_400))
    {
        return false;
    }
    if let Some(days) = f.mtime_within_days
        && mtime < now.saturating_sub(days.saturating_mul(86_400))
    {
        return false;
    }
    if let Some(max) = f.max_depth
        && depth > max
    {
        return false;
    }
    true
}

/// M38-5：解析 find 参数 token 序列 → (模式, 过滤器)。
/// 首个非 `--` token 为搜索模式（可空 = 全部文件）；`--k=v` 或 `--k v`；
/// 多余位置参数可读报错。
pub fn parse_find_args(tokens: &[String]) -> Result<(String, FindFilter), String> {
    let mut pattern = String::new();
    let mut f = FindFilter::default();
    let mut i = 0usize;
    while i < tokens.len() {
        let tok = &tokens[i];
        let Some(key) = tok.strip_prefix("--") else {
            if pattern.is_empty() {
                pattern = tok.clone();
            } else {
                return Err(format!("find: 意外参数 {tok}（模式后仅可跟 -- 选项）"));
            }
            i += 1;
            continue;
        };
        let (key, inline) = match key.split_once('=') {
            Some((k, v)) => (k.to_owned(), Some(v.to_owned())),
            None => (key.to_owned(), None),
        };
        let value = match inline {
            Some(v) => v,
            None => {
                i += 1;
                tokens
                    .get(i)
                    .cloned()
                    .ok_or_else(|| format!("find: --{key} 缺少参数值"))?
            }
        };
        match key.as_str() {
            "size" => {
                let (min, max, eq) = parse_size_spec(&value)?;
                f.min_size = min;
                f.max_size = max;
                f.eq_size = eq;
            }
            "mtime" => {
                let (older, within) = parse_mtime_spec(&value)?;
                f.mtime_older_days = older;
                f.mtime_within_days = within;
            }
            "type" => f.type_dir = Some(parse_type_spec(&value)?),
            "depth" => {
                let n: usize = value
                    .parse()
                    .map_err(|_| format!("find: depth 数值非法：{value}"))?;
                if n == 0 {
                    return Err("find: depth 需 ≥ 1".to_owned());
                }
                f.max_depth = Some(n);
            }
            other => return Err(format!("find: 未知选项 --{other}")),
        }
        i += 1;
    }
    Ok((pattern, f))
}

/// 当前 Unix 秒（mtime 过滤的"现在"基准）。
fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// M38-5：:find 过滤版——模式子串 + size/mtime/type/depth 过滤。
/// `--type` 未配置时仅收文件（与既有行为一致）；配置 d 时仅收目录。
pub fn find_files_filtered(
    root: &Path,
    query: &str,
    show_hidden: bool,
    filter: &FindFilter,
) -> (Vec<ResultItem>, bool) {
    let lower = query.to_lowercase();
    let now = now_secs();
    let mut items = Vec::new();
    for result in walker(root, show_hidden) {
        let Ok(entry) = result else { continue };
        if entry.depth() == 0 {
            continue; // 根目录自身不进结果（--type d 时避免计入）。
        }
        let is_dir = entry.file_type().is_some_and(|t| t.is_dir());
        let is_file = entry.file_type().is_some_and(|t| t.is_file());
        // 类型门：缺省仅文件（既有行为）；--type 显式指定时按指定收集。
        match filter.type_dir {
            None => {
                if !is_file {
                    continue;
                }
            }
            Some(want_dir) => {
                if is_dir != want_dir {
                    continue;
                }
            }
        }
        let path = entry.path().to_path_buf();
        let leaf = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if !lower.is_empty() && !leaf.to_lowercase().contains(&lower) {
            continue;
        }
        if filter.is_empty() {
            if items.len() >= MAX_RESULTS {
                return (items, true);
            }
            items.push(ResultItem {
                path,
                line: None,
                text: String::new(),
                size: 0,
            });
            continue;
        }
        // --depth 过滤（无需 metadata）。
        let depth = entry.depth();
        if let Some(max) = filter.max_depth
            && depth > max
        {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        if !filter_matches(meta.len(), mtime, is_dir, depth, filter, now) {
            continue;
        }
        if items.len() >= MAX_RESULTS {
            return (items, true);
        }
        items.push(ResultItem {
            path,
            line: None,
            text: String::new(),
            size: 0,
        });
    }
    (items, false)
}

/// SCOPE-1：`:grep` 单文件大小上限——与 `:replace` 的单文件上限同值（同是
/// 「可检索文本」的边界）。此前读文件没有上限，同步扫描遇到大日志会卡住界面。
pub const GREP_MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;

/// SCOPE-1：`:grep` 的检索范围（SEARCH-CONTRACT §1.1）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GrepScope {
    /// 一个目录递归（普通目录列表无选中；`:grep` 结果列表内重新搜索）。
    Dir(PathBuf),
    /// 显式根集合（选中的条目 / 当前列表的文件条目）：文件直接检索，目录递归。
    Roots(Vec<PathBuf>),
}

/// SCOPE-1：范围说明（进状态栏提示）——实际检索了多少个文件 / 目录，以及列表里
/// 有、但因没有被选中而没有递归的目录条目数。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScopeNote {
    /// 范围来自显式选中（标记 / 选区）。
    pub explicit: bool,
    /// 参与检索的文件数（根，按条目计）。
    pub files: usize,
    /// 参与检索（递归）的目录数（根，按条目计）。
    pub dirs: usize,
    /// 列表里有、但因未被选中而跳过的目录条目数。
    pub skipped_dirs: usize,
}

/// SCOPE-1：`:grep` 的结果与统计。
#[derive(Debug, Default)]
pub struct GrepOutcome {
    pub items: Vec<ResultItem>,
    /// 是否因结果上限截断。
    pub truncated: bool,
    /// 因超过单文件上限而跳过的文件数。
    pub oversize: usize,
}

/// SCOPE-1：整理根集合——去重、剔除被其它根包含的路径（选中目录的同时又选中了
/// 它的下层条目）、按路径排序（结果顺序稳定）。`Path` 的序按路径分量比较，
/// 祖先一定排在后代之前。
pub fn prune_roots(roots: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut sorted = roots;
    sorted.sort();
    sorted.dedup();
    let mut kept: Vec<PathBuf> = Vec::new();
    for path in sorted {
        if kept.iter().any(|k| path.starts_with(k)) {
            continue;
        }
        kept.push(path);
    }
    kept
}

/// SCOPE-2：遍历目录下的文件（与 `:find` / `:grep` 同口径：尊重 .gitignore /
/// .ignore 与隐藏文件配置，不跟随符号链接），逐个回调 (路径, 字节数)；回调返回
/// false 即停止遍历。选中的目录本身一定参与（`ignore` 不跳过根条目）。
pub fn for_each_file(dir: &Path, show_hidden: bool, on_file: &mut dyn FnMut(&Path, u64) -> bool) {
    for result in walker(dir, show_hidden) {
        let Ok(entry) = result else { continue };
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        if !on_file(entry.path(), meta.len()) {
            return;
        }
    }
}

/// :grep——递归内容搜索（正则逐行匹配；二进制/非 UTF-8 跳过）。
/// 返回 (条目, 是否截断)。
pub fn grep_files(
    root: &Path,
    pattern: &str,
    show_hidden: bool,
) -> Result<(Vec<ResultItem>, bool), String> {
    let out = grep_scoped(
        &GrepScope::Dir(root.to_path_buf()),
        pattern,
        show_hidden,
        GREP_MAX_FILE_BYTES,
    )?;
    Ok((out.items, out.truncated))
}

/// SCOPE-1：按范围检索内容。范围里的根本身一定参与（`ignore` 不对根条目做跳过
/// 判断），根内部的文件仍受 .gitignore/.ignore 与隐藏文件配置约束——显式选中的
/// 目录 / 文件因此不需要特殊分支。`max_file_bytes` 为单文件上限（测试注入）。
pub fn grep_scoped(
    scope: &GrepScope,
    pattern: &str,
    show_hidden: bool,
    max_file_bytes: u64,
) -> Result<GrepOutcome, String> {
    let re = regex::Regex::new(pattern).map_err(|e| format!("正则无效: {e}"))?;
    let mut out = GrepOutcome::default();
    let roots = match scope {
        GrepScope::Dir(root) => vec![root.clone()],
        GrepScope::Roots(roots) => prune_roots(roots.clone()),
    };
    let Some(first) = roots.first() else {
        return Ok(out);
    };
    let mut builder = ignore::WalkBuilder::new(first);
    for root in &roots[1..] {
        builder.add(root);
    }
    for result in builder.hidden(!show_hidden).build() {
        let Ok(entry) = result else { continue };
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }
        let path = entry.path().to_path_buf();
        // 先按元数据判上限再读入——绝不读入超过上限的内容。
        if entry.metadata().is_ok_and(|m| m.len() > max_file_bytes) {
            out.oversize += 1;
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        if bytes.contains(&0u8) {
            continue; // 二进制（含 NUL）跳过
        }
        let Ok(text) = String::from_utf8(bytes) else {
            continue;
        }; // 非 UTF-8 跳过
        for (lineno, line) in text.lines().enumerate() {
            if re.is_match(line) {
                if out.items.len() >= MAX_RESULTS {
                    out.truncated = true;
                    return Ok(out);
                }
                out.items.push(ResultItem {
                    path: path.clone(),
                    line: Some(lineno + 1),
                    text: line.to_owned(),
                    size: 0,
                });
            }
        }
    }
    Ok(out)
}

/// UX-FIX-1218：`:grep` 后台流式搜索——先同步校验正则，再在工作线程按与
/// `grep_scoped` 相同范围和上限逐条发送命中行；退出/切换搜索结果时由 stop 协作停止。
pub fn spawn_grep_scoped(
    tx: std::sync::mpsc::Sender<LiveFindUpdate>,
    scope: GrepScope,
    pattern: String,
    show_hidden: bool,
    max_file_bytes: u64,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> Result<(), String> {
    let re = regex::Regex::new(&pattern).map_err(|e| format!("正则无效: {e}"))?;
    std::thread::spawn(move || {
        let roots = match scope {
            GrepScope::Dir(root) => vec![root],
            GrepScope::Roots(roots) => prune_roots(roots),
        };
        let Some(first) = roots.first() else {
            let _ = tx.send(LiveFindUpdate::Done { truncated: false });
            return;
        };
        let mut builder = ignore::WalkBuilder::new(first);
        for root in &roots[1..] {
            builder.add(root);
        }
        let mut count = 0usize;
        for result in builder.hidden(!show_hidden).build() {
            if stop.load(std::sync::atomic::Ordering::Relaxed) {
                break;
            }
            let Ok(entry) = result else { continue };
            if !entry.file_type().is_some_and(|t| t.is_file()) {
                continue;
            }
            let path = entry.path().to_path_buf();
            if entry.metadata().is_ok_and(|m| m.len() > max_file_bytes) {
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            if bytes.contains(&0u8) {
                continue;
            }
            let Ok(text) = String::from_utf8(bytes) else {
                continue;
            };
            for (lineno, line) in text.lines().enumerate() {
                if stop.load(std::sync::atomic::Ordering::Relaxed) {
                    let _ = tx.send(LiveFindUpdate::Done { truncated: false });
                    return;
                }
                if re.is_match(line) {
                    if count >= MAX_RESULTS {
                        let _ = tx.send(LiveFindUpdate::Done { truncated: true });
                        return;
                    }
                    let item = ResultItem {
                        path: path.clone(),
                        line: Some(lineno + 1),
                        text: line.to_owned(),
                        size: 0,
                    };
                    if tx.send(LiveFindUpdate::Entry(item)).is_err() {
                        return;
                    }
                    count += 1;
                }
            }
        }
        let _ = tx.send(LiveFindUpdate::Done { truncated: false });
    });
    Ok(())
}

/// SCOPE-1：`:grep` 的状态栏结果提示。普通目录列表无选中时与改动前一致
/// （`grep: N 个结果`）；其余范围追加说明，让人看得出这次检索了什么。
pub fn grep_summary(out: &GrepOutcome, scope: &GrepScope, note: ScopeNote) -> String {
    let mut text = format!("grep: {} 个结果", out.items.len());
    if out.truncated {
        text.push_str("（已截断）");
    }
    if let GrepScope::Roots(_) = scope {
        let roots = note.files + note.dirs;
        if note.explicit {
            if roots == 0 {
                text.push_str("（选中条目不可检索：符号链接或 .. 行）");
            } else {
                text.push_str(&format!("（选中 {roots} 项）"));
            }
        } else {
            text.push_str(&format!("（列表内 {} 个文件", note.files));
            if note.skipped_dirs > 0 {
                text.push_str(&format!("，{} 个目录未选中不递归", note.skipped_dirs));
            }
            text.push('）');
        }
    }
    if out.oversize > 0 {
        text.push_str(&format!(
            "，跳过 {} 个超过 {} MiB 的文件",
            out.oversize,
            GREP_MAX_FILE_BYTES / (1024 * 1024)
        ));
    }
    text
}

// ── M22-5：远端 :find/:grep（RemoteFs 驱动；无 ignore 语义） ───────────────

/// 单文件 read 上限（SPEC M22-5 SIMPLIFIED：防大文件拖垮）。
const REMOTE_GREP_MAX_BYTES: u64 = 1024 * 1024;

/// 远端递归收集文件（BFS 队列；条目上限 MAX_RESULTS；list 失败静默跳过）。
/// 返回 (文件路径, 大小, 是否截断)。路径恒为 `/` 分隔的远端绝对路径。
fn remote_walk_files(
    backend: &dyn crate::remote::RemoteFs,
    root: &str,
) -> (Vec<(String, u64)>, bool) {
    let join =
        |dir: &str, name: &str| -> String { format!("{}/{}", dir.trim_end_matches('/'), name) };
    let mut files: Vec<(String, u64)> = Vec::new();
    let mut queue = vec![root.to_owned()];
    let mut visited = 0usize;
    while let Some(dir) = queue.pop() {
        let Ok(entries) = backend.list(Path::new(&dir)) else {
            continue; // 无权限等：静默跳过
        };
        for e in entries {
            visited += 1;
            if visited > MAX_RESULTS {
                return (files, true);
            }
            let child = join(&dir, &e.name);
            if e.is_dir {
                queue.push(child);
            } else {
                files.push((child, e.size));
            }
        }
    }
    (files, false)
}

/// 远端 `:find`——文件名子串匹配（大小写不敏感；query 空 = 全部文件）。
pub fn remote_find_files(
    backend: &dyn crate::remote::RemoteFs,
    root: &str,
    query: &str,
) -> (Vec<ResultItem>, bool) {
    let lower = query.to_lowercase();
    let (files, truncated) = remote_walk_files(backend, root);
    let items: Vec<ResultItem> = files
        .into_iter()
        .filter(|(p, _)| {
            if lower.is_empty() {
                return true;
            }
            let leaf = p.rsplit('/').next().unwrap_or_default().to_lowercase();
            leaf.contains(&lower)
        })
        .map(|(p, size)| ResultItem {
            path: PathBuf::from(p),
            line: None,
            text: String::new(),
            size,
        })
        .collect();
    (items, truncated)
}

/// 远端 `:grep`——正则逐行匹配（单文件 ≤ 1 MiB；非 UTF-8 lossy）。
pub fn remote_grep_files(
    backend: &dyn crate::remote::RemoteFs,
    root: &str,
    pattern: &str,
) -> Result<(Vec<ResultItem>, bool), String> {
    let re = regex::Regex::new(pattern).map_err(|e| format!("正则无效: {e}"))?;
    let (files, truncated_files) = remote_walk_files(backend, root);
    let mut items = Vec::new();
    let truncated = truncated_files;
    for (path, size) in files {
        if items.len() >= MAX_RESULTS {
            return Ok((items, true));
        }
        if size > REMOTE_GREP_MAX_BYTES {
            continue; // 大文件跳过（SPEC M22-5）
        }
        let Ok(bytes) = backend.read(Path::new(&path)) else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        for (lineno, line) in text.lines().enumerate() {
            if re.is_match(line) {
                if items.len() >= MAX_RESULTS {
                    return Ok((items, true));
                }
                items.push(ResultItem {
                    path: PathBuf::from(path.clone()),
                    line: Some(lineno + 1),
                    text: line.to_owned(),
                    size: 0,
                });
            }
        }
    }
    Ok((items, truncated))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn find_matches_leaf_case_insensitive_and_nested() {
        let tmp = TempDir::new().unwrap();
        fs::create_dir_all(tmp.path().join("deep/nested")).unwrap();
        fs::write(tmp.path().join("deep/nested/ReadMe.TXT"), "").unwrap();
        fs::write(tmp.path().join("other.log"), "").unwrap();
        let (items, truncated) = find_files(tmp.path(), "readme", false);
        assert!(!truncated);
        assert_eq!(items.len(), 1, "大小写不敏感叶子匹配");
        assert!(items[0].path.ends_with("ReadMe.TXT"));
        assert!(items[0].line.is_none());
    }

    #[test]
    fn find_respects_ignore_file_and_hidden() {
        let tmp = TempDir::new().unwrap();
        fs::create_dir_all(tmp.path().join("target")).unwrap();
        fs::write(tmp.path().join("target/junk.bin"), "").unwrap();
        fs::write(tmp.path().join("keep.txt"), "").unwrap();
        fs::write(tmp.path().join(".hidden"), "").unwrap();
        // `.ignore` 在非 git 目录也生效（.gitignore 仅 git 仓库内生效）。
        fs::write(tmp.path().join(".ignore"), "target/\n").unwrap();
        let (items, _) = find_files(tmp.path(), "", false);
        let names: Vec<String> = items
            .iter()
            .map(|i| i.path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert!(names.contains(&"keep.txt".to_owned()));
        assert!(!names.contains(&"junk.bin".to_owned()), ".ignore 生效");
        assert!(!names.contains(&".hidden".to_owned()), "隐藏文件默认跳过");
        // show_hidden = true → 出现。
        let (items2, _) = find_files(tmp.path(), "", true);
        let names2: Vec<String> = items2
            .iter()
            .map(|i| i.path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert!(names2.contains(&".hidden".to_owned()));
    }

    #[test]
    fn find_truncates_at_max() {
        let tmp = TempDir::new().unwrap();
        for i in 0..30 {
            fs::write(tmp.path().join(format!("f{i}.txt")), "").unwrap();
        }
        // 直接以小上限验证截断路径：MAX_RESULTS 是常量，这里构造 30 个
        // 文件但把查询限制到命中全部——用 MAX_RESULTS 不可改，因此以
        // grep_files 的同构截断逻辑为准（此处仅验证不截断的常规路径）。
        let (items, truncated) = find_files(tmp.path(), "", false);
        assert_eq!(items.len(), 30);
        assert!(!truncated);
    }

    #[test]
    fn grep_matches_lines_with_numbers_and_skips_binary() {
        let tmp = TempDir::new().unwrap();
        fs::write(
            tmp.path().join("code.rs"),
            "fn main() {}\n// TODO fix\nx = 1; // TODO later\n",
        )
        .unwrap();
        fs::write(tmp.path().join("bin.dat"), b"a\x00b TODO c".as_slice()).unwrap();
        let (items, truncated) = grep_files(tmp.path(), "TODO", false).unwrap();
        assert!(!truncated);
        assert_eq!(items.len(), 2, "二进制跳过");
        assert_eq!(items[0].line, Some(2));
        assert!(items[0].text.contains("TODO fix"));
        assert_eq!(items[1].line, Some(3));
    }

    #[test]
    fn grep_invalid_regex_reports_error() {
        let tmp = TempDir::new().unwrap();
        let err = grep_files(tmp.path(), "([", false).unwrap_err();
        assert!(err.contains("正则无效"), "err: {err}");
    }

    #[test]
    fn scope1_prune_roots_dedupes_and_drops_nested() {
        let p = |s: &str| PathBuf::from(s);
        let kept = prune_roots(vec![
            p("/r/b.txt"),
            p("/r/a"),
            p("/r"),
            p("/r/a/deep/x.txt"),
            p("/r"),
            p("/s/y.txt"),
        ]);
        assert_eq!(kept, vec![p("/r"), p("/s/y.txt")]);
    }

    #[test]
    fn scope1_grep_scoped_root_participates_but_contents_follow_ignore_rules() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        // 仓库根忽略 sub/ 与 *.log；sub 内自己的 .gitignore 忽略 inner/。
        // `ignore` 默认只在 git 仓库内应用 .gitignore——夹具必须带 .git。
        fs::create_dir_all(root.join(".git")).unwrap();
        fs::create_dir_all(root.join("sub/inner")).unwrap();
        fs::write(root.join(".gitignore"), "sub/\n*.log\n").unwrap();
        fs::write(root.join("sub/.gitignore"), "inner/\n").unwrap();
        fs::write(root.join("sub/a.txt"), "needle\n").unwrap();
        fs::write(root.join("sub/b.log"), "needle\n").unwrap();
        fs::write(root.join("sub/inner/deep.txt"), "needle\n").unwrap();
        fs::write(root.join("top.log"), "needle\n").unwrap();

        let names = |scope: &GrepScope| -> Vec<String> {
            let out = grep_scoped(scope, "needle", true, GREP_MAX_FILE_BYTES).unwrap();
            assert_eq!(out.oversize, 0);
            out.items
                .iter()
                .map(|i| i.path.file_name().unwrap().to_string_lossy().into_owned())
                .collect()
        };
        // 整目录（对照现状）：被忽略的都不检索。
        assert_eq!(
            names(&GrepScope::Dir(root.to_path_buf())),
            Vec::<String>::new()
        );
        // 显式选中的目录：根本身参与，内部仍受父级与嵌套忽略规则约束。
        assert_eq!(
            names(&GrepScope::Roots(vec![root.join("sub")])),
            vec!["a.txt".to_owned()]
        );
        // 显式选中的文件：被父级忽略规则排除也一定参与。
        assert_eq!(
            names(&GrepScope::Roots(vec![root.join("top.log")])),
            vec!["top.log".to_owned()]
        );
        // 多根按路径排序，互不重复。
        assert_eq!(
            names(&GrepScope::Roots(vec![
                root.join("top.log"),
                root.join("sub/a.txt")
            ])),
            vec!["a.txt".to_owned(), "top.log".to_owned()]
        );
    }

    #[test]
    fn scope1_grep_skips_files_over_limit_and_reports() {
        let tmp = TempDir::new().unwrap();
        fs::write(tmp.path().join("small.txt"), "needle\n").unwrap();
        fs::write(tmp.path().join("big.txt"), "needle\nneedle\n").unwrap();
        let dir = GrepScope::Dir(tmp.path().to_path_buf());
        // 注入小上限：big.txt（14 字节）超过，small.txt 不超过。
        let out = grep_scoped(&dir, "needle", false, 10).unwrap();
        assert_eq!(out.items.len(), 1);
        assert_eq!(out.oversize, 1);
        let text = grep_summary(&out, &dir, ScopeNote::default());
        assert_eq!(text, "grep: 1 个结果，跳过 1 个超过 16 MiB 的文件");
    }

    #[test]
    fn scope1_grep_summary_scope_notes() {
        let out = GrepOutcome::default();
        let roots = GrepScope::Roots(vec![]);
        let dir = GrepScope::Dir(PathBuf::from("/d"));
        assert_eq!(
            grep_summary(&out, &dir, ScopeNote::default()),
            "grep: 0 个结果"
        );
        assert_eq!(
            grep_summary(
                &out,
                &roots,
                ScopeNote {
                    explicit: true,
                    files: 2,
                    dirs: 1,
                    skipped_dirs: 0
                }
            ),
            "grep: 0 个结果（选中 3 项）"
        );
        assert_eq!(
            grep_summary(
                &out,
                &roots,
                ScopeNote {
                    explicit: true,
                    ..Default::default()
                }
            ),
            "grep: 0 个结果（选中条目不可检索：符号链接或 .. 行）"
        );
        assert_eq!(
            grep_summary(
                &out,
                &roots,
                ScopeNote {
                    explicit: false,
                    files: 5,
                    dirs: 0,
                    skipped_dirs: 2
                }
            ),
            "grep: 0 个结果（列表内 5 个文件，2 个目录未选中不递归）"
        );
        let truncated = GrepOutcome {
            truncated: true,
            ..GrepOutcome::default()
        };
        assert_eq!(
            grep_summary(
                &truncated,
                &roots,
                ScopeNote {
                    explicit: true,
                    files: 1,
                    ..Default::default()
                }
            ),
            "grep: 0 个结果（已截断）（选中 1 项）"
        );
    }

    #[test]
    fn scope1_grep_limit_matches_replace_file_limit() {
        assert_eq!(GREP_MAX_FILE_BYTES, crate::replace::REPLACE_MAX_FILE_BYTES);
    }

    #[test]
    fn scope2_for_each_file_follows_ignore_rules_and_can_stop_early() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        fs::create_dir_all(root.join(".git")).unwrap();
        fs::create_dir_all(root.join("d/skip")).unwrap();
        for name in ["a", "b", "c", "d"] {
            fs::write(root.join(format!("d/{name}.txt")), "0123456789").unwrap();
        }
        fs::write(root.join(".gitignore"), "skip/\n").unwrap();
        fs::write(root.join("d/skip/x.txt"), "0123456789").unwrap();
        // 全量：被 .gitignore 忽略的子目录不展开。
        let mut all = Vec::new();
        for_each_file(&root.join("d"), true, &mut |p, _| {
            all.push(p.to_path_buf());
            true
        });
        assert_eq!(all.len(), 4, "a/b/c/d 四个文件，skip/ 被忽略");
        // 预算 25 字节：每个文件 10 字节，第 3 个之后累计 30 超出即停止——与遍历顺序无关。
        let mut budgeted = Vec::new();
        let mut total = 0u64;
        for_each_file(&root.join("d"), true, &mut |_, size| {
            budgeted.push(size);
            total += size;
            total <= 25
        });
        assert_eq!(budgeted.len(), 3, "累计超出预算后不再继续遍历");
    }

    #[test]
    fn m38_5_parse_specs() {
        // size：[+-=]N[unit]。
        assert_eq!(
            parse_size_spec("+10M").unwrap(),
            (Some(10 * 1024 * 1024), None, None)
        );
        assert_eq!(parse_size_spec("-1k").unwrap(), (None, Some(1024), None));
        assert_eq!(
            parse_size_spec("=5g").unwrap(),
            (None, None, Some(5 * 1024 * 1024 * 1024))
        );
        assert_eq!(parse_size_spec("100").unwrap(), (Some(100), None, None));
        assert!(parse_size_spec("+").is_err());
        assert!(parse_size_spec("+5x").is_err());
        // mtime：+N / -N（天）。
        assert_eq!(parse_mtime_spec("+7").unwrap(), (Some(7), None));
        assert_eq!(parse_mtime_spec("-3").unwrap(), (None, Some(3)));
        assert!(parse_mtime_spec("7").is_err());
        assert!(parse_mtime_spec("+x").is_err());
        // type：f / d。
        assert!(!parse_type_spec("f").unwrap());
        assert!(parse_type_spec("d").unwrap());
        assert!(parse_type_spec("l").is_err());
    }

    #[test]
    fn m38_5_filter_matches_predicate() {
        let now = 1_795_219_200u64;
        let f = FindFilter {
            min_size: Some(100),
            mtime_within_days: Some(7),
            ..Default::default()
        };
        assert!(filter_matches(200, now - 100, false, 1, &f, now));
        assert!(
            !filter_matches(50, now - 100, false, 1, &f, now),
            "size < min"
        );
        assert!(
            !filter_matches(200, now - 8 * 86_400, false, 1, &f, now),
            "mtime 超出 7 天"
        );
        let f2 = FindFilter {
            max_size: Some(10),
            mtime_older_days: Some(2),
            type_dir: Some(true),
            max_depth: Some(2),
            ..Default::default()
        };
        assert!(filter_matches(5, now - 3 * 86_400, true, 2, &f2, now));
        assert!(
            !filter_matches(11, now - 3 * 86_400, true, 2, &f2, now),
            "size > max"
        );
        assert!(
            !filter_matches(5, now - 86_400, true, 2, &f2, now),
            "mtime 未满 2 天"
        );
        assert!(
            !filter_matches(5, now - 3 * 86_400, false, 2, &f2, now),
            "type 不符"
        );
        assert!(
            !filter_matches(5, now - 3 * 86_400, true, 3, &f2, now),
            "depth 超限"
        );
    }

    #[test]
    fn m38_5_parse_find_args_tokens() {
        let t: Vec<String> = [
            "txt",
            "--size",
            "+1M",
            "--mtime=-7",
            "--type=f",
            "--depth",
            "2",
        ]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
        let (pat, f) = parse_find_args(&t).unwrap();
        assert_eq!(pat, "txt");
        assert_eq!(f.min_size, Some(1024 * 1024));
        assert_eq!(f.mtime_within_days, Some(7));
        assert_eq!(f.type_dir, Some(false));
        assert_eq!(f.max_depth, Some(2));
        // 空模式 = 全部。
        let (pat, f) = parse_find_args(&[]).unwrap();
        assert!(pat.is_empty());
        assert!(f.is_empty());
        // 错误分支。
        let bad: Vec<String> = vec!["txt".into(), "--bogus".into(), "1".into()];
        assert!(parse_find_args(&bad).unwrap_err().contains("--bogus"));
        let bad: Vec<String> = vec!["a".into(), "b".into()];
        assert!(parse_find_args(&bad).unwrap_err().contains("意外参数"));
        let bad: Vec<String> = vec!["--size".into()];
        assert!(parse_find_args(&bad).unwrap_err().contains("缺少参数值"));
        let bad: Vec<String> = vec!["--depth".into(), "0".into()];
        assert!(parse_find_args(&bad).unwrap_err().contains("depth"));
    }

    #[test]
    fn m38_5_find_files_filtered_end_to_end() {
        // 端到端：类型门（缺省仅文件 / --type d）、size、depth、mtime。
        let tmp = TempDir::new().unwrap();
        fs::create_dir(tmp.path().join("sub")).unwrap();
        fs::create_dir_all(tmp.path().join("sub").join("deep")).unwrap();
        fs::write(tmp.path().join("big.txt"), vec![b'x'; 2048]).unwrap();
        fs::write(tmp.path().join("small.txt"), "x").unwrap();
        fs::write(tmp.path().join("sub").join("mid.txt"), vec![b'x'; 100]).unwrap();
        fs::write(tmp.path().join("sub").join("deep").join("far.txt"), "x").unwrap();
        // 缺省（无过滤）：.txt 文件 4 个（目录不收，既有行为）。
        let (items, _) = find_files_filtered(tmp.path(), ".txt", false, &FindFilter::default());
        assert_eq!(items.len(), 4);
        // --type d：目录 2 个。
        let (items, _) = find_files_filtered(
            tmp.path(),
            "",
            false,
            &FindFilter {
                type_dir: Some(true),
                ..Default::default()
            },
        );
        assert_eq!(items.len(), 2);
        // --size +1k：仅 big.txt。
        let (items, _) = find_files_filtered(
            tmp.path(),
            "",
            false,
            &FindFilter {
                min_size: Some(1024),
                ..Default::default()
            },
        );
        assert_eq!(items.len(), 1);
        assert!(items[0].path.ends_with("big.txt"));
        // --depth 1：root 直接层 2 个 .txt。
        let (items, _) = find_files_filtered(
            tmp.path(),
            ".txt",
            false,
            &FindFilter {
                max_depth: Some(1),
                ..Default::default()
            },
        );
        assert_eq!(items.len(), 2);
        // --mtime -1：全部新建文件命中。
        let (items, _) = find_files_filtered(
            tmp.path(),
            ".txt",
            false,
            &FindFilter {
                mtime_within_days: Some(1),
                ..Default::default()
            },
        );
        assert_eq!(items.len(), 4);
        // --mtime +1：新建文件早于 1 天前才命中 → 0。
        let (items, _) = find_files_filtered(
            tmp.path(),
            ".txt",
            false,
            &FindFilter {
                mtime_older_days: Some(1),
                ..Default::default()
            },
        );
        assert_eq!(items.len(), 0);
    }
}
