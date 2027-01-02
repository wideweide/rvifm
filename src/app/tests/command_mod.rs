use super::*;

#[test]
fn archive_index_status_parses_subcommand() {
    // IDX-CACHE-PATH 回归：cmd_head 已消费后子命令必须用 next() 取；
    // 修复前 nth(1) 跳过子命令，status/clear/cancel 全部报「用法」。
    let (_tmp, mut state) = make_state(1);
    match exec_command_impl(&mut state, "archive-index status") {
        Ok(ExecOutcome::Done { msg: Some(m) }) => {
            assert!(!m.contains("用法"), "status 子命令应被识别，实际: {m}")
        }
        other => panic!("archive-index status 解析失败: {other:?}"),
    }
}

#[test]
fn archive_index_subcommand_completion() {
    // ARCHIVE-DOC：`:archive-index ` 补子命令（非仅命令名），描述一一对应。
    let (_tmp, state) = make_state(1);
    let (cands, descs) = crate::app::exec::command_completion_candidates("archive-index ", &state);
    assert_eq!(cands.len(), descs.len());
    for sub in ["status", "cancel", "delete", "clear", "retry"] {
        assert!(cands.iter().any(|c| c == sub), "缺子命令 {sub}: {cands:?}");
    }
    let (prefixed, _) = crate::app::exec::command_completion_candidates("archive-index st", &state);
    assert_eq!(prefixed, vec!["status".to_owned()]);
}

#[test]
fn archive_index_retry_no_arg_uses_focused_file() {
    // 无参 retry：焦点在压缩文件上时取该文件路径，不报「用法」。
    let (tmp, mut state) = make_state(1);
    let arc = tmp.path().join("demo.tar.gz");
    std::fs::write(&arc, b"x").unwrap();
    // 把光标条目换成压缩归档。
    state.active_tab_mut().entries[0].name = "demo.tar.gz".to_owned();
    state.active_tab_mut().entries[0].is_dir = false;
    match exec_command_impl(&mut state, "archive-index retry") {
        Ok(ExecOutcome::Done { msg: Some(m) }) => {
            assert!(!m.contains("用法"), "无参 retry 应解析焦点文件: {m}");
        }
        other => panic!("无参 retry 失败: {other:?}"),
    }
}

#[test]
fn m783_command_descriptions_not_path_fallback() {
    let infos = crate::app::exec::command_infos();
    for name in [
        "tabname", "tabnew", "tabclose", "copy", "move", "mkdir", "touch",
    ] {
        let desc = infos
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, d)| d.as_str())
            .unwrap_or("");
        assert!(!desc.is_empty() && desc != "文件/路径", "{name}: {desc}");
    }
}

#[test]
fn cmdext1_command_mode_forces_ascii_is_opt_in_and_preserves_saved_state() {
    // CMD-EXT-1：命令模式在 force_ascii=true 时按“英文态”处理（不算 editable），
    // 进入时幂等 force_english 不覆盖 saved；false 时完全保持 FIX-9 语义。
    let command = InputMode::Command {
        input: String::new(),
        hist_pos: None,
        draft: String::new(),
        comp: None,
        ranked: Vec::new(),
        cmd_mark_pending: false,
    };
    assert!(!ime_command_forces_ascii(&command, false));
    assert!(ime_command_forces_ascii(&command, true));
    assert!(ime_editable_mode(&command), "默认仍为文本输入态");
    assert!(!ime_editable_mode_for(&command, true), "开启后视为英文态");
    assert!(ime_editable_mode_for(
        &InputMode::Search {
            input: String::new(),
            origin: 0,
        },
        true
    ));
}

#[test]
fn cmdext1_config_default_false_and_parse_true() {
    // IME-ZOOM-1：默认值由 false 改为 true（折中方案）；显式 false 仍可关闭。
    assert!(Config::default().ui.command_mode_force_ascii);
    let parsed: Config = toml::from_str("[ui]\ncommand_mode_force_ascii = false\n").unwrap();
    assert!(!parsed.ui.command_mode_force_ascii);
    let legacy: Config = toml::from_str("[ui]\nicons = true\n").unwrap();
    assert!(
        legacy.ui.command_mode_force_ascii,
        "旧配置（无该键）取默认 true"
    );
}

#[test]
fn colon_enters_command_mode() {
    let (_tmp, mut state) = make_state(1);
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char(':'),
            KeyModifiers::NONE
        ),
        Outcome::EnterCommand
    );
}

#[test]
fn command_input_typing_and_submit() {
    let mut buf = String::new();
    for c in "tabnew".chars() {
        assert_eq!(
            command_input(
                &mut buf,
                KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE)
            ),
            CmdInput::Continue
        );
    }
    assert_eq!(buf, "tabnew");
    // Backspace 删除。
    assert_eq!(
        command_input(
            &mut buf,
            KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE)
        ),
        CmdInput::Continue
    );
    assert_eq!(buf, "tabne");
    // Esc 取消。
    assert_eq!(
        command_input(&mut buf, KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)),
        CmdInput::Cancel
    );
    // Enter 提交。
    assert_eq!(
        command_input(&mut buf, KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)),
        CmdInput::Submit
    );
}

// ── M24-6：命令历史（↑/↓ 浏览、草稿恢复、上限 100、失败不记） ────────────

#[test]
fn m246_failed_command_not_recorded() {
    let (_tmp, mut state) = make_state(1);
    // 运行循环契约：仅 exec_command_impl 成功（Ok）才调用 record_cmd_history。
    let r = exec_command_impl(&mut state, "未知命令不存在xyz");
    assert!(r.is_err(), "未知命令应返回 Err");
    if r.is_ok() {
        state.record_cmd_history("未知命令不存在xyz");
    }
    assert!(state.cmd_history.is_empty(), "失败命令不入历史");
    assert!(exec_command_impl(&mut state, "help").is_ok());
    state.record_cmd_history("help");
    assert_eq!(state.cmd_history, vec!["help".to_owned()]);
}

// ── M24-7：路径补全（Tab 前缀循环、~ 展开 HOME） ────────────────────────

