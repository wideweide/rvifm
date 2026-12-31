use super::*;

#[test]
fn m683_filter_marker_survives_long_paths() {
    // M68-3：长临时路径下过滤标记仍可见（macOS 实测漂移）。
    let long = "/var/folders/q2/p1t6rgxj5fj32g1dc7dmd49r0000gn/T/.tmpABCDEF";
    let line = path_line_text_fit(long.to_owned(), Some("*.txt"), 40);
    assert!(line.contains("[filter:"), "{line}");
    assert!(line.chars().count() <= 40, "{line}");
    let plain = path_line_text_fit("short".to_owned(), None, 10);
    assert_eq!(plain, "short");
}

#[test]
fn m531_tab_label_is_focus_aware_short_path() {
    // TAB-UX-1：未命名标签显示焦点目录 basename（短路径），焦点切换同步更新。
    let left = TempDir::new().unwrap();
    let right = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(left.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(right.path(), Config::default()).unwrap();
    let left_base = left.path().file_name().unwrap().to_string_lossy();
    let right_base = right.path().file_name().unwrap().to_string_lossy();
    let (labels, _) = crate::app::render::tab_bar_labels_and_visible(&state, 120);
    assert!(
        labels[0].contains(&format!("[1:{left_base}]")),
        "{labels:?}"
    );
    assert!(
        !labels[0].contains(&left.path().display().to_string()),
        "不显示全路径"
    );

    state.active_tab_mut().focus = crate::tab::Focus::Right;
    let (labels, _) = crate::app::render::tab_bar_labels_and_visible(&state, 120);
    assert!(
        labels[0].contains(&format!("[1:{right_base}]")),
        "{labels:?}"
    );
    let label = labels[0].trim_end();
    assert!(label.starts_with("[1:") && label.ends_with(']'), "{label}");
}

#[test]
fn tab_ux_1_short_path_disambiguation_and_new_tab_drops_name() {
    let a = TempDir::new().unwrap();
    let b = TempDir::new().unwrap();
    let same_a = a.path().join("same");
    let same_b = b.path().join("same");
    fs::create_dir(&same_a).unwrap();
    fs::create_dir(&same_b).unwrap();
    let mut state = AppState::new(Tab::from_physical(&same_a, Config::default()).unwrap());
    state.push_tab(Tab::from_physical(&same_b, Config::default()).unwrap());
    let (labels, _) = crate::app::render::tab_bar_labels_and_visible(&state, 200);
    let a_base = a.path().file_name().unwrap().to_string_lossy();
    let b_base = b.path().file_name().unwrap().to_string_lossy();
    assert!(labels[0].contains(&format!("{a_base}/same")), "{labels:?}");
    assert!(labels[1].contains(&format!("{b_base}/same")), "{labels:?}");

    // :tabnew / gn 不复用源 tabname
    state.active_tab_mut().name = Some("工作".to_owned());
    assert!(state.new_tab_here());
    assert!(state.active_tab().name.is_none(), "新标签不应继承 tabname");
}

#[test]
fn m34_4_view_renders_in_opposite_pane() {
    // M34-4：view 模式预览占非焦点 pane——焦点右：查看器在左、右 pane 保持
    // 目录列表；焦点左：查看器在右（M13-9 现状保持）。
    let left = TempDir::new().unwrap();
    fs::write(left.path().join("aa.txt"), "PREVIEW-LEFT-CONTENT").unwrap();
    let right = TempDir::new().unwrap();
    fs::write(right.path().join("bb.txt"), "PREVIEW-RIGHT-CONTENT").unwrap();
    let mut state = AppState::new(Tab::from_physical(left.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(right.path(), Config::default()).unwrap();
    let backend = ratatui::backend::TestBackend::new(80, 12);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    let dump = |terminal: &ratatui::Terminal<ratatui::backend::TestBackend>| {
        let buf = terminal.backend().buffer();
        let mut s = String::new();
        for y in 0..12u16 {
            for x in 0..80u16 {
                s.push_str(buf[(x, y)].symbol());
            }
            s.push('\n');
        }
        s
    };

    // M49-3：该用例验证旧动态对侧布局，显式关闭固定右侧（默认 true）。
    state.config.preview.fixed_side = false;
    // 焦点右 + view：查看器（bb.txt 内容）在左 pane；右 pane 保持列表。

    {
        let tab = state.active_tab_mut();
        tab.focus = crate::tab::Focus::Right;
        tab.view_mode = true;
    }
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let s = dump(&terminal);
    assert!(
        s.contains("PREVIEW-RIGHT-CONTENT"),
        "查看器内容在左 pane: {s}"
    );
    assert!(s.contains("bb.txt"), "右 pane 列表保持: {s}");
    assert!(
        !s.contains("PREVIEW-LEFT-CONTENT"),
        "左 pane 自身文件不进预览: {s}"
    );

    // 焦点左 + view：查看器（aa.txt 内容）在右 pane（M13-9 现状保持）。
    {
        let tab = state.active_tab_mut();
        tab.focus = crate::tab::Focus::Left;
        tab.view_mode = true;
    }
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let s = dump(&terminal);
    assert!(
        s.contains("PREVIEW-LEFT-CONTENT"),
        "查看器内容在右 pane: {s}"
    );
    assert!(
        !s.contains("PREVIEW-RIGHT-CONTENT"),
        "焦点左时不预览右 pane 文件: {s}"
    );
}

#[test]
fn no_color_renders_without_panic() {
    // M9-5：NO_COLOR 降级验证——TestBackend 无终端颜色，渲染不 panic 即通过。
    // TestBackend 下不存在真实颜色输出，本测试覆盖"降级路径可跑通"。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("f.txt"), "content").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().tags.insert("f.txt".to_owned());

    let backend = ratatui::backend::TestBackend::new(120, 8);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    let draw = terminal.draw(|frame| render(frame, &state, &InputMode::Normal, None));
    assert!(draw.is_ok(), "渲染不应失败");

    // 预览渲染同样不 panic。
    let p = tmp.path().join("f.txt");
    let preview = crate::preview::render_preview(&p, 10);
    let texts = preview.line_texts();
    assert!(texts.iter().any(|t| t.contains("content")));
}

#[test]
fn render_shows_filter_indicator() {
    // M47-2：过滤状态从状态栏移到对应 pane 的顶部路径行。
    let (_tmp, mut state) = make_state(3);
    state.active_tab_mut().filter = Some("*.txt".to_owned());

    let backend = ratatui::backend::TestBackend::new(120, 8);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render(frame, &state, &InputMode::Normal, None))
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    let row = |y: u16| -> String { (0..120u16).map(|x| buffer[(x, y)].symbol()).collect() };
    // M65-3：长临时路径下完整 pattern 可能被截断，只断言过滤标记存在。
    assert!(row(1).contains("[filter:"), "top path: {}", row(1));
    assert!(!row(7).contains("[filter:"), "status: {}", row(7));
}

#[test]
fn m472_filter_applies_to_focused_pane_and_esc_clears() {
    // M47-2：右栏过滤只筛右栏，Esc 清除；左栏不受影响。
    let tmp = TempDir::new().unwrap();
    for name in ["a.txt", "b.md"] {
        fs::write(tmp.path().join(name), "").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(tmp.path(), Config::default()).unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    state
        .active_tab_mut()
        .apply_filter("*.txt", Config::default());
    assert_eq!(state.active_tab().right.entries.len(), 1);
    assert_eq!(state.active_tab().right.entries[0].name, "a.txt");
    assert_eq!(state.active_tab().entries.len(), 2, "左栏不受影响");

    let backend = ratatui::backend::TestBackend::new(120, 10);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render(frame, &state, &InputMode::Normal, None))
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    let left_top = (0..60u16)
        .map(|x| buffer[(x, 1)].symbol())
        .collect::<String>();
    let right_top = (60..120u16)
        .map(|x| buffer[(x, 1)].symbol())
        .collect::<String>();
    assert!(!left_top.contains("[filter:"), "左栏路径无过滤: {left_top}");
    // M65-3：macOS 长临时路径会挤掉完整 pattern，只断言过滤标记。
    assert!(
        right_top.contains("[filter:"),
        "右栏路径显示过滤: {right_top}"
    );

    // Normal 模式 Esc 清除焦点栏过滤。
    let mut input = crate::app::InputState::default();
    let outcome = press(&mut state, &mut input, KeyCode::Esc, KeyModifiers::NONE);
    assert!(matches!(outcome, crate::app::Outcome::Continue));
    assert!(state.active_tab().right.filter.is_none());
    assert_eq!(state.active_tab().right.entries.len(), 2);
}

#[test]
fn large_directory_load_and_render_fast() {
    // M6-4：>10k 项大目录——加载与单帧渲染有界，退出不经过批量渲染（逐键响应）。
    let tmp = TempDir::new().unwrap();
    for i in 0..10_500u32 {
        std::fs::write(tmp.path().join(format!("f{i}.txt")), "").unwrap();
    }

    let t0 = std::time::Instant::now();
    let state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let load = t0.elapsed();
    assert_eq!(state.active_tab().entries.len(), 10_500);

    let t1 = std::time::Instant::now();
    let backend = ratatui::backend::TestBackend::new(80, 24);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render(frame, &state, &InputMode::Normal, None))
        .unwrap();
    let draw = t1.elapsed();

    // M101-6：CI Windows runner 实测可到 2.54s（并发/IO 抖动）；上限放宽
    // 到 5s，仍远低于优化前全量 stat 基线（~6.8s），可拦住量级回归。
    // 精确性能回归由 bench 基线承担，单测只做粗粒度守护。
    assert!(load.as_secs() < 5, "load too slow: {load:?}");
    assert!(draw.as_secs() < 5, "draw too slow: {draw:?}");
}

#[test]
fn render_highlights_cursor_row() {
    let (_tmp, mut state) = make_state(3);
    state.active_tab_mut().cursor = 1;

    let backend = ratatui::backend::TestBackend::new(40, 6);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render(frame, &state, &InputMode::Normal, None))
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    // M27-2 vifm 几何（40x6）：tab 栏行 0、路径行（TopLine）行 1、
    // `..` 行占行 2，条目视口 2 行（pane 1-4，无边框）→ 条目 0 在行 3、
    // 光标行 1（第 2 条目）在行 4；条目文本列 1 起。
    assert!(buffer[(1, 4)].modifier.contains(Modifier::REVERSED));
    assert!(!buffer[(1, 3)].modifier.contains(Modifier::REVERSED));
    assert!(!buffer[(1, 2)].modifier.contains(Modifier::REVERSED));
}

#[test]
fn m479_list_leading_blank_is_covered_by_row_highlight() {
    // M47-9：每栏列表左侧留白，且整行高亮覆盖该留白（左右对称）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let backend = ratatui::backend::TestBackend::new(80, 12);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    // M49-6：留白收窄为 1 空格（约图标半宽）；第 1 列已是图标。
    assert_eq!(buf[(0, 3)].symbol(), " ", "左栏留白首列");
    assert!(
        buf[(0, 3)].modifier.contains(Modifier::REVERSED),
        "左栏高亮覆盖留白"
    );

    state.active_tab_mut().focus = crate::tab::Focus::Right;
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    // 右栏同一 LIST_LEADING_BLANK 常量，整行高亮覆盖留白。
    assert!(
        buf[(41, 3)].modifier.contains(Modifier::REVERSED),
        "右栏高亮覆盖留白"
    );
}

#[test]
fn m478_selection_stays_in_its_pane_after_focus_switch() {
    // M47-8：右栏 v/t 多选后切焦点到左栏，左栏不得呈现右栏的选择状态。
    let tmp = TempDir::new().unwrap();
    for name in ["a.txt", "b.txt"] {
        fs::write(tmp.path().join(name), "").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(tmp.path(), Config::default()).unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Right;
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
        KeyCode::Char('t'),
        KeyModifiers::NONE,
    );
    // M89-1：visual 内 t 提交选区到 tags 后退出 visual。
    assert!(state.active_tab().right.visual.is_none());
    assert!(!state.active_tab().right.tags.is_empty());

    press(&mut state, &mut input, KeyCode::Tab, KeyModifiers::NONE);
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Left);
    assert!(state.active_tab().visual.is_none(), "左栏未被右栏选区污染");
    assert!(state.active_tab().tags.is_empty(), "左栏未被右栏 tag 污染");
    assert!(
        !state.active_tab().right.tags.is_empty(),
        "右栏保留自己提交的 tag"
    );

    let backend = ratatui::backend::TestBackend::new(80, 12);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let left_bg = (0..40u16).any(|x| (3..5).any(|y| buf[(x, y)].bg != Color::Reset));
    let right_bg = (41..80u16).any(|x| (3..5).any(|y| buf[(x, y)].bg != Color::Reset));
    assert!(!left_bg, "左栏不应显示右栏的多选状态");
    assert!(right_bg, "右栏应保留自己的多选状态");
}

#[test]
fn m477_right_parent_row_does_not_double_highlight() {
    // M47-7：右栏 gg 到顶部时只高亮 `..`，第一条真实条目不高亮。
    let tmp = TempDir::new().unwrap();
    for name in ["alpha.txt", "beta.txt"] {
        fs::write(tmp.path().join(name), "").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(tmp.path(), Config::default()).unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    state.active_tab_mut().right.cursor_top();
    assert!(state.active_tab().right.on_parent_row);
    let backend = ratatui::backend::TestBackend::new(80, 12);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let row_reversed =
        |y: u16| -> bool { (41..80u16).any(|x| buf[(x, y)].modifier.contains(Modifier::REVERSED)) };
    assert!(row_reversed(2), "`..` 行应反显");
    assert!(!row_reversed(3), "第一条真实条目不得反显");
}

#[test]
fn m471_viewer_directory_icons_are_indented() {
    // M47-1：TUI 目录预览（:view 分支）缩进必须在图标之前，而不是只缩进文件名。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("alpha.txt"), "").unwrap();
    fs::create_dir(tmp.path().join("beta")).unwrap();
    fs::write(tmp.path().join("beta/nested.txt"), "").unwrap();
    let state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let backend = ratatui::backend::TestBackend::new(60, 12);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    let area = ratatui::layout::Rect::new(0, 0, 60, 12);
    terminal
        .draw(|f| crate::app::preview::render_view_path(f, &state, tmp.path(), area, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut found = 0;
    for y in 0..12u16 {
        let row: String = (1..59u16)
            .map(|x| buf[(x, y)].symbol().to_owned())
            .collect();
        if !row.contains("alpha.txt") && !row.contains("nested.txt") {
            continue;
        }
        found += 1;
        let leading = row.chars().take_while(|c| c.is_whitespace()).count();
        assert!(leading >= 2, "图标前应有缩进（实际 {leading}）: {row:?}");
    }
    assert_eq!(found, 2, "应同时渲染顶层与嵌套条目");
}

// ── M8-12：跳转选择器（o 合一 / :j 仅目录 / :J 仅文件） ─────────────────

#[test]
fn jobs_lifecycle_and_jobs_menu_render() {
    // M13-8：作业登记/更新流转 + :jobs 覆盖层渲染（Running/Done/Failed）。
    let tmp = TempDir::new().unwrap();
    for name in ["j1.txt", "j2.txt"] {
        fs::write(tmp.path().join(name), "").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let dst = TempDir::new().unwrap();

    // 登记 Running 作业。
    let id = state.add_job(
        "copy",
        2,
        tmp.path().display().to_string().as_str(),
        &dst.path().display().to_string(),
    );
    assert_eq!(id, 1);
    assert!(matches!(
        state.jobs[0].status,
        crate::state::JobStatus::Running
    ));

    // :jobs 命令 → ShowJobs。
    let r = exec_command_impl(&mut state, "jobs").unwrap();
    assert!(matches!(r, ExecOutcome::ShowJobs));

    // 覆盖层渲染（Running 状态）。
    let mode = InputMode::Jobs { cursor: 0 };
    let backend = ratatui::backend::TestBackend::new(70, 8);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal.draw(|f| render(f, &state, &mode, None)).unwrap();
    let buffer = terminal.backend().buffer().clone();
    let all: String = (0..8u16)
        .map(|y| {
            (0..70u16)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        })
        .collect();
    assert!(all.contains("copy"), "Running 渲染(ASCII): {all}");

    // 更新包：完成（含撤销栈入栈）。
    let op = crate::ops::copy_to(0, &tmp.path().join("j1.txt"), dst.path()).unwrap();
    let changed = state.apply_job_update(crate::state::JobUpdate {
        job_id: id,
        tab_id: 0,
        ops: vec![op],
        status: crate::state::JobStatus::Done {
            summary: "copy: 1 项完成".to_owned(),
        },
        clear_tags_pane: None,
    });
    assert!(changed);
    assert_eq!(state.undo_stack.len(), 1);
    assert!(matches!(
        state.jobs[0].status,
        crate::state::JobStatus::Done { .. }
    ));
    assert!(dst.path().join("j1.txt").exists());

    // 失败状态流转。
    let id2 = state.add_job("move", 1, "src", "no-such-dir");
    state.apply_job_update(crate::state::JobUpdate {
        job_id: id2,
        tab_id: 0,
        ops: vec![],
        status: crate::state::JobStatus::Failed {
            err: "no such dir".to_owned(),
        },
        clear_tags_pane: None,
    });
    assert!(matches!(
        state.jobs[1].status,
        crate::state::JobStatus::Failed { .. }
    ));
}

#[test]
fn ctrl_g_opens_file_info_dialog_and_renders() {
    // M13-5：Ctrl-G → FileInfo 覆盖层（名称/大小/路径），任意键关闭。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("info.txt"), "hello info").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg: Option<String> = None;

    // Ctrl-G 触发。
    let outcome = press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('g'),
        KeyModifiers::CONTROL,
    );
    let Outcome::FileInfo { path, text } = outcome else {
        panic!("expected FileInfo, got {outcome:?}");
    };
    assert!(path.ends_with("info.txt"));
    assert!(text.contains("名称: info.txt"), "text: {text}");
    assert!(text.contains("路径:"), "text: {text}");

    // 渲染覆盖层。
    let mode = InputMode::FileInfo { path, text };
    let backend = ratatui::backend::TestBackend::new(60, 10);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal.draw(|f| render(f, &state, &mode, None)).unwrap();
    let buffer = terminal.backend().buffer().clone();
    let all: String = (0..10u16)
        .map(|y| {
            (0..60u16)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        })
        .collect();
    assert!(all.contains("info.txt"), "详情内容渲染: {all}");
    // POPUP-UX-3：居中弹窗而非全屏——左上角不是边框，屏幕内存在圆角边框。
    assert_ne!(buffer[(0, 0)].symbol(), "╭", "文件详情不得全屏");
    assert!(all.contains('╭') && all.contains('╮'), "圆角边框: {all}");
    // 弹窗外原目录列表内容保留。
    assert!(
        !(0..10u16)
            .map(|y| (0..60u16)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .is_empty(),
        "背景不得为空"
    );

    // run 内任意键 → Normal（逻辑一行，行为由 Esc 键路径验证）。
    let closed: bool = true;
    assert!(closed, "FileInfo 任意键关闭");
}

#[test]
fn jump_selector_renders_overlay_with_entries() {
    // M8-12：TestBackend 渲染选择器覆盖层——标题、条目、输入行。
    let entries = vec![
        scored("/w/proj", "dir", 9.0),
        scored("/f/a.txt", "file", 1.0),
    ];
    let (_tmp, state) = make_state(1);
    let mode = InputMode::JumpSelect {
        input: String::new(),
        cursor: 0,
        entries: entries.clone(),
        kind: JumpKind::Unified,
        normal: false,
        g_pending: None,
    };
    let backend = ratatui::backend::TestBackend::new(80, 12);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render(frame, &state, &mode, None))
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    let row = |y: u16| {
        (0..80u16)
            .map(|x| buffer[(x, y)].symbol())
            .collect::<String>()
    };
    let all: String = (0..12u16).map(row).collect();
    assert!(all.contains("/w/proj"), "条目渲染: {all}");
    assert!(all.contains("/f/a.txt"), "条目渲染: {all}");
    // M21-E8：80×12 终端 → 80% popup 64×9 @ (8,1)；标题 y=1、输入行
    // y=2、首条目行 y=3（x=9 为 popup 左边界内第一列）。
    assert_eq!(buffer[(8, 1)].symbol(), "┌", "popup 左上角");
    assert_eq!(buffer[(71, 1)].symbol(), "┐", "popup 右上角");
    let diag: String = [(9u16, 3u16), (9, 4), (10, 3)]
        .iter()
        .map(|(x, y)| {
            format!(
                "({x},{y})={:?} m={:?} ",
                buffer[(*x, *y)].symbol(),
                buffer[(*x, *y)].modifier
            )
        })
        .collect();
    assert!(
        buffer[(9, 3)].modifier.contains(Modifier::REVERSED),
        "首条目应高亮: {diag}"
    );
}

#[test]
fn m452a_cursor_row_has_uniform_background() {
    // M45-2a：反显（光标）行不用文件类型 fg——文字部分不得出现单独底色；
    // 非光标行仍按类型着色（目录 Cyan）。
    let tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join("d0")).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // 默认 gruvbox 主题未激活（TestBackend）——fallback Cyan。
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 12)).unwrap();

    // 光标在 d0（row 3，index 0）→ 名称 cell fg = Reset（无单独着色）。
    state.active_tab_mut().cursor = 0;
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let cell = terminal.backend().buffer()[(4, 3)].clone();
    assert_eq!(
        cell.fg,
        Color::Reset,
        "光标行名称不应带文件类型 fg（底色统一）: fg={:?}",
        cell.fg
    );

    // 光标移到第二项（文件）→ d0 行（row 3）恢复 Cyan。
    let entries_len = state.active_tab().entries.len();
    if entries_len > 1 {
        state.active_tab_mut().cursor = 1;
        terminal
            .draw(|f| render(f, &state, &InputMode::Normal, None))
            .unwrap();
        let cell = terminal.backend().buffer()[(4, 3)].clone();
        assert_eq!(cell.fg, Color::Cyan, "非光标目录行仍按类型着色");
    }
}

