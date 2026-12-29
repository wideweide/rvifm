use super::*;

#[test]
fn m751_slash_and_clear_query() {
    let entry = crate::frecency::ScoredEntry {
        path: "alpha.txt".to_owned(),
        topic: "file".to_owned(),
        keyword: String::new(),
        score: 1.0,
        grade: crate::frecency::Grade::None,
        last_visit: 0,
    };
    let mut state = frec_state_with(vec![entry], "alpha");
    let mut input = crate::app::InputState::default();
    press(
        &mut state,
        &mut input,
        KeyCode::Char('/'),
        KeyModifiers::NONE,
    );
    let pane = state.active_tab().pane_frecency.as_ref().unwrap();
    assert!(!pane.normal, "/ 应进入搜索态");
    assert_eq!(pane.query, "alpha", "/ 不应改写已有 query");
    // c 只在 NORMAL 生效，先按 Esc 返回 NORMAL（保留 query）。
    press(&mut state, &mut input, KeyCode::Esc, KeyModifiers::NONE);
    press(
        &mut state,
        &mut input,
        KeyCode::Char('c'),
        KeyModifiers::NONE,
    );
    let pane = state.active_tab().pane_frecency.as_ref().unwrap();
    assert!(pane.query.is_empty(), "c 应清空 query");
}

#[test]
fn m753_visual_multi_delete_and_restore() {
    let mk = |name: &str| crate::frecency::ScoredEntry {
        path: name.to_owned(),
        topic: "file".to_owned(),
        keyword: String::new(),
        score: 1.0,
        grade: crate::frecency::Grade::None,
        last_visit: 0,
    };
    let mut state = frec_state_with(vec![mk("a.txt"), mk("b.txt"), mk("c.txt")], "");
    let mut input = crate::app::InputState::default();
    press(
        &mut state,
        &mut input,
        KeyCode::Char('v'),
        KeyModifiers::NONE,
    );
    press(
        &mut state,
        &mut input,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
    );
    press(
        &mut state,
        &mut input,
        KeyCode::Char('d'),
        KeyModifiers::NONE,
    );
    // M107-5：弹出确认后按 y 执行删除。
    press(
        &mut state,
        &mut input,
        KeyCode::Char('y'),
        KeyModifiers::NONE,
    );
    let pane = state.active_tab().pane_frecency.as_ref().unwrap();
    assert_eq!(pane.entries.len(), 1, "v 范围 dd 应删除两项");
    press(
        &mut state,
        &mut input,
        KeyCode::Char('u'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .entries
            .len(),
        3,
        "u 应批量恢复"
    );
}

#[test]
fn m674_sandbox_visits_are_not_recorded() {
    // M67-4：沙箱内的真实练习不写 frecency 记账（撤销栈不受影响）。
    let mut state =
        AppState::new(Tab::from_physical(&std::env::temp_dir(), Config::default()).unwrap());
    let (left, _) = crate::tutor::ensure_sandbox().unwrap();
    state.active_tab_mut().location = Location::Physical(left);
    crate::app::exec::record_live_visit(&mut state, 0, 'L');
    assert!(state.live_recorded.is_empty());
}

#[test]
fn m534_frecency_r_removes_record_not_file() {
    // M53-4：r 删除当前条目的 frecency 记录（非文件），u 可恢复。
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("a.txt");
    fs::write(&file, "A").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().pane_frecency = Some(crate::tab::FrecencyPane {
        sort_mode: crate::tab::FrecencySortMode::Frecency,
        entries: vec![crate::frecency::ScoredEntry {
            path: file.to_string_lossy().into_owned(),
            topic: "file".to_owned(),
            keyword: String::new(),
            score: 1.0,
            grade: crate::frecency::Grade::None,
            last_visit: 0,
        }],
        query: String::new(),
        cursor: 0,
        normal: true,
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
    });
    // M59-9：r 仅清 keyword/mark（保留条目与分数），y 二次确认，u 连 keyword 恢复。
    state
        .active_tab_mut()
        .pane_frecency
        .as_mut()
        .unwrap()
        .entries[0]
        .keyword = "k".to_owned();
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('r'),
        KeyModifiers::NONE,
    );
    assert!(
        state
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .pending_confirm
            .is_some(),
        "r 应弹出确认（M107-5）"
    );
    assert_eq!(
        state
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .entries
            .len(),
        1,
        "确认前条目不消失"
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('y'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state.active_tab().pane_frecency.as_ref().unwrap().entries[0].keyword,
        "",
        "仅清 keyword"
    );
    assert!(file.exists(), "原文件不受影响");
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('u'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state.active_tab().pane_frecency.as_ref().unwrap().entries[0].keyword,
        "k",
        "u 恢复原 keyword"
    );
}

#[test]
fn m4912_frecency_title_filter_and_search_esc_keeps_query() {
    // M49-12/14：标题含 SEARCH + [filter]；Esc 返回 NORMAL 但保留过滤。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("alpha.txt"), "A").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().pane_frecency = Some(crate::tab::FrecencyPane {
        sort_mode: crate::tab::FrecencySortMode::Frecency,
        entries: vec![crate::frecency::ScoredEntry {
            path: tmp.path().join("alpha.txt").to_string_lossy().into_owned(),
            topic: "file".to_owned(),
            keyword: String::new(),
            score: 1.0,
            grade: crate::frecency::Grade::None,
            last_visit: 0,
        }],
        query: "alpha".to_owned(),
        cursor: 0,
        normal: false,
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
    });
    let backend = ratatui::backend::TestBackend::new(100, 12);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let top: String = (0..100).map(|x| buf[(x, 1)].symbol().to_owned()).collect();
    assert!(!top.contains("SEARCH"), "搜索态不显示标题: {top}");
    assert!(!top.contains("filter"), "搜索态不显示 [filter]: {top}");
    let mut all = String::new();
    for y in 0..12u16 {
        for x in 0..100u16 {
            all.push_str(buf[(x, y)].symbol());
        }
    }
    assert!(all.contains("/alpha"), "输入框回显 query: {all}");

    let mut input = crate::app::InputState::default();
    press(&mut state, &mut input, KeyCode::Esc, KeyModifiers::NONE);
    let pane = state.active_tab().pane_frecency.as_ref().unwrap();
    assert!(pane.normal, "Esc 回 NORMAL");
    assert_eq!(pane.query, "alpha", "Esc 保留过滤");
}

