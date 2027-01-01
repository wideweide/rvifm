//! REMOTE-CONTRACT §1–§3：远端列表渲染、列映射、状态栏与 S 排序弹窗回归。

use super::*;
use crate::app::remote_list::{RemoteListState, RemotePreviewState, RemoteSearchState};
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
    // `/` incsearch 不缩减列表：两项均在，匹配计数 1/1。
    assert!(rows[9].contains("1/1"), "{:?}", rows[9]);
    assert!(rows.join("\n").contains("dev"), "{:?}", rows[2]);

    // `/` 与 `=` 仅检索可见列（名称/来源/IP），隐藏字段 user 不参与匹配。
    let mut user_item = prod_item();
    user_item.name = "alpha".to_owned();
    user_item.alias = Some("alpha".to_owned());
    user_item.entry.protocol = None;
    let st = RemoteListState::new(vec![user_item]);
    assert!(!RemoteListState::query_matches_item("deploy", &st.items[0]));
    assert!(RemoteListState::query_matches_item("toml", &st.items[0]));
    assert!(RemoteListState::query_matches_item(
        "10.0.0.1",
        &st.items[0]
    ));

    list.search = RemoteSearchState::FilterInput {
        query: "prod".to_owned(),
    };
    let mode = crate::app::InputMode::RemoteSelect(list.clone());
    let rows = draw_rows(&state, &mode, 100, 10);
    assert!(rows[1].contains("[filter: prod]"), "{:?}", rows[1]);
    assert!(rows[9].contains("REMOTE FILTER"), "{:?}", rows[9]);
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

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn prod_item() -> RemoteListItem {
    let mut it = item("prod", "10.0.0.1", RemoteSource::Toml);
    it.port = Some(2222);
    it.user = Some("deploy".to_owned());
    it.entry.port = Some(2222);
    it.entry.user = Some("deploy".to_owned());
    it.entry.protocol = Some("ftp".to_owned());
    it
}

#[test]
fn remote_list_yy_and_yf_respect_visual_tags_and_protocol() {
    let tmp = TempDir::new().unwrap();
    let mut state = crate::state::AppState::new(
        crate::tab::Tab::from_physical(tmp.path(), Config::default()).unwrap(),
    );
    let mut list = RemoteListState::new(vec![
        prod_item(),
        item("dev", "10.0.0.2", RemoteSource::Ssh),
    ]);
    let mut msg = None;
    // v + j 选两行 + yy 复制配置快照到会话缓冲
    assert_eq!(
        crate::app::remote_list::remote_select_key(
            &mut state,
            &mut list,
            &mut msg,
            key(KeyCode::Char('v')),
            10
        ),
        crate::app::remote_list::RemoteKeyOutcome::None
    );
    crate::app::remote_list::remote_select_key(
        &mut state,
        &mut list,
        &mut msg,
        key(KeyCode::Char('j')),
        10,
    );
    crate::app::remote_list::remote_select_key(
        &mut state,
        &mut list,
        &mut msg,
        key(KeyCode::Char('y')),
        10,
    );
    crate::app::remote_list::remote_select_key(
        &mut state,
        &mut list,
        &mut msg,
        key(KeyCode::Char('y')),
        10,
    );
    let buf = state.remote_yank.as_ref().unwrap();
    assert_eq!(buf.items.len(), 2);
    assert!(buf.sources.contains(&RemoteSource::Toml));
    assert!(buf.sources.contains(&RemoteSource::Ssh));
    assert!(!state.yank.is_some(), "不得污染目录文件 yank 缓冲");

    // yf 按 protocol 生成 ftp:// URL
    list.visual = None;
    list.cursor = 1; // prod（name↑: dev, prod）
    crate::app::remote_list::remote_select_key(
        &mut state,
        &mut list,
        &mut msg,
        key(KeyCode::Char('y')),
        10,
    );
    crate::app::remote_list::remote_select_key(
        &mut state,
        &mut list,
        &mut msg,
        key(KeyCode::Char('f')),
        10,
    );
    assert!(
        msg.as_deref()
            .unwrap_or("")
            .contains("ftp://deploy@10.0.0.1:2222"),
        "{msg:?}"
    );
    assert_eq!(
        RemoteListState::url_for_item(&item("10.0.0.3", "10.0.0.3", RemoteSource::Temp)).unwrap(),
        "sftp://10.0.0.3"
    );
}

