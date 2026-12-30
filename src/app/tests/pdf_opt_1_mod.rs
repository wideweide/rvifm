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
    assert!(
        all.contains("2 ▶") || all.contains("2 │"),
        "统一文本组件应显示行号 gutter: {all}"
    );
    let cur = (0..6u16).find_map(|y| {
        (0..60u16)
            .find(|&x| {
                b[(x, y)].symbol() == "n" && b[(x, y)].style().add_modifier.contains(Modifier::BOLD)
            })
            .map(|x| (x, y))
    });
    let (x, y) = cur.expect("当前匹配应 CurSearch 加粗");
    let style = b[(x, y)].style();
    assert_eq!(style.bg, Some(Color::Rgb(255, 165, 0)));
    assert!(style.add_modifier.contains(Modifier::UNDERLINED));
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

#[test]
fn fix_pdf_stable_1_stale_special_result_clears_pending() {
    let tmp = TempDir::new().unwrap();
    let p = tmp.path().join("scan.pdf");
    fs::write(&p, b"%PDF-1.4\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.special_pending = Some(p.clone());
    state.preview_generation = 10;
    let payload = crate::preview::ViewerPayload {
        path: p.clone(),
        lines: vec!["text".to_owned()],
        total: 1,
        hex: false,
    };
    state
        .preview_tx
        .send(crate::state::PreviewJobResult {
            generation: 9, // 视觉页 worker 推进了代次 → 过期
            kind: crate::state::PreviewJobKind::Special,
            payload,
            image: None,
        })
        .unwrap();
    state.drain_preview_results();
    assert_eq!(
        state.special_pending, None,
        "过期 special 结果也必须清 pending，避免 PDF 文本重试卡死"
    );
}

#[test]
fn fix_pdf_hint_no_text_layer_placeholder() {
    let tmp = TempDir::new().unwrap();
    let p = tmp.path().join("scan.pdf");
    // 空内容流 → pdf-inspector 判 NeedsVisual（无文本层）
    let objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>".to_vec(),
    ];
    let mut buf = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, body) in objects.iter().enumerate() {
        offsets.push(buf.len());
        buf.extend(format!("{} 0 obj\n", i + 1).bytes());
        buf.extend_from_slice(body);
        buf.extend_from_slice(b"\nendobj\n");
    }
    let xref_at = buf.len();
    buf.extend(format!("xref\n0 {}\n", objects.len() + 1).bytes());
    buf.extend_from_slice(b"0000000000 65535 f \n");
    for off in &offsets {
        buf.extend(format!("{off:010} 00000 n \n").bytes());
    }
    let doc = format!(
        "{}trailer\n<< /Root 1 0 R /Size {} >>\nstartxref\n{xref_at}\n%%%%EOF\n",
        String::from_utf8(buf).unwrap(),
        objects.len() + 1
    );
    fs::write(&p, doc).unwrap();
    let preview = crate::preview::render_preview(&p, 20);
    let texts = preview.line_texts().join("\n");
    assert!(
        !texts.contains("PDF 文本层不足"),
        "应移除 PDF 文本层不足过渡层: {texts}"
    );
    assert!(texts.contains("scan.pdf"), "应显示中性元数据文本: {texts}");
}

#[test]
fn fix_pdf_visual_wait_shows_braille_not_metadata() {
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    // 无文本层 PDF（空内容流）
    let objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>".to_vec(),
    ];
    let mut buf = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, body) in objects.iter().enumerate() {
        offsets.push(buf.len());
        buf.extend(format!("{} 0 obj\n", i + 1).bytes());
        buf.extend_from_slice(body);
        buf.extend_from_slice(b"\nendobj\n");
    }
    let xref_at = buf.len();
    buf.extend(format!("xref\n0 {}\n", objects.len() + 1).bytes());
    buf.extend_from_slice(b"0000000000 65535 f \n");
    for off in &offsets {
        buf.extend(format!("{off:010} 00000 n \n").bytes());
    }
    let doc = format!(
        "{}trailer\n<< /Root 1 0 R /Size {} >>\nstartxref\n{xref_at}\n%%%%EOF\n",
        String::from_utf8(buf).unwrap(),
        objects.len() + 1
    );
    let tmp = TempDir::new().unwrap();
    let p = tmp.path().join("scan.pdf");
    fs::write(&p, doc).unwrap();
    assert!(matches!(
        crate::pdf::preview_pdf(&p),
        crate::pdf::PdfPreview::NeedsVisual
    ));
    let lines = crate::preview::load_special_preview_lines_with_cancel(
        &p,
        false,
        &Default::default(),
        None,
    );
    assert!(lines.is_empty(), "无文本 PDF 不填充元数据文本: {lines:?}");

    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.config.ui.layout = Some("single".to_owned());
    state.active_tab_mut().preview_focus = true;
    state.active_tab_mut().viewer = Some(crate::tab::ViewerState {
        path: Some(p.clone()),
        page: 1, // 模拟多页翻页等待
        ..Default::default()
    });
    state.pdf_page_pending = Some((p.clone(), 1));
    let area = ratatui::layout::Rect::new(0, 0, 60, 6);
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(60, 6)).unwrap();
    t.draw(|f| crate::app::preview::render_view_content(f, &state, area))
        .unwrap();
    let buf = t.backend().buffer();
    let all = (0..6u16)
        .map(|y| (0..60u16).map(|x| buf[(x, y)].symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        all.replace(' ', "").contains("加载中"),
        "应直接显示加载中: {all}"
    );
    assert!(
        !all.contains("二进制/不可读预览"),
        "不得显示元数据过渡层: {all}"
    );
}

#[test]
fn fix_meta_tail_pdf_first_frame_shows_loading_under_metadata() {
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    let tmp = TempDir::new().unwrap();
    let p = tmp.path().join("scan.pdf");
    fs::write(&p, b"%PDF-1.4\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.config.ui.layout = Some("single".to_owned());
    state.active_tab_mut().preview_focus = true;
    state.active_tab_mut().viewer = Some(crate::tab::ViewerState {
        path: Some(p.clone()),
        page: 0,
        ..Default::default()
    });
    state.pdf_page_pending = Some((p.clone(), 0));
    let area = ratatui::layout::Rect::new(0, 0, 60, 13);
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(60, 13)).unwrap();
    t.draw(|f| crate::app::preview::render_view_content(f, &state, area))
        .unwrap();
    let buf = t.backend().buffer();
    let all = (0..13u16)
        .map(|y| (0..60u16).map(|x| buf[(x, y)].symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(all.contains("Size"), "首帧保留元数据字段: {all}");
    assert!(
        all.replace(' ', "").contains("▸⠋加载中") || all.replace(' ', "").contains("▸[⋯]加载中"),
        "首帧在元数据尾部显示盲文加载: {all}"
    );
    assert!(!all.contains("▸ …"), "不得显示静态占位: {all}");
}
