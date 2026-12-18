use super::*;

#[test]
fn m332_visual_mode_keymap_switch() {
    // M33-2：visual 进入/退出切换 per-mode 键位表——配置 [visual] 后
    // v 进入时用户绑定生效（单键显式命中），退出还原 normal 主表。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let layers = crate::config::KeymapLayers {
        visual: crate::config::ModeLayers {
            prepend: vec![(
                vec![crate::keymap::Key::plain(KeyCode::Char('z'))],
                crate::keymap::Action::ToTop,
            )],
            append: Vec::new(),
            replace: None,
        },
        ..Default::default()
    };
    let keymap = crate::keymap::Keymap::with_layers(
        layers.prepend.clone(),
        layers.append.clone(),
        layers.replace.clone(),
    );
    let mut input = InputState::with_mode_maps(keymap, &layers);

    // normal 模式：z 未绑定（非显式）。
    assert!(
        !input
            .keymap
            .is_explicit(&[crate::keymap::Key::plain(KeyCode::Char('z'))])
    );
    // v 进入 visual（1511 臂）→ 换表 → z 显式命中。
    press(
        &mut state,
        &mut input,
        KeyCode::Char('v'),
        KeyModifiers::NONE,
    );
    assert!(state.active_tab().visual.is_some(), "进入 visual");
    assert!(
        input
            .keymap
            .is_explicit(&[crate::keymap::Key::plain(KeyCode::Char('z'))]),
        "visual 表含用户绑定"
    );
    // z → ToTop（visual 内动作执行）。
    let msg: Option<String> = None;
    press(
        &mut state,
        &mut input,
        KeyCode::Char('z'),
        KeyModifiers::NONE,
    );
    let _ = msg;
    // Esc 退出 → 还原 normal 表（z 不再显式）。
    press(&mut state, &mut input, KeyCode::Esc, KeyModifiers::NONE);
    assert!(state.active_tab().visual.is_none(), "退出 visual");
    assert!(
        !input
            .keymap
            .is_explicit(&[crate::keymap::Key::plain(KeyCode::Char('z'))]),
        "还原 normal 主表"
    );
}

#[test]
fn m453d_visual_delete_requires_confirmation() {
    // M45-3d：v 多选 + d → 返回 ConfirmTagDelete（不再直接删除），
    // 文件须保留直到确认。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("f00"), "").unwrap();
    fs::write(tmp.path().join("f01"), "").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut input = InputState::with_keymap(crate::keymap::Keymap::default());
    let mut msg = None;
    // v → j → d（选 2 项）。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('v'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
    );
    let outcome = press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('d'),
        KeyModifiers::NONE,
    );
    assert_eq!(outcome, Outcome::ConfirmTagDelete);
    assert!(tmp.path().join("f00").exists(), "确认前不得删除");
    assert!(tmp.path().join("f01").exists(), "确认前不得删除");
    assert_eq!(state.active_tab().tagged_count(), 2, "选区已加 tag");
    assert!(state.active_tab().visual.is_none(), "可视态已清");
}