#[test]
fn m247_tab_complete_cycles_prefix_matches() {
    let names: Vec<String> = ["foo", "foobar", "bar"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let mut input = "cd fo".to_owned();
    let mut comp = None;
    // 第一次 Tab：前缀匹配 fo → 2 候选，取第一个。
    assert_eq!(tab_complete(&mut input, &mut comp, &names), 2);
    assert_eq!(input, "cd foo");
    // 输入未改动再 Tab：循环到下一候选。
    assert_eq!(tab_complete(&mut input, &mut comp, &names), 2);
    assert_eq!(input, "cd foobar");
    // 再 Tab：尾→首环绕。
    assert_eq!(tab_complete(&mut input, &mut comp, &names), 2);
    assert_eq!(input, "cd foo");
    // 输入改动后重建：token=foob → 仅 foobar。
    input.push('b');
    assert_eq!(tab_complete(&mut input, &mut comp, &names), 1);
    assert_eq!(input, "cd foobar");
}

#[test]
fn m247_tab_complete_no_candidate_and_empty_token() {
    let names: Vec<String> = ["alpha".to_owned(), "beta".to_owned()].into();
    let mut input = "cd zz".to_owned();
    let mut comp = None;
    // 无候选：不改输入，comp 清空。
    assert_eq!(tab_complete(&mut input, &mut comp, &names), 0);
    assert_eq!(input, "cd zz");
    assert_eq!(comp, None);
    // 空词（"cd "）→ 全部条目为候选，取列表序第一个。
    let mut input2 = "cd ".to_owned();
    let mut comp2 = None;
    assert_eq!(tab_complete(&mut input2, &mut comp2, &names), 2);
    assert_eq!(input2, "cd alpha");
    // 多空白分隔：head 保留全部空白。
    let mut input3 = "cd   al".to_owned();
    let mut comp3 = None;
    assert_eq!(tab_complete(&mut input3, &mut comp3, &names), 1);
    assert_eq!(input3, "cd   alpha");
}

#[test]
fn m247_expand_home_arg() {
    if let Ok(home) = std::env::var("HOME") {
        assert_eq!(expand_home_arg("~"), home);
        assert_eq!(expand_home_arg("~/sub"), format!("{home}/sub"));
    }
    assert_eq!(expand_home_arg("/abs/path"), "/abs/path");
    assert_eq!(expand_home_arg("relative"), "relative");
    assert_eq!(expand_home_arg("~user"), "~user", "仅裸 ~ 与 ~/ 前缀展开");
}

#[test]
fn m247_exec_cd_tilde_expands_to_home() {
    let Ok(home) = std::env::var("HOME") else {
        return; // HOME 缺失环境跳过（Windows CI 无 HOME）
    };
    let (_tmp, mut state) = make_state(1);
    assert!(exec_command_impl(&mut state, "cd ~").is_ok());
    assert_eq!(
        state.active_tab().location.base_dir(),
        std::path::Path::new(&home)
    );
    // ~/ 子路径同样展开。
    let sub = std::path::Path::new(&home).join("nonexistent-dir-xyz");
    // 目标不存在 → Err（只验证展开后的报错路径，不实际导航）。
    assert!(exec_command_impl(&mut state, "cd ~/nonexistent-dir-xyz").is_err());
    assert_ne!(
        state.active_tab().location.base_dir(),
        sub,
        "失败导航不改位置"
    );
}

// ── M24-8：目录对比 :compare（按名+大小 → 结果虚拟目录，只读） ──────────

#[cfg(unix)]
#[test]
fn m291_compare_command_modes() {
    // M29-1：:compare 无参=byname（M24-8 不回归）、bycontents 进结果视图
    //（query 标注模式）、未知模式可读错误。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // 右 pane 指向另一目录（M14 双 pane）。
    let r = TempDir::new().unwrap();
    fs::write(r.path().join("a.txt"), "A").unwrap();
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(r.path(), Config::default()).unwrap();

    assert_eq!(exec_command(&mut state, "compare"), Ok(false));
    let tab = state.active_tab();
    assert!(tab.in_results());
    assert_eq!(
        tab.results.as_ref().unwrap().query,
        "",
        "缺省无 query（byname）"
    );
    let cfg = state.config.clone();
    state.active_tab_mut().exit_results(cfg);

    assert_eq!(exec_command(&mut state, "compare bycontents"), Ok(false));
    let tab = state.active_tab();
    assert_eq!(
        tab.results.as_ref().unwrap().query,
        "bycontents",
        "结果视图标注模式"
    );
    let cfg = state.config.clone();
    state.active_tab_mut().exit_results(cfg);

    assert_eq!(
        exec_command(&mut state, "compare byname"),
        Ok(false),
        "显式 byname 合法"
    );
    let cfg = state.config.clone();
    state.active_tab_mut().exit_results(cfg);
    assert!(
        exec_command(&mut state, "compare bogus").is_err(),
        "未知模式可读错误"
    );
}

#[test]
fn m304_cmdmark_command_arm() {
    // 写全局 frecency DB（set_keyword_topic_now）——STORE 锁串行。
    let _guard = STORE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // M30-4：:cmdmark——默认标最近会话命令；显式命令文本；`-` 清除；
    // 非法书签名/空历史可读错误。
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // 无历史 → 错误。
    assert!(exec_command(&mut state, "cmdmark sd").is_err(), "空历史");
    // 造一条会话历史（直接调 record_cmd_history）。
    state.record_cmd_history("sort name desc");
    assert_eq!(
        exec_command(&mut state, "cmdmark sd"),
        Ok(false),
        "标最近命令"
    );
    // 显式命令文本覆盖。
    assert_eq!(exec_command(&mut state, "cmdmark q quit-all"), Ok(false));
    // 非法书签名。
    assert!(
        exec_command(&mut state, "cmdmark a-b").is_err(),
        "非字母数字"
    );
    assert!(exec_command(&mut state, "cmdmark").is_err(), "缺参");
    assert_eq!(
        exec_command(&mut state, "cmdmark -"),
        Ok(false),
        "清除形态合法"
    );
}

#[test]
fn m303_completion_candidates_weighted() {
    // M30-3：Tab 补全候选加权——frecency 分数条目降序在前，无记录条目
    // 字典序兜底；空 scores → 全量字典序（M24-7 行为不变）。
    let tmp = TempDir::new().unwrap();
    let items = vec![
        crate::tab::FileItem {
            icon: crate::icons::icon_for_active(&tmp.path().join("zeta")),
            name: "zeta".to_owned(),
            is_dir: true,
            is_link: false,
            is_exec: false,
            size: 0,
            perm: String::new(),
            mtime: 0,
        },
        crate::tab::FileItem {
            icon: crate::icons::icon_for_active(&tmp.path().join("alpha")),
            name: "alpha".to_owned(),
            is_dir: false,
            is_link: false,
            is_exec: false,
            size: 10,
            perm: String::new(),
            mtime: 0,
        },
        crate::tab::FileItem {
            icon: crate::icons::icon_for_active(&tmp.path().join("mid")),
            name: "mid".to_owned(),
            is_dir: true,
            is_link: false,
            is_exec: false,
            size: 0,
            perm: String::new(),
            mtime: 0,
        },
    ];
    let mk = |name: &str| tmp.path().join(name).to_string_lossy().replace('\\', "/");
    let mut scores = std::collections::HashMap::new();
    scores.insert(("dir".to_owned(), mk("zeta")), 3.0);
    scores.insert(("file".to_owned(), mk("alpha")), 1.5);
    scores.insert(("dir".to_owned(), mk("mid")), 2.0);
    let out = completion_candidates(tmp.path(), &items, &scores);
    // 分数降序：zeta(3) > mid(2) > alpha(1.5)。
    assert_eq!(out, vec!["zeta", "mid", "alpha"]);

    // 空 scores → 字典序兜底（alpha/mid/zeta）。
    let out = completion_candidates(tmp.path(), &items, &std::collections::HashMap::new());
    assert_eq!(out, vec!["alpha", "mid", "zeta"]);
}

#[test]
fn m581_completion_pool_and_live_desc_sync() {
    // M58-1：候选与描述同源（等长）；`:!` 候选是完整命令行（含参数）。
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let (names, descs) = crate::app::exec::command_completion_pool(&state, "arch");
    assert_eq!(names.len(), descs.len());
    assert!(names.iter().any(|n| n == "archive"));
    state.history_commands = vec!["git status --short".to_owned()];
    let (names, _) = crate::app::exec::command_completion_pool(&state, "!git");
    assert!(names.iter().any(|n| n.contains("--short")), "{names:?}");
}

#[test]
fn m583_space_accept_keeps_command_head() {
    // M58-3：Space 选定只替换最后一个词，保留头部参数。
    let comp = CmdComp {
        head: "ls ".to_owned(),
        candidates: vec!["a.txt".to_owned(), "b.txt".to_owned()],
        index: 1,
        descs: Vec::new(),
        offset: 0,
        normal: false,
        external: false,
        d_pending: false,
        visual: None,
        tags: std::collections::BTreeSet::new(),
        y_pending: false,
        count: 0,
        g_pending: None,
        arg: None,
    };
    assert_eq!(
        crate::app::keys::completion_accept("ls b", &comp).as_deref(),
        Some("ls b.txt")
    );
}

#[cfg(unix)]
#[test]
fn m587_external_success_reports_return_code() {
    // M58-7：成功与失败均在状态栏显示返回码。
    let ok = std::process::Command::new("true").status().unwrap();
    assert_eq!(
        crate::app::exec::run_external_current_result(Ok(ok)).as_deref(),
        Some("命令完成（返回码 0）")
    );
    let bad = std::process::Command::new("false").status().unwrap();
    assert!(
        crate::app::exec::run_external_current_result(Ok(bad))
            .as_deref()
            .is_some_and(|m| m.contains("退出码"))
    );
}

#[test]
fn m584_completion_offset_follows_selection() {
    // M58-4：循环到不可见项时视口滚动使其可见；索引与描述同源不漂移。
    assert_eq!(completion_offset(2, 10, 5), 0);
    assert_eq!(completion_offset(6, 10, 5), 2);
    assert_eq!(completion_offset(9, 10, 5), 5);
    let area = ratatui::layout::Rect::new(0, 0, 80, 24);
    let rect = crate::app::render::command_completion_rect(area, 12);
    assert_eq!(rect.height, 10, "M112-1：半屏上限（24 行 → 10）");
}

#[test]
fn m501_command_completion_internal_pool_and_overlay() {
    // M50-1：内部命令补全候选按前缀过滤、带描述；浮层高度 ≤40%。
    let tmp = TempDir::new().unwrap();
    let state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let (names, descs) = command_completion_candidates("arch", &state);
    assert!(names.iter().any(|n| n == "archive"), "{names:?}");
    assert!(names.iter().all(|n| n.starts_with("arch")));
    assert_eq!(descs.len(), names.len());
    let area = ratatui::layout::Rect::new(0, 0, 80, 24);
    let rect = crate::app::render::command_completion_rect(area, 30);
    assert_eq!(rect.width, 80, "满宽");
    assert_eq!(rect.y + rect.height, area.y + area.height, "底部对齐");
    // M58-4：在可用空间内尽量显示全部候选（30 项 → 铺满除去命令行/状态行的空间）。
    assert!(rect.height <= area.height.saturating_sub(3), "{rect:?}");
    assert!(rect.height >= 5, "{rect:?}");
    let small = crate::app::render::command_completion_rect(area, 3);
    assert_eq!(small.height, 6, "M112-1：3 项 + 上下输入框/边框 = 6 行");
}

#[test]
fn m502_bang_completion_uses_shell_history_pool() {
    // M50-2：`:!git` 候选来自 shell 历史完整命令行，不带内部命令。
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.history_commands = vec!["git status".to_owned(), "ls -la".to_owned()];
    let (names, descs) = command_completion_candidates("!git", &state);
    assert_eq!(names, vec!["!git status"]);
    assert_eq!(descs.len(), 1);
    let (names, _) = command_completion_candidates("ls", &state);
    assert!(names.iter().all(|n| !n.contains('!')), "`:` 池不含外部命令");
}

#[test]
fn m504_external_command_line_action_has_no_default_binding() {
    // M50-4：Action 可由字符串名解析，但默认键位不绑定。
    assert_eq!(
        crate::keymap::Action::from_name("open_external_command_line"),
        Some(crate::keymap::Action::OpenExternalCommandLine)
    );
    let map = crate::keymap::Keymap::with_layers(Vec::new(), Vec::new(), None);
    assert!(
        map.lookup(&[crate::keymap::Key::plain(KeyCode::Char('!'))])
            .is_none(),
        "默认不绑定 !"
    );
}

#[test]
fn m505_quote_expansion_config_applies_to_variables() {
    // M50-5：默认裸变量；开关开启后自动双引号。
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let out = substitute_vars("%f", &state).unwrap();
    assert!(!out.starts_with('"'));
    state.config.command.quote_expansion = true;
    let out = substitute_vars("%f", &state).unwrap();
    assert!(out.starts_with('"') && out.ends_with('"'), "{out}");
}

#[test]
fn exec_tab_commands() {
    let (_tmp, mut state) = make_state(1);
    state.active_tab_mut().cursor = 0;

    assert_eq!(exec_command(&mut state, "tabnew"), Ok(false));
    assert_eq!(state.tabs.len(), 2);
    assert_eq!(state.active, 1);
    // 新 tab 与原 tab 同目录。
    assert_eq!(state.tabs[1].location, state.tabs[0].location);

    assert_eq!(exec_command(&mut state, "tabmove 1"), Ok(false));
    assert_eq!(state.active, 0); // 移动后 active 跟随被移动的 tab
    assert_eq!(state.tabs[0].location, state.tabs[1].location);

    assert_eq!(
        exec_command(&mut state, "tabmove x"),
        Err("tabmove: 位置必须是数字".to_owned())
    );
    assert_eq!(
        exec_command(&mut state, "nosuchcmd"),
        Err("未知命令: nosuchcmd（完整命令解析在 M5-4 接入）".to_owned())
    );

    // 关闭中间 tab：剩余 tab active 正确收敛。
    assert_eq!(exec_command(&mut state, "tabclose"), Ok(false));
    assert_eq!(state.tabs.len(), 1);
    assert_eq!(state.active, 0);
    // 关闭最后一个 tab → 退出。
    assert_eq!(exec_command(&mut state, "tabclose"), Ok(true));
}

#[test]
fn m41_1_right_pane_command_mode_and_tab_switch() {
    // M41-1：右 pane `:` 进入命令模式；gt/gT/Ngt/gg 与左 pane 同语义
    // （`g` 起始待决序列复用左 pane seq 机制）。
    let (tmp, mut state) = make_state(3);
    let mut input = InputState::default();
    {
        let tab = state.active_tab_mut();
        tab.right = crate::tab::Pane::from_physical(tmp.path(), Config::default()).unwrap();
        tab.focus = crate::tab::Focus::Right;
    }
    // `:` → 命令模式。
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char(':'),
            KeyModifiers::NONE
        ),
        Outcome::EnterCommand
    );
    // gt → 下一标签（先建第二个 tab 并回到第 1 个）。
    state.push_tab(tab_at(tmp.path().to_str().unwrap()));
    state.active = 0;
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('g'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('t'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(state.active, 1, "gt 切到下一标签");
    // gT → 回上一标签。
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('g'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('T'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(state.active, 0, "gT 回上一标签");
    // 2gt → 计数切到第 2 个标签。
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('2'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('g'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('t'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(state.active, 1, "2gt 切到第 2 个标签");
    // gg → 右 pane 顶部（切回 tab 0——tab_at 的右 pane 指向 CWD，不可用）。
    state.active = 0;
    state.active_tab_mut().right.cursor_bottom();
    assert_eq!(state.active_tab().right.cursor, 2);
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('g'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('g'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(state.active_tab().right.cursor, 0, "gg 右 pane 顶部");
}

#[test]
fn exec_q_cd_help_unified_parse() {
    // M5-3 + M5-4：最小命令子集与多标签命令在同一解析器共存。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("x.txt"), "X").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());

    // :cd 到不存在目录 → 错误；存在 → 导航。
    assert!(exec_command_impl(&mut state, "cd Z:/nope").is_err());
    let sub = tmp.path().join("sub");
    fs::create_dir(&sub).unwrap();
    assert!(matches!(
        exec_command_impl(&mut state, &format!("cd {}", sub.display())),
        Ok(ExecOutcome::Done { msg: None })
    ));
    assert_eq!(state.active_tab().location, Location::Physical(sub.clone()));

    // :q 请求退出。
    assert_eq!(exec_command_impl(&mut state, "q"), Ok(ExecOutcome::Quit));

    // :help 请求帮助层。M46-7：新窗口路径依赖宿主复用器环境，测试显式
    // 关闭以确定性覆盖应用内帮助层（AUDIT-14 测试环境隔离）。
    state.config.ui.help_in_new_window = false;
    assert_eq!(
        exec_command_impl(&mut state, "help"),
        Ok(ExecOutcome::EnterHelp)
    );

    // M5-4：多标签命令与文件命令共存不冲突（tabnew → touch → tabmove）。
    assert!(matches!(
        exec_command_impl(&mut state, "tabnew"),
        Ok(ExecOutcome::Done { .. })
    ));
    assert!(matches!(
        exec_command_impl(&mut state, "touch y.txt"),
        Ok(ExecOutcome::Done { .. })
    ));
    assert!(matches!(
        exec_command_impl(&mut state, "tabmove 1"),
        Ok(ExecOutcome::Done { .. })
    ));
    assert_eq!(state.tabs.len(), 2);
}

#[test]
fn ux_fix_1218_file_command_lists_openers_and_arg_executes() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "hello").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // UX-FIX-1218：`:file` 对齐 vifm——列出当前条目可用打开方式（默认
    // text/* 命中 edit_text + open，去重并保留系统默认）。
    match exec_command_impl(&mut state, "file") {
        Ok(ExecOutcome::ShowOpenMenu { items }) => {
            let names: Vec<&str> = items.iter().map(|i| i.name.as_str()).collect();
            assert_eq!(names, vec!["edit_text", "open"], "打开方式菜单: {items:?}");
            assert!(
                items[0].display().contains("编辑文本"),
                "展示描述: {}",
                items[0].display()
            );
            assert!(items[0].desc.is_some());
        }
        other => panic!("expected ShowOpenMenu, got {other:?}"),
    }
    // 名称/描述首部直接执行：`open` → 系统默认（测试态对存在文件返回 Ok）。
    assert_eq!(
        exec_command_impl(&mut state, "file open"),
        Ok(ExecOutcome::Done { msg: None })
    );
    assert!(state.pending_external.is_none());
    // 描述首部（中文）同样匹配。
    assert_eq!(
        exec_command_impl(&mut state, "file 系统"),
        Ok(ExecOutcome::Done { msg: None })
    );
    // `edit` 前缀命中 edit_text → block vim 命令交 pending_external。
    state.config.ui.terminal_in_new_window = false;
    assert_eq!(
        exec_command_impl(&mut state, "file edit"),
        Ok(ExecOutcome::Done { msg: None })
    );
    let cmd = state
        .pending_external
        .take()
        .expect("block opener 应转交 pending_external");
    assert!(
        cmd.starts_with("vim ") && cmd.contains("a.txt"),
        "cmd: {cmd}"
    );
    // 无匹配参数：可读错误。
    assert_eq!(
        exec_command_impl(&mut state, "file nosuchopener"),
        Err("file: 无匹配的打开方式 `nosuchopener`".to_owned())
    );
    // 目录条目：引导 Enter 进入。
    fs::create_dir(tmp.path().join("sub")).unwrap();
    let mut state_dir = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state_dir.active_tab_mut().cursor = 0; // 目录优先排序 sub 首位
    assert_eq!(
        exec_command_impl(&mut state_dir, "file"),
        Err("file: 目录请直接 Enter 进入".to_owned())
    );
    // 空目录：可读错误。
    let empty = TempDir::new().unwrap();
    let mut state2 = AppState::new(Tab::from_physical(empty.path(), Config::default()).unwrap());
    assert_eq!(
        exec_command_impl(&mut state2, "file"),
        Err("file: 无选中条目".to_owned())
    );
}

#[test]
fn audit13_theme_command_switches_lists_and_errors() {
    // AUDIT-13/M98-1：`:colorscheme` 运行时切换（内置优先）；无参列出可用主题；
    // 未知主题可读错误（不 panic）。列表/图标渲染经 theme::style /
    // active_variant 即时跟随（filetype_style 已接线，见 M21-F1）。
    // 持 theme::TEST_LOCK 与颜色敏感渲染测试串行，结束复位全局主题。
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let first = crate::theme::builtin_names()
        .first()
        .expect("内置主题非空")
        .clone();
    match exec_command_impl(&mut state, &format!("colorscheme {first}")) {
        Ok(ExecOutcome::Done { msg }) => {
            let m = msg.unwrap();
            assert!(m.contains("colorscheme:") && m.contains(&first), "msg: {m}");
        }
        other => panic!("expected Done, got {other:?}"),
    }
    match exec_command_impl(&mut state, "colorscheme") {
        Ok(ExecOutcome::Done { msg }) => {
            let m = msg.unwrap();
            assert!(m.contains("内置(") && m.contains(&first), "msg: {m}");
        }
        other => panic!("expected Done, got {other:?}"),
    }
    let err =
        exec_command_impl(&mut state, "colorscheme no-such-theme-xyz").expect_err("未知主题应报错");
    assert!(
        err.contains("激活失败") && err.contains("no-such-theme-xyz"),
        "{err}"
    );
    crate::theme::reset_active();
}

#[test]
fn m18_2_parse_sort_spec_and_multi_exec() {
    // 解析：多字段 + 方向。
    let specs = parse_sort_spec("name,size desc").unwrap();
    assert_eq!(specs.len(), 2);
    assert_eq!(specs[0].field, crate::tab::SortField::Name);
    assert!(!specs[0].desc);
    assert_eq!(specs[1].field, crate::tab::SortField::Size);
    assert!(specs[1].desc);
    // 错误路径。
    assert!(parse_sort_spec("badfield").is_err());
    assert!(parse_sort_spec("name up").is_err());
    assert!(parse_sort_spec("  ").is_err());

    // exec：多字段生效（ext asc + size desc）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "xxxx").unwrap();
    fs::write(tmp.path().join("b.md"), "").unwrap();
    fs::write(tmp.path().join("c.txt"), "").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    match exec_command_impl(&mut state, "sort ext,size desc") {
        Ok(ExecOutcome::Done { msg }) => {
            assert!(msg.as_deref().unwrap().contains("ext asc"), "m: {msg:?}");
        }
        other => panic!("expected Done, got {other:?}"),
    }
    let names: Vec<&str> = state
        .active_tab()
        .entries
        .iter()
        .map(|i| i.name.as_str())
        .collect();
    assert_eq!(
        names,
        ["b.md", "a.txt", "c.txt"],
        "ext asc：md 组在前，txt 组 size 降序"
    );
    // 状态栏指示数据源。
    let sort = state.active_tab().sort.clone().unwrap();
    assert_eq!(sort.len(), 2);

    // exec 错误路径。
    assert!(exec_command_impl(&mut state, "sort badfield").is_err());
    assert!(exec_command_impl(&mut state, "sort").is_err());
}

#[test]
fn m18_3_s_requests_shell_and_command_constructed() {
    // s → EnterShell（不进入其他模式、不产生副作用）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut input = InputState::default();
    let mut msg = None;
    state.active_tab_mut().cursor = 0;
    assert_eq!(
        press_msg(
            &mut state,
            &mut input,
            &mut msg,
            KeyCode::Char('s'),
            KeyModifiers::NONE
        ),
        Outcome::EnterShell
    );
    assert!(msg.is_none(), "无副作用");
    assert_eq!(state.active_tab().cursor, 0);
}

#[test]
fn m18_4_bang_routes_and_config() {
    // :!echo → CurrentPane outcome（run 循环执行）。
    // AUDIT-14：注入 terminal_in_new_window=false——宿主 TMUX/STY 不改变
    // 结果；复用器路由用 run_external_target_with 注入覆盖（见下方）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.config.ui.terminal_in_new_window = false;
    match exec_command_impl(&mut state, "!echo rvifm-test") {
        Ok(ExecOutcome::RunExternal { cmd }) => assert_eq!(cmd, "echo rvifm-test"),
        other => panic!("expected RunExternal, got {other:?}"),
    }
    // 失败命令：命令串照传（执行失败消息由 run 循环产生）。
    match exec_command_impl(&mut state, "!rvifm-nonexistent-cmd-xyz") {
        Ok(ExecOutcome::RunExternal { cmd }) => {
            assert!(cmd.contains("rvifm-nonexistent-cmd-xyz"));
        }
        other => panic!("expected RunExternal, got {other:?}"),
    }
    // 退出状态 → 消息（成功 None；失败可读）。
    // AUDIT-14：静默命令，不向测试 stdout 泄漏外部输出。
    let ok = if cfg!(windows) {
        std::process::Command::new("cmd")
            .args(["/C", "exit", "0"])
            .status()
    } else {
        std::process::Command::new("sh")
            .args(["-c", "exit 0"])
            .status()
    };
    // M58-7：成功也回显返回码（旧行为 None 已变更）。
    assert!(
        run_external_current_result(ok)
            .unwrap()
            .contains("返回码 0")
    );
    let bad = std::process::Command::new("rvifm-nonexistent-cmd-xyz").status();
    assert!(run_external_current_result(bad).unwrap().contains("失败"));
    // 路由判定不依赖宿主变量（AUDIT-14）：只注入会短路到 CurrentPane 的
    // 组合——Some+true 会真实 spawn 复用器，不在测试覆盖内。
    let cfg_true = crate::config::Config::default();
    assert!(cfg_true.ui.terminal_in_new_window, "缺省 true");
    assert!(
        matches!(
            run_external_target_with_and_dir(None, &cfg_true.ui, "x", std::path::Path::new("/tmp")),
            ExternalRun::CurrentPane(_)
        ),
        "无复用器 → 当前 pane"
    );
    let mut cfg_false = crate::config::Config::default();
    cfg_false.ui.terminal_in_new_window = false;
    assert!(
        matches!(
            run_external_target_with_and_dir(
                Some(MuxKind::Tmux),
                &cfg_false.ui,
                "x",
                std::path::Path::new("/tmp")
            ),
            ExternalRun::CurrentPane(_)
        ),
        "开关关闭时忽略复用器环境"
    );
    assert!(
        matches!(
            run_external_target_with_and_dir(
                Some(MuxKind::Screen),
                &cfg_false.ui,
                "x",
                std::path::Path::new("/tmp")
            ),
            ExternalRun::CurrentPane(_)
        ),
        "开关关闭时忽略 screen 环境"
    );
    // 配置：[ui] 可覆盖（缺省 true 已在上方断言）。
    let tmp2 = TempDir::new().unwrap();
    let path = tmp2.path().join("config.toml");
    std::fs::write(
        &path,
        r#"[ui]
terminal_in_new_window = false
"#,
    )
    .unwrap();
    let cfg = crate::config::load_from(&path).unwrap();
    assert!(!cfg.ui.terminal_in_new_window);
}

#[test]
fn m18_4_space_switches_focus_both_panes() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut input = InputState::default();
    let mut msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char(' '),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state.active_tab().focus,
        crate::tab::Focus::Right,
        "Space 切到右 pane"
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char(' '),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Left);
    assert_eq!(state.active_tab().cursor, 0, "光标不受影响");
}

#[test]
fn m18_4_tmux_window_args_quoting() {
    let args = tmux_window_args_with_dir("ls -la 'a b'", std::path::Path::new("/tmp"));
    assert_eq!(args[0], "new-window");
    // M48-1：去掉 -d（新窗口前台激活），改用 -c <dir> 指定起始目录。
    assert_eq!(args[1], "-c");
    assert!(args[3].starts_with("sh -c 'ls -la"));
}

#[test]
fn renders_command_line_and_message() {
    let (_tmp, state) = make_state(1);
    let backend = ratatui::backend::TestBackend::new(80, 10);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    let mode = InputMode::Command {
        input: "tabne".to_owned(),
        hist_pos: None,
        draft: String::new(),
        comp: None,
        cmd_mark_pending: false,
        ranked: Vec::new(),
    };
    terminal
        .draw(|frame| render(frame, &state, &mode, Some("未知命令: x")))
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    let row = |y: u16| {
        (0..80u16)
            .map(|x| buffer[(x, y)].symbol())
            .collect::<String>()
    };
    assert!(row(9).contains(":tabne"), "command line: {}", row(9));
}

// ── M21-F1：界面风格（pane 边框/顶部路径/类型着色/底部详情） ─────────────

#[test]
fn m42_view_command_and_right_pane_keep_focus() {
    // :view 同 w 不移动焦点；焦点在右 pane 时 w 预览在左、焦点留在右。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "AAA-01\n").unwrap();
    let mut bcontent = String::new();
    for i in 0..30 {
        bcontent.push_str(&format!("BBB-{i:02}\n"));
    }
    fs::write(tmp.path().join("b.txt"), bcontent).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let _ = exec_command_impl(&mut state, "view").unwrap();
    assert!(state.active_tab().view_mode);
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Left);
    assert!(!state.active_tab().preview_focus);
    let _ = exec_command_impl(&mut state, "view").unwrap();
    assert!(!state.active_tab().view_mode);
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Left);

    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().focus = crate::tab::Focus::Right;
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
        crate::tab::Focus::Right,
        "右 pane 开启预览后焦点不变"
    );
    assert!(!state.active_tab().preview_focus);
    assert_eq!(vname(&state), "a.txt", "预览右 pane 光标文件");

    press_follow(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().right.cursor, 1);
    assert_eq!(state.active_tab().cursor, 0, "左 pane 光标不动");
    assert_eq!(vname(&state), "b.txt", "预览跟随右 pane 光标");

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
        KeyCode::Char('j'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state.active_tab().viewer.as_ref().unwrap().scroll,
        1,
        "预览焦点下 j 滚动"
    );
    assert_eq!(state.active_tab().right.cursor, 1, "右 pane 光标不动");

    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Tab,
        KeyModifiers::NONE,
    );
    assert!(!state.active_tab().preview_focus);
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Right);
}

