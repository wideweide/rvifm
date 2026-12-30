//! PVIEW：METADATA 态元数据面板（VIEW-CONTRACT §9）。
//!
//! 只做 `stat` 与路径字符串处理——**不读文件内容、不调外部工具、不写生成缓存**。
//! 纯函数与渲染入口分离，便于单测覆盖折行/截断/字段，且不依赖终端。

use super::*;

use unicode_width::UnicodeWidthStr;

const KEY_WIDTH: usize = 12;
const MAX_PATH_LINES: usize = 4;

fn width(s: &str) -> usize {
    s.width()
}

/// 超宽字符串从中间省略，保留头尾（头:尾 = 3:2）。
pub(crate) fn clip_middle(s: &str, max_width: usize) -> String {
    let w = width(s);
    if w <= max_width {
        return s.to_owned();
    }
    if max_width <= 1 {
        return "…".to_owned();
    }
    let tail_w = max_width / 3;
    let head_w = max_width - tail_w - 1; // 省略号占 1 列
    let mut head = String::new();
    let mut hw = 0;
    for ch in s.chars() {
        let cw = width(&ch.to_string());
        if hw + cw > head_w {
            break;
        }
        head.push(ch);
        hw += cw;
    }
    let mut tail = String::new();
    let mut tw = 0;
    for ch in s.chars().rev() {
        let cw = width(&ch.to_string());
        if tw + cw > tail_w {
            break;
        }
        tail.insert(0, ch);
        tw += cw;
    }
    format!("{head}…{tail}")
}

/// 单行截断：末尾加 `…`，不换行（避免面板高度抖动）。
fn clip_end(s: &str, max_width: usize) -> String {
    if width(s) <= max_width {
        return s.to_owned();
    }
    if max_width <= 1 {
        return "…".to_owned();
    }
    let mut out = String::new();
    let mut w = 0;
    for ch in s.chars() {
        let cw = width(&ch.to_string());
        if w + cw > max_width.saturating_sub(1) {
            break;
        }
        out.push(ch);
        w += cw;
    }
    out.push('…');
    out
}

/// 完整路径按 `/` 分段贪心折行；`/` 留在上一行末尾；续行不缩进。
/// 超过 4 行时对整条路径做中间省略并重新折行。
pub(crate) fn wrap_path(path: &Path, max_width: usize) -> Vec<String> {
    let full = normalize_path(path);
    if max_width == 0 {
        return Vec::new();
    }
    let mut lines = wrap_segments(&full, max_width);
    if lines.len() > MAX_PATH_LINES {
        lines = wrap_segments(&clip_middle(&full, max_width * MAX_PATH_LINES), max_width);
        // 极端窄窗仍超限则强截前 4 行。
        lines.truncate(MAX_PATH_LINES);
    }
    lines
}

fn normalize_path(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    if raw.starts_with('/') {
        raw
    } else {
        // 相对路径展开为绝对路径再显示，避免歧义（VIEW-CONTRACT §9.3）。
        std::env::current_dir()
            .map(|cwd| {
                let base = cwd.to_string_lossy().replace('\\', "/");
                format!("{}/{}", base.trim_end_matches('/'), raw)
            })
            .unwrap_or(raw)
    }
}

