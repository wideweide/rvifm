//! `:replace`（REPLACE）：对当前列表中的文件条目执行正则替换——纯逻辑层。
//!
//! 本模块不依赖 ratatui / AppState：参数解析、目标文件预检与读入、匹配计划、
//! 应用与写盘都在这里，便于单测。目标列表的收集需要读 `AppState`，放在
//! `crate::app::replace`。行为契约见 `docs/COMMAND-CONTRACT.md` §10；
//! 匹配语义与 `:grep` 同口径（`crate::search::grep_files`）：大小写敏感正则、
//! 逐行匹配、含 NUL / 非 UTF-8 文件跳过。

use std::collections::{BTreeSet, HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};

/// 单文件上限：超过即跳过（计入跳过数量）。
pub const REPLACE_MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;
/// 目标文件总大小上限：超过拒绝执行（提示缩小范围）。
pub const REPLACE_MAX_TOTAL_BYTES: u64 = 128 * 1024 * 1024;

/// `:replace` 参数用法提示（解析失败的错误文案）。
const USAGE: &str = "用法: :replace /模式/替换/（或无参数进入交互输入）";

/// 会话发生在哪种列表（决定目标来源、替换后的刷新与查看区接入方式）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplaceContext {
    /// 目录列表（焦点 pane）：`= ` 过滤 / `t` 标记 / `v` 可视选择。
    Pane,
    /// 静态结果视图（本地 `:find`；远端结果整体跳过）。
    Results,
    /// frecency 面板。
    Frecency,
    /// 搜索结果视图（`O` / 本地 `:grep`）。
    LiveFind,
}

/// 解析 `/pattern/replacement/`：pattern 为第一个与第二个未转义 `/` 之间的
/// 文本，replacement 为其后到结尾 `/` 的文本（结尾 `/` 可省略，可含 `/`）；
/// `\/` 为字面 `/`。纯函数便于测试。
pub fn parse_replace_args(arg: &str) -> Result<(String, String), String> {
    let body = arg
        .trim()
        .strip_prefix('/')
        .ok_or_else(|| USAGE.to_owned())?;
    let mut chars = body.chars().peekable();
    let pattern = scan_until_delimiter(&mut chars).ok_or_else(|| USAGE.to_owned())?;
    let mut replacement = String::new();
    let mut closed = false;
    while let Some(c) = chars.next() {
        if closed {
            // 结尾分隔符之后还有内容——形式不符。
            return Err(USAGE.to_owned());
        }
        match c {
            '\\' => push_escaped(&mut replacement, &mut chars),
            '/' => closed = true,
            _ => replacement.push(c),
        }
    }
    if pattern.is_empty() {
        return Err("正则无效: 模式为空".to_owned());
    }
    Ok((pattern, replacement))
}

/// 读到下一个未转义 `/` 为止（该分隔符被消费）；读到末尾没有分隔符返回 None。
fn scan_until_delimiter(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Option<String> {
    let mut out = String::new();
    while let Some(c) = chars.next() {
        match c {
            '\\' => push_escaped(&mut out, chars),
            '/' => return Some(out),
            _ => out.push(c),
        }
    }
    None
}

/// `\/` → 字面 `/`；其余转义原样保留（`\\`、`\d`、`\$` 等交给正则 / 展开）。
fn push_escaped(out: &mut String, chars: &mut std::iter::Peekable<std::str::Chars<'_>>) {
    match chars.next() {
        Some('/') => out.push('/'),
        Some(n) => {
            out.push('\\');
            out.push(n);
        }
        None => out.push('\\'),
    }
}

/// 目标条目被跳过的原因（COMMAND-CONTRACT §10.3）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipReason {
    Dir,
    Symlink,
    Missing,
    Unreadable,
    Binary,
    NonUtf8,
    TooLarge,
    /// 远端条目（SFTP/FTP/WebDAV）——本批次不支持远端文件内容替换。
    Remote,
    /// 归档内成员（AGENTS §5.1 归档只读）。
    Archive,
}

/// 跳过计数（状态栏汇总）。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SkipCounts {
    pub dirs: usize,
    pub symlinks: usize,
    pub missing: usize,
    pub unreadable: usize,
    pub binary: usize,
    pub non_utf8: usize,
    pub too_large: usize,
    pub remote: usize,
    pub archive: usize,
}

impl SkipCounts {
    pub fn add(&mut self, reason: SkipReason) {
        match reason {
            SkipReason::Dir => self.dirs += 1,
            SkipReason::Symlink => self.symlinks += 1,
            SkipReason::Missing => self.missing += 1,
            SkipReason::Unreadable => self.unreadable += 1,
            SkipReason::Binary => self.binary += 1,
            SkipReason::NonUtf8 => self.non_utf8 += 1,
            SkipReason::TooLarge => self.too_large += 1,
            SkipReason::Remote => self.remote += 1,
            SkipReason::Archive => self.archive += 1,
        }
    }

    pub fn total(&self) -> usize {
        self.dirs
            + self.symlinks
            + self.missing
            + self.unreadable
            + self.binary
            + self.non_utf8
            + self.too_large
            + self.remote
            + self.archive
    }

    /// 汇总文案（只列非零项）。
    pub fn summary(&self) -> String {
        let parts: Vec<String> = [
            (self.dirs, "目录"),
            (self.symlinks, "符号链接"),
            (self.missing, "不存在"),
            (self.unreadable, "不可读"),
            (self.binary, "二进制"),
            (self.non_utf8, "非 UTF-8"),
            (self.too_large, "过大"),
            (self.remote, "远端"),
            (self.archive, "归档内"),
        ]
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, label)| format!("{label} {n}"))
        .collect();
        format!("跳过条目 {}（{}）", self.total(), parts.join("、"))
    }
}

/// 本地目标文件的预检与读入结果。
pub enum LoadOutcome {
    Loaded(ReplaceFile),
    Skipped(SkipReason),
}

