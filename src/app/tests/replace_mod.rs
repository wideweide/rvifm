use super::*;
use crate::app::keys::LiveFindOutcome;
use crate::app::replace::{PlanOutcome, ReplaceContext, plan_replace, settle_after_command};

/// 三个含 foo 的文件 + 一个目录（目录内也有 foo，用于验证不递归）。
fn state_with_files() -> (TempDir, AppState) {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "foo one\n").unwrap();
    fs::write(tmp.path().join("b.txt"), "foo two\n").unwrap();
    fs::write(tmp.path().join("c.log"), "foo three\n").unwrap();
    fs::create_dir(tmp.path().join("sub")).unwrap();
    fs::write(tmp.path().join("sub").join("inner.txt"), "foo inner\n").unwrap();
    let state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    (tmp, state)
}

fn planned(state: &AppState, pattern: &str, replacement: &str) -> crate::replace::ReplaceSession {
    match plan_replace(state, pattern, replacement).unwrap() {
        PlanOutcome::Planned(plan) => plan.session,
        PlanOutcome::NoTargets(msg) => panic!("应进入计划: {msg}"),
    }
}

fn done_msg(outcome: ExecOutcome) -> String {
    match outcome {
        ExecOutcome::Done { msg } => msg.unwrap_or_default(),
        other => panic!("expected Done, got {other:?}"),
    }
}

fn char_key(c: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE)
}

/// 在焦点 pane 上按文件名摆出 `v` 选区（锚点 lo、光标 hi）。
fn select_range(state: &mut AppState, lo: &str, hi: &str) {
    let tab = state.active_tab_mut();
    let index = |name: &str| {
        tab.focused_entries()
            .iter()
            .position(|i| i.name == name)
            .unwrap_or_else(|| panic!("列表里没有 {name}"))
    };
    let (lo, hi) = (index(lo), index(hi));
    tab.visual = Some(lo);
    tab.cursor = hi;
}

#[test]
fn replace2_filtered_list_targets() {
    // 在 `=` 过滤列表执行 :replace /foo/bar/ → 只对过滤出的文件执行替换。
    let (tmp, mut state) = state_with_files();
    let cfg = state.config.clone();
    state.active_tab_mut().apply_filter("*.txt", cfg);

    // 命令路径：解析 → 收集 → 计划。
    let msg = done_msg(exec_command_impl(&mut state, "replace /foo/bar/").unwrap());
    assert!(msg.contains("2 处匹配"), "{msg}");

    // 计划路径：目标 = 过滤出的 a.txt / b.txt，执行后只有它们被改。
    let context = plan_replace(&state, "foo", "bar").unwrap();
    let mut session = match context {
        PlanOutcome::Planned(plan) => {
            assert_eq!(plan.context, ReplaceContext::Pane);
            plan.session
        }
        other => panic!("unexpected: {other:?}"),
    };
    assert_eq!(session.files.len(), 2, "过滤外的 c.log / sub 不进目标");
    session.apply_rest();
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        "bar one\n"
    );
    assert_eq!(
        fs::read_to_string(tmp.path().join("b.txt")).unwrap(),
        "bar two\n"
    );
    assert_eq!(
        fs::read_to_string(tmp.path().join("c.log")).unwrap(),
        "foo three\n",
        "过滤外的文件不动"
    );
}

#[test]
fn replace2_visual_selection_targets() {
    // v 多选（a.txt..b.txt）后执行 → 只对选中文件执行。
    let (tmp, mut state) = state_with_files();
    select_range(&mut state, "a.txt", "b.txt");
    let msg = done_msg(exec_command_impl(&mut state, "replace /foo/bar/").unwrap());
    assert!(msg.contains("2 处匹配"), "{msg}");
    let mut session = planned(&state, "foo", "bar");
    assert_eq!(session.files.len(), 2);
    session.apply_rest();
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        "bar one\n"
    );
    assert_eq!(
        fs::read_to_string(tmp.path().join("c.log")).unwrap(),
        "foo three\n"
    );
}

