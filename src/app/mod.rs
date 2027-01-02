//! 事件循环：绘制目录列表与状态栏 → 阻塞等待事件 → 分发按键。
//!
//! M1-3 起支持多键序列（`g` 前缀：`gg`）；M1-5 起支持多标签
//! （`gt`/`gT`/`N gt`）与最小命令行（`:tabnew` / `:tabclose` / `:tabmove`；
//! 统一命令解析在 M5-4 接入）。

pub(crate) use ratatui::Frame;
pub(crate) use ratatui::crossterm::event::{
    self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent,
    MouseEventKind,
};
pub(crate) use ratatui::layout::{Constraint, Layout};
pub(crate) use ratatui::style::{Color, Modifier, Style};
pub(crate) use ratatui::text::{Line, Span};
pub(crate) use ratatui::widgets::{List, ListItem, ListState, Paragraph};

pub(crate) use std::path::{Path, PathBuf};

pub(crate) use crate::keymap::Action;
pub(crate) use crate::state::AppState;
pub(crate) use crate::tab::{Location, SearchState, Tab};
pub(crate) use crate::{config, ops};

/// RECENT-2：由跳转来源构造焦点 pane frecency 面板状态——`:recent` 以
/// Recent 排序模式打开，`:j`/`:J`/`o` 以默认 Frecency 模式打开。
pub(crate) fn frecency_pane_for_jump(
    kind: JumpKind,
    entries: Vec<crate::frecency::ScoredEntry>,
) -> crate::tab::FrecencyPane {
    crate::tab::FrecencyPane {
        sort_mode: if kind == JumpKind::Recent {
            crate::tab::FrecencySortMode::Recent
        } else {
            crate::tab::FrecencySortMode::Frecency
        },
        entries,
        query: String::new(),
        cursor: 0,
        normal: false,
        g_pending: None,
        z_pending: false,
        preview_zoom: false,
        preview_metadata_only: false,
        preview_focus: false,
        preview_open: false,
        preview_scroll: 0,
        preview_query: None,
        preview_match: 0,
        d_pending: false,
        y_pending: false,
        y_count: None,
        last_deleted: None,
        r_pending: false,
        last_keyword: None,
        visual: None,
        last_deleted_many: Vec::new(),
        pending_confirm: None,
        preview_visual: None,
        preview_y_pending: false,
        preview_last_path: None,
        preview_debounce_since: None,
    }
}

pub(crate) mod docker_ui;
/// 判断按键是否请求退出：`q` 或 `Ctrl-C`。
// AUDIT-5：app.rs 按职责分片（keys/exec/jobs/render/preview）——类型与
// 事件循环 run() 留在根模块（子模块可见父模块私有项，零可见性改动）；
// 移动的顶层项统一 pub(crate)（兄弟模块互访），根重导出供 tests/tests 同名引用。
// 例外：exec pub 化（M40-2 fuzz 靶引用 normalize_lexical；模块内其余项
// 均 pub(crate)，对外实际仅暴露该函数）。
pub mod exec;
pub(crate) mod form;
mod jobs;
mod keys;
pub(crate) mod message_log;
pub(crate) mod metadata_panel;
mod preview;
mod preview_nav;
pub(crate) mod remote_form;
pub(crate) mod remote_list;
mod render;
pub(crate) mod replace;
pub(crate) mod scope;
pub(crate) mod selection;
pub(crate) mod status_msg;

pub(crate) use exec::*;
pub(crate) use jobs::*;
pub(crate) use keys::*;
pub(crate) use preview::*;
pub(crate) use render::*;

/// Normal 模式输入状态：待决序列 + 数字计数（`N gt` 用，M1-5）。
/// `seq` 由 Keymap 驱动解析（M10-3 接线）。
#[derive(Debug)]
pub(crate) struct InputState {
    seq: Vec<crate::keymap::Key>,
    count: Option<usize>,
    keymap: crate::keymap::Keymap,
    /// M33-2：per-mode 键位表（None = 模式未配置 → 保持内建行为不变）。
    mode_maps: std::collections::BTreeMap<&'static str, crate::keymap::Keymap>,
}

impl Default for InputState {
    fn default() -> Self {
        Self {
            seq: Vec::new(),
            count: None,
            keymap: crate::keymap::Keymap::default_map(),
            mode_maps: std::collections::BTreeMap::new(),
        }
    }
}

impl InputState {
    /// M10-5 GAP-1：以（含用户分层的）键位表构造。
    fn with_keymap(keymap: crate::keymap::Keymap) -> Self {
        Self {
            seq: Vec::new(),
            count: None,
            keymap,
            mode_maps: std::collections::BTreeMap::new(),
        }
    }

    /// M33-2：以 per-mode 键位表构造（visual/view/command；None 层 = 空
    /// ModeLayers，不建表）。normal 主表恒为用户分层合并默认。
    fn with_mode_maps(keymap: crate::keymap::Keymap, layers: &crate::config::KeymapLayers) -> Self {
        let mut s = Self::with_keymap(keymap);
        let mk = |ml: &crate::config::ModeLayers| {
            crate::keymap::Keymap::with_layers(
                ml.prepend.clone(),
                ml.append.clone(),
                ml.replace.clone(),
            )
        };
        if !layers.visual.prepend.is_empty()
            || !layers.visual.append.is_empty()
            || layers.visual.replace.is_some()
        {
            s.mode_maps.insert("visual", mk(&layers.visual));
        }
        if !layers.view.prepend.is_empty()
            || !layers.view.append.is_empty()
            || layers.view.replace.is_some()
        {
            s.mode_maps.insert("view", mk(&layers.view));
        }
        s
    }

    /// M33-2：切换到指定模式的键位表（None = 回 normal 主表）。
    /// 序列/计数清空（模式边界语义）。
    fn switch_mode_map(&mut self, mode: Option<&'static str>) {
        self.seq.clear();
        self.count = None;
        match mode {
            Some(m) => {
                if let Some(km) = self.mode_maps.get(m) {
                    self.keymap = km.clone();
                }
            }
            None => {
                let base = crate::keymap::Keymap::with_layers(
                    config::keymap_layers().prepend,
                    config::keymap_layers().append,
                    config::keymap_layers().replace,
                );
                self.keymap = base;
            }
        }
    }
}

/// PASTE-RENAME-1：粘贴冲突交互式手动重命名上下文（一次处理一个冲突）。
#[derive(Debug)]
pub(crate) struct PasteRenameContext {
    pub src: PathBuf,
    pub dest: PathBuf,
    pub move_mode: bool,
    pub remaining: Vec<(PathBuf, PathBuf)>,
}

/// Normal 模式按键的处理结果。
#[derive(Debug, PartialEq)]
pub(crate) enum Outcome {
    /// 无状态变化。
    Continue,
    /// DOCKER-UI-2：从容器根目录返回容器列表（列表存于 tab.docker_return）。
    ReopenDockerSelect,
    /// 请求退出应用。
    Quit,
    /// 请求进入命令行模式（`:`）。
    EnterCommand,
    /// 请求进入搜索输入模式（`/`，M1-7）。
    EnterSearch,
    /// 请求进入过滤输入模式（`=`，M4-2）。
    EnterFilter,
    /// M55-2：请求进入实时递归查找（`O`；会话已在 handle_key 中启动）。
    EnterLiveFind,
    /// 请求进入查看器搜索输入（M17 VIEW-1：查看器内 `/`）。
    EnterViewerSearch,
    /// 请求打开排序对话框（M18-1：`S`）。
    EnterSortDialog,
    /// 请求挂起 TUI 进入 shell（M18-3：`s`；vifm 既有习惯）。
    EnterShell,
    /// SA1-FOLLOWUP-1：在指定目录启动 shell（`o` 面板 `s`，新窗口优先）。
    EnterShellIn { dir: PathBuf },
    /// M50-4：进入命令模式并预填 `!`（由用户自定义键位触发）。
    EnterExternalCommandLine,
    /// 请求确认删除（`dd`/`DD`，M2-2/M13-3）：携带待删完整路径；
    /// permanent = 跳过暂存的不可逆删除（DD）。
    ConfirmDelete(PathBuf, bool, Option<String>),
    /// M45-3d：可视模式 v+d/x 已把选中项加 tag，请求进入批量删除确认覆盖层。
    ConfirmTagDelete,
    /// M48-5：粘贴目标冲突，请求进入阻塞确认弹窗。
    ConfirmPaste,
    /// M49-1：进入 frecency 右侧预览搜索输入。
    EnterFrecencyPreviewSearch,
    /// 打开文件详情对话框（M13-5：Ctrl-G，文本已构造好）。
    FileInfo { path: PathBuf, text: String },
    /// 批量重命名（M13-6：cw——名单待 $EDITOR 编辑）。
    BatchRename { base: PathBuf, names: Vec<String> },
    /// 执行用户自定义命令（M23-11：挂起 TUI 运行后恢复）。
    RunUserCommand { cmd: String },
    /// 打开 Frecency Pane 模式（M23-6：o，数据已在 handle_key 读好）。
    OpenFrecencyPane {
        entries: Vec<crate::frecency::ScoredEntry>,
    },
    /// 打开内联重命名（M21-E4：I/cc/A——光标语义由 input/pos 预填表达）。
    EnterRename {
        path: PathBuf,
        input: String,
        pos: usize,
    },
    /// 用 $EDITOR 打开文件（M23-10：e；run 循环挂起 TUI 执行）。
    EditFile { path: PathBuf },
    /// REPLACE-3：keymap `replace` 已建立流程（`AppState.replace`），进入对应输入模式。
    EnterReplace,
}

/// PASTE-RENAME-1：冲突选择 `rename` 进入交互式手动命名，其余走原策略。
fn apply_conflict_choice_with_mode(
    state: &mut AppState,
    msg: &mut Option<String>,
    choice: &str,
) -> InputMode {
    if choice == "rename" {
        crate::app::exec::begin_paste_conflict_rename(state, msg).unwrap_or(InputMode::Normal)
    } else {
        crate::app::exec::apply_paste_conflict_choice(state, msg, choice);
        InputMode::Normal
    }
}

/// FIX-GREP-PERF-2：任意路径切标签后，暂存旧标签的搜索视图与模式，
/// 恢复目标标签的暂存搜索视图；后台扫描线程不停止，切回时结果与模式原样保持。
pub(crate) fn sync_live_find_across_tab_switch(
    state: &mut AppState,
    active_before: usize,
    mode: &mut InputMode,
) {
    if state.active == active_before {
        return;
    }
    if let Some(lf) = state.live_find.take() {
        let saved_mode = std::mem::replace(mode, InputMode::Normal);
        state
            .live_find_stashes
            .insert(active_before, (lf, saved_mode));
    }
    if let Some((lf, saved_mode)) = state.live_find_stashes.remove(&state.active) {
        state.live_find = Some(lf);
        *mode = saved_mode;
    }
}

/// 跳转选择器视角（M8-12）：Unified = 合一表 + 全局统一时钟；Dir/File =
/// 仅目录/仅文件 + 独立类型时钟。`o` 用 Unified，`:j`/`:J` 用 Dir/File。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum JumpKind {
    Unified,
    Dir,
    File,
    /// M16 NAV-4：近期视角——全部条目按最后访问时间倒序（含会话内合并）。
    Recent,
}

/// 输入模式（M5-4 统一模式系统前先持有最小集合）。
/// M8-12 起 JumpSelect 携带 f64 分数的条目，不再派生 Eq。
/// M30-2：命令历史排序条数上限（`:` 模式 ↑/↓ 数据源规模）。
const CMD_RANKED_LIMIT: usize = 100;

/// PENDING-KEYS：全局待决前缀标签——目录列表（含计数）、预览区、frecency
/// 面板、LiveFind 结果视图与跳转选择器统一读取；覆盖层输入行不显示。
pub(crate) fn pending_keys_label(
    state: &AppState,
    input: &InputState,
    mode: &InputMode,
) -> Option<String> {
    // 目录列表 / Normal 主键位前缀（含数字计数）。
    if let Some(s) = crate::keymap::pending_label(input.count, &input.seq) {
        return Some(s);
    }
    // 默认计数 1 不显示数字（vim showcmd 同为 `g`，不是 `1g`）。
    let g_label = |n: usize| {
        if n > 1 {
            format!("{n}g")
        } else {
            "g".to_owned()
        }
    };
    if let InputMode::JumpSelect {
        g_pending: Some(n), ..
    } = mode
    {
        return Some(g_label(*n));
    }
    let tab = state.active_tab();
    // 预览区（查看器）焦点。
    if tab.preview_focus
        && let Some(v) = &tab.viewer
    {
        if let Some(n) = v.g_pending {
            return Some(g_label(n));
        }
        if v.z_pending {
            return Some("z".to_owned());
        }
        if v.y_pending {
            return Some("y".to_owned());
        }
    }
    // frecency / recent 面板。
    if let Some(p) = &tab.pane_frecency {
        if let Some(n) = p.g_pending {
            return Some(g_label(n));
        }
        if p.z_pending {
            return Some("z".to_owned());
        }
        if p.d_pending {
            return Some("d".to_owned());
        }
        if p.y_pending {
            return Some("y".to_owned());
        }
        if p.r_pending {
            return Some("r".to_owned());
        }
        if p.preview_y_pending {
            return Some("y".to_owned());
        }
    }
    // LiveFind 结果视图。
    if let Some(lf) = &state.live_find {
        if let Some(n) = lf.g_pending {
            return Some(g_label(n));
        }
        if lf.z_pending {
            return Some("z".to_owned());
        }
        if lf.d_pending {
            return Some("d".to_owned());
        }
        if lf.y_pending {
            return Some("y".to_owned());
        }
    }
    // DOCKER-UI-14：容器列表 `d`/`y`/`g` 待决序列与目录列表同源显示。
    if let InputMode::DockerSelect(list) = mode {
        if list.g_pending {
            return Some(g_label(list.count.unwrap_or(1)));
        }
        if list.d_pending {
            return Some("d".to_owned());
        }
        if list.y_pending {
            return Some("y".to_owned());
        }
    }
    None
}

#[derive(Debug, Default, PartialEq)]
#[allow(clippy::large_enum_variant)]
pub(crate) enum InputMode {
    #[default]
    Normal,
    /// M55-2：`O` 实时递归查找。SEARCH-CONTRACT 升级：
    /// - `normal=false` 为 S1 Search 模式（输入框 + 实时过滤 + Enter 提交进 S2）；
    /// - `normal=true, focus_viewer=false` 为 S2 Normal 模式（结果列表导航 + l/Enter 执行 + / 回 S1）；
    /// - `normal=true, focus_viewer=true` 为 S2' 查看区焦点（查看区行为复用 VIEW-CONTRACT §3.3/§3.4）。
    LiveFind { normal: bool, focus_viewer: bool },
    /// M93-1：`:du` 后台扫描结果视图。
    DuView { cursor: usize },
    /// M93-2：`:dup` 查重结果视图。
    DupView { cursor: usize },
    /// M56-8：100% 模块重入时的重置确认（from_list 决定取消后回列表还是 Normal）。
    TutorResetConfirm { module_id: String, from_list: bool },
    /// 命令行模式：正在输入 `:` 后的内容。M24-6 增历史浏览游标（模式局部）
    /// 与进入历史前保存的草稿输入（↓ 越过最新条目时恢复）；M24-7 增 Tab
    /// 补全状态（None = 无进行中的补全）。
    Command {
        input: String,
        hist_pos: Option<usize>,
        draft: String,
        comp: Option<CmdComp>,
        /// M30-2：命令历史排序快照（进入命令模式时构建；↑/↓ 数据源）。
        ranked: Vec<String>,
        /// M30-4：`'` 书签 tag 等待态。
        cmd_mark_pending: bool,
    },
    /// 搜索输入模式：正在输入 `/` 后的内容（M1-7）。`origin` 为进入搜索时
    /// 的光标位置（FIX-1：实时跳转的起点，Esc 时恢复）。
    Search { input: String, origin: usize },
    /// 过滤输入模式：正在输入 `=` 后的内容（M4-2）。
    Filter { input: String },
    /// M49-1：frecency 右侧预览搜索输入态。
    FrecencyPreviewSearch { input: String },
    /// 删除确认模式：`y` 执行，其余取消（M2-2；M13-3 起 permanent 标志
    /// 区分 dd 暂存删除与 DD 永久删除，渲染与执行分支不同）。
    Confirm {
        path: PathBuf,
        permanent: bool,
        remote: Option<String>,
        /// M46-10：文件列表浏览光标/滚动（单文件通常为 0）。
        cursor: usize,
        scroll: usize,
    },
    /// 标记批量删除确认模式（`:tag delete`，M3-3；M46-10：带列表导航状态）。
    ConfirmTagDelete { cursor: usize, scroll: usize },
    /// ALIGN-CONFIRM：搜索结果多选删除确认（复用 render_confirm）。
    ConfirmLiveFindDelete {
        cursor: usize,
        scroll: usize,
        paths: Vec<std::path::PathBuf>,
    },
    /// M48-5：粘贴同名冲突的阻塞确认（复用删除确认视觉）。
    ConfirmPaste { cursor: usize, scroll: usize },
    /// M118-19：补全 Normal 态删除外部命令记录前的确认层（列出待删项）。
    /// CONTRACT-4：退出后重建原 Command 模式（保留 filter 与 normal 状态）。
    ConfirmExternalDelete {
        cursor: usize,
        scroll: usize,
        targets: Vec<String>,
        /// 进入确认层时的命令输入行（filter 内容），退出时用于重建 comp。
        input_snapshot: String,
        /// 进入确认层时 comp.normal 状态（重建后恢复 S2/S1）。
        was_normal: bool,
    },
    /// M48-10：导师列表搜索输入（按模块名过滤并跳转）。
    TutorListSearch { input: String, cursor: usize },
    /// 全屏帮助视图（FEAT-4，`:help`）：独立滚动状态（与目录列表无关），
    /// j/k 滚动、/ 搜索（n/N 循环跳转）、q/Esc 关闭返回。
    /// HELP-UX-4：`current` 记录当前匹配行（`n/N` 循环同步，加粗高亮）。
    /// HELP-VIM-1：`g_pending` 为 `gg` 序列的首个 `g` 待决状态。
    HelpView {
        scroll: usize,
        search: Option<String>,
        current: Option<usize>,
        g_pending: bool,
    },
    /// 帮助搜索输入（FEAT-4/HELP-UX-4）：输入期按 input.trim() 实时高亮，
    /// Enter 提交回视图，Esc 清除搜索态。
    HelpSearch { input: String, scroll: usize },
    /// MSGLOG：`:messages` 进程内操作日志视图（复用 PreviewNav 文本预览）。
    MessagesView {
        scroll: usize,
        query: Option<String>,
        match_index: usize,
        visual: Option<usize>,
        y_pending: bool,
        g_pending: Option<usize>,
        z_pending: bool,
        zoom: bool,
        goto_line: Option<String>,
    },
    /// MSGLOG：日志视图 `/` 搜索输入态。
    MessagesSearch { input: String, scroll: usize },
    /// sudo 密码输入模式（M12-3）：写操作 EACCES 后原地重试。
    /// Enter=确认提权，Esc=干净中止（M12-4）。密码 masked 渲染。
    AskPass {
        input: String,
        op: crate::privilege::PrivOp,
    },
    /// 跳转选择器模式（M8-12）：`o` 合一 / `:j` / `:J` 分型。
    /// 数据打开时一次性读入（纯只读），按键期内存筛选。
    /// M21-E8：默认搜索态；Esc→Normal（Vim 操作），再 Esc 关闭。
    JumpSelect {
        input: String,
        cursor: usize,
        entries: Vec<crate::frecency::ScoredEntry>,
        kind: JumpKind,
        normal: bool,
        g_pending: Option<usize>,
    },
    /// DOCKER-UI-3：`:docker` 焦点栏容器列表（运行中 + 已停止）。
    DockerSelect(docker_ui::DockerListState),
    /// REMOTE-CONTRACT：`:remote` 焦点栏远端配置列表（S1/S2/S3）。
    RemoteSelect(remote_list::RemoteListState),
    /// REMOTE-CONTRACT §3.1：远端列表排序弹窗（S4）。
    RemoteSortDialog {
        cursor: usize,
        desc: bool,
        list: remote_list::RemoteListState,
    },
    /// REMOTE-CONTRACT §5.5：远端列表详情查看区搜索输入（S3'）。
    RemotePreviewSearch {
        input: String,
        list: remote_list::RemoteListState,
    },
    /// REMOTE-CONTRACT §7：远端新增/编辑表单（居中弹窗，文本输入优先）。
    RemoteForm {
        form: remote_form::RemoteFormState,
        list: remote_list::RemoteListState,
    },
    /// REMOTE-CONTRACT §7.4：远端配置删除确认对话框。
    RemoteDeleteConfirm {
        list: remote_list::RemoteListState,
        indices: Vec<usize>,
        cursor: usize,
        scroll: usize,
    },
    /// DOCKER-UI-3：容器操作确认（`dd`/`S`/`R`）；取消恢复原列表状态。
    DockerConfirm {
        action: docker_ui::DockerConfirmAction,
        container: crate::remote::docker::DockerContainer,
        state: docker_ui::DockerListState,
    },
    /// DOCKER-UI-3：`w` 只读详情预览。
    DockerPreview {
        detail: crate::remote::docker::DockerContainerDetail,
        scroll: usize,
        count: Option<usize>,
        g_pending: bool,
        state: docker_ui::DockerListState,
    },
    /// DOCKER-UI-3：`L` 外部终端失败时的只读日志快照兜底。
    DockerLogs {
        container: String,
        lines: Vec<String>,
        scroll: usize,
        state: docker_ui::DockerListState,
    },
    /// 右键上下文菜单（FEAT-3）：`cursor` = 菜单内选中项；`anchor` = 触发
    /// 指针的终端坐标（RCLICK-UX：渲染与鼠标命中同源）；Enter 执行，
    /// Esc/点击外部关闭。
    ContextMenu { cursor: usize, anchor: (u16, u16) },
    /// UX-FIX-1218：`:file` 打开方式菜单（vifm 语义）：j/k 选择、Enter
    /// 执行、Esc/q 关闭。
    OpenMenu {
        cursor: usize,
        items: Vec<crate::opener::OpenMenuEntry>,
    },
    /// 目录历史菜单（M16 NAV-2）：`cursor` = 历史条目下标（live 渲染
    /// `history[..=hist_pos]`）；Enter/l 导航、dd 移除（`d_pending` 记录已按
    /// 第一次 `d`，第二次才移除，FIX-1222-6）、Esc/q 关闭。
    HistoryMenu { cursor: usize, d_pending: bool },
    /// 查看器搜索输入（M17 VIEW-1）：Enter 提交定位，Esc 取消。
    ViewerSearch { input: String },
    /// 排序对话框（M18-1）：`cursor` = 高亮字段；`desc` = 空格切换的
    /// 待定方向（Enter 应用到高亮字段）。字母键直接应用并关闭。
    SortDialog { cursor: usize, desc: bool },
    /// DOCKER-UI-14：容器列表排序对话框（`cursor` 高亮字段；`desc` 空格切换的
    /// 待定方向；`list` 为进入前状态，取消时原样恢复）。
    DockerSortDialog {
        cursor: usize,
        desc: bool,
        list: docker_ui::DockerListState,
    },
    /// 文件详情对话框（M13-5，Ctrl-G）：打开时读取完成，任意键关闭。
    FileInfo { path: PathBuf, text: String },
    /// 后台作业菜单（M13-8：`:jobs`；M24-9 增选择游标与 x 取消；
    /// M28-3 增 p 暂停/恢复与 Enter 详情）。
    Jobs { cursor: usize },
    /// 作业详情覆盖层（M28-3）：显示类型/源/目标/进度/速率/时长；
    /// 任意键返回 `:jobs`。
    JobDetail { index: usize },
    /// 传输队列覆盖层（M36-7）：j/k 选择、x 取消条目、Esc 关闭。
    Queue { cursor: usize },
    /// 向导模式模块列表覆盖层（M42-1：`:tutor` 无参）：j/k 选择、Enter/l
    /// 进入、Esc/q 关闭。
    TutorList {
        cursor: usize,
        search: Option<String>,
    },
    /// 归档创建对话框（M25-4：`:archive` 无参）——名称/格式/校验三字段。
    ArchiveDialog {
        input: String,
        /// M119：首参显式目标栏（None = 对侧）。
        target_side: Option<crate::tab::Focus>,
        /// M120-11：显式绝对目标目录。
        target_dir: Option<std::path::PathBuf>,
        /// 当前字段：0=名称 1=格式 2=校验。
        field: usize,
        /// 格式下标（zip/tar/tar.gz）。
        format_idx: usize,
        /// 校验下标（md5/sha256/none）。
        checksum_idx: usize,
    },
    /// 暂存区菜单（M13-10：`:trash`，Enter 恢复选中项到原路径）。
    TrashMenu {
        cursor: usize,
        items: Vec<crate::ops::TrashEntry>,
    },
    /// 内联重命名（M21-E4：I/cc/A）——`pos` 为插入光标位置（字符序号），
    /// Enter 应用（入撤销栈），Esc 取消无副作用。
    Rename {
        path: PathBuf,
        input: String,
        pos: usize,
    },
    /// PASTE-RENAME-1：粘贴冲突的交互式手动重命名（vifm r）。
    PasteConflictRename { input: String, pos: usize },
    /// 远端口令输入（M22-3）：masked 渲染；Enter 连接，Esc 干净取消。
    RemotePass {
        name: String,
        params: crate::remote::sftp::SftpParams,
        input: String,
    },
    /// M39-4：首连指纹确认（strict_host_key = ask）——y 接受（写入
    /// known_hosts 并重连）、n/Esc 拒绝（中止，TUI 状态不变）。
    RemoteFingerprint {
        name: String,
        params: crate::remote::sftp::SftpParams,
        fp: String,
    },
    /// REPLACE-3：`:replace` 交互输入（查找 / 替换为）——输入行在状态栏；
    /// 数据在 `AppState.replace`（COMMAND-CONTRACT §10.4）。
    ReplaceInput,
    /// REPLACE-3：`:replace` 逐一确认（y/n/l/a/q/u）；对侧查看区定位到匹配处
    /// （COMMAND-CONTRACT §10.5）。不新增状态栏模式名。
    ReplaceConfirm,
    /// REPLACE-3：`:replace` 中 `a` 的二次确认（将替换 N 处）。
    ReplaceConfirmAll,
}

/// M92-3：外部变更刷新去抖判定（150ms 窗口）。纯函数便于测试。
pub(crate) fn fs_refresh_due(last: Option<std::time::Instant>, now: std::time::Instant) -> bool {
    last.is_none_or(|t| now.duration_since(t) >= std::time::Duration::from_millis(150))
}

/// FIX-1222：把同一输入批内紧邻的同向鼠标滚轮事件合并成一个滚动步长
/// （部分终端/复用器把一个物理滚轮格拆成多次 ScrollUp/Down）；遇到非滚轮
/// 或反向事件则保留为下一轮待处理事件。
fn coalesce_scroll_events(
    first: Event,
    mut next: impl FnMut() -> Option<Event>,
) -> (Event, Option<Event>) {
    if let Event::Mouse(m) = &first
        && matches!(
            m.kind,
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown
        )
    {
        let kind = m.kind;
        while let Some(ev) = next() {
            match ev {
                Event::Mouse(n) if n.kind == kind => continue,
                other => return (first, Some(other)),
            }
        }
    }
    (first, None)
}

/// IME-FOCUS-1：焦点判定三态。X11 比对只在 Linux 使用；测试在所有平台编译。
#[cfg(any(target_os = "linux", test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ImeFocus {
    Focused,
    Unfocused,
    Unknown,
}

/// IME-FOCUS-1 / FOCUS-IME-2：焦点三态纯判定。
///
/// `events` 为终端焦点事件结论（`None` = 从未收到 / 通道不可信）；`x11` 为
/// X11 活动窗口比对（`None` = xprop 缺失 / Wayland / 定位不到终端）。
///
/// 「聚焦」必须可佐证——终端焦点事件与 X11 至少一方明确命中。单凭
/// `Some(true)`（FocusGained）不可判聚焦：Alacritty/Wayland 等终端可能只
/// 转发 FocusGained 不转发 FocusLost，事件状态会长期停在「聚焦」。「失焦」
/// 可信——FocusLost 或 X11 明确不匹配任一成立即判 Unfocused。
#[cfg(any(target_os = "linux", test))]
pub(crate) fn ime_focus_verdict(events: Option<bool>, x11: Option<bool>) -> ImeFocus {
    match (events, x11) {
        (Some(false), _) | (_, Some(false)) => ImeFocus::Unfocused,
        (Some(true), Some(true)) | (None, Some(true)) => ImeFocus::Focused,
        _ => ImeFocus::Unknown,
    }
}

/// FOCUS-IME-2：焦点判定入口。复用器与原生终端同规则（聚焦需 X11 佐证、
/// 失焦可信）；`mux` 参数保留以兼容调用点。
#[cfg(any(target_os = "linux", test))]
pub(crate) fn ime_focus_verdict_for(
    events: Option<bool>,
    x11: Option<bool>,
    _mux: bool,
) -> ImeFocus {
    ime_focus_verdict(events, x11)
}

/// IME-FOCUS-2：周期探测是否应发给 worker。`focused` 在焦点明确失去时不发；
/// 焦点未知仍发——worker 确认当前非英文后才做 X11 比对，避免无谓拉起进程。
pub(crate) fn ime_probe_should_send(probe: crate::config::ImeProbe, focus: Option<bool>) -> bool {
    match probe {
        crate::config::ImeProbe::Off => false,
        crate::config::ImeProbe::Always => true,
        crate::config::ImeProbe::Focused => focus != Some(false),
    }
}

/// 是否需要保留用户输入法以输入自然语言。其它模式（包括 Normal、确认框和菜单）
/// 使用英文快捷键；JumpSelect 进入其 Vim 操作态后也属于 Normal 操作。
/// M48-9：Normal 模式周期切英文的到期判定（纯函数便于测试）。
pub(crate) fn ime_periodic_due(
    now: std::time::Instant,
    next: std::time::Instant,
    editable: bool,
) -> bool {
    !editable && now >= next
}

/// DOCKER-6：上传覆盖冲突判定——有下载基线且当前远端 (mtime, size) 不同
/// （或远端已消失）即视为冲突，不静默覆盖。
pub(crate) fn upload_target_changed(
    baseline: Option<(u64, u64)>,
    current: Option<(u64, u64)>,
) -> bool {
    match baseline {
        None => false,
        Some(base) => current != Some(base),
    }
}

fn ime_editable_mode(mode: &InputMode) -> bool {
    matches!(
        mode,
        InputMode::LiveFind {
            normal: false,
            focus_viewer: false,
        } | InputMode::Command { .. }
            | InputMode::Search { .. }
            | InputMode::Filter { .. }
            | InputMode::HelpSearch { .. }
            | InputMode::AskPass { .. }
            | InputMode::JumpSelect { normal: false, .. }
            | InputMode::ViewerSearch { .. }
            | InputMode::ArchiveDialog { .. }
            | InputMode::Rename { .. }
            | InputMode::PasteConflictRename { .. }
            | InputMode::RemotePass { .. }
            | InputMode::FrecencyPreviewSearch { .. }
            | InputMode::TutorListSearch { .. }
            | InputMode::ReplaceInput
            | InputMode::RemoteSelect(remote_list::RemoteListState {
                search: remote_list::RemoteSearchState::Input { .. },
                ..
            })
            | InputMode::RemotePreviewSearch { .. }
            | InputMode::RemoteForm { .. }
    )
}

/// CMD-EXT-2：Enter 填充决策（纯函数，便于回归测试）。
/// 返回 `(填充后的输入, 是否进入 S4, 是否提交执行)`。
/// 仅“具体命令名”（内部精确表 / 已匹配外部命令行）追加一个空格；
/// 模糊前缀（非精确项）不追加。
pub(crate) fn command_enter_decision(
    selected: &str,
    external: bool,
    ctrl: bool,
) -> (String, bool, bool) {
    let exact = if external {
        crate::app::exec::is_external_command_line(selected)
    } else {
        crate::app::exec::COMMAND_NAMES.contains(&selected)
    };
    let mut filled = selected.to_owned();
    if exact {
        filled.push(' ');
    }
    // CMD-ENTER-TAB-1：Enter 不再自动进入 S4；参数面板仅由 Tab 显式激活。
    let enter_s4 = false;
    (filled, enter_s4, ctrl)
}

/// CMD-ENTER-TAB-1：S4 `Enter`/`Tab` 填充选中参数（尾随空格）并回编辑态，不自动执行。
pub(crate) fn s4_enter_decision(selected: Option<&str>) -> Option<String> {
    selected.map(|value| format!("{value} "))
}

/// FIX-S4-ARG-FILL-1：参数回填后按完整输入行重建补全状态，确保状态栏输入区
/// 与候选列表同步；无候选时清掉 comp，仅保留状态栏 `:input` 显示。
pub(crate) fn rebuild_comp_after_arg_fill(
    state: &AppState,
    input: &str,
    comp: &mut Option<CmdComp>,
) {
    let rebuilt = crate::app::exec::build_command_list_comp(state, input);
    *comp = (!rebuilt.candidates.is_empty()).then_some(rebuilt);
}

/// CMD-ENTER-TAB-1：Tab 激活参数补全的纯判定（返回用于构造 S4 的命令文本）。
pub(crate) fn tab_arg_decision(input: &str) -> Option<(String, bool)> {
    let line = input.trim();
    let external = line.starts_with('!');
    let head = line
        .trim_start_matches('!')
        .split_whitespace()
        .next()
        .unwrap_or("");
    if head.is_empty() || !crate::app::exec::command_has_arg_info(head, external) {
        return None;
    }
    let command = if external {
        line.to_owned()
    } else {
        head.to_owned()
    };
    Some((command, external))
}

/// 输入行在命令名之后已有参数文本（首词之后还存在非空白字符）。纯函数便于测试。
pub(crate) fn command_line_has_args(input: &str) -> bool {
    input
        .trim_start_matches('!')
        .split_once(char::is_whitespace)
        .is_some_and(|(_, rest)| !rest.trim().is_empty())
}