#[test]
fn visual_toggle_has_no_bottom_hint() {
    // FIX-A4-1：frecency 进/出 Visual 不再写「已开启/已取消」提示；
    // 模式由状态栏 VISUAL badge 表达，visual 状态本身仍正确切换。
    let (_tmp, mut state) = make_state(1);
    state.active_tab_mut().pane_frecency = Some(frecency_pane_fixture(true, false));
    let mut input = InputState::default();
    let mut msg = Some("prior".to_owned());
    let _ = crate::app::keys::frec_pane_key(
        &mut state,
        &mut input,
        &mut msg,
        KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE),
        20,
    );
    assert!(msg.is_none(), "进入 Visual 不应有底部提示: {msg:?}");
    assert!(
        state
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .visual
            .is_some(),
        "visual 状态仍应开启"
    );

    let mut msg = Some("prior".to_owned());
    let _ = crate::app::keys::frec_pane_key(
        &mut state,
        &mut input,
        &mut msg,
        KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE),
        20,
    );
    assert!(msg.is_none(), "退出 Visual 不应有「已取消」提示: {msg:?}");
    assert!(
        state
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .visual
            .is_none(),
        "visual 状态仍应关闭"
    );
}

#[test]
fn visual_t_commits_selection_and_exits() {
    // FIX-A4-4：Visual 下 t 提交选区为标记并退出 Visual（LIST-CONTRACT §4.1），
    // 不再落到 Normal 分支显示「按 / 进入搜索」。
    let (_tmp, mut state) = make_state(1);
    let mut pane = frecency_pane_fixture(true, false);
    pane.entries = (0..3)
        .map(|i| crate::frecency::ScoredEntry {
            path: format!("/tmp/f{i}"),
            topic: "file".to_owned(),
            keyword: String::new(),
            score: 1.0,
            grade: crate::frecency::Grade::None,
            last_visit: 0,
        })
        .collect();
    pane.cursor = 2;
    pane.visual = Some(0);
    state.active_tab_mut().pane_frecency = Some(pane);

    let mut input = InputState::default();
    let mut msg = None;
    let _ = crate::app::keys::frec_pane_key(
        &mut state,
        &mut input,
        &mut msg,
        KeyEvent::new(KeyCode::Char('t'), KeyModifiers::NONE),
        20,
    );
    let pane = state.active_tab().pane_frecency.as_ref().unwrap();
    assert!(pane.visual.is_none(), "t 后应退出 Visual");
    assert_eq!(state.frecency_tags.len(), 3, "选区三项应提交为标记");
    assert!(
        msg.as_deref().is_some_and(|m| m.contains("已标记")),
        "状态栏应显示标记数: {msg:?}"
    );
    assert!(
        !msg.as_deref().is_some_and(|m| m.contains("NORMAL")),
        "不得再显示 Normal 模式提示: {msg:?}"
    );
}

#[test]
fn m4915_frecency_dd_delete_and_u_restore() {
    // M49-15：dd 删除记录（d 单键不再删除），u 恢复。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("alpha.txt"), "A").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().pane_frecency = Some(crate::tab::FrecencyPane {
        sort_mode: crate::tab::FrecencySortMode::Frecency,
        entries: vec![crate::frecency::ScoredEntry {
            path: tmp.path().join("alpha.txt").to_string_lossy().into_owned(),
            topic: "file".to_owned(),
            keyword: String::new(),
            score: 1.0,
            grade: crate::frecency::Grade::None,
            last_visit: 0,
        }],
        query: String::new(),
        cursor: 0,
        normal: true,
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
    });
    let mut input = crate::app::InputState::default();
    press(
        &mut state,
        &mut input,
        KeyCode::Char('d'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .entries
            .len(),
        1,
        "单键 d 不删"
    );
    press(
        &mut state,
        &mut input,
        KeyCode::Char('d'),
        KeyModifiers::NONE,
    );
    press(
        &mut state,
        &mut input,
        KeyCode::Char('y'),
        KeyModifiers::NONE,
    );
    let pane = state.active_tab().pane_frecency.as_ref().unwrap();
    assert!(pane.entries.is_empty(), "dd 删除记录");
    assert!(!pane.last_deleted_many.is_empty(), "记录可恢复项");
    press(
        &mut state,
        &mut input,
        KeyCode::Char('u'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .entries
            .len(),
        1,
        "u 恢复"
    );
}

#[test]
fn m34_5_frecency_pane_title_icons_and_query_echo() {
    // M34-5：标题固定文案；行 = devicons 图标 + 全路径（无 [目录]/[文件]
    // 文本标记；✦keyword 保留）；搜索态底部实时回显 query。
    // 路径用**短合成串**（frecency 记录允许不存在的历史路径，图标按尾斜杠
    // /扩展名推断）——Windows runner 临时目录名过长会截断列表行，导致
    // ✦keyword/文件名断言不稳定（v0.11.0 windows CI 首次失败根因，见 NOTES）。
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().pane_frecency = Some(crate::tab::FrecencyPane {
        sort_mode: crate::tab::FrecencySortMode::Frecency,
        entries: vec![
            crate::frecency::ScoredEntry {
                path: "p".to_owned(),
                topic: "dir".to_owned(),
                keyword: String::new(),
                score: 0.0,
                grade: crate::frecency::Grade::Substring,
                last_visit: 0,
            },
            crate::frecency::ScoredEntry {
                path: "p/main.rs".to_owned(),
                topic: "file".to_owned(),
                keyword: "rs".to_owned(),
                score: 0.0,
                grade: crate::frecency::Grade::NameContains,
                last_visit: 0,
            },
        ],
        query: "ma".to_owned(),
        cursor: 1,
        normal: false,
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
    });
    let backend = ratatui::backend::TestBackend::new(80, 12);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut s = String::new();
    for y in 0..12u16 {
        for x in 0..80u16 {
            s.push_str(buf[(x, y)].symbol());
        }
        s.push('\n');
    }
    // CJK 占 2 格、缓冲区按格插空格 → 去空白后断言（标题/回显为连续文案）。
    let compact: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(
        !compact.contains("Frecency-高频目录/文件搜索-SEARCH"),
        "搜索态不显示标题: {s}"
    );
    assert!(compact.contains("/ma"), "query 回显: {s}");
    assert!(compact.contains("✦rs"), "keyword 标记: {s}");
    assert!(compact.contains("main.rs"), "结果行路径: {s}");
    assert!(!compact.contains("[目录]"), "文本标记移除: {s}");
    assert!(!compact.contains("[文件]"), "文本标记移除: {s}");
}

#[test]
fn m475_frecency_pane_is_borderless_and_click_matches_list() {
    // M47-5：面板复用焦点栏几何（无边框），点击命中与渲染同源。
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().pane_frecency = Some(crate::tab::FrecencyPane {
        sort_mode: crate::tab::FrecencySortMode::Frecency,
        entries: vec![crate::frecency::ScoredEntry {
            path: "alpha".to_owned(),
            topic: "file".to_owned(),
            keyword: String::new(),
            score: 0.0,
            grade: crate::frecency::Grade::None,
            last_visit: 0,
        }],
        query: String::new(),
        cursor: 0,
        normal: true,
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
    });
    let area = ratatui::layout::Rect::new(0, 0, 80, 12);
    let backend = ratatui::backend::TestBackend::new(80, 12);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|f| crate::app::render::render_frecency_panes(f, &state))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    assert_ne!(buf[(0, 2)].symbol(), "│", "列表区首列不得是边框");
    assert_eq!(
        crate::app::render::frecency_click_index(area, crate::tab::Focus::Left, true, 0, 0, 2),
        Some(0),
        "首列点击应命中第一条"
    );
}

