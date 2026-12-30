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

#[test]
fn fix_sa1_2_frecency_multi_delete_confirm_unified_style() {
    use crate::tab::{FrecencyConfirm, FrecencyConfirmAction};
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let targets: Vec<(String, String)> = (0..9)
        .map(|i| ("file".to_owned(), format!("/tmp/item_{i:02}.txt")))
        .collect();
    let lines: Vec<String> = targets.iter().map(|(_, p)| p.clone()).collect();
    let entries: Vec<crate::frecency::ScoredEntry> = targets
        .iter()
        .map(|(topic, p)| crate::frecency::ScoredEntry {
            path: p.clone(),
            topic: topic.clone(),
            keyword: String::new(),
            score: 1.0,
            grade: crate::frecency::Grade::None,
            last_visit: 0,
        })
        .collect();
    state.active_tab_mut().pane_frecency = Some(crate::tab::FrecencyPane {
        entries,
        pending_confirm: Some(FrecencyConfirm {
            title: "删除选中记录".to_owned(),
            lines,
            action: FrecencyConfirmAction::Delete(targets),
            cursor: 0,
            scroll: 0,
        }),
        ..Default::default()
    });

    // TestBackend：标题含总数、列表含右侧滚动条、底栏含 j/k 浏览。
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(90, 20)).unwrap();
    terminal
        .draw(|f| crate::app::render::render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut screen = String::new();
    for y in 0..20u16 {
        for x in 0..90u16 {
            screen.push_str(buf[(x, y)].symbol());
        }
    }
    let compact = screen.replace(' ', "");
    assert!(
        compact.contains("是否删除选定的9条记录"),
        "标题应显示选中总数; screen={screen}"
    );
    assert!(compact.contains("▮"), "应显示模拟滚动条");
    assert!(compact.contains("j/k浏览"), "底栏应提示 j/k 浏览");

    // j/k 导航，cursor 钳制到 N-1，scroll 跟随。
    let mut input = InputState::default();
    let mut msg = None;
    for _ in 0..12 {
        let _ = crate::app::keys::frec_pane_key(
            &mut state,
            &mut input,
            &mut msg,
            KeyEvent::new(KeyCode::Char('j'), KeyModifiers::NONE),
            20,
        );
    }
    let confirm = state
        .active_tab()
        .pane_frecency
        .as_ref()
        .unwrap()
        .pending_confirm
        .as_ref()
        .unwrap();
    assert_eq!(confirm.cursor, 8, "光标钳制到 N-1");
    assert!(confirm.scroll > 0, "滚动条位置随 j 推进");
    let _ = crate::app::keys::frec_pane_key(
        &mut state,
        &mut input,
        &mut msg,
        KeyEvent::new(KeyCode::Char('k'), KeyModifiers::NONE),
        20,
    );
    let confirm = state
        .active_tab()
        .pane_frecency
        .as_ref()
        .unwrap()
        .pending_confirm
        .as_ref()
        .unwrap();
    assert_eq!(confirm.cursor, 7);

    // 取消后清空确认但不关闭 o 面板。
    let _ = crate::app::keys::frec_pane_key(
        &mut state,
        &mut input,
        &mut msg,
        KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE),
        20,
    );
    let pane = state.active_tab().pane_frecency.as_ref().unwrap();
    assert!(pane.pending_confirm.is_none());
    assert_eq!(pane.entries.len(), 9);
}

