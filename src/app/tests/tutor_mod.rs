use super::*;

#[test]
fn m563_tutor_dialog_geometry_and_progress_bar() {
    // M56-3/M56-4：80% 居中对话框、极小终端全屏降级、带边框进度条。
    let rect = tutor_dialog_rect(ratatui::layout::Rect::new(0, 0, 100, 30));
    assert_eq!((rect.width, rect.height), (80, 24));
    assert_eq!(rect.x, 10);
    assert_eq!(rect.y, 3);
    assert_eq!(
        tutor_dialog_rect(ratatui::layout::Rect::new(0, 0, 40, 30)).width,
        40
    );
    assert_eq!(
        tutor_dialog_rect(ratatui::layout::Rect::new(0, 0, 100, 10)).height,
        10
    );
    // M77-2：进度条色块充满给定宽度，无右侧数字。
    let bar = tutor_bar_spans(42, 10);
    let filled: usize = bar.iter().map(|s| s.content.len()).sum();
    assert_eq!(filled, 10);
    assert!(bar.iter().any(|s| s.style.bg == Some(Color::DarkGray)));
    assert!(bar.iter().any(|s| s.style.bg == Some(Color::Black)));
}

#[test]
fn m568_complete_module_reset_confirmation() {
    // M56-8：100% 模块判定 + 重入重置确认提示。
    let base = crate::tutor::module_by_id("core_nav").unwrap();
    let mut complete = crate::tutor::TutorProgress::new();
    let mut mp = crate::tutor::ModuleProgress::default();
    for item in &base.items {
        mp.mastered.push(item.id.clone());
    }
    complete.insert(base.id.clone(), mp);
    assert!(tutor_module_is_complete(&complete, &base));
    let mut partial = crate::tutor::TutorProgress::new();
    let mut mp2 = crate::tutor::ModuleProgress::default();
    mp2.mastered.push(base.items[0].id.clone());
    partial.insert(base.id.clone(), mp2);
    assert!(!tutor_module_is_complete(&partial, &base));
    let (_tmp, state) = make_state(2);
    let mode = InputMode::TutorResetConfirm {
        module_id: "core_nav".to_owned(),
        from_list: true,
    };
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 20)).unwrap();
    terminal.draw(|f| render(f, &state, &mode, None)).unwrap();
    let all: String = (0..20)
        .map(|y| {
            (0..80)
                .map(|x| terminal.backend().buffer()[(x, y)].symbol())
                .collect::<String>()
        })
        .collect();
    let compact: String = all.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(compact.contains("重置后将重新显示所有条目"), "{compact}");
}

#[test]
fn m567_done_enter_returns_to_guide_list() {
    // M56-7：模块完成后 Enter = 继续学习其它模块；未完成时 Enter 仍放行。
    let base = crate::tutor::module_by_id("core_nav").unwrap();
    let (_tmp, mut state) = make_state(2);
    let session = |done: bool| crate::tutor::TutorSession {
        module: base.clone(),
        idx: 0,
        marks: Vec::new(),
        done,
        review: false,
    };
    state.tutor = Some(session(true));
    let ev = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(tutor_hotkey(&mut state, &ev), TutorHotkey::ExitToList);
    assert!(state.tutor.is_none());
    state.tutor = Some(session(false));
    assert_eq!(tutor_hotkey(&mut state, &ev), TutorHotkey::None);
    assert!(state.tutor.is_some());
}

