//! 通用表单编辑组件（REMOTE-UX-4）：表格线布局、vim Normal/Insert 分层、
//! 仅输入区高亮（最小宽度）、Insert 闪烁光标与弹窗底栏按键提示。
//!
//! 供远端列表新增/编辑表单及未来其它表单对话框复用；不耦合具体业务字段。

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Constraint;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph};

use crate::app::render::{pane_border_style, tutor_surface_style};

pub(crate) const MIN_INPUT_WIDTH: usize = 24;
pub(crate) const LABEL_WIDTH: usize = 14;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FormRow {
    Input {
        label: &'static str,
        value: String,
    },
    Checkboxes {
        label: &'static str,
        options: Vec<&'static str>,
        selected: Vec<bool>,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FormState {
    pub rows: Vec<FormRow>,
    pub cursor: usize,
    /// Input 行内文本光标（字符位置）。
    pub pos: usize,
    /// Checkboxes 行内选项光标。
    pub sub_cursor: usize,
    pub insert: bool,
}

impl FormState {
    pub(crate) fn new(rows: Vec<FormRow>) -> Self {
        Self {
            rows,
            cursor: 0,
            pos: 0,
            sub_cursor: 0,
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

    pub(crate) fn checked(&self, idx: usize, option: usize) -> bool {
        matches!(
            self.rows.get(idx),
            Some(FormRow::Checkboxes { selected, .. }) if selected.get(option).copied().unwrap_or(false)
        )
    }

    fn clamp_cursors(&mut self) {
        if self.rows.is_empty() {
            self.cursor = 0;
        } else {
            self.cursor = self.cursor.min(self.rows.len() - 1);
        }
        if let Some(text) = self.input() {
            let len = text.chars().count();
            self.pos = self.pos.min(len);
        }
        if let Some(FormRow::Checkboxes { options, .. }) = self.rows.get(self.cursor)
            && !options.is_empty()
        {
            self.sub_cursor = self.sub_cursor.min(options.len() - 1);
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
                if let Some(FormRow::Checkboxes { selected, .. }) = self.rows.get_mut(self.cursor)
                    && let Some(v) = selected.get_mut(self.sub_cursor)
                {
                    *v = !*v;
                }
                FormOutcome::None
            }
            _ => FormOutcome::None,
        }
    }
}

/// Insert 态闪烁光标（约 530ms 亮 / 470ms 灭），无需事件循环额外字段。
fn cursor_visible() -> bool {
    use std::sync::OnceLock;
    use std::time::Instant;
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    let origin = ORIGIN.get_or_init(Instant::now);
    origin.elapsed().as_millis() % 1000 < 530
}

/// 居中表格线表单弹窗（OV-1/2/4）：仅输入单元格高亮，底栏显示按键提示。
pub(crate) fn render_form(frame: &mut Frame, title: &str, form: &FormState, hints: &str) {
    let height = (form.rows.len() * 2 + 3)
        .min(frame.area().height as usize)
        .max(6) as u16;
    let popup = crate::app::render::confirm_rect(frame.area(), height as usize);
    let surface = tutor_surface_style();
    let border = pane_border_style(true);
    frame.render_widget(Clear, popup);
    frame.render_widget(Block::new().style(surface), popup);

    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .style(surface)
        .border_style(border)
        .title(title.to_owned());
    let inner = block.inner(popup);
    frame.render_widget(block, popup);
    let [body, footer] =
        ratatui::layout::Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(inner);

    let table_w = body.width as usize;
    let label_w = LABEL_WIDTH.min(table_w.saturating_sub(MIN_INPUT_WIDTH + 4).max(4));
    let value_w = table_w
        .saturating_sub(label_w + 5)
        .max(MIN_INPUT_WIDTH.min(table_w));
    let mut lines: Vec<Line<'static>> = Vec::new();
    let sep = format!("├{}┼{}┤", "─".repeat(label_w + 2), "─".repeat(value_w + 2));

    for (idx, row) in form.rows.iter().enumerate() {
        let focused = idx == form.cursor;
        let label = match row {
            FormRow::Input { label, .. } | FormRow::Checkboxes { label, .. } => *label,
        };
        let label_cell = format!(" {label:<label_w$} ");
        let (value_cell, value_style) = match row {
            FormRow::Input { value, .. } => {
                let chars: Vec<char> = value.chars().collect();
                let mut shown: String = chars.iter().collect();
                if focused && form.insert && cursor_visible() {
                    shown.insert(form.pos.min(chars.len()), '▋');
                }
                let pad = value_w.saturating_sub(shown.chars().count());
                let cell = format!("{shown}{}", " ".repeat(pad));
                let style = if focused {
                    if form.insert {
                        Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD)
                    } else {
                        Style::new().add_modifier(Modifier::UNDERLINED | Modifier::BOLD)
                    }
                } else {
                    Style::default()
                };
                (cell, style)
            }
            FormRow::Checkboxes {
                options, selected, ..
            } => {
                let parts: Vec<String> = options
                    .iter()
                    .enumerate()
                    .map(|(i, opt)| {
                        let mark = if selected.get(i).copied().unwrap_or(false) {
                            "[x]"
                        } else {
                            "[ ]"
                        };
                        let arrow = if focused && i == form.sub_cursor {
                            "▸"
                        } else {
                            " "
                        };
                        format!("{arrow}{mark} {opt}")
                    })
                    .collect();
                let text = parts.join("  ");
                let pad = value_w.saturating_sub(text.chars().count());
                (
                    format!("{text}{}", " ".repeat(pad)),
                    if focused {
                        Style::new().add_modifier(Modifier::UNDERLINED | Modifier::BOLD)
                    } else {
                        Style::default()
                    },
                )
            }
        };
        lines.push(Line::from(vec![
            Span::from(format!("│{label_cell}│")),
            Span::styled(value_cell, value_style),
            Span::from("│"),
        ]));
        if idx + 1 < form.rows.len() {
            lines.push(Line::from(sep.clone()));
        }
    }
    frame.render_widget(Paragraph::new(lines).style(surface), body);
    frame.render_widget(
        Paragraph::new(Line::from(hints.to_owned())).style(
            Style::new()
                .bg(ratatui::style::Color::DarkGray)
                .fg(ratatui::style::Color::White),
        ),
        footer,
    );
}

/// 供调用方构造底部按键提示（统一文案）。
pub(crate) fn footer_hints() -> &'static str {
    " Normal: j/k 移动  i 编辑  c 清空并编辑  d 清空字段  x 删光标字符  Space 勾选 | Insert: Esc 返回 | Enter 保存 | Esc/Ctrl-C 取消 "
}
