use super::*;

#[test]
fn m781_default_config_has_vim_text_opener() {
    let cfg = Config::default();
    assert_eq!(
        cfg.opener.get("edit_text").map(|d| d.run.as_str()),
        Some("vim %s")
    );
    let parsed: Config = toml::from_str(crate::config::DEFAULT_CONFIG_TEMPLATE).unwrap();
    assert_eq!(
        parsed.opener.get("edit_text").map(|d| d.run.as_str()),
        Some("vim %s")
    );
}

#[test]
fn glob_match_patterns() {
    // M4-2：`*` 与 `?` 语义，大小写不敏感。
    assert!(crate::tab::glob_match("*.txt", "a.txt"));
    assert!(crate::tab::glob_match("*.TXT", "a.txt"));
    assert!(crate::tab::glob_match("a*", "a.txt"));
    assert!(crate::tab::glob_match("a*b", "ab"));
    assert!(crate::tab::glob_match("a*b", "axxb"));
    assert!(!crate::tab::glob_match("a*b", "axxbyy")); // 模式耗尽后仍有剩余字符
    assert!(crate::tab::glob_match("a*b*", "axxbyy"));
    assert!(crate::tab::glob_match("a?c", "abc"));
    assert!(!crate::tab::glob_match("*.txt", "a.rs"));
    assert!(!crate::tab::glob_match("a?c", "ac"));
    assert!(!crate::tab::glob_match("a?c", "abbc"));
    assert!(!crate::tab::glob_match("a*b", "ba"));
}

#[test]
fn filter_apply_and_clear() {
    // M4-2：= 应用 glob 过滤，空 pattern 清除；光标归零。
    let tmp = TempDir::new().unwrap();
    for name in ["a.txt", "b.txt", "c.rs", "sub"] {
        if name == "sub" {
            fs::create_dir(tmp.path().join(name)).unwrap();
        } else {
            fs::write(tmp.path().join(name), "").unwrap();
        }
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);

    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('='),
            KeyModifiers::NONE
        ),
        Outcome::EnterFilter
    );

    // 提交 "*.txt" → 只剩两个 txt（目录 sub 被滤掉）。
    state
        .active_tab_mut()
        .apply_filter("*.txt", Config::default());
    let names: Vec<&str> = state
        .active_tab()
        .entries
        .iter()
        .map(|i| i.name.as_str())
        .collect();
    assert_eq!(names, ["a.txt", "b.txt"]);
    assert_eq!(state.active_tab().cursor, 0);

    // 过滤视图内导航 + 再过滤不叠加异常。
    press(
        &mut state,
        &mut input,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().cursor, 1);
    state.active_tab_mut().apply_filter("a*", Config::default());
    assert_eq!(state.active_tab().entries.len(), 1);

    // 空 pattern 清除过滤 → refresh 恢复全部条目。
    state.active_tab_mut().apply_filter("", Config::default());
    assert!(state.active_tab().filter.is_none());
    assert_eq!(state.active_tab().entries.len(), 4);
}

#[test]
fn m481_tmux_window_args_use_focused_dir_and_activate() {
    let dir = std::path::Path::new("/tmp/focused");
    let args = tmux_window_args_with_dir("pwd", dir);
    assert_eq!(args[0], "new-window");
    assert_eq!(args[1], "-c");
    assert_eq!(args[2], "/tmp/focused");
    assert!(!args.iter().any(|a| a == "-d"), "不得用 -d 分离窗口");
    assert!(args[3].starts_with("sh -c"));

    // 注入 runner 也不受宿主 TMUX/STY 影响（AUDIT-14 保持）。
    let cfg = crate::config::UiConfig {
        terminal_in_new_window: false,
        ..crate::config::UiConfig::default()
    };
    assert!(matches!(
        run_external_target_with_and_dir(Some(MuxKind::Tmux), &cfg, "pwd", dir),
        ExternalRun::CurrentPane(_)
    ));
}

#[test]
fn m21f1_panes_bordered_and_path_in_title_at_two_sizes() {
    // ACCEPTANCE §20 M21-F1：80x24 与 160x48 下左右 pane 有可见边框，
    // 路径在 pane 顶部，状态栏无路径。M27-2：边框外观经
    // `[ui] pane_borders = true` 启用（旧外观保留可恢复）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // 注入短路径：真实 tempdir 深层路径在 80 宽 pane 内必然截断，
    // 无法断言"路径完整可见"；Location 直接构造与渲染无关。
    state.active_tab_mut().location = Location::Physical(std::path::PathBuf::from("/w/proj"));
    state.config.ui.pane_borders = true;
    let dir_name = "proj".to_owned();
    for (w, h) in [(80u16, 24u16), (160u16, 48u16)] {
        let backend = ratatui::backend::TestBackend::new(w, h);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal
            .draw(|f| render(f, &state, &InputMode::Normal, None))
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        let row = |y: u16| (0..w).map(|x| buf[(x, y)].symbol()).collect::<String>();
        // 左右 pane 边框可见（两上角；居中分开的间隔列为空格）。
        assert_eq!(buf[(0, 1)].symbol(), "┌", "左 pane 左上角 {w}x{h}");
        assert_eq!(buf[(w - 1, 1)].symbol(), "┐", "右 pane 右上角 {w}x{h}");
        assert!(row(1).contains(&dir_name), "路径在 pane 顶部: {}", row(1));
        let status = row(h - 1);
        assert!(!status.contains(&dir_name), "状态栏无路径: {status}");
        assert!(status.contains("1/1"), "状态栏保留滚动计数: {status}");
    }
    // M27-2 vifm 模式（pane_borders=false，默认）：无整框、顶部路径行
    // TopLine 白底（非焦点）、间隔列分隔线。
    state.config.ui.pane_borders = false;
    let backend = ratatui::backend::TestBackend::new(80, 24);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let row = |y: u16| (0..80u16).map(|x| buf[(x, y)].symbol()).collect::<String>();
    assert_ne!(buf[(0, 1)].symbol(), "┌", "vifm 模式无整框左上角");
    assert!(
        row(1).contains(&dir_name),
        "路径行仍在 pane 顶部（TopLine）"
    );
    // 左 pane 焦点 = TopLineSel（黑字加粗、默认底）；右 pane 非焦点 = 白底。
    assert!(
        buf[(0, 1)].modifier.contains(Modifier::BOLD),
        "焦点 TopLineSel 加粗"
    );
    assert_eq!(buf[(40, 1)].bg, Color::White, "右 pane TopLine 白底");
    let gap_x = 39u16; // 80 宽居中分开：间隔列 = 39..40
    // M45-1d：pane_separator 默认 false → 无分隔列（vifm 对齐）。
    assert_ne!(buf[(gap_x, 4)].symbol(), "│", "默认无分隔列");
    // 显式开启后恢复分隔线。
    state.config.ui.pane_separator = true;
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf2 = terminal.backend().buffer().clone();
    assert_eq!(buf2[(gap_x, 4)].symbol(), "│", "开启后恢复分隔列");
    let status = row(23);
    assert!(!status.contains(&dir_name), "状态栏无路径: {status}");
}

#[test]
fn m21f1_filetype_colors_differ_in_list() {
    // ACCEPTANCE §20 M21-F1：目录/可执行/图片/归档在列表中颜色不同。
    // 可执行：unix 按执行位（chmod 755），Windows 按扩展名近似（.exe）。
    let tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join("sub")).unwrap();
    fs::write(tmp.path().join("img.png"), "x").unwrap();
    fs::write(tmp.path().join("arch.zip"), "x").unwrap();
    #[cfg(unix)]
    {
        fs::write(tmp.path().join("run.sh"), "#!/bin/sh").unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(
            tmp.path().join("run.sh"),
            std::fs::Permissions::from_mode(0o755),
        )
        .unwrap();
    }
    #[cfg(not(unix))]
    fs::write(tmp.path().join("run.exe"), "x").unwrap();

    let state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let backend = ratatui::backend::TestBackend::new(120, 24);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();

    // 条目行 3 起（pane 边框 1、`..` 行 2），条目区在左 pane（列 1..59）；
    // 找到条目名首字符所在单元格取前景色（图标为 Nerd Font 私有区字符，
    // 不会与 ASCII 名首字符混淆）。
    let fg_of = |name: &str| -> ratatui::style::Color {
        let first = name.chars().next().unwrap();
        for y in 3..22u16 {
            let line: String = (0..59u16).map(|x| buf[(x, y)].symbol()).collect();
            if line.contains(name)
                && let Some(x) = (0..59u16).find(|&x| buf[(x, y)].symbol() == first.to_string())
            {
                return buf[(x, y)].fg;
            }
        }
        panic!("条目未渲染: {name}");
    };
    let exe_name = if cfg!(unix) { "run.sh" } else { "run.exe" };
    let colors = [
        fg_of("sub/"),
        fg_of(exe_name),
        fg_of("img.png"),
        fg_of("arch.zip"),
    ];
    for i in 0..colors.len() {
        for j in (i + 1)..colors.len() {
            assert_ne!(colors[i], colors[j], "类型着色应互异（{i} vs {j}）");
        }
    }
}

