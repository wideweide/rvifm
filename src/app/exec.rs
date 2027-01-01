use super::*;

/// M18-2：解析 `:sort` 参数——逗号分隔字段，字段后可跟 asc/desc。
/// 例：`name,size desc`。空参数/未知字段/坏方向返回可读错误。
pub(crate) fn parse_sort_spec(args: &str) -> Result<Vec<crate::tab::SortSpec>, String> {
    let mut specs = Vec::new();
    for token in args.split(',') {
        let token = token.trim();
        if token.is_empty() {
            continue;
        }
        let mut parts = token.split_whitespace();
        let field_name = parts.next().unwrap_or_default();
        let field = match field_name {
            "name" => crate::tab::SortField::Name,
            "mtime" | "time" => crate::tab::SortField::Mtime,
            "size" => crate::tab::SortField::Size,
            "ext" | "extension" => crate::tab::SortField::Ext,
            other => {
                return Err(format!(
                    "sort: 未知字段 `{other}`（可用 name/mtime/size/ext）"
                ));
            }
        };
        let desc = match parts.next() {
            None => false,
            Some("asc") => false,
            Some("desc") => true,
            Some(other) => return Err(format!("sort: 未知方向 `{other}`（可用 asc/desc）")),
        };
        if parts.next().is_some() {
            return Err("sort: 字段后只能跟 asc/desc".to_owned());
        }
        specs.push(crate::tab::SortSpec { field, desc });
    }
    if specs.is_empty() {
        return Err("sort: 缺少字段（如 name,size desc）".to_owned());
    }
    Ok(specs)
}

/// M18-4：tmux 新窗口参数（可测试纯函数）——命令经 sh -c 包裹，
/// 退出后窗口自动关闭。
/// M48-1：新窗口参数——去掉 `-d`（tmux 默认选中新窗口 = 激活），并用
/// `-c <dir>` 指定起始目录为焦点 pane 路径。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn tmux_window_args_with_dir(cmd: &str, dir: &std::path::Path) -> Vec<String> {
    tmux_window_args_with_title(cmd, dir, None)
}

/// EXTERNAL-TITLE-2：通用新窗口标题推断——从命令字符串解析实际程序与目标名，
/// 生成 `<程序>-<目标名>`（过长截断），无需为 opencode/vim/pi 等逐个硬编码。
/// 例：`opencode` → `opencode-<目录名>`；`vim a/b/yzw-login.html` → `vim-yzw-login.html`；
/// `sh -c 'pi'` → `pi-<目录名>`；`sudo -n docker ps` → `docker-<目录名>`。
pub(crate) fn infer_external_title(cmd: &str, dir: &std::path::Path) -> String {
    let mut tokens: Vec<String> = cmd
        .split_whitespace()
        .map(|s| s.trim_matches(|c| c == '\'' || c == '"').to_owned())
        .filter(|s| !s.is_empty())
        .collect();
    // 跳过前导环境变量赋值（FOO=bar）与 sudo 及其选项。
    while tokens
        .first()
        .is_some_and(|t| t.contains('=') && !t.starts_with('-'))
    {
        tokens.remove(0);
    }
    if tokens.first().is_some_and(|t| t == "sudo") {
        tokens.remove(0);
        while tokens.first().is_some_and(|t| t.starts_with('-')) {
            tokens.remove(0);
        }
    }
    // 解开 sh/bash/zsh/fish -c '<inner>' 包装，取内部真实命令。
    if tokens.len() >= 3
        && matches!(tokens[0].as_str(), "sh" | "bash" | "zsh" | "fish" | "dash")
        && tokens[1] == "-c"
    {
        tokens = tokens[2..]
            .join(" ")
            .split_whitespace()
            .map(|s| s.trim_matches(|c| c == '\'' || c == '"').to_owned())
            .filter(|s| !s.is_empty())
            .collect();
    }
    let Some(first) = tokens.first() else {
        let fallback = dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "rvifm".to_owned());
        return clip_external_title(fallback);
    };
    let program = first
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(first)
        .trim_end_matches(".exe")
        .to_owned();
    let target = tokens[1..].iter().find_map(|arg| {
        // 仅路径/文件名形态的参数作为目标名（避免把 `docker ps` 的 `ps` 当文件名）。
        if arg.starts_with('-')
            || arg.contains('=')
            || !(arg.contains('/') || arg.contains('\\') || arg.contains('.'))
        {
            return None;
        }
        std::path::Path::new(arg)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
    });
    let tail = target.unwrap_or_else(|| {
        dir.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    });
    let title = if tail.is_empty() {
        program
    } else {
        format!("{program}-{tail}")
    };
    clip_external_title(title)
}

/// EXTERNAL-TITLE-2 / FIX-GI-TITLE-2：`gi` 标题 `<实际 git TUI>-<git 根 basename>`
/// （过长截断；非 git 仓库回退起点目录 basename）。例：`/home/dlt/Source/yzw/docs/docs/ops`
/// → `ziggity-yzw`。
pub(crate) fn git_tui_title(bin: &str, dir: &std::path::Path) -> String {
    let root = git_root_of(dir).unwrap_or_else(|| dir.to_path_buf());
    let tail = root
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if tail.is_empty() {
        bin.to_owned()
    } else {
        clip_external_title(format!("{bin}-{tail}"))
    }
}

pub(crate) fn clip_external_title(title: String) -> String {
    let chars: Vec<char> = title.chars().collect();
    if chars.len() <= 40 {
        title
    } else {
        chars[..40].iter().collect()
    }
}

/// EXT-TITLE-1：带标题的 tmux 新窗口参数——`-n <title>` 先于 `sh -c` 生效。
pub(crate) fn tmux_window_args_with_title(
    cmd: &str,
    dir: &std::path::Path,
    title: Option<&str>,
) -> Vec<String> {
    let mut args = vec!["new-window".to_owned()];
    if let Some(t) = title {
        args.push("-n".to_owned());
        args.push(t.to_owned());
    }
    args.push("-c".to_owned());
    args.push(dir.to_string_lossy().into_owned());
    args.push(format!("sh -c {}", shell_quote(cmd)));
    args
}

// AUDIT-7：shell_quote 迁往 opener::shell_quote（tmux 窗口命令与 opener
// `%s` 展开共用同一 POSIX 转义），此处 use 引入保持原调用点不变。
use crate::opener::shell_quote;

/// 复用器环境探测（生产路径）。AUDIT-14：测试一律走 `run_external_target_with`
/// 注入，宿主的 `TMUX`/`STY` 不得改变测试结果。
pub(crate) fn detect_mux() -> Option<MuxKind> {
    if std::env::var_os("TMUX").is_some() {
        Some(MuxKind::Tmux)
    } else if std::env::var_os("STY").is_some() {
        Some(MuxKind::Screen)
    } else {
        None
    }
}

/// M48-1：带起始目录的新窗口路由（调用方传入焦点 pane 路径）。
pub(crate) fn run_external_target_with_dir(
    cfg: &config::UiConfig,
    cmd: &str,
    dir: &std::path::Path,
) -> ExternalRun {
    run_external_target_with_and_dir(detect_mux(), cfg, cmd, dir)
}

/// EXT-TITLE-1：带窗口标题的新窗口路由（`gi` 传入探测到的 git TUI 名）。
pub(crate) fn run_external_target_with_dir_title(
    cfg: &config::UiConfig,
    cmd: &str,
    dir: &std::path::Path,
    title: Option<&str>,
) -> ExternalRun {
    run_external_target_with_and_dir_title(detect_mux(), cfg, cmd, dir, title)
}

/// SA1-3：从给定目录向上查找 git 仓库，启动探测到的 git TUI（新窗口优先、标题先行）。
pub(crate) fn git_tui_for_dir(
    ui: &config::UiConfig,
    start_dir: &std::path::Path,
) -> Result<ExternalRun, String> {
    let dir = safe_external_dir(start_dir);
    // M48-FIX：非 git 仓库不得启动 git TUI（避免反复提示非仓库）。
    if git_root_of(&dir).is_none() {
        return Err("gitui: 当前目录不在 git 仓库中".to_owned());
    }
    match crate::git::find_git_tui() {
        Some(bin) => {
            let title = git_tui_title(bin, &dir);
            Ok(run_external_target_with_dir_title(
                ui,
                bin,
                &dir,
                Some(&title),
            ))
        }
        None => {
            Err("gitui: 未找到 git TUI（PATH 探测 gitui / ziggity / lazygit 均失败）".to_owned())
        }
    }
}

/// AUDIT-14：注入复用器形态的判定（`run_external_target` 与测试共用）。
/// 注意：`cfg.terminal_in_new_window=true` 且 mux 有值时会真实 spawn 复用器
/// （输出已静音）；测试只注入会短路到 `CurrentPane` 的组合。
/// M48-FIX：新窗口起始目录必须是真实存在的目录。焦点 pane 指向已被删除/移走的
/// 目录时，`tmux -c <不存在>` 会让新 shell 报 `getcwd() failed`，进而触发其启动
/// 脚本反复报错。逐级回退：焦点目录 → 当前目录 → HOME → 系统临时目录。
pub(crate) fn safe_external_dir(dir: &std::path::Path) -> std::path::PathBuf {
    if dir.is_dir() {
        return dir.to_path_buf();
    }
    if let Ok(cwd) = std::env::current_dir()
        && cwd.is_dir()
    {
        return cwd;
    }
    if let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from)
        && home.is_dir()
    {
        return home;
    }
    std::env::temp_dir()
}

/// AUDIT-14 注入版 + M48-1 起始目录：测试可指定 mux 形态而不受宿主环境影响。
#[allow(unreachable_code)] // cfg(test) 下提前返回，余下生产分支仍参与类型检查
pub(crate) fn run_external_target_with_and_dir(
    mux: Option<MuxKind>,
    cfg: &config::UiConfig,
    cmd: &str,
    dir: &std::path::Path,
) -> ExternalRun {
    run_external_target_with_and_dir_title(mux, cfg, cmd, dir, None)
}

#[allow(unreachable_code)]
fn run_external_target_with_and_dir_title(
    mux: Option<MuxKind>,
    cfg: &config::UiConfig,
    cmd: &str,
    dir: &std::path::Path,
    title: Option<&str>,
) -> ExternalRun {
    // AUDIT-14：单测不真实 spawn 复用器窗口（会改变焦点/IME 全局状态）。
    #[cfg(test)]
    {
        let _ = (mux, cfg, dir, title);
        return ExternalRun::CurrentPane(cmd.to_owned());
    }
    let dir = safe_external_dir(dir);
    let dir = dir.as_path();
    // EXTERNAL-TITLE-2：未显式指定标题时按命令通用推断 <程序>-<目标名>，
    // 先于 shell/fish 启动生效，避免新窗口停留在 "fish" 等通用标题。
    let derived = title
        .map(str::to_owned)
        .unwrap_or_else(|| infer_external_title(cmd, dir));
    let title = Some(derived.as_str());
    if cfg.terminal_in_new_window {
        match mux {
            Some(MuxKind::Tmux) => {
                let out = std::process::Command::new("tmux")
                    .args(tmux_window_args_with_title(cmd, dir, title))
                    // M21-F8 同款：复用器输出不进 TUI/测试输出。
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status();
                return match out {
                    Ok(st) if st.success() => {
                        // `new-window` 不带 `-d` 即选中新窗口；不再额外 select，
                        // 避免目标表达式歧义（`:` 会误选别的窗口/反复触发）。
                        // M51-1：新窗口接管焦点后暂停 rvifm 的全局 IME 强制。
                        crate::ime::suspend_ime();
                        ExternalRun::Multiplexer(String::new())
                    }
                    _ => ExternalRun::CurrentPane(cmd.to_owned()), // 失败回退
                };
            }
            Some(MuxKind::Screen) => {
                // M48-1：screen 新窗口先 cd 到焦点目录，再切到下一个窗口激活。
                let wrapped = format!("cd {} && {cmd}", shell_quote(&dir.to_string_lossy()));
                let out = std::process::Command::new("screen")
                    .args(["-X", "screen", "-t", derived.as_str(), "sh", "-c", &wrapped])
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status();
                return match out {
                    Ok(st) if st.success() => {
                        let _ = std::process::Command::new("screen")
                            .args(["-X", "next"])
                            .stdout(std::process::Stdio::null())
                            .stderr(std::process::Stdio::null())
                            .status();
                        crate::ime::suspend_ime();
                        ExternalRun::Multiplexer(String::new())
                    }
                    _ => ExternalRun::CurrentPane(cmd.to_owned()),
                };
            }
            None => {}
        }
    }
    ExternalRun::CurrentPane(cmd.to_owned())
}

/// M18-4：退出状态 → 状态栏消息（shell 与 :! 共用）。
pub(crate) fn run_external_current_result(
    result: std::io::Result<std::process::ExitStatus>,
) -> Option<String> {
    match result {
        // M58-7：成功也回显返回码，便于判断是否真的执行成功。
        Ok(st) if st.success() => Some("命令完成（返回码 0）".to_owned()),
        Ok(st) => Some(format!(
            "命令退出码: {}",
            st.code()
                .map(|c| c.to_string())
                .unwrap_or_else(|| "信号终止".to_owned())
        )),
        Err(e) => Some(format!("命令执行失败: {e}")),
    }
}

/// EXTERNAL-TITLE-2：当前 pane 执行 `:!` / 外部命令前，由 rvifm 主动设置复用器
/// 窗口标题（`<程序>-<目标名>`），避免依赖 fish 等 shell 的 OSC 标题回写。
/// 单测不触碰宿主 tmux/screen 状态。
fn set_current_pane_title(cmd: &str, dir: &std::path::Path) {
    #[cfg(not(test))]
    {
        let title = infer_external_title(cmd, dir);
        match detect_mux() {
            Some(MuxKind::Tmux) => {
                let _ = std::process::Command::new("tmux")
                    .args(["rename-window", &title])
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status();
            }
            Some(MuxKind::Screen) => {
                let _ = std::process::Command::new("screen")
                    .args(["-X", "title", &title])
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status();
            }
            None => {}
        }
    }
    #[cfg(test)]
    {
        let _ = (cmd, dir);
    }
}

/// AUDIT-7：挂起 TUI 执行外部命令并恢复（`:!` 当前 pane 与 block=true
/// opener 共用）。`ratatui::init()` 重建终端（旧终端随 restore 弃用），
/// 返回新终端与新状态栏消息。
pub(crate) fn suspend_execute(
    cmd: &str,
    dir: &std::path::Path,
    mouse_capture: bool,
) -> (ratatui::DefaultTerminal, Option<String>) {
    set_current_pane_title(cmd, dir);
    ratatui::restore();
    // M118-15：外部命令在焦点栏当前目录执行（此前继承进程启动目录）。
    #[cfg(unix)]
    let result = std::process::Command::new("sh")
        .arg("-c")
        .arg(cmd)
        .current_dir(dir)
        .status();
    #[cfg(windows)]
    let result = std::process::Command::new("cmd")
        .args(["/C", cmd])
        .current_dir(dir)
        .status();
    let terminal = ratatui::init();
    // FEAT-1/M126-5：init 不含鼠标捕获，按 `[ui] mouse_capture` 门控重新启用。
    crate::app::enable_mouse_capture(mouse_capture);
    (terminal, run_external_current_result(result))
}

/// SA1-FOLLOWUP-1：新窗口优先打开 `$EDITOR` 编辑文件；无复用器或启动失败时
/// 回退挂起当前 pane（恢复后保留调用方视图状态）。目录列表 / `o` / `O`/`:find` 共用。
pub(crate) fn edit_file_external(
    path: &std::path::Path,
    ui: &config::UiConfig,
    terminal: &mut ratatui::DefaultTerminal,
) -> Option<String> {
    let editor = editor_name();
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|| safe_external_dir(std::path::Path::new(".")));
    let cmd = format!(
        "{editor} {}",
        crate::opener::shell_quote(&path.to_string_lossy())
    );
    // EXTERNAL-TITLE-2：编辑标题 `<编辑器>-<文件名>`（过长截断）。
    let file_tail = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let title = if file_tail.is_empty() {
        editor.clone()
    } else {
        clip_external_title(format!("{editor}-{file_tail}"))
    };
    match run_external_target_with_dir_title(ui, &cmd, &dir, Some(&title)) {
        ExternalRun::Multiplexer(m) => Some(if m.is_empty() {
            format!("已在新窗口编辑 {}", path.display())
        } else {
            m
        }),
        ExternalRun::CurrentPane(_) => {
            #[cfg(test)]
            {
                let _ = (terminal, path, &editor);
                Some(format!("编辑完成: {}", path.display()))
            }
            #[cfg(not(test))]
            {
                ratatui::restore();
                let result = std::process::Command::new(&editor)
                    .arg(path)
                    .status()
                    .map_err(|e| e.to_string())
                    .and_then(|st| {
                        if st.success() {
                            Ok(())
                        } else {
                            Err(format!("编辑器 {editor} 非零退出（{st}）"))
                        }
                    });
                *terminal = ratatui::init();
                crate::app::enable_mouse_capture(ui.mouse_capture);
                Some(match result {
                    Ok(()) => format!("编辑完成: {}", path.display()),
                    Err(e) => format!("编辑失败: {e}"),
                })
            }
        }
    }
}

/// SA1-FOLLOWUP-1：在给定目录启动 shell（新窗口优先，失败回退当前 pane）。
pub(crate) fn enter_shell_in_dir(
    dir: &std::path::Path,
    ui: &config::UiConfig,
    terminal: &mut ratatui::DefaultTerminal,
) -> Option<String> {
    let dir = safe_external_dir(dir);
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_owned());
    match run_external_target_with_dir(ui, &shell, &dir) {
        ExternalRun::Multiplexer(m) => (!m.is_empty()).then_some(m),
        ExternalRun::CurrentPane(cmd) => {
            let (t, m) = suspend_execute(&cmd, &dir, ui.mouse_capture);
            *terminal = t;
            m
        }
    }
}

/// FEAT-3：当前焦点条目的详情（物理 → fs 元数据；归档成员 →
/// `host:/inner/name` 路径 + 成员索引元数据）。`:file` 与右键菜单同源。
pub(crate) fn current_item_info(state: &AppState) -> Option<(PathBuf, String)> {
    current_item_info_for_tab(state.active_tab())
}

/// FIX-1222：按给定 tab 的焦点 pane 构造当前条目详情（Ctrl-G/右键 Info 共用；
/// 含物理/归档 `host:/inner/path`/远端）。
pub(crate) fn current_item_info_for_tab(tab: &Tab) -> Option<(PathBuf, String)> {
    // M47-4：`:file` 信息取焦点栏条目与位置（原恒取左栏）。
    let item = tab.focused_entries().get(tab.focused_cursor())?;
    let location = if tab.focus == crate::tab::Focus::Right {
        &tab.right.location
    } else {
        &tab.location
    };
    match location {
        Location::Physical(base) => {
            let path = base.join(&item.name);
            Some((path.clone(), file_info_text(&path, &item.name)))
        }
        Location::Archive { host, inner } => {
            let shown = format!(
                "{}:/{}",
                host.display(),
                crate::archive::normalize_inner(inner.to_string_lossy().as_ref())
            );
            let kind = if item.is_dir {
                "目录（归档内）"
            } else {
                "文件（归档内）"
            };
            let modified = if item.mtime == 0 {
                "-".to_owned()
            } else {
                crate::tab::format_mtime(item.mtime)
            };
            let text = [
                format!("名称: {}", item.name),
                format!("类型: {kind}"),
                format!("大小: {}", crate::tab::format_size(item.size)),
                format!("修改时间: {modified}"),
                "权限: -".to_owned(),
                format!("路径: {}/{}", shown.trim_end_matches('/'), item.name),
            ]
            .join("\n");
            Some((host.clone(), text))
        }
        Location::Remote { remote, path } => {
            // M19-2：远端成员信息（元数据取自条目列表，无 fs 权限位）。
            let shown = format!("{}:{}", remote, path.to_string_lossy().replace('\\', "/"));
            let kind = if item.is_dir {
                "目录（远端）"
            } else {
                "文件（远端）"
            };
            let modified = if item.mtime == 0 {
                "-".to_owned()
            } else {
                crate::tab::format_mtime(item.mtime)
            };
            let text = [
                format!("名称: {}", item.name),
                format!("类型: {kind}"),
                format!("大小: {}", crate::tab::format_size(item.size)),
                format!("修改时间: {modified}"),
                "权限: -".to_owned(),
                format!("路径: {}/{}", shown.trim_end_matches('/'), item.name),
            ]
            .join("\n");
            Some((PathBuf::from("/"), text))
        }
    }
}

/// M16 NAV-2：历史菜单导航——落到历史第 idx 条（作为新导航，截断
/// forward）；当前位置提示。
pub(crate) fn history_menu_nav(state: &mut AppState, idx: usize, msg: &mut Option<String>) {
    let cfg = state.config.clone();
    let (target, cur) = {
        let tab = state.active_tab();
        (
            tab.focused_history().get(idx).cloned(),
            tab.focused_hist_pos(),
        )
    };
    let Some(target) = target else {
        *msg = Some("无效的历史条目".to_owned());
        return;
    };
    if idx == cur {
        *msg = Some("已在当前位置".to_owned());
        return;
    }
    if let Err(e) = state.active_tab_mut().navigate_focused_to(target, cfg) {
        *msg = Some(format!("导航失败: {e}"));
        return;
    }
    *msg = None;
}

/// FEAT-3：执行菜单动作（作用于当前光标条目 = 右键聚焦项）。
pub(crate) fn run_context_menu_action(
    state: &mut AppState,
    action: usize,
    msg: &mut Option<String>,
) -> ContextMenuOutcome {
    match action {
        0 => {
            // Open：目录/归档进入，文件走系统 opener（与 l/Enter 同链）。
            open_selected(state, msg);
            ContextMenuOutcome::Close
        }
        1 => match current_item_info(state) {
            Some((path, text)) => ContextMenuOutcome::Info { path, text },
            None => {
                *msg = Some("无选中条目".to_owned());
                ContextMenuOutcome::Close
            }
        },
        2 | 3 => {
            // Copy / Move：目标 = 另一 pane 所在目录（vifm 双栏约定）。
            let other_dir = {
                let tab = state.active_tab();
                let other = if tab.focus == crate::tab::Focus::Right {
                    &tab.location
                } else {
                    &tab.right.location
                };
                match other {
                    Location::Physical(p) => Some(p.clone()),
                    Location::Archive { .. } | Location::Remote { .. } => None,
                }
            };
            let Some(other_dir) = other_dir else {
                *msg = Some("目标 pane 在归档视图（无物理目录）".to_owned());
                return ContextMenuOutcome::Close;
            };
            let tab = state.active_tab();
            // RCLICK-UX：源条目取焦点栏（菜单可从左/右栏打开）。
            let location = tab.focused_location();
            let is_physical = matches!(location, Location::Physical(_));
            let path = if is_physical {
                tab.focused_entries()
                    .get(tab.focused_cursor())
                    .map(|item| location.base_dir().join(&item.name))
            } else {
                None
            };
            let Some(path) = path else {
                *msg = Some("无选中条目".to_owned());
                return ContextMenuOutcome::Close;
            };
            let result = if action == 3 {
                ops::move_to(state.active, &path, &other_dir)
            } else {
                ops::copy_to(state.active, &path, &other_dir)
            };
            match result {
                Ok(op) => {
                    state.undo_stack.push(op);
                    // RCLICK-UX-2：完成后聚焦目标栏并高亮目标条目（契约见
                    // SPEC FEAT-3 / VIEW-CONTRACT §10）。目标 = 对侧 pane。
                    let dest_right = state.active_tab().focus == crate::tab::Focus::Left;
                    let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
                    {
                        let tab = state.active_tab_mut();
                        tab.focus = if dest_right {
                            crate::tab::Focus::Right
                        } else {
                            crate::tab::Focus::Left
                        };
                        if let Some(name) = name {
                            if dest_right {
                                tab.right.pending_focus_name = Some(name);
                            } else {
                                tab.pending_focus_name = Some(name);
                            }
                        }
                    }
                    refresh_tab_panes(state, state.active);
                    *msg = Some(format!(
                        "{} 1 item to {}",
                        if action == 3 { "Moved" } else { "Copied" },
                        other_dir.display()
                    ));
                }
                Err(e) => *msg = Some(format!("失败: {e}")),
            }
            ContextMenuOutcome::Close
        }
        4 => ContextMenuOutcome::RenamePrefill {
            line: "rename ".to_owned(),
        },
        _ => {
            // Delete：走 dd 的确认流程（应用内暂存，u 可逆）。
            let tab = state.active_tab();
            if let (Location::Physical(base), Some(item)) = (
                tab.focused_location(),
                tab.focused_entries().get(tab.focused_cursor()),
            ) {
                ContextMenuOutcome::Delete {
                    path: base.join(&item.name),
                }
            } else {
                *msg = Some("无选中条目".to_owned());
                ContextMenuOutcome::Close
            }
        }
    }
}

/// 测试兼容包装：沿用 `Ok(true)` = 退出的旧契约（丢弃提示）。
#[cfg(test)]
pub(crate) fn exec_command(state: &mut AppState, line: &str) -> Result<bool, String> {
    exec_command_impl(state, line).map(|o| matches!(o, ExecOutcome::Quit))
}

// ── M19-2：远端会话导航 ──────────────────────────────────────────────

/// M23-11：git 仓库根目录探测——从 dir 逐级向上找 .git（目录或文件，
/// worktree 的 .git 是文件）；非仓库返回 None。
pub(crate) fn git_root_of(dir: &std::path::Path) -> Option<std::path::PathBuf> {
    let mut cur = normalize_lexical(dir);
    loop {
        if cur.join(".git").exists() {
            return Some(cur);
        }
        cur = cur.parent()?.to_path_buf();
    }
}

/// M23-11：命令模板变量替换——%d 焦点 pane 目录、%f 光标文件名、
/// %F 光标完整路径、%D 对侧 pane 目录、%g git 仓库根（非仓库为空）。
/// %g 为空时返回 Err（git 相关命令不执行，提示不是 git 仓库）。
pub(crate) fn substitute_vars(template: &str, state: &AppState) -> Result<String, String> {
    let tab = state.active_tab();
    // M47-4：%d/%f/%F 均取焦点 pane（原 %d/%F 恒写左栏）。
    let focus_dir = tab.focus_base().to_path_buf();
    let other_dir = opposite_physical_base(state);
    let cursor_name = tab
        .focused_entries()
        .get(tab.focused_cursor())
        .map(|i| i.name.as_str())
        .unwrap_or("");
    let cursor_path = focus_dir.join(cursor_name);
    let sep = std::path::MAIN_SEPARATOR_STR;
    let g = git_root_of(&focus_dir)
        .map(|p| p.to_string_lossy().replace(sep, "/"))
        .unwrap_or_default();
    // M50-5：配置开启时变量展开值自动加双引号（默认关闭，对齐 vifm 裸变量）。
    let quote = |s: &str| -> String {
        if state.config.command.quote_expansion {
            format!("\"{}\"", s.replace('"', "\\\""))
        } else {
            s.to_owned()
        }
    };
    // M123：`%"x` 变体无论配置如何都强制加双引号。
    let force_quote = |s: &str| -> String { format!("\"{}\"", s.replace('"', "\\\"")) };
    let focus_dir_s = focus_dir.to_string_lossy().replace(sep, "/");
    let cursor_path_s = cursor_path.to_string_lossy().replace(sep, "/");
    let other_dir_s = other_dir.to_string_lossy().replace(sep, "/");
    let out = template
        .replace("%\"D", &force_quote(&other_dir_s))
        .replace("%\"F", &force_quote(&cursor_path_s))
        .replace("%\"d", &force_quote(&focus_dir_s))
        .replace("%\"f", &force_quote(cursor_name))
        .replace("%d", &quote(&focus_dir_s))
        .replace("%f", &quote(cursor_name))
        .replace("%F", &quote(&cursor_path_s))
        .replace("%D", &quote(&other_dir_s))
        .replace("%g", &quote(&g));
    if template.contains("%g") && g.is_empty() {
        return Err("不是 git 仓库".to_owned());
    }
    Ok(out)
}

/// M23-11：执行自定义命令（Action::RunCommand）——模板替换 → M18-4 分流。
pub(crate) fn run_user_command(
    state: &mut AppState,
    index: usize,
    msg: &mut Option<String>,
) -> Outcome {
    let commands = config::keymap_commands();
    let Some(tpl) = commands.get(index) else {
        *msg = Some("自定义命令索引越界".to_owned());
        return Outcome::Continue;
    };
    let cmd = match substitute_vars(tpl, state) {
        Ok(c) => c,
        Err(e) => {
            *msg = Some(e);
            return Outcome::Continue;
        }
    };
    let ui = state.config.ui.clone();
    let run_dir = state.active_tab().focus_base().to_path_buf();
    match run_external_target_with_dir(&ui, &cmd, &run_dir) {
        ExternalRun::Multiplexer(m) => {
            if !m.is_empty() {
                *msg = Some(m);
            }
            Outcome::Continue
        }
        ExternalRun::CurrentPane(cmd) => Outcome::RunUserCommand { cmd },
    }
}

/// M23-10：OSC52 剪贴板序列（`ESC]52;c;<base64>BEL`；零依赖）。
pub(crate) fn osc52_sequence(text: &str) -> String {
    use base64ct::Encoding as _;
    format!(
        "\x1b]52;c;{}\x07",
        base64ct::Base64::encode_string(text.as_bytes())
    )
}

/// M126-6：平台剪贴板命令回退清单（按序 best-effort）。
pub(crate) fn clipboard_fallback_programs() -> &'static [(&'static str, &'static [&'static str])] {
    &[
        ("wl-copy", &[]),
        ("xclip", &["-selection", "clipboard"]),
        ("pbcopy", &[]),
        ("clip", &[]),
    ]
}

/// M126-6：复制文本到剪贴板——OSC52 优先；stdout 非 tty（重定向/管道，
/// 序列无法送达终端）时或写失败时，回退平台剪贴板命令（wl-copy/xclip
/// -selection clipboard/pbcopy/clip，均 best-effort）。全部失败返回 false，
/// 状态栏可读提示由调用方给出。测试下不写 stdout、不起子进程。
pub(crate) fn copy_to_clipboard(text: &str) -> bool {
    #[cfg(test)]
    {
        let _ = osc52_sequence(text); // 保持序列路径可达（dead-code 抑制）
        true
    }
    #[cfg(not(test))]
    {
        use std::io::IsTerminal as _;
        use std::io::Write as _;
        let osc_plausible = std::io::stdout().is_terminal();
        if osc_plausible {
            let ok = std::io::stdout()
                .write_all(osc52_sequence(text).as_bytes())
                .and_then(|_| std::io::stdout().flush())
                .is_ok();
            if ok {
                return true;
            }
        }
        clipboard_fallback_programs().iter().any(|(program, args)| {
            let Ok(mut child) = std::process::Command::new(program)
                .args(*args)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
            else {
                return false;
            };
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            matches!(child.wait(), Ok(st) if st.success())
        })
    }
}

/// YANK-ALIGN-2：把本地路径转成 `file://` URI（最小百分号编码，非 ASCII
/// 字节按 UTF-8 逐字节转义），供 `text/uri-list` 剪贴板使用。
pub(crate) fn file_uri(path: &std::path::Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let raw = if raw.starts_with('/') {
        raw
    } else {
        format!("/{raw}")
    };
    let mut out = String::from("file://");
    for b in raw.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'.' | b'_' | b'~' | b':' | b'@')
        {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// YANK-ALIGN-2：复制**文件对象**到系统剪贴板（`text/uri-list`），使其它
/// 文件管理器可右键/ctrl-v 粘贴文件本体（对齐 vifmrc 的 yc）。OSC52 无法
/// 承载文件对象，直接走平台剪贴板命令；全部失败时降级为纯 URI 文本。
pub(crate) fn copy_file_objects_to_clipboard(paths: &[std::path::PathBuf]) -> bool {
    #[cfg(test)]
    {
        let _ = paths.iter().map(|p| file_uri(p)).collect::<Vec<_>>();
        true
    }
    #[cfg(not(test))]
    {
        use std::io::Write as _;
        if paths.is_empty() {
            return false;
        }
        let payload = format!(
            "{}\r\n",
            paths
                .iter()
                .map(|p| file_uri(p))
                .collect::<Vec<_>>()
                .join("\r\n")
        );
        let programs: &[(&str, &[&str])] = &[
            ("wl-copy", &["-t", "text/uri-list"]),
            ("xclip", &["-selection", "clipboard", "-t", "text/uri-list"]),
        ];
        for (program, args) in programs {
            let Ok(mut child) = std::process::Command::new(program)
                .args(*args)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
            else {
                continue;
            };
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(payload.as_bytes());
            }
            if matches!(child.wait(), Ok(st) if st.success()) {
                return true;
            }
        }
        copy_to_clipboard(&payload)
    }
}

/// M37-1：符号模式解析（[ugoa]*[+-=][rwxXst] 简易单段形态）——
/// 返回结果八进制 mode。基础 `cur` 为当前文件 mode。
/// POSIX only（调用点均在 cfg(unix) 块内；Windows 下不编译避免 dead-code）。
#[cfg(unix)]
fn parse_symbolic_mode(spec: &str, cur: u32) -> Option<u32> {
    // 解析 [ugoa]* 前缀（缺省 = a）。
    let (targets, rest) = {
        let mut t = 0u32;
        let mut rest = spec;
        loop {
            match rest.chars().next() {
                Some('u') => {
                    t |= 0o400 | 0o200 | 0o100;
                    rest = &rest[1..];
                }
                Some('g') => {
                    t |= 0o40 | 0o20 | 0o10;
                    rest = &rest[1..];
                }
                Some('o') => {
                    t |= 0o4 | 0o2 | 0o1;
                    rest = &rest[1..];
                }
                Some('a') => {
                    t |= 0o777;
                    rest = &rest[1..];
                }
                _ => break,
            }
        }
        if t == 0 {
            t = 0o777;
        }
        (t, rest)
    };
    let (op, perms_str) = match rest.chars().next()? {
        c @ ('+' | '-' | '=') => (c, &rest[1..]),
        _ => return None,
    };
    let mut perms = 0u32;
    for c in perms_str.chars() {
        match c {
            'r' => perms |= 0o444,
            'w' => perms |= 0o222,
            'x' | 'X' => perms |= 0o111,
            _ => return None,
        }
    }
    Some(match op {
        '+' => cur | (perms & targets),
        '-' => cur & !(perms & targets),
        '=' => (cur & !targets) | (perms & targets),
        _ => cur,
    })
}

/// M37-1：chmod 目标路径（光标条目 base 拼接）。POSIX only（同上）。
#[cfg(unix)]
fn base_dir_for_chmod(state: &AppState, name: &str) -> PathBuf {
    state.active_tab().location.base_dir().join(name)
}

/// M24-8/M29-1：执行左右 pane 目录对比并进入结果视图。
/// `by_contents` = 内容判定（SHA-256，M29-1）；返回状态栏消息。
pub(crate) fn run_compare(state: &mut AppState, by_contents: bool) -> Result<String, String> {
    let (left_base, left_items) = {
        let tab = state.active_tab();
        match &tab.location {
            Location::Physical(p) => (p.clone(), tab.entries.clone()),
            _ => return Err("compare: 需要 pane 为物理目录视图".to_owned()),
        }
    };
    let (right_base, right_items) = {
        let tab = state.active_tab();
        match &tab.right.location {
            Location::Physical(p) => (p.clone(), tab.right.entries.clone()),
            _ => return Err("compare: 需要 pane 为物理目录视图".to_owned()),
        }
    };
    let items = compare_panes(
        &left_base,
        &left_items,
        &right_base,
        &right_items,
        by_contents,
    );
    let (same, diff, only_l, only_r) = (
        items.iter().filter(|i| i.text == "=").count(),
        items.iter().filter(|i| i.text == "!").count(),
        items.iter().filter(|i| i.text == "<").count(),
        items.iter().filter(|i| i.text == ">").count(),
    );
    let total = items.len();
    state.active_tab_mut().enter_results(
        crate::search::SearchKind::Compare,
        if by_contents {
            "bycontents".to_owned()
        } else {
            String::new()
        },
        left_base,
        items,
        false,
    );
    Ok(format!(
        "compare{mode_note}: 相同 {same} · 不同 {diff} · 仅左 {only_l} · 仅右 {only_r}（共 {total}）",
        mode_note = if by_contents { " bycontents" } else { "" }
    ))
}

/// M30-3：`:` Tab 补全候选加权排序——候选仍来自焦点 pane 条目；
/// 有 frecency 分数（dir/file Navigate/Open 事件，只读快照）的条目
/// 分数降序在前，无记录条目字典序兜底；store 缺失/空 → 全量字典序
/// （零成本路径，与 M24-7 行为一致）。
/// M50-1/2：命令补全候选（值 + 右侧描述）。`:` 用内部命令表，`:!` 用
/// shell 历史完整命令行；排序 = 前缀 → frecency 分数 → 字母序。
pub(crate) fn command_completion_candidates(
    input: &str,
    state: &AppState,
) -> (Vec<String>, Vec<String>) {
    let external = input.starts_with('!');
    let bare = input.trim_start_matches('!').trim_start_matches(':');
    let token = bare.split_whitespace().next().unwrap_or("").to_owned();
    // ARCHIVE-DOC：`:archive-index <Tab>` 补子命令，而不是只补命令名。
    if !external && token == "archive-index" {
        let sub_prefix = bare.split_whitespace().nth(1).unwrap_or("");
        const SUBS: &[(&str, &str)] = &[
            ("status", "列出索引任务与已缓存文件"),
            ("cancel", "取消指定归档的构建任务"),
            ("delete", "删除指定归档的索引缓存"),
            ("clear", "清理全部索引缓存并刷新状态列"),
            ("retry", "重试指定归档的失败索引"),
        ];
        let infos: Vec<(String, String)> = SUBS
            .iter()
            .filter(|(name, _)| name.starts_with(sub_prefix))
            .map(|(name, desc)| ((*name).to_owned(), (*desc).to_owned()))
            .collect();
        return (
            infos.iter().map(|(n, _)| n.clone()).collect(),
            infos.into_iter().map(|(_, d)| d).collect(),
        );
    }
    let scores = state.cmd_scores_snapshot();
    if external {
        // M118-15：按完整输入前缀匹配（含参数/路径），避免 `!ls /no/such`
        // 仅凭首词保留一条伪匹配、挡住直接执行。
        let bang_token = format!("!{}", input.trim_start_matches('!').trim_end());
        let mut lines: Vec<String> = state
            .history_commands
            .iter()
            .filter_map(|l| {
                let l = l.trim_start();
                let candidate = format!("!{l}");
                candidate.starts_with(&bang_token).then_some(candidate)
            })
            .collect();
        lines.sort_by(|a, b| {
            let sa = scores
                .get(a.split_whitespace().next().unwrap_or(""))
                .copied()
                .unwrap_or(0.0);
            let sb = scores
                .get(b.split_whitespace().next().unwrap_or(""))
                .copied()
                .unwrap_or(0.0);
            sb.total_cmp(&sa).then_with(|| a.cmp(b))
        });
        lines.truncate(100);
        let descs = lines
            .iter()
            .map(|l| {
                let n = l
                    .trim_start_matches('!')
                    .split_whitespace()
                    .next()
                    .unwrap_or("");
                match scores.get(n) {
                    Some(_) => "已记录".to_owned(),
                    None => "外部命令".to_owned(),
                }
            })
            .collect();
        (lines, descs)
    } else {
        let mut infos: Vec<(String, String)> = command_infos()
            .into_iter()
            .filter(|(name, _)| name.starts_with(&token))
            .collect();
        infos.sort_by(|a, b| {
            let sa = scores.get(&a.0).copied().unwrap_or(0.0);
            let sb = scores.get(&b.0).copied().unwrap_or(0.0);
            sb.total_cmp(&sa).then_with(|| a.0.cmp(&b.0))
        });
        (
            infos.iter().map(|(n, _)| n.clone()).collect(),
            infos.into_iter().map(|(_, d)| d).collect(),
        )
    }
}

/// M87-1：进入 `:` 命令模式即构造补全状态；默认 SEARCH、内部命令数据源，
/// 输入以 `!` 开头则切换外部命令历史。
pub(crate) fn build_command_list_comp(
    state: &crate::app::AppState,
    input: &str,
) -> crate::app::CmdComp {
    let external = input.starts_with('!');
    let (candidates, descs) = command_completion_candidates(input, state);
    crate::app::CmdComp {
        head: String::new(),
        candidates,
        index: 0,
        descs,
        offset: 0,
        normal: false,
        external,
        d_pending: false,
        visual: None,
        tags: std::collections::BTreeSet::new(),
        y_pending: false,
        count: 0,
        g_pending: None,
        arg: None,
    }
}

/// M58-1：命令行补全候选池（名称 + 同源描述），供首次 Tab 与键入实时过滤共用。
/// 描述与候选在**同一次快照**中生成，避免索引与描述漂移（M58-4）。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn command_completion_pool(
    state: &crate::app::AppState,
    input: &str,
) -> (Vec<String>, Vec<String>) {
    if input.starts_with('!') || command_name_position(input) {
        return command_completion_candidates(input, state);
    }
    let tab = state.active_tab();
    let base = tab.focus_base().to_path_buf();
    let items = if tab.focus == crate::tab::Focus::Right {
        tab.right.entries.clone()
    } else {
        tab.entries.clone()
    };
    let scores = crate::frecency::path_scores();
    (completion_candidates(&base, &items, &scores), Vec::new())
}

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn completion_candidates(
    base: &Path,
    items: &[crate::tab::FileItem],
    scores: &std::collections::HashMap<(String, String), f64>,
) -> Vec<String> {
    let key_of = |name: &str, is_dir: bool| -> (String, String) {
        (
            if is_dir { "dir" } else { "file" }.to_owned(),
            base.join(name).to_string_lossy().replace('\\', "/"),
        )
    };
    let mut weighted: Vec<(String, f64)> = items
        .iter()
        .map(|i| {
            let s = scores
                .get(&key_of(&i.name, i.is_dir))
                .copied()
                .unwrap_or(0.0);
            (i.name.clone(), s)
        })
        .collect();
    weighted.sort_by(|a, b| {
        let (ah, bh) = (a.1 > 0.0, b.1 > 0.0);
        bh.cmp(&ah).then_with(|| match (ah, bh) {
            (true, true) => b.1.total_cmp(&a.1),
            _ => a.0.cmp(&b.0),
        })
    });
    weighted.into_iter().map(|(n, _)| n).collect()
}

/// M29-2：对比结果视图同步操作（dp/do）。`put` = dp（取回另一侧条目到
/// 当前侧，仅 `>` 条目）；否则 do（删除当前侧多出条目，仅 `<`，可恢复
/// 路径 + 撤销栈）。`!`/`=` 条目可读拒绝（copy 链路无覆盖确认流——
/// SIMPLIFIED）。操作后按原模式重建对比结果（前缀变化正确）。
pub(crate) fn compare_sync(state: &mut AppState, msg: &mut Option<String>, put: bool) {
    let kind_ok = state
        .active_tab()
        .results
        .as_ref()
        .map(|r| r.kind == crate::search::SearchKind::Compare)
        .unwrap_or(false);
    if !kind_ok {
        *msg = Some("dp/do 仅在 :compare 对比结果视图可用".to_owned());
        return;
    }
    let (by_contents, left_base, item) = {
        let tab = state.active_tab();
        let Some(r) = tab.results.as_ref() else {
            return;
        };
        let by_contents = r.query == "bycontents";
        let Location::Physical(left_base) = tab.location.clone() else {
            *msg = Some("compare: 需要 pane 为物理目录视图".to_owned());
            return;
        };
        let Some(item) = r.items.get(tab.cursor).cloned() else {
            *msg = Some("compare: 无选中对比条目".to_owned());
            return;
        };
        (by_contents, left_base, item)
    };
    let tab_id = state.active;
    let marker = item.text.as_str();
    let name = item
        .path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if put {
        // dp：取回另一侧（`>` 条目 path 指向右侧）复制到当前侧（左）。
        if marker != ">" {
            *msg = Some(match marker {
                "<" => "dp: 该条目仅当前侧存在（另一侧无内容可取回；删除当前侧用 do）".to_owned(),
                "!" => "dp: 两侧内容不同——不支持覆盖同步（SIMPLIFIED），请手动处理".to_owned(),
                _ => "dp: 两侧相同，无需同步".to_owned(),
            });
            return;
        }
        match crate::ops::copy_to(tab_id, &item.path, &left_base) {
            Ok(op) => {
                state.undo_stack.push(op);
                *msg = Some(format!("已取回 {name} 到当前侧（u 可撤销）"));
            }
            Err(e) => {
                *msg = Some(format!("dp 失败: {e}"));
                return;
            }
        }
    } else {
        // do：删除当前侧多出条目（`<` 条目 path 指向左侧当前侧；
        // 可恢复路径 = 应用内暂存 + 撤销栈）。
        if marker != "<" {
            *msg = Some(match marker {
                ">" => "do: 该条目仅另一侧存在（当前侧无此文件）".to_owned(),
                "!" => "do: 两侧内容不同——不支持覆盖同步（SIMPLIFIED），请手动处理".to_owned(),
                _ => "do: 两侧相同，无需删除".to_owned(),
            });
            return;
        }
        let mut m = None;
        let escalate = execute_delete(state, &mut m, item.path.clone(), false, None);
        if escalate.is_some() {
            *msg = Some("do: 权限不足（可 l 定位后在普通视图删除）".to_owned());
            return;
        }
        if let Some(e) = m {
            *msg = Some(format!("do 失败: {e}"));
            return;
        }
        *msg = Some(format!("已删除当前侧 {name}（暂存可恢复，u 可撤销）"));
    }
    // 操作后按原模式重建对比结果（左 pane 列表先刷新）；
    // 操作消息与刷新摘要合并展示。
    let op_msg = msg.clone().unwrap_or_default();
    refresh_tab_panes(state, tab_id);
    match run_compare(state, by_contents) {
        Ok(m) => *msg = Some(format!("{op_msg}；{m}")),
        Err(e) => *msg = Some(format!("{op_msg}；重建失败: {e}")),
    }
}

/// M28-2：结构化重命名变换形态。
#[derive(Debug, Clone)]
enum RenameTransform {
    /// `s/<pat>/<repl>/[i]`（regex 替换，i = 大小写不敏感）。
    Regex(regex::Regex, String),
    /// `prefix=<str>`：前缀插入。
    Prefix(String),
    /// `suffix=<str>`：后缀追加。
    Suffix(String),
    /// `seq=<start>,<step>,<width>`：序号替换主干、保留扩展名。
    Seq { start: i64, step: i64, width: usize },
}

/// M28-2：参数是否为结构化形态（判定保守——`s-x` 这类 plain 名字
/// 不误判；`s` 形态需分隔符切出 >=2 段；已知键 = 前缀才算）。
fn looks_structured_rename(arg: &str) -> bool {
    if arg.starts_with("prefix=") || arg.starts_with("suffix=") || arg.starts_with("seq=") {
        return true;
    }
    arg.strip_prefix('s').is_some_and(|rest| {
        rest.chars()
            .next()
            .is_some_and(|d| !d.is_alphanumeric() && !d.is_whitespace())
            && rest[rest.chars().next().unwrap().len_utf8()..]
                .split(rest.chars().next().unwrap())
                .count()
                >= 2
    })
}

/// M28-2：解析结构化 `:rename` 参数（非 plain 名字形态）。
/// 形态判定：`s` + 非字母数字分隔符、`prefix=`、`suffix=`、`seq=`。
fn parse_structured_rename(arg: &str) -> Result<RenameTransform, String> {
    // s 形态判定先行：`s` + 非字母数字分隔符才是 s///（否则 seq= 等以 s
    // 开头的形态落后续分支，不能在此误报"未知形态"）。
    let s_form = arg
        .strip_prefix('s')
        .and_then(|rest| rest.chars().next())
        .map(|d| !d.is_alphanumeric() && !d.is_whitespace())
        .unwrap_or(false);
    if s_form {
        let rest = &arg[1..];
        let delim = rest.chars().next().unwrap();
        let segs: Vec<&str> = rest[delim.len_utf8()..].split(delim).collect();
        match segs.len() {
            2 => {
                let re =
                    regex::Regex::new(segs[0]).map_err(|e| format!("rename: 非法正则: {e}"))?;
                Ok(RenameTransform::Regex(re, segs[1].to_owned()))
            }
            3 => {
                if !segs[2].is_empty() && segs[2] != "i" {
                    return Err(format!("rename: 未知标志 {}（仅支持 i）", segs[2]));
                }
                let pattern = if segs[2] == "i" {
                    format!("(?i){}", segs[0])
                } else {
                    segs[0].to_owned()
                };
                let re =
                    regex::Regex::new(&pattern).map_err(|e| format!("rename: 非法正则: {e}"))?;
                Ok(RenameTransform::Regex(re, segs[1].to_owned()))
            }
            _ => Err(format!(
                "rename: s 形态段数错误（:rename s/<pat>/<repl>/[i]）: {arg}"
            )),
        }
    } else if let Some(v) = arg.strip_prefix("prefix=") {
        Ok(RenameTransform::Prefix(v.to_owned()))
    } else if let Some(v) = arg.strip_prefix("suffix=") {
        Ok(RenameTransform::Suffix(v.to_owned()))
    } else if let Some(v) = arg.strip_prefix("seq=") {
        let parts: Vec<&str> = v.split(',').collect();
        if parts.len() != 3 {
            return Err("rename: seq 形态需 <start>,<step>,<width>".to_owned());
        }
        let start: i64 = parts[0]
            .trim()
            .parse()
            .map_err(|_| "rename: seq start 非法整数".to_owned())?;
        let step: i64 = parts[1]
            .trim()
            .parse()
            .map_err(|_| "rename: seq step 非法整数".to_owned())?;
        let width: usize = parts[2]
            .trim()
            .parse()
            .map_err(|_| "rename: seq width 非法整数".to_owned())?;
        if start < 0 || step < 1 || width == 0 || width > 10 {
            return Err("rename: seq 需 start>=0、step>=1、1<=width<=10".to_owned());
        }
        Ok(RenameTransform::Seq { start, step, width })
    } else {
        Err(format!(
            "rename: 未知参数形态（支持 s/<pat>/<repl>/[i]、prefix=、suffix=、seq=）: {arg}"
        ))
    }
}

/// M28-2：应用变换到单个名字（`index` 为选集内序号，seq 用）。
fn apply_rename_transform(t: &RenameTransform, name: &str, index: usize) -> String {
    match t {
        RenameTransform::Regex(re, repl) => re.replace_all(name, repl.as_str()).into_owned(),
        RenameTransform::Prefix(p) => format!("{p}{name}"),
        RenameTransform::Suffix(s) => format!("{name}{s}"),
        RenameTransform::Seq { start, step, width } => {
            // 序号替换主干、保留扩展名（photo.jpg -> 001.jpg；无扩展名 -> 001）。
            let num = start + (index as i64) * step;
            match name.rsplit_once('.') {
                Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() => {
                    let _ = stem;
                    format!("{num:0width$}.{ext}")
                }
                _ => format!("{num:0width$}"),
            }
        }
    }
}

/// M28-2：预览计划条目——`skip` 为 None 表示将重命名。
pub(crate) struct RenamePlanItem {
    pub old: PathBuf,
    pub new: String,
    pub skip: Option<&'static str>,
}

/// M28-2：构建结构化重命名计划（选集顺序；跳过 = 无变化/冲突/非法）。
fn rename_preview_plan(state: &AppState, arg: &str) -> Result<Vec<RenamePlanItem>, String> {
    let transform = parse_structured_rename(arg)?;
    let base = physical_base(state)?;
    let names = selected_names(state);
    if names.is_empty() {
        return Err("rename: 无选中条目".to_owned());
    }
    let mut plan = Vec::new();
    let mut actionable = 0usize;
    for (idx, name) in names.iter().enumerate() {
        let new = apply_rename_transform(&transform, name, idx);
        let (new, skip) = if new == *name {
            (name.to_owned(), Some("无变化，跳过"))
        } else if new.contains('/') || new.contains('\\') || new.is_empty() {
            (new, Some("非法名字，跳过"))
        } else if base.join(&new).exists() {
            (new, Some("冲突：目标已存在，跳过"))
        } else {
            actionable += 1;
            (new, None)
        };
        plan.push(RenamePlanItem {
            old: base.join(name),
            new,
            skip,
        });
    }
    if actionable == 0 {
        return Err("rename: 预览无可重命名条目（全部跳过）".to_owned());
    }
    Ok(plan)
}

/// M28-2：应用预览计划（y 键）——逐项 rename_to 入撤销栈（`u` 逐项可逆，
/// M13-6 口径），失败项跳过并计数；应用后退出预览并刷新。
pub(crate) fn apply_rename_preview(state: &mut AppState, msg: &mut Option<String>) {
    let Some(plan) = state.active_tab().pending_rename.clone() else {
        *msg = Some("rename: 无待应用的预览计划".to_owned());
        return;
    };
    let tab_id = state.active;
    let mut applied = 0usize;
    let mut failed: Vec<String> = Vec::new();
    for (old, new) in &plan {
        match ops::rename_to(tab_id, old, new) {
            Ok(op) => {
                state.undo_stack.push(op);
                applied += 1;
            }
            Err(e) => failed.push(format!("{}: {e}", old.display())),
        }
    }
    let cfg = state.config.clone();
    state.active_tab_mut().pending_rename = None;
    state.active_tab_mut().exit_results(cfg);
    refresh_tab_panes(state, tab_id);
    *msg = if failed.is_empty() {
        Some(format!("已重命名 {applied} 项"))
    } else {
        Some(format!(
            "已重命名 {applied} 项，失败 {} 项: {}",
            failed.len(),
            failed.join("; ")
        ))
    };
}

/// M23-10：复制目标的选集——标记优先（按列表序），其次可视范围，最后
/// 光标单条目（与 cw/R 的选集语义一致）。
pub(crate) fn selected_names(state: &AppState) -> Vec<String> {
    selected_names_with_count(state, None)
}

/// YANK-ALIGN-3：y 序列统一选集——tags / Visual 优先，否则取光标起 N 条
/// （数字前缀，缺省 1）。与 yy 的选集语义一致。
/// SELECT-UNION（2026-12-10）：统一选中索引——Visual 选区与 tags 标记**并集**
/// （去重，Visual 在前），两者皆空时取光标起 N 条（数字前缀）。d 删除与
/// y 系列（内部 yank / yn / yf / yc / yC）共用此选集，口径一致。
pub(crate) fn selected_indices(state: &AppState, count: Option<usize>) -> Vec<usize> {
    let tab = state.active_tab();
    let entries = tab.focused_entries();
    let mut out: Vec<usize> = Vec::new();
    let had_visual = tab.focused_visual_range().is_some();
    // had_tags = 标记集合非空（哪怕没有条目命中）——显式选集不回退光标。
    let had_tags = !tab.focused_tags().is_empty();
    if let Some((lo, hi)) = tab.focused_visual_range() {
        for i in lo..=hi.min(entries.len().saturating_sub(1)) {
            out.push(i);
        }
    }
    for (i, item) in entries.iter().enumerate() {
        if tab.focused_tags().contains(&item.name) && !out.contains(&i) {
            out.push(i);
        }
    }
    // SELECT-UNION：仅当 Visual 与 tags 都未激活时才回退光标起 N 条；
    // 显式选集（哪怕匹配为空）不回退——避免「标记了不存在的名字」误操作光标条目。
    if !had_visual && !had_tags {
        let n = count.unwrap_or(1).max(1);
        let start = tab.focused_cursor().min(entries.len());
        for i in start..start.saturating_add(n).min(entries.len()) {
            out.push(i);
        }
    }
    out
}

pub(crate) fn selected_names_with_count(state: &AppState, count: Option<usize>) -> Vec<String> {
    let tab = state.active_tab();
    selected_indices(state, count)
        .into_iter()
        .filter_map(|i| tab.focused_entries().get(i).map(|e| e.name.clone()))
        .collect()
}

/// M23-10：编辑器选择（M23-10 e / M13-6 cw 共用）——`EDITOR` → `VISUAL`
/// → 平台缺省（Windows notepad / Unix vi）。
pub(crate) fn editor_name() -> String {
    std::env::var("EDITOR")
        .or_else(|_| std::env::var("VISUAL"))
        .unwrap_or_else(|_| {
            if cfg!(windows) {
                "notepad".to_owned()
            } else {
                "vi".to_owned()
            }
        })
}

/// M22-5：远端结果定位（l/Enter，结果虚拟目录 + Remote 位置共用体）——
/// 退出结果视图 + remote_navigate 命中文件父目录 + 光标停在该文件。
pub(crate) fn remote_locate_result(state: &mut AppState) -> Result<(), String> {
    let Some(path) = state.active_tab().result_path_at(state.active_tab().cursor) else {
        return Ok(());
    };
    let parent = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("/"));
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    state.active_tab_mut().results = None;
    remote_navigate(state, &parent)?;
    if let Some(idx) = state
        .active_tab()
        .entries
        .iter()
        .position(|i| i.name == name)
    {
        state.active_tab_mut().cursor = idx;
    }
    Ok(())
}

/// M22-6/M23-9：远端文件打开——RemoteFs read → 临时副本（`rvifm-open-` 前缀）
/// → system opener；副本路径登记 AppState.temp_opens，run 退出时统一清理
/// （Windows opener 可能锁定文件，不做即时删除）。只读用途，不入撤销栈。
/// M23-9：打开后挂常驻监听线程——修改停止 2s（防抖）自动上传回服务器，
/// 失败状态栏提示。
pub(crate) fn remote_open_file(
    state: &mut AppState,
    remote: &str,
    full: &std::path::Path,
) -> Result<Option<String>, String> {
    let tmp = match remote_download_copy(state, remote, full) {
        Ok(tmp) => tmp,
        Err(e) if e.contains("max_in_memory_bytes") => {
            // M91-5：超大文件降级为流式下载队列项，避免整文件入内存。
            let leaf = full
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "remote-file".to_owned());
            let dest = std::env::temp_dir().join(format!("rvifm-queue-{leaf}"));
            state.transfer_queue.push(crate::state::TransferQueueEntry {
                direction: crate::app::jobs::TransferDirection::Download,
                src: full.to_path_buf(),
                dest,
                tab_id: state.active,
                remote: remote.to_owned(),
                state: crate::state::TransferState::Pending,
                transferred: 0,
                retries: 0,
                error: None,
                in_flight: false,
            });
            return Ok(Some(format!("{e}（已加入流式下载队列，:queue 查看进度）")));
        }
        Err(e) => return Err(e),
    };
    spawn_upload_watcher(state, remote, &tmp, full);
    // DOCKER-UI-2：与物理文件同一 opener 分层（文本类命中默认 `edit_text=vim`
    // 等规则时挂起 TUI 执行；未命中/无规则回退系统 opener）。副本修改仍由
    // upload watcher 自动回传。
    let text_like = crate::opener::is_text_like(&tmp);
    match crate::opener::open_with_layers(&state.config.open, &state.config.opener, &tmp) {
        Ok(Some(cmd)) => {
            if text_like && state.config.ui.terminal_in_new_window {
                let run_dir = state.active_tab().focus_base().to_path_buf();
                match run_external_target_with_dir(&state.config.ui, &cmd, &run_dir) {
                    ExternalRun::Multiplexer(m) => {
                        if !m.is_empty() {
                            return Ok(Some(m));
                        }
                    }
                    ExternalRun::CurrentPane(cmd) => state.pending_external = Some(cmd),
                }
            } else {
                state.pending_external = Some(cmd);
            }
            Ok(Some(format!(
                "打开远端文件（临时副本 {}，修改自动上传）",
                tmp.display()
            )))
        }
        Ok(None) => Ok(Some(format!(
            "打开远端文件（临时副本 {}，修改自动上传）",
            tmp.display()
        ))),
        Err(e) => Err(format!("打开失败: {e}")),
    }
}

/// M23-9：为副本挂常驻监听线程——修改停止 2s（防抖）后经通道回传上传
/// 请求（run 循环消费：读副本最新内容 → RemoteFs write）；多次修改多次
/// 上传（外层循环继续监听）。监听/通道失败静默降级（无自动上传）。
/// watcher 由监听线程自持（线程存活即监听有效；进程退出随之消亡）。
pub(crate) fn spawn_upload_watcher(
    state: &mut AppState,
    remote: &str,
    temp: &std::path::Path,
    remote_path: &std::path::Path,
) {
    use notify::Watcher as _;
    let Some(tx) = state.upload_tx.clone() else {
        return;
    };
    // DOCKER-6：下载时的远端基线 (mtime, size)，上传前比对冲突。
    let baseline = state
        .remote_sessions
        .get(remote)
        .and_then(|b| b.metadata(remote_path).ok())
        .map(|m| (m.mtime, m.size));
    let remote = remote.to_owned();
    let temp = temp.to_path_buf();
    let remote_path = remote_path.to_path_buf();
    std::thread::Builder::new()
        .name("rvifm-upload-watch".to_owned())
        .spawn(move || {
            let (wx, wrx) = std::sync::mpsc::channel::<notify::Event>();
            let Ok(mut watcher) =
                notify::recommended_watcher(move |res: Result<notify::Event, notify::Error>| {
                    if let Ok(ev) = res
                        && matches!(
                            ev.kind,
                            notify::EventKind::Create(_) | notify::EventKind::Modify(_)
                        )
                    {
                        let _ = wx.send(ev);
                    }
                })
            else {
                return;
            };
            if watcher
                .watch(&temp, notify::RecursiveMode::NonRecursive)
                .is_err()
            {
                return;
            }
            std::mem::forget(watcher); // 线程常驻：watcher 与线程同生命周期
            loop {
                // 等待下一次修改事件（文件打开期间随时可改）。
                let Ok(_ev) = wrx.recv() else {
                    return;
                };
                // 防抖：2s 内无进一步修改 → 视为修改保持 → 上传。
                loop {
                    match wrx.recv_timeout(std::time::Duration::from_secs(2)) {
                        Ok(_) => continue,
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => break,
                        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                    }
                }
                if tx
                    .send((remote.clone(), temp.clone(), remote_path.clone(), baseline))
                    .is_err()
                {
                    return; // run 已退出
                }
            }
        })
        .expect("rvifm-upload-watch 线程启动失败");
}

/// DOCKER-UI-8：远端条目 → 目录列表 `FileItem`（图标/类型/可执行位近似同源）。
pub(crate) fn remote_entry_to_file_item(
    dir: &std::path::Path,
    item: crate::remote::RemoteEntry,
) -> crate::tab::FileItem {
    let full = crate::tab::remote_child_path(dir, &item.name);
    crate::tab::FileItem {
        icon: crate::icons::icon_for(&full, crate::icons::IconTheme::Dark),
        name: item.name.clone(),
        is_dir: item.is_dir,
        // 远端元数据无链接/执行位：链接 false、可执行按扩展名近似（M21-F1）。
        is_link: false,
        is_exec: !item.is_dir && crate::tab::is_exec_name(&item.name),
        size: item.size,
        perm: String::new(),
        mtime: item.mtime,
    }
}

/// DOCKER-UI-8/DOCKER-UI-9：远端目录列表 → 目录预览快照（纯后端调用，可在
/// 后台线程执行）。
fn remote_dir_preview_snapshot_from_backend(
    backend: &dyn crate::remote::RemoteFs,
    dir: &std::path::Path,
) -> Result<(Vec<crate::tab::FileItem>, bool), crate::remote::RemoteError> {
    let entries = backend.list(dir)?;
    let truncated = backend.list_truncated();
    Ok((
        entries
            .into_iter()
            .map(|i| remote_entry_to_file_item(dir, i))
            .collect(),
        truncated,
    ))
}

/// DOCKER-UI-8：远端目录预览只读快照——经重连包装列目录并转换为目录列表
/// 条目；返回 `(entries, truncated)`（同步封装，供测试/直接调用）。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn remote_dir_preview_snapshot(
    state: &mut AppState,
    remote: &str,
    dir: &std::path::Path,
) -> Result<(Vec<crate::tab::FileItem>, bool), String> {
    let dir_buf = dir.to_path_buf();
    remote_with_reconnect(state, remote, |b| {
        remote_dir_preview_snapshot_from_backend(b, &dir_buf)
    })
}

/// DOCKER-UI-9：后台线程重连句柄（SFTP：按原参数重建；其它会话不支持）。
fn reconnect_shared_backend(
    backend: &std::sync::Arc<dyn crate::remote::RemoteFs>,
) -> Option<Result<std::sync::Arc<dyn crate::remote::RemoteFs>, crate::remote::RemoteError>> {
    let sb = backend
        .as_any()?
        .downcast_ref::<crate::remote::sftp::SftpBackend>()?;
    Some(
        sb.reconnect_from_params()
            .map(|b| std::sync::Arc::new(b) as std::sync::Arc<dyn crate::remote::RemoteFs>),
    )
}

/// DOCKER-UI-9：后台目录预览结果（含可能的新会话句柄）。
struct RemoteDirWorkerOutcome {
    result: Result<(Vec<crate::tab::FileItem>, bool), String>,
    reconnected: Option<std::sync::Arc<dyn crate::remote::RemoteFs>>,
}

/// DOCKER-UI-9：后台线程列远端目录（连接类错误时重连一次重试）。
fn fetch_remote_dir_for_worker(
    backend: &std::sync::Arc<dyn crate::remote::RemoteFs>,
    dir: &std::path::Path,
) -> RemoteDirWorkerOutcome {
    match remote_dir_preview_snapshot_from_backend(backend.as_ref(), dir) {
        Ok(v) => RemoteDirWorkerOutcome {
            result: Ok(v),
            reconnected: None,
        },
        Err(e) if e.is_connection_class() => match reconnect_shared_backend(backend) {
            Some(Ok(nb)) => {
                let retry = remote_dir_preview_snapshot_from_backend(nb.as_ref(), dir)
                    .map_err(|e2| format!("remote: 重连后仍失败: {e2}"));
                RemoteDirWorkerOutcome {
                    result: retry,
                    reconnected: Some(nb),
                }
            }
            Some(Err(e2)) => RemoteDirWorkerOutcome {
                result: Err(format!("remote: 重连失败: {e2}（原错误: {e}）")),
                reconnected: None,
            },
            None => RemoteDirWorkerOutcome {
                result: Err(format!("remote: {e}（该会话类型不支持自动重连）")),
                reconnected: None,
            },
        },
        Err(e) => RemoteDirWorkerOutcome {
            result: Err(format!("remote: {e}")),
            reconnected: None,
        },
    }
}

/// DOCKER-UI-9：远端文件预览副本读取（不触碰 AppState，可在后台线程执行）。
fn fetch_preview_copy_bytes(
    backend: &dyn crate::remote::RemoteFs,
    remote: &str,
    full: &std::path::Path,
    limit: u64,
) -> Result<Vec<u8>, String> {
    // M91-5：整文件读入护栏；超限不读入内存，调用方可降级为重试队列项。
    let meta = backend
        .metadata(full)
        .map_err(|e| format!("元数据失败: {e}"))?;
    if meta.size > limit {
        return Err(format!(
            "文件 {} 字节超过 [transfer] max_in_memory_bytes={limit}，请用队列流式下载",
            meta.size
        ));
    }
    // DOCKER-PREVIEW-FIX-3：Docker 容器预览临时副本走 16 MiB archive 流式读取，
    // 绕过 `DockerFs::read` 的 512 KiB PREVIEW_LIMIT，使 600KB+ 图片等进入常规预览管线。
    if crate::remote::docker::is_docker_remote(remote) {
        if let Some(dfs) = backend
            .as_any()
            .and_then(|a| a.downcast_ref::<crate::remote::docker::DockerFs>())
        {
            dfs.read_preview_cap(full, crate::remote::docker::PREVIEW_COPY_LIMIT)
                .map_err(|e| format!("打开失败: {e}"))
        } else if let Some(sdfs) = backend
            .as_any()
            .and_then(|a| a.downcast_ref::<crate::remote::docker::SudoDockerFs>())
        {
            sdfs.read_preview_cap(full, crate::remote::docker::PREVIEW_COPY_LIMIT)
                .map_err(|e| format!("打开失败: {e}"))
        } else {
            backend.read(full).map_err(|e| format!("打开失败: {e}"))
        }
    } else {
        backend.read(full).map_err(|e| format!("打开失败: {e}"))
    }
}

/// DOCKER-UI-9：临时副本落盘（唯一命名，后台多请求不冲突）。
fn write_preview_temp(full: &std::path::Path, bytes: &[u8]) -> Result<std::path::PathBuf, String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);
    let leaf = full
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_owned());
    let rand = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos();
    let seq = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
    let tmp = std::env::temp_dir().join(format!("rvifm-open-{rand}-{seq}-{leaf}"));
    std::fs::write(&tmp, bytes).map_err(|e| format!("临时副本写入失败: {e}"))?;
    Ok(tmp)
}

fn download_preview_copy_with_backend(
    backend: &dyn crate::remote::RemoteFs,
    remote: &str,
    full: &std::path::Path,
    limit: u64,
) -> Result<std::path::PathBuf, String> {
    let bytes = fetch_preview_copy_bytes(backend, remote, full, limit)?;
    write_preview_temp(full, &bytes)
}

/// DOCKER-UI-9：后台线程执行一次远端预览请求（目录列表或文件临时副本），
/// 结果经 `tx` 回传事件循环；UI 线程不等待远端。
#[allow(clippy::too_many_arguments)]
pub(crate) fn spawn_remote_preview_worker(
    tx: std::sync::mpsc::Sender<crate::state::RemotePreviewResult>,
    tab_idx: usize,
    remote: String,
    backend: std::sync::Arc<dyn crate::remote::RemoteFs>,
    key: String,
    full: std::path::PathBuf,
    is_dir: bool,
    max_in_memory: u64,
) -> bool {
    std::thread::Builder::new()
        .name("rvifm-remote-preview".to_owned())
        .spawn(move || {
            let (result, reconnected) = if is_dir {
                let outcome = fetch_remote_dir_for_worker(&backend, &full);
                (
                    outcome.result.map(|(entries, truncated)| {
                        crate::state::RemotePreviewPayload::Directory { entries, truncated }
                    }),
                    outcome.reconnected,
                )
            } else {
                (
                    download_preview_copy_with_backend(
                        backend.as_ref(),
                        &remote,
                        &full,
                        max_in_memory,
                    )
                    .map(crate::state::RemotePreviewPayload::File),
                    None,
                )
            };
            let kind = if is_dir {
                crate::state::RemotePreviewKind::Directory
            } else {
                crate::state::RemotePreviewKind::File
            };
            let _ = tx.send(crate::state::RemotePreviewResult {
                tab_idx,
                remote,
                key,
                kind,
                result,
                reconnected,
            });
        })
        .is_ok()
}

/// M22-6：下载远端文件到临时副本（可测抽取；登记 temp_opens）。
pub(crate) fn remote_download_copy(
    state: &mut AppState,
    remote: &str,
    full: &std::path::Path,
) -> Result<std::path::PathBuf, String> {
    let limit = state.config.transfer.max_in_memory_bytes;
    let tmp = {
        let backend = state
            .remote_sessions
            .get(remote)
            .ok_or_else(|| "remote: 会话已断开".to_owned())?;
        download_preview_copy_with_backend(backend.as_ref(), remote, full, limit)?
    };
    state.temp_opens.push(tmp.clone());
    Ok(tmp)
}

/// M22-6：进程退出统一清理临时副本（失败静默——不影响退出）。
pub(crate) fn cleanup_temp_opens(state: &mut AppState) {
    for p in state.temp_opens.drain(..) {
        let _ = std::fs::remove_file(p);
    }
}

/// M39-4：远端连接结果三态（:remote 臂与指纹确认重连共用）。params 装箱
/// （clippy result_large_err——SftpParams 体量较大）。
pub(crate) enum RemoteConnectErr {
    /// M39-4：ask 首连待确认（覆盖层消费，确认后带 accept_new 重连）。
    Fingerprint {
        name: String,
        params: Box<crate::remote::sftp::SftpParams>,
        fp: String,
    },
    /// M22-3：公钥认证失败 → 口令输入。
    Auth {
        name: String,
        params: Box<crate::remote::sftp::SftpParams>,
    },
    /// 其余（可读错误）。
    Other(String),
}

/// M39-4：连接远端并进入（:remote 臂与指纹确认 'y' 共用体）——成功返回
/// 提示；FingerprintConfirm → Fingerprint 分支；Auth → 口令回退。
pub(crate) fn remote_connect_enter(
    state: &mut AppState,
    name: &str,
    params: crate::remote::sftp::SftpParams,
) -> Result<String, RemoteConnectErr> {
    let backend = match crate::remote::sftp::SftpBackend::connect(&params) {
        Ok(b) => b,
        Err(crate::remote::RemoteError::FingerprintConfirm { fp, .. }) => {
            return Err(RemoteConnectErr::Fingerprint {
                name: name.to_owned(),
                params: Box::new(params),
                fp,
            });
        }
        Err(crate::remote::RemoteError::Auth(_)) => {
            return Err(RemoteConnectErr::Auth {
                name: name.to_owned(),
                params: Box::new(params),
            });
        }
        Err(e) => return Err(RemoteConnectErr::Other(format!("remote: {e}"))),
    };
    register_remote_session(state, name, Box::new(backend));
    let root = crate::remote::config::load_remotes_toml(&config::data_dir().join("remotes.toml"))
        .get(name)
        .and_then(|e| e.root.clone())
        .unwrap_or_else(|| PathBuf::from("/"));
    remote_enter(state, name, &root).map_err(RemoteConnectErr::Other)?;
    Ok(format!("remote: 已进入 {name}（h 返回本地目录）"))
}

/// M39-4：指纹确认后的重连（accept_new_host_key = true；known_hosts 写入
/// 放行）。连接/认证/进入失败均返回可读错误（覆盖层关闭、状态不变）。
pub(crate) fn remote_confirm_and_enter(
    state: &mut AppState,
    name: &str,
    params: &crate::remote::sftp::SftpParams,
) -> Result<String, String> {
    let mut params = params.clone();
    params.accept_new_host_key = true;
    match remote_connect_enter(state, name, params) {
        Ok(m) => Ok(m),
        Err(RemoteConnectErr::Fingerprint { .. }) => {
            Err("remote: 指纹确认后仍被拒（known_hosts 写入失败？）".to_owned())
        }
        Err(RemoteConnectErr::Auth { name, params }) => {
            // 确认指纹后认证失败 → 口令回退（沿用 M22-3 流程）。
            Err(format!(
                "remote: {name} 认证失败（可用 :remote 重试进入口令流程，参数 user={})",
                params.user
            ))
        }
        Err(RemoteConnectErr::Other(e)) => Err(e),
    }
}

/// M22-3：远端口令连接应用（RemotePass 模式 Enter 共用体）——连接成功
/// 注册会话并进入；失败返回可读错误（重试经 :remote 重新发起）。
pub(crate) fn remote_pass_apply(
    state: &mut AppState,
    name: &str,
    params: &crate::remote::sftp::SftpParams,
    password: &str,
) -> Result<String, String> {
    let backend = crate::remote::sftp::SftpBackend::connect_with_password(params, password)
        .map_err(|e| format!("口令认证失败: {e}"))?;
    register_remote_session(state, name, Box::new(backend));
    let root = crate::remote::config::load_remotes_toml(&config::data_dir().join("remotes.toml"))
        .get(name)
        .and_then(|e| e.root.clone())
        .unwrap_or_else(|| PathBuf::from("/"));
    remote_enter(state, name, &root)?;
    Ok(format!("remote: 已进入 {name}（口令认证）"))
}

/// 注册远端会话（M19-2：测试/mock 注入；M19-4 由 :remote 配置构造真实后端）。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn register_remote_session(
    state: &mut AppState,
    name: &str,
    backend: Box<dyn crate::remote::RemoteFs>,
) {
    state
        .remote_sessions
        .insert(name.to_owned(), std::sync::Arc::from(backend));
}

/// DOCKER-UI-10：后台按模式加载容器列表（常规 / sudo / 合并）；立即返回加载提示。
pub(crate) fn start_docker_load(
    state: &mut AppState,
    mode: crate::remote::docker::DockerListMode,
    password: Option<String>,
) -> String {
    let (tx, rx) = std::sync::mpsc::channel();
    state.docker_load_rx = Some(rx);
    state.active_tab_mut().docker_dormant = None;
    std::thread::spawn(move || {
        let res = crate::remote::docker::load_containers_for_mode(mode, password.as_deref());
        let _ = tx.send(res);
    });
    match mode {
        crate::remote::docker::DockerListMode::Regular => "正在连接 Docker daemon…".to_owned(),
        crate::remote::docker::DockerListMode::Sudo => {
            "正在通过 sudo 读取 Docker 容器列表…".to_owned()
        }
        crate::remote::docker::DockerListMode::Merge => {
            "正在合并读取 Docker 容器列表（常规 + sudo）…".to_owned()
        }
    }
}

/// DOCKER-VIEW-POLISH-3：从容器列表/详情预览进入容器根并记住返回位置。
pub(crate) fn docker_attach_from_list(
    state: &mut AppState,
    name: &str,
    list: &crate::app::docker_ui::DockerListState,
) -> String {
    let idx = list
        .containers
        .iter()
        .position(|c| c.name == name)
        .unwrap_or_else(|| list.selected_index().unwrap_or(0));
    let (source, running) = list
        .containers
        .get(idx)
        .map(|c| {
            (
                c.source,
                c.run_state == crate::remote::docker::ContainerRunState::Running,
            )
        })
        .unwrap_or((crate::remote::docker::ContainerSource::Regular, false));
    let base = state
        .active_tab()
        .focused_location()
        .base_dir()
        .to_path_buf();
    state.active_tab_mut().docker_return = Some(crate::app::docker_ui::DockerReturnState {
        containers: list.containers.clone(),
        cursor: idx,
        base,
        mode: list.mode,
        sort: list.sort,
    });
    let res = match source {
        crate::remote::docker::ContainerSource::Regular => docker_attach(state, name),
        crate::remote::docker::ContainerSource::Sudo => docker_attach_sudo(state, name, running),
    };
    if res.is_ok() {
        // DOCKER-UPLOAD-UX-2：从预览态进入容器时保持对侧预览（与目录列表一致）。
        let tab = state.active_tab_mut();
        tab.preview_focus = false;
        if !tab.view_mode {
            tab.toggle_view();
        }
    }
    match res {
        Ok(m) => m,
        Err(e) => e,
    }
}

/// DOCKER-2：进入容器根目录（`:docker attach <name>` / `:remote docker://<name>`）。
/// 连接 daemon、解析容器（不存在可读错误）、注册 `docker:<name>` 远端会话并进入 `/`；
/// 非运行容器走 archive API 只读浏览。
pub(crate) fn docker_attach(state: &mut AppState, name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("docker: 用法 :docker attach <容器名>（:docker 无参列出容器）".to_owned());
    }
    let fs = crate::remote::docker::DockerFs::connect(name).map_err(|e| format!("docker: {e}"))?;
    let read_only = !fs.is_running();
    let remote = format!("{}{name}", crate::remote::docker::DOCKER_PREFIX);
    register_remote_session(state, &remote, Box::new(fs));
    if let Err(e) = remote_enter(state, &remote, std::path::Path::new("/")) {
        state.remote_sessions.remove(&remote);
        return Err(e);
    }
    let truncated = state
        .remote_sessions
        .get(&remote)
        .is_some_and(|b| b.list_truncated());
    let suffix = if truncated {
        "（列表超出上限，可能不完整）"
    } else {
        ""
    };
    Ok(if read_only {
        format!("docker: 已进入 {remote}:/（容器未运行，只读；h 返回本地）{suffix}")
    } else {
        format!("docker: 已进入 {remote}:/（h 返回本地）{suffix}")
    })
}

/// DOCKER-UI-11：进入 sudo 来源容器根目录——`sudo-docker:<name>` 会话（CLI 后端）。
pub(crate) fn docker_attach_sudo(
    state: &mut AppState,
    name: &str,
    running: bool,
) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("docker: 用法 :docker attach <容器名>（:docker 无参列出容器）".to_owned());
    }
    let fs = crate::remote::docker::SudoDockerFs::new(name, running)
        .map_err(|e| format!("docker: {e}"))?;
    let read_only = !fs.is_running();
    let remote = format!("{}{name}", crate::remote::docker::SUDO_DOCKER_PREFIX);
    register_remote_session(state, &remote, Box::new(fs));
    if let Err(e) = remote_enter(state, &remote, std::path::Path::new("/")) {
        state.remote_sessions.remove(&remote);
        return Err(e);
    }
    let truncated = state
        .remote_sessions
        .get(&remote)
        .is_some_and(|b| b.list_truncated());
    let suffix = if truncated {
        "（列表超出上限，可能不完整）"
    } else {
        ""
    };
    Ok(if read_only {
        format!("docker: 已进入 {remote}:/（sudo/root；容器未运行，只读；h 返回本地）{suffix}")
    } else {
        format!("docker: 已进入 {remote}:/（sudo/root；h 返回本地）{suffix}")
    })
}

/// REMOTE-CONTRACT §1：按名称连接并进入远端 VFS（`:remote <name>` 与列表 `l`/`Enter` 共用）。
pub(crate) fn enter_remote_by_name(
    state: &mut AppState,
    name: &str,
) -> Result<ExecOutcome, String> {
    // DOCKER-2：`:remote docker://<name>` 与 `:docker attach` 等价。
    if let Some(container) = name.strip_prefix("docker://") {
        if container.trim().is_empty() {
            return Err(
                "remote: 用法 :remote docker://<容器名>（:docker 无参列出容器）".to_owned(),
            );
        }
        let m = docker_attach(state, container)?;
        return Ok(ExecOutcome::Done { msg: Some(m) });
    }
    // 已有活动会话直接进入（避免重复连接）。
    if !state.remote_sessions.contains_key(name) {
        let all = crate::remote::config::resolve_all(
            &config::data_dir().join("remotes.toml"),
            &config::ssh_config_path(),
        );
        let entry = all
            .get(name)
            .ok_or_else(|| format!("remote: 未配置 `{name}`（:remote 无参查看）"))?;
        let root = entry.root.clone().unwrap_or_else(|| PathBuf::from("/"));
        match entry.protocol.as_deref() {
            Some(p) if p == crate::remote::mtp::PROTOCOL_MTP => {
                let path = entry
                    .root
                    .clone()
                    .unwrap_or_else(|| PathBuf::from(&entry.host));
                enter_mtp_physical(state, &path)?;
                return Ok(ExecOutcome::Done {
                    msg: Some(format!("remote: 已进入手机 MTP 目录 {name}（h 返回上级）")),
                });
            }
            Some(p) if p == crate::remote::adb::PROTOCOL_ADB => {
                let root = entry
                    .root
                    .clone()
                    .unwrap_or_else(|| PathBuf::from("/sdcard"));
                match crate::remote::adb::AdbFs::connect(&entry.host, Some(root.clone())) {
                    Ok(be) => {
                        register_remote_session(state, name, Box::new(be));
                        remote_enter(state, name, &root)?;
                        return Ok(ExecOutcome::Done {
                            msg: Some(format!("remote: 已进入手机 {name}（adb；h 返回本地目录）")),
                        });
                    }
                    Err(e) => return Err(format!("remote: 手机 adb 连接失败: {e}")),
                }
            }
            Some("ftp") => match crate::remote::ftp::FtpBackend::connect(entry.to_ftp_params()) {
                Ok(backend) => {
                    register_remote_session(state, name, Box::new(backend));
                    remote_enter(state, name, &root)?;
                    return Ok(ExecOutcome::Done {
                        msg: Some(format!("remote: 已进入 {name}（FTP；h 返回本地目录）")),
                    });
                }
                Err(e) => return Err(format!("remote: FTP 连接失败: {e}")),
            },
            Some("webdav") => {
                match crate::remote::webdav::WebDavBackend::connect(entry.to_webdav_params(name)) {
                    Ok(backend) => {
                        register_remote_session(state, name, Box::new(backend));
                        remote_enter(state, name, &root)?;
                        return Ok(ExecOutcome::Done {
                            msg: Some(format!("remote: 已进入 {name}（WebDAV；h 返回本地目录）")),
                        });
                    }
                    Err(e) => return Err(format!("remote: WebDAV 连接失败: {e}")),
                }
            }
            _ => {
                let params = entry.to_params(name);
                match remote_connect_enter(state, name, params) {
                    Ok(m) => return Ok(ExecOutcome::Done { msg: Some(m) }),
                    Err(RemoteConnectErr::Fingerprint { name, params, fp }) => {
                        return Ok(ExecOutcome::RemoteFingerprint {
                            name,
                            params: *params,
                            fp,
                        });
                    }
                    Err(RemoteConnectErr::Auth { name, params }) => {
                        return Ok(ExecOutcome::RemotePass {
                            name,
                            params: *params,
                        });
                    }
                    Err(RemoteConnectErr::Other(e)) => return Err(e),
                }
            }
        }
    }
    let root = crate::remote::config::load_remotes_toml(&config::data_dir().join("remotes.toml"))
        .get(name)
        .and_then(|e| e.root.clone())
        .unwrap_or_else(|| PathBuf::from("/"));
    remote_enter(state, name, &root)?;
    Ok(ExecOutcome::Done {
        msg: Some(format!("remote: 已进入 {name}（h 返回本地目录）")),
    })
}

/// PHONE-REMOTE：进入 MTP GVfs 挂载目录（已挂载为本地物理路径，直接复用本地目录链路）。
pub(crate) fn enter_mtp_physical(
    state: &mut AppState,
    path: &std::path::Path,
) -> Result<(), String> {
    if !path.is_dir() {
        return Err(format!(
            "remote: MTP 挂载路径不存在或已断开: {}",
            path.display()
        ));
    }
    let target = normalize_lexical(path);
    let cfg = state.config.clone();
    let tab = state.active_tab_mut();
    match tab.focus {
        crate::tab::Focus::Right => tab
            .right
            .navigate_to(Location::Physical(target), cfg)
            .map_err(|e| format!("remote: 打开 MTP 目录失败: {e}"))?,
        crate::tab::Focus::Left => tab
            .navigate_to(Location::Physical(target), cfg)
            .map_err(|e| format!("remote: 打开 MTP 目录失败: {e}"))?,
    }
    let tab_id = state.active;
    let side = state.active_side();
    record_live_visit(state, tab_id, side);
    Ok(())
}

/// 进入远端会话根目录（`:remote <name>`）：list 根目录 → 条目列表；
/// 记录 pre_remote（h 在远端根返回本地）。会话不存在 → 可读错误。
pub(crate) fn remote_enter(
    state: &mut AppState,
    name: &str,
    root: &std::path::Path,
) -> Result<(), String> {
    let Some(backend) = state.remote_sessions.get(name) else {
        return Err(format!(
            "remote: 未找到会话 `{name}`（:remote 无参列出已配置项）"
        ));
    };
    let items = backend.list(root).map_err(|e| format!("remote: {e}"))?;
    let focus = state.active_tab().focus;
    let cfg = state.config.clone();
    let tab = state.active_tab_mut();
    if tab.pre_remote.is_none() {
        tab.pre_remote = Some(if focus == crate::tab::Focus::Right {
            tab.right.location.clone()
        } else {
            tab.location.clone()
        });
    }
    // 轨迹管理同 navigate_to（截断 forward + 追加 + 落位），作用于焦点 pane。
    if focus == crate::tab::Focus::Right {
        let right = &mut tab.right;
        right.history.truncate(right.hist_pos + 1);
        right.history.push(Location::Remote {
            remote: name.to_owned(),
            path: root.to_path_buf(),
        });
        right.hist_pos = right.history.len() - 1;
        right.location = Location::Remote {
            remote: name.to_owned(),
            path: root.to_path_buf(),
        };
        right.entries = items
            .into_iter()
            .map(|i| remote_entry_to_file_item(root, i))
            .collect();
        right.cursor = 0;
        right.scroll = 0;
        right.on_parent_row = false;
        right.sort = None;
    } else {
        tab.history.truncate(tab.hist_pos + 1);
        tab.history.push(Location::Remote {
            remote: name.to_owned(),
            path: root.to_path_buf(),
        });
        tab.hist_pos = tab.history.len() - 1;
        tab.location = Location::Remote {
            remote: name.to_owned(),
            path: root.to_path_buf(),
        };
        tab.entries = items
            .into_iter()
            .map(|i| remote_entry_to_file_item(root, i))
            .collect();
        tab.cursor = 0;
        tab.scroll = 0;
        tab.on_parent_row = false;
        tab.sort = None;
    }
    let _ = cfg;
    Ok(())
}

/// 远端目录内导航：进入子目录 / 上级（沿用会话 list）。返回新远端路径。
/// M20-1：当前视图若为远端位置，返回其路径。ARCHIVE-RIGHT 对齐：取焦点栏
/// 位置（右栏远端时同样可用；投影期间焦点被置左，行为不变）。
pub(crate) fn current_remote_path(state: &AppState) -> Option<PathBuf> {
    match state.active_tab().focused_location() {
        Location::Remote { path, .. } => Some(path.clone()),
        _ => None,
    }
}

/// M32-1：远端操作连接类错误自动重连——`f` 以当前会话执行；返回连接
/// 类错误（Connect/Timeout）时按会话原参数重连一次，成功则替换会话并
/// 以新后端重试 `f`；重连失败/非连接类错误原样上浮。会话不在表（已
/// 断开无参数可解析）→ "会话已断开"。
pub(crate) fn remote_with_reconnect<R>(
    state: &mut AppState,
    name: &str,
    f: impl Fn(&dyn crate::remote::RemoteFs) -> Result<R, crate::remote::RemoteError>,
) -> Result<R, String> {
    // 第一遍：现有会话。
    let first = match state.remote_sessions.get(name) {
        Some(b) => f(b.as_ref()),
        None => return Err("remote: 会话已断开".to_owned()),
    };
    match first {
        Ok(v) => Ok(v),
        Err(e) if e.is_connection_class() => {
            // downcast 拿 SftpBackend（含 params/password 副本）重连；
            // Mock 测试后端无重连语义——原样放回并上浮错误。
            let any = state.remote_sessions.remove(name);
            let Some(b) = any else {
                return Err(format!("remote: {e}"));
            };
            match b
                .as_any()
                .and_then(|a| a.downcast_ref::<crate::remote::sftp::SftpBackend>())
            {
                Some(sb) => match sb.reconnect_from_params() {
                    Ok(nb) => {
                        state
                            .remote_sessions
                            .insert(name.to_owned(), std::sync::Arc::new(nb));
                    }
                    Err(e2) => {
                        state.remote_sessions.insert(name.to_owned(), b);
                        return Err(format!("remote: 重连失败: {e2}（原错误: {e}）"));
                    }
                },
                None => {
                    state.remote_sessions.insert(name.to_owned(), b);
                    return Err(format!("remote: {e}（该会话类型不支持自动重连）"));
                }
            }
            // 重连成功 → 替换会话并重试操作。
            let retry = match state.remote_sessions.get(name) {
                Some(b) => f(b.as_ref()),
                None => return Err("remote: 会话已断开".to_owned()),
            };
            retry.map_err(|e2| format!("remote: 重连后仍失败: {e2}"))
        }
        Err(e) => Err(format!("remote: {e}")),
    }
}

/// M32-3：远端条目加载（会话恢复用；remote_navigate 的数据段同源）。
/// 失败返回可读 Err（恢复调用方跳过该 tab）。
pub(crate) fn remote_load_entries(
    state: &mut AppState,
    name: &str,
    path: &std::path::Path,
) -> Result<Vec<crate::tab::FileItem>, String> {
    let items = remote_with_reconnect(state, name, |b| b.list(path))?;
    Ok(items
        .into_iter()
        .map(|i| remote_entry_to_file_item(path, i))
        .collect())
}

pub(crate) fn remote_navigate(state: &mut AppState, path: &std::path::Path) -> Result<(), String> {
    // M32-1：list 经重连包装（连接类错误自动重连一次后重试）。
    let (name, items) = {
        let tab = state.active_tab();
        let loc = if tab.focus == crate::tab::Focus::Right {
            &tab.right.location
        } else {
            &tab.location
        };
        let Location::Remote { remote, .. } = loc else {
            return Err("remote: 非远端视图".to_owned());
        };
        let name = remote.clone();
        let path_buf = path.to_path_buf();
        let items = remote_with_reconnect(state, &name, |b| b.list(&path_buf))?;
        (name, items)
    };
    let focus = state.active_tab().focus;
    let cfg = state.config.clone();
    let tab = state.active_tab_mut();
    let make_entries = |items: Vec<crate::remote::RemoteEntry>| {
        items
            .into_iter()
            .map(|i| remote_entry_to_file_item(path, i))
            .collect()
    };
    if focus == crate::tab::Focus::Right {
        let right = &mut tab.right;
        right.history.truncate(right.hist_pos + 1);
        right.history.push(Location::Remote {
            remote: name.clone(),
            path: path.to_path_buf(),
        });
        right.hist_pos = right.history.len() - 1;
        right.location = Location::Remote {
            remote: name,
            path: path.to_path_buf(),
        };
        right.entries = make_entries(items);
        right.cursor = 0;
        right.scroll = 0;
        right.on_parent_row = false;
    } else {
        tab.history.truncate(tab.hist_pos + 1);
        tab.history.push(Location::Remote {
            remote: name.clone(),
            path: path.to_path_buf(),
        });
        tab.hist_pos = tab.history.len() - 1;
        tab.location = Location::Remote {
            remote: name,
            path: path.to_path_buf(),
        };
        tab.entries = make_entries(items);
        tab.cursor = 0;
        tab.scroll = 0;
        tab.on_parent_row = false;
    }
    let _ = cfg;
    Ok(())
}

fn remote_path_key(path: &std::path::Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    let trimmed = s.trim_end_matches('/');
    if trimmed.is_empty() {
        "/".to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// 焦点栏 history 连续 Remote 段的起点即本次远端会话初始根（含配置 root/手机默认根）。
fn remote_root_in_history(
    history: &[Location],
    hist_pos: usize,
    remote: &str,
) -> Option<std::path::PathBuf> {
    let mut root = None;
    for loc in history.iter().take(hist_pos.saturating_add(1)).rev() {
        match loc {
            Location::Remote { remote: r, path } if r == remote => root = Some(path.clone()),
            _ => break,
        }
    }
    root
}

/// 远端 `h`：非根目录 → 上级；会话初始根目录 → 返回 pre_remote（本地目录）。
/// FIX-REMOTE-UX-4：左右栏一致（右栏使用 right.location/history）；初始根含配置 root。
pub(crate) fn remote_up(state: &mut AppState) -> Result<(), String> {
    let (name, parent, at_root) = {
        let tab = state.active_tab();
        let right_focus = tab.focus == crate::tab::Focus::Right;
        let (loc, history, hist_pos) = if right_focus {
            (&tab.right.location, &tab.right.history, tab.right.hist_pos)
        } else {
            (&tab.location, &tab.history, tab.hist_pos)
        };
        let Location::Remote { remote, path } = loc else {
            return Err("remote: 非远端视图".to_owned());
        };
        let parent = path
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("/"));
        let session_root = remote_root_in_history(history, hist_pos, remote);
        let at_root = parent == *path
            || path == &PathBuf::from("/")
            || session_root
                .as_deref()
                .is_some_and(|root| remote_path_key(root) == remote_path_key(path));
        (
            remote.clone(),
            if at_root { None } else { Some(parent) },
            at_root,
        )
    };
    if at_root {
        let back = state
            .active_tab()
            .pre_remote
            .clone()
            .unwrap_or_else(|| Location::Physical(std::env::current_dir().unwrap_or_default()));
        let cfg = state.config.clone();
        let tab = state.active_tab_mut();
        tab.pre_remote = None;
        tab.navigate_focused_to(back, cfg)
            .map_err(|e| format!("remote: {e}"))?;
        return Ok(());
    }
    let _ = &name;
    remote_navigate(state, &parent.unwrap_or_else(|| PathBuf::from("/")))
}

/// M19-2：恢复历史中的远端位置（histprev/histnext 目标为 Remote 时）——
/// 条目经会话重载；只移动游标不截断 forward。
pub(crate) fn remote_jump(state: &mut AppState, pos: usize) -> Result<(), String> {
    let (name, path, right) = {
        let tab = state.active_tab();
        match tab.focused_history().get(pos) {
            Some(Location::Remote { remote, path }) => (
                remote.clone(),
                path.clone(),
                tab.focus == crate::tab::Focus::Right,
            ),
            _ => return Err("remote: 历史目标不是远端位置".to_owned()),
        }
    };
    let items = {
        let Some(backend) = state.remote_sessions.get(&name) else {
            return Err("remote: 会话已断开".to_owned());
        };
        backend.list(&path).map_err(|e| format!("remote: {e}"))?
    };
    let entries: Vec<crate::tab::FileItem> = items
        .into_iter()
        .map(|i| crate::tab::FileItem {
            icon: crate::icons::icon_for(
                std::path::Path::new(&format!("{}/{}", path.display(), i.name)),
                crate::icons::IconTheme::Dark,
            ),
            name: i.name.clone(),
            is_dir: i.is_dir,
            // 远端元数据无链接/执行位：链接 false、可执行按扩展名近似（M21-F1）。
            is_link: false,
            is_exec: !i.is_dir && crate::tab::is_exec_name(&i.name),
            size: i.size,
            perm: String::new(),
            mtime: i.mtime,
        })
        .collect();
    let tab = state.active_tab_mut();
    let loc = Location::Remote { remote: name, path };
    if right {
        tab.right.hist_pos = pos;
        tab.right.location = loc;
        tab.right.entries = entries;
        tab.right.cursor = 0;
        tab.right.scroll = 0;
        tab.right.on_parent_row = false;
    } else {
        tab.hist_pos = pos;
        tab.location = loc;
        tab.entries = entries;
        tab.cursor = 0;
        tab.scroll = 0;
        tab.on_parent_row = false;
    }
    Ok(())
}

/// NAV-3/M19-2：历史后退/前进统一入口——作用于焦点 pane 历史；目标为远端
/// 位置走 remote_jump（会话重载），否则 hist_jump；移动成功更新状态栏消息。
pub(crate) fn hist_move(
    state: &mut AppState,
    forward: bool,
    msg: &mut Option<String>,
) -> Result<(), String> {
    let tab = state.active_tab();
    let pos = tab.focused_hist_pos();
    let target_pos = if forward {
        pos + 1
    } else {
        pos.saturating_sub(1)
    };
    let target_is_remote = matches!(
        tab.focused_history().get(target_pos),
        Some(Location::Remote { .. })
    );
    let moved = if target_is_remote {
        remote_jump(state, target_pos).map(|_| true)
    } else {
        let cfg = state.config.clone();
        state
            .active_tab_mut()
            .focused_hist_jump(forward, cfg)
            .map_err(|e| format!("hist: {e}"))
    };
    let moved =
        moved.map_err(|e| format!("{}: {e}", if forward { "histnext" } else { "histprev" }))?;
    if moved {
        let (pos, len) = {
            let tab = state.active_tab();
            (tab.focused_hist_pos(), tab.focused_history().len())
        };
        *msg = Some(format!(
            "{} {}/{}",
            if forward { "前进" } else { "后退" },
            pos + 1,
            len
        ));
    } else {
        *msg = Some(if forward {
            "无前进历史".to_owned()
        } else {
            "无后退历史".to_owned()
        });
    }
    Ok(())
}

/// 取当前 tab **焦点 pane** 的物理操作基准目录（M14-1：文件操作作用于
/// 焦点 pane）；归档视图只读（M7 边界），返回错误提示。
pub(crate) fn physical_base(state: &AppState) -> Result<PathBuf, String> {
    let tab = state.active_tab();
    // M14-1：焦点 pane 基准目录（focus_base）；归档视图只读（M7 边界）。
    if matches!(tab.focus, crate::tab::Focus::Right)
        && matches!(tab.right.location, Location::Archive { .. })
    {
        return Err(crate::i18n::archive_readonly());
    }
    if matches!(tab.focus, crate::tab::Focus::Left)
        && matches!(tab.location, Location::Archive { .. })
    {
        return Err(crate::i18n::archive_readonly());
    }
    Ok(tab.focus_base().to_path_buf())
}

/// M47-3：对侧 pane 的物理基准目录——`:archive` 的产物落在对侧栏。
/// 归档/远端视图取其 host/path 基准（写入 host 目录本身，不写归档内）。
pub(crate) fn opposite_physical_base(state: &AppState) -> PathBuf {
    let tab = state.active_tab();
    let location = if tab.focus == crate::tab::Focus::Right {
        &tab.location
    } else {
        &tab.right.location
    };
    location.base_dir().to_path_buf()
}

// ── M16 NAV-1 / M25-2：' 快速跳转与 marks/bookmark（frecency keyword） ──────

/// FIX-BMARK-TAG-2：焦点 pane 上的 mark/bmark 目标解析——集中实现
/// `m<char>` 与 `:bmark` 共用语义：仅物理视图；`..` 行 = 当前目录（dir），
/// 否则光标条目（目录 dir / 文件 file）。路径内部统一 `/`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MarkTargetError {
    NotPhysical,
    NoSelection,
}

fn focused_physical_mark_target(tab: &Tab) -> Result<(String, &'static str), MarkTargetError> {
    let location = tab.focused_location();
    if !matches!(location, Location::Physical(_)) {
        return Err(MarkTargetError::NotPhysical);
    }
    let on_parent = tab.focused_on_parent_row();
    let path = if on_parent {
        location.base_dir().to_path_buf()
    } else if let Some(item) = tab.focused_entries().get(tab.focused_cursor()) {
        location.base_dir().join(&item.name)
    } else {
        return Err(MarkTargetError::NoSelection);
    };
    let is_dir = on_parent
        || tab
            .focused_entries()
            .get(tab.focused_cursor())
            .is_some_and(|i| i.is_dir);
    let topic = if is_dir { "dir" } else { "file" };
    Ok((path.to_string_lossy().replace('\\', "/"), topic))
}

/// FIX-BMARK-TAG-2：frecency DB / 降级 pending 路径（生产走平台默认；
/// 测试可经 `AppState.frecency_db_override` 注入 TempDir，隔离宿主数据）。
fn frecency_paths_for_state(state: &AppState) -> (PathBuf, PathBuf) {
    let db = state
        .frecency_db_override
        .clone()
        .unwrap_or_else(config::frecency_db_path);
    let pending = db.parent().unwrap_or(Path::new(".")).join("events.pending");
    (db, pending)
}

/// UX-FIX-1219：删除物理路径后移除对应 frecency 记录；目录按前缀递归。
fn remove_frecency_for_deleted_path(
    state: &AppState,
    path: &Path,
    is_dir: bool,
) -> Vec<(String, String)> {
    let (db, _) = frecency_paths_for_state(state);
    let target = path.to_string_lossy().replace('\\', "/");
    crate::frecency::remove_path_entries_at(&db, &[target], is_dir)
}

/// UX-FIX-1219：撤销删除时恢复被移除的 frecency 记录（路径注入与删除同源）。
fn restore_frecency_for_state(state: &AppState, entries: &[(String, String)]) {
    if entries.is_empty() {
        return;
    }
    let (db, _) = frecency_paths_for_state(state);
    let _ = crate::frecency::restore_entries_at(&db, entries);
}

fn set_keyword_in_state(
    state: &AppState,
    path: &str,
    topic: &str,
    keyword: &str,
) -> std::io::Result<()> {
    let (db, pending) = frecency_paths_for_state(state);
    crate::frecency::set_keyword_topic_at(&db, &pending, path, topic, keyword)
}

/// FIX-BMARK-TAG-2：路径书签命令（`'` / `:bmarks` / `:bmgo` / `:delbmarks`）
/// 只处理 `dir`/`file` 条目；`cmd` topic 命令书签由 `:cmdmark` 独立管理。
fn load_path_bookmark_entries(
    state: &AppState,
) -> Result<Vec<crate::frecency::ScoredEntry>, String> {
    Ok(without_cmd_topic(load_jump_entries(
        state,
        JumpKind::Unified,
    )?))
}

/// FIX-BMARK-TAG-2：`:delbmarks!` 参数归一化——`~` 展开、相对路径锚定
/// 焦点 pane 基准目录、词法归一化（`.`/`..` 与重复斜杠）、统一 `/`。
fn normalize_bookmark_arg(state: &AppState, raw: &str) -> String {
    let base = state.active_tab().focus_base().to_path_buf();
    let expanded = expand_home_arg(raw).replace('\\', "/");
    let p = PathBuf::from(expanded);
    let abs = if p.is_absolute() { p } else { base.join(p) };
    normalize_lexical(&abs).to_string_lossy().replace('\\', "/")
}

fn normalize_stored_bookmark_path(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    let p = PathBuf::from(&normalized);
    if p.is_absolute() {
        normalize_lexical(&p).to_string_lossy().replace('\\', "/")
    } else {
        normalized
    }
}

/// NAV-1/M25-2 纯函数：从重放条目中取 keyword 精确匹配的**最高排名条目**
/// （目录与文件都参与——跳转语义由 `jump_to` 按 topic 分派：目录 cd、
/// 文件父目录定位光标；cmd topic 命令书签不参与路径跳转）。候选 keyword
/// 相同 → 档位相同（Grade 6 书签）→ 分数即唯一区分；平分按路径字典序
/// 取前（确定性）。注意 cmp_ranked 是降序比较器，不能直接喂 max_by。
pub(crate) fn quickjump_target<'a>(
    entries: &'a [crate::frecency::ScoredEntry],
    keyword: &str,
) -> Option<&'a crate::frecency::ScoredEntry> {
    entries
        .iter()
        .filter(|e| e.topic != "cmd" && e.keyword == keyword)
        .max_by(|a, b| a.score.total_cmp(&b.score).then(b.path.cmp(&a.path)))
}

/// `'`+字符：keyword 直达——配置别名优先，缺省即字符本身。
/// 跳转语义由 `jump_to` 分派：目录 cd（等价 :cd）、文件父目录定位光标
/// （M8-12 语义）；未命中提示不静默。
pub(crate) fn quickjump(state: &mut AppState, c: char, msg: &mut Option<String>) {
    let target_kw = config::quickjump_alias(c).unwrap_or_else(|| c.to_string());
    let entries = match load_path_bookmark_entries(state) {
        Ok(entries) => entries,
        Err(e) => {
            *msg = Some(e);
            return;
        }
    };
    let Some(entry) = quickjump_target(&entries, &target_kw) else {
        *msg = Some(format!(
            "无 keyword {target_kw} 的条目（m<char> / :bmark 设置）"
        ));
        return;
    };
    let entry = entry.clone();
    match jump_to(state, &entry) {
        Ok(m) => *msg = Some(m),
        Err(e) => *msg = Some(e),
    }
}

// ── M25-2：marks / bookmark（frecency keyword 数据的命令视图） ───────────────

/// marks 合法字符：字母与数字（vifm marks 口径；多字符 tag 亦限字母数字，
/// 多字符 keyword 在 `o`/`:j`/`:J` 搜索中享有高优先级匹配）。
pub(crate) fn valid_mark_keyword(kw: &str) -> bool {
    !kw.is_empty() && kw.chars().all(|c| c.is_ascii_alphanumeric())
}

/// M25-2：`m<char>`——当前光标条目以 keyword=<char> 写入 frecency redb
/// （与 bookmark/keyword 共用 `EntryRecord.keyword`；`..` 行 = 当前目录）。
/// 仅物理视图（归档/远端/结果/树视图不记录）。
pub(crate) fn mark_set(state: &mut AppState, c: char, msg: &mut Option<String>) {
    if !c.is_ascii_alphanumeric() {
        *msg = Some(format!("marks 字符限字母与数字（收到 {c}）"));
        return;
    }
    let (path_str, topic) = match focused_physical_mark_target(state.active_tab()) {
        Ok(target) => target,
        Err(MarkTargetError::NotPhysical) => {
            *msg = Some("marks 仅物理视图可用（归档/远端/结果/树视图不记录）".to_owned());
            return;
        }
        Err(MarkTargetError::NoSelection) => {
            *msg = Some("无选中条目".to_owned());
            return;
        }
    };
    match set_keyword_in_state(state, &path_str, topic, &c.to_string()) {
        Ok(()) => *msg = Some(format!("已标记 {c}: {path_str}")),
        Err(e) => *msg = Some(format!("标记失败: {e}")),
    }
}

/// M25-2/FIX-BMARK-TAG：`:bmark <tag>`（单 tag）——与 `m<char>` 同语义作用于
/// 焦点物理视图：`..` 行 = 当前目录，否则光标条目（目录/文件分别写 dir/file
/// topic）。tag 限字母数字；单条记录仅存一个 keyword，多参数明确拒绝。
pub(crate) fn bmark_set(state: &mut AppState, tags: &[String]) -> Result<String, String> {
    if tags.is_empty() {
        return Err("bmark: 缺少 tag（:bmark <tag>）".to_owned());
    }
    if tags.len() > 1 {
        return Err(format!(
            "bmark: 仅支持单个 tag（:bmark <tag>），收到 {} 个",
            tags.len()
        ));
    }
    let tag = &tags[0];
    if !valid_mark_keyword(tag) {
        return Err(format!("bmark: tag `{tag}` 限字母与数字"));
    }
    let (path, topic) = match focused_physical_mark_target(state.active_tab()) {
        Ok(target) => target,
        Err(MarkTargetError::NotPhysical) => {
            return Err("bmark 仅物理视图可用（远端/归档不记录）".to_owned());
        }
        Err(MarkTargetError::NoSelection) => {
            return Err("bmark: 无选中条目".to_owned());
        }
    };
    set_keyword_in_state(state, &path, topic, tag).map_err(|e| format!("bmark 失败: {e}"))?;
    Ok(format!("已标记 {tag}: {path}"))
}

/// M25-2：`:bmarks [tag...]`——列出书签（无参 = 全部；有参 = 指定 tag）。
pub(crate) fn bmarks_list(state: &mut AppState, tags: &[String]) -> Result<String, String> {
    let entries = load_path_bookmark_entries(state)?;
    let mut lines: Vec<String> = Vec::new();
    for e in &entries {
        if e.keyword.is_empty() {
            continue;
        }
        if !tags.is_empty() && !tags.contains(&e.keyword) {
            continue;
        }
        lines.push(format!("{} {}", e.keyword, e.path));
    }
    if lines.is_empty() {
        return Ok("无书签（m<char> / :bmark 设置）".to_owned());
    }
    Ok(lines.join("；"))
}

/// M25-2：`:bmgo <tag> [tag2...]`——按序取首个有书签条目的最高排名项跳转
/// （目录 cd / 文件定位，同 `'<char>` 语义）。
pub(crate) fn bmgo(state: &mut AppState, tags: &[String]) -> Result<String, String> {
    if tags.is_empty() {
        return Err("bmgo: 缺少 tag（:bmgo <tag> [tag2...]）".to_owned());
    }
    let entries = load_path_bookmark_entries(state)?;
    for t in tags {
        if let Some(entry) = quickjump_target(&entries, t) {
            let entry = entry.clone();
            return jump_to(state, &entry);
        }
    }
    Err(format!(
        "无 tag {} 的书签（:bmarks 查看；m<char> / :bmark 设置）",
        tags.join(" ")
    ))
}

/// M25-2：`:delbmarks [tag...]`（无参 = 全部书签）/ `:delbmarks! <path...>`
/// （按路径清除）。清除 = 追加空 keyword 事件（保留累积分数，M23-2 语义）。
pub(crate) fn delbmarks(
    state: &mut AppState,
    force_paths: &[String],
    tags: &[String],
) -> Result<String, String> {
    let entries = load_path_bookmark_entries(state)?;
    if !force_paths.is_empty() {
        let mut cleared = 0usize;
        for p in force_paths {
            let target = normalize_bookmark_arg(state, p);
            for e in entries.iter().filter(|e| {
                !e.keyword.is_empty() && normalize_stored_bookmark_path(&e.path) == target
            }) {
                set_keyword_in_state(state, &e.path, &e.topic, "")
                    .map_err(|err| format!("delbmarks 失败: {err}"))?;
                cleared += 1;
            }
        }
        if cleared == 0 {
            return Err(format!("路径无书签: {}", force_paths.join(" ")));
        }
        return Ok(format!("已清除 {cleared} 条书签"));
    }
    let targets: Vec<crate::frecency::ScoredEntry> = entries
        .iter()
        .filter(|e| !e.keyword.is_empty() && (tags.is_empty() || tags.contains(&e.keyword)))
        .cloned()
        .collect();
    if targets.is_empty() {
        return Err("无书签可清除".to_owned());
    }
    let mut cleared = 0usize;
    for e in &targets {
        set_keyword_in_state(state, &e.path, &e.topic, "")
            .map_err(|err| format!("delbmarks 失败: {err}"))?;
        cleared += 1;
    }
    Ok(format!("已清除 {cleared} 条书签"))
}

// ── M8-12：跳转选择器（o 合一 / :j 仅目录 / :J 仅文件） ─────────────────────

/// M45-5a：跳转选择器剔除 cmd topic（命令文本不可 jump_to）；
/// 命令书签 `'` 展开走独立路径（frecency::cmd_bookmark），不受此影响。
pub(crate) fn without_cmd_topic(
    entries: Vec<crate::frecency::ScoredEntry>,
) -> Vec<crate::frecency::ScoredEntry> {
    entries.into_iter().filter(|e| e.topic != "cmd").collect()
}

/// 选择器数据（纯只读）：按视角从 frecency 存储加载并排名。
/// Unified = 合一表 + 全局统一时钟（全部条目混合排名）；
/// Dir/File = 仅对应 topic + 独立类型时钟。交互与 `pick` 一致（分级 + aging）。
pub(crate) fn load_jump_entries(
    state: &AppState,
    kind: JumpKind,
) -> Result<Vec<crate::frecency::ScoredEntry>, String> {
    // AUDIT-1：跳转选择器与 pick 同源只读（不合并 pending、不写库）；
    // 库缺失（无 frecency 数据）→ 空选择器。
    let store_result = if let Some(path) = &state.frecency_db_override {
        crate::frecency::open_store_readonly_at(path)
    } else {
        crate::frecency::open_store_readonly()
    };
    let store = match store_result {
        Ok(Some(store)) => store,
        Ok(None) => return Ok(Vec::new()),
        Err(e) => return Err(format!("frecency 存储打开失败: {e}")),
    };
    let snapshot = store
        .snapshot_all()
        .map_err(|e| format!("snapshot 读取失败: {e}"))?;
    let since = store
        .last_compaction()
        .map_err(|e| format!("游标读取失败: {e}"))?;
    let events = store
        .events_since(since)
        .map_err(|e| format!("事件读取失败: {e}"))?;
    let all = match kind {
        JumpKind::Unified => {
            let now = store
                .global_tick()
                .map_err(|e| format!("时钟读取失败: {e}"))?;
            crate::frecency::replay_unified(&snapshot, &events, now)
        }
        JumpKind::Recent => {
            // M16 NAV-4：近期视角——统一重放 + 会话内合并，按最后访问倒序。
            let now = store
                .global_tick()
                .map_err(|e| format!("时钟读取失败: {e}"))?;
            let mut entries = crate::frecency::replay_unified(&snapshot, &events, now);
            merge_session_visits(&mut entries, state);
            entries.sort_by(|a, b| {
                b.last_visit
                    .cmp(&a.last_visit)
                    .then_with(|| b.score.total_cmp(&a.score))
            });
            entries
        }
        JumpKind::Dir | JumpKind::File => {
            let now_dir = store
                .type_tick("dir")
                .map_err(|e| format!("时钟读取失败: {e}"))?;
            let now_file = store
                .type_tick("file")
                .map_err(|e| format!("时钟读取失败: {e}"))?;
            let now_cmd = store
                .type_tick("cmd")
                .map_err(|e| format!("时钟读取失败: {e}"))?;
            let topic = if kind == JumpKind::Dir { "dir" } else { "file" };
            crate::frecency::replay(&snapshot, &events, now_dir, now_file, now_cmd)
                .into_iter()
                .filter(|e| e.topic == topic)
                .collect()
        }
    };
    Ok(all)
}

/// M16 NAV-4：会话内访问合并——各 tab 的 history（Physical）按轨迹顺序
/// 赋予递增时间戳（基准 = 当前墙钟 -1 小时，严格新于大多数已写盘事件），
/// Recent 视角即时可见会话内跳转。只影响 last_visit，不写任何存储。
pub(crate) fn merge_session_visits(
    entries: &mut Vec<crate::frecency::ScoredEntry>,
    state: &AppState,
) {
    let base = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .saturating_sub(3600);
    let mut seq = 0u64;
    for tab in &state.tabs {
        // FIX-1222：左右 pane 各自 history 都并入会话近期访问。
        for loc in tab.history.iter().chain(tab.right.history.iter()) {
            let Location::Physical(p) = loc else {
                continue;
            };
            let path = p.to_string_lossy().replace('\\', "/");
            seq += 1;
            let ts = base.saturating_add(seq);
            match entries
                .iter_mut()
                .find(|e| e.topic == "dir" && e.path == path)
            {
                Some(e) => e.last_visit = e.last_visit.max(ts),
                None => {
                    let snap = crate::frecency::SnapshotEntry {
                        path: path.clone(),
                        topic: "dir".to_owned(),
                        keyword: String::new(),
                        score: 0.0,
                        tick: 0,
                        clock: 0,
                    };
                    let mut e = crate::frecency::ScoredEntry::from_snapshot(&snap, "");
                    e.last_visit = ts;
                    entries.push(e);
                }
            }
        }
    }
}

/// 选择器实时筛选（与 pick 的分级一致）：空查询全部显示，非空按分级
/// （0–7 档）过滤并重新排名。
pub(crate) fn filter_jump(
    entries: &[crate::frecency::ScoredEntry],
    query: &str,
) -> Vec<crate::frecency::ScoredEntry> {
    if query.is_empty() {
        return entries.to_vec();
    }
    // M23-1：多词分级过滤——grade_for_multi 优先，无命中降级整串匹配；
    // 命中条目的 grade 更新（ranked 按 grade 降序 → 同档保持传入序）。
    let mut out: Vec<crate::frecency::ScoredEntry> = entries
        .iter()
        .filter_map(|e| {
            let snap = crate::frecency::SnapshotEntry {
                path: e.path.clone(),
                topic: e.topic.clone(),
                keyword: e.keyword.clone(),
                score: 0.0,
                tick: 0,
                clock: 0,
            };
            let g = crate::frecency::grade_for_multi(&snap, query);
            let g = if g != crate::frecency::Grade::None {
                g
            } else {
                crate::frecency::grade_for(&snap, query)
            };
            if g == crate::frecency::Grade::None {
                return None;
            }
            let mut e2 = e.clone();
            e2.grade = g;
            Some(e2)
        })
        .collect();
    crate::frecency::ranked(&mut out);
    out
}

/// RECENT-2/3：`o` 面板可见条目——按 SortMode 过滤；Recent 模式保持
/// `last_visit` 时间倒序（同分按 score 降序，与 `load_jump_entries` 同源）。
pub(crate) fn filter_frecency_pane(
    pane: &crate::tab::FrecencyPane,
) -> Vec<crate::frecency::ScoredEntry> {
    let mut out = filter_jump(&pane.entries, &pane.query);
    if pane.sort_mode == crate::tab::FrecencySortMode::Recent {
        out.sort_by(|a, b| {
            b.last_visit
                .cmp(&a.last_visit)
                .then_with(|| b.score.total_cmp(&a.score))
        });
    }
    out
}

/// 选定执行（M8-12，纯导航语义）：目录 → cd；文件 → 切到父目录并定位光标。
pub(crate) fn jump_to(
    state: &mut AppState,
    entry: &crate::frecency::ScoredEntry,
) -> Result<String, String> {
    let cfg = state.config.clone();
    let target = PathBuf::from(&entry.path);
    if entry.topic == "dir" {
        if !target.is_dir() {
            return Err(format!("目录已不存在: {}", entry.path));
        }
        let tab = state.active_tab_mut();
        // FIX-1222：跳转写入焦点 pane 且按真实导航入历史（左右 pane 各自栈）。
        let loc = Location::Physical(target.clone());
        if tab.focus == crate::tab::Focus::Right {
            tab.right
                .navigate_to(loc, cfg)
                .map_err(|e| format!("跳转失败: {e}"))?;
        } else {
            tab.navigate_to(loc, cfg)
                .map_err(|e| format!("跳转失败: {e}"))?;
        }
        let tab_id = state.active;
        let side = state.active_side();
        record_live_visit_path(state, tab_id, side, &target);
        Ok(format!("跳转目录 {}", entry.path))
    } else {
        let parent = target
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .ok_or_else(|| format!("无父目录: {}", entry.path))?
            .to_path_buf();
        if !parent.is_dir() {
            return Err(format!("父目录已不存在: {}", parent.display()));
        }
        let leaf = target
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .ok_or_else(|| format!("无文件名: {}", entry.path))?;
        let tab = state.active_tab_mut();
        let parent_loc = Location::Physical(parent.clone());
        let found = if tab.focus == crate::tab::Focus::Right {
            if tab.right.location.base_dir() != parent {
                tab.right
                    .navigate_to(parent_loc, cfg)
                    .map_err(|e| format!("跳转失败: {e}"))?;
            }
            if let Some(idx) = tab.right.entries.iter().position(|e| e.name == leaf) {
                tab.right.cursor = idx;
                true
            } else {
                false
            }
        } else {
            if tab.location.base_dir() != parent {
                tab.navigate_to(parent_loc, cfg)
                    .map_err(|e| format!("跳转失败: {e}"))?;
            }
            if let Some(idx) = tab.entries.iter().position(|e| e.name == leaf) {
                tab.cursor = idx;
                true
            } else {
                false
            }
        };
        if !found {
            return Err(format!("文件不可见（已删除或被过滤）: {}", entry.path));
        }
        let tab_id = state.active;
        record_file_open(state, tab_id, &target);
        Ok(format!("定位 {}", entry.path))
    }
}

/// M38-5：命名搜索子命令（`:find save <名>` / `:find load <名>`；仅内存
/// 不跨会话，同名覆盖；load 未命中时列出已保存名）。
fn named_find_op(state: &mut AppState, op: &str, name: &str) -> Result<ExecOutcome, String> {
    if name.is_empty() || name.chars().count() > 64 {
        return Err("find: 命名搜索名需 1–64 字符".to_owned());
    }
    if op == "save" {
        // FIND-UNIFY：save 从 LiveFind（:find / O 当前结果）取数据。
        let lf = state.live_find.as_ref().map(|lf| {
            let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let (_tx, rx) = std::sync::mpsc::channel();
            crate::state::LiveFindState {
                root: lf.root.clone(),
                query: lf.query.clone(),
                mode: lf.mode,
                all: lf.all.clone(),
                filtered: lf.filtered.clone(),
                cursor: lf.cursor,
                scanning: false,
                truncated: lf.truncated,
                stop,
                rx,
                visual: lf.visual,
                tags: lf.tags.clone(),
                y_pending: false,
                y_count: None,
                folded: lf.folded,
                d_pending: false,
                z_pending: false,
                g_pending: None,
                preview: crate::tab::ViewerState::default(),
                preview_lines: Vec::new(),
                viewer_search: None,
                preview_open: lf.preview_open,
                cmd_origin_tab: None,
                preview_debounce_since: None,
                id: lf.id,
            }
        });
        if let Some(lf) = lf {
            let n = lf.all.len();
            state.named_searches.insert(
                name.to_owned(),
                crate::search::SearchResults {
                    kind: lf.mode,
                    query: lf.query.clone(),
                    root: lf.root.clone(),
                    items: lf.all.clone(),
                    truncated: false,
                },
            );
            return Ok(ExecOutcome::Done {
                msg: Some(format!(
                    "find: 已保存 {n} 条结果为“{name}”（模式 {}；仅本会话）",
                    lf.query
                )),
            });
        }
        let results = state
            .active_tab()
            .results
            .clone()
            .ok_or_else(|| "find: save 需当前结果视图（先执行 :find）".to_owned())?;
        let n = results.items.len();
        let query = results.query.clone();
        state.named_searches.insert(name.to_owned(), results);
        return Ok(ExecOutcome::Done {
            msg: Some(format!(
                "find: 已保存 {n} 条结果为“{name}”（模式 {query}；仅本会话）"
            )),
        });
    }
    let Some(results) = state.named_searches.get(name).cloned() else {
        let names: Vec<&str> = state.named_searches.keys().map(|s| s.as_str()).collect();
        let hint = if names.is_empty() {
            "（尚无保存）".to_owned()
        } else {
            format!("（已保存：{}）", names.join("、"))
        };
        return Err(format!("find: 未找到命名搜索“{name}”{hint}"));
    };
    let n = results.items.len();
    state.active_tab_mut().enter_results(
        results.kind,
        results.query.clone(),
        results.root.clone(),
        results.items,
        results.truncated,
    );
    Ok(ExecOutcome::Done {
        msg: Some(format!("find: 已载入“{name}”（{n} 条）")),
    })
}

/// 执行最小 `:` 命令（M1-5/M2-6）。
/// M45-5c：`:` 命令行已知命令名（Tab 命令名补全用）。当前 exec 分派无
/// 集中注册表，此表按 match 臂手工维护；新增命令须同步（SIMPLIFIED）。
/// M50-1：命令名 + 描述（从内嵌 help.txt 解析，避免描述重复维护）。
/// 返回按 COMMAND_NAMES 顺序排列的 `(name, description)`；missing 用空串。
pub(crate) fn command_infos() -> Vec<(String, String)> {
    static INFOS: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
    INFOS
        .get_or_init(|| {
            COMMAND_NAMES
                .iter()
                .map(|name| {
                    let needle = format!(":{name}");
                    let desc = crate::app::render::HELP_TEXT
                        .lines()
                        .find_map(|line| {
                            let t = line.trim();
                            // M78-3：兼容同一行并列多个命令（如历史 :tabnew / :tabclose）。
                            if t.starts_with(&needle) || t.contains(&format!("{needle} ")) {
                                // 至少两个空格后才是描述（帮助文本固定格式）。
                                t.split_once("  ").map(|(_, d)| d.trim())
                            } else {
                                None
                            }
                        })
                        // M78-3：内部命令即使缺说明也不落入路径候选的「文件/路径」兜底。
                        .unwrap_or("")
                        .to_owned();
                    let desc = if desc.is_empty() {
                        format!(":{name}")
                    } else {
                        desc
                    };
                    ((*name).to_owned(), desc)
                })
                .collect()
        })
        .clone()
}

/// CMD-EXT-2/3：内部命令静态参数 Schema（Rust 表）。
/// 元组：(命令名, 上方说明, [(参数候选, 说明)])。
/// 维护方式：新增命令时在此表加一行（参数名/候选值/说明），并同步 `src/app/help.txt`
/// 与 `docs/GUIDE.md` 命令模式段；候选仅填充文本，不做语义校验。
type ArgSchema = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

pub(crate) static CMD_ARG_SCHEMAS: &[ArgSchema] = &[
    (
        "archive",
        ":archive [left|right|/目标目录] [格式] <名> [checksum=md5|sha256|none] — 打包目录为归档",
        &[
            ("left", "打包焦点栏目录"),
            ("right", "打包另一侧目录"),
            ("checksum=md5", "附加 MD5 校验和"),
            ("checksum=sha256", "附加 SHA-256 校验和"),
            ("checksum=none", "不生成校验和"),
        ],
    ),
    (
        "sync",
        ":sync [l2r|r2l] [--apply] [--delete] — 两栏目录同步",
        &[
            ("l2r", "左栏同步到右栏"),
            ("r2l", "右栏同步到左栏"),
            ("--apply", "实际应用同步（否则仅预览）"),
            ("--delete", "同步时删除目标多余条目"),
        ],
    ),
    (
        "extract",
        ":extract [目录] — 归档解压到磁盘（缺省对侧 pane，u 可撤销）",
        &[("left", "解压到左栏目录"), ("right", "解压到右栏目录")],
    ),
    (
        "find",
        ":find {模式} — 递归文件名查找（结果虚拟目录，上限 1 万）",
        &[
            ("--case-sensitive", "区分大小写"),
            ("--max-depth=", "限制递归深度"),
        ],
    ),
    (
        "grep",
        ":grep {模式} — 内容搜索（regex；上限 1 万；有 t/v 选中只检索选中条目）",
        &[
            ("--case-sensitive", "区分大小写"),
            ("--fixed-strings", "按字面量匹配（非 regex）"),
            ("--glob=", "限定文件通配模式"),
        ],
    ),
    (
        "chmod",
        ":chmod [-R] <mode> — 批量属性（八进制/符号 u+x；POSIX only）",
        &[
            ("-R", "递归应用到子目录"),
            ("u+x", "给属主添加执行权限"),
            ("755", "八进制权限 755"),
        ],
    ),
    (
        "du",
        ":du — 磁盘占用（总计 + top-5）",
        &[("--top=", "显示前 N 项（默认 5）")],
    ),
    (
        "dup",
        ":dup — 查重（SHA-256 精确比对）",
        &[("--min-size=", "仅比较大于等于指定大小的条目")],
    ),
    (
        "lang",
        ":lang [zh-CN|en-US|auto] — 热切换界面语言（无参=auto）",
        &[
            ("zh-CN", "中文（默认与唯一事实源）"),
            ("en-US", "英文（派生初稿）"),
            ("auto", "回到系统语言自动选择（无参同义）"),
        ],
    ),
    (
        "messages",
        ":messages [clear] — 查看进程内操作日志（内存缓存，不落盘）",
        &[("clear", "清空内存操作日志")],
    ),
];

/// CMD-EXT-2：查询内部命令的参数信息（说明 + 候选）。
pub(crate) fn internal_arg_info(name: &str) -> Option<(String, Vec<(String, String)>)> {
    CMD_ARG_SCHEMAS
        .iter()
        .find(|(n, _, _)| *n == name)
        .map(|(_, help, args)| {
            (
                (*help).to_owned(),
                args.iter()
                    .map(|(v, d)| ((*v).to_owned(), (*d).to_owned()))
                    .collect(),
            )
        })
}

/// CMD-EXT-2：外部命令补全项是完整命令行（可能带空白/参数），非空即视为已匹配。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn is_external_command_line(selected: &str) -> bool {
    !selected.trim().is_empty()
}

/// CMD-EXT-4：外部命令 `--help` 轻量解析（纯函数，便于回归测试）。
/// 启发式：逐行取以 `-` 开头的 token 作参数名，行其余作说明；去重、限 40 条。
/// 不追求准确率，不解析 man，不执行 shell。
pub(crate) fn parse_help_output(output: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for line in output.lines() {
        let t = line.trim();
        if t.len() > 200 {
            continue;
        }
        let mut per_line = 0;
        for raw in t.split_whitespace() {
            if per_line >= 3 {
                break;
            }
            let token = raw.trim_end_matches([',', ':', ';']);
            if token.starts_with('-')
                && token.len() > 1
                && token
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_=./".contains(c))
                && seen.insert(token.to_owned())
            {
                let desc = t.split_once(raw).map(|(_, rest)| rest.trim()).unwrap_or("");
                out.push((token.to_owned(), desc.to_owned()));
                per_line += 1;
            }
        }
        if out.len() >= 40 {
            break;
        }
    }
    out
}

/// CMD-EXT-4：单命令解析结果类型（说明 + 参数候选）。
type ArgHelp = (String, Vec<(String, String)>);

/// CMD-EXT-4：按命令名缓存的 `--help` 解析（含失败结果，避免重复执行）。
static EXTERNAL_HELP_CACHE: std::sync::OnceLock<
    std::sync::Mutex<std::collections::HashMap<String, ArgHelp>>,
> = std::sync::OnceLock::new();

/// CMD-EXT-4：执行一次 `--help`（失败再试 `-h`）并解析；注入 runner 便于测试。
pub(crate) fn external_arg_help_with<F>(selected: &str, run: F) -> (String, Vec<(String, String)>)
where
    F: Fn(&str, &str) -> Option<String>,
{
    let program = selected
        .trim()
        .trim_start_matches('!')
        .split_whitespace()
        .next()
        .unwrap_or("");
    if program.is_empty() {
        return ("无参数信息".to_owned(), Vec::new());
    }
    let output = run(program, "--help")
        .or_else(|| run(program, "-h"))
        .unwrap_or_default();
    let args = parse_help_output(&output);
    let help = if args.is_empty() {
        format!("{program}：无参数信息")
    } else {
        format!("{program} --help（轻量提取 {} 项）", args.len())
    };
    (help, args)
}

/// CMD-EXT-4：带缓存的解析（注入 map 便于测试缓存命中，不重复执行 --help）。
pub(crate) fn external_arg_help_memo<F>(
    selected: &str,
    map: &mut std::collections::HashMap<String, ArgHelp>,
    run: F,
) -> (String, Vec<(String, String)>)
where
    F: Fn(&str, &str) -> Option<String>,
{
    let program = selected
        .trim()
        .trim_start_matches('!')
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_owned();
    if let Some(hit) = map.get(&program) {
        return hit.clone();
    }
    let result = external_arg_help_with(selected, run);
    map.insert(program, result.clone());
    result
}

/// CMD-EXT-4：外部命令参数信息入口（真实进程 runner，缓存按命令名）。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn external_arg_help_cached(selected: &str) -> (String, Vec<(String, String)>) {
    let cache =
        EXTERNAL_HELP_CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    let run = |prog: &str, flag: &str| -> Option<String> {
        let out = std::process::Command::new(prog)
            .arg(flag)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        String::from_utf8(out.stdout).ok()
    };
    let mut map = match cache.lock() {
        Ok(m) => m,
        Err(poisoned) => poisoned.into_inner(),
    };
    external_arg_help_memo(selected, &mut map, run)
}

/// CMD-EXT-2：判断填充的具体命令名是否“有参数信息”，决定是否进入 S4。
pub(crate) fn command_has_arg_info(selected: &str, external: bool) -> bool {
    if external {
        // CMD-EXT-4：外部命令先尝试 --help 解析；此处仅作进入 S4 的开关，
        // 由调用方进一步构造 ArgState（失败时显示“无参数信息”）。
        return true;
    }
    internal_arg_info(selected).is_some()
}

pub(crate) const COMMAND_NAMES: &[&str] = &[
    "archive",
    "asc",
    "blame",
    "branch",
    "bmark",
    "bmarks",
    "bmgo",
    "binary",
    "hex",
    "cd",
    "checksum",
    "chmod",
    "clear",
    "cmdmark",
    "compare",
    "confirm",
    "copy",
    "delbmarks",
    "desc",
    "docker",
    "du",
    "dup",
    "export",
    "extract",
    "file",
    "find",
    "frecency",
    "gi",
    "gitui",
    "goto",
    "grep",
    "help",
    "his",
    "histnext",
    "histprev",
    "history",
    "join",
    "lang",
    "log",
    "jobs",
    "link",
    "mk",
    "mkdir",
    "move",
    "messages",
    "prune",
    "purge",
    "q",
    "quit",
    "queue",
    "recent",
    "remote",
    "rename",
    "replace",
    "sort",
    "split",
    "stash",
    "stats",
    "sync",
    "tabclose",
    "tabmove",
    "tabname",
    "tabnew",
    "tag",
    "thumbs",
    "colorscheme",
    "touch",
    "trash",
    "tree",
    "tutor",
    "undolist",
    "view",
];

/// M45-5c：输入是否处于「命令名」位置（首词，无空白前缀）——此时 Tab
/// 补全命令名而非文件路径。纯函数便于测试。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn command_name_position(input: &str) -> bool {
    !input.is_empty() && !input.chars().any(char::is_whitespace)
}

/// M45-7a：`:extract` 目标解析——缺省 = **对侧 pane** 物理目录（裁决推翻
/// 旧「当前目录」默认）；`left`/`right`/`当前`/`对侧` 指定侧；绝对路径直用，
/// 相对路径锚定对侧物理目录。纯函数便于测试。
pub(crate) fn extract_dest(state: &AppState, arg: Option<&str>) -> Result<PathBuf, String> {
    use crate::tab::Focus;
    let tab = state.active_tab();
    let base = |focus: Focus| -> Result<PathBuf, String> {
        let loc = match focus {
            Focus::Left => &tab.location,
            Focus::Right => &tab.right.location,
        };
        match loc {
            Location::Physical(p) => Ok(p.clone()),
            _ => Err(format!(
                "{} pane 非物理目录，无法作为解压目标",
                if focus == Focus::Left { "左" } else { "右" }
            )),
        }
    };
    let opposite = if tab.focus == Focus::Left {
        Focus::Right
    } else {
        Focus::Left
    };
    match arg {
        None => base(opposite),
        Some("left") => base(Focus::Left),
        Some("right") => base(Focus::Right),
        Some("当前") => base(tab.focus),
        Some("对侧") => base(opposite),
        Some(d) => {
            let p = PathBuf::from(expand_home_arg(d));
            if p.is_absolute() {
                Ok(p)
            } else {
                Ok(base(opposite)?.join(p))
            }
        }
    }
}

/// M53-3：把归档成员解到临时**只读副本**（不写归档内）；登记到 temp_opens
/// 由退出清理。供 `w` 预览与 `l`/Enter 系统 opener 共用。
/// ARCHIVE-PREVIEW-2：归档 VFS 成员预览守卫——成员本身是归档时不提取预览
/// （避免第二层归档解析）；普通文件/目录允许（目录预览显示成员列表）。
pub(crate) fn archive_member_preview_allowed(name: &str) -> bool {
    !crate::archive::is_archive_file(name)
}

pub(crate) fn extract_member_to_temp(
    state: &mut AppState,
    host: &std::path::Path,
    inner: &str,
) -> Result<std::path::PathBuf, String> {
    let mut archive = crate::archive::open_dispatch(host).map_err(|e| e.to_string())?;
    let entry_meta = archive.metadata(inner).ok();
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (host.to_string_lossy().into_owned(), inner.to_owned()).hash(&mut hasher);
    let leaf = inner.rsplit('/').next().unwrap_or("member");
    let safe_leaf: String = leaf
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let path =
        std::env::temp_dir().join(format!("rvifm-arc-{:016x}-{}", hasher.finish(), safe_leaf));
    // UX-FIX-1220-8：流式写临时副本（绕过 64MB 内存护栏）。
    archive.copy_to(inner, &path).map_err(|e| e.to_string())?;
    if let Some(ref e) = entry_meta {
        restore_archive_meta(&path, e);
    }
    state.temp_opens.push(path.clone());
    Ok(path)
}

/// M45-7b：把归档成员（roots 为归档内路径；空串 = 全量）解压到 dest_dir。
/// `:extract` 与归档 `yy`→`p` 共用：zip-slip 防护、64MB 护栏、逐成员入
/// 撤销栈（u 可逆）。返回成功数，失败汇总。
fn extract_members(
    state: &mut AppState,
    host: &Path,
    roots: &[String],
    dest_dir: &Path,
) -> Result<usize, Vec<String>> {
    extract_members_with_strip(state, host, roots, dest_dir, "")
}

/// M48-6：归档内多条选中路径的最长公共目录前缀（用于剥离上级路径）。
fn common_inner_prefix(paths: &[String]) -> String {
    let segs: Vec<Vec<&str>> = paths
        .iter()
        .map(|p| {
            p.rsplit_once('/')
                .map(|(parent, _)| parent.split('/').filter(|s| !s.is_empty()).collect())
                .unwrap_or_default()
        })
        .collect();
    let min_len = segs.iter().map(Vec::len).min().unwrap_or(0);
    let mut out = Vec::new();
    for i in 0..min_len {
        let seg = segs[0][i];
        if segs.iter().all(|s| s[i] == seg) {
            out.push(seg);
        } else {
            break;
        }
    }
    out.join("/")
}

/// M48-6：带归档内前缀剥离的解压实现。yy 粘贴传 strip=选中项所在的 inner
/// 前缀：成员 `a/c.json` 在内层 `a` 中 yy 后落盘为 `c.json`（不重建 `a/`）；
/// `:extract` 全量解压传 strip="" 保留原层级。目录成员递归展开时不重复拼接
/// 后端返回的完整归档内路径（原实现把 `inner/entry.path` 二次拼接导致读不到）。
fn extract_members_with_strip(
    state: &mut AppState,
    host: &Path,
    roots: &[String],
    dest_dir: &Path,
    strip: &str,
) -> Result<usize, Vec<String>> {
    let mut archive_fs = crate::archive::open_dispatch(host)
        .map_err(|e| vec![crate::i18n::archive_open_failed(&e.to_string())])?;
    let mut stack: Vec<String> = Vec::new();
    let mut direct: Vec<String> = Vec::new();
    let mut root_dirs: Vec<(String, crate::archive::ArchiveEntry)> = Vec::new();
    for root in roots {
        match archive_fs.metadata(root) {
            Ok(entry) if entry.is_dir => {
                root_dirs.push((root.clone(), entry));
                stack.push(root.clone());
            }
            Ok(_) => direct.push(root.clone()),
            Err(_) => stack.push(root.clone()), // 隐式目录 → 试列
        }
    }
    let strip_prefix = strip.trim_matches('/');
    let mut applied = 0usize;
    let mut failures: Vec<String> = Vec::new();
    let mut dir_restores: Vec<(std::path::PathBuf, crate::archive::ArchiveEntry)> = Vec::new();
    // UX-FIX-1218：yy 选中的目录根自身也要恢复权限/时间（含空目录创建）。
    for (root, entry) in root_dirs {
        let root_s = root.trim_matches('/');
        let rel = if strip_prefix.is_empty() {
            root_s.to_owned()
        } else {
            root_s
                .strip_prefix(strip_prefix)
                .map(|s| s.trim_start_matches('/').to_owned())
                .unwrap_or_else(|| root_s.rsplit('/').next().unwrap_or(root_s).to_owned())
        };
        if rel.is_empty() {
            continue;
        }
        let dir_dest = dest_dir.join(&rel);
        if normalize_lexical(&dir_dest).starts_with(dest_dir) {
            let _ = std::fs::create_dir_all(&dir_dest);
            dir_restores.push((dir_dest, entry));
        }
    }
    let tab_id = state.active;
    // 显式文件成员。
    for member in direct {
        // M48-6：剥离选中项所在的归档内前缀，只取相对文件名落盘。
        let member_rel = if strip_prefix.is_empty() {
            member.clone()
        } else {
            member
                .strip_prefix(strip_prefix)
                .map(|s| s.trim_start_matches('/').to_owned())
                .unwrap_or_else(|| {
                    member
                        .rsplit('/')
                        .next()
                        .unwrap_or(member.as_str())
                        .to_owned()
                })
        };
        let dest = dest_dir.join(&member_rel);
        if !normalize_lexical(&dest).starts_with(dest_dir) {
            failures.push(format!("zip-slip 拒绝: {member}"));
            continue;
        }
        // ARCHIVE-META：先取元数据（mtime/unix_mode），解压落盘后恢复。
        let entry_meta = archive_fs.metadata(&member).ok();
        if let Some(parent) = dest.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        // UX-FIX-1220-8：流式解压（copy_to 绕过 64MB 内存护栏）。
        match archive_fs.copy_to(&member, &dest) {
            Ok(_) => {
                if let Some(ref e) = entry_meta {
                    restore_archive_meta(&dest, e);
                }
                state.undo_stack.push(crate::state::UndoableOp::Create {
                    tab_id,
                    path: dest,
                    recursive: false,
                });
                applied += 1;
            }
            Err(e) => failures.push(format!("{member}: {e}")),
        }
    }
    // 目录成员（含根 "" = 全量）。
    while let Some(inner) = stack.pop() {
        let entries = match archive_fs.list(&inner) {
            Ok(v) => v,
            Err(e) => {
                failures.push(format!("{inner}: {e}"));
                continue;
            }
        };
        for entry in entries {
            // M48-6：后端 list 返回的 entry.path 已是完整归档内路径——原实现
            // 再拼 inner 前缀造成 `a/a/c.json` 并读取失败（目录递归只建空壳）。
            let member_path = PathBuf::from(&entry.path);
            if entry.is_dir {
                // M49-8：显式目录条目也要在目标端落地（原只在写文件时顺带建
                // 父目录，纯空目录条目解压后只剩空壳/缺失）。
                let rel_dir = member_path
                    .to_string_lossy()
                    .strip_prefix(strip_prefix)
                    .map(|s| s.trim_start_matches('/').to_owned())
                    .unwrap_or_default();
                if !rel_dir.is_empty() {
                    let dir_dest = dest_dir.join(&rel_dir);
                    if normalize_lexical(&dir_dest).starts_with(dest_dir) {
                        let _ = std::fs::create_dir_all(&dir_dest);
                        // UX-FIX-1218：目录元数据延后到全部成员落盘后再恢复
                        //（先改只读权限会阻断子项写入；mtime 也需在子项之后）。
                        dir_restores.push((dir_dest.clone(), entry.clone()));
                        state.undo_stack.push(crate::state::UndoableOp::Create {
                            tab_id,
                            path: dir_dest,
                            recursive: true,
                        });
                    }
                }
                stack.push(member_path.to_string_lossy().into_owned());
                continue;
            }
            // 相对 strip 前缀 + 相对选中目录的层级（粘贴只取被选目录子树）。
            let rel = member_path
                .to_string_lossy()
                .strip_prefix(strip_prefix)
                .map(|s| s.trim_start_matches('/').to_owned())
                .unwrap_or_else(|| {
                    member_path
                        .to_string_lossy()
                        .rsplit('/')
                        .next()
                        .unwrap_or_default()
                        .to_owned()
                });
            let dest = dest_dir.join(&rel);
            if !normalize_lexical(&dest).starts_with(dest_dir) {
                failures.push(format!("zip-slip 拒绝: {}", member_path.display()));
                continue;
            }
            if let Some(parent) = dest.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            // UX-FIX-1220-8：流式解压（copy_to 绕过 64MB 内存护栏）。
            match archive_fs.copy_to(&member_path.to_string_lossy(), &dest) {
                Ok(_) => {
                    // ARCHIVE-META：恢复归档记录的 mtime/权限位。
                    restore_archive_meta(&dest, &entry);
                    state.undo_stack.push(crate::state::UndoableOp::Create {
                        tab_id,
                        path: dest,
                        recursive: false,
                    });
                    applied += 1;
                }
                Err(e) => failures.push(format!("{}: {e}", member_path.display())),
            }
        }
    }
    // UX-FIX-1218：目录 mtime/权限在子项全部写完后恢复，深层优先避免父目录
    // 先变只读阻断子目录。
    dir_restores.sort_by_key(|(p, _)| std::cmp::Reverse(p.components().count()));
    for (dir_dest, entry) in &dir_restores {
        restore_archive_meta(dir_dest, entry);
    }
    if failures.is_empty() {
        Ok(applied)
    } else {
        Err(failures)
    }
}

/// ARCHIVE-META：落盘后恢复归档记录的 mtime 与 Unix 权限位。
/// 对齐 `unzip` / `tar -x` 行为：mtime 用标准库 `FileTimes`（Rust 1.75+）跨平台；
/// unix_mode 缺失（如 Windows 创建的 zip）时跳过，不静默丢权限。
pub(crate) fn restore_archive_meta(dest: &std::path::Path, entry: &crate::archive::ArchiveEntry) {
    use std::fs::FileTimes;
    // 恢复权限位（仅 unix；Windows 无 Permissions::from_mode）。
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Some(mode) = entry.unix_mode {
            let _ = std::fs::set_permissions(dest, std::fs::Permissions::from_mode(mode));
        }
    }
    // 恢复 mtime（若有，跨平台）。
    if let Some(mtime) = entry.mtime {
        let times = FileTimes::new().set_modified(
            std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(mtime),
        );
        let _ = std::fs::set_times(dest, times);
    }
}

pub(crate) fn exec_command_impl(state: &mut AppState, line: &str) -> Result<ExecOutcome, String> {
    // M18-4：`!<cmd>` 外部命令（在所有守卫之前；执行目标由 run 循环定）。
    if let Some(rest) = line.strip_prefix('!') {
        // M118-15：外部命令支持内建变量（`%f`/`%F`/`%d`/`%D`），与自定义
        // 命令共用 substitute_vars；变量未展开时直接交给 shell。
        let expanded = substitute_vars(rest.trim(), state)?;
        let cfg = state.config.ui.clone();
        let run_dir = state.active_tab().focus_base().to_path_buf();
        return match run_external_target_with_dir(&cfg, &expanded, &run_dir) {
            ExternalRun::Multiplexer(msg) => Ok(ExecOutcome::Done {
                msg: (!msg.is_empty()).then_some(msg),
            }),
            ExternalRun::CurrentPane(cmd) => Ok(ExecOutcome::RunExternal { cmd }),
        };
    }
    // M123：内置变量对内部命令同样生效（!: 外部分支已在上文展开）。
    let mut expanded = substitute_vars(line, state)?;
    // FIX-BMARK-TAG-2：文档语法 `:delbmarks! <path...>` 与兼容空格分隔
    // `:delbmarks ! <path...>` 归一化为同一参数流。
    if let Some(rest) = expanded.strip_prefix("delbmarks!")
        && (rest.is_empty() || rest.chars().next().is_some_and(char::is_whitespace))
    {
        let rest = rest.to_owned();
        expanded = format!("delbmarks !{rest}");
    }
    let mut parts = expanded.split_whitespace();
    let cmd_head = parts.next();
    // MSGLOG：`:messages [clear]` 为全局只读命令（内存日志，不落盘）。
    if cmd_head == Some("messages") {
        return match parts.collect::<Vec<_>>().as_slice() {
            [] => Ok(ExecOutcome::EnterMessages),
            ["clear"] => {
                state.messages.clear();
                Ok(ExecOutcome::Done {
                    msg: Some("操作日志已清空".to_owned()),
                })
            }
            _ => Err("用法: :messages [clear]".to_owned()),
        };
    }
    // I18N-CMD：`:lang [zh-CN|en-US|auto]` 为全局命令（无参=auto），
    // 不受 `..` 行 / 结果视图 / 树视图守卫限制。
    if cmd_head == Some("lang") {
        let args: Vec<&str> = parts.collect();
        return match args.as_slice() {
            [] | ["auto"] => Ok(ExecOutcome::Done {
                msg: Some(crate::i18n::apply_language(None)?),
            }),
            [tag] => Ok(ExecOutcome::Done {
                msg: Some(crate::i18n::apply_language(Some(tag))?),
            }),
            _ => Err("用法: :lang [zh-CN|en-US|auto]".to_owned()),
        };
    }
    // FEAT-2：`..` 行仅导航——写操作与详情命令拒绝（cd/q/help/tree 例外）。
    // REPLACE-2：搜索结果视图内按 `:` 执行命令时，底层目录列表的光标行 /
    // 树视图状态与当前列表无关，不参与这两条守卫。
    if state.active_tab().on_parent_row && state.live_find.is_none() {
        match cmd_head {
            // M24-8：compare 只读且不依赖光标位置，`..` 行放行。
            Some(
                "cd" | "q" | "quit" | "help" | "histprev" | "histnext" | "history" | "his"
                | "compare" | "sync" | "colorscheme" | "bmark" | "bmarks" | "bmgo" | "delbmarks"
                | "queue" | "tutor" | "archive-index"
                // GREP-PARENT-1：只读搜索按当前目录递归，不展开 `..` 上级树。
                | "grep" | "find",
            ) => {}
            Some(other) => return Err(format!("`..` 行仅导航（j 向下离开）: {other}")),
            None => return Ok(ExecOutcome::Done { msg: None }),
        }
    }
    // M19-2/M20-1：远端视图——写命令由 match 中的远端路由臂处理。
    if matches!(state.active_tab().location, Location::Remote { .. }) {
        match cmd_head {
            Some(
                "cd" | "q" | "quit" | "help" | "remote" | "histprev" | "histnext" | "history"
                | "his" | "sort" | "find" | "grep" | "recent" | "file" | "rename" | "mkdir"
                | "touch" | "copy" | "move" | "mk" | "colorscheme" | "queue" | "tutor",
            ) => {}
            Some(other) => {
                // M22-4：去掉过时的"在 M20 接入"表述。
                return Err(format!("远端不支持: {other}"));
            }
            None => return Ok(ExecOutcome::Done { msg: None }),
        }
    }
    // M17 SRCH：结果视图只读——find/grep 重执行与退出类命令豁免。
    // REPLACE：`:replace` 是唯一例外——它修改条目指向的文件内容而非条目结构
    // （COMMAND-CONTRACT §10；远端结果已在上面的远端守卫处拒绝）。
    if state.active_tab().in_results() {
        match cmd_head {
            // M29-2：compare 重执行豁免——dp/do 后可重跑对比（结果替换）。
            // M39-1：goto 豁免——仅滚动 hex 查看器（不改结果）。
            Some(
                "find" | "grep" | "sort" | "compare" | "goto" | "q" | "quit" | "help"
                | "colorscheme" | "tutor" | "replace",
            ) => {}
            Some(other) => {
                return Err(format!("搜索结果视图为只读（Esc 退出）: {other}"));
            }
            None => return Ok(ExecOutcome::Done { msg: None }),
        }
    }
    // M13-7：树视图只读——除 :tree（退出）/ :q / :help 外的命令拒绝。
    if state.active_tab().in_tree() && state.live_find.is_none() {
        match cmd_head {
            Some("tree") | Some("q" | "quit") | Some("help") | Some("colorscheme")
            | Some("tutor") => {}
            Some(other) => {
                return Err(format!("树视图为只读浏览（:tree 退出）: {other}"));
            }
            None => return Ok(ExecOutcome::Done { msg: None }),
        }
    }
    // M98-2：[commands] 用户命令注册表优先于内建命令名。
    if let Some(name) = cmd_head
        && let Some(tpl) = state.config.commands.get(name)
    {
        let cmd = substitute_vars(tpl, state)?;
        return Ok(ExecOutcome::RunExternal { cmd });
    }
    match cmd_head {
        None => Ok(ExecOutcome::Done { msg: None }),
        Some("tutor") => {
            // M42-1/M42-2：向导模式——无参列出模块；<module_id> 直接进入；
            // `tutor reset <module_id>` 清空该模块错题本进度。
            let args: Vec<&str> = parts.collect();
            match args.as_slice() {
                [] => Ok(ExecOutcome::EnterTutorList),
                [id] => {
                    if crate::tutor::module_by_id(id).is_some() {
                        Ok(ExecOutcome::EnterTutorSession {
                            module_id: (*id).to_owned(),
                        })
                    } else {
                        Err(format!(
                            "tutor: 未知模块 {id}（可用: {}）",
                            crate::tutor::builtin_module_ids().join(" ")
                        ))
                    }
                }
                ["reset", id] => {
                    if crate::tutor::module_by_id(id).is_none() {
                        return Err(format!(
                            "tutor: 未知模块 {id}（可用: {}）",
                            crate::tutor::builtin_module_ids().join(" ")
                        ));
                    }
                    let path = crate::tutor::tutor_progress_path();
                    let progress =
                        crate::tutor::reset_module(crate::tutor::load_progress_from(&path), id);
                    match crate::tutor::save_progress_to(&path, &progress) {
                        Ok(()) => Ok(ExecOutcome::Done {
                            msg: Some(format!("tutor: 已清空 {id} 进度")),
                        }),
                        Err(e) => Err(format!("tutor: 进度保存失败: {e}")),
                    }
                }
                _ => Err(
                    "tutor: 用法 :tutor | :tutor <module_id> | :tutor reset <module_id>".to_owned(),
                ),
            }
        }
        Some("colorscheme") => {
            // M98-1：vim/vifm 通用命名；无参分组列出，带参切换，--save 写回配置。
            let args = parts.collect::<Vec<&str>>();
            let save = args.contains(&"--save");
            let name = args
                .iter()
                .filter(|a| **a != "--save")
                .copied()
                .collect::<Vec<_>>()
                .join(" ");
            if name.is_empty() {
                let builtins = crate::theme::builtin_names();
                let bundled = crate::theme::bundled_names();
                let users = crate::theme::discover_user_themes();
                return Ok(ExecOutcome::Done {
                    msg: Some(format!(
                        "内置({}): {}\n捆绑({}): {}\n用户({}): {}",
                        builtins.len(),
                        builtins.join(", "),
                        bundled.len(),
                        bundled.join(", "),
                        users.len(),
                        users.join(", ")
                    )),
                });
            }
            crate::theme::activate(&name).map_err(|e| e.to_string())?;
            if save {
                crate::config::set_theme_in_config(&name).map_err(|e| e.to_string())?;
            }
            let variant = match crate::theme::active_variant() {
                opaline::schema::ThemeVariant::Light => "light",
                _ => "dark",
            };
            Ok(ExecOutcome::Done {
                msg: Some(format!(
                    "colorscheme: {name}（{variant}）{}",
                    if save { " 已写入配置" } else { "" }
                )),
            })
        }
        Some("bmark") => {
            // M25-2：为当前目录设置书签 tag（vifm 对齐；与 marks 共用数据）。
            let tags: Vec<String> = parts.map(|s| s.to_owned()).collect();
            let m = bmark_set(state, &tags)?;
            Ok(ExecOutcome::Done { msg: Some(m) })
        }
        Some("bmarks") => {
            // M25-2：列出书签（无参 = 全部；有参 = 指定 tag）。
            let tags: Vec<String> = parts.map(|s| s.to_owned()).collect();
            let m = bmarks_list(state, &tags)?;
            Ok(ExecOutcome::Done { msg: Some(m) })
        }
        Some("bmgo") => {
            // M25-2：按 tag 跳转（首个命中 tag 的最高排名条目）。
            let tags: Vec<String> = parts.map(|s| s.to_owned()).collect();
            let m = bmgo(state, &tags)?;
            Ok(ExecOutcome::Done { msg: Some(m) })
        }
        Some("delbmarks") => {
            // M25-2：`:delbmarks [tag...]` / `:delbmarks! <path...>`。
            let args: Vec<String> = parts.map(|s| s.to_owned()).collect();
            let (force_paths, tags) = match args.split_first() {
                Some((bang, rest)) if bang == "!" => (rest.to_vec(), Vec::new()),
                _ => (Vec::new(), args),
            };
            let m = delbmarks(state, &force_paths, &tags)?;
            Ok(ExecOutcome::Done { msg: Some(m) })
        }
        Some("sort") => {
            // M18-2：多字段排序（:sort name,size desc）。
            let args = parts.collect::<Vec<&str>>().join(" ");
            let specs = parse_sort_spec(&args)?;
            let cfg = state.config.clone();
            let right = state.active_tab().focus == crate::tab::Focus::Right;
            // SORT-PREFETCH：lazy_attrs 下元数据未补齐时先后台补齐、排序挂起，
            // 补齐完成自动应用——消除大目录 1.48s 同步 stat 阻塞（目标 <1s）。
            if cfg.ui.lazy_attrs && state.active_tab().attrs_missing(right) > 0 {
                let key = (state.active, right);
                let (root, names) = (
                    state.active_tab().slot_root(right),
                    state.active_tab().slot_names(right),
                );
                if !state.attrs_inflight.contains(&key)
                    && let (Some(root), names) = (root, names)
                {
                    let generation = state.pane_generations.get(&key).copied().unwrap_or(0);
                    state.request_attrs_prefetch(state.active, right, generation, root, names);
                }
                state.active_tab_mut().pending_sort =
                    Some(crate::tab::PendingSort { specs, right });
                return Ok(ExecOutcome::Done {
                    msg: Some(format!(
                        "元数据补齐中（{} 项），完成后自动排序",
                        state.active_tab().attrs_missing(right)
                    )),
                });
            }
            let tab = state.active_tab_mut();
            if right {
                tab.apply_sort_multi_focused(specs.clone(), cfg);
            } else {
                tab.apply_sort_multi(specs.clone(), cfg);
            }
            let text = specs
                .iter()
                .map(|s| {
                    format!(
                        "{} {}",
                        match s.field {
                            crate::tab::SortField::Name => "名称 name",
                            crate::tab::SortField::Natural => "natural",
                            crate::tab::SortField::Mtime => "mtime",
                            crate::tab::SortField::Size => "size",
                            crate::tab::SortField::Ext => "ext",
                        },
                        if s.desc { "desc" } else { "asc" }
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            Ok(ExecOutcome::Done {
                msg: Some(format!("已排序: {text}")),
            })
        }
        Some("replace") => {
            // REPLACE-2：对当前列表中的文件条目做正则替换（COMMAND-CONTRACT §10）。
            // 参数原样取命令名之后的文本——模式与替换文本可含空格。
            let head_start = expanded.len() - expanded.trim_start().len();
            let arg = expanded[head_start + "replace".len()..].trim_start();
            crate::app::replace::start_replace(state, Some(arg))
        }
        Some("find" | "grep") => {
            // M17 SRCH-1/2：递归搜索 → 结果虚拟目录（重执行 = 替换）。
            // M22-5：远端视图 → RemoteFs 驱动（无 ignore 语义；上限同源）。
            // M38-5：find 支持过滤器（--size/--mtime/--type/--depth）与
            // 命名搜索（save/load，仅内存；远端视图不支持——RemoteFs 链路
            // 保持 M22-5 既有行为）；grep 仅模式（既有行为）。
            let is_grep = cmd_head == Some("grep");
            let is_remote = matches!(state.active_tab().location, Location::Remote { .. });
            if !is_grep && !is_remote {
                // 命名搜索子命令：`find save <名>` / `find load <名>`（save/
                // load 无名时回退为普通模式搜索）。
                let head = parts.next();
                if let Some(head) = head
                    && (head == "save" || head == "load")
                    && let Some(name) = parts.next()
                {
                    return named_find_op(state, head, name);
                }
                let tokens: Vec<String> = std::iter::once(head.unwrap_or_default().to_owned())
                    .chain(parts.map(|s| s.to_owned()))
                    .collect();
                let (pattern, filter) = crate::search::parse_find_args(&tokens)?;
                let base = physical_base(state)?;
                let show_hidden = state.config.show_hidden;
                let (items, truncated) =
                    crate::search::find_files_filtered(&base, &pattern, show_hidden, &filter);
                let n = items.len();
                // FIND-UNIFY：带过滤器的 :find 也直接进 S2（LiveFind 状态机）。
                state.live_find = Some(crate::state::LiveFindState::new_find_with(
                    base, pattern, items, truncated,
                ));
                return Ok(ExecOutcome::EnterLiveFind {
                    normal: true,
                    focus_viewer: false,
                    msg: Some(format!(
                        "find: {n} 个结果{}",
                        if truncated { "（已截断）" } else { "" }
                    )),
                });
            }
            let pattern = parts.next().unwrap_or("").to_owned();
            if let Location::Remote { remote, path } = state.active_tab().location.clone() {
                let backend = state
                    .remote_sessions
                    .get(&remote)
                    .ok_or_else(|| "remote: 会话已断开".to_owned())?;
                let (items, truncated) = if is_grep {
                    crate::search::remote_grep_files(
                        backend.as_ref(),
                        &path.to_string_lossy(),
                        &pattern,
                    )
                    .map_err(|e| format!("grep: {e}"))?
                } else {
                    crate::search::remote_find_files(
                        backend.as_ref(),
                        &path.to_string_lossy(),
                        &pattern,
                    )
                };
                let n = items.len();
                let kind = if is_grep {
                    crate::search::SearchKind::Grep
                } else {
                    crate::search::SearchKind::Find
                };
                state
                    .active_tab_mut()
                    .enter_results(kind, pattern, path, items, truncated);
                return Ok(ExecOutcome::Done {
                    msg: Some(format!(
                        "{}: {} 个结果{}",
                        if is_grep { "grep" } else { "find" },
                        n,
                        if truncated { "（已截断）" } else { "" }
                    )),
                });
            }
            let base = physical_base(state)?;
            let show_hidden = state.config.show_hidden;
            if is_grep {
                // SEARCH-5：本地 grep → LiveFind 状态机（直接 S2，无 S1 输入态）。
                // SCOPE-1：检索范围按当前列表的选中状态决定（SEARCH-CONTRACT §1.1）；
                // 结果提示带范围说明与超限文件跳过数。
                let (scope, note) = crate::app::scope::grep_scope(state)?;
                #[cfg(test)]
                let (lf, msg) = {
                    let outcome = crate::search::grep_scoped(
                        &scope,
                        &pattern,
                        show_hidden,
                        crate::search::GREP_MAX_FILE_BYTES,
                    )
                    .map_err(|e| format!("grep: {e}"))?;
                    let msg = crate::search::grep_summary(&outcome, &scope, note);
                    let lf = crate::state::LiveFindState::new_grep_with(
                        base,
                        pattern,
                        outcome.items,
                        outcome.truncated,
                    );
                    (lf, msg)
                };
                #[cfg(not(test))]
                let (lf, msg) = {
                    let lf = crate::state::LiveFindState::new_grep_async(
                        base,
                        pattern,
                        scope.clone(),
                        show_hidden,
                        crate::search::GREP_MAX_FILE_BYTES,
                    )
                    .map_err(|e| format!("grep: {e}"))?;
                    let msg = crate::search::grep_summary(
                        &crate::search::GrepOutcome::default(),
                        &scope,
                        note,
                    )
                    .replace("0 个结果", "后台搜索中…");
                    (lf, msg)
                };
                state.live_find = Some(lf);
                return Ok(ExecOutcome::EnterLiveFind {
                    normal: true,
                    focus_viewer: false,
                    msg: Some(msg),
                });
            }
            let (items, truncated) = crate::search::find_files(&base, &pattern, show_hidden);
            let n = items.len();
            // FIND-UNIFY：:find 直接进 S2（LiveFind 状态机），与 O 一致。
            state.live_find = Some(crate::state::LiveFindState::new_find_with(
                base, pattern, items, truncated,
            ));
            Ok(ExecOutcome::EnterLiveFind {
                normal: true,
                focus_viewer: false,
                msg: Some(format!(
                    "find: {n} 个结果{}",
                    if truncated { "（已截断）" } else { "" }
                )),
            })
        }
        Some("frecency") => {
            // M38-4：frecency 数据管理——stats / export / purge / prune。
            match parts.next() {
                None => Err(
                    "frecency: 需子命令 stats | export <file> | purge confirm | prune --before <YYYY-MM-DD>"
                        .to_owned(),
                ),
                Some("stats") => {
                    let st = crate::frecency::frecency_stats()
                        .map_err(|e| format!("frecency: 统计失败: {e}"))?;
                    let topics = st
                        .snapshots_by_topic
                        .iter()
                        .map(|(t, n)| format!("{t}={n}"))
                        .collect::<Vec<_>>()
                        .join(" ");
                    Ok(ExecOutcome::Done {
                        msg: Some(format!(
                            "frecency: events={} snapshot[{topics}] db={}B",
                            st.events, st.db_size_bytes
                        )),
                    })
                }
                Some("export") => {
                    let file = parts
                        .next()
                        .ok_or_else(|| "frecency: export 缺少输出文件路径".to_owned())?;
                    let n = crate::frecency::frecency_export(file)
                        .map_err(|e| format!("frecency: 导出失败: {e}"))?;
                    Ok(ExecOutcome::Done {
                        msg: Some(format!("frecency: 已导出 {n} 条事件 → {file}（JSON）")),
                    })
                }
                Some("purge") => {
                    // 全清确认门：`purge confirm` 二步确认（SPEC M38-4），防误触。
                    if parts.next() != Some("confirm") {
                        return Err(
                            "frecency: purge 将清空全部历史（不可恢复）；确认请执行 :frecency purge confirm"
                                .to_owned(),
                        );
                    }
                    let (ev, sn) = crate::frecency::frecency_purge()
                        .map_err(|e| format!("frecency: 清空失败: {e}"))?;
                    Ok(ExecOutcome::Done {
                        msg: Some(format!(
                            "frecency: 已清空 events {ev} 条 + snapshot {sn} 条（不可恢复）"
                        )),
                    })
                }
                Some("prune") => {
                    // --before <YYYY-MM-DD> 或 --before=<YYYY-MM-DD>（UTC 0 点）。
                    let before = match parts.next() {
                        Some(v) if v.starts_with("--before=") => v["--before=".len()..].to_owned(),
                        Some("--before") => parts
                            .next()
                            .ok_or_else(|| "frecency: prune --before 缺少日期".to_owned())?
                            .to_owned(),
                        _ => {
                            return Err(
                                "frecency: prune 需 --before <YYYY-MM-DD>（如 2026-01-01）"
                                    .to_owned()
                            )
                        }
                    };
                    let ts = crate::frecency::parse_date_ts(&before)
                        .ok_or_else(|| format!("frecency: 日期非法（需 YYYY-MM-DD）：{before}"))?;
                    let removed = crate::frecency::frecency_prune_before(ts)
                        .map_err(|e| format!("frecency: 裁剪失败: {e}"))?;
                    Ok(ExecOutcome::Done {
                        msg: Some(format!("frecency: 已清理 {removed} 条 {before} 之前的事件")),
                    })
                }
                Some(other) => Err(format!(
                    "frecency: 未知子命令 {other}（stats | export <file> | purge confirm | prune --before <日期>）"
                )),
            }
        }
        Some("goto") => {
            // M39-1：hex 查看器偏移跳转（0x 十六进制或十进制；16 字节行对齐）。
            let arg = parts
                .next()
                .ok_or_else(|| "goto: 缺少偏移（如 0x100 或 256）".to_owned())?;
            let off = if let Some(h) = arg.strip_prefix("0x") {
                u64::from_str_radix(h, 16).map_err(|_| format!("goto: 偏移非法：{arg}"))?
            } else {
                arg.parse::<u64>()
                    .map_err(|_| format!("goto: 偏移非法：{arg}"))?
            };
            let tab = state.active_tab_mut();
            let hex_active = tab.view_mode && tab.viewer.as_ref().is_some_and(|v| v.hex);
            if !hex_active {
                return Err("goto: 需 hex 查看器激活（对二进制文件按 w 打开完整视图）".to_owned());
            }
            tab.viewer_goto_offset(off);
            Ok(ExecOutcome::Done {
                msg: Some(format!("goto: 0x{off:x}（行 {}）", off / 16)),
            })
        }
        // M95-6：撤销历史面板（只读，最近在后）。
        Some("undolist") => {
            let ops = state.undo_stack.list();
            if ops.is_empty() {
                return Ok(ExecOutcome::Done {
                    msg: Some("undolist: 撤销栈为空".to_owned()),
                });
            }
            let lines: Vec<String> = ops
                .iter()
                .enumerate()
                .rev()
                .take(20)
                .map(|(i, op)| format!("{:>3}. {:?}", i + 1, op))
                .collect();
            Ok(ExecOutcome::Done {
                msg: Some(format!(
                    "undolist（最近 {} 项）:\n{}",
                    lines.len(),
                    lines.join("\n")
                )),
            })
        }
        Some("queue") => {
            // M36-7：传输队列覆盖层（j/k 选择、x 取消、Esc 关闭）。
            Ok(ExecOutcome::EnterQueue { cursor: 0 })
        }
        Some("compare") => {
            // M24-8：左右 pane 目录对比（缺省按文件名+大小）→ 结果虚拟目录。
            // M29-1：`:compare bycontents` 内容判定（SHA-256，护栏内）；
            // `:compare byname` 显式等价缺省；未知模式可读错误。
            let mode = parts.next().unwrap_or("byname");
            if mode != "byname" && mode != "bycontents" {
                return Err(format!(
                    "compare: 未知模式 {mode}（缺省 byname；内容对比用 bycontents）"
                ));
            }
            let msg = run_compare(state, mode == "bycontents")?;
            Ok(ExecOutcome::Done { msg: Some(msg) })
        }
        Some("du") => {
            // M93-1：后台扫描，UI 线程不阻塞；结果由 run 循环落到 DuView。
            // M95-5：`--tree` 让结果按路径层级缩进。
            let parts: Vec<&str> = parts.collect();
            let tree = parts.contains(&"--tree");
            let base = physical_base(state)?;
            let tx = state.du_tx.clone();
            std::thread::spawn(move || {
                let mut entries: Vec<(String, u64)> = Vec::new();
                let mut total = 0u64;
                let mut stack = vec![base.clone()];
                let mut scanned = 0usize;
                while let Some(dir) = stack.pop() {
                    if scanned >= 10_000 {
                        break;
                    }
                    let Ok(rd) = std::fs::read_dir(&dir) else {
                        continue;
                    };
                    for e in rd.flatten() {
                        scanned += 1;
                        let Ok(meta) = e.metadata() else { continue };
                        if meta.is_dir() {
                            stack.push(e.path());
                        } else {
                            total += meta.len();
                            if e.path() != base {
                                entries.push((
                                    e.path()
                                        .strip_prefix(&base)
                                        .map(|p| p.to_string_lossy().into_owned())
                                        .unwrap_or_default(),
                                    meta.len(),
                                ));
                            }
                        }
                    }
                }
                entries.sort_by_key(|e| std::cmp::Reverse(e.1));
                let _ = tx.send(crate::state::DuResult {
                    base,
                    entries,
                    total,
                    scanned,
                    tree,
                });
            });
            Ok(ExecOutcome::Done {
                msg: Some("du: 后台扫描中…".to_owned()),
            })
        }
        Some("dup") => {
            // M93-2：三段式查重（size 分组 → 头 64KB → 全文流式哈希）+ inode 去重。
            let base = physical_base(state)?;
            let mut files: Vec<(std::path::PathBuf, u64, u64)> = Vec::new();
            let mut stack = vec![base.clone()];
            let mut count = 0usize;
            while let Some(dir) = stack.pop() {
                if count >= 10_000 {
                    break;
                }
                let Ok(rd) = std::fs::read_dir(&dir) else {
                    continue;
                };
                for e in rd.flatten() {
                    count += 1;
                    if let Ok(meta) = e.metadata() {
                        if meta.is_dir() {
                            stack.push(e.path());
                        } else if meta.len() > 0 {
                            #[cfg(unix)]
                            let ino = {
                                use std::os::unix::fs::MetadataExt;
                                meta.ino()
                            };
                            #[cfg(not(unix))]
                            let ino = 0u64;
                            files.push((e.path(), meta.len(), ino));
                        }
                    }
                }
            }
            use sha2::{Digest, Sha256};
            use std::io::Read as _;
            let head_hash = |path: &std::path::Path| -> Vec<u8> {
                let mut h = Sha256::new();
                if let Ok(mut f) = std::fs::File::open(path) {
                    let mut buf = vec![0u8; 64 * 1024];
                    let n = f.read(&mut buf).unwrap_or(0);
                    h.update(&buf[..n]);
                }
                h.finalize().to_vec()
            };
            let full_hash = |path: &std::path::Path| -> Option<Vec<u8>> {
                let mut f = std::fs::File::open(path).ok()?;
                let mut h = Sha256::new();
                let mut buf = vec![0u8; 256 * 1024];
                loop {
                    let n = f.read(&mut buf).ok()?;
                    if n == 0 {
                        break;
                    }
                    h.update(&buf[..n]);
                }
                Some(h.finalize().to_vec())
            };
            let mut by_size: std::collections::HashMap<u64, Vec<usize>> =
                std::collections::HashMap::new();
            for (i, (_, size, _)) in files.iter().enumerate() {
                by_size.entry(*size).or_default().push(i);
            }
            let mut groups: Vec<(String, u64)> = Vec::new();
            let mut seen_ino: std::collections::HashSet<u64> = std::collections::HashSet::new();
            for indices in by_size.values().filter(|v| v.len() > 1) {
                let mut by_head: std::collections::HashMap<Vec<u8>, Vec<usize>> =
                    std::collections::HashMap::new();
                for &i in indices {
                    let (path, _, ino) = &files[i];
                    if *ino != 0 && !seen_ino.insert(*ino) {
                        continue;
                    }
                    by_head.entry(head_hash(path)).or_default().push(i);
                }
                for cand in by_head.values().filter(|v| v.len() > 1) {
                    let mut by_full: std::collections::HashMap<Vec<u8>, Vec<String>> =
                        std::collections::HashMap::new();
                    for &i in cand {
                        let (path, _, _) = &files[i];
                        if let Some(hash) = full_hash(path) {
                            by_full.entry(hash).or_default().push(
                                path.strip_prefix(&base)
                                    .unwrap_or(path)
                                    .display()
                                    .to_string()
                                    .replace('\\', "/"),
                            );
                        }
                    }
                    for paths in by_full.into_values().filter(|v| v.len() > 1) {
                        groups.push((paths.join(" | "), paths.len() as u64));
                    }
                }
            }
            state.dup_result = Some(crate::state::DuResult {
                base,
                entries: groups,
                total: 0,
                scanned: count,
                tree: false,
            });
            Ok(ExecOutcome::EnterDupView)
        }
        Some("checksum") => {
            // M93-3：流式校验和生成 + sidecar 校验（md5/sha256）。
            let args: Vec<&str> = parts.collect();
            let algo = args.first().copied().unwrap_or("md5");
            if !matches!(algo, "md5" | "sha256") {
                return Err("checksum: 算法仅 md5 | sha256".to_owned());
            }
            let verify = args.iter().skip(1).any(|a| *a == "verify");
            let base = physical_base(state)?;
            let sidecar = base.join(format!("checksum.{algo}"));
            use sha2::Digest as _;
            let stream_hash = |path: &std::path::Path| -> Result<String, String> {
                let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
                let mut buf = vec![0u8; 256 * 1024];
                if algo == "md5" {
                    let mut h = md5::Md5::new();
                    loop {
                        let n =
                            std::io::Read::read(&mut file, &mut buf).map_err(|e| e.to_string())?;
                        if n == 0 {
                            break;
                        }
                        h.update(&buf[..n]);
                    }
                    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
                } else {
                    let mut h = sha2::Sha256::new();
                    loop {
                        let n =
                            std::io::Read::read(&mut file, &mut buf).map_err(|e| e.to_string())?;
                        if n == 0 {
                            break;
                        }
                        h.update(&buf[..n]);
                    }
                    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
                }
            };
            if verify {
                let body = std::fs::read_to_string(&sidecar)
                    .map_err(|e| format!("checksum: sidecar 读取失败: {e}"))?;
                let mut ok = 0usize;
                let mut bad = Vec::new();
                for line in body.lines().filter(|l| !l.trim().is_empty()) {
                    let Some((expected, name)) = line.split_once(" *") else {
                        continue;
                    };
                    let path = base.join(name);
                    match stream_hash(&path) {
                        Ok(actual) if actual == expected => ok += 1,
                        Ok(actual) => bad.push(format!("{name}: 期望 {expected} 实得 {actual}")),
                        Err(e) => bad.push(format!("{name}: {e}")),
                    }
                }
                return Ok(ExecOutcome::Done {
                    msg: Some(format!(
                        "checksum verify: {ok} 项通过{}",
                        if bad.is_empty() {
                            String::new()
                        } else {
                            format!("，{} 项失败\n{}", bad.len(), bad.join("\n"))
                        }
                    )),
                });
            }
            let names = selected_names(state);
            if names.is_empty() {
                return Err("checksum: 无选中条目".to_owned());
            }
            let mut lines = Vec::new();
            for name in &names {
                let hex =
                    stream_hash(&base.join(name)).map_err(|e| format!("checksum: {name}: {e}"))?;
                lines.push(format!("{hex} *{name}"));
            }
            std::fs::write(&sidecar, lines.join("\n") + "\n")
                .map_err(|e| format!("checksum: sidecar 写入失败: {e}"))?;
            Ok(ExecOutcome::Done {
                msg: Some(format!(
                    "checksum: {} 项已写入 {}",
                    lines.len(),
                    sidecar.display()
                )),
            })
        }
        Some("sync") => {
            // M37-3：目录同步——left→right / right→left（缺省 left→right）。
            // 策略：仅复制缺失（mirror --delete 需显式开关 + 确认）。
            // dry-run = 缺省（列出计划）；--apply 才执行。
            let args: Vec<&str> = parts.collect();
            let mut direction = "left-to-right";
            let mut apply = false;
            let mut delete = false;
            let mut confirm = false;
            let mut strategy = "missing";
            for a in &args {
                match *a {
                    "left-to-right" | "l2r" => direction = "left-to-right",
                    "right-to-left" | "r2l" => direction = "right-to-left",
                    "--apply" => apply = true,
                    "--delete" => {
                        delete = true;
                        strategy = "mirror";
                    }
                    "--confirm" => confirm = true,
                    "missing" => strategy = "missing",
                    "newer" => strategy = "newer",
                    "mirror" => {
                        strategy = "mirror";
                        delete = true;
                    }
                    other => {
                        return Err(format!(
                            "sync: 未知参数 {other}（missing|newer|mirror|left-to-right|right-to-left [--apply] [--delete] [--confirm]）"
                        ));
                    }
                }
            }
            let (left_base, left_items) = {
                let tab = state.active_tab();
                match &tab.location {
                    Location::Physical(p) => (p.clone(), tab.entries.clone()),
                    _ => return Err("sync: 需要 pane 为物理目录视图".to_owned()),
                }
            };
            let (right_base, right_items) = {
                let tab = state.active_tab();
                match &tab.right.location {
                    Location::Physical(p) => (p.clone(), tab.right.entries.clone()),
                    _ => return Err("sync: 需要 pane 为物理目录视图".to_owned()),
                }
            };
            let (src_base, src_items, dst_base) = if direction == "left-to-right" {
                (&left_base, &left_items, &right_base)
            } else {
                (&right_base, &right_items, &left_base)
            };
            // 镜像计划：源有目标无 → 复制；--delete 且目标有源无 → 删除。
            let mut to_copy: Vec<PathBuf> = Vec::new();
            let dst_items = if direction == "left-to-right" {
                &right_items
            } else {
                &left_items
            };
            let mut to_delete: Vec<PathBuf> = Vec::new();
            for item in src_items.iter().filter(|i| !i.is_dir) {
                let dst = dst_base.join(&item.name);
                let copy = if !dst.exists() {
                    true
                } else if strategy == "newer" {
                    std::fs::metadata(src_base.join(&item.name))
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        > std::fs::metadata(&dst)
                            .and_then(|m| m.modified())
                            .ok()
                            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                } else {
                    false
                };
                if copy {
                    to_copy.push(item.name.clone().into());
                }
            }
            if delete {
                for item in dst_items.iter().filter(|i| !i.is_dir) {
                    let src = src_base.join(&item.name);
                    if !src.exists() {
                        to_delete.push(dst_base.join(&item.name));
                    }
                }
            }
            let _ = (src_base, src_items, dst_base);
            if apply && delete && !to_delete.is_empty() && !confirm {
                return Err(format!(
                    "sync: {} 个目标文件将被删除；请再次执行 `:sync {direction} --apply --delete --confirm` 确认",
                    to_delete.len()
                ));
            }
            if !apply {
                return Ok(ExecOutcome::Done {
                    msg: Some(format!(
                        "sync({direction}/{strategy}) 计划: 复制 {} 项、删除 {} 项\n复制: {}\n删除: {}\n（--apply 执行，删除需 --confirm 二次确认）",
                        to_copy.len(),
                        to_delete.len(),
                        to_copy
                            .iter()
                            .take(10)
                            .map(|p| p.display().to_string())
                            .collect::<Vec<_>>()
                            .join(", "),
                        to_delete
                            .iter()
                            .take(10)
                            .map(|p| p.display().to_string())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )),
                });
            }
            // --apply 执行。
            let mut applied = 0usize;
            let mut failures: Vec<String> = Vec::new();

            let tab_id = state.active;
            for name in &to_copy {
                let (src, dst) = if direction == "left-to-right" {
                    (left_base.join(name), right_base.join(name))
                } else {
                    (right_base.join(name), left_base.join(name))
                };
                match crate::ops::copy_to_resolved(tab_id, &src, &dst) {
                    Ok(op) => {
                        state.undo_stack.push(op);
                        applied += 1;
                    }
                    Err(e) => failures.push(format!("{}: {e}", name.display())),
                }
            }
            for path in &to_delete {
                let mut m = None;
                execute_delete(state, &mut m, path.clone(), false, None);
                if m.is_none() {
                    applied += 1;
                } else {
                    failures.push(format!(
                        "删除 {}: {}",
                        path.display(),
                        m.unwrap_or_default()
                    ));
                }
            }
            refresh_tab_panes(state, tab_id);
            if failures.is_empty() {
                Ok(ExecOutcome::Done {
                    msg: Some(format!("sync({direction}): {applied} 项已应用（u 可撤销）")),
                })
            } else {
                Err(format!(
                    "sync: {applied} 项成功，失败 {}: {}",
                    failures.len(),
                    failures.join("; ")
                ))
            }
        }
        Some("extract") => {
            // M37-2 + M45-7a：归档解压——缺省目标 = **对侧** pane 物理目录
            // （裁决推翻旧「当前目录」默认）；支持 left/right/当前/对侧/路径。
            // ArchiveFs 逐成员 read → 本地写；zip-slip 防护（成员路径规范化
            // 拒绝 .. / 绝对路径）；单成员 64MB 护栏；逐成员入撤销栈（u 可逆）。
            let dest_dir = extract_dest(state, parts.next())?;
            if !dest_dir.is_dir() {
                return Err(format!("extract: 目标目录不存在: {}", dest_dir.display()));
            }
            // 光标条目 = 焦点 pane 的归档文件（M47-3：原恒取左栏）。
            let tab = state.active_tab();
            let Some(item) = tab.focused_entries().get(tab.focused_cursor()) else {
                return Err("extract: 无选中条目".to_owned());
            };
            let host = tab.focus_base().join(&item.name);
            if !crate::archive::is_archive_file(&item.name) {
                return Err(format!("extract: {} 不是受支持的归档格式", item.name));
            }
            // 逐成员解压（zip-slip 防护 / 64MB 护栏 / u 可逆）共用 extract_members。
            // M46-5：写入目标 pane 后立即刷新双侧列表（否则对侧条目滞后）。
            let tab_id = state.active;
            // M93-5：后台作业执行解压；UI 线程不阻塞，进度见 :jobs。
            // 测试态保持同步语义，避免异步时序让断言不稳定。
            #[cfg(not(test))]
            return Ok(ExecOutcome::SpawnExtract {
                host,
                dest: dest_dir,
                tab_id,
            });
            #[cfg(test)]
            let _ = (&host, &dest_dir, tab_id);
            #[allow(unreachable_code)]
            match extract_members(state, &host, &[String::new()], &dest_dir) {
                Ok(_applied) => {
                    crate::app::jobs::refresh_tab_panes(state, tab_id);
                    // M120-8：成功完成不再通知（错误/警告/确认保留）。
                    Ok(ExecOutcome::Done { msg: None })
                }
                Err(failures) => Err(format!(
                    "extract: 失败 {}: {}",
                    failures.len(),
                    failures.join("; ")
                )),
            }
        }
        Some("chmod") => {
            // M37-1：批量 chmod（八进制/符号；tags/v 选集/光标；-R 递归）。
            // POSIX only（std::os::unix::fs::PermissionsExt）——Windows 可读拒绝。
            #[cfg(not(unix))]
            {
                let _ = parts;
                Err("chmod: 仅 POSIX 平台支持（Windows 请用系统属性对话框）".to_owned())
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut recursive = false;
                let mut mode_str: Option<String> = None;
                for a in parts {
                    match a {
                        "-R" => recursive = true,
                        s => {
                            if mode_str.is_some() {
                                return Err("chmod: 多余参数（:chmod [-R] <mode>）".to_owned());
                            }
                            mode_str = Some(s.to_owned());
                        }
                    }
                }
                let Some(mode_str) = mode_str else {
                    return Err("chmod: 缺少模式（:chmod [-R] <mode>，如 644 / u+x）".to_owned());
                };
                // 八进制（3-4 位数字）优先；符号模式（u+x 等）简易解析。
                let mode = if mode_str.chars().all(|c| c.is_ascii_digit())
                    && (3..=4).contains(&mode_str.chars().count())
                {
                    u32::from_str_radix(&mode_str, 8)
                        .map_err(|e| format!("chmod: 非法八进制 {mode_str}: {e}"))?
                } else {
                    // 符号模式：[ugoa]*[+-=][rwxXst]（简易——全量重算）。
                    let cur = state
                        .active_tab()
                        .entries
                        .get(state.active_tab().cursor)
                        .map(|i| {
                            std::fs::metadata(base_dir_for_chmod(state, &i.name))
                                .map(|m| m.permissions().mode() & 0o777)
                                .unwrap_or(0)
                        })
                        .unwrap_or(0);
                    parse_symbolic_mode(&mode_str, cur)
                        .ok_or_else(|| format!("chmod: 非法符号模式 {mode_str}"))?
                };
                let names = selected_names(state);
                if names.is_empty() {
                    return Err("chmod: 无选中条目".to_owned());
                }
                let base = physical_base(state)?;
                let mut applied = 0usize;
                let mut failures: Vec<String> = Vec::new();
                for name in &names {
                    let target = base.join(name);
                    let targets: Vec<PathBuf> = if recursive {
                        let mut t = vec![target.clone()];
                        // 简易递归收集（万条上限）。
                        let mut stack = vec![target.clone()];
                        while let Some(dir) = stack.pop() {
                            if let Ok(rd) = std::fs::read_dir(&dir) {
                                for e in rd.flatten() {
                                    t.push(e.path());
                                    if e.file_type().map(|ft| ft.is_dir()).unwrap_or(false)
                                        && t.len() < 10_000
                                    {
                                        stack.push(e.path());
                                    }
                                }
                            }
                        }
                        t
                    } else {
                        vec![target.clone()]
                    };
                    for t in targets {
                        let perm = std::fs::metadata(&t)
                            .map(|m| {
                                let mut p = m.permissions();
                                p.set_mode(mode);
                                p
                            })
                            .map_err(|e| format!("{}: {e}", t.display()))?;
                        match std::fs::set_permissions(&t, perm) {
                            Ok(()) => applied += 1,
                            Err(e) => failures.push(format!("{}: {e}", t.display())),
                        }
                    }
                }
                if failures.is_empty() {
                    Ok(ExecOutcome::Done {
                        msg: Some(format!("chmod: {applied} 个路径已设 {mode_str}")),
                    })
                } else {
                    Err(format!(
                        "chmod: {applied} 项成功，失败 {}: {}",
                        failures.len(),
                        failures.join("; ")
                    ))
                }
            }
        }
        Some("archive-index") => {
            // IDX-CMD：status / cancel / clear。
            // IDX-CACHE-PATH：cmd_head 已由 parts.next() 消费，子命令必须用
            // next() 取；原 nth(1) 会跳过第一个参数，导致 status/cancel/clear
            // 全部落入用法错误。
            match parts.next().map(|s| s.to_ascii_lowercase()) {
                Some(s) if s == "status" => {
                    let rows = crate::archive::index_status();
                    Ok(ExecOutcome::Done {
                        msg: Some(if rows.is_empty() {
                            "无索引任务与缓存".to_owned()
                        } else {
                            rows.join("；")
                        }),
                    })
                }
                Some(s) if s == "cancel" => {
                    let host = parts
                        .next()
                        .map(std::path::PathBuf::from)
                        .ok_or_else(|| "用法: :archive-index cancel <归档路径>".to_owned())?;
                    let ok = crate::archive::cancel_index(&host);
                    Ok(ExecOutcome::Done {
                        msg: Some(if ok {
                            "已取消——部分索引已保留".to_owned()
                        } else {
                            "无进行中的索引任务".to_owned()
                        }),
                    })
                }
                Some(s) if s == "clear" => {
                    let n = crate::archive::clear_cache().map_err(|e| e.to_string())?;
                    // ARCHIVE-CLEAR-SYNC：clear 后立即刷新所有 tab/pane 的列表，
                    // 状态列 ✓ 同步回到未索引，无需退出重进。
                    let cfg = state.config.clone();
                    for idx in 0..state.tabs.len() {
                        let _ = state.tabs[idx].reload_current(cfg.clone());
                        let _ = state.tabs[idx].right.refresh(cfg.clone());
                    }
                    Ok(ExecOutcome::Done {
                        msg: Some(crate::i18n::index_files_cleared(n)),
                    })
                }
                Some(s) if s == "delete" => {
                    // ARCHIVE-IDX-MGMT：删除指定归档的索引缓存（全局 clear 仍保留）。
                    let host = parts
                        .next()
                        .map(std::path::PathBuf::from)
                        .ok_or_else(|| "用法: :archive-index delete <归档路径>".to_owned())?;
                    let n = crate::archive::delete_index(&host).map_err(|e| e.to_string())?;
                    Ok(ExecOutcome::Done {
                        msg: Some(format!("已删除 {n} 个该归档的索引缓存文件")),
                    })
                }
                Some(s) if s == "retry" => {
                    // ARCHIVE-ERR-FIX / 无参重试：缺路径时取焦点归档——活动 tab 在归档 VFS
                    // （Location::Archive）直接用 host；否则取光标所在压缩文件。
                    let host = match parts.next() {
                        Some(p) => std::path::PathBuf::from(p),
                        None => match &state.active_tab().location {
                            crate::tab::Location::Archive { host, .. } => host.clone(),
                            crate::tab::Location::Physical(dir) => {
                            // 光标停在压缩文件上时取其路径。
                            state
                                .active_tab()
                                .entries
                                .get(state.active_tab().cursor)
                                .map(|e| dir.join(&e.name))
                                .unwrap_or_else(|| dir.to_path_buf())
                        }
                        _ => std::path::PathBuf::new(),
                    }
                    };
                    if host.as_os_str().is_empty() {
                        return Err("用法: :archive-index retry <归档路径>（或焦点在归档/VFS 时无参）".to_owned());
                    }
                    let ok = crate::archive::retry_index(&host);
                    Ok(ExecOutcome::Done {
                        msg: Some(if ok {
                            "已重新排队索引".to_owned()
                        } else {
                            "无该归档的索引任务（重新打开归档即可开始）".to_owned()
                        }),
                    })
                }
                _ => Err(
                    "用法: :archive-index status | cancel <路径> | delete <路径> | clear | retry [<路径>]".to_owned(),
                ),
            }
        }
        Some("archive") => {
            // M25-3/M25-4/M48-8：归档创建；M119：可选首参 left/right 指定
            // 产物栏（其它参数保持默认/原语义），缺省仍为对侧栏。
            let all: Vec<&str> = parts.collect();
            let (side, args): (Option<crate::tab::Focus>, Vec<&str>) = match all.split_first() {
                Some((s, rest)) if *s == "left" => (Some(crate::tab::Focus::Left), rest.to_vec()),
                Some((s, rest)) if *s == "right" => (Some(crate::tab::Focus::Right), rest.to_vec()),
                _ => (None, all),
            };
            // M120-11：left/right 之后的绝对路径目标（类似 :extract）。
            let (target_dir, args): (Option<PathBuf>, Vec<&str>) = match args.split_first() {
                Some((p, rest)) if std::path::Path::new(p).is_absolute() => {
                    (Some(PathBuf::from(p)), rest.to_vec())
                }
                _ => (None, args),
            };
            let default_checksum =
                ops::Checksum::parse(&state.config.archive.checksum).unwrap_or(ops::Checksum::Md5);
            let plan = |format, name: &str, checksum| {
                if let Some(dir) = target_dir.clone() {
                    archive_plan_with_dest(state, format, name, checksum, Some(dir))
                } else {
                    archive_plan_with_side(state, format, name, checksum, side)
                }
            };
            match args.as_slice() {
                [] => {
                    // 默认：zip + 配置校验 + 预填名；M119 仅覆盖目标栏。
                    let name = format!("{}.zip", archive_default_name(state));
                    let (op, names, target, base) = plan(
                        ops::ArchiveFormat::Zip,
                        &name,
                        default_checksum,
                    )?;
                    Ok(ExecOutcome::SpawnJob { op, names, target, base, clear_tags_pane: None })
                }
                ["-i"] => {
                    let input = archive_default_name(state);
                    Ok(ExecOutcome::ShowArchiveDialog {
                        input,
                        target_side: side,
                        target_dir,
                    })
                }
                [name, kv] if kv.starts_with("checksum=") => {
                    let format = ops::ArchiveFormat::infer(name).ok_or_else(|| {
                        format!("archive: 无法从 {name} 推断格式（内建 zip/tar/tar.gz/7z；CLI rar/cab/lzh/tar.xz/tar.bz2/tar.zst）")
                    })?;
                    let checksum = ops::Checksum::parse(&kv["checksum=".len()..])
                        .ok_or_else(|| "archive: 校验类型需 md5 / sha256 / none".to_owned())?;
                    let (op, names, target, base) = plan(format, name, checksum)?;
                    Ok(ExecOutcome::SpawnJob { op, names, target, base, clear_tags_pane: None })
                }
                [fmt, name] => {
                    let format = ops::ArchiveFormat::parse(fmt)
                        .ok_or_else(|| format!("archive: 未知格式 {fmt}（内建 zip/tar/tar.gz/7z；CLI rar/cab/lzh/tar.xz/tar.bz2/tar.zst）"))?;
                    let (op, names, target, base) = plan(format, name, default_checksum)?;
                    Ok(ExecOutcome::SpawnJob { op, names, target, base, clear_tags_pane: None })
                }
                [name] => {
                    let format = ops::ArchiveFormat::infer(name).ok_or_else(|| {
                        "archive: 无法从扩展名推断格式（内建 zip/tar/tar.gz/7z；CLI rar/cab/lzh/tar.xz/tar.bz2/tar.zst）".to_owned()
                    })?;
                    let (op, names, target, base) = plan(format, name, default_checksum)?;
                    Ok(ExecOutcome::SpawnJob { op, names, target, base, clear_tags_pane: None })
                }
                [fmt, name, kv] if kv.starts_with("checksum=") => {
                    let format = ops::ArchiveFormat::parse(fmt)
                        .ok_or_else(|| format!("archive: 未知格式 {fmt}（内建 zip/tar/tar.gz/7z；CLI rar/cab/lzh/tar.xz/tar.bz2/tar.zst）"))?;
                    let checksum = ops::Checksum::parse(&kv["checksum=".len()..])
                        .ok_or_else(|| "archive: 校验类型需 md5 / sha256 / none".to_owned())?;
                    let (op, names, target, base) = plan(format, name, checksum)?;
                    Ok(ExecOutcome::SpawnJob { op, names, target, base, clear_tags_pane: None })
                }
                [_, _, _] => Err("archive: 参数错误（:archive [left|right] [zip|tar|tar.gz] <名> [checksum=md5|sha256|none]）".to_owned()),
                _ => Err("archive: 参数过多（:archive [left|right] [zip|tar|tar.gz] <名> [checksum=md5|sha256|none]）".to_owned()),
            }
        }
        Some("gi") | Some("gitui") => {
            // M25-6：`:gitui` 同 gi 语义——PATH 优先级探测，复用 RunUserCommand
            // 分流（terminal_in_new_window 一致）。
            let focus = state.active_tab().focus_base().to_path_buf();
            match git_tui_for_dir(&state.config.ui, &focus) {
                Ok(ExternalRun::Multiplexer(msg)) => Ok(ExecOutcome::Done {
                    msg: (!msg.is_empty()).then_some(msg),
                }),
                Ok(ExternalRun::CurrentPane(cmd)) => Ok(ExecOutcome::RunExternal { cmd }),
                Err(e) => Err(e),
            }
        }
        // M95-5：文件分割 / 合并（分块流式，逐文件入撤销栈）。
        Some("split") => {
            let size: u64 = parts
                .next()
                .ok_or_else(|| "split: 缺少块大小（字节）".to_owned())?
                .parse()
                .map_err(|_| "split: 块大小非法".to_owned())?;
            if size == 0 {
                return Err("split: 块大小须 > 0".to_owned());
            }
            let base = physical_base(state)?;
            let names = selected_names(state);
            if names.is_empty() {
                return Err("split: 无选中文件".to_owned());
            }
            let tab_id = state.active;
            let mut made = 0usize;
            for name in &names {
                let src = base.join(name);
                let mut file =
                    std::fs::File::open(&src).map_err(|e| format!("split: {name}: {e}"))?;
                let mut buf = vec![0u8; size.min(1024 * 1024) as usize];
                let mut idx = 1usize;
                loop {
                    let want = (size as usize).min(buf.len());
                    let mut filled = 0usize;
                    while filled < want {
                        let n = std::io::Read::read(&mut file, &mut buf[filled..want])
                            .map_err(|e| format!("split: {name}: {e}"))?;
                        if n == 0 {
                            break;
                        }
                        filled += n;
                    }
                    if filled == 0 {
                        break;
                    }
                    let part = base.join(format!("{name}.part{idx:03}"));
                    std::fs::write(&part, &buf[..filled])
                        .map_err(|e| format!("split: 写入失败: {e}"))?;
                    state.undo_stack.push(crate::state::UndoableOp::Create {
                        tab_id,
                        path: part,
                        recursive: false,
                    });
                    made += 1;
                    idx += 1;
                    if (idx - 1) as u64 * size
                        >= std::fs::metadata(&src).map(|m| m.len()).unwrap_or(0)
                    {
                        break;
                    }
                }
            }
            Ok(ExecOutcome::Done {
                msg: Some(format!("split: 生成 {made} 个分块（u 可逆）")),
            })
        }
        Some("join") => {
            let base = physical_base(state)?;
            let names = selected_names(state);
            if names.len() < 2 {
                return Err("join: 至少选中两个分块".to_owned());
            }
            let out_name = parts.next().unwrap_or("joined.bin");
            let out = base.join(out_name);
            if out.exists() {
                return Err(format!("join: 目标已存在 {out_name}"));
            }
            let mut data = Vec::new();
            for name in &names {
                data.extend(
                    std::fs::read(base.join(name)).map_err(|e| format!("join: {name}: {e}"))?,
                );
            }
            std::fs::write(&out, &data).map_err(|e| format!("join: 写入失败: {e}"))?;
            state.undo_stack.push(crate::state::UndoableOp::Create {
                tab_id: state.active,
                path: out,
                recursive: false,
            });
            Ok(ExecOutcome::Done {
                msg: Some(format!("join: {out_name}（{} 字节，u 可逆）", data.len())),
            })
        }
        // M95-4：Git 扩展命令（复用 git CLI 零依赖路线）。
        Some("log") => {
            let root = git_root_of(state.active_tab().focus_base())
                .ok_or_else(|| "log: 当前目录不在 git 仓库中".to_owned())?;
            let n = parts.next().unwrap_or("10");
            let out = crate::git::run_git(&root, &["log", "--oneline", "-n", n])?;
            Ok(ExecOutcome::Done {
                msg: Some(format!("git log:\n{out}")),
            })
        }
        Some("branch") => {
            let root = git_root_of(state.active_tab().focus_base())
                .ok_or_else(|| "branch: 当前目录不在 git 仓库中".to_owned())?;
            match parts.next() {
                None => {
                    let cur = crate::git::run_git(&root, &["branch", "--show-current"])?;
                    let all = crate::git::run_git(&root, &["branch", "--list"])?;
                    Ok(ExecOutcome::Done {
                        msg: Some(format!("当前分支: {cur}\n{all}")),
                    })
                }
                Some(name) => {
                    crate::git::run_git(&root, &["checkout", name])?;
                    crate::app::jobs::refresh_tab_panes(state, state.active);
                    Ok(ExecOutcome::Done {
                        msg: Some(format!("已切换到分支 {name}")),
                    })
                }
            }
        }
        Some("stash") => {
            let root = git_root_of(state.active_tab().focus_base())
                .ok_or_else(|| "stash: 当前目录不在 git 仓库中".to_owned())?;
            let action = parts.next().unwrap_or("list");
            let (args, label) = match action {
                "list" => (vec!["stash", "list"], "stash 列表"),
                "pop" => (vec!["stash", "pop"], "已弹出最近 stash"),
                _ => return Err("stash: 仅支持 list | pop".to_owned()),
            };
            let out = crate::git::run_git(&root, &args)?;
            Ok(ExecOutcome::Done {
                msg: Some(format!("{label}: {out}")),
            })
        }
        Some("blame") => {
            let root = git_root_of(state.active_tab().focus_base())
                .ok_or_else(|| "blame: 当前目录不在 git 仓库中".to_owned())?;
            let tab = state.active_tab();
            let name = tab
                .focused_entries()
                .get(tab.focused_cursor())
                .map(|e| e.name.clone())
                .ok_or_else(|| "blame: 无选中文件".to_owned())?;
            let out = crate::git::run_git(&root, &["blame", "--", &name])?;
            let preview: Vec<&str> = out.lines().take(12).collect();
            Ok(ExecOutcome::Done {
                msg: Some(format!("blame {name}:\n{}", preview.join("\n"))),
            })
        }
        Some("docker") => {
            // DOCKER-2：容器 VFS 入口。
            // DOCKER-UI-7：进入新的 Docker 模式前清掉旧驻留覆盖层。
            state.active_tab_mut().docker_dormant = None;
            match parts.next() {
                None => Ok(ExecOutcome::Done {
                    msg: Some(start_docker_load(
                        state,
                        crate::remote::docker::DockerListMode::Regular,
                        None,
                    )),
                }),
                Some(sub) => {
                    if let Some(mode) = crate::remote::docker::DockerListMode::parse_arg(sub) {
                        if parts.next().is_some() {
                            return Err(format!(
                                "docker: `{sub}` 后不接受额外参数（用法 :docker [regular|sudo|merge] 或 :docker attach <容器名>）"
                            ));
                        }
                        return Ok(ExecOutcome::Done {
                            msg: Some(start_docker_load(state, mode, None)),
                        });
                    }
                    match sub {
                        "attach" => {
                            let name = parts.next().ok_or_else(|| {
                                "docker: 用法 :docker attach <容器名>（:docker [regular|sudo|merge] 列出容器）"
                                    .to_owned()
                            })?;
                            let m = docker_attach(state, name)?;
                            Ok(ExecOutcome::Done { msg: Some(m) })
                        }
                        other => Err(format!(
                            "docker: 未知子命令 `{other}`（用法 :docker [regular|sudo|merge] 或 :docker attach <容器名>）"
                        )),
                    }
                }
            }
        }
        Some("remote") => match parts.next() {
            // REMOTE-CONTRACT §1：无参进入远端配置列表。
            None => Ok(ExecOutcome::EnterRemoteList {
                items: crate::remote::config::resolve_all_items(
                    &config::data_dir().join("remotes.toml"),
                    &config::ssh_config_path(),
                    &state.remote_temp_entries,
                    &crate::remote::phone::discover_items(),
                ),
            }),
            Some(arg) => {
                let known = crate::remote::config::resolve_all(
                    &config::data_dir().join("remotes.toml"),
                    &config::ssh_config_path(),
                );
                if let Some((key, entry)) =
                    crate::remote::config::parse_temp_remote_spec(arg, &known)
                {
                    // REMOTE-CONTRACT §9：临时连接不持久化，仅登记会话内 temp 条目。
                    state.remote_temp_entries.retain(|(k, _)| k != &key);
                    state.remote_temp_entries.push((key.clone(), entry.clone()));
                    let params = entry.to_params(&key);
                    return match remote_connect_enter(state, &key, params) {
                        Ok(m) => Ok(ExecOutcome::Done { msg: Some(m) }),
                        Err(RemoteConnectErr::Fingerprint { name, params, fp }) => {
                            Ok(ExecOutcome::RemoteFingerprint {
                                name,
                                params: *params,
                                fp,
                            })
                        }
                        Err(RemoteConnectErr::Auth { name, params }) => {
                            Ok(ExecOutcome::RemotePass {
                                name,
                                params: *params,
                            })
                        }
                        Err(RemoteConnectErr::Other(e)) => {
                            state.remote_temp_entries.retain(|(k, _)| k != &key);
                            Err(e)
                        }
                    };
                }
                enter_remote_by_name(state, arg)
            }
        },
        Some("recent") => {
            // M16 NAV-4：近期视角——全部条目按最后访问时间倒序（含会话合并）。
            // M45-5a：cmd topic 不可跳转，从选择器剔除（':cmdmark' 书签另走 `'` 展开）。
            let entries = without_cmd_topic(load_jump_entries(state, JumpKind::Recent)?);
            Ok(ExecOutcome::OpenJump {
                kind: JumpKind::Recent,
                entries,
            })
        }
        Some("rename" | "mkdir" | "touch" | "copy" | "move" | "mk")
            if matches!(state.active_tab().location, Location::Remote { .. }) =>
        {
            // M20-1：远端写命令（与本地同键同语义；undo 入撤销栈）。
            // M22-4：`:mk <名>` = 远端 mkdir + 进入该目录。
            let is_mkdir = cmd_head == Some("mkdir");
            let is_mk = cmd_head == Some("mk");
            let is_touch = cmd_head == Some("touch");
            let is_copy = cmd_head == Some("copy");
            let arg = parts
                .next()
                .ok_or_else(|| format!("{}: 缺少参数", cmd_head.unwrap_or_default()))?
                .to_owned();
            let (remote, base) = match &state.active_tab().location.clone() {
                Location::Remote { remote, path } => (remote.clone(), path.clone()),
                _ => return Err("remote: 非远端视图".to_owned()),
            };
            let dest = if base == std::path::Path::new("/") {
                PathBuf::from(format!("/{arg}"))
            } else {
                base.join(&arg)
            };
            let backend = state
                .remote_sessions
                .get(&remote)
                .ok_or_else(|| "remote: 会话已断开".to_owned())?;
            let kind = if is_mkdir || is_mk {
                backend.create_dir(&dest).map_err(|e| e.to_string())?;
                crate::state::RemoteUndo::Create {
                    path: dest.clone(),
                    is_dir: true,
                }
            } else if is_touch {
                backend.write(&dest, b"").map_err(|e| e.to_string())?;
                crate::state::RemoteUndo::Create {
                    path: dest.clone(),
                    is_dir: false,
                }
            } else {
                let tab = state.active_tab();
                let src = tab
                    .entries
                    .get(tab.cursor)
                    .map(|item| {
                        if base == std::path::Path::new("/") {
                            PathBuf::from(format!("/{}", item.name))
                        } else {
                            base.join(&item.name)
                        }
                    })
                    .ok_or_else(|| "copy: 无选中条目".to_owned())?;
                if is_copy {
                    let data = backend.read(&src).map_err(|e| e.to_string())?;
                    backend.write(&dest, &data).map_err(|e| e.to_string())?;
                } else {
                    backend.rename(&src, &dest).map_err(|e| e.to_string())?;
                }
                crate::state::RemoteUndo::Rename {
                    from: src,
                    to: dest.clone(),
                }
            };
            let tab_id = state.active;
            state.undo_stack.push(crate::state::UndoableOp::Remote {
                tab_id,
                remote: remote.clone(),
                kind,
            });
            // M22-4：`:mk` 创建后进入新目录（其余命令刷新当前目录）。
            let nav_target = if is_mk { &dest } else { &base };
            let _ = remote_navigate(state, nav_target);
            Ok(ExecOutcome::Done {
                msg: Some(format!(
                    "{}: {arg} OK{}",
                    cmd_head.unwrap_or_default(),
                    if is_mk { "（已进入）" } else { "" }
                )),
            })
        }
        Some("q" | "quit") => Ok(ExecOutcome::Quit),
        Some("cd") => {
            // M5-3：切换当前 tab 到目标目录（保留原名导航语义）。
            // M21-E8：进入成功实时记录（记录补全：目录 :cd 调用点）。
            // M22-1：相对路径相对**当前 tab 目录**解析（原为进程 CWD，
            // M21-E5 CI 实测漂移）；解析后恒为绝对路径。
            let dir_arg = parts.next().ok_or_else(|| "cd: 缺少目录".to_owned())?;
            // M24-7：`~` 展开为 HOME 后再解析（相对路径仍锚定当前 tab 目录）。
            let target = {
                // M45-6a：相对路径锚定焦点 pane 基准目录（M41-1 内部命令作用于
                // 焦点 pane）；原用 active_tab().location.base_dir() 恒左栏。
                // 用 focus_base 而非 physical_base——cd 是导航，归档/远端视图
                // 也应可 cd 离开，不受写操作只读守卫限制。
                let cur = state.active_tab().focus_base().to_path_buf();
                let p = PathBuf::from(expand_home_arg(dir_arg));
                if p.is_absolute() { p } else { cur.join(p) }
            };
            if !target.is_dir() {
                return Err(format!("cd: 目录不存在: {dir_arg}"));
            }
            let target = normalize_lexical(&target);
            let cfg = state.config.clone();
            let tab = state.active_tab_mut();
            // FIX-1222：左右 pane 均按各自历史栈导航（右 pane 不再无历史）。
            match tab.focus {
                crate::tab::Focus::Right => {
                    tab.right
                        .navigate_to(Location::Physical(target), cfg)
                        .map_err(|e| format!("cd: {e}"))?;
                }
                crate::tab::Focus::Left => {
                    tab.navigate_to(Location::Physical(target), cfg)
                        .map_err(|e| format!("cd: {e}"))?;
                }
            }
            let tab_id = state.active;
            let side = state.active_side();
            record_live_visit(state, tab_id, side);
            Ok(ExecOutcome::Done { msg: None })
        }
        Some("help") => {
            // M57：帮助只在应用内执行（不透明覆盖层 + 页内 / 搜索）。
            // 已移除 `rvifm help` 外部子命令，`help_in_new_window` 配置随之失效。
            Ok(ExecOutcome::EnterHelp)
        }
        Some("tabnew") => {
            if state.new_tab_here() {
                Ok(ExecOutcome::Done { msg: None })
            } else {
                Err("tabnew: 目录读取失败".to_owned())
            }
        }
        Some("tabclose") => {
            // 关闭标签不可撤销：明确提示（M2-6）。
            if state.close_tab() {
                Ok(ExecOutcome::Quit)
            } else {
                Ok(ExecOutcome::Done {
                    msg: Some("标签已关闭（不可撤销）".to_owned()),
                })
            }
        }
        Some("tabmove") => {
            let n = parts
                .next()
                .map(str::parse::<usize>)
                .transpose()
                .map_err(|_| "tabmove: 位置必须是数字".to_owned())?;
            state.move_tab(n);
            Ok(ExecOutcome::Done { msg: None })
        }
        Some("tabname") => {
            // M39-6：命名标签——`:tabname <名>` 设置（标签栏显示名）；无参清除。
            // 仅内存（会话恢复不保存，SIMPLIFIED）。
            let name = parts.next();
            let tab = state.active_tab_mut();
            match name {
                Some(n) => {
                    tab.name = Some(n.to_owned());
                    Ok(ExecOutcome::Done {
                        msg: Some(format!("tabname: 已命名当前标签为 {n}")),
                    })
                }
                None => {
                    let had = tab.name.take().is_some();
                    Ok(ExecOutcome::Done {
                        msg: Some(if had {
                            "tabname: 已清除当前标签名".to_owned()
                        } else {
                            "tabname: 当前标签无命名".to_owned()
                        }),
                    })
                }
            }
        }
        Some("rename") => {
            // M21-E4：无参 `:rename` → $EDITOR 批量（与 cw/R 同管线）；
            // 带参保持 M2-3 单项直改。
            let Some(new_name) = parts.next() else {
                if state.active_tab().in_results() {
                    return Err("搜索结果视图只读".to_owned());
                }
                if state.active_tab().on_parent_row {
                    return Err("`..` 行仅导航".to_owned());
                }
                let base = physical_base(state)?;
                let tab = state.active_tab();
                let names: Vec<String> = if tab.focused_tags().is_empty() {
                    tab.focused_entries()
                        .get(tab.focused_cursor())
                        .map(|i| i.name.clone())
                        .into_iter()
                        .collect()
                } else {
                    tab.focused_entries()
                        .iter()
                        .filter(|i| tab.focused_tags().contains(&i.name))
                        .map(|i| i.name.clone())
                        .collect()
                };
                if names.is_empty() {
                    return Err("rename: 无选中条目".to_owned());
                }
                return Ok(ExecOutcome::BatchRename { base, names });
            };
            // M28-2：结构化形态（s///、prefix=、suffix=、seq=）→ 结果视图
            // 预览（RenamePreview），y 应用整批 / Esc 取消（取消不动文件）。
            // 结果视图/`..` 行守卫：物理视图专属，先拒绝。
            if looks_structured_rename(new_name) {
                if state.active_tab().in_results() {
                    return Err("搜索结果视图只读".to_owned());
                }
                if state.active_tab().on_parent_row {
                    return Err("`..` 行仅导航".to_owned());
                }
                let plan = rename_preview_plan(state, new_name)?;
                let base = physical_base(state)?;
                let items: Vec<crate::search::ResultItem> = plan
                    .iter()
                    .map(|p| crate::search::ResultItem {
                        path: p.old.clone(),
                        line: None,
                        text: match p.skip {
                            Some(reason) => format!("（{reason}）"),
                            None => p.new.clone(),
                        },
                        size: 0,
                    })
                    .collect();
                let tab = state.active_tab_mut();
                tab.enter_results(
                    crate::search::SearchKind::RenamePreview,
                    new_name.to_owned(),
                    base,
                    items,
                    false,
                );
                tab.pending_rename = Some(
                    plan.into_iter()
                        .filter(|p| p.skip.is_none())
                        .map(|p| (p.old, p.new))
                        .collect(),
                );
                return Ok(ExecOutcome::Done { msg: None });
            }
            // M2-3：重命名选中条目（新名字不含空白；含空格的名字在 M5-4 统一解析）。
            let base = physical_base(state)?;
            let tab = state.active_tab();
            let path = tab
                .focused_entries()
                .get(tab.focused_cursor())
                .map(|item| base.join(&item.name))
                .ok_or_else(|| "rename: 无选中条目".to_owned())?;
            // 提权重试的目标路径与 ops::rename_to 内部校验产物一致（base.join）。
            let target = base.join(new_name);
            let op = match ops::rename_to(state.active, &path, new_name) {
                Ok(op) => op,
                Err(e) if crate::ops::is_permission_denied(&e) && cfg!(unix) => {
                    return Ok(ExecOutcome::Escalate {
                        op: crate::privilege::PrivOp::Rename {
                            from: path,
                            to: target,
                        },
                    });
                }
                Err(e) => return Err(format!("rename: {e}")),
            };
            state.undo_stack.push(op);
            let _tid = state.active;
            refresh_tab_panes(state, _tid);
            Ok(ExecOutcome::Done { msg: None })
        }
        Some("move") => {
            // M2-4：移动选中条目到目标目录（保留原名；`yy`/`P` 键位在 M10 接入）。
            let dir_arg = parts
                .next()
                .ok_or_else(|| "move: 缺少目标目录".to_owned())?;
            // M24-7：目标目录 `~` 展开为 HOME。
            let target = PathBuf::from(expand_home_arg(dir_arg));
            let base = physical_base(state)?;
            let tab = state.active_tab();
            let path = tab
                .focused_entries()
                .get(tab.focused_cursor())
                .map(|item| base.join(&item.name))
                .ok_or_else(|| "move: 无选中条目".to_owned())?;
            let op = match ops::move_to(state.active, &path, &target) {
                Ok(op) => op,
                Err(e) if crate::ops::is_permission_denied(&e) && cfg!(unix) => {
                    return Ok(ExecOutcome::Escalate {
                        op: crate::privilege::PrivOp::Move {
                            from: path,
                            to: target,
                        },
                    });
                }
                Err(e) => return Err(format!("move: {e}")),
            };
            state.undo_stack.push(op);
            let _tid = state.active;
            refresh_tab_panes(state, _tid);
            Ok(ExecOutcome::Done { msg: None })
        }
        Some("copy") => {
            // M2-4b（SPEC §5 M2 MUST）：复制选中条目到目标目录（保留原名）；
            // undo = 删除生成的副本；`p`（PutCopy）键位在 M10 接入。
            let dir_arg = parts
                .next()
                .ok_or_else(|| "copy: 缺少目标目录".to_owned())?;
            // M24-7：目标目录 `~` 展开为 HOME。
            let target = PathBuf::from(expand_home_arg(dir_arg));
            let base = physical_base(state)?;
            let tab = state.active_tab();
            let path = tab
                .focused_entries()
                .get(tab.focused_cursor())
                .map(|item| base.join(&item.name))
                .ok_or_else(|| "copy: 无选中条目".to_owned())?;
            let op = match ops::copy_to(state.active, &path, &target) {
                Ok(op) => op,
                Err(e) if crate::ops::is_permission_denied(&e) && cfg!(unix) => {
                    return Ok(ExecOutcome::Escalate {
                        op: crate::privilege::PrivOp::Copy {
                            from: path,
                            to: target,
                        },
                    });
                }
                Err(e) => return Err(format!("copy: {e}")),
            };
            state.undo_stack.push(op);
            let _tid = state.active;
            refresh_tab_panes(state, _tid);
            Ok(ExecOutcome::Done { msg: None })
        }
        Some("tag") => {
            // M3-3：对标记集合执行批量复制/移动/删除。
            // 逐文件入撤销栈（LIFO 逆序还原）；已消失的标记条目跳过。
            let action = parts
                .next()
                .ok_or_else(|| "tag: 缺少动作（delete / copy|move <目录>）".to_owned())?;
            match action {
                "delete" => {
                    // FIX-BMARK-TAG-2：判空按焦点 pane（与 execute_tag_delete 同源）。
                    if state.active_tab().tagged_count_focused() == 0 {
                        Ok(ExecOutcome::Done {
                            msg: Some("tag: 无标记文件".to_owned()),
                        })
                    } else {
                        Ok(ExecOutcome::ConfirmTagDelete)
                    }
                }
                "copy" | "move" => {
                    let dir_arg = parts
                        .next()
                        .ok_or_else(|| format!("tag {action}: 缺少目标目录"))?;
                    // M24-7：目标目录 `~` 展开为 HOME。
                    let target = PathBuf::from(expand_home_arg(dir_arg));
                    let base = physical_base(state)?;
                    // M86-6：取焦点栏的 t 标记（原固定左栏，右栏标记会删错对象）。
                    let names: Vec<String> =
                        state.active_tab().focused_tags().iter().cloned().collect();
                    if names.is_empty() {
                        return Ok(ExecOutcome::Done {
                            msg: Some("tag: 无标记文件".to_owned()),
                        });
                    }
                    // M13-8：批量复制/移动 → 后台作业（run 内 spawn）；
                    // 完成后主线程入撤销栈（`u` 可逆）并清空标记。
                    Ok(ExecOutcome::SpawnJob {
                        op: action.to_owned(),
                        names,
                        target,
                        base,
                        clear_tags_pane: Some(state.active_tab().focus),
                    })
                }
                other => Err(format!(
                    "tag: 未知动作 {other}（delete / copy|move <目录>）"
                )),
            }
        }
        Some("link") => {
            // M28-1：符号链接创建——`:link <dest>`。作用域 = 标记/可视/光标
            //（selected_names，与 M23-10 复制同口径）；dest 为已存在目录 →
            // 其内逐条目建同名链接（批量），否则作为单个链接路径；预检
            // 全过才开始创建（无半成品），预检后 IO 失败已建条目留在
            // 撤销栈可 `u` 逆。远端/归档/结果/树视图被既有守卫拒绝。
            let dest_raw = parts
                .next()
                .ok_or("link: 缺少目标路径（:link <dest>；dest 为已存在目录时在其内建链）")?;
            if parts.next().is_some() {
                return Err("link: 参数过多（:link <dest>）".to_owned());
            }
            let base = physical_base(state)?;
            let dest_path = {
                let p = std::path::Path::new(dest_raw);
                if p.is_absolute() {
                    p.to_path_buf()
                } else {
                    base.join(p)
                }
            };
            let names = selected_names(state);
            if names.is_empty() {
                return Err("link: 无选中条目".to_owned());
            }
            let batch = dest_path.is_dir();
            if !batch && names.len() > 1 {
                return Err(format!(
                    "link: {n} 个条目需要 dest 为已存在的目录",
                    n = names.len()
                ));
            }
            let (targets, links): (Vec<PathBuf>, Vec<PathBuf>) = if batch {
                names
                    .iter()
                    .map(|n| (base.join(n), dest_path.join(n)))
                    .unzip()
            } else {
                (vec![base.join(&names[0])], vec![dest_path.clone()])
            };
            // 预检：父目录存在 + 链接路径无冲突 → 全部通过才开始创建。
            for link in &links {
                let Some(parent) = link.parent() else {
                    return Err("link: 非法链接路径".to_owned());
                };
                if !parent.as_os_str().is_empty() && !parent.is_dir() {
                    return Err(format!(
                        "link: 父目录不存在: {}",
                        parent.display().to_string().replace('\\', "/")
                    ));
                }
                if std::fs::symlink_metadata(link).is_ok() {
                    return Err(format!(
                        "link: 目标已存在（不覆盖）: {}",
                        link.display().to_string().replace('\\', "/")
                    ));
                }
            }
            let mut created: Vec<crate::state::UndoableOp> = Vec::new();
            for (target, link) in targets.iter().zip(&links) {
                match crate::ops::create_link(state.active, target, link) {
                    Ok(op) => created.push(op),
                    Err(e) => {
                        let n = created.len();
                        for op in created.drain(..) {
                            state.undo_stack.push(op);
                        }
                        refresh_tab_panes(state, state.active);
                        if n == 0 {
                            return Err(format!("link: {e}"));
                        }
                        return Err(format!(
                            "link: 部分完成（已建 {n} 条留在撤销栈，u 可逆）: {e}"
                        ));
                    }
                }
            }
            let count = created.len();
            for op in created {
                state.undo_stack.push(op);
            }
            refresh_tab_panes(state, state.active);
            Ok(ExecOutcome::Done {
                msg: Some(format!(
                    "已创建 {count} 个符号链接 -> {}",
                    dest_path.display().to_string().replace('\\', "/")
                )),
            })
        }
        Some(cmd @ ("mkdir" | "touch")) => {
            // M2-5：在当前目录新建目录/空文件。
            let name = parts.next().ok_or_else(|| format!("{cmd}: 缺少名字"))?;
            let base = physical_base(state)?;
            let result = if cmd == "mkdir" {
                ops::create_dir(state.active, &base, name)
            } else {
                ops::create_file(state.active, &base, name)
            };
            let op = match result {
                Ok(op) => op,
                Err(e) if crate::ops::is_permission_denied(&e) && cfg!(unix) => {
                    return Ok(ExecOutcome::Escalate {
                        op: if cmd == "mkdir" {
                            crate::privilege::PrivOp::CreateDir {
                                path: base.join(name),
                            }
                        } else {
                            crate::privilege::PrivOp::CreateFile {
                                path: base.join(name),
                            }
                        },
                    });
                }
                Err(e) => return Err(format!("{cmd}: {e}")),
            };
            state.undo_stack.push(op);
            let _tid = state.active;
            refresh_tab_panes(state, _tid);
            // M21-E5：mkdir 成功后光标定位到新目录条目（失败路径已在
            // 上方 Err 返回，光标不动；条目被隐藏过滤时保持原位）。
            if cmd == "mkdir" {
                let tab = state.active_tab_mut();
                match tab.focus {
                    crate::tab::Focus::Left => {
                        if let Some(idx) = tab.entries.iter().position(|i| i.name == name) {
                            tab.cursor = idx;
                            tab.on_parent_row = false;
                        }
                    }
                    crate::tab::Focus::Right => {
                        if let Some(idx) = tab.right.entries.iter().position(|i| i.name == name) {
                            tab.right.cursor = idx;
                            tab.right.on_parent_row = false;
                        }
                    }
                }
            }
            Ok(ExecOutcome::Done { msg: None })
        }
        Some("mk") => {
            // M21-E5：`:mk <名>` 创建并进入新目录（失败不进入、光标不动）。
            let name = parts.next().ok_or_else(|| "mk: 缺少名字".to_owned())?;
            let base = physical_base(state)?;
            let op = match ops::create_dir(state.active, &base, name) {
                Ok(op) => op,
                Err(e) if crate::ops::is_permission_denied(&e) && cfg!(unix) => {
                    return Ok(ExecOutcome::Escalate {
                        op: crate::privilege::PrivOp::CreateDir {
                            path: base.join(name),
                        },
                    });
                }
                Err(e) => return Err(format!("mk: {e}")),
            };
            state.undo_stack.push(op);
            let cfg = state.config.clone();
            let tab_id = state.active;
            // navigate_to 先加载成功才变更状态（M16 语义；失败不改光标）。
            if let Some(tab) = state.tabs.get_mut(tab_id) {
                let target = Location::Physical(base.join(name));
                match tab.focus {
                    crate::tab::Focus::Left => tab
                        .navigate_to(target, cfg)
                        .map_err(|e| format!("mk: {e}"))?,
                    crate::tab::Focus::Right => {
                        tab.right
                            .navigate_to(target, cfg)
                            .map_err(|e| format!("mk: {e}"))?;
                        tab.right.on_parent_row = tab.right.has_parent_row();
                    }
                }
            }
            refresh_tab_panes(state, tab_id);
            let side = state.active_side();
            record_live_visit(state, tab_id, side);
            Ok(ExecOutcome::Done { msg: None })
        }
        Some(cmd @ ("j" | "J")) => {
            // M8-12：跳转选择器内部命令——:j 仅目录（dir 时钟）、:J 仅文件
            // （file 时钟）。数据一次性读入，纯只读。
            let kind = if cmd == "j" {
                JumpKind::Dir
            } else {
                JumpKind::File
            };
            let entries = load_jump_entries(state, kind)?;
            Ok(ExecOutcome::OpenJump { kind, entries })
        }
        Some("tree") => {
            // M13-7：:tree [depth=N] 树视图切换（只读浏览；再执行恢复平铺）。
            if matches!(state.active_tab().location, Location::Archive { .. }) {
                return Err("tree: 归档视图不支持树浏览".to_owned());
            }
            if state.active_tab().in_tree() {
                state
                    .active_tab_mut()
                    .exit_tree()
                    .map_err(|e| format!("退出树视图失败: {e}"))?;
                Ok(ExecOutcome::Done {
                    msg: Some("已退出树视图".to_owned()),
                })
            } else {
                let depth = parts
                    .next()
                    .and_then(|a| a.strip_prefix("depth="))
                    .and_then(|d| d.parse::<u32>().ok())
                    .unwrap_or(8);
                state
                    .active_tab_mut()
                    .enter_tree(depth)
                    .map_err(|e| format!("树视图构建失败: {e}"))?;
                Ok(ExecOutcome::Done {
                    msg: Some(format!("树视图（depth={depth}）——只读浏览，:tree 退出")),
                })
            }
        }
        Some("jobs") => Ok(ExecOutcome::ShowJobs),
        Some("trash") => {
            // M13-10：暂存区菜单 + M37-7：clear/purge 子命令。
            match parts.next() {
                None => {
                    let items = crate::ops::read_trash_index();
                    Ok(ExecOutcome::ShowTrash { items })
                }
                Some("clear") => {
                    // 清空：删除全部 staged 文件 + 索引。
                    let (removed, errs) = crate::ops::trash_clear_all();
                    if errs.is_empty() {
                        Ok(ExecOutcome::Done {
                            msg: Some(format!("trash: 已清空 {removed} 项（不可恢复）")),
                        })
                    } else {
                        Err(format!(
                            "trash: {removed} 项清除，失败 {}: {}",
                            errs.len(),
                            errs.join("; ")
                        ))
                    }
                }
                Some("purge") => {
                    // 按时间清理：--before <天数>（staged 文件 mtime 早于
                    // N 天前的清除）。
                    let days: u64 = match parts.next() {
                        Some(d) if d.starts_with("--before=") => d["--before=".len()..]
                            .parse()
                            .map_err(|_| "trash: --before=<天数> 非法".to_owned())?,
                        _ => return Err("trash: purge 需 --before=<天数>".to_owned()),
                    };
                    let (removed, errs) = crate::ops::trash_purge_before(days);
                    if errs.is_empty() {
                        Ok(ExecOutcome::Done {
                            msg: Some(format!(
                                "trash: 已清理 {removed} 项（{days} 天前，不可恢复）"
                            )),
                        })
                    } else {
                        Err(format!(
                            "trash: {removed} 项清理，失败 {}: {}",
                            errs.len(),
                            errs.join("; ")
                        ))
                    }
                }
                Some(other) => Err(format!(
                    "trash: 未知子命令 {other}（无参=菜单、clear、purge --before=<天数>）"
                )),
            }
        }
        Some("history" | "his") => {
            // M16 NAV-2：目录历史菜单（当前 tab back 栈，live 渲染）。
            Ok(ExecOutcome::ShowHistory)
        }
        Some("histprev" | "histnext") => {
            // M16 NAV-3/M19-2：当前 tab 视图历史后退/前进（无默认键位）。
            let forward = cmd_head == Some("histnext");
            let mut m = None;
            hist_move(state, forward, &mut m)?;
            Ok(ExecOutcome::Done { msg: m })
        }
        Some("cmdmark") => {
            // M30-4：命令书签——`:cmdmark <chars> [命令文本]`。
            // 无命令文本 → 对最近一条会话命令（record_cmd_history 尾部）设
            // keyword；`-` 清除（unbook 保留历史，M23-2 语义）；chars 限
            // 字母数字（与 marks 同口径）≤32 字符。
            let tag = parts
                .next()
                .ok_or_else(|| "cmdmark: 缺少书签名（:cmdmark <chars> [命令文本]）".to_owned())?;
            if tag.chars().count() > 32 {
                return Err("cmdmark: 书签名过长（≤32 字符）".to_owned());
            }
            let clear = tag == "-";
            if !clear && !tag.chars().all(|c| c.is_ascii_alphanumeric()) {
                return Err("cmdmark: 书签名限字母数字".to_owned());
            }
            // 命令文本：显式参数（空白连接）> 最近会话命令。
            let rest = parts.collect::<Vec<&str>>().join(" ");
            let cmd_text = if !rest.is_empty() {
                rest
            } else {
                let hist = state.cmd_history.clone();
                let Some(last) = hist.last() else {
                    return Err("cmdmark: 无可标记的命令（会话历史为空）".to_owned());
                };
                last.clone()
            };
            if cmd_text.trim().is_empty() {
                return Err("cmdmark: 命令文本为空".to_owned());
            }
            let kw_str = if clear { String::new() } else { tag.to_owned() };
            let (db, pending) = frecency_paths_for_state(state);
            crate::frecency::set_keyword_topic_at(&db, &pending, &cmd_text, "cmd", &kw_str)
                .map_err(|e| format!("cmdmark: 写入失败: {e}"))?;
            Ok(ExecOutcome::Done {
                msg: Some(if clear {
                    "已清除命令书签（历史保留）".to_owned()
                } else {
                    format!("已设置命令书签 {kw_str}: {cmd_text}")
                }),
            })
        }
        Some("binary" | "hex") => {
            // UX-FIX-1218：显式进入二进制 hex 浏览（默认 w 不再自动 hex）。
            if state.active_tab_mut().activate_binary_viewer() {
                Ok(ExecOutcome::Done {
                    msg: Some("binary: hex 查看已开启（S2 j/k 滚动，Esc 关闭）".to_owned()),
                })
            } else {
                Err("binary: 当前没有可查看的物理文件".to_owned())
            }
        }
        Some("file") => {
            // UX-FIX-1218：`:file` 对齐 vifm——当前条目文件类型关联程序菜单
            // （系统默认 + 配置规则命中 opener）。`arg` 匹配名称/描述首部
            // 时直接执行；无参打开菜单。Ctrl-G 仍保留文件详情。
            let arg = parts.collect::<Vec<_>>().join(" ");
            let items = current_open_menu(state)?;
            if arg.trim().is_empty() {
                Ok(ExecOutcome::ShowOpenMenu { items })
            } else {
                let entry = items
                    .iter()
                    .find(|e| e.matches_arg(&arg))
                    .cloned()
                    .ok_or_else(|| format!("file: 无匹配的打开方式 `{arg}`"))?;
                let mut msg = None;
                execute_open_menu_choice(state, &mut msg, &entry.name)?;
                Ok(ExecOutcome::Done { msg })
            }
        }
        Some("view") => {
            // M13-9：:view 同 w——预览窗格完整内容视图开关（ARCHIVE-OP 等待）。
            let mut msg = None;
            let on = toggle_view_with_wait(state, &mut msg);
            Ok(ExecOutcome::Done {
                msg: msg.or(Some(if on {
                    "view: 预览已开启（Tab 进入预览）".to_owned()
                } else {
                    "view: 已关闭预览".to_owned()
                })),
            })
        }
        Some("thumbs") => {
            // THUMB-GRID：缩略图网格（当前目录全部图片；解码/编码与
            // 单图预览同源）。
            state.reset_thumb_loads();
            let tab = state.active_tab_mut();
            if tab.thumb_grid.is_some() {
                tab.thumb_grid = None;
                return Ok(ExecOutcome::Done {
                    msg: Some("thumbs: 已退出缩略图网格".to_owned()),
                });
            }
            let current = tab.preview_path();
            let (entries, root) = match tab.focused_location() {
                crate::tab::Location::Physical(p) => (tab.focused_entries(), p.as_path()),
                _ => {
                    return Err("thumbs: 仅支持本地目录".to_owned());
                }
            };
            let paths = crate::thumbs::image_files_in(entries, root);
            if paths.is_empty() {
                return Err("thumbs: 当前目录无图片文件".to_owned());
            }
            let focus = current
                .and_then(|p| paths.iter().position(|x| x == &p))
                .unwrap_or(0);
            tab.view_mode = true;
            tab.preview_focus = false;
            tab.thumb_grid = Some(crate::thumbs::ThumbGrid::new(paths, focus));
            Ok(ExecOutcome::Done {
                msg: Some("thumbs: 缩略图网格已开启（j/k 移动，Enter 打开）".to_owned()),
            })
        }
        Some(cmd @ ("select" | "unselect")) => {
            // M13-2：按 pattern 批量选择/取消（对齐 vifm :select/:unselect）。

            // 无参 = 仅当前光标条目；unselect 无参 = 清空全部。
            let pattern = parts.next();
            let select = cmd == "select";
            let tab = state.active_tab_mut();
            if select {
                let n = tab.select_by_pattern_focused(pattern, true);
                Ok(ExecOutcome::Done {
                    msg: Some(format!("{cmd}: {n} 个条目")),
                })
            } else if pattern.is_none() {
                let n = tab.tagged_count_focused();
                tab.clear_tags_focused();
                Ok(ExecOutcome::Done {
                    msg: Some(format!("unselect: 清除 {n} 个标记")),
                })
            } else {
                let n = tab.select_by_pattern_focused(pattern, false);
                Ok(ExecOutcome::Done {
                    msg: Some(format!("{cmd}: {n} 个条目")),
                })
            }
        }
        Some(other) => Err(format!("未知命令: {other}（完整命令解析在 M5-4 接入）")),
    }
}

/// `n`/`N`：沿当前方向移动到下一个匹配；未设置搜索词时提示（M1-7）。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn run_search(state: &mut AppState, msg: &mut Option<String>, forward: bool) {
    run_search_with_count(state, msg, forward, 1);
}

/// SEARCH-COUNT-N：数字前缀 `Nn`/`NN` 重复跳转对应次数（vim/vifm 习惯）。
pub(crate) fn run_search_with_count(
    state: &mut AppState,
    msg: &mut Option<String>,
    forward: bool,
    count: usize,
) {
    let Some(query) = state.active_tab().search.as_ref().map(|s| s.query.clone()) else {
        *msg = Some("未设置搜索词（先用 / 搜索）".to_owned());
        return;
    };
    let mut ok = true;
    for _ in 0..count.max(1) {
        ok &= state.active_tab_mut().search_move(&query, forward);
    }
    if ok {
        *msg = None;
    } else {
        *msg = Some("无匹配".to_owned());
    }
}

/// M21-F3：搜索 Esc 取消——光标回 origin、清除已提交搜索状态
/// （状态栏与列表高亮随之消失）；run 循环与测试共用。
pub(crate) fn search_cancel(state: &mut AppState, origin: usize) {
    let tab = state.active_tab_mut();
    // M34-3：恢复焦点 pane 光标（左右 pane 的父行状态分别保留）。
    match tab.focus {
        crate::tab::Focus::Right => {
            tab.right.cursor = origin.min(tab.right.entries.len().saturating_sub(1));
        }
        crate::tab::Focus::Left => {
            tab.cursor = origin.min(tab.entries.len().saturating_sub(1));
        }
    }
    tab.search = None;
}

/// 提交搜索词（M1-7）：设置搜索状态并移动到首个匹配（从光标下一位环绕）。
/// FIX-1：实时跳转已把光标停在匹配项上时不重复前跳；空查询清除搜索状态
/// （高亮与计数随之消失）。
pub(crate) fn submit_search(state: &mut AppState, line: &str, msg: &mut Option<String>) {
    let query = line.trim().to_owned();
    if query.is_empty() {
        state.active_tab_mut().search = None;
        *msg = None;
        return;
    }
    let tab = state.active_tab_mut();
    match tab.focus {
        crate::tab::Focus::Left => tab.on_parent_row = false,
        crate::tab::Focus::Right => tab.right.on_parent_row = false,
    }
    let (entries, cursor) = match tab.focus {
        crate::tab::Focus::Right => (&tab.right.entries, &tab.right.cursor),
        crate::tab::Focus::Left => (&tab.entries, &tab.cursor),
    };
    let on_match = entries
        .get(*cursor)
        .is_some_and(|item| crate::tab::match_range(&item.name, &query).is_some());
    if on_match {
        tab.search = Some(SearchState { query });
        *msg = None;
        return;
    }
    let start = *cursor + 1;
    match crate::tab::find_match_in(entries, &query, start, true) {
        Some(idx) => {
            match tab.focus {
                crate::tab::Focus::Right => tab.right.cursor = idx,
                crate::tab::Focus::Left => tab.cursor = idx,
            }
            tab.search = Some(SearchState { query });
            *msg = None;
        }
        None => {
            tab.search = Some(SearchState { query });
            *msg = Some("无匹配".to_owned());
        }
    }
}

/// FIX-1：搜索输入期间的实时跳转（incsearch）——从进入搜索前的光标位置
/// `origin` 出发跳到第一个匹配项；输入为空或无匹配时回到 `origin`。
pub(crate) fn live_search_jump(
    state: &mut AppState,
    origin: usize,
    input: &str,
    msg: &mut Option<String>,
) {
    let query = input.trim();
    let tab = state.active_tab_mut();
    // FEAT-2：搜索交互离开 `..` 行（左右 pane 各自独立）。
    match tab.focus {
        crate::tab::Focus::Left => tab.on_parent_row = false,
        crate::tab::Focus::Right => tab.right.on_parent_row = false,
    }
    let entries = match tab.focus {
        crate::tab::Focus::Right => &tab.right.entries,
        crate::tab::Focus::Left => &tab.entries,
    };
    if query.is_empty() {
        let clamped = origin.min(entries.len().saturating_sub(1));
        match tab.focus {
            crate::tab::Focus::Right => tab.right.cursor = clamped,
            crate::tab::Focus::Left => tab.cursor = clamped,
        }
        *msg = None;
        return;
    }
    // FIX-INCSEARCH-FIRST-1：从 origin（含当前条目）起环绕，避免光标已在首匹配时
    // 跳过它落到第 2 项（vifm 习惯，状态栏计数与 CurSearch 一致为 1/N）。
    match crate::tab::find_match_in(entries, query, origin, true) {
        Some(idx) => {
            match tab.focus {
                crate::tab::Focus::Right => tab.right.cursor = idx,
                crate::tab::Focus::Left => tab.cursor = idx,
            }
            *msg = None;
        }
        None => {
            match tab.focus {
                crate::tab::Focus::Right => tab.right.cursor = origin,
                crate::tab::Focus::Left => tab.cursor = origin,
            }
            *msg = Some("无匹配".to_owned());
        }
    }
}

/// UX-FIX-1218：当前条目的 `:file` 打开方式菜单（系统默认 + 命中规则 opener）。
pub(crate) fn current_open_menu(
    state: &AppState,
) -> Result<Vec<crate::opener::OpenMenuEntry>, String> {
    let tab = state.active_tab();
    let item = tab
        .focused_entries()
        .get(tab.focused_cursor())
        .ok_or_else(|| "file: 无选中条目".to_owned())?;
    if item.is_dir {
        return Err("file: 目录请直接 Enter 进入".to_owned());
    }
    let match_path = match tab.focused_location() {
        Location::Physical(base) => base.join(&item.name),
        Location::Archive { inner, .. } => {
            let inner_s = crate::archive::normalize_inner(inner.to_string_lossy().as_ref());
            if inner_s.is_empty() {
                PathBuf::from(&item.name)
            } else {
                PathBuf::from(format!("{inner_s}/{}", item.name))
            }
        }
        Location::Remote { path, .. } => {
            if path == std::path::Path::new("/") {
                PathBuf::from(format!("/{}", item.name))
            } else {
                path.join(&item.name)
            }
        }
    };
    Ok(crate::opener::resolve_open_menu(
        &state.config.open,
        &state.config.opener,
        &match_path,
    ))
}

/// UX-FIX-1218：记录打开成功并触发 open_post 钩子（与 open_selected 同源）。
fn record_open_post(state: &mut AppState, path: &std::path::Path) {
    let tab_id = state.active;
    record_file_open(state, tab_id, path);
    let cfg = state.config.clone();
    let payload = format!(
        "{{\"path\":\"{}\"}}",
        crate::hooks::json_escape(&path.to_string_lossy())
    );
    crate::hooks::fire_post(&cfg, crate::hooks::HookEvent::OpenPost, &payload);
}

/// UX-FIX-1218：执行一个选定打开动作（`:file` 菜单 / 参数直执行共用）。
/// block 命令交 run 循环挂起；文本类规则遵守 `terminal_in_new_window`。
fn apply_open_action(
    state: &mut AppState,
    msg: &mut Option<String>,
    path: &std::path::Path,
    action: crate::opener::OpenAction,
    text_like: bool,
    run_dir: &std::path::Path,
) {
    match crate::opener::run_open_action(&action, path) {
        Ok(Some(cmd)) => {
            record_open_post(state, path);
            if text_like && state.config.ui.terminal_in_new_window {
                match run_external_target_with_dir(&state.config.ui, &cmd, run_dir) {
                    ExternalRun::Multiplexer(m) => {
                        if !m.is_empty() {
                            *msg = Some(m);
                        } else {
                            *msg = None;
                        }
                    }
                    ExternalRun::CurrentPane(cmd) => {
                        state.pending_external = Some(cmd);
                        *msg = None;
                    }
                }
            } else {
                state.pending_external = Some(cmd);
                *msg = None;
            }
        }
        Ok(None) => {
            record_open_post(state, path);
            *msg = None;
        }
        Err(e) => {
            let cfg = state.config.clone();
            let payload = format!(
                "{{\"error\":\"{}\"}}",
                crate::hooks::json_escape(&e.to_string())
            );
            crate::hooks::fire_post(&cfg, crate::hooks::HookEvent::OpenFailed, &payload);
            *msg = Some(format!("打开失败: {e}"));
        }
    }
}

/// UX-FIX-1218：执行 `:file` 菜单中名称对应的打开方式。归档成员解压为
/// 只读临时副本后走同一 opener；远端沿用临时副本 + 自动上传 watcher。
pub(crate) fn execute_open_menu_choice(
    state: &mut AppState,
    msg: &mut Option<String>,
    name: &str,
) -> Result<(), String> {
    let (item, loc, run_dir) = {
        let tab = state.active_tab();
        let item = tab
            .focused_entries()
            .get(tab.focused_cursor())
            .cloned()
            .ok_or_else(|| "file: 无选中条目".to_owned())?;
        if item.is_dir {
            return Err("file: 目录请直接 Enter 进入".to_owned());
        }
        (
            item,
            tab.focused_location().clone(),
            tab.focus_base().to_path_buf(),
        )
    };
    match loc {
        Location::Physical(base) => {
            let path = base.join(&item.name);
            let action = crate::opener::action_by_name(name, &state.config.opener, &path)
                .ok_or_else(|| format!("file: 未知打开方式 `{name}`"))?;
            let text_like = crate::opener::is_text_like(&path);
            apply_open_action(state, msg, &path, action, text_like, &run_dir);
        }
        Location::Archive { host, inner } => {
            if crate::archive::index_pending(&host) {
                return Err("file: 归档索引尚未完成，请稍后重试".to_owned());
            }
            let inner_s = crate::archive::normalize_inner(inner.to_string_lossy().as_ref());
            let full_inner = if inner_s.is_empty() {
                item.name.clone()
            } else {
                format!("{inner_s}/{}", item.name)
            };
            let tmp = extract_member_to_temp(state, &host, &full_inner)?;
            let action = crate::opener::action_by_name(name, &state.config.opener, &tmp)
                .ok_or_else(|| format!("file: 未知打开方式 `{name}`"))?;
            let text_like = crate::opener::is_text_like(&tmp);
            let archive_run_dir = host
                .parent()
                .filter(|p| p.is_dir())
                .map(std::path::Path::to_path_buf)
                .unwrap_or_else(|| run_dir.clone());
            apply_open_action(state, msg, &tmp, action, text_like, &archive_run_dir);
        }
        Location::Remote { remote, path } => {
            let full = if path == std::path::Path::new("/") {
                PathBuf::from(format!("/{}", item.name))
            } else {
                path.join(&item.name)
            };
            if name == "open" {
                match remote_open_file(state, &remote, &full) {
                    Ok(m) => *msg = m,
                    Err(e) => *msg = Some(e),
                }
            } else {
                let tmp = remote_download_copy(state, &remote, &full)?;
                spawn_upload_watcher(state, &remote, &tmp, &full);
                let action = crate::opener::action_by_name(name, &state.config.opener, &tmp)
                    .ok_or_else(|| format!("file: 未知打开方式 `{name}`"))?;
                let text_like = crate::opener::is_text_like(&tmp);
                apply_open_action(state, msg, &tmp, action, text_like, &run_dir);
            }
        }
    }
    Ok(())
}

/// IMGUX / open_selected 共用：打开物理文件（可执行特例、opener 分层、记录与钩子）。
fn open_physical_file(
    state: &mut AppState,
    msg: &mut Option<String>,
    path: std::path::PathBuf,
    is_exec: bool,
) {
    // M45-3b（裁决）：可执行文件 Enter 不走系统 opener、也不直接执行，
    // 仅在状态栏提示（AGENTS §5.5 例外）。用户显式用 `[open]` 规则绑定
    // 到 `run` 动作（OpenerDef）时仍按其绑定执行——这是唯一的绕过口。
    let has_run_binding =
        crate::opener::resolve_open_actions(&state.config.open, &state.config.opener, &path)
            .iter()
            .any(|a| matches!(a, crate::opener::OpenAction::Run { .. }));
    // M48-2：`.sh`/`.txt`/`.md5` 等文本类先按文本识别，即使带执行位也不
    // 落入「可执行文件仅提示」特例（默认特例本身保留）。
    let text_like = crate::opener::is_text_like(&path);
    if is_exec && !has_run_binding && !text_like {
        *msg = Some("可执行文件，请在终端执行".to_owned());
        return;
    }
    // AUDIT-7：opener 规则整层接线——规则命中按 `use` 名单执行
    // （block=true 交 run 循环挂起），未命中/系统项回退系统 opener。
    match crate::opener::open_with_layers(&state.config.open, &state.config.opener, &path) {
        Ok(Some(cmd)) => {
            // M105-6：命中 opener 规则（含默认 `edit_text = vim %s`）同样是
            // 「调用被接受的成功打开」——按 M98 口径在派发前记录，避免
            // `l` 打开后 `o` 与重启后 `o` 都检索不到该文件。
            let tab_id = state.active;
            record_file_open(state, tab_id, &path);
            let cfg = state.config.clone();
            let payload = format!(
                "{{\"path\":\"{}\"}}",
                crate::hooks::json_escape(&path.to_string_lossy())
            );
            crate::hooks::fire_post(&cfg, crate::hooks::HookEvent::OpenPost, &payload);
            // M48-2：文本编辑类 block 规则优先在新终端窗口执行，避免 vim
            // 覆盖 rvifm 界面；无复用器/关闭时回退挂起 TUI 的旧行为。
            if text_like && state.config.ui.terminal_in_new_window {
                let run_dir = state.active_tab().focus_base().to_path_buf();
                match run_external_target_with_dir(&state.config.ui, &cmd, &run_dir) {
                    ExternalRun::Multiplexer(m) => {
                        if !m.is_empty() {
                            *msg = Some(m);
                        }
                    }
                    ExternalRun::CurrentPane(cmd) => {
                        state.pending_external = Some(cmd);
                        *msg = None;
                    }
                }
            } else {
                state.pending_external = Some(cmd);
                *msg = None;
            }
        }
        Ok(None) => {
            // M21-E8：打开成功记录文件访问（o/:J 可见）。
            let tab_id = state.active;
            record_file_open(state, tab_id, &path);
            let cfg = state.config.clone();
            let payload = format!(
                "{{\"path\":\"{}\"}}",
                crate::hooks::json_escape(&path.to_string_lossy())
            );
            crate::hooks::fire_post(&cfg, crate::hooks::HookEvent::OpenPost, &payload);
            *msg = None;
        }
        Err(e) => {
            let cfg = state.config.clone();
            let payload = format!(
                "{{\"error\":\"{}\"}}",
                crate::hooks::json_escape(&e.to_string())
            );
            crate::hooks::fire_post(&cfg, crate::hooks::HookEvent::OpenFailed, &payload);
            *msg = Some(format!("打开失败: {e}"));
        }
    }
}

/// IMGUX：S2 图片/PDF 预览的 `O` —— 用既有 `[open]`/`[opener]` 分层与系统 opener
/// 打开当前预览文件（记录 file open 与 hooks）。
pub(crate) fn open_viewer_target(state: &mut AppState, msg: &mut Option<String>) {
    let path = {
        let tab = state.active_tab();
        tab.viewer
            .as_ref()
            .and_then(|v| v.path.clone())
            .or_else(|| tab.preview_target())
    };
    let Some(path) = path else {
        *msg = Some("没有可打开的文件".to_owned());
        return;
    };
    if !matches!(
        crate::preview::preview_kind(&path),
        crate::preview::PreviewKind::Image | crate::preview::PreviewKind::Pdf
    ) {
        return;
    }
    if !path.is_file() {
        *msg = Some(format!("文件不存在: {}", path.display()));
        return;
    }
    let cfg = state.config.clone();
    let payload = format!(
        "{{\"path\":\"{}\"}}",
        crate::hooks::json_escape(&path.to_string_lossy())
    );
    if !crate::hooks::fire_pre(&cfg, crate::hooks::HookEvent::OpenPre, &payload) {
        *msg = Some("open_pre 钩子取消打开".to_owned());
        return;
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let is_exec = crate::tab::is_exec_name(&name);
    open_physical_file(state, msg, path, is_exec);
}

/// `l`/Enter 与鼠标再击共用的打开逻辑（FEAT-1）：目录/归档 → enter_selected
/// 导航（FIX-3：归档文件优先于 opener）；普通文件 → 系统 opener（M11-7）。
pub(crate) fn open_selected(state: &mut AppState, msg: &mut Option<String>) {
    // M98-3：open_pre 钩子（可取消）。
    if let Some(path) = state
        .active_tab()
        .focused_entries()
        .get(state.active_tab().focused_cursor())
        .map(|e| e.name.clone())
    {
        let cfg = state.config.clone();
        let payload = format!("{{\"path\":\"{}\"}}", crate::hooks::json_escape(&path));
        if !crate::hooks::fire_pre(&cfg, crate::hooks::HookEvent::OpenPre, &payload) {
            *msg = Some("open_pre 钩子取消打开".to_owned());
            return;
        }
    }
    // FEAT-2/M48-3：焦点在 `..` 行 → 等价 `h`（返回上级；归档根回物理目录）。
    if state.active_tab().focused_on_parent_row() {
        let cfg = state.config.clone();
        if let Err(e) = state.active_tab_mut().focused_return_parent(cfg) {
            *msg = Some(format!("返回失败: {e}"));
            return;
        }
        // M21-F9：l/Enter 经 `..` 行返回上级也是一次目录进入，实时记录。
        let tab_id = state.active;
        let side = state.active_side();
        record_live_visit(state, tab_id, side);
        return;
    }
    let cfg = state.config.clone();
    let tab = state.active_tab();
    // M48-3：左右栏共用本打开链路，所有读取/写入均按焦点栏投影。
    let is_file = tab
        .focused_entries()
        .get(tab.focused_cursor())
        .map(|item| !item.is_dir)
        .unwrap_or(false);
    let is_physical = matches!(tab.focused_location(), crate::tab::Location::Physical(_));
    // M53-3：归档虚拟目录内文件 → 解临时只读副本交系统 opener（用户确认）。
    if is_file && let crate::tab::Location::Archive { host, inner } = tab.focused_location().clone()
    {
        let name = tab
            .focused_entries()
            .get(tab.focused_cursor())
            .map(|i| i.name.clone())
            .unwrap_or_default();
        let full_inner = if inner.as_os_str().is_empty() {
            name.clone()
        } else {
            format!("{}/{}", inner.to_string_lossy().replace('\\', "/"), name)
        };
        // ARCHIVE-OP：索引未完成 → 记录读取意图，完成后由 poll_active 自动执行。
        if crate::archive::index_pending(&host) {
            state.pending_archive = Some(crate::state::PendingArchiveAction::OpenMember {
                host,
                inner: full_inner,
                name,
            });
            *msg = Some("正在准备索引，完成后自动执行".to_owned());
            return;
        }
        match extract_member_to_temp(state, &host, &full_inner) {
            Ok(tmp) => {
                // M59-4：与物理文件共用 opener 分层（[opener]/[open] 规则），
                // 不再硬编码 system_open；block=true 规则交 run 循环挂起执行。
                // M84：文本成员与物理文件同一路径——优先新终端窗口打开，
                // 并记录一次真实打开。
                let text_like = crate::opener::is_text_like(&tmp);
                match crate::opener::open_with_layers(
                    &state.config.open,
                    &state.config.opener,
                    &tmp,
                ) {
                    Ok(None) => {
                        let tab_id = state.active;
                        record_file_open(state, tab_id, &tmp);
                        *msg = Some(format!("已用配置的 opener 打开只读副本: {}", tmp.display()));
                    }
                    Ok(Some(cmd)) => {
                        if text_like && state.config.ui.terminal_in_new_window {
                            let run_dir = host
                                .parent()
                                .filter(|p| p.is_dir())
                                .map(std::path::Path::to_path_buf)
                                .unwrap_or_else(|| safe_external_dir(std::path::Path::new(".")));
                            match run_external_target_with_dir(&state.config.ui, &cmd, &run_dir) {
                                ExternalRun::Multiplexer(m) => {
                                    let tab_id = state.active;
                                    record_file_open(state, tab_id, &tmp);
                                    if !m.is_empty() {
                                        *msg = Some(m);
                                    }
                                    return;
                                }
                                ExternalRun::CurrentPane(cmd) => {
                                    state.pending_external = Some(cmd);
                                    *msg = None;
                                }
                            }
                        } else {
                            state.pending_external = Some(cmd);
                            *msg = None;
                        }
                    }
                    Err(e) => *msg = Some(format!("打开归档成员失败: {e}")),
                }
            }
            Err(e) => *msg = Some(e),
        }
        return;
    }
    if is_file && is_physical {
        let name = tab.focused_entries()[tab.focused_cursor()].name.clone();
        // FILE-OPEN：归档 VFS 仅对显式归档格式生效；Office/ODF/其它文件走系统 opener。
        if crate::archive::is_vfs_archive(&name) {
            // M120-4：进入归档虚拟目录时记录物理 host 路径（不记录虚拟内路径），
            // 供 o/:j/:J 检索。
            let host = tab.focus_base().join(&name);
            if let Err(e) = state.active_tab_mut().focused_enter_selected(cfg) {
                *msg = Some(format!("进入失败: {e}"));
            } else {
                // UX-FIX-1220-7：进入归档清掉上一条旧状态文案，避免它挡住
                // 索引进度/完成预算文案与完成刷新后的重绘。
                *msg = None;
                record_file_open(state, state.active, &host);
                if name.to_ascii_lowercase().ends_with(".rar")
                    && crate::archive::is_solid_rar(&host)
                {
                    *msg = Some("solid 归档，提取可能较慢".to_owned());
                }
            }
            return;
        }
        let path = tab.focus_base().join(&name);
        let is_exec = tab.focused_entries()[tab.focused_cursor()].is_exec;
        open_physical_file(state, msg, path, is_exec);
        return;
    }
    if let Err(e) = state.active_tab_mut().focused_enter_selected(cfg) {
        *msg = Some(format!("进入失败: {e}"));
        return;
    }
    // M21-F9：进入成功（物理目录实时记录；归档位置 record 内部跳过）。
    let tab_id = state.active;
    let side = state.active_side();
    record_live_visit(state, tab_id, side);
}

/// ARCHIVE-OP：索引完成后执行暂存的读取操作（由 poll_active 调用）。
pub(crate) fn resume_pending_archive(state: &mut AppState, msg: &mut Option<String>) {
    let Some(action) = state.pending_archive.take() else {
        return;
    };
    match action {
        crate::state::PendingArchiveAction::OpenMember { .. } => {
            open_selected(state, msg);
        }
        crate::state::PendingArchiveAction::Preview => {
            let on = state.active_tab_mut().toggle_view();
            *msg = Some(if on {
                "索引完成，已打开预览".to_owned()
            } else {
                "已关闭预览".to_owned()
            });
        }
        crate::state::PendingArchiveAction::Paste => {
            paste_yanked(state, false, msg);
        }
    }
}

/// ARCHIVE-OP：w/:view 在归档索引未完成时等待，不立即切换。
pub(crate) fn toggle_view_with_wait(state: &mut AppState, msg: &mut Option<String>) -> bool {
    // ARCHIVE-OP：w/:view 在归档索引未完成时等待，不立即切换。
    // ARCHIVE-PREVIEW-2：归档 VFS 内恢复成员预览（提取单个成员到临时只读副本，
    // 不是嵌套预览）；成员本身是归档时由预览提取守卫跳过。
    if let crate::tab::Location::Archive { host, .. } = state.active_tab().focused_location()
        && crate::archive::index_pending(host)
    {
        state.pending_archive = Some(crate::state::PendingArchiveAction::Preview);
        *msg = Some("正在准备索引，完成后自动执行".to_owned());
        return state.active_tab().view_mode;
    }
    state.active_tab_mut().toggle_view()
}

/// FIX-2：`p`（PutCopy）/`P`（PutMove）——消费 yank 缓冲区到当前（焦点）
/// 目录。复制还是移动由缓冲区类型与键位决定（SPEC §4.8）：yy 缓冲 + `p`
/// = 复制、+ `P` = 移动；cut 缓冲恒为移动。每项独立入撤销栈（`u` 可逆）；
/// 失败逐项报告，不 panic、不留半成品（单项目标已存在等错误即停）。
/// M32-2：传输中断现场文件路径（`.part`）——临时目录下按会话+目标
/// 路径哈希命名（连接重试时同路径命中）。会话级续传现场，进程退出
/// 不清理（供诊断与重试）。
pub(crate) fn resume_part_path(remote: &str, dest: &Path) -> PathBuf {
    use std::fmt::Write as _;
    let key = format!("{remote}:{}", dest.display().to_string().replace('\\', "/"));
    let mut h: u64 = 0xcbf29ce484222325;
    for b in key.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    let leaf = dest
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_owned());
    let mut name = String::new();
    let _ = write!(name, "rvifm-xfer-{h:016x}-{leaf}.part");
    std::env::temp_dir().join(name)
}

/// M32-2/M32-1：重连当前远端会话（downcast SftpBackend → params/password
/// 副本重建 → 替换会话表）；mock 或无会话返回可读 Err（会话放回）。
pub(crate) fn remote_reconnect_session(state: &mut AppState, name: &str) -> Result<(), String> {
    let any = state.remote_sessions.remove(name);
    let Some(b) = any else {
        return Err("remote: 会话已断开".to_owned());
    };
    match b
        .as_any()
        .and_then(|a| a.downcast_ref::<crate::remote::sftp::SftpBackend>())
    {
        Some(sb) => match sb.reconnect_from_params() {
            Ok(nb) => {
                state
                    .remote_sessions
                    .insert(name.to_owned(), std::sync::Arc::new(nb));
                Ok(())
            }
            Err(e) => {
                state.remote_sessions.insert(name.to_owned(), b);
                Err(format!("remote: 重连失败: {e}"))
            }
        },
        None => {
            state.remote_sessions.insert(name.to_owned(), b);
            Err("remote: 该会话类型不支持自动重连".to_owned())
        }
    }
}

pub(crate) fn paste_yanked(state: &mut AppState, force_move: bool, msg: &mut Option<String>) {
    let Some(buffer) = state.yank.clone() else {
        *msg = Some("缓冲区为空（先 yy 复制）".to_owned());
        return;
    };
    // M20-1/M20-3：远端/跨 VFS 粘贴路由。
    if matches!(state.active_tab().location, Location::Remote { .. }) {
        paste_yanked_remote(state, &buffer, force_move, msg);
        return;
    }
    if let crate::state::YankSource::Remote(ref src_remote) = buffer.source {
        paste_remote_to_local(state, src_remote, &buffer, force_move, msg);
        return;
    }
    // M45-7b：归档虚拟目录内 yy → p/P 粘贴 = 按成员解压到焦点 pane 物理目录。
    // 不写归档内；u 可逆（逐成员 Create）。
    if let crate::state::YankSource::Archive { ref host } = buffer.source {
        if crate::archive::index_pending(host) {
            state.pending_archive = Some(crate::state::PendingArchiveAction::Paste);
            *msg = Some("正在准备索引，完成后自动执行".to_owned());
            return;
        }
        let base = match physical_base(state) {
            Ok(b) => b,
            Err(e) => {
                *msg = Some(e);
                return;
            }
        };
        if !base.is_dir() {
            *msg = Some(format!("粘贴目标目录不存在: {}", base.display()));
            return;
        }
        let roots: Vec<String> = buffer
            .paths
            .iter()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .collect();
        let tab_id = state.active;
        // M48-6：yy 的路径含选中项所在 inner 前缀，剥离它使 `a/c.json` 只落
        // `c.json`；目录成员在内部递归时保留相对结构（不再二次拼接前缀）。
        // 多选时取所有成员 inner 前缀的最长公共前缀（否则不同前缀的条目会
        // 被错误剥离，如 src/main.rs + readme.md → 公共前缀为空）。
        let strip = common_inner_prefix(&roots);
        match extract_members_with_strip(state, host, &roots, &base, &strip) {
            Ok(applied) => {
                // LIST-CURSOR-1：粘贴后光标定位到被粘贴的第一个条目。
                let first_name = roots.first().map(|r| {
                    let strip_prefix = strip.trim_matches('/');
                    let rel = if strip_prefix.is_empty() {
                        r.clone()
                    } else {
                        r.strip_prefix(strip_prefix)
                            .map(|s| s.trim_start_matches('/').to_owned())
                            .unwrap_or_else(|| {
                                r.rsplit('/').next().unwrap_or(r.as_str()).to_owned()
                            })
                    };
                    rel.split('/').next().unwrap_or(&rel).to_string()
                });
                if let Some(name) = first_name
                    && let Some(tab) = state.tabs.get_mut(tab_id)
                {
                    if tab.focus == crate::tab::Focus::Right {
                        tab.right.pending_focus_name = Some(name);
                    } else {
                        tab.pending_focus_name = Some(name);
                    }
                }
                // M46-5：粘贴解压后立即刷新目标 pane 列表。
                crate::app::jobs::refresh_tab_panes(state, tab_id);
                *msg = Some(format!(
                    "已从归档解压 {applied} 个成员到 {}",
                    base.display()
                ))
            }
            Err(failures) => {
                *msg = Some(format!(
                    "解压失败 {}: {}",
                    failures.len(),
                    failures.join("; ")
                ))
            }
        }
        return;
    }
    let base = match physical_base(state) {
        Ok(base) => base,
        Err(e) => {
            *msg = Some(e);
            return;
        }
    };
    let do_move = buffer.cut || force_move;
    let verb = if do_move { "Moved" } else { "Copied" };
    // M36-5：冲突策略（Ask 缺省保持现行为——同名失败可读提示；
    // Skip/RenameAuto/KeepNewer/Overwrite 在条目级消解）。
    let policy = crate::state::ConflictPolicy::parse(&state.config.transfer.conflict_policy)
        .unwrap_or_default();
    // M48-5：Ask 策略下先预扫所有冲突目标，改为阻塞式确认弹窗——取消后
    // 不复制任何条目，状态与操作前一致（原仅状态栏提示后直接放弃）。
    if policy == crate::state::ConflictPolicy::Ask {
        let conflicts: Vec<PathBuf> = buffer
            .paths
            .iter()
            .filter_map(|p| {
                let name = p
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let dest = base.join(&name);
                dest.exists().then_some(dest)
            })
            .collect();
        if !conflicts.is_empty() {
            let n = conflicts.len();
            state.pending_paste_conflicts = conflicts;
            state.pending_paste_move = do_move;
            // M86-8：同路径粘贴（源父目录 == 目标目录）时选项更少。
            state.pending_paste_same_dir = buffer
                .paths
                .first()
                .and_then(|p| p.parent())
                .is_some_and(|parent| parent == base);
            *msg = Some(crate::i18n::overwrite_prompt(n));
            return;
        }
    }
    let mut done = 0usize;
    let mut first_err: Option<String> = None;
    let mut first_pasted_name: Option<String> = None;
    for path in &buffer.paths {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut dest = base.join(&name);
        // 冲突消解（目标已存在时）。
        if dest.exists() {
            let src_mtime = std::fs::symlink_metadata(path)
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs());
            let dst_mtime = std::fs::metadata(&dest)
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs());
            match crate::state::resolve_conflict(policy, src_mtime, true, dst_mtime) {
                crate::state::ConflictDecision::Proceed => {} // Overwrite/KeepNewer(源新)
                crate::state::ConflictDecision::Skip => {
                    continue;
                }
                crate::state::ConflictDecision::UseName(_) => {
                    match ops::auto_rename(&name, &|n| !base.join(n).exists()) {
                        Ok(new_name) => dest = base.join(&new_name),
                        Err(e) => {
                            first_err = Some(e.to_string());
                            break;
                        }
                    }
                }
            }
            if policy == crate::state::ConflictPolicy::Ask {
                // Ask 缺省 = 同名失败（覆盖确认交互随 M39-6 扩展）。
                first_err = Some(format!(
                    "目标已存在（conflict_policy = ask 可改 overwrite/skip/rename/newer）: {}",
                    dest.display()
                ));
                break;
            }
        }
        // 复制/移动到消解后的目标（RenameAuto 已改名；Overwrite 覆盖现有）。
        let result = if do_move {
            crate::ops::move_to_resolved(state.active, path, &dest)
        } else {
            crate::ops::copy_to_resolved(state.active, path, &dest)
        };
        match result {
            Ok(op) => {
                state.undo_stack.push(op);
                if first_pasted_name.is_none() {
                    first_pasted_name = dest
                        .file_name()
                        .and_then(|s| s.to_str())
                        .map(|s| s.to_string());
                }
                done += 1;
            }
            Err(e) => {
                first_err = Some(e.to_string());
                break;
            }
        }
    }
    // LIST-CURSOR-1：粘贴后光标定位到被粘贴的第一个条目。
    if let Some(name) = first_pasted_name
        && let Some(tab) = state.tabs.get_mut(state.active)
    {
        if tab.focus == crate::tab::Focus::Right {
            tab.right.pending_focus_name = Some(name);
        } else {
            tab.pending_focus_name = Some(name);
        }
    }
    refresh_tab_panes(state, state.active);
    match (done, first_err) {
        (_, Some(e)) if done < buffer.paths.len() => {
            *msg = Some(format!("{verb} {done}/{} 项: {e}", buffer.paths.len()))
        }
        _ => *msg = Some(format!("{verb} {done} item(s) to {}", base.display())),
    }
}

/// M48-5：确认粘贴冲突——以临时 overwrite 策略重跑一次粘贴；确认后清空请求。
/// M86-8 起 UI 走 `apply_paste_conflict_choice`，此函数仅保留给测试/兼容。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn confirm_paste_conflicts(state: &mut AppState, msg: &mut Option<String>) {
    if state.pending_paste_conflicts.is_empty() {
        return;
    }
    state.pending_paste_conflicts.clear();
    let move_mode = state.pending_paste_move;
    let saved = state.config.transfer.conflict_policy.clone();
    state.config.transfer.conflict_policy = "overwrite".to_owned();
    paste_yanked(state, move_mode, msg);
    state.config.transfer.conflict_policy = saved;
}

/// M86-8：按用户在冲突对话框中的选择执行粘贴。
/// M118-18：粘贴冲突选项的 vifm 风格热键（显示与直接选择共用）。
pub(crate) fn paste_conflict_hotkey(choice: &str) -> Option<char> {
    match choice {
        "rename" => Some('r'),
        "numbered rename" => Some('n'),
        "skip" => Some('s'),
        "skip all" => Some('S'),
        "append the tail" => Some('a'),
        "overwrite" => Some('o'),
        "overwrite all" => Some('O'),
        _ => None,
    }
}

/// M118-19：删除外部命令历史记录——同步内存补全源、frecency `cmd` topic
/// 与 shell 历史文件（bash/zsh）；保留单条 undo（`u` 恢复）。
pub(crate) fn delete_external_history(
    state: &mut crate::app::AppState,
    msg: &mut Option<String>,
    commands: &[String],
) {
    if commands.is_empty() {
        return;
    }
    let bare: Vec<String> = commands
        .iter()
        .map(|c| c.trim_start_matches('!').to_owned())
        .collect();
    for cmd in &bare {
        state
            .history_commands
            .retain(|l| l.trim_start() != cmd.as_str());
        state.cmd_history.retain(|l| l != cmd);
        let _ = crate::frecency::remove_entry("cmd", cmd);
    }
    let removed_file = crate::shell_history::remove_commands(&bare);
    state.last_removed_external = bare.first().cloned();
    *msg = Some(format!(
        "已删除 {} 条外部命令记录（shell 历史 {} 行，u 恢复）",
        bare.len(),
        removed_file
    ));
}

pub(crate) fn apply_paste_conflict_choice(
    state: &mut AppState,
    msg: &mut Option<String>,
    choice: &str,
) {
    if state.pending_paste_conflicts.is_empty() {
        return;
    }
    let conflicts = std::mem::take(&mut state.pending_paste_conflicts);
    let move_mode = state.pending_paste_move;
    let saved = state.config.transfer.conflict_policy.clone();
    match choice {
        // PASTE-RENAME-1：r = 交互式手动命名（由 begin_paste_conflict_rename 接管，
        // 不会走到本函数）；n = 自动数字序号重命名（保留原行为）。
        "rename" | "numbered rename" => state.config.transfer.conflict_policy = "rename".to_owned(),
        "skip" | "skip all" => state.config.transfer.conflict_policy = "skip".to_owned(),
        "overwrite" | "overwrite all" => {
            state.config.transfer.conflict_policy = "overwrite".to_owned()
        }
        "append the tail" => {
            // 把同名源文件内容追加到已存在目标尾部，再按 skip 策略复制其余项。
            let sources = state
                .yank
                .as_ref()
                .map(|b| b.paths.clone())
                .unwrap_or_default();
            for dest in &conflicts {
                let Some(name) = dest.file_name() else {
                    continue;
                };
                let Some(src) = sources.iter().find(|p| p.file_name() == Some(name)) else {
                    continue;
                };
                let data = std::fs::read(src).unwrap_or_default();
                if let Ok(mut file) = std::fs::OpenOptions::new().append(true).open(dest) {
                    use std::io::Write;
                    let _ = file.write_all(&data);
                }
            }
            state.config.transfer.conflict_policy = "skip".to_owned();
            *msg = Some(format!("已向 {} 个同名目标追加源内容", conflicts.len()));
        }
        _ => {}
    }
    paste_yanked(state, move_mode, msg);
    state.config.transfer.conflict_policy = saved;
    state.pending_paste_same_dir = false;
}

/// PASTE-RENAME-1：把冲突目标与 yank 源按文件名配对，供交互式手动重命名逐条消费。
fn conflict_source_pairs(state: &AppState) -> Vec<(std::path::PathBuf, std::path::PathBuf)> {
    let sources = state
        .yank
        .as_ref()
        .map(|b| b.paths.clone())
        .unwrap_or_default();
    state
        .pending_paste_conflicts
        .iter()
        .filter_map(|dest| {
            let name = dest.file_name()?;
            let src = sources
                .iter()
                .find(|p| p.file_name() == Some(name))?
                .clone();
            Some((src, dest.clone()))
        })
        .collect()
}

/// PASTE-RENAME-1：开始 vifm 风格交互式手动重命名（冲突对话框 r）。
pub(crate) fn begin_paste_conflict_rename(
    state: &mut AppState,
    msg: &mut Option<String>,
) -> Option<crate::app::InputMode> {
    let mut pairs = conflict_source_pairs(state).into_iter();
    let (src, dest) = pairs.next()?;
    let name = dest.file_name()?.to_string_lossy().into_owned();
    state.pending_paste_rename = Some(crate::app::PasteRenameContext {
        src,
        dest,
        move_mode: state.pending_paste_move,
        remaining: pairs.collect(),
    });
    *msg = Some("粘贴冲突：输入新名称（Enter 应用 / Esc 取消）".to_owned());
    Some(crate::app::InputMode::PasteConflictRename {
        pos: name.chars().count(),
        input: name,
    })
}

/// PASTE-RENAME-1：用人工命名结果执行本次冲突粘贴；若还有冲突则返回下一次命名模式。
pub(crate) fn apply_paste_rename_input(
    state: &mut AppState,
    msg: &mut Option<String>,
    input: &str,
) -> Option<crate::app::InputMode> {
    let ctx = state.pending_paste_rename.take()?;
    let retry = |state: &mut AppState,
                 ctx: crate::app::PasteRenameContext,
                 input: &str|
     -> crate::app::InputMode {
        state.pending_paste_rename = Some(ctx);
        crate::app::InputMode::PasteConflictRename {
            input: input.to_owned(),
            pos: input.chars().count(),
        }
    };
    let name = input.trim();
    if name.is_empty() || name == "." || name == ".." || name.contains('/') || name.contains('\\') {
        *msg = Some("新名称非法（不能为空、含路径分隔符或 . / ..）".to_owned());
        return Some(retry(state, ctx, input));
    }
    let Some(parent) = ctx.dest.parent() else {
        *msg = Some("无法确定粘贴目标目录".to_owned());
        return Some(retry(state, ctx, input));
    };
    let target = parent.join(name);
    if target.exists() {
        *msg = Some("目标名称已存在，请另取新名".to_owned());
        return Some(retry(state, ctx, input));
    }
    let result = if ctx.move_mode {
        crate::ops::move_to_resolved(state.active, &ctx.src, &target)
    } else {
        crate::ops::copy_to_resolved(state.active, &ctx.src, &target)
    };
    match result {
        Ok(op) => {
            state.undo_stack.push(op);
            if let Some(tab) = state.tabs.get_mut(state.active) {
                if tab.focus == crate::tab::Focus::Right {
                    tab.right.pending_focus_name = Some(name.to_owned());
                } else {
                    tab.pending_focus_name = Some(name.to_owned());
                }
            }
            crate::app::jobs::refresh_tab_panes(state, state.active);
            *msg = Some(format!("已按新名称粘贴: {name}"));
        }
        Err(e) => {
            *msg = Some(format!("重命名粘贴失败: {e}"));
            return Some(retry(state, ctx, input));
        }
    }
    let mut remaining = ctx.remaining;
    if remaining.is_empty() {
        state.pending_paste_conflicts.clear();
        return None;
    }
    let (src, dest) = remaining.remove(0);
    let next_name = dest.file_name()?.to_string_lossy().into_owned();
    state.pending_paste_rename = Some(crate::app::PasteRenameContext {
        src,
        dest,
        move_mode: ctx.move_mode,
        remaining,
    });
    Some(crate::app::InputMode::PasteConflictRename {
        pos: next_name.chars().count(),
        input: next_name,
    })
}

/// M48-5：取消粘贴冲突——丢弃请求，不改动任何文件。
pub(crate) fn cancel_paste_conflicts(state: &mut AppState, msg: &mut Option<String>) {
    state.pending_paste_conflicts.clear();
    state.pending_paste_rename = None;
    *msg = Some("已取消粘贴".to_owned());
}

/// M20-1：远端视图粘贴——yank 路径读出内容 → 后端 write 到当前远端目录；
/// 逐条入撤销栈（Create，u 可逆）；同名冲突报错不覆盖。
/// M36-6：`.part.meta` 读写——记录已传偏移/总长/源 mtime/头 4KB 哈希。
/// 格式：TOML（`offset`/`total`/`src_mtime`/`head_hash`）。
#[derive(serde::Serialize, serde::Deserialize)]
struct XferPartMeta {
    offset: u64,
    total: u64,
    src_mtime: u64,
    head_hash: String,
}

/// M103-2：读取在途分块的字节进度（每 100ms 由 UI 线程轮询 .part.meta）。
pub(crate) fn queue_part_offset(remote: &str, dest: &Path, upload: bool) -> u64 {
    let part = if upload {
        resume_part_path("xfer", dest)
    } else {
        resume_part_path(remote, dest)
    };
    std::fs::read_to_string(part_meta_path(&part))
        .ok()
        .and_then(|t| toml::from_str::<XferPartMeta>(&t).ok())
        .map(|m| m.offset)
        .unwrap_or(0)
}

fn part_meta_path(part: &Path) -> PathBuf {
    let mut s = part.to_string_lossy().into_owned();
    s.push_str(".meta");
    PathBuf::from(s)
}

/// M36-6：读远端目标前 4KB 计算头部哈希（校验续传现场一致性）。
fn remote_head_hash(backend: &dyn crate::remote::RemoteFs, dest: &Path) -> Option<String> {
    use sha2::{Digest, Sha256};
    let head = backend.read_range(dest, 0, 4096).ok()?;
    let mut h = Sha256::new();
    h.update(&head);
    Some(
        h.finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>(),
    )
}

/// M36-6：分块上传 + 偏移续传——每 1MB 块 write_range 推进；连接类失败
/// 保存 offset 到 `.part.meta`（含头哈希）并返回 Err(offset)；重试时：
/// M91-3：流式下载——按 1MB `read_range` 写入本地临时文件，内存恒定。
pub(crate) fn download_chunked(
    backend: &dyn crate::remote::RemoteFs,
    src: &std::path::Path,
    dest: &std::path::Path,
) -> Result<(), (u64, String)> {
    const CHUNK: u64 = 1024 * 1024;
    let meta = backend
        .metadata(src)
        .map_err(|e| (0, format!("元数据读取失败: {e}")))?;
    let total = meta.size;
    let mut file =
        std::fs::File::create(dest).map_err(|e| (0, format!("临时文件创建失败: {e}")))?;
    use std::io::Write as _;
    let mut offset = 0u64;
    while offset < total {
        let len = CHUNK.min(total - offset);
        let chunk = backend
            .read_range(src, offset, len)
            .map_err(|e| (offset, e.to_string()))?;
        if chunk.is_empty() {
            break;
        }
        file.write_all(&chunk)
            .map_err(|e| (offset, format!("写入失败: {e}")))?;
        offset += chunk.len() as u64;
    }
    Ok(())
}

/// `.part.meta` 存在 → `read_range` 校验远端头部哈希一致 → 从 offset 续
/// （write_range）；不一致/缺失 → 从头。完成（offset==total）→ 删 meta。
pub(crate) fn upload_chunked(
    backend: &dyn crate::remote::RemoteFs,
    src: &Path,
    dest: &Path,
) -> Result<(), (u64, String)> {
    const CHUNK: u64 = 1024 * 1024;
    // M91-2：流式上传——按 1MB 块读取，不再把整个源文件读进内存。
    use std::io::{Read as _, Seek as _, SeekFrom};
    let mut file = std::fs::File::open(src).map_err(|e| (0, format!("本地读取失败: {e}")))?;
    let total = file
        .metadata()
        .map_err(|e| (0, format!("元数据读取失败: {e}")))?
        .len();
    let src_mtime = std::fs::metadata(src)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let part = resume_part_path("xfer", dest);
    let meta_p = part_meta_path(&part);
    // 续传现场判定：meta 存在 + total/mtime/头哈希一致 → 从 offset 续；
    // 否则从 0（服务器端目标已存在时先截断重写——write_range offset=0
    // 全量写覆盖）。
    let mut offset: u64 = 0;
    let resumed = std::fs::read_to_string(&meta_p)
        .ok()
        .and_then(|t| toml::from_str::<XferPartMeta>(&t).ok())
        .filter(|meta| {
            meta.total == total
                && meta.src_mtime == src_mtime
                && remote_head_hash(backend, dest).as_deref() == Some(meta.head_hash.as_str())
        });
    if let Some(meta) = resumed {
        offset = meta.offset;
    }
    // 头哈希（首次写前记录——后续重试校验基准）。
    if offset == 0 {
        use sha2::{Digest, Sha256};
        // 先写第一块（目标此时建立），随后从该偏移继续读。
        let mut first = vec![0u8; CHUNK.min(total) as usize];
        let n = file
            .read(&mut first)
            .map_err(|e| (0, format!("读取失败: {e}")))?;
        first.truncate(n);
        backend
            .write_range(dest, 0, &first)
            .map_err(|e| (0, e.to_string()))?;
        offset = n as u64;
        file.seek(SeekFrom::Start(offset))
            .map_err(|e| (offset, format!("定位失败: {e}")))?;
        let mut h = Sha256::new();
        h.update(&first);
        let meta = XferPartMeta {
            offset,
            total,
            src_mtime,
            head_hash: h
                .finalize()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>(),
        };
        let _ = std::fs::write(&meta_p, toml::to_string(&meta).unwrap_or_default());
    }
    // 块循环推进。
    while offset < total {
        let mut buf = vec![0u8; CHUNK.min(total - offset) as usize];
        let n = file
            .read(&mut buf)
            .map_err(|e| (offset, format!("读取失败: {e}")))?;
        if n == 0 {
            break;
        }
        buf.truncate(n);
        backend
            .write_range(dest, offset, &buf)
            .map_err(|e| (offset, e.to_string()))?;
        offset += n as u64;
        let meta_updated = std::fs::read_to_string(&meta_p)
            .ok()
            .and_then(|t| toml::from_str::<XferPartMeta>(&t).ok())
            .map(|mut meta| {
                meta.offset = offset;
                let _ = std::fs::write(&meta_p, toml::to_string(&meta).unwrap_or_default());
                meta
            });
        let _ = meta_updated;
    }
    // 完成：远端 mtime 保留 + 删现场。
    let _ = backend.metadata(dest).map(|meta| {
        if meta.mtime > 0 {
            let mt = std::time::UNIX_EPOCH + std::time::Duration::from_secs(meta.mtime);
            // write_range 后无法在 trait 上直接 set times——保留策略：
            // rename/recreate 交由后端；此处 mtime 以 write_range 后的
            // touch_range 不存在而跳过（SIMPLIFIED：上传 mtime 不保留）。
            let _ = mt;
        }
    });
    let _ = std::fs::remove_file(&meta_p);
    Ok(())
}

pub(crate) fn paste_yanked_remote(
    state: &mut AppState,
    buffer: &crate::state::YankBuffer,
    force_move: bool,
    msg: &mut Option<String>,
) {
    let (remote, dir) = match &state.active_tab().location.clone() {
        Location::Remote { remote, path } => (remote.clone(), path.clone()),
        _ => {
            *msg = Some("remote: 非远端视图".to_owned());
            return;
        }
    };
    let do_move = buffer.cut || force_move;
    let verb = if do_move { "Moved" } else { "Copied" };
    let mut done = 0usize;
    let mut first_err: Option<String> = None;
    let mut first_pasted_name: Option<String> = None;
    let tab_id = state.active;
    // M36-7 原始设计：queue=true 时多文件传输入队由后台 worker 顺序执行。
    // 当前 transfer_queue / transfer_tx / transfer_rx 通道已建但 worker 未
    // 消费（M103 半成品，待补齐）。为消除"入队永不执行"的静默 bug，此处
    // 跳过入队逻辑，所有传输统一走下方同步路径。queue=true 当前等同 false。
    // M36-8：任一 src 为目录 → RecurseUpload（walk 展开 + 逐文件）。
    if buffer.paths.iter().any(|s| s.is_dir()) {
        let entries: Vec<(PathBuf, PathBuf)> = buffer
            .paths
            .iter()
            .map(|src| {
                let name = src
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let dest = if dir == std::path::Path::new("/") {
                    PathBuf::from(format!("/{name}"))
                } else {
                    dir.join(&name)
                };
                (src.clone(), dest)
            })
            .collect();
        match state.remote_sessions.get(&remote).map(|b| b.as_ref()) {
            Some(backend) => {
                let controls = crate::state::JobControls {
                    cancel: &crate::state::NO_CANCEL,
                    pause: &crate::state::NO_PAUSE,
                    progress: &crate::state::JobProgress::empty(),
                };
                let (ops, status) = execute_transfer_body(
                    TransferDirection::RecurseUpload,
                    backend,
                    &entries,
                    tab_id,
                    &remote,
                    &controls,
                );
                let n = ops.len();
                for op in ops {
                    state.undo_stack.push(op);
                }
                if let crate::state::JobStatus::Failed { err } = status {
                    *msg = Some(err);
                } else {
                    *msg = Some(format!("已递归上传 {n} 个文件（u 可撤销）"));
                }
                if let Some((_, dest)) = entries.first()
                    && let Some(name) = dest.file_name().and_then(|s| s.to_str())
                    && let Some(tab) = state.tabs.get_mut(tab_id)
                {
                    if tab.focus == crate::tab::Focus::Right {
                        tab.right.pending_focus_name = Some(name.to_owned());
                    } else {
                        tab.pending_focus_name = Some(name.to_owned());
                    }
                }
                refresh_tab_panes(state, tab_id);
                return;
            }
            None => {
                *msg = Some("remote: 会话已断开".to_owned());
                return;
            }
        }
    }
    // DOCKER-5：超过撤销上限的成功写入数（不可撤销，结束提示）。
    let mut non_undoable = 0usize;
    for src in &buffer.paths {
        let name = src
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let dest = if dir == std::path::Path::new("/") {
            PathBuf::from(format!("/{name}"))
        } else {
            dir.join(&name)
        };
        let exists = state
            .remote_sessions
            .get(&remote)
            .map(|be| be.metadata(&dest).is_ok())
            .unwrap_or(false);
        if exists {
            first_err = Some(format!("目标已存在: {}", dest.display()));
            break;
        }
        // M32-2：write 连接类失败 → .part 传输现场保留 + 自动重连一次后
        // 重写（SIMPLIFIED：会话 write 无偏移参数，重连后整文件重写；
        // 显式取消（x）在条目边界，不产生 .part）。
        // M36-6：upload_chunked——1MB 块 write_range 推进 + .part.meta
        // 偏移现场；连接类失败保存 offset，重试粘贴从偏移续传
        // （read_range 校验头哈希一致才续，否则从头）。第一块失败重连
        // 一次重试；中段失败保留现场（重试粘贴续传）。
        let backend_ref = state.remote_sessions.get(&remote).map(|b| b.as_ref());
        let upload_err = match backend_ref {
            None => Some("remote: 会话已断开".to_owned()),
            Some(backend) => match upload_chunked(backend, src, &dest) {
                Ok(()) => None,
                Err((0, e)) => {
                    // 第一块失败：重连一次重试。
                    if remote_reconnect_session(state, &remote).is_ok() {
                        match state
                            .remote_sessions
                            .get(&remote)
                            .map(|b| upload_chunked(b.as_ref(), src, &dest))
                        {
                            Some(Ok(())) => None,
                            Some(Err((_, e2))) => Some(format!("重连后仍失败: {e2}")),
                            None => Some("remote: 会话已断开".to_owned()),
                        }
                    } else {
                        Some(format!("{e}（第一块失败）"))
                    }
                }
                Err((offset, e)) => Some(format!(
                    "{e}（已传 {offset} 字节，.part.meta 现场保留——重试粘贴可续传）"
                )),
            },
        };
        match upload_err {
            None => {
                let size = std::fs::metadata(src).map(|m| m.len()).unwrap_or(0);
                if crate::remote::docker::undo_eligible(&remote, size) {
                    state.undo_stack.push(crate::state::UndoableOp::Remote {
                        tab_id,
                        remote: remote.clone(),
                        kind: crate::state::RemoteUndo::Create {
                            path: dest,
                            is_dir: false,
                        },
                    });
                } else {
                    // DOCKER-5：超过撤销上限——写入成功但不入撤销栈，结束提示。
                    non_undoable += 1;
                }
                done += 1;
                if first_pasted_name.is_none() {
                    first_pasted_name = Some(name.clone());
                }
            }
            Some(e) => {
                first_err = Some(e);
                break;
            }
        }
    }
    if do_move {
        for src in buffer.paths.iter().take(done) {
            match &buffer.source {
                crate::state::YankSource::Remote(src_remote) => {
                    let _ = state
                        .remote_sessions
                        .get(src_remote)
                        .map(|be| be.remove_permanent(src));
                }
                _ => {
                    let _ = std::fs::remove_file(src);
                }
            }
        }
    }
    let _ = remote_navigate(state, &dir);
    if let Some(name) = first_pasted_name
        && let Some(tab) = state.tabs.get_mut(state.active)
    {
        if tab.focus == crate::tab::Focus::Right {
            tab.right.pending_focus_name = Some(name);
        } else {
            tab.pending_focus_name = Some(name);
        }
    }
    let over = if non_undoable > 0 {
        format!("；{non_undoable} 项超过撤销上限，不可撤销")
    } else {
        String::new()
    };
    match (done, first_err) {
        (_, Some(e)) if done < buffer.paths.len() => {
            *msg = Some(format!(
                "{verb} {done}/{} 项: {e}{over}",
                buffer.paths.len()
            ))
        }
        _ => {
            *msg = Some(format!(
                "{verb} {done} item(s) to {remote}:{}{over}",
                dir.display()
            ))
        }
    }
}

/// M20-3：远端来源缓冲 → 本地粘贴（跨 VFS：会话 read → 本地 write）。
pub(crate) fn paste_remote_to_local(
    state: &mut AppState,
    remote: &str,
    buffer: &crate::state::YankBuffer,
    force_move: bool,
    msg: &mut Option<String>,
) {
    let Some(base) = physical_base(state).ok() else {
        *msg = Some("本地视图不可用".to_owned());
        return;
    };
    let do_move = buffer.cut || force_move;
    let verb = if do_move { "Moved" } else { "Copied" };
    let mut done = 0usize;
    let mut first_err: Option<String> = None;
    let mut first_pasted_name: Option<String> = None;
    let tab_id = state.active;
    for src in &buffer.paths {
        // M91-3：流式下载（1MB 块），不再把远端文件整体读进内存。
        let src_meta = state
            .remote_sessions
            .get(remote)
            .and_then(|be| be.metadata(src).ok());
        let name = src
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let dest = base.join(&name);
        if dest.exists() {
            first_err = Some(format!("目标已存在: {}", dest.display()));
            break;
        }
        // M36-2：临时文件写入（同目录保证 rename 原子性）；远端 mtime
        // 保留（metadata 可得时）；失败清理临时文件。
        let tmp_dest = dest.with_extension(format!(
            "{}.part-dl",
            dest.extension()
                .map(|e| e.to_string_lossy().into_owned())
                .unwrap_or_default()
        ));
        let write_r = (|| -> Result<(), std::io::Error> {
            let backend = state
                .remote_sessions
                .get(remote)
                .ok_or_else(|| std::io::Error::other("remote: 会话已断开"))?;
            download_chunked(backend.as_ref(), src, &tmp_dest).map_err(|(offset, e)| {
                std::io::Error::other(format!("{e}（已下载 {offset} 字节）"))
            })?;
            if let Some(meta) = &src_meta {
                // 远端 mtime（Unix 秒）→ SystemTime → 本地文件保留。
                if meta.mtime > 0 {
                    let mt = std::time::UNIX_EPOCH + std::time::Duration::from_secs(meta.mtime);
                    let _ = std::fs::File::options()
                        .write(true)
                        .open(&tmp_dest)
                        .and_then(|f| f.set_times(std::fs::FileTimes::new().set_modified(mt)));
                }
            }
            std::fs::rename(&tmp_dest, &dest)
        })();
        match write_r {
            Ok(()) => {
                state.undo_stack.push(crate::state::UndoableOp::Create {
                    tab_id,
                    path: dest.clone(),
                    recursive: false,
                });
                if first_pasted_name.is_none() {
                    first_pasted_name = dest
                        .file_name()
                        .and_then(|s| s.to_str())
                        .map(|s| s.to_string());
                }
                done += 1;
            }
            Err(e) => {
                // M91-3：保留 .part 现场供重试；临时下载文件清理。
                let part = resume_part_path(remote, src);
                let _ = std::fs::write(&part, b"");
                let _ = std::fs::remove_file(&tmp_dest);
                first_err = Some(format!("{e}（.part 现场: {}）", part.display()));
                break;
            }
        }
    }
    if do_move {
        let _ = state.remote_sessions.get(remote).map(|be| {
            for src in buffer.paths.iter().take(done) {
                let _ = be.remove_permanent(src);
            }
        });
    }
    // LIST-CURSOR-1：粘贴后光标定位到被粘贴的第一个条目。
    if let Some(name) = first_pasted_name
        && let Some(tab) = state.tabs.get_mut(state.active)
    {
        if tab.focus == crate::tab::Focus::Right {
            tab.right.pending_focus_name = Some(name);
        } else {
            tab.pending_focus_name = Some(name);
        }
    }
    refresh_tab_panes(state, state.active);
    match (done, first_err) {
        (_, Some(e)) if done < buffer.paths.len() => {
            *msg = Some(format!("{verb} {done}/{} 项: {e}", buffer.paths.len()))
        }
        _ => *msg = Some(format!("{verb} {done} item(s) to {}", base.display())),
    }
}

/// 文件详情文本（M13-5，Ctrl-G）：名称/类型/大小/权限/修改时间/完整路径。
pub(crate) fn file_info_text(path: &std::path::Path, name: &str) -> String {
    let meta = std::fs::metadata(path);
    let mut lines = vec![format!("名称: {name}")];
    match &meta {
        Ok(m) => {
            let kind = if m.is_dir() {
                "目录"
            } else if m.is_symlink() {
                "符号链接"
            } else {
                "文件"
            };
            lines.push(format!("类型: {kind}"));
            lines.push(format!("大小: {}", crate::tab::format_size(m.len())));
            if let Ok(modified) = m.modified()
                && let Ok(dur) = modified.duration_since(std::time::UNIX_EPOCH)
            {
                lines.push(format!("修改时间: {} 秒 (Unix)", dur.as_secs()));
            }
            lines.push(format!("权限: {}", crate::tab::perm_string(m)));
        }
        Err(e) => lines.push(format!("读取失败: {e}")),
    }
    lines.push(format!("路径: {}", path.display()));
    lines.join("\n")
}

// ── M13-6：cw 批量重命名 ──────────────────────────────────────────────────

/// 批量重命名全流程：名单临时文件 → 挂起 TUI 后由调用方运行 `$EDITOR` →
/// 读回按行对齐 → 逐项 `rename_to`（入撤销栈，`u` 逐项可逆）。
/// 行数与文件数不符时整批中止（保守策略：批量改名出错比部分改名更危险）。
/// 同名行跳过；目标已存在/非法名跳过并计数。
pub(crate) fn apply_rename_lines(
    state: &mut AppState,
    base: &std::path::Path,
    old_names: &[String],
    edited: &str,
) -> Result<String, String> {
    let lines: Vec<&str> = edited.lines().collect();
    if lines.len() != old_names.len() {
        return Err(format!(
            "批量重命名中止：名单行数不符（{} 行 != {} 个文件）",
            lines.len(),
            old_names.len()
        ));
    }
    let tab_id = state.active;
    let cfg = state.config.clone();
    let mut updated = 0usize;
    let mut skipped = 0usize;
    for (old, line) in old_names.iter().zip(&lines) {
        let new = line.trim();
        if new.is_empty() || new == old || new.contains('/') || new.contains('\\') {
            skipped += 1;
            continue;
        }
        let old_path = base.join(old);
        match crate::ops::rename_to(tab_id, &old_path, new) {
            Ok(op) => {
                state.undo_stack.push(op);
                updated += 1;
            }
            Err(e) => {
                skipped += 1;
                let _ = e; // 目标已存在/非法名：跳过该行
            }
        }
    }
    if let Some(tab) = state.tabs.get_mut(tab_id) {
        let _ = tab.refresh(cfg);
    }
    Ok(format!("批量重命名: {updated} 项更新, {skipped} 项跳过"))
}

/// M21-E4：内联重命名应用（Rename 模式 Enter）——空名/未改动无操作；
/// 成功入撤销栈并刷新，失败返回可读错误（模式已退出，可重新进入修正）。
pub(crate) fn rename_apply(
    state: &mut AppState,
    path: &std::path::Path,
    new_name: &str,
) -> Option<String> {
    let tab_id = state.active;
    let old = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if new_name.is_empty() || new_name == old {
        return None; // 未改动：无操作
    }
    match crate::ops::rename_to(tab_id, path, new_name) {
        Ok(op) => {
            state.undo_stack.push(op);
            refresh_tab_panes(state, tab_id);
            Some(format!("重命名: {old} → {new_name}"))
        }
        Err(e) => Some(format!("重命名失败: {e}")),
    }
}

/// `cw` 全流程（M13-6）：名单临时文件 → 挂起 TUI 后由调用方运行 `$EDITOR` →
/// 读回按行对齐 → 逐项 `rename_to`（入撤销栈，`u` 逐项可逆）。
/// 编辑器选择：`EDITOR` → `VISUAL` → 平台缺省（Windows notepad / Unix vi）。
pub(crate) fn batch_rename_flow(
    state: &mut AppState,
    base: &std::path::Path,
    names: &[String],
) -> Result<String, String> {
    use std::io::Write as _;
    // 手写临时文件（tempfile 是 dev-dependency，主代码不引入）。
    let tmp_path = std::env::temp_dir().join(format!("rvifm-rename-{}.txt", std::process::id()));
    std::fs::write(&tmp_path, "").map_err(|e| format!("名单临时文件创建失败: {e}"))?;
    {
        let mut f =
            std::fs::File::create(&tmp_path).map_err(|e| format!("名单临时文件打开失败: {e}"))?;
        for name in names {
            writeln!(f, "{name}").map_err(|e| format!("名单写入失败: {e}"))?;
        }
        f.flush().ok();
    }

    let editor = editor_name();
    let status = std::process::Command::new(&editor)
        .arg(&tmp_path)
        .status()
        .map_err(|e| format!("编辑器 {editor} 启动失败: {e}"))?;
    if !status.success() {
        std::fs::remove_file(&tmp_path).ok();
        return Err(format!("编辑器 {editor} 非零退出（{status}），名单未应用"));
    }

    let edited = std::fs::read_to_string(&tmp_path).map_err(|e| format!("名单读取失败: {e}"))?;
    std::fs::remove_file(&tmp_path).ok();
    apply_rename_lines(state, base, names, &edited)
}

/// M25-4：归档对话框的字段/取值常量（与渲染同源）。
/// M26-2：对话框字段总数（名称/格式/校验）。
pub(crate) const ARCHIVE_FIELDS_TOTAL: usize = 3;
pub(crate) const ARCHIVE_FORMATS: [ops::ArchiveFormat; 4] = [
    ops::ArchiveFormat::Zip,
    ops::ArchiveFormat::Tar,
    ops::ArchiveFormat::TarGz,
    ops::ArchiveFormat::SevenZ,
];
pub(crate) const ARCHIVE_CHECKSUMS: [ops::Checksum; 3] = [
    ops::Checksum::Md5,
    ops::Checksum::Sha256,
    ops::Checksum::None,
];

/// M25-4：归档对话框单键——Tab/↑↓ 切字段、←→/空格 循环当前字段取值、
/// 名称字段（field=0）接收字符输入/退格；Enter 返回作业参数（M26-1：
/// 创建在后台线程执行，run 循环 spawn）；Esc 取消。名称空 → 留在对话
/// 框提示；计划失败留在对话框（名称保留可改）。
#[allow(clippy::too_many_arguments)] // M119/M120：显式目标栏与目录参数由调用方传入。
pub(crate) fn handle_archive_dialog_key(
    state: &mut AppState,
    input: &mut String,
    side: Option<crate::tab::Focus>,
    target_dir: Option<PathBuf>,
    field: &mut usize,
    format_idx: &mut usize,
    checksum_idx: &mut usize,
    code: KeyCode,
    msg: &mut Option<String>,
) -> ArchiveDialogOutcome {
    match code {
        KeyCode::Esc => ArchiveDialogOutcome::Close,
        KeyCode::Enter => {
            let name = input.trim().to_owned();
            if name.is_empty() {
                *msg = Some("archive: 名称不能为空".to_owned());
                return ArchiveDialogOutcome::None;
            }
            let dest = target_dir.or_else(|| match side {
                None => None,
                Some(crate::tab::Focus::Left) => match &state.active_tab().location {
                    Location::Physical(p) => Some(p.clone()),
                    _ => None,
                },
                Some(crate::tab::Focus::Right) => match &state.active_tab().right.location {
                    Location::Physical(p) => Some(p.clone()),
                    _ => None,
                },
            });
            match archive_plan_with_dest(
                state,
                ARCHIVE_FORMATS[*format_idx],
                &name,
                ARCHIVE_CHECKSUMS[*checksum_idx],
                dest,
            ) {
                Ok((op, names, target, base)) => ArchiveDialogOutcome::Exec {
                    op,
                    names,
                    target,
                    base,
                },
                Err(e) => {
                    *msg = Some(e);
                    ArchiveDialogOutcome::None
                }
            }
        }
        KeyCode::Tab | KeyCode::Down => {
            *field = (*field + 1) % ARCHIVE_FIELDS_TOTAL;
            ArchiveDialogOutcome::None
        }
        KeyCode::Up => {
            *field = (*field + ARCHIVE_FIELDS_TOTAL - 1) % ARCHIVE_FIELDS_TOTAL;
            ArchiveDialogOutcome::None
        }
        KeyCode::Right | KeyCode::Char(' ') => {
            match *field {
                1 => *format_idx = (*format_idx + 1) % ARCHIVE_FORMATS.len(),
                2 => *checksum_idx = (*checksum_idx + 1) % ARCHIVE_CHECKSUMS.len(),
                _ => {} // 名称字段：空格不入名（名字不含空白）
            }
            ArchiveDialogOutcome::None
        }
        KeyCode::Left => {
            match *field {
                1 => {
                    *format_idx = (*format_idx + ARCHIVE_FORMATS.len() - 1) % ARCHIVE_FORMATS.len()
                }
                2 => {
                    *checksum_idx =
                        (*checksum_idx + ARCHIVE_CHECKSUMS.len() - 1) % ARCHIVE_CHECKSUMS.len()
                }
                _ => {}
            }
            ArchiveDialogOutcome::None
        }
        KeyCode::Backspace => {
            if *field == 0 {
                input.pop();
            }
            ArchiveDialogOutcome::None
        }
        KeyCode::Char(c) => {
            if *field == 0 {
                input.push(c);
            }
            ArchiveDialogOutcome::None
        }
        _ => ArchiveDialogOutcome::None,
    }
}

/// M25-3/M25-4 + M26-1：归档创建**计划**（exec 臂与对话框共用）——tags
/// 优先（排序确定顺序）、空 = 光标条目。返回作业参数：`op` 编码格式与
/// 校验类型（`archive:<fmt>:<cs>`），`target` = base/原始名（扩展名补齐、
/// 同名不覆盖检查在作业线程的 `create_archive` 内）。物理视图限定。
/// 同步部分只做校验与收集，压缩本身在后台线程（M26-1）。
/// M48-8：`:archive` 默认名称——多选取焦点目录名，单选取光标文件名去扩展名。
pub(crate) fn archive_default_name(state: &AppState) -> String {
    let tab = state.active_tab();
    let multi = tab.focused_tags().len() > 1
        || tab
            .focused_visual_range()
            .map(|(lo, hi)| hi > lo)
            .unwrap_or(false);
    if multi {
        tab.focus_base()
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    } else {
        tab.focused_entries()
            .get(tab.focused_cursor())
            .map(|i| crate::app::render::strip_archive_ext(&i.name).to_owned())
            .unwrap_or_default()
    }
}

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn archive_plan(
    state: &AppState,
    format: ops::ArchiveFormat,
    name: &str,
    checksum: ops::Checksum,
) -> Result<(String, Vec<String>, PathBuf, PathBuf), String> {
    archive_plan_with_dest(state, format, name, checksum, None)
}

/// M119：显式目标栏覆盖默认对侧栏。
pub(crate) fn archive_plan_with_side(
    state: &AppState,
    format: ops::ArchiveFormat,
    name: &str,
    checksum: ops::Checksum,
    side: Option<crate::tab::Focus>,
) -> Result<(String, Vec<String>, PathBuf, PathBuf), String> {
    let dest = match side {
        None => None,
        Some(crate::tab::Focus::Left) => match &state.active_tab().location {
            Location::Physical(p) => Some(p.clone()),
            _ => return Err("archive: 左栏不是物理目录，无法写入".to_owned()),
        },
        Some(crate::tab::Focus::Right) => match &state.active_tab().right.location {
            Location::Physical(p) => Some(p.clone()),
            _ => return Err("archive: 右栏不是物理目录，无法写入".to_owned()),
        },
    };
    archive_plan_with_dest(state, format, name, checksum, dest)
}

/// M120-11：显式绝对目标目录（类似 `:extract <路径>`）；`None` = 对侧栏。
pub(crate) fn archive_plan_with_dest(
    state: &AppState,
    format: ops::ArchiveFormat,
    name: &str,
    checksum: ops::Checksum,
    dest: Option<PathBuf>,
) -> Result<(String, Vec<String>, PathBuf, PathBuf), String> {
    if name.trim().is_empty() {
        return Err("archive: 名称不能为空".to_owned());
    }
    let fmt_name = match format {
        ops::ArchiveFormat::Zip => "zip",
        ops::ArchiveFormat::Tar => "tar",
        ops::ArchiveFormat::TarGz => "tar.gz",
        ops::ArchiveFormat::SevenZ => "7z",
        ops::ArchiveFormat::Rar => "rar",
        ops::ArchiveFormat::Cab => "cab",
        ops::ArchiveFormat::Lzh => "lzh",
        ops::ArchiveFormat::TarXz => "tar.xz",
        ops::ArchiveFormat::TarBz2 => "tar.bz2",
        ops::ArchiveFormat::TarZst => "tar.zst",
    };
    let clean_name = crate::app::render::strip_archive_ext(name);
    let target_name = format!("{clean_name}.{fmt_name}");
    let base = physical_base(state)?;
    let dest_base = dest.unwrap_or_else(|| opposite_physical_base(state));
    if !dest_base.is_dir() {
        return Err(format!("archive: 目标目录不存在: {}", dest_base.display()));
    }
    if dest_base.join(&target_name).exists() {
        return Err(format!(
            "archive: 目标已存在: {}（不覆盖）",
            dest_base
                .join(&target_name)
                .display()
                .to_string()
                .replace('\\', "/")
        ));
    }
    let tab = state.active_tab();
    let entries = tab.focused_entries();
    let names: Vec<String> = if !tab.focused_tags().is_empty() {
        let mut names: Vec<String> = tab.focused_tags().iter().cloned().collect();
        names.sort();
        names
    } else if let Some((lo, hi)) = tab.focused_visual_range() {
        entries
            .get(lo..=hi.min(entries.len().saturating_sub(1)))
            .map(|slice| slice.iter().map(|i| i.name.clone()).collect())
            .unwrap_or_default()
    } else {
        vec![
            entries
                .get(tab.focused_cursor())
                .ok_or_else(|| "archive: 无选中条目".to_owned())?
                .name
                .clone(),
        ]
    };
    if names.is_empty() {
        return Err("archive: 无选中条目".to_owned());
    }
    let cs_str = match checksum {
        ops::Checksum::Md5 => "md5",
        ops::Checksum::Sha256 => "sha256",
        ops::Checksum::None => "none",
    };
    let op = format!("archive:{fmt_name}:{cs_str}");
    let target = dest_base.join(&target_name);
    Ok((op, names, target, base))
}

/// FIX-DD-MSG-1：交互式单文件 `dd` 确认后的瞬时反馈（仅本地可恢复删除且无既有消息）。
/// `execute_delete` 的 `msg` 亦作 sync/do 的错误通道，故成功反馈由确认入口单独生成。
pub(crate) fn single_delete_feedback(
    name: &str,
    permanent: bool,
    remote: bool,
    current_msg: Option<&str>,
) -> Option<String> {
    if permanent || remote || current_msg.is_some() {
        return None;
    }
    Some(format!("已删除 {name}（u 撤销）"))
}

/// 执行确认后的删除（M2-2）：移入应用内暂存、记录撤销栈、刷新所在 tab。
/// `permanent = true`（M13-3，`DD`）：**跳过暂存直接删除**，不进撤销栈
/// （不可逆——确认提示已强警示）。
/// 返回 `Some(op)` = EACCES 需要提权（M12-3），调用方进入 AskPass 模式。
pub(crate) fn execute_delete(
    state: &mut AppState,
    msg: &mut Option<String>,
    path: PathBuf,
    permanent: bool,
    remote: Option<String>,
) -> Option<crate::privilege::PrivOp> {
    let tab_id = state.active;
    // M20-1：远端删除——dd 走 trash 可恢复，DD 走永久删除（不可逆）。
    if let Some(remote) = remote {
        // DD 永久删除：不进撤销栈，不进 trash。
        if permanent {
            let is_dir = state
                .remote_sessions
                .get(&remote)
                .and_then(|be| be.metadata(&path).ok())
                .map(|m| m.is_dir)
                .unwrap_or(false);
            let result = state
                .remote_sessions
                .get(&remote)
                .ok_or_else(|| "会话已断开".to_owned())
                .and_then(|be| {
                    if is_dir {
                        be.remove_dir(&path).map_err(|e| e.to_string())
                    } else {
                        be.remove_permanent(&path).map_err(|e| e.to_string())
                    }
                });
            return match result {
                Ok(()) => {
                    *msg = Some("远端永久删除（不可恢复）".to_owned());
                    if let Some(p) = current_remote_path(state) {
                        let _ = remote_navigate(state, &p);
                    }
                    None
                }
                Err(e) => {
                    *msg = Some(format!("远端永久删除失败: {e}"));
                    if let Some(p) = current_remote_path(state) {
                        let _ = remote_navigate(state, &p);
                    }
                    None
                }
            };
        }
        let trash = state
            .remote_sessions
            .get(&remote)
            .ok_or_else(|| "会话已断开".to_owned())
            .and_then(|be| be.move_to_trash(&path).map_err(|e| e.to_string()));
        return match trash {
            Ok(trash_path) => {
                state.undo_stack.push(crate::state::UndoableOp::Remote {
                    tab_id,
                    remote: remote.clone(),
                    kind: crate::state::RemoteUndo::Delete {
                        path: path.clone(),
                        trash_path,
                    },
                });
                *msg = Some(format!("远端删除（u 恢复）: {}", path.display()));
                if let Some(p) = current_remote_path(state) {
                    let _ = remote_navigate(state, &p);
                }
                None
            }
            Err(e) => {
                *msg = Some(format!("远端删除失败: {e}"));
                if let Some(p) = current_remote_path(state) {
                    let _ = remote_navigate(state, &p);
                }
                None
            }
        };
    }
    let cfg = state.config.clone();
    let is_dir = path.is_dir();
    if permanent {
        // M13-3 永久删除：不可逆，不进撤销栈。权限错误仍走提权链。
        let result = if is_dir {
            std::fs::remove_dir_all(&path)
        } else {
            std::fs::remove_file(&path)
        };
        return match result {
            Ok(()) => {
                *msg = Some("永久删除（不可恢复）".to_owned());
                let _ = remove_frecency_for_deleted_path(state, &path, is_dir);
                if let Some(tab) = state.tabs.get_mut(tab_id) {
                    // LIST-CURSOR-1: 单删后光标定位到下一个条目；无则上方第一个。
                    let name = path
                        .file_name()
                        .and_then(|s| s.to_str())
                        .map(str::to_string);
                    if let Some(name) = name {
                        let (entries, pending, focus_right) =
                            if tab.focus == crate::tab::Focus::Right {
                                (
                                    tab.right
                                        .entries
                                        .iter()
                                        .map(|e| e.name.clone())
                                        .collect::<Vec<_>>(),
                                    true,
                                    true,
                                )
                            } else {
                                (
                                    tab.entries
                                        .iter()
                                        .map(|e| e.name.clone())
                                        .collect::<Vec<_>>(),
                                    false,
                                    false,
                                )
                            };
                        let _ = pending;
                        if let Some(idx) = entries.iter().position(|n| *n == name) {
                            let target = crate::tab::post_delete_cursor(&[idx], entries.len());
                            let survivors: Vec<String> = entries
                                .iter()
                                .enumerate()
                                .filter(|(i, _)| *i != idx)
                                .map(|(_, n)| n.clone())
                                .collect();
                            let tn = survivors.get(target).cloned();
                            if focus_right {
                                tab.right.pending_focus_name = tn;
                            } else {
                                tab.pending_focus_name = tn;
                            }
                        }
                    }
                    let refresh_res = if tab.focus == crate::tab::Focus::Right {
                        tab.right.refresh(cfg)
                    } else {
                        tab.refresh(cfg)
                    };
                    if let Err(e) = refresh_res {
                        *msg = Some(format!("刷新失败: {e}"));
                    }
                }
                None
            }
            Err(e) if crate::ops::is_permission_denied(&e) && cfg!(unix) => {
                *msg = None;
                Some(crate::privilege::PrivOp::Delete { path })
            }
            Err(e) => {
                *msg = Some(format!("永久删除失败: {e}"));
                None
            }
        };
    }
    match ops::delete_to_trash(tab_id, &path) {
        Ok(mut op) => {
            let removed = remove_frecency_for_deleted_path(state, &path, is_dir);
            if let crate::state::UndoableOp::Delete {
                removed_frecency, ..
            } = &mut op
            {
                *removed_frecency = removed;
            }
            state.undo_stack.push(op);
            *msg = None;
            // LIST-CURSOR-1: 单删后光标定位到下一个条目；无则上方第一个。
            if let Some(tab) = state.tabs.get_mut(tab_id) {
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .map(str::to_string);
                if let Some(name) = name {
                    let (entries, pending) = if tab.focus == crate::tab::Focus::Right {
                        (&tab.right.entries, &mut tab.right.pending_focus_name)
                    } else {
                        (&tab.entries, &mut tab.pending_focus_name)
                    };
                    if let Some(idx) = entries.iter().position(|i| i.name == name) {
                        let target = crate::tab::post_delete_cursor(&[idx], entries.len());
                        // post_delete_cursor returns index in new list; map back to surviving name
                        let survivors: Vec<&str> = entries
                            .iter()
                            .enumerate()
                            .filter(|(i, _)| *i != idx)
                            .map(|(_, e)| e.name.as_str())
                            .collect();
                        *pending = survivors.get(target).map(|s| (*s).to_string());
                    }
                }
            }
            refresh_tab_panes(state, tab_id);
            None
        }
        Err(e) if crate::ops::is_permission_denied(&e) && cfg!(unix) => {
            *msg = None;
            Some(crate::privilege::PrivOp::Delete { path })
        }
        Err(e) => {
            *msg = Some(format!("删除失败: {e}"));
            None
        }
    }
}

/// 执行确认后的标记批量删除（M3-3）：逐文件入暂存并各生成撤销记录；
/// 已消失的标记条目跳过。归档视图只读（M7 边界）。
pub(crate) fn execute_tag_delete(state: &mut AppState, msg: &mut Option<String>) {
    let Ok(base) = physical_base(state) else {
        *msg = Some(crate::i18n::archive_readonly());
        return;
    };
    // M86-6：取焦点栏标记（否则右栏 d/D 会误删左栏标记对应的文件）。
    let names: Vec<String> = state.active_tab().focused_tags().iter().cloned().collect();
    let mut done = 0;
    let mut first_err = None;
    for name in &names {
        let path = base.join(name);
        if !path.exists() {
            continue; // 标记后条目已消失：跳过
        }
        // M49-7：v+D 永久删除——直接删、不入暂存/撤销栈（不可恢复）。
        let permanent = state.pending_permanent_delete;
        let is_dir = path.is_dir();
        let result = if permanent {
            std::fs::remove_dir_all(&path)
                .or_else(|_| std::fs::remove_file(&path))
                .map(|_| {
                    let _ = remove_frecency_for_deleted_path(state, &path, is_dir);
                })
                .map_err(|e| e.to_string())
        } else {
            ops::delete_to_trash(state.active, &path)
                .map(|mut op| {
                    let removed = remove_frecency_for_deleted_path(state, &path, is_dir);
                    if let crate::state::UndoableOp::Delete {
                        removed_frecency, ..
                    } = &mut op
                    {
                        *removed_frecency = removed;
                    }
                    state.undo_stack.push(op);
                })
                .map_err(|e| e.to_string())
        };
        match result {
            Ok(()) => done += 1,
            Err(e) => {
                if first_err.is_none() {
                    first_err = Some(format!("删除 {name}: {e}"));
                }
            }
        }
    }
    // LIST-CURSOR-1：批量删除后光标定位到区块后下一项；无则上方第一个。
    let cfg = state.config.clone();
    if let Some(tab) = state.tabs.get_mut(state.active) {
        let focus_right = tab.focus == crate::tab::Focus::Right;
        let entries: Vec<String> = if focus_right {
            tab.right.entries.iter().map(|e| e.name.clone()).collect()
        } else {
            tab.entries.iter().map(|e| e.name.clone()).collect()
        };
        let deleted_indices: Vec<usize> = entries
            .iter()
            .enumerate()
            .filter(|(_, e)| names.iter().any(|n| n == *e))
            .map(|(i, _)| i)
            .collect();
        let target_name = if !deleted_indices.is_empty() {
            let target = crate::tab::post_delete_cursor(&deleted_indices, entries.len());
            let deleted_set: std::collections::HashSet<usize> =
                deleted_indices.iter().copied().collect();
            let survivors: Vec<String> = entries
                .iter()
                .enumerate()
                .filter(|(i, _)| !deleted_set.contains(i))
                .map(|(_, e)| e.clone())
                .collect();
            survivors.get(target).cloned()
        } else {
            None
        };
        if let Some(tn) = target_name {
            if focus_right {
                tab.right.pending_focus_name = Some(tn);
            } else {
                tab.pending_focus_name = Some(tn);
            }
        }
        if focus_right {
            let _ = tab.right.refresh(cfg);
        } else {
            let _ = tab.refresh(cfg);
        }
        // M86-6：只清焦点栏的标记，不影响另一栏的选择集。
        tab.clear_tags_focused();
    }
    let permanent = state.pending_permanent_delete;
    state.pending_permanent_delete = false;
    let mut m = format!(
        "{}: {done} 完成",
        if permanent {
            "永久删除"
        } else {
            "tag delete"
        }
    );
    if let Some(e) = first_err {
        m.push_str(&format!("; 错误: {e}"));
    }
    *msg = Some(m);
}

/// `u` 撤销（M2-2）：弹出最近操作并执行逆操作；失败回退入栈保留可重试。
/// ALIGN-CONFIRM-2：确认删除 LiveFind 结果条目（确认对话框 y/Enter 与测试
/// 共用）——逐条走可撤销删除并从结果列表移除，清理 tags/visual。
pub(crate) fn apply_live_find_delete(state: &mut AppState, paths: &[PathBuf]) {
    for p in paths {
        let mut m = None;
        let _ = execute_delete(state, &mut m, p.clone(), false, None);
    }
    if let Some(lf) = state.live_find.as_mut() {
        for p in paths {
            lf.all.retain(|i| i.path != *p);
        }
        lf.refilter();
        if lf.cursor >= lf.filtered.len() && !lf.filtered.is_empty() {
            lf.cursor = lf.filtered.len() - 1;
        }
        lf.tags.clear();
        lf.visual = None;
    }
}

pub(crate) fn undo_last(state: &mut AppState, msg: &mut Option<String>) {
    let Some(op) = state.undo_stack.pop() else {
        *msg = Some("无可撤销操作".to_owned());
        return;
    };
    // M20-1：远端撤销经会话执行（后端 rename/write/remove）。
    if let crate::state::UndoableOp::Remote { remote, kind, .. } = &op {
        let result = match kind {
            crate::state::RemoteUndo::Delete { path, trash_path } => state
                .remote_sessions
                .get(remote)
                .ok_or_else(|| "会话已断开".to_owned())
                .and_then(|be| {
                    be.restore_from_trash(trash_path, path)
                        .map_err(|e| e.to_string())
                }),
            crate::state::RemoteUndo::Create { path, is_dir } => state
                .remote_sessions
                .get(remote)
                .ok_or_else(|| "会话已断开".to_owned())
                .and_then(|be| {
                    if *is_dir {
                        be.remove_dir(path).map_err(|e| e.to_string())
                    } else {
                        be.remove_permanent(path).map_err(|e| e.to_string())
                    }
                }),
            crate::state::RemoteUndo::Rename { from, to } => state
                .remote_sessions
                .get(remote)
                .ok_or_else(|| "会话已断开".to_owned())
                .and_then(|be| be.rename(to, from).map_err(|e| e.to_string())),
        };
        match result {
            Ok(()) => {
                *msg = Some(format!("已撤销: {}", op.describe()));

                if let Some(p) = current_remote_path(state) {
                    let _ = remote_navigate(state, &p);
                }
            }
            Err(e) => {
                state.undo_stack.push(op);
                *msg = Some(format!("撤销失败: {e}"));
            }
        }
        return;
    }
    // REPLACE-4：Windows 不允许写被 mmap 映射的文件——撤销替换会话前释放视口。
    if matches!(op, crate::state::UndoableOp::ReplaceSession { .. }) {
        state.viewport_text = None;
    }
    match ops::undo_op(&op) {
        Ok(()) => {
            // 撤销成功给出反馈（M2-6）。
            *msg = Some(format!("已撤销: {}", op.describe()));
            if let crate::state::UndoableOp::Delete {
                removed_frecency, ..
            } = &op
            {
                restore_frecency_for_state(state, removed_frecency);
            }
            // 刷新受影响 tab（M2-7：跨 tab 撤销刷新原 tab；tab 已关闭则跳过，
            // 磁盘恢复不受影响；设计取向为"当前 tab 不变"，ACCEPTANCE §4）。
            // RCLICK-UX-2：双 pane 一起重读（此前只刷左栏，复制到对侧的副本
            // 撤销后仍显示，需重新进入目录才消失）；右栏投影期间延迟到
            // swap-back 后执行。
            crate::app::jobs::refresh_tab_panes(state, op.tab_id());
            // FIND-KEYS：撤销删除后把条目加回 LiveFind 结果列表。
            if let crate::state::UndoableOp::Delete { path, .. } = &op
                && let Some(lf) = state.live_find.as_mut()
                && lf.all.iter().any(|i| i.path == *path)
            {
                // 已在列表中（多 tab 撤销或重复撤销）——不重复添加。
            } else if let crate::state::UndoableOp::Delete { path, .. } = &op
                && let Some(lf) = state.live_find.as_mut()
                && lf
                    .root
                    .starts_with(path.parent().unwrap_or(std::path::Path::new("/")))
                && let Some(meta) = std::fs::metadata(path).ok()
            {
                lf.all.push(crate::search::ResultItem {
                    path: path.clone(),
                    line: None,
                    text: String::new(),
                    size: meta.len(),
                });
                lf.refilter();
            }
            // REPLACE-4：替换会话——文本预览缓存失效；`:grep` 结果列表仍开着
            // 时恢复被移除的条目与原行内容（COMMAND-CONTRACT §10.6）。
            if let crate::state::UndoableOp::ReplaceSession { tab_id, grep, .. } = &op {
                crate::app::replace::after_undo(state, *tab_id, grep.as_ref());
            }
        }
        Err(e) => {
            state.undo_stack.push(op);
            *msg = Some(format!("撤销失败: {e}"));
        }
    }
}
/// M8 收尾（GAP-2）：会话访问事件刷写——各 tab 的 history[1..]（真实
/// 导航轨迹，history[0] 为启动落点不算导航）转为 Navigate 事件批量追加。
/// 失败降级 pending（不阻塞退出、不 panic）。
pub(crate) fn flush_session_visits(state: &AppState) {
    // M23-4：IGNORE_PATTERNS——命中路径不入库。
    let mut records = collect_session_records(state);
    records.retain(|r| !crate::frecency::ignored(&r.path, &state.config.frecency.ignore_patterns));
    if records.is_empty() {
        return;
    }
    if let Err(e) = crate::frecency::flush_visits(&records) {
        eprintln!("rvifm: 会话访问记录写入失败: {e}");
    }
}

/// M8 收尾（GAP-2）：会话轨迹 → Navigate 事件（history[1..]；可测试纯函数）。
pub(crate) fn collect_session_records(state: &AppState) -> Vec<crate::frecency::EntryRecord> {
    use std::collections::HashMap as Map;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let mut records = Vec::new();
    // M21-F9 / FIX-1222：同一 (tab, side, 路径) 的历史条目按已实时记录的次数
    // 对齐跳过（live_recorded 记次数而非有无，左右 pane 各自对齐）。
    let mut seen: Map<(usize, char, String), usize> = Map::new();
    for (idx, tab) in state.tabs.iter().enumerate() {
        for (side, history) in [('L', &tab.history), ('R', &tab.right.history)] {
            for loc in history.iter().skip(1) {
                if let Location::Physical(p) = loc {
                    let path = p.to_string_lossy().replace('\\', "/");
                    let key = (idx, side, path.clone());
                    let live = state
                        .live_recorded
                        .get(&(idx, side, path.clone()))
                        .copied()
                        .unwrap_or(0);
                    let seen_n = seen.entry(key).and_modify(|c| *c += 1).or_insert(1);
                    if *seen_n <= live {
                        continue;
                    }
                    records.push(crate::frecency::EntryRecord {
                        path,
                        topic: "dir".to_owned(),
                        kind: crate::frecency::EntryKind::Navigate,
                        ts: now,
                        clock: 0,
                        keyword: String::new(),
                    });
                }
            }
        }
    }
    records
}

/// M22-1：词法归一化——解析 `.`/`..` 段（不触文件系统、不解析符号链接，
/// 保持逻辑路径与 vifm 一致）；输入需为绝对路径。
pub fn normalize_lexical(p: &std::path::Path) -> std::path::PathBuf {
    use std::path::Component;
    let mut out: Vec<Component> = Vec::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => match out.last() {
                Some(Component::RootDir) => {}
                Some(_) => {
                    out.pop();
                }
                None => out.push(Component::ParentDir),
            },
            other => out.push(other),
        }
    }
    out.iter().collect()
}

/// M21-F9：l/Enter 成功进入物理目录后的实时 frecency 记录——与 shell hook
/// 语义一致（record 为唯一写入入口，导航成功才记）。写入经 flush_visits
/// （redb 短事务 + events.pending 降级）；已记录次数登记 `live_recorded`
/// （侧别 'L'/'R'），退出批量刷写（GAP-2 collect_session_records）对左 pane
/// 历史按次数去重，同一访问不重复计分。归档/远端位置不计（与退出刷写跳过
/// 归档一致）。测试构建跳过真实写入（避免污染全局 store + 并行锁竞争），
/// 可观察态为 `live_recorded`；flush_visits 本身由 frecency 模块测试覆盖。
pub(crate) fn record_live_visit(state: &mut AppState, tab_id: usize, side: char) {
    let Some(loc) = state.tabs.get(tab_id).map(|t| {
        if side == 'R' {
            t.right.location.clone()
        } else {
            t.location.clone()
        }
    }) else {
        return;
    };
    let Location::Physical(p) = loc else {
        return;
    };
    record_live_visit_path(state, tab_id, side, &p);
}

/// FIX-1222：按显式路径登记一次目录导航访问（跳转等投影期/目标路径已知时
/// 使用，避免读交换中的 pane location 或写错侧别）。
pub(crate) fn record_live_visit_path(
    state: &mut AppState,
    tab_id: usize,
    side: char,
    path_obj: &std::path::Path,
) {
    // M67-4：向导沙箱中的真实练习不写 frecency（撤销栈仍保留，便于练 u）。
    if crate::tutor::is_sandbox_path(path_obj) {
        return;
    }
    let path = path_obj.to_string_lossy().replace('\\', "/");
    // M23-4：IGNORE_PATTERNS——命中路径静默跳过（不登记不入库）。
    if crate::frecency::ignored(&path, &state.config.frecency.ignore_patterns) {
        return;
    }
    let key = (tab_id, side, path.clone());
    state
        .live_recorded
        .entry(key)
        .and_modify(|c| *c += 1)
        .or_insert(1);
    let record = crate::frecency::EntryRecord {
        path,
        topic: "dir".to_owned(),
        kind: crate::frecency::EntryKind::Navigate,
        ts: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
        clock: 0,
        keyword: String::new(),
    };
    #[cfg(not(test))]
    crate::hooks::record_async(record);
    #[cfg(test)]
    let _ = &record;
}

/// M21-E8：打开文件成功后的实时 frecency 记录（topic=file，kind=Open）——
/// 文件访问不在退出刷写范围（collect_session_records 仅目录历史），无需
/// 对账；'F' 侧别仅作测试观察态（collect 只消费 'L'）。测试构建跳过真实
/// 写入（同 record_live_visit 理由）。
pub(crate) fn record_file_open(state: &mut AppState, tab_id: usize, path: &std::path::Path) {
    let path_s = path.to_string_lossy().replace('\\', "/");
    // M23-4：IGNORE_PATTERNS——命中路径静默跳过。
    if crate::frecency::ignored(&path_s, &state.config.frecency.ignore_patterns) {
        return;
    }
    state
        .live_recorded
        .entry((tab_id, 'F', path_s.clone()))
        .and_modify(|c| *c += 1)
        .or_insert(1);
    let record = crate::frecency::EntryRecord {
        path: path_s,
        topic: "file".to_owned(),
        kind: crate::frecency::EntryKind::Open,
        ts: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
        clock: 0,
        keyword: String::new(),
    };
    #[cfg(not(test))]
    if let Err(e) = crate::frecency::flush_visits(std::slice::from_ref(&record)) {
        eprintln!("rvifm: 实时访问记录写入失败: {e}");
    }
    #[cfg(test)]
    let _ = &record;
}