#[test]
fn m453c_confirm_dialog_centered_with_icon_and_highlight() {
    // M46-10：yazi 风格——标题居中带 ⚠、无标题下提示、文件列表 + 滚动条。
    let paths = vec![std::path::PathBuf::from("/tmp/x/secret.txt")];
    let (title, footer, lines) = crate::app::render::confirm_dialog(true, &paths, None, 0, 0, 72);
    assert!(
        title.contains('⚠') && title.contains("是否") && title.contains("1 个文件"),
        "title={title}"
    );
    let joined: String = lines
        .iter()
        .map(|l| l.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(joined.contains("secret.txt"), "显示目标: {joined}");
    assert!(
        !joined.contains("不可恢复") && !joined.contains("移入回收站"),
        "标题下不再显示提示文字: {joined}"
    );
    assert_eq!(
        lines.len(),
        crate::app::render::CONFIRM_LIST_HEIGHT,
        "固定高度（M48-11 按键行改为独立底栏 footer）"
    );
    let key_line = &footer; // M48-11：按键行改为独立底栏
    let yes = key_line.spans.first().expect("y span");
    assert!(
        yes.content.contains('y')
            && yes.style.bg == Some(Color::Red)
            && yes.style.add_modifier.contains(Modifier::BOLD),
        "y 键高亮"
    );

    // 渲染：弹窗居中（不在底部状态行）。
    let tmp = TempDir::new().unwrap();
    let target = tmp.path().join("gone.txt");
    fs::write(&target, "").unwrap();
    let state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mode = InputMode::Confirm {
        path: target.clone(),
        permanent: false,
        remote: None,
        cursor: 0,
        scroll: 0,
    };
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
    terminal.draw(|f| render(f, &state, &mode, None)).unwrap();
    let buf = terminal.backend().buffer().clone();
    let rows: Vec<String> = (0..24u16)
        .map(|y| (0..80u16).map(|x| buf[(x, y)].symbol()).collect())
        .collect();
    let joined = rows.join("\n");
    let compact = joined.replace(' ', "");
    assert!(compact.contains("是否删除选定的"), "弹窗标题可见: {joined}");
    assert!(compact.contains("gone.txt"), "目标路径可见");
    assert!(!compact.contains("[y/N]"), "不再用状态栏行内提示");
    let rect = crate::app::render::confirm_rect(
        ratatui::layout::Rect::new(0, 0, 80, 24),
        crate::app::render::CONFIRM_LIST_HEIGHT + 3,
    );
    assert_eq!(buf[(rect.x, rect.y)].symbol(), "┌", "居中弹窗边框");
    assert!(!rows[23].contains("是否删除"), "状态行不再承担确认");
}

/// M46-10：超过列表高度时右侧显示滚动条，j/k 导航状态独立。
#[test]
fn m4610_confirm_dialog_scrollbar_and_navigation() {
    let paths: Vec<std::path::PathBuf> = (0..12)
        .map(|i| std::path::PathBuf::from(format!("/tmp/f{i:02}.txt")))
        .collect();
    let (_, _footer, lines) = crate::app::render::confirm_dialog(false, &paths, None, 7, 4, 72);
    let rendered: String = lines
        .iter()
        .map(|l| l.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        rendered.contains('▮') || rendered.contains('│'),
        "右侧滚动条: {rendered}"
    );
    assert!(
        rendered.contains("f04.txt"),
        "滚动后可见对应文件: {rendered}"
    );
    assert!(!rendered.contains("f00.txt"), "滚出视口的文件不可见");
}

#[test]
fn visual_selection_flow() {
    // M3-1：v 进入 → j 扩大选区 → Esc 退出，状态正确。
    let (_tmp, mut state) = make_state(4);
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);

    // 空目录 no-op。
    let empty_tmp = TempDir::new().unwrap();
    let mut empty = Tab::from_physical(empty_tmp.path(), Config::default()).unwrap();
    empty.toggle_visual();
    assert!(empty.visual.is_none());

    // v：进入，锚点 = 进入时光标位置。
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('v'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(state.active_tab().visual, Some(0));
    assert_eq!(state.active_tab().visual_range(), Some((0, 0)));

    // j j：选区扩大。
    press(
        &mut state,
        &mut input,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
    );
    press(
        &mut state,
        &mut input,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().visual_range(), Some((0, 2)));

    // k：反向收缩。
    press(
        &mut state,
        &mut input,
        KeyCode::Char('k'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().visual_range(), Some((0, 1)));

    // Esc 退出。
    assert_eq!(
        press(&mut state, &mut input, KeyCode::Esc, KeyModifiers::NONE),
        Outcome::Continue
    );
    assert!(state.active_tab().visual.is_none());

    // 再次 v：锚点 = 当前光标（1）；反向移动仍有序。
    press(
        &mut state,
        &mut input,
        KeyCode::Char('v'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().visual, Some(1));
    press(
        &mut state,
        &mut input,
        KeyCode::Char('k'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().visual_range(), Some((0, 1)));

    // 每 tab 独立（第二个 tab 无选区；tab0 锚点保持 1）。
    state.push_tab(Tab::from_physical(&std::env::temp_dir(), Config::default()).unwrap());
    assert!(state.active_tab().visual.is_none());
    assert_eq!(state.tabs[0].visual, Some(1));
}

#[test]
fn render_highlights_visual_range() {
    let (_tmp, mut state) = make_state(5);
    state.active_tab_mut().cursor = 2;
    state.active_tab_mut().visual = Some(1); // 选区 1..=2

    let backend = ratatui::backend::TestBackend::new(120, 8);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render(frame, &state, &InputMode::Normal, None))
        .unwrap();
    let buffer = terminal.backend().buffer().clone();

    // 选区内反显（行 4、5），选区外不反显（行 2、3）——M21-F1 后 tab 栏
    // 占行 0、pane 边框行 1、`..` 行占行 2，条目行 3 起（条目文本列 1 起）。
    assert!(buffer[(1, 4)].modifier.contains(Modifier::REVERSED));
    assert!(buffer[(1, 5)].modifier.contains(Modifier::REVERSED));
    assert!(!buffer[(1, 2)].modifier.contains(Modifier::REVERSED));
    assert!(!buffer[(1, 3)].modifier.contains(Modifier::REVERSED));

    // 状态栏 VISUAL 指示。
    // TestBackend 宽字符第二列为空格，需归一化后比较（U01 中文文案）。
    let status = (0..120u16)
        .map(|x| buffer[(x, 7)].symbol())
        .collect::<String>()
        .replace(' ', "");
    assert!(status.contains("已选中2个文件"), "status: {status}");
}

#[test]
fn tag_toggle_flow() {
    // M3-2：t 标记多个文件，再次 t 取消；空目录 no-op；每 tab 独立。
    let (_tmp, mut state) = make_state(3);
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);

    // 标记 cursor 0（f00），j 后标记 f01。
    press(
        &mut state,
        &mut input,
        KeyCode::Char('t'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().tagged_count(), 1);
    press(
        &mut state,
        &mut input,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
    );
    press(
        &mut state,
        &mut input,
        KeyCode::Char('t'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().tagged_count(), 2);
    assert!(state.active_tab().tags.contains("f00"));
    assert!(state.active_tab().tags.contains("f01"));

    // 再次 t 取消 f01。
    press(
        &mut state,
        &mut input,
        KeyCode::Char('t'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().tagged_count(), 1);

    // 每 tab 独立。
    state.push_tab(Tab::from_physical(&std::env::temp_dir(), Config::default()).unwrap());
    assert_eq!(state.active_tab().tagged_count(), 0);
    assert_eq!(state.tabs[0].tagged_count(), 1);

    // 空目录 no-op。
    let empty_tmp = TempDir::new().unwrap();
    let mut empty = Tab::from_physical(empty_tmp.path(), Config::default()).unwrap();
    empty.toggle_tag();
    assert_eq!(empty.tagged_count(), 0);
}

#[test]
fn render_shows_tag_bold_and_count() {
    let (_tmp, mut state) = make_state(3);
    state.active_tab_mut().tags.insert("f01".to_owned());

    let backend = ratatui::backend::TestBackend::new(120, 8);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render(frame, &state, &InputMode::Normal, None))
        .unwrap();
    let buffer = terminal.backend().buffer().clone();

    // M89-3：标记行与 v 选区同背景反显（焦点侧 REVERSED）。
    assert!(buffer[(1, 4)].modifier.contains(Modifier::REVERSED));
    // 行 3 是光标行（自带 REVERSED），用行 5（未标记且非光标）验证不误染。
    assert!(!buffer[(1, 5)].modifier.contains(Modifier::REVERSED));

    // 状态栏计数。TestBackend 宽字符第二列为空格，需归一化（U01）。
    let status = (0..120u16)
        .map(|x| buffer[(x, 7)].symbol())
        .collect::<String>()
        .replace(' ', "");
    assert!(status.contains("已标记1项"), "status: {status}");
}

#[test]
fn tag_batch_operations() {
    // M3-3：:tag copy / move / delete 对标记集合生效，未标记不受影响。
    let tmp = TempDir::new().unwrap();
    let sub = tmp.path().join("sub");
    fs::create_dir(&sub).unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    fs::write(tmp.path().join("b.txt"), "B").unwrap();
    fs::write(tmp.path().join("c.txt"), "C").unwrap(); // 不标记
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());

    // 标记 a.txt、b.txt（排序后 a(0) b(1) c(2)）。
    state.active_tab_mut().tags.insert("a.txt".to_owned());
    state.active_tab_mut().tags.insert("b.txt".to_owned());

    // 批量复制到 sub/ → 后台作业（M13-8：SpawnJob，线程异步执行）。
    let target = sub.display().to_string();
    match exec_command_impl(&mut state, &format!("tag copy {target}")) {
        Ok(ExecOutcome::SpawnJob { op, names, .. }) => {
            assert_eq!(op, "copy");
            assert_eq!(names.len(), 2);
        }
        other => panic!("expected SpawnJob, got {other:?}"),
    }
    // spawn/执行在 run() 的 SpawnJob 分支（本测试只调 exec）——复制正确性
    // 由 jobs_lifecycle 测试覆盖（copy_to + apply_job_update）。
    assert!(
        !sub.join("c.txt").exists(),
        "未标记文件不受影响（spawn 前）"
    );

    // 重新标记 → SpawnJob 后台语义下，用 execute_job_body 同步验证
    // 复制正确性与撤销记录（run 侧仅 spawn/转发）。
    state.active_tab_mut().tags.insert("a.txt".to_owned());
    state.active_tab_mut().tags.insert("b.txt".to_owned());
    let (ops, status) = execute_job_body(
        "copy",
        &["a.txt".to_owned(), "b.txt".to_owned()],
        tmp.path(),
        &sub,
        0,
        &crate::state::JobControls {
            cancel: &std::sync::atomic::AtomicBool::new(false),
            pause: &std::sync::atomic::AtomicBool::new(false),
            progress: &crate::state::JobProgress::default(),
        },
    );
    assert_eq!(ops.len(), 2, "两条复制各一条撤销记录");
    for op in ops {
        state.undo_stack.push(op);
    }
    assert!(
        matches!(status, crate::state::JobStatus::Done { .. }),
        "复制终态 Done: {status:?}"
    );
    assert!(sub.join("a.txt").exists() && sub.join("b.txt").exists());
    assert_eq!(state.undo_stack.len(), 2);
    let mut msg = None;
    undo_last(&mut state, &mut msg);
    undo_last(&mut state, &mut msg);
    assert!(!sub.join("a.txt").exists() && !sub.join("b.txt").exists());

    // 批量移动（后台语义同款，execute_job_body 同步验证）。
    state.active_tab_mut().tags.insert("a.txt".to_owned());
    state.active_tab_mut().tags.insert("b.txt".to_owned());
    let (ops, status) = execute_job_body(
        "move",
        &["a.txt".to_owned(), "b.txt".to_owned()],
        tmp.path(),
        &sub,
        0,
        &crate::state::JobControls {
            cancel: &std::sync::atomic::AtomicBool::new(false),
            pause: &std::sync::atomic::AtomicBool::new(false),
            progress: &crate::state::JobProgress::default(),
        },
    );
    assert_eq!(ops.len(), 2);
    assert!(matches!(status, crate::state::JobStatus::Done { .. }));
    for op in ops {
        state.undo_stack.push(op);
    }
    assert!(!tmp.path().join("a.txt").exists() && sub.join("a.txt").exists());

    // 批量删除：tag move 后旧标记按名解析失效（跳过），
    // 在当前目录新建 d.txt / e.txt 并标记，验证批量删除 + 逐条 u。
    fs::write(tmp.path().join("d.txt"), "D").unwrap();
    fs::write(tmp.path().join("e.txt"), "E").unwrap();
    state.active_tab_mut().refresh(Config::default()).unwrap();
    state.active_tab_mut().clear_tags();
    state.active_tab_mut().tags.insert("d.txt".to_owned());
    state.active_tab_mut().tags.insert("e.txt".to_owned());
    assert_eq!(
        exec_command_impl(&mut state, "tag delete"),
        Ok(ExecOutcome::ConfirmTagDelete)
    );
    let mut msg0 = None;
    execute_tag_delete(&mut state, &mut msg0);
    assert!(msg0.as_deref().unwrap().contains("2 完成"));
    assert!(!tmp.path().join("d.txt").exists());
    assert!(!tmp.path().join("e.txt").exists());
    assert!(tmp.path().join("c.txt").exists(), "未标记不受影响");
    // M3-4：批量删除完成后标记自动清空。
    assert_eq!(state.active_tab().tagged_count(), 0);

    // 逐条 u 恢复被删的两个文件（LIFO）。
    let mut msg = None;
    undo_last(&mut state, &mut msg);
    undo_last(&mut state, &mut msg);
    assert!(tmp.path().join("d.txt").exists() && tmp.path().join("e.txt").exists());

    // 空标记提示 + 未知动作。
    state.active_tab_mut().clear_tags();
    match exec_command_impl(&mut state, "tag delete") {
        Ok(ExecOutcome::Done { msg }) => assert_eq!(msg.as_deref(), Some("tag: 无标记文件")),
        other => panic!("expected Done, got {other:?}"),
    }
    assert!(exec_command_impl(&mut state, "tag snort").is_err());
}

#[test]
fn select_unselect_patterns_batch_tagging() {
    // M13-2：:select {pattern} 批量打标 / :unselect 按模式移除 /
    // :unselect 无参清空 / :select 无参选当前条目；t 语义不受影响。
    let tmp = TempDir::new().unwrap();
    for name in ["a.md", "b.md", "c.txt"] {
        fs::write(tmp.path().join(name), "").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());

    // :select *.md → 2 个条目打标。
    let r = exec_command_impl(&mut state, "select *.md").unwrap();
    assert_eq!(state.active_tab().tagged_count(), 2);
    assert!(matches!(r, ExecOutcome::Done { msg: Some(m) } if m.contains("2")));

    // :unselect b.md → 只剩 a.md。
    exec_command_impl(&mut state, "unselect b.md").unwrap();
    assert_eq!(state.active_tab().tagged_count(), 1);
    assert!(state.active_tab().tags.contains("a.md"));

    // :select 无参 = 选当前光标条目（c.txt）。
    state.active_tab_mut().cursor = 2;
    exec_command_impl(&mut state, "select").unwrap();
    assert!(state.active_tab().tags.contains("c.txt"));
    assert_eq!(state.active_tab().tagged_count(), 2);

    // :unselect 无参 = 清空全部。
    exec_command_impl(&mut state, "unselect").unwrap();
    assert_eq!(state.active_tab().tagged_count(), 0);

    // t 单文件切换语义不受影响。
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg: Option<String> = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('t'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().tagged_count(), 1);
}

#[test]
fn feat1_mouse_click_extends_visual_selection() {
    let (_tmp, mut state) = make_state(5);
    state.active_tab_mut().toggle_visual(); // 锚点 0
    let mut msg = None;
    let area = ratatui::layout::Rect::new(0, 0, 80, 24);
    let ev = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 3,
        row: 6, // idx 3（M21-F1：`..` 行占 row 2，条目行 3 起）
        modifiers: KeyModifiers::NONE,
    };
    handle_mouse(&mut state, &InputMode::Normal, &ev, &mut msg, area);
    assert_eq!(state.active_tab().cursor, 3);
    assert_eq!(
        state.active_tab().visual_range(),
        Some((0, 3)),
        "选区随光标延伸，锚点不破坏"
    );
}

#[test]
fn m453b_executable_enter_shows_hint_only() {
    // M45-3b：可执行文件 Enter 仅状态栏提示，不走系统 opener、不执行；
    // 显式 [open] 规则绑定到 run 动作时才按其执行（唯一绕过口）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("run.exe"), "").unwrap();
    fs::write(tmp.path().join("notes.txt"), "T").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // 定位可执行文件行（排序按名，勿假设下标）。
    let exec_idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "run.exe")
        .expect("run.exe 应在列表中");
    state.active_tab_mut().cursor = exec_idx;
    let mut msg = None;
    open_selected(&mut state, &mut msg);
    assert_eq!(
        msg.as_deref(),
        Some("可执行文件，请在终端执行"),
        "可执行文件仅提示"
    );
    assert!(state.pending_external.is_none(), "不得执行");
    assert_eq!(
        state.active_tab().location,
        crate::tab::Location::Physical(tmp.path().to_path_buf()),
        "位置不变"
    );

    // 显式规则绑定 run → 允许执行（block=true 转交 run 循环，测试可断言）。
    state.config.opener.insert(
        "run_it".to_owned(),
        crate::opener::OpenerDef {
            run: "sh %s".to_owned(),
            block: true,
            desc: None,
        },
    );
    state.config.open.prepend_rules = vec![crate::opener::OpenRule {
        mime: None,
        name: Some("*.exe".to_owned()),
        use_rules: vec!["run_it".to_owned()],
    }];
    let mut msg2 = None;
    open_selected(&mut state, &mut msg2);
    let cmd = state.pending_external.take().expect("显式 run 绑定应执行");
    assert!(cmd.contains("run.exe"), "命令已展开: {cmd}");
    assert!(msg2.is_none(), "显式绑定不提示: {msg2:?}");
}

#[test]
fn m484_visual_yank_fills_buffer_for_paste() {
    // M48-4：v 多选 + y 写 yank 缓冲，对侧 p/P 均可粘贴（原仅写剪贴板）。
    let src = TempDir::new().unwrap();
    let dst = TempDir::new().unwrap();
    for name in ["a.txt", "b.txt"] {
        fs::write(src.path().join(name), name).unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(src.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(dst.path(), Config::default()).unwrap();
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
    let mut msg = None;
    // SELECT-UNION：visual 态 y 落入两键序列——yy 写缓冲区。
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
        KeyCode::Char('y'),
        KeyModifiers::NONE,
    );
    let yanked = state.yank.clone().expect("yy 应写缓冲区");
    assert_eq!(yanked.paths.len(), 2);
    assert!(!yanked.cut);

    // p → 对侧复制；P → 对侧同样可用（移动语义另测，这里只断言不报空缓冲）。
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    paste_yanked(&mut state, false, &mut msg);
    assert!(dst.path().join("a.txt").exists());
    assert!(dst.path().join("b.txt").exists());
    assert_ne!(msg.as_deref(), Some("缓冲区为空（先 yy 复制）"));
}

#[test]
fn m252_bmark_tag_validation() {
    // M25-2：tag 限字母与数字（不触 DB——校验先于写入）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    match exec_command_impl(&mut state, "bmark home!") {
        Err(e) => assert!(e.contains("限字母与数字"), "{e}"),
        Ok(_) => panic!("非法 tag 应拒绝"),
    }
    match exec_command_impl(&mut state, "bmark") {
        Err(e) => assert!(e.contains("缺少 tag"), "{e}"),
        Ok(_) => panic!("缺 tag 应拒绝"),
    }
}

#[test]
fn m252_bmgo_missing_tag_errors() {
    // M25-2：:bmgo 未知 tag → 可读错误不静默（读全局 store，串行锁）。
    let _guard = STORE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    match exec_command_impl(&mut state, "bmgo") {
        Err(e) => assert!(e.contains("缺少 tag"), "{e}"),
        Ok(_) => panic!("缺 tag 应拒绝"),
    }
    match exec_command_impl(&mut state, "bmgo no-such-mark-xyz") {
        Err(e) => assert!(e.contains("no-such-mark-xyz"), "{e}"),
        Ok(_) => panic!("未知 tag 应报错"),
    }
}

#[test]
fn m867_capital_v_no_longer_enters_visual() {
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
        KeyCode::Char('V'),
        KeyModifiers::NONE,
    );
    assert!(state.active_tab().visual.is_none(), "V 不应进入可视模式");
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('v'),
        KeyModifiers::NONE,
    );
    assert!(state.active_tab().visual.is_some(), "v 仍进入可视模式");
}