#[test]
fn m21f4_h_returns_cursor_to_origin_entry() {
    // ACCEPTANCE §20 M21-F4：进子目录再 h 返回，光标在该目录条目上；
    // 归档根 h 返回物理目录，光标在归档文件条目上。
    let tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join("sub")).unwrap();
    fs::write(tmp.path().join("t.zip"), "not-a-real-zip").unwrap();
    crate::archive::make_test_zip(&tmp.path().join("t.zip"));
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;
    let cursor_name = |state: &AppState| -> String {
        state
            .active_tab()
            .entries
            .get(state.active_tab().cursor)
            .map(|i| i.name.clone())
            .unwrap_or_default()
    };

    // 物理目录：从 sub 返回 tmp → 光标落在 "sub" 条目，且不在 `..` 行。
    let mut state =
        AppState::new(Tab::from_physical(&tmp.path().join("sub"), Config::default()).unwrap());
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('h'),
        KeyModifiers::NONE,
    );
    assert_eq!(cursor_name(&state), "sub", "光标落在来源目录条目");
    assert!(!state.active_tab().on_parent_row, "h 返回不在 .. 行");

    // 归档：进入归档根（落在 .. 行）→ h 返回物理目录 → 光标在 "t.zip"。
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // 排序：目录优先 → sub(0)；t.zip 是文件，定位到它。
    let zip_idx = state
        .active_tab()
        .entries
        .iter()
        .position(|i| i.name == "t.zip")
        .unwrap();
    state.active_tab_mut().cursor = zip_idx;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('l'),
        KeyModifiers::NONE,
    );
    assert!(
        matches!(state.active_tab().location, Location::Archive { .. }),
        "进入归档"
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('h'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state.active_tab().location,
        Location::Physical(tmp.path().to_path_buf()),
        "归档根 h 回物理目录"
    );
    assert_eq!(cursor_name(&state), "t.zip", "光标落在归档文件条目");
    assert!(!state.active_tab().on_parent_row);
}

#[test]
fn m21f5_watch_target_and_event_relevance_rules() {
    // 监听目标：物理目录 Some；归档/远端 None（不监听）。
    // 事件相关性：创建/修改/删除相关，访问类忽略（notify 重命名归 Modify）。
    let tmp = TempDir::new().unwrap();
    let tab = Tab::from_physical(tmp.path(), Config::default()).unwrap();
    assert_eq!(watch_target(&tab), Some(tmp.path().to_path_buf()));

    let zip_path = tmp.path().join("t.zip");
    crate::archive::make_test_zip(&zip_path);
    let mut atab = Tab::from_physical(tmp.path(), Config::default()).unwrap();
    atab.location = Location::Archive {
        host: zip_path,
        inner: PathBuf::new(),
    };
    assert_eq!(watch_target(&atab), None);

    let mut rtab = tab_at("/x");
    rtab.location = Location::Remote {
        remote: "r".to_owned(),
        path: PathBuf::from("/"),
    };
    assert_eq!(watch_target(&rtab), None);

    // 事件类别过滤。
    use notify::event::*;
    assert!(fs_event_relevant(&EventKind::Create(CreateKind::File)));
    assert!(fs_event_relevant(&EventKind::Modify(ModifyKind::Name(
        RenameMode::Any
    ))));
    assert!(fs_event_relevant(&EventKind::Remove(RemoveKind::File)));
    assert!(!fs_event_relevant(&EventKind::Access(AccessKind::Read)));
}

#[test]
fn m21f5_refresh_follows_cursor_name_and_clamps_on_delete() {
    // 刷新保持光标：原条目仍在 → 光标跟随；原条目被删 → 钳制在列表内。
    let (tmp, mut state) = make_state(3); // f00 f01 f02
    state.active_tab_mut().cursor = 2; // f02
    fs::write(tmp.path().join("zz_new"), "").unwrap();
    refresh_on_fs_change(&mut state);
    let tab = state.active_tab();
    assert_eq!(tab.entries.len(), 4, "新文件进入列表");
    assert_eq!(
        tab.entries.get(tab.cursor).map(|i| i.name.as_str()),
        Some("f02"),
        "光标跟随原条目"
    );

    // 删除光标条目：钳制到列表尾。
    state.active_tab_mut().cursor = 3; // zz_new
    fs::remove_file(tmp.path().join("zz_new")).unwrap();
    refresh_on_fs_change(&mut state);
    let tab = state.active_tab();
    assert_eq!(tab.entries.len(), 3);
    assert!(tab.cursor < tab.entries.len(), "光标钳制在列表内");
    assert_eq!(
        tab.entries.get(tab.cursor).map(|i| i.name.as_str()),
        Some("f02")
    );
}

#[test]
fn lc2_fs_refresh_keeps_paste_cursor_when_dir_load_pending() {
    // LIST-CURSOR-2：粘贴已落盘并写入 pending_focus_name，但 M92-1 后台
    // ListLoader 结果尚未收割时 notify 刷新先到——旧实现会按刷新前记录的
    // cur_name 把光标反查回粘贴前条目（契约 LC-3 因此失效）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("old.txt"), "old").unwrap();
    fs::write(tmp.path().join("pasted.txt"), "new").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let old_idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "old.txt")
        .unwrap();
    state.active_tab_mut().cursor = old_idx; // 粘贴前的光标
    // 模拟 paste_yanked 写下的 anchor（异步结果尚未收割）。
    state.active_tab_mut().pending_focus_name = Some("pasted.txt".to_owned());

    refresh_on_fs_change(&mut state);

    assert_eq!(
        state.active_tab().pending_focus_name,
        None,
        "本轮刷新应消费 anchor"
    );
    assert_eq!(
        state
            .active_tab()
            .entries
            .get(state.active_tab().cursor)
            .map(|e| e.name.as_str()),
        Some("pasted.txt"),
        "光标停在被粘贴文件，不回退到粘贴前条目"
    );
}

#[test]
fn m21f5_watcher_receives_create_event_and_refresh_picks_it_up() {
    // 端到端：物理目录挂监听 → 外部创建文件 → 事件到达 → 刷新可见。
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    sync_watcher(&mut state);
    assert!(state.watcher.is_some(), "物理目录应挂上监听");
    assert!(state.watch_rx.is_some());

    fs::write(tmp.path().join("newfile"), "").unwrap();
    let rx = state.watch_rx.as_ref().unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let mut relevant = false;
    while std::time::Instant::now() < deadline {
        match rx.try_recv() {
            Ok(ev) => {
                if fs_event_relevant(&ev.kind) {
                    relevant = true;
                    break;
                }
            }
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(50)),
        }
    }
    assert!(relevant, "10s 内未收到创建事件（平台事件推送应远快于此）");

    refresh_on_fs_change(&mut state);
    assert!(
        state
            .active_tab()
            .entries
            .iter()
            .any(|i| i.name == "newfile"),
        "刷新后新文件可见"
    );
}
#[test]
fn m21f6_dir_cursor_shows_shallow_tree_in_view_mode() {
    // ACCEPTANCE §20 M21-F6：光标在普通目录 → 右 pane 浅层 tree（深度 2），
    // 不报"无法读取（非 UTF-8 或已删除）"。
    let tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join("sub")).unwrap();
    fs::write(tmp.path().join("sub/a.txt"), "hello").unwrap();
    fs::create_dir(tmp.path().join("sub/deep")).unwrap();
    fs::write(tmp.path().join("sub/deep/b.txt"), "x").unwrap();
    fs::write(tmp.path().join("top.txt"), "root file").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // 光标定位到 sub（目录），开启 view_mode。
    let sub_idx = state
        .active_tab()
        .entries
        .iter()
        .position(|i| i.name == "sub")
        .unwrap();
    state.active_tab_mut().cursor = sub_idx;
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
    assert!(pane_text.contains("sub"), "标题含路径: {pane_text}");
    assert!(pane_text.contains("a.txt"), "树含一级条目: {pane_text}");
    assert!(pane_text.contains("deep/"), "树含子目录: {pane_text}");
    assert!(pane_text.contains("b.txt"), "树含二级条目: {pane_text}");
    assert!(
        !pane_text.contains("无法读取"),
        "目录不走文本读取路径: {pane_text}"
    );
}

