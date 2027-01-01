use super::*;

#[test]
fn m615_remote_large_file_has_no_local_preview_path() {
    // M61-5：远端 Location 不产生本地 preview_path → 不会整文件读取，仅元数据。
    let tmp = TempDir::new().unwrap();
    let mut tab = Tab::from_physical(tmp.path(), Config::default()).unwrap();
    tab.location = Location::Remote {
        remote: "demo".to_owned(),
        path: PathBuf::from("/logs/huge.log"),
    };
    assert!(tab.preview_path().is_none());
    assert!(
        std::fs::metadata(tmp.path()).is_ok(),
        "本地目录仍可读（对照组）"
    );
}

#[test]
fn m604_archive_preview_lines_load_in_worker() {
    // M60-4：归档成员列表的解析在后台完成，UI 侧只持有行结果。
    let tmp = TempDir::new().unwrap();
    let zip = tmp.path().join("bundle.zip");
    crate::archive::make_test_zip(&zip);
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.ensure_special_preview(&zip, false);
    assert!(state.special_pending.is_some());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while state.special_preview.peek(&zip).is_none() && std::time::Instant::now() < deadline {
        state.drain_preview_results();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let (path, lines) = state.special_preview.peek(&zip).expect("后台列目录应完成");
    assert_eq!(path, &zip);
    assert!(!lines.is_empty());
}

#[test]
fn m603_image_decode_runs_off_ui_thread() {
    // M60-3：后台解码生成 DynamicImage，UI 线程只持有结果。
    let tmp = TempDir::new().unwrap();
    let png = tmp.path().join("one.png");
    image::DynamicImage::new_rgb8(2, 2).save(&png).unwrap();
    assert_eq!(crate::image::decode(&png).unwrap().width(), 2);
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.ensure_image_preview(&png);
    assert!(state.image_pending.is_some());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while state.image_cache.peek(&(png.clone(), 0)).is_none()
        && std::time::Instant::now() < deadline
    {
        state.drain_preview_results();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let img = state
        .image_cache
        .peek(&(png.clone(), 0))
        .expect("后台解码应完成");
    assert_eq!(img.width(), 2);
}

#[test]
fn m601_async_preview_discards_stale_generation() {
    // M60-1：只接受当前代次的后台结果；快速切换的中间载荷被丢弃。
    let tmp = TempDir::new().unwrap();
    let a = tmp.path().join("a.txt");
    let b = tmp.path().join("b.txt");
    fs::write(&a, "one\n").unwrap();
    fs::write(&b, "one\ntwo\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().view_mode = true;
    state.active_tab_mut().viewer = None;
    let payload_a = crate::preview::load_viewer_payload(&a);
    let payload_b = crate::preview::load_viewer_payload(&b);
    assert_eq!(payload_b.lines.len(), 2);
    state.preview_generation = 2;
    state
        .preview_tx
        .send(crate::state::PreviewJobResult {
            generation: 1,
            kind: crate::state::PreviewJobKind::Viewer,
            payload: payload_a,
            image: None,
        })
        .unwrap();
    state
        .preview_tx
        .send(crate::state::PreviewJobResult {
            generation: 2,
            kind: crate::state::PreviewJobKind::Viewer,
            payload: payload_b,
            image: None,
        })
        .unwrap();
    state.drain_preview_results();
    let viewer = state.active_tab().viewer.as_ref().unwrap();
    assert_eq!(viewer.path.as_deref(), Some(b.as_path()));
    assert_eq!(viewer.line_count, 2);
}

#[test]
fn m803_preview_uses_titled_frame_not_blue_border() {
    // M59-7：Tab 进入预览后用蓝色加粗边框标识焦点区。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "hello").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().view_mode = true;
    state.active_tab_mut().preview_focus = true;
    state.active_tab_mut().viewer = Some(crate::tab::ViewerState {
        scroll: 0,
        line_count: 1,
        total_lines: 1,
        query: None,
        match_line: 0,
        hex: false,
        page: 0,
        path: Some(tmp.path().join("a.txt")),

        g_pending: None,
        z_pending: false,
        zoom: false,
        visual: None,
        y_pending: false,
    });
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 20)).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    // M80-3：标题框与目录栏同源，不再用蓝色第二层边框。
    let blue = (0..80u16).any(|x| (0..20u16).any(|y| buf[(x, y)].fg == Color::Blue));
    assert!(!blue, "不应再叠加蓝色边框");
    let mut all = String::new();
    for y in 0..20u16 {
        for x in 0..80u16 {
            all.push_str(buf[(x, y)].symbol());
        }
    }
    assert!(all.contains("a.txt"), "预览标题应显示文件路径: {all}");
}

#[test]
fn m596_current_preview_path_shows_pending_target() {
    // M118-8：当前光标文件优先——防抖期间渲染目标文件内容（不再停留旧文件）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "AAA-committed").unwrap();
    fs::write(tmp.path().join("b.txt"), "BBB-pending").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().cursor = 1; // 光标在 b.txt
    state.active_tab_mut().view_mode = true;
    state.active_tab_mut().viewer = Some(crate::tab::ViewerState {
        scroll: 0,
        line_count: 1,
        total_lines: 1,
        query: None,
        match_line: 0,
        hex: false,
        page: 0,
        path: Some(tmp.path().join("a.txt")),

        g_pending: None,
        z_pending: false,
        zoom: false,
        visual: None,
        y_pending: false,
    });
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 20)).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let all: String = (0..20)
        .map(|y| {
            (0..80)
                .map(|x| terminal.backend().buffer()[(x, y)].symbol())
                .collect::<String>()
        })
        .collect();
    assert!(all.contains("BBB-pending"), "应渲染当前光标文件: {all}");
    assert!(!all.contains("AAA-committed"), "不应停留旧文件: {all}");
}

#[test]
fn m763_frecency_preview_defaults_off() {
    assert!(!Config::default().preview.frecency_preview);
    let parsed: Config = toml::from_str("[preview]\nfrecency_preview = true\n").unwrap();
    assert!(parsed.preview.frecency_preview);
}

#[test]
fn m598_frecency_tab_enters_preview_and_backtab_is_disabled() {
    // M86-2：Tab 进预览；frecency 打开期间 Shift+Tab 不再切左右栏。
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    assert!(!state.config.preview.fixed_side);
    state.active_tab_mut().pane_frecency = Some(crate::tab::FrecencyPane {
        sort_mode: crate::tab::FrecencySortMode::Frecency,
        entries: Vec::new(),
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
    // M107-3：Tab 仅在预览已打开（w）后才切换焦点。
    state
        .active_tab_mut()
        .pane_frecency
        .as_mut()
        .unwrap()
        .preview_open = true;
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Tab,
        KeyModifiers::NONE,
    );
    assert!(
        state
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .preview_focus
    );
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Left);
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::BackTab,
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Left);
    assert!(
        state
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .preview_focus,
        "BackTab 不改变预览焦点"
    );
}

#[test]
fn m592_archive_preview_viewer_navigates_and_highlights() {
    // M59-2/3：归档成员走临时副本路径，viewer 有真实行数且 j/k 可滚动；
    // 临时文件保留扩展名 → 同源语法高亮可用。
    let tmp = TempDir::new().unwrap();
    let member = tmp.path().join("sample.rs");
    let body = (0..60)
        .map(|i| format!("fn line_{i}() {{}}\n"))
        .collect::<String>();
    fs::write(&member, body).unwrap();
    let mut tab = Tab::from_physical(tmp.path(), Config::default()).unwrap();
    tab.view_mode = true;
    tab.archive_preview_tmp = Some(member.clone());
    tab.archive_preview_key = Some("host.zip:dir/sample.rs".to_owned());
    tab.activate_viewer();
    let viewer = tab.viewer.as_ref().unwrap();
    assert_eq!(viewer.path.as_deref(), Some(member.as_path()));
    assert_eq!(viewer.line_count, 60);
    assert!(!viewer.hex, "文本成员不应走 hex");
    tab.viewer_scroll(1, 10);
    assert_eq!(tab.viewer.as_ref().unwrap().scroll, 1);
    let lines = vec!["fn main() {}".to_owned()];
    assert!(crate::highlight::styled_lines(&member, &lines, true).is_some());
}

#[test]
fn m586_multiline_command_preview_lines() {
    // M58-6：多行候选拆成完整预览行；单行候选不产生预览。
    assert_eq!(
        command_preview_lines("for f in *\ndo echo $f\ndone"),
        vec!["for f in *", "do echo $f", "done"]
    );
    assert_eq!(command_preview_lines("ls -la").len(), 1);
}

#[test]
fn m538_preview_debounce_skips_rapid_targets() {
    // M53-8/PREVIEW-DEBOUNCE：快速切换期间的中间目标不应立即重建预览。
    assert!(!crate::tab::preview_debounce_due(
        std::time::Instant::now(),
        100
    ));
    let old = std::time::Instant::now() - std::time::Duration::from_millis(200);
    assert!(crate::tab::preview_debounce_due(old, 100));
}

#[test]
fn fix15_cached_md_revisit_skips_loading_pending() {
    // FIX-15 回归：`w` 打开预览后快速 j/k（或鼠标点击）移动，回访**已渲染
    // 完成**的 md 不得重新进入 pending/「加载中」占位路径——此前
    // viewer.path 只由文本 Viewer 载荷更新、md 冻结在 `w` 激活文件，导致
    // 每次回访（哪怕缓存命中）都设 pending，预览区反复闪「加载中」。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.md"), "# a\n").unwrap();
    fs::write(tmp.path().join("b.md"), "# b\n").unwrap();
    fs::write(tmp.path().join("c.md"), "# c\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().view_mode = true;
    state.active_tab_mut().activate_viewer(); // `w`：viewer 落在 a.md
    let width = crate::app::preview::markdown_preview_width(&state, 80);
    // b.md 已渲染完成（模拟 md 后台结果到达后的缓存命中）。
    let b = tmp.path().join("b.md");
    state.md_preview.insert(
        b.clone(),
        (
            b.clone(),
            width,
            vec![ratatui::text::Line::from("B rendered")],
        ),
    );
    // 光标移到 b.md（preview_target 跟随）。
    state.active_tab_mut().cursor = 1;
    state.refresh_viewer_async(width);
    assert!(
        state.active_tab().viewer_pending.is_none(),
        "回访已缓存的 md 不得进入 pending/加载中占位: {:?}",
        state.active_tab().viewer_pending
    );
    // 未缓存目标（c.md）仍应设 pending——真实加载的反馈保留。
    state.active_tab_mut().viewer = Some(crate::tab::ViewerState {
        path: Some(b.clone()),
        ..Default::default()
    });
    state.active_tab_mut().cursor = 2;
    state.active_tab_mut().viewer_pending = None;
    state.refresh_viewer_async(width);
    assert!(
        state.active_tab().viewer_pending.is_some(),
        "未缓存目标仍应设 pending（加载反馈）: {:?}",
        state.active_tab().viewer_pending
    );
    assert!(
        state.active_tab().viewer_pending.as_ref().unwrap().0 == tmp.path().join("c.md"),
        "pending 应为当前目标 c.md"
    );
}

#[test]
fn fix16_stale_result_does_not_commit_viewer_target() {
    // FIX-16：md drain 忽略 generation 同步行数，但过期结果不得改写
    // viewer.path——否则 follow 立刻对当前目标设 pending，残余闪烁。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.md"), "# a\n").unwrap();
    fs::write(tmp.path().join("b.md"), "# b\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().view_mode = true;
    state.active_tab_mut().activate_viewer(); // viewer.path = a.md
    let a = tmp.path().join("a.md");
    let b = tmp.path().join("b.md");
    state.active_tab_mut().cursor = 1; // 当前目标 = b.md
    // 当前目标结果先提交，viewer.path = b.md。
    state
        .active_tab_mut()
        .commit_viewer_target(b.clone(), 10, 10);
    // 过期 a.md 结果到达：不得把目标改回旧文件。
    state.active_tab_mut().commit_viewer_target(a.clone(), 9, 9);
    assert_eq!(
        state
            .active_tab()
            .viewer
            .as_ref()
            .and_then(|v| v.path.clone()),
        Some(b.clone()),
        "过期结果不得把 viewer.path 改回旧文件"
    );
    state.active_tab_mut().viewer.as_mut().unwrap().scroll = 4;
    state.active_tab_mut().commit_viewer_target(b.clone(), 3, 3);
    assert_eq!(
        state.active_tab().viewer.as_ref().unwrap().scroll,
        2,
        "滚动只钳制不跳顶"
    );
}

#[test]
fn fix16_ready_special_target_skips_viewer_job() {
    // FIX-16：已缓存的 Office/归档结果回访不得投递文本 Viewer 载荷
    // （否则结果到达后整体替换 viewer 状态、丢 debounce 与滚动）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "text").unwrap();
    let doc = tmp.path().join("demo.docx");
    fs::write(&doc, b"x").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().view_mode = true;
    state.active_tab_mut().activate_viewer(); // viewer.path = a.txt
    state
        .special_preview
        .insert(doc.clone(), (doc.clone(), vec!["cached".to_owned()]));
    state.active_tab_mut().cursor = 1; // 目标 = demo.docx，与 viewer.path 不同
    let before = state.preview_generation;
    state.refresh_viewer_async(80);
    assert_eq!(
        state.preview_generation, before,
        "已缓存特例不应投递 Viewer 载荷"
    );
    assert!(
        state.active_tab().viewer_pending.is_none(),
        "已缓存特例不应进入 pending/加载中"
    );
}

#[test]
fn m535_quick_text_preview_shows_at_least_36_lines() {
    // M53-5：快速预览按行截取至少 36 行（充满预览区），不再截 300 字。
    let tmp = TempDir::new().unwrap();
    let mut content = String::new();
    for i in 0..100 {
        content.push_str(&format!("line-{i:03} {}\n", "x".repeat(40)));
    }
    fs::write(tmp.path().join("long.txt"), content).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().toggle_view();
    let backend = ratatui::backend::TestBackend::new(120, 60);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut text = String::new();
    for y in 0..buf.area.height {
        for x in 41..120u16 {
            text.push_str(buf[(x, y)].symbol());
        }
    }
    assert!(!text.contains("快速预览仅前 300 字"));
    assert!(
        text.contains("line-035"),
        "至少展示 36 行: {}",
        &text[..text.len().min(200)]
    );
}

#[test]
fn m533_archive_member_preview_and_readonly_open() {
    // M53-3：归档成员解临时副本（预览与系统 opener 共用，不写归档内）。
    let tmp = TempDir::new().unwrap();
    let zip = tmp.path().join("b.zip");
    crate::archive::make_test_zip(&zip);
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let _ = state.active_tab_mut().navigate_to(
        crate::tab::Location::Archive {
            host: zip.clone(),
            inner: PathBuf::new(),
        },
        Config::default(),
    );
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "readme.md")
        .unwrap();
    state.active_tab_mut().cursor = idx;
    let before = fs::read(&zip).unwrap();
    let copy = extract_member_to_temp(&mut state, &zip, "readme.md").unwrap();
    assert_eq!(fs::read_to_string(&copy).unwrap(), "hi");
    assert!(state.temp_opens.contains(&copy));

    // `l`/Enter 走 open_selected → 临时副本交系统 opener（cfg(test) 不真启动 GUI）。
    let mut msg = None;
    open_selected(&mut state, &mut msg);
    // M78-1：默认文本 opener 为 block vim，可能转交 pending_external；两者皆可。
    assert!(
        msg.as_deref().is_some_and(|m| m.contains("只读副本")) || state.pending_external.is_some(),
        "{msg:?} pending={:?}",
        state.pending_external
    );
    assert_eq!(fs::read(&zip).unwrap(), before, "归档未被修改");
}

#[test]
fn m521_frecency_default_opposite_preview_and_view_always_opposite() {
    // M52-1：默认 fixed_side=false → frecency 列表在焦点栏、预览在对侧；
    // `:view` 不受开关影响，焦点在右时查看器仍在左栏。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("alpha.txt"), "A").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    assert!(!state.config.preview.fixed_side, "默认动态对侧");
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    state.active_tab_mut().pane_frecency = Some(crate::tab::FrecencyPane {
        sort_mode: crate::tab::FrecencySortMode::Frecency,
        entries: vec![crate::frecency::ScoredEntry {
            path: tmp.path().join("alpha.txt").to_string_lossy().into_owned(),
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
    let backend = ratatui::backend::TestBackend::new(80, 12);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|f| crate::app::render::render_frecency_panes(f, &state))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let text = |x0: u16, x1: u16| -> String {
        (x0..x1)
            .map(|x| buf[(x, 1)].symbol().to_owned())
            .collect::<String>()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect()
    };
    assert!(
        text(41, 80).contains("recency"),
        "焦点右 → 列表在右: {}",
        text(41, 80)
    );
    assert!(
        !text(0, 40).contains("Frecency"),
        "预览在左: {}",
        text(0, 40)
    );

    // `:view` 焦点右 → 查看器占左栏（与开关无关）。
    state.active_tab_mut().pane_frecency = None;
    state.active_tab_mut().toggle_view(); // 正确激活 viewer（含 ViewerState）
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut left = String::new();
    for y in 1..5u16 {
        for x in 0..40u16 {
            left.push_str(buf[(x, y)].symbol());
        }
    }
    // M83：长临时路径会截断标题（macOS/Windows），断言查看器正文「A」更稳。
    assert!(left.contains('A'), "左侧应渲染查看器正文: {left}");

    // Tab 进出预览焦点与侧别无关：焦点保持在右栏。
    state.active_tab_mut().view_mode = true;
    let mut input = crate::app::InputState::default();
    press(&mut state, &mut input, KeyCode::Tab, KeyModifiers::NONE);
    assert!(state.active_tab().preview_focus, "Tab 进入预览");
    assert_eq!(
        state.active_tab().focus,
        crate::tab::Focus::Right,
        "焦点不跳栏"
    );
    press(&mut state, &mut input, KeyCode::Tab, KeyModifiers::NONE);
    assert!(!state.active_tab().preview_focus, "Tab 返回列表");
}

#[test]
fn m831_text_preview_has_no_quick_marker() {
    // M83-1：文本不再两段式——未获焦与获焦都不显示「快速」标记。
    let tmp = TempDir::new().unwrap();
    // 单行 400 字符：快速态第二行会出现截断提示，全量态无此提示。
    let long: String = (0..60).map(|i| format!("line-{i:03}\n")).collect();
    fs::write(tmp.path().join("long.txt"), &long).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().toggle_view();
    state.active_tab_mut().cursor = 0;
    let backend = ratatui::backend::TestBackend::new(80, 12);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    let dump = |terminal: &ratatui::Terminal<ratatui::backend::TestBackend>| -> String {
        let buf = terminal.backend().buffer();
        (0..buf.area.height)
            .flat_map(|y| (0..buf.area.width).map(move |x| buf[(x, y)].symbol().to_owned()))
            .collect()
    };
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let quick = dump(&terminal).replace(' ', "");
    assert!(!quick.contains("快速"), "未获焦也无快速标记: {quick}");
    assert!(quick.contains("line-000"), "首行可见: {quick}");

    state.active_tab_mut().preview_focus = true;
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let full = dump(&terminal).replace(' ', "");
    assert!(!full.contains("快速"), "获焦后无快速提示: {full}");
    assert!(full.contains("line-000"), "获焦后首行仍可见: {full}");
}

#[test]
fn m491_frecency_preview_fixed_on_right() {
    // M52-1：显式 fixed_side=true 时固定右侧——标题/列表在左，预览在右；
    // Tab 只切预览焦点（默认 false 的动态布局另测）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("alpha.txt"), "A").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.config.preview.fixed_side = true;
    state.active_tab_mut().pane_frecency = Some(crate::tab::FrecencyPane {
        sort_mode: crate::tab::FrecencySortMode::Frecency,
        entries: vec![crate::frecency::ScoredEntry {
            path: tmp.path().join("alpha.txt").to_string_lossy().into_owned(),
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
    let backend = ratatui::backend::TestBackend::new(80, 12);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|f| crate::app::render::render_frecency_panes(f, &state))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let row = |y: u16, x0: u16, x1: u16| -> String {
        (x0..x1).map(|x| buf[(x, y)].symbol().to_owned()).collect()
    };
    assert!(
        row(1, 0, 40).contains("Frecency"),
        "标题在左: {}",
        row(1, 0, 40)
    );
    assert!(
        !row(1, 41, 80).contains("Frecency"),
        "标题不在右: {}",
        row(1, 41, 80)
    );

    state
        .active_tab_mut()
        .pane_frecency
        .as_mut()
        .unwrap()
        .preview_open = true;
    let mut input = crate::app::InputState::default();
    let outcome = press(&mut state, &mut input, KeyCode::Tab, KeyModifiers::NONE);
    assert!(matches!(outcome, Outcome::Continue));
    assert!(
        state
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .preview_focus
    );
    assert_eq!(
        state.active_tab().focus,
        crate::tab::Focus::Left,
        "焦点不切 pane"
    );
    press(&mut state, &mut input, KeyCode::Tab, KeyModifiers::NONE);
    assert!(
        !state
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .preview_focus
    );
}

#[test]
fn view_mode_toggle_switches_preview_completeness() {
    // M13-9：w/:view 切换——摘要模式长文件截断，view 模式显示完整内容；
    // 光标移动（j）后预览跟随光标文件。
    let tmp = TempDir::new().unwrap();
    let mut content = String::new();
    for i in 0..200 {
        content.push_str(&format!(
            "line {i:03}
"
        ));
    }
    fs::write(tmp.path().join("long.txt"), &content).unwrap();
    fs::write(tmp.path().join("short.txt"), "SHORT MARKER").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // M124：本测试不关注属性列，关闭以避免日期列影响断言。
    state.config.ui.attrs_column = false;

    // 摘要模式：默认截断（仅窗口高度行）。
    assert!(!state.active_tab().view_mode);
    let backend = ratatui::backend::TestBackend::new(80, 12);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut all = String::new();
    for y in 0..12u16 {
        for x in 40u16..80 {
            all.push_str(buf[(x, y)].symbol());
        }
    }
    assert!(!all.contains("line 150"), "摘要模式不应显示深处行: {all}");

    // w 开启 view 模式 → 完整内容（深处行可见）。
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg: Option<String> = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('w'),
        KeyModifiers::NONE,
    );
    assert!(state.active_tab().view_mode);
    // M42：w 不移动焦点；预览焦点只在显式 Tab 时进入。
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Left);
    assert!(!state.active_tab().preview_focus);
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut all = String::new();
    for y in 0..12u16 {
        for x in 40u16..80 {
            all.push_str(buf[(x, y)].symbol());
        }
    }
    assert!(
        all.contains("line 000") || all.contains("line 0"),
        "view 模式从文件头渲染: {all}"
    );

    // M42：Tab 显式进入预览窗格后，j 才滚动查看器视口。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Tab,
        KeyModifiers::NONE,
    );
    assert!(state.active_tab().preview_focus, "Tab 进入预览焦点");
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().scroll, 1);
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut all = String::new();
    for y in 0..12u16 {
        for x in 40u16..80 {
            all.push_str(buf[(x, y)].symbol());
        }
    }
    // 行号 gutter 存在（"   2 │"），视口从第 2 行起（line 000 滚出）。
    assert!(all.contains('│'), "应渲染行号 gutter: {all}");
    assert!(!all.contains("line 000"), "滚动后首行滚出: {all}");

    // Esc 退出查看器 → 回列表导航（M14 模型：右 pane 恢复目录列表）。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Esc,
        KeyModifiers::NONE,
    );
    assert!(!state.active_tab().view_mode);
    assert!(state.active_tab().viewer.is_none());
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut all = String::new();
    for y in 0..12u16 {
        for x in 40u16..80 {
            all.push_str(buf[(x, y)].symbol());
        }
    }
    assert!(all.contains("short.txt"), "右 pane 恢复目录列表: {all}");

    // :view toggle：关→开→关。
    let _ = exec_command_impl(&mut state, "view").unwrap();
    assert!(state.active_tab().view_mode, ":view 重新开启");
    let _ = exec_command_impl(&mut state, "view").unwrap();
    assert!(!state.active_tab().view_mode, ":view 再次关闭");
}

#[test]
fn m39_1_hex_viewer_binary_and_goto() {
    // M39-1：二进制文件 w → hex 模式（16 字节/行、ASCII 侧栏、分块读取）；
    // :goto 偏移跳转（0x/十进制、行对齐钳制）；非 hex 下 goto 拒绝。
    let tmp = TempDir::new().unwrap();
    let mut bin = vec![b'A'; 40];
    bin[10] = 0; // NUL → 二进制判定
    fs::write(tmp.path().join("prog.bin"), &bin).unwrap();
    fs::write(tmp.path().join("text.txt"), "hello\nworld\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let txt_idx = state
        .active_tab()
        .entries
        .iter()
        .position(|i| i.name == "text.txt")
        .unwrap();
    let bin_idx = state
        .active_tab()
        .entries
        .iter()
        .position(|i| i.name == "prog.bin")
        .unwrap();
    // 文本文件 → 非 hex（既有文本查看器）。
    state.active_tab_mut().cursor = txt_idx;
    state.active_tab_mut().toggle_view();
    assert!(!state.active_tab().viewer.as_ref().unwrap().hex);
    state.active_tab_mut().toggle_view();
    // UX-FIX-1218：w 默认不再自动进入 hex；显式 :binary 才打开 hex 完整视图。
    state.active_tab_mut().cursor = bin_idx;
    state.active_tab_mut().toggle_view();
    assert!(
        !state.active_tab().viewer.as_ref().unwrap().hex,
        "默认 w 二进制不自动 hex"
    );
    state.active_tab_mut().toggle_view();
    assert_eq!(
        exec_command_impl(&mut state, "binary"),
        Ok(ExecOutcome::Done {
            msg: Some("binary: hex 查看已开启（S2 j/k 滚动，Esc 关闭）".to_owned())
        })
    );
    let v = state.active_tab().viewer.as_ref().unwrap();
    assert!(v.hex);
    assert_eq!(v.line_count, 3, "40 字节 → 3 行");
    // 内容行：偏移前缀 + 十六进制 + NUL → '.'（ASCII 侧栏）。
    let lines = state.active_tab().viewer_hex_lines(10).unwrap();
    assert_eq!(lines.len(), 3);
    assert!(lines[0].starts_with("00000000"));
    assert!(lines[0].contains("41 41 41"), "十六进制字节列");
    assert!(lines[0].contains("00"), "NUL 字节");
    assert!(lines[0].contains("|AAA"), "ASCII 侧栏");
    assert!(lines[2].starts_with("00000020"), "第 3 行偏移 0x20");
    // :goto 0x20 → 行 2；:goto 100（十进制）→ 行 6 → 钳制到 2。
    assert!(exec_command_impl(&mut state, "goto 0x20").is_ok());
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().scroll, 2);
    assert!(exec_command_impl(&mut state, "goto 100").is_ok());
    assert_eq!(
        state.active_tab().viewer.as_ref().unwrap().scroll,
        2,
        "超出总行数钳制"
    );
    // 非 hex 查看器 → goto 拒绝。
    state.active_tab_mut().toggle_view();
    state.active_tab_mut().cursor = txt_idx;
    state.active_tab_mut().toggle_view();
    let r = exec_command_impl(&mut state, "goto 0x10");
    assert!(r.is_err() && r.unwrap_err().contains("需 hex"));
    // 渲染：hex 行（偏移 + ASCII 侧栏）可见——hex 行约 78 列，需宽终端
    // （80 列右 pane ~39 列会截断侧栏）。
    state.active_tab_mut().cursor = bin_idx;
    assert!(exec_command_impl(&mut state, "binary").is_ok());
    let backend = ratatui::backend::TestBackend::new(176, 12);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, Some("")))
        .unwrap();
    let buf = terminal.backend().buffer();
    let mut s = String::new();
    for y in 0..12u16 {
        for x in 0..176u16 {
            s.push_str(buf[(x, y)].symbol());
        }
    }
    assert!(s.contains("00000000"), "hex 行偏移可见: {s}");
    assert!(s.contains("AAAAAAAA"), "ASCII 侧栏可见: {s}");
}

