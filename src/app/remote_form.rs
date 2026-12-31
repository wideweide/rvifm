//! REMOTE-CONTRACT §7：远端新增/编辑表单（基于通用 `crate::app::form` 组件）。

use crate::app::form::{FormRow, FormState};
use crate::app::remote_list::RemoteYankBuffer;
use crate::remote::config::{RemoteListItem, RemoteSource};
use crate::remote::config_write::{RemoteConfigEdit, SaveTarget};

pub(crate) use crate::app::form::FormOutcome;

pub(crate) const FIELD_COUNT: usize = 9;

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
pub(crate) struct RemoteFormState {
    pub form: FormState,
    pub mode: FormMode,
    /// 编辑时的原名称与原来源（用于定位与来源提示）。
    pub original: Option<(String, RemoteSource)>,
}

impl RemoteFormState {
    pub(crate) fn blank() -> Self {
        Self::build(
            std::array::from_fn(|_| String::new()),
            &[],
            FormMode::Add,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)] // 表单预填字段与 RemoteEntry 一一对应
    fn build(
        fields: [String; FIELD_COUNT],
        sources: &[RemoteSource],
        mode: FormMode,
        original: Option<(String, RemoteSource)>,
    ) -> Self {
        let initial_pos = fields[0].chars().count();
        let mut rows: Vec<FormRow> = FIELD_LABELS
            .iter()
            .zip(fields)
            .map(|(label, value)| FormRow::Input { label, value })
            .collect();
        for (i, target) in TARGETS.iter().enumerate() {
            rows.push(FormRow::Toggle {
                label: if i == 0 { "保存目标" } else { "" },
                text: TARGET_LABELS[i],
                checked: sources.iter().any(|s| {
                    matches!(
                        (s, target),
                        (RemoteSource::Toml, SaveTarget::Toml)
                            | (RemoteSource::Ssh, SaveTarget::Ssh)
                    )
                }),
            });
        }
        let mut form = FormState::new(rows);
        form.pos = initial_pos; // 打开表单时光标在别名末尾
        Self {
            form,
            mode,
            original,
        }
    }

    pub(crate) fn field(&self, idx: usize) -> &str {
        match self.form.rows.get(idx) {
            Some(FormRow::Input { value, .. }) => value.as_str(),
            _ => "",
        }
    }

    /// `p`：从内部配置缓冲预填，按缓冲持久来源集合预选目标；无缓冲则空白新增。
    pub(crate) fn from_yank(buf: Option<&RemoteYankBuffer>) -> Self {
        match buf.and_then(|b| b.items.first()) {
            None => Self::blank(),
            Some(first) => {
                let mut fields: [String; FIELD_COUNT] = std::array::from_fn(|_| String::new());
                fields[0] = if buf.is_some_and(|b| b.items.len() > 1) {
                    String::new()
                } else {
                    first.alias.clone().unwrap_or_default()
                };
                fields[1] = first.host.clone();
                fields[2] = first.entry.port.map_or_else(String::new, |p| p.to_string());
                fields[3] = first.user.clone().unwrap_or_default();
                fields[4] = first
                    .entry
                    .key
                    .as_ref()
                    .map_or_else(String::new, |p| p.display().to_string());
                fields[5] = first
                    .entry
                    .root
                    .as_ref()
                    .map_or_else(String::new, |p| p.display().to_string());
                fields[6] = first.entry.protocol.clone().unwrap_or_default();
                fields[7] = first.entry.strict_host_key.clone().unwrap_or_default();
                fields[8] = first
                    .entry
                    .known_hosts
                    .map_or_else(String::new, |b| b.to_string());
                let sources: Vec<RemoteSource> = buf
                    .map(|b| b.sources.iter().copied().collect())
                    .unwrap_or_default();
                Self::build(fields, &sources, FormMode::Add, None)
            }
        }
    }

    /// `e`：编辑当前条目，预填完整字段并按来源预选目标；`temp` 不预选。
    pub(crate) fn from_item(item: &RemoteListItem) -> Self {
        let fields = [
            item.alias.clone().unwrap_or_else(|| item.name.clone()),
            item.host.clone(),
            item.entry.port.map_or_else(String::new, |p| p.to_string()),
            item.user.clone().unwrap_or_default(),
            item.entry
                .key
                .as_ref()
                .map_or_else(String::new, |p| p.display().to_string()),
            item.entry
                .root
                .as_ref()
                .map_or_else(String::new, |p| p.display().to_string()),
            item.entry.protocol.clone().unwrap_or_default(),
            item.entry.strict_host_key.clone().unwrap_or_default(),
            item.entry
                .known_hosts
                .map_or_else(String::new, |b| b.to_string()),
        ];
        Self::build(
            fields,
            &[item.source],
            FormMode::Edit,
            Some((item.name.clone(), item.source)),
        )
    }

