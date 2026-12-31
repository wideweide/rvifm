//! PHONE-REMOTE：USB 文件传输（MTP）手机的 GVfs 自动挂载发现。
//!
//! Linux GNOME/KDE 的 GVfs 会把 MTP 设备挂到 `/run/user/<uid>/gvfs/mtp:host=<厂商>_<型号>_<序列号>`，
//! 路径长且含转义字符；本模块自动发现该目录、提取友好别名，并让远端列表直接进入该物理目录。
//! 不调用 `gio mount` / FUSE / libmtp；无 GVfs 挂载时优雅降级为空列表。

use std::path::{Path, PathBuf};

use super::config::{RemoteEntry, RemoteListItem, RemoteSource};

/// `remotes.toml` 中 MTP 条目的协议标识。
pub const PROTOCOL_MTP: &str = "mtp";

const GVFS_PREFIX: &str = "mtp:host=";

/// 一条 GVfs MTP 挂载点。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MtpMount {
    /// GVfs 挂载目录名（如 `mtp:host=Google_Pixel_7_35381JEC...`）。
    pub dir_name: String,
    /// 完整挂载路径。
    pub mount_path: PathBuf,
    /// 展示给用户的友好设备名。
    pub display_name: String,
}

/// 简单百分号解码（GVfs 目录名可能含 `%20` / `%2C`）。
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3])
            && let Ok(v) = u8::from_str_radix(hex, 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// 从 `mtp:host=...` 目录名提取友好设备名：去掉前缀与结尾疑似序列号的 token。
pub fn friendly_name_from_dir(dir_name: &str) -> Option<String> {
    let rest = dir_name.strip_prefix(GVFS_PREFIX)?;
    let decoded = percent_decode(rest);
    let mut tokens: Vec<&str> = decoded.split('_').filter(|t| !t.is_empty()).collect();
    if tokens.is_empty() {
        return None;
    }
    // 末尾含数字且长度 ≥ 6 的 token 通常是设备序列号（如 35381JEC... / HT4CT...）。
    if tokens.len() >= 3
        && tokens
            .last()
            .is_some_and(|t| t.len() >= 6 && t.chars().any(|c| c.is_ascii_digit()))
    {
        tokens.pop();
    }
    let name = tokens.join(" ").trim().to_owned();
    (!name.is_empty()).then_some(name)
}

/// 从候选挂载目录路径解析 MTP 条目，按目录名去重并排序（纯函数便于测试注入）。
pub fn parse_mtp_mounts(entries: &[PathBuf]) -> Vec<MtpMount> {
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for path in entries {
        let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            continue;
        };
        if !name.starts_with(GVFS_PREFIX) || !seen.insert(name.clone()) {
            continue;
        }
        let display_name = friendly_name_from_dir(&name)
            .unwrap_or_else(|| name.strip_prefix(GVFS_PREFIX).unwrap_or(&name).to_owned());
        out.push(MtpMount {
            dir_name: name,
            mount_path: path.clone(),
            display_name,
        });
    }
    out.sort_by(|a, b| a.dir_name.cmp(&b.dir_name));
    out
}

/// 通过 `gio info -a standard::display-name` 读取设备显示名（可选外部工具，失败回退目录名解析）。
fn gio_display_name(path: &Path) -> Option<String> {
    let out = std::process::Command::new("gio")
        .args(["info", "-a", "standard::display-name"])
        .arg(path)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        if let Some((k, v)) = line.split_once(':')
            && k.trim() == "standard::display-name"
        {
            let v = v.trim();
            if !v.is_empty() {
                return Some(v.to_owned());
            }
        }
    }
    None
}