fn wrap_segments(full: &str, max_width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for seg in full.split_inclusive('/') {
        let seg_w = width(seg);
        if seg_w > max_width {
            // 单段超长（超长文件名）才在段内硬断。
            if !current.is_empty() {
                lines.push(std::mem::take(&mut current));
            }
            let mut rest = seg;
            while width(rest) > max_width {
                let mut cut = String::new();
                let mut cw = 0;
                for ch in rest.chars() {
                    let chw = width(&ch.to_string());
                    if cw + chw > max_width {
                        break;
                    }
                    cut.push(ch);
                    cw += chw;
                }
                if cut.is_empty() {
                    cut.push(rest.chars().next().unwrap_or('…'));
                }
                lines.push(cut.clone());
                rest = &rest[cut.len()..];
            }
            if !rest.is_empty() {
                current.push_str(rest);
            }
        } else if width(&current) + seg_w <= max_width {
            current.push_str(seg);
        } else {
            lines.push(std::mem::take(&mut current));
            current.push_str(seg);
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

fn mime_label(path: &Path, is_dir: bool) -> String {
    if is_dir {
        return "—".to_owned();
    }
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if ext.is_empty() {
        return "—".to_owned();
    }
    let kind = crate::preview::preview_kind(path);
    let group = match kind {
        crate::preview::PreviewKind::Image => "image",
        crate::preview::PreviewKind::Office | crate::preview::PreviewKind::Pdf => "application",
        crate::preview::PreviewKind::Archive => "application",
        crate::preview::PreviewKind::Directory => "inode",
        crate::preview::PreviewKind::Text => {
            if matches!(
                ext.as_str(),
                "rs" | "c" | "h" | "cpp" | "py" | "js" | "ts" | "go" | "java" | "sh" | "toml"
            ) {
                "text/x"
            } else {
                "text"
            }
        }
        crate::preview::PreviewKind::Unknown => "—",
    };
    format!("{group}/{ext}")
}

fn modified_label(meta: &std::fs::Metadata) -> String {
    let Ok(modified) = meta.modified() else {
        return "—".to_owned();
    };
    let Ok(dur) = modified.duration_since(std::time::UNIX_EPOCH) else {
        return "—".to_owned();
    };
    // 无外部 crate：用 Unix 秒偏移换算 civil date（只取年月日，足够元数据展示）。
    let days = (dur.as_secs() / 86_400) as i64;
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Howard Hinnant 的 civil_from_days（纯算术，无 crate、无 TZ 依赖）。
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    (y + if m <= 2 { 1 } else { 0 }, m, d)
}

fn field_line(key: &str, value: String, style: Style) -> Line<'static> {
    let pad = KEY_WIDTH.saturating_sub(width(key));
    Line::from(vec![
        Span::styled(
            format!("  {key}{}", " ".repeat(pad)),
            Style::default().fg(Color::DarkGray),
        ),
        Span::styled(value, style),
    ])
}

/// 条件路径区：`show_path=true` 时按 `/` 折行（≤4 行）+ 分隔线；与标题栏同源。
fn push_path_lines(out: &mut Vec<Line<'static>>, path: &Path, w: usize, show_path: bool) {
    if !show_path {
        return;
    }
    let path_lines = wrap_path(path, w);
    let last_idx = path_lines.len().saturating_sub(1);
    for (i, line) in path_lines.into_iter().enumerate() {
        let is_last = i == last_idx;
        if is_last && let Some(pos) = line.rfind('/') {
            out.push(Line::from(vec![
                Span::styled(
                    line[..=pos].to_owned(),
                    Style::default().fg(Color::DarkGray),
                ),
                Span::styled(
                    line[pos + 1..].to_owned(),
                    Style::default().fg(Color::White),
                ),
            ]));
            continue;
        }
        out.push(Line::from(Span::styled(
            line,
            Style::default().fg(if is_last {
                Color::White
            } else {
                Color::DarkGray
            }),
        )));
    }
    out.push(Line::from(Span::styled(
        "─".repeat(w),
        Style::default().fg(Color::DarkGray),
    )));
}

/// FIX-META-TAIL：元数据字段区尾部仅在存在执行中任务时显示 `▸ ⠋ <进度>`，
/// 无任务不显示该行（不再无条件输出 `▸ …` 静态占位）。
fn push_metadata_tail(out: &mut Vec<Line<'static>>, w: usize, tail: Option<String>) {
    out.push(Line::from(Span::styled(
        "─".repeat(w),
        Style::default().fg(Color::DarkGray),
    )));
    if let Some(text) = tail {
        out.push(Line::from(Span::styled(
            format!("  ▸ {text}"),
            Style::default().fg(Color::Cyan),
        )));
    }
}

/// 当前预览目标的执行中任务提示（盲文 + 具体进度），无任务返回 None。
fn active_task_tail(state: &crate::state::AppState, path: &Path) -> Option<String> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy())
        .unwrap_or_default();
    if crate::archive::needs_index_badge(&name)
        && let Some(msg) = crate::archive::indexing_hint(path)
    {
        let spin = if state.config.ui.animations && std::env::var_os("NO_COLOR").is_none() {
            crate::app::preview::braille_spinner(crate::app::render::anim_elapsed_ms())
        } else {
            "[⋯]"
        };
        return Some(format!("{spin} {msg}"));
    }
    let active = state
        .active_tab()
        .viewer_pending
        .as_ref()
        .is_some_and(|(p, _)| p == path)
        || state.special_pending.as_deref() == Some(path)
        || state
            .pdf_page_pending
            .as_ref()
            .is_some_and(|(p, _)| p == path);
    active.then(|| crate::app::preview::preview_loading_label(state, ""))
}

/// FIX-META-TAIL：允许调用方注入尾部任务提示。
pub(crate) fn metadata_lines_with_tail(
    path: &Path,
    pane_width: u16,
    show_path: bool,
    tail: Option<String>,
) -> Vec<Line<'static>> {
    metadata_lines_with_path_inner(path, pane_width, show_path, tail)
}

