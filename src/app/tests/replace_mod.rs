use super::*;
use crate::app::keys::LiveFindOutcome;
use crate::app::replace::{
    ConfirmOutcome, InputOutcome, confirm_key, finish, hint, input_key, mode_for, plan_replace,
    rest_mode, settle_after_command, status_body, viewer_in_frecency, viewer_in_live_find,
    viewer_in_pane, viewer_title_label,
};
use crate::replace::ReplaceContext;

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
    plan_replace(state, pattern, replacement).unwrap()
}

/// Err 文案（没有可替换目标 / 正则非法等：状态栏报错，不进入流程）。
fn err_msg<T: std::fmt::Debug>(result: Result<T, String>) -> String {
    result.unwrap_err()
}

fn char_key(c: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE)
}

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn filter(state: &mut AppState, pattern: &str) {
    let cfg = state.config.clone();
    state.active_tab_mut().apply_filter(pattern, cfg);
}

/// 执行 `:replace ...` 并断言进入流程。
fn enter(state: &mut AppState, line: &str) {
    match exec_command_impl(state, line).unwrap() {
        ExecOutcome::EnterReplace => {}
        other => panic!("expected EnterReplace, got {other:?}"),
    }
}

fn flow(state: &AppState) -> &crate::app::replace::ReplaceFlow {
    state.replace.as_ref().expect("流程进行中")
}

fn hint_text(state: &AppState) -> (String, bool) {
    let (text, invalid) = hint(state).expect("有提示行");
    (text, invalid)
}

/// 输入阶段按键（返回结果与写入的状态栏消息）。
fn press(state: &mut AppState, k: KeyEvent) -> (InputOutcome, Option<String>) {
    let mut msg = None;
    let outcome = input_key(state, &mut msg, k);
    (outcome, msg)
}

/// 在输入阶段逐字符键入。
fn type_input(state: &mut AppState, text: &str) {
    for c in text.chars() {
        assert_eq!(press(state, char_key(c)).0, InputOutcome::Stay, "键入 {c}");
    }
}

/// 焦点 pane 上指定条目的光标所在文件名。
fn cursor_name(state: &AppState) -> String {
    let tab = state.active_tab();
    tab.focused_entries()[tab.focused_cursor()].name.clone()
}

/// 状态栏 / 标题比对用：TestBackend 下宽字符占「字 + 空」两格，去掉全部空白
/// 再比较（与既有渲染测试同口径）。
fn compact(row: &str) -> String {
    row.replace(' ', "")
}

/// 用 TestBackend 渲染并按行拼接文本。
fn rendered(state: &AppState, mode: InputMode, w: u16, h: u16) -> Vec<String> {
    rendered_cells(state, mode, w, h)
        .iter()
        .map(|row| {
            row.iter()
                .map(|cell| cell.symbol().to_owned())
                .collect::<String>()
        })
        .collect()
}

fn rendered_cells(
    state: &AppState,
    mode: InputMode,
    w: u16,
    h: u16,
) -> Vec<Vec<ratatui::buffer::Cell>> {
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
    terminal
        .draw(|frame| render(frame, state, &mode, None))
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    (0..h)
        .map(|y| (0..w).map(|x| buffer[(x, y)].clone()).collect())
        .collect()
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

    // 命令路径：解析 → 收集 → 计划 → 进入逐一确认（REPLACE-3）。
    enter(&mut state, "replace /foo/bar/");
    assert_eq!(flow(&state).context, ReplaceContext::Pane);
    assert_eq!(flow(&state).session.as_ref().unwrap().total(), 2);
    // 放弃流程：不修改任何文件。
    assert_eq!(
        confirm_key(&mut state, key(KeyCode::Esc)),
        ConfirmOutcome::Exit
    );
    finish(&mut state);
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        "foo one\n"
    );

    // 计划路径：目标 = 过滤出的 a.txt / b.txt，执行后只有它们被改。
    let mut session = planned(&state, "foo", "bar");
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
    enter(&mut state, "replace /foo/bar/");
    assert_eq!(flow(&state).session.as_ref().unwrap().total(), 2);
    assert_eq!(
        confirm_key(&mut state, key(KeyCode::Esc)),
        ConfirmOutcome::Exit
    );
    finish(&mut state);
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
    let msg = err_msg(exec_command_impl(&mut state, "replace /x/y/"));
    assert_eq!(msg, "无可替换文件；跳过条目 2（目录 1、二进制 1）");
    assert!(state.replace.is_none(), "不进入流程");

    // 无参数形式同样先做条目级校验：过滤结果只有目录时立即提示。
    filter(&mut state, "only*");
    let msg = err_msg(exec_command_impl(&mut state, "replace"));
    assert_eq!(msg, "无可替换文件；跳过条目 1（目录 1）");
    assert!(state.replace.is_none());

    // 有目标文件但没有匹配。
    let (tmp, mut state) = state_with_files();
    filter(&mut state, "*.txt");
    let msg = err_msg(exec_command_impl(&mut state, "replace /zzz/y/"));
    assert_eq!(msg, "无可替换文件（2 个文件中没有匹配）", "{msg}");
    assert!(state.replace.is_none());
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        "foo one\n"
    );
}

#[test]
fn replace2_parse_errors_do_not_plan() {
    let (tmp, mut state) = state_with_files();
    filter(&mut state, "*.txt");
    // 缺分隔符 / 正则非法：可读错误，不修改文件，不进入流程。
    let err = exec_command_impl(&mut state, "replace /foo").unwrap_err();
    assert!(err.contains("用法"), "{err}");
    let err = exec_command_impl(&mut state, "replace /([/x/").unwrap_err();
    assert!(err.contains("正则无效"), "{err}");
    assert!(state.replace.is_none());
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

    // FIND-UNIFY：:find → LiveFind S2；:replace 守卫放行，目标 = 结果文件。
    let (_tmp, mut state) = state_with_files();
    exec_command_impl(&mut state, "find c.log").unwrap();
    assert!(state.live_find.is_some(), ":find 进 LiveFind");
    let collected = crate::app::replace::collect_targets(&state).unwrap();
    assert_eq!(collected.context, ReplaceContext::LiveFind);
    assert_eq!(collected.targets.len(), 1);
    enter(&mut state, "replace /foo/bar/");
    assert_eq!(flow(&state).context, ReplaceContext::LiveFind);
    assert_eq!(flow(&state).session.as_ref().unwrap().total(), 1);
    // LiveFind 结果视图：确认期间对侧查看区接管。
    assert!(viewer_in_live_find(&state));
    assert_eq!(
        state.live_find.as_ref().unwrap().cursor,
        0,
        "c.log 是结果里的第一项"
    );
    assert_eq!(
        confirm_key(&mut state, key(KeyCode::Esc)),
        ConfirmOutcome::Exit
    );
    finish(&mut state);

    // :compare 预览视图不支持 :replace（清除 live_find 后直接构造 results 视图）。
    state.live_find = None;
    state.active_tab_mut().enter_results(
        crate::search::SearchKind::Compare,
        String::new(),
        tmp.path().to_path_buf(),
        vec![crate::search::ResultItem {
            path: tmp.path().join("x.txt"),
            line: None,
            text: String::new(),
            size: 0,
        }],
        false,
    );
    let err = exec_command_impl(&mut state, "replace /foo/bar/").unwrap_err();
    assert_eq!(err, "当前结果视图不支持 :replace");
}

