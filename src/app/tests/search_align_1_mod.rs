//! SEARCH-ALIGN-1：`o`/`O`/`:find` 对齐目录列表回归。

use super::*;
use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

fn click(col: u16, row: u16) -> MouseEvent {
    MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: col,
        row,
        modifiers: ratatui::crossterm::event::KeyModifiers::NONE,
    }
}

#[test]
fn search_align_1_o_panel_mouse_two_step() {
    let tmp = TempDir::new().unwrap();
    let a = tmp.path().join("a.txt");
    let b = tmp.path().join("b.txt");
    fs::write(&a, "a").unwrap();
    fs::write(&b, "b").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let entry = |p: &Path| crate::frecency::ScoredEntry {
        path: p.to_string_lossy().replace('\\', "/"),
        topic: "file".to_owned(),
        keyword: String::new(),
        score: 1.0,
        grade: crate::frecency::Grade::None,
        last_visit: 0,
    };
    state.active_tab_mut().pane_frecency = Some(crate::tab::FrecencyPane {
        entries: vec![entry(&a), entry(&b)],
        cursor: 0,
        ..Default::default()
    });
    let area = ratatui::layout::Rect::new(0, 0, 100, 10);
    let (focused, _) =
        crate::app::render::preview_layout_areas(area, state.active_tab().focus, false);
    let list = crate::app::render::left_list_area(false, focused);
    let x = list.x + 2;
    let y = list.y + 1; // 第二条候选

    let mut msg = None;
    crate::app::keys::handle_mouse(
        &mut state,
        &crate::app::InputMode::Normal,
        &click(x, y),
        &mut msg,
        area,
    );
    assert_eq!(
        state.active_tab().pane_frecency.as_ref().map(|p| p.cursor),
        Some(1),
        "单击未聚焦行应高亮选中，不跳转"
    );

    crate::app::keys::handle_mouse(
        &mut state,
        &crate::app::InputMode::Normal,
        &click(x, y),
        &mut msg,
        area,
    );
    assert!(
        state.active_tab().pane_frecency.is_none(),
        "再次单击已聚焦行应执行跳转"
    );
}

#[test]
fn search_align_1_confirm_back_to_live_find() {
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    assert!(matches!(
        crate::app::live_find_confirm_back(&state),
        crate::app::InputMode::Normal
    ));
    state.live_find = Some(crate::state::LiveFindState::new_find(
        tmp.path().to_path_buf(),
        true,
    ));
    assert!(matches!(
        crate::app::live_find_confirm_back(&state),
        crate::app::InputMode::LiveFind {
            normal: true,
            focus_viewer: false
        }
    ));
}