#[test]
fn replace2_tags_take_precedence() {
    // t 标记优先于 v 选区：标记 c.log、选区 a..b → 目标只有 c.log。
    let (tmp, mut state) = state_with_files();
    select_range(&mut state, "a.txt", "b.txt");
    state.active_tab_mut().tags.insert("c.log".to_owned());
    let mut session = planned(&state, "foo", "bar");
    assert_eq!(session.files.len(), 1);
    assert_eq!(
        session.files[0].path.file_name().unwrap().to_string_lossy(),
        "c.log"
    );
    session.apply_rest();
    assert_eq!(
        fs::read_to_string(tmp.path().join("c.log")).unwrap(),
        "bar three\n"
    );
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        "foo one\n"
    );
}

#[test]
fn replace2_plain_listing_refused() {
    // 普通目录列表（未过滤、未多选、未标记）：提示且不修改任何文件。
    let (tmp, mut state) = state_with_files();
    for line in ["replace /foo/bar/", "replace"] {
        let err = exec_command_impl(&mut state, line).unwrap_err();
        assert_eq!(err, "请先用 = 过滤或 v/t 选择文件", "{line}");
    }
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        "foo one\n"
    );
    // 无目标提示在计划之前：直接收集即报错。
    let err = plan_replace(&state, "foo", "bar").unwrap_err();
    assert_eq!(err, "请先用 = 过滤或 v/t 选择文件");
}

#[test]
fn replace2_skips_dirs_binary_symlink() {
    // 目标列表含目录 / 二进制 / 符号链接：跳过、不递归，并计入跳过数量。
    let (tmp, mut state) = state_with_files();
    fs::write(tmp.path().join("bin.dat"), [1u8, 0, 2, 3]).unwrap();
    #[cfg(unix)]
    let skipped_symlink = 1;
    #[cfg(not(unix))]
    let skipped_symlink = 0;
    #[cfg(unix)]
    std::os::unix::fs::symlink(tmp.path().join("a.txt"), tmp.path().join("link.txt")).unwrap();
    let cfg = state.config.clone();
    state.active_tab_mut().apply_filter("*", cfg);

    let session = planned(&state, "foo", "bar");
    assert_eq!(session.files.len(), 3, "a.txt / b.txt / c.log 三个文本文件");
    assert_eq!(session.skipped.dirs, 1, "目录被跳过");
    assert_eq!(session.skipped.binary, 1, "二进制被跳过");
    assert_eq!(session.skipped.symlinks, skipped_symlink);
    let mut session = session;
    session.apply_rest();
    assert_eq!(
        fs::read_to_string(tmp.path().join("c.log")).unwrap(),
        "bar three\n"
    );
    assert_eq!(
        fs::read(tmp.path().join("bin.dat")).unwrap(),
        vec![1u8, 0, 2, 3]
    );
    // 目录内文件不被动（不递归）。
    assert_eq!(
        fs::read_to_string(tmp.path().join("sub").join("inner.txt")).unwrap(),
        "foo inner\n"
    );
}

#[test]
fn replace2_no_targets_message() {
    // 过滤结果只有目录 / 二进制：无可替换文件 + 跳过汇总。
    let tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join("only-dir")).unwrap();
    fs::write(tmp.path().join("bin.dat"), [0u8, 1, 2]).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let cfg = state.config.clone();
    state.active_tab_mut().apply_filter("*", cfg);
    let msg = done_msg(exec_command_impl(&mut state, "replace /x/y/").unwrap());
    assert_eq!(msg, "无可替换文件；跳过条目 2（目录 1、二进制 1）");

    // 无参数形式同样先做条目级校验：过滤结果只有目录时立即提示。
    let cfg = state.config.clone();
    state.active_tab_mut().apply_filter("only*", cfg);
    let msg = done_msg(exec_command_impl(&mut state, "replace").unwrap());
    assert_eq!(msg, "无可替换文件；跳过条目 1（目录 1）");

    // 有目标文件但没有匹配。
    let (tmp, mut state) = state_with_files();
    let cfg = state.config.clone();
    state.active_tab_mut().apply_filter("*.txt", cfg);
    let msg = done_msg(exec_command_impl(&mut state, "replace /zzz/y/").unwrap());
    assert_eq!(msg, "无可替换文件（2 个文件中没有匹配）", "{msg}");
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        "foo one\n"
    );
}

