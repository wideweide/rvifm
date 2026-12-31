//! M19-4：远端配置来源——remotes.toml（优先）与 ~/.ssh/config Host 别名。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::sftp::SftpParams;

/// remotes.toml 中单个远端的连接参数。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemoteEntry {
    pub host: String,
    pub port: Option<u16>,
    pub user: Option<String>,
    /// 密钥路径（~ 展开为 HOME）。
    pub key: Option<PathBuf>,
    /// 连接后的初始路径（缺省 /）。
    pub root: Option<PathBuf>,
    /// M22-2：跳过 known_hosts 校验（安全默认 false = 校验）。
    /// remotes.toml 里显式 `known_hosts = false` 才跳过。
    pub known_hosts: Option<bool>,
    /// M39-4：首连主机密钥策略（`strict_host_key = ask|accept|no`；缺省
    /// ask——TOFU 改为交互确认）。
    pub strict_host_key: Option<String>,
    /// M39-4：ProxyJump 跳板（`host[:port]`；仅 ssh config 透传，SIMPLIFIED）。
    pub proxy_jump: Option<String>,
    /// FTP-WEBDAV：协议类型（`protocol = "ftp" | "webdav"`；缺省 SFTP）。
    pub protocol: Option<String>,
}

impl RemoteEntry {
    /// 构造 SFTP 连接参数（user 缺省当前用户；key 展开 ~）。
    /// M39-4：strict_host_key 三态 + ProxyJump 透传；`known_hosts = false`
    /// 与 `strict_host_key = "no"` 等效（均跳过校验）。
    pub fn to_params(&self, name: &str) -> super::sftp::SftpParams {
        let strict = self
            .strict_host_key
            .as_deref()
            .and_then(crate::remote::sftp::StrictHostKey::parse)
            .unwrap_or_default();
        SftpParams {
            host: self.host.clone(),
            port: self.port.unwrap_or(22),
            user: self.user.clone().unwrap_or_else(super::sftp::default_user),
            key_path: self.key.as_ref().map(|k| expand_tilde(k)),
            key_path_raw: Some(
                self.key
                    .clone()
                    .map(|k| k.display().to_string())
                    .unwrap_or_default(),
            ),
            name: name.to_owned(),
            root: self.root.clone(),
            skip_host_key_check: self.known_hosts == Some(false)
                || strict == crate::remote::sftp::StrictHostKey::No,
            strict_host_key: strict,
            accept_new_host_key: false,
            proxy_jump: self.proxy_jump.clone(),
        }
    }

    /// FTP-WEBDAV：FTP 连接参数（protocol = "ftp" 条目）。
    pub fn to_ftp_params(&self) -> super::ftp::FtpParams {
        super::ftp::FtpParams {
            host: self.host.clone(),
            port: self.port.unwrap_or(21),
            user: self.user.clone().unwrap_or_else(|| "anonymous".to_owned()),
            password: None, // FTP 口令经 AskPass 流程注入（SIMPLIFIED：remotes.toml 不存明文口令）
            root: self.root.clone(),
        }
    }

    /// FTP-WEBDAV：带口令的 FTP 参数（AskPass 注入后调用）。
    pub fn to_ftp_params_with_password(&self, password: &str) -> super::ftp::FtpParams {
        let mut p = self.to_ftp_params();
        p.password = Some(password.to_owned());
        p
    }

    /// FTP-WEBDAV：WebDAV 连接参数（protocol = "webdav" 条目）。
    pub fn to_webdav_params(&self, name: &str) -> super::webdav::WebDavParams {
        super::webdav::WebDavParams {
            host: self.host.clone(),
            port: self.port.unwrap_or(80),
            user: self.user.clone().unwrap_or_default(),
            password: None, // 同 FTP：口令经 AskPass 注入
            root: self.root.clone().unwrap_or_else(|| PathBuf::from("/")),
            name: name.to_owned(),
        }
    }
}

/// ~ 展开为 HOME（其余原样）。
pub fn expand_tilde(p: &Path) -> PathBuf {
    if let Some(rest) = p.to_str().and_then(|s| s.strip_prefix("~/"))
        && let Ok(home) = std::env::var("HOME")
    {
        return PathBuf::from(format!("{home}/{rest}"));
    }
    p.to_path_buf()
}