#[test]
fn m566_wrong_only_keeps_original_item_numbering() {
    // M56-6：有记录模块只显示错题，但编号仍是原模块编号（不重排为 1/N）。
    let base = crate::tutor::module_by_id("core_nav").unwrap();
    let wrong_id = base.items[2].id.clone();
    let mut progress = crate::tutor::TutorProgress::new();
    let mut mp = crate::tutor::ModuleProgress::default();
    mp.skipped.push(wrong_id.clone());
    progress.insert(base.id.clone(), mp);
    let subset = crate::tutor::wrong_items_only(&progress, &base.id, &base.items).unwrap();
    assert_eq!(subset.len(), 1);
    assert_eq!(subset[0].id, wrong_id);
    let (_tmp, mut state) = make_state(2);
    state.tutor = Some(crate::tutor::TutorSession {
        module: crate::tutor::TutorModule {
            items: subset,
            ..base.clone()
        },
        idx: 0,
        marks: Vec::new(),
        done: false,
        review: true,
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
    let compact: String = all.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(
        compact.contains(&format!("(3/{})", base.items.len())),
        "应保持原编号: {compact}"
    );
}

#[test]
fn m565_tutor_search_filters_while_typing() {
    // M56-5：输入态渲染即按当前输入过滤；清空后显示全部模块。
    let (_tmp, state) = make_state(2);
    let dump = |input: &str| -> String {
        let mode = InputMode::TutorListSearch {
            input: input.to_owned(),
            cursor: 0,
        };
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 30)).unwrap();
        terminal.draw(|f| render(f, &state, &mode, None)).unwrap();
        let all: String = (0..30)
            .map(|y| {
                (0..80)
                    .map(|x| terminal.backend().buffer()[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect();
        all.chars().filter(|c| !c.is_whitespace()).collect()
    };
    let filtered = dump("core");
    assert!(filtered.contains("core_nav"), "{filtered}");
    assert!(!filtered.contains("file_ops"), "{filtered}");
    assert!(filtered.contains('▋'), "输入态应有光标: {filtered}");
    let all = dump("");
    assert!(
        all.contains("core_nav") && all.contains("file_ops"),
        "{all}"
    );
}

#[test]
fn m673_tutor_entry_locations_sandbox() {
    // M67-3：进入向导会话后左右栏定位到沙箱目录，焦点回左。
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    enter_tutor_sandbox(&mut state);
    let tab = state.active_tab();
    assert_eq!(tab.focus, crate::tab::Focus::Left);
    assert!(matches!(&tab.location, Location::Physical(p) if p.ends_with("rvifm-tutor/left")));
    assert!(
        matches!(&tab.right.location, Location::Physical(p) if p.ends_with("rvifm-tutor/right"))
    );
}

#[test]
fn m641_tutor_cultivation_ranks() {
    use crate::app::render::tutor_rank;
    assert_eq!(tutor_rank(&rank_progress(0, false, false)).name, "入门");
    assert_eq!(tutor_rank(&rank_progress(1, false, false)).name, "炼气");
    // 筑基严格绑定 core_nav 完成，即使掌握率很低。
    let base = tutor_rank(&rank_progress(1, true, false));
    assert_eq!(base.name, "筑基");
    assert_eq!(base.symbol, "▤");
    let total: usize = crate::tutor::builtin_modules()
        .iter()
        .map(|m| m.items.len())
        .sum();
    assert_eq!(tutor_rank(&rank_progress(total, true, false)).name, "真仙");
    assert_eq!(tutor_rank(&rank_progress(total, true, true)).name, "渡劫");
    // 小阶段：超过 15% 进入金丹初期（按当前条目总数换算，避免计数漂移）。
    let at = total * 15 / 100 + 1;
    let jin = tutor_rank(&rank_progress(at, false, false));
    assert_eq!(jin.name, "金丹");
    assert_eq!(jin.stage, "初期");
}

#[test]
fn m562_first_run_enters_guide_mode() {
    // M56-2：无配置 → 向导；有配置 → Normal（纯函数，不依赖宿主 HOME）。
    assert!(matches!(
        initial_mode_for_startup(false),
        InputMode::TutorList { .. }
    ));
    assert_eq!(initial_mode_for_startup(true), InputMode::Normal);
}

#[test]
fn m4810_tutor_list_search_reset_wrong_only_and_exit_to_list() {
    // M48-10：列表 / 搜索、d reset、有记录只显示错题、结束 Ctrl+N 回列表。
    use crate::app::{TutorHotkey, TutorListOutcome, tutor_list_key};
    use crate::tutor::{TutorSession, merge_session};

    let mut cursor = 0usize;
    assert_eq!(
        tutor_list_key(&mut cursor, 14, KeyCode::Char('/')),
        TutorListOutcome::Search
    );
    assert_eq!(
        tutor_list_key(&mut cursor, 14, KeyCode::Char('d')),
        TutorListOutcome::Reset(0)
    );
    assert_eq!(KeyCode::Char('j'), KeyCode::Char('j'));

    // 错题过滤纯函数：两条里只保留 skipped 的一条。
    let modules = crate::tutor::builtin_modules();
    let base = modules[0].clone();
    let item0 = base.items[0].id.clone();
    let progress = merge_session(Default::default(), &base.id, &[(item0.clone(), false)]);
    let wrong = crate::tutor::wrong_items_only(&progress, &base.id, &base.items).unwrap();
    assert_eq!(wrong.len(), 1);
    assert_eq!(wrong[0].id, item0);

    // done 会话的 Ctrl+N → ExitToList（未结束时仍为 Marked）。
    let mut state = AppState::new(
        Tab::from_physical(std::env::temp_dir().as_path(), Config::default()).unwrap(),
    );
    state.tutor = Some(TutorSession {
        module: base,
        idx: 0,
        marks: Vec::new(),
        done: true,
        review: false,
    });
    let key = KeyEvent::new(KeyCode::Char('n'), KeyModifiers::CONTROL);
    assert_eq!(tutor_hotkey(&mut state, &key), TutorHotkey::ExitToList);
    assert!(state.tutor.is_none());
}

#[test]
fn m48fix_invalid_focus_dir_falls_back_before_spawn() {
    // 焦点目录被删除/移走时不得把不存在路径交给 tmux -c。
    let tmp = TempDir::new().unwrap();
    let gone = tmp.path().join("deleted");
    assert!(!gone.exists());
    let resolved = safe_external_dir(&gone);
    assert!(
        resolved.is_dir(),
        "回退目录必须真实存在: {}",
        resolved.display()
    );
    assert_ne!(resolved, gone);
}

#[test]
fn m458a_tutor_session_in_normal_mode_renders_panel_not_list() {
    // M45-8a：进入会话后 mode 必须为 Normal——否则 render 先匹配 TutorList
    // 全屏列表，底部 Panel 不可见。此测试锁定"Normal + session = Panel"不变量。
    let (_tmp, mut state) = make_state(2);
    let module = crate::tutor::module_by_id("core_nav").unwrap();
    state.tutor = Some(crate::tutor::TutorSession {
        module: module.clone(),
        idx: 0,
        marks: Vec::new(),
        done: false,
        review: false,
    });
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(70, 14)).unwrap();
    // mode = Normal（修复后 run 循环从 TutorList 进入会话时所设）。
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend();
    let text: String = (0..14)
        .flat_map(|y| (0..70).map(move |x| buf.buffer()[(x, y)].symbol().to_owned()))
        .collect();
    // CJK 双宽 + TestBackend 续格伪影：断言前去空白（M21-E3 坑）。
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(
        compact.contains("预期:"),
        "Normal + session 应渲染底部 Panel: {compact}"
    );
    assert!(
        !compact.contains("选择要学习"),
        "不得渲染全屏模块列表（mode 必须是 Normal 而非 TutorList）"
    );
}

#[test]
fn m455a_without_cmd_topic_filters_only_commands() {
    // M45-5a：cmd topic（cd/tabnew）从跳转选择器剔除，dir/file 保留。
    let entries = vec![
        scored("/home/u/Downloads", "dir", 9.0),
        scored("cd ~", "cmd", 8.0),
        scored("/home/u/notes.md", "file", 7.0),
        scored("tabnew", "cmd", 6.0),
    ];
    let out = crate::app::exec::without_cmd_topic(entries);
    assert_eq!(out.len(), 2);
    assert!(out.iter().all(|e| e.topic != "cmd"));
    assert_eq!(out[0].path, "/home/u/Downloads");
    assert_eq!(out[1].path, "/home/u/notes.md");
}

#[test]
fn m458d_tutor_list_shows_progress_on_left() {
    // M45-8d：模块列表左侧显示学习进度百分比（纯函数 + 渲染同源）。
    assert_eq!(tutor_progress_label(10, 3), " 30%");
    assert_eq!(tutor_progress_label(0, 0), " --%");
    assert_eq!(tutor_progress_label(2, 5), "100%", "钳制不超过 100%");

    let module = crate::tutor::module_by_id("core_nav").unwrap();
    let mut progress = crate::tutor::TutorProgress::new();
    progress.insert(
        "core_nav".to_owned(),
        crate::tutor::ModuleProgress {
            mastered: module.items.iter().take(1).map(|i| i.id.clone()).collect(),
            ..Default::default()
        },
    );
    let mut state =
        AppState::new(Tab::from_physical(std::path::Path::new("."), Config::default()).unwrap());
    state.tutor_progress = progress;
    state.tutor = None;
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(90, 20)).unwrap();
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
    let buf = terminal.backend().buffer().clone();
    let mut text = String::new();
    for y in 1..18u16 {
        for x in 0..88u16 {
            text.push_str(buf[(x, y)].symbol());
        }
    }
    assert!(text.contains('%'), "列表应显示进度百分比: {text}");
    assert!(text.contains("core_nav"), "模块仍在列表: {text}");
}

#[test]
fn m458c_tutor_panel_does_not_hide_bottom_entry() {
    // M45-8c：Tutor 面板遮住 pane 底部——列表渲染区与视口高度都须扣除面板，
    // G 跳末尾条目时高亮行落在面板之上。
    assert_eq!(tutor_panel_height(24), 8);
    assert_eq!(tutor_panel_height(40), 10);
    let tmp = TempDir::new().unwrap();
    for i in 0..20 {
        fs::write(tmp.path().join(format!("f{i:02}.txt")), "").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // M124：本测试不关注属性列，关闭以避免日期列影响断言。
    state.config.ui.attrs_column = false;
    let module = crate::tutor::module_by_id("core_nav").unwrap();
    state.tutor = Some(crate::tutor::TutorSession {
        module: module.clone(),
        idx: 0,
        marks: Vec::new(),
        done: false,
        review: false,
    });
    state.active_tab_mut().cursor_bottom();
    let panel_h = tutor_panel_height(24) as usize;
    let area = ratatui::layout::Rect::new(0, 0, 80, 24);
    let [_, left, _, _] = pane_layout(area, state.config.ui.layout(), false);
    let list_h = left_list_area(state.config.ui.pane_borders, left).height as usize;
    state
        .active_tab_mut()
        .sync_viewport_scroll(list_h.saturating_sub(panel_h));

    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    // 面板顶行（panel_y）以上不应有被遮住的列表高亮末尾项；末尾项名出现在面板上方。
    let panel_y = (24 - panel_h - 1) as u16;
    let mut above = String::new();
    for y in 1..panel_y {
        for x in 0..40u16 {
            above.push_str(buf[(x, y)].symbol());
        }
    }
    assert!(
        above.contains("f19.txt"),
        "末尾条目应在面板上方可见: {above}"
    );
}

#[test]
fn m455c_command_name_tab_completion() {
    // M45-5c：`:` 首词 Tab 补全命令名（路径场景仍由 command_name_position
    // 分流到文件补全，纯函数已覆盖分流判定）。
    use crate::app::exec::{COMMAND_NAMES, command_name_position};
    assert!(command_name_position("ar"));
    assert!(!command_name_position("cd /tmp"));
    assert!(!command_name_position(""));

    let names: Vec<String> = COMMAND_NAMES.iter().map(|n| (*n).to_owned()).collect();
    let mut input = "ar".to_owned();
    let mut comp = None;
    let n = tab_complete(&mut input, &mut comp, &names);
    assert_eq!(n, 1, "仅 archive 命中: {n}");
    assert_eq!(input, "archive", "Tab 补全为命令名");

    // 短前缀可补全多个候选（如 "ta" → tabclose/tabmove/tabname/tabnew/tag）。
    let mut input2 = "tab".to_owned();
    let mut comp2 = None;
    let n2 = tab_complete(&mut input2, &mut comp2, &names);
    assert!(n2 >= 4, "tab* 候选: {n2}");
    assert!(input2.starts_with("tab"), "补全仍在命令名空间");
}

#[test]
fn m455b_jump_click_index_geometry() {
    // M45-5b：选择器列表段点击 → 可见项下标；框外/标题/提示行返回 None。
    let area = ratatui::layout::Rect::new(0, 0, 80, 24);
    let list = crate::app::render::jump_areas(area)[1];
    // 列表首行、第二行命中。
    assert_eq!(
        crate::app::render::jump_click_index(area, list.x + 1, list.y),
        Some(0)
    );
    assert_eq!(
        crate::app::render::jump_click_index(area, list.x + 1, list.y + 1),
        Some(1)
    );
    // 输入行（列表上一行）与提示行（列表下方）不命中。
    assert_eq!(
        crate::app::render::jump_click_index(area, list.x + 1, list.y.saturating_sub(1)),
        None
    );
    // 框外不命中。
    assert_eq!(crate::app::render::jump_click_index(area, 0, 0), None);
}

#[test]
fn m42_1_tutor_command_list_session_and_keys() {
    // M42-1：:tutor 分派（无参列模块 / 带参进入 / 未知可读报错）+ 列表按键
    // + 会话 y/n 推进与结算 + 中途退出保留作答。
    let (_tmp, mut state) = make_state(3);
    match exec_command_impl(&mut state, "tutor") {
        Ok(ExecOutcome::EnterTutorList) => {}
        other => panic!("expected EnterTutorList, got {other:?}"),
    }
    match exec_command_impl(&mut state, "tutor core_nav") {
        Ok(ExecOutcome::EnterTutorSession { module_id }) => {
            assert_eq!(module_id, "core_nav");
        }
        other => panic!("expected EnterTutorSession, got {other:?}"),
    }
    let err = exec_command_impl(&mut state, "tutor bogus").expect_err("未知模块应报错");
    assert!(
        err.contains("未知模块") && err.contains("core_nav"),
        "{err}"
    );
    let err = exec_command_impl(&mut state, "tutor a b").expect_err("多余参数应报错");
    assert!(err.contains("用法"), "{err}");

    // 列表按键：j 下移、k 上移、l/Enter 进入、Esc/q 关闭。
    let modules = crate::tutor::builtin_modules();
    assert!(!modules.is_empty());
    let mut cursor = 0usize;
    assert_eq!(
        tutor_list_key(&mut cursor, modules.len(), KeyCode::Char('j')),
        TutorListOutcome::None
    );
    assert_eq!(cursor, 1.min(modules.len() - 1));
    assert_eq!(
        tutor_list_key(&mut cursor, modules.len(), KeyCode::Char('k')),
        TutorListOutcome::None
    );
    assert_eq!(cursor, 0);
    assert_eq!(
        tutor_list_key(&mut cursor, modules.len(), KeyCode::Char('l')),
        TutorListOutcome::Enter(0)
    );
    assert_eq!(
        tutor_list_key(&mut cursor, modules.len(), KeyCode::Esc),
        TutorListOutcome::Close
    );

    // 会话：y 记掌握、n 记未掌握；末项作答后 done；结算态任意键关闭。
    let module = crate::tutor::module_by_id("core_nav").unwrap();
    let total = module.items.len();
    // M43-1：会话推进改为 TutorSession::advance（Ctrl+Y/N 前置拦截的
    // 底层逻辑）；done 后 no-op——结算 Summary 持续显示至 Ctrl+Q。
    let mut session = crate::tutor::TutorSession {
        module: module.clone(),
        idx: 0,
        marks: Vec::new(),
        done: false,
        review: false,
    };
    for i in 0..total {
        session.advance(i % 2 == 0);
    }
    assert!(session.done, "末项作答后进入结算态");
    assert_eq!(session.marks.len(), total);
    assert_eq!(session.mastered_count(), total.div_ceil(2));
    session.advance(true);
    assert_eq!(session.idx, total, "结算态 advance no-op");

    // 中途退出：已作答保留（落盘数据形态）。
    let mut session = crate::tutor::TutorSession {
        module,
        idx: 0,
        marks: Vec::new(),
        done: false,
        review: false,
    };
    session.advance(true);
    assert_eq!(session.marks.len(), 1, "退出前已作答项保留");
    assert!(!session.done);
}

#[test]
fn m42_1_tutor_render_list_and_panel() {
    // M42-1：渲染——列表覆盖层（模块行/键提示）与底部 Panel
    // （prompt/expected/进度/键提示/结算 Summary）；Panel 态主 TUI 背景可见。
    let (_tmp, state) = make_state(3);
    // M100-1：本用例验证宽屏排版，显式关闭窄屏断点（70 列 < 默认 80）。
    let mut state = state;
    state.config.ui.narrow_threshold = 0;
    // 宿主数据目录的真实 tutor_progress.toml 不得影响本用例（AGENTS §7 测试隔离）。
    state.tutor_progress = Default::default();
    let compact = |buf: &ratatui::backend::TestBackend, w: u16, h: u16| {
        (0..h)
            .map(|y| {
                (0..w)
                    .map(|x| buf.buffer()[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<String>()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
    };

    // 列表覆盖层。
    let mode = InputMode::TutorList {
        cursor: 0,
        search: None,
    };
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(70, 14)).unwrap();
    terminal.draw(|f| render(f, &state, &mode, None)).unwrap();
    let all = compact(terminal.backend(), 70, 14);
    assert!(all.contains("向导模式"), "标题: {all}");
    assert!(all.contains("core_nav"), "模块行: {all}");
    assert!(all.contains("Enter/l=进入"), "键提示: {all}");

    // 会话 Panel：prompt/expected/右列键提示；背景标签栏仍可见。
    let module = crate::tutor::module_by_id("core_nav").unwrap();
    let mode = InputMode::Normal;
    state.tutor = Some(crate::tutor::TutorSession {
        module: module.clone(),
        idx: 0,
        marks: Vec::new(),
        done: false,
        review: false,
    });
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(70, 14)).unwrap();
    terminal.draw(|f| render(f, &state, &mode, None)).unwrap();
    let buf = terminal.backend();
    let all = compact(buf, 70, 14);
    assert!(all.contains("核心导航"), "Panel 标题含模块名: {all}");
    let first_prompt = module.items[0].prompt.replace(['`', ' '], "");
    assert!(
        all.replace('`', "").contains(&first_prompt),
        "prompt 行: {all}"
    );
    assert!(all.contains("预期:"), "expected 行: {all}");
    assert!(
        all.contains("掌握进度0/9"),
        "右列仅保留掌握进度（M120-6）: {all}"
    );
    let top_row: String = (0..70).map(|x| buf.buffer()[(x, 0)].symbol()).collect();
    assert!(
        top_row.trim().contains("1:") && top_row.contains(".tmp"),
        "背景标签栏可见（N:dirname）: {top_row}"
    );

    // 结算态 Summary（掌握/未掌握计数，无外部文件）。
    let total = module.items.len();
    let marks: Vec<(String, bool)> = module
        .items
        .iter()
        .enumerate()
        .map(|(i, item)| (item.id.clone(), i % 2 == 0))
        .collect();
    let skipped = marks.iter().filter(|(_, ok)| !*ok).count();
    // M77-3：面板计数读持久化进度；测试需隔离宿主进度文件。
    state.tutor_progress = crate::tutor::TutorProgress::new();
    let mode = InputMode::Normal;
    state.tutor = Some(crate::tutor::TutorSession {
        module,
        idx: total,
        marks,
        done: true,
        review: false,
    });
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(70, 14)).unwrap();
    terminal.draw(|f| render(f, &state, &mode, None)).unwrap();
    let all = compact(terminal.backend(), 70, 14);
    assert!(all.contains("模块完成"), "Summary: {all}");
    assert!(
        all.contains(&format!("未掌握{skipped}")),
        "未掌握计数: {all}"
    );
}

#[test]
fn m42_2_tutor_progress_persist_review_and_reset() {
    // M42-2：进度持久化（roundtrip/损坏静默降级）、错题本互斥迁移、
    // 复习排序（skipped 优先）、reset 清空、exec 分派。
    let tmp = tempfile::TempDir::new().unwrap();
    let path = tmp.path().join("tutor_progress.toml");

    // 空进度 + 复习排序：无 skipped → None。
    let module = crate::tutor::module_by_id("core_nav").unwrap();
    let progress = crate::tutor::load_progress_from(&path);
    assert!(progress.is_empty(), "缺失文件 → 全新进度");
    assert!(crate::tutor::review_order(&progress, "core_nav", &module.items).is_none());

    // 会话合并：半数掌握 → skipped 进错题本；roundtrip 一致。
    let marks: Vec<(String, bool)> = module
        .items
        .iter()
        .enumerate()
        .map(|(i, item)| (item.id.clone(), i % 2 == 0))
        .collect();
    let progress = crate::tutor::merge_session(progress, "core_nav", &marks);
    crate::tutor::save_progress_to(&path, &progress).unwrap();
    let loaded = crate::tutor::load_progress_from(&path);
    assert_eq!(loaded, progress, "roundtrip 一致");
    let entry = &loaded["core_nav"];
    let skipped_n = module.items.len() - module.items.len().div_ceil(2);
    assert_eq!(entry.mastered.len(), module.items.len().div_ceil(2));
    assert_eq!(entry.skipped.len(), skipped_n);
    assert!(entry.last_accessed.is_some());

    // 复习排序：skipped 排前、unseen 居中、mastered 垫底。
    let ordered = crate::tutor::review_order(&loaded, "core_nav", &module.items).unwrap();
    assert_eq!(ordered.len(), module.items.len());
    let mastered = &entry.mastered;
    let first_skipped_pos = ordered
        .iter()
        .position(|it| entry.skipped.iter().any(|s| s == &it.id))
        .unwrap();
    let last_skipped_pos = ordered
        .iter()
        .rposition(|it| entry.skipped.iter().any(|s| s == &it.id))
        .unwrap();
    let first_mastered_pos = ordered
        .iter()
        .position(|it| mastered.iter().any(|m| m == &it.id))
        .unwrap();
    assert!(first_skipped_pos <= last_skipped_pos, "skipped 段有序");
    assert!(
        last_skipped_pos < first_mastered_pos,
        "skipped 段在 mastered 段之前"
    );

    // 互斥迁移：重答 skipped 项为 y → 挪入 mastered；重答 mastered 为 n → 挪回。
    let flip = vec![
        (entry.skipped[0].clone(), true),
        (entry.mastered[0].clone(), false),
    ];
    let progress = crate::tutor::merge_session(loaded, "core_nav", &flip);
    let entry = &progress["core_nav"];
    assert!(
        !entry.skipped.contains(&flip[0].0) && entry.mastered.contains(&flip[0].0),
        "skipped→mastered 迁移"
    );
    assert!(
        !entry.mastered.contains(&flip[1].0) && entry.skipped.contains(&flip[1].0),
        "mastered→skipped 迁移"
    );

    // 损坏文件 → 静默降级为全新进度。
    std::fs::write(&path, "not [ valid toml {{{{").unwrap();
    assert!(
        crate::tutor::load_progress_from(&path).is_empty(),
        "损坏静默降级"
    );

    // reset：移除模块进度。
    let progress = crate::tutor::merge_session(
        crate::tutor::TutorProgress::new(),
        "core_nav",
        &[(module.items[0].id.clone(), false)],
    );
    let after = crate::tutor::reset_module(progress, "core_nav");
    assert!(!after.contains_key("core_nav"), "reset 清空");

    // exec 分派：reset 未知模块报错（已知模块的成功路径不 exec 测——
    // 会写真实 HOME 数据目录，m38_4 先例：核心链路走路径注入单测）。
    let (_tmp, mut state) = make_state(2);
    let err = exec_command_impl(&mut state, "tutor reset bogus").expect_err("未知模块应报错");
    assert!(err.contains("未知模块"), "{err}");
}

#[test]
fn m43_1_tutor_passthrough_and_hotkeys() {
    // M43-1：透明放行——会话激活时练习键照常进 Normal 处理器（j 移动）；
    // Ctrl+Y/N 前置拦截标记推进；无会话/无 Ctrl → None（正常键处理）；
    // done 后 advance no-op；Ctrl+Q → Exit。
    let (_tmp, mut state) = make_state(3);
    let mut input = InputState::default();
    let module = crate::tutor::module_by_id("core_nav").unwrap();
    state.tutor = Some(crate::tutor::TutorSession {
        module: module.clone(),
        idx: 0,
        marks: Vec::new(),
        done: false,
        review: false,
    });

    // 放行：j 在会话激活下照常移动光标（练习不被拦截）。
    let before = state.active_tab().cursor;
    let _ = press(
        &mut state,
        &mut input,
        KeyCode::Char('j'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().cursor, before + 1, "练习键放行");
    assert_eq!(state.tutor.as_ref().unwrap().marks.len(), 0, "练习不标记");

    // Ctrl+Y：前置拦截标记掌握并推进。
    assert_eq!(
        tutor_hotkey(
            &mut state,
            &KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL)
        ),
        TutorHotkey::Marked
    );
    let session = state.tutor.as_ref().unwrap();
    assert_eq!(session.marks.len(), 1);
    assert!(session.marks[0].1);
    assert_eq!(session.idx, 1);

    // Ctrl+N：标记未掌握。
    assert_eq!(
        tutor_hotkey(
            &mut state,
            &KeyEvent::new(KeyCode::Char('n'), KeyModifiers::CONTROL)
        ),
        TutorHotkey::Marked
    );
    let session = state.tutor.as_ref().unwrap();
    assert_eq!(session.marks.len(), 2);
    assert!(!session.marks[1].1);

    // 裸 y（无 Ctrl）→ None（放行——Normal 处理器收到）。
    assert_eq!(
        tutor_hotkey(
            &mut state,
            &KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE)
        ),
        TutorHotkey::None
    );

    // 无会话 → Ctrl 组合也 None（正常键处理）。
    state.tutor = None;
    assert_eq!(
        tutor_hotkey(
            &mut state,
            &KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL)
        ),
        TutorHotkey::None
    );

    // 恢复会话：作答至末项 → done；done 后 advance no-op；Ctrl+Q → Exit。
    state.tutor = Some(crate::tutor::TutorSession {
        module,
        idx: 0,
        marks: Vec::new(),
        done: false,
        review: false,
    });
    let total = {
        let s = state.tutor.as_ref().unwrap();
        s.module.items.len()
    };
    for _ in 0..total {
        assert_eq!(
            tutor_hotkey(
                &mut state,
                &KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL)
            ),
            TutorHotkey::Marked
        );
    }
    let done_idx = state.tutor.as_ref().unwrap().idx;
    assert_eq!(done_idx, total, "末项作答后进入结算态");
    state.tutor.as_mut().unwrap().advance(true); // done 后 no-op。
    assert_eq!(
        state.tutor.as_ref().unwrap().idx,
        total,
        "done 后 advance no-op"
    );
    assert_eq!(
        tutor_hotkey(
            &mut state,
            &KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL)
        ),
        TutorHotkey::Exit,
        "Ctrl+Q 退出"
    );
}

