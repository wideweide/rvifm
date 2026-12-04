//! `:replace`（REPLACE）：目标列表收集与命令入口——需要读 `AppState` 的部分。
//! 纯逻辑（参数解析 / 匹配计划 / 应用写盘）在 [`crate::replace`]。
//! 行为契约见 `docs/COMMAND-CONTRACT.md` §10。

use std::collections::HashSet;

use super::ExecOutcome;
use super::InputMode;
use crate::replace::{ReplaceSession, ReplaceTarget, SkipCounts, SkipReason, parse_replace_args};
use crate::search::SearchKind;
use crate::state::AppState;
use crate::tab::{FileItem, Location};

/// 普通目录列表（未过滤、未多选、未标记）上的提示文案。
pub(crate) const REPLACE_NEED_SELECTION: &str = "请先用 = 过滤或 v/t 选择文件";
/// 没有可替换目标时的提示文案。
pub(crate) const REPLACE_NO_TARGETS: &str = "无可替换文件";

/// 会话发生在哪种列表（决定目标来源与替换后的刷新）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReplaceContext {
    /// 目录列表（焦点 pane）：`= ` 过滤 / `t` 标记 / `v` 可视选择。
    Pane,
    /// 静态结果视图（本地 `:find`；远端结果整体跳过）。
    Results,
    /// frecency 面板。
    Frecency,
    /// 搜索结果视图（`O` / 本地 `:grep`）。
    LiveFind,
}

/// 目标收集结果。
pub(crate) struct Collected {
    pub context: ReplaceContext,
    pub targets: Vec<ReplaceTarget>,
    pub skipped: SkipCounts,
}

/// 带跳过汇总的提示文案。
fn with_skips(text: &str, skipped: &SkipCounts) -> String {
    if skipped.total() > 0 {
        format!("{text}；{}", skipped.summary())
    } else {
        text.to_owned()
    }
}

/// 选区下标（列表序）：`t` 标记优先，其次 `v` 可视范围；都没有返回 None。
fn selection_indices(
    tags: &HashSet<String>,
    entries: &[FileItem],
    visual: Option<(usize, usize)>,
) -> Option<Vec<usize>> {
    if !tags.is_empty() {
        return Some(
            entries
                .iter()
                .enumerate()
                .filter(|(_, item)| tags.contains(&item.name))
                .map(|(idx, _)| idx)
                .collect(),
        );
    }
    let (lo, hi) = visual?;
    Some((lo..=hi.min(entries.len().saturating_sub(1))).collect())
}

/// COMMAND-CONTRACT §10.2：目标列表按优先级取第一个命中者
/// （`t` 标记 → `v` 可视选择 → 特殊列表的全部条目）；普通目录列表拒绝。
/// Err 的文案直接进状态栏。
pub(crate) fn collect_targets(state: &AppState) -> Result<Collected, String> {
    if state.live_find.is_some() {
        return collect_live_find(state);
    }
    let tab = state.active_tab();
    if tab.pane_frecency.is_some() {
        return collect_frecency(state);
    }
    if tab.results.is_some() {
        return collect_results(state);
    }
    collect_pane(state)
}

/// 目录列表（焦点 pane）：位置为归档 / 远端时整体跳过；条目级的目录与符号链接跳过。
fn collect_pane(state: &AppState) -> Result<Collected, String> {
    let tab = state.active_tab();
    let entries = tab.focused_entries();
    let indices = match selection_indices(tab.focused_tags(), entries, tab.focused_visual_range()) {
        Some(indices) => indices,
        None if tab.focused_filter().is_some() => (0..entries.len()).collect(),
        // 普通目录列表不支持——避免对整目录递归替换。
        None => return Err(REPLACE_NEED_SELECTION.to_owned()),
    };
    let mut skipped = SkipCounts::default();
    let mut targets = Vec::new();
    match tab.focused_location() {
        Location::Archive { .. } => {
            skipped.archive += indices.len();
        }
        Location::Remote { .. } => {
            skipped.remote += indices.len();
        }
        Location::Physical(base) => {
            for idx in indices {
                let Some(item) = entries.get(idx) else {
                    continue;
                };
                if item.is_dir {
                    skipped.add(SkipReason::Dir);
                } else if item.is_link {
                    skipped.add(SkipReason::Symlink);
                } else {
                    targets.push(ReplaceTarget {
                        path: base.join(&item.name),
                        line: None,
                        entry: None,
                    });
                }
            }
        }
    }
    Ok(Collected {
        context: ReplaceContext::Pane,
        targets,
        skipped,
    })
}

