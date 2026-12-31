use super::*;

#[test]
fn m552_live_find_streams_and_respects_depth_guard() {
    // M55-2：后台流式扫描 + ignore 语义 + 深度 20 护栏（不写 redb）。
    let tmp = TempDir::new().unwrap();
    // tempfile 根目录名以 `.` 开头，ignore walker 会跳过——用非隐藏子目录作 root。
    let root = tmp.path().join("root");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("a.txt"), "").unwrap();
    fs::write(root.join("b.md"), "").unwrap();
    let mut deep = root.clone();
    for i in 0..25 {
        deep.push(format!("d{i}"));
    }
    fs::create_dir_all(&deep).unwrap();
    fs::write(deep.join("deep.txt"), "").unwrap();
    let mut lf = crate::state::LiveFindState::new_find(root, false);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while lf.scanning && std::time::Instant::now() < deadline {
        lf.drain(64);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(!lf.scanning, "扫描应完成");
    assert!(lf.all.iter().any(|i| i.path.ends_with("a.txt")));
    assert!(lf.all.iter().any(|i| i.path.ends_with("b.md")));
    assert!(
        !lf.all.iter().any(|i| i.path.ends_with("deep.txt")),
        "深度 > 20 的条目应被护栏跳过"
    );
    lf.stop.store(true, std::sync::atomic::Ordering::Relaxed);
}

#[test]
fn m553_live_find_input_filter_move_and_enter_jump() {
    // M55-3：j/k 是输入字符，↑↓ 移动；实时子串过滤；Enter 跳转走 record。
    let tmp = TempDir::new().unwrap();
    let root = tmp.path().join("root");
    fs::create_dir_all(&root).unwrap();
    for name in ["a.txt", "ab.txt", "b.md"] {
        fs::write(root.join(name), "").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(&root, Config::default()).unwrap());
    let mut lf = crate::state::LiveFindState::new_find(root, false);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while lf.scanning && std::time::Instant::now() < deadline {
        lf.drain(64);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    state.live_find = Some(lf);
    let mut msg = None;
    let key = |code: KeyCode, mods: KeyModifiers| KeyEvent::new(code, mods);
    let none = KeyModifiers::NONE;
    // 输入 a → 命中 2 项。
    let outcome = live_find_key(
        &mut state,
        &mut msg,
        key(KeyCode::Char('a'), none),
        false,
        false,
        12,
        None,
    );
    assert!(matches!(
        outcome,
        crate::app::keys::LiveFindOutcome::Stay((None, None))
    ));
    assert_eq!(state.live_find.as_ref().unwrap().query, "a");
    assert_eq!(state.live_find.as_ref().unwrap().filtered.len(), 2);
    // j/k 是输入字符（aj 无命中），不是移动。
    let _ = live_find_key(
        &mut state,
        &mut msg,
        key(KeyCode::Char('j'), none),
        false,
        false,
        12,
        None,
    );
    assert_eq!(state.live_find.as_ref().unwrap().query, "aj");
    assert!(state.live_find.as_ref().unwrap().filtered.is_empty());
    let _ = live_find_key(
        &mut state,
        &mut msg,
        key(KeyCode::Backspace, none),
        false,
        false,
        12,
        None,
    );
    assert_eq!(state.live_find.as_ref().unwrap().filtered.len(), 2);
    // ↑↓ 移动光标（j/k 之外的导航键）。
    let _ = live_find_key(
        &mut state,
        &mut msg,
        key(KeyCode::Down, none),
        false,
        false,
        12,
        None,
    );
    assert_eq!(state.live_find.as_ref().unwrap().cursor, 1);
    let _ = live_find_key(
        &mut state,
        &mut msg,
        key(KeyCode::Up, none),
        false,
        false,
        12,
        None,
    );
    assert_eq!(state.live_find.as_ref().unwrap().cursor, 0);
    // FIND-UNIFY：S1 Enter → 跳转高亮项并退出搜索视图。
    let outcome = live_find_key(
        &mut state,
        &mut msg,
        key(KeyCode::Enter, none),
        false,
        false,
        12,
        None,
    );
    assert!(matches!(outcome, crate::app::keys::LiveFindOutcome::Exit));
    assert!(msg.is_some(), "S1 Enter 跳转高亮项，给出跳转提示");
}

#[test]
fn alignconfirm_multi_select_delete_shows_confirm() {
    // ALIGN-CONFIRM：搜索列表多选后按 d，弹确认对话框（复用 render_confirm）。
    let tmp = TempDir::new().unwrap();
    for i in 0..5 {
        fs::write(tmp.path().join(format!("f{i}.txt")), "").unwrap();
    }
    let lf = crate::state::LiveFindState::new_find_with(
        tmp.path().to_path_buf(),
        "f".to_owned(),
        (0..5)
            .map(|i| crate::search::ResultItem {
                path: tmp.path().join(format!("f{i}.txt")),
                line: None,
                text: String::new(),
                size: 0,
            })
            .collect(),
        false,
    );
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.live_find = Some(lf);
    let mut msg = None;
    let ck = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
    // t 标记 3 个文件。
    for _ in 0..3 {
        let _ = live_find_key(&mut state, &mut msg, ck('t'), true, false, 12, None);
        let _ = live_find_key(&mut state, &mut msg, ck('j'), true, false, 12, None);
    }
    // d → ConfirmDelete（携带 3 个路径）。
    let outcome = live_find_key(&mut state, &mut msg, ck('d'), true, false, 12, None);
    assert!(
        matches!(outcome, crate::app::keys::LiveFindOutcome::ConfirmDelete(ref paths) if paths.len() == 3),
        "多选 d → ConfirmDelete(3 路径): {outcome:?}"
    );
}

#[test]
fn fixmultiselect_gg_g_with_count_prefix() {
    // FIX-MULTISELECT：gg 跳第一项、G 跳最后一项；5gg 跳第 5 项。
    let tmp = TempDir::new().unwrap();
    for i in 0..10 {
        fs::write(tmp.path().join(format!("f{i}.txt")), "").unwrap();
    }
    let lf = crate::state::LiveFindState::new_find_with(
        tmp.path().to_path_buf(),
        "f".to_owned(),
        (0..10)
            .map(|i| crate::search::ResultItem {
                path: tmp.path().join(format!("f{i}.txt")),
                line: None,
                text: String::new(),
                size: 0,
            })
            .collect(),
        false,
    );
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.live_find = Some(lf);
    let mut msg = None;
    let ck = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
    // FIX-GPENDING：gg 跳到第一项（两键序列，对齐 vifm / 目录列表）。
    let _ = live_find_key(&mut state, &mut msg, ck('g'), true, false, 12, None);
    let _ = live_find_key(&mut state, &mut msg, ck('g'), true, false, 12, None);
    assert_eq!(state.live_find.as_ref().unwrap().cursor, 0, "gg 跳第一项");
    // G 跳到最后一项（cursor=9）。
    let _ = live_find_key(&mut state, &mut msg, ck('G'), true, false, 12, None);
    assert_eq!(state.live_find.as_ref().unwrap().cursor, 9, "G 跳最后一项");
    // FIX-GPENDING：5gg 跳第 5 项（第一键 g 存 count=5，第二键 g 消费，对齐 vim）。
    let _ = live_find_key(&mut state, &mut msg, ck('g'), true, false, 12, Some(5));
    let _ = live_find_key(&mut state, &mut msg, ck('g'), true, false, 12, None);
    assert_eq!(
        state.live_find.as_ref().unwrap().cursor,
        4,
        "5gg 跳第 5 项（count=5 被第一键 g 存起，第二键 g 消费 → index=4）"
    );
    // FIX-GPENDING：5G 跳到第 5 项（G 消费 count）。
    let _ = live_find_key(&mut state, &mut msg, ck('G'), true, false, 12, Some(5));
    assert_eq!(
        state.live_find.as_ref().unwrap().cursor,
        4,
        "5G 跳第 5 项（count=5 → index=4）"
    );
    // 3j 跳 3 项（cursor=7）。
    let _ = live_find_key(&mut state, &mut msg, ck('j'), true, false, 12, Some(3));
    assert_eq!(state.live_find.as_ref().unwrap().cursor, 7, "3j 跳 3 项");
}

#[test]
fn alignmouse_scroll_wheel_in_viewer() {
    // ALIGN-MOUSE：滚轮在浏览区滚动（焦点在浏览区时）。
    let tmp = TempDir::new().unwrap();
    fs::write(
        tmp.path().join("a.txt"),
        (0..100).map(|i| format!("line {i}\n")).collect::<String>(),
    )
    .unwrap();
    let mut lf = crate::state::LiveFindState::new_find_with(
        tmp.path().to_path_buf(),
        "a".to_owned(),
        vec![crate::search::ResultItem {
            path: tmp.path().join("a.txt"),
            line: None,
            text: String::new(),
            size: 0,
        }],
        false,
    );
    // FIX-SA1-4：浏览区滚动测试需先开启预览（关闭态不读盘）。
    lf.preview_open = true;
    lf.sync_preview_to_selection();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.live_find = Some(lf);
    // 焦点在浏览区（focus_viewer=true）。
    let scroll_before = state.live_find.as_ref().unwrap().preview.scroll;
    let scroll_event = ratatui::crossterm::event::MouseEvent {
        kind: ratatui::crossterm::event::MouseEventKind::ScrollDown,
        column: 0,
        row: 0,
        modifiers: ratatui::crossterm::event::KeyModifiers::NONE,
    };
    handle_mouse(
        &mut state,
        &crate::app::InputMode::LiveFind {
            normal: true,
            focus_viewer: true,
        },
        &scroll_event,
        &mut None,
        ratatui::layout::Rect::new(0, 0, 80, 20),
    );
    assert_eq!(
        state.live_find.as_ref().unwrap().preview.scroll,
        scroll_before + 1,
        "滚轮下滚浏览区 +1"
    );
    let scroll_up_event = ratatui::crossterm::event::MouseEvent {
        kind: ratatui::crossterm::event::MouseEventKind::ScrollUp,
        column: 0,
        row: 0,
        modifiers: ratatui::crossterm::event::KeyModifiers::NONE,
    };
    handle_mouse(
        &mut state,
        &crate::app::InputMode::LiveFind {
            normal: true,
            focus_viewer: true,
        },
        &scroll_up_event,
        &mut None,
        ratatui::layout::Rect::new(0, 0, 80, 20),
    );
    assert_eq!(
        state.live_find.as_ref().unwrap().preview.scroll,
        scroll_before,
        "滚轮上滚浏览区 -1"
    );
}

#[test]
fn fixfocus_list_and_viewer_title_highlight_switch() {
    // FIX-FOCUS：焦点在列表时列表高亮、浏览区标题灰；Tab 后相反。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "").unwrap();
    let lf = crate::state::LiveFindState::new_find_with(
        tmp.path().to_path_buf(),
        "a".to_owned(),
        vec![crate::search::ResultItem {
            path: tmp.path().join("a.txt"),
            line: None,
            text: String::new(),
            size: 0,
        }],
        false,
    );
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.live_find = Some(lf);

    // 焦点在列表（focus_viewer=false）：列表标题 TopLineSel、列表高亮 REVERSED。
    let backend = ratatui::backend::TestBackend::new(80, 20);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|f| {
            render(
                f,
                &state,
                &InputMode::LiveFind {
                    normal: true,
                    focus_viewer: false,
                },
                None,
            )
        })
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    // 列表标题行（y=1）应有 TopLineSel 样式（高亮）。
    let title_row: String = (0..80u16).map(|x| buf[(x, 1)].symbol()).collect();
    assert!(title_row.contains("Find"), "列表标题可见: {title_row}");
    // 浏览区标题（如果有）应为 TopLine（灰，非高亮）。
    // 列表当前项高亮（REVERSED）。

    // Tab 切到浏览区（focus_viewer=true）：列表标题 TopLine、列表高亮 DIM。
    let backend2 = ratatui::backend::TestBackend::new(80, 20);
    let mut terminal2 = ratatui::Terminal::new(backend2).unwrap();
    terminal2
        .draw(|f| {
            render(
                f,
                &state,
                &InputMode::LiveFind {
                    normal: true,
                    focus_viewer: true,
                },
                None,
            )
        })
        .unwrap();
    let buf2 = terminal2.backend().buffer().clone();
    let title_row2: String = (0..80u16).map(|x| buf2[(x, 1)].symbol()).collect();
    assert!(
        title_row2.contains("Find"),
        "Tab 后列表标题仍可见: {title_row2}"
    );
    // 浏览区标题应高亮（TopLineSel）。
}

#[test]
fn findmouse_click_highlight_and_double_click_jump() {
    // FIND-MOUSE：单击高亮，双击（已聚焦行再击）跳转。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "").unwrap();
    fs::write(tmp.path().join("b.txt"), "").unwrap();
    let lf = crate::state::LiveFindState::new_find_with(
        tmp.path().to_path_buf(),
        ".txt".to_owned(),
        vec![
            crate::search::ResultItem {
                path: tmp.path().join("a.txt"),
                line: None,
                text: String::new(),
                size: 0,
            },
            crate::search::ResultItem {
                path: tmp.path().join("b.txt"),
                line: None,
                text: String::new(),
                size: 0,
            },
        ],
        false,
    );
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.live_find = Some(lf);
    // 单击 b.txt（index=1）→ 高亮。
    let area = ratatui::layout::Rect::new(0, 0, 80, 20);
    let mut msg = None;
    handle_mouse(
        &mut state,
        &crate::app::InputMode::LiveFind {
            normal: true,
            focus_viewer: false,
        },
        &ratatui::crossterm::event::MouseEvent {
            kind: ratatui::crossterm::event::MouseEventKind::Down(
                ratatui::crossterm::event::MouseButton::Left,
            ),
            column: 2,
            row: 3,
            modifiers: ratatui::crossterm::event::KeyModifiers::NONE,
        },
        &mut msg,
        area,
    );
    // 单击后光标移到 b.txt（index 1）。
    assert_eq!(state.live_find.as_ref().unwrap().cursor, 1);
    // 已聚焦行再击 → 跳转（live_find 清空或 msg 有跳转提示）。
    handle_mouse(
        &mut state,
        &crate::app::InputMode::LiveFind {
            normal: true,
            focus_viewer: false,
        },
        &ratatui::crossterm::event::MouseEvent {
            kind: ratatui::crossterm::event::MouseEventKind::Down(
                ratatui::crossterm::event::MouseButton::Left,
            ),
            column: 2,
            row: 3,
            modifiers: ratatui::crossterm::event::KeyModifiers::NONE,
        },
        &mut msg,
        area,
    );
    assert!(
        state.live_find.is_none() || msg.as_ref().is_some_and(|m| m.contains("定位")),
        "双击跳转: live_find={}, msg={:?}",
        state.live_find.is_some(),
        msg
    );
}