/// 本地文件预检 + 读入（COMMAND-CONTRACT §10.3 的逐文件判定）：
/// 符号链接（不跟随）/ 目录 / 过大 / 不可读 / 二进制（含 NUL）/ 非 UTF-8。
pub fn load_file(path: &Path) -> LoadOutcome {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return LoadOutcome::Skipped(SkipReason::Missing);
    };
    if meta.file_type().is_symlink() {
        return LoadOutcome::Skipped(SkipReason::Symlink);
    }
    if meta.is_dir() {
        return LoadOutcome::Skipped(SkipReason::Dir);
    }
    if meta.len() > REPLACE_MAX_FILE_BYTES {
        return LoadOutcome::Skipped(SkipReason::TooLarge);
    }
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(_) => return LoadOutcome::Skipped(SkipReason::Unreadable),
    };
    if bytes.contains(&0u8) {
        return LoadOutcome::Skipped(SkipReason::Binary); // 二进制（含 NUL）跳过，同 :grep
    }
    match String::from_utf8(bytes) {
        Ok(text) => LoadOutcome::Loaded(ReplaceFile::new(path, text)),
        Err(_) => LoadOutcome::Skipped(SkipReason::NonUtf8),
    }
}

/// 行切片 = 行内容 + 行尾符（`\r\n` / `\n` / 无）；返回 (行内容, 行内容字节长)。
fn split_piece(piece: &str) -> (&str, usize) {
    let content = piece
        .strip_suffix("\r\n")
        .or_else(|| piece.strip_suffix('\n'))
        .unwrap_or(piece);
    (content, content.len())
}

fn split_lines(text: &str) -> Vec<String> {
    if text.is_empty() {
        Vec::new()
    } else {
        text.split_inclusive('\n').map(str::to_owned).collect()
    }
}

/// 会话中的一个目标文件：内容按行切片（保留行尾符，CRLF / LF / 混用原样回写）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplaceFile {
    pub path: PathBuf,
    /// 进入会话时的原始字节（撤销还原用）。
    pub original: Vec<u8>,
    pieces: Vec<String>,
}

impl ReplaceFile {
    pub fn new(path: &Path, text: String) -> Self {
        let original = text.as_bytes().to_vec();
        Self {
            path: path.to_path_buf(),
            original,
            pieces: split_lines(&text),
        }
    }

    pub fn line_count(&self) -> usize {
        self.pieces.len()
    }

    /// 第 n 行（1-based）内容，不含行尾符。
    pub fn line_content(&self, line: usize) -> Option<&str> {
        self.pieces
            .get(line.checked_sub(1)?)
            .map(|p| split_piece(p).0)
    }

    /// 当前完整内容（内存态；写盘即用它）。
    pub fn content(&self) -> String {
        self.pieces.concat()
    }

    /// 把第 n 行内容的 [start, end) 换成 new_text 后的**行片**（含原行尾符；不改自身）。
    fn piece_with_spliced(
        &self,
        line: usize,
        start: usize,
        end: usize,
        new_text: &str,
    ) -> Option<String> {
        splice_piece(self.pieces.get(line.checked_sub(1)?)?, start, end, new_text)
    }

    /// 把若干行（0-based 行片下标）换成给定行片后的完整内容（不改自身）。
    fn content_with(&self, changed: &HashMap<usize, String>) -> String {
        let len = self.pieces.iter().map(String::len).sum::<usize>();
        let mut out = String::with_capacity(len + 64);
        for (idx, piece) in self.pieces.iter().enumerate() {
            match changed.get(&idx) {
                Some(new_piece) => out.push_str(new_piece),
                None => out.push_str(piece),
            }
        }
        out
    }
}

/// 行片 = 行内容 + 行尾符。把行内容的 [start, end) 换成 new_text，行尾符原样保留。
fn splice_piece(piece: &str, start: usize, end: usize, new_text: &str) -> Option<String> {
    let (content, content_len) = split_piece(piece);
    if start > end || !content.is_char_boundary(start) || !content.is_char_boundary(end) {
        return None;
    }
    let mut out = String::with_capacity(piece.len() + new_text.len());
    out.push_str(&content[..start]);
    out.push_str(new_text);
    out.push_str(&content[end..]);
    out.push_str(&piece[content_len..]);
    Some(out)
}

/// 匹配在当前行内容内的字节区间：进入会话时的区间 + 偏移（同行先前替换累计）。
fn shifted_span(start: usize, end: usize, shift: i64) -> (usize, usize) {
    let s = (start as i64 + shift).max(0) as usize;
    let e = (end as i64 + shift).max(s as i64) as usize;
    (s, e)
}

/// 目标条目：文件路径 + 可选的行限定（`:grep` 结果 = 文件:行）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplaceTarget {
    pub path: PathBuf,
    /// Some(n) = 仅替换第 n 行（1-based）；None = 整个文件。
    pub line: Option<usize>,
    /// `:grep` 结果条目下标（`LiveFindState.all` 下标，替换后刷新列表用）。
    pub entry: Option<usize>,
}

/// 一处待确认的匹配（「处」= 单个匹配出现位置）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchItem {
    pub file: usize,
    /// 1-based 行号。
    pub line: usize,
    /// 匹配在行内容内的字节区间 [start, end)（进入会话时的内容）。
    pub start: usize,
    pub end: usize,
    /// 进入会话时算好的替换文本（捕获组已展开）。
    pub replaced: String,
    /// 进入会话时的匹配原文（`u` 撤回时写回）。
    pub matched: String,
    pub entry: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemState {
    Pending,
    Replaced,
    Skipped,
    Failed,
}

/// 写盘函数（测试注入计数 / 失败用）。
type WriteFn = fn(&Path, &[u8]) -> io::Result<()>;

/// 一次 `:replace` 会话：目标文件 + 待确认的匹配处 + 进度。
pub struct ReplaceSession {
    pub pattern: String,
    pub replacement: String,
    regex: regex::Regex,
    pub files: Vec<ReplaceFile>,
    pub items: Vec<MatchItem>,
    pub states: Vec<ItemState>,
    /// 下一处待确认的 items 下标。
    pub cursor: usize,
    /// (文件下标, 行号) → 同一行上已替换引起的字节偏移累计。
    deltas: HashMap<(usize, usize), i64>,
    pub skipped: SkipCounts,
    writer: WriteFn,
}

impl std::fmt::Debug for ReplaceSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReplaceSession")
            .field("pattern", &self.pattern)
            .field("files", &self.files.len())
            .field("items", &self.items.len())
            .field("cursor", &self.cursor)
            .finish()
    }
}

