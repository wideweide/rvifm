//! DOCKER-UI-3：容器列表状态、模糊搜索、复制内容与只读预览行构造。
//!
//! 行为契约见 `docs/DOCKER-CONTRACT.md` §10；本模块保持纯函数/纯状态，
//! 便于 TestBackend 与确定性单测覆盖（无真实 Docker daemon 依赖）。

use super::*;
use crate::remote::docker::{
    ContainerRunState, ContainerSource, DockerContainer, DockerContainerDetail, DockerListMode,
    DockerMountInfo, DockerNetworkInfo, DockerPortInfo,
};
use crate::tab::format_size;

/// DOCKER-VIEW-POLISH-2：两阶段后台详情——inspect 基础字段先出首屏，
/// logs + stats（约 1s）在后台补齐，结果经 `state.docker_detail_rx` 消费。
pub(crate) enum DockerDetailUpdate {
    Base {
        seq: u64,
        name: String,
        detail: DockerContainerDetail,
    },
    Runtime {
        seq: u64,
        name: String,
        detail: DockerContainerDetail,
    },
}

pub(crate) fn spawn_container_detail_load(
    state: &mut crate::state::AppState,
    name: String,
    source: ContainerSource,
    _list: DockerListState,
) {
    // DOCKER-UPLOAD-UX-4：代次递增，过期结果不得覆盖新光标/新详情。
    state.docker_detail_gen += 1;
    let seq = state.docker_detail_gen;
    let (tx, rx) = std::sync::mpsc::channel();
    state.docker_detail_rx = Some(rx);
    std::thread::spawn(move || {
        if source == ContainerSource::Sudo {
            // DOCKER-UI-11：sudo 来源走 CLI inspect/logs（与常规结构同源）。
            let mut base = match crate::remote::docker::sudo_container_detail_base(&name) {
                Ok(d) => d,
                Err(e) => {
                    let _ = tx.send(Err(format!("docker: {e}")));
                    return;
                }
            };
            if tx
                .send(Ok(DockerDetailUpdate::Base {
                    seq,
                    name: name.clone(),
                    detail: base.clone(),
                }))
                .is_err()
            {
                return;
            }
            crate::remote::docker::fill_sudo_detail_runtime(&mut base, &name);
            let _ = tx.send(Ok(DockerDetailUpdate::Runtime {
                seq,
                name,
                detail: base,
            }));
            return;
        }
        let cl = match crate::remote::docker::DockerClient::connect() {
            Ok(cl) => cl,
            Err(e) => {
                let _ = tx.send(Err(format!("docker: {e}")));
                return;
            }
        };
        let mut base = match cl.container_detail_base(&name) {
            Ok(d) => d,
            Err(e) => {
                let _ = tx.send(Err(format!("docker: {e}")));
                return;
            }
        };
        if tx
            .send(Ok(DockerDetailUpdate::Base {
                seq,
                name: name.clone(),
                detail: base.clone(),
            }))
            .is_err()
        {
            return;
        }
        cl.fill_detail_runtime(&mut base, &name);
        let _ = tx.send(Ok(DockerDetailUpdate::Runtime {
            seq,
            name,
            detail: base,
        }));
    });
}

/// DOCKER-PREVIEW-SYNC-1：异步详情结果是否对应当前模式的高亮容器。
pub(crate) fn detail_matches_mode(mode: &crate::app::InputMode, name: &str) -> bool {
    match mode {
        crate::app::InputMode::DockerPreview { state: list, .. }
        | crate::app::InputMode::DockerSelect(list) => {
            list.selected().is_some_and(|c| c.name == name)
        }
        _ => false,
    }
}

/// DOCKER-CONTRACT §10.6：需确认的容器操作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DockerConfirmAction {
    StopDelete,
    Stop,
    Restart,
}

/// DOCKER-UI-14：`d` 待决第二键 → 容器确认动作（`dd`/`ds`/`dr`）；
/// 未命中返回 `None`（取消待决，按键按原语义放行）。
pub(crate) fn docker_d_second_action(code: KeyCode, ctrl: bool) -> Option<DockerConfirmAction> {
    if ctrl {
        return None;
    }
    match code {
        KeyCode::Char('d') => Some(DockerConfirmAction::StopDelete),
        KeyCode::Char('s') => Some(DockerConfirmAction::Stop),
        KeyCode::Char('r') => Some(DockerConfirmAction::Restart),
        _ => None,
    }
}

impl DockerConfirmAction {
    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::StopDelete => "停止并删除容器",
            Self::Stop => "停止容器",
            Self::Restart => "重启容器",
        }
    }

    pub(crate) fn question(self, name: &str) -> String {
        match self {
            Self::StopDelete => format!("确定停止并删除容器 {} ？此操作不可撤销", name),
            Self::Stop => format!("确定停止容器 {} ？", name),
            Self::Restart => format!("确定重启容器 {} ？", name),
        }
    }

    pub(crate) fn done_msg(self, name: &str) -> String {
        match self {
            Self::StopDelete => format!("容器已停止并删除: {name}"),
            Self::Stop => format!("容器已停止: {name}"),
            Self::Restart => format!("容器已重启: {name}"),
        }
    }
}

/// 在确认操作成功后更新列表状态（删除移除条目；停止/重启更新状态）。
/// 失败/取消路径不调用本函数，保证 TUI 状态与操作前一致。
pub(crate) fn apply_docker_action_result(
    list: &mut DockerListState,
    action: DockerConfirmAction,
    name: &str,
) {
    match action {
        DockerConfirmAction::StopDelete => {
            list.containers.retain(|c| c.name != name);
        }
        DockerConfirmAction::Stop => {
            for c in list.containers.iter_mut().filter(|c| c.name == name) {
                c.run_state = ContainerRunState::Stopped;
                c.status = "Exited".to_owned();
            }
        }
        DockerConfirmAction::Restart => {
            for c in list.containers.iter_mut().filter(|c| c.name == name) {
                c.run_state = ContainerRunState::Running;
                c.status = "Up".to_owned();
            }
        }
    }
    list.clamp_cursor();
}

