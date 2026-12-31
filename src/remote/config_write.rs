//! REMOTE-CONTRACT §7：远端配置文件的写入与删除（行级外科编辑，保留其它条目与注释）。
//!
//! 纯函数 + 文件 I/O，不依赖 TUI；返回被改文件的原始内容快照供全局撤销栈还原。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::config::{RemoteListItem, RemoteSource};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SaveTarget {
    Toml,
    Ssh,
}

impl SaveTarget {
    pub fn label(self) -> &'static str {
        match self {
            Self::Toml => "remotes.toml",
            Self::Ssh => "~/.ssh/config",
        }
    }
}

/// 待保存的远端配置（字段为 `None` 时不写入/移除该项）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemoteConfigEdit {
    pub name: String,
    pub host: String,
    pub port: Option<u16>,
    pub user: Option<String>,
    pub key: Option<PathBuf>,
    pub root: Option<PathBuf>,
    pub protocol: Option<String>,
    pub strict_host_key: Option<String>,
    pub known_hosts: Option<bool>,
    pub targets: BTreeSet<SaveTarget>,
}

/// 被改写文件的原始内容（`None` = 原文件不存在，撤销即删除）。
pub type OriginalFiles = Vec<(PathBuf, Option<Vec<u8>>)>;

fn read_original(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("读取 {} 失败: {e}", path.display())),
    }
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("创建目录 {} 失败: {e}", parent.display()))?;
    }
    let tmp = path.with_extension("rvifm.tmp");
    std::fs::write(&tmp, bytes).map_err(|e| format!("写入 {} 失败: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("替换 {} 失败: {e}", path.display())
    })
}

fn toml_quote(s: &str) -> String {
    toml::Value::String(s.to_owned()).to_string()
}

/// 在 TOML 文本中追加或更新 `[<name>]` 表，保留其它表与注释。
pub fn apply_edit_toml(text: &str, edit: &RemoteConfigEdit) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let header = format!("[{}]", edit.name);
    let mut start = None;
    let mut end = lines.len();
    for (i, line) in lines.iter().enumerate() {
        let t = line.trim();
        if t == header {
            start = Some(i);
            continue;
        }
        if start.is_some() && t.starts_with('[') && t.ends_with(']') {
            end = i;
            break;
        }
    }
    // PHONE-REMOTE：adb/mtp 条目仅写适用字段；host 保留以兼容 load_remotes_toml。
    let phone = edit.protocol.as_deref().is_some_and(|p| {
        matches!(
            p,
            crate::remote::adb::PROTOCOL_ADB | crate::remote::mtp::PROTOCOL_MTP
        )
    });
    let mut body = vec![format!("host = {}", toml_quote(&edit.host))];
    if !phone {
        if let Some(port) = edit.port {
            body.push(format!("port = {port}"));
        }
        if let Some(user) = edit.user.as_deref().filter(|s| !s.is_empty()) {
            body.push(format!("user = {}", toml_quote(user)));
        }
        if let Some(key) = edit.key.as_ref() {
            body.push(format!("key = {}", toml_quote(&key.display().to_string())));
        }
    }
    if let Some(root) = edit.root.as_ref() {
        body.push(format!(
            "root = {}",
            toml_quote(&root.display().to_string())
        ));
    }
    if let Some(protocol) = edit.protocol.as_deref().filter(|s| !s.is_empty()) {
        body.push(format!("protocol = {}", toml_quote(protocol)));
    }
    if !phone {
        if let Some(known_hosts) = edit.known_hosts {
            body.push(format!("known_hosts = {known_hosts}"));
        }
        if let Some(strict) = edit.strict_host_key.as_deref().filter(|s| !s.is_empty()) {
            body.push(format!("strict_host_key = {}", toml_quote(strict)));
        }
    }
    let mut out: Vec<String> = Vec::new();
    match start {
        Some(s) => {
            out.extend(lines[..s].iter().map(|l| (*l).to_owned()));
            out.push(header);
            out.extend(body);
            if end < lines.len() {
                out.extend(lines[end..].iter().map(|l| (*l).to_owned()));
            }
        }
        None => {
            if !text.is_empty() && !text.ends_with('\n') {
                out.push(String::new());
            }
            out.extend(lines.iter().map(|l| (*l).to_owned()));
            out.push(String::new());
            out.push(header);
            out.extend(body);
        }
    }
    let mut result = out.join("\n");
    if !result.is_empty() {
        result.push('\n');
    }
    result
}

