//! MSG-TTL：状态栏瞬时提示 3 秒直接清空与上下文切换清理（STATUSLINE-CONTRACT §5）。
//!
//! 复用主循环既有 `Instant` 与 `last_drawn_msg` / `idle_skip` 变更检测，不引入定时器框架；
//! 到期清空使 `msg != last_drawn_msg` 成立，从而恰好触发一次重绘后恢复空闲跳过。

use std::time::{Duration, Instant};

use crate::tab::Focus;

/// 瞬时提示存活时间。
pub const MSG_TTL: Duration = Duration::from_secs(3);

/// 主循环内的提示生命周期状态。
pub(crate) struct StatusMessageState {
    deadline: Option<Instant>,
    tracked: Option<String>,
    /// 由命令错误分支显式标记为持续提示（不按 TTL 过期）。
    persistent: bool,
    context: (usize, Focus),
}

impl StatusMessageState {
    pub(crate) fn new(context: (usize, Focus)) -> Self {
        Self {
            deadline: None,
            tracked: None,
            persistent: false,
            context,
        }
    }

    /// 错误类提示在当前帧显式豁免 TTL；下一次新消息时自动复位。
    pub(crate) fn mark_persistent(&mut self) {
        self.persistent = true;
    }

    /// 绘制决策前调用：先处理焦点/标签切换，再处理新消息计时或到期清空，
    /// 同时在 MSGLOG 内存环形缓冲中记录新消息（不落盘）。
    /// 返回是否因 TTL 或上下文切换清空了消息。
    pub(crate) fn tick(
        &mut self,
        msg: &mut Option<String>,
        log: &mut crate::app::message_log::MessageLog,
        context: (usize, Focus),
        now: Instant,
    ) -> bool {
        if context != self.context {
            self.context = context;
            if self.deadline.is_some() {
                *msg = None;
                self.deadline = None;
                self.tracked = None;
                self.persistent = false;
                return true;
            }
        }
        match msg.as_deref() {
            None => {
                self.deadline = None;
                self.tracked = None;
                self.persistent = false;
                false
            }
            Some(text) => {
                if self.tracked.as_deref() != Some(text) || self.persistent {
                    let keep = self.persistent || is_persistent_status_msg(text);
                    self.deadline = if keep { None } else { Some(now + MSG_TTL) };
                    log.push(text.to_owned(), classify_kind(text, self.persistent));
                    self.tracked = Some(text.to_owned());
                    self.persistent = false;
                    false
                } else if self.deadline.is_some_and(|d| now >= d) {
                    *msg = None;
                    self.deadline = None;
                    self.tracked = None;
                    true
                } else {
                    false
                }
            }
        }
    }
}

/// MSGLOG：根据文案与错误分支标记分类日志条目。
fn classify_kind(text: &str, error_marked: bool) -> crate::app::message_log::MessageKind {
    use crate::app::message_log::MessageKind;
    if error_marked
        || ["失败", "错误", "不支持", "未知", "只读", "仅导航", "用法"]
            .iter()
            .any(|t| text.contains(t))
    {
        return MessageKind::Error;
    }
    if ["后台", "索引中", "连接中", "传输中", "替换 "]
        .iter()
        .any(|t| text.contains(t))
    {
        return MessageKind::Progress;
    }
    MessageKind::Info
}