/// 搜索结果视图（`O` / 本地 `:grep`）：条目粒度 = 文件（find）或 文件:行（grep）；
/// grep 条目一律按行限定，并记下条目下标供替换后刷新列表。
fn collect_live_find(state: &AppState) -> Result<Collected, String> {
    let lf = state
        .live_find
        .as_ref()
        .expect("调用方已判定 live_find 存在");
    let grep = lf.mode == SearchKind::Grep;
    let len = lf.filtered.len();
    let positions: Vec<usize> = if !lf.tags.is_empty() {
        (0..len).filter(|pos| lf.tags.contains(pos)).collect()
    } else if let Some(anchor) = lf.visual {
        (anchor.min(lf.cursor)..=anchor.max(lf.cursor).min(len.saturating_sub(1))).collect()
    } else {
        (0..len).collect()
    };
    let mut skipped = SkipCounts::default();
    let mut targets = Vec::new();
    let mut seen = HashSet::new();
    for pos in positions {
        let Some(item) = lf.filtered.get(pos).and_then(|&i| lf.all.get(i)) else {
            continue;
        };
        if !grep && item.path.is_dir() {
            skipped.add(SkipReason::Dir);
            continue;
        }
        // 同一 (文件, 行) 的重复条目只算一次。
        if !seen.insert((item.path.clone(), item.line)) {
            continue;
        }
        targets.push(ReplaceTarget {
            path: item.path.clone(),
            line: if grep { item.line } else { None },
            entry: if grep {
                lf.filtered.get(pos).copied()
            } else {
                None
            },
        });
    }
    Ok(Collected {
        context: ReplaceContext::LiveFind,
        targets,
        skipped,
    })
}

/// frecency 面板：可见条目（`v` 选区优先）；目录条目跳过。
fn collect_frecency(state: &AppState) -> Result<Collected, String> {
    let tab = state.active_tab();
    let pane = tab
        .pane_frecency
        .as_ref()
        .expect("调用方已判定 pane_frecency 存在");
    let visible = super::exec::filter_jump(&pane.entries, &pane.query);
    let len = visible.len();
    let positions: Vec<usize> = match pane.visual {
        Some(anchor) => {
            (anchor.min(pane.cursor)..=anchor.max(pane.cursor).min(len.saturating_sub(1))).collect()
        }
        None => (0..len).collect(),
    };
    let mut skipped = SkipCounts::default();
    let mut targets = Vec::new();
    for entry in positions.iter().filter_map(|&pos| visible.get(pos)) {
        if entry.topic == "dir" {
            skipped.add(SkipReason::Dir);
            continue;
        }
        targets.push(ReplaceTarget {
            path: entry.path.clone().into(),
            line: None,
            entry: None,
        });
    }
    Ok(Collected {
        context: ReplaceContext::Frecency,
        targets,
        skipped,
    })
}

/// 静态结果视图：仅 find / grep 结果可替换；`:compare`、`:rename` 预览不支持。
/// 远端视图的结果在 `exec_command_impl` 的远端守卫处已被拒绝，这里再防一手。
fn collect_results(state: &AppState) -> Result<Collected, String> {
    let tab = state.active_tab();
    let results = tab.results.as_ref().expect("调用方已判定 results 存在");
    if matches!(
        results.kind,
        SearchKind::Compare | SearchKind::RenamePreview
    ) {
        return Err("当前结果视图不支持 :replace".to_owned());
    }
    let indices = selection_indices(&tab.tags, &tab.entries, tab.visual_range())
        .unwrap_or_else(|| (0..results.items.len()).collect());
    let mut skipped = SkipCounts::default();
    let mut targets = Vec::new();
    if matches!(tab.location, Location::Remote { .. }) {
        skipped.remote += indices.len();
    } else {
        for idx in indices {
            let Some(item) = results.items.get(idx) else {
                continue;
            };
            targets.push(ReplaceTarget {
                path: item.path.clone(),
                line: item.line,
                entry: None,
            });
        }
    }
    Ok(Collected {
        context: ReplaceContext::Results,
        targets,
        skipped,
    })
}

/// 计划结果。
#[derive(Debug)]
pub(crate) enum PlanOutcome {
    /// 没有可替换目标（文案已含跳过汇总）。
    NoTargets(String),
    Planned(Box<ReplacePlan>),
}

