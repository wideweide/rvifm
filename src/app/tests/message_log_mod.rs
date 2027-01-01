use super::*;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEventKind};

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

#[test]
fn msglog_3_messages_command_opens_view_and_clear_empties_buffer() {
    let (_tmp, mut state) = make_state(1);
    state.messages.push(
        "已排序: 名称 asc".to_owned(),
        crate::app::message_log::MessageKind::Info,
    );
    state.messages.push(
        "命令错误: x".to_owned(),
        crate::app::message_log::MessageKind::Error,
    );
    assert_eq!(state.messages.len(), 2);

    match exec_command_impl(&mut state, "messages").unwrap() {
        ExecOutcome::EnterMessages => {}
        other => panic!("应打开日志视图: {other:?}"),
    }
    match exec_command_impl(&mut state, "messages clear").unwrap() {
        ExecOutcome::Done { msg: Some(m) } => assert!(m.contains("已清空"), "{m}"),
        other => panic!("应清空日志: {other:?}"),
    }
    assert!(state.messages.is_empty());
    assert!(exec_command_impl(&mut state, "messages foo").is_err());
    assert!(crate::app::exec::internal_arg_info("messages").is_some());
}

#[test]
fn msglog_3_preview_nav_search_visual_copy_and_goto() {
    let (_tmp, mut state) = make_state(1);
    for text in ["已排序: 名称 asc", "已删除 t.log（u 撤销）", "未知命令: zz"] {
        state
            .messages
            .push(text.to_owned(), crate::app::message_log::MessageKind::Info);
    }
    let mut mode = crate::app::message_log::messages_view_mode();
    let mut msg = None;
    let mut count = None;

    // `/` 进入搜索输入，键入 `t.log` 并回车定位首个命中。
    crate::app::message_log::messages_mode_key(
        &mut mode,
        key(KeyCode::Char('/')),
        20,
        &mut count,
        &state.messages,
        &mut msg,
    );
    assert!(matches!(mode, InputMode::MessagesSearch { .. }));
    for c in "t.log".chars() {
        crate::app::message_log::messages_mode_key(
            &mut mode,
            key(KeyCode::Char(c)),
            20,
            &mut count,
            &state.messages,
            &mut msg,
        );
    }
    crate::app::message_log::messages_mode_key(
        &mut mode,
        key(KeyCode::Enter),
        20,
        &mut count,
        &state.messages,
        &mut msg,
    );
    match &mode {
        InputMode::MessagesView { scroll, query, .. } => {
            assert_eq!(*scroll, 1);
            assert_eq!(query.as_deref(), Some("t.log"));
        }
        other => panic!("应回到日志视图: {other:?}"),
    }

    // `v` + `j` + `y` 复制选区（无剪贴板时给可读反馈，不 panic）。
    crate::app::message_log::messages_mode_key(
        &mut mode,
        key(KeyCode::Char('v')),
        20,
        &mut count,
        &state.messages,
        &mut msg,
    );
    crate::app::message_log::messages_mode_key(
        &mut mode,
        key(KeyCode::Char('j')),
        20,
        &mut count,
        &state.messages,
        &mut msg,
    );
    crate::app::message_log::messages_mode_key(
        &mut mode,
        key(KeyCode::Char('y')),
        20,
        &mut count,
        &state.messages,
        &mut msg,
    );
    assert!(
        msg.as_deref()
            .is_some_and(|m| m.contains("已复制") || m.contains("剪贴板")),
        "msg: {msg:?}"
    );

    // `q` 退出日志视图。
    crate::app::message_log::messages_mode_key(
        &mut mode,
        key(KeyCode::Char('q')),
        20,
        &mut count,
        &state.messages,
        &mut msg,
    );
    assert_eq!(mode, InputMode::Normal);
}