#[test]
fn search_ux6_colon_ignored_in_search_view_list() {
    // SEARCH-UX-6：S2 / S3 不响应 `:`（不留 :help / :q 白名单），状态栏提示；
    // S3 的选区保留。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "foo\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    exec_command_impl(&mut state, "grep foo").unwrap();
    let mut msg = None;

    let outcome = live_find_key(&mut state, &mut msg, char_key(':'), true, false, 12, None);
    assert_eq!(outcome, LiveFindOutcome::Stay((None, None)));
    assert!(
        msg.as_deref().is_some_and(|m| m.contains("不响应命令模式")),
        "S2 应提示已忽略: {msg:?}"
    );

    state.live_find.as_mut().unwrap().visual = Some(0);
    msg = None;
    let outcome = live_find_key(&mut state, &mut msg, char_key(':'), true, false, 12, None);
    assert_eq!(outcome, LiveFindOutcome::Stay((None, None)));
    assert!(msg.as_deref().is_some_and(|m| m.contains("不响应命令模式")));
    assert_eq!(
        state.live_find.as_ref().unwrap().visual,
        Some(0),
        "S3 选区保留"
    );
}

#[test]
fn replace2_colon_inert_in_viewer_focus() {
    // VIEW-LINE：焦点在查看区（S2'）：`:` 是行号跳转前缀，不进入命令模式；
    // 仅显示行号输入提示（此前断言「没有任何提示」随本契约更新）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "foo\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    exec_command_impl(&mut state, "grep foo").unwrap();
    let mut msg = None;
    let outcome = live_find_key(&mut state, &mut msg, char_key(':'), true, true, 12, None);
    assert_eq!(outcome, LiveFindOutcome::Stay((None, None)));
    assert_eq!(msg.as_deref(), Some(":"), "行号输入提示，不是命令模式");
    assert_eq!(state.viewer_goto_line.as_deref(), Some(""));
    let outcome = live_find_key(
        &mut state,
        &mut msg,
        KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
        true,
        true,
        12,
        None,
    );
    assert_eq!(outcome, LiveFindOutcome::Stay((None, None)));
    assert!(state.viewer_goto_line.is_none(), "Esc 取消行号输入");
}

#[test]
fn replace2_colon_exit_on_location_change() {
    // 命令改变了目录 → 退出搜索视图。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "foo\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    exec_command_impl(&mut state, "grep foo").unwrap();
    state.live_find.as_mut().unwrap().cmd_origin_tab = Some(state.active);
    state.active_tab_mut().location = Location::Physical(PathBuf::from("/"));
    let mode = settle_after_command(&mut state, InputMode::Normal);
    assert_eq!(mode, InputMode::Normal);
    assert!(state.live_find.is_none(), "搜索视图已退出");

    // 命令改变了标签（活动标签换了一个）→ 退出搜索视图。
    let (tmp, mut state) = state_with_files();
    exec_command_impl(&mut state, "grep foo").unwrap();
    state.live_find.as_mut().unwrap().cmd_origin_tab = Some(state.active);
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

#[test]
fn replace3_interactive_input_enters_confirm() {
    // 无参数 :replace → 状态栏依次提示「查找:」「替换为:」，Enter 进入逐一确认。
    let (tmp, mut state) = state_with_files();
    filter(&mut state, "*.txt");
    enter(&mut state, "replace");
    assert_eq!(mode_for(&state), InputMode::ReplaceInput);
    // 空输入：输入行变红，Enter 不生效。
    assert_eq!(
        hint_text(&state),
        (
            "查找: ▏  [正则无效或为空：Enter 不生效 · Esc 取消]".to_owned(),
            true
        )
    );
    assert_eq!(press(&mut state, key(KeyCode::Enter)).0, InputOutcome::Stay);
    assert_eq!(mode_for(&state), InputMode::ReplaceInput);

    type_input(&mut state, "foo");
    assert_eq!(
        hint_text(&state),
        ("查找: foo▏  [Enter 下一步 · Esc 取消]".to_owned(), false)
    );
    assert_eq!(press(&mut state, key(KeyCode::Enter)).0, InputOutcome::Stay);
    assert_eq!(
        hint_text(&state).0,
        "替换为: ▏  [Enter 开始确认 · Esc 取消]"
    );
    assert_eq!(mode_for(&state), InputMode::ReplaceInput);
    // 替换文本允许为空（删除匹配）；这里用 bar。
    type_input(&mut state, "bar");
    let (outcome, msg) = press(&mut state, key(KeyCode::Enter));
    assert_eq!(outcome, InputOutcome::EnterConfirm);
    assert_eq!(msg, None);
    assert_eq!(mode_for(&state), InputMode::ReplaceConfirm);
    let session = flow(&state).session.as_ref().unwrap();
    assert_eq!(
        (
            session.total(),
            session.pattern.as_str(),
            session.replacement.as_str()
        ),
        (2, "foo", "bar")
    );
    // 确认期间对侧查看区接管，列表光标停在第一处所在条目。
    assert!(viewer_in_pane(&state));
    assert!(state.active_tab().view_mode);
    assert_eq!(cursor_name(&state), "a.txt");
    assert_eq!(hint_text(&state).0, "替换 1/2 · a.txt:1 · y/n/l/a/q/u");

    // Esc 退出：恢复进入前状态，未改文件。
    assert_eq!(
        confirm_key(&mut state, key(KeyCode::Esc)),
        ConfirmOutcome::Exit
    );
    assert_eq!(
        finish(&mut state).as_deref(),
        Some("已替换 0 处（0 个文件）")
    );
    assert!(!state.active_tab().view_mode, "恢复进入前的预览开关");
    assert!(state.replace.is_none());
    assert_eq!(rest_mode(&state), InputMode::Normal);
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        "foo one\n"
    );

    // 输入阶段 Esc 取消：无消息、无残留、不修改文件。
    enter(&mut state, "replace");
    type_input(&mut state, "fo");
    assert_eq!(
        press(&mut state, key(KeyCode::Esc)),
        (InputOutcome::Cancel, None)
    );
    assert!(state.replace.is_none());
    assert_eq!(
        fs::read_to_string(tmp.path().join("b.txt")).unwrap(),
        "foo two\n"
    );
}

#[test]
fn replace3_input_no_match_reports_message() {
    // 交互输入的 pattern 没有匹配：不进入确认，状态栏提示。
    let (tmp, mut state) = state_with_files();
    filter(&mut state, "*.txt");
    enter(&mut state, "replace");
    type_input(&mut state, "zzz");
    assert_eq!(press(&mut state, key(KeyCode::Enter)).0, InputOutcome::Stay);
    let (outcome, msg) = press(&mut state, key(KeyCode::Enter));
    assert_eq!(outcome, InputOutcome::Cancel);
    assert_eq!(msg.as_deref(), Some("无可替换文件（2 个文件中没有匹配）"));
    assert!(state.replace.is_none());
    assert!(!state.active_tab().view_mode);
    assert!(tmp.path().join("a.txt").exists());
}