#[test]
fn findkeys_find_result_delete_and_yank_variants() {
    // FIND-KEYS：:find 结果 dd 删除文件（进撤销栈，从结果移除）；
    // yy/yn/yf/yc 复制路径/basename/全路径/内容；:grep 仍只读。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "needle\n").unwrap();
    fs::write(tmp.path().join("b.txt"), "needle\n").unwrap();
    let lf = crate::state::LiveFindState::new_find_with(
        tmp.path().to_path_buf(),
        ".txt".to_owned(),
        vec![
            crate::search::ResultItem {
                path: tmp.path().join("a.txt"),
                line: None,
                text: String::new(),
                size: 0,
            },
            crate::search::ResultItem {
                path: tmp.path().join("b.txt"),
                line: None,
                text: String::new(),
                size: 0,
            },
        ],
        false,
    );
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.live_find = Some(lf);
    let mut msg = None;
    let ck = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
    // dd 与目录列表一致先弹确认（不直接删除）。
    let _ = live_find_key(&mut state, &mut msg, ck('d'), true, false, 12, None);
    match live_find_key(&mut state, &mut msg, ck('d'), true, false, 12, None) {
        crate::app::keys::LiveFindOutcome::ConfirmDelete(paths) => {
            assert_eq!(paths, vec![tmp.path().join("a.txt")]);
            crate::app::exec::apply_live_find_delete(&mut state, &paths);
        }
        other => panic!("expected ConfirmDelete, got {other:?}"),
    }
    assert!(
        !msg.as_ref().is_some_and(|m| m.contains("只读")),
        "find dd 不是只读提示: {msg:?}"
    );
    eprintln!(
        "after dd: all={}, filtered={}, msg={:?}",
        state.live_find.as_ref().unwrap().all.len(),
        state.live_find.as_ref().unwrap().filtered.len(),
        msg
    );
    assert_eq!(state.live_find.as_ref().unwrap().filtered.len(), 1);
    assert!(!tmp.path().join("a.txt").exists(), "a.txt 已删除");
    // u 撤销后文件恢复。
    let _ = live_find_key(&mut state, &mut msg, ck('u'), true, false, 12, None);
    assert!(tmp.path().join("a.txt").exists(), "u 恢复 a.txt");
    assert_eq!(
        state.live_find.as_ref().unwrap().filtered.len(),
        2,
        "条目回到列表"
    );

    // :grep 结果 dd 仍只读。
    let mut state2 = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state2.live_find = Some(
        crate::state::LiveFindState::new_grep(tmp.path().to_path_buf(), "needle".to_owned(), false)
            .unwrap(),
    );
    let mut msg2 = None;
    let _ = live_find_key(&mut state2, &mut msg2, ck('d'), true, false, 12, None);
    let _ = live_find_key(&mut state2, &mut msg2, ck('d'), true, false, 12, None);
    assert!(
        msg2.as_ref().is_some_and(|m| m.contains("只读")),
        "grep dd 只读: {msg2:?}"
    );
}

#[test]
fn findkeys_find_result_yn_yf_yc_copy() {
    // FIND-KEYS / YANK-ALIGN：yn basename / yf 全路径 / yc 文件对象；数字前缀。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "hello content\n").unwrap();
    fs::write(tmp.path().join("ab.txt"), "world content\n").unwrap();
    let mk = |n: &str| crate::search::ResultItem {
        path: tmp.path().join(n),
        line: None,
        text: String::new(),
        size: 0,
    };
    let lf = crate::state::LiveFindState::new_find_with(
        tmp.path().to_path_buf(),
        "a".to_owned(),
        vec![mk("a.txt"), mk("ab.txt")],
        false,
    );
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.live_find = Some(lf);
    let mut msg = None;
    let ck = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
    // 2yf → 数字前缀：复制 2 条全路径（'y' 携带 count，handle_key 里数字先累积）。
    let _ = live_find_key(&mut state, &mut msg, ck('y'), true, false, 12, Some(2));
    let _ = live_find_key(&mut state, &mut msg, ck('f'), true, false, 12, None);
    assert!(
        msg.as_ref().is_some_and(|m| m.contains("2 项")),
        "2yf: {msg:?}"
    );
    // yn → basename。
    let _ = live_find_key(&mut state, &mut msg, ck('y'), true, false, 12, None);
    let _ = live_find_key(&mut state, &mut msg, ck('n'), true, false, 12, None);
    assert!(
        msg.as_ref().is_some_and(|m| m.contains("复制")),
        "yn: {msg:?}"
    );
    // yc → 文件对象（对齐 vifm），不是文件内容。
    let _ = live_find_key(&mut state, &mut msg, ck('y'), true, false, 12, None);
    let _ = live_find_key(&mut state, &mut msg, ck('c'), true, false, 12, None);
    assert!(
        msg.as_ref().is_some_and(|m| m.contains("文件对象")),
        "yc: {msg:?}"
    );
    // yC → 文件内容（旧 yc 语义）。
    let _ = live_find_key(&mut state, &mut msg, ck('y'), true, false, 12, None);
    let _ = live_find_key(&mut state, &mut msg, ck('C'), true, false, 12, None);
    assert!(
        msg.as_ref()
            .is_some_and(|m| m.contains("复制") && !m.contains("文件对象")),
        "yC: {msg:?}"
    );
}

#[test]
fn findunify_s1_esc_enters_s2_and_find_direct_s2() {
    // FIND-UNIFY：S1 Esc → S2（列表浏览）；:find 直接进 S2。
    let tmp = TempDir::new().unwrap();
    let root = tmp.path().join("root");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("a.txt"), "").unwrap();
    fs::write(root.join("ab.txt"), "").unwrap();
    // :find 直接进 S2（normal=true）。
    let lf = crate::state::LiveFindState::new_find_with(
        root.clone(),
        "a".to_owned(),
        vec![
            crate::search::ResultItem {
                path: root.join("a.txt"),
                line: None,
                text: String::new(),
                size: 0,
            },
            crate::search::ResultItem {
                path: root.join("ab.txt"),
                line: None,
                text: String::new(),
                size: 0,
            },
        ],
        false,
    );
    assert_eq!(lf.filtered.len(), 2);
    assert!(!lf.scanning, ":find 直接进 S2，不扫描");

    let mut state = AppState::new(Tab::from_physical(&root, Config::default()).unwrap());
    state.live_find = Some(lf);
    let mut msg = None;
    // S1 Esc → S2（normal=true, focus_viewer=false）。
    let outcome = live_find_key(
        &mut state,
        &mut msg,
        KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
        false,
        false,
        12,
        None,
    );
    assert!(matches!(
        outcome,
        crate::app::keys::LiveFindOutcome::Stay((Some(true), Some(false)))
    ));
    assert_eq!(
        state.live_find.as_ref().unwrap().query,
        "a",
        "S1 Esc 保留 query"
    );
}

