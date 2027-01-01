//! FIX-CURSEARCH-VIEW：`n/N` 行号定位与长行水平窗口回归。

use super::*;
use ratatui::style::{Modifier, Style};

#[test]
fn fix_curseatch_view_1_n_follows_commit_line_index_and_renders_cursearch() {
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("doc.md");
    let text = "intro\nneedle one\nplain\nneedle two\nend\n";
    fs::write(&path, text).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.config.ui.layout = Some("single".to_owned());
    state.active_tab_mut().viewer = Some(crate::tab::ViewerState {
        path: Some(path.clone()),
        ..Default::default()
    });
    let width = crate::app::preview::markdown_preview_width(&state, 60);
    let rendered: Vec<ratatui::text::Line<'static>> =
        text.lines().map(ratatui::text::Line::from).collect();
    state
        .md_preview
        .insert(path.clone(), (path.clone(), width, rendered));

    let lines = state.markdown_viewer_lines().unwrap();
    state
        .active_tab_mut()
        .viewer_search_commit_lines("needle", &lines);
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().match_line, 0);

    // 模拟查看器 n：按 occurrence 序号前进到第二匹配。
    {
        let active = state.active;
        let v = state.tabs[active].viewer.as_mut().unwrap();
        let mut nav = crate::app::preview_nav::PreviewNav {
            scroll: &mut v.scroll,
            line_count: lines.len(),
            query: &mut v.query,
            match_index: &mut v.match_line,
            visual: &mut v.visual,
            y_pending: &mut v.y_pending,
            g_pending: &mut v.g_pending,
            z_pending: &mut v.z_pending,
            zoom: &mut v.zoom,
            goto_line: &mut state.viewer_goto_line,
        };
        nav.handle_key(KeyCode::Char('n'), false, None, 6, &lines);
    }
    assert_eq!(
        state.active_tab().viewer.as_ref().unwrap().match_line,
        1,
        "n 后 match_line 必须是下一匹配 occurrence 序号"
    );

    let area = ratatui::layout::Rect::new(0, 0, 60, 7);
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(60, 7)).unwrap();
    t.draw(|f| crate::app::preview::render_view_content(f, &state, area))
        .unwrap();
    let buf = t.backend().buffer();
    let row = |y: u16| -> String { (0..60u16).map(|x| buf[(x, y)].symbol()).collect() };
    let rows: Vec<u16> = (0..7u16).filter(|&y| row(y).contains("needle")).collect();
    assert_eq!(rows.len(), 2);
    let style_at = |y: u16| -> Style {
        let x = row(y).find('n').unwrap() as u16;
        buf[(x, y)].style()
    };
    // 行 3（第二匹配）为 CurSearch，行 1 恢复 Search。
    assert_eq!(
        style_at(rows[1]).bg,
        crate::app::render::query_match_style(true).bg
    );
    assert!(
        style_at(rows[1])
            .add_modifier
            .contains(Modifier::BOLD | Modifier::UNDERLINED)
    );
    assert_eq!(
        style_at(rows[0]).bg,
        crate::app::render::query_match_style(false).bg
    );
}

#[test]
fn fix_curseatch_view_2_long_line_match_shifted_into_viewport() {
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("long.txt");
    let long = format!("{}NEEDLE{}", "a".repeat(120), "b".repeat(20));
    fs::write(&path, &long).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.config.ui.layout = Some("single".to_owned());
    // FIX-LONG-LINE-WRAP-1：本用例验证 nowrap 水平窗口；wrap 默认开启时改走软换行显示。
    state.config.preview.wrap_lines = false;
    state.active_tab_mut().viewer = Some(crate::tab::ViewerState {
        path: Some(path.clone()),
        query: Some("NEEDLE".to_owned()),
        match_line: 0,
        ..Default::default()
    });
    let area = ratatui::layout::Rect::new(0, 0, 40, 4);
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(40, 4)).unwrap();
    t.draw(|f| crate::app::preview::render_view_content(f, &state, area))
        .unwrap();
    let buf = t.backend().buffer();
    let rows: Vec<String> = (0..4u16)
        .map(|y| (0..40u16).map(|x| buf[(x, y)].symbol()).collect::<String>())
        .collect();
    let all = rows.join("\n");
    assert!(all.contains("NEEDLE"), "长行匹配应水平移入视口: {all}");
    // Windows 临时路径标题行可能含大写 N（RUNNER~1），只在含 NEEDLE 的内容行内定位。
    let y = rows
        .iter()
        .position(|r| r.contains("NEEDLE"))
        .unwrap_or_else(|| panic!("匹配应在内容行可见: {all}")) as u16;
    let x = (1..40u16)
        .find(|&x| buf[(x, y)].symbol() == "N")
        .unwrap_or_else(|| panic!("匹配应在内容行可见: {all}"));
    let style = buf[(x, y)].style();
    // 与同文字背景（非匹配片段）对比，主题无关地验证 CurSearch 底色强区分
    let plain_bg = buf[(x - 1, y)].style().bg;
    assert_ne!(style.bg, plain_bg, "CurSearch 底色应区别于普通文本: {all}");
    assert_ne!(
        crate::app::render::query_match_style(true).bg,
        crate::app::render::query_match_style(false).bg
    );
    assert!(
        style
            .add_modifier
            .contains(Modifier::BOLD | Modifier::UNDERLINED)
    );
}

#[test]
fn fix_curseatch_occ_real_readme_and_agents_sequence() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for name in ["README.md", "AGENTS.md"] {
        let path = root.join(name);
        let text = fs::read_to_string(&path).unwrap();
        let lines = pulldown_cmark_mdcat::ratatui::text_from_str(&text, 80)
            .unwrap()
            .iter()
            .map(|l| {
                l.spans
                    .iter()
                    .map(|s| s.content.as_ref())
                    .collect::<String>()
            })
            .collect::<Vec<_>>();
        let occ = crate::tab::all_match_occurrences(&lines, "docs");
        assert!(occ.len() > 10, "{name} 应有足够多 docs 出现");
        let mut state = AppState::new(Tab::from_physical(root, Config::default()).unwrap());
        state.active_tab_mut().viewer = Some(crate::tab::ViewerState {
            path: Some(path.clone()),
            ..Default::default()
        });
        state
            .active_tab_mut()
            .viewer_search_commit_lines("docs", &lines);
        // 模拟真实终端 24 行：viewport_h=23，viewer_content_height=19
        let content_h = 23u16.saturating_sub(1).saturating_sub(3) as usize;
        let mut seq = Vec::new();
        for _ in 0..occ.len() {
            state
                .active_tab_mut()
                .viewer_jump_match_lines_with_viewport(true, "docs", &lines, content_h);
            let v = state.active_tab().viewer.as_ref().unwrap();
            let cur_ord = v.match_line;
            let target_line = occ[cur_ord].0;
            assert!(
                target_line >= v.scroll && target_line < v.scroll + content_h,
                "{name} occurrence {} 行 {} 不在视口 [{}..{})",
                cur_ord + 1,
                target_line,
                v.scroll,
                v.scroll + content_h
            );
            seq.push(cur_ord + 1);
        }
        let mut expected: Vec<usize> = (2..=occ.len()).collect();
        expected.push(1);
        assert_eq!(seq, expected, "{name} n 顺序应连续覆盖全部 occurrence");
    }
}