#[test]
fn m43_1_tutor_list_scroll_render() {
    // M43-1：模块列表 List 组件渲染——选中项高亮符号（超屏滚动由
    // ratatui ListState 视口跟随固化；当前 3 模块单屏内验证渲染形态）。
    let (_tmp, state) = make_state(2);
    let mode = InputMode::TutorList {
        // M64-3：tutor_meta 置顶，search_frecency 现在是第 4 项。
        cursor: 3,
        search: None,
    };
    // M56-3：向导改为 80% 对话框——用较大终端保证 14 模块仍可同屏断言。
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 30)).unwrap();
    terminal.draw(|f| render(f, &state, &mode, None)).unwrap();
    let all: String = (0..30)
        .map(|y| {
            (0..80)
                .map(|x| terminal.backend().buffer()[(x, y)].symbol())
                .collect::<String>()
        })
        .collect();
    let compact: String = all.chars().filter(|c| !c.is_whitespace()).collect();
    // M45-8d：高亮符号 ▶ 在进度标签（如 " 0%"）之前——定位模块名再回看前缀。
    let pos = compact.find("search_frecency").expect("末模块应在列表");
    let char_pos = compact[..pos].chars().count();
    let prefix: String = compact
        .chars()
        .skip(char_pos.saturating_sub(8))
        .take(8)
        .collect();
    assert!(prefix.contains('▶'), "末模块选中高亮: {all}");
    assert!(compact.contains("tutor_meta"), "首模块应为向导用法: {all}");
    assert!(compact.contains("core_nav"), "核心模块仍在列表: {all}");
    assert!(
        compact.contains("Enter/l=进入"),
        "键提示（边框底行）: {all}"
    );
}