#[test]
fn remote_list_preview_pane_renders_detail_and_visual_statusline() {
    let tmp = TempDir::new().unwrap();
    let state = crate::state::AppState::new(
        crate::tab::Tab::from_physical(tmp.path(), Config::default()).unwrap(),
    );
    let mut list = RemoteListState::new(vec![
        prod_item(),
        item("dev", "10.0.0.2", RemoteSource::Ssh),
    ]);
    list.preview = RemotePreviewState {
        open: true,
        ..RemotePreviewState::default()
    };
    let mode = crate::app::InputMode::RemoteSelect(list.clone());
    let rows = draw_rows(&state, &mode, 100, 12);
    assert!(rows[11].contains("REMOTE NORMAL"), "{:?}", rows[11]);
    assert!(rows[1].contains("dev ·"), "{:?}", rows[1]);
    assert!(RemoteListState::detail_lines(&prod_item()).contains(&"protocol: ftp".to_owned()));
    assert!(rows.join("\n").contains("name: dev"), "{}", rows.join("\n"));

    list.visual = Some(0);
    list.cursor = 1;
    let mode = crate::app::InputMode::RemoteSelect(list);
    let rows = draw_rows(&state, &mode, 100, 12);
    assert!(rows[11].contains("REMOTE VISUAL"), "{:?}", rows[11]);
    assert!(rows[11].contains("2 项"), "{:?}", rows[11]);
}

#[test]
fn remote_list_form_and_delete_confirm_render_as_centered_overlays() {
    let tmp = TempDir::new().unwrap();
    let state = crate::state::AppState::new(
        crate::tab::Tab::from_physical(tmp.path(), Config::default()).unwrap(),
    );
    let list = RemoteListState::new(vec![
        prod_item(),
        item("dev", "10.0.0.2", RemoteSource::Ssh),
    ]);
    let mut form = crate::app::remote_form::RemoteFormState::from_item(&list.items[0]);
    let mode = crate::app::InputMode::RemoteForm {
        form: form.clone(),
        list: list.clone(),
    };
    let rows = draw_rows(&state, &mode, 100, 30);
    let joined = rows.join("\n");
    assert!(joined.contains("编 辑 远 端"), "{joined}");
    assert!(
        joined.contains("remotes.toml") && joined.contains("~/.ssh/config"),
        "{joined}"
    );
    assert!(joined.contains("10.0.0.2"), "{joined}");
    assert!(
        joined.contains("remotes.toml") && joined.contains("~/.ssh/config"),
        "{joined}"
    );
    assert!(joined.contains("┬") && joined.contains("┼"), "{joined}");

    let mut msg = None;
    assert_eq!(
        form.handle_key(key(KeyCode::Char('i')), &mut msg),
        crate::app::form::FormOutcome::None
    );
    for c in "j/k".chars() {
        form.handle_key(key(KeyCode::Char(c)), &mut msg);
    }
    assert_eq!(form.field(0), "devj/k", "Insert 态 j/k 为字面输入");
    assert_eq!(
        form.handle_key(key(KeyCode::Esc), &mut msg),
        crate::app::form::FormOutcome::ExitInsert
    );
    assert_eq!(
        form.handle_key(key(KeyCode::Esc), &mut msg),
        crate::app::form::FormOutcome::Cancel
    );

    let confirm = crate::app::InputMode::RemoteDeleteConfirm {
        list: list.clone(),
        indices: vec![0],
        cursor: 0,
        scroll: 0,
    };
    let rows = draw_rows(&state, &confirm, 100, 12);
    let joined = rows.join("\n");
    assert!(joined.contains("n / Esc"), "{joined}");
    assert!(joined.contains("dev [ssh] 10.0.0.2"), "{joined}");
}