/// GVfs 挂载点候选根目录（仅实际存在的目录参与扫描）。
pub fn gvfs_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let mut push = |p: PathBuf| {
        if !roots.contains(&p) {
            roots.push(p);
        }
    };
    if let Ok(xdg) = std::env::var("XDG_RUNTIME_DIR")
        && !xdg.is_empty()
    {
        push(PathBuf::from(xdg).join("gvfs"));
    }
    if let Ok(uid) = std::env::var("UID")
        && !uid.is_empty()
    {
        push(PathBuf::from(format!("/run/user/{uid}/gvfs")));
    }
    for home_var in ["HOME", "USERPROFILE"] {
        if let Ok(home) = std::env::var(home_var)
            && !home.is_empty()
        {
            push(PathBuf::from(home).join(".gvfs"));
        }
    }
    roots
}

/// 运行时发现已挂载 MTP 设备；可选 `gio` 显示名优先。
pub fn discover_mounts() -> Vec<MtpMount> {
    let mut entries = Vec::new();
    for root in gvfs_roots() {
        let Ok(rd) = std::fs::read_dir(&root) else {
            continue;
        };
        for ent in rd.flatten() {
            let path = ent.path();
            if path.is_dir() {
                entries.push(path);
            }
        }
    }
    let mut mounts = parse_mtp_mounts(&entries);
    for m in &mut mounts {
        if let Some(name) = gio_display_name(&m.mount_path) {
            m.display_name = name;
        }
    }
    mounts
}

/// 自动生成远端列表的 `mtp` 来源条目（不持久化）。
pub fn discover_items() -> Vec<RemoteListItem> {
    discover_items_with(discover_mounts())
}

/// 从给定挂载点构造列表条目（纯函数便于测试）。
pub fn discover_items_with(mounts: Vec<MtpMount>) -> Vec<RemoteListItem> {
    mounts
        .into_iter()
        .map(|m| RemoteListItem {
            name: format!("mtp:{}", m.dir_name),
            alias: Some(m.display_name),
            host: m.dir_name.clone(),
            port: None,
            user: None,
            source: RemoteSource::Mtp,
            entry: RemoteEntry {
                host: m.dir_name,
                root: Some(m.mount_path),
                protocol: Some(PROTOCOL_MTP.to_owned()),
                ..Default::default()
            },
            temp_connected: false,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn friendly_name_strips_prefix_serial_and_percent_encoding() {
        assert_eq!(
            friendly_name_from_dir("mtp:host=Google_Pixel_7_35381JEC20405").as_deref(),
            Some("Google Pixel 7")
        );
        assert_eq!(
            friendly_name_from_dir("mtp:host=Samsung_Galaxy%20S24_HT4CT012345").as_deref(),
            Some("Samsung Galaxy S24")
        );
        assert_eq!(
            friendly_name_from_dir("mtp:host=MyPhone").as_deref(),
            Some("MyPhone")
        );
        assert_eq!(friendly_name_from_dir("gvfsdftp:host=1.2.3.4"), None);
    }

    #[test]
    fn parse_mtp_mounts_filters_dedupes_and_sorts() {
        let entries = vec![
            PathBuf::from("/run/user/1000/gvfs/mtp:host=Google_Pixel_7_35381JEC20405"),
            PathBuf::from("/run/user/1000/gvfs/mtp:host=Google_Pixel_7_35381JEC20405"),
            PathBuf::from("/run/user/1000/gvfs/gvfsd-smb-host=nas"),
            PathBuf::from("/run/user/1000/gvfs/mtp:host=Samsung_Galaxy%20S24_HT4CT012345"),
        ];
        let mounts = parse_mtp_mounts(&entries);
        assert_eq!(mounts.len(), 2);
        assert!(mounts[0].dir_name < mounts[1].dir_name);
        let items = discover_items_with(mounts);
        assert!(items.iter().all(|i| i.source == RemoteSource::Mtp));
        assert_eq!(items[0].alias.as_deref(), Some("Google Pixel 7"));
        assert_eq!(
            items[0].entry.root.as_deref(),
            Some(Path::new(
                "/run/user/1000/gvfs/mtp:host=Google_Pixel_7_35381JEC20405"
            ))
        );
        assert_eq!(items[1].alias.as_deref(), Some("Samsung Galaxy S24"));
    }
}