#[test]
fn fix5_tutor_list_overlay_is_opaque() {
    // FIX-5-1：模块列表全屏覆盖层先 Clear——下层目录列表文字不得透出。
    let (_tmp, state) = make_state(3);
    let mode = InputMode::TutorList {
        cursor: 0,
        search: None,
    };
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(60, 8)).unwrap();
    terminal.draw(|f| render(f, &state, &mode, None)).unwrap();
    let all: String = (0..8)
        .map(|y| {
            (0..60)
                .map(|x| terminal.backend().buffer()[(x, y)].symbol())
                .collect::<String>()
        })
        .collect();
    assert!(!all.contains("f00"), "下层目录项透出到列表覆盖层: {all}");
    assert!(all.contains("core_nav"), "模块列表仍渲染: {all}");
}

#[test]
fn fix5_tutor_panel_is_opaque_but_background_visible() {
    // FIX-5-2：面板区域清除下层文字，面板之外主 TUI（标签栏）仍可见。
    let (_tmp, state) = make_state(3);
    let dump = |t: &ratatui::Terminal<ratatui::backend::TestBackend>, y0: u16, y1: u16| -> String {
        (y0..y1)
            .map(|y| {
                (0..60)
                    .map(|x| t.backend().buffer()[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect()
    };
    // 基线：无 tutor 时目录项位于面板将覆盖的行区间（小终端面板覆盖主区）。
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(60, 8)).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    assert!(dump(&terminal, 1, 7).contains("f00"), "基线目录项应可见");
    let base_row3 = dump(&terminal, 3, 4);

    // 会话态：面板区域不再透出目录项；tab 栏（第 0 行）仍可见。
    let module = crate::tutor::module_by_id("core_nav").unwrap();
    let mut state = state;
    state.tutor = Some(crate::tutor::TutorSession {
        module: module.clone(),
        idx: 0,
        marks: Vec::new(),
        done: false,
        review: false,
    });
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    // 面板内原本显示目录项的空白行（baseline row3 含 f00/f01）必须被 Clear
    // 清空——这是真正的"不透出"断言。注意：CJK 在 TestBackend 按"字+空格"
    // 占双宽，其续格会残留基线 symbol（ratatui/TestBackend 伪影，非真实
    // 渲染缺陷），故只在无 CJK 的空白行断言，不检查含 CJK 行的字符连续性。
    assert!(base_row3.contains("f00"), "基线 row3 应含目录项");
    let panel_row3 = dump(&terminal, 3, 4);
    assert!(
        !panel_row3.contains("f00") && !panel_row3.contains("f01"),
        "面板空白行透出目录项: {panel_row3}"
    );
    assert!(
        dump(&terminal, 1, 2).contains("Core Navigation"),
        "Panel 标题应渲染"
    );
    assert!(
        dump(&terminal, 0, 1).contains(".tmp"),
        "面板外标签栏仍可见（透明放行上下文保留）"
    );
}
#[test]
fn m864_tutor_progress_has_divider_and_no_bar() {
    assert_eq!(tutor_rank_color("真仙"), Color::LightMagenta);
    assert_ne!(tutor_rank_color("入门"), tutor_rank_color("真仙"));
    let mut state =
        AppState::new(Tab::from_physical(std::path::Path::new("."), Config::default()).unwrap());
    state.tutor = None;
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(90, 20)).unwrap();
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
    let buf = terminal.backend().buffer().clone();
    let mut text = String::new();
    for y in 0..20u16 {
        for x in 0..90u16 {
            text.push_str(buf[(x, y)].symbol());
        }
    }
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    // TUTOR-ANIM：标题改成 shimmer 版境界名 + 统计，不再有 "学习进度"；
    // 但 "向导模式" 弹窗标题和境界名（progress 空时为"入门"）仍可作为锚点。
    assert!(compact.contains("向导模式"), "弹窗标题仍在: {compact}");
    assert!(compact.contains("入门"), "境界标题仍在: {compact}");
    assert!(text.contains('─'), "顶部有分割线");
    // TUTOR-ANIM：呼吸进度条 █ 是动画核心组件（取代旧进度条），断言不再排除。
}

#[test]
fn m953_tutor_command_coverage_at_least_90_percent() {
    let infos = crate::app::exec::command_infos();
    let mut text = String::new();
    for module in crate::tutor::builtin_modules() {
        for item in module.items {
            text.push_str(&item.prompt);
            text.push_str(&item.expected);
            text.push_str(&item.id);
        }
    }
    let covered = infos
        .iter()
        .filter(|(name, _)| text.contains(&format!(":{name}")))
        .count();
    let missing: Vec<&str> = infos
        .iter()
        .filter(|(n, _)| !text.contains(&format!(":{n}")))
        .map(|(n, _)| n.as_str())
        .collect();
    println!(
        "tutor coverage {covered}/{} missing={missing:?}",
        infos.len()
    );
    assert!(
        covered * 100 >= infos.len() * 90,
        "{covered}/{}",
        infos.len()
    );
}

#[test]
fn m1001_tutor_dialog_full_width_on_narrow() {
    let area = ratatui::layout::Rect::new(0, 0, 60, 20);
    let narrow = tutor_dialog_rect_for(area, true);
    assert_eq!((narrow.x, narrow.width, narrow.height), (0, 60, 16));
    // TUTOR-BADGE：11 个 CJK 徽章一行约 66 显示列，宽屏也用全宽对话框，
    // 否则 80 列终端内区只有 62 列会被迫换行（高度仍 80%）。
    let wide = tutor_dialog_rect_for(area, false);
    assert_eq!((wide.x, wide.width, wide.height), (0, 60, 16));
    let full = ratatui::layout::Rect::new(0, 0, 80, 24);
    assert_eq!(
        (
            tutor_dialog_rect_for(full, false).x,
            tutor_dialog_rect_for(full, false).width
        ),
        (0, 80)
    );
}

#[test]
fn m1001_tutor_list_narrow_drops_description_and_short_hint() {
    let tmp = TempDir::new().unwrap();
    let state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(60, 20)).unwrap();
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
    let buf = terminal.backend().buffer().clone();
    let mut text = String::new();
    for y in 0..20u16 {
        for x in 0..60u16 {
            text.push_str(buf[(x, y)].symbol());
        }
    }
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(compact.contains("tutor_meta"), "模块 id 应保留: {compact}");
    assert!(!text.contains("本模式的按键"), "窄屏应省略描述: {text}");
    assert!(compact.contains("j/kEnter/q"), "窄屏短提示: {compact}");
}

#[test]
fn m1001_tutor_session_narrow_single_column() {
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // 宿主 ~/.config 下的真实学习进度不得影响测试（AGENTS §7）。
    state.tutor_progress = Default::default();
    let base = crate::tutor::module_by_id("core_nav").unwrap();
    state.tutor = Some(crate::tutor::TutorSession {
        module: crate::tutor::TutorModule {
            items: base.items.iter().take(1).cloned().collect(),
            ..base.clone()
        },
        idx: 0,
        marks: Vec::new(),
        done: false,
        review: false,
    });
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(60, 20)).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut text = String::new();
    for y in 0..20u16 {
        for x in 0..60u16 {
            text.push_str(buf[(x, y)].symbol());
        }
    }
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(compact.contains("预期:"), "窄屏仍显示预期: {compact}");
    // TUTOR-BADGE-4：窄屏无右列，三行提示并入单列内容，仍可读且不重叠。
    assert!(
        compact.contains("[Ctrl+Y]掌握"),
        "窄屏保留 Ctrl+Y 提示: {compact}"
    );
    assert!(
        compact.contains("[Ctrl+N]未掌握"),
        "窄屏保留 Ctrl+N 提示: {compact}"
    );
    assert!(
        compact.contains("[Ctrl+Q]退出"),
        "窄屏保留 Ctrl+Q 提示: {compact}"
    );
    assert!(compact.contains("预期:"), "提示未挤压学习内容: {compact}");
}

