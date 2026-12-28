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
fn docker_ui_15_default_sort_inherits_directory_and_no_persistence() {
    use crate::app::docker_ui::{docker_default_sort_from_spec, docker_default_sort_from_tab};
    use crate::app::handle_docker_load_result;
    use crate::remote::docker::{DockerListMode, DockerLoadOutcome};
    use crate::tab::{SortField, SortSpec};

    // 映射表与缺省 name↑。
    let map =
        |field: SortField, desc| docker_default_sort_from_spec(Some(SortSpec { field, desc }));
    assert_eq!(
        map(SortField::Name, false),
        DockerSortSpec {
            field: DockerSortField::Name,
            desc: false
        }
    );
    assert_eq!(
        map(SortField::Natural, true),
        DockerSortSpec {
            field: DockerSortField::Name,
            desc: true
        }
    );
    assert_eq!(
        map(SortField::Mtime, true),
        DockerSortSpec {
            field: DockerSortField::Created,
            desc: true
        }
    );
    assert_eq!(
        map(SortField::Size, false),
        DockerSortSpec {
            field: DockerSortField::Size,
            desc: false
        }
    );
    assert_eq!(
        map(SortField::Ext, true),
        DockerSortSpec {
            field: DockerSortField::Image,
            desc: true
        }
    );
    assert_eq!(
        docker_default_sort_from_spec(None),
        DockerSortSpec {
            field: DockerSortField::Name,
            desc: false
        }
    );

    let tmp = TempDir::new().unwrap();
    let mut state = crate::state::AppState::new(
        crate::tab::Tab::from_physical(tmp.path(), Config::default()).unwrap(),
    );
    // 焦点目录按 ext 降序 → 容器加载按镜像名降序。
    state.active_tab_mut().apply_sort_focused(
        vec![SortSpec {
            field: SortField::Ext,
            desc: true,
        }],
        Config::default(),
    );
    assert_eq!(
        docker_default_sort_from_tab(state.active_tab()),
        DockerSortSpec {
            field: DockerSortField::Image,
            desc: true
        }
    );
    let containers = vec![
        docker_container("a", "nginx:1", 300, Some(30)),
        docker_container("b", "alpine:3", 100, None),
        docker_container("c", "redis:7", 200, Some(10)),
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
    assert_eq!(order, vec!["c", "a", "b"], "应按镜像名降序加载");
    assert_eq!(list.sort.unwrap().field, DockerSortField::Image);

    // `docker_return` 会话内保留本次排序（不做持久化）。
    let saved_sort = list.sort;
    let res = crate::app::exec::docker_attach_from_list(&mut state, "c", list);
    assert!(res.contains("docker:"));
    assert_eq!(
        state
            .active_tab()
            .docker_return
            .as_ref()
            .and_then(|r| r.sort),
        saved_sort
    );

    // 重新加载以当时焦点目录排序为准（清空目录排序后回 name↑）。
    state.active_tab_mut().sort = None;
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
    assert_eq!(
        list.containers[0].name, "a",
        "重新加载继承当时目录默认 name↑"
    );
    assert_eq!(list.sort.unwrap().field, DockerSortField::Name);

    // `merge` 保持常规组在前、sudo 组在后，各组内按继承排序。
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