#[test]
fn replace3_yn_y_replaces_two() {
    // y 逐处替换并写盘；最后一处处理完自动退出。
    let (tmp, mut state) = state_with_files();
    filter(&mut state, "*.txt");
    enter(&mut state, "replace /foo/bar/");
    assert_eq!(confirm_key(&mut state, char_key('y')), ConfirmOutcome::Stay);
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        "bar one\n"
    );
    assert_eq!(
        fs::read_to_string(tmp.path().join("b.txt")).unwrap(),
        "foo two\n",
        "未确认处不写盘"
    );
    assert_eq!(hint_text(&state).0, "替换 2/2 · b.txt:1 · y/n/l/a/q/u");
    assert_eq!(cursor_name(&state), "b.txt", "列表光标跟上当前处所在条目");
    assert_eq!(
        confirm_key(&mut state, char_key('y')),
        ConfirmOutcome::Exit,
        "最后一处处理完自动退出"
    );
    assert_eq!(
        fs::read_to_string(tmp.path().join("b.txt")).unwrap(),
        "bar two\n"
    );
    assert_eq!(
        finish(&mut state).as_deref(),
        Some("已替换 2 处（2 个文件）")
    );
    assert!(state.replace.is_none());
}

#[test]
fn replace3_a_confirm_all() {
    // a → 二次确认「将替换 N 处」→ y 全部替换并退出；目录条目计入跳过。
    let (tmp, mut state) = state_with_files();
    filter(&mut state, "*");
    enter(&mut state, "replace /foo/bar/");
    assert_eq!(
        confirm_key(&mut state, char_key('a')),
        ConfirmOutcome::PromptAll
    );
    assert_eq!(mode_for(&state), InputMode::ReplaceConfirmAll);
    assert_eq!(
        hint_text(&state).0,
        "将替换 3 处，确认？ [y=全部替换 其它键=返回]"
    );
    // 二次确认前没有任何修改。
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        "foo one\n"
    );
    assert_eq!(confirm_key(&mut state, char_key('y')), ConfirmOutcome::Exit);
    for (name, want) in [
        ("a.txt", "bar one\n"),
        ("b.txt", "bar two\n"),
        ("c.log", "bar three\n"),
    ] {
        assert_eq!(fs::read_to_string(tmp.path().join(name)).unwrap(), want);
    }
    // 目录内的文件不动（不递归）。
    assert_eq!(
        fs::read_to_string(tmp.path().join("sub").join("inner.txt")).unwrap(),
        "foo inner\n"
    );
    assert_eq!(
        finish(&mut state).as_deref(),
        Some("已替换 3 处（3 个文件）；跳过条目 1（目录 1）")
    );
}

#[test]
fn replace3_a_cancel_returns_to_confirm() {
    let (tmp, mut state) = state_with_files();
    filter(&mut state, "*");
    enter(&mut state, "replace /foo/bar/");
    assert_eq!(
        confirm_key(&mut state, char_key('a')),
        ConfirmOutcome::PromptAll
    );
    // 二次确认按其它键：退回逐一确认，停在当前处，未修改任何文件。
    assert_eq!(
        confirm_key(&mut state, char_key('n')),
        ConfirmOutcome::BackToConfirm
    );
    assert_eq!(mode_for(&state), InputMode::ReplaceConfirm);
    assert_eq!(hint_text(&state).0, "替换 1/3 · a.txt:1 · y/n/l/a/q/u");
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        "foo one\n"
    );
    // 退回后 y 只替换当前一处。
    assert_eq!(confirm_key(&mut state, char_key('y')), ConfirmOutcome::Stay);
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        "bar one\n"
    );
    assert_eq!(
        fs::read_to_string(tmp.path().join("b.txt")).unwrap(),
        "foo two\n"
    );

    // 二次确认的 Enter 等同 y：全部替换。
    assert_eq!(
        confirm_key(&mut state, char_key('a')),
        ConfirmOutcome::PromptAll
    );
    assert_eq!(
        confirm_key(&mut state, key(KeyCode::Enter)),
        ConfirmOutcome::Exit
    );
    assert_eq!(
        fs::read_to_string(tmp.path().join("c.log")).unwrap(),
        "bar three\n"
    );
    assert_eq!(
        finish(&mut state).as_deref(),
        Some("已替换 3 处（3 个文件）；跳过条目 1（目录 1）")
    );
}

#[test]
fn replace3_invalid_regex_red_enter_blocked() {
    // 交互输入：非法正则 → 输入行变红，Enter 不生效。
    let (tmp, mut state) = state_with_files();
    filter(&mut state, "*.txt");
    enter(&mut state, "replace");
    type_input(&mut state, "([");
    let (text, invalid) = hint_text(&state);
    assert!(invalid, "{text}");
    assert!(text.contains("正则无效"), "{text}");
    let spans = status_body(&state).expect("流程期间状态栏中段为提示");
    assert_eq!(spans[0].style.fg, Some(Color::Red), "输入行变红");
    assert_eq!(press(&mut state, key(KeyCode::Enter)).0, InputOutcome::Stay);
    assert_eq!(mode_for(&state), InputMode::ReplaceInput);

    // 去掉非法部分后恢复可提交。
    press(&mut state, key(KeyCode::Backspace));
    press(&mut state, key(KeyCode::Backspace));
    type_input(&mut state, "foo");
    assert!(!hint_text(&state).1);
    assert_eq!(status_body(&state).unwrap()[0].style.fg, None);
    assert_eq!(press(&mut state, key(KeyCode::Enter)).0, InputOutcome::Stay);
    assert_eq!(
        hint_text(&state).0,
        "替换为: ▏  [Enter 开始确认 · Esc 取消]"
    );

    // 有参数形式：正则非法 → 状态栏报错，不进入流程（COMMAND-CONTRACT §10.1）。
    state.replace = None;
    let err = exec_command_impl(&mut state, "replace /([/x/").unwrap_err();
    assert!(err.contains("正则无效"), "{err}");
    assert!(state.replace.is_none());
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        "foo one\n"
    );
}

#[test]
fn replace3_grep_reuses_pattern_line_scoped() {
    // :grep 结果列表内无参数 :replace：只提示「替换为:」，复用 grep 的 pattern，
    // 且只替换结果中列出的行（逐行确认）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "foo l1\nfoo l2\nkeep l3\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    exec_command_impl(&mut state, "grep foo").unwrap();
    state.live_find.as_mut().unwrap().preview_open = false;
    enter(&mut state, "replace");
    assert_eq!(mode_for(&state), InputMode::ReplaceInput);
    assert_eq!(flow(&state).context, ReplaceContext::LiveFind);
    assert!(
        hint_text(&state).0.starts_with("替换为: "),
        "不提示查找阶段"
    );
    assert_eq!(flow(&state).pattern.as_deref(), Some("foo"));
    type_input(&mut state, "bar");
    assert_eq!(
        press(&mut state, key(KeyCode::Enter)).0,
        InputOutcome::EnterConfirm
    );
    let session = flow(&state).session.as_ref().unwrap();
    assert_eq!(session.total(), 2, "两条 grep 结果 = 两处");
    assert_eq!(hint_text(&state).0, "替换 1/2 · a.txt:1 · y/n/l/a/q/u");

    // 搜索视图内：对侧查看区由流程接管，浏览开关不被改动。
    assert!(viewer_in_live_find(&state));
    assert!(!state.live_find.as_ref().unwrap().preview_open);
    assert_eq!(state.live_find.as_ref().unwrap().cursor, 0);

    assert_eq!(confirm_key(&mut state, char_key('y')), ConfirmOutcome::Stay);
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        "bar l1\nfoo l2\nkeep l3\n",
        "y 只替换当前这一行"
    );
    assert_eq!(hint_text(&state).0, "替换 2/2 · a.txt:2 · y/n/l/a/q/u");
    assert_eq!(
        state.live_find.as_ref().unwrap().cursor,
        1,
        "结果列表光标跟上"
    );
    // n 跳过最后一处 → 流程结束，回到结果列表 S2。
    assert_eq!(confirm_key(&mut state, char_key('n')), ConfirmOutcome::Exit);
    assert_eq!(
        finish(&mut state).as_deref(),
        Some("已替换 1 处（1 个文件），跳过 1 处")
    );
    assert_eq!(
        rest_mode(&state),
        InputMode::LiveFind {
            normal: true,
            focus_viewer: false
        }
    );
    assert_eq!(
        state.live_find.as_ref().unwrap().cursor,
        0,
        "恢复进入前的光标"
    );
}

