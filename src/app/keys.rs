use super::*;

/// M54 ZKEY-2：按焦点栏写回光标（隐藏文件切换后保持位置）。
fn set_focused_cursor(tab: &mut crate::tab::Tab, idx: usize) {
    if tab.focus == crate::tab::Focus::Right {
        tab.right.cursor = idx.min(tab.right.entries.len().saturating_sub(1));
    } else {
        tab.cursor = idx.min(tab.entries.len().saturating_sub(1));
    }
}

/// AUDIT-6：待决序列截止时刻推导——seq 清空 → 无截止；seq 长度变化
/// （新键入/前缀推进）→ 重置截止；同一段待决 → 保持原截止（避免
/// 每帧顺延导致永不超时）。
pub(crate) fn seq_deadline_after(
    seq_len: usize,
    prev_len: usize,
    prev_deadline: Option<std::time::Instant>,
    now: std::time::Instant,
    timeout_ms: u64,
) -> Option<std::time::Instant> {
    if seq_len == 0 {
        return None;
    }
    if seq_len != prev_len {
        return Some(now + std::time::Duration::from_millis(timeout_ms));
    }
    prev_deadline
}

/// AUDIT-6：poll 预算与到期判定——有待决序列时预算收缩到超时余量
/// （不超过 100ms 空转粒度），到期返回 `(0, true)`（调用方清空 seq）。
pub(crate) fn seq_poll_plan(
    deadline: Option<std::time::Instant>,
    now: std::time::Instant,
) -> (u64, bool) {
    match deadline {
        None => (100, false),
        Some(d) => {
            let remaining = d.saturating_duration_since(now);
            if remaining.is_zero() {
                (0, true)
            } else {
                (remaining.as_millis().min(100) as u64, false)
            }
        }
    }
}

pub(crate) fn is_quit_key(key: KeyEvent) -> bool {
    key.kind == KeyEventKind::Press
        && (key.code == KeyCode::Char('q')
            || (key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL)))
}

/// 命令行模式按键（M1-5 最小集）。
pub(crate) fn command_input(input: &mut String, key: KeyEvent) -> CmdInput {
    if key.kind != KeyEventKind::Press {
        return CmdInput::Continue;
    }
    match key.code {
        KeyCode::Enter => CmdInput::Submit,
        KeyCode::Esc => CmdInput::Cancel,
        KeyCode::Backspace => {
            input.pop();
            CmdInput::Continue
        }
        KeyCode::Char(c) => {
            input.push(c);
            CmdInput::Continue
        }
        _ => CmdInput::Continue,
    }
}

/// M24-6：↑ 移到更旧的历史条目；首次进入保存当前草稿输入。空历史无操作。
pub(crate) fn hist_prev(
    hist: &[String],
    pos: &mut Option<usize>,
    input: &mut String,
    draft: &mut String,
) {
    if hist.is_empty() {
        return;
    }
    let i = match *pos {
        None => {
            *draft = std::mem::take(input);
            hist.len() - 1
        }
        Some(i) => i.saturating_sub(1),
    };
    *pos = Some(i);
    *input = hist[i].clone();
}

/// M24-6：↓ 移到更新的历史条目；越过最新一条回到草稿输入（游标清空）。
pub(crate) fn hist_next(
    hist: &[String],
    pos: &mut Option<usize>,
    input: &mut String,
    draft: &mut String,
) {
    let i = match *pos {
        None => return,
        Some(i) => i + 1,
    };
    if i >= hist.len() {
        *pos = None;
        *input = std::mem::take(draft);
    } else {
        *pos = Some(i);
        *input = hist[i].clone();
    }
}

/// 取输入最后一个空白分隔词；返回（词前部分, 词）。字符边界按 char_indices
/// 处理，多字节安全。
#[allow(dead_code)]
pub(crate) fn split_last_word(s: &str) -> (String, String) {
    match s.char_indices().rfind(|&(_, c)| c.is_whitespace()) {
        Some((i, _)) => (s[..=i].to_owned(), s[i + 1..].to_owned()),
        None => (String::new(), s.to_owned()),
    }
}

/// M24-7：Tab 路径补全——输入最后一个空白分隔词按前缀匹配候选名
/// （焦点 pane 条目，M21-E1 同源）；输入自上次补全后未改动则循环到下一
/// 候选（尾→首环绕），否则重建候选列表。返回候选总数（调用方超 10 个
/// 时显示计数）。无候选时不改输入。
#[allow(dead_code)]
pub(crate) fn tab_complete(
    input: &mut String,
    comp: &mut Option<CmdComp>,
    names: &[String],
) -> usize {
    let unchanged = matches!(
        comp.as_ref(),
        Some(c) if *input == format!("{}{}", c.head, c.candidates[c.index])
    );
    if unchanged {
        // AUDIT-8：不变量（unchanged ⇒ comp 存在）用 filter 表达，去 expect。
        if let Some(c) = comp
            .as_mut()
            .filter(|c| *input == format!("{}{}", c.head, c.candidates[c.index]))
        {
            c.index = (c.index + 1) % c.candidates.len();
        }
    } else {
        let (head, token) = split_last_word(input);
        let candidates: Vec<String> = names
            .iter()
            .filter(|n| n.starts_with(token.as_str()))
            .cloned()
            .collect();
        if candidates.is_empty() {
            *comp = None;
            return 0;
        }
        *comp = Some(CmdComp {
            head,
            candidates,
            index: 0,
            descs: Vec::new(),
            offset: 0,
            normal: false,
            external: false,
            d_pending: false,
            visual: None,
            tags: std::collections::BTreeSet::new(),
            y_pending: false,
            count: 0,
            g_pending: None,
            arg: None,
        });
    }
    // AUDIT-8：去 expect——comp 缺失（不可达）时安全返回 0（无候选补全）。
    let Some(c) = comp.as_ref() else {
        return 0;
    };
    *input = format!("{}{}", c.head, c.candidates[c.index]);
    c.candidates.len()
}

/// M58-3：Space 选定——把当前候选写回输入（替换最后一个词），保留头部参数。
#[allow(dead_code)]
pub(crate) fn completion_accept(input: &str, comp: &CmdComp) -> Option<String> {
    let candidate = comp.candidates.get(comp.index)?;
    let (head, _) = split_last_word(input);
    Some(format!("{head}{candidate}"))
}

/// M24-7：`~` 展开为 HOME（裸 `~` → HOME，`~/…` → HOME/…；其余原样）。
/// 复用 M19-4 的 expand_tilde（HOME 缺失时原样返回）。
pub(crate) fn expand_home_arg(arg: &str) -> String {
    if arg == "~"
        && let Ok(home) = std::env::var("HOME")
    {
        return home;
    }
    crate::remote::config::expand_tilde(std::path::Path::new(arg))
        .to_string_lossy()
        .into_owned()
}

/// M24-8：左右 pane 条目对比（文件名 + 大小；目录跳过——目录大小无比较
/// 意义）。输出序：左 pane 遍历（`=` 同名同大小 / `!` 同名异大小 /
/// `<` 仅左），随后右 pane 独有（`>` 仅右）。路径取实际所在侧
/// （=/!/< 左，> 右），size 透传供属性列展示。
/// M29-1：bycontents 单文件读取上限（沿用 M11/AUDIT-17 护栏口径
/// 64MB）——超限不读内容、按"不同（未知）"计并在完成消息中标注。
pub(crate) const COMPARE_MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;

/// M29-1：SHA-256 分块哈希（1MB 块，不整读入内存）。
fn sha256_file(path: &Path) -> std::io::Result<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read as _;
    let mut f = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    // digest 0.11 的 GenericArray 不再实现 LowerHex——手写小写 hex（零新增依赖）。
    Ok(digest
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>())
}

pub(crate) fn compare_panes(
    left_base: &Path,
    left: &[crate::tab::FileItem],
    right_base: &Path,
    right: &[crate::tab::FileItem],
    by_contents: bool,
) -> Vec<crate::search::ResultItem> {
    let right_sizes: std::collections::HashMap<&str, u64> = right
        .iter()
        .filter(|i| !i.is_dir)
        .map(|i| (i.name.as_str(), i.size))
        .collect();
    let mut matched: std::collections::HashSet<&str> = std::collections::HashSet::new();
    let mut out = Vec::new();
    for item in left.iter().filter(|i| !i.is_dir) {
        match right_sizes.get(item.name.as_str()) {
            Some(&rsize) => {
                matched.insert(item.name.as_str());
                let marker = if rsize != item.size {
                    "!"
                } else if !by_contents {
                    "="
                } else {
                    // M29-1：同尺寸 → 内容判定；超限/读取失败按不同（未知）计。
                    let lp = left_base.join(&item.name);
                    let rp = right_base.join(&item.name);
                    let oversized = rsize > COMPARE_MAX_FILE_BYTES;
                    let same = if oversized {
                        None
                    } else {
                        sha256_file(&lp)
                            .ok()
                            .zip(sha256_file(&rp).ok())
                            .map(|(a, b)| a == b)
                    };
                    match same {
                        Some(true) => "=",
                        Some(false) => "!",
                        None => "!",
                    }
                };
                out.push(compare_item(left_base, item, marker));
            }
            None => out.push(compare_item(left_base, item, "<")),
        }
    }
    for item in right.iter().filter(|i| !i.is_dir) {
        if !matched.contains(item.name.as_str()) {
            out.push(compare_item(right_base, item, ">"));
        }
    }
    out
}

/// M24-8：单条对比结果构造（text 承载前缀标记）。
pub(crate) fn compare_item(
    base: &Path,
    item: &crate::tab::FileItem,
    marker: &str,
) -> crate::search::ResultItem {
    crate::search::ResultItem {
        path: base.join(&item.name),
        line: None,
        text: marker.to_owned(),
        size: item.size,
    }
}

/// AskPass 模式单键结果（M12-3；独立函数便于单测）。
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum AskPassResult {
    /// 继续输入。
    Continue,
    /// Enter：提交密码重试提权。
    Retry { password: String },
    /// Esc：取消（M12-4 干净中止）。
    Cancel,
}

/// AskPass 模式单键处理（M12-3）：只维护密码缓冲，模式状态由调用方迁移。
pub(crate) fn askpass_key(input: &mut String, code: KeyCode) -> AskPassResult {
    match code {
        KeyCode::Enter => AskPassResult::Retry {
            password: std::mem::take(input),
        },
        KeyCode::Esc => {
            input.clear();
            AskPassResult::Cancel
        }
        KeyCode::Backspace => {
            input.pop();
            AskPassResult::Continue
        }
        KeyCode::Char(c) => {
            input.push(c);
            AskPassResult::Continue
        }
        _ => AskPassResult::Continue,
    }
}

/// M18-1：排序对话框按键处理（字母=直接应用；空格=换向；回车=应用
/// 高亮字段当前方向；j/k 移动；Esc=取消）。
pub(crate) fn handle_sort_dialog_key(
    _state: &mut AppState,
    key: KeyEvent,
    cursor: &mut usize,
    desc: &mut bool,
    msg: &mut Option<String>,
) -> SortDialogOutcome {
    let field_of = |code: KeyCode| -> Option<(crate::tab::SortField, bool)> {
        SORT_FIELDS.iter().find_map(|(lo, hi, _, f)| {
            if *lo == code {
                Some((*f, false))
            } else if *hi == code {
                Some((*f, true))
            } else {
                None
            }
        })
    };
    if let Some((field, d)) = field_of(key.code) {
        let _ = msg;
        return SortDialogOutcome::Apply(crate::tab::SortSpec { field, desc: d });
    }
    match key.code {
        KeyCode::Esc => SortDialogOutcome::Close,
        KeyCode::Down | KeyCode::Char('j') => {
            *cursor = (*cursor + 1).min(SORT_FIELDS.len() - 1);
            SortDialogOutcome::None
        }
        KeyCode::Up | KeyCode::Char('k') => {
            *cursor = cursor.saturating_sub(1);
            SortDialogOutcome::None
        }
        KeyCode::Char(' ') => {
            *desc = !*desc;
            SortDialogOutcome::None
        }
        KeyCode::Enter => {
            let field = SORT_FIELDS[*cursor].3;
            SortDialogOutcome::Apply(crate::tab::SortSpec { field, desc: *desc })
        }
        _ => SortDialogOutcome::None,
    }
}

/// DOCKER-UI-14：容器排序对话框按键处理（与 `handle_sort_dialog_key` 同源；
/// 第 4 字段 `image` 取代 `extension`，`i`/`I` 直选并兼容 `e`/`E` 位置键）。
pub(crate) fn handle_docker_sort_dialog_key(
    key: KeyEvent,
    cursor: &mut usize,
    desc: &mut bool,
) -> crate::app::DockerSortDialogOutcome {
    use crate::app::DockerSortDialogOutcome as O;
    use crate::app::docker_ui::{DOCKER_SORT_FIELDS, DockerSortField, DockerSortSpec};
    let field_of = |code: KeyCode| -> Option<(DockerSortField, bool)> {
        DOCKER_SORT_FIELDS.iter().find_map(|(lo, hi, _, f)| {
            if *lo == code {
                Some((*f, false))
            } else if *hi == code {
                Some((*f, true))
            } else {
                None
            }
        })
    };
    if let Some((field, d)) = field_of(key.code) {
        return O::Apply(DockerSortSpec { field, desc: d });
    }
    // `e`/`E` 保持目录列表第 4 字段位置键，语义映射为镜像名。
    if key.code == KeyCode::Char('e') {
        return O::Apply(DockerSortSpec {
            field: DockerSortField::Image,
            desc: false,
        });
    }
    if key.code == KeyCode::Char('E') {
        return O::Apply(DockerSortSpec {
            field: DockerSortField::Image,
            desc: true,
        });
    }
    match key.code {
        KeyCode::Esc => O::Close,
        KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => O::Close,
        KeyCode::Down | KeyCode::Char('j') => {
            *cursor = (*cursor + 1).min(DOCKER_SORT_FIELDS.len() - 1);
            O::None
        }
        KeyCode::Up | KeyCode::Char('k') => {
            *cursor = cursor.saturating_sub(1);
            O::None
        }
        KeyCode::Char(' ') => {
            *desc = !*desc;
            O::None
        }
        KeyCode::Enter => {
            let field = DOCKER_SORT_FIELDS[*cursor].3;
            O::Apply(DockerSortSpec { field, desc: *desc })
        }
        _ => O::None,
    }
}

/// 右 pane 焦点下的特殊按键分发：焦点切换、进入/返回目录、查看器切换。
/// 其余 Normal 模式按键由 `dispatch_right_pane` 投影到共享分发器。
pub(crate) fn handle_right_key(
    state: &mut AppState,
    msg: &mut Option<String>,
    key: KeyEvent,
    count: Option<usize>,
) -> Outcome {
    if key.kind != KeyEventKind::Press {
        return Outcome::Continue;
    }
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    // REMOTE-UX-8：右栏远端 `../` 首行走 remote_up（根退出服务器、子目录上溯）。
    if matches!(
        key.code,
        KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right
    ) && !ctrl
        && state.active_tab().right.on_parent_row
        && matches!(state.active_tab().right.location, Location::Remote { .. })
    {
        if let Err(e) = remote_up(state) {
            *msg = Some(e);
        } else {
            *msg = None;
        }
        return Outcome::Continue;
    }
    // FIX-REMOTE-UX-4：右栏远端 VFS 与左栏同源——l/Enter 进目录或打开文件、h/← 上溯/退出。
    if !ctrl
        && matches!(
            key.code,
            KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right
        )
        && matches!(state.active_tab().right.location, Location::Remote { .. })
    {
        let info = {
            let right = &state.active_tab().right;
            match &right.location {
                Location::Remote { remote, path } => right
                    .entries
                    .get(right.cursor)
                    .map(|item| (remote.clone(), path.clone(), item.is_dir, item.name.clone())),
                _ => None,
            }
        };
        if let Some((remote, path, is_dir, name)) = info {
            let full = crate::tab::remote_child_path(&path, &name);
            if is_dir {
                if let Err(e) = remote_navigate(state, &full) {
                    *msg = Some(e);
                } else {
                    *msg = None;
                }
            } else {
                match remote_open_file(state, &remote, &full) {
                    Ok(m) => *msg = m,
                    Err(e) => *msg = Some(e),
                }
            }
        }
        return Outcome::Continue;
    }
    if !ctrl
        && matches!(key.code, KeyCode::Char('h') | KeyCode::Left)
        && matches!(state.active_tab().right.location, Location::Remote { .. })
    {
        let n = count.unwrap_or(1).max(1);
        for _ in 0..n {
            if !matches!(state.active_tab().right.location, Location::Remote { .. }) {
                break;
            }
            if let Err(e) = remote_up(state) {
                *msg = Some(e);
                break;
            }
            *msg = None;
        }
        return Outcome::Continue;
    }
    let cfg = state.config.clone();
    let tab = state.active_tab_mut();
    let half = 8isize; // 右 pane 半页步进（固定近似值，视口高度不可得）
    match key.code {
        KeyCode::Tab | KeyCode::Char(' ') => {
            // M21-F2：焦点经边框/当前行样式呈现，状态栏不再提示焦点文字。
            tab.focus = crate::tab::Focus::Left;
        }
        KeyCode::Char('j') | KeyCode::Down if !ctrl => tab.right.move_cursor_wrap(1),
        KeyCode::Char('k') | KeyCode::Up if !ctrl => tab.right.move_cursor_wrap(-1),
        KeyCode::Char('d') if ctrl => tab.right.move_cursor(half),
        KeyCode::Char('u') if ctrl => tab.right.move_cursor(-half),
        // M41-1：`g` 序列（gt/gT/Ngt/gg）已由 handle_key 右 pane 分支拦截，
        // 此处不再有直跳顶部的单键 `g`（与左 pane gg 序列语义统一）。
        KeyCode::Char('G') if !ctrl => tab.right.cursor_bottom(),
        KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right if !ctrl => {
            let is_file = !tab.right.on_parent_row
                && tab
                    .right
                    .entries
                    .get(tab.right.cursor)
                    .is_some_and(|i| !i.is_dir);
            if is_file {
                // M48-3 / DOCKER-UI-5-2：右栏远端文件与左栏共用 remote_open_file
                // （opener 分层 + 临时副本 + 上传 watcher）。
                let (remote, full, _) = {
                    let right = &tab.right;
                    let loc = &right.location;
                    if let crate::tab::Location::Remote { remote, path } = loc {
                        let name = right
                            .entries
                            .get(right.cursor)
                            .map(|i| i.name.clone())
                            .unwrap_or_default();
                        let full = if path == std::path::Path::new("/") {
                            std::path::PathBuf::from(format!("/{}", name))
                        } else {
                            path.join(&name)
                        };
                        (Some(remote.clone()), full, name)
                    } else {
                        (None, std::path::PathBuf::new(), String::new())
                    }
                };
                if let Some(remote) = remote {
                    match crate::app::exec::remote_open_file(state, &remote, &full) {
                        Ok(m) => *msg = m,
                        Err(e) => *msg = Some(e),
                    }
                    return Outcome::Continue;
                }
                open_selected(state, msg);
            } else {
                let result = if tab.right.on_parent_row {
                    tab.right.return_parent(cfg)
                } else {
                    tab.right.enter_selected(cfg)
                };
                if let Err(e) = result {
                    *msg = Some(format!("进入失败: {e}"));
                } else {
                    let tab_id = state.active;
                    record_live_visit(state, tab_id, 'R');
                }
            }
        }
        KeyCode::Char('h') | KeyCode::Left if !ctrl => {
            // FIX-RIGHT-H：右栏 h 必须走 Pane 自身导航（无 Tab 历史栈，
            // 使用右栏独立 cursor/scroll 记忆），不能经 dispatch_right_pane
            // 投影给共享分发器——否则会用左栏排序重排右栏条目。
            let n = count.unwrap_or(1).max(1);
            for _ in 0..n {
                if let Err(e) = tab.right.return_parent(cfg.clone()) {
                    *msg = Some(format!("返回失败: {e}"));
                    break;
                }
            }
        }
        KeyCode::Char('g') if ctrl => {
            // FIX-1222：Ctrl-G 与右键 Info 同源——支持物理/归档/远端成员。
            if tab.right.on_parent_row {
                *msg = Some("`..` 行仅导航".to_owned());
                return Outcome::Continue;
            }
            if let Some((path, text)) = crate::app::exec::current_item_info_for_tab(tab) {
                return Outcome::FileInfo { path, text };
            }
        }
        KeyCode::Char('w') if !ctrl => {
            // view 切换：右 pane 目录列表 ↔ 预览视图（M13-9 语义保持）。
            // ARCHIVE-PREVIEW-2：归档 VFS 内恢复成员预览（单个成员临时副本）。
            let on = tab.toggle_view();
            *msg = Some(if on {
                "view: 预览已开启（Tab 进入预览）".to_owned()
            } else {
                "view: 已关闭预览".to_owned()
            });
        }
        _ => {}
    }
    Outcome::Continue
}

/// 分发 Normal 模式按键。
///
/// `viewport_h` 为列表区高度（行数），用于 `Ctrl-u`/`Ctrl-d` 的半页步进。
/// 已接入：`j/k`、`l`/`Enter`、`h`、`gg`、`G`、`Ctrl-u/d`、`gt`/`gT`/`N gt`、
/// `/`、`n`/`N`、`dd`（删除确认）、`u`（撤销）、`v`（可视选择）、Esc（退出选择）、
/// `t`（tag 标记）、`q`/`Ctrl-C`、`:`。
/// M18-1：排序对话框字段表（小写键, 大写键, 说明, 字段）——字母直接应用；
/// 对话框内 `s`/`S` 是"大小"字段键，不触发 shell（模态）。
pub(crate) const SORT_FIELDS: [(KeyCode, KeyCode, &str, crate::tab::SortField); 4] = [
    (
        KeyCode::Char('n'),
        KeyCode::Char('N'),
        "(n)ame",
        crate::tab::SortField::Name,
    ),
    (
        KeyCode::Char('m'),
        KeyCode::Char('M'),
        "(m)mtime",
        crate::tab::SortField::Mtime,
    ),
    (
        KeyCode::Char('s'),
        KeyCode::Char('S'),
        "(s)ize",
        crate::tab::SortField::Size,
    ),
    (
        KeyCode::Char('e'),
        KeyCode::Char('E'),
        "(e)xtension",
        crate::tab::SortField::Ext,
    ),
];

/// M23-6：Frecency Pane 按键处理（可测抽取）。
/// 搜索态：输入即搜（Char 入 query），方向键移动，Esc 清 query。
/// Normal 态：j/k/gg/G 移动，l/Enter 跳转，y/n/f/c 复制，e 编辑，w view，
/// Esc 退出 pane 模式，Tab 切换焦点。
/// M49-1：预览搜索命中的行号（复用 PreviewRenderer 的纯文本行）。
#[allow(dead_code)]
pub(crate) fn frecency_preview_match_lines(pane: &crate::tab::FrecencyPane) -> Vec<usize> {
    let Some(query) = pane.preview_query.as_ref() else {
        return Vec::new();
    };
    let Some(entry) = filter_frecency_pane(pane).get(pane.cursor).cloned() else {
        return Vec::new();
    };
    let path = std::path::PathBuf::from(&entry.path);
    let needle = query.to_lowercase();
    // M111-3：搜索命中基于预览行（与画面一致），避免 n/N 跳到看不到的行。
    crate::preview::preview_lines(&path, 10_000)
        .iter()
        .enumerate()
        .filter(|(_, span)| span.content.to_lowercase().contains(&needle))
        .map(|(idx, _)| idx)
        .collect()
}

#[allow(dead_code)]
fn frecency_markdown_match_lines(state: &AppState) -> Option<Vec<usize>> {
    let pane = state.active_tab().pane_frecency.as_ref()?;
    let query = pane.preview_query.as_ref()?.to_lowercase();
    let visible = filter_frecency_pane(pane);
    let entry = visible.get(pane.cursor)?;
    let path = std::path::PathBuf::from(&entry.path);
    if !matches!(
        path.extension()?
            .to_string_lossy()
            .to_ascii_lowercase()
            .as_str(),
        "md" | "markdown"
    ) {
        return None;
    }
    let Some((_, _, lines)) = state.md_preview.peek(&path) else {
        return Some(Vec::new());
    };
    Some(
        lines
            .iter()
            .enumerate()
            .filter(|(_, line)| {
                line.spans
                    .iter()
                    .map(|span| span.content.as_ref())
                    .collect::<String>()
                    .to_lowercase()
                    .contains(&query)
            })
            .map(|(index, _)| index)
            .collect(),
    )
}

/// M121：frecency 当前过滤后的光标条目（供预览行/status 共用）。
pub(crate) fn frecency_visible_entry(
    pane: &crate::tab::FrecencyPane,
) -> Option<crate::frecency::ScoredEntry> {
    filter_frecency_pane(pane).get(pane.cursor).cloned()
}

pub(crate) fn frecency_preview_line_count(state: &AppState) -> usize {
    let Some(pane) = state.active_tab().pane_frecency.as_ref() else {
        return 0;
    };
    let visible = filter_frecency_pane(pane);
    let Some(entry) = visible.get(pane.cursor) else {
        return 0;
    };
    let path = std::path::PathBuf::from(&entry.path);
    if !path.exists() && !path.is_dir() {
        return 0;
    }
    if matches!(
        path.extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase()),
        Some(ext) if ext == "md" || ext == "markdown"
    ) {
        return state
            .md_preview
            .peek(&path)
            .map(|(_, _, lines)| lines.len())
            .unwrap_or(0);
    }
    crate::preview::preview_lines(&path, 100_000).len()
}

/// SEARCH-UX-6：搜索结果视图 / frecency 面板的替换键判定。
/// 默认键 `R`（这两个视图内不继承目录列表的 `R`=批量重命名）；用户在 keymap
/// 中显式绑定的键优先——显式绑定为 `replace` 才算替换键，显式绑成其它动作
/// 则不触发默认 `R`（便于改绑或屏蔽）。
pub(crate) fn view_replace_key(input: &InputState, key: KeyEvent) -> bool {
    if key.kind != KeyEventKind::Press {
        return false;
    }
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let probe = crate::keymap::Key {
        code: key.code,
        ctrl,
    };
    if input.keymap.is_explicit(&[probe]) {
        return input.keymap.lookup(&[probe]) == Some(crate::keymap::Action::Replace);
    }
    key.code == KeyCode::Char('R') && !ctrl
}

/// SEARCH-UX-6：替换键判定与流程启动（搜索视图 / frecency 面板共用）。
pub(crate) enum ReplaceKeyOutcome {
    /// 不是替换键，调用方继续原有按键处理。
    NotReplace,
    /// 已进入 `:replace` 流程（调用方切到 `replace::mode_for`）。
    Entered,
    /// 是替换键但无法进入流程；`msg` 已写入原因。
    Failed,
}

pub(crate) fn replace_key_action(
    state: &mut AppState,
    input: &InputState,
    msg: &mut Option<String>,
    key: KeyEvent,
) -> ReplaceKeyOutcome {
    if !view_replace_key(input, key) {
        return ReplaceKeyOutcome::NotReplace;
    }
    match crate::app::replace::start_replace(state, None) {
        Ok(_) => ReplaceKeyOutcome::Entered,
        Err(e) => {
            *msg = Some(e);
            ReplaceKeyOutcome::Failed
        }
    }
}

/// M55-2/3：实时递归查找按键处理。返回 true 表示退出该模式。
/// j/k 是输入字符（与搜索态一致），↑↓/Ctrl+J/K 才是移动；Esc 取消，Enter 跳转。
/// SA1-3：S2 确认的外部动作（新窗口优先，由 run 循环执行）。
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum LiveFindExternal {
    /// `e`：新窗口优先打开 $EDITOR 编辑当前结果文件。
    Edit { path: std::path::PathBuf },
    /// `gi`：基于当前结果所在目录查找 git 仓库并启动 git TUI。
    GitTui { dir: std::path::PathBuf },
    /// `s`：在当前结果所在目录启动 shell。
    Shell { dir: std::path::PathBuf },
}

/// SEARCH-CONTRACT：LiveFind 按键处理结果。
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum LiveFindOutcome {
    /// 正常留在 LiveFind；transition = (new_normal, new_focus_viewer)，None=不变。
    Stay((Option<bool>, Option<bool>)),
    /// 退出 LiveFind 回 Normal（后台线程 stop）。
    Exit,
    /// ALIGN-CONFIRM：多选删除确认——携带待删路径列表。
    ConfirmDelete(Vec<std::path::PathBuf>),
    /// SA1-3：外部动作（不退出搜索视图）。
    External(LiveFindExternal),
}