    pub(crate) fn to_edit(&self) -> Result<RemoteConfigEdit, String> {
        let name = self.field(0).trim().to_owned();
        let host = self.field(1).trim().to_owned();
        if name.is_empty() || host.is_empty() {
            return Err("remote: 别名与主机/IP 均为必填".to_owned());
        }
        let targets: std::collections::BTreeSet<SaveTarget> = TARGETS
            .iter()
            .enumerate()
            .filter(|(i, _)| self.form.checked(FIELD_COUNT + i))
            .map(|(_, t)| *t)
            .collect();
        if targets.is_empty() {
            return Err("remote: 请至少选择一个保存目标".to_owned());
        }
        let port = self.field(2).trim();
        let port = if port.is_empty() {
            None
        } else {
            Some(
                port.parse::<u16>()
                    .map_err(|_| "remote: 端口须为 1-65535 的数字".to_owned())?,
            )
        };
        let known_hosts = match self.field(8).trim() {
            "" => None,
            "true" => Some(true),
            "false" => Some(false),
            _ => return Err("remote: known_hosts 仅支持 true/false 或留空".to_owned()),
        };
        let opt = |i: usize| {
            let s = self.field(i).trim();
            (!s.is_empty()).then(|| s.to_owned())
        };
        let protocol = opt(6);
        let is_phone = protocol.as_deref().is_some_and(|p| {
            matches!(
                p,
                crate::remote::adb::PROTOCOL_ADB | crate::remote::mtp::PROTOCOL_MTP
            )
        });
        if let Some(p) = protocol.as_deref()
            && !matches!(
                p,
                "sftp"
                    | "ftp"
                    | "webdav"
                    | crate::remote::adb::PROTOCOL_ADB
                    | crate::remote::mtp::PROTOCOL_MTP
            )
        {
            return Err("remote: 协议仅支持 sftp / ftp / webdav / adb / mtp".to_owned());
        }
        if is_phone && targets.contains(&SaveTarget::Ssh) {
            return Err("remote: 手机 adb/mtp 协议仅支持保存到 remotes.toml".to_owned());
        }
        if protocol.as_deref() == Some(crate::remote::mtp::PROTOCOL_MTP)
            && self.field(5).trim().is_empty()
        {
            return Err("remote: MTP 条目须填写初始路径（挂载绝对路径）".to_owned());
        }
        Ok(RemoteConfigEdit {
            name,
            host,
            port,
            user: opt(3),
            key: opt(4).map(std::path::PathBuf::from),
            root: opt(5).map(std::path::PathBuf::from),
            protocol,
            strict_host_key: opt(7),
            known_hosts,
            targets,
        })
    }

    pub(crate) fn handle_key(
        &mut self,
        key: ratatui::crossterm::event::KeyEvent,
        msg: &mut Option<String>,
    ) -> FormOutcome {
        match self.form.handle_key(key) {
            FormOutcome::Submit => match self.to_edit() {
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
                    FormOutcome::Submit
                }
                Err(e) => {
                    *msg = Some(e);
                    FormOutcome::None
                }
            },
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn form_normal_insert_layers_and_cancel() {
        let mut f = RemoteFormState::blank();
        let mut msg = None;
        assert_eq!(
            f.handle_key(key(KeyCode::Esc), &mut msg),
            FormOutcome::Cancel
        );
        assert_eq!(
            f.handle_key(key(KeyCode::Char('i')), &mut msg),
            FormOutcome::None
        );
        assert!(f.form.insert);
        for c in "jk-d".chars() {
            f.handle_key(key(KeyCode::Char(c)), &mut msg);
        }
        assert_eq!(f.field(0), "jk-d", "Insert 态 j/k/d 均为字面输入");
        assert_eq!(
            f.handle_key(key(KeyCode::Esc), &mut msg),
            FormOutcome::ExitInsert
        );
        assert!(!f.form.insert);
        assert_eq!(
            f.handle_key(key(KeyCode::Char('h')), &mut msg),
            FormOutcome::None
        );
        assert_eq!(
            f.handle_key(key(KeyCode::Char('x')), &mut msg),
            FormOutcome::None
        );
        assert_eq!(f.field(0), "jk-", "Normal h 左移后 x 删除光标处字符");
        assert_eq!(
            f.handle_key(key(KeyCode::Char('d')), &mut msg),
            FormOutcome::None
        );
        assert_eq!(f.field(0), "", "Normal d 清空当前字段");
    }

    #[test]
    fn phone_remote_4_form_accepts_adb_mtp_and_rejects_ssh_target() {
        let mut f = RemoteFormState::blank();
        let mut msg = None;
        // 填别名、主机、协议 adb，勾选 remotes.toml
        for (row, text) in [(0, "Pixel"), (1, "emulator-5554"), (6, "adb")] {
            f.form.cursor = row;
            f.form.pos = 0;
            f.handle_key(key(KeyCode::Char('i')), &mut msg);
            for c in text.chars() {
                f.handle_key(key(KeyCode::Char(c)), &mut msg);
            }
            f.handle_key(key(KeyCode::Esc), &mut msg);
        }
        f.form.toggle(FIELD_COUNT);
        let edit = f.to_edit().unwrap();
        assert_eq!(edit.protocol.as_deref(), Some("adb"));
        assert_eq!(
            edit.targets,
            std::collections::BTreeSet::from([SaveTarget::Toml])
        );

        // 手机协议不允许写 ~/.ssh/config
        f.form.toggle(FIELD_COUNT + 1);
        assert!(
            f.to_edit()
                .unwrap_err()
                .contains("仅支持保存到 remotes.toml")
        );

        // mtp 必须有 root 初始路径
        f.form.toggle(FIELD_COUNT + 1);
        f.form.cursor = 6;
        f.handle_key(key(KeyCode::Char('c')), &mut msg);
        for c in "mtp".chars() {
            f.handle_key(key(KeyCode::Char(c)), &mut msg);
        }
        assert!(f.to_edit().unwrap_err().contains("MTP 条目须填写初始路径"));
    }
}