#[test]
fn thumb_grid_command_and_render() {
    // THUMB-GRID：:thumbs 收集当前目录全部图片进网格；再执行退出；
    // 无图片目录报错；渲染标题与焦点格可见。
    fn solid_png(w: u32, h: u32) -> Vec<u8> {
        let rgba = image::RgbaImage::from_pixel(w, h, image::Rgba([255, 0, 0, 255]));
        let img = image::DynamicImage::ImageRgba8(rgba);
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.png"), solid_png(40, 20)).unwrap();
    fs::write(tmp.path().join("b.jpg"), solid_png(30, 30)).unwrap();
    fs::write(tmp.path().join("c.txt"), b"hello").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());

    assert!(exec_command_impl(&mut state, "thumbs").is_ok());
    let grid = state.active_tab().thumb_grid.as_ref().unwrap();
    assert_eq!(grid.paths.len(), 2, "仅图片条目入网格");
    assert!(state.active_tab().view_mode, "网格复用 view 模式右 pane");
    assert_eq!(grid.focus, 0);

    // 焦点移动（j/l 语义由 keys 层用 cols 计算；此处直接验证聚焦钳制）。
    state.active_tab_mut().thumb_grid.as_mut().unwrap().focus = 5;
    let backend = ratatui::backend::TestBackend::new(120, 40);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, Some("")))
        .unwrap();
    let buf = terminal.backend().buffer();
    let mut s = String::new();
    for y in 0..40u16 {
        for x in 0..120u16 {
            s.push_str(buf[(x, y)].symbol());
        }
    }
    assert!(s.contains("thumbs"), "网格标题可见: {s}");
    assert!(s.contains("a.png"), "格标题文件名可见: {s}");

    // 再执行 :thumbs → 退出网格。
    assert!(exec_command_impl(&mut state, "thumbs").is_ok());
    assert!(state.active_tab().thumb_grid.is_none());

    // 无图片目录 → 可读报错。
    let empty = TempDir::new().unwrap();
    let mut state2 = AppState::new(Tab::from_physical(empty.path(), Config::default()).unwrap());
    let r = exec_command_impl(&mut state2, "thumbs");
    assert!(r.is_err() && r.unwrap_err().contains("无图片"));
}

#[test]
fn thumb_grid_key_navigation() {
    // THUMB-GRID：网格内 j/k/h/l 按列数移动并钳制；Enter 打开选中图
    // 进入普通预览（thumb_grid 清除、viewer 指向该路径）。
    let tmp = TempDir::new().unwrap();
    for i in 0..5 {
        let rgba = image::RgbaImage::from_pixel(20, 10, image::Rgba([0, 255, 0, 255]));
        let img = image::DynamicImage::ImageRgba8(rgba);
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        fs::write(tmp.path().join(format!("im{i}.png")), out.into_inner()).unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    assert!(exec_command_impl(&mut state, "thumbs").is_ok());
    // 模拟首帧渲染写入的列数（3 列）。
    state
        .active_tab_mut()
        .thumb_grid
        .as_mut()
        .unwrap()
        .cols
        .set(3);

    let mut input = InputState::default();
    press(
        &mut state,
        &mut input,
        KeyCode::Char('l'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().thumb_grid.as_ref().unwrap().focus, 1);
    press(
        &mut state,
        &mut input,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
    );
    // 1 + 3 = 4（钳制到 n-1 = 4）。
    assert_eq!(state.active_tab().thumb_grid.as_ref().unwrap().focus, 4);
    press(
        &mut state,
        &mut input,
        KeyCode::Char('k'),
        KeyModifiers::NONE,
    );
    // 4 - 3 = 1。
    assert_eq!(state.active_tab().thumb_grid.as_ref().unwrap().focus, 1);
    press(
        &mut state,
        &mut input,
        KeyCode::Char('h'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().thumb_grid.as_ref().unwrap().focus, 0);

    // Enter：退出网格并进入该图普通预览，焦点保持在预览区（S2）。
    press(&mut state, &mut input, KeyCode::Enter, KeyModifiers::NONE);
    assert!(state.active_tab().thumb_grid.is_none());
    assert!(
        state.active_tab().preview_focus,
        "网格 Enter 后焦点应留在预览区（S2）"
    );
    let viewer = state.active_tab().viewer.as_ref().unwrap();
    assert_eq!(
        viewer.path.as_ref().unwrap(),
        &tmp.path().join("im0.png"),
        "Enter 打开焦点格图片"
    );
}

#[test]
fn m39_2_pdf_viewer_page_flip_keys() {
    // M39-2：viewer `[`/`]` 翻页——page 状态推进/回退/第 1 页停留。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("doc.pdf"), "%PDF-1.4\n%dummy").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|i| i.name == "doc.pdf")
        .unwrap();
    state.active_tab_mut().cursor = idx;
    state.active_tab_mut().toggle_view();
    let mut input = InputState::default();
    // M42：Tab 进入预览窗格后 `[`/`]` 才作用于查看器。
    press(&mut state, &mut input, KeyCode::Tab, KeyModifiers::NONE);
    assert!(state.active_tab().preview_focus);
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().page, 0);
    press(
        &mut state,
        &mut input,
        KeyCode::Char(']'),
        KeyModifiers::NONE,
    );
    press(
        &mut state,
        &mut input,
        KeyCode::Char(']'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().page, 2);
    press(
        &mut state,
        &mut input,
        KeyCode::Char('['),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().page, 1);
    press(
        &mut state,
        &mut input,
        KeyCode::Char('['),
        KeyModifiers::NONE,
    );
    press(
        &mut state,
        &mut input,
        KeyCode::Char('['),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state.active_tab().viewer.as_ref().unwrap().page,
        0,
        "第 1 页停留"
    );
}

#[test]
fn imgux_unified_page_keys_and_tiff_status() {
    // IMGUX：多页 TIFF 纳入图片预览；J/K 与 ,/. / [/] 统一翻页；
    // 计数前缀跳页；n/N 不翻页；页指示走缓存。
    let tmp = TempDir::new().unwrap();
    let tif = tmp.path().join("multi.tif");
    {
        let mut bytes = std::io::Cursor::new(Vec::new());
        {
            let mut enc = tiff::encoder::TiffEncoder::new(&mut bytes).unwrap();
            let red = [255u8, 0, 0, 255, 0, 0, 255, 0, 0, 255, 0, 0];
            let green = [0u8, 255, 0, 0, 255, 0, 0, 255, 0, 0, 255, 0];
            let blue = [0u8, 0, 255, 0, 0, 255, 0, 0, 255, 0, 0, 255];
            enc.write_image::<tiff::encoder::colortype::RGB8>(2, 2, &red)
                .unwrap();
            enc.write_image::<tiff::encoder::colortype::RGB8>(2, 2, &green)
                .unwrap();
            enc.write_image::<tiff::encoder::colortype::RGB8>(2, 2, &blue)
                .unwrap();
        }
        fs::write(&tif, bytes.into_inner()).unwrap();
    }
    assert_eq!(crate::image::probe_frame_count(&tif), 3);
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let tab = state.active_tab_mut();
    tab.cursor = tab
        .entries
        .iter()
        .position(|e| e.name == "multi.tif")
        .unwrap();
    assert!(tab.toggle_view());
    let mut input = InputState::default();
    let mut msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Tab,
        KeyModifiers::NONE,
    );
    assert!(state.active_tab().preview_focus);
    assert_eq!(
        state.active_tab().viewer.as_ref().unwrap().path.as_deref(),
        Some(tif.as_path())
    );
    assert_eq!(state.preview_page_counts(), Some((1, 3)));
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('J'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().page, 1);
    assert_eq!(state.preview_page_counts(), Some((2, 3)));
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('.'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().page, 2);
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('J'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state.active_tab().viewer.as_ref().unwrap().page,
        2,
        "末页钳制"
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char(','),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().page, 1);
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('K'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().page, 0);
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('K'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state.active_tab().viewer.as_ref().unwrap().page,
        0,
        "首页钳制"
    );
    // n/N 保留搜索语义：不改变页码。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('n'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('N'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().page, 0);
    // 计数前缀绝对跳页：3J → 第 3 页，越界钳制末页。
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
        KeyCode::Char('J'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().page, 2);
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('9'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('J'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().page, 2);
}

#[test]
fn imgux_s2_external_opener_key() {
    // IMGUX：S2 图片预览按 O 走既有 opener 链路并记录 file open；
    // 列表 Normal 的 O（实时查找）不受 S2 分支影响。
    let tmp = TempDir::new().unwrap();
    let png = tmp.path().join("a.png");
    image::DynamicImage::new_rgb8(2, 2).save(&png).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let tab = state.active_tab_mut();
    tab.cursor = tab.entries.iter().position(|e| e.name == "a.png").unwrap();
    assert!(tab.toggle_view());
    let mut input = InputState::default();
    let mut msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Tab,
        KeyModifiers::NONE,
    );
    assert!(state.active_tab().preview_focus);
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('O'),
        KeyModifiers::NONE,
    );
    assert!(
        state
            .live_recorded
            .keys()
            .any(|(_, kind, path)| *kind == 'F' && path.ends_with("a.png")),
        "O 应走 opener 成功路径并记录 file open: {:?}",
        state.live_recorded
    );
    // 非图片/PDF 目标 O 不触发打开（不 panic）。
    let mut state2 = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    fs::write(tmp.path().join("note.txt"), "text").unwrap();
    state2.active_tab_mut().refresh(Config::default()).unwrap();
    let tab = state2.active_tab_mut();
    tab.cursor = tab
        .entries
        .iter()
        .position(|e| e.name == "note.txt")
        .unwrap();
    assert!(tab.toggle_view());
    let mut input2 = InputState::default();
    let mut msg2 = None;
    press_msg(
        &mut state2,
        &mut input2,
        &mut msg2,
        KeyCode::Tab,
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state2,
        &mut input2,
        &mut msg2,
        KeyCode::Char('O'),
        KeyModifiers::NONE,
    );
    assert!(state2.live_recorded.is_empty(), "文本预览 O 不触发外部打开");
}

#[test]
fn imgux_single_image_page_key_hint() {
    let tmp = TempDir::new().unwrap();
    let png = tmp.path().join("one.png");
    image::DynamicImage::new_rgb8(2, 2).save(&png).unwrap();
    let _ = crate::image::probe_frame_count(&png);
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let tab = state.active_tab_mut();
    tab.cursor = tab
        .entries
        .iter()
        .position(|e| e.name == "one.png")
        .unwrap();
    assert!(tab.toggle_view());
    let mut input = InputState::default();
    let mut msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Tab,
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('J'),
        KeyModifiers::NONE,
    );
    assert!(
        msg.as_deref().is_some_and(|m| m.contains("单页图片")),
        "单页图片应给可读提示: {msg:?}"
    );
}

#[test]
fn imgux_s2_image_sequence_and_thumb_grid_enter() {
    // IMGUX：S2 图片序列沿用 S1 排序/过滤；j/k/h/l/gg/G/计数前缀同步光标；
    // Enter 进缩略图网格定位当前图；网格 Enter 回预览并同步光标。
    let tmp = TempDir::new().unwrap();
    for name in ["a.png", "b.png", "c.png"] {
        image::DynamicImage::new_rgb8(2, 2)
            .save(tmp.path().join(name))
            .unwrap();
    }
    fs::write(tmp.path().join("note.txt"), "x").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let cfg = state.config.clone();
    state.active_tab_mut().apply_sort(
        crate::tab::SortSpec {
            field: crate::tab::SortField::Name,
            desc: true,
        },
        cfg,
    );
    let tab = state.active_tab_mut();
    tab.cursor = tab.entries.iter().position(|e| e.name == "c.png").unwrap();
    assert!(tab.toggle_view());
    let mut input = InputState::default();
    let mut msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Tab,
        KeyModifiers::NONE,
    );
    assert!(state.active_tab().preview_focus);
    assert_eq!(
        state
            .active_tab()
            .image_sequence_position(&tmp.path().join("c.png")),
        Some((1, 3))
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state.active_tab().viewer.as_ref().unwrap().path.as_deref(),
        Some(tmp.path().join("b.png").as_path())
    );
    assert_eq!(
        state.active_tab().focused_entries()[state.active_tab().focused_cursor()].name,
        "b.png"
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state.active_tab().viewer.as_ref().unwrap().path.as_deref(),
        Some(tmp.path().join("a.png").as_path())
    );
    assert!(msg.as_deref().is_some_and(|m| m.contains("最后一张")));
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('G'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state.active_tab().viewer.as_ref().unwrap().path.as_deref(),
        Some(tmp.path().join("a.png").as_path())
    );
    // 2k 从末张上移 2 张 → 首张 c.png。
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
        KeyCode::Char('k'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state.active_tab().viewer.as_ref().unwrap().path.as_deref(),
        Some(tmp.path().join("c.png").as_path())
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('k'),
        KeyModifiers::NONE,
    );
    assert!(msg.as_deref().is_some_and(|m| m.contains("第一张")));
    // Enter 进缩略图网格：序列与 S1 排序一致，焦点定位当前图。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Enter,
        KeyModifiers::NONE,
    );
    assert!(!state.active_tab().preview_focus);
    let grid = state.active_tab().thumb_grid.as_ref().unwrap();
    assert_eq!(
        grid.paths,
        vec![
            tmp.path().join("c.png"),
            tmp.path().join("b.png"),
            tmp.path().join("a.png")
        ]
    );
    assert_eq!(grid.focus, 1);
    // 网格 l 到 a.png，Enter 回预览并同步列表光标。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('l'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Enter,
        KeyModifiers::NONE,
    );
    assert!(state.active_tab().thumb_grid.is_none());
    assert_eq!(
        state.active_tab().viewer.as_ref().unwrap().path.as_deref(),
        Some(tmp.path().join("a.png").as_path())
    );
    assert_eq!(
        state.active_tab().focused_entries()[state.active_tab().focused_cursor()].name,
        "a.png"
    );
    // :thumbs 定位当前光标图片。
    assert!(exec_command_impl(&mut state, "thumbs").is_ok());
    assert_eq!(state.active_tab().thumb_grid.as_ref().unwrap().focus, 2);
}

#[test]
fn imgux_fix3_grid_owns_keys_when_list_focus_right_and_w_clears_stale_grid() {
    // IMGUX-FIX3：S4 网格按键独立于列表/右栏焦点；h/l/j/k 循环遍历且
    // 不移动对侧目录光标；w 关闭预览清网格，再 w 显示当前文件预览而非旧网格。
    let tmp = TempDir::new().unwrap();
    for i in 0..5 {
        image::DynamicImage::new_rgb8(4, 4)
            .save(tmp.path().join(format!("im{i}.png")))
            .unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    let right_cursor = state.active_tab().right.cursor;
    assert!(exec_command_impl(&mut state, "thumbs").is_ok());
    {
        let grid = state.active_tab_mut().thumb_grid.as_mut().unwrap();
        grid.cols.set(3);
    }
    let mut input = InputState::default();
    let mut msg = None;
    // 右栏焦点下 l 必须移动网格焦点，而不是右栏目录导航/移动光标。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('l'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().thumb_grid.as_ref().unwrap().focus, 1);
    assert_eq!(state.active_tab().right.cursor, right_cursor);
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('h'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().thumb_grid.as_ref().unwrap().focus, 0);
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('h'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state.active_tab().thumb_grid.as_ref().unwrap().focus,
        4,
        "首项左移循环到末项"
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('l'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state.active_tab().thumb_grid.as_ref().unwrap().focus,
        0,
        "末项右移循环回首项"
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().thumb_grid.as_ref().unwrap().focus, 3);
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('k'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().thumb_grid.as_ref().unwrap().focus, 0);

    // w 关闭预览：清网格、退出查看模式；再按 w 回到当前文件预览而非旧网格。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('w'),
        KeyModifiers::NONE,
    );
    assert!(!state.active_tab().view_mode);
    assert!(state.active_tab().thumb_grid.is_none());
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('w'),
        KeyModifiers::NONE,
    );
    assert!(state.active_tab().view_mode);
    assert!(
        state.active_tab().thumb_grid.is_none(),
        "再次 w 必须显示当前文件预览而不是旧网格"
    );
    assert!(state.active_tab().viewer.is_some());
    // Tab::toggle_view 防御性清网格（其他 toggle 调用路径同样不残留）。
    state.active_tab_mut().thumb_grid = Some(crate::thumbs::ThumbGrid::new(
        vec![tmp.path().join("im0.png")],
        0,
    ));
    state.active_tab_mut().toggle_view();
    assert!(state.active_tab().thumb_grid.is_none());
}