/// FIX-GREP-PERF-1：LiveFind 列表态 `gt`/`gT`/`Ngt` 切标签（后台搜索中也响应）。
/// 仅在 `g_pending` 挂起时消费 t/T；返回 true 表示已切标签，调用方应停止并退出搜索视图。
pub(crate) fn live_find_switch_tab_key(
    state: &mut AppState,
    count: Option<usize>,
    code: KeyCode,
) -> bool {
    if !matches!(code, KeyCode::Char('t') | KeyCode::Char('T'))
        || !state
            .live_find
            .as_ref()
            .is_some_and(|lf| lf.g_pending.is_some())
    {
        return false;
    }
    if let Some(lf) = state.live_find.as_mut() {
        lf.g_pending = None;
    }
    match code {
        KeyCode::Char('t') => match count {
            Some(n) => state.goto_tab(n),
            None => state.next_tab(),
        },
        KeyCode::Char('T') => match count {
            Some(n) => state.goto_tab(n),
            None => state.prev_tab(),
        },
        _ => {}
    }
    true
}

/// SA1-3：S2 外部动作起始目录——文件取父目录、目录取自身、无结果回搜索根。
fn live_find_result_dir(lf: &crate::state::LiveFindState) -> std::path::PathBuf {
    match lf.selected() {
        Some(item) if item.path.is_dir() => item.path.clone(),
        Some(item) => item
            .path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(std::path::Path::to_path_buf)
            .unwrap_or_else(|| lf.root.clone()),
        None => lf.root.clone(),
    }
}

