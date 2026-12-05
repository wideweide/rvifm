//! `:replace`（REPLACE）：流程状态、按键处理、目标收集与渲染接入——需要读
//! `AppState` 的部分。纯逻辑（参数解析 / 匹配计划 / 应用写盘）在
//! [`crate::replace`]。行为契约见 `docs/COMMAND-CONTRACT.md` §10。

use std::collections::HashSet;
use std::path::Path;

use super::*;
use crate::replace::{
    ItemState, ReplaceContext, ReplaceSession, ReplaceTarget, SkipCounts, SkipReason,
    parse_replace_args,
};
use crate::search::SearchKind;
use crate::state::{LiveFindState, ReplaceFiles, ReplaceGrepUndo, UndoableOp};
use crate::tab::FileItem;

/// 普通目录列表（未过滤、未多选、未标记）上的提示文案。
pub(crate) const REPLACE_NEED_SELECTION: &str = "请先用 = 过滤或 v/t 选择文件";
/// 没有可替换目标时的提示文案。
pub(crate) const REPLACE_NO_TARGETS: &str = "无可替换文件";

/// 流程阶段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplaceStage {
    /// 交互输入：查找模式。
    Pattern,
    /// 交互输入：替换文本（`:grep` 结果列表无参数进入时跳过 Pattern 直接到此）。
    Replacement,
    /// 逐一确认（y/n/l/a/q/u）。
    Confirm,
    /// `a` 的二次确认（将替换 N 处）。
    ConfirmAll,
}

/// 输入阶段已收集、等待 pattern / replacement 确定的目标。
#[derive(Debug)]
pub struct ReplacePending {
    pub targets: Vec<ReplaceTarget>,
    pub skipped: SkipCounts,
}

/// 进入确认流程前列表 / 查看区的状态（流程结束时恢复）。
#[derive(Debug, Default)]
pub struct ReplaceRestore {
    /// 目录列表 / 静态结果：进入前的 view_mode 与焦点栏光标。
    view_mode: bool,
    cursor: usize,
    on_parent_row: bool,
    /// 搜索结果视图：进入前的光标（浏览开关不被流程改动，无需恢复）。
    live_cursor: usize,
    /// frecency：进入前的光标（预览由流程接管显示，不改变用户的预览开关）。
    frec_cursor: usize,
}