/// M126-2：帧快照必须取自 `CompletedFrame::buffer`；若取 draw 之后的
/// `current_buffer_mut()`，拿到的是被 swap_buffers 重置的空缓冲区。
#[test]
fn m126_2_draw_snapshot_keeps_rendered_frame() {
    let (_tmp, mut state) = make_state(2);
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 20)).unwrap();
    draw_and_snapshot(
        &mut terminal,
        &mut state,
        &InputMode::Normal,
        None,
        &mut false,
        false,
    )
    .unwrap();
    let buf = state.screen_buf.as_ref().expect("应有帧快照");
    assert_eq!(buf.area, ratatui::layout::Rect::new(0, 0, 80, 20));
    let text: String = buf.content.iter().map(|c| c.symbol()).collect();
    assert!(
        text.chars().any(|c| !c.is_whitespace()),
        "快照应含渲染文本（空缓冲区即旧缺陷）"
    );
    let sel = crate::app::selection::TextSelection {
        start: (0, 0),
        end: (79, 19),
        clip: Some(buf.area),
    };
    assert!(!crate::app::selection::extract_text(buf, sel).is_empty());
}

/// M126-2：帮助页拖选释放后应复制所见文本——成功时清空状态栏消息；
/// 空缓冲区旧缺陷会落到「无可复制内容」。
#[test]
fn m126_2_help_drag_copies_visible_text() {
    let (_tmp, mut state) = make_state(2);
    let mode = InputMode::HelpView {
        scroll: 0,
        search: None,
        current: None,
        g_pending: false,
    };
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 20)).unwrap();
    draw_and_snapshot(&mut terminal, &mut state, &mode, None, &mut false, false).unwrap();
    let area = ratatui::layout::Rect::new(0, 0, 80, 20);
    let mut msg: Option<String> = None;
    let ev = |kind: MouseEventKind, column: u16, row: u16| MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    };
    // HELP-UX-1：帮助正文自第 0 行起（无边框、无边框标题），拖选首行可见文本。
    handle_mouse(
        &mut state,
        &mode,
        &ev(MouseEventKind::Down(MouseButton::Left), 2, 0),
        &mut msg,
        area,
    );
    handle_mouse(
        &mut state,
        &mode,
        &ev(MouseEventKind::Drag(MouseButton::Left), 20, 3),
        &mut msg,
        area,
    );
    handle_mouse(
        &mut state,
        &mode,
        &ev(MouseEventKind::Up(MouseButton::Left), 20, 3),
        &mut msg,
        area,
    );
    assert!(state.text_selection.is_none(), "释放后清除选区");
    assert!(msg.is_none(), "帮助页拖选应复制所见文本，实际提示: {msg:?}");
}