#[test]
fn imgux_fix4_grid_enter_returns_to_preview_focus_and_reenters_grid() {
    // IMGUX-FIX4：网格 Enter 打开当前图后进入 S2（preview_focus=true、view 键位表），
    // 再次 Enter 回到 S4 并定位当前图；焦点不切回列表。
    let tmp = TempDir::new().unwrap();
    for name in ["a.png", "b.png", "c.png"] {
        image::DynamicImage::new_rgb8(4, 4)
            .save(tmp.path().join(name))
            .unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    assert!(exec_command_impl(&mut state, "thumbs").is_ok());
    {
        let grid = state.active_tab_mut().thumb_grid.as_mut().unwrap();
        grid.cols.set(3);
        grid.focus = 1;
    }
    let mut input = InputState::default();
    let mut msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Enter,
        KeyModifiers::NONE,
    );
    assert!(state.active_tab().thumb_grid.is_none());
    assert!(
        state.active_tab().preview_focus,
        "网格 Enter 后应保持预览焦点"
    );
    assert_eq!(
        state.active_tab().viewer.as_ref().unwrap().path.as_deref(),
        Some(tmp.path().join("b.png").as_path())
    );

    // 再次 Enter 进入网格并定位当前图 b.png；焦点移向 c.png 后再 Enter 回 S2。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Enter,
        KeyModifiers::NONE,
    );
    let grid = state.active_tab().thumb_grid.as_ref().unwrap();
    assert_eq!(grid.focus, 1);
    assert!(!state.active_tab().preview_focus);
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('l'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Enter,
        KeyModifiers::NONE,
    );
    assert!(state.active_tab().preview_focus);
    assert_eq!(
        state.active_tab().viewer.as_ref().unwrap().path.as_deref(),
        Some(tmp.path().join("c.png").as_path())
    );
}