#[cfg(unix)]
#[test]
fn m281_link_command_creates_undoable_symlinks() {
    // M28-1：:link 命令流——单条目（dest 为新路径）、批量（dest 为已存在
    // 目录）、u 逐条逆、错误路径（缺参/父目录不存在/已存在不覆盖）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    fs::create_dir(tmp.path().join("sub")).unwrap();
    fs::write(tmp.path().join("sub").join("b.txt"), "B").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // 光标定位 a.txt（目录优先排序：sub=0、a.txt=1）。
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|i| i.name == "a.txt")
        .unwrap();
    state.active_tab_mut().cursor = idx;

    // 单条目：dest 为新链接路径。
    assert_eq!(exec_command(&mut state, "link l-a"), Ok(false));
    let link = tmp.path().join("l-a");
    assert!(
        std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink(),
        "l-a 为符号链接"
    );
    assert_eq!(std::fs::read(&link).unwrap(), b"A", "链接指向 a.txt");

    // u 撤销：删链接不删目标。
    let mut msg = None;
    undo_last(&mut state, &mut msg);
    assert!(
        msg.as_deref().unwrap().starts_with("已撤销"),
        "msg: {msg:?}"
    );
    assert!(std::fs::symlink_metadata(&link).is_err(), "链接已移除");
    assert!(tmp.path().join("a.txt").is_file(), "目标不受影响");

    // 错误路径：缺参、父目录不存在。
    assert!(exec_command(&mut state, "link").is_err(), "缺 dest");
    assert!(
        exec_command(&mut state, "link nonexistent-dir/l").is_err(),
        "父目录不存在 → 可读错误"
    );

    // 批量：dest 为已存在目录 → 其内建同名链接（tags 优先）。
    fs::create_dir(tmp.path().join("links")).unwrap();
    let tab = state.active_tab_mut();
    tab.tags.insert("a.txt".to_owned());
    tab.tags.insert("sub".to_owned());
    assert_eq!(exec_command(&mut state, "link links"), Ok(false));
    assert!(
        std::fs::symlink_metadata(tmp.path().join("links/a.txt"))
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert!(
        std::fs::symlink_metadata(tmp.path().join("links/sub"))
            .unwrap()
            .file_type()
            .is_symlink()
    );

    // 两次 u 逆序恢复两条链接（LIFO）。
    let mut msg = None;
    undo_last(&mut state, &mut msg);
    undo_last(&mut state, &mut msg);
    assert!(std::fs::symlink_metadata(tmp.path().join("links/sub")).is_err());
    assert!(std::fs::symlink_metadata(tmp.path().join("links/a.txt")).is_err());

    // 已存在不覆盖（重复 :link 同 dest；先清 tags 回单条目形态）。
    state.active_tab_mut().tags.clear();
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|i| i.name == "a.txt")
        .unwrap();
    state.active_tab_mut().cursor = idx;
    assert_eq!(exec_command(&mut state, "link l-2"), Ok(false));
    assert!(
        exec_command(&mut state, "link l-2").is_err(),
        "已存在不覆盖"
    );
}

