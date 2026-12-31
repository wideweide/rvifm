//! SCOPE-1：`:grep` 的检索范围判定（SEARCH-CONTRACT §1.1）。
//!
//! 规则与 `:replace` 的目标收集同构（[`super::replace`]）：有标记 / 选区取选中
//! 条目；否则普通目录列表整目录递归、其它列表取列表内的文件条目。目录条目只在
//! 被显式选中时递归——列表里没被选中的目录跳过并计数（进状态栏提示）。
//! `..` 行与符号链接永不参与：`..` 是「上级目录」的替身，按目录展开等于递归
//! 整棵上级树。

use std::collections::BTreeSet;
use std::path::PathBuf;

use super::*;
use crate::search::{GrepScope, ScopeNote, SearchKind};

/// 当前列表的 `:grep` 检索范围与范围说明。Err 文案直接进状态栏。
pub(crate) fn grep_scope(state: &AppState) -> Result<(GrepScope, ScopeNote), String> {
    let tab = state.active_tab();
    if let Some(lf) = state.live_find.as_ref() {
        // `:grep` 结果列表内：新搜索，回原目录递归。
        if lf.mode == SearchKind::Grep {
            return Ok((GrepScope::Dir(base(state)?), ScopeNote::default()));
        }
        // `O`（实时递归查找）列表。
        let (positions, explicit) =
            selected_positions(&lf.tags, lf.visual, lf.cursor, lf.filtered.len());
        return Ok(roots_from_list(positions, explicit, |pos| {
            lf.filtered
                .get(pos)
                .and_then(|&i| lf.all.get(i))
                .map(|it| (it.path.clone(), it.path.is_dir()))
        }));
    }
    if let Some(results) = tab.results.as_ref() {
        // 静态结果视图：仅 `:find` 结果是文件列表；compare / rename 预览回原目录。
        if results.kind == SearchKind::Find {
            let (positions, explicit) = match super::replace::selection_indices(
                &tab.tags,
                &tab.entries,
                tab.visual_range(),
            ) {
                Some(indices) => (indices, true),
                None => ((0..results.items.len()).collect(), false),
            };
            return Ok(roots_from_list(positions, explicit, |idx| {
                results
                    .items
                    .get(idx)
                    .map(|it| (it.path.clone(), it.path.is_dir()))
            }));
        }
        return Ok((GrepScope::Dir(base(state)?), ScopeNote::default()));
    }
    if let Some(pane) = tab.pane_frecency.as_ref() {
        // frecency 面板：只有 `v` 选区（锚点对可见结果下标），没有标记集合。
        let visible = super::exec::filter_frecency_pane(pane);
        let (positions, explicit) =
            selected_positions(&BTreeSet::new(), pane.visual, pane.cursor, visible.len());
        return Ok(roots_from_list(positions, explicit, |pos| {
            visible
                .get(pos)
                .map(|e| (PathBuf::from(&e.path), e.topic == "dir"))
        }));
    }
    // 普通目录列表：无选中 → 整目录递归（不看 `=` 过滤）。
    // GREP-PARENT-1：光标停在 `..` 行时 `..` 不参与选区/标记，按当前目录递归。
    let base = base(state)?;
    let on_parent_row = match tab.focus {
        crate::tab::Focus::Right => tab.right.on_parent_row,
        crate::tab::Focus::Left => tab.on_parent_row,
    };
    if on_parent_row {
        return Ok((GrepScope::Dir(base), ScopeNote::default()));
    }
    let entries = tab.focused_entries();
    let Some(indices) =
        super::replace::selection_indices(tab.focused_tags(), entries, tab.focused_visual_range())
    else {
        return Ok((GrepScope::Dir(base), ScopeNote::default()));
    };
    Ok(roots_from_list(indices, true, |idx| {
        entries.get(idx).and_then(|item| {
            let eligible = item.name != ".." && !item.is_link;
            eligible.then(|| (base.join(&item.name), item.is_dir))
        })
    }))
}

fn base(state: &AppState) -> Result<PathBuf, String> {
    super::exec::physical_base(state)
}

/// 列表的下标选择：标记优先于选区；都没有时取全部。返回 (下标, 是否显式选中)。
fn selected_positions(
    tags: &BTreeSet<usize>,
    visual: Option<usize>,
    cursor: usize,
    len: usize,
) -> (Vec<usize>, bool) {
    if !tags.is_empty() {
        return (tags.iter().copied().collect(), true);
    }
    if let Some(anchor) = visual {
        let lo = anchor.min(cursor);
        let hi = anchor.max(cursor).min(len.saturating_sub(1));
        return ((lo..=hi).collect(), true);
    }
    ((0..len).collect(), false)
}

/// 列表条目 → 检索根。`entry` 返回条目的 (路径, 是否目录)，None 表示不参与
/// （`..` 行、符号链接）。目录只在显式选中时成为根，否则计入跳过。
fn roots_from_list(
    positions: Vec<usize>,
    explicit: bool,
    entry: impl Fn(usize) -> Option<(PathBuf, bool)>,
) -> (GrepScope, ScopeNote) {
    let mut note = ScopeNote {
        explicit,
        ..ScopeNote::default()
    };
    let mut roots = Vec::new();
    for pos in positions {
        let Some((path, is_dir)) = entry(pos) else {
            continue;
        };
        if is_dir {
            if !explicit {
                note.skipped_dirs += 1;
                continue;
            }
            note.dirs += 1;
        } else {
            note.files += 1;
        }
        roots.push(path);
    }
    (GrepScope::Roots(crate::search::prune_roots(roots)), note)
}