#[test]
fn fix7_2_frecency_o_dispatches_from_both_panes() {
    let _guard = STORE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(tmp.path(), Config::default()).unwrap();
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;

    let left = press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('o'),
        KeyModifiers::NONE,
    );
    assert!(matches!(left, Outcome::OpenFrecencyPane { .. }));
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    let right = press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('o'),
        KeyModifiers::NONE,
    );
    assert!(matches!(right, Outcome::OpenFrecencyPane { .. }));
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Right);
    assert!(matches!(
        exec_command_impl(&mut state, "j"),
        Ok(ExecOutcome::OpenJump {
            kind: JumpKind::Dir,
            ..
        })
    ));
    assert!(matches!(
        exec_command_impl(&mut state, "J"),
        Ok(ExecOutcome::OpenJump {
            kind: JumpKind::File,
            ..
        })
    ));
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Right);
}

#[test]
fn replay_unified_uses_global_seq_for_all_topics() {
    // M8-12 统一视角：file 条目的 aging 跟随全局序号——dir 高频推进
    // 全局时钟会稀释 file 分数（与分型视角互补，o/:j/:J 双视角的基础）。
    let file_ev = |clock: u64| crate::frecency::EntryRecord {
        path: "/f/notes.txt".to_owned(),
        topic: "file".to_owned(),
        kind: crate::frecency::EntryKind::Open,
        ts: 1000,
        clock,
        keyword: String::new(),
    };
    let events = [(1u64, file_ev(1))];
    // 统一视角：全局序号推进到 100 → file 条目大幅衰减。
    let u = crate::frecency::replay_unified(&[], &events, 100);
    // 分型视角：file 时钟停在 2 → 衰减很小。
    let p = crate::frecency::replay(&[], &events, 2, 2, 0);
    let su = u.iter().find(|e| e.path == "/f/notes.txt").unwrap();
    let sp = p.iter().find(|e| e.path == "/f/notes.txt").unwrap();
    assert!(
        su.score < sp.score,
        "统一视角(dir 高频)衰减应大于分型视角: {} vs {}",
        su.score,
        sp.score
    );
}

#[test]
fn m23_1_multi_word_graded_match() {
    // ACCEPTANCE §22 M23-1：多词查询——全词命中（any-order 降档）与
    // 按序命中（保档）分级排序；keyword 精确命中最优先。
    // /w/proj/notes：词 proj+notes 按序出现（路径顺序一致）→ NameContains。
    // /f/notes/proj：词出现但乱序 → 降为 Substring。
    let entries = vec![
        scored("/w/proj/notes", "dir", 5.0),
        scored("/f/notes/proj", "dir", 9.0),
        scored("/other/readme", "file", 1.0),
    ];
    let out = filter_jump(&entries, "proj notes");
    assert_eq!(out.len(), 2, "全词命中的条目保留");
    // 按序命中档位高 → 排前（分数低但档位高）。
    assert_eq!(out[0].path, "/w/proj/notes", "ordered 命中档位更高");
    assert!(
        out[0].grade.rank() > out[1].grade.rank(),
        "乱序命中降为 Substring"
    );
    // 单词退化：等价 grade_for。
    let single = filter_jump(&entries, "readme");
    assert_eq!(single.len(), 1);
    assert_eq!(single[0].path, "/other/readme");
}

#[test]
fn m38_4_frecency_command_gates() {
    // M38-4：`:frecency` 命令门控（无参/未知子命令/purge 无 confirm/
    // prune 缺日期与坏日期）——只测错误分支，不触真实 frecency 库
    // （核心链路见 frecency::tests::m38_4_stats_export_purge_prune_roundtrip）。
    let (_tmp, mut state) = make_state(1);
    let r = exec_command_impl(&mut state, "frecency");
    assert!(r.is_err() && r.unwrap_err().contains("需子命令"));
    let r = exec_command_impl(&mut state, "frecency 未知");
    assert!(r.is_err() && r.unwrap_err().contains("未知子命令"));
    let r = exec_command_impl(&mut state, "frecency purge");
    assert!(
        r.is_err() && r.unwrap_err().contains("purge confirm"),
        "无 confirm 拒绝执行"
    );
    let r = exec_command_impl(&mut state, "frecency prune");
    assert!(r.is_err() && r.unwrap_err().contains("--before"));
    let r = exec_command_impl(&mut state, "frecency prune --before 2026-13-01");
    assert!(r.is_err() && r.unwrap_err().contains("日期非法"));
    let r = exec_command_impl(&mut state, "frecency export");
    assert!(r.is_err() && r.unwrap_err().contains("缺少输出文件路径"));
}

