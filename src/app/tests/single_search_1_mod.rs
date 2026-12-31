//! SINGLE-SEARCH-1：`zl` 单栏下 `o`/`O`/`:find`/`:grep` 全宽列表 ↔ 全宽预览回归。

use super::*;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn grep_state(tmp: &TempDir, single: bool) -> AppState {
    let file = tmp.path().join("needle.txt");
    fs::write(&file, "alpha\nNEEDLE line\nomega\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.config.ui.layout = Some(if single { "single" } else { "dual" }.to_owned());
    state.live_find = Some(crate::state::LiveFindState::new_grep_with(
        tmp.path().to_path_buf(),
        "NEEDLE".to_owned(),
        vec![crate::search::ResultItem {
            path: file.clone(),
            line: Some(2),
            text: "NEEDLE line".to_owned(),
            size: 23,
        }],
        false,
    ));
    state
}

fn render_live(state: &AppState, focus_viewer: bool) -> String {
    let mut terminal = Terminal::new(TestBackend::new(60, 20)).unwrap();
    terminal
        .draw(|f| crate::app::render::render_live_find(f, state, None, true, focus_viewer))
        .unwrap();
    let buf = terminal.backend().buffer();
    (0..20u16)
        .map(|y| (0..60u16).map(|x| buf[(x, y)].symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn single_search_1_search_layout_areas_full_width_and_dual_unchanged() {
    let area = ratatui::layout::Rect::new(0, 0, 60, 20);
    let (list, preview) = crate::app::render::search_layout_areas(
        area,
        crate::config::LayoutMode::Single,
        crate::tab::Focus::Left,
        false,
        false,
    );
    assert_eq!(list.width, 60);
    assert_eq!(preview.width, 0);
    let (list, preview) = crate::app::render::search_layout_areas(
        area,
        crate::config::LayoutMode::Single,
        crate::tab::Focus::Left,
        false,
        true,
    );
    assert_eq!(list.width, 0);
    assert_eq!(preview.width, 60);
    let (list, preview) = crate::app::render::search_layout_areas(
        area,
        crate::config::LayoutMode::Dual,
        crate::tab::Focus::Left,
        false,
        false,
    );
    assert!(list.width >= 29 && preview.width >= 29);
    assert_eq!(list.width + preview.width, 59);
}

#[test]
fn single_search_1_grep_full_width_list_preview_and_enter_jump() {
    let tmp = TempDir::new().unwrap();
    let mut state = grep_state(&tmp, true);
    let mut msg = None;
    // 进入单栏 :grep：全宽结果列表（Grep 标题），查看区未显示。
    let text = render_live(&state, false);
    assert!(
        text.contains("Grep - [pattern NEEDLE]"),
        "单栏 :grep 进入应为全宽结果列表: {text}"
    );
    assert!(
        !text.contains("omega"),
        "单栏 :grep 进入不应先显示文件内容: {text}"
    );

    // l/Enter 打开全宽内容预览并聚焦。
    let outcome = crate::app::keys::live_find_key(
        &mut state,
        &mut msg,
        key(KeyCode::Char('l')),
        true,
        false,
        19,
        None,
    );
    assert_eq!(
        outcome,
        crate::app::keys::LiveFindOutcome::Stay((None, Some(true)))
    );
    let text = render_live(&state, true);
    assert!(text.contains("omega"), "全宽预览应显示命中内容: {text}");
    assert!(!text.contains("Grep -"), "全宽预览态应隐藏列表标题: {text}");

    // 全宽预览态 Enter 执行 jump_to 并退出搜索视图。
    let outcome = crate::app::keys::live_find_key(
        &mut state,
        &mut msg,
        key(KeyCode::Enter),
        true,
        true,
        19,
        None,
    );
    assert_eq!(outcome, crate::app::keys::LiveFindOutcome::Exit);

    // w 开全宽预览、再 w 返回全宽列表。
    let mut state = grep_state(&tmp, true);
    let outcome = crate::app::keys::live_find_key(
        &mut state,
        &mut msg,
        key(KeyCode::Char('w')),
        true,
        false,
        19,
        None,
    );
    assert_eq!(
        outcome,
        crate::app::keys::LiveFindOutcome::Stay((None, Some(true)))
    );
    assert!(render_live(&state, true).contains("omega"));
    let outcome = crate::app::keys::live_find_key(
        &mut state,
        &mut msg,
        key(KeyCode::Char('w')),
        true,
        true,
        19,
        None,
    );
    assert_eq!(
        outcome,
        crate::app::keys::LiveFindOutcome::Stay((None, Some(false)))
    );
    assert!(render_live(&state, false).contains("Grep"));
}

#[test]
fn single_search_1_dual_grep_behavior_unchanged() {
    let tmp = TempDir::new().unwrap();
    let mut state = grep_state(&tmp, false);
    let mut msg = None;
    // 双栏 :grep 保持默认分屏、w 为切换开关、l 仍跳转退出。
    let text = render_live(&state, false);
    assert!(
        text.contains("omega"),
        "双栏 :grep 默认显示对侧预览: {text}"
    );
    let outcome = crate::app::keys::live_find_key(
        &mut state,
        &mut msg,
        key(KeyCode::Char('w')),
        true,
        false,
        19,
        None,
    );
    assert_eq!(
        outcome,
        crate::app::keys::LiveFindOutcome::Stay((None, None))
    );
    assert!(!state.live_find.as_ref().unwrap().preview_open);
    let outcome = crate::app::keys::live_find_key(
        &mut state,
        &mut msg,
        key(KeyCode::Char('l')),
        true,
        false,
        19,
        None,
    );
    assert_eq!(outcome, crate::app::keys::LiveFindOutcome::Exit);
}

#[test]
fn single_search_1_frecency_w_content_preview_and_esc_back() {
    let tmp = TempDir::new().unwrap();
    let png = tmp.path().join("pic.png");
    // 最小合法 PNG 头不足以完整解码，但 is_image_file 按扩展名判定。
    fs::write(&png, b"\x89PNG\r\n\x1a\n").unwrap();
    let entry = crate::frecency::ScoredEntry {
        path: png.to_string_lossy().replace('\\', "/"),
        topic: "file".to_owned(),
        keyword: String::new(),
        score: 1.0,
        grade: crate::frecency::Grade::None,
        last_visit: 0,
    };
    let mut state = frec_state_with(vec![entry], "");
    state.config.ui.layout = Some("single".to_owned());
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    crate::app::keys::frec_pane_key(
        &mut state,
        &mut input,
        &mut msg,
        key(KeyCode::Char('w')),
        19,
    );
    let pane = state.active_tab().pane_frecency.as_ref().unwrap();
    assert!(
        pane.preview_open && pane.preview_focus,
        "单栏 o 图片 w 应开全宽预览并聚焦"
    );
    assert!(
        !pane.preview_metadata_only,
        "单栏 o 图片 w 跳过元数据中间态"
    );
    // 预览焦点下 w/Esc 关闭全宽预览回列表。
    crate::app::keys::frec_pane_key(
        &mut state,
        &mut input,
        &mut msg,
        key(KeyCode::Char('w')),
        19,
    );
    let pane = state.active_tab().pane_frecency.as_ref().unwrap();
    assert!(!pane.preview_open && !pane.preview_focus);
}

#[test]
fn single_search_1_mouse_hit_matches_full_width_geometry() {
    let tmp = TempDir::new().unwrap();
    let area = ratatui::layout::Rect::new(0, 0, 60, 20);
    let state = grep_state(&tmp, true);
    let lf = state.live_find.as_ref().unwrap();
    // 单栏列表态：右半屏列 50 也应命中结果行；预览态列表零宽 → 不命中。
    assert_eq!(
        crate::app::render::live_find_click_index_with(
            lf,
            area,
            crate::config::LayoutMode::Single,
            crate::tab::Focus::Left,
            false,
            50,
            3,
        ),
        Some(0),
    );
    assert_eq!(
        crate::app::render::live_find_click_index_with(
            lf,
            area,
            crate::config::LayoutMode::Single,
            crate::tab::Focus::Left,
            true,
            50,
            3,
        ),
        None,
    );
    assert_eq!(
        crate::app::render::frecency_click_index_with(
            area,
            crate::config::LayoutMode::Single,
            crate::tab::Focus::Left,
            false,
            false,
            0,
            50,
            2,
        ),
        Some(0),
    );
}