/// CMD-EXT-2/3：构造 S4 参数面板状态（内部静态 Schema；外部 CMD-EXT-4 解析）。
pub(crate) fn build_arg_state(selected: &str, external: bool) -> CmdArgState {
    let (help, args) = if external {
        crate::app::exec::external_arg_help_cached(selected)
    } else if let Some((help, args)) = crate::app::exec::internal_arg_info(selected) {
        (help, args)
    } else {
        ("无参数信息".to_owned(), Vec::new())
    };
    CmdArgState {
        command: selected.to_owned(),
        help,
        args,
        index: 0,
        external,
        filter: None,
    }
}

/// CMD-EXT-1：命令模式在 `[ui] command_mode_force_ascii = true` 时不算
/// “文本输入态”——沿用 FIX-9 的 Normal↔editable 边界即可实现“进入切英文、
/// 退出不破坏保存态”：进入时幂等 `force_english`（不覆盖 saved），退出后
/// saved 保留进入前状态，后续真正的文本输入模式照常恢复。
pub(crate) fn ime_command_forces_ascii(mode: &InputMode, force_ascii: bool) -> bool {
    force_ascii && matches!(mode, InputMode::Command { .. })
}

/// CMD-EXT-1：按配置修正后的 editable 判定（run 循环统一使用）。
fn ime_editable_mode_for(mode: &InputMode, force_ascii: bool) -> bool {
    if ime_command_forces_ascii(mode, force_ascii) {
        false
    } else {
        ime_editable_mode(mode)
    }
}

/// IME-ZOOM-1：1s 周期兜底与 FocusGained 兜底使用的"可编辑态"判定。
/// 命令模式即使 `command_mode_force_ascii=true` 也只在**进入边界**切一次英文，
/// 不参与周期兜底——否则中文用户在命令模式输入中文会被每秒强制打断。
/// 状态转换边界仍用 `ime_editable_mode_for`（保证退出后 saved 状态不被覆盖）。
pub(crate) fn ime_periodic_editable(mode: &InputMode, force_ascii: bool) -> bool {
    if force_ascii && matches!(mode, InputMode::Command { .. }) {
        return true;
    }
    ime_editable_mode_for(mode, force_ascii)
}

/// 命令行单键处理结果。
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CmdInput {
    Continue,
    Submit,
    Cancel,
}

/// HELP-UX-4：帮助视图/搜索按键状态机（从 run 循环抽出，便于回归测试）。
/// 返回 true 表示按键已由帮助模式消费；仅处理 HelpView / HelpSearch。
/// - HelpView：q/Esc 关闭；j/k 滚动且保留高亮；/ 进入搜索；n/N 循环匹配并
///   同步 `current` 当前匹配行。
/// - HelpSearch：输入期仅改 input（渲染按 input.trim() 实时高亮，不触碰
///   tab.viewer）；Enter 提交定位首个匹配；Esc / 空查询清除搜索态与高亮。
pub(crate) fn help_mode_key(
    mode: &mut InputMode,
    key: KeyEvent,
    viewport_h: u16,
    count: &mut Option<usize>,
) -> bool {
    match mode {
        InputMode::HelpView {
            scroll,
            search,
            current,
            g_pending,
        } => {
            if key.kind != KeyEventKind::Press {
                return true;
            }
            let lines = help_lines();
            // HELP-VIM-1：`gg` 两键序列——首个 g 待决，第二个 g 到顶部；
            // 其它键先清待决再按原语义处理（Esc 仅取消待决）。
            if *g_pending {
                *g_pending = false;
                match key.code {
                    KeyCode::Char('g') => {
                        *scroll = 0;
                        return true;
                    }
                    KeyCode::Esc => return true,
                    _ => {}
                }
            } else if key.code == KeyCode::Char('g') {
                *g_pending = true;
                return true;
            } else if let KeyCode::Char(c) = key.code
                && c.is_ascii_digit()
            {
                let digit = c.to_digit(10).unwrap_or(0) as usize;
                *count = Some(count.unwrap_or(0).saturating_mul(10).saturating_add(digit));
                return true;
            }
            match key.code {
                KeyCode::Char('q') => *mode = InputMode::Normal,
                // HELP-VIM-3：Esc 两段——搜索生效（含 n/N 后）先清搜索/高亮/
                // 当前匹配并保留滚动；再次 Esc 才返回列表。
                KeyCode::Esc => {
                    if search.is_some() || current.is_some() {
                        *search = None;
                        *current = None;
                    } else {
                        *mode = InputMode::Normal;
                    }
                }
                KeyCode::Char('j') | KeyCode::Down => {
                    *scroll = (*scroll + 1).min(lines.len().saturating_sub(1));
                }
                KeyCode::Char('k') | KeyCode::Up => {
                    *scroll = scroll.saturating_sub(1);
                }
                KeyCode::Char('/') => {
                    *mode = InputMode::HelpSearch {
                        input: String::new(),
                        scroll: *scroll,
                    };
                }
                KeyCode::Char('n') | KeyCode::Char('N') => {
                    // SEARCH-COUNT-N：`Nn`/`NN` 重复跳转对应次数
                    let n = count.take().unwrap_or(1).max(1);
                    let forward = key.code == KeyCode::Char('n');
                    if let Some(q) = search.as_deref().filter(|q| !q.is_empty()) {
                        for _ in 0..n {
                            let start = if forward {
                                current.map(|c| c + 1).unwrap_or(*scroll + 1)
                            } else {
                                current
                                    .unwrap_or(*scroll)
                                    .saturating_add(lines.len().saturating_sub(1))
                            };
                            if let Some(idx) = help_find_match(&lines, q, start, forward) {
                                *scroll = idx;
                                *current = Some(idx);
                            } else {
                                break;
                            }
                        }
                    }
                }
                // HELP-VIM-1：G 到底屏（末行可见，与 view 模式同源）。
                KeyCode::Char('G') => {
                    *scroll = lines.len().saturating_sub((viewport_h as usize).max(1));
                }
                _ => {}
            }
            true
        }
        InputMode::HelpSearch { input, scroll } => {
            let scroll = *scroll;
            let action = command_input(input, key);
            let next = match action {
                CmdInput::Continue => None,
                CmdInput::Cancel => Some(InputMode::HelpView {
                    scroll,
                    search: None,
                    current: None,
                    g_pending: false,
                }),
                CmdInput::Submit => {
                    let query = std::mem::take(input);
                    let trimmed = query.trim();
                    if trimmed.is_empty() {
                        Some(InputMode::HelpView {
                            scroll,
                            search: None,
                            current: None,
                            g_pending: false,
                        })
                    } else {
                        let lines = help_lines();
                        let found = help_find_match(&lines, trimmed, scroll, true);
                        Some(InputMode::HelpView {
                            scroll: found.unwrap_or(0),
                            search: Some(trimmed.to_owned()),
                            current: found,
                            g_pending: false,
                        })
                    }
                }
            };
            if let Some(m) = next {
                *mode = m;
            }
            true
        }
        _ => false,
    }
}

/// V5-2/V5-3：查看区搜索输入态按键（VIEW-CONTRACT §3.4）。
///
/// 字符/退格即时同步 viewer.query 并重算首个匹配（实时高亮）；
/// n/N 不进入输入缓冲，直接跳上/下一个匹配。
/// 输入态的行来源与 S2 一致（Markdown 用渲染样式行），保证匹配索引同源。
pub(crate) fn viewer_search_input_key(
    state: &mut AppState,
    input: &mut String,
    key: KeyEvent,
    count: &mut Option<usize>,
) -> CmdInput {
    // SEARCH-COUNT-N：输入态数字前缀累积（n/N 跳转次数）。
    if key.kind == KeyEventKind::Press
        && let KeyCode::Char(c) = key.code
        && c.is_ascii_digit()
    {
        let digit = c.to_digit(10).unwrap_or(0) as usize;
        *count = Some(count.unwrap_or(0).saturating_mul(10).saturating_add(digit));
        return CmdInput::Continue;
    }
    // n/N 仅在已有查询时作为跳转键；无查询时仍可正常键入（如新查询以 n 开头）。
    let nav_query = state
        .active_tab()
        .viewer
        .as_ref()
        .and_then(|v| v.query.clone());
    if let Some(query) = nav_query
        && key.kind == KeyEventKind::Press
        && matches!(key.code, KeyCode::Char('n') | KeyCode::Char('N'))
        && !key.modifiers.contains(KeyModifiers::CONTROL)
        && !key.modifiers.contains(KeyModifiers::ALT)
    {
        let forward = key.code == KeyCode::Char('n');
        let n = count.take().unwrap_or(1);
        if let Some(lines) = state.preview_focus_lines() {
            for _ in 0..n.max(1) {
                state
                    .active_tab_mut()
                    .viewer_jump_match_lines(forward, &query, &lines);
            }
        }
        return CmdInput::Continue;
    }
    let cmd = command_input(input, key);
    // 只有会改变输入内容的按键才重算；导航/修饰键不触发磁盘读取。
    if cmd == CmdInput::Continue
        && key.kind == KeyEventKind::Press
        && matches!(key.code, KeyCode::Char(_) | KeyCode::Backspace)
    {
        let query = input.trim().to_owned();
        if let Some(lines) = state.preview_focus_lines() {
            state
                .active_tab_mut()
                .viewer_search_commit_lines(&query, &lines);
        }
    }
    cmd
}

/// M24-7：命令行 Tab 补全状态——`head` 为输入中最后一个空白分隔词之前的
/// 部分，`candidates` 为焦点 pane 条目名的前缀匹配结果，`index` 为循环位置。
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct CmdComp {
    head: String,
    candidates: Vec<String>,
    index: usize,
    /// M50-1：与 candidates 一一对应的右侧描述（内部命令说明 / 外部命令提示）。
    descs: Vec<String>,
    /// M58-4：当前视口首行偏移（Tab 循环时自动滚动使选中项可见）。
    offset: usize,
    /// M87-1：SEARCH（输入实时过滤）/ Normal（j/k 导航）模式。
    pub(crate) normal: bool,
    /// M87-2：数据源为 `!` 外部命令历史。
    pub(crate) external: bool,
    /// M87-4：Normal 态 dd 两键删除待确认。
    pub(crate) d_pending: bool,
    /// M112-2：Normal 态可视选择锚点（候选下标）。
    pub(crate) visual: Option<usize>,
    /// M120-3：Normal 态 `t` 多选集合。
    pub(crate) tags: std::collections::BTreeSet<usize>,
    /// M120-3：`yy` 两键待决。
    pub(crate) y_pending: bool,
    /// CONTRACT-4：Normal 态数字前缀计数（j/k/gg/G 导航前缀）。
    pub(crate) count: usize,
    /// U10：gg / gG 两键序列待决（与 LiveFind/Frecency 同源）。
    /// None = 未挂起，Some(n) = 挂起且含第一键 g 看到的 count（实现 `Ngg` 跳第 N 项）。
    pub(crate) g_pending: Option<usize>,
    /// CMD-EXT-2/3：S4 帮助/参数面板状态。Some 表示处于 S4；作为 CmdComp
    /// 子状态保存，Esc 清空即回 S2，不触碰 S1/S2/S3 既有判定逻辑。
    pub(crate) arg: Option<CmdArgState>,
}

/// CMD-EXT-2：S4 参数/帮助面板（上方说明 + 下方参数候选）。
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct CmdArgState {
    /// 命令名（内部不含 `!`；外部含 `!` 前缀）。
    pub(crate) command: String,
    /// 上方说明：内部命令静态描述 / 外部命令 `--help` 摘要。
    pub(crate) help: String,
    /// 参数候选（值 + 说明）。
    pub(crate) args: Vec<(String, String)>,
    /// 当前选中参数下标。
    pub(crate) index: usize,
    /// 数据源是否为外部命令。
    pub(crate) external: bool,
    /// CMD-ARG-SEARCH-1：`/` 激活的参数过滤词（None = 普通 S4 Normal）。
    pub(crate) filter: Option<String>,
}

impl CmdArgState {
    /// 按当前过滤词返回可见参数及其原始下标（大小写不敏感子串匹配值/说明）。
    pub(crate) fn visible(&self) -> Vec<(usize, &(String, String))> {
        match self.filter.as_deref() {
            None | Some("") => self.args.iter().enumerate().collect(),
            Some(q) => {
                let lq = q.to_lowercase();
                self.args
                    .iter()
                    .enumerate()
                    .filter(|(_, (v, d))| {
                        v.to_lowercase().contains(&lq) || d.to_lowercase().contains(&lq)
                    })
                    .collect()
            }
        }
    }

    pub(crate) fn navigate(&mut self, down: bool) {
        let n = self.visible().len();
        if n == 0 {
            return;
        }
        if down {
            self.index = (self.index + 1).min(n - 1);
        } else {
            self.index = self.index.saturating_sub(1);
        }
    }

    /// 当前选中参数值（S4 Enter 填充用）。
    pub(crate) fn selected(&self) -> Option<&str> {
        self.visible().get(self.index).map(|(_, (v, _))| v.as_str())
    }
}

impl CmdComp {
    /// CONTRACT-4：Normal 态数字键累计 count（仅 '1'..'9'；'0' 不清 count）。
    pub(crate) fn accumulate_digit(&mut self, c: char) {
        if let Some(d) = c.to_digit(10) {
            let d = d as usize;
            // 允许 0 作为纯计数（不单独触发导航）；saturating 防溢出。
            self.count = self
                .count
                .checked_mul(10)
                .and_then(|v| v.checked_add(d))
                .unwrap_or(usize::MAX);
        }
    }

    /// CONTRACT-4：j/k 方向导航（不循环，到边界停住），消费 count。
    pub(crate) fn navigate(&mut self, down: bool) {
        let step = self.count.max(1);
        let n = self.candidates.len();
        if down {
            self.index = (self.index + step).min(n.saturating_sub(1));
        } else {
            self.index = self.index.saturating_sub(step);
        }
        self.offset = self.offset.min(self.index);
        self.count = 0;
    }

    /// CONTRACT-4：g/gg/G 绝对定位，消费 count。
    ///
    /// - `go_bottom=false`: 无 count → index=0；有 count → index=count-1
    /// - `go_bottom=true`: 无 count → index=last；有 count → index=count-1
    ///
    /// 注：按键处理已改为内联两键序列逻辑（见 InputMode::Command match 分支），
    /// 此方法保留供单元测试直接验证绝对定位语义。
    #[allow(dead_code)]
    pub(crate) fn goto(&mut self, go_bottom: bool) {
        let n = self.candidates.len();
        if self.count > 0 {
            self.index = (self.count - 1).min(n.saturating_sub(1));
            self.count = 0;
        } else if go_bottom {
            self.index = n.saturating_sub(1);
        } else {
            self.index = 0;
            self.offset = 0;
        }
    }

    /// CONTRACT-4：t 标记——有 visual 选区时整段翻转，否则只切光标项。
    pub(crate) fn toggle_tags(&mut self) {
        if let Some(anchor) = self.visual {
            let lo = anchor.min(self.index);
            let hi = anchor.max(self.index);
            let all_in = (lo..=hi).all(|i| self.tags.contains(&i));
            for i in lo..=hi {
                if all_in {
                    self.tags.remove(&i);
                } else {
                    self.tags.insert(i);
                }
            }
        } else if !self.tags.remove(&self.index) {
            self.tags.insert(self.index);
        }
        self.y_pending = false;
    }
}

/// `:` 命令执行结果（M2-6）：退出请求或完成（可携带提示）。
#[derive(Debug, PartialEq)]
pub(crate) enum ExecOutcome {
    /// 关闭最后一个 tab，应用退出。
    Quit,
    /// 打开帮助覆盖层（`:help`，M5-3；完整帮助页在 M6-2）。
    EnterHelp,
    /// M93-2：打开查重结果视图。
    EnterDupView,
    /// M93-5：后台归档解压作业（测试态仍同步执行，故仅生产构造）。
    #[cfg_attr(test, allow(dead_code))]
    SpawnExtract {
        host: std::path::PathBuf,
        dest: std::path::PathBuf,
        tab_id: usize,
    },
    /// 命令完成，可携带状态栏提示。
    Done {
        msg: Option<String>,
    },
    /// 请求确认批量删除标记文件（`:tag delete`，M3-3）。
    ConfirmTagDelete,
    /// 写操作 EACCES → 进入 sudo 密码输入（M12-3 操作级提权）。
    Escalate {
        op: crate::privilege::PrivOp,
    },
    /// 打开跳转选择器（M8-12：`:j` / `:J` 内部命令，数据已读好）。
    OpenJump {
        kind: JumpKind,
        entries: Vec<crate::frecency::ScoredEntry>,
    },
    /// 后台执行批量复制/移动（M13-8：`:tag copy|move`，run 内 spawn）。
    SpawnJob {
        op: String,
        names: Vec<String>,
        target: PathBuf,
        base: PathBuf,
        /// FIX-BMARK-TAG-2：`:tag copy|move` 完成时清空标记的来源 pane。
        clear_tags_pane: Option<crate::tab::Focus>,
    },
    /// 打开后台作业菜单（M13-8：`:jobs`）。
    ShowJobs,
    /// 打开传输队列覆盖层（M36-7：`:queue`）。
    EnterQueue {
        cursor: usize,
    },
    /// 打开向导模式模块列表覆盖层（M42-1：`:tutor` 无参）。
    EnterTutorList,
    /// 进入导师模式会话（M42-1：`:tutor <module_id>`；exec 已校验存在）。
    EnterTutorSession {
        module_id: String,
    },
    /// 打开归档创建对话框（M25-4：`:archive` 无参；input 预填光标条目名）。
    ShowArchiveDialog {
        input: String,
        /// M119：`left`/`right` 显式目标栏（None = 对侧）。
        target_side: Option<crate::tab::Focus>,
        /// M120-11：显式绝对目标目录。
        target_dir: Option<std::path::PathBuf>,
    },
    /// 打开暂存区菜单（M13-10：`:trash`，条目已读好）。
    ShowTrash {
        items: Vec<crate::ops::TrashEntry>,
    },
    /// UX-FIX-1218：`:file` 打开方式菜单（vifm 文件关联程序菜单）。
    ShowOpenMenu {
        items: Vec<crate::opener::OpenMenuEntry>,
    },
    /// 打开目录历史菜单（M16 NAV-2：`:history`）。
    ShowHistory,
    /// 批量重命名（M21-E4：`:rename` 无参——与 cw/R 同管线）。
    /// 远端口令输入（M22-3：公钥认证失败 → 口令回退；口令仅内存传递）。
    RemotePass {
        name: String,
        params: crate::remote::sftp::SftpParams,
    },
    /// M39-4：首连指纹确认（strict_host_key = ask，缺省）。
    RemoteFingerprint {
        name: String,
        params: crate::remote::sftp::SftpParams,
        fp: String,
    },
    BatchRename {
        base: PathBuf,
        names: Vec<String>,
    },
    /// SEARCH-5：进入搜索结果状态机（:grep 直接进 S2；exec 已设置 live_find）。
    EnterLiveFind {
        normal: bool,
        focus_viewer: bool,
        msg: Option<String>,
    },
    /// 当前 pane 执行外部命令（M18-4：`:!`；run 循环挂起 TUI 后执行）。
    RunExternal {
        cmd: String,
    },
    /// REPLACE-3：`:replace` 已建立流程（`AppState.replace`），进入交互输入 /
    /// 逐一确认（COMMAND-CONTRACT §10）。
    EnterReplace,
    /// REMOTE-CONTRACT：`:remote` 无参 → 打开远端配置列表。
    EnterRemoteList {
        items: Vec<crate::remote::config::RemoteListItem>,
    },
    /// MSGLOG：`:messages` 无参 → 打开进程内操作日志视图。
    EnterMessages,
}

/// M42-1：向导模式模块列表按键结果。
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum TutorListOutcome {
    /// 未消费（仅 j/k 移动等）。
    None,
    /// 关闭列表（q/Esc）。
    Close,
    /// 进入选中模块（携带模块下标）。
    Enter(usize),
    /// M48-10：`/` 进入列表搜索。
    Search,
    /// M48-10：`d` 重置光标模块进度。
    Reset(usize),
}

/// M42-1：导师列表按键（纯函数，run 循环与测试共用）。
pub(crate) fn tutor_list_key(
    cursor: &mut usize,
    modules_len: usize,
    code: ratatui::crossterm::event::KeyCode,
) -> TutorListOutcome {
    use ratatui::crossterm::event::KeyCode;
    match code {
        KeyCode::Esc | KeyCode::Char('q') => TutorListOutcome::Close,
        KeyCode::Char('j') | KeyCode::Down if modules_len > 0 => {
            *cursor = (*cursor + 1).min(modules_len - 1);
            TutorListOutcome::None
        }
        KeyCode::Char('k') | KeyCode::Up => {
            *cursor = cursor.saturating_sub(1);
            TutorListOutcome::None
        }
        KeyCode::Enter | KeyCode::Char('l') if *cursor < modules_len => {
            TutorListOutcome::Enter(*cursor)
        }
        KeyCode::Char('/') => TutorListOutcome::Search,
        KeyCode::Char('d') if *cursor < modules_len => TutorListOutcome::Reset(*cursor),
        _ => TutorListOutcome::None,
    }
}

/// 历史菜单按键处理（M16 NAV-2 / FIX-1222 / FIX-1222-6；run 循环与测试共用）。
/// 返回 `true` 表示关闭菜单。`dd` 移除需连续两次 `d`：首按只置 `d_pending`
/// 并提示，第二次才移除当前条目；其它按键清除 pending。
pub(crate) fn history_menu_key(
    state: &mut AppState,
    cursor: &mut usize,
    d_pending: &mut bool,
    key: KeyEvent,
    msg: &mut Option<String>,
) -> bool {
    if key.kind != KeyEventKind::Press {
        return false;
    }
    let max_idx = state.active_tab().focused_hist_pos();
    match key.code {
        KeyCode::Esc | KeyCode::Char('q') => return true,
        KeyCode::Down | KeyCode::Char('j') => {
            *cursor = (*cursor + 1).min(max_idx);
            *d_pending = false;
        }
        KeyCode::Up | KeyCode::Char('k') => {
            *cursor = cursor.saturating_sub(1);
            *d_pending = false;
        }
        KeyCode::Enter | KeyCode::Char('l') => {
            let idx = *cursor;
            *d_pending = false;
            history_menu_nav(state, idx, msg);
            return true;
        }
        KeyCode::Char('d') => {
            if *d_pending {
                *d_pending = false;
                let idx = *cursor;
                if state.active_tab_mut().focused_history_remove(idx) {
                    *cursor = (*cursor).min(state.active_tab().focused_hist_pos());
                } else {
                    *msg = Some("当前视图不可移除".to_owned());
                }
            } else {
                *d_pending = true;
                *msg = Some("再按 d 移除该条历史".to_owned());
            }
        }
        _ => {
            *d_pending = false;
        }
    }
    false
}

/// M67-3：进入向导会话时把左右两栏定位到沙箱目录（已清理则重建）。
fn enter_tutor_sandbox(state: &mut AppState) {
    let Ok((left, right)) = crate::tutor::ensure_sandbox() else {
        return;
    };
    let cfg = state.config.clone();
    let tab = state.active_tab_mut();
    tab.location = Location::Physical(left);
    tab.cursor = 0;
    tab.scroll = 0;
    let _ = tab.refresh(cfg.clone());
    if let Ok(pane) = crate::tab::Pane::from_physical(&right, cfg) {
        tab.right = pane;
    }
    tab.focus = crate::tab::Focus::Left;
}

/// M56-8：模块是否已全部掌握（按稳定 item id 判定，进度按模块 id 查）。
pub(crate) fn tutor_module_is_complete(
    progress: &crate::tutor::TutorProgress,
    module: &crate::tutor::TutorModule,
) -> bool {
    progress.get(&module.id).is_some_and(|p| {
        !module.items.is_empty()
            && module
                .items
                .iter()
                .all(|i| p.mastered.iter().any(|id| id == &i.id))
    })
}

/// M43-1：tutor 标记键前置拦截结果。
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum TutorHotkey {
    /// 非标记键（放行到模式分支——透明放行语义）。
    None,
    /// Ctrl+Y/Ctrl+N——已作答推进（调用方负责即时落盘）。
    Marked,
    /// Ctrl+Q——退出会话（作答已即时落盘，调用方清理 state.tutor）。
    Exit,
    /// M48-10：模块结束后 Ctrl+N 退出会话并回到导师列表重选。
    ExitToList,
}

/// M43-1：tutor 标记键（会话激活时拦截 Ctrl+Y/N/Q；其余键一律放行——
/// 练习键照常进入各模式分支，Panel 保持显示；Esc 保留清搜索/过滤语义）。
pub(crate) fn tutor_hotkey(state: &mut AppState, key: &KeyEvent) -> TutorHotkey {
    if state.tutor.is_none() || key.kind != KeyEventKind::Press {
        return TutorHotkey::None;
    }
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    // M56-7：模块完成后 Enter = 继续学习其它模块（回向导列表，等同 :tutor）。
    if !ctrl && key.code == KeyCode::Enter && state.tutor.as_ref().is_some_and(|s| s.done) {
        state.tutor = None;
        return TutorHotkey::ExitToList;
    }
    if !ctrl {
        return TutorHotkey::None;
    }
    match key.code {
        KeyCode::Char('y') => {
            if let Some(session) = &mut state.tutor {
                session.advance(true);
            }
            TutorHotkey::Marked
        }
        KeyCode::Char('n') => {
            // M48-10：模块已结束时 Ctrl+N 回到导师列表（否则仍是「未掌握」标记）。
            if state.tutor.as_ref().is_some_and(|s| s.done) {
                state.tutor = None;
                return TutorHotkey::ExitToList;
            }
            if let Some(session) = &mut state.tutor {
                session.advance(false);
            }
            TutorHotkey::Marked
        }
        KeyCode::Char('q') => TutorHotkey::Exit,
        _ => TutorHotkey::None,
    }
}

/// FEAT-3：右键上下文菜单（单级、内建动作，作用于右键聚焦的条目）。
pub(crate) const CONTEXT_MENU: [&str; 6] = [
    "Open",
    "File Info (Ctrl-G)",
    "Copy",
    "Move",
    "Rename",
    "Delete",
];

/// FEAT-3：菜单动作执行结果——run 循环据此迁移模式。
#[derive(Debug)]
pub(crate) enum ContextMenuOutcome {
    /// 动作完成（或无动作），关闭菜单。
    Close,
    /// 打开文件详情对话框。
    Info { path: PathBuf, text: String },
    /// 进入删除确认（permanent=false，走应用内暂存可撤销）。
    Delete { path: PathBuf },
    /// 打开命令行并预填（Rename → `rename `）。
    RenamePrefill { line: String },
}

/// M18-4：外部命令执行目标判定——`[ui] terminal_in_new_window=true` 且
/// 检测到 $TMUX/$STY 时走复用器新窗口（fire-and-forget），否则当前 pane
/// （调用方挂起 TUI 后以 sh -c / cmd /C 执行）。
pub(crate) enum ExternalRun {
    /// 复用器新窗口已完成（携带状态栏消息）。
    Multiplexer(String),
    /// 当前 pane 执行（携带命令串）。
    CurrentPane(String),
}

/// 复用器种类（M18-4）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MuxKind {
    Tmux,
    Screen,
}

/// M18-1：排序对话框按键结果。
#[derive(Debug)]
pub(crate) enum SortDialogOutcome {
    None,
    Close,
    Apply(crate::tab::SortSpec),
}

/// DOCKER-UI-14：容器排序对话框按键结果。
#[derive(Debug)]
pub(crate) enum DockerSortDialogOutcome {
    None,
    Close,
    Apply(docker_ui::DockerSortSpec),
}

/// M25-4：归档对话框单键结果。
/// M26-1：`Exec` 携带作业参数（op 编码格式/校验、条目集、目标、基目录）
/// ——创建在后台线程执行（run 循环 spawn），不再同步阻塞 UI。
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ArchiveDialogOutcome {
    None,
    Close,
    Exec {
        op: String,
        names: Vec<String>,
        target: PathBuf,
        base: PathBuf,
    },
}

/// M26-1：登记 + spawn 后台作业（SpawnJob 臂与归档对话框共用）。
/// 返回登记异常提示（正常返回 None）。
fn spawn_job_from_plan(
    state: &mut AppState,
    job_tx: &std::sync::mpsc::Sender<crate::state::JobUpdate>,
    op: &str,
    names: &[String],
    target: &std::path::Path,
    base: &std::path::Path,
    clear_tags_pane: Option<crate::tab::Focus>,
) -> Option<String> {
    // :jobs 展示作业种类取 op 首段（"archive:zip:md5" → "archive"）。
    let kind = op.split(':').next().unwrap_or(op);
    let src_dir = base.display().to_string();
    let job_id = state.add_job(kind, names.len(), &src_dir, &target.display().to_string());
    // M24-9：取消标志与线程共享（覆盖层 x 置位）。
    // M28-3：暂停标志与进度计数随作业共享（p 切换；详情覆盖层读取）。
    // AUDIT-8：去 expect——登记异常时不 spawn（可读提示），不留悬挂线程。
    let Some((cancel, pause, progress)) = state.jobs.iter().find(|j| j.id == job_id).map(|j| {
        (
            j.cancel_requested.clone(),
            j.pause.clone(),
            j.progress.clone(),
        )
    }) else {
        return Some("后台作业登记异常：未找到作业".to_owned());
    };
    let tab_id = state.active;
    spawn_job_thread(
        job_tx,
        job_id,
        &JobSpec {
            op,
            names,
            base,
            target,
            tab_id,
            clear_tags_pane,
        },
        cancel,
        pause,
        progress,
    );
    None
}

/// M56-2：首次启动（未读取到任何配置文件）进入向导模式；否则正常浏览。
/// 纯函数便于测试隔离宿主环境变量（HOME/XDG_CONFIG_HOME/APPDATA）。
fn initial_mode_for_startup(config_exists: bool) -> InputMode {
    if config_exists {
        InputMode::default()
    } else {
        InputMode::TutorList {
            cursor: 0,
            search: None,
        }
    }
}

/// FIX-REMOTE-UX-4：表单 Insert 活跃时需要终端竖线光标（v 式插入条）。
fn cursor_style_wants_bar(mode: &InputMode) -> bool {
    matches!(mode, InputMode::RemoteForm { form, .. } if form.form.has_insert_cursor())
}

/// M126：绘制一帧并快照该帧缓冲区。
///
/// 必须用 `CompletedFrame::buffer`——`draw` 末尾会 `swap_buffers` 并重置新的
/// current buffer，之后 `terminal.current_buffer_mut()` 取到的是空缓冲区。
fn draw_and_snapshot<B: ratatui::backend::Backend>(
    terminal: &mut ratatui::Terminal<B>,
    state: &mut AppState,
    mode: &InputMode,
    msg: Option<&str>,
    cursor_style_bar: &mut bool,
    force_full_repaint: bool,
) -> Result<(), B::Error> {
    // FIX-REMOTE-UX-4：Insert 时设终端竖线光标；离开 Insert/退出返回默认形状。
    let want_bar = cursor_style_wants_bar(mode);
    if want_bar != *cursor_style_bar {
        use ratatui::crossterm::cursor::SetCursorStyle;
        let style = if want_bar {
            SetCursorStyle::BlinkingBar
        } else {
            SetCursorStyle::DefaultUserShape
        };
        let _ = ratatui::crossterm::execute!(std::io::stdout(), style);
        *cursor_style_bar = want_bar;
    }
    // FIX-GREP-FOCUS-1：同步 LiveFind 查看区焦点态（列表态 vs Tab 进入预览态）。
    state.live_find_focus_viewer = matches!(
        mode,
        InputMode::LiveFind {
            focus_viewer: true,
            ..
        }
    ) || crate::app::replace::viewer_in_live_find(state);
    // SCROLL-PERF：每帧渲染耗时 span（disabled 时 None，零开销）。
    let _render_span = crate::perf_log::Span::new("frame");
    // PERF-OBS：拆分 terminal.draw（widget 渲染）与 buffer clone。
    let _draw_span = crate::perf_log::Span::new("draw_widget");
    // PERF-DRAW-3：CSI 2026 同步更新——终端不支持时静默忽略未知序列。
    // 用 execute!（而非 queue!）使 Begin/End 立即下发：Begin 必须在 diff
    // 字节之前、End 必须在 backend.flush 之后，否则同步区间会跨帧不闭合。
    use ratatui::crossterm::terminal::{BeginSynchronizedUpdate, EndSynchronizedUpdate};
    let _ = ratatui::crossterm::execute!(std::io::stdout(), BeginSynchronizedUpdate);
    // PERF-DRAW-1：把伞形 draw_widget 拆出 render 闭包一段——日志里
    // draw_widget − render_closure 即 diff + crossterm 写 + flush 的耗时。
    let draw_result = terminal.draw(|frame| {
        let _render_span = crate::perf_log::Span::new("render_closure");
        render(frame, state, mode, msg);
        // FIX-REMOTE-UX-6：T1 退出后的首帧强制全量重写（清除默认样式 CJK 宽字符尾格鬼影）。
        if force_full_repaint {
            for cell in &mut frame.buffer_mut().content {
                cell.set_diff_option(ratatui::buffer::CellDiffOption::AlwaysUpdate);
            }
        }
    });
    // 即使 draw 报错也要闭合同步区间，避免终端卡在同步态。
    let _ = ratatui::crossterm::execute!(std::io::stdout(), EndSynchronizedUpdate);
    let completed = draw_result?;
    drop(_draw_span);
    // PERF-OBS：记录当前光标文件名/类型——定位「稳定卡在某文件前」。
    crate::perf_log::record("cursor", || {
        let tab = state.active_tab();
        let name = tab
            .entries
            .get(tab.cursor)
            .map(|e| e.name.as_str())
            .unwrap_or("?");
        let ext = std::path::Path::new(name)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        format!(
            "\"name\":\"{name}\",\"ext\":\"{ext}\",\"cursor\":{},\"entries\":{}",
            tab.cursor,
            tab.entries.len()
        )
    });
    let _clone_span = crate::perf_log::Span::new("buf_clone");
    state.screen_buf = Some(completed.buffer.clone());
    Ok(())
}