#[test]
fn fix8_frecency_query_highlights_all_matching_terms() {
    let spans = crate::app::render::highlight_query_spans("/home/rvifm/src/main.rs", "rvifm main");
    let rendered = spans
        .iter()
        .map(|span| span.content.as_ref())
        .collect::<String>();
    assert_eq!(rendered, "/home/rvifm/src/main.rs");
    let highlighted = spans
        .iter()
        .filter(|span| span.style.bg == Some(ratatui::style::Color::LightYellow))
        .map(|span| span.content.as_ref())
        .collect::<String>();
    assert_eq!(highlighted, "rvifmmain");
}

#[test]
fn fix8_mouse_click_in_frecency_pane_jumps_focused_right_pane() {
    // M49-3：此例验证旧动态对侧布局（焦点右 → 搜索区在右），显式关固定右侧。
    let tmp = TempDir::new().unwrap();
    let target = tmp.path().join("target");
    fs::create_dir(&target).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.config.preview.fixed_side = false;
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    state.active_tab_mut().pane_frecency = Some(crate::tab::FrecencyPane {
        sort_mode: crate::tab::FrecencySortMode::Frecency,
        entries: vec![crate::frecency::ScoredEntry {
            path: target.to_string_lossy().into_owned(),
            topic: "dir".to_owned(),
            keyword: String::new(),
            score: 1.0,
            grade: crate::frecency::Grade::Substring,
            last_visit: 0,
        }],
        query: String::new(),
        cursor: 0,
        normal: false,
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
    });
    let area = ratatui::layout::Rect::new(0, 0, 100, 30);
    let [_, _, right, _] = pane_layout(area, crate::config::LayoutMode::Dual, false);
    let inner = ratatui::widgets::Block::bordered().inner(right);
    let click = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: inner.x,
        row: inner.y,
        modifiers: KeyModifiers::NONE,
    };
    let mut msg = None;
    handle_mouse(&mut state, &InputMode::Normal, &click, &mut msg, area);
    assert!(state.active_tab().pane_frecency.is_none());
    assert_eq!(state.active_tab().right.location.base_dir(), target);
}

#[test]
fn fix8_frecency_click_targets_focused_pane_list() {
    let area = ratatui::layout::Rect::new(0, 0, 100, 30);
    let [_, _, right, _] =
        crate::app::render::pane_layout(area, crate::config::LayoutMode::Dual, false);
    let inner = ratatui::widgets::Block::bordered().inner(right);
    assert_eq!(
        crate::app::render::frecency_click_index(
            area,
            crate::tab::Focus::Right,
            false,
            0,
            inner.x + 1,
            inner.y + 1,
        ),
        Some(1)
    );
    assert_eq!(
        crate::app::render::frecency_click_index(area, crate::tab::Focus::Right, false, 0, 1, 1,),
        None
    );
}

