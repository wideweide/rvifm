//! DOCKER-UI-14：容器排序（S）、操作键位（ds/dr/R）与确认弹窗不隐藏列表回归。

use super::*;
use crate::app::docker_ui::{
    DOCKER_SORT_FIELDS, DockerConfirmAction, DockerListState, DockerSortField, DockerSortSpec,
    sort_docker_containers,
};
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

#[test]
fn docker_ui_14_sort_image_ordering() {
    let mut containers = vec![
        docker_container("a", "nginx:1", 300, Some(30)),
        docker_container("b", "alpine:3", 100, None),
        docker_container("c", "redis:7", 200, Some(10)),
    ];
    let names =
        |cs: &[DockerContainer]| -> Vec<String> { cs.iter().map(|c| c.name.clone()).collect() };

    sort_docker_containers(
        &mut containers,
        DockerSortSpec {
            field: DockerSortField::Image,
            desc: false,
        },
    );
    assert_eq!(names(&containers), vec!["b", "a", "c"]);
    sort_docker_containers(
        &mut containers,
        DockerSortSpec {
            field: DockerSortField::Image,
            desc: true,
        },
    );
    assert_eq!(names(&containers), vec!["c", "a", "b"]);
    sort_docker_containers(
        &mut containers,
        DockerSortSpec {
            field: DockerSortField::Name,
            desc: false,
        },
    );
    assert_eq!(names(&containers), vec!["a", "b", "c"]);
    sort_docker_containers(
        &mut containers,
        DockerSortSpec {
            field: DockerSortField::Created,
            desc: false,
        },
    );
    assert_eq!(names(&containers), vec!["b", "c", "a"]);
    sort_docker_containers(
        &mut containers,
        DockerSortSpec {
            field: DockerSortField::Size,
            desc: false,
        },
    );
    // None SizeRw 视为 0 → b 最小，其次 c(10)、a(30)。
    assert_eq!(names(&containers), vec!["b", "c", "a"]);
}

#[test]
fn docker_ui_14_sort_dialog_image_field_and_persistence() {
    use crate::app::{DockerSortDialogOutcome, handle_docker_sort_dialog_key};
    let containers = vec![
        docker_container("a", "nginx:1", 300, Some(30)),
        docker_container("b", "alpine:3", 100, None),
        docker_container("c", "redis:7", 200, Some(10)),
    ];
    let mut list = DockerListState::new(containers.clone());
    assert_eq!(DOCKER_SORT_FIELDS.len(), 4);
    assert_eq!(DOCKER_SORT_FIELDS[3].3, DockerSortField::Image);

    // `i`/`e` 直接按镜像名升序应用；`I`/`E` 降序。
    for (ch, desc) in [('i', false), ('e', false), ('I', true), ('E', true)] {
        let mut cursor = 0usize;
        let mut d = false;
        let key = KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE);
        match handle_docker_sort_dialog_key(key, &mut cursor, &mut d) {
            DockerSortDialogOutcome::Apply(spec) => {
                assert_eq!(spec.field, DockerSortField::Image);
                assert_eq!(spec.desc, desc);
                list.apply_sort(spec, 20);
            }
            other => panic!("应应用 image 排序: {other:?}"),
        }
    }
    // 最终 E 降序：redis / nginx / alpine。
    let order: Vec<&str> = list.containers.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(order, vec!["c", "a", "b"]);
    assert_eq!(list.sort.unwrap().field, DockerSortField::Image);

    // 排序在克隆（确认/驻留/预览态共享）、搜索、过滤与操作结果后保持。
    let mut clone = list.clone();
    clone.search = crate::app::docker_ui::DockerSearchState::Input {
        query: "a".to_owned(),
    };
    assert_eq!(clone.sort, list.sort);
    clone.search = crate::app::docker_ui::DockerSearchState::FilterInput {
        query: "*a*".to_owned(),
    };
    assert_eq!(clone.sort, list.sort);
    crate::app::docker_ui::apply_docker_action_result(
        &mut clone,
        DockerConfirmAction::Restart,
        "a",
    );
    assert_eq!(clone.sort, list.sort);

    // 排序对话框渲染：四字段含 (i)mage、不含 extension，且容器列表保持可见。
    let tmp = TempDir::new().unwrap();
    let state = crate::state::AppState::new(
        crate::tab::Tab::from_physical(tmp.path(), Config::default()).unwrap(),
    );
    let mode = crate::app::InputMode::DockerSortDialog {
        cursor: 3,
        desc: true,
        list: DockerListState::new(containers),
    };
    let all = render_docker(&state, &mode, 100, 22);
    assert!(
        all.contains("(i)mage"),
        "排序对话框应显示 image 字段: {all}"
    );
    assert!(!all.contains("(e)xtension"), "不应显示 extension: {all}");
    assert!(
        all.lines().take(6).any(|l| l.contains("a (")),
        "排序弹窗外容器列表应可见: {all}"
    );
}

#[test]
fn docker_ui_14_sort_dialog_key_navigation() {
    use crate::app::docker_ui::docker_d_second_action;
    use crate::app::{DockerSortDialogOutcome, handle_docker_sort_dialog_key};
    // DOCKER-UI-14：`d` 前缀族（dd=停止并删除 / ds=停止 / dr=重启），
    // `S` 不再触发停止，`R` 为重启单键别名。
    assert_eq!(
        docker_d_second_action(KeyCode::Char('d'), false),
        Some(DockerConfirmAction::StopDelete)
    );
    assert_eq!(
        docker_d_second_action(KeyCode::Char('s'), false),
        Some(DockerConfirmAction::Stop)
    );
    assert_eq!(
        docker_d_second_action(KeyCode::Char('r'), false),
        Some(DockerConfirmAction::Restart)
    );
    assert_eq!(docker_d_second_action(KeyCode::Char('S'), false), None);
    assert_eq!(docker_d_second_action(KeyCode::Char('R'), false), None);
    assert_eq!(docker_d_second_action(KeyCode::Char('s'), true), None);

    // `d` 待决前缀在状态栏右段显示。
    let tmp = TempDir::new().unwrap();
    let state = crate::state::AppState::new(
        crate::tab::Tab::from_physical(tmp.path(), Config::default()).unwrap(),
    );
    let input = crate::app::InputState::default();
    let mut list = DockerListState::new(vec![docker_container("a", "nginx:1", 1, None)]);
    list.d_pending = true;
    assert_eq!(
        crate::app::pending_keys_label(&state, &input, &crate::app::InputMode::DockerSelect(list))
            .as_deref(),
        Some("d")
    );

    let mut cursor = 0usize;
    let mut desc = false;
    let key = |code: KeyCode| KeyEvent::new(code, KeyModifiers::NONE);
    assert!(matches!(
        handle_docker_sort_dialog_key(key(KeyCode::Char('j')), &mut cursor, &mut desc),
        DockerSortDialogOutcome::None
    ));
    assert_eq!(cursor, 1);
    assert!(matches!(
        handle_docker_sort_dialog_key(key(KeyCode::Char(' ')), &mut cursor, &mut desc),
        DockerSortDialogOutcome::None
    ));
    assert!(desc);
    assert!(matches!(
        handle_docker_sort_dialog_key(key(KeyCode::Esc), &mut cursor, &mut desc),
        DockerSortDialogOutcome::Close
    ));
}
