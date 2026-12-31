//! REMOTE-CONTRACT：远端列表（`:remote` 配置管理视图）的状态、过滤与排序。
//! 纯状态/纯函数，便于 TestBackend 与确定性单测覆盖。

use crate::remote::config::{RemoteListItem, RemoteSource};
use crate::state::AppState;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use std::collections::BTreeSet;

/// 远端列表搜索状态（对齐 SEARCH-CONTRACT S1/S2 与 FIND-UNIFY）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum RemoteSearchState {
    #[default]
    Off,
    Input {
        query: String,
    },
    Normal {
        query: String,
    },
    FilterInput {
        query: String,
    },
    Filtered {
        query: String,
    },
}

impl RemoteSearchState {
    pub(crate) fn is_input(&self) -> bool {
        matches!(self, Self::Input { .. } | Self::FilterInput { .. })
    }

    pub(crate) fn is_search(&self) -> bool {
        matches!(self, Self::Input { .. } | Self::Normal { .. })
    }

    /// 当前 `/` 搜索 query（incsearch，不缩减列表）。
    pub(crate) fn query(&self) -> Option<&str> {
        match self {
            Self::Off => None,
            Self::Input { query } | Self::Normal { query } => Some(query),
            Self::FilterInput { .. } | Self::Filtered { .. } => None,
        }
    }

    /// 当前 `=` 模式过滤 query（缩减列表）。
    pub(crate) fn filter_query(&self) -> Option<&str> {
        match self {
            Self::FilterInput { query } | Self::Filtered { query } => Some(query),
            _ => None,
        }
    }
}

/// REMOTE-CONTRACT §3.1：排序字段（小写升序、大写降序）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RemoteSortField {
    Name,
    Ip,
    Port,
    Source,
}

impl RemoteSortField {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Ip => "ip",
            Self::Port => "port",
            Self::Source => "source",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RemoteSortSpec {
    pub field: RemoteSortField,
    pub desc: bool,
}

impl Default for RemoteSortSpec {
    fn default() -> Self {
        Self {
            field: RemoteSortField::Name,
            desc: false,
        }
    }
}

impl RemoteSortSpec {
    pub(crate) fn indicator(self) -> String {
        format!(
            "{}{}",
            self.field.label(),
            if self.desc { '↓' } else { '↑' }
        )
    }
}

/// 排序弹窗字段表（与 `SORT_FIELDS` / `DOCKER_SORT_FIELDS` 同源）。
pub(crate) const REMOTE_SORT_FIELDS: [(KeyCode, KeyCode, &str, RemoteSortField); 4] = [
    (
        KeyCode::Char('n'),
        KeyCode::Char('N'),
        "(n)ame",
        RemoteSortField::Name,
    ),
    (
        KeyCode::Char('i'),
        KeyCode::Char('I'),
        "(i)p",
        RemoteSortField::Ip,
    ),
    (
        KeyCode::Char('p'),
        KeyCode::Char('P'),
        "(p)ort",
        RemoteSortField::Port,
    ),
    (
        KeyCode::Char('s'),
        KeyCode::Char('S'),
        "(s)ource",
        RemoteSortField::Source,
    ),
];

/// 按排序规格排序条目；平手依次按来源优先级、名称、IP 稳定排序（契约 §3.1）。
pub(crate) fn sort_remote_items(items: &mut [RemoteListItem], spec: RemoteSortSpec) {
    items.sort_by(|a, b| {
        let ord = match spec.field {
            RemoteSortField::Name => a
                .display_name()
                .to_lowercase()
                .cmp(&b.display_name().to_lowercase()),
            RemoteSortField::Ip => a.host.to_lowercase().cmp(&b.host.to_lowercase()),
            RemoteSortField::Port => a.effective_port().cmp(&b.effective_port()),
            RemoteSortField::Source => a.source.rank().cmp(&b.source.rank()),
        };
        let base = ord.then_with(|| a.source.rank().cmp(&b.source.rank()));
        let base = base.then_with(|| {
            a.display_name()
                .to_lowercase()
                .cmp(&b.display_name().to_lowercase())
        });
        let base = base.then_with(|| a.host.to_lowercase().cmp(&b.host.to_lowercase()));
        if spec.desc { base.reverse() } else { base }
    });
}

/// 排序弹窗按键结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RemoteSortOutcome {
    None,
    Close,
    Apply(RemoteSortSpec),
}

pub(crate) fn handle_remote_sort_dialog_key(
    key: KeyEvent,
    cursor: &mut usize,
    desc: &mut bool,
) -> RemoteSortOutcome {
    if let Some((_, hi, _, field)) = REMOTE_SORT_FIELDS
        .iter()
        .find(|(lo, hi, _, _)| key.code == *lo || key.code == *hi)
    {
        return RemoteSortOutcome::Apply(RemoteSortSpec {
            field: *field,
            desc: key.code == *hi,
        });
    }
    match key.code {
        KeyCode::Esc => RemoteSortOutcome::Close,
        KeyCode::Down | KeyCode::Char('j') => {
            *cursor = (*cursor + 1).min(REMOTE_SORT_FIELDS.len() - 1);
            RemoteSortOutcome::None
        }
        KeyCode::Up | KeyCode::Char('k') => {
            *cursor = cursor.saturating_sub(1);
            RemoteSortOutcome::None
        }
        KeyCode::Char(' ') => {
            *desc = !*desc;
            RemoteSortOutcome::None
        }
        KeyCode::Enter => RemoteSortOutcome::Apply(RemoteSortSpec {
            field: REMOTE_SORT_FIELDS[*cursor].3,
            desc: *desc,
        }),
        _ => RemoteSortOutcome::None,
    }
}

