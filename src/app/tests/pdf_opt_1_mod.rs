//! PDF-OPT-1：取消 64 MiB 单页限制与文本回退查看器支持回归。

use super::*;
use ratatui::style::Modifier;

#[test]
fn pdf_opt_1_text_fallback_supports_viewer_scroll_and_search() {
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    let tmp = TempDir::new().unwrap();
    let p = tmp.path().join("doc.pdf");
    fs::write(&p, b"%PDF-1.4\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.config.ui.layout = Some("single".to_owned());
    state.active_tab_mut().viewer = Some(crate::tab::ViewerState {
        path: Some(p.clone()),
        query: Some("needle".to_owned()),
        match_line: 1,
        scroll: 1,
        ..Default::default()
    });
    state.special_preview.insert(
        p.clone(),
        (
            p.clone(),
            vec!["needle one".to_owned(), "needle two".to_owned()],
        ),
    );
    // 查看器行集供 `/`、`n/N`、`:N` 与滚动定位使用。
    assert_eq!(
        state.markdown_viewer_lines(),
        Some(vec!["needle one".to_owned(), "needle two".to_owned()])
    );
    let area = ratatui::layout::Rect::new(0, 0, 60, 6);
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(60, 6)).unwrap();
    t.draw(|f| crate::app::preview::render_view_content(f, &state, area))
        .unwrap();
    let b = t.backend().buffer();
    let all = (0..6u16)
        .map(|y| (0..60u16).map(|x| b[(x, y)].symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        all.contains("needle two"),
        "文本回退应尊重 viewer.scroll: {all}"
    );
    assert!(!all.contains("needle one"), "已滚出首行不应显示: {all}");
    let bold_n = (0..6u16)
        .find(|&y| {
            (0..60u16).any(|x| {
                b[(x, y)].symbol() == "n" && b[(x, y)].style().add_modifier.contains(Modifier::BOLD)
            })
        })
        .expect("当前匹配应加粗");
    assert!(bold_n >= 1);
}

#[test]
fn fix_pdf_text_worker_spawned_with_default_image_pages() {
    let tmp = TempDir::new().unwrap();
    let p = tmp.path().join("text.pdf");
    fs::write(&p, b"%PDF-1.4\n%%EOF\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    assert_eq!(state.config.preview.pdf_image_pages, 1);
    assert!(crate::state::is_heavy_preview(&p, false, 1));
    state.ensure_special_preview_at_width(&p, false, 80);
    assert_eq!(state.special_pending.as_deref(), Some(p.as_path()));
}