/// 从 TOML 文本解析 `[<name>]` 表（纯函数便于测试）。
pub fn parse_remotes_toml(text: &str) -> BTreeMap<String, RemoteEntry> {
    let mut out = BTreeMap::new();
    let Ok(value) = text.parse::<toml::Table>() else {
        return out;
    };
    for (name, item) in value {
        let Some(table) = item.as_table() else {
            continue;
        };
        let Some(host) = table.get("host").and_then(|v| v.as_str()) else {
            continue; // 无 host 的条目跳过
        };
        out.insert(
            name.clone(),
            RemoteEntry {
                host: host.to_owned(),
                port: table
                    .get("port")
                    .and_then(|v| v.as_integer())
                    .map(|p| p as u16),
                user: table.get("user").and_then(|v| v.as_str()).map(String::from),
                key: table.get("key").and_then(|v| v.as_str()).map(PathBuf::from),
                root: table
                    .get("root")
                    .and_then(|v| v.as_str())
                    .map(PathBuf::from),
                known_hosts: table.get("known_hosts").and_then(|v| v.as_bool()),
                strict_host_key: table
                    .get("strict_host_key")
                    .and_then(|v| v.as_str())
                    .map(String::from),
                proxy_jump: None, // 仅 ssh config 透传（SIMPLIFIED）
                protocol: table
                    .get("protocol")
                    .and_then(|v| v.as_str())
                    .map(String::from),
            },
        );
    }
    out
}

/// remotes.toml：`[<name>]` 表（host 必填；port/user/key/root 可选）。
pub fn load_remotes_toml(path: &Path) -> BTreeMap<String, RemoteEntry> {
    std::fs::read_to_string(path)
        .map(|text| parse_remotes_toml(&text))
        .unwrap_or_default()
}

/// ~/.ssh/config 的 Host 别名（跳过通配模式 `*`/`?`；Match 后的 Host 行
/// 视为条件块，SIMPLIFIED：不做 Match 语义，仅收集裸 Host 行的别名）。
pub fn parse_ssh_config_aliases(path: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut aliases = Vec::new();
    let mut in_match = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let Some((key, value)) = line
            .split_once(' ')
            .or_else(|| line.split_once('\t').map(|(k, v)| (k, v.trim_start())))
        else {
            if line.eq_ignore_ascii_case("match") {
                in_match = true;
            }
            continue;
        };
        let key_l = key.to_lowercase();
        if key_l == "match" {
            in_match = true;
            continue;
        }
        if key_l == "host" {
            if !in_match {
                for alias in value.split_whitespace() {
                    if !alias.contains('*') && !alias.contains('?') {
                        aliases.push(alias.to_owned());
                    }
                }
            }
            in_match = false;
            continue;
        }
        // 其他指令重置 Match 状态（Match 块只到下一个指令）。
        in_match = false;
    }
    aliases
}

/// M39-4：~/.ssh/config 单 Host 块关键字段（透传解析；SIMPLIFIED——不做
/// Match 通配语义，取首个含该别名的裸 Host 块）。
pub struct SshHostFields {
    pub hostname: Option<String>,
    pub port: Option<u16>,
    pub user: Option<String>,
    pub proxy_jump: Option<String>,
}

/// 解析 `~/.ssh/config` 中 `alias` 所在块的字段（`ProxyJump` 仅透传，
/// `ProxyCommand` 不支持——SIMPLIFIED）。
pub fn ssh_config_host_fields(path: &Path, alias: &str) -> Option<SshHostFields> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut fields = SshHostFields {
        hostname: None,
        port: None,
        user: None,
        proxy_jump: None,
    };
    let mut hit = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let Some((key, value)) = line
            .split_once(' ')
            .or_else(|| line.split_once('\t').map(|(k, v)| (k, v.trim_start())))
        else {
            continue;
        };
        let key_l = key.to_lowercase();
        if key_l == "host" {
            if hit {
                break; // 已命中的块结束（下一个 Host 行）
            }
            hit = value.split_whitespace().any(|a| a == alias);
            continue;
        }
        if hit && let Some(v) = Some(value.trim().to_owned()) {
            match key_l.as_str() {
                "hostname" => fields.hostname = Some(v),
                "port" => fields.port = v.parse().ok(),
                "user" => fields.user = Some(v),
                "proxyjump" => fields.proxy_jump = Some(v),
                _ => {}
            }
        }
    }
    hit.then_some(fields)
}