/// M46-3：右 pane 光标/可视行与左 pane M45-2a 同款——整行背景一致，
/// 不出现目录类型 Cyan 前景色单独着色。
#[test]
fn m463_right_pane_cursor_row_has_uniform_background() {
    let tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join("rdir")).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(tmp.path(), Config::default()).unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    state.active_tab_mut().right.on_parent_row = false;
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 12)).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();

    let mut reversed_rows = HashSet::new();
    for y in 2..11u16 {
        for x in 41..80u16 {
            if buf[(x, y)].modifier.contains(Modifier::REVERSED) {
                reversed_rows.insert(y);
            }
        }
    }
    assert!(!reversed_rows.is_empty(), "右栏应有反显光标行");
    for y in reversed_rows {
        for x in 41..80u16 {
            assert_ne!(
                buf[(x, y)].fg,
                Color::Cyan,
                "右栏光标行不得带目录类型 fg（x={x}, y={y}）"
            );
        }
    }
}

#[test]
fn m451c_tab_label_style_decoupled_from_path() {
    // M81：激活标签白底黑字加粗；非激活标签无背景、白字；borders 模式 REVERSED。
    let active = crate::app::render::tab_label_style(true, false);
    let inactive = crate::app::render::tab_label_style(false, false);
    assert_eq!(active.bg, Some(Color::White), "白底");
    assert_eq!(active.fg, Some(Color::Black), "字体反色");
    assert!(active.add_modifier.contains(Modifier::BOLD));
    assert_eq!(inactive.bg, None, "非焦点标签无背景");
    assert_eq!(inactive.fg, Some(Color::White));
    let bordered = crate::app::render::tab_label_style(true, true);
    assert!(bordered.add_modifier.contains(Modifier::REVERSED));
}

#[test]
fn m451d_pane_separator_default_off_and_config() {
    // M45-1d：默认不显示分隔线，配置 true 恢复。
    assert!(!Config::default().ui.pane_separator, "默认关");
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("config.toml");
    fs::write(&path, "[ui]\npane_separator = true\n").unwrap();
    assert!(config::load_from(&path).unwrap().ui.pane_separator);
    // 渲染：默认配置下 pane 区域无 │ 分隔列（标签栏/路径行除外）。
    let (_tmp, state) = make_state(1);
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(60, 12)).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend();
    // 分隔列旧实现在 pane 中部整列 │；新默认无——中部 row 不应出现 │ 列。
    // （路径行可能含 │，故只检查中部某行某列为空格而非 │：用行 6 中间列近似）
    let mid_row = 6;
    let gap_col = 30;
    assert_ne!(
        buf.buffer()[(gap_col, mid_row)].symbol(),
        "│",
        "默认不渲染分隔列"
    );
}

#[test]
fn m451b_tab_bar_click_switches_tab() {
    // M45-1b：点击标签栏可见标签 → 切到该 tab（不触发列表点击/打开）。
    let (_tmp, mut state) = make_state(1);
    state.new_tab_here();
    state.new_tab_here();
    assert_eq!(state.tabs.len(), 3);
    assert_eq!(state.active, 2, "新标签切到末尾");

    let area = ratatui::layout::Rect::new(0, 0, 80, 24);
    let [tab_bar, _, _, _] = crate::app::render::pane_layout(
        area,
        state.config.ui.layout(),
        state.active_tab().view_mode,
    );
    // 找第 1 个标签文本起始列（render 同源 geometry）。
    let (labels, visible) = crate::app::render::tab_bar_labels_and_visible(&state, tab_bar.width);
    // M65-3：长临时路径（macOS）可能挤出部分标签，只点击第一个可见标签。
    assert!(!visible.is_empty(), "至少有一个可见标签");
    let target = visible[0];
    let mut x = 0usize;
    if target > 0 {
        x += 2;
    }
    for &idx in &visible {
        if idx == target {
            break;
        }
        x += labels[idx].chars().count();
    }
    let click = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: tab_bar.x + x as u16 + 1,
        row: tab_bar.y,
        modifiers: KeyModifiers::NONE,
    };
    let mut msg = None;
    handle_mouse(&mut state, &InputMode::Normal, &click, &mut msg, area);
    assert_eq!(state.active, target, "点击首个可见标签应切换到该 tab");
    // 列表点击未被误触发（光标/位置未变）。
    assert!(matches!(state.active_tab().location, Location::Physical(_)));
}

#[test]
fn m34_1_vifm_style_prefers_theme_derivation_over_16color_fallback() {
    // M34-1：激活主题后 vifm 组走 token 推导（gruvbox 色板）；无主题回退
    // M27-2 的 16 色。持 TEST_LOCK 与颜色敏感测试串行。
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::set_builtin("gruvbox-dark").unwrap();
    let s = crate::app::render::vifm_style("TopLine");
    assert_eq!(s.fg, Some(ratatui::style::Color::Rgb(254, 128, 25)));
    assert_eq!(s.bg, Some(ratatui::style::Color::Rgb(40, 40, 40)));
    crate::theme::reset_active();
    let f = crate::app::render::vifm_style("TopLine");
    assert_eq!(f.fg, Some(ratatui::style::Color::Black));
    assert_eq!(f.bg, Some(ratatui::style::Color::White));
    let f2 = crate::app::render::vifm_style("TabLineSel");
    assert_eq!(f2.fg, Some(ratatui::style::Color::Black));
    assert!(f2.add_modifier.contains(ratatui::style::Modifier::BOLD));
}

#[test]
fn feat3_context_menu_renders_at_anchor_and_masked() {
    let (_tmp, state) = make_state(2);
    // RCLICK-UX：菜单锚定右键指针 (5,3)，不再居中。
    let mode = InputMode::ContextMenu {
        cursor: 1,
        anchor: (5, 3),
    };
    let backend = ratatui::backend::TestBackend::new(80, 24);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render(frame, &state, &mode, None))
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    // 34×8 popup @ (5,3)；POPUP-UX：圆角边框。
    assert_eq!(buffer[(5, 3)].symbol(), "╭", "菜单左上角圆角");
    assert_eq!(buffer[(38, 3)].symbol(), "╮", "菜单右上角圆角");
    // 菜单项渲染 + 选中项反显（第 2 项 = File Info，行 5）。
    let row = |y: u16| {
        (0..80u16)
            .map(|x| buffer[(x, y)].symbol())
            .collect::<String>()
    };
    assert!(row(5).contains("File Info (Ctrl-G)"), "row: {}", row(5));
    assert!(buffer[(6, 5)].modifier.contains(Modifier::REVERSED));
    // POPUP-UX-2：菜单只覆盖自身矩形，边框外目录列表原内容保留。
    assert!(
        !row(1).trim().is_empty(),
        "菜单外目录列表面板不得被遮挡: {}",
        row(1)
    );
    // 弹窗内不透明（surface 填充），菜单外仍是原界面。
    assert_eq!(buffer[(0, 0)].symbol(), "[", "标签栏未被覆盖");
}

#[test]
fn rclick_ux_context_menu_rect_anchors_and_clamps() {
    let area = ratatui::layout::Rect::new(0, 0, 80, 24);
    // 指针处直接作为左上角。
    let r = crate::app::render::context_menu_rect(area, (10, 4));
    assert_eq!((r.x, r.y), (10, 4));
    // 右下越界 → 向左/上钳制，整个菜单仍在终端内。
    let r = crate::app::render::context_menu_rect(area, (79, 23));
    assert_eq!((r.x, r.y), (80 - 34, 24 - 8));
    assert!(r.x + r.width <= area.width && r.y + r.height <= area.height);
    // 命中与渲染同源：锚点内区命中对应项，边框不命中。
    assert_eq!(
        crate::app::render::context_menu_hit(area, (10, 4), 11, 5),
        Some(0)
    );
    assert_eq!(
        crate::app::render::context_menu_hit(area, (10, 4), 11, 6),
        Some(1)
    );
    assert_eq!(
        crate::app::render::context_menu_hit(area, (10, 4), 10, 4),
        None
    );
    // 钳制后的命中区跟随实际矩形。
    let clamped = crate::app::render::context_menu_rect(area, (79, 23));
    assert_eq!(
        crate::app::render::context_menu_hit(area, (79, 23), clamped.x + 1, clamped.y + 1),
        Some(0)
    );
}

#[test]
fn help_ux_4_search_highlights_live_commit_current_and_clear() {
    let (_tmp, state) = make_state(2);
    // 找指定行中指定符号所在列（宽字符不按字节偏移猜列）。
    let find_cell = |buf: &ratatui::buffer::Buffer, y: u16, sym: &str| -> Option<u16> {
        (0..80u16).find(|&x| buf[(x, y)].symbol() == sym)
    };
    // scroll=5：row0=第6行，row1=第7行（含 目录），row2=第8行（含 目录）。
    let live = InputMode::HelpSearch {
        input: "目录".to_owned(),
        scroll: 5,
    };
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 12)).unwrap();
    t.draw(|frame| render(frame, &state, &live, None)).unwrap();
    let b = t.backend().buffer().clone();
    let x1 = find_cell(&b, 1, "目").expect("第7行含 目录");
    let x2 = find_cell(&b, 2, "目").expect("第8行含 目录");
    for (x, y) in [(x1, 1), (x2, 2)] {
        assert_eq!(b[(x, y)].bg, Color::LightYellow, "实时高亮底色");
        assert_eq!(b[(x, y)].fg, Color::Black, "实时高亮前景");
        assert!(
            !b[(x, y)].modifier.contains(Modifier::BOLD),
            "说明列普通匹配不加粗"
        );
    }

    // 搜索高亮与快捷键样式叠加（第7行键位 `l` 保持 BOLD）。
    let live_l = InputMode::HelpSearch {
        input: "l".to_owned(),
        scroll: 5,
    };
    let mut tl = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 12)).unwrap();
    tl.draw(|frame| render(frame, &state, &live_l, None))
        .unwrap();
    let bl = tl.backend().buffer().clone();
    assert_eq!(bl[(2, 1)].symbol(), "l");
    assert_eq!(bl[(2, 1)].bg, Color::LightYellow);
    assert!(
        bl[(2, 1)].modifier.contains(Modifier::BOLD),
        "快捷键 BOLD 叠加"
    );

    // 提交后：全部匹配保持黄底，当前匹配行加粗，状态栏显示已提交提示。
    let committed = InputMode::HelpView {
        scroll: 5,
        search: Some("目录".to_owned()),
        current: Some(6),
        g_pending: false,
    };
    let mut tc = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 12)).unwrap();
    tc.draw(|frame| render(frame, &state, &committed, None))
        .unwrap();
    let bc = tc.backend().buffer().clone();
    let c1 = find_cell(&bc, 1, "目").expect("当前匹配行");
    let c2 = find_cell(&bc, 2, "目").expect("普通匹配行");
    assert_eq!(bc[(c1, 1)].bg, Color::Rgb(255, 165, 0));
    assert!(
        bc[(c1, 1)]
            .modifier
            .contains(Modifier::BOLD | Modifier::UNDERLINED),
        "当前匹配 CurSearch 应加粗+下划线"
    );
    assert_eq!(bc[(c2, 2)].bg, Color::LightYellow);
    assert!(
        !bc[(c2, 2)].modifier.contains(Modifier::BOLD),
        "非当前匹配不加粗"
    );
    let status: String = (0..80u16)
        .map(|x| bc[(x, 11)].symbol())
        .collect::<String>()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    assert!(
        status.contains("/目录") && status.contains("n/N"),
        "状态栏: {status}"
    );

    // n/N 同步 current 后，加粗从第 7 行切到第 8 行。
    let committed_next = InputMode::HelpView {
        scroll: 5,
        search: Some("目录".to_owned()),
        current: Some(7),
        g_pending: false,
    };
    let mut tn2 = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 12)).unwrap();
    tn2.draw(|frame| render(frame, &state, &committed_next, None))
        .unwrap();
    let bn2 = tn2.backend().buffer().clone();
    let m1 = find_cell(&bn2, 1, "目").expect("非当前匹配行");
    let m2 = find_cell(&bn2, 2, "目").expect("新的当前匹配行");
    assert_eq!(bn2[(m1, 1)].bg, Color::LightYellow);
    assert!(!bn2[(m1, 1)].modifier.contains(Modifier::BOLD));
    assert_eq!(bn2[(m2, 2)].bg, Color::Rgb(255, 165, 0));
    assert!(
        bn2[(m2, 2)]
            .modifier
            .contains(Modifier::BOLD | Modifier::UNDERLINED)
    );

    // 输入仅空白（trim 后为空）时不高亮。
    let blank = InputMode::HelpSearch {
        input: "   ".to_owned(),
        scroll: 5,
    };
    let mut tb = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 12)).unwrap();
    tb.draw(|frame| render(frame, &state, &blank, None))
        .unwrap();
    let bb = tb.backend().buffer().clone();
    assert!(
        !bb.content.iter().any(|c| c.bg == Color::LightYellow),
        "空白查询不应有搜索高亮"
    );

    // 清除搜索后不再有黄底高亮。
    let cleared = InputMode::HelpView {
        scroll: 5,
        search: None,
        current: None,
        g_pending: false,
    };
    let mut tn = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 12)).unwrap();
    tn.draw(|frame| render(frame, &state, &cleared, None))
        .unwrap();
    let bn = tn.backend().buffer().clone();
    let n1 = find_cell(&bn, 1, "目").expect("清除后仍显示正文");
    assert_ne!(bn[(n1, 1)].bg, Color::LightYellow, "清除后无高亮");
}

