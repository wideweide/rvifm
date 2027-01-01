//! 语法高亮（M21-E3）：syntect 5（fancy-regex 纯 Rust 后端，无 onig C 依赖）。
//!
//! 预览查看器按**可见行**逐行解析；跨行状态随视口推进尽力而为。语法按
//! 扩展名 → 首行 shebang 链查找（M83：扩展名优先，避免 `.md` 被首行正则
//! 误判），未命中返回 `None` 由调用方降级纯文本。主题随 opaline 明暗对齐。
//!
//! 消费方：TUI 查看器与 `rvifm pick` 预览同源；查询子串以黄底**叠加**在
//! 语法着色之上（M83，不再互斥）。

use std::path::Path;
use std::sync::OnceLock;

use ratatui::style::{Color as RtColor, Modifier as RtModifier, Style as RtStyle};
use syntect::easy::HighlightLines;
use syntect::highlighting::{FontStyle, HighlightState, Theme, ThemeSet};
use syntect::parsing::{ParseState, SyntaxDefinition, SyntaxReference, SyntaxSet};

/// FIX-SYNTAX-STATE-CACHE：可克隆的 syntect 解析/着色状态，用于跨帧增量恢复。
pub type SyntaxState = (HighlightState, ParseState);

/// TOML-HL-1：syntect 5.3 默认语法集不含 TOML；内嵌原创建议语法（零新依赖、
/// 不读外部文件），在进程级 SyntaxSet 初始化时合并，TUI/pick 同源生效。
const TOML_SYNTAX: &str = include_str!("../assets/syntaxes/TOML.sublime-syntax");

static SYNTAX: OnceLock<SyntaxSet> = OnceLock::new();
static THEMES: OnceLock<ThemeSet> = OnceLock::new();

fn syntax_set() -> &'static SyntaxSet {
    SYNTAX.get_or_init(|| {
        let mut builder = SyntaxSet::load_defaults_newlines().into_builder();
        // lines_include_newline=true 与 Highlighter::highlight_line 补 `\n` 的口径一致；
        // 解析失败时仅缺 TOML 语法，其余默认语法不受影响。
        if let Ok(toml) = SyntaxDefinition::load_from_str(TOML_SYNTAX, true, Some("TOML")) {
            builder.add(toml);
        }
        builder.build()
    })
}

fn theme_set() -> &'static ThemeSet {
    THEMES.get_or_init(ThemeSet::load_defaults)
}

/// 主题随 opaline 明暗对齐（内置默认主题集；空集不可达——load_defaults
/// 恒含 base16-ocean 系列）。AUDIT-8：去 expect——理论不可达（空集）
/// 兜底为泄漏的空主题（无着色，不 panic）。
fn theme(dark: bool) -> &'static Theme {
    let ts = theme_set();
    ts.themes
        .get(if dark {
            "base16-ocean.dark"
        } else {
            "base16-ocean.light"
        })
        .or_else(|| ts.themes.values().next())
        .unwrap_or_else(|| {
            // 空主题集兜底：无着色的空主题（泄漏一次，进程级静态）。
            Box::leak(Box::new(Theme {
                name: None,
                author: None,
                settings: syntect::highlighting::ThemeSettings::default(),
                scopes: Vec::new(),
            }))
        })
}

/// 查找语法：M83 扩展名优先（`.md`/`.sh` 等不会被首行正则误判），
/// 首行 shebang 兜底（`.txt` 脚本等无扩展名场景）；未命中 None。
fn find_syntax(path: &Path, first_line: &str) -> Option<&'static SyntaxReference> {
    let ss = syntax_set();
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();
    let by_ext = ss.find_syntax_by_extension(&ext);
    // `.txt` 等映射到 Plain Text 时仍让 shebang 推断生效。
    if by_ext.is_some_and(|s| s.name != "Plain Text") {
        return by_ext;
    }
    ss.find_syntax_by_first_line(first_line).or(by_ext)
}

/// 逐行高亮器（每帧新建；无语法时 `for_path` 返回 None → 调用方纯文本）。
pub struct Highlighter {
    hl: HighlightLines<'static>,
}