/// M55-2 + SEARCH-CONTRACT：实时递归查找——S1 输入 / S2 Normal 导航 / S2' 查看区。
pub(crate) fn live_find_key(
    state: &mut AppState,
    msg: &mut Option<String>,
    key: KeyEvent,
    normal: bool,
    focus_viewer: bool,
    viewport_h: usize,
    count: Option<usize>,
) -> LiveFindOutcome {
    if key.kind != KeyEventKind::Press {
        return LiveFindOutcome::Stay((None, None));
    }
    // SINGLE-SEARCH-1：单栏态在按键入口一次判定，全程不重复读布局。
    let single = state.config.ui.layout() == crate::config::LayoutMode::Single;
    let Some(lf) = state.live_find.as_mut() else {
        return LiveFindOutcome::Exit;
    };
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);

    // SEARCH-CONTRACT §3.5：S2'/S3' 查看区焦点——复用 preview_nav。
    if focus_viewer {
        // VIEW-LINE：`:N` 输入态优先吞掉所有键（含 Esc/w/Tab），不被下面的
        // 关闭预览/切焦点分支抢先处理。
        if state.viewer_goto_line.is_some() {
            let lines = lf.preview_lines.clone();
            let max = lines.len();
            lf.preview.line_count = max;
            lf.preview.total_lines = max;
            let outcome = {
                let mut nav = super::preview_nav::PreviewNav {
                    scroll: &mut lf.preview.scroll,
                    line_count: max,
                    query: &mut lf.preview.query,
                    match_index: &mut lf.preview.match_line,
                    visual: &mut lf.preview.visual,
                    y_pending: &mut lf.preview.y_pending,
                    g_pending: &mut lf.preview.g_pending,
                    z_pending: &mut lf.preview.z_pending,
                    zoom: &mut lf.preview.zoom,
                    goto_line: &mut state.viewer_goto_line,
                };
                nav.handle_key(key.code, ctrl, None, viewport_h, &lines)
            };
            match outcome {
                super::preview_nav::PreviewOutcome::GotoLineInput(buf) => {
                    *msg = Some(format!(":{buf}"));
                }
                super::preview_nav::PreviewOutcome::GotoLine { n, clamped } => {
                    *msg = Some(if clamped {
                        "行号超出范围，已跳到末行".to_owned()
                    } else {
                        format!("已跳到第 {n} 行")
                    });
                }
                super::preview_nav::PreviewOutcome::GotoLineCancel => *msg = None,
                _ => {}
            }
            return LiveFindOutcome::Stay((None, None));
        }
        // S3' 查看区搜索输入态：字符实时过滤高亮，n/N 跳匹配，Enter 提交，Esc 取消。
        if lf.viewer_search.is_some() {
            match key.code {
                KeyCode::Esc => {
                    lf.viewer_search = None;
                    lf.preview.query = None;
                }
                KeyCode::Enter => {
                    lf.viewer_search = None;
                }
                KeyCode::Backspace => {
                    let mut b = lf.viewer_search.take().unwrap_or_default();
                    b.pop();
                    lf.preview.query = Some(b.clone());
                    lf.viewer_search = Some(b);
                    // 实时定位到首个命中行（空 query / 无匹配保持原地）。
                    let needle = lf.preview.query.as_deref().unwrap_or("").to_lowercase();
                    if !needle.is_empty()
                        && let Some(first) = lf
                            .preview_lines
                            .iter()
                            .position(|l| l.to_lowercase().contains(&needle))
                    {
                        lf.preview.scroll = first;
                        lf.preview.match_line = first;
                    }
                }
                KeyCode::Char('n') | KeyCode::Char('N') => {
                    let needle = lf.preview.query.as_deref().unwrap_or("").to_lowercase();
                    if !needle.is_empty() {
                        let matches: Vec<usize> = lf
                            .preview_lines
                            .iter()
                            .enumerate()
                            .filter(|(_, l)| l.to_lowercase().contains(&needle))
                            .map(|(i, _)| i)
                            .collect();
                        if !matches.is_empty() {
                            let cur = matches
                                .iter()
                                .position(|&m| m >= lf.preview.scroll)
                                .unwrap_or(0);
                            let step = if key.code == KeyCode::Char('n') {
                                1
                            } else {
                                matches.len() - 1
                            };
                            let idx = matches[(cur + step) % matches.len()];
                            lf.preview.scroll = idx;
                            lf.preview.match_line = idx;
                        }
                    }
                }
                KeyCode::Char(c) if !ctrl => {
                    let mut b = lf.viewer_search.take().unwrap_or_default();
                    b.push(c);
                    lf.preview.query = Some(b.clone());
                    lf.viewer_search = Some(b);
                    let needle = lf.preview.query.as_deref().unwrap_or("").to_lowercase();
                    if !needle.is_empty()
                        && let Some(first) = lf
                            .preview_lines
                            .iter()
                            .position(|l| l.to_lowercase().contains(&needle))
                    {
                        lf.preview.scroll = first;
                        lf.preview.match_line = first;
                    }
                }
                _ => {}
            }
            return LiveFindOutcome::Stay((None, None));
        }
        // UX-FIX-1219：查看区搜索已提交时 Esc 先清 query/高亮，保留预览。
        if key.code == KeyCode::Esc && lf.preview.query.is_some() {
            // grep 自动把主查询写入预览用于命中高亮；它不是查看区内的
            // 显式搜索，Esc 仍按 SEARCH-CONTRACT §3.5/§9.1 关闭查看区。
            let auto_grep_highlight = lf.mode == crate::search::SearchKind::Grep
                && lf.preview.query.as_deref() == Some(lf.query.as_str());
            if !auto_grep_highlight {
                lf.preview.query = None;
                lf.preview.match_line = 0;
                return LiveFindOutcome::Stay((None, None));
            }
        }
        // SINGLE-SEARCH-1（用户裁决）：单栏全宽预览态 Enter 执行原 jump_to 并退出
        // 搜索视图，与 w/Esc（仅返回全宽列表）区分；查看区搜索输入态 Enter 已先行处理。
        if single && key.code == KeyCode::Enter {
            let Some(item) = lf.selected().cloned() else {
                *msg = Some("无匹配条目".to_owned());
                return LiveFindOutcome::Stay((None, None));
            };
            let entry = crate::frecency::ScoredEntry {
                path: item.path.to_string_lossy().replace('\\', "/"),
                topic: "file".to_owned(),
                keyword: String::new(),
                score: 0.0,
                grade: crate::frecency::Grade::None,
                last_visit: 0,
            };
            *msg = Some(match crate::app::exec::jump_to(state, &entry) {
                Ok(m) => m,
                Err(e) => e,
            });
            return LiveFindOutcome::Exit;
        }
        // 退出/切回列表。
        match key.code {
            KeyCode::Tab => return LiveFindOutcome::Stay((None, Some(false))),
            KeyCode::Esc | KeyCode::Char('w') => {
                // FIX-19：Esc/w 关闭浏览 pane 回 S2（保留 normal=true）。
                lf.preview_open = false;
                *msg = Some("已关闭预览".to_owned());
                return LiveFindOutcome::Stay((None, Some(false)));
            }
            KeyCode::Char('c') if ctrl => {
                // Ctrl-C 退出整个视图回 S0。
                return LiveFindOutcome::Exit;
            }
            _ => {}
        }
        // 普通查看区导航：共享 preview_nav（j/k/gg/G/N+j/k/Ctrl-d/u/n/N/yy/v/y/z M/zz）。
        let lines = lf.preview_lines.clone();
        let max = lines.len();
        lf.preview.line_count = max;
        lf.preview.total_lines = max;
        let outcome = {
            let mut nav = super::preview_nav::PreviewNav {
                scroll: &mut lf.preview.scroll,
                line_count: max,
                query: &mut lf.preview.query,
                match_index: &mut lf.preview.match_line,
                visual: &mut lf.preview.visual,
                y_pending: &mut lf.preview.y_pending,
                g_pending: &mut lf.preview.g_pending,
                z_pending: &mut lf.preview.z_pending,
                zoom: &mut lf.preview.zoom,
                goto_line: &mut state.viewer_goto_line,
            };
            nav.handle_key(key.code, ctrl, None, viewport_h, &lines)
        };
        match outcome {
            super::preview_nav::PreviewOutcome::Continue => {}
            super::preview_nav::PreviewOutcome::BackToList
            | super::preview_nav::PreviewOutcome::Close => {
                return LiveFindOutcome::Stay((None, Some(false)));
            }
            super::preview_nav::PreviewOutcome::Search => {
                lf.viewer_search = Some(lf.preview.query.clone().unwrap_or_default());
            }
            super::preview_nav::PreviewOutcome::GotoLineInput(buf) => {
                *msg = Some(format!(":{buf}"));
            }
            super::preview_nav::PreviewOutcome::GotoLine { n, clamped } => {
                *msg = Some(if clamped {
                    "行号超出范围，已跳到末行".to_owned()
                } else {
                    format!("已跳到第 {n} 行")
                });
            }
            super::preview_nav::PreviewOutcome::GotoLineCancel => {
                *msg = None;
            }
            super::preview_nav::PreviewOutcome::Copy(text) => {
                if crate::app::exec::copy_to_clipboard(&text) {
                    *msg = Some(format!("已复制 {} 行", text.lines().count()));
                } else {
                    *msg = Some("复制失败：剪贴板不可用".to_owned());
                }
            }
        }
        return LiveFindOutcome::Stay((None, None));
    }

    // SEARCH-CONTRACT：S2 Normal 模式（结果列表导航，输入框隐藏）。
    if normal {
        // FIX-18 / FIX-GPENDING：非 g/G/gi 键一律清 g_pending（SA1-3 保留 gi 两键序列）。
        if lf.g_pending.is_some()
            && key.code != KeyCode::Char('g')
            && key.code != KeyCode::Char('G')
            && !(key.code == KeyCode::Char('i') && lf.g_pending.is_some())
        {
            lf.g_pending = None;
        }
        // GREP-LAYER：`zc` 两键折叠切换（仅 grep 结果；不用 `zf`——它是类型过滤）。
        if lf.z_pending {
            lf.z_pending = false;
            if key.code == KeyCode::Char('c') {
                if lf.mode != crate::search::SearchKind::Grep {
                    *msg = Some("折叠仅用于 grep 结果".to_owned());
                } else {
                    lf.folded = !lf.folded;
                    *msg = Some(if lf.folded {
                        "已折叠（仅文件层）".to_owned()
                    } else {
                        "已展开（文件层 + 匹配行层）".to_owned()
                    });
                }
                return LiveFindOutcome::Stay((None, None));
            }
            // U13：搜索视图禁用 zd/zf/=——`z` 后非 `c` 的按键不回退到单键处理，
            // 避免 z+d 误触发删除（:find 可删）等意外。
            *msg = Some("搜索视图仅支持 zc（折叠）；zd/zf/= 已禁用".to_owned());
            return LiveFindOutcome::Stay((None, None));
        }
        if key.code == KeyCode::Char('z') && !ctrl {
            lf.z_pending = true;
            return LiveFindOutcome::Stay((None, None));
        }
        // GREP-LAYER：不折叠模式的匹配行层不支持多选；折叠后才能 v/t/J/K。
        if lf.mode == crate::search::SearchKind::Grep
            && !lf.folded
            && matches!(
                key.code,
                KeyCode::Char('v') | KeyCode::Char('t') | KeyCode::Char('J') | KeyCode::Char('K')
            )
        {
            *msg = Some("展开模式不支持多选（按 zc 折叠到文件层）".to_owned());
            return LiveFindOutcome::Stay((None, None));
        }
        // SEARCH-4：Visual 模式处理——有 visual anchor 时 v/ Esc 退出；j/k 扩展/收缩选区。
        if let Some(anchor) = lf.visual {
            // FIX-GPENDING：Visual 态同样清 g_pending（防遗留）。
            if lf.g_pending.is_some() {
                lf.g_pending = None;
            }
            // Visual 态：j/k/G/g 带 count 消费 + grep 折叠感知。
            match key.code {
                KeyCode::Char('j') | KeyCode::Down => {
                    let n = count.unwrap_or(1).max(1);
                    if lf.folded && lf.mode == crate::search::SearchKind::Grep {
                        let groups = lf.grep_groups();
                        let g = lf.folded_group();
                        if g + n >= groups.len() && count.is_some() && !groups.is_empty() {
                            *msg = Some(format!("跳至边界: 第 {n} 项不存在"));
                        }
                        let g = (g + n).min(groups.len().saturating_sub(1));
                        lf.cursor = lf.folded_group_cursor(g);
                    } else {
                        if lf.cursor + n >= lf.filtered.len()
                            && count.is_some()
                            && !lf.filtered.is_empty()
                        {
                            *msg = Some(format!("跳至边界: 第 {n} 项不存在"));
                        }
                        lf.cursor = (lf.cursor + n).min(lf.filtered.len().saturating_sub(1));
                    }
                }
                KeyCode::Char('k') | KeyCode::Up => {
                    let n = count.unwrap_or(1).max(1);
                    if lf.folded && lf.mode == crate::search::SearchKind::Grep {
                        let g = lf.folded_group();
                        if g < n && count.is_some() {
                            *msg = Some(format!("跳至边界: 第 {n} 项不存在"));
                        }
                        lf.cursor = lf.folded_group_cursor(g.saturating_sub(n));
                    } else {
                        if lf.cursor < n && count.is_some() {
                            *msg = Some(format!("跳至边界: 第 {n} 项不存在"));
                        }
                        lf.cursor = lf.cursor.saturating_sub(n);
                    }
                }
                KeyCode::Char('d') if ctrl => {
                    // U10：Ctrl-d 半页下移（对齐目录列表 Normal）。
                    let half = (viewport_h.saturating_sub(1) / 2).max(1);
                    if lf.folded && lf.mode == crate::search::SearchKind::Grep {
                        let groups = lf.grep_groups();
                        let g = (lf.folded_group() + half).min(groups.len().saturating_sub(1));
                        lf.cursor = lf.folded_group_cursor(g);
                    } else {
                        lf.cursor = (lf.cursor + half).min(lf.filtered.len().saturating_sub(1));
                    }
                }
                KeyCode::Char('u') if ctrl => {
                    // U10：Ctrl-u 半页上移（对齐目录列表 Normal）。
                    let half = (viewport_h.saturating_sub(1) / 2).max(1);
                    if lf.folded && lf.mode == crate::search::SearchKind::Grep {
                        let g = lf.folded_group().saturating_sub(half);
                        lf.cursor = lf.folded_group_cursor(g);
                    } else {
                        lf.cursor = lf.cursor.saturating_sub(half);
                    }
                }
                KeyCode::Char('G') => {
                    lf.g_pending = None;
                    let n = count.unwrap_or(lf.filtered.len());
                    if lf.folded && lf.mode == crate::search::SearchKind::Grep {
                        let groups = lf.grep_groups();
                        if n > groups.len() && !groups.is_empty() {
                            *msg = Some(format!("跳至边界: 第 {n} 项不存在"));
                        }
                        let g = (n - 1).min(groups.len().saturating_sub(1));
                        lf.cursor = lf.folded_group_cursor(g);
                    } else {
                        if n > lf.filtered.len() && !lf.filtered.is_empty() {
                            *msg = Some(format!("跳至边界: 第 {n} 项不存在"));
                        }
                        lf.cursor = (n - 1).min(lf.filtered.len().saturating_sub(1));
                    }
                }
                KeyCode::Char('g') => {
                    // FIX-GPENDING：Visual 态 g 也走两键序列 — 第一键存 count，第二键消费。
                    if let Some(n) = lf.g_pending {
                        lf.g_pending = None;
                        let target = n.max(1);
                        if lf.folded && lf.mode == crate::search::SearchKind::Grep {
                            let groups = lf.grep_groups();
                            if target > groups.len() && !groups.is_empty() {
                                *msg = Some(format!("跳至边界: 第 {target} 项不存在"));
                            }
                            lf.cursor = lf.folded_group_cursor(target - 1);
                        } else {
                            if target > lf.filtered.len() && !lf.filtered.is_empty() {
                                *msg = Some(format!("跳至边界: 第 {target} 项不存在"));
                            }
                            lf.cursor = (target - 1).min(lf.filtered.len().saturating_sub(1));
                        }
                    } else {
                        lf.g_pending = Some(count.unwrap_or(1).max(1));
                    }
                }
                KeyCode::Char('v') | KeyCode::Esc => {
                    // v/Esc 退出 Visual 回 S2 Normal（清空选区）。
                    lf.visual = None;
                }
                KeyCode::Char(':') => {
                    // SEARCH-UX-6：S3 不响应命令模式（不留白名单）；选区保留。
                    *msg = Some("搜索结果视图内不响应命令模式（Esc 退出后可用）".to_owned());
                }
                KeyCode::Char('u') if !ctrl => {
                    // REPLACE-4：u 撤销（与目录列表同键，选区保留）。
                    undo_last(state, msg);
                    return LiveFindOutcome::Stay((None, None));
                }
                KeyCode::Char('c') if ctrl => {
                    // Ctrl-C 退出整个视图回 S0。
                    *msg = None;
                    return LiveFindOutcome::Exit;
                }
                KeyCode::Char('t') => {
                    // SEARCH-4 + C09：S3 t 标记 anchor..=cursor 范围内所有条目（整段翻转），
                    // 提交后退出 Visual 回 S2（与目录列表一致）。
                    if let Some(anchor) = lf.visual {
                        let lo = anchor.min(lf.cursor);
                        let hi = anchor.max(lf.cursor);
                        let all_marked = (lo..=hi).all(|idx| lf.tags.contains(&idx));
                        let count = hi - lo + 1;
                        if all_marked {
                            for idx in lo..=hi {
                                lf.tags.remove(&idx);
                            }
                        } else {
                            for idx in lo..=hi {
                                lf.tags.insert(idx);
                            }
                        }
                        *msg = Some(format!(
                            "{} {count} 个标记",
                            if all_marked { "已取消" } else { "已提交" }
                        ));
                        lf.visual = None;
                    }
                }
                // FIND-KEYS：d/D——与 Normal 分支同逻辑（mode 守卫 + 多选删除）。
                KeyCode::Char('d') | KeyCode::Char('D') => {
                    if lf.mode == crate::search::SearchKind::Grep {
                        *msg = Some("grep 结果只读，请退出后在目录列表操作".to_owned());
                    } else {
                        let lo = anchor.min(lf.cursor);
                        let hi = anchor.max(lf.cursor);
                        let mut paths: Vec<std::path::PathBuf> = (lo..=hi)
                            .filter_map(|idx| lf.filtered.get(idx).and_then(|&i| lf.all.get(i)))
                            .map(|i| i.path.clone())
                            .collect();
                        for idx in &lf.tags {
                            if let Some(&fi) = lf.filtered.get(*idx)
                                && let Some(item) = lf.all.get(fi)
                                && !paths.contains(&item.path)
                            {
                                paths.push(item.path.clone());
                            }
                        }
                        if paths.is_empty() {
                            *msg = Some("无选中条目".to_owned());
                        } else {
                            paths.sort();
                            return LiveFindOutcome::ConfirmDelete(paths);
                        }
                    }
                }
                _ => {}
            }
            lf.sync_preview_to_selection();
            return LiveFindOutcome::Stay((None, None));
        }

        // S2 Normal（非 Visual）按键处理。
        match key.code {
            // SEARCH-COUNT-N：`Nn`/`NN` 在结果列表中环绕跳转对应次数。
            KeyCode::Char('n') | KeyCode::Char('N') if !ctrl && !lf.y_pending => {
                let n = count.unwrap_or(1).max(1);
                let forward = key.code == KeyCode::Char('n');
                let query = lf.query.trim().to_owned();
                if query.is_empty() {
                    *msg = Some("未设置搜索词（先用 / 搜索）".to_owned());
                } else {
                    let len = lf.filtered.len();
                    let mut ok = len > 0;
                    for _ in 0..n {
                        let start = if forward {
                            lf.cursor.saturating_add(1)
                        } else {
                            (lf.cursor + len.saturating_sub(1)).max(1) % len.max(1)
                        };
                        if let Some(pos) = lf.find_result_match(&query, start, forward) {
                            lf.cursor = pos;
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    if !ok {
                        *msg = Some("无匹配".to_owned());
                    }
                }
                lf.sync_preview_to_selection();
                return LiveFindOutcome::Stay((None, None));
            }
            // SEARCH-UX-1：Esc 与 Ctrl-C 分开写——此前合成一个或模式并挂 `if ctrl`
            // 守卫，守卫覆盖整个或模式，Esc 永远匹配不上、落到默认分支被忽略。
            KeyCode::Esc => {
                // SA1-FOLLOWUP-1：与目录列表 Normal Esc 对齐——有 Visual/tags 时
                // 第一下仅清空当前视图多选（留在 S2），再按才退出搜索视图回 S0。
                if lf.visual.is_some() || !lf.tags.is_empty() {
                    lf.visual = None;
                    lf.tags.clear();
                    *msg = None;
                    return LiveFindOutcome::Stay((None, None));
                }
                *msg = None;
                return LiveFindOutcome::Exit;
            }
            KeyCode::Char('c') if ctrl => {
                // Ctrl-C：退出搜索视图回 S0（stop 后台）。
                *msg = None;
                return LiveFindOutcome::Exit;
            }
            KeyCode::Char('v') => {
                // SEARCH-4：v 进 Visual。anchor 为当前 cursor。
                lf.visual = Some(lf.cursor);
                return LiveFindOutcome::Stay((None, None));
            }
            KeyCode::Char('/') => {
                // / 回 S1，保留 query 可编辑（光标回 0 让用户能立刻看到 query）。
                lf.cursor = 0;
                return LiveFindOutcome::Stay((Some(false), Some(false)));
            }
            KeyCode::Char(':') => {
                // SEARCH-UX-6：S2 不响应命令模式（不留 :help / :q 白名单；
                // 查看区焦点 S2'/S3' 本就落到默认的无操作）。
                *msg = Some("搜索结果视图内不响应命令模式（Esc 退出后可用）".to_owned());
            }
            KeyCode::Char('u') if !ctrl => {
                // REPLACE-4：u 撤销（与目录列表同键）——`:replace` 的会话级撤销；
                // grep 结果列表被移除的条目随之恢复（COMMAND-CONTRACT §10.6）。
                undo_last(state, msg);
                return LiveFindOutcome::Stay((None, None));
            }
            KeyCode::Tab => {
                // FIX-19：浏览须先经 w 开启（与目录列表/frecency 同模型）——
                // 未开启时 Tab 只提示，不切焦点。
                if !lf.preview_open {
                    *msg = Some("预览未开启（按 w 打开）".to_owned());
                    return LiveFindOutcome::Stay((None, None));
                }
                // Tab 切查看区（查看区焦点 S2'）；若查看区状态未对齐当前条目先同步。
                if !lf.preview_matches_selection() {
                    lf.sync_preview_to_selection();
                }
                return LiveFindOutcome::Stay((None, Some(true)));
            }
            KeyCode::Char('w') => {
                // SINGLE-SEARCH-1：单栏下 w 直接开启全宽预览并聚焦（省去 Tab；
                // :grep 进入时虽 preview_open=true 但焦点在列表，w 仍进全宽预览）。
                if single {
                    lf.preview_open = true;
                    lf.sync_preview_to_selection();
                    *msg = Some("已打开全宽预览（w/Esc 返回列表）".to_owned());
                    return LiveFindOutcome::Stay((None, Some(true)));
                }
                // FIX-19：w 开启/关闭浏览 pane（对齐 VIEW-CONTRACT S0→S1；
                // :find 默认关、:grep 默认开，此处为切换）。
                lf.preview_open = !lf.preview_open;
                if lf.preview_open {
                    lf.sync_preview_to_selection();
                    *msg = Some("已开启预览（Tab 进入查看）".to_owned());
                } else {
                    *msg = Some("已关闭预览".to_owned());
                }
                return LiveFindOutcome::Stay((None, None));
            }
            KeyCode::Char('i') if lf.g_pending.is_some() => {
                // SA1-3：`gi` 两键序列——基于当前结果所在目录查找 git 仓库并启动 git TUI。
                lf.g_pending = None;
                return LiveFindOutcome::External(LiveFindExternal::GitTui {
                    dir: live_find_result_dir(lf),
                });
            }
            KeyCode::Char('e') => {
                // SA1-3：`e` 新窗口优先打开 $EDITOR 编辑当前结果文件。
                match lf.selected() {
                    Some(item) if item.path.is_dir() => {
                        *msg = Some("目录不支持编辑".to_owned());
                    }
                    Some(item) => {
                        return LiveFindOutcome::External(LiveFindExternal::Edit {
                            path: item.path.clone(),
                        });
                    }
                    None => *msg = Some("无匹配条目".to_owned()),
                }
                return LiveFindOutcome::Stay((None, None));
            }
            KeyCode::Char('s') => {
                // SA1-3：`s` 新窗口优先在当前结果所在目录启动 shell。
                return LiveFindOutcome::External(LiveFindExternal::Shell {
                    dir: live_find_result_dir(lf),
                });
            }
            KeyCode::Char('t') => {
                // SEARCH-4：t 标记当前 filtered 条目。
                if !lf.tags.remove(&lf.cursor) {
                    lf.tags.insert(lf.cursor);
                }
                lf.y_pending = false;
                return LiveFindOutcome::Stay((None, None));
            }
            KeyCode::Char('J') => {
                // SEARCH-4：S2 J 连续选中——下移一行并标记该行。
                lf.tags.insert(lf.cursor);
                lf.cursor = (lf.cursor + 1).min(lf.filtered.len().saturating_sub(1));
                lf.tags.insert(lf.cursor);
                lf.y_pending = false;
                lf.sync_preview_to_selection();
                return LiveFindOutcome::Stay((None, None));
            }
            KeyCode::Char('K') => {
                // SEARCH-4：S2 K 连续选中——上移一行并标记该行。
                lf.tags.insert(lf.cursor);
                lf.cursor = lf.cursor.saturating_sub(1);
                lf.tags.insert(lf.cursor);
                lf.y_pending = false;
                lf.sync_preview_to_selection();
                return LiveFindOutcome::Stay((None, None));
            }
            KeyCode::Char('y') => {
                // FIND-KEYS：y 序列——yy 路径 / yn basename / yf 全路径 / yc 内容。
                if lf.y_pending {
                    lf.y_pending = false;
                    let y_count = lf.y_count.take();
                    let texts = lf.yank_texts(y_count);
                    if texts.is_empty() {
                        *msg = Some("无内容可复制".to_owned());
                        return LiveFindOutcome::Stay((None, None));
                    }
                    let count = texts.len();
                    let text = texts.join("\n");
                    if crate::app::exec::copy_to_clipboard(&text) {
                        *msg = Some(format!("已复制 {count} 项到剪贴板"));
                    } else {
                        *msg = Some("复制失败".to_owned());
                    }
                    return LiveFindOutcome::Stay((None, None));
                }
                lf.y_pending = true;
                lf.y_count = count;
                return LiveFindOutcome::Stay((None, None));
            }
            // FIND-KEYS：yn / yf / yc / yC——y 待决后按 n/f/c/C。
            KeyCode::Char('n') | KeyCode::Char('f') | KeyCode::Char('c') | KeyCode::Char('C')
                if lf.y_pending =>
            {
                lf.y_pending = false;
                // YANK-ALIGN-3：yn/yf/yc 与 yy 同源选集（Visual/tags/数字前缀）。
                let y_count = lf.y_count.take();
                let paths = lf.yank_paths(y_count);
                if paths.is_empty() {
                    *msg = Some("无选中条目".to_owned());
                    return LiveFindOutcome::Stay((None, None));
                }
                if key.code == KeyCode::Char('c') {
                    // yc = 复制文件对象（对齐 vifm），不是文件内容。
                    let n = paths.len();
                    if crate::app::exec::copy_file_objects_to_clipboard(&paths) {
                        *msg = Some(format!("已复制 {n} 个文件对象"));
                    } else {
                        *msg = Some("复制失败：剪贴板不可用".to_owned());
                    }
                    return LiveFindOutcome::Stay((None, None));
                }
                let payload: String = if key.code == KeyCode::Char('n') {
                    paths
                        .iter()
                        .map(|p| {
                            p.file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_default()
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                } else if key.code == KeyCode::Char('C') {
                    // yC = 复制文件内容（旧 yc 语义）。
                    let mut parts: Vec<String> = Vec::new();
                    for p in &paths {
                        match std::fs::read_to_string(p) {
                            Ok(t) => parts.push(t),
                            Err(_) => {
                                *msg = Some(format!("复制内容失败: {}", p.display()));
                                return LiveFindOutcome::Stay((None, None));
                            }
                        }
                    }
                    parts.join("\n")
                } else {
                    paths
                        .iter()
                        .map(|p| p.to_string_lossy().replace('\\', "/"))
                        .collect::<Vec<_>>()
                        .join("\n")
                };
                if crate::app::exec::copy_to_clipboard(&payload) {
                    *msg = Some(format!("已复制 {} 项", paths.len()));
                } else {
                    *msg = Some("复制失败".to_owned());
                }
                return LiveFindOutcome::Stay((None, None));
            }
            KeyCode::Char('j') | KeyCode::Down => {
                let n = count.unwrap_or(1).max(1);
                if lf.folded && lf.mode == crate::search::SearchKind::Grep {
                    let groups = lf.grep_groups();
                    let g = lf.folded_group();
                    if g + n >= groups.len() && count.is_some() && !groups.is_empty() {
                        *msg = Some(format!("跳至边界: 第 {n} 项不存在"));
                    }
                    let g = (g + n).min(groups.len().saturating_sub(1));
                    lf.cursor = lf.folded_group_cursor(g);
                } else {
                    if lf.cursor + n >= lf.filtered.len()
                        && count.is_some()
                        && !lf.filtered.is_empty()
                    {
                        *msg = Some(format!("跳至边界: 第 {n} 项不存在"));
                    }
                    lf.cursor = (lf.cursor + n).min(lf.filtered.len().saturating_sub(1));
                }
            }
            KeyCode::Char('k') | KeyCode::Up => {
                let n = count.unwrap_or(1).max(1);
                if lf.folded && lf.mode == crate::search::SearchKind::Grep {
                    let g = lf.folded_group();
                    if g < n && count.is_some() {
                        *msg = Some(format!("跳至边界: 第 {n} 项不存在"));
                    }
                    lf.cursor = lf.folded_group_cursor(g.saturating_sub(n));
                } else {
                    if lf.cursor < n && count.is_some() {
                        *msg = Some(format!("跳至边界: 第 {n} 项不存在"));
                    }
                    lf.cursor = lf.cursor.saturating_sub(n);
                }
            }
            KeyCode::Char('d') if ctrl => {
                // U10：Ctrl-d 半页下移（对齐目录列表 Normal）。
                let half = (viewport_h.saturating_sub(1) / 2).max(1);
                if lf.folded && lf.mode == crate::search::SearchKind::Grep {
                    let groups = lf.grep_groups();
                    let g = (lf.folded_group() + half).min(groups.len().saturating_sub(1));
                    lf.cursor = lf.folded_group_cursor(g);
                } else {
                    lf.cursor = (lf.cursor + half).min(lf.filtered.len().saturating_sub(1));
                }
            }
            KeyCode::Char('u') if ctrl => {
                // U10：Ctrl-u 半页上移（对齐目录列表 Normal）。
                let half = (viewport_h.saturating_sub(1) / 2).max(1);
                if lf.folded && lf.mode == crate::search::SearchKind::Grep {
                    let g = lf.folded_group().saturating_sub(half);
                    lf.cursor = lf.folded_group_cursor(g);
                } else {
                    lf.cursor = lf.cursor.saturating_sub(half);
                }
            }
            KeyCode::Char('G') => {
                // FIX-GPENDING：G 跳末尾；消费 pending（对齐目录列表）。
                lf.g_pending = None;
                let n = count.unwrap_or(lf.filtered.len());
                if lf.folded && lf.mode == crate::search::SearchKind::Grep {
                    let groups = lf.grep_groups();
                    if n > groups.len() && !groups.is_empty() {
                        *msg = Some(format!("跳至边界: 第 {n} 项不存在"));
                    }
                    let g = (n - 1).min(groups.len().saturating_sub(1));
                    lf.cursor = lf.folded_group_cursor(g);
                } else {
                    if n > lf.filtered.len() && !lf.filtered.is_empty() {
                        *msg = Some(format!("跳至边界: 第 {n} 项不存在"));
                    }
                    lf.cursor = (n - 1).min(lf.filtered.len().saturating_sub(1));
                }
            }
            KeyCode::Char('g') => {
                // FIX-GPENDING：两键序列 — 第一次按存 count 挂起，第二次按消费存的 count。
                if let Some(n) = lf.g_pending {
                    lf.g_pending = None;
                    let target = n.max(1);
                    if lf.folded && lf.mode == crate::search::SearchKind::Grep {
                        let groups = lf.grep_groups();
                        if target > groups.len() && !groups.is_empty() {
                            *msg = Some(format!("跳至边界: 第 {target} 项不存在"));
                        }
                        lf.cursor = lf.folded_group_cursor(target - 1);
                    } else {
                        if target > lf.filtered.len() && !lf.filtered.is_empty() {
                            *msg = Some(format!("跳至边界: 第 {target} 项不存在"));
                        }
                        lf.cursor = (target - 1).min(lf.filtered.len().saturating_sub(1));
                    }
                } else {
                    lf.g_pending = Some(count.unwrap_or(1).max(1));
                }
            }
            KeyCode::Char('l') | KeyCode::Enter => {
                // SINGLE-SEARCH-1：单栏 :grep 下 l/Enter 打开全宽内容预览并定位命中行，
                // 不退出搜索视图；预览态 Enter 才执行 jump_to。
                if single && lf.mode == crate::search::SearchKind::Grep {
                    lf.preview_open = true;
                    lf.sync_preview_to_selection();
                    *msg = Some("已打开全宽预览（w/Esc 返回列表）".to_owned());
                    return LiveFindOutcome::Stay((None, Some(true)));
                }
                // 执行跳转（同 M55-2 Enter 逻辑）。
                let Some(item) = lf.selected().cloned() else {
                    *msg = Some("无匹配条目".to_owned());
                    return LiveFindOutcome::Stay((None, None));
                };
                let entry = crate::frecency::ScoredEntry {
                    path: item.path.to_string_lossy().replace('\\', "/"),
                    topic: "file".to_owned(),
                    keyword: String::new(),
                    score: 0.0,
                    grade: crate::frecency::Grade::None,
                    last_visit: 0,
                };
                *msg = Some(match crate::app::exec::jump_to(state, &entry) {
                    Ok(m) => m,
                    Err(e) => e,
                });
                return LiveFindOutcome::Exit;
            }
            // FIND-KEYS / ALIGN-CONFIRM：d——多选（tags/visual）时弹确认对话框；
            // 无多选时 dd 两键删除当前项；D 单键永久删除当前项。
            KeyCode::Char('d') | KeyCode::Char('D') => {
                if lf.mode == crate::search::SearchKind::Grep {
                    *msg = Some("grep 结果只读，请退出后在目录列表操作".to_owned());
                    lf.d_pending = false;
                } else if !lf.tags.is_empty() || lf.visual.is_some() {
                    // ALIGN-CONFIRM：多选删除——收集选中路径，返回确认对话框。
                    lf.d_pending = false;
                    let mut paths: Vec<std::path::PathBuf> = if let Some(anchor) = lf.visual {
                        let lo = anchor.min(lf.cursor);
                        let hi = anchor.max(lf.cursor);
                        (lo..=hi)
                            .filter_map(|idx| lf.filtered.get(idx).and_then(|&i| lf.all.get(i)))
                            .map(|i| i.path.clone())
                            .collect()
                    } else {
                        lf.tags
                            .iter()
                            .filter_map(|&idx| lf.filtered.get(idx).and_then(|&i| lf.all.get(i)))
                            .map(|i| i.path.clone())
                            .collect()
                    };
                    if paths.is_empty() {
                        *msg = Some("无选中条目".to_owned());
                    } else {
                        paths.sort();
                        return LiveFindOutcome::ConfirmDelete(paths);
                    }
                } else if key.code == KeyCode::Char('D') {
                    lf.d_pending = false;
                    let Some(item) = lf.selected().cloned() else {
                        *msg = Some("无选中条目".to_owned());
                        return LiveFindOutcome::Stay((None, None));
                    };
                    let path = item.path.clone();
                    let mut m = None;
                    let priv_op =
                        crate::app::exec::execute_delete(state, &mut m, path.clone(), true, None);
                    if let Some(_po) = priv_op {
                        *msg = Some("权限不足".to_owned());
                    } else {
                        *msg = m;
                    }
                    let lf = state.live_find.as_mut().expect("live_find checked");
                    lf.all.retain(|i| i.path != path);
                    lf.refilter();
                    if lf.cursor >= lf.filtered.len() && !lf.filtered.is_empty() {
                        lf.cursor = lf.filtered.len() - 1;
                    }
                    lf.sync_preview_to_selection();
                    return LiveFindOutcome::Stay((None, None));
                } else if lf.d_pending {
                    // ALIGN-CONFIRM：dd 不直接删除，与目录列表一致先弹确认。
                    lf.d_pending = false;
                    let Some(item) = lf.selected().cloned() else {
                        *msg = Some("无选中条目".to_owned());
                        return LiveFindOutcome::Stay((None, None));
                    };
                    return LiveFindOutcome::ConfirmDelete(vec![item.path]);
                } else {
                    lf.d_pending = true;
                    *msg = Some("d".to_owned());
                }
            }
            _ => {}
        }
        lf.sync_preview_to_selection();
        return LiveFindOutcome::Stay((None, None));
    }

    // SEARCH-CONTRACT：S1 Search 输入模式。
    match key.code {
        KeyCode::Esc => {
            // FIND-UNIFY：S1 Esc → S2（列表浏览），不退出搜索视图。
            lf.sync_preview_to_selection();
            return LiveFindOutcome::Stay((Some(true), Some(false)));
        }
        KeyCode::Backspace => {
            lf.query.pop();
            lf.cursor = 0;
            lf.refilter();
        }
        KeyCode::Enter => {
            // FIND-UNIFY：S1 Enter → 跳转高亮项并退出搜索视图。
            if !lf.filtered.is_empty() {
                let Some(item) = lf.selected().cloned() else {
                    *msg = Some("无匹配条目".to_owned());
                    return LiveFindOutcome::Stay((None, None));
                };
                let entry = crate::frecency::ScoredEntry {
                    path: item.path.to_string_lossy().replace('\\', "/"),
                    topic: "file".to_owned(),
                    keyword: String::new(),
                    score: 0.0,
                    grade: crate::frecency::Grade::None,
                    last_visit: 0,
                };
                *msg = Some(match crate::app::exec::jump_to(state, &entry) {
                    Ok(m) => m,
                    Err(e) => e,
                });
                return LiveFindOutcome::Exit;
            }
            // 无匹配：进 S2 浏览空列表。
            lf.sync_preview_to_selection();
            return LiveFindOutcome::Stay((Some(true), Some(false)));
        }
        KeyCode::Down | KeyCode::Char('j') if ctrl => {
            lf.cursor = (lf.cursor + 1).min(lf.filtered.len().saturating_sub(1));
        }
        KeyCode::Up | KeyCode::Char('k') if ctrl => {
            lf.cursor = lf.cursor.saturating_sub(1);
        }
        KeyCode::Down => {
            lf.cursor = (lf.cursor + 1).min(lf.filtered.len().saturating_sub(1));
        }
        KeyCode::Up => {
            lf.cursor = lf.cursor.saturating_sub(1);
        }
        KeyCode::Char(c) => {
            // 输入字符加入 query 并重过滤。
            lf.query.push(c);
            lf.cursor = 0;
            lf.refilter();
        }
        _ => {}
    }
    LiveFindOutcome::Stay((None, None))
}

/// M89-2：标记当前条目并沿方向移动 N 步（共 N+1 项）。
fn tag_move_impl(state: &mut AppState, msg: &mut Option<String>, down: bool, n: usize) {
    let tab = state.active_tab_mut();
    if tab.on_parent_row {
        *msg = Some("`..` 行仅导航".to_owned());
        return;
    }
    let right = tab.focus == crate::tab::Focus::Right;
    let len = if right {
        tab.right.entries.len()
    } else {
        tab.entries.len()
    };
    if len == 0 {
        return;
    }
    let mut cursor = if right { tab.right.cursor } else { tab.cursor };
    let mut tagged = 0usize;
    for step in 0..=n {
        let name = if right {
            tab.right.entries.get(cursor).map(|e| e.name.clone())
        } else {
            tab.entries.get(cursor).map(|e| e.name.clone())
        };
        if let Some(name) = name {
            if right {
                tab.right.tags.insert(name);
            } else {
                tab.tags.insert(name);
            }
            tagged += 1;
        }
        if step < n {
            cursor =
                (cursor as isize + if down { 1 } else { -1 }).clamp(0, len as isize - 1) as usize;
        }
    }
    if right {
        tab.right.cursor = cursor;
    } else {
        tab.cursor = cursor;
    }
    *msg = Some(format!("J/K 已标记 {tagged} 项"));
}

/// M86-2：删除指定下标的 frecency 记录（仅数据，不删文件）；`u` 可恢复。
#[allow(dead_code)]
pub(crate) fn frecency_delete_indices(
    pane: &mut crate::tab::FrecencyPane,
    indices: Vec<usize>,
    msg: &mut Option<String>,
) {
    let visible = filter_frecency_pane(pane);
    let targets: Vec<_> = indices
        .iter()
        .filter_map(|i| visible.get(*i).cloned())
        .collect();
    let count = targets.len();
    // LIST-CURSOR-1：统一删除光标定位——区块后下一项，无则上方第一个。
    let del_idx: Vec<usize> = {
        let mut v: Vec<usize> = indices
            .iter()
            .copied()
            .filter(|i| *i < visible.len())
            .collect();
        v.sort_unstable();
        v.dedup();
        v
    };
    let batch: Vec<(String, String)> = targets
        .iter()
        .map(|e| (e.topic.clone(), e.path.clone()))
        .collect();
    let _ = crate::frecency::remove_entries(&batch);
    for entry in &batch {
        pane.last_deleted_many.push(entry.clone());
        pane.entries.retain(|e| e.path != entry.1);
    }
    let remain: Vec<_> = filter_frecency_pane(pane);
    let target = crate::tab::post_delete_cursor(&del_idx, visible.len());
    pane.cursor = target.min(remain.len().saturating_sub(1));
    *msg = Some(format!("已删除 {count} 条 frecency 记录（u 恢复）"));
}

/// RECENT-2/3：S2 Normal 下 `M` 切换 Frecency ↔ Recent 排序：从同一数据源
/// 重载目标模式条目（Recent = last_visit 倒序），按路径保持光标条目。
pub(crate) fn frecency_toggle_sort(state: &mut AppState, msg: &mut Option<String>) {
    let (target, current_path) = {
        let Some(pane) = state.active_tab().pane_frecency.as_ref() else {
            return;
        };
        let visible = crate::app::exec::filter_frecency_pane(pane);
        let current = visible.get(pane.cursor).map(|e| e.path.clone());
        (pane.sort_mode.toggled(), current)
    };
    let kind = match target {
        crate::tab::FrecencySortMode::Recent => JumpKind::Recent,
        crate::tab::FrecencySortMode::Frecency => JumpKind::Unified,
    };
    let loaded = load_jump_entries(state, kind).map(without_cmd_topic);
    let active = state.active;
    let Some(pane) = state.tabs[active].pane_frecency.as_mut() else {
        return;
    };
    match loaded {
        Ok(entries) => {
            pane.entries = entries;
            pane.sort_mode = target;
            pane.visual = None;
            pane.g_pending = None;
            pane.d_pending = false;
            pane.y_pending = false;
            pane.r_pending = false;
            let visible = crate::app::exec::filter_frecency_pane(pane);
            pane.cursor = current_path
                .and_then(|p| visible.iter().position(|e| e.path == p))
                .unwrap_or(0)
                .min(visible.len().saturating_sub(1));
            *msg = Some(format!("排序模式: {}", target.label()));
        }
        Err(e) => *msg = Some(format!("切换排序失败: {e}")),
    }
}

/// SA1-FOLLOWUP-1：关闭 `o`/`:recent`/`:j`/`:J` 面板并清零跨会话多选标记。
pub(crate) fn close_frecency_pane(state: &mut AppState) {
    state.active_tab_mut().pane_frecency = None;
    state.frecency_tags.clear();
}

pub(crate) fn frec_pane_key(
    state: &mut AppState,
    input: &mut InputState,
    msg: &mut Option<String>,
    key: KeyEvent,
    viewport_h: u16,
) -> Outcome {
    let _fixed_side = state.config.preview.fixed_side;
    let preview_cfg = state.config.preview.frecency_preview;
    let single = state.config.ui.layout() == crate::config::LayoutMode::Single;
    // M121：预览焦点行数据在借用 pane 之前算好，避免借用冲突。
    let preview_focused = state
        .active_tab()
        .pane_frecency
        .as_ref()
        .is_some_and(|p| p.preview_focus);
    let preview_lines = if preview_focused {
        state.preview_focus_lines().unwrap_or_default()
    } else {
        Vec::new()
    };
    let preview_total = if preview_focused {
        frecency_preview_line_count(state)
    } else {
        0
    };
    // SEARCH-UX-6：frecency 面板 Normal 态的替换入口（默认 R，keymap 可改绑；
    // 与搜索结果视图同一个键）。预览焦点 / 输入搜索态 / 二次确认 / r 待确认期间
    // 不触发。须在借用 pane 之前判定（启动流程要 &mut AppState）。
    let replace_eligible = state.active_tab().pane_frecency.as_ref().is_some_and(|p| {
        p.normal && !p.preview_focus && !p.r_pending && p.pending_confirm.is_none()
    });
    if replace_eligible && key.kind == KeyEventKind::Press {
        match replace_key_action(state, input, msg, key) {
            ReplaceKeyOutcome::Entered => return Outcome::EnterReplace,
            ReplaceKeyOutcome::Failed => return Outcome::Continue,
            ReplaceKeyOutcome::NotReplace => {}
        }
    }
    // RECENT-2：S2（Normal）`M` 切换 Frecency/Recent；S1（Search）下 M 仍是输入字符。
    let sort_toggle_eligible = state.active_tab().pane_frecency.as_ref().is_some_and(|p| {
        p.normal
            && !p.preview_focus
            && p.visual.is_none()
            && p.pending_confirm.is_none()
            && !p.r_pending
    });
    if sort_toggle_eligible
        && key.kind == KeyEventKind::Press
        && key.code == KeyCode::Char('M')
        && !key.modifiers.contains(KeyModifiers::CONTROL)
        && !key.modifiers.contains(KeyModifiers::ALT)
    {
        frecency_toggle_sort(state, msg);
        return Outcome::Continue;
    }
    // VIEW-LINE：直接按字段借用 tabs，才能同时借用 `viewer_goto_line`（方法调用
    // 会整体借用 state，导致两个可变借用冲突）。
    let active = state.active;
    let Some(pane) = state.tabs[active].pane_frecency.as_mut() else {
        return Outcome::Continue;
    };
    // M121：仅当「已知上次目标」发生变化才重置，首次同步只记录路径。
    let now_path = frecency_visible_entry(pane).map(|e| e.path);
    if let Some(old) = pane.preview_last_path.clone()
        && now_path.as_deref() != Some(old.as_str())
    {
        pane.preview_scroll = 0;
        pane.preview_query = None;
        pane.preview_match = 0;
        pane.preview_visual = None;
        pane.preview_y_pending = false;
        pane.g_pending = None;
        pane.z_pending = false;
    }
    // 必须记录新目标：否则旧路径永久不匹配，每次按键都重跑上面的重置，
    // 把刚按下的 g 前缀清掉（gg/Ngg 卡住）。
    pane.preview_last_path = now_path;
    if key.kind != KeyEventKind::Press {
        return Outcome::Continue;
    }
    // M107-5：弹出确认优先拦截所有键——FIX-SA1-2：j/k 浏览、y/Enter 执行，其它取消。
    if let Some(mut confirm) = pane.pending_confirm.take() {
        let h = crate::app::render::CONFIRM_LIST_HEIGHT;
        let max = confirm.lines.len().saturating_sub(1);
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => {
                confirm.cursor = confirm.cursor.saturating_add(1).min(max);
                if confirm.cursor >= confirm.scroll + h {
                    confirm.scroll = confirm.cursor - h + 1;
                }
                pane.pending_confirm = Some(confirm);
                return Outcome::Continue;
            }
            KeyCode::Char('k') | KeyCode::Up => {
                confirm.cursor = confirm.cursor.saturating_sub(1);
                if confirm.cursor < confirm.scroll {
                    confirm.scroll = confirm.cursor;
                }
                pane.pending_confirm = Some(confirm);
                return Outcome::Continue;
            }
            _ => {}
        }
        match key.code {
            KeyCode::Char('y') | KeyCode::Enter => match confirm.action {
                crate::tab::FrecencyConfirmAction::Delete(targets) => {
                    // LIST-CURSOR-1：批量删除后光标定位到区块后下一项；无则上方第一个。
                    let visible = filter_frecency_pane(pane);
                    let mut deleted_indices: Vec<usize> = targets
                        .iter()
                        .filter_map(|(_, p)| visible.iter().position(|e| &e.path == p))
                        .collect();
                    deleted_indices.sort_unstable();
                    deleted_indices.dedup();
                    let batch: Vec<(String, String)> = targets
                        .iter()
                        .map(|(t, p)| (t.clone(), p.clone()))
                        .collect();
                    let _ = crate::frecency::remove_entries(&batch);
                    for (topic, path) in &batch {
                        pane.last_deleted_many.push((topic.clone(), path.clone()));
                        pane.entries.retain(|e| e.path != *path);
                    }
                    let remain = filter_frecency_pane(pane);
                    let old_len = visible.len();
                    let target = crate::tab::post_delete_cursor(&deleted_indices, old_len);
                    pane.cursor = target.min(remain.len().saturating_sub(1));
                    *msg = Some(format!(
                        "已删除 {} 条 frecency 记录（u 恢复）",
                        targets.len()
                    ));
                }
                crate::tab::FrecencyConfirmAction::RemoveBookmark(topic, path, keyword) => {
                    match crate::frecency::set_keyword_topic_now(&path, &topic, "") {
                        Ok(()) => {
                            pane.last_keyword = Some((topic, path.clone(), keyword.clone()));
                            if let Some(e) = pane.entries.iter_mut().find(|e| e.path == path) {
                                e.keyword.clear();
                            }
                            *msg = Some(format!("已移除书签 {keyword}（u 恢复）"));
                        }
                        Err(e) => *msg = Some(format!("移除书签失败: {e}")),
                    }
                }
            },
            _ => *msg = Some("已取消".to_owned()),
        }
        return Outcome::Continue;
    }
    let visible_len = filter_frecency_pane(pane).len();
    let bottom = visible_len.saturating_sub(1);
    // M121：frecency 预览聚焦——复用共享预览 Nav（与 `:view` 同源）。
    if pane.preview_focus {
        // UX-FIX-1219：预览内搜索 Esc 先清 query/高亮，保留预览；再 Esc 才关闭。
        if key.code == KeyCode::Esc && pane.preview_query.is_some() {
            pane.preview_query = None;
            pane.preview_match = 0;
            *msg = None;
            return Outcome::Continue;
        }
        if matches!(key.code, KeyCode::Char('J') | KeyCode::Char('K'))
            && key.modifiers.contains(KeyModifiers::CONTROL)
        {
            if key.code == KeyCode::Char('J') {
                pane.cursor = (pane.cursor + 1).min(bottom);
            } else {
                pane.cursor = pane.cursor.saturating_sub(1);
            }
            pane.preview_scroll = 0;
            return Outcome::Continue;
        }
        if key.code == KeyCode::BackTab {
            *msg = Some("frecency 面板打开期间不可切换标签焦点".to_owned());
            return Outcome::Continue;
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let count = input.count.take();
        let lines = preview_lines.clone();
        let viewport_lines = viewport_h.saturating_sub(4).max(1) as usize;
        let outcome = {
            let mut nav = super::preview_nav::PreviewNav {
                scroll: &mut pane.preview_scroll,
                line_count: preview_total.max(lines.len()),
                query: &mut pane.preview_query,
                match_index: &mut pane.preview_match,
                visual: &mut pane.preview_visual,
                y_pending: &mut pane.preview_y_pending,
                g_pending: &mut pane.g_pending,
                z_pending: &mut pane.z_pending,
                zoom: &mut pane.preview_zoom,
                goto_line: &mut state.viewer_goto_line,
            };
            nav.handle_key(key.code, ctrl, count, viewport_lines, &lines)
        };
        match outcome {
            super::preview_nav::PreviewOutcome::Continue => return Outcome::Continue,
            super::preview_nav::PreviewOutcome::BackToList => {
                pane.preview_focus = false;
                return Outcome::Continue;
            }
            super::preview_nav::PreviewOutcome::Close => {
                pane.preview_open = false;
                pane.preview_focus = false;
                pane.preview_metadata_only = false;
                *msg = None;
                return Outcome::Continue;
            }
            super::preview_nav::PreviewOutcome::Search => {
                return Outcome::EnterFrecencyPreviewSearch;
            }
            super::preview_nav::PreviewOutcome::GotoLineInput(buf) => {
                *msg = Some(format!(":{buf}"));
                return Outcome::Continue;
            }
            super::preview_nav::PreviewOutcome::GotoLine { n, clamped } => {
                // FIX-LONG-LINE-WRAP-1：软换行下 `:N` 按 vim 物理行号跳到该行首段。
                if let Some(row) = state.wrap_phys_to_display_row(n)
                    && let Some(v) = state.active_tab_mut().viewer.as_mut()
                {
                    v.scroll = row;
                }
                *msg = Some(if clamped {
                    "行号超出范围，已跳到末行".to_owned()
                } else {
                    format!("已跳到第 {n} 行")
                });
                return Outcome::Continue;
            }
            super::preview_nav::PreviewOutcome::GotoLineCancel => {
                *msg = None;
                return Outcome::Continue;
            }
            super::preview_nav::PreviewOutcome::Copy(text) => {
                if crate::app::exec::copy_to_clipboard(&text) {
                    *msg = None;
                } else {
                    *msg = Some("复制失败：剪贴板不可用".to_owned());
                }
                return Outcome::Continue;
            }
        }
    }
    // M23-7（修订）：Normal 态键位与 Normal 一致（作用于光标结果条目）。
    if pane.normal {
        // YANK-ALIGN-3：Normal 态数字前缀自行累积（搜索态的数字是 query 字符）。
        if state.viewer_goto_line.is_none()
            && let KeyCode::Char(c) = key.code
            && c.is_ascii_digit()
        {
            let d = c as u8 - b'0';
            input.count = Some(input.count.unwrap_or(0) * 10 + usize::from(d));
            return Outcome::Continue;
        }
        // M75-3 / FIX-FREC-VISUAL：Visual 态拦截 — v 开启后 j/k 扩展/收缩选区、
        // G/g 跳末/跳首（隐式扩展），v 或 Esc 退出。无 tags 字段，t/J/K 不支持。
        if let Some(_anchor) = pane.visual {
            match key.code {
                // j/k/G/g：光标移动即隐式扩展 visual 选区。
                KeyCode::Char('j') | KeyCode::Down => {
                    let n = input.count.take().unwrap_or(1).max(1);
                    pane.cursor = pane.cursor.saturating_add(n).min(bottom);
                    return Outcome::Continue;
                }
                KeyCode::Char('k') | KeyCode::Up => {
                    let n = input.count.take().unwrap_or(1).max(1);
                    pane.cursor = pane.cursor.saturating_sub(n);
                    return Outcome::Continue;
                }
                KeyCode::Char('G') => {
                    pane.g_pending = None;
                    pane.cursor = match input.count.take() {
                        Some(n) => (n - 1).min(bottom),
                        None => bottom,
                    };
                    return Outcome::Continue;
                }
                KeyCode::Char('g') => {
                    // LIST-CONTRACT §2.2：Ngg 跳第 N 项（1-based）。
                    if let Some(n) = pane.g_pending.take() {
                        pane.cursor = n.saturating_sub(1).min(bottom);
                    } else {
                        pane.g_pending = Some(input.count.take().unwrap_or(1).max(1));
                    }
                    return Outcome::Continue;
                }
                KeyCode::Char('t') => {
                    // FIX-A4-4：Visual 下 t 提交 anchor..=cursor 选区为标记并退出
                    // Visual（LIST-CONTRACT §4.1），不再落到 Normal 分支。
                    if let Some(anchor) = pane.visual {
                        let lo = anchor.min(pane.cursor);
                        let hi = anchor.max(pane.cursor).min(bottom);
                        let all_marked = (lo..=hi).all(|i| state.frecency_tags.contains(&i));
                        for i in lo..=hi {
                            if all_marked {
                                state.frecency_tags.remove(&i);
                            } else {
                                state.frecency_tags.insert(i);
                            }
                        }
                        pane.visual = None;
                        let n = state.frecency_tags.len();
                        *msg = Some(format!("已标记 {n} 项"));
                    }
                    return Outcome::Continue;
                }
                KeyCode::Char('v') | KeyCode::Esc => {
                    pane.visual = None;
                    // FIX-A4-1：可视选择的状态由状态栏 VISUAL badge 表达；
                    // 底部「已取消」提示属已移除的快捷键操作提示，不再渲染。
                    *msg = None;
                    return Outcome::Continue;
                }
                KeyCode::Char('u') => {
                    crate::app::exec::undo_last(state, msg);
                    return Outcome::Continue;
                }
                KeyCode::Char('e') => {
                    // e 新窗口优先编辑当前文件；保留 visual 选区与 o 面板（SA1-FOLLOWUP-1）。
                    let visible = filter_frecency_pane(pane);
                    if let Some(entry) = visible.get(pane.cursor) {
                        let path = std::path::PathBuf::from(&entry.path);
                        if path.is_file() {
                            return Outcome::EditFile { path };
                        }
                        *msg = Some("目录不支持编辑".to_owned());
                    }
                    return Outcome::Continue;
                }
                KeyCode::Char('d') => {
                    // d 批量删除 — 落回下方 Normal match 的 d 分支处理（它会
                    // 用 pane.visual.take() 收集 anchor..=cursor 范围）。
                    // 这里 return 掉避免再次执行下方的 d_pending 两键逻辑。
                }
                _ => {
                    // 其他键（y/Enter/Tab 等）落回 Normal 态处理。
                }
            }
        }
        // M59-9：r→y 两键确认；除 y 外任何键取消，避免误清书签。
        if pane.r_pending && key.code != KeyCode::Char('y') {
            pane.r_pending = false;
            *msg = Some("已取消移除书签".to_owned());
            return Outcome::Continue;
        }
        // FIX-18：非 g/G/gi 的任何键清 g_pending（before-match 全局清理，
        // 避免按 v/w/d/y 等有独立 match 分支的键时遗漏清理；延续键在各自
        // 分支内自己处理 g_pending 状态）。
        if !matches!(key.code, KeyCode::Char('g') | KeyCode::Char('G'))
            && !(key.code == KeyCode::Char('i') && pane.g_pending.is_some())
        {
            pane.g_pending = None;
        }
        match key.code {
            KeyCode::Esc => {
                // SA1-FOLLOWUP-1：与目录列表 Normal Esc 对齐——有 Visual/tags 时
                // 第一下仅清空多选（留在面板），再按才关闭面板回目录。
                if pane.visual.is_some() || !state.frecency_tags.is_empty() {
                    pane.visual = None;
                    state.frecency_tags.clear();
                    *msg = None;
                    return Outcome::Continue;
                }
                close_frecency_pane(state);
                *msg = None;
                return Outcome::Continue;
            }
            KeyCode::Enter | KeyCode::Char('l') => {
                let visible = filter_frecency_pane(pane);
                let picked = visible.get(pane.cursor).cloned();
                close_frecency_pane(state);
                match picked {
                    Some(entry) => match jump_to(state, &entry) {
                        Ok(m) => *msg = Some(m),
                        Err(e) => *msg = Some(e),
                    },
                    None => *msg = Some("跳转: 无选定条目".to_owned()),
                }
                return Outcome::Continue;
            }
            KeyCode::Char('j') | KeyCode::Down => {
                let n = input.count.take().unwrap_or(1).max(1);
                pane.cursor = pane.cursor.saturating_add(n).min(bottom);
            }
            KeyCode::Char('k') | KeyCode::Up => {
                let n = input.count.take().unwrap_or(1).max(1);
                pane.cursor = pane.cursor.saturating_sub(n);
            }
            KeyCode::Char('g') => {
                // LIST-CONTRACT §2.2：Ngg 跳第 N 项（1-based）。
                if let Some(n) = pane.g_pending.take() {
                    pane.cursor = n.saturating_sub(1).min(bottom);
                } else {
                    pane.g_pending = Some(input.count.take().unwrap_or(1).max(1));
                }
            }
            KeyCode::Char('G') => {
                pane.cursor = match input.count.take() {
                    Some(n) => (n - 1).min(bottom),
                    None => bottom,
                };
                pane.g_pending = None;
            }
            KeyCode::Tab => {
                // M107-3：禁用预览时 Tab 失效；启用后仅切换搜索/预览焦点。
                if pane.preview_open || preview_cfg {
                    pane.preview_focus = !pane.preview_focus;
                    if pane.preview_focus {
                        pane.preview_metadata_only = false;
                    }
                } else {
                    *msg = Some("预览未启用（按 w 打开）".to_owned());
                }
            }
            KeyCode::BackTab => {
                // M86-2：frecency 打开期间原 tab 焦点切换快捷键失效。
                *msg = Some("frecency 面板打开期间不可切换标签焦点".to_owned());
            }
            KeyCode::Char('y') if pane.r_pending => {
                // M59-9：确认清除 keyword（保留条目/分数），供 u 精确恢复。
                pane.r_pending = false;
                let visible = filter_frecency_pane(pane);
                if let Some(entry) = visible.get(pane.cursor).cloned() {
                    match crate::frecency::set_keyword_topic_now(&entry.path, &entry.topic, "") {
                        Ok(()) => {
                            pane.last_keyword = Some((
                                entry.topic.clone(),
                                entry.path.clone(),
                                entry.keyword.clone(),
                            ));
                            if let Some(e) = pane.entries.iter_mut().find(|e| e.path == entry.path)
                            {
                                e.keyword.clear();
                            }
                            *msg = Some(format!("已移除书签 {}（u 恢复）", entry.keyword));
                        }
                        Err(e) => *msg = Some(format!("移除书签失败: {e}")),
                    }
                }
            }
            KeyCode::Char('y') => {
                // M49-15：y-f/y-n/y-c 前缀（不跳转、不关面板）；面板态绕过
                // 全局 seq 分发，故用面板自己的 pending 标记。
                // YANK-ALIGN-3：保存数字前缀供第二键消费。
                pane.y_pending = true;
                pane.y_count = input.count.take();
                pane.d_pending = false;
                return Outcome::Continue;
            }
            KeyCode::Char('e') => {
                // e：新窗口优先 $EDITOR 打开光标结果文件（SA1-FOLLOWUP-1）。
                let visible = filter_frecency_pane(pane);
                if let Some(entry) = visible.get(pane.cursor) {
                    let path = std::path::PathBuf::from(&entry.path);
                    if path.is_file() {
                        return Outcome::EditFile { path };
                    }
                    *msg = Some("目录不支持编辑".to_owned());
                }
            }
            KeyCode::Char('s') => {
                // s：在当前结果所在目录启动 shell（新窗口优先，SA1-FOLLOWUP-1）。
                let visible = filter_frecency_pane(pane);
                let target = visible
                    .get(pane.cursor)
                    .map(|e| std::path::PathBuf::from(&e.path))
                    .unwrap_or_else(|| state.active_tab().focus_base().to_path_buf());
                let dir = if target.is_dir() {
                    target
                } else {
                    target
                        .parent()
                        .filter(|p| !p.as_os_str().is_empty())
                        .map(std::path::Path::to_path_buf)
                        .unwrap_or_else(|| state.active_tab().focus_base().to_path_buf())
                };
                return Outcome::EnterShellIn { dir };
            }
            KeyCode::Char('d') => {
                // M86-2：v 多选后单键 d 立即批量删除（与目录列表一致）；
                // 无多选时保持 dd 两键，dd 仅删当前条目。
                let visible = filter_frecency_pane(pane);
                if let Some(anchor) = pane.visual.take() {
                    pane.d_pending = false;
                    let hi = pane.cursor.max(anchor).min(visible.len().saturating_sub(1));
                    let targets: Vec<(String, String)> = (pane.cursor.min(anchor)..=hi)
                        .filter_map(|i| visible.get(i))
                        .map(|e| (e.topic.clone(), e.path.clone()))
                        .collect();
                    if !targets.is_empty() {
                        pane.pending_confirm = Some(crate::tab::FrecencyConfirm {
                            title: "删除选中记录".to_owned(),
                            lines: targets.iter().map(|(_, p)| p.clone()).collect(),
                            action: crate::tab::FrecencyConfirmAction::Delete(targets),
                            cursor: 0,
                            scroll: 0,
                        });
                    }
                } else if !pane.d_pending {
                    pane.d_pending = true;
                } else {
                    pane.d_pending = false;
                    if let Some(e) = visible.get(pane.cursor) {
                        let targets = vec![(e.topic.clone(), e.path.clone())];
                        pane.pending_confirm = Some(crate::tab::FrecencyConfirm {
                            title: "删除记录".to_owned(),
                            lines: vec![e.path.clone()],
                            action: crate::tab::FrecencyConfirmAction::Delete(targets),
                            cursor: 0,
                            scroll: 0,
                        });
                    }
                }
            }
            KeyCode::Char('r') => {
                // M59-9：r 仅清 keyword/mark（保留条目与分数），需 y 二次确认。
                let visible = filter_frecency_pane(pane);
                if let Some(entry) = visible.get(pane.cursor).cloned() {
                    if entry.keyword.is_empty() {
                        *msg = Some("该条目无 bookmark/mark 记录".to_owned());
                    } else {
                        pane.pending_confirm = Some(crate::tab::FrecencyConfirm {
                            title: format!("移除书签 {}", entry.keyword),
                            lines: vec![entry.path.clone()],
                            action: crate::tab::FrecencyConfirmAction::RemoveBookmark(
                                entry.topic.clone(),
                                entry.path.clone(),
                                entry.keyword.clone(),
                            ),
                            cursor: 0,
                            scroll: 0,
                        });
                        *msg = None;
                    }
                }
            }
            KeyCode::Char('u') => {
                // M59-9：优先恢复 r 清掉的 keyword（保留原条目/分数）；否则恢复 dd 删除。
                if let Some((topic, path, keyword)) = pane.last_keyword.take() {
                    match crate::frecency::set_keyword_topic_now(&path, &topic, &keyword) {
                        Ok(()) => {
                            if let Some(e) = pane.entries.iter_mut().find(|e| e.path == path) {
                                e.keyword = keyword.clone();
                            }
                            *msg = Some(format!("已恢复书签 {keyword}（条目与分数保留）"));
                        }
                        Err(e) => *msg = Some(format!("恢复书签失败: {e}")),
                    }
                    return Outcome::Continue;
                }
                // M49-15：u 恢复最近被删的记录（追加 Navigate 事件）。
                // M75-3：批量 dd 删除的记录优先整批恢复。
                if !pane.last_deleted_many.is_empty() {
                    let batch = std::mem::take(&mut pane.last_deleted_many);
                    // FIX-18：整批恢复走 restore_entries（单次 store 打开 +
                    // 单次事务），不再逐条 restore_entry 的 300+ 次打开/写。
                    let _ = crate::frecency::restore_entries(&batch);
                    for (topic, path) in &batch {
                        pane.entries.push(crate::frecency::ScoredEntry {
                            path: path.clone(),
                            topic: topic.clone(),
                            keyword: String::new(),
                            score: 1.0,
                            grade: crate::frecency::Grade::None,
                            last_visit: 0,
                        });
                    }
                    *msg = Some(format!("已恢复 {} 条 frecency 记录", batch.len()));
                    return Outcome::Continue;
                }
                if let Some((topic, path)) = pane.last_deleted.take() {
                    match crate::frecency::restore_entry(&topic, &path) {
                        Ok(()) => {
                            let entry = crate::frecency::ScoredEntry {
                                path: path.clone(),
                                topic: topic.clone(),
                                keyword: String::new(),
                                score: 1.0,
                                grade: crate::frecency::Grade::None,
                                last_visit: 0,
                            };
                            pane.entries.push(entry);
                            *msg = Some(format!("已恢复 frecency 条目: {path}"));
                        }
                        Err(e) => *msg = Some(format!("恢复失败: {e}")),
                    }
                } else {
                    *msg = Some("没有可恢复的 frecency 记录".to_owned());
                }
            }
            KeyCode::Char('f') | KeyCode::Char('n') | KeyCode::Char('c') | KeyCode::Char('C')
                if pane.y_pending =>
            {
                // M49-15：yf/yn/yc/yC 与目录列表同规则（不跳转、不关面板）。
                // YANK-ALIGN-3：选集与 yy 同源（Visual 选区 / 光标起 N 条）。
                pane.y_pending = false;
                let y_count = pane.y_count.take();
                let visible = filter_frecency_pane(pane);
                let selected: Vec<&crate::frecency::ScoredEntry> = if let Some(anchor) = pane.visual
                {
                    let lo = anchor.min(pane.cursor);
                    let hi = anchor.max(pane.cursor);
                    visible
                        .get(lo..=hi.min(visible.len().saturating_sub(1)))
                        .map(|s| s.iter().collect())
                        .unwrap_or_default()
                } else {
                    let n = y_count.unwrap_or(1).max(1);
                    let start = pane.cursor.min(visible.len());
                    visible
                        .get(start..start.saturating_add(n).min(visible.len()))
                        .map(|s| s.iter().collect())
                        .unwrap_or_default()
                };
                if selected.is_empty() {
                    *msg = Some("无选中条目".to_owned());
                } else if key.code == KeyCode::Char('c') {
                    // yc = 复制文件对象（对齐 vifm），不是文件内容。
                    let paths: Vec<std::path::PathBuf> = selected
                        .iter()
                        .map(|e| std::path::PathBuf::from(&e.path))
                        .collect();
                    let n = paths.len();
                    if crate::app::exec::copy_file_objects_to_clipboard(&paths) {
                        *msg = Some(format!("已复制 {n} 个文件对象"));
                    } else {
                        *msg = Some("复制失败：剪贴板不可用".to_owned());
                    }
                } else if key.code == KeyCode::Char('C') {
                    // yC = 复制文件内容（旧 yc 语义）。
                    let mut parts: Vec<String> = Vec::new();
                    for e in &selected {
                        match std::fs::read_to_string(std::path::Path::new(&e.path)) {
                            Ok(t) => parts.push(t),
                            Err(_) => {
                                *msg = Some(format!("复制内容失败: {}", e.path));
                                return Outcome::Continue;
                            }
                        }
                    }
                    if copy_to_clipboard(&parts.join("\n")) {
                        *msg = Some(format!("copied 内容: {} 项", parts.len()));
                    } else {
                        *msg = Some("复制失败：剪贴板不可用".to_owned());
                    }
                } else {
                    let lines: Vec<String> = if key.code == KeyCode::Char('n') {
                        selected
                            .iter()
                            .map(|e| {
                                std::path::PathBuf::from(&e.path)
                                    .file_name()
                                    .map(|n| n.to_string_lossy().into_owned())
                                    .unwrap_or_else(|| e.path.clone())
                            })
                            .collect()
                    } else {
                        selected.iter().map(|e| e.path.replace('\\', "/")).collect()
                    };
                    let what = if key.code == KeyCode::Char('f') {
                        "路径"
                    } else {
                        "名称"
                    };
                    if copy_to_clipboard(&lines.join("\n")) {
                        *msg = Some(format!("copied {what}: {} 项", lines.len()));
                    } else {
                        *msg = Some("复制失败：剪贴板不可用".to_owned());
                    }
                }
            }
            KeyCode::Char('i') if pane.g_pending.is_some() => {
                // M49-15：gi —— 查找光标目录/文件所在 git 仓库并调用交互工具。
                pane.g_pending = None;
                let visible = filter_frecency_pane(pane);
                if let Some(entry) = visible.get(pane.cursor) {
                    let target = std::path::PathBuf::from(&entry.path);
                    let probe = if target.is_dir() {
                        target
                    } else {
                        target.parent().unwrap_or(&target).to_path_buf()
                    };
                    if crate::app::exec::git_root_of(&probe).is_none() {
                        *msg = Some("gi: 该条目不在 git 仓库中".to_owned());
                    } else if let Some(bin) = crate::git::find_git_tui() {
                        let cfg = state.config.ui.clone();
                        // EXTERNAL-TITLE-2：`gi` 标题 `<git TUI>-<basename>`。
                        let title = crate::app::exec::git_tui_title(bin, &probe);
                        match run_external_target_with_dir_title(&cfg, bin, &probe, Some(&title)) {
                            ExternalRun::Multiplexer(m) => {
                                if !m.is_empty() {
                                    *msg = Some(m);
                                }
                            }
                            ExternalRun::CurrentPane(cmd) => {
                                return Outcome::RunUserCommand { cmd };
                            }
                        }
                    } else {
                        *msg = Some("gi: 未找到 git TUI".to_owned());
                    }
                }
            }
            KeyCode::Char('w') => {
                // SINGLE-SEARCH-1：单栏下 w 直接全宽显示内容并聚焦，跳过图片元数据态。
                if single {
                    pane.preview_open = true;
                    pane.preview_focus = true;
                    pane.preview_metadata_only = false;
                    *msg = Some("已打开全宽预览（w/Esc 返回列表）".to_owned());
                    return Outcome::Continue;
                }
                // M122：S1 再按 w 关闭预览（契约 §3.1）。
                if pane.preview_open && !pane.preview_focus {
                    pane.preview_open = false;
                    pane.preview_metadata_only = false;
                    *msg = None;
                    return Outcome::Continue;
                }
                // M120-2：图片只显示元数据（尺寸/格式），其它类型直接显示内容；
                // 焦点留在搜索区，Tab 才进入完整预览。
                let visible = filter_frecency_pane(pane);
                let is_image = visible
                    .get(pane.cursor)
                    .map(|e| crate::image::is_image_file(std::path::Path::new(&e.path)))
                    .unwrap_or(false);
                pane.preview_open = true;
                pane.preview_focus = false;
                pane.preview_metadata_only = is_image;
                *msg = if is_image {
                    Some("已打开图片元数据预览（Tab 进入完整预览）".to_owned())
                } else {
                    Some("已打开预览（Tab 进入完整预览）".to_owned())
                };
            }
            // M75-3：v 切换可视选择（锚点=当前可见结果下标）。
            KeyCode::Char('v') => {
                pane.visual = if pane.visual.is_some() {
                    None
                } else {
                    Some(pane.cursor)
                };
                // FIX-A4-1：移除「可视选择已开启/已取消」底部提示（STATUS-HINT
                // 已禁止常规列表的操作提示）；状态栏 VISUAL badge 仍保留。
                *msg = None;
                return Outcome::Continue;
            }
            // M75-1：`/` 只进入搜索态，不把斜杠写进 query（保留原输入）。
            KeyCode::Char('/') => {
                pane.d_pending = false;
                pane.y_pending = false;
                pane.normal = false;
                pane.cursor = 0;
                pane.g_pending = None;
                return Outcome::Continue;
            }
            // M107-6：`c` 清空查询但仍留在 Normal（只有 / 重新进入搜索态）。
            KeyCode::Char('c') => {
                pane.d_pending = false;
                pane.y_pending = false;
                pane.query.clear();
                pane.cursor = 0;
                pane.g_pending = None;
                *msg = Some("已清空搜索词（按 / 重新搜索）".to_owned());
                return Outcome::Continue;
            }
            // M107-6：Normal 态严格拦截——任意其它可打印字符不得触发检索。
            KeyCode::Char(c) if !c.is_whitespace() => {
                *msg = Some(format!("NORMAL 模式：按 / 进入搜索（忽略 {c}）"));
            }
            _ => {}
        }
        return Outcome::Continue;
    }
    // 搜索态
    match key.code {
        KeyCode::Esc => {
            // M49-14：搜索态 Esc → Normal 但保留过滤（原会清空 query）。
            pane.normal = true;
            pane.cursor = pane.cursor.min(bottom);
            pane.g_pending = None;
        }
        KeyCode::Enter => {
            let visible = filter_frecency_pane(pane);
            let picked = visible.get(pane.cursor).cloned();
            close_frecency_pane(state);
            match picked {
                Some(entry) => match jump_to(state, &entry) {
                    Ok(m) => *msg = Some(m),
                    Err(e) => *msg = Some(e),
                },
                None => *msg = Some("跳转: 无选定条目".to_owned()),
            }
        }
        KeyCode::Backspace => {
            pane.query.pop();
            pane.cursor = 0;
        }
        KeyCode::Char('j') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            // M49-13：Ctrl+J/K 作为上下移动别名（fzf 习惯；Esc 仍返回 Normal）。
            pane.cursor = (pane.cursor + 1).min(bottom);
        }
        KeyCode::Char('k') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            pane.cursor = pane.cursor.saturating_sub(1);
        }
        KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            pane.query.clear();
            pane.cursor = 0;
        }
        KeyCode::Down => {
            pane.cursor = (pane.cursor + 1).min(bottom);
        }
        KeyCode::Up => {
            pane.cursor = pane.cursor.saturating_sub(1);
        }
        KeyCode::Tab => {
            // M59-8：Search 态同样固定进/出预览；进入时切到完整预览。
            pane.preview_focus = !pane.preview_focus;
            if pane.preview_focus {
                pane.preview_metadata_only = false;
            }
        }
        KeyCode::BackTab => {
            *msg = Some("frecency 面板打开期间不可切换标签焦点".to_owned());
        }
        KeyCode::Char(c) => {
            pane.query.push(c);
            pane.cursor = 0;
        }
        _ => {}
    }
    Outcome::Continue
}