#[test]
fn m871_command_completion_defaults_to_internal_and_bang_to_external() {
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.history_commands.push("git status".to_owned());
    let internal = crate::app::exec::build_command_list_comp(&state, "");
    assert!(!internal.external, "默认内部命令源");
    assert!(!internal.normal, "默认 SEARCH 模式");
    assert!(internal.candidates.contains(&"cd".to_owned()), "含内建命令");
    assert_eq!(internal.index, 0, "默认选中首项");

    let external = crate::app::exec::build_command_list_comp(&state, "!git");
    assert!(external.external, "! 前缀切外部命令源");
    assert!(
        external.candidates.iter().any(|c| c == "!git status"),
        "过滤外部历史: {:?}",
        external.candidates
    );
}

#[test]
fn m874_failed_command_is_not_recorded() {
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    assert!(
        crate::app::exec::exec_command_impl(&mut state, "no_such_builtin_command").is_err(),
        "未知命令应报错"
    );
    assert!(state.cmd_history.is_empty(), "失败命令不入会话历史");
    assert!(state.history_commands.is_empty(), "失败命令不入外部历史");
}

#[test]
fn m954_git_log_command_returns_commit() {
    let tmp = TempDir::new().unwrap();
    let run = |args: &[&str]| {
        assert!(
            std::process::Command::new("git")
                .args(args)
                .current_dir(tmp.path())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .unwrap()
                .success()
        );
    };
    run(&["init", "-q"]);
    run(&["config", "user.email", "t@e"]);
    run(&["config", "user.name", "T"]);
    fs::write(tmp.path().join("a.txt"), "x").unwrap();
    run(&["add", "a.txt"]);
    run(&["commit", "-q", "-m", "hello-commit"]);
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let out = crate::app::exec::exec_command_impl(&mut state, "log 1").unwrap();
    assert!(format!("{out:?}").contains("hello-commit"), "{out:?}");
}

#[test]
fn m1121_completion_rect_capped_at_half_screen() {
    let area = ratatui::layout::Rect::new(0, 0, 80, 24);
    let many = crate::app::render::command_completion_rect(area, 200);
    assert!(many.height <= area.height / 2, "补全高度须≤半屏: {many:?}");
    assert_eq!(many.y + many.height, area.y + area.height, "底部对齐");
}

#[test]
fn m118_external_completion_no_match_with_args() {
    let tmp = TempDir::new().unwrap();
    let state =
        AppState::new(crate::tab::Tab::from_physical(tmp.path(), Config::default()).unwrap());
    assert!(
        crate::app::exec::command_completion_candidates("!ls /no/such/path", &state)
            .0
            .is_empty()
    );
}

#[test]
fn m123_substitute_quoted_variants() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let out = crate::app::exec::substitute_vars("%\"f %f %\"d", &state).unwrap();
    assert!(out.contains("\"a.txt\""), "引号变体应强制加引号: {out}");
    // 变量展开统一使用 / 分隔；Windows 的 display() 为反斜杠，先规范化再比较。
    let expected_dir = tmp.path().display().to_string().replace('\\', "/");
    assert!(
        out.contains(&format!("\"{expected_dir}\"")),
        "目录引号变体: {out}"
    );
    assert!(out.contains(" a.txt"), "裸变量保持原语义: {out}");
}

#[test]
fn m123_internal_command_expands_vars() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // 内部命令 :cd 的变量应展开；目标是文件会失败，但错误里不再是字面 %f。
    let err = crate::app::exec::exec_command_impl(&mut state, "cd %f").unwrap_err();
    assert!(!err.contains("%f"), "变量应已展开: {err}");
    assert!(err.contains("a.txt"), "错误应含展开后的参数: {err}");
}

#[test]
fn fix_cmd_enter_tab_1_enter_only_fills_never_enters_s4() {
    // 具体内部命令名 → 补一个空格；模糊前缀（非精确项）→ 不补；一律不自动进 S4。
    let (filled, s4, submit) = command_enter_decision("archive", false, false);
    assert_eq!(filled, "archive ");
    assert!(
        !s4,
        "首个 Enter 只回填，不自动进 S4（参数补全由 Tab 显式激活）"
    );
    assert!(!submit);

    let (filled, s4, _) = command_enter_decision("arch", false, false);
    assert_eq!(filled, "arch", "模糊前缀不补空格");
    assert!(!s4);

    let (filled, s4, _) = command_enter_decision("cd", false, false);
    assert_eq!(filled, "cd ");
    assert!(!s4);

    let (filled, s4, submit) = command_enter_decision("archive", false, true);
    assert_eq!(filled, "archive ");
    assert!(!s4);
    assert!(submit);

    let (filled, s4, _) = command_enter_decision("git status", true, false);
    assert_eq!(filled, "git status ");
    assert!(!s4);
}

#[test]
fn cmdext2_typed_args_line_executes_as_is() {
    // 内部命令行在命令名之后已有参数文本：Enter 直接执行输入行原文（不填充候选）。
    // 回归背景：候选只按首词过滤，`:grep foo` / `:replace /a/b/` / S4 填充参数后的
    // 输入行按 Enter 都会被候选覆盖、参数丢失。
    assert!(command_line_has_args("grep foo"));
    assert!(command_line_has_args("replace /foo/bar/"));
    assert!(command_line_has_args("archive zip"));
    assert!(command_line_has_args("grep --case-sensitive "));
    // 只有命令名（含尾随空格）：仍走「填充候选 / 进参数面板」。
    assert!(!command_line_has_args(""));
    assert!(!command_line_has_args("grep"));
    assert!(!command_line_has_args("grep "));
    assert!(!command_line_has_args("grep   "));
    // 判定与首词是否为已知命令无关（未知命令带参同样原样执行，由执行层报错）。
    assert!(command_line_has_args("nosuch x"));
}

#[test]
fn cmdext2_arg_state_navigation_and_fill() {
    let mut arg = build_arg_state("archive", false);
    assert_eq!(arg.command, "archive");
    assert!(arg.help.contains(":archive"));
    assert!(arg.args.len() >= 2, "至少含 left/right 两个候选");
    assert_eq!(arg.selected(), Some("left"));
    arg.navigate(true);
    assert_eq!(arg.selected(), Some("right"));
    let last = arg.args.len() - 1;
    for _ in 0..last {
        arg.navigate(true);
    }
    assert_eq!(
        arg.selected(),
        Some(arg.args[last].0.as_str()),
        "到边界停住"
    );
    for _ in 0..last {
        arg.navigate(false);
    }
    assert_eq!(arg.selected(), Some("left"));

    // S4 填充：值 + 一个空格（模拟按键逻辑的输入变更）。
    let mut input = "archive ".to_owned();
    input.push_str(arg.selected().unwrap());
    input.push(' ');
    assert_eq!(input, "archive left ");
}

#[test]
fn cmdext2_statusline_shows_command_args_badge() {
    let tmp = TempDir::new().unwrap();
    let state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // candidates 留空避免浮层覆盖状态栏（浮层渲染本身由另一测试覆盖）。
    let mut comp = CmdComp {
        normal: false,
        ..CmdComp::default()
    };
    comp.arg = Some(build_arg_state("archive", false));
    let mode = InputMode::Command {
        input: "archive ".to_owned(),
        hist_pos: None,
        draft: String::new(),
        comp: Some(comp),
        ranked: Vec::new(),
        cmd_mark_pending: false,
    };
    // S4 浮层会覆盖底部数行；用更高终端让状态栏（最后一行）可见。
    let backend = ratatui::backend::TestBackend::new(80, 40);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal.draw(|f| render(f, &state, &mode, None)).unwrap();
    let buf = terminal.backend().buffer().clone();
    let status: String = (0..80u16)
        .map(|x| buf[(x, 39)].symbol().to_owned())
        .collect();
    assert!(status.contains("COMMAND ARGS"), "S4 badge: {status}");
}