/// REMOTE-CONTRACT §6.1：`yy` 内部配置快照缓冲（会话内跨 tab，不持久化）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RemoteYankBuffer {
    pub items: Vec<RemoteListItem>,
    /// 缓冲中出现的持久来源集合（不含 `temp`），供 `p` 预选保存目标。
    pub sources: BTreeSet<RemoteSource>,
}

impl RemoteYankBuffer {
    pub fn from_items(items: Vec<RemoteListItem>) -> Self {
        let sources = items
            .iter()
            .map(|i| i.source)
            .filter(|s| s.is_persistent())
            .collect();
        Self { items, sources }
    }
}

/// REMOTE-CONTRACT §5.5：对侧只读配置详情查看区状态（复用 `PreviewNav`）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RemotePreviewState {
    pub open: bool,
    pub focused: bool,
    pub scroll: usize,
    pub query: Option<String>,
    pub match_index: usize,
    pub visual: Option<usize>,
    pub y_pending: bool,
    pub g_pending: Option<usize>,
    pub z_pending: bool,
    pub zoom: bool,
    pub goto_line: Option<String>,
}

/// REMOTE-CONTRACT §4：远端列表状态。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RemoteListState {
    pub cursor: usize,
    pub items: Vec<RemoteListItem>,
    pub scroll: usize,
    pub search: RemoteSearchState,
    pub sort: RemoteSortSpec,
    pub count: Option<usize>,
    pub g_pending: bool,
    /// Visual 锚点（visible index 坐标）。
    pub visual: Option<usize>,
    /// `t` / `J` / `K` 标记（按条目名称）。
    pub tags: BTreeSet<String>,
    /// `y` 两键前缀。
    pub y_pending: bool,
    /// `d` 两键前缀（`dd` 单项删除）。
    pub d_pending: bool,
    /// 当前 `/` 搜索匹配序号（visible 下标集合中的位置）。
    pub search_match_index: usize,
    pub preview: RemotePreviewState,
}

impl RemoteListState {
    pub(crate) fn new(mut items: Vec<RemoteListItem>) -> Self {
        sort_remote_items(&mut items, RemoteSortSpec::default());
        Self {
            items,
            sort: RemoteSortSpec::default(),
            ..Self::default()
        }
    }

    /// `/` 搜索与 `=` 过滤的共同查找范围：仅条目上可见的 名称 + 来源 + IP。
    pub(crate) fn visible_fields(it: &RemoteListItem) -> [&str; 3] {
        [it.display_name(), it.source.label(), &it.host]
    }