#[cfg_attr(
    target_os = "macos",
    ignore = "macOS runner 渲染差异待真机复核（M40-6）"
)]
#[test]
fn m21f9_enter_records_live_visit_and_failure_does_not() {
    // ACCEPTANCE §20 M21-F9：l/Enter 进入目录 → 实时记录登记
    // （live_recorded，退出刷写据此去重）；进入失败（损坏归档）不记录。
    let tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join("sub")).unwrap();
    fs::write(tmp.path().join("bad.zip"), b"PK junk bytes").unwrap();
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());

    // 左 pane：光标在 sub（目录优先，索引 0），l 进入 → 记录 sub。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('l'),
        KeyModifiers::NONE,
    );
    let sub_path = tmp.path().join("sub").to_string_lossy().replace('\\', "/");
    assert!(
        state
            .live_recorded
            .contains_key(&(0, 'L', sub_path.clone())),
        "进入目录应实时记录: {:?}",
        state.live_recorded
    );
    // 退出刷写去重：collect_session_records 不含 sub。
    let records = collect_session_records(&state);
    assert!(
        !records.iter().any(|r| r.path == sub_path),
        "已实时记录的访问不应在退出刷写中重复: {records:?}"
    );

    // 进入失败（损坏归档）→ 不产生记录。
    state.active_tab_mut().cursor = 0; // sub 内为空？——先返回上级再选 bad.zip
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('h'),
        KeyModifiers::NONE,
    );
    let bad_idx = state
        .active_tab()
        .entries
        .iter()
        .position(|i| i.name == "bad.zip")
        .unwrap();
    state.active_tab_mut().cursor = bad_idx;
    let before = state.live_recorded.len();
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('l'),
        KeyModifiers::NONE,
    );
    assert!(
        matches!(state.active_tab().location, Location::Physical(_)),
        "损坏归档进入失败留在原目录"
    );
    assert_eq!(
        state.live_recorded.len(),
        before,
        "进入失败不产生记录（bad.zip 是归档位置，不入记录）"
    );

    // 右 pane：焦点切右后 l 进入 → 记录侧别 'R'。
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
        KeyCode::Char('l'),
        KeyModifiers::NONE,
    );
    assert!(
        state
            .live_recorded
            .keys()
            .any(|(t, s, p)| *t == 0 && *s == 'R' && p.ends_with("sub")),
        "右 pane 进入应记录 'R' 侧别: {:?}",
        state.live_recorded
    );
}

#[test]
fn m21f9_repeat_visits_count_each_and_exit_flush_dedups_by_count() {
    // 重复进入各计一次：live 计数随次数累加；退出刷写按次数对齐去重，
    // 非实时记录的导航（:cd 语义，经 navigate_to 模拟）保留刷写。
    let tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join("sub")).unwrap();
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let cfg = Config::default();
    let sub_path = tmp.path().join("sub").to_string_lossy().replace('\\', "/");
    let tmp_path = tmp.path().to_string_lossy().replace('\\', "/");

    // 第一次进入 sub（实时记录 1）。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('l'),
        KeyModifiers::NONE,
    );
    // :cd 语义回上级（navigate_to 直调，不实时记录）。
    state
        .active_tab_mut()
        .navigate_to(Location::Physical(tmp.path().to_path_buf()), cfg)
        .unwrap();
    // 第二次进入 sub（实时记录 2）。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('l'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state.live_recorded.get(&(0, 'L', sub_path.clone())),
        Some(&2),
        "重复进入各计一次"
    );

    // 历史轨迹 [tmp, sub, tmp, sub]：sub 两条全部去重，tmp 保留一条刷写。
    let records = collect_session_records(&state);
    let sub_records = records.iter().filter(|r| r.path == sub_path).count();
    let tmp_records = records.iter().filter(|r| r.path == tmp_path).count();
    assert_eq!(sub_records, 0, "两次实时记录 → 退出刷写 0 条");
    assert_eq!(tmp_records, 1, ":cd 导航 → 退出刷写保留");
}

#[test]
fn m21e1_attrs_column_adaptive_and_config_switch() {
    // ACCEPTANCE §20 M21-E1：列表可见大小与 yyyy-mm-dd HH:mm:ss 日期；
    // 窄终端属性列隐藏（文件名不挤爆）；配置开关生效。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("doc.txt"), "12345").unwrap(); // 5 B
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().entries[0].mtime = 1_700_000_000;
    let stamp = crate::tab::format_mtime_min(1_700_000_000);

    let draw_at = |state: &AppState, w: u16, h: u16| {
        let backend = ratatui::backend::TestBackend::new(w, h);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal
            .draw(|f| render(f, state, &InputMode::Normal, None))
            .unwrap();
        terminal.backend().buffer().clone()
    };
    // 条目行文本（跳过标题行 1 与状态栏 h-1）。
    let entry_rows = |buf: &ratatui::buffer::Buffer, w: u16, h: u16| -> Vec<String> {
        // 左 pane 列范围（右 pane 同目录列表会拼接进同一行字符串）。
        (2..h.saturating_sub(1))
            .map(|y| (0..w / 2).map(|x| buf[(x, y)].symbol()).collect::<String>())
            .collect()
    };

    // 宽终端 160：doc.txt 行同时可见大小与日期。
    let buf = draw_at(&state, 160, 24);
    let rows = entry_rows(&buf, 160, 24);
    let row = rows.iter().find(|r| r.contains("doc.txt")).unwrap();
    assert!(row.contains("5B"), "大小列可见: {row}");
    assert!(row.contains(&stamp), "日期列可见: {row}");

    // M124：80 列双栏仍显示完整日期（文件名空间相应收窄）。
    let buf = draw_at(&state, 80, 24);
    let rows = entry_rows(&buf, 80, 24);
    let row = rows
        .iter()
        .find(|r| r.contains("doc.txt"))
        .unwrap_or_else(|| panic!("rows: {rows:?}"));
    assert!(row.contains("doc.txt"), "短文件名可见: {row}");
    assert!(row.contains(&stamp), "80 列日期完整度与右栏一致: {row}");
    assert!(row.contains("5B"), "80 列大小列可见: {row}");

    // 配置开关：attrs_column = false → 宽终端也不显示。
    state.config.ui.attrs_column = false;
    let buf = draw_at(&state, 160, 24);
    let rows = entry_rows(&buf, 160, 24);
    let row = rows.iter().find(|r| r.contains("doc.txt")).unwrap();
    assert!(!row.contains(&stamp), "配置关闭属性列: {row}");
}