#[test]
fn msglog_3_mouse_wheel_scrolls_messages_view() {
    let (_tmp, mut state) = make_state(1);
    for i in 0..12 {
        state.messages.push(
            format!("日志 {i}"),
            crate::app::message_log::MessageKind::Info,
        );
    }
    let mut mode = crate::app::message_log::messages_view_mode();
    let mut msg = None;
    let area = ratatui::layout::Rect::new(0, 0, 80, 24);
    let down = ratatui::crossterm::event::MouseEvent {
        kind: MouseEventKind::ScrollDown,
        column: 5,
        row: 5,
        modifiers: KeyModifiers::NONE,
    };
    let outcome = crate::app::keys::handle_mouse(&mut state, &mode, &down, &mut msg, area);
    assert!(matches!(
        outcome,
        crate::app::keys::MouseOutcome::ScrollMessages(3)
    ));
    if let InputMode::MessagesView { scroll, .. } = &mut mode {
        *scroll = 3;
    }
    assert!(
        matches!(mode, InputMode::MessagesView { scroll: 3, .. }),
        "{mode:?}"
    );
    let up = ratatui::crossterm::event::MouseEvent {
        kind: MouseEventKind::ScrollUp,
        column: 5,
        row: 5,
        modifiers: KeyModifiers::NONE,
    };
    let outcome = crate::app::keys::handle_mouse(&mut state, &mode, &up, &mut msg, area);
    assert!(matches!(
        outcome,
        crate::app::keys::MouseOutcome::ScrollMessages(-3)
    ));
    if let InputMode::MessagesView { scroll, .. } = &mut mode {
        *scroll = scroll.saturating_sub(3);
    }
    assert!(
        matches!(mode, InputMode::MessagesView { scroll: 0, .. }),
        "{mode:?}"
    );
    // 渲染态不 panic，状态栏 badge 为 MESSAGES。
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
    terminal
        .draw(|f| crate::app::render::render(f, &state, &mode, None))
        .unwrap();
    let text: String = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|c| c.symbol())
        .collect();
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(compact.contains("MESSAGES"), "{compact}");
    assert!(compact.contains("日志0"), "{compact}");
}

#[test]
fn msglog_ux_1_shared_text_view_title_hints_line_numbers_and_short_scroll() {
    let (_tmp, mut state) = make_state(1);
    for text in [
        "[12:00:00] [INFO] aaa",
        "[12:00:01] [PROG] bbb",
        "[12:00:02] [ERR ] ccc",
    ] {
        state
            .messages
            .push(text.to_owned(), crate::app::message_log::MessageKind::Info);
    }
    let mut mode = crate::app::message_log::messages_view_mode();
    let mut msg = None;
    let mut count = None;
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
    let compact = |terminal: &ratatui::Terminal<ratatui::backend::TestBackend>| -> String {
        terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect::<String>()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect()
    };
    terminal
        .draw(|f| crate::app::render::render(f, &state, &mode, None))
        .unwrap();
    let before = compact(&terminal);
    assert!(before.contains("操作日志"), "{before}");
    assert!(
        !before.contains("q返回") && !before.contains("j/k滚动"),
        "{before}"
    );
    assert!(before.contains("MESSAGES"), "{before}");
    assert!(
        before.contains("1▶") && before.contains("aaa"),
        "行号与日志行: {before}"
    );
    assert!(before.contains("3│") && before.contains("ccc"), "{before}");

    // 仅 3 行：按 j 当前行下移，内容不整体上移（共享粘性视口）。
    crate::app::message_log::messages_mode_key(
        &mut mode,
        key(KeyCode::Char('j')),
        20,
        &mut count,
        &state.messages,
        &mut msg,
    );
    terminal
        .draw(|f| crate::app::render::render(f, &state, &mode, None))
        .unwrap();
    let after = compact(&terminal);
    assert!(
        after.contains("1│") && after.contains("aaa"),
        "短内容不应上移: {after}"
    );
    assert!(
        after.contains("2▶") && after.contains("bbb"),
        "当前行应下移: {after}"
    );
}