#[test]
fn m23_10_y_copy_sequences_and_editor_outcome() {
    // ACCEPTANCE §22 M23-10：yn/yf/yc 单选与多选；e 产出 EditFile（目录拒绝）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("alpha.txt"), "content-a").unwrap();
    fs::write(tmp.path().join("beta.md"), "content-b").unwrap();
    fs::create_dir(tmp.path().join("sub")).unwrap();
    fs::write(tmp.path().join("sub/inner.txt"), "inner").unwrap();
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap.clone());
    let mut msg = None;
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());

    // yn：单选复制光标条目名（定位到 alpha.txt——dirs-first 排序 sub 在 0）。
    state.active_tab_mut().cursor = 1;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('y'),
        KeyModifiers::NONE,
    );
    let o = press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('n'),
        KeyModifiers::NONE,
    );
    let _ = o;
    assert!(
        msg.as_deref().unwrap().contains("copied") && msg.as_deref().unwrap().contains("alpha"),
        "yn copied 反馈: {msg:?}"
    );

    // yf：复制全路径（含 base 前缀）。
    msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('y'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('f'),
        KeyModifiers::NONE,
    );
    assert!(
        msg.as_deref()
            .unwrap()
            .contains(&tmp.path().to_string_lossy().replace('\\', "/")),
        "yf 复制全路径: {msg:?}"
    );

    // YANK-ALIGN：yc = 复制文件对象（text/uri-list），不是文件内容。
    msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('y'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('c'),
        KeyModifiers::NONE,
    );
    assert!(
        msg.as_deref().unwrap().contains("文件对象"),
        "yc copied: {msg:?}"
    );
    // 数字前缀：2yn 复制 2 个名称。
    msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('2'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('y'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('n'),
        KeyModifiers::NONE,
    );
    assert!(
        msg.as_deref().unwrap().contains("2 项"),
        "2yn count: {msg:?}"
    );

    // 多选（标记两个条目）→ yf 反馈 2 项。
    let _ = input; // 重置 seq
    let mut input2 = InputState::with_keymap(keymap.clone());
    state.active_tab_mut().cursor = 0;
    press_msg(
        &mut state,
        &mut input2,
        &mut msg,
        KeyCode::Char('t'),
        KeyModifiers::NONE,
    );
    state.active_tab_mut().cursor = 1;
    press_msg(
        &mut state,
        &mut input2,
        &mut msg,
        KeyCode::Char('t'),
        KeyModifiers::NONE,
    );
    msg = None;
    press_msg(
        &mut state,
        &mut input2,
        &mut msg,
        KeyCode::Char('y'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input2,
        &mut msg,
        KeyCode::Char('f'),
        KeyModifiers::NONE,
    );
    assert!(msg.as_deref().unwrap().contains("2 项"), "多选 yf: {msg:?}");

    // e：目录 → 拒绝；文件 → EditFile outcome。
    state.active_tab_mut().cursor = 0; // sub（目录——dirs-first 排序在 0）
    let o = press_msg(
        &mut state,
        &mut input2,
        &mut msg,
        KeyCode::Char('e'),
        KeyModifiers::NONE,
    );
    let _ = o;
    assert!(msg.as_deref().unwrap().contains("目录不支持编辑"));
    state.active_tab_mut().cursor = 1; // alpha.txt（sub 在 0）
    let o = press_msg(
        &mut state,
        &mut input2,
        &mut msg,
        KeyCode::Char('e'),
        KeyModifiers::NONE,
    );
    assert!(
        matches!(o, Outcome::EditFile { .. }),
        "e 文件 → EditFile: {o:?}"
    );
}

#[test]
fn m862_frecency_d_batch_and_dd_current() {
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let entries: Vec<_> = (0..3)
        .map(|i| crate::frecency::ScoredEntry {
            path: format!("{}/f{i}.txt", tmp.path().display()),
            topic: "file".to_owned(),
            keyword: String::new(),
            score: 1.0,
            grade: crate::frecency::Grade::None,
            last_visit: 0,
        })
        .collect();
    state.active_tab_mut().pane_frecency = Some(crate::tab::FrecencyPane {
        sort_mode: crate::tab::FrecencySortMode::Frecency,
        entries,
        query: String::new(),
        cursor: 1,
        normal: true,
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
        visual: Some(0),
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
        KeyCode::Char('d'),
        KeyModifiers::NONE,
    );
    assert!(
        state
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .pending_confirm
            .is_some(),
        "v 多选后 d 应弹出确认: {msg:?}"
    );
    press(
        &mut state,
        &mut input,
        KeyCode::Char('y'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .entries
            .len(),
        1,
        "确认后批量删除: {msg:?}"
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('u'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .entries
            .len(),
        3,
        "u 应恢复批量删除的记录: {msg:?}"
    );
    // 无多选：dd 两键只删当前条目。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('d'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .entries
            .len(),
        3
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('d'),
        KeyModifiers::NONE,
    );
    press(
        &mut state,
        &mut input,
        KeyCode::Char('y'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .entries
            .len(),
        2,
        "dd 仅删当前条目: {msg:?}"
    );
}

fn fix18_frecency_fixture(n: usize, cursor: usize, visual: Option<usize>) -> AppState {
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let entries: Vec<_> = (0..n)
        .map(|i| crate::frecency::ScoredEntry {
            path: format!("/tmp/fix18_f{i}.txt"),
            topic: "file".to_owned(),
            keyword: String::new(),
            score: 1.0,
            grade: crate::frecency::Grade::None,
            last_visit: 0,
        })
        .collect();
    state.active_tab_mut().pane_frecency = Some(crate::tab::FrecencyPane {
        sort_mode: crate::tab::FrecencySortMode::Frecency,
        entries,
        query: String::new(),
        cursor,
        normal: true,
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
        visual,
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
    state
}

#[test]
fn fix18_v_message_says_single_d() {
    // FIX-18：多选后提示不得再写「dd 批量删除」——实际是单键 d（M86-2）。
    let mut state = fix18_frecency_fixture(2, 0, None);
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('v'),
        KeyModifiers::NONE,
    );
    // FIX-A4-1：Visual 底部提示已移除（STATUS-HINT 口径），模式由 VISUAL badge 表达。
    assert!(msg.is_none(), "v 不应再产生底部提示: {msg:?}");
    assert!(
        state
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .visual
            .is_some(),
        "visual 状态仍应开启"
    );
}

#[test]
fn fix18_g_pending_cleared_by_unrelated_key() {
    // FIX-18：g 后按不动光标的无关键（v/w/d/y 这类）必须清 pending——
    // 否则下次单 g 直接跳首条（preview_last_path 只在条目变化时才清，
    // 不动光标的键不触发）。用 v 复现：g→v→g 不得跳首条。
    let mut state = fix18_frecency_fixture(5, 2, None);
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('g'),
        KeyModifiers::NONE,
    );
    assert!(
        state
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .g_pending
            .is_some(),
        "单 g 应置 pending"
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('v'),
        KeyModifiers::NONE,
    );
    assert!(
        state
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .visual
            .is_some(),
        "v 应开启可视选择"
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('g'),
        KeyModifiers::NONE,
    );
    assert!(
        state
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .g_pending
            .is_some(),
        "第三次 g 应重新置 pending（而非残留旧 pending 直接跳首）"
    );
    assert_eq!(
        state.active_tab().pane_frecency.as_ref().unwrap().cursor,
        2,
        "g→v→g 不得跳首条（泄漏修复）"
    );
}

#[test]
fn fix18_gg_still_jumps_to_first() {
    // FIX-18 负向：gg 仍跳首条、G 仍跳末条（语义不回归）。
    let mut state = fix18_frecency_fixture(5, 3, None);
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('g'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('g'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state.active_tab().pane_frecency.as_ref().unwrap().cursor,
        0,
        "gg 应跳首条"
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('G'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state.active_tab().pane_frecency.as_ref().unwrap().cursor,
        4,
        "G 应跳末条"
    );
}

#[test]
fn fix18_u_restores_many_entries() {
    // FIX-18：u 批量恢复走 restore_entries（单次事务），12 条全部回列表。
    let mut state = fix18_frecency_fixture(12, 11, Some(0));
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('d'),
        KeyModifiers::NONE,
    );
    assert!(
        state
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .pending_confirm
            .is_some(),
        "多选后 d 应弹确认: {msg:?}"
    );
    press(
        &mut state,
        &mut input,
        KeyCode::Char('y'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .entries
            .len(),
        0,
        "确认后批量删除: {msg:?}"
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('u'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .entries
            .len(),
        12,
        "u 应整批恢复: {msg:?}"
    );
}

#[test]
fn m1053_first_row_score_is_visible() {
    use crate::frecency::{Grade, ScoredEntry};
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let entry = |name: &str, score: f64| ScoredEntry {
        path: tmp.path().join(name).to_string_lossy().into_owned(),
        topic: "file".to_owned(),
        keyword: String::new(),
        score,
        grade: Grade::None,
        last_visit: 0,
    };
    state.active_tab_mut().pane_frecency = Some(crate::tab::FrecencyPane {
        sort_mode: crate::tab::FrecencySortMode::Frecency,
        entries: vec![entry("a.txt", 12.5), entry("b.txt", 3.0)],
        query: String::new(),
        cursor: 0,
        normal: true,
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
    });
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 12)).unwrap();
    terminal
        .draw(|f| crate::app::render::render_frecency_panes(f, &state))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    for y in 1..4u16 {
        let row: String = (0..80u16)
            .map(|x| buf[(x, y)].symbol().to_owned())
            .collect();
        println!("row{y}: {row:?}");
    }
    // 首条（默认光标）得分在反显背景上须用可读前景色，而不是 DarkGray。
    let row2: String = (0..80u16)
        .map(|x| buf[(x, 2)].symbol().to_owned())
        .collect();
    let score_cell = row2.find("12.5").expect("首行得分文本应存在") as u16;
    assert_ne!(
        buf[(score_cell, 2)].fg,
        ratatui::style::Color::DarkGray,
        "选中行得分不得沿用反显后不可读的 DarkGray"
    );
}

#[test]
fn m1055_multi_delete_focus_follows_below_item() {
    use crate::frecency::{Grade, ScoredEntry};
    let tmp = TempDir::new().unwrap();
    let entry = |n: u32| ScoredEntry {
        path: tmp
            .path()
            .join(format!("f{n}.txt"))
            .to_string_lossy()
            .into_owned(),
        topic: "file".to_owned(),
        keyword: String::new(),
        score: (n as f64) + 1.0,
        grade: Grade::None,
        last_visit: 0,
    };
    let mut pane = crate::tab::FrecencyPane {
        sort_mode: crate::tab::FrecencySortMode::Frecency,
        entries: (0..4).map(entry).collect(),
        query: String::new(),
        cursor: 1,
        normal: true,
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
        visual: Some(1),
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
    let mut msg = None;
    crate::app::keys::frecency_delete_indices(&mut pane, vec![1, 2], &mut msg);
    assert_eq!(pane.entries.len(), 2);
    assert_eq!(pane.cursor, 1, "焦点应落在原被删区间下方条目（上移后位置）");
    assert!(
        pane.entries[pane.cursor].path.ends_with("f3.txt"),
        "{:?}",
        pane.entries[pane.cursor].path
    );
}

#[test]
fn m1056_opener_rule_match_records_file_access() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("note.txt"), "hello").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().cursor = 0;
    let mut msg = None;
    open_selected(&mut state, &mut msg);
    // 默认 [opener] edit_text = vim %s 命中规则（Ok(Some) 分支），仍须记录。
    assert!(
        state.pending_external.is_some() || msg.is_some(),
        "应走 opener 规则分支: {msg:?}"
    );
    let recorded = state
        .live_recorded
        .keys()
        .any(|(t, k, p)| *t == state.active && *k == 'F' && p.contains("note.txt"));
    assert!(
        recorded,
        "命中 opener 规则打开文件后 o 应检索得到: {:?}",
        state.live_recorded
    );
}

#[test]
fn m1075_delete_and_bookmark_use_same_popup_confirm() {
    use crate::tab::{FrecencyConfirm, FrecencyConfirmAction};
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let make = |confirm: FrecencyConfirm| crate::tab::FrecencyPane {
        sort_mode: crate::tab::FrecencySortMode::Frecency,
        entries: Vec::new(),
        query: String::new(),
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
        pending_confirm: Some(confirm),

        z_pending: false,
        preview_zoom: false,
        preview_metadata_only: false,
        g_pending: None,
        preview_visual: None,
        preview_y_pending: false,
        preview_last_path: None,
        preview_debounce_since: None,
    };
    for (title, action) in [
        (
            "删除记录".to_owned(),
            FrecencyConfirmAction::Delete(vec![("file".to_owned(), "/tmp/a".to_owned())]),
        ),
        (
            "移除书签 k".to_owned(),
            FrecencyConfirmAction::RemoveBookmark(
                "file".to_owned(),
                "/tmp/a".to_owned(),
                "k".to_owned(),
            ),
        ),
    ] {
        state.active_tab_mut().pane_frecency = Some(make(FrecencyConfirm {
            title,
            lines: vec!["/tmp/a".to_owned()],
            action,
            cursor: 0,
            scroll: 0,
        }));
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 20)).unwrap();
        terminal
            .draw(|f| render(f, &state, &InputMode::Normal, None))
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        let text: String = (0..20u16)
            .flat_map(|y| {
                (0..80u16)
                    .map(|x| buf[(x, y)].symbol().to_owned())
                    .collect::<Vec<_>>()
            })
            .collect();
        assert!(
            text.replace(' ', "").contains("y确认") && text.replace(' ', "").contains("j/k浏览"),
            "同风格确认弹窗: {text}"
        );
        assert!(text.contains("/tmp/a"), "确认项可见: {text}");
    }
}

#[test]
fn m1112_selected_score_not_black_under_reverse() {
    use crate::frecency::{Grade, ScoredEntry};
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().pane_frecency = Some(crate::tab::FrecencyPane {
        sort_mode: crate::tab::FrecencySortMode::Frecency,
        entries: vec![ScoredEntry {
            path: tmp.path().join("a.txt").to_string_lossy().into_owned(),
            topic: "file".to_owned(),
            keyword: String::new(),
            score: 42.5,
            grade: Grade::None,
            last_visit: 0,
        }],
        query: String::new(),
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
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 12)).unwrap();
    terminal
        .draw(|f| crate::app::render::render_frecency_panes(f, &state))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let row: String = (0..80u16)
        .map(|x| buf[(x, 2)].symbol().to_owned())
        .collect();
    let cell = row.find("42.5").expect("得分应可见") as u16;
    assert_ne!(
        buf[(cell, 2)].fg,
        Color::Black,
        "选中行得分不得设黑前景（REVERSED 后会成黑块）"
    );
}

#[test]
fn sl3seg_live_find_and_frecency_overlays_keep_three_segments() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "payload").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let badge_bg = crate::app::render::statusline_badge_style().bg.unwrap();
    let status_of_live = |state: &AppState, normal: bool, focus_viewer: bool| -> (String, bool) {
        let backend = ratatui::backend::TestBackend::new(160, 24);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal
            .draw(|f| {
                render(
                    f,
                    state,
                    &InputMode::LiveFind {
                        normal,
                        focus_viewer,
                    },
                    None,
                )
            })
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        let text: String = (0..160u16)
            .map(|x| buf[(x, 23)].symbol().to_owned())
            .collect();
        let has_badge_bg = (0..160u16).any(|x| buf[(x, 23)].bg == badge_bg);
        (text, has_badge_bg)
    };

    let mut lf = crate::state::LiveFindState::new_find(tmp.path().to_path_buf(), false);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while lf.scanning && std::time::Instant::now() < deadline {
        lf.drain(64);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(!lf.scanning);
    state.live_find = Some(lf);
    for (normal, focus_viewer, expected) in [
        (false, false, "FINDSEARCH"),
        (true, false, "FINDNORMAL"),
        (true, true, "FINDVIEW"),
    ] {
        let (text, has_bg) = status_of_live(&state, normal, focus_viewer);
        let compact = text.replace(' ', "");
        assert!(compact.contains(expected), "{expected}: {text}");
        assert!(compact.contains("1/1"), "{expected} 缺右段: {text}");
        assert!(has_bg, "{expected} 缺 badge 背景: {text}");
    }

    let grep = crate::state::LiveFindState::new_grep(
        tmp.path().to_path_buf(),
        "payload".to_owned(),
        false,
    )
    .unwrap();
    state.live_find = Some(grep);
    let (text, has_bg) = status_of_live(&state, false, false);
    let compact = text.replace(' ', "");
    assert!(compact.contains("GREPSEARCH"), "{text}");
    assert!(has_bg);

    state.active_tab_mut().pane_frecency = Some(frecency_pane_fixture(false, false));
    let backend = ratatui::backend::TestBackend::new(160, 24);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|f| crate::app::render::render_frecency_panes(f, &state))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let text: String = (0..160u16)
        .map(|x| buf[(x, 23)].symbol().to_owned())
        .collect();
    let compact = text.replace(' ', "");
    assert!(
        compact.contains("FRECENCYSEARCH"),
        "frecency 覆盖层 badge: {text}"
    );
    // 右段 N/M 走 frecency 列表三态（fixture 无条目 → 0/0）。
    assert!(compact.contains("0/0"), "frecency 覆盖层缺右段: {text}");
    assert!(
        (0..160u16).any(|x| buf[(x, 23)].bg == badge_bg),
        "frecency 覆盖层缺 badge 背景: {text}"
    );
}