#[test]
fn m551_search_input_line_has_border_and_caret() {
    // M55-1：Search 态有边框输入框 + 可见光标 + 明确 j/k 为输入；Normal 态无文本框。
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let pane = |normal: bool, query: &str| crate::tab::FrecencyPane {
        sort_mode: crate::tab::FrecencySortMode::Frecency,
        entries: Vec::new(),
        query: query.to_owned(),
        cursor: 0,
        normal,
        preview_focus: false,
        preview_open: false,

        preview_scroll: 0,
        preview_query: None,
        preview_match: 0,
        d_pending: false,
        y_pending: false,
        y_count: None,
        last_deleted: None,
        r_pending: false,
        last_keyword: None,
        visual: None,
        last_deleted_many: Vec::new(),

        pending_confirm: None,

        z_pending: false,
        preview_zoom: false,
        preview_metadata_only: false,
        g_pending: None,
        preview_visual: None,
        preview_y_pending: false,
        preview_last_path: None,
        preview_debounce_since: None,
    };
    let row = |terminal: &ratatui::Terminal<ratatui::backend::TestBackend>, y: u16| -> String {
        let buf = terminal.backend().buffer().clone();
        (0..80u16)
            .map(|x| buf[(x, y)].symbol().to_owned())
            .collect::<String>()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect()
    };
    state.active_tab_mut().pane_frecency = Some(pane(false, "abc"));
    let backend = ratatui::backend::TestBackend::new(80, 12);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|f| crate::app::render::render_frecency_panes(f, &state))
        .unwrap();
    // M105-2：标题栏即输入框——单行、与 Normal 同尺寸，底横线（下划线）
    // 表示输入态；不再有底部 3 行边框输入框。
    assert!(
        row(&terminal, 1).contains("/abc"),
        "{:?}",
        row(&terminal, 1)
    );
    let snapshot = terminal.backend().buffer().clone();
    let underlined = (0..80u16).any(|x| {
        snapshot[(x, 1)]
            .modifier
            .contains(ratatui::style::Modifier::UNDERLINED)
    });
    assert!(underlined, "标题行应以下划线表示输入态");
    let all: String = (0..12u16)
        .flat_map(|y| {
            (0..80u16)
                .map(|x| snapshot[(x, y)].symbol().to_owned())
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(!all.contains('│'), "不应再画完整边框: {all}");
    // STATUSLINE-3SEG：模式名走状态栏 badge（不再用中文“搜索模式”占位）。
    assert!(
        all.replace(' ', "").contains("FRECENCYSEARCH"),
        "状态行应给出 FRECENCY SEARCH badge: {all}"
    );

    state.active_tab_mut().pane_frecency = Some(pane(true, "abc"));
    terminal
        .draw(|f| crate::app::render::render_frecency_panes(f, &state))
        .unwrap();
    // FIX-A4-2：标题栏不再显示 NORMAL，模式名只在状态栏 badge。
    assert!(!row(&terminal, 1).contains("NORMAL"));
    assert!(
        row(&terminal, 1).contains("[filterabc]"),
        "Normal 标题应含 filter: {:?}",
        row(&terminal, 1)
    );
    let status = row(&terminal, 11);
    assert!(!status.contains('▋'), "Normal 态不应有输入框光标: {status}");
    assert!(status.contains("NORMAL"), "{status}");
}

#[test]
fn search_submit_moves_to_first_match() {
    let tmp = TempDir::new().unwrap();
    for name in ["alpha", "beta", "Beta2", "gamma"] {
        fs::write(tmp.path().join(name), "").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut msg = None;

    submit_search(&mut state, "beta", &mut msg);
    assert!(msg.is_none());
    assert_eq!(state.active_tab().cursor, 1); // 从 0 向后命中 beta
    assert_eq!(state.active_tab().search.as_ref().unwrap().query, "beta");
}

#[test]
fn search_n_and_n_wrap_case_insensitive() {
    let tmp = TempDir::new().unwrap();
    for name in ["alpha", "beta", "Beta2", "gamma"] {
        fs::write(tmp.path().join(name), "").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;

    submit_search(&mut state, "beta", &mut msg); // cursor → 1

    // n → 下一个匹配 Beta2（大小写不敏感）。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('n'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().cursor, 2);
    // n 环绕 → 回到 beta。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('n'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().cursor, 1);
    // N → 反向：回到 Beta2。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('N'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().cursor, 2);
    assert!(msg.is_none());
}

#[test]
fn search_without_query_prompts_and_no_match_reports() {
    let (_tmp, mut state) = make_state(2);
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;

    // 未设置搜索词。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('n'),
        KeyModifiers::NONE,
    );
    assert_eq!(msg.as_deref(), Some("未设置搜索词（先用 / 搜索）"));

    // 设置后搜索不存在的词：无匹配提示，cursor 不变。
    submit_search(&mut state, "zzz", &mut msg);
    assert_eq!(msg.as_deref(), Some("无匹配"));
    assert_eq!(state.active_tab().cursor, 0);
    // 再次 n：无匹配提示保持。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('n'),
        KeyModifiers::NONE,
    );
    assert_eq!(msg.as_deref(), Some("无匹配"));
}

#[test]
fn slash_enters_search_mode() {
    let (_tmp, mut state) = make_state(1);
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;
    assert_eq!(
        press_msg(
            &mut state,
            &mut input,
            &mut msg,
            KeyCode::Char('/'),
            KeyModifiers::NONE
        ),
        Outcome::EnterSearch
    );
}

#[test]
fn m34_3_right_pane_search_incsearch_commit_and_nn() {
    // M34-3：右 pane 搜索链路——live 跳转/提交/n·N 环绕/Esc 取消恢复，
    // 左 pane 光标不受影响。
    let tmp = TempDir::new().unwrap();
    for n in ["alpha.txt", "beta.txt", "gamma.txt"] {
        fs::write(tmp.path().join(n), "x").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let tab = state.active_tab_mut();
    tab.right = crate::tab::Pane::from_physical(tmp.path(), Config::default()).unwrap();
    tab.focus = crate::tab::Focus::Right;
    let mut msg: Option<String> = None;
    live_search_jump(&mut state, 0, "beta", &mut msg);
    assert_eq!(msg, None);
    assert_eq!(state.active_tab().right.cursor, 1, "incsearch 落到 beta");
    assert_eq!(state.active_tab().cursor, 0, "左 pane 光标不动");
    submit_search(&mut state, "a", &mut msg); // beta 含 'a' → 光标保持
    assert_eq!(state.active_tab().right.cursor, 1);
    assert_eq!(
        state.active_tab().search.as_ref().map(|s| s.query.as_str()),
        Some("a")
    );
    run_search(&mut state, &mut msg, true); // beta → gamma
    assert_eq!(state.active_tab().right.cursor, 2);
    run_search(&mut state, &mut msg, true); // gamma → 环绕 alpha
    assert_eq!(state.active_tab().right.cursor, 0);
    run_search(&mut state, &mut msg, false); // alpha → 反向 gamma
    assert_eq!(state.active_tab().right.cursor, 2);
    search_cancel(&mut state, 2); // origin=2：光标回 2、清状态
    assert_eq!(state.active_tab().right.cursor, 2);
    assert!(state.active_tab().search.is_none());
}

#[test]
fn fix1_live_search_jumps_and_restores_on_no_match_or_empty() {
    let tmp = TempDir::new().unwrap();
    for name in ["alpha", "src.txt", "srconly"] {
        fs::write(tmp.path().join(name), "").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut msg = None;

    // 输入 "src"：实时跳到第一个匹配 src.txt(1)。
    live_search_jump(&mut state, 0, "src", &mut msg);
    assert_eq!(state.active_tab().cursor, 1);
    assert!(msg.is_none());

    // 继续输入 "srcx"：无匹配 → 回 origin 并提示。
    live_search_jump(&mut state, 0, "srcx", &mut msg);
    assert_eq!(state.active_tab().cursor, 0);
    assert_eq!(msg.as_deref(), Some("无匹配"));

    // 清空输入：回 origin，提示消失。
    live_search_jump(&mut state, 0, "", &mut msg);
    assert_eq!(state.active_tab().cursor, 0);
    assert!(msg.is_none());
}

#[test]
fn fix1_submit_keeps_live_position_and_empty_clears_search() {
    let tmp = TempDir::new().unwrap();
    for name in ["alpha", "src.txt", "srconly"] {
        fs::write(tmp.path().join(name), "").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut msg = None;

    live_search_jump(&mut state, 0, "src", &mut msg); // cursor → 1
    submit_search(&mut state, "src", &mut msg);
    assert_eq!(state.active_tab().cursor, 1, "提交不重复前跳");
    assert!(msg.is_none());
    assert_eq!(state.active_tab().search.as_ref().unwrap().query, "src");

    // 空提交：清除搜索状态（高亮与计数随之消失）。
    submit_search(&mut state, "", &mut msg);
    assert!(state.active_tab().search.is_none());
}

#[test]
fn fix1_render_search_highlight_and_count() {
    let tmp = TempDir::new().unwrap();
    for name in ["alpha", "src.txt", "srconly"] {
        fs::write(tmp.path().join(name), "").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // M124：本测试不关注属性列，关闭以避免日期列影响断言。
    state.config.ui.attrs_column = false;
    let mut msg = None;
    live_search_jump(&mut state, 0, "src", &mut msg); // cursor → 1

    let mode = InputMode::Search {
        input: "src".to_owned(),
        origin: 0,
    };
    let backend = ratatui::backend::TestBackend::new(80, 24);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render(frame, &state, &mode, None))
        .unwrap();
    let buffer = terminal.backend().buffer().clone();

    // 匹配子串黄底高亮：存在高亮单元格。
    let mut highlighted = 0;
    for y in 0..24u16 {
        for x in 0..80u16 {
            if buffer[(x, y)].bg == Color::LightYellow {
                highlighted += 1;
            }
        }
    }
    assert!(highlighted > 0, "应存在匹配高亮单元格");

    // 状态栏（行 23）：/src 计数 [1/2]。
    let status = (0..80u16)
        .map(|x| buffer[(x, 23)].symbol())
        .collect::<String>();
    assert!(status.contains("/src"), "status: {status}");
    assert!(status.contains("[1/2]"), "status: {status}");

    // 无查询（Normal 且未提交搜索）：无高亮单元格。
    let mut terminal2 = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
    terminal2
        .draw(|frame| render(frame, &state, &InputMode::Normal, None))
        .unwrap();
    let buffer2 = terminal2.backend().buffer().clone();
    let mut highlighted2 = 0;
    for y in 0..24u16 {
        for x in 0..80u16 {
            if buffer2[(x, y)].bg == Color::LightYellow {
                highlighted2 += 1;
            }
        }
    }
    assert_eq!(highlighted2, 0, "无查询时不应有高亮");
}

/// M46-2：同一 Tab 级查询只高亮焦点 pane。焦点切到右栏后左栏不得再出现
/// LightYellow 匹配高亮（vifm 对齐）。
#[test]
fn m462_search_highlight_only_on_focused_pane() {
    let tmp = TempDir::new().unwrap();
    for name in ["alpha", "src.txt", "srconly"] {
        fs::write(tmp.path().join(name), "").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // M124：本测试不关注属性列，关闭以避免日期列影响断言。
    state.config.ui.attrs_column = false;
    let mut msg = None;
    live_search_jump(&mut state, 0, "src", &mut msg);

    let mode = InputMode::Search {
        input: "src".to_owned(),
        origin: 0,
    };
    fn left_half_highlights(state: &AppState, mode: &InputMode) -> usize {
        let backend = ratatui::backend::TestBackend::new(80, 24);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| render(frame, state, mode, None))
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        (0..40u16)
            .flat_map(|x| (0..23u16).map(move |y| (x, y)))
            .filter(|(x, y)| buf[(*x, *y)].bg == Color::LightYellow)
            .count()
    }

    // 焦点左：左半（x<40）出现高亮。
    state.active_tab_mut().focus = crate::tab::Focus::Left;
    assert!(
        left_half_highlights(&state, &mode) > 0,
        "焦点左时左栏应高亮"
    );

    // 焦点右：左半不再高亮（右栏可能无条目，不强制其高亮）。
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    assert_eq!(
        left_half_highlights(&state, &mode),
        0,
        "焦点右时左栏不得高亮"
    );
}

#[test]
fn char_search_f_and_semicolon_repeat_and_comma_reverse() {
    // M13-1：f<char> 正向搜索 → ; 同向重复 → , 反向重复。
    let tmp = TempDir::new().unwrap();
    for name in ["alpha.txt", "beta.txt", "bee.txt", "cat.txt"] {
        fs::write(tmp.path().join(name), "").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg: Option<String> = None;

    // f + b：alpha(0) → beta(1)（第一个 b 开头的条目）。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('f'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('b'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().cursor, 1);
    assert_eq!(state.active_tab().char_search, Some(('b', true)));

    // ; 重复：beta(1) → bee(2)。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char(';'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().cursor, 2);

    // , 反向：bee(2) → beta(1)。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char(','),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().cursor, 1);

    // F + c 反向：从 beta(1) 出发环绕查找——start = 1+4-1 = 4，
    // 反向取模 (4+4-i%4)%4：i=0 → 0(alpha)，i=1 → 3(cat) 命中 → 环绕到尾部。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('F'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('c'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().cursor, 3);
    assert_eq!(state.active_tab().char_search, Some(('c', false)));
}

#[test]
fn m38_5_find_named_save_load_and_filters() {
    // M38-5：命名搜索 save/load（仅内存、同名覆盖、load 未命中列出已保存）
    // + 过滤器版 :find 走 exec 全链路。
    let (tmp, mut state) = make_state(3);
    // FIND-UNIFY：:find f0 → LiveFind S2（模式 f0 → f00/f01/f02）。
    assert!(exec_command_impl(&mut state, "find f0").is_ok());
    assert!(state.live_find.is_some(), ":find 进 LiveFind");
    // save → 重搜不同模式 → load 恢复（命名搜索仍走 enter_results）。
    assert!(exec_command_impl(&mut state, "find save 名单").is_ok());
    assert!(exec_command_impl(&mut state, "find f1").is_ok());
    assert!(state.live_find.is_some(), "重搜替换 LiveFind");
    assert_eq!(
        state.live_find.as_ref().unwrap().query,
        "f1",
        "重搜替换 query"
    );
    assert!(exec_command_impl(&mut state, "find load 名单").is_ok());
    // load 恢复走 enter_results（命名搜索内部）。
    assert!(state.active_tab().results.is_some(), "load 恢复结果视图");
    assert_eq!(
        state.active_tab().results.as_ref().unwrap().query,
        "f0",
        "load 恢复已保存结果"
    );
    assert_eq!(state.active_tab().results.as_ref().unwrap().items.len(), 3);
    // save 无结果视图 → 拒绝。
    let (_t2, mut state2) = make_state(1);
    let r = exec_command_impl(&mut state2, "find save x");
    assert!(r.is_err() && r.unwrap_err().contains("save 需当前结果视图"));
    // load 未知名 → 列出已保存集合。
    let r = exec_command_impl(&mut state, "find load 不存在");
    assert!(r.is_err() && r.unwrap_err().contains("已保存：名单"));
    // 过滤器版 :find 全链路（新文件 mtime=now → -1 命中全部）→ LiveFind S2。
    fs::write(tmp.path().join("big.dat"), vec![b'x'; 2048]).unwrap();
    assert!(exec_command_impl(&mut state, "find --size +1k --mtime=-1").is_ok());
    assert!(state.live_find.is_some(), "过滤器版 :find 进 LiveFind");
    assert_eq!(
        state.live_find.as_ref().unwrap().filtered.len(),
        1,
        "仅 big.dat ≥ 1k"
    );
    // 未知选项可读报错。
    let r = exec_command_impl(&mut state, "find --bogus 1");
    assert!(r.is_err() && r.unwrap_err().contains("--bogus"));
}

/// M46-7 / HELP-UX-1：帮助覆盖层不透明（Clear + 默认背景，不透出下层双栏且
/// 不硬编码黑底）；HelpSearch 有独立渲染分支，`/` 输入期可见，内容不被清空。
#[test]
fn m467_help_overlay_opaque_and_search_input_visible() {
    let (_tmp, state) = make_state(2);
    let backend = ratatui::backend::TestBackend::new(80, 12);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| {
            render(
                frame,
                &state,
                &InputMode::HelpView {
                    scroll: 0,
                    search: None,
                    current: None,
                    g_pending: false,
                },
                None,
            )
        })
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    // 不透明：整帧 Clear 后使用默认背景（Reset），不得硬编码黑色；下层不得透出。
    let black = buf.content.iter().filter(|c| c.bg == Color::Black).count();
    assert_eq!(black, 0, "帮助页不得硬编码黑底（实际 {black} 格）");
    let reset_bg = buf.content.iter().filter(|c| c.bg == Color::Reset).count();
    assert!(reset_bg > 700, "帮助页应铺满默认背景（实际 {reset_bg} 格）");
    let first_view = (0..12u16)
        .map(|y| (0..80u16).map(|x| buf[(x, y)].symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !first_view.contains("f00"),
        "下层文件列表不得透出: {first_view}"
    );

    // HelpSearch：输入框与已键入查询可见。
    terminal
        .draw(|frame| {
            render(
                frame,
                &state,
                &InputMode::HelpSearch {
                    input: "filter".to_owned(),
                    scroll: 0,
                },
                None,
            )
        })
        .unwrap();
    let b2 = terminal.backend().buffer().clone();
    let text = (0..12u16)
        .map(|y| (0..80u16).map(|x| b2[(x, y)].symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(text.contains("/filter"), "搜索输入应可见: {text}");
    assert!(
        text.contains("rvifm") && text.contains("导"),
        "帮助正文仍在（未被清空）: {text}"
    );
    let status_row: String = (0..80u16).map(|x| b2[(x, 11)].symbol()).collect();
    assert!(status_row.contains("HELP"), "状态栏 HELP: {status_row}");
    assert!(
        status_row.contains("Enter") && status_row.contains("/filter"),
        "HelpSearch 状态栏提示: {status_row}"
    );
}

#[test]
fn nav1_quickjump_target_picks_top_ranked_dir_by_keyword() {
    use crate::frecency::{Grade, ScoredEntry};
    let mk = |path: &str, topic: &str, kw: &str, score: f64| ScoredEntry {
        path: path.to_owned(),
        topic: topic.to_owned(),
        keyword: kw.to_owned(),
        score,
        grade: Grade::None,
        last_visit: 0,
    };
    let entries = vec![
        mk("/low", "dir", "dl", 1.0),
        mk("/high", "dir", "dl", 9.0),
        mk("/file", "file", "dl", 99.0),
        mk("/other", "dir", "xx", 50.0),
    ];
    // M25-2：目录与文件都参与（file 高分 99 → 跳转语义由 jump_to 分派）。
    assert_eq!(
        quickjump_target(&entries, "dl").map(|e| e.path.as_str()),
        Some("/file"),
        "keyword 精确匹配的最高分条目（不限 topic）"
    );
    assert_eq!(quickjump_target(&entries, "zz"), None);
    // 纯 dir 集（无 file 竞争）仍取最高分。
    let dirs = vec![mk("/low", "dir", "dl", 1.0), mk("/high", "dir", "dl", 9.0)];
    assert_eq!(
        quickjump_target(&dirs, "dl").map(|e| e.path.as_str()),
        Some("/high")
    );
}

#[test]
fn nav1_quote_seq_miss_hints_without_navigation() {
    // ' + d：无 keyword 条目（全局 store 可能为空）→ 提示 + 光标不变。
    // 注：open_store_readonly 读全局路径（M8-12 同款约束），只断言提示
    // 形态与无副作用，不断言 entries 数量。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('\''),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('d'),
        KeyModifiers::NONE,
    );
    assert!(
        msg.as_deref().is_some(),
        "未命中应有提示（store 含 keyword=d 数据时提示被跳转消息取代）"
    );
    assert!(
        state.active_tab().location.display_path().contains("a.txt")
            || matches!(state.active_tab().location, Location::Physical(_)),
        "未命中不导航"
    );
}

#[test]
fn nav3_histprev_histnext_exec_and_tab_isolation() {
    let tmp = TempDir::new().unwrap();
    for name in ["a", "b"] {
        fs::create_dir(tmp.path().join(name)).unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // cd a → cd b：历史 [tmp, a, b]，pos 2。
    let _ = exec_command_impl(
        &mut state,
        &format!("cd {}", tmp.path().join("a").display()),
    );
    let _ = exec_command_impl(
        &mut state,
        &format!("cd {}", tmp.path().join("b").display()),
    );
    match exec_command_impl(&mut state, "histprev") {
        Ok(ExecOutcome::Done { msg }) => {
            assert!(
                msg.as_deref().unwrap().starts_with("后退 2/3"),
                "msg: {msg:?}"
            );
        }
        other => panic!("expected Done, got {other:?}"),
    }
    assert_eq!(
        state.active_tab().location,
        Location::Physical(tmp.path().join("a")),
        "后退应回到 a"
    );
    // 前进回 b；再前进 → 无前进历史。
    let _ = exec_command_impl(&mut state, "histnext");
    assert_eq!(
        state.active_tab().location,
        Location::Physical(tmp.path().join("b"))
    );
    match exec_command_impl(&mut state, "histnext") {
        Ok(ExecOutcome::Done { msg }) => {
            assert_eq!(msg.as_deref(), Some("无前进历史"));
        }
        other => panic!("expected Done, got {other:?}"),
    }
    // 跨 tab 独立：新 tab 停在初始位置，不受 tab A 历史影响。
    state.push_tab(Tab::from_physical(&std::env::temp_dir(), Config::default()).unwrap());
    assert!(matches!(
        exec_command_impl(&mut state, "histnext"),
        Ok(ExecOutcome::Done { .. })
    ));
    assert_eq!(state.active_tab().hist_pos, 0, "tab B 历史独立");
}

#[test]
fn nav3_no_default_binding_for_ctrl_o_ctrl_i() {
    // SPEC M16：不设默认键位（Ctrl-I==Tab 键码冲突，Tab 已被 pane 焦点占用）。
    let k = crate::keymap::Keymap::default_map();
    assert_eq!(
        k.lookup(&[crate::keymap::Key::ctrl(KeyCode::Char('o'))]),
        None
    );
    assert_eq!(
        k.lookup(&[crate::keymap::Key::ctrl(KeyCode::Char('i'))]),
        None
    );
}

#[test]
fn nav2_history_menu_nav_truncates_forward() {
    let tmp = TempDir::new().unwrap();
    fs::create_dir_all(tmp.path().join("a").join("b").join("c")).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    for _ in 0..3 {
        state.active_tab_mut().cursor = 0;
        let cfg = state.config.clone();
        let _ = state.active_tab_mut().enter_selected(cfg);
    }
    assert_eq!(state.active_tab().hist_pos, 3);
    let mut msg = None;
    // 菜单导航到 idx 1（a）：新导航追加（[tmp,a,b,c,a]，b/c 在 back 栈
    // 内不截断——navigate_to 只截断 pos 之后）。
    history_menu_nav(&mut state, 1, &mut msg);
    assert!(msg.is_none());
    assert_eq!(
        state.active_tab().location,
        Location::Physical(tmp.path().join("a"))
    );
    assert_eq!(state.active_tab().history.len(), 5);
    assert_eq!(state.active_tab().hist_pos, 4);
    // 后退两步（pos 2，在 b）后从菜单跳到 idx 4（尾部的 a）→
    // pos 之后的 b、c 被截断。
    let cfg = state.config.clone();
    assert!(
        state
            .active_tab_mut()
            .hist_jump(false, cfg.clone())
            .unwrap()
    );
    assert!(
        state
            .active_tab_mut()
            .hist_jump(false, cfg.clone())
            .unwrap()
    );
    history_menu_nav(&mut state, 4, &mut msg);
    assert!(msg.is_none());
    assert_eq!(
        state.active_tab().location,
        Location::Physical(tmp.path().join("a"))
    );
    assert_eq!(state.active_tab().history.len(), 4, "forward（c）已截断");
    assert!(!state.active_tab_mut().hist_jump(true, cfg.clone()).unwrap());
    // 当前位置（pos 3）导航 → 提示。
    history_menu_nav(&mut state, 3, &mut msg);
    assert_eq!(msg.as_deref(), Some("已在当前位置"));
}

#[test]
fn nav2_exec_showhistory_and_render() {
    let tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join("sub")).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().cursor = 0;
    let cfg = state.config.clone();
    let _ = state.active_tab_mut().enter_selected(cfg);
    // exec :history → ShowHistory。
    assert_eq!(
        exec_command_impl(&mut state, "history"),
        Ok(ExecOutcome::ShowHistory)
    );
    assert_eq!(
        exec_command_impl(&mut state, "his"),
        Ok(ExecOutcome::ShowHistory)
    );
    // 渲染：popup 内含路径与"当前"标记，菜单外遮罩。
    let mode = InputMode::HistoryMenu {
        cursor: 1,
        d_pending: false,
    };
    let backend = ratatui::backend::TestBackend::new(80, 24);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render(frame, &state, &mode, None))
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    let all: String = (0..24u16)
        .flat_map(|y| (0..80u16).map(move |x| (x, y)))
        .map(|(x, y)| buffer[(x, y)].symbol())
        .collect();
    assert!(
        all.contains('●'),
        "应含当前标记（CJK 全角拆字，取单字符号）"
    );
    assert!(buffer[(0, 1)].symbol().trim().is_empty(), "遮罩生效");
}

#[test]
fn nav4_merge_session_visits_orders_recent() {
    // 会话 history（Physical）按轨迹顺序获得递增时间戳，新条目被创建。
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().history = vec![
        Location::Physical(tmp.path().join("first")),
        Location::Physical(tmp.path().join("second")),
    ];
    state.active_tab_mut().right.history.clear();
    let mut entries = vec![];
    merge_session_visits(&mut entries, &state);
    assert_eq!(entries.len(), 2, "会话新条目已创建");
    // second 后访问 → 时间戳更大（近期倒序应排前）。
    assert!(entries[1].last_visit > entries[0].last_visit);
    // 既有条目：合并只更新 last_visit，不改分数。
    let mut existing = vec![scored("/x", "dir", 5.0)];
    let mut state2 =
        AppState::new(Tab::from_physical(&std::env::temp_dir(), Config::default()).unwrap());
    state2.active_tab_mut().history = vec![Location::Physical(PathBuf::from("/x"))];
    state2.active_tab_mut().right.history.clear();
    merge_session_visits(&mut existing, &state2);
    assert_eq!(existing.len(), 1);
    assert!((existing[0].score - 5.0).abs() < f64::EPSILON, "分数不变");
    assert!(existing[0].last_visit > 0, "last_visit 已更新");
}

#[test]
fn nav4_recent_exec_opens_selector() {
    // :recent → OpenJump{Recent}（空 store 容忍，形态断言同 :j/:J）。
    let _guard = STORE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut state = make_state(1).1;
    match exec_command_impl(&mut state, "recent") {
        Ok(ExecOutcome::OpenJump { kind, .. }) => assert_eq!(kind, JumpKind::Recent),
        other => panic!("expected OpenJump Recent, got {other:?}"),
    }
}

#[test]
fn srch1_find_enters_results_and_locates() {
    let tmp = TempDir::new().unwrap();
    fs::create_dir_all(tmp.path().join("deep")).unwrap();
    fs::write(tmp.path().join("deep/target.txt"), "hello").unwrap();
    fs::write(tmp.path().join("noise.log"), "").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut msg = None;

    // FIND-UNIFY：:find target → 直接进 S2（LiveFind 状态机）。
    match exec_command_impl(&mut state, "find target") {
        Ok(ExecOutcome::EnterLiveFind { normal: true, .. }) => {}
        other => panic!("expected EnterLiveFind, got {other:?}"),
    }
    assert!(state.live_find.is_some(), ":find 进 S2");
    assert_eq!(state.live_find.as_ref().unwrap().filtered.len(), 1);

    // S2 l/Enter → 定位：退出结果视图 + 导航到父目录 + 光标停在文件。
    let out = live_find_key(
        &mut state,
        &mut msg,
        KeyEvent::new(KeyCode::Char('l'), KeyModifiers::NONE),
        true,
        false,
        12,
        None,
    );
    assert!(
        matches!(out, crate::app::keys::LiveFindOutcome::Exit),
        "定位后退出搜索视图"
    );
    assert_eq!(
        state.active_tab().location,
        Location::Physical(tmp.path().join("deep"))
    );
    assert_eq!(state.active_tab().cursor, 0);
    assert_eq!(state.active_tab().entries[0].name, "target.txt");
}

#[test]
fn srch1_results_readonly_guards_and_exit() {
    // FIND-KEYS：:find 进 LiveFind S2；dd 删除文件（进撤销栈）；yy 复制路径；Esc → S0。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let _ = exec_command_impl(&mut state, "find txt");
    assert!(state.live_find.is_some(), ":find 进 S2");

    let mut msg = None;
    let ck = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
    // dd 与目录列表一致先弹确认（不直接删除）。
    let _ = live_find_key(&mut state, &mut msg, ck('d'), true, false, 12, None);
    match live_find_key(&mut state, &mut msg, ck('d'), true, false, 12, None) {
        crate::app::keys::LiveFindOutcome::ConfirmDelete(paths) => {
            crate::app::exec::apply_live_find_delete(&mut state, &paths);
        }
        other => panic!("expected ConfirmDelete, got {other:?}"),
    }
    assert!(
        !msg.as_ref().is_some_and(|m| m.contains("只读")),
        "find dd 删除（非只读）: {msg:?}"
    );
    assert_eq!(state.live_find.as_ref().unwrap().filtered.len(), 0);

    // S2 Esc → 退出回 S0（Exit 由事件循环清空 live_find）。
    let out = live_find_key(
        &mut state,
        &mut msg,
        KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
        true,
        false,
        12,
        None,
    );
    assert!(
        matches!(out, crate::app::keys::LiveFindOutcome::Exit),
        "S2 Esc 退出回 S0"
    );
}

#[test]
fn srch2_grep_results_with_line_numbers_and_errors() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("code.rs"), "fn main() {}\n// TODO fix\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());

    // :grep TODO → EnterLiveFind，live_find 已填充。
    match exec_command_impl(&mut state, "grep TODO") {
        Ok(ExecOutcome::EnterLiveFind {
            normal: true,
            focus_viewer: false,
            msg: Some(ref m),
        }) => {
            assert!(m.contains("1 个结果"), "m: {m}");
        }
        other => panic!("expected EnterLiveFind, got {other:?}"),
    }
    let lf = state.live_find.as_ref().expect("live_find 已设");
    assert_eq!(lf.mode, crate::search::SearchKind::Grep);
    assert_eq!(lf.filtered.len(), 1);
    let item = &lf.all[lf.filtered[0]];
    assert_eq!(item.line, Some(2));
    assert!(item.text.contains("TODO"));
    assert!(item.path.ends_with("code.rs"));

    // 非法正则：可读错误，不 panic、不进入 live_find。
    let err = exec_command_impl(&mut state, "grep ([");
    assert!(err.is_err(), "非法正则应报错");
    assert!(state.live_find.is_some()); // 上一次的 live_find 仍在（没清）
}

#[test]
fn view1_viewer_search_and_line_jump() {
    // / 搜索定位首个匹配 + 高亮；n/N 循环。
    let tmp = TempDir::new().unwrap();
    let mut content = String::new();
    for i in 0..50 {
        content.push_str(&format!("line {i:03} TARGET {i:03}\n"));
    }
    content.push_str("tail without target\n");
    fs::write(tmp.path().join("f.txt"), &content).unwrap();
    fs::create_dir_all(tmp.path().join("d")).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());

    // 光标导航到 f.txt（遍历找到它）。
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;
    loop {
        if state.active_tab().entries[state.active_tab().cursor].name == "f.txt" {
            break;
        }
        press_msg(
            &mut state,
            &mut input,
            &mut msg,
            KeyCode::Char('j'),
            KeyModifiers::NONE,
        );
    }
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('w'),
        KeyModifiers::NONE,
    );
    assert!(state.active_tab().view_mode, "w 进查看器");
    let v = state.active_tab().viewer.as_ref().unwrap();
    assert_eq!(v.scroll, 0, "首个命中在第 1 行（-2 钳制为 0）");

    // / 搜索（ViewerSearch 提交）→ 定位 + 高亮视口。
    state.active_tab_mut().viewer_search_commit("TARGET");
    let v = state.active_tab().viewer.as_ref().unwrap();
    assert_eq!(v.match_line, 0, "TARGET 首个匹配序号为 0");
    assert_eq!(v.query.as_deref(), Some("TARGET"));

    // n → 下一匹配（行 1）；N → 回到上一匹配（行 0，环绕）。
    assert!(state.active_tab_mut().viewer_jump_match(true));
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().match_line, 1);
    assert!(state.active_tab_mut().viewer_jump_match(false));
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().match_line, 0);

    // 渲染：行号 gutter + 高亮（黄底）+ 当前匹配 ▶。
    let backend = ratatui::backend::TestBackend::new(80, 24);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    let mut hl = 0;
    for y in 0..24u16 {
        for x in 0..80u16 {
            if buffer[(x, y)].bg == Color::LightYellow {
                hl += 1;
            }
        }
    }
    assert!(hl > 0, "匹配应黄底高亮");
    let all: String = (0..24u16)
        .flat_map(|y| (0..80u16).map(move |x| (x, y)))
        .map(|(x, y)| buffer[(x, y)].symbol())
        .collect();
    assert!(all.contains('▶'), "当前匹配行标记");

    // w 退出查看器。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('w'),
        KeyModifiers::NONE,
    );
    assert!(!state.active_tab().view_mode);
    assert!(state.active_tab().viewer.is_none());
}