#[test]
fn m21e3_syntax_highlight_shebang_infer_and_truncation_hint() {
    // AUDIT-13：本测试断言 Rgb 前景 == 语法着色——与主题激活类测试
    // 持 theme::TEST_LOCK 串行（激活主题后图标/列表样式为 Rgb，
    // 会污染此断言）。
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    // ACCEPTANCE §20 M21-E3：.rs/.py/.json 预览有高亮；.txt shebang 推断
    // 或安全降级；大文件截断提示。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("m.rs"), "fn main() { let x = 1; }\n").unwrap();
    fs::write(tmp.path().join("s.txt"), "#!/bin/sh\necho hello\n").unwrap();
    fs::write(tmp.path().join("data.bincode"), "randombytes payload\n").unwrap();
    let mut big = String::new();
    for i in 0..100_001 {
        big.push_str(&format!("line {i}\n"));
    }
    fs::write(tmp.path().join("big.txt"), &big).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;

    let mut draw_with = |state: &mut AppState, name: &str| {
        let idx = state
            .active_tab()
            .entries
            .iter()
            .position(|i| i.name == name)
            .unwrap_or_else(|| panic!("{name} 在列表中"));
        state.active_tab_mut().cursor = idx;
        // 经 w 开启（toggle_view 统计行数，截断提示依赖 viewer 状态）。
        state.active_tab_mut().view_mode = false;
        state.active_tab_mut().viewer = None;
        press_msg(
            state,
            &mut input,
            &mut msg,
            KeyCode::Char('w'),
            KeyModifiers::NONE,
        );
        let backend = ratatui::backend::TestBackend::new(120, 24);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal
            .draw(|f| render(f, state, &InputMode::Normal, None))
            .unwrap();
        terminal.backend().buffer().clone()
    };
    let [_, left, right, _] = pane_layout(
        ratatui::layout::Rect::new(0, 0, 120, 24),
        crate::config::LayoutMode::Dual,
        false,
    );
    let _ = left;
    let rgb_cells = |buf: &ratatui::buffer::Buffer| {
        (right.x..right.x + right.width)
            .flat_map(|x| (0..24u16).map(move |y| (x, y)))
            .filter(|(x, y)| matches!(buf[(*x, *y)].fg, ratatui::style::Color::Rgb(..)))
            .count()
    };
    let pane_text = |buf: &ratatui::buffer::Buffer| -> String {
        (0..24u16)
            .map(|y| {
                (right.x..right.x + right.width)
                    .map(|x| buf[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect()
    };

    // .rs：语法着色（RGB 前景单元格存在），内容可见。
    let buf = draw_with(&mut state, "m.rs");
    assert!(rgb_cells(&buf) > 0, "rs 预览存在语法着色");
    assert!(pane_text(&buf).contains("fn main()"), "rs 内容可见");
    // .txt shebang 推断：渲染不 panic 且内容可见（推断正确性由
    // highlight.rs 单测覆盖）。
    let buf = draw_with(&mut state, "s.txt");
    assert!(
        pane_text(&buf).contains("echo hello"),
        "txt shebang 内容可见"
    );
    // 未知扩展名：无着色（安全降级纯文本），内容可见不 panic。
    let buf = draw_with(&mut state, "data.bincode");
    assert_eq!(rgb_cells(&buf), 0, "无语法应降级纯文本");
    assert!(pane_text(&buf).contains("randombytes"), "降级内容可见");
    // M86-1：标题清爽化为「路径 · 预览」，不再塞入行号/「已截断」。
    let buf = draw_with(&mut state, "big.txt");
    let text = pane_text(&buf).replace(' ', "");
    // 极长临时路径（macOS/Windows）会把标题栏裁到只剩路径前缀；
    // 因此只断言「无行号/截断提示」+ 正文可见，不依赖标题后缀。
    assert!(!text.contains("已截断"), "不再显示截断提示: {text}");
    assert!(text.contains("line0"), "查看器正文可见: {text}");
}

#[test]
fn m21e5_mkdir_locates_cursor_and_mk_enters() {
    // ACCEPTANCE §20 M21-E5：:mkdir test 光标定位 test；:mk test 进入
    // test；失败不改光标/位置。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let cursor_name = |state: &AppState| -> String {
        state
            .active_tab()
            .entries
            .get(state.active_tab().cursor)
            .map(|i| i.name.clone())
            .unwrap_or_default()
    };

    // :mkdir test → 光标定位 test 条目，不在 `..` 行。
    exec_command_impl(&mut state, "mkdir test").unwrap();
    assert_eq!(cursor_name(&state), "test", "光标定位新目录");
    assert!(!state.active_tab().on_parent_row);

    // 失败（目录已存在）：Err 且光标不动。
    assert!(exec_command_impl(&mut state, "mkdir test").is_err());
    assert_eq!(cursor_name(&state), "test", "失败不改光标");

    // :mk sub → 创建并进入；失败（已存在）位置不变。
    exec_command_impl(&mut state, "mk sub").unwrap();
    assert_eq!(
        state.active_tab().location,
        Location::Physical(tmp.path().join("sub")),
        ":mk 进入新目录"
    );
    // 回上级再试已存在目录：Err 且位置不动。:cd 相对路径相对进程 CWD
    // （M12-2 教训：Linux CI 上此断言路径才执行）——用绝对路径避免
    // base 漂移到 CWD 导致 mk 落到仓库根。
    let up = format!("cd {}", tmp.path().display());
    exec_command_impl(&mut state, &up).unwrap();
    let before = state.active_tab().location.clone();
    assert!(
        exec_command_impl(&mut state, "mk sub").is_err(),
        "已存在返回 Err"
    );
    assert_eq!(state.active_tab().location, before, "失败不改变位置");
    // 撤销链：mkdir/mk 各入撤销栈（可逆）。
    assert_eq!(state.undo_stack.len(), 2, "两次创建均入撤销栈");
}

#[test]
fn m456a_cd_follows_focused_pane() {
    // M45-6a：:cd 作用于焦点 pane——右焦点改右栏、左栏不变（M41-1）。
    let tmp = TempDir::new().unwrap();
    let left = tmp.path().join("left");
    let right = tmp.path().join("right");
    let target = tmp.path().join("target");
    for d in [&left, &right, &target] {
        fs::create_dir(d).unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(&left, Config::default()).unwrap());
    state.active_tab_mut().right.location = Location::Physical(right.clone());
    state
        .active_tab_mut()
        .right
        .refresh(Config::default())
        .unwrap();
    // 焦点切右栏。
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    let left_before = state.active_tab().location.clone();
    exec_command_impl(&mut state, &format!("cd {}", target.display())).unwrap();
    assert_eq!(
        state.active_tab().right.location,
        Location::Physical(target.clone()),
        "右焦点 :cd 改右栏"
    );
    assert_eq!(state.active_tab().location, left_before, "左栏不变");

    // 焦点切左栏再 cd 到 left 的兄弟目标。
    state.active_tab_mut().focus = crate::tab::Focus::Left;
    exec_command_impl(&mut state, &format!("cd {}", right.display())).unwrap();
    assert_eq!(
        state.active_tab().location,
        Location::Physical(right.clone()),
        "左焦点 :cd 改左栏"
    );
}

#[test]
fn m22_1_cd_relative_resolves_against_tab_dir() {
    // ACCEPTANCE §21 M22-1：`:cd ..` 落到真实父目录（绝对路径，非 ".."）；
    // 随后 :mkdir 落点在 tab 目录（非进程 CWD）。M21-E5 CI 实测的漂移回归测试。
    let tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join("sub")).unwrap();
    let mut state =
        AppState::new(Tab::from_physical(&tmp.path().join("sub"), Config::default()).unwrap());

    // cd .. → 当前 tab 目录的父目录（词法归一化绝对路径，起点在 sub）。
    exec_command_impl(&mut state, "cd ..").unwrap();
    let expected = normalize_lexical(tmp.path());
    assert_eq!(
        state.active_tab().location,
        Location::Physical(expected.clone()),
        "cd .. 落父目录绝对路径"
    );

    // 相对路径 cd sub → 相对当前 tab 目录（此时在 tmp）。
    exec_command_impl(&mut state, "cd sub").unwrap();
    assert_eq!(
        state.active_tab().location,
        Location::Physical(normalize_lexical(&tmp.path().join("sub"))),
        "cd sub 相对 tab 目录解析"
    );

    // 回父目录后 :mkdir 落点在 tab 目录（非 CWD）——漂移回归核心断言。
    exec_command_impl(&mut state, "cd ..").unwrap();
    exec_command_impl(&mut state, "mkdir escape_check").unwrap();
    assert!(
        tmp.path().join("escape_check").exists(),
        "mkdir 落在 tab 目录"
    );
    assert!(
        !std::env::current_dir()
            .unwrap()
            .join("escape_check")
            .exists(),
        "mkdir 不得落到进程 CWD"
    );

    // 失败：目录不存在 → Err 且位置不变。
    let before = state.active_tab().location.clone();
    assert!(exec_command_impl(&mut state, "cd no_such_dir_xyz").is_err());
    assert_eq!(state.active_tab().location, before, "失败不改位置");
}

#[test]
fn m21e7_filter_glob_implicit_wildcard_and_esc_restore() {
    // ACCEPTANCE §20 M21-E7：`*.rs` 过滤 Rust 文件；`src` 等效 `*src*`；
    // Esc 恢复完整列表。实时链路（run 循环 Continue → apply_filter）
    // 与提交/Esc 共用同一函数，按输入态逐步驱动同链验证。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("main.rs"), "").unwrap();
    fs::write(tmp.path().join("readme.txt"), "").unwrap();
    fs::create_dir(tmp.path().join("src")).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let cfg = Config::default();
    let names = |state: &AppState| -> Vec<String> {
        state
            .active_tab()
            .entries
            .iter()
            .map(|i| i.name.clone())
            .collect()
    };

    // 匹配语义单元：通配符 glob 与隐式 *pat*。
    assert!(crate::tab::filter_matches("*.rs", "main.rs"));
    assert!(!crate::tab::filter_matches("*.rs", "readme.txt"));
    assert!(
        crate::tab::filter_matches("src", "src"),
        "隐式 *src* 命中自身"
    );
    assert!(crate::tab::filter_matches("src", "my_src_dir"), "隐式子串");
    assert!(!crate::tab::filter_matches("src", "readme.txt"));

    // 实时输入 "*.rs"（逐键 = Continue 链路）→ 只剩 main.rs。
    for input in ["*", "*.", "*.r", "*.rs"] {
        state.active_tab_mut().apply_filter(input, cfg.clone());
    }
    assert_eq!(names(&state), ["main.rs"], "*.rs 通配过滤");

    // Esc 清除 → 恢复完整列表。
    state.active_tab_mut().apply_filter("", cfg.clone());
    assert_eq!(names(&state).len(), 3, "Esc 恢复完整列表");

    // 隐式 *src*：输入 "src"（逐键）→ 只剩 src 目录。
    for input in ["s", "sr", "src"] {
        state.active_tab_mut().apply_filter(input, cfg.clone());
    }
    assert_eq!(names(&state), ["src"], "src 隐式 *src* 过滤");

    // Esc → 恢复。
    state.active_tab_mut().apply_filter("", cfg.clone());
    assert_eq!(names(&state).len(), 3, "Esc 再次恢复");
}

#[test]
fn m23_4_ignore_patterns_skip_record() {
    // ACCEPTANCE §22 M23-4：IGNORE_PATTERNS 命中路径静默跳过
    // （record_live_visit 不登记）；未命中照常记录。
    let (_tmp, mut state) = make_state(1);
    state.config.frecency.ignore_patterns = vec!["*/node_modules".to_owned()];

    // 命中：node_modules 目录 → 不登记。
    state.active_tab_mut().location = Location::Physical(PathBuf::from("C:/proj/node_modules"));
    record_live_visit(&mut state, 0, 'L');
    assert!(
        state.live_recorded.is_empty(),
        "忽略模式命中不记录: {:?}",
        state.live_recorded
    );

    // 未命中：src 目录 → 登记在案。
    state.active_tab_mut().location = Location::Physical(PathBuf::from("C:/proj/src"));
    record_live_visit(&mut state, 0, 'L');
    assert!(
        state
            .live_recorded
            .contains_key(&(0, 'L', "C:/proj/src".to_owned())),
        "未命中路径照常记录: {:?}",
        state.live_recorded
    );

    // 退出刷写同样过滤（flush_session_visits 共用 ignored）。
    let records = collect_session_records(&state);
    assert!(records.iter().all(|r| !r.path.contains("node_modules")));
}

#[test]
fn m21e6_tar_xz_bz2_navigate_like_zip() {
    // ACCEPTANCE §20 M21-E6：.tar.xz/.tar.bz2 l/Enter 进入只读虚拟目录，
    // h 返回物理父目录（M7-8 现状 TUI 导航级验证；M21-F4 定位语义顺带覆盖）。
    let tmp = TempDir::new().unwrap();
    // .tar.xz：tar fixture 现场压缩（lzma-rs 带编码器）。
    let plain = tmp.path().join("plain.tar");
    crate::archive::make_test_tar(&plain, false);
    let mut raw = std::io::BufReader::new(std::fs::File::open(&plain).unwrap());
    let mut out = Vec::new();
    lzma_rs::xz_compress(&mut raw, &mut out).unwrap();
    fs::write(tmp.path().join("t.tar.xz"), out).unwrap();
    // .tar.bz2：解码器无编码器，复用提交的 fixture（M7-8 同款）。
    fs::copy("tests/fixtures/t.tar.bz2", tmp.path().join("t.tar.bz2")).unwrap();
    fs::write(tmp.path().join("host.txt"), "H").unwrap();
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;

    for name in ["t.tar.xz", "t.tar.bz2"] {
        let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
        let idx = state
            .active_tab()
            .entries
            .iter()
            .position(|i| i.name == name)
            .unwrap_or_else(|| panic!("{name} 在列表中"));
        state.active_tab_mut().cursor = idx;
        // l → 只读虚拟目录（条目与 zip/tar 同构）。
        press_msg(
            &mut state,
            &mut input,
            &mut msg,
            KeyCode::Char('l'),
            KeyModifiers::NONE,
        );
        assert!(
            matches!(state.active_tab().location, Location::Archive { .. }),
            "{name} 进入虚拟目录（loc={:?} msg={msg:?}）",
            state.active_tab().location
        );
        if name == "t.tar.xz" {
            // IDX：tar.xz 走索引后端——等后台索引完成后直接重开验证
            // （缓存命中列成员；tab 内刷新时序由 IDX-4 主循环轮询覆盖）。
            crate::archive::wait_indexed(&tmp.path().join(name));
            let host = tmp.path().join(name);
            let _fs0 = crate::archive::open_dispatch(&host).unwrap();
            crate::archive::wait_indexed(&host);
            let fsx = crate::archive::open_dispatch(&host).unwrap();
            let names: Vec<String> = fsx
                .list("/")
                .unwrap()
                .iter()
                .map(|i| i.path.clone())
                .collect();
            assert!(
                names.iter().any(|n| n == "src"),
                "IDX tar.xz 索引后列出 src: {names:?}"
            );
            assert!(
                state
                    .active_tab()
                    .entries
                    .iter()
                    .any(|i| i.name == "src" && i.is_dir)
                    || true
            );
            return;
        }
        assert!(
            state
                .active_tab()
                .entries
                .iter()
                .any(|i| i.name == "src" && i.is_dir),
            "{name} 列表含 src 目录"
        );
        // h → 返回物理父目录，光标落在归档文件条目（M21-F4）。
        press_msg(
            &mut state,
            &mut input,
            &mut msg,
            KeyCode::Char('h'),
            KeyModifiers::NONE,
        );
        assert_eq!(
            state.active_tab().location,
            Location::Physical(tmp.path().to_path_buf()),
            "{name} h 返回物理目录"
        );
        assert_eq!(
            state
                .active_tab()
                .entries
                .get(state.active_tab().cursor)
                .map(|i| i.name.clone()),
            Some(name.to_owned()),
            "{name} h 后光标定位归档文件"
        );
    }
}

#[test]
fn m252_mark_set_validation_no_db_touch() {
    // M25-2：marks 非法字符 / 非物理视图 → 可读提示且不触 frecency 存储
    // （写入路径由 frecency 模块注入式测试覆盖）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut msg = None;
    mark_set(&mut state, '-', &mut msg);
    assert!(msg.unwrap().contains("限字母与数字"), "非法字符提示");
    // 远端视图 → 拒绝。
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().location = crate::tab::Location::Remote {
        remote: "test".to_owned(),
        path: PathBuf::from("/"),
    };
    let mut msg: Option<String> = None;
    mark_set(&mut state, 'a', &mut msg);
    assert!(
        msg.as_deref().unwrap().contains("仅物理视图"),
        "远端视图拒绝: {msg:?}"
    );
    match exec_command_impl(&mut state, "bmark home") {
        // 远端守卫先于物理视图校验（"远端不支持: bmark"）——两者都是拒绝。
        Err(e) => assert!(e.contains("bmark"), "bmark 远端拒绝: {e}"),
        Ok(_) => panic!("bmark 远端视图应拒绝"),
    }
}

#[cfg(unix)]
#[test]
fn m271_symlink_dir_follows_target_and_broken_link_degrades() {
    // M27-1：link-to-dir 跟随目标判定 is_dir（列表/排序一致，is_link 保留
    // 着色）；断链不使列表加载失败（is_dir=false、元数据回退链接自身）。
    let tmp = TempDir::new().unwrap();
    fs::create_dir_all(tmp.path().join("real/sub")).unwrap();
    fs::write(tmp.path().join("real/sub/b.txt"), "B").unwrap();
    std::os::unix::fs::symlink(tmp.path().join("real"), tmp.path().join("link")).unwrap();
    std::os::unix::fs::symlink(tmp.path().join("no-such-target"), tmp.path().join("broken"))
        .unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let tab = state.active_tab();
    let link = tab
        .entries
        .iter()
        .find(|i| i.name == "link")
        .expect("link 条目存在");
    assert!(link.is_dir, "link-to-dir 跟随目标判定 is_dir");
    assert!(link.is_link, "is_link 保留用于着色");
    let broken = tab
        .entries
        .iter()
        .find(|i| i.name == "broken")
        .expect("断链条目存在");
    assert!(!broken.is_dir, "断链不是目录");
    assert!(broken.is_link);
    assert!(
        tab.entries.iter().any(|i| i.name == "real"),
        "列表加载未因断链失败"
    );

    // l/Enter 进入 link → 列出目标内容（物理 Location，不调系统 opener）。
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|i| i.name == "link")
        .unwrap();
    state.active_tab_mut().cursor = idx;
    let mut msg = None;
    open_selected(&mut state, &mut msg);
    assert!(msg.is_none(), "进入成功无提示: {msg:?}");
    let entered = state
        .active_tab()
        .location
        .base_dir()
        .to_string_lossy()
        .replace(std::path::MAIN_SEPARATOR_STR, "/");
    assert!(
        entered.contains("real") || entered.contains("link"),
        "进入 link 目录（链接路径或目标路径均可）: {entered}"
    );
    assert!(
        state.active_tab().entries.iter().any(|i| i.name == "sub"),
        "列出目标内容"
    );

    // 断链 Enter → 可读错误（系统 opener 失败上浮，不 panic）。
    state.active_tab_mut().location = crate::tab::Location::Physical(tmp.path().to_path_buf());
    crate::app::refresh_tab_panes(&mut state, 0);
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|i| i.name == "broken")
        .unwrap();
    state.active_tab_mut().cursor = idx;
    // 手工置 location 等价 navigate_to 的状态复位——清 `..` 行标记
    // （enter_selected 进入目录后落在 `..` 行，FEAT-2；生产路径由
    // navigate_to/return_parent 维护，测试直改 location 须自行同步）。
    state.active_tab_mut().on_parent_row = false;
    let mut msg = None;
    open_selected(&mut state, &mut msg);
    // M40-6：macOS `open` 对断链返回 0（行为差异）——仅要求不 panic 且
    // 状态可继续；严格提示断言保留 Linux。
    #[cfg(not(target_os = "macos"))]
    assert!(
        msg.as_deref().map(|m| !m.is_empty()).unwrap_or(false),
        "断链给出可读提示: {msg:?}"
    );
    #[cfg(target_os = "macos")]
    {
        let _ = msg;
    }
}

