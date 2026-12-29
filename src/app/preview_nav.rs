//! M121：预览区 Vim Normal 模式共享组件。
//!
//! `:view` 与 frecency 预览共用本模块的键位、选区与状态计数逻辑，避免
//! 两套并行实现。调用方只提供可变字段借用与当前预览行文本。

use ratatui::crossterm::event::KeyCode;

/// 预览键位结果（不携带文件操作语义）。
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum PreviewOutcome {
    Continue,
    /// Tab：焦点回列表（预览保持开启）。
    BackToList,
    /// w/Esc/q：关闭预览（焦点回列表）。
    Close,
    /// `/`：进入搜索输入。
    Search,
    /// VIEW-LINE：`:` 进入行号输入态或输入中（携带当前缓冲，供状态栏提示）。
    GotoLineInput(String),
    /// VIEW-LINE：`Enter` 提交行号；`clamped=true` 表示 N 超出总行数、已跳末行。
    GotoLine {
        n: usize,
        clamped: bool,
    },
    /// VIEW-LINE：`Esc` 或空/非法输入取消行号输入。
    GotoLineCancel,
    /// yy / v+y：复制文本（已组装好内容）。
    Copy(String),
}

/// 预览区可变状态借用（两个预览实现都映射到这里）。
pub(crate) struct PreviewNav<'a> {
    pub scroll: &'a mut usize,
    pub line_count: usize,
    pub query: &'a mut Option<String>,
    pub match_index: &'a mut usize,
    pub visual: &'a mut Option<usize>,
    pub y_pending: &'a mut bool,
    pub g_pending: &'a mut Option<usize>,
    pub z_pending: &'a mut bool,
    pub zoom: &'a mut bool,
    /// VIEW-LINE：`:N` 行号输入缓冲（调用方持有，查看区共享同一状态）。
    pub goto_line: &'a mut Option<String>,
}

impl<'a> PreviewNav<'a> {
    /// 大小写敏感匹配（搜空串 = 无匹配）。
    pub fn matches(&self, lines: &[String]) -> Vec<usize> {
        let Some(q) = self.query.as_ref() else {
            return Vec::new();
        };
        if q.is_empty() {
            return Vec::new();
        }
        let needle = q.to_lowercase();
        lines
            .iter()
            .enumerate()
            .filter(|(_, line)| line.to_lowercase().contains(&needle))
            .map(|(i, _)| i)
            .collect()
    }

    /// 当前行（滚动位置即光标；visual 仅作选区锚点）。
    pub fn current_index(&self) -> usize {
        *self.scroll
    }

    pub fn selection_range(&self, lines_len: usize) -> (usize, usize) {
        let a = self.current_index().min(lines_len.saturating_sub(1));
        match *self.visual {
            Some(anchor) => (
                anchor.min(lines_len.saturating_sub(1)),
                a.max(anchor.min(lines_len.saturating_sub(1))),
            ),
            None => (a, a),
        }
    }