#[test]
fn replace3_status_progress_hint() {
    // 进度提示「替换 N/M · file:line · y/n/l/a/q/u」在状态栏中段；不新增模式名。
    let (_tmp, mut state) = state_with_files();
    filter(&mut state, "*.txt");
    enter(&mut state, "replace /foo/bar/");
    assert_eq!(hint_text(&state).0, "替换 1/2 · a.txt:1 · y/n/l/a/q/u");
    assert_eq!(confirm_key(&mut state, char_key('n')), ConfirmOutcome::Stay);
    assert_eq!(hint_text(&state).0, "替换 2/2 · b.txt:1 · y/n/l/a/q/u");
    // C03：REPLACE CONFIRM —— 确认流程 badge 显式 REPLACE CONFIRM（STATUSLINE-CONTRACT §3）。
    assert_eq!(statusline_mode_name(state.active_tab()), "NORMAL");
    let rows = rendered(&state, mode_for(&state), 100, 12);
    let status = compact(rows.last().unwrap());
    assert!(
        status.contains("REPLACECONFIRM"),
        "badge 为 REPLACE CONFIRM: {status}"
    );
    assert!(status.contains("替换2/2·b.txt:1·y/n/l/a/q/u"), "{status}");
    // 流程结束后状态栏不再出现提示。
    assert_eq!(
        confirm_key(&mut state, key(KeyCode::Esc)),
        ConfirmOutcome::Exit
    );
    finish(&mut state);
    assert!(status_body(&state).is_none());
    let rows = rendered(&state, InputMode::Normal, 100, 12);
    assert!(!rows.last().unwrap().contains("y/n/l/a/q/u"));

    // 输入阶段：输入行在状态栏中段。
    enter(&mut state, "replace");
    type_input(&mut state, "ab");
    let rows = rendered(&state, InputMode::ReplaceInput, 100, 12);
    let status = compact(rows.last().unwrap());
    assert!(status.contains("查找:ab"), "{status}");
    // C03：REPLACE —— 交互输入阶段 badge 显式 REPLACE。
    assert!(status.contains("REPLACE"), "badge 为 REPLACE: {status}");
    assert_eq!(statusline_mode_name(state.active_tab()), "NORMAL");
}

#[test]
fn replace3_viewer_positions_at_match() {
    // 对侧查看区显示当前文件：匹配行上方留 3 行上下文、▶ gutter、命中处黄底黑字。
    let tmp = TempDir::new().unwrap();
    let mut text = String::new();
    for i in 1..=20 {
        text.push_str(&format!("line {i}\n"));
    }
    fs::write(
        tmp.path().join("a.txt"),
        text.replace("line 12", "needle here"),
    )
    .unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    select_range(&mut state, "a.txt", "a.txt");
    enter(&mut state, "replace /needle/found/");

    let cells = rendered_cells(&state, InputMode::ReplaceConfirm, 120, 20);
    let row = |y: usize| -> String { cells[y].iter().map(|c| c.symbol().to_owned()).collect() };
    // 末行是状态栏（焦点图标可能含 ▶），只在主区找 gutter。
    let hit = (1..cells.len() - 1)
        .find(|&y| row(y).contains("▶"))
        .expect("匹配行带 ▶ gutter");
    assert!(row(hit).contains("needle here"), "{}", row(hit));
    assert!(row(hit).contains("  12 ▶"), "{}", row(hit));
    assert!(row(hit - 1).contains("11 │"), "上一行: {}", row(hit - 1));
    assert!(row(hit - 3).contains("9 │"), "视口从匹配行上方 3 行开始");
    assert!(!row(hit - 4).contains("8 │"), "更早的行不在视口内");
    // 命中处（needle，6 个字符）黄底黑字；行内其余字符不是黄底。
    let yellow: String = cells[hit]
        .iter()
        .filter(|c| c.bg == Color::LightYellow)
        .map(|c| c.symbol().to_owned())
        .collect();
    assert_eq!(yellow, "needle", "只有当前匹配处高亮");
    assert!(
        cells[hit]
            .iter()
            .filter(|c| c.bg == Color::LightYellow)
            .all(|c| c.fg == Color::Black),
        "命中处黑字"
    );
    // 标题与查看区同源样式（文件名 · 替换确认）。
    assert!(
        (0..cells.len()).any(|y| compact(&row(y)).contains("a.txt·替换确认")),
        "查看区标题"
    );

    // y 之后查看区显示替换后的行（读会话内存，不读盘缓存）。
    assert_eq!(confirm_key(&mut state, char_key('y')), ConfirmOutcome::Exit);
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        text.replace("line 12", "found here")
    );
}

#[test]
fn replace3_q_keeps_done_part() {
    // q / Esc / Ctrl-C 中途退出：已完成部分保留，未确认处不动。
    let (tmp, mut state) = state_with_files();
    filter(&mut state, "*");
    enter(&mut state, "replace /foo/bar/");
    assert_eq!(confirm_key(&mut state, char_key('y')), ConfirmOutcome::Stay);
    assert_eq!(confirm_key(&mut state, char_key('n')), ConfirmOutcome::Stay);
    // Enter / 其它键在逐一确认中不生效（只有 a 的二次确认用 Enter）。
    assert_eq!(
        confirm_key(&mut state, key(KeyCode::Enter)),
        ConfirmOutcome::Stay
    );
    assert_eq!(
        fs::read_to_string(tmp.path().join("c.log")).unwrap(),
        "foo three\n"
    );
    assert_eq!(confirm_key(&mut state, char_key('q')), ConfirmOutcome::Exit);
    assert_eq!(
        finish(&mut state).as_deref(),
        Some("已替换 1 处（1 个文件），跳过 1 处；跳过条目 1（目录 1）")
    );
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        "bar one\n"
    );
    assert_eq!(
        fs::read_to_string(tmp.path().join("b.txt")).unwrap(),
        "foo two\n"
    );
    assert_eq!(
        fs::read_to_string(tmp.path().join("c.log")).unwrap(),
        "foo three\n"
    );

    // Ctrl-C 退出。
    enter(&mut state, "replace /foo/bar/");
    assert_eq!(
        confirm_key(
            &mut state,
            KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)
        ),
        ConfirmOutcome::Exit
    );
    finish(&mut state);
    assert_eq!(
        fs::read_to_string(tmp.path().join("b.txt")).unwrap(),
        "foo two\n"
    );

    // 恢复进入前的光标位置：进入前光标在 c.log（已替换），退出后仍停在 c.log。
    let tab = state.active_tab_mut();
    let idx = tab.entries.iter().position(|i| i.name == "c.log").unwrap();
    tab.cursor = idx;
    enter(&mut state, "replace /bar/baz/");
    assert_eq!(cursor_name(&state), "a.txt", "光标跟到第一处");
    assert_eq!(
        confirm_key(&mut state, key(KeyCode::Esc)),
        ConfirmOutcome::Exit
    );
    finish(&mut state);
    assert_eq!(cursor_name(&state), "c.log");
}