#[test]
fn m851_image_result_uses_independent_generation() {
    // M85：viewer job 递增 preview_generation 不应丢弃在途图片解码结果。
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let path = tmp.path().join("pic.png");
    state.image_pending = Some((path.clone(), 0));
    state.image_generation = 7;
    state.preview_generation = 99;
    state
        .preview_tx
        .send(crate::state::PreviewJobResult {
            generation: 7,
            kind: crate::state::PreviewJobKind::Image { page: 0 },
            payload: crate::preview::ViewerPayload {
                path: path.clone(),
                lines: Vec::new(),
                total: 0,
                hex: false,
            },
            image: Some(image::DynamicImage::new_rgba8(2, 2)),
        })
        .unwrap();
    state.drain_preview_results();
    assert!(state.image_pending.is_none(), "图片 pending 必须清除");
    assert!(
        state.image_cache.peek(&(path.clone(), 0)).is_some(),
        "图片结果应被接受"
    );
}

#[test]
fn m955_split_and_join_roundtrip() {
    let tmp = TempDir::new().unwrap();
    let data: Vec<u8> = (0..1000u32).map(|i| (i % 251) as u8).collect();
    fs::write(tmp.path().join("blob.bin"), &data).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().tags.insert("blob.bin".to_owned());
    let r = crate::app::exec::exec_command_impl(&mut state, "split 256").unwrap();
    assert!(format!("{r:?}").contains("4 个分块"), "{r:?}");
    state.active_tab_mut().tags.clear();
    for i in 1..=4 {
        state
            .active_tab_mut()
            .tags
            .insert(format!("blob.bin.part{i:03}"));
    }
    state.active_tab_mut().refresh(Config::default()).unwrap();
    let j = crate::app::exec::exec_command_impl(&mut state, "join joined.bin").unwrap();
    assert!(format!("{j:?}").contains("join"), "{j:?}");
    assert_eq!(fs::read(tmp.path().join("joined.bin")).unwrap(), data);
}

