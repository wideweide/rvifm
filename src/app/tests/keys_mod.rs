use super::*;

#[test]
fn fix9_text_entry_modes_control_ime_transitions() {
    assert!(!ime_editable_mode(&InputMode::Normal));
    assert!(ime_editable_mode(&InputMode::Search {
        input: String::new(),
        origin: 0,
    }));
    assert!(ime_editable_mode(&InputMode::Command {
        input: String::new(),
        hist_pos: None,
        draft: String::new(),
        comp: None,
        ranked: Vec::new(),
        cmd_mark_pending: false,
    }));
    assert!(!ime_editable_mode(&InputMode::JumpSelect {
        input: String::new(),
        cursor: 0,
        entries: Vec::new(),
        kind: JumpKind::Unified,
        normal: true,
        g_pending: None,
    }));
}

#[test]
fn q_and_ctrl_c_quit() {
    assert!(is_quit_key(KeyEvent::new(
        KeyCode::Char('q'),
        KeyModifiers::NONE
    )));
    assert!(is_quit_key(KeyEvent::new(
        KeyCode::Char('c'),
        KeyModifiers::CONTROL
    )));
}

#[test]
fn other_keys_do_not_quit() {
    assert!(!is_quit_key(KeyEvent::new(
        KeyCode::Char('x'),
        KeyModifiers::NONE
    )));
    assert!(!is_quit_key(KeyEvent::new(
        KeyCode::Char('c'),
        KeyModifiers::NONE
    )));
    // Windows 会额外发送 Release 事件，必须忽略。
    let release = KeyEvent {
        kind: KeyEventKind::Release,
        ..KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE)
    };
    assert!(!is_quit_key(release));
}

#[test]
fn j_k_move_cursor() {
    let (_tmp, mut state) = make_state(3);
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('j'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(state.active_tab().cursor, 1);
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('k'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(state.active_tab().cursor, 0);
}

#[test]
fn gg_and_g_jump_top_and_bottom() {
    let (_tmp, mut state) = make_state(5);
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);

    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('G'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(state.active_tab().cursor, 4);

    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('g'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(input.seq, [Key::plain(KeyCode::Char('g'))]); // 等待第二键
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('g'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert!(input.seq.is_empty()); // 序列已清空
    assert_eq!(state.active_tab().cursor, 0);
}

#[test]
fn unknown_g_sequence_is_discarded() {
    let (_tmp, mut state) = make_state(3);
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    // `g` 后跟未知第二键：序列丢弃，不产生移动，也不退出。
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('g'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('x'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert!(input.seq.is_empty()); // 序列已清空
    assert_eq!(state.active_tab().cursor, 0);
    // 序列内的 `q` 被当作第二键丢弃，之后的 `q` 才退出。
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('g'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('q'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('q'),
            KeyModifiers::NONE
        ),
        Outcome::Quit
    );
}

#[test]
fn ctrl_u_d_half_page() {
    let (_tmp, mut state) = make_state(20);
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);

    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('d'),
            KeyModifiers::CONTROL
        ),
        Outcome::Continue
    );
    assert_eq!(state.active_tab().cursor, 4); // (10-1)/2 = 4
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('d'),
            KeyModifiers::CONTROL
        ),
        Outcome::Continue
    );
    assert_eq!(state.active_tab().cursor, 8);
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('u'),
            KeyModifiers::CONTROL
        ),
        Outcome::Continue
    );
    assert_eq!(state.active_tab().cursor, 4);
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('u'),
            KeyModifiers::CONTROL
        ),
        Outcome::Continue
    );
    assert_eq!(state.active_tab().cursor, 0);
    // 顶部继续 Ctrl-u：钳制不越界。
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('u'),
            KeyModifiers::CONTROL
        ),
        Outcome::Continue
    );
    assert_eq!(state.active_tab().cursor, 0);
}

#[test]
fn confirm_ctrl_mod_ctrl_letters_do_not_trigger_plain_actions() {
    // CONFIRM-CTRL-MOD：未显式绑定的 Ctrl+字母不得落入普通字母动作；
    // 内建 Ctrl-D/U/G/C 与显式 keymap 绑定保持有效。
    let tmp = TempDir::new().unwrap();
    for i in 0..20 {
        fs::write(tmp.path().join(format!("f{i:02}")), "").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;

    // Ctrl-O：不得打开 frecency pane（普通 o 才打开），给未绑定提示。
    let out = press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('o'),
        KeyModifiers::CONTROL,
    );
    assert_eq!(out, Outcome::Continue);
    assert!(
        state.active_tab().pane_frecency.is_none(),
        "Ctrl-O 不得打开 frecency"
    );
    assert!(
        msg.as_deref().unwrap_or_default().contains("未绑定"),
        "应提示未绑定: {msg:?}"
    );

    // Ctrl-W：不得切换 view。
    let view_before = state.active_tab().view_mode;
    assert_eq!(
        press_msg(
            &mut state,
            &mut input,
            &mut msg,
            KeyCode::Char('w'),
            KeyModifiers::CONTROL
        ),
        Outcome::Continue
    );
    assert_eq!(
        state.active_tab().view_mode,
        view_before,
        "Ctrl-W 不得切 view"
    );

    // Ctrl-S：不得返回 EnterShell（s 的普通动作）；Ctrl-V：不得进入 visual。
    assert_eq!(
        press_msg(
            &mut state,
            &mut input,
            &mut msg,
            KeyCode::Char('s'),
            KeyModifiers::CONTROL
        ),
        Outcome::Continue,
        "Ctrl-S 不得进入 shell"
    );
    assert_eq!(
        press_msg(
            &mut state,
            &mut input,
            &mut msg,
            KeyCode::Char('v'),
            KeyModifiers::CONTROL
        ),
        Outcome::Continue
    );
    assert!(
        state.active_tab().visual.is_none(),
        "Ctrl-V 不得进入 visual"
    );

    // 内建 Ctrl-D/U 半页仍有效（viewport_h=10 → half=4）。
    state.active_tab_mut().cursor = 0;
    assert_eq!(
        press_msg(
            &mut state,
            &mut input,
            &mut msg,
            KeyCode::Char('d'),
            KeyModifiers::CONTROL
        ),
        Outcome::Continue
    );
    assert_eq!(state.active_tab().cursor, 4, "Ctrl-D 半页下移");
    assert_eq!(
        press_msg(
            &mut state,
            &mut input,
            &mut msg,
            KeyCode::Char('u'),
            KeyModifiers::CONTROL
        ),
        Outcome::Continue
    );
    assert_eq!(state.active_tab().cursor, 0, "Ctrl-U 半页上移");

    // 内建 Ctrl-G 仍打开详情对话框。
    let out = press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('g'),
        KeyModifiers::CONTROL,
    );
    assert!(matches!(out, Outcome::FileInfo { .. }), "Ctrl-G 仍显示详情");

    // 显式 C-o → HistPrev 仍优先于守卫。
    let tmp2 = TempDir::new().unwrap();
    fs::create_dir(tmp2.path().join("sub")).unwrap();
    let mut state2 =
        AppState::new(Tab::from_physical(&tmp2.path().join("sub"), Config::default()).unwrap());
    let cfg = state2.config.clone();
    state2
        .active_tab_mut()
        .navigate_to(Location::Physical(tmp2.path().to_path_buf()), cfg)
        .unwrap();
    let prepend = vec![(
        vec![crate::keymap::Key::ctrl(KeyCode::Char('o'))],
        crate::keymap::Action::HistPrev,
    )];
    let mut input2 =
        InputState::with_keymap(crate::keymap::Keymap::with_layers(prepend, vec![], None));
    let mut msg2 = None;
    let _ = press_msg(
        &mut state2,
        &mut input2,
        &mut msg2,
        KeyCode::Char('o'),
        KeyModifiers::CONTROL,
    );
    assert_eq!(
        state2.active_tab().location,
        Location::Physical(tmp2.path().join("sub")),
        "显式 C-o 绑定仍回到 sub"
    );

    // Ctrl-I 在终端同码为 Tab：切焦点到右栏（设计行为）。
    let mut state3 = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut input3 = InputState::with_keymap(crate::keymap::Keymap::default_map());
    let mut msg3 = None;
    let _ = press_msg(
        &mut state3,
        &mut input3,
        &mut msg3,
        KeyCode::Tab,
        KeyModifiers::CONTROL,
    );
    assert_eq!(
        state3.active_tab().focus,
        crate::tab::Focus::Right,
        "Tab/Ctrl-I 切焦点"
    );
}

#[test]
fn gt_gt_and_counted_gt() {
    let mut state = AppState::new(tab_at("C:/a"));
    state.push_tab(tab_at("C:/b"));
    state.push_tab(tab_at("C:/c"));
    state.active = 0; // push_tab 会切到新 tab，这里归位到第一个
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);

    // gt 循环：a → b → c → a。
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('g'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('t'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(state.active, 1);
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('g'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('t'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(state.active, 2);
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('g'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('t'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(state.active, 0);

    // gT 反向循环：a → c。
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('g'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('T'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(state.active, 2);

    // `2gt` 跳到第 2 个 tab（1 起始）。
    for code in [KeyCode::Char('2'), KeyCode::Char('g'), KeyCode::Char('t')] {
        press(&mut state, &mut input, code, KeyModifiers::NONE);
    }
    assert_eq!(state.active, 1);
    assert_eq!(input.count, None);
}

#[test]
fn count_is_dropped_by_unrelated_keys() {
    let (_tmp, mut state) = make_state(10);
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    press(
        &mut state,
        &mut input,
        KeyCode::Char('3'),
        KeyModifiers::NONE,
    );
    assert_eq!(input.count, Some(3));
    press(
        &mut state,
        &mut input,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
    );
    assert_eq!(input.count, None); // 计数被动作键丢弃
    assert_eq!(state.active_tab().cursor, 3); // M24-5：3j 移动 3 行
}

#[test]
fn m489_ime_periodic_probe_respects_editable_modes() {
    // M48-9：仅 Normal 且到期的周期探测生效；文本输入模式不竞争。
    let now = std::time::Instant::now();
    assert!(ime_periodic_due(
        now + std::time::Duration::from_secs(2),
        now,
        false
    ));
    assert!(!ime_periodic_due(
        now,
        now + std::time::Duration::from_secs(1),
        false
    ));
    assert!(!ime_periodic_due(
        now + std::time::Duration::from_secs(2),
        now,
        true
    ));
}

#[test]
fn filterzdzf_toggle_stack_and_per_pane() {
    // FILTER-ZDZF：zd/zf 互斥 toggle，与 `=` 叠加（先类型后 glob），每 pane 独立。
    let tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join("d1")).unwrap();
    fs::write(tmp.path().join("f1.txt"), "").unwrap();
    fs::write(tmp.path().join("f2.md"), "").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    let seq = |code: KeyCode,
               state: &mut AppState,
               input: &mut crate::app::InputState,
               msg: &mut Option<String>| {
        press_msg(state, input, msg, KeyCode::Char('z'), KeyModifiers::NONE);
        press_msg(state, input, msg, code, KeyModifiers::NONE);
    };
    use crate::tab::TypeFilter;

    assert_eq!(state.active_tab().entries.len(), 3);
    seq(KeyCode::Char('d'), &mut state, &mut input, &mut msg);
    assert_eq!(state.active_tab().type_filter, TypeFilter::DirsOnly);
    assert!(state.active_tab().entries.iter().all(|e| e.is_dir));
    seq(KeyCode::Char('d'), &mut state, &mut input, &mut msg);
    assert_eq!(state.active_tab().type_filter, TypeFilter::All);
    assert_eq!(state.active_tab().entries.len(), 3);

    seq(KeyCode::Char('f'), &mut state, &mut input, &mut msg);
    assert_eq!(state.active_tab().type_filter, TypeFilter::FilesOnly);
    assert_eq!(state.active_tab().entries.len(), 2);
    seq(KeyCode::Char('d'), &mut state, &mut input, &mut msg);
    assert_eq!(
        state.active_tab().type_filter,
        TypeFilter::DirsOnly,
        "直接切换"
    );

    // 与 `=` 叠加：仅文件 + *.md → 只剩 f2.md。
    state.active_tab_mut().filter = Some("*.md".to_owned());
    let cfg = Config::default();
    let _ = state.active_tab_mut().refresh(cfg);
    seq(KeyCode::Char('f'), &mut state, &mut input, &mut msg);
    assert_eq!(state.active_tab().type_filter, TypeFilter::FilesOnly);
    assert_eq!(state.active_tab().entries.len(), 1);
    assert_eq!(state.active_tab().entries[0].name, "f2.md");

    // 每 pane 独立：左栏 FilesOnly，右栏仍 All；焦点切右按 zd 不影响左栏。
    assert_eq!(state.active_tab().right.type_filter, TypeFilter::All);
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    seq(KeyCode::Char('d'), &mut state, &mut input, &mut msg);
    assert_eq!(state.active_tab().right.type_filter, TypeFilter::DirsOnly);
    assert_eq!(state.active_tab().type_filter, TypeFilter::FilesOnly);
}

#[test]
fn filteresc_esc_clears_type_and_glob_filter() {
    // FILTER-ESC：Esc 一并清除类型过滤与 `=` 过滤，回到全部。
    let tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join("d1")).unwrap();
    fs::write(tmp.path().join("f1.txt"), "").unwrap();
    fs::write(tmp.path().join("f2.md"), "").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    // 仅类型过滤：zd → Esc → 全部。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('z'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('d'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state.active_tab().type_filter,
        crate::tab::TypeFilter::DirsOnly
    );
    assert_eq!(state.active_tab().entries.len(), 1);
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Esc,
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().type_filter, crate::tab::TypeFilter::All);
    assert_eq!(state.active_tab().entries.len(), 3);

    // 类型 + `=` 叠加：zd → `=*.md` → Esc → 全部。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('z'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('d'),
        KeyModifiers::NONE,
    );
    state.active_tab_mut().filter = Some("*.md".to_owned());
    let cfg = Config::default();
    let _ = state.active_tab_mut().refresh(cfg);
    assert_eq!(state.active_tab().entries.len(), 0, "仅目录 + *.md = 空");
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Esc,
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().type_filter, crate::tab::TypeFilter::All);
    assert!(state.active_tab().filter.is_none());
    assert_eq!(
        state.active_tab().entries.len(),
        3,
        "Esc 一并清除，回到全部"
    );
}

#[test]
fn filterzdzf_reset_restore_includes_type_filter() {
    let tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join("d1")).unwrap();
    fs::write(tmp.path().join("f1.txt"), "").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    let seq = |code: KeyCode,
               state: &mut AppState,
               input: &mut crate::app::InputState,
               msg: &mut Option<String>| {
        press_msg(state, input, msg, KeyCode::Char('z'), KeyModifiers::NONE);
        press_msg(state, input, msg, code, KeyModifiers::NONE);
    };
    seq(KeyCode::Char('d'), &mut state, &mut input, &mut msg);
    state.active_tab_mut().filter = Some("*.txt".to_owned());
    seq(KeyCode::Char('R'), &mut state, &mut input, &mut msg);
    assert_eq!(
        state.active_tab().type_filter,
        crate::tab::TypeFilter::All,
        "zR 一并清除类型过滤"
    );
    assert!(state.active_tab().filter.is_none());
    assert_eq!(state.active_tab().entries.len(), 2);
    seq(KeyCode::Char('M'), &mut state, &mut input, &mut msg);
    assert_eq!(
        state.active_tab().type_filter,
        crate::tab::TypeFilter::DirsOnly,
        "zM 一并恢复类型过滤"
    );
    assert_eq!(state.active_tab().filter.as_deref(), Some("*.txt"));
    assert_eq!(state.active_tab().entries.len(), 0, "仅目录 + *.txt = 空");
}