#[test]
fn imgux_prefetch_only_after_current_image_cached() {
    // IMGUX：仅预览开启且当前图已稳定解码后，才在空闲槽位预取相邻图；
    // 预取不进入 has_pending_background_work，不阻塞空闲。
    let tmp = TempDir::new().unwrap();
    for name in ["a.png", "b.png"] {
        image::DynamicImage::new_rgb8(4, 4)
            .save(tmp.path().join(name))
            .unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let a = tmp.path().join("a.png");
    let b = tmp.path().join("b.png");
    let tab = state.active_tab_mut();
    tab.cursor = tab.entries.iter().position(|e| e.name == "a.png").unwrap();
    assert!(tab.toggle_view());
    // 当前图尚未解码/缓存：不预取。
    state.maybe_prefetch_adjacent_image();
    assert!(state.image_prefetching.is_empty(), "未稳定前不预取");
    assert!(state.image_cache.peek(&(b.clone(), 0)).is_none());
    // 模拟防抖未到（viewer_pending 存在）：不预取。
    state
        .image_cache
        .insert((a.clone(), 0), image::DynamicImage::new_rgb8(2, 2));
    state.active_tab_mut().viewer_pending = Some((a.clone(), std::time::Instant::now()));
    state.maybe_prefetch_adjacent_image();
    assert!(state.image_prefetching.is_empty(), "防抖期不预取");
    state.active_tab_mut().viewer_pending = None;
    // 主解码在途：不预取。
    state.image_pending = Some((tmp.path().join("a.png"), 0));
    state.maybe_prefetch_adjacent_image();
    assert!(state.image_prefetching.is_empty(), "主解码在途不预取");
    state.image_pending = None;
    // 当前图已缓存且稳定：预取相邻 b.png（至多一个任务）。
    state.maybe_prefetch_adjacent_image();
    assert!(state.image_prefetching.contains(&(b.clone(), 0)));
    assert!(
        !state.has_pending_background_work(),
        "预取不纳入空闲阻塞工作"
    );
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while state.image_cache.peek(&(b.clone(), 0)).is_none() && std::time::Instant::now() < deadline
    {
        state.drain_preview_results();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(state.image_cache.peek(&(b.clone(), 0)).is_some());
    assert!(state.image_prefetching.is_empty());
    assert!(state.image_pending.is_none());
}

#[test]
fn imgux_prefetch_generation_discard() {
    // 目标变更/主解码推进 generation 后，旧代次预取结果被丢弃不污染缓存。
    let tmp = TempDir::new().unwrap();
    let b = tmp.path().join("b.png");
    image::DynamicImage::new_rgb8(2, 2).save(&b).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.image_generation = 5;
    state.image_prefetching.insert((b.clone(), 0));
    state
        .preview_tx
        .send(crate::state::PreviewJobResult {
            generation: 4,
            kind: crate::state::PreviewJobKind::Image { page: 0 },
            payload: crate::preview::ViewerPayload {
                path: b.clone(),
                lines: Vec::new(),
                total: 0,
                hex: false,
            },
            image: Some(image::DynamicImage::new_rgb8(2, 2)),
        })
        .unwrap();
    state.drain_preview_results();
    assert!(
        state.image_cache.peek(&(b.clone(), 0)).is_none(),
        "旧代次丢弃"
    );
    assert!(state.image_prefetching.is_empty());
}

#[test]
fn imgux_fix_stale_prefetch_does_not_clear_new_pending_and_primary_redraws() {
    // IMGUX-FIX：旧代次预取同 key 结果不得清除新主任务 pending；
    // 当前代次主结果到达必须返回 changed=true 触发重绘（不被 idle skip 吞掉）。
    let tmp = TempDir::new().unwrap();
    let b = tmp.path().join("b.png");
    image::DynamicImage::new_rgb8(2, 2).save(&b).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.image_generation = 6;
    state.image_pending = Some((b.clone(), 0));
    state.image_pending_since = Some(std::time::Instant::now());
    // 旧预取结果（gen 5）先到：必须丢弃且保持 pending。
    state
        .preview_tx
        .send(crate::state::PreviewJobResult {
            generation: 5,
            kind: crate::state::PreviewJobKind::Image { page: 0 },
            payload: crate::preview::ViewerPayload {
                path: b.clone(),
                lines: Vec::new(),
                total: 0,
                hex: false,
            },
            image: Some(image::DynamicImage::new_rgb8(2, 2)),
        })
        .unwrap();
    let changed = state.drain_preview_results();
    assert!(!changed);
    assert_eq!(
        state.image_pending,
        Some((b.clone(), 0)),
        "旧代次不清新 pending"
    );
    assert!(state.image_cache.peek(&(b.clone(), 0)).is_none());
    // 当前主结果（gen 6）到达：入缓存、清 pending、必须 changed=true。
    state
        .preview_tx
        .send(crate::state::PreviewJobResult {
            generation: 6,
            kind: crate::state::PreviewJobKind::Image { page: 0 },
            payload: crate::preview::ViewerPayload {
                path: b.clone(),
                lines: Vec::new(),
                total: 0,
                hex: false,
            },
            image: Some(image::DynamicImage::new_rgb8(2, 2)),
        })
        .unwrap();
    let changed = state.drain_preview_results();
    assert!(changed, "当前代次主结果必须触发重绘");
    assert!(state.image_pending.is_none());
    assert!(state.image_cache.peek(&(b.clone(), 0)).is_some());
}

#[test]
fn imgux_fix_primary_promotes_inflight_prefetch() {
    // 主目标命中在途预取 key：提升为待取主任务，不重复解码/不 bump generation。
    let tmp = TempDir::new().unwrap();
    let b = tmp.path().join("b.png");
    image::DynamicImage::new_rgb8(2, 2).save(&b).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.image_generation = 7;
    state.image_prefetching.insert((b.clone(), 0));
    state.image_pending = None;
    state.ensure_image_preview_page(&b, 0);
    assert_eq!(state.image_pending, Some((b.clone(), 0)));
    assert_eq!(state.image_generation, 7, "提升预取不 bump generation");
    assert!(state.image_prefetching.contains(&(b.clone(), 0)));
    // 该预取结果到达 generation 匹配：按主结果清 pending + 必重绘。
    state
        .preview_tx
        .send(crate::state::PreviewJobResult {
            generation: 7,
            kind: crate::state::PreviewJobKind::Image { page: 0 },
            payload: crate::preview::ViewerPayload {
                path: b.clone(),
                lines: Vec::new(),
                total: 0,
                hex: false,
            },
            image: Some(image::DynamicImage::new_rgb8(2, 2)),
        })
        .unwrap();
    assert!(state.drain_preview_results(), "提升后的预取主结果必须重绘");
    assert!(state.image_pending.is_none());
    assert!(state.image_prefetching.is_empty());
    assert!(state.image_cache.peek(&(b.clone(), 0)).is_some());
}

#[test]
fn imgux_fix2_thumb_loader_schedules_visible_only_and_caches() {
    // IMGUX-FIX2：网格异步加载只调度当前可见行；结果经 preview_rx 收割入缓存；
    // retire 后旧代次结果被丢弃。
    let tmp = TempDir::new().unwrap();
    let names: Vec<String> = (0..8).map(|i| format!("img{i}.png")).collect();
    for name in &names {
        image::DynamicImage::new_rgb8(4, 4)
            .save(tmp.path().join(name))
            .unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    assert!(exec_command_impl(&mut state, "thumbs").is_ok());
    {
        let grid = state.active_tab().thumb_grid.as_ref().unwrap();
        grid.cols.set(3);
        grid.visible_rows.set(2);
        grid.scroll_row.set(1); // 可见 row1..row2 => 索引 3..7
    }
    let visible: Vec<PathBuf> = (3..8)
        .map(|i| tmp.path().join(format!("img{i}.png")))
        .collect();
    let hidden: Vec<PathBuf> = (0..3)
        .map(|i| tmp.path().join(format!("img{i}.png")))
        .collect();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
    let mut last_schedule = std::time::Instant::now() - std::time::Duration::from_secs(1);
    while !visibility_done(&state, &visible) && std::time::Instant::now() < deadline {
        if last_schedule.elapsed() >= std::time::Duration::from_millis(5) {
            state.schedule_visible_thumbs();
            last_schedule = std::time::Instant::now();
        }
        state.drain_preview_results();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(
        visible
            .iter()
            .all(|p| state.thumb_cache.borrow().contains_key(p)),
        "所有可见缩略图应加载完成"
    );
    assert!(
        hidden
            .iter()
            .all(|p| !state.thumb_cache.borrow().contains_key(p)),
        "不可见行不应被调度解码"
    );
    assert!(state.thumb_pending.is_empty());

    // 旧代次 Thumb 结果不得写入当前网格缓存。
    let extra = tmp.path().join("late.png");
    let old_gen = state.thumb_generation;
    state.reset_thumb_loads();
    state
        .preview_tx
        .send(crate::state::PreviewJobResult {
            generation: old_gen,
            kind: crate::state::PreviewJobKind::Thumb,
            payload: crate::preview::ViewerPayload {
                path: extra.clone(),
                lines: Vec::new(),
                total: 0,
                hex: false,
            },
            image: Some(image::DynamicImage::new_rgb8(2, 2)),
        })
        .unwrap();
    state.drain_preview_results();
    assert!(
        !state.thumb_cache.borrow().contains_key(&extra),
        "旧代次缩略图结果应丢弃"
    );
}

fn visibility_done(state: &AppState, paths: &[PathBuf]) -> bool {
    let cache = state.thumb_cache.borrow();
    paths.iter().all(|p| cache.contains_key(p))
}

#[test]
fn fix8_frecency_preview_uses_view_renderer_for_images_and_text() {
    let tmp = TempDir::new().unwrap();
    let text_path = tmp.path().join("sample.rs");
    fs::write(&text_path, "fn main() {\n    println!(\"hello\");\n}\n").unwrap();
    let image_path = tmp.path().join("sample.png");
    let image = image::DynamicImage::new_rgba8(2, 2);
    let mut png = std::io::Cursor::new(Vec::new());
    image.write_to(&mut png, image::ImageFormat::Png).unwrap();
    fs::write(&image_path, png.into_inner()).unwrap();
    for path in [&text_path, &image_path] {
        let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
        state.image_engine = crate::image::ImageEngine::halfblocks();
        state.active_tab_mut().pane_frecency = Some(crate::tab::FrecencyPane {
            sort_mode: crate::tab::FrecencySortMode::Frecency,
            entries: vec![crate::frecency::ScoredEntry {
                path: path.to_string_lossy().into_owned(),
                topic: "file".to_owned(),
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
        state.config.preview.frecency_preview = true;
        let backend = ratatui::backend::TestBackend::new(100, 30);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| render(frame, &state, &InputMode::Normal, None))
            .unwrap();
        let buffer = terminal.backend().buffer();
        let output = (0..buffer.area.height)
            .flat_map(|y| (0..buffer.area.width).map(move |x| buffer[(x, y)].symbol().to_owned()))
            .collect::<String>();
        if path == &text_path {
            assert!(
                output.contains("fn main"),
                "syntax-aware :view text appears: {output}"
            );
            assert!(
                (output.contains("1 ▶") || output.contains("1 │")),
                "line number gutter is reused: {output}"
            );
        } else {
            assert!(
                !output.contains("图形渲染不可用"),
                "ImageEngine handled image preview: {output}"
            );
        }
    }
}

#[test]
fn m454b_viewer_nul_file_shows_info_panel_not_garbage() {
    // M45-4b：含 NUL 的二进制文件（tar 头部填充同类）在文本查看器不得
    // 渲染乱码——read_to_string 成功但 NUL 是合法 UTF-8，需显式探测。
    let tmp = TempDir::new().unwrap();
    let bin = tmp.path().join("blob.dat");
    fs::write(&bin, b"PK\x03\x04\x00\x00\x00\x00garbage").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "blob.dat")
        .unwrap();
    state.active_tab_mut().cursor = idx;
    state.active_tab_mut().view_mode = true;

    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 12)).unwrap();
    terminal
        .draw(|frame| render(frame, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut pane = String::new();
    for y in 1..10u16 {
        for x in 41..80u16 {
            pane.push_str(buf[(x, y)].symbol());
        }
    }
    // TestBackend CJK 全宽留占位空格（M21-E3）。
    let compact = pane.replace(' ', "");
    // UX-FIX-1219：未知/未匹配的二进制类型只显示 METADATA 面板，不按
    // 文本/hex 展示内容；仍不得出现 NUL 或原始 garbage。
    assert!(
        compact.contains("Size") || compact.contains("Modified"),
        "未知类型应显示元数据面板: {pane}"
    );
    assert!(!pane.contains("garbage"), "不得渲染二进制内容: {pane}");
    assert!(!pane.contains('\0'), "不得渲染 NUL 乱码");
}

#[test]
fn preview_pane_renders_image_and_text_by_kind() {
    // M11-2/M14-1：右 pane 默认显示目录列表；view 态（w）显示活动 pane
    // 光标文件的预览——文本文件显示内容，图片文件 halfblocks 渲染。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("notes.txt"), "hello preview").unwrap();
    let img = image::DynamicImage::new_rgba8(16, 16).into_rgba8();
    let mut png = std::io::Cursor::new(Vec::new());
    img.write_to(&mut png, image::ImageFormat::Png).unwrap();
    fs::write(tmp.path().join("pic.png"), png.into_inner()).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // M124：本测试不关注属性列，关闭以避免日期列影响断言。
    state.config.ui.attrs_column = false;

    let backend = ratatui::backend::TestBackend::new(80, 10);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();

    let row_text = |buf: &ratatui::buffer::Buffer, y: u16, x0: u16, x1: u16| {
        (x0..x1).map(|x| buf[(x, y)].symbol()).collect::<String>()
    };

    // 默认态：右 pane = 目录列表（显示条目名，非预览内容；M21-F1 右 pane
    // 从列 40 起，边框列 40、条目文本自列 41）。
    terminal
        .draw(|frame| render(frame, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let pane_list: String = (1..9).map(|y| row_text(&buf, y, 41, 80)).collect();
    assert!(pane_list.contains("notes.txt"), "列表渲染: {pane_list}");
    assert!(pane_list.contains("pic.png"), "列表渲染: {pane_list}");

    // view 态开启：右 pane = 左光标文件（notes.txt）的文本预览。
    state.active_tab_mut().view_mode = true;
    terminal
        .draw(|frame| render(frame, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let pane_txt: String = (1..9).map(|y| row_text(&buf, y, 41, 80)).collect();
    assert!(
        pane_txt.contains("hello preview"),
        "text preview: {pane_txt}"
    );

    // 光标移到 pic.png → 图片预览（halfblocks 非空白）。
    state.active_tab_mut().cursor = 1;
    terminal
        .draw(|frame| render(frame, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let has_blocks = (1..9).any(|y| {
        (41..80).any(|x| {
            let c = &buf[(x, y)];
            c.symbol() != " " || c.fg != ratatui::style::Color::Reset
        })
    });
    assert!(has_blocks, "image preview pane empty");
}
#[test]
fn m21f6_dir_preview_empty_and_non_utf8_names_no_panic() {
    // 空目录占位提示；非 UTF-8 文件名（unix 可构造）lossy 渲染不 panic。
    let tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join("empty")).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|i| i.name == "empty")
        .unwrap();
    state.active_tab_mut().cursor = idx;
    state.active_tab_mut().view_mode = true;
    let backend = ratatui::backend::TestBackend::new(120, 24);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let pane_text: String = (0..24u16)
        .map(|y| {
            (60..120u16)
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
        })
        .collect();
    // CJK 全角在 TestBackend 渲染为"字+空格"（FEAT-4 教训）：去空格比对。
    assert!(
        pane_text.replace(' ', "").contains("（空目录）"),
        "空目录占位: {pane_text}"
    );

    // 非 UTF-8 文件名目录（unix；Windows 文件名为 WTF-16 无法构造非法
    // UTF-8 名）——SPEC 语义：目录**内含**非 UTF-8 名文件时 tree 正常
    // 渲染不 panic（lossy 显示替换符）。光标进入非 UTF-8 名目录不可达
    // （FileItem.name 为 lossy 字符串，无法还原原始字节路径）。
    // macOS APFS 无法创建非法 UTF-8 文件名（EINVAL）——排除 macos。
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        use std::os::unix::ffi::OsStrExt;
        let misc = tmp.path().join("misc");

        fs::create_dir(&misc).unwrap();
        fs::write(
            misc.join(std::ffi::OsStr::from_bytes(b"n\xff\xff.txt")),
            "x",
        )
        .unwrap();
        // fixture 在 state 创建后生成：先刷新条目再定位（M12-2 教训：
        // 此路径仅 CI Linux 执行，Windows 编译不到）。
        state.active_tab_mut().refresh(Config::default()).unwrap();
        state.active_tab_mut().view_mode = false;
        let idx = state
            .active_tab()
            .entries
            .iter()
            .position(|i| i.is_dir && i.name == "misc")
            .unwrap();
        state.active_tab_mut().cursor = idx;
        state.active_tab_mut().view_mode = true;
        terminal
            .draw(|f| render(f, &state, &InputMode::Normal, None))
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        let pane_text: String = (0..24u16)
            .map(|y| {
                (60..120u16)
                    .map(|x| buf[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect();
        assert!(pane_text.contains("misc"), "目录 tree 标题可见");
        assert!(
            pane_text.contains('\u{FFFD}'),
            "非 UTF-8 名 lossy 渲染（替换符）: {pane_text}"
        );
    }
}

#[test]
fn m21f7_pdf_office_preview_routed_not_text_path() {
    // ACCEPTANCE §20 M21-F7：普通 pdf/docx 预览不出现"非UTF-8或已删除"；
    // 损坏 pdf/docx 给出类型化错误提示（PDF 文本提取失败 / Office 文档
    // 解析失败），不 panic（M21-F7 走共享 PreviewRenderer 分流）。
    let tmp = TempDir::new().unwrap();
    let good_pdf = crate::pdf::make_pdf(tmp.path(), "doc.pdf", "HELLO");
    let _ = good_pdf;
    fs::write(tmp.path().join("bad.pdf"), b"%PDF-1.4 junk not a pdf").unwrap();
    crate::office::make_doc(tmp.path(), "ok.docx", "# 标题\n\n正文内容。");
    fs::write(tmp.path().join("bad.docx"), b"PK junk corrupt zip").unwrap();

    let names = ["doc.pdf", "bad.pdf", "ok.docx", "bad.docx"];
    for name in names {
        let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
        let idx = state
            .active_tab()
            .entries
            .iter()
            .position(|i| i.name == name)
            .unwrap_or_else(|| panic!("{name} 在列表中"));
        state.active_tab_mut().cursor = idx;
        state.active_tab_mut().view_mode = true;
        // PERF-PREVIEW：重型生成只在后台 worker；测试先把 worker 结果提交到缓存，
        // 再断言渲染层按类型化结果展示（不再依赖渲染线程同步生成）。
        let target = tmp.path().join(name);
        let lines = crate::preview::load_special_preview_lines(
            &target,
            false,
            &std::collections::BTreeMap::new(),
        );
        state
            .special_preview
            .insert(target.clone(), (target, lines));
        let backend = ratatui::backend::TestBackend::new(120, 24);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal
            .draw(|f| render(f, &state, &InputMode::Normal, None))
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        let pane_text: String = (0..24u16)
            .map(|y| {
                (60..120u16)
                    .map(|x| buf[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect();
        assert!(
            !pane_text.contains("无法读取"),
            "{name} 不应落文本读取路径: {pane_text}"
        );
    }

    // 损坏文件：类型化错误提示（正常文件：提取成功渲染内容）。
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    for (name, expect) in [
        ("bad.pdf", "PDF 文本提取失败"),
        ("bad.docx", "Office 文档解析失败"),
    ] {
        let idx = state
            .active_tab()
            .entries
            .iter()
            .position(|i| i.name == name)
            .unwrap();
        state.active_tab_mut().cursor = idx;
        state.active_tab_mut().view_mode = true;
        // PERF-PREVIEW：重型生成只在后台 worker；测试先把 worker 结果提交到缓存，
        // 再断言渲染层按类型化结果展示（不再依赖渲染线程同步生成）。
        let target = tmp.path().join(name);
        let lines = crate::preview::load_special_preview_lines(
            &target,
            false,
            &std::collections::BTreeMap::new(),
        );
        state
            .special_preview
            .insert(target.clone(), (target, lines));
        let backend = ratatui::backend::TestBackend::new(120, 24);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal
            .draw(|f| render(f, &state, &InputMode::Normal, None))
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        let pane_text: String = (0..24u16)
            .map(|y| {
                (60..120u16)
                    .map(|x| buf[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect();
        assert!(
            pane_text
                .replace(' ', "")
                .contains(&expect.replace(' ', "")),
            "{name} 应提示类型化错误 [{expect}]: {pane_text}"
        );
    }

    // 正常 pdf/office：提取成功（含正文/文本层内容），无错误提示。
    state.active_tab_mut().cursor = 0; // 排序后 doc.pdf/bad.pdf/ok.docx/bad.docx 顺序不定——按名定位
    for (name, expect) in [("doc.pdf", "HELLO"), ("ok.docx", "正文内容")] {
        let idx = state
            .active_tab()
            .entries
            .iter()
            .position(|i| i.name == name)
            .unwrap();
        state.active_tab_mut().cursor = idx;
        state.active_tab_mut().view_mode = true;
        // PERF-PREVIEW：重型生成只在后台 worker；测试先把 worker 结果提交到缓存，
        // 再断言渲染层按类型化结果展示（不再依赖渲染线程同步生成）。
        let target = tmp.path().join(name);
        let lines = crate::preview::load_special_preview_lines(
            &target,
            false,
            &std::collections::BTreeMap::new(),
        );
        state
            .special_preview
            .insert(target.clone(), (target, lines));
        let backend = ratatui::backend::TestBackend::new(120, 24);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal
            .draw(|f| render(f, &state, &InputMode::Normal, None))
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        let pane_text: String = (0..24u16)
            .map(|y| {
                (60..120u16)
                    .map(|x| buf[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect();
        assert!(
            pane_text
                .replace(' ', "")
                .contains(&expect.replace(' ', "")),
            "{name} 提取内容应可见 [{expect}]: {pane_text}"
        );
    }
}

#[test]
fn m21e2_w_preview_cycle_follows_and_restores() {
    // ACCEPTANCE §20 M21-E2：w 右 pane 预览左 pane 当前文件；j/k 滚动
    // 跟随；再按 w 恢复右 pane 目录列表（M13-9/M14-1/VIEW-1 现状验证）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "line-01\nline-02\nline-03\n").unwrap();
    fs::write(tmp.path().join("b.txt"), "").unwrap();
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());

    let draw = |state: &AppState| {
        let backend = ratatui::backend::TestBackend::new(120, 24);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal
            .draw(|f| render(f, state, &InputMode::Normal, None))
            .unwrap();
        terminal.backend().buffer().clone()
    };
    let right_text = |buf: &ratatui::buffer::Buffer| -> String {
        let [_, left, right, _] = pane_layout(
            ratatui::layout::Rect::new(0, 0, 120, 24),
            crate::config::LayoutMode::Dual,
            false,
        );
        let _ = left;
        (0..24u16)
            .map(|y| {
                (right.x..right.x + right.width)
                    .map(|x| buf[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect()
    };

    // w → view_mode：右 pane 显示左光标文件（a.txt）内容。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('w'),
        KeyModifiers::NONE,
    );
    assert!(state.active_tab().view_mode, "w 开启视图模式");
    assert_eq!(
        state.active_tab().focus,
        crate::tab::Focus::Left,
        "M42：w 后焦点留在左 pane"
    );
    assert!(!state.active_tab().preview_focus);
    let buf = draw(&state);
    assert!(right_text(&buf).contains("line-01"), "右 pane 预览文件内容");

    // M42：焦点仍在左 pane——j/k 切换文件，对侧预览自动跟随。
    press_follow(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().cursor, 1, "j 移动原 pane 光标");
    assert_eq!(
        state
            .active_tab()
            .viewer
            .as_ref()
            .unwrap()
            .path
            .as_ref()
            .unwrap()
            .file_name()
            .unwrap(),
        "b.txt",
        "预览跟随到 b.txt"
    );
    let buf = draw(&state);
    assert!(
        !right_text(&buf).contains("line-01"),
        "跟随 b.txt 后无 a.txt 内容"
    );

    press_follow(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('k'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().cursor, 0, "k 回到 a.txt");
    assert_eq!(
        state
            .active_tab()
            .viewer
            .as_ref()
            .unwrap()
            .path
            .as_ref()
            .unwrap()
            .file_name()
            .unwrap(),
        "a.txt"
    );
    let buf = draw(&state);
    assert!(right_text(&buf).contains("line-01"), "k 后预览跟随回 a.txt");

    // M42：Tab 进入预览窗格后 j 滚动查看器（列表光标不动）。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Tab,
        KeyModifiers::NONE,
    );
    assert!(state.active_tab().preview_focus, "Tab 进入预览焦点");
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().cursor, 0, "预览焦点下光标不动");
    assert_eq!(
        state.active_tab().viewer.as_ref().unwrap().scroll,
        1,
        "j 滚动查看器视口"
    );
    let buf = draw(&state);
    // MSGLOG-UX-1 共享粘性视口：3 行内容短于视口时按 j 只移当前行，首行不滚出。
    assert!(right_text(&buf).contains("line-01"), "短内容首行保留");
    assert!(right_text(&buf).contains("2 ▶"), "当前行标记下移");

    // M42：预览窗格内 Tab 返回原 pane。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Tab,
        KeyModifiers::NONE,
    );
    assert!(!state.active_tab().preview_focus, "Tab 返回原 pane");

    // 再按 w → 恢复右 pane 目录列表。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('w'),
        KeyModifiers::NONE,
    );
    assert!(!state.active_tab().view_mode, "再按 w 恢复");
    let buf = draw(&state);
    let restored = right_text(&buf);
    assert!(
        restored.contains("a.txt") && restored.contains("b.txt"),
        "右 pane 恢复目录列表: {restored}"
    );
    assert!(!restored.contains("line-01"), "不再显示文件内容");
}

#[test]
fn m42_w_keeps_focus_and_preview_follows_cursor() {
    // 验收：w 后焦点留在原 pane；j/k 切文件时对侧预览自动跟随。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "AAA-01\nAAA-02\n").unwrap();
    fs::write(tmp.path().join("b.txt"), "BBB-01\nBBB-02\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;
    let vname = |s: &AppState| {
        s.active_tab()
            .viewer
            .as_ref()
            .unwrap()
            .path
            .as_ref()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned()
    };

    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('w'),
        KeyModifiers::NONE,
    );
    assert!(state.active_tab().view_mode);
    assert_eq!(
        state.active_tab().focus,
        crate::tab::Focus::Left,
        "w 后焦点留在原 pane"
    );
    assert!(!state.active_tab().preview_focus, "w 不进入预览焦点");
    assert_eq!(vname(&state), "a.txt");

    press_follow(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().cursor, 1, "原 pane j 切换文件");
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().scroll, 0);
    assert_eq!(vname(&state), "b.txt", "预览自动跟随光标文件");

    press_follow(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('k'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().cursor, 0);
    assert_eq!(vname(&state), "a.txt");

    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('w'),
        KeyModifiers::NONE,
    );
    assert!(!state.active_tab().view_mode);
    assert_eq!(
        state.active_tab().focus,
        crate::tab::Focus::Left,
        "关闭预览后焦点不变"
    );
    assert!(!state.active_tab().preview_focus);
}

#[test]
fn m42_tab_enters_preview_scrolls_then_returns() {
    // 验收：Tab 进入预览 → j/k 滚动查看器；Tab 返回 → j/k 恢复切文件。
    let tmp = TempDir::new().unwrap();
    let mut content = String::new();
    for i in 0..50 {
        content.push_str(&format!("line {i:03}\n"));
    }
    fs::write(tmp.path().join("a.txt"), content).unwrap();
    fs::write(tmp.path().join("b.txt"), "B\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;

    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('w'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Tab,
        KeyModifiers::NONE,
    );
    assert!(state.active_tab().preview_focus, "Tab 进入预览焦点");
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Left);

    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().cursor, 0, "预览焦点下不切文件");
    assert_eq!(
        state.active_tab().viewer.as_ref().unwrap().scroll,
        1,
        "预览焦点下 j 滚动内容"
    );

    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Tab,
        KeyModifiers::NONE,
    );
    assert!(!state.active_tab().preview_focus, "Tab 返回原 pane");
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Left);

    press_follow(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().cursor, 1, "返回后 j 恢复切文件");
    assert!(!state.active_tab().preview_focus);
}

#[cfg(unix)]
#[test]
fn m282_rename_structured_preview_and_apply() {
    // M28-2：结构化 :rename——预览结果视图（RenamePreview）、y 应用、
    // Esc 取消、u 逐项可逆；跳过 = 无变化/冲突；plain `s-x` 不误判。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("old-a.txt"), "A").unwrap();
    fs::write(tmp.path().join("old-b.txt"), "B").unwrap();
    fs::write(tmp.path().join("keep.txt"), "K").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let tab = state.active_tab_mut();
    tab.tags.insert("old-a.txt".to_owned());
    tab.tags.insert("old-b.txt".to_owned());
    tab.tags.insert("keep.txt".to_owned());

    // s/// 正则：old- → new-；keep.txt 无变化（跳过行）。
    assert_eq!(exec_command(&mut state, "rename s/old-/new-/"), Ok(false));
    let tab = state.active_tab();
    assert!(
        tab.results
            .as_ref()
            .map(|r| r.kind == crate::search::SearchKind::RenamePreview)
            .unwrap_or(false),
        "进入 rename 预览结果视图"
    );
    let plan = tab.pending_rename.clone().unwrap();
    assert_eq!(plan.len(), 2, "仅两条将重命名（keep.txt 跳过）");
    // 预览行显示：2 条 "旧 → 新" + 1 条跳过。
    assert!(
        tab.entries
            .iter()
            .any(|i| i.name.contains("old-a.txt → new-a.txt"))
    );
    assert!(
        tab.entries
            .iter()
            .any(|i| i.name.contains("keep.txt （无变化，跳过）"))
    );

    // Esc 取消：无任何文件改动。
    let cfg = state.config.clone();
    state.active_tab_mut().exit_results(cfg);
    assert!(tmp.path().join("old-a.txt").is_file(), "取消不动文件");
    assert!(!tmp.path().join("new-a.txt").exists());

    // 重新预览 + y 应用：磁盘改名 + u 逐项恢复。
    assert_eq!(exec_command(&mut state, "rename s/old-/new-/"), Ok(false));
    let mut m303_msg = None;
    apply_rename_preview(&mut state, &mut m303_msg);
    assert!(tmp.path().join("new-a.txt").is_file());
    assert!(tmp.path().join("new-b.txt").is_file());
    assert!(!tmp.path().join("old-a.txt").exists());
    let mut msg = None;
    undo_last(&mut state, &mut msg);
    undo_last(&mut state, &mut msg);
    assert!(tmp.path().join("old-a.txt").is_file());
    assert!(tmp.path().join("old-b.txt").is_file());

    // prefix= / suffix= / seq= 三形态（seq 替换主干保留扩展名）。
    assert_eq!(exec_command(&mut state, "rename prefix=img_"), Ok(false));
    let plan = state.active_tab().pending_rename.clone().unwrap();
    assert_eq!(plan.len(), 3);
    assert!(plan.iter().all(|(_old, new)| new.starts_with("img_")));
    state.active_tab_mut().pending_rename = None;
    let cfg = state.config.clone();
    state.active_tab_mut().exit_results(cfg);

    let tab = state.active_tab_mut();
    tab.tags.clear();
    tab.tags.insert("keep.txt".to_owned());
    assert_eq!(exec_command(&mut state, "rename seq=1,1,3"), Ok(false));
    let plan = state.active_tab().pending_rename.clone().unwrap();
    assert_eq!(
        plan,
        vec![(tmp.path().join("keep.txt"), "001.txt".to_owned())]
    );
    state.active_tab_mut().pending_rename = None;
    let cfg = state.config.clone();
    state.active_tab_mut().exit_results(cfg);

    // plain 名字不误判（s 开头非结构化）。
    let tab = state.active_tab_mut();
    tab.tags.clear();
    let idx = tab
        .entries
        .iter()
        .position(|i| i.name == "keep.txt")
        .unwrap();
    tab.cursor = idx;
    assert_eq!(exec_command(&mut state, "rename s-x"), Ok(false));
    assert!(tmp.path().join("s-x").is_file(), "s-x 为 plain 重命名产物");
    assert!(state.active_tab().results.is_none(), "plain 不进预览");

    // 错误路径：非法正则、未知标志、seq 参数、全部跳过。
    assert!(
        exec_command(&mut state, "rename s/(/x/").is_err(),
        "非法正则"
    );
    assert!(
        exec_command(&mut state, "rename s/a/b/z").is_err(),
        "未知标志"
    );
    assert!(
        exec_command(&mut state, "rename seq=1,0,3").is_err(),
        "step<1"
    );
    assert!(
        exec_command(&mut state, "rename seq=a,b,c").is_err(),
        "非整数"
    );
    let tab = state.active_tab_mut();
    tab.tags.insert("no-such.txt".to_owned());
    assert!(
        exec_command(&mut state, "rename s/x/y/").is_err(),
        "无选中条目"
    );
}

// M27-3：pdf_overflow_note 已随 M39-2 查看器单页翻页改造移除（旧 1–2 页
// 网格的底部说明函数，唯一调用点退役；单页文案并入标题"[ ] 翻页"）。

#[test]
fn m961_preview_shows_optimistic_placeholder() {
    // FIX-17：pending 必须「防抖已到期」才渲染 loading 占位——防抖期间（target
    // 稳定前）不触发，避免快速 j/k 时每帧闪加载中。
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("a.txt");
    fs::write(&path, "content").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().view_mode = true;
    state.active_tab_mut().viewer = None;
    // pending 时间戳设为已过 debounce_ms + 1ms，模拟真正加载期间（防抖已到期）。
    let loading_start = std::time::Instant::now()
        .checked_sub(std::time::Duration::from_millis(
            state.config.ui.preview_debounce_ms + 1,
        ))
        .unwrap_or(std::time::Instant::now());
    state.active_tab_mut().viewer_pending = Some((path.clone(), loading_start));
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(90, 12)).unwrap();
    terminal
        .draw(|f| crate::app::preview::render_view_content(f, &state, f.area()))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut text = String::new();
    for y in 0..12u16 {
        for x in 0..90u16 {
            text.push_str(buf[(x, y)].symbol());
        }
    }
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    // PVIEW：防抖/加载等待期改为元数据面板（纯 stat），不再显示「加载中」文案。
    assert!(
        compact.contains("a.txt") && compact.contains("Size"),
        "{compact}"
    );
}

#[test]
fn ap5_archive_member_waiting_placeholder_is_neutral() {
    // ARCHIVE-PREVIEW-2 起归档成员可预览：临时副本就绪前显示中性占位，
    // 不得再误报「归档内预览暂不支持」。
    let tmp = TempDir::new().unwrap();
    let host = tmp.path().join("a.zip");
    fs::write(&host, b"not a zip").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().location = Location::Archive {
        host,
        inner: PathBuf::new(),
    };
    state.active_tab_mut().view_mode = true;
    state.active_tab_mut().viewer = None;
    state.active_tab_mut().archive_preview_tmp = None;
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(90, 12)).unwrap();
    terminal
        .draw(|f| crate::app::preview::render_view_content(f, &state, f.area()))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut text = String::new();
    for y in 0..12u16 {
        for x in 0..90u16 {
            text.push_str(buf[(x, y)].symbol());
        }
    }
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    // DOCKER-PREVIEW-ALIGN：不再渲染独立「预览准备中…」，等待期与本地同源显示元数据面板。
    assert!(
        compact.contains("Size") && compact.contains("MIME"),
        "{compact}"
    );
    assert!(!compact.contains("预览准备中"), "{compact}");
    assert!(!compact.contains("不支持"), "{compact}");
}

#[test]
fn zoom_fix_markdown_width_full_when_zoomed() {
    // zM 最大化后 Markdown 必须按全宽换行（此前恒取半宽，内容不重排）。
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let half = crate::app::preview::markdown_preview_width(&state, 100);
    state.active_tab_mut().viewer = Some(Default::default());
    state.active_tab_mut().viewer.as_mut().unwrap().zoom = true;
    let full = crate::app::preview::markdown_preview_width(&state, 100);
    assert_eq!(full, 96, "最大化后按全宽 - gutter");
    assert!(full > half, "half={half} full={full}");
}

#[test]
fn m962_preview_cache_evicts_least_recently_used() {
    let mut cache = crate::state::PreviewCache::new(2);
    cache.insert(1u32, "a".to_owned());
    cache.insert(2, "b".to_owned());
    assert_eq!(cache.get_cloned(&1).as_deref(), Some("a"));
    cache.insert(3, "c".to_owned());
    assert!(cache.peek(&1).is_some(), "刚访问的 key 保留");
    assert!(cache.peek(&2).is_none(), "最久未用被淘汰");
    assert_eq!(cache.get_cloned(&3).as_deref(), Some("c"));
}

#[test]
fn m971_markdown_preview_renders_heading() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("readme.md");
    fs::write(&path, "# Title\n\n**bold** and `code`\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.ensure_special_preview(&path, false);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while state.md_preview.peek(&path).is_none() && std::time::Instant::now() < deadline {
        if let Ok((generation, p, width, lines)) = state.md_rx.try_recv()
            && generation == state.preview_generation
        {
            state.md_preview.insert(p.clone(), (p, width, lines));
        }
    }
    assert!(
        state.md_preview.peek(&path).is_some(),
        "Markdown 后台渲染完成"
    );
}

#[test]
fn m982_user_commands_and_preview_provider() {
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state
        .config
        .commands
        .insert("hello".into(), "echo hi".into());
    let out = crate::app::exec::exec_command_impl(&mut state, "hello").unwrap();
    assert!(
        matches!(out, crate::app::ExecOutcome::RunExternal { .. }),
        "{out:?}"
    );
    let log = tmp.path().join("x.log");
    fs::write(&log, "ignored").unwrap();
    let mut providers = std::collections::BTreeMap::new();
    providers.insert("*.log".to_owned(), "echo provider".to_owned());
    let lines = crate::preview::load_special_preview_lines(&log, false, &providers);
    assert_eq!(lines, vec!["provider".to_owned()]);
}

#[test]
fn m1051_frecency_overlay_keeps_opposite_pane_without_preview() {
    use crate::frecency::{Grade, ScoredEntry};
    let left = TempDir::new().unwrap();
    let right = TempDir::new().unwrap();
    fs::write(right.path().join("opposite.txt"), "R").unwrap();
    let mut state = AppState::new(Tab::from_physical(left.path(), Config::default()).unwrap());
    // M124：本测试不关注属性列，关闭以避免日期列影响断言。
    state.config.ui.attrs_column = false;
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(right.path(), Config::default()).unwrap();
    state.active_tab_mut().pane_frecency = Some(crate::tab::FrecencyPane {
        sort_mode: crate::tab::FrecencySortMode::Frecency,
        entries: vec![ScoredEntry {
            path: left
                .path()
                .join("frec-only.txt")
                .to_string_lossy()
                .into_owned(),
            topic: "file".to_owned(),
            keyword: String::new(),
            score: 12.5,
            grade: Grade::None,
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
    // Windows 的临时目录路径更长，放宽画布避免 frecency 条目名被截断。
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(200, 24)).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let text: String = (0..24u16)
        .flat_map(|y| {
            (0..200u16)
                .map(|x| buf[(x, y)].symbol().to_owned())
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(text.contains("frec-on"), "焦点侧显示 frecency 结果: {text}");
    assert!(text.contains("opposite.txt"), "对侧原面板未被遮罩: {text}");
}

#[test]
fn m1054_jk_moves_frecency_cursor_while_preview_focused() {
    use crate::frecency::{Grade, ScoredEntry};
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let entry = |name: &str| ScoredEntry {
        path: tmp.path().join(name).to_string_lossy().into_owned(),
        topic: "file".to_owned(),
        keyword: String::new(),
        score: 1.0,
        grade: Grade::None,
        last_visit: 0,
    };
    let mut pane = crate::tab::FrecencyPane {
        sort_mode: crate::tab::FrecencySortMode::Frecency,
        entries: vec![entry("a.txt"), entry("b.txt"), entry("c.txt")],
        query: String::new(),
        cursor: 0,
        normal: true,
        preview_focus: true,
        preview_open: true,

        preview_scroll: 7,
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
    state.active_tab_mut().pane_frecency = Some(pane.clone());
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
    crate::app::keys::frec_pane_key(
        &mut state,
        &mut input,
        &mut msg,
        KeyEvent {
            code: KeyCode::Char('j'),
            kind: KeyEventKind::Press,
            ..key(KeyCode::Char('j'))
        },
        24,
    );
    pane = state.active_tab().pane_frecency.clone().unwrap();
    assert_eq!(pane.preview_scroll, 8, "M111-3：j 应滚动预览内容");
    assert_eq!(pane.cursor, 0, "j 不应移动列表光标");
    crate::app::keys::frec_pane_key(
        &mut state,
        &mut input,
        &mut msg,
        KeyEvent {
            code: KeyCode::Char('J'),
            modifiers: KeyModifiers::CONTROL,
            kind: KeyEventKind::Press,
            ..key(KeyCode::Char('J'))
        },
        24,
    );
    pane = state.active_tab().pane_frecency.clone().unwrap();
    assert_eq!(pane.cursor, 1, "M111-3：Ctrl+J 移动列表光标");
    assert_eq!(pane.preview_scroll, 0, "切换条目后预览滚动归零");
}
#[test]
fn m1073_tab_disabled_when_preview_closed_and_toggles_focus_when_open() {
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().pane_frecency = Some(crate::tab::FrecencyPane {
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
    // 禁用预览：Tab 失效，不进入预览焦点。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Tab,
        KeyModifiers::NONE,
    );
    assert!(
        !state
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .preview_focus
    );
    assert!(msg.as_deref().is_some_and(|m| m.contains("预览未启用")));
    // 启用预览后：Tab 切换焦点（进入预览）。
    state
        .active_tab_mut()
        .pane_frecency
        .as_mut()
        .unwrap()
        .preview_open = true;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Tab,
        KeyModifiers::NONE,
    );
    assert!(
        state
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .preview_focus
    );
    // 再按 Tab：回到搜索区，预览仍保持打开（不退出）。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Tab,
        KeyModifiers::NONE,
    );
    let pane = state.active_tab().pane_frecency.as_ref().unwrap();
    assert!(!pane.preview_focus);
    assert!(pane.preview_open, "Tab 不得关闭预览");
}

#[test]
fn m1131_markdown_viewer_search_highlight_and_previous_next_match() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("doc.md");
    fs::write(&path, "# Intro\nneedle one\n## More\nneedle two\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.config.ui.layout = Some("single".to_owned());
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
    let rendered = vec![
        "Intro".to_owned(),
        "needle one".to_owned(),
        "More".to_owned(),
        "needle two".to_owned(),
    ]
    .into_iter()
    .map(ratatui::text::Line::from)
    .collect();
    state.md_preview.insert(path.clone(), (path, 56, rendered));

    let lines = state.markdown_viewer_lines().unwrap();
    state
        .active_tab_mut()
        .viewer_search_commit_lines("needle", &lines);
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().match_line, 0);
    assert!(
        state
            .active_tab_mut()
            .viewer_jump_match_lines(true, "needle", &lines)
    );
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().match_line, 1);
    assert!(
        state
            .active_tab_mut()
            .viewer_jump_match_lines(false, "needle", &lines)
    );
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().match_line, 0);

    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(60, 12)).unwrap();
    terminal
        .draw(|f| {
            crate::app::preview::render_view_path(
                f,
                &state,
                &tmp.path().join("doc.md"),
                f.area(),
                state.active_tab().viewer.as_ref(),
            )
        })
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut highlighted = 0;
    for y in 0..12u16 {
        for x in 0..60u16 {
            let cell = &buf[(x, y)];
            if cell.bg == Color::LightYellow {
                highlighted += 1;
                assert_eq!(cell.fg, Color::Black, "黄底命中字应为黑色以保证对比");
            }
        }
    }
    assert!(highlighted > 0, "Markdown 查询命中应有黄底");
}

#[test]
fn m1132_viewer_bottom_uses_preview_bottom_viewport() {
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.config.ui.layout = Some("preview-bottom".to_owned());
    state.active_tab_mut().viewer = Some(crate::tab::ViewerState {
        scroll: 0,
        line_count: 50,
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
    state.active_tab_mut().preview_focus = true;
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    crate::app::keys::handle_key(
        &mut state,
        &mut input,
        &mut msg,
        KeyEvent::new(KeyCode::Char('G'), KeyModifiers::NONE),
        23,
    );
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().scroll, 42);
}

#[test]
fn viewline_viewer_goto_line_and_out_of_range() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("lines.txt");
    fs::write(
        &path,
        (0..200).map(|i| format!("line {i}\n")).collect::<String>(),
    )
    .unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    {
        let tab = state.active_tab_mut();
        tab.view_mode = true;
        tab.preview_focus = true;
        tab.viewer = Some(crate::tab::ViewerState {
            path: Some(path),
            line_count: 200,
            total_lines: 200,
            ..Default::default()
        });
    }
    let mut input = InputState::default();
    let mut msg = None;
    let press = |c, m, state: &mut AppState, input: &mut InputState, msg: &mut Option<String>| {
        press_msg(state, input, msg, c, m);
    };
    press(
        KeyCode::Char(':'),
        KeyModifiers::NONE,
        &mut state,
        &mut input,
        &mut msg,
    );
    assert_eq!(msg.as_deref(), Some(":"));
    for c in "100".chars() {
        press(
            KeyCode::Char(c),
            KeyModifiers::NONE,
            &mut state,
            &mut input,
            &mut msg,
        );
    }
    assert_eq!(state.viewer_goto_line.as_deref(), Some("100"));
    press(
        KeyCode::Enter,
        KeyModifiers::NONE,
        &mut state,
        &mut input,
        &mut msg,
    );
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().scroll, 99);
    assert_eq!(msg.as_deref(), Some("已跳到第 100 行"));
    assert!(state.viewer_goto_line.is_none());

    // 越界：末行 + 固定提示文案；不进入命令模式、不改文件/撤销栈。
    press(
        KeyCode::Char(':'),
        KeyModifiers::NONE,
        &mut state,
        &mut input,
        &mut msg,
    );
    for c in "99999".chars() {
        press(
            KeyCode::Char(c),
            KeyModifiers::NONE,
            &mut state,
            &mut input,
            &mut msg,
        );
    }
    press(
        KeyCode::Enter,
        KeyModifiers::NONE,
        &mut state,
        &mut input,
        &mut msg,
    );
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().scroll, 199);
    assert_eq!(msg.as_deref(), Some("行号超出范围，已跳到末行"));
    assert!(state.active_tab().view_mode && state.active_tab().preview_focus);
    assert!(state.undo_stack.is_empty());
}

#[test]
fn fixbrowse_search_current_match_highlight_distinct() {
    // FIX-BROWSE-SEARCH：浏览区搜索——当前匹配行加粗（BOLD），普通匹配行仅黄底。
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("lines.txt");
    fs::write(
        &path,
        (0..200)
            .map(|i| format!("line {i} needle\n"))
            .collect::<String>(),
    )
    .unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    {
        let tab = state.active_tab_mut();
        tab.view_mode = true;
        tab.preview_focus = true;
        tab.viewer = Some(crate::tab::ViewerState {
            path: Some(path),
            line_count: 200,
            total_lines: 200,
            query: Some("needle".to_owned()),
            match_line: 5,
            ..Default::default()
        });
    }
    let mode = InputMode::ViewerSearch {
        input: "needle".to_owned(),
    };
    let backend = ratatui::backend::TestBackend::new(80, 40);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal.draw(|f| render(f, &state, &mode, None)).unwrap();
    let buf = terminal.backend().buffer().clone();
    // 第 6 行（match_line=5, 0-based）应有 BOLD modifier（当前匹配加粗）。
    // 普通匹配行无 BOLD。
    // 找到 match_line 行（行号 gutter 含 ▶）。
    let mut current_row_bold = false;
    let mut other_row_bold = false;
    for y in 0..40u16 {
        let row_has_bold = (0..80u16).any(|x| {
            buf[(x, y)]
                .modifier
                .contains(ratatui::style::Modifier::BOLD)
        });
        let row_text: String = (0..80u16).map(|x| buf[(x, y)].symbol()).collect();
        if row_text.contains("needle") {
            if row_has_bold {
                current_row_bold = true;
            } else {
                other_row_bold = true;
            }
        }
    }
    assert!(current_row_bold, "当前匹配行应有 BOLD");
    assert!(other_row_bold, "普通匹配行存在（无 BOLD）");
}

#[test]
fn m1133_viewer_search_status_has_no_mode_suffix() {
    let tmp = TempDir::new().unwrap();
    let state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mode = InputMode::ViewerSearch {
        input: "query".to_owned(),
    };
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(60, 12)).unwrap();
    terminal.draw(|f| render(f, &state, &mode, None)).unwrap();
    let buf = terminal.backend().buffer().clone();
    let status = (0..60u16)
        .map(|x| buf[(x, 11)].symbol())
        .collect::<String>();
    assert!(status.contains("/query"), "{status}");
    assert!(!status.contains("查看器"), "{status}");
}

#[test]
fn m1134_markdown_worker_uses_viewport_width() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("wide.md");
    fs::write(
        &path,
        "# Heading\nA paragraph that wraps for a narrow viewer.\n",
    )
    .unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.ensure_special_preview_at_width(&path, false, 32);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while state.md_preview.peek(&path).is_none() && std::time::Instant::now() < deadline {
        if let Ok((generation, p, width, lines)) = state.md_rx.try_recv()
            && generation == state.preview_generation
        {
            state.md_preview.insert(p.clone(), (p, width, lines));
        }
        std::thread::yield_now();
    }
    let (_, width, _) = state.md_preview.peek(&path).expect("Markdown 应渲染完成");
    assert_eq!(*width, 32, "mdcat 应按 viewer pane 列宽渲染");
}

#[test]
fn m1081_view_image_renders_directly_frecency_keeps_metadata_quick() {
    let tmp = TempDir::new().unwrap();
    let img = tmp.path().join("pic.png");
    fs::write(&img, b"not-a-real-png").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let area = ratatui::layout::Rect::new(0, 0, 60, 16);
    let text_of = |terminal: &ratatui::Terminal<ratatui::backend::TestBackend>| -> String {
        let buf = terminal.backend().buffer().clone();
        (0..16u16)
            .flat_map(|y| {
                (0..60u16)
                    .map(|x| buf[(x, y)].symbol().to_owned())
                    .collect::<Vec<_>>()
            })
            .collect()
    };

    // :view 场景（无 frecency 面板）：不得出现「仅元数据」快速提示。
    state.active_tab_mut().view_mode = true;
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(60, 16)).unwrap();
    terminal
        .draw(|f| crate::app::preview::render_view_path(f, &state, &img, area, None))
        .unwrap();
    let view_text: String = text_of(&terminal)
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    assert!(
        !view_text.contains("大小:14字节"),
        ":view 图片应直接渲染（不显元数据）: {view_text}"
    );

    // frecency 场景（预览未聚焦）：仍显示元数据快速提示。
    state.active_tab_mut().view_mode = false;
    state.active_tab_mut().pane_frecency = Some(crate::tab::FrecencyPane {
        sort_mode: crate::tab::FrecencySortMode::Frecency,
        entries: Vec::new(),
        query: String::new(),
        cursor: 0,
        normal: true,
        preview_open: true,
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
    terminal
        .draw(|f| crate::app::preview::render_view_path(f, &state, &img, area, None))
        .unwrap();
    let frec_text: String = text_of(&terminal)
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    assert!(
        frec_text.contains("Size14B"),
        "frecency 图片未聚焦应先显元数据: {frec_text}"
    );
}

#[test]
fn m1113_frecency_preview_navigation_matches_view() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("a.md");
    fs::write(&path, "# Intro\nneedle one\n## More\nneedle two\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut md_lines = vec!["Intro", "needle one", "More", "needle two"]
        .into_iter()
        .map(ratatui::text::Line::from)
        .collect::<Vec<_>>();
    md_lines.extend((4..40).map(|i| ratatui::text::Line::from(format!("tail {i}"))));
    state
        .md_preview
        .insert(path.clone(), (path.clone(), 40, md_lines));
    state.active_tab_mut().pane_frecency = Some(crate::tab::FrecencyPane {
        sort_mode: crate::tab::FrecencySortMode::Frecency,
        entries: vec![crate::frecency::ScoredEntry {
            path: path.to_string_lossy().into_owned(),
            topic: "file".to_owned(),
            keyword: String::new(),
            score: 1.0,
            grade: crate::frecency::Grade::None,
            last_visit: 0,
        }],
        query: String::new(),
        cursor: 0,
        normal: true,
        preview_open: true,
        preview_focus: true,
        preview_scroll: 0,
        preview_query: Some("needle".to_owned()),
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
    // j/k 滚动预览（与 :view 一致），不动列表光标。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
    );
    let pane = state.active_tab().pane_frecency.as_ref().unwrap();
    assert_eq!(pane.preview_scroll, 1);
    assert_eq!(pane.cursor, 0);
    // Markdown 搜索使用 mdcat 显示行：n 到第二次命中，N 回到第一次。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('n'),
        KeyModifiers::NONE,
    );
    let pane = state.active_tab().pane_frecency.as_ref().unwrap();
    assert_eq!(pane.preview_scroll, 1, "第二个命中行已在视口内，不应滚动");
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('N'),
        KeyModifiers::NONE,
    );
    let pane = state.active_tab().pane_frecency.as_ref().unwrap();
    assert_eq!(pane.preview_scroll, 1, "第一个命中行已在视口内，不应滚动");
    crate::app::keys::handle_key(
        &mut state,
        &mut input,
        &mut msg,
        KeyEvent::new(KeyCode::Char('G'), KeyModifiers::NONE),
        12,
    );
    assert_eq!(
        state
            .active_tab()
            .pane_frecency
            .as_ref()
            .unwrap()
            .preview_scroll,
        32,
        "frecency Markdown 预览 G 应定位到末屏"
    );
    // `/` 进入预览搜索态（由 Outcome 返回）。
    let outcome = press(
        &mut state,
        &mut input,
        KeyCode::Char('/'),
        KeyModifiers::NONE,
    );
    assert!(matches!(outcome, Outcome::EnterFrecencyPreviewSearch));
}

#[test]
fn m1161_mdcat_reference_block_stripped_from_markdown_preview() {
    // M116：mdcat Ratatui 渲染器会在文末追加 `[n]: target` 链接引用块；
    // 文件预览应裁掉，否则 G 到末尾只看到 TASKS.md / SPEC.md 之类噪声。
    let plain = |lines: &[ratatui::text::Line<'static>]| -> Vec<String> {
        lines
            .iter()
            .map(|l| l.spans.iter().map(|s| s.content.as_ref()).collect())
            .collect()
    };
    let md = "# Title\n\nSee [TASKS.md](TASKS.md) and [SPEC.md](SPEC.md).\n\nLast line.\n";
    let rendered = pulldown_cmark_mdcat::ratatui::text_from_str(md, 40).unwrap();
    let raw = plain(&rendered.lines);
    assert!(
        raw.iter().any(|l| l.trim_start().starts_with("[1]: ")),
        "mdcat 应追加链接引用块: {raw:?}"
    );
    let stripped = crate::state::strip_mdcat_reference_block(rendered.lines);
    let text = plain(&stripped);
    assert!(
        !text.iter().any(|l| l.trim_start().starts_with("[1]: ")),
        "引用块应被裁掉: {text:?}"
    );
    assert_eq!(
        text.last().map(|s| s.trim()),
        Some("Last line."),
        "最后一行应为正文: {text:?}"
    );

    // 没有链接的文档：行数与内容保持不变。
    let doc = pulldown_cmark_mdcat::ratatui::text_from_str("plain\n", 40).unwrap();
    let before = doc.lines.len();
    let after = crate::state::strip_mdcat_reference_block(doc.lines);
    assert_eq!(after.len(), before);
}

#[test]
fn md_checkbox_table_task_markers_render_like_task_lists() {
    // MD-CHECKBOX：任务列表项由 mdcat TaskListMarker 渲染为 `[ ]`/`[✓]`；
    // 表格单元格内的 `[ ]`/`[x]`/`[X]` 是普通文本，需在渲染前规范化，
    // 且不得改动内联代码、围栏代码块与普通段落。
    let plain = |lines: &[ratatui::text::Line<'static>]| -> Vec<String> {
        lines
            .iter()
            .map(|l| l.spans.iter().map(|s| s.content.as_ref()).collect())
            .collect()
    };
    let md = "- [ ] todo\n- [x] done\n- [X] cap\n\n| 状态 | 说明 |\n| --- | --- |\n| [ ] | todo |\n| [x] | done |\n| [X] | cap |\n| `[x]` | 代码 |\n\n```md\n[x]\n[ ]\n```\n\n普通段落 [x] 保留。\n";
    let normalized = crate::state::normalize_markdown_table_task_markers(md);
    assert!(normalized.contains("| [ ] | todo |"), "{normalized}");
    assert!(normalized.contains("| [✓] | done |"), "{normalized}");
    assert!(normalized.contains("| [✓] | cap |"), "{normalized}");
    assert!(normalized.contains("| `[x]` | 代码 |"), "{normalized}");
    assert!(
        normalized.contains("```md\n[x]\n[ ]\n```"),
        "围栏代码块不得改写: {normalized}"
    );
    assert!(
        normalized.contains("普通段落 [x] 保留。"),
        "普通段落不得改写: {normalized}"
    );

    let rendered = pulldown_cmark_mdcat::ratatui::text_from_str(&normalized, 80).unwrap();
    let text = plain(&rendered.lines);
    assert!(text.iter().any(|l| l.contains("• [ ] todo")), "{text:?}");
    assert!(text.iter().any(|l| l.contains("• [✓] done")), "{text:?}");
    assert!(text.iter().any(|l| l.contains("• [✓] cap")), "{text:?}");
    let checked = text.iter().map(|l| l.matches("[✓]").count()).sum::<usize>();
    assert_eq!(checked, 4, "仅任务列表 2 项 + 表格 2 项为 [✓]: {text:?}");
    assert!(
        text.iter().any(|l| l.contains("普通段落 [x] 保留。")),
        "{text:?}"
    );
    assert!(
        text.iter()
            .any(|l| l.contains("代码") && l.contains("[x]") && !l.contains("[✓]")),
        "单元格内联代码中的 [x] 应保持字面量: {text:?}"
    );

    // CRLF 表格行同样可规范化并保留行尾。
    let crlf = "| A | B |\r\n|---|---|\r\n| [x] | ok |\r\n";
    let crlf_norm = crate::state::normalize_markdown_table_task_markers(crlf);
    assert!(
        crlf_norm.contains("| [✓] | ok |\r\n"),
        "CRLF 表格应规范化: {crlf_norm:?}"
    );
}

#[test]
fn m1171_view_image_decode_starts_without_preview_focus() {
    // M117：M108 分流后，`:view`（w）未按 Tab 也应启动图片解码——
    // 此前仅在 preview_focus 时解码，导致永久停在「图片解码中」。
    let tmp = TempDir::new().unwrap();
    let png = tmp.path().join("pic.png");
    image::DynamicImage::new_rgb8(4, 4).save(&png).unwrap();
    fs::write(tmp.path().join("note.txt"), "x").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "pic.png")
        .unwrap();
    state.active_tab_mut().cursor = idx;
    assert!(state.active_tab_mut().toggle_view());
    assert!(!state.active_tab().preview_focus, "w 不进入预览焦点");

    let (target, full) = state.rendered_image_target().expect("应识别图片目标");
    assert_eq!(target, png);
    assert!(full, "普通 viewer 图片应完整渲染");
    state.ensure_image_preview(&target);
    assert_eq!(state.image_pending, Some((png.clone(), 0)));
}

#[test]
fn m1172_image_decode_timeout_and_failure_states() {
    let tmp = TempDir::new().unwrap();
    let png = tmp.path().join("pic.png");
    image::DynamicImage::new_rgb8(4, 4).save(&png).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());

    // 在途解码超过 5 秒 → 超时提示（不再无限「解码中」）。
    state.image_pending = Some((png.clone(), 0));
    state.image_pending_since = Some(std::time::Instant::now() - std::time::Duration::from_secs(6));
    assert_eq!(
        state.image_preview_status(&png),
        crate::state::ImagePreviewStatus::TimedOut
    );

    // 解码失败 → Failed；冷却期内不重复投递解码。
    state.image_pending = None;
    state.image_pending_since = None;
    state.image_failed = Some((png.clone(), 0, std::time::Instant::now()));
    assert_eq!(
        state.image_preview_status(&png),
        crate::state::ImagePreviewStatus::Failed
    );
    state.ensure_image_preview(&png);
    assert!(state.image_pending.is_none(), "失败冷却期内不应重复解码");

    // 冷却结束后允许重试。
    state.image_failed = Some((
        png.clone(),
        0,
        std::time::Instant::now() - std::time::Duration::from_secs(6),
    ));
    state.ensure_image_preview(&png);
    assert_eq!(state.image_pending, Some((png.clone(), 0)));
}

#[test]
fn m1173_image_decode_failure_is_reported_not_stuck() {
    // 损坏图片：后台解码失败必须在结果收割后标记 Failed，而不是永远 Decoding。
    let tmp = TempDir::new().unwrap();
    let bad = tmp.path().join("bad.png");
    fs::write(&bad, b"not a png").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.ensure_image_preview(&bad);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while state.image_pending.is_some() && std::time::Instant::now() < deadline {
        state.drain_preview_results();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(state.image_pending.is_none(), "失败后不得永久 pending");
    assert_eq!(
        state.image_preview_status(&bad),
        crate::state::ImagePreviewStatus::Failed
    );
}

#[test]
fn perfp_render_cache_miss_never_generates_preview_synchronously() {
    // PERF-OBS-4 根因回归：旧实现在 render 闭包的 else 分支同步解压归档/提取
    // PDF 文本，frame 出现秒级尖峰。新契约下渲染只读缓存；miss 显示元数据/占位。
    let tmp = TempDir::new().unwrap();
    let archive = tmp.path().join("dwell.tar.gz");
    fs::write(&archive, b"not a real gzip").unwrap();
    let pdf = tmp.path().join("bad.pdf");
    fs::write(&pdf, b"%PDF-1.4 junk").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().view_mode = true;

    // PVIEW：PDF miss 占位改为元数据面板（含 Size 字段），不再是「加载中」文案。
    for (name, expect) in [("dwell.tar.gz", "Size"), ("bad.pdf", "Size")] {
        let idx = state
            .active_tab()
            .entries
            .iter()
            .position(|e| e.name == name)
            .unwrap();
        state.active_tab_mut().cursor = idx;
        let target = tmp.path().join(name);
        let backend = ratatui::backend::TestBackend::new(120, 24);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        let started = std::time::Instant::now();
        terminal
            .draw(|f| render(f, &state, &InputMode::Normal, None))
            .unwrap();
        assert!(
            started.elapsed() < std::time::Duration::from_millis(500),
            "{name} 渲染不应同步生成预览: {:?}",
            started.elapsed()
        );
        assert!(
            state.special_preview.peek(&target).is_none(),
            "{name} 渲染不得写入后台生成结果缓存"
        );
        assert!(
            state.archive_preview_cache.borrow().is_empty(),
            "{name} 渲染不得触发同步归档解压"
        );
        let buf = terminal.backend().buffer().clone();
        let pane_text: String = (0..24u16)
            .map(|y| {
                (60..120u16)
                    .map(|x| buf[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect();
        let compact = pane_text.replace(' ', "");
        assert!(
            compact.contains(&expect.replace(' ', "")),
            "{name} 应显示元数据/占位: {pane_text}"
        );
    }
}

#[test]
fn pdf_s2_tab_and_esc_return_focus_to_list() {
    // FIX 复现：Tab 进入 PDF 查看区后，Tab / Esc 应能退回列表栏。
    let tmp = TempDir::new().unwrap();
    let pdf = tmp.path().join("big.pdf");
    fs::write(&pdf, b"%PDF-1.4 repro").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "big.pdf")
        .unwrap();
    state.active_tab_mut().cursor = idx;
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('w'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Tab,
        KeyModifiers::NONE,
    );
    assert!(
        state.active_tab().preview_focus,
        "Tab 应进入查看区: view={} viewer={:?}",
        state.active_tab().view_mode,
        state.active_tab().viewer.as_ref().map(|v| &v.path)
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Tab,
        KeyModifiers::NONE,
    );
    assert!(
        !state.active_tab().preview_focus,
        "Tab 应退回列表: view={}",
        state.active_tab().view_mode
    );
}

#[test]
fn pdf_opt_1_large_pdf_allows_paging() {
    // PDF-OPT-1：取消 64MiB 单页限制；大 PDF `]` 可翻页，后台按当前页请求。
    let tmp = TempDir::new().unwrap();
    let big = tmp.path().join("big.pdf");
    let f = std::fs::File::create(&big).unwrap();
    f.set_len(crate::pdf::PDF_PREVIEW_MAX_BYTES + 1).unwrap();
    drop(f);
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "big.pdf")
        .unwrap();
    state.active_tab_mut().cursor = idx;
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('w'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Tab,
        KeyModifiers::NONE,
    );
    assert!(state.active_tab().preview_focus, "Tab 应进入查看区");
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char(']'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state.active_tab().viewer.as_ref().unwrap().page,
        1,
        "大 PDF `]` 应可翻页"
    );
    assert!(
        !msg.as_deref().is_some_and(|m| m.contains("仅预览第一页")),
        "不应再出现 64MiB 限制提示: {msg:?}"
    );
    state.refresh_pdf_page_async();
    assert_eq!(
        state.pdf_page_pending,
        Some((big.clone(), 1)),
        "大 PDF 后台 worker 按当前页请求"
    );
}

#[test]
fn preview_fix_s1_pdf_visual_uses_cached_thread_protocol_and_redraws() {
    // PREVIEW-FIX MUST 2/3：S1 PDF 视觉页只读取后台解码的 pdf_preview，走
    // ThreadProtocol 缓存；后台 resize 结果可被 drain 并驱动重画；全量重绘复用协议。
    let tmp = TempDir::new().unwrap();
    let pdf = tmp.path().join("scan.pdf");
    fs::write(&pdf, b"%PDF-1.4\n%%EOF\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "scan.pdf")
        .unwrap();
    state.active_tab_mut().cursor = idx;
    state.active_tab_mut().toggle_view();
    assert!(state.active_tab().view_mode);
    assert!(!state.active_tab().preview_focus);

    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 30)).unwrap();
    // 尚未解码：显示占位/元数据，不创建协议缓存（渲染线程不做同步 PNG 解码）。
    state.pdf_page_pending = Some((pdf.clone(), 0));
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    assert!(
        state.pdf_thread_preview.borrow().is_none(),
        "pdf_preview 未就绪时不得创建协议缓存"
    );

    // 模拟后台 worker 解码结果到达。
    state.pdf_page_pending = None;
    let mut rgba = image::RgbaImage::new(8, 8);
    for px in rgba.pixels_mut() {
        *px = image::Rgba([255, 0, 0, 255]);
    }
    state.pdf_preview = Some((pdf.clone(), 0, image::DynamicImage::ImageRgba8(rgba)));

    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    {
        let guard = state.pdf_thread_preview.try_borrow().unwrap();
        let preview = guard
            .as_ref()
            .expect("首个视觉帧应创建 ThreadProtocol 缓存");
        assert_eq!(preview.path, pdf);
        assert_eq!(preview.page, Some(0));
        assert!(
            preview.pending,
            "首帧应把 resize+encode 请求交给后台 worker"
        );
    }
    assert!(state.has_pending_background_work());

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut saw_dirty = false;
    loop {
        saw_dirty |= state.drain_image_resizes();
        let pending = state
            .pdf_thread_preview
            .try_borrow()
            .unwrap()
            .as_ref()
            .unwrap()
            .pending;
        if !pending {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "PDF 协议编码 worker 超时"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(saw_dirty, "后台 resize 结果到达应返回 dirty 驱动重画");
    {
        let guard = state.pdf_thread_preview.try_borrow().unwrap();
        let preview = guard.as_ref().unwrap();
        assert!(preview.proto.protocol_type().is_some(), "协议应已就绪");
    }
    assert!(!state.has_pending_background_work());

    // 稳态重画与 swap_buffers 全量重绘都复用已有缓存协议，不再发新请求，
    // 且全量重绘后视觉内容仍在（缓冲中可见红色 halfblock 协议输出）。
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    terminal.swap_buffers();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let red_cells = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .filter(|cell| {
            [cell.fg, cell.bg].into_iter().any(
                |c| matches!(c, ratatui::style::Color::Rgb(r, g, b) if r > 0 && g == 0 && b == 0),
            )
        })
        .count();
    assert!(red_cells > 0, "全量重绘后 PDF 视觉页应经缓存协议原地恢复");
    let guard = state.pdf_thread_preview.try_borrow().unwrap();
    let preview = guard.as_ref().unwrap();
    assert!(!preview.pending, "缓存协议重绘不应重新编码");
    assert!(!state.has_pending_background_work());
}

#[test]
fn preview_fix_focus_return_repaints_pdf_visual_from_cached_protocol_without_clear() {
    // PREVIEW-FIX MUST 6 / PF-6：焦点返回走 FLICKER-1 原地全量重绘（swap_buffers，
    // 禁止 terminal.clear/CSI 2J）；S2 PDF 视觉页经已缓存 ThreadProtocol 重写恢复，
    // 不重新解码、不重新发编码请求、不物理清屏。
    use super::render_mod::CountingBackend;
    let tmp = TempDir::new().unwrap();
    let pdf = tmp.path().join("scan.pdf");
    fs::write(&pdf, b"%PDF-1.4\n%%EOF\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "scan.pdf")
        .unwrap();
    state.active_tab_mut().cursor = idx;
    state.active_tab_mut().toggle_view();
    state.active_tab_mut().preview_focus = true;
    let mut rgba = image::RgbaImage::new(8, 8);
    for px in rgba.pixels_mut() {
        *px = image::Rgba([255, 0, 0, 255]);
    }
    state.pdf_preview = Some((pdf.clone(), 0, image::DynamicImage::ImageRgba8(rgba)));
    state.pdf_page_pending = None;

    let mut terminal = ratatui::Terminal::new(CountingBackend::new(100, 30)).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        state.drain_image_resizes();
        let pending = state
            .pdf_thread_preview
            .try_borrow()
            .unwrap()
            .as_ref()
            .unwrap()
            .pending;
        if !pending {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "PDF 协议编码 worker 超时"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    // 让视觉页真正绘制进缓冲并进入稳定态（再次绘制无 diff 输出）。
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let steady_cells = terminal.backend().cells_drawn;
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    assert_eq!(
        terminal.backend().cells_drawn,
        steady_cells,
        "稳态无变化时 draw 不应输出单元格"
    );

    // 模拟 run loop 的 FocusGained/周期兜底路径：只 swap_buffers 后重画。
    terminal.swap_buffers();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let repainted = terminal.backend().cells_drawn - steady_cells;
    assert!(
        repainted > 100,
        "焦点返回全量重绘应原地重写大量内容单元格，实际 {repainted}"
    );
    assert_eq!(
        terminal.backend().clear_calls,
        0,
        "焦点返回重绘不得调用 clear/clear_region（无 CSI 2J/DSR）"
    );
    let red_cells = terminal
        .backend()
        .inner
        .buffer()
        .content()
        .iter()
        .filter(|cell| {
            [cell.fg, cell.bg].into_iter().any(
                |c| matches!(c, ratatui::style::Color::Rgb(r, g, b) if r > 0 && g == 0 && b == 0),
            )
        })
        .count();
    assert!(
        red_cells > 0,
        "焦点返回全量重绘后 S2 PDF 视觉页应经缓存协议恢复"
    );
    let guard = state.pdf_thread_preview.try_borrow().unwrap();
    let preview = guard.as_ref().unwrap();
    assert_eq!(preview.path, pdf);
    assert_eq!(preview.page, Some(0));
    assert!(!preview.pending, "缓存协议重绘不应重新发起 resize+encode");
    assert!(!state.drain_image_resizes());
    assert!(!state.has_pending_background_work());
    drop(guard);
    assert!(state.pdf_preview.is_some(), "重绘不得丢弃已解码视觉页");
}

#[test]
fn preview_fix_pdf_visual_render_never_decodes_page_cache_png_synchronously() {
    // PREVIEW-FIX MUST 2：渲染线程只读后台解好的 pdf_preview；即使 PAGE_CACHE
    // 有对应键（甚至 PNG 文件不可读），也不得在渲染闭包里同步解码/调 render_file。
    let tmp = TempDir::new().unwrap();
    let pdf = tmp.path().join("scan.pdf");
    fs::write(&pdf, b"%PDF-1.4\n%%EOF\n").unwrap();
    let bogus_png = tmp.path().join("not-a-png.png");
    fs::write(&bogus_png, b"not png").unwrap();
    crate::pdf::test_put_visual_page_cache(&pdf, 0, Some(bogus_png));
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "scan.pdf")
        .unwrap();
    state.active_tab_mut().cursor = idx;
    state.active_tab_mut().toggle_view();
    state.pdf_preview = None;
    state.pdf_page_pending = None;
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 30)).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let guard = state.pdf_thread_preview.try_borrow().unwrap();
    assert!(
        guard.is_none(),
        "无后台解码图时不得创建协议或同步渲染缓存 PNG"
    );
    let text: String = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|c| c.symbol())
        .collect();
    assert!(
        !text.contains("PDF 图像渲染失败"),
        "渲染分支不应同步读取/解码 PAGE_CACHE PNG"
    );
    crate::pdf::test_clear_visual_page_cache(&pdf);
}

fn s2_tab_at(path: &std::path::Path) -> Tab {
    let mut tab = Tab::from_physical(path, Config::default()).unwrap();
    tab.view_mode = true;
    tab.viewer = Some(crate::tab::ViewerState {
        line_count: 20,
        total_lines: 20,
        path: Some(path.join("f00")),
        ..Default::default()
    });
    tab.preview_focus = true;
    tab
}

#[test]
fn preview_fix_s2_tab_sequences_support_count_cycle_and_sync_map() {
    // PREVIEW-FIX MUST 5：S2 下 3gt/gt/gT/gn/gc 按全局标签语义生效；
    // 计数与列表一致（越界钳制末 tab），切换后键位表跟随新 tab 预览焦点。
    let (tmp, mut state) = make_state(2);
    // 从 S0 用 `w` 打开预览（S1）再 `Tab` 进 S2，同时覆盖模式表切换链路。
    state.push_tab(s2_tab_at(tmp.path()));
    state.push_tab(s2_tab_at(tmp.path()));
    state.active = 0;

    let layers = crate::config::KeymapLayers {
        view: crate::config::ModeLayers {
            prepend: vec![(
                vec![crate::keymap::Key::plain(KeyCode::Char('Z'))],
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
    let mut msg = None;
    let z = [crate::keymap::Key::plain(KeyCode::Char('Z'))];
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('w'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Tab,
        KeyModifiers::NONE,
    );
    assert!(state.active_tab().preview_focus);
    assert!(input.keymap.is_explicit(&z), "S2 应使用 view 键位表");

    // 3gt → 第 3 个 tab（active=2），切换后仍在新 tab 的 S2，键位表保持 view。
    for code in [KeyCode::Char('3'), KeyCode::Char('g'), KeyCode::Char('t')] {
        press_msg(&mut state, &mut input, &mut msg, code, KeyModifiers::NONE);
    }
    assert_eq!(state.active, 2, "3gt 切到第 3 个 tab");
    assert!(state.active_tab().preview_focus);
    assert!(
        input.keymap.is_explicit(&z),
        "新 tab 仍预览焦点则保持 view 表"
    );

    // 9gt 越界钳制末 tab。先切回 tab 0。
    for code in [KeyCode::Char('1'), KeyCode::Char('g'), KeyCode::Char('t')] {
        press_msg(&mut state, &mut input, &mut msg, code, KeyModifiers::NONE);
    }
    assert_eq!(state.active, 0);
    for code in [KeyCode::Char('9'), KeyCode::Char('g'), KeyCode::Char('t')] {
        press_msg(&mut state, &mut input, &mut msg, code, KeyModifiers::NONE);
    }
    assert_eq!(state.active, 2, "9gt 钳制到末 tab");

    // N gT 与 gt 同样走 goto_tab(N)；无计数 gt/gT 循环。
    for code in [KeyCode::Char('2'), KeyCode::Char('g'), KeyCode::Char('T')] {
        press_msg(&mut state, &mut input, &mut msg, code, KeyModifiers::NONE);
    }
    assert_eq!(state.active, 1, "2gT 跳到第 2 个 tab");
    for code in [KeyCode::Char('g'), KeyCode::Char('t')] {
        press_msg(&mut state, &mut input, &mut msg, code, KeyModifiers::NONE);
    }
    assert_eq!(state.active, 2, "gt 下一个并循环");
    for code in [KeyCode::Char('g'), KeyCode::Char('T')] {
        press_msg(&mut state, &mut input, &mut msg, code, KeyModifiers::NONE);
    }
    assert_eq!(state.active, 1, "gT 上一个并循环");

    // gn 新建 tab（cloned_view：无 viewer/preview_focus）→ 键位表回 Normal。
    for code in [KeyCode::Char('g'), KeyCode::Char('n')] {
        press_msg(&mut state, &mut input, &mut msg, code, KeyModifiers::NONE);
    }
    assert_eq!(state.tabs.len(), 4);
    assert_eq!(state.active, 3);
    assert!(!state.active_tab().preview_focus, "gn 新 tab 为列表焦点");
    assert!(!input.keymap.is_explicit(&z), "列表焦点应回 Normal 键位表");

    // gc 关闭当前 tab → 回到仍处 S2 的 tab 2，键位表回 view。
    for code in [KeyCode::Char('g'), KeyCode::Char('c')] {
        press_msg(&mut state, &mut input, &mut msg, code, KeyModifiers::NONE);
    }
    assert_eq!(state.tabs.len(), 3);
    assert_eq!(state.active, 2);
    assert!(state.active_tab().preview_focus);
    assert!(
        input.keymap.is_explicit(&z),
        "关闭后新 tab 预览焦点则回 view 表"
    );
}

#[test]
fn preview_fix_s2_gt_to_list_tab_drops_view_map_and_gg_stays_preview() {
    // 切到列表焦点 tab → 键位表回 Normal；gg/带计数 g 后接非标签键不泄漏到标签。
    let (tmp, mut state) = make_state(2);
    let mut list_tab = Tab::from_physical(tmp.path(), Config::default()).unwrap();
    list_tab.view_mode = false;
    state.push_tab(list_tab);
    state.active = 0;
    state.active_tab_mut().view_mode = true;
    state.active_tab_mut().viewer = Some(crate::tab::ViewerState {
        scroll: 5,
        line_count: 20,
        total_lines: 20,
        path: Some(tmp.path().join("f00")),
        ..Default::default()
    });
    state.active_tab_mut().preview_focus = true;
    let layers = crate::config::KeymapLayers {
        view: crate::config::ModeLayers {
            prepend: vec![(
                vec![crate::keymap::Key::plain(KeyCode::Char('Z'))],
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
    let mut msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Tab,
        KeyModifiers::NONE,
    );
    assert!(!state.active_tab().preview_focus);
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Tab,
        KeyModifiers::NONE,
    );
    assert!(state.active_tab().preview_focus);
    let z = [crate::keymap::Key::plain(KeyCode::Char('Z'))];
    assert!(input.keymap.is_explicit(&z));

    // gg 仍把预览滚动回顶，不切 tab。
    for code in [KeyCode::Char('g'), KeyCode::Char('g')] {
        press_msg(&mut state, &mut input, &mut msg, code, KeyModifiers::NONE);
    }
    assert_eq!(state.active, 0);
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().scroll, 0);

    // 3 后按 g 再按 j：计数应被消费，预览仅滚动 1 行（不泄漏成 3j）。
    for code in [KeyCode::Char('3'), KeyCode::Char('g'), KeyCode::Char('j')] {
        press_msg(&mut state, &mut input, &mut msg, code, KeyModifiers::NONE);
    }
    assert_eq!(state.active, 0);
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().scroll, 1);

    // 切到非预览焦点 tab：键位表回 Normal。
    for code in [KeyCode::Char('2'), KeyCode::Char('g'), KeyCode::Char('t')] {
        press_msg(&mut state, &mut input, &mut msg, code, KeyModifiers::NONE);
    }
    assert_eq!(state.active, 1);
    assert!(!input.keymap.is_explicit(&z), "列表焦点 tab 应回 Normal 表");
}

#[test]
fn preview_fix_s2_gc_last_tab_returns_quit() {
    let (_tmp, mut state) = make_state(1);
    state.active_tab_mut().view_mode = true;
    state.active_tab_mut().viewer = Some(crate::tab::ViewerState {
        line_count: 5,
        total_lines: 5,
        ..Default::default()
    });
    state.active_tab_mut().preview_focus = true;
    let mut input = InputState::default();
    let mut msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('g'),
        KeyModifiers::NONE,
    );
    let out = press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('c'),
        KeyModifiers::NONE,
    );
    assert_eq!(out, Outcome::Quit, "关闭最后一个 tab 应请求退出");
}

#[test]
fn scroll_fix_special_archive_target_does_not_spawn_viewer_or_stick_pending() {
    // SCROLL-FIX 回归：Office/归档目标由 special worker 独占。修复前
    // refresh_viewer_async 会投递通用 Viewer 载荷并递增共享 preview_generation，
    // 顶掉在途 special 结果、special_pending 永真 → 空闲循环重绘/重复 spawn。
    let tmp = TempDir::new().unwrap();
    let zip = tmp.path().join("bundle.zip");
    crate::archive::make_test_zip(&zip);
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().view_mode = true;
    state.active_tab_mut().activate_viewer();
    state.active_tab_mut().cursor = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "bundle.zip")
        .expect("zip entry");
    // 把 viewer.path 设成旧目标，迫使 refresh_viewer_follow 认为需要刷新。
    state.active_tab_mut().viewer = Some(crate::tab::ViewerState {
        path: Some(tmp.path().join("old.txt")),
        ..Default::default()
    });
    // 模拟防抖已到期（真实主循环里 100ms 后 follow 返回目标并清 pending）。
    let stale = std::time::Instant::now() - std::time::Duration::from_millis(200);
    state.active_tab_mut().viewer_pending = Some((zip.clone(), stale));
    let before_gen = state.preview_generation;
    state.refresh_viewer_async(80);
    assert_eq!(
        state.preview_generation, before_gen,
        "归档 special 目标不得触发通用 Viewer worker/递增代次"
    );
    assert!(
        state.active_tab().viewer_pending.is_none(),
        "归档 special 目标不得残留 viewer_pending"
    );
    assert!(
        state.preview_rx.try_recv().is_err(),
        "不得投递通用 Viewer 结果"
    );
    // 主循环的 special 启动路径仍正常：结果到达后缓存写入、pending 收敛。
    state.ensure_special_preview_at_width(&zip, false, 80);
    assert!(state.special_pending.is_some());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while state.special_preview.peek(&zip).is_none() && std::time::Instant::now() < deadline {
        state.drain_preview_results();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(
        state.special_preview.peek(&zip).is_some(),
        "special 结果应到达"
    );
    assert!(state.special_pending.is_none(), "special_pending 应清空");
    let gen_after_special = state.preview_generation;
    // 模拟后续空闲帧：不得再 spawn / 递增代次 / 卡 pending。
    for _ in 0..3 {
        state.refresh_viewer_async(80);
    }
    assert_eq!(state.preview_generation, gen_after_special);
    assert!(!state.has_pending_background_work(), "后台工作应已收敛");
    assert!(state.preview_rx.try_recv().is_err());
}

#[test]
fn fix21_invalidate_image_protocol_caches_clears_both_slots() {
    // FIX-21：cell 尺度变化后必须失效图片与 PDF 的线程化协议缓存，下一帧按新
    // 字体重建；无缓存时返回 false（避免无意义重绘）。
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mk = |path: PathBuf| {
        let (req_tx, _req_rx) = std::sync::mpsc::channel();
        let (_resp_tx, resp_rx) = std::sync::mpsc::channel();
        let img = image::DynamicImage::new_rgb8(8, 8);
        let proto = ratatui_image::thread::ThreadProtocol::new(
            req_tx,
            Some(state.image_engine.resize_protocol(img)),
        );
        crate::state::ThreadPreview {
            path,
            page: None,
            rect: ratatui::layout::Rect::new(0, 0, 2, 2),
            proto,
            rx: resp_rx,
            retry_after: None,
            pending: false,
            scale: 1.0,
            sixel_shrink_attempts: 0,
            fallback_halfblocks: false,
            pending_scale_rebuild: false,
        }
    };
    *state.thread_preview.borrow_mut() = Some(mk(tmp.path().join("a.png")));
    *state.pdf_thread_preview.borrow_mut() = Some(mk(tmp.path().join("a.pdf")));
    assert!(state.invalidate_image_protocol_caches());
    assert!(state.thread_preview.borrow().is_none());
    assert!(state.pdf_thread_preview.borrow().is_none());
    assert!(!state.invalidate_image_protocol_caches());
}

fn remote_preview_row_text(buf: &ratatui::buffer::Buffer, y: u16, width: u16) -> String {
    (0..width).map(|x| buf[(x, y)].symbol()).collect()
}

fn remote_preview_find_col(
    buf: &ratatui::buffer::Buffer,
    y: u16,
    width: u16,
    needle: &str,
) -> Option<u16> {
    let chars: Vec<&str> = (0..width).map(|x| buf[(x, y)].symbol()).collect();
    let needle_chars: Vec<String> = needle.chars().map(|c| c.to_string()).collect();
    (0..chars.len())
        .find(|&i| {
            i + needle_chars.len() <= chars.len()
                && needle_chars
                    .iter()
                    .enumerate()
                    .all(|(j, c)| chars[i + j] == c)
        })
        .map(|i| i as u16)
}

#[test]
fn docker_ui_8_waiting_placeholder_matches_final_title_and_has_no_border() {
    // DOCKER-PREVIEW-ALIGN（修订 DOCKER-UI-8）：等待态标题与最终预览同源
    // （逻辑远端路径 + 焦点样式 + 同源方框 + 元数据面板），副本就绪后同区域切换最终渲染。
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    let (tmp, mut state) = mock_remote_state();
    crate::app::exec::remote_enter(&mut state, "dev", std::path::Path::new("/")).unwrap();
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "readme.md")
        .expect("mock 远端文件存在");
    let tab = state.active_tab_mut();
    tab.cursor = idx;
    tab.view_mode = true;
    tab.preview_focus = false;
    tab.viewer = None;
    tab.archive_preview_tmp = None;
    tab.remote_dir_preview = None;
    tab.entries[idx].mtime = 1_700_000_000;
    let area = ratatui::layout::Rect::new(0, 0, 80, 12);
    let render_buf = |state: &AppState| {
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 12)).unwrap();
        terminal
            .draw(|f| crate::app::preview::render_view_content(f, state, area))
            .unwrap();
        terminal.backend().buffer().clone()
    };
    let b0 = render_buf(&state);
    let row0_placeholder = remote_preview_row_text(&b0, 0, 80);
    assert!(
        row0_placeholder.contains("dev:/readme.md"),
        "占位标题应为逻辑远端路径: {row0_placeholder}"
    );
    assert!(!row0_placeholder.contains("view"), "不再显示 view 标题");
    let all0: String = (0..12u16)
        .map(|y| remote_preview_row_text(&b0, y, 80))
        .collect::<Vec<_>>()
        .join("\n");
    let compact0: String = all0.chars().filter(|c| !c.is_whitespace()).collect();
    // DOCKER-PREVIEW-ALIGN：等待期与本地同源——逻辑标题 + 方框 + 元数据面板，
    // 字段取父目录已加载条目（13B、text/md），不显示「预览准备中…」。
    assert!(
        compact0.contains("Size")
            && compact0.contains("13B")
            && compact0.contains("2023-11-14")
            && compact0.contains("MIME"),
        "等待期元数据面板（复用父目录 size/mtime）: {all0}"
    );
    assert!(
        !compact0.contains("预览准备中"),
        "不再有独立占位文案: {all0}"
    );
    for ch in ['│', '─', '┌', '┐', '└', '┘'] {
        assert!(all0.contains(ch), "等待期应与最终预览同源方框: {all0}");
    }
    let style_at = |buf: &ratatui::buffer::Buffer, x: u16, y: u16| {
        let c = &buf[(x, y)];
        (c.fg, c.bg, c.modifier)
    };
    let expect_style = |style: ratatui::style::Style| {
        (
            style.fg.unwrap_or(Color::Reset),
            style.bg.unwrap_or(Color::Reset),
            style.add_modifier,
        )
    };
    assert_eq!(
        style_at(&b0, 0, 0),
        expect_style(crate::app::render::vifm_style("TopLine")),
        "S1 占位标题失焦样式"
    );
    // S2：预览获焦后占位标题切 TopLineSel，与最终预览同源。
    state.active_tab_mut().preview_focus = true;
    let b0_focus = render_buf(&state);
    assert_eq!(remote_preview_row_text(&b0_focus, 0, 80), row0_placeholder);
    assert_eq!(
        style_at(&b0_focus, 0, 0),
        expect_style(crate::app::render::vifm_style("TopLineSel")),
        "S2 占位标题聚焦样式"
    );
    // 就绪：临时只读副本落盘并记录结果 → 同区域切换最终预览，标题保持同一逻辑路径。
    state.active_tab_mut().preview_focus = false;
    let copy = tmp.path().join("preview-copy.txt");
    fs::write(&copy, "hello preview\n").unwrap();
    let key = crate::tab::remote_preview_key("dev", std::path::Path::new("/readme.md"));
    let msg = state
        .active_tab_mut()
        .record_preview_copy_result(key, Ok(copy));
    assert!(msg.is_none());
    state.active_tab_mut().activate_viewer();
    let b1 = render_buf(&state);
    let row0_final = remote_preview_row_text(&b1, 0, 80);
    assert_eq!(row0_final, row0_placeholder, "就绪后标题应与占位一致");
    assert_eq!(
        style_at(&b1, 0, 0),
        expect_style(crate::app::render::vifm_style("TopLine")),
        "最终预览标题样式与占位一致"
    );
    let all1: String = (0..12u16)
        .map(|y| remote_preview_row_text(&b1, y, 80))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(all1.contains("hello preview"), "就绪后显示最终内容: {all1}");
    assert!(!all1.contains("预览准备中"), "就绪后不残留占位: {all1}");
    assert!(!row0_final.contains("preview-copy"), "标题不暴露临时路径");
}

#[test]
fn docker_ui_8_remote_directory_preview_matches_directory_list() {
    // DOCKER-UI-8：远端目录预览按目录列表样式结构化渲染（逻辑标题、图标、
    // 目录尾 `/`、类型着色、属性列对齐），事件循环快照转换自 RemoteFs::list。
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    let (_tmp, mut state) = mock_remote_state();
    crate::app::exec::remote_enter(&mut state, "dev", std::path::Path::new("/")).unwrap();
    let (entries, truncated) =
        crate::app::exec::remote_dir_preview_snapshot(&mut state, "dev", std::path::Path::new("/"))
            .unwrap();
    assert_eq!(
        entries.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
        vec!["docs", "readme.md"],
        "快照条目顺序沿用后端目录列表（目录优先、名称升序）"
    );
    assert!(!truncated);
    // 当前焦点在目录 `docs`（逻辑 key `dev:/docs`）；快照内容沿用根列表条目测样式。
    let docs_idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "docs")
        .unwrap();
    let msg = state
        .active_tab_mut()
        .record_remote_dir_preview_result("dev:/docs".to_owned(), Ok((entries, truncated)));
    assert!(msg.is_none());
    let tab = state.active_tab_mut();
    tab.cursor = docs_idx;
    tab.view_mode = true;
    tab.preview_focus = false;
    let area = ratatui::layout::Rect::new(0, 0, 80, 12);
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 12)).unwrap();
    terminal
        .draw(|f| crate::app::preview::render_view_content(f, &state, area))
        .unwrap();
    let b = terminal.backend().buffer().clone();
    let row0 = remote_preview_row_text(&b, 0, 80);
    assert!(row0.contains("dev:/docs"), "目录预览逻辑标题: {row0}");
    assert_eq!(
        (b[(0, 0)].fg, b[(0, 0)].bg, b[(0, 0)].modifier),
        {
            let s = crate::app::render::vifm_style("TopLine");
            (
                s.fg.unwrap_or(Color::Reset),
                s.bg.unwrap_or(Color::Reset),
                s.add_modifier,
            )
        },
        "目录预览标题失焦样式与目录列表一致"
    );
    let all: String = (0..12u16)
        .map(|y| remote_preview_row_text(&b, y, 80))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(all.contains("docs/"), "目录尾 `/`: {all}");
    assert!(all.contains("readme.md"), "文件行: {all}");
    // 行首空白 + 图标（与目录列表同源）。
    let docs_icon =
        crate::icons::icon_for(std::path::Path::new("/docs"), crate::icons::IconTheme::Dark).glyph;
    let readme_icon = crate::icons::icon_for(
        std::path::Path::new("/readme.md"),
        crate::icons::IconTheme::Dark,
    )
    .glyph;
    let docs_row = (0..12u16)
        .find(|&y| remote_preview_row_text(&b, y, 80).contains("docs/"))
        .expect("docs 行可见");
    let readme_row = (0..12u16)
        .find(|&y| remote_preview_row_text(&b, y, 80).contains("readme.md"))
        .expect("readme 行可见");
    assert!(remote_preview_row_text(&b, docs_row, 80).contains(docs_icon));
    assert!(remote_preview_row_text(&b, readme_row, 80).contains(readme_icon));
    assert_eq!(
        b[(1, docs_row)].symbol(),
        " ",
        "预览方框内行首空白与目录列表一致"
    );
    // 类型着色：目录行名称采用 Directory 文件类型色。
    let dir_style = crate::app::render::filetype_style(crate::tab::FileTypeClass::Directory);
    let dir_col = remote_preview_find_col(&b, docs_row, 80, "docs").unwrap();
    assert_eq!(
        b[(dir_col, docs_row)].fg,
        dir_style.fg.unwrap_or(Color::Reset),
        "目录名称类型着色"
    );
    // 属性列：目录 <DIR> 与文件大小右对齐到同一列。
    let dir_attr = remote_preview_find_col(&b, docs_row, 80, "<DIR>").expect("<DIR> 属性列");
    let file_attr = remote_preview_find_col(&b, readme_row, 80, "13B").expect("大小属性列");
    assert_eq!(
        dir_attr + "<DIR>".len() as u16,
        file_attr + "13B".len() as u16,
        "目录/文件属性列右对齐"
    );
    // DOCKER-UI-12：远端目录预览与普通目录预览同源，有方框标识「预览」。
    for ch in ['│', '─', '┌', '┐', '└', '┘'] {
        assert!(all.contains(ch), "远端目录预览应有预览方框 {ch}: {all}");
    }
}

#[test]
fn docker_ui_8_remote_directory_preview_empty_directory() {
    // DOCKER-UI-8：空目录结构化预览显示可读占位，标题仍为逻辑远端路径。
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    let (_tmp, mut state) = mock_remote_state();
    crate::app::exec::remote_enter(&mut state, "dev", std::path::Path::new("/")).unwrap();
    let docs_idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "docs")
        .unwrap();
    state.active_tab_mut().cursor = docs_idx;
    state.active_tab_mut().view_mode = true;
    let msg = state
        .active_tab_mut()
        .record_remote_dir_preview_result("dev:/docs".to_owned(), Ok((Vec::new(), false)));
    assert!(msg.is_none());
    let area = ratatui::layout::Rect::new(0, 0, 60, 8);
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(60, 8)).unwrap();
    terminal
        .draw(|f| crate::app::preview::render_view_content(f, &state, area))
        .unwrap();
    let b = terminal.backend().buffer().clone();
    let all: String = (0..8u16)
        .map(|y| remote_preview_row_text(&b, y, 60))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(remote_preview_row_text(&b, 0, 60).contains("dev:/docs"));
    let compact: String = all.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(compact.contains("（空目录）"), "空目录占位: {all}");
    assert!(!all.contains("预览准备中"));
    for ch in ['│', '─', '┌', '┐', '└', '┘'] {
        assert!(all.contains(ch), "空目录预览也应在预览方框内 {ch}: {all}");
    }
}

#[test]
fn docker_preview_align_remote_dir_waiting_uses_loading_label() {
    // DOCKER-PREVIEW-ALIGN / DOCKER-UI-12：远端目录快照未就绪时在预览方框内
    // 显示逻辑标题 + VIEW-CONTRACT §7 加载提示，就绪后同区域切换为结构化目录列表。
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    let (_tmp, mut state) = mock_remote_state();
    crate::app::exec::remote_enter(&mut state, "dev", std::path::Path::new("/")).unwrap();
    let docs_idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "docs")
        .unwrap();
    state.active_tab_mut().cursor = docs_idx;
    state.active_tab_mut().view_mode = true;
    let area = ratatui::layout::Rect::new(0, 0, 60, 8);
    let render_all = |state: &AppState| {
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(60, 8)).unwrap();
        terminal
            .draw(|f| crate::app::preview::render_view_content(f, state, area))
            .unwrap();
        let b = terminal.backend().buffer().clone();
        let all: String = (0..8u16)
            .map(|y| remote_preview_row_text(&b, y, 60))
            .collect::<Vec<_>>()
            .join("\n");
        (remote_preview_row_text(&b, 0, 60), all)
    };
    let (row0, all0) = render_all(&state);
    let compact0: String = all0.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(row0.contains("dev:/docs"), "标题为逻辑远端路径: {row0}");
    assert!(
        compact0.contains("加载中"),
        "目录等待期显示加载提示: {all0}"
    );
    assert!(!compact0.contains("预览准备中"), "不再显示独立占位: {all0}");
    for ch in ['│', '─', '┌', '┐', '└', '┘'] {
        assert!(all0.contains(ch), "远端目录等待态也应在预览方框内: {all0}");
    }
    let (entries, truncated) = crate::app::exec::remote_dir_preview_snapshot(
        &mut state,
        "dev",
        std::path::Path::new("/docs"),
    )
    .unwrap();
    assert!(
        state
            .active_tab_mut()
            .record_remote_dir_preview_result("dev:/docs".to_owned(), Ok((entries, truncated)))
            .is_none()
    );
    let (row1, all1) = render_all(&state);
    assert_eq!(row1, row0, "就绪后标题与等待期一致");
    let compact1: String = all1.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(all1.contains("notes.md"), "就绪后显示目录条目: {all1}");
    assert!(
        !compact1.contains("加载中"),
        "就绪后不再显示加载提示: {all1}"
    );
    for ch in ['│', '─', '┌', '┐', '└', '┘'] {
        assert!(all1.contains(ch), "远端目录预览应有预览方框: {all1}");
    }
}

#[test]
fn docker_ui_8_remote_file_preview_uses_logical_title() {
    // DOCKER-UI-8：远端文件最终预览标题用逻辑路径（非临时副本路径）；
    // 文件副本与目录快照槽位互斥，清理接口同时清空两套槽位。
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    let (_tmp, mut state) = mock_remote_state();
    crate::app::exec::remote_enter(&mut state, "dev", std::path::Path::new("/")).unwrap();
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "readme.md")
        .unwrap();
    state.active_tab_mut().cursor = idx;
    state.active_tab_mut().view_mode = true;
    let full = std::path::PathBuf::from("/readme.md");
    let key = crate::tab::remote_preview_key("dev", &full);
    // 先放一个目录快照，再记录文件副本结果 → 目录快照被清除。
    let _ = state
        .active_tab_mut()
        .record_remote_dir_preview_result(key.clone(), Ok((Vec::new(), false)));
    assert!(state.active_tab().remote_dir_preview.is_some());
    let copy = crate::app::exec::remote_download_copy(&mut state, "dev", &full).unwrap();
    let msg = state
        .active_tab_mut()
        .record_preview_copy_result(key.clone(), Ok(copy.clone()));
    assert!(msg.is_none());
    assert!(
        state.active_tab().remote_dir_preview.is_none(),
        "记录文件副本结果应清除旧目录快照"
    );
    state.active_tab_mut().activate_viewer();
    let area = ratatui::layout::Rect::new(0, 0, 80, 12);
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 12)).unwrap();
    terminal
        .draw(|f| crate::app::preview::render_view_content(f, &state, area))
        .unwrap();
    let b = terminal.backend().buffer().clone();
    let row0 = remote_preview_row_text(&b, 0, 80);
    assert!(row0.contains("dev:/readme.md"), "逻辑标题: {row0}");
    assert!(!row0.contains("rvifm-open-"), "不显示临时副本名: {row0}");
    assert!(
        !row0.contains(
            copy.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .as_ref()
        ),
        "不显示临时副本文件名: {row0}"
    );
    // 清理槽位：文件副本与目录快照一并清空。
    let _ = state
        .active_tab_mut()
        .record_remote_dir_preview_result(key, Ok((Vec::new(), false)));
    state.active_tab_mut().clear_preview_slots();
    let tab = state.active_tab();
    assert!(tab.archive_preview_key.is_none());
    assert!(tab.archive_preview_tmp.is_none());
    assert!(tab.archive_preview_pending.is_none());
    assert!(tab.archive_preview_failed.is_none());
    assert!(tab.remote_dir_preview.is_none());
}

fn docker_ui_9_file_item(name: &str, is_dir: bool) -> crate::tab::FileItem {
    let full = std::path::PathBuf::from(format!("/{name}"));
    crate::tab::FileItem {
        icon: crate::icons::icon_for(&full, crate::icons::IconTheme::Dark),
        name: name.to_owned(),
        is_dir,
        is_link: false,
        is_exec: false,
        size: if is_dir { 0 } else { 13 },
        perm: String::new(),
        mtime: 0,
    }
}

#[test]
fn docker_ui_9_remote_preview_worker_is_async_and_dedups() {
    // DOCKER-UI-9：远端目录/文件预览防抖到期后由后台线程读取，派发立即返回
    // 不阻塞 UI；同一 key 在途不重复派发；结果回传后按 key 应用并登记临时副本。
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Condvar, Mutex};
    use std::time::Duration;

    struct GatedRemote {
        entries: Vec<crate::remote::RemoteEntry>,
        list_calls: AtomicUsize,
        finished: Arc<AtomicBool>,
        gate: Arc<(Mutex<bool>, Condvar)>,
    }
    impl crate::remote::RemoteFs for GatedRemote {
        fn list(
            &self,
            _path: &std::path::Path,
        ) -> Result<Vec<crate::remote::RemoteEntry>, crate::remote::RemoteError> {
            self.list_calls.fetch_add(1, Ordering::SeqCst);
            let (lock, cv) = &*self.gate;
            let mut released = lock.lock().unwrap();
            let deadline = std::time::Instant::now() + Duration::from_secs(2);
            while !*released {
                let now = std::time::Instant::now();
                if now >= deadline {
                    break;
                }
                let (g, _) = cv.wait_timeout(released, deadline - now).unwrap();
                released = g;
            }
            self.finished.store(true, Ordering::SeqCst);
            Ok(self.entries.clone())
        }
        fn read(&self, _path: &std::path::Path) -> Result<Vec<u8>, crate::remote::RemoteError> {
            Ok(b"preview-bytes".to_vec())
        }
        fn metadata(
            &self,
            path: &std::path::Path,
        ) -> Result<crate::remote::RemoteMeta, crate::remote::RemoteError> {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            Ok(crate::remote::RemoteMeta {
                size: if name == "readme.md" { 13 } else { 0 },
                mtime: 0,
                is_dir: name == "docs",
            })
        }
    }

    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    let finished = Arc::new(AtomicBool::new(false));
    let backend = Arc::new(GatedRemote {
        entries: vec![
            crate::remote::RemoteEntry {
                name: "docs".to_owned(),
                is_dir: true,
                size: 0,
                mtime: 0,
            },
            crate::remote::RemoteEntry {
                name: "readme.md".to_owned(),
                is_dir: false,
                size: 13,
                mtime: 0,
            },
        ],
        list_calls: AtomicUsize::new(0),
        finished: finished.clone(),
        gate: gate.clone(),
    });
    state
        .remote_sessions
        .insert("g".to_owned(), backend.clone());
    {
        let tab = state.active_tab_mut();
        tab.location = Location::Remote {
            remote: "g".to_owned(),
            path: PathBuf::from("/"),
        };
        tab.entries = vec![
            docker_ui_9_file_item("docs", true),
            docker_ui_9_file_item("readme.md", false),
        ];
        tab.cursor = 0;
        tab.view_mode = true;
        tab.preview_focus = false;
    }
    state.config.ui.preview_debounce_ms = 0;

    let started = std::time::Instant::now();
    assert!(
        crate::app::schedule_remote_preview(&mut state).is_none(),
        "首次只登记防抖"
    );
    assert!(
        crate::app::schedule_remote_preview(&mut state).is_none(),
        "到期派发立即返回"
    );
    assert!(
        started.elapsed() < Duration::from_millis(500),
        "派发不应阻塞等待远端: {:?}",
        started.elapsed()
    );
    assert!(
        !finished.load(Ordering::SeqCst),
        "后台仍阻塞在远端时 UI 线程已返回"
    );
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while backend.list_calls.load(Ordering::SeqCst) == 0 && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(backend.list_calls.load(Ordering::SeqCst), 1);
    // 在途期间重复调度不重复派发后台任务。
    assert!(crate::app::schedule_remote_preview(&mut state).is_none());
    assert_eq!(backend.list_calls.load(Ordering::SeqCst), 1);
    // 放行后台目录读取并等待结果应用到当前 key。
    {
        let (lock, cv) = &*gate;
        *lock.lock().unwrap() = true;
        cv.notify_all();
    }
    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    loop {
        let _ = state.drain_remote_preview_results();
        if state
            .active_tab()
            .remote_dir_preview
            .as_ref()
            .is_some_and(|d| d.key == "g:/docs")
        {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "后台目录结果未到达");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(finished.load(Ordering::SeqCst));
    assert_eq!(backend.list_calls.load(Ordering::SeqCst), 1);
    assert_eq!(
        state.active_tab().archive_preview_key.as_deref(),
        Some("g:/docs")
    );

    // 切到文件条目：同样后台读取临时副本，完成后匹配当前 key 并登记清理。
    state.active_tab_mut().cursor = 1;
    assert!(crate::app::schedule_remote_preview(&mut state).is_none());
    assert!(crate::app::schedule_remote_preview(&mut state).is_none());
    let file_key = crate::tab::remote_preview_key("g", std::path::Path::new("/readme.md"));
    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    loop {
        let _ = state.drain_remote_preview_results();
        if state.active_tab().archive_preview_key.as_deref() == Some(file_key.as_str())
            && state.active_tab().archive_preview_tmp.is_some()
        {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "后台文件结果未到达");
        std::thread::sleep(Duration::from_millis(5));
    }
    let copy = state
        .active_tab()
        .archive_preview_tmp
        .clone()
        .expect("临时副本已记录");
    assert_eq!(fs::read(&copy).unwrap(), b"preview-bytes");
    assert_eq!(state.active_tab().preview_target(), Some(copy.clone()));
    assert!(state.active_tab().remote_dir_preview.is_none());
    assert!(state.temp_opens.contains(&copy));
    crate::app::exec::cleanup_temp_opens(&mut state);
    assert!(!copy.exists(), "退出清理删除临时副本");
}

#[test]
fn docker_ui_9_stale_results_are_discarded_and_cleaned() {
    // DOCKER-UI-9：后台结果仅在请求 tab 当前焦点 key 一致时应用；过期文件
    // 结果丢弃并删除临时副本；失败按 key 锁存。
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let (tmp, mut state) = mock_remote_state();
    crate::app::exec::remote_enter(&mut state, "dev", std::path::Path::new("/")).unwrap();
    let readme_idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "readme.md")
        .unwrap();
    let docs_idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "docs")
        .unwrap();
    state.active_tab_mut().cursor = readme_idx;
    state.active_tab_mut().view_mode = true;

    let stale = tmp.path().join("stale-copy.txt");
    fs::write(&stale, "stale\n").unwrap();
    state
        .remote_preview_tx
        .send(crate::state::RemotePreviewResult {
            tab_idx: 0,
            remote: "dev".to_owned(),
            key: "dev:/docs".to_owned(),
            kind: crate::state::RemotePreviewKind::File,
            result: Ok(crate::state::RemotePreviewPayload::File(stale.clone())),
            reconnected: None,
        })
        .unwrap();
    let (changed, msg) = state.drain_remote_preview_results();
    assert!(!changed, "过期结果不置 dirty");
    assert!(msg.is_none());
    assert!(
        state.active_tab().preview_target().is_none(),
        "过期结果不得写入预览目标"
    );
    assert!(state.active_tab().archive_preview_tmp.is_none());
    assert!(!stale.exists(), "过期临时副本应立即删除");
    assert!(state.temp_opens.iter().all(|p| p != &stale));

    // 当前 key 匹配的结果正常应用。
    let good = tmp.path().join("good-copy.txt");
    fs::write(&good, "good\n").unwrap();
    let key = crate::tab::remote_preview_key("dev", std::path::Path::new("/readme.md"));
    state
        .remote_preview_tx
        .send(crate::state::RemotePreviewResult {
            tab_idx: 0,
            remote: "dev".to_owned(),
            key: key.clone(),
            kind: crate::state::RemotePreviewKind::File,
            result: Ok(crate::state::RemotePreviewPayload::File(good.clone())),
            reconnected: None,
        })
        .unwrap();
    let (changed, msg) = state.drain_remote_preview_results();
    assert!(changed);
    assert!(msg.is_none());
    assert_eq!(state.active_tab().preview_target(), Some(good.clone()));
    assert!(state.temp_opens.contains(&good));

    // 失败按 key 锁存（同 key 不再重复请求）。
    state.active_tab_mut().cursor = docs_idx;
    let docs_key = crate::tab::remote_preview_key("dev", std::path::Path::new("/docs"));
    state
        .remote_preview_tx
        .send(crate::state::RemotePreviewResult {
            tab_idx: 0,
            remote: "dev".to_owned(),
            key: docs_key.clone(),
            kind: crate::state::RemotePreviewKind::Directory,
            result: Err("boom".to_owned()),
            reconnected: None,
        })
        .unwrap();
    let (changed, msg) = state.drain_remote_preview_results();
    assert!(changed);
    assert!(msg.unwrap_or_default().contains("boom"));
    assert_eq!(
        state.active_tab().archive_preview_failed.as_deref(),
        Some(docs_key.as_str())
    );
    assert!(!state.active_tab().preview_copy_stale(&docs_key));
    assert!(state.active_tab().remote_dir_preview.is_none());
    crate::app::exec::cleanup_temp_opens(&mut state);
}

#[test]
fn docker_ui_9_preview_only_renders_current_key() {
    // DOCKER-UI-9：旧目录快照/旧文件副本/旧 viewer 在光标移动后不得继续渲染，
    // 必须显示当前条目逻辑标题占位，结果就绪后切换当前条目内容。
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    let (tmp, mut state) = mock_remote_state();
    crate::app::exec::remote_enter(&mut state, "dev", std::path::Path::new("/")).unwrap();
    let docs_idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "docs")
        .unwrap();
    let readme_idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "readme.md")
        .unwrap();
    {
        let tab = state.active_tab_mut();
        tab.cursor = docs_idx;
        tab.view_mode = true;
        tab.preview_focus = false;
    }
    let stale_entries = vec![docker_ui_9_file_item("STALE-DIR-ENTRY", false)];
    let msg = state
        .active_tab_mut()
        .record_remote_dir_preview_result("dev:/docs".to_owned(), Ok((stale_entries, false)));
    assert!(msg.is_none());
    let area = ratatui::layout::Rect::new(0, 0, 80, 12);
    let render_all = |state: &AppState| {
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 12)).unwrap();
        terminal
            .draw(|f| crate::app::preview::render_view_content(f, state, area))
            .unwrap();
        let b = terminal.backend().buffer().clone();
        let all: String = (0..12u16)
            .map(|y| remote_preview_row_text(&b, y, 80))
            .collect::<Vec<_>>()
            .join("\n");
        (remote_preview_row_text(&b, 0, 80), all)
    };
    let (row0, all0) = render_all(&state);
    assert!(row0.contains("dev:/docs"));
    assert!(all0.contains("STALE-DIR-ENTRY"), "匹配 key 的快照正常显示");

    // 移到文件条目（尚无新结果）：旧目录快照与旧 viewer 均不得显示。
    let old_file = tmp.path().join("old-viewer.txt");
    fs::write(&old_file, "OLD-VIEWER-CONTENT\n").unwrap();
    {
        let tab = state.active_tab_mut();
        tab.cursor = readme_idx;
        tab.viewer = Some(crate::tab::ViewerState {
            scroll: 0,
            line_count: 1,
            total_lines: 1,
            query: None,
            match_line: 0,
            hex: false,
            page: 0,
            path: Some(old_file),
            g_pending: None,
            z_pending: false,
            zoom: false,
            visual: None,
            y_pending: false,
        });
    }
    assert!(state.active_tab().preview_target().is_none());
    let (row0, all1) = render_all(&state);
    assert!(row0.contains("dev:/readme.md"), "占位标题当前条目: {row0}");
    let compact: String = all1.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(
        compact.contains("Size") && compact.contains("MIME") && !all1.contains("预览准备中"),
        "文件等待期应显示同源元数据面板: {all1}"
    );
    assert!(
        !all1.contains("STALE-DIR-ENTRY"),
        "旧目录快照不得残留: {all1}"
    );
    assert!(!all1.contains("OLD-VIEWER"), "旧 viewer 不得残留: {all1}");
    assert!(!row0.contains("dev:/docs"));

    // 当前文件结果就绪：显示当前内容与标题。
    let ok_copy = tmp.path().join("readme-copy.txt");
    fs::write(&ok_copy, "CURRENT-README-CONTENT\n").unwrap();
    let key = crate::tab::remote_preview_key("dev", std::path::Path::new("/readme.md"));
    let msg = state
        .active_tab_mut()
        .record_preview_copy_result(key, Ok(ok_copy));
    assert!(msg.is_none());
    state.active_tab_mut().activate_viewer();
    let (row0, all2) = render_all(&state);
    assert!(row0.contains("dev:/readme.md"));
    assert!(all2.contains("CURRENT-README-CONTENT"));
    assert!(!all2.contains("预览准备中"));

    // 再回目录条目：旧文件副本不得渲染，回到当前目录占位。
    state.active_tab_mut().cursor = docs_idx;
    assert!(state.active_tab().preview_target().is_none());
    let (row0, all3) = render_all(&state);
    assert!(row0.contains("dev:/docs"));
    // 目录等待期在预览方框内显示 §7 加载提示，不再显示「预览准备中…」。
    let compact3: String = all3.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(compact3.contains("加载中"), "目录等待期加载提示: {all3}");
    assert!(all3.contains('┌'), "目录等待态同样有预览方框: {all3}");
    assert!(!compact3.contains("预览准备中"));
    assert!(!all3.contains("CURRENT-README-CONTENT"));
}

