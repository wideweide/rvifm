//! EXT-TITLE-1：外部新窗口标题先行参数回归。

#[test]
fn ext_title_1_tmux_screen_title_before_command() {
    let args = crate::app::exec::tmux_window_args_with_title(
        "lazygit",
        std::path::Path::new("/tmp/repo"),
        Some("lazygit"),
    );
    assert_eq!(args[0], "new-window");
    assert_eq!(args[1], "-n");
    assert_eq!(args[2], "lazygit", "标题须在命令前生效");
    assert_eq!(args[3], "-c");
    assert!(args[5].contains("lazygit"));
    let no_title =
        crate::app::exec::tmux_window_args_with_dir("pwd", std::path::Path::new("/tmp/repo"));
    assert_eq!(no_title[1], "-c", "未指定标题时保持原参数形态");
}