#[test]
fn remote_list_selection_union_and_dd_vs_d_semantics() {
    let tmp = TempDir::new().unwrap();
    let mut state = crate::state::AppState::new(
        crate::tab::Tab::from_physical(tmp.path(), Config::default()).unwrap(),
    );
    let mut list = RemoteListState::new(vec![
        prod_item(),
        item("dev", "10.0.0.2", RemoteSource::Ssh),
    ]);
    let mut msg = None;
    // 无选集时单键 d 仅挂起待决，不删除；再按 d 删除当前单条。
    assert_eq!(
        crate::app::remote_list::remote_select_key(
            &mut state,
            &mut list,
            &mut msg,
            key(KeyCode::Char('d')),
            10
        ),
        crate::app::remote_list::RemoteKeyOutcome::None
    );
    assert!(list.d_pending);
    assert_eq!(
        crate::app::remote_list::remote_select_key(
            &mut state,
            &mut list,
            &mut msg,
            key(KeyCode::Char('d')),
            10
        ),
        crate::app::remote_list::RemoteKeyOutcome::DeleteIndices(vec![0])
    );
    // Visual ∪ tags 去重计数与批量删除。
    list.visual = Some(0);
    list.cursor = 1;
    list.tags.insert("prod".to_owned()); // prod 与 Visual 重叠，并集仍为 2
    assert_eq!(list.selection_count(), 2);
    assert_eq!(
        crate::app::remote_list::remote_select_key(
            &mut state,
            &mut list,
            &mut msg,
            key(KeyCode::Char('d')),
            10
        ),
        crate::app::remote_list::RemoteKeyOutcome::DeleteIndices(vec![0, 1])
    );
}