#[test]
fn zkey4_viewport_positioning_keeps_cursor() {
    // ZKEY-4：zt/zz/zb 只改视口、不改光标索引，尊重 scrolloff。
    let tmp = TempDir::new().unwrap();
    for i in 0..100 {
        fs::write(tmp.path().join(format!("f{i:03}")), "").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.config.ui.scrolloff = 2;
    state.active_tab_mut().cursor = 50;
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    let seq = |code: KeyCode,
               state: &mut AppState,
               input: &mut crate::app::InputState,
               msg: &mut Option<String>| {
        press_msg(state, input, msg, KeyCode::Char('z'), KeyModifiers::NONE);
        press_msg(state, input, msg, code, KeyModifiers::NONE);
    };
    seq(KeyCode::Char('t'), &mut state, &mut input, &mut msg);
    assert_eq!(state.active_tab().scroll, 48, "zt 顶部留 scrolloff");
    assert_eq!(state.active_tab().cursor, 50);
    seq(KeyCode::Char('z'), &mut state, &mut input, &mut msg);
    assert_eq!(state.active_tab().scroll, 45, "zz 中央");
    assert_eq!(state.active_tab().cursor, 50);
    seq(KeyCode::Char('b'), &mut state, &mut input, &mut msg);
    assert_eq!(state.active_tab().scroll, 43, "zb 底部留 scrolloff");
    assert_eq!(state.active_tab().cursor, 50);
}

#[test]
fn zkey3_filter_snapshot_reset_restore_clear() {
    // ZKEY-3：zR 临时全显 + 快照，zM 恢复，zO 清焦点栏过滤器。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "").unwrap();
    fs::write(tmp.path().join("b.md"), "").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().filter = Some("*.txt".to_owned());
    state.active_tab_mut().right.filter = Some("*.md".to_owned());
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    // zM 无快照
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('z'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('M'),
        KeyModifiers::NONE,
    );
    assert_eq!(msg.as_deref(), Some("无保存的过滤器状态"));
    // zR
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('z'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('R'),
        KeyModifiers::NONE,
    );
    assert!(state.config.show_hidden);
    assert!(state.active_tab().filter.is_none());
    assert!(state.active_tab().right.filter.is_none());
    let snap = state.filter_snapshot.clone().unwrap();
    assert_eq!(snap.left[0].as_deref(), Some("*.txt"));
    // zM 恢复
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('z'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('M'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().filter.as_deref(), Some("*.txt"));
    assert_eq!(state.active_tab().right.filter.as_deref(), Some("*.md"));
    // zO 清焦点栏（左）过滤，隐藏开关不变
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('z'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('O'),
        KeyModifiers::NONE,
    );
    assert!(state.active_tab().filter.is_none());
    assert_eq!(state.active_tab().right.filter.as_deref(), Some("*.md"));
}

#[test]
fn zkey2_hidden_file_toggle_actions() {
    // ZKEY-2：za 切换 / zo 显示 / zm 隐藏，与 show_hidden 同源。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join(".hidden"), "h").unwrap();
    fs::write(tmp.path().join("visible"), "v").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    // za → 显示隐藏文件
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('z'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('a'),
        KeyModifiers::NONE,
    );
    assert!(state.config.show_hidden);
    assert!(
        state
            .active_tab()
            .entries
            .iter()
            .any(|i| i.name == ".hidden")
    );
    assert_eq!(msg.as_deref(), Some("hidden: on"));
    // zm → 隐藏
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('z'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('m'),
        KeyModifiers::NONE,
    );
    assert!(!state.config.show_hidden);
    assert!(
        state
            .active_tab()
            .entries
            .iter()
            .all(|i| i.name != ".hidden")
    );
    assert_eq!(msg.as_deref(), Some("hidden: off"));
    // zo → 显示；再 zo 无变化
    for _ in 0..2 {
        press_msg(
            &mut state,
            &mut input,
            &mut msg,
            KeyCode::Char('z'),
            KeyModifiers::NONE,
        );
        press_msg(
            &mut state,
            &mut input,
            &mut msg,
            KeyCode::Char('o'),
            KeyModifiers::NONE,
        );
    }
    assert!(state.config.show_hidden);
    assert_eq!(msg.as_deref(), Some("hidden: on"));
}

#[test]
fn m41_2_arrow_keys_match_jkhl_both_panes() {
    // M41-2：方向键与 k/j/l/h 等价——左 pane（计数/进入/返回定位）与
    // 右 pane（焦点 pane 内导航/进入/返回）。
    let tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join("sub")).unwrap();
    for n in ["a.txt", "b.txt", "c.txt"] {
        fs::write(tmp.path().join(n), "x").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut input = InputState::default();
    // 左 pane：↓ = j、↑ = k。
    assert_eq!(
        press(&mut state, &mut input, KeyCode::Down, KeyModifiers::NONE),
        Outcome::Continue
    );
    assert_eq!(state.active_tab().cursor, 1, "↓ 下移一条");
    assert_eq!(
        press(&mut state, &mut input, KeyCode::Up, KeyModifiers::NONE),
        Outcome::Continue
    );
    assert_eq!(state.active_tab().cursor, 0, "↑ 上移一条");
    // 计数前缀：3↓ = 3j。
    press(
        &mut state,
        &mut input,
        KeyCode::Char('3'),
        KeyModifiers::NONE,
    );
    press(&mut state, &mut input, KeyCode::Down, KeyModifiers::NONE);
    assert_eq!(state.active_tab().cursor, 3, "3↓ 消耗计数");
    // → = l：进入目录（目录优先排序下 sub 在首位附近；用名字定位）。
    let sub_idx = state
        .active_tab()
        .entries
        .iter()
        .position(|i| i.name == "sub")
        .unwrap();
    state.active_tab_mut().cursor = sub_idx;
    press(&mut state, &mut input, KeyCode::Right, KeyModifiers::NONE);
    assert_eq!(
        state.active_tab().location.base_dir(),
        tmp.path().join("sub"),
        "→ 进入目录"
    );
    // ← = h：返回父目录并定位来源条目（M21-F4）。
    press(&mut state, &mut input, KeyCode::Left, KeyModifiers::NONE);
    assert_eq!(
        state.active_tab().location.base_dir(),
        tmp.path(),
        "← 返回父目录"
    );
    assert_eq!(state.active_tab().cursor, sub_idx, "← 定位来源条目");
    // 右 pane：焦点右后 ↓/↑ 移右栏光标，→ 进入，← 返回。
    {
        let tab = state.active_tab_mut();
        tab.right = crate::tab::Pane::from_physical(tmp.path(), Config::default()).unwrap();
        tab.focus = crate::tab::Focus::Right;
    }
    press(&mut state, &mut input, KeyCode::Down, KeyModifiers::NONE);
    assert_eq!(state.active_tab().right.cursor, 1, "右 pane ↓");
    // 右 pane 打开 = M14-1 仅物理目录：定位到 sub（索引 0，目录优先）再按 →。
    state.active_tab_mut().right.cursor = 0;
    press(&mut state, &mut input, KeyCode::Right, KeyModifiers::NONE);
    assert_eq!(
        state.active_tab().right.location.base_dir(),
        tmp.path().join("sub"),
        "右 pane → 进入目录"
    );
    press(&mut state, &mut input, KeyCode::Left, KeyModifiers::NONE);
    assert_eq!(
        state.active_tab().right.location.base_dir(),
        tmp.path(),
        "右 pane ← 返回"
    );
    assert_eq!(
        state.active_tab().location.base_dir(),
        tmp.path(),
        "左 pane 不受影响"
    );
}

#[test]
fn m41_3_mouse_click_focus_and_highlight_both_panes() {
    // M41-3：单击切焦点 + 光标移至命中条目（高亮随焦点）；已聚焦行再击
    // 打开（右 pane = M14-1 进入目录语义，文件 no-op）；滚轮作用于焦点
    // pane。左右 pane 均有 `..` 行（普通条目从父行后开始）。
    let tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join("sub")).unwrap();
    for n in ["a.txt", "b.txt"] {
        fs::write(tmp.path().join(n), "x").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(tmp.path(), Config::default()).unwrap();
    let mut msg: Option<String> = None;
    let area = ratatui::layout::Rect::new(0, 0, 80, 24);
    let [_, left, right, _] = pane_layout(area, crate::config::LayoutMode::Dual, false);
    let borders = state.config.ui.pane_borders;
    let left_inner = left_list_area(borders, left);
    let right_inner = left_list_area(borders, right);
    let down = |column: u16, row: u16| MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column,
        row,
        modifiers: KeyModifiers::NONE,
    };
    // 1) 单击右 pane idx 1（a.txt；父行之后第 2 项）→ 焦点右 + 光标 1。
    handle_mouse(
        &mut state,
        &InputMode::Normal,
        &down(right_inner.x, right_inner.y + 2),
        &mut msg,
        area,
    );
    assert_eq!(
        state.active_tab().focus,
        crate::tab::Focus::Right,
        "焦点切右"
    );
    assert_eq!(state.active_tab().right.cursor, 1, "右光标移至命中行");
    assert_eq!(
        state.active_tab().right.location.base_dir(),
        tmp.path(),
        "首次单击不打开"
    );
    // 2) 再击同一行（idx 1 = 文件）→ enter_selected 文件 no-op。
    handle_mouse(
        &mut state,
        &InputMode::Normal,
        &down(right_inner.x, right_inner.y + 2),
        &mut msg,
        area,
    );
    assert_eq!(
        state.active_tab().right.location.base_dir(),
        tmp.path(),
        "已聚焦文件行再击不进入"
    );
    // 3) 单击右 pane idx 0（sub）→ 光标 0；再击 → 进入 sub。
    handle_mouse(
        &mut state,
        &InputMode::Normal,
        &down(right_inner.x, right_inner.y + 1),
        &mut msg,
        area,
    );
    assert_eq!(state.active_tab().right.cursor, 0, "右光标移至首行");
    handle_mouse(
        &mut state,
        &InputMode::Normal,
        &down(right_inner.x, right_inner.y + 1),
        &mut msg,
        area,
    );
    assert_eq!(
        state.active_tab().right.location.base_dir(),
        tmp.path().join("sub"),
        "已聚焦目录行再击进入"
    );
    // 4) 单击左 pane 条目 idx 0（`..` 行下第 1 行）→ 焦点切左 + 光标 0。
    handle_mouse(
        &mut state,
        &InputMode::Normal,
        &down(left_inner.x, left_inner.y + 1),
        &mut msg,
        area,
    );
    assert_eq!(
        state.active_tab().focus,
        crate::tab::Focus::Left,
        "焦点切左"
    );
    assert_eq!(state.active_tab().cursor, 0, "左光标移至命中行");
    // 5) 滚轮作用于焦点 pane（左）：↑ 光标回 `..` 行语义 = cursor 不动
    // （move_cursor 向上在 `..` 行停留——FEAT-2），改用 ↓ 验证下移。
    let wheel = |kind: MouseEventKind, column: u16, row: u16| MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    };
    handle_mouse(
        &mut state,
        &InputMode::Normal,
        &wheel(MouseEventKind::ScrollDown, left_inner.x, left_inner.y + 1),
        &mut msg,
        area,
    );
    assert_eq!(state.active_tab().cursor, 1, "滚轮下移焦点 pane 光标");
    // 6) UX-FIX-1219：滚轮按指针区域——在右 pane 内区发起只滚右 pane，
    // 不再把左 pane（焦点）一起带动。
    handle_mouse(
        &mut state,
        &InputMode::Normal,
        &wheel(MouseEventKind::ScrollUp, right_inner.x, right_inner.y),
        &mut msg,
        area,
    );
    assert_eq!(state.active_tab().cursor, 1, "右区滚轮不移动左 pane 光标");
    assert_eq!(
        state.active_tab().right.cursor,
        0,
        "右 pane 为空目录时滚轮不越界"
    );
}

#[test]
fn mouse_blank_area_click_focuses_pane_without_opening() {
    // 2026-12-04：目录列表空白区（内区下方无条目行）单击仅聚焦该 pane：
    // 不打开高亮条目、不移光标（修复前 `.min(len-1)` 钳到末条目会触发打开）。
    let tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join("d1")).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(tmp.path(), Config::default()).unwrap();
    let mut msg: Option<String> = None;
    let area = ratatui::layout::Rect::new(0, 0, 80, 24);
    let [_, left, right, _] = pane_layout(area, crate::config::LayoutMode::Dual, false);
    let borders = state.config.ui.pane_borders;
    let left_inner = left_list_area(borders, left);
    let right_inner = left_list_area(borders, right);
    let down = |column: u16, row: u16| MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column,
        row,
        modifiers: KeyModifiers::NONE,
    };
    // 焦点初始在右栏；点左栏空白（内区末行，条目区仅 `..`+d1 两行）→
    // 仅聚焦左栏，不打开、不移光标。
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    handle_mouse(
        &mut state,
        &InputMode::Normal,
        &down(left_inner.x + 2, left_inner.y + left_inner.height - 1),
        &mut msg,
        area,
    );
    assert_eq!(
        state.active_tab().focus,
        crate::tab::Focus::Left,
        "左栏空白区点击应聚焦左栏"
    );
    assert_eq!(state.active_tab().cursor, 0, "空白区点击不移光标");
    assert!(
        matches!(state.active_tab().location, Location::Physical(_)),
        "空白区点击不打开条目: {}",
        state.active_tab().location.display_path()
    );
    // 点右栏空白 → 聚焦右栏，同样不打开/不移光标。
    handle_mouse(
        &mut state,
        &InputMode::Normal,
        &down(right_inner.x + 2, right_inner.y + right_inner.height - 1),
        &mut msg,
        area,
    );
    assert_eq!(
        state.active_tab().focus,
        crate::tab::Focus::Right,
        "右栏空白区点击应聚焦右栏"
    );
    assert_eq!(state.active_tab().right.cursor, 0, "右栏空白区点击不移光标");
    assert!(msg.is_none(), "空白区点击不应产生消息: {msg:?}");
}

#[test]
fn mouse_click_on_viewer_pane_keeps_focus_and_text_drag_works() {
    // 2026-12-04：空白区修复回归——`:view` 对侧预览 pane 整栏被查看器覆盖，
    // 点击预览文本不得改变焦点；否则焦点被切走会让
    // `mouse_text_selection_clip` 的 preview 判定失效，M126 拖选选区与
    // 复制（所见文本）退化为路径复制。
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("demo.txt");
    fs::write(&path, "alpha beta gamma\ndelta epsilon zeta\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().view_mode = true;
    state.active_tab_mut().focus = crate::tab::Focus::Left;
    // Dual + view + 焦点左栏 → 查看器在右栏。
    let area = ratatui::layout::Rect::new(0, 0, 80, 24);
    let [_, _left, right, _] = pane_layout(area, crate::config::LayoutMode::Dual, true);
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
    let completed = terminal
        .draw(|f| crate::app::preview::render_view_path(f, &state, &path, right, None))
        .unwrap();
    state.screen_buf = Some(completed.buffer.clone());
    let mode = InputMode::Normal;
    let mut msg: Option<String> = None;
    let ev = |kind: MouseEventKind, column: u16, row: u16| MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    };
    // 单击查看器 pane（内区首行 = `..` 行位置，也属预览文本）→ 不改焦点。
    handle_mouse(
        &mut state,
        &mode,
        &ev(
            MouseEventKind::Down(MouseButton::Left),
            right.x + 2,
            right.y + 2,
        ),
        &mut msg,
        area,
    );
    assert_eq!(
        state.active_tab().focus,
        crate::tab::Focus::Left,
        "查看器 pane 点击不得改变焦点"
    );
    // 拖选查看器文本 → 选区生效；释放复制所见文本。
    handle_mouse(
        &mut state,
        &mode,
        &ev(
            MouseEventKind::Drag(MouseButton::Left),
            right.x + 10,
            right.y + 4,
        ),
        &mut msg,
        area,
    );
    let sel = state
        .text_selection
        .expect("拖选应进入文本选区（焦点未被切走）");
    // FIX-11：断言选区抽取的确是预览所见文本，而非空串或路径。
    let buf = state.screen_buf.as_ref().expect("屏幕缓冲区快照");
    let copied = crate::app::selection::extract_text(buf, sel);
    assert!(
        copied.contains("alpha")
            || copied.contains("beta")
            || copied.contains("delta")
            || copied.contains("epsilon"),
        "所见即复制：应抽取预览文本，实际 {copied:?}"
    );
    handle_mouse(
        &mut state,
        &mode,
        &ev(
            MouseEventKind::Up(MouseButton::Left),
            right.x + 10,
            right.y + 4,
        ),
        &mut msg,
        area,
    );
    assert!(msg.is_none(), "拖选释放应复制文本，实际: {msg:?}");
    assert!(state.text_selection.is_none(), "释放后清除选区");
    assert_eq!(
        state.active_tab().focus,
        crate::tab::Focus::Left,
        "拖选后焦点仍留在左栏"
    );
}