/// 持续提示豁免集合（归档进度、后台任务、错误与流程进度）。
pub(crate) fn is_persistent_status_msg(text: &str) -> bool {
    crate::archive::is_archive_status_msg(text)
        || [
            "后台",
            "索引中",
            "连接中",
            "传输中",
            "失败",
            "错误",
            "不支持",
            "未知",
            "只读",
            "仅导航",
            "用法",
            "替换 ",
        ]
        .iter()
        .any(|token| text.contains(token))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn msg_ttl_expires_after_three_seconds_and_clears_once() {
        let start = Instant::now();
        let mut log = crate::app::message_log::MessageLog::new(100);
        let mut status = StatusMessageState::new((0, Focus::Left));
        let mut msg = Some("已排序: 修改时间 desc".to_owned());
        assert!(!status.tick(&mut msg, &mut log, (0, Focus::Left), start));
        assert_eq!(msg.as_deref(), Some("已排序: 修改时间 desc"));
        assert!(!status.tick(
            &mut msg,
            &mut log,
            (0, Focus::Left),
            start + Duration::from_secs(2)
        ));
        assert!(status.tick(
            &mut msg,
            &mut log,
            (0, Focus::Left),
            start + Duration::from_secs(4)
        ));
        assert_eq!(msg, None);
        // 已清空后不再重复清空（避免空闲期持续重绘）。
        assert!(!status.tick(
            &mut msg,
            &mut log,
            (0, Focus::Left),
            start + Duration::from_secs(5)
        ));
    }

    #[test]
    fn msg_ttl_new_message_restarts_timer_and_context_switch_clears_transient() {
        let start = Instant::now();
        let mut log = crate::app::message_log::MessageLog::new(100);
        let mut status = StatusMessageState::new((0, Focus::Left));
        let mut msg = Some("已排序: 修改时间 desc".to_owned());
        status.tick(&mut msg, &mut log, (0, Focus::Left), start);
        status.tick(
            &mut msg,
            &mut log,
            (0, Focus::Left),
            start + Duration::from_secs(2),
        );
        msg = Some("已复制 2 项".to_owned());
        status.tick(
            &mut msg,
            &mut log,
            (0, Focus::Left),
            start + Duration::from_secs(2),
        );
        assert!(!status.tick(
            &mut msg,
            &mut log,
            (0, Focus::Left),
            start + Duration::from_secs(4)
        ));
        assert_eq!(msg.as_deref(), Some("已复制 2 项"));
        // 切对侧栏：立即清除瞬时提示。
        assert!(status.tick(
            &mut msg,
            &mut log,
            (0, Focus::Right),
            start + Duration::from_secs(4)
        ));
        assert_eq!(msg, None);
        // 切标签：同样清除瞬时提示。
        msg = Some("已排序: 名称 asc".to_owned());
        status.tick(
            &mut msg,
            &mut log,
            (0, Focus::Right),
            start + Duration::from_secs(4),
        );
        assert!(status.tick(
            &mut msg,
            &mut log,
            (1, Focus::Right),
            start + Duration::from_secs(4)
        ));
        assert_eq!(msg, None);
    }

    #[test]
    fn msg_ttl_persistent_messages_survive_timeout_and_context_switch() {
        let start = Instant::now();
        let mut log = crate::app::message_log::MessageLog::new(100);
        let mut status = StatusMessageState::new((0, Focus::Left));
        for text in [
            "索引中 42% · 成员 834",
            "后台搜索中…",
            "`..` 行仅导航（j 向下离开）: replace",
            "用法: :lang [zh-CN|en-US|auto]",
            "替换 2/5 · file:3 · y/n/l/a/q/u",
        ] {
            let mut msg = Some(text.to_owned());
            status.tick(&mut msg, &mut log, (0, Focus::Left), start);
            assert!(!status.tick(
                &mut msg,
                &mut log,
                (0, Focus::Left),
                start + Duration::from_secs(10)
            ));
            assert_eq!(
                msg.as_deref(),
                Some(text),
                "持续提示不应被 TTL 清除: {text}"
            );
            assert!(!status.tick(
                &mut msg,
                &mut log,
                (1, Focus::Right),
                start + Duration::from_secs(10)
            ));
            assert_eq!(msg.as_deref(), Some(text), "持续提示不应被切换清除: {text}");
        }
        // 命令错误分支显式标记的未知文案同样豁免。
        let mut msg = Some("custom error".to_owned());
        status.mark_persistent();
        status.tick(&mut msg, &mut log, (1, Focus::Right), start);
        assert!(!status.tick(
            &mut msg,
            &mut log,
            (1, Focus::Right),
            start + Duration::from_secs(10)
        ));
        assert_eq!(msg.as_deref(), Some("custom error"));
    }

    #[test]
    fn msg_ttl_records_messages_in_log_without_clearing_on_expiry() {
        use crate::app::message_log::MessageKind;
        let start = Instant::now();
        let mut log = crate::app::message_log::MessageLog::new(100);
        let mut status = StatusMessageState::new((0, Focus::Left));
        let mut msg = Some("已排序: 修改时间 desc".to_owned());
        assert!(!status.tick(&mut msg, &mut log, (0, Focus::Left), start));
        assert_eq!(log.len(), 1);
        assert_eq!(log.entries()[0].kind, MessageKind::Info);
        assert!(status.tick(
            &mut msg,
            &mut log,
            (0, Focus::Left),
            start + Duration::from_secs(4)
        ));
        assert_eq!(msg, None);
        assert_eq!(log.len(), 1, "TTL 过期不清日志");
        msg = Some("custom command error".to_owned());
        status.mark_persistent();
        status.tick(
            &mut msg,
            &mut log,
            (0, Focus::Left),
            start + Duration::from_secs(5),
        );
        assert_eq!(log.len(), 2);
        assert_eq!(log.entries()[1].kind, MessageKind::Error);
    }
}