    /// `=` 模式过滤才缩减列表；`/` 搜索仅高亮，不缩减（对齐目录列表）。
    pub(crate) fn visible_indices(&self) -> Vec<usize> {
        let q = self
            .search
            .filter_query()
            .map(str::trim)
            .filter(|q| !q.is_empty());
        let Some(q) = q else {
            return (0..self.items.len()).collect();
        };
        self.items
            .iter()
            .enumerate()
            .filter(|(_, it)| {
                Self::visible_fields(it)
                    .iter()
                    .any(|field| crate::tab::filter_matches(q, field))
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// `/` 搜索按 smart-case 子串匹配可见列（与 `=` 同源范围）。
    pub(crate) fn query_matches_item(q: &str, it: &RemoteListItem) -> bool {
        let q = q.to_lowercase();
        Self::visible_fields(it)
            .iter()
            .any(|field| field.to_lowercase().contains(&q))
    }

    /// `/` 搜索在可见列表中的匹配位置（visible 下标）。
    pub(crate) fn search_matches(&self) -> Vec<usize> {
        let Some(q) = self.search.query().map(str::trim).filter(|q| !q.is_empty()) else {
            return Vec::new();
        };
        let visible = self.visible_indices();
        visible
            .iter()
            .enumerate()
            .filter(|&(_, idx)| {
                self.items
                    .get(*idx)
                    .is_some_and(|it| Self::query_matches_item(q, it))
            })
            .map(|(pos, _)| pos)
            .collect()
    }

    pub(crate) fn search_status(&self) -> (usize, usize) {
        if self.search.filter_query().is_some() {
            let total = self.visible_indices().len();
            return if total == 0 {
                (0, 0)
            } else {
                (self.cursor.saturating_add(1).min(total), total)
            };
        }
        if self.search.query().is_some() {
            let matches = self.search_matches();
            let total = matches.len();
            return if total == 0 {
                (0, 0)
            } else {
                (self.search_match_index.saturating_add(1).min(total), total)
            };
        }
        (0, 0)
    }

    /// 当前光标是否处于 `/` 搜索的当前匹配（两级高亮 `cur_search`）。
    pub(crate) fn current_match_pos(&self) -> Option<usize> {
        let matches = self.search_matches();
        matches.get(self.search_match_index).copied()
    }

    pub(crate) fn selected(&self) -> Option<&RemoteListItem> {
        self.visible_indices()
            .get(self.cursor)
            .and_then(|&idx| self.items.get(idx))
    }

    pub(crate) fn clamp_cursor(&mut self) {
        let total = self.visible_indices().len();
        if total == 0 {
            self.cursor = 0;
            self.scroll = 0;
        } else {
            self.cursor = self.cursor.min(total - 1);
        }
    }

    pub(crate) fn apply_sort(&mut self, spec: RemoteSortSpec) {
        let selected_name = self.selected().map(|it| it.display_name().to_owned());
        self.sort = spec;
        sort_remote_items(&mut self.items, spec);
        if let Some(name) = selected_name
            && let Some(pos) = self
                .visible_indices()
                .iter()
                .position(|&idx| self.items[idx].display_name() == name)
        {
            self.cursor = pos;
        }
        self.clamp_cursor();
    }

    /// Visual 锚点到光标的可见下标范围。
    pub(crate) fn visual_range(&self) -> Option<(usize, usize)> {
        self.visual
            .map(|anchor| (anchor.min(self.cursor), anchor.max(self.cursor)))
    }

    /// Visual ∪ tags 选集（去重，Visual 在前，对齐 LIST-CONTRACT SELECT-UNION）。
    pub(crate) fn selected_indices(&self, count: usize) -> Vec<usize> {
        let visible = self.visible_indices();
        let mut out: Vec<usize> = Vec::new();
        if let Some((lo, hi)) = self.visual_range() {
            for &pos in visible.iter().take(hi.saturating_add(1)).skip(lo) {
                if !out.contains(&pos) {
                    out.push(pos);
                }
            }
        }
        let tagged: Vec<usize> = visible
            .iter()
            .copied()
            .filter(|&idx| {
                self.items
                    .get(idx)
                    .is_some_and(|it| self.tags.contains(&it.name))
            })
            .collect();
        for pos in tagged {
            if !out.contains(&pos) {
                out.push(pos);
            }
        }
        if out.is_empty() && count > 0 && !visible.is_empty() {
            out.extend(visible.iter().copied().skip(self.cursor).take(count));
        }
        out
    }

    pub(crate) fn selected_items(&self, count: usize) -> Vec<RemoteListItem> {
        let visible = self.visible_indices();
        self.selected_indices(count)
            .into_iter()
            .filter_map(|pos| {
                visible
                    .get(pos)
                    .and_then(|&idx| self.items.get(idx))
                    .cloned()
            })
            .collect()
    }

    pub(crate) fn clear_selection(&mut self) {
        self.visual = None;
        self.tags.clear();
    }

    /// Visual ∪ tags 并集去重后的选中数（与 `selected_indices(0)` 同源）。
    pub(crate) fn selection_count(&self) -> usize {
        self.selected_indices(0).len()
    }

    /// 只读配置详情文本行（契约 §5.5）。
    pub(crate) fn detail_lines(item: &RemoteListItem) -> Vec<String> {
        vec![
            format!("name: {}", item.display_name()),
            format!("source: {}", item.source.label()),
            format!("ip: {}", item.host),
            format!(
                "port: {}",
                item.entry
                    .port
                    .map_or_else(|| "—".to_owned(), |p| p.to_string())
            ),
            format!("user: {}", item.user.as_deref().unwrap_or("—")),
            format!(
                "key: {}",
                item.entry
                    .key
                    .as_ref()
                    .map_or_else(|| "—".to_owned(), |p| p.display().to_string())
            ),
            format!(
                "root: {}",
                item.entry
                    .root
                    .as_ref()
                    .map_or_else(|| "—".to_owned(), |p| p.display().to_string())
            ),
            format!(
                "protocol: {}",
                item.entry.protocol.as_deref().unwrap_or("sftp")
            ),
            format!(
                "strict_host_key: {}",
                item.entry.strict_host_key.as_deref().unwrap_or("—")
            ),
            format!(
                "proxy_jump: {}",
                item.entry.proxy_jump.as_deref().unwrap_or("—")
            ),
        ]
    }

    /// REMOTE-CONTRACT §6.2：按条目 protocol 生成完整链接。
    pub(crate) fn url_for_item(item: &RemoteListItem) -> Result<String, String> {
        match item.entry.protocol.as_deref() {
            Some(crate::remote::adb::PROTOCOL_ADB) => return Ok(format!("adb://{}", item.host)),
            Some(crate::remote::mtp::PROTOCOL_MTP) => {
                let path = item
                    .entry
                    .root
                    .as_ref()
                    .map_or_else(|| item.host.clone(), |p| p.display().to_string());
                return Ok(format!("mtp://{path}"));
            }
            _ => {}
        }
        let (scheme, default_port) = match item.entry.protocol.as_deref().unwrap_or("sftp") {
            "sftp" | "" => ("sftp", 22),
            "ftp" => ("ftp", 21),
            "webdav" => ("webdav", 80),
            other => {
                if other.bytes().all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'+' | b'-' | b'.')
                }) {
                    (other, 0)
                } else {
                    return Err(format!("remote: 非法协议 `{other}`"));
                }
            }
        };
        let mut url = format!("{scheme}://");
        if let Some(user) = item.user.as_deref().filter(|u| !u.is_empty()) {
            url.push_str(user);
            url.push('@');
        }
        url.push_str(&item.host);
        if let Some(port) = item.port.filter(|p| *p != default_port) {
            url.push(':');
            url.push_str(&port.to_string());
        }
        if let Some(root) = item.entry.root.as_deref() {
            let root = root.to_string_lossy();
            if root != "/" && !root.is_empty() {
                url.push_str(&root);
            }
        }
        Ok(url)
    }
}

/// REMOTE-UX-8：非弹出式内联连接过渡状态（挂 AppState，后台连接不阻塞切标签/切栏）。
pub(crate) struct RemoteConnectingState {
    pub tab_id: usize,
    pub anchor: crate::tab::Focus,
    pub name: String,
    /// 仅 SFTP 连接需要指纹/口令确认；adb 等直连后端为 None。
    pub params: Option<crate::remote::sftp::SftpParams>,
    pub root: std::path::PathBuf,
    pub rx: std::sync::mpsc::Receiver<RemoteConnectResult>,
    pub error: Option<String>,
    /// 切走标签期间到达的连接结果，切回本标签后处理。
    pub pending_result: Option<RemoteConnectResult>,
    /// `g` 前缀（用于 `gt`/`gT` 在连接期间切标签）。
    pub gt_pending: bool,
}