#[derive(Debug)]
pub(crate) struct ReplacePlan {
    /// 会话所属列表；REPLACE-3 起由确认流程消费（回流模式 / 查看区 / grep 列表刷新）。
    #[cfg_attr(not(test), allow(dead_code))]
    pub context: ReplaceContext,
    pub session: ReplaceSession,
}

/// 收集目标 + 计算全部匹配处。pattern / replacement 已确定时调用。
pub(crate) fn plan_replace(
    state: &AppState,
    pattern: &str,
    replacement: &str,
) -> Result<PlanOutcome, String> {
    let collected = collect_targets(state)?;
    if collected.targets.is_empty() {
        return Ok(PlanOutcome::NoTargets(with_skips(
            REPLACE_NO_TARGETS,
            &collected.skipped,
        )));
    }
    let session = ReplaceSession::new(pattern, replacement, &collected.targets, collected.skipped)?;
    if session.total() == 0 {
        // 目标文件全部在读入时被跳过（二进制 / 非 UTF-8 等）时不带「没有匹配」后缀。
        let text = if session.files.is_empty() {
            REPLACE_NO_TARGETS.to_owned()
        } else {
            format!(
                "{REPLACE_NO_TARGETS}（{} 个文件中没有匹配）",
                session.files.len()
            )
        };
        return Ok(PlanOutcome::NoTargets(with_skips(&text, &session.skipped)));
    }
    Ok(PlanOutcome::Planned(Box::new(ReplacePlan {
        context: collected.context,
        session,
    })))
}

/// `:replace` / keymap `replace` 的入口。REPLACE-2 先落地解析、目标收集与计划；
/// 交互输入与逐一确认随 REPLACE-3 接入，这里以计划结果提示代位。
pub(crate) fn start_replace(
    state: &mut AppState,
    arg: Option<&str>,
) -> Result<ExecOutcome, String> {
    let Some(arg) = arg.map(str::trim).filter(|a| !a.is_empty()) else {
        // 无参数：先校验目标列表，让「请先过滤/选择」「无可替换文件」即时可见。
        let collected = collect_targets(state)?;
        if collected.targets.is_empty() {
            return Ok(ExecOutcome::Done {
                msg: Some(with_skips(REPLACE_NO_TARGETS, &collected.skipped)),
            });
        }
        return Ok(ExecOutcome::Done {
            msg: Some(format!(
                "{} 个目标文件（交互输入随 REPLACE-3 落地）",
                collected.targets.len()
            )),
        });
    };
    let (pattern, replacement) = parse_replace_args(arg)?;
    match plan_replace(state, &pattern, &replacement)? {
        PlanOutcome::NoTargets(msg) => Ok(ExecOutcome::Done { msg: Some(msg) }),
        PlanOutcome::Planned(plan) => Ok(ExecOutcome::Done {
            msg: Some(format!(
                "已规划 {} 处匹配（{} 个文件）——逐一确认随 REPLACE-3 落地",
                plan.session.total(),
                plan.session.files.len()
            )),
        }),
    }
}

/// REPLACE-2：从搜索结果视图按 `:` 进入命令模式后的回流（COMMAND-CONTRACT §10 /
/// SEARCH-CONTRACT §3.1）。命令取消或执行完毕（模式回到 Normal）时回结果列表；
/// 命令改变了目录或标签则退出搜索视图。其余模式原样返回。
pub(crate) fn settle_after_command(state: &mut AppState, mode: InputMode) -> InputMode {
    if !matches!(mode, InputMode::Normal) {
        return mode;
    }
    let Some(lf) = state.live_find.as_ref() else {
        return mode;
    };
    let same_place = lf.cmd_origin_tab.is_none_or(|tab| tab == state.active)
        && matches!(state.active_tab().focused_location(), Location::Physical(p) if *p == lf.root);
    if same_place {
        return InputMode::LiveFind {
            normal: true,
            focus_viewer: false,
        };
    }
    if let Some(lf) = state.live_find.take() {
        lf.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    InputMode::Normal
}

/// REPLACE-2：搜索结果视图按 `:` 进入命令模式前记下所在标签（回流判定用）。
pub(crate) fn note_live_find_command_origin(state: &mut AppState) {
    if let Some(lf) = state.live_find.as_mut() {
        lf.cmd_origin_tab = Some(state.active);
    }
}