#[test]
fn fix_sa1_3_live_find_confirm_keeps_result_list_and_selection_visible() {
    let tmp = TempDir::new().unwrap();
    let paths: Vec<std::path::PathBuf> = ["alpha.txt", "beta.txt", "gamma.txt"]
        .iter()
        .map(|n| tmp.path().join(n))
        .collect();
    for p in &paths {
        fs::write(p, "x").unwrap();
    }
    let mut lf = crate::state::LiveFindState::new_find_with(
        tmp.path().to_path_buf(),
        String::new(),
        paths
            .iter()
            .map(|p| crate::search::ResultItem {
                path: p.clone(),
                line: None,
                text: String::new(),
                size: 1,
            })
            .collect(),
        false,
    );
    lf.tags.insert(0);
    lf.tags.insert(2);
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.live_find = Some(lf);
    let mode = crate::app::InputMode::ConfirmLiveFindDelete {
        cursor: 0,
        scroll: 0,
        paths: paths.clone(),
    };

    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 24)).unwrap();
    terminal
        .draw(|f| crate::app::render::render(f, &state, &mode, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut screen = String::new();
    for y in 0..24u16 {
        for x in 0..100u16 {
            screen.push_str(buf[(x, y)].symbol());
        }
    }
    let compact = screen.replace(' ', "");
    assert!(
        compact.contains("alpha.txt")
            && compact.contains("beta.txt")
            && compact.contains("gamma.txt"),
        "确认弹窗下 O 的结果列表仍完整可见: {screen}"
    );
    assert!(
        compact.contains("已标记2项"),
        "选中/tag 状态仍可见: {screen}"
    );
    // 底层 O 列表的 tag 高亮样式保持可见（确认弹窗矩形之外）。
    let has_tag_style = (0..40u16).any(|x| {
        (2..5u16).any(|y| {
            buf[(x, y)]
                .style()
                .add_modifier
                .contains(Modifier::REVERSED)
        })
    });
    assert!(has_tag_style, "底层结果列表应保留 tag 选中样式");
    assert!(
        compact.contains("是否删除选定的3个文件"),
        "删除确认弹窗仍显示: {screen}"
    );
}

#[test]
fn fix_sa1_4_live_find_renders_only_visible_rows() {
    let tmp = TempDir::new().unwrap();
    let items: Vec<crate::search::ResultItem> = (0..200)
        .map(|i| crate::search::ResultItem {
            path: tmp.path().join(format!("item_{i:03}.txt")),
            line: None,
            text: String::new(),
            size: 1,
        })
        .collect();
    let mut lf = crate::state::LiveFindState::new_find_with(
        tmp.path().to_path_buf(),
        String::new(),
        items,
        false,
    );
    lf.cursor = 150;
    lf.sync_preview_to_selection();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.live_find = Some(lf);
    let mode = crate::app::InputMode::LiveFind {
        normal: true,
        focus_viewer: false,
    };
    let (start, take) = crate::app::render::live_find_visible_window(150, 17);
    assert_eq!((start, take), (134, 17));

    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 20)).unwrap();
    terminal
        .draw(|f| crate::app::render::render(f, &state, &mode, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut screen = String::new();
    for y in 0..20u16 {
        for x in 0..100u16 {
            screen.push_str(buf[(x, y)].symbol());
        }
    }
    assert!(screen.contains("item_150.txt"), "当前光标行可见");
    assert!(screen.contains("item_134.txt"), "可见窗口首行可见");
    assert!(
        !screen.contains("item_000.txt"),
        "不可见行不应被构造进 ListItem"
    );
    assert!(screen.contains("151/200"), "N/M 仍按全量结果计数");
}

#[test]
fn fix_sa1_4_find_preview_closed_skips_file_read() {
    let tmp = TempDir::new().unwrap();
    let big = tmp.path().join("big.txt");
    fs::write(&big, "line\n".repeat(10_000)).unwrap();
    let mut lf = crate::state::LiveFindState::new_find_with(
        tmp.path().to_path_buf(),
        String::new(),
        vec![crate::search::ResultItem {
            path: big.clone(),
            line: None,
            text: String::new(),
            size: 50_000,
        }],
        false,
    );
    assert!(!lf.preview_open, "O/:find 默认不开启预览");
    lf.sync_preview_to_selection();
    assert!(lf.preview_lines.is_empty(), "预览关闭时不应读盘");

    // w 开启预览后应正常读取。
    lf.preview_open = true;
    lf.sync_preview_to_selection();
    assert_eq!(lf.preview_lines.len(), 10_000);
}

#[test]
fn sa1_followup_1_frecency_esc_clears_selection_then_closes() {
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("a.txt");
    fs::write(&file, "a").unwrap();
    let entry = crate::frecency::ScoredEntry {
        path: file.to_string_lossy().replace('\\', "/"),
        topic: "file".to_owned(),
        keyword: String::new(),
        score: 1.0,
        grade: crate::frecency::Grade::None,
        last_visit: 0,
    };
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().pane_frecency = Some(crate::tab::FrecencyPane {
        entries: vec![entry],
        visual: Some(0),
        ..crate::app::tests::frecency_pane_fixture(true, false)
    });
    state.frecency_tags.insert(0);
    let mut input = InputState::default();
    let mut msg = None;
    fn press(
        state: &mut AppState,
        input: &mut InputState,
        msg: &mut Option<String>,
        key: KeyEvent,
    ) {
        let _ = crate::app::keys::frec_pane_key(state, input, msg, key, 20);
    }
    let esc = KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE);
    // Visual 态 Esc 先退 Visual（tags 保留），Normal 态 Esc 再清 tags，最后才关闭面板。
    press(&mut state, &mut input, &mut msg, esc);
    assert!(
        state.active_tab().pane_frecency.is_some(),
        "Visual Esc 不关闭面板"
    );
    assert!(
        state
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .visual
            .is_none()
    );
    assert_eq!(state.frecency_tags.len(), 1, "Visual Esc 不清已提交 tags");
    press(&mut state, &mut input, &mut msg, esc);
    assert!(
        state.active_tab().pane_frecency.is_some(),
        "有 tags 时 Normal Esc 不关闭面板"
    );
    assert!(
        state.frecency_tags.is_empty(),
        "Normal Esc 应清空 frecency_tags"
    );
    press(&mut state, &mut input, &mut msg, esc);
    assert!(state.active_tab().pane_frecency.is_none());
    assert!(state.frecency_tags.is_empty());

    // Enter/l 关闭面板同样清零残留 tags。
    state.active_tab_mut().pane_frecency = Some(crate::tab::FrecencyPane {
        entries: vec![crate::frecency::ScoredEntry {
            path: file.to_string_lossy().replace('\\', "/"),
            topic: "file".to_owned(),
            keyword: String::new(),
            score: 1.0,
            grade: crate::frecency::Grade::None,
            last_visit: 0,
        }],
        ..crate::app::tests::frecency_pane_fixture(true, false)
    });
    state.frecency_tags.insert(0);
    press(
        &mut state,
        &mut input,
        &mut msg,
        KeyEvent::new(KeyCode::Char('l'), KeyModifiers::NONE),
    );
    assert!(state.active_tab().pane_frecency.is_none());
    assert!(state.frecency_tags.is_empty(), "跳转关闭面板也应清空 tags");
}