#[test]
fn fix15_esc_closes_preview_in_s1() {
    // FIX-15：`w` 打开预览、焦点在目录列表（S1）时 Esc 关闭预览（与 `w`
    // 同义，焦点留列表）；此前 S1 只能再按 `w` 关闭。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.md"), "# a\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;
    // `w` 开启 view 模式（viewer 落在 a.md，焦点留列表）。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('w'),
        KeyModifiers::NONE,
    );
    assert!(state.active_tab().view_mode, "w 应开启预览");
    assert!(state.active_tab().viewer.is_some(), "viewer 应已创建");
    assert!(!state.active_tab().preview_focus, "焦点仍在目录列表（S1）");
    // Esc 关闭预览，焦点留列表。
    let outcome = press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Esc,
        KeyModifiers::NONE,
    );
    assert_eq!(outcome, Outcome::Continue);
    assert!(!state.active_tab().view_mode, "Esc 应关闭预览");
    assert!(state.active_tab().viewer.is_none(), "viewer 应清除");
    // 再按 Esc：不残留副作用（无 view 模式时保持既有清 visual/filter 语义）。
    let outcome = press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Esc,
        KeyModifiers::NONE,
    );
    assert_eq!(outcome, Outcome::Continue);
    assert!(!state.active_tab().view_mode, "Esc 不应重开预览");
}

#[test]
fn filter_jump_empty_query_shows_all_and_ranked_order() {
    // M8-12：空查询全显且保持传入序（load_jump_entries 返回时已按
    // aging ranked 排序，选择器不再二次排序）。
    let entries = vec![
        scored("/b/high", "file", 9.0),
        scored("/c/mid", "dir", 5.0),
        scored("/a/low", "dir", 1.0),
    ];
    let out = filter_jump(&entries, "");
    assert_eq!(out.len(), 3);
    let paths: Vec<&str> = out.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(paths, ["/b/high", "/c/mid", "/a/low"]);
}

#[test]
fn filter_jump_query_filters_by_grade() {
    // M8-12：非空查询按分级过滤（文件名包含 notes），排除无关条目。
    let entries = vec![
        scored("/f/notes.txt", "file", 5.0),
        scored("/w/proj", "dir", 9.0),
        scored("/other/noTES.md", "file", 1.0),
    ];
    let out = filter_jump(&entries, "notes");
    assert_eq!(out.len(), 2, "包含 notes 的条目应保留");
    assert!(
        out.iter()
            .all(|e| e.path.contains("notes") || e.path.contains("noTES"))
    );
    // 无匹配查询 → 空。
    let none = filter_jump(&entries, "zzz-no-match");
    assert!(none.is_empty());
}

#[test]
fn jump_to_dir_navigates_and_pushes_history() {
    // M8-12：选定目录条目 → 当前 tab cd（history 入栈、光标复位）。
    let tmp = TempDir::new().unwrap();
    let sub = tmp.path().join("target");
    std::fs::create_dir(&sub).unwrap();
    let (_t, mut state) = make_state(2);
    let hist_before = state.active_tab().history.len();

    let entry = scored(&sub.display().to_string().replace('\\', "/"), "dir", 5.0);
    let msg = jump_to(&mut state, &entry).unwrap();
    assert!(msg.contains("跳转目录"), "{msg}");
    assert_eq!(state.active_tab().history.len(), hist_before + 1);
    assert_eq!(
        state.active_tab().location.base_dir(),
        sub,
        "应 cd 到目标目录"
    );
    assert_eq!(state.active_tab().cursor, 0);
}

#[test]
fn m456b_jump_to_writes_focused_pane() {
    // M45-6b：`o` 结果跳转写入焦点 pane——右焦点时左 pane 保持不变。
    let tmp = TempDir::new().unwrap();
    let left_dir = tmp.path().join("left");
    let right_dir = tmp.path().join("right");
    let target_dir = tmp.path().join("target");
    let file_dir = tmp.path().join("files");
    fs::create_dir(&left_dir).unwrap();
    fs::create_dir(&right_dir).unwrap();
    fs::create_dir(&target_dir).unwrap();
    fs::create_dir(&file_dir).unwrap();
    fs::write(file_dir.join("note.txt"), "x").unwrap();

    let mut state = AppState::new(Tab::from_physical(&left_dir, Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(&right_dir, Config::default()).unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    let left_before = state.active_tab().location.clone();
    let hist_before = state.active_tab().history.len();

    // 目录跳转。
    let entry = scored(
        &target_dir.display().to_string().replace('\\', "/"),
        "dir",
        5.0,
    );
    let msg = jump_to(&mut state, &entry).unwrap();
    assert!(msg.contains("跳转目录"), "{msg}");
    assert_eq!(
        state.active_tab().right.location.base_dir(),
        target_dir,
        "右 pane 跳到目标目录"
    );
    assert_eq!(state.active_tab().location, left_before, "左 pane 不变");
    assert_eq!(state.active_tab().history.len(), hist_before, "左历史不变");

    // 文件定位。
    let file = file_dir.join("note.txt");
    let entry = scored(&file.display().to_string().replace('\\', "/"), "file", 5.0);
    let msg = jump_to(&mut state, &entry).unwrap();
    assert!(msg.contains("定位"), "{msg}");
    assert_eq!(state.active_tab().right.location.base_dir(), file_dir);
    let idx = state
        .active_tab()
        .right
        .entries
        .iter()
        .position(|e| e.name == "note.txt")
        .unwrap();
    assert_eq!(state.active_tab().right.cursor, idx, "右 pane 光标定位");
    assert_eq!(state.active_tab().location, left_before, "左 pane 仍不变");
}

#[test]
fn jump_to_file_positions_cursor_in_parent() {
    // M8-12：选定文件条目 → 切到父目录并光标定位（纯导航，不开 opener）。
    let tmp = TempDir::new().unwrap();
    let sub = tmp.path().join("docs");
    std::fs::create_dir(&sub).unwrap();
    fs::write(sub.join("hello.txt"), "x").unwrap();
    let (_t, mut state) = make_state(1);

    let file_path = sub
        .join("hello.txt")
        .display()
        .to_string()
        .replace('\\', "/");
    let entry = scored(&file_path, "file", 5.0);
    let msg = jump_to(&mut state, &entry).unwrap();
    assert!(msg.contains("定位"), "{msg}");
    assert_eq!(
        state.active_tab().location.base_dir(),
        sub,
        "应切到文件父目录"
    );
    let cursor_name = state
        .active_tab()
        .entries
        .get(state.active_tab().cursor)
        .map(|i| i.name.clone());
    assert_eq!(
        cursor_name.as_deref(),
        Some("hello.txt"),
        "光标应定位在文件"
    );
}

#[test]
fn tab_bar_visible_and_updates_on_tabnew() {
    // M14-2：标签栏渲染（1:dir 高亮），:tabnew 后 2:dir 出现且高亮移动。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let backend = ratatui::backend::TestBackend::new(80, 10);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();

    // 单 tab：1:tmpdir 高亮。
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut tab_row = String::new();
    for x in 0..80u16 {
        let c = &buf[(x, 0)];
        tab_row.push_str(c.symbol());
    }
    assert!(tab_row.contains("1:"), "tab bar: {tab_row}");

    // :tabnew → 2 tabs，2:tmpdir 出现且高亮在第二个。
    exec_command_impl(&mut state, "tabnew").unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut tab_row = String::new();
    for x in 0..80u16 {
        let c = &buf[(x, 0)];
        tab_row.push_str(c.symbol());
    }
    assert!(tab_row.contains("2:"), "tabnew 后 tab bar: {tab_row}");
    // 激活标签（M27-2 TabLineSel：黑字加粗回退）落在 "2:" 起始处。
    let two_x = tab_row.find("2:").unwrap_or(0) as u16;
    let cell = &buf[(two_x, 0)];
    assert!(
        cell.modifier.contains(Modifier::BOLD) && cell.fg == Color::Black,
        "2: 段应高亮（TabLineSel 回退）: fg={:?} mods={:?}",
        cell.fg,
        cell.modifier
    );
}

#[test]
fn jk_wrap_around_in_handle_key() {
    // M13-4：handle_key 层 j/k 环绕。
    let (_t, mut state) = make_state(3);
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg: Option<String> = None;
    state.active_tab_mut().cursor = 2; // 尾行
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().cursor, 0, "尾行 j 环绕到首行");
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('k'),
        KeyModifiers::NONE,
    );
    // FEAT-2：首行 k 上到 `..` 行（有父行时替代"首→尾"环绕）。
    assert!(state.active_tab().on_parent_row, "首行 k 上到 .. 行");
    assert_eq!(state.active_tab().cursor, 0);
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().cursor, 0, "j 从 .. 行回首条目");
    assert!(!state.active_tab().on_parent_row);
}

#[test]
fn exec_j_and_big_j_open_jump_selectors() {
    // M8-12：:j → 仅目录；:J → 仅文件。open_store_readonly 读全局
    // config 路径（测试机 DB 可能为空/缺失——entries 数量不参与断言）。
    let _guard = STORE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut state = make_state(1).1;
    let r = exec_command_impl(&mut state, "j");
    match r {
        Ok(ExecOutcome::OpenJump { kind, .. }) => assert_eq!(kind, JumpKind::Dir),
        other => panic!("expected OpenJump Dir, got {other:?}"),
    }
    let r = exec_command_impl(&mut state, "J");
    match r {
        Ok(ExecOutcome::OpenJump { kind, .. }) => assert_eq!(kind, JumpKind::File),
        other => panic!("expected OpenJump File, got {other:?}"),
    }
}

#[test]
fn m21e8_jump_selector_80_percent_rect_panes_visible() {
    // M21-E8（取代 FIX-4 全屏遮罩语义）：`o` 打开后选择器区域 80%×80%
    // 居中，双 pane 列表在 popup 外仍可见（无遮罩）。
    let entries = vec![scored("/w/proj", "dir", 9.0)];
    let (_tmp, state) = make_state(3);
    let mode = InputMode::JumpSelect {
        input: String::new(),
        cursor: 0,
        entries,
        kind: JumpKind::Unified,
        normal: false,
        g_pending: None,
    };

    // 80×24：popup = 64×19 @ (8,2)；popup 外 (0,1) 是左 pane 边框（可见）。
    let backend = ratatui::backend::TestBackend::new(80, 24);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render(frame, &state, &mode, None))
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    assert_eq!(buffer[(8, 2)].symbol(), "┌", "popup 左上角应居中");
    assert_eq!(buffer[(71, 2)].symbol(), "┐");
    assert_eq!(buffer[(8, 20)].symbol(), "└");
    // 双 pane 不被遮罩（M27-2 vifm 模式：pane 顶部路径行可见 = TopLine
    // 白底；popup 无遮罩仍成立）。
    // 焦点 pane = TopLineSel（黑字加粗、默认底）；非焦点 = TopLine（黑字白底）。
    assert!(
        buffer[(0, 1)].modifier.contains(Modifier::BOLD) && buffer[(0, 1)].fg == Color::Black,
        "左 pane TopLineSel（焦点）"
    );
    assert_eq!(
        buffer[(79, 1)].bg,
        Color::White,
        "右 pane TopLine（非焦点白底）"
    );

    // 160×48：popup = 128×38 @ (16,5)。
    let backend2 = ratatui::backend::TestBackend::new(160, 48);
    let mut terminal2 = ratatui::Terminal::new(backend2).unwrap();
    terminal2
        .draw(|frame| render(frame, &state, &mode, None))
        .unwrap();
    let buffer2 = terminal2.backend().buffer().clone();
    assert_eq!(buffer2[(16, 5)].symbol(), "┌", "160×48 下 popup 左上角");
    assert_eq!(buffer2[(143, 5)].symbol(), "┐");
    // 大终端左 pane 焦点 = TopLineSel（黑字加粗，默认底）。
    assert!(
        buffer2[(0, 1)].modifier.contains(Modifier::BOLD) && buffer2[(0, 1)].fg == Color::Black,
        "大终端 pane TopLineSel（焦点）"
    );
}

#[test]
fn fix4_close_selector_restores_list_and_cursor() {
    // FIX-4：关闭后恢复原列表渲染，光标与滚动位置不变。
    let entries = vec![scored("/w/proj", "dir", 9.0)];
    let (_tmp, mut state) = make_state(3);
    state.active_tab_mut().cursor = 2;
    let mode = InputMode::JumpSelect {
        input: String::new(),
        cursor: 0,
        entries,
        kind: JumpKind::Unified,
        normal: false,
        g_pending: None,
    };
    let backend = ratatui::backend::TestBackend::new(80, 24);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render(frame, &state, &mode, None))
        .unwrap();
    // 打开期间光标未被改动（选择器 cursor 是模式局部状态）。
    assert_eq!(state.active_tab().cursor, 2);

    // 关闭（Normal）后列表完整重绘：首行 f00、光标行（第 3 条目）f02 反显
    // （M21-F1 几何：pane 边框行 1、`..` 行 2、条目行 3 起，文本列 1 起）。
    terminal
        .draw(|frame| render(frame, &state, &InputMode::Normal, None))
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    let row: Vec<String> = (1..24u16)
        .map(|y| {
            (0..48u16)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        })
        .collect();
    assert!(row[1].contains("../"), "`..` 行在列表顶部: {}", row[1]);
    assert!(row[2].contains("f00"), "关闭后列表恢复: {}", row[2]);
    assert!(row[4].contains("f02"), "光标行内容: {}", row[4]);
    assert!(
        buffer[(1, 5)].modifier.contains(Modifier::REVERSED),
        "光标行反显"
    );
    assert_eq!(state.active_tab().cursor, 2, "光标不变");
}

#[test]
fn feat1_list_offset_matches_cursor_visibility() {
    // M41-4：有状态偏移（list_offset_sticky）——窗口内保持 prev；
    // 越上界贴顶、越下界贴底；height 0 → 0。
    assert_eq!(crate::tab::list_offset_sticky(0, 10, 0), 0);
    assert_eq!(crate::tab::list_offset_sticky(9, 10, 0), 0, "窗口内不动");
    assert_eq!(crate::tab::list_offset_sticky(15, 10, 6), 6, "底行可见保持");
    // 钉底修复核心用例：底行（15=6+9）按 k 上移到 14 → 偏移不变（原无状态
    // 推导会滚到 5、光标继续钉在底行）。
    assert_eq!(crate::tab::list_offset_sticky(14, 10, 6), 6);
    assert_eq!(
        crate::tab::list_offset_sticky(16, 10, 6),
        7,
        "越下界光标贴底"
    );
    assert_eq!(
        crate::tab::list_offset_sticky(3, 10, 6),
        3,
        "越上界光标贴顶"
    );
    assert_eq!(crate::tab::list_offset_sticky(0, 0, 0), 0);
}

#[test]
fn m41_4_viewport_scroll_sticky_sync() {
    // M41-4：sync_viewport_scroll——列表不动、高亮上移；越界才滚动；
    // 左/右 pane 独立同步（两栏均有 `..` 行）。
    let (tmp, mut state) = make_state(30);
    let _ = &tmp;
    {
        let tab = state.active_tab_mut();
        tab.cursor = 15;
        tab.right.entries = tab.entries.clone();
        tab.right.cursor = 25;
    }
    // 首帧：cursor 15 越出窗口 → 贴底。左 pane 有 `..` 行（TempDir 有父
    // 目录）→ 条目高 9：偏移 15+1-9=7；右 pane 同为高 9：17。
    state.active_tab_mut().sync_viewport_scroll(10);
    assert_eq!(
        state.active_tab().scroll,
        7,
        "左 pane 越下界贴底（..行占 1）"
    );
    assert_eq!(state.active_tab().right.scroll, 17, "右 pane 独立贴底");
    // k 上移：cursor 24 仍在窗口 [17,26) → 偏移不变（列表不动、高亮上移）。
    state.active_tab_mut().cursor = 14;
    state.active_tab_mut().right.cursor = 24;
    state.active_tab_mut().sync_viewport_scroll(10);
    assert_eq!(state.active_tab().scroll, 7, "窗口内列表不动");
    assert_eq!(state.active_tab().right.scroll, 17, "右 pane 窗口内不动");
    // 越上界：cursor 3 → 贴顶。
    state.active_tab_mut().cursor = 3;
    state.active_tab_mut().sync_viewport_scroll(10);
    assert_eq!(state.active_tab().scroll, 3, "越上界光标贴顶");
}