/// UX-FIX-1218：`show_path=false` 时省略路径段（预览标题栏已完整显示路径）；
/// 首行不再显示 basename/徽标，直接进入路径（可选）与字段区。
pub(crate) fn metadata_lines_with_path(
    path: &Path,
    pane_width: u16,
    show_path: bool,
) -> Vec<Line<'static>> {
    metadata_lines_with_path_inner(path, pane_width, show_path, None)
}

fn metadata_lines_with_path_inner(
    path: &Path,
    pane_width: u16,
    show_path: bool,
    tail: Option<String>,
) -> Vec<Line<'static>> {
    let w = (pane_width.max(8) as usize).saturating_sub(4).max(8);
    let meta = std::fs::metadata(path).ok();
    let mut out = Vec::new();
    push_path_lines(&mut out, path, w, show_path);

    // 字段区：只 stat，不探测内容。
    let value_style = Style::default().fg(Color::White);
    match meta.as_ref() {
        Some(m) => {
            out.push(field_line(
                "Size",
                clip_end(
                    &crate::tab::format_size(m.len()),
                    w.saturating_sub(KEY_WIDTH + 2),
                ),
                Style::default().fg(Color::Cyan),
            ));
            out.push(field_line(
                "Modified",
                modified_label(m),
                Style::default().fg(Color::Yellow),
            ));
            let perm = crate::tab::perm_string(m);
            let exec = perm != "ro" && perm.bytes().any(|b| matches!(b, b'1' | b'3' | b'5' | b'7'));
            out.push(field_line(
                "Permissions",
                perm,
                if exec {
                    Style::default().fg(Color::Green)
                } else {
                    value_style
                },
            ));
            let owner = crate::tab::owner_name(path);
            out.push(field_line(
                "Owner",
                if owner.is_empty() {
                    "—".to_owned()
                } else {
                    owner
                },
                value_style,
            ));
            out.push(field_line(
                "MIME",
                clip_end(
                    &mime_label(path, m.is_dir()),
                    w.saturating_sub(KEY_WIDTH + 2),
                ),
                value_style,
            ));
        }
        None => {
            out.push(field_line("Size", "—".to_owned(), value_style));
            out.push(field_line("Modified", "—".to_owned(), value_style));
            out.push(field_line("Permissions", "—".to_owned(), value_style));
            out.push(field_line("Owner", "—".to_owned(), value_style));
            out.push(field_line("MIME", "—".to_owned(), value_style));
        }
    }
    // 尾部摘要占位：行数/尺寸等需读文件头的信息留到 LOADING 态回填。
    push_metadata_tail(&mut out, w, tail);
    out
}

/// DOCKER-PREVIEW-ALIGN：远端/归档临时副本等待期的元数据面板。字段只来自父目录
/// 已加载的 `FileItem`（size/mtime/perm/MIME），不访问远端、不读文件内容；与
/// `render_metadata_panel` 共用三段布局与配色，逻辑路径 `path` 为预览标题同源 key。
pub(crate) fn render_entry_metadata_panel(
    frame: &mut Frame,
    path: &str,
    item: Option<&crate::tab::FileItem>,
    area: ratatui::layout::Rect,
    show_path: bool,
) {
    let w = (area.width.max(8) as usize).saturating_sub(4).max(8);
    let logical = Path::new(path);
    let mut out = Vec::new();
    push_path_lines(&mut out, logical, w, show_path);
    let value_style = Style::default().fg(Color::White);
    let is_dir = item.is_some_and(|i| i.is_dir);
    out.push(field_line(
        "Size",
        item.map(|i| {
            clip_end(
                &crate::tab::format_size(i.size),
                w.saturating_sub(KEY_WIDTH + 2),
            )
        })
        .unwrap_or_else(|| "—".to_owned()),
        Style::default().fg(Color::Cyan),
    ));
    let modified = item
        .filter(|i| i.mtime != 0)
        .map(|i| {
            let days = (i.mtime / 86_400) as i64;
            let (year, month, day) = civil_from_days(days);
            format!("{year:04}-{month:02}-{day:02}")
        })
        .unwrap_or_else(|| "—".to_owned());
    out.push(field_line(
        "Modified",
        modified,
        Style::default().fg(Color::Yellow),
    ));
    let perm = item
        .map(|i| i.perm.as_str())
        .filter(|p| !p.is_empty())
        .unwrap_or("—");
    let exec =
        perm != "—" && perm != "ro" && perm.bytes().any(|b| matches!(b, b'1' | b'3' | b'5' | b'7'));
    out.push(field_line(
        "Permissions",
        perm.to_owned(),
        if exec {
            Style::default().fg(Color::Green)
        } else {
            value_style
        },
    ));
    out.push(field_line("Owner", "—".to_owned(), value_style));
    out.push(field_line(
        "MIME",
        clip_end(
            &mime_label(logical, is_dir),
            w.saturating_sub(KEY_WIDTH + 2),
        ),
        value_style,
    ));
    push_metadata_tail(&mut out, w, None);
    frame.render_widget(Paragraph::new(out), area);
}