#[test]
fn docker_ui_9_rapid_scroll_final_preview_matches_highlight() {
    // DOCKER-UI-9：快速切换目录→文件后，最终高亮条目与对侧预览一致；
    // 过期目录结果到达后不得覆盖/残留。
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    let (_tmp, mut state) = mock_remote_state();
    crate::app::exec::remote_enter(&mut state, "dev", std::path::Path::new("/")).unwrap();
    let docs_idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "docs")
        .unwrap();
    let readme_idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "readme.md")
        .unwrap();
    state.active_tab_mut().cursor = docs_idx;
    state.active_tab_mut().view_mode = true;
    state.config.ui.preview_debounce_ms = 0;
    state.config.preview.markdown_render = false;
    // 派发 docs 目录读取后立即切到 readme 文件（模拟快速 j/k）。
    assert!(crate::app::schedule_remote_preview(&mut state).is_none());
    assert!(crate::app::schedule_remote_preview(&mut state).is_none());
    state.active_tab_mut().cursor = readme_idx;
    assert!(crate::app::schedule_remote_preview(&mut state).is_none());
    assert!(crate::app::schedule_remote_preview(&mut state).is_none());
    let key = crate::tab::remote_preview_key("dev", std::path::Path::new("/readme.md"));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    loop {
        let _ = state.drain_remote_preview_results();
        if state.active_tab().archive_preview_key.as_deref() == Some(key.as_str())
            && state.active_tab().archive_preview_tmp.is_some()
        {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "最终文件结果未到达");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    // 等待并收割可能晚到的过期目录结果。
    std::thread::sleep(std::time::Duration::from_millis(80));
    let _ = state.drain_remote_preview_results();
    assert_eq!(
        state.active_tab().archive_preview_key.as_deref(),
        Some(key.as_str()),
        "高亮条目 key 与预览 key 一致"
    );
    assert!(state.active_tab().remote_dir_preview.is_none());
    let area = ratatui::layout::Rect::new(0, 0, 80, 12);
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 12)).unwrap();
    terminal
        .draw(|f| crate::app::preview::render_view_content(f, &state, area))
        .unwrap();
    let b = terminal.backend().buffer().clone();
    let row0 = remote_preview_row_text(&b, 0, 80);
    let all: String = (0..12u16)
        .map(|y| remote_preview_row_text(&b, y, 80))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(row0.contains("dev:/readme.md"));
    assert!(all.contains("mock content"), "显示当前文件内容: {all}");
    assert!(!all.contains("dev:/docs/"), "不残留旧目录列表: {all}");
    assert!(!all.contains("docs/"), "不残留旧目录条目: {all}");
    crate::app::exec::cleanup_temp_opens(&mut state);
}