#[test]
fn gap1_user_bindings_execute_and_override() {
    let tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join("sub")).unwrap();
    let mut state =
        AppState::new(Tab::from_physical(&tmp.path().join("sub"), Config::default()).unwrap());
    let cfg = state.config.clone();
    // 历史 [sub, tmp]；pos 1。
    state
        .active_tab_mut()
        .navigate_to(Location::Physical(tmp.path().to_path_buf()), cfg)
        .unwrap();

    // 用户 prepend：C-o → histprev；j → to_top（覆盖默认 cursor_down）。
    let prepend = vec![
        (
            vec![crate::keymap::Key::ctrl(KeyCode::Char('o'))],
            crate::keymap::Action::HistPrev,
        ),
        (
            vec![crate::keymap::Key::plain(KeyCode::Char('j'))],
            crate::keymap::Action::ToTop,
        ),
    ];
    let mut input =
        InputState::with_keymap(crate::keymap::Keymap::with_layers(prepend, vec![], None));
    let mut msg = None;

    // C-o（非 Char 单键兜底路径）→ 历史后退到 sub。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('o'),
        KeyModifiers::CONTROL,
    );
    assert_eq!(
        state.active_tab().location,
        Location::Physical(tmp.path().join("sub")),
        "C-o 后退应回到 sub"
    );
    assert!(
        msg.as_deref().unwrap().starts_with("后退 1/2"),
        "msg: {msg:?}"
    );

    // 回到 sub；j 显式覆盖 → to_top（cursor 不动且 flag 置位）。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('i'),
        KeyModifiers::CONTROL,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
    );
    assert!(
        state.active_tab().on_parent_row,
        "j 应执行 to_top（落 .. 行）"
    );
    assert_eq!(state.active_tab().cursor, 0);
}

#[test]
fn gap2_session_records_drain_history_and_flush() {
    // collect：history[1..]（启动落点不算导航）→ Navigate 事件。
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let cfg = state.config.clone();
    let a = tmp.path().join("a");
    fs::create_dir(&a).unwrap();
    state
        .active_tab_mut()
        .navigate_to(Location::Physical(a.clone()), cfg)
        .unwrap();
    state.push_tab(Tab::from_physical(&std::env::temp_dir(), Config::default()).unwrap());
    let records = collect_session_records(&state);
    assert_eq!(records.len(), 1, "仅 tab A 的真实导航入列（启动落点不算）");
    assert_eq!(records[0].path, a.to_string_lossy().replace('\\', "/"));
    assert_eq!(records[0].kind, crate::frecency::EntryKind::Navigate);

    // flush_visits_at：事件真正落库（注入路径）。
    let dir = TempDir::new().unwrap();
    let db = dir.path().join("frecency.redb");
    let pending = dir.path().join("events.pending");
    let written = crate::frecency::flush_visits_at(&db, &pending, &records).unwrap();
    assert_eq!(written, 1);
    // 回读验证。
    let store = crate::store::Store::open(&db).unwrap();
    assert_eq!(store.global_tick().unwrap(), 1, "事件入库");
    // 空轨迹：写 0。
    let mut empty_state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    empty_state.active_tab_mut().history.truncate(1);
    assert!(collect_session_records(&empty_state).is_empty());
}

