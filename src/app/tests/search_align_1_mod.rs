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

#[test]
fn search_align_1_s2_external_keys_e_gi_s() {
    use crate::app::keys::{LiveFindExternal, LiveFindOutcome};
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("alpha.txt");
    let sub = tmp.path().join("sub");
    fs::write(&file, "hello").unwrap();
    fs::create_dir(&sub).unwrap();
    let lf = crate::state::LiveFindState::new_find_with(
        tmp.path().to_path_buf(),
        String::new(),
        vec![crate::search::ResultItem {
            path: file.clone(),
            line: None,
            text: String::new(),
            size: 5,
        }],
        false,
    );
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.live_find = Some(lf);
    let mut msg = None;
    let key = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);

    // e：编辑当前结果文件。
    assert_eq!(
        live_find_key(&mut state, &mut msg, key('e'), true, false, 12, None),
        LiveFindOutcome::External(LiveFindExternal::Edit { path: file.clone() })
    );
    // s：起始目录取当前结果文件父目录。
    assert_eq!(
        live_find_key(&mut state, &mut msg, key('s'), true, false, 12, None),
        LiveFindOutcome::External(LiveFindExternal::Shell {
            dir: tmp.path().to_path_buf()
        })
    );
    // gi：两键序列，基于当前结果目录向上找 git 仓库。
    let _ = live_find_key(&mut state, &mut msg, key('g'), true, false, 12, None);
    assert_eq!(
        live_find_key(&mut state, &mut msg, key('i'), true, false, 12, None),
        LiveFindOutcome::External(LiveFindExternal::GitTui {
            dir: tmp.path().to_path_buf()
        })
    );
    // g_pending 不破坏 gg 导航。
    let _ = live_find_key(&mut state, &mut msg, key('g'), true, false, 12, None);
    let _ = live_find_key(&mut state, &mut msg, key('g'), true, false, 12, None);
    assert_eq!(state.live_find.as_ref().unwrap().g_pending, None);

    // 目录结果上 e 提示不支持编辑。
    let mut lf = crate::state::LiveFindState::new_find_with(
        tmp.path().to_path_buf(),
        String::new(),
        vec![crate::search::ResultItem {
            path: sub.clone(),
            line: None,
            text: String::new(),
            size: 0,
        }],
        false,
    );
    lf.sync_preview_to_selection();
    state.live_find = Some(lf);
    assert_eq!(
        live_find_key(&mut state, &mut msg, key('e'), true, false, 12, None),
        LiveFindOutcome::Stay((None, None))
    );
    assert_eq!(msg.as_deref(), Some("目录不支持编辑"));
}

#[test]
fn fix_sa1_1_live_find_mouse_two_click_jumps_and_exits() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path().join("root");
    let sub = root.join("sub");
    fs::create_dir_all(&sub).unwrap();
    let target = root.join("target.txt");
    let other = sub.join("other.txt");
    fs::write(&target, "t").unwrap();
    fs::write(&other, "o").unwrap();

    let mut lf = crate::state::LiveFindState::new_find_with(
        root.clone(),
        String::new(),
        vec![
            crate::search::ResultItem {
                path: target.clone(),
                line: None,
                text: String::new(),
                size: 1,
            },
            crate::search::ResultItem {
                path: other.clone(),
                line: None,
                text: String::new(),
                size: 1,
            },
        ],
        false,
    );
    lf.cursor = 1;
    let mut state = AppState::new(Tab::from_physical(&sub, Config::default()).unwrap());
    state.live_find = Some(lf);
    let mode = crate::app::InputMode::LiveFind {
        normal: true,
        focus_viewer: false,
    };
    let area = ratatui::layout::Rect::new(0, 0, 100, 10);
    let (focused, _) =
        crate::app::render::preview_layout_areas(area, state.active_tab().focus, false);
    let list = crate::app::render::left_list_area(false, focused);
    let x = list.x + 2;
    let y0 = list.y; // 第一条结果 target.txt

    let mut msg = None;
    assert_eq!(
        crate::app::keys::handle_mouse(&mut state, &mode, &click(x, y0), &mut msg, area),
        crate::app::keys::MouseOutcome::Continue,
        "单击未聚焦行仅高亮，不跳转"
    );
    assert_eq!(state.live_find.as_ref().unwrap().cursor, 0);
    assert_eq!(state.active_tab().location.base_dir(), sub.as_path());

    assert_eq!(
        crate::app::keys::handle_mouse(&mut state, &mode, &click(x, y0), &mut msg, area),
        crate::app::keys::MouseOutcome::ExitLiveFind,
        "再次单击已聚焦行应执行跳转并退出搜索视图"
    );
    assert_eq!(
        state.active_tab().location.base_dir(),
        root.as_path(),
        "应已跳转到目标文件父目录"
    );
    assert!(msg.as_deref().unwrap_or_default().starts_with("定位 "));
}