#[test]
fn m39_6_layout_modes_tabname_and_overflow() {
    // M39-6：布局解析/几何（Single 右零宽、PreviewBottom 上半列表）、
    // 查看器占位、覆盖矩阵、:tabname 设置/清除、标签栏命名与溢出滚动。
    use crate::config::{LayoutMode, UiConfig};
    assert_eq!(LayoutMode::parse("single"), Some(LayoutMode::Single));
    assert_eq!(
        LayoutMode::parse("preview-bottom"),
        Some(LayoutMode::PreviewBottom)
    );
    assert_eq!(LayoutMode::parse("bogus"), None);
    let mut ui = UiConfig {
        layout: Some("preview-right".into()),
        ..Default::default()
    };
    assert_eq!(ui.layout(), LayoutMode::PreviewRight);
    ui.layout = None;
    assert_eq!(ui.layout(), LayoutMode::Dual, "缺省 dual");
    // 几何：dual 基线两 pane 有宽；single 右零宽、左全宽。
    let area = ratatui::layout::Rect::new(0, 0, 80, 24);
    let [_, l, r, _] = pane_layout(area, LayoutMode::Dual, false);
    assert!(l.width > 0 && r.width > 0);
    let [_, l, r, _] = pane_layout(area, LayoutMode::Single, false);
    assert_eq!(r.width, 0, "Single 右 pane 零宽");
    assert_eq!(l.width, 80, "Single 列表全宽");
    // PreviewBottom + viewing：列表上半、查看器下半全宽。
    let [_, l, r, _] = pane_layout(area, LayoutMode::PreviewBottom, true);
    assert!(r.width > 0 && l.height < 12, "上半高度: {}", l.height);
    // M46-1：viewer_rect 接收 pane_layout 产出的主区（去掉标签栏/状态栏），
    // 与列表区同源；80x24 帧的主区为 y=1、height=22。
    let main = ratatui::layout::Rect::new(0, 1, 80, 22);
    let v = viewer_rect(main, LayoutMode::PreviewBottom, true).unwrap();
    assert!(v.y >= l.y + l.height, "查看器在列表下方");
    assert_eq!(v.width, 80, "查看器全宽");
    let single = viewer_rect(main, LayoutMode::Single, true).unwrap();
    assert_eq!(single, main, "Single 查看器 = 主区");
    // 覆盖矩阵（命中守卫）。
    assert!(pane_covered_by_viewer(
        LayoutMode::Single,
        true,
        crate::tab::Focus::Left,
        crate::tab::Focus::Left
    ));
    assert!(pane_covered_by_viewer(
        LayoutMode::Dual,
        true,
        crate::tab::Focus::Left,
        crate::tab::Focus::Right
    ));
    assert!(!pane_covered_by_viewer(
        LayoutMode::Dual,
        true,
        crate::tab::Focus::Left,
        crate::tab::Focus::Left
    ));
    assert!(pane_covered_by_viewer(
        LayoutMode::PreviewRight,
        true,
        crate::tab::Focus::Left,
        crate::tab::Focus::Right
    ));
    assert!(!pane_covered_by_viewer(
        LayoutMode::PreviewBottom,
        true,
        crate::tab::Focus::Left,
        crate::tab::Focus::Left
    ));
    assert!(!pane_covered_by_viewer(
        LayoutMode::Dual,
        false,
        crate::tab::Focus::Left,
        crate::tab::Focus::Right
    ));
    // :tabname 设置/清除。
    let (_tmp, mut state) = make_state(1);
    exec_command_impl(&mut state, "tabname 工作").unwrap();
    assert_eq!(state.active_tab().name.as_deref(), Some("工作"));
    exec_command_impl(&mut state, "tabname").unwrap();
    assert!(state.active_tab().name.is_none());
    // 标签栏：命名显示 + 溢出滚动标记（窄宽多标签）。
    state.active_tab_mut().name = Some("工作".into());
    for _ in 0..8 {
        state.push_tab(tab_at("x"));
    }
    state.active = 0; // 活动标签 = 命名标签（溢出窗口以其为中心）
    let spans = tab_bar_spans(&state, 30, false);
    let joined: String = spans.iter().map(|s| s.content.clone()).collect();
    assert!(joined.contains("工作"), "命名标签显示: {joined}");
    assert!(
        joined.contains('‹') || joined.contains('›'),
        "溢出滚动标记: {joined}"
    );
}

#[test]
fn feat1_mouse_click_focus_then_reclick_opens_dir() {
    let tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join("d1")).unwrap();
    fs::create_dir(tmp.path().join("d2")).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut msg = None;
    let area = ratatui::layout::Rect::new(0, 0, 80, 24);
    let mode = InputMode::Normal;
    // 排序：d1(0) d2(1)；M21-F1 几何 `..` 行占 row 2、条目 row 3 起，
    // row=4 → idx=1（d2）。
    let ev = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 3,
        row: 4,
        modifiers: KeyModifiers::NONE,
    };

    // 单击：仅聚焦，不打开。
    handle_mouse(&mut state, &mode, &ev, &mut msg, area);
    assert_eq!(state.active_tab().cursor, 1, "单击聚焦不打开");
    assert!(matches!(state.active_tab().location, Location::Physical(_)));

    // 再击已聚焦行 → 打开（目录进入）。
    handle_mouse(&mut state, &mode, &ev, &mut msg, area);
    assert!(
        state.active_tab().location.display_path().ends_with("d2"),
        "再击已聚焦目录应进入，loc={}",
        state.active_tab().location.display_path()
    );
}

#[test]
fn feat1_mouse_wheel_scrolls_and_outside_click_ignored() {
    let (_tmp, mut state) = make_state(3);
    let mut msg = None;
    let area = ratatui::layout::Rect::new(0, 0, 80, 24);
    let mode = InputMode::Normal;

    // 滚轮逐行下移 + 边界钳制。
    let down = MouseEvent {
        kind: MouseEventKind::ScrollDown,
        column: 5,
        row: 5,
        modifiers: KeyModifiers::NONE,
    };
    handle_mouse(&mut state, &mode, &down, &mut msg, area);
    assert_eq!(state.active_tab().cursor, 1);
    handle_mouse(&mut state, &mode, &down, &mut msg, area);
    assert_eq!(state.active_tab().cursor, 2);
    handle_mouse(&mut state, &mode, &down, &mut msg, area);
    assert_eq!(state.active_tab().cursor, 2, "末行钳制");

    // 滚轮上移。
    let up = MouseEvent {
        kind: MouseEventKind::ScrollUp,
        column: 5,
        row: 5,
        modifiers: KeyModifiers::NONE,
    };
    handle_mouse(&mut state, &mode, &up, &mut msg, area);
    assert_eq!(state.active_tab().cursor, 1);

    // 列表外点击：右 pane（col=60）与状态栏（row=23）不改变光标。
    let outside = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 60,
        row: 5,
        modifiers: KeyModifiers::NONE,
    };
    handle_mouse(&mut state, &mode, &outside, &mut msg, area);
    assert_eq!(state.active_tab().cursor, 1, "右 pane 点击不响应");
    let status_click = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 3,
        row: 23,
        modifiers: KeyModifiers::NONE,
    };
    handle_mouse(&mut state, &mode, &status_click, &mut msg, area);
    assert_eq!(state.active_tab().cursor, 1, "状态栏点击不响应");
}

#[test]
fn feat1_mouse_ignored_in_input_modes() {
    let (_tmp, mut state) = make_state(2);
    let mut msg = None;
    let area = ratatui::layout::Rect::new(0, 0, 80, 24);
    let mode = InputMode::Command {
        input: String::new(),
        hist_pos: None,
        draft: String::new(),
        comp: None,
        cmd_mark_pending: false,
        ranked: Vec::new(),
    };
    let ev = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 3,
        row: 2,
        modifiers: KeyModifiers::NONE,
    };
    handle_mouse(&mut state, &mode, &ev, &mut msg, area);
    assert_eq!(state.active_tab().cursor, 0, "输入模式忽略鼠标");
}

#[test]
fn feat2_has_parent_row_rules() {
    let tmp = TempDir::new().unwrap();
    // 物理目录有父目录 → 显示。
    let tab = Tab::from_physical(tmp.path(), Config::default()).unwrap();
    assert!(tab.has_parent_row());
    // 文件系统根 → 隐藏。
    let root = Tab::from_physical(std::path::Path::new("/"), Config::default()).unwrap();
    assert!(!root.has_parent_row());
    // 归档视图恒显示（../h 返回宿主物理目录）。
    let z = tmp.path().join("a.zip");
    crate::archive::make_test_zip(&z);
    let mut atab = Tab::from_physical(tmp.path(), Config::default()).unwrap();
    atab.location = Location::Archive {
        host: z,
        inner: PathBuf::new(),
    };
    atab.entries = Vec::new();
    assert!(atab.has_parent_row());
}

#[test]
fn feat2_parent_row_navigates_like_h() {
    let tmp = TempDir::new().unwrap();
    let sub = tmp.path().join("sub");
    fs::create_dir(&sub).unwrap();
    fs::write(sub.join("inner.txt"), "").unwrap();
    let mut state = AppState::new(Tab::from_physical(&sub, Config::default()).unwrap());
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;

    // k：首条目上到 `..` 行。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('k'),
        KeyModifiers::NONE,
    );
    assert!(state.active_tab().on_parent_row);
    assert_eq!(state.active_tab().cursor, 0, ".. 行不占用 cursor 空间");

    // l：返回上级（等价 h）。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('l'),
        KeyModifiers::NONE,
    );
    assert!(
        matches!(state.active_tab().location, Location::Physical(_)),
        "应返回物理父目录"
    );
    // M45-1a：display_path 统一 `/` 分隔（Windows 原为 `\`）——比较前
    // 同样规范化，避免宿主路径分隔符差异（AGENTS §7 跨平台一致）。
    assert_eq!(
        state.active_tab().location.display_path(),
        tmp.path().to_string_lossy().replace('\\', "/")
    );
    assert!(!state.active_tab().on_parent_row);
}

#[test]
fn feat2_enter_dir_lands_on_parent_row_and_guards_writes() {
    let tmp = TempDir::new().unwrap();
    let sub = tmp.path().join("sub");
    fs::create_dir(&sub).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;

    // 进入目录 → 光标落在 `..` 行（vifm 语义）。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('l'),
        KeyModifiers::NONE,
    );
    assert!(state.active_tab().on_parent_row, "进入目录后落在 .. 行");

    // dd 守卫：不进入确认。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('d'),
        KeyModifiers::NONE,
    );
    let outcome = press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('d'),
        KeyModifiers::NONE,
    );
    assert_eq!(outcome, Outcome::Continue);
    assert_eq!(msg.as_deref(), Some("`..` 行仅导航"));

    // 写命令守卫。
    let r = exec_command_impl(&mut state, "rename x");
    assert!(r.is_err(), "`..` 行写命令应被拒绝");
}

#[test]
fn feat2_mouse_click_parent_row_focus_then_open() {
    let tmp = TempDir::new().unwrap();
    let sub = tmp.path().join("sub");
    fs::create_dir(&sub).unwrap();
    let mut state = AppState::new(Tab::from_physical(&sub, Config::default()).unwrap());
    let mut msg = None;
    let area = ratatui::layout::Rect::new(0, 0, 80, 24);
    let mode = InputMode::Normal;
    let ev = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 2,
        row: 2, // `..` 行（M21-F1：pane 边框行 1，内区行 2 起）
        modifiers: KeyModifiers::NONE,
    };

    handle_mouse(&mut state, &mode, &ev, &mut msg, area);
    assert!(state.active_tab().on_parent_row, "单击聚焦 .. 行");
    handle_mouse(&mut state, &mode, &ev, &mut msg, area);
    assert!(
        matches!(state.active_tab().location, Location::Physical(_)),
        "再击 .. 行返回上级"
    );
    // M45-1a：display_path 统一 `/` 分隔（Windows 原为 `\`）——比较前
    // 同样规范化，避免宿主路径分隔符差异（AGENTS §7 跨平台一致）。
    assert_eq!(
        state.active_tab().location.display_path(),
        tmp.path().to_string_lossy().replace('\\', "/")
    );
}

#[test]
fn feat3_context_menu_actions_copy_move_rename_delete() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let other = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut msg = None;
    // 另一 pane 落在 other 目录（Copy/Move 的目标）。
    state.active_tab_mut().right.location = Location::Physical(other.path().to_path_buf());

    // Copy（动作 2）：副本出现在 other，u 可撤销。
    match run_context_menu_action(&mut state, 2, &mut msg) {
        ContextMenuOutcome::Close => {}
        other => panic!("expected Close, got {other:?}"),
    }
    assert!(
        other.path().join("a.txt").exists(),
        "Copy 应复制到另一 pane"
    );
    assert!(msg.as_deref().unwrap().starts_with("Copied 1 item"));
    // RCLICK-UX-2：Copy 后焦点切到目标栏并定位副本。
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Right);
    assert_eq!(
        state.active_tab().right.entries[state.active_tab().right.cursor].name,
        "a.txt",
        "目标栏光标应落在副本上"
    );
    undo_last(&mut state, &mut msg);
    assert!(!other.path().join("a.txt").exists(), "u 应移除副本");
    // RCLICK-UX-2：撤销后目标栏立即重读（副本不再显示，无需重新进入）。
    assert!(
        !state
            .active_tab()
            .right
            .entries
            .iter()
            .any(|e| e.name == "a.txt"),
        "撤销后右栏列表应立即移除副本"
    );
    state.active_tab_mut().focus = crate::tab::Focus::Left;

    // Move（动作 3）。
    run_context_menu_action(&mut state, 3, &mut msg);
    assert!(other.path().join("a.txt").exists());
    assert!(!tmp.path().join("a.txt").exists(), "Move 应移走原文件");
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Right);
    undo_last(&mut state, &mut msg);
    assert!(tmp.path().join("a.txt").exists());
    assert!(
        !state
            .active_tab()
            .right
            .entries
            .iter()
            .any(|e| e.name == "a.txt"),
        "撤销 Move 后右栏列表应立即移除条目"
    );
    state.active_tab_mut().focus = crate::tab::Focus::Left;

    // RenamePrefill（动作 4）。
    match run_context_menu_action(&mut state, 4, &mut msg) {
        ContextMenuOutcome::RenamePrefill { line } => assert_eq!(line, "rename "),
        other => panic!("expected RenamePrefill, got {other:?}"),
    }

    // Delete（动作 5）→ Confirm 流程路径。
    match run_context_menu_action(&mut state, 5, &mut msg) {
        ContextMenuOutcome::Delete { path } => {
            assert_eq!(path, tmp.path().join("a.txt"))
        }
        other => panic!("expected Delete, got {other:?}"),
    }

    // Info（动作 1）。
    match run_context_menu_action(&mut state, 1, &mut msg) {
        ContextMenuOutcome::Info { text, .. } => {
            assert!(text.contains("名称: a.txt"))
        }
        other => panic!("expected Info, got {other:?}"),
    }
}

