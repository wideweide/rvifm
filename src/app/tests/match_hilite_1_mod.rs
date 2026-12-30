//! MATCH-HILITE-1：当前焦点匹配高亮全局统一契约回归。

use super::*;
use ratatui::style::{Color, Modifier, Style};

#[test]
fn match_hilite_1_focus_vs_other_match_style() {
    let cur = crate::app::render::query_match_style(true);
    let other = crate::app::render::query_match_style(false);
    assert_eq!(cur.fg, Some(Color::Black));
    assert_eq!(cur.bg, Some(Color::Rgb(255, 165, 0)));
    assert!(
        cur.add_modifier
            .contains(Modifier::BOLD | Modifier::UNDERLINED)
    );
    assert_eq!(other.fg, Some(Color::Black));
    assert_eq!(other.bg, Some(Color::LightYellow));
    assert!(
        !other
            .add_modifier
            .contains(Modifier::BOLD | Modifier::UNDERLINED)
    );
    assert_ne!(cur.bg, other.bg, "CurSearch 必须与 Search 底色不同");

    let focused = crate::app::render::highlight_query_spans_focused(
        "needle one",
        "needle",
        Style::new(),
        true,
    );
    let unfocused = crate::app::render::highlight_query_spans_focused(
        "needle one",
        "needle",
        Style::new(),
        false,
    );
    assert!(focused[0].style.add_modifier.contains(Modifier::BOLD));
    assert!(!unfocused[0].style.add_modifier.contains(Modifier::BOLD));

    // VIEW 查看器叠加高亮同源：overlay_query_spans_bold 与 query_match_style(true) 一致。
    let bold = crate::app::preview::overlay_query_spans_bold(vec![Span::from("needle one")], 0, 6);
    let plain = crate::app::preview::overlay_query_spans(vec![Span::from("needle one")], 0, 6);
    assert!(bold[0].style.add_modifier.contains(Modifier::BOLD));
    assert!(!plain[0].style.add_modifier.contains(Modifier::BOLD));
}

#[test]
fn match_hilite_1_viewer_current_match_is_bolder() {
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("doc.md");
    fs::write(&path, "needle one\nplain line\nneedle two\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.config.ui.layout = Some("single".to_owned());
    state.active_tab_mut().viewer = Some(crate::tab::ViewerState {
        path: Some(path.clone()),
        query: Some("needle".to_owned()),
        match_line: 0,
        ..Default::default()
    });
    let rendered = vec!["needle one", "plain line", "needle two"]
        .into_iter()
        .map(ratatui::text::Line::from)
        .collect();
    let width = crate::app::preview::markdown_preview_width(&state, 60);
    state
        .md_preview
        .insert(path.clone(), (path.clone(), width, rendered));
    let area = ratatui::layout::Rect::new(0, 0, 60, 6);
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(60, 6)).unwrap();
    t.draw(|f| crate::app::preview::render_view_content(f, &state, area))
        .unwrap();
    let buf = t.backend().buffer();
    let row = |y: u16| -> String { (0..60u16).map(|x| buf[(x, y)].symbol()).collect() };
    let cell_style = |needle: &str, y: u16| -> Style {
        let x = (0..60u16)
            .find(|&x| buf[(x, y)].symbol() == needle)
            .unwrap_or_else(|| panic!("未找到 {needle}，行 {y}: {}", row(y)));
        buf[(x, y)].style()
    };
    // 当前匹配行 → BOLD；同为匹配但非焦点行 → 无 BOLD。
    let match_rows: Vec<u16> = (0..6u16).filter(|&y| row(y).contains("needle")).collect();
    let dump: Vec<String> = (0..6u16).map(row).collect();
    assert!(
        match_rows.len() >= 2,
        "应有至少两条匹配行: {match_rows:?}\n{}",
        dump.join("\n")
    );
    let bold_rows: Vec<u16> = match_rows
        .iter()
        .copied()
        .filter(|&y| cell_style("n", y).add_modifier.contains(Modifier::BOLD))
        .collect();
    assert_eq!(bold_rows.len(), 1, "仅当前匹配行应 BOLD: {bold_rows:?}");
    let other_match = match_rows
        .iter()
        .copied()
        .find(|&y| y != bold_rows[0])
        .expect("应有另一条非焦点匹配");
    assert!(
        !cell_style("n", other_match)
            .add_modifier
            .contains(Modifier::BOLD)
    );
}