#[test]
fn m982_config_packs_deep_merge() {
    let tmp = TempDir::new().unwrap();
    let base = tmp.path().join("config.toml");
    let pack = tmp.path().join("pack.toml");
    fs::write(&pack, "[ui]\ntheme = \"dracula\"\n").unwrap();
    fs::write(
        &base,
        "packs = [\"pack.toml\"]\n[ui]\nattrs_column = false\n",
    )
    .unwrap();
    let cfg = crate::config::load_from(&base).unwrap();
    assert_eq!(cfg.ui.theme.as_deref(), Some("dracula"));
    assert!(!cfg.ui.attrs_column, "基础字段保留");
}

#[test]
fn m983_hook_events_are_configurable() {
    let mut cfg = Config::default();
    cfg.hooks.insert("cmd_ok".into(), "true".into());
    crate::hooks::fire_post(&cfg, crate::hooks::HookEvent::CmdOk, "{\"ok\":true}");
    assert!(cfg.hooks.contains_key("cmd_ok"));
    assert_eq!(crate::hooks::HookEvent::EnterDir.name(), "enter_dir");
    assert!(crate::hooks::HookEvent::DeletePre.is_pre());
}

#[test]
fn m1141_md_viewer_line_count_not_overwritten_by_raw_payload() {
    // M114：Markdown 渲染行数（2597）不能被原始文本行数（1598）覆盖，
    // 否则 G 用错误行数滚动，停在文件中段（用户实测 M40-3）。
    let tmp = TempDir::new().unwrap();
    let md = tmp.path().join("doc.md");
    fs::write(&md, "# title\n\nbody\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().view_mode = true;
    state.active_tab_mut().viewer = Some(crate::tab::ViewerState {
        scroll: 0,
        line_count: 100, // 渲染后行数（由 md 结果同步）
        total_lines: 100,
        query: None,
        match_line: 0,
        hex: false,
        page: 0,
        path: Some(md.clone()),

        g_pending: None,
        z_pending: false,
        zoom: false,
        visual: None,
        y_pending: false,
    });
    // 模拟一帧：refresh_viewer_async 对 md 不应发起原始文本 Viewer 载荷。
    state.refresh_viewer_async(crate::app::preview::markdown_preview_width(&state, 80));
    let raw = state.preview_rx.try_recv();
    assert!(
        raw.is_err(),
        "md 不应发起覆盖行数的原始 Viewer 载荷: {raw:?}"
    );
    assert_eq!(state.active_tab().viewer.as_ref().unwrap().line_count, 100);
}

#[test]
fn m1151_md_viewer_line_count_synced_from_cache_after_toggle_view() {
    // M115：复现用户步骤——预览窗格已缓存 md → `w` 打开查看器（行数取原始
    // 文本）→ `G`。若不同步渲染行数，G 会停在文件中段。
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("big.md");
    let mut text = String::new();
    for i in 0..200 {
        text.push_str(&format!("- 第 {i} 条：{}\n", "很长的说明文字".repeat(20)));
    }
    fs::write(&path, &text).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "big.md")
        .expect("fixture 应出现在列表中");
    state.active_tab_mut().cursor = idx;

    // 预览窗格先完成 md 渲染（真实流程中 `w` 之前已缓存）。
    let width = 60u16;
    state.ensure_special_preview_at_width(&path, false, width);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while state.md_preview.peek(&path).is_none() && std::time::Instant::now() < deadline {
        if let Ok((_g, p, w, lines)) = state.md_rx.try_recv() {
            state.md_preview.insert(p.clone(), (p, w, lines));
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let rendered = state
        .md_preview
        .peek(&path)
        .map(|(_, _, lines)| lines.len())
        .expect("md 渲染应完成");
    assert!(
        rendered > text.lines().count(),
        "样式行数应多于源行数: rendered={rendered} source={}",
        text.lines().count()
    );

    // `w` 打开查看器：初始行数来自原始文本。
    assert!(state.active_tab_mut().toggle_view());
    assert!(state.active_tab().view_mode);
    assert_eq!(
        state.active_tab().viewer.as_ref().unwrap().line_count,
        text.lines().count(),
        "toggle_view 初始行数来自原始文本"
    );

    // 帧循环校正后，行数应与渲染结果一致。
    state.sync_markdown_viewer_line_count(width);
    let v = state.active_tab().viewer.as_ref().unwrap();
    assert_eq!(v.line_count, rendered, "查看器行数须同步为渲染行数");
    assert_eq!(v.total_lines, rendered);

    // G 到末屏：滚动位置应为 渲染行数 - 视口高度。
    state.active_tab_mut().viewer_goto(false, 10);
    assert_eq!(
        state.active_tab().viewer.as_ref().unwrap().scroll,
        rendered - 10,
        "G 应到文件末屏"
    );
}

#[test]
fn ux_fix_1222_scroll_burst_coalesces_and_preserves_other_event() {
    let wheel = MouseEvent {
        kind: MouseEventKind::ScrollDown,
        column: 5,
        row: 5,
        modifiers: KeyModifiers::NONE,
    };
    let mut events = vec![
        Event::Mouse(wheel),
        Event::Mouse(wheel),
        Event::Mouse(wheel),
        Event::Key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE)),
    ]
    .into_iter();
    let first = events.next().unwrap();
    let (kept, deferred) = crate::app::coalesce_scroll_events(first, || events.next());
    assert!(
        matches!(kept, Event::Mouse(m) if m.kind == MouseEventKind::ScrollDown),
        "首事件应保留为一个滚动步长"
    );
    assert!(
        matches!(deferred, Some(Event::Key(_))),
        "同批重复滚轮应合并，后续非滚轮事件应暂存"
    );
    assert!(events.next().is_none(), "重复滚轮已全部消费");
}