/// DOCKER-CONTRACT §10.2：搜索三态（S0 Off / S1 Input / S2 Normal 保留 query）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) enum DockerSearchState {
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

impl DockerSearchState {
    pub(crate) fn is_input(&self) -> bool {
        matches!(self, Self::Input { .. } | Self::FilterInput { .. })
    }

    pub(crate) fn is_normal(&self) -> bool {
        matches!(self, Self::Normal { .. } | Self::Filtered { .. })
    }
}

/// DOCKER-UI-14：容器列表排序字段（与目录列表 4 字段位置对齐，
/// 第 4 项 `extension` 改为镜像 `image`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DockerSortField {
    Name,
    Created,
    Size,
    Image,
}

impl DockerSortField {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Created => "mtime",
            Self::Size => "size",
            Self::Image => "image",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DockerSortSpec {
    pub field: DockerSortField,
    pub desc: bool,
}

/// 排序对话框字段表（小写升序、大写降序；`e`/`E` 为 image 的位置键别名）。
pub(crate) const DOCKER_SORT_FIELDS: [(KeyCode, KeyCode, &str, DockerSortField); 4] = [
    (
        KeyCode::Char('n'),
        KeyCode::Char('N'),
        "(n)ame",
        DockerSortField::Name,
    ),
    (
        KeyCode::Char('m'),
        KeyCode::Char('M'),
        "(m)mtime",
        DockerSortField::Created,
    ),
    (
        KeyCode::Char('s'),
        KeyCode::Char('S'),
        "(s)ize",
        DockerSortField::Size,
    ),
    (
        KeyCode::Char('i'),
        KeyCode::Char('I'),
        "(i)mage",
        DockerSortField::Image,
    ),
];

/// DOCKER-UI-15：焦点目录列表排序 → 容器列表默认排序（缺省 `name↑`）。
/// 映射与 DOCKER-UI-14 四字段对齐：`Name`/`Natural`→`Name`、
/// `Mtime`→`Created`、`Size`→`Size`、`Ext`→`Image`，保留升降序。
pub(crate) fn docker_default_sort_from_spec(spec: Option<crate::tab::SortSpec>) -> DockerSortSpec {
    use crate::tab::SortField;
    match spec {
        Some(s) => {
            let field = match s.field {
                SortField::Name | SortField::Natural => DockerSortField::Name,
                SortField::Mtime => DockerSortField::Created,
                SortField::Size => DockerSortField::Size,
                SortField::Ext => DockerSortField::Image,
            };
            DockerSortSpec {
                field,
                desc: s.desc,
            }
        }
        None => DockerSortSpec {
            field: DockerSortField::Name,
            desc: false,
        },
    }
}

pub(crate) fn docker_default_sort_from_tab(tab: &crate::tab::Tab) -> DockerSortSpec {
    docker_default_sort_from_spec(tab.focused_sort().and_then(|v| v.first().copied()))
}

/// 按排序规格就地排序容器列表（小写文本比较、未知 SizeRw 视 0、
/// 平手按容器名升序，与目录列表 `sort_entries_specs` 同源语义）。
pub(crate) fn sort_docker_containers(containers: &mut [DockerContainer], spec: DockerSortSpec) {
    containers.sort_by(|a, b| {
        let base = match spec.field {
            DockerSortField::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            DockerSortField::Created => a.created.cmp(&b.created),
            DockerSortField::Size => a.size_rw.unwrap_or(0).cmp(&b.size_rw.unwrap_or(0)),
            DockerSortField::Image => a.image.to_lowercase().cmp(&b.image.to_lowercase()),
        };
        let ord = if spec.desc { base.reverse() } else { base };
        ord.then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
}

/// 容器列表可变状态（DockerSelect / 确认 / 预览 / 日志共享，取消后原样恢复）。
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct DockerListState {
    pub cursor: usize,
    pub containers: Vec<DockerContainer>,
    pub scroll: usize,
    pub search: DockerSearchState,
    /// DOCKER-UI-12：进入 `/` 搜索前的光标，用于 incsearch 环绕起点与 Esc 恢复。
    pub search_origin: usize,
    pub count: Option<usize>,
    pub g_pending: bool,
    pub y_pending: bool,
    pub d_pending: bool,
    /// DOCKER-UI-10：列表读取模式（常规/sudo/合并；控制来源标识渲染）。
    pub mode: DockerListMode,
    /// DOCKER-UI-14：当前排序（搜索/过滤/操作结果/驻留保持）。
    pub sort: Option<DockerSortSpec>,
}

/// DOCKER-UI-2 / DOCKER-UI-15：进入容器前保存的容器列表恢复信息（仅会话内存）。
#[derive(Debug, Clone)]
pub(crate) struct DockerReturnState {
    pub containers: Vec<DockerContainer>,
    pub cursor: usize,
    pub base: std::path::PathBuf,
    pub mode: DockerListMode,
    /// DOCKER-UI-15：本次会话的容器排序（不落盘）。
    pub sort: Option<DockerSortSpec>,
}

/// DOCKER-UI-7：容器列表覆盖层后台驻留状态（`DockerSelect` 按 `Tab` 后
/// 焦点切到对侧目录，覆盖层保留在锚定栏并以失焦样式渲染）。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DockerDormant {
    pub anchor: crate::tab::Focus,
    pub list: DockerListState,
}

impl DockerListState {
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn new(containers: Vec<DockerContainer>) -> Self {
        Self::new_with_mode(DockerListMode::Regular, containers)
    }

    pub(crate) fn new_with_mode(mode: DockerListMode, containers: Vec<DockerContainer>) -> Self {
        Self {
            containers,
            mode,
            ..Self::default()
        }
    }

    /// DOCKER-UI-12：`/` 搜索态（S1/S2）不缩减列表，仅 `=` 过滤态按 query 过滤。
    pub(crate) fn visible_indices(&self) -> Vec<usize> {
        let q = self.filter_query().unwrap_or("").trim();
        if q.is_empty() {
            return (0..self.containers.len()).collect();
        }
        self.containers
            .iter()
            .enumerate()
            .filter(|(_, c)| docker_filter_matches(c, q))
            .map(|(i, _)| i)
            .collect()
    }

    /// 当前 `/` 搜索 query（仅 S1/S2，不含 `=` 过滤）。
    pub(crate) fn search_query(&self) -> Option<&str> {
        match &self.search {
            DockerSearchState::Input { query } | DockerSearchState::Normal { query } => Some(query),
            _ => None,
        }
    }

    /// 当前 `=` 过滤 query（仅过滤输入/过滤态）。
    pub(crate) fn filter_query(&self) -> Option<&str> {
        match &self.search {
            DockerSearchState::FilterInput { query } | DockerSearchState::Filtered { query } => {
                Some(query)
            }
            _ => None,
        }
    }

    /// DOCKER-UI-12：`/` 搜索匹配计数 `(当前匹配序号, 总匹配数)`（与目录列表同源）。
    pub(crate) fn search_status(&self, query: &str) -> (usize, usize) {
        let q = query.trim();
        if q.is_empty() {
            return (0, 0);
        }
        let total = self
            .containers
            .iter()
            .filter(|c| search_match_container(c, q))
            .count();
        let cur = self
            .containers
            .get(self.cursor)
            .filter(|c| search_match_container(c, q))
            .map(|_| {
                self.containers[..=self.cursor]
                    .iter()
                    .filter(|c| search_match_container(c, q))
                    .count()
            })
            .unwrap_or(0);
        (cur, total)
    }

    /// DOCKER-UI-12：从 `start` 起环绕查找下一个/上一个匹配项（smart-case）。
    pub(crate) fn find_search_match(
        &self,
        query: &str,
        start: usize,
        forward: bool,
    ) -> Option<usize> {
        let q = query.trim();
        let len = self.containers.len();
        if q.is_empty() || len == 0 {
            return None;
        }
        for i in 0..len {
            let idx = if forward {
                (start + i) % len
            } else {
                (start + len - i % len) % len
            };
            if search_match_container(&self.containers[idx], q) {
                return Some(idx);
            }
        }
        None
    }

    /// DOCKER-UI-12：取消搜索并恢复进入前光标（对齐目录列表 Esc 语义）。
    pub(crate) fn cancel_search(&mut self, viewport_h: usize) {
        self.search = DockerSearchState::Off;
        self.cursor = self
            .search_origin
            .min(self.containers.len().saturating_sub(1));
        self.adjust_scroll(viewport_h);
    }

    /// DOCKER-UI-12：取消 `=` 过滤并尽量按容器名恢复原高亮条目（对齐目录列表）。
    pub(crate) fn clear_filter_preserve(&mut self, viewport_h: usize) {
        let keep = self.selected().map(|c| c.name);
        let offset = self.cursor.saturating_sub(self.scroll);
        self.search = DockerSearchState::Off;
        if let Some(name) = keep
            && let Some(idx) = self.containers.iter().position(|c| c.name == name)
        {
            self.cursor = idx;
            self.scroll = idx.saturating_sub(offset);
            self.adjust_scroll(viewport_h);
            return;
        }
        self.cursor = 0;
        self.scroll = 0;
    }

    pub(crate) fn visible_len(&self) -> usize {
        self.visible_indices().len()
    }

    /// 当前高亮条目（cursor 对可见结果下标）。
    pub(crate) fn selected(&self) -> Option<DockerContainer> {
        let idx = self.visible_indices();
        idx.get(self.cursor)
            .and_then(|&i| self.containers.get(i))
            .cloned()
    }

    pub(crate) fn selected_index(&self) -> Option<usize> {
        self.visible_indices().get(self.cursor).copied()
    }

    /// 过滤后光标越界时钳制；空结果 cursor=0。
    pub(crate) fn clamp_cursor(&mut self) {
        let n = self.visible_len();
        if n == 0 {
            self.cursor = 0;
            self.scroll = 0;
        } else {
            self.cursor = self.cursor.min(n - 1);
            self.scroll = self.scroll.min(self.cursor);
        }
    }

    /// 将 cursor/scroll 调整到可视高度内（sticky 视口）。
    pub(crate) fn adjust_scroll(&mut self, viewport_h: usize) {
        let h = viewport_h.max(1);
        let n = self.visible_len();
        if n == 0 {
            self.scroll = 0;
            return;
        }
        self.cursor = self.cursor.min(n - 1);
        if self.cursor < self.scroll {
            self.scroll = self.cursor;
        } else if self.cursor >= self.scroll.saturating_add(h) {
            self.scroll = self.cursor + 1 - h;
        }
    }

    pub(crate) fn move_by(&mut self, delta: isize, viewport_h: usize) {
        let n = self.visible_len();
        if n == 0 {
            self.cursor = 0;
            self.scroll = 0;
            return;
        }
        let cur = self.cursor as isize + delta;
        self.cursor = cur.clamp(0, (n - 1) as isize) as usize;
        self.adjust_scroll(viewport_h);
    }

    /// DOCKER-EXEC-PORTABLE-3：对齐目录列表的循环遍历（到底回首、到顶回末）。
    pub(crate) fn move_wrap(&mut self, delta: isize, viewport_h: usize) {
        let n = self.visible_len();
        if n == 0 {
            self.cursor = 0;
            self.scroll = 0;
            return;
        }
        self.cursor = (self.cursor as isize + delta).rem_euclid(n as isize) as usize;
        self.adjust_scroll(viewport_h);
    }

    /// DOCKER-UI-14：应用排序并保持当前高亮容器（对齐目录列表 `apply_sort`）。
    pub(crate) fn apply_sort(&mut self, spec: DockerSortSpec, viewport_h: usize) {
        let keep = self.selected().map(|c| (c.name, c.source));
        self.sort = Some(spec);
        sort_docker_containers(&mut self.containers, spec);
        if let Some((name, source)) = keep
            && let Some(idx) = self
                .containers
                .iter()
                .position(|c| c.name == name && c.source == source)
        {
            self.cursor = idx;
        }
        self.adjust_scroll(viewport_h);
    }
}

/// 容器名 + 镜像名联合过滤（DOCKER-UI-12，对齐目录列表 `filter_matches`：
/// glob `*`/`?` 与大小写不敏感子串）。
pub(crate) fn docker_filter_matches(c: &DockerContainer, pattern: &str) -> bool {
    crate::tab::filter_matches(pattern, &c.name) || crate::tab::filter_matches(pattern, &c.image)
}

/// DOCKER-UI-12：`/` 搜索 smart-case 子串匹配（对齐目录列表 `query_matches`），
/// 对 `容器名 (镜像名)` 展示文本匹配，同时覆盖容器名与镜像名。
pub(crate) fn search_match_container(c: &DockerContainer, query: &str) -> bool {
    let text = c.display_name();
    if query.chars().any(char::is_uppercase) {
        text.contains(query)
    } else {
        text.to_lowercase().contains(&query.to_lowercase())
    }
}

/// 复制键内容（DOCKER-CONTRACT §10.3）：`yy` 容器名、`yc` ID、`yn` 镜像名、`yf` docker://名。
pub(crate) fn docker_copy_value(
    c: &DockerContainer,
    key: char,
    full_id: bool,
) -> Option<(&'static str, String)> {
    let raw = match key {
        'y' => ("容器名", c.name.clone()),
        'c' => (
            "容器ID",
            if full_id {
                if c.id.is_empty() {
                    c.name.clone()
                } else {
                    c.id.clone()
                }
            } else {
                c.short_id()
            },
        ),
        'n' => ("镜像名", c.image.clone()),
        'f' => ("容器路径", format!("docker://{}", c.name)),
        _ => return None,
    };
    let sanitized = crate::remote::docker::sanitize_clipboard_text(&raw.1);
    Some((raw.0, sanitized))
}

/// 截断到显示宽度，超出加 `…`（不换行）。
pub(crate) fn truncate_width(text: &str, width: usize) -> String {
    use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};
    if width == 0 {
        return String::new();
    }
    if text.width() <= width {
        return text.to_owned();
    }
    let mut out = String::new();
    let mut used = 0usize;
    for c in text.chars() {
        let w = c.width().unwrap_or(0);
        if used + w + 1 > width {
            break;
        }
        out.push(c);
        used += w;
    }
    out.push('…');
    out
}

fn key_span(text: impl Into<String>) -> Span<'static> {
    Span::styled(text.into(), Style::new().fg(Color::Cyan))
}