/// 在预览区渲染元数据面板。
pub(crate) fn render_metadata_panel(
    frame: &mut Frame,
    state: &AppState,
    path: &Path,
    area: ratatui::layout::Rect,
    show_path: bool,
) {
    let _ = show_path; // FIX-PDF-FIRST-FRAME：路径只在标题栏显示，元数据区统一不重复
    let tail = active_task_tail(state, path);
    let lines = metadata_lines_with_tail(path, area.width, false, tail);
    frame.render_widget(Paragraph::new(lines), area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn pview_clip_middle_keeps_head_and_tail() {
        let s = "src/components/preview/renderer.rs";
        let out = clip_middle(s, 12);
        assert!(out.contains('…'));
        assert!(out.starts_with("src/") || out.starts_with("src"));
        assert!(out.ends_with("r.rs") || out.ends_with(".rs"));
        assert!(width(&out) <= 12);
    }

    #[test]
    fn pview_wrap_path_breaks_at_separator_and_caps_four_lines() {
        let p = Path::new("/home/dlt/projects/webapp/src/features/auth/components/UserProfile.rs");
        let lines = wrap_path(p, 20);
        assert!(!lines.is_empty());
        assert!(lines.len() <= MAX_PATH_LINES);
        let joined = lines.join("");
        assert!(joined.contains("UserProfile.rs") || joined.contains("…"));
        // `/` 留在上一行末尾，续行不缩进。
        for line in &lines {
            assert!(!line.starts_with(' '));
        }
    }

    #[test]
    fn pview_metadata_lines_are_stat_only_and_fixed_fields() {
        let p = Path::new("Cargo.toml");
        let lines = metadata_lines_with_path(p, 60, false);
        let text: Vec<String> = lines
            .iter()
            .map(|l| {
                l.spans
                    .iter()
                    .map(|s| s.content.as_ref())
                    .collect::<String>()
            })
            .collect();
        assert!(
            !text
                .iter()
                .any(|l| l.contains("[FILE]") && l.contains("Cargo.toml"))
        );
        assert!(text[0].contains("Size"), "首行直接字段区: {text:?}");
        assert!(text.iter().any(|l| l.contains("Size")));
        assert!(text.iter().any(|l| l.contains("Modified")));
        assert!(text.iter().any(|l| l.contains("Permissions")));
        assert!(text.iter().any(|l| l.contains("Owner")));
        assert!(text.iter().any(|l| l.contains("MIME")));
        // FIX-META-TAIL：无执行中任务时不显示 ▸ … 尾部占位
        assert!(!text.iter().any(|l| l.contains("▸ …")));
        assert!(!text.iter().any(|l| l.contains("加载中")));
    }

    #[cfg(unix)]
    #[test]
    fn ux_fix_1218_metadata_owner_uses_real_user() {
        let owner = crate::tab::owner_name(Path::new("Cargo.toml"));
        assert!(!owner.is_empty(), "Unix 属主应可解析（用户名或 uid）");
        let lines = metadata_lines_with_path(Path::new("Cargo.toml"), 60, false);
        let owner_line: String = lines
            .iter()
            .find(|l| {
                l.spans
                    .iter()
                    .map(|s| s.content.as_ref())
                    .collect::<String>()
                    .contains("Owner")
            })
            .map(|l| l.spans.iter().map(|s| s.content.as_ref()).collect())
            .expect("Owner 行");
        assert!(
            owner_line.contains(&owner),
            "Owner 应显示实际属主 {owner:?}，实际: {owner_line}"
        );
    }

    #[test]
    fn pview_metadata_missing_file_does_not_panic() {
        let lines =
            metadata_lines_with_path(Path::new("/definitely/not/here/rvifm-pview.rs"), 40, true);
        assert!(!lines.is_empty());
        let first: String = lines[0].spans.iter().map(|s| s.content.as_ref()).collect();
        assert!(first.contains("rvifm-pview.rs"));
        let lines2 =
            metadata_lines_with_path(Path::new("/definitely/not/here/rvifm-pview.rs"), 40, false);
        let first2: String = lines2[0].spans.iter().map(|s| s.content.as_ref()).collect();
        assert!(
            !first2.contains("rvifm-pview.rs"),
            "show_path=false 不显示路径"
        );
    }
}
