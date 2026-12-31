//! PHONE-REMOTE：自动发现手机远端条目（adb / USB MTP），供远端列表合并。
//! 不持久化；缺失外部工具时优雅降级为空列表。

use super::config::RemoteListItem;

/// 合并各手机来源的自动发现条目（调用方传入可注入来源便于确定性测试）。
pub fn discover_items_with(
    adb_items: Vec<RemoteListItem>,
    mtp_items: Vec<RemoteListItem>,
) -> Vec<RemoteListItem> {
    let mut out = adb_items;
    out.extend(mtp_items);
    out
}

/// 运行时自动发现：`adb devices` + Linux GVfs MTP 挂载点。
pub fn discover_items() -> Vec<RemoteListItem> {
    discover_items_with(super::adb::discover_items(), super::mtp::discover_items())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote::config::{RemoteEntry, RemoteSource};

    #[test]
    fn discover_items_with_combines_phone_sources() {
        let adb = RemoteListItem {
            name: "adb:emu-5554".to_owned(),
            alias: Some("Pixel 7".to_owned()),
            host: "emu-5554".to_owned(),
            port: None,
            user: None,
            source: RemoteSource::Adb,
            entry: RemoteEntry {
                host: "emu-5554".to_owned(),
                protocol: Some("adb".to_owned()),
                ..Default::default()
            },
            temp_connected: false,
        };
        let out = discover_items_with(vec![adb], Vec::new());
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].source, RemoteSource::Adb);
    }
}