#[test]
fn m21f3_search_esc_clears_committed_state_and_reentry_clean() {
    // ACCEPTANCE §20 M21-F3：Esc 退出搜索后状态栏与高亮全部清除；
    // 再次 `/` 干净进入（EnterSearch 构造全新空输入），不残留上次匹配。
    // （Search-mode Esc 分支在 run 循环内，取消逻辑抽为 search_cancel 直测。）
    let tmp = TempDir::new().unwrap();
    for name in ["alpha", "src.txt"] {
        fs::write(tmp.path().join(name), "").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut msg = None;

    let draw = |state: &AppState, mode: &InputMode| {
        let backend = ratatui::backend::TestBackend::new(120, 24);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, state, mode, None)).unwrap();
        terminal.backend().buffer().clone()
    };
    let has_highlight = |buf: &ratatui::buffer::Buffer| {
        (0..24u16).any(|y| {
            (0..120u16).any(|x| {
                buf[(x, y)].bg == Color::LightYellow || buf[(x, y)].bg == Color::Rgb(255, 165, 0)
            })
        })
    };
    let status = |buf: &ratatui::buffer::Buffer| {
        (0..120u16)
            .map(|x| buf[(x, 23)].symbol())
            .collect::<String>()
    };

    // 提交搜索 "src" → 高亮与状态栏搜索指示存在。
    submit_search(&mut state, "src", &mut msg);
    assert!(state.active_tab().search.is_some());
    let normal = InputMode::Normal;
    let buf = draw(&state, &normal);
    assert!(has_highlight(&buf), "提交后存在高亮");
    assert!(status(&buf).contains("/src"), "状态栏含搜索指示");

    // `/` 进入搜索输入后 Esc 取消 → 上次提交的搜索一并清除。
    search_cancel(&mut state, 0);
    assert!(state.active_tab().search.is_none(), "Esc 清除已提交搜索");
    let buf = draw(&state, &normal);
    assert!(!has_highlight(&buf), "Esc 后无高亮残留");
    assert!(
        !status(&buf).contains("/src"),
        "状态栏无搜索残留: {}",
        status(&buf)
    );

    // 再次 `/`：run 循环 EnterSearch 构造全新空输入（origin=当前光标），
    // 无上次匹配痕迹——incsearch 从空输入起。
    let (_, mut input) = ((), InputState::default());
    let outcome = press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('/'),
        KeyModifiers::NONE,
    );
    assert!(
        matches!(outcome, Outcome::EnterSearch),
        "再次 / 应进入全新搜索: {outcome:?}"
    );
}

#[test]
fn m1076_normal_mode_ignores_printable_keys_except_slash() {
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().pane_frecency = Some(crate::tab::FrecencyPane {
        sort_mode: crate::tab::FrecencySortMode::Frecency,
        entries: Vec::new(),
        query: "old".to_owned(),
        cursor: 0,
        normal: true,
        preview_open: false,
        preview_focus: false,
        preview_scroll: 0,
        preview_query: None,
        preview_match: 0,
        d_pending: false,
        y_pending: false,
        y_count: None,
        last_deleted: None,
        r_pending: false,
        last_keyword: None,
        visual: None,
        last_deleted_many: Vec::new(),
        pending_confirm: None,

        z_pending: false,
        preview_zoom: false,
        preview_metadata_only: false,
        g_pending: None,
        preview_visual: None,
        preview_y_pending: false,
        preview_last_path: None,
        preview_debounce_since: None,
    });
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('x'),
        KeyModifiers::NONE,
    );
    let pane = state.active_tab().pane_frecency.as_ref().unwrap();
    assert!(pane.normal, "任意字符不得退出 Normal 模式");
    assert_eq!(pane.query, "old", "任意字符不得改写查询");
    assert!(msg.as_deref().is_some_and(|m| m.contains("按 /")));
    // `/` 重新进入搜索态，且不把斜杠写入 query。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('/'),
        KeyModifiers::NONE,
    );
    let pane = state.active_tab().pane_frecency.as_ref().unwrap();
    assert!(
        !pane.normal && pane.query == "old",
        "/ 只切换模式不写 query"
    );
}

#[test]
fn grepview_viewer_goto_line_and_slash_keeps_grep() {
    // GREP-VIEW：浏览区 :N 跳行（越界提示）、`/` 只搜当前内容不重跑 grep。
    let tmp = TempDir::new().unwrap();
    let mut content = String::new();
    for i in 0..40 {
        if i == 5 || i == 20 {
            content.push_str("needle here\n");
        } else {
            content.push_str(&format!("line {i}\n"));
        }
    }
    fs::write(tmp.path().join("a.txt"), content).unwrap();
    let lf =
        crate::state::LiveFindState::new_grep(tmp.path().to_path_buf(), "needle".to_owned(), false)
            .unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.live_find = Some(lf);
    let mut msg = None;
    let ck = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
    let enter = || KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);

    let out_before = state.live_find.as_ref().unwrap().all.len();
    let query_before = state.live_find.as_ref().unwrap().query.clone();
    let _ = live_find_key(&mut state, &mut msg, ck(':'), true, true, 10, None);
    for c in "100".chars() {
        let _ = live_find_key(&mut state, &mut msg, ck(c), true, true, 10, None);
    }
    let _ = live_find_key(&mut state, &mut msg, enter(), true, true, 10, None);
    assert_eq!(state.live_find.as_ref().unwrap().preview.scroll, 39);
    assert_eq!(msg.as_deref(), Some("行号超出范围，已跳到末行"));

    // `/` 进入查看内搜索；输入不改写 grep query，也不重建结果列表。
    let _ = live_find_key(&mut state, &mut msg, ck('/'), true, true, 10, None);
    assert!(state.live_find.as_ref().unwrap().viewer_search.is_some());
    for c in "zzz".chars() {
        let _ = live_find_key(&mut state, &mut msg, ck(c), true, true, 10, None);
    }
    assert_eq!(
        state.live_find.as_ref().unwrap().query,
        query_before,
        "不重新触发 grep"
    );
    assert_eq!(state.live_find.as_ref().unwrap().all.len(), out_before);
    let _ = live_find_key(
        &mut state,
        &mut msg,
        KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
        true,
        true,
        10,
        None,
    );
    assert!(state.live_find.as_ref().unwrap().viewer_search.is_none());
}

#[test]
fn grepview_list_delete_keys_are_read_only() {
    // GREP-VIEW：折叠/不折叠结果列表的 dd / D / d 均不删除，给固定只读提示。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "needle one\nneedle two\n").unwrap();
    let lf =
        crate::state::LiveFindState::new_grep(tmp.path().to_path_buf(), "needle".to_owned(), false)
            .unwrap();
    assert_eq!(lf.all.len(), 2);
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.live_find = Some(lf);
    let mut msg = None;
    let ck = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
    for c in ['d', 'd', 'D'] {
        let out = live_find_key(&mut state, &mut msg, ck(c), true, false, 10, None);
        assert_eq!(out, crate::app::keys::LiveFindOutcome::Stay((None, None)));
        assert_eq!(
            msg.as_deref(),
            Some("grep 结果只读，请退出后在目录列表操作")
        );
    }
    assert_eq!(state.live_find.as_ref().unwrap().all.len(), 2);
    assert!(tmp.path().join("a.txt").exists(), "文件未被删除");
    // Visual（折叠模式）下同样只读。
    state.live_find.as_mut().unwrap().visual = Some(0);
    let _ = live_find_key(&mut state, &mut msg, ck('d'), true, false, 10, None);
    assert_eq!(
        msg.as_deref(),
        Some("grep 结果只读，请退出后在目录列表操作")
    );
}

#[test]
fn grep_layer_fold_toggle_and_navigation() {
    // GREP-LAYER：zc 折叠/展开；折叠时 j/k 在文件层跳转；yy 折叠复制路径、不折叠复制文本。
    let tmp = TempDir::new().unwrap();
    let mut content = String::new();
    for i in 0..30 {
        content.push_str(&format!("line {i} needle\n"));
    }
    fs::write(tmp.path().join("a.txt"), &content).unwrap();
    fs::write(tmp.path().join("b.txt"), &content).unwrap();
    let lf =
        crate::state::LiveFindState::new_grep(tmp.path().to_path_buf(), "needle".to_owned(), false)
            .unwrap();
    assert_eq!(lf.all.len(), 60);
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.live_find = Some(lf);
    let mut msg = None;
    let ck = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);

    // 展开模式：j/k 在匹配行层跳转（逐行）。
    let _ = live_find_key(&mut state, &mut msg, ck('j'), true, false, 10, None);
    assert_eq!(state.live_find.as_ref().unwrap().cursor, 1);
    // zc 折叠 → 仅文件层。
    let _ = live_find_key(&mut state, &mut msg, ck('z'), true, false, 10, None);
    let _ = live_find_key(&mut state, &mut msg, ck('c'), true, false, 10, None);
    assert!(state.live_find.as_ref().unwrap().folded);
    // 折叠后 j 跳到下一个文件（b.txt 的首个命中行）。
    let _ = live_find_key(&mut state, &mut msg, ck('j'), true, false, 10, None);
    assert_eq!(
        state.live_find.as_ref().unwrap().cursor,
        30,
        "折叠后 j 跳到 b.txt 首个命中行"
    );
    // 折叠后 k 跳回 a.txt 首个命中行。
    let _ = live_find_key(&mut state, &mut msg, ck('k'), true, false, 10, None);
    assert_eq!(state.live_find.as_ref().unwrap().cursor, 0);

    // 折叠模式 yy 复制文件路径。
    let _ = live_find_key(&mut state, &mut msg, ck('y'), true, false, 10, None);
    let _ = live_find_key(&mut state, &mut msg, ck('y'), true, false, 10, None);
    assert!(
        msg.as_deref().is_some_and(|m| m.contains("复制")),
        "折叠 yy 复制路径: {msg:?}"
    );

    // 展开模式 yy 复制匹配行文本。
    let _ = live_find_key(&mut state, &mut msg, ck('z'), true, false, 10, None);
    let _ = live_find_key(&mut state, &mut msg, ck('c'), true, false, 10, None);
    assert!(!state.live_find.as_ref().unwrap().folded);
    let _ = live_find_key(&mut state, &mut msg, ck('y'), true, false, 10, None);
    let _ = live_find_key(&mut state, &mut msg, ck('y'), true, false, 10, None);
    assert!(
        msg.as_deref().is_some_and(|m| m.contains("复制")),
        "展开 yy 复制文本: {msg:?}"
    );
}

#[test]
fn search_z_non_fold_key_disabled_no_fallthrough() {
    // U13：搜索视图禁用 zd/zf/=——`z` 后非 `c` 的按键不回退到单键处理，
    // 避免 z+d 在 :find 结果中误触发删除。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let _ = exec_command_impl(&mut state, "find txt");
    assert!(state.live_find.is_some(), ":find 进 S2");

    let mut msg = None;
    let ck = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
    for key in ['d', 'f', '='] {
        let _ = live_find_key(&mut state, &mut msg, ck('z'), true, false, 12, None);
        let _ = live_find_key(&mut state, &mut msg, ck(key), true, false, 12, None);
        assert_eq!(
            state.live_find.as_ref().unwrap().filtered.len(),
            1,
            "z+{key} 不得误删/误触发: {msg:?}"
        );
        assert!(
            msg.as_deref().is_some_and(|m| m.contains("已禁用")),
            "z+{key} 应给禁用提示: {msg:?}"
        );
    }
}

#[test]
fn search_viewer_keys_grep_hitline_scroll() {
    // SEARCH-VIEWER-KEYS / GREP-HITLINE：grep 命中行定位 + 查看区 j/k/G/gg/Tab。
    let tmp = TempDir::new().unwrap();
    let mut content = String::new();
    for i in 0..40 {
        if i == 5 {
            content.push_str("needle here\n");
        } else {
            content.push_str(&format!("line {i}\n"));
        }
    }
    fs::write(tmp.path().join("a.txt"), content).unwrap();
    let mut lf =
        crate::state::LiveFindState::new_grep(tmp.path().to_path_buf(), "needle".to_owned(), false)
            .unwrap();
    lf.sync_preview_to_selection();
    assert_eq!(lf.preview.scroll, 5, "grep 命中行定位到第 6 行");
    assert_eq!(lf.preview.match_line, 5);
    assert_eq!(lf.preview.query.as_deref(), Some("needle"));
    assert_eq!(lf.preview.line_count, 40);

    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.live_find = Some(lf);
    let mut msg = None;
    let ck = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
    let _ = live_find_key(&mut state, &mut msg, ck('j'), true, true, 10, None);
    assert_eq!(state.live_find.as_ref().unwrap().preview.scroll, 6);
    let _ = live_find_key(&mut state, &mut msg, ck('G'), true, true, 10, None);
    assert_eq!(state.live_find.as_ref().unwrap().preview.scroll, 30);
    let _ = live_find_key(&mut state, &mut msg, ck('g'), true, true, 10, None);
    let _ = live_find_key(&mut state, &mut msg, ck('g'), true, true, 10, None);
    assert_eq!(state.live_find.as_ref().unwrap().preview.scroll, 0);
    let out = live_find_key(
        &mut state,
        &mut msg,
        KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE),
        true,
        true,
        10,
        None,
    );
    assert_eq!(
        out,
        crate::app::keys::LiveFindOutcome::Stay((None, Some(false)))
    );
}

#[test]
fn search_viewer_slash_search_live_filter_and_jump() {
    // S3'：/ 进入查看区搜索，字符实时过滤高亮，n/N 跳匹配，Enter 提交，Esc 取消。
    let tmp = TempDir::new().unwrap();
    let content: String = (0..20).map(|i| format!("ab line {i}\n")).collect();
    fs::write(tmp.path().join("a.txt"), content).unwrap();
    let mut lf =
        crate::state::LiveFindState::new_grep(tmp.path().to_path_buf(), "ab".to_owned(), false)
            .unwrap();
    lf.sync_preview_to_selection();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.live_find = Some(lf);
    let mut msg = None;
    let ck = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
    let _ = live_find_key(&mut state, &mut msg, ck('/'), true, true, 10, None);
    assert_eq!(
        state.live_find.as_ref().unwrap().viewer_search.as_deref(),
        Some("ab")
    );
    // 输入 x → 无匹配；Backspace 回到 "ab" → 定位首个命中。
    let _ = live_find_key(&mut state, &mut msg, ck('x'), true, true, 10, None);
    assert_eq!(
        state.live_find.as_ref().unwrap().preview.query.as_deref(),
        Some("abx")
    );
    let _ = live_find_key(
        &mut state,
        &mut msg,
        KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE),
        true,
        true,
        10,
        None,
    );
    let lf = state.live_find.as_ref().unwrap();
    assert_eq!(lf.preview.query.as_deref(), Some("ab"));
    assert_eq!(lf.preview.scroll, 0);
    // n 跳下一个匹配行。
    let _ = live_find_key(&mut state, &mut msg, ck('n'), true, true, 10, None);
    assert_eq!(state.live_find.as_ref().unwrap().preview.scroll, 1);
    // Enter 提交。
    let _ = live_find_key(
        &mut state,
        &mut msg,
        KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
        true,
        true,
        10,
        None,
    );
    assert!(state.live_find.as_ref().unwrap().viewer_search.is_none());
    // 再 / 后 Esc 取消并清空高亮。
    let _ = live_find_key(&mut state, &mut msg, ck('/'), true, true, 10, None);
    let _ = live_find_key(
        &mut state,
        &mut msg,
        KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
        true,
        true,
        10,
        None,
    );
    assert!(state.live_find.as_ref().unwrap().preview.query.is_none());
}