/// M126-2：tutor 会话里拖选底部面板应复制所见提示文本；
/// 面板之外的列表行仍是语义复制（不绘制文本选区）。
#[test]
fn m126_2_tutor_panel_drag_copies_prompt_text() {
    let base = crate::tutor::module_by_id("core_nav").unwrap();
    let (_tmp, mut state) = make_state(2);
    state.tutor = Some(crate::tutor::TutorSession {
        module: base,
        idx: 0,
        marks: Vec::new(),
        done: false,
        review: false,
    });
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
    draw_and_snapshot(
        &mut terminal,
        &mut state,
        &InputMode::Normal,
        None,
        &mut false,
        false,
    )
    .unwrap();
    let area = ratatui::layout::Rect::new(0, 0, 80, 24);
    // 面板高度 6、其下保留 1 行状态栏 → 面板起始行 17。
    let panel_row = 18;
    let mut msg: Option<String> = None;
    let ev = |kind: MouseEventKind, column: u16, row: u16| MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    };
    handle_mouse(
        &mut state,
        &InputMode::Normal,
        &ev(MouseEventKind::Down(MouseButton::Left), 2, panel_row),
        &mut msg,
        area,
    );
    handle_mouse(
        &mut state,
        &InputMode::Normal,
        &ev(MouseEventKind::Drag(MouseButton::Left), 30, panel_row + 1),
        &mut msg,
        area,
    );
    handle_mouse(
        &mut state,
        &InputMode::Normal,
        &ev(MouseEventKind::Up(MouseButton::Left), 30, panel_row + 1),
        &mut msg,
        area,
    );
    assert!(state.text_selection.is_none(), "释放后清除选区");
    assert!(msg.is_none(), "tutor 面板拖选应复制文本，实际: {msg:?}");
}