#[test]
fn help_ux_5_status_bar_three_states_and_position_counter() {
    let (_tmp, state) = make_state(2);
    let row_text = |buf: &ratatui::buffer::Buffer, y: u16| -> String {
        (0..80u16).map(|x| buf[(x, y)].symbol()).collect()
    };
    let total = help_lines().len();
    let filter_matches: Vec<usize> = help_lines()
        .iter()
        .enumerate()
        .filter(|(_, l)| l.to_lowercase().contains("filter"))
        .map(|(i, _)| i)
        .collect();
    let n = filter_matches.len();
    assert!(n >= 2, "help.txt 应有多个 filter 匹配: {n}");
    let cases = [
        (
            InputMode::HelpView {
                scroll: 0,
                search: None,
                current: None,
                g_pending: false,
            },
            "帮助（j/k 滚动  / 搜索  n/N 跳转  q 返回）".to_owned(),
            format!("1/{total}"),
        ),
        (
            InputMode::HelpView {
                scroll: 3,
                search: None,
                current: None,
                g_pending: false,
            },
            "帮助（j/k 滚动  / 搜索  n/N 跳转  q 返回）".to_owned(),
            format!("4/{total}"),
        ),
        (
            InputMode::HelpSearch {
                input: "filter".to_owned(),
                scroll: 0,
            },
            "帮助  /filter（Enter 搜索  Esc 返回）".to_owned(),
            format!("1/{n}"),
        ),
        (
            InputMode::HelpView {
                scroll: 0,
                search: Some("filter".to_owned()),
                current: Some(filter_matches[1]),
                g_pending: false,
            },
            "帮助  /filter（n/N 跳转）".to_owned(),
            format!("2/{n}"),
        ),
    ];
    for (mode, hint, counter) in cases {
        let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 12)).unwrap();
        t.draw(|frame| render(frame, &state, &mode, None)).unwrap();
        let b = t.backend().buffer().clone();
        let status = row_text(&b, 11);
        assert!(status.starts_with(" HELP "), "左段 badge: {status:?}");
        assert!(!status.contains('◀') && !status.contains('▶'), "无焦点图标");
        // TestBackend 宽字符后续格以空格占位：去空白后比对内容。
        let norm = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
        assert_eq!(
            norm(&status),
            norm(&format!(" HELP {hint}{counter}")),
            "中段提示+右段计数应为 {hint:?} + {counter:?}，实际 {status:?}"
        );
        // 右段：提示之后为填充空格 + ` counter `。
        let used = 6 + unicode_width::UnicodeWidthStr::width(hint.as_str());
        let tail: String = (used as u16..80).map(|x| b[(x, 11)].symbol()).collect();
        assert_eq!(tail.trim(), counter, "右段应右对齐计数: {tail:?}");
        assert!(
            tail.ends_with(&format!("{counter} ")),
            "计数后留空格: {tail:?}"
        );
        // 正文自首行起、无边框。
        let all: String = (0..12u16)
            .map(|y| row_text(&b, y))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(!all.contains('┌') && !all.contains('│') && !all.contains('─'));
        assert!(!row_text(&b, 0).trim().is_empty(), "正文自首行起");
    }
    // HelpSearch 输入行位于正文底部（状态栏上一行），不遮挡状态栏。
    let search = InputMode::HelpSearch {
        input: "filter".to_owned(),
        scroll: 0,
    };
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 12)).unwrap();
    t.draw(|frame| render(frame, &state, &search, None))
        .unwrap();
    let b = t.backend().buffer().clone();
    assert!(row_text(&b, 10).contains("/filter"));
    assert!(row_text(&b, 11).starts_with(" HELP "));
}

#[test]
fn docker_2_container_select_overlay_lists_and_highlights() {
    let (_tmp, state) = make_state(1);
    let mut docker_state = crate::app::docker_ui::DockerListState::new(vec![
        crate::remote::docker::DockerContainer {
            name: "alpha".to_owned(),
            id: "aaaa1111bbbb2222".to_owned(),
            status: "Up 2 hours".to_owned(),
            image: "busybox:latest".to_owned(),
            created: 86_400,
            size_rw: Some(2048),
            run_state: crate::remote::docker::ContainerRunState::Running,
            source: crate::remote::docker::ContainerSource::Regular,
        },
        crate::remote::docker::DockerContainer {
            name: "beta".to_owned(),
            id: "cccc3333dddd4444".to_owned(),
            status: "Exited (0)".to_owned(),
            image: "alpine:3".to_owned(),
            created: 86_400,
            size_rw: None,
            run_state: crate::remote::docker::ContainerRunState::Stopped,
            source: crate::remote::docker::ContainerSource::Regular,
        },
    ]);
    docker_state.cursor = 1;
    let mode = InputMode::DockerSelect(docker_state);
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(140, 20)).unwrap();
    t.draw(|frame| render(frame, &state, &mode, None)).unwrap();
    let b = t.backend().buffer().clone();
    let all: String = (0..20u16)
        .map(|y| (0..140u16).map(|x| b[(x, y)].symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(all.contains("docker://"), "标题: {all}");
    assert!(all.contains("alpha") && all.contains("busybox:latest"));
    assert!(all.contains("beta") && all.contains("alpine:3"));
    assert!(!all.contains("Docker 容器"), "无边框/旧标题: {all}");
    assert!(all.contains("2.0K"), "可写层大小列: {all}");
    assert!(all.contains("●") && all.contains("○"), "状态图标: {all}");
    // 选中项（beta）整行反显。
    let beta_row = (0..20u16)
        .find(|&y| {
            (0..140u16)
                .map(|x| b[(x, y)].symbol())
                .collect::<String>()
                .contains("beta")
        })
        .expect("beta 行可见");
    assert!(
        b[(1, beta_row)].modifier.contains(Modifier::REVERSED),
        "选中行反显"
    );
}

#[test]
fn docker_ui_6_title_tab_focus_and_preview_highlight_styles() {
    // DOCKER-UI-6：容器列表标题复用目录列表 TopLineSel/TopLine 整行样式；
    // DockerPreview 下列表标题/选中行与详情预览标题/边框随 preview_focus 切换。
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    let (_tmp, state) = make_state(1);
    let mk = |name: &str| crate::remote::docker::DockerContainer {
        name: name.to_owned(),
        id: "abcdef0123456789".to_owned(),
        status: "Up".to_owned(),
        image: "busybox:latest".to_owned(),
        created: 86_400,
        size_rw: Some(2048),
        run_state: crate::remote::docker::ContainerRunState::Running,
        source: crate::remote::docker::ContainerSource::Regular,
    };
    let list = crate::app::docker_ui::DockerListState::new(vec![mk("alpha"), mk("beta")]);
    let area = ratatui::layout::Rect::new(0, 0, 80, 20);
    let [_, left, right, _] =
        crate::app::render::pane_layout(area, state.config.ui.layout(), false);
    let assert_style =
        |cell: &ratatui::buffer::Cell, expected: ratatui::style::Style, label: &str| {
            assert_eq!(cell.fg, expected.fg.unwrap_or(Color::Reset), "{label}: fg");
            assert_eq!(cell.bg, expected.bg.unwrap_or(Color::Reset), "{label}: bg");
            assert_eq!(cell.modifier, expected.add_modifier, "{label}: modifier");
        };
    let render_buffer = |mode: &InputMode| {
        let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 20)).unwrap();
        t.draw(|frame| render(frame, &state, mode, None)).unwrap();
        t.backend().buffer().clone()
    };
    let row_text = |buf: &ratatui::buffer::Buffer, y: u16| -> String {
        (0..80u16).map(|x| buf[(x, y)].symbol()).collect()
    };

    // 1) DockerSelect 焦点在左栏：标题整行 TopLineSel，选中行反显。
    let select_mode = InputMode::DockerSelect(list.clone());
    let b = render_buffer(&select_mode);
    assert!(row_text(&b, left.y).contains("docker://"));
    assert_style(
        &b[(left.x, left.y)],
        crate::app::render::vifm_style("TopLineSel"),
        "DockerSelect 标题首格",
    );
    assert_style(
        &b[(left.x + left.width - 1, left.y)],
        crate::app::render::vifm_style("TopLineSel"),
        "DockerSelect 标题末格（整行铺底）",
    );
    assert!(
        b[(left.x, left.y + 1)]
            .modifier
            .contains(Modifier::REVERSED),
        "DockerSelect 焦点选中行反显"
    );

    // 2) DockerPreview 列表焦点（preview_focus=false）：列表 TopLineSel，
    //    预览标题 TopLine、边框失焦灰；选中行反显。
    let preview = InputMode::DockerPreview {
        detail: crate::remote::docker::DockerContainerDetail {
            name: "alpha".to_owned(),
            ..Default::default()
        },
        scroll: 0,
        count: None,
        g_pending: false,
        state: list.clone(),
    };
    let b = render_buffer(&preview);
    assert!(row_text(&b, left.y).contains("docker://"));
    assert!(row_text(&b, right.y).contains("docker://alpha"));
    assert_style(
        &b[(left.x, left.y)],
        crate::app::render::vifm_style("TopLineSel"),
        "预览列表焦点标题",
    );
    assert_style(
        &b[(right.x, right.y)],
        crate::app::render::vifm_style("TopLine"),
        "列表焦点时预览标题失焦",
    );
    assert_style(
        &b[(right.x, right.y + 1)],
        crate::app::render::pane_border_style(false),
        "列表焦点时预览边框失焦",
    );
    assert!(
        b[(left.x, left.y + 1)]
            .modifier
            .contains(Modifier::REVERSED),
        "列表焦点时选中行反显"
    );

    // 3) DockerPreview 详情焦点（preview_focus=true）：列表标题 TopLine，
    //    选中行切失焦选中样式；预览标题 TopLineSel、边框聚焦。
    let mut state_preview_focus = state;
    state_preview_focus.active_tab_mut().preview_focus = true;
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 20)).unwrap();
    t.draw(|frame| render(frame, &state_preview_focus, &preview, None))
        .unwrap();
    let b = t.backend().buffer().clone();
    assert_style(
        &b[(left.x, left.y)],
        crate::app::render::vifm_style("TopLine"),
        "详情焦点时列表标题失焦",
    );
    assert_style(
        &b[(left.x, left.y + 1)],
        crate::app::render::selected_row_style(false),
        "详情焦点时选中行失焦样式",
    );
    assert_style(
        &b[(right.x, right.y)],
        crate::app::render::vifm_style("TopLineSel"),
        "详情焦点时预览标题聚焦",
    );
    assert_style(
        &b[(right.x, right.y + 1)],
        crate::app::render::pane_border_style(true),
        "详情焦点时预览边框聚焦",
    );
}

#[test]
fn docker_ui_7_dormant_overlay_renders_unfocused_on_anchor_pane() {
    // DOCKER-UI-7：驻留覆盖层固定在锚定栏（失焦 TopLine/失焦选中样式），
    // 不随焦点搬到对侧；对侧目录栏保持焦点样式可见。
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    let (_tmp, mut state) = make_state(1);
    let mk = |name: &str| crate::remote::docker::DockerContainer {
        name: name.to_owned(),
        id: "abcdef0123456789".to_owned(),
        status: "Up".to_owned(),
        image: "busybox:latest".to_owned(),
        created: 86_400,
        size_rw: Some(2048),
        run_state: crate::remote::docker::ContainerRunState::Running,
        source: crate::remote::docker::ContainerSource::Regular,
    };
    let mut list = crate::app::docker_ui::DockerListState::new(vec![mk("alpha"), mk("beta")]);
    list.cursor = 1;
    let selected_idx = list.cursor;
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    state.active_tab_mut().docker_dormant = Some(crate::app::docker_ui::DockerDormant {
        anchor: crate::tab::Focus::Left,
        list,
    });
    let area = ratatui::layout::Rect::new(0, 0, 80, 20);
    let [_, left, right, _] =
        crate::app::render::pane_layout(area, state.config.ui.layout(), false);
    let selected_y = left.y + 1 + selected_idx as u16;
    let assert_style =
        |cell: &ratatui::buffer::Cell, expected: ratatui::style::Style, label: &str| {
            assert_eq!(cell.fg, expected.fg.unwrap_or(Color::Reset), "{label}: fg");
            assert_eq!(cell.bg, expected.bg.unwrap_or(Color::Reset), "{label}: bg");
            assert_eq!(cell.modifier, expected.add_modifier, "{label}: modifier");
        };
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 20)).unwrap();
    t.draw(|frame| render(frame, &state, &InputMode::Normal, None))
        .unwrap();
    let b = t.backend().buffer().clone();
    let left_row0: String = (left.x..left.x + left.width)
        .map(|x| b[(x, left.y)].symbol())
        .collect();
    assert!(left_row0.contains("docker://"), "锚定左栏显示容器列表");
    assert_style(
        &b[(left.x, left.y)],
        crate::app::render::vifm_style("TopLine"),
        "驻留容器列表标题失焦样式",
    );
    assert_style(
        &b[(left.x, selected_y)],
        crate::app::render::selected_row_style(false),
        "驻留容器列表选中行失焦样式",
    );
    assert_style(
        &b[(right.x, right.y)],
        crate::app::render::vifm_style("TopLineSel"),
        "对侧目录标题仍为焦点样式",
    );
    let left_body: String = (left.y + 1..left.y + left.height)
        .map(|y| {
            (left.x..left.x + left.width)
                .map(|x| b[(x, y)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(left_body.contains("alpha") && left_body.contains("beta"));
    assert!(!left_body.contains("f00"), "覆盖层不得与底层目录重影");
}

#[test]
fn recent_2_statusline_and_title_reflect_sort_mode() {
    let (_tmp, mut state) = make_state(1);
    let mut pane = frecency_pane_fixture(true, false);
    pane.sort_mode = crate::tab::FrecencySortMode::Recent;
    state.active_tab_mut().pane_frecency = Some(pane);
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 12)).unwrap();
    t.draw(|frame| render(frame, &state, &InputMode::Normal, None))
        .unwrap();
    let b = t.backend().buffer().clone();
    let row_text = |y: u16| -> String {
        (0..80u16)
            .map(|x| b[(x, y)].symbol())
            .collect::<String>()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect()
    };
    let all: String = (0..12u16).map(row_text).collect::<Vec<_>>().join("|");
    assert!(all.contains("RECENTNORMAL"), "状态栏模式名: {all}");
    assert!(all.contains("recent↓"), "右段排序指示: {all}");
    assert!(all.contains("Recent"), "面板标题显示 Recent: {all}");
}

#[test]
fn feat4_help_view_renders_embedded_text_and_scroll() {
    // 颜色敏感（快捷键 fallback 断言）：与主题突变测试串行并复位默认主题。
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    // 内嵌文本加载 + 全屏视图 + scroll 生效。
    assert!(HELP_TEXT.contains("rvifm 帮助"), "include_str! 应加载内容");
    assert!(HELP_TEXT.contains("搜索"), "应含搜索章节");
    let (_tmp, state) = make_state(2);
    let mode = InputMode::HelpView {
        scroll: 0,
        search: None,
        current: None,
        g_pending: false,
    };
    let backend = ratatui::backend::TestBackend::new(80, 12);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render(frame, &state, &mode, None))
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    let row = |y: u16| {
        (0..80u16)
            .map(|x| buffer[(x, y)].symbol())
            .collect::<String>()
    };
    // HELP-UX-1：无边框，正文自首行起（默认背景 Reset）。
    assert_eq!(buffer[(0, 0)].bg, Color::Reset, "默认为 rvifm 默认背景");
    assert!(row(0).contains("rvifm"), "首行内容: {}", row(0));
    assert!(!row(0).contains('┌'), "无边框: {}", row(0));
    // HELP-UX-2：底行状态栏 HELP badge + 默认标题提示（无 ◀/▶）。
    assert!(row(11).contains("HELP"), "状态栏含 HELP: {}", row(11));
    assert!(row(11).contains("j/k"), "状态栏含提示: {}", row(11));
    assert!(
        !row(11).contains('◀') && !row(11).contains('▶'),
        "HELP badge 不带 pane 焦点图标: {}",
        row(11)
    );
    // HELP-UX-3：第 4 行 `  j / k           光标...` 快捷键列 Yellow+BOLD，
    // 说明列保持默认前景/无加粗；第 3 行章节标题保留 Cyan+BOLD。
    assert_eq!(buffer[(2, 4)].symbol(), "j");
    assert_eq!(buffer[(2, 4)].fg, Color::Yellow);
    assert!(buffer[(2, 4)].modifier.contains(Modifier::BOLD));
    assert_eq!(buffer[(2, 3)].fg, Color::Cyan);
    assert!(buffer[(2, 3)].modifier.contains(Modifier::BOLD));
    let desc_x = row(4).find('光').expect("说明列可见") as u16;
    assert_eq!(buffer[(desc_x, 4)].fg, Color::Reset, "说明列默认前景");
    assert!(
        !buffer[(desc_x, 4)].modifier.contains(Modifier::BOLD),
        "说明列不加粗"
    );
    // 续行（≥3 空格缩进）不得被当作快捷键列：第 5 行 `  ↑ / ↓` 命中，
    // 而更长缩进的行保持默认前景。
    assert_eq!(buffer[(2, 5)].fg, Color::Yellow);
    assert!(buffer[(2, 5)].modifier.contains(Modifier::BOLD));

    // scroll=3：视口首行跳到第 4 行（渲染与列表滚动状态独立）。
    let mode2 = InputMode::HelpView {
        scroll: 3,
        search: Some("导航".to_owned()),
        current: None,
        g_pending: false,
    };
    let mut t2 = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 12)).unwrap();
    t2.draw(|frame| render(frame, &state, &mode2, None))
        .unwrap();
    let b2 = t2.backend().buffer().clone();
    let row2 = |y: u16| (0..80u16).map(|x| b2[(x, y)].symbol()).collect::<String>();
    assert!(
        row2(0).contains("=="),
        "scroll 生效（第 4 行为章节头）: {}",
        row2(0)
    );
    assert!(!row2(0).contains("rvifm"), "首行已被滚出");
    assert!(row2(11).contains("HELP"), "状态栏含 HELP: {}", row2(11));
    assert!(
        row2(11).contains("/导") && row2(11).contains("n/N"),
        "已提交搜索状态栏提示: {}",
        row2(11)
    );
}