impl ReplaceSession {
    /// 编译正则、读入目标文件并计算全部匹配处。目标按传入顺序，文件内按
    /// （行号, 列）排序；同一 (文件, 行) 重复出现只计一次。
    pub fn new(
        pattern: &str,
        replacement: &str,
        targets: &[ReplaceTarget],
        mut skipped: SkipCounts,
    ) -> Result<Self, String> {
        let regex = regex::Regex::new(pattern).map_err(|e| format!("正则无效: {e}"))?;
        let mut files: Vec<ReplaceFile> = Vec::new();
        let mut file_index: HashMap<PathBuf, usize> = HashMap::new();
        let mut planner = Planner {
            regex: &regex,
            replacement,
            seen_lines: HashSet::new(),
            items: Vec::new(),
        };
        let mut total_bytes: u64 = 0;

        for target in targets {
            let file = match file_index.get(&target.path) {
                Some(&i) => i,
                None => {
                    // 先按元数据计总量再读入——绝不读入超过上限的内容。
                    total_bytes += std::fs::symlink_metadata(&target.path)
                        .map(|m| m.len())
                        .unwrap_or(0);
                    if total_bytes > REPLACE_MAX_TOTAL_BYTES {
                        return Err(format!(
                            "目标文件总大小超过 {} MiB，请缩小范围",
                            REPLACE_MAX_TOTAL_BYTES / (1024 * 1024)
                        ));
                    }
                    let loaded = match load_file(&target.path) {
                        LoadOutcome::Loaded(f) => f,
                        LoadOutcome::Skipped(reason) => {
                            skipped.add(reason);
                            continue;
                        }
                    };
                    files.push(loaded);
                    file_index.insert(target.path.clone(), files.len() - 1);
                    files.len() - 1
                }
            };
            match target.line {
                // 行限定：只看该行。
                Some(line) => planner.plan_line(&files[file], file, line, target.entry),
                None => {
                    for line in 1..=files[file].line_count() {
                        planner.plan_line(&files[file], file, line, None);
                    }
                }
            }
        }

        let items = planner.items;
        let states = vec![ItemState::Pending; items.len()];
        Ok(Self {
            pattern: pattern.to_owned(),
            replacement: replacement.to_owned(),
            regex,
            files,
            items,
            states,
            cursor: 0,
            deltas: HashMap::new(),
            skipped,
            writer: |path, bytes| std::fs::write(path, bytes),
        })
    }

    /// 测试注入写盘函数（计数 / 模拟失败）。
    #[cfg(test)]
    pub(crate) fn set_writer(&mut self, writer: WriteFn) {
        self.writer = writer;
    }

    pub fn total(&self) -> usize {
        self.items.len()
    }

    pub fn is_done(&self) -> bool {
        self.cursor >= self.items.len()
    }

    /// 含当前在内的剩余处数（`a` 二次确认的数量）。
    pub fn remaining(&self) -> usize {
        self.items.len().saturating_sub(self.cursor)
    }

    pub fn current(&self) -> Option<&MatchItem> {
        self.items.get(self.cursor)
    }

