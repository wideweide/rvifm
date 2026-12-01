//! M126：鼠标文本选区基础——屏幕缓冲区快照与可见文本抽取。
//!
//! 选区按屏幕单元格坐标计算；复制内容来自 ratatui Buffer（所见字符），
//! 不重建各渲染器私有文本模型。

use ratatui::buffer::Buffer;
use unicode_width::UnicodeWidthStr;

/// 屏幕文本选区（起止为屏幕坐标，含端点单元格）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSelection {
    /// 拖选起点 (col, row)。
    pub start: (u16, u16),
    /// 当前/释放点 (col, row)。
    pub end: (u16, u16),
    /// 可选裁剪区域（高亮/抽取限制在该区域内）。
    pub clip: Option<ratatui::layout::Rect>,
}

impl TextSelection {
    /// 选区是否跨越超过 1 个单元格（用于区分单击与拖选）。
    pub fn exceeds_cell_threshold(&self) -> bool {
        self.start.0.abs_diff(self.end.0) > 1 || self.start.1.abs_diff(self.end.1) > 1
    }

    /// 归一化为左上/右下单元格矩形（含端点）。
    pub fn normalized(&self) -> ((u16, u16), (u16, u16)) {
        let (c0, r0) = self.start;
        let (c1, r1) = self.end;
        let row_min = r0.min(r1);
        let row_max = r0.max(r1);
        let col_min = c0.min(c1);
        let col_max = c0.max(c1);
        ((col_min, row_min), (col_max, row_max))
    }

    /// 给定单元格是否在选区内（按行内列区间判断，支持跨行矩形选区）。
    pub fn contains(&self, col: u16, row: u16) -> bool {
        let ((col_min, row_min), (col_max, row_max)) = self.normalized();
        if row < row_min || row > row_max {
            return false;
        }
        if row_min == row_max {
            return col >= col_min && col <= col_max;
        }
        if row == row_min {
            return col >= col_min;
        }
        if row == row_max {
            return col <= col_max;
        }
        true
    }
}

/// 从 Buffer 抽取选区文本。
///
/// - 按显示宽度前进，宽字符续格不重复计入；
/// - 跳过 `skip` 单元格（图像协议占位）；
/// - 每行去除尾部人造空格；
/// - 跨行以 `\n` 连接。
pub fn extract_text(buf: &Buffer, sel: TextSelection) -> String {
    let ((col_min, row_min), (col_max, row_max)) = sel.normalized();
    let area = buf.area;
    let clip = sel.clip.unwrap_or(area);
    let mut out = Vec::new();
    for row in row_min..=row_max {
        if row < area.y || row >= area.y.saturating_add(area.height) {
            continue;
        }
        if row < clip.y || row >= clip.y.saturating_add(clip.height) {
            continue;
        }
        let (from_col, to_col) = if row_min == row_max {
            (col_min, col_max)
        } else if row == row_min {
            (col_min, clip.x.saturating_add(clip.width.saturating_sub(1)))
        } else if row == row_max {
            (clip.x, col_max)
        } else {
            (clip.x, clip.x.saturating_add(clip.width.saturating_sub(1)))
        };
        let mut line = String::new();
        let mut col = from_col.max(area.x).max(clip.x);
        let right = to_col
            .min(area.x.saturating_add(area.width.saturating_sub(1)))
            .min(clip.x.saturating_add(clip.width.saturating_sub(1)));
        // M126-2b：行首 DIM 装饰 gutter（预览行号 `   N │ `/`▶ `）不入复制内容。
        let mut at_line_head = true;
        while col <= right {
            let Some(cell) = buf.cell((col, row)) else {
                col = col.saturating_add(1);
                continue;
            };
            if matches!(cell.diff_option, ratatui::buffer::CellDiffOption::Skip) {
                col = col.saturating_add(1);
                continue;
            }
            let sym = cell.symbol();
            let w = sym.width().max(1) as u16;
            // 宽字符起点在选区左侧但主体覆盖选区：以起点可见性决定，不重复切半。
            if col < from_col {
                col = col.saturating_add(w);
                continue;
            }
            if at_line_head
                && !sym.is_empty()
                && cell.modifier.contains(ratatui::style::Modifier::DIM)
                && sym
                    .chars()
                    .all(|c| c.is_ascii_digit() || c == ' ' || c == '│' || c == '▶')
            {
                col = col.saturating_add(w);
                continue;
            }
            at_line_head = false;
            if sym.is_empty() {
                line.push(' ');
            } else {
                line.push_str(sym);
            }
            col = col.saturating_add(w);
        }
        let trimmed = line.trim_end_matches(' ').to_owned();
        out.push(trimmed);
    }
    // 去掉末尾完全空行由选择范围造成的多余空行？保留用户可见空行，但避免末尾人工 padding。
    while out.last().is_some_and(|l| l.is_empty()) && out.len() > 1 {
        // 只在全选空区时压一层；保留中间空行。
        if out.iter().all(|l| l.is_empty()) {
            out.pop();
        } else {
            break;
        }
    }
    out.join("\n")
}