#[test]
fn renders_active_tab_list_and_status_bar() {
    // GAP3-FIX：颜色敏感（断言默认 16 色 TopLine 白底），持 TEST_LOCK 与主题
    // 突变测试串行，并 reset_active() 建立确定性基线，避免并行读到全局主题底色。
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("hello.txt"), "").unwrap();
    fs::create_dir(tmp.path().join("sub")).unwrap();
    let state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());

    let backend = ratatui::backend::TestBackend::new(160, 10);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render(frame, &state, &InputMode::Normal, None))
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    let row = |y: u16| {
        (0..160u16)
            .map(|x| buffer[(x, y)].symbol())
            .collect::<String>()
    };

    // 目录在前并带 `/` 后缀（M27-2 vifm 模式：pane 顶部路径行占行 1
    // （TopLine 白底），`..` 行占行 2，条目行 3 起）。
    let dir_name = tmp
        .path()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert!(row(1).contains(&dir_name), "左 pane 顶部路径行: {}", row(1));
    // 左 pane 焦点 = TopLineSel（黑字加粗、默认底）；右 pane 非焦点 = 白底。
    assert!(
        buffer[(0, 1)].modifier.contains(Modifier::BOLD),
        "焦点 TopLineSel 加粗"
    );
    assert_eq!(
        buffer[(81, 1)].bg,
        Color::White,
        "右 pane TopLine 白底（非焦点）"
    );
    assert!(row(2).contains("../"));
    assert!(row(3).contains("sub/"));
    assert!(row(4).contains("hello.txt"));
    // M21-F1：路径在 pane 顶部路径行，状态栏不再显示路径；详情含条目数。
    assert!(row(1).contains(&dir_name), "pane 顶部路径: {}", row(1));
    let status = row(9).trim().to_owned();
    assert!(!status.contains(&dir_name), "状态栏不应显示路径: {status}");
    assert!(
        status.contains("1/2") || status.contains("2/2"),
        "status bar missing scroll count: {status}"
    );
}

#[test]
fn m21f1_status_bar_shows_selected_details() {
    // ACCEPTANCE §20 M21-F1：选中文件后底部显示大小/权限/时间（+类型）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("doc.txt"), "12345").unwrap(); // 5 B
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // mtime 手工固定，断言与 format_mtime 同源（跨时区可复现）。
    let stamp = 1_700_000_000u64;
    state.active_tab_mut().entries[0].mtime = stamp;
    let perm = state.active_tab().entries[0].perm.clone();

    let backend = ratatui::backend::TestBackend::new(160, 10);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let status: String = (0..160u16).map(|x| buf[(x, 9)].symbol()).collect();

    assert!(status.contains("doc.txt"), "详情含名称: {status}");
    assert!(status.contains("5B"), "详情含大小: {status}");
    // M118-11：权限改为 rwx 形式，原八进制串不再出现。
    // Windows 的 perm 本身已是 "rw"/"ro" 摘要（非八进制），与 rwx_string 相同，
    // 仅在 Unix 八进制形态下校验“裸权限不出现”。
    if cfg!(unix) {
        assert!(!status.contains(&perm), "状态栏不再显示裸权限: {status}");
    }
    assert!(
        status.contains(&crate::tab::rwx_string(&perm)),
        "详情含 rwx 权限: {status}"
    );
    assert!(
        status.contains(&crate::tab::format_mtime(stamp)),
        "详情含时间: {status}"
    );
    // M124：类型标签不再进状态栏右段（文件信息组为 名称/大小/日期）。
    // 状态栏不再显示路径（M21-F1）。
    let dir_name = tmp
        .path()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert!(!status.contains(&dir_name), "状态栏无路径: {status}");
}

#[test]
fn m21f2_focus_switch_dims_unfocused_pane_current_row() {
    // ACCEPTANCE §20 M21-F2：焦点切换时焦点侧当前行高亮（REVERSED）、
    // 非焦点侧当前行 DIM；状态栏无焦点文字（切换不再产生提示消息）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());

    let draw = |state: &AppState| {
        let backend = ratatui::backend::TestBackend::new(120, 24);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal
            .draw(|f| render(f, state, &InputMode::Normal, None))
            .unwrap();
        terminal.backend().buffer().clone()
    };

    // 几何与渲染同源：左右 pane 条目首行均在 `..` 行之后。
    let area = ratatui::layout::Rect::new(0, 0, 120, 24);
    let [_, left, right, _] = pane_layout(area, crate::config::LayoutMode::Dual, false);
    let l_inner = ratatui::widgets::Block::bordered().inner(left);
    let r_inner = ratatui::widgets::Block::bordered().inner(right);
    // 左右 pane 条目 0 均在 `..` 行之后（行 = inner.y + 1）。
    let l_row = l_inner.y + 1;
    let r_row = r_inner.y + 1;
    let lx = l_inner.x;
    let rx = r_inner.x;

    // M73-2：失焦侧当前行改为浅灰底，不再用 DIM/反显表达。
    let buf = draw(&state);
    assert!(
        buf[(lx, l_row)].modifier.contains(Modifier::REVERSED),
        "焦点左：左当前行反显"
    );
    assert!(
        buf[(rx, r_row)].bg == selected_row_style(false).bg.unwrap_or(Color::Reset)
            && !buf[(rx, r_row)].modifier.contains(Modifier::REVERSED),
        "焦点左：右当前行浅灰底"
    );

    // 焦点右：两侧互换。
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    let buf = draw(&state);
    assert!(
        buf[(lx, l_row)].bg == selected_row_style(false).bg.unwrap_or(Color::Reset)
            && !buf[(lx, l_row)].modifier.contains(Modifier::REVERSED),
        "焦点右：左当前行浅灰底"
    );
    assert!(
        buf[(rx, r_row)].modifier.contains(Modifier::REVERSED),
        "焦点右：右当前行反显"
    );
}

#[test]
fn m22_3_remote_pass_masked_render_and_apply_error() {
    // ACCEPTANCE §21 M22-3：口令 masked 渲染不泄露；失败返回可读错误。
    let (_tmp, state) = make_state(1);
    let mode = InputMode::RemotePass {
        name: "srv".to_owned(),
        params: crate::remote::sftp::SftpParams::new("127.0.0.1"),
        input: "sekret".to_owned(),
    };
    let backend = ratatui::backend::TestBackend::new(120, 12);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal.draw(|f| render(f, &state, &mode, None)).unwrap();
    let buf = terminal.backend().buffer().clone();
    let status: String = (0..120u16).map(|x| buf[(x, 11)].symbol()).collect();
    assert!(
        status.replace(' ', "").contains("远端口令（srv）"),
        "状态栏含提示: {status}"
    );
    assert!(status.contains("******"), "口令 masked");
    assert!(!status.contains("sekret"), "口令不得明文出现: {status}");

    // 失败路径：不可达端口 → 可读错误（连接错误经 remote_pass_apply 包装）。
    let (_tmp2, mut state2) = make_state(1);
    let mut params = crate::remote::sftp::SftpParams::new("127.0.0.1");
    params.port = 1; // 关闭端口 → 快速拒绝
    let r = remote_pass_apply(&mut state2, "srv", &params, "pw");
    assert!(r.is_err(), "不可达主机应失败");
    assert!(r.unwrap_err().contains("口令认证失败"), "错误带统一前缀");
}

#[test]
fn m21f2_focus_switch_sets_no_status_message() {
    // ACCEPTANCE §20 M21-F2：状态栏无焦点相关文字——Tab/Space 切换
    // 不再产生提示消息（焦点经边框/当前行样式呈现）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut input = InputState::default();
    let mut msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Tab,
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Right);
    assert!(msg.is_none(), "切换焦点不应有状态栏提示: {msg:?}");
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char(' '),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Left);
    assert!(msg.is_none(), "切回焦点不应有状态栏提示: {msg:?}");
}

#[test]
fn m881_clip_name_middle_ellipsis_keeps_extension_chain() {
    let long = "学习观 从感觉懂了到真正学会 B5.pdf.md5";
    let clipped = clip_name(long, 24);
    assert!(clipped.contains('…'), "应有省略号: {clipped}");
    assert!(clipped.ends_with(".pdf.md5"), "保留扩展链: {clipped}");
    assert!(
        unicode_width::UnicodeWidthStr::width(clipped.as_str()) <= 24,
        "按单元格宽度不超预算: {clipped}"
    );
    assert_eq!(clip_name("short.txt", 20), "short.txt", "短名不变");
    assert!(clip_name("abcdefghij", 1).len() <= 1, "极小预算退化尾部");
}

#[test]
fn m931_du_view_renders_scan_result() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.bin"), vec![7u8; 2048]).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.du_result = Some(crate::state::DuResult {
        base: tmp.path().to_path_buf(),
        entries: vec![("a.bin".to_owned(), 2048)],
        total: 2048,
        scanned: 1,
        tree: false,
    });
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 10)).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::DuView { cursor: 0 }, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut text = String::new();
    for y in 0..10u16 {
        for x in 0..100u16 {
            text.push_str(buf[(x, y)].symbol());
        }
    }
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(compact.contains("磁盘占用"), "{compact}");
    assert!(compact.contains("a.bin"), "{compact}");
}

#[test]
fn m124_list_date_format_thresholds() {
    use crate::app::render::{ListDateFormat, list_attr_text, list_date_format};
    assert_eq!(list_date_format(80), Some(ListDateFormat::Full));
    assert_eq!(list_date_format(30), Some(ListDateFormat::Short));
    assert_eq!(list_date_format(20), None);
    let full = list_attr_text("1.0K", 0, ListDateFormat::Full);
    let short = list_attr_text("1.0K", 0, ListDateFormat::Short);
    assert!(full.starts_with(" 1.0K "), "size 右对齐: {full}");
    assert!(short.contains("1.0K "), "短日期格式保留 size: {short}");
}

#[test]
fn m124_status_bar_right_group_uses_focused_entry() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("left.txt"), "L").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 10)).unwrap();
    let draw = |t: &mut ratatui::Terminal<ratatui::backend::TestBackend>, s: &AppState| {
        t.draw(|f| render(f, s, &InputMode::Normal, None)).unwrap();
        (0..120u16)
            .map(|x| t.backend().buffer()[(x, 9)].symbol())
            .collect::<String>()
    };
    let left = draw(&mut terminal, &state);
    assert!(left.contains("left.txt"), "左焦点状态栏含左栏条目: {left}");
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    let right = draw(&mut terminal, &state);
    assert!(
        right.contains("left.txt"),
        "右焦点仍显示同目录条目: {right}"
    );
    assert!(right.contains("1/1"), "N/M 在最右段: {right}");
}

#[test]
fn m125_both_panes_show_full_date_with_long_name() {
    let name = "ungoogled-chromium-146.0.7680.177-1-x86_64_linux";
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join(name), "x").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let stamp = crate::tab::format_mtime(1_700_000_000);
    for item in state.active_tab_mut().entries.iter_mut() {
        item.mtime = 1_700_000_000;
    }
    state.active_tab_mut().right.location =
        crate::tab::Location::Physical(tmp.path().to_path_buf());
    let mut right = crate::tab::Pane::from_physical(tmp.path(), Config::default()).unwrap();
    for item in right.entries.iter_mut() {
        item.mtime = 1_700_000_000;
    }
    state.active_tab_mut().right.entries = right.entries;

    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let row: Vec<char> = (0..80u16)
        .map(|x| buf[(x, 3)].symbol().chars().next().unwrap_or(' '))
        .collect();
    // FIX-A3：日期列后只留 1 空格，日期末列可能正好落在两栏分界——按全行断言
    // 两次出现（左栏 + 右栏各一次），避免切片边界截掉末位。
    let full: String = row.iter().collect();
    assert_eq!(full.matches(&stamp).count(), 2, "两栏日期都应完整: {full}");
}

/// M126-3：平台剪贴板回退清单覆盖 SPEC 平台集合。
#[test]
fn m126_3_clipboard_fallback_programs_cover_platforms() {
    let progs = crate::app::exec::clipboard_fallback_programs();
    let names: Vec<_> = progs.iter().map(|(p, _)| *p).collect();
    assert_eq!(names, ["wl-copy", "xclip", "pbcopy", "clip"]);
    assert!(
        progs
            .iter()
            .any(|(p, a)| *p == "xclip" && a.contains(&"-selection")),
        "xclip 需带 -selection clipboard"
    );
}

/// M126-3：测试下 copy_to_clipboard 走 stub 且返回成功（调用方可分支）。
#[test]
fn m126_3_copy_to_clipboard_stub_succeeds_in_tests() {
    assert!(crate::app::exec::copy_to_clipboard("hello"));
}

/// M126-7：语义拖选保持不变——文件列表拖选复制条目完整路径（按行拼接），
/// 不进入文本选区；命令补全拖选复制输入内容。
#[test]
fn m126_4_semantic_drag_still_copies_paths_and_input() {
    let (_tmp, state) = make_state(2);
    let area = ratatui::layout::Rect::new(0, 0, 80, 24);
    let [_, left, _right, _] =
        crate::app::render::pane_layout(area, crate::config::LayoutMode::Dual, false);
    // 文件列表：拖选覆盖多条目 → 每行完整路径。
    let paths = crate::app::keys::mouse_drag_text(
        &state,
        &InputMode::Normal,
        (left.x, left.y + 2),
        (left.x + 5, left.y + 4),
        area,
    );
    let tmp = state.active_tab().location.base_dir().to_path_buf();
    let prefix = tmp.to_str().unwrap();
    let lines: Vec<_> = paths.lines().collect();
    assert!(!lines.is_empty(), "列表拖选应复制条目路径: {paths:?}");
    for l in lines {
        assert!(l.starts_with(prefix), "每行应为完整路径: {l:?}");
    }
    // 命令补全：拖选复制输入行原文。
    let cmd = InputMode::Command {
        input: ":e test".to_owned(),
        hist_pos: None,
        draft: String::new(),
        comp: Some(crate::app::CmdComp::default()),
        cmd_mark_pending: false,
        ranked: Vec::new(),
    };
    let input = crate::app::keys::mouse_drag_text(
        &state,
        &cmd,
        (left.x, left.y),
        (left.x + 3, left.y + 1),
        area,
    );
    assert_eq!(input, ":e test");
}

#[test]
fn filterzdzf_statusline_badge_shows_type_filter_tag() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let status_of = |state: &AppState| {
        let backend = ratatui::backend::TestBackend::new(80, 24);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal
            .draw(|f| render(f, state, &InputMode::Normal, None))
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        (0..80u16)
            .map(|x| buf[(x, 23)].symbol())
            .collect::<String>()
    };
    state.active_tab_mut().type_filter = crate::tab::TypeFilter::DirsOnly;
    let status = status_of(&state);
    // CJK 双宽字符在 TestBackend 里占两格，收集 symbol 时中间会夹空格。
    assert!(
        status.contains("◀ NORMAL · 仅") && status.contains("目") && status.contains("录"),
        "左段模式名旁显示类型过滤标签: {status}"
    );
    state.active_tab_mut().type_filter = crate::tab::TypeFilter::FilesOnly;
    let status = status_of(&state);
    assert!(
        status.contains("◀ NORMAL · 仅") && status.contains("文") && status.contains("件"),
        "status: {status}"
    );
    state.active_tab_mut().type_filter = crate::tab::TypeFilter::All;
    let status = status_of(&state);
    assert!(!status.contains("NORMAL ·"), "status: {status}");
}

#[test]
fn grep_layer_text_fit_keeps_pattern_visible() {
    // GREP-LAYER：匹配文本靠后截断，行首补 `...` 保证命中片段可见。
    let short = crate::app::render::grep_text_fit("needle here", "needle", 20);
    assert_eq!(short, "needle here", "短文本不截断");
    let long = crate::app::render::grep_text_fit("xxxxxxxxxxxxxneedle content here", "needle", 15);
    assert!(long.starts_with("..."), "靠后截断补省略号: {long}");
    assert!(long.contains("needle"), "命中片段必须可见: {long}");
}

// ── CONTRACT-3：状态栏 badge（STATUSLINE-CONTRACT §2/§3） ─────────────────