/// DOCKER-UI-7：无预览时 `DockerSelect`（S0/S1/S2）按 `Tab` 不退出覆盖层：
/// 把列表状态驻留在当前锚定栏，焦点切到对侧目录并回 `Normal`，清待决计数/
/// 前缀；覆盖层不随焦点搬家（渲染时仍固定在原锚定栏）。
pub(crate) fn docker_select_tab_suspend(
    state: &mut AppState,
    list: &mut docker_ui::DockerListState,
) -> InputMode {
    list.count = None;
    list.g_pending = false;
    list.d_pending = false;
    list.y_pending = false;
    let tab = state.active_tab_mut();
    let anchor = tab.focus;
    tab.focus = match anchor {
        crate::tab::Focus::Left => crate::tab::Focus::Right,
        crate::tab::Focus::Right => crate::tab::Focus::Left,
    };
    tab.docker_dormant = Some(docker_ui::DockerDormant {
        anchor,
        list: list.clone(),
    });
    InputMode::Normal
}

/// DOCKER-UI-7：焦点回到锚定栏时恢复驻留的容器列表（保留光标/滚动/搜索态）。
pub(crate) fn restore_docker_dormant_if_focused(state: &mut AppState, mode: &mut InputMode) {
    if !matches!(mode, InputMode::Normal) {
        return;
    }
    let Some(anchor) = state.active_tab().docker_dormant.as_ref().map(|d| d.anchor) else {
        return;
    };
    if state.active_tab().focus != anchor {
        return;
    }
    if let Some(dormant) = state.active_tab_mut().docker_dormant.take() {
        *mode = InputMode::DockerSelect(dormant.list);
    }
}

/// DOCKER-UI-7：驻留期间鼠标落在锚定栏时不穿透底层目录；左键聚焦锚定栏并
/// 恢复容器列表。返回 true 表示事件已被锚定栏覆盖层消费。
pub(crate) fn docker_dormant_mouse(
    state: &mut AppState,
    mode: &mut InputMode,
    mouse: &MouseEvent,
    area: ratatui::layout::Rect,
) -> bool {
    if !matches!(mode, InputMode::Normal) {
        return false;
    }
    let Some(anchor) = state.active_tab().docker_dormant.as_ref().map(|d| d.anchor) else {
        return false;
    };
    let [_, left, right, _] = pane_layout(area, state.config.ui.layout(), false);
    let pane = match anchor {
        crate::tab::Focus::Left => left,
        crate::tab::Focus::Right => right,
    };
    let inside = pane.width > 0
        && pane.height > 0
        && mouse.column >= pane.x
        && mouse.column < pane.x.saturating_add(pane.width)
        && mouse.row >= pane.y
        && mouse.row < pane.y.saturating_add(pane.height);
    if !inside {
        return false;
    }
    if mouse.kind == MouseEventKind::Down(MouseButton::Left) {
        state.active_tab_mut().focus = anchor;
        if let Some(dormant) = state.active_tab_mut().docker_dormant.take() {
            *mode = InputMode::DockerSelect(dormant.list);
        }
    }
    true
}

/// M126-5：按 `[ui] mouse_capture` 门控启用鼠标捕获——false 时不发送
/// EnableMouseCapture，rvifm 不处理鼠标事件，终端原生选择生效。
pub(crate) fn enable_mouse_capture(enabled: bool) {
    if enabled {
        let _ = ratatui::crossterm::execute!(std::io::stdout(), event::EnableMouseCapture);
    }
}

/// 事件循环：进入时终端已由 `ratatui::init` 处于 raw mode + 备用屏。
/// REMOTE-UX-8：每轮事件循环轮询后台连接结果；返回需要切换的模式（指纹/口令确认）。
fn poll_remote_connecting(
    state: &mut AppState,
    msg: &mut Option<String>,
    mode: &InputMode,
) -> Option<InputMode> {
    use remote_list::RemoteConnectResult;
    let is_anchor_active = state
        .remote_connecting
        .as_ref()
        .is_some_and(|c| state.active == c.tab_id && state.active_tab().focus == c.anchor);
    let conn = state.remote_connecting.as_mut()?;
    if conn.pending_result.is_none()
        && let Ok(res) = conn.rx.try_recv()
    {
        conn.pending_result = Some(res);
    }
    if !is_anchor_active {
        return None;
    }
    let res = conn.pending_result.take()?;
    let name = conn.name.clone();
    let params = conn.params.clone();
    let root = conn.root.clone();
    let tab_id = conn.tab_id;
    let anchor = conn.anchor;
    match res {
        RemoteConnectResult::Connected(be) => {
            state.remote_connecting = None;
            let saved_active = state.active;
            let saved_focus = state.active_tab().focus;
            state.active = tab_id;
            state.active_tab_mut().focus = anchor;
            exec::register_remote_session(state, &name, be);
            let result = exec::remote_enter(state, &name, &root);
            state.active_tab_mut().focus = saved_focus;
            state.active = saved_active;
            // REMOTE-UX-8：连接成功后立即清理进度提示，避免残留干扰目录浏览。
            // FIX-REMOTE-UX-3：T1 成功须退出 `:remote` 列表模式、自动显示远端 VFS 目录。
            match result {
                Ok(()) => {
                    *msg = None;
                    matches!(mode, InputMode::RemoteSelect(_)).then_some(InputMode::Normal)
                }
                Err(e) => {
                    *msg = Some(e);
                    None
                }
            }
        }
        RemoteConnectResult::Fingerprint(fp) => {
            state.remote_connecting = None;
            match params {
                Some(params) => {
                    *msg = None;
                    Some(InputMode::RemoteFingerprint { name, params, fp })
                }
                None => {
                    *msg = Some(format!("remote: {fp}"));
                    None
                }
            }
        }
        RemoteConnectResult::Auth => {
            state.remote_connecting = None;
            match params {
                Some(params) => {
                    *msg = None;
                    Some(InputMode::RemotePass {
                        name,
                        params,
                        input: String::new(),
                    })
                }
                None => {
                    *msg = Some(format!("remote: 手机 {name} 未授权 USB 调试"));
                    None
                }
            }
        }
        RemoteConnectResult::Err(e) => {
            // FIX-REMOTE-UX-5：失败提示只绑定 T1 的 remote_connecting.error（状态栏派生显示），
            // 不写入独立持久 msg——h/Esc/Enter 清 T1 即同步消失；历史仍入 :messages。
            if let Some(c) = state.remote_connecting.as_mut() {
                c.error = Some(e.clone());
            }
            state
                .messages
                .push(e, crate::app::message_log::MessageKind::Error);
            *msg = None;
            None
        }
    }
}

pub fn run(terminal: ratatui::DefaultTerminal) -> std::io::Result<()> {
    // 必须在 `ensure_default_config()` 生成默认配置之前判断。
    let first_run = !crate::config::config_path().exists();
    run_with_initial_mode(terminal, initial_mode_for_startup(!first_run))
}

/// UX-FIX-1218：左右两侧可见区同时补齐 lazy 元数据（此前只填焦点侧，
/// 导致非焦点栏长期显示 size 0 / 日期 `-`）。抽成函数便于回归测试。
pub(crate) fn fill_visible_attrs_both(state: &mut AppState, list_h: usize) {
    let active_tab = state.active;
    let left_scroll = state.active_tab().scroll;
    let right_scroll = state.active_tab().right.scroll;
    state.fill_visible_attrs(active_tab, false, left_scroll, list_h);
    state.fill_visible_attrs(active_tab, true, right_scroll, list_h);
}

/// DOCKER-UI-13：当前输入态（`DOCKER SEARCH` / `DOCKER FILTER`）的可编辑 query。
fn docker_input_query_mut(
    list: &mut crate::app::docker_ui::DockerListState,
) -> Option<&mut String> {
    match &mut list.search {
        crate::app::docker_ui::DockerSearchState::Input { query }
        | crate::app::docker_ui::DockerSearchState::FilterInput { query } => Some(query),
        _ => None,
    }
}

/// DOCKER-UI-13：输入变化后的定位——SEARCH incsearch 环绕定位，FILTER 钳制到首条匹配。
fn docker_ui_12_apply_input_query(
    list: &mut crate::app::docker_ui::DockerListState,
    viewport_h: usize,
    msg: &mut Option<String>,
) {
    match &list.search {
        crate::app::docker_ui::DockerSearchState::Input { .. } => {
            docker_ui_12_incsearch_jump(list, viewport_h, msg);
        }
        crate::app::docker_ui::DockerSearchState::FilterInput { .. } => {
            list.cursor = 0;
            list.clamp_cursor();
            list.adjust_scroll(viewport_h);
            *msg = None;
        }
        _ => {}
    }
}

/// DOCKER-UI-12/13：容器列表搜索/过滤输入态按键（从主循环抽出，便于回归）。
pub(crate) fn handle_docker_input_key(
    state: &mut AppState,
    list: &mut crate::app::docker_ui::DockerListState,
    msg: &mut Option<String>,
    key: KeyEvent,
    viewport_h: u16,
) -> Option<InputMode> {
    if key.kind != KeyEventKind::Press {
        return None;
    }
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let vh = viewport_h.saturating_sub(1).max(1) as usize;
    match key.code {
        KeyCode::Esc => {
            match list.search.clone() {
                crate::app::docker_ui::DockerSearchState::Input { .. } => {
                    list.cancel_search(vh);
                }
                crate::app::docker_ui::DockerSearchState::FilterInput { .. } => {
                    list.clear_filter_preserve(vh);
                }
                _ => {}
            }
            *msg = None;
        }
        KeyCode::Char('c') if ctrl => {
            if matches!(
                list.search,
                crate::app::docker_ui::DockerSearchState::Input { .. }
            ) {
                list.cancel_search(vh);
            } else {
                list.clear_filter_preserve(vh);
            }
            *msg = None;
        }
        KeyCode::Enter => {
            if list.visible_len() > 0 {
                match list.search.clone() {
                    crate::app::docker_ui::DockerSearchState::Input { query } => {
                        list.search = crate::app::docker_ui::DockerSearchState::Normal { query };
                    }
                    crate::app::docker_ui::DockerSearchState::FilterInput { query } => {
                        list.search = crate::app::docker_ui::DockerSearchState::Filtered { query };
                    }
                    _ => {}
                }
                *msg = None;
            }
        }
        KeyCode::Tab if !ctrl => {
            *msg = None;
            return Some(docker_select_tab_suspend(state, list));
        }
        // DOCKER-UI-13：SEARCH/FILTER 输入态所有可打印字符进查询；
        // `j/k` 不再被截获为导航，仅方向键移动高亮。
        KeyCode::Down => {
            list.move_by(1, vh);
        }
        KeyCode::Up => {
            list.move_by(-1, vh);
        }
        KeyCode::Backspace => {
            if let Some(query) = docker_input_query_mut(list) {
                query.pop();
            }
            docker_ui_12_apply_input_query(list, vh, msg);
        }
        KeyCode::Char(ch) if !ctrl => {
            if let Some(query) = docker_input_query_mut(list) {
                query.push(ch);
            }
            docker_ui_12_apply_input_query(list, vh, msg);
        }
        _ => {}
    }
    None
}

/// DOCKER-UI-12：容器列表 `/` 搜索输入期 incsearch——输入变化即从进入搜索前
/// 光标 `search_origin` 环绕定位首个匹配项（无匹配回 origin 并提示）。
pub(crate) fn docker_ui_12_incsearch_jump(
    list: &mut crate::app::docker_ui::DockerListState,
    viewport_h: usize,
    msg: &mut Option<String>,
) {
    let query = list.search_query().unwrap_or("").trim().to_owned();
    let fallback = list
        .search_origin
        .min(list.containers.len().saturating_sub(1));
    if query.is_empty() {
        list.cursor = fallback;
        list.adjust_scroll(viewport_h);
        *msg = None;
        return;
    }
    match list.find_search_match(&query, list.search_origin, true) {
        Some(idx) => {
            list.cursor = idx;
            list.adjust_scroll(viewport_h);
            *msg = None;
        }
        None => {
            list.cursor = fallback;
            list.adjust_scroll(viewport_h);
            *msg = Some("无匹配".to_owned());
        }
    }
}

/// DOCKER-UI-9：远端预览防抖派发——按当前焦点条目的逻辑 key 做防抖，到期后
/// 把文件/目录读取交给后台线程，立即返回不阻塞事件循环。同一 key 在途不重复
/// 派发；失败按 key 锁存。返回需要写入状态栏的可读错误（成功/等待返回 None）。
pub(crate) fn schedule_remote_preview(state: &mut AppState) -> Option<String> {
    let tab_idx = state.active;
    let debounce_ms = state.config.ui.preview_debounce_ms;
    let max_in_memory = state.config.transfer.max_in_memory_bytes;
    let (remote, full, is_dir, key) = {
        let tab = state.tabs.get(tab_idx)?;
        if !tab.view_mode {
            return None;
        }
        let crate::tab::Location::Remote { remote, path } = tab.focused_location() else {
            return None;
        };
        let item = tab.focused_entries().get(tab.focused_cursor())?;
        let full = crate::tab::remote_child_path(path, &item.name);
        let key = crate::tab::remote_preview_key(remote, &full);
        (remote.clone(), full, item.is_dir, key)
    };
    let spawn_now = {
        let tab = state.tabs.get_mut(tab_idx)?;
        let failed = tab.archive_preview_failed.as_deref() == Some(key.as_str());
        let ready = if is_dir {
            tab.remote_dir_preview
                .as_ref()
                .is_some_and(|d| d.key == key)
        } else {
            tab.archive_preview_key.as_deref() == Some(key.as_str())
                && tab.archive_preview_tmp.is_some()
        };
        if ready || failed || tab.archive_preview_inflight.as_deref() == Some(key.as_str()) {
            tab.archive_preview_pending = None;
            false
        } else {
            let same_key = tab
                .archive_preview_pending
                .as_ref()
                .is_some_and(|(k, _)| k == &key);
            let due = tab
                .archive_preview_pending
                .as_ref()
                .is_some_and(|(k, since)| {
                    k == &key && crate::tab::preview_debounce_due(*since, debounce_ms)
                });
            if due {
                tab.archive_preview_pending = None;
                true
            } else {
                if !same_key {
                    tab.archive_preview_pending = Some((key.clone(), std::time::Instant::now()));
                }
                false
            }
        }
    };
    if !spawn_now {
        return None;
    }
    let Some(backend) = state.remote_sessions.get(&remote).cloned() else {
        let tab = state.tabs.get_mut(tab_idx)?;
        if tab.current_preview_key().as_deref() != Some(key.as_str()) {
            return None;
        }
        return if is_dir {
            tab.record_remote_dir_preview_result(key, Err("remote: 会话已断开".to_owned()))
        } else {
            tab.record_preview_copy_result(key, Err("remote: 会话已断开".to_owned()))
        };
    };
    {
        let tab = state.tabs.get_mut(tab_idx)?;
        tab.archive_preview_inflight = Some(key.clone());
    }
    let tx = state.remote_preview_tx.clone();
    if !crate::app::exec::spawn_remote_preview_worker(
        tx,
        tab_idx,
        remote,
        backend,
        key.clone(),
        full,
        is_dir,
        max_in_memory,
    ) {
        let tab = state.tabs.get_mut(tab_idx)?;
        if tab.archive_preview_inflight.as_deref() == Some(key.as_str()) {
            tab.archive_preview_inflight = None;
        }
        return if is_dir {
            tab.record_remote_dir_preview_result(key, Err("远端预览线程启动失败".to_owned()))
        } else {
            tab.record_preview_copy_result(key, Err("远端预览线程启动失败".to_owned()))
        };
    }
    None
}

/// SEARCH-ALIGN-1：多选删除确认返回来源视图（保留 LiveFind S2）。
pub(crate) fn live_find_confirm_back(state: &crate::state::AppState) -> InputMode {
    if state.live_find.is_some() {
        InputMode::LiveFind {
            normal: true,
            focus_viewer: false,
        }
    } else {
        InputMode::Normal
    }
}

/// DOCKER-UI-10：消费后台容器列表加载结果（Ready / 需要 sudo 密码 / 错误）。
pub(crate) fn handle_docker_load_result(
    state: &mut AppState,
    result: Result<crate::remote::docker::DockerLoadOutcome, String>,
    mode: &mut InputMode,
    msg: &mut Option<String>,
) {
    use crate::remote::docker::{DockerListMode, DockerLoadOutcome};
    match result {
        Ok(DockerLoadOutcome::Ready {
            mode: list_mode,
            containers,
        }) => {
            if containers.is_empty() {
                *msg = Some(match list_mode {
                    DockerListMode::Regular => "docker: 无容器（daemon 已连接）".to_owned(),
                    DockerListMode::Sudo => "docker: 无容器（sudo 列表为空）".to_owned(),
                    DockerListMode::Merge => "docker: 无容器（常规与 sudo 列表均为空）".to_owned(),
                });
                return;
            }
            state.active_tab_mut().docker_dormant = None;
            // DOCKER-UI-16：加载默认排序固定 `name↑`（不继承所在栏目录排序、
            // 不持久化）；`merge` 保持常规在前、sudo 在后，各组内按默认排序排。
            let spec = docker_ui::DockerSortSpec {
                field: docker_ui::DockerSortField::Name,
                desc: false,
            };
            let (mut regular, mut sudo): (Vec<_>, Vec<_>) = containers
                .into_iter()
                .partition(|c| c.source != crate::remote::docker::ContainerSource::Sudo);
            if list_mode == DockerListMode::Merge {
                docker_ui::sort_docker_containers(&mut regular, spec);
                docker_ui::sort_docker_containers(&mut sudo, spec);
                regular.extend(sudo);
            } else {
                regular.extend(sudo);
                docker_ui::sort_docker_containers(&mut regular, spec);
            }
            let mut st = docker_ui::DockerListState::new_with_mode(list_mode, regular);
            st.sort = Some(spec);
            *mode = InputMode::DockerSelect(st);
            *msg = None;
        }
        Ok(DockerLoadOutcome::SudoPasswordRequired { mode: list_mode }) => {
            *mode = InputMode::AskPass {
                input: String::new(),
                op: crate::privilege::PrivOp::DockerList { mode: list_mode },
            };
            *msg = Some(format!(
                "sudo 需要密码：输入后读取容器列表（{}模式，Esc 取消）",
                list_mode.label()
            ));
        }
        Err(e) => *msg = Some(e),
    }
}