#[test]
fn generic_form_mouse_hit_and_two_line_footer() {
    let area = ratatui::layout::Rect::new(0, 0, 100, 30);
    let mut f = crate::app::remote_form::RemoteFormState::blank();
    let rows = f.form.rows.len();
    let popup = crate::app::form::form_popup_rect(area, rows);
    let inner = ratatui::widgets::Block::bordered()
        .border_type(ratatui::widgets::BorderType::Rounded)
        .inner(popup);
    // 第一行输入区点击 → 激活焦点并进入 Insert
    assert_eq!(
        crate::app::form::form_hit(area, &f.form, inner.x + 20, inner.y + 1),
        Some(crate::app::form::FormMouseHit::Input(0))
    );
    // 两个保存目标各占一行，j/k 可分别命中
    let first_target = crate::app::remote_form::FIELD_COUNT;
    assert_eq!(
        crate::app::form::form_hit(
            area,
            &f.form,
            inner.x + 20,
            inner.y + 1 + 2 * first_target as u16
        ),
        Some(crate::app::form::FormMouseHit::Toggle(first_target))
    );
    assert_eq!(
        crate::app::form::form_hit(
            area,
            &f.form,
            inner.x + 20,
            inner.y + 1 + 2 * (first_target + 1) as u16
        ),
        Some(crate::app::form::FormMouseHit::Toggle(first_target + 1))
    );
    f.form.focus_input(0);
    assert!(f.form.insert);
    f.form.toggle(first_target + 1);
    assert!(f.form.checked(first_target + 1));
    f.form.focus_input(0);

    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 30)).unwrap();
    t.draw(|frame| crate::app::form::render_form(frame, "表单 [INSERT]", &f.form))
        .unwrap();
    let b = t.backend().buffer();
    let text: String = (0..30)
        .map(|y| (0..100).map(|x| b[(x, y)].symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(text.contains("Normal:"), "{text}");
    assert!(text.contains("Insert:"), "{text}");
    assert!(text.contains("┴"), "保存目标块下方应有封口线:\n{text}");
    let mode_insert = crate::app::InputMode::RemoteForm {
        form: f.clone(),
        list: RemoteListState::default(),
    };
    assert!(crate::app::cursor_style_wants_bar(&mode_insert));
    let mut normal = f.clone();
    normal.form.insert = false;
    let mode_normal = crate::app::InputMode::RemoteForm {
        form: normal,
        list: RemoteListState::default(),
    };
    assert!(!crate::app::cursor_style_wants_bar(&mode_normal));
}

#[test]
fn remote_vfs_right_pane_navigation_and_session_root_exit() {
    let (_tmp, mut state) = mock_remote_state();
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    let local_right = state.active_tab().right.location.clone();
    crate::app::exec::remote_enter(&mut state, "dev", Path::new("/")).unwrap();
    assert!(matches!(
        state.active_tab().right.location,
        crate::tab::Location::Remote { .. }
    ));
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    let docs_idx = state
        .active_tab()
        .right
        .entries
        .iter()
        .position(|e| e.name == "docs")
        .expect("docs 目录");
    state.active_tab_mut().right.cursor = docs_idx;
    let _ = crate::app::keys::handle_key(&mut state, &mut input, &mut msg, key(KeyCode::Enter), 24);
    assert_eq!(
        state.active_tab().right.location,
        crate::tab::Location::Remote {
            remote: "dev".to_owned(),
            path: PathBuf::from("/docs"),
        },
        "右栏 Enter 应进入远端子目录"
    );
    let _ = crate::app::keys::handle_key(
        &mut state,
        &mut input,
        &mut msg,
        key(KeyCode::Char('h')),
        24,
    );
    assert_eq!(
        state.active_tab().right.location,
        crate::tab::Location::Remote {
            remote: "dev".to_owned(),
            path: PathBuf::from("/"),
        },
        "右栏 h 应上溯远端父目录"
    );
    state.active_tab_mut().right.on_parent_row = true;
    let _ = crate::app::keys::handle_key(&mut state, &mut input, &mut msg, key(KeyCode::Enter), 24);
    assert_eq!(
        state.active_tab().right.location,
        local_right,
        "右栏远端根 `../` Enter 应退出服务器回本地"
    );

    // 配置初始根（非 `/`）时，h 在初始根同样退出服务器而不是上溯文件系统。
    state.active_tab_mut().focus = crate::tab::Focus::Left;
    let local_left = state.active_tab().location.clone();
    crate::app::exec::remote_enter(&mut state, "dev", Path::new("/docs")).unwrap();
    crate::app::exec::remote_up(&mut state).unwrap();
    assert_eq!(
        state.active_tab().location,
        local_left,
        "会话初始根 `/docs` 的 h 应退出到进入前本地目录"
    );
}

#[test]
fn remote_list_yank_preselects_persistent_sources() {
    let buf = crate::app::remote_list::RemoteYankBuffer::from_items(vec![
        item("temp", "10.0.0.9", RemoteSource::Temp),
        item("dev", "10.0.0.2", RemoteSource::Ssh),
    ]);
    let form = crate::app::remote_form::RemoteFormState::from_yank(Some(&buf));
    assert!(
        form.form.checked(
            crate::app::remote_form::FIELD_COUNT
                + crate::app::remote_form::TARGETS
                    .iter()
                    .position(|t| *t == crate::remote::config_write::SaveTarget::Ssh)
                    .unwrap()
        )
    );
    assert!(
        !form.form.checked(
            crate::app::remote_form::FIELD_COUNT
                + crate::app::remote_form::TARGETS
                    .iter()
                    .position(|t| *t == crate::remote::config_write::SaveTarget::Toml)
                    .unwrap()
        )
    );
}

#[test]
fn remote_list_refresh_preserving_locates_saved_entry() {
    let prev = RemoteListState::default();
    let next = crate::app::remote_list::refresh_from_items(
        &prev,
        vec![prod_item(), item("dev", "10.0.0.2", RemoteSource::Ssh)],
        Some(("prod", None)),
    );
    assert_eq!(next.selected().unwrap().name, "prod");
}

#[test]
fn remote_fingerprint_overlay_preserves_tab_bar_and_statusline() {
    let tmp = TempDir::new().unwrap();
    let state = crate::state::AppState::new(
        crate::tab::Tab::from_physical(tmp.path(), Config::default()).unwrap(),
    );
    let mode = crate::app::InputMode::RemoteFingerprint {
        name: "dlt@127.0.0.1".to_owned(),
        params: crate::remote::sftp::SftpParams {
            host: "127.0.0.1".to_owned(),
            port: 22,
            user: "dlt".to_owned(),
            key_path: None,
            key_path_raw: None,
            name: "dlt@127.0.0.1".to_owned(),
            root: None,
            skip_host_key_check: false,
            strict_host_key: crate::remote::sftp::StrictHostKey::Ask,
            accept_new_host_key: false,
            proxy_jump: None,
        },
        fp: "SHA256:ABCDEF123456".to_owned(),
    };
    let rows = draw_rows(&state, &mode, 100, 14);
    assert!(rows[0].contains("[1:"), "{:?}", rows[0]);
    let joined = rows.join("\n");
    assert!(joined.contains("REMOTE FINGERPRINT"), "{joined}");
    assert!(joined.contains("SHA256:ABCDEF123456"), "{joined}");
    assert!(joined.contains("known_hosts"), "{joined}");
}

#[test]
fn remote_connecting_inline_transition_shows_title_spinner_and_error() {
    let tmp = TempDir::new().unwrap();
    let mut state = crate::state::AppState::new(
        crate::tab::Tab::from_physical(tmp.path(), Config::default()).unwrap(),
    );
    let params = crate::remote::sftp::SftpParams {
        host: "127.0.0.1".to_owned(),
        port: 22,
        user: "dlt".to_owned(),
        key_path: None,
        key_path_raw: None,
        name: "dlt@127.0.0.1".to_owned(),
        root: None,
        skip_host_key_check: false,
        strict_host_key: crate::remote::sftp::StrictHostKey::Ask,
        accept_new_host_key: false,
        proxy_jump: None,
    };
    let (_, rx) = std::sync::mpsc::channel();
    let conn = crate::app::remote_list::RemoteConnectingState {
        tab_id: 0,
        anchor: state.active_tab().focus,
        name: "dlt@127.0.0.1".to_owned(),
        params: Some(params),
        root: std::path::PathBuf::from("/"),
        rx,
        error: None,
        pending_result: None,
        gt_pending: false,
    };
    let mode = crate::app::InputMode::RemoteSelect(RemoteListState::default());
    state.remote_connecting = Some(crate::app::remote_list::RemoteConnectingState {
        error: None,
        ..conn
    });
    let rows = draw_rows(&state, &mode, 100, 14);
    assert!(rows[0].contains("[1:"), "{:?}", rows[0]);
    assert!(rows[1].contains("dlt@127.0.0.1:/"), "{:?}", rows[1]);
    assert!(rows[2].contains("dlt@127.0.0.1"), "{:?}", rows[2]);

    state.remote_connecting.as_mut().unwrap().error = Some("remote: 连接超时".to_owned());
    let rows = draw_rows(&state, &mode, 100, 14);
    assert!(rows[2].contains("remote:"), "{:?}", rows[2]);
    assert!(
        rows[13].replace(' ', "").contains("连接超时"),
        "T1 失败时状态栏派生显示错误: {:?}",
        rows[13]
    );
    // FIX-REMOTE-UX-5：退出 T1（h/Esc/Enter 清 remote_connecting）后失败提示同步消失。
    state.remote_connecting = None;
    let rows = draw_rows(&state, &mode, 100, 14);
    assert!(
        !rows[13].replace(' ', "").contains("连接超时") && !rows.join("\n").contains("连接失败"),
        "退出 T1 后失败提示不得残留:\n{}",
        rows.join("\n")
    );
}

#[test]
fn remote_connect_failure_is_logged_without_persistent_msg() {
    let tmp = TempDir::new().unwrap();
    let mut state =
        AppState::new(crate::tab::Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let (tx, rx) = std::sync::mpsc::channel();
    tx.send(crate::app::remote_list::RemoteConnectResult::Err(
        "remote: 连接失败: 测试".to_owned(),
    ))
    .unwrap();
    state.remote_connecting = Some(crate::app::remote_list::RemoteConnectingState {
        tab_id: state.active,
        anchor: state.active_tab().focus,
        name: "bad".to_owned(),
        params: None,
        root: PathBuf::from("/"),
        rx,
        error: None,
        pending_result: None,
        gt_pending: false,
    });
    let mode = crate::app::InputMode::RemoteSelect(RemoteListState::default());
    let mut msg = Some("旧提示".to_owned());
    assert!(crate::app::poll_remote_connecting(&mut state, &mut msg, &mode).is_none());
    assert!(msg.is_none(), "连接失败不得写入独立持久 msg");
    assert_eq!(
        state
            .remote_connecting
            .as_ref()
            .and_then(|c| c.error.as_deref()),
        Some("remote: 连接失败: 测试")
    );
    assert!(
        state
            .messages
            .entries()
            .iter()
            .any(|e| e.text == "remote: 连接失败: 测试")
    );
    let rows = draw_rows(&state, &mode, 100, 14);
    assert!(
        rows[13].replace(' ', "").contains("连接失败:测试"),
        "{:?}",
        rows[13]
    );
    // 模拟 h 清 T1 后提示必消失
    state.remote_connecting = None;
    let rows = draw_rows(&state, &mode, 100, 14);
    assert!(
        !rows[13].replace(' ', "").contains("连接失败"),
        "{:?}",
        rows[13]
    );
}

#[test]
fn t1_exit_force_full_repaint_marks_all_cells_always_update() {
    let tmp = TempDir::new().unwrap();
    let mut state =
        AppState::new(crate::tab::Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(20, 6)).unwrap();
    let mut bar = false;
    crate::app::draw_and_snapshot(
        &mut terminal,
        &mut state,
        &crate::app::InputMode::Normal,
        None,
        &mut bar,
        true,
    )
    .unwrap();
    let cells = &state.screen_buf.as_ref().expect("帧快照").content;
    assert!(!cells.is_empty());
    assert!(
        cells
            .iter()
            .all(|c| matches!(c.diff_option, ratatui::buffer::CellDiffOption::AlwaysUpdate))
    );
}

#[test]
fn phone_remote_2_adb_item_renders_and_is_not_deletable() {
    let tmp = TempDir::new().unwrap();
    let state = crate::state::AppState::new(
        crate::tab::Tab::from_physical(tmp.path(), Config::default()).unwrap(),
    );
    let mut phone = item("adb:emulator-5554", "emulator-5554", RemoteSource::Adb);
    phone.alias = Some("Pixel 7".to_owned());
    phone.entry.protocol = Some("adb".to_owned());
    phone.entry.root = Some(std::path::PathBuf::from("/sdcard"));
    let mut items = vec![phone, item("prod", "10.0.0.1", RemoteSource::Toml)];
    let sort = crate::app::remote_list::RemoteSortSpec {
        field: crate::app::remote_list::RemoteSortField::Source,
        desc: false,
    };
    crate::app::remote_list::sort_remote_items(&mut items, sort);
    let mut list = RemoteListState::new(items);
    list.sort = sort;
    let mode = crate::app::InputMode::RemoteSelect(list);
    let rows = draw_rows(&state, &mode, 100, 12);
    let joined = rows.join("\n");
    assert!(joined.contains("Pixel 7"), "{joined}");
    assert!(joined.contains("adb"), "{joined}");
    assert!(joined.contains("emulator-5554"), "{joined}");

    // 自动发现设备不对应本地配置，dd 应拒绝并给可读提示。
    let mut st = crate::state::AppState::new(
        crate::tab::Tab::from_physical(tmp.path(), Config::default()).unwrap(),
    );
    let mut list = match mode {
        crate::app::InputMode::RemoteSelect(l) => l,
        _ => unreachable!(),
    };
    list.cursor = 0;
    let key = |c| {
        ratatui::crossterm::event::KeyEvent::new(
            ratatui::crossterm::event::KeyCode::Char(c),
            ratatui::crossterm::event::KeyModifiers::NONE,
        )
    };
    let mut msg = None;
    let first =
        crate::app::remote_list::remote_select_key(&mut st, &mut list, &mut msg, key('d'), 10);
    assert_eq!(first, crate::app::remote_list::RemoteKeyOutcome::None);
    let second =
        crate::app::remote_list::remote_select_key(&mut st, &mut list, &mut msg, key('d'), 10);
    assert_eq!(second, crate::app::remote_list::RemoteKeyOutcome::None);
    assert!(
        msg.as_deref()
            .is_some_and(|s| s.contains("自动发现的设备不可删除配置")),
        "{msg:?}"
    );
}

#[test]
fn phone_remote_3_mtp_item_renders_short_host_and_full_root_in_detail() {
    let tmp = TempDir::new().unwrap();
    let state = crate::state::AppState::new(
        crate::tab::Tab::from_physical(tmp.path(), Config::default()).unwrap(),
    );
    // Windows 文件名禁用 ':'；dir_name 仍保持 GVfs 命名以验证短主机渲染，
    // 仅物理挂载目录在 Windows 采用合法名（真实 GVfs 目录即普通目录）。
    let physical_dir = if cfg!(windows) {
        "mtp_host=Google_Pixel_7_35381JEC20405"
    } else {
        "mtp:host=Google_Pixel_7_35381JEC20405"
    };
    let mount = tmp.path().join(physical_dir);
    std::fs::create_dir_all(&mount).unwrap();
    let mtp = crate::remote::mtp::discover_items_with(vec![crate::remote::mtp::MtpMount {
        dir_name: "mtp:host=Google_Pixel_7_35381JEC20405".to_owned(),
        mount_path: mount.clone(),
        display_name: "Google Pixel 7".to_owned(),
    }]);
    assert_eq!(mtp.len(), 1);
    let mode = crate::app::InputMode::RemoteSelect(RemoteListState::new(mtp.clone()));
    let rows = draw_rows(&state, &mode, 120, 12);
    let joined = rows.join("\n");
    assert!(joined.contains("Google Pixel 7"), "{joined}");
    assert!(joined.contains("mtp"), "{joined}");
    assert!(joined.contains("mtp:host=Google_Pixel_7"), "{joined}");
    let detail = RemoteListState::detail_lines(&mtp[0]).join("\n");
    assert!(detail.contains(&mount.display().to_string()), "{detail}");

    // 直接进入物理挂载目录（真实 GVfs 目录即普通目录）。
    let mut st = crate::state::AppState::new(
        crate::tab::Tab::from_physical(tmp.path(), Config::default()).unwrap(),
    );
    crate::app::exec::enter_mtp_physical(&mut st, &mount).unwrap();
    assert_eq!(st.active_tab().focus_base(), mount.as_path());
    assert!(
        crate::app::exec::enter_mtp_physical(&mut st, &tmp.path().join("missing"))
            .unwrap_err()
            .contains("MTP 挂载路径不存在")
    );
}

#[test]
fn phone_remote_4_yf_urls_and_source_sort_order() {
    let mut adb = item("adb:emulator-5554", "emulator-5554", RemoteSource::Adb);
    adb.entry.protocol = Some(crate::remote::adb::PROTOCOL_ADB.to_owned());
    let mut mtp = item("mtp:host=Pixel_7", "mtp:host=Pixel_7", RemoteSource::Mtp);
    mtp.entry.protocol = Some(crate::remote::mtp::PROTOCOL_MTP.to_owned());
    assert_eq!(
        RemoteListState::url_for_item(&adb).unwrap(),
        "adb://emulator-5554"
    );
    assert_eq!(
        RemoteListState::url_for_item(&mtp).unwrap(),
        "mtp://mtp:host=Pixel_7"
    );
    let mut items = vec![
        mtp,
        adb,
        item("10.0.0.2", "10.0.0.2", RemoteSource::Temp),
        item("dev", "10.0.0.3", RemoteSource::Ssh),
        item("prod", "10.0.0.1", RemoteSource::Toml),
    ];
    let spec = crate::app::remote_list::RemoteSortSpec {
        field: crate::app::remote_list::RemoteSortField::Source,
        desc: false,
    };
    crate::app::remote_list::sort_remote_items(&mut items, spec);
    let sources: Vec<RemoteSource> = items.iter().map(|i| i.source).collect();
    assert_eq!(
        sources,
        vec![
            RemoteSource::Toml,
            RemoteSource::Ssh,
            RemoteSource::Temp,
            RemoteSource::Adb,
            RemoteSource::Mtp,
        ]
    );
}

struct ConnectedMockFs;

impl crate::remote::RemoteFs for ConnectedMockFs {
    fn list(
        &self,
        _path: &Path,
    ) -> Result<Vec<crate::remote::RemoteEntry>, crate::remote::RemoteError> {
        Ok(vec![crate::remote::RemoteEntry {
            name: "hello.txt".to_owned(),
            is_dir: false,
            size: 1,
            mtime: 0,
        }])
    }
    fn read(&self, path: &Path) -> Result<Vec<u8>, crate::remote::RemoteError> {
        Err(crate::remote::RemoteError::NotFound(
            path.display().to_string(),
        ))
    }
    fn metadata(
        &self,
        path: &Path,
    ) -> Result<crate::remote::RemoteMeta, crate::remote::RemoteError> {
        Err(crate::remote::RemoteError::NotFound(
            path.display().to_string(),
        ))
    }
}

#[test]
fn remote_connecting_connected_switches_remote_list_to_vfs_normal() {
    let tmp = TempDir::new().unwrap();
    let mut state =
        AppState::new(crate::tab::Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let (tx, rx) = std::sync::mpsc::channel();
    tx.send(crate::app::remote_list::RemoteConnectResult::Connected(
        Box::new(ConnectedMockFs),
    ))
    .unwrap();
    state.remote_connecting = Some(crate::app::remote_list::RemoteConnectingState {
        tab_id: state.active,
        anchor: state.active_tab().focus,
        name: "dev".to_owned(),
        params: None,
        root: PathBuf::from("/"),
        rx,
        error: None,
        pending_result: None,
        gt_pending: false,
    });
    let list_mode = crate::app::InputMode::RemoteSelect(RemoteListState::default());
    let mut msg = Some("残留连接提示".to_owned());
    let next = crate::app::poll_remote_connecting(&mut state, &mut msg, &list_mode);
    assert!(matches!(next, Some(crate::app::InputMode::Normal)));
    assert!(state.remote_connecting.is_none());
    assert!(msg.is_none());
    assert!(state.remote_sessions.contains_key("dev"));
    match &state.active_tab().location {
        crate::tab::Location::Remote { remote, path } => {
            assert_eq!(remote, "dev");
            assert_eq!(path, Path::new("/"));
        }
        other => panic!("expected remote location, got {other:?}"),
    }
    assert!(
        state
            .active_tab()
            .entries
            .iter()
            .any(|e| e.name == "hello.txt")
    );
}

#[test]
fn generic_form_native_cursor_between_chars_and_blink_phase() {
    use crate::app::form::{FormRow, cursor_blink_phase, form_cursor_cell, render_form_inner};
    let area = ratatui::layout::Rect::new(0, 0, 100, 30);
    let mut f = crate::app::remote_form::RemoteFormState::blank();
    if let Some(FormRow::Input { value, .. }) = f.form.rows.get_mut(0) {
        *value = "中文ab".to_owned();
    }
    f.form.focus_input(0);
    f.form.pos = 0;
    let (x0, y0) = form_cursor_cell(area, &f.form).unwrap();
    f.form.pos = 1; // 第一个 CJK 字符之后：插入点后移 2 列
    let (x1, y1) = form_cursor_cell(area, &f.form).unwrap();
    f.form.pos = 2; // 第二个 CJK 字符之后
    let (x2, y2) = form_cursor_cell(area, &f.form).unwrap();
    assert_eq!(x1 - x0, 2);
    assert_eq!(x2 - x1, 2);
    assert_eq!(y0, y1);
    assert_eq!(y1, y2);

    // 保存目标行无文本光标
    f.form.cursor = crate::app::remote_form::FIELD_COUNT;
    assert_eq!(form_cursor_cell(area, &f.form), None);

    // 固定亮相位：真实终端光标定位在字符之间
    f.form.cursor = 0;
    f.form.pos = 2;
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 30)).unwrap();
    t.draw(|frame| render_form_inner(frame, "表单 [INSERT]", &f.form, true))
        .unwrap();
    assert!(t.backend().cursor_visible());
    let pos = t.backend().cursor_position();
    assert_eq!((pos.x, pos.y), (x2, y2));
    // 暗相位 / Normal 态隐藏
    t.draw(|frame| render_form_inner(frame, "表单 [INSERT]", &f.form, false))
        .unwrap();
    assert!(!t.backend().cursor_visible());
    assert!(cursor_blink_phase(0));
    assert!(cursor_blink_phase(529));
    assert!(!cursor_blink_phase(530));
    assert!(cursor_blink_phase(1000));
}