#[test]
fn cmdext2_arg_panel_renders_help_and_candidates() {
    let tmp = TempDir::new().unwrap();
    let state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut comp = CmdComp {
        candidates: vec!["archive".to_owned()],
        ..CmdComp::default()
    };
    comp.arg = Some(build_arg_state("archive", false));
    let mode = InputMode::Command {
        input: "archive ".to_owned(),
        hist_pos: None,
        draft: String::new(),
        comp: Some(comp),
        ranked: Vec::new(),
        cmd_mark_pending: false,
    };
    let backend = ratatui::backend::TestBackend::new(80, 40);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal.draw(|f| render(f, &state, &mode, None)).unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut all = String::new();
    for y in 0..40u16 {
        for x in 0..80u16 {
            all.push_str(buf[(x, y)].symbol());
        }
    }
    let compact: String = all.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(compact.contains("archive"), "面板显示命令: {compact}");
    assert!(compact.contains("left"), "面板显示 left 候选: {compact}");
    assert!(compact.contains("right"), "面板显示 right 候选: {compact}");
}

// ── CMD-EXT-3：内部命令参数 Schema ───────────────────────────────────────────

#[test]
fn cmdext3_all_required_internal_commands_have_arg_schemas() {
    for name in [
        "archive", "sync", "extract", "find", "grep", "chmod", "du", "dup",
    ] {
        let (help, args) = crate::app::exec::internal_arg_info(name)
            .unwrap_or_else(|| panic!("命令 {name} 缺少 Schema"));
        assert!(help.contains(name), "{name} 说明含命令名: {help}");
        assert!(!args.is_empty(), "{name} 至少有一个参数候选");
        for (value, desc) in &args {
            assert!(!value.is_empty() && !desc.is_empty(), "{name} 候选项完整");
        }
    }
}

#[test]
fn i18n_lang_args_1_s4_schema_lists_three_options() {
    let (help, args) = crate::app::exec::internal_arg_info("lang").expect("lang 参数 Schema");
    assert!(help.contains(":lang"), "{help}");
    assert_eq!(args.len(), 3);
    assert_eq!(
        args.iter().map(|(v, _)| v.as_str()).collect::<Vec<_>>(),
        vec!["zh-CN", "en-US", "auto"]
    );
    for (value, desc) in &args {
        assert!(!value.is_empty() && !desc.is_empty(), "候选与描述应完整");
    }
    let arg = build_arg_state("lang", false);
    assert_eq!(arg.args, args);
    assert_eq!(arg.selected(), Some("zh-CN"));
}

#[test]
fn cmdext3_sync_schema_shows_l2r_r2l() {
    let mut arg = build_arg_state("sync", false);
    let values: Vec<&str> = arg.args.iter().map(|(v, _)| v.as_str()).collect();
    assert!(values.contains(&"l2r"), "sync 含 l2r: {values:?}");
    assert!(values.contains(&"r2l"), "sync 含 r2l: {values:?}");
    assert_eq!(arg.selected(), Some("l2r"));
    arg.navigate(true);
    assert_eq!(arg.selected(), Some("r2l"));
}

// ── CMD-EXT-4：外部命令 --help 轻量解析 ──────────────────────────────────────

#[test]
fn cmdext4_parse_help_output_extracts_dashed_args() {
    let out = "usage: git [-v] <cmd>\n  --version   show version\n  -h, --help  show help\n  -C <path>   chdir\nrandom text without flag\n";
    let args = crate::app::exec::parse_help_output(out);
    let values: Vec<&str> = args.iter().map(|(v, _)| v.as_str()).collect();
    assert!(values.contains(&"--version"), "{values:?}");
    assert!(values.contains(&"-h"), "{values:?}");
    assert!(values.contains(&"--help"), "{values:?}");
    assert!(values.contains(&"-C"), "{values:?}");
    assert!(!values.iter().any(|v| v.contains("random")), "{values:?}");
    assert!(
        args.iter()
            .find(|(v, _)| v == "--help")
            .unwrap()
            .1
            .contains("show help")
    );
    assert!(crate::app::exec::parse_help_output("no flags here").is_empty());
}

#[test]
fn cmdext4_external_help_falls_back_to_short_flag_and_degrades() {
    let calls = std::cell::RefCell::new(Vec::new());
    let run = |prog: &str, flag: &str| -> Option<String> {
        calls.borrow_mut().push((prog.to_owned(), flag.to_owned()));
        match flag {
            "--help" => None,
            "-h" => Some("  -a  alpha\n  --beta  beta\n".to_owned()),
            _ => None,
        }
    };
    let (help, args) = crate::app::exec::external_arg_help_with("!git status", run);
    assert_eq!(
        calls.borrow().as_slice(),
        &[
            ("git".to_owned(), "--help".to_owned()),
            ("git".to_owned(), "-h".to_owned()),
        ]
    );
    assert!(help.contains("git"));
    let values: Vec<&str> = args.iter().map(|(v, _)| v.as_str()).collect();
    assert_eq!(values, vec!["-a", "--beta"]);

    // 无 --help / -h 输出 → 降级“无参数信息”，不报错。
    let (help, args) = crate::app::exec::external_arg_help_with("!nosuchcmd", |_, _| None);
    assert!(help.contains("无参数信息"), "{help}");
    assert!(args.is_empty());
}

#[test]
fn cmdext4_external_help_cache_avoids_repeat_execution() {
    let calls = std::cell::RefCell::new(0usize);
    let run = |_: &str, _: &str| -> Option<String> {
        *calls.borrow_mut() += 1;
        Some("  --foo  foo\n".to_owned())
    };
    let mut map = std::collections::HashMap::new();
    let first = crate::app::exec::external_arg_help_memo("!git log", &mut map, run);
    let second = crate::app::exec::external_arg_help_memo("!git status", &mut map, run);
    assert_eq!(first, second, "按命令名 git 缓存，参数行不同不影响");
    assert_eq!(*calls.borrow(), 1, "第二次不重复执行 --help");
}

// ── IME-ZOOM-1：命令模式默认强制英文 + 周期兜底排除 ──────────────────────────

#[test]
fn imezoom1_command_mode_excluded_from_periodic_force() {
    let command = InputMode::Command {
        input: String::new(),
        hist_pos: None,
        draft: String::new(),
        comp: None,
        ranked: Vec::new(),
        cmd_mark_pending: false,
    };
    // 命令模式即使开启强制英文，周期兜底也视为"可编辑"（跳过 force_english）。
    assert!(ime_periodic_editable(&command, true));
    // 状态转换边界判定仍保持原语义（用于在进入时切一次、退出不覆盖 saved）。
    assert!(!ime_editable_mode_for(&command, true));
    // 其它非可编辑模式（Normal）仍参与周期兜底。
    assert!(!ime_periodic_editable(&InputMode::Normal, true));
    // 文本输入模式（Search）本来就不参与周期兜底。
    let search = InputMode::Search {
        input: String::new(),
        origin: 0,
    };
    assert!(ime_periodic_editable(&search, true));
}

#[test]
fn imezoom1_periodic_due_never_fires_for_command_mode() {
    let command = InputMode::Command {
        input: String::new(),
        hist_pos: None,
        draft: String::new(),
        comp: None,
        ranked: Vec::new(),
        cmd_mark_pending: false,
    };
    let now = std::time::Instant::now();
    let past = now - std::time::Duration::from_secs(2);
    // 已到期（past < now），但命令模式被排除 → 不触发。
    assert!(!ime_periodic_due(
        now,
        past,
        ime_periodic_editable(&command, true)
    ));
    // 同样到期的 Normal 仍触发。
    assert!(ime_periodic_due(
        now,
        past,
        ime_periodic_editable(&InputMode::Normal, true)
    ));
}

// ── IME-FOCUS-1/2：焦点三态与周期探测策略（纯函数） ──────────────────────────

#[test]
fn imefocus1_focus_verdict_requires_corroboration() {
    // 聚焦必须可佐证：单凭 FocusGained（Some(true)）不可判聚焦——Alacritty/
    // Wayland 可能只转发 FocusGained 不转发 FocusLost，事件状态停在「聚焦」。
    assert_eq!(ime_focus_verdict(Some(true), None), ImeFocus::Unknown);
    assert_eq!(
        ime_focus_verdict(Some(true), Some(false)),
        ImeFocus::Unfocused
    );
    assert_eq!(ime_focus_verdict(Some(true), Some(true)), ImeFocus::Focused);
    // 失焦可信：FocusLost 或 X11 明确不匹配。
    assert_eq!(ime_focus_verdict(Some(false), None), ImeFocus::Unfocused);
    assert_eq!(
        ime_focus_verdict(Some(false), Some(true)),
        ImeFocus::Unfocused
    );
    // 从未收到焦点事件时回退 X11 比对。
    assert_eq!(ime_focus_verdict(None, Some(true)), ImeFocus::Focused);
    assert_eq!(ime_focus_verdict(None, Some(false)), ImeFocus::Unfocused);
    // 都不可用 → 未知。
    assert_eq!(ime_focus_verdict(None, None), ImeFocus::Unknown);
}

#[test]
fn imefocus2_probe_strategy_gates_periodic_force() {
    use crate::config::ImeProbe;
    // off：任何焦点状态都不发周期探测。
    assert!(!ime_probe_should_send(ImeProbe::Off, Some(true)));
    assert!(!ime_probe_should_send(ImeProbe::Off, None));
    // always：保持旧行为。
    assert!(ime_probe_should_send(ImeProbe::Always, Some(false)));
    // focused：明确失焦不发；聚焦/未知仍发（未知交由 worker 做 X11 比对）。
    assert!(!ime_probe_should_send(ImeProbe::Focused, Some(false)));
    assert!(ime_probe_should_send(ImeProbe::Focused, Some(true)));
    assert!(ime_probe_should_send(ImeProbe::Focused, None));
    // 已确认需要切英文时，仅焦点明确为聚焦才允许真正切换。
    assert_eq!(
        ime_focus_verdict_for(Some(true), None, false),
        ImeFocus::Unknown
    );
    assert_eq!(
        ime_focus_verdict_for(None, Some(true), false),
        ImeFocus::Focused
    );
    assert_eq!(
        ime_focus_verdict_for(Some(false), None, false),
        ImeFocus::Unfocused
    );
    assert_eq!(ime_focus_verdict_for(None, None, false), ImeFocus::Unknown);
}

#[test]
fn imefocus3_mux_verdict_requires_x11_corroboration() {
    // 复用器内焦点事件只代表 pane 焦点：事件称聚焦但 X11 不可判定 → 未知，不再后台强制。
    assert_eq!(
        ime_focus_verdict_for(Some(true), None, true),
        ImeFocus::Unknown
    );
    assert_eq!(
        ime_focus_verdict_for(Some(true), Some(true), true),
        ImeFocus::Focused
    );
    assert_eq!(
        ime_focus_verdict_for(Some(true), Some(false), true),
        ImeFocus::Unfocused
    );
    assert_eq!(
        ime_focus_verdict_for(None, Some(true), true),
        ImeFocus::Focused
    );
    assert_eq!(
        ime_focus_verdict_for(None, Some(false), true),
        ImeFocus::Unfocused
    );
    assert_eq!(ime_focus_verdict_for(None, None, true), ImeFocus::Unknown);
    assert_eq!(
        ime_focus_verdict_for(Some(false), Some(true), true),
        ImeFocus::Unfocused
    );
    // 原生终端与复用器同规则：事件称聚焦但 X11 无佐证 → 未知（FIX-IME-WAYLAND）。
    assert_eq!(
        ime_focus_verdict_for(Some(true), None, false),
        ImeFocus::Unknown
    );
}

// ── IME-ZOOM-2：z 系列切换后目录立即应用（覆盖非 test 异步路径） ────────────