#[test]
fn replace3_frecency_viewer_and_badge() {
    // frecency 面板内：对侧查看区由流程接管，badge 保持 FRECENCY NORMAL。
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
        entry(&tmp.path().join("b.txt"), "file"),
    ];
    let mut state = frec_state_with(entries, "");
    enter(&mut state, "replace /foo/bar/");
    assert_eq!(flow(&state).context, ReplaceContext::Frecency);
    assert!(viewer_in_frecency(&state));
    assert_eq!(statusline_mode_name(state.active_tab()), "FRECENCY NORMAL");
    assert_eq!(hint_text(&state).0, "替换 1/2 · a.txt:1 · y/n/l/a/q/u");
    let cells = rendered_cells(&state, InputMode::ReplaceConfirm, 120, 20);
    let row = |y: usize| -> String { cells[y].iter().map(|c| c.symbol().to_owned()).collect() };
    let status = compact(&row(19));
    assert!(status.contains("FRECENCYNORMAL"), "{status}");
    assert!(status.contains("替换1/2·a.txt:1·y/n/l/a/q/u"), "{status}");
    assert!(
        (0..cells.len()).any(|y| compact(&row(y)).contains("a.txt·替换确认")),
        "对侧查看区显示当前文件"
    );
    assert_eq!(confirm_key(&mut state, char_key('n')), ConfirmOutcome::Stay);
    assert_eq!(
        state.active_tab().pane_frecency.as_ref().unwrap().cursor,
        1,
        "光标跟到 b.txt"
    );
    assert_eq!(confirm_key(&mut state, char_key('q')), ConfirmOutcome::Exit);
    finish(&mut state);
    assert_eq!(
        state.active_tab().pane_frecency.as_ref().unwrap().cursor,
        0,
        "恢复进入前的光标"
    );
}

#[test]
fn replace3_live_find_viewer_and_badge() {
    // 搜索结果视图内：仍由搜索视图覆盖层渲染，badge 保持 GREP NORMAL，
    // 对侧查看区显示当前匹配行，状态栏中段为进度提示。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "x\nneedle here\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    exec_command_impl(&mut state, "grep needle").unwrap();
    state.live_find.as_mut().unwrap().preview_open = false;
    enter(&mut state, "replace");
    type_input(&mut state, "found");
    assert_eq!(
        press(&mut state, key(KeyCode::Enter)).0,
        InputOutcome::EnterConfirm
    );

    let cells = rendered_cells(&state, InputMode::ReplaceConfirm, 120, 20);
    let row = |y: usize| -> String { cells[y].iter().map(|c| c.symbol().to_owned()).collect() };
    let status = compact(&row(19));
    assert!(status.contains("GREPNORMAL"), "{status}");
    assert!(status.contains("替换1/1·a.txt:2·y/n/l/a/q/u"), "{status}");
    let hit = (1..cells.len() - 1)
        .find(|&y| row(y).contains("▶"))
        .expect("匹配行带 ▶ gutter");
    assert!(row(hit).contains("needle here"), "{}", row(hit));
    let yellow: String = cells[hit]
        .iter()
        .filter(|c| c.bg == Color::LightYellow)
        .map(|c| c.symbol().to_owned())
        .collect();
    assert_eq!(yellow, "needle");

    // 流程结束回到结果列表 S2。
    assert_eq!(confirm_key(&mut state, char_key('q')), ConfirmOutcome::Exit);
    finish(&mut state);
    assert_eq!(
        rest_mode(&state),
        InputMode::LiveFind {
            normal: true,
            focus_viewer: false
        }
    );
}

#[test]
fn replace3_keymap_entry_guards() {
    // keymap `replace` 入口（等价无参数 :replace）与命令入口的守卫同口径。
    let (tmp, mut state) = state_with_files();
    filter(&mut state, "*.txt");
    // `..` 行：仅导航。
    state.active_tab_mut().on_parent_row = true;
    let err = crate::app::replace::start_replace(&mut state, None).unwrap_err();
    assert_eq!(err, "`..` 行仅导航（j 向下离开）: replace");
    assert!(state.replace.is_none());
    state.active_tab_mut().on_parent_row = false;

    // 有目标：进入交互输入。
    match crate::app::replace::start_replace(&mut state, None).unwrap() {
        ExecOutcome::EnterReplace => {}
        other => panic!("expected EnterReplace, got {other:?}"),
    }
    assert_eq!(mode_for(&state), InputMode::ReplaceInput);
    assert_eq!(flow(&state).context, ReplaceContext::Pane);
    assert_eq!(press(&mut state, key(KeyCode::Esc)).0, InputOutcome::Cancel);
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        "foo one\n"
    );
}

/// grep 结果状态：(filtered 的 all 下标, 各条目行文本)。
fn grep_list(state: &AppState) -> (Vec<usize>, Vec<String>) {
    let lf = state.live_find.as_ref().expect("搜索视图仍开着");
    let texts = lf
        .filtered
        .iter()
        .map(|&idx| lf.all[idx].text.clone())
        .collect();
    (lf.filtered.clone(), texts)
}

#[test]
fn replace4_u_restores_session() {
    // u 一次撤销整个替换会话：全部被改文件恢复原始内容，未改文件不动。
    let (tmp, mut state) = state_with_files();
    filter(&mut state, "*");
    enter(&mut state, "replace /foo/bar/");
    assert_eq!(
        confirm_key(&mut state, char_key('a')),
        ConfirmOutcome::PromptAll
    );
    assert_eq!(confirm_key(&mut state, char_key('y')), ConfirmOutcome::Exit);
    finish(&mut state);
    for name in ["a.txt", "b.txt", "c.log"] {
        assert!(
            fs::read_to_string(tmp.path().join(name))
                .unwrap()
                .starts_with("bar")
        );
    }
    assert_eq!(state.undo_stack.len(), 1, "整个会话是一个撤销单元");
    let op = &state.undo_stack.list()[0];
    assert_eq!(op.describe(), "替换 3 处（3 个文件）");
    // :undolist 用的 Debug 输出不倾倒文件内容。
    let debug = format!("{op:?}");
    assert!(debug.contains("a.txt") && !debug.contains("bar"), "{debug}");

    let mut msg = None;
    undo_last(&mut state, &mut msg);
    assert_eq!(msg.as_deref(), Some("已撤销: 替换 3 处（3 个文件）"));
    for name in ["a.txt", "b.txt", "c.log"] {
        assert!(
            fs::read_to_string(tmp.path().join(name))
                .unwrap()
                .starts_with("foo")
        );
    }
    assert!(state.undo_stack.is_empty());
    undo_last(&mut state, &mut msg);
    assert_eq!(msg.as_deref(), Some("无可撤销操作"));

    // 中途退出：已完成部分作为一个会话入栈。
    enter(&mut state, "replace /foo/bar/");
    assert_eq!(confirm_key(&mut state, char_key('y')), ConfirmOutcome::Stay);
    assert_eq!(confirm_key(&mut state, char_key('q')), ConfirmOutcome::Exit);
    assert_eq!(
        finish(&mut state).as_deref(),
        Some("已替换 1 处（1 个文件）；跳过条目 1（目录 1）")
    );
    assert_eq!(state.undo_stack.len(), 1);
    assert_eq!(
        state.undo_stack.list()[0].describe(),
        "替换 1 处（1 个文件）"
    );
    undo_last(&mut state, &mut msg);
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        "foo one\n"
    );
    assert_eq!(
        fs::read_to_string(tmp.path().join("sub").join("inner.txt")).unwrap(),
        "foo inner\n",
        "目录内文件不动"
    );

    // 没有任何替换发生的会话不入栈。
    enter(&mut state, "replace /foo/bar/");
    assert_eq!(confirm_key(&mut state, char_key('n')), ConfirmOutcome::Stay);
    assert_eq!(confirm_key(&mut state, char_key('q')), ConfirmOutcome::Exit);
    finish(&mut state);
    assert!(state.undo_stack.is_empty());
}

