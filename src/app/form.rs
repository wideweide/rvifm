//! 通用表单编辑组件（REMOTE-UX-4 / REMOTE-UX-9）：灰色细闭合表格线、统一属性色、
//! 输入框样式（焦点/非焦点背景）、vim Normal/Insert 分层、闪烁光标、两行底栏提示与鼠标点击。
//!
//! 供远端列表新增/编辑表单及未来其它表单对话框复用；不耦合具体业务字段。

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Rect};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph};

use crate::app::render::{selected_row_style, tutor_surface_style};

pub(crate) const MIN_INPUT_WIDTH: usize = 24;
pub(crate) const LABEL_WIDTH: usize = 14;

pub(crate) const FOOTER_HINTS: [&str; 2] = [
    " Normal: j/k move  i edit  c clear+edit  d clear field  x delete char  Space toggle ",
    " Insert: type  Esc -> Normal | Normal Esc / Ctrl-C cancel | Enter save ",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FormRow {
    Input {
        label: &'static str,
        value: String,
    },
    Toggle {
        label: &'static str,
        text: &'static str,
        checked: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FormOutcome {
    None,
    /// Insert 态 Esc：回 Normal，保留内容。
    ExitInsert,
    /// Normal 态 Esc 或 Ctrl-C：取消整张表单。
    Cancel,
    /// Enter：提交（由调用方校验）。
    Submit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FormMouseHit {
    Input(usize),
    Toggle(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FormState {
    pub rows: Vec<FormRow>,
    pub cursor: usize,
    /// Input 行内文本光标（字符位置）。
    pub pos: usize,
    pub insert: bool,
}

impl FormState {
    pub(crate) fn new(rows: Vec<FormRow>) -> Self {
        Self {
            rows,
            cursor: 0,
            pos: 0,
            insert: false,
        }
    }

    pub(crate) fn input_mut(&mut self) -> Option<(&mut String, &mut usize)> {
        match self.rows.get_mut(self.cursor) {
            Some(FormRow::Input { value, .. }) => Some((value, &mut self.pos)),
            _ => None,
        }
    }

    pub(crate) fn input(&self) -> Option<&str> {
        match self.rows.get(self.cursor) {
            Some(FormRow::Input { value, .. }) => Some(value.as_str()),
            _ => None,
        }
    }

    /// 当前是否处于可输入字段的 Insert 编辑态（需要显示原生文本光标并驱动闪烁）。
    pub(crate) fn has_insert_cursor(&self) -> bool {
        self.insert && matches!(self.rows.get(self.cursor), Some(FormRow::Input { .. }))
    }

    pub(crate) fn checked(&self, idx: usize) -> bool {
        matches!(
            self.rows.get(idx),
            Some(FormRow::Toggle { checked: true, .. })
        )
    }

    pub(crate) fn toggle(&mut self, idx: usize) {
        if let Some(FormRow::Toggle { checked, .. }) = self.rows.get_mut(idx) {
            *checked = !*checked;
            self.cursor = idx;
            self.insert = false;
        }
    }

    pub(crate) fn focus_input(&mut self, idx: usize) {
        if let Some(FormRow::Input { value, .. }) = self.rows.get(idx) {
            self.cursor = idx;
            self.pos = value.chars().count();
            self.insert = true;
        }
    }

    fn clamp_cursors(&mut self) {
        if self.rows.is_empty() {
            self.cursor = 0;
        } else {
            self.cursor = self.cursor.min(self.rows.len() - 1);
        }
        if let Some(text) = self.input() {
            self.pos = self.pos.min(text.chars().count());
        }
    }

    fn edit_char(&mut self, c: char) {
        if let Some((value, pos)) = self.input_mut() {
            let mut chars: Vec<char> = value.chars().collect();
            chars.insert(*pos, c);
            *value = chars.into_iter().collect();
            *pos += 1;
        }
    }

    fn backspace(&mut self) {
        if let Some((value, pos)) = self.input_mut()
            && *pos > 0
        {
            let mut chars: Vec<char> = value.chars().collect();
            chars.remove(*pos - 1);
            *value = chars.into_iter().collect();
            *pos -= 1;
        }
    }

    fn delete_at(&mut self) {
        if let Some((value, pos)) = self.input_mut() {
            let chars: Vec<char> = value.chars().collect();
            if *pos < chars.len() {
                let mut next = chars[..*pos].to_vec();
                next.extend_from_slice(&chars[*pos + 1..]);
                *value = next.into_iter().collect();
            }
        }
    }

    /// vim Normal / Insert 分层键位（REMOTE-CONTRACT §7.2）。
    pub(crate) fn handle_key(&mut self, key: KeyEvent) -> FormOutcome {
        if key.kind != KeyEventKind::Press {
            return FormOutcome::None;
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && key.code == KeyCode::Char('c') {
            return FormOutcome::Cancel;
        }
        if key.code == KeyCode::Enter {
            return FormOutcome::Submit;
        }
        if self.insert {
            return match key.code {
                KeyCode::Esc => {
                    self.insert = false;
                    FormOutcome::ExitInsert
                }
                KeyCode::Left | KeyCode::Char('b') if ctrl || key.code == KeyCode::Left => {
                    self.pos = self.pos.saturating_sub(1);
                    FormOutcome::None
                }
                KeyCode::Right | KeyCode::Char('f') if ctrl || key.code == KeyCode::Right => {
                    if let Some(text) = self.input() {
                        self.pos = (self.pos + 1).min(text.chars().count());
                    }
                    FormOutcome::None
                }
                KeyCode::Home => {
                    self.pos = 0;
                    FormOutcome::None
                }
                KeyCode::End => {
                    if let Some(text) = self.input() {
                        self.pos = text.chars().count();
                    }
                    FormOutcome::None
                }
                KeyCode::Backspace => {
                    self.backspace();
                    FormOutcome::None
                }
                KeyCode::Delete => {
                    self.delete_at();
                    FormOutcome::None
                }
                KeyCode::Char(c) if !ctrl => {
                    self.edit_char(c);
                    FormOutcome::None
                }
                _ => FormOutcome::None,
            };
        }
        // Normal 态
        match key.code {
            KeyCode::Esc => FormOutcome::Cancel,
            KeyCode::Char('j') | KeyCode::Down => {
                self.cursor = (self.cursor + 1).min(self.rows.len().saturating_sub(1));
                self.clamp_cursors();
                FormOutcome::None
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.cursor = self.cursor.saturating_sub(1);
                self.clamp_cursors();
                FormOutcome::None
            }
            KeyCode::Char('i') => {
                if self.input().is_some() {
                    self.insert = true;
                    self.clamp_cursors();
                }
                FormOutcome::None
            }
            KeyCode::Char('c') => {
                if let Some((value, pos)) = self.input_mut() {
                    value.clear();
                    *pos = 0;
                    self.insert = true;
                }
                FormOutcome::None
            }
            KeyCode::Char('d') => {
                if let Some((value, pos)) = self.input_mut() {
                    value.clear();
                    *pos = 0;
                }
                FormOutcome::None
            }
            KeyCode::Char('x') => {
                self.delete_at();
                FormOutcome::None
            }
            KeyCode::Char('h') | KeyCode::Left => {
                self.pos = self.pos.saturating_sub(1);
                FormOutcome::None
            }
            KeyCode::Char('l') | KeyCode::Right => {
                if let Some(text) = self.input() {
                    self.pos = (self.pos + 1).min(text.chars().count());
                }
                FormOutcome::None
            }
            KeyCode::Char(' ') => {
                self.toggle(self.cursor);
                FormOutcome::None
            }
            _ => FormOutcome::None,
        }
    }
}

/// Insert 态光标闪烁相位（约 530ms 亮 / 470ms 灭）。
pub(crate) fn cursor_blink_phase(elapsed_ms: u64) -> bool {
    elapsed_ms % 1000 < 530
}

fn cursor_blink_visible() -> bool {
    cursor_blink_phase(crate::app::render::anim_elapsed_ms())
}

fn form_row_y(body: Rect, form: &FormState, target_idx: usize) -> u16 {
    let mut y = 1u16;
    for idx in 0..target_idx {
        let is_toggle = matches!(form.rows.get(idx), Some(FormRow::Toggle { .. }));
        let next_is_toggle = matches!(form.rows.get(idx + 1), Some(FormRow::Toggle { .. }));
        y += 1;
        if idx + 1 < form.rows.len() && !(is_toggle && next_is_toggle) {
            y += 1;
        }
    }
    body.y + y
}

/// 当前 Insert 光标在屏幕上的单元格坐标（字符插入点，支持宽字符与行尾）。
pub(crate) fn form_cursor_cell(area: Rect, form: &FormState) -> Option<(u16, u16)> {
    if !form.has_insert_cursor() {
        return None;
    }
    let FormRow::Input { value, .. } = form.rows.get(form.cursor)? else {
        return None;
    };
    let popup = form_popup_rect(area, form.rows.len());
    let inner = Block::bordered()
        .border_type(BorderType::Rounded)
        .inner(popup);
    let [body, _] =
        ratatui::layout::Layout::vertical([Constraint::Min(1), Constraint::Length(2)]).areas(inner);
    if body.width == 0 || body.height == 0 {
        return None;
    }
    let y = form_row_y(body, form, form.cursor);
    if y >= body.y + body.height {
        return None;
    }
    let (left_w, _) = form_columns(body.width as usize);
    let pos = form.pos.min(value.chars().count());
    let prefix_w: usize = value
        .chars()
        .take(pos)
        .map(|c| unicode_width::UnicodeWidthChar::width(c).unwrap_or(0))
        .sum();
    let x_input = body.x as usize + left_w + 4;
    let max_x = body.x as usize + body.width.saturating_sub(1) as usize;
    let x = (x_input + prefix_w).min(max_x) as u16;
    Some((x, y))
}

/// 渲染与鼠标命中共用的唯一弹窗几何（OVERLAY-CONTRACT OV-3）。
pub(crate) fn form_popup_rect(area: Rect, row_count: usize) -> Rect {
    let w = area.width.saturating_sub(4).clamp(24, 96);
    let h = (row_count * 2 + 6).min(area.height as usize).max(6) as u16;
    Rect {
        x: area.x + area.width.saturating_sub(w) / 2,
        y: area.y + area.height.saturating_sub(h) / 2,
        width: w,
        height: h,
    }
}

fn form_columns(inner_w: usize) -> (usize, usize) {
    // 外层圆角边框即表格左右边；内部仅一条竖线分隔标签与输入区：
    // 行总宽 = (left_w+2) + 1(│) + (right_w+2) = left_w + right_w + 5
    let left_w = LABEL_WIDTH
        .min(inner_w.saturating_sub(MIN_INPUT_WIDTH + 5).max(4))
        .max(4);
    let right_w = inner_w.saturating_sub(left_w + 5).max(4);
    (left_w, right_w)
}

fn pad_display(s: &str, width: usize) -> String {
    let w = unicode_width::UnicodeWidthStr::width(s);
    format!("{}{}", s, " ".repeat(width.saturating_sub(w)))
}

/// 鼠标点击 → 命中输入行或保存目标行（与渲染同源几何）。
pub(crate) fn form_hit(area: Rect, form: &FormState, col: u16, row: u16) -> Option<FormMouseHit> {
    let popup = form_popup_rect(area, form.rows.len());
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .style(tutor_surface_style());
    let inner = block.inner(popup);
    let (left_w, _) = form_columns(inner.width as usize);
    let y = row.checked_sub(inner.y + 1)?; // 跳过顶部封口线
    if y % 2 != 0 {
        return None;
    }
    let idx = (y / 2) as usize;
    let row_spec = form.rows.get(idx)?;
    // 点击输入区列（或行内非标签位置）均激活该行；保存目标行直接切换勾选。
    let _ = col.checked_sub(inner.x + 1 + left_w as u16);
    match row_spec {
        FormRow::Input { .. } => Some(FormMouseHit::Input(idx)),
        FormRow::Toggle { .. } => Some(FormMouseHit::Toggle(idx)),
    }
}

/// 居中表格线表单弹窗（顶部封口、灰色细线、统一属性色、输入框样式、合并目标单元格）。
pub(crate) fn render_form(frame: &mut Frame, title: &str, form: &FormState) {
    render_form_inner(frame, title, form, cursor_blink_visible());
}

/// 带显式光标相位入口（帧循环传当前闪烁相位；测试可固定相位断言原生光标）。
pub(crate) fn render_form_inner(
    frame: &mut Frame,
    title: &str,
    form: &FormState,
    show_cursor: bool,
) {
    let popup = form_popup_rect(frame.area(), form.rows.len());
    let surface = tutor_surface_style();
    let thin_gray = Style::new().fg(Color::DarkGray);
    frame.render_widget(Clear, popup);
    frame.render_widget(Block::new().style(surface), popup);

    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .style(surface)
        .border_style(thin_gray)
        .title(title.to_owned());
    let inner = block.inner(popup);
    frame.render_widget(block, popup);
    let [body, footer] =
        ratatui::layout::Layout::vertical([Constraint::Min(1), Constraint::Length(2)]).areas(inner);

    let (left_w, right_w) = form_columns(body.width as usize);
    let lcell = left_w + 2;
    let rcell = right_w + 2;
    let top = format!("{}┬{}", "─".repeat(lcell), "─".repeat(rcell));
    let sep = format!("{}┼{}", "─".repeat(lcell), "─".repeat(rcell));
    let close = format!("{}┴{}", "─".repeat(lcell), "─".repeat(rcell));
    let label_style = Style::new().fg(Color::Gray);

    let mut lines: Vec<Line<'static>> = vec![Line::from(Span::styled(top, thin_gray))];
    for (idx, row) in form.rows.iter().enumerate() {
        let focused = idx == form.cursor;
        let input_style = selected_row_style(focused);
        let next_is_toggle = matches!(form.rows.get(idx + 1), Some(FormRow::Toggle { .. }));
        let mut spans: Vec<Span<'static>> = Vec::new();
        let mut cell_spans: Vec<Span<'static>> = Vec::new();
        let label = match row {
            FormRow::Input { label, value } => {
                for ch in value.chars() {
                    cell_spans.push(Span::styled(ch.to_string(), input_style));
                }
                *label
            }
            FormRow::Toggle {
                label,
                text,
                checked,
            } => {
                let marker = if *checked { "[x]" } else { "[ ]" };
                let arrow = if focused { "▸" } else { " " };
                cell_spans.push(Span::styled(
                    format!("{arrow} {marker} {text}"),
                    input_style,
                ));
                *label
            }
        };
        let used: usize = cell_spans
            .iter()
            .map(|s| unicode_width::UnicodeWidthStr::width(s.content.as_ref()))
            .sum();
        cell_spans.push(Span::styled(
            " ".repeat(rcell.saturating_sub(2).saturating_sub(used)),
            input_style,
        ));
        spans.push(Span::styled(
            format!(" {} ", pad_display(label, left_w)),
            label_style,
        ));
        spans.push(Span::styled("│", thin_gray));
        spans.push(Span::from(" "));
        spans.extend(cell_spans);
        spans.push(Span::from(" "));
        lines.push(Line::from(spans));
        // 连续保存目标行之间不画分隔线，形成合并单元格效果；末目标行不封底。
        let is_toggle = matches!(row, FormRow::Toggle { .. });
        if idx + 1 < form.rows.len() {
            if !(is_toggle && next_is_toggle) {
                lines.push(Line::from(Span::styled(sep.clone(), thin_gray)));
            }
        } else if !is_toggle {
            lines.push(Line::from(Span::styled(close.clone(), thin_gray)));
        }
    }
    frame.render_widget(Paragraph::new(lines).style(surface), body);
    let footer_w = footer.width as usize;
    let hints: Vec<Line<'static>> = FOOTER_HINTS
        .iter()
        .map(|h| {
            let clipped = if unicode_width::UnicodeWidthStr::width(*h) <= footer_w {
                (*h).to_owned()
            } else {
                let mut out = String::new();
                let mut w = 0usize;
                for c in h.chars() {
                    let cw = unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
                    if w + cw > footer_w {
                        break;
                    }
                    out.push(c);
                    w += cw;
                }
                out
            };
            Line::from(Span::styled(
                format!(
                    "{}{}",
                    clipped,
                    " ".repeat(
                        footer_w.saturating_sub(unicode_width::UnicodeWidthStr::width(
                            clipped.as_str()
                        ))
                    )
                ),
                Style::new().bg(Color::DarkGray).fg(Color::White),
            ))
        })
        .collect();
    frame.render_widget(Paragraph::new(hints), footer);
    if show_cursor
        && form.has_insert_cursor()
        && let Some((x, y)) = form_cursor_cell(frame.area(), form)
    {
        frame.set_cursor_position((x, y));
    }
}
