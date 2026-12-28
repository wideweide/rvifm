//! DOCKER-UI-14：容器排序（S）、操作键位（ds/dr/R）与确认弹窗不隐藏列表回归。

use super::*;
use crate::app::docker_ui::{DockerConfirmAction, DockerListState};
use crate::app::render::render;
use crate::remote::docker::{ContainerRunState, ContainerSource, DockerContainer};

pub(crate) fn docker_container(
    name: &str,
    image: &str,
    created: i64,
    size_rw: Option<i64>,
) -> DockerContainer {
    DockerContainer {
        name: name.to_owned(),
        id: format!("{name}0123456789abcdef"),
        status: "running".to_owned(),
        image: image.to_owned(),
        created,
        size_rw,
        run_state: ContainerRunState::Running,
        source: ContainerSource::Regular,
    }
}

pub(crate) fn render_docker(
    state: &crate::state::AppState,
    mode: &crate::app::InputMode,
    w: u16,
    h: u16,
) -> String {
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
    t.draw(|frame| render(frame, state, mode, None)).unwrap();
    let b = t.backend().buffer();
    (0..h)
        .map(|y| (0..w).map(|x| b[(x, y)].symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn docker_ui_14_confirm_keeps_container_list_visible() {
    let tmp = TempDir::new().unwrap();
    let state = crate::state::AppState::new(
        crate::tab::Tab::from_physical(tmp.path(), Config::default()).unwrap(),
    );
    let containers = vec![
        docker_container("alpha", "nginx:1.0", 100, Some(10)),
        docker_container("beta", "redis:7", 200, Some(20)),
        docker_container("gamma", "alpine:3", 300, Some(30)),
    ];
    let list = DockerListState::new(containers.clone());
    let select_all = render_docker(
        &state,
        &crate::app::InputMode::DockerSelect(list.clone()),
        100,
        22,
    );
    assert!(select_all.contains("docker://"), "{select_all}");
    assert!(select_all.contains("alpha"), "{select_all}");

    for action in [
        DockerConfirmAction::StopDelete,
        DockerConfirmAction::Stop,
        DockerConfirmAction::Restart,
    ] {
        let confirm = crate::app::InputMode::DockerConfirm {
            action,
            container: containers[0].clone(),
            state: list.clone(),
        };
        let all = render_docker(&state, &confirm, 100, 22);
        assert!(
            all.contains("docker://"),
            "确认弹窗应保留容器列表标题: {all}"
        );
        assert!(
            all.lines().take(6).any(|l| l.contains("alpha")),
            "弹窗上方应仍可见容器列表: {all}"
        );
        let compact: String = all.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            compact.contains("确认") && compact.contains("取消"),
            "确认弹窗按钮应可见: {all}"
        );
    }
}