#[test]
fn fix_long_line_perf_1_single_lowercase_and_wrap_chunks() {
    // 超大单行（200KB）多匹配：单次 lowercasing 扫描，不再每匹配重扫剩余整行。
    let line = "abcd needle ".repeat(16_000);
    let ranges = crate::tab::line_match_ranges(&line, "needle");
    assert_eq!(ranges.len(), 16_000, "所有出现次数都应命中");
    assert_eq!(&line[ranges[0].0..ranges[0].1], "needle");

    // 软换行：逻辑行不变，显示行按内容宽度切分并携带 (物理行, 段序号) 映射。
    let (disp, map) = crate::app::wrap_plain_lines(&["abcdefghij".to_owned(), "xy".to_owned()], 4);
    assert_eq!(disp, vec!["abcd", "efgh", "ij", "xy"]);
    assert_eq!(map, vec![(0, 0), (0, 1), (0, 2), (1, 0)]);
}

#[test]
fn fix_long_line_wrap_1_render_second_chunk_on_scroll() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("long.html");
    let long = format!("<script>var x = '{}';</script>", "A".repeat(260));
    fs::write(&path, &long).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().view_mode = true;
    state.active_tab_mut().preview_focus = true;
    state.active_tab_mut().viewer = Some(crate::tab::ViewerState::default());
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 24)).unwrap();
    terminal
        .draw(|f| {
            crate::app::preview::render_view_path(
                f,
                &state,
                &path,
                ratatui::layout::Rect::new(0, 0, 50, 20),
                None,
            )
        })
        .unwrap();

    // 默认 wrap_lines=true：应有多个显示行（含续行），滚动到第二显示行可见后半段。
    assert!(state.ensure_preview_wrap(&path, 42));
    let guard = state.preview_wrap.borrow();
    let (_, _, disp, _) = guard.as_ref().unwrap();
    assert!(
        disp.len() >= 6,
        "超长单行应软换行为多个显示行: {}",
        disp.len()
    );
    assert!(
        state
            .preview_focus_lines()
            .is_some_and(|l| l.len() == disp.len())
    );
    drop(guard);

    state.active_tab_mut().viewer.as_mut().unwrap().scroll = 2;
    terminal
        .draw(|f| {
            crate::app::preview::render_view_path(
                f,
                &state,
                &path,
                ratatui::layout::Rect::new(0, 0, 50, 20),
                None,
            )
        })
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut screen = String::new();
    for y in 0..20u16 {
        for x in 0..50u16 {
            screen.push_str(buf[(x, y)].symbol());
        }
    }
    assert!(screen.contains('A'), "滚动到续行应可见超长行右侧内容");
}