/// 在 ssh config 文本中追加或更新 `Host <alias>` 块，保留 ProxyJump 与其它块/注释。
pub fn apply_edit_ssh(text: &str, edit: &RemoteConfigEdit) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut start = None;
    let mut end = lines.len();
    for (i, line) in lines.iter().enumerate() {
        let t = line.trim();
        let is_directive = t.split_once([' ', '\t']);
        if let Some((key, value)) = is_directive
            && key.eq_ignore_ascii_case("host")
            && value.split_whitespace().any(|a| a == edit.name)
        {
            start = Some(i);
            continue;
        }
        if start.is_some()
            && is_directive.is_some_and(|(key, _)| {
                key.eq_ignore_ascii_case("host") || key.eq_ignore_ascii_case("match")
            })
        {
            end = i;
            break;
        }
    }
    let mut body = vec![format!("Host {}", edit.name)];
    if edit.host != edit.name {
        body.push(format!("  HostName {}", edit.host));
    }
    if let Some(user) = edit.user.as_deref().filter(|s| !s.is_empty()) {
        body.push(format!("  User {user}"));
    }
    if let Some(port) = edit.port {
        body.push(format!("  Port {port}"));
    }
    let mut out: Vec<String> = Vec::new();
    match start {
        Some(s) => {
            out.extend(lines[..s].iter().map(|l| (*l).to_owned()));
            // 保留原块中 ProxyJump 等透传指令（表单不覆盖它们）。
            for line in &lines[s..end] {
                let t = line.trim();
                if let Some((key, _)) = t.split_once([' ', '\t'])
                    && key.eq_ignore_ascii_case("proxyjump")
                {
                    out.push((*line).to_owned());
                }
            }
            out.extend(body);
            if end < lines.len() {
                out.extend(lines[end..].iter().map(|l| (*l).to_owned()));
            }
        }
        None => {
            if !text.is_empty() && !text.ends_with('\n') {
                out.push(String::new());
            }
            out.extend(lines.iter().map(|l| (*l).to_owned()));
            out.push(String::new());
            out.extend(body);
        }
    }
    let mut result = out.join("\n");
    if !result.is_empty() {
        result.push('\n');
    }
    result
}

/// 写入配置并返回被改文件的原始快照（全部校验通过后才落盘；失败回滚已写文件）。
pub fn write_remote_config(
    toml_path: &Path,
    ssh_path: &Path,
    edit: &RemoteConfigEdit,
) -> Result<OriginalFiles, String> {
    if edit.name.trim().is_empty() || edit.host.trim().is_empty() {
        return Err("remote: 别名与主机/IP 均为必填".to_owned());
    }
    if edit.targets.is_empty() {
        return Err("remote: 请至少选择一个保存目标".to_owned());
    }
    let mut planned: Vec<(PathBuf, Option<Vec<u8>>, Vec<u8>)> = Vec::new();
    let orig_toml = read_original(toml_path)?;
    let orig_ssh = read_original(ssh_path)?;
    if edit.targets.contains(&SaveTarget::Toml) {
        let text = String::from_utf8_lossy(orig_toml.as_deref().unwrap_or(b"")).into_owned();
        let next = apply_edit_toml(&text, edit);
        if next.parse::<toml::Table>().is_err() {
            return Err("remote: 生成的 remotes.toml 不是合法 TOML".to_owned());
        }
        planned.push((toml_path.to_path_buf(), orig_toml, next.into_bytes()));
    }
    if edit.targets.contains(&SaveTarget::Ssh) {
        let text = String::from_utf8_lossy(orig_ssh.as_deref().unwrap_or(b"")).into_owned();
        let next = apply_edit_ssh(&text, edit);
        planned.push((ssh_path.to_path_buf(), orig_ssh, next.into_bytes()));
    }
    let mut originals: OriginalFiles = Vec::new();
    for (path, orig, bytes) in &planned {
        if let Err(e) = atomic_write(path, bytes) {
            // 回滚此前已写入的目标（半完成状态不留盘）。
            for (p, o) in originals {
                match o {
                    Some(b) => {
                        let _ = atomic_write(&p, &b);
                    }
                    None => {
                        let _ = std::fs::remove_file(&p);
                    }
                }
            }
            return Err(e);
        }
        originals.push((path.clone(), orig.clone()));
    }
    Ok(originals)
}