/// `../` 首行的连接信息（借鉴归档进入样式：`braille_spinner` + 别名 + 连接中…）。
pub(crate) fn connecting_line(name: &str, error: Option<&str>) -> ratatui::text::Line<'static> {
    if let Some(e) = error {
        return ratatui::text::Line::from(vec![
            ratatui::text::Span::from("✗ "),
            ratatui::text::Span::styled(
                format!("{name} 连接失败: {e}"),
                ratatui::style::Style::new().fg(ratatui::style::Color::Red),
            ),
        ]);
    }
    let spinner = if std::env::var_os("NO_COLOR").is_none() {
        crate::app::preview::braille_spinner(crate::app::render::anim_elapsed_ms())
    } else {
        "⋯"
    };
    ratatui::text::Line::from(vec![
        ratatui::text::Span::from(format!("{spinner} ")),
        ratatui::text::Span::styled(
            format!("{name} 连接中…"),
            ratatui::style::Style::new().fg(ratatui::style::Color::Cyan),
        ),
    ])
}

/// 后台连接结果（跨线程传输；`RemoteFs: Send + Sync`）。
pub(crate) enum RemoteConnectResult {
    Connected(Box<dyn crate::remote::RemoteFs>),
    Fingerprint(String),
    Auth,
    Err(String),
}

/// 在后台线程发起 SFTP 连接，避免阻塞 TUI 事件循环（REMOTE-UX-5）。
pub(crate) fn spawn_remote_connect(
    params: crate::remote::sftp::SftpParams,
) -> std::sync::mpsc::Receiver<RemoteConnectResult> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let res = match crate::remote::sftp::SftpBackend::connect(&params) {
            Ok(be) => RemoteConnectResult::Connected(Box::new(be)),
            Err(crate::remote::RemoteError::FingerprintConfirm { fp, .. }) => {
                RemoteConnectResult::Fingerprint(fp)
            }
            Err(crate::remote::RemoteError::Auth(_)) => RemoteConnectResult::Auth,
            Err(e) => RemoteConnectResult::Err(format!("remote: {e}")),
        };
        let _ = tx.send(res);
    });
    rx
}

/// PHONE-REMOTE：在后台线程连接 adb 设备，复用 T1 内联过渡界面。
pub(crate) fn spawn_adb_connect(
    serial: String,
    root: Option<std::path::PathBuf>,
) -> std::sync::mpsc::Receiver<RemoteConnectResult> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let res = match crate::remote::adb::AdbFs::connect(&serial, root) {
            Ok(be) => RemoteConnectResult::Connected(Box::new(be)),
            Err(e) => RemoteConnectResult::Err(format!("remote: 手机 adb 连接失败: {e}")),
        };
        let _ = tx.send(res);
    });
    rx
}

/// 远端列表按键结果（由 mod.rs 执行需要 AppState 的动作）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RemoteKeyOutcome {
    None,
    Close,
    EnterSortDialog,
    EnterRemote(String),
    EnterPreviewSearch,
    OpenForm(crate::app::remote_form::FormMode),
    DeleteIndices(Vec<usize>),
    Undo,
}

/// 重新合并三来源，保留列表的排序/搜索/详情开关，并尽量定位到指定条目。
pub(crate) fn refresh_preserving(
    prev: &RemoteListState,
    state: &AppState,
    locate: Option<(&str, Option<RemoteSource>)>,
) -> RemoteListState {
    let items = crate::remote::config::resolve_all_items(
        &crate::config::data_dir().join("remotes.toml"),
        &crate::config::ssh_config_path(),
        &state.remote_temp_entries,
        &crate::remote::phone::discover_items(),
    );
    refresh_from_items(prev, items, locate)
}

/// 纯函数版本：按给定条目重建列表并定位，便于无环境变量副作用的测试。
pub(crate) fn refresh_from_items(
    prev: &RemoteListState,
    items: Vec<crate::remote::config::RemoteListItem>,
    locate: Option<(&str, Option<RemoteSource>)>,
) -> RemoteListState {
    let mut next = RemoteListState::new(items);
    next.sort = prev.sort;
    next.search = prev.search.clone();
    next.preview = prev.preview.clone();
    next.apply_sort(prev.sort);
    let visible = next.visible_indices();
    if let Some((name, prefer)) = locate {
        let pos = visible.iter().position(|&idx| {
            let it = &next.items[idx];
            it.name == name || it.display_name() == name
        });
        if let Some(pos) = pos {
            next.cursor = pos;
        } else if let Some(src) = prefer {
            let pos = visible.iter().position(|&idx| {
                let it = &next.items[idx];
                it.source == src && (it.name == name || it.display_name() == name)
            });
            if let Some(pos) = pos {
                next.cursor = pos;
            }
        }
    } else if let Some(cur) = prev.selected().map(|it| it.display_name().to_owned())
        && let Some(pos) = visible
            .iter()
            .position(|&idx| next.items[idx].display_name() == cur)
    {
        next.cursor = pos;
    }
    next.clamp_cursor();
    next
}

fn move_cursor(list: &mut RemoteListState, delta: isize) {
    let total = list.visible_indices().len();
    if total == 0 {
        list.cursor = 0;
        return;
    }
    list.cursor = (list.cursor as isize + delta).clamp(0, total as isize - 1) as usize;
}