fn value_span(text: impl Into<String>) -> Span<'static> {
    Span::styled(text.into(), Style::new().fg(Color::White))
}

fn dim_span(text: impl Into<String>) -> Span<'static> {
    Span::styled(text.into(), Style::new().fg(Color::DarkGray))
}

fn section_title(title: impl Into<String>) -> Line<'static> {
    Line::from(Span::styled(
        title.into(),
        Style::new().fg(Color::Yellow).add_modifier(Modifier::BOLD),
    ))
}

fn state_value_span(state: ContainerRunState, text: String) -> Span<'static> {
    let color = match state {
        ContainerRunState::Running => Color::Green,
        ContainerRunState::Stopped => Color::DarkGray,
        ContainerRunState::Other => Color::Yellow,
    };
    Span::styled(text, Style::new().fg(color))
}

fn header_field(key: &'static str, value: String, value_style: Style) -> Vec<Span<'static>> {
    vec![
        key_span(format!("{key}: ")),
        Span::styled(value, value_style),
    ]
}

fn join_header_fields(
    fields: Vec<Vec<Span<'static>>>,
    width: usize,
    single_column: bool,
) -> Vec<Line<'static>> {
    if single_column {
        return fields
            .into_iter()
            .map(|mut f| {
                let mut line = Vec::new();
                line.append(&mut f);
                Line::from(truncate_spans(line, width))
            })
            .collect();
    }
    let mut out = Vec::new();
    let mut it = fields.into_iter();
    while let Some(mut a) = it.next() {
        let mut spans = Vec::new();
        spans.append(&mut a);
        if let Some(mut b) = it.next() {
            spans.push(dim_span("  "));
            spans.append(&mut b);
        }
        out.push(Line::from(truncate_spans(spans, width)));
    }
    out
}

