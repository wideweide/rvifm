//! REMOTE-CONTRACT §1–§3：远端列表渲染、列映射、状态栏与 S 排序弹窗回归。

use super::*;
use crate::app::remote_list::{RemoteListState, RemoteSearchState};
use crate::app::render::render;
use crate::remote::config::{RemoteEntry, RemoteListItem, RemoteSource};

fn item(name: &str, host: &str, source: RemoteSource) -> RemoteListItem {
    RemoteListItem {
        name: name.to_owned(),
        alias: (source != RemoteSource::Temp).then(|| name.to_owned()),
        host: host.to_owned(),
        port: None,
        user: None,
        source,
        entry: RemoteEntry {
            host: host.to_owned(),
            ..RemoteEntry::default()
        },
        temp_connected: source == RemoteSource::Temp,
    }
}

fn draw_rows(
    state: &crate::state::AppState,
    mode: &crate::app::InputMode,
    w: u16,
    h: u16,
) -> Vec<String> {
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
    t.draw(|frame| render(frame, state, mode, None)).unwrap();
    let b = t.backend().buffer();
    (0..h)
        .map(|y| (0..w).map(|x| b[(x, y)].symbol()).collect::<String>())
        .collect()
}

#[test]
fn remote_list_renders_name_source_ip_columns_and_statusline() {
    let tmp = TempDir::new().unwrap();
    let state = crate::state::AppState::new(
        crate::tab::Tab::from_physical(tmp.path(), Config::default()).unwrap(),
    );
    let list = RemoteListState::new(vec![
        item("prod", "10.0.0.1", RemoteSource::Toml),
        item("10.0.0.2", "10.0.0.2", RemoteSource::Temp),
        item("dev", "10.0.0.3", RemoteSource::Ssh),
    ]);
    let mode = crate::app::InputMode::RemoteSelect(list);
    let rows = draw_rows(&state, &mode, 100, 10);
    assert!(rows[1].contains("remote://"), "{:?}", rows[1]);
    // 名称（别名或 IP）+ 来源列 + IP 列
    assert!(
        rows[2].contains("10.0.0.2") && rows[2].contains("temp"),
        "{:?}",
        rows[2]
    );
    assert!(
        rows[3].contains("dev") && rows[3].contains("ssh") && rows[3].contains("10.0.0.3"),
        "{:?}",
        rows[3]
    );
    assert!(
        rows[4].contains("prod") && rows[4].contains("toml") && rows[4].contains("10.0.0.1"),
        "{:?}",
        rows[4]
    );
    let status = &rows[9];
    assert!(status.contains("REMOTE NORMAL"), "{status}");
    assert!(status.contains("name↑ 1/3"), "{status}");
    assert!(status.contains("10.0.0.2 temp 10.0.0.2"), "{status}");
}

#[test]
fn remote_list_s1_search_and_s4_sort_dialog_render() {
    let tmp = TempDir::new().unwrap();
    let state = crate::state::AppState::new(
        crate::tab::Tab::from_physical(tmp.path(), Config::default()).unwrap(),
    );
    let mut list = RemoteListState::new(vec![
        item("prod", "10.0.0.1", RemoteSource::Toml),
        item("dev", "10.0.0.2", RemoteSource::Ssh),
    ]);
    list.search = RemoteSearchState::Input {
        query: "prod".to_owned(),
    };
    let mode = crate::app::InputMode::RemoteSelect(list.clone());
    let rows = draw_rows(&state, &mode, 100, 10);
    assert!(rows[1].contains("prod"), "{:?}", rows[1]);
    assert!(rows[9].contains("REMOTE SEARCH"), "{:?}", rows[9]);
    assert!(rows[9].contains("1/1"), "{:?}", rows[9]);

    let sort_mode = crate::app::InputMode::RemoteSortDialog {
        cursor: 0,
        desc: false,
        list,
    };
    let rows = draw_rows(&state, &sort_mode, 100, 12);
    let joined = rows.join("\n");
    assert!(
        joined.contains("(n)ame") && joined.contains("(i)p"),
        "{joined}"
    );
    assert!(
        joined.contains("(p)ort") && joined.contains("(s)ource"),
        "{joined}"
    );
}

#[test]
fn remote_list_exec_colon_opens_list_state() {
    let tmp = TempDir::new().unwrap();
    let mut state = crate::state::AppState::new(
        crate::tab::Tab::from_physical(tmp.path(), Config::default()).unwrap(),
    );
    let outcome = crate::app::exec::exec_command_impl(&mut state, "remote").unwrap();
    assert!(matches!(
        outcome,
        crate::app::ExecOutcome::EnterRemoteList { .. }
    ));
}