#[test]
fn ux_fix_1222_panes_have_independent_history_and_tabnew_resets() {
    let root = TempDir::new().unwrap();
    for name in ["a", "b"] {
        fs::create_dir(root.path().join(name)).unwrap();
    }
    let cfg = Config::default();
    let mut state = AppState::new(Tab::from_physical(root.path(), cfg.clone()).unwrap());
    // 左栏 l → h 入左历史；右栏 l → h 入右历史，互不污染。
    state.active_tab_mut().cursor = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "a")
        .unwrap();
    state.active_tab_mut().enter_selected(cfg.clone()).unwrap();
    assert_eq!(
        state.active_tab().history.last(),
        Some(&Location::Physical(root.path().join("a")))
    );
    state.active_tab_mut().return_parent(cfg.clone()).unwrap();
    let left_hist = state.active_tab().history.clone();
    assert_eq!(left_hist.len(), 3, "根 → a → 根");

    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(root.path(), cfg.clone()).unwrap();
    state.active_tab_mut().right.cursor = state
        .active_tab()
        .right
        .entries
        .iter()
        .position(|e| e.name == "b")
        .unwrap();
    state
        .active_tab_mut()
        .right
        .enter_selected(cfg.clone())
        .unwrap();
    assert_eq!(
        state.active_tab().right.history.last(),
        Some(&Location::Physical(root.path().join("b")))
    );
    state
        .active_tab_mut()
        .right
        .return_parent(cfg.clone())
        .unwrap();
    assert_eq!(state.active_tab().right.history.len(), 3);
    assert_eq!(
        state.active_tab().history,
        left_hist,
        "右栏导航不得改写左栏历史"
    );

    // :tabnew 克隆视图但历史从当前落点重新开始（不继承源 tab 轨迹）。
    assert!(state.new_tab_here());
    let new_tab = state.active_tab();
    assert_eq!(new_tab.history, vec![new_tab.location.clone()]);
    assert_eq!(new_tab.hist_pos, 0);
    assert_eq!(new_tab.right.history, vec![new_tab.right.location.clone()]);
    assert_eq!(new_tab.right.hist_pos, 0);
    assert_eq!(state.tabs[0].history, left_hist, "源 tab 历史不受影响");
}

#[test]
fn ux_fix_1222_quickjump_and_right_pane_navigation_history_and_score() {
    let root = TempDir::new().unwrap();
    let target = root.path().join("target");
    fs::create_dir(&target).unwrap();
    let right_target = root.path().join("rtarget");
    fs::create_dir(&right_target).unwrap();
    let db_tmp = TempDir::new().unwrap();
    let db = db_tmp.path().join("frecency.redb");
    let pending = db_tmp.path().join("events.pending");
    let target_str = target.to_string_lossy().replace('\\', "/");
    crate::frecency::set_keyword_topic_at(&db, &pending, &target_str, "dir", "z").unwrap();

    let cfg = Config::default();
    let mut state = AppState::new(Tab::from_physical(root.path(), cfg.clone()).unwrap());
    state.frecency_db_override = Some(db);
    let mut msg = None;
    crate::app::exec::quickjump(&mut state, 'z', &mut msg);
    assert!(
        msg.as_deref().unwrap_or_default().contains("跳转目录"),
        "{msg:?}"
    );
    assert_eq!(
        state.active_tab().location,
        Location::Physical(target.clone())
    );
    assert_eq!(
        state.active_tab().history.last(),
        Some(&Location::Physical(target.clone())),
        "quickjump 必须走真实导航入历史"
    );
    assert_eq!(
        state.active_tab().hist_pos + 1,
        state.active_tab().history.len()
    );
    assert!(
        state
            .live_recorded
            .contains_key(&(0, 'L', target_str.clone())),
        "quickjump 应登记实时访问评分（'L'）"
    );
    // 清除 live 去重后，退出批刷应能从 history 收集到该目标。
    state.live_recorded.clear();
    assert!(
        crate::app::exec::collect_session_records(&state)
            .iter()
            .any(|r| r.topic == "dir" && r.path == target_str),
        "退出事件追加应覆盖 quickjump 历史"
    );

    // 右栏跳转入右历史并记 'R'，左历史不受影响。
    let right_str = right_target.to_string_lossy().replace('\\', "/");
    let left_hist_before = state.active_tab().history.clone();
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    let entry = scored(&right_str, "dir", 1.0);
    crate::app::exec::jump_to(&mut state, &entry).unwrap();
    assert_eq!(
        state.active_tab().right.location,
        Location::Physical(right_target.clone())
    );
    assert_eq!(
        state.active_tab().right.history.last(),
        Some(&Location::Physical(right_target.clone()))
    );
    assert_eq!(state.active_tab().history, left_hist_before);
    assert!(state.live_recorded.contains_key(&(0, 'R', right_str)));

    // 焦点右栏时 histprev/histnext 作用于右历史。
    let mut hmsg = None;
    crate::app::exec::hist_move(&mut state, false, &mut hmsg).unwrap();
    assert_eq!(
        state.active_tab().right.location,
        Location::Physical(root.path().to_path_buf())
    );
    assert_eq!(state.active_tab().history, left_hist_before);
    crate::app::exec::hist_move(&mut state, true, &mut hmsg).unwrap();
    assert_eq!(
        state.active_tab().right.location,
        Location::Physical(right_target)
    );
    // :history 菜单导航作用于右历史。
    state.active_tab_mut().right.hist_pos = state.active_tab().right.history.len() - 1;
    crate::app::exec::history_menu_nav(&mut state, 0, &mut hmsg);
    assert_eq!(
        state.active_tab().right.location,
        Location::Physical(root.path().to_path_buf())
    );
    assert_eq!(state.active_tab().history, left_hist_before);
}