    /// yy = 当前行；v/V 选区 = 锚点到当前行。
    pub fn copy_text(&self, lines: &[String]) -> String {
        let (lo, hi) = self.selection_range(lines.len());
        (lo..=hi.min(lines.len().saturating_sub(1)))
            .filter_map(|i| lines.get(i))
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// 共享键位处理。`count` 为数字前缀（如 `5j` 的 5）。
    pub fn handle_key(
        &mut self,
        code: KeyCode,
        ctrl: bool,
        count: Option<usize>,
        viewport_h: usize,
        lines: &[String],
    ) -> PreviewOutcome {
        let n = count.unwrap_or(1).max(1);
        let half = (viewport_h / 2).max(1);
        // 行数未知（0）时不钳制，保持既有预览滚动语义。
        let max = if self.line_count == 0 {
            usize::MAX
        } else {
            self.line_count - 1
        };
        // VIEW-LINE：行号输入态吞掉所有按键，不落到普通查看区导航/命令模式。
        if self.goto_line.is_some() {
            *self.g_pending = None;
            *self.z_pending = false;
            *self.y_pending = false;
            let mut buf = self.goto_line.clone().unwrap_or_default();
            match code {
                KeyCode::Esc => {
                    *self.goto_line = None;
                    return PreviewOutcome::GotoLineCancel;
                }
                KeyCode::Enter => {
                    *self.goto_line = None;
                    let Some(n) = buf.parse::<usize>().ok().filter(|n| *n > 0) else {
                        return PreviewOutcome::GotoLineCancel;
                    };
                    let target = n - 1;
                    let clamped = self.line_count > 0 && target >= self.line_count;
                    if target <= max {
                        *self.scroll = target;
                    } else if self.line_count > 0 {
                        *self.scroll = self.line_count - 1;
                    }
                    return PreviewOutcome::GotoLine { n, clamped };
                }
                KeyCode::Backspace => {
                    buf.pop();
                }
                KeyCode::Char(c) if c.is_ascii_digit() && buf.len() < 7 => buf.push(c),
                _ => {}
            }
            *self.goto_line = Some(buf.clone());
            return PreviewOutcome::GotoLineInput(buf);
        }
        // CONFIRM-CTRL-MOD：未处理的 Ctrl+字符不落入普通预览按键（仅保留
        // Ctrl-d/u 半页）；避免 Ctrl-W 关闭预览、Ctrl-V 切选区等误触发。
        if ctrl && matches!(code, KeyCode::Char(c) if !matches!(c, 'd' | 'u')) {
            *self.g_pending = None;
            *self.z_pending = false;
            *self.y_pending = false;
            return PreviewOutcome::Continue;
        }
        match code {
            KeyCode::Tab => return PreviewOutcome::BackToList,
            KeyCode::Char('w') | KeyCode::Esc | KeyCode::Char('q') => {
                return PreviewOutcome::Close;
            }
            KeyCode::Char('/') => {
                *self.y_pending = false;
                return PreviewOutcome::Search;
            }
            KeyCode::Char(':') => {
                // VIEW-LINE：查看区的 `:` 是行号前缀，不是命令模式入口。
                *self.g_pending = None;
                *self.z_pending = false;
                *self.y_pending = false;
                *self.goto_line = Some(String::new());
                return PreviewOutcome::GotoLineInput(String::new());
            }
            KeyCode::Char('j') | KeyCode::Down => {
                *self.scroll = (*self.scroll).saturating_add(n).min(max);
            }
            KeyCode::Char('k') | KeyCode::Up => {
                *self.scroll = (*self.scroll).saturating_sub(n);
            }
            KeyCode::Char('d') if ctrl => {
                *self.scroll = (*self.scroll).saturating_add(half).min(max);
            }
            KeyCode::Char('u') if ctrl => {
                *self.scroll = (*self.scroll).saturating_sub(half);
            }
            KeyCode::Char('G') => {
                // LIST-CONTRACT §2.2：NG 跳第 N 行；无计数到底。
                *self.g_pending = None;
                *self.scroll = if count.is_some() {
                    (n - 1).min(max)
                } else {
                    self.line_count.saturating_sub(viewport_h.max(1))
                };
            }
            KeyCode::Char('g') => {
                // LIST-CONTRACT §2.2：Ngg 跳第 N 行（1-based）；无计数回顶部。
                if let Some(pending) = *self.g_pending {
                    *self.g_pending = None;
                    let target = if pending > 1 { pending } else { n };
                    *self.scroll = (target - 1).min(max);
                } else {
                    *self.g_pending = Some(n);
                }
            }
            // 带 guard 的 zz 必须在裸 z 之前（Rust match 按顺序匹配）。
            KeyCode::Char('z') if *self.z_pending => {
                // CONTRACT-5：zz → 视口居中（光标不动，scroll 调到视口中央）。
                // 目录列表里 ViewportCenter 语义是 cursor - h/2；预览语义相同。
                let half = (viewport_h / 2).max(1);
                if self.line_count == 0 {
                    // 行数未知时不动（保持既有语义）。
                } else {
                    let new_scroll = (*self.scroll).saturating_sub(half);
                    let max_scroll = self.line_count.saturating_sub(viewport_h.max(1));
                    *self.scroll = new_scroll.min(max_scroll);
                }
                *self.z_pending = false;
            }
            KeyCode::Char('z') => {
                *self.z_pending = true;
                *self.g_pending = None;
            }
            KeyCode::Char('M') if *self.z_pending => {
                *self.z_pending = false;
                *self.zoom = !*self.zoom;
            }
            KeyCode::Char('n') | KeyCode::Char('N') => {
                // FIX-CURSEARCH-VIEW：match_index 与各调用方的 match_line
                // 统一为「行号索引」，不再是 matches() 中的匹配序号。
                let m = self.matches(lines);
                let forward = code == KeyCode::Char('n');
                for _ in 0..n.max(1) {
                    if m.is_empty() {
                        break;
                    }
                    let cur = *self.match_index;
                    let pos = m.partition_point(|&line| line <= cur);
                    let target = if forward {
                        m[pos % m.len()]
                    } else if pos > 0 && m[pos - 1] < cur {
                        m[pos - 1]
                    } else if pos > 1 {
                        m[pos - 2]
                    } else {
                        m[m.len() - 1]
                    };
                    *self.match_index = target;
                    // FIX-PREVIEW-NAV-1：sticky 视口——目标已在视口内则不滚动，
                    // 视口外只做最小滚动（文本与 .md 查看器同源）。
                    let h = viewport_h.max(1);
                    if target < *self.scroll {
                        *self.scroll = target;
                    } else if target >= self.scroll.saturating_add(h) {
                        *self.scroll = target + 1 - h;
                    }
                }
            }
            KeyCode::Char('v') | KeyCode::Char('V') => {
                *self.visual = if self.visual.is_some() {
                    None
                } else {
                    Some(*self.scroll)
                };
                *self.y_pending = false;
            }
            KeyCode::Char('y') => {
                // 可视选择后单键 y 即复制选区；无选区时 yy 两键复制当前行。
                if self.visual.is_some() || *self.y_pending {
                    let text = self.copy_text(lines);
                    *self.y_pending = false;
                    *self.visual = None;
                    return PreviewOutcome::Copy(text);
                }
                *self.y_pending = true;
            }
            _ => {
                *self.g_pending = None;
                *self.z_pending = false;
                *self.y_pending = false;
            }
        }
        PreviewOutcome::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture {
        scroll: usize,
        line_count: usize,
        query: Option<String>,
        match_index: usize,
        visual: Option<usize>,
        y_pending: bool,
        g_pending: Option<usize>,
        z_pending: bool,
        zoom: bool,
        goto_line: Option<String>,
    }

    impl Fixture {
        fn new(lines: usize) -> Self {
            Self {
                scroll: 0,
                line_count: lines,
                query: None,
                match_index: 0,
                visual: None,
                y_pending: false,
                g_pending: None,
                z_pending: false,
                zoom: false,
                goto_line: None,
            }
        }
        fn nav(&mut self) -> PreviewNav<'_> {
            PreviewNav {
                scroll: &mut self.scroll,
                line_count: self.line_count,
                query: &mut self.query,
                match_index: &mut self.match_index,
                visual: &mut self.visual,
                y_pending: &mut self.y_pending,
                g_pending: &mut self.g_pending,
                z_pending: &mut self.z_pending,
                zoom: &mut self.zoom,
                goto_line: &mut self.goto_line,
            }
        }
    }

    #[test]
    fn confirm_ctrl_mod_preview_ctrl_letters_ignored() {
        let mut f = Fixture::new(20);
        let lines: Vec<String> = (0..20).map(|i| format!("line {i}")).collect();
        // Ctrl-W 不得关闭预览、Ctrl-V 不得切选区；Ctrl-D/U 半页仍生效。
        let out = f
            .nav()
            .handle_key(KeyCode::Char('w'), true, None, 10, &lines);
        assert_eq!(out, PreviewOutcome::Continue);
        let out = f
            .nav()
            .handle_key(KeyCode::Char('v'), true, None, 10, &lines);
        assert_eq!(out, PreviewOutcome::Continue);
        assert!(f.visual.is_none());
        f.nav()
            .handle_key(KeyCode::Char('d'), true, None, 10, &lines);
        assert_eq!(f.scroll, 5);
        f.nav()
            .handle_key(KeyCode::Char('u'), true, None, 10, &lines);
        assert_eq!(f.scroll, 0);
    }

    #[test]
    fn m121_preview_nav_count_and_sequences() {
        let mut f = Fixture::new(20);
        let lines: Vec<String> = (0..20).map(|i| format!("line {i}")).collect();
        let out = f
            .nav()
            .handle_key(KeyCode::Char('j'), false, Some(5), 10, &lines);
        assert_eq!(out, PreviewOutcome::Continue);
        assert_eq!(f.scroll, 5, "5j 下移 5 行");
        f.nav()
            .handle_key(KeyCode::Char('g'), false, None, 10, &lines);
        f.nav()
            .handle_key(KeyCode::Char('g'), false, None, 10, &lines);
        assert_eq!(f.scroll, 0, "gg 到顶");
        // LIST-CONTRACT §2.2：Ngg / NG 数字跳转。
        f.nav()
            .handle_key(KeyCode::Char('g'), false, Some(7), 10, &lines);
        f.nav()
            .handle_key(KeyCode::Char('g'), false, None, 10, &lines);
        assert_eq!(f.scroll, 6, "7gg 跳第 7 行");
        f.nav()
            .handle_key(KeyCode::Char('G'), false, Some(4), 10, &lines);
        assert_eq!(f.scroll, 3, "4G 跳第 4 行");
        f.nav()
            .handle_key(KeyCode::Char('z'), false, None, 10, &lines);
        f.nav()
            .handle_key(KeyCode::Char('M'), false, None, 10, &lines);
        assert!(f.zoom, "zM 切换最大化");
        // 先 zM 关掉，再验证 zz 不会切换（视口居中语义保留）。
        f.nav()
            .handle_key(KeyCode::Char('z'), false, None, 10, &lines);
        f.nav()
            .handle_key(KeyCode::Char('M'), false, None, 10, &lines);
        assert!(!f.zoom);
        f.nav()
            .handle_key(KeyCode::Char('z'), false, None, 10, &lines);
        f.nav()
            .handle_key(KeyCode::Char('z'), false, None, 10, &lines);
        assert!(!f.zoom, "zz 不触发最大化");
    }

    #[test]
    fn m121_preview_nav_search_and_yank() {
        let mut f = Fixture::new(4);
        let lines = vec![
            "one".to_owned(),
            "needle a".to_owned(),
            "two".to_owned(),
            "needle b".to_owned(),
        ];
        *f.nav().query = Some("needle".to_owned());
        f.nav()
            .handle_key(KeyCode::Char('n'), false, None, 4, &lines);
        assert_eq!(f.scroll, 0, "首个匹配已在视口内，不应滚动");
        assert_eq!(*f.nav().match_index, 1, "n 定位到首个匹配行号");
        f.nav()
            .handle_key(KeyCode::Char('n'), false, None, 4, &lines);
        assert_eq!(f.scroll, 0, "第二个匹配仍在视口内，不应滚动");
        assert_eq!(*f.nav().match_index, 3, "match_index 为行号索引");
        f.nav()
            .handle_key(KeyCode::Char('N'), false, None, 4, &lines);
        assert_eq!(f.scroll, 0, "回到第一个匹配仍在视口内，不应滚动");
        assert_eq!(*f.nav().match_index, 1, "N 回到第一个匹配行号");
        f.scroll = 1; // 视口定位到 "needle a" 行，验证 yy 复制当前视口行
        f.nav()
            .handle_key(KeyCode::Char('y'), false, None, 4, &lines);
        let out = f
            .nav()
            .handle_key(KeyCode::Char('y'), false, None, 4, &lines);
        match out {
            PreviewOutcome::Copy(text) => assert_eq!(text, "needle a"),
            other => panic!("expected Copy, got {other:?}"),
        }
        f.nav()
            .handle_key(KeyCode::Char('v'), false, None, 4, &lines);
        f.scroll = 2;
        let out = f
            .nav()
            .handle_key(KeyCode::Char('y'), false, None, 4, &lines);
        match out {
            PreviewOutcome::Copy(text) => assert_eq!(text, "needle a\ntwo"),
            other => panic!("expected Copy, got {other:?}"),
        }
    }

    #[test]
    fn viewline_goto_line_basic_and_out_of_range() {
        let mut f = Fixture::new(200);
        let lines: Vec<String> = (0..200).map(|i| format!("line {i}")).collect();
        // `:` 进入行号输入态，不触发普通导航；逐字缓冲。
        assert_eq!(
            f.nav()
                .handle_key(KeyCode::Char(':'), false, None, 10, &lines),
            PreviewOutcome::GotoLineInput(String::new())
        );
        for c in "100".chars() {
            f.nav()
                .handle_key(KeyCode::Char(c), false, None, 10, &lines);
        }
        assert_eq!(f.goto_line.as_deref(), Some("100"));
        match f.nav().handle_key(KeyCode::Enter, false, None, 10, &lines) {
            PreviewOutcome::GotoLine { n, clamped } => {
                assert_eq!(n, 100);
                assert!(!clamped);
            }
            other => panic!("expected GotoLine, got {other:?}"),
        }
        assert_eq!(f.scroll, 99, "第 100 行 = 0-based 99");
        assert!(f.goto_line.is_none(), "提交后清空输入态");

        // 越界跳末行并标记 clamped（调用方提示"行号超出范围，已跳到末行"）。
        f.nav()
            .handle_key(KeyCode::Char(':'), false, None, 10, &lines);
        for c in "99999".chars() {
            f.nav()
                .handle_key(KeyCode::Char(c), false, None, 10, &lines);
        }
        match f.nav().handle_key(KeyCode::Enter, false, None, 10, &lines) {
            PreviewOutcome::GotoLine { n, clamped } => {
                assert_eq!(n, 99999);
                assert!(clamped);
            }
            other => panic!("expected GotoLine(clamped), got {other:?}"),
        }
        assert_eq!(f.scroll, 199, "越界跳末行");
    }

    #[test]
    fn viewline_goto_line_esc_cancel_and_ignores_other_keys() {
        let mut f = Fixture::new(20);
        let lines: Vec<String> = (0..20).map(|i| format!("line {i}")).collect();
        f.scroll = 7;
        f.nav()
            .handle_key(KeyCode::Char(':'), false, None, 10, &lines);
        // 输入态里 j/k、/、z 等不执行普通预览动作。
        f.nav()
            .handle_key(KeyCode::Char('j'), false, None, 10, &lines);
        f.nav()
            .handle_key(KeyCode::Char('/'), false, None, 10, &lines);
        assert_eq!(f.scroll, 7);
        assert!(!f.z_pending);
        assert_eq!(f.goto_line.as_deref(), Some(""));
        assert_eq!(
            f.nav().handle_key(KeyCode::Esc, false, None, 10, &lines),
            PreviewOutcome::GotoLineCancel
        );
        assert!(f.goto_line.is_none());
        // 空输入 / 非数字 Enter 不跳转。
        f.nav()
            .handle_key(KeyCode::Char(':'), false, None, 10, &lines);
        assert_eq!(
            f.nav().handle_key(KeyCode::Enter, false, None, 10, &lines),
            PreviewOutcome::GotoLineCancel
        );
        assert_eq!(f.scroll, 7);
    }

    #[test]
    fn contract5_zz_viewport_center() {
        // CONTRACT-5：zz → 视口居中（光标不动，scroll 调到视口中央）。
        let mut f = Fixture::new(20);
        let lines: Vec<String> = (0..20).map(|i| format!("line {i}")).collect();
        // 光标在 15，视口高 10 → 居中后 scroll = 15 - 5 = 10（但 line_count=20 时 max_scroll=20-10=10，正好）。
        f.scroll = 15;
        f.nav()
            .handle_key(KeyCode::Char('z'), false, None, 10, &lines);
        f.nav()
            .handle_key(KeyCode::Char('z'), false, None, 10, &lines);
        assert_eq!(f.scroll, 10, "zz 把光标 15 居中到视口中心");
        assert!(!f.z_pending, "zz 消费 z_pending");

        // 光标在 2，居中后 scroll = max(0, 2 - 5) = 0（不会下溢）。
        f.scroll = 2;
        f.z_pending = false;
        f.nav()
            .handle_key(KeyCode::Char('z'), false, None, 10, &lines);
        f.nav()
            .handle_key(KeyCode::Char('z'), false, None, 10, &lines);
        assert_eq!(f.scroll, 0);

        // 行数未知（0）→ zz 不动。
        f.scroll = 5;
        f.line_count = 0;
        f.nav()
            .handle_key(KeyCode::Char('z'), false, None, 10, &lines);
        f.nav()
            .handle_key(KeyCode::Char('z'), false, None, 10, &lines);
        assert_eq!(f.scroll, 5, "行数未知时 zz 不动");
    }

    #[test]
    fn fix_preview_nav_1_minimal_scroll_only_when_outside_viewport() {
        let mut f = Fixture::new(2);
        let lines = vec![
            "needle a".to_owned(),
            "x".to_owned(),
            "y".to_owned(),
            "z".to_owned(),
            "needle b".to_owned(),
        ];
        *f.nav().query = Some("needle".to_owned());
        // 匹配 0 已在视口 [0,2) 内；n 到匹配 4 超出视口 → 最小滚动到 3。
        f.nav()
            .handle_key(KeyCode::Char('n'), false, None, 2, &lines);
        assert_eq!(f.scroll, 3);
        assert_eq!(*f.nav().match_index, 4, "match_index 为行号索引");
        // N 回到匹配 0（< scroll=3）→ 滚到 0。
        f.nav()
            .handle_key(KeyCode::Char('N'), false, None, 2, &lines);
        assert_eq!(f.scroll, 0);
        assert_eq!(*f.nav().match_index, 0);
    }
}