#[test]
fn replace2_parse_errors_do_not_plan() {
    let (tmp, mut state) = state_with_files();
    let cfg = state.config.clone();
    state.active_tab_mut().apply_filter("*.txt", cfg);
    // 缺分隔符 / 正则非法：可读错误，不修改文件。
    let err = exec_command_impl(&mut state, "replace /foo").unwrap_err();
    assert!(err.contains("用法"), "{err}");
    let err = exec_command_impl(&mut state, "replace /([/x/").unwrap_err();
    assert!(err.contains("正则无效"), "{err}");
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        "foo one\n"
    );
}

#[test]
fn replace2_grep_targets_line_scoped() {
    // 搜索结果视图（本地 :grep）：条目 = 文件:行，目标按行限定；t 标记即选中这些行。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "foo l1\nfoo l2\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    match exec_command_impl(&mut state, "grep foo").unwrap() {
        ExecOutcome::EnterLiveFind { .. } => {}
        other => panic!("expected EnterLiveFind, got {other:?}"),
    }

    let collected = crate::app::replace::collect_targets(&state).unwrap();
    assert_eq!(collected.context, ReplaceContext::LiveFind);
    assert_eq!(
        collected.targets.len(),
        2,
        "两条 grep 结果 = 两个按行限定的目标"
    );
    assert_eq!(collected.targets[0].line, Some(1));
    assert_eq!(collected.targets[1].line, Some(2));
    assert_eq!(collected.targets[1].entry, Some(1));

    // 未列出的行不被替换：只 grep 命中第 1 行时，第 2 行的 foo 不动。
    fs::write(tmp.path().join("a.txt"), "foo l1\nkeep l2\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    match exec_command_impl(&mut state, "grep foo").unwrap() {
        ExecOutcome::EnterLiveFind { .. } => {}
        other => panic!("expected EnterLiveFind, got {other:?}"),
    }
    let mut session = planned(&state, "foo", "bar");
    assert_eq!(session.total(), 1);
    session.apply_rest();
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        "bar l1\nkeep l2\n"
    );

    // t 标记：只处理被标记的条目。
    fs::write(tmp.path().join("a.txt"), "foo l1\nfoo l2\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    match exec_command_impl(&mut state, "grep foo").unwrap() {
        ExecOutcome::EnterLiveFind { .. } => {}
        other => panic!("expected EnterLiveFind, got {other:?}"),
    }
    state.live_find.as_mut().unwrap().tags.insert(1);
    let mut session = planned(&state, "foo", "bar");
    assert_eq!(session.total(), 1);
    assert_eq!(session.items[0].line, 2);
    session.apply_rest();
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        "foo l1\nbar l2\n"
    );
}

#[test]
fn replace2_frecency_and_find_results_targets() {
    // frecency 面板：目录条目跳过，文件条目为目标。
    let (tmp, _keep) = state_with_files();
    let entry = |path: &Path, topic: &str| crate::frecency::ScoredEntry {
        path: path.to_string_lossy().replace('\\', "/"),
        topic: topic.to_owned(),
        keyword: String::new(),
        score: 0.0,
        grade: crate::frecency::Grade::None,
        last_visit: 0,
    };
    let entries = vec![
        entry(&tmp.path().join("a.txt"), "file"),
        entry(&tmp.path().join("sub"), "dir"),
    ];
    let state = frec_state_with(entries, "");
    let session = planned(&state, "foo", "bar");
    assert_eq!(session.files.len(), 1);
    assert_eq!(session.skipped.dirs, 1);

    // 静态 :find 结果视图：守卫放行 :replace，目标 = 结果文件。
    let (_tmp, mut state) = state_with_files();
    exec_command_impl(&mut state, "find c.log").unwrap();
    assert!(state.active_tab().in_results());
    let collected = crate::app::replace::collect_targets(&state).unwrap();
    assert_eq!(collected.context, ReplaceContext::Results);
    assert_eq!(collected.targets.len(), 1);
    let msg = done_msg(exec_command_impl(&mut state, "replace /foo/bar/").unwrap());
    assert!(msg.contains("1 处匹配"), "{msg}");

    // :compare / :rename 预览视图不支持。
    state.active_tab_mut().results.as_mut().unwrap().kind = crate::search::SearchKind::Compare;
    let err = exec_command_impl(&mut state, "replace /foo/bar/").unwrap_err();
    assert_eq!(err, "当前结果视图不支持 :replace");
}