    /// 当前的 `file:line` 文案（file 取文件名；无文件名时取完整路径）。
    pub fn current_position(&self) -> Option<(String, usize)> {
        let item = self.current()?;
        let file = self.files.get(item.file)?;
        let name = file
            .path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| file.path.display().to_string());
        Some((name, item.line))
    }

    /// 当前处的文件路径（查看区 / 列表光标定位用）。
    pub fn current_path(&self) -> Option<&Path> {
        self.files
            .get(self.current()?.file)
            .map(|f| f.path.as_path())
    }

    /// 当前处匹配在当前行内容内的字节区间 [start, end)——已计入同行先前
    /// 替换造成的偏移；会话结束或文件不可得时为 None。
    pub fn current_span(&self) -> Option<(usize, usize)> {
        let item = self.current()?;
        Some(shifted_span(item.start, item.end, self.shift_of(item)))
    }

    /// 该处所在行已累计的字节偏移（同行先前的替换造成）。
    fn shift_of(&self, item: &MatchItem) -> i64 {
        self.deltas
            .get(&(item.file, item.line))
            .copied()
            .unwrap_or(0)
    }

    /// 当前处所在行的内容（不含行尾符）。
    pub fn current_line(&self) -> Option<&str> {
        let item = self.current()?;
        self.files.get(item.file)?.line_content(item.line)
    }

    /// `y`：替换当前处并写盘，前进到下一处待确认的匹配。写入失败记为失败并同样前进。
    pub fn yes(&mut self) -> io::Result<()> {
        if self.is_done() {
            return Ok(());
        }
        let result = self.apply(self.cursor);
        self.cursor += 1;
        self.advance();
        result
    }

    /// `n`：跳过当前处，前进到下一处待确认的匹配。
    pub fn no(&mut self) {
        if let Some(state) = self.states.get_mut(self.cursor)
            && *state == ItemState::Pending
        {
            *state = ItemState::Skipped;
        }
        self.advance();
    }

    /// 光标停在下一处待确认的匹配上：越过已处理的（跳过 / 已替换 / 失败）。
    fn advance(&mut self) {
        while self
            .states
            .get(self.cursor)
            .is_some_and(|state| *state != ItemState::Pending)
        {
            self.cursor += 1;
        }
    }

    /// `u`：撤回最近一处已替换的匹配——写回匹配原文，该处回到待确认，光标停在
    /// 它上面。Ok(false) = 没有可撤回的替换（状态不变）；Err = 写盘失败（该处
    /// 保持已替换）。
    pub fn undo_last_replaced(&mut self) -> io::Result<bool> {
        let Some(idx) = self
            .states
            .iter()
            .rposition(|state| *state == ItemState::Replaced)
        else {
            return Ok(false);
        };
        let item = self.items.get(idx).cloned().ok_or_else(invalid)?;
        // 替换总是按下标递增应用，所以被撤回处是它所在行最后一处已替换的匹配，
        // 同一行上其余已替换的都在它左边。它现在的位置 = 原始位置 +（该行累计
        // 偏移 − 它自己的偏移），长度 = 替换文本长度。
        let own = item.replaced.len() as i64 - (item.end - item.start) as i64;
        let (start, _) = shifted_span(item.start, item.end, self.shift_of(&item) - own);
        let end = start + item.replaced.len();
        let file = self.files.get(item.file).ok_or_else(invalid)?;
        let new_piece = file
            .piece_with_spliced(item.line, start, end, &item.matched)
            .ok_or_else(invalid)?;
        let mut changed = HashMap::new();
        changed.insert(item.line - 1, new_piece);
        let content = file.content_with(&changed);
        self.write_back(item.file, &content, changed)?;
        *self.deltas.entry((item.file, item.line)).or_default() -=
            item.replaced.len() as i64 - (item.end - item.start) as i64;
        self.states[idx] = ItemState::Pending;
        self.cursor = idx;
        Ok(true)
    }

    /// `a`：替换全部剩余（含当前）。按文件分组——各处先在内存里改完，每个文件
    /// 只写一次盘；某文件写失败时该文件本次全部待替换处记为失败，其余文件照常。
    pub fn apply_rest(&mut self) {
        let mut by_file: Vec<(usize, Vec<usize>)> = Vec::new();
        for idx in self.cursor..self.items.len() {
            if self.states.get(idx) != Some(&ItemState::Pending) {
                continue;
            }
            let file = self.items[idx].file;
            match by_file.iter_mut().find(|(f, _)| *f == file) {
                Some((_, idxs)) => idxs.push(idx),
                None => by_file.push((file, vec![idx])),
            }
        }
        for (file_idx, idxs) in by_file {
            if self.apply_batch(file_idx, &idxs).is_err() {
                for &idx in &idxs {
                    self.states[idx] = ItemState::Failed;
                }
            }
        }
        self.cursor = self.items.len();
    }

    /// 应用第 idx 处：只改该行的行片 → 整文件写盘 → 成功才改内存。
    fn apply(&mut self, idx: usize) -> io::Result<()> {
        let item = self.items.get(idx).cloned().ok_or_else(invalid)?;
        if self.states.get(idx) != Some(&ItemState::Pending) {
            return Ok(()); // 已处理过：幂等
        }
        let (start, end) = shifted_span(item.start, item.end, self.shift_of(&item));
        let file = self.files.get(item.file).ok_or_else(invalid)?;
        let new_piece = file
            .piece_with_spliced(item.line, start, end, &item.replaced)
            .ok_or_else(invalid)?;
        let mut changed = HashMap::new();
        changed.insert(item.line - 1, new_piece);
        let content = file.content_with(&changed);
        if let Err(e) = self.write_back(item.file, &content, changed) {
            self.states[idx] = ItemState::Failed;
            return Err(e);
        }
        *self.deltas.entry((item.file, item.line)).or_default() +=
            item.replaced.len() as i64 - (item.end - item.start) as i64;
        self.states[idx] = ItemState::Replaced;
        Ok(())
    }

    /// 一次写盘应用同一文件的多处：行片先在内存里改好 → 写一次盘 → 成功才落地。
    fn apply_batch(&mut self, file_idx: usize, idxs: &[usize]) -> io::Result<()> {
        let file = self.files.get(file_idx).ok_or_else(invalid)?;
        let mut changed: HashMap<usize, String> = HashMap::new();
        // 同一行的多处依次累加偏移（以本次之前已有的偏移为起点）。
        let mut shift_on_line: HashMap<usize, i64> = HashMap::new();
        for &idx in idxs {
            let item = self.items.get(idx).ok_or_else(invalid)?;
            let shift = self.shift_of(item) + shift_on_line.get(&item.line).copied().unwrap_or(0);
            let (start, end) = shifted_span(item.start, item.end, shift);
            let current = match changed.get(&(item.line - 1)) {
                Some(piece) => piece.as_str(),
                None => file
                    .pieces
                    .get(item.line - 1)
                    .map(String::as_str)
                    .ok_or_else(invalid)?,
            };
            let new_piece =
                splice_piece(current, start, end, &item.replaced).ok_or_else(invalid)?;
            *shift_on_line.entry(item.line).or_default() +=
                item.replaced.len() as i64 - (item.end - item.start) as i64;
            changed.insert(item.line - 1, new_piece);
        }
        let content = file.content_with(&changed);
        self.write_back(file_idx, &content, changed)?;
        for (line, shift) in shift_on_line {
            *self.deltas.entry((file_idx, line)).or_default() += shift;
        }
        for &idx in idxs {
            self.states[idx] = ItemState::Replaced;
        }
        Ok(())
    }

    /// 整文件写盘；成功才把改好的行片落到内存——失败时两者保持一致。失败时
    /// 尽力用内存态（= 上次成功写盘的内容）回写，避免 O_TRUNC 后留下半截文件。
    fn write_back(
        &mut self,
        file_idx: usize,
        content: &str,
        changed: HashMap<usize, String>,
    ) -> io::Result<()> {
        let file = self.files.get(file_idx).ok_or_else(invalid)?;
        if let Err(e) = (self.writer)(&file.path, content.as_bytes()) {
            let fallback = file.content();
            let _ = (self.writer)(&file.path, fallback.as_bytes());
            return Err(e);
        }
        let file = &mut self.files[file_idx];
        for (idx, piece) in changed {
            file.pieces[idx] = piece;
        }
        Ok(())
    }

    pub fn count(&self, state: ItemState) -> usize {
        self.states.iter().filter(|s| **s == state).count()
    }

    pub fn replaced_count(&self) -> usize {
        self.count(ItemState::Replaced)
    }

    pub fn failed_count(&self) -> usize {
        self.count(ItemState::Failed)
    }

    pub fn skipped_count(&self) -> usize {
        self.count(ItemState::Skipped)
    }

    /// 仍有「已替换」匹配的文件下标（升序）——「被改文件」以此为准：
    /// 写失败、或替换已被撤回的文件不算被改。
    fn touched_indexes(&self) -> BTreeSet<usize> {
        self.items
            .iter()
            .zip(&self.states)
            .filter(|(_, state)| **state == ItemState::Replaced)
            .map(|(item, _)| item.file)
            .collect()
    }

    /// 本会话内被改动的文件数。
    pub fn replaced_file_count(&self) -> usize {
        self.touched_indexes().len()
    }

    /// 被改文件的 (路径, 原始字节)——撤销记录用。
    pub fn touched_files(&self) -> Vec<(PathBuf, Vec<u8>)> {
        self.touched_indexes()
            .into_iter()
            .filter_map(|idx| {
                self.files
                    .get(idx)
                    .map(|f| (f.path.clone(), f.original.clone()))
            })
            .collect()
    }

    /// 某处所在行的当前内容（替换后刷新 grep 结果条目用）。
    pub fn line_after(&self, item: &MatchItem) -> Option<String> {
        self.files
            .get(item.file)?
            .line_content(item.line)
            .map(str::to_owned)
    }

    /// 某处所在行当前是否仍匹配 pattern（None = 文件或行已不可得）。
    pub fn line_still_matches(&self, item: &MatchItem) -> Option<bool> {
        let line = self.files.get(item.file)?.line_content(item.line)?;
        Some(self.regex.is_match(line))
    }

    /// 状态栏汇总。
    pub fn summary(&self) -> String {
        let mut text = format!(
            "已替换 {} 处（{} 个文件）",
            self.replaced_count(),
            self.replaced_file_count()
        );
        if self.skipped_count() > 0 {
            text.push_str(&format!("，跳过 {} 处", self.skipped_count()));
        }
        if self.failed_count() > 0 {
            text.push_str(&format!("，失败 {} 处", self.failed_count()));
        }
        if self.skipped.total() > 0 {
            text.push('；');
            text.push_str(&self.skipped.summary());
        }
        text
    }
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "替换位置已失效")
}