// ── SEARCH-UX-6：frecency 面板 Normal 态的替换入口 ─────────────────────────

#[test]
fn search_ux6_frecency_normal_r_enters_replace() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "foo\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut pane = frecency_pane_fixture(true, false);
    pane.entries = vec![crate::frecency::ScoredEntry {
        path: tmp.path().join("a.txt").to_string_lossy().into_owned(),
        topic: "file".to_owned(),
        keyword: String::new(),
        score: 1.0,
        grade: crate::frecency::Grade::None,
        last_visit: 0,
    }];
    state.active_tab_mut().pane_frecency = Some(pane);
    let input = InputState::default();
    let mut msg = None;
    let out = crate::app::keys::replace_key_action(
        &mut state,
        &input,
        &mut msg,
        KeyEvent::new(KeyCode::Char('R'), KeyModifiers::NONE),
    );
    assert!(matches!(out, crate::app::keys::ReplaceKeyOutcome::Entered));
    let flow = state.replace.as_ref().expect("替换流程已建立");
    assert_eq!(flow.context, crate::replace::ReplaceContext::Frecency);
    assert_eq!(flow.stage, crate::app::replace::ReplaceStage::Pattern);

    // 预览焦点（S2）不触发替换键。
    state.replace = None;
    state
        .active_tab_mut()
        .pane_frecency
        .as_mut()
        .unwrap()
        .preview_focus = true;
    let mut input = InputState::default();
    let _ = crate::app::keys::frec_pane_key(
        &mut state,
        &mut input,
        &mut msg,
        KeyEvent::new(KeyCode::Char('R'), KeyModifiers::NONE),
        20,
    );
    assert!(state.replace.is_none(), "预览焦点下 R 不进入替换流程");
}