#[test]
fn m891_visual_t_commits_and_toggles_range() {
    let tmp = TempDir::new().unwrap();
    for name in ["a.txt", "b.txt", "c.txt", "d.txt"] {
        fs::write(tmp.path().join(name), "").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    // v 选 a~c，t 提交。
    state.active_tab_mut().visual = Some(0);
    state.active_tab_mut().cursor = 2;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('t'),
        KeyModifiers::NONE,
    );
    let tab = state.active_tab();
    assert!(tab.visual.is_none(), "提交后退出 visual");
    assert_eq!(tab.tags.len(), 3, "区间三项被标记: {msg:?}");
    // 再次 v 同一区间并按 t：已全部标记 → 全部取消。
    let mut state = state;
    state.active_tab_mut().visual = Some(0);
    state.active_tab_mut().cursor = 2;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('t'),
        KeyModifiers::NONE,
    );
    assert!(
        state.active_tab().tags.is_empty(),
        "全标记区间再按 t 全取消"
    );
}

#[test]
fn m892_tag_move_down_and_up_with_count() {
    let tmp = TempDir::new().unwrap();
    for name in ["a.txt", "b.txt", "c.txt", "d.txt", "e.txt"] {
        fs::write(tmp.path().join(name), "").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;
    state.active_tab_mut().cursor = 4;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('3'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('K'),
        KeyModifiers::NONE,
    );
    eprintln!(
        "DBG msg={msg:?} count={:?} tags={:?} cursor={}",
        input.count,
        state.active_tab().tags,
        state.active_tab().cursor
    );
    assert_eq!(state.active_tab().tags.len(), 4, "3K 标记当前+上三项");
    assert_eq!(state.active_tab().cursor, 1, "向上移动三步");
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('J'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state.active_tab().tags.len(),
        4,
        "J 标记当前+下一项（均已标记）"
    );
    assert_eq!(state.active_tab().cursor, 2, "J 下移一步");
}

#[test]
fn contract4_toggle_tags_visual_range() {
    // CONTRACT-4：有 visual 选区时 t 整段翻转；全部已标记 → 全部移除，否则全部插入。
    let mut c = cmd_comp(&["a", "b", "c", "d", "e"]);
    c.index = 4;
    c.visual = Some(2); // 选区 2..=4

    // 全部未标记 → 插入整段。
    c.toggle_tags();
    assert!(c.tags.contains(&2) && c.tags.contains(&3) && c.tags.contains(&4));
    assert_eq!(c.tags.len(), 3);

    // 再按 t → 全部移除。
    c.toggle_tags();
    assert!(c.tags.is_empty());

    // 混合状态（部分标记）→ 补齐整段。
    c.tags.insert(3);
    c.toggle_tags();
    assert_eq!(c.tags.len(), 3, "混合→全部插入");
    assert!(c.tags.contains(&2) && c.tags.contains(&3) && c.tags.contains(&4));

    // 无 visual 选区 → 只切光标项（S3 取消 visual 后等价 S2 t）。
    c.visual = None;
    c.index = 1;
    c.tags.clear();
    c.toggle_tags();
    assert!(c.tags.contains(&1));
    c.toggle_tags();
    assert!(c.tags.is_empty());
}

// ===== TUTOR-BADGE：境界徽章条 / 不透明弹窗 / 右侧提示 =====

#[test]
fn fix_bmark_tag_bmark_target_matches_mark_and_single_tag() {
    let tmp = TempDir::new().unwrap();
    let db_tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join("sub")).unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.frecency_db_override = Some(db_tmp.path().join("frecency.redb"));

    let file_idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "a.txt")
        .unwrap();
    state.active_tab_mut().cursor = file_idx;
    state.active_tab_mut().on_parent_row = false;
    assert!(matches!(
        exec_command_impl(&mut state, "bmark ftag"),
        Ok(ExecOutcome::Done { msg: Some(m) }) if m.contains("ftag")
    ));

    let dir_idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "sub")
        .unwrap();
    state.active_tab_mut().cursor = dir_idx;
    assert!(matches!(
        exec_command_impl(&mut state, "bmark dtag"),
        Ok(ExecOutcome::Done { msg: Some(m) }) if m.contains("dtag")
    ));

    state.active_tab_mut().on_parent_row = true;
    assert!(matches!(
        exec_command_impl(&mut state, "bmark ptag"),
        Ok(ExecOutcome::Done { msg: Some(m) }) if m.contains("ptag")
    ));

    let entries = load_jump_entries(&state, JumpKind::Unified).unwrap();
    let kw = |path: &str, topic: &str| {
        entries
            .iter()
            .find(|e| e.path == path && e.topic == topic)
            .map(|e| e.keyword.clone())
    };
    let file_path = tmp
        .path()
        .join("a.txt")
        .to_string_lossy()
        .replace('\\', "/");
    let dir_path = tmp.path().join("sub").to_string_lossy().replace('\\', "/");
    let root_path = tmp.path().to_string_lossy().replace('\\', "/");
    assert_eq!(kw(&file_path, "file").as_deref(), Some("ftag"));
    assert_eq!(kw(&dir_path, "dir").as_deref(), Some("dtag"));
    assert_eq!(kw(&root_path, "dir").as_deref(), Some("ptag"));

    // 单 tag 语法：多参数明确报错，且不得写入任一 tag。
    match exec_command_impl(&mut state, "bmark one two") {
        Err(e) => assert!(e.contains("单个 tag"), "{e}"),
        Ok(_) => panic!("多 tag 应拒绝"),
    }
    let entries = load_jump_entries(&state, JumpKind::Unified).unwrap();
    assert!(
        entries
            .iter()
            .all(|e| e.keyword != "one" && e.keyword != "two")
    );
}