#[test]
fn replace4_replace_refreshes_dir_listing() {
    // 目录列表：替换后重读条目（大小 / 修改时间列反映新内容）；撤销后同样重读。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "foo\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    select_range(&mut state, "a.txt", "a.txt");
    enter(&mut state, "replace /foo/longer/");
    assert_eq!(confirm_key(&mut state, char_key('y')), ConfirmOutcome::Exit);
    finish(&mut state);
    assert_eq!(state.undo_stack.len(), 1);
    assert_eq!(state.active_tab().entries[0].size, 7, "longer\n");
    let mut msg = None;
    undo_last(&mut state, &mut msg);
    assert!(msg.unwrap().starts_with("已撤销"));
    assert_eq!(state.active_tab().entries[0].size, 4, "foo\n");
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        "foo\n"
    );
}

#[test]
fn replace4_grep_list_refresh() {
    // grep 结果列表替换后刷新：仍匹配 grep 模式的条目更新行内容，不再匹配的移除；
    // 判定口径是 grep 模式（不是替换 pattern）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "foo a\nfoo b\nfoo c\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    exec_command_impl(&mut state, "grep foo").unwrap();
    assert_eq!(grep_list(&state).0, vec![0, 1, 2]);

    // 第 1 行换成 xxx（不再匹配 grep "foo"）→ 条目移除；流程结束前（已写盘、
    // 尚未 finish）列表不动。
    enter(&mut state, "replace /foo a/xxx/");
    assert_eq!(confirm_key(&mut state, char_key('y')), ConfirmOutcome::Exit);
    assert_eq!(grep_list(&state).0, vec![0, 1, 2], "流程结束前不刷新列表");
    finish(&mut state);
    assert_eq!(grep_list(&state).0, vec![1, 2], "不再匹配的条目移除");
    assert_eq!(grep_list(&state).1, vec!["foo b", "foo c"]);
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        "xxx\nfoo b\nfoo c\n"
    );

    // 第 2 行换成 fooB b（仍匹配 grep "foo"）→ 条目保留、行内容更新。
    enter(&mut state, "replace /foo b/fooB b/");
    assert_eq!(confirm_key(&mut state, char_key('y')), ConfirmOutcome::Exit);
    finish(&mut state);
    assert_eq!(grep_list(&state).0, vec![1, 2]);
    assert_eq!(grep_list(&state).1, vec!["fooB b", "foo c"]);
    // 查看区缓存随刷新重读。
    let lf = state.live_find.as_ref().unwrap();
    assert_eq!(lf.preview_lines, vec!["xxx", "fooB b", "foo c"]);
}

#[test]
fn replace4_undo_restores_removed_entries() {
    // 撤销时 grep 结果列表仍开着：被移除的条目一并恢复、行内容还原；u 在结果列表内可用。
    let tmp = TempDir::new().unwrap();
    let original = "foo a\nfoo b\nfoo c\n";
    fs::write(tmp.path().join("a.txt"), original).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    exec_command_impl(&mut state, "grep foo").unwrap();
    enter(&mut state, "replace /foo a/xxx/");
    assert_eq!(confirm_key(&mut state, char_key('y')), ConfirmOutcome::Exit);
    finish(&mut state);
    assert_eq!(grep_list(&state).0, vec![1, 2]);

    // S2 Normal 下按 u：文件与列表一起还原。
    let mut msg = None;
    let outcome = live_find_key(&mut state, &mut msg, char_key('u'), true, false, 12, None);
    assert_eq!(outcome, LiveFindOutcome::Stay((None, None)));
    assert!(
        msg.as_deref().unwrap().starts_with("已撤销: 替换 1 处"),
        "{msg:?}"
    );
    assert_eq!(
        grep_list(&state),
        (
            vec![0, 1, 2],
            vec!["foo a".to_owned(), "foo b".to_owned(), "foo c".to_owned()],
        )
    );
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        original
    );
    assert!(state.live_find.is_some(), "仍停在结果列表");
    assert!(state.undo_stack.is_empty());

    // S3 Visual 下同样可撤销（选区被清空）。
    enter(&mut state, "replace /foo c/zzz/");
    assert_eq!(confirm_key(&mut state, char_key('y')), ConfirmOutcome::Exit);
    finish(&mut state);
    assert_eq!(grep_list(&state).0, vec![0, 1]);
    state.live_find.as_mut().unwrap().visual = Some(0);
    let outcome = live_find_key(&mut state, &mut msg, char_key('u'), true, false, 12, None);
    assert_eq!(outcome, LiveFindOutcome::Stay((None, None)));
    assert_eq!(grep_list(&state).0, vec![0, 1, 2]);
    assert_eq!(state.live_find.as_ref().unwrap().visual, None);

    // 列表已关闭：只还原文件。
    enter(&mut state, "replace /foo a/yyy/");
    assert_eq!(confirm_key(&mut state, char_key('y')), ConfirmOutcome::Exit);
    finish(&mut state);
    assert_eq!(grep_list(&state).0, vec![1, 2]);
    state.live_find = None;
    let mut msg = None;
    undo_last(&mut state, &mut msg);
    assert!(msg.as_deref().unwrap().starts_with("已撤销"));
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        original
    );
    assert!(state.live_find.is_none());

    // 列表关闭后重新 grep 过：下标不再对应，只还原文件，不动新列表。
    exec_command_impl(&mut state, "grep foo").unwrap();
    enter(&mut state, "replace /foo b/qqq/");
    assert_eq!(confirm_key(&mut state, char_key('y')), ConfirmOutcome::Exit);
    finish(&mut state);
    assert_eq!(grep_list(&state).0, vec![0, 2]);
    let fresh =
        crate::state::LiveFindState::new_grep(tmp.path().to_path_buf(), "foo".to_owned(), false)
            .unwrap();
    let fresh_id = fresh.id;
    let fresh_list = fresh.filtered.clone();
    state.live_find = Some(fresh);
    let mut msg = None;
    undo_last(&mut state, &mut msg);
    assert!(msg.as_deref().unwrap().starts_with("已撤销"));
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        original
    );
    let lf = state.live_find.as_ref().unwrap();
    assert_eq!(lf.id, fresh_id);
    assert_eq!(lf.filtered, fresh_list, "新列表不被改动");
}

#[test]
fn replace4_grep_refresh_remaps_selection() {
    // 条目移除后，按位置记录的 t 标记 / v 选区随之平移，不指到别的条目。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "aa\nbb\ncc\ndd\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    exec_command_impl(&mut state, "grep [a-d]").unwrap();
    state.live_find.as_mut().unwrap().tags.insert(0);
    state.live_find.as_mut().unwrap().tags.insert(2);
    enter(&mut state, "replace /aa/X/");
    assert_eq!(
        flow(&state).session.as_ref().unwrap().total(),
        1,
        "只有第 1 行匹配 aa"
    );
    assert_eq!(confirm_key(&mut state, char_key('y')), ConfirmOutcome::Exit);
    finish(&mut state);
    let lf = state.live_find.as_ref().unwrap();
    assert_eq!(lf.filtered, vec![1, 2, 3]);
    assert_eq!(
        lf.tags.iter().copied().collect::<Vec<_>>(),
        vec![1],
        "被移除条目的标记丢弃，其余平移"
    );
}