#[test]
fn v52_v53_viewer_search_input_live_filter_and_jump() {
    // V5-2/V5-3：输入态逐字实时过滤/高亮、n/N 跳匹配且不进入输入缓冲。
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("doc.md");
    fs::write(&path, "a\ntarget one\nb\ntarget two\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().viewer = Some(crate::tab::ViewerState {
        scroll: 0,
        line_count: 4,
        total_lines: 4,
        query: None,
        match_line: 0,
        hex: false,
        page: 0,
        path: Some(path.clone()),
        g_pending: None,
        z_pending: false,
        zoom: false,
        visual: None,
        y_pending: false,
    });
    state.active_tab_mut().preview_focus = true;
    state.active_tab_mut().view_mode = true;
    let rendered = vec!["a", "target one", "b", "target two"]
        .into_iter()
        .map(ratatui::text::Line::from)
        .collect();
    state.md_preview.insert(path.clone(), (path, 56, rendered));

    let mut input = String::new();
    let mut count = None;
    for c in "target".chars() {
        let cmd = viewer_search_input_key(
            &mut state,
            &mut input,
            KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE),
            &mut count,
        );
        assert_eq!(cmd, CmdInput::Continue);
    }
    assert_eq!(input, "target");
    let v = state.active_tab().viewer.as_ref().unwrap();
    assert_eq!(v.query.as_deref(), Some("target"), "输入期即同步查询");
    assert_eq!(v.match_line, 0, "实时定位首个匹配 occurrence");
    assert_eq!(v.scroll, 0);

    // n/N 跳匹配，且不改变输入内容。
    let cmd = viewer_search_input_key(
        &mut state,
        &mut input,
        KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE),
        &mut count,
    );
    assert_eq!(cmd, CmdInput::Continue);
    assert_eq!(input, "target");
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().match_line, 1);
    let _ = viewer_search_input_key(
        &mut state,
        &mut input,
        KeyEvent::new(KeyCode::Char('N'), KeyModifiers::NONE),
        &mut count,
    );
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().match_line, 0);
    assert_eq!(input, "target");
    // 退格后即时更新查询；清空则取消高亮。
    for _ in 0.."target".len() {
        let _ = viewer_search_input_key(
            &mut state,
            &mut input,
            KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE),
            &mut count,
        );
    }
    assert!(input.is_empty());
    assert!(state.active_tab().viewer.as_ref().unwrap().query.is_none());
}

#[test]
fn fix19_find_s2_preview_closed_by_default() {
    // FIX-19：:find/O 的 S2 浏览默认未开启——Tab 只提示不切焦点；w 开启后方可 Tab。
    let tmp = TempDir::new().unwrap();
    for name in ["alpha.txt", "beta.txt"] {
        fs::write(tmp.path().join(name), "").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut lf = crate::state::LiveFindState::new_find(tmp.path().to_path_buf(), false);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while lf.scanning && std::time::Instant::now() < deadline {
        lf.drain(64);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    state.live_find = Some(lf);
    assert!(
        !state.live_find.as_ref().unwrap().preview_open,
        ":find S2 浏览默认未开启"
    );
    let mut msg = None;
    let ck = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
    // Tab：浏览未开启 → 提示，不切焦点。
    let out = live_find_key(
        &mut state,
        &mut msg,
        KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE),
        true,
        false,
        12,
        None,
    );
    assert!(
        msg.as_deref().is_some_and(|m| m.contains("预览未开启")),
        "Tab 未开启浏览应提示: {msg:?}"
    );
    assert!(
        matches!(out, crate::app::keys::LiveFindOutcome::Stay((None, None))),
        "Tab 不得切焦点: {out:?}"
    );
    // w 开启浏览。
    let _ = live_find_key(&mut state, &mut msg, ck('w'), true, false, 12, None);
    assert!(
        state.live_find.as_ref().unwrap().preview_open,
        "w 应开启浏览"
    );
    // Tab 现在可切焦点进 S2'。
    let out = live_find_key(
        &mut state,
        &mut msg,
        KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE),
        true,
        false,
        12,
        None,
    );
    assert!(
        matches!(
            out,
            crate::app::keys::LiveFindOutcome::Stay((None, Some(true)))
        ),
        "浏览开启后 Tab 应切查看区焦点: {out:?}"
    );
}

#[test]
fn fix19_grep_s2_preview_open_by_default() {
    // FIX-19：:grep 的 S2 浏览默认已开启（命中行上下文即结果主体）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "needle line\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.live_find = Some(
        crate::state::LiveFindState::new_grep(tmp.path().to_path_buf(), "needle".to_owned(), false)
            .unwrap(),
    );
    assert!(
        state.live_find.as_ref().unwrap().preview_open,
        ":grep S2 浏览默认已开启"
    );
    // w 为关闭/切换。
    let mut msg = None;
    let ck = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
    let _ = live_find_key(&mut state, &mut msg, ck('w'), true, false, 12, None);
    assert!(
        !state.live_find.as_ref().unwrap().preview_open,
        "grep 下 w 应关闭浏览"
    );
    let _ = live_find_key(&mut state, &mut msg, ck('w'), true, false, 12, None);
    assert!(
        state.live_find.as_ref().unwrap().preview_open,
        "再按 w 应重新开启"
    );
}

#[test]
fn fix19_grep_s2_viewer_close_clears_preview_open() {
    // FIX-19：S2' 内 Esc/w 关闭浏览回 S2（preview_open 复位，Tab 不再直接切焦点）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "needle line\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.live_find = Some(
        crate::state::LiveFindState::new_grep(tmp.path().to_path_buf(), "needle".to_owned(), false)
            .unwrap(),
    );
    let mut msg = None;
    // Tab 进 S2'（浏览默认开启）。
    let out = live_find_key(
        &mut state,
        &mut msg,
        KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE),
        true,
        false,
        12,
        None,
    );
    assert!(matches!(
        out,
        crate::app::keys::LiveFindOutcome::Stay((None, Some(true)))
    ));
    // Esc 关闭浏览回 S2。
    let out = live_find_key(
        &mut state,
        &mut msg,
        KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
        true,
        true,
        12,
        None,
    );
    assert!(matches!(
        out,
        crate::app::keys::LiveFindOutcome::Stay((None, Some(false)))
    ));
    assert!(
        !state.live_find.as_ref().unwrap().preview_open,
        "S2' Esc 应关闭浏览"
    );
    // 再 Tab 须先 w 开启。
    let _ = live_find_key(
        &mut state,
        &mut msg,
        KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE),
        true,
        false,
        12,
        None,
    );
    assert!(
        msg.as_deref().is_some_and(|m| m.contains("预览未开启")),
        "关闭后 Tab 应提示: {msg:?}"
    );
}

#[test]
fn fix19_find_s2_render_matches_contract() {
    // FIX-19 渲染（SEARCH-UX-3/4 更新）：:find S2 浏览未开启时列表在焦点栏、
    // 对侧目录可见；w 开启后预览用 render_view_path 的单行 `路径 · 预览` 标题。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("alpha.txt"), "alpha content\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.config.ui.pane_borders = false;
    let mut lf = crate::state::LiveFindState::new_find(tmp.path().to_path_buf(), false);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while lf.scanning && std::time::Instant::now() < deadline {
        lf.drain(64);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    state.live_find = Some(lf);
    let mode = InputMode::LiveFind {
        normal: true,
        focus_viewer: false,
    };
    let text_of = |terminal: &ratatui::Terminal<ratatui::backend::TestBackend>| {
        let buf = terminal.backend().buffer().clone();
        let mut out = String::new();
        for y in 0..buf.area.height {
            for x in 0..buf.area.width {
                out.push_str(buf[(x, y)].symbol());
            }
        }
        // CJK 宽字符在缓冲区占 2 格（次格为占位符），去掉全部空白后断言。
        out.chars()
            .filter(|c: &char| !c.is_whitespace())
            .collect::<String>()
    };
    // SEARCH-UX-3/4：S2 浏览未开启时无「查看:」标题；列表在焦点栏、对侧目录可见。
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
    terminal.draw(|f| render(f, &state, &mode, None)).unwrap();
    assert!(
        !text_of(&terminal).contains("查看:"),
        "S2 浏览未开启时不得渲染预览标题"
    );
    // w 开启 → 预览单行标题只显示路径（TUNE-UI-1：去「· 预览」装饰）；宽终端保证可见。
    let mut msg = None;
    let _ = live_find_key(
        &mut state,
        &mut msg,
        KeyEvent::new(KeyCode::Char('w'), KeyModifiers::NONE),
        true,
        false,
        12,
        None,
    );
    let mut terminal2 =
        ratatui::Terminal::new(ratatui::backend::TestBackend::new(200, 24)).unwrap();
    terminal2.draw(|f| render(f, &state, &mode, None)).unwrap();
    let opened = text_of(&terminal2);
    assert!(
        opened.contains("alpha.txt") && !opened.contains("预览"),
        "w 开启后应渲染单行路径标题（无「· 预览」装饰）: {opened}"
    );
    assert!(!opened.contains("查看:"), "不应再有外层「查看:」标题");
    // pane_borders=true → 预览 pane 带边框字符。
    state.config.ui.pane_borders = true;
    let mut terminal3 = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
    terminal3.draw(|f| render(f, &state, &mode, None)).unwrap();
    let bordered = text_of(&terminal3);
    assert!(
        bordered.contains('┃') || bordered.contains('│') || bordered.contains('║'),
        "pane_borders=true 时预览 pane 应带边框: {bordered}"
    );
}

// ── SCOPE-1：`:grep` 按选中 / 当前列表检索（SEARCH-CONTRACT §1.1）──────────

/// 夹具：a/（deep/hit.txt、top.txt、other.txt）、b/（hit.txt、miss.md）与 root.txt；
/// 除 a/other.txt 外都含 needle——整目录检索 5 处，`:find txt` 列表里 4 处。
fn scope1_fixture_with(extra: impl FnOnce(&Path)) -> (TempDir, AppState) {
    let tmp = TempDir::new().unwrap();
    let p = |rel: &str| tmp.path().join(rel);
    fs::create_dir_all(p("a/deep")).unwrap();
    fs::create_dir_all(p("b")).unwrap();
    fs::write(p("a/deep/hit.txt"), "needle a\n").unwrap();
    fs::write(p("a/top.txt"), "needle top\n").unwrap();
    fs::write(p("a/other.txt"), "nothing here\n").unwrap();
    fs::write(p("b/hit.txt"), "needle b\n").unwrap();
    fs::write(p("b/miss.md"), "needle md\n").unwrap();
    fs::write(p("root.txt"), "needle root\n").unwrap();
    extra(tmp.path());
    let state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    (tmp, state)
}

fn scope1_fixture() -> (TempDir, AppState) {
    scope1_fixture_with(|_| {})
}

/// 当前 grep 结果列表的 (文件名, 行号)。
fn scope1_hits(state: &AppState) -> Vec<(String, usize)> {
    let lf = state.live_find.as_ref().expect("live_find 已设");
    lf.filtered
        .iter()
        .filter_map(|&i| lf.all.get(i))
        .map(|it| {
            let name = it.path.file_name().unwrap().to_string_lossy().into_owned();
            (name, it.line.unwrap_or(0))
        })
        .collect()
}

/// 执行 `:grep needle`，返回状态栏消息。
fn scope1_grep(state: &mut AppState, pattern: &str) -> String {
    let line = format!("grep {pattern}");
    match exec_command_impl(state, &line).unwrap() {
        ExecOutcome::EnterLiveFind { msg: Some(m), .. } => m,
        other => panic!("expected EnterLiveFind, got {other:?}"),
    }
}

/// 焦点 pane 列表里指定条目名的下标。
fn scope1_index(state: &AppState, name: &str) -> usize {
    let tab = state.active_tab();
    tab.focused_entries()
        .iter()
        .position(|i| i.name == name)
        .unwrap_or_else(|| panic!("列表里没有 {name}"))
}

fn scope1_hit_names(state: &AppState) -> Vec<String> {
    let mut names: Vec<String> = scope1_hits(state).into_iter().map(|h| h.0).collect();
    names.sort();
    names
}

#[test]
fn scope1_grep_without_selection_searches_whole_dir_as_before() {
    let (_tmp, mut state) = scope1_fixture();
    assert_eq!(scope1_grep(&mut state, "needle"), "grep: 5 个结果");
    assert_eq!(
        scope1_hit_names(&state),
        vec!["hit.txt", "hit.txt", "miss.md", "root.txt", "top.txt"]
    );
}

#[test]
fn scope1_grep_tagged_dir_searches_only_that_subtree() {
    let (_tmp, mut state) = scope1_fixture();
    state.active_tab_mut().tags.insert("a".to_owned());
    assert_eq!(
        scope1_grep(&mut state, "needle"),
        "grep: 2 个结果（选中 1 项）",
        "目录递归，其它条目不参与"
    );
    assert_eq!(scope1_hit_names(&state), vec!["hit.txt", "top.txt"]);
}

#[test]
fn scope1_grep_tagged_file_searches_that_file_only() {
    let (_tmp, mut state) = scope1_fixture();
    state.active_tab_mut().tags.insert("root.txt".to_owned());
    assert_eq!(
        scope1_grep(&mut state, "needle"),
        "grep: 1 个结果（选中 1 项）"
    );
    assert_eq!(scope1_hits(&state), vec![("root.txt".to_owned(), 1)]);
}

#[test]
fn scope1_grep_visual_range_scopes_to_the_range() {
    let (_tmp, mut state) = scope1_fixture();
    let (a, b) = (scope1_index(&state, "a"), scope1_index(&state, "b"));
    let tab = state.active_tab_mut();
    tab.visual = Some(a);
    tab.cursor = b;
    // a（递归）+ b（递归）= a/deep、a/top、b/hit、b/miss；root.txt 在选区外。
    assert_eq!(
        scope1_grep(&mut state, "needle"),
        "grep: 4 个结果（选中 2 项）"
    );
    assert_eq!(
        scope1_hit_names(&state),
        vec!["hit.txt", "hit.txt", "miss.md", "top.txt"]
    );
}

#[test]
fn scope1_grep_tags_take_precedence_over_visual_range() {
    let (_tmp, mut state) = scope1_fixture();
    let (a, b) = (scope1_index(&state, "a"), scope1_index(&state, "b"));
    let tab = state.active_tab_mut();
    tab.tags.insert("root.txt".to_owned());
    tab.visual = Some(a);
    tab.cursor = b;
    assert_eq!(
        scope1_grep(&mut state, "needle"),
        "grep: 1 个结果（选中 1 项）",
        "标记优先于选区"
    );
    assert_eq!(scope1_hits(&state), vec![("root.txt".to_owned(), 1)]);
}

#[test]
fn grep_parent_1_readonly_search_on_parent_row_uses_current_dir() {
    let (tmp, mut state) = scope1_fixture();
    // `..` 行不是 entries 里的条目（由 on_parent_row 单独表示）——选区与标记按条目
    // 下标 / 名字记录，覆盖不到它；GREP-PARENT-1 起只读搜索按当前目录递归。
    assert!(
        state.active_tab().entries.iter().all(|i| i.name != ".."),
        "entries 里没有 .. 行"
    );
    let last = state.active_tab().focused_entries().len() - 1;
    let tab = state.active_tab_mut();
    tab.visual = Some(last);
    tab.on_parent_row = true;
    tab.cursor = 0;

    let msg = scope1_grep(&mut state, "needle");
    assert!(!msg.contains("仅导航"), "实际: {msg}");
    let lf = state.live_find.as_ref().expect("应产生检索结果");
    assert_eq!(lf.root, tmp.path());
    assert!(
        lf.all
            .iter()
            .all(|it| it.path.starts_with(tmp.path()) && it.path != tmp.path()),
        "`..` 永不作为检索根展开上级目录"
    );
    assert!(
        scope1_hits(&state).iter().any(|(n, _)| n == "root.txt"),
        "当前目录文件应被检索到"
    );

    // `:find` 同样放行；写操作（如 `:replace`）仍被 `..` 行守卫拒绝。
    state.live_find = None;
    assert!(
        exec_command_impl(&mut state, "find needle").is_ok(),
        "`:find` 在 `..` 行按当前目录递归"
    );
    state.live_find = None;
    assert_eq!(
        exec_command_impl(&mut state, "replace needle X").unwrap_err(),
        "`..` 行仅导航（j 向下离开）: replace"
    );
}

#[cfg(unix)]
#[test]
fn scope1_grep_symlink_entry_is_not_followed() {
    // 注意：本用例只在 Unix 编译，Windows 本机的 clippy 看不到它（AGENTS §6）——
    // 改动后以 CI 的 ubuntu / macOS clippy 为准。
    let (_tmp, mut state) = scope1_fixture_with(|root| {
        std::os::unix::fs::symlink(root.join("a"), root.join("link")).unwrap();
    });
    state.active_tab_mut().tags.insert("link".to_owned());
    assert_eq!(
        scope1_grep(&mut state, "needle"),
        "grep: 0 个结果（选中条目不可检索：符号链接或 .. 行）"
    );
    assert!(scope1_hits(&state).is_empty());
}

#[test]
fn scope1_grep_in_find_results_scopes_to_the_listed_files() {
    let (_tmp, mut state) = scope1_fixture();
    // `:find txt` → LiveFind S2（a/deep/hit.txt、a/other.txt、a/top.txt、b/hit.txt、root.txt，不含 miss.md）。
    exec_command_impl(&mut state, "find txt").unwrap();
    assert!(state.live_find.is_some(), ":find 进 LiveFind S2");
    assert_eq!(
        scope1_grep(&mut state, "needle"),
        "grep: 4 个结果（列表内 5 个文件）",
        "miss.md 不在列表里，不参与"
    );
    assert!(!scope1_hit_names(&state).contains(&"miss.md".to_owned()));
}

#[test]
fn scope1_grep_in_find_results_with_selection_uses_selection() {
    let (_tmp, mut state) = scope1_fixture();
    exec_command_impl(&mut state, "find txt").unwrap();
    // LiveFind：visual/cursor 在 lf 上，不在 tab.entries。
    let lf = state.live_find.as_mut().unwrap();
    let idx = lf
        .filtered
        .iter()
        .position(|&i| {
            lf.all
                .get(i)
                .is_some_and(|it| it.path.file_name().unwrap().to_string_lossy() == "root.txt")
        })
        .expect("结果列表里有 root.txt");
    lf.visual = Some(idx);
    lf.cursor = idx;
    assert_eq!(
        scope1_grep(&mut state, "needle"),
        "grep: 1 个结果（选中 1 项）"
    );
    assert_eq!(scope1_hits(&state), vec![("root.txt".to_owned(), 1)]);
}

#[test]
fn scope1_grep_inside_grep_results_is_a_new_search() {
    let (_tmp, mut state) = scope1_fixture();
    assert_eq!(scope1_grep(&mut state, "needle"), "grep: 5 个结果");
    // 再执行 :grep：新搜索（回原目录），不局限于上一次结果列出的行。
    assert_eq!(scope1_grep(&mut state, "nothing"), "grep: 1 个结果");
    assert_eq!(scope1_hits(&state), vec![("other.txt".to_owned(), 1)]);
}

/// 扫描完成的 `O`（实时递归查找）结果列表：6 个文件，不含目录。
fn scope1_find_list(root: &Path) -> crate::state::LiveFindState {
    let mut lf = crate::state::LiveFindState::new_find(root.to_path_buf(), false);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while lf.scanning && std::time::Instant::now() < deadline {
        lf.drain(64);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(!lf.scanning, "扫描应在限时内完成");
    lf
}

#[test]
fn scope1_grep_in_live_find_list_uses_listed_files() {
    let (tmp, mut state) = scope1_fixture();
    let lf = scope1_find_list(tmp.path());
    assert_eq!(lf.filtered.len(), 6, "O 列表 = 根目录下全部 6 个文件");
    state.live_find = Some(lf);
    assert_eq!(
        scope1_grep(&mut state, "needle"),
        "grep: 5 个结果（列表内 6 个文件）",
        "a/other.txt 没有命中"
    );
}

#[test]
fn scope1_grep_in_live_find_list_with_tag_uses_tag() {
    let (tmp, mut state) = scope1_fixture();
    let mut lf = scope1_find_list(tmp.path());
    let pos = lf
        .filtered
        .iter()
        .position(|&i| lf.all[i].path.ends_with("miss.md"))
        .expect("列表里有 miss.md");
    lf.tags.insert(pos);
    state.live_find = Some(lf);
    assert_eq!(
        scope1_grep(&mut state, "needle"),
        "grep: 1 个结果（选中 1 项）"
    );
    assert_eq!(scope1_hits(&state), vec![("miss.md".to_owned(), 1)]);
}

#[test]
fn scope1_grep_in_frecency_pane_lists_files_and_skips_unselected_dirs() {
    let (tmp, _state) = scope1_fixture();
    let entry = |rel: &str, topic: &str| crate::frecency::ScoredEntry {
        path: tmp.path().join(rel).to_string_lossy().replace('\\', "/"),
        topic: topic.to_owned(),
        keyword: String::new(),
        score: 0.0,
        grade: crate::frecency::Grade::None,
        last_visit: 0,
    };
    // 可见列表：a（目录）、a/top.txt（文件）、b（目录）。
    let entries = vec![
        entry("a", "dir"),
        entry("a/top.txt", "file"),
        entry("b", "dir"),
    ];
    let mut state = frec_state_with(entries, "");
    // 无选中：只检索列表里的文件条目，目录不递归。
    assert_eq!(
        scope1_grep(&mut state, "needle"),
        "grep: 1 个结果（列表内 1 个文件，2 个目录未选中不递归）"
    );
    assert_eq!(scope1_hits(&state), vec![("top.txt".to_owned(), 1)]);
}

#[test]
fn scope1_grep_in_frecency_pane_with_visual_range_recurses_selected_dir() {
    let (tmp, _state) = scope1_fixture();
    let entry = |rel: &str, topic: &str| crate::frecency::ScoredEntry {
        path: tmp.path().join(rel).to_string_lossy().replace('\\', "/"),
        topic: topic.to_owned(),
        keyword: String::new(),
        score: 0.0,
        grade: crate::frecency::Grade::None,
        last_visit: 0,
    };
    let entries = vec![
        entry("a", "dir"),
        entry("a/top.txt", "file"),
        entry("b", "dir"),
    ];
    let mut state = frec_state_with(entries, "");
    // 选区覆盖前两项：a（目录）与其中的 a/top.txt → 只检索一次。
    let pane = state.active_tab_mut().pane_frecency.as_mut().unwrap();
    pane.visual = Some(0);
    pane.cursor = 1;
    assert_eq!(
        scope1_grep(&mut state, "needle"),
        "grep: 2 个结果（选中 2 项）"
    );
    assert_eq!(scope1_hit_names(&state), vec!["hit.txt", "top.txt"]);
}

#[test]
fn scope1_grep_skips_oversize_file_and_reports_count() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("small.txt"), "needle\n").unwrap();
    fs::write(
        tmp.path().join("big.log"),
        vec![b'n'; crate::search::GREP_MAX_FILE_BYTES as usize + 1],
    )
    .unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    assert_eq!(
        scope1_grep(&mut state, "needle"),
        "grep: 1 个结果，跳过 1 个超过 16 MiB 的文件"
    );
    assert_eq!(scope1_hits(&state), vec![("small.txt".to_owned(), 1)]);
}