/// 合并配置：remotes.toml 覆盖同名 ssh config 别名；ssh config 别名缺省
/// host=别名本身（sshd 按配置解析），root 缺省 /。M39-4：ssh config 块的
/// Hostname/Port/User/ProxyJump 透传。返回按名排序的表。
pub fn resolve_all(remotes_path: &Path, ssh_config_path: &Path) -> BTreeMap<String, RemoteEntry> {
    let mut out = load_remotes_toml(remotes_path);
    for alias in parse_ssh_config_aliases(ssh_config_path) {
        out.entry(alias.clone()).or_insert_with(|| {
            let f = ssh_config_host_fields(ssh_config_path, &alias);
            RemoteEntry {
                host: f
                    .as_ref()
                    .and_then(|x| x.hostname.clone())
                    .unwrap_or_else(|| alias.clone()),
                port: f.as_ref().and_then(|x| x.port),
                user: f.as_ref().and_then(|x| x.user.clone()),
                key: None,
                root: None,
                known_hosts: None,
                strict_host_key: None,
                proxy_jump: f.and_then(|x| x.proxy_jump),
                protocol: None, // ssh config 别名缺省 SFTP
            }
        });
    }
    out
}

/// REMOTE-CONTRACT §2/§14：远端列表条目的来源
/// （优先级 `Toml > Ssh > Temp > Adb > Mtp`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RemoteSource {
    Toml,
    Ssh,
    Temp,
    Adb,
    Mtp,
}

impl RemoteSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::Toml => "toml",
            Self::Ssh => "ssh",
            Self::Temp => "temp",
            Self::Adb => "adb",
            Self::Mtp => "mtp",
        }
    }

    /// 来源排序键（对应契约 §3.1 / §14.1）。
    pub fn rank(self) -> u8 {
        match self {
            Self::Toml => 0,
            Self::Ssh => 1,
            Self::Temp => 2,
            Self::Adb => 3,
            Self::Mtp => 4,
        }
    }

    /// 是否为可持久化的配置文件来源（`yy` 缓冲与表单预选目标口径）。
    pub fn is_persistent(self) -> bool {
        matches!(self, Self::Toml | Self::Ssh)
    }
}

/// REMOTE-CONTRACT §2/§3：远端列表中的一条配置记录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteListItem {
    pub name: String,
    pub alias: Option<String>,
    pub host: String,
    pub port: Option<u16>,
    pub user: Option<String>,
    pub source: RemoteSource,
    pub entry: RemoteEntry,
    /// 会话内临时连接是否与本条持久配置同名（仅标记，不新增重复行）。
    pub temp_connected: bool,
}

impl RemoteListItem {
    pub fn display_name(&self) -> &str {
        self.alias.as_deref().unwrap_or(&self.host)
    }

    /// 契约 §3.1 端口比较用有效端口（缺省按协议默认）。
    pub fn effective_port(&self) -> u16 {
        self.port.unwrap_or(match self.entry.protocol.as_deref() {
            Some("ftp") => 21,
            Some("webdav") => 80,
            _ => 22,
        })
    }
}