/// NARROW-LAYOUT：目录列表 Normal `zl` 动作实现——在 single/dual 间切换并
/// 写回 `[ui] layout`；写盘失败保留运行时切换并给可读提示。
pub(crate) fn toggle_layout_and_persist(
    state: &mut AppState,
    msg: &mut Option<String>,
    config_path: &std::path::Path,
) {
    use crate::config::LayoutMode;
    let next = if state.config.ui.layout() == LayoutMode::Single {
        LayoutMode::Dual
    } else {
        LayoutMode::Single
    };
    state.config.ui.layout = Some(next.as_config_str().to_owned());
    match crate::config::persist_ui_layout_with_path(next, config_path) {
        Ok(()) => *msg = Some(format!("layout: {}", next.as_config_str())),
        Err(e) => {
            *msg = Some(format!(
                "layout: {}（配置保存失败: {e}）",
                next.as_config_str()
            ))
        }
    }
}

/// IMGUX：S2 当前预览目标为图片时返回其路径（仅预览焦点上下文）。
fn viewer_image_path(state: &AppState) -> Option<PathBuf> {
    let tab = state.active_tab();
    if !tab.preview_focus {
        return None;
    }
    let viewer = tab.viewer.as_ref()?;
    let path = viewer.path.clone().or_else(|| tab.preview_target())?;
    (crate::preview::preview_kind(&path) == crate::preview::PreviewKind::Image).then_some(path)
}

/// IMGUX：S2 图片序列跳转（按 S1 焦点栏排序/过滤后的图片序列）。
/// `request`：正/负数为相对步数；`i64::MIN` 首张；`i64::MAX` 末张。
fn jump_view_image(state: &mut AppState, msg: &mut Option<String>, request: i64) -> bool {
    let Some(current) = viewer_image_path(state) else {
        return false;
    };
    let seq = state.active_tab().focused_image_sequence();
    let total = seq.len();
    if total == 0 {
        return false;
    }
    let Some(idx) = seq.iter().position(|p| p == &current) else {
        return false;
    };
    let target = if request == i64::MIN {
        0usize
    } else if request == i64::MAX {
        total - 1
    } else {
        (idx as i64)
            .saturating_add(request)
            .clamp(0, total as i64 - 1) as usize
    };
    if target == idx {
        let first = request < 0 && idx == 0;
        *msg = Some(if first {
            "已是第一张图片".to_owned()
        } else {
            "已是最后一张图片".to_owned()
        });
        return true;
    }
    let new_path = seq[target].clone();
    if let Some(tab) = state.tabs.get_mut(state.active) {
        tab.select_focused_path(&new_path);
        tab.viewer_pending = None;
        if let Some(v) = tab.viewer.as_mut() {
            v.path = Some(new_path);
            v.page = 0;
            v.scroll = 0;
            v.line_count = 0;
            v.total_lines = 0;
            v.query = None;
            v.match_line = 0;
            v.hex = false;
            v.visual = None;
            v.g_pending = None;
            v.z_pending = false;
            v.y_pending = false;
        }
    }
    *msg = Some(format!("图片 {}/{}", target + 1, total));
    true
}