// ── CONTRACT-4：COMMAND-CONTRACT 差异修复回归 ──────────────────────────────

#[test]
fn recent_2_filter_orders_by_last_visit_in_recent_mode() {
    let entries = vec![
        crate::frecency::ScoredEntry {
            path: "/old-high".to_owned(),
            topic: "dir".to_owned(),
            keyword: String::new(),
            score: 100.0,
            grade: crate::frecency::Grade::None,
            last_visit: 100,
        },
        crate::frecency::ScoredEntry {
            path: "/new-low".to_owned(),
            topic: "dir".to_owned(),
            keyword: String::new(),
            score: 1.0,
            grade: crate::frecency::Grade::None,
            last_visit: 200,
        },
    ];
    let mut state = frec_state_with(entries, "");
    let paths = |state: &AppState| -> Vec<String> {
        let pane = state.active_tab().pane_frecency.as_ref().unwrap();
        crate::app::exec::filter_frecency_pane(pane)
            .iter()
            .map(|e| e.path.clone())
            .collect()
    };
    // 默认 Frecency：保持传入的评分顺序。
    assert_eq!(paths(&state), vec!["/old-high", "/new-low"]);
    // Recent：按 last_visit 倒序。
    state
        .active_tab_mut()
        .pane_frecency
        .as_mut()
        .unwrap()
        .sort_mode = crate::tab::FrecencySortMode::Recent;
    assert_eq!(paths(&state), vec!["/new-low", "/old-high"]);
}

#[test]
fn recent_2_recent_pane_helper_and_statusline_mapping() {
    let _guard = STORE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (_tmp, mut state) = make_state(1);
    // :recent 打开焦点 pane 面板并处于 Recent 模式。
    let pane = frecency_pane_for_jump(JumpKind::Recent, Vec::new());
    assert_eq!(pane.sort_mode, crate::tab::FrecencySortMode::Recent);
    let pane_f = frecency_pane_for_jump(JumpKind::Dir, Vec::new());
    assert_eq!(pane_f.sort_mode, crate::tab::FrecencySortMode::Frecency);

    let mut fixture = frecency_pane_fixture(true, false);
    fixture.sort_mode = crate::tab::FrecencySortMode::Recent;
    state.active_tab_mut().pane_frecency = Some(fixture);
    let name = |state: &AppState| crate::app::render::statusline_mode_name(state.active_tab());
    assert_eq!(name(&state), "RECENT NORMAL");
    state
        .active_tab_mut()
        .pane_frecency
        .as_mut()
        .unwrap()
        .normal = false;
    assert_eq!(name(&state), "RECENT SEARCH");
    state
        .active_tab_mut()
        .pane_frecency
        .as_mut()
        .unwrap()
        .visual = Some(0);
    assert_eq!(name(&state), "RECENT VISUAL");
    state
        .active_tab_mut()
        .pane_frecency
        .as_mut()
        .unwrap()
        .preview_focus = true;
    assert_eq!(name(&state), "RECENT VIEW");
}