#[test]
fn docker_ui_7_mouse_anchor_focus_restores_overlay_without_penetration() {
    // DOCKER-UI-7：驻留期间锚定栏覆盖层消费鼠标；左键点击锚定栏恢复容器
    // 列表，点击对侧目录不误恢复也不被吞掉。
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
    let mut mode = crate::app::docker_select_tab_suspend(&mut state, &mut list);
    assert!(matches!(mode, InputMode::Normal));
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Right);
    let area = ratatui::layout::Rect::new(0, 0, 80, 24);
    let [_, left, right, _] =
        crate::app::render::pane_layout(area, state.config.ui.layout(), false);
    let click = |column: u16, row: u16| MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column,
        row,
        modifiers: KeyModifiers::NONE,
    };
    let opposite = click(right.x + 1, right.y + 1);
    assert!(
        !crate::app::docker_dormant_mouse(&mut state, &mut mode, &opposite, area),
        "对侧目录点击不属于驻留覆盖层"
    );
    assert!(matches!(mode, InputMode::Normal));
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Right);
    assert!(state.active_tab().docker_dormant.is_some());
    let anchor = click(left.x + 1, left.y + 1);
    assert!(
        crate::app::docker_dormant_mouse(&mut state, &mut mode, &anchor, area),
        "锚定栏覆盖层应消费鼠标，不穿透底层目录"
    );
    assert!(matches!(mode, InputMode::DockerSelect(_)));
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Left);
    assert!(state.active_tab().docker_dormant.is_none());
}

#[test]
fn docker_async_command_returns_immediately_with_loading_channel() {
    // DOCKER-ASYNC-1：`:docker` Enter 不再同步 block_on daemon，立即返回加载提示。
    let (_tmp, mut state) = make_state(1);
    assert!(state.docker_load_rx.is_none());
    // DOCKER-UI-7：新的 Docker 模式启动时清掉旧驻留覆盖层。
    state.active_tab_mut().docker_dormant = Some(crate::app::docker_ui::DockerDormant {
        anchor: crate::tab::Focus::Left,
        list: crate::app::docker_ui::DockerListState::default(),
    });
    let t0 = std::time::Instant::now();
    let outcome = exec_command_impl(&mut state, "docker").expect(":docker 应提交后台加载");
    assert!(
        t0.elapsed() < std::time::Duration::from_millis(500),
        ":docker 不得同步等待 daemon，实际 {:?}",
        t0.elapsed()
    );
    assert!(state.docker_load_rx.is_some(), "应设置后台结果通道");
    assert!(
        state.active_tab().docker_dormant.is_none(),
        "进入新 Docker 模式应清旧驻留状态"
    );
    match outcome {
        ExecOutcome::Done { msg: Some(m) } => {
            assert!(m.contains("正在连接 Docker daemon"), "应提示加载态: {m}");
        }
        other => panic!("应返回加载提示，实际 {other:?}"),
    }
    // 收回后台线程结果，避免测试进程残留（daemon 可用/不可用均可）。
    let rx = state.docker_load_rx.take().unwrap();
    let _ = rx.recv_timeout(std::time::Duration::from_secs(8));
}

#[test]
fn docker_detail_matches_current_highlight() {
    // DOCKER-PREVIEW-SYNC-1：详情结果按当前高亮容器校验，允许从 A 切换到 B。
    let mk = |name: &str| crate::remote::docker::DockerContainer {
        name: name.to_owned(),
        id: String::new(),
        status: "running".to_owned(),
        image: "img".to_owned(),
        created: 0,
        size_rw: None,
        run_state: crate::remote::docker::ContainerRunState::Running,
        source: crate::remote::docker::ContainerSource::Regular,
    };
    let mut list = crate::app::docker_ui::DockerListState::new(vec![mk("a"), mk("b")]);
    let detail = crate::remote::docker::DockerContainerDetail {
        name: "a".to_owned(),
        ..Default::default()
    };
    let preview = InputMode::DockerPreview {
        detail,
        scroll: 0,
        count: None,
        g_pending: false,
        state: list.clone(),
    };
    assert!(crate::app::docker_ui::detail_matches_mode(&preview, "a"));
    assert!(!crate::app::docker_ui::detail_matches_mode(&preview, "b"));
    // 高亮切到 b 后，b 的结果应被接受，a 的旧结果应被丢弃。
    list.move_wrap(1, 10);
    let preview_b = InputMode::DockerPreview {
        detail: crate::remote::docker::DockerContainerDetail {
            name: "a".to_owned(),
            ..Default::default()
        },
        scroll: 0,
        count: None,
        g_pending: false,
        state: list.clone(),
    };
    assert!(crate::app::docker_ui::detail_matches_mode(&preview_b, "b"));
    assert!(!crate::app::docker_ui::detail_matches_mode(&preview_b, "a"));
    assert!(crate::app::docker_ui::detail_matches_mode(
        &InputMode::DockerSelect(list),
        "b"
    ));
}

#[test]
fn docker_list_move_wraps_at_both_ends() {
    // DOCKER-EXEC-PORTABLE-3：对齐目录列表循环遍历（j 到底回首、k 到顶回末）。
    let mk = |name: &str| crate::remote::docker::DockerContainer {
        name: name.to_owned(),
        id: String::new(),
        status: "running".to_owned(),
        image: "img".to_owned(),
        created: 0,
        size_rw: None,
        run_state: crate::remote::docker::ContainerRunState::Running,
        source: crate::remote::docker::ContainerSource::Regular,
    };
    let mut list = crate::app::docker_ui::DockerListState::new(vec![mk("a"), mk("b"), mk("c")]);
    assert_eq!(list.selected().unwrap().name, "a");
    list.move_wrap(-1, 10);
    assert_eq!(list.selected().unwrap().name, "c", "到顶后 k 应跳末条");
    list.move_wrap(1, 10);
    assert_eq!(list.selected().unwrap().name, "a", "到底后 j 应跳首条");
    list.move_wrap(5, 10);
    assert_eq!(list.cursor, 2, "计数步长同样取模循环");
}

#[test]
fn docker_preview_enter_uses_shared_attach_entry() {
    // DOCKER-VIEW-POLISH-3：预览态 Enter/l 与列表态共用 attach 入口并记录返回位置。
    let (_tmp, mut state) = make_state(1);
    let c = crate::remote::docker::DockerContainer {
        name: "alpha".to_owned(),
        id: String::new(),
        status: "running".to_owned(),
        image: "img".to_owned(),
        created: 0,
        size_rw: None,
        run_state: crate::remote::docker::ContainerRunState::Running,
        source: crate::remote::docker::ContainerSource::Regular,
    };
    let list = crate::app::docker_ui::DockerListState::new(vec![c]);
    let res = crate::app::exec::docker_attach_from_list(&mut state, "alpha", &list);
    assert!(res.contains("docker:"), "应给出可读错误或成功提示: {res}");
    let ret = state
        .active_tab()
        .docker_return
        .as_ref()
        .expect("应记录 docker_return");
    assert_eq!(ret.cursor, 0, "返回索引应对应预览的容器");
}

#[test]
fn docker_ui_7_select_tab_keeps_overlay_and_restores_focus() {
    // DOCKER-UI-7：无预览 DockerSelect（S0/S1/S2）Tab 保留覆盖层于锚定栏，
    // 焦点切到对侧目录栏（Normal 可导航/yy/p）；再次 Tab/Space 回锚定栏恢复。
    let (tmp, mut state) = make_state(0);
    let left_dir = tmp.path().join("left");
    let right_dir = tmp.path().join("right");
    let sub_dir = right_dir.join("sub");
    fs::create_dir_all(&left_dir).unwrap();
    fs::create_dir_all(&sub_dir).unwrap();
    fs::write(left_dir.join("leftfile"), "L").unwrap();
    fs::write(right_dir.join("f1"), "1").unwrap();
    fs::write(right_dir.join("f2"), "2").unwrap();
    state.tabs[0] = Tab::from_physical(&left_dir, Config::default()).unwrap();
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(&right_dir, Config::default()).unwrap();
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
    list.scroll = 2;
    list.search = crate::app::docker_ui::DockerSearchState::Input {
        query: "al".to_owned(),
    };
    list.count = Some(3);
    list.g_pending = true;
    list.d_pending = true;
    list.y_pending = true;
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Left);

    let mut mode = crate::app::docker_select_tab_suspend(&mut state, &mut list);
    assert!(matches!(mode, InputMode::Normal), "模式回 Normal");
    assert_eq!(
        state.active_tab().focus,
        crate::tab::Focus::Right,
        "焦点应切到对侧目录栏"
    );
    assert!(
        list.count.is_none() && !list.g_pending && !list.d_pending && !list.y_pending,
        "离开列表时清待决计数/前缀"
    );
    let dormant = state
        .active_tab()
        .docker_dormant
        .as_ref()
        .expect("覆盖层应驻留");
    assert_eq!(dormant.anchor, crate::tab::Focus::Left, "锚定原焦点栏");
    assert_eq!(dormant.list.cursor, 1, "保留列表光标");
    assert_eq!(dormant.list.scroll, 2, "保留列表滚动");
    assert_eq!(
        dormant.list.search,
        crate::app::docker_ui::DockerSearchState::Input {
            query: "al".to_owned()
        },
        "保留搜索状态"
    );

    // 对侧目录走完整 Normal 操作：导航 / yy / 粘贴均作用于右侧。
    let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
    let mut input = InputState::default();
    let mut msg = None;
    let _ = handle_key(
        &mut state,
        &mut input,
        &mut msg,
        key(KeyCode::Char('j')),
        20,
    );
    assert_eq!(state.active_tab().right.cursor, 1, "j 应作用于对侧目录");
    assert_eq!(state.active_tab().cursor, 0, "锚定栏底层光标不应被改动");
    assert!(state.active_tab().docker_dormant.is_some());
    let selected_name = state.active_tab().right.entries[state.active_tab().right.cursor]
        .name
        .clone();
    let expected_yank = right_dir.join(&selected_name);
    for _ in 0..2 {
        let _ = handle_key(
            &mut state,
            &mut input,
            &mut msg,
            key(KeyCode::Char('y')),
            20,
        );
    }
    assert_eq!(
        state
            .yank
            .as_ref()
            .expect("yy 应作用于对侧目录并写入 yank 缓冲")
            .paths,
        vec![expected_yank.clone()],
        "yy 应复制对侧目录选中文件"
    );
    assert!(state.active_tab().docker_dormant.is_some());
    // Esc 作用于对侧目录，不关闭锚定栏覆盖层。
    let _ = handle_key(&mut state, &mut input, &mut msg, key(KeyCode::Esc), 20);
    assert!(matches!(mode, InputMode::Normal));
    assert!(state.active_tab().docker_dormant.is_some());
    // 进入子目录并 p 粘贴，验证跨栏文件操作不被覆盖层吞掉。
    let sub_idx = state
        .active_tab()
        .right
        .entries
        .iter()
        .position(|e| e.name == "sub")
        .expect("sub 目录条目");
    state.active_tab_mut().right.cursor = sub_idx;
    let _ = handle_key(
        &mut state,
        &mut input,
        &mut msg,
        key(KeyCode::Char('l')),
        20,
    );
    assert_eq!(
        state.active_tab().right.location,
        Location::Physical(sub_dir.clone()),
        "l 应进入对侧目录的子目录"
    );
    let _ = handle_key(
        &mut state,
        &mut input,
        &mut msg,
        key(KeyCode::Char('p')),
        20,
    );
    assert!(
        sub_dir.join(&selected_name).exists(),
        "p 应把 yank 文件粘贴到对侧子目录"
    );
    assert!(state.active_tab().docker_dormant.is_some());

    // Tab 从对侧回锚定栏 -> 恢复 DockerSelect 且保留列表状态。
    let _ = handle_key(&mut state, &mut input, &mut msg, key(KeyCode::Tab), 20);
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Left);
    crate::app::restore_docker_dormant_if_focused(&mut state, &mut mode);
    let restored = match &mode {
        InputMode::DockerSelect(l) => l.clone(),
        _ => panic!("焦点回锚定栏应恢复 DockerSelect"),
    };
    assert_eq!(restored.cursor, 1, "恢复后保留光标");
    assert_eq!(restored.scroll, 2, "恢复后保留滚动");
    assert_eq!(
        restored.search,
        crate::app::docker_ui::DockerSearchState::Input {
            query: "al".to_owned()
        },
        "恢复后保留搜索状态"
    );
    assert_eq!(restored.containers.len(), 2);
    assert!(state.active_tab().docker_dormant.is_none());

    // 反方向：锚定右栏、焦点在左；Space 回右栏恢复（S2 搜索态）。
    let mut list = restored;
    list.cursor = 0;
    list.scroll = 0;
    list.search = crate::app::docker_ui::DockerSearchState::Normal {
        query: "beta".to_owned(),
    };
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    let mut mode = crate::app::docker_select_tab_suspend(&mut state, &mut list);
    assert!(matches!(mode, InputMode::Normal));
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Left);
    assert_eq!(
        state.active_tab().docker_dormant.as_ref().unwrap().anchor,
        crate::tab::Focus::Right
    );
    let _ = handle_key(
        &mut state,
        &mut input,
        &mut msg,
        key(KeyCode::Char(' ')),
        20,
    );
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Right);
    crate::app::restore_docker_dormant_if_focused(&mut state, &mut mode);
    match &mode {
        InputMode::DockerSelect(l) => {
            assert_eq!(l.cursor, 0);
            assert_eq!(
                l.search,
                crate::app::docker_ui::DockerSearchState::Normal {
                    query: "beta".to_owned()
                }
            );
        }
        _ => panic!("Space 回锚定栏应恢复 DockerSelect"),
    }
    assert!(state.active_tab().docker_dormant.is_none());
}

