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

#[test]
fn external_title_2_generic_inference_and_truncation() {
    use crate::app::exec::infer_external_title;
    let dir = std::path::Path::new("/home/dlt/Source/rvifm");
    assert_eq!(infer_external_title("opencode", dir), "opencode-rvifm");
    assert_eq!(
        infer_external_title("vim src/main/resources/templates/yzw-login.html", dir),
        "vim-yzw-login.html"
    );
    assert_eq!(infer_external_title("sh -c 'pi'", dir), "pi-rvifm");
    assert_eq!(
        infer_external_title("FOO=1 sudo -n docker ps", dir),
        "docker-rvifm"
    );
    let long = infer_external_title(
        "opencode /very/long/path/with/many/segments/that/exceeds/the/window/title/limit/file.txt",
        dir,
    );
    assert!(long.chars().count() <= 40, "{long}");
    assert!(long.starts_with("opencode-"), "{long}");
}

#[test]
fn external_title_2_git_tui_title_uses_git_root_basename() {
    let tmp = tempfile::TempDir::new().unwrap();
    let root = tmp.path().join("yzw");
    let nested = root.join("docs/docs/ops");
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::create_dir_all(&nested).unwrap();
    assert_eq!(
        crate::app::exec::git_tui_title("ziggity", &nested),
        "ziggity-yzw",
        "gi 标题应取 git 根 basename 而非当前子目录"
    );
    let long_root = tmp
        .path()
        .join("very-long-repository-name-that-exceeds-the-window-title-limit");
    std::fs::create_dir_all(long_root.join(".git")).unwrap();
    let long = crate::app::exec::git_tui_title("ziggity", &long_root);
    assert!(long.starts_with("ziggity-"), "{long}");
    assert!(long.chars().count() <= 40, "{long}");
    // 非 git 仓库回退起点目录 basename
    let plain = tmp.path().join("plain-dir");
    std::fs::create_dir_all(&plain).unwrap();
    assert_eq!(
        crate::app::exec::git_tui_title("ziggity", &plain),
        "ziggity-plain-dir"
    );
}