/// 从 TOML 文本移除 `[<name>]` 表，保留其它表与注释。
pub fn remove_toml_section(text: &str, name: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let header = format!("[{}]", name);
    let mut start = None;
    let mut end = lines.len();
    for (i, line) in lines.iter().enumerate() {
        let t = line.trim();
        if t == header {
            start = Some(i);
            continue;
        }
        if start.is_some() && t.starts_with('[') && t.ends_with(']') {
            end = i;
            break;
        }
    }
    let Some(s) = start else {
        return text.to_owned();
    };
    let mut out: Vec<&str> = lines[..s].to_vec();
    out.extend(&lines[end..]);
    let mut result = out.join("\n");
    if !result.is_empty() {
        result.push('\n');
    }
    result
}

/// 从 ssh config 文本移除 `Host <alias>` 块，保留其它块与注释。
pub fn remove_ssh_block(text: &str, alias: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut start = None;
    let mut end = lines.len();
    for (i, line) in lines.iter().enumerate() {
        let t = line.trim();
        let is_directive = t.split_once([' ', '\t']);
        if let Some((key, value)) = is_directive
            && key.eq_ignore_ascii_case("host")
            && value.split_whitespace().any(|a| a == alias)
        {
            start = Some(i);
            continue;
        }
        if start.is_some()
            && is_directive.is_some_and(|(key, _)| {
                key.eq_ignore_ascii_case("host") || key.eq_ignore_ascii_case("match")
            })
        {
            end = i;
            break;
        }
    }
    let Some(s) = start else {
        return text.to_owned();
    };
    let mut out: Vec<&str> = lines[..s].to_vec();
    out.extend(&lines[end..]);
    let mut result = out.join("\n");
    if !result.is_empty() {
        result.push('\n');
    }
    result
}

/// 删除所选条目的来源配置（仅本地配置；`temp` 仅内存移除），返回原始快照供撤销。
pub fn delete_remote_config(
    toml_path: &Path,
    ssh_path: &Path,
    items: &[RemoteListItem],
) -> Result<OriginalFiles, String> {
    let orig_toml = read_original(toml_path)?;
    let orig_ssh = read_original(ssh_path)?;
    let mut next_toml = String::from_utf8_lossy(orig_toml.as_deref().unwrap_or(b"")).into_owned();
    let mut next_ssh = String::from_utf8_lossy(orig_ssh.as_deref().unwrap_or(b"")).into_owned();
    let mut touched_toml = false;
    let mut touched_ssh = false;
    for it in items {
        match it.source {
            RemoteSource::Toml => {
                next_toml = remove_toml_section(&next_toml, &it.name);
                touched_toml = true;
            }
            RemoteSource::Ssh => {
                next_ssh = remove_ssh_block(&next_ssh, &it.name);
                touched_ssh = true;
            }
            RemoteSource::Temp | RemoteSource::Adb | RemoteSource::Mtp => {}
        }
    }
    let mut originals = Vec::new();
    if touched_toml {
        atomic_write(toml_path, next_toml.as_bytes())?;
        originals.push((toml_path.to_path_buf(), orig_toml));
    }
    if touched_ssh {
        atomic_write(ssh_path, next_ssh.as_bytes())?;
        originals.push((ssh_path.to_path_buf(), orig_ssh));
    }
    Ok(originals)
}