#[test]
fn fix_bmark_tag_mark_set_clears_old_path_keyword() {
    let tmp = TempDir::new().unwrap();
    let db_tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    fs::write(tmp.path().join("b.txt"), "B").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.frecency_db_override = Some(db_tmp.path().join("frecency.redb"));

    let a_idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "a.txt")
        .unwrap();
    let b_idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "b.txt")
        .unwrap();
    let mut msg = None;
    state.active_tab_mut().cursor = a_idx;
    mark_set(&mut state, 'a', &mut msg);
    assert!(msg.as_deref().unwrap().contains("已标记 a"));
    let a_path = tmp
        .path()
        .join("a.txt")
        .to_string_lossy()
        .replace('\\', "/");
    let b_path = tmp
        .path()
        .join("b.txt")
        .to_string_lossy()
        .replace('\\', "/");
    let entries = load_jump_entries(&state, JumpKind::Unified).unwrap();
    assert!(entries.iter().any(|e| e.path == a_path && e.keyword == "a"));

    state.active_tab_mut().cursor = b_idx;
    msg = None;
    mark_set(&mut state, 'a', &mut msg);
    let entries = load_jump_entries(&state, JumpKind::Unified).unwrap();
    let kw = |path: &str| {
        entries
            .iter()
            .find(|e| e.path == path)
            .map(|e| e.keyword.clone())
    };
    assert_eq!(kw(&a_path).as_deref(), Some(""), "旧路径 a keyword 应清除");
    assert_eq!(kw(&b_path).as_deref(), Some("a"));

    // 'a 跳到新 holder（b.txt），而不是旧路径。
    msg = None;
    quickjump(&mut state, 'a', &mut msg);
    assert!(msg.as_deref().unwrap().contains("定位"), "{msg:?}");
    assert_eq!(state.active_tab().cursor, b_idx);
}