/// 合并三来源为远端列表条目：`toml` > `ssh` > `temp`，同名去重；
/// `temps` 为会话内 `:remote user@ip` 产生的临时连接（name 为临时键）。
pub fn resolve_all_items(
    remotes_path: &Path,
    ssh_config_path: &Path,
    temps: &[(String, RemoteEntry)],
    phones: &[RemoteListItem],
) -> Vec<RemoteListItem> {
    let mut out: Vec<RemoteListItem> = Vec::new();
    let toml_entries = load_remotes_toml(remotes_path);
    for (name, entry) in &toml_entries {
        out.push(RemoteListItem {
            name: name.clone(),
            alias: Some(name.clone()),
            host: entry.host.clone(),
            port: entry.port,
            user: entry.user.clone(),
            source: RemoteSource::Toml,
            entry: entry.clone(),
            temp_connected: false,
        });
    }
    for alias in parse_ssh_config_aliases(ssh_config_path) {
        if toml_entries.contains_key(&alias) {
            continue;
        }
        let f = ssh_config_host_fields(ssh_config_path, &alias);
        let host = f
            .as_ref()
            .and_then(|x| x.hostname.clone())
            .unwrap_or_else(|| alias.clone());
        let entry = RemoteEntry {
            host: host.clone(),
            port: f.as_ref().and_then(|x| x.port),
            user: f.as_ref().and_then(|x| x.user.clone()),
            key: None,
            root: None,
            known_hosts: None,
            strict_host_key: None,
            proxy_jump: f.and_then(|x| x.proxy_jump),
            protocol: None,
        };
        out.push(RemoteListItem {
            name: alias.clone(),
            alias: Some(alias),
            host,
            port: entry.port,
            user: entry.user.clone(),
            source: RemoteSource::Ssh,
            entry,
            temp_connected: false,
        });
    }
    for (name, entry) in temps {
        if let Some(existing) = out
            .iter_mut()
            .find(|x| x.name == *name || x.host == entry.host)
        {
            existing.temp_connected = true;
            continue;
        }
        out.push(RemoteListItem {
            name: name.clone(),
            alias: None,
            host: entry.host.clone(),
            port: entry.port,
            user: entry.user.clone(),
            source: RemoteSource::Temp,
            entry: entry.clone(),
            temp_connected: true,
        });
    }
    // PHONE-REMOTE：自动发现的 adb / mtp 条目优先级最低；与已有配置同名或同 host 时不重复。
    for phone in phones {
        if out
            .iter()
            .any(|x| x.name == phone.name || x.host == phone.host)
        {
            continue;
        }
        out.push(phone.clone());
    }
    out.sort_by(|a, b| {
        a.display_name()
            .to_lowercase()
            .cmp(&b.display_name().to_lowercase())
    });
    out
}