#[test]
fn feat3_context_menu_open_on_dir_enters() {
    // Open（动作 0）与 l/Enter 同链：目录 → enter_selected 进入。
    // 注意：对文件会调系统 opener（阻塞等待外部程序），测试只用目录。
    let tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join("sub")).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut msg = None;
    // cursor 0：sub 排在首位（目录优先）。
    let out = run_context_menu_action(&mut state, 0, &mut msg);
    assert!(matches!(out, ContextMenuOutcome::Close));
    assert!(
        state.active_tab().location.display_path().ends_with("sub"),
        "Open 应进入目录，loc={}",
        state.active_tab().location.display_path()
    );
}

#[test]
fn rclick_ux_right_click_focuses_hit_entry_in_both_panes() {
    let tmp = TempDir::new().unwrap();
    for n in ["a.txt", "b.txt"] {
        fs::write(tmp.path().join(n), "x").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(tmp.path(), Config::default()).unwrap();
    let area = ratatui::layout::Rect::new(0, 0, 80, 24);
    let [_, left, right, _] = pane_layout(area, crate::config::LayoutMode::Dual, false);
    let borders = state.config.ui.pane_borders;
    let left_inner = left_list_area(borders, left);
    let right_inner = left_list_area(borders, right);
    let right_down = |column: u16, row: u16| MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Right),
        column,
        row,
        modifiers: KeyModifiers::NONE,
    };
    // 焦点先在右栏：右键左栏第 2 个条目 → 焦点切左并聚焦该条目。
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    let anchor = right_click_context_menu(
        &mut state,
        &right_down(left_inner.x, left_inner.y + 2), // `..` 行之后 idx 1
        area,
    );
    assert_eq!(anchor, Some((left_inner.x, left_inner.y + 2)));
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Left);
    assert_eq!(state.active_tab().cursor, 1);
    // 焦点在左：右键右栏第 1 个条目 → 焦点切右并聚焦。
    let anchor = right_click_context_menu(
        &mut state,
        &right_down(right_inner.x, right_inner.y + 1),
        area,
    );
    assert_eq!(anchor, Some((right_inner.x, right_inner.y + 1)));
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Right);
    assert_eq!(state.active_tab().right.cursor, 0);
    // `..` 行不打开菜单（也不移光标）。
    assert_eq!(
        right_click_context_menu(&mut state, &right_down(right_inner.x, right_inner.y), area),
        None
    );
}

#[test]
fn rclick_ux_context_actions_use_focused_right_pane() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("r.txt"), "R").unwrap();
    let left_dir = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(left_dir.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(tmp.path(), Config::default()).unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    let mut msg = None;
    // Info（动作 1）取右栏条目。
    match run_context_menu_action(&mut state, 1, &mut msg) {
        ContextMenuOutcome::Info { text, .. } => assert!(text.contains("名称: r.txt")),
        other => panic!("expected Info, got {other:?}"),
    }
    // Delete（动作 5）源为右栏条目。
    match run_context_menu_action(&mut state, 5, &mut msg) {
        ContextMenuOutcome::Delete { path } => assert_eq!(path, tmp.path().join("r.txt")),
        other => panic!("expected Delete, got {other:?}"),
    }
    // Copy（动作 2）右栏源 → 左栏目标目录。
    run_context_menu_action(&mut state, 2, &mut msg);
    assert!(
        left_dir.path().join("r.txt").exists(),
        "Copy 源应取右栏条目"
    );
}

#[test]
fn rclick_ux_2_copy_focuses_target_and_undo_refreshes_both_panes() {
    // 用户实测：Copy 到对侧后 `u` 撤销，副本仍显示在目标栏，需重新进入目录。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let other = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(other.path(), Config::default()).unwrap();
    let mut msg = None;
    // Copy：目标栏获得副本，且焦点切到目标栏、光标定位副本。
    run_context_menu_action(&mut state, 2, &mut msg);
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Right);
    let right = &state.active_tab().right;
    assert_eq!(right.entries[right.cursor].name, "a.txt");
    // 撤销：磁盘副本消失，且目标栏 entries 立即不再包含它。
    undo_last(&mut state, &mut msg);
    assert!(!other.path().join("a.txt").exists());
    assert!(
        !state
            .active_tab()
            .right
            .entries
            .iter()
            .any(|e| e.name == "a.txt"),
        "撤销后目标栏应立即重读移除副本"
    );
}

#[test]
fn docker_6_upload_conflict_detection() {
    // 无基线不判定冲突（保持旧行为）。
    assert!(!upload_target_changed(None, Some((1, 2))));
    // 基线一致 → 允许覆盖。
    assert!(!upload_target_changed(Some((10, 100)), Some((10, 100))));
    // mtime 或 size 改变 → 冲突。
    assert!(upload_target_changed(Some((10, 100)), Some((11, 100))));
    assert!(upload_target_changed(Some((10, 100)), Some((10, 101))));
    // 远端文件已消失 → 冲突（不静默重建）。
    assert!(upload_target_changed(Some((10, 100)), None));
}

#[test]
fn feat4_help_find_match_wraps_and_case_insensitive() {
    let lines = ["alpha", "导航 j/k", "Beta", "导航 h", "gamma"];
    // 大小写不敏感子串。
    assert_eq!(help_find_match(&lines, "beta", 0, true), Some(2));
    assert_eq!(help_find_match(&lines, "导航", 0, true), Some(1));
    // 从 start 起找（含环绕）。
    assert_eq!(help_find_match(&lines, "导航", 2, true), Some(3));
    assert_eq!(help_find_match(&lines, "导航", 4, true), Some(1), "环绕");
    // 反向（run 循环传 start = scroll + len - 1，排除当前行）。
    assert_eq!(
        help_find_match(&lines, "导航", 3 + lines.len() - 1, false),
        Some(1),
        "N 回到上一个匹配"
    );
    // 无匹配 / 空查询。
    assert_eq!(help_find_match(&lines, "zzz", 0, true), None);
    assert_eq!(help_find_match(&lines, "", 0, true), None);
}

#[test]
fn help_ux_4_search_live_submit_cycle_and_clear() {
    let mut count = None;
    let (_tmp, mut state) = make_state(2);
    state.active_tab_mut().viewer = Some(crate::tab::ViewerState {
        query: Some("keep".to_owned()),
        match_line: 7,
        ..Default::default()
    });
    let key = |code: KeyCode| KeyEvent::new(code, KeyModifiers::NONE);
    let mut mode = InputMode::HelpView {
        scroll: 0,
        search: None,
        current: None,
        g_pending: false,
    };
    // `/` 进入 HelpSearch；输入期只改 input，不触碰底层 tab.viewer。
    assert!(help_mode_key(
        &mut mode,
        key(KeyCode::Char('/')),
        10,
        &mut count
    ));
    assert!(matches!(mode, InputMode::HelpSearch { .. }));
    for ch in "导航".chars() {
        assert!(help_mode_key(
            &mut mode,
            key(KeyCode::Char(ch)),
            10,
            &mut count
        ));
    }
    match &mode {
        InputMode::HelpSearch { input, scroll } => {
            assert_eq!(input, "导航");
            assert_eq!(*scroll, 0);
        }
        _ => panic!("应处于 HelpSearch"),
    }
    let viewer = state.active_tab().viewer.as_ref().unwrap();
    assert_eq!(
        viewer.query.as_deref(),
        Some("keep"),
        "不得误写 viewer.query"
    );
    assert_eq!(viewer.match_line, 7, "不得误写 viewer.match_line");

    // Enter 提交：定位首个匹配行并记录 current。
    assert!(help_mode_key(
        &mut mode,
        key(KeyCode::Enter),
        10,
        &mut count
    ));
    let first = match &mode {
        InputMode::HelpView {
            scroll,
            search,
            current,
            ..
        } => {
            assert_eq!(search.as_deref(), Some("导航"));
            assert_eq!(*current, Some(*scroll), "提交后当前匹配=首个匹配行");
            let idx = current.expect("应有匹配");
            assert!(help_lines()[idx].contains("导航"));
            idx
        }
        _ => panic!("提交后应回 HelpView"),
    };

    // j/k 滚动保留搜索与当前匹配（不丢高亮）。
    let scroll_before = match &mode {
        InputMode::HelpView { scroll, .. } => *scroll,
        _ => unreachable!(),
    };
    help_mode_key(&mut mode, key(KeyCode::Char('j')), 10, &mut count);
    match &mode {
        InputMode::HelpView {
            scroll,
            search,
            current,
            ..
        } => {
            assert_eq!(*scroll, scroll_before + 1);
            assert_eq!(search.as_deref(), Some("导航"));
            assert_eq!(*current, Some(first));
        }
        _ => unreachable!(),
    }

    // n 循环到下一个匹配并同步 current；N 回到上一个。
    help_mode_key(&mut mode, key(KeyCode::Char('n')), 10, &mut count);
    let next = match &mode {
        InputMode::HelpView {
            scroll, current, ..
        } => {
            assert_eq!(*current, Some(*scroll), "n 同步滚动与当前匹配");
            current.expect("下一个匹配")
        }
        _ => unreachable!(),
    };
    assert_ne!(next, first, "help.txt 中 导航 有多个匹配行");
    assert!(help_lines()[next].contains("导航"));
    help_mode_key(&mut mode, key(KeyCode::Char('N')), 10, &mut count);
    match &mode {
        InputMode::HelpView {
            scroll, current, ..
        } => {
            assert_eq!(*current, Some(first), "N 回到上一个匹配");
            assert_eq!(*scroll, first);
        }
        _ => unreachable!(),
    }

    // Esc 从 HelpSearch 返回并清除搜索态/高亮。
    help_mode_key(&mut mode, key(KeyCode::Char('/')), 10, &mut count);
    for ch in "zzz".chars() {
        help_mode_key(&mut mode, key(KeyCode::Char(ch)), 10, &mut count);
    }
    help_mode_key(&mut mode, key(KeyCode::Esc), 10, &mut count);
    assert!(matches!(
        mode,
        InputMode::HelpView {
            search: None,
            current: None,
            ..
        }
    ));

    // 空查询提交同样清除搜索态。
    help_mode_key(&mut mode, key(KeyCode::Char('/')), 10, &mut count);
    help_mode_key(&mut mode, key(KeyCode::Char(' ')), 10, &mut count);
    help_mode_key(&mut mode, key(KeyCode::Enter), 10, &mut count);
    assert!(matches!(
        mode,
        InputMode::HelpView {
            search: None,
            current: None,
            ..
        }
    ));

    // q 关闭帮助回 Normal。
    help_mode_key(&mut mode, key(KeyCode::Char('q')), 10, &mut count);
    assert!(matches!(mode, InputMode::Normal));
}

#[test]
fn help_ux_4_match_ranges_case_insensitive_and_unicode() {
    assert_eq!(
        help_match_ranges("Alpha beta ALPHA", "alpha"),
        vec![(0, 5), (11, 16)]
    );
    // 中文按字节边界返回原始区间。
    let line = "进入目录/归档";
    let ranges = help_match_ranges(line, "目录");
    assert_eq!(ranges.len(), 1);
    let (s, e) = ranges[0];
    assert_eq!(&line[s..e], "目录");
    assert!(help_match_ranges(line, "  ").is_empty());
}

#[test]
fn help_vim_1_gg_and_g_navigate_top_bottom() {
    let mut count = None;
    let key = |code: KeyCode| KeyEvent::new(code, KeyModifiers::NONE);
    let total = help_lines().len();
    let mut mode = InputMode::HelpView {
        scroll: 30,
        search: None,
        current: None,
        g_pending: false,
    };
    // 单个 g 待决，不移动。
    help_mode_key(&mut mode, key(KeyCode::Char('g')), 10, &mut count);
    match &mode {
        InputMode::HelpView {
            scroll, g_pending, ..
        } => {
            assert_eq!(*scroll, 30);
            assert!(*g_pending);
        }
        _ => panic!("应仍在 HelpView"),
    }
    // 其它键取消待决并按原语义执行（j 下移 1）。
    help_mode_key(&mut mode, key(KeyCode::Char('j')), 10, &mut count);
    match &mode {
        InputMode::HelpView {
            scroll, g_pending, ..
        } => {
            assert_eq!(*scroll, 31);
            assert!(!*g_pending);
        }
        _ => panic!("应仍在 HelpView"),
    }
    // gg 到顶部。
    help_mode_key(&mut mode, key(KeyCode::Char('g')), 10, &mut count);
    help_mode_key(&mut mode, key(KeyCode::Char('g')), 10, &mut count);
    match &mode {
        InputMode::HelpView { scroll, .. } => assert_eq!(*scroll, 0, "gg 到顶"),
        _ => panic!("应仍在 HelpView"),
    }
    // G 到底屏：总行数 - 视口高度（末行可见）。
    help_mode_key(&mut mode, key(KeyCode::Char('G')), 10, &mut count);
    match &mode {
        InputMode::HelpView { scroll, .. } => {
            assert_eq!(*scroll, total - 10, "G 到底屏")
        }
        _ => panic!("应仍在 HelpView"),
    }
    // 视口大于总行数：钳到 0。
    help_mode_key(&mut mode, key(KeyCode::Char('G')), 10000, &mut count);
    match &mode {
        InputMode::HelpView { scroll, .. } => assert_eq!(*scroll, 0),
        _ => panic!("应仍在 HelpView"),
    }
    // g 待决时 Esc 仅取消待决，不退出帮助。
    help_mode_key(&mut mode, key(KeyCode::Char('g')), 10, &mut count);
    help_mode_key(&mut mode, key(KeyCode::Esc), 10, &mut count);
    match &mode {
        InputMode::HelpView { g_pending, .. } => assert!(!*g_pending),
        _ => panic!("Esc 在 g 待决时应只取消待决"),
    }
}

#[test]
fn help_vim_3_esc_clears_search_then_exits() {
    let mut count = None;
    let key = |code: KeyCode| KeyEvent::new(code, KeyModifiers::NONE);
    let mut mode = InputMode::HelpView {
        scroll: 5,
        search: Some("导航".to_owned()),
        current: Some(8),
        g_pending: false,
    };
    // 第一段 Esc：清搜索/当前匹配，保留滚动，仍在帮助。
    help_mode_key(&mut mode, key(KeyCode::Esc), 10, &mut count);
    match &mode {
        InputMode::HelpView {
            scroll,
            search,
            current,
            ..
        } => {
            assert_eq!(*scroll, 5, "保留滚动位置");
            assert!(search.is_none());
            assert!(current.is_none());
        }
        _ => panic!("第一次 Esc 不应退出帮助"),
    }
    // 第二段 Esc：返回列表。
    help_mode_key(&mut mode, key(KeyCode::Esc), 10, &mut count);
    assert!(matches!(mode, InputMode::Normal));
    // q 在有搜索时仍直接返回。
    let mut mode = InputMode::HelpView {
        scroll: 5,
        search: Some("导航".to_owned()),
        current: Some(8),
        g_pending: false,
    };
    help_mode_key(&mut mode, key(KeyCode::Char('q')), 10, &mut count);
    assert!(matches!(mode, InputMode::Normal));
    // HelpSearch 的 Esc 取消输入并清搜索态。
    let mut mode = InputMode::HelpSearch {
        input: "abc".to_owned(),
        scroll: 2,
    };
    help_mode_key(&mut mode, key(KeyCode::Esc), 10, &mut count);
    match &mode {
        InputMode::HelpView {
            scroll,
            search,
            current,
            ..
        } => {
            assert_eq!(*scroll, 2);
            assert!(search.is_none() && current.is_none());
        }
        _ => panic!("HelpSearch Esc 应回 HelpView"),
    }
}

#[test]
fn feat4_help_close_preserves_list_state() {
    // 关闭后返回原列表，光标/滚动不变（帮助状态仅模式局部）。
    let (_tmp, mut state) = make_state(3);
    state.active_tab_mut().cursor = 2;
    let mode = InputMode::HelpView {
        scroll: 5,
        search: None,
        current: None,
        g_pending: false,
    };
    let backend = ratatui::backend::TestBackend::new(80, 10);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render(frame, &state, &mode, None))
        .unwrap();
    // "关闭"= 丢弃模式状态回到 Normal；tab 状态从未被触碰。
    assert_eq!(state.active_tab().cursor, 2);
    terminal
        .draw(|frame| render(frame, &state, &InputMode::Normal, None))
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    let row1: String = (0..80u16)
        .map(|x| buffer[(x, 3)].symbol())
        .collect::<String>();
    assert!(row1.contains("f00"), "列表恢复: {row1}");
    assert_eq!(state.active_tab().cursor, 2, "光标不变");
}

