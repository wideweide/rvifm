//! SEARCH-TOKEN-ALL + SEARCH-COUNT-N：全局两级匹配 token 与数字前缀 n/N 回归。

use super::*;

#[test]
fn search_token_all_cur_search_distinct_from_search() {
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    let cur = crate::app::render::query_match_style(true);
    let search = crate::app::render::query_match_style(false);
    assert_ne!(cur.bg, search.bg, "CurSearch 底色须明显区别于 Search");
    assert!(
        cur.add_modifier
            .contains(Modifier::BOLD | Modifier::UNDERLINED)
    );
    assert!(
        !search
            .add_modifier
            .contains(Modifier::BOLD | Modifier::UNDERLINED)
    );
    // 同行多匹配分别计数
    let lines = vec!["docs/A docs/B docs/C".to_owned()];
    assert_eq!(crate::tab::all_match_occurrences(&lines, "docs").len(), 3);
}

#[test]
fn search_count_n_directory_three_steps() {
    let tmp = TempDir::new().unwrap();
    for name in [
        "a_needle.txt",
        "b_other.txt",
        "c_needle.txt",
        "d_needle.txt",
        "e_needle.txt",
    ] {
        fs::write(tmp.path().join(name), "").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let query = "needle".to_owned();
    state.active_tab_mut().search = Some(crate::tab::SearchState {
        query: query.clone(),
    });
    let mut msg = None;
    crate::app::exec::run_search_with_count(&mut state, &mut msg, true, 3);
    let tab = state.active_tab();
    let idx = tab
        .entries
        .iter()
        .position(|e| e.name == "e_needle.txt")
        .unwrap();
    assert_eq!(tab.cursor, idx, "3n 应前进 3 个匹配");
    crate::app::exec::run_search_with_count(&mut state, &mut msg, false, 3);
    let tab = state.active_tab();
    let idx = tab
        .entries
        .iter()
        .position(|e| e.name == "a_needle.txt")
        .unwrap();
    assert_eq!(tab.cursor, idx, "3N 应后退 3 个匹配（环绕）");
}

#[test]
fn search_count_n_live_find_and_docker() {
    let tmp = TempDir::new().unwrap();
    let mut lf = crate::state::LiveFindState::new_find(tmp.path().to_path_buf(), true);
    lf.all = (0..6)
        .map(|i| crate::search::ResultItem {
            path: tmp.path().join(if i % 2 == 0 {
                format!("needle_{i}.txt")
            } else {
                format!("other_{i}.txt")
            }),
            line: None,
            text: String::new(),
            size: 0,
        })
        .collect();
    lf.filtered = (0..lf.all.len()).collect();
    lf.cursor = 0;
    let mut pos = 0;
    for _ in 0..3 {
        pos = lf.find_result_match("needle", pos + 1, true).unwrap();
    }
    assert_eq!(pos, 0, "LiveFind 3n 环绕（0→2→4→0）");

    let names: Vec<String> = (0..6)
        .map(|i| {
            if i % 2 == 0 {
                format!("needle_{i}")
            } else {
                format!("other_{i}")
            }
        })
        .collect();
    let containers: Vec<_> = names
        .iter()
        .enumerate()
        .map(|(i, n)| {
            crate::app::tests::docker_ui_14_mod::docker_container(n, "img:1", i as i64, None)
        })
        .collect();
    let list = crate::app::docker_ui::DockerListState::new(containers);
    let mut pos = 0usize;
    for _ in 0..3 {
        pos = list.find_search_match("needle", pos + 1, true).unwrap();
    }
    assert_eq!(pos, 0, "Docker 列表 3n 环绕（0→2→4→0）");
}
