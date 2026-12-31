//! REMOTE-CONTRACT §7：远端列表新增/编辑表单（文本输入优先，居中弹窗）。

use std::collections::BTreeSet;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::app::remote_list::RemoteYankBuffer;
use crate::remote::config::{RemoteListItem, RemoteSource};
use crate::remote::config_write::{RemoteConfigEdit, SaveTarget};

const FIELD_COUNT: usize = 9;

pub(crate) const FIELD_LABELS: [&str; FIELD_COUNT] = [
    "别名/名称",
    "主机/IP",
    "端口",
    "用户",
    "密钥",
    "初始路径",
    "协议",
    "主机密钥策略",
    "known_hosts",
];

pub(crate) const TARGET_LABELS: [&str; 2] = ["remotes.toml", "~/.ssh/config"];
pub(crate) const TARGETS: [SaveTarget; 2] = [SaveTarget::Toml, SaveTarget::Ssh];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FormMode {
    Add,
    Edit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FormOutcome {
    Stay,
    Cancel,
    Submit(RemoteConfigEdit),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RemoteFormState {
    pub fields: [String; FIELD_COUNT],
    pub field_cursor: usize,
    pub pos: usize,
    pub target_focus: bool,
    pub target_cursor: usize,
    pub targets: BTreeSet<SaveTarget>,
    pub mode: FormMode,
    /// 编辑时的原名称与原来源（用于定位与来源提示）。
    pub original: Option<(String, RemoteSource)>,
}

impl RemoteFormState {
    pub(crate) fn blank() -> Self {
        Self {
            fields: std::array::from_fn(|_| String::new()),
            field_cursor: 0,
            pos: 0,
            target_focus: false,
            target_cursor: 0,
            targets: BTreeSet::new(),
            mode: FormMode::Add,
            original: None,
        }
    }

    fn set(&mut self, idx: usize, value: String) {
        self.fields[idx] = value;
    }

    #[allow(clippy::too_many_arguments)] // 表单预填字段与 RemoteEntry 一一对应
    fn from_entry(
        name: &str,
        host: &str,
        port: Option<u16>,
        user: Option<&str>,
        key: Option<&std::path::Path>,
        root: Option<&std::path::Path>,
        protocol: Option<&str>,
        strict_host_key: Option<&str>,
        known_hosts: Option<bool>,
        sources: &BTreeSet<RemoteSource>,
        mode: FormMode,
        original: Option<(String, RemoteSource)>,
    ) -> Self {
        let mut f = Self::blank();
        f.mode = mode;
        f.original = original;
        f.set(0, name.to_owned());
        f.set(1, host.to_owned());
        if let Some(p) = port {
            f.set(2, p.to_string());
        }
        if let Some(u) = user {
            f.set(3, u.to_owned());
        }
        if let Some(k) = key {
            f.set(4, k.display().to_string());
        }
        if let Some(r) = root {
            f.set(5, r.display().to_string());
        }
        if let Some(p) = protocol {
            f.set(6, p.to_owned());
        }
        if let Some(s) = strict_host_key {
            f.set(7, s.to_owned());
        }
        if let Some(b) = known_hosts {
            f.set(8, b.to_string());
        }
        for s in sources {
            match s {
                RemoteSource::Toml => {
                    f.targets.insert(SaveTarget::Toml);
                }
                RemoteSource::Ssh => {
                    f.targets.insert(SaveTarget::Ssh);
                }
                RemoteSource::Temp => {}
            }
        }
        f.pos = f.fields[0].chars().count();
        f
    }

    /// `p`：从内部配置缓冲预填，按缓冲持久来源集合预选目标；无缓冲则空白新增。
    pub(crate) fn from_yank(buf: Option<&RemoteYankBuffer>) -> Self {
        match buf {
            None => Self::blank(),
            Some(buf) => match buf.items.first() {
                None => Self::blank(),
                Some(first) => {
                    let mut f = Self::from_entry(
                        first.alias.as_deref().unwrap_or(""),
                        &first.host,
                        first.entry.port,
                        first.user.as_deref(),
                        first.entry.key.as_deref(),
                        first.entry.root.as_deref(),
                        first.entry.protocol.as_deref(),
                        first.entry.strict_host_key.as_deref(),
                        first.entry.known_hosts,
                        &buf.sources,
                        FormMode::Add,
                        None,
                    );
                    // 多条复制时默认不预填单条别名，避免覆盖意图。
                    if buf.items.len() > 1 {
                        f.set(0, String::new());
                        f.field_cursor = 0;
                        f.pos = 0;
                    }
                    f
                }
            },
        }
    }

    /// `e`：编辑当前条目，预填完整字段并按来源预选目标；`temp` 不预选。
    pub(crate) fn from_item(item: &RemoteListItem) -> Self {
        let mut sources = BTreeSet::new();
        sources.insert(item.source);
        Self::from_entry(
            item.alias.as_deref().unwrap_or(&item.name),
            &item.host,
            item.entry.port,
            item.user.as_deref(),
            item.entry.key.as_deref(),
            item.entry.root.as_deref(),
            item.entry.protocol.as_deref(),
            item.entry.strict_host_key.as_deref(),
            item.entry.known_hosts,
            &sources,
            FormMode::Edit,
            Some((item.name.clone(), item.source)),
        )
    }

    pub(crate) fn to_edit(&self) -> Result<RemoteConfigEdit, String> {
        let name = self.fields[0].trim().to_owned();
        let host = self.fields[1].trim().to_owned();
        if name.is_empty() || host.is_empty() {
            return Err("remote: 别名与主机/IP 均为必填".to_owned());
        }
        if self.targets.is_empty() {
            return Err("remote: 请至少选择一个保存目标".to_owned());
        }
        let port = self.fields[2].trim();
        let port = if port.is_empty() {
            None
        } else {
            Some(
                port.parse::<u16>()
                    .map_err(|_| "remote: 端口须为 1-65535 的数字".to_owned())?,
            )
        };
        let known_hosts = match self.fields[8].trim() {
            "" => None,
            "true" => Some(true),
            "false" => Some(false),
            _ => return Err("remote: known_hosts 仅支持 true/false 或留空".to_owned()),
        };
        let opt = |i: usize| {
            let s = self.fields[i].trim();
            (!s.is_empty()).then(|| s.to_owned())
        };
        Ok(RemoteConfigEdit {
            name,
            host,
            port,
            user: opt(3),
            key: opt(4).map(std::path::PathBuf::from),
            root: opt(5).map(std::path::PathBuf::from),
            protocol: opt(6),
            strict_host_key: opt(7),
            known_hosts,
            targets: self.targets.clone(),
        })
    }

    fn edit_current_char(&mut self, c: char) {
        let chars: Vec<char> = self.fields[self.field_cursor].chars().collect();
        let mut next = chars[..self.pos].to_vec();
        next.push(c);
        next.extend_from_slice(&chars[self.pos..]);
        self.pos += 1;
        self.fields[self.field_cursor] = next.into_iter().collect();
    }

    fn backspace(&mut self) {
        if self.pos == 0 {
            return;
        }
        let chars: Vec<char> = self.fields[self.field_cursor].chars().collect();
        let mut next = chars[..self.pos - 1].to_vec();
        next.extend_from_slice(&chars[self.pos..]);
        self.pos -= 1;
        self.fields[self.field_cursor] = next.into_iter().collect();
    }

    /// REMOTE-CONTRACT §7.2：文本输入优先；`j/k` 仅在保存目标区移动。
    pub(crate) fn handle_key(&mut self, key: KeyEvent, msg: &mut Option<String>) -> FormOutcome {
        if key.kind != KeyEventKind::Press {
            return FormOutcome::Stay;
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if key.code == KeyCode::Esc || (ctrl && key.code == KeyCode::Char('c')) {
            return FormOutcome::Cancel;
        }
        if key.code == KeyCode::Enter {
            return match self.to_edit() {
                Ok(edit) => {
                    if edit.targets.contains(&SaveTarget::Ssh)
                        && (edit.key.is_some()
                            || edit.root.is_some()
                            || edit.protocol.is_some()
                            || edit.strict_host_key.is_some()
                            || edit.known_hosts.is_some())
                    {
                        *msg = Some(
                            "remote: 部分字段仅 remotes.toml 支持，~/.ssh/config 仅保存 Host/HostName/User/Port"
                                .to_owned(),
                        );
                    }
                    FormOutcome::Submit(edit)
                }
                Err(e) => {
                    *msg = Some(e);
                    FormOutcome::Stay
                }
            };
        }
        if self.target_focus {
            match key.code {
                KeyCode::Char('j') | KeyCode::Down => {
                    self.target_cursor = (self.target_cursor + 1).min(TARGETS.len() - 1);
                }
                KeyCode::Char('k') | KeyCode::Up => {
                    self.target_cursor = self.target_cursor.saturating_sub(1);
                }
                KeyCode::Char(' ') => {
                    let t = TARGETS[self.target_cursor];
                    if !self.targets.remove(&t) {
                        self.targets.insert(t);
                    }
                }
                KeyCode::Tab | KeyCode::BackTab => {
                    self.target_focus = false;
                }
                _ => {}
            }
            return FormOutcome::Stay;
        }
        match key.code {
            KeyCode::Up => {
                self.field_cursor = self.field_cursor.saturating_sub(1);
                self.pos = 0;
            }
            KeyCode::Down => {
                self.field_cursor = (self.field_cursor + 1).min(FIELD_COUNT - 1);
                self.pos = 0;
            }
            KeyCode::Tab => {
                if self.field_cursor + 1 < FIELD_COUNT {
                    self.field_cursor += 1;
                    self.pos = 0;
                } else {
                    self.target_focus = true;
                }
            }
            KeyCode::BackTab => {
                if self.field_cursor > 0 {
                    self.field_cursor -= 1;
                    self.pos = 0;
                } else {
                    self.target_focus = true;
                }
            }
            KeyCode::Left | KeyCode::Char('b') if ctrl || key.code == KeyCode::Left => {
                self.pos = self.pos.saturating_sub(1);
            }
            KeyCode::Right | KeyCode::Char('f') if ctrl || key.code == KeyCode::Right => {
                self.pos = (self.pos + 1).min(self.fields[self.field_cursor].chars().count());
            }
            KeyCode::Home => self.pos = 0,
            KeyCode::End => self.pos = self.fields[self.field_cursor].chars().count(),
            KeyCode::Backspace => self.backspace(),
            KeyCode::Delete => {
                let chars: Vec<char> = self.fields[self.field_cursor].chars().collect();
                if self.pos < chars.len() {
                    let mut next = chars[..self.pos].to_vec();
                    next.extend_from_slice(&chars[self.pos + 1..]);
                    self.fields[self.field_cursor] = next.into_iter().collect();
                }
            }
            KeyCode::Char(c) if !ctrl => self.edit_current_char(c),
            _ => {}
        }
        FormOutcome::Stay
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn form_accepts_jk_in_alias_field_and_space_in_targets() {
        let mut f = RemoteFormState::blank();
        let mut msg = None;
        for c in "jk-prod".chars() {
            assert_eq!(
                f.handle_key(key(KeyCode::Char(c)), &mut msg),
                FormOutcome::Stay
            );
        }
        assert_eq!(f.fields[0], "jk-prod");
        // Tab 到最后一个字段后再 Tab 进目标区。
        for _ in 0..FIELD_COUNT {
            f.handle_key(key(KeyCode::Tab), &mut msg);
        }
        assert!(f.target_focus);
        f.handle_key(key(KeyCode::Char(' ')), &mut msg);
        assert!(f.targets.contains(&SaveTarget::Toml));
        f.handle_key(key(KeyCode::Char('j')), &mut msg);
        f.handle_key(key(KeyCode::Char(' ')), &mut msg);
        assert!(f.targets.contains(&SaveTarget::Ssh));
    }

    #[test]
    fn form_validation_requires_name_host_and_target() {
        let mut f = RemoteFormState::blank();
        let mut msg = None;
        assert!(matches!(
            f.handle_key(key(KeyCode::Enter), &mut msg),
            FormOutcome::Stay
        ));
        assert!(msg.is_some());
    }
}