/// 测试注入：一律失败的写盘函数（不依赖宿主权限，root 下同样生效）。
fn deny_writer(_path: &std::path::Path, _bytes: &[u8]) -> std::io::Result<()> {
    Err(std::io::Error::new(
        std::io::ErrorKind::PermissionDenied,
        "injected",
    ))
}

#[test]
fn replace_conf_l_replaces_and_exits() {
    // l：替换当前这一处并退出，剩余各处不动；汇总与入栈同中途 q 退出。
    let (tmp, mut state) = state_with_files();
    filter(&mut state, "*.txt");
    enter(&mut state, "replace /foo/bar/");
    assert_eq!(confirm_key(&mut state, char_key('l')), ConfirmOutcome::Exit);
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        "bar one\n"
    );
    assert_eq!(
        fs::read_to_string(tmp.path().join("b.txt")).unwrap(),
        "foo two\n",
        "l 之后剩余各处不替换"
    );
    assert_eq!(
        finish(&mut state).as_deref(),
        Some("已替换 1 处（1 个文件）")
    );
    assert!(state.replace.is_none());
    assert_eq!(
        state.undo_stack.list()[0].describe(),
        "替换 1 处（1 个文件）"
    );

    // 停在最后一处时 l 与 y 的收尾一致：替换后流程结束。
    enter(&mut state, "replace /o/X/");
    assert_eq!(confirm_key(&mut state, char_key('n')), ConfirmOutcome::Stay);
    assert_eq!(confirm_key(&mut state, char_key('l')), ConfirmOutcome::Exit);
    assert_eq!(
        fs::read_to_string(tmp.path().join("b.txt")).unwrap(),
        "fXo two\n"
    );
    assert_eq!(
        finish(&mut state).as_deref(),
        Some("已替换 1 处（1 个文件），跳过 1 处")
    );

    // 写入失败：同样退出并计失败，文件原样，不入撤销栈。
    let stacked = state.undo_stack.len();
    enter(&mut state, "replace /two/2/");
    state
        .replace
        .as_mut()
        .unwrap()
        .session
        .as_mut()
        .unwrap()
        .set_writer(deny_writer);
    assert_eq!(confirm_key(&mut state, char_key('l')), ConfirmOutcome::Exit);
    assert_eq!(
        fs::read_to_string(tmp.path().join("b.txt")).unwrap(),
        "fXo two\n",
        "写失败时文件原样"
    );
    assert_eq!(
        finish(&mut state).as_deref(),
        Some("已替换 0 处（0 个文件），失败 1 处")
    );
    assert_eq!(state.undo_stack.len(), stacked, "写失败不入撤销栈");
}

#[test]
fn replace_conf_u_key_and_note() {
    // 确认阶段按 u：文件恢复、光标回到该处；没有可撤回时进度行末尾提示，
    // 下一次按键后消失。
    let (tmp, mut state) = state_with_files();
    filter(&mut state, "*.txt");
    enter(&mut state, "replace /foo/bar/");
    assert_eq!(confirm_key(&mut state, char_key('y')), ConfirmOutcome::Stay);
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        "bar one\n"
    );
    assert_eq!(confirm_key(&mut state, char_key('u')), ConfirmOutcome::Stay);
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        "foo one\n",
        "u 撤回后立即写盘"
    );
    assert_eq!(
        hint_text(&state).0,
        "替换 1/2 · a.txt:1 · y/n/l/a/q/u",
        "光标回到被撤回处"
    );
    assert_eq!(cursor_name(&state), "a.txt", "列表光标跟着回到该处所在条目");

    // 没有可撤回的替换：留在原处并提示；下一次按键后提示消失。
    assert_eq!(confirm_key(&mut state, char_key('u')), ConfirmOutcome::Stay);
    assert_eq!(
        hint_text(&state).0,
        "替换 1/2 · a.txt:1 · y/n/l/a/q/u · 没有可撤回的替换"
    );
    assert_eq!(confirm_key(&mut state, char_key('n')), ConfirmOutcome::Stay);
    assert_eq!(hint_text(&state).0, "替换 2/2 · b.txt:1 · y/n/l/a/q/u");
    assert_eq!(confirm_key(&mut state, char_key('y')), ConfirmOutcome::Exit);
    assert_eq!(
        finish(&mut state).as_deref(),
        Some("已替换 1 处（1 个文件），跳过 1 处")
    );
    // 被撤回的 a.txt 不算被改：撤销记录里只有 b.txt。
    assert_eq!(state.undo_stack.len(), 1);
    let files = match state.undo_stack.list()[0] {
        crate::state::UndoableOp::ReplaceSession { ref files, .. } => files,
        ref other => panic!("expected ReplaceSession, got {other:?}"),
    };
    assert_eq!(files.0.len(), 1);
    assert!(files.0[0].0.ends_with("b.txt"));

    // 撤回写盘失败：该处保持已替换、光标不动并提示。新会话从磁盘读文件，
    // 先把夹具恢复原样（上一段结束时 b.txt 已是 bar two）。
    fs::write(tmp.path().join("a.txt"), "foo one\n").unwrap();
    fs::write(tmp.path().join("b.txt"), "foo two\n").unwrap();
    enter(&mut state, "replace /foo/X/");
    assert_eq!(confirm_key(&mut state, char_key('y')), ConfirmOutcome::Stay);
    state
        .replace
        .as_mut()
        .unwrap()
        .session
        .as_mut()
        .unwrap()
        .set_writer(deny_writer);
    assert_eq!(confirm_key(&mut state, char_key('u')), ConfirmOutcome::Stay);
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        "X one\n",
        "撤回失败时文件保持已替换"
    );
    assert_eq!(
        hint_text(&state).0,
        "替换 2/2 · b.txt:1 · y/n/l/a/q/u · 撤回失败：该处保持已替换",
        "撤回失败时光标不动"
    );
}

#[test]
fn replace_viewer_title_keeps_file_name_on_narrow_pane() {
    // 标题「路径 · 替换确认」：栏宽放不下时从左侧省略路径，文件名与后缀保留，
    // 总宽不超过栏宽（CI 的 macOS / Windows 临时目录很长）。
    let long =
        std::path::PathBuf::from("/var/folders/2w/q1r2s3t4x5y6z7a8b9c0d1e2f3g/T/.tmpAbCdEf/a.txt");
    assert_eq!(
        viewer_title_label(&long, 120),
        "/var/folders/2w/q1r2s3t4x5y6z7a8b9c0d1e2f3g/T/.tmpAbCdEf/a.txt · 替换确认"
    );
    let label = viewer_title_label(&long, 40);
    assert!(label.starts_with('…'), "{label}");
    assert!(label.ends_with("a.txt · 替换确认"), "{label}");
    assert_eq!(unicode_width::UnicodeWidthStr::width(label.as_str()), 40);
    // Windows 路径分隔符统一为 /。
    let win = std::path::PathBuf::from(r"C:\Users\runneradmin\AppData\Local\Temp\a.txt");
    assert!(viewer_title_label(&win, 120).starts_with("C:/Users/runneradmin/"));
}