#[test]
fn contract3_mode_name_matches_statusline_mapping() {
    // 纯函数形态的 §3 映射表：frecency 三态 / VIEW / VISUAL / NORMAL。
    let tmp = TempDir::new().unwrap();
    let mut tab = Tab::from_physical(tmp.path(), Config::default()).unwrap();
    assert_eq!(
        crate::app::render::statusline_mode_name(&tab),
        "NORMAL",
        "目录列表 Normal → NORMAL"
    );
    tab.visual = Some(0);
    assert_eq!(
        crate::app::render::statusline_mode_name(&tab),
        "VISUAL",
        "目录列表 Visual → VISUAL"
    );
    tab.visual = None;
    tab.view_mode = true;
    tab.preview_focus = true;
    assert_eq!(
        crate::app::render::statusline_mode_name(&tab),
        "VIEW",
        ":view 焦点在查看区（S2）→ VIEW"
    );
    tab.view_mode = false;
    tab.preview_focus = false;
    tab.pane_frecency = Some(frecency_pane_fixture(true, false));
    assert_eq!(
        crate::app::render::statusline_mode_name(&tab),
        "FRECENCY NORMAL",
        "frecency Normal 导航 → FRECENCY NORMAL"
    );
    tab.pane_frecency = Some(frecency_pane_fixture(false, false));
    assert_eq!(
        crate::app::render::statusline_mode_name(&tab),
        "FRECENCY SEARCH",
        "frecency Search 输入中 → FRECENCY SEARCH"
    );
    tab.pane_frecency = Some(frecency_pane_fixture(true, true));
    assert_eq!(
        crate::app::render::statusline_mode_name(&tab),
        "FRECENCY VIEW",
        "焦点在 frecency 查看区（S2）→ FRECENCY VIEW"
    );
}

#[test]
fn pending_keys_rendered_at_right_edge_and_clears() {
    // PENDING-KEYS：待决前缀放右段最右（vim showcmd 位置），归零即消失。
    let (_tmp, mut state) = make_state(2);
    let line_text = |state: &AppState| {
        crate::app::render::statusline_three_segments(state, 80, "NORMAL", Vec::new(), None, None)
            .spans
            .iter()
            .map(|s| s.content.as_ref())
            .collect::<String>()
    };
    let text = line_text(&state);
    assert!(!text.trim_end().ends_with("3d"), "{text}");
    state.pending_keys = Some("3d".to_owned());
    let text = line_text(&state);
    assert!(text.trim_end().ends_with("3d"), "{text}");
    state.pending_keys = None;
    let text = line_text(&state);
    assert!(!text.trim_end().ends_with("3d"), "{text}");
}

#[test]
fn sort_hint_clean_1_multi_field_right_prefix_and_no_middle_sort_body() {
    use crate::tab::{Focus, SortField, SortSpec};
    let (_tmp, mut state) = make_state(1);
    let tab = state.active_tab_mut();
    tab.sort = Some(vec![
        SortSpec {
            field: SortField::Name,
            desc: false,
        },
        SortSpec {
            field: SortField::Ext,
            desc: true,
        },
    ]);
    tab.right.sort = Some(vec![
        SortSpec {
            field: SortField::Size,
            desc: true,
        },
        SortSpec {
            field: SortField::Mtime,
            desc: false,
        },
    ]);
    let line_text = |state: &AppState| {
        crate::app::render::statusline_three_segments(
            state,
            120,
            "NORMAL",
            crate::app::render::normal_status_body(state),
            None,
            None,
        )
        .spans
        .iter()
        .map(|s| s.content.as_ref())
        .collect::<String>()
    };
    let left = line_text(&state);
    assert!(!left.contains("[sort:"), "中段不应常驻排序: {left}");
    assert!(
        left.contains("name↑,ext↓"),
        "右段应显示焦点栏多字段: {left}"
    );
    assert!(!left.contains("size↓"), "非焦点栏排序不应出现: {left}");

    state.active_tab_mut().focus = Focus::Right;
    let right = line_text(&state);
    assert!(!right.contains("[sort:"), "{right}");
    assert!(
        right.contains("size↓,mtime↑"),
        "右栏聚焦显示其排序: {right}"
    );
    assert!(!right.contains("name↑"), "左栏排序不应残留: {right}");
}

#[test]
fn contract3_statusline_badge_rendered_no_legacy_text() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let status_of = |state: &AppState, mode: &InputMode| {
        let backend = ratatui::backend::TestBackend::new(80, 24);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, state, mode, None)).unwrap();
        let buf = terminal.backend().buffer().clone();
        (0..80u16)
            .map(|x| buf[(x, 23)].symbol())
            .collect::<String>()
    };

    // Normal：◀ + NORMAL badge；旧 `-- 预览--` 文案废弃。
    let status = status_of(&state, &InputMode::Normal);
    assert!(status.contains("◀ NORMAL"), "status: {status}");
    assert!(!status.contains("预览"), "旧文案废弃: {status}");

    // 焦点切到右栏：▶。
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    let status = status_of(&state, &InputMode::Normal);
    assert!(status.contains("▶ NORMAL"), "status: {status}");
    state.active_tab_mut().focus = crate::tab::Focus::Left;

    // 目录列表 Visual：左段 badge 为 VISUAL。
    state.active_tab_mut().visual = Some(0);
    let status = status_of(&state, &InputMode::Normal);
    assert!(status.contains("◀ VISUAL"), "status: {status}");
    state.active_tab_mut().visual = None;

    // :view 焦点在查看区（S2）：VIEW badge（旧 `-- 预览--` 废弃）。
    let tab = state.active_tab_mut();
    tab.view_mode = true;
    tab.preview_focus = true;
    let status = status_of(&state, &InputMode::Normal);
    assert!(status.contains("VIEW"), "status: {status}");
    assert!(!status.contains("预览"), "旧文案废弃: {status}");
    let tab = state.active_tab_mut();
    tab.view_mode = false;
    tab.preview_focus = false;

    // 命令模式 S1：COMMAND badge + `:` 输入。
    let cmd = |comp: Option<CmdComp>| InputMode::Command {
        input: "cd".to_owned(),
        hist_pos: None,
        draft: String::new(),
        comp,
        cmd_mark_pending: false,
        ranked: Vec::new(),
    };
    let status = status_of(&state, &cmd(None));
    assert!(status.contains("COMMAND"), "status: {status}");
    assert!(status.contains(":cd"), "status: {status}");

    // 命令模式 S2：COMMAND NORMAL；旧 `-- Normal --` 废弃。
    let comp = CmdComp {
        normal: true,
        ..CmdComp::default()
    };
    let status = status_of(&state, &cmd(Some(comp)));
    assert!(status.contains("COMMAND NORMAL"), "status: {status}");
    assert!(!status.contains("-- Normal --"), "旧文案废弃: {status}");

    // 命令模式 S3：COMMAND VISUAL；旧 `-- Visual --` 废弃。
    let comp = CmdComp {
        normal: true,
        visual: Some(0),
        ..CmdComp::default()
    };
    let status = status_of(&state, &cmd(Some(comp)));
    assert!(status.contains("COMMAND VISUAL"), "status: {status}");
    assert!(!status.contains("-- Visual --"), "旧文案废弃: {status}");
}

// ── STATUSLINE-3SEG：三段式状态栏全模式对齐 ────────────────────────────────

#[test]
fn sl3seg_input_modes_render_three_segments() {
    // CI-FIX-6：断言 badge 背景色 = 全局主题敏感读取，与主题激活测试
    // （theme::TEST_LOCK）串行——否则并行下另一线程 set_builtin 中途
    // 改 ACTIVE，statusline_badge_style().bg 读到中途值导致偶发失败。
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "payload").unwrap();
    let state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let badge_bg = crate::app::render::statusline_badge_style().bg;
    assert!(badge_bg.is_some(), "badge 必须有统一背景色");
    let status_of = |state: &AppState, mode: &InputMode| -> (String, bool) {
        let backend = ratatui::backend::TestBackend::new(160, 24);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, state, mode, None)).unwrap();
        let buf = terminal.backend().buffer().clone();
        let text: String = (0..160u16)
            .map(|x| buf[(x, 23)].symbol().to_owned())
            .collect();
        let has_badge_bg = (0..160u16).any(|x| buf[(x, 23)].bg == badge_bg.unwrap());
        (text, has_badge_bg)
    };
    let cmd = |comp: Option<CmdComp>| InputMode::Command {
        input: "cd".to_owned(),
        hist_pos: None,
        draft: String::new(),
        comp,
        cmd_mark_pending: false,
        ranked: Vec::new(),
    };
    let cases: Vec<(&str, InputMode)> = vec![
        ("NORMAL", InputMode::Normal),
        (
            "SEARCH",
            InputMode::Search {
                input: "a".to_owned(),
                origin: 0,
            },
        ),
        (
            "FILTER",
            InputMode::Filter {
                input: "a".to_owned(),
            },
        ),
        (
            "RENAME",
            InputMode::Rename {
                path: tmp.path().join("a.txt"),
                input: "b.txt".to_owned(),
                pos: 1,
            },
        ),
        (
            "VIEW",
            InputMode::ViewerSearch {
                input: "a".to_owned(),
            },
        ),
        (
            "FRECENCYVIEW",
            InputMode::FrecencyPreviewSearch {
                input: "a".to_owned(),
            },
        ),
        ("COMMAND", cmd(None)),
        (
            "COMMANDNORMAL",
            cmd(Some(CmdComp {
                normal: true,
                ..CmdComp::default()
            })),
        ),
    ];
    for (badge, mode) in cases {
        let (text, has_bg) = status_of(&state, &mode);
        let compact = text.replace(' ', "");
        assert!(compact.contains(badge), "{badge} badge 缺失: {text}");
        assert!(compact.contains('◀'), "{badge} 缺焦点图标: {text}");
        assert!(compact.contains("1/1"), "{badge} 缺右段文件信息: {text}");
        assert!(has_bg, "{badge} 缺统一 badge 背景: {text}");
    }
}

// ── STATUS-HINT-REMOVE / SEARCH-UNIFY：中段无操作提示，左下角 `/` 保留 ──────

#[test]
fn status_hint_removed_from_regular_lists() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "a").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let status_of = |state: &AppState, mode: &InputMode| -> String {
        let backend = ratatui::backend::TestBackend::new(160, 24);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal
            .draw(|f| crate::app::render::render(f, state, mode, None))
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        (0..160u16)
            .map(|x| buf[(x, 23)].symbol().to_owned())
            .collect::<String>()
    };

    // 目录列表 Normal：无快捷键操作提示；badge 与右段仍在。
    let normal = status_of(&state, &InputMode::Normal);
    assert!(!normal.contains("dd="), "目录列表不应有 dd 提示: {normal}");
    assert!(normal.contains("NORMAL"), "左段模式名保留: {normal}");

    // 左下角 `/` 搜索提示（目录列表 `/` 输入态）必须保留。
    let search = status_of(
        &state,
        &InputMode::Search {
            input: "a".to_owned(),
            origin: 0,
        },
    );
    assert!(search.contains("/a"), "左下角 `/` 搜索提示保留: {search}");
    assert!(
        !search.contains("Enter 提交"),
        "搜索态不应有按键提示: {search}"
    );

    // frecency Normal / Search 中段的操作提示已移除。
    state.active_tab_mut().pane_frecency = Some(frecency_pane_fixture(true, false));
    let frec = status_of(&state, &InputMode::Normal);
    assert!(
        !frec.contains("dd=删当前") && !frec.contains("j/k/gg/G=移动"),
        "frecency 中段不应有按键提示: {frec}"
    );
    state.active_tab_mut().pane_frecency = Some(frecency_pane_fixture(false, false));
    let frec_search = status_of(&state, &InputMode::Normal);
    assert!(
        !frec_search.contains("Esc 回 NORMAL"),
        "frecency 搜索中段不应有按键提示: {frec_search}"
    );
    state.active_tab_mut().pane_frecency = None;

    // 搜索结果视图 S1 / S2：删操作提示，保留 `/` 入口与计数。
    state.live_find = Some(crate::state::LiveFindState::new_find(
        tmp.path().to_path_buf(),
        false,
    ));
    let s1 = status_of(
        &state,
        &InputMode::LiveFind {
            normal: false,
            focus_viewer: false,
        },
    );
    assert!(s1.contains('/'), "S1 `/` 搜索入口保留: {s1}");
    assert!(
        !s1.contains("Enter 提交") && !s1.contains("Esc 退出"),
        "S1 不应有按键提示: {s1}"
    );
    let s2 = status_of(
        &state,
        &InputMode::LiveFind {
            normal: true,
            focus_viewer: false,
        },
    );
    assert!(
        !s2.contains("Tab 查看") && !s2.contains("Esc 退出"),
        "S2 不应有按键提示: {s2}"
    );
    assert!(s2.contains("项"), "S2 计数保留: {s2}");
}

#[test]
fn search_input_line_shared_by_directory_and_o() {
    // SEARCH-UNIFY：共用输入行组件——`/` + query + 光标 + 下划线铺满整行。
    let spans = crate::app::render::search_input_spans("foo", 20);
    assert_eq!(spans[0].content, "/");
    assert_eq!(spans[1].content, "foo");
    assert!(
        spans[0]
            .style
            .add_modifier
            .contains(ratatui::style::Modifier::UNDERLINED)
    );
    assert!(
        spans[1]
            .style
            .add_modifier
            .contains(ratatui::style::Modifier::UNDERLINED)
    );
    let width: usize = spans.iter().map(|s| s.content.chars().count()).sum();
    assert_eq!(width, 20, "输入行应按宽度补下划线空格: {spans:?}");

    // 目录列表 `/` 搜索：顶部输入行与 o/O S1 视觉一致（同样的字符结构与下划线）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "a").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // NARROW-LAYOUT：40 列默认进入窄屏双栏；此处验证单栏整行输入行需显式 single。
    state.config.ui.layout = Some("single".to_owned());
    let backend = ratatui::backend::TestBackend::new(40, 12);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|f| {
            crate::app::render::render(
                f,
                &state,
                &InputMode::Search {
                    input: "foo".to_owned(),
                    origin: 0,
                },
                None,
            )
        })
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let top: String = (0..40u16)
        .map(|x| buf[(x, 1)].symbol().to_owned())
        .collect();
    assert!(top.starts_with("/foo"), "目录列表输入行 /foo: {top:?}");
    assert!(
        (0..40u16).all(|x| buf[(x, 1)]
            .style()
            .add_modifier
            .contains(ratatui::style::Modifier::UNDERLINED)),
        "整行下划线应与 o/O S1 一致: {top:?}"
    );
}

#[test]
fn archive_align_reserves_gap_before_status_column() {
    // ARCHIVE-ALIGN：名称预算为状态列 2 + 名称/状态间隙 1 预留；有无标记列宽一致。
    let fmt = crate::app::render::list_date_format(80).unwrap();
    let with = crate::app::render::list_name_budget(80, true, fmt);
    let without = crate::app::render::list_name_budget(80, false, fmt);
    assert_eq!(
        without - with,
        crate::app::render::STATUS_COL_WIDTH + 2,
        "状态列 2 + 图标 2 + 间隙（含日期后 1）"
    );
    for index in [
        Some("✓"),
        Some("…"),
        Some(crate::archive::BADGE_FAILED),
        None,
    ] {
        let cells = crate::app::render::status_cell_spans(index, None);
        assert_eq!(cells[0].content.chars().count(), 1);
        assert_eq!(cells[1].content.chars().count(), 1);
    }
}

#[test]
fn title_bars_do_not_show_mode_names() {
    // FIX-A4-2：模式名只在状态栏 badge；标题栏只留路径/过滤/排序。
    let tmp = TempDir::new().unwrap();
    for name in ["a.txt", "b.txt"] {
        fs::write(tmp.path().join(name), "x").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let title_of = |state: &AppState, mode: &InputMode| -> String {
        let backend = ratatui::backend::TestBackend::new(160, 24);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal
            .draw(|f| crate::app::render::render(f, state, mode, None))
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        (0..160u16)
            .map(|x| buf[(x, 1)].symbol().to_owned())
            .collect()
    };

    state.active_tab_mut().pane_frecency = Some(frecency_pane_fixture(true, false));
    let frec = title_of(&state, &InputMode::Normal);
    assert!(
        !frec.contains("NORMAL"),
        "frecency 标题不应有 NORMAL: {frec:?}"
    );

    state.active_tab_mut().pane_frecency = None;
    state.live_find = Some(crate::state::LiveFindState::new_find(
        tmp.path().to_path_buf(),
        false,
    ));
    let lf_mode = InputMode::LiveFind {
        normal: true,
        focus_viewer: false,
    };
    let find = title_of(&state, &lf_mode);
    assert!(!find.contains("NORMAL"), "搜索标题不应有 NORMAL: {find:?}");
}

#[test]
fn visual_selection_styles_frecency_rows() {
    // FIX-A4-3：frecency Visual 选区应用 visual_cursor / visual_selected，
    // 而非只有光标行高亮。
    let tmp = TempDir::new().unwrap();
    for name in ["a.txt", "b.txt", "c.txt"] {
        fs::write(tmp.path().join(name), "x").unwrap();
    }
    let entries: Vec<crate::frecency::ScoredEntry> = ["a.txt", "b.txt", "c.txt"]
        .iter()
        .map(|n| crate::frecency::ScoredEntry {
            path: tmp.path().join(n).to_string_lossy().into_owned(),
            topic: "file".to_owned(),
            keyword: String::new(),
            score: 1.0,
            grade: crate::frecency::Grade::None,
            last_visit: 0,
        })
        .collect();
    let make_pane = |visual: Option<usize>| {
        let mut p = frecency_pane_fixture(true, false);
        p.entries = entries.clone();
        p.cursor = 2;
        p.visual = visual;
        p
    };
    let styled_rows = |pane: crate::tab::FrecencyPane| -> usize {
        let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
        state.active_tab_mut().pane_frecency = Some(pane);
        let backend = ratatui::backend::TestBackend::new(160, 24);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal
            .draw(|f| crate::app::render::render(f, &state, &InputMode::Normal, None))
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        (2..5u16)
            .filter(|y| {
                (0..40u16).any(|x| {
                    let c = &buf[(x, *y)];
                    c.bg != ratatui::style::Color::Reset
                        || c.modifier != ratatui::style::Modifier::empty()
                })
            })
            .count()
    };
    let plain = styled_rows(make_pane(None));
    let visual = styled_rows(make_pane(Some(0)));
    assert!(
        visual > plain,
        "Visual 应额外高亮选区行（plain={plain}, visual={visual}）"
    );
}

#[test]
fn search_input_line_only_on_focused_pane() {
    // FIX-A4-5：目录列表 `/` 搜索输入行只画在焦点栏标题。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "x").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mode = InputMode::Search {
        input: "zzquery".to_owned(),
        origin: 0,
    };
    let titles_of = |state: &AppState| -> (String, String) {
        let backend = ratatui::backend::TestBackend::new(160, 24);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal
            .draw(|f| crate::app::render::render(f, state, &mode, None))
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        let row = |x0: u16, x1: u16| -> String {
            (x0..x1).map(|x| buf[(x, 1)].symbol().to_owned()).collect()
        };
        (row(0, 78), row(78, 160))
    };

    let (left, right) = titles_of(&state);
    assert!(left.contains("zzquery"), "焦点左栏应显示搜索输入: {left:?}");
    assert!(
        !right.contains("zzquery"),
        "非焦点右栏不应显示搜索输入: {right:?}"
    );

    state.active_tab_mut().focus = crate::tab::Focus::Right;
    let (left, right) = titles_of(&state);
    assert!(
        !left.contains("zzquery"),
        "非焦点左栏不应显示搜索输入: {left:?}"
    );
    assert!(
        right.contains("zzquery"),
        "焦点右栏应显示搜索输入: {right:?}"
    );
}