pub(crate) fn handle_key(
    state: &mut AppState,
    input: &mut InputState,
    msg: &mut Option<String>,
    key: KeyEvent,
    viewport_h: u16,
) -> Outcome {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    // DOCKER-UI-7：驻留覆盖层期间，Tab/Space 优先把焦点切回锚定栏并恢复
    // DockerSelect（不得被对侧目录的预览焦点或其它 Normal 行为吞掉）。
    if key.kind == KeyEventKind::Press
        && matches!(key.code, KeyCode::Tab | KeyCode::Char(' '))
        && let Some(anchor) = state.active_tab().docker_dormant.as_ref().map(|d| d.anchor)
    {
        input.count = None;
        input.seq.clear();
        state.active_tab_mut().focus = anchor;
        return Outcome::Continue;
    }
    // M23-6：Frecency Pane 模式——全部键路由到 pane 键处理。
    if state.active_tab().pane_frecency.is_some() {
        return frec_pane_key(state, input, msg, key, viewport_h);
    }
    // IMGUX-FIX3：S4 缩略图网格按键归属网格本身——放在 frecency 之后、O/右栏
    // 焦点/计数/前缀序列之前处理；独立于 tab.focus（对侧列表焦点不得截获
    // h/j/k/l/Enter）。原实现在右栏焦点分支之后，导致按键触发对侧目录导航。
    if state.active_tab().view_mode && state.active_tab().thumb_grid.is_some() {
        if key.kind != KeyEventKind::Press {
            return Outcome::Continue;
        }
        match key.code {
            KeyCode::Char('j')
            | KeyCode::Down
            | KeyCode::Char('k')
            | KeyCode::Up
            | KeyCode::Char('h')
            | KeyCode::Left
            | KeyCode::Char('l')
            | KeyCode::Right => {
                input.count = None;
                input.seq.clear();
                let (n, cols, focus) = {
                    let tab = state.active_tab();
                    match tab.thumb_grid.as_ref() {
                        Some(g) => (g.paths.len(), g.cols.get().max(1) as usize, g.focus),
                        None => return Outcome::Continue,
                    }
                };
                if n == 0 {
                    return Outcome::Continue;
                }
                let mv = match key.code {
                    KeyCode::Char('j') | KeyCode::Down => crate::thumbs::GridMove::Down,
                    KeyCode::Char('k') | KeyCode::Up => crate::thumbs::GridMove::Up,
                    KeyCode::Char('l') | KeyCode::Right => crate::thumbs::GridMove::Right,
                    _ => crate::thumbs::GridMove::Left,
                };
                let next = crate::thumbs::grid_move_focus(focus, n, cols, mv);
                state.active_tab_mut().thumb_grid.as_mut().unwrap().focus = next;
                *msg = Some(format!("缩略图 {}/{}", next + 1, n));
                return Outcome::Continue;
            }
            KeyCode::Enter => {
                input.count = None;
                input.seq.clear();
                let path = {
                    let tab = state.active_tab();
                    tab.thumb_grid
                        .as_ref()
                        .and_then(|g| g.paths.get(g.focus).cloned())
                };
                if let Some(path) = path {
                    state.reset_thumb_loads();
                    let tab = state.active_tab_mut();
                    tab.thumb_grid = None;
                    tab.select_focused_path(&path);
                    tab.viewer = Some(crate::tab::ViewerState {
                        path: Some(path),
                        ..Default::default()
                    });
                    tab.preview_focus = true;
                    input.switch_mode_map(Some("view"));
                    *msg = Some("缩略图网格已退出，进入图片预览".to_owned());
                }
                return Outcome::Continue;
            }
            KeyCode::Esc => {
                input.count = None;
                input.seq.clear();
                state.reset_thumb_loads();
                state.active_tab_mut().thumb_grid = None;
                *msg = Some("thumbs: 已退出缩略图网格".to_owned());
                return Outcome::Continue;
            }
            KeyCode::Char('w') if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                input.count = None;
                input.seq.clear();
                state.reset_thumb_loads();
                state.active_tab_mut().thumb_grid = None;
                let on = crate::app::exec::toggle_view_with_wait(state, msg);
                if msg.is_none() {
                    *msg = Some(if on {
                        "view: 预览已开启（Tab 进入预览）".to_owned()
                    } else {
                        "view: 已关闭预览".to_owned()
                    });
                }
                return Outcome::Continue;
            }
            _ => {} // `:` 等其余按键放行（命令模式由正常分发处理）
        }
    }

    // M55-2：`O` 进入实时递归查找（仅 Normal 模式、本地目录；两键序列不冲突）。
    if key.kind == KeyEventKind::Press
        && key.code == KeyCode::Char('O')
        && !key.modifiers.contains(KeyModifiers::CONTROL)
        && !key.modifiers.contains(KeyModifiers::ALT)
        && input.seq.is_empty()
        && state.active_tab().visual.is_none()
        && !state.active_tab().preview_focus
    {
        input.count = None;
        match state.active_tab().focused_location() {
            crate::tab::Location::Physical(root) => {
                let root = root.clone();
                state.live_find = Some(crate::state::LiveFindState::new_find(
                    root,
                    state.config.show_hidden,
                ));
                return Outcome::EnterLiveFind;
            }
            _ => {
                *msg = Some("实时递归查找仅支持本地目录".to_owned());
                return Outcome::Continue;
            }
        }
    }
    // FIX-7：普通模式左右 pane 共用完整 Action 分发。短暂将右 pane 的
    // Location/entries/cursor/scroll/父行投影到活动列表字段，执行同一分发器，
    // 再写回右 pane；左 pane 的位置状态在投影期间保存在 Pane 字段中。
    // DOCKER-UI-2：容器根目录 `h`/← 返回容器列表（进入前保存于 docker_return）。
    if key.kind == KeyEventKind::Press
        && matches!(key.code, KeyCode::Char('h') | KeyCode::Left)
        && let Some(base) = state
            .active_tab()
            .docker_return
            .as_ref()
            .map(|r| r.base.clone())
        && let Location::Remote { remote, path } = state.active_tab().focused_location()
        && crate::remote::docker::is_docker_remote(remote)
        && path.as_path() == std::path::Path::new("/")
    {
        let cfg = state.config.clone();
        if let Err(e) = state
            .active_tab_mut()
            .navigate_focused_to(Location::Physical(base), cfg)
        {
            *msg = Some(format!("返回失败: {e}"));
        } else {
            *msg = None;
            return Outcome::ReopenDockerSelect;
        }
    }
    let preview_owns_key = state.active_tab().view_mode
        && state.active_tab().viewer.is_some()
        && (state.active_tab().preview_focus
            || matches!(key.code, KeyCode::Tab | KeyCode::Char(' ')));
    if state.active_tab().focus == crate::tab::Focus::Right && !preview_owns_key {
        if key.kind == KeyEventKind::Press && matches!(key.code, KeyCode::Tab | KeyCode::Char(' '))
        {
            state.active_tab_mut().focus = crate::tab::Focus::Left;
            return Outcome::Continue;
        }
        if key.kind == KeyEventKind::Press
            && matches!(
                key.code,
                KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right
            )
        {
            return handle_right_key(state, msg, key, None);
        }
        // FIX-RIGHT-H：h/← 与 l/Enter 同属右栏目录导航，必须由右栏自身
        // 实现处理；投影给共享分发器会让 Tab::return_parent 用左栏 sort
        // 重排右栏条目并污染左栏历史。计数沿用共享 h 的语义；用户显式
        // 绑定优先级不变（explicit 绑定仍走共享分发器）。
        if key.kind == KeyEventKind::Press && matches!(key.code, KeyCode::Char('h') | KeyCode::Left)
        {
            let probe = crate::keymap::Key {
                code: key.code,
                ctrl: key.modifiers.contains(KeyModifiers::CONTROL),
            };
            if !input.keymap.is_explicit(&[probe]) {
                return handle_right_key(state, msg, key, input.count.take());
            }
        }
        return dispatch_right_pane(state, input, msg, key, viewport_h);
    }
    if key.kind != KeyEventKind::Press {
        return Outcome::Continue; // Release 先过滤，避免误消费待决序列。
    }
    // M89-1：visual 内 t = 把当前选区提交/翻转到 t 标记集合，随后退出 visual；
    // 与 Normal 态单键 t 的 toggle 语义一致，且左右栏各自独立。
    if key.code == KeyCode::Char('t')
        && !ctrl
        && state.active_tab().focused_visual_range().is_some()
    {
        input.count = None;
        let names = {
            let tab = state.active_tab();
            let (lo, hi) = tab.focused_visual_range().unwrap_or((0, 0));
            let entries = tab.focused_entries();
            let hi = hi.min(entries.len().saturating_sub(1));
            (lo..=hi)
                .filter_map(|i| entries.get(i).map(|e| e.name.clone()))
                .collect::<Vec<_>>()
        };
        let all_tagged = names
            .iter()
            .all(|n| state.active_tab().focused_tags().contains(n));
        {
            let tab = state.active_tab_mut();
            let tags = if tab.focus == crate::tab::Focus::Right {
                &mut tab.right.tags
            } else {
                &mut tab.tags
            };
            for name in &names {
                if all_tagged {
                    tags.remove(name);
                } else {
                    tags.insert(name.clone());
                }
            }
            if tab.focus == crate::tab::Focus::Right {
                tab.right.visual = None;
            } else {
                tab.visual = None;
            }
        }
        *msg = Some(format!(
            "{} {} 个标记",
            if all_tagged { "已取消" } else { "已提交" },
            names.len()
        ));
        return Outcome::Continue;
    }

    // M24-4：可视模式 d/x 直接对选中区域执行（yy/yn/yf/yc 走下方 seq 分发，
    // 按 SELECT-UNION 选集——visual ∪ tags，与 d 删除同一口径）。
    if state.active_tab().visual.is_some() {
        match key.code {
            KeyCode::Char('d') | KeyCode::Char('x') | KeyCode::Char('D') => {
                input.count = None;
                if matches!(
                    state.active_tab().location,
                    crate::tab::Location::Archive { .. }
                ) {
                    *msg = Some("归档视图只读（解压后可修改）".to_owned());
                    return Outcome::Continue;
                }
                // M24-4：可视范围条目加 tag → 批量删除确认（M3-3 管线）。
                // M45-3d：不再直接删除——返回 ConfirmTagDelete 交主循环弹确认。
                // M49-7：大写 D 走永久删除（跳过暂存/不可恢复，与 DD 同语义）。
                state.pending_permanent_delete = key.code == KeyCode::Char('D');
                if let Some((lo, hi)) = state.active_tab().visual_range() {
                    let tab = state.active_tab_mut();
                    for i in lo..=hi.min(tab.entries.len().saturating_sub(1)) {
                        if let Some(item) = tab.entries.get(i) {
                            tab.tags.insert(item.name.clone());
                        }
                    }
                    tab.visual = None;
                    if state.active_tab().tagged_count() > 0 {
                        return Outcome::ConfirmTagDelete;
                    }
                }
                return Outcome::Continue;
            }
            // SELECT-UNION：visual 态 `y` 不再直接拦截——落入下方 seq 分发，
            // 使 yn/yf/yc/yC 与 yy 都按「Visual ∪ tags」选集执行（visual yy 的
            // 剪贴板复制在 execute_action 的 Yank 分支补上）。
            _ => {}
        }
    }

    // 数字计数：`N gt`（M1-5）。其他动作键会丢弃未消费的计数。
    // VIEW-LINE：查看区 `:N` 输入态的数字要留给 PreviewNav，不当作列表计数。
    if state.viewer_goto_line.is_none()
        && let KeyCode::Char(c) = key.code
        && c.is_ascii_digit()
    {
        let d = c as u8 - b'0';
        input.count = Some(input.count.unwrap_or(0) * 10 + usize::from(d));
        // S2 预览区输入新计数前缀时清理未完成的 g/z/y 前缀，避免旧 g_pending
        // 与后续数字/标签键粘成伪标签序列（如 `g` `3` `t`）。
        if state.active_tab().view_mode
            && state.active_tab().preview_focus
            && let Some(v) = state.active_tab_mut().viewer.as_mut()
        {
            v.g_pending = None;
            v.z_pending = false;
            v.y_pending = false;
        }
        return Outcome::Continue;
    }

    // M10-3：序列续接——待决非空时经 Keymap 解析；任意第二键结束序列
    // （未知第二键整体丢弃，包括 `q`/`Ctrl-C`）。
    if !input.seq.is_empty() {
        // M13-1：f/F 序列的第二键 = 搜索字符（通配序列，Keymap 无法表达）。
        if input.seq.len() == 1
            && matches!(input.seq[0].code, KeyCode::Char('f') | KeyCode::Char('F'))
        {
            let forward = input.seq[0].code == KeyCode::Char('f');
            input.seq.clear();
            input.count = None;
            if let KeyCode::Char(c) = key.code
                && !state.active_tab_mut().jump_first_char(c, forward)
            {
                *msg = Some(format!("无首字符 {c} 的条目"));
            }
            return Outcome::Continue;
        }
        // M16 NAV-1：' 序列的第二键 = keyword 字符（快速跳转）。
        if input.seq.len() == 1 && input.seq[0].code == KeyCode::Char('\'') {
            input.seq.clear();
            input.count = None;
            if let KeyCode::Char(c) = key.code {
                quickjump(state, c, msg);
            }
            return Outcome::Continue;
        }
        // M25-2：m 序列的第二键 = marks 字符（写入 frecency keyword）。
        if input.seq.len() == 1 && input.seq[0].code == KeyCode::Char('m') {
            input.seq.clear();
            input.count = None;
            if let KeyCode::Char(c) = key.code {
                mark_set(state, c, msg);
            }
            return Outcome::Continue;
        }
        input.seq.push(crate::keymap::Key::plain(key.code));
        let count = input.count.take();
        input.count = None;
        let action = input.keymap.lookup(&input.seq);
        let result = execute_action(state, input, msg, action, count, viewport_h);
        input.seq.clear();
        if let Some(outcome) = result {
            return outcome;
        }
        return Outcome::Continue;
    }
    /// M10-5 GAP-1：Action 执行（seq 完成与单键用户绑定共用）。返回
    /// `Some(Outcome)` 表示模式迁移/退出请求；`None` 表示动作完成、继续循环。
    /// 序列清理由调用方统一处理。
    fn execute_action(
        state: &mut AppState,
        input: &mut InputState,
        msg: &mut Option<String>,
        action: Option<crate::keymap::Action>,
        count: Option<usize>,
        viewport_h: u16,
    ) -> Option<Outcome> {
        // PREVIEW-FIX：标签动作后按新活动 tab 的预览焦点同步键位表
        // （S2 焦点保持/进入 view 表，列表焦点回 Normal 表）。
        let sync_tab_mode = |state: &AppState, input: &mut InputState| {
            let keep_view = state.active_tab().viewer.is_some() && state.active_tab().preview_focus;
            input.switch_mode_map(if keep_view { Some("view") } else { None });
        };
        match action {
            Some(action @ (Action::TagMoveDown | Action::TagMoveUp)) => {
                let n = count.unwrap_or(1).max(1);
                tag_move_impl(state, msg, action == Action::TagMoveDown, n);
            }
            Some(Action::ToTop) => {
                // M24-5：Ngg → 光标定位到第 N 行（1-based）。
                // M41-1：焦点分派——右 pane 焦点下 gg/Ngg 作用于右 pane 列表。
                if let Some(n) = count {
                    let tab = state.active_tab_mut();
                    if tab.focus == crate::tab::Focus::Right {
                        tab.right.cursor = (n - 1).min(tab.right.entries.len().saturating_sub(1));
                    } else {
                        // NGG-SCROLL：同 `NG`，只移光标，sticky 视口保持列表。
                        tab.cursor = (n - 1).min(tab.entries.len().saturating_sub(1));
                    }
                } else if state.active_tab().focus == crate::tab::Focus::Right {
                    state.active_tab_mut().right.cursor_top();
                } else {
                    state.active_tab_mut().cursor_top();
                }
            }
            Some(Action::TabNew) => {
                state.new_tab_here();
                sync_tab_mode(state, input);
            }
            Some(Action::TabClose) => {
                if state.close_tab() {
                    return Some(Outcome::Quit);
                }
                *msg = Some("标签已关闭（不可撤销）".to_owned());
                sync_tab_mode(state, input);
            }
            Some(Action::NextTab) => {
                match count {
                    Some(n) => state.goto_tab(n),
                    None => state.next_tab(),
                }
                sync_tab_mode(state, input);
            }
            Some(Action::PrevTab) => {
                match count {
                    Some(n) => state.goto_tab(n),
                    None => state.prev_tab(),
                }
                sync_tab_mode(state, input);
            }
            Some(Action::DiffPut) | Some(Action::DiffObtain) => {
                // M29-2：对比结果视图同步（dp=取回另一侧到当前侧；
                // do=删除当前侧多出条目）——仅 Compare 结果视图生效。
                compare_sync(state, msg, matches!(action, Some(Action::DiffPut)));
            }
            Some(Action::DeleteSelected) => {
                if state.active_tab().in_results() && !state.active_tab().results_actions_enabled()
                {
                    *msg = Some("搜索结果视图只读".to_owned());
                    return None;
                }
                // M38-1：find/grep 结果视图 Delete → 删除命中文件（真实路径）。
                if state.active_tab().results_actions_enabled() {
                    let tab = state.active_tab();
                    if let Some(path) = tab.result_path_at(tab.cursor) {
                        let mut m = None;
                        if execute_delete(state, &mut m, path, false, None).is_some() {
                            *msg = Some("权限不足（可 l 定位后操作）".to_owned());
                        } else {
                            *msg = m;
                        }
                        return None;
                    }
                }
                if state.active_tab().on_parent_row {
                    // FEAT-2：`..` 行仅导航。
                    *msg = Some("`..` 行仅导航".to_owned());
                    return None;
                }
                if matches!(
                    state.active_tab().location,
                    crate::tab::Location::Archive { .. }
                ) {
                    *msg = Some("归档视图只读（解压后可修改）".to_owned());
                    return None;
                }
                let tab = state.active_tab();
                // M20-1：远端视图 → 远端删除（trash 可恢复）。
                if let Location::Remote { remote, path } = &tab.location
                    && let Some(item) = tab.entries.get(tab.cursor)
                {
                    let target = if path == std::path::Path::new("/") {
                        PathBuf::from(format!("/{}", item.name))
                    } else {
                        path.join(&item.name)
                    };
                    return Some(Outcome::ConfirmDelete(target, false, Some(remote.clone())));
                }
                if let (Location::Physical(base), Some(item)) =
                    (&tab.location, tab.entries.get(tab.cursor))
                {
                    return Some(Outcome::ConfirmDelete(base.join(&item.name), false, None));
                }
            }
            Some(
                action @ (Action::CopyName
                | Action::CopyPath
                | Action::CopyContent
                | Action::CopyFileObject),
            ) => {
                // M23-10：y 复制序列——选集（标记/可视/光标）逐条目取目标文本，
                // OSC52 写入剪贴板（零依赖），状态栏 `copied` 反馈。
                if state.active_tab().on_parent_row {
                    *msg = Some("`..` 行仅导航".to_owned());
                    return None;
                }
                let names = selected_names_with_count(state, count);
                if names.is_empty() {
                    *msg = Some("无选中条目".to_owned());
                    return None;
                }
                let is_physical = matches!(
                    state.active_tab().location,
                    crate::tab::Location::Physical(_)
                );
                // AUDIT-8：外层模式已限定 Copy 系列，去 unwrap。
                // YANK-ALIGN-2：yc = 复制文件对象（text/uri-list），不是文件内容。
                if action == Action::CopyFileObject {
                    let base = state.active_tab().location.base_dir().to_path_buf();
                    let paths: Vec<PathBuf> = names.iter().map(|n| base.join(n)).collect();
                    let n = paths.len();
                    if crate::app::exec::copy_file_objects_to_clipboard(&paths) {
                        *msg = Some(format!("copied {n} 个文件对象"));
                    } else {
                        *msg = Some("复制失败：剪贴板不可用".to_owned());
                    }
                    return None;
                }
                let text = match action {
                    Action::CopyName => names.join("\n"),
                    Action::CopyPath => {
                        let base = state.active_tab().location.base_dir().to_path_buf();
                        names
                            .iter()
                            .map(|n| base.join(n).to_string_lossy().replace('\\', "/"))
                            .collect::<Vec<_>>()
                            .join("\n")
                    }
                    Action::CopyContent => {
                        if !is_physical {
                            *msg = Some("当前视图不支持复制内容".to_owned());
                            return None;
                        }
                        let base = state.active_tab().location.base_dir().to_path_buf();
                        let mut parts: Vec<String> = Vec::new();
                        for n in &names {
                            let p = base.join(n);
                            if p.is_dir() {
                                let mut listing: Vec<String> = match std::fs::read_dir(&p) {
                                    Ok(rd) => rd
                                        .filter_map(|e| e.ok())
                                        .map(|e| e.file_name().to_string_lossy().into_owned())
                                        .collect(),
                                    Err(_) => Vec::new(),
                                };
                                listing.sort();
                                parts.push(listing.join("\n"));
                            } else {
                                match std::fs::read_to_string(&p) {
                                    Ok(t) => parts.push(t),
                                    Err(_) => {
                                        *msg = Some(format!(
                                            "复制内容失败: {n}（非 UTF-8 或读取失败）"
                                        ));
                                        return None;
                                    }
                                }
                            }
                        }
                        parts.join("\n")
                    }
                    // AUDIT-8：去 unreachable!——外层模式已限定 Copy 系列，
                    // 此臂防御性兜底（与"不命中即忽略"语义一致）。
                    _ => return None,
                };
                let what = match action {
                    Action::CopyPath => text.lines().next().unwrap_or("").to_owned(),
                    _ => names[0].clone(), // 名称/内容：反馈条目名
                };
                let what = if names.len() > 1 {
                    format!("{} 项", names.len())
                } else {
                    what
                };
                if copy_to_clipboard(&text) {
                    *msg = Some(format!("copied {what}"));
                } else {
                    *msg = Some("复制失败：剪贴板不可用".to_owned());
                }
            }
            Some(Action::OpenEditor) => {
                // M23-10：e——$EDITOR 打开光标文件（目录提示不支持）。
                if state.active_tab().on_parent_row {
                    *msg = Some("`..` 行仅导航".to_owned());
                    return None;
                }
                if !matches!(
                    state.active_tab().location,
                    crate::tab::Location::Physical(_)
                ) {
                    *msg = Some("当前视图不支持编辑".to_owned());
                    return None;
                }
                let tab = state.active_tab();
                let is_dir = tab
                    .entries
                    .get(tab.cursor)
                    .map(|i| i.is_dir)
                    .unwrap_or(true);
                if is_dir {
                    *msg = Some("目录不支持编辑".to_owned());
                    return None;
                }
                let base = tab.location.base_dir().to_path_buf();
                let name = tab.entries[tab.cursor].name.clone();
                return Some(Outcome::EditFile {
                    path: base.join(name),
                });
            }
            Some(Action::RunCommand(index)) => {
                return Some(run_user_command(state, index as usize, msg));
            }
            Some(Action::OpenExternalCommandLine) => {
                return Some(Outcome::EnterExternalCommandLine);
            }
            Some(Action::Replace) => {
                // REPLACE：无默认绑定；等价于无参数 `:replace`。无法进入流程
                // （普通目录列表 / 没有可替换文件）时提示后留在 Normal。
                match crate::app::replace::start_replace(state, None) {
                    Ok(crate::app::ExecOutcome::EnterReplace) => {
                        return Some(Outcome::EnterReplace);
                    }
                    Ok(_) => {}
                    Err(e) => *msg = Some(e),
                }
                return Some(Outcome::Continue);
            }
            Some(Action::ToggleLayout) => {
                toggle_layout_and_persist(state, msg, &crate::config::config_path());
                return Some(Outcome::Continue);
            }
            Some(Action::ToggleHiddenFiles | Action::ShowHiddenFiles | Action::HideHiddenFiles) => {
                // M54 ZKEY-2：与 show_hidden 同源；切换后保持光标在原文件/最近邻居。
                let old_cursor = state.active_tab().focused_cursor();
                let keep = state
                    .active_tab()
                    .focused_entries()
                    .get(old_cursor)
                    .map(|i| i.name.clone());
                let current = state.config.show_hidden;
                state.config.show_hidden = match action {
                    Some(Action::ShowHiddenFiles) => true,
                    Some(Action::HideHiddenFiles) => false,
                    _ => !current,
                };
                crate::app::jobs::refresh_tab_panes_sync(state, state.active);
                if let Some(name) = keep {
                    let tab = state.active_tab_mut();
                    let idx = tab.focused_entries().iter().position(|i| i.name == name);
                    let target = match idx {
                        Some(i) => i,
                        None => old_cursor.min(tab.focused_entries().len().saturating_sub(1)),
                    };
                    set_focused_cursor(tab, target);
                }
                *msg = Some(format!(
                    "hidden: {}",
                    if state.config.show_hidden {
                        "on"
                    } else {
                        "off"
                    }
                ));
                return Some(Outcome::Continue);
            }
            Some(Action::ResetFiltersTemp) => {
                // M54 ZKEY-3：快照当前过滤器（不写盘），临时全部可见。
                state.filter_snapshot = Some(crate::state::FilterSnapshot {
                    show_hidden: state.config.show_hidden,
                    left: state.tabs.iter().map(|t| t.filter.clone()).collect(),
                    right: state.tabs.iter().map(|t| t.right.filter.clone()).collect(),
                    left_type: state.tabs.iter().map(|t| t.type_filter).collect(),
                    right_type: state.tabs.iter().map(|t| t.right.type_filter).collect(),
                });
                state.config.show_hidden = true;
                for tab in &mut state.tabs {
                    tab.filter = None;
                    tab.right.filter = None;
                    // FILTER-ZDZF：zR 一并清除类型过滤（zM 恢复时一并恢复）。
                    tab.type_filter = crate::tab::TypeFilter::All;
                    tab.right.type_filter = crate::tab::TypeFilter::All;
                }
                crate::app::jobs::refresh_tab_panes_sync(state, state.active);
                *msg = Some("filters: 临时重置（zM 恢复）".to_owned());
                return Some(Outcome::Continue);
            }
            Some(Action::RestoreFiltersTemp) => {
                let Some(snapshot) = state.filter_snapshot.take() else {
                    *msg = Some("无保存的过滤器状态".to_owned());
                    return Some(Outcome::Continue);
                };
                state.config.show_hidden = snapshot.show_hidden;
                for (tab, left) in state.tabs.iter_mut().zip(snapshot.left) {
                    tab.filter = left;
                }
                for (tab, right) in state.tabs.iter_mut().zip(snapshot.right) {
                    tab.right.filter = right;
                }
                for (tab, left) in state.tabs.iter_mut().zip(snapshot.left_type) {
                    tab.type_filter = left;
                }
                for (tab, right) in state.tabs.iter_mut().zip(snapshot.right_type) {
                    tab.right.type_filter = right;
                }
                crate::app::jobs::refresh_tab_panes_sync(state, state.active);
                *msg = Some("filters: 已恢复".to_owned());
                return Some(Outcome::Continue);
            }
            Some(Action::ClearPermanentFilter) => {
                let cfg = state.config.clone();
                state.active_tab_mut().apply_filter("", cfg);
                *msg = Some("filter: 已清空（隐藏开关不变）".to_owned());
                return Some(Outcome::Continue);
            }
            Some(Action::ToggleDirsOnly | Action::ToggleFilesOnly) => {
                // FILTER-ZDZF：互斥 toggle——再按当前激活键回到全部；与 `=`
                // 过滤叠加（先类型后 glob）；每个 pane 独立。
                use crate::tab::TypeFilter;
                let current = state.active_tab().focused_type_filter();
                let target = match action {
                    Some(Action::ToggleDirsOnly) if current != TypeFilter::DirsOnly => {
                        TypeFilter::DirsOnly
                    }
                    Some(Action::ToggleFilesOnly) if current != TypeFilter::FilesOnly => {
                        TypeFilter::FilesOnly
                    }
                    _ => TypeFilter::All,
                };
                let cfg = state.config.clone();
                state.active_tab_mut().apply_type_filter(target, cfg);
                *msg = Some(if target == TypeFilter::All {
                    "type: 全部".to_owned()
                } else {
                    format!("type: {}", target.label())
                });
                return Some(Outcome::Continue);
            }
            Some(Action::ViewportTop | Action::ViewportCenter | Action::ViewportBottom) => {
                // M54 ZKEY-4：只移动视口，光标索引不变；尊重 scrolloff。
                let h = viewport_h as usize;
                let so = state.config.ui.scrolloff.min(h.saturating_sub(1));
                let tab = state.active_tab();
                let cursor = tab.focused_cursor();
                let target = match action {
                    Some(Action::ViewportTop) => cursor.saturating_sub(so),
                    Some(Action::ViewportCenter) => cursor.saturating_sub(h / 2),
                    _ => (cursor + 1 + so).saturating_sub(h),
                };
                let tab = state.active_tab_mut();
                if tab.focus == crate::tab::Focus::Right {
                    tab.right.scroll = target;
                } else {
                    tab.scroll = target;
                }
                return Some(Outcome::Continue);
            }
            Some(Action::GitUi) => {
                // M25-6：gi——PATH 优先级探测 gitui→ziggity→lazygit；复用
                // M18-4 分流（terminal_in_new_window 语义与 :! / 自定义命令一致）。
                // M48-FIX：非 git 仓库不启动（否则 gitui 反复提示建仓库）。
                if crate::app::exec::git_root_of(state.active_tab().focus_base()).is_none() {
                    *msg = Some("gi: 当前焦点目录不在 git 仓库中".to_owned());
                    return Some(Outcome::Continue);
                }
                return Some(match crate::git::find_git_tui() {
                    Some(bin) => {
                        let ui = state.config.ui.clone();
                        let run_dir = state.active_tab().focus_base().to_path_buf();
                        // EXTERNAL-TITLE-2：`gi` 标题 `<实际 git TUI>-<起点 basename>`。
                        let title = crate::app::exec::git_tui_title(bin, &run_dir);
                        match crate::app::exec::run_external_target_with_dir_title(
                            &ui,
                            bin,
                            &run_dir,
                            Some(&title),
                        ) {
                            ExternalRun::Multiplexer(m) => {
                                if !m.is_empty() {
                                    *msg = Some(m);
                                }
                                Outcome::Continue
                            }
                            ExternalRun::CurrentPane(cmd) => Outcome::RunUserCommand { cmd },
                        }
                    }
                    None => {
                        *msg = Some(
                            "gi: 未找到 git TUI（PATH 探测 gitui / ziggity / lazygit 均失败）"
                                .to_owned(),
                        );
                        Outcome::Continue
                    }
                });
            }
            Some(Action::RenameStart) | Some(Action::RenameClear) | Some(Action::RenameAppend) => {
                // M21-E4：I/A 保留原名（光标首/尾），cc 清空（光标归零）。
                if state.active_tab().in_results() {
                    *msg = Some("搜索结果视图只读".to_owned());
                    return None;
                }
                if state.active_tab().on_parent_row {
                    *msg = Some("`..` 行仅导航".to_owned());
                    return None;
                }
                let tab = state.active_tab();
                if let (Location::Physical(base), Some(item)) =
                    (&tab.location, tab.entries.get(tab.cursor))
                {
                    let name = item.name.clone();
                    let (input, pos) = if matches!(action, Some(Action::RenameClear)) {
                        (String::new(), 0)
                    } else if matches!(action, Some(Action::RenameAppend)) {
                        (name.clone(), name.chars().count())
                    } else {
                        (name.clone(), 0)
                    };
                    return Some(Outcome::EnterRename {
                        path: base.join(&name),
                        input,
                        pos,
                    });
                }
            }
            Some(Action::RenameBatch) => {
                // M13-6：cw 批量重命名——收集标记（或光标单条）名单。
                // M38-1：find/grep 结果视图可操作（映射真实路径）。
                if state.active_tab().in_results() && !state.active_tab().results_actions_enabled()
                {
                    *msg = Some("搜索结果视图只读".to_owned());
                    return None;
                }
                if state.active_tab().on_parent_row {
                    // FEAT-2：`..` 行仅导航。
                    *msg = Some("`..` 行仅导航".to_owned());
                    return None;
                }
                let tab = state.active_tab();
                if let Location::Physical(base) = &tab.location {
                    let names: Vec<String> = if tab.tags.is_empty() {
                        tab.entries
                            .get(tab.cursor)
                            .map(|i| i.name.clone())
                            .into_iter()
                            .collect()
                    } else {
                        // 按列表顺序收集标记条目（确定性）。
                        tab.entries
                            .iter()
                            .filter(|i| tab.tags.contains(&i.name))
                            .map(|i| i.name.clone())
                            .collect()
                    };
                    if !names.is_empty() {
                        return Some(Outcome::BatchRename {
                            base: base.clone(),
                            names,
                        });
                    }
                }
            }
            Some(Action::DeletePermanent) => {
                // M13-3：DD 永久删除——确认提示后跳过暂存（不可逆强提示）。
                if state.active_tab().in_results() {
                    *msg = Some("搜索结果视图只读".to_owned());
                    return None;
                }
                if state.active_tab().on_parent_row {
                    // FEAT-2：`..` 行仅导航。
                    *msg = Some("`..` 行仅导航".to_owned());
                    return None;
                }
                if matches!(
                    state.active_tab().location,
                    crate::tab::Location::Archive { .. }
                ) {
                    *msg = Some("归档视图只读（解压后可修改）".to_owned());
                    return None;
                }
                let tab = state.active_tab();
                if let (Location::Physical(base), Some(item)) =
                    (&tab.location, tab.entries.get(tab.cursor))
                {
                    return Some(Outcome::ConfirmDelete(base.join(&item.name), true, None));
                }
            }
            Some(Action::HistPrev) | Some(Action::HistNext) => {
                // M16 NAV-3/M19-2：目录历史后退/前进（远端位置走会话恢复）。
                let forward = matches!(action, Some(Action::HistNext));
                if hist_move(state, forward, msg).is_err() {
                    return None; // 错误已入 msg
                }
            }
            Some(Action::Yank) => {
                // FIX-2：yy——可视选择 → 标记 → 光标起 N 条（count 前缀），
                // 放入复制缓冲区（cut=false；dd 的 cut 缓冲接线待后续）。
                if state.active_tab().on_parent_row {
                    // FEAT-2：`..` 行仅导航。
                    *msg = Some("`..` 行仅导航".to_owned());
                    return None;
                }
                // M17 SRCH：结果视图 yy = 命中文件路径本身。
                if let Some(r) = state.active_tab().results.as_ref() {
                    let count = count.unwrap_or(1).max(1);
                    let start = state.active_tab().cursor.min(r.items.len());
                    let end = (start + count).min(r.items.len());
                    let paths: Vec<PathBuf> =
                        r.items[start..end].iter().map(|i| i.path.clone()).collect();
                    let n = paths.len();
                    state.yank = Some(crate::state::YankBuffer {
                        paths,
                        cut: false,
                        source: crate::state::YankSource::Local,
                    });
                    *msg = Some(format!("Yanked {n} item(s)"));
                    return None;
                }
                // M20-1：远端视图 yy = 远端路径（YankSource::Remote）。
                if let Some(remote) = state.active_tab().location.remote_name() {
                    let count = count.unwrap_or(1).max(1);
                    // SELECT-UNION：远端视图同样 Visual ∪ tags。
                    let names: Vec<String> =
                        crate::app::exec::selected_names_with_count(state, Some(count));
                    let base = match &state.active_tab().location {
                        Location::Remote { path, .. } => path.clone(),
                        _ => PathBuf::from("/"),
                    };
                    let names: Vec<PathBuf> = names
                        .iter()
                        .map(|i| {
                            if base == std::path::Path::new("/") {
                                PathBuf::from(format!("/{i}"))
                            } else {
                                base.join(i)
                            }
                        })
                        .collect();
                    let n = names.len();
                    if n == 0 {
                        *msg = Some("yy: 无可复制的条目".to_owned());
                        return None;
                    }
                    state.yank = Some(crate::state::YankBuffer {
                        paths: names,
                        cut: false,
                        source: crate::state::YankSource::Remote(remote),
                    });
                    *msg = Some(format!("Yanked {n} item(s)"));
                    return None;
                }
                let count = count.unwrap_or(1).max(1);
                // M45-7b：归档虚拟目录内 yy = 成员路径（供 p/P 解压粘贴）。
                if let Location::Archive { host, inner } = state.active_tab().location.clone() {
                    // SELECT-UNION：归档视图同样 Visual ∪ tags。
                    let names: Vec<String> =
                        crate::app::exec::selected_names_with_count(state, Some(count));
                    let base_inner = inner.to_string_lossy().replace('\\', "/");
                    let paths: Vec<PathBuf> = names
                        .iter()
                        .map(|n| {
                            if base_inner.is_empty() {
                                PathBuf::from(n)
                            } else {
                                PathBuf::from(format!("{base_inner}/{n}"))
                            }
                        })
                        .collect();
                    let n = paths.len();
                    if n == 0 {
                        *msg = Some("yy: 无可复制的条目".to_owned());
                    } else {
                        state.yank = Some(crate::state::YankBuffer {
                            paths,
                            cut: false,
                            source: crate::state::YankSource::Archive { host },
                        });
                        *msg = Some(format!("Yanked {n} item(s)"));
                    }
                    return None;
                }
                // SELECT-UNION：Visual ∪ tags（selected_indices 统一选集）。
                let names: Vec<String> =
                    crate::app::exec::selected_names_with_count(state, Some(count));
                if names.is_empty() {
                    *msg = Some("yy: 无可复制的条目".to_owned());
                } else {
                    let had_visual = state.active_tab().visual.is_some();
                    let base = state.active_tab().location.base_dir().to_path_buf();
                    let paths: Vec<PathBuf> = names.iter().map(|n| base.join(n)).collect();
                    let n = paths.len();
                    state.yank = Some(crate::state::YankBuffer {
                        paths: paths.clone(),
                        cut: false,
                        source: crate::state::YankSource::Local,
                    });
                    // SELECT-UNION：visual 态 yy 顺带写系统剪贴板（LIST-CONTRACT §6）。
                    if had_visual {
                        let text = paths
                            .iter()
                            .map(|p| p.to_string_lossy().replace('\\', "/"))
                            .collect::<Vec<_>>()
                            .join("\n");
                        if !copy_to_clipboard(&text) {
                            *msg = Some("复制失败：剪贴板不可用".to_owned());
                        }
                    }
                    *msg = Some(format!("Yanked {n} item(s)"));
                }
            }
            _ => {}
        }
        None
    }

    // M42：只有显式 `Tab` 进入预览窗格（preview_focus）时，按键才路由给
    // 查看器（滚动/搜索）；焦点留在原 pane 时按键照常作用于目录列表，
    // 对侧预览由 refresh_viewer_follow 跟随光标。
    //
    // M42：view 模式开着、焦点仍在原 pane 时，Tab/Space 显式进入预览窗格
    // （按键随后路由给查看器）；预览窗格内的 Tab 由下方分支返回。
    if state.active_tab().view_mode
        && state.active_tab().viewer.is_some()
        && !state.active_tab().preview_focus
        && matches!(key.code, KeyCode::Tab | KeyCode::Char(' '))
    {
        input.count = None;
        state.active_tab_mut().preview_focus = true;
        input.switch_mode_map(Some("view"));
        *msg = Some("view: 焦点进入预览（Tab 返回）".to_owned());
        return Outcome::Continue;
    }

    // M17 VIEW-1：查看器内滚动/搜索/退出全部作用于查看器（列表光标不动）。
    // M17/M121：查看器焦点——所有按键由共享预览 Nav 处理，不触发文件操作。
    // VIEW-LINE：`:` 不再放行进入命令模式，而是行号跳转前缀。
    if state.active_tab().viewer.is_some() && state.active_tab().preview_focus {
        let goto_active = state.viewer_goto_line.is_some();
        // PDF-NAV-1：S2 内 Tab/Esc 无条件退出查看区（不依赖 keymap 映射或
        // PreviewNav 返回路径——任何序列/键位残留都不应吞掉这两个键）。
        // 行号输入态（`:N`）的 Esc 取消仍由下方 PreviewNav 处理。
        if !goto_active {
            match key.code {
                KeyCode::Tab => {
                    input.count = None;
                    input.switch_mode_map(None);
                    state.active_tab_mut().preview_focus = false;
                    return Outcome::Continue;
                }
                KeyCode::Esc => {
                    input.count = None;
                    // UX-FIX-1219：预览内搜索已提交时先清 query/高亮并保留预览；
                    // 再次 Esc 才关闭查看器。
                    if state
                        .active_tab()
                        .viewer
                        .as_ref()
                        .is_some_and(|v| v.query.is_some())
                    {
                        if let Some(v) = state.active_tab_mut().viewer.as_mut() {
                            v.query = None;
                            v.match_line = 0;
                        }
                        *msg = None;
                        return Outcome::Continue;
                    }
                    input.switch_mode_map(None);
                    let tab = state.active_tab_mut();
                    tab.view_mode = false;
                    tab.viewer = None;
                    tab.thumb_grid = None;
                    tab.preview_focus = false;
                    return Outcome::Continue;
                }
                _ => {}
            }
        }
        // IMGUX：S2 图片/PDF 用既有 opener 分层/系统 opener 打开当前预览文件。
        if !goto_active
            && key.code == KeyCode::Char('O')
            && !key.modifiers.contains(KeyModifiers::CONTROL)
        {
            input.count = None;
            if let Some(v) = state.active_tab_mut().viewer.as_mut() {
                v.g_pending = None;
                v.z_pending = false;
                v.y_pending = false;
            }
            crate::app::exec::open_viewer_target(state, msg);
            return Outcome::Continue;
        }
        // IMGUX：S2 图片序列导航与 Enter 缩略图网格（仅当前目标为图片）。
        if !goto_active
            && viewer_image_path(state).is_some()
            && !key.modifiers.contains(KeyModifiers::CONTROL)
        {
            match key.code {
                KeyCode::Enter => {
                    let current = viewer_image_path(state);
                    let paths = state.active_tab().focused_image_sequence();
                    if paths.is_empty() {
                        *msg = Some("当前目录无图片文件".to_owned());
                        return Outcome::Continue;
                    }
                    let focus = current
                        .and_then(|p| paths.iter().position(|x| x == &p))
                        .unwrap_or(0);
                    if let Some(p) = paths.get(focus) {
                        state.active_tab_mut().select_focused_path(p);
                    }
                    state.reset_thumb_loads();
                    let tab = state.active_tab_mut();
                    tab.thumb_grid = Some(crate::thumbs::ThumbGrid::new(paths, focus));
                    tab.preview_focus = false;
                    input.count = None;
                    input.switch_mode_map(None);
                    *msg = Some("缩略图网格已开启（j/k 移动，Enter 打开）".to_owned());
                    return Outcome::Continue;
                }
                KeyCode::Char('j') | KeyCode::Down | KeyCode::Char('l') | KeyCode::Right => {
                    let n = input.count.take().unwrap_or(1).max(1) as i64;
                    if jump_view_image(state, msg, n) {
                        return Outcome::Continue;
                    }
                }
                KeyCode::Char('k') | KeyCode::Up | KeyCode::Char('h') | KeyCode::Left => {
                    let n = input.count.take().unwrap_or(1).max(1) as i64;
                    if jump_view_image(state, msg, -n) {
                        return Outcome::Continue;
                    }
                }
                KeyCode::Char('G') => {
                    input.count = None;
                    if jump_view_image(state, msg, i64::MAX) {
                        return Outcome::Continue;
                    }
                }
                _ => {}
            }
        }
        if !goto_active
            && matches!(
                key.code,
                KeyCode::Char('[')
                    | KeyCode::Char(']')
                    | KeyCode::Char('J')
                    | KeyCode::Char('K')
                    | KeyCode::Char(',')
                    | KeyCode::Char('.')
            )
            && !key.modifiers.contains(KeyModifiers::CONTROL)
        {
            let target = state
                .active_tab()
                .viewer
                .as_ref()
                .and_then(|v| v.path.clone())
                .or_else(|| state.active_tab().preview_target());
            let kind = target
                .as_deref()
                .map(crate::preview::preview_kind)
                .unwrap_or(crate::preview::PreviewKind::Text);
            let is_page_key_target = matches!(
                kind,
                crate::preview::PreviewKind::Image | crate::preview::PreviewKind::Pdf
            );
            if is_page_key_target {
                let count = input.count.take();
                let code = key.code;
                let next = matches!(
                    code,
                    KeyCode::Char('J') | KeyCode::Char('.') | KeyCode::Char(']')
                );
                let Some(path) = target else {
                    return Outcome::Continue;
                };
                if kind == crate::preview::PreviewKind::Pdf && crate::pdf::is_oversized_pdf(&path) {
                    *msg = Some("PDF 超过 64MiB，仅预览第一页（不支持翻页）".to_owned());
                    return Outcome::Continue;
                }
                let current = state
                    .active_tab()
                    .viewer
                    .as_ref()
                    .map(|v| v.page)
                    .unwrap_or(0);
                if kind == crate::preview::PreviewKind::Image {
                    let total = crate::image::cached_frame_count(&path).unwrap_or(1);
                    if total <= 1 {
                        *msg = Some("单页图片，没有其它页".to_owned());
                        return Outcome::Continue;
                    }
                    let target_page = if let Some(n) = count {
                        (n.saturating_sub(1)).min(total as usize - 1) as u32
                    } else if next {
                        if current.saturating_add(1) >= total {
                            *msg = Some("已是最后一页".to_owned());
                            return Outcome::Continue;
                        }
                        current + 1
                    } else {
                        if current == 0 {
                            *msg = Some("已是第一页".to_owned());
                            return Outcome::Continue;
                        }
                        current - 1
                    };
                    if let Some(v) = state.active_tab_mut().viewer.as_mut() {
                        v.page = target_page;
                        v.g_pending = None;
                        v.z_pending = false;
                        v.y_pending = false;
                    }
                    *msg = Some(format!("页 {}/{}", target_page + 1, total));
                } else {
                    let total = crate::pdf::cached_pdf_page_count(&path).unwrap_or(0);
                    let target_page = if let Some(n) = count {
                        let raw = n.saturating_sub(1) as u32;
                        if total > 0 {
                            raw.min(total.saturating_sub(1))
                        } else {
                            raw
                        }
                    } else if next {
                        if total > 0 && current.saturating_add(1) >= total {
                            *msg = Some("已是最后一页".to_owned());
                            return Outcome::Continue;
                        }
                        current.saturating_add(1)
                    } else {
                        if current == 0 {
                            *msg = Some("已是第一页".to_owned());
                            return Outcome::Continue;
                        }
                        current - 1
                    };
                    if let Some(v) = state.active_tab_mut().viewer.as_mut() {
                        v.page = target_page;
                        v.g_pending = None;
                        v.z_pending = false;
                        v.y_pending = false;
                    }
                    *msg = Some(if total > 0 {
                        format!("页 {}/{}", target_page + 1, total)
                    } else {
                        format!("页 {}", target_page + 1)
                    });
                }
                return Outcome::Continue;
            }
            if matches!(key.code, KeyCode::Char('[') | KeyCode::Char(']')) {
                input.count = None;
                return Outcome::Continue;
            }
        }
        if !goto_active && key.code == KeyCode::Char('G') {
            // M113-2：PreviewBottom 下按查看器实际高度定位末屏；
            // LIST-CONTRACT §2.2：N 前缀跳到第 N 行。
            let count = input.count.take();
            let bottom_h = viewer_content_height(state, viewport_h);
            if let Some(n) = count {
                // FIX-LONG-LINE-WRAP-1：软换行下 NG 按物理行号换算显示行。
                let target = state
                    .wrap_phys_to_display_row(n)
                    .unwrap_or_else(|| n.saturating_sub(1));
                if let Some(v) = state.active_tab_mut().viewer.as_mut() {
                    v.g_pending = None;
                    v.scroll = target.min(v.line_count.saturating_sub(1));
                }
            } else {
                let tab = state.active_tab_mut();
                if let Some(v) = tab.viewer.as_mut() {
                    v.g_pending = None;
                }
                tab.viewer_goto(false, bottom_h);
            }
            return Outcome::Continue;
        }
        // PREVIEW-FIX：S2 全局标签键（gt/gT/Ngt/N gT/gn/gc）先于 PreviewNav 识别。
        // 首按 g 由 PreviewNav 置 g_pending 并保留数字计数，第二键为 t/T/n/c 时
        // 执行既有标签 Action（计数语义与列表一致），其余按键按原语义消费计数。
        if !goto_active {
            let pending_g = state
                .active_tab()
                .viewer
                .as_ref()
                .is_some_and(|v| v.g_pending.is_some());
            let tab_action = if !ctrl && pending_g {
                match key.code {
                    KeyCode::Char('t') => Some(crate::keymap::Action::NextTab),
                    KeyCode::Char('T') => Some(crate::keymap::Action::PrevTab),
                    KeyCode::Char('n') => Some(crate::keymap::Action::TabNew),
                    KeyCode::Char('c') => Some(crate::keymap::Action::TabClose),
                    _ => None,
                }
            } else {
                None
            };
            if let Some(action) = tab_action {
                if let Some(v) = state.active_tab_mut().viewer.as_mut() {
                    v.g_pending = None;
                    v.z_pending = false;
                    v.y_pending = false;
                }
                let count = input.count.take();
                input.count = None;
                let outcome = execute_action(state, input, msg, Some(action), count, viewport_h);
                if matches!(outcome, Some(Outcome::Quit)) {
                    return Outcome::Quit;
                }
                if let Some(outcome) = outcome {
                    return outcome;
                }
                return Outcome::Continue;
            }
        }
        let pending_g = state
            .active_tab()
            .viewer
            .as_ref()
            .is_some_and(|v| v.g_pending.is_some());
        // IMGUX：S2 图片预览的 gg 跳第一张（gt/gT/gn/gc 已在此前标签分支处理）。
        if !goto_active
            && pending_g
            && key.code == KeyCode::Char('g')
            && viewer_image_path(state).is_some()
        {
            input.count = None;
            if let Some(v) = state.active_tab_mut().viewer.as_mut() {
                v.g_pending = None;
                v.z_pending = false;
                v.y_pending = false;
            }
            let _ = jump_view_image(state, msg, i64::MIN);
            return Outcome::Continue;
        }
        // 待决 g 后若第二键既非 gg 也非标签第二键，先清 g_pending 再交给
        // PreviewNav，避免 j/k 等分支保留旧前缀污染后续序列。
        if !goto_active
            && pending_g
            && key.code != KeyCode::Char('g')
            && let Some(v) = state.active_tab_mut().viewer.as_mut()
        {
            v.g_pending = None;
        }
        let count = if !goto_active && key.code == KeyCode::Char('g') && !pending_g {
            // 首按 g：保留数字计数到第二键供标签序列读取；PreviewNav 的 gg 不使用 count。
            None
        } else if pending_g {
            // g 序列第二键：gg 把保留计数交给 PreviewNav（Ngg 跳第 N 行）；
            // 非标签序列的其它第二键丢弃计数。
            let held = input.count.take();
            if key.code == KeyCode::Char('g') {
                held
            } else {
                None
            }
        } else {
            input.count.take()
        };
        // FIX-CURSEARCH-OCC：查看器 `n/N` 按 occurrence 逐项导航，视口高度
        // 扣除标签栏/状态栏/预览标题与边框（真实内容高度），保证跳转可见。
        if key.kind == KeyEventKind::Press
            && !ctrl
            && matches!(key.code, KeyCode::Char('n') | KeyCode::Char('N'))
            && let Some(query) = state
                .active_tab()
                .viewer
                .as_ref()
                .and_then(|v| v.query.clone())
            && let Some(lines) = state.preview_focus_lines()
        {
            let forward = key.code == KeyCode::Char('n');
            let real_h = viewer_content_height(state, viewport_h);
            for _ in 0..count.unwrap_or(1).max(1) {
                state
                    .active_tab_mut()
                    .viewer_jump_match_lines_with_viewport(forward, &query, &lines, real_h);
            }
            return Outcome::Continue;
        }
        let lines = state.preview_focus_lines().unwrap_or_default();
        let viewport_lines = viewport_h.saturating_sub(1).max(1) as usize;
        let outcome = {
            // VIEW-LINE：直接按字段借用，避免同时借用 `viewer_goto_line` 冲突。
            let active = state.active;
            let tab = &mut state.tabs[active];
            let Some(v) = tab.viewer.as_mut() else {
                return Outcome::Continue;
            };
            let mut nav = super::preview_nav::PreviewNav {
                scroll: &mut v.scroll,
                line_count: v.line_count.max(lines.len()),
                query: &mut v.query,
                match_index: &mut v.match_line,
                visual: &mut v.visual,
                y_pending: &mut v.y_pending,
                g_pending: &mut v.g_pending,
                z_pending: &mut v.z_pending,
                zoom: &mut v.zoom,
                goto_line: &mut state.viewer_goto_line,
            };
            nav.handle_key(key.code, ctrl, count, viewport_lines, &lines)
        };
        match outcome {
            super::preview_nav::PreviewOutcome::Continue => return Outcome::Continue,
            super::preview_nav::PreviewOutcome::BackToList => {
                state.active_tab_mut().preview_focus = false;
                input.switch_mode_map(None);
                *msg = None;
                return Outcome::Continue;
            }
            super::preview_nav::PreviewOutcome::Close => {
                input.switch_mode_map(None);
                let tab = state.active_tab_mut();
                tab.viewer = None;
                tab.thumb_grid = None;
                tab.view_mode = false;
                tab.preview_focus = false;
                *msg = None;
                return Outcome::Continue;
            }
            super::preview_nav::PreviewOutcome::Search => {
                return Outcome::EnterViewerSearch;
            }
            super::preview_nav::PreviewOutcome::GotoLineInput(buf) => {
                *msg = Some(format!(":{buf}"));
                return Outcome::Continue;
            }
            super::preview_nav::PreviewOutcome::GotoLine { n, clamped } => {
                // FIX-LONG-LINE-WRAP-1：软换行下 `:N` 按 vim 物理行号跳到该行首段。
                if let Some(row) = state.wrap_phys_to_display_row(n)
                    && let Some(v) = state.active_tab_mut().viewer.as_mut()
                {
                    v.scroll = row;
                }
                *msg = Some(if clamped {
                    "行号超出范围，已跳到末行".to_owned()
                } else {
                    format!("已跳到第 {n} 行")
                });
                return Outcome::Continue;
            }
            super::preview_nav::PreviewOutcome::GotoLineCancel => {
                *msg = None;
                return Outcome::Continue;
            }
            super::preview_nav::PreviewOutcome::Copy(text) => {
                if crate::app::exec::copy_to_clipboard(&text) {
                    *msg = None;
                } else {
                    *msg = Some("复制失败：剪贴板不可用".to_owned());
                }
                return Outcome::Continue;
            }
        }
    }

    if is_quit_key(key) {
        return Outcome::Quit;
    }

    // FIX-7：右 pane Normal 模式完整复用共享 Action 分发器；特殊的
    // 进入/返回目录和焦点切换在投影前处理。
    if state.active_tab().focus == crate::tab::Focus::Right {
        match key.code {
            KeyCode::Char('/') if !ctrl => {
                input.count = None;
                return Outcome::EnterSearch;
            }
            KeyCode::Char(':') if !ctrl => {
                input.count = None;
                return Outcome::EnterCommand;
            }
            KeyCode::Char('g') if !ctrl => {
                input
                    .seq
                    .push(crate::keymap::Key::plain(KeyCode::Char('g')));
                return Outcome::Continue;
            }
            KeyCode::Char('n') if !ctrl => {
                let n = input.count.take().unwrap_or(1);
                run_search_with_count(state, msg, true, n);
                return Outcome::Continue;
            }
            KeyCode::Char('N') if !ctrl => {
                let n = input.count.take().unwrap_or(1);
                run_search_with_count(state, msg, false, n);
                return Outcome::Continue;
            }
            _ => {}
        }
        return handle_right_key(state, msg, key, None);
    }

    // M19-2：远端视图——l/Enter=进入子目录或打开、h=上级/返回本地。
    if matches!(state.active_tab().location, Location::Remote { .. }) {
        match key.code {
            KeyCode::Char('h') if !ctrl => {
                input.count = None;
                if let Err(e) = remote_up(state) {
                    *msg = Some(e);
                } else {
                    *msg = None;
                }
                return Outcome::Continue;
            }
            KeyCode::Char('l') | KeyCode::Enter if !ctrl => {
                input.count = None;
                // `../` 行在远端根退出服务器（回到进入前本地目录），子目录上溯一层。
                if state.active_tab().on_parent_row {
                    if let Err(e) = remote_up(state) {
                        *msg = Some(e);
                    } else {
                        *msg = None;
                    }
                    return Outcome::Continue;
                }
                let tab = state.active_tab();
                let (path, is_dir, name) = match (&tab.location, tab.entries.get(tab.cursor)) {
                    (Location::Remote { path, .. }, Some(item)) => {
                        (path.clone(), item.is_dir, item.name.clone())
                    }
                    _ => return Outcome::Continue,
                };
                if is_dir {
                    let child = if path == std::path::Path::new("/") {
                        PathBuf::from(format!("/{name}"))
                    } else {
                        path.join(&name)
                    };
                    if let Err(e) = remote_navigate(state, &child) {
                        *msg = Some(e);
                    } else {
                        *msg = None;
                    }
                } else {
                    // M22-6：远端文件打开 = read → 临时副本 → system opener；
                    // 副本保留至进程退出统一清理（Windows opener 可能锁定文件）。
                    let full = if path == std::path::Path::new("/") {
                        PathBuf::from(format!("/{name}"))
                    } else {
                        path.join(&name)
                    };
                    let remote = state
                        .active_tab()
                        .location
                        .remote_name()
                        .unwrap_or_default();
                    match remote_open_file(state, &remote, &full) {
                        Ok(m) => *msg = m,
                        Err(e) => *msg = Some(e),
                    }
                }
                return Outcome::Continue;
            }
            _ => {}
        }
    }

    // M17 SRCH：结果虚拟目录——l/Enter=定位、Esc/h=退出、v/t=只读拒绝；
    // 其余导航/yy/预览键落回既有处理（目录语义）。
    if state.active_tab().in_results() {
        match key.code {
            // M28-2：rename 预览——y 应用整批；其余类别落到既有处理（yy 等）。
            KeyCode::Char('y')
                if !ctrl
                    && state
                        .active_tab()
                        .results
                        .as_ref()
                        .map(|r| r.kind == crate::search::SearchKind::RenamePreview)
                        .unwrap_or(false) =>
            {
                input.count = None;
                apply_rename_preview(state, msg);
                return Outcome::Continue;
            }
            KeyCode::Esc | KeyCode::Char('h') if !ctrl => {
                input.count = None;
                let cfg = state.config.clone();
                state.active_tab_mut().exit_results(cfg);
                *msg = Some("已退出搜索结果".to_owned());
                return Outcome::Continue;
            }
            KeyCode::Char('l') | KeyCode::Enter if !ctrl => {
                input.count = None;
                // M22-5：远端结果定位——退出结果视图 + remote_navigate 父目录
                // + 光标停在该文件（navigate_to 语义对远端不可用）。
                if matches!(state.active_tab().location, Location::Remote { .. }) {
                    match remote_locate_result(state) {
                        Ok(()) => *msg = None,
                        Err(e) => *msg = Some(format!("定位失败: {e}")),
                    }
                    return Outcome::Continue;
                }
                let cfg = state.config.clone();
                if let Err(e) = state.active_tab_mut().locate_result(cfg) {
                    *msg = Some(format!("定位失败: {e}"));
                } else {
                    *msg = None;
                }
                return Outcome::Continue;
            }
            KeyCode::Char('t') | KeyCode::Char('v') if !ctrl => {
                input.count = None;
                *msg = Some("搜索结果视图只读".to_owned());
                return Outcome::Continue;
            }
            _ => {}
        }
    }

    // M14-1/M18-4：Tab 或 Space 切换焦点 pane（左 → 右；vifm 语义）。
    // M21-F2：焦点经边框/当前行样式呈现，状态栏不再提示焦点文字。
    if (key.code == KeyCode::Tab || key.code == KeyCode::Char(' '))
        && key.kind == KeyEventKind::Press
    {
        input.count = None;
        state.active_tab_mut().focus = crate::tab::Focus::Right;
        return Outcome::Continue;
    }

    // Esc：退出可视选择并清除标记（M3-1/M118-3）；M47-2：清除焦点 pane
    // 的过滤状态。FIX-15：S1（焦点在目录列表、预览已开）Esc 关闭预览——
    // 与 `w` 同义，焦点留列表（此前只能再按 `w` 关闭）。
    if key.code == KeyCode::Esc {
        input.count = None;
        // ARCHIVE-OP：Esc 取消等待中的读取操作；索引本身继续构建。
        if state.pending_archive.take().is_some() {
            *msg = Some("已取消等待（索引继续）".to_owned());
            return Outcome::Continue;
        }
        let tab = state.active_tab();
        let view_closable =
            tab.view_mode && tab.viewer.is_some() && !tab.preview_focus && tab.thumb_grid.is_none();
        // UX-FIX-1219：Normal Esc 清除已提交 `/` 搜索（匹配高亮与计数不残留）
        // 并与既有 visual/tag/filter 清理一并处理；有搜索时不清预览。
        let had_search = tab.search.is_some();
        let had_visual = tab.focused_visual_range().is_some();
        let had_tags = tab.tagged_count_focused() > 0;
        let had_filter = tab.focused_filter().is_some();
        let had_type = tab.focused_type_filter() != crate::tab::TypeFilter::All;
        if had_search {
            state.active_tab_mut().search = None;
        }
        if had_visual || had_tags {
            state.active_tab_mut().clear_selection_focused();
            if had_visual {
                // M33-2：退出 visual → 还原 normal 主表。
                input.switch_mode_map(None);
            }
        }
        // FILTER-ESC：Esc 一并清除类型过滤与 `=` 过滤，保留当前高亮条目与
        // 视口相对位置（UX-FIX-1218）。
        if had_filter || had_type {
            let cfg = state.config.clone();
            state.active_tab_mut().clear_filters_preserve(cfg);
        }
        if had_search || had_visual || had_tags || had_filter || had_type {
            *msg = None;
            return Outcome::Continue;
        }
        if view_closable {
            let tab = state.active_tab_mut();
            tab.view_mode = false;
            tab.viewer = None;
            tab.preview_focus = false;
            *msg = None;
            return Outcome::Continue;
        }
        return Outcome::Continue;
    }

    let half = (viewport_h.saturating_sub(1) / 2).max(1) as isize;

    // M10-5 GAP-1：用户显式绑定优先于内建单键处理（prepend 覆盖默认）。
    {
        let probe = crate::keymap::Key {
            code: key.code,
            ctrl,
        };
        if input.keymap.is_explicit(&[probe]) {
            let action = input.keymap.lookup(&[probe]);
            let count = input.count.take();
            input.count = None;
            if let Some(outcome) = execute_action(state, input, msg, action, count, viewport_h) {
                return outcome;
            }
            return Outcome::Continue;
        }
    }

    // M13-5 / FIX-1222：Ctrl-G → 文件详情对话框（物理/归档/远端成员，
    // 与右键 Info 同源；arm 顺序在 Char('g') 前缀分支之前，避免被前缀捕获）。
    if ctrl && let KeyCode::Char('g') = key.code {
        input.count = None;
        if state.active_tab().on_parent_row {
            // FEAT-2：`..` 行仅导航。
            *msg = Some("`..` 行仅导航".to_owned());
            return Outcome::Continue;
        }
        if let Some((path, text)) = crate::app::exec::current_item_info_for_tab(state.active_tab())
        {
            return Outcome::FileInfo { path, text };
        }
        return Outcome::Continue;
    }

    // CONFIRM-CTRL-MOD：未显式绑定且非内建 Ctrl 动作（Ctrl-D/U 半页在下方
    // 主 match 消费；Ctrl-G 详情在上方已处理；Ctrl-C 在 is_quit_key 退出）的
    // Ctrl+字母一律不落入普通字母分支——避免 Ctrl-O 打开 frecency、Ctrl-W
    // 切预览、Ctrl-S 进 shell 等误触发。
    if ctrl
        && matches!(key.code, KeyCode::Char(_))
        && !matches!(key.code, KeyCode::Char('d') | KeyCode::Char('u'))
    {
        input.count = None;
        *msg = Some("该 Ctrl 组合未绑定（可在 keymap 中配置）".to_owned());
        return Outcome::Continue;
    }

    // M13-7：树视图只读——写操作与导航入口拒绝（l/Enter/h/dd/DD/cw 前缀/u）。
    // Ctrl-d/u 半页滚动放行（ctrl 排除）。M41-2：←/→ 与 h/l 同受守卫。
    if state.active_tab().in_tree()
        && !ctrl
        && matches!(
            key.code,
            KeyCode::Char('l')
                | KeyCode::Enter
                | KeyCode::Char('h')
                | KeyCode::Right
                | KeyCode::Left
                | KeyCode::Char('d')
                | KeyCode::Char('D')
                | KeyCode::Char('c')
                | KeyCode::Char('u')
        )
    {
        input.count = None;
        *msg = Some("树视图为只读浏览（:tree 退出）".to_owned());
        return Outcome::Continue;
    }

    // M86-6：有 t 标记时单键 d/D 立即触发批量删除（与目录列表一致）；
    // 无标记时 d 仍是 dd 前缀，保持既有语义。
    if !ctrl
        && matches!(key.code, KeyCode::Char('d') | KeyCode::Char('D'))
        && state.active_tab().tagged_count_focused() > 0
    {
        input.count = None;
        input.seq.clear();
        if key.code == KeyCode::Char('D') {
            state.pending_permanent_delete = true;
        }
        return Outcome::ConfirmTagDelete;
    }

    // M41-2：方向键 ↑↓←→ 与 k/j/l/h 别名进同款臂——环绕、计数前缀、
    // `..` 行、M21-F4 返回定位等行为完全一致。
    match key.code {
        KeyCode::Char('G') => {
            // FIX-COUNT：NG → 光标定位到第 N 行（1-based）；无数字前缀 G 跳末尾。
            // M41-1 焦点分派（与 ToTop/gg 对齐）。
            if let Some(n) = input.count.take() {
                input.count = None;
                let tab = state.active_tab_mut();
                if tab.focus == crate::tab::Focus::Right {
                    tab.right.cursor = (n - 1).min(tab.right.entries.len().saturating_sub(1));
                } else {
                    // NGG-SCROLL：只移动光标，滚动偏移交给 sticky 视口同步
                    //（光标在视口内时列表不动，不再把第 N 项顶到首行）。
                    tab.cursor = (n - 1).min(tab.entries.len().saturating_sub(1));
                }
            } else if state.active_tab().focus == crate::tab::Focus::Right {
                state.active_tab_mut().right.cursor_bottom();
            } else {
                state.active_tab_mut().cursor_bottom();
            }
        }
        KeyCode::Char('d') if ctrl => state.active_tab_mut().move_cursor(half),
        KeyCode::Char('u') if ctrl => state.active_tab_mut().move_cursor(-half),
        KeyCode::Char('u') => {
            input.count = None;
            undo_last(state, msg);
        }
        KeyCode::Char('j') | KeyCode::Down => {
            // M13-4/M24-5：j/k 环绕 + 计数前缀 N 消耗。
            let n = input.count.take().unwrap_or(1).max(1);
            input.count = None;
            for _ in 0..n {
                state.active_tab_mut().move_cursor_wrap(1);
            }
        }
        KeyCode::Char('k') | KeyCode::Up => {
            let n = input.count.take().unwrap_or(1).max(1);
            input.count = None;
            for _ in 0..n {
                state.active_tab_mut().move_cursor_wrap(-1);
            }
        }
        KeyCode::Char('l') | KeyCode::Enter | KeyCode::Right => {
            input.count = None;
            open_selected(state, msg);
        }
        KeyCode::Char('h') | KeyCode::Left => {
            let n = input.count.take().unwrap_or(1).max(1);
            input.count = None;
            for _ in 0..n {
                let cfg = state.config.clone();
                if let Err(e) = state.active_tab_mut().return_parent(cfg) {
                    *msg = Some(format!("返回失败: {e}"));
                    break;
                }
            }
        }
        KeyCode::Char('/') => {
            input.count = None;
            return Outcome::EnterSearch;
        }
        KeyCode::Char('f') | KeyCode::Char('F') => {
            // M13-1：f/F 进入首字母搜索序列（第二键为搜索字符）。
            input.count = None;
            input.seq.push(crate::keymap::Key::plain(key.code));
        }
        KeyCode::Char('\'') => {
            // M16 NAV-1：' 进入快速跳转序列（第二键为 keyword 字符）。
            input.count = None;
            input.seq.push(crate::keymap::Key::plain(key.code));
        }
        KeyCode::Char('m') => {
            // M25-2：m 进入标记序列（第二键为 marks 字符，字母与数字）。
            input.count = None;
            input.seq.push(crate::keymap::Key::plain(key.code));
        }
        KeyCode::Char(';') | KeyCode::Char(',') => {
            // M13-1：重复上次首字母搜索（; 同向 / , 反向）。
            input.count = None;
            let tab = state.active_tab();
            if let Some((c, fwd)) = tab.char_search {
                let forward = if key.code == KeyCode::Char(';') {
                    fwd
                } else {
                    !fwd
                };
                if !state.active_tab_mut().jump_first_char(c, forward) {
                    *msg = Some(format!("无首字符 {c} 的条目"));
                }
            } else {
                *msg = Some("无上次首字母搜索".to_owned());
            }
        }
        KeyCode::Char('=') => {
            input.count = None;
            return Outcome::EnterFilter;
        }
        KeyCode::Char('n') => {
            let n = input.count.take().unwrap_or(1);
            run_search_with_count(state, msg, true, n);
        }
        KeyCode::Char('N') => {
            let n = input.count.take().unwrap_or(1);
            run_search_with_count(state, msg, false, n);
        }
        KeyCode::Char(':') => {
            input.count = None;
            return Outcome::EnterCommand;
        }
        KeyCode::Char('o') => {
            // M23-6：Frecency Pane 模式——焦点 pane 进入内嵌搜索（非浮层）。
            input.count = None;
            match load_jump_entries(state, JumpKind::Unified) {
                Ok(entries) => {
                    // M45-5a：cmd topic（:cd/tabnew 等命令文本）不可跳转——从
                    // o 选择器剔除，避免显示后 jump_to 报"无父目录"；命令书签
                    // 仍由 `'` 展开（M30-4 独立路径，不受影响）。
                    let entries = crate::app::exec::without_cmd_topic(entries);
                    return Outcome::OpenFrecencyPane { entries };
                }
                Err(e) => *msg = Some(e),
            }
        }
        // M10-3：`g`/`d`/`y`/`v`/`t` 前缀检测经 Keymap；单键动作经 dispatch。
        KeyCode::Char('g')
        | KeyCode::Char('d')
        | KeyCode::Char('D')
        | KeyCode::Char('c')
        | KeyCode::Char('y')
        | KeyCode::Char('z') => {
            let k = crate::keymap::Key::plain(key.code);
            if input.keymap.has_prefix(&[k]) {
                input.seq.push(k);
            }
        }
        KeyCode::Char('v') => {
            input.count = None;
            let entering = state.active_tab().visual.is_none();
            state.active_tab_mut().toggle_visual();
            // M33-2：进入/退出 visual → 切换 per-mode 键位表（未配置不换）。
            input.switch_mode_map(if entering { Some("visual") } else { None });
        }
        KeyCode::Char('t') => {
            input.count = None;
            state.active_tab_mut().toggle_tag();
        }
        KeyCode::Char('J') | KeyCode::Char('K') if !ctrl => {
            // M89-2：默认绑定走单键分派，需在此显式消费 count。
            let n = input.count.take().unwrap_or(1).max(1);
            input.count = None;
            tag_move_impl(state, msg, key.code == KeyCode::Char('J'), n);
        }
        KeyCode::Char('w') => {
            // M13-9：view 模式切换（预览窗格完整内容视图 ↔ 摘要预览）。
            // M42：焦点保持在当前 pane；Tab 才进入预览窗格（per-mode 键位表
            // 随之切换，未配置时不换）。
            input.count = None;
            let on = crate::app::exec::toggle_view_with_wait(state, msg);
            if msg.is_none() {
                *msg = Some(if on {
                    "view: 预览已开启（Tab 进入预览）".to_owned()
                } else {
                    "view: 已关闭预览".to_owned()
                });
            }
        }
        KeyCode::Char('p') | KeyCode::Char('P') => {
            // FIX-2：PutCopy/PutMove——消费 yank 缓冲区（复制/移动到当前目录）。
            input.count = None;
            paste_yanked(state, key.code == KeyCode::Char('P'), msg);
            // M48-5：同名冲突改阻塞式确认（原仅状态栏提示后放弃）。
            if !state.pending_paste_conflicts.is_empty() {
                return Outcome::ConfirmPaste;
            }
        }
        KeyCode::Char('s') => {
            // M18-3：挂起 TUI 进入 shell（vifm 既有习惯；M18-4 接入
            // terminal_in_new_window 配置后按配置分流）。
            input.count = None;
            return Outcome::EnterShell;
        }
        KeyCode::Char('S') => {
            // M18-1：排序对话框（唯一排序入口；`s` 仍为 shell，见 M18-3）。
            input.count = None;
            return Outcome::EnterSortDialog;
        }
        _ => {
            // GAP-1：非 Char 键（F 键/Home 等）的单键用户绑定兜底。
            let plain = crate::keymap::Key::plain(key.code);
            let with_ctrl = crate::keymap::Key {
                code: key.code,
                ctrl,
            };
            let action = input
                .keymap
                .lookup(&[plain])
                .or_else(|| input.keymap.lookup(&[with_ctrl]));
            input.count = None;
            if let Some(action) = action
                && !input.keymap.is_explicit(&[with_ctrl])
            {
                // 非显式（默认表绑定同键）才在此兜底；显式已在上方拦截。
                if let Some(outcome) =
                    execute_action(state, input, msg, Some(action), None, viewport_h)
                {
                    return outcome;
                }
            }
        }
    }
    Outcome::Continue
}