#[test]
fn fix_bmark_tag_path_commands_ignore_cmd_and_normalize_delbmarks_path() {
    let root = TempDir::new().unwrap();
    let db_tmp = TempDir::new().unwrap();
    fs::write(root.path().join("a.txt"), "A").unwrap();
    fs::create_dir(root.path().join("sub")).unwrap();
    let db = db_tmp.path().join("frecency.redb");
    let pending = db_tmp.path().join("events.pending");
    let root_path = root.path().to_string_lossy().replace('\\', "/");
    let file_path = root
        .path()
        .join("a.txt")
        .to_string_lossy()
        .replace('\\', "/");
    crate::frecency::record_command_line(&db, &pending, "sort name desc", &[]).unwrap();
    crate::frecency::set_keyword_topic_at(&db, &pending, "sort name desc", "cmd", "sd").unwrap();
    crate::frecency::set_keyword_topic_at(&db, &pending, &root_path, "dir", "dbook").unwrap();
    crate::frecency::set_keyword_topic_at(&db, &pending, &file_path, "file", "fbook").unwrap();

    let mut state = AppState::new(Tab::from_physical(root.path(), Config::default()).unwrap());
    state.frecency_db_override = Some(db.clone());

    let Ok(ExecOutcome::Done { msg: Some(listed) }) = exec_command_impl(&mut state, "bmarks")
    else {
        panic!("bmarks 应成功");
    };
    assert!(
        listed.contains("dbook") && listed.contains("fbook"),
        "{listed}"
    );
    assert!(
        !listed.contains("sd ") && !listed.contains("sort name desc"),
        "cmd bookmark 不应混入 bmarks: {listed}"
    );

    match exec_command_impl(&mut state, "bmgo sd") {
        Err(e) => assert!(e.contains("sd"), "bmgo 不应使用 cmd 书签: {e}"),
        Ok(_) => panic!("cmd 书签不应可路径跳转"),
    }
    match exec_command_impl(&mut state, "delbmarks sd") {
        Err(e) => assert!(e.contains("无书签可清除"), "{e}"),
        Ok(_) => panic!("delbmarks 不应清除 cmd 书签"),
    }
    assert_eq!(
        crate::frecency::cmd_bookmark_at(&db, "sd").as_deref(),
        Some("sort name desc"),
        "cmd 书签保持"
    );

    // delbmarks! 相对路径 + `..` 归一化后匹配存储绝对路径。
    assert!(matches!(
        exec_command_impl(&mut state, "delbmarks! sub/../a.txt"),
        Ok(ExecOutcome::Done { msg: Some(m) }) if m.contains("1")
    ));
    let entries = load_jump_entries(&state, JumpKind::Unified).unwrap();
    assert!(
        entries
            .iter()
            .any(|e| e.path == file_path && e.keyword.is_empty())
    );
    assert!(
        entries
            .iter()
            .any(|e| e.path == root_path && e.keyword == "dbook")
    );

    // 恢复 file 书签后，用反斜杠写法的路径也应清除。
    crate::frecency::set_keyword_topic_at(&db, &pending, &file_path, "file", "fbook").unwrap();
    let backslash = file_path.replace('/', "\\");
    assert!(matches!(
        exec_command_impl(&mut state, &format!("delbmarks! {backslash}")),
        Ok(ExecOutcome::Done { msg: Some(m) }) if m.contains("1")
    ));
    // 无参 delbmarks 清除剩余路径书签（不触 cmd）。
    assert!(matches!(
        exec_command_impl(&mut state, "delbmarks"),
        Ok(ExecOutcome::Done { .. })
    ));
    let entries = load_jump_entries(&state, JumpKind::Unified).unwrap();
    assert!(
        entries
            .iter()
            .filter(|e| e.topic != "cmd")
            .all(|e| e.keyword.is_empty())
    );
    assert_eq!(
        crate::frecency::cmd_bookmark_at(&db, "sd").as_deref(),
        Some("sort name desc"),
        "无参 delbmarks 后 cmd 书签仍保持"
    );
}