fn truncate_spans(spans: Vec<Span<'static>>, width: usize) -> Vec<Span<'static>> {
    use unicode_width::UnicodeWidthStr;
    if width == 0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut used = 0usize;
    for sp in spans {
        let text = sp.content.as_ref();
        let w = text.width();
        if used + w <= width {
            used += w;
            out.push(sp);
        } else {
            let remain = width.saturating_sub(used);
            if remain > 0 {
                let clipped = truncate_width(text, remain);
                out.push(Span::styled(clipped, sp.style));
            }
            break;
        }
    }
    out
}

fn mount_line_parts(m: &DockerMountInfo) -> Vec<Span<'static>> {
    vec![
        dim_span("  "),
        value_span(if m.source.is_empty() {
            "—"
        } else {
            &m.source
        }),
        dim_span(" → "),
        value_span(if m.target.is_empty() {
            "—"
        } else {
            &m.target
        }),
        dim_span("  "),
        key_span("type: "),
        value_span(if m.typ.is_empty() { "—" } else { &m.typ }),
        dim_span("  "),
        key_span("rw: "),
        value_span(if m.rw { "rw" } else { "ro" }),
    ]
}

fn port_line_parts(p: &DockerPortInfo) -> Vec<Span<'static>> {
    let host = if p.host_port.is_empty() {
        if p.host_ip.is_empty() {
            "—".to_owned()
        } else {
            p.host_ip.clone()
        }
    } else if p.host_ip.is_empty() {
        format!(":{}", p.host_port)
    } else {
        format!("{}:{}", p.host_ip, p.host_port)
    };
    vec![
        dim_span("  "),
        value_span(host),
        dim_span(" → "),
        value_span(format!("{}/{}", p.container_port, p.proto)),
    ]
}