#[test]
fn fix_wrap_linecount_1_physical_status_and_display_scroll() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("long.html");
    let long = format!("<script>{}</script>\n<span>tail</span>", "A".repeat(300));
    fs::write(&path, &long).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().view_mode = true;
    state.active_tab_mut().preview_focus = true;
    state.active_tab_mut().viewer = Some(crate::tab::ViewerState {
        path: Some(path.clone()),
        line_count: 2,
        total_lines: 2,
        ..Default::default()
    });
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 24)).unwrap();
    terminal
        .draw(|f| {
            crate::app::preview::render_view_path(
                f,
                &state,
                &path,
                ratatui::layout::Rect::new(0, 0, 50, 20),
                None,
            )
        })
        .unwrap();
    state.sync_viewer_wrap_line_count();
    let v = state.active_tab().viewer.as_ref().unwrap();
    assert!(v.line_count > 2, "line_count 应同步为软换行显示行数");
    assert_eq!(
        state.wrap_status_counts(),
        Some((1, 2)),
        "状态栏按 vim 物理行口径"
    );
    let last_phys_row = state.wrap_phys_to_display_row(2).unwrap();
    assert!(last_phys_row > 0);
    state.active_tab_mut().viewer.as_mut().unwrap().scroll = last_phys_row;
    assert_eq!(
        state.wrap_status_counts(),
        Some((2, 2)),
        "滚到末物理行显示 2/2"
    );
}