impl Highlighter {
    /// 按路径推断语法并创建高亮器；推断失败返回 None（纯文本降级）。
    pub fn for_path(path: &Path, first_line: &str, dark: bool) -> Option<Self> {
        let syntax = find_syntax(path, first_line)?;
        Some(Self {
            hl: HighlightLines::new(syntax, theme(dark)),
        })
    }

    /// FIX-SYNTAX-STATE-CACHE：从缓存的跨行解析状态恢复高亮器（无语法时 None）。
    pub fn for_path_with_state(
        path: &Path,
        first_line: &str,
        dark: bool,
        state: SyntaxState,
    ) -> Option<Self> {
        find_syntax(path, first_line)?;
        Some(Self {
            hl: HighlightLines::from_state(theme(dark), state.0, state.1),
        })
    }

    /// FIX-SYNTAX-STATE-CACHE：导出当前状态供下帧复用。
    pub fn into_state(self) -> SyntaxState {
        self.hl.state()
    }

    /// 高亮一行 → (片段文本, ratatui Style) 列表。行内容不含行尾换行
    /// （内部补 `\n` 解析并从末片段裁掉）；跨行状态由内部逐行推进。
    pub fn highlight_line(&mut self, line: &str) -> Vec<(String, RtStyle)> {
        let ss = syntax_set();
        let owned = format!("{line}\n");
        // fancy-regex 后端解析失败 → 空列表（调用方降级纯文本行）。
        let Ok(regions) = self.hl.highlight_line(&owned, ss) else {
            return Vec::new();
        };
        regions
            .into_iter()
            .filter_map(|(style, text)| {
                let text = text.trim_end_matches('\n');
                if text.is_empty() {
                    return None;
                }
                Some((text.to_owned(), to_rt_style(style)))
            })
            .collect()
    }
}

/// MSGLOG-UX-1：操作日志专用逐行高亮（时间 `[HH:MM:SS]`、级别
/// `[INFO]`/`[ERR ]`/`[PROG]`、成功/失败/撤销关键字），不依赖 syntect 扩展名。
/// 返回 `(片段文本, Style)`，供共享 `render_text_viewer_lines` 直接消费。
pub fn log_line_spans(line: &str, dark: bool) -> Vec<(String, RtStyle)> {
    use RtColor::{Blue, Cyan, Green, LightRed, Red, Yellow};
    let ts_style = RtStyle::new().fg(if dark { Cyan } else { Blue });
    let info_style = RtStyle::new().fg(Green).add_modifier(RtModifier::BOLD);
    let err_style = RtStyle::new()
        .fg(if dark { LightRed } else { Red })
        .add_modifier(RtModifier::BOLD);
    let prog_style = RtStyle::new().fg(Yellow).add_modifier(RtModifier::BOLD);
    let ok_style = RtStyle::new().fg(if dark { Green } else { Blue });
    let warn_style = RtStyle::new().fg(Yellow);

    let mut styles = vec![RtStyle::default(); line.len()];
    let mut paint = |start: usize, end: usize, style: RtStyle| {
        if start < end && end <= styles.len() {
            for s in &mut styles[start..end] {
                *s = style;
            }
        }
    };
    // 行首 `[HH:MM:SS]` 时间戳。
    if let Some(rest) = line.strip_prefix('[')
        && let Some(end) = rest.find(']')
        && end == 8
        && rest[..end]
            .bytes()
            .enumerate()
            .all(|(i, b)| b.is_ascii_digit() || (i == 2 || i == 5) && b == b':')
    {
        paint(0, end + 2, ts_style);
    }
    for (tag, style) in [
        ("[INFO]", info_style),
        ("[ERR ]", err_style),
        ("[PROG]", prog_style),
    ] {
        if let Some(pos) = line.find(tag) {
            paint(pos, pos + tag.len(), style);
        }
    }
    for (kw, style) in [
        ("失败", err_style),
        ("错误", err_style),
        ("不支持", err_style),
        ("未知", err_style),
        ("只读", warn_style),
        ("仅导航", warn_style),
        ("已删除", ok_style),
        ("已撤销", ok_style),
        ("已复制", ok_style),
        ("已排序", ok_style),
        ("已完成", ok_style),
        ("u 撤销", warn_style),
        ("后台", warn_style),
        ("补齐", warn_style),
    ] {
        for (pos, _) in line.match_indices(kw) {
            paint(pos, pos + kw.len(), style);
        }
    }
    // 合并同色连续字节区间（匹配边界均为完整 UTF-8 字符）。
    let mut out: Vec<(String, RtStyle)> = Vec::new();
    let mut start = 0;
    for i in 1..=styles.len() {
        if i == styles.len() || styles[i] != styles[start] {
            out.push((line[start..i].to_owned(), styles[start]));
            start = i;
        }
    }
    out
}