#[test]
fn m21e8_jump_key_two_stage_esc_and_vim_ops() {
    // ACCEPTANCE §20 M21-E8：输入即搜索（默认搜索态）；Esc→Normal（清
    // 输入，j/k/gg/G/l Vim 操作），再 Esc 关闭；Normal 态可打印字符回
    // 搜索态。jump_key 为 run 循环同一处理函数（可测抽取）。
    let key = |code: KeyCode| KeyEvent::new(code, KeyModifiers::NONE);
    let mut normal = false;
    let mut g_pending = None;
    let mut input = String::new();
    let mut cursor = 0usize;
    let visible = 3usize;

    // 搜索态：输入 "p" → input 累积、cursor 归零。
    jump_key(
        &mut normal,
        &mut g_pending,
        &mut input,
        &mut cursor,
        visible,
        &key(KeyCode::Char('p')),
    );
    assert_eq!(input, "p");
    assert!(!normal);

    // Esc → Normal（清输入），再 Esc → 关闭。
    assert!(matches!(
        jump_key(
            &mut normal,
            &mut g_pending,
            &mut input,
            &mut cursor,
            visible,
            &key(KeyCode::Esc)
        ),
        JumpKey::Continue
    ));
    assert!(normal, "Esc 进入 Normal 态");
    assert!(input.is_empty(), "Esc 清除筛选");
    assert!(matches!(
        jump_key(
            &mut normal,
            &mut g_pending,
            &mut input,
            &mut cursor,
            visible,
            &key(KeyCode::Esc)
        ),
        JumpKey::Close
    ));
    // Close 后 run 循环丢弃模式；继续用同一 Normal 态验证 Vim 操作。

    // Normal 态：gg 落顶（先待决后落）、G 落尾、j/k 移动、l 选定。
    cursor = 1;
    jump_key(
        &mut normal,
        &mut g_pending,
        &mut input,
        &mut cursor,
        visible,
        &key(KeyCode::Char('g')),
    );
    assert!(g_pending.is_some(), "首按 g 待决");
    jump_key(
        &mut normal,
        &mut g_pending,
        &mut input,
        &mut cursor,
        visible,
        &key(KeyCode::Char('g')),
    );
    assert_eq!(cursor, 0, "gg 落顶");
    jump_key(
        &mut normal,
        &mut g_pending,
        &mut input,
        &mut cursor,
        visible,
        &key(KeyCode::Char('G')),
    );
    assert_eq!(cursor, 2, "G 落尾");
    jump_key(
        &mut normal,
        &mut g_pending,
        &mut input,
        &mut cursor,
        visible,
        &key(KeyCode::Char('k')),
    );
    assert_eq!(cursor, 1, "k 上移");
    assert!(matches!(
        jump_key(
            &mut normal,
            &mut g_pending,
            &mut input,
            &mut cursor,
            visible,
            &key(KeyCode::Char('l'))
        ),
        JumpKey::Select
    ));

    // Normal 态可打印字符 → 回搜索态（携带字符）。
    jump_key(
        &mut normal,
        &mut g_pending,
        &mut input,
        &mut cursor,
        visible,
        &key(KeyCode::Char('x')),
    );
    assert!(!normal, "字符回搜索态");
    assert_eq!(input, "x");
}

#[test]
fn m21e8_cd_and_file_open_record_visits() {
    // 记录补全（M21-E8）：:cd 进入目录 → ('L',dir) 登记；打开文件 →
    // ('F',file) 登记；collect_session_records 只对 'L' 去重（文件不进
    // 目录历史，登记仅为测试观察态）。
    let tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join("sub")).unwrap();
    fs::write(tmp.path().join("doc.txt"), "x").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());

    // :cd sub → 目录实时记录（:cd 相对路径相对进程 CWD，用绝对路径）。
    let cd_target = format!("cd {}", tmp.path().join("sub").display());
    exec_command_impl(&mut state, &cd_target).unwrap();
    let sub = tmp.path().join("sub").to_string_lossy().replace('\\', "/");
    assert!(
        state.live_recorded.contains_key(&(0, 'L', sub.clone())),
        ":cd 进入应记录目录: {:?}",
        state.live_recorded
    );

    // 打开文件（record_file_open 为 opener Ok 路径共用体）→ 文件记录。
    let doc = tmp.path().join("doc.txt");
    record_file_open(&mut state, 0, &doc);
    let doc_s = doc.to_string_lossy().replace('\\', "/");
    assert!(
        state.live_recorded.contains_key(&(0, 'F', doc_s)),
        "打开文件应记录 file 访问: {:?}",
        state.live_recorded
    );
    // 文件记录不参与目录历史去重（collect 仍含 sub?——sub 已实时记录，
    // 去重后不在；此处验证 collect 不因 'F' 键误删目录条目）。
    let records = collect_session_records(&state);
    assert!(
        !records.iter().any(|r| r.path.ends_with("doc.txt")),
        "文件不在目录历史刷写中"
    );
}

#[test]
fn m252_jump_to_file_semantics_locates_cursor() {
    // M25-2：`'<char>` 命中文件条目 → 父目录 cd + 光标定位（jump_to
    // M8-12 语义；纯 fixture，不触 frecency 存储）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("target.txt"), "T").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let entry = crate::frecency::ScoredEntry {
        path: tmp
            .path()
            .join("target.txt")
            .to_string_lossy()
            .replace('\\', "/"),
        topic: "file".to_owned(),
        keyword: "t".to_owned(),
        score: 9.0,
        grade: crate::frecency::Grade::None,
        last_visit: 0,
    };
    let m = jump_to(&mut state, &entry).expect("文件跳转成功");
    assert!(m.contains("定位"), "msg: {m}");
    assert_eq!(state.active_tab().cursor, 0, "定位到 target.txt");
    let expected_parent = tmp.path().to_string_lossy().replace('\\', "/");
    assert_eq!(
        state
            .active_tab()
            .location
            .base_dir()
            .to_string_lossy()
            .replace('\\', "/"),
        expected_parent,
        "cd 到父目录"
    );
}

#[test]
fn m991_narrow_screen_shows_focused_right_pane() {
    let left = TempDir::new().unwrap();
    let right = TempDir::new().unwrap();
    fs::write(right.path().join("right.txt"), "R").unwrap();
    let mut state = AppState::new(Tab::from_physical(left.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(right.path(), Config::default()).unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    // NARROW-LAYOUT：单栏是 [ui] layout = single 选项；窄屏默认双栏。
    state.config.ui.layout = Some("single".to_owned());
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(60, 20)).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut text = String::new();
    for y in 0..20u16 {
        for x in 0..60u16 {
            text.push_str(buf[(x, y)].symbol());
        }
    }
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(compact.contains("[右]"), "{compact}");
    assert!(compact.contains("right.txt"), "{compact}");
}

#[test]
fn m991_narrow_long_path_keeps_side_prefix() {
    // 长路径触发尾部裁剪时，窄屏侧别前缀 [右] 不得被裁掉。
    let left = TempDir::new().unwrap();
    let right = TempDir::new().unwrap();
    let mut dir = right.path().to_path_buf();
    for i in 0..3 {
        dir = dir.join(format!("long_narrow_segment_{i}"));
    }
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("right.txt"), "R").unwrap();
    let mut state = AppState::new(Tab::from_physical(left.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(&dir, Config::default()).unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    state.config.ui.layout = Some("single".to_owned());
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(60, 20)).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let text: String = (0..20u16)
        .map(|y| {
            (0..60u16)
                .map(|x| buf[(x, y)].symbol().to_owned())
                .collect::<String>()
        })
        .collect();
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(
        compact.contains("[右]"),
        "长路径下侧别前缀应保留: {compact}"
    );
    assert!(compact.contains("right.txt"), "{compact}");
}

#[test]
fn m992_narrow_detail_mode_shows_second_line() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("big.txt"), vec![b'x'; 4096]).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.config.ui.narrow_list_mode = "detail".to_owned();
    state.config.ui.layout = Some("single".to_owned());
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(60, 20)).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut text = String::new();
    for y in 0..20u16 {
        for x in 0..60u16 {
            text.push_str(buf[(x, y)].symbol());
        }
    }
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(compact.contains("4.0K"), "第二行应显示大小: {compact}");
    assert!(compact.contains('·'), "第二行分隔符: {compact}");
}

#[test]
fn narrow_layout_default_dual_filename_only() {
    // NARROW-LAYOUT：默认窄屏仍双栏，仅显示文件名（隐藏属性/状态列与侧别前缀）。
    let left = TempDir::new().unwrap();
    let right = TempDir::new().unwrap();
    fs::write(left.path().join("left-name.txt"), vec![b'x'; 4096]).unwrap();
    fs::write(right.path().join("right-name.txt"), vec![b'y'; 4096]).unwrap();
    let mut state = AppState::new(Tab::from_physical(left.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(right.path(), Config::default()).unwrap();
    assert_eq!(state.config.ui.layout(), crate::config::LayoutMode::Dual);
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(60, 20)).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let rows: Vec<String> = (0..20u16)
        .map(|y| {
            (0..60u16)
                .map(|x| buf[(x, y)].symbol().to_owned())
                .collect::<String>()
        })
        .collect();
    let left_row = rows
        .iter()
        .find(|line| line.contains("left-name.txt"))
        .unwrap_or_else(|| panic!("左栏条目应可见: {rows:?}"));
    let right_row = rows
        .iter()
        .find(|line| line.contains("right-name.txt"))
        .unwrap_or_else(|| panic!("右栏条目应可见（窄屏默认双栏）: {rows:?}"));
    assert!(!left_row.contains("4.0K"), "窄屏仅文件名: {left_row:?}");
    assert!(!right_row.contains("4.0K"), "窄屏仅文件名: {right_row:?}");
    let all: String = rows.concat();
    assert!(
        !all.contains("[左]") && !all.contains("[右]"),
        "双栏无侧别前缀"
    );
}

#[test]
fn narrow_layout_zl_toggles_and_persists() {
    // NARROW-LAYOUT：zl 绑定 ToggleLayout；切换 single/dual 并写回 config.toml。
    use crate::config::LayoutMode;
    use crate::keymap::{Action, Key, Keymap};
    assert_eq!(
        Action::from_name("toggle_layout"),
        Some(Action::ToggleLayout)
    );
    let map = Keymap::default_map();
    assert_eq!(
        map.lookup(&[
            Key::plain(KeyCode::Char('z')),
            Key::plain(KeyCode::Char('l')),
        ]),
        Some(Action::ToggleLayout),
        "zl 默认绑定 ToggleLayout"
    );
    let tmp = TempDir::new().unwrap();
    let cwd = TempDir::new().unwrap();
    let cfg_path = tmp.path().join("config.toml");
    fs::write(
        &cfg_path,
        "[ui]\ntheme = \"gruvbox-dark\"\n[preview]\npdf_image_pages = 1\n",
    )
    .unwrap();
    let mut state = AppState::new(Tab::from_physical(cwd.path(), Config::default()).unwrap());
    let mut msg = None;
    crate::app::keys::toggle_layout_and_persist(&mut state, &mut msg, &cfg_path);
    assert_eq!(state.config.ui.layout(), LayoutMode::Single);
    assert_eq!(msg.as_deref(), Some("layout: single"));
    let text = fs::read_to_string(&cfg_path).unwrap();
    assert!(text.contains("layout = \"single\""));
    assert!(text.contains("theme = \"gruvbox-dark\""));
    assert!(text.contains("[preview]"));
    let parsed: Config = toml::from_str(&text).unwrap();
    assert_eq!(parsed.ui.layout.as_deref(), Some("single"));

    msg = None;
    crate::app::keys::toggle_layout_and_persist(&mut state, &mut msg, &cfg_path);
    assert_eq!(state.config.ui.layout(), LayoutMode::Dual);
    assert_eq!(msg.as_deref(), Some("layout: dual"));

    // 从 preview-right 等非 single 布局切换也进入 single。
    state.config.ui.layout = Some("preview-right".to_owned());
    msg = None;
    crate::app::keys::toggle_layout_and_persist(&mut state, &mut msg, &cfg_path);
    assert_eq!(state.config.ui.layout(), LayoutMode::Single);

    // 写盘失败保留运行时切换并提示。
    let blocker = tmp.path().join("blocker");
    fs::write(&blocker, "x").unwrap();
    let bad_path = blocker.join("config.toml");
    msg = None;
    crate::app::keys::toggle_layout_and_persist(&mut state, &mut msg, &bad_path);
    assert_eq!(state.config.ui.layout(), LayoutMode::Dual);
    assert!(
        msg.as_deref().is_some_and(|m| m.contains("配置保存失败")),
        "msg: {msg:?}"
    );
}

#[test]
fn m993_tiny_terminal_shows_hint() {
    let tmp = TempDir::new().unwrap();
    let state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(20, 4)).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut text = String::new();
    for y in 0..4u16 {
        for x in 0..20u16 {
            text.push_str(buf[(x, y)].symbol());
        }
    }
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(compact.contains("终端过小"), "{compact}");
}

#[test]
fn m994_icons_false_uses_plain_text_markers() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.config.ui.icons = false;
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 20)).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut text = String::new();
    for y in 0..20u16 {
        for x in 0..80u16 {
            text.push_str(buf[(x, y)].symbol());
        }
    }
    assert!(text.contains("[F]"), "纯文本图标标记: {text}");
}

#[test]
fn m1021_sort_size_refills_lazy_attrs() {
    let tmp = TempDir::new().unwrap();
    let mut expected: Vec<(String, u64)> = Vec::new();
    for i in 0..120u64 {
        let name = format!("f{i:03}.dat");
        let size = ((i * 37) % 101) * 64 + 1;
        fs::write(tmp.path().join(&name), vec![b'x'; size as usize]).unwrap();
        expected.push((name, size));
    }
    expected.sort_by_key(|(_, s)| *s);
    let cfg = Config::default();
    assert!(cfg.ui.lazy_attrs);
    let mut tab = Tab::from_physical(tmp.path(), cfg.clone()).unwrap();
    // 模拟 lazy_attrs 首屏：全部属性为 0（测试态加载器不置零，故手动还原）。
    for item in &mut tab.entries {
        item.size = 0;
        item.mtime = 0;
        item.perm.clear();
    }
    tab.apply_sort_multi(
        vec![crate::tab::SortSpec {
            field: crate::tab::SortField::Size,
            desc: false,
        }],
        cfg,
    );
    let got: Vec<(&str, u64)> = tab
        .entries
        .iter()
        .map(|e| (e.name.as_str(), e.size))
        .collect();
    let want: Vec<(&str, u64)> = expected.iter().map(|(n, s)| (n.as_str(), *s)).collect();
    assert_eq!(got, want, "size 排序须基于补齐后的真实大小");
}

#[test]
fn m1021_sort_mtime_refills_lazy_attrs_on_focused_pane() {
    let tmp = TempDir::new().unwrap();
    let mut expected: Vec<(String, u64)> = Vec::new();
    for i in 0..30u64 {
        let name = format!("r{i:02}.dat");
        let path = tmp.path().join(&name);
        fs::write(&path, vec![b'x'; (i + 1) as usize]).unwrap();
        let t = 1_700_000_000 + i * 60;
        let modified = std::time::UNIX_EPOCH + std::time::Duration::from_secs(t);
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(modified)
            .unwrap();
        expected.push((name, t));
    }
    expected.sort_by_key(|(_, t)| *t);
    let cfg = Config::default();
    let mut tab = Tab::from_physical(tmp.path(), cfg.clone()).unwrap();
    tab.right = crate::tab::Pane::from_physical(tmp.path(), cfg.clone()).unwrap();
    tab.focus = crate::tab::Focus::Right;
    for item in &mut tab.right.entries {
        item.size = 0;
        item.mtime = 0;
        item.perm.clear();
    }
    tab.apply_sort_multi_focused(
        vec![crate::tab::SortSpec {
            field: crate::tab::SortField::Mtime,
            desc: false,
        }],
        cfg,
    );
    let got: Vec<(&str, u64)> = tab
        .right
        .entries
        .iter()
        .map(|e| (e.name.as_str(), e.mtime))
        .collect();
    let want: Vec<(&str, u64)> = expected.iter().map(|(n, t)| (n.as_str(), *t)).collect();
    assert_eq!(got, want, "右 pane 按 mtime 排序须基于补齐后的真实时间");
}