fn jump_to(list: &mut RemoteListState, index: usize, viewport_h: u16) {
    let total = list.visible_indices().len();
    if total == 0 {
        list.cursor = 0;
        list.scroll = 0;
        return;
    }
    let target = index.min(total - 1);
    list.cursor = target;
    let view_h = viewport_h.saturating_sub(1).max(1) as usize;
    if target < list.scroll {
        list.scroll = target;
    } else if target >= list.scroll + view_h {
        list.scroll = target + 1 - view_h;
    }
}

/// `/` incsearch：从当前光标环绕定位首个匹配，并设 `search_match_index`。
fn incsearch_jump(list: &mut RemoteListState, viewport_h: u16) {
    let matches = list.search_matches();
    if matches.is_empty() {
        list.search_match_index = 0;
        return;
    }
    let pos = matches.iter().position(|&p| p >= list.cursor).unwrap_or(0);
    list.search_match_index = pos;
    jump_to(list, matches[pos], viewport_h);
}

/// `n`/`N` 按 occurrence 跳转（sticky 视口，支持数字前缀）。
fn jump_match(list: &mut RemoteListState, forward: bool, count: usize, viewport_h: u16) {
    let matches = list.search_matches();
    if matches.is_empty() {
        return;
    }
    let len = matches.len();
    let cur = list.search_match_index.min(len - 1);
    let next = if forward {
        (cur + count).rem_euclid(len)
    } else {
        (cur as isize - count as isize).rem_euclid(len as isize) as usize
    };
    list.search_match_index = next;
    jump_to(list, matches[next], viewport_h);
}

/// REMOTE-CONTRACT §5.2/§5.3：S1/S2/S3/S2' 键位处理（含 yy/yf/Visual/tags/详情区）。
/// PHONE-REMOTE：自动发现的 adb / mtp 设备不对应本地配置，删除请求给出可读提示。
fn deletable_indices(
    list: &RemoteListState,
    indices: Vec<usize>,
    msg: &mut Option<String>,
) -> Vec<usize> {
    let visible = list.visible_indices();
    let mut skipped = false;
    let out: Vec<usize> = indices
        .into_iter()
        .filter(|&pos| {
            let ok = visible
                .get(pos)
                .and_then(|&idx| list.items.get(idx))
                .is_some_and(|it| !matches!(it.source, RemoteSource::Adb | RemoteSource::Mtp));
            if !ok {
                skipped = true;
            }
            ok
        })
        .collect();
    if skipped {
        *msg = Some("remote: 自动发现的设备不可删除配置，可在 remotes.toml 手工登记".to_owned());
    }
    out
}