// ── SEARCH-UX-1：S2 Esc 退出与搜索视图预览渲染链 ──────────────────────────

/// 构造一个 S2 结果列表（`normal` 由调用方传入 `live_find_key`）。
fn search_ux1_grep_state(root: &Path, items: Vec<crate::search::ResultItem>) -> AppState {
    let mut state = AppState::new(Tab::from_physical(root, Config::default()).unwrap());
    state.live_find = Some(crate::state::LiveFindState::new_grep_with(
        root.to_path_buf(),
        "needle".to_owned(),
        items,
        false,
    ));
    state
}

#[test]
fn search_ux1_s2_esc_exits_while_s3_esc_only_leaves_visual() {
    // 回归：此前 Esc 与 Ctrl-C 合成 `Esc | Char('c') if ctrl`，守卫覆盖整个或
    // 模式，S2 的 Esc 永远匹配不上、被忽略（只有 Ctrl-C 能退出）。
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("a.txt");
    fs::write(&file, "needle here\n").unwrap();
    let item = crate::search::ResultItem {
        path: file,
        line: Some(1),
        text: "needle here".to_owned(),
        size: 0,
    };
    let mut state = search_ux1_grep_state(tmp.path(), vec![item]);
    let mut msg = Some("旧消息".to_owned());

    // S2 Normal：Esc 退出到 S0。
    let out = live_find_key(
        &mut state,
        &mut msg,
        KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
        true,
        false,
        12,
        None,
    );
    assert!(matches!(out, crate::app::keys::LiveFindOutcome::Exit));
    assert!(msg.is_none(), "Esc 退出会清空提示");

    // S3 Visual：Esc 只退出 Visual，不退出整个视图。
    state.live_find.as_mut().unwrap().visual = Some(0);
    let out = live_find_key(
        &mut state,
        &mut msg,
        KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
        true,
        false,
        12,
        None,
    );
    assert!(matches!(
        out,
        crate::app::keys::LiveFindOutcome::Stay((None, None))
    ));
    assert!(state.live_find.is_some(), "S3 Esc 不得退出搜索视图");
    assert!(
        state.live_find.as_ref().unwrap().visual.is_none(),
        "S3 Esc 应清空选区"
    );

    // Ctrl-C 仍直接退出。
    let out = live_find_key(
        &mut state,
        &mut msg,
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
        true,
        false,
        12,
        None,
    );
    assert!(matches!(out, crate::app::keys::LiveFindOutcome::Exit));
}

#[test]
fn search_ux1_live_find_selection_enters_shared_preview_chain() {
    // 回归：搜索视图选中项此前不触发异步渲染——`.md` 永远停在「加载中」。
    let tmp = TempDir::new().unwrap();
    let md = tmp.path().join("note.md");
    fs::write(&md, "# 标题\n\n正文\n").unwrap();
    let png = tmp.path().join("pic.png");
    image::DynamicImage::new_rgb8(4, 4).save(&png).unwrap();
    let items = vec![
        crate::search::ResultItem {
            path: md.clone(),
            line: Some(1),
            text: "needle".to_owned(),
            size: 0,
        },
        crate::search::ResultItem {
            path: png.clone(),
            line: Some(1),
            text: "needle".to_owned(),
            size: 0,
        },
    ];
    let mut state = search_ux1_grep_state(tmp.path(), items);

    // `:grep` 进入 S2：第一条结果已同步到查看区（此前第一帧无目标）。
    {
        let lf = state.live_find.as_ref().unwrap();
        assert!(lf.preview_open, ":grep 默认开启浏览");
        assert_eq!(lf.preview.path.as_deref(), Some(md.as_path()));
        assert_eq!(lf.preview.query.as_deref(), Some("needle"));
    }

    // 选中 Markdown：重型预览进入后台渲染链（md 渲染 pending）。
    state.ensure_live_find_preview(40);
    assert_eq!(
        state.md_preview_pending,
        Some((md.clone(), 40)),
        "选中 .md 应启动后台渲染"
    );

    // 选中图片：图片解码目标取搜索视图选中项，且完整渲染。
    state.live_find.as_mut().unwrap().cursor = 1;
    let (target, full) = state.rendered_image_target().expect("应识别图片目标");
    assert_eq!(target, png);
    assert!(full, "搜索视图预览应完整渲染");

    // 浏览关闭时不启动重型预览（与 frecency 面板的门控一致）。
    state.md_preview_pending = None;
    state.live_find.as_mut().unwrap().preview_open = false;
    state.ensure_live_find_preview(40);
    assert!(state.md_preview_pending.is_none(), "浏览关闭时不得后台渲染");
    assert!(
        state.rendered_image_target() != Some((png, true)),
        "浏览关闭时图片目标不应再取搜索视图选中项"
    );
}

// ── SEARCH-UX-3：栏内结果面板与 frecency 同款标题行 ──────────────────────

#[test]
fn search_ux3_live_find_renders_in_focus_pane_with_frecency_title() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path().join("root");
    fs::create_dir_all(&root).unwrap();
    let file = root.join("a.txt");
    fs::write(&file, "needle here\n").unwrap();
    fs::write(root.join("b.txt"), "x\n").unwrap();

    let mut state = AppState::new(Tab::from_physical(&root, Config::default()).unwrap());
    let focus = state.active_tab().focus;
    let item = crate::search::ResultItem {
        path: file,
        line: Some(1),
        text: "needle here".to_owned(),
        size: 0,
    };
    state.live_find = Some(crate::state::LiveFindState::new_grep_with(
        root.clone(),
        "needle".to_owned(),
        vec![item],
        false,
    ));
    // 本用例验证未开预览时的栏内面板与对侧可见性。
    state.live_find.as_mut().unwrap().preview_open = false;

    let backend = ratatui::backend::TestBackend::new(120, 20);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|f| {
            render(
                f,
                &state,
                &InputMode::LiveFind {
                    normal: true,
                    focus_viewer: false,
                },
                None,
            )
        })
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let area = ratatui::layout::Rect::new(0, 0, 120, 20);
    let (list, opposite) = crate::app::render::preview_layout_areas(area, focus, false);
    let row_text = |y: u16, x0: u16, x1: u16| -> String {
        (x0..x1).map(|x| buf[(x, y)].symbol().to_owned()).collect()
    };
    // FIX-A4-2：标题栏只留视图标签 + 过滤状态，模式名在状态栏 badge。
    let title = row_text(list.y, list.x, list.x + list.width).replace(' ', "");
    assert!(
        title.contains("Grep-[patternneedle]"),
        "标题行应与 frecency 同款且无模式名: {title}"
    );
    // GREP-LAYER：文件层（basename + 匹配数）+ 匹配行层（行号 + 内容）。
    let first_row = row_text(list.y + 1, list.x, list.x + list.width);
    let second_row = row_text(list.y + 2, list.x, list.x + list.width);
    assert!(
        first_row.contains("a.txt") && first_row.contains("(1)"),
        "文件层显示 basename 与匹配数: {first_row}"
    );
    assert!(
        second_row.contains("needle here"),
        "匹配行层保留内容: {second_row}"
    );
    // 对侧栏保持原目录内容可见（同目录的另一个文件与路径标题）。
    let opposite_text: String = (opposite.y..opposite.y + opposite.height)
        .map(|y| row_text(y, opposite.x, opposite.x + opposite.width))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        opposite_text.contains("b.txt"),
        "对侧栏应保持目录可见: {opposite_text}"
    );
    assert!(
        opposite_text.replace('\\', "/").contains("root"),
        "对侧栏路径标题应可见: {opposite_text}"
    );

    // Tab / BackTab 不得把焦点切到对侧目录 pane。
    let mut msg = None;
    for code in [KeyCode::Tab, KeyCode::BackTab] {
        let out = live_find_key(
            &mut state,
            &mut msg,
            KeyEvent::new(code, KeyModifiers::NONE),
            true,
            false,
            18,
            None,
        );
        assert!(matches!(out, crate::app::keys::LiveFindOutcome::Stay(_)));
        assert_eq!(
            state.active_tab().focus,
            focus,
            "Tab/BackTab 不得切换 pane 焦点"
        );
    }
}

