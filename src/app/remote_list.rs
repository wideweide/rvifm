//! REMOTE-CONTRACT：远端列表（`:remote` 配置管理视图）的状态、过滤与排序。
//! 纯状态/纯函数，便于 TestBackend 与确定性单测覆盖。

use crate::remote::config::RemoteListItem;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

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
}

impl RemoteSearchState {
    pub(crate) fn is_input(&self) -> bool {
        matches!(self, Self::Input { .. })
    }

    pub(crate) fn query(&self) -> Option<&str> {
        match self {
            Self::Off => None,
            Self::Input { query } | Self::Normal { query } => Some(query),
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

    pub(crate) fn visible_indices(&self) -> Vec<usize> {
        let q = self
            .search
            .query()
            .map(str::trim)
            .filter(|q| !q.is_empty())
            .map(|q| q.to_lowercase());
        let Some(q) = q else {
            return (0..self.items.len()).collect();
        };
        self.items
            .iter()
            .enumerate()
            .filter(|(_, it)| {
                let hay = format!(
                    "{} {} {} {}",
                    it.display_name(),
                    it.host,
                    it.source.label(),
                    it.user.as_deref().unwrap_or("")
                )
                .to_lowercase();
                hay.contains(&q)
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub(crate) fn search_status(&self) -> (usize, usize) {
        let total = self.visible_indices().len();
        if total == 0 {
            (0, 0)
        } else {
            (self.cursor.saturating_add(1).min(total), total)
        }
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
}

/// 远端列表按键结果（由 mod.rs 执行需要 AppState 的进入远端动作）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RemoteKeyOutcome {
    None,
    Close,
    EnterSortDialog,
    EnterRemote(String),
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

/// REMOTE-CONTRACT §5.2/§5.3：S1 输入态与 S2 Normal 导航键位。
pub(crate) fn remote_select_key(
    list: &mut RemoteListState,
    msg: &mut Option<String>,
    key: KeyEvent,
    viewport_h: u16,
) -> RemoteKeyOutcome {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    if key.kind != KeyEventKind::Press {
        return RemoteKeyOutcome::None;
    }
    if list.search.is_input() {
        match key.code {
            KeyCode::Esc => {
                list.search = RemoteSearchState::Normal {
                    query: list.search.query().unwrap_or("").to_owned(),
                };
                return RemoteKeyOutcome::None;
            }
            KeyCode::Char('c') if ctrl => return RemoteKeyOutcome::Close,
            KeyCode::Backspace => {
                if let RemoteSearchState::Input { query } = &mut list.search {
                    query.pop();
                }
                list.cursor = 0;
                list.scroll = 0;
                return RemoteKeyOutcome::None;
            }
            KeyCode::Up | KeyCode::Char('k') if ctrl => {
                move_cursor(list, -1);
                return RemoteKeyOutcome::None;
            }
            KeyCode::Down | KeyCode::Char('j') if ctrl => {
                move_cursor(list, 1);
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
                return list
                    .selected()
                    .map(|it| RemoteKeyOutcome::EnterRemote(it.name.clone()))
                    .unwrap_or_else(|| {
                        *msg = Some("remote: 无匹配条目".to_owned());
                        RemoteKeyOutcome::None
                    });
            }
            KeyCode::Char(c) if !ctrl => {
                if let RemoteSearchState::Input { query } = &mut list.search {
                    query.push(c);
                }
                list.cursor = 0;
                list.scroll = 0;
                return RemoteKeyOutcome::None;
            }
            _ => return RemoteKeyOutcome::None,
        }
    }
    // S2：数字前缀 / g 前缀与目录列表同源。
    if let KeyCode::Char(c @ '0'..='9') = key.code
        && !ctrl
    {
        if list.g_pending {
            list.g_pending = false;
        }
        let digit = (c as u8 - b'0') as usize;
        list.count = Some(
            list.count
                .unwrap_or(0)
                .saturating_mul(10)
                .saturating_add(digit),
        );
        return RemoteKeyOutcome::None;
    }
    let count = list.count.take().unwrap_or(1).max(1);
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
                jump_to(list, count.saturating_sub(1), viewport_h);
            } else {
                list.g_pending = true;
                list.count = None;
            }
        }
        KeyCode::Char('G') if !ctrl => jump_to(list, count.saturating_sub(1), viewport_h),
        KeyCode::Char('d') if ctrl => {
            let half = (viewport_h.saturating_sub(1) / 2).max(1) as isize;
            move_cursor(list, half);
        }
        KeyCode::Char('u') if ctrl => {
            let half = (viewport_h.saturating_sub(1) / 2).max(1) as isize;
            move_cursor(list, -half);
        }
        KeyCode::Char('/') if !ctrl => {
            let query = list.search.query().unwrap_or("").to_owned();
            list.search = RemoteSearchState::Input { query };
            list.cursor = 0;
            list.scroll = 0;
        }
        KeyCode::Char('n') | KeyCode::Char('N') if !ctrl => {
            let total = list.visible_indices().len();
            if total > 0 {
                let forward = key.code == KeyCode::Char('n');
                let step = count as isize * if forward { 1 } else { -1 };
                list.cursor = ((list.cursor as isize + step).rem_euclid(total as isize)) as usize;
            } else {
                *msg = Some("remote: 未设置搜索词（先用 / 搜索）".to_owned());
            }
        }
        KeyCode::Char('S') if !ctrl => return RemoteKeyOutcome::EnterSortDialog,
        KeyCode::Char('l') | KeyCode::Enter => {
            return list
                .selected()
                .map(|it| RemoteKeyOutcome::EnterRemote(it.name.clone()))
                .unwrap_or(RemoteKeyOutcome::None);
        }
        KeyCode::Char(':') if !ctrl => {
            *msg = Some("remote: 已忽略 : 命令，请先 Esc 退出远端列表".to_owned());
        }
        KeyCode::Char('c') if ctrl => return RemoteKeyOutcome::Close,
        KeyCode::Char('h') | KeyCode::Left | KeyCode::Esc => return RemoteKeyOutcome::Close,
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
    fn remote_list_search_filters_name_ip_source_user() {
        let mut st = RemoteListState::new(vec![
            item("prod", "10.0.0.1", None, RemoteSource::Toml),
            item("10.0.0.2", "10.0.0.2", None, RemoteSource::Temp),
        ]);
        st.search = RemoteSearchState::Input {
            query: "temp".to_owned(),
        };
        assert_eq!(st.visible_indices(), vec![0]);
        st.search = RemoteSearchState::Input {
            query: "10.0.0.1".to_owned(),
        };
        assert_eq!(st.visible_indices(), vec![1]);
    }
}