#[allow(dead_code)]
fn viewer_content_height(state: &AppState, viewport_h: u16) -> usize {
    let main_height = viewport_h.saturating_sub(1);
    let viewer_height = if state.config.ui.layout() == crate::config::LayoutMode::PreviewBottom {
        main_height.saturating_sub(main_height / 2)
    } else {
        main_height
    };
    // render_view_path uses a title row and a bordered content box.
    viewer_height.saturating_sub(3).max(1) as usize
}

fn dispatch_right_pane(
    state: &mut AppState,
    input: &mut InputState,
    msg: &mut Option<String>,
    key: KeyEvent,
    viewport_h: u16,
) -> Outcome {
    let tab_id = state.active;
    let tab_close_gen = state.tab_close_gen;
    {
        let tab = &mut state.tabs[tab_id];
        std::mem::swap(&mut tab.location, &mut tab.right.location);
        std::mem::swap(&mut tab.entries, &mut tab.right.entries);
        std::mem::swap(&mut tab.cursor, &mut tab.right.cursor);
        std::mem::swap(&mut tab.scroll, &mut tab.right.scroll);
        std::mem::swap(&mut tab.on_parent_row, &mut tab.right.on_parent_row);
        // FIX-1222：右 pane 独立历史随投影一起交换，共享分发器中的 navigate_to
        // 写入右 pane 历史而不污染左 pane。
        std::mem::swap(&mut tab.history, &mut tab.right.history);
        std::mem::swap(&mut tab.hist_pos, &mut tab.right.hist_pos);
        // M47-2/M47-8：过滤与选择状态也随焦点投影，使共享键位管道操作的是焦点栏数据。
        std::mem::swap(&mut tab.filter, &mut tab.right.filter);
        // FILTER-ZDZF：类型过滤随焦点投影，右栏焦点时共享 Action 管道写回右 pane。
        std::mem::swap(&mut tab.type_filter, &mut tab.right.type_filter);
        std::mem::swap(&mut tab.visual, &mut tab.right.visual);
        std::mem::swap(&mut tab.tags, &mut tab.right.tags);
        // FIX-RIGHT-H：排序状态必须随条目一起投影——共享分发器的刷新
        // （Tab::refresh / navigate_to）按 self.sort 重排投影后的条目；
        // 漏掉 sort 会让右栏被左栏排序重排（右栏条目顺序被污染）。
        std::mem::swap(&mut tab.sort, &mut tab.right.sort);
        // LIST-CURSOR-3：pending_focus_name 也必须随数据一起 swap——Normal 模式下
        // paste_yanked 根据 focus 判断把 pending 写到哪个槽位，dispatch_right_pane
        // 临时把 focus 设为 Left 欺骗共用逻辑，pending 必须跟着数据一起移动。
        std::mem::swap(
            &mut tab.pending_focus_name,
            &mut tab.right.pending_focus_name,
        );
        tab.focus = crate::tab::Focus::Left;
    }
    // FIX-1221：投影期间 refresh_tab_panes 只登记不投递，swap-back 后统一执行。
    let was_in_projection = state.in_right_projection;
    state.in_right_projection = true;
    let outcome = handle_key(state, input, msg, key, viewport_h);
    state.in_right_projection = was_in_projection;
    // FIX-TAB-CLOSE-PANIC-1：若 handle_key 关闭了标签（如右栏焦点按 gc），
    // 原 tab_id 已失效或已被其它标签占用，必须跳过 swap-back。
    if state.tab_close_gen != tab_close_gen {
        return outcome;
    }
    {
        let tab = &mut state.tabs[tab_id];
        std::mem::swap(&mut tab.location, &mut tab.right.location);
        std::mem::swap(&mut tab.entries, &mut tab.right.entries);
        std::mem::swap(&mut tab.cursor, &mut tab.right.cursor);
        std::mem::swap(&mut tab.scroll, &mut tab.right.scroll);
        std::mem::swap(&mut tab.on_parent_row, &mut tab.right.on_parent_row);
        std::mem::swap(&mut tab.history, &mut tab.right.history);
        std::mem::swap(&mut tab.hist_pos, &mut tab.right.hist_pos);
        std::mem::swap(&mut tab.filter, &mut tab.right.filter);
        // FILTER-ZDZF：类型过滤随焦点投影，右栏焦点时共享 Action 管道写回右 pane。
        std::mem::swap(&mut tab.type_filter, &mut tab.right.type_filter);
        std::mem::swap(&mut tab.visual, &mut tab.right.visual);
        std::mem::swap(&mut tab.tags, &mut tab.right.tags);
        std::mem::swap(&mut tab.sort, &mut tab.right.sort);
        std::mem::swap(
            &mut tab.pending_focus_name,
            &mut tab.right.pending_focus_name,
        );
        tab.focus = crate::tab::Focus::Right;
    }
    if state.pending_right_projection_refresh {
        state.pending_right_projection_refresh = false;
        refresh_tab_panes(state, tab_id);
    }
    outcome
}