/// 计划阶段的累加器：逐行找出匹配处，替换文本（捕获组展开）在进入会话时算定。
struct Planner<'a> {
    regex: &'a regex::Regex,
    replacement: &'a str,
    /// 同一 (文件, 行) 的重复目标只计一次。
    seen_lines: HashSet<(usize, usize)>,
    items: Vec<MatchItem>,
}

impl Planner<'_> {
    fn plan_line(
        &mut self,
        file: &ReplaceFile,
        file_idx: usize,
        line: usize,
        entry: Option<usize>,
    ) {
        let Some(content) = file.line_content(line) else {
            return; // 行号已超出当前内容（grep 之后文件变短）
        };
        if !self.seen_lines.insert((file_idx, line)) {
            return;
        }
        for caps in self.regex.captures_iter(content) {
            let whole = caps.get(0).expect("第 0 组恒存在");
            let mut replaced = String::new();
            caps.expand(self.replacement, &mut replaced);
            self.items.push(MatchItem {
                file: file_idx,
                line,
                start: whole.start(),
                end: whole.end(),
                replaced,
                matched: whole.as_str().to_owned(),
                entry,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replace2_parse_args() {
        // 基本 / 结尾分隔符可省略 / replacement 可含 /。
        assert_eq!(
            parse_replace_args("/foo/bar/"),
            Ok(("foo".to_owned(), "bar".to_owned()))
        );
        assert_eq!(
            parse_replace_args("/foo/bar"),
            Ok(("foo".to_owned(), "bar".to_owned()))
        );
        assert_eq!(
            parse_replace_args("  /a b/c d/  "),
            Ok(("a b".to_owned(), "c d".to_owned()))
        );
        assert_eq!(
            parse_replace_args("/foo/a\\/b/"),
            Ok(("foo".to_owned(), "a/b".to_owned()))
        );
        // `\/` 字面斜杠；`\\` 保留给正则；`\d` 保留。
        assert_eq!(
            parse_replace_args("/a\\/b/x/"),
            Ok(("a/b".to_owned(), "x".to_owned()))
        );
        assert_eq!(
            parse_replace_args("/\\\\d+/n/"),
            Ok(("\\\\d+".to_owned(), "n".to_owned()))
        );
        assert_eq!(
            parse_replace_args("/\\d+/N/"),
            Ok(("\\d+".to_owned(), "N".to_owned()))
        );
        // 空替换 = 删除匹配。
        assert_eq!(
            parse_replace_args("/foo//"),
            Ok(("foo".to_owned(), String::new()))
        );
    }

    #[test]
    fn replace2_parse_args_rejects_malformed() {
        for bad in ["", "foo bar", "/only", "//x/", "/a/b/extra"] {
            assert!(parse_replace_args(bad).is_err(), "{bad:?} 应报错");
        }
        assert!(parse_replace_args("//x/").unwrap_err().contains("模式为空"));
    }

    #[test]
    fn replace4_capture_groups() {
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("a.txt");
        std::fs::write(&path, "key=value\n").unwrap();
        let targets = [ReplaceTarget {
            path: path.clone(),
            line: None,
            entry: None,
        }];
        for (replacement, want) in [
            ("$1:$2", "key:value"),
            ("${2}<-${1}", "value<-key"),
            ("[$$1]", "[$1]"),
        ] {
            let mut session = ReplaceSession::new(
                "(\\w+)=(\\w+)",
                replacement,
                &targets,
                SkipCounts::default(),
            )
            .unwrap();
            assert_eq!(session.total(), 1);
            session.apply_rest();
            assert_eq!(std::fs::read_to_string(&path).unwrap(), format!("{want}\n"));
            // 还原，供下一轮。
            std::fs::write(&path, "key=value\n").unwrap();
        }
    }

    #[test]
    fn replace4_preserves_crlf_and_permissions() {
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("crlf.txt");
        // 混合行尾：首行 CRLF、次行 LF、末行 CRLF。
        std::fs::write(&path, b"aa x\r\nbb x\ncc x\r\n").unwrap();
        // Unix：设成 0o640，验证替换写盘后权限位保持不变。
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(&path).unwrap().permissions();
            perms.set_mode(0o640);
            std::fs::set_permissions(&path, perms).unwrap();
        }

        let targets = [ReplaceTarget {
            path: path.clone(),
            line: None,
            entry: None,
        }];
        let mut session = ReplaceSession::new("x", "yy", &targets, SkipCounts::default()).unwrap();
        assert_eq!(session.total(), 3, "三行各一处");
        session.apply_rest();
        assert_eq!(std::fs::read(&path).unwrap(), b"aa yy\r\nbb yy\ncc yy\r\n");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o640
            );
        }
    }

    #[test]
    fn replace2_same_line_multiple_matches_shift() {
        // 同一行多处：替换文本长度变化后，后续处的位置按偏移累计对齐。
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("m.txt");
        std::fs::write(&path, "a a a a\n").unwrap();
        let targets = [ReplaceTarget {
            path: path.clone(),
            line: None,
            entry: None,
        }];
        let mut session = ReplaceSession::new("a", "xyz", &targets, SkipCounts::default()).unwrap();
        assert_eq!(session.total(), 4);
        // y n y → 第 1、3 处被替换。
        session.yes().unwrap();
        session.no();
        session.yes().unwrap();
        assert_eq!(session.cursor, 3);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "xyz a xyz a\n");
        session.no();
        assert!(session.is_done());
        assert_eq!(session.replaced_count(), 2);
        assert_eq!(session.skipped_count(), 2);
        assert_eq!(session.summary(), "已替换 2 处（1 个文件），跳过 2 处");

        // 还原后新会话全部替换。
        std::fs::write(&path, "a a a a\n").unwrap();
        let mut session = ReplaceSession::new("a", "xyz", &targets, SkipCounts::default()).unwrap();
        assert_eq!(session.total(), 4);
        session.apply_rest();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "xyz xyz xyz xyz\n");
        assert_eq!(session.replaced_count(), 4);
        // 撤销记录：被改文件 + 原始字节。
        assert_eq!(
            session.touched_files(),
            vec![(path.clone(), b"a a a a\n".to_vec())]
        );
    }

    fn target(path: &Path) -> ReplaceTarget {
        ReplaceTarget {
            path: path.to_path_buf(),
            line: None,
            entry: None,
        }
    }

    thread_local! {
        static WRITES: std::cell::RefCell<Vec<PathBuf>> =
            const { std::cell::RefCell::new(Vec::new()) };
        static FAIL_FOR: std::cell::RefCell<Option<String>> =
            const { std::cell::RefCell::new(None) };
    }

    fn counting_writer(path: &Path, bytes: &[u8]) -> io::Result<()> {
        WRITES.with(|w| w.borrow_mut().push(path.to_path_buf()));
        std::fs::write(path, bytes)
    }

    /// 文件名等于 FAIL_FOR 的写盘注入失败（其余照常）。
    fn failing_writer(path: &Path, bytes: &[u8]) -> io::Result<()> {
        let fail = FAIL_FOR.with(|f| {
            f.borrow().as_deref() == path.file_name().map(|s| s.to_string_lossy()).as_deref()
        });
        if fail {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "injected"));
        }
        std::fs::write(path, bytes)
    }

    fn writes() -> usize {
        WRITES.with(|w| w.borrow().len())
    }

    fn reset_writes() {
        WRITES.with(|w| w.borrow_mut().clear());
    }

    #[test]
    fn replace_conf_a_single_write_per_file() {
        // 全部替换：每个文件只写一次盘；逐处 y 仍是每处一次。
        let tmp = tempfile::TempDir::new().unwrap();
        let a = tmp.path().join("a.txt");
        let b = tmp.path().join("b.txt");
        std::fs::write(&a, "x x\nx\n").unwrap();
        std::fs::write(&b, "x x x\n").unwrap();
        let targets = [target(&a), target(&b)];
        let mut session = ReplaceSession::new("x", "yy", &targets, SkipCounts::default()).unwrap();
        assert_eq!(session.total(), 6);
        session.set_writer(counting_writer);
        session.apply_rest();
        assert_eq!(writes(), 2, "两个文件各写一次");
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "yy yy\nyy\n");
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "yy yy yy\n");
        assert_eq!(session.replaced_count(), 6);

        // 还原后逐处 y：每处一次写盘。
        std::fs::write(&a, "x x\nx\n").unwrap();
        std::fs::write(&b, "x x x\n").unwrap();
        reset_writes();
        let mut session = ReplaceSession::new("x", "yy", &targets, SkipCounts::default()).unwrap();
        session.set_writer(counting_writer);
        session.yes().unwrap();
        session.yes().unwrap();
        assert_eq!(writes(), 2, "逐处 y 每处一次写盘");
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "yy yy\nx\n");
    }

    #[test]
    fn replace_conf_a_batch_write() {
        // 同一行多处（替换文本长度变化）与多文件混合：内存里依次改行片，结果与逐处写盘一致。
        let tmp = tempfile::TempDir::new().unwrap();
        let a = tmp.path().join("a.txt");
        let b = tmp.path().join("b.txt");
        std::fs::write(&a, "a a a a\n").unwrap();
        std::fs::write(&b, "zz a zz\n").unwrap();
        let targets = [target(&a), target(&b)];
        let mut session = ReplaceSession::new("a", "xyz", &targets, SkipCounts::default()).unwrap();
        assert_eq!(session.total(), 5);
        session.apply_rest();
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "xyz xyz xyz xyz\n");
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "zz xyz zz\n");

        // 先逐处 y 一处、再 a：a 以已累计的偏移为起点。
        std::fs::write(&a, "a a a a\n").unwrap();
        std::fs::write(&b, "zz a zz\n").unwrap();
        let mut session = ReplaceSession::new("a", "xyz", &targets, SkipCounts::default()).unwrap();
        session.yes().unwrap(); // a.txt 第 1 处
        session.no(); // a.txt 第 2 处
        session.apply_rest();
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "xyz a xyz xyz\n");
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "zz xyz zz\n");
        assert_eq!(session.summary(), "已替换 4 处（2 个文件），跳过 1 处");

        // 混合行尾原样保留。
        let c = tmp.path().join("crlf.txt");
        std::fs::write(&c, b"aa x\r\nbb x\ncc x\r\n").unwrap();
        let mut session =
            ReplaceSession::new("x", "yy", &[target(&c)], SkipCounts::default()).unwrap();
        session.apply_rest();
        assert_eq!(std::fs::read(&c).unwrap(), b"aa yy\r\nbb yy\ncc yy\r\n");
    }

    #[test]
    fn replace_conf_a_write_failure_isolated() {
        // 某文件写失败：该文件本次全部待替换处计失败、磁盘与内存保持原样，其余文件照常。
        let tmp = tempfile::TempDir::new().unwrap();
        let a = tmp.path().join("a.txt");
        let b = tmp.path().join("b.txt");
        std::fs::write(&a, "x\n").unwrap();
        std::fs::write(&b, "x x\n").unwrap();
        let targets = [target(&a), target(&b)];
        let mut session = ReplaceSession::new("x", "yy", &targets, SkipCounts::default()).unwrap();
        FAIL_FOR.with(|f| *f.borrow_mut() = Some("b.txt".to_owned()));
        session.set_writer(failing_writer);
        session.apply_rest();
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "yy\n");
        assert_eq!(
            std::fs::read_to_string(&b).unwrap(),
            "x x\n",
            "写失败的文件磁盘原样"
        );
        assert_eq!(session.replaced_count(), 1);
        assert_eq!(session.failed_count(), 2);
        assert_eq!(session.summary(), "已替换 1 处（1 个文件），失败 2 处");
        // 内存与磁盘一致：b.txt 的行仍是替换前内容。
        assert_eq!(
            session.line_after(&session.items[1]).as_deref(),
            Some("x x")
        );
        // 写失败的文件不算被改，不进撤销记录。
        assert_eq!(session.touched_files(), vec![(a.clone(), b"x\n".to_vec())]);
    }

    #[test]
    fn replace_conf_touched_follows_states() {
        // 「被改文件」按「仍有已替换匹配」推导：只含跳过 / 未处理匹配的文件不算。
        let tmp = tempfile::TempDir::new().unwrap();
        let a = tmp.path().join("a.txt");
        let b = tmp.path().join("b.txt");
        std::fs::write(&a, "x\n").unwrap();
        std::fs::write(&b, "x\n").unwrap();
        let targets = [target(&a), target(&b)];
        let mut session = ReplaceSession::new("x", "yy", &targets, SkipCounts::default()).unwrap();
        session.yes().unwrap(); // a.txt
        session.no(); // b.txt 跳过
        assert!(session.is_done());
        assert_eq!(session.touched_files(), vec![(a.clone(), b"x\n".to_vec())]);
        assert_eq!(session.replaced_file_count(), 1);

        // 撤回同理：先两处都替换，u 撤回 b.txt 那处后只剩 a.txt 算被改；再撤回
        // a.txt 那处则没有任何被改文件。新会话从磁盘重新读文件——上一段把
        // a.txt 留成了 yy，先把夹具恢复原样。
        std::fs::write(&a, "x\n").unwrap();
        std::fs::write(&b, "x\n").unwrap();
        let mut session = ReplaceSession::new("x", "yy", &targets, SkipCounts::default()).unwrap();
        session.apply_rest();
        assert_eq!(session.replaced_file_count(), 2);
        assert!(session.undo_last_replaced().unwrap());
        assert_eq!(session.touched_files(), vec![(a.clone(), b"x\n".to_vec())]);
        assert!(session.undo_last_replaced().unwrap());
        assert!(session.touched_files().is_empty());
        assert_eq!(session.replaced_file_count(), 0);
        assert_eq!(session.replaced_count(), 0);
        // 文件内容也回到原样。
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "x\n");
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "x\n");
    }

    #[test]
    fn replace_conf_u_undo_last_replaced() {
        // u 撤回最近一处已替换：文件恢复、光标回到该处（待确认）；可连续撤回；
        // 其间跳过的保持跳过；前进时越过已处理的匹配。
        let tmp = tempfile::TempDir::new().unwrap();
        let a = tmp.path().join("a.txt");
        let b = tmp.path().join("b.txt");
        std::fs::write(&a, "x x x\n").unwrap();
        std::fs::write(&b, "x x\n").unwrap();
        let targets = [target(&a), target(&b)];
        let mut session = ReplaceSession::new("x", "yy", &targets, SkipCounts::default()).unwrap();
        // a.txt 三处：替换、替换、跳过；b.txt 第一处：替换。
        session.yes().unwrap();
        session.yes().unwrap();
        session.no();
        session.yes().unwrap();
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "yy yy x\n");
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "yy x\n");
        assert_eq!(session.cursor, 4);

        // u：撤回 b.txt 第一处，光标停在它上面，高亮区间回到原匹配。
        assert!(session.undo_last_replaced().unwrap());
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "x x\n");
        assert_eq!(session.cursor, 3);
        assert_eq!(session.current_span(), Some((0, 1)));
        assert_eq!(session.current_line(), Some("x x"));
        assert_eq!(session.replaced_count(), 2);

        // 再 u：撤回 a.txt 第二处——它在第一处（x → yy，长度变化）右边，位置
        // 按第一处替换后的内容算。
        assert!(session.undo_last_replaced().unwrap());
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "yy x x\n");
        assert_eq!(session.cursor, 1);
        assert_eq!(session.current_span(), Some((3, 4)));
        assert_eq!(session.replaced_count(), 1);

        // 撤回处重新替换：内容与第一次替换时一致，前进时越过已跳过的 a.txt 第三处。
        session.yes().unwrap();
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "yy yy x\n");
        assert_eq!(session.cursor, 3);
        // n 之后前进：越过已跳过的 a.txt 第三处与 b.txt 第一处。
        session.no();
        assert_eq!(session.cursor, 4);
        assert_eq!(session.skipped_count(), 2);

        // 连续撤回到底：两处都回到待确认，被改文件清零。
        assert!(session.undo_last_replaced().unwrap());
        assert!(session.undo_last_replaced().unwrap());
        assert_eq!(session.cursor, 0);
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "x x x\n");
        assert!(session.touched_files().is_empty());
        assert_eq!(session.summary(), "已替换 0 处（0 个文件），跳过 2 处");
        // 没有可撤回的替换了；状态不变。
        assert!(!session.undo_last_replaced().unwrap());
        assert_eq!(session.cursor, 0);

        // 从头再来一遍：a.txt 两处替换，b.txt 第一处仍是跳过状态、只替换第二处。
        session.apply_rest();
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "yy yy x\n");
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "x yy\n");
        assert_eq!(session.replaced_count(), 3);
    }

    #[test]
    fn replace_conf_u_nothing_to_undo() {
        // 没有已替换的匹配时 u 不改变任何状态。
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("a.txt");
        std::fs::write(&path, "x x\n").unwrap();
        let targets = [target(&path)];
        let mut session = ReplaceSession::new("x", "yy", &targets, SkipCounts::default()).unwrap();
        assert!(!session.undo_last_replaced().unwrap());
        assert_eq!(session.cursor, 0);
        // 只跳过、没替换：同样无可撤回。
        session.no();
        assert!(!session.undo_last_replaced().unwrap());
        assert_eq!(session.cursor, 1);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "x x\n");
    }

    #[test]
    fn replace_conf_u_write_failure_keeps_state() {
        // 撤回写盘失败：该处保持已替换，光标与内存不动；写盘恢复后可再撤回。
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("a.txt");
        std::fs::write(&path, "x x\n").unwrap();
        let targets = [target(&path)];
        let mut session = ReplaceSession::new("x", "yy", &targets, SkipCounts::default()).unwrap();
        session.apply_rest();
        assert!(session.is_done());
        FAIL_FOR.with(|f| *f.borrow_mut() = Some("a.txt".to_owned()));
        session.set_writer(failing_writer);
        let err = session.undo_last_replaced().unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(session.replaced_count(), 2, "该处保持已替换");
        assert_eq!(session.cursor, 2);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "yy yy\n");
        assert_eq!(
            session.line_after(&session.items[0]).as_deref(),
            Some("yy yy")
        );
        assert_eq!(session.touched_files().len(), 1);

        FAIL_FOR.with(|f| *f.borrow_mut() = None);
        assert!(session.undo_last_replaced().unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "yy x\n");
        assert_eq!(session.cursor, 1);
    }

    #[test]
    fn replace2_skips_dirs_binary_symlink() {
        let tmp = tempfile::TempDir::new().unwrap();
        std::fs::create_dir(tmp.path().join("d")).unwrap();
        std::fs::write(tmp.path().join("bin.dat"), [1u8, 0, 2, 3]).unwrap();
        std::fs::write(tmp.path().join("latin.txt"), [0x66u8, 0xe9, 0x6f]).unwrap();
        std::fs::write(tmp.path().join("ok.txt"), "x\n").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(tmp.path().join("ok.txt"), tmp.path().join("link.txt")).unwrap();

        let names = ["d", "bin.dat", "latin.txt", "missing.txt", "ok.txt"];
        // 仅 Unix 分支会 push（符号链接条目）。
        #[allow(unused_mut)]
        let mut targets: Vec<ReplaceTarget> = names
            .iter()
            .map(|n| ReplaceTarget {
                path: tmp.path().join(n),
                line: None,
                entry: None,
            })
            .collect();
        #[cfg(unix)]
        targets.push(ReplaceTarget {
            path: tmp.path().join("link.txt"),
            line: None,
            entry: None,
        });
        let session = ReplaceSession::new("x", "y", &targets, SkipCounts::default()).unwrap();
        assert_eq!(session.total(), 1, "只有 ok.txt 参与匹配");
        assert_eq!(session.skipped.binary, 1);
        assert_eq!(session.skipped.non_utf8, 1);
        assert_eq!(session.skipped.missing, 1);
        #[cfg(unix)]
        assert_eq!(session.skipped.symlinks, 1, "符号链接不跟随");
        assert!(session.skipped.summary().contains("二进制 1"));
        assert!(session.skipped.summary().contains("非 UTF-8 1"));
    }

    #[test]
    fn replace2_line_scoped_and_anchors() {
        // 行限定只看指定行；`^`/`$` 为行首/行尾（逐行匹配，同 :grep）。
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("l.txt");
        std::fs::write(&path, "one x\ntwo x\n").unwrap();
        let targets = [
            ReplaceTarget {
                path: path.clone(),
                line: Some(2),
                entry: Some(7),
            },
            // 行号超出当前内容：忽略。
            ReplaceTarget {
                path: path.clone(),
                line: Some(9),
                entry: Some(8),
            },
        ];
        let mut session =
            ReplaceSession::new("^two", "TWO", &targets, SkipCounts::default()).unwrap();
        assert_eq!(session.total(), 1);
        assert_eq!(session.items[0].entry, Some(7));
        session.apply_rest();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "one x\nTWO x\n");
        // 大小写敏感，同 :grep。
        let session = ReplaceSession::new("ONE", "z", &targets, SkipCounts::default()).unwrap();
        assert_eq!(session.total(), 0);
    }

    #[test]
    fn replace2_invalid_regex_reports_error() {
        let targets = [ReplaceTarget {
            path: PathBuf::from("whatever"),
            line: None,
            entry: None,
        }];
        let err = ReplaceSession::new("([", "x", &targets, SkipCounts::default()).unwrap_err();
        assert!(err.contains("正则无效"), "{err}");
    }

    #[test]
    fn replace2_too_large_file_skipped() {
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("big.txt");
        let file = std::fs::File::create(&path).unwrap();
        file.set_len(REPLACE_MAX_FILE_BYTES + 1).unwrap();
        drop(file);
        let targets = [ReplaceTarget {
            path,
            line: None,
            entry: None,
        }];
        let session = ReplaceSession::new("x", "y", &targets, SkipCounts::default()).unwrap();
        assert_eq!(session.skipped.too_large, 1);
        assert_eq!(session.total(), 0);
        assert_eq!(
            session.summary(),
            "已替换 0 处（0 个文件）；跳过条目 1（过大 1）"
        );
    }

    #[test]
    fn replace2_total_size_guard() {
        // 单文件未超限、合计超过上限 → 拒绝执行（稀疏文件不占磁盘）。
        let tmp = tempfile::TempDir::new().unwrap();
        let mut targets = Vec::new();
        for i in 0..9 {
            let path = tmp.path().join(format!("big{i}.txt"));
            let file = std::fs::File::create(&path).unwrap();
            file.set_len(REPLACE_MAX_FILE_BYTES).unwrap();
            drop(file);
            targets.push(ReplaceTarget {
                path,
                line: None,
                entry: None,
            });
        }
        let err = ReplaceSession::new("x", "y", &targets, SkipCounts::default()).unwrap_err();
        assert!(err.contains("请缩小范围"), "{err}");
    }
}
