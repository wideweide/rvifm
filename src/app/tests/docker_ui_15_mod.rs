//! DOCKER-UI-15：容器列表状态栏右段与加载默认排序继承回归。

use super::*;
use crate::app::docker_ui::{DockerListState, DockerSortField, DockerSortSpec};
use crate::app::render::render;
use crate::app::tests::docker_ui_14_mod::docker_container;

fn statusline_row(
    state: &crate::state::AppState,
    mode: &crate::app::InputMode,
    w: u16,
    h: u16,
) -> String {
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
    t.draw(|frame| render(frame, state, mode, None)).unwrap();
    let b = t.backend().buffer();
    (0..w).map(|x| b[(x, h - 1)].symbol()).collect()
}

#[test]
fn docker_ui_15_statusline_shows_container_info_and_sort() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("underlying_dir_note.txt"), "x").unwrap();
    let state = crate::state::AppState::new(
        crate::tab::Tab::from_physical(tmp.path(), Config::default()).unwrap(),
    );
    let list = DockerListState::new(vec![
        docker_container("alpha", "nginx:1.0", 86_400, Some(2048)),
        docker_container("beta", "alpine:3", 100, Some(1024)),
    ]);
    let mode = crate::app::InputMode::DockerSelect(list.clone());
    let row = statusline_row(&state, &mode, 120, 12);
    assert!(row.contains("DOCKER NORMAL"), "{row}");
    assert!(
        row.contains("alpha (nginx:1.0)"),
        "应显示当前容器名与镜像: {row}"
    );
    assert!(
        row.contains("2.0K") || row.contains("2048B"),
        "应显示 SizeRw: {row}"
    );
    assert!(row.contains("name↑ 1/2"), "应显示容器排序与位置: {row}");
    assert!(
        !row.contains("underlying_dir_note.txt") && !row.contains("rw-r--r--"),
        "不得泄漏加载前目录列表信息: {row}"
    );

    // 显式排序（image↓）与空过滤结果。
    let mut sorted = list.clone();
    sorted.sort = Some(DockerSortSpec {
        field: DockerSortField::Image,
        desc: true,
    });
    let row = statusline_row(
        &state,
        &crate::app::InputMode::DockerSelect(sorted.clone()),
        120,
        12,
    );
    assert!(row.contains("image↓ 1/2"), "应反映当前容器排序: {row}");

    sorted.search = crate::app::docker_ui::DockerSearchState::FilterInput {
        query: "nomatch".to_owned(),
    };
    sorted.clamp_cursor();
    let row = statusline_row(
        &state,
        &crate::app::InputMode::DockerSelect(sorted),
        120,
        12,
    );
    assert!(row.contains("DOCKER FILTER"), "{row}");
    assert!(row.contains("image↓ 0/0"), "空结果仅显示排序与 0/0: {row}");
}