#[test]
fn docker_ui_13_search_accepts_jk_and_filter_accepts_chars() {
    // DOCKER-UI-13：SEARCH 输入态 j/k 等字符全部进查询；FILTER 输入态可输入过滤内容。
    let (_tmp, mut state) = make_state(1);
    let mk = |name: &str, image: &str| crate::remote::docker::DockerContainer {
        name: name.to_owned(),
        id: "abcdef0123456789".to_owned(),
        status: "Up".to_owned(),
        image: image.to_owned(),
        created: 86_400,
        size_rw: Some(2048),
        run_state: crate::remote::docker::ContainerRunState::Running,
        source: crate::remote::docker::ContainerSource::Regular,
    };
    let mut list = crate::app::docker_ui::DockerListState::new(vec![
        mk("alpha", "busybox:latest"),
        mk("jupyter", "python:3"),
        mk("beta", "alpine:3"),
    ]);
    let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
    list.search = crate::app::docker_ui::DockerSearchState::Input {
        query: String::new(),
    };
    let mut msg = None;
    for ch in ['j', 'u', 'p'] {
        let _ = crate::app::handle_docker_input_key(
            &mut state,
            &mut list,
            &mut msg,
            key(KeyCode::Char(ch)),
            20,
        );
    }
    assert_eq!(
        list.search,
        crate::app::docker_ui::DockerSearchState::Input {
            query: "jup".to_owned()
        },
        "SEARCH 应能输入含 j 的查询词"
    );
    assert_eq!(list.cursor, 1, "incsearch 定位到 jupyter");
    assert_eq!(list.visible_len(), 3, "搜索不缩减列表");

    let mut flist = crate::app::docker_ui::DockerListState::new(vec![
        mk("alpha", "busybox:latest"),
        mk("jupyter", "python:3"),
        mk("beta", "alpine:3"),
    ]);
    flist.search = crate::app::docker_ui::DockerSearchState::FilterInput {
        query: String::new(),
    };
    for ch in ['a', '*'] {
        let _ = crate::app::handle_docker_input_key(
            &mut state,
            &mut flist,
            &mut msg,
            key(KeyCode::Char(ch)),
            20,
        );
    }
    assert_eq!(
        flist.search,
        crate::app::docker_ui::DockerSearchState::FilterInput {
            query: "a*".to_owned()
        },
        "FILTER 应能输入内容"
    );
    assert_eq!(
        flist.visible_indices(),
        vec![0, 2],
        "glob 实时过滤（名称/镜像）"
    );
}

#[test]
fn docker_ui_13_mode_badges_and_filter_title() {
    // DOCKER-UI-13：三态 badge 与 `=` 过滤标题边界。
    use crate::remote::docker::{ContainerRunState, ContainerSource};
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
        run_state: ContainerRunState::Running,
        source: ContainerSource::Regular,
    };
    let base = crate::app::docker_ui::DockerListState::new(vec![mk("alpha"), mk("beta")]);
    let draw = |list: crate::app::docker_ui::DockerListState| {
        let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 10)).unwrap();
        t.draw(|f| render(f, &state, &InputMode::DockerSelect(list), None))
            .unwrap();
        t.backend().buffer().clone()
    };
    let row = |b: &ratatui::buffer::Buffer, y: u16| -> String {
        (0..120u16).map(|x| b[(x, y)].symbol()).collect()
    };
    let [_, left, _, _] = crate::app::render::pane_layout(
        ratatui::layout::Rect::new(0, 0, 120, 10),
        state.config.ui.layout(),
        false,
    );

    let b = draw(base.clone());
    assert!(
        row(&b, 9).contains("DOCKER NORMAL"),
        "常规导航 badge: {}",
        row(&b, 9)
    );

    let mut search = base.clone();
    search.search = crate::app::docker_ui::DockerSearchState::Input {
        query: "al".to_owned(),
    };
    let b = draw(search);
    assert!(
        row(&b, 9).contains("DOCKER SEARCH"),
        "搜索 badge: {}",
        row(&b, 9)
    );
    assert!(
        row(&b, left.y).starts_with("/al"),
        "搜索标题行: {}",
        row(&b, left.y)
    );

    let mut filter = base;
    filter.search = crate::app::docker_ui::DockerSearchState::FilterInput {
        query: "al".to_owned(),
    };
    let b = draw(filter);
    assert!(
        row(&b, 9).contains("DOCKER FILTER"),
        "过滤 badge: {}",
        row(&b, 9)
    );
    assert!(
        row(&b, 9).contains("=al"),
        "状态栏中段显示 =query: {}",
        row(&b, 9)
    );
    let title = row(&b, left.y);
    assert!(
        title.starts_with("docker://"),
        "顶部标题保持 docker://: {title}"
    );
    assert!(
        title.contains("[filter: al]"),
        "顶部标题附过滤标记: {title}"
    );
    assert!(!title.starts_with('='), "=query 不出现在顶部标题: {title}");
}

#[test]
fn docker_detail_load_spawns_without_blocking() {
    // DOCKER-PREVIEW-FIX-2：`w` 详情读取（含 ~1s stats 取样）在后台执行。
    let (_tmp, mut state) = make_state(1);
    let t0 = std::time::Instant::now();
    crate::app::docker_ui::spawn_container_detail_load(
        &mut state,
        "nonexistent-container-xyz".to_owned(),
        crate::remote::docker::ContainerSource::Regular,
        crate::app::docker_ui::DockerListState::new(vec![]),
    );
    assert!(
        t0.elapsed() < std::time::Duration::from_millis(500),
        "w 不得同步等待容器详情，实际 {:?}",
        t0.elapsed()
    );
    let rx = state.docker_detail_rx.take().expect("应设置详情结果通道");
    // 有 daemon 时先收 Base（约 1ms），再收 Runtime（约 1s stats）；无 daemon 收 Err。
    if let Ok(Ok(crate::app::docker_ui::DockerDetailUpdate::Base { seq, .. })) =
        rx.recv_timeout(std::time::Duration::from_secs(8))
    {
        assert_eq!(seq, state.docker_detail_gen, "异步结果代次应匹配最新请求");
        let _ = rx.recv_timeout(std::time::Duration::from_secs(8));
    }
}

fn docker_ui_10_container(
    name: &str,
    source: crate::remote::docker::ContainerSource,
) -> crate::remote::docker::DockerContainer {
    crate::remote::docker::DockerContainer {
        name: name.to_owned(),
        id: format!("{name}0123456789abcdef"),
        status: "running".to_owned(),
        image: "img:latest".to_owned(),
        created: 86_400,
        size_rw: Some(2048),
        run_state: crate::remote::docker::ContainerRunState::Running,
        source,
    }
}

#[test]
fn docker_ui_10_handle_load_result_modes_and_askpass_flow() {
    // DOCKER-UI-10：后台结果 Ready 进入对应模式的列表；需要 sudo 密码转
    // 既有 AskPass（携带 DockerList 操作）；失败/空列表保持状态不变。
    use crate::remote::docker::{ContainerSource, DockerListMode, DockerLoadOutcome};
    let (_tmp, mut state) = make_state(1);
    let mut mode = InputMode::Normal;
    let mut msg: Option<String> = None;
    let containers = vec![
        docker_ui_10_container("u1", ContainerSource::Regular),
        docker_ui_10_container("s1", ContainerSource::Sudo),
    ];
    crate::app::handle_docker_load_result(
        &mut state,
        Ok(DockerLoadOutcome::Ready {
            mode: DockerListMode::Merge,
            containers,
        }),
        &mut mode,
        &mut msg,
    );
    assert!(msg.is_none());
    match &mode {
        InputMode::DockerSelect(st) => {
            assert_eq!(st.mode, DockerListMode::Merge);
            assert_eq!(st.containers.len(), 2);
            assert_eq!(st.containers[0].name, "u1");
            assert_eq!(st.containers[0].source, ContainerSource::Regular);
            assert_eq!(st.containers[1].name, "s1");
            assert_eq!(st.containers[1].source, ContainerSource::Sudo);
        }
        other => panic!("应进入 DockerSelect，实际 {other:?}"),
    }

    // 需要 sudo 密码：进入 AskPass，操作为 DockerList（保留模式）。
    let mut mode = InputMode::Normal;
    let mut msg = None;
    crate::app::handle_docker_load_result(
        &mut state,
        Ok(DockerLoadOutcome::SudoPasswordRequired {
            mode: DockerListMode::Sudo,
        }),
        &mut mode,
        &mut msg,
    );
    match &mode {
        InputMode::AskPass { op, input } => {
            assert!(input.is_empty());
            assert!(matches!(
                op,
                crate::privilege::PrivOp::DockerList {
                    mode: DockerListMode::Sudo
                }
            ));
            assert!(
                op.describe().contains("sudo"),
                "描述可读: {}",
                op.describe()
            );
        }
        other => panic!("应进入 AskPass，实际 {other:?}"),
    }
    assert!(msg.unwrap_or_default().contains("sudo 需要密码"));

    // 空列表提示保持模式不变。
    let mut mode = InputMode::Normal;
    let mut msg = None;
    crate::app::handle_docker_load_result(
        &mut state,
        Ok(DockerLoadOutcome::Ready {
            mode: DockerListMode::Sudo,
            containers: Vec::new(),
        }),
        &mut mode,
        &mut msg,
    );
    assert!(matches!(mode, InputMode::Normal));
    assert!(msg.unwrap_or_default().contains("sudo 列表为空"));

    // 错误提示保持模式不变。
    let mut mode = InputMode::Normal;
    let mut msg = None;
    crate::app::handle_docker_load_result(
        &mut state,
        Err("docker: sudo docker ps 失败".to_owned()),
        &mut mode,
        &mut msg,
    );
    assert!(matches!(mode, InputMode::Normal));
    assert!(msg.unwrap_or_default().contains("sudo docker ps 失败"));
}