/// M126-2b：预览拖选复制不含外框表格线与行号 gutter。
/// `render_view_path` 几何 = 标题 1 行 + `Block::bordered`；选区裁剪到内容
/// 内区（`preview_text_area`），行首 DIM 样式的 `   N │ ` gutter 不入复制文本。
#[test]
fn m126_2b_preview_copy_excludes_border_and_gutter() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("demo.toml");
    fs::write(&path, "# line one\n# line two\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().view_mode = true;
    // 焦点左栏 → Dual+view 下预览在右栏。
    state.active_tab_mut().focus = crate::tab::Focus::Left;
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(40, 12)).unwrap();
    let area = ratatui::layout::Rect::new(0, 0, 40, 12);
    // Dual + view + 焦点左栏 → 预览在右栏。
    let [_, _left, right, _] =
        crate::app::render::pane_layout(area, crate::config::LayoutMode::Dual, true);
    let completed = terminal
        .draw(|f| crate::app::preview::render_view_path(f, &state, &path, right, None))
        .unwrap();
    state.screen_buf = Some(completed.buffer.clone());
    let mode = InputMode::Normal;
    let mut msg: Option<String> = None;
    let ev = |kind: MouseEventKind, column: u16, row: u16| MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    };
    let sx = right.x + 1; // 内容起始列（含 gutter 与正文）
    handle_mouse(
        &mut state,
        &mode,
        &ev(MouseEventKind::Down(MouseButton::Left), sx, right.y + 3),
        &mut msg,
        area,
    );
    handle_mouse(
        &mut state,
        &mode,
        &ev(MouseEventKind::Drag(MouseButton::Left), sx + 8, right.y + 4),
        &mut msg,
        area,
    );
    handle_mouse(
        &mut state,
        &mode,
        &ev(MouseEventKind::Up(MouseButton::Left), sx + 8, right.y + 4),
        &mut msg,
        area,
    );
    assert!(msg.is_none(), "预览拖选应成功复制，实际: {msg:?}");
    // 同一 clip 抽取验证内容：不含边框竖线，也不含行号 gutter 前缀。
    let buf = state.screen_buf.as_ref().unwrap();
    let clip = crate::app::keys::preview_text_area(right);
    let sel = crate::app::selection::TextSelection {
        start: (clip.x, clip.y),
        end: (clip.x + clip.width - 1, clip.y + 1),
        clip: Some(clip),
    };
    let text = crate::app::selection::extract_text(buf, sel);
    assert!(
        !text.contains('│'),
        "复制内容不应含外框/gutter 竖线: {text:?}"
    );
    assert!(text.contains("# line"), "应含预览正文: {text:?}");
}