#[test]
fn replace2_colon_passthrough_in_search_view() {
    // 焦点在结果列表（S2 / S3）：`:` 进入命令模式；命令结束后回到结果列表。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "foo\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    exec_command_impl(&mut state, "grep foo").unwrap();
    let mut msg = None;

    // S2 Normal。
    let outcome = live_find_key(&mut state, &mut msg, char_key(':'), true, false, 12);
    assert_eq!(outcome, LiveFindOutcome::EnterCommand);

    // S3 Visual 同样放行，选区保留。
    state.live_find.as_mut().unwrap().visual = Some(0);
    let outcome = live_find_key(&mut state, &mut msg, char_key(':'), true, false, 12);
    assert_eq!(outcome, LiveFindOutcome::EnterCommand);

    // 回流：目录与标签未变 → 回结果列表 S2，选区仍在。
    crate::app::replace::note_live_find_command_origin(&mut state);
    let mode = settle_after_command(&mut state, InputMode::Normal);
    assert_eq!(
        mode,
        InputMode::LiveFind {
            normal: true,
            focus_viewer: false
        }
    );
    assert_eq!(state.live_find.as_ref().unwrap().visual, Some(0));

    // 非 Normal 模式（命令模式仍在进行）原样返回。
    let command = InputMode::Command {
        input: "rep".to_owned(),
        hist_pos: None,
        draft: String::new(),
        comp: None,
        ranked: Vec::new(),
        cmd_mark_pending: false,
    };
    assert!(
        matches!(
            settle_after_command(&mut state, command),
            InputMode::Command { ref input, .. } if input == "rep"
        ),
        "命令模式进行中原样返回"
    );
    assert!(state.live_find.is_some());
}

#[test]
fn replace2_colon_inert_in_viewer_focus() {
    // 焦点在查看区（S2'）：`:` 不响应。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "foo\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    exec_command_impl(&mut state, "grep foo").unwrap();
    let mut msg = None;
    let outcome = live_find_key(&mut state, &mut msg, char_key(':'), true, true, 12);
    assert_eq!(outcome, LiveFindOutcome::Stay((None, None)));
    assert_eq!(msg, None, "没有任何提示");
}

#[test]
fn replace2_colon_exit_on_location_change() {
    // 命令改变了目录 → 退出搜索视图。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "foo\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    exec_command_impl(&mut state, "grep foo").unwrap();
    crate::app::replace::note_live_find_command_origin(&mut state);
    state.active_tab_mut().location = Location::Physical(PathBuf::from("/"));
    let mode = settle_after_command(&mut state, InputMode::Normal);
    assert_eq!(mode, InputMode::Normal);
    assert!(state.live_find.is_none(), "搜索视图已退出");

    // 命令改变了标签（活动标签换了一个）→ 退出搜索视图。
    let (tmp, mut state) = state_with_files();
    exec_command_impl(&mut state, "grep foo").unwrap();
    crate::app::replace::note_live_find_command_origin(&mut state);
    state
        .tabs
        .push(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active = 1;
    let mode = settle_after_command(&mut state, InputMode::Normal);
    assert_eq!(mode, InputMode::Normal);
    assert!(state.live_find.is_none());
}

#[test]
fn replace2_action_replace_has_no_default_binding() {
    // keymap 可绑定 `run = "replace"`；默认键表没有任何键落到 Replace。
    assert_eq!(
        crate::keymap::Action::from_name("replace"),
        Some(Action::Replace)
    );
    let keymap = crate::keymap::Keymap::default_map();
    for code in 33u8..=126u8 {
        let c = code as char;
        assert_ne!(
            keymap.lookup(&[crate::keymap::Key::plain(KeyCode::Char(c))]),
            Some(Action::Replace),
            "{c} 不应默认绑定 replace"
        );
        for prefix in ['g', 'z'] {
            assert_ne!(
                keymap.lookup(&[
                    crate::keymap::Key::plain(KeyCode::Char(prefix)),
                    crate::keymap::Key::plain(KeyCode::Char(c)),
                ]),
                Some(Action::Replace),
                "{prefix}{c} 不应默认绑定 replace"
            );
        }
    }
    // 补全描述来自 help.txt。
    let infos = crate::app::exec::command_infos();
    let desc = infos
        .iter()
        .find(|(name, _)| name == "replace")
        .map(|(_, desc)| desc.clone())
        .expect("replace 在命令补全表中");
    assert!(
        desc.contains("替换") && !desc.starts_with(":replace"),
        "{desc}"
    );
}