#[test]
fn m1071_viewer_goto_bottom_uses_synced_md_line_count() {
    let tmp = TempDir::new().unwrap();
    let mut tab = Tab::from_physical(tmp.path(), Config::default()).unwrap();
    tab.viewer = Some(crate::tab::ViewerState {
        scroll: 0,
        line_count: 50, // MD 渲染后的样式行数（由 run 循环同步）
        total_lines: 50,
        query: None,
        match_line: 0,
        hex: false,
        page: 0,
        path: Some(tmp.path().join("doc.md")),

        g_pending: None,
        z_pending: false,
        zoom: false,
        visual: None,
        y_pending: false,
    });
    tab.viewer_goto(false, 10);
    assert_eq!(tab.viewer.as_ref().unwrap().scroll, 40, "G 应到末屏");
}

#[test]
fn m118_tabnew_clones_view_without_transients() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "a").unwrap();
    let mut tab = crate::tab::Tab::from_physical(tmp.path(), Config::default()).unwrap();
    tab.cursor = 0;
    tab.scroll = 0;
    tab.tags.insert("a.txt".to_owned());
    tab.visual = Some(0);
    let cloned = tab.cloned_view();
    assert_eq!(cloned.location, tab.location);
    assert_eq!(cloned.cursor, tab.cursor);
    assert_eq!(cloned.scroll, tab.scroll);
    assert!(cloned.tags.is_empty());
    assert!(cloned.visual.is_none());
}

#[test]
fn m118_esc_clears_focused_selection() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "a").unwrap();
    let mut tab = crate::tab::Tab::from_physical(tmp.path(), Config::default()).unwrap();
    tab.tags.insert("a.txt".to_owned());
    tab.visual = Some(0);
    tab.right.tags.insert("a.txt".to_owned());
    tab.clear_selection_focused();
    assert!(tab.tags.is_empty() && tab.visual.is_none());
    assert_eq!(tab.right.tags.len(), 1, "另一栏不受影响");
    tab.focus = crate::tab::Focus::Right;
    tab.clear_selection_focused();
    assert!(tab.right.tags.is_empty());
}

#[test]
fn m118_paste_conflict_hotkeys() {
    for (name, key) in [
        ("rename", 'r'),
        ("numbered rename", 'n'),
        ("skip", 's'),
        ("skip all", 'S'),
        ("append the tail", 'a'),
        ("overwrite", 'o'),
        ("overwrite all", 'O'),
    ] {
        assert_eq!(crate::app::exec::paste_conflict_hotkey(name), Some(key));
    }
}

#[test]
fn m118_tab_keys_bound() {
    let keymap = crate::keymap::Keymap::default_map();
    use crate::keymap::{Action, Key};
    assert_eq!(
        keymap.lookup(&[
            Key::plain(ratatui::crossterm::event::KeyCode::Char('g')),
            Key::plain(ratatui::crossterm::event::KeyCode::Char('n'))
        ]),
        Some(Action::TabNew)
    );
    assert_eq!(
        keymap.lookup(&[
            Key::plain(ratatui::crossterm::event::KeyCode::Char('g')),
            Key::plain(ratatui::crossterm::event::KeyCode::Char('c'))
        ]),
        Some(Action::TabClose)
    );
}

#[test]
fn imezoom2_sync_refresh_applies_hidden_change_immediately() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join(".hidden"), "h").unwrap();
    fs::write(tmp.path().join("visible"), "v").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    assert!(
        !state
            .active_tab()
            .entries
            .iter()
            .any(|i| i.name == ".hidden"),
        "初始隐藏文件不可见"
    );
    state.config.show_hidden = true;
    crate::app::jobs::refresh_tab_panes_sync(&mut state, 0);
    assert!(
        state
            .active_tab()
            .entries
            .iter()
            .any(|i| i.name == ".hidden"),
        "同步刷新后立即含隐藏文件"
    );
    state.config.show_hidden = false;
    crate::app::jobs::refresh_tab_panes_sync(&mut state, 0);
    assert!(
        !state
            .active_tab()
            .entries
            .iter()
            .any(|i| i.name == ".hidden"),
        "同步刷新后立即排除隐藏文件"
    );
}

#[test]
fn imezoom2_hidden_toggle_keeps_cursor_on_new_entries() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join(".hidden"), "h").unwrap();
    fs::write(tmp.path().join("visible"), "v").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|i| i.name == "visible")
        .unwrap();
    state.active_tab_mut().cursor = idx;
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    for key in ['z', 'a'] {
        press_msg(
            &mut state,
            &mut input,
            &mut msg,
            KeyCode::Char(key),
            KeyModifiers::NONE,
        );
    }
    let tab = state.active_tab();
    let name = tab
        .focused_entries()
        .get(tab.focused_cursor())
        .map(|i| i.name.clone());
    assert_eq!(name.as_deref(), Some("visible"), "切换后光标跟随原文件");
}

#[test]
fn fix_right_h_uses_right_sort_not_left_sort() {
    // FIX-RIGHT-H 回归：左栏 Size desc、右栏默认名称序；右栏聚焦进入子目录
    // 再按 h 返回，右栏条目必须仍按右栏名称序，不能被左栏排序重排，也不能
    // 把右栏路径压进左栏历史栈。
    let left = TempDir::new().unwrap();
    fs::write(left.path().join("left.txt"), "L").unwrap();
    let right = TempDir::new().unwrap();
    fs::create_dir(right.path().join("aaa_dir")).unwrap();
    fs::write(right.path().join("aaa_dir").join("inner.txt"), "x").unwrap();
    fs::create_dir(right.path().join("zzz_dir")).unwrap();
    fs::write(right.path().join("a_small.txt"), "1").unwrap();
    fs::write(right.path().join("z_big.txt"), "0123456789").unwrap();

    let mut state = AppState::new(Tab::from_physical(left.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(right.path(), Config::default()).unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    state.active_tab_mut().apply_sort_multi(
        vec![crate::tab::SortSpec {
            field: crate::tab::SortField::Size,
            desc: true,
        }],
        Config::default(),
    );
    assert!(
        state.active_tab().right.sort.is_none(),
        "右栏初始无自定义排序"
    );
    let left_history_before = state.active_tab().history.len();

    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    assert_eq!(
        state.active_tab().right.entries[0].name,
        "aaa_dir",
        "右栏初始名称序"
    );
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('l'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert!(
        matches!(&state.active_tab().right.location, Location::Physical(p) if p.ends_with("aaa_dir")),
        "右栏已进入 aaa_dir"
    );
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('h'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );

    let names: Vec<&str> = state
        .active_tab()
        .right
        .entries
        .iter()
        .map(|e| e.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec!["aaa_dir", "zzz_dir", "a_small.txt", "z_big.txt"],
        "右栏返回后保持自身名称序（左栏 Size desc 不得泄漏）"
    );
    assert_eq!(state.active_tab().right.cursor, 0, "光标回来源目录");
    assert!(state.active_tab().right.sort.is_none(), "右栏排序状态不变");
    assert_eq!(
        state.active_tab().history.len(),
        left_history_before,
        "右栏 h 不写左栏历史"
    );

    // 反向核对：右栏自身 Size desc、左栏切回 Name asc 后，右栏 h 仍按右栏
    // Size desc 重排（投影漏 sort 时会误用左栏 Name asc）。
    state.active_tab_mut().apply_sort_multi(
        vec![crate::tab::SortSpec {
            field: crate::tab::SortField::Name,
            desc: false,
        }],
        Config::default(),
    );
    state.active_tab_mut().right.apply_sort_multi(
        vec![crate::tab::SortSpec {
            field: crate::tab::SortField::Size,
            desc: true,
        }],
        &Config::default(),
    );
    assert_eq!(state.active_tab().right.entries[0].name, "aaa_dir");
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('l'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('h'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    let names: Vec<&str> = state
        .active_tab()
        .right
        .entries
        .iter()
        .map(|e| e.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec!["aaa_dir", "zzz_dir", "z_big.txt", "a_small.txt"],
        "右栏返回后保持自身 Size desc（左栏 Name asc 不得泄漏）"
    );
    assert_eq!(state.active_tab().right.cursor, 0);
}

#[test]
fn fix_right_h_count_walks_up_n_levels() {
    // 计数字段与共享 h 语义对齐：右栏 2h 连退两级。
    let left = TempDir::new().unwrap();
    let right = TempDir::new().unwrap();
    fs::create_dir_all(right.path().join("a").join("sub")).unwrap();
    let mut state = AppState::new(Tab::from_physical(left.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(right.path(), Config::default()).unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);

    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('l'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert!(
        matches!(&state.active_tab().right.location, Location::Physical(p) if p.ends_with("a"))
    );
    press(
        &mut state,
        &mut input,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('l'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert!(
        matches!(&state.active_tab().right.location, Location::Physical(p) if p.ends_with("sub")),
        "已进入两级子目录"
    );
    press(
        &mut state,
        &mut input,
        KeyCode::Char('2'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('h'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(
        state.active_tab().right.location,
        Location::Physical(right.path().to_path_buf()),
        "2h 连退两级回到右栏根目录"
    );
    assert_eq!(state.active_tab().right.cursor, 0, "光标落在来源目录");
}

#[test]
fn ux_fix_1218_preview_focus_wheel_scrolls_preview_content() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("long.txt");
    let body: String = (0..40).map(|i| format!("line {i}\n")).collect();
    fs::write(&file, body).unwrap();
    fs::write(tmp.path().join("other.txt"), "other\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().cursor = 0;
    state.active_tab_mut().toggle_view();
    state.active_tab_mut().preview_focus = true;
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().line_count, 40);
    let mut msg = None;
    let area = ratatui::layout::Rect::new(0, 0, 80, 24);
    let [_, _, right, _] =
        crate::app::render::pane_layout(area, crate::config::LayoutMode::Dual, true);
    let wheel_at = |kind: MouseEventKind, column: u16, row: u16| MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    };
    let preview_wheel = |kind: MouseEventKind| wheel_at(kind, right.x + 3, right.y + 3);
    // UX-FIX-1219：指针在预览区 → 滚动预览内容，不移动底层列表光标。
    handle_mouse(
        &mut state,
        &InputMode::Normal,
        &preview_wheel(MouseEventKind::ScrollDown),
        &mut msg,
        area,
    );
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().scroll, 1);
    assert_eq!(state.active_tab().cursor, 0, "不得移动底层列表光标");
    for _ in 0..100 {
        handle_mouse(
            &mut state,
            &InputMode::Normal,
            &preview_wheel(MouseEventKind::ScrollDown),
            &mut msg,
            area,
        );
    }
    assert_eq!(
        state.active_tab().viewer.as_ref().unwrap().scroll,
        39,
        "按行钳制到末行"
    );
    handle_mouse(
        &mut state,
        &InputMode::Normal,
        &preview_wheel(MouseEventKind::ScrollUp),
        &mut msg,
        area,
    );
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().scroll, 38);
    // 指针在列表区 → 只滚列表光标，不滚预览（即使预览获焦）。
    handle_mouse(
        &mut state,
        &InputMode::Normal,
        &wheel_at(MouseEventKind::ScrollDown, 5, 5),
        &mut msg,
        area,
    );
    assert_eq!(state.active_tab().cursor, 1, "列表区滚轮移动所在栏光标");
    assert_eq!(
        state.active_tab().viewer.as_ref().unwrap().scroll,
        38,
        "列表区滚轮不滚预览"
    );

    // frecency 预览区同样按指针滚预览内容而非底层列表。
    let mut fstate = frec_state_with(
        vec![crate::frecency::ScoredEntry {
            path: file.to_string_lossy().into_owned(),
            topic: "file".to_owned(),
            keyword: String::new(),
            score: 1.0,
            grade: crate::frecency::Grade::None,
            last_visit: 0,
        }],
        "",
    );
    {
        let pane = fstate.active_tab_mut().pane_frecency.as_mut().unwrap();
        pane.preview_focus = true;
        pane.preview_open = true;
        pane.preview_scroll = 0;
    }
    let focus = fstate.active_tab().focus;
    let fixed_side = fstate.config.preview.fixed_side;
    let (_, fprev) = crate::app::render::preview_layout_areas(area, focus, fixed_side);
    handle_mouse(
        &mut fstate,
        &InputMode::Normal,
        &wheel_at(MouseEventKind::ScrollDown, fprev.x + 3, fprev.y + 3),
        &mut msg,
        area,
    );
    assert_eq!(
        fstate
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .preview_scroll,
        1
    );
    assert_eq!(fstate.active_tab().cursor, 0, "底层列表光标不动");
}

#[test]
fn ux_fix_1218_esc_clear_filters_preserves_cursor_and_viewport() {
    let tmp = TempDir::new().unwrap();
    for i in 0..20 {
        fs::write(tmp.path().join(format!("a{i:02}.txt")), "").unwrap();
    }
    for i in 0..15 {
        fs::write(tmp.path().join(format!("b{i:02}.md")), "").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state
        .active_tab_mut()
        .apply_filter("*.txt", Config::default());
    assert_eq!(state.active_tab().entries.len(), 20);
    state.active_tab_mut().cursor = 10;
    state.active_tab_mut().scroll = 5;
    state.active_tab_mut().visual = Some(12);
    let target = state.active_tab().entries[10].name.clone();
    let visual_target = state.active_tab().entries[12].name.clone();
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Esc,
        KeyModifiers::NONE,
    );
    let tab = state.active_tab();
    assert!(tab.filter.is_none(), "glob 过滤已清空");
    assert_eq!(tab.entries.len(), 35, "回到完整列表");
    assert_eq!(tab.entries[tab.cursor].name, target, "高亮条目保持不变");
    assert_eq!(tab.scroll, 5, "视口相对位置保持（idx 10 - offset 5）");
    let _ = visual_target; // Esc 按既有规则先退出 Visual 选区
    assert!(!tab.on_parent_row);
}

#[test]
fn ux_fix_1219_esc_clears_committed_search_highlight() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("alpha.txt"), "a").unwrap();
    fs::write(tmp.path().join("beta.txt"), "b").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().search = Some(crate::tab::SearchState {
        query: "alpha".to_owned(),
    });
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Esc,
        KeyModifiers::NONE,
    );
    assert!(
        state.active_tab().search.is_none(),
        "Normal Esc 应清除已提交搜索 query/高亮"
    );

    // 预览已开启且有已提交搜索时，Esc 先清搜索并保留预览；再 Esc 关闭预览。
    state.active_tab_mut().toggle_view();
    state.active_tab_mut().search = Some(crate::tab::SearchState {
        query: "alpha".to_owned(),
    });
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Esc,
        KeyModifiers::NONE,
    );
    assert!(state.active_tab().search.is_none());
    assert!(state.active_tab().view_mode, "清搜索时不应顺手关闭预览");
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Esc,
        KeyModifiers::NONE,
    );
    assert!(!state.active_tab().view_mode, "第二次 Esc 关闭预览");
}

#[test]
fn ux_fix_1219_preview_search_esc_clears_query_before_closing() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("note.txt");
    fs::write(&file, "foo\nbar\nfoo again\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().toggle_view();
    state.active_tab_mut().preview_focus = true;
    state.active_tab_mut().viewer.as_mut().unwrap().query = Some("foo".to_owned());
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Esc,
        KeyModifiers::NONE,
    );
    assert!(
        state.active_tab().viewer.as_ref().unwrap().query.is_none(),
        "预览内搜索 Esc 先清 query/高亮"
    );
    assert!(state.active_tab().view_mode, "清高亮时保留预览");
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Esc,
        KeyModifiers::NONE,
    );
    assert!(!state.active_tab().view_mode, "再次 Esc 关闭预览");

    // frecency 预览焦点同样先清 query 再关闭。
    let mut fstate = frec_state_with(
        vec![crate::frecency::ScoredEntry {
            path: file.to_string_lossy().into_owned(),
            topic: "file".to_owned(),
            keyword: String::new(),
            score: 1.0,
            grade: crate::frecency::Grade::None,
            last_visit: 0,
        }],
        "",
    );
    {
        let pane = fstate.active_tab_mut().pane_frecency.as_mut().unwrap();
        pane.preview_focus = true;
        pane.preview_open = true;
        pane.preview_query = Some("foo".to_owned());
        pane.preview_scroll = 1;
    }
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    press_msg(
        &mut fstate,
        &mut input,
        &mut msg,
        KeyCode::Esc,
        KeyModifiers::NONE,
    );
    let pane = fstate.active_tab().pane_frecency.as_ref().unwrap();
    assert!(pane.preview_query.is_none());
    assert!(pane.preview_focus && pane.preview_open);
    press_msg(
        &mut fstate,
        &mut input,
        &mut msg,
        KeyCode::Esc,
        KeyModifiers::NONE,
    );
    assert!(
        !fstate
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .preview_open
    );
}

#[test]
fn ux_fix_1219_mouse_wheel_scrolls_pointer_pane_not_focus() {
    let left = TempDir::new().unwrap();
    let right = TempDir::new().unwrap();
    for n in ["a1.txt", "a2.txt", "a3.txt"] {
        fs::write(left.path().join(n), "x").unwrap();
    }
    for n in ["b1.txt", "b2.txt", "b3.txt"] {
        fs::write(right.path().join(n), "x").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(left.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(right.path(), Config::default()).unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Left;
    let area = ratatui::layout::Rect::new(0, 0, 80, 24);
    let [_, l, r, _] = pane_layout(area, crate::config::LayoutMode::Dual, false);
    let borders = state.config.ui.pane_borders;
    let li = left_list_area(borders, l);
    let ri = left_list_area(borders, r);
    let wheel = |kind: MouseEventKind, column: u16, row: u16| MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    };
    let mut msg = None;
    handle_mouse(
        &mut state,
        &InputMode::Normal,
        &wheel(MouseEventKind::ScrollDown, ri.x + 1, ri.y + 1),
        &mut msg,
        area,
    );
    assert_eq!(state.active_tab().right.cursor, 1, "右栏滚轮滚右栏");
    assert_eq!(state.active_tab().cursor, 0, "左栏焦点光标不动");
    handle_mouse(
        &mut state,
        &InputMode::Normal,
        &wheel(MouseEventKind::ScrollDown, li.x + 1, li.y + 1),
        &mut msg,
        area,
    );
    assert_eq!(state.active_tab().cursor, 1, "左栏滚轮滚左栏");
    // 预览布局（Single）下指针在预览区域滚动预览而非列表。
    state.config.ui.layout = Some("single".to_owned());
    state.active_tab_mut().focus = crate::tab::Focus::Left;
    state.active_tab_mut().cursor = 0;
    let file = left.path().join("a1.txt");
    fs::write(
        &file,
        (0..80).map(|i| format!("line {i}\n")).collect::<String>(),
    )
    .unwrap();
    state.active_tab_mut().refresh(Config::default()).unwrap();
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "a1.txt")
        .unwrap();
    state.active_tab_mut().cursor = idx;
    state.active_tab_mut().toggle_view();
    let mut scroll = state.active_tab().viewer.as_ref().unwrap().scroll;
    handle_mouse(
        &mut state,
        &InputMode::Normal,
        &wheel(MouseEventKind::ScrollDown, 3, 10),
        &mut msg,
        area,
    );
    assert_eq!(
        state.active_tab().viewer.as_ref().unwrap().scroll,
        scroll + 1,
        "Single 预览区滚轮滚动预览"
    );
    scroll = state.active_tab().viewer.as_ref().unwrap().scroll;
    assert_eq!(state.active_tab().cursor, idx, "底层列表光标不动");
    assert_eq!(scroll, 1);
}

#[test]
fn ux_fix_1219_mouse_wheel_live_find_list_and_preview_by_pointer() {
    let tmp = TempDir::new().unwrap();
    let a = tmp.path().join("a.txt");
    let b = tmp.path().join("b.txt");
    fs::write(&a, (0..60).map(|i| format!("a {i}\n")).collect::<String>()).unwrap();
    fs::write(&b, (0..60).map(|i| format!("b {i}\n")).collect::<String>()).unwrap();
    let lf = crate::state::LiveFindState::new_find_with(
        tmp.path().to_path_buf(),
        "".to_owned(),
        vec![
            crate::search::ResultItem {
                path: a.clone(),
                line: None,
                text: String::new(),
                size: 0,
            },
            crate::search::ResultItem {
                path: b.clone(),
                line: None,
                text: String::new(),
                size: 0,
            },
        ],
        false,
    );
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.live_find = Some(lf);
    state.live_find.as_mut().unwrap().preview_open = true;
    let mode = InputMode::LiveFind {
        normal: true,
        focus_viewer: false,
    };
    let area = ratatui::layout::Rect::new(0, 0, 120, 24);
    let focus = state.active_tab().focus;
    let (list_rect, preview_rect) = crate::app::render::preview_layout_areas(area, focus, false);
    let list_inner = crate::app::render::left_list_area(false, list_rect);
    let wheel = |kind: MouseEventKind, column: u16, row: u16| MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    };
    let mut msg = None;
    handle_mouse(
        &mut state,
        &mode,
        &wheel(
            MouseEventKind::ScrollDown,
            list_inner.x + 2,
            list_inner.y + 1,
        ),
        &mut msg,
        area,
    );
    assert_eq!(
        state.live_find.as_ref().unwrap().cursor,
        1,
        "结果列表滚轮移动光标"
    );
    assert_eq!(
        state.live_find.as_ref().unwrap().preview.path.as_deref(),
        Some(b.as_path()),
        "列表滚轮后预览跟随"
    );
    let before = state.live_find.as_ref().unwrap().preview.scroll;
    handle_mouse(
        &mut state,
        &mode,
        &wheel(
            MouseEventKind::ScrollDown,
            preview_rect.x + 2,
            preview_rect.y + 2,
        ),
        &mut msg,
        area,
    );
    assert_eq!(
        state.live_find.as_ref().unwrap().preview.scroll,
        before + 1,
        "预览区滚轮滚动预览内容"
    );
}