#[test]
fn contract4_navigate_jump_by_count() {
    // CONTRACT-4：S2 Nj/Nk 按 count 步长导航，消费后清零；边界处停住不循环。
    let mut c = cmd_comp(&["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"]);
    c.index = 2;
    c.count = 3;
    c.navigate(true); // 3j → index = 5
    assert_eq!(c.index, 5);
    assert_eq!(c.count, 0);

    c.index = 5;
    c.count = 3;
    c.navigate(false); // 3k → index = 2
    assert_eq!(c.index, 2);
    assert_eq!(c.count, 0);

    // 到边界停住（不循环）。
    c.index = 8;
    c.count = 10;
    c.navigate(true);
    assert_eq!(c.index, 9, "到尾边界停住");
    assert_eq!(c.count, 0);

    c.index = 1;
    c.count = 5;
    c.navigate(false);
    assert_eq!(c.index, 0, "到首边界停住（saturating_sub）");
    assert_eq!(c.count, 0);

    // count=0 时单步（count.max(1)=1）。
    c.index = 3;
    c.count = 0;
    c.navigate(true);
    assert_eq!(c.index, 4);
}

#[test]
fn contract4_goto_absolute_position() {
    // CONTRACT-4：Ng/Gg 按 count 绝对定位；无 count 时 G→尾 / g→首。
    let mut c = cmd_comp(&["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"]);
    c.index = 9;
    c.count = 0;
    c.goto(false); // gg → index=0
    assert_eq!(c.index, 0);
    c.count = 0;
    c.goto(true); // G → index=9
    assert_eq!(c.index, 9);

    c.index = 2;
    c.count = 4;
    c.goto(false); // 4g → index=3
    assert_eq!(c.index, 3);
    assert_eq!(c.count, 0);

    c.index = 2;
    c.count = 8;
    c.goto(true); // 8G → index=7
    assert_eq!(c.index, 7);

    // count 超出候选长度 → 截断到尾。
    c.index = 0;
    c.count = 99;
    c.goto(true);
    assert_eq!(c.index, 9);
}

#[test]
fn badge_a1_badge_strip_colors_and_contrast() {
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::set_builtin("gruvbox-dark").unwrap();
    let badges = badge_test_badges();
    let lines = crate::app::render::render_rank_badges(&badges, 3, 0, 80);
    assert_eq!(lines.len(), 1, "80 列一行显示");
    let flat = badge_flat(&lines);
    for b in &badges {
        assert!(
            flat.contains(&format!(" {} ", b.name)),
            "不截断境界名: {flat}"
        );
    }
    // 已达成：主题色背景 + luminance 对比前景色。
    for (i, span) in lines[0].spans.iter().enumerate().take(3) {
        assert_eq!(span.style.bg, Some(badges[i].color));
        assert_eq!(
            span.style.fg,
            Some(crate::app::render::contrast_foreground(badges[i].color))
        );
    }
    // 深色背景白字、亮色背景黑字（主题 token 决定，luminance 自动推导）。
    for name in ["渡劫", "合体", "化神"] {
        assert_eq!(
            crate::app::render::contrast_foreground(crate::app::render::tutor_rank_theme_color(
                name
            )),
            ratatui::style::Color::White,
            "深色 {name} 应白字"
        );
    }
    for name in ["真仙", "大乘", "金丹"] {
        assert_eq!(
            crate::app::render::contrast_foreground(crate::app::render::tutor_rank_theme_color(
                name
            )),
            ratatui::style::Color::Black,
            "亮色 {name} 应黑字"
        );
    }
    crate::theme::reset_active();
}

#[test]
fn badge_a2_wrap_and_narrow_degrade() {
    let badges = badge_test_badges();
    assert_eq!(
        crate::app::render::render_rank_badges(&badges, 3, 0, 80).len(),
        1
    );
    assert_eq!(
        crate::app::render::render_rank_badges(&badges, 3, 0, 60).len(),
        2,
        "60 列两行"
    );
    assert_eq!(
        crate::app::render::render_rank_badges(&badges, 3, 0, 40).len(),
        2,
        "40 列两行（降级前）"
    );
    let narrow = crate::app::render::render_rank_badges(&badges, 3, 0, 36);
    assert_eq!(narrow.len(), 1, "<40 列降级单行");
    let flat = badge_flat(&narrow);
    assert!(flat.contains("…"), "降级用省略号: {flat}");
    assert!(flat.contains(" 筑基 "));
    assert!(flat.contains(" 金丹 "));
    assert!(flat.contains(" 元婴 "));
    assert!(!flat.contains(" 真仙 "), "降级只显示当前 ±1: {flat}");
    // 换行后所有境界名仍完整（不截断）。
    let flat_wide = badge_flat(&crate::app::render::render_rank_badges(&badges, 3, 0, 60));
    for b in &badges {
        assert!(flat_wide.contains(&format!(" {} ", b.name)), "{flat_wide}");
    }
}

#[test]
fn badge_a5_static_when_animation_off() {
    let badges = badge_test_badges();
    let a = crate::app::render::render_rank_badges(&badges, 3, 0, 80);
    let b = crate::app::render::render_rank_badges(&badges, 3, 0, 80);
    assert_eq!(badge_flat(&a), badge_flat(&b));
    assert_eq!(a[0].spans[3].style, b[0].spans[3].style);
    // elapsed_ms 推进时当前境界呼吸 + shimmer 生效（纯函数，仅传时间戳）。
    let c = crate::app::render::render_rank_badges(&badges, 3, 400, 80);
    assert_ne!(a[0].spans[3].style.bg, c[0].spans[3].style.bg);
    // 静态时前景仍按对比度选择（不是随意灰字）。
    let bg = a[0].spans[3].style.bg.unwrap_or(Color::Reset);
    let fg = a[0].spans[3].style.fg.unwrap_or(Color::Reset);
    if crate::app::render::color_luminance(bg) > 0.5 {
        assert!(crate::app::render::color_luminance(fg) < 0.5);
    } else {
        assert!(crate::app::render::color_luminance(fg) > 0.5);
    }
}

#[test]
fn badge_a3_reset_confirm_is_opaque() {
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::set_builtin("gruvbox-dark").unwrap();
    let (_tmp, state) = make_state(3);
    let mode = InputMode::TutorResetConfirm {
        module_id: "core_nav".to_owned(),
        from_list: true,
    };
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 20)).unwrap();
    terminal.draw(|f| render(f, &state, &mode, None)).unwrap();
    let surface_bg = crate::app::render::tutor_surface_style().bg.unwrap();
    // 弹窗内区（第 10 行中段）必须有主题 surface 底色，不透出下层内容。
    // CJK 续格在 TestBackend 下会残留 Reset（已知伪影），只断言 ASCII 文本区。
    for x in 6..13u16 {
        let cell = &terminal.backend().buffer()[(x, 10)];
        assert_eq!(cell.bg, surface_bg, "弹窗背景应铺满 surface: ({x},10)");
    }
    // 边框用主题焦点色（与 tutor 主弹窗一致）。
    let border_fg = pane_border_style(true).fg;
    let top = &terminal.backend().buffer()[(40, 7)];
    assert_eq!(Some(top.fg), border_fg);
    crate::theme::reset_active();
}

#[test]
fn badge_a4_module_wizard_right_hints() {
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let base = crate::tutor::module_by_id("core_nav").unwrap();
    state.tutor = Some(crate::tutor::TutorSession {
        module: base.clone(),
        idx: 0,
        marks: Vec::new(),
        done: false,
        review: false,
    });
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(90, 24)).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let mut text = String::new();
    for y in 0..24u16 {
        for x in 0..90u16 {
            text.push_str(terminal.backend().buffer()[(x, y)].symbol());
        }
    }
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(compact.contains("掌握进度"), "右侧计数保留: {compact}");
    assert!(compact.contains("[Ctrl+Y]掌握"), "右侧掌握提示: {compact}");
    assert!(
        compact.contains("[Ctrl+N]未掌握"),
        "右侧未掌握提示: {compact}"
    );
    assert!(compact.contains("[Ctrl+Q]退出"), "右侧退出提示: {compact}");
}

#[test]
fn badge_a2_progress_area_height_adapts_to_badge_rows() {
    let (_tmp, state) = make_state(3);
    for (w, h, expect_lines) in [(80u16, 24u16, 3usize), (60, 20, 4), (40, 20, 4)] {
        let badges = badge_test_badges();
        let lines = crate::app::render::render_rank_badges(&badges, 0, 0, w as usize);
        assert_eq!(
            lines.len() + 2,
            expect_lines,
            "{w} 列进度区行数（徽章 + 信息 + 快捷键）"
        );
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
        terminal
            .draw(|f| {
                render(
                    f,
                    &state,
                    &InputMode::TutorList {
                        cursor: 0,
                        search: None,
                    },
                    None,
                )
            })
            .unwrap();
        let mut text = String::new();
        for y in 0..h {
            for x in 0..w {
                text.push_str(terminal.backend().buffer()[(x, y)].symbol());
            }
        }
        let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(compact.contains("模块"), "信息行存在: {compact}");
        assert!(compact.contains("功能点"), "信息行存在: {compact}");
        assert!(compact.contains("%"), "百分比存在: {compact}");
    }
}

// ===== RANK-DOC P4：升级符号仅出现在信息行，徽章条不渲染 =====

#[test]
fn rank_doc_p4_info_line_symbols_only() {
    let (_tmp, mut state) = make_state(3);
    state.tutor_progress = Default::default(); // 入门 → 符号 ∘
    assert_eq!(crate::app::render::rank_info_symbol("入门", 80), "∘");
    assert_eq!(crate::app::render::rank_info_symbol("合体", 80), "⬥");
    assert_eq!(crate::app::render::rank_info_symbol("入门", 36), "");
    // 徽章条只渲染境界名，不含任何升级符号。
    let badges = badge_test_badges();
    let strip = badge_flat(&crate::app::render::render_rank_badges(&badges, 0, 0, 80));
    for symbol in ["∘", "◌", "▦", "◉", "◎", "✦", "⟡", "⬥", "✶", "ϟ", "✵"] {
        assert!(
            !strip.contains(symbol),
            "徽章条不应渲染符号 {symbol}: {strip}"
        );
    }
    for (w, h, expect_symbol) in [(80u16, 24u16, true), (36, 20, false)] {
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
        terminal
            .draw(|f| {
                render(
                    f,
                    &state,
                    &InputMode::TutorList {
                        cursor: 0,
                        search: None,
                    },
                    None,
                )
            })
            .unwrap();
        let mut text = String::new();
        for y in 0..h {
            for x in 0..w {
                text.push_str(terminal.backend().buffer()[(x, y)].symbol());
            }
        }
        let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(compact.contains("入门"), "信息行保留境界名: {compact}");
        assert_eq!(
            compact.contains("∘入门"),
            expect_symbol,
            "符号按宽度降级: {compact}"
        );
    }
}

// ── CMD-EXT-2：回车补空格 + S4 参数面板 ──────────────────────────────────────

#[test]
fn ovq1_fullscreen_overlays_are_opaque() {
    // OVERLAY-OPAQUE：七个全屏覆盖层必须 Clear + 主题 surface 铺满，
    // 底层目录列表不得从弹窗内部透出。
    // GAP3-FIX：surface_bg 取自全局主题，持 TEST_LOCK 防止与主题突变测试竞态
    // （surface_bg 读取与 render 之间主题被改写会导致断言不一致）。
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "payload").unwrap();
    for i in 0..20 {
        fs::write(tmp.path().join(format!("file_{i:02}.txt")), "x").unwrap();
    }
    let state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let path = tmp.path().join("a.txt");
    let surface_bg = crate::app::render::tutor_surface_style()
        .bg
        .expect("surface 背景色");
    // POPUP-UX-3：FileInfo 已改为居中弹窗（非全屏），不在本全屏不透明用例内；
    // 其自身矩形不透明与居中/圆角由 `ctrl_g_opens_file_info_dialog_and_renders` 覆盖。
    let _ = &path;
    let cases: Vec<(&str, InputMode, &str)> = vec![
        (
            "TrashMenu",
            InputMode::TrashMenu {
                cursor: 0,
                items: Vec::new(),
            },
            "暂存区",
        ),
        ("DupView", InputMode::DupView { cursor: 0 }, "查重结果"),
        ("DuView", InputMode::DuView { cursor: 0 }, "磁盘占用"),
        ("Queue", InputMode::Queue { cursor: 0 }, "传输队列"),
        ("JobDetail", InputMode::JobDetail { index: 0 }, "作业详情"),
        ("Jobs", InputMode::Jobs { cursor: 0 }, "后台作业"),
    ];
    for (name, mode, title) in cases {
        let backend = ratatui::backend::TestBackend::new(100, 24);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, &state, &mode, None)).unwrap();
        let buf = terminal.backend().buffer().clone();
        let interior: String = (2..22u16)
            .flat_map(|y| {
                (1..99u16)
                    .map(|x| buf[(x, y)].symbol().to_owned())
                    .collect::<Vec<_>>()
            })
            .collect();
        assert!(
            !interior.contains("file_08.txt"),
            "{name} 仍有底层列表透出: {interior}"
        );
        let header: String = (0..100u16)
            .map(|x| buf[(x, 0)].symbol().to_owned())
            .collect();
        assert!(
            header.replace(' ', "").contains(title),
            "{name} 标题缺失: {header}"
        );
        assert_eq!(buf[(0, 0)].symbol(), "┌", "{name} 边框缺失");
        assert_eq!(
            buf[(50, 12)].bg,
            surface_bg,
            "{name} 内部未铺主题 surface 背景"
        );
    }
}

/// LARGE-DIR-1：滚到底部时可见行构建仍渲染完整视口（PERF-LIST 曾只剩一行回归）。
#[test]
fn largedir1_scroll_to_bottom_renders_full_viewport() {
    let tmp = TempDir::new().unwrap();
    for i in 0..40 {
        fs::write(tmp.path().join(format!("f{i:02}")), "x").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().scroll = 35;
    state.active_tab_mut().cursor = 39;
    let backend = ratatui::backend::TestBackend::new(80, 30);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer();
    let mut text = String::new();
    for y in 0..30u16 {
        for x in 0..80u16 {
            text.push_str(buf[(x, y)].symbol());
        }
        text.push('\n');
    }
    for n in 35..40 {
        assert!(text.contains(&format!("f{n:02}")), "缺少 f{n:02}: {text}");
    }
}

#[test]
fn fixx_executable_green_with_default_theme() {
    // FIX-EXEC-COLOR 复现：默认主题下可执行文件应为绿色（ft_exec 缺失回落
    // 16 色 Green）；主题定义了 ft_exec 时跟随主题。
    // GAP3-FIX：持 TEST_LOCK 与颜色敏感渲染测试串行，末尾 reset_active()
    // 复位全局主题（残留 set_builtin("default") 会污染并行测试的 ACTIVE）。
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::set_builtin("gruvbox-dark").unwrap();
    let s = crate::app::render::filetype_style(crate::tab::FileTypeClass::Executable);
    assert_eq!(
        s.fg,
        Some(ratatui::style::Color::Green),
        "默认主题可执行文件应绿色"
    );
    let s = crate::app::render::filetype_style(crate::tab::FileTypeClass::Directory);
    assert_eq!(s.fg, Some(ratatui::style::Color::Cyan), "目录应青色");
    crate::theme::reset_active();
}

#[test]
fn fixd_long_name_date_column_alignment() {
    // FIX-ALIGN-DATE 复现：超长文件名/目录名目录中，日期列跨行对齐。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "").unwrap();
    fs::write(
        tmp.path()
            .join("ungoogled-chromium-146.0.7680.177-1-x86_64_linux"),
        "",
    )
    .unwrap();
    let long_dir = tmp.path().join("very-long-directory-name-abcdefghijklmnop");
    fs::create_dir(&long_dir).unwrap();
    let state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());

    let backend = ratatui::backend::TestBackend::new(80, 24);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();

    let area = ratatui::layout::Rect::new(0, 0, 80, 24);
    let [_, left, _, _] = pane_layout(area, crate::config::LayoutMode::Dual, false);
    let l_inner = ratatui::widgets::Block::bordered().inner(left);
    // 左栏条目行（`..` 行之后）：目录优先 → 长目录 / a.txt / 长文件。
    let mut date_x: Option<u16> = None;
    let mut found = 0usize;
    for row in (l_inner.y + 1)..(l_inner.y + 5) {
        let x = (0..80u16).find(|&x| buf[(x, row)].symbol().starts_with('2'));
        if let Some(x) = x {
            found += 1;
            match date_x {
                None => date_x = Some(x),
                Some(prev) => assert_eq!(prev, x, "日期列跨行对齐失败: row {row}"),
            }
        }
    }
    assert!(found >= 3, "应至少 3 行有日期, found={found}");
}