/// FEAT-1/M41-3：鼠标事件处理——左键单击切换焦点 pane 并移动该 pane 光标
/// （高亮随焦点呈现；已聚焦行再次单击 = 打开，双击的第二击自然落到此路径；
/// 右 pane 打开 = 进入目录（物理目录或归档虚拟目录；文件 no-op）、滚轮逐行滚动作用于
/// 焦点 pane（每次精确移动一行，不跳变）。仅 Normal 模式响应（输入模式
/// 忽略）；标签栏/状态栏不响应；右键上下文菜单左右栏条目均可（RCLICK-UX）。Visual 选择由 tab.visual 锚点 + 光标移动自然延伸，鼠标
/// 只移动光标不破坏选区。
/// M126：该拖选是否应走“文本选区”（所见字符）而非语义复制。
/// M126-2b：有边框块的内区（四边内缩 1）——复制/高亮不落在外框表格线上。
pub(crate) fn inset1(r: ratatui::layout::Rect) -> ratatui::layout::Rect {
    ratatui::layout::Rect {
        x: r.x.saturating_add(1),
        y: r.y.saturating_add(1),
        width: r.width.saturating_sub(2),
        height: r.height.saturating_sub(2),
    }
}

/// M126-2b：预览文本区几何——标题行 1 + 方框边框（与 `render_view_path`
/// 同源：`area` = 标题 1 行 + `Block::bordered` 方框）。选区裁剪到内容内区。
pub(crate) fn preview_text_area(r: ratatui::layout::Rect) -> ratatui::layout::Rect {
    ratatui::layout::Rect {
        x: r.x.saturating_add(1),
        y: r.y.saturating_add(2),
        width: r.width.saturating_sub(2),
        height: r.height.saturating_sub(3),
    }
}

/// 返回 Some(裁剪区域) 表示文本选区，None 表示语义复制。
fn mouse_text_selection_clip(
    state: &AppState,
    mode: &InputMode,
    start: (u16, u16),
    area: ratatui::layout::Rect,
) -> Option<ratatui::layout::Rect> {
    if matches!(
        mode,
        InputMode::HelpView { .. } | InputMode::HelpSearch { .. }
    ) {
        // HELP-UX-1：帮助正文区（状态栏上方全屏、无边框）。
        return Some(crate::app::render::help_body_area(area));
    }
    if matches!(
        mode,
        InputMode::MessagesView { .. } | InputMode::MessagesSearch { .. }
    ) {
        // MSGLOG：日志正文区（render_view_box 内区，状态栏上方）。
        return Some(crate::app::render::messages_content_rect(area));
    }
    if matches!(
        mode,
        InputMode::TutorList { .. } | InputMode::TutorListSearch { .. }
    ) {
        // 向导模块列表：80% 居中对话框 + 边框，与 render_tutor_list 同源。
        let narrow =
            state.config.ui.narrow_threshold > 0 && area.width < state.config.ui.narrow_threshold;
        return Some(inset1(crate::app::render::tutor_dialog_rect_for(
            area, narrow,
        )));
    }
    if state.tutor.is_some() {
        // 向导会话：仅底部面板是文本区（面板 Block::bordered，裁剪到内区）；
        // 面板之外（目录列表）仍是语义复制。
        let narrow = area.width < 80;
        let panel_h = (area.height / 4).clamp(6, if narrow { 8 } else { 10 });
        let panel_y = area.height.saturating_sub(panel_h + 1);
        let panel = ratatui::layout::Rect {
            x: 0,
            y: panel_y,
            width: area.width,
            height: panel_h,
        };
        if start.1 >= panel.y && start.1 < panel.y + panel.height {
            return Some(inset1(panel));
        }
    }
    if let InputMode::Command { comp: Some(_), .. } = mode {
        return None; // 命令补全：语义复制
    }
    if !matches!(mode, InputMode::Normal) {
        return None;
    }
    let tab = state.active_tab();
    let layout = state.config.ui.layout();
    let viewing = tab.view_mode;
    // frecency 预览 pane：文本选区；frecency 列表：语义复制（路径/条目）。
    if let Some(pane) = tab.pane_frecency.as_ref() {
        let (list, preview) = crate::app::render::preview_layout_areas(
            area,
            tab.focus,
            state.config.preview.fixed_side,
        );
        let in_preview = start.0 >= preview.x
            && start.0 < preview.x + preview.width
            && start.1 >= preview.y
            && start.1 < preview.y + preview.height;
        let in_list = start.0 >= list.x
            && start.0 < list.x + list.width
            && start.1 >= list.y
            && start.1 < list.y + list.height;
        if in_preview && pane.preview_open {
            return Some(preview_text_area(preview));
        }
        if in_list {
            return None;
        }
        return if in_preview {
            Some(preview_text_area(preview))
        } else {
            None
        };
    }
    let [_, left, right, _] = crate::app::render::pane_layout(area, layout, viewing);
    let in_left = start.0 >= left.x
        && start.0 < left.x + left.width
        && start.1 >= left.y
        && start.1 < left.y + left.height;
    let in_right = start.0 >= right.x
        && start.0 < right.x + right.width
        && start.1 >= right.y
        && start.1 < right.y + right.height;
    if !in_left && !in_right {
        // 预览底栏/其它区域：文本选区。
        if viewing && layout == crate::config::LayoutMode::PreviewBottom {
            let [_, main, _status] = ratatui::layout::Layout::vertical([
                ratatui::layout::Constraint::Length(1),
                ratatui::layout::Constraint::Min(0),
                ratatui::layout::Constraint::Length(1),
            ])
            .areas(area);
            let [_, bottom] = ratatui::layout::Layout::vertical([
                ratatui::layout::Constraint::Ratio(1, 2),
                ratatui::layout::Constraint::Ratio(1, 2),
            ])
            .areas(main);
            return Some(preview_text_area(bottom));
        }
        return Some(area);
    }
    let preview_left = viewing
        && layout == crate::config::LayoutMode::Dual
        && tab.focus == crate::tab::Focus::Right;
    let preview_right = viewing
        && layout == crate::config::LayoutMode::Dual
        && tab.focus == crate::tab::Focus::Left;
    let single_preview = viewing && layout == crate::config::LayoutMode::Single;
    if in_left && (preview_left || single_preview) {
        return Some(preview_text_area(left));
    }
    if in_right && preview_right {
        return Some(preview_text_area(right));
    }
    if in_right
        && (layout == crate::config::LayoutMode::PreviewRight
            || tab.preview_focus
            || tab.pane_frecency.as_ref().is_some_and(|p| p.preview_focus))
    {
        return Some(preview_text_area(right));
    }
    None
}

/// M120-7：拖选释放后的复制文本——目录列表取起止行条目路径，预览取当前
/// 文件路径，命令补全取输入内容；失败/无内容返回空串（调用方提示）。
/// M120-7/M126-7：语义拖选文本——命令补全拖选复制输入内容；文件列表拖选
/// 复制条目完整路径（按行拼接）。纯文本区域不经过此函数。
pub(crate) fn mouse_drag_text(
    state: &AppState,
    mode: &InputMode,
    start: (u16, u16),
    end: (u16, u16),
    area: ratatui::layout::Rect,
) -> String {
    if let InputMode::Command {
        input,
        comp: Some(_),
        ..
    } = mode
    {
        return input.clone();
    }
    if !matches!(mode, InputMode::Normal) {
        return String::new();
    }
    let tab = state.active_tab();
    let [_, left, right, _] =
        crate::app::render::pane_layout(area, state.config.ui.layout(), tab.view_mode);
    let inside = |pane: ratatui::layout::Rect| {
        let col = start.0.min(end.0);
        let row_lo = start.1.min(end.1);
        let row_hi = start.1.max(end.1);
        col >= pane.x
            && col < pane.x + pane.width
            && row_hi >= pane.y
            && row_lo < pane.y + pane.height
    };
    if inside(left) || inside(right) {
        let mk = |col: u16, row: u16, right_pane: bool| {
            let ev = ratatui::crossterm::event::MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: col,
                row,
                modifiers: ratatui::crossterm::event::KeyModifiers::NONE,
            };
            if right_pane {
                crate::app::render::hit_right_index(state, &ev, area)
            } else {
                crate::app::render::hit_entry_index(state, &ev, area)
            }
        };
        let right_pane = inside(right) && !inside(left);
        let lo = mk(start.0, start.1.min(end.1), right_pane);
        let hi = mk(end.0, end.1.max(end.1), right_pane);
        if let (Some(lo), Some(hi)) = (lo, hi) {
            let (base, entries) = if right_pane {
                (tab.right.location.base_dir(), &tab.right.entries)
            } else {
                (tab.location.base_dir(), &tab.entries)
            };
            return (lo..=hi.min(entries.len().saturating_sub(1)))
                .filter_map(|i| {
                    entries
                        .get(i)
                        .map(|e| base.join(&e.name).to_string_lossy().into_owned())
                })
                .collect::<Vec<_>>()
                .join("\n");
        }
    }
    // 预览区（或其它区域）：当前预览/光标文件路径。
    tab.preview_target()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// UX-FIX-1219：鼠标坐标矩形命中（空矩形不命中）。
fn mouse_in_rect(rect: ratatui::layout::Rect, col: u16, row: u16) -> bool {
    rect.width > 0
        && rect.height > 0
        && col >= rect.x
        && col < rect.x.saturating_add(rect.width)
        && row >= rect.y
        && row < rect.y.saturating_add(rect.height)
}

/// UX-FIX-1219：普通 `:view` 查看器在鼠标事件中的几何（与 render 同源）。
fn viewer_mouse_rect(
    state: &AppState,
    area: ratatui::layout::Rect,
) -> Option<ratatui::layout::Rect> {
    let tab = state.active_tab();
    if !tab.view_mode || tab.viewer.is_none() {
        return None;
    }
    if tab.viewer.as_ref().is_some_and(|v| v.zoom) {
        return Some(crate::app::render::zoomed_preview_area(area));
    }
    let layout = state.config.ui.layout();
    let [_, left, right, _] = pane_layout(area, layout, true);
    let main_area = ratatui::layout::Rect {
        x: left.x,
        y: left.y,
        width: right.x.saturating_add(right.width).saturating_sub(left.x),
        height: left.height,
    };
    match layout {
        crate::config::LayoutMode::Single => Some(left),
        crate::config::LayoutMode::PreviewBottom => {
            crate::app::render::viewer_rect(main_area, layout, true).or(Some(main_area))
        }
        crate::config::LayoutMode::PreviewRight => Some(right),
        crate::config::LayoutMode::Dual => {
            if tab.focus == crate::tab::Focus::Right {
                Some(left)
            } else {
                Some(right)
            }
        }
    }
}

/// UX-FIX-1219：滚动普通查看器一行（按行数钳制）。
fn scroll_viewer_once(state: &mut AppState, up: bool) {
    let max_line = {
        let tab = state.active_tab();
        let Some(v) = tab.viewer.as_ref() else {
            return;
        };
        let lines = if v.hex {
            v.line_count
        } else if tab.preview_focus {
            state
                .preview_focus_lines()
                .map(|l| l.len())
                .filter(|&n| n > 0)
                .unwrap_or(v.line_count)
        } else {
            v.line_count
        };
        lines.saturating_sub(1)
    };
    if let Some(v) = state.active_tab_mut().viewer.as_mut() {
        v.scroll = if up {
            v.scroll.saturating_sub(1)
        } else {
            (v.scroll + 1).min(max_line)
        };
    }
}