#[test]
fn docker_ui_10_command_modes_parse_and_dispatch_in_background() {
    // DOCKER-UI-10：`:docker sudo` / `:docker merge` 立即返回加载提示并设后台通道；
    // 多余参数/未知子命令给可读用法错误。
    let (_tmp, mut state) = make_state(1);
    let t0 = std::time::Instant::now();
    let out = exec_command_impl(&mut state, "docker sudo").unwrap();
    assert!(t0.elapsed() < std::time::Duration::from_millis(300));
    assert!(state.docker_load_rx.is_some(), "sudo 模式应设置后台通道");
    match out {
        ExecOutcome::Done { msg: Some(m) } => {
            assert!(m.contains("sudo"), "加载提示: {m}");
        }
        other => panic!("应返回加载提示，实际 {other:?}"),
    }
    drop(state.docker_load_rx.take());

    let err = exec_command_impl(&mut state, "docker merge extra").unwrap_err();
    assert!(err.contains("额外参数"), "多余参数应报错: {err}");
    assert!(state.docker_load_rx.is_none());
    let err = exec_command_impl(&mut state, "docker bogus").unwrap_err();
    assert!(err.contains("未知子命令"), "未知子命令应报错: {err}");

    let out = exec_command_impl(&mut state, "docker --merge").unwrap();
    assert!(state.docker_load_rx.is_some(), "merge 模式应设置后台通道");
    match out {
        ExecOutcome::Done { msg: Some(m) } => {
            assert!(m.contains("合并"), "加载提示: {m}");
        }
        other => panic!("应返回加载提示，实际 {other:?}"),
    }
    drop(state.docker_load_rx.take());
}

#[test]
fn docker_ui_11_sudo_source_routes_align_regular_commands() {
    // DOCKER-UI-11：sudo 来源与常规共享同一后端能力，命令按来源加 `sudo -n docker`
    // 前缀（不经 shell）；`sudo-docker:<name>` 会话标识与常规 `docker:<name>` 区分。
    use crate::remote::docker::{
        ContainerSource, SUDO_DOCKER_PREFIX, container_name, docker_logs_shell_command_for_source,
        docker_shell_command_for_source, docker_shell_shell_command_for_source, is_docker_remote,
    };
    assert!(is_docker_remote("docker:web"));
    assert!(is_docker_remote("sudo-docker:web"));
    assert_eq!(container_name("docker:web"), Some("web"));
    assert_eq!(container_name("sudo-docker:web"), Some("web"));
    assert_eq!(SUDO_DOCKER_PREFIX, "sudo-docker:");
    assert!(!is_docker_remote("sftp-web"));

    let (prog, args) = docker_shell_command_for_source(ContainerSource::Regular, "web").unwrap();
    assert_eq!(prog, "docker");
    assert_eq!(args[0], "exec");
    let (prog, args) = docker_shell_command_for_source(ContainerSource::Sudo, "web").unwrap();
    assert_eq!(prog, "sudo");
    assert_eq!(&args[..3], &["-n", "docker", "exec"]);
    assert!(args.windows(2).any(|w| w == ["web", "sh"]));

    let regular_logs =
        docker_logs_shell_command_for_source(ContainerSource::Regular, "web", 200, true).unwrap();
    assert!(regular_logs.starts_with("docker logs "), "{regular_logs}");
    let sudo_logs =
        docker_logs_shell_command_for_source(ContainerSource::Sudo, "web", 200, true).unwrap();
    assert!(sudo_logs.starts_with("sudo -n docker logs "), "{sudo_logs}");
    let sudo_shell = docker_shell_shell_command_for_source(ContainerSource::Sudo, "web").unwrap();
    assert!(
        sudo_shell.starts_with("sudo -n docker exec "),
        "{sudo_shell}"
    );
    assert!(
        crate::remote::docker::SudoDockerFs::new("bad/name", true).is_err(),
        "非法容器名应拒绝"
    );
    use crate::remote::RemoteFs;
    let fs = crate::remote::docker::SudoDockerFs::new("web", true).unwrap();
    assert!(fs.is_running());
    assert!(!fs.is_read_only());
    assert_eq!(fs.container(), "web");
    assert!(
        crate::remote::docker::SudoDockerFs::new("stopped", false)
            .unwrap()
            .is_read_only()
    );
}

#[test]
fn docker_ui_10_dormant_preserves_mode_and_sources() {
    // DOCKER-UI-10：覆盖层驻留（Tab）与返回列表保持 mode 与来源字段。
    use crate::remote::docker::{ContainerSource, DockerListMode};
    let (_tmp, mut state) = make_state(1);
    let mk = |name, source| docker_ui_10_container(name, source);
    let mut list = crate::app::docker_ui::DockerListState::new_with_mode(
        DockerListMode::Merge,
        vec![
            mk("u1", ContainerSource::Regular),
            mk("s1", ContainerSource::Sudo),
        ],
    );
    let _ = crate::app::docker_select_tab_suspend(&mut state, &mut list);
    let dormant = state.active_tab().docker_dormant.as_ref().unwrap();
    assert_eq!(dormant.list.mode, DockerListMode::Merge);
    assert_eq!(dormant.list.containers[0].source, ContainerSource::Regular);
    assert_eq!(dormant.list.containers[1].source, ContainerSource::Sudo);
}

#[test]
fn fix_cmd_scores_cache_1_filters_from_memory_snapshot() {
    let (_tmp, mut state) = make_state(1);
    // 注入快照而非写 redb：证明每键过滤不再触发 redb 重放。
    let mut scores = std::collections::HashMap::new();
    scores.insert("archive".to_owned(), 9.0);
    scores.insert("about".to_owned(), 1.0);
    state.cmd_scores_cache = Some(scores);
    assert_eq!(state.cmd_scores_snapshot().get("archive"), Some(&9.0));
    let (cands, _) = crate::app::exec::command_completion_candidates("a", &state);
    assert_eq!(cands.first().map(String::as_str), Some("archive"));
    // 快照未失效时保持稳定，不随每次过滤重新读库。
    let (again, _) = crate::app::exec::command_completion_candidates("a", &state);
    assert_eq!(cands, again);
    assert!(state.cmd_scores_cache.is_some());
    state.refresh_cmd_scores();
    assert!(state.cmd_scores_cache.is_some());
}

#[test]
fn fix_cmd_enter_tab_1_s4_and_tab_decisions() {
    use crate::app::{s4_enter_decision, tab_arg_decision};
    assert_eq!(s4_enter_decision(None), None);
    assert_eq!(
        s4_enter_decision(Some("--dry-run")),
        Some("--dry-run ".to_owned())
    );
    // Tab 对有参数 Schema 的内部命令与有 --help 候选的外部命令返回命令文本。
    assert_eq!(
        tab_arg_decision("archive "),
        Some(("archive".to_owned(), false))
    );
    assert_eq!(tab_arg_decision("!echo "), Some(("!echo".to_owned(), true)));
    assert_eq!(
        tab_arg_decision("cd "),
        None,
        "无参数 Schema 的命令不弹面板"
    );
    assert_eq!(tab_arg_decision(""), None);
}

#[test]
fn i18n_cmd_lang_global_hot_switch_and_auto() {
    let _guard = crate::i18n::LOCALE_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let before = rust_i18n::locale().to_string();
    let tmp = tempfile::TempDir::new().unwrap();
    let path = tmp.path().join("locale.toml");
    // RAII：即便中途断言失败也恢复全局 locale 与路径覆写，避免污染后续测试（AGENTS §7）。
    struct LocaleRestore(String);
    impl Drop for LocaleRestore {
        fn drop(&mut self) {
            crate::i18n::set_locale_path_override(None);
            rust_i18n::set_locale(&self.0);
        }
    }
    let _restore = LocaleRestore(before.clone());
    crate::i18n::set_locale_path_override(Some(path.clone()));
    let (_tmp_state, mut state) = make_state(1);
    state.active_tab_mut().on_parent_row = true;

    let msg = match exec_command_impl(&mut state, "lang en-US") {
        Ok(ExecOutcome::Done { msg: Some(m) }) => m,
        other => panic!(":lang en-US 失败: {other:?}"),
    };
    assert_eq!(msg, "UI language: en-US");
    assert_eq!(rust_i18n::locale().to_string(), "en-US");
    assert_eq!(
        crate::i18n::load_persisted_locale_from(&path).as_deref(),
        Some("en-US")
    );
    assert_eq!(
        crate::i18n::help_title(),
        "rvifm Help (Vim-style File Manager)"
    );

    let msg = match exec_command_impl(&mut state, "lang") {
        Ok(ExecOutcome::Done { msg: Some(m) }) => m,
        other => panic!(":lang 无参失败: {other:?}"),
    };
    assert!(msg.contains("自动选择"), "实际: {msg}");
    assert!(!path.exists());
    assert!(exec_command_impl(&mut state, "lang xx-XX").is_err());
    assert_eq!(rust_i18n::locale().to_string(), "zh-CN");
}

#[test]
fn fix_fish_history_live_1_refresh_respects_scan_config() {
    let (_tmp, mut state) = make_state(1);
    state.history_commands = vec!["!sentinel-cmd".to_owned()];
    state.config.command.scan_shell_history = false;
    state.refresh_history_commands();
    assert_eq!(state.history_commands, vec!["!sentinel-cmd".to_owned()]);
    state.config.command.scan_shell_history = true;
    assert!(state.config.command.scan_shell_history);
}

#[test]
fn fix_cmd_arg_search_1_filter_navigate_and_selected() {
    use crate::app::CmdArgState;
    let mut arg = CmdArgState {
        command: "archive".to_owned(),
        help: "打包".to_owned(),
        args: vec![
            ("left".to_owned(), "打包左栏".to_owned()),
            ("right".to_owned(), "打包右栏".to_owned()),
            ("checksum=md5".to_owned(), "附加 MD5".to_owned()),
        ],
        index: 0,
        external: false,
        filter: None,
    };
    assert_eq!(arg.selected(), Some("left"));
    arg.filter = Some("MD5".to_owned());
    assert_eq!(arg.visible().len(), 1);
    assert_eq!(arg.selected(), Some("checksum=md5"));
    arg.navigate(true);
    assert_eq!(arg.selected(), Some("checksum=md5"), "过滤结果只有一项");
    arg.filter = Some("打包".to_owned());
    assert_eq!(arg.visible().len(), 2);
    arg.index = 0;
    arg.navigate(true);
    assert_eq!(arg.selected(), Some("right"));
    arg.filter = None;
    arg.index = 0;
    assert_eq!(arg.selected(), Some("left"));
}

#[test]
fn fix_s4_arg_fill_1_search_enter_and_full_command_rebuild() {
    use crate::app::{CmdArgState, s4_enter_decision};
    let arg = CmdArgState {
        command: "!ls".to_owned(),
        help: "ls --help".to_owned(),
        args: vec![
            ("-l".to_owned(), "长格式".to_owned()),
            ("-a".to_owned(), "显示隐藏".to_owned()),
        ],
        index: 0,
        external: true,
        filter: Some("a".to_owned()),
    };
    // /a 过滤后首项即 -a；Enter 直接回填（一段式）。
    assert_eq!(arg.selected(), Some("-a"));
    let mut input = "!ls ".to_owned();
    if let Some(value) = s4_enter_decision(arg.selected()) {
        input.push_str(&value);
    }
    assert_eq!(input, "!ls -a ");
    let (_tmp, mut state) = make_state(1);
    state.history_commands = vec!["ls -a".to_owned(), "ls -l".to_owned()];
    let mut comp = Some(crate::app::exec::build_command_list_comp(&state, "!ls "));
    crate::app::rebuild_comp_after_arg_fill(&state, &input, &mut comp);
    assert!(comp.is_some(), "完整命令行有历史候选时保留补全态");
    assert_eq!(input, "!ls -a ");
    // 无候选时清 comp，仅状态栏显示 :input。
    state.history_commands.clear();
    crate::app::rebuild_comp_after_arg_fill(&state, &input, &mut comp);
    assert!(comp.is_none());
}
