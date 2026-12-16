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

fn badge(path: &Path, meta: Option<&std::fs::Metadata>) -> (&'static str, Style) {
    let is_dir = meta.map(|m| m.is_dir()).unwrap_or_else(|| path.is_dir());
    if is_dir {
        (
            "[DIR]",
            Style::default()
                .fg(Color::Blue)
                .add_modifier(Modifier::BOLD),
        )
    } else if meta.is_none() {
        ("[—]", Style::default().fg(Color::DarkGray))
    } else {
        ("[FILE]", Style::default().fg(Color::DarkGray))
    }
}

fn mime_label(path: &Path, meta: &std::fs::Metadata) -> String {
    if meta.is_dir() {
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

/// 生成元数据面板行（纯函数，便于测试；不触碰 Frame）。
pub(crate) fn metadata_lines(path: &Path, pane_width: u16) -> Vec<Line<'static>> {
    let w = (pane_width.max(8) as usize).saturating_sub(4).max(8);
    let meta = std::fs::metadata(path).ok();
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    let (badge_text, badge_style) = badge(path, meta.as_ref());
    let mut out = Vec::new();

    // 头部：basename（超宽中间省略）+ 徽标。
    let name_max = w.saturating_sub(width(badge_text) + 1);
    out.push(Line::from(vec![
        Span::styled(
            clip_middle(&name, name_max),
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
        Span::styled(badge_text, badge_style),
    ]));
    out.push(Line::from(Span::styled(
        "─".repeat(w),
        Style::default().fg(Color::DarkGray),
    )));

    // 路径区：完整路径按 / 折行，暗色目录 + 亮色末段目标。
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
            // Owner：无跨平台 API，统一显示 `—`（Unix 精确 owner 为后续增强）。
            out.push(field_line("Owner", "—".to_owned(), value_style));
            out.push(field_line(
                "MIME",
                clip_end(&mime_label(path, m), w.saturating_sub(KEY_WIDTH + 2)),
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
    out.push(Line::from(Span::styled(
        "─".repeat(w),
        Style::default().fg(Color::DarkGray),
    )));
    // 尾部摘要占位：行数/尺寸等需读文件头的信息留到 LOADING 态回填。
    out.push(Line::from(Span::styled(
        "  ▸ …",
        Style::default().fg(Color::DarkGray),
    )));
    out
}

/// 在预览区渲染元数据面板。
pub(crate) fn render_metadata_panel(
    frame: &mut Frame,
    _state: &AppState,
    path: &Path,
    area: ratatui::layout::Rect,
) {
    let lines = metadata_lines(path, area.width);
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
        let lines = metadata_lines(p, 60);
        let text: Vec<String> = lines
            .iter()
            .map(|l| {
                l.spans
                    .iter()
                    .map(|s| s.content.as_ref())
                    .collect::<String>()
            })
            .collect();
        assert!(text[0].contains("Cargo.toml") && text[0].contains("[FILE]"));
        assert!(text.iter().any(|l| l.contains("Size")));
        assert!(text.iter().any(|l| l.contains("Modified")));
        assert!(text.iter().any(|l| l.contains("Permissions")));
        assert!(text.iter().any(|l| l.contains("Owner")));
        assert!(text.iter().any(|l| l.contains("MIME")));
        assert!(text.iter().any(|l| l.contains("▸ …")));
        assert!(!text.iter().any(|l| l.contains("加载中")));
    }

    #[test]
    fn pview_metadata_missing_file_does_not_panic() {
        let lines = metadata_lines(Path::new("/definitely/not/here/rvifm-pview.rs"), 40);
        assert!(!lines.is_empty());
        let first: String = lines[0].spans.iter().map(|s| s.content.as_ref()).collect();
        assert!(first.contains("rvifm-pview.rs"));
    }
}
