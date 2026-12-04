use super::*;

#[test]
fn m791_git_cache_ttl_and_clear() {
    assert!(crate::git::git_cache_fresh(
        Some(&std::time::Instant::now())
    ));
    let old = std::time::Instant::now()
        - crate::git::GIT_CACHE_TTL
        - std::time::Duration::from_millis(100);
    assert!(!crate::git::git_cache_fresh(Some(&old)));
    assert!(!crate::git::git_cache_fresh(None));
    let mut state =
        AppState::new(Tab::from_physical(&std::env::temp_dir(), Config::default()).unwrap());
    let dir = PathBuf::from("/tmp/fake");
    state.git_cache.insert(dir.clone(), None);
    state
        .git_cache_at
        .insert(dir.clone(), std::time::Instant::now());
    state.git_pending.insert(dir.clone());
    crate::git::clear_git_cache(&mut state);
    assert!(
        state.git_cache.is_empty() && state.git_cache_at.is_empty() && state.git_pending.is_empty()
    );
}

#[test]
fn m256_parse_shortstat_variants() {
    assert_eq!(crate::git::parse_shortstat(""), None);
    assert_eq!(crate::git::parse_shortstat("\n"), None);
    assert_eq!(
        crate::git::parse_shortstat(" 3 files changed, 2 insertions(+), 1 deletion(-)"),
        Some("+2 -1".to_owned())
    );
    assert_eq!(
        crate::git::parse_shortstat(" 1 file changed, 1 insertion(+)"),
        Some("+1".to_owned())
    );
    assert_eq!(
        crate::git::parse_shortstat(" 1 file changed, 3 deletions(-)"),
        Some("-3".to_owned())
    );
}

#[test]
fn m256_status_bar_shows_branch_and_diff() {
    let (_tmp, state) = make_state(2);
    let dir = state.active_tab().location.base_dir().to_path_buf();
    let st = crate::git::GitDirStatus {
        branch: Some("main".to_owned()),
        diff_summary: Some("+2 -1".to_owned()),
        ..Default::default()
    };
    let mut state = state;
    state.git_cache.insert(dir, Some(st));
    let backend = ratatui::backend::TestBackend::new(120, 10);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    let mode = InputMode::default();
    terminal.draw(|f| render(f, &state, &mode, None)).unwrap();
    let buffer = terminal.backend().buffer().clone();
    let all: String = (0..10u16)
        .map(|y| {
            (0..120u16)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        })
        .collect();
    // M118-12：路径标题追加分支（fish 风格）；状态栏不再显示分支。
    assert!(all.contains("(main)"), "路径标题应显示分支: {all}");
    assert!(
        !all.contains("[main +2 -1]"),
        "状态栏不再显示分支摘要: {all}"
    );
}

#[test]
fn m256_long_path_keeps_branch_in_bordered_title() {
    // 长路径 + 边框标题：路径占满标题区时分支 (main) 不得被边框裁掉。
    let tmp = TempDir::new().unwrap();
    let mut dir = tmp.path().to_path_buf();
    for i in 0..3 {
        dir = dir.join(format!("very_long_directory_name_segment_{i}"));
    }
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("f00"), "").unwrap();
    let mut state = AppState::new(Tab::from_physical(&dir, Config::default()).unwrap());
    let st = crate::git::GitDirStatus {
        branch: Some("main".to_owned()),
        ..Default::default()
    };
    state.git_cache.insert(dir, Some(st));
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 10)).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Normal, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let all: String = (0..10u16)
        .map(|y| {
            (0..120u16)
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
        })
        .collect();
    assert!(all.contains("(main)"), "长路径标题应保留分支: {all}");
}

#[test]
fn m256_exec_gitui_conditionally() {
    let (_tmp, mut state) = make_state(1);
    // M48-FIX：非 git 仓库先拒绝（避免 gitui 反复提示建仓库）。
    // M49-5：`:gi` 主命令与 `:gitui` 兼容别名走同一臂。
    let r = exec_command_impl(&mut state, "gi");
    assert!(r.is_err() && r.as_ref().unwrap_err().contains("不在 git 仓库"));
    let r = exec_command_impl(&mut state, "gitui");
    assert!(r.is_err());
    assert!(r.as_ref().unwrap_err().contains("不在 git 仓库"));
}

#[test]
fn m472_filter_marker_follows_git_branch() {
    // 路径行顺序：path (main)  [filter: pattern]——过滤标记在分支之后。
    let (_tmp, mut state) = make_state(2);
    let dir = state.active_tab().location.base_dir().to_path_buf();
    state.git_cache.insert(
        dir,
        Some(crate::git::GitDirStatus {
            branch: Some("main".to_owned()),
            ..Default::default()
        }),
    );
    state.active_tab_mut().filter = Some("*.txt".to_owned());
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 10)).unwrap();
    terminal
        .draw(|frame| render(frame, &state, &InputMode::Normal, None))
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    let row: String = (0..60u16).map(|x| buffer[(x, 1)].symbol()).collect();
    let branch_at = row
        .find("(main)")
        .unwrap_or_else(|| panic!("缺分支标记: {row}"));
    let filter_at = row
        .find("[filter:")
        .unwrap_or_else(|| panic!("缺过滤标记: {row}"));
    assert!(branch_at < filter_at, "过滤标记应排在分支之后: {row}");
}

#[test]
fn m945_app_error_classifies_git_failures() {
    use crate::state::{AppError, AppErrorKind};
    let e = AppError::from_git("permission denied");
    assert_eq!(e.kind, AppErrorKind::NeedsPrivilege);
    assert!(e.render().contains("提权"));
    let e = AppError::from_git("connection timeout");
    assert_eq!(e.kind, AppErrorKind::Retryable);
    assert!(e.render().contains("重试"));
}

#[test]
fn m1101_directory_git_aggregate_count_from_existing_status() {
    let raw = b" M dir/a.txt\0?? dir/b.txt\0 M other.txt\0";
    let status = crate::git::parse_status("", raw);
    assert!(status.entries.contains_key("dir"), "目录条目应有聚合状态");
    assert_eq!(
        status.child_counts.get("dir"),
        Some(&2),
        "只按首段聚合，无递归查询"
    );
    assert_eq!(status.child_counts.get("other.txt"), Some(&1));
    let span = crate::app::render::git_dir_status_span(crate::git::GitStatus::Modified, 2);
    assert_eq!(span.content.as_ref(), "M2 ");
    assert_eq!(
        crate::app::render::git_dir_status_span(crate::git::GitStatus::Modified, 1)
            .content
            .as_ref(),
        "M  "
    );
}

#[test]
fn contract4_digit_accumulate() {
    // CONTRACT-4：S2 数字键累计 count；'0' 不累计；非数字不累计。
    let mut c = cmd_comp(&["a", "b", "c", "d", "e", "f", "g"]);
    c.accumulate_digit('1');
    assert_eq!(c.count, 1);
    c.accumulate_digit('2');
    assert_eq!(c.count, 12); // 1*10+2
    c.accumulate_digit('3');
    assert_eq!(c.count, 123);
    // saturating_mul 溢出保护（count 足够大）。
    c.count = usize::MAX / 10;
    c.accumulate_digit('9');
    assert!(c.count >= usize::MAX / 10);
}