#[test]
fn recent_2_m_toggles_in_normal_but_not_search() {
    let _guard = STORE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let entry = crate::frecency::ScoredEntry {
        path: "/b".to_owned(),
        topic: "dir".to_owned(),
        keyword: String::new(),
        score: 1.0,
        grade: crate::frecency::Grade::None,
        last_visit: 100,
    };
    let mut state = frec_state_with(vec![entry], "b");
    // 空 store 时切换仍会切换 sort_mode（不 panic）。
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('M'),
        KeyModifiers::NONE,
    );
    let pane = state.active_tab().pane_frecency.as_ref().unwrap();
    assert_eq!(
        pane.sort_mode,
        crate::tab::FrecencySortMode::Recent,
        "Normal 下 M 切换排序模式"
    );
    assert_eq!(pane.query, "b", "M 不改 query");
    // 再切回 Frecency。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('M'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state.active_tab().pane_frecency.as_ref().unwrap().sort_mode,
        crate::tab::FrecencySortMode::Frecency
    );

    // S1（Search）下 M 作为输入字符进入 query，不切换排序。
    state
        .active_tab_mut()
        .pane_frecency
        .as_mut()
        .unwrap()
        .normal = false;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('M'),
        KeyModifiers::NONE,
    );
    let pane = state.active_tab().pane_frecency.as_ref().unwrap();
    assert_eq!(pane.sort_mode, crate::tab::FrecencySortMode::Frecency);
    assert_eq!(pane.query, "bM", "Search 下 M 仍是输入字符");
}

#[test]
fn recent_3_toggle_preserves_cursor_path() {
    let _guard = STORE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = TempDir::new().unwrap();
    let db = tmp.path().join("frecency.redb");
    let pending = tmp.path().join("events.pending");
    let rec = |path: &str, ts: u64, clock: u64| crate::frecency::EntryRecord {
        path: path.to_owned(),
        topic: "dir".to_owned(),
        kind: crate::frecency::EntryKind::Navigate,
        ts,
        clock,
        keyword: String::new(),
    };
    crate::frecency::flush_visits_at(
        &db,
        &pending,
        &[rec("/a", 100, 1), rec("/b", 200, 2), rec("/a", 300, 3)],
    )
    .unwrap();
    let mut state = make_state(1).1;
    state.frecency_db_override = Some(db);
    let mut pane = frecency_pane_fixture(true, false);
    pane.query = "b".to_owned();
    pane.entries = vec![crate::frecency::ScoredEntry {
        path: "/b".to_owned(),
        topic: "dir".to_owned(),
        keyword: String::new(),
        score: 1.0,
        grade: crate::frecency::Grade::None,
        last_visit: 200,
    }];
    pane.cursor = 0;
    state.active_tab_mut().pane_frecency = Some(pane);
    let mut msg = None;
    crate::app::keys::frecency_toggle_sort(&mut state, &mut msg);
    let pane = state.active_tab().pane_frecency.as_ref().unwrap();
    assert_eq!(pane.sort_mode, crate::tab::FrecencySortMode::Recent);
    let visible = crate::app::exec::filter_frecency_pane(pane);
    assert_eq!(
        visible.get(pane.cursor).map(|e| e.path.as_str()),
        Some("/b"),
        "切换排序后光标仍指向同一路径条目"
    );
    crate::app::keys::frecency_toggle_sort(&mut state, &mut msg);
    let pane = state.active_tab().pane_frecency.as_ref().unwrap();
    assert_eq!(pane.sort_mode, crate::tab::FrecencySortMode::Frecency);
    let visible = crate::app::exec::filter_frecency_pane(pane);
    assert_eq!(
        visible.get(pane.cursor).map(|e| e.path.as_str()),
        Some("/b")
    );
}

#[test]
fn sa1_followup_1_frecency_e_keeps_panel_and_s_shell_dir() {
    let tmp = TempDir::new().unwrap();
    let sub = tmp.path().join("sub");
    let file = tmp.path().join("alpha.txt");
    fs::create_dir(&sub).unwrap();
    fs::write(&file, "a").unwrap();
    let entry = |p: &Path, topic: &str| crate::frecency::ScoredEntry {
        path: p.to_string_lossy().replace('\\', "/"),
        topic: topic.to_owned(),
        keyword: String::new(),
        score: 1.0,
        grade: crate::frecency::Grade::None,
        last_visit: 0,
    };
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().pane_frecency = Some(crate::tab::FrecencyPane {
        entries: vec![entry(&sub, "dir"), entry(&file, "file")],
        cursor: 1,
        ..frecency_pane_fixture(true, false)
    });
    let mut input = InputState::default();
    let mut msg = None;
    fn press(
        state: &mut AppState,
        input: &mut InputState,
        msg: &mut Option<String>,
        c: char,
    ) -> Outcome {
        crate::app::keys::frec_pane_key(
            state,
            input,
            msg,
            KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE),
            20,
        )
    }
    // e：EditFile 且保留 o 面板（新窗口优先，不关闭结果面板）。
    assert_eq!(
        press(&mut state, &mut input, &mut msg, 'e'),
        Outcome::EditFile { path: file.clone() }
    );
    assert!(
        state.active_tab().pane_frecency.is_some(),
        "e 不应关闭 o 面板"
    );
    // s：文件条目取父目录。
    assert_eq!(
        press(&mut state, &mut input, &mut msg, 's'),
        Outcome::EnterShellIn {
            dir: tmp.path().to_path_buf()
        }
    );
    // s：目录条目取自身。
    state
        .active_tab_mut()
        .pane_frecency
        .as_mut()
        .unwrap()
        .cursor = 0;
    assert_eq!(
        press(&mut state, &mut input, &mut msg, 's'),
        Outcome::EnterShellIn { dir: sub.clone() }
    );
    assert!(
        state.active_tab().pane_frecency.is_some(),
        "s 不应关闭 o 面板"
    );
}