#[test]
fn sa1_followup_1_live_find_esc_clears_selection_then_exits() {
    use crate::app::keys::LiveFindOutcome;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    let tmp = TempDir::new().unwrap();
    let items: Vec<crate::search::ResultItem> = ["a.txt", "b.txt", "c.txt"]
        .iter()
        .map(|n| crate::search::ResultItem {
            path: tmp.path().join(n),
            line: None,
            text: String::new(),
            size: 1,
        })
        .collect();
    let mut lf = crate::state::LiveFindState::new_find_with(
        tmp.path().to_path_buf(),
        String::new(),
        items,
        false,
    );
    lf.tags.insert(0);
    lf.tags.insert(2);
    lf.visual = Some(0);
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.live_find = Some(lf);
    let mut msg = None;
    let esc = KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE);

    // Visual Esc 退 Visual；Normal Esc 清 tags；再 Esc 退出 S2。
    assert_eq!(
        live_find_key(&mut state, &mut msg, esc, true, false, 12, None),
        LiveFindOutcome::Stay((None, None)),
        "Visual Esc 留在 S2"
    );
    assert!(state.live_find.as_ref().unwrap().visual.is_none());
    assert_eq!(state.live_find.as_ref().unwrap().tags.len(), 2);
    assert_eq!(
        live_find_key(&mut state, &mut msg, esc, true, false, 12, None),
        LiveFindOutcome::Stay((None, None)),
        "有 tags 时 Normal Esc 留在 S2"
    );
    assert!(
        state.live_find.as_ref().unwrap().tags.is_empty(),
        "Normal Esc 清 tags"
    );
    assert_eq!(
        live_find_key(&mut state, &mut msg, esc, true, false, 12, None),
        LiveFindOutcome::Exit,
        "再按 Esc 退出搜索视图"
    );
}