#[test]
fn match_hilite_2_n_jump_moves_cur_search_style() {
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("doc.md");
    fs::write(&path, "needle one\nplain line\nneedle two\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.config.ui.layout = Some("single".to_owned());
    state.active_tab_mut().viewer = Some(crate::tab::ViewerState {
        path: Some(path.clone()),
        query: Some("needle".to_owned()),
        match_line: 0,
        ..Default::default()
    });
    let width = crate::app::preview::markdown_preview_width(&state, 60);
    let rendered: Vec<ratatui::text::Line<'static>> =
        vec!["needle one", "plain line", "needle two"]
            .into_iter()
            .map(ratatui::text::Line::from)
            .collect();
    state
        .md_preview
        .insert(path.clone(), (path.clone(), width, rendered));

    let lines = state.markdown_viewer_lines().unwrap();
    assert!(
        state
            .active_tab_mut()
            .viewer_jump_match_lines(true, "needle", &lines)
    );
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().match_line, 1);

    let area = ratatui::layout::Rect::new(0, 0, 60, 6);
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(60, 6)).unwrap();
    t.draw(|f| crate::app::preview::render_view_content(f, &state, area))
        .unwrap();
    let buf = t.backend().buffer();
    let row = |y: u16| -> String { (0..60u16).map(|x| buf[(x, y)].symbol()).collect() };
    let match_rows: Vec<u16> = (0..6u16).filter(|&y| row(y).contains("needle")).collect();
    assert_eq!(match_rows.len(), 2);
    let style_at = |y: u16| -> Style {
        let x = row(y).find('n').unwrap() as u16;
        buf[(x, y)].style()
    };
    // 跳转后第二条匹配应为 CurSearch（橙底 + BOLD + UNDERLINED），首条恢复 Search（黄底）。
    assert_eq!(style_at(match_rows[1]).bg, Some(Color::Rgb(255, 165, 0)));
    assert!(
        style_at(match_rows[1])
            .add_modifier
            .contains(Modifier::BOLD | Modifier::UNDERLINED)
    );
    assert_eq!(style_at(match_rows[0]).bg, Some(Color::LightYellow));
    assert!(
        !style_at(match_rows[0])
            .add_modifier
            .contains(Modifier::BOLD | Modifier::UNDERLINED)
    );
}

#[test]
fn fix_search_overlay_1_match_overrides_row_reversed() {
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    let cur = crate::app::render::query_match_style(true);
    let row_reversed = Style::new().add_modifier(Modifier::REVERSED);
    let item = ListItem::new(Line::from(vec![
        Span::from("pre "),
        Span::styled("needle", cur),
        Span::from(" post"),
    ]))
    .style(row_reversed);
    let mut state = ListState::default().with_selected(Some(0));
    let items = vec![item];
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(20, 3)).unwrap();
    terminal
        .draw(|f| {
            f.render_stateful_widget(
                List::new(items).highlight_style(Style::new()),
                ratatui::layout::Rect::new(0, 0, 20, 3),
                &mut state,
            )
        })
        .unwrap();
    let buf = terminal.backend().buffer();
    let match_cell = buf[(5, 0)].style();
    let plain_cell = buf[(1, 0)].style();
    assert_eq!(
        match_cell.bg, cur.bg,
        "反显行上的匹配片段应保持 CurSearch 原底色"
    );
    assert!(
        !match_cell.add_modifier.contains(Modifier::REVERSED),
        "匹配片段应移除行级 REVERSED"
    );
    assert!(
        plain_cell.add_modifier.contains(Modifier::REVERSED),
        "整行反显仍应保留（非匹配片段）"
    );
}

#[test]
fn fix_search_overlay_1_directory_list_cursor_match_not_reversed() {
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("target.txt"), "").unwrap();
    let state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mode = InputMode::Search {
        input: "target".to_owned(),
        origin: 0,
    };
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 10)).unwrap();
    terminal.draw(|f| render(f, &state, &mode, None)).unwrap();
    let buf = terminal.backend().buffer();
    let cur = query_match_style(true);
    let mut found = None;
    for y in 0..10u16 {
        for x in 0..80u16 {
            let cell = &buf[(x, y)];
            if cell.symbol() == "t" && cell.style().bg == cur.bg {
                found = Some(cell.style());
                break;
            }
        }
        if found.is_some() {
            break;
        }
    }
    let style = found.expect("目录列表当前匹配片段应保留 CurSearch 底色");
    assert!(
        !style.add_modifier.contains(Modifier::REVERSED),
        "目录列表匹配片段应移除行级 REVERSED"
    );
}

#[test]
fn fix_right_pane_current_match_is_bold_underlined() {
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("target.txt"), "").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    state.active_tab_mut().right.cursor = 0;
    let mode = InputMode::Search {
        input: "target".to_owned(),
        origin: 0,
    };
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 10)).unwrap();
    terminal.draw(|f| render(f, &state, &mode, None)).unwrap();
    let buf = terminal.backend().buffer();
    let cur = query_match_style(true);
    let match_style = (0..10u16)
        .flat_map(|y| (40..80u16).map(move |x| (x, y)))
        .map(|(x, y)| buf[(x, y)].style())
        .find(|s| s.bg == cur.bg)
        .expect("右栏当前匹配应保持 CurSearch 底色");
    assert!(
        match_style
            .add_modifier
            .contains(Modifier::BOLD | Modifier::UNDERLINED),
        "右栏当前匹配应 BOLD + UNDERLINED（与左栏一致）"
    );
}

#[test]
fn fix_path_match_fit_keeps_tail_match_visible() {
    let path = "/home/dlt/Source/micro-upms-refactor/micro-upms-client/src/main/resources/templates/yzw-login.html";
    let shown = path_match_fit(path, "yzw", 40);
    assert!(shown.starts_with("..."), "{shown}");
    assert!(shown.contains("yzw"), "命中片段不得被裁剪: {shown}");
    assert!(shown.contains("yzw-login.html"), "{shown}");
    let spans = highlight_query_spans_styled(&shown, "yzw", Style::new(), true);
    assert!(
        spans
            .iter()
            .any(|s| s.style.bg == query_match_style(true).bg),
        "裁剪后仍应能高亮命中片段: {shown}"
    );
}