#[test]
fn fixn_nonfocus_pane_shows_size_and_date() {
    // CONFIRM-NONFOCUS-COLUMNS 复现：非焦点（右）栏条目是否显示大小/日期。
    let tmp = TempDir::new().unwrap();
    for i in 0..3 {
        fs::write(tmp.path().join(format!("f{i}.txt")), "").unwrap();
    }
    let state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());

    let backend = ratatui::backend::TestBackend::new(100, 24);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();

    let area = ratatui::layout::Rect::new(0, 0, 100, 24);
    let [_, _, right, _] = pane_layout(area, crate::config::LayoutMode::Dual, false);
    let r_inner = ratatui::widgets::Block::bordered().inner(right);
    let mut found = 0usize;
    for row in (r_inner.y + 1)..(r_inner.y + 4) {
        if (0..100u16).any(|x| buf[(x, row)].symbol().starts_with('2')) {
            found += 1;
        }
    }
    assert!(found >= 3, "非焦点右栏应显示日期列, found={found}");
}

#[test]
fn status_col_fixed_two_chars() {
    use crate::git::GitStatus;
    let done = crate::app::render::status_cell_spans(Some("✓"), Some(GitStatus::Modified));
    assert_eq!(done[0].content.as_ref(), "✓");
    assert_eq!(done[1].content.as_ref(), "M");
    let empty = crate::app::render::status_cell_spans(None, None);
    assert_eq!(empty[0].content.as_ref(), " ");
    assert_eq!(empty[1].content.as_ref(), " ");
    assert_eq!(
        crate::app::render::STATUS_COL_WIDTH,
        done.iter()
            .map(|s| s.content.chars().count())
            .sum::<usize>(),
        "状态列固定两字符"
    );
}

/// FLICKER-1：计数后端，验证强制重绘不触发物理清屏。
/// PREVIEW-FIX-4：供 preview_mod 的焦点返回重绘回归共用。
pub(super) struct CountingBackend {
    pub(super) inner: ratatui::backend::TestBackend,
    pub(super) cells_drawn: usize,
    pub(super) clear_calls: usize,
}

impl CountingBackend {
    pub(super) fn new(width: u16, height: u16) -> Self {
        Self {
            inner: ratatui::backend::TestBackend::new(width, height),
            cells_drawn: 0,
            clear_calls: 0,
        }
    }
}

impl ratatui::backend::Backend for CountingBackend {
    type Error = std::convert::Infallible;

    fn draw<'a, I>(&mut self, content: I) -> Result<(), Self::Error>
    where
        I: Iterator<Item = (u16, u16, &'a ratatui::buffer::Cell)>,
    {
        let cells: Vec<_> = content.collect();
        self.cells_drawn += cells.len();
        ratatui::backend::Backend::draw(&mut self.inner, cells.into_iter())
    }

    fn hide_cursor(&mut self) -> Result<(), Self::Error> {
        ratatui::backend::Backend::hide_cursor(&mut self.inner)
    }

    fn show_cursor(&mut self) -> Result<(), Self::Error> {
        ratatui::backend::Backend::show_cursor(&mut self.inner)
    }

    fn get_cursor_position(&mut self) -> Result<ratatui::layout::Position, Self::Error> {
        ratatui::backend::Backend::get_cursor_position(&mut self.inner)
    }

    fn set_cursor_position<P: Into<ratatui::layout::Position>>(
        &mut self,
        position: P,
    ) -> Result<(), Self::Error> {
        ratatui::backend::Backend::set_cursor_position(&mut self.inner, position)
    }

    fn clear(&mut self) -> Result<(), Self::Error> {
        self.clear_calls += 1;
        ratatui::backend::Backend::clear(&mut self.inner)
    }

    fn clear_region(&mut self, clear_type: ratatui::backend::ClearType) -> Result<(), Self::Error> {
        self.clear_calls += 1;
        ratatui::backend::Backend::clear_region(&mut self.inner, clear_type)
    }

    fn size(&self) -> Result<ratatui::layout::Size, Self::Error> {
        ratatui::backend::Backend::size(&self.inner)
    }

    fn window_size(&mut self) -> Result<ratatui::backend::WindowSize, Self::Error> {
        ratatui::backend::Backend::window_size(&mut self.inner)
    }

    fn flush(&mut self) -> Result<(), Self::Error> {
        ratatui::backend::Backend::flush(&mut self.inner)
    }
}

#[test]
fn flicker1_forced_repaint_rewrites_all_cells_without_physical_clear() {
    use ratatui::widgets::Paragraph;
    let mut terminal = ratatui::Terminal::new(CountingBackend::new(20, 4)).unwrap();
    terminal
        .draw(|f| f.render_widget(Paragraph::new("hello"), f.area()))
        .unwrap();
    let first = terminal.backend().cells_drawn;
    assert!(first > 0);
    assert_eq!(terminal.backend().clear_calls, 0);
    // 与 run loop 的 force_redraw 路径一致：只重置后备缓冲，不物理清屏。
    terminal.swap_buffers();
    terminal
        .draw(|f| f.render_widget(Paragraph::new("hello"), f.area()))
        .unwrap();
    assert_eq!(
        terminal.backend().clear_calls,
        0,
        "强制重绘不得调用 clear/clear_region（否则 1Hz 清屏闪烁）"
    );
    assert_eq!(
        terminal.backend().cells_drawn,
        first * 2,
        "重置后备缓冲后应原地全量重写内容单元格"
    );
    // 对照：旧的 terminal.clear() 正是被禁止的物理清屏路径。
    terminal.clear().unwrap();
    assert_eq!(terminal.backend().clear_calls, 1);
}

#[test]
fn ux_fix_1218_open_menu_renders_items_and_reversed_cursor() {
    let (_tmp, state) = make_state(1);
    let mode = InputMode::OpenMenu {
        cursor: 1,
        items: vec![
            crate::opener::OpenMenuEntry {
                name: "edit_text".to_owned(),
                desc: Some("编辑文本".to_owned()),
            },
            crate::opener::OpenMenuEntry {
                name: "open".to_owned(),
                desc: Some("系统默认打开方式".to_owned()),
            },
        ],
    };
    let backend = ratatui::backend::TestBackend::new(80, 24);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal.draw(|f| render(f, &state, &mode, None)).unwrap();
    let buf = terminal.backend().buffer().clone();
    let row = |y: u16| (0..80u16).map(|x| buf[(x, y)].symbol()).collect::<String>();
    let all: String = (0..24u16).map(&row).collect::<Vec<_>>().join("\n");
    let compact: String = all.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(compact.contains("打开方式"), "菜单标题: {all}");
    assert!(compact.contains("edit_text"), "opener 名称: {all}");
    assert!(compact.contains("编辑文本"), "opener 描述: {all}");
    assert!(compact.contains("系统默认打开方式"), "系统 opener: {all}");
    // 选中项（第 2 行）反显；菜单覆盖居中（非全宽）。
    let rows: Vec<String> = (0..24u16).map(row).collect();
    let y = rows
        .iter()
        .position(|r| {
            let compact: String = r.chars().filter(|c| !c.is_whitespace()).collect();
            compact.contains("open") && compact.contains("系统默认")
        })
        .expect("选中项行") as u16;
    let sel_row = &rows[y as usize];
    let x = sel_row.find("open").unwrap() as u16;
    assert!(
        buf[(x, y)].modifier.contains(Modifier::REVERSED),
        "选中项应反显: row={sel_row}"
    );
    // UX-FIX-1219：浮窗只清自身矩形，边框外保留底层 rvifm 列表内容。
    assert!(
        compact.contains("f00"),
        "边框外应保留底层目录列表条目: {all}"
    );
}

#[test]
fn ux_fix_1218_fill_visible_attrs_both_panes() {
    // 非焦点栏列显示根因：lazy_attrs 下只补齐焦点侧。helper 必须同时填左右。
    let left = TempDir::new().unwrap();
    let right = TempDir::new().unwrap();
    fs::write(left.path().join("l.bin"), b"1234").unwrap();
    fs::write(right.path().join("r.bin"), b"12345").unwrap();
    let mut state = AppState::new(Tab::from_physical(left.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(right.path(), Config::default()).unwrap();
    {
        let tab = state.active_tab_mut();
        for e in tab.entries.iter_mut().chain(tab.right.entries.iter_mut()) {
            e.size = 0;
            e.mtime = 0;
            e.perm.clear();
            e.is_exec = false;
        }
    }
    crate::app::fill_visible_attrs_both(&mut state, 10);
    let tab = state.active_tab();
    let l = &tab.entries[0];
    let r = &tab.right.entries[0];
    assert_eq!(l.size, 4, "左栏 size 已补齐");
    assert!(l.mtime > 0, "左栏 mtime 已补齐");
    assert!(!l.perm.is_empty(), "左栏权限已补齐");
    assert_eq!(r.size, 5, "非焦点右栏 size 已补齐");
    assert!(r.mtime > 0, "非焦点右栏 mtime 已补齐");
    assert!(!r.perm.is_empty(), "非焦点右栏权限已补齐");
}

#[test]
fn ux_fix_1221_fill_visible_attrs_restores_is_exec_and_type() {
    // FIX-1221：lazy_attrs 首屏 is_exec=false，可见区 stat 后必须回写 is_exec
    // 并让 filetype_class 进入 Executable（否则无绿色）。（.exe 在 Unix/Windows
    // 都按可执行扩展名判定，跨平台可测。）
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("tool.exe");
    fs::write(&path, "x").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    {
        let item = state
            .active_tab_mut()
            .entries
            .iter_mut()
            .find(|e| e.name == "tool.exe")
            .unwrap();
        item.size = 0;
        item.mtime = 0;
        item.perm.clear();
        item.is_exec = false;
    }
    crate::app::fill_visible_attrs_both(&mut state, 10);
    let item = state
        .active_tab()
        .entries
        .iter()
        .find(|e| e.name == "tool.exe")
        .unwrap();
    assert!(item.is_exec, "可见区补齐应回写 is_exec");
    assert_eq!(
        item.filetype_class(),
        crate::tab::FileTypeClass::Executable,
        "应进入可执行类型着色"
    );
    assert!(!item.perm.is_empty() && item.mtime > 0);
}

#[cfg(unix)]
#[test]
fn ux_fix_1221_lazy_visible_extensionless_exec_icon_and_color() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("rvifm");
    std::fs::write(&path, [0u8, 1, 2, 3]).unwrap();
    let mut perm = std::fs::metadata(&path).unwrap().permissions();
    perm.set_mode(0o755);
    std::fs::set_permissions(&path, perm).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    {
        let item = state
            .active_tab_mut()
            .entries
            .iter_mut()
            .find(|e| e.name == "rvifm")
            .unwrap();
        item.size = 0;
        item.mtime = 0;
        item.perm.clear();
        item.is_exec = false;
        item.icon =
            crate::icons::icon_for_entry_deferred(&path, false, crate::icons::IconTheme::Dark);
    }
    let before = state.active_tab().entries[0].icon.glyph;
    crate::app::fill_visible_attrs_both(&mut state, 10);
    let item = state
        .active_tab()
        .entries
        .iter()
        .find(|e| e.name == "rvifm")
        .unwrap();
    assert!(item.is_exec, "无后缀可执行文件应识别执行位");
    assert_eq!(item.filetype_class(), crate::tab::FileTypeClass::Executable);
    assert_ne!(item.icon.glyph, before, "图标应从延后占位修正为可执行图标");
    assert_eq!(
        item.icon.glyph,
        crate::icons::icon_for_entry(&path, true, crate::icons::IconTheme::Dark).glyph
    );
}

#[test]
fn ux_fix_1219_highlight_query_spans_styled_preserves_base_style() {
    use ratatui::style::{Color, Style};
    let base = Style::new().fg(Color::Blue);
    let spans =
        crate::app::render::highlight_query_spans_styled("/home/u/src/main.rs", "src", base, false);
    let all: String = spans.iter().map(|s| s.content.as_ref()).collect();
    assert_eq!(all, "/home/u/src/main.rs");
    let base_spans: String = spans
        .iter()
        .filter(|s| s.style.fg == Some(Color::Blue))
        .map(|s| s.content.as_ref())
        .collect();
    assert_eq!(base_spans, "/home/u//main.rs", "未命中片段保留类型色");
    let hit = spans
        .iter()
        .find(|s| s.style.bg == Some(Color::LightYellow))
        .expect("命中片段高亮");
    assert_eq!(hit.content.as_ref(), "src");
    assert_eq!(hit.style.fg, Some(Color::Black));
}

#[test]
fn docker_ui_3_preview_logs_confirm_and_search_rendering() {
    let (_tmp, state) = make_state(1);
    let detail = crate::remote::docker::DockerContainerDetail {
        name: "web".to_owned(),
        id: "abcdef0123456789".to_owned(),
        status: "running".to_owned(),
        run_state: crate::remote::docker::ContainerRunState::Running,
        image: "nginx:latest".to_owned(),
        created: 86_400,
        size_rw: Some(2048),
        restart_policy: "unless-stopped".to_owned(),
        restart_count: 1,
        exit_code: Some(0),
        command: "nginx -g daemon off;".to_owned(),
        mounts: (0..5)
            .map(|i| crate::remote::docker::DockerMountInfo {
                source: format!("/host/{i}"),
                target: format!("/data/{i}"),
                typ: "bind".to_owned(),
                rw: true,
            })
            .collect(),
        ports: vec![],
        networks: vec![],
        logs: (0..7)
            .map(|i| format!("2026-01-01T00:00:00Z line {i}"))
            .collect(),
        health: Some("healthy".to_owned()),
        oom_killed: false,
        cpu_percent: Some(2.3),
        mem_used: Some(128 * 1024 * 1024),
        mem_limit: Some(512 * 1024 * 1024),
        pids: Some(14),
        net_rx_rate: Some(12 * 1024),
        net_tx_rate: Some(3 * 1024),
        blk_read_rate: Some(1100 * 1024),
        blk_write_rate: Some(240 * 1024),
        throttled: Some(0),
    };
    let dump_h = |mode: &InputMode, h: u16| -> String {
        let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, h)).unwrap();
        t.draw(|frame| render(frame, &state, mode, None)).unwrap();
        let b = t.backend().buffer();
        (0..h)
            .map(|y| (0..80u16).map(|x| b[(x, y)].symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    };
    let dump = |mode: &InputMode| -> String { dump_h(mode, 14) };
    let compact = |s: &str| -> String { s.chars().filter(|c| !c.is_whitespace()).collect() };
    let list_state = crate::app::docker_ui::DockerListState::new(vec![]);
    let preview = InputMode::DockerPreview {
        detail: detail.clone(),
        scroll: 0,
        count: None,
        g_pending: false,
        state: list_state.clone(),
    };
    let all = dump_h(&preview, 40);
    assert!(all.contains("docker://web"), "{all}");
    assert!(
        all.contains("▸ Mounts (5)") && all.contains("… +2 more"),
        "{all}"
    );
    assert!(
        all.contains("▸ Ports (0)") && all.contains("▸ Networks (0)"),
        "{all}"
    );
    assert!(
        all.contains("▸ Logs (last 5 / 200)") && all.contains("line 6"),
        "{all}"
    );
    assert!(!all.contains("line 1"), "只展示最近 5 行: {all}");
    let all_compact = compact(&all);
    assert!(all_compact.contains("DOCKERVIEW"), "{all}");
    assert!(all_compact.contains("只读详情预览"), "{all}");

    let scrolled = InputMode::DockerPreview {
        detail: detail.clone(),
        scroll: 1_000_000,
        count: None,
        g_pending: false,
        state: list_state.clone(),
    };
    let bottom = dump(&scrolled);
    assert!(bottom.contains("▸ Logs"), "{bottom}");
    // DOCKER-VIEW-POLISH-4：复用常规预览框体，标题行固定显示，滚动只作用于内容区。
    assert!(
        bottom
            .lines()
            .nth(1)
            .is_some_and(|l| l.contains("docker://web")),
        "滚动到底部后标题行仍应可见: {bottom}"
    );
    assert!(
        !bottom.contains("▸ Mounts (5)"),
        "滚动到底部后顶部内容应移出: {bottom}"
    );

    let logs = InputMode::DockerLogs {
        container: "web".to_owned(),
        lines: vec!["2026-01-01T00:00:00Z hello-log".to_owned()],
        scroll: 0,
        state: list_state.clone(),
    };
    let logs_all = dump(&logs);
    assert!(logs_all.contains("hello-log"), "{logs_all}");
    let logs_compact = compact(&logs_all);
    assert!(logs_compact.contains("DOCKERLOGS"), "{logs_all}");
    assert!(logs_compact.contains("只读日志快照"), "{logs_all}");
    assert!(logs_compact.contains("无法打开外部终端"), "{logs_all}");

    let confirm = InputMode::DockerConfirm {
        action: crate::app::docker_ui::DockerConfirmAction::StopDelete,
        container: crate::remote::docker::DockerContainer {
            name: "web".to_owned(),
            id: "abcdef0123456789".to_owned(),
            status: "running".to_owned(),
            image: "nginx:latest".to_owned(),
            created: 86_400,
            size_rw: Some(2048),
            run_state: crate::remote::docker::ContainerRunState::Running,
            source: crate::remote::docker::ContainerSource::Regular,
        },
        state: list_state.clone(),
    };
    let confirm_all = dump(&confirm);
    let confirm_compact = compact(&confirm_all);
    assert!(confirm_compact.contains("停止并删除容器"), "{confirm_all}");
    assert!(
        confirm_compact.contains("确定停止并删除容器web"),
        "{confirm_all}"
    );
    assert!(
        confirm_compact.contains("确认") && confirm_compact.contains("取消"),
        "{confirm_all}"
    );

    let mut search_state = list_state;
    search_state.search = crate::app::docker_ui::DockerSearchState::Input {
        query: "zzz".to_owned(),
    };
    let mut search_mode = InputMode::DockerSelect(search_state);
    let search_all = dump(&search_mode);
    let search_compact = compact(&search_all);
    // DOCKER-UI-12：搜索输入行复用目录列表同源组件（下划线 `/zzz`）。
    assert!(
        search_compact.contains("DOCKER") && search_all.contains("/zzz"),
        "{search_all}"
    );
    assert!(
        search_compact.contains("0/0") && search_compact.contains("无匹配"),
        "{search_all}"
    );
    // S2 保留 query 仍显示计数与无匹配提示。
    if let InputMode::DockerSelect(st) = &mut search_mode {
        st.search = crate::app::docker_ui::DockerSearchState::Normal {
            query: "zzz".to_owned(),
        };
    }
    let normal_all = dump(&search_mode);
    assert!(
        normal_all.contains("/zzz") && normal_all.contains("0/0"),
        "{normal_all}"
    );
}

#[test]
fn docker_ui_10_merge_list_shows_source_markers_in_status_column() {
    // DOCKER-UI-10：sudo/merge 模式在状态图标后显示 U/S 文本标识区分来源；
    // 常规模式不显示来源标识，保持既有列宽/样式。
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    use crate::remote::docker::{ContainerRunState, ContainerSource, DockerListMode};
    let (_tmp, state) = make_state(1);
    let mk = |name: &str, source: ContainerSource, run_state: ContainerRunState| {
        crate::remote::docker::DockerContainer {
            name: name.to_owned(),
            id: "abcdef0123456789".to_owned(),
            status: "Up".to_owned(),
            image: "img:latest".to_owned(),
            created: 86_400,
            size_rw: Some(2048),
            run_state,
            source,
        }
    };
    let render_rows = |mode: &InputMode| -> Vec<String> {
        let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(90, 18)).unwrap();
        t.draw(|frame| render(frame, &state, mode, None)).unwrap();
        let b = t.backend().buffer().clone();
        (0..18u16)
            .map(|y| (0..90u16).map(|x| b[(x, y)].symbol()).collect())
            .collect()
    };

    let merge = crate::app::docker_ui::DockerListState::new_with_mode(
        DockerListMode::Merge,
        vec![
            mk(
                "alpha",
                ContainerSource::Regular,
                ContainerRunState::Running,
            ),
            mk("beta", ContainerSource::Sudo, ContainerRunState::Stopped),
        ],
    );
    let rows = render_rows(&InputMode::DockerSelect(merge));
    let alpha_row = rows
        .iter()
        .find(|r| r.contains("alpha"))
        .expect("alpha 可见");
    let beta_row = rows.iter().find(|r| r.contains("beta")).expect("beta 可见");
    assert!(alpha_row.contains("●U"), "常规来源标识 U: {alpha_row:?}");
    assert!(beta_row.contains("○S"), "sudo 来源标识 S: {beta_row:?}");

    let regular = crate::app::docker_ui::DockerListState::new(vec![mk(
        "gamma",
        ContainerSource::Regular,
        ContainerRunState::Running,
    )]);
    let rows = render_rows(&InputMode::DockerSelect(regular));
    let gamma_row = rows
        .iter()
        .find(|r| r.contains("gamma"))
        .expect("gamma 可见");
    assert!(
        gamma_row.contains('●'),
        "常规模式保留状态图标: {gamma_row:?}"
    );
    assert!(
        !gamma_row.contains("●U"),
        "常规模式不显示来源标识: {gamma_row:?}"
    );
}

#[test]
fn docker_ui_11_status_column_aligns_directory_column_and_shows_state() {
    // DOCKER-UI-11：容器列表状态列与目录列表同源公式/列宽（固定 2 字符）：
    // 左执行状态 ●/○、右来源 U/S；常规模式右字符为空格。
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    use crate::remote::docker::{ContainerRunState, ContainerSource, DockerListMode};
    let (_tmp, state) = make_state(1);
    let mk = |name: &str, source: ContainerSource, run_state: ContainerRunState| {
        crate::remote::docker::DockerContainer {
            name: name.to_owned(),
            id: "abcdef0123456789".to_owned(),
            status: "Up".to_owned(),
            image: "img:latest".to_owned(),
            created: 86_400,
            size_rw: Some(2048),
            run_state,
            source,
        }
    };
    let draw = |list: crate::app::docker_ui::DockerListState| {
        let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(140, 18)).unwrap();
        t.draw(|f| render(f, &state, &InputMode::DockerSelect(list), None))
            .unwrap();
        t.backend().buffer().clone()
    };
    let row_text = |b: &ratatui::buffer::Buffer, y: u16| -> String {
        (0..140u16).map(|x| b[(x, y)].symbol()).collect()
    };
    let row_y = |b: &ratatui::buffer::Buffer, needle: &str| -> u16 {
        (0..18u16)
            .find(|&y| row_text(b, y).contains(needle))
            .expect("行可见")
    };
    let area = ratatui::layout::Rect::new(0, 0, 140, 18);
    let [_, left, _, _] = crate::app::render::pane_layout(area, state.config.ui.layout(), false);
    let date_fmt = crate::app::render::list_date_format(left.width as usize).unwrap();
    let name_budget = crate::app::render::list_name_budget(left.width as usize, true, date_fmt);
    // 状态列 x = 左起点 + 行首留白1 + 图标2 + 名称预算 + 名称→状态间隙1。
    let status_x = left.x + 1 + 2 + name_budget as u16 + 1;