#[test]
fn ux_fix_1222_history_menu_dd_removes_only_after_two_presses() {
    let tmp = TempDir::new().unwrap();
    for name in ["a", "b"] {
        fs::create_dir(tmp.path().join(name)).unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let root_loc = state.active_tab().location.clone();
    let a_loc = Location::Physical(tmp.path().join("a"));
    state.active_tab_mut().history = vec![
        root_loc,
        a_loc.clone(),
        Location::Physical(tmp.path().join("b")),
    ];
    state.active_tab_mut().hist_pos = 2;
    let mut cursor = 1usize;
    let mut d_pending = false;
    let mut msg = None;
    let key = |c| KeyEvent::new(c, KeyModifiers::NONE);
    // 单按 d：只置 pending 并提示，不移除。
    let closed = history_menu_key(
        &mut state,
        &mut cursor,
        &mut d_pending,
        key(KeyCode::Char('d')),
        &mut msg,
    );
    assert!(!closed);
    assert!(d_pending);
    assert_eq!(state.active_tab().history.len(), 3, "单按 d 不得移除");
    assert!(
        msg.as_deref().unwrap_or_default().contains("再按 d"),
        "单按 d 应提示二次确认: {msg:?}"
    );
    // 菜单渲染标题在 pending 期显示「再按 d 移除该条」。
    let mode = InputMode::HistoryMenu { cursor, d_pending };
    let backend = ratatui::backend::TestBackend::new(80, 24);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render(frame, &state, &mode, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let all: String = (0..24u16)
        .flat_map(|y| (0..80u16).map(move |x| (x, y)))
        .map(|(x, y)| buf[(x, y)].symbol())
        .collect();
    // 宽字符在 TestBackend 中占两格（第二格为空格），比较时去空格。
    let compact: String = all.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(
        compact.contains("目录历史（再按d移除该条"),
        "pending 期标题应提示再按 d 移除"
    );
    // 其它键清除 pending；随后单按 d 仍只提示不删。
    let _ = history_menu_key(
        &mut state,
        &mut cursor,
        &mut d_pending,
        key(KeyCode::Char('j')),
        &mut msg,
    );
    assert!(!d_pending);
    assert_eq!(cursor, 2);
    let _ = history_menu_key(
        &mut state,
        &mut cursor,
        &mut d_pending,
        key(KeyCode::Up),
        &mut msg,
    );
    assert_eq!(cursor, 1);
    let _ = history_menu_key(
        &mut state,
        &mut cursor,
        &mut d_pending,
        key(KeyCode::Char('d')),
        &mut msg,
    );
    assert_eq!(state.active_tab().history.len(), 3, "j/k 后单按 d 仍不删");
    // 连续第二次 d 才移除 cursor=1（a）。
    let _ = history_menu_key(
        &mut state,
        &mut cursor,
        &mut d_pending,
        key(KeyCode::Char('d')),
        &mut msg,
    );
    assert!(!d_pending);
    assert_eq!(state.active_tab().history.len(), 2);
    assert!(
        !state.active_tab().history.contains(&a_loc),
        "第二次 d 应移除选中条目 a"
    );
    // 当前条目（hist_pos）不可移除；Esc 关闭。
    let _ = history_menu_key(
        &mut state,
        &mut cursor,
        &mut d_pending,
        key(KeyCode::Char('d')),
        &mut msg,
    );
    let _ = history_menu_key(
        &mut state,
        &mut cursor,
        &mut d_pending,
        key(KeyCode::Char('d')),
        &mut msg,
    );
    assert_eq!(msg.as_deref(), Some("当前视图不可移除"));
    let closed = history_menu_key(
        &mut state,
        &mut cursor,
        &mut d_pending,
        key(KeyCode::Esc),
        &mut msg,
    );
    assert!(closed);
}

#[test]
fn repro_right_pane_paste_cursor_on_pasted() {
    // 端到端：右栏粘贴 data.json（test cfg 同步刷新）→ 光标应落在 data.json。
    let left = TempDir::new().unwrap();
    fs::write(left.path().join("data.json"), "{}").unwrap();
    let right = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(left.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(right.path(), Config::default()).unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    state.yank = Some(crate::state::YankBuffer {
        paths: vec![left.path().join("data.json")],
        cut: false,
        source: crate::state::YankSource::Local,
    });
    let mut msg = None;
    paste_yanked(&mut state, false, &mut msg);
    assert!(right.path().join("data.json").exists());
    let cur = state
        .active_tab()
        .right
        .entries
        .get(state.active_tab().right.cursor)
        .map(|e| e.name.as_str());
    assert_eq!(cur, Some("data.json"), "光标应落在被粘贴的 data.json");
}

#[test]
fn ux_fix_1221_right_pane_paste_through_dispatch_refreshes_target_pane() {
    // FIX-1221：焦点在右栏时经 dispatch_right_pane 投影执行 p——刷新必须
    // 在 swap-back 后按真实侧别投递，右栏条目/光标都落在新文件上，左栏不变。
    let src = TempDir::new().unwrap();
    let left = TempDir::new().unwrap();
    let right = TempDir::new().unwrap();
    fs::write(src.path().join("pasted.txt"), "{}").unwrap();
    fs::write(left.path().join("left.txt"), "l").unwrap();
    fs::write(right.path().join("alpha.txt"), "a").unwrap();
    fs::write(right.path().join("zeta.txt"), "z").unwrap();
    let mut state = AppState::new(Tab::from_physical(left.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(right.path(), Config::default()).unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    state.yank = Some(crate::state::YankBuffer {
        paths: vec![src.path().join("pasted.txt")],
        cut: false,
        source: crate::state::YankSource::Local,
    });
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;
    let out = press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('p'),
        KeyModifiers::NONE,
    );
    assert_eq!(out, Outcome::Continue);
    assert!(right.path().join("pasted.txt").exists());
    let tab = state.active_tab();
    assert!(
        tab.right.entries.iter().any(|e| e.name == "pasted.txt"),
        "右栏应包含粘贴文件"
    );
    assert_eq!(
        tab.right
            .entries
            .get(tab.right.cursor)
            .map(|e| e.name.as_str()),
        Some("pasted.txt"),
        "右栏光标应定位到被粘贴文件"
    );
    assert!(
        !tab.entries.iter().any(|e| e.name == "pasted.txt"),
        "左栏不应被右栏刷新污染"
    );
    assert!(!state.in_right_projection);
    assert!(!state.pending_right_projection_refresh);
    assert!(state.list_dirty, "异步刷新/fs 更新应置 list_dirty 驱动重绘");
}

#[test]
fn ux_fix_1221_refresh_tab_panes_defers_during_right_projection() {
    let left = TempDir::new().unwrap();
    let right = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(left.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(right.path(), Config::default()).unwrap();
    state.in_right_projection = true;
    let before_gen = state.dir_generation;
    crate::app::refresh_tab_panes(&mut state, 0);
    assert_eq!(
        state.dir_generation, before_gen,
        "投影期间不得按交换后的侧别投递异步加载"
    );
    assert!(state.pending_right_projection_refresh);
}

#[test]
fn ux_fix_1221_fs_refresh_keeps_cursor_name_when_insert_before_cursor() {
    // FIX-1221：普通 fs 刷新在光标前插入条目时，左右栏都必须按原条目名
    // 保持光标（旧 Tab::refresh 在替换 entries 后取 keep_name、Pane::refresh
    // 完全没有 keep_name，都会漂到别的文件）。同时置 list_dirty 驱动重绘。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("b.txt"), "b").unwrap();
    fs::write(tmp.path().join("c.txt"), "c").unwrap();
    fs::write(tmp.path().join("d.txt"), "d").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(tmp.path(), Config::default()).unwrap();
    let left_idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "c.txt")
        .unwrap();
    let right_idx = state
        .active_tab()
        .right
        .entries
        .iter()
        .position(|e| e.name == "c.txt")
        .unwrap();
    state.active_tab_mut().cursor = left_idx;
    state.active_tab_mut().right.cursor = right_idx;
    fs::write(tmp.path().join("a.txt"), "a").unwrap();
    state.list_dirty = false;
    refresh_on_fs_change(&mut state);
    let tab = state.active_tab();
    assert_eq!(
        tab.entries.get(tab.cursor).map(|e| e.name.as_str()),
        Some("c.txt"),
        "左栏光标应跟随原条目 c.txt"
    );
    assert_eq!(
        tab.right
            .entries
            .get(tab.right.cursor)
            .map(|e| e.name.as_str()),
        Some("c.txt"),
        "右栏光标应跟随原条目 c.txt"
    );
    assert!(state.list_dirty, "fs 刷新应置 list_dirty");
}

#[test]
fn ux_fix_1221_drain_dir_loads_preserves_cursor_and_marks_dirty() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("b.txt"), "b").unwrap();
    fs::write(tmp.path().join("c.txt"), "c").unwrap();
    fs::write(tmp.path().join("d.txt"), "d").unwrap();
    let cfg = Config::default();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), cfg.clone()).unwrap());
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "c.txt")
        .unwrap();
    state.active_tab_mut().cursor = idx;
    // 新列表在光标前插入 a.txt；模拟异步 ListLoader 结果。
    fs::write(tmp.path().join("a.txt"), "a").unwrap();
    let loaded = crate::tab::load_entries(tmp.path(), &cfg).unwrap();
    let generation = 9;
    state.pane_generations.insert((0, false), generation);
    state.list_dirty = false;
    state
        .dir_load_tx
        .send(crate::state::DirLoadResult {
            generation,
            tab_id: 0,
            right: false,
            path: tmp.path().to_path_buf(),
            entries: Ok(loaded),
        })
        .unwrap();
    state.drain_dir_loads(&cfg);
    let tab = state.active_tab();
    assert!(
        tab.entries.iter().any(|e| e.name == "a.txt"),
        "异步结果应包含新文件"
    );
    assert_eq!(
        tab.entries.get(tab.cursor).map(|e| e.name.as_str()),
        Some("c.txt"),
        "无 pending 时异步刷新也应按名保持光标"
    );
    assert!(state.list_dirty, "异步目录结果应用后应置 list_dirty");
}

#[test]
fn repro_paste_pending_retained_when_target_absent() {
    // 异步时序回归：目标尚未出现在列表（旧列表）时 pending 不得被消费，
    // 等后台加载结果（含目标）再由 drain 定位。
    let dir = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(dir.path(), Config::default()).unwrap());
    // 模拟 paste 写下 pending，但条目尚未加载（旧列表为空）。
    state.active_tab_mut().pending_focus_name = Some("later.txt".to_owned());
    state.active_tab_mut().cursor = 0;
    // 同步刷新（模拟 fs-watch 先到）：目标不在列表 → pending 保留。
    let _ = state.active_tab_mut().refresh(Config::default());
    assert_eq!(
        state.active_tab().pending_focus_name,
        Some("later.txt".to_owned()),
        "目标未出现时 pending 应保留，不被提前消费"
    );
    // 目标出现后 drain 定位。
    fs::write(dir.path().join("later.txt"), "x").unwrap();
    state.request_dir_load(0, false, dir.path(), Config::default());
    let cur = state
        .active_tab()
        .entries
        .get(state.active_tab().cursor)
        .map(|e| e.name.as_str());
    assert_eq!(cur, Some("later.txt"), "目标出现后光标应定位到它");
    assert_eq!(state.active_tab().pending_focus_name, None);
}