/// RCLICK-UX：右键条目行 → 先聚焦命中栏与条目，再返回菜单锚点（指针坐标）。
/// 左右栏一致；`..` 行、空白区、预览区（查看器覆盖）不命中 → None（无菜单）。
pub(crate) fn right_click_context_menu(
    state: &mut AppState,
    mouse: &MouseEvent,
    area: ratatui::layout::Rect,
) -> Option<(u16, u16)> {
    if mouse.kind != MouseEventKind::Down(MouseButton::Right) {
        return None;
    }
    if let Some(idx) = crate::app::render::hit_entry_index(state, mouse, area) {
        let tab = state.active_tab_mut();
        tab.focus = crate::tab::Focus::Left;
        tab.on_parent_row = false;
        tab.cursor = idx;
        return Some((mouse.column, mouse.row));
    }
    if let Some(idx) = crate::app::render::hit_right_index(state, mouse, area) {
        let tab = state.active_tab_mut();
        tab.focus = crate::tab::Focus::Right;
        tab.right.on_parent_row = false;
        tab.right.cursor = idx;
        return Some((mouse.column, mouse.row));
    }
    None
}

/// 鼠标事件处理结果（FIX-SA1-1：LiveFind 跳转需交主循环退出搜索视图）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MouseOutcome {
    Continue,
    ExitLiveFind,
    /// SINGLE-SEARCH-1：单栏 :grep 再次单击已聚焦行 → 打开全宽预览并聚焦查看区。
    EnterLiveFindPreview,
    /// FIX-GREP-PERF-1：LiveFind（含后台扫描中）鼠标点击标签栏切标签。
    SwitchTab(usize),
    /// MSGLOG：日志视图滚轮滚动（行数增量，正负表示上/下）。
    ScrollMessages(i32),
}

pub(crate) fn handle_mouse(
    state: &mut AppState,
    mode: &InputMode,
    mouse: &MouseEvent,
    msg: &mut Option<String>,
    area: ratatui::layout::Rect,
) -> MouseOutcome {
    // REPLACE-3：:replace 流程只响应键盘（COMMAND-CONTRACT §10.4/§10.5）。
    if crate::app::replace::is_replace_mode(mode) {
        return MouseOutcome::Continue;
    }
    // SEARCH-UX-5：搜索结果面板只响应左键单击结果行——移动光标、预览跟随；
    // 点击对侧栏 / 预览区无操作，面板内也不启用拖选与右键菜单（右键菜单
    // 只在 Normal 打开，见 app::run 的分派）。
    if matches!(mode, InputMode::LiveFind { .. }) {
        // FIX-GREP-PERF-1：后台搜索中仍允许鼠标点击标签栏切标签。
        if mouse.kind == MouseEventKind::Down(MouseButton::Left)
            && mouse.row == 0
            && let Some(idx) = crate::app::render::tab_bar_hit_test(
                state,
                area.width,
                mouse.column.saturating_sub(area.x),
            )
        {
            return MouseOutcome::SwitchTab(idx + 1);
        }
        // UX-FIX-1219：滚轮按指针所在区域滚动——列表区移动结果光标、
        // 预览区滚动查看内容；指针不在可滚区域时回退焦点区域。
        if matches!(
            mouse.kind,
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown
        ) {
            let up = mouse.kind == MouseEventKind::ScrollUp;
            let normal = matches!(mode, InputMode::LiveFind { normal: true, .. });
            let focus_viewer = matches!(
                mode,
                InputMode::LiveFind {
                    focus_viewer: true,
                    ..
                }
            );
            let Some(lf) = state.live_find.as_ref() else {
                return MouseOutcome::Continue;
            };
            let layout = state.config.ui.layout();
            let single = layout == crate::config::LayoutMode::Single;
            let replace_viewer = crate::app::replace::viewer_in_live_find(state);
            let preview_active = if single {
                replace_viewer || (lf.preview_open && focus_viewer)
            } else {
                lf.preview_open || replace_viewer
            };
            let (list_rect, preview_rect) = crate::app::render::search_layout_areas(
                area,
                layout,
                state.active_tab().focus,
                false,
                preview_active,
            );
            let list_inner = crate::app::render::left_list_area(false, list_rect);
            let in_preview = mouse_in_rect(preview_rect, mouse.column, mouse.row);
            let in_list = mouse_in_rect(list_inner, mouse.column, mouse.row);
            let use_preview = if normal {
                if preview_active && in_preview {
                    true
                } else if in_list {
                    false
                } else {
                    focus_viewer
                }
            } else if focus_viewer {
                true
            } else {
                return MouseOutcome::Continue;
            };
            if use_preview {
                let max = lf.preview.line_count.saturating_sub(1);
                let lf = state.live_find.as_mut().expect("live_find checked");
                if up {
                    lf.preview.scroll = lf.preview.scroll.saturating_sub(1);
                } else {
                    lf.preview.scroll = (lf.preview.scroll + 1).min(max);
                }
            } else if normal {
                let len = lf.filtered.len();
                if len > 0 {
                    let lf = state.live_find.as_mut().expect("live_find checked");
                    lf.cursor = if up {
                        lf.cursor.saturating_sub(1)
                    } else {
                        (lf.cursor + 1).min(len - 1)
                    };
                    lf.sync_preview_to_selection();
                }
            }
            return MouseOutcome::Continue;
        }
        if mouse.kind != MouseEventKind::Down(MouseButton::Left) {
            return MouseOutcome::Continue;
        }
        let Some(lf) = state.live_find.as_ref() else {
            return MouseOutcome::Continue;
        };
        let focus = state.active_tab().focus;
        let cursor = lf.cursor;
        let layout = state.config.ui.layout();
        let single = layout == crate::config::LayoutMode::Single;
        let focus_viewer = matches!(
            mode,
            InputMode::LiveFind {
                focus_viewer: true,
                ..
            }
        );
        let replace_viewer = crate::app::replace::viewer_in_live_find(state);
        let preview_active = if single {
            replace_viewer || (lf.preview_open && focus_viewer)
        } else {
            lf.preview_open || replace_viewer
        };
        // FIX-GREP-PERF-1 + SINGLE-SEARCH-1：与 render_live_find 共用行映射
        // （grep 含文件层标题；单栏预览态列表零宽），点击位置不错位。
        if let Some(index) = crate::app::render::live_find_click_index_with(
            lf,
            area,
            layout,
            focus,
            preview_active,
            mouse.column,
            mouse.row,
        ) && index < lf.filtered.len()
        {
            if index == cursor && single && lf.mode == crate::search::SearchKind::Grep {
                // SINGLE-SEARCH-1：单栏 :grep 再次单击已聚焦行 → 全宽内容预览。
                let lf = state.live_find.as_mut().expect("live find checked above");
                lf.preview_open = true;
                lf.sync_preview_to_selection();
                *msg = Some("已打开全宽预览（w/Esc 返回列表）".to_owned());
                return MouseOutcome::EnterLiveFindPreview;
            }
            if index == cursor {
                // FIND-MOUSE：已聚焦行再次单击（含双击第二击）→ 跳转（同 l/Enter）。
                // 先取路径（lf 不可变借用），再调 jump_to（&mut state）。
                let path = state.live_find.as_ref().and_then(|lf| {
                    lf.filtered
                        .get(index)
                        .and_then(|&i| lf.all.get(i))
                        .map(|it| it.path.clone())
                });
                if let Some(path) = path {
                    let entry = crate::frecency::ScoredEntry {
                        path: path.to_string_lossy().replace('\\', "/"),
                        topic: "file".to_owned(),
                        keyword: String::new(),
                        score: 0.0,
                        grade: crate::frecency::Grade::None,
                        last_visit: 0,
                    };
                    *msg = Some(match crate::app::exec::jump_to(state, &entry) {
                        Ok(m) => m,
                        Err(e) => e,
                    });
                }
                // FIX-SA1-1：与键盘 l/Enter 同源——跳转后退出 LiveFind 回 S0。
                return MouseOutcome::ExitLiveFind;
            } else {
                // 单击高亮（移光标 + 预览跟随）。
                let lf = state.live_find.as_mut().expect("live find checked above");
                lf.cursor = index;
                lf.sync_preview_to_selection();
                *msg = None;
            }
        }
        return MouseOutcome::Continue;
    }
    // M126：拖选——纯文本区域选区高亮+复制所见文本；语义区域保持原复制语义。
    match mouse.kind {
        MouseEventKind::Drag(MouseButton::Left) => {
            let start = *state.mouse_drag.get_or_insert((mouse.column, mouse.row));
            if let Some(clip) = mouse_text_selection_clip(state, mode, start, area) {
                let sel = crate::app::selection::TextSelection {
                    start,
                    end: (mouse.column, mouse.row),
                    clip: Some(clip),
                };
                if sel.exceeds_cell_threshold() {
                    state.text_selection = Some(sel);
                }
            }
            return MouseOutcome::Continue;
        }
        MouseEventKind::Up(MouseButton::Left) => {
            let sel = state.text_selection.take();
            if let Some((start_col, start_row)) = state.mouse_drag.take() {
                let moved = (start_col, start_row) != (mouse.column, mouse.row);
                let text_mode =
                    mouse_text_selection_clip(state, mode, (start_col, start_row), area).is_some();
                if let Some(sel) = sel.filter(|s| s.exceeds_cell_threshold()) {
                    let text = state
                        .screen_buf
                        .as_ref()
                        .map(|buf| crate::app::selection::extract_text(buf, sel))
                        .unwrap_or_default();
                    if !text.is_empty() {
                        if crate::app::exec::copy_to_clipboard(&text) {
                            *msg = None;
                        } else {
                            *msg = Some("复制失败：剪贴板不可用".to_owned());
                        }
                    } else {
                        // M126-7：纯文本区域无可见文本可复制。
                        *msg = Some("无可复制内容".to_owned());
                    }
                } else if !text_mode && moved {
                    // 语义区域：保持 M120-7 路径/命令复制语义。
                    let text = mouse_drag_text(
                        state,
                        mode,
                        (start_col, start_row),
                        (mouse.column, mouse.row),
                        area,
                    );
                    if !text.is_empty() {
                        crate::app::exec::copy_to_clipboard(&text);
                        *msg = None;
                    }
                }
                // 纯文本区域下阈值内释放（单击）：不复制，不打扰。
            }
            return MouseOutcome::Continue;
        }
        MouseEventKind::Down(MouseButton::Left) => {
            // 新按下时清除旧选区，并记录拖选起点（按下位置比首个 Drag 更准）。
            state.text_selection = None;
            state.mouse_drag = Some((mouse.column, mouse.row));
        }
        _ => {
            state.text_selection = None;
        }
    }
    if matches!(mode, InputMode::MessagesView { .. }) {
        // MSGLOG：滚轮滚动日志正文（拖选复制已由上面的通用文本选区处理）。
        return match mouse.kind {
            MouseEventKind::ScrollUp => MouseOutcome::ScrollMessages(-3),
            MouseEventKind::ScrollDown => MouseOutcome::ScrollMessages(3),
            _ => MouseOutcome::Continue,
        };
    }
    if !matches!(mode, InputMode::Normal) {
        return MouseOutcome::Continue; // Command/Search 等输入模式忽略鼠标（SPEC M15 SIMPLIFIED）。
    }
    if state.active_tab().pane_frecency.is_some() {
        if matches!(
            mouse.kind,
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown
        ) {
            let up = mouse.kind == MouseEventKind::ScrollUp;
            let pane = state
                .active_tab()
                .pane_frecency
                .as_ref()
                .expect("frecency pane checked");
            let visible = crate::app::exec::filter_frecency_pane(pane);
            let layout = state.config.ui.layout();
            let single = layout == crate::config::LayoutMode::Single;
            let replace_viewer = crate::app::replace::viewer_in_frecency(state);
            let preview_active = if single {
                replace_viewer || (pane.preview_open && pane.preview_focus)
            } else {
                state.config.preview.frecency_preview || pane.preview_open || replace_viewer
            };
            let preview_visible = preview_active && !visible.is_empty();
            let fixed_side = state.config.preview.fixed_side;
            let (frec_area, base_preview) = crate::app::render::search_layout_areas(
                area,
                layout,
                state.active_tab().focus,
                fixed_side,
                preview_active,
            );
            let preview_area = if !single && pane.preview_zoom {
                crate::app::render::zoomed_preview_area(area)
            } else {
                base_preview
            };
            let list_inner = crate::app::render::left_list_area(false, frec_area);
            let in_preview = mouse_in_rect(preview_area, mouse.column, mouse.row);
            let in_list = mouse_in_rect(list_inner, mouse.column, mouse.row);
            let use_preview = if preview_visible && in_preview {
                true
            } else if in_list {
                false
            } else {
                pane.preview_focus && preview_visible
            };
            if use_preview {
                let max = frecency_preview_line_count(state).saturating_sub(1);
                if let Some(pane) = state.active_tab_mut().pane_frecency.as_mut() {
                    pane.preview_scroll = if up {
                        pane.preview_scroll.saturating_sub(1)
                    } else {
                        (pane.preview_scroll + 1).min(max)
                    };
                }
            } else if !visible.is_empty() {
                let old_last = pane.preview_last_path.clone();
                let new_cursor = if up {
                    pane.cursor.min(visible.len() - 1).saturating_sub(1)
                } else {
                    (pane.cursor + 1).min(visible.len() - 1)
                };
                let new_path = visible.get(new_cursor).map(|e| e.path.clone());
                if let Some(pane) = state.active_tab_mut().pane_frecency.as_mut() {
                    pane.cursor = new_cursor;
                    if old_last.as_deref() != new_path.as_deref() {
                        pane.preview_scroll = 0;
                        pane.preview_query = None;
                        pane.preview_match = 0;
                        pane.preview_visual = None;
                        pane.preview_y_pending = false;
                        pane.g_pending = None;
                        pane.z_pending = false;
                        pane.preview_last_path = new_path;
                    }
                }
            }
            return MouseOutcome::Continue;
        }
        if mouse.kind == MouseEventKind::Down(MouseButton::Left) {
            let (focus, cursor) = {
                let tab = state.active_tab();
                (
                    tab.focus,
                    tab.pane_frecency
                        .as_ref()
                        .map(|pane| pane.cursor)
                        .unwrap_or(0),
                )
            };
            let layout = state.config.ui.layout();
            let single = layout == crate::config::LayoutMode::Single;
            let replace_viewer = crate::app::replace::viewer_in_frecency(state);
            let preview_active = if single {
                replace_viewer
                    || state
                        .active_tab()
                        .pane_frecency
                        .as_ref()
                        .is_some_and(|p| p.preview_open && p.preview_focus)
            } else {
                false
            };
            if let Some(index) = crate::app::render::frecency_click_index_with(
                area,
                layout,
                focus,
                state.config.preview.fixed_side,
                preview_active,
                cursor,
                mouse.column,
                mouse.row,
            ) && let Some(entry) = state
                .active_tab()
                .pane_frecency
                .as_ref()
                .and_then(|pane| filter_frecency_pane(pane).get(index).cloned())
            {
                if index == cursor {
                    // SEARCH-ALIGN-1：已聚焦行再次单击（含双击第二击）→ 跳转。
                    close_frecency_pane(state);
                    match jump_to(state, &entry) {
                        Ok(text) => *msg = Some(text),
                        Err(error) => *msg = Some(error),
                    }
                } else {
                    // 单击未聚焦行仅高亮选中并同步预览。
                    let old_last = state
                        .active_tab()
                        .pane_frecency
                        .as_ref()
                        .and_then(|p| p.preview_last_path.clone());
                    let new_path = Some(entry.path.clone());
                    if let Some(pane) = state.active_tab_mut().pane_frecency.as_mut() {
                        pane.cursor = index;
                        if old_last.as_deref() != new_path.as_deref() {
                            pane.preview_scroll = 0;
                            pane.preview_query = None;
                            pane.preview_match = 0;
                            pane.preview_visual = None;
                            pane.preview_y_pending = false;
                            pane.g_pending = None;
                            pane.z_pending = false;
                            pane.preview_last_path = new_path;
                        }
                    }
                    *msg = None;
                }
            }
        }
        return MouseOutcome::Continue;
    }
    // 列表几何：与 render 同源（M21-F1）——M39-6 布局感知（Single 右零宽、
    // PreviewBottom 上半双栏；查看器覆盖 pane 的命中在 hit_*_index 守卫）。
    // 左 pane `..` 行占内区首行（FEAT-2，有父行时条目从第 2 行开始），
    // 右 pane `..` 行使用与左 pane 相同的命中与滚动几何。
    let [tab_bar, left, right, _] =
        pane_layout(area, state.config.ui.layout(), state.active_tab().view_mode);
    // M45-1b：标签栏鼠标点击切换 tab（此前明确不响应）。命中标签栏行且
    // 落在某可见标签文本区间 → goto_tab(idx+1)，不触发列表点击/打开。
    if mouse.kind == MouseEventKind::Down(MouseButton::Left)
        && mouse.row >= tab_bar.y
        && mouse.row < tab_bar.y + tab_bar.height
    {
        if let Some(idx) = crate::app::render::tab_bar_hit_test(
            state,
            tab_bar.width,
            mouse.column.saturating_sub(tab_bar.x),
        ) {
            state.goto_tab(idx + 1);
        }
        return MouseOutcome::Continue;
    }
    let borders = state.config.ui.pane_borders;
    let left_inner = left_list_area(borders, left);
    let right_inner = left_list_area(borders, right);
    let in_left = mouse.column >= left_inner.x
        && mouse.column < left_inner.x + left_inner.width
        && mouse.row >= left_inner.y
        && mouse.row < left_inner.y + left_inner.height;
    let in_right = mouse.column >= right_inner.x
        && mouse.column < right_inner.x + right_inner.width
        && mouse.row >= right_inner.y
        && mouse.row < right_inner.y + right_inner.height;
    // FIX-11：覆盖判定参数只取一次，四个分支共用闭包，避免新增分支漏加守卫。
    let covered = {
        let layout = state.config.ui.layout();
        let viewing = state.active_tab().view_mode;
        let focus = state.active_tab().focus;
        move |pane: crate::tab::Focus| {
            crate::app::render::pane_covered_by_viewer(layout, viewing, focus, pane)
        }
    };
    // UX-FIX-1219：滚轮按指针区域——预览区滚预览、左/右列表各滚所在栏
    // 光标（不论焦点）；不在可滚区域时回退焦点区域（预览优先，否则焦点栏）。
    if matches!(
        mouse.kind,
        MouseEventKind::ScrollUp | MouseEventKind::ScrollDown
    ) {
        let up = mouse.kind == MouseEventKind::ScrollUp;
        let delta = if up { -1 } else { 1 };
        if let Some(viewer) = viewer_mouse_rect(state, area)
            && mouse_in_rect(viewer, mouse.column, mouse.row)
        {
            scroll_viewer_once(state, up);
            return MouseOutcome::Continue;
        }
        if in_left {
            state.active_tab_mut().move_cursor(delta);
            return MouseOutcome::Continue;
        }
        if in_right {
            state.active_tab_mut().right.move_cursor(delta);
            return MouseOutcome::Continue;
        }
        let focus = state.active_tab().focus;
        let preview_focus = state.active_tab().preview_focus
            && state.active_tab().view_mode
            && state.active_tab().viewer.is_some();
        if preview_focus {
            scroll_viewer_once(state, up);
        } else if focus == crate::tab::Focus::Right {
            state.active_tab_mut().right.move_cursor(delta);
        } else {
            state.active_tab_mut().move_cursor(delta);
        }
        return MouseOutcome::Continue;
    }
    match mouse.kind {
        // M41-3：滚轮作用于焦点 pane（左右内区均可发起）。
        MouseEventKind::ScrollUp if in_left || in_right => {
            if state.active_tab().focus == crate::tab::Focus::Right {
                state.active_tab_mut().right.move_cursor(-1);
            } else {
                state.active_tab_mut().move_cursor(-1);
            }
        }
        MouseEventKind::ScrollDown if in_left || in_right => {
            if state.active_tab().focus == crate::tab::Focus::Right {
                state.active_tab_mut().right.move_cursor(1);
            } else {
                state.active_tab_mut().move_cursor(1);
            }
        }
        MouseEventKind::Down(MouseButton::Left) if in_left => {
            let has_parent = state.active_tab().has_parent_row();
            let on_parent = has_parent && mouse.row == left_inner.y;
            if on_parent {
                // 查看器覆盖的 pane（`:view` 对侧预览）不渲染 `..` 行——
                // 该行位置属于预览文本，按拖选语义处理，不聚焦/不导航。
                if !covered(crate::tab::Focus::Left) {
                    let focused = {
                        let tab = state.active_tab();
                        tab.focus == crate::tab::Focus::Left && tab.on_parent_row
                    };
                    {
                        let tab = state.active_tab_mut();
                        tab.focus = crate::tab::Focus::Left;
                        if !focused {
                            // 单击聚焦 `..` 行。
                            tab.on_parent_row = true;
                        }
                    }
                    if focused {
                        // 已聚焦 `..` 行再次单击（含双击第二击）→ 返回上级。
                        open_selected(state, msg);
                    }
                }
            } else {
                let Some(idx) = hit_entry_index(state, mouse, area) else {
                    // 空白区（列表下方无条目）：仅聚焦该 pane，不打开高亮条目。
                    // 但查看器覆盖的 pane（`:view` 对侧预览）整栏都是预览文本——
                    // 点击属于拖选语义（M126），不得改焦点；改焦点会把
                    // `mouse_text_selection_clip` 的 preview 判定打翻，
                    // 导致拖选预览文本时选区失效、复制退化为路径。
                    if !covered(crate::tab::Focus::Left) {
                        state.active_tab_mut().focus = crate::tab::Focus::Left;
                    }
                    return MouseOutcome::Continue;
                };
                let was_focused_row = {
                    let tab = state.active_tab();
                    tab.focus == crate::tab::Focus::Left && !tab.on_parent_row && idx == tab.cursor
                };
                {
                    let tab = state.active_tab_mut();
                    tab.focus = crate::tab::Focus::Left;
                    tab.on_parent_row = false;
                    if !was_focused_row {
                        // 单击切焦点 + 移光标，不打开。
                        tab.cursor = idx;
                    }
                }
                if was_focused_row {
                    // 已聚焦行再次单击（含双击第二击）→ 打开。
                    open_selected(state, msg);
                }
            }
        }
        MouseEventKind::Down(MouseButton::Left) if in_right => {
            // 右 pane（M41-3）：单击切焦点 + 移光标；已聚焦行再击 = 进入
            // 目录（M14-1 语义，文件 no-op）。
            let right_inner = left_list_area(
                state.config.ui.pane_borders,
                pane_layout(area, state.config.ui.layout(), state.active_tab().view_mode)[2],
            );
            let on_parent = state.active_tab().right.has_parent_row() && mouse.row == right_inner.y;
            if on_parent {
                // 查看器覆盖的 pane（`:view` 对侧预览）不渲染 `..` 行——
                // 该行位置属于预览文本，按拖选语义处理，不聚焦/不导航。
                if !covered(crate::tab::Focus::Right) {
                    let focused = state.active_tab().focus == crate::tab::Focus::Right
                        && state.active_tab().right.on_parent_row;
                    {
                        let tab = state.active_tab_mut();
                        tab.focus = crate::tab::Focus::Right;
                        tab.right.on_parent_row = true;
                    }
                    if focused {
                        let cfg = state.config.clone();
                        if let Err(e) = state.active_tab_mut().right.return_parent(cfg) {
                            *msg = Some(format!("返回失败: {e}"));
                        }
                    }
                }
                return MouseOutcome::Continue;
            }
            let Some(idx) = hit_right_index(state, mouse, area) else {
                // 空白区（列表下方无条目）：仅聚焦该 pane，不打开高亮条目。
                // 查看器覆盖的 pane（`:view` 对侧预览）整栏都是预览文本——
                // 点击属于拖选语义（M126），不得改焦点（同左 pane 分支）。
                if !covered(crate::tab::Focus::Right) {
                    state.active_tab_mut().focus = crate::tab::Focus::Right;
                }
                return MouseOutcome::Continue;
            };
            let was_focused_row = {
                let tab = state.active_tab();
                tab.focus == crate::tab::Focus::Right && idx == tab.right.cursor
            };
            if was_focused_row {
                // M48-3：文件再击打开也走共享 opener；目录仍走右 pane 导航。
                let is_file = state
                    .active_tab()
                    .right
                    .entries
                    .get(idx)
                    .is_some_and(|i| !i.is_dir);
                if is_file {
                    state.active_tab_mut().focus = crate::tab::Focus::Right;
                    open_selected(state, msg);
                } else {
                    let cfg = state.config.clone();
                    {
                        let tab = state.active_tab_mut();
                        tab.focus = crate::tab::Focus::Right;
                        if let Err(e) = tab.right.enter_selected(cfg) {
                            *msg = Some(format!("进入失败: {e}"));
                        }
                    }
                    let tab_id = state.active;
                    record_live_visit(state, tab_id, 'R');
                }
            } else {
                let tab = state.active_tab_mut();
                tab.focus = crate::tab::Focus::Right;
                tab.right.on_parent_row = false;
                tab.right.cursor = idx;
            }
        }
        _ => {}
    }
    MouseOutcome::Continue
}

/// M21-E8：跳转选择器按键结果。
pub(crate) enum JumpKey {
    Continue,
    Select,
    Close,
}

/// M21-E8：选择器按键处理（可测抽取；run 循环消费 Select/Close）。
/// 搜索态：输入即搜（Char 入筛选），方向键移动，Esc→Normal；
/// Normal 态：j/k/gg/G 移动、l/Enter 选定、可打印字符回搜索态、Esc 关闭。
pub(crate) fn jump_key(
    normal: &mut bool,
    g_pending: &mut Option<usize>,
    input: &mut String,
    cursor: &mut usize,
    visible_len: usize,
    key: &KeyEvent,
) -> JumpKey {
    if key.kind != KeyEventKind::Press {
        return JumpKey::Continue;
    }
    let bottom = visible_len.saturating_sub(1);
    match key.code {
        KeyCode::Esc => {
            if *normal {
                JumpKey::Close
            } else {
                *normal = true;
                input.clear();
                *g_pending = None;
                *cursor = (*cursor).min(bottom);
                JumpKey::Continue
            }
        }
        KeyCode::Enter => JumpKey::Select,
        KeyCode::Char('l') if *normal => JumpKey::Select,
        KeyCode::Down => {
            *cursor = (*cursor).saturating_add(1).min(bottom);
            JumpKey::Continue
        }
        KeyCode::Up => {
            *cursor = (*cursor).saturating_sub(1);
            JumpKey::Continue
        }
        KeyCode::Char('j') if *normal => {
            *cursor = (*cursor).saturating_add(1).min(bottom);
            JumpKey::Continue
        }
        KeyCode::Char('k') if *normal => {
            *cursor = (*cursor).saturating_sub(1);
            JumpKey::Continue
        }
        KeyCode::Char('g') if *normal => {
            // gg 顶：'g' 待决，第二键 'g' 落顶（单按不动作）。
            if g_pending.is_some() {
                *g_pending = None;
                *cursor = 0;
            } else {
                *g_pending = Some(1);
            }
            JumpKey::Continue
        }
        KeyCode::Char('G') if *normal => {
            *cursor = bottom;
            *g_pending = None;
            JumpKey::Continue
        }
        KeyCode::Backspace if !*normal => {
            input.pop();
            *cursor = 0;
            JumpKey::Continue
        }
        KeyCode::Char(c) => {
            if *normal {
                // 可打印字符回搜索态（携带该字符重新筛选）。
                *normal = false;
                input.clear();
                input.push(c);
            } else {
                input.push(c);
            }
            *cursor = 0;
            *g_pending = None;
            JumpKey::Continue
        }
        _ => JumpKey::Continue,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn seq_timeout_deadline_and_expiry() {
        // AUDIT-6：多键序列可配置超时——纯函数层验证。超时后 run 循环
        // 清空 seq（不吞后续按键）；seq 清空 → 无截止。
        let now = std::time::Instant::now();
        // 无待决 → 预算 100（空转粒度）、不超时。
        assert_eq!(seq_poll_plan(None, now), (100, false));
        // 新待决（g）→ 截止 = now + timeout。
        let d1 = seq_deadline_after(1, 0, None, now, 500);
        assert_eq!(d1, Some(now + Duration::from_millis(500)));
        // 同一段待决（长度不变）→ 保持截止（不每帧顺延，否则永不超时）。
        assert_eq!(seq_deadline_after(1, 1, d1, now, 500), d1);
        // 前缀推进（g → gg）→ 重置截止。
        let later = now + Duration::from_millis(100);
        assert_eq!(
            seq_deadline_after(2, 1, d1, later, 500),
            Some(later + Duration::from_millis(500))
        );
        // 未到期 → 预算收缩（499ms 余量 → 预算封顶 100）。
        assert_eq!(
            seq_poll_plan(d1, now + Duration::from_millis(1)),
            (100, false)
        );
        // 到期 → (0, true)（调用方清空 seq，后续按键不被吞）。
        assert_eq!(
            seq_poll_plan(d1, now + Duration::from_millis(500)),
            (0, true)
        );
        // seq 清空 → 无截止。
        assert_eq!(seq_deadline_after(0, 0, d1, now, 500), None);
    }
}