/// REMOTE-CONTRACT §9：解析 `:remote <user>@<host>[:<port>]` 临时连接规格。
/// 含 `@` 一律视为临时连接；不含 `@` 时仅当已知表中无同名持久条目才视为临时连接。
/// 返回 `(列表键, RemoteEntry)`，列表键 = host（无别名）。
pub fn parse_temp_remote_spec(
    spec: &str,
    known: &std::collections::BTreeMap<String, RemoteEntry>,
) -> Option<(String, RemoteEntry)> {
    let spec = spec.trim();
    if spec.is_empty() {
        return None;
    }
    let (user, hostport, explicit_user) = match spec.split_once('@') {
        Some((u, h)) => {
            let u = u.trim();
            if u.is_empty() {
                return None;
            }
            (Some(u.to_owned()), h.trim(), true)
        }
        None => (None, spec, false),
    };
    let (host, port) = if let Some(rest) = hostport.strip_prefix('[')
        && let Some((inner, tail)) = rest.split_once(']')
    {
        let port = tail.strip_prefix(':').and_then(|p| p.parse::<u16>().ok());
        (inner.to_owned(), port)
    } else if let Some((h, p)) = hostport.rsplit_once(':') {
        (h.to_owned(), p.parse::<u16>().ok())
    } else {
        (hostport.to_owned(), None)
    };
    if host.is_empty() || hostport.contains(':') && port.is_none() && !hostport.starts_with('[') {
        return None;
    }
    if !explicit_user && known.contains_key(&host) {
        return None;
    }
    Some((
        host.clone(),
        RemoteEntry {
            host,
            port,
            user,
            ..RemoteEntry::default()
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_temp_remote_spec_covers_user_host_port_and_collisions() {
        let mut known = std::collections::BTreeMap::new();
        known.insert(
            "prod".to_owned(),
            RemoteEntry {
                host: "10.0.0.1".to_owned(),
                ..RemoteEntry::default()
            },
        );
        let (key, entry) = parse_temp_remote_spec("ops@10.0.0.7:2222", &known).unwrap();
        assert_eq!(key, "10.0.0.7");
        assert_eq!(entry.host, "10.0.0.7");
        assert_eq!(entry.port, Some(2222));
        assert_eq!(entry.user.as_deref(), Some("ops"));
        let (_, entry) = parse_temp_remote_spec("[::1]:2200", &known).unwrap();
        assert_eq!(entry.host, "::1");
        assert_eq!(entry.port, Some(2200));
        assert!(parse_temp_remote_spec("prod", &known).is_none());
        assert!(parse_temp_remote_spec("ops@prod", &known).is_some());
        // 持久条目的 host 与别名不同：按 host 连接视为临时连接（不覆盖 prod 别名）。
        assert!(parse_temp_remote_spec("10.0.0.1", &known).is_some());
    }

    #[test]
    fn resolve_all_items_merges_three_sources_with_priority() {
        let tmp = tempfile::tempdir().unwrap();
        let remotes = tmp.path().join("remotes.toml");
        let ssh = tmp.path().join("ssh_config");
        std::fs::write(
            &remotes,
            "[prod]\nhost = \"10.0.0.1\"\nport = 2222\n[toml_only]\nhost = \"10.0.0.9\"\n",
        )
        .unwrap();
        std::fs::write(
            &ssh,
            "Host prod\n  HostName 10.0.0.99\n  User admin\nHost dev\n  HostName 10.0.0.2\n  Port 2200\n",
        )
        .unwrap();
        let temps = vec![
            (
                "10.0.0.3".to_owned(),
                RemoteEntry {
                    host: "10.0.0.3".to_owned(),
                    ..RemoteEntry::default()
                },
            ),
            (
                "prod".to_owned(),
                RemoteEntry {
                    host: "10.0.0.1".to_owned(),
                    ..RemoteEntry::default()
                },
            ),
        ];
        let items = resolve_all_items(&remotes, &ssh, &temps, &[]);
        assert_eq!(items.len(), 4);
        let prod = items.iter().find(|i| i.name == "prod").unwrap();
        assert_eq!(prod.source, RemoteSource::Toml);
        assert_eq!(prod.host, "10.0.0.1");
        assert!(prod.temp_connected);
        let dev = items.iter().find(|i| i.name == "dev").unwrap();
        assert_eq!(dev.source, RemoteSource::Ssh);
        assert_eq!(dev.host, "10.0.0.2");
        let tmp_item = items
            .iter()
            .find(|i| i.source == RemoteSource::Temp)
            .unwrap();
        assert_eq!(tmp_item.name, "10.0.0.3");
        assert_eq!(tmp_item.alias, None);
    }

    #[test]
    fn remotes_toml_full_entry() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("remotes.toml");
        std::fs::write(
            &path,
            r#"[dev]
host = "10.0.0.5"
port = 2222
user = "deploy"
key = "~/.ssh/deploy_key"
root = "/srv/app"
"#,
        )
        .unwrap();
        let map = load_remotes_toml(&path);
        let e = map.get("dev").unwrap();
        assert_eq!(e.host, "10.0.0.5");
        assert_eq!(e.port, Some(2222));
        assert_eq!(e.user.as_deref(), Some("deploy"));
        assert_eq!(e.root.as_deref(), Some(std::path::Path::new("/srv/app")));
    }

    #[test]
    fn ssh_config_aliases_skip_wildcards_and_match() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("config");
        std::fs::write(
            &path,
            r#"# 注释
Host dev
  HostName 10.0.0.5

Host prod backup
  HostName 10.0.0.6

Host *.internal
  User deploy

Match host prod
  HostName 10.0.0.9
"#,
        )
        .unwrap();
        let aliases = parse_ssh_config_aliases(&path);
        assert_eq!(aliases, ["dev", "prod", "backup"], "通配与 Match 内跳过");
    }

    #[test]
    fn resolve_all_remotes_toml_overrides_ssh_config() {
        let tmp = tempfile::tempdir().unwrap();
        let remotes = tmp.path().join("remotes.toml");
        std::fs::write(
            &remotes,
            r#"[dev]
host = "10.9.9.9"
"#,
        )
        .unwrap();
        let ssh = tmp.path().join("config");
        std::fs::write(&ssh, "Host dev\nHost prod").unwrap();
        let map = resolve_all(&remotes, &ssh);
        assert_eq!(map.get("dev").unwrap().host, "10.9.9.9", "toml 覆盖");
        assert_eq!(map.get("prod").unwrap().host, "prod", "ssh 别名兜底");
    }

    #[test]
    fn to_params_defaults() {
        let e = RemoteEntry {
            host: "h".to_owned(),
            ..Default::default()
        };
        let p = e.to_params("dev");
        assert_eq!(p.host, "h");
        assert_eq!(p.port, 22);
        assert_eq!(p.root, None);
    }

    #[test]
    fn m394_strict_host_key_and_proxy_jump_params() {
        // M39-4：remotes.toml strict_host_key 三态 + ssh config ProxyJump 透传。
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("remotes.toml");
        std::fs::write(
            &path,
            r#"[a]
host = "10.0.0.5"
strict_host_key = "accept"

[b]
host = "10.0.0.6"
known_hosts = false

[c]
host = "10.0.0.7"
"#,
        )
        .unwrap();
        let map = load_remotes_toml(&path);
        let pa = map.get("a").unwrap().to_params("a");
        assert_eq!(
            pa.strict_host_key,
            crate::remote::sftp::StrictHostKey::Accept
        );
        assert!(!pa.skip_host_key_check, "accept ≠ 跳过校验");
        let pb = map.get("b").unwrap().to_params("b");
        assert!(
            pb.skip_host_key_check,
            "known_hosts=false 与 strict=no 等效跳过"
        );
        let pc = map.get("c").unwrap().to_params("c");
        assert_eq!(
            pc.strict_host_key,
            crate::remote::sftp::StrictHostKey::Ask,
            "缺省 ask"
        );
        // ssh config：Hostname/Port/User/ProxyJump 透传。
        let ssh = tmp.path().join("config");
        std::fs::write(
            &ssh,
            r#"Host jumpme
  HostName 10.1.1.1
  Port 2200
  User ops
  ProxyJump bastion.example.com:2222
"#,
        )
        .unwrap();
        let map = resolve_all(&tmp.path().join("none.toml"), &ssh);
        let e = map.get("jumpme").unwrap();
        assert_eq!(e.host, "10.1.1.1", "Hostname 透传");
        assert_eq!(e.port, Some(2200));
        assert_eq!(e.user.as_deref(), Some("ops"));
        assert_eq!(e.proxy_jump.as_deref(), Some("bastion.example.com:2222"));
        let pj = e.to_params("jumpme");
        assert_eq!(pj.proxy_jump.as_deref(), Some("bastion.example.com:2222"));
        // ssh_config_host_fields 直查。
        let f = ssh_config_host_fields(&ssh, "jumpme").unwrap();
        assert_eq!(f.hostname.as_deref(), Some("10.1.1.1"));
        assert_eq!(f.proxy_jump.as_deref(), Some("bastion.example.com:2222"));
        assert!(ssh_config_host_fields(&ssh, "absent").is_none());
    }
}

#[test]
fn phone_remote_2_resolve_all_items_dedupes_and_orders_phone_sources() {
    let dir = tempfile::TempDir::new().unwrap();
    let remotes = dir.path().join("remotes.toml");
    let ssh = dir.path().join("ssh_config");
    std::fs::write(&remotes, "[prod]\nhost = \"10.0.0.1\"\n").unwrap();
    std::fs::write(&ssh, "").unwrap();
    let phone = |name: &str, host: &str, source: RemoteSource| RemoteListItem {
        name: name.to_owned(),
        alias: Some("Pixel 7".to_owned()),
        host: host.to_owned(),
        port: None,
        user: None,
        source,
        entry: RemoteEntry {
            host: host.to_owned(),
            protocol: Some("adb".to_owned()),
            ..Default::default()
        },
        temp_connected: false,
    };
    let items = resolve_all_items(
        &remotes,
        &ssh,
        &[],
        &[
            phone("adb:emu-5554", "emu-5554", RemoteSource::Adb),
            phone("mtp:host=Pixel_7", "mtp:host=Pixel_7", RemoteSource::Mtp),
            phone("adb:10.0.0.1", "10.0.0.1", RemoteSource::Adb),
        ],
    );
    assert_eq!(items.len(), 3, "同 host 的 adb 自动条目被 toml 覆盖去重");
    assert!(items.iter().all(|i| i.name != "adb:10.0.0.1"));
    let sources: Vec<RemoteSource> = items
        .iter()
        .filter(|i| i.source != RemoteSource::Toml)
        .map(|i| i.source)
        .collect();
    assert_eq!(sources, vec![RemoteSource::Adb, RemoteSource::Mtp]);
    assert_eq!(RemoteSource::Adb.rank(), 3);
    assert_eq!(RemoteSource::Mtp.rank(), 4);
    assert!(!RemoteSource::Adb.is_persistent());
    assert!(RemoteSource::Toml.is_persistent());
}