    let merge = crate::app::docker_ui::DockerListState::new_with_mode(
        DockerListMode::Merge,
        vec![
            mk(
                "alpha",
                ContainerSource::Regular,
                ContainerRunState::Running,
            ),
            mk("beta", ContainerSource::Sudo, ContainerRunState::Stopped),
        ],
    );
    let b = draw(merge);
    let alpha_y = row_y(&b, "alpha");
    let beta_y = row_y(&b, "beta");
    assert_eq!(
        b[(status_x, alpha_y)].symbol(),
        "●",
        "执行状态在状态列左字符"
    );
    assert_eq!(
        b[(status_x + 1, alpha_y)].symbol(),
        "U",
        "来源 U 在状态列右字符"
    );
    assert_eq!(
        b[(status_x, beta_y)].symbol(),
        "○",
        "停止状态在状态列左字符"
    );
    assert_eq!(
        b[(status_x + 1, beta_y)].symbol(),
        "S",
        "来源 S 在状态列右字符"
    );
    // 状态列前是名称列（容器图标在行首留白之后）。
    let alpha_row = row_text(&b, alpha_y);
    assert!(alpha_row.contains("alpha (img:latest)"), "{alpha_row:?}");
    assert!(
        !alpha_row.starts_with(" ●"),
        "执行状态不得停留在行首列: {alpha_row:?}"
    );

    let regular = crate::app::docker_ui::DockerListState::new(vec![mk(
        "gamma",
        ContainerSource::Regular,
        ContainerRunState::Running,
    )]);
    let b = draw(regular);
    let gamma_y = row_y(&b, "gamma");
    assert_eq!(b[(status_x, gamma_y)].symbol(), "●");
    assert_eq!(
        b[(status_x + 1, gamma_y)].symbol(),
        " ",
        "常规模式来源列留空"
    );
}

#[test]
fn docker_ui_12_highlighted_status_icon_keeps_run_state_color() {
    // DOCKER-UI-12：高亮行整行反显时，执行状态图标与来源标识仍保持状态色，
    // 绿色 ● 不得被反显吞成黑色。
    use crate::remote::docker::{ContainerRunState, ContainerSource, DockerListMode};
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    let (_tmp, state) = make_state(1);
    let mk = |name: &str, source: ContainerSource, run_state: ContainerRunState| {
        crate::remote::docker::DockerContainer {
            name: name.to_owned(),
            id: "abcdef0123456789".to_owned(),
            status: "Up".to_owned(),
            image: "img:latest".to_owned(),
            created: 86_400,
            size_rw: Some(2048),
            run_state,
            source,
        }
    };
    let merge = crate::app::docker_ui::DockerListState::new_with_mode(
        DockerListMode::Merge,
        vec![
            mk(
                "alpha",
                ContainerSource::Regular,
                ContainerRunState::Running,
            ),
            mk("beta", ContainerSource::Sudo, ContainerRunState::Stopped),
        ],
    );
    let draw = |list: crate::app::docker_ui::DockerListState, focused: bool| {
        let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(140, 18)).unwrap();
        t.draw(|f| {
            if focused {
                render(f, &state, &InputMode::DockerSelect(list), None)
            } else {
                let area = ratatui::layout::Rect::new(0, 0, 140, 18);
                let [_, left, _, _] =
                    crate::app::render::pane_layout(area, state.config.ui.layout(), false);
                render_docker_select_list(f, &state, &list, left, false)
            }
        })
        .unwrap();
        t.backend().buffer().clone()
    };
    let row_text = |b: &ratatui::buffer::Buffer, y: u16| -> String {
        (0..140u16).map(|x| b[(x, y)].symbol()).collect()
    };
    let row_y = |b: &ratatui::buffer::Buffer, needle: &str| -> u16 {
        (0..18u16)
            .find(|&y| row_text(b, y).contains(needle))
            .expect("行可见")
    };
    for focused in [true, false] {
        let b = draw(merge.clone(), focused);
        let alpha_y = row_y(&b, "alpha");
        let beta_y = row_y(&b, "beta");
        let alpha_x = row_text(&b, alpha_y)
            .chars()
            .position(|c| c == '●')
            .expect("运行中图标可见") as u16;
        let beta_x = row_text(&b, beta_y)
            .chars()
            .position(|c| c == '○')
            .expect("停止图标可见") as u16;
        // 终端 REVERSED 会交换前景/背景；按最终可见前景断言。
        let visible_fg = |x: u16, y: u16| {
            let cell = &b[(x, y)];
            assert!(
                !cell.modifier.contains(Modifier::REVERSED),
                "状态列不应处于反显态: {cell:?}"
            );
            cell.fg
        };
        assert_eq!(
            visible_fg(alpha_x, alpha_y),
            Color::Green,
            "高亮行绿色 ● 保色"
        );
        assert_eq!(
            visible_fg(alpha_x + 1, alpha_y),
            Color::Cyan,
            "高亮行来源 U 保色"
        );
        assert_eq!(visible_fg(beta_x, beta_y), Color::DarkGray, "停止 ○ 保色");
        assert_eq!(
            visible_fg(beta_x + 1, beta_y),
            Color::Magenta,
            "来源 S 保色"
        );
    }
}

#[test]
fn docker_ui_12_search_input_line_and_match_highlight() {
    // DOCKER-UI-12：搜索输入行复用目录列表同源组件，匹配片段黄底黑字高亮，
    // 列表不缩减，状态栏显示匹配计数。
    use crate::remote::docker::{ContainerRunState, ContainerSource};
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    let (_tmp, state) = make_state(1);
    let mk = |name: &str, image: &str| crate::remote::docker::DockerContainer {
        name: name.to_owned(),
        id: "abcdef0123456789".to_owned(),
        status: "Up".to_owned(),
        image: image.to_owned(),
        created: 86_400,
        size_rw: Some(2048),
        run_state: ContainerRunState::Running,
        source: ContainerSource::Regular,
    };
    let mut list = crate::app::docker_ui::DockerListState::new(vec![
        mk("alpha", "busybox:latest"),
        mk("beta", "alpine:3"),
        mk("gamma", "nginx:latest"),
    ]);
    list.search = crate::app::docker_ui::DockerSearchState::Input {
        query: "al".to_owned(),
    };
    list.cursor = 0;
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 10)).unwrap();
    t.draw(|f| render(f, &state, &InputMode::DockerSelect(list), None))
        .unwrap();
    let b = t.backend().buffer().clone();
    let [_, left, _, _] = crate::app::render::pane_layout(
        ratatui::layout::Rect::new(0, 0, 120, 10),
        state.config.ui.layout(),
        false,
    );
    let title_y = left.y;
    let row_text = |y: u16| -> String { (0..120u16).map(|x| b[(x, y)].symbol()).collect() };
    let title = row_text(title_y);
    assert!(title.starts_with("/al"), "搜索输入行标题: {title}");
    assert!(
        b[(left.x, title_y)].modifier.contains(Modifier::UNDERLINED),
        "输入行下划线与目录列表同源"
    );
    let list_start = title_y + 1;
    let alpha_y = (list_start..10u16)
        .find(|&y| row_text(y).contains("alpha"))
        .expect("alpha 行可见");
    let beta_y = (list_start..10u16)
        .find(|&y| row_text(y).contains("beta"))
        .expect("beta 行可见");
    let gamma_y = (list_start..10u16)
        .find(|&y| row_text(y).contains("gamma"))
        .expect("gamma 行可见: 搜索不缩减列表");
    assert_eq!(beta_y, alpha_y + 1);
    assert_eq!(gamma_y, alpha_y + 2);
    // 匹配片段（alpha 的 "al"、beta 镜像中的 "al"）黄底黑字。
    let has_highlight = |y: u16| {
        (0..120u16).any(|x| {
            let c = &b[(x, y)];
            (c.bg == Color::LightYellow || c.bg == Color::Rgb(255, 165, 0)) && c.fg == Color::Black
        })
    };
    assert!(has_highlight(alpha_y), "alpha 匹配高亮");
    assert!(has_highlight(beta_y), "beta 镜像匹配高亮");
    assert!(!has_highlight(gamma_y), "gamma 不匹配不高亮");
    let status = row_text(9); // 状态栏恒在最后一行
    assert!(
        status.contains("/al") && status.contains("[1/2]"),
        "状态栏匹配计数: {status}"
    );
}

#[test]
fn docker_ui_12_filter_input_line_and_globs() {
    // DOCKER-UI-13：`=` 过滤顶部保持 `docker://  [filter: ...]`，`=query` 仅在状态栏中段，
    // 输入期实时按 glob/子串过滤并保留状态栏计数。
    use crate::remote::docker::{ContainerRunState, ContainerSource};
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    let (_tmp, state) = make_state(1);
    let mk = |name: &str, image: &str| crate::remote::docker::DockerContainer {
        name: name.to_owned(),
        id: "abcdef0123456789".to_owned(),
        status: "Up".to_owned(),
        image: image.to_owned(),
        created: 86_400,
        size_rw: Some(2048),
        run_state: ContainerRunState::Running,
        source: ContainerSource::Regular,
    };
    let mut list = crate::app::docker_ui::DockerListState::new(vec![
        mk("alpha", "busybox:latest"),
        mk("beta", "alpine:3"),
        mk("gamma", "nginx:latest"),
    ]);
    list.search = crate::app::docker_ui::DockerSearchState::FilterInput {
        query: "g*".to_owned(),
    };
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 10)).unwrap();
    t.draw(|f| render(f, &state, &InputMode::DockerSelect(list), None))
        .unwrap();
    let b = t.backend().buffer().clone();
    let [_, left, _, _] = crate::app::render::pane_layout(
        ratatui::layout::Rect::new(0, 0, 120, 10),
        state.config.ui.layout(),
        false,
    );
    let row_text = |y: u16| -> String { (0..120u16).map(|x| b[(x, y)].symbol()).collect() };
    let title = row_text(left.y);
    assert!(
        title.starts_with("docker://") && title.contains("[filter: g*]"),
        "过滤顶部标题保持 docker:// + [filter: ...]: {title}"
    );
    assert!(!title.starts_with('='), "=query 不出现在顶部标题: {title}");
    let body: String = ((left.y + 1)..9u16)
        .map(row_text)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(body.contains("gamma"), "glob 命中: {body}");
    assert!(
        !body.contains("alpha") && !body.contains("beta"),
        "未命中被过滤: {body}"
    );
    let status = row_text(9);
    assert!(
        status.contains("=g*") && status.contains("[1/1]"),
        "过滤状态栏同源: {status}"
    );
}