/// M126-2b / HELP-UX-1/5：帮助覆盖层选区裁剪到正文区（状态栏上方全屏）——
/// 全选复制包含首行正文、不含四周边框线，也不含底部状态栏 `HELP`。
#[test]
fn m126_2b_help_clip_excludes_border() {
    let (_tmp, mut state) = make_state(2);
    let mode = InputMode::HelpView {
        scroll: 0,
        search: None,
        current: None,
        g_pending: false,
    };
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(40, 12)).unwrap();
    draw_and_snapshot(&mut terminal, &mut state, &mode, None, &mut false, false).unwrap();
    let area = ratatui::layout::Rect::new(0, 0, 40, 12);
    let clip = crate::app::render::help_body_area(area);
    assert_eq!(
        clip,
        ratatui::layout::Rect::new(0, 0, 40, 11),
        "选区裁剪=状态栏上方全屏（无边框）"
    );
    let buf = state.screen_buf.as_ref().unwrap();
    let sel = crate::app::selection::TextSelection {
        start: (0, 0),
        end: (39, 11),
        clip: Some(clip),
    };
    let text = crate::app::selection::extract_text(buf, sel);
    assert!(text.contains("rvifm"), "应含首行正文: {text:?}");
    assert!(
        !text.contains('│') && !text.contains('─'),
        "帮助全选复制不应含边框线: {text:?}"
    );
    assert!(!text.contains("HELP"), "选区裁剪应排除底部状态栏: {text:?}");
}