#[test]
fn fix_grep_perf_1_visible_rows_and_click_alignment() {
    let tmp = TempDir::new().unwrap();
    let mut items = Vec::new();
    for f in 0..10 {
        let path = tmp.path().join(format!("file_{f:02}.txt"));
        fs::write(&path, "needle\n").unwrap();
        for m in 0..10 {
            items.push(crate::search::ResultItem {
                path: path.clone(),
                line: Some(m + 1),
                text: format!("needle {f:02}-{m:02}"),
                size: 7,
            });
        }
    }
    let mut lf = crate::state::LiveFindState::new_grep_with(
        tmp.path().to_path_buf(),
        "needle".to_owned(),
        items,
        false,
    );
    lf.cursor = 55; // 第 6 个文件的第 6 条匹配
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.live_find = Some(lf);
    let mode = crate::app::InputMode::LiveFind {
        normal: true,
        focus_viewer: false,
    };
    let area = ratatui::layout::Rect::new(0, 0, 100, 20);
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 20)).unwrap();
    terminal
        .draw(|f| crate::app::render::render(f, &state, &mode, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut screen = String::new();
    for y in 0..20u16 {
        for x in 0..100u16 {
            screen.push_str(buf[(x, y)].symbol());
        }
    }
    assert!(screen.contains("needle 05-05"), "当前光标匹配行可见");
    assert!(
        !screen.contains("needle 00-00"),
        "不可见的匹配行不应构造进 ListItem"
    );

    // 行映射与鼠标命中同源：每个可见渲染行点击应得到该行的 filtered 下标。
    let lf = state.live_find.as_ref().unwrap();
    let map = crate::app::render::live_find_row_map(lf);
    let selected_row = map.iter().position(|m| *m == Some(lf.cursor)).unwrap_or(0);
    let (start, _) = crate::app::render::live_find_visible_window(selected_row, 17);
    let (focused, _) =
        crate::app::render::preview_layout_areas(area, state.active_tab().focus, false);
    let list = crate::app::render::left_list_area(false, focused);
    for y in list.y..list.y + list.height {
        let expected = map.get(start + (y - list.y) as usize).copied().flatten();
        let got = crate::app::render::live_find_click_index(
            lf,
            area,
            state.active_tab().focus,
            list.x + 2,
            y,
        );
        assert_eq!(got, expected, "grep 文件层标题与匹配行点击不应错位");
    }
    // 点击当前光标显示行（selected_row 对应的可见行）得到 lf.cursor。
    let cursor_y = list.y + (selected_row - start) as u16;
    assert_eq!(
        crate::app::render::live_find_click_index(
            lf,
            area,
            state.active_tab().focus,
            list.x + 2,
            cursor_y,
        ),
        Some(lf.cursor)
    );
}

#[test]
fn fix_grep_perf_3_tab_switch_during_scan() {
    use crate::app::keys::{MouseOutcome, live_find_switch_tab_key};
    use ratatui::crossterm::event::{KeyCode, KeyModifiers};

    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state
        .tabs
        .push(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut lf = crate::state::LiveFindState::new_grep_with(
        tmp.path().to_path_buf(),
        "needle".to_owned(),
        vec![],
        false,
    );
    lf.scanning = true;
    lf.g_pending = Some(1);
    state.live_find = Some(lf);

    // 扫描中 g 挂起 + t/T 切标签；g_pending 清除，后台 stop 由调用方设置。
    assert!(live_find_switch_tab_key(
        &mut state,
        Some(2),
        KeyCode::Char('t')
    ));
    assert_eq!(state.active, 1, "Ngt 应切到第 2 个标签");
    assert_eq!(state.live_find.as_ref().unwrap().g_pending, None);
    assert!(
        state.live_find.as_ref().unwrap().scanning,
        "扫描态由调用方停止"
    );

    // 鼠标点击标签栏返回 SwitchTab。
    let area = ratatui::layout::Rect::new(0, 0, 100, 20);
    let mut msg = None;
    let mode = crate::app::InputMode::LiveFind {
        normal: true,
        focus_viewer: false,
    };
    let col = (0..area.width)
        .find(|&c| crate::app::render::tab_bar_hit_test(&state, area.width, c) == Some(1))
        .unwrap();
    let click_tab2 = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: col,
        row: 0,
        modifiers: KeyModifiers::NONE,
    };
    assert_eq!(
        crate::app::keys::handle_mouse(&mut state, &mode, &click_tab2, &mut msg, area),
        MouseOutcome::SwitchTab(2),
        "后台搜索中鼠标点标签栏应可切标签"
    );
}

#[test]
fn fix_grep_perf_2_tab_switch_preserves_search_state_and_stash_cleanup() {
    use std::sync::atomic::Ordering::Relaxed;

    let tmp = TempDir::new().unwrap();
    let a = tmp.path().join("a.txt");
    fs::write(&a, "needle one\nneedle two\n").unwrap();
    let items = (1..=2)
        .map(|ln| crate::search::ResultItem {
            path: a.clone(),
            line: Some(ln),
            text: format!("needle {ln}"),
            size: 0,
        })
        .collect();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state
        .tabs
        .push(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut lf = crate::state::LiveFindState::new_grep_with(
        tmp.path().to_path_buf(),
        "needle".to_owned(),
        items,
        false,
    );
    lf.scanning = true;
    lf.cursor = 1;
    state.live_find = Some(lf);
    let mut mode = crate::app::InputMode::LiveFind {
        normal: true,
        focus_viewer: false,
    };

    // 切到 tab 2：暂存 tab 1 的搜索视图与模式，后台 stop 不被置位。
    let before = state.active;
    state.goto_tab(2);
    crate::app::sync_live_find_across_tab_switch(&mut state, before, &mut mode);
    assert!(state.live_find.is_none());
    assert_eq!(mode, crate::app::InputMode::Normal);
    let stash = state
        .live_find_stashes
        .get(&0)
        .expect("tab 1 搜索状态已暂存");
    assert!(!stash.0.stop.load(Relaxed), "后台扫描不应被停止");
    assert_eq!(stash.0.cursor, 1);
    assert_eq!(
        stash.1,
        crate::app::InputMode::LiveFind {
            normal: true,
            focus_viewer: false
        }
    );

    // 切回 tab 1：结果列表、光标与模式原样恢复。
    let before = state.active;
    state.goto_tab(1);
    crate::app::sync_live_find_across_tab_switch(&mut state, before, &mut mode);
    let lf = state.live_find.as_ref().expect("搜索视图已恢复");
    assert_eq!(lf.all.len(), 2);
    assert_eq!(lf.cursor, 1);
    assert_eq!(
        mode,
        crate::app::InputMode::LiveFind {
            normal: true,
            focus_viewer: false
        }
    );
    assert!(state.live_find_stashes.is_empty());

    // 关闭其它标签不误停本标签暂存；关闭拥有搜索会话的标签时停止后台扫描。
    let lf2 = crate::state::LiveFindState::new_grep_with(
        tmp.path().to_path_buf(),
        "needle".to_owned(),
        vec![],
        false,
    );
    let stop_flag = lf2.stop.clone();
    state.live_find = Some(lf2);
    mode = crate::app::InputMode::LiveFind {
        normal: true,
        focus_viewer: false,
    };
    let before = state.active;
    state.goto_tab(2);
    crate::app::sync_live_find_across_tab_switch(&mut state, before, &mut mode);
    assert!(state.live_find_stashes.contains_key(&0));
    assert!(!state.close_tab(), "关闭 tab 2 不应退出应用");
    assert!(state.live_find_stashes.contains_key(&0), "tab 1 暂存保留");
    assert!(!stop_flag.load(Relaxed), "后台扫描不应被误停");

    // close_tab 后 active 自动回退到下标 0；模拟主循环用关闭前的 active_before=1 触发恢复。
    crate::app::sync_live_find_across_tab_switch(&mut state, 1, &mut mode);
    assert!(state.live_find.is_some(), "tab 1 搜索会话恢复");
    assert!(state.close_tab(), "关闭最后一个标签 → 退出应用");
    assert!(
        stop_flag.load(Relaxed),
        "关闭持有搜索会话的标签应停止后台扫描"
    );
    assert!(state.live_find_stashes.is_empty());
}