#[test]
fn zm_preview_focus_toggles_zoom_both_sides() {
    for focus in [crate::tab::Focus::Left, crate::tab::Focus::Right] {
        let tmp = TempDir::new().unwrap();
        fs::write(tmp.path().join("a.txt"), "hello\n").unwrap();
        let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
        state.active_tab_mut().focus = focus;
        state.active_tab_mut().view_mode = true;
        state.active_tab_mut().viewer = Some(Default::default());
        state.active_tab_mut().preview_focus = true;
        let mut input = InputState::default();
        let mut msg = None;
        handle_key(
            &mut state,
            &mut input,
            &mut msg,
            KeyEvent::new(KeyCode::Char('z'), KeyModifiers::NONE),
            23,
        );
        handle_key(
            &mut state,
            &mut input,
            &mut msg,
            KeyEvent::new(KeyCode::Char('M'), KeyModifiers::NONE),
            23,
        );
        assert!(
            state.active_tab().viewer.as_ref().unwrap().zoom,
            "focus={focus:?} msg={msg:?}"
        );
    }
}

#[test]
fn pending_keys_label_covers_normal_viewer_and_frecency() {
    // PENDING-KEYS：全局统一——列表、预览区、frecency 与选择器都显示待决前缀。
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut input = InputState::default();
    let mut mode = InputMode::Normal;
    assert_eq!(pending_keys_label(&state, &input, &mode), None);
    // 目录列表：计数 + 前缀。
    input.count = Some(3);
    input
        .seq
        .push(crate::keymap::Key::plain(KeyCode::Char('d')));
    assert_eq!(
        pending_keys_label(&state, &input, &mode).as_deref(),
        Some("3d")
    );
    input.seq.clear();
    input.count = None;
    // 预览区焦点：z / 3g。
    state.active_tab_mut().viewer = Some(Default::default());
    state.active_tab_mut().preview_focus = true;
    state.active_tab_mut().viewer.as_mut().unwrap().z_pending = true;
    assert_eq!(
        pending_keys_label(&state, &input, &mode).as_deref(),
        Some("z")
    );
    {
        let v = state.active_tab_mut().viewer.as_mut().unwrap();
        v.z_pending = false;
        v.g_pending = Some(1);
    }
    // 默认计数 1 与 vim showcmd 一致显示 `g`，不是 `1g`。
    assert_eq!(
        pending_keys_label(&state, &input, &mode).as_deref(),
        Some("g")
    );
    state.active_tab_mut().viewer.as_mut().unwrap().g_pending = Some(3);
    assert_eq!(
        pending_keys_label(&state, &input, &mode).as_deref(),
        Some("3g")
    );
    // frecency 面板。
    let mut state = frec_state_with(Vec::new(), "");
    state
        .active_tab_mut()
        .pane_frecency
        .as_mut()
        .unwrap()
        .d_pending = true;
    assert_eq!(
        pending_keys_label(&state, &input, &mode).as_deref(),
        Some("d")
    );
    // 跳转选择器自带 g 待决（含计数）。
    mode = InputMode::JumpSelect {
        input: String::new(),
        cursor: 0,
        entries: Vec::new(),
        kind: JumpKind::Unified,
        normal: true,
        g_pending: Some(2),
    };
    assert_eq!(
        pending_keys_label(&state, &input, &mode).as_deref(),
        Some("2g")
    );
}

#[test]
fn list_count_jump_keeps_viewport_sticky() {
    // LIST-CONTRACT §2.2：NG 只移动光标；光标在视口内时列表不滚动，
    // 不得把第 N 项顶到首行。
    let tmp = TempDir::new().unwrap();
    for i in 0..11 {
        fs::write(tmp.path().join(format!("f{i:02}.txt")), "x").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut input = InputState::default();
    let mut msg = None;
    for c in ['5', 'G'] {
        handle_key(
            &mut state,
            &mut input,
            &mut msg,
            KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE),
            23,
        );
    }
    assert_eq!(state.active_tab().cursor, 4, "5G 到第 5 项");
    assert_eq!(state.active_tab().scroll, 0, "11 项全可见时不滚动");
    // 5gg 走 ToTop 计数分支，同样不得把第 5 项顶到首行。
    state.active_tab_mut().cursor = 0;
    state.active_tab_mut().scroll = 0;
    for c in ['5', 'g', 'g'] {
        handle_key(
            &mut state,
            &mut input,
            &mut msg,
            KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE),
            23,
        );
    }
    assert_eq!(state.active_tab().cursor, 4, "5gg 到第 5 项");
    assert_eq!(state.active_tab().scroll, 0, "5gg 不置顶");
}

#[test]
fn preview_focus_count_gg_and_g_jump_to_line() {
    // LIST-CONTRACT §2.2：查看器 Ngg / NG 按行号跳转（G 的早分支要消费计数）。
    let tmp = TempDir::new().unwrap();
    let body: String = (0..200).map(|i| format!("line {i}\n")).collect();
    fs::write(tmp.path().join("a.txt"), body).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().view_mode = true;
    state.active_tab_mut().preview_focus = true;
    state.active_tab_mut().viewer = Some(Default::default());
    state.active_tab_mut().viewer.as_mut().unwrap().line_count = 200;
    let mut input = InputState::default();
    let mut msg = None;
    let press =
        |state: &mut AppState, input: &mut InputState, msg: &mut Option<String>, c: char| {
            handle_key(
                state,
                input,
                msg,
                KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE),
                23,
            );
        };
    for c in ['7', 'g', 'g'] {
        press(&mut state, &mut input, &mut msg, c);
    }
    assert_eq!(
        state.active_tab().viewer.as_ref().unwrap().scroll,
        6,
        "7gg 跳第 7 行"
    );
    for c in ['4', 'G'] {
        press(&mut state, &mut input, &mut msg, c);
    }
    assert_eq!(
        state.active_tab().viewer.as_ref().unwrap().scroll,
        3,
        "4G 跳第 4 行"
    );
}

#[test]
fn frecency_numeric_jump_and_gg_not_stuck() {
    let entries: Vec<crate::frecency::ScoredEntry> = (0..8)
        .map(|i| crate::frecency::ScoredEntry {
            path: format!("/tmp/frec-{i}"),
            topic: "dir".to_owned(),
            keyword: String::new(),
            score: 0.0,
            grade: crate::frecency::Grade::None,
            last_visit: 0,
        })
        .collect();
    let mut state = frec_state_with(entries, "");
    state
        .active_tab_mut()
        .pane_frecency
        .as_mut()
        .unwrap()
        .normal = true;
    let mut input = InputState::default();
    let mut msg = None;
    let press =
        |state: &mut AppState, input: &mut InputState, msg: &mut Option<String>, c: char| {
            handle_key(
                state,
                input,
                msg,
                KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE),
                23,
            );
        };
    // gg：从第 4 项回顶部（此前 g 后 gg 无效）。
    state
        .active_tab_mut()
        .pane_frecency
        .as_mut()
        .unwrap()
        .cursor = 3;
    press(&mut state, &mut input, &mut msg, 'g');
    press(&mut state, &mut input, &mut msg, 'g');
    assert_eq!(state.active_tab().pane_frecency.as_ref().unwrap().cursor, 0);
    // 3gg：跳第 3 项。
    press(&mut state, &mut input, &mut msg, '3');
    eprintln!("DBG after 3: count={:?}", input.count);
    press(&mut state, &mut input, &mut msg, 'g');
    eprintln!(
        "DBG after g: g_pending={:?} count={:?}",
        state.active_tab().pane_frecency.as_ref().unwrap().g_pending,
        input.count
    );
    press(&mut state, &mut input, &mut msg, 'g');
    eprintln!(
        "DBG after gg: g_pending={:?} cursor={}",
        state.active_tab().pane_frecency.as_ref().unwrap().g_pending,
        state.active_tab().pane_frecency.as_ref().unwrap().cursor
    );
    assert_eq!(state.active_tab().pane_frecency.as_ref().unwrap().cursor, 2);
    // 6G：跳第 6 项。
    press(&mut state, &mut input, &mut msg, '6');
    press(&mut state, &mut input, &mut msg, 'G');
    assert_eq!(state.active_tab().pane_frecency.as_ref().unwrap().cursor, 5);
}

#[test]
fn fix_tab_close_panic_1_right_pane_gc_closes_last_tab_safely() {
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.push_tab(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    state.active_tab_mut().name = Some("yzw".to_owned());
    let mut input = InputState::with_keymap(crate::keymap::Keymap::default_map());
    let mut msg = None;
    let key = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
    let _ = handle_key(&mut state, &mut input, &mut msg, key('g'), 24);
    let _ = handle_key(&mut state, &mut input, &mut msg, key('c'), 24);
    assert_eq!(state.tabs.len(), 1, "gc 应关闭最后一个标签而不 panic");
    assert_eq!(state.active, 0);
}

#[test]
fn fix_tab_close_panic_1_right_pane_gc_middle_tab_preserves_successor() {
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    let a = TempDir::new().unwrap();
    let b = TempDir::new().unwrap();
    let c = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(a.path(), Config::default()).unwrap());
    state.push_tab(Tab::from_physical(b.path(), Config::default()).unwrap());
    state.push_tab(Tab::from_physical(c.path(), Config::default()).unwrap());
    state.active = 1;
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    let mut input = InputState::with_keymap(crate::keymap::Keymap::default_map());
    let mut msg = None;
    let key = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
    let _ = handle_key(&mut state, &mut input, &mut msg, key('g'), 24);
    let _ = handle_key(&mut state, &mut input, &mut msg, key('c'), 24);
    assert_eq!(state.tabs.len(), 2);
    assert_eq!(state.active, 1);
    let successor = state.active_tab();
    assert_eq!(
        successor.location.base_dir(),
        c.path(),
        "接替标签左栏路径不被已关闭标签的右栏投影污染"
    );
}
