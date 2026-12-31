//! MSGLOG：进程内操作日志（内存环形缓冲，绝不落盘）。
//!
//! 仅采集 3 秒瞬时状态提示与命令错误；连续重复去重、高频进度折叠。
//! 进程退出即清空，任何分支都不写磁盘（SPEC MSGLOG / STATUSLINE-CONTRACT §5）。

use std::collections::VecDeque;
use std::time::{SystemTime, UNIX_EPOCH};

/// 默认与上限护栏。
pub const DEFAULT_MESSAGES_LIMIT: usize = 100;
pub const MAX_MESSAGES_LIMIT: usize = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MessageKind {
    Info,
    Error,
    Progress,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MessageLogEntry {
    pub text: String,
    pub kind: MessageKind,
    /// UTC 秒（用于 `[HH:MM:SS]` 展示，避免引入额外时间 crate）。
    pub epoch_secs: u64,
}

#[derive(Debug, Clone)]
pub(crate) struct MessageLog {
    entries: VecDeque<MessageLogEntry>,
    limit: usize,
}

impl MessageLog {
    pub(crate) fn new(limit: usize) -> Self {
        Self {
            entries: VecDeque::new(),
            limit: limit.clamp(1, MAX_MESSAGES_LIMIT),
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn limit(&self) -> usize {
        self.limit
    }

    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn entries(&self) -> &VecDeque<MessageLogEntry> {
        &self.entries
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }

    /// 记录一条状态消息：连续相同文本去重；高频进度折叠为最后一条；
    /// 超出容量丢弃最旧条目。
    pub(crate) fn push(&mut self, text: String, kind: MessageKind) {
        if text.trim().is_empty() {
            return;
        }
        if let Some(last) = self.entries.back()
            && last.text == text
        {
            return;
        }
        let epoch_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        if kind == MessageKind::Progress
            && self
                .entries
                .back()
                .is_some_and(|e| e.kind == MessageKind::Progress)
        {
            self.entries.pop_back();
        }
        if self.entries.len() >= self.limit {
            self.entries.pop_front();
        }
        self.entries.push_back(MessageLogEntry {
            text,
            kind,
            epoch_secs,
        });
    }

    /// 渲染为文本预览行（复用 PreviewNav / render_view_box 的文本查看能力）。
    pub(crate) fn lines(&self) -> Vec<String> {
        self.entries
            .iter()
            .map(|e| {
                let secs = e.epoch_secs % 86_400;
                let (h, m, s) = (secs / 3600, (secs % 3600) / 60, secs % 60);
                let tag = match e.kind {
                    MessageKind::Info => "INFO",
                    MessageKind::Error => "ERR ",
                    MessageKind::Progress => "PROG",
                };
                format!(
                    "[{h:02}:{m:02}:{s:02}] [{tag}] {}",
                    e.text.replace('\n', " ⏎ ")
                )
            })
            .collect()
    }
}

/// `:messages` 无参打开日志视图时的初始状态（MSGLOG-3 复用 PreviewNav）。
pub(crate) fn messages_view_mode() -> crate::app::InputMode {
    crate::app::InputMode::MessagesView {
        scroll: 0,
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

/// 从搜索输入态提交回到日志视图并定位首个命中。
fn messages_view_from_search(
    input: &str,
    scroll: usize,
    lines: &[String],
) -> crate::app::InputMode {
    let q = input.trim();
    let query = (!q.is_empty()).then(|| q.to_owned());
    let match_index = query
        .as_ref()
        .and_then(|q| {
            let needle = q.to_lowercase();
            lines
                .iter()
                .position(|l| l.to_lowercase().contains(&needle))
        })
        .unwrap_or(scroll);
    crate::app::InputMode::MessagesView {
        scroll: match_index,
        query,
        match_index,
        visual: None,
        y_pending: false,
        g_pending: None,
        z_pending: false,
        zoom: false,
        goto_line: None,
    }
}

/// MSGLOG 模式按键状态机：复用 `PreviewNav`（j/k、`gg`/`G`、`/` 搜索、
/// `n/N`、`v` 选区、`y`/`yy` 复制、`:N` 行号）。
pub(crate) fn messages_mode_key(
    mode: &mut crate::app::InputMode,
    key: ratatui::crossterm::event::KeyEvent,
    viewport_h: u16,
    count: &mut Option<usize>,
    log: &MessageLog,
    msg: &mut Option<String>,
) -> bool {
    use crate::app::preview_nav::{PreviewNav, PreviewOutcome};
    use ratatui::crossterm::event::{KeyEventKind, KeyModifiers};
    let lines = log.lines();
    match mode {
        crate::app::InputMode::MessagesView {
            scroll,
            query,
            match_index,
            visual,
            y_pending,
            g_pending,
            z_pending,
            zoom,
            goto_line,
        } => {
            if key.kind != KeyEventKind::Press {
                return true;
            }
            let mut nav = PreviewNav {
                scroll,
                line_count: lines.len(),
                query,
                match_index,
                visual,
                y_pending,
                g_pending,
                z_pending,
                zoom,
                goto_line,
            };
            let outcome = nav.handle_key(
                key.code,
                key.modifiers.contains(KeyModifiers::CONTROL),
                count.take(),
                viewport_h as usize,
                &lines,
            );
            match outcome {
                PreviewOutcome::Close => *mode = crate::app::InputMode::Normal,
                PreviewOutcome::BackToList => {}
                PreviewOutcome::Search => {
                    *mode = crate::app::InputMode::MessagesSearch {
                        input: String::new(),
                        scroll: *scroll,
                    };
                }
                PreviewOutcome::Copy(text) => {
                    if crate::app::exec::copy_to_clipboard(&text) {
                        *msg = Some(format!("已复制 {} 行", text.lines().count()));
                    } else {
                        *msg = Some("复制失败：剪贴板不可用".to_owned());
                    }
                }
                PreviewOutcome::GotoLineInput(buf) => *msg = Some(format!(":{buf}")),
                PreviewOutcome::GotoLine { n, clamped } => {
                    *msg = Some(if clamped {
                        "行号超出范围，已跳到末行".to_owned()
                    } else {
                        format!("已跳到第 {n} 行")
                    });
                }
                PreviewOutcome::GotoLineCancel => *msg = None,
                _ => {}
            }
        }
        crate::app::InputMode::MessagesSearch { input, scroll } => {
            let action = crate::app::command_input(input, key);
            match action {
                crate::app::CmdInput::Continue => {}
                crate::app::CmdInput::Cancel => *mode = messages_view_mode(),
                crate::app::CmdInput::Submit => {
                    *mode = messages_view_from_search(input, *scroll, &lines);
                }
            }
        }
        _ => {}
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn msglog_ring_dedupe_progress_fold_and_clear() {
        let mut log = MessageLog::new(3);
        log.push("已排序: 名称 asc".to_owned(), MessageKind::Info);
        log.push("已排序: 名称 asc".to_owned(), MessageKind::Info);
        assert_eq!(log.len(), 1, "连续重复去重");
        log.push("补齐元数据 1/10".to_owned(), MessageKind::Progress);
        log.push("补齐元数据 5/10".to_owned(), MessageKind::Progress);
        log.push("补齐元数据 10/10".to_owned(), MessageKind::Progress);
        assert_eq!(log.len(), 2, "高频进度折叠为单条");
        assert!(log.lines()[1].contains("补齐元数据 10/10"));
        log.push("命令错误: x".to_owned(), MessageKind::Error);
        log.push("已复制 2 项".to_owned(), MessageKind::Info);
        assert_eq!(log.len(), 3);
        assert_eq!(log.entries()[0].text, "补齐元数据 10/10", "超容量丢最旧");
        assert!(log.lines()[0].starts_with('['));
        log.clear();
        assert!(log.is_empty());
    }

    #[test]
    fn msglog_limit_bounds() {
        assert_eq!(MessageLog::new(0).limit(), 1);
        assert_eq!(MessageLog::new(9999).limit(), MAX_MESSAGES_LIMIT);
        assert_eq!(MessageLog::new(DEFAULT_MESSAGES_LIMIT).limit(), 100);
    }
}