/// 共享文本高亮入口：路径推断语法 → 逐行着色，供 TUI 查看器与 `rvifm pick`
/// 预览共用（避免 pick 出现"有预览但无语法高亮"的分叉）。无语法返回 None。
pub fn styled_lines(
    path: &Path,
    lines: &[String],
    dark: bool,
) -> Option<Vec<ratatui::text::Line<'static>>> {
    let first = lines.first().map(String::as_str).unwrap_or("");
    let mut highlighter = Highlighter::for_path(path, first, dark)?;
    Some(
        lines
            .iter()
            .map(|line| {
                let spans: Vec<_> = highlighter
                    .highlight_line(line)
                    .into_iter()
                    .map(|(text, style)| ratatui::text::Span::styled(text, style))
                    .collect();
                ratatui::text::Line::from(spans)
            })
            .collect(),
    )
}

/// syntect Style → ratatui Style（fg 着色 + 粗体/斜体）。
fn to_rt_style(style: syntect::highlighting::Style) -> RtStyle {
    let c = style.foreground;
    let mut rt = RtStyle::new().fg(RtColor::Rgb(c.r, c.g, c.b));
    if style.font_style.contains(FontStyle::BOLD) {
        rt = rt.add_modifier(RtModifier::BOLD);
    }
    if style.font_style.contains(FontStyle::ITALIC) {
        rt = rt.add_modifier(RtModifier::ITALIC);
    }
    rt
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_syntax_by_extension_and_shebang() {
        // .rs 按扩展名命中；.txt 首行 shebang 推断为 shell；纯文本降级。
        assert!(find_syntax(Path::new("a/main.rs"), "").is_some(), "rs 命中");
        let py = find_syntax(Path::new("a/script.py"), "").unwrap();
        let sh = find_syntax(Path::new("a/notes.txt"), "#!/bin/sh\necho hello").unwrap();
        assert_ne!(py.name, sh.name, "shebang 推断与扩展名推断不同源");
        assert!(find_syntax(Path::new("a/data.bincode"), "randombytes").is_none());
    }

    #[test]
    fn highlight_line_colors_rust_tokens() {
        let mut hl = Highlighter::for_path(Path::new("m.rs"), "fn main() {}", true).unwrap();
        let spans = hl.highlight_line("fn main() { let x = 1; }");
        assert!(!spans.is_empty(), "产生着色片段");
        // 至少一个片段带非默认前景色（Rust 关键字/函数着色）。
        assert!(
            spans
                .iter()
                .any(|(_, s)| matches!(s.fg, Some(RtColor::Rgb(_, _, _)))),
            "存在 RGB 着色片段"
        );
        // 拼接还原原文（无换行残留）。
        let joined: String = spans.iter().map(|(t, _)| t.as_str()).collect();
        assert_eq!(joined, "fn main() { let x = 1; }");
    }

    #[test]
    fn m591_shared_styled_lines_for_pick_and_tui() {
        // M59-1：pick 与 TUI 共享的着色入口返回 ratatui 行（非纯文本）。
        let lines = vec!["fn main() {".to_owned(), "}".to_owned()];
        let styled = styled_lines(Path::new("demo.rs"), &lines, true).expect("rust 语法应命中");
        assert_eq!(styled.len(), 2);
        let text: String = styled[0].spans.iter().map(|s| s.content.as_ref()).collect();
        assert_eq!(text, "fn main() {");
    }

    #[test]
    fn highlight_line_multiline_state_progresses() {
        // 块注释跨行：状态随行推进，注释行整体着色。
        let mut hl = Highlighter::for_path(Path::new("m.rs"), "// x", true).unwrap();
        let spans = hl.highlight_line("/* start");
        assert!(!spans.is_empty());
        let spans = hl.highlight_line("end */ fn a() {}");
        assert!(!spans.is_empty());
    }

    #[test]
    fn toml_hl_syntax_registered_and_colors_tokens() {
        for name in ["config.toml", "keymap.example.toml", "data.tml"] {
            let syn = find_syntax(Path::new(name), "")
                .unwrap_or_else(|| panic!("{name} 应命中 TOML 语法，不降级纯文本"));
            assert_eq!(syn.name, "TOML");
            assert!(syn.file_extensions.iter().any(|e| e == "toml"));
        }

        let lines = vec![
            "# 配置文件".to_owned(),
            "[ui]".to_owned(),
            "[[tabs]]".to_owned(),
            "language = \"en-US\"".to_owned(),
            "enabled = true".to_owned(),
            "timeout = 500".to_owned(),
            "ratio = 0.25".to_owned(),
            "when = 2026-12-31T12:00:00Z".to_owned(),
            "list = [1, 2]".to_owned(),
            "desc = 'literal'".to_owned(),
            "block = \"\"\"".to_owned(),
            "multi line".to_owned(),
            "\"\"\"".to_owned(),
            "after = 42".to_owned(),
        ];
        let styled =
            styled_lines(Path::new("config.toml"), &lines, true).expect("TOML 着色入口应返回 Some");
        assert_eq!(styled.len(), lines.len());
        // 拼接还原原文（无换行残留、无丢字）。
        for (row, original) in styled.iter().zip(&lines) {
            let text: String = row.spans.iter().map(|s| s.content.as_ref()).collect();
            assert_eq!(text, *original);
        }
        let fg = |line: usize, token: &str| {
            styled[line]
                .spans
                .iter()
                .find(|s| s.content == token)
                .and_then(|s| s.style.fg)
                .unwrap_or_else(|| panic!("第 {line} 行应含片段 {token:?}"))
        };
        let comment = fg(0, "# 配置文件");
        let section = fg(1, "ui");
        let key = fg(3, "language");
        let string = fg(3, "en-US");
        let boolean = fg(4, "true");
        let number = fg(5, "500");
        let date = fg(7, "2026-12-31T12:00:00Z");
        assert_ne!(comment, key, "注释与键名应不同色");
        assert_ne!(section, key, "表头与键名应不同色");
        assert_ne!(key, string, "键名与字符串应不同色");
        assert_ne!(string, boolean, "字符串与布尔应不同色");
        assert_eq!(boolean, number, "布尔/数字同为常量色");
        assert_eq!(date, number, "日期时间同为常量色");
        // 多行字符串结束后上下文正常退出，后续键仍着色（不泄漏）。
        assert_eq!(fg(13, "after"), key);
        assert_eq!(fg(13, "42"), number);
        // 明暗主题均可用（不 panic、仍产生多色）。
        let light = styled_lines(Path::new("config.toml"), &lines, false).expect("浅色主题命中");
        let light_colors: std::collections::HashSet<_> = light
            .iter()
            .flat_map(|row| row.spans.iter())
            .filter_map(|s| s.style.fg)
            .collect();
        assert!(light_colors.len() >= 4, "浅色主题下也应多色着色");
    }

    #[test]
    fn log_line_spans_colors_timestamp_level_and_keywords() {
        let spans = log_line_spans("[12:34:56] [INFO] 已删除 t.log（u 撤销）", true);
        assert_eq!(
            spans.iter().map(|(t, _)| t.as_str()).collect::<String>(),
            "[12:34:56] [INFO] 已删除 t.log（u 撤销）"
        );
        let style_of = |needle: &str| {
            spans
                .iter()
                .find(|(t, _)| t == needle)
                .map(|(_, s)| *s)
                .unwrap_or_default()
        };
        assert_ne!(style_of("[12:34:56]"), style_of(" "));
        assert_ne!(style_of("[INFO]"), style_of(" "));
        assert_ne!(style_of("已删除"), style_of(" t.log（"));
        assert_ne!(style_of("u 撤销"), style_of(" "));
        let err = log_line_spans("[12:34:57] [ERR ] 删除失败: x", true);
        assert!(err.iter().any(|(t, s)| t == "失败" && s.fg.is_some()));
    }
}