fn run_with_initial_mode(
    mut terminal: ratatui::DefaultTerminal,
    initial_mode: InputMode,
) -> std::io::Result<()> {
    // 启动耗时诊断：`RVIFM_STARTUP_TRACE=1 rvifm` 打印各阶段耗时（默认关闭）。
    let trace_start = std::time::Instant::now();
    macro_rules! startup_step {
        ($name:expr) => {
            if std::env::var_os("RVIFM_STARTUP_TRACE").is_some() {
                eprintln!("startup {}: {:?}", $name, trace_start.elapsed());
            }
        };
    }
    // M47-6：终端焦点事件用于从其它窗口切回时防御性切英文（不支持的终端
    // 不会发该事件，Normal 模式 Esc 兜底）。
    let _ = ratatui::crossterm::execute!(std::io::stdout(), event::EnableFocusChange);
    // M46-6：首次启动生成带注释的默认 config.toml 与键位/opener 示例；
    // 已存在文件不覆盖，失败静默降级（不与下面的加载错误提示冲突）。
    config::ensure_default_config();
    startup_step!("default_config");
    // M5-1：启动加载用户配置；缺失用默认值，语法错误在状态栏提示（不退出）。
    let mut msg: Option<String> = None;
    let config = match config::load() {
        Ok(cfg) => cfg,
        Err(e) => {
            msg = Some(e);
            config::Config::default()
        }
    };
    // I18N-CMD：按 locale.toml > LC_ALL/LANG > zh-CN 设置启动时界面语言。
    crate::i18n::init();
    // M126-5：鼠标捕获按 `[ui] mouse_capture` 门控（默认启用；禁用时终端
    // 原生选择生效）。禁用在 main 的 restore 后统一执行。
    enable_mouse_capture(config.ui.mouse_capture);
    // M16 NAV-1：加载 [quickjump] char→keyword 别名（一次）。
    config::init_quickjump();
    // AUDIT-13：[ui] theme 启动激活（内置优先、用户主题次之；失败提示
    // 不 panic——保留配置错误或回退默认 Dark）。
    if let Some(name) = &config.ui.theme
        && let Err(e) = crate::theme::activate(name)
        && msg.is_none()
    {
        msg = Some(format!("主题激活失败: {e}"));
    }
    // M23-5：加载 [frecency] per-topic 设置（λ/容量上限）。
    crate::frecency::init_settings(&config.frecency);
    // AUDIT-1/AUDIT-4：TUI 启动合并降级 pending + 惰性 compaction 移到后台线程
    // （不阻塞首帧绘制；事件表大或 redb 锁竞争时原先会卡住画面）。合并与压实
    // 顺序保持（先 merge 再 compact），只读红线不变（pick 不触发）。
    startup_step!("frecency_bg_spawn");
    let ignore_patterns = config.frecency.ignore_patterns.clone();
    std::thread::spawn(move || {
        crate::frecency::merge_pending_startup();
        crate::frecency::lazy_compact_on_startup();
        // M50-3：shell 历史批量记账（238 名 ~7s）移后台，不阻塞首帧。
        crate::shell_history::record_new_commands(true, &ignore_patterns);
    });
    // M10-5 GAP-1：加载 [normal] 键位分层（prepend/append/replace）。
    config::init_keymap_layers();
    // M85：配置在构造前决定协议查询，关闭时直接 halfblocks（零 2s 等待）。
    let allow_image_query = config.preview.image_protocol_query;
    let mut state = AppState::new_with_image_query(
        Tab::from_physical(&std::env::current_dir()?, config.clone())?,
        allow_image_query,
    );
    // IDX-8：启动时设置索引缓存开关与预热开关（先取后移动）。
    crate::archive::set_preindex_on_browse(config.archive.preindex_on_browse);
    crate::archive::configure_archive_cache(config.archive.index_cache);
    state.config = config;
    // MSGLOG：仅按配置读取容量，进程内缓存、绝不落盘。
    state.messages = crate::app::message_log::MessageLog::new(
        state
            .config
            .ui
            .messages_limit
            .unwrap_or(crate::app::message_log::DEFAULT_MESSAGES_LIMIT),
    );
    // M85：构造期已按配置关闭查询；这里再次兜底（含运行时配置重载路径）。
    if !state.config.preview.image_protocol_query {
        state.image_engine.force_halfblocks();
    }
    // M50-3：shell 历史补全候选 + 增量记账（默认开，失败静默降级）。
    if state.config.command.scan_shell_history {
        state.history_commands = crate::shell_history::read_all_commands();
        startup_step!("history_read");
    }
    // M25-1：会话恢复（关闭/缺失/损坏 → 保持初始 CWD tab）。
    // M32-3：恢复跳过的 tab 汇入状态栏提示（远端重连失败/归档缺失）。
    startup_step!("appstate_new");
    let hints = crate::session::restore_session_with_hints(&mut state);
    // M67-4：会话若停在沙箱而临时目录已被系统清理，启动时重建。
    if state.tabs.iter().any(|t| {
        matches!(&t.location, Location::Physical(p) if crate::tutor::is_sandbox_path(p))
            || matches!(&t.right.location, Location::Physical(p) if crate::tutor::is_sandbox_path(p))
    }) {
        let _ = crate::tutor::ensure_sandbox();
    }
    if let Some(h) = hints.first() {
        msg = Some(h.clone());
    }
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_mode_maps(keymap, &config::keymap_layers());
    let mut mode = initial_mode;
    startup_step!("session_restore");
    let ime_worker = crate::ime::ImeWorker::start(state.config.ime.clone());
    startup_step!("ime_worker");
    // Worker 启动时即处理初始 Normal 状态；后续转换由事件循环边界驱动。
    let mut ime_was_editable =
        ime_editable_mode_for(&mode, state.config.ui.command_mode_force_ascii);
    let mut ime_was_command = matches!(mode, InputMode::Command { .. });
    // M48-9：终端不发 FocusGained 时仍周期探测切英文（1s 量级；事件循环每
    // 100ms 醒来一次，故无需额外线程）。仅在 Normal 模式生效，不覆盖已保存态。
    const IME_PERIODIC_MS: u64 = 1_000;
    let mut next_ime_force =
        std::time::Instant::now() + std::time::Duration::from_millis(IME_PERIODIC_MS);
    // FOCUS-2：`probe=focused` 时一次性检测 tmux / screen 焦点事件能力。查询含
    // 200ms 上限，放在后台线程执行以免阻塞启动；失败静默降级，不在热路径重复。
    #[cfg(target_os = "linux")]
    if state.config.ime.probe == crate::config::ImeProbe::Focused {
        let _ = std::thread::spawn(|| {
            crate::focus::ensure_focus_probe(crate::config::ImeProbe::Focused);
        });
    }
    // FLICKER-1：后台一次性探测 tmux 是否转发焦点事件——决定是否还需 1s 周期兜底
    // 全量重绘（用户 tmux 已开 focus-events 时完全关闭周期重绘，零多余输出）。
    crate::focus::spawn_tmux_focus_events_probe();
    // AUDIT-6：多键序列可配置超时（`[keymap] seq_timeout_ms`，缺省 500）。
    // 待决 seq 的截止时刻：seq 变化时重置，空时清除；超时清空 seq
    // （不吞后续按键）。`seq_len` 变化检测用于区分"同一段待决"与"新键"。
    let seq_timeout_ms = state.config.keymap.seq_timeout_ms;
    let mut seq_deadline: Option<std::time::Instant> = None;
    // PERF-IDLE：上一帧是否有事件到达——用于静止时跳过重画。
    let mut prev_polled = true;
    // FIX-REMOTE-UX-4：当前终端光标是否已切到 BlinkingBar（仅变化时发 DECSCUSR）。
    let mut cursor_style_bar = false;
    // FIX-REMOTE-UX-6：上一轮绘制是否处于 T1（用于 T1 退出后首帧强制全量刷新）。
    let mut prev_remote_t1 = false;
    // FIX-1222：滚轮事件批内合并时暂存扫到的非滚轮事件，下一轮优先处理。
    let mut deferred_ev: Option<Event> = None;
    // SCROLL-FIX：上一已绘制帧的状态栏消息——仅在消息内容变化时驱动重绘，
    // 避免 `w` 等静态提示常驻时 idle_skip 永不生效、空闲仍每 100ms 重绘。
    let mut last_drawn_msg: Option<String> = None;
    let mut last_drawn_pending: Option<String> = None;
    // MSG-TTL：瞬时提示 3 秒直接清空、焦点/标签切换即清；持续提示豁免。
    let mut status_msg =
        crate::app::status_msg::StatusMessageState::new((state.active, state.active_tab().focus));
    // UX-FIX-1220-7：上一帧归档索引轮询文案——仅在轮询结果变化时强制重绘，
    // 避免失败任务常驻时每 100ms 空转重绘。
    let mut last_index_poll_msg: Option<String> = None;
    // PDF-LIMIT / FLICKER-1：焦点返回强制重绘标志 + tmux 周期兜底时间戳。
    let mut force_redraw = false;
    let mut last_tmux_repaint = std::time::Instant::now();
    // M92-3：外部变更刷新去抖（150ms 窗口内多次事件合并为一次）。
    let mut last_fs_refresh: Option<std::time::Instant> = None;
    // M98-2：外部 statusline 生成器最多每秒一次，后台执行不阻塞绘制。
    let mut last_statusline: Option<std::time::Instant> = None;
    // PERF-PREVIEW：目标变更检测、协作取消代次与停留 1.5s 索引触发。
    let mut last_preview_target: Option<PathBuf> = None;
    let mut preview_dwell: Option<(PathBuf, std::time::Instant)> = None;
    let mut preview_index_fired: Option<PathBuf> = None;
    let mut last_seq_len = 0usize;
    // M13-8：后台作业通道（多作业共存，run 退出时 rx 关闭）。
    let (job_tx, job_rx) = std::sync::mpsc::channel::<crate::state::JobUpdate>();
    // M23-9：副本修改防抖后的上传请求通道（监听线程回传，run 循环消费）。
    let (upload_tx, upload_rx) = std::sync::mpsc::channel::<crate::state::UploadRequest>();
    state.upload_tx = Some(upload_tx);
    // M25-5：git 状态查询回传通道（后台线程 → run 循环回填缓存）。
    let (git_tx, git_rx) = std::sync::mpsc::channel::<(
        std::path::PathBuf,
        std::io::Result<crate::git::GitDirStatus>,
    )>();
    state.git_tx = Some(git_tx);
    loop {
        // M41-4：视口偏移同步（上一帧输入处理后的光标落点落盘 Tab/Pane
        // scroll；渲染与鼠标命中测试共用同一偏移）。
        {
            let size = terminal.size()?;
            let area = ratatui::layout::Rect::new(0, 0, size.width, size.height);
            let [_, left, _, _] =
                pane_layout(area, state.config.ui.layout(), state.active_tab().view_mode);
            let mut list_h = left_list_area(state.config.ui.pane_borders, left).height as usize;
            // M45-8c：Tutor 面板遮住 pane 底部——视口高度须扣除面板，
            // `G`/j 滚动到底部时高亮仍落在可见区（不被面板挡住）。
            if state.tutor.is_some() {
                let panel_h = crate::app::render::tutor_panel_height(area.height) as usize;
                list_h = list_h.saturating_sub(panel_h);
            }
            state.active_tab_mut().sync_viewport_scroll(list_h);
            // UX-FIX-1218：左右两侧可见区都补齐 lazy 元数据。
            fill_visible_attrs_both(&mut state, list_h);
        }
        let markdown_width =
            crate::app::preview::markdown_preview_width(&state, terminal.size()?.width);
        // PERF-PREVIEW：目标变更即置取消标志（协作式，worker 在检查点退出）。
        // 同时清掉旧目标的 pending，避免新目标的 worker 被旧 pending 挡住。
        let perf_target = state.active_tab().preview_target();
        if perf_target.as_deref() != last_preview_target.as_deref() {
            state
                .preview_cancel
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            state.special_pending = None;
            state.md_preview_pending = None;
            preview_dwell = None;
            preview_index_fired = None;
            last_preview_target = perf_target.clone();
        }
        // PERF-PREVIEW：光标停留可索引归档 1500ms → 入队既有全局串行索引队列；
        // 已缓存/已入队/已失败由 request_preview_index 去重，滚动不取消索引任务。
        if state.active_tab().view_mode
            && let Some(target) = perf_target.as_deref()
            && crate::preview::preview_kind(target) == crate::preview::PreviewKind::Archive
            && crate::preview::is_streaming_archive(
                &target
                    .file_name()
                    .map(|n| n.to_string_lossy().to_ascii_lowercase())
                    .unwrap_or_default(),
            )
        {
            if preview_dwell.as_ref().is_none_or(|(p, _)| p != target) {
                preview_dwell = Some((target.to_path_buf(), std::time::Instant::now()));
            }
            let dwell_due = preview_dwell.as_ref().is_some_and(|(p, since)| {
                p == target && since.elapsed() >= std::time::Duration::from_millis(1500)
            });
            if dwell_due && preview_index_fired.as_deref() != Some(target) {
                crate::archive::request_preview_index(target);
                preview_index_fired = Some(target.to_path_buf());
            }
        } else {
            preview_dwell = None;
        }
        // SCROLL-FIX：先收割上一轮后台预览结果（viewer/special/image/pdf_page），
        // 再做 follow/refresh 判定——否则快速完成的 Viewer 结果仍躺在通道里，
        // `viewer_pending` 已到期会让 refresh 每帧重新 spawn 并抬高 generation，
        // 结果反被丢弃，形成空闲循环重绘/无限 spawn。
        let mut preview_dirty = state.drain_preview_results();
        // DOCKER-UI-9：收割后台远端预览结果（仅当前 tab/当前焦点 key 匹配时应用）。
        let (remote_preview_dirty, remote_preview_msg) = state.drain_remote_preview_results();
        preview_dirty |= remote_preview_dirty;
        if let Some(m) = remote_preview_msg {
            msg = Some(m);
        }
        // M42：预览跟随——焦点留在原 pane 时，任何输入/鼠标/命令导致的
        // 光标或目录变化，都在绘制前同步到对侧预览（预览窗格内不跟随）。
        // FIX-15：md 宽度先算好传入——缓存命中的回访目标不进入 pending/
        // 「加载中」占位路径（此前 md 回访已预览文件也反复闪加载）。
        state.refresh_viewer_async(markdown_width);
        // M115：md 若已命中缓存，不会再发异步渲染结果；必须在此按缓存校正
        // 查看器行数，否则 `G`/`j` 用源文件行数滚动，停在文件中段。
        state.sync_markdown_viewer_line_count(markdown_width);
        state.sync_viewer_wrap_line_count();
        // M61：大文件映射视口读取器（mmap 是 O(1)，不读内容）。
        let virtual_threshold = state.config.preview.virtual_text_threshold;
        if let Some(path) = state.active_tab().preview_target()
            && crate::viewport::use_for(&path, virtual_threshold)
            && state.viewport_text.as_ref().map(|v| v.path()) != Some(path.as_path())
        {
            state.viewport_text = crate::viewport::ViewportText::open(&path).ok();
        }
        // M117：只要图片会被完整渲染就启动后台解码。此前只在预览获焦时解码，
        // `:view`（`w`）未按 Tab、普通侧栏预览都会永久停在「图片解码中」。
        // PERF-FIX P0b：图片解码同样受 view_mode 门控——S0（未按 w / :view）不触发，
        // 对齐 special 预览的 `view_mode` 门控（本轮日志证实 S0 滚动经过 png/jpg 仍解码）。
        if state.active_tab().view_mode
            && state.active_tab().thumb_grid.is_none()
            && let Some((path, full)) = state.rendered_image_target()
            && full
            && crate::preview::preview_kind(&path) == crate::preview::PreviewKind::Image
        {
            let debounce_ms = state.config.ui.preview_debounce_ms;
            let dominated = state
                .active_tab()
                .viewer_pending
                .as_ref()
                .is_some_and(|(p, since)| {
                    p != &path || !crate::tab::preview_debounce_due(*since, debounce_ms)
                });
            if !dominated {
                let page = state.preview_image_page(&path);
                state.ensure_image_preview_page(&path, page);
            }
        }
        // IMGUX：仅当前图片稳定解码后预取相邻图片（快速滚动/防抖期不触发）。
        state.maybe_prefetch_adjacent_image();
        // IMGUX-FIX2：网格模式按当前可见行异步调度缩略图解码。
        state.schedule_visible_thumbs();
        // M60-4：Office/归档/PDF 文本的重型解析走后台（PDF 视觉页仍需 Frame，留在 UI 线程）。
        // PERF-FIX P0：预览门控——非 view 模式（未按 w）不触发重型解析，
        // 对齐 refresh_viewer_follow 的 `!view_mode` 门控（tab.rs）。
        if state.active_tab().view_mode
            && let Some(path) = state.active_tab().preview_target()
        {
            let kind = crate::preview::preview_kind(&path);
            let is_md = path.extension().is_some_and(|e| {
                matches!(
                    e.to_string_lossy().to_ascii_lowercase().as_str(),
                    "md" | "markdown"
                )
            });
            // FIX-PDF-TEXT：PDF 文本 worker 默认配置（pdf_image_pages=1）也要派发。
            let special = matches!(
                kind,
                crate::preview::PreviewKind::Office
                    | crate::preview::PreviewKind::Archive
                    | crate::preview::PreviewKind::Pdf
            ) || (is_md && state.config.preview.markdown_render);
            if special {
                let debounce_ms = state.config.ui.preview_debounce_ms;
                let dominated =
                    state
                        .active_tab()
                        .viewer_pending
                        .as_ref()
                        .is_some_and(|(p, since)| {
                            p != &path || !crate::tab::preview_debounce_due(*since, debounce_ms)
                        });
                if !dominated {
                    let external = state.config.preview.archive_external_listing;
                    state.ensure_special_preview_at_width(&path, external, markdown_width);
                }
            }
        }
        // M107-3/PREVIEW-DEBOUNCE：frecency 预览重型预览也做防抖。
        let frecency_special_target = {
            let debounce_ms = state.config.ui.preview_debounce_ms;
            let frecency_preview_enabled = state.config.preview.frecency_preview;
            let pane_opt = state
                .active_tab_mut()
                .pane_frecency
                .as_mut()
                .filter(|p| p.preview_open || frecency_preview_enabled);
            match pane_opt {
                // SEARCH-UX-1：防抖判定抽成 settled_preview_target，与搜索视图共用。
                Some(pane) => {
                    let visible = crate::app::exec::filter_frecency_pane(pane);
                    let path = visible
                        .get(pane.cursor)
                        .map(|entry| std::path::PathBuf::from(&entry.path));
                    match path {
                        Some(path) => crate::state::settled_preview_target(
                            &mut pane.preview_debounce_since,
                            &path,
                            debounce_ms,
                        ),
                        None => {
                            pane.preview_debounce_since = None;
                            None
                        }
                    }
                }
                None => None,
            }
        };
        if let Some(fpath) = frecency_special_target {
            let fkind = crate::preview::preview_kind(&fpath);
            let fis_md = fpath.extension().is_some_and(|e| {
                matches!(
                    e.to_string_lossy().to_ascii_lowercase().as_str(),
                    "md" | "markdown"
                )
            });
            let fspecial = matches!(
                fkind,
                crate::preview::PreviewKind::Office
                    | crate::preview::PreviewKind::Archive
                    | crate::preview::PreviewKind::Pdf
            ) || (fis_md && state.config.preview.markdown_render);
            if fspecial {
                let external = state.config.preview.archive_external_listing;
                state.ensure_special_preview_at_width(&fpath, external, markdown_width);
            }
        }
        // SEARCH-UX-1：搜索视图选中项的重型预览启动点（md / Office / PDF 文本），
        // 与上面两个启动点并列；图片解码经 rendered_image_target 覆盖。
        state.ensure_live_find_preview(markdown_width);
        // DOCKER-UI-2-2 / DOCKER-UI-8 / DOCKER-UI-9：容器/远端预览——防抖到期后
        // 由后台线程读取文件临时副本或结构化目录快照，UI 线程不阻塞；结果由
        // 循环顶部 `drain_remote_preview_results` 按当前 tab/key 校验后应用。
        if let Some(m) = schedule_remote_preview(&mut state) {
            msg = Some(m);
        }
        // ARCHIVE-PREVIEW-2（取代 PVIEW-4）：归档 VFS 内恢复成员预览——按 w 开启
        // 预览后，光标变化解出临时只读副本（按 key 缓存 + 防抖）。成员本身是
        // 嵌套归档时不提取（第二层解析由 archive_member_preview_allowed 拦截）。
        {
            let tab = state.active_tab();
            if tab.view_mode
                && let crate::tab::Location::Archive { host, inner } = tab.focused_location()
            {
                let member = tab
                    .focused_entries()
                    .get(tab.focused_cursor())
                    .map(|i| i.name.clone());
                if let Some(name) = member {
                    let full = if inner.as_os_str().is_empty() {
                        name.clone()
                    } else {
                        format!("{}/{}", inner.to_string_lossy().replace('\\', "/"), name)
                    };
                    let key = crate::tab::archive_member_key(host, inner, &name);
                    // DOCKER-PREVIEW-FIX-4：同 key 失败锁存，避免重复解压同一成员。
                    let stale = state.active_tab().preview_copy_stale(&key);
                    if stale && crate::app::exec::archive_member_preview_allowed(&name) {
                        // M53-8：目标稳定后再解临时副本（快速 j/k 不生成中间预览）。
                        let due = state
                            .active_tab()
                            .archive_preview_pending
                            .as_ref()
                            .is_some_and(|(k, since)| {
                                k == &key
                                    && crate::tab::preview_debounce_due(
                                        *since,
                                        state.config.ui.preview_debounce_ms,
                                    )
                            });
                        let registered = state
                            .active_tab()
                            .archive_preview_pending
                            .as_ref()
                            .map(|(k, _)| k == &key)
                            .unwrap_or(false);
                        if due {
                            let h = host.clone();
                            let res =
                                crate::app::exec::extract_member_to_temp(&mut state, &h, &full);
                            msg = state.active_tab_mut().record_preview_copy_result(key, res);
                        } else if !registered {
                            state.active_tab_mut().archive_preview_pending =
                                Some((key, std::time::Instant::now()));
                        }
                    } else if !crate::app::exec::archive_member_preview_allowed(&name) {
                        state.active_tab_mut().clear_preview_slots();
                    } else {
                        state.active_tab_mut().archive_preview_pending = None;
                    }
                }
            } else if (state.active_tab().archive_preview_key.is_some()
                || state.active_tab().archive_preview_tmp.is_some()
                || state.active_tab().archive_preview_failed.is_some()
                || state.active_tab().archive_preview_pending.is_some()
                || state.active_tab().archive_preview_inflight.is_some()
                || state.active_tab().remote_dir_preview.is_some())
                && (!state.active_tab().view_mode
                    || !matches!(
                        state.active_tab().focused_location(),
                        crate::tab::Location::Remote { .. }
                    ))
            {
                // 远端槽位由上面的 Remote 块管理；离开远端/归档或关闭预览才清。
                state.active_tab_mut().clear_preview_slots();
            }
        }
        // FOCUS-3：后台检测线程写入的一次性降级提示，非阻塞取进状态栏一行；
        // 不弹窗、不打断操作，已有消息优先保留。
        if let Some(hint) = crate::focus::take_pending_hint()
            && msg.is_none()
        {
            msg = Some(hint);
        }
        // M126：绘制并快照渲染缓冲区，供鼠标文本选区抽取“所见字符”。
        // PERF-IDLE：静止时（poll 超时无事件、无状态栏消息、非交互模式、无后台工作）
        // 跳过重画，每帧 40ms → 0ms；有输入或状态变化时仍正常绘制。
        // FLICKER-1：焦点返回的全量重绘**禁止物理清屏**（ratatui `Terminal::clear()`
        // 会先 DSR 查光标再发 `CSI 2J` 清屏并整屏重写——1Hz 清屏即用户看到的持续闪烁）。
        // 改为只重置后备缓冲：下一帧对空白后备缓冲全量 diff，原地重写所有内容单元格
        // （无空白帧、无 DSR 往返；tmux 值面恢复能力不变）。
        // 周期兜底仅在 tmux 且 `focus-events` 未确认开启时生效；确认 `on` 时完全
        // 不做周期重绘，仅靠 `FocusGained` 触发一次原地全量重绘。
        if crate::focus::needs_periodic_tmux_repaint(
            crate::focus::in_tmux(),
            crate::focus::tmux_focus_events_confirmed_on(),
        ) && last_tmux_repaint.elapsed() >= std::time::Duration::from_secs(1)
        {
            force_redraw = true;
            last_tmux_repaint = std::time::Instant::now();
        }
        // PREVIEW-FIX：绘制前收割后台预览结果（md / viewer / special / image /
        // pdf_page / 线程化协议 resize），有结果到达即置 dirty 强制本帧绘制——
        // 结果帧不得被 idle skip 吞掉；PDF 视觉页也在此启动本帧渲染所需的后台解码。
        // SCROLL-FIX：`preview_dirty` 已在主循环顶部预收割时初始化。
        // M97：收割 Markdown 渲染结果（generation 丢弃过期结果）。
        while let Ok((_generation, path, width, lines)) = state.md_rx.try_recv() {
            preview_dirty = true;
            // M111-1：MD 结果无论代次是否匹配都要清 pending——否则 md 路径的
            // `special_pending` 永不复位，后续文件/重试再也不会发起渲染请求。
            if state.special_pending.as_deref() == Some(path.as_path()) {
                state.special_pending = None;
            }
            if state.md_preview_pending.as_ref() == Some(&(path.clone(), width)) {
                state.md_preview_pending = None;
            }
            // M111-1：行数同步不依赖 generation——其它预览请求抬高 generation
            // 时，只要路径仍是当前查看目标，就应同步真实渲染行数，否则 G 到不了末尾。
            let count = lines.len();
            // FIX-15：md 结果到达后同步查看器目标（此前只同步行数、路径不
            // 动——viewer.path 冻结在 `w` 激活文件，回访其它 md 重新闪加载）。
            if state.active_tab().view_mode && !state.active_tab().preview_focus {
                state
                    .active_tab_mut()
                    .commit_viewer_target(path.clone(), count, count);
            } else if let Some(v) = state.active_tab_mut().viewer.as_mut()
                && v.path.as_deref() == Some(path.as_path())
            {
                v.line_count = count;
                v.total_lines = count;
            }
            let search_lines: Vec<String> = lines
                .iter()
                .map(|line| {
                    line.spans
                        .iter()
                        .map(|span| span.content.as_ref())
                        .collect::<String>()
                })
                .collect();
            let pending_query = state
                .active_tab()
                .viewer
                .as_ref()
                .filter(|v| v.path.as_deref() == Some(path.as_path()))
                .and_then(|v| v.query.clone());
            if let Some(query) = pending_query {
                state
                    .active_tab_mut()
                    .viewer_search_commit_lines(&query, &search_lines);
            }
            // Markdown results are path/width keyed and safe to cache even if
            // another preview kind advanced the shared generation meanwhile.
            let key = path.clone();
            state.md_preview.insert(key, (path, width, lines));
        }
        // M60-1：收割后台预览载荷（只接受当前代次；快速导航不渲染中间预览）。
        preview_dirty |= state.drain_preview_results();
        // PP-8-S2：S1/S2 PDF 视觉页栅格化请求（后台 worker；渲染线程只读缓存）。
        state.refresh_pdf_page_async();
        // M85：收割后台 resize+encode 结果（ThreadProtocol 更新）。
        preview_dirty |= state.drain_image_resizes();
        if force_redraw {
            // 清屏后强制本帧重画（prev_polled 置真使 idle_skip 失效）。
            terminal.swap_buffers();
            force_redraw = false;
            prev_polled = true;
        }
        // IDX-4/8：归档索引任务轮询（完成刷新列表 / 进度文案）+ 目录预热。
        // UX-FIX-1220-7：必须在绘制决策之前执行——否则完成刷新后的列表与进度
        // 文案晚一帧，且可能被 idle_skip 吞掉（需按键/退出重进才见成员）。
        let mut archive_poll_changed = false;
        {
            let cfg = state.config.clone();
            // FIX-A1-followup / followup-2：msg 在帧外声明、跨帧持久。归档索引状态
            // （进度/失败/完成/重排队）必须每帧覆盖上一次的同类文案，不能被 msg.is_none()
            // 挡住——否则失败后状态栏停在最后一条文案（进度或「已重新排队索引」），
            // 只有按键清空 msg 才显示失败信息。
            let stale_index_msg = msg
                .as_deref()
                .is_some_and(crate::archive::is_archive_status_msg);
            match crate::archive::poll_active(&mut state, &cfg) {
                Some(m) => {
                    if last_index_poll_msg.as_deref() != Some(m.as_str()) {
                        archive_poll_changed = true;
                        last_index_poll_msg = Some(m.clone());
                    }
                    if msg.is_none() || stale_index_msg {
                        msg = Some(m);
                    }
                }
                None => last_index_poll_msg = None,
            }
            crate::archive::preindex_entries(&state, &cfg);
        }
        // MSG-TTL：到期清空或上下文切换清理瞬时提示；清空后 msg_changed 成立，
        // 恰触发一次重绘并恢复 idle_skip（STATUSLINE-CONTRACT §5）。
        let status_context = (state.active, state.active_tab().focus);
        status_msg.tick(
            &mut msg,
            &mut state.messages,
            status_context,
            std::time::Instant::now(),
        );
        let msg_changed = msg != last_drawn_msg;
        // PENDING-KEYS：序列超时清空后也要重绘一次，移除已显示的 `g`/`3d` 前缀。
        let pending_changed = state.pending_keys != last_drawn_pending;
        // 归档视图 `..` 行盲文 spinner 需要 100ms 级动画帧；其它静态消息不驱动
        // 空闲重绘（SCROLL-FIX）。
        let archive_spinner_active = state.config.ui.animations
            && std::env::var_os("NO_COLOR").is_none()
            && matches!(
                state.active_tab().focused_location(),
                crate::tab::Location::Archive { host, .. }
                    if crate::archive::index_pending(host)
            );
        // FIX-1221：异步目录加载 / fs 刷新 / 属性预取更新列表后置 dirty，
        // 不得被 idle_skip 吞掉（否则新条目要等下一次按键/Tab 才显示）。
        let list_dirty = state.list_dirty;
        // FIX-REMOTE-UX-3：表单 Insert 原生光标需约 100ms 轮询按相位显隐以可靠闪烁。
        let form_cursor_active = matches!(
            &mode,
            InputMode::RemoteForm { form, .. } if form.form.has_insert_cursor()
        );
        let idle_skip = !prev_polled
            && !preview_dirty
            && !msg_changed
            && !pending_changed
            && !archive_poll_changed
            && !list_dirty
            && !form_cursor_active
            && !matches!(
                mode,
                InputMode::Search { .. } | InputMode::Command { .. } | InputMode::Confirm { .. }
            )
            && !archive_spinner_active
            && !state.has_pending_background_work();
        // FIX-REMOTE-UX-6：T1 退出（失败退回列表/成功进 VFS/取消/指纹口令）首帧强制全量重写。
        let remote_t1_active =
            matches!(&mode, InputMode::RemoteSelect(_)) && state.remote_connecting.is_some();
        let force_full_repaint = prev_remote_t1 && !remote_t1_active;
        prev_remote_t1 = remote_t1_active;
        if !idle_skip || force_full_repaint {
            draw_and_snapshot(
                &mut terminal,
                &mut state,
                &mode,
                msg.as_deref(),
                &mut cursor_style_bar,
                force_full_repaint,
            )?;
            last_drawn_msg = msg.clone();
            last_drawn_pending = state.pending_keys.clone();
            state.list_dirty = false;
        }
        // 列表区高度 = 终端高度 - 状态栏 1 行。
        let viewport_h = terminal.size()?.height.saturating_sub(1);
        // AUDIT-7：block=true opener 的挂起执行（open_selected 经
        // state.pending_external 转交；与 :! 同款 TUI 挂起/恢复语义）。
        if let Some(cmd) = state.pending_external.take() {
            // M118-15：在焦点栏当前目录执行（先取目录再 take，避免借用冲突）。
            let run_dir = state.active_tab().focus_base().to_path_buf();
            // M78-2：跨外部命令成对 suspend/resume，避免周期强制切英文干扰外部程序。
            crate::ime::suspend_ime();
            (terminal, msg) = suspend_execute(&cmd, &run_dir, state.config.ui.mouse_capture);
            crate::ime::resume_ime();
        }
        // M13-8：收割后台作业更新（撤销栈入栈 + 状态刷新 + 提示）。
        while let Ok(update) = job_rx.try_recv() {
            let id = update.job_id;
            let changed = state.apply_job_update(update);
            let cfg = state.config.clone();
            crate::hooks::fire_post(
                &cfg,
                crate::hooks::HookEvent::JobDone,
                &format!("{{\"id\":{id}}}"),
            );
            msg = Some(if changed {
                format!("后台作业 {id} 完成（可 u 撤销）")
            } else {
                format!("后台作业 {id} 完成")
            });
        }
        // M23-9：消费副本修改上传请求（读最新内容 → RemoteFs write）。
        while let Ok((remote, temp, rpath, baseline)) = upload_rx.try_recv() {
            if let Some(backend) = state.remote_sessions.get(&remote) {
                // DOCKER-6：编辑期间远端文件已变化 → 不静默覆盖。
                let current = backend.metadata(&rpath).ok().map(|m| (m.mtime, m.size));
                if upload_target_changed(baseline, current) {
                    msg = Some(format!(
                        "文件已被修改，未覆盖 {}（如需覆盖请重新打开编辑）",
                        rpath.display()
                    ));
                    continue;
                }
                let result = std::fs::read(&temp).and_then(|bytes| {
                    backend
                        .write(&rpath, &bytes)
                        .map_err(|e| std::io::Error::other(e.to_string()))
                });
                msg = Some(match result {
                    Ok(_) => format!("已同步上传 {}", rpath.display()),
                    Err(e) => format!("上传失败: {e}"),
                });
            }
        }
        // M98-2：外部 statusline（后台线程，1s 节流；失败回退上次结果）。
        let now_statusline = std::time::Instant::now();
        if let Some(cmd) = state.config.ui.statusline_cmd.clone()
            && last_statusline.is_none_or(|t| {
                now_statusline.duration_since(t) >= std::time::Duration::from_secs(1)
            })
        {
            last_statusline = Some(now_statusline);
            let tx = state.statusline_tx.clone();
            std::thread::spawn(move || {
                let text = std::process::Command::new("sh")
                    .arg("-c")
                    .arg(&cmd)
                    .output()
                    .ok()
                    .filter(|o| o.status.success())
                    .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
                    .unwrap_or_default();
                let _ = tx.send(text);
            });
        }
        while let Ok(text) = state.statusline_rx.try_recv() {
            state.statusline_text = Some(text);
        }
        // M21-F5：外部变更监听——先同步监听目标（导航/切 tab 后重挂或卸载），
        // 再抽干事件；创建/删除/重命名/修改触发刷新（光标跟随原条目）。
        sync_watcher(&mut state);
        let mut fs_dirty = false;
        if let Some(rx) = &state.watch_rx {
            while let Ok(ev) = rx.try_recv() {
                fs_dirty |= fs_event_relevant(&ev.kind);
            }
        }
        if fs_dirty {
            let now = std::time::Instant::now();
            if fs_refresh_due(last_fs_refresh, now) {
                last_fs_refresh = Some(now);
                // AUDIT-8：自动刷新失败不再静默（可读提示进状态栏）。
                if let Some(e) = refresh_on_fs_change(&mut state) {
                    msg = Some(e);
                }
                // M25-5/M79-1：外部变更 → git 状态缓存整体失效。
                crate::git::clear_git_cache(&mut state);
            }
        }
        // M25-5：收割 git 状态查询结果（回填缓存）+ 按需触发新查询。
        while let Ok((dir, res)) = git_rx.try_recv() {
            state.git_pending.remove(&dir);
            state.git_cache.insert(dir.clone(), res.ok());
            state.git_cache_at.insert(dir, std::time::Instant::now());
        }
        crate::git::sync_status_trigger(&mut state);
        // M93-1：收割 `:du` 后台扫描结果并打开视图。
        if let Ok(result) = state.du_rx.try_recv() {
            state.du_result = Some(result);
            mode = InputMode::DuView { cursor: 0 };
        }
        // DOCKER-ASYNC-1 / DOCKER-UI-10：收割 `:docker` 后台连接/列举结果。
        if let Some(result) = state
            .docker_load_rx
            .as_ref()
            .and_then(|rx| rx.try_recv().ok())
        {
            state.docker_load_rx = None;
            handle_docker_load_result(&mut state, result, &mut mode, &mut msg);
        }
        // DOCKER-VIEW-POLISH-2 / DOCKER-UPLOAD-UX-4：两阶段详情结果，仅最新代次可应用。
        while let Some(result) = state
            .docker_detail_rx
            .as_ref()
            .and_then(|rx| rx.try_recv().ok())
        {
            match result {
                Ok(crate::app::docker_ui::DockerDetailUpdate::Base { seq, name, detail })
                    if seq == state.docker_detail_gen =>
                {
                    // 详情随高亮更新：不要求与旧 detail.name 相同；光标已移走则丢弃过期代次。
                    if docker_ui::detail_matches_mode(&mode, &name) {
                        match &mut mode {
                            InputMode::DockerPreview {
                                detail: cur,
                                scroll,
                                ..
                            } => {
                                *cur = detail;
                                *scroll = 0;
                            }
                            InputMode::DockerSelect(cur_list) => {
                                // 以当前光标列表为准，不回写 spawn 时的旧快照。
                                let st = cur_list.clone();
                                mode = InputMode::DockerPreview {
                                    detail,
                                    scroll: 0,
                                    count: None,
                                    g_pending: false,
                                    state: st,
                                };
                            }
                            _ => {}
                        }
                    }
                    msg = None;
                }
                Ok(crate::app::docker_ui::DockerDetailUpdate::Runtime { seq, name, detail }) => {
                    if seq == state.docker_detail_gen {
                        state.docker_detail_rx = None;
                        if docker_ui::detail_matches_mode(&mode, &name)
                            && let InputMode::DockerPreview { detail: cur, .. } = &mut mode
                        {
                            *cur = detail;
                        }
                    }
                }
                Ok(_) => {}
                Err(e) => {
                    state.docker_detail_rx = None;
                    msg = Some(e);
                }
            }
        }
        // M92-1：收割后台目录加载结果（代次 + 路径双校验）。
        let dir_cfg = state.config.clone();
        state.drain_dir_loads(&dir_cfg);
        // SORT-PREFETCH：收割后台元数据补齐进度（状态栏提示；完成时
        // 自动应用挂起排序）。
        if let Some(progress) = state.drain_attrs_prefetch(&dir_cfg)
            && msg.is_none()
        {
            msg = Some(progress);
        }
        // M55-2：抽干实时递归扫描结果（每帧限量，避免大量条目阻塞绘制）。
        // UX-FIX-1218：:grep 后台完成后把「后台搜索中…」更新为最终结果计数。
        let mut grep_done_msg: Option<String> = None;
        if let Some(lf) = state.live_find.as_mut() {
            let was_scanning = lf.scanning;
            lf.drain(256);
            if was_scanning
                && !lf.scanning
                && lf.mode == crate::search::SearchKind::Grep
                && msg.as_deref().is_none_or(|m| m.contains("后台搜索中"))
            {
                grep_done_msg = Some(format!(
                    "grep: {} 个结果{}",
                    lf.all.len(),
                    if lf.truncated { "（已截断）" } else { "" }
                ));
            }
        }
        if let Some(m) = grep_done_msg {
            msg = Some(m);
        }
        // FIX-GREP-PERF-2：非活动标签的后台 grep 也持续收割，切走/tmux 失焦不中断。
        for (lf, _) in state.live_find_stashes.values_mut() {
            lf.drain(256);
        }
        // AUDIT-6：待决序列超时——poll 预算按截止时刻收缩；到期清空 seq
        // （下一次按键按全新序列解析，不被旧前缀吞掉）。
        let now = std::time::Instant::now();
        seq_deadline = seq_deadline_after(
            input.seq.len(),
            last_seq_len,
            seq_deadline,
            now,
            seq_timeout_ms,
        );
        last_seq_len = input.seq.len();
        let (mut poll_ms, expired) = seq_poll_plan(seq_deadline, now);
        if expired {
            // PENDING-KEYS：超时丢弃整个前缀——序列与数字计数都清，否则 `3d`
            // 超时后残留的 `3` 会继续显示并影响下一个动作。
            input.seq.clear();
            input.count = None;
            seq_deadline = None;
            last_seq_len = 0;
        }
        // PENDING-KEYS：把未完成前缀投影到状态栏（列表/预览/frecency/LiveFind
        // 统一）；触发、丢弃或上面的超时清空后自然归 None。
        state.pending_keys = pending_keys_label(&state, &input, &mode);
        // FIX-1221：本轮 drain/fs 刷新已置 list_dirty 时立即进入下一轮绘制，
        // 不等待 100ms poll 超时（seq 超时仍由下一轮按截止时刻收缩）。
        if state.list_dirty {
            poll_ms = 0;
        }
        // M36-7 + M103-1：传输队列消费——SFTP 走 worker 线程，UI 只消费完成事件。
        // 暂停/取消的队首先轮到队尾，避免阻塞后续条目。
        if state.transfer_queue.first().is_some_and(|e| {
            matches!(
                e.state,
                crate::state::TransferState::Paused | crate::state::TransferState::Cancelled
            ) && !e.in_flight
        }) {
            let head = state.transfer_queue.remove(0);
            state.transfer_queue.push(head);
        }
        if !state.transfer_queue.is_empty()
            && state
                .transfer_queue
                .first()
                .map(|e| {
                    e.direction == crate::app::jobs::TransferDirection::Upload
                        && e.state == crate::state::TransferState::Pending
                        && !e.in_flight
                })
                .unwrap_or(false)
        {
            let mut entry = state.transfer_queue.remove(0);
            if entry.state == crate::state::TransferState::Paused
                || entry.state == crate::state::TransferState::Cancelled
            {
                state.transfer_queue.push(entry.clone());
                state.transfer_queue.rotate_left(1);
            } else {
                entry.state = crate::state::TransferState::Running;
                let remote_name = entry.remote.clone();
                let tab_id = entry.tab_id;
                let src = entry.src.clone();
                let dest = entry.dest.clone();
                // SFTP 后端用共享 actor 句柄投递 worker；其它后端（测试 mock /
                // 非 SFTP 实现）保持原同步路径，行为不变。
                let handle = state
                    .remote_sessions
                    .get(&remote_name)
                    .and_then(|b| b.as_any())
                    .and_then(|a| a.downcast_ref::<crate::remote::sftp::SftpBackend>())
                    .map(crate::remote::sftp::SftpBackend::clone_handle);
                if let Some(backend) = handle {
                    entry.in_flight = true;
                    state.transfer_queue.push(entry);
                    let tx = state.transfer_tx.clone();
                    let retry_src = src.clone();
                    let retry_dest = dest.clone();
                    let spawned = std::thread::Builder::new()
                        .name("rvifm-xfer".to_owned())
                        .spawn(move || {
                            let result = upload_chunked(&backend, &src, &dest);
                            let _ = tx.send(crate::state::TransferDone {
                                src,
                                dest,
                                remote: remote_name,
                                direction: crate::app::jobs::TransferDirection::Upload,
                                result,
                            });
                        });
                    if spawned.is_err() {
                        if let Some(e) = state
                            .transfer_queue
                            .iter_mut()
                            .find(|e| e.in_flight && e.src == retry_src && e.dest == retry_dest)
                        {
                            e.in_flight = false;
                            e.state = crate::state::TransferState::Pending;
                        }
                        msg = Some("传输 worker 启动失败，条目已复位".to_owned());
                    }
                } else {
                    let uploaded = state
                        .remote_sessions
                        .get(&remote_name)
                        .map(|backend| upload_chunked(backend.as_ref(), &src, &dest));
                    match uploaded {
                        Some(Ok(())) => {
                            entry.state = crate::state::TransferState::Done;
                            state.undo_stack.push(crate::state::UndoableOp::Remote {
                                tab_id,
                                remote: remote_name,
                                kind: crate::state::RemoteUndo::Create {
                                    path: dest,
                                    is_dir: false,
                                },
                            });
                        }
                        Some(Err((_, e))) => {
                            entry.state = crate::state::TransferState::Failed;
                            entry.error = Some(e.clone());
                            msg = Some(format!("queue: {} 失败: {e}", entry.src.display()));
                        }
                        None => {
                            entry.state = crate::state::TransferState::Failed;
                            entry.error = Some("远端会话不存在".to_owned());
                        }
                    }
                    refresh_tab_panes(&mut state, tab_id);
                    if entry.state != crate::state::TransferState::Done {
                        state.transfer_queue.push(entry);
                    }
                }
            }
        }
        // M91-4/M103-1：下载队列——SFTP 同样后台化。
        if state
            .transfer_queue
            .first()
            .map(|e| {
                e.direction == crate::app::jobs::TransferDirection::Download
                    && e.state == crate::state::TransferState::Pending
                    && !e.in_flight
            })
            .unwrap_or(false)
        {
            let mut entry = state.transfer_queue.remove(0);
            entry.state = crate::state::TransferState::Running;
            let remote_name = entry.remote.clone();
            let tab_id = entry.tab_id;
            let src = entry.src.clone();
            let dest = entry.dest.clone();
            let handle = state
                .remote_sessions
                .get(&remote_name)
                .and_then(|b| b.as_any())
                .and_then(|a| a.downcast_ref::<crate::remote::sftp::SftpBackend>())
                .map(crate::remote::sftp::SftpBackend::clone_handle);
            if let Some(backend) = handle {
                entry.in_flight = true;
                state.transfer_queue.push(entry);
                let tx = state.transfer_tx.clone();
                let retry_src = src.clone();
                let retry_dest = dest.clone();
                let spawned = std::thread::Builder::new()
                    .name("rvifm-xfer".to_owned())
                    .spawn(move || {
                        let result = crate::app::exec::download_chunked(&backend, &src, &dest);
                        let _ = tx.send(crate::state::TransferDone {
                            src,
                            dest,
                            remote: remote_name,
                            direction: crate::app::jobs::TransferDirection::Download,
                            result,
                        });
                    });
                if spawned.is_err() {
                    if let Some(e) = state
                        .transfer_queue
                        .iter_mut()
                        .find(|e| e.in_flight && e.src == retry_src && e.dest == retry_dest)
                    {
                        e.in_flight = false;
                        e.state = crate::state::TransferState::Pending;
                    }
                    msg = Some("传输 worker 启动失败，条目已复位".to_owned());
                }
            } else {
                let downloaded = state.remote_sessions.get(&remote_name).map(|backend| {
                    crate::app::exec::download_chunked(backend.as_ref(), &src, &dest)
                });
                match downloaded {
                    Some(Ok(())) => {
                        entry.state = crate::state::TransferState::Done;
                        state.undo_stack.push(crate::state::UndoableOp::Create {
                            tab_id,
                            path: dest,
                            recursive: false,
                        });
                    }
                    Some(Err((offset, e))) => {
                        entry.state = crate::state::TransferState::Failed;
                        entry.transferred = offset;
                        entry.error = Some(e);
                    }
                    None => {
                        entry.state = crate::state::TransferState::Failed;
                        entry.error = Some("远端会话不存在".to_owned());
                    }
                }
                refresh_tab_panes(&mut state, tab_id);
                if entry.state != crate::state::TransferState::Done {
                    state.transfer_queue.push(entry);
                }
            }
        }
        // M103-1/2：收割 worker 结果并按 .part.meta 更新字节进度（UI 不阻塞）。
        let mut xfer_undos: Vec<(usize, crate::state::UndoableOp)> = Vec::new();
        let mut retry_idxs: Vec<usize> = Vec::new();
        while let Ok(done) = state.transfer_rx.try_recv() {
            let found = state.transfer_queue.iter().position(|e| {
                e.in_flight && e.src == done.src && e.dest == done.dest && e.remote == done.remote
            });
            let Some(idx) = found else { continue };
            let cancelled = matches!(
                state.transfer_queue[idx].state,
                crate::state::TransferState::Cancelled | crate::state::TransferState::Paused
            );
            let entry = &mut state.transfer_queue[idx];
            entry.in_flight = false;
            if cancelled {
                continue; // 暂停/取消后丢弃 worker 结果，UI 状态保持用户选择。
            }
            match done.result {
                Ok(()) => {
                    entry.state = crate::state::TransferState::Done;
                    entry.error = None;
                    let op = if done.direction == crate::app::jobs::TransferDirection::Upload {
                        crate::state::UndoableOp::Remote {
                            tab_id: entry.tab_id,
                            remote: done.remote,
                            kind: crate::state::RemoteUndo::Create {
                                path: done.dest,
                                is_dir: false,
                            },
                        }
                    } else {
                        crate::state::UndoableOp::Create {
                            tab_id: entry.tab_id,
                            path: done.dest,
                            recursive: false,
                        }
                    };
                    xfer_undos.push((entry.tab_id, op));
                }
                Err((offset, err)) => {
                    entry.transferred = offset;
                    entry.error = Some(err.clone());
                    if entry.retries < 3 {
                        // M103-2：失败重试（计数 + 队尾轮转退避），三次后固定 Failed。
                        entry.retries += 1;
                        entry.state = crate::state::TransferState::Pending;
                        retry_idxs.push(idx);
                    } else {
                        entry.state = crate::state::TransferState::Failed;
                        msg = Some(format!("queue: {} 失败: {err}", entry.src.display()));
                    }
                }
            }
        }
        for idx in retry_idxs.into_iter().rev() {
            let entry = state.transfer_queue.remove(idx);
            state.transfer_queue.push(entry);
        }
        for (tab_id, op) in xfer_undos {
            state.undo_stack.push(op);
            refresh_tab_panes(&mut state, tab_id);
        }
        for entry in state.transfer_queue.iter_mut().filter(|e| e.in_flight) {
            let upload = entry.direction == crate::app::jobs::TransferDirection::Upload;
            entry.transferred =
                crate::app::exec::queue_part_offset(&entry.remote, &entry.dest, upload);
        }
        // M13-8：事件轮询（100ms）——后台作业完成即时感知，UI 不空转阻塞；
        // 有待决序列时预算收缩到超时余量（AUDIT-6）。
        // PERF-OBS-5：单独计时——若按住 j 时该 span 出现 100ms，说明事件
        // 队列短暂空档导致 poll 阻塞，而非渲染慢。
        // FIX-GREP-PERF-2：记录本轮事件前的活动标签，用于检测切标签并暂存/恢复搜索视图。
        let active_before = state.active;
        let _poll_span = crate::perf_log::Span::new("poll_wait");
        let mut polled = event::poll(std::time::Duration::from_millis(poll_ms))?;
        drop(_poll_span);
        let key_ev = if let Some(ev) = deferred_ev.take() {
            polled = true;
            Some(ev)
        } else if polled {
            event::read().ok()
        } else {
            None
        };
        // FIX-1222：同一输入批内紧邻的同向滚轮事件合并为一个步长，
        // 保证"每格精确一行"（见 coalesce_scroll_events）。
        let key_ev = key_ev.map(|ev| {
            let (first, deferred) = coalesce_scroll_events(ev, || {
                if event::poll(std::time::Duration::ZERO).unwrap_or(false) {
                    event::read().ok()
                } else {
                    None
                }
            });
            deferred_ev = deferred;
            first
        });
        prev_polled = polled;
        // REMOTE-UX-8：轮询后台连接 + 强制动画重绘（否则 idle_skip 使 braille spinner 静止）。
        if state.remote_connecting.is_some() {
            force_redraw = true;
            if let Some(next_mode) = poll_remote_connecting(&mut state, &mut msg, &mode) {
                mode = next_mode;
            }
        }
        // 启动后空闲时延迟探测图片协议（避免阻塞启动）；首次图片渲染前
        // 仍有 lazy probe 兜底（见 ImageEngine::encode_for_area）。
        if !polled && state.image_engine.needs_probe() {
            state.image_engine.probe_if_pending();
        }
        if matches!(key_ev, Some(Event::Resize(_, _))) {
            // FIX-21：终端字号/显示缩放后刷新物理 cell 尺度；变化时失效
            // 图片/PDF 协议缓存并重编码，保证小图不放大/大图适配口径。
            if state.image_engine.refresh_cell_size() {
                state.invalidate_image_protocol_caches();
            }
            force_redraw = true;
        }
        // M51-1：焦点事件优先——失焦暂停全局 IME 强制，回焦恢复。
        if matches!(key_ev, Some(Event::FocusLost)) {
            crate::ime::note_focus_lost();
            crate::ime::suspend_ime();
        }
        if matches!(key_ev, Some(Event::FocusGained)) {
            crate::ime::note_focus_gained();
            crate::ime::resume_ime();
            // PDF-LIMIT / FLICKER-1：焦点返回强制全量重绘（原地重写，不物理清屏）——
            // 下一段绘制完整恢复值面（含 PDF 视觉页；tmux 未转发时另有周期兜底）。
            force_redraw = true;
        }
        // M78-2：按键或鼠标都视为用户已回到 rvifm（鼠标返回不再留下 suspend 残留）。
        if matches!(key_ev, Some(Event::Key(_)) | Some(Event::Mouse(_))) {
            crate::ime::note_user_input();
            crate::ime::resume_ime();
        }
        // M47-6：切回终端窗口且不在可编辑模式时切英文；多数终端不发送此事件，
        // 故 Normal 模式 Esc 也触发（见下方 Normal 分支）。
        if matches!(key_ev, Some(Event::FocusGained))
            && !ime_periodic_editable(&mode, state.config.ui.command_mode_force_ascii)
            // FOCUS-IME-1：复用器内的 FocusGained 可能只是 pane 切换，外层窗口
            // 仍失焦；此时直接强制切英文会打断别的窗口的中文输入。交给周期
            // 探测（mux 下需 X11 佐证）判定，原生终端保持原行为。
            && !crate::focus::in_tmux()
            && !crate::focus::in_screen()
        {
            ime_worker.force_english();
            next_ime_force =
                std::time::Instant::now() + std::time::Duration::from_millis(IME_PERIODIC_MS);
        }
        // M48-9：周期兜底——Normal 模式每 1s 重探测一次输入法状态；force_english
        // 只在非英文时发切换命令且不影响 FIX-9 保存的恢复状态。
        // IME-FOCUS-2：周期探测受 `[ime] probe` 约束——`off` 不发，`focused`
        // 在确认失焦时不发；焦点未知仍发，由 worker 在需要切换时做 X11 比对。
        if ime_periodic_due(
            std::time::Instant::now(),
            next_ime_force,
            ime_periodic_editable(&mode, state.config.ui.command_mode_force_ascii),
        ) {
            if ime_probe_should_send(state.config.ime.probe, crate::ime::focus_event_snapshot()) {
                ime_worker.probe_english();
            }
            next_ime_force =
                std::time::Instant::now() + std::time::Duration::from_millis(IME_PERIODIC_MS);
        }
        if let Some(Event::Key(key)) = key_ev {
            // SCROLL-PERF：按键处理总耗时 span（disabled 时 None，零开销）。
            let _key_span = crate::perf_log::Span::new("key");
            // M43-1：tutor 标记键前置拦截（透明放行——练习键不拦，标记在
            // 任意模式生效：命令输入/覆盖层激活时也可 Ctrl+Y/N 标记）。
            match tutor_hotkey(&mut state, &key) {
                TutorHotkey::None => {}
                TutorHotkey::Marked => {
                    // 作答即时落盘（幂等合并——中途退出/应用退出均不丢进度）。
                    if let Some(session) = &state.tutor
                        && !session.marks.is_empty()
                    {
                        let progress = crate::tutor::merge_session(
                            crate::tutor::load_progress(),
                            &session.module.id,
                            &session.marks,
                        );
                        // M45-8d：缓存同步刷新（列表左侧进度即时更新）。
                        state.tutor_progress = progress.clone();
                        if let Err(e) = crate::tutor::save_progress_to(
                            &crate::tutor::tutor_progress_path(),
                            &progress,
                        ) {
                            msg = Some(format!("tutor 进度保存失败: {e}"));
                        }
                    }
                    continue;
                }
                TutorHotkey::Exit => {
                    state.tutor = None; // 作答已即时落盘，退出仅关闭面板。
                    continue;
                }
                TutorHotkey::ExitToList => {
                    // M48-10：作答已落盘，回到导师列表重新选模块。
                    state.tutor_progress = crate::tutor::load_progress();
                    mode = InputMode::TutorList {
                        cursor: 0,
                        search: None,
                    };
                    continue;
                }
            }
            match &mut mode {
                InputMode::DupView { cursor } => {
                    if key.kind == KeyEventKind::Press {
                        match key.code {
                            KeyCode::Esc | KeyCode::Char('q') => mode = InputMode::Normal,
                            KeyCode::Char('j') | KeyCode::Down => {
                                let len = state
                                    .dup_result
                                    .as_ref()
                                    .map(|r| r.entries.len())
                                    .unwrap_or(0);
                                if len > 0 {
                                    *cursor = (*cursor + 1).min(len - 1);
                                }
                            }
                            KeyCode::Char('k') | KeyCode::Up => *cursor = cursor.saturating_sub(1),
                            _ => {}
                        }
                    }
                    continue;
                }
                InputMode::DuView { cursor } => {
                    if key.kind == KeyEventKind::Press {
                        match key.code {
                            KeyCode::Esc | KeyCode::Char('q') => mode = InputMode::Normal,
                            KeyCode::Char('j') | KeyCode::Down => {
                                let len = state
                                    .du_result
                                    .as_ref()
                                    .map(|r| r.entries.len())
                                    .unwrap_or(0);
                                if len > 0 {
                                    *cursor = (*cursor + 1).min(len - 1);
                                }
                            }
                            KeyCode::Char('k') | KeyCode::Up => *cursor = cursor.saturating_sub(1),
                            KeyCode::Char('d') => {
                                if let Some(result) = &state.du_result
                                    && let Some((name, _)) = result.entries.get(*cursor)
                                {
                                    let _ = name;
                                    msg = Some("DuView: 选中项删除需在目录列表中执行".to_owned());
                                }
                            }
                            _ => {}
                        }
                    }
                    continue;
                }
                InputMode::Command {
                    input,
                    hist_pos,
                    draft,
                    comp,
                    ranked,
                    cmd_mark_pending,
                } => {
                    // M24-6：↑/↓ 浏览会话命令历史（内存 Vec，无持久化）；
                    // M24-7：Tab 补全焦点 pane 条目名（前缀循环，>10 候选
                    // 显示计数）；其余按键走原有单键处理。
                    // M87：`:` 直达命令补全（SEARCH 默认，Esc 进 Normal，
                    // Normal Esc 退出）；↑↓/Ctrl+j/k 导航；Tab 不再是导航键；
                    // Enter 填充选中项、Ctrl+Enter 直接执行；`!` 切外部命令源。
                    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
                    let normal = comp.as_ref().is_some_and(|c| c.normal);
                    let move_sel = |c: &mut Option<CmdComp>, delta: isize| {
                        if let Some(c) = c.as_mut()
                            && !c.candidates.is_empty()
                        {
                            let n = c.candidates.len() as isize;
                            c.index = (((c.index as isize + delta) % n) + n) as usize % n as usize;
                            c.offset = c.offset.min(c.index);
                        }
                    };
                    // M120-3：多选集合（t 标记优先，其次 v 可视段，最后光标项）。
                    let selection = |c: &CmdComp| -> Vec<usize> {
                        let mut idx: Vec<usize> = if !c.tags.is_empty() {
                            c.tags.iter().copied().collect()
                        } else if let Some(a) = c.visual {
                            (a.min(c.index)..=a.max(c.index)).collect()
                        } else {
                            vec![c.index]
                        };
                        idx.sort_unstable();
                        idx.dedup();
                        idx
                    };
                    let mut confirm_external: Option<Vec<String>> = None;
                    // CMD-EXT-2/3：S4 参数面板优先处理（不触碰 S1/S2/S3 判定）。
                    let s4_handled = if key.kind == KeyEventKind::Press {
                        if let Some(arg) = comp.as_mut().and_then(|c| c.arg.as_mut()) {
                            // CMD-ARG-SEARCH-1：S4 Search 子态（Vim `/` 语义）。
                            if arg.filter.is_some() {
                                match key.code {
                                    KeyCode::Char('c') if ctrl => {
                                        input.clear();
                                        *comp = None;
                                        Some(CmdInput::Cancel)
                                    }
                                    // FIX-S4-ARG-FILL-1：搜索态 Enter 直接确认并回填选中参数。
                                    KeyCode::Enter => {
                                        if let Some(value) = s4_enter_decision(arg.selected()) {
                                            input.push_str(&value);
                                        }
                                        if let Some(c) = comp.as_mut() {
                                            c.arg = None;
                                        }
                                        rebuild_comp_after_arg_fill(&state, input, comp);
                                        Some(CmdInput::Continue)
                                    }
                                    KeyCode::Esc => {
                                        arg.filter = None;
                                        arg.index = 0;
                                        Some(CmdInput::Continue)
                                    }
                                    KeyCode::Backspace => {
                                        if let Some(q) = arg.filter.as_mut() {
                                            q.pop();
                                        }
                                        arg.index = 0;
                                        Some(CmdInput::Continue)
                                    }
                                    KeyCode::Up | KeyCode::Char('k') => {
                                        arg.navigate(false);
                                        Some(CmdInput::Continue)
                                    }
                                    KeyCode::Down | KeyCode::Char('j') => {
                                        arg.navigate(true);
                                        Some(CmdInput::Continue)
                                    }
                                    KeyCode::Char(c) if !ctrl && !c.is_control() => {
                                        if let Some(q) = arg.filter.as_mut() {
                                            q.push(c);
                                        }
                                        arg.index = 0;
                                        Some(CmdInput::Continue)
                                    }
                                    _ => Some(CmdInput::Continue),
                                }
                            } else {
                                match key.code {
                                    KeyCode::Char('/') => {
                                        arg.filter = Some(String::new());
                                        arg.index = 0;
                                        Some(CmdInput::Continue)
                                    }
                                    KeyCode::Up | KeyCode::Char('k') => {
                                        arg.navigate(false);
                                        Some(CmdInput::Continue)
                                    }
                                    KeyCode::Down | KeyCode::Char('j') => {
                                        arg.navigate(true);
                                        Some(CmdInput::Continue)
                                    }
                                    // CMD-ENTER-TAB-1 / FIX-S4-ARG-FILL-1：填充选中参数并按
                                    // 完整输入行重建补全态，确保状态栏命令输入区同步。
                                    KeyCode::Enter | KeyCode::Tab => {
                                        if let Some(value) = s4_enter_decision(arg.selected()) {
                                            input.push_str(&value);
                                        }
                                        if let Some(c) = comp.as_mut() {
                                            c.arg = None;
                                        }
                                        rebuild_comp_after_arg_fill(&state, input, comp);
                                        Some(CmdInput::Continue)
                                    }
                                    KeyCode::Esc => {
                                        if let Some(c) = comp.as_mut() {
                                            c.arg = None;
                                            c.normal = true;
                                        }
                                        Some(CmdInput::Continue)
                                    }
                                    KeyCode::Char('c') if ctrl => {
                                        input.clear();
                                        *comp = None;
                                        Some(CmdInput::Cancel)
                                    }
                                    _ => Some(CmdInput::Continue),
                                }
                            } // CMD-ARG-SEARCH-1: S4 Normal 分支结束
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    let handled = if s4_handled.is_some() {
                        s4_handled
                    } else if key.kind == KeyEventKind::Press {
                        match key.code {
                            // M112-2/M118-14：↑/↓ 两种模式都导航；Tab/Shift+Tab
                            // 恢复导航（此前被吞）；j/k 仅在 Normal 态或 Ctrl 修饰
                            // 时导航，SEARCH 态保留输入能力。
                            KeyCode::Up
                                if comp.as_ref().is_some_and(|c| !c.candidates.is_empty()) =>
                            {
                                move_sel(comp, -1);
                                Some(CmdInput::Continue)
                            }
                            KeyCode::Down
                                if comp.as_ref().is_some_and(|c| !c.candidates.is_empty()) =>
                            {
                                move_sel(comp, 1);
                                Some(CmdInput::Continue)
                            }
                            KeyCode::Char('k')
                                if (normal || ctrl)
                                    && comp.as_ref().is_some_and(|c| !c.candidates.is_empty()) =>
                            {
                                if ctrl {
                                    move_sel(comp, -1);
                                } else if let Some(c) = comp.as_mut() {
                                    c.navigate(false);
                                }
                                Some(CmdInput::Continue)
                            }
                            KeyCode::Char('j')
                                if (normal || ctrl)
                                    && comp.as_ref().is_some_and(|c| !c.candidates.is_empty()) =>
                            {
                                if ctrl {
                                    move_sel(comp, 1);
                                } else if let Some(c) = comp.as_mut() {
                                    c.navigate(true);
                                }
                                Some(CmdInput::Continue)
                            }
                            // CMD-ENTER-TAB-1：Tab 专用于参数补全（取消 S1/S2 Tab 导航）。
                            KeyCode::Tab if !ctrl => {
                                if let Some((command, external)) = tab_arg_decision(input)
                                    && let arg_state = build_arg_state(&command, external)
                                    && !arg_state.args.is_empty()
                                {
                                    if comp.is_none() {
                                        *comp = Some(crate::app::exec::build_command_list_comp(
                                            &state, input,
                                        ));
                                    }
                                    if let Some(c) = comp.as_mut() {
                                        c.arg = Some(arg_state);
                                    }
                                } else {
                                    msg = Some("无参数信息".to_owned());
                                }
                                Some(CmdInput::Continue)
                            }
                            // M112-2：Normal 态 v 切换可视选择锚点（与文件列表一致）。
                            KeyCode::Char('v') if normal => {
                                if let Some(c) = comp.as_mut() {
                                    c.visual = if c.visual.is_some() {
                                        None
                                    } else {
                                        Some(c.index)
                                    };
                                }
                                Some(CmdInput::Continue)
                            }
                            // M123：J/K 连续多选当前及下一条/上一条。
                            KeyCode::Char('J') if normal => {
                                if let Some(c) = comp.as_mut() {
                                    let next =
                                        (c.index + 1).min(c.candidates.len().saturating_sub(1));
                                    c.tags.insert(c.index);
                                    c.tags.insert(next);
                                    c.index = next;
                                }
                                Some(CmdInput::Continue)
                            }
                            KeyCode::Char('K') if normal => {
                                if let Some(c) = comp.as_mut() {
                                    let prev = c.index.saturating_sub(1);
                                    c.tags.insert(c.index);
                                    c.tags.insert(prev);
                                    c.index = prev;
                                }
                                Some(CmdInput::Continue)
                            }
                            // M120-3：t 多选候选（背景与焦点目录列表一致）。
                            // CONTRACT-4：有 visual 选区时整段翻转（对齐 M89-1 文件列表语义）。
                            KeyCode::Char('t') if normal => {
                                if let Some(c) = comp.as_mut() {
                                    c.toggle_tags();
                                }
                                Some(CmdInput::Continue)
                            }
                            // U10 / CONTRACT-4：g 两键序列（与 LiveFind/Frecency 同源）。
                            // 第一键挂起 g_pending 并把 count 存进去；第二键消费 count
                            // 跳第 N 项（index = N-1）。无 count 时 N=1 → 跳首项。
                            KeyCode::Char('g') if normal => {
                                if let Some(c) = comp.as_mut() {
                                    let stored = c.count.max(1);
                                    c.count = 0;
                                    if c.g_pending.is_some() {
                                        // 第二键：消费挂起的 count，跳第 N 项。
                                        let n = c.candidates.len();
                                        let target = c.g_pending.take().unwrap_or(stored).max(1);
                                        c.index = (target - 1).min(n.saturating_sub(1));
                                        c.offset = c.offset.min(c.index);
                                    } else {
                                        // 第一键：挂起，count 存 g_pending。
                                        c.g_pending = Some(stored);
                                    }
                                }
                                Some(CmdInput::Continue)
                            }
                            // U10 / CONTRACT-4：G 直接消费 count（无两键序列），同时清 g_pending。
                            // 有 count 跳第 N 项（index = N-1），无 count 跳末项。
                            KeyCode::Char('G') if normal => {
                                if let Some(c) = comp.as_mut() {
                                    let n = c.candidates.len();
                                    c.g_pending = None;
                                    if c.count > 0 {
                                        c.index = (c.count - 1).min(n.saturating_sub(1));
                                        c.count = 0;
                                    } else {
                                        c.index = n.saturating_sub(1);
                                    }
                                    c.offset = c.offset.min(c.index);
                                }
                                Some(CmdInput::Continue)
                            }
                            // CONTRACT-4：S2 Normal 态数字键累计 count，供 j/k/gg/G 导航使用。
                            // 0 单独按下不清 count（纯计数语义，避免与候选歧义）。
                            KeyCode::Char(c @ '1'..='9') if normal => {
                                if let Some(cmp) = comp.as_mut() {
                                    cmp.accumulate_digit(c);
                                }
                                Some(CmdInput::Continue)
                            }
                            // M120-3/M120-12：仅外部命令历史——多选 d 删全部，
                            // dd 删光标单条；内部命令一律拒绝。
                            KeyCode::Char('d')
                                if normal && comp.as_ref().is_some_and(|c| c.external) =>
                            {
                                let sel = comp.as_ref().map(selection).unwrap_or_default();
                                let has_selection = comp
                                    .as_ref()
                                    .is_some_and(|c| c.visual.is_some() || !c.tags.is_empty());
                                let dd = comp.as_ref().is_some_and(|c| c.d_pending);
                                if has_selection || dd {
                                    let idx = if has_selection {
                                        sel
                                    } else {
                                        vec![comp.as_ref().map(|c| c.index).unwrap_or(0)]
                                    };
                                    let targets: Vec<String> = comp
                                        .as_ref()
                                        .map(|c| {
                                            idx.into_iter()
                                                .filter_map(|i| c.candidates.get(i).cloned())
                                                .collect()
                                        })
                                        .unwrap_or_default();
                                    if let Some(c) = comp.as_mut() {
                                        c.d_pending = false;
                                    }
                                    if !targets.is_empty() {
                                        msg = None;
                                        confirm_external = Some(targets);
                                    }
                                } else if let Some(c) = comp.as_mut() {
                                    c.d_pending = true;
                                    msg = Some(if has_selection {
                                        "按 d 删除选中的外部命令记录".to_owned()
                                    } else {
                                        "再按 d 删除当前外部命令记录".to_owned()
                                    });
                                }
                                Some(CmdInput::Continue)
                            }
                            KeyCode::Char('d') if normal => {
                                // 内部命令：不与目录删除共享实现，明确拒绝。
                                if let Some(c) = comp.as_mut() {
                                    c.d_pending = false;
                                }
                                msg = Some("内部命令不允许删除".to_owned());
                                Some(CmdInput::Continue)
                            }
                            KeyCode::Char('y') if normal => {
                                // M120-3：yy 复制命令内容（多选则逐行）到系统剪贴板。
                                let copy = comp.as_ref().is_some_and(|c| c.y_pending);
                                if copy {
                                    let text = comp
                                        .as_ref()
                                        .map(|c| {
                                            if c.visual.is_some() {
                                                selection(c)
                                                    .into_iter()
                                                    .filter_map(|i| c.candidates.get(i).cloned())
                                                    .collect::<Vec<_>>()
                                                    .join("\n")
                                            } else {
                                                c.candidates
                                                    .get(c.index)
                                                    .cloned()
                                                    .unwrap_or_default()
                                            }
                                        })
                                        .unwrap_or_default();
                                    if crate::app::exec::copy_to_clipboard(&text) {
                                        msg = Some(format!(
                                            "已复制 {} 条命令到剪贴板",
                                            text.lines().count()
                                        ));
                                    } else {
                                        msg = Some("复制失败：剪贴板不可用".to_owned());
                                    }
                                    if let Some(c) = comp.as_mut() {
                                        c.y_pending = false;
                                    }
                                } else if let Some(c) = comp.as_mut() {
                                    c.y_pending = true;
                                    c.d_pending = false;
                                }
                                Some(CmdInput::Continue)
                            }
                            KeyCode::Char('u')
                                if normal && comp.as_ref().is_some_and(|c| c.external) =>
                            {
                                if let Some(cmd) = state.last_removed_external.take() {
                                    state.history_commands.push(cmd);
                                    *comp = Some(crate::app::exec::build_command_list_comp(
                                        &state, input,
                                    ));
                                    if let Some(c) = comp.as_mut() {
                                        c.normal = true;
                                    }
                                    msg = Some("已恢复外部命令记录".to_owned());
                                }
                                Some(CmdInput::Continue)
                            }
                            // M123：Ctrl-C 在任意补全态直接取消（不保留 filter）。
                            KeyCode::Char('c') if ctrl => {
                                input.clear();
                                *comp = None;
                                Some(CmdInput::Cancel)
                            }
                            KeyCode::Esc if comp.is_some() => {
                                // M123：Esc 两级退出——S1→S2→S0（与输入是否为空无关）；
                                // S3 Visual 下先退出 Visual 回 S2。
                                let was_normal = comp.as_ref().is_some_and(|c| c.normal);
                                let visual = comp
                                    .as_ref()
                                    .is_some_and(|c| c.visual.is_some() || !c.tags.is_empty());
                                if was_normal && visual {
                                    if let Some(c) = comp.as_mut() {
                                        c.visual = None;
                                        c.tags.clear();
                                        c.d_pending = false;
                                        c.y_pending = false;
                                    }
                                } else if was_normal {
                                    *comp = None;
                                } else if let Some(c) = comp.as_mut() {
                                    c.d_pending = false;
                                    c.y_pending = false;
                                    c.normal = true;
                                }
                                Some(CmdInput::Continue)
                            }
                            KeyCode::Char('/') if normal => {
                                if let Some(c) = comp.as_mut() {
                                    c.normal = false;
                                    c.d_pending = false;
                                    c.y_pending = false;
                                }
                                Some(CmdInput::Continue)
                            }
                            KeyCode::Enter
                                if comp.as_ref().is_some_and(|c| !c.candidates.is_empty()) =>
                            {
                                let (selected, external) = comp
                                    .as_ref()
                                    .map(|c| {
                                        (
                                            c.candidates.get(c.index).cloned().unwrap_or_default(),
                                            c.external,
                                        )
                                    })
                                    .unwrap_or_default();
                                let (filled, enter_s4, submit) =
                                    command_enter_decision(&selected, external, ctrl);
                                // 带参数的内部命令行直接执行输入行原文：候选只按首词过滤，
                                // 此时填充候选会把已输入的参数整段丢掉（S4 填充参数后
                                // 再按 Enter 同理）。外部命令按 M118-15 的完整前缀匹配，
                                // 保留「Enter 选中历史行」。
                                let typed_args = !external && command_line_has_args(input);
                                if !typed_args {
                                    *input = filled;
                                }
                                if submit || typed_args {
                                    Some(CmdInput::Submit)
                                } else if enter_s4 {
                                    // CMD-EXT-2/3：有参数信息 → 进入 S4（补空格已就位）。
                                    if let Some(c) = comp.as_mut() {
                                        c.arg = Some(build_arg_state(&selected, external));
                                    }
                                    Some(CmdInput::Continue)
                                } else {
                                    // 填充后可继续编辑，下一次 Enter 才执行。
                                    *comp = None;
                                    Some(CmdInput::Continue)
                                }
                            }
                            KeyCode::Char('\'') if !*cmd_mark_pending => {
                                *cmd_mark_pending = true;
                                input.push('\'');
                                Some(CmdInput::Continue)
                            }
                            KeyCode::Char(c) if *cmd_mark_pending => {
                                *cmd_mark_pending = false;
                                input.pop();
                                match crate::frecency::cmd_bookmark(&c.to_string()) {
                                    Some(cmd) => {
                                        *input = cmd;
                                        *hist_pos = None;
                                    }
                                    None => msg = Some(format!("无命令书签 {c}")),
                                }
                                Some(CmdInput::Continue)
                            }
                            KeyCode::Up => {
                                hist_prev(ranked, hist_pos, input, draft);
                                Some(CmdInput::Continue)
                            }
                            KeyCode::Down => {
                                hist_next(ranked, hist_pos, input, draft);
                                Some(CmdInput::Continue)
                            }
                            KeyCode::Char(_) | KeyCode::Backspace => {
                                let result = command_input(input, key);
                                if comp.is_some() && result != CmdInput::Cancel {
                                    *comp = Some(crate::app::exec::build_command_list_comp(
                                        &state, input,
                                    ));
                                }
                                Some(result)
                            }
                            _ => None,
                        }
                    } else {
                        None
                    };
                    let action = handled.unwrap_or_else(|| command_input(input, key));
                    if let Some(targets) = confirm_external.take() {
                        let prev_normal = comp.as_ref().is_some_and(|c| c.normal);
                        mode = InputMode::ConfirmExternalDelete {
                            cursor: 0,
                            scroll: 0,
                            targets,
                            input_snapshot: input.clone(),
                            was_normal: prev_normal,
                        };
                        continue;
                    }
                    match action {
                        CmdInput::Continue => {}
                        CmdInput::Cancel => mode = InputMode::Normal,
                        CmdInput::Submit => {
                            let line = std::mem::take(input);
                            mode = InputMode::Normal;
                            let result = exec_command_impl(&mut state, line.trim());
                            // M24-6：仅记录成功执行的命令（失败不记；空命令不记）。
                            // M30-1：命令文本入 frecency cmd topic（成功才记录；
                            // IGNORE_PATTERNS 命中静默跳过；写失败静默降级）。
                            if result.is_ok() {
                                let patterns = state.config.frecency.ignore_patterns.clone();
                                state.record_cmd_history(&line);
                                crate::frecency::record_command_line_now(&line, &patterns);
                                // FIX-CMD-SCORES-CACHE-1：命令成功后刷新只读分数快照。
                                state.refresh_cmd_scores();
                            }
                            if result.is_ok() {
                                let cfg = state.config.clone();
                                crate::hooks::fire_post(
                                    &cfg,
                                    crate::hooks::HookEvent::CmdOk,
                                    "{\"ok\":true}",
                                );
                            }
                            match result {
                                Ok(ExecOutcome::Quit) => {
                                    crate::hooks::flush_records();
                                    flush_session_visits(&state);
                                    crate::session::save_session(&state);
                                    cleanup_temp_opens(&mut state);
                                    // M27-3：退出清理 PDF 视觉预览临时 PNG。
                                    crate::pdf::cleanup_visual_temps();
                                    return Ok(());
                                }
                                Ok(ExecOutcome::EnterDupView) => {
                                    mode = InputMode::DupView { cursor: 0 };
                                }
                                Ok(ExecOutcome::EnterHelp) => {
                                    mode = InputMode::HelpView {
                                        scroll: 0,
                                        search: None,
                                        current: None,
                                        g_pending: false,
                                    };
                                }
                                Ok(ExecOutcome::EnterMessages) => {
                                    mode = crate::app::message_log::messages_view_mode();
                                }
                                Ok(ExecOutcome::Done { msg: m }) => msg = m,
                                Ok(ExecOutcome::ConfirmTagDelete) => {
                                    mode = InputMode::ConfirmTagDelete {
                                        cursor: 0,
                                        scroll: 0,
                                    };
                                }
                                Ok(ExecOutcome::Escalate { op }) => {
                                    // M12-3：EACCES → 原地 sudo 密码输入（操作级提权）。
                                    // M39-5：Windows → UAC 弹窗（ShellExecuteExW runas，
                                    // 操作级不提升主进程；取消/失败状态不变）。
                                    #[cfg(windows)]
                                    {
                                        msg = match crate::privilege::uac_execute(&op) {
                                            Ok(()) => {
                                                let _tid = state.active;
                                                refresh_tab_panes(&mut state, _tid);
                                                Some(format!("提权完成: {}", op.describe()))
                                            }
                                            Err(e) => Some(format!("提权失败: {e}")),
                                        };
                                    }
                                    #[cfg(not(windows))]
                                    {
                                        mode = InputMode::AskPass {
                                            input: String::new(),
                                            op,
                                        };
                                    }
                                }
                                Ok(ExecOutcome::OpenJump {
                                    kind: kind @ (JumpKind::Dir | JumpKind::File | JumpKind::Recent),
                                    entries,
                                }) => {
                                    // FIX-8 / RECENT-2：:j/:J/:recent 与 o 共用焦点 pane
                                    // frecency 面板；`:recent` 以 Recent 排序模式打开。
                                    // SA1-FOLLOWUP-1：新开面板清零全局多选标记。
                                    state.frecency_tags.clear();
                                    state.active_tab_mut().pane_frecency =
                                        Some(frecency_pane_for_jump(kind, entries));
                                    mode = InputMode::Normal;
                                }
                                Ok(ExecOutcome::OpenJump { kind, entries }) => {
                                    // 其它 JumpKind（当前无命令产生）保留选择器回退。
                                    mode = InputMode::JumpSelect {
                                        input: String::new(),
                                        cursor: 0,
                                        entries,
                                        kind,
                                        normal: false,
                                        g_pending: None,
                                    };
                                }
                                Ok(ExecOutcome::SpawnExtract { host, dest, tab_id }) => {
                                    let op = format!("extract:{}", host.display());
                                    if let Some(e) = spawn_job_from_plan(
                                        &mut state,
                                        &job_tx,
                                        &op,
                                        &[],
                                        &dest,
                                        &host,
                                        None,
                                    ) {
                                        msg = Some(e);
                                    } else {
                                        let _ = tab_id;
                                        msg = Some("extract: 后台解压已入 :jobs".to_owned());
                                    }
                                }
                                Ok(ExecOutcome::SpawnJob {
                                    op,
                                    names,
                                    target,
                                    base,
                                    clear_tags_pane,
                                }) => {
                                    // M13-8/M26-1：登记作业并 spawn 后台线程
                                    // （与归档对话框共用 helper）。
                                    if let Some(e) = spawn_job_from_plan(
                                        &mut state,
                                        &job_tx,
                                        &op,
                                        &names,
                                        &target,
                                        &base,
                                        clear_tags_pane,
                                    ) {
                                        msg = Some(e);
                                    } else if op.starts_with("archive:") {
                                        // M86-5：两栏同目录时产物视觉上仍在"同侧"，
                                        // 显式提示目标路径，消除"生成到同侧"的误解。
                                        msg = Some(format!(
                                            "archive: 产物写入对侧 {}",
                                            target.display().to_string().replace('\\', "/")
                                        ));
                                    }
                                }
                                Ok(ExecOutcome::ShowJobs) => {
                                    mode = InputMode::Jobs { cursor: 0 };
                                }
                                Ok(ExecOutcome::EnterQueue { cursor }) => {
                                    mode = InputMode::Queue { cursor };
                                }
                                Ok(ExecOutcome::EnterTutorList) => {
                                    // M42-1：:tutor 无参 → 模块列表覆盖层。
                                    mode = InputMode::TutorList {
                                        cursor: 0,
                                        search: None,
                                    };
                                }
                                Ok(ExecOutcome::EnterTutorSession { module_id }) => {
                                    // M42-1：进入导师会话（模块克隆持有，渲染
                                    // 每帧免重解析；exec 已校验存在，此兜底
                                    // 仅防御内嵌内容变动）。M42-2：有错题本
                                    // 记录时进入复习模式（skipped 项排前）。
                                    match crate::tutor::module_by_id(&module_id) {
                                        Some(base) => {
                                            let progress = crate::tutor::load_progress();
                                            if tutor_module_is_complete(&progress, &base) {
                                                mode = InputMode::TutorResetConfirm {
                                                    module_id: base.id.clone(),
                                                    from_list: false,
                                                };
                                            } else {
                                                // M56-6：与列表 l/Enter 同源——有记录模块只显示错题。
                                                let (module, review) =
                                                    match crate::tutor::pending_items(
                                                        &progress,
                                                        &base.id,
                                                        &base.items,
                                                    ) {
                                                        Some(items) => (
                                                            crate::tutor::TutorModule {
                                                                items,
                                                                ..base.clone()
                                                            },
                                                            true,
                                                        ),
                                                        None => (base, false),
                                                    };
                                                state.tutor = Some(crate::tutor::TutorSession {
                                                    module,
                                                    idx: 0,
                                                    marks: Vec::new(),
                                                    done: false,
                                                    review,
                                                });
                                                enter_tutor_sandbox(&mut state);
                                            }
                                        }
                                        None => {
                                            msg = Some(format!("tutor: 未知模块 {module_id}"));
                                        }
                                    }
                                }
                                Ok(ExecOutcome::ShowArchiveDialog {
                                    input,
                                    target_side,
                                    target_dir,
                                }) => {
                                    // M25-4：格式缺省 zip；校验下标取 [archive] checksum。
                                    let checksum_idx =
                                        match ops::Checksum::parse(&state.config.archive.checksum)
                                            .unwrap_or(ops::Checksum::Md5)
                                        {
                                            ops::Checksum::Sha256 => 1,
                                            ops::Checksum::None => 2,
                                            _ => 0,
                                        };
                                    mode = InputMode::ArchiveDialog {
                                        input,
                                        target_side,
                                        target_dir,
                                        field: 0,
                                        format_idx: 0,
                                        checksum_idx,
                                    };
                                }
                                Ok(ExecOutcome::ShowTrash { items }) => {
                                    mode = InputMode::TrashMenu { cursor: 0, items };
                                }
                                Ok(ExecOutcome::ShowOpenMenu { items }) => {
                                    // UX-FIX-1218：`:file` → 打开方式菜单。
                                    mode = InputMode::OpenMenu { cursor: 0, items };
                                }
                                Ok(ExecOutcome::ShowHistory) => {
                                    // M16 NAV-2 / FIX-1222：:history → 焦点 pane 历史菜单。
                                    let cur = state.active_tab().focused_hist_pos();
                                    mode = InputMode::HistoryMenu {
                                        cursor: cur,
                                        d_pending: false,
                                    };
                                }
                                Ok(ExecOutcome::EnterLiveFind {
                                    normal,
                                    focus_viewer,
                                    msg: m,
                                }) => {
                                    // SEARCH-5：:grep 结果 → LiveFind S2 状态机。
                                    mode = InputMode::LiveFind {
                                        normal,
                                        focus_viewer,
                                    };
                                    if let Some(m) = m {
                                        msg = Some(m);
                                    }
                                }
                                Ok(ExecOutcome::EnterReplace) => {
                                    // REPLACE-3：:replace → 交互输入 / 逐一确认
                                    // （模式由流程阶段决定）。
                                    mode = crate::app::replace::mode_for(&state);
                                }
                                Ok(ExecOutcome::EnterRemoteList { items }) => {
                                    // REMOTE-CONTRACT §1/§3：打开远端配置列表（S1）。
                                    mode = InputMode::RemoteSelect(
                                        remote_list::RemoteListState::new(items),
                                    );
                                }
                                Ok(ExecOutcome::BatchRename { base, names }) => {
                                    // M21-E4：:rename 无参 → 与 cw/R 同管线。
                                    ratatui::restore();
                                    let result = batch_rename_flow(&mut state, &base, &names);
                                    terminal = ratatui::init();
                                    crate::app::enable_mouse_capture(state.config.ui.mouse_capture);
                                    msg = match result {
                                        Ok(m) => Some(m),
                                        Err(e) => Some(e),
                                    };
                                }
                                Ok(ExecOutcome::RemotePass { name, params }) => {
                                    // M22-3：公钥认证失败 → 口令输入模式（不落盘）。
                                    mode = InputMode::RemotePass {
                                        name,
                                        params,
                                        input: String::new(),
                                    };
                                }
                                Ok(ExecOutcome::RemoteFingerprint { name, params, fp }) => {
                                    // M39-4：ask 首连 → 指纹确认覆盖层。
                                    mode = InputMode::RemoteFingerprint { name, params, fp };
                                }
                                Ok(ExecOutcome::RunExternal { cmd }) => {
                                    // M18-4：:! 当前 pane 路径——挂起 TUI 执行后恢复
                                    // （AUDIT-7 起与 block=true opener 共用 suspend_execute）。
                                    let run_dir = state.active_tab().focus_base().to_path_buf();
                                    (terminal, msg) = suspend_execute(
                                        &cmd,
                                        &run_dir,
                                        state.config.ui.mouse_capture,
                                    );
                                }
                                Err(m) => {
                                    msg = Some(m);
                                    status_msg.mark_persistent();
                                }
                            }
                        }
                    }
                }
                InputMode::ReplaceInput => {
                    // REPLACE-3：:replace 交互输入（COMMAND-CONTRACT §10.4）。
                    match crate::app::replace::input_key(&mut state, &mut msg, key) {
                        crate::app::replace::InputOutcome::Stay => {}
                        crate::app::replace::InputOutcome::EnterConfirm => {
                            mode = InputMode::ReplaceConfirm;
                        }
                        crate::app::replace::InputOutcome::Cancel => {
                            mode = crate::app::replace::rest_mode(&state);
                        }
                    }
                }
                InputMode::ReplaceConfirm | InputMode::ReplaceConfirmAll => {
                    // REPLACE-3：逐一确认 y/n/l/a/q/u（COMMAND-CONTRACT §10.5）；流程
                    // 结束时恢复进入前的列表 / 查看区状态并给出汇总。
                    use crate::app::replace::ConfirmOutcome;
                    match crate::app::replace::confirm_key(&mut state, key) {
                        ConfirmOutcome::Stay => {}
                        ConfirmOutcome::PromptAll => mode = InputMode::ReplaceConfirmAll,
                        ConfirmOutcome::BackToConfirm => mode = InputMode::ReplaceConfirm,
                        ConfirmOutcome::Exit => {
                            msg = crate::app::replace::finish(&mut state);
                            mode = crate::app::replace::rest_mode(&state);
                        }
                    }
                }
                InputMode::Search { input, origin } => match command_input(input, key) {
                    // FIX-1：输入变化即实时跳转到第一个匹配项（incsearch）。
                    CmdInput::Continue => live_search_jump(&mut state, *origin, input, &mut msg),
                    CmdInput::Cancel => {
                        // M21-F3：Esc 清理——连同上次提交的搜索一并清除
                        // （状态栏与列表高亮不残留），再次 `/` 干净进入；
                        // 光标回到进入搜索前的位置。
                        search_cancel(&mut state, *origin);
                        msg = None;
                        mode = InputMode::Normal;
                    }
                    CmdInput::Submit => {
                        let line = std::mem::take(input);
                        mode = InputMode::Normal;
                        submit_search(&mut state, &line, &mut msg);
                    }
                },
                InputMode::FrecencyPreviewSearch { input } => match command_input(input, key) {
                    // M118-7：输入即实时高亮（Vim incsearch 语义）。
                    CmdInput::Continue => {
                        if let Some(pane) = state.active_tab_mut().pane_frecency.as_mut() {
                            pane.preview_query = (!input.trim().is_empty()).then(|| input.clone());
                            pane.preview_match = 0;
                        }
                    }
                    CmdInput::Cancel => {
                        // M121：Esc 退出搜索，恢复滚动位置显示。
                        if let Some(pane) = state.active_tab_mut().pane_frecency.as_mut() {
                            pane.preview_query = None;
                            pane.preview_match = 0;
                        }
                        mode = InputMode::Normal;
                        msg = None;
                    }
                    CmdInput::Submit => {
                        let q = std::mem::take(input);
                        if let Some(pane) = state.active_tab_mut().pane_frecency.as_mut() {
                            pane.preview_query = (!q.is_empty()).then_some(q);
                            pane.preview_match = 0;
                            pane.preview_scroll = 0;
                        }
                        mode = InputMode::Normal;
                    }
                },
                InputMode::Filter { input } => match command_input(input, key) {
                    CmdInput::Continue => {
                        // M21-E7：实时过滤——输入即生效（含隐式 *模式* 语义）。
                        let cfg = state.config.clone();
                        state.active_tab_mut().apply_filter(input, cfg.clone());
                    }
                    CmdInput::Cancel => {
                        // M21-E7：Esc 清除过滤，恢复完整列表。
                        let cfg = state.config.clone();
                        state.active_tab_mut().apply_filter("", cfg.clone());
                        msg = None;
                        mode = InputMode::Normal;
                    }
                    CmdInput::Submit => {
                        let line = std::mem::take(input);
                        mode = InputMode::Normal;
                        let cfg = state.config.clone();
                        state.active_tab_mut().apply_filter(&line, cfg);
                        msg = None;
                    }
                },
                InputMode::Rename { path, input, pos } => {
                    // M21-E4：内联重命名——插入/退格/删除/左右移动/Enter 应用
                    // /Esc 取消。字符编辑经 Vec<char> 保证多字节边界安全。
                    if key.kind == KeyEventKind::Press {
                        let mut chars: Vec<char> = input.chars().collect();
                        match key.code {
                            KeyCode::Enter => {
                                let path = std::mem::take(path);
                                let new_name: String = chars.into_iter().collect();
                                *pos = 0;
                                mode = InputMode::Normal;
                                msg = rename_apply(&mut state, &path, &new_name);
                            }
                            KeyCode::Esc => {
                                mode = InputMode::Normal;
                                msg = None;
                            }
                            KeyCode::Backspace if *pos > 0 => {
                                chars.remove(*pos - 1);
                                *pos -= 1;
                                *input = chars.into_iter().collect();
                            }

                            KeyCode::Delete if *pos < chars.len() => {
                                chars.remove(*pos);
                                *input = chars.into_iter().collect();
                            }
                            KeyCode::Left => *pos = pos.saturating_sub(1),
                            KeyCode::Right => *pos = (*pos + 1).min(chars.len()),
                            KeyCode::Home => *pos = 0,
                            KeyCode::End => *pos = chars.len(),
                            KeyCode::Char(c)
                                if key.modifiers.is_empty()
                                    || key.modifiers == KeyModifiers::SHIFT =>
                            {
                                chars.insert(*pos, c);
                                *pos += 1;
                                *input = chars.into_iter().collect();
                            }
                            _ => {}
                        }
                    }
                }
                InputMode::RemoteFingerprint { name, params, fp } => {
                    // M39-4：首连指纹确认——y 接受（写 known_hosts + 重连进入），
                    // n/Esc 拒绝（中止，TUI 状态不变，SPEC M39-4）。
                    if key.kind == KeyEventKind::Press {
                        match key.code {
                            KeyCode::Char('y') | KeyCode::Char('Y') => {
                                let name = name.clone();
                                let params = params.clone();
                                let fp = fp.clone();
                                match remote_confirm_and_enter(&mut state, &name, &params) {
                                    Ok(_) => {
                                        mode = InputMode::Normal;
                                        msg = None;
                                    }
                                    Err(e) => {
                                        mode = InputMode::Normal;
                                        msg = Some(format!("{e}（指纹 {fp}）"));
                                    }
                                }
                            }
                            KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                                mode = InputMode::Normal;
                                msg = Some("remote: 已拒绝主机指纹（连接中止）".to_owned());
                            }
                            _ => {}
                        }
                    }
                }
                InputMode::RemotePass {
                    name,
                    params,
                    input,
                } => {
                    // M22-3：远端口令输入——Enter 连接（失败留在模式内重试，
                    // 清空口令），Esc 干净取消（TUI 状态不变，SPEC M22-3）。
                    if key.kind == KeyEventKind::Press {
                        match key.code {
                            KeyCode::Enter => {
                                let name = name.clone();
                                let params = params.clone();
                                let password = std::mem::take(input);
                                match remote_pass_apply(&mut state, &name, &params, &password) {
                                    Ok(_) => {
                                        mode = InputMode::Normal;
                                        msg = None;
                                    }
                                    Err(e) => {
                                        msg = Some(e);
                                        mode = InputMode::RemotePass {
                                            name,
                                            params,
                                            input: String::new(),
                                        };
                                    }
                                }
                            }
                            KeyCode::Esc => {
                                mode = InputMode::Normal;
                                msg = None;
                            }
                            KeyCode::Backspace => {
                                input.pop();
                            }
                            KeyCode::Char(c) => input.push(c),
                            _ => {}
                        }
                    }
                }
                InputMode::Confirm {
                    path,
                    permanent,
                    remote,
                    scroll,
                    ..
                } => {
                    if key.kind == KeyEventKind::Press {
                        match key.code {
                            // M46-10：j/k（含方向键）浏览文件列表（单文件为 0）。
                            KeyCode::Char('j') | KeyCode::Down => {
                                *scroll = scroll.saturating_add(1);
                            }
                            KeyCode::Char('k') | KeyCode::Up => {
                                *scroll = scroll.saturating_sub(1);
                            }
                            // y / Enter 确认删除；n / Esc / 其他 = 取消（无副作用）。
                            KeyCode::Char('y') | KeyCode::Enter => {
                                let path = std::mem::take(path);
                                let permanent = *permanent;
                                let has_remote = remote.is_some();
                                let name = path
                                    .file_name()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("条目")
                                    .to_owned();
                                let remote = remote.clone();
                                mode = InputMode::Normal;
                                if let Some(op) =
                                    execute_delete(&mut state, &mut msg, path, permanent, remote)
                                {
                                    // M12-3：EACCES → 原地进入 sudo 密码输入。
                                    mode = InputMode::AskPass {
                                        input: String::new(),
                                        op,
                                    };
                                } else if let Some(feedback) =
                                    crate::app::exec::single_delete_feedback(
                                        &name,
                                        permanent,
                                        has_remote,
                                        msg.as_deref(),
                                    )
                                {
                                    msg = Some(feedback);
                                }
                            }
                            _ => mode = InputMode::Normal,
                        }
                    }
                }
                InputMode::RemoteForm { form, list } => {
                    let mut next_mode: Option<InputMode> = None;
                    match form.handle_key(key, &mut msg) {
                        remote_form::FormOutcome::None | remote_form::FormOutcome::ExitInsert => {}
                        remote_form::FormOutcome::Cancel => {
                            next_mode = Some(InputMode::RemoteSelect(list.clone()));
                        }
                        remote_form::FormOutcome::Submit => {
                            let Ok(edit) = form.to_edit() else {
                                msg = Some("remote: 表单校验失败".to_owned());
                                continue;
                            };
                            let toml = config::data_dir().join("remotes.toml");
                            let ssh = config::ssh_config_path();
                            match crate::remote::config_write::write_remote_config(
                                &toml, &ssh, &edit,
                            ) {
                                Ok(originals) => {
                                    state
                                        .undo_stack
                                        .push(crate::state::UndoableOp::RemoteConfig {
                                            tab_id: state.active,
                                            primary: toml.clone(),
                                            files: crate::state::RemoteConfigFiles(originals),
                                        });
                                    let next = remote_list::refresh_preserving(
                                        list,
                                        &state,
                                        Some((&edit.name, None)),
                                    );
                                    msg = Some(format!("已保存远端配置: {}", edit.name));
                                    next_mode = Some(InputMode::RemoteSelect(next));
                                }
                                Err(e) => msg = Some(e),
                            }
                        }
                    }
                    if let Some(m) = next_mode {
                        mode = m;
                    }
                }
                InputMode::RemoteDeleteConfirm {
                    list,
                    indices,
                    cursor,
                    scroll: _scroll,
                } => {
                    if key.kind == KeyEventKind::Press {
                        let mut next_mode: Option<InputMode> = None;
                        match key.code {
                            KeyCode::Char('j') | KeyCode::Down => {
                                *cursor = (*cursor + 1).min(indices.len().saturating_sub(1));
                            }
                            KeyCode::Char('k') | KeyCode::Up => {
                                *cursor = cursor.saturating_sub(1);
                            }
                            KeyCode::Char('y') | KeyCode::Enter => {
                                let visible = list.visible_indices();
                                let items: Vec<_> = indices
                                    .iter()
                                    .filter_map(|&pos| visible.get(pos))
                                    .filter_map(|&idx| list.items.get(idx).cloned())
                                    .collect();
                                let toml = config::data_dir().join("remotes.toml");
                                let ssh = config::ssh_config_path();
                                match crate::remote::config_write::delete_remote_config(
                                    &toml, &ssh, &items,
                                ) {
                                    Ok(originals) => {
                                        if !originals.is_empty() {
                                            state.undo_stack.push(
                                                crate::state::UndoableOp::RemoteConfig {
                                                    tab_id: state.active,
                                                    primary: toml.clone(),
                                                    files: crate::state::RemoteConfigFiles(
                                                        originals,
                                                    ),
                                                },
                                            );
                                        }
                                        for it in &items {
                                            state
                                                .remote_temp_entries
                                                .retain(|(k, _)| k != &it.name);
                                        }
                                        let mut next =
                                            remote_list::refresh_preserving(list, &state, None);
                                        next.clear_selection();
                                        msg = Some(format!("已删除 {} 条远端配置", items.len()));
                                        next_mode = Some(InputMode::RemoteSelect(next));
                                    }
                                    Err(e) => msg = Some(e),
                                }
                            }
                            KeyCode::Char('n') | KeyCode::Esc => {
                                next_mode = Some(InputMode::RemoteSelect(list.clone()));
                            }
                            _ => {}
                        }
                        if let Some(m) = next_mode {
                            mode = m;
                        }
                    }
                }
                InputMode::RemotePreviewSearch { input, list } => {
                    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
                    if key.kind == KeyEventKind::Press {
                        match key.code {
                            KeyCode::Esc => {
                                list.preview.query = None;
                                mode = InputMode::RemoteSelect(list.clone());
                            }
                            KeyCode::Char('c') if ctrl => {
                                list.preview.query = None;
                                mode = InputMode::RemoteSelect(list.clone());
                            }
                            KeyCode::Enter => {
                                list.preview.query = Some(input.clone());
                                list.preview.match_index = 0;
                                mode = InputMode::RemoteSelect(list.clone());
                            }
                            KeyCode::Backspace => {
                                input.pop();
                                list.preview.query = Some(input.clone());
                            }
                            KeyCode::Char(c) if !ctrl => {
                                input.push(c);
                                list.preview.query = Some(input.clone());
                            }
                            _ => {}
                        }
                    }
                }
                InputMode::RemoteSelect(list) => {
                    // REMOTE-UX-8：连接期间允许 Tab 切对侧栏、gt/gT 切标签、Esc/h 取消；
                    // 失败态 Enter 退回列表；其余按键照常由列表处理。
                    let conn_on_anchor = state.remote_connecting.as_ref().is_some_and(|c| {
                        state.active == c.tab_id && state.active_tab().focus == c.anchor
                    });
                    if conn_on_anchor && key.kind == KeyEventKind::Press {
                        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
                        let is_err = state
                            .remote_connecting
                            .as_ref()
                            .is_some_and(|c| c.error.is_some());
                        match key.code {
                            KeyCode::Tab => {
                                let tab = state.active_tab_mut();
                                tab.focus = if tab.focus == crate::tab::Focus::Left {
                                    crate::tab::Focus::Right
                                } else {
                                    crate::tab::Focus::Left
                                };
                                continue;
                            }
                            KeyCode::Char('g') if !ctrl => {
                                if let Some(c) = state.remote_connecting.as_mut() {
                                    c.gt_pending = true;
                                }
                                continue;
                            }
                            KeyCode::Char('t') | KeyCode::Char('T')
                                if !ctrl
                                    && state
                                        .remote_connecting
                                        .as_ref()
                                        .is_some_and(|c| c.gt_pending) =>
                            {
                                if let Some(c) = state.remote_connecting.as_mut() {
                                    c.gt_pending = false;
                                }
                                if key.code == KeyCode::Char('t') {
                                    state.next_tab();
                                } else {
                                    state.prev_tab();
                                }
                                continue;
                            }
                            KeyCode::Esc | KeyCode::Char('h') if !ctrl => {
                                state.remote_connecting = None;
                                msg = None;
                                continue;
                            }
                            KeyCode::Enter if is_err => {
                                state.remote_connecting = None;
                                msg = None;
                                continue;
                            }
                            _ => {}
                        }
                    }
                    let outcome =
                        remote_list::remote_select_key(&mut state, list, &mut msg, key, viewport_h);
                    match outcome {
                        remote_list::RemoteKeyOutcome::None => {}
                        remote_list::RemoteKeyOutcome::Close => {
                            state.remote_connecting = None;
                            msg = None;
                            mode = InputMode::Normal;
                        }
                        remote_list::RemoteKeyOutcome::EnterSortDialog => {
                            mode = InputMode::RemoteSortDialog {
                                cursor: 0,
                                desc: false,
                                list: list.clone(),
                            };
                        }
                        remote_list::RemoteKeyOutcome::EnterPreviewSearch => {
                            mode = InputMode::RemotePreviewSearch {
                                input: String::new(),
                                list: list.clone(),
                            };
                        }
                        remote_list::RemoteKeyOutcome::OpenForm(form_mode) => {
                            let form = match form_mode {
                                remote_form::FormMode::Add => {
                                    remote_form::RemoteFormState::from_yank(
                                        state.remote_yank.as_ref(),
                                    )
                                }
                                remote_form::FormMode::Edit => list
                                    .selected()
                                    .map(remote_form::RemoteFormState::from_item)
                                    .unwrap_or_else(remote_form::RemoteFormState::blank),
                            };
                            mode = InputMode::RemoteForm {
                                form,
                                list: list.clone(),
                            };
                        }
                        remote_list::RemoteKeyOutcome::DeleteIndices(indices) => {
                            mode = InputMode::RemoteDeleteConfirm {
                                list: list.clone(),
                                indices,
                                cursor: 0,
                                scroll: 0,
                            };
                        }
                        remote_list::RemoteKeyOutcome::Undo => {
                            let before = state.undo_stack.len();
                            exec::undo_last(&mut state, &mut msg);
                            if state.undo_stack.len() < before {
                                let mut next = remote_list::refresh_preserving(list, &state, None);
                                next.clear_selection();
                                mode = InputMode::RemoteSelect(next);
                            }
                        }
                        remote_list::RemoteKeyOutcome::EnterRemote(name) => {
                            // REMOTE-UX-8：进入远端前清理旧进度/错误提示，杜绝残留干扰。
                            msg = None;
                            if state.remote_sessions.contains_key(&name) {
                                let root = list
                                    .items
                                    .iter()
                                    .find(|i| i.name == name)
                                    .and_then(|i| i.entry.root.clone())
                                    .unwrap_or_else(|| PathBuf::from("/"));
                                match exec::remote_enter(&mut state, &name, &root) {
                                    Ok(()) => {
                                        mode = InputMode::Normal;
                                        msg = None;
                                    }
                                    Err(e) => msg = Some(e),
                                }
                            } else if let Some(item) = list.items.iter().find(|i| i.name == name)
                                && item.entry.protocol.as_deref()
                                    == Some(crate::remote::mtp::PROTOCOL_MTP)
                            {
                                // PHONE-REMOTE：MTP 已由 GVfs 挂为物理目录，直接进入，无 T1 握手。
                                let path = item
                                    .entry
                                    .root
                                    .clone()
                                    .unwrap_or_else(|| PathBuf::from(&item.host));
                                match exec::enter_mtp_physical(&mut state, &path) {
                                    Ok(()) => {
                                        mode = InputMode::Normal;
                                        msg = None;
                                    }
                                    Err(e) => msg = Some(e),
                                }
                            } else if let Some(item) = list.items.iter().find(|i| i.name == name)
                                && item.entry.protocol.as_deref()
                                    == Some(crate::remote::adb::PROTOCOL_ADB)
                            {
                                // PHONE-REMOTE：adb 手机走同一内联 T1 过渡，后台连接不阻塞 TUI。
                                let root = item
                                    .entry
                                    .root
                                    .clone()
                                    .unwrap_or_else(|| PathBuf::from("/sdcard"));
                                let rx = remote_list::spawn_adb_connect(
                                    item.host.clone(),
                                    Some(root.clone()),
                                );
                                state.remote_connecting =
                                    Some(remote_list::RemoteConnectingState {
                                        tab_id: state.active,
                                        anchor: state.active_tab().focus,
                                        name: name.clone(),
                                        params: None,
                                        root,
                                        rx,
                                        error: None,
                                        pending_result: None,
                                        gt_pending: false,
                                    });
                            } else if let Some(item) = list.items.iter().find(|i| i.name == name)
                                && item.entry.protocol.as_deref().is_none_or(|p| p == "sftp")
                            {
                                // REMOTE-UX-8：非弹出式内联过渡，后台线程连接，不阻塞切标签/切栏。
                                let params = item.entry.to_params(&name);
                                let rx = remote_list::spawn_remote_connect(params.clone());
                                state.remote_connecting =
                                    Some(remote_list::RemoteConnectingState {
                                        tab_id: state.active,
                                        anchor: state.active_tab().focus,
                                        name: name.clone(),
                                        params: Some(params),
                                        root: item
                                            .entry
                                            .root
                                            .clone()
                                            .unwrap_or_else(|| PathBuf::from("/")),
                                        rx,
                                        error: None,
                                        pending_result: None,
                                        gt_pending: false,
                                    });
                            } else {
                                match exec::enter_remote_by_name(&mut state, &name) {
                                    Ok(ExecOutcome::Done { msg: m }) => {
                                        mode = InputMode::Normal;
                                        if let Some(m) = m {
                                            msg = Some(m);
                                        }
                                    }
                                    Ok(ExecOutcome::RemoteFingerprint { name, params, fp }) => {
                                        mode = InputMode::RemoteFingerprint { name, params, fp };
                                    }
                                    Ok(ExecOutcome::RemotePass { name, params }) => {
                                        mode = InputMode::RemotePass {
                                            name,
                                            params,
                                            input: String::new(),
                                        };
                                    }
                                    Ok(_) => mode = InputMode::Normal,
                                    Err(e) => msg = Some(e),
                                }
                            }
                        }
                    }
                }
                InputMode::RemoteSortDialog { cursor, desc, list } => {
                    match remote_list::handle_remote_sort_dialog_key(key, cursor, desc) {
                        remote_list::RemoteSortOutcome::None => {}
                        remote_list::RemoteSortOutcome::Close => {
                            mode = InputMode::RemoteSelect(list.clone());
                        }
                        remote_list::RemoteSortOutcome::Apply(spec) => {
                            let mut next = list.clone();
                            next.apply_sort(spec);
                            mode = InputMode::RemoteSelect(next);
                        }
                    }
                }
                InputMode::DockerSelect(list) => {
                    if key.kind == KeyEventKind::Press {
                        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
                        let vh = viewport_h.saturating_sub(1).max(1) as usize;
                        if list.search.is_input() {
                            if let Some(next) =
                                handle_docker_input_key(&mut state, list, &mut msg, key, viewport_h)
                            {
                                mode = next;
                            }
                        } else {
                            // S0 / S2：先处理 y 前缀第二键。
                            let mut handled = false;
                            if list.y_pending {
                                if let KeyCode::Char(k @ ('y' | 'c' | 'n' | 'f')) = key.code
                                    && !ctrl
                                {
                                    if let Some(c) = list.selected() {
                                        let full_id = state.config.ui.docker_full_id;
                                        if let Some((label, value)) =
                                            docker_ui::docker_copy_value(&c, k, full_id)
                                        {
                                            if crate::app::exec::copy_to_clipboard(&value) {
                                                msg = Some(format!("已复制{label}: {value}"));
                                            } else {
                                                msg = Some(format!("复制{label}失败"));
                                            }
                                        }
                                    } else {
                                        msg = Some("当前无选中容器".to_owned());
                                    }
                                    list.y_pending = false;
                                    handled = true;
                                } else {
                                    list.y_pending = false;
                                }
                            }
                            // DOCKER-UI-14：`d` 前缀族（dd=停止并删除，
                            // ds=停止，dr=重启）；未命中第二键则取消待决并放行。
                            let mut d_confirm: Option<(
                                docker_ui::DockerConfirmAction,
                                crate::remote::docker::DockerContainer,
                                docker_ui::DockerListState,
                            )> = None;
                            if !handled && list.d_pending {
                                let action = docker_ui::docker_d_second_action(key.code, ctrl);
                                if let Some(action) = action {
                                    list.d_pending = false;
                                    list.g_pending = false;
                                    list.count = None;
                                    d_confirm = list.selected().map(|c| (action, c, list.clone()));
                                    if d_confirm.is_none() {
                                        msg = Some("当前无选中容器".to_owned());
                                    }
                                    handled = true;
                                } else {
                                    list.d_pending = false;
                                }
                            }
                            if !handled {
                                // 数字前缀累积（S0/S2；搜索输入态另行处理）。
                                if let KeyCode::Char(c) = key.code
                                    && c.is_ascii_digit()
                                    && !ctrl
                                {
                                    let digit = c.to_digit(10).unwrap_or(0) as usize;
                                    list.count = Some(
                                        list.count
                                            .unwrap_or(0)
                                            .saturating_mul(10)
                                            .saturating_add(digit),
                                    );
                                    list.g_pending = false;
                                    list.d_pending = false;
                                    msg = None;
                                    handled = true;
                                }
                            }
                            if !handled {
                                let in_s2 = list.search.is_normal();
                                match key.code {
                                    KeyCode::Esc => {
                                        list.count = None;
                                        list.g_pending = false;
                                        list.d_pending = false;
                                        if list.search_query().is_some() {
                                            list.cancel_search(vh);
                                            msg = None;
                                        } else if in_s2 {
                                            list.clear_filter_preserve(vh);
                                            msg = None;
                                        } else {
                                            mode = InputMode::Normal;
                                            msg = None;
                                        }
                                    }
                                    KeyCode::Char('c') if ctrl => {
                                        list.count = None;
                                        list.g_pending = false;
                                        list.d_pending = false;
                                        if list.search_query().is_some() {
                                            list.cancel_search(vh);
                                            msg = None;
                                        } else if in_s2 {
                                            list.clear_filter_preserve(vh);
                                            msg = None;
                                        } else {
                                            mode = InputMode::Normal;
                                            msg = None;
                                        }
                                    }
                                    KeyCode::Char('h') | KeyCode::Left if in_s2 => {
                                        let sel = list.selected().map(|c| c.name);
                                        list.search = docker_ui::DockerSearchState::Off;
                                        list.cursor = sel
                                            .and_then(|n| {
                                                list.containers.iter().position(|c| c.name == n)
                                            })
                                            .unwrap_or(0);
                                        list.adjust_scroll(vh);
                                        list.count = None;
                                        list.g_pending = false;
                                        msg = None;
                                    }
                                    KeyCode::Char('h') | KeyCode::Left | KeyCode::Char('q') => {
                                        mode = InputMode::Normal;
                                        msg = None;
                                    }
                                    KeyCode::Tab if !ctrl => {
                                        // DOCKER-UI-7：保留覆盖层于锚定栏并聚焦对侧
                                        // 目录栏（Normal 可交互）；不得把列表搬到另一栏。
                                        let next = docker_select_tab_suspend(&mut state, list);
                                        mode = next;
                                        msg = None;
                                    }
                                    KeyCode::Char('g') if !ctrl => {
                                        if list.g_pending {
                                            let target = list.count.take().unwrap_or(1);
                                            let n = list.visible_len();
                                            list.g_pending = false;
                                            list.d_pending = false;
                                            if n > 0 {
                                                if target > n {
                                                    msg = Some(format!(
                                                        "跳至边界: 第 {target} 项不存在"
                                                    ));
                                                }
                                                list.cursor = target.saturating_sub(1).min(n - 1);
                                                list.adjust_scroll(vh);
                                            }
                                        } else {
                                            list.g_pending = true;
                                            list.d_pending = false;
                                            // M NUM-JUMP：保留计数到第二键 g。
                                        }
                                    }
                                    KeyCode::Char('G') if !ctrl => {
                                        let n = list.visible_len();
                                        list.g_pending = false;
                                        list.d_pending = false;
                                        if n > 0 {
                                            let target =
                                                list.count.take().filter(|c| *c > 0).unwrap_or(n);
                                            if target > n {
                                                msg =
                                                    Some(format!("跳至边界: 第 {target} 项不存在"));
                                            }
                                            list.cursor = target.saturating_sub(1).min(n - 1);
                                            list.adjust_scroll(vh);
                                        } else {
                                            list.count = None;
                                        }
                                    }
                                    KeyCode::Char('j') | KeyCode::Down if !ctrl => {
                                        let n = list.count.take().filter(|n| *n > 0).unwrap_or(1)
                                            as isize;
                                        list.g_pending = false;
                                        list.d_pending = false;
                                        list.move_wrap(n, vh);
                                    }
                                    KeyCode::Char('k') | KeyCode::Up if !ctrl => {
                                        let n = list.count.take().filter(|n| *n > 0).unwrap_or(1)
                                            as isize;
                                        list.g_pending = false;
                                        list.d_pending = false;
                                        list.move_wrap(-n, vh);
                                    }
                                    KeyCode::Char('/') if !ctrl => {
                                        let kept = list.search_query().unwrap_or("").to_owned();
                                        // 从过滤结果进入搜索：把当前高亮容器映射回完整列表下标。
                                        if list.filter_query().is_some()
                                            && let Some(full_idx) = list.selected().and_then(|c| {
                                                list.containers
                                                    .iter()
                                                    .position(|x| x.name == c.name)
                                            })
                                        {
                                            list.cursor = full_idx;
                                        }
                                        list.search_origin = list.cursor;
                                        list.search =
                                            docker_ui::DockerSearchState::Input { query: kept };
                                        docker_ui_12_incsearch_jump(list, vh, &mut msg);
                                        list.count = None;
                                        list.g_pending = false;
                                        list.d_pending = false;
                                    }
                                    KeyCode::Char('=') if !ctrl => {
                                        let kept = match &list.search {
                                            docker_ui::DockerSearchState::Filtered { query } => {
                                                query.clone()
                                            }
                                            _ => String::new(),
                                        };
                                        list.search = docker_ui::DockerSearchState::FilterInput {
                                            query: kept,
                                        };
                                        list.cursor = 0;
                                        list.scroll = 0;
                                        list.count = None;
                                        list.g_pending = false;
                                        list.d_pending = false;
                                        msg = None;
                                    }
                                    KeyCode::Char('n') | KeyCode::Char('N') if !ctrl => {
                                        // SEARCH-COUNT-N：`Nn`/`NN` 重复跳转对应次数
                                        let n = list.count.take().unwrap_or(1);
                                        list.g_pending = false;
                                        list.d_pending = false;
                                        if let Some(query) = list
                                            .search_query()
                                            .map(str::trim)
                                            .filter(|q| !q.is_empty())
                                            .map(str::to_owned)
                                        {
                                            let len = list.containers.len();
                                            let forward = key.code == KeyCode::Char('n');
                                            let mut ok = len > 0;
                                            for _ in 0..n.max(1) {
                                                let start = if forward {
                                                    list.cursor.saturating_add(1)
                                                } else {
                                                    (list.cursor + len.saturating_sub(1)).max(1)
                                                        % len.max(1)
                                                };
                                                if len > 0
                                                    && let Some(idx) = list
                                                        .find_search_match(&query, start, forward)
                                                {
                                                    list.cursor = idx;
                                                } else {
                                                    ok = false;
                                                    break;
                                                }
                                            }
                                            list.adjust_scroll(vh);
                                            msg = (!ok).then(|| "无匹配".to_owned());
                                        } else {
                                            msg = Some("未设置搜索词（先用 / 搜索）".to_owned());
                                        }
                                    }
                                    KeyCode::Char('y') if !ctrl => {
                                        list.g_pending = false;
                                        list.d_pending = false;
                                        list.count = None;
                                        list.y_pending = true;
                                        msg = Some(
                                            "y: y=容器名 c=容器ID n=镜像名 f=docker://名"
                                                .to_owned(),
                                        );
                                    }
                                    KeyCode::Char('d') if !ctrl => {
                                        list.g_pending = false;
                                        list.count = None;
                                        list.d_pending = true;
                                        msg = Some(
                                            "再按 d=停止并删除 s=停止 r=重启（均将要求确认）"
                                                .to_owned(),
                                        );
                                    }
                                    // DOCKER-UI-14：`S` 归还排序（对齐目录列表），
                                    // 停止改由 `ds` 触发。
                                    KeyCode::Char('S') if !ctrl => {
                                        let cur = list.sort;
                                        let cursor = cur
                                            .map(|s| {
                                                docker_ui::DOCKER_SORT_FIELDS
                                                    .iter()
                                                    .position(|f| f.3 == s.field)
                                                    .unwrap_or(0)
                                            })
                                            .unwrap_or(0);
                                        let desc = cur.map(|s| s.desc).unwrap_or(false);
                                        list.g_pending = false;
                                        list.d_pending = false;
                                        list.count = None;
                                        let st = list.clone();
                                        mode = InputMode::DockerSortDialog {
                                            cursor,
                                            desc,
                                            list: st,
                                        };
                                        msg = None;
                                    }
                                    KeyCode::Char('R') if !ctrl => {
                                        list.g_pending = false;
                                        list.d_pending = false;
                                        list.count = None;
                                        if let Some(c) = list.selected() {
                                            let st = list.clone();
                                            mode = InputMode::DockerConfirm {
                                                action: docker_ui::DockerConfirmAction::Restart,
                                                container: c,
                                                state: st,
                                            };
                                            msg = None;
                                        } else {
                                            msg = Some("当前无选中容器".to_owned());
                                        }
                                    }
                                    KeyCode::Char('L') if !ctrl => {
                                        let count = list.count.take();
                                        list.g_pending = false;
                                        list.d_pending = false;
                                        let tail = count.unwrap_or(200);
                                        if let Err(e) =
                                            crate::remote::docker::validate_log_tail(tail)
                                        {
                                            msg = Some(e);
                                        } else if let Some(c) = list.selected() {
                                            match crate::remote::docker::launch_logs_terminal_for_source(
                                                c.source, &c.name, tail,
                                            ) {
                                                Ok(()) => {
                                                    msg = Some(format!(
                                                        "日志窗口已打开: {}（最近 {tail} 行，--follow）",
                                                        c.name
                                                    ));
                                                }
                                                Err(_e) => {
                                                    // 兜底：内嵌只读日志快照 + 提示「无法打开外部终端」。
                                                    let lines =
                                                        crate::remote::docker::fetch_logs_snapshot_for_source(
                                                            c.source, &c.name, tail,
                                                        )
                                                        .unwrap_or_else(|err| {
                                                            vec![format!("无法获取日志快照: {err}")]
                                                        });
                                                    let st = list.clone();
                                                    let name = c.name.clone();
                                                    mode = InputMode::DockerLogs {
                                                        container: name,
                                                        lines,
                                                        scroll: 0,
                                                        state: st,
                                                    };
                                                    msg = Some(
                                                        "无法打开外部终端（内嵌只读日志快照）"
                                                            .to_owned(),
                                                    );
                                                }
                                            }
                                        } else {
                                            msg = Some("当前无选中容器".to_owned());
                                        }
                                    }
                                    KeyCode::Char('s') if !ctrl => {
                                        list.g_pending = false;
                                        list.d_pending = false;
                                        list.count = None;
                                        if let Some(c) = list.selected() {
                                            match crate::remote::docker::docker_shell_command_for_source(
                                                c.source, &c.name,
                                            ) {
                                                Ok((program, argv)) => {
                                                    #[cfg(test)]
                                                    {
                                                        let _ = (&program, &argv);
                                                        msg = Some(format!(
                                                            "docker shell (测试环境不执行): {}",
                                                            c.name
                                                        ));
                                                    }
                                                    #[cfg(not(test))]
                                                    {
                                                        if std::env::var_os("TMUX").is_some() {
                                                            let cmd =
                                                                crate::remote::docker::docker_shell_shell_command_for_source(
                                                                    c.source, &c.name,
                                                                )
                                                                .unwrap_or_default();
                                                            let status =
                                                                std::process::Command::new("tmux")
                                                                    .args([
                                                                        "new-window",
                                                                        "-n",
                                                                        &format!(
                                                                            "shell:{}",
                                                                            c.name
                                                                        ),
                                                                        "sh",
                                                                        "-c",
                                                                        &cmd,
                                                                    ])
                                                                    .status();
                                                            msg = Some(match status {
                                                                Ok(st) if st.success() => format!(
                                                                    "已在 tmux 新窗口打开容器 shell: {}",
                                                                    c.name
                                                                ),
                                                                Ok(st) => format!(
                                                                    "tmux 新窗口启动失败（退出码 {:?}），回退当前终端",
                                                                    st.code()
                                                                ),
                                                                Err(ref e) => format!(
                                                                    "tmux 新窗口启动失败: {e}，回退当前终端"
                                                                ),
                                                            });
                                                            if !matches!(
                                                                status,
                                                                Ok(st) if st.success()
                                                            ) {
                                                                ratatui::restore();
                                                                let result =
                                                                    std::process::Command::new(
                                                                        &program,
                                                                    )
                                                                    .args(&argv)
                                                                    .status();
                                                                terminal = ratatui::init();
                                                                crate::app::enable_mouse_capture(
                                                                    state.config.ui.mouse_capture,
                                                                );
                                                                msg = Some(match result {
                                                                    Ok(st) if st.success() => format!(
                                                                        "容器 shell 已退出（返回码 0）: {}",
                                                                        c.name
                                                                    ),
                                                                    Ok(st) => format!(
                                                                        "docker exec 退出码 {:?}: {}",
                                                                        st.code(),
                                                                        c.name
                                                                    ),
                                                                    Err(ref e) => format!(
                                                                        "docker exec 失败: {e}"
                                                                    ),
                                                                });
                                                            }
                                                        } else {
                                                            ratatui::restore();
                                                            let result =
                                                                std::process::Command::new(
                                                                    &program,
                                                                )
                                                                .args(&argv)
                                                                .status();
                                                            terminal = ratatui::init();
                                                            crate::app::enable_mouse_capture(
                                                                state.config.ui.mouse_capture,
                                                            );
                                                            msg = Some(match result {
                                                                Ok(st) if st.success() => format!(
                                                                    "容器 shell 已退出（返回码 0）: {}",
                                                                    c.name
                                                                ),
                                                                Ok(st) => format!(
                                                                    "docker exec 退出码 {:?}: {}",
                                                                    st.code(),
                                                                    c.name
                                                                ),
                                                                Err(e) => {
                                                                    format!("docker exec 失败: {e}")
                                                                }
                                                            });
                                                        }
                                                    }
                                                }
                                                Err(e) => msg = Some(e),
                                            }
                                        } else {
                                            msg = Some("当前无选中容器".to_owned());
                                        }
                                    }
                                    KeyCode::Char('w') if !ctrl => {
                                        list.g_pending = false;
                                        list.d_pending = false;
                                        list.count = None;
                                        if let Some(c) = list.selected() {
                                            // DOCKER-PREVIEW-FIX-2 / DOCKER-UI-11：inspect + logs + stats
                                            // 移入后台线程（按来源走常规或 sudo CLI），w 立即返回。
                                            crate::app::docker_ui::spawn_container_detail_load(
                                                &mut state,
                                                c.name.clone(),
                                                c.source,
                                                list.clone(),
                                            );
                                            msg = Some("正在读取容器详情…".to_owned());
                                        } else {
                                            msg = Some("当前无选中容器".to_owned());
                                        }
                                    }
                                    KeyCode::Enter | KeyCode::Char('l') if !ctrl => {
                                        let sel = list.selected().map(|c| c.name);
                                        if let Some(name) = sel {
                                            // DOCKER-VIEW-POLISH-3：复用同一入口（记住列表与原目录）。
                                            let st = list.clone();
                                            mode = InputMode::Normal;
                                            msg = Some(crate::app::exec::docker_attach_from_list(
                                                &mut state, &name, &st,
                                            ));
                                        } else {
                                            msg = Some("当前无选中容器".to_owned());
                                        }
                                    }
                                    _ => {
                                        list.g_pending = false;
                                        list.d_pending = false;
                                        list.count = None;
                                    }
                                }
                            }
                            if let Some((action, container, st)) = d_confirm {
                                mode = InputMode::DockerConfirm {
                                    action,
                                    container,
                                    state: st,
                                };
                                msg = None;
                            }
                        }
                    }
                }
                InputMode::DockerConfirm {
                    action,
                    container,
                    state: list,
                } => {
                    if key.kind == KeyEventKind::Press {
                        let action = *action;
                        match key.code {
                            KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                                let container = container.clone();
                                let mut st = list.clone();
                                let result =
                                    if container.source
                                        == crate::remote::docker::ContainerSource::Sudo
                                    {
                                        match action {
                                            docker_ui::DockerConfirmAction::StopDelete => {
                                                crate::remote::docker::sudo_container_action(
                                                    &container.name,
                                                    "stop",
                                                )
                                                .and_then(|_| {
                                                    crate::remote::docker::sudo_container_action(
                                                        &container.name,
                                                        "remove",
                                                    )
                                                })
                                            }
                                            docker_ui::DockerConfirmAction::Stop => {
                                                crate::remote::docker::sudo_container_action(
                                                    &container.name,
                                                    "stop",
                                                )
                                            }
                                            docker_ui::DockerConfirmAction::Restart => {
                                                crate::remote::docker::sudo_container_action(
                                                    &container.name,
                                                    "restart",
                                                )
                                            }
                                        }
                                    } else {
                                        crate::remote::docker::DockerClient::connect().and_then(
                                            |cl| match action {
                                                docker_ui::DockerConfirmAction::StopDelete => {
                                                    cl.stop_container(&container.name)?;
                                                    cl.remove_container(&container.name)
                                                }
                                                docker_ui::DockerConfirmAction::Stop => {
                                                    cl.stop_container(&container.name)
                                                }
                                                docker_ui::DockerConfirmAction::Restart => {
                                                    cl.restart_container(&container.name)
                                                }
                                            },
                                        )
                                    };
                                match result {
                                    Ok(()) => {
                                        docker_ui::apply_docker_action_result(
                                            &mut st,
                                            action,
                                            &container.name,
                                        );
                                        st.adjust_scroll(viewport_h as usize);
                                        mode = InputMode::DockerSelect(st);
                                        msg = Some(action.done_msg(&container.name));
                                    }
                                    Err(e) => {
                                        // 失败：列表/光标/滚动/搜索状态保持操作前一致。
                                        mode = InputMode::DockerSelect(st);
                                        msg = Some(format!("docker: {e}"));
                                    }
                                }
                            }
                            _ => {
                                let st = list.clone();
                                mode = InputMode::DockerSelect(st);
                                msg = Some("已取消".to_owned());
                            }
                        }
                    }
                }
                InputMode::DockerPreview {
                    detail,
                    scroll,
                    count,
                    g_pending,
                    state: list,
                } => {
                    if key.kind == KeyEventKind::Press {
                        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
                        let term_w = terminal.size().map(|s| s.width).unwrap_or(80);
                        let total = docker_ui::build_detail_lines(detail, term_w).len();
                        let max_scroll = total.saturating_sub(viewport_h as usize);
                        *scroll = (*scroll).min(max_scroll);
                        let mut handled = false;
                        if let KeyCode::Char(c) = key.code
                            && c.is_ascii_digit()
                            && !ctrl
                        {
                            let digit = c.to_digit(10).unwrap_or(0) as usize;
                            *count =
                                Some(count.unwrap_or(0).saturating_mul(10).saturating_add(digit));
                            *g_pending = false;
                            handled = true;
                        }
                        if !handled {
                            // DOCKER-UPLOAD-UX-3：Tab 切换详情预览焦点，与目录列表/预览对齐。
                            let preview_focused = state.active_tab().preview_focus;
                            match key.code {
                                KeyCode::Tab if !ctrl => {
                                    let tab = state.active_tab_mut();
                                    tab.preview_focus = !tab.preview_focus;
                                    *g_pending = false;
                                    *count = None;
                                    msg = Some(if tab.preview_focus {
                                        "详情预览：焦点已进入预览（Tab 返回）".to_owned()
                                    } else {
                                        "容器列表：焦点已返回".to_owned()
                                    });
                                }
                                KeyCode::Esc
                                | KeyCode::Char('q')
                                | KeyCode::Char('w')
                                | KeyCode::Char('h') => {
                                    state.active_tab_mut().preview_focus = false;
                                    let st = list.clone();
                                    mode = InputMode::DockerSelect(st);
                                    msg = None;
                                }
                                KeyCode::Enter | KeyCode::Char('l')
                                    if !ctrl && !preview_focused =>
                                {
                                    // DOCKER-VIEW-POLISH-3：预览态可直接进入当前容器根。
                                    state.active_tab_mut().preview_focus = false;
                                    let name = detail.name.clone();
                                    let st = list.clone();
                                    mode = InputMode::Normal;
                                    msg = Some(crate::app::exec::docker_attach_from_list(
                                        &mut state, &name, &st,
                                    ));
                                }
                                KeyCode::Char('j') | KeyCode::Down if !ctrl => {
                                    let n = count.take().filter(|n| *n > 0).unwrap_or(1);
                                    *g_pending = false;
                                    if preview_focused {
                                        // 预览焦点：只滚动详情，禁用容器导航。
                                        *scroll = scroll.saturating_add(n).min(max_scroll);
                                    } else {
                                        // DOCKER-EXEC-PORTABLE-3：列表态循环遍历切换容器。
                                        list.move_wrap(n as isize, viewport_h as usize);
                                        if let Some(c) = list.selected() {
                                            crate::app::docker_ui::spawn_container_detail_load(
                                                &mut state,
                                                c.name.clone(),
                                                c.source,
                                                list.clone(),
                                            );
                                            *scroll = 0;
                                        }
                                    }
                                }
                                KeyCode::Char('k') | KeyCode::Up if !ctrl => {
                                    let n = count.take().filter(|n| *n > 0).unwrap_or(1);
                                    *g_pending = false;
                                    if preview_focused {
                                        *scroll = scroll.saturating_sub(n);
                                    } else {
                                        list.move_wrap(-(n as isize), viewport_h as usize);
                                        if let Some(c) = list.selected() {
                                            crate::app::docker_ui::spawn_container_detail_load(
                                                &mut state,
                                                c.name.clone(),
                                                c.source,
                                                list.clone(),
                                            );
                                            *scroll = 0;
                                        }
                                    }
                                }
                                KeyCode::Char('G') if !ctrl => {
                                    let target = count.take().filter(|n| *n > 0);
                                    *g_pending = false;
                                    *scroll = target
                                        .map(|n| n.saturating_sub(1).min(max_scroll))
                                        .unwrap_or(max_scroll);
                                }
                                KeyCode::Char('g') if !ctrl => {
                                    if *g_pending {
                                        let target = count.take().unwrap_or(1);
                                        *g_pending = false;
                                        *scroll = target.saturating_sub(1).min(max_scroll);
                                    } else {
                                        *g_pending = true;
                                    }
                                }
                                _ => {
                                    *g_pending = false;
                                    *count = None;
                                }
                            }
                        }
                    }
                }
                InputMode::DockerLogs {
                    lines: log_lines,
                    scroll,
                    state: list,
                    ..
                } => {
                    if key.kind == KeyEventKind::Press {
                        let total = 2 + if log_lines.is_empty() {
                            1
                        } else {
                            log_lines.len()
                        };
                        let max_scroll = total.saturating_sub(viewport_h as usize);
                        *scroll = (*scroll).min(max_scroll);
                        match key.code {
                            KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('h') => {
                                let st = list.clone();
                                mode = InputMode::DockerSelect(st);
                                msg = None;
                            }
                            KeyCode::Char('j') | KeyCode::Down => {
                                *scroll = scroll.saturating_add(1).min(max_scroll);
                            }
                            KeyCode::Char('k') | KeyCode::Up => {
                                *scroll = scroll.saturating_sub(1).min(max_scroll);
                            }
                            KeyCode::Char('G') => *scroll = max_scroll,
                            KeyCode::Char('g') => {
                                // gg：两键序列；首键置 0（单键回顶语义可接受）。
                                *scroll = 0;
                            }
                            _ => {}
                        }
                    }
                }
                InputMode::HelpView { .. } | InputMode::HelpSearch { .. } => {
                    // FEAT-4/HELP-UX-4/HELP-VIM：帮助视图与搜索按键统一走可测状态机。
                    let _ = help_mode_key(&mut mode, key, viewport_h, &mut input.count);
                }
                InputMode::MessagesView { .. } | InputMode::MessagesSearch { .. } => {
                    // MSGLOG-UX-1：与 w 文本预览同源减去标题(1)+边框(2)+状态栏(1)。
                    let log_viewport_h = viewport_h.saturating_sub(4).max(1);
                    let _ = crate::app::message_log::messages_mode_key(
                        &mut mode,
                        key,
                        log_viewport_h,
                        &mut input.count,
                        &state.messages,
                        &mut msg,
                    );
                }
                InputMode::AskPass { input, op } => {
                    // M12-3/M12-4：sudo 密码输入。Enter=提权重试；Esc=干净中止
                    // （不触碰任何状态——取消后 TUI 与操作前一致）。
                    if key.kind == KeyEventKind::Press {
                        match askpass_key(input, key.code) {
                            AskPassResult::Continue => {}
                            AskPassResult::Cancel => {
                                // M12-4：取消干净中止——丢弃密码与操作，状态不变。
                                input.clear();
                                mode = InputMode::Normal;
                                msg = Some("已取消提权".to_owned());
                            }
                            AskPassResult::Retry { password } => {
                                let op = op.clone();
                                mode = InputMode::Normal;
                                match op {
                                    crate::privilege::PrivOp::DockerList { mode: list_mode } => {
                                        #[cfg(unix)]
                                        {
                                            let m = crate::app::exec::start_docker_load(
                                                &mut state,
                                                list_mode,
                                                Some(password.trim().to_owned()),
                                            );
                                            msg = Some(m);
                                        }
                                        #[cfg(not(unix))]
                                        {
                                            let _ = (list_mode, password);
                                            msg = Some(
                                                "sudo 读取容器列表仅支持 Unix（Linux/macOS）"
                                                    .to_owned(),
                                            );
                                        }
                                    }
                                    other => {
                                        #[cfg(unix)]
                                        match crate::privilege::escalate_execute(
                                            &other,
                                            password.trim(),
                                        ) {
                                            Ok(()) => {
                                                msg =
                                                    Some(format!("提权完成: {}", other.describe()));
                                                let _tid = state.active;
                                                refresh_tab_panes(&mut state, _tid);
                                            }
                                            Err(e) => {
                                                msg = Some(format!("提权失败: {e}"));
                                            }
                                        }
                                        #[cfg(not(unix))]
                                        {
                                            let _ = (other, password);
                                            msg = Some("提权仅支持 Unix（Linux/macOS）".to_owned());
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                InputMode::ConfirmTagDelete { cursor, scroll } => {
                    if key.kind == KeyEventKind::Press {
                        match key.code {
                            // M46-10：j/k（含方向键）滚动查看待删除文件列表。
                            KeyCode::Char('j') | KeyCode::Down => {
                                *cursor = cursor.saturating_add(1);
                                if *cursor >= *scroll + crate::app::render::CONFIRM_LIST_HEIGHT {
                                    *scroll = *cursor - crate::app::render::CONFIRM_LIST_HEIGHT + 1;
                                }
                            }
                            KeyCode::Char('k') | KeyCode::Up => {
                                *cursor = cursor.saturating_sub(1);
                                if *cursor < *scroll {
                                    *scroll = *cursor;
                                }
                            }
                            // y / Enter 确认批量删除；n / Esc / 其他 = 取消（无副作用）。
                            KeyCode::Char('y') | KeyCode::Enter => {
                                mode = InputMode::Normal;
                                execute_tag_delete(&mut state, &mut msg);
                            }
                            _ => {
                                mode = InputMode::Normal;
                                state.pending_permanent_delete = false;
                            }
                        }
                    }
                }
                InputMode::ConfirmLiveFindDelete {
                    cursor,
                    scroll,
                    paths,
                } => {
                    if key.kind == KeyEventKind::Press {
                        let max = paths.len().saturating_sub(1);
                        // SEARCH-ALIGN-1：确认/取消均返回来源 LiveFind S2（不清空搜索）。
                        let back = live_find_confirm_back(&state);
                        match key.code {
                            KeyCode::Char('j') | KeyCode::Down => {
                                *cursor = cursor.saturating_add(1).min(max);
                                if *cursor >= *scroll + crate::app::render::CONFIRM_LIST_HEIGHT {
                                    *scroll = *cursor - crate::app::render::CONFIRM_LIST_HEIGHT + 1;
                                }
                            }
                            KeyCode::Char('k') | KeyCode::Up => {
                                *cursor = cursor.saturating_sub(1);
                                if *cursor < *scroll {
                                    *scroll = *cursor;
                                }
                            }
                            KeyCode::Char('y') | KeyCode::Enter => {
                                // 确认删除：逐条入撤销栈，从 LiveFind 结果移除。
                                crate::app::exec::apply_live_find_delete(&mut state, paths);
                                mode = back;
                            }
                            _ => {
                                mode = back;
                            }
                        }
                    }
                }
                InputMode::ConfirmExternalDelete {
                    cursor,
                    scroll,
                    targets,
                    input_snapshot,
                    was_normal,
                } => {
                    if key.kind == KeyEventKind::Press {
                        match key.code {
                            KeyCode::Char('j') | KeyCode::Down => {
                                let max = targets.len().saturating_sub(1);
                                *cursor = cursor.saturating_add(1).min(max);
                                if *cursor >= *scroll + crate::app::render::CONFIRM_LIST_HEIGHT {
                                    *scroll = *cursor - crate::app::render::CONFIRM_LIST_HEIGHT + 1;
                                }
                            }
                            KeyCode::Char('k') | KeyCode::Up => {
                                *cursor = cursor.saturating_sub(1);
                                if *cursor < *scroll {
                                    *scroll = *cursor;
                                }
                            }
                            KeyCode::Char('y') | KeyCode::Enter => {
                                let cmds = targets.clone();
                                let snap = input_snapshot.clone();
                                let norm = *was_normal;
                                // LIST-CURSOR-1：删除前计算光标目标（下一项/无则上方）。
                                let old_comp =
                                    crate::app::exec::build_command_list_comp(&state, &snap);
                                let deleted_indices: Vec<usize> = old_comp
                                    .candidates
                                    .iter()
                                    .enumerate()
                                    .filter(|(_, c)| cmds.iter().any(|t| t == *c))
                                    .map(|(i, _)| i)
                                    .collect();
                                let target = crate::tab::post_delete_cursor(
                                    &deleted_indices,
                                    old_comp.candidates.len(),
                                );
                                crate::app::exec::delete_external_history(
                                    &mut state, &mut msg, &cmds,
                                );
                                // CONTRACT-4：删除后重建 Command 回 S1/S2。
                                let mut new_comp =
                                    crate::app::exec::build_command_list_comp(&state, &snap);
                                new_comp.normal = norm;
                                if !new_comp.candidates.is_empty() {
                                    new_comp.index = target.min(new_comp.candidates.len() - 1);
                                }
                                mode = InputMode::Command {
                                    input: snap,
                                    hist_pos: None,
                                    draft: String::new(),
                                    comp: Some(new_comp),
                                    ranked: crate::frecency::cmd_history_ranked(
                                        &state.cmd_history,
                                        CMD_RANKED_LIMIT,
                                    ),
                                    cmd_mark_pending: false,
                                };
                            }
                            _ => {
                                // CONTRACT-4：取消也回到 Command，保留原 filter/normal。
                                let snap = input_snapshot.clone();
                                let norm = *was_normal;
                                let new_comp =
                                    crate::app::exec::build_command_list_comp(&state, &snap);
                                mode = InputMode::Command {
                                    input: snap,
                                    hist_pos: None,
                                    draft: String::new(),
                                    comp: Some(new_comp),
                                    ranked: crate::frecency::cmd_history_ranked(
                                        &state.cmd_history,
                                        CMD_RANKED_LIMIT,
                                    ),
                                    cmd_mark_pending: false,
                                };
                                if let InputMode::Command { comp: Some(c), .. } = &mut mode {
                                    c.normal = norm;
                                }
                            }
                        }
                    }
                }
                InputMode::ConfirmPaste { cursor, scroll } => {
                    if key.kind == KeyEventKind::Press {
                        match key.code {
                            KeyCode::Char('j') | KeyCode::Down => {
                                let max = state.paste_conflict_options().len().saturating_sub(1);
                                *cursor = cursor.saturating_add(1).min(max);
                                if *cursor >= *scroll + crate::app::render::CONFIRM_LIST_HEIGHT {
                                    *scroll = *cursor - crate::app::render::CONFIRM_LIST_HEIGHT + 1;
                                }
                            }
                            KeyCode::Char('k') | KeyCode::Up => {
                                *cursor = cursor.saturating_sub(1);
                                if *cursor < *scroll {
                                    *scroll = *cursor;
                                }
                            }
                            KeyCode::Char('y') | KeyCode::Enter => {
                                let options = state.paste_conflict_options();
                                let choice =
                                    options.get(*cursor).copied().unwrap_or("overwrite all");
                                mode =
                                    apply_conflict_choice_with_mode(&mut state, &mut msg, choice);
                            }
                            // M118-18 / PASTE-RENAME-1：vifm 风格单键选择
                            // [r]ename / [n]umbered / [s]kip / [S]kip all /
                            // [a]ppend / [o]verwrite / [O]verwrite all。
                            KeyCode::Char(c @ ('r' | 'n' | 's' | 'S' | 'a' | 'o' | 'O')) => {
                                let choice =
                                    state.paste_conflict_options().into_iter().find(|opt| {
                                        crate::app::exec::paste_conflict_hotkey(opt) == Some(c)
                                    });
                                if let Some(choice) = choice {
                                    mode = apply_conflict_choice_with_mode(
                                        &mut state, &mut msg, choice,
                                    );
                                }
                            }
                            KeyCode::Esc => {
                                mode = InputMode::Normal;
                                cancel_paste_conflicts(&mut state, &mut msg);
                            }
                            _ => {}
                        }
                    }
                }
                InputMode::LiveFind {
                    normal,
                    focus_viewer,
                } => {
                    // M55-2 + SEARCH-CONTRACT：实时递归查找，S1 / S2 列表 / S2' 查看区三态。
                    // 先把子态拷成局部值：下面可能重写 `mode`，不能再持有模式借用。
                    let live_normal = *normal;
                    let live_focus_viewer = *focus_viewer;
                    // FIX-GREP-PERF-1：后台搜索中仍允许 gt/gT/Ngt 切换标签页；
                    // 切走即停止后台扫描并退出搜索视图（全局单份 live_find 模型）。
                    if live_normal
                        && !live_focus_viewer
                        && key.kind == KeyEventKind::Press
                        && crate::app::keys::live_find_switch_tab_key(
                            &mut state,
                            input.count,
                            key.code,
                        )
                    {
                        input.count = None;
                        // FIX-GREP-PERF-2：切标签后由下方统一钩子暂存/恢复搜索视图，
                        // 不再停止后台扫描；此处不 take/stop live_find。
                    }
                    // SEARCH-UX-6：S2 / S3（列表焦点）的替换入口先于内建按键判定——
                    // 默认 R、keymap 可改绑；命中后直接切到 :replace 流程。
                    let mut replace_handled = false;
                    if live_normal && !live_focus_viewer {
                        match crate::app::keys::replace_key_action(
                            &mut state, &input, &mut msg, key,
                        ) {
                            crate::app::keys::ReplaceKeyOutcome::Entered => {
                                mode = crate::app::replace::mode_for(&state);
                                replace_handled = true;
                            }
                            crate::app::keys::ReplaceKeyOutcome::Failed => replace_handled = true,
                            crate::app::keys::ReplaceKeyOutcome::NotReplace => {}
                        }
                    }
                    // LIST-CONTRACT §2.2：S2 Normal 的数字前缀自行累积（与
                    // frecency 一致）；数字不进 query、不触发动作。
                    if !replace_handled
                        && live_normal
                        && let KeyCode::Char(c) = key.code
                        && c.is_ascii_digit()
                    {
                        input.count =
                            Some(input.count.unwrap_or(0) * 10 + usize::from(c as u8 - b'0'));
                    } else if !replace_handled {
                        let outcome = crate::app::keys::live_find_key(
                            &mut state,
                            &mut msg,
                            key,
                            live_normal,
                            live_focus_viewer,
                            viewport_h as usize,
                            input.count,
                        );
                        input.count = None;
                        match outcome {
                            crate::app::keys::LiveFindOutcome::Exit => {
                                if let Some(lf) = state.live_find.take() {
                                    lf.stop.store(true, std::sync::atomic::Ordering::Relaxed);
                                }
                                mode = InputMode::Normal;
                            }
                            crate::app::keys::LiveFindOutcome::ConfirmDelete(paths) => {
                                mode = InputMode::ConfirmLiveFindDelete {
                                    cursor: 0,
                                    scroll: 0,
                                    paths,
                                };
                            }
                            crate::app::keys::LiveFindOutcome::External(action) => {
                                // SA1-3：新窗口优先（tmux/screen）；无复用器时回退当前 pane，
                                // 恢复后仍留在搜索结果视图 S2。
                                let ui = state.config.ui.clone();
                                match action {
                                    crate::app::keys::LiveFindExternal::Edit { path } => {
                                        msg = edit_file_external(&path, &ui, &mut terminal);
                                    }
                                    crate::app::keys::LiveFindExternal::GitTui { dir } => {
                                        msg = match git_tui_for_dir(&ui, &dir) {
                                            Ok(ExternalRun::Multiplexer(m)) => {
                                                (!m.is_empty()).then_some(m)
                                            }
                                            Ok(ExternalRun::CurrentPane(cmd)) => {
                                                let (t, m) = suspend_execute(
                                                    &cmd,
                                                    &safe_external_dir(&dir),
                                                    ui.mouse_capture,
                                                );
                                                terminal = t;
                                                m
                                            }
                                            Err(e) => Some(e),
                                        };
                                    }
                                    crate::app::keys::LiveFindExternal::Shell { dir } => {
                                        msg = enter_shell_in_dir(&dir, &ui, &mut terminal);
                                    }
                                }
                            }
                            crate::app::keys::LiveFindOutcome::Stay((
                                new_normal,
                                new_focus_viewer,
                            )) => {
                                // transition: (new_normal, new_focus_viewer)，None=不变
                                if let (Some(n), Some(fv)) = (new_normal, new_focus_viewer) {
                                    mode = InputMode::LiveFind {
                                        normal: n,
                                        focus_viewer: fv,
                                    };
                                } else if let Some(n) = new_normal {
                                    mode = InputMode::LiveFind {
                                        normal: n,
                                        focus_viewer: live_focus_viewer,
                                    };
                                } else if let Some(fv) = new_focus_viewer {
                                    mode = InputMode::LiveFind {
                                        normal: live_normal,
                                        focus_viewer: fv,
                                    };
                                }
                            }
                        }
                    }
                }
                InputMode::Normal => {
                    // M47-6：Normal 模式 Esc 防御性切英文（比依赖模式边界可靠）。
                    // 仅捕获"按键前已是 Normal"的场景，文本输入模式按 Esc 返回
                    // 仍由下方模式边界统一恢复输入法，不在此重复触发。
                    if key.code == KeyCode::Esc {
                        ime_worker.force_english();
                        next_ime_force = std::time::Instant::now()
                            + std::time::Duration::from_millis(IME_PERIODIC_MS);
                    }
                    match handle_key(&mut state, &mut input, &mut msg, key, viewport_h) {
                        Outcome::Continue => {}
                        Outcome::ReopenDockerSelect => {
                            // DOCKER-UI-7：新进入容器列表时清旧驻留状态。
                            state.active_tab_mut().docker_dormant = None;
                            if let Some(ret) = state.active_tab_mut().docker_return.take() {
                                let mut st = docker_ui::DockerListState::new_with_mode(
                                    ret.mode,
                                    ret.containers,
                                );
                                // DOCKER-UI-15：会话内保留本次容器排序（不落盘）。
                                if let Some(spec) = ret.sort {
                                    docker_ui::sort_docker_containers(&mut st.containers, spec);
                                    st.sort = Some(spec);
                                }
                                st.cursor = ret.cursor;
                                st.clamp_cursor();
                                // DOCKER-PREVIEW-SYNC-2：返回容器列表时若预览仍开，
                                // 立即加载焦点容器详情，不回落显示物理目录条目预览。
                                if state.active_tab().view_mode
                                    && let Some(c) = st.selected()
                                {
                                    crate::app::docker_ui::spawn_container_detail_load(
                                        &mut state,
                                        c.name.clone(),
                                        c.source,
                                        st.clone(),
                                    );
                                }
                                mode = InputMode::DockerSelect(st);
                            }
                        }
                        Outcome::Quit => {
                            flush_session_visits(&state);
                            crate::session::save_session(&state);
                            cleanup_temp_opens(&mut state);
                            // M27-3：退出清理 PDF 视觉预览临时 PNG。
                            crate::pdf::cleanup_visual_temps();
                            return Ok(());
                        }
                        Outcome::EnterCommand => {
                            state.refresh_cmd_scores();
                            state.refresh_history_commands();
                            let comp = crate::app::exec::build_command_list_comp(&state, "");
                            mode = InputMode::Command {
                                input: String::new(),
                                hist_pos: None,
                                draft: String::new(),
                                comp: Some(comp),
                                ranked: crate::frecency::cmd_history_ranked(
                                    &state.cmd_history,
                                    CMD_RANKED_LIMIT,
                                ),
                                cmd_mark_pending: false,
                            };
                        }
                        Outcome::EnterExternalCommandLine => {
                            // M50-4：预填 `!`，用户可直接输入外部命令（无默认键位）。
                            state.refresh_cmd_scores();
                            state.refresh_history_commands();
                            let comp = crate::app::exec::build_command_list_comp(&state, "!");
                            mode = InputMode::Command {
                                input: "!".to_owned(),
                                hist_pos: None,
                                draft: String::new(),
                                comp: Some(comp),
                                ranked: crate::frecency::cmd_history_ranked(
                                    &state.cmd_history,
                                    CMD_RANKED_LIMIT,
                                ),
                                cmd_mark_pending: false,
                            };
                        }
                        Outcome::EnterSearch => {
                            // M34-3：origin 取焦点 pane 光标（右 pane Esc 恢复正确）。
                            let tab = state.active_tab();
                            let origin = match tab.focus {
                                crate::tab::Focus::Right => tab.right.cursor,
                                crate::tab::Focus::Left => tab.cursor,
                            };
                            mode = InputMode::Search {
                                input: String::new(),
                                origin,
                            };
                        }
                        Outcome::EnterFilter => {
                            mode = InputMode::Filter {
                                input: String::new(),
                            };
                        }
                        Outcome::EnterLiveFind => {
                            mode = InputMode::LiveFind {
                                normal: false,
                                focus_viewer: false,
                            };
                        }
                        Outcome::EnterViewerSearch => {
                            mode = InputMode::ViewerSearch {
                                input: String::new(),
                            };
                        }
                        Outcome::EnterSortDialog => {
                            // SORT-FIX-2：初始高亮/方向取自**焦点 pane** 的排序——
                            // 焦点右取 right.sort，左取 sort；显示与应用同源。
                            let tab = state.active_tab();
                            let cur_sort = tab.focused_sort();
                            let cur = cur_sort
                                .as_ref()
                                .and_then(|v| v.first().map(|s| s.field))
                                .unwrap_or(crate::tab::SortField::Name);
                            let cursor = SORT_FIELDS.iter().position(|f| f.3 == cur).unwrap_or(0);
                            let desc = cur_sort
                                .as_ref()
                                .and_then(|v| v.first().map(|s| s.desc))
                                .unwrap_or(false);
                            mode = InputMode::SortDialog { cursor, desc };
                        }
                        Outcome::ConfirmDelete(path, permanent, remote) => {
                            mode = InputMode::Confirm {
                                path,
                                permanent,
                                remote,
                                cursor: 0,
                                scroll: 0,
                            };
                        }
                        Outcome::ConfirmTagDelete => {
                            // M45-3d：v+d/x 选中项已加 tag，进入批量删除确认。
                            mode = InputMode::ConfirmTagDelete {
                                cursor: 0,
                                scroll: 0,
                            };
                        }
                        Outcome::FileInfo { path, text } => {
                            mode = InputMode::FileInfo { path, text };
                        }
                        Outcome::EnterFrecencyPreviewSearch => {
                            mode = InputMode::FrecencyPreviewSearch {
                                input: String::new(),
                            };
                        }
                        Outcome::ConfirmPaste => {
                            // M48-5：粘贴冲突 → 阻塞确认弹窗（与删除确认同风格）。
                            mode = InputMode::ConfirmPaste {
                                cursor: 0,
                                scroll: 0,
                            };
                        }
                        Outcome::RunUserCommand { cmd } => {
                            // M23-11：挂起 TUI，外部命令运行后恢复。
                            ratatui::restore();
                            let result = std::process::Command::new("sh")
                                .arg("-c")
                                .arg(&cmd)
                                .status();
                            terminal = ratatui::init();
                            crate::app::enable_mouse_capture(state.config.ui.mouse_capture);
                            msg = match result {
                                Ok(st) if st.success() => Some(format!("命令完成: {cmd}")),
                                Ok(st) => Some(format!("命令失败: {cmd}（退出码 {}）", st)),
                                Err(e) => Some(format!("命令执行失败: {e}")),
                            };
                        }
                        Outcome::OpenFrecencyPane { entries } => {
                            // M23-6：o → 焦点 pane 进入 Frecency 内嵌搜索。
                            // SA1-FOLLOWUP-1：新开面板清零全局多选标记。
                            state.frecency_tags.clear();
                            let tab = state.active_tab_mut();
                            tab.pane_frecency = Some(crate::tab::FrecencyPane {
                                sort_mode: crate::tab::FrecencySortMode::Frecency,
                                entries,
                                query: String::new(),
                                cursor: 0,
                                normal: false,
                                g_pending: None,
                                z_pending: false,
                                preview_zoom: false,
                                preview_metadata_only: false,
                                preview_focus: false,
                                preview_open: false,

                                preview_scroll: 0,
                                preview_query: None,
                                preview_match: 0,
                                d_pending: false,
                                y_pending: false,
                                y_count: None,
                                last_deleted: None,
                                r_pending: false,
                                last_keyword: None,
                                visual: None,
                                last_deleted_many: Vec::new(),

                                pending_confirm: None,
                                preview_visual: None,
                                preview_y_pending: false,
                                preview_last_path: None,
                                preview_debounce_since: None,
                            });
                        }
                        Outcome::EditFile { path } => {
                            // M23-10 / SA1-FOLLOWUP-1：e——新窗口优先（标题先行），
                            // 无复用器/失败回退挂起当前 pane $EDITOR，恢复后反馈。
                            let ui = state.config.ui.clone();
                            msg = edit_file_external(&path, &ui, &mut terminal);
                        }
                        Outcome::EnterShell => {
                            // M18-3/M18-4：shell 入口——按 [ui] 配置分流复用器
                            // 新窗口（不挂起）/ 当前 pane（挂起 TUI；state 全程未动）。
                            let ui = state.config.ui.clone();
                            let run_dir = state.active_tab().focus_base().to_path_buf();
                            msg = enter_shell_in_dir(&run_dir, &ui, &mut terminal);
                        }
                        Outcome::EnterShellIn { dir } => {
                            let ui = state.config.ui.clone();
                            msg = enter_shell_in_dir(&dir, &ui, &mut terminal);
                        }
                        Outcome::BatchRename { base, names } => {
                            // M13-6：TUI 挂起 → $EDITOR 编辑名单 → 应用 → 恢复。
                            ratatui::restore();
                            let result = batch_rename_flow(&mut state, &base, &names);
                            terminal = ratatui::init();
                            // FEAT-1：init 不含鼠标捕获，重新启用。
                            crate::app::enable_mouse_capture(state.config.ui.mouse_capture);
                            msg = match result {
                                Ok(m) => Some(m),
                                Err(e) => Some(e),
                            };
                        }
                        Outcome::EnterRename { path, input, pos } => {
                            // M21-E4：I/cc/A → 内联重命名模式。
                            mode = InputMode::Rename { path, input, pos };
                        }
                        Outcome::EnterReplace => {
                            // REPLACE-3：keymap `replace` → :replace 流程。
                            mode = crate::app::replace::mode_for(&state);
                        }
                    }
                }
                InputMode::PasteConflictRename { input, pos } => {
                    // PASTE-RENAME-1：内联人工命名（vifm 风格冲突 r）。
                    if key.kind == KeyEventKind::Press {
                        let mut chars: Vec<char> = input.chars().collect();
                        match key.code {
                            KeyCode::Enter => {
                                let name = input.clone();
                                *pos = 0;
                                if let Some(next) = crate::app::exec::apply_paste_rename_input(
                                    &mut state, &mut msg, &name,
                                ) {
                                    mode = next;
                                } else {
                                    mode = InputMode::Normal;
                                }
                            }
                            KeyCode::Esc => {
                                mode = InputMode::Normal;
                                cancel_paste_conflicts(&mut state, &mut msg);
                            }
                            KeyCode::Backspace if *pos > 0 => {
                                chars.remove(*pos - 1);
                                *pos -= 1;
                                *input = chars.into_iter().collect();
                            }
                            KeyCode::Delete if *pos < chars.len() => {
                                chars.remove(*pos);
                                *input = chars.into_iter().collect();
                            }
                            KeyCode::Left => *pos = pos.saturating_sub(1),
                            KeyCode::Right => *pos = (*pos + 1).min(chars.len()),
                            KeyCode::Home => *pos = 0,
                            KeyCode::End => *pos = chars.len(),
                            KeyCode::Char(c)
                                if key.modifiers.is_empty()
                                    || key.modifiers == KeyModifiers::SHIFT =>
                            {
                                chars.insert(*pos, c);
                                *pos += 1;
                                *input = chars.into_iter().collect();
                            }
                            _ => {}
                        }
                    }
                }
                InputMode::FileInfo { .. } => {
                    // M13-5：详情对话框——任意键关闭（同帮助覆盖层）。
                    mode = InputMode::Normal;
                }
                InputMode::Jobs { cursor } => {
                    // M13-8 → M24-9：j/k 选择、x 取消；M28-3：p 暂停/恢复、
                    // Enter 详情、Esc/q 关闭。
                    if key.kind == KeyEventKind::Press {
                        match jobs_menu_key(&mut state, cursor, key.code, &mut msg) {
                            JobsMenuOutcome::None => {}
                            JobsMenuOutcome::Close => mode = InputMode::Normal,
                            JobsMenuOutcome::OpenDetail => {
                                mode = InputMode::JobDetail { index: *cursor };
                            }
                        }
                    }
                }
                InputMode::JobDetail { index } => {
                    // M28-3：详情覆盖层——任意键返回 :jobs（Esc/q/Enter 语义一致）。
                    if key.kind == KeyEventKind::Press {
                        let _ = index;
                        mode = InputMode::Jobs { cursor: *index };
                    }
                }
                InputMode::Queue { cursor } => {
                    // M36-7：队列覆盖层——j/k 选择、x 取消条目、Esc 关闭。
                    if key.kind == KeyEventKind::Press {
                        match key.code {
                            KeyCode::Esc | KeyCode::Char('q') => mode = InputMode::Normal,
                            KeyCode::Char('j') | KeyCode::Down
                                if !state.transfer_queue.is_empty() =>
                            {
                                *cursor = (*cursor + 1).min(state.transfer_queue.len() - 1);
                            }
                            KeyCode::Char('k') | KeyCode::Up => {
                                *cursor = cursor.saturating_sub(1);
                            }
                            KeyCode::Char('p') if *cursor < state.transfer_queue.len() => {
                                // M91-4：暂停/恢复切换。
                                let e = &mut state.transfer_queue[*cursor];
                                e.state = if e.state == crate::state::TransferState::Paused {
                                    crate::state::TransferState::Pending
                                } else {
                                    crate::state::TransferState::Paused
                                };
                            }
                            KeyCode::Char('r') if *cursor < state.transfer_queue.len() => {
                                // M91-4：失败项重试（清空错误、回到 Pending）。
                                let e = &mut state.transfer_queue[*cursor];
                                if e.state == crate::state::TransferState::Failed {
                                    e.state = crate::state::TransferState::Pending;
                                    e.retries += 1;
                                    e.error = None;
                                    e.transferred = 0;
                                }
                            }
                            KeyCode::Char('x') if *cursor < state.transfer_queue.len() => {
                                // M91-4：取消标记留在队列可见，直到用户清理。
                                state.transfer_queue[*cursor].state =
                                    crate::state::TransferState::Cancelled;
                                *cursor = cursor.saturating_sub(1);
                            }
                            _ => {}
                        }
                    }
                }
                InputMode::TutorListSearch { input, cursor } => {
                    if key.kind == KeyEventKind::Press {
                        if matches!(key.code, KeyCode::Up | KeyCode::Down) {
                            let len = crate::tutor::builtin_modules()
                                .iter()
                                .filter(|m| {
                                    let q = input.to_lowercase();
                                    m.id.to_lowercase().contains(&q)
                                        || m.name.to_lowercase().contains(&q)
                                })
                                .count();
                            *cursor = if key.code == KeyCode::Up {
                                cursor.saturating_sub(1)
                            } else {
                                (*cursor + 1).min(len.saturating_sub(1))
                            };
                        } else {
                            match command_input(input, key) {
                                CmdInput::Submit => {
                                    let q = input.trim().to_owned();
                                    mode = InputMode::TutorList {
                                        cursor: *cursor,
                                        search: (!q.is_empty()).then_some(q),
                                    };
                                }
                                CmdInput::Cancel => {
                                    mode = InputMode::TutorList {
                                        cursor: *cursor,
                                        search: None,
                                    };
                                }
                                CmdInput::Continue => {
                                    // M56-5：键入即过滤；游标随可见项收缩。
                                    let len = crate::tutor::builtin_modules()
                                        .iter()
                                        .filter(|m| {
                                            let q = input.to_lowercase();
                                            m.id.to_lowercase().contains(&q)
                                                || m.name.to_lowercase().contains(&q)
                                        })
                                        .count();
                                    *cursor = (*cursor).min(len.saturating_sub(1));
                                }
                            }
                        }
                    }
                }
                InputMode::TutorResetConfirm {
                    module_id,
                    from_list,
                } => {
                    if key.kind == KeyEventKind::Press {
                        if matches!(
                            key.code,
                            KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter
                        ) {
                            let id = module_id.clone();
                            let progress =
                                crate::tutor::reset_module(crate::tutor::load_progress(), &id);
                            state.tutor_progress = progress.clone();
                            if let Err(e) = crate::tutor::save_progress_to(
                                &crate::tutor::tutor_progress_path(),
                                &progress,
                            ) {
                                msg = Some(format!("tutor 重置保存失败: {e}"));
                            }
                            if let Some(module) = crate::tutor::module_by_id(&id) {
                                state.tutor = Some(crate::tutor::TutorSession {
                                    module,
                                    idx: 0,
                                    marks: Vec::new(),
                                    done: false,
                                    review: false,
                                });
                                enter_tutor_sandbox(&mut state);
                            }
                            mode = InputMode::Normal;
                        } else {
                            mode = if *from_list {
                                InputMode::TutorList {
                                    cursor: 0,
                                    search: None,
                                }
                            } else {
                                InputMode::Normal
                            };
                            msg = Some("已取消重置（未进入该模块）".to_owned());
                        }
                    }
                }
                InputMode::TutorList { cursor, search } => {
                    // M42-1：向导模式模块列表——j/k 选择、Enter/l 进入、
                    // Esc/q 关闭（覆盖层独立于当前目录/位置）。
                    if key.kind == KeyEventKind::Press {
                        // M48-10：键位作用于过滤后的模块列表。
                        let visible: Vec<_> = crate::tutor::builtin_modules()
                            .into_iter()
                            .filter(|m| {
                                search.as_ref().is_none_or(|q| {
                                    let q = q.to_lowercase();
                                    m.id.to_lowercase().contains(&q)
                                        || m.name.to_lowercase().contains(&q)
                                })
                            })
                            .collect();
                        if *cursor >= visible.len() && !visible.is_empty() {
                            *cursor = visible.len() - 1;
                        }
                        match tutor_list_key(cursor, visible.len(), key.code) {
                            TutorListOutcome::None => {}
                            TutorListOutcome::Close => mode = InputMode::Normal,
                            TutorListOutcome::Search => {
                                mode = InputMode::TutorListSearch {
                                    input: search.clone().unwrap_or_default(),
                                    cursor: *cursor,
                                };
                            }
                            TutorListOutcome::Reset(i) => {
                                // M48-10：d 执行对应模块 reset 并刷新进度显示。
                                let id = visible[i].id.clone();
                                let progress =
                                    crate::tutor::reset_module(crate::tutor::load_progress(), &id);
                                state.tutor_progress = progress.clone();
                                if let Err(e) = crate::tutor::save_progress_to(
                                    &crate::tutor::tutor_progress_path(),
                                    &progress,
                                ) {
                                    msg = Some(format!("tutor reset 保存失败: {e}"));
                                } else {
                                    msg = Some(format!("tutor: 已重置 {id}"));
                                }
                            }
                            TutorListOutcome::Enter(i) => {
                                // M42-2/M48-10：有记录模块只显示错题条目。
                                let base = visible[i].clone();
                                let progress = crate::tutor::load_progress();
                                if tutor_module_is_complete(&progress, &base) {
                                    // M56-8：已 100% → 先确认重置，取消则不进入。
                                    mode = InputMode::TutorResetConfirm {
                                        module_id: base.id.clone(),
                                        from_list: true,
                                    };
                                } else {
                                    let (module, review) = match crate::tutor::pending_items(
                                        &progress,
                                        &base.id,
                                        &base.items,
                                    ) {
                                        Some(items) => (
                                            crate::tutor::TutorModule {
                                                items,
                                                ..base.clone()
                                            },
                                            true,
                                        ),
                                        None => (base, false),
                                    };
                                    state.tutor = Some(crate::tutor::TutorSession {
                                        module,
                                        idx: 0,
                                        marks: Vec::new(),
                                        done: false,
                                        review,
                                    });
                                    enter_tutor_sandbox(&mut state);
                                    // M45-8a：进入会话必须退出列表覆盖层，否则
                                    // render 先匹配 TutorList 全屏渲染，底部 Panel
                                    // 永不可见（用户实测 l/Enter 后列表不消失）。
                                    mode = InputMode::Normal;
                                }
                            }
                        }
                    }
                }
                InputMode::ArchiveDialog {
                    input,
                    target_side,
                    target_dir,
                    field,
                    format_idx,
                    checksum_idx,
                } => {
                    // M25-4：Tab/↑↓ 切字段、←→/空格 换值、名称字段直接输入、
                    // Enter 执行、Esc 取消。
                    if key.kind == KeyEventKind::Press {
                        match handle_archive_dialog_key(
                            &mut state,
                            input,
                            *target_side,
                            target_dir.clone(),
                            field,
                            format_idx,
                            checksum_idx,
                            key.code,
                            &mut msg,
                        ) {
                            ArchiveDialogOutcome::None => {}
                            ArchiveDialogOutcome::Close => mode = InputMode::Normal,
                            ArchiveDialogOutcome::Exec {
                                op,
                                names,
                                target,
                                base,
                            } => {
                                // M26-1：对话框确认 → 后台线程创建归档
                                // （完成回包入撤销栈，:jobs 可见可取消）。
                                mode = InputMode::Normal;
                                if let Some(e) = spawn_job_from_plan(
                                    &mut state, &job_tx, &op, &names, &target, &base, None,
                                ) {
                                    msg = Some(e);
                                }
                            }
                        }
                    }
                }
                InputMode::SortDialog { cursor, desc } => {
                    // M18-1：排序对话框——字母直接应用；空格换向；回车应用。
                    if key.kind == KeyEventKind::Press {
                        match handle_sort_dialog_key(&mut state, key, cursor, desc, &mut msg) {
                            SortDialogOutcome::None => {}
                            SortDialogOutcome::Close => mode = InputMode::Normal,
                            SortDialogOutcome::Apply(spec) => {
                                let cfg = state.config.clone();
                                state.active_tab_mut().apply_sort_focused(vec![spec], cfg);
                                mode = InputMode::Normal;
                                msg = Some(format!(
                                    "已排序: {} {}",
                                    spec.field.label(),
                                    if spec.desc { "desc" } else { "asc" }
                                ));
                            }
                        }
                    }
                }
                InputMode::DockerSortDialog { cursor, desc, list } => {
                    // DOCKER-UI-14：容器排序对话框——取消原样恢复列表；应用写回
                    // DockerListState（搜索/过滤/操作后保持）。
                    if key.kind == KeyEventKind::Press {
                        match handle_docker_sort_dialog_key(key, cursor, desc) {
                            DockerSortDialogOutcome::None => {}
                            DockerSortDialogOutcome::Close => {
                                let st = list.clone();
                                mode = InputMode::DockerSelect(st);
                                msg = None;
                            }
                            DockerSortDialogOutcome::Apply(spec) => {
                                let mut st = list.clone();
                                st.apply_sort(spec, viewport_h.saturating_sub(1).max(1) as usize);
                                mode = InputMode::DockerSelect(st);
                                msg = Some(format!(
                                    "已排序: {} {}",
                                    spec.field.label(),
                                    if spec.desc { "desc" } else { "asc" }
                                ));
                            }
                        }
                    }
                }
                InputMode::ViewerSearch {
                    input: search_input,
                } => {
                    // M17 VIEW-1 + V5-2/V5-3：输入期即时过滤/高亮，n/N 跳匹配，
                    // Enter 提交定位，Esc 取消。
                    match viewer_search_input_key(&mut state, search_input, key, &mut input.count) {
                        CmdInput::Continue => {}
                        CmdInput::Cancel => {
                            // M121：Esc 退出搜索，清除查询以恢复滚动位置显示。
                            if let Some(v) = state.active_tab_mut().viewer.as_mut() {
                                v.query = None;
                                v.match_line = 0;
                            }
                            mode = InputMode::Normal;
                        }
                        CmdInput::Submit => {
                            let query = std::mem::take(search_input);
                            mode = InputMode::Normal;
                            let query = query.trim().to_owned();
                            if let Some(lines) = state.markdown_viewer_lines() {
                                state
                                    .active_tab_mut()
                                    .viewer_search_commit_lines(&query, &lines);
                            } else {
                                state.active_tab_mut().viewer_search_commit(&query);
                            }
                        }
                    }
                }
                InputMode::HistoryMenu { cursor, d_pending } => {
                    // M16 NAV-2 / FIX-1222 / FIX-1222-6：历史菜单——按焦点 pane
                    // 历史操作；`dd` 需两次按键，单按 `d` 只提示不删除。
                    if history_menu_key(&mut state, cursor, d_pending, key, &mut msg) {
                        mode = InputMode::Normal;
                    }
                }
                InputMode::ContextMenu { cursor, .. } => {
                    // FEAT-3：右键菜单——j/k 移动、Enter 执行、Esc/q 关闭。
                    if key.kind == KeyEventKind::Press {
                        match key.code {
                            KeyCode::Esc | KeyCode::Char('q') => mode = InputMode::Normal,
                            KeyCode::Down | KeyCode::Char('j') => {
                                *cursor = (*cursor + 1).min(CONTEXT_MENU.len() - 1);
                            }
                            KeyCode::Up | KeyCode::Char('k') => {
                                *cursor = cursor.saturating_sub(1);
                            }
                            KeyCode::Enter | KeyCode::Char('l') => {
                                let action = *cursor;
                                mode = InputMode::Normal;
                                match run_context_menu_action(&mut state, action, &mut msg) {
                                    ContextMenuOutcome::Close => {}
                                    ContextMenuOutcome::Info { path, text } => {
                                        mode = InputMode::FileInfo { path, text };
                                    }
                                    ContextMenuOutcome::Delete { path } => {
                                        mode = InputMode::Confirm {
                                            path,
                                            permanent: false,
                                            remote: None,
                                            cursor: 0,
                                            scroll: 0,
                                        };
                                    }
                                    ContextMenuOutcome::RenamePrefill { line } => {
                                        mode = InputMode::Command {
                                            input: line,
                                            hist_pos: None,
                                            draft: String::new(),
                                            comp: None,
                                            ranked: crate::frecency::cmd_history_ranked(
                                                &state.cmd_history,
                                                CMD_RANKED_LIMIT,
                                            ),
                                            cmd_mark_pending: false,
                                        };
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
                InputMode::OpenMenu { cursor, items } => {
                    // UX-FIX-1218：`:file` 打开方式菜单——j/k 移动、Enter 执行、Esc/q 关闭。
                    if key.kind == KeyEventKind::Press {
                        match key.code {
                            KeyCode::Esc | KeyCode::Char('q') => mode = InputMode::Normal,
                            KeyCode::Down | KeyCode::Char('j') => {
                                if !items.is_empty() {
                                    *cursor = (*cursor + 1).min(items.len() - 1);
                                }
                            }
                            KeyCode::Up | KeyCode::Char('k') => {
                                *cursor = cursor.saturating_sub(1);
                            }
                            KeyCode::Enter | KeyCode::Char('l') => {
                                let picked = items.get(*cursor).map(|e| e.name.clone());
                                mode = InputMode::Normal;
                                if let Some(name) = picked
                                    && let Err(e) = crate::app::exec::execute_open_menu_choice(
                                        &mut state, &mut msg, &name,
                                    )
                                {
                                    msg = Some(e);
                                }
                            }
                            _ => {}
                        }
                    }
                }
                InputMode::TrashMenu { cursor, items } => {
                    // M13-10：暂存区菜单——j/k 移动、Enter 恢复、Esc 关闭。
                    if key.kind == KeyEventKind::Press {
                        match key.code {
                            KeyCode::Esc => mode = InputMode::Normal,
                            KeyCode::Down | KeyCode::Char('j') => {
                                *cursor = cursor.saturating_add(1);
                            }
                            KeyCode::Up | KeyCode::Char('k') => {
                                *cursor = cursor.saturating_sub(1);
                            }
                            KeyCode::Enter => {
                                let entry = items.get(*cursor).cloned();
                                let snapshot = items.clone();
                                let cur = *cursor;
                                mode = InputMode::Normal;
                                match entry {
                                    Some(e) => match crate::ops::restore_from_trash(&e) {
                                        Ok(orig) => {
                                            msg = Some(format!("已恢复: {}", orig.display()));
                                            let cfg = state.config.clone();
                                            if let Some(tab) = state.tabs.get_mut(state.active) {
                                                let _ = tab.refresh(cfg);
                                            }
                                            let rest: Vec<crate::ops::TrashEntry> = snapshot
                                                .into_iter()
                                                .filter(|it| it.staged != e.staged)
                                                .collect();
                                            let new_cursor = rest
                                                .len()
                                                .saturating_sub(1)
                                                .min(cur.saturating_sub(1));
                                            mode = InputMode::TrashMenu {
                                                cursor: new_cursor,
                                                items: rest,
                                            };
                                        }
                                        Err(err) => msg = Some(format!("恢复失败: {err}")),
                                    },
                                    None => msg = Some("暂存区: 无选定条目".to_owned()),
                                }
                            }
                            _ => {}
                        }
                    }
                }
                InputMode::JumpSelect {
                    input,
                    cursor,
                    entries,
                    kind: _,
                    normal,
                    g_pending,
                } => {
                    // M8-12：选择器按键——输入筛选、j/k 移动、Enter 选定、Esc 取消。
                    // M21-E8：双段（搜索/Normal）+ Vim 操作（j/k/gg/G/l），经
                    // jump_key 可测抽取；Select/Close 由 run 循环消费。
                    let visible_len = filter_jump(entries, input).len();
                    match jump_key(normal, g_pending, input, cursor, visible_len, &key) {
                        JumpKey::Continue => {}
                        JumpKey::Close => {
                            mode = InputMode::Normal;
                            msg = None;
                        }
                        JumpKey::Select => {
                            let query = std::mem::take(input);
                            let visible = filter_jump(entries, &query);
                            let picked = visible.get(*cursor).cloned();
                            mode = InputMode::Normal;
                            match picked {
                                Some(entry) => match jump_to(&mut state, &entry) {
                                    Ok(m) => msg = Some(m),
                                    Err(e) => msg = Some(e),
                                },
                                None => msg = Some("跳转: 无选定条目".to_owned()),
                            }
                        }
                    }
                }
            } // match &mut mode
        } else if let Some(Event::Mouse(mouse)) = key_ev {
            // FEAT-1：鼠标事件（单击聚焦/再击打开/滚轮滚动）。
            // FEAT-3：右键聚焦条目并弹出上下文菜单；菜单内点击执行、外部关闭。
            let size = terminal.size()?;
            let area = ratatui::layout::Rect::new(0, 0, size.width, size.height);
            if docker_dormant_mouse(&mut state, &mut mode, &mouse, area) {
                // DOCKER-UI-7：锚定栏覆盖层消费鼠标（左键聚焦并恢复容器列表）。
            } else if let InputMode::ContextMenu { anchor, .. } = &mut mode {
                let anchor = *anchor;
                if let Some(action) = context_menu_hit(area, anchor, mouse.column, mouse.row)
                    && mouse.kind == MouseEventKind::Down(MouseButton::Left)
                {
                    mode = InputMode::Normal;
                    match run_context_menu_action(&mut state, action, &mut msg) {
                        ContextMenuOutcome::Close => {}
                        ContextMenuOutcome::Info { path, text } => {
                            mode = InputMode::FileInfo { path, text };
                        }
                        ContextMenuOutcome::Delete { path } => {
                            mode = InputMode::Confirm {
                                path,
                                permanent: false,
                                remote: None,
                                cursor: 0,
                                scroll: 0,
                            };
                        }
                        ContextMenuOutcome::RenamePrefill { line } => {
                            mode = InputMode::Command {
                                input: line,
                                hist_pos: None,
                                draft: String::new(),
                                comp: None,
                                ranked: crate::frecency::cmd_history_ranked(
                                    &state.cmd_history,
                                    CMD_RANKED_LIMIT,
                                ),
                                cmd_mark_pending: false,
                            };
                        }
                    }
                } else if mouse.kind == MouseEventKind::Down(MouseButton::Left)
                    || mouse.kind == MouseEventKind::Down(MouseButton::Right)
                {
                    // 点击菜单外 → 关闭（无副作用）。
                    mode = InputMode::Normal;
                }
            } else if matches!(mode, InputMode::JumpSelect { .. })
                && mouse.kind == MouseEventKind::Down(MouseButton::Left)
            {
                // M45-5b：`o`/`:j`/`:J` 选择器支持鼠标点击选中（此前非
                // Normal 模式鼠标直接落到 handle_mouse 被忽略）。列表段
                // 命中项 → 跳转并关闭，与 Enter 同源；点空白/标题无副作用。
                if let Some(idx) =
                    crate::app::render::jump_click_index(area, mouse.column, mouse.row)
                    && let InputMode::JumpSelect { input, entries, .. } = &mode
                    && let Some(entry) = filter_jump(entries, input).get(idx).cloned()
                {
                    mode = InputMode::Normal;
                    match jump_to(&mut state, &entry) {
                        Ok(m) => msg = Some(m),
                        Err(e) => msg = Some(e),
                    }
                }
            } else if let InputMode::RemoteForm { form, .. } = &mut mode
                && mouse.kind == MouseEventKind::Down(MouseButton::Left)
            {
                // REMOTE-UX-9：点击输入区激活焦点并进入 Insert，点击保存目标切换勾选。
                if let Some(hit) =
                    crate::app::form::form_hit(area, &form.form, mouse.column, mouse.row)
                {
                    match hit {
                        crate::app::form::FormMouseHit::Input(idx) => form.form.focus_input(idx),
                        crate::app::form::FormMouseHit::Toggle(idx) => form.form.toggle(idx),
                    }
                }
            } else if matches!(mode, InputMode::OpenMenu { .. }) {
                // UX-FIX-1218：打开方式菜单覆盖层消费鼠标，不穿透到底层列表。
            } else if mouse.kind == MouseEventKind::Down(MouseButton::Right)
                && matches!(mode, InputMode::Normal)
            {
                // RCLICK-UX：右键条目行先聚焦命中栏与条目，再在指针处打开
                // 菜单（左右栏一致；`..` 行/空白区/预览区无菜单）。
                if let Some(anchor) = right_click_context_menu(&mut state, &mouse, area) {
                    mode = InputMode::ContextMenu { cursor: 0, anchor };
                }
            } else {
                let mouse_outcome = handle_mouse(&mut state, &mode, &mouse, &mut msg, area);
                match mouse_outcome {
                    crate::app::keys::MouseOutcome::ExitLiveFind => {
                        // FIX-SA1-1：鼠标再次单击已聚焦结果行执行跳转后退出搜索视图。
                        if let Some(lf) = state.live_find.take() {
                            lf.stop.store(true, std::sync::atomic::Ordering::Relaxed);
                        }
                        mode = InputMode::Normal;
                    }
                    crate::app::keys::MouseOutcome::EnterLiveFindPreview => {
                        // SINGLE-SEARCH-1：单栏 :grep 再次单击已聚焦行 → 全宽预览并聚焦。
                        if let InputMode::LiveFind { focus_viewer, .. } = &mut mode {
                            *focus_viewer = true;
                        }
                    }
                    crate::app::keys::MouseOutcome::SwitchTab(idx) => {
                        // FIX-GREP-PERF-2：切标签不销毁后台搜索，由下方统一钩子暂存/恢复。
                        state.goto_tab(idx);
                    }
                    crate::app::keys::MouseOutcome::ScrollMessages(delta) => {
                        if let InputMode::MessagesView { scroll, .. } = &mut mode {
                            if delta < 0 {
                                *scroll = scroll.saturating_sub(delta.unsigned_abs() as usize);
                            } else {
                                *scroll = (*scroll + delta as usize)
                                    .min(state.messages.len().saturating_sub(1));
                            }
                        }
                    }
                    crate::app::keys::MouseOutcome::Continue => {}
                }
            }
        } // if event::poll && let Event::Key
        // FIX-GREP-PERF-2：任意路径切标签后统一暂存旧标签搜索视图、恢复目标标签搜索视图。
        sync_live_find_across_tab_switch(&mut state, active_before, &mut mode);
        // DOCKER-UI-7：焦点经 Tab/Space（或鼠标/标签切换）回到锚定栏时恢复容器列表。
        restore_docker_dormant_if_focused(&mut state, &mut mode);
        // PENDING-KEYS：按键处理后再投影一次——触发/丢弃后归 None，下一帧
        // 立即更新，不必等下一次按键。
        state.pending_keys = pending_keys_label(&state, &input, &mode);
        // REPLACE-2：从搜索结果视图进入的命令模式结束后回流——回结果列表，
        // 或（命令改变了目录/标签）退出搜索视图。其余情形原样不变。
        mode = crate::app::replace::settle_after_command(&mut state, mode);
        let ime_is_editable =
            ime_editable_mode_for(&mode, state.config.ui.command_mode_force_ascii);
        // CMD-EXT-1：命令模式强制英文时，进入边界额外发一次幂等 force_english
        // （不覆盖 saved），确保即使此前不是 Normal 态也切到英文；工具不可用
        // 时 ImeManager 静默降级。
        if state.config.ui.command_mode_force_ascii
            && matches!(mode, InputMode::Command { .. })
            && !ime_was_command
        {
            ime_worker.force_english();
        }
        ime_was_command = matches!(mode, InputMode::Command { .. });
        if ime_is_editable != ime_was_editable {
            if ime_is_editable {
                ime_worker.enter_editable();
            } else {
                ime_worker.enter_normal();
            }
            ime_was_editable = ime_is_editable;
        }
    } // loop
} // fn run

#[cfg(test)]
mod tests;