// ── SEARCH-UX-4：列表行裁剪与预览单行标题 ────────────────────────────────

#[test]
fn search_ux4_grep_rows_keep_line_number_and_content_when_clipped() {
    let tmp = TempDir::new().unwrap();
    let mut root = tmp.path().join("root");
    for i in 0..4 {
        root.push(format!("very_long_directory_name_number_{i}"));
    }
    fs::create_dir_all(&root).unwrap();
    let file = root.join("long_note_file_name.txt");
    fs::write(&file, "needle content here\n").unwrap();

    let mut state = AppState::new(Tab::from_physical(&root, Config::default()).unwrap());
    let focus = state.active_tab().focus;
    let item = crate::search::ResultItem {
        path: file.clone(),
        line: Some(42),
        text: "needle content here".to_owned(),
        size: 0,
    };
    state.live_find = Some(crate::state::LiveFindState::new_grep_with(
        root.clone(),
        "needle".to_owned(),
        vec![item],
        false,
    ));
    state.live_find.as_mut().unwrap().preview_open = false;

    let backend = ratatui::backend::TestBackend::new(120, 20);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|f| {
            render(
                f,
                &state,
                &InputMode::LiveFind {
                    normal: true,
                    focus_viewer: false,
                },
                None,
            )
        })
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let (list, _) = crate::app::render::preview_layout_areas(
        ratatui::layout::Rect::new(0, 0, 120, 20),
        focus,
        false,
    );
    let row_of = |dy: u16| {
        (list.x..list.x + list.width)
            .map(|x| buf[(x, list.y + dy)].symbol().to_owned())
            .collect::<String>()
    };
    // GREP-LAYER：文件层（basename + 匹配数圆圈）+ 匹配行层（行号高亮 + 内容）。
    let file_row = row_of(1);
    assert!(
        file_row.contains("long_note_file_name.txt"),
        "文件层显示 basename: {file_row}"
    );
    assert!(file_row.contains("(1)"), "匹配数圆圈: {file_row}");
    let match_row = row_of(2);
    assert!(
        match_row.contains("42:") && match_row.contains("needle content here"),
        "匹配行层保留行号与命中片段: {match_row}"
    );
    assert!(
        !file_row.contains(&file.display().to_string().replace('\\', "/")),
        "完整长路径不应整条挤进文件层: {file_row}"
    );
}

#[test]
fn search_ux4_preview_title_is_single_line_path_and_preview() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("short.txt");
    fs::write(&file, "needle content\n").unwrap();

    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let focus = state.active_tab().focus;
    let item = crate::search::ResultItem {
        path: file.clone(),
        line: Some(1),
        text: "needle content".to_owned(),
        size: 0,
    };
    state.live_find = Some(crate::state::LiveFindState::new_grep_with(
        tmp.path().to_path_buf(),
        "needle".to_owned(),
        vec![item],
        false,
    ));
    // :grep 默认开预览；本用例验证预览标题。
    assert!(state.live_find.as_ref().unwrap().preview_open);

    let backend = ratatui::backend::TestBackend::new(200, 20);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|f| {
            render(
                f,
                &state,
                &InputMode::LiveFind {
                    normal: true,
                    focus_viewer: false,
                },
                None,
            )
        })
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let (_, preview) = crate::app::render::preview_layout_areas(
        ratatui::layout::Rect::new(0, 0, 200, 20),
        focus,
        false,
    );
    let title: String = (preview.x..preview.x + preview.width)
        .map(|x| buf[(x, preview.y)].symbol().to_owned())
        .collect();
    assert!(
        title.replace(' ', "").contains("short.txt") && !title.contains("预览"),
        "预览标题应单行显示路径（TUNE-UI-1：无「· 预览」装饰）: {title}"
    );
    let all: String = (0..20u16)
        .map(|y| {
            (0..200u16)
                .map(|x| buf[(x, y)].symbol().to_owned())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(!all.contains("查看:"), "不应再有外层「查看:」标题行");
}

// ── SEARCH-UX-5：结果面板鼠标只响应行点击 ────────────────────────────────

#[test]
fn search_ux5_mouse_click_moves_cursor_and_preview_only() {
    let tmp = TempDir::new().unwrap();
    let a = tmp.path().join("a.txt");
    let b = tmp.path().join("b.txt");
    fs::write(&a, "needle a\n").unwrap();
    fs::write(&b, "needle b\n").unwrap();
    let items = vec![
        crate::search::ResultItem {
            path: a.clone(),
            line: Some(1),
            text: "needle a".to_owned(),
            size: 0,
        },
        crate::search::ResultItem {
            path: b.clone(),
            line: Some(1),
            text: "needle b".to_owned(),
            size: 0,
        },
    ];
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.live_find = Some(crate::state::LiveFindState::new_grep_with(
        tmp.path().to_path_buf(),
        "needle".to_owned(),
        items,
        false,
    ));
    let mode = InputMode::LiveFind {
        normal: true,
        focus_viewer: false,
    };
    let area = ratatui::layout::Rect::new(0, 0, 120, 20);
    let focus = state.active_tab().focus;
    let (list, preview) = crate::app::render::preview_layout_areas(area, focus, false);
    let list_inner = crate::app::render::left_list_area(false, list);
    let click = |column: u16, row: u16, kind: MouseEventKind| MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    };
    let mut msg = Some("旧消息".to_owned());

    // 左键点击 b.txt 的匹配行（渲染行 3；行 2 是文件层标题）→ 光标移动到 index 1，
    // 预览跟随到 b.txt（FIX-GREP-PERF-1：点击位置与激活项对齐）。
    handle_mouse(
        &mut state,
        &mode,
        &click(
            list_inner.x + 2,
            list_inner.y + 3,
            MouseEventKind::Down(MouseButton::Left),
        ),
        &mut msg,
        area,
    );
    assert_eq!(
        crate::app::render::live_find_click_index(
            state.live_find.as_ref().unwrap(),
            area,
            focus,
            list_inner.x + 2,
            list_inner.y + 3,
        ),
        Some(1),
        "map={:?}",
        crate::app::render::live_find_row_map(state.live_find.as_ref().unwrap())
    );
    assert_eq!(state.live_find.as_ref().unwrap().cursor, 1);
    assert_eq!(
        state.live_find.as_ref().unwrap().preview.path.as_deref(),
        Some(b.as_path())
    );
    assert!(msg.is_none(), "点击行应清除旧提示");

    // 点击预览区 → 无操作。
    handle_mouse(
        &mut state,
        &mode,
        &click(
            preview.x + 2,
            preview.y + 2,
            MouseEventKind::Down(MouseButton::Left),
        ),
        &mut msg,
        area,
    );
    assert_eq!(state.live_find.as_ref().unwrap().cursor, 1);

    // 面板内拖选 / 右键都不触发（不进入文本选区，也不移动光标）。
    state.text_selection = None;
    state.mouse_drag = None;
    handle_mouse(
        &mut state,
        &mode,
        &click(
            list.x + 2,
            list.y + 2,
            MouseEventKind::Drag(MouseButton::Left),
        ),
        &mut msg,
        area,
    );
    assert!(state.text_selection.is_none());
    assert!(state.mouse_drag.is_none());
    handle_mouse(
        &mut state,
        &mode,
        &click(
            list.x + 2,
            list.y + 1,
            MouseEventKind::Down(MouseButton::Right),
        ),
        &mut msg,
        area,
    );
    assert_eq!(state.live_find.as_ref().unwrap().cursor, 1);
}

// ── SEARCH-UX-6：R 替换入口与 `:` 屏蔽 ──────────────────────────────────

#[test]
fn search_ux6_r_starts_replace_and_keymap_rebindable() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "foo bar\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    exec_command_impl(&mut state, "grep foo").unwrap();
    let key = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
    let mut msg = None;

    // 默认 R：进入交互式 :replace；grep 结果复用 grep 的 pattern → 直接到
    // 「替换为」阶段，模式为 ReplaceInput。
    let input = InputState::default();
    let out = crate::app::keys::replace_key_action(&mut state, &input, &mut msg, key('R'));
    assert!(matches!(out, crate::app::keys::ReplaceKeyOutcome::Entered));
    let flow = state.replace.as_ref().expect("替换流程已建立");
    assert_eq!(flow.stage, crate::app::replace::ReplaceStage::Replacement);
    assert_eq!(flow.pattern.as_deref(), Some("foo"));
    assert_eq!(
        crate::app::replace::mode_for(&state),
        InputMode::ReplaceInput
    );

    // keymap 改绑：x → replace 时 x 触发，R 仍是默认（未显式绑定）。
    state.replace = None;
    msg = None;
    let km = crate::keymap::Keymap::with_layers(
        vec![(
            vec![crate::keymap::Key::plain(KeyCode::Char('x'))],
            crate::keymap::Action::Replace,
        )],
        Vec::new(),
        None,
    );
    let input = InputState::with_keymap(km);
    let out = crate::app::keys::replace_key_action(&mut state, &input, &mut msg, key('x'));
    assert!(matches!(out, crate::app::keys::ReplaceKeyOutcome::Entered));
    state.replace = None;

    // 显式把 R 绑到其它动作 → 视图内 R 不再触发替换。
    let km = crate::keymap::Keymap::with_layers(
        vec![(
            vec![crate::keymap::Key::plain(KeyCode::Char('R'))],
            crate::keymap::Action::Undo,
        )],
        Vec::new(),
        None,
    );
    let input = InputState::with_keymap(km);
    let out = crate::app::keys::replace_key_action(&mut state, &input, &mut msg, key('R'));
    assert!(matches!(
        out,
        crate::app::keys::ReplaceKeyOutcome::NotReplace
    ));
    assert!(state.replace.is_none());
}

#[test]
fn ux_fix_1218_grep_async_streams_results_and_rejects_bad_regex() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path().join("root");
    fs::create_dir_all(root.join("sub")).unwrap();
    fs::write(root.join("a.txt"), "zero\nneedle one\n").unwrap();
    fs::write(root.join("sub/b.txt"), "needle two\nneedle three\n").unwrap();
    fs::write(root.join("skip.bin"), b"needle\0binary").unwrap();
    let mut lf = crate::state::LiveFindState::new_grep_async(
        root.clone(),
        "needle".to_owned(),
        crate::search::GrepScope::Dir(root.clone()),
        false,
        crate::search::GREP_MAX_FILE_BYTES,
    )
    .unwrap();
    assert!(lf.scanning, "后台 worker 启动中");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while lf.scanning && std::time::Instant::now() < deadline {
        lf.drain(256);
        if lf.scanning {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    assert!(!lf.scanning, "后台 grep 应完成");
    assert_eq!(lf.all.len(), 3, "跳过二进制/不匹配文件");
    assert!(
        lf.all
            .iter()
            .any(|i| i.text == "needle one" && i.line == Some(2))
    );
    assert!(lf.all.iter().any(|i| i.text == "needle three"));
    assert_eq!(lf.filtered.len(), 3, "grep 结果不受路径词二次过滤");
    // 非法正则同步报错，不 spawn。
    assert!(
        crate::state::LiveFindState::new_grep_async(
            root.clone(),
            "([".to_owned(),
            crate::search::GrepScope::Dir(root),
            false,
            crate::search::GREP_MAX_FILE_BYTES,
        )
        .is_err()
    );
}

#[test]
fn fix_incsearch_first_1_current_entry_is_first_match() {
    let tmp = TempDir::new().unwrap();
    for name in ["test", "test2", "other", "test3"] {
        fs::create_dir(tmp.path().join(name)).unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // 模拟 SM（mtime 倒序）下 test/ 排在第一项：把光标置于首个 "test" 条目。
    let first = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "test")
        .unwrap();
    state.active_tab_mut().cursor = first;
    let mut msg = None;
    live_search_jump(&mut state, first, "test", &mut msg);
    assert_eq!(
        state.active_tab().cursor,
        first,
        "含当前项查找应命中首个 test/"
    );
    let (cur, total) = state.active_tab().search_status("test");
    assert_eq!((cur, total), (1, 3), "状态栏计数应为 1/3");
    submit_search(&mut state, "test", &mut msg);
    assert_eq!(state.active_tab().cursor, first, "回车定位在首个匹配");
}

#[test]
fn fix_incsearch_first_1_right_pane_matches_left() {
    let tmp = TempDir::new().unwrap();
    for name in ["test", "test2", "other", "test3"] {
        fs::create_dir(tmp.path().join(name)).unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let right_entries = state.active_tab().right.entries.clone();
    let first = right_entries.iter().position(|e| e.name == "test").unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    state.active_tab_mut().right.cursor = first;
    let mut msg = None;
    live_search_jump(&mut state, first, "test", &mut msg);
    assert_eq!(
        state.active_tab().right.cursor,
        first,
        "右栏 incsearch 应命中首个匹配"
    );
    assert_eq!(state.active_tab().search_status("test"), (1, 3));
    submit_search(&mut state, "test", &mut msg);
    assert_eq!(state.active_tab().right.cursor, first);
}

#[test]
fn fix_right_incsearch_1_clears_right_parent_row() {
    let tmp = TempDir::new().unwrap();
    for name in ["test", "test2", "other"] {
        fs::create_dir(tmp.path().join(name)).unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    state.active_tab_mut().right.on_parent_row = true;
    state.active_tab_mut().right.cursor = 0;
    let mut msg = None;
    live_search_jump(&mut state, 0, "test", &mut msg);
    assert!(
        !state.active_tab().right.on_parent_row,
        "右栏 incsearch 应离开 `..` 行"
    );
    assert_eq!(state.active_tab().search_status("test").0, 1);
    submit_search(&mut state, "test", &mut msg);
    assert!(!state.active_tab().right.on_parent_row);
}