#[test]
fn fix_bmark_tag_tag_delete_focus_and_job_completion_clears_tags() {
    let tmp = TempDir::new().unwrap();
    let right = tmp.path().join("right");
    fs::create_dir(&right).unwrap();
    fs::write(tmp.path().join("left.txt"), "L").unwrap();
    fs::write(right.join("r.txt"), "R").unwrap();
    let cfg = Config::default();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), cfg.clone()).unwrap());
    state.active_tab_mut().right = crate::tab::Pane::from_physical(&right, cfg).unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Right;

    // 仅右栏有标记、焦点右栏 → 确認删除（旧实现误报无标记）。
    state.active_tab_mut().right.tags.insert("r.txt".to_owned());
    assert_eq!(
        exec_command_impl(&mut state, "tag delete"),
        Ok(ExecOutcome::ConfirmTagDelete)
    );
    // 仅左栏有标记、焦点右栏 → 无标记（旧实现误弹确认）。
    state.active_tab_mut().right.tags.clear();
    state.active_tab_mut().tags.insert("left.txt".to_owned());
    match exec_command_impl(&mut state, "tag delete") {
        Ok(ExecOutcome::Done { msg: Some(m) }) => assert_eq!(m, "tag: 无标记文件"),
        other => panic!("expected Done 无标记, got {other:?}"),
    }

    // :tag copy 来源右栏 → SpawnJob 记录 clear_tags_pane=Right；job 完成
    // 只清右栏标记，左栏保留。
    state.active_tab_mut().right.tags.insert("r.txt".to_owned());
    let dest = tmp.path().join("dest");
    fs::create_dir(&dest).unwrap();
    let outcome = exec_command_impl(&mut state, &format!("tag copy {}", dest.display())).unwrap();
    let clear_tags_pane = match outcome {
        ExecOutcome::SpawnJob {
            op,
            names,
            clear_tags_pane,
            ..
        } => {
            assert_eq!(op, "copy");
            assert_eq!(names, vec!["r.txt".to_owned()]);
            clear_tags_pane
        }
        other => panic!("expected SpawnJob, got {other:?}"),
    };
    assert_eq!(clear_tags_pane, Some(crate::tab::Focus::Right));
    let job_id = state.add_job("copy", 1, "x", "y");
    state.apply_job_update(crate::state::JobUpdate {
        job_id,
        tab_id: 0,
        ops: Vec::new(),
        status: crate::state::JobStatus::Done {
            summary: "copy: 1 项完成".to_owned(),
        },
        clear_tags_pane,
    });
    assert!(!state.active_tab().right.tags.contains("r.txt"));
    assert!(state.active_tab().tags.contains("left.txt"));
}