pub(crate) fn remote_select_key(
    state: &mut AppState,
    list: &mut RemoteListState,
    msg: &mut Option<String>,
    key: KeyEvent,
    viewport_h: u16,
) -> RemoteKeyOutcome {
    use crate::app::preview_nav::{PreviewNav, PreviewOutcome};
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    if key.kind != KeyEventKind::Press {
        return RemoteKeyOutcome::None;
    }
    // S2'/S3'：详情区复用共享 PreviewNav（对齐 VIEW-CONTRACT §3.3/§3.4）。
    if list.preview.focused {
        let lines = list
            .selected()
            .map(RemoteListState::detail_lines)
            .unwrap_or_default();
        let p = &mut list.preview;
        let mut nav = PreviewNav {
            scroll: &mut p.scroll,
            line_count: lines.len(),
            query: &mut p.query,
            match_index: &mut p.match_index,
            visual: &mut p.visual,
            y_pending: &mut p.y_pending,
            g_pending: &mut p.g_pending,
            z_pending: &mut p.z_pending,
            zoom: &mut p.zoom,
            goto_line: &mut p.goto_line,
        };
        match nav.handle_key(key.code, ctrl, list.count, viewport_h as usize, &lines) {
            PreviewOutcome::Continue => return RemoteKeyOutcome::None,
            PreviewOutcome::BackToList => {
                list.preview.focused = false;
                return RemoteKeyOutcome::None;
            }
            PreviewOutcome::Close => {
                list.preview.open = false;
                list.preview.focused = false;
                return RemoteKeyOutcome::None;
            }
            PreviewOutcome::Search => {
                list.preview.query = Some(String::new());
                return RemoteKeyOutcome::EnterPreviewSearch;
            }
            PreviewOutcome::GotoLineInput(buf) => {
                *msg = Some(format!("remote: 跳至行 {buf}（Enter 确认）"));
                return RemoteKeyOutcome::None;
            }
            PreviewOutcome::GotoLine { n, clamped } => {
                *msg = (clamped).then(|| format!("remote: 第 {n} 行超出范围，已跳末行"));
                return RemoteKeyOutcome::None;
            }
            PreviewOutcome::GotoLineCancel => {
                *msg = None;
                return RemoteKeyOutcome::None;
            }
            PreviewOutcome::Copy(text) => {
                if crate::app::exec::copy_to_clipboard(&text) {
                    *msg = Some("已复制详情内容".to_owned());
                } else {
                    *msg = Some("复制详情内容失败".to_owned());
                }
                return RemoteKeyOutcome::None;
            }
        }
    }
    // S1（`/` incsearch）/ F1'（`=` 模式过滤）输入态。
    if list.search.is_input() {
        let is_filter = matches!(list.search, RemoteSearchState::FilterInput { .. });
        match key.code {
            KeyCode::Esc => {
                if is_filter {
                    let prev = list.selected().map(|it| it.name.clone());
                    list.search = RemoteSearchState::Off;
                    list.clamp_cursor();
                    if let Some(name) = prev
                        && let Some(pos) = list
                            .visible_indices()
                            .iter()
                            .position(|&idx| list.items[idx].name == name)
                    {
                        list.cursor = pos;
                    }
                } else {
                    list.search = RemoteSearchState::Normal {
                        query: list.search.query().unwrap_or("").to_owned(),
                    };
                }
                return RemoteKeyOutcome::None;
            }
            KeyCode::Char('c') if ctrl => return RemoteKeyOutcome::Close,
            KeyCode::Backspace => {
                match &mut list.search {
                    RemoteSearchState::Input { query }
                    | RemoteSearchState::FilterInput { query } => {
                        query.pop();
                    }
                    _ => {}
                }
                if is_filter {
                    list.cursor = 0;
                    list.scroll = 0;
                } else {
                    incsearch_jump(list, viewport_h);
                }
                return RemoteKeyOutcome::None;
            }
            KeyCode::Up | KeyCode::BackTab => {
                move_cursor(list, -1);
                return RemoteKeyOutcome::None;
            }
            KeyCode::Down | KeyCode::Tab => {
                move_cursor(list, 1);
                return RemoteKeyOutcome::None;
            }
            KeyCode::Enter => {
                list.search = if is_filter {
                    RemoteSearchState::Filtered {
                        query: list.search.filter_query().unwrap_or("").to_owned(),
                    }
                } else {
                    RemoteSearchState::Normal {
                        query: list.search.query().unwrap_or("").to_owned(),
                    }
                };
                list.clamp_cursor();
                return RemoteKeyOutcome::None;
            }
            KeyCode::Char(c) if !ctrl => {
                match &mut list.search {
                    RemoteSearchState::Input { query }
                    | RemoteSearchState::FilterInput { query } => {
                        query.push(c);
                    }
                    _ => {}
                }
                if is_filter {
                    list.cursor = 0;
                    list.scroll = 0;
                } else {
                    incsearch_jump(list, viewport_h);
                }
                return RemoteKeyOutcome::None;
            }
            _ => return RemoteKeyOutcome::None,
        }
    }
    // 数字前缀 / g 前缀（S2/S3 共享）。
    if let KeyCode::Char(c @ '0'..='9') = key.code
        && !ctrl
    {
        list.g_pending = false;
        let digit = (c as u8 - b'0') as usize;
        list.count = Some(
            list.count
                .unwrap_or(0)
                .saturating_mul(10)
                .saturating_add(digit),
        );
        return RemoteKeyOutcome::None;
    }
    let count_opt = list.count.take();
    let count = count_opt.unwrap_or(1).max(1);
    let in_visual = list.visual.is_some();
    // `dd`：两键删除当前单条（与目录列表一致，不受 tags 影响）。
    if list.d_pending {
        list.d_pending = false;
        if key.code == KeyCode::Char('d') && !ctrl {
            let visible = list.visible_indices();
            if visible.get(list.cursor).is_some() {
                let indices = deletable_indices(list, vec![list.cursor], msg);
                if !indices.is_empty() {
                    return RemoteKeyOutcome::DeleteIndices(indices);
                }
            }
        }
    }
    // 非第二个 `d` 的任意键均取消 dd 待决。
    list.d_pending = false;
    // `y` 两键前缀（yy / yf，对齐 SELECT-UNION 选集）。
    if list.y_pending {
        list.y_pending = false;
        if let KeyCode::Char(k @ ('y' | 'f')) = key.code
            && !ctrl
        {
            let items = list.selected_items(count);
            if items.is_empty() {
                *msg = Some("remote: 当前无选中条目".to_owned());
            } else if k == 'y' {
                state.remote_yank = Some(RemoteYankBuffer::from_items(items.clone()));
                let names: Vec<&str> = items.iter().map(|i| i.display_name()).collect();
                *msg = Some(format!("已复制远端配置: {}", names.join(", ")));
            } else {
                let urls: Result<Vec<String>, String> =
                    items.iter().map(RemoteListState::url_for_item).collect();
                match urls {
                    Ok(urls) => {
                        let text = urls.join("\n");
                        let clean = crate::remote::docker::sanitize_clipboard_text(&text);
                        if crate::app::exec::copy_to_clipboard(&clean) {
                            *msg = Some(format!("已复制完整链接: {clean}"));
                        } else {
                            *msg = Some("复制完整链接失败".to_owned());
                        }
                    }
                    Err(e) => *msg = Some(e),
                }
            }
            return RemoteKeyOutcome::None;
        }
        list.count = None;
    }
    match key.code {
        KeyCode::Char('j') | KeyCode::Down => {
            move_cursor(list, count as isize);
        }
        KeyCode::Char('k') | KeyCode::Up => {
            move_cursor(list, -(count as isize));
        }
        KeyCode::Char('g') if !ctrl => {
            if list.g_pending {
                list.g_pending = false;
                // gg 跳首项；Ngg 跳第 N 项（1-based）。
                jump_to(
                    list,
                    count_opt.map_or(0, |n| n.saturating_sub(1)),
                    viewport_h,
                );
            } else {
                list.g_pending = true;
                list.count = None;
            }
        }
        // G 无数字前缀跳末项；NG 跳第 N 项（1-based，对齐 LIST-CONTRACT §2.2）。
        KeyCode::Char('G') if !ctrl => {
            let target = count_opt.map_or_else(
                || list.visible_indices().len().saturating_sub(1),
                |n| n.saturating_sub(1),
            );
            jump_to(list, target, viewport_h);
        }
        KeyCode::Char('d') if ctrl => {
            let half = (viewport_h.saturating_sub(1) / 2).max(1) as isize;
            move_cursor(list, half);
        }
        KeyCode::Char('u') if ctrl => {
            let half = (viewport_h.saturating_sub(1) / 2).max(1) as isize;
            move_cursor(list, -half);
        }
        KeyCode::Char('v') if !ctrl && !in_visual => {
            list.visual = Some(list.cursor);
            list.count = None;
        }
        KeyCode::Char('v') | KeyCode::Esc if in_visual => {
            list.visual = None;
            list.count = None;
        }
        KeyCode::Char('t') if !ctrl => {
            if let Some((lo, hi)) = list.visual_range() {
                let visible = list.visible_indices();
                for &pos in &visible[lo..=hi.min(visible.len().saturating_sub(1))] {
                    if let Some(it) = list.items.get(pos) {
                        list.tags.insert(it.name.clone());
                    }
                }
                list.visual = None;
            } else {
                let name = list.selected().map(|it| it.name.clone());
                if let Some(name) = name
                    && !list.tags.remove(&name)
                {
                    list.tags.insert(name);
                }
            }
            list.count = None;
        }
        KeyCode::Char('J') | KeyCode::Char('K') if !ctrl => {
            let forward = key.code == KeyCode::Char('J');
            let visible = list.visible_indices();
            for _ in 0..count {
                if let Some(&idx) = visible.get(list.cursor)
                    && let Some(it) = list.items.get(idx)
                {
                    list.tags.insert(it.name.clone());
                }
                move_cursor(list, if forward { 1 } else { -1 });
                if let Some(&idx) = visible.get(list.cursor)
                    && let Some(it) = list.items.get(idx)
                {
                    list.tags.insert(it.name.clone());
                }
            }
            list.count = None;
        }
        KeyCode::Char('y') if !ctrl => {
            list.y_pending = true;
            list.count = None;
        }
        KeyCode::Char('/') if !ctrl => {
            let query = list.search.query().unwrap_or("").to_owned();
            list.search = RemoteSearchState::Input { query };
            list.visual = None;
            if list.search.query().is_some_and(|q| !q.trim().is_empty()) {
                incsearch_jump(list, viewport_h);
            }
        }
        KeyCode::Char('=') if !ctrl => {
            let query = list.search.filter_query().unwrap_or("").to_owned();
            list.search = RemoteSearchState::FilterInput { query };
            list.cursor = 0;
            list.scroll = 0;
            list.visual = None;
        }
        KeyCode::Char('n') | KeyCode::Char('N') if !ctrl => {
            if list.search.is_search() {
                jump_match(list, key.code == KeyCode::Char('n'), count, viewport_h);
            } else {
                *msg = Some("remote: 未设置搜索词（先用 / 搜索）".to_owned());
            }
        }
        KeyCode::Char('w') if !ctrl && !in_visual => {
            list.preview.open = !list.preview.open;
            if !list.preview.open {
                list.preview.focused = false;
            }
            list.preview.scroll = 0;
            list.preview.query = None;
        }
        KeyCode::Tab if !in_visual => {
            if list.preview.open {
                list.preview.focused = true;
            }
        }
        KeyCode::Char('S') if !ctrl => return RemoteKeyOutcome::EnterSortDialog,
        KeyCode::Char('p') if !ctrl && !in_visual => {
            return RemoteKeyOutcome::OpenForm(crate::app::remote_form::FormMode::Add);
        }
        KeyCode::Char('e') if !ctrl && !in_visual => {
            if list.selected().is_some() {
                return RemoteKeyOutcome::OpenForm(crate::app::remote_form::FormMode::Edit);
            }
        }
        KeyCode::Char('d') if !ctrl => {
            if in_visual || !list.tags.is_empty() {
                let indices = list.selected_indices(0);
                let indices = deletable_indices(list, indices, msg);
                if !indices.is_empty() {
                    list.d_pending = false;
                    return RemoteKeyOutcome::DeleteIndices(indices);
                }
            } else {
                list.d_pending = true;
            }
        }
        KeyCode::Char('u') if !ctrl => return RemoteKeyOutcome::Undo,
        KeyCode::Char('l') | KeyCode::Enter if !in_visual => {
            return list
                .selected()
                .map(|it| RemoteKeyOutcome::EnterRemote(it.name.clone()))
                .unwrap_or(RemoteKeyOutcome::None);
        }
        KeyCode::Char(':') if !ctrl => {
            *msg = Some("remote: 已忽略 : 命令，请先 Esc 退出远端列表".to_owned());
        }
        KeyCode::Esc => {
            let has_query = list.search.query().is_some()
                || list
                    .search
                    .filter_query()
                    .is_some_and(|q| !q.trim().is_empty());
            if in_visual {
                list.visual = None;
            } else if list.selection_count() > 0 || has_query {
                list.clear_selection();
                if has_query {
                    list.search = RemoteSearchState::Off;
                    list.search_match_index = 0;
                    list.clamp_cursor();
                }
            } else {
                return RemoteKeyOutcome::Close;
            }
        }
        KeyCode::Char('c') if ctrl => {
            list.clear_selection();
            return RemoteKeyOutcome::Close;
        }
        KeyCode::Char('h') | KeyCode::Left => return RemoteKeyOutcome::Close,
        _ => {}
    }
    RemoteKeyOutcome::None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote::config::{RemoteEntry, RemoteSource};
    use ratatui::crossterm::event::KeyModifiers;

    fn item(name: &str, host: &str, port: Option<u16>, source: RemoteSource) -> RemoteListItem {
        RemoteListItem {
            name: name.to_owned(),
            alias: (source != RemoteSource::Temp).then(|| name.to_owned()),
            host: host.to_owned(),
            port,
            user: None,
            source,
            entry: RemoteEntry {
                host: host.to_owned(),
                port,
                ..RemoteEntry::default()
            },
            temp_connected: source == RemoteSource::Temp,
        }
    }

    #[test]
    fn remote_list_default_sort_is_name_asc() {
        let mut items = vec![
            item("zeta", "10.0.0.2", None, RemoteSource::Toml),
            item("alpha", "10.0.0.1", None, RemoteSource::Ssh),
        ];
        sort_remote_items(&mut items, RemoteSortSpec::default());
        assert_eq!(items[0].name, "alpha");
        assert_eq!(items[1].name, "zeta");
    }

    #[test]
    fn remote_list_sort_fields_and_directions() {
        let mut items = vec![
            item("a", "10.0.0.3", Some(2222), RemoteSource::Toml),
            item("b", "10.0.0.1", None, RemoteSource::Ssh),
            item("10.0.0.2", "10.0.0.2", Some(21), RemoteSource::Temp),
        ];
        sort_remote_items(
            &mut items,
            RemoteSortSpec {
                field: RemoteSortField::Port,
                desc: false,
            },
        );
        assert_eq!(
            items.iter().map(|i| i.effective_port()).collect::<Vec<_>>(),
            vec![21, 22, 2222]
        );
        sort_remote_items(
            &mut items,
            RemoteSortSpec {
                field: RemoteSortField::Source,
                desc: true,
            },
        );
        assert_eq!(
            items.iter().map(|i| i.source).collect::<Vec<_>>(),
            vec![RemoteSource::Temp, RemoteSource::Ssh, RemoteSource::Toml]
        );
        sort_remote_items(
            &mut items,
            RemoteSortSpec {
                field: RemoteSortField::Ip,
                desc: true,
            },
        );
        assert_eq!(items[0].host, "10.0.0.3");
    }

    #[test]
    fn remote_list_sort_dialog_keys() {
        let mut cursor = 0;
        let mut desc = false;
        assert_eq!(
            handle_remote_sort_dialog_key(
                KeyEvent::new(KeyCode::Char('i'), KeyModifiers::NONE),
                &mut cursor,
                &mut desc
            ),
            RemoteSortOutcome::Apply(RemoteSortSpec {
                field: RemoteSortField::Ip,
                desc: false
            })
        );
        assert_eq!(
            handle_remote_sort_dialog_key(
                KeyEvent::new(KeyCode::Char('P'), KeyModifiers::NONE),
                &mut cursor,
                &mut desc
            ),
            RemoteSortOutcome::Apply(RemoteSortSpec {
                field: RemoteSortField::Port,
                desc: true
            })
        );
        assert_eq!(
            handle_remote_sort_dialog_key(
                KeyEvent::new(KeyCode::Char('s'), KeyModifiers::NONE),
                &mut cursor,
                &mut desc
            ),
            RemoteSortOutcome::Apply(RemoteSortSpec {
                field: RemoteSortField::Source,
                desc: false
            })
        );
        assert_eq!(
            handle_remote_sort_dialog_key(
                KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
                &mut cursor,
                &mut desc
            ),
            RemoteSortOutcome::Close
        );
    }

    #[test]
    fn remote_list_g_jumps_last_without_count_and_ngg_jumps_nth() {
        use crate::app::remote_list::{RemoteKeyOutcome, remote_select_key};
        use ratatui::crossterm::event::{KeyEvent, KeyModifiers};
        let key = |c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
        let mut state = AppState::new(
            crate::tab::Tab::from_physical(
                std::env::temp_dir().as_path(),
                crate::config::Config::default(),
            )
            .unwrap(),
        );
        let mut st = RemoteListState::new(vec![
            item("a", "10.0.0.1", None, RemoteSource::Toml),
            item("b", "10.0.0.2", None, RemoteSource::Ssh),
            item("c", "10.0.0.3", None, RemoteSource::Toml),
        ]);
        let mut msg = None;
        assert_eq!(
            remote_select_key(&mut state, &mut st, &mut msg, key('G'), 10),
            RemoteKeyOutcome::None
        );
        assert_eq!(st.selected().unwrap().name, "c");
        remote_select_key(&mut state, &mut st, &mut msg, key('g'), 10);
        remote_select_key(&mut state, &mut st, &mut msg, key('g'), 10);
        assert_eq!(st.selected().unwrap().name, "a");
        remote_select_key(&mut state, &mut st, &mut msg, key('2'), 10);
        remote_select_key(&mut state, &mut st, &mut msg, key('G'), 10);
        assert_eq!(st.selected().unwrap().name, "b");
    }

    #[test]
    fn remote_list_slash_incsearch_does_not_shrink_and_equals_filter_does() {
        let mut st = RemoteListState::new(vec![
            item("prod", "10.0.0.1", None, RemoteSource::Toml),
            item("10.0.0.2", "10.0.0.2", None, RemoteSource::Temp),
        ]);
        st.search = RemoteSearchState::Input {
            query: "temp".to_owned(),
        };
        // `/` 搜索仅高亮匹配，不缩减列表；temp 条目 index=0。
        assert_eq!(st.visible_indices(), vec![0, 1]);
        assert_eq!(st.search_matches(), vec![0]);
        st.search = RemoteSearchState::FilterInput {
            query: "temp".to_owned(),
        };
        assert_eq!(st.visible_indices(), vec![0]);
        st.search = RemoteSearchState::FilterInput {
            query: "prod*".to_owned(),
        };
        assert_eq!(st.visible_indices(), vec![1]);
    }
}