#[test]
fn fix_grep_focus_1_preview_follows_focus_viewer() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("a.txt");
    fs::write(&path, "hello").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().view_mode = true;
    state.live_find = Some(crate::state::LiveFindState::new_grep_with(
        tmp.path().to_path_buf(),
        "hello".to_owned(),
        vec![crate::search::ResultItem {
            path: path.clone(),
            line: Some(1),
            text: "hello".to_owned(),
            size: 5,
        }],
        false,
    ));
    let area = ratatui::layout::Rect::new(0, 0, 80, 20);
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 20)).unwrap();
    let mut render_styles = |state: &AppState| -> Vec<ratatui::style::Style> {
        terminal
            .draw(|f| crate::app::preview::render_view_path(f, state, &path, area, None))
            .unwrap();
        let buf = terminal.backend().buffer();
        (40..70u16).map(|x| buf[(x, 0)].style()).collect()
    };
    state.live_find_focus_viewer = false;
    let list_focus = render_styles(&state);
    state.live_find_focus_viewer = true;
    let preview_focus = render_styles(&state);
    assert_ne!(
        list_focus, preview_focus,
        "列表态与 Tab 进入预览态的标题/边框焦点样式应不同"
    );
}

#[test]
fn fix_syntax_warmup_1_html_js_state_after_scroll() {
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("state.html");
    let mut body = String::from("<!DOCTYPE html>\n<html>\n<script>\n");
    for i in 0..30 {
        body.push_str(&format!("const var_{i} = 'value_{i}';\n"));
    }
    body.push_str("</script>\n</html>\n");
    fs::write(&path, &body).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.config.preview.wrap_lines = false;
    state.active_tab_mut().view_mode = true;
    state.active_tab_mut().preview_focus = true;
    state.active_tab_mut().viewer = Some(crate::tab::ViewerState {
        path: Some(path.clone()),
        scroll: 10, // 视口首行 = 第 11 行，纯视口起点会丢失 HTML/JS 跨行状态
        line_count: 34,
        total_lines: 34,
        ..Default::default()
    });
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 15)).unwrap();
    terminal
        .draw(|f| {
            crate::app::preview::render_view_path(
                f,
                &state,
                &path,
                ratatui::layout::Rect::new(0, 0, 100, 15),
                None,
            )
        })
        .unwrap();
    let buf = terminal.backend().buffer();
    let colors: std::collections::HashSet<String> = (0..15u16)
        .flat_map(|y| (8..95u16).map(move |x| (x, y)))
        .filter(|(x, y)| buf[(*x, *y)].symbol() != " ")
        .map(|(x, y)| format!("{:?}", buf[(x, y)].style().fg))
        .collect();
    assert!(
        colors.len() >= 2 && !colors.contains("None"),
        "滚动到第 11 行后应恢复 HTML/JS 语法高亮（多 token 着色）: {colors:?}"
    );
}

#[test]
fn fix_syntax_warmup_2_huge_line_budget_and_cached_frames() {
    use crate::app::preview::syntax_warmup_lines;
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    let mut body = String::from("<!DOCTYPE html>\n<html>\n<script>\n");
    body.push_str(&"const x=1;".repeat(7000)); // ~70KB 压缩 JS 行
    body.push('\n');
    for i in 0..20 {
        body.push_str(&format!("const var_{i} = 'value_{i}';\n"));
    }
    body.push_str("</script>\n</html>\n");
    let lines: Vec<String> = body.lines().map(str::to_owned).collect();
    let warm = syntax_warmup_lines(&lines, 10);
    assert!(
        warm.iter().all(|l| l.chars().count() <= 4096),
        "单行预热须有上限"
    );
    let total: usize = warm.iter().map(|l| l.len()).sum();
    assert!(total <= 8192 + 4096, "预热总字符须有上限: {total}");

    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("big.html");
    fs::write(&path, &body).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.config.preview.wrap_lines = false;
    state.active_tab_mut().view_mode = true;
    state.active_tab_mut().preview_focus = true;
    state.active_tab_mut().viewer = Some(crate::tab::ViewerState {
        path: Some(path.clone()),
        scroll: 10,
        line_count: lines.len(),
        total_lines: lines.len(),
        ..Default::default()
    });
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 15)).unwrap();
    let rect = ratatui::layout::Rect::new(0, 0, 100, 15);
    for _ in 0..2 {
        terminal
            .draw(|f| crate::app::preview::render_view_path(f, &state, &path, rect, None))
            .unwrap();
    }
    let buf = terminal.backend().buffer();
    let colors: std::collections::HashSet<String> = (0..15u16)
        .flat_map(|y| (8..95u16).map(move |x| (x, y)))
        .filter(|(x, y)| buf[(*x, *y)].symbol() != " ")
        .map(|(x, y)| format!("{:?}", buf[(x, y)].style().fg))
        .collect();
    assert!(
        colors.len() >= 2 && !colors.contains("None"),
        "有界预热后仍应保留 HTML/JS 语法高亮: {colors:?}"
    );
}

#[test]
fn fix_syntax_state_cache_3_scroll_reuses_state_without_rewarm() {
    use crate::app::preview::{syntax_warmup_lines, syntax_warmup_state};
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    let mut body = String::from("<!DOCTYPE html>\n<html>\n<script>\n");
    body.push_str(&"const x=1;".repeat(7000));
    body.push('\n');
    for i in 0..20 {
        body.push_str(&format!("const var_{i} = 'value_{i}';\n"));
    }
    body.push_str("</script>\n</html>\n");
    let lines: Vec<String> = body.lines().map(str::to_owned).collect();
    let path = std::path::Path::new("/tmp/state-cache.html");
    let first = syntax_warmup_state(path, &lines, 10);
    assert!(!first.lines.is_empty(), "首次预热需提供有限行");
    assert!(first.state.is_some(), "首次预热需缓存解析状态");
    // 同一 69KB 长行内滚动：直接从缓存状态增量推进，不再喂入整段长行。
    let next = syntax_warmup_state(path, &lines, 11);
    assert!(next.lines.is_empty(), "增量命中后不应重复预热行");
    assert!(next.state.is_some());
    assert_eq!(syntax_warmup_lines(&lines, 10).len(), first.lines.len());
}

#[test]
fn toml_hl_1_view_preview_renders_syntax_colors() {
    // TOML-HL-1：`.toml` 文本预览走内嵌 TOML 语法高亮，键/值/注释着色可见。
    let tmp = TempDir::new().unwrap();
    fs::write(
        tmp.path().join("config.toml"),
        "# rvifm config\n[ui]\nlanguage = \"en-US\"\nenabled = true\n",
    )
    .unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().view_mode = true;
    let backend = ratatui::backend::TestBackend::new(100, 20);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render(frame, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let row_of = |needle: &str| -> Option<u16> {
        (1..19).find(|&y| {
            let line: String = (41..100).map(|x| buf[(x, y)].symbol()).collect();
            line.contains(needle)
        })
    };
    let row = row_of("language = \"en-US\"").expect("TOML 预览应显示键行");
    let key_color = (41..100)
        .find(|&x| buf[(x, row)].symbol() == "l")
        .map(|x| buf[(x, row)].fg)
        .expect("应找到键 language 首字符");
    let val_color = (41..100)
        .find(|&x| buf[(x, row)].symbol() == "e" && buf[(x + 1, row)].symbol() == "n")
        .map(|x| buf[(x, row)].fg)
        .expect("应找到值 en-US 首字符");
    assert_ne!(key_color, val_color, "键名与字符串值应不同色");
    let comment_row = row_of("# rvifm config").expect("TOML 预览应显示注释行");
    let comment_color = (41..100)
        .find(|&x| buf[(x, comment_row)].symbol() == "#")
        .map(|x| buf[(x, comment_row)].fg)
        .expect("应找到注释 #");
    assert_ne!(comment_color, key_color, "注释与键名应不同色");
    assert_ne!(comment_color, val_color, "注释与字符串值应不同色");
}