/// 撤销：按原始字节快照还原被改/被删文件（`None` = 删除原本不存在的文件）。
pub fn restore_original_files(files: &[(PathBuf, Option<Vec<u8>>)]) -> Result<(), String> {
    for (path, original) in files {
        match original {
            Some(bytes) => atomic_write(path, bytes)?,
            None => {
                if let Err(e) = std::fs::remove_file(path)
                    && e.kind() != std::io::ErrorKind::NotFound
                {
                    return Err(format!("撤销删除 {} 失败: {e}", path.display()));
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_edit_toml_updates_named_section_and_preserves_others() {
        let text = "# header\n[alpha]\nhost = \"1.1.1.1\"\n\n[beta]\nhost = \"2.2.2.2\"\n";
        let edit = RemoteConfigEdit {
            name: "alpha".to_owned(),
            host: "10.0.0.1".to_owned(),
            port: Some(2222),
            user: Some("deploy".to_owned()),
            ..RemoteConfigEdit::default()
        };
        let next = apply_edit_toml(text, &edit);
        assert!(next.contains("# header"));
        assert!(next.contains("[beta]\nhost = \"2.2.2.2\""));
        assert!(next.contains("[alpha]\nhost = \"10.0.0.1\"\nport = 2222\nuser = \"deploy\""));
        assert!(next.parse::<toml::Table>().is_ok());
        let removed = remove_toml_section(&next, "alpha");
        assert!(!removed.contains("[alpha]"));
        assert!(removed.contains("[beta]"));
    }

    #[test]
    fn apply_edit_ssh_preserves_proxyjump_and_other_blocks() {
        let text =
            "Host jump\n  HostName 5.5.5.5\n\nHost prod\n  HostName 1.1.1.1\n  ProxyJump jump\n";
        let edit = RemoteConfigEdit {
            name: "prod".to_owned(),
            host: "10.0.0.2".to_owned(),
            port: Some(2200),
            user: Some("ops".to_owned()),
            ..RemoteConfigEdit::default()
        };
        let next = apply_edit_ssh(text, &edit);
        assert!(next.contains("Host jump"));
        assert!(next.contains("ProxyJump jump"));
        assert!(next.contains("HostName 10.0.0.2"));
        assert!(next.contains("User ops"));
        assert!(next.contains("Port 2200"));
        let removed = remove_ssh_block(&next, "prod");
        assert!(!removed.contains("Host prod"));
        assert!(removed.contains("Host jump"));
    }

    #[test]
    fn write_and_restore_remote_config_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let toml = tmp.path().join("remotes.toml");
        let ssh = tmp.path().join("ssh_config");
        let mut edit = RemoteConfigEdit {
            name: "dev".to_owned(),
            host: "10.0.0.9".to_owned(),
            ..RemoteConfigEdit::default()
        };
        edit.targets.insert(SaveTarget::Toml);
        edit.targets.insert(SaveTarget::Ssh);
        let originals = write_remote_config(&toml, &ssh, &edit).unwrap();
        assert_eq!(originals.len(), 2);
        assert!(toml.exists() && ssh.exists());
        assert!(std::fs::read_to_string(&toml).unwrap().contains("[dev]"));
        assert!(std::fs::read_to_string(&ssh).unwrap().contains("Host dev"));
        restore_original_files(&originals).unwrap();
        assert!(!toml.exists() && !ssh.exists());
    }

    #[test]
    fn phone_remote_4_apply_edit_toml_writes_only_applicable_fields() {
        let edit = RemoteConfigEdit {
            name: "phone".to_owned(),
            host: "/run/user/1000/gvfs/mtp:host=Google_Pixel_7".to_owned(),
            root: Some(std::path::PathBuf::from(
                "/run/user/1000/gvfs/mtp:host=Google_Pixel_7",
            )),
            protocol: Some("mtp".to_owned()),
            port: Some(22),
            user: Some("root".to_owned()),
            known_hosts: Some(false),
            ..Default::default()
        };
        let next = apply_edit_toml("", &edit);
        assert!(next.parse::<toml::Table>().is_ok(), "{next}");
        assert!(next.contains("protocol = \"mtp\""), "{next}");
        assert!(next.contains("root = "), "{next}");
        assert!(!next.contains("port ="), "{next}");
        assert!(!next.contains("user ="), "{next}");
        assert!(!next.contains("known_hosts ="), "{next}");
        let parsed = crate::remote::config::parse_remotes_toml(&next);
        assert_eq!(
            parsed.get("phone").unwrap().protocol.as_deref(),
            Some("mtp")
        );
    }
}
