//! MATCH-HILITE-1：当前焦点匹配高亮全局统一契约回归。

use super::*;
use ratatui::style::{Color, Modifier, Style};

#[test]
fn match_hilite_1_focus_vs_other_match_style() {
    let cur = crate::app::render::query_match_style(true);
    let other = crate::app::render::query_match_style(false);
    assert_eq!(cur.fg, Some(Color::Black));
    assert_eq!(cur.bg, Some(Color::LightYellow));
    assert!(cur.add_modifier.contains(Modifier::BOLD));
    assert_eq!(other.fg, Some(Color::Black));
    assert_eq!(other.bg, Some(Color::LightYellow));
    assert!(!other.add_modifier.contains(Modifier::BOLD));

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