/// M126：在渲染后叠加文本选区高亮。
pub(crate) fn render_overlay(frame: &mut ratatui::Frame<'_>, state: &crate::state::AppState) {
    let Some(sel) = state.text_selection else {
        return;
    };
    if !sel.exceeds_cell_threshold() {
        return;
    }
    let style = selection_style();
    let buf = frame.buffer_mut();
    let area = buf.area;
    let ((col_min, row_min), (col_max, row_max)) = sel.normalized();
    let clip = sel.clip.unwrap_or(area);
    for row in row_min..=row_max {
        if row < area.y || row >= area.y.saturating_add(area.height) {
            continue;
        }
        if row < clip.y || row >= clip.y.saturating_add(clip.height) {
            continue;
        }
        let (from_col, to_col) = if row_min == row_max {
            (col_min, col_max)
        } else if row == row_min {
            (col_min, clip.x.saturating_add(clip.width.saturating_sub(1)))
        } else if row == row_max {
            (clip.x, col_max)
        } else {
            (clip.x, clip.x.saturating_add(clip.width.saturating_sub(1)))
        };
        let mut col = from_col.max(area.x).max(clip.x);
        let right = to_col
            .min(area.x.saturating_add(area.width.saturating_sub(1)))
            .min(clip.x.saturating_add(clip.width.saturating_sub(1)));
        while col <= right {
            if let Some(cell) = buf.cell_mut((col, row))
                && !matches!(cell.diff_option, ratatui::buffer::CellDiffOption::Skip)
            {
                cell.set_style(style);
            }
            col = col.saturating_add(1);
        }
    }
}

fn selection_style() -> ratatui::style::Style {
    // 主题 Visual/选中色优先；缺失回退反色。
    let s = crate::theme::style("visual");
    if s.fg.is_some() || s.bg.is_some() || !s.add_modifier.is_empty() {
        s
    } else {
        ratatui::style::Style::new().add_modifier(ratatui::style::Modifier::REVERSED)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;

    #[test]
    fn text_selection_threshold_and_contains() {
        let s = TextSelection {
            start: (1, 1),
            end: (2, 1),
            clip: None,
        };
        assert!(!s.exceeds_cell_threshold());
        let s2 = TextSelection {
            start: (1, 1),
            end: (4, 1),
            clip: None,
        };
        assert!(s2.exceeds_cell_threshold());
        assert!(s2.contains(2, 1));
        assert!(!s2.contains(0, 1));
    }

    #[test]
    fn extract_text_basic_ascii() {
        let area = Rect::new(0, 0, 10, 2);
        let mut buf = Buffer::empty(area);
        buf.set_string(0, 0, "hello", ratatui::style::Style::default());
        buf.set_string(0, 1, "world", ratatui::style::Style::default());
        let sel = TextSelection {
            start: (1, 0),
            end: (3, 0),
            clip: None,
        };
        assert_eq!(extract_text(&buf, sel), "ell");
        let sel2 = TextSelection {
            start: (0, 0),
            end: (4, 1),
            clip: None,
        };
        assert_eq!(extract_text(&buf, sel2), "hello\nworld");
    }

    #[test]
    fn extract_text_wide_char_not_duplicated() {
        let area = Rect::new(0, 0, 10, 1);
        let mut buf = Buffer::empty(area);
        buf.set_string(0, 0, "A你B", ratatui::style::Style::default());
        let sel = TextSelection {
            start: (0, 0),
            end: (9, 0),
            clip: None,
        };
        let text = extract_text(&buf, sel);
        assert_eq!(text, "A你B");
    }

    #[test]
    fn extract_text_respects_clip() {
        let area = Rect::new(0, 0, 20, 2);
        let mut buf = Buffer::empty(area);
        buf.set_string(0, 0, "LEFTPREVIEWRIGHT", ratatui::style::Style::default());
        buf.set_string(0, 1, "LEFTPREVIEWRIGHT", ratatui::style::Style::default());
        let sel = TextSelection {
            start: (0, 0),
            end: (19, 1),
            clip: Some(Rect::new(4, 0, 7, 2)),
        };
        let text = extract_text(&buf, sel);
        assert_eq!(text, "PREVIEW\nPREVIEW");
    }

    #[test]
    fn extract_text_full_screen_like_help() {
        let area = Rect::new(0, 0, 80, 10);
        let mut buf = Buffer::empty(area);
        buf.set_string(2, 2, "Help line one", ratatui::style::Style::default());
        buf.set_string(2, 3, "Help line two", ratatui::style::Style::default());
        let sel = TextSelection {
            start: (2, 2),
            end: (15, 3),
            clip: Some(area),
        };
        let text = extract_text(&buf, sel);
        assert!(text.contains("Help line"), "{text:?}");
    }
}