fn network_line_parts(n: &DockerNetworkInfo) -> Vec<Span<'static>> {
    vec![
        dim_span("  "),
        value_span(if n.name.is_empty() { "—" } else { &n.name }),
        dim_span("  "),
        key_span("ip: "),
        value_span(if n.ip.is_empty() { "—" } else { &n.ip }),
        dim_span("  "),
        key_span("gw: "),
        value_span(if n.gateway.is_empty() {
            "—"
        } else {
            &n.gateway
        }),
    ]
}

/// 只读详情预览（DOCKER-CONTRACT §10.4）：头部字段 + 四个英文分区 + 前 3 截断 + 窄栏单列。
pub(crate) fn build_detail_lines(detail: &DockerContainerDetail, width: u16) -> Vec<Line<'static>> {
    let w = width.max(1) as usize;
    let single_column = w < 60;
    let mut lines: Vec<Line<'static>> = Vec::new();
    // 标题行：docker://<name>
    lines.push(Line::from(Span::styled(
        format!("docker://{}", detail.name),
        Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD),
    )));
    let size_text = detail
        .size_rw
        .map(|v| format_size(v.max(0) as u64))
        .unwrap_or_else(|| "—".to_owned());
    let created_text = if detail.created > 0 {
        crate::tab::format_mtime(detail.created as u64)
    } else {
        "—".to_owned()
    };
    let restart_text = if detail.restart_count > 0 {
        format!(
            "{} (restart_count {})",
            detail.restart_policy, detail.restart_count
        )
    } else if detail.restart_policy.is_empty() {
        "—".to_owned()
    } else {
        detail.restart_policy.clone()
    };
    let exit_text = detail
        .exit_code
        .map(|c| c.to_string())
        .unwrap_or_else(|| "—".to_owned());
    let cmd_text = if detail.command.is_empty() {
        "—".to_owned()
    } else {
        detail.command.clone()
    };
    let image_text = if detail.image.is_empty() {
        "—".to_owned()
    } else {
        detail.image.clone()
    };
    let status_text = match &detail.health {
        Some(h) if !h.is_empty() && h != "—" => {
            format!(
                "{} {} · {}",
                detail.run_state.icon(),
                detail.run_state.label(),
                h
            )
        }
        _ => format!("{} {}", detail.run_state.icon(), detail.run_state.label()),
    };
    let fields = vec![
        vec![
            key_span("status: "),
            state_value_span(detail.run_state, status_text),
        ],
        header_field("id", detail.short_id(), Style::new().fg(Color::White)),
        header_field("image", image_text, Style::new().fg(Color::White)),
        header_field("size", size_text, Style::new().fg(Color::White)),
        header_field("created", created_text, Style::new().fg(Color::White)),
        header_field("restart", restart_text, Style::new().fg(Color::White)),
        header_field("exit", exit_text, Style::new().fg(Color::White)),
        header_field("cmd", cmd_text, Style::new().fg(Color::White)),
    ];
    lines.extend(join_header_fields(fields, w, single_column));
    let cpu_text = detail
        .cpu_percent
        .map(|v| format!("{v:.1}%"))
        .unwrap_or_else(|| "—".to_owned());
    let mem_text = match (detail.mem_used, detail.mem_limit) {
        (Some(used), Some(limit)) if limit > 0 => {
            let pct = used as f64 / limit as f64 * 100.0;
            format!(
                "{} / {} ({:.0}%)",
                crate::tab::format_size(used),
                crate::tab::format_size(limit),
                pct
            )
        }
        (Some(used), _) => crate::tab::format_size(used),
        _ => "—".to_owned(),
    };
    let pids_text = detail
        .pids
        .map(|v| v.to_string())
        .unwrap_or_else(|| "—".to_owned());
    let oom_text = if detail.oom_killed { "1" } else { "0" };
    lines.push(Line::from(vec![
        key_span("cpu: "),
        value_span(cpu_text),
        dim_span("  ·  "),
        key_span("mem: "),
        value_span(mem_text),
        dim_span("  ·  "),
        key_span("pids: "),
        value_span(pids_text),
        dim_span("  ·  "),
        key_span("oom: "),
        value_span(oom_text.to_owned()),
        dim_span("  ·  "),
        key_span("restart: "),
        value_span(detail.restart_count.to_string()),
    ]));
    let net_rx = detail
        .net_rx_rate
        .map(|v| format!("{}/s", crate::tab::format_size(v)))
        .unwrap_or_else(|| "—".to_owned());
    let net_tx = detail
        .net_tx_rate
        .map(|v| format!("{}/s", crate::tab::format_size(v)))
        .unwrap_or_else(|| "—".to_owned());
    let blk_r = detail
        .blk_read_rate
        .map(|v| format!("{}/s", crate::tab::format_size(v)))
        .unwrap_or_else(|| "—".to_owned());
    let blk_w = detail
        .blk_write_rate
        .map(|v| format!("{}/s", crate::tab::format_size(v)))
        .unwrap_or_else(|| "—".to_owned());
    let throttled = detail.throttled.unwrap_or(0).to_string();
    lines.push(Line::from(vec![
        key_span("net: "),
        value_span(format!("↓{} ↑{}", net_rx, net_tx)),
        dim_span("  ·  "),
        key_span("blk: "),
        value_span(format!("r {} w {}", blk_r, blk_w)),
        dim_span("  ·  "),
        key_span("throttled: "),
        value_span(throttled),
    ]));
    lines.push(Line::from(""));

    let push_section =
        |lines: &mut Vec<Line<'static>>, title: String, entries: Vec<Vec<Span<'static>>>| {
            lines.push(section_title(title));
            if entries.is_empty() {
                lines.push(Line::from(vec![dim_span("  "), dim_span("—")]));
                return;
            }
            let total = entries.len();
            for mut e in entries.into_iter().take(3) {
                lines.push(Line::from(truncate_spans(
                    {
                        let mut v = Vec::new();
                        v.append(&mut e);
                        v
                    },
                    w,
                )));
            }
            if total > 3 {
                lines.push(Line::from(vec![
                    dim_span("  "),
                    dim_span(format!("… +{} more", total - 3)),
                ]));
            }
        };

    let mount_entries: Vec<Vec<Span<'static>>> =
        detail.mounts.iter().map(mount_line_parts).collect();
    push_section(
        &mut lines,
        format!("▸ Mounts ({})", detail.mounts.len()),
        mount_entries,
    );
    lines.push(Line::from(""));

    let port_entries: Vec<Vec<Span<'static>>> = detail.ports.iter().map(port_line_parts).collect();
    push_section(
        &mut lines,
        format!("▸ Ports ({})", detail.ports.len()),
        port_entries,
    );
    lines.push(Line::from(""));

    let net_entries: Vec<Vec<Span<'static>>> =
        detail.networks.iter().map(network_line_parts).collect();
    push_section(
        &mut lines,
        format!("▸ Networks ({})", detail.networks.len()),
        net_entries,
    );
    lines.push(Line::from(""));

    let log_tail: Vec<Vec<Span<'static>>> = detail
        .logs
        .iter()
        .rev()
        .take(5)
        .rev()
        .map(|l| vec![dim_span("  "), value_span(l.clone())])
        .collect();
    lines.push(section_title("▸ Logs (last 5 / 200)"));
    if log_tail.is_empty() {
        lines.push(Line::from(vec![dim_span("  "), dim_span("—")]));
    } else {
        for entry in log_tail {
            lines.push(Line::from(entry));
        }
    }
    // 窄栏不横向溢出：所有行（含标题与空分区占位）统一按显示宽度截断。
    lines
        .into_iter()
        .map(|mut line| {
            let spans = std::mem::take(&mut line.spans);
            line.spans = truncate_spans(spans, w);
            line
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote::docker::{ContainerRunState, DockerContainer};

    fn fixture(id: &str, name: &str, image: &str, state: ContainerRunState) -> DockerContainer {
        DockerContainer {
            name: name.to_owned(),
            id: id.to_owned(),
            status: "Up".to_owned(),
            image: image.to_owned(),
            created: 0,
            size_rw: Some(2048),
            run_state: state,
            source: ContainerSource::Regular,
        }
    }

    #[test]
    fn docker_ui_3_fuzzy_matches_name_and_image() {
        let c = fixture(
            "abcdef0123456789",
            "web-frontend",
            "nginx:latest",
            ContainerRunState::Running,
        );
        // DOCKER-UI-12：`=` 过滤对齐目录列表（glob/子串），`/` 搜索 smart-case。
        assert!(docker_filter_matches(&c, "web"));
        assert!(docker_filter_matches(&c, "NGINX"));
        assert!(docker_filter_matches(&c, "web-*"));
        assert!(!docker_filter_matches(&c, "zzz"));
        assert!(search_match_container(&c, "nginx"));
        assert!(
            !search_match_container(&c, "NGINX"),
            "smart-case 大写区分大小写"
        );
        assert!(!search_match_container(&c, "zzz"));
        let mut st = DockerListState::new(vec![c]);
        st.search = DockerSearchState::Input {
            query: "nginx".to_owned(),
        };
        // DOCKER-UI-12：搜索态不缩减列表，仅高亮/定位匹配项。
        assert_eq!(st.visible_len(), 1);
        assert_eq!(st.search_status("nginx"), (1, 1));
        assert_eq!(st.find_search_match("nginx", 0, true), Some(0));
        st.search = DockerSearchState::Normal {
            query: "absent".to_owned(),
        };
        assert_eq!(st.visible_len(), 1);
        assert_eq!(st.search_status("absent"), (0, 0));
        assert_eq!(st.find_search_match("absent", 0, true), None);
    }

    #[test]
    fn docker_ui_12_filter_realtime_glob_and_clear_preserves_cursor() {
        // DOCKER-UI-12：`=` 过滤 glob/子串实时生效，清除后按容器名恢复高亮。
        let mut st = DockerListState::new(vec![
            fixture("aaa", "alpha", "busybox:latest", ContainerRunState::Running),
            fixture("bbb", "beta", "alpine:3", ContainerRunState::Stopped),
            fixture("ccc", "gamma", "nginx:latest", ContainerRunState::Running),
        ]);
        st.search = DockerSearchState::FilterInput {
            query: "al".to_owned(),
        };
        assert_eq!(st.visible_indices(), vec![0, 1], "子串匹配名称/镜像");
        st.search = DockerSearchState::FilterInput {
            query: "g*".to_owned(),
        };
        assert_eq!(st.visible_indices(), vec![2], "glob 匹配容器名");
        assert_eq!(st.selected().unwrap().name, "gamma");
        st.clear_filter_preserve(10);
        assert_eq!(st.search, DockerSearchState::Off);
        assert_eq!(st.cursor, 2, "清除过滤按容器名恢复原高亮条目");
        // `/` 搜索态与 `=` 过滤态互不干扰。
        st.search = DockerSearchState::Normal {
            query: "beta".to_owned(),
        };
        assert_eq!(st.visible_indices(), vec![0, 1, 2], "搜索态不缩减列表");
        assert_eq!(st.search_status("beta"), (0, 1));
    }

    #[test]
    fn docker_ui_12_search_incsearch_navigation_and_cancel() {
        // DOCKER-UI-12：incsearch 从 origin 环绕定位、`n/N` 匹配导航、Esc 恢复。
        let mut st = DockerListState::new(vec![
            fixture("aaa", "alpha", "busybox:latest", ContainerRunState::Running),
            fixture("bbb", "beta", "alpine:3", ContainerRunState::Stopped),
            fixture("ccc", "gamma", "nginx:latest", ContainerRunState::Running),
        ]);
        st.cursor = 1;
        st.search_origin = 1;
        st.search = DockerSearchState::Input {
            query: "al".to_owned(),
        };
        let mut msg = None;
        crate::app::docker_ui_12_incsearch_jump(&mut st, 10, &mut msg);
        assert_eq!(st.cursor, 1, "输入 al 从 origin 定位首个匹配 beta");
        assert_eq!(st.visible_len(), 3, "搜索不缩减列表");
        assert_eq!(st.search_status("al"), (2, 2));
        assert_eq!(
            st.find_search_match("al", 2, true),
            Some(0),
            "n（从 beta+1）环绕到 alpha"
        );
        assert_eq!(
            st.find_search_match("al", 0, false),
            Some(0),
            "N（从 beta-1）到 alpha"
        );
        // 无匹配时回 origin 并提示。
        if let DockerSearchState::Input { query } = &mut st.search {
            *query = "zzz".to_owned();
        }
        crate::app::docker_ui_12_incsearch_jump(&mut st, 10, &mut msg);
        assert_eq!(st.cursor, 1);
        assert_eq!(msg.as_deref(), Some("无匹配"));
        st.cancel_search(10);
        assert_eq!(st.search, DockerSearchState::Off);
        assert_eq!(st.cursor, 1, "Esc 恢复进入搜索前光标");
    }

    #[test]
    fn docker_ui_3_copy_values_and_sanitize() {
        let c = fixture(
            "1234567890abcdef9999",
            "alpha",
            "busybox:latest",
            ContainerRunState::Stopped,
        );
        assert_eq!(docker_copy_value(&c, 'y', false).unwrap().1, "alpha");
        assert_eq!(docker_copy_value(&c, 'c', false).unwrap().1, "1234567890ab");
        assert_eq!(
            docker_copy_value(&c, 'c', true).unwrap().1,
            "1234567890abcdef9999"
        );
        assert_eq!(
            docker_copy_value(&c, 'n', false).unwrap().1,
            "busybox:latest"
        );
        assert_eq!(
            docker_copy_value(&c, 'f', false).unwrap().1,
            "docker://alpha"
        );
        let dirty = "a\u{1b}[31mred\u{1b}[0m\nb\tc";
        assert_eq!(
            crate::remote::docker::sanitize_clipboard_text(dirty),
            "ared b c"
        );
    }

    fn detail_fixture(
        n_mounts: usize,
        n_ports: usize,
        n_nets: usize,
        n_logs: usize,
    ) -> DockerContainerDetail {
        DockerContainerDetail {
            name: "web".to_owned(),
            id: "abcdef0123456789".to_owned(),
            status: "running".to_owned(),
            run_state: ContainerRunState::Running,
            image: "nginx:latest".to_owned(),
            created: 86_400,
            size_rw: Some(2048),
            restart_policy: "unless-stopped".to_owned(),
            restart_count: 2,
            exit_code: Some(0),
            command: "nginx -g daemon off;".to_owned(),
            mounts: (0..n_mounts)
                .map(|i| DockerMountInfo {
                    source: format!("/host/{i}"),
                    target: format!("/data/{i}"),
                    typ: "bind".to_owned(),
                    rw: i % 2 == 0,
                })
                .collect(),
            ports: (0..n_ports)
                .map(|i| DockerPortInfo {
                    host_ip: "0.0.0.0".to_owned(),
                    host_port: (8000 + i).to_string(),
                    container_port: 80,
                    proto: "tcp".to_owned(),
                })
                .collect(),
            networks: (0..n_nets)
                .map(|i| DockerNetworkInfo {
                    name: format!("net{i}"),
                    ip: format!("172.18.0.{i}"),
                    gateway: "172.18.0.1".to_owned(),
                })
                .collect(),
            logs: (0..n_logs)
                .map(|i| format!("2026-01-01T00:00:00Z line {i}"))
                .collect(),
            health: Some("healthy".to_owned()),
            oom_killed: false,
            cpu_percent: Some(2.3),
            mem_used: Some(128 * 1024 * 1024),
            mem_limit: Some(512 * 1024 * 1024),
            pids: Some(14),
            net_rx_rate: Some(12 * 1024),
            net_tx_rate: Some(3 * 1024),
            blk_read_rate: Some(1100 * 1024),
            blk_write_rate: Some(240 * 1024),
            throttled: Some(0),
        }
    }

    fn lines_text(lines: &[Line<'static>]) -> String {
        lines
            .iter()
            .map(|l| {
                l.spans
                    .iter()
                    .map(|s| s.content.as_ref())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn docker_ui_3_preview_sections_indent_and_truncation() {
        let detail = detail_fixture(5, 4, 2, 8);
        let lines = build_detail_lines(&detail, 100);
        let text = lines_text(&lines);
        assert!(text.contains("docker://web"));
        for h in [
            "status:", "id:", "image:", "size:", "created:", "restart:", "exit:", "cmd:",
        ] {
            assert!(text.contains(h), "missing header {h}: {text}");
        }
        assert!(text.contains("▸ Mounts (5)"));
        assert!(text.contains("▸ Ports (4)"));
        assert!(text.contains("▸ Networks (2)"));
        assert!(text.contains("▸ Logs (last 5 / 200)"));
        assert!(text.contains("… +2 more"), "前 3 条后截断: {text}");
        assert!(text.contains("… +1 more"));
        assert!(text.contains("  /host/0 → /data/0"));
        assert!(text.contains("type: bind"));
        assert!(text.contains("rw: rw"));
        assert!(text.contains("rw: ro"));
        assert!(text.contains("0.0.0.0:8000 → 80/tcp"));
        assert!(text.contains("ip: 172.18.0.0"));
        assert!(text.contains("gw: 172.18.0.1"));
        // 日志只显示最近 5 行。
        assert!(text.contains("line 7") && text.contains("line 3"));
        assert!(!text.contains("line 2"), "仅最近 5 行: {text}");
    }

    #[test]
    fn docker_ui_3_preview_empty_sections_and_narrow_single_column() {
        let detail = detail_fixture(0, 0, 0, 0);
        let wide = lines_text(&build_detail_lines(&detail, 100));
        assert!(wide.contains("▸ Mounts (0)"));
        assert!(wide.contains("▸ Ports (0)"));
        assert!(wide.contains("▸ Networks (0)"));
        assert!(wide.contains("—"));
        let narrow_lines = build_detail_lines(&detail, 40);
        let narrow = lines_text(&narrow_lines);
        // 窄栏每个 header 字段单独一行。
        for line in narrow_lines.iter().skip(1).take(8) {
            let t: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
            assert!(
                t.contains(':') || t.contains('—'),
                "narrow header line: {t}"
            );
        }
        assert!(narrow.contains("status:"));
        assert!(narrow.contains("cmd:"));
    }

    #[test]
    fn docker_ui_3_preview_styles_distinguish_keys_and_values_and_state() {
        let detail = detail_fixture(1, 1, 1, 1);
        let lines = build_detail_lines(&detail, 100);
        let header_fields_line = &lines[1];
        assert!(
            header_fields_line.spans.len() >= 4,
            "wide header has multiple fields"
        );
        let key_style = header_fields_line.spans[0].style;
        let value_style = header_fields_line.spans[1].style;
        assert_ne!(key_style, value_style, "字段名与值必须不同颜色/样式");
        // 状态颜色辅助 + 图标始终存在。
        let status_span = &lines[1].spans[1];
        assert!(status_span.content.contains("●"));
        assert_eq!(status_span.style.fg, Some(Color::Green));
    }

    #[test]
    fn docker_ui_3_list_nav_search_clamp_and_action_results() {
        let mut st = DockerListState::new(vec![
            fixture("aaa", "alpha", "busybox:latest", ContainerRunState::Running),
            fixture("bbb", "beta", "alpine:3", ContainerRunState::Stopped),
            fixture("ccc", "gamma", "nginx:latest", ContainerRunState::Running),
        ]);
        st.move_by(1, 2);
        assert_eq!(st.cursor, 1);
        st.move_by(10, 2);
        assert_eq!(st.cursor, 2);
        assert_eq!(st.visible_len(), 3);
        st.search = DockerSearchState::Input {
            query: "nginx".to_owned(),
        };
        st.cursor = 0;
        assert_eq!(st.visible_len(), 3, "搜索态不缩减列表");
        assert_eq!(st.find_search_match("nginx", 0, true), Some(2));
        assert_eq!(st.search_status("nginx"), (0, 1));
        st.cursor = 2;
        assert_eq!(st.search_status("nginx"), (1, 1));
        st.cursor = 0;
        st.search = DockerSearchState::Normal {
            query: "a".to_owned(),
        };
        assert_eq!(st.visible_len(), 3);
        assert_eq!(st.search_status("a"), (1, 3));
        st.search = DockerSearchState::Normal {
            query: "no-such".to_owned(),
        };
        assert_eq!(st.visible_len(), 3);
        assert_eq!(st.search_status("no-such"), (0, 0));

        let mut stop = DockerListState::new(vec![
            fixture("aaa", "alpha", "busybox:latest", ContainerRunState::Running),
            fixture("bbb", "beta", "alpine:3", ContainerRunState::Running),
        ]);
        stop.cursor = 1;
        apply_docker_action_result(&mut stop, DockerConfirmAction::Stop, "beta");
        assert_eq!(stop.containers[1].run_state, ContainerRunState::Stopped);
        apply_docker_action_result(&mut stop, DockerConfirmAction::Restart, "beta");
        assert_eq!(stop.containers[1].run_state, ContainerRunState::Running);
        apply_docker_action_result(&mut stop, DockerConfirmAction::StopDelete, "beta");
        assert_eq!(stop.containers.len(), 1);
        assert_eq!(stop.cursor, 0, "删除后钳制光标");
    }

    #[test]
    fn docker_ui_3_preview_narrow_never_overflows_and_states_have_icons_colors() {
        for state in [
            ContainerRunState::Running,
            ContainerRunState::Stopped,
            ContainerRunState::Other,
        ] {
            let mut detail = detail_fixture(4, 4, 4, 4);
            detail.run_state = state;
            detail.name = "a-very-long-container-name-that-would-overflow".to_owned();
            let lines = build_detail_lines(&detail, 30);
            for line in &lines {
                let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
                let width = unicode_width::UnicodeWidthStr::width(text.as_str());
                assert!(width <= 30, "窄栏溢出 {width}: {text}");
            }
            let text = lines_text(&lines);
            assert!(text.contains(state.icon()));
            assert!(text.contains(state.label()));
        }
    }
}