#[test]
fn fix_bmark_tag_right_quickjump_does_not_pollute_left_history() {
    let tmp = TempDir::new().unwrap();
    let left = tmp.path().join("left");
    let right = tmp.path().join("right");
    let target = tmp.path().join("target");
    fs::create_dir_all(&left).unwrap();
    fs::create_dir_all(&right).unwrap();
    fs::create_dir_all(&target).unwrap();
    let db_tmp = TempDir::new().unwrap();
    let db = db_tmp.path().join("frecency.redb");
    let pending = db_tmp.path().join("events.pending");
    let target_path = target.to_string_lossy().replace('\\', "/");
    crate::frecency::set_keyword_topic_at(&db, &pending, &target_path, "dir", "z").unwrap();

    let cfg = Config::default();
    let mut state = AppState::new(Tab::from_physical(&left, cfg.clone()).unwrap());
    state.active_tab_mut().right = crate::tab::Pane::from_physical(&right, cfg.clone()).unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    state.frecency_db_override = Some(db);

    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;
    let history_before = state.active_tab().history.clone();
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
        KeyCode::Char('z'),
        KeyModifiers::NONE,
    );
    assert!(msg.as_deref().unwrap().contains("跳转目录"), "{msg:?}");
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Right);
    assert_eq!(
        state.active_tab().right.location,
        Location::Physical(target.clone())
    );
    assert_eq!(
        state.active_tab().location,
        Location::Physical(left.clone())
    );
    assert_eq!(
        state.active_tab().history.len(),
        history_before.len(),
        "右栏投影跳转不得写入左栏 history"
    );

    // :bmgo 在右栏焦点下同样不污染左 history。
    state.active_tab_mut().right = crate::tab::Pane::from_physical(&right, cfg).unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    let history_before = state.active_tab().history.clone();
    let outcome = exec_command_impl(&mut state, "bmgo z").unwrap();
    assert!(matches!(outcome, ExecOutcome::Done { msg: Some(m) } if m.contains("跳转目录")));
    assert_eq!(
        state.active_tab().right.location,
        Location::Physical(target)
    );
    assert_eq!(state.active_tab().history.len(), history_before.len());
}
