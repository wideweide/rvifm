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

#[test]
fn docker_ui_16_default_name_sort_and_session_return() {
    use crate::app::docker_ui::sort_docker_containers;
    use crate::app::handle_docker_load_result;
    use crate::remote::docker::{DockerListMode, DockerLoadOutcome};
    use crate::tab::{SortField, SortSpec};

    let tmp = TempDir::new().unwrap();
    let mut state = crate::state::AppState::new(
        crate::tab::Tab::from_physical(tmp.path(), Config::default()).unwrap(),
    );
    // 焦点目录按 ext 降序；DOCKER-UI-16 起容器列表不再继承目录排序，固定 name↑。
    state.active_tab_mut().apply_sort_focused(
        vec![SortSpec {
            field: SortField::Ext,
            desc: true,
        }],
        Config::default(),
    );
    let containers = vec![
        docker_container("c", "redis:7", 200, Some(10)),
        docker_container("a", "nginx:1", 300, Some(30)),
        docker_container("b", "alpine:3", 100, None),
    ];
    let mut mode = crate::app::InputMode::Normal;
    let mut msg = None;
    handle_docker_load_result(
        &mut state,
        Ok(DockerLoadOutcome::Ready {
            mode: DockerListMode::Regular,
            containers,
        }),
        &mut mode,
        &mut msg,
    );
    let crate::app::InputMode::DockerSelect(list) = &mode else {
        panic!("应进入 DockerSelect: {mode:?}");
    };
    let order: Vec<&str> = list.containers.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(order, vec!["a", "b", "c"], "默认应按 name↑ 加载");
    assert_eq!(
        list.sort,
        Some(DockerSortSpec {
            field: DockerSortField::Name,
            desc: false
        })
    );

    // 模拟 `S` 改序后 `h` 返回：docker_return 会话内保序（不落盘）。
    let mut sorted = list.clone();
    let user_sort = DockerSortSpec {
        field: DockerSortField::Image,
        desc: true,
    };
    sorted.sort = Some(user_sort);
    sort_docker_containers(&mut sorted.containers, user_sort);
    let res = crate::app::exec::docker_attach_from_list(&mut state, "c", &sorted);
    assert!(res.contains("docker:"));
    assert_eq!(
        state
            .active_tab()
            .docker_return
            .as_ref()
            .and_then(|r| r.sort),
        Some(user_sort)
    );

    // 重新 `:docker` 回到固定默认 name↑。
    handle_docker_load_result(
        &mut state,
        Ok(DockerLoadOutcome::Ready {
            mode: DockerListMode::Regular,
            containers: vec![
                docker_container("z", "nginx:1", 1, None),
                docker_container("a", "alpine:3", 2, None),
            ],
        }),
        &mut mode,
        &mut msg,
    );
    let crate::app::InputMode::DockerSelect(list) = &mode else {
        panic!("应进入 DockerSelect: {mode:?}");
    };
    assert_eq!(list.containers[0].name, "a", "重新加载固定 name↑");
    assert_eq!(list.sort.unwrap().field, DockerSortField::Name);

    // `merge` 保持常规组在前、sudo 组在后，各组内 name↑。
    let mut sudo_a = docker_container("a", "redis:7", 1, None);
    sudo_a.source = crate::remote::docker::ContainerSource::Sudo;
    let mut sudo_z = docker_container("z", "alpine:3", 2, None);
    sudo_z.source = crate::remote::docker::ContainerSource::Sudo;
    handle_docker_load_result(
        &mut state,
        Ok(DockerLoadOutcome::Ready {
            mode: DockerListMode::Merge,
            containers: vec![
                sudo_z.clone(),
                docker_container("m", "busybox:1", 3, None),
                sudo_a.clone(),
                docker_container("b", "alpine:3", 4, None),
            ],
        }),
        &mut mode,
        &mut msg,
    );
    let crate::app::InputMode::DockerSelect(list) = &mode else {
        panic!("应进入 DockerSelect: {mode:?}");
    };
    let order: Vec<(&str, crate::remote::docker::ContainerSource)> = list
        .containers
        .iter()
        .map(|c| (c.name.as_str(), c.source))
        .collect();
    assert_eq!(
        order,
        vec![
            ("b", crate::remote::docker::ContainerSource::Regular),
            ("m", crate::remote::docker::ContainerSource::Regular),
            ("a", crate::remote::docker::ContainerSource::Sudo),
            ("z", crate::remote::docker::ContainerSource::Sudo),
        ],
        "merge 常规在前、sudo 在后，各组内 name↑"
    );
}