// ── SCOPE-2：显式选中的目录递归展开（COMMAND-CONTRACT §10.2）──────────────

#[test]
fn scope2_replace_expands_tagged_dir_recursively() {
    // t 标记一个目录：展开为其下的文件（含下层子目录），未选中的条目不动。
    let (tmp, mut state) = state_with_files();
    fs::create_dir_all(tmp.path().join("sub/deep")).unwrap();
    fs::write(tmp.path().join("sub/deep/x.txt"), "foo deep\n").unwrap();
    state.active_tab_mut().tags.insert("sub".to_owned());

    let collected = crate::app::replace::collect_targets(&state).unwrap();
    assert_eq!(collected.context, ReplaceContext::Pane);
    assert_eq!(collected.targets.len(), 2, "sub/inner.txt + sub/deep/x.txt");
    assert_eq!(collected.skipped.dirs, 0, "选中的目录不再计为跳过");

    let mut session = planned(&state, "foo", "bar");
    assert_eq!(session.files.len(), 2);
    assert_eq!(session.items.len(), 2);
    session.apply_rest();
    assert_eq!(
        fs::read_to_string(tmp.path().join("sub/inner.txt")).unwrap(),
        "bar inner\n"
    );
    assert_eq!(
        fs::read_to_string(tmp.path().join("sub/deep/x.txt")).unwrap(),
        "bar deep\n"
    );
    assert_eq!(
        fs::read_to_string(tmp.path().join("a.txt")).unwrap(),
        "foo one\n",
        "未选中的条目不动"
    );
}

#[test]
fn scope2_replace_visual_selection_expands_dirs_but_filter_all_does_not() {
    // 同一批条目：v 选区覆盖整个列表 = 显式选中，目录递归；= 过滤得出全部条目
    // 没有「选中」，目录照旧跳过。
    let (_tmp, mut state) = state_with_files();
    let last = state.active_tab().focused_entries().len() - 1;
    let tab = state.active_tab_mut();
    tab.visual = Some(0);
    tab.cursor = last;
    let session = planned(&state, "foo", "bar");
    assert_eq!(
        session.files.len(),
        4,
        "a.txt / b.txt / c.log + sub/inner.txt"
    );
    assert_eq!(session.skipped.dirs, 0);

    let (_tmp2, mut state2) = state_with_files();
    filter(&mut state2, "*");
    let session2 = planned(&state2, "foo", "bar");
    assert_eq!(session2.files.len(), 3, "= 过滤：目录不展开");
    assert_eq!(session2.skipped.dirs, 1);
}

#[test]
fn scope2_replace_selected_dir_follows_ignore_rules_inside() {
    // 选中的目录本身参与，其内部仍受 .gitignore 约束（与 :grep / :find 同口径）。
    let tmp = TempDir::new().unwrap();
    fs::create_dir_all(tmp.path().join(".git")).unwrap();
    fs::create_dir_all(tmp.path().join("d/skip")).unwrap();
    fs::create_dir_all(tmp.path().join("d/keep")).unwrap();
    fs::write(tmp.path().join(".gitignore"), "skip/\n").unwrap();
    fs::write(tmp.path().join("d/skip/old.txt"), "foo skipped\n").unwrap();
    fs::write(tmp.path().join("d/keep/old.txt"), "foo kept\n").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().tags.insert("d".to_owned());

    let mut session = planned(&state, "foo", "bar");
    assert_eq!(session.files.len(), 1, "被 .gitignore 忽略的子目录不展开");
    session.apply_rest();
    assert_eq!(
        fs::read_to_string(tmp.path().join("d/keep/old.txt")).unwrap(),
        "bar kept\n"
    );
    assert_eq!(
        fs::read_to_string(tmp.path().join("d/skip/old.txt")).unwrap(),
        "foo skipped\n"
    );
}

#[test]
fn scope2_replace_frecency_visual_selection_expands_dirs() {
    let (tmp, _state) = state_with_files();
    let entry = |path: &Path, topic: &str| crate::frecency::ScoredEntry {
        path: path.to_string_lossy().replace('\\', "/"),
        topic: topic.to_owned(),
        keyword: String::new(),
        score: 0.0,
        grade: crate::frecency::Grade::None,
        last_visit: 0,
    };
    let entries = vec![
        entry(&tmp.path().join("sub"), "dir"),
        entry(&tmp.path().join("a.txt"), "file"),
    ];
    let mut state = frec_state_with(entries, "");
    // 没有选区：目录条目跳过。
    let session = planned(&state, "foo", "bar");
    assert_eq!(session.files.len(), 1, "只有 a.txt");
    assert_eq!(session.skipped.dirs, 1);
    // 选区覆盖两项：sub 递归展开 + a.txt。
    let pane = state.active_tab_mut().pane_frecency.as_mut().unwrap();
    pane.visual = Some(0);
    pane.cursor = 1;
    let session = planned(&state, "foo", "bar");
    assert_eq!(session.files.len(), 2, "sub/inner.txt + a.txt");
    assert_eq!(session.skipped.dirs, 0);
}

#[test]
fn scope2_replace_expansion_stops_once_budget_exceeded() {
    // 预算 25 字节、每个文件 10 字节：第 3 个之后累计 30 超出即停止（与遍历顺序无关）。
    let tmp = TempDir::new().unwrap();
    for name in ["a", "b", "c", "d"] {
        fs::write(tmp.path().join(format!("{name}.txt")), "0123456789").unwrap();
    }
    let mut budgeted = Vec::new();
    crate::app::replace::expand_selected_dir(tmp.path(), false, 25, &mut budgeted);
    assert_eq!(budgeted.len(), 3, "累计超出预算后不再继续遍历");
    let mut all = Vec::new();
    crate::app::replace::expand_selected_dir(tmp.path(), false, u64::MAX, &mut all);
    assert_eq!(all.len(), 4);
}

#[test]
fn scope2_replace_on_parent_row_is_refused_by_existing_guard() {
    // `..` 行不是条目列表里的一项；光标停在 `..` 行时 :replace 被既有守卫拒绝，
    // 上级目录不可能成为替换目标。
    let (_tmp, mut state) = state_with_files();
    assert!(state.active_tab().entries.iter().all(|i| i.name != ".."));
    state.active_tab_mut().on_parent_row = true;
    assert_eq!(
        exec_command_impl(&mut state, "replace /foo/bar/").unwrap_err(),
        "`..` 行仅导航（j 向下离开）: replace"
    );
    assert!(state.replace.is_none());
}

#[cfg(unix)]
#[test]
fn scope2_replace_symlinked_dir_is_not_expanded() {
    // 选中的是符号链接（指向目录）：不跟随、不展开，目标为空。
    let tmp = TempDir::new().unwrap();
    fs::create_dir_all(tmp.path().join("real")).unwrap();
    fs::write(tmp.path().join("real/inner.txt"), "foo inner\n").unwrap();
    std::os::unix::fs::symlink(tmp.path().join("real"), tmp.path().join("link")).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().tags.insert("link".to_owned());

    let err = err_msg(plan_replace(&state, "foo", "bar"));
    assert!(
        err.starts_with(crate::app::replace::REPLACE_NO_TARGETS),
        "{err}"
    );
    assert_eq!(
        fs::read_to_string(tmp.path().join("real/inner.txt")).unwrap(),
        "foo inner\n",
        "符号链接指向的目录不被改写"
    );
}
