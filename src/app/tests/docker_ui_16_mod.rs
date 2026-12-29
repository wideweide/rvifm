//! DOCKER-UI-16：容器名称/镜像名层次与停止态亮度回归。

use super::*;
use crate::app::docker_ui::DockerListState;
use crate::app::render::render;
use crate::app::tests::docker_ui_14_mod::docker_container;
use ratatui::style::{Color, Modifier};

fn render_buffer(
    state: &crate::state::AppState,
    mode: &crate::app::InputMode,
    w: u16,
    h: u16,
) -> ratatui::buffer::Buffer {
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
    t.draw(|frame| render(frame, state, mode, None)).unwrap();
    t.backend().buffer().clone()
}

fn row_text(b: &ratatui::buffer::Buffer, y: u16, w: u16) -> String {
    (0..w).map(|x| b[(x, y)].symbol()).collect()
}

#[test]
fn docker_ui_17_name_image_and_stopped_color_hierarchy() {
    let _guard = crate::theme::TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::theme::reset_active();
    let tmp = TempDir::new().unwrap();
    let state = crate::state::AppState::new(
        crate::tab::Tab::from_physical(tmp.path(), Config::default()).unwrap(),
    );
    let mut running = docker_container("alpha", "nginx:1", 300, Some(30));
    running.run_state = crate::remote::docker::ContainerRunState::Running;
    let mut stopped = docker_container("beta", "redis:7", 100, Some(10));
    stopped.run_state = crate::remote::docker::ContainerRunState::Stopped;
    stopped.status = "Exited".to_owned();

    let mut list = DockerListState::new(vec![running.clone(), stopped.clone()]);
    list.sort = None; // 顺序即 running、stopped（cursor 在 running 行）。
    let b = render_buffer(
        &state,
        &crate::app::InputMode::DockerSelect(list.clone()),
        100,
        10,
    );
    // 焦点行 y=1 是 running，y=2 是 stopped（未选中）。
    let running_row = row_text(&b, 2, 100);
    let stopped_row = row_text(&b, 3, 100);
    assert!(running_row.contains("alpha (nginx:1)"), "{running_row}");
    assert!(stopped_row.contains("beta (redis:7)"), "{stopped_row}");

    let col = |row: &str, needle: &str| -> u16 {
        use unicode_width::UnicodeWidthStr;
        let idx = row.find(needle).expect(needle);
        row[..idx].width() as u16
    };
    // 未选中的 stopped 行：容器名低亮度灰（Gray）、镜像名 DarkGray（较旧版提亮一档）。
    let stopped_name = b[(col(&stopped_row, "beta"), 3)].clone();
    let stopped_image = b[(col(&stopped_row, "(redis:7)"), 3)].clone();
    assert!(
        stopped_name.fg == Color::Gray && !stopped_name.modifier.contains(Modifier::DIM),
        "停止容器名称应为低亮度灰且不叠 DIM: {:?}",
        stopped_name
    );
    assert!(
        stopped_image.fg == Color::DarkGray && !stopped_image.modifier.contains(Modifier::DIM),
        "镜像名灰度调高一档: {:?}",
        stopped_image
    );

    // 运行行（cursor=0，反显）：名称 BOLD 不硬编码暗前景、镜像名仅 DIM 保对比度。
    let running_name = b[(col(&running_row, "alpha"), 2)].clone();
    let running_image = b[(col(&running_row, "(nginx:1)"), 2)].clone();
    assert!(
        running_name.modifier.contains(Modifier::BOLD)
            && !running_name.modifier.contains(Modifier::DIM),
        "运行中容器名应加粗醒目: {:?}",
        running_name
    );
    assert!(
        running_image.modifier.contains(Modifier::DIM) && running_image.fg != Color::DarkGray,
        "焦点反显下镜像名仅 DIM 保对比度: {:?}",
        running_image
    );

    // `/` 搜索仍高亮镜像名匹配片段。
    let mut search = list.clone();
    search.search = crate::app::docker_ui::DockerSearchState::Input {
        query: "redis".to_owned(),
    };
    search.cursor = 1;
    let b = render_buffer(
        &state,
        &crate::app::InputMode::DockerSelect(search),
        100,
        10,
    );
    let row = row_text(&b, 3, 100);
    let hit = b[(col(&row, "redis"), 3)].clone();
    assert!(
        hit.bg == Color::Rgb(255, 165, 0) || hit.bg == Color::LightYellow,
        "搜索匹配仍应高亮（CurSearch/Search）: {row}"
    );
}