/// 进行中的 `:replace` 流程（`AppState.replace`）；`InputMode` 的 Replace*
/// 变体只做标记，数据都在这里。
#[derive(Debug)]
pub struct ReplaceFlow {
    /// 会话所属列表。
    pub context: ReplaceContext,
    pub stage: ReplaceStage,
    /// 已确定的 pattern：`:grep` 结果列表无参数进入时为该次 grep 的模式，
    /// 否则在「查找」阶段提交后写入。
    pub pattern: Option<String>,
    /// 输入阶段的当前输入。
    pub input: String,
    /// 输入阶段的校验结果（正则非法 / 为空）：输入行变红、Enter 不生效。
    pub invalid: bool,
    /// 输入阶段的目标（进入确认后由 session 接管）。
    pub pending: Option<ReplacePending>,
    pub session: Option<ReplaceSession>,
    pub restore: ReplaceRestore,
    /// 确认阶段的即时提示（没有可撤回的替换 / 撤回失败）：追加在进度行末尾，
    /// 下一次按键后清除。
    pub note: Option<String>,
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
/// `:grep` 的范围判定（`scope.rs`）与目标收集共用。
pub(crate) fn selection_indices(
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

/// SCOPE-2：把显式选中的目录展开为其下的文件。遍历口径与 `:find` / `:grep` 相同
/// （尊重 .gitignore / .ignore 与隐藏文件配置，不跟随符号链接）。累计大小超过
/// `budget` 即停止遍历——正式调用传会话的总大小上限，随后 `plan_targets` 会以
/// 同一上限拒绝，不必走完整棵树；测试注入小预算。
pub(crate) fn expand_selected_dir(
    dir: &Path,
    show_hidden: bool,
    budget: u64,
    targets: &mut Vec<ReplaceTarget>,
) {
    let mut total = 0u64;
    crate::search::for_each_file(dir, show_hidden, &mut |path, size| {
        targets.push(ReplaceTarget {
            path: path.to_path_buf(),
            line: None,
            entry: None,
        });
        total += size;
        total <= budget
    });
}

/// 目录列表（焦点 pane）：位置为归档 / 远端时整体跳过。条目级的符号链接跳过；
/// 目录条目只在被显式选中（`t` 标记 / `v` 选区）时展开为其下的文件（SCOPE-2，
/// COMMAND-CONTRACT §10.2），否则跳过。
fn collect_pane(state: &AppState) -> Result<Collected, String> {
    let tab = state.active_tab();
    let entries = tab.focused_entries();
    let selection = selection_indices(tab.focused_tags(), entries, tab.focused_visual_range());
    // 有选中才表达「我要改这些」：选中的目录递归；`=` 过滤得出的全部条目没有
    // 选中，目录照旧跳过。
    let explicit = selection.is_some();
    let indices = match selection {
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
                    // `..` 行不是条目列表里的一项；这里显式排除是防御——它若被当成
                    // 目录展开，等于递归整棵上级树。
                    if explicit && !item.is_link && item.name != ".." {
                        expand_selected_dir(
                            &base.join(&item.name),
                            state.config.show_hidden,
                            crate::replace::REPLACE_MAX_TOTAL_BYTES,
                            &mut targets,
                        );
                    } else {
                        skipped.add(SkipReason::Dir);
                    }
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

/// frecency 面板：可见条目（`v` 选区优先）。目录条目只在被选区选中时展开为其下的
/// 文件（SCOPE-2），否则跳过。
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
    let explicit = pane.visual.is_some();
    let mut skipped = SkipCounts::default();
    let mut targets = Vec::new();
    for entry in positions.iter().filter_map(|&pos| visible.get(pos)) {
        if entry.topic == "dir" {
            if explicit {
                expand_selected_dir(
                    Path::new(&entry.path),
                    state.config.show_hidden,
                    crate::replace::REPLACE_MAX_TOTAL_BYTES,
                    &mut targets,
                );
            } else {
                skipped.add(SkipReason::Dir);
            }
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

/// 目标已知时计算全部匹配处。Err 文案（已含跳过汇总）直接进状态栏：
/// 正则非法 / 没有可替换文件或没有匹配——都不进入确认流程。
pub(crate) fn plan_targets(
    targets: &[ReplaceTarget],
    skipped: SkipCounts,
    pattern: &str,
    replacement: &str,
) -> Result<ReplaceSession, String> {
    if targets.is_empty() {
        return Err(with_skips(REPLACE_NO_TARGETS, &skipped));
    }
    let session = ReplaceSession::new(pattern, replacement, targets, skipped)?;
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
        return Err(with_skips(&text, &session.skipped));
    }
    Ok(session)
}

/// 收集目标 + 计算全部匹配处（pattern / replacement 已确定）。测试与计划
/// 校验用；交互流程走 `begin_confirm` / `input_key`。
#[cfg(test)]
pub(crate) fn plan_replace(
    state: &AppState,
    pattern: &str,
    replacement: &str,
) -> Result<ReplaceSession, String> {
    let collected = collect_targets(state)?;
    plan_targets(&collected.targets, collected.skipped, pattern, replacement)
}

/// `:replace` / keymap `replace` 的入口：有参数直接进确认流程，无参数进交互输入。
/// Ok(`EnterReplace`) = 流程已建立；Err = 状态栏报错，不进入流程。
pub(crate) fn start_replace(
    state: &mut AppState,
    arg: Option<&str>,
) -> Result<ExecOutcome, String> {
    guard(state)?;
    match arg.map(str::trim).filter(|a| !a.is_empty()) {
        Some(arg) => {
            let (pattern, replacement) = parse_replace_args(arg)?;
            begin_confirm(state, &pattern, &replacement)
        }
        None => begin_input(state),
    }
    .map(|()| ExecOutcome::EnterReplace)
}

/// 与 `exec_command_impl` 的只读守卫同口径——keymap 入口不经过命令守卫，
/// 两条入口在树视图 / `..` 行 / 远端视图上的拒绝理由保持一致。搜索结果视图
/// 内只看结果列表，底层目录列表的这两项状态不参与。
fn guard(state: &AppState) -> Result<(), String> {
    let tab = state.active_tab();
    let in_search_view = state.live_find.is_some();
    if !in_search_view && tab.in_tree() {
        return Err("树视图为只读浏览（:tree 退出）: replace".to_owned());
    }
    if !in_search_view && tab.on_parent_row {
        return Err("`..` 行仅导航（j 向下离开）: replace".to_owned());
    }
    if matches!(tab.location, Location::Remote { .. }) {
        return Err("远端不支持: replace".to_owned());
    }
    Ok(())
}

/// 无参数形式：交互输入。先收集目标并做条目级校验，让「请先过滤/选择」
/// 「无可替换文件」即时可见；`:grep` 结果列表复用该次 grep 的 pattern，
/// 直接进入「替换为」阶段。
fn begin_input(state: &mut AppState) -> Result<(), String> {
    let collected = collect_targets(state)?;
    if collected.targets.is_empty() {
        return Err(with_skips(REPLACE_NO_TARGETS, &collected.skipped));
    }
    let grep_pattern = match state.live_find.as_ref() {
        Some(lf)
            if collected.context == ReplaceContext::LiveFind && lf.mode == SearchKind::Grep =>
        {
            Some(lf.query.clone())
        }
        _ => None,
    };
    let stage = if grep_pattern.is_some() {
        ReplaceStage::Replacement
    } else {
        ReplaceStage::Pattern
    };
    state.replace = Some(ReplaceFlow {
        context: collected.context,
        stage,
        pattern: grep_pattern,
        input: String::new(),
        invalid: input_invalid(stage, ""),
        pending: Some(ReplacePending {
            targets: collected.targets,
            skipped: collected.skipped,
        }),
        session: None,
        restore: ReplaceRestore::default(),
        note: None,
    });
    Ok(())
}

/// pattern / replacement 已确定：收集目标、计算匹配处并进入逐一确认。
fn begin_confirm(state: &mut AppState, pattern: &str, replacement: &str) -> Result<(), String> {
    let collected = collect_targets(state)?;
    let session = plan_targets(&collected.targets, collected.skipped, pattern, replacement)?;
    state.replace = Some(ReplaceFlow {
        context: collected.context,
        stage: ReplaceStage::Confirm,
        pattern: Some(pattern.to_owned()),
        input: String::new(),
        invalid: false,
        pending: None,
        session: Some(session),
        restore: ReplaceRestore::default(),
        note: None,
    });
    enter_confirm_view(state);
    Ok(())
}

/// 流程当前对应的输入模式。
pub(crate) fn mode_for(state: &AppState) -> InputMode {
    match state.replace.as_ref().map(|flow| flow.stage) {
        Some(ReplaceStage::Pattern | ReplaceStage::Replacement) => InputMode::ReplaceInput,
        Some(ReplaceStage::ConfirmAll) => InputMode::ReplaceConfirmAll,
        _ => InputMode::ReplaceConfirm,
    }
}

/// 流程结束后的回流模式：搜索结果视图回 S2（结果列表焦点），其余回 Normal。
pub(crate) fn rest_mode(state: &AppState) -> InputMode {
    if state.live_find.is_some() {
        InputMode::LiveFind {
            normal: true,
            focus_viewer: false,
        }
    } else {
        InputMode::Normal
    }
}

pub(crate) fn is_replace_mode(mode: &InputMode) -> bool {
    matches!(
        mode,
        InputMode::ReplaceInput | InputMode::ReplaceConfirm | InputMode::ReplaceConfirmAll
    )
}

/// 输入阶段的校验：`查找:` 阶段要求非空且是合法正则；`替换为:` 阶段任意（含空）。
fn input_invalid(stage: ReplaceStage, input: &str) -> bool {
    stage == ReplaceStage::Pattern && (input.is_empty() || regex::Regex::new(input).is_err())
}

/// 输入阶段按键结果。
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum InputOutcome {
    /// 留在输入阶段（同一阶段或进入下一阶段）。
    Stay,
    /// pattern / replacement 已确定并算出匹配处，进入逐一确认。
    EnterConfirm,
    /// 取消（Esc），或输入提交后无法进入确认（没有匹配等；文案进 `msg`）。
    Cancel,
}

/// 交互输入按键（COMMAND-CONTRACT §10.4）。
pub(crate) fn input_key(
    state: &mut AppState,
    msg: &mut Option<String>,
    key: KeyEvent,
) -> InputOutcome {
    // 阶段 1：编辑输入并决定动作（只借流程状态）。
    enum Action {
        Stay,
        Cancel,
        Plan(String, String),
    }
    let action = {
        let Some(flow) = state.replace.as_mut() else {
            return InputOutcome::Cancel;
        };
        // Ctrl-C 取消（其余带修饰键的字符不进输入）。
        if key.kind == KeyEventKind::Press
            && key.code == KeyCode::Char('c')
            && key.modifiers.contains(KeyModifiers::CONTROL)
        {
            Action::Cancel
        } else {
            match command_input(&mut flow.input, key) {
                CmdInput::Cancel => Action::Cancel,
                CmdInput::Continue => {
                    flow.invalid = input_invalid(flow.stage, &flow.input);
                    Action::Stay
                }
                CmdInput::Submit => {
                    if flow.invalid {
                        // Enter 不生效。
                        Action::Stay
                    } else if flow.stage == ReplaceStage::Pattern {
                        flow.pattern = Some(std::mem::take(&mut flow.input));
                        flow.stage = ReplaceStage::Replacement;
                        flow.invalid = false;
                        Action::Stay
                    } else {
                        let pattern = flow.pattern.clone().unwrap_or_default();
                        Action::Plan(pattern, std::mem::take(&mut flow.input))
                    }
                }
            }
        }
    };
    match action {
        Action::Stay => InputOutcome::Stay,
        Action::Cancel => {
            state.replace = None;
            *msg = None;
            InputOutcome::Cancel
        }
        Action::Plan(pattern, replacement) => {
            let (targets, skipped) = {
                let Some(flow) = state.replace.as_mut() else {
                    return InputOutcome::Cancel;
                };
                let Some(pending) = flow.pending.take() else {
                    return InputOutcome::Cancel;
                };
                (pending.targets, pending.skipped)
            };
            match plan_targets(&targets, skipped, &pattern, &replacement) {
                Ok(session) => {
                    let Some(flow) = state.replace.as_mut() else {
                        return InputOutcome::Cancel;
                    };
                    flow.stage = ReplaceStage::Confirm;
                    flow.pattern = Some(pattern);
                    flow.session = Some(session);
                    enter_confirm_view(state);
                    InputOutcome::EnterConfirm
                }
                Err(text) => {
                    state.replace = None;
                    *msg = Some(text);
                    InputOutcome::Cancel
                }
            }
        }
    }
}

/// 确认阶段按键结果。
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ConfirmOutcome {
    Stay,
    /// `a`：进入二次确认。
    PromptAll,
    /// 二次确认被否：退回逐一确认（停在当前处）。
    BackToConfirm,
    /// 流程结束（替换完最后一处 / `q` / `Esc` / `Ctrl-C` / 全部替换完成）。
    Exit,
}

/// 确认阶段按键（COMMAND-CONTRACT §10.5）。写入失败由会话计入失败数，
/// 不中断流程、不提权。
pub(crate) fn confirm_key(state: &mut AppState, key: KeyEvent) -> ConfirmOutcome {
    if key.kind != KeyEventKind::Press {
        return ConfirmOutcome::Stay;
    }
    let stage = state.replace.as_ref().map(|flow| flow.stage);
    match stage {
        Some(ReplaceStage::ConfirmAll) => match key.code {
            KeyCode::Char('y') | KeyCode::Enter => {
                // Windows 不允许写被 mmap 映射的文件：全部替换前释放视口映射。
                state.viewport_text = None;
                if let Some(session) = state
                    .replace
                    .as_mut()
                    .and_then(|flow| flow.session.as_mut())
                {
                    session.apply_rest();
                }
                ConfirmOutcome::Exit
            }
            _ => {
                if let Some(flow) = state.replace.as_mut() {
                    flow.stage = ReplaceStage::Confirm;
                }
                ConfirmOutcome::BackToConfirm
            }
        },
        Some(ReplaceStage::Confirm) => {
            // 即时提示（没有可撤回 / 撤回失败）只保留到下一次按键。
            if let Some(flow) = state.replace.as_mut() {
                flow.note = None;
            }
            match key.code {
                KeyCode::Char('y') => {
                    replace_current(state);
                    after_step(state)
                }
                // REPLACE-CONF-3：替换这一处并退出；写入失败同样退出，由会话计失败。
                KeyCode::Char('l') => {
                    replace_current(state);
                    ConfirmOutcome::Exit
                }
                KeyCode::Char('u') => undo_last(state),
                KeyCode::Char('n') => {
                    if let Some(session) = state
                        .replace
                        .as_mut()
                        .and_then(|flow| flow.session.as_mut())
                    {
                        session.no();
                    }
                    after_step(state)
                }
                KeyCode::Char('a') => {
                    if let Some(flow) = state.replace.as_mut() {
                        flow.stage = ReplaceStage::ConfirmAll;
                    }
                    ConfirmOutcome::PromptAll
                }
                KeyCode::Esc | KeyCode::Char('q') => ConfirmOutcome::Exit,
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    ConfirmOutcome::Exit
                }
                _ => ConfirmOutcome::Stay,
            }
        }
        _ => ConfirmOutcome::Exit,
    }
}

/// `u`：撤回最近一处已替换的匹配并写盘，光标回到该处（COMMAND-CONTRACT §10.5）。
/// 没有可撤回的替换 / 撤回写盘失败时留在原处，进度行末尾带一句说明。
fn undo_last(state: &mut AppState) -> ConfirmOutcome {
    // 撤回要写盘：被撤回处的文件可能正被 mmap 视口映射（Windows 不允许写被
    // 映射的文件）。
    state.viewport_text = None;
    let outcome = match state
        .replace
        .as_mut()
        .and_then(|flow| flow.session.as_mut())
    {
        Some(session) => session.undo_last_replaced(),
        None => return ConfirmOutcome::Exit,
    };
    if let Some(flow) = state.replace.as_mut() {
        flow.note = match &outcome {
            Ok(true) => None,
            Ok(false) => Some("没有可撤回的替换".to_owned()),
            Err(_) => Some("撤回失败：该处保持已替换".to_owned()),
        };
    }
    if matches!(outcome, Ok(true)) {
        sync_list_cursor(state);
    }
    ConfirmOutcome::Stay
}

/// 替换当前这一处并写盘（`y` / `l` 共用）。写入失败由会话计失败数，
/// 文件保持原样。
fn replace_current(state: &mut AppState) {
    unmap_current(state);
    if let Some(session) = state
        .replace
        .as_mut()
        .and_then(|flow| flow.session.as_mut())
    {
        let _ = session.yes();
    }
}

/// 一处处理完之后：全部处理完则结束，否则让列表光标跟上当前处。
fn after_step(state: &mut AppState) -> ConfirmOutcome {
    let done = state
        .replace
        .as_ref()
        .is_none_or(|flow| flow.session.as_ref().is_none_or(|s| s.is_done()));
    if done {
        ConfirmOutcome::Exit
    } else {
        sync_list_cursor(state);
        ConfirmOutcome::Stay
    }
}

/// 写盘前释放当前文件的只读 mmap 视口（Windows 不允许写被映射的文件）。
fn unmap_current(state: &mut AppState) {
    let path = state
        .replace
        .as_ref()
        .and_then(|flow| flow.session.as_ref())
        .and_then(|s| s.current_path())
        .map(Path::to_path_buf);
    if let Some(path) = path
        && state
            .viewport_text
            .as_ref()
            .is_some_and(|v| v.path() == path.as_path())
    {
        state.viewport_text = None;
    }
}

/// 流程结束（替换完成 / 中途退出 / 取消）：恢复进入前的列表与查看区状态，
/// 刷新 `:grep` 结果列表，把有替换发生的会话作为一个单元入撤销栈；返回状态栏
/// 汇总（输入阶段取消时为 None）。
pub(crate) fn finish(state: &mut AppState) -> Option<String> {
    let flow = state.replace.take()?;
    match flow.context {
        ReplaceContext::LiveFind => {
            if let Some(lf) = state.live_find.as_mut() {
                lf.cursor = flow
                    .restore
                    .live_cursor
                    .min(lf.filtered.len().saturating_sub(1));
            }
        }
        ReplaceContext::Pane | ReplaceContext::Results => {
            let tab = state.active_tab_mut();
            let right = tab.focus == crate::tab::Focus::Right;
            tab.view_mode = flow.restore.view_mode;
            tab.viewer_pending = None;
            let last = if right {
                tab.right.entries.len()
            } else {
                tab.entries.len()
            }
            .saturating_sub(1);
            let cursor = flow.restore.cursor.min(last);
            if right {
                tab.right.cursor = cursor;
                tab.right.on_parent_row = flow.restore.on_parent_row;
            } else {
                tab.cursor = cursor;
                tab.on_parent_row = flow.restore.on_parent_row;
            }
        }
        ReplaceContext::Frecency => {
            if let Some(pane) = state.active_tab_mut().pane_frecency.as_mut() {
                pane.cursor = flow
                    .restore
                    .frec_cursor
                    .min(pane.entries.len().saturating_sub(1));
            }
        }
    }
    let session = flow.session?;
    // REPLACE-4：grep 结果列表——被改行的条目更新行内容 / 不再匹配则移除。
    let mut grep_undo = None;
    if flow.context == ReplaceContext::LiveFind
        && let Some(lf) = state.live_find.as_mut()
    {
        let changes = refresh_grep_entries(lf, &session);
        lf.sync_preview_to_selection();
        if !changes.updated.is_empty() || !changes.removed.is_empty() {
            grep_undo = Some(changes);
        }
    }
    let files = session.touched_files();
    if files.is_empty() {
        // 没有任何替换发生：不入撤销栈。
        return Some(session.summary());
    }
    invalidate_previews(state);
    if flow.context == ReplaceContext::Pane {
        // 目录列表：被改文件的大小 / 修改时间列重读。
        let cfg = state.config.clone();
        let tab = state.active_tab_mut();
        if tab.focus == crate::tab::Focus::Right {
            let _ = tab.right.refresh(cfg);
        } else {
            let _ = tab.refresh(cfg);
        }
    }
    let path = files[0].0.clone();
    state.undo_stack.push(UndoableOp::ReplaceSession {
        tab_id: state.active,
        path,
        files: ReplaceFiles(files),
        count: session.replaced_count(),
        context: flow.context,
        grep: grep_undo,
    });
    Some(session.summary())
}

/// `:grep` 结果列表在替换后的刷新（COMMAND-CONTRACT §10.6）：被改行的条目仍
/// 匹配 **grep 模式**（不是替换 pattern）→ 更新行内容；不再匹配 → 从列表移除。
/// 返回可撤销的列表变化。
fn refresh_grep_entries(lf: &mut LiveFindState, session: &ReplaceSession) -> ReplaceGrepUndo {
    let mut changes = ReplaceGrepUndo {
        session: lf.id,
        updated: Vec::new(),
        removed: Vec::new(),
    };
    let Ok(query) = regex::Regex::new(&lf.query) else {
        return changes;
    };
    let mut seen = HashSet::new();
    let mut removed_pos = Vec::new();
    for (item, status) in session.items.iter().zip(&session.states) {
        if *status != ItemState::Replaced {
            continue;
        }
        let Some(entry) = item.entry else {
            continue;
        };
        // 同一行的多处替换只处理一次条目。
        if !seen.insert(entry) {
            continue;
        }
        let Some(old_text) = lf.all.get(entry).map(|result| result.text.clone()) else {
            continue;
        };
        let Some(line) = session.line_after(item) else {
            continue;
        };
        let Some(pos) = lf.filtered.iter().position(|&idx| idx == entry) else {
            continue;
        };
        if query.is_match(&line) {
            if old_text != line {
                lf.all[entry].text = line;
                changes.updated.push((entry, old_text));
            }
        } else {
            changes.removed.push((entry, old_text));
            removed_pos.push(pos);
        }
    }
    // 从后往前移除，位置互不影响；t 标记 / v 选区 / 光标随位置平移。
    removed_pos.sort_unstable();
    for pos in removed_pos.into_iter().rev() {
        remove_filtered_pos(lf, pos);
    }
    changes
}

/// 从 `filtered` 下标 `pos` 处移除一个条目，并平移按位置记录的标记 / 选区 / 光标。
fn remove_filtered_pos(lf: &mut LiveFindState, pos: usize) {
    lf.filtered.remove(pos);
    let tags = std::mem::take(&mut lf.tags);
    lf.tags = tags
        .into_iter()
        .filter(|&tag| tag != pos)
        .map(|tag| if tag > pos { tag - 1 } else { tag })
        .collect();
    lf.visual = lf
        .visual
        .map(|anchor| if anchor > pos { anchor - 1 } else { anchor });
    if lf.cursor > pos {
        lf.cursor -= 1;
    }
}

/// 替换写盘后的预览失效：文本预览缓存整体清空 + 释放大文件 mmap 视口。
/// WHY 清空而不是按 key 失效：同长替换在同一秒内完成时 (路径, mtime 秒, 大小)
/// 缓存键不变。
fn invalidate_previews(state: &mut AppState) {
    state.viewport_text = None;
    if let Ok(mut cache) = state.text_preview_cache.try_borrow_mut() {
        cache.clear();
    }
}

/// 撤销 `:replace` 会话后的收尾（COMMAND-CONTRACT §10.6）：文本预览缓存失效；
/// `:grep` 结果列表仍开着（同一标签、同一会话）时恢复被移除的条目与原行内容。
pub(crate) fn after_undo(state: &mut AppState, tab_id: usize, grep: Option<&ReplaceGrepUndo>) {
    invalidate_previews(state);
    let Some(changes) = grep else {
        return;
    };
    if state.active != tab_id {
        return;
    }
    let Some(lf) = state.live_find.as_mut() else {
        return;
    };
    // 列表已关闭后重新 grep 过：下标不再对应，只还原文件（undo_op 已做）。
    if lf.id != changes.session {
        return;
    }
    for (entry, text) in changes.updated.iter().chain(&changes.removed) {
        if let Some(item) = lf.all.get_mut(*entry) {
            item.text = text.clone();
        }
    }
    let mut restored: Vec<usize> = changes
        .removed
        .iter()
        .map(|(entry, _)| *entry)
        .filter(|entry| !lf.filtered.contains(entry))
        .collect();
    restored.sort_unstable();
    for entry in restored {
        let pos = lf.filtered.partition_point(|&idx| idx < entry);
        lf.filtered.insert(pos, entry);
    }
    // 条目位置整体平移：按位置记录的 t 标记 / v 选区不再对应原条目，清空。
    lf.tags.clear();
    lf.visual = None;
    lf.cursor = lf.cursor.min(lf.filtered.len().saturating_sub(1));
    lf.sync_preview_to_selection();
}

/// 进入确认流程：保存并切换列表 / 查看区状态（对侧查看区显示当前文件），
/// 列表光标停到第一处所在条目。
pub(crate) fn enter_confirm_view(state: &mut AppState) {
    let mut restore = ReplaceRestore::default();
    match state.replace.as_ref().map(|flow| flow.context) {
        Some(ReplaceContext::LiveFind) => {
            if let Some(lf) = state.live_find.as_mut() {
                restore.live_cursor = lf.cursor;
            }
        }
        Some(ReplaceContext::Pane | ReplaceContext::Results) => {
            let tab = state.active_tab_mut();
            restore.view_mode = tab.view_mode;
            if tab.focus == crate::tab::Focus::Right {
                restore.cursor = tab.right.cursor;
                restore.on_parent_row = tab.right.on_parent_row;
                tab.right.on_parent_row = false;
            } else {
                restore.cursor = tab.cursor;
                restore.on_parent_row = tab.on_parent_row;
                tab.on_parent_row = false;
            }
            tab.view_mode = true;
            tab.preview_focus = false;
            tab.viewer_pending = None;
        }
        _ => {}
    }
    if let Some(flow) = state.replace.as_mut() {
        flow.restore = restore;
    }
    sync_list_cursor(state);
}

/// 列表光标停到当前匹配处所在的条目（COMMAND-CONTRACT §10.5）。
pub(crate) fn sync_list_cursor(state: &mut AppState) {
    let Some(flow) = state.replace.as_ref() else {
        return;
    };
    let Some(session) = flow.session.as_ref() else {
        return;
    };
    let Some(path) = session.current_path().map(Path::to_path_buf) else {
        return;
    };
    let line = session.current().map(|item| item.line);
    let context = flow.context;
    match context {
        ReplaceContext::LiveFind => {
            if let Some(lf) = state.live_find.as_mut() {
                // 优先同文件同行（grep 一行一条目），其次同文件。
                let by_line = lf
                    .filtered
                    .iter()
                    .position(|&i| lf.all[i].path == path && lf.all[i].line == line);
                let by_path = lf.filtered.iter().position(|&i| lf.all[i].path == path);
                if let Some(pos) = by_line.or(by_path) {
                    lf.cursor = pos;
                }
            }
        }
        ReplaceContext::Pane => {
            let tab = state.active_tab_mut();
            let Location::Physical(base) = tab.focused_location() else {
                return;
            };
            let base = base.clone();
            let found = tab
                .focused_entries()
                .iter()
                .position(|item| base.join(&item.name) == path);
            if let Some(idx) = found {
                if tab.focus == crate::tab::Focus::Right {
                    tab.right.cursor = idx;
                    tab.right.on_parent_row = false;
                } else {
                    tab.cursor = idx;
                    tab.on_parent_row = false;
                }
            }
        }
        ReplaceContext::Results => {
            let tab = state.active_tab_mut();
            let found = tab
                .results
                .as_ref()
                .and_then(|results| results.items.iter().position(|item| item.path == path));
            if let Some(idx) = found {
                tab.cursor = idx;
                tab.on_parent_row = false;
            }
        }
        ReplaceContext::Frecency => {
            if let Some(pane) = state.active_tab_mut().pane_frecency.as_mut() {
                let found = super::exec::filter_jump(&pane.entries, &pane.query)
                    .iter()
                    .position(|entry| Path::new(&entry.path) == path);
                if let Some(idx) = found {
                    pane.cursor = idx;
                }
            }
        }
    }
}

/// 确认流程期间对侧查看区是否接管显示（目录列表 / 静态结果视图）。
pub(crate) fn viewer_in_pane(state: &AppState) -> bool {
    state.replace.as_ref().is_some_and(|flow| {
        flow.session.is_some()
            && matches!(flow.context, ReplaceContext::Pane | ReplaceContext::Results)
    })
}

/// 确认流程期间对侧查看区是否接管显示（frecency 面板）。
pub(crate) fn viewer_in_frecency(state: &AppState) -> bool {
    viewer_in(state, ReplaceContext::Frecency)
}

/// 确认流程期间对侧查看区是否接管显示（搜索结果视图）。
pub(crate) fn viewer_in_live_find(state: &AppState) -> bool {
    viewer_in(state, ReplaceContext::LiveFind)
}

fn viewer_in(state: &AppState, context: ReplaceContext) -> bool {
    state
        .replace
        .as_ref()
        .is_some_and(|flow| flow.session.is_some() && flow.context == context)
}

/// 提示行文案与合法性（COMMAND-CONTRACT §10.4/§10.5）：输入阶段的输入行，
/// 或确认阶段的进度 `替换 N/M · file:line · y/n/l/a/q/u`。第二个值 = 输入非法
/// （输入行变红）。
pub(crate) fn hint(state: &AppState) -> Option<(String, bool)> {
    let flow = state.replace.as_ref()?;
    let text = match flow.stage {
        ReplaceStage::Pattern => {
            if flow.invalid {
                format!(
                    "查找: {}▏  [正则无效或为空：Enter 不生效 · Esc 取消]",
                    flow.input
                )
            } else {
                format!("查找: {}▏  [Enter 下一步 · Esc 取消]", flow.input)
            }
        }
        ReplaceStage::Replacement => {
            format!("替换为: {}▏  [Enter 开始确认 · Esc 取消]", flow.input)
        }
        ReplaceStage::Confirm => {
            let session = flow.session.as_ref()?;
            let (file, line) = session.current_position()?;
            let mut text = format!(
                "替换 {}/{} · {file}:{line} · y/n/l/a/q/u",
                session.cursor + 1,
                session.total()
            );
            if let Some(note) = &flow.note {
                text.push_str(" · ");
                text.push_str(note);
            }
            text
        }
        ReplaceStage::ConfirmAll => {
            let session = flow.session.as_ref()?;
            format!(
                "将替换 {} 处，确认？ [y=全部替换 其它键=返回]",
                session.remaining()
            )
        }
    };
    Some((text, flow.invalid))
}

/// 状态栏中段：流程期间的输入行 / 进度提示（不新增模式名——badge 由调用方
/// 按上下文取）。None = 没有进行中的流程。
pub(crate) fn status_body(state: &AppState) -> Option<Vec<Span<'static>>> {
    let (text, invalid) = hint(state)?;
    Some(vec![if invalid {
        Span::styled(
            text,
            Style::new().fg(Color::Red).add_modifier(Modifier::BOLD),
        )
    } else {
        Span::from(text)
    }])
}

/// 确认流程查看区的标题：`路径 · 替换确认`。栏宽放不下时从左侧省略路径，
/// 文件名与「· 替换确认」始终可见——macOS、Windows 的临时目录很长，窄栏下
/// 整段被栏宽裁掉后看不到正在确认哪个文件。
pub(crate) fn viewer_title_label(path: &std::path::Path, width: u16) -> String {
    const SUFFIX: &str = " · 替换确认";
    let path_text = path.display().to_string().replace('\\', "/");
    let full = format!("{path_text}{SUFFIX}");
    let width = usize::from(width);
    if unicode_width::UnicodeWidthStr::width(full.as_str()) <= width {
        return full;
    }
    // 1 列留给省略号，其余宽度给路径尾部。
    let budget = width
        .saturating_sub(unicode_width::UnicodeWidthStr::width(SUFFIX))
        .saturating_sub(1);
    let mut tail = String::new();
    let mut used = 0usize;
    for ch in path_text.chars().rev() {
        let w = unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0);
        if used + w > budget {
            break;
        }
        used += w;
        tail.insert(0, ch);
    }
    format!("…{tail}{SUFFIX}")
}

/// 确认流程的对侧查看区：显示会话内存中的当前文件（已替换处即时可见），
/// 定位到匹配行并高亮当前匹配处。样式与查看区同源（标题 / 行号 gutter /
/// 语法高亮 / 黄底黑字命中叠加）；不接收查看区按键。
pub(crate) fn render_viewer(frame: &mut Frame, state: &AppState, area: ratatui::layout::Rect) {
    let Some(session) = state
        .replace
        .as_ref()
        .and_then(|flow| flow.session.as_ref())
    else {
        return;
    };
    let (Some(item), Some((start, end)), Some(path)) = (
        session.current(),
        session.current_span(),
        session.current_path(),
    ) else {
        return;
    };
    let Some(file) = session.files.get(item.file) else {
        return;
    };
    if area.width < 8 || area.height < 4 {
        return;
    }
    let title_label = viewer_title_label(path, area.width);
    let [title_area, box_area] =
        Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(area);
    frame.render_widget(ratatui::widgets::Clear, title_area);
    frame.render_widget(
        Paragraph::new(Line::from(title_label)).style(vifm_style("TopLineSel")),
        title_area,
    );
    let box_block = ratatui::widgets::Block::bordered().border_style(pane_border_style(true));
    let inner = box_block.inner(box_area);
    frame.render_widget(box_block, box_area);
    if inner.width < 4 || inner.height == 0 {
        return;
    }
    let height = inner.height as usize;
    let width = inner.width as usize;
    // 匹配行落在视口靠上位置（上方留 3 行上下文）。
    let context_lines = 3usize;
    let top = item.line.saturating_sub(1).saturating_sub(context_lines);
    let dark = crate::theme::active_variant() != opaline::schema::ThemeVariant::Light;
    let first = file.line_content(top + 1).unwrap_or("");
    let mut highlighter = crate::highlight::Highlighter::for_path(path, first, dark);
    let mut out: Vec<Line> = Vec::with_capacity(height);
    for offset in 0..height {
        let lineno = top + offset + 1;
        let Some(line) = file.line_content(lineno) else {
            break;
        };
        let is_current = lineno == item.line;
        let gutter = if is_current {
            format!("{lineno:>4} ▶ ")
        } else {
            format!("{lineno:>4} │ ")
        };
        let mut spans = vec![Span::styled(
            gutter,
            Style::new().add_modifier(Modifier::DIM),
        )];
        let display: String = line.chars().take(width).collect();
        let mut content_spans: Vec<Span<'static>> = match highlighter.as_mut() {
            Some(h) => {
                let toks = h.highlight_line(line);
                if toks.is_empty() {
                    vec![Span::from(display)]
                } else {
                    toks.into_iter()
                        .map(|(tok, st)| Span::styled(tok, st))
                        .collect()
                }
            }
            None => vec![Span::from(display)],
        };
        if is_current {
            content_spans = crate::app::preview::overlay_query_spans(content_spans, start, end);
        }
        spans.extend(content_spans);
        out.push(Line::from(spans));
    }
    frame.render_widget(Paragraph::new(out), inner);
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
