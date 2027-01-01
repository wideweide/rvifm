use super::*;

/// M47-9：列表项左侧留白（对齐 vifm 的栏内间距观感）。前导空白属于列表项
/// 本身，整行高亮（List highlight_style / 右栏 item 级 REVERSED）自然覆盖它，
/// 不留彩色断层。
pub(crate) const LIST_LEADING_BLANK: &str = " ";

/// FEAT-3 / RCLICK-UX：菜单浮窗矩形——34 宽、高随条目数（含边框）；以右键指针
/// 位置为锚点（左上角对齐指针单元格），右侧/底部放不下时向左/上钳制。
/// OV-3/OV-6：渲染与鼠标命中共用本函数，锚点存于 `InputMode::ContextMenu`。
pub(crate) fn context_menu_rect(
    area: ratatui::layout::Rect,
    anchor: (u16, u16),
) -> ratatui::layout::Rect {
    use ratatui::layout::Rect;
    let w = 34u16.min(area.width);
    let h = ((CONTEXT_MENU.len() as u16) + 2).min(area.height);
    let max_x = area.x + area.width.saturating_sub(w);
    let max_y = area.y + area.height.saturating_sub(h);
    Rect {
        x: anchor.0.clamp(area.x, max_x),
        y: anchor.1.clamp(area.y, max_y),
        width: w,
        height: h,
    }
}

/// FEAT-3 / RCLICK-UX：菜单内鼠标命中项（边框内区域）；渲染与命中几何同源。
pub(crate) fn context_menu_hit(
    area: ratatui::layout::Rect,
    anchor: (u16, u16),
    column: u16,
    row: u16,
) -> Option<usize> {
    let popup = context_menu_rect(area, anchor);
    let inside = column > popup.x
        && column < popup.x + popup.width.saturating_sub(1)
        && row > popup.y
        && row < popup.y + popup.height.saturating_sub(1);
    if !inside {
        return None;
    }
    let idx = (row - popup.y - 1) as usize;
    (idx < CONTEXT_MENU.len()).then_some(idx)
}

/// UX-FIX-1218：`:file` 打开方式菜单浮窗矩形——宽 50、高随条目数（含边框）居中。
pub(crate) fn open_menu_rect(area: ratatui::layout::Rect, len: usize) -> ratatui::layout::Rect {
    use ratatui::layout::Rect;
    let w = 50u16.min(area.width);
    let h = ((len as u16) + 2).max(3).min(area.height);
    Rect {
        x: area.x + area.width.saturating_sub(w) / 2,
        y: area.y + area.height.saturating_sub(h) / 2,
        width: w,
        height: h,
    }
}

/// SORT-UI：排序弹窗底部两行提示（文案由用户固定，勿改）。
pub(crate) const SORT_HINT_NAV: &str = "j/k/↑/↓=导航  space=切换升降序  enter=应用排序";
pub(crate) const SORT_HINT_KEYS: &str = "首字母直接应用排序，小写升序，大写降序";

/// SORT-UI：排序弹窗矩形——居中、不遮双栏；宽容纳两行提示，高容纳 4 字段
/// + 1 空行 + 2 行提示 + 上下边框。
pub(crate) fn sort_dialog_rect(area: ratatui::layout::Rect) -> ratatui::layout::Rect {
    use ratatui::layout::Rect;
    let w = 50u16.min(area.width);
    let h = 9u16.min(area.height);
    Rect {
        x: area.x + area.width.saturating_sub(w) / 2,
        y: area.y + area.height.saturating_sub(h) / 2,
        width: w,
        height: h,
    }
}

/// M21-F1：整体几何——标签栏 1 行 + 主区 + 状态栏 1 行。M39-6：主区按
/// `[ui] layout`——Single = 左全宽（右零宽）；PreviewBottom 且 view 模式 =
/// 上下半分（列表上半、查看器下半经 `viewer_rect`）；其余左右半分。
/// 渲染与鼠标命中测试共用同一推导，避免两处几何漂移。
pub(crate) fn pane_layout(
    area: ratatui::layout::Rect,
    layout: crate::config::LayoutMode,
    viewing: bool,
) -> [ratatui::layout::Rect; 4] {
    let [tab_bar, main, status] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(area);
    let (left, right) = match (layout, viewing) {
        (crate::config::LayoutMode::Single, _) => (
            main,
            ratatui::layout::Rect {
                x: main.x + main.width,
                y: main.y,
                width: 0,
                height: main.height,
            },
        ),
        (crate::config::LayoutMode::PreviewBottom, true) => {
            let [top, _bottom] =
                Layout::vertical([Constraint::Ratio(1, 2), Constraint::Ratio(1, 2)]).areas(main);
            let [l, _gap, r] = Layout::horizontal([
                Constraint::Ratio(1, 2),
                Constraint::Length(1),
                Constraint::Ratio(1, 2),
            ])
            .areas(top);
            (l, r)
        }
        _ => {
            let [l, _gap, r] = Layout::horizontal([
                Constraint::Ratio(1, 2),
                Constraint::Length(1),
                Constraint::Ratio(1, 2),
            ])
            .areas(main);
            (l, r)
        }
    };
    [tab_bar, left, right, status]
}

/// M52-1：frecency 专用「预览区位置」语义。默认 `fixed_side=false` → 焦点栏
/// 搜索/列表、对侧预览；显式 `true` 时预览恒在右栏。`:view` 不走本函数（恒对侧）。
/// 返回 (列表区, 预览区)，几何与 `pane_layout(Dual)` 同源。
pub(crate) fn preview_layout_areas(
    area: ratatui::layout::Rect,
    focus: crate::tab::Focus,
    fixed_side: bool,
) -> (ratatui::layout::Rect, ratatui::layout::Rect) {
    let [_, left, right, _] = pane_layout(area, crate::config::LayoutMode::Dual, false);
    if fixed_side || focus == crate::tab::Focus::Left {
        (left, right)
    } else {
        (right, left)
    }
}

/// SINGLE-SEARCH-1：搜索视图（frecency / live_find）共享几何。
/// `LayoutMode::Single` 下预览关 = 全宽列表、预览开 = 全宽预览（列表零宽），
/// 与目录列表 `single_viewer` 同源；其余布局沿用 `preview_layout_areas` 零变化。
/// 渲染、鼠标点击与滚轮命中测试共用本函数，避免几何漂移。
pub(crate) fn search_layout_areas(
    area: ratatui::layout::Rect,
    layout: crate::config::LayoutMode,
    focus: crate::tab::Focus,
    fixed_side: bool,
    preview_active: bool,
) -> (ratatui::layout::Rect, ratatui::layout::Rect) {
    if layout == crate::config::LayoutMode::Single {
        let [_, main, _] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .areas(area);
        let empty = ratatui::layout::Rect {
            x: main.x + main.width,
            y: main.y,
            width: 0,
            height: main.height,
        };
        return if preview_active {
            (empty, main)
        } else {
            (main, empty)
        };
    }
    preview_layout_areas(area, focus, fixed_side)
}

/// M39-6 / M46-1：view 模式查看器占位（Single = 全宽主区 / PreviewBottom =
/// 主区下半；Dual/PreviewRight 经 pane 分派，返回 None）。参数 `main` 必须是
/// `pane_layout` 产出的主区（左右 pane 的并集），与列表区同源——避免再用
/// 整帧重算导致查看器与（被 tutor 面板收缩后的）pane 几何错位、图片外溢。
pub(crate) fn viewer_rect(
    main: ratatui::layout::Rect,
    layout: crate::config::LayoutMode,
    viewing: bool,
) -> Option<ratatui::layout::Rect> {
    if !viewing {
        return None;
    }
    match layout {
        crate::config::LayoutMode::Single => Some(main),
        crate::config::LayoutMode::PreviewBottom => {
            let [_top, bottom] =
                Layout::vertical([Constraint::Ratio(1, 2), Constraint::Ratio(1, 2)]).areas(main);
            Some(bottom)
        }
        _ => None,
    }
}

/// M39-6：pane 是否被查看器覆盖（命中测试守卫）——Single 全覆盖；
/// Dual 非焦点侧（M34-4 对侧预览）；PreviewRight 右侧；PreviewBottom
/// 两 pane 可见（下半为查看器，不在 pane 区域内）。
pub(crate) fn pane_covered_by_viewer(
    layout: crate::config::LayoutMode,
    viewing: bool,
    focus: crate::tab::Focus,
    pane: crate::tab::Focus,
) -> bool {
    if !viewing {
        return false;
    }
    match layout {
        crate::config::LayoutMode::Single => true,
        crate::config::LayoutMode::PreviewRight => pane == crate::tab::Focus::Right,
        crate::config::LayoutMode::PreviewBottom => false,
        crate::config::LayoutMode::Dual => pane != focus,
    }
}

/// M45-1c：标签样式——激活标签灰白底反色字（与 pane 路径色 `TopLineSel` 解耦，
/// 不再使用 accent 色），非激活标签深灰底浅色字。borders 模式保留原 REVERSED
/// 语义（M27-2）。纯函数便于测试（不读全局主题）。
pub(crate) fn tab_label_style(active: bool, borders: bool) -> Style {
    if borders {
        return if active {
            Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD)
        } else {
            Style::new()
        };
    }
    if active {
        Style::new()
            .bg(Color::White)
            .fg(Color::Black)
            .add_modifier(Modifier::BOLD)
    } else {
        // M81：非焦点标签无背景色，文字统一白色。
        Style::new().fg(Color::White)
    }
}

/// TAB-UX-1：单个标签显示名——具名显示 `:tabname`；未命名显示焦点目录短路径
/// （basename，多个标签同名时升级为 `parent/basename` 消歧，超长截断）。
pub(crate) fn tab_display_name(state: &AppState, idx: usize) -> String {
    let t = &state.tabs[idx];
    if let Some(name) = &t.name {
        return name.clone();
    }
    let focused_path = |tab: &crate::tab::Tab| -> String {
        match tab.focused_location() {
            crate::tab::Location::Physical(p) => p.to_string_lossy().replace('\\', "/"),
            other => other.display_path().replace('\\', "/"),
        }
    };
    fn base(s: &str) -> &str {
        s.trim_end_matches('/').rsplit('/').next().unwrap_or(s)
    }
    let path = focused_path(t);
    let leaf = base(&path);
    let dup =
        state.tabs.iter().enumerate().any(|(i, other)| {
            i != idx && other.name.is_none() && base(&focused_path(other)) == leaf
        });
    let shown = if dup {
        path.rsplit_once('/')
            .map(|(parent, name)| {
                let p = base(parent);
                if p.is_empty() || p == "/" {
                    name.to_owned()
                } else {
                    format!("{p}/{name}")
                }
            })
            .unwrap_or_else(|| leaf.to_owned())
    } else {
        leaf.to_owned()
    };
    clip_name(&shown, 24)
}

/// M45-1b：标签栏文本与可见窗口——render 与鼠标命中共用（同源，避免分叉）。
/// 返回 (labels, visible)；宽按字符数近似，CJK 全宽忽略（SIMPLIFIED，同 M39-6）。
pub(crate) fn tab_bar_labels_and_visible(
    state: &AppState,
    width: u16,
) -> (Vec<String>, Vec<usize>) {
    let labels: Vec<String> = (0..state.tabs.len())
        .map(|idx| format!("[{}:{}] ", idx + 1, tab_display_name(state, idx)))
        .collect();
    let widths: Vec<usize> = labels.iter().map(|l| l.chars().count()).collect();
    let total: usize = widths.iter().sum();
    let budget = width as usize;
    let mut visible: Vec<usize> = (0..labels.len()).collect();
    if total > budget && !labels.is_empty() {
        // 溢出：自活动标签向两侧交替扩展，直至预算用尽。
        let active = state.active;
        visible.clear();
        let mut used = 0usize;
        let mut lo = active.min(labels.len().saturating_sub(1));
        let mut hi = lo;
        // 活动标签必须可见（自身超宽时独占——后续条目截断由渲染层裁剪）。
        used += widths[active];
        let mut push_left = lo > 0;
        let mut push_right = hi + 1 < labels.len();
        while used < budget && (push_left || push_right) {
            if push_right {
                hi += 1;
                used += widths[hi];
                push_right = hi + 1 < labels.len();
            }
            if used < budget && push_left {
                lo = lo.saturating_sub(1);
                used += widths[lo];
                push_left = lo > 0;
            }
            if !push_left && !push_right {
                break;
            }
        }
        visible = (lo..=hi).collect();
    }
    (labels, visible)
}

/// M45-1b：鼠标点击标签栏列 → tab 索引（render 同源 geometry）。
/// 点击命中某可见标签文本区间（含左侧 "‹ " 指示偏移）→ 该 tab 索引；
/// 点击空白/指示符/溢出区 → None。
pub(crate) fn tab_bar_hit_test(state: &AppState, width: u16, col: u16) -> Option<usize> {
    let (labels, visible) = tab_bar_labels_and_visible(state, width);
    if visible.is_empty() {
        return None;
    }
    let mut x = 0usize;
    // 左侧溢出指示 "‹ " 占 2 列（与 render 同源）。
    if visible[0] > 0 {
        x += 2;
    }
    let c = col as usize;
    for &idx in &visible {
        let w = labels[idx].chars().count();
        if c >= x && c < x + w {
            return Some(idx);
        }
        x += w;
    }
    None
}

/// M39-6：标签栏 spans——命名标签（Tab.name 覆盖目录名）+ 溢出滚动
/// （宽度不足时显示活动标签附近窗口，两侧 ‹/› 指示；宽度按字符数近似，
/// CJK 全宽忽略——SIMPLIFIED）。
/// M81：焦点标签白色背景 + 反色文字。
fn focused_tab_style() -> Style {
    Style::new()
        .bg(Color::White)
        .fg(Color::Black)
        .add_modifier(Modifier::BOLD)
}

pub(crate) fn tab_bar_spans(state: &AppState, width: u16, borders: bool) -> Vec<Span<'static>> {
    let (labels, visible) = tab_bar_labels_and_visible(state, width);
    let mut out: Vec<Span> = Vec::new();
    if !visible.is_empty() && visible[0] > 0 {
        out.push(Span::styled("‹ ", Style::new().add_modifier(Modifier::DIM)));
    }
    for &idx in &visible {
        let label = labels[idx].clone();
        // M45-1c：标签样式独立于路径行（灰白底反色字），不再复用 TopLine/
        // TabLine 的主题 accent 色；borders 模式仍走 REVERSED。
        let style = if !borders && idx == state.active {
            focused_tab_style()
        } else {
            tab_label_style(idx == state.active, borders)
        };
        out.push(Span::styled(label, style));
    }
    if let Some(last) = visible.last()
        && *last + 1 < labels.len()
    {
        out.push(Span::styled(" ›", Style::new().add_modifier(Modifier::DIM)));
    }
    out
}

/// IDX-UI-2 / FIX-IDX-SPINNER：`..` 行内容——归档索引中显示 spinner + 进度
/// 文案；否则 `../`。左右栏共用（各自传自己的 Location）。
pub(crate) fn parent_row_line(location: &crate::tab::Location, animated: bool) -> Line<'static> {
    if let crate::tab::Location::Archive { host, .. } = location {
        let name = host.to_string_lossy().into_owned();
        if crate::archive::needs_index_badge(&name)
            && let Some(msg) = crate::archive::indexing_hint(host)
        {
            let spinner = if animated {
                crate::app::preview::braille_spinner(crate::app::render::anim_elapsed_ms())
            } else {
                "⋯"
            };
            return Line::from(vec![
                Span::from(format!("{spinner} ")),
                Span::styled(msg, Style::new().fg(Color::Cyan)),
            ]);
        }
    }
    Line::from("../")
}

/// M21-F1：左 pane 列表内容区（边框内减去 `..` 行）。
/// 渲染与鼠标命中测试共用；`has_parent` 由调用方决定是否再减 1 行。
/// M27-2：`borders=false` 时为 pane 区减去顶部路径行（vifm TopLine）。
pub(crate) fn left_list_area(borders: bool, area: ratatui::layout::Rect) -> ratatui::layout::Rect {
    if borders {
        ratatui::widgets::Block::bordered().inner(area)
    } else {
        let [_topline, rest] =
            Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(area);
        rest
    }
}

/// M27-2：pane 间隔列（1 列；vifm Border 分隔线渲染区）。
pub(crate) fn pane_gap_area(area: ratatui::layout::Rect) -> ratatui::layout::Rect {
    let [_, main, _] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(area);
    let [_, gap, _] = Layout::horizontal([
        Constraint::Ratio(1, 2),
        Constraint::Length(1),
        Constraint::Ratio(1, 2),
    ])
    .areas(main);
    gap
}

/// M118-7：预览最大化区域——占满标签栏与状态栏之间的主区。
pub(crate) fn zoomed_preview_area(area: ratatui::layout::Rect) -> ratatui::layout::Rect {
    let [_, left, right, _] = pane_layout(area, crate::config::LayoutMode::Dual, false);
    ratatui::layout::Rect {
        x: left.x,
        y: left.y,
        width: right.x.saturating_add(right.width).saturating_sub(left.x),
        height: left.height,
    }
}

/// M120-5：pane 顶部路径行（蓝色分支 Span，fish 风格）。
pub(crate) fn pane_path_line(
    state: &AppState,
    location: &Location,
    prefix: &str,
    filter: Option<&str>,
    width: u16,
) -> ratatui::text::Line<'static> {
    let branch = if state.config.ui.git_column
        && let Location::Physical(dir) = location
        && let Some(Some(st)) = state.git_cache.get(dir)
    {
        st.branch.clone()
    } else {
        None
    };
    let branch_w = branch
        .as_deref()
        .map(|b| unicode_width::UnicodeWidthStr::width(format!(" ({b})").as_str()) as u16)
        .unwrap_or(0);
    let path_text = location.display_path().replace('\\', "/");
    // 过滤标记排在分支之后：path (branch)  [filter: pattern]。
    let filter_suffix = filter
        .map(|f| format!("  [filter: {f}]"))
        .unwrap_or_default();
    let filter_w = filter_suffix.chars().count() as u16;
    // 侧别前缀（[左]/[右]）必须保留：只对路径本体做尾部裁剪，再拼回前缀。
    let prefix_w = unicode_width::UnicodeWidthStr::width(prefix) as u16;
    let fitted = path_line_text_fit(
        path_text,
        None,
        width
            .saturating_sub(branch_w)
            .saturating_sub(prefix_w)
            .saturating_sub(filter_w),
    );
    let base = format!("{prefix}{fitted}");
    let mut spans: Vec<Span<'static>> = vec![Span::from(base)];
    if let Some(b) = branch {
        spans.push(Span::styled(
            format!(" ({b})"),
            Style::new().fg(Color::Blue),
        ));
    }
    if !filter_suffix.is_empty() {
        spans.push(Span::from(filter_suffix));
    }
    ratatui::text::Line::from(spans)
}

/// M47-2/M65-补：pane 顶部路径行文本——路径后追加当前 pane 的过滤状态；
/// 按可用宽度从左侧省略路径，保证过滤标记不会被挤出视口。
pub(crate) fn path_line_text_fit(path: String, filter: Option<&str>, width: u16) -> String {
    // 无过滤时也必须按可用宽度裁剪：否则长路径会挤占后续分支 Span，
    // 被 Block/Paragraph 直接裁掉（macOS 长临时目录曾暴露此问题）。
    let suffix = filter
        .map(|f| format!("  [filter: {f}]"))
        .unwrap_or_default();
    let max = (width as usize).saturating_sub(suffix.chars().count());
    let chars: Vec<char> = path.chars().collect();
    if chars.len() <= max {
        return format!("{path}{suffix}");
    }
    let keep = max.saturating_sub(1);
    let tail: String = chars[chars.len().saturating_sub(keep)..].iter().collect();
    format!("…{tail}{suffix}")
}

/// M27-2：vifm 命名样式（TabLine/TopLine/StatusLine/Border/Selected…）——
/// 主题提供该命名样式时优先；缺失时按标准 token 推导（M34-1）；未激活/
/// 缺 token 时回退 vifm Default 风格的 16 色（vifm_fallback）。
pub(crate) fn vifm_style(name: &str) -> Style {
    let s = crate::theme::style(name);
    if s.fg.is_some() || s.bg.is_some() {
        return s;
    }
    // M34-1：主题缺该命名样式时按标准 token 通用推导（gruvbox 等内置主题
    // 的高亮组映射面）；推导不可用（无主题/缺 token/未知组）回退 16 色。
    if let Some(derived) = crate::theme::derive_vifm_group(name) {
        return derived;
    }
    vifm_fallback(name)
}

/// M27-2：vifm Default 风格回退值（NOTES M27-2 调研口径）。
fn vifm_fallback(name: &str) -> Style {
    match name {
        // 非焦点路径行 / 标签底 / 分隔线 / 状态行：黑字白底。
        "TopLine" | "TabLine" | "Border" | "StatusLine" => {
            Style::new().fg(Color::Black).bg(Color::White)
        }
        // 焦点路径行 / 激活标签：黑字默认底加粗。
        "TopLineSel" | "TabLineSel" => Style::new().fg(Color::Black).add_modifier(Modifier::BOLD),
        // 选中项：品红加粗。
        "Selected" => Style::new().fg(Color::Magenta).add_modifier(Modifier::BOLD),
        _ => Style::new(),
    }
}

/// M80-2：选中项背景同源——焦点用主题选中背景，失焦取更浅一档。
pub(crate) fn selected_row_style(focused: bool) -> Style {
    if focused {
        // 焦点侧保留反显语义（与既有列表/测试一致）。
        return Style::new().add_modifier(Modifier::REVERSED);
    }
    // M120-9：非焦点侧光标行/Visual 选区用独立蓝色背景，与大小/日期的
    // DarkGray 前景明确区分，不再取「更浅一档」的白色。
    Style::new().fg(Color::White).bg(Color::Rgb(40, 60, 90))
}

/// C02：Visual 锚点行独立 token（`visual_cursor`）——主题定义该命名样式时优先，
/// 缺失回退选中项样式（零配置不跳变，与既有列表/测试一致）。
pub(crate) fn visual_cursor_style(focused: bool) -> Style {
    let s = crate::theme::style("visual_cursor");
    if s.fg.is_some() || s.bg.is_some() {
        return s;
    }
    selected_row_style(focused)
}

/// C02：Visual 选区范围独立 token（`visual_selected`）——主题定义该命名样式时优先，
/// 缺失回退选中项样式。
pub(crate) fn visual_selected_style(focused: bool) -> Style {
    let s = crate::theme::style("visual_selected");
    if s.fg.is_some() || s.bg.is_some() {
        return s;
    }
    selected_row_style(focused)
}

/// M21-F1：pane 边框焦点态——主题命名样式（focused_border/unfocused_border）
/// 优先，未激活主题或样式缺失时以 BOLD/DIM 区分（保证无边框主题下仍可见）。
pub(crate) fn pane_border_style(focused: bool) -> Style {
    let s = crate::theme::style(if focused {
        "focused_border"
    } else {
        "unfocused_border"
    });
    if s.fg.is_some() {
        s
    } else if focused {
        Style::new().add_modifier(Modifier::BOLD)
    } else {
        // M81：失焦边框用灰色（与 :diff 弹出框同源）。
        Style::new().fg(Color::Gray)
    }
}

/// POPUP-UX-1（OVERLAY-CONTRACT OV-2）：局部覆盖层统一圆角 + 焦点色边框。
pub(crate) fn overlay_block(title: &str) -> ratatui::widgets::Block<'static> {
    ratatui::widgets::Block::bordered()
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(pane_border_style(true))
        .title(title.to_owned())
}

/// M21-E1/M24-1：属性列布局——大小列 10 列右对齐 + 分隔 2 列 + 时间列
/// 16 列（`yyyy-mm-dd HH:mm`，分钟精度）。
/// M124：日期列格式随列宽降级——完整 `yyyy-mm-dd HH:mm:ss`（19 列）或
/// 短格式 `MM-DD HH:mm`（11 列）；更窄则隐藏属性列。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ListDateFormat {
    Full,
    Short,
}

impl ListDateFormat {
    pub(crate) fn width(self) -> usize {
        match self {
            ListDateFormat::Full => 19,
            ListDateFormat::Short => 11,
        }
    }

    pub(crate) fn text(self, secs: u64) -> String {
        match self {
            ListDateFormat::Full => crate::tab::format_mtime(secs),
            ListDateFormat::Short => crate::tab::format_mtime_short(secs),
        }
    }
}

/// M124：按 pane 内区宽度选日期格式（阈值经左右双栏 80/60 列验收推导）。
pub(crate) fn list_date_format(inner_width: usize) -> Option<ListDateFormat> {
    if inner_width >= 34 {
        Some(ListDateFormat::Full)
    } else if inner_width >= 26 {
        Some(ListDateFormat::Short)
    } else {
        None
    }
}

/// M124：属性列固定最小宽度（size 6 + 两空格 + 日期）。
pub(crate) fn list_attr_width(date: ListDateFormat) -> usize {
    5 + 1 + date.width()
}

/// M124：名称列预算——为属性/git/间隙预留，保证日期列不被挤出。
pub(crate) fn list_name_budget(inner_width: usize, git_col: bool, date: ListDateFormat) -> usize {
    // FIX-A3：列间距统一 1 字符——名称→状态、状态→属性、日期列之后。
    // 预算 = 内宽 - (行首空格 + 图标 2 + 属性列宽 + 状态 2 + 三处间隙 3 + 日期后 1)。
    inner_width.saturating_sub(
        LIST_LEADING_BLANK.len()
            + 2
            + list_attr_width(date)
            + if git_col { STATUS_COL_WIDTH + 3 } else { 1 },
    )
}

/// M124：大小列右对齐、日期列右对齐（统一左右两栏）。
pub(crate) fn list_attr_text(size: &str, mtime: u64, date: ListDateFormat) -> String {
    format!("{:>5} {}", size, date.text(mtime))
}

/// M124：按终端显示宽度计算名称占位（CJK 全角计 2）。
pub(crate) fn list_name_width(name: &str, is_dir: bool) -> usize {
    unicode_width::UnicodeWidthStr::width(name) + (is_dir as usize)
}
/// ARCHIVE-REFACTOR：状态列固定两字符——左索引、右 git；无状态为空格。
pub(crate) const STATUS_COL_WIDTH: usize = 2;

/// 状态列两个 span（左索引状态，右 git 状态）。索引 None → 空格；
/// 不需要索引的格式与目录同样传 None。git None → 空格。
pub(crate) fn status_cell_spans(
    index: Option<&str>,
    git: Option<crate::git::GitStatus>,
) -> [Span<'static>; 2] {
    let raw = index.unwrap_or(" ");
    // ARCHIVE-ERR-FIX：失败标记内部 token `!f` 显示为红色 `!`，与慢格式的黄色
    // `!` 区分；列宽仍为 1 字符。
    let (idx, idx_style) = match raw {
        "✓" => ("✓", Style::new().fg(Color::Green)),
        "!" => ("!", Style::new().fg(Color::Yellow)),
        crate::archive::BADGE_FAILED => ("!", Style::new().fg(Color::Red)),
        "○" | "…" => (raw, Style::new().fg(Color::DarkGray)),
        _ => (raw, Style::new()),
    };
    let git_ch = git
        .map(|s| s.marker().to_string())
        .unwrap_or_else(|| " ".to_owned());
    let git_style = match git {
        Some(crate::git::GitStatus::Modified | crate::git::GitStatus::Deleted) => {
            Style::new().fg(Color::Red)
        }
        Some(crate::git::GitStatus::Added) => Style::new().fg(Color::Green),
        Some(crate::git::GitStatus::Renamed | crate::git::GitStatus::Typechange) => {
            Style::new().fg(Color::Yellow)
        }
        Some(crate::git::GitStatus::Untracked) => Style::new().fg(Color::Cyan),
        Some(crate::git::GitStatus::Conflicted) => Style::new().fg(Color::Magenta),
        None => Style::new(),
    };
    [
        Span::styled(idx.to_owned(), idx_style),
        Span::styled(git_ch, git_style),
    ]
}

/// M110：目录条目的 git 聚合标识——基于当前目录已有的 `child_counts`
/// （`git status` 首段聚合），不发起任何递归/额外 git 查询。`M3` 表示
/// 该子目录内有 3 个变更条目；≤1 时退化为原单字符标记。
/// M121：预览搜索输入期实时匹配计数（当前匹配/总匹配）。
fn preview_live_match_counts(state: &AppState, query: &str) -> (usize, usize) {
    let lines = state.preview_focus_lines().unwrap_or_default();
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return (0, 0);
    }
    let occ = crate::tab::all_match_occurrences(&lines, &needle);
    if occ.is_empty() {
        return (0, 0);
    }
    let tab = state.active_tab();
    let idx = if tab.preview_focus {
        tab.viewer.as_ref().map(|v| v.match_line).unwrap_or(0)
    } else {
        tab.pane_frecency
            .as_ref()
            .map(|p| p.preview_match)
            .unwrap_or(0)
    };
    let cur = if tab.preview_focus {
        idx.min(occ.len() - 1) + 1
    } else {
        occ.iter().position(|&(l, _, _)| l >= idx).unwrap_or(0) + 1
    };
    (cur, occ.len())
}

/// M21-E1：按显示预算截断名称（字符数近似；CJK 全角按 1 计——与查看器
/// 显示口径一致，SIMPLIFIED）。搜索/定位逻辑不受影响（仅显示层裁剪）。
pub(crate) fn clip_name(name: &str, budget: usize) -> String {
    use unicode_width::UnicodeWidthChar;
    if budget == 0 {
        return String::new();
    }
    let chars: Vec<char> = name.chars().collect();
    let width = |cs: &[char]| -> usize { cs.iter().map(|c| c.width().unwrap_or(0)).sum() };
    if width(&chars) <= budget {
        return name.to_owned();
    }
    if budget <= 1 {
        return chars.into_iter().take(budget).collect();
    }
    // M88：保留尾部最多两段扩展名链（.pdf.md5 / .tar.gz）。
    let n = chars.len();
    let mut ext_start = n;
    let mut pos = n;
    for _ in 0..2 {
        let mut j = pos;
        while j > 0 && chars[j - 1].is_ascii_alphanumeric() {
            j -= 1;
        }
        if j == pos || j == 0 || chars[j - 1] != '.' {
            break;
        }
        ext_start = j - 1;
        pos = j - 1;
    }
    let ext: Vec<char> = chars[ext_start..].to_vec();
    let ext_w = width(&ext);
    if ext_w + 1 >= budget {
        // 扩展名本身放不下 → 从右往左按宽度保留尾部字符。
        let mut out = Vec::new();
        let mut used = 0usize;
        for c in chars.iter().rev() {
            let w = c.width().unwrap_or(0);
            if used + w > budget {
                break;
            }
            out.push(*c);
            used += w;
        }
        out.reverse();
        return out.into_iter().collect();
    }
    let head_budget = budget - 1 - ext_w;
    let mut head = Vec::new();
    let mut used = 0usize;
    for c in &chars[..ext_start] {
        let w = c.width().unwrap_or(0);
        if used + w > head_budget {
            break;
        }
        head.push(*c);
        used += w;
    }
    let mut out: String = head.into_iter().collect();
    out.push('…');
    out.extend(ext);
    out
}

/// M99-4：图标降级——关闭 glyph 时用纯文本标记，终端缺 Nerd Font 不显示豆腐块。
pub(crate) fn icon_prefix(icon: char, is_dir: bool, enabled: bool) -> String {
    if enabled {
        format!("{icon} ")
    } else if is_dir {
        "[D] ".to_owned()
    } else {
        "[F] ".to_owned()
    }
}

/// M21-F1：类型着色——主题命名样式（`ft_dir` 等）优先，缺失时回落 16 色
/// 近似（yazi filetype + vifm 配色语义：目录青/可执行绿/链接紫/归档红/
/// 图片亮蓝/视频黄/代码蓝；Other 不着色）。
pub(crate) fn filetype_style(class: crate::tab::FileTypeClass) -> Style {
    use crate::tab::FileTypeClass as C;
    let (name, fallback) = match class {
        C::Directory => ("ft_dir", Color::Cyan),
        C::Executable => ("ft_exec", Color::Green),
        C::Symlink => ("ft_link", Color::Magenta),
        C::Archive => ("ft_archive", Color::Red),
        C::Image => ("ft_image", Color::LightBlue),
        C::Video => ("ft_video", Color::Yellow),
        C::Code => ("ft_code", Color::Blue),
        C::Other => return Style::new(),
    };
    let s = crate::theme::style(name);
    if s.fg.is_some() {
        s
    } else {
        Style::new().fg(fallback)
    }
}

/// FEAT-4：帮助文本（内嵌单文件，`include_str!` 便于维护）。
pub(crate) const HELP_TEXT: &str = include_str!("help.txt");

/// FEAT-4：帮助文本按行展开（渲染与搜索共用）。
pub(crate) fn help_lines() -> Vec<&'static str> {
    HELP_TEXT.lines().collect()
}

/// FEAT-4：帮助页搜索——从 `start` 行起找包含 `query`（大小写不敏感）
/// 的行，环绕列表首尾；找不到返回 None。
pub(crate) fn help_find_match(
    lines: &[&str],
    query: &str,
    start: usize,
    forward: bool,
) -> Option<usize> {
    if lines.is_empty() || query.is_empty() {
        return None;
    }
    let len = lines.len();
    for i in 0..len {
        let idx = if forward {
            (start + i) % len
        } else {
            (start + len - i % len) % len
        };
        if lines[idx].to_lowercase().contains(&query.to_lowercase()) {
            return Some(idx);
        }
    }
    None
}

/// SEARCH-UNIFY：o/O S1、frecency 搜索、目录列表 `/` 搜索共用的输入行组件。
/// 统一为「`/` + query + 500ms 闪烁 `▋` 光标 + 下划线铺满整行」，样式由调用方
/// 的标题样式（TopLineSel / TopLine）决定，不为某个视图另造一套。
pub(crate) fn search_input_spans(query: &str, width: u16) -> Vec<Span<'static>> {
    input_line_spans("/", query, width)
}

fn input_line_spans(prefix: &str, query: &str, width: u16) -> Vec<Span<'static>> {
    let blink = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() % 1000 < 500)
        .unwrap_or(true);
    let caret = if blink { "▋" } else { " " };
    let mut spans = vec![
        Span::styled(
            prefix.to_owned(),
            Style::new().add_modifier(Modifier::UNDERLINED),
        ),
        Span::styled(
            query.to_owned(),
            Style::new().add_modifier(Modifier::UNDERLINED),
        ),
        Span::styled(
            caret,
            Style::new().add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
        ),
    ];
    let used: usize = spans.iter().map(|s| s.content.chars().count()).sum();
    let fill = (width as usize).saturating_sub(used);
    if fill > 0 {
        spans.push(Span::styled(
            " ".repeat(fill),
            Style::new().add_modifier(Modifier::UNDERLINED),
        ));
    }
    spans
}

/// 用共用组件在给定区域绘制搜索输入行。
pub(crate) fn render_search_input_line(
    frame: &mut Frame,
    area: ratatui::layout::Rect,
    query: &str,
    style: Style,
) {
    frame.render_widget(
        Paragraph::new(Line::from(search_input_spans(query, area.width))).style(style),
        area,
    );
}

/// HELP-UX-1：帮助正文区——状态栏上方全屏（无边框），选区/复制裁剪同源。
pub(crate) fn help_body_area(area: ratatui::layout::Rect) -> ratatui::layout::Rect {
    ratatui::layout::Rect {
        height: area.height.saturating_sub(1),
        ..area
    }
}

/// HELP-UX-2：帮助视图底部状态栏中段的标题/按键提示（三态，与 STATUSLINE-CONTRACT §3 同步）。
pub(crate) fn help_title_hint(input: Option<&str>, search: Option<&str>) -> String {
    match (input, search) {
        (Some(q), _) => format!("帮助  /{q}（Enter 搜索  Esc 返回）"),
        (_, Some(q)) => format!("帮助  /{q}（n/N 跳转）"),
        _ => "帮助（j/k 滚动  / 搜索  n/N 跳转  q 返回）".to_owned(),
    }
}

/// HELP-VIM-2：帮助状态栏右段位置计数（对齐 VIEW-CONTRACT §5 的 N/M 三态）：
/// 无搜索 = `滚动行/总行数`；搜索生效 = `当前匹配/匹配行总数`（无匹配 `0/0`）。
pub(crate) fn help_position_label(
    scroll: usize,
    total: usize,
    query: Option<&str>,
    current: Option<usize>,
) -> String {
    match query {
        Some(q) if !q.is_empty() => {
            let needle = q.to_lowercase();
            let matches: Vec<usize> = help_lines()
                .iter()
                .enumerate()
                .filter(|(_, l)| l.to_lowercase().contains(&needle))
                .map(|(i, _)| i)
                .collect();
            if matches.is_empty() {
                return "0/0".to_owned();
            }
            // 已提交搜索用 current；输入期用“从当前滚动行起的首个匹配”作展示。
            let shown = current
                .filter(|c| matches.contains(c))
                .or_else(|| matches.iter().copied().find(|m| *m >= scroll))
                .or_else(|| matches.first().copied());
            let ord = shown
                .and_then(|c| matches.iter().position(|m| *m == c))
                .map(|i| i + 1)
                .unwrap_or(0);
            format!("{ord}/{}", matches.len())
        }
        _ => format!("{}/{}", if total == 0 { 0 } else { scroll + 1 }, total),
    }
}

/// HELP-UX-2 / HELP-VIM-2：帮助视图底部 1 行状态栏——左段 badge 仅 `HELP`
/// （无 ◀/▶），中段标题提示，右段位置计数（DIM，与其它状态栏 N/M 同源）；
/// 宽度不足时省略计数，不挤压提示。
fn render_help_statusline(
    frame: &mut Frame,
    area: ratatui::layout::Rect,
    hint: &str,
    counter: &str,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let badge_text = " HELP ";
    let counter_text = format!(" {counter} ");
    let used = unicode_width::UnicodeWidthStr::width(badge_text)
        + unicode_width::UnicodeWidthStr::width(hint);
    let mut spans = vec![
        Span::styled(badge_text.to_owned(), statusline_badge_style()),
        Span::from(hint.to_owned()),
    ];
    let with_counter = used + unicode_width::UnicodeWidthStr::width(counter_text.as_str());
    if (area.width as usize) >= with_counter {
        spans.push(Span::from(" ".repeat(area.width as usize - with_counter)));
        spans.push(Span::styled(
            counter_text,
            Style::new().add_modifier(Modifier::DIM),
        ));
    }
    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(vifm_style("StatusLine")),
        area,
    );
}

/// HELP-UX-3：快捷键列样式——优先主题 token `accent.primary` 加粗，缺失时
/// 回退 16 色高亮（Yellow）加粗；不硬编码 RGB。
fn help_shortcut_style() -> Style {
    let fg = crate::theme::color_token("accent.primary").unwrap_or(Color::Yellow);
    Style::new().fg(fg).add_modifier(Modifier::BOLD)
}

/// HELP-UX-3：识别快捷键列并返回键位列结束字节偏移（不含说明列分隔空格）。
/// 规则：行首恰好 2 空格（续行 ≥3 空格不命中），键位列与说明列以 ≥2 空格分隔。
fn help_shortcut_key_end(line: &str) -> Option<usize> {
    let rest = line.strip_prefix("  ")?;
    if rest.is_empty() || rest.starts_with(' ') {
        return None;
    }
    let bytes = rest.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b' ' {
            let start = i;
            while i < bytes.len() && bytes[i] == b' ' {
                i += 1;
            }
            if i - start >= 2 && start > 0 {
                return Some(2 + start);
            }
        } else {
            i += 1;
        }
    }
    None
}

/// HELP-UX-3：帮助正文单行基础 spans——章节标题保留既有 Cyan+BOLD；快捷键列以
/// 主题强调色加粗，缩进/说明/续行/普通段落保持默认前景。
fn help_body_spans(l: &str) -> Vec<Span<'static>> {
    if l.starts_with("==") && l.ends_with("==") {
        return vec![Span::styled(
            l.to_owned(),
            Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        )];
    }
    if let Some(end) = help_shortcut_key_end(l) {
        return vec![
            Span::raw(l[..2].to_owned()),
            Span::styled(l[2..end].to_owned(), help_shortcut_style()),
            Span::raw(l[end..].to_owned()),
        ];
    }
    vec![Span::raw(l.to_owned())]
}

/// HELP-UX-4：大小写不敏感子串命中的原始字节区间（与 `help_find_match`
/// 同源语义）；按字符边界推进，Unicode/中文安全，不产生非法切片。
pub(crate) fn help_match_ranges(line: &str, query: &str) -> Vec<(usize, usize)> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let chars: Vec<(usize, char)> = line.char_indices().collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        let mut lowered = String::new();
        let mut matched = None;
        for j in i..chars.len() {
            lowered.extend(chars[j].1.to_lowercase());
            if lowered == q {
                let end = chars.get(j + 1).map(|(b, _)| *b).unwrap_or(line.len());
                matched = Some((j, end));
                break;
            }
            if !q.starts_with(lowered.as_str()) {
                break;
            }
        }
        if let Some((j, end)) = matched {
            out.push((chars[i].0, end));
            i = j + 1;
        } else {
            i += 1;
        }
    }
    out
}

/// HELP-UX-3/4：单行叠加搜索高亮——全部匹配用黄底黑字（`overlay_query_spans`），
/// 当前匹配行用更醒目的加粗样式（`overlay_query_spans_bold`）；与快捷键/
/// 章节标题样式叠加，不互相吞没。
fn help_body_line(l: &str, query: Option<&str>, current: bool) -> Line<'static> {
    let mut spans = help_body_spans(l);
    if let Some(q) = query {
        for (start, end) in help_match_ranges(l, q) {
            spans = if current {
                overlay_query_spans_bold(spans, start, end)
            } else {
                overlay_query_spans(spans, start, end)
            };
        }
    }
    Line::from(spans)
}

/// M46-7 / HELP-UX-1/2/3：不透明帮助覆盖层（View 与 Search 共用）。
/// Clear 整帧后保持与普通目录列表同源的默认背景（不硬编码黑色/RGB）；
/// 无边框，正文自首行起占状态栏上方全屏，底部 1 行状态栏承载标题提示。
/// `input = Some(...)` 时在正文底部渲染 `/输入` 行，保证 `/` 搜索过程可见且内容不被清空。
fn render_help_overlay(
    frame: &mut Frame,
    scroll: usize,
    search: Option<&str>,
    current: Option<usize>,
    input: Option<&String>,
) {
    let area = frame.area();
    // 整帧 Clear 防下层透出；显式默认背景（Reset）与普通列表一致。
    frame.render_widget(ratatui::widgets::Clear, area);
    frame.render_widget(
        ratatui::widgets::Block::default().style(Style::new().bg(Color::Reset)),
        area,
    );
    let lines = crate::i18n::help_display_lines();
    let body_area = help_body_area(area);
    let input_h = input.is_some() as u16;
    let content_area = ratatui::layout::Rect {
        height: body_area.height.saturating_sub(input_h),
        ..body_area
    };
    let capacity = content_area.height as usize;
    // HELP-UX-4：输入期按 input.trim() 实时高亮（不读/不改 tab.viewer）；
    // 提交后按已存 search 高亮并保留 current 匹配行。
    let live_query = match input {
        Some(q) => {
            let trimmed = q.trim();
            (!trimmed.is_empty()).then_some(trimmed)
        }
        None => search.map(str::trim).filter(|q| !q.is_empty()),
    };
    let current_line = if input.is_some() { None } else { current };
    let visible: Vec<Line> = lines
        .iter()
        .enumerate()
        .skip(scroll)
        .take(capacity)
        .map(|(idx, l)| help_body_line(l.as_str(), live_query, current_line == Some(idx)))
        .collect();
    frame.render_widget(Paragraph::new(visible), content_area);
    if let Some(q) = input {
        // 搜索输入行固定在正文区底部（状态栏上一行），不挤压滚动内容。
        let input_area = ratatui::layout::Rect {
            y: body_area.y + content_area.height,
            height: 1,
            ..body_area
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("/".to_owned(), Style::new().fg(Color::Yellow)),
                Span::from(q.clone()),
                Span::from("█".to_owned()),
            ])),
            input_area,
        );
    }
    let status_area = ratatui::layout::Rect {
        x: area.x,
        y: area.y + area.height.saturating_sub(1),
        width: area.width,
        height: area.height.min(1),
    };
    let hint = help_title_hint(input.map(|q| q.as_str()), search);
    let counter = help_position_label(scroll, lines.len(), live_query, current_line);
    render_help_statusline(frame, status_area, &hint, &counter);
}

/// FEAT-1/FEAT-3：条目行命中测试——鼠标行 → 条目索引；不在条目区
/// （边框/`..` 行/右 pane/标签栏/状态栏/越界）返回 None。
/// 几何与 render 同源（M21-F1 pane_layout + 左 pane 边框内区）。
pub(crate) fn hit_entry_index(
    state: &AppState,
    mouse: &MouseEvent,
    area: ratatui::layout::Rect,
) -> Option<usize> {
    let tab = state.active_tab();
    // M39-6：查看器覆盖的 pane 不响应命中（覆盖判定与渲染同源）。
    if pane_covered_by_viewer(
        state.config.ui.layout(),
        tab.view_mode,
        tab.focus,
        crate::tab::Focus::Left,
    ) {
        return None;
    }
    let [_, left, _, _] = pane_layout(area, state.config.ui.layout(), tab.view_mode);
    let inner = left_list_area(state.config.ui.pane_borders, left);
    let has_parent = tab.has_parent_row() as usize;
    if mouse.column < inner.x
        || mouse.column >= inner.x + inner.width
        || mouse.row < inner.y + has_parent as u16
        || mouse.row >= inner.y + inner.height
    {
        return None;
    }
    let offset = tab.scroll;
    let idx = (mouse.row - inner.y - has_parent as u16) as usize;
    let idx = idx.checked_add(offset)?;
    // 空白区（列表下方无条目）返回 None——仅聚焦该 pane，不打开高亮条目。
    if idx >= tab.entries.len() {
        return None;
    }
    Some(idx)
}

/// M41-3：右 pane 命中索引——与左 pane 一样计入可见的 `..` 行，条目从其后
/// 开始；offset 取 `Pane.scroll`（与渲染 ListState 同源，M41-4 有状态）。
/// M39-6：布局感知 + 查看器覆盖守卫。空列表返回 None。
pub(crate) fn hit_right_index(
    state: &AppState,
    mouse: &MouseEvent,
    area: ratatui::layout::Rect,
) -> Option<usize> {
    let tab = state.active_tab();
    if pane_covered_by_viewer(
        state.config.ui.layout(),
        tab.view_mode,
        tab.focus,
        crate::tab::Focus::Right,
    ) {
        return None;
    }
    let [_, _, right, _] = pane_layout(area, state.config.ui.layout(), tab.view_mode);
    let inner = left_list_area(state.config.ui.pane_borders, right);
    if inner.width == 0
        || mouse.column < inner.x
        || mouse.column >= inner.x + inner.width
        || mouse.row < inner.y
        || mouse.row >= inner.y + inner.height
    {
        return None;
    }
    let parent = tab.right.has_parent_row();
    if parent && mouse.row == inner.y {
        return None;
    }
    if tab.right.entries.is_empty() {
        return None;
    }
    let offset = tab.right.scroll;
    let idx = (mouse.row - inner.y - parent as u16) as usize;
    let idx = idx.checked_add(offset)?;
    // 空白区（列表下方无条目）返回 None——仅聚焦该 pane，不打开高亮条目。
    if idx >= tab.right.entries.len() {
        return None;
    }
    Some(idx)
}

/// M45-9c：归档创建对话框矩形——比通用右键菜单更宽（64 列上限），纯函数
/// 便于测试（小终端退化为终端宽度）。
pub(crate) fn archive_dialog_rect(area: ratatui::layout::Rect) -> ratatui::layout::Rect {
    let w = area.width.saturating_sub(4).clamp(area.width.min(40), 64);
    let h = 6u16.min(area.height);
    ratatui::layout::Rect {
        x: area.x + area.width.saturating_sub(w) / 2,
        y: area.y + area.height.saturating_sub(h) / 2,
        width: w.min(area.width),
        height: h,
    }
}

/// M45-9c：名称字段显示去后缀（后缀由格式字段右侧自动展示）。仅剥除已知
/// 归档扩展名，避免误删普通文件名中的点。纯函数便于测试。
pub(crate) fn strip_archive_ext(name: &str) -> &str {
    const EXTS: &[&str] = &[
        ".tar.gz",
        ".tar.bz2",
        ".tar.zst",
        ".tar.xz",
        ".zip",
        ".tar",
        ".tgz",
        ".7z",
        ".rar",
        ".cab",
        ".lzh",
        ".deb",
        ".apk",
        ".appimage",
    ];
    let lower = name.to_ascii_lowercase();
    for ext in EXTS {
        if lower.ends_with(ext) {
            return &name[..name.len() - ext.len()];
        }
    }
    name
}

/// M45-8d：向导模块列表左侧进度标签——`掌握数/总数` 百分比。纯函数便于
/// 测试（不读宿主进度文件）。
pub(crate) fn tutor_progress_label(total: usize, mastered: usize) -> String {
    match mastered.min(total).saturating_mul(100).checked_div(total) {
        Some(pct) => format!("{pct:>3}%"),
        None => " --%".to_owned(),
    }
}

/// M45-8c：Tutor 底部面板高度——render 与输入循环视口同步共用（纯函数），
/// 列表渲染区与 `sync_viewport_scroll` 都须扣除它，避免 `G` 跳到底部条目
/// 被面板遮住。
pub(crate) fn tutor_panel_height(total_height: u16) -> u16 {
    // M74-1：给换行后的长提示更多行空间。
    (total_height / 4).clamp(8, 14)
}

/// M56-3：向导对话框几何——居中的 80%×80%；极小终端（≤40 列或 ≤10 行）
/// 降级为全屏，避免对话框过小无法阅读。纯函数便于测试。
/// TUTOR-BADGE 起实际渲染走全宽 `tutor_dialog_rect_for`，本函数保留供几何测试
/// 与历史口径对照。
#[allow(dead_code)]
pub(crate) fn tutor_dialog_rect(area: ratatui::layout::Rect) -> ratatui::layout::Rect {
    use ratatui::layout::Rect;
    if area.width <= 40 || area.height <= 10 {
        return area;
    }
    let w = (area.width * 80 / 100).max(1);
    let h = (area.height * 80 / 100).max(1);
    Rect {
        x: area.x + (area.width - w) / 2,
        y: area.y + (area.height - h) / 2,
        width: w,
        height: h,
    }
}

/// TUTOR-BADGE-1/2：向导列表对话框用全宽（高度仍 80%，极小终端全屏）。
/// 11 个 CJK 境界徽章每行需约 66 显示列，80% 宽的对话框在 80 列终端内区只有
/// 62 列会强制换行；改为全宽后 80 列一行、60 列两行、40 列两行降级显示。
/// 窄屏（M100-1）本来就是全宽，此函数统一两种路径。
pub(crate) fn tutor_dialog_rect_for(
    area: ratatui::layout::Rect,
    _narrow: bool,
) -> ratatui::layout::Rect {
    use ratatui::layout::Rect;
    if area.height <= 10 {
        return area;
    }
    let h = (area.height * 80 / 100).max(1);
    Rect {
        x: area.x,
        y: area.y + (area.height - h) / 2,
        width: area.width,
        height: h,
    }
}

/// M56-4：总体学习进度 `(已完成模块, 模块总数, 已掌握功能点, 功能点总数, 百分比)`。
/// 按稳定模块 ID 从进度表聚合，不依赖 rvifm 版本。
pub(crate) fn tutor_overall_progress(
    progress: &crate::tutor::TutorProgress,
) -> (usize, usize, usize, usize, usize) {
    let modules = crate::tutor::builtin_modules();
    let mut total_items = 0usize;
    let mut mastered_items = 0usize;
    let mut done_modules = 0usize;
    for m in &modules {
        let total = m.items.len();
        let mastered = progress
            .get(&m.id)
            .map(|p| {
                p.mastered
                    .iter()
                    .filter(|id| m.items.iter().any(|i| &i.id == *id))
                    .count()
            })
            .unwrap_or(0);
        total_items += total;
        mastered_items += mastered;
        if total > 0 && mastered >= total {
            done_modules += 1;
        }
    }
    let pct = mastered_items
        .saturating_mul(100)
        .checked_div(total_items)
        .unwrap_or(0);
    (
        done_modules,
        modules.len(),
        mastered_items,
        total_items,
        pct,
    )
}

/// M64-1：修仙境界（符号 + 中文 + 小阶段）。纯函数，不落盘。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TutorRank {
    pub symbol: &'static str,
    pub name: &'static str,
    pub stage: &'static str,
    pub index: usize,
}

impl TutorRank {
    #[allow(dead_code)]
    pub fn label(&self) -> String {
        if self.stage.is_empty() {
            format!("{} {}", self.symbol, self.name)
        } else {
            format!("{} {}{}", self.symbol, self.name, self.stage)
        }
    }
}

/// M86-4：境界图标按级别着色（低阶冷色 → 高阶暖色），不引入新依赖。
pub(crate) fn tutor_rank_color(name: &str) -> Color {
    match name {
        "入门" | "炼气" => Color::DarkGray,
        "筑基" | "金丹" => Color::LightCyan,
        "元婴" | "化神" => Color::LightGreen,
        "炼虚" | "合体" => Color::LightYellow,
        "大乘" | "渡劫" => Color::LightRed,
        "真仙" => Color::LightMagenta,
        _ => Color::Reset,
    }
}

/// M120-6：按掌握率取对应境界颜色（复用 `tutor_rank_color` 的等级色阶）。
pub(crate) fn tutor_rank_color_for_pct(pct: usize) -> Color {
    let name = TUTOR_RANKS
        .iter()
        .rev()
        .find(|(_, _, min)| pct >= *min)
        .map(|(_, name, _)| *name)
        .unwrap_or("入门");
    tutor_rank_color(name)
}

/// 境界表：(符号, 中文, 最低掌握率%)。真仙的阈值 101 表示只能由「100% 且零错题」达成。
const TUTOR_RANKS: &[(&str, &str, usize)] = &[
    ("○", "入门", 0),
    ("⚗", "炼气", 1),
    ("▤", "筑基", 5),
    ("●", "金丹", 15),
    ("◉", "元婴", 30),
    ("✧", "化神", 45),
    ("◇", "炼虚", 60),
    ("◆", "合体", 75),
    ("✦", "大乘", 90),
    ("⚡", "渡劫", 100),
    ("★", "真仙", 101),
];

/// M64-1：按掌握率推算境界；筑基严格绑定 `core_nav` 全部掌握；
/// 100% 且有错题记录封顶渡劫，100% 且零错题才为真仙。
pub(crate) fn tutor_rank(progress: &crate::tutor::TutorProgress) -> TutorRank {
    let (_, _, mastered, total, pct) = tutor_overall_progress(progress);
    if total == 0 || mastered == 0 {
        return TutorRank {
            symbol: TUTOR_RANKS[0].0,
            name: TUTOR_RANKS[0].1,
            stage: "",
            index: 0,
        };
    }
    let mut idx = 0;
    for (i, (_, _, min)) in TUTOR_RANKS.iter().enumerate() {
        if pct >= *min {
            idx = i;
        }
    }
    // 筑基门槛：核心导航模块必须全部掌握（即使用户从其它模块凑够百分比）。
    let core_done = crate::tutor::module_by_id("core_nav").is_some_and(|module| {
        progress.get("core_nav").is_some_and(|entry| {
            !module.items.is_empty()
                && module
                    .items
                    .iter()
                    .all(|i| entry.mastered.iter().any(|id| id == &i.id))
        })
    });
    // 首项掌握即入炼气（102 项时 1/102 的整数百分比仍是 0）。
    if mastered > 0 && idx < 1 {
        idx = 1;
    }
    if core_done && idx < 2 {
        idx = 2;
    }
    let any_wrong = progress.values().any(|entry| !entry.skipped.is_empty());
    if pct >= 100 {
        idx = if any_wrong { 9 } else { 10 };
    }
    // 四小阶段：在当前境界百分比区间内取四分位。
    let stage = if (1..=8).contains(&idx) {
        let lo = TUTOR_RANKS[idx].2;
        let hi = TUTOR_RANKS[idx + 1].2;
        let step = ((pct.saturating_sub(lo)) * 4 / hi.saturating_sub(lo).max(1)).min(3);
        ["初期", "中期", "后期", "圆满"][step]
    } else {
        ""
    };
    TutorRank {
        symbol: TUTOR_RANKS[idx].0,
        name: TUTOR_RANKS[idx].1,
        stage,
        index: idx,
    }
}

// ===== TUTOR-ANIM / TUTOR-BADGE：动画时间轴 + 纯函数（零状态，传时间戳即得帧数据）=====
// TUTOR-BADGE：原 TUTOR-ANIM-R3 的右侧境界 ASCII 大图（TUTOR_RANK_ART /
// render_rank_art）已移除——改为 11 段带背景色的境界徽章条（见 render_rank_badges）。

// ===== R1：全局动画时间轴 =====

static ANIM_START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

pub(crate) fn anim_elapsed_ms() -> u64 {
    let start = ANIM_START.get_or_init(std::time::Instant::now);
    start.elapsed().as_millis() as u64
}

/// R1：前景色逐字符渐变扫过（base→peak 插值），字背景不动。
/// 4s 周期；扫描位置 pos ∈ [-3, n+3]，距离 ≤3 线性插值亮度。
/// `on=false` 时整段 base 色静态。背景始终 Color::Reset。
pub(crate) fn tutor_shimmer<'a>(
    text: &'a str,
    elapsed_ms: u64,
    on: bool,
    base: Color,
    peak: Color,
) -> Vec<Span<'a>> {
    if !on || text.is_empty() {
        return vec![Span::styled(
            text,
            Style::new().fg(base).add_modifier(Modifier::BOLD),
        )];
    }
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len() as f32;
    let period_ms = 4000u64;
    let phase = (elapsed_ms % period_ms) as f32 / period_ms as f32;
    let pos = phase * (n + 6.0) - 3.0;
    let mut spans = Vec::with_capacity(chars.len());
    for (i, &c) in chars.iter().enumerate() {
        let dist = (i as f32 - pos).abs();
        let b = (1.0 - dist / 3.0).clamp(0.0, 1.0);
        let col = lerp_color(base, peak, b);
        let mut style = Style::new().fg(col);
        if b > 0.5 {
            style = style.add_modifier(Modifier::BOLD);
        }
        spans.push(Span::styled(c.to_string(), style));
    }
    spans
}

/// R1: 两个 Color 之间线性插值（R/G/B 分量）。非 Rgb 回退到 base。
fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let (ar, ag, ab) = color_to_rgb(a).unwrap_or((128, 128, 128));
    let (br, bg, bb) = color_to_rgb(b).unwrap_or((255, 255, 255));
    let r = (ar as f32 + (br as f32 - ar as f32) * t).clamp(0.0, 255.0) as u8;
    let g = (ag as f32 + (bg as f32 - ag as f32) * t).clamp(0.0, 255.0) as u8;
    let b = (ab as f32 + (bb as f32 - ab as f32) * t).clamp(0.0, 255.0) as u8;
    Color::Rgb(r, g, b)
}

fn color_to_rgb(c: Color) -> Option<(u8, u8, u8)> {
    match c {
        Color::Rgb(r, g, b) => Some((r, g, b)),
        Color::Indexed(i) => ansi_indexed_to_rgb(i),
        // 命名 ANSI 色（主题未激活的回退色）也要参与 luminance/呼吸计算。
        Color::Black => Some((0, 0, 0)),
        Color::Red => Some((128, 0, 0)),
        Color::Green => Some((0, 128, 0)),
        Color::Yellow => Some((128, 128, 0)),
        Color::Blue => Some((0, 0, 128)),
        Color::Magenta => Some((128, 0, 128)),
        Color::Cyan => Some((0, 128, 128)),
        Color::Gray => Some((192, 192, 192)),
        Color::DarkGray => Some((128, 128, 128)),
        Color::LightRed => Some((255, 0, 0)),
        Color::LightGreen => Some((0, 255, 0)),
        Color::LightYellow => Some((255, 255, 0)),
        Color::LightBlue => Some((0, 0, 255)),
        Color::LightMagenta => Some((255, 0, 255)),
        Color::LightCyan => Some((0, 255, 255)),
        Color::White => Some((255, 255, 255)),
        Color::Reset => None,
    }
}

/// ANSI 256 色索引 → RGB。真实终端可能只显示 16 色，但插值能工作（
/// 退化成近邻）；NO_COLOR 环境已在上层降级掉。
fn ansi_indexed_to_rgb(i: u8) -> Option<(u8, u8, u8)> {
    // 0..15: 标准 16 色（近似）
    let base16: [(u8, u8, u8); 16] = [
        (0, 0, 0),
        (128, 0, 0),
        (0, 128, 0),
        (128, 128, 0),
        (0, 0, 128),
        (128, 0, 128),
        (0, 128, 128),
        (192, 192, 192),
        (128, 128, 128),
        (255, 0, 0),
        (0, 255, 0),
        (255, 255, 0),
        (0, 0, 255),
        (255, 0, 255),
        (0, 255, 255),
        (255, 255, 255),
    ];
    if i < 16 {
        return Some(base16[i as usize]);
    }
    // 16..231: 6×6×6 cube
    if (16..=231).contains(&i) {
        let v = i - 16;
        let ci = (v / 36) % 6;
        let cj = (v / 6) % 6;
        let ck = v % 6;
        let cube = [0, 95, 135, 175, 215, 255];
        return Some((cube[ci as usize], cube[cj as usize], cube[ck as usize]));
    }
    // 232..255: grayscale
    if (232..=255).contains(&i) {
        let g = 8 + (i - 232) * 10;
        return Some((g, g, g));
    }
    None
}

// ===== R2：呼吸/sin 波动（保留） =====

/// TUTOR-ANIM：呼吸/sin 波动——返回 0.85..1.15 之间的系数。
pub(crate) fn tutor_breath_coef(elapsed_ms: u64) -> f64 {
    let period_s = 1.6f64;
    let t = (elapsed_ms as f64 / 1000.0) / period_s;
    let phase = (t * std::f64::consts::TAU).sin();
    1.0 + phase * 0.15
}

// ===== TUTOR-BADGE：11 段境界徽章条（纯函数，零新 crate） =====

/// 单个境界徽章的数据：名称 + 从主题 token 解析出的背景色。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RankBadge {
    pub name: String,
    pub color: Color,
}

/// 境界 → 主题 token 回退链。自定义 `accent.gold` / `accent.bright` 若主题
/// 提供则优先（真仙=金光），否则回退到 opaline 标准 token 或 palette 名，
/// 最后才回退 16 色常量（不硬编码 RGB）。
fn rank_color_tokens(name: &str) -> &'static [&'static str] {
    match name {
        "入门" => &["text.muted"],
        "炼气" => &["accent.deep"],
        "筑基" => &["accent.tertiary"],
        "金丹" => &["accent.primary", "warning"],
        "元婴" => &["success"],
        "化神" => &["blue_dim", "info"],
        "炼虚" => &["accent.secondary"],
        "合体" => &["orange_dim", "warning"],
        "大乘" => &["yellow", "warning"],
        "渡劫" => &["error"],
        "真仙" => &["accent.gold", "yellow", "accent.primary"],
        _ => &["text.muted"],
    }
}

/// RANK-DOC P4：信息行升级符号（**仅信息行使用，徽章条不渲染符号**）。
/// 每项为 (境界, 主符号, 回退符号)；主符号显示宽度 > 1 时用回退，避免双宽破坏
/// 列对齐。`width < 40` 时整枚省略（调用方也已省略）。不改 `TutorRank.symbol`。
const INFO_RANK_SYMBOLS: &[(&str, &str, &str)] = &[
    ("入门", "∘", "○"),
    ("炼气", "◌", "○"),
    ("筑基", "▦", "▤"),
    ("金丹", "◉", "●"),
    ("元婴", "◎", "◉"),
    ("化神", "✦", "✧"),
    ("炼虚", "⟡", "◇"),
    ("合体", "⬥", "◆"),
    ("大乘", "✶", "✦"),
    ("渡劫", "ϟ", "↯"),
    ("真仙", "✵", "★"),
];

/// 取当前境界的信息行符号；极窄终端返回空串。纯函数。
pub(crate) fn rank_info_symbol(name: &str, width: usize) -> &'static str {
    if width < 40 {
        return "";
    }
    let Some((_, primary, fallback)) = INFO_RANK_SYMBOLS.iter().find(|(n, _, _)| *n == name) else {
        return "";
    };
    if unicode_width::UnicodeWidthStr::width(*primary) > 1 {
        fallback
    } else {
        primary
    }
}

/// 按境界名取主题色（主题未激活时回退 16 色）。
pub(crate) fn tutor_rank_theme_color(name: &str) -> Color {
    for token in rank_color_tokens(name) {
        if let Some(c) = crate::theme::color_token(token) {
            return c;
        }
    }
    tutor_rank_color(name)
}

/// 背景亮度（感知加权 0–1）。用于自动选黑/白前景，保证对比。
pub(crate) fn color_luminance(c: Color) -> f64 {
    let (r, g, b) = color_to_rgb(c).unwrap_or((128, 128, 128));
    (0.2126 * r as f64 + 0.7152 * g as f64 + 0.0722 * b as f64) / 255.0
}

/// 前景色：背景亮（luminance > 0.5）用黑字，否则白字。
/// 每个境界的前景色由此自动推导，不硬编码。
pub(crate) fn contrast_foreground(bg: Color) -> Color {
    if color_luminance(bg) > 0.5 {
        Color::Black
    } else {
        Color::White
    }
}

/// 把 RGB 三通道按系数缩放（呼吸：0.8–1.0 倍亮度）。非 RGB 颜色原样返回。
fn scale_luminance(c: Color, factor: f64) -> Color {
    match color_to_rgb(c) {
        Some((r, g, b)) => {
            let f = factor.clamp(0.0, 1.0);
            Color::Rgb(
                (r as f64 * f).round() as u8,
                (g as f64 * f).round() as u8,
                (b as f64 * f).round() as u8,
            )
        }
        None => c,
    }
}

/// 当前境界背景的呼吸亮度系数（0.8–1.0，1.6s 周期）。复用现有
/// `tutor_breath_coef`（0.85–1.15）线性映射，不新增时间源。
fn badge_breath_factor(elapsed_ms: u64) -> f64 {
    let coef = tutor_breath_coef(elapsed_ms);
    (0.8 + (coef - 0.85) / 0.30 * 0.2).clamp(0.8, 1.0)
}

/// TUTOR-BADGE-3：tutor 弹窗统一不透明底色（主题 surface/bg，回退 Black/White）。
/// 自定义 `surface` token 优先，其次 bg.base / bg.panel，均为主题 token，
/// 不硬编码具体 RGB；用户无需配置。
pub(crate) fn tutor_surface_style() -> Style {
    let bg = crate::theme::color_token("surface")
        .or_else(|| crate::theme::color_token("bg.base"))
        .or_else(|| crate::theme::color_token("bg.panel"))
        .unwrap_or(Color::Black);
    let fg = crate::theme::color_token("text.primary")
        .or_else(|| crate::theme::color_token("text.secondary"))
        .unwrap_or(Color::White);
    Style::new().bg(bg).fg(fg)
}

fn badge_muted_colors() -> (Color, Color) {
    let bg = crate::theme::color_token("bg.active")
        .or_else(|| crate::theme::color_token("bg.elevated"))
        .unwrap_or(Color::DarkGray);
    let fg = crate::theme::color_token("text.muted")
        .or_else(|| crate::theme::color_token("text.dim"))
        .unwrap_or(Color::Gray);
    (bg, fg)
}

/// 构造单个徽章的 Span（文本为「 境界名 」，前后各一空格）。
/// `i < current` 已达成：主题色背景 + luminance 对比前景；
/// `i == current` 当前：主题色背景呼吸 + 前景 shimmer；
/// `i > current` 未达成：灰背景 + 灰文字。
fn badge_spans(badge: &RankBadge, i: usize, current: usize, elapsed_ms: u64) -> Vec<Span<'static>> {
    let text = format!(" {} ", badge.name);
    let (muted_bg, muted_fg) = badge_muted_colors();
    if i > current {
        return vec![Span::styled(text, Style::new().fg(muted_fg).bg(muted_bg))];
    }
    if i < current {
        let fg = contrast_foreground(badge.color);
        return vec![Span::styled(
            text,
            Style::new()
                .fg(fg)
                .bg(badge.color)
                .add_modifier(Modifier::BOLD),
        )];
    }
    // 当前：背景呼吸到 80%–100%，前景扫光（永远保持对比）。
    let bg = scale_luminance(badge.color, badge_breath_factor(elapsed_ms));
    let base = contrast_foreground(badge.color);
    let peak = if color_luminance(badge.color) > 0.5 {
        Color::Rgb(48, 48, 48) // 亮底：仍为深字，扫过时略亮
    } else {
        Color::White // 暗底：白字，扫过时更亮
    };
    tutor_shimmer(&text, elapsed_ms, true, base, peak)
        .into_iter()
        .map(|s| Span::styled(s.content.into_owned(), s.style.bg(bg)))
        .collect()
}

/// TUTOR-BADGE-1：把 11 个境界渲染为带背景色的徽章条，按显示宽度自动换行，
/// 返回实际行数（进度区高度由此自适应）。纯函数：只传 `elapsed_ms`，零状态。
///
/// - `width` 为本区域可用宽度（含 2 列边框余量，内部按 `width - 2` 换行）；
/// - `width < 40` 降级为只显示当前境界及前后各一个，中间用 `…` 表示省略；
/// - 境界名绝不截断；单个徽章超宽时独占一行。
pub(crate) fn render_rank_badges(
    ranks: &[RankBadge],
    current: usize,
    elapsed_ms: u64,
    width: usize,
) -> Vec<Line<'static>> {
    if ranks.is_empty() {
        return Vec::new();
    }
    let cur = current.min(ranks.len() - 1);
    // 极窄终端：当前 ±1 段 + 省略号（不渲染全部 11 段）。
    if width < 40 {
        let start = cur.saturating_sub(1);
        let end = (cur + 1).min(ranks.len() - 1);
        let mut spans = Vec::new();
        let (muted_bg, muted_fg) = badge_muted_colors();
        if start > 0 {
            spans.push(Span::styled("…", Style::new().fg(muted_fg).bg(muted_bg)));
        }
        for (i, badge) in ranks.iter().enumerate().take(end + 1).skip(start) {
            spans.extend(badge_spans(badge, i, cur, elapsed_ms));
        }
        if end + 1 < ranks.len() {
            spans.push(Span::styled("…", Style::new().fg(muted_fg).bg(muted_bg)));
        }
        return vec![Line::from(spans)];
    }
    let max_cols = width.saturating_sub(2).max(1);
    let mut lines = Vec::new();
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut used = 0usize;
    for (i, badge) in ranks.iter().enumerate() {
        let badge_w = unicode_width::UnicodeWidthStr::width(format!(" {} ", badge.name).as_str());
        if used > 0 && used + badge_w > max_cols {
            lines.push(Line::from(std::mem::take(&mut spans)));
            used = 0;
        }
        used += badge_w;
        spans.extend(badge_spans(badge, i, cur, elapsed_ms));
    }
    if !spans.is_empty() {
        lines.push(Line::from(spans));
    }
    lines
}

/// M56-11：成就徽章——完成首模块 🏅 / 全模块 100% 🏆 / 零错题通过 ⭐。
/// 纯函数：按稳定 item id 判定，与进度文件版本无关。
/// M77-2/M86-4：满宽进度条色块。M86-4 起 UI 不再渲染进度条，保留纯函数供
/// 历史测试与主题对照使用。
#[allow(dead_code)]
pub(crate) fn tutor_bar_spans(pct: usize, width: usize) -> Vec<Span<'static>> {
    let filled = width.saturating_mul(pct.min(100)) / 100;
    let mut spans = Vec::with_capacity(2);
    if filled > 0 {
        spans.push(Span::styled(
            " ".repeat(filled),
            Style::new().bg(Color::DarkGray),
        ));
    }
    if filled < width {
        spans.push(Span::styled(
            " ".repeat(width - filled),
            Style::new().bg(Color::Black),
        ));
    }
    spans
}

/// M45-3c：删除确认居中弹窗矩形——宽取终端减边距（24–72），高按正文行数
/// +2 边框，小终端取终端本身。
pub(crate) fn confirm_rect(
    area: ratatui::layout::Rect,
    body_lines: usize,
) -> ratatui::layout::Rect {
    use ratatui::layout::Rect;
    let w = area.width.saturating_sub(4).clamp(area.width.min(24), 72);
    let h = (body_lines as u16 + 2).min(area.height);
    Rect {
        x: area.x + area.width.saturating_sub(w) / 2,
        y: area.y + area.height.saturating_sub(h) / 2,
        width: w.min(area.width),
        height: h,
    }
}

/// M46-10：删除确认列表固定高度（不全显示时右侧滚动条 + j/k 浏览）。
pub(crate) const CONFIRM_LIST_HEIGHT: usize = 6;

/// M46-10：yazi 风格删除确认弹窗内容——标题居中带 ⚠ 图标，标题下不再显示
/// 提示文字；待删除文件列表样式与双栏一致（图标 + 类型色 + 当前行反显），
/// 固定高度 + 右侧滚动条。纯函数便于测试。
pub(crate) fn confirm_dialog(
    permanent: bool,
    paths: &[std::path::PathBuf],
    remote: Option<&str>,
    cursor: usize,
    scroll: usize,
    width: u16,
) -> (String, Line<'static>, Vec<Line<'static>>) {
    let n = paths.len().max(1);
    let title = crate::i18n::confirm_delete_title(n, permanent);
    let mut lines: Vec<Line<'static>> = Vec::new();
    let start = scroll.min(n.saturating_sub(CONFIRM_LIST_HEIGHT));
    let thumb = (start * CONFIRM_LIST_HEIGHT / n).min(CONFIRM_LIST_HEIGHT - 1);
    // M48-11：滚动条列与文件名列分离，严格落在窗口右侧内缘。
    let name_width = (width as usize).saturating_sub(6).max(8);
    for row in 0..CONFIRM_LIST_HEIGHT {
        let idx = start + row;
        let mut spans: Vec<Span<'static>> = Vec::new();
        let bar = if n > CONFIRM_LIST_HEIGHT && row == thumb {
            "▮"
        } else if n > CONFIRM_LIST_HEIGHT {
            "│"
        } else {
            " "
        };
        if let Some(path) = paths.get(idx) {
            let icon = crate::icons::icon_for_active(path);
            let label = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string());
            let class = if path.is_dir() {
                crate::tab::FileTypeClass::Directory
            } else {
                crate::tab::FileTypeClass::Other
            };
            spans.push(Span::from(format!("{} ", icon.glyph)));
            let used = label.chars().count() + 2;
            spans.push(Span::styled(label, filetype_style(class)));
            spans.push(Span::from(" ".repeat(name_width.saturating_sub(used))));
        } else {
            spans.push(Span::from(" ".repeat(name_width + 2)));
        }
        spans.push(Span::from(bar.to_owned()));
        let line = Line::from(spans);
        lines.push(if idx == cursor {
            line.style(Style::new().add_modifier(Modifier::REVERSED))
        } else {
            line
        });
    }
    if let Some(r) = remote {
        lines.push(Line::from(format!("远端: {r}")));
    }
    (title, confirm_footer(), lines)
}

/// FIX-SA1-2：确认弹窗共用底栏（目录列表 / LiveFind / o 面板同源）。
pub(crate) fn confirm_footer() -> Line<'static> {
    let key_yes = Span::styled(
        " y ",
        Style::new()
            .bg(Color::Red)
            .fg(Color::White)
            .add_modifier(Modifier::BOLD),
    );
    let key_no = Span::styled(" n / Esc ", Style::new().add_modifier(Modifier::REVERSED));
    Line::from(vec![
        key_yes,
        Span::from(crate::i18n::confirm_footer_confirm()),
        key_no,
        Span::from(crate::i18n::confirm_footer_cancel()),
    ])
    .style(Style::new().bg(Color::DarkGray).fg(Color::White))
}

/// FIX-SA1-2：纯文本确认列表——固定高度 + 当前行反显 + 右侧模拟滚动条。
pub(crate) fn confirm_text_lines(
    texts: &[String],
    cursor: usize,
    scroll: usize,
    width: u16,
) -> Vec<Line<'static>> {
    let n = texts.len().max(1);
    let start = scroll.min(n.saturating_sub(CONFIRM_LIST_HEIGHT));
    let thumb = (start * CONFIRM_LIST_HEIGHT / n).min(CONFIRM_LIST_HEIGHT - 1);
    let name_width = (width as usize).saturating_sub(6).max(8);
    (0..CONFIRM_LIST_HEIGHT)
        .map(|row| {
            let idx = start + row;
            let bar = if n > CONFIRM_LIST_HEIGHT && row == thumb {
                "▮"
            } else if n > CONFIRM_LIST_HEIGHT {
                "│"
            } else {
                " "
            };
            let mut spans: Vec<Span<'static>> = Vec::new();
            if let Some(text) = texts.get(idx) {
                let label = clip_name(text, name_width.saturating_sub(2));
                spans.push(Span::from(format!("  {label}")));
                spans.push(Span::from(
                    " ".repeat(name_width.saturating_sub(label.chars().count() + 2)),
                ));
            } else {
                spans.push(Span::from(" ".repeat(name_width + 2)));
            }
            spans.push(Span::from(bar.to_owned()));
            let line = Line::from(spans);
            if idx == cursor {
                line.style(Style::new().add_modifier(Modifier::REVERSED))
            } else {
                line
            }
        })
        .collect()
}

/// FIX-SA1-2：共享确认弹窗外框（红框 + ⚠ 居中标题 + 底栏）。
fn render_confirm_box(frame: &mut Frame, title: String, lines: Vec<Line<'static>>) {
    let rect = confirm_rect(frame.area(), CONFIRM_LIST_HEIGHT + 3);
    frame.render_widget(ratatui::widgets::Clear, rect);
    let border = Style::new().fg(Color::Red).add_modifier(Modifier::BOLD);
    // ratatui 0.30：Title 结构体退役，标题居中用 Line::centered()。
    let centered = ratatui::text::Line::from(title).style(border).centered();
    let block = ratatui::widgets::Block::bordered()
        .title(centered)
        .border_style(border);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    // M48-11：底部状态栏与右侧滚动条都落在窗口内缘，形成完整窗口观感。
    let [body, foot] = ratatui::layout::Layout::vertical([
        ratatui::layout::Constraint::Min(1),
        ratatui::layout::Constraint::Length(1),
    ])
    .areas(inner);
    frame.render_widget(Paragraph::new(lines), body);
    frame.render_widget(Paragraph::new(confirm_footer()), foot);
}

fn render_confirm(
    frame: &mut Frame,
    paths: &[std::path::PathBuf],
    permanent: bool,
    remote: Option<&str>,
    cursor: usize,
    scroll: usize,
) {
    let rect = confirm_rect(frame.area(), CONFIRM_LIST_HEIGHT + 3);
    let (title, _footer, lines) =
        confirm_dialog(permanent, paths, remote, cursor, scroll, rect.width);
    render_confirm_box(frame, title, lines);
}

/// M50-1/M58-4：命令补全浮层——满宽、底部对齐；在可用空间内尽量显示全部候选，
/// 超出部分由滚动条指示（不再固定 ≤40% / 15 行）。
pub(crate) fn command_completion_rect(
    area: ratatui::layout::Rect,
    count: usize,
) -> ratatui::layout::Rect {
    // M112-1：补全高度不超过半屏（fzf 观感），候选多时靠滚动条/↑↓ 导航。
    let max_h = (area.height / 2).saturating_sub(2) as usize;
    let h = count
        .saturating_add(3)
        .clamp(5, max_h.max(5))
        .min(area.height.saturating_sub(2) as usize);
    ratatui::layout::Rect {
        x: area.x,
        y: area.y + area.height.saturating_sub(h as u16),
        width: area.width,
        height: h as u16,
    }
}

/// M58-6：多行外部命令预览行（仅含换行的候选才显示）。纯函数便于测试。
pub(crate) fn command_preview_lines(candidate: &str) -> Vec<String> {
    candidate.lines().map(str::to_owned).collect()
}

/// M58-4：选中索引对应的视口首行（自动滚动使其可见）。纯函数便于测试。
pub(crate) fn completion_offset(index: usize, total: usize, visible: usize) -> usize {
    index
        .saturating_sub(visible.saturating_sub(1))
        .min(total.saturating_sub(visible))
}

/// FIX-4：居中浮窗矩形——按终端自适应（60% 宽 / 50% 高），上限 80×20，
/// 小终端保底 30×8（不足时取终端本身），在区域内水平垂直居中。
pub(crate) fn centered_rect(area: ratatui::layout::Rect) -> ratatui::layout::Rect {
    use ratatui::layout::Rect;
    let w = (area.width * 60 / 100).clamp(30.min(area.width), 80.min(area.width));
    let h = (area.height * 50 / 100).clamp(8.min(area.height), 20.min(area.height));
    Rect {
        x: area.x + area.width.saturating_sub(w) / 2,
        y: area.y + area.height.saturating_sub(h) / 2,
        width: w,
        height: h,
    }
}

/// M45-5b：跳转选择器三段区域（输入行 / 列表 / 提示行）——render 与鼠标
/// 命中同源，避免分叉。列表段供点击选中测试。
pub(crate) fn jump_areas(area: ratatui::layout::Rect) -> [ratatui::layout::Rect; 3] {
    let popup = jump_rect(area);
    let inner = ratatui::widgets::Block::bordered().inner(popup);
    Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(3),
        Constraint::Length(1),
    ])
    .areas(inner)
}

/// M45-5b：选择器鼠标点击 → 可见项下标（仅列表段内命中，标题/输入/提示行
/// 与框外返回 None）。纯函数便于测试。
pub(crate) fn jump_click_index(area: ratatui::layout::Rect, col: u16, row: u16) -> Option<usize> {
    let list = jump_areas(area)[1];
    if col >= list.x && col < list.x + list.width && row >= list.y && row < list.y + list.height {
        Some((row - list.y) as usize)
    } else {
        None
    }
}

/// M21-E8：跳转选择器区域——80%×80% 居中（无全屏遮罩，双 pane 可见）。
pub(crate) fn jump_rect(area: ratatui::layout::Rect) -> ratatui::layout::Rect {
    use ratatui::layout::Rect;
    let w = (area.width * 80 / 100).max(1);
    let h = (area.height * 80 / 100).max(1);
    Rect {
        x: area.x + area.width.saturating_sub(w) / 2,
        y: area.y + area.height.saturating_sub(h) / 2,
        width: w,
        height: h,
    }
}

/// FIX-8：与 frecency 搜索区渲染同源的列表区域和纵向偏移。
pub(crate) fn frecency_list_offset(cursor: usize, height: usize) -> usize {
    if height == 0 || cursor < height {
        0
    } else {
        cursor + 1 - height
    }
}

/// FIX-SA1-4：搜索结果可见窗口（与 `frecency_click_index` 同源），
/// 只构造可见行以避免大目录每帧 O(N) 构建 ListItem。
pub(crate) fn live_find_visible_window(selected: usize, height: usize) -> (usize, usize) {
    (frecency_list_offset(selected, height), height)
}

/// FIX-GREP-PERF-1：搜索结果渲染行 → `filtered` 下标映射（grep 文件层标题为 `None`）。
/// render 与鼠标命中测试共用，消除文件层标题导致的点击行错位。
pub(crate) fn live_find_row_map(lf: &crate::state::LiveFindState) -> Vec<Option<usize>> {
    if lf.mode != crate::search::SearchKind::Grep {
        return (0..lf.filtered.len()).map(Some).collect();
    }
    let groups = lf.grep_groups();
    let mut map = Vec::with_capacity(if lf.folded {
        groups.len()
    } else {
        lf.filtered.len() + groups.len()
    });
    for (_, idxs) in groups {
        if !lf.folded {
            map.push(None); // 文件层标题行
            map.extend(idxs.into_iter().map(Some));
        } else {
            map.push(idxs.first().copied());
        }
    }
    map
}

/// FIX-GREP-PERF-1：鼠标点击 → `filtered` 下标（与 `render_live_find` 可见窗口同源）。
#[cfg(test)]
pub(crate) fn live_find_click_index(
    lf: &crate::state::LiveFindState,
    area: ratatui::layout::Rect,
    focus: crate::tab::Focus,
    col: u16,
    row: u16,
) -> Option<usize> {
    live_find_click_index_with(
        lf,
        area,
        crate::config::LayoutMode::Dual,
        focus,
        false,
        col,
        row,
    )
}

/// SINGLE-SEARCH-1：与 `search_layout_areas` 同源的鼠标行映射。
pub(crate) fn live_find_click_index_with(
    lf: &crate::state::LiveFindState,
    area: ratatui::layout::Rect,
    layout: crate::config::LayoutMode,
    focus: crate::tab::Focus,
    preview_active: bool,
    col: u16,
    row: u16,
) -> Option<usize> {
    let (focused, _) = search_layout_areas(area, layout, focus, false, preview_active);
    let list = left_list_area(false, focused);
    if col < list.x
        || col >= list.x.saturating_add(list.width)
        || row < list.y
        || row >= list.y.saturating_add(list.height)
    {
        return None;
    }
    let map = live_find_row_map(lf);
    let selected_row = map.iter().position(|m| *m == Some(lf.cursor)).unwrap_or(0);
    let start = frecency_list_offset(selected_row, list.height as usize);
    let abs_row = start + (row - list.y) as usize;
    map.get(abs_row).copied().flatten()
}

#[cfg(test)]
pub(crate) fn frecency_click_index(
    area: ratatui::layout::Rect,
    focus: crate::tab::Focus,
    fixed_side: bool,
    cursor: usize,
    col: u16,
    row: u16,
) -> Option<usize> {
    frecency_click_index_with(
        area,
        crate::config::LayoutMode::Dual,
        focus,
        fixed_side,
        false,
        cursor,
        col,
        row,
    )
}

/// SINGLE-SEARCH-1：与 `search_layout_areas` 同源的 frecency 面板鼠标行映射。
#[allow(clippy::too_many_arguments)]
pub(crate) fn frecency_click_index_with(
    area: ratatui::layout::Rect,
    layout: crate::config::LayoutMode,
    focus: crate::tab::Focus,
    fixed_side: bool,
    preview_active: bool,
    cursor: usize,
    col: u16,
    row: u16,
) -> Option<usize> {
    let (focused, _) = search_layout_areas(area, layout, focus, fixed_side, preview_active);
    // M47-5：frecency 面板与焦点栏目录区同几何（无边框，顶部 1 行路径/标题）。
    let list = left_list_area(false, focused);
    if col < list.x
        || col >= list.x.saturating_add(list.width)
        || row < list.y
        || row >= list.y.saturating_add(list.height)
    {
        return None;
    }
    Some(frecency_list_offset(cursor, list.height as usize) + (row - list.y) as usize)
}

/// MATCH-HILITE-1/2：Vim 风格 `search` / `cur_search` 独立主题 token，
/// 全局统一两级匹配样式。仅加粗不构成有效区分：回退 CurSearch 用橙底黑字 +
/// BOLD | UNDERLINED，Search 用黄底黑字；主题仅定义 Search 时 CurSearch 仍用回退。
pub(crate) fn query_match_style(is_current: bool) -> Style {
    let fallback = if is_current {
        Style::new()
            .fg(Color::Black)
            .bg(Color::Rgb(255, 165, 0))
            .add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
    } else {
        Style::new().fg(Color::Black).bg(Color::LightYellow)
    };
    let themed = crate::theme::style(if is_current { "cur_search" } else { "search" });
    let base = if themed.fg.is_some() || themed.bg.is_some() {
        themed.add_modifier(if is_current {
            Modifier::BOLD | Modifier::UNDERLINED
        } else {
            Modifier::empty()
        })
    } else {
        fallback
    };
    // 强制 CurSearch 与 Search 底色不同且可读，避免主题只给前景色导致区分失效。
    let search_bg = crate::theme::style("search").bg;
    let need_bg = if is_current {
        base.bg.is_none_or(|bg| Some(bg) == search_bg)
    } else {
        base.bg.is_none()
    };
    let base = if need_bg {
        base.bg(fallback.bg.unwrap_or(Color::LightYellow))
    } else {
        base
    };
    // FIX-SEARCH-OVERLAY-1：以绝对样式覆盖行级 REVERSED（光标/Visual 反显行仍
    // 一眼可辨，但匹配片段保持 Search/CurSearch 的原始 fg/bg，不被反转成黑底橙字）。
    base.fg(base.fg.unwrap_or(Color::Black))
        .remove_modifier(Modifier::REVERSED)
}

/// FIX-8：按 frecency 搜索词分段高亮所有路径匹配，复用文件列表搜索的
/// smart-case byte range 语义；多词命中片段合并，避免重复覆盖。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn highlight_query_spans(value: &str, query: &str) -> Vec<Span<'static>> {
    highlight_query_spans_styled(value, query, Style::new(), false)
}

/// MATCH-HILITE-1：`is_current` 为真时匹配片段加 BOLD（当前焦点匹配）。
pub(crate) fn highlight_query_spans_focused(
    value: &str,
    query: &str,
    base: Style,
    is_current: bool,
) -> Vec<Span<'static>> {
    highlight_query_spans_styled(value, query, base, is_current)
}

/// UX-FIX-1219：与 `highlight_query_spans` 相同，但未命中片段保留基础样式
///（结果列表名称沿用目录列表的文件类型前景色；匹配片段黄底黑字，焦点加粗）。
pub(crate) fn highlight_query_spans_styled(
    value: &str,
    query: &str,
    base: Style,
    is_current: bool,
) -> Vec<Span<'static>> {
    let mut ranges = Vec::new();
    for term in query.split_whitespace() {
        let mut offset = 0;
        while offset < value.len() {
            let rest = &value[offset..];
            let Some((start, end)) = crate::tab::match_range(rest, term) else {
                break;
            };
            let start = offset + start;
            let end = offset + end;
            ranges.push((start, end));
            offset = end.max(offset + 1);
        }
    }
    ranges.sort_unstable();
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (start, end) in ranges {
        if let Some(last) = merged.last_mut()
            && start <= last.1
        {
            last.1 = last.1.max(end);
        } else {
            merged.push((start, end));
        }
    }
    let mut spans = Vec::new();
    let mut pos = 0;
    for (start, end) in merged {
        if start > pos {
            spans.push(Span::styled(value[pos..start].to_owned(), base));
        }
        spans.push(Span::styled(
            value[start..end].to_owned(),
            query_match_style(is_current),
        ));
        pos = end;
    }
    if pos < value.len() {
        spans.push(Span::styled(value[pos..].to_owned(), base));
    }
    if spans.is_empty() {
        spans.push(Span::styled(value.to_owned(), base));
    }
    spans
}

/// FIX-PATH-MATCH-FIT：按显示预算裁剪长路径时保证查询命中片段完整可见
/// （smart-case 同 `match_range`），行首补 `...`；无命中回退 `clip_name`。
pub(crate) fn path_match_fit(path: &str, query: &str, budget: usize) -> String {
    if budget == 0 {
        return String::new();
    }
    let chars: Vec<char> = path.chars().collect();
    if chars.len() <= budget {
        return path.to_owned();
    }
    let Some((byte_s, byte_e)) = crate::tab::match_range(path, query) else {
        return clip_name(path, budget);
    };
    let ms = path[..byte_s].chars().count();
    let me = path[..byte_e].chars().count();
    let mlen = me.saturating_sub(ms);
    let prefix = "...";
    if mlen + prefix.chars().count() >= budget {
        return format!(
            "{prefix}{}",
            chars[ms..]
                .iter()
                .take(budget.saturating_sub(3))
                .collect::<String>()
        );
    }
    let content = budget - prefix.chars().count();
    let mut start = ms.saturating_sub(content / 3);
    if start + content < me {
        start = me.saturating_sub(content);
    }
    start = start.min(ms);
    let end = start.saturating_add(content).min(chars.len());
    format!(
        "{}{}",
        if start > 0 { prefix } else { "" },
        chars[start..end].iter().collect::<String>()
    )
}

/// M55-2：`O` 实时递归查找渲染——复用 frecency 的列表几何/图标/高亮。
/// SEARCH-UX-3：改为与 frecency 同一模型的「栏内结果面板」——列表占焦点栏、
/// 预览占对侧栏；标签栏与状态栏由主渲染照常绘制，对侧目录 pane 保持可见。
/// GREP-LAYER：匹配文本靠后截断，保证命中片段可见（行首补 `...`）。
pub(crate) fn grep_text_fit(text: &str, pattern: &str, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= width {
        return text.to_owned();
    }
    let pat: Vec<char> = pattern.chars().collect();
    let match_start = (!pat.is_empty() && pat.len() <= chars.len()).then(|| {
        (0..=chars.len() - pat.len())
            .find(|&i| chars[i..i + pat.len()] == pat[..])
            .unwrap_or(0)
    });
    let start = match_start.unwrap_or(chars.len().saturating_sub(width));
    if start > 0 && width >= 4 {
        let take = width - 3;
        let end = (start + take).min(chars.len());
        format!("...{}", chars[start..end].iter().collect::<String>())
    } else {
        chars[..width.min(chars.len())].iter().collect()
    }
}

pub(crate) fn render_live_find(
    frame: &mut Frame,
    state: &AppState,
    msg: Option<&str>,
    normal: bool,
    focus_viewer: bool,
) {
    let Some(lf) = state.live_find.as_ref() else {
        return;
    };
    let focus = state.active_tab().focus;
    // SEARCH-CONTRACT §4.2 + SINGLE-SEARCH-1：双栏与 frecency 同几何（忽略 layout）；
    // 单栏改用 search_layout_areas——列表/预览各自独占全宽主区。
    let layout = state.config.ui.layout();
    let single = layout == crate::config::LayoutMode::Single;
    let replace_viewer = crate::app::replace::viewer_in_live_find(state);
    let preview_active = if single {
        replace_viewer || (lf.preview_open && focus_viewer)
    } else {
        lf.preview_open || replace_viewer
    };
    let [tab_bar_area, _left, _right, status_area] = pane_layout(frame.area(), layout, false);
    let (list_area, preview_area) =
        search_layout_areas(frame.area(), layout, focus, false, preview_active);
    // 只清焦点栏：双栏对侧目录 pane 保持可见（不可交互）；单栏预览态列表零宽。
    frame.render_widget(ratatui::widgets::Clear, list_area);
    let tab_spans = tab_bar_spans(state, tab_bar_area.width, false);
    frame.render_widget(Paragraph::new(Line::from(tab_spans)), tab_bar_area);

    // SEARCH-CONTRACT：S2/S2' 画预览 pane（位置由 focus 决定；浏览未开启时无 pane）。
    if normal && preview_active {
        frame.render_widget(ratatui::widgets::Clear, preview_area);
        if replace_viewer {
            // REPLACE-3：会话内存中的当前文件（自绘标题「· 替换确认」）。
            crate::app::replace::render_viewer(frame, state, preview_area);
        } else if let Some(entry) = lf.selected().cloned() {
            // SEARCH-UX-4：不再外画「查看:」标题——render_view_path 自绘单行
            // `路径 · 预览`（与 frecency 面板同源）。
            // SEARCH-VIEWER-KEYS / GREP-HITLINE：把查看区滚动/搜索/命中行状态传给渲染器。
            let viewer_ok = lf.preview.path.as_deref() == Some(entry.path.as_path());
            let viewer = viewer_ok.then_some(&lf.preview);
            crate::app::preview::render_view_path(frame, state, &entry.path, preview_area, viewer);
        }
    }

    // 列表区（S1 或 S2 都在这里；焦点栏位置）。
    let [topline, inner] =
        Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(list_area);
    frame.render_widget(ratatui::widgets::Clear, topline);
    let badge_name = match lf.mode {
        crate::search::SearchKind::Grep => "GREP",
        _ => "FIND",
    };
    // FIX-FOCUS：焦点在列表时标题高亮（TopLineSel）；焦点在浏览区时标题灰（TopLine）。
    let title_base = if focus_viewer {
        vifm_style("TopLine")
    } else {
        vifm_style("TopLineSel")
    };
    if normal {
        let (label, tag) = match lf.mode {
            crate::search::SearchKind::Grep => ("Grep", "pattern"),
            _ => ("Find", "filter"),
        };
        let filter = if lf.query.is_empty() {
            String::new()
        } else {
            format!(" - [{tag} {}]", lf.query)
        };
        // FIX-A4-2：模式名只在状态栏 badge 显示，标题栏只留视图标签 + 过滤状态。
        let title = format!("{label}{filter}");
        frame.render_widget(
            Paragraph::new(Line::from(Span::from(title))).style(title_base),
            topline,
        );
    } else {
        // SEARCH-UNIFY：目录列表 / frecency / o/O S1 共用同一输入行组件。
        render_search_input_line(frame, topline, &lf.query, title_base);
    }
    let icon_width = icon_prefix('x', false, state.config.ui.icons)
        .chars()
        .count();
    let row_budget = (inner.width as usize)
        .saturating_sub(LIST_LEADING_BLANK.chars().count() + icon_width)
        .max(1);
    // FIX-A4-3：frecency/O/grep 的 Visual 选区与目录列表共用 visual_cursor /
    // visual_selected token（C02），锚点行与选区行样式可区分。
    let visual_range = lf.visual.map(|a| (a.min(lf.cursor), a.max(lf.cursor)));
    // FIX-SEARCH-OVERLAY-1：光标行高亮前置到 item 样式（先于 span 渲染），
    // 使匹配片段的 query_match_style 可移除 REVERSED 保持 Search/CurSearch 原底色。
    let list_highlight = if focus_viewer {
        Style::new().add_modifier(Modifier::DIM)
    } else {
        Style::new().add_modifier(Modifier::REVERSED)
    };
    let visual_style_for = |fi: Option<usize>, selected: bool| -> Style {
        let base = match fi {
            Some(i) if lf.visual == Some(i) => visual_cursor_style(true),
            Some(i) if visual_range.is_some_and(|(lo, hi)| i >= lo && i <= hi) => {
                visual_selected_style(true)
            }
            Some(i) if lf.tags.contains(&i) => selected_row_style(true),
            _ => Style::new(),
        };
        if selected {
            base.patch(list_highlight)
        } else {
            base
        }
    };
    // GREP-LAYER：grep 结果分层渲染；find 沿用单行路径列表。
    let (items, selected_row): (Vec<ListItem>, usize) = if lf.mode
        == crate::search::SearchKind::Grep
    {
        // FIX-GREP-PERF-1：行映射与鼠标命中同源，且只构造可见窗口内的 ListItem，
        // 避免大目录上万命中时每帧 O(N) 构建导致卡顿。
        let map = live_find_row_map(lf);
        let selected_row = map.iter().position(|m| *m == Some(lf.cursor)).unwrap_or(0);
        let (start, take) = live_find_visible_window(selected_row, inner.height as usize);
        let end = start.saturating_add(take);
        let groups = lf.grep_groups();
        let mut row_idx = 0usize;
        let mut items: Vec<ListItem> = Vec::with_capacity(take);
        for (path, idxs) in &groups {
            // 文件层：图标 + basename（折叠时为相对搜索根路径）+ 匹配数圆圈数字。
            if (start..end).contains(&row_idx) {
                let label = if lf.folded {
                    path.strip_prefix(&lf.root)
                        .unwrap_or(path)
                        .to_string_lossy()
                        .replace('\\', "/")
                } else {
                    path.file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.to_string_lossy().replace('\\', "/"))
                };
                let count_label = format!("({})", idxs.len());
                let name_budget = row_budget
                    .saturating_sub(count_label.chars().count() + 1)
                    .max(1);
                // GREP-BADGE：匹配数用 accent 色高亮、无背景。
                let accent = vifm_style("TopLine");
                let count_style = Style::new().fg(accent.fg.unwrap_or(Color::Cyan));
                let clipped_label = clip_name(&label, name_budget);
                let first_fi = idxs.first().copied();
                let file_row_reversed = (lf.folded && idxs.contains(&lf.cursor))
                    || first_fi.is_some_and(|i| {
                        lf.visual == Some(i)
                            || visual_range.is_some_and(|(lo, hi)| i >= lo && i <= hi)
                            || lf.tags.contains(&i)
                    });
                let path_style = if file_row_reversed {
                    Style::new()
                } else {
                    filetype_style(crate::tab::FileTypeClass::for_path(
                        &path.to_string_lossy(),
                        false,
                    ))
                };
                let mut spans = vec![
                    Span::from(LIST_LEADING_BLANK),
                    Span::from(icon_prefix(
                        crate::icons::icon_for_active(path).glyph,
                        false,
                        state.config.ui.icons,
                    )),
                ];
                spans.extend(highlight_query_spans_styled(
                    &clipped_label,
                    &lf.query,
                    path_style,
                    first_fi == Some(lf.cursor),
                ));
                spans.push(Span::styled(count_label, count_style));
                spans.push(Span::from(" "));
                items.push(ListItem::new(Line::from(spans)).style(visual_style_for(
                    first_fi,
                    (lf.folded && idxs.contains(&lf.cursor)) || first_fi == Some(lf.cursor),
                )));
            }
            row_idx += 1;
            if !lf.folded {
                // 匹配行层：缩进 + 行号高亮 + 冒号 + 匹配文本（靠后截断保匹配）。
                for &fi in idxs {
                    if (start..end).contains(&row_idx) {
                        let Some(item) = lf.all.get(fi) else {
                            row_idx += 1;
                            continue;
                        };
                        let ln = item.line.map(|n| n.to_string()).unwrap_or_default();
                        let prefix = format!("    {ln}: ");
                        let text_budget = row_budget.saturating_sub(prefix.chars().count()).max(1);
                        let shown = grep_text_fit(&item.text, &lf.query, text_budget);
                        let mut line_spans =
                            vec![Span::styled(prefix, Style::new().fg(Color::Cyan))];
                        line_spans.extend(highlight_query_spans_focused(
                            &shown,
                            &lf.query,
                            Style::new(),
                            fi == lf.cursor,
                        ));
                        items.push(
                            ListItem::new(Line::from(line_spans))
                                .style(visual_style_for(Some(fi), fi == lf.cursor)),
                        );
                    }
                    row_idx += 1;
                }
            }
        }
        (items, selected_row.saturating_sub(start))
    } else {
        let (start, take) = live_find_visible_window(lf.cursor, inner.height as usize);
        let items: Vec<ListItem> = lf
            .filtered
            .iter()
            .skip(start)
            .take(take)
            .map(|i| {
                let item = &lf.all[*i];
                let icon = crate::icons::icon_for_active(&item.path);
                // FIND-UNIFY：:find / O 结果显示相对搜索起始目录的路径。
                let shown = item
                    .path
                    .strip_prefix(&lf.root)
                    .unwrap_or(&item.path)
                    .to_string_lossy()
                    .replace('\\', "/");
                // FIX-PATH-MATCH-FIT：长路径裁剪保留命中片段（如末尾 yzw-login.html）。
                let display = path_match_fit(&shown, &lf.query, row_budget);
                // UX-FIX-1219：O/:find 名称与目录列表同源类型着色；选中行
                // 由整行反显接管，不叠前景色。
                let selected_row = (*i == lf.cursor && !focus_viewer)
                    || visual_range.is_some_and(|(lo, hi)| *i >= lo && *i <= hi);
                let path_style = if selected_row {
                    Style::new()
                } else {
                    filetype_style(crate::tab::FileTypeClass::for_path(
                        &item.path.to_string_lossy(),
                        false,
                    ))
                };
                let mut spans = vec![
                    Span::from(LIST_LEADING_BLANK),
                    Span::from(icon_prefix(icon.glyph, false, state.config.ui.icons)),
                ];
                spans.extend(highlight_query_spans_styled(
                    &display,
                    &lf.query,
                    path_style,
                    *i == lf.cursor,
                ));
                ListItem::new(Line::from(spans)).style(visual_style_for(Some(*i), *i == lf.cursor))
            })
            .collect();
        (items, lf.cursor.saturating_sub(start))
    };
    // FIX-SA1-4：可见窗口已按 start 截断，ListState 相对索引 + offset=0。
    let mut list_state = ListState::default()
        .with_selected((!items.is_empty()).then_some(selected_row))
        .with_offset(0);
    // FIX-SEARCH-OVERLAY-1：光标行高亮已前置到 item 样式（DIM/REVERSED）。
    frame.render_stateful_widget(
        List::new(items).highlight_style(Style::new()),
        inner,
        &mut list_state,
    );

    // STATUSLINE-3SEG：S1/S2/S3/S2'/S3' 统一走三段式状态栏，模式名显示在左段 badge。
    let badge = if let Some(visual) = lf.visual {
        // FIX-VISUAL-STATUS：Visual 模式名（SEARCH-CONTRACT §4.7b）。
        let _ = visual; // visual 判断仅用于 badge；选区长度在 body 里计算
        format!("{badge_name} VISUAL")
    } else if normal && focus_viewer {
        format!("{badge_name} VIEW")
    } else if normal {
        format!("{badge_name} NORMAL")
    } else {
        format!("{badge_name} SEARCH")
    };
    // FIX-VISUAL-STATUS：Visual 选区长度 + tags 数量追加到中段。
    let visual_hint = if let Some(anchor) = lf.visual {
        let lo = anchor.min(lf.cursor);
        let hi = anchor.max(lf.cursor);
        format!("  已选中 {} 项", hi - lo + 1)
    } else {
        String::new()
    };
    let tags_hint = if !lf.tags.is_empty() {
        format!("  已标记 {} 项", lf.tags.len())
    } else {
        String::new()
    };
    let hint = if !normal {
        // 左下角 `/` 搜索提示保留；只删按键操作提示（Enter 提交 / Esc 退出）。
        format!(
            "/{}  ·  匹配 {}/{} 项{}",
            lf.query,
            lf.filtered.len(),
            lf.all.len(),
            msg.map(|m| format!("  {m}")).unwrap_or_default()
        )
    } else if focus_viewer {
        // FIX-BROWSE-SEARCH：浏览区搜索激活时显示「当前匹配/总匹配」。
        // STATUS-HINT-REMOVE：删 Tab/Esc/w/n/N 按键提示，保留匹配计数与 cursor。
        if lf.preview.query.is_some() {
            let lines = state.preview_focus_lines().unwrap_or_default();
            let needle = lf.preview.query.as_deref().unwrap_or("").to_lowercase();
            let total = lines
                .iter()
                .filter(|l| l.to_lowercase().contains(&needle))
                .count();
            let cur = lf.preview.match_line + 1;
            format!(
                "{cur}/{total}  ·  cursor={}/{}",
                lf.cursor + 1,
                lf.filtered.len()
            )
        } else {
            format!("cursor={}/{}", lf.cursor + 1, lf.filtered.len())
        }
    } else {
        // STATUS-HINT-REMOVE：删 j/k/l/Tab/Esc 按键提示，保留结果计数与瞬时消息。
        format!(
            "{}/{} 项{}",
            lf.cursor + 1,
            lf.filtered.len(),
            msg.map(|m| format!("  ·  {m}")).unwrap_or_default()
        )
    };
    // SEARCH-CONTRACT §5：N/M 语义——S1/S2 用结果索引/结果数；S2' 用滚动行/总行。
    // U12：折叠时用「文件索引/文件总数」，展开时才用「匹配行索引/匹配行总数」。
    let (nm_now, nm_total) = if focus_viewer {
        (lf.preview.scroll + 1, lf.preview.line_count)
    } else if lf.folded && lf.mode == crate::search::SearchKind::Grep {
        let groups = lf.grep_groups();
        let file_idx = groups
            .iter()
            .position(|(_, idxs)| idxs.contains(&lf.cursor))
            .map(|g| g + 1)
            .unwrap_or(0);
        (file_idx, groups.len())
    } else {
        (
            if lf.filtered.is_empty() {
                0
            } else {
                lf.cursor + 1
            },
            lf.filtered.len(),
        )
    };
    let right = Some(Span::styled(
        format!(" {nm_now}/{nm_total} "),
        Style::new().add_modifier(Modifier::DIM),
    ));
    // REPLACE-3：:replace 流程期间中段改为输入行 / 进度提示（不新增模式名）。
    let mut body =
        crate::app::replace::status_body(state).unwrap_or_else(|| vec![Span::from(hint)]);
    // FIX-VISUAL-STATUS：追加 Visual 选区 + tags 反馈。
    if !visual_hint.is_empty() {
        body.push(Span::from(visual_hint));
    }
    if !tags_hint.is_empty() {
        body.push(Span::from(tags_hint));
    }
    // 覆盖主渲染已画的状态栏（LiveFind 分支不产出 badge/中段）。
    frame.render_widget(ratatui::widgets::Clear, status_area);
    frame.render_widget(
        statusline_three_segments(state, status_area.width, &badge, body, None, right),
        status_area,
    );
}

/// M23-6：Frecency Pane 渲染——焦点 pane 显示搜索+结果，对侧显示光标
/// 条目的快速预览（PreviewRenderer，文本 100 行截断 + 标记）。
#[cfg_attr(not(test), allow(dead_code))]
/// M107-5：frecency 删除/移除书签的弹出确认——与文件删除确认同风格
/// （红框 + ⚠ 标题 + y 反显），但作用于 frecency 记录而非文件。
fn render_frecency_confirm(frame: &mut Frame, confirm: &crate::tab::FrecencyConfirm) {
    // FIX-SA1-2：与目录列表/LiveFind 删除确认同一弹窗风格——选中总数、j/k 光标、
    // 右侧模拟滚动条（仅删除的是 frecency 记录，文案保留「条记录」）。
    let title = match confirm.action {
        crate::tab::FrecencyConfirmAction::Delete(_) => {
            format!("⚠ 是否删除选定的 {} 条记录", confirm.lines.len().max(1))
        }
        crate::tab::FrecencyConfirmAction::RemoveBookmark(_, _, _) => {
            format!("⚠ {}", confirm.title)
        }
    };
    let width = confirm_rect(frame.area(), CONFIRM_LIST_HEIGHT + 3).width;
    let lines = confirm_text_lines(&confirm.lines, confirm.cursor, confirm.scroll, width);
    render_confirm_box(frame, title, lines);
}

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn render_frecency_panes(frame: &mut Frame, state: &AppState) {
    render_frecency_panes_with_msg(frame, state, None);
}

pub(crate) fn render_frecency_panes_with_msg(
    frame: &mut Frame,
    state: &AppState,
    msg: Option<&str>,
) {
    let tab = state.active_tab();
    let pane = match &tab.pane_frecency {
        Some(p) => p,
        None => return,
    };
    // M49-1：预览固定右侧（默认）；动态对侧仅在 fixed_side=false 时保留。
    // SINGLE-SEARCH-1：单栏下列表/预览互斥占满主区，与目录列表 single_viewer 同源。
    let layout = state.config.ui.layout();
    let single = layout == crate::config::LayoutMode::Single;
    let replace_viewer = crate::app::replace::viewer_in_frecency(state);
    let preview_active = if single {
        replace_viewer || (pane.preview_open && pane.preview_focus)
    } else {
        state.config.preview.frecency_preview || pane.preview_open || replace_viewer
    };
    let [tab_bar_area, _left, _right, status_area] = pane_layout(frame.area(), layout, false);
    let (frec_area, preview_area) = search_layout_areas(
        frame.area(),
        layout,
        tab.focus,
        state.config.preview.fixed_side,
        preview_active,
    );
    let preview_area = if !single && pane.preview_zoom {
        zoomed_preview_area(frame.area())
    } else {
        preview_area
    };
    // M105-1：先清焦点侧整块区域，原列表条目的焦点高亮背景不得从
    // 搜索/预览层缝隙透出；对侧不清除，保持原目录面板可见（仅供查看）。
    frame.render_widget(ratatui::widgets::Clear, frec_area);
    // 标签栏照常渲染（M39-6 共享 spans：命名标签 + 溢出滚动）。
    let tab_spans = tab_bar_spans(state, tab_bar_area.width, false);
    frame.render_widget(Paragraph::new(Line::from(tab_spans)), tab_bar_area);

    // 焦点 pane：Frecency 搜索 UI。
    let visible = filter_frecency_pane(pane);
    // M105-2：标题栏即输入框——与 Normal 模式同尺寸（1 行），不再在底部预留
    // 3 行。单行空间不够画完整边框，退化为底横线表示输入态。
    let [topline, inner] =
        Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(frec_area);
    frame.render_widget(ratatui::widgets::Clear, topline);
    let title_base = vifm_style("TopLineSel");
    if pane.normal {
        // M107-4：Normal 标题显示当前过滤词（与目录栏 `[filter …]` 同源）。
        let filter = if pane.query.is_empty() {
            String::new()
        } else {
            format!(" - [filter {}]", pane.query)
        };
        // 焦点 pane 在双栏下约半屏宽，标题须精简才能显示 filter 信息。
        // FIX-A4-2：同上——标题栏不含 NORMAL/VISUAL 模式名。
        // RECENT-2：标题随 SortMode 显示 Frecency / Recent。
        let title = format!("{}{filter}", pane.sort_mode.label());
        frame.render_widget(
            Paragraph::new(Line::from(Span::from(title))).style(title_base),
            topline,
        );
    } else {
        // SEARCH-UNIFY：与 o/O S1 / 目录列表 `/` 共用输入行组件。
        render_search_input_line(frame, topline, &pane.query, title_base);
    }
    let frec_items: Vec<ListItem> = visible
        .iter()
        .enumerate()
        .map(|(idx, e)| {
            // M34-5：devicons 图标 + 全路径（替换 [目录]/[文件] 文本标记；
            // 目录条目路径补尾斜杠触发 devicons 文件夹图标；✦keyword 保留）。
            let icon_path = if e.topic == "dir" {
                std::path::PathBuf::from(format!("{}/", e.path))
            } else {
                std::path::PathBuf::from(&e.path)
            };
            let icon = crate::icons::icon_for_active(&icon_path);
            let bm = if e.keyword.is_empty() {
                String::new()
            } else {
                format!(" ✦{}", e.keyword)
            };
            // M107-2：得分列固定保留宽度，路径按剩余预算截断——否则长路径
            // 会把行尾得分挤出可视区，表现为「当前条目的分数没显示」。
            let score_text = format!("{:>8.4}", e.score);
            let icon_s = icon_prefix(icon.glyph, false, state.config.ui.icons);
            let used = LIST_LEADING_BLANK.chars().count()
                + icon_s.chars().count()
                + bm.chars().count()
                + score_text.len()
                + 1;
            let budget = (inner.width as usize).saturating_sub(used).max(4);
            // FIX-PATH-MATCH-FIT：长路径裁剪保留查询命中片段，避免 yzw 被截断。
            let path_text = path_match_fit(&e.path, &pane.query, budget);
            // M75-3：v 可视选择范围与当前光标同样反显。
            let in_visual = pane
                .visual
                .is_some_and(|a| (a.min(pane.cursor)..=a.max(pane.cursor)).contains(&idx));
            let selected = idx == pane.cursor || in_visual;
            // UX-FIX-1219：未选中行按目录列表同源文件名类型着色；选中行
            // 不叠加前景色，交给整行 REVERSED。
            let path_base = if selected {
                Style::new()
            } else {
                filetype_style(crate::tab::FileTypeClass::for_path(
                    &e.path,
                    e.topic == "dir",
                ))
            };
            let mut spans = vec![Span::from(LIST_LEADING_BLANK), Span::from(icon_s)];
            spans.extend(highlight_query_spans_styled(
                &path_text,
                &pane.query,
                path_base,
                idx == pane.cursor,
            ));
            spans.extend(highlight_query_spans_styled(
                &bm,
                &pane.query,
                path_base,
                idx == pane.cursor,
            ));
            // M111-2：选中行整行 REVERSED 会反转前景/背景；若得分 span 再设
            // Black 前景，反转后变成黑底黑字（黑块）。选中行不设前景色，交给
            // REVERSED 自动反色；未选中行用亮灰。
            spans.push(Span::styled(
                score_text,
                if selected {
                    Style::new()
                } else {
                    Style::new().fg(Color::Gray)
                },
            ));
            // FIX-A4-3：与目录列表同源 token（C02）——锚点 visual_cursor、
            // 其余选区 visual_selected、t 标记 selected_row_style。
            let visual_row_style = if pane.visual == Some(idx) {
                visual_cursor_style(true)
            } else if in_visual {
                visual_selected_style(true)
            } else if state.frecency_tags.contains(&idx) {
                selected_row_style(true)
            } else {
                Style::new()
            };
            // FIX-SEARCH-OVERLAY-1：选中行反显前置到 item 样式（先于 span 渲染），
            // 匹配片段的 query_match_style 可移除 REVERSED 保持 CurSearch 原底色。
            let row_style = if selected {
                visual_row_style.patch(Style::new().add_modifier(Modifier::REVERSED))
            } else {
                visual_row_style
            };
            ListItem::new(Line::from(spans)).style(row_style)
        })
        .collect();
    let list_offset = frecency_list_offset(pane.cursor, inner.height as usize);
    let mut list_state = ListState::default()
        .with_selected(Some(pane.cursor))
        .with_offset(list_offset);
    frame.render_stateful_widget(
        ratatui::widgets::List::new(frec_items),
        inner,
        &mut list_state,
    );

    // M76-3：默认不启动 frecency 预览，仅 w 开启后渲染。
    // REPLACE-3：:replace 确认流程期间对侧必定显示当前文件（定位到匹配处）。
    if preview_active && let Some(entry) = visible.get(pane.cursor) {
        // M105-1：预览区完整覆盖对侧（含原 pane 高亮），不留透明缝隙。
        frame.render_widget(ratatui::widgets::Clear, preview_area);
        let path = std::path::PathBuf::from(&entry.path);
        if replace_viewer {
            crate::app::replace::render_viewer(frame, state, preview_area);
        } else if pane.preview_metadata_only && !pane.preview_focus {
            let text = if let Some((w, h, fmt)) = crate::preview::image_dimensions(&path) {
                format!(
                    "{}\n尺寸: {}×{}\n格式: {}\n路径: {}",
                    crate::app::exec::file_info_text(&path, &entry.path),
                    w,
                    h,
                    fmt,
                    entry.path
                )
            } else {
                crate::app::exec::file_info_text(&path, &entry.path)
            };
            let lines: Vec<Line> = text.lines().map(Line::from).collect();
            frame.render_widget(
                Paragraph::new(lines).block(
                    ratatui::widgets::Block::bordered().title("预览 · 元数据（Tab 进入完整预览）"),
                ),
                preview_area,
            );
        } else {
            // UX-FIX-1219：非预览焦点时也传递滚动/搜索状态，使指针在预览区
            // 滚动（或列表滚轮同步）能实际反映到渲染。
            let viewer = crate::tab::ViewerState {
                scroll: pane.preview_scroll,
                line_count: 0,
                total_lines: 0,
                query: pane.preview_query.clone(),
                match_line: pane.preview_match,
                hex: false,
                page: 0,
                path: Some(path.clone()),

                g_pending: None,
                z_pending: false,
                zoom: false,
                visual: None,
                y_pending: false,
            };
            crate::app::preview::render_view_path(frame, state, &path, preview_area, Some(&viewer));
        }
    }
    // STATUSLINE-3SEG / STATUS-HINT-REMOVE：模式名走左段 badge；
    // 中段禁止常驻快捷键操作提示（原 j/k/dd/yn… 串与「Esc/Enter」串已移除），
    // 仅保留瞬时反馈（replace 进度 / ⚠ msg），其余为弹性空白。项数由右段 N/M 表达。
    let body = if let Some(spans) = crate::app::replace::status_body(state) {
        spans
    } else if let Some(m) = msg.filter(|m| !m.is_empty()) {
        vec![Span::styled(
            format!("⚠ {m}"),
            Style::new()
                .fg(Color::LightYellow)
                .add_modifier(Modifier::BOLD),
        )]
    } else {
        Vec::new()
    };
    frame.render_widget(
        statusline_three_segments(
            state,
            status_area.width,
            statusline_mode_name(tab),
            body,
            None,
            None,
        ),
        status_area,
    );
    // M107-5：删除/移除书签共用弹出确认，覆盖在面板之上。
    if let Some(confirm) = &pane.pending_confirm {
        render_frecency_confirm(frame, confirm);
    }
}

/// M56-3/4/5：向导模块列表 + 80% 欢迎对话框 + 进度状态栏。
/// `editing=true` 表示 `/` 输入态：列表按实时输入过滤，顶行显示光标。
fn render_tutor_list(
    frame: &mut Frame,
    state: &AppState,
    cursor: usize,
    search: Option<&str>,
    editing: bool,
) {
    // M100-1：窄屏 tutor 全宽面板/短提示（复用 M99 `narrow_threshold`）。
    let narrow = state.config.ui.narrow_threshold > 0
        && frame.area().width < state.config.ui.narrow_threshold;
    // M74-2：只清对话框矩形，并用不透明底色覆盖原文字，双栏上下文仍可见。
    let dialog = tutor_dialog_rect_for(frame.area(), narrow);
    frame.render_widget(ratatui::widgets::Clear, dialog);
    let modules = crate::tutor::builtin_modules();
    let filtered: Vec<_> = modules
        .iter()
        .filter(|m| {
            search.is_none_or(|q| {
                let q = q.to_lowercase();
                m.id.to_lowercase().contains(&q) || m.name.to_lowercase().contains(&q)
            })
        })
        .collect();
    let items: Vec<Line> = filtered
        .iter()
        .map(|m| {
            let total = m.items.len();
            let mastered = state
                .tutor_progress
                .get(&m.id)
                .map(|p| p.mastered.len())
                .unwrap_or(0);
            let label = tutor_progress_label(total, mastered);
            // M120-6：等级图标（进度标签）按掌握率着色；TUTOR-ANIM 加 Bold 让
            // 低境界 DarkGray 不那么淡（与境界标题同源）。
            let pct = mastered.saturating_mul(100).checked_div(total).unwrap_or(0);
            let label_style = Style::new()
                .fg(tutor_rank_color_for_pct(pct))
                .add_modifier(Modifier::BOLD);
            Line::from(vec![
                Span::styled(label, label_style),
                Span::from(if narrow {
                    format!(" {:<14} {}", m.id, m.name)
                } else {
                    format!(" {:<14} {} — {}", m.id, m.name, m.description)
                }),
            ])
        })
        .collect();
    // M118-16：弹窗边框用主题焦点/强调色（与其它 pane 同源）。
    // TUTOR-BADGE-3：弹窗底色用主题 surface/bg 铺满（Clear 之后绘制），
    // 保证下层目录列表不透过空白区；边框沿用焦点色。
    let block = ratatui::widgets::Block::bordered()
        .style(tutor_surface_style())
        .border_style(pane_border_style(true))
        .title(crate::i18n::tutor_guide(
            "dialog_title",
            "🎓 向导模式 (:tutor)",
        ));
    let inner = block.inner(dialog);
    frame.render_widget(block, dialog);
    // TUTOR-BADGE-2：进度区高度 = 徽章条实际行数 + 信息行 1 + 快捷键行 1
    // + 顶部 1 分割线；不再固定行数，也不预留空行。
    let (done, mods, mastered, total, pct) = tutor_overall_progress(&state.tutor_progress);
    let rank = tutor_rank(&state.tutor_progress);
    let anim_on = state.config.tutor.animation && std::env::var_os("NO_COLOR").is_none();
    // animation=false / NO_COLOR：elapsed_ms = 0 → 徽章条静态（不呼吸、不 shimmer）。
    let elapsed_ms = if anim_on { anim_elapsed_ms() } else { 0 };
    let badges: Vec<RankBadge> = TUTOR_RANKS
        .iter()
        .map(|(_, name, _)| RankBadge {
            name: (*name).to_owned(),
            color: tutor_rank_theme_color(name),
        })
        .collect();
    let badge_lines =
        render_rank_badges(&badges, rank.index, elapsed_ms, frame.area().width as usize);
    let status_h = (badge_lines.len() as u16 + 3).min(inner.height.saturating_sub(2));
    let [mut list_area, status_area] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(status_h)]).areas(inner);
    if let Some(q) = search {
        let [top, rest] =
            Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(list_area);
        let label = if editing {
            format!("/{q}▋  Enter=应用 Esc=清除")
        } else {
            format!("/{q}  Esc=清除")
        };
        frame.render_widget(Paragraph::new(label), top);
        list_area = rest;
    }
    let list = ratatui::widgets::List::new(items)
        .highlight_style(Style::new().add_modifier(Modifier::REVERSED))
        .highlight_symbol("▶ ");
    let mut list_state = ListState::default().with_selected(Some(cursor));
    frame.render_stateful_widget(list, list_area, &mut list_state);
    if status_area.height >= 3 {
        frame.render_widget(ratatui::widgets::Clear, status_area);
        frame.render_widget(
            ratatui::widgets::Block::new().style(tutor_surface_style()),
            status_area,
        );
        let divider = ratatui::layout::Rect {
            height: 1,
            ..status_area
        };
        let divider_color = pane_border_style(true).fg.unwrap_or(Color::DarkGray);
        frame.render_widget(
            Paragraph::new(Span::styled(
                "─".repeat(status_area.width as usize),
                Style::new().fg(divider_color),
            )),
            divider,
        );
        let body = ratatui::layout::Rect {
            y: status_area.y + 1,
            height: status_area.height.saturating_sub(1),
            ..status_area
        };
        let hint = if editing {
            if narrow {
                "↑↓ Enter Esc"
            } else {
                "↑↓=选择 Enter=应用 Esc=清除"
            }
        } else if narrow {
            "j/k Enter / q"
        } else {
            "j/k=选择 Enter/l=进入 /=搜索 d=重置 q/Esc=关闭"
        };
        // TUTOR-BADGE-2：徽章行 + 信息行 + 快捷键行，高度随徽章行数自适应。
        let n_badge = badge_lines
            .len()
            .min(body.height.saturating_sub(2) as usize);
        let mut constraints: Vec<Constraint> =
            (0..n_badge).map(|_| Constraint::Length(1)).collect();
        constraints.push(Constraint::Length(1)); // 信息行
        constraints.push(Constraint::Min(0)); // 快捷键行
        let rows = Layout::vertical(constraints).split(body);
        for (line, area) in badge_lines.iter().take(n_badge).zip(rows.iter()) {
            frame.render_widget(Paragraph::new(line.clone()), *area);
        }
        // TUTOR-BADGE-2：信息行——境界名 · 小阶段 · 模块 N/M · 功能点 N/M · 百分比。
        // 窄屏用紧凑分隔符避免溢出（境界名仍完整）。
        let rest = if frame.area().width >= 60 {
            format!(
                "{} · {} · 模块 {}/{} · 功能点 {}/{} · {}%",
                rank.name, rank.stage, done, mods, mastered, total, pct
            )
        } else {
            format!(
                "{}·{}·模块{}/{}·功能点{}/{}·{}%",
                rank.name, rank.stage, done, mods, mastered, total, pct
            )
        };
        // RANK-DOC P4（TUTOR-BADGE-2 附加项）：信息行境界名前的升级符号，
        // muted 前景、无背景；徽章条本身不渲染符号；<40 列省略。
        let mut info_spans: Vec<Span<'static>> = Vec::new();
        let symbol = rank_info_symbol(rank.name, frame.area().width as usize);
        if !symbol.is_empty() {
            let muted_fg = crate::theme::color_token("text.muted")
                .or_else(|| crate::theme::color_token("text.dim"))
                .unwrap_or(Color::DarkGray);
            info_spans.push(Span::styled(symbol.to_owned(), Style::new().fg(muted_fg)));
            info_spans.push(Span::from(" "));
        }
        info_spans.push(Span::from(rest));
        frame.render_widget(Paragraph::new(Line::from(info_spans)), rows[n_badge]);
        frame.render_widget(Paragraph::new(hint), rows[n_badge + 1]);
    }
}

/// CONTRACT-3/STATUSLINE-CONTRACT §2：状态栏 badge 背景——主题提供
/// `statusline_badge` 命名样式时优先（Light 主题适配入口），未提供时回退
/// 16 色 LightCyan 底黑字（与目录列表 Normal 历史视觉一致）。
pub(crate) fn statusline_badge_style() -> Style {
    let s = crate::theme::style("statusline_badge");
    if s.fg.is_some() || s.bg.is_some() {
        return s;
    }
    // STATUSLINE-3SEG：内置主题没有 `statusline_badge` 命名样式，改从主题
    // token 推导（与目录列表当前行同源），Dark/Light 自动适配；token 缺失
    // 才回退 16 色。
    if let (Some(bg), Some(fg)) = (
        crate::theme::color_token("bg.highlight"),
        crate::theme::color_token("text.primary"),
    ) {
        return Style::new().fg(fg).bg(bg);
    }
    Style::new().fg(Color::Black).bg(Color::LightCyan)
}

/// CONTRACT-3/STATUSLINE-CONTRACT §3：状态栏左段模式名（映射表唯一事实来源，
/// 此函数即映射表的代码形态）。
pub(crate) fn statusline_mode_name(tab: &crate::tab::Tab) -> &'static str {
    if let Some(p) = &tab.pane_frecency {
        // RECENT-2：模式名按 SortMode 映射（FRECENCY* ↔ RECENT*）。
        let recent = p.sort_mode == crate::tab::FrecencySortMode::Recent;
        if p.preview_focus {
            return if recent {
                "RECENT VIEW"
            } else {
                "FRECENCY VIEW"
            };
        }
        // FIX-VISUAL-STATUS：frecency Visual → FRECENCY VISUAL（SEARCH-CONTRACT §4.7b）。
        if p.visual.is_some() {
            return if recent {
                "RECENT VISUAL"
            } else {
                "FRECENCY VISUAL"
            };
        }
        return match (recent, p.normal) {
            (true, true) => "RECENT NORMAL",
            (true, false) => "RECENT SEARCH",
            (false, true) => "FRECENCY NORMAL",
            (false, false) => "FRECENCY SEARCH",
        };
    }
    if tab.preview_focus {
        return "VIEW";
    }
    if tab.focused_visual_range().is_some() {
        return "VISUAL";
    }
    "NORMAL"
}

/// CONTRACT-3/STATUSLINE-CONTRACT §2：焦点图标——◀ 焦点在左栏，▶ 右栏。
/// 预览区焦点时按查看器实际覆盖侧推导：frecency 预览固定在对侧 pane
/// （M86-2）；`:view` 覆盖侧由布局决定（pane_covered_by_viewer），覆盖
/// 单侧时取该侧，无法定侧（Single/PreviewBottom）时跟随焦点栏。
pub(crate) fn statusline_focus_icon(state: &AppState, tab: &crate::tab::Tab) -> &'static str {
    fn icon(f: crate::tab::Focus) -> &'static str {
        match f {
            crate::tab::Focus::Left => "◀",
            crate::tab::Focus::Right => "▶",
        }
    }
    if tab.pane_frecency.as_ref().is_some_and(|p| p.preview_focus) {
        return icon(match tab.focus {
            crate::tab::Focus::Left => crate::tab::Focus::Right,
            crate::tab::Focus::Right => crate::tab::Focus::Left,
        });
    }
    if tab.preview_focus {
        let layout = state.config.ui.layout();
        let covers = |p: crate::tab::Focus| pane_covered_by_viewer(layout, true, tab.focus, p);
        match (
            covers(crate::tab::Focus::Left),
            covers(crate::tab::Focus::Right),
        ) {
            (true, false) => return "◀",
            (false, true) => return "▶",
            _ => {}
        }
    }
    icon(tab.focus)
}

/// CONTRACT-3/STATUSLINE-CONTRACT §2：左段 badge span——`<焦点图标> <模式名>`，
/// 整体覆盖 badge 背景色。
fn statusline_badge_span(state: &AppState, tab: &crate::tab::Tab, name: &str) -> Span<'static> {
    // FILTER-ZDZF：类型过滤作为模式名旁的附加标签（不新增模式名）。
    let tag = tab.focused_type_filter().label();
    let tag = if tag.is_empty() {
        String::new()
    } else {
        format!(" · {tag}")
    };
    Span::styled(
        format!(" {} {name}{tag} ", statusline_focus_icon(state, tab)),
        statusline_badge_style(),
    )
}

/// STATUSLINE-CONTRACT §4：右段文件信息组——当前焦点栏条目 + 位置。
/// 从原 Normal 分支抽出，供所有模式共用（M124 的字段格式与宽度口径不变）。
fn statusline_file_info_span(
    state: &AppState,
    tab: &crate::tab::Tab,
    width: usize,
) -> Span<'static> {
    let date_fmt = if width >= 110 {
        ListDateFormat::Full
    } else {
        ListDateFormat::Short
    };
    let name_budget = width.saturating_sub(52).max(12);
    let (perm, owner, name_part) = if tab.on_parent_row {
        (String::new(), String::new(), String::new())
    } else {
        match tab.focused_entries().get(tab.focused_cursor()) {
            Some(item) => {
                let owner = match tab.focus {
                    crate::tab::Focus::Left => {
                        if let Location::Physical(base) = &tab.location {
                            crate::tab::owner_name(&base.join(&item.name))
                        } else {
                            String::new()
                        }
                    }
                    crate::tab::Focus::Right => {
                        if let Location::Physical(base) = &tab.right.location {
                            crate::tab::owner_name(&base.join(&item.name))
                        } else {
                            String::new()
                        }
                    }
                };
                let size = if item.is_dir {
                    "-".to_owned()
                } else {
                    crate::tab::format_size(item.size)
                };
                let shown = clip_name(&item.name, name_budget);
                // TUNE-UI-2：文件信息之间用空格分隔（去小圆点）。
                let name_part = format!("{} {} {}", shown, size, date_fmt.text(item.mtime));
                (crate::tab::rwx_string(&item.perm), owner, name_part)
            }
            None => (String::new(), String::new(), String::new()),
        }
    };
    let (pos, total) = if let Some((cur, tot, _)) = state.preview_status_counts() {
        (cur, tot)
    } else if let Some(pane) = &tab.pane_frecency {
        let visible = crate::app::exec::filter_frecency_pane(pane);
        (
            if visible.is_empty() {
                0
            } else {
                pane.cursor + 1
            },
            visible.len(),
        )
    } else {
        let total = tab.focused_entries().len();
        let pos = if total == 0 {
            0
        } else {
            tab.focused_cursor() + 1
        };
        (pos, total)
    };
    let mut parts = Vec::new();
    if !name_part.is_empty() {
        parts.push(name_part);
    }
    if !perm.is_empty() || !owner.is_empty() {
        parts.push(format!("{perm} {owner}").trim().to_owned());
    }
    // TUNE-UI-3：n/m 前加排序指示（目录列表 / frecency）；无排序概念的视图不加。
    // IMGUX：S2 多页图片/PDF 页指示前缀「页」。
    let sort_prefix = statusline_sort_prefix(state, tab);
    let page_prefix = if state.preview_page_counts().is_some() {
        "页 "
    } else {
        ""
    };
    // DOCKER-6：非运行容器只读——状态栏右段标明 `只读`。
    if let Location::Remote { remote, .. } = tab.focused_location()
        && state
            .remote_sessions
            .get(remote)
            .is_some_and(|b| b.is_read_only())
    {
        parts.push("只读".to_owned());
    }
    parts.push(match sort_prefix {
        Some(s) => format!("{s} {page_prefix}{pos}/{total}"),
        None => format!("{page_prefix}{pos}/{total}"),
    });
    // TUNE-UI-2：右段各信息块之间用空格分隔（去小圆点）。
    Span::styled(
        format!(" {} ", parts.join(" ")),
        Style::new().add_modifier(Modifier::DIM),
    )
}

/// DOCKER-UI-15 / STATUSLINE-CONTRACT §4：容器列表状态栏右段——
/// 显示当前高亮容器信息与容器排序指示，不读取加载前目录列表条目。
fn statusline_remote_info_span(
    list: &crate::app::remote_list::RemoteListState,
    width: usize,
) -> Span<'static> {
    let total = list.visible_indices().len();
    let cur = if total == 0 { 0 } else { list.cursor + 1 };
    let name_part = match list.selected() {
        Some(it) => {
            let shown = clip_name(it.display_name(), width.saturating_sub(30).max(10));
            format!("{shown} {} {}", it.source.label(), it.host)
        }
        None => String::new(),
    };
    let mut parts = Vec::new();
    if !name_part.is_empty() {
        parts.push(name_part);
    }
    let position = if list.preview.focused {
        let lines = list
            .selected()
            .map(crate::app::remote_list::RemoteListState::detail_lines)
            .unwrap_or_default();
        let total_lines = lines.len();
        let cur_line = if total_lines == 0 {
            0
        } else {
            list.preview.scroll.saturating_add(1).min(total_lines)
        };
        format!("{cur_line}/{total_lines}")
    } else {
        format!("{} {cur}/{total}", list.sort.indicator())
    };
    parts.push(position);
    Span::styled(
        format!(" {} ", parts.join(" ")),
        Style::new().add_modifier(Modifier::DIM),
    )
}

fn statusline_docker_info_span(
    list: &crate::app::docker_ui::DockerListState,
    width: usize,
) -> Span<'static> {
    let date_fmt = if width >= 110 {
        ListDateFormat::Full
    } else {
        ListDateFormat::Short
    };
    let name_budget = width.saturating_sub(40).max(12);
    let name_part = match list.selected() {
        Some(c) => {
            let shown = clip_name(&c.display_name(), name_budget);
            let size = c
                .size_rw
                .filter(|&n| n >= 0)
                .map(|n| crate::tab::format_size(n as u64))
                .unwrap_or_else(|| "—".to_owned());
            format!("{shown} {size} {}", date_fmt.text(c.created.max(0) as u64))
        }
        None => String::new(),
    };
    let total = list.visible_len();
    let cur = if total == 0 { 0 } else { list.cursor + 1 };
    let sort = list
        .sort
        .map(|s| format!("{}{}", s.field.label(), if s.desc { "↓" } else { "↑" }))
        .unwrap_or_else(|| "name↑".to_owned());
    let mut parts = Vec::new();
    if !name_part.is_empty() {
        parts.push(name_part);
    }
    parts.push(format!("{sort} {cur}/{total}"));
    Span::styled(
        format!(" {} ", parts.join(" ")),
        Style::new().add_modifier(Modifier::DIM),
    )
}

/// TUNE-UI-3：状态栏右段排序指示前缀。
/// 目录列表：首个 SortSpec → `name↑`/`mtime↓` 等（小写英文对齐 TUNE-UI 验收）。
/// frecency 面板：固定 `frecency↓`（仅降序）。
/// 搜索结果 / 替换 / 其它无排序概念视图：None（不加占位符）。
fn statusline_sort_prefix(state: &AppState, tab: &crate::tab::Tab) -> Option<String> {
    use crate::tab::SortField;
    // frecency / recent 面板仅降序（按 SortMode 显示排序字段）。
    if let Some(pane) = &tab.pane_frecency
        && state.preview_status_counts().is_none()
    {
        return Some(match pane.sort_mode {
            crate::tab::FrecencySortMode::Frecency => "frecency↓".to_owned(),
            crate::tab::FrecencySortMode::Recent => "recent↓".to_owned(),
        });
    }
    // 目录列表焦点栏全部排序字段（SORT-HINT-CLEAN-1）；无显式排序 = 默认名称升序（name↑）。
    let specs = tab.focused_sort().unwrap_or_default();
    if specs.is_empty() {
        return Some("name↑".to_owned());
    }
    Some(
        specs
            .iter()
            .map(|s| {
                let field = match s.field {
                    SortField::Name => "name",
                    SortField::Natural => "natural",
                    SortField::Mtime => "mtime",
                    SortField::Size => "size",
                    SortField::Ext => "ext",
                };
                format!("{}{}", field, if s.desc { "↓" } else { "↑" })
            })
            .collect::<Vec<_>>()
            .join(","),
    )
}

/// STATUSLINE-CONTRACT §1/§2/§4：所有模式共用的三段式状态栏——
/// `[左: badge] [中段: 弹性空白] [右: 文件信息组]`，右对齐整体右段。
pub(crate) fn statusline_three_segments(
    state: &AppState,
    width: u16,
    badge: &str,
    mut body: Vec<Span<'static>>,
    msg: Option<&str>,
    right_override: Option<Span<'static>>,
) -> Line<'static> {
    let tab = state.active_tab();
    let mut spans = Vec::with_capacity(body.len() + 5);
    spans.push(statusline_badge_span(state, tab, badge));
    spans.append(&mut body);
    if let Some(text) = msg.filter(|t| !t.is_empty()) {
        spans.push(Span::styled(
            format!("  [{text}]"),
            Style::new().add_modifier(Modifier::BOLD),
        ));
    }
    // PENDING-KEYS：待决前缀放右段最右（vim showcmd 位置）；先为它预留宽度，
    // 避免窄终端先裁掉前缀。
    let pending = state.pending_keys.clone();
    let pending_w = pending
        .as_ref()
        .map_or(0, |p| unicode_width::UnicodeWidthStr::width(p.as_str()) + 1);
    let right = right_override.unwrap_or_else(|| {
        statusline_file_info_span(state, tab, (width as usize).saturating_sub(pending_w))
    });
    let used: usize = spans
        .iter()
        .map(|sp| unicode_width::UnicodeWidthStr::width(sp.content.as_ref()))
        .sum();
    let right_w = unicode_width::UnicodeWidthStr::width(right.content.as_ref()) + pending_w;
    if (width as usize) > used + right_w {
        spans.push(Span::from(" ".repeat(width as usize - used - right_w)));
    }
    spans.push(right);
    if let Some(p) = pending {
        spans.push(Span::styled(
            format!(" {p}"),
            Style::new().add_modifier(Modifier::BOLD),
        ));
    }
    Line::from(spans)
}

/// DOCKER-UI-17：名称列三级亮度/颜色——运行中容器名带色加粗 > 已停止容器名低亮度灰 >
/// 镜像名灰（较 DOCKER-UI-16 的 DarkGray+DIM 提亮一档）；焦点反显行不硬编码暗前景。
fn docker_name_styles(
    run_state: crate::remote::docker::ContainerRunState,
    is_cursor: bool,
    dark: bool,
) -> (Style, Style) {
    use crate::remote::docker::ContainerRunState;
    let name = if is_cursor {
        match run_state {
            ContainerRunState::Stopped => Style::new().add_modifier(Modifier::DIM),
            _ => Style::new().add_modifier(Modifier::BOLD),
        }
    } else {
        match run_state {
            ContainerRunState::Running => Style::new()
                .fg(if dark {
                    Color::LightGreen
                } else {
                    Color::Green
                })
                .add_modifier(Modifier::BOLD),
            ContainerRunState::Stopped => Style::new().fg(Color::Gray),
            ContainerRunState::Other => Style::new().fg(Color::Yellow).add_modifier(Modifier::BOLD),
        }
    };
    let image = if is_cursor {
        Style::new().add_modifier(Modifier::DIM)
    } else {
        Style::new().fg(Color::DarkGray)
    };
    (name, image)
}

/// 容器列表锚定栏区域（DockerSelect / DockerConfirm / 排序对话框同源）。
fn docker_select_pane_area(area: ratatui::layout::Rect, state: &AppState) -> ratatui::layout::Rect {
    let [_, left, right, _] = pane_layout(area, state.config.ui.layout(), false);
    if state.active_tab().focus == crate::tab::Focus::Right {
        right
    } else {
        left
    }
}

pub(crate) fn render_docker_select_list(
    frame: &mut Frame,
    state: &AppState,
    list: &crate::app::docker_ui::DockerListState,
    pane_area: ratatui::layout::Rect,
    focused: bool,
) {
    frame.render_widget(ratatui::widgets::Clear, pane_area);
    let title_area = ratatui::layout::Rect {
        height: 1,
        ..pane_area
    };
    // DOCKER-UI-6：标题样式与目录列表顶部路径行同源（TopLineSel/TopLine
    // 整行铺底），不再硬编码青色加粗文字。
    let title_style = if focused {
        vifm_style("TopLineSel")
    } else {
        vifm_style("TopLine")
    };
    // DOCKER-UI-13：`/` 搜索态顶部显示下划线输入行；`=` 过滤态顶部保持
    // `docker://` 并附目录列表同源 `[filter: query]` 标记，`=query` 仅在状态栏中段。
    match &list.search {
        crate::app::docker_ui::DockerSearchState::Input { query } => {
            render_search_input_line(frame, title_area, query, title_style);
        }
        crate::app::docker_ui::DockerSearchState::FilterInput { query }
        | crate::app::docker_ui::DockerSearchState::Filtered { query } => {
            let title = path_line_text_fit("docker://".to_owned(), Some(query), title_area.width);
            frame.render_widget(
                Paragraph::new(Line::from(title)).style(title_style),
                title_area,
            );
        }
        _ => frame.render_widget(
            Paragraph::new(Line::from("docker://")).style(title_style),
            title_area,
        ),
    }
    if pane_area.height <= 1 {
        return;
    }
    let list_area = ratatui::layout::Rect {
        y: pane_area.y + 1,
        height: pane_area.height - 1,
        ..pane_area
    };
    let inner_w = list_area.width as usize;
    let dark = crate::theme::active_variant() != opaline::schema::ThemeVariant::Light;
    let narrow = state.config.ui.narrow_threshold > 0
        && frame.area().width < state.config.ui.narrow_threshold;
    let date_fmt = list_date_format(inner_w);
    let show_attrs = !narrow && state.config.ui.attrs_column && date_fmt.is_some();
    // DOCKER-UI-11：状态列条件/列宽预算完全复用目录列表（同宽同配置下 x 对齐）。
    let git_col = show_attrs && state.config.ui.git_column && inner_w >= 42;
    let show_source = list.mode != crate::remote::docker::DockerListMode::Regular;
    let name_budget = match (show_attrs, date_fmt) {
        (true, Some(fmt)) => list_name_budget(inner_w, git_col, fmt),
        _ => inner_w.saturating_sub(5 + LIST_LEADING_BLANK.len()),
    };
    const CONTAINER_ICON: char = '\u{f308}';
    // DOCKER-UI-12：搜索态高亮匹配子串（黄底黑字，与目录列表同源）。
    let active_query = list.search_query().map(str::trim).filter(|q| !q.is_empty());
    let visible = list.visible_indices();
    let total = visible.len();
    let view_h = list_area.height as usize;
    let mut start = list.scroll;
    if list.cursor < start {
        start = list.cursor;
    }
    if list.cursor >= start.saturating_add(view_h) && view_h > 0 {
        start = list.cursor + 1 - view_h;
    }
    let max_start = total.saturating_sub(view_h);
    start = start.min(max_start);
    let mut lines: Vec<Line<'static>> = Vec::new();
    for (pos, &idx) in visible.iter().enumerate().skip(start).take(view_h) {
        let Some(c) = list.containers.get(idx) else {
            continue;
        };
        let display = c.display_name();
        let clipped = clip_name(&display, name_budget.max(1));
        let state_color = match c.run_state {
            crate::remote::docker::ContainerRunState::Running => Color::Green,
            crate::remote::docker::ContainerRunState::Stopped => Color::DarkGray,
            crate::remote::docker::ContainerRunState::Other => Color::Yellow,
        };
        let mut spans: Vec<Span<'static>> = vec![
            Span::from(LIST_LEADING_BLANK),
            Span::from(format!("{CONTAINER_ICON} ")),
        ];
        // DOCKER-UI-16/17：名称列拆段——运行中容器名带色加粗、已停止低亮度灰、
        // 镜像名灰（提亮一档）；焦点行反显下保对比度。
        let (name_text, image_text) = match clipped.split_once(" (") {
            Some((n, rest)) => (n.to_owned(), format!(" ({rest}")),
            None => (clipped.clone(), String::new()),
        };
        let is_cursor = pos == list.cursor;
        let (name_style, image_style) = docker_name_styles(c.run_state, is_cursor, dark);
        let match_range = active_query.and_then(|q| crate::tab::match_range(&clipped, q));
        for (offset, part, base) in [
            (0, name_text.as_str(), name_style),
            (name_text.len(), image_text.as_str(), image_style),
        ] {
            if part.is_empty() {
                continue;
            }
            let end = offset + part.len();
            let local = match_range.and_then(|(s, e)| {
                let lo = s.max(offset);
                let hi = e.min(end);
                (lo < hi).then(|| (lo - offset, hi - offset))
            });
            match local {
                Some((s, e)) => {
                    if s > 0 {
                        spans.push(Span::styled(part[..s].to_owned(), base));
                    }
                    spans.push(Span::styled(
                        part[s..e].to_owned(),
                        query_match_style(is_cursor),
                    ));
                    if e < part.len() {
                        spans.push(Span::styled(part[e..].to_owned(), base));
                    }
                }
                None => spans.push(Span::styled(part.to_owned(), base)),
            }
        }
        // DOCKER-UI-12：记录状态列 span 区间，高亮时单独保色。
        let mut status_range = 0..0;
        if show_attrs {
            let display_w = unicode_width::UnicodeWidthStr::width(clipped.as_str());
            let pad = name_budget.saturating_sub(display_w);
            spans.push(Span::from(" ".repeat(pad)));
            if git_col {
                spans.push(Span::from(" "));
                // 状态列：左执行状态（不只靠颜色），右来源标识（常规模式空格）。
                let status_start = spans.len();
                spans.push(Span::styled(
                    c.run_state.icon().to_owned(),
                    Style::new().fg(state_color),
                ));
                if show_source {
                    let source_color = match c.source {
                        crate::remote::docker::ContainerSource::Regular => Color::Cyan,
                        crate::remote::docker::ContainerSource::Sudo => Color::Magenta,
                    };
                    spans.push(Span::styled(
                        c.source.marker().to_owned(),
                        Style::new().fg(source_color),
                    ));
                } else {
                    spans.push(Span::from(" "));
                }
                status_range = status_start..spans.len();
                spans.push(Span::from(" "));
            }
            let size_text = c
                .size_rw
                .map(|v| crate::tab::format_size(v.max(0) as u64))
                .unwrap_or_else(|| "—".to_owned());
            let attr = match date_fmt {
                Some(fmt) => {
                    let date_text = if c.created > 0 {
                        fmt.text(c.created as u64)
                    } else {
                        "—".to_owned()
                    };
                    format!("{size_text:>5} {date_text}")
                }
                None => format!("{size_text:>5}"),
            };
            spans.push(Span::styled(attr, Style::new().add_modifier(Modifier::DIM)));
        }
        let mut line = Line::from(spans);
        if pos == list.cursor {
            // DOCKER-UI-12：整行高亮保持既有反显/失焦语义，但状态列两格清除
            // REVERSED 并给同源高亮背景，避免绿色 ● 被反显成黑色。
            let hl = selected_row_style(focused);
            line = line.style(hl);
            let status_bg = if focused {
                Color::White
            } else {
                Color::Rgb(40, 60, 90)
            };
            for (i, span) in line.spans.iter_mut().enumerate() {
                if status_range.contains(&i) {
                    span.style = span.style.patch(
                        Style::new()
                            .bg(status_bg)
                            .remove_modifier(Modifier::REVERSED),
                    );
                }
            }
        }
        lines.push(line);
    }
    if lines.is_empty() {
        let text = if !matches!(&list.search, crate::app::docker_ui::DockerSearchState::Off) {
            "无匹配"
        } else {
            "（无容器）"
        };
        lines.push(Line::from(Span::styled(
            text,
            Style::new().add_modifier(Modifier::DIM),
        )));
    }
    frame.render_widget(Paragraph::new(lines), list_area);
}

/// REMOTE-CONTRACT §3：远端列表锚定栏区域与渲染（栏内面板，标题 TopLineSel/TopLine）。
fn remote_select_pane_area(area: ratatui::layout::Rect, state: &AppState) -> ratatui::layout::Rect {
    let [_, left, right, _] = pane_layout(area, state.config.ui.layout(), false);
    if state.active_tab().focus == crate::tab::Focus::Right {
        right
    } else {
        left
    }
}

/// 在列单元格内对匹配关键词做两级高亮，返回高亮 span 的下标（供反显行覆盖）。
fn push_match_cell(
    spans: &mut Vec<Span<'static>>,
    text: &str,
    width: usize,
    right: bool,
    base: Style,
    query: Option<&str>,
    is_cur: bool,
) -> Option<usize> {
    let pad = width.saturating_sub(text.chars().count());
    let range = query.and_then(|q| crate::tab::match_range(text, q));
    let Some((s, e)) = range else {
        let cell = if right {
            format!("{}{}", " ".repeat(pad), text)
        } else {
            format!("{}{}", text, " ".repeat(pad))
        };
        spans.push(Span::styled(cell, base));
        return None;
    };
    let idx = spans.len();
    let before = &text[..s];
    let hit = &text[s..e];
    let after = &text[e..];
    if right {
        spans.push(Span::styled(" ".repeat(pad), base));
    }
    if !before.is_empty() {
        spans.push(Span::styled(before.to_owned(), base));
    }
    spans.push(Span::styled(hit.to_owned(), query_match_style(is_cur)));
    if !after.is_empty() {
        spans.push(Span::styled(after.to_owned(), base));
    }
    if !right {
        spans.push(Span::styled(" ".repeat(pad), base));
    }
    Some(idx + usize::from(right) + usize::from(!before.is_empty()))
}

pub(crate) fn render_remote_list(
    frame: &mut Frame,
    state: &AppState,
    list: &crate::app::remote_list::RemoteListState,
    pane_area: ratatui::layout::Rect,
    focused: bool,
) {
    frame.render_widget(ratatui::widgets::Clear, pane_area);
    let title_area = ratatui::layout::Rect {
        height: 1,
        ..pane_area
    };
    let title_style = if focused {
        vifm_style("TopLineSel")
    } else {
        vifm_style("TopLine")
    };
    // REMOTE-UX-8：内联连接过渡（顶部标题路径 + `../` 首行连接信息，非弹出式）。
    if focused
        && let Some(conn) = state.remote_connecting.as_ref()
        && conn.tab_id == state.active
        && conn.anchor == state.active_tab().focus
    {
        frame.render_widget(
            Paragraph::new(Line::from(format!("{}:/", conn.name))).style(title_style),
            title_area,
        );
        if pane_area.height > 1 {
            let body_area = ratatui::layout::Rect {
                y: pane_area.y + 1,
                height: pane_area.height - 1,
                ..pane_area
            };
            let mut lines = vec![crate::app::remote_list::connecting_line(
                &conn.name,
                conn.error.as_deref(),
            )];
            lines.extend((1..body_area.height as usize).map(|_| Line::from(String::new())));
            frame.render_widget(Paragraph::new(lines), body_area);
        }
        return;
    }
    match &list.search {
        crate::app::remote_list::RemoteSearchState::Input { query } => {
            render_search_input_line(frame, title_area, query, title_style);
        }
        crate::app::remote_list::RemoteSearchState::FilterInput { query }
        | crate::app::remote_list::RemoteSearchState::Filtered { query } => {
            let line = path_line_text_fit("remote://".to_owned(), Some(query), title_area.width);
            frame.render_widget(
                Paragraph::new(Line::from(line)).style(title_style),
                title_area,
            );
        }
        _ => frame.render_widget(
            Paragraph::new(Line::from("remote://")).style(title_style),
            title_area,
        ),
    }
    if pane_area.height <= 1 {
        return;
    }
    let list_area = ratatui::layout::Rect {
        y: pane_area.y + 1,
        height: pane_area.height - 1,
        ..pane_area
    };
    let inner_w = list_area.width as usize;
    let visible = list.visible_indices();
    const REMOTE_ICON: char = '\u{f233}';
    let prefix_w = LIST_LEADING_BLANK.len() + 2; // 留白 + 图标 + 空格
    let source_w = 4; // toml / ssh / temp 左对齐固定宽
    let gap = 2; // 来源列与 IP 列各 1 空格
    let ip_w = (inner_w / 3)
        .clamp(8, 16)
        .min(inner_w.saturating_sub(prefix_w + source_w + gap + 6))
        .max(1);
    let name_w = inner_w
        .saturating_sub(prefix_w + source_w + gap + ip_w)
        .max(1);
    let view_h = list_area.height as usize;
    let total = visible.len();
    let mut start = list.scroll;
    if list.cursor < start {
        start = list.cursor;
    }
    if list.cursor >= start.saturating_add(view_h) && view_h > 0 {
        start = list.cursor + 1 - view_h;
    }
    start = start.min(total.saturating_sub(view_h));
    let mut lines: Vec<Line<'static>> = Vec::new();
    if total == 0 {
        lines.push(Line::from("  无已配置远端（:remote user@ip 临时连接）"));
    } else {
        for (pos, &idx) in visible.iter().enumerate().skip(start).take(view_h) {
            let Some(it) = list.items.get(idx) else {
                continue;
            };
            let is_cursor = pos == list.cursor;
            let in_visual = list
                .visual_range()
                .is_some_and(|(lo, hi)| pos >= lo && pos <= hi);
            let is_tagged = list.tags.contains(&it.name);
            let name = clip_name(it.display_name(), name_w);
            let ip = clip_name(&it.host, ip_w);
            let source_color = match it.source {
                crate::remote::config::RemoteSource::Toml => Color::Cyan,
                crate::remote::config::RemoteSource::Ssh => Color::Yellow,
                crate::remote::config::RemoteSource::Temp => Color::DarkGray,
                crate::remote::config::RemoteSource::Adb => Color::Green,
                crate::remote::config::RemoteSource::Mtp => Color::Magenta,
            };
            let mut spans: Vec<Span<'static>> = vec![
                Span::from(LIST_LEADING_BLANK),
                Span::from(format!("{REMOTE_ICON} ")),
            ];
            // `/` incsearch：只在可见列（名称/来源/IP）检索并高亮匹配关键词。
            let match_q = list.search.query().map(str::trim).filter(|q| !q.is_empty());
            let is_cur_match = list.current_match_pos() == Some(pos);
            let mut match_indices: Vec<usize> = Vec::new();
            if let Some(idx) = push_match_cell(
                &mut spans,
                &name,
                name_w,
                false,
                Style::default(),
                match_q,
                is_cur_match,
            ) {
                match_indices.push(idx);
            }
            spans.push(Span::from(" "));
            if let Some(idx) = push_match_cell(
                &mut spans,
                it.source.label(),
                source_w,
                false,
                Style::new().fg(source_color),
                match_q,
                is_cur_match,
            ) {
                match_indices.push(idx);
            }
            spans.push(Span::from(" "));
            if let Some(idx) = push_match_cell(
                &mut spans,
                &ip,
                ip_w,
                true,
                Style::new().add_modifier(Modifier::DIM),
                match_q,
                is_cur_match,
            ) {
                match_indices.push(idx);
            }
            // C02 / LIST-CONTRACT：t 标记复用目录列表 selected_row_style 整行 token。
            if is_tagged {
                let tag_style = selected_row_style(focused);
                for s in &mut spans {
                    s.style = s.style.patch(tag_style);
                }
            }
            if is_cursor || in_visual {
                let rev = if is_cursor && in_visual {
                    Style::new()
                        .bg(Color::DarkGray)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::new().add_modifier(Modifier::REVERSED)
                };
                for s in &mut spans {
                    s.style = s.style.patch(rev);
                }
            } else if !focused {
                for s in &mut spans {
                    s.style = s.style.patch(Style::new().add_modifier(Modifier::DIM));
                }
            }
            // FIX-SEARCH-OVERLAY-1：反显行匹配片段以 CurSearch/Search 原底色覆盖。
            for idx in match_indices {
                if let Some(s) = spans.get_mut(idx) {
                    s.style = query_match_style(is_cur_match);
                }
            }
            lines.push(Line::from(spans));
        }
    }
    frame.render_widget(Paragraph::new(lines), list_area);
}

/// REMOTE-CONTRACT §5.5：对侧只读配置详情区（复用 `render_view_box` 与 `PreviewNav`）。
fn render_remote_preview_pane(
    frame: &mut Frame,
    list: &crate::app::remote_list::RemoteListState,
    area: ratatui::layout::Rect,
) {
    let Some(item) = list.selected() else { return };
    let title = format!("{} · 预览", item.display_name());
    let (_, inner) =
        crate::app::preview::render_view_box(frame, area, &title, list.preview.focused);
    if inner.height == 0 || inner.width == 0 {
        return;
    }
    let lines = crate::app::remote_list::RemoteListState::detail_lines(item);
    let h = inner.height as usize;
    let start = list.preview.scroll.min(lines.len().saturating_sub(1));
    let needle = list
        .preview
        .query
        .as_deref()
        .map(str::trim)
        .filter(|q| !q.is_empty());
    let rows: Vec<Line<'static>> = lines
        .iter()
        .skip(start)
        .take(h)
        .map(|l| {
            let mut spans = vec![Span::from(l.clone())];
            if let Some(q) = needle
                && let Some((s, e)) = crate::tab::match_range(l, q)
            {
                spans = vec![
                    Span::from(l[..s].to_owned()),
                    Span::styled(
                        l[s..e].to_owned(),
                        Style::new()
                            .bg(Color::Yellow)
                            .fg(Color::Black)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::from(l[e..].to_owned()),
                ];
            }
            Line::from(spans)
        })
        .collect();
    frame.render_widget(Paragraph::new(rows), inner);
}

/// REMOTE-CONTRACT §7 / REMOTE-UX-4：委托通用表单组件渲染（表格线 + 底栏按键提示）。
fn render_remote_form(
    frame: &mut Frame,
    state: &AppState,
    form: &crate::app::remote_form::RemoteFormState,
    list: &crate::app::remote_list::RemoteListState,
) {
    let pane_area = remote_select_pane_area(frame.area(), state);
    if pane_area.width > 0 && pane_area.height > 0 {
        render_remote_list(frame, state, list, pane_area, false);
    }
    let title = match form.mode {
        crate::app::remote_form::FormMode::Add => "新增远端",
        crate::app::remote_form::FormMode::Edit => "编辑远端",
    };
    let mode_hint = if form.form.insert {
        " [INSERT]"
    } else {
        " [NORMAL]"
    };
    crate::app::form::render_form(frame, &format!("{title}{mode_hint}"), &form.form);
}

/// REMOTE-CONTRACT §7.4：删除配置确认框（与目录列表共享 `confirm_text_lines` / `render_confirm_box`）。
fn render_remote_delete_confirm(
    frame: &mut Frame,
    state: &AppState,
    list: &crate::app::remote_list::RemoteListState,
    indices: &[usize],
    cursor: usize,
    scroll: usize,
) {
    let pane_area = remote_select_pane_area(frame.area(), state);
    if pane_area.width > 0 && pane_area.height > 0 {
        render_remote_list(frame, state, list, pane_area, false);
    }
    let visible = list.visible_indices();
    let texts: Vec<String> = indices
        .iter()
        .filter_map(|&pos| visible.get(pos))
        .filter_map(|&idx| list.items.get(idx))
        .map(|it| format!("{} [{}] {}", it.display_name(), it.source.label(), it.host))
        .collect();
    let rect = confirm_rect(frame.area(), CONFIRM_LIST_HEIGHT + 3);
    let lines = confirm_text_lines(&texts, cursor, scroll, rect.width);
    let title = format!("⚠ 是否删除选定的 {} 条远端配置（仅本地）", texts.len());
    render_confirm_box(frame, title, lines);
}

/// REMOTE-UX-3：首连指纹确认居中弹窗（OV-1/2/4，只清自身矩形）。
fn render_remote_fingerprint_overlay(frame: &mut Frame, name: &str, fp: &str) {
    let popup = confirm_rect(frame.area(), 6);
    let surface = tutor_surface_style();
    frame.render_widget(ratatui::widgets::Clear, popup);
    frame.render_widget(ratatui::widgets::Block::new().style(surface), popup);
    let key_y = Span::styled(
        " y ",
        Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD),
    );
    let key_n = Span::styled(" n / Esc ", Style::new().add_modifier(Modifier::REVERSED));
    let lines = vec![
        Line::from(format!("远端: {name}")),
        Line::from(format!("主机指纹: {fp}")),
        Line::from(""),
        Line::from(vec![
            key_y,
            Span::from(" 接受并写入 known_hosts   "),
            key_n,
            Span::from(" 拒绝"),
        ]),
    ];
    frame.render_widget(
        Paragraph::new(lines).style(surface).block(
            ratatui::widgets::Block::bordered()
                .border_type(ratatui::widgets::BorderType::Rounded)
                .style(surface)
                .border_style(pane_border_style(true))
                .title("主机指纹确认"),
        ),
        popup,
    );
}

/// REMOTE-UX-3：远端口令输入居中弹窗（masked 显示，OV-1/2/4）。
fn render_remote_pass_overlay(frame: &mut Frame, name: &str, input: &str) {
    let popup = confirm_rect(frame.area(), 6);
    let surface = tutor_surface_style();
    frame.render_widget(ratatui::widgets::Clear, popup);
    frame.render_widget(ratatui::widgets::Block::new().style(surface), popup);
    let masked = "*".repeat(input.chars().count());
    let key_enter = Span::styled(" Enter ", Style::new().add_modifier(Modifier::REVERSED));
    let key_esc = Span::styled(" Esc ", Style::new().add_modifier(Modifier::REVERSED));
    let lines = vec![
        Line::from(format!("远端: {name}")),
        Line::from(format!("口令: {masked}▋")),
        Line::from(""),
        Line::from(vec![
            key_enter,
            Span::from(" 连接   "),
            key_esc,
            Span::from(" 取消（口令不落盘）"),
        ]),
    ];
    frame.render_widget(
        Paragraph::new(lines).style(surface).block(
            ratatui::widgets::Block::bordered()
                .border_type(ratatui::widgets::BorderType::Rounded)
                .style(surface)
                .border_style(pane_border_style(true))
                .title("远端口令"),
        ),
        popup,
    );
}

/// MSGLOG：日志正文内容区矩形（与 render_view_box 标题 1 行 + 边框 1 行同源），
/// 供鼠标拖选复制裁剪。
pub(crate) fn messages_content_rect(area: ratatui::layout::Rect) -> ratatui::layout::Rect {
    use ratatui::layout::{Constraint, Layout};
    let [body_area, _] = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(area);
    ratatui::layout::Rect {
        x: body_area.x.saturating_add(1),
        y: body_area.y.saturating_add(2),
        width: body_area.width.saturating_sub(2),
        height: body_area.height.saturating_sub(4),
    }
}

/// MSGLOG-UX-1：`:messages` 进程内操作日志只读视图——完全复用 `w` 文本预览的
/// `render_text_viewer_lines`（行号 gutter、日志语法高亮、Search/CurSearch、粘性视口）。
fn render_messages_overlay(frame: &mut Frame, state: &AppState, mode: &InputMode) {
    use ratatui::widgets::Paragraph;
    let area = frame.area();
    if area.height < 4 {
        return;
    }
    frame.render_widget(ratatui::widgets::Clear, area);
    let [body_area, status_area] = ratatui::layout::Layout::vertical([
        ratatui::layout::Constraint::Min(1),
        ratatui::layout::Constraint::Length(1),
    ])
    .areas(area);
    let lines = state.messages.lines();
    let input = match mode {
        InputMode::MessagesSearch { input, .. } => Some(input.as_str()),
        _ => None,
    };
    let (scroll, query, match_index, visual, sel_start, sel_end) = match mode {
        InputMode::MessagesView {
            scroll,
            query,
            match_index,
            visual,
            ..
        } => {
            let (a, b) = match visual {
                Some(anchor) => (
                    (*anchor).min(lines.len().saturating_sub(1)),
                    (*scroll).min(lines.len().saturating_sub(1)),
                ),
                None => (usize::MAX, usize::MAX),
            };
            (
                *scroll,
                query.as_deref(),
                *match_index,
                visual.is_some(),
                a.min(b),
                a.max(b),
            )
        }
        InputMode::MessagesSearch { scroll, .. } => {
            (*scroll, None, 0, false, usize::MAX, usize::MAX)
        }
        _ => (0, None, 0, false, usize::MAX, usize::MAX),
    };
    let (_, box_inner) = crate::app::preview::render_view_box(frame, body_area, "操作日志", true);
    let input_h = if input.is_some() { 1 } else { 0 };
    let content_area = ratatui::layout::Rect {
        height: box_inner.height.saturating_sub(input_h),
        ..box_inner
    };
    let live_query = input
        .map(str::trim)
        .filter(|q| !q.is_empty())
        .or_else(|| query.or(input).map(str::trim).filter(|q| !q.is_empty()));
    // 共享粘性视口：scroll 作当前行，视口首行按内容高度钳制。
    let content_h = content_area.height as usize;
    let top = scroll.min(lines.len().saturating_sub(content_h));
    let end = top.saturating_add(content_h).min(lines.len());
    let visible = lines[top..end].to_vec();
    let occ = crate::tab::all_match_occurrences_with_base(&visible, live_query.unwrap_or(""), top);
    let viewer_state = crate::tab::ViewerState {
        scroll,
        line_count: lines.len(),
        total_lines: lines.len(),
        query: live_query.map(str::to_owned),
        match_line: match_index,
        hex: false,
        page: 0,
        path: None,
        g_pending: None,
        z_pending: false,
        zoom: false,
        visual: if visual { Some(scroll) } else { None },
        y_pending: false,
    };
    let pseudo_path = std::path::Path::new(crate::app::preview::LOG_SYNTAX_PATH);
    crate::app::preview::render_text_viewer_lines(
        frame,
        pseudo_path,
        &visible,
        top,
        &viewer_state,
        content_area,
        &occ,
        None,
        &crate::app::preview::SyntaxWarmup::empty(),
    );
    if visual {
        // 选区反显叠加在共享文本渲染结果之上（与 w 预览文本选区语义一致）。
        let buf = frame.buffer_mut();
        for row in 0..content_area.height {
            let idx = top + row as usize;
            if idx >= sel_start && idx <= sel_end {
                let y = content_area.y + row;
                for x in content_area.x..content_area.x.saturating_add(content_area.width) {
                    if let Some(cell) = buf.cell_mut((x, y)) {
                        cell.set_style(cell.style().add_modifier(Modifier::REVERSED));
                    }
                }
            }
        }
    }
    if let Some(q) = input {
        let input_area = ratatui::layout::Rect {
            y: content_area.y + content_area.height,
            height: 1,
            ..content_area
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("/".to_owned(), Style::new().fg(Color::Yellow)),
                Span::from(q.to_owned()),
                Span::from("█".to_owned()),
            ])),
            input_area,
        );
    }
    let badge = if input.is_some() {
        "MESSAGES SEARCH"
    } else {
        "MESSAGES"
    };
    // 全局统一状态栏：中段留空、无自定义操作提示，右段 N/M 与 VIEW 同源。
    let (cur, total, has_search) = if let Some(q) = live_query.filter(|q| !q.is_empty()) {
        let occ_all = crate::tab::all_match_occurrences(&lines, q);
        if !occ_all.is_empty() {
            let cur = occ_all
                .iter()
                .position(|&(l, _, _)| l >= match_index)
                .unwrap_or(0)
                + 1;
            (cur, occ_all.len(), true)
        } else {
            (0, 0, true)
        }
    } else {
        (
            scroll.saturating_add(1).min(lines.len()),
            lines.len(),
            false,
        )
    };
    let right = Span::styled(
        format!(
            " {} {}/{} ",
            if has_search { "匹配" } else { "行" },
            cur,
            total
        ),
        Style::new().add_modifier(Modifier::DIM),
    );
    let status = statusline_three_segments(
        state,
        status_area.width,
        badge,
        Vec::new(),
        None,
        Some(right),
    );
    frame.render_widget(
        Paragraph::new(status).style(vifm_style("StatusLine")),
        status_area,
    );
}

/// SORT-HINT-CLEAN-1：Normal 模式中段内容（不再常驻渲染 `[sort: ...]`；
/// 焦点栏排序在右段位置计数前显示，排序结果反馈走 MSG-TTL 瞬时 msg）。
pub(crate) fn normal_status_body(state: &AppState) -> Vec<Span<'static>> {
    let tab = state.active_tab();
    let mut spans: Vec<Span<'static>> = Vec::new();
    if let Some(text) = &state.statusline_text {
        spans.push(Span::from(format!("{text} | ")));
    }
    if let Some(r) = &tab.results {
        let kind = match r.kind {
            crate::search::SearchKind::Find => "find",
            crate::search::SearchKind::Grep => "grep",
            crate::search::SearchKind::Compare => "compare",
            crate::search::SearchKind::RenamePreview => "rename-preview",
        };
        spans.push(Span::from(format!(
            "  [{}: {} 项{}]",
            kind,
            r.items.len(),
            if r.truncated { " 已截断" } else { "" }
        )));
    }
    if let Some(sq) = &tab.search {
        let (cur, total) = tab.search_status(&sq.query);
        spans.push(Span::from(format!("  /{}  [{cur}/{total}]", sq.query)));
    }
    if let Some((lo, hi)) = tab.focused_visual_range() {
        spans.push(Span::from(format!("  已选中 {} 个文件", hi - lo + 1)));
    }
    let tagged = tab.tagged_count_focused();
    if tagged > 0 {
        spans.push(Span::from(format!("  已标记 {tagged} 项")));
    }
    // IMGUX：S2 图片序列位置（按 S1 焦点栏排序/过滤后的图片序列）。
    if tab.preview_focus
        && let Some(path) = tab.viewer.as_ref().and_then(|v| v.path.as_deref())
        && crate::preview::preview_kind(path) == crate::preview::PreviewKind::Image
        && let Some((idx, total)) = tab.image_sequence_position(path)
    {
        spans.push(Span::from(format!("  图片 {idx}/{total}")));
    }
    spans
}

pub(crate) fn render(frame: &mut Frame, state: &AppState, mode: &InputMode, msg: Option<&str>) {
    // M99-3：极小终端直接给出可读提示，不渲染破碎布局。
    if frame.area().width < 30 || frame.area().height < 6 {
        frame.render_widget(ratatui::widgets::Clear, frame.area());
        frame.render_widget(
            Paragraph::new(vec![
                Line::from("终端过小（至少需要 30 列 × 6 行）"),
                Line::from("请放大终端窗口或旋转手机屏幕后重试"),
            ]),
            frame.area(),
        );
        return;
    }
    let tab = state.active_tab();
    // M14-2：标签栏（1 行）——M39-6：命名标签 + 溢出滚动（共享 spans）。
    // M99-1 / NARROW-LAYOUT：窄屏阈值只切换窄屏紧凑密度，不覆盖 `[ui] layout`；
    // 默认 layout dual 在窄屏仍为双栏，单栏是 layout = single 选项（zl 可切换）。
    let narrow = state.config.ui.narrow_threshold > 0
        && frame.area().width < state.config.ui.narrow_threshold;
    let layout = state.config.ui.layout();
    let narrow_single = narrow && layout == crate::config::LayoutMode::Single;
    let viewing = tab.view_mode;
    let [tab_bar_area, left_area, right_area, status_area] =
        pane_layout(frame.area(), layout, viewing);
    // M45-8c：Tutor 面板覆盖 pane 底部——列表渲染区扣除面板高度（`G` 跳末尾
    // 不被遮挡）；状态栏在面板下不受影响。
    // M46-1：查看器几何与左右 pane 同源——用收缩前的左右 pane 并集作为主区，
    // 不再对整帧重算（PreviewBottom 的 bottom 与列表主区严格对半）。
    let main_area = ratatui::layout::Rect {
        x: left_area.x,
        y: left_area.y,
        width: right_area.right().saturating_sub(left_area.x),
        height: left_area.height,
    };
    let panel_h = if state.tutor.is_some() {
        crate::app::render::tutor_panel_height(frame.area().height)
    } else {
        0
    };
    let left_area = ratatui::layout::Rect {
        height: left_area.height.saturating_sub(panel_h),
        ..left_area
    };
    let right_area = ratatui::layout::Rect {
        height: right_area.height.saturating_sub(panel_h),
        ..right_area
    };
    // M27-2：vifm 风格（pane_borders=false，默认）与旧整框外观（true）双模式。
    let borders = state.config.ui.pane_borders;
    // M39-6：标签栏 spans 共享（命名标签 + 溢出滚动）。
    let tab_spans = tab_bar_spans(state, tab_bar_area.width, borders);
    frame.render_widget(Paragraph::new(Line::from(tab_spans)), tab_bar_area);
    // M21-F1：左右 pane——pane_borders=true 走旧整框外观（焦点边框高亮）；
    // false（默认，M27-2）为 vifm 式：无整框、pane 顶部路径行（TopLine/
    // TopLineSel 背景色区分焦点）、间隔列 Border 分隔线。
    // M81：预览获焦时左右目录栏都不是焦点，路径标题统一走失焦样式。
    let preview_focused = tab.preview_focus
        || tab.thumb_grid.is_some()
        || tab.pane_frecency.as_ref().is_some_and(|p| p.preview_focus);
    let left_focused = tab.focus == crate::tab::Focus::Left && !preview_focused;
    // M3-1：可视范围（状态栏指示 + 列表高亮共用；M34-4 提升至 pane 分派
    // 之前——查看器占左 pane 时其后置公共段仍在作用域内）。
    // M47-8：左栏始终展示自己的可视选区（切焦点后仍保持，非焦点侧 DIM）。
    let visual_range = tab.visual_range();
    // M34-4：预览渲染在非焦点 pane——焦点右 + view 模式时查看器占左 pane，
    // 右 pane 保持目录列表导航（与焦点左时"查看器在右"对称，共用同一渲染）。
    // M39-6：布局感知——Single 的查看器占全宽（列表隐藏）；PreviewRight
    // 恒右侧（经 render_right_pane 内部分派）；PreviewBottom 列表上半可见
    // （查看器下半由 viewer_rect 渲染）。
    // M52-1：`:view` 恒对侧预览（焦点右 → 查看器占左栏），不再读 fixed_side。
    let view_in_left = viewing
        && layout == crate::config::LayoutMode::Dual
        && tab.focus == crate::tab::Focus::Right;
    let single_viewer = viewing && layout == crate::config::LayoutMode::Single;
    // M39-6：PreviewBottom——查看器占主区下半（全宽）。
    if viewing
        && layout == crate::config::LayoutMode::PreviewBottom
        && let Some(bottom) = viewer_rect(main_area, layout, viewing)
    {
        let zoomed = tab.viewer.as_ref().is_some_and(|v| v.zoom);
        let bottom = if zoomed {
            zoomed_preview_area(frame.area())
        } else {
            bottom
        };
        crate::app::preview::render_view_content(frame, state, bottom);
        if zoomed {
            // 最大化覆盖整个主区：不再绘制任何列表，避免盖住预览。
            return;
        }
    }
    // M39-6 / NARROW-LAYOUT：Single——查看器占全宽（列表隐藏）；Dual——对侧预览。
    if layout == crate::config::LayoutMode::Single
        && tab.focus == crate::tab::Focus::Right
        && !viewing
    {
        // 单栏下直接渲染焦点右栏（左栏区域复用为唯一视图）。
        crate::app::preview::render_right_pane(frame, state, mode, left_area);
    } else if single_viewer || view_in_left {
        let zoomed = tab.viewer.as_ref().is_some_and(|v| v.zoom);
        let view_area = if zoomed {
            zoomed_preview_area(frame.area())
        } else {
            left_area
        };
        crate::app::preview::render_view_content(frame, state, view_area);
        if zoomed {
            // 最大化覆盖整个主区：不再绘制右栏列表（此前会被列表盖掉一半）。
            return;
        }
    } else {
        // SEARCH-UNIFY：目录列表 `/` 搜索时，标题行让位给共用搜索输入行组件
        // （与 o/O S1、frecency 搜索同源）；否则照常显示路径。
        // FIX-A4-5：`/` 搜索视觉只作用于焦点栏；非焦点栏标题保持原样。
        let left_search_input = match mode {
            InputMode::Search { input, .. } if left_focused => Some(input.as_str()),
            _ => None,
        };
        let left_inner = if borders {
            let title = match left_search_input {
                Some(q) => Line::from(search_input_spans(q, left_area.width.saturating_sub(2))),
                None => pane_path_line(
                    state,
                    &tab.location,
                    if narrow_single { "[左] " } else { "" },
                    tab.filter.as_deref(),
                    left_area.width.saturating_sub(2),
                ),
            };
            let left_pane = ratatui::widgets::Block::bordered()
                .title(title)
                .border_style(pane_border_style(left_focused));
            let inner = left_pane.inner(left_area);
            frame.render_widget(left_pane, left_area);
            inner
        } else {
            let [topline, rest] =
                Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(left_area);
            let path_style = if left_focused {
                vifm_style("TopLineSel")
            } else {
                vifm_style("TopLine")
            };
            match left_search_input {
                Some(q) => render_search_input_line(frame, topline, q, path_style),
                None => frame.render_widget(
                    Paragraph::new(pane_path_line(
                        state,
                        &tab.location,
                        if narrow_single { "[左] " } else { "" },
                        tab.filter.as_deref(),
                        left_area.width,
                    ))
                    .style(path_style),
                    topline,
                ),
            }
            rest
        };
        // M27-2：pane 间隔列——Border 分隔线（vifm 模式）。
        // M39-6：Single（单栏全宽）无间隔列。
        // M45-1d：`[ui] pane_separator` 默认 false 不显示（vifm 对齐）。
        if !borders && state.config.ui.pane_separator && layout != crate::config::LayoutMode::Single
        {
            let gap = pane_gap_area(frame.area());
            let lines: Vec<Line> = (0..gap.height).map(|_| Line::from("│")).collect();
            frame.render_widget(Paragraph::new(lines).style(vifm_style("Border")), gap);
        }

        // FEAT-2：`..` 行——列表顶部独立 1 行（渲染层虚拟条目，不进 entries）。
        // 物理根目录无父目录 → 不渲染；归档视图恒渲染。
        // M21-F2：非焦点侧的 `..` 行置灰（vifm TopLine 语义——光标行 DIM）。
        let parent_available = tab.has_parent_row() && !tab.in_results();
        let parent_area = if parent_available {
            let [p, rest] =
                Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(left_inner);
            let parent_style = if tab.on_parent_row && left_focused {
                Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD)
            } else {
                // 视觉上与普通目录项区分（置灰）。
                Style::new().add_modifier(Modifier::DIM)
            };
            // IDX-UI-2 / FIX-IDX-SPINNER：未索引流式归档——`..` 行盲文 spinner
            // 随帧 tick 动画（复用 braille_spinner + anim_elapsed_ms；animations
            // 关闭或 NO_COLOR 时静态 `⋯`）+ 进度文案。
            let animated = state.config.ui.animations && std::env::var_os("NO_COLOR").is_none();
            let parent_line = parent_row_line(&tab.location, animated);
            frame.render_widget(Paragraph::new(parent_line).style(parent_style), p);
            rest
        } else {
            left_inner
        };

        // FIX-1 / M46-2：当前生效的搜索查询——搜索输入期用实时输入（不回退
        // 旧查询，清空即无高亮），其余用已提交的 tab.search。
        // M46-2：与右 pane（render_right_pane）对称，只在焦点位于左 pane 时
        // 高亮——一个 Tab 级共享查询不得同时点亮两侧（vifm 对齐）。
        let active_query: Option<String> = if !left_focused {
            None
        } else {
            match mode {
                InputMode::Search { input, .. } => {
                    let query = input.trim();
                    (!query.is_empty()).then(|| query.to_owned())
                }
                _ => tab
                    .search
                    .as_ref()
                    .map(|s| s.query.clone())
                    .filter(|query| !query.is_empty()),
            }
        };
        // M21-E1：属性列自适应——配置开关 + 窄终端隐藏（文件名优先）。
        // M99-2 / NARROW-LAYOUT：窄屏紧凑模式隐藏属性/状态列；detail 用第二行显示元数据。
        let narrow_detail = narrow && state.config.ui.narrow_list_mode == "detail";
        let date_format = list_date_format(left_inner.width as usize);
        let show_attrs =
            !narrow && state.config.ui.attrs_column && date_format.is_some() && tab.tree.is_none();
        // M25-5：git 状态列（属性区内；开关 + 就绪数据，否则占位对齐）。
        let git_col = show_attrs && state.config.ui.git_column && left_inner.width >= 42;
        let git_map = if git_col {
            match &tab.location {
                Location::Physical(p) => state.git_cache.get(p).and_then(|o| o.as_ref()),
                _ => None,
            }
        } else {
            None
        };
        // M120-10：名称预算再留 1 列间隙——长文件名被 clip_name 截到预算时，
        // 旧实现 `pad.max(1)` 会多出 1 列把日期列右推，表现为日期不对齐。
        let name_budget = match (show_attrs, date_format) {
            (true, Some(fmt)) => list_name_budget(left_inner.width as usize, git_col, fmt),
            _ => (left_inner.width as usize).saturating_sub(5 + LIST_LEADING_BLANK.len()),
        };
        // PERF-OBS：拆分列表构建耗时——定位 frame 慢是「构建 list_items」还是 widget 渲染。
        let _list_build_span = crate::perf_log::Span::new("list_build");
        // LARGE-DIR-1：只构建可见行（PERF-LIST 曾截断 items 却保留完整索引，
        // 导致 ListState offset/selected 越界——这次同步把 offset 归零、
        // selected 改为相对索引，见下方 with_offset(0)）。
        let vis_start = tab.scroll.min(tab.entries.len());
        let vis_len =
            (parent_area.height as usize).min(tab.entries.len().saturating_sub(vis_start));
        let list_items: Vec<ListItem> = tab
            .entries
            .iter()
            .enumerate()
            .skip(vis_start)
            .take(vis_len)
            .map(|(idx, item)| {
                // M21-F1：名称按文件类型着色（目录/可执行/链接/归档/图片/视频/代码）。
                // M45-2a：当前反显行（光标行 / 可视选区）不用文件类型着色——
                // REVERSED 叠加 span 级 fg 会让文字部分呈现不同底色，用户实测
                // "文字部分单独高亮"；反显行统一为整体背景色。非反显行仍着色。
                let row_reversed = (!tab.on_parent_row && idx == tab.cursor)
                    || visual_range.is_some_and(|(lo, hi)| idx >= lo && idx <= hi);
                let ft = if row_reversed {
                    Style::new()
                } else {
                    filetype_style(item.filetype_class())
                };
                // FIX-1：匹配子串分段高亮（黄底黑字，与光标行反显区分）。
                // 图标/树缩进进前缀 span，目录后缀 `/` 跟在名称之后。
                let mut spans: Vec<Span> = vec![
                    Span::from(LIST_LEADING_BLANK),
                    Span::from(icon_prefix(
                        item.icon.glyph,
                        item.is_dir,
                        state.config.ui.icons,
                    )),
                ];
                let mut budget = name_budget;
                // FIX-ALIGN-DATE：目录名的尾部 `/` 也要计入名称预算——否则被
                // clip 到预算的目录行标签宽 budget+1，日期列右移 1 列（与其它行错位）。
                if item.is_dir {
                    budget = budget.saturating_sub(1);
                }
                if tab.tree.is_some() {
                    let depth = item.name.matches('/').count();
                    spans.push(Span::from("  ".repeat(depth)));
                    budget = budget.saturating_sub(2 * depth);
                }
                // M21-E1：显示名按预算截断（搜索/定位仍用全名，仅显示层裁剪）。
                let display_name = clip_name(&item.name, budget);
                match active_query
                    .as_deref()
                    .and_then(|query| crate::tab::match_range(&display_name, query))
                {
                    Some((start, end)) => {
                        let (before, mid, after) = (
                            &display_name[..start],
                            &display_name[start..end],
                            &display_name[end..],
                        );
                        if !before.is_empty() {
                            spans.push(Span::styled(before.to_owned(), ft));
                        }
                        spans.push(Span::styled(
                            mid.to_owned(),
                            query_match_style(!tab.on_parent_row && idx == tab.cursor),
                        ));
                        let suffix = if item.is_dir {
                            format!("{after}/")
                        } else {
                            after.to_owned()
                        };
                        if !suffix.is_empty() {
                            spans.push(Span::styled(suffix, ft));
                        }
                    }
                    None => {
                        let label = if item.is_dir {
                            format!("{display_name}/")
                        } else {
                            display_name.clone()
                        };
                        spans.push(Span::styled(label, ft));
                    }
                }
                // M24-1：名称填充至固定列宽（属性列对齐）+ 属性列（分钟精度日期）。
                if show_attrs {
                    // M118-13：按终端显示宽度（CJK 占 2 列）填充，不能用字符数，
                    // 否则混合宽度文件名会让属性/日期列右移错位。
                    let name_width = list_name_width(&display_name, item.is_dir);
                    let pad = name_budget.saturating_sub(name_width);
                    spans.push(Span::from(" ".repeat(pad)));
                    // ARCHIVE-ALIGN：名称与状态列之间至少保留一个空格（列宽固定）。
                    if git_col {
                        spans.push(Span::from(" "));
                    }
                    // ARCHIVE-REFACTOR：固定两字符状态列（左索引 / 右 git）。
                    // 目录左字符为空格；不需要索引的格式左字符也是空格。
                    if git_col {
                        let index = match &tab.location {
                            Location::Physical(base) if !item.is_dir => {
                                crate::archive::badge_for(&base.join(&item.name), &item.name)
                            }
                            _ => None,
                        };
                        let git = git_map.and_then(|m| m.entries.get(&item.name).copied());
                        spans.extend(status_cell_spans(index, git));
                    }
                    let size = if item.is_dir {
                        "<DIR>".to_owned()
                    } else {
                        crate::tab::format_size(item.size)
                    };
                    // FIX-A3：状态列→属性列 1 空格，与名称→状态、日期后间隙一致。
                    if git_col {
                        spans.push(Span::from(" "));
                    }
                    // M125：与名称预算同源——共享属性文本（右对齐 size + 日期）。
                    if let Some(fmt) = date_format {
                        let attr = list_attr_text(&size, item.mtime, fmt);
                        spans.push(Span::styled(attr, Style::new().add_modifier(Modifier::DIM)));
                    }
                }
                // M9-2：图标颜色经 opaline 样式染色（命名样式缺失时回落默认）。
                let base_style = crate::theme::style("file_icon");
                // 可视选择范围内的行反显（M3-1）；tag 标记行加粗（M3-2）；
                // 光标行由 highlight_style 叠加。
                let mut li = if narrow_detail {
                    let size = if item.is_dir {
                        "<DIR>".to_owned()
                    } else {
                        crate::tab::format_size(item.size)
                    };
                    let detail = Line::from(Span::styled(
                        format!(
                            "    {} · {}",
                            size,
                            crate::tab::format_mtime_min(item.mtime)
                        ),
                        Style::new().fg(Color::DarkGray),
                    ));
                    ListItem::new(vec![Line::from(spans), detail]).style(base_style)
                } else {
                    ListItem::new(Line::from(spans)).style(base_style)
                };
                // C02：Visual 锚点（visual_cursor）/ 选区范围（visual_selected）/
                // t 标记（selected_row_style）三者独立 token，主题缺失时均回退选中项样式
                // （保留 M89-3 的「临时选择 → t 提交」不跳变）。
                let mut row_style = crate::theme::style("file_icon");
                if tab.visual == Some(idx) {
                    row_style = visual_cursor_style(left_focused);
                } else if visual_range.is_some_and(|(lo, hi)| idx >= lo && idx <= hi) {
                    row_style = visual_selected_style(left_focused);
                } else if tab.tags.contains(&item.name) {
                    row_style = selected_row_style(left_focused);
                }
                // FIX-SEARCH-OVERLAY-1：光标行反显前置到 item 样式（先于 span 渲染），
                // 匹配片段的 query_match_style 可移除 REVERSED 保持 CurSearch 原底色。
                if !tab.on_parent_row && idx == tab.cursor {
                    row_style = row_style.patch(selected_row_style(left_focused));
                }
                li = li.style(row_style);
                li
            })
            .collect();
        // FEAT-2：焦点在 `..` 行时列表无高亮选中项。
        // M41-4：偏移有状态（Tab.scroll，每帧 sync_viewport_scroll 落盘）。
        // LARGE-DIR-1：items 已按 scroll 截断，offset 归零、selected 为相对索引。
        let mut list_state = ListState::default().with_offset(0);
        if !tab.on_parent_row
            && tab.cursor >= vis_start
            && tab.cursor < vis_start.saturating_add(vis_len)
        {
            list_state = list_state.with_selected(Some(tab.cursor - vis_start));
        }
        // FIX-SEARCH-OVERLAY-1：光标行反显已在 item 样式前置，highlight_style 置空。
        // M21-F2：焦点 pane 当前行反显，非焦点侧当前行 DIM 灰化（vifm TopLineSel/TopLine）。
        frame.render_stateful_widget(
            List::new(list_items).highlight_style(Style::new()),
            parent_area,
            &mut list_state,
        );
    }

    // M11-2→M14-1→M21-F1→M34-4：右 pane——默认独立目录列表（带路径标题/
    // 焦点边框）；view 模式且焦点左时显示查看器/图片预览（焦点右时查看器
    // 已由上方分派到左 pane，右 pane 保持列表导航）。
    render_right_pane(frame, state, mode, right_area);

    // M45-3c：删除确认——居中阻塞弹窗（⚠ 图标 + 红色高亮 + y 键反显），
    // 替代原状态栏 `[y/N]` 单行提示；按键仍由 run 循环按模式处理。
    match mode {
        InputMode::Confirm {
            path,
            permanent,
            remote,
            cursor,
            scroll,
        } => {
            render_confirm(
                frame,
                std::slice::from_ref(path),
                *permanent,
                remote.as_deref(),
                *cursor,
                *scroll,
            );
            return;
        }
        InputMode::ConfirmExternalDelete {
            cursor,
            scroll,
            targets,
            ..
        } => {
            let paths: Vec<std::path::PathBuf> = targets
                .iter()
                .map(|s| std::path::PathBuf::from(s.trim_start_matches('!')))
                .collect();
            render_confirm(frame, &paths, false, None, *cursor, *scroll);
            return;
        }
        InputMode::ConfirmPaste { cursor, scroll } => {
            // M86-8：渲染可选择的冲突处理选项（同路径/异路径选项集不同）。
            let options: Vec<String> = state
                .paste_conflict_options()
                .into_iter()
                .enumerate()
                .map(|(i, opt)| {
                    let label = crate::app::exec::paste_conflict_hotkey(opt)
                        .map(|c| {
                            let mut chars = opt.chars();
                            let rest: String = chars.by_ref().skip(1).collect();
                            let _ = chars;
                            format!("[{c}]{rest}")
                        })
                        .unwrap_or_else(|| opt.to_owned());
                    format!("{} {}", if i == *cursor { "▶" } else { " " }, label)
                })
                .collect();
            let rect = confirm_rect(frame.area(), CONFIRM_LIST_HEIGHT + 3);
            let footer = Line::from("r/s/S/a/o/O=直接选择  j/k=移动  Enter=应用  Esc=取消");
            let lines: Vec<Line> = options
                .iter()
                .enumerate()
                .skip(*scroll)
                .take(CONFIRM_LIST_HEIGHT)
                .map(|(i, opt)| {
                    Line::from(opt.clone()).style(if i == *cursor {
                        Style::new().add_modifier(Modifier::REVERSED)
                    } else {
                        Style::new()
                    })
                })
                .collect();
            frame.render_widget(ratatui::widgets::Clear, rect);
            let centered = Line::from("⚠ 同名冲突：请选择处理方式")
                .style(Style::new().fg(Color::Red).add_modifier(Modifier::BOLD))
                .centered();
            let border = Style::new().fg(Color::Red).add_modifier(Modifier::BOLD);
            let block = ratatui::widgets::Block::bordered()
                .title(centered)
                .border_style(border);
            let inner = block.inner(rect);
            frame.render_widget(block, rect);
            let [body, foot] = ratatui::layout::Layout::vertical([
                ratatui::layout::Constraint::Min(1),
                ratatui::layout::Constraint::Length(1),
            ])
            .areas(inner);
            frame.render_widget(Paragraph::new(lines), body);
            frame.render_widget(Paragraph::new(footer), foot);
            return;
        }
        InputMode::ConfirmTagDelete { cursor, scroll } => {
            // 标记是名字集合——按焦点 pane 的 tags/base_dir 还原为完整路径并
            // 排序（M118-6：此前恒用左栏 tags，右栏多选确认弹窗会列空/列错）。
            let base = if tab.focus == crate::tab::Focus::Right {
                tab.right.location.base_dir()
            } else {
                tab.location.base_dir()
            };
            let mut paths: Vec<std::path::PathBuf> = tab
                .focused_tags()
                .iter()
                .map(|name| base.join(name))
                .collect();
            paths.sort();
            render_confirm(
                frame,
                &paths,
                state.pending_permanent_delete,
                None,
                *cursor,
                *scroll,
            );
            return;
        }
        InputMode::ConfirmLiveFindDelete {
            cursor,
            scroll,
            paths,
        } => {
            // FIX-SA1-3：先完整绘制来源搜索结果列表（光标/选中高亮/状态栏），
            // 再居中叠加 render_confirm（与目录列表多选删除同组件）。
            if state.live_find.is_some() {
                render_live_find(frame, state, None, true, false);
            }
            render_confirm(frame, paths, false, None, *cursor, *scroll);
            return;
        }
        _ => {}
    }

    // M46-7：帮助页与帮助搜索共用不透明覆盖层——Clear + 背景色，杜绝透出
    // 下层双栏内容；HelpSearch 增加可见输入框（旧实现无渲染分支，按下 `/`
    // 后落到普通双栏，表现为"内容被清空"）。
    if let InputMode::HelpView {
        scroll,
        search,
        current,
        ..
    } = mode
    {
        render_help_overlay(frame, *scroll, search.as_deref(), *current, None);
        crate::app::selection::render_overlay(frame, state);
        return;
    }
    if let InputMode::HelpSearch { input, scroll } = mode {
        render_help_overlay(frame, *scroll, None, None, Some(input));
        crate::app::selection::render_overlay(frame, state);
        return;
    }
    if matches!(
        mode,
        InputMode::MessagesView { .. } | InputMode::MessagesSearch { .. }
    ) {
        render_messages_overlay(frame, state, mode);
        crate::app::selection::render_overlay(frame, state);
        return;
    }
    if let InputMode::FileInfo { path, text } = mode {
        // M13-5 / POPUP-UX-3：文件详情居中弹窗（任意键关闭），只清自身矩形，
        // 边框之外的目录列表保留（OVERLAY-CONTRACT OV-1/OV-2）。
        let _ = path;
        let surface = tutor_surface_style();
        let popup = confirm_rect(frame.area(), text.lines().count());
        frame.render_widget(ratatui::widgets::Clear, popup);
        frame.render_widget(ratatui::widgets::Block::new().style(surface), popup);
        frame.render_widget(
            Paragraph::new(text.clone())
                .style(surface)
                .block(overlay_block("文件详情（任意键关闭）")),
            popup,
        );
        return;
    }
    if let InputMode::TrashMenu { cursor, items } = mode {
        // M13-10：暂存区菜单覆盖层（staged → orig，Enter 恢复）。
        let mut lines: Vec<Line> = Vec::new();
        if items.is_empty() {
            lines.push(Line::from("（暂存区为空）"));
        } else {
            for (idx, e) in items.iter().enumerate() {
                let mark = if idx == *cursor { "▶ " } else { "  " };
                lines.push(Line::from(format!("{mark}{} → {}", e.staged, e.orig)));
            }
        }
        let surface = tutor_surface_style();
        frame.render_widget(ratatui::widgets::Clear, frame.area());
        frame.render_widget(
            Paragraph::new(lines).style(surface).block(
                ratatui::widgets::Block::bordered()
                    .style(surface)
                    .border_style(pane_border_style(true))
                    .title("暂存区（Enter=恢复 Esc=关闭）"),
            ),
            frame.area(),
        );
        return;
    }
    if let InputMode::DupView { cursor } = mode {
        let lines: Vec<Line> = if let Some(result) = &state.dup_result {
            let mut out = vec![Line::from(format!(
                "{} 组重复（扫描 {} 项）",
                result.entries.len(),
                result.scanned
            ))];
            for (i, (label, count)) in result.entries.iter().enumerate() {
                out.push(Line::styled(
                    format!("{label}  ×{count}"),
                    if i == *cursor {
                        Style::new().add_modifier(Modifier::REVERSED)
                    } else {
                        Style::new()
                    },
                ));
            }
            out
        } else {
            vec![Line::from("扫描中…")]
        };
        let surface = tutor_surface_style();
        frame.render_widget(ratatui::widgets::Clear, frame.area());
        frame.render_widget(
            Paragraph::new(lines).style(surface).block(
                ratatui::widgets::Block::bordered()
                    .style(surface)
                    .border_style(pane_border_style(true))
                    .title("查重结果（j/k 选择 Esc 关闭）"),
            ),
            frame.area(),
        );
        return;
    }
    if let InputMode::DuView { cursor } = mode {
        let lines: Vec<Line> = if let Some(result) = &state.du_result {
            let mut out = vec![Line::from(format!(
                "总计 {}（扫描 {} 项）",
                crate::tab::format_size(result.total),
                result.scanned
            ))];
            for (i, (name, size)) in result.entries.iter().enumerate() {
                let shown = if result.tree {
                    format!(
                        "{}{}",
                        "  ".repeat(name.matches('/').count()),
                        name.rsplit('/').next().unwrap_or(name)
                    )
                } else {
                    name.clone()
                };
                out.push(Line::styled(
                    format!("{:<60} {}", shown, crate::tab::format_size(*size)),
                    if i == *cursor {
                        Style::new().add_modifier(Modifier::REVERSED)
                    } else {
                        Style::new()
                    },
                ));
            }
            out
        } else {
            vec![Line::from("扫描中…")]
        };
        let surface = tutor_surface_style();
        frame.render_widget(ratatui::widgets::Clear, frame.area());
        frame.render_widget(
            Paragraph::new(lines).style(surface).block(
                ratatui::widgets::Block::bordered()
                    .style(surface)
                    .border_style(pane_border_style(true))
                    .title("磁盘占用（j/k 选择 dd 删除 Esc 关闭）"),
            ),
            frame.area(),
        );
        return;
    }
    if let InputMode::Queue { cursor } = mode {
        // M36-7：传输队列覆盖层（j/k 选择、x 取消条目、Esc 关闭）。
        let mut lines: Vec<Line> = Vec::new();
        if state.transfer_queue.is_empty() {
            lines.push(Line::from("（队列为空）"));
        } else {
            for (i, e) in state.transfer_queue.iter().enumerate() {
                let dir_label = match e.direction {
                    crate::app::jobs::TransferDirection::Upload => "↑",
                    crate::app::jobs::TransferDirection::Download => "↓",
                    crate::app::jobs::TransferDirection::RecurseUpload => "↑↑",
                    crate::app::jobs::TransferDirection::RecurseDownload => "↓↓",
                };
                let sel = if i == *cursor {
                    Style::new().add_modifier(Modifier::REVERSED)
                } else {
                    Style::new()
                };
                let status = match e.state {
                    crate::state::TransferState::Pending => "待处理".to_owned(),
                    crate::state::TransferState::Running => "传输中".to_owned(),
                    crate::state::TransferState::Paused => "已暂停".to_owned(),
                    crate::state::TransferState::Done => "完成".to_owned(),
                    crate::state::TransferState::Failed => {
                        format!(
                            "失败(重试{}){}",
                            e.retries,
                            e.error.clone().unwrap_or_default()
                        )
                    }
                    crate::state::TransferState::Cancelled => "已取消".to_owned(),
                };
                lines.push(Line::styled(
                    format!(
                        "{dir_label} [{status}] {}/{} {src} → {dest}",
                        e.transferred,
                        if e.transferred > 0 {
                            "已传"
                        } else {
                            "字节"
                        },
                        src = e.src.display().to_string().replace('\\', "/"),
                        dest = e.dest.display().to_string().replace('\\', "/")
                    ),
                    sel,
                ));
            }
        }
        let surface = tutor_surface_style();
        frame.render_widget(ratatui::widgets::Clear, frame.area());
        frame.render_widget(
            Paragraph::new(lines).style(surface).block(
                ratatui::widgets::Block::bordered()
                    .style(surface)
                    .border_style(pane_border_style(true))
                    .title("传输队列（j/k=选择 p=暂停/恢复 r=重试 x=取消 Esc=关闭）"),
            ),
            frame.area(),
        );
        return;
    }
    if let InputMode::TutorResetConfirm { module_id, .. } = mode {
        // M74-2：只清确认框矩形，双栏上下文保留在框外。
        // TUTOR-BADGE-3：先 Clear 再绘制，并用主题 surface/bg 铺满 + 焦点边框，
        // 杜绝下层文字/图标从空白区透出（原实现无 Clear 且硬编码 Black）。
        let surface = tutor_surface_style();
        let lines = vec![
            Line::from(Span::styled(
                "本模块已全部掌握，重置后将重新显示所有条目。是否重置？",
                surface,
            )),
            Line::from(Span::styled(format!("模块：{module_id}"), surface)),
            Line::from(Span::styled("y/Enter=重置并重新学习   n/Esc=取消", surface)),
        ];
        let area = confirm_rect(frame.area(), lines.len());
        frame.render_widget(ratatui::widgets::Clear, area);
        frame.render_widget(
            Paragraph::new(lines).style(surface).block(
                ratatui::widgets::Block::bordered()
                    .style(surface)
                    .border_style(pane_border_style(true))
                    .title("向导模块重置"),
            ),
            area,
        );
        return;
    }
    if let InputMode::TutorList { cursor, search } = mode {
        render_tutor_list(frame, state, *cursor, search.as_deref(), false);
        crate::app::selection::render_overlay(frame, state);
        return;
    }
    if let InputMode::TutorListSearch { input, cursor } = mode {
        // M56-5：键入即实时过滤——复用同一列表渲染，输入行带光标。
        render_tutor_list(frame, state, *cursor, Some(input.as_str()), true);
        crate::app::selection::render_overlay(frame, state);
        return;
    }
    if let InputMode::JobDetail { index } = mode {
        // M28-3：作业详情覆盖层——类型/源/目标/状态/进度/速率/时长。
        let mut lines: Vec<Line> = Vec::new();
        if let Some(j) = state.jobs.get(*index) {
            let status = match &j.status {
                crate::state::JobStatus::Running => {
                    if j.cancel_requested
                        .load(std::sync::atomic::Ordering::Relaxed)
                    {
                        "取消中…"
                    } else if j.pause.load(std::sync::atomic::Ordering::Relaxed) {
                        "已暂停（p 恢复）"
                    } else {
                        "运行中"
                    }
                }
                crate::state::JobStatus::Done { summary } => summary,
                crate::state::JobStatus::Cancelled { summary } => summary,
                crate::state::JobStatus::Failed { err } => err,
            };
            let elapsed = j.started.elapsed().as_secs();
            let rate = j
                .progress
                .rate_bytes_per_sec()
                .map(|r| format!("{}/s", crate::tab::format_size(r as u64)))
                .unwrap_or_else(|| "—".to_owned());
            lines.push(Line::from(format!("作业: #{id}", id = j.id)));
            lines.push(Line::from(format!("类型: {}", j.kind)));
            lines.push(Line::from(format!("来源: {}", j.src.replace('\\', "/"))));
            lines.push(Line::from(format!("目标: {}", j.target.replace('\\', "/"))));
            lines.push(Line::from(format!(
                "条目: {}/{} 项",
                j.progress.processed(),
                j.src_count
            )));
            lines.push(Line::from(format!(
                "已传输: {}",
                crate::tab::format_size(j.progress.bytes())
            )));
            lines.push(Line::from(format!("速率（5s 滑动平均）: {rate}")));
            lines.push(Line::from(format!("已运行: {elapsed}s")));
            lines.push(Line::from(format!("状态: {status}")));
            lines.push(Line::from(String::new()));
            lines.push(Line::from("任意键返回 :jobs"));
        } else {
            lines.push(Line::from("（作业不存在）"));
        }
        let surface = tutor_surface_style();
        frame.render_widget(ratatui::widgets::Clear, frame.area());
        frame.render_widget(
            Paragraph::new(lines).style(surface).block(
                ratatui::widgets::Block::bordered()
                    .style(surface)
                    .border_style(pane_border_style(true))
                    .title("作业详情（Enter）"),
            ),
            frame.area(),
        );
        return;
    }
    if let InputMode::Jobs { cursor } = mode {
        // M13-8 → M24-9 → M28-3：后台作业菜单覆盖层
        //（j/k 选择、x 取消、p 暂停/恢复、Enter 详情、Esc/q 关闭）。
        let mut lines: Vec<Line> = Vec::new();
        if state.jobs.is_empty() {
            lines.push(Line::from("（无后台作业）"));
        } else {
            for (i, j) in state.jobs.iter().enumerate() {
                let status = match &j.status {
                    crate::state::JobStatus::Running => {
                        if j.cancel_requested
                            .load(std::sync::atomic::Ordering::Relaxed)
                        {
                            "取消中…".to_owned()
                        } else if j.pause.load(std::sync::atomic::Ordering::Relaxed) {
                            "已暂停".to_owned()
                        } else {
                            "运行中".to_owned()
                        }
                    }
                    crate::state::JobStatus::Done { summary } => summary.clone(),
                    crate::state::JobStatus::Cancelled { summary } => summary.clone(),
                    crate::state::JobStatus::Failed { err } => format!("失败: {err}"),
                };
                let sel = if i == *cursor {
                    Style::new().add_modifier(Modifier::REVERSED)
                } else {
                    Style::new()
                };
                lines.push(Line::styled(
                    format!(
                        "#{id} {kind} → {target}（{} 项）: {status}",
                        j.src_count,
                        id = j.id,
                        kind = j.kind,
                        target = j.target
                    ),
                    sel,
                ));
            }
        }
        let surface = tutor_surface_style();
        frame.render_widget(ratatui::widgets::Clear, frame.area());
        frame.render_widget(
            Paragraph::new(lines).style(surface).block(
                ratatui::widgets::Block::bordered()
                    .style(surface)
                    .border_style(pane_border_style(true))
                    .title("后台作业（j/k=选择 x=取消 p=暂停/恢复 Enter=详情 Esc=关闭）"),
            ),
            frame.area(),
        );
        return;
    }
    if let InputMode::SortDialog { cursor, desc } = mode {
        // SORT-UI：只清弹窗矩形，双栏保持可见；Clear 后用主题 surface 铺不透明底。
        let popup = sort_dialog_rect(frame.area());
        let surface = tutor_surface_style();
        frame.render_widget(ratatui::widgets::Clear, popup);
        frame.render_widget(ratatui::widgets::Block::new().style(surface), popup);
        // SORT-FIX-2：与打开弹窗同源——显示焦点 pane 的排序（焦点右取 right.sort）。
        let cur_sort = state.active_tab().focused_sort();
        let mut lines: Vec<Line> = SORT_FIELDS
            .iter()
            .enumerate()
            .map(|(idx, (_lo, _hi, label, field))| {
                let current = cur_sort
                    .as_ref()
                    .and_then(|v| v.first())
                    .filter(|s| s.field == *field)
                    .map(|s| if s.desc { "desc" } else { "asc" });
                let pending = if idx == *cursor {
                    Some(if *desc { "desc" } else { "asc" })
                } else {
                    None
                };
                let text = match (current, pending) {
                    (Some(cur), Some(pend)) => {
                        format!("{label}  [{cur} → {pend}]")
                    }
                    (Some(cur), None) => format!("{label}  [{cur}]"),
                    (None, Some(pend)) => format!("{label}  [→ {pend}]"),
                    (None, None) => (*label).to_owned(),
                };
                if idx == *cursor {
                    Line::from(text).style(Style::new().add_modifier(Modifier::REVERSED))
                } else {
                    Line::from(text)
                }
            })
            .collect();
        lines.push(Line::from(""));
        lines.push(Line::from(SORT_HINT_NAV));
        lines.push(Line::from(SORT_HINT_KEYS));
        frame.render_widget(
            Paragraph::new(lines).style(surface).block(
                ratatui::widgets::Block::bordered()
                    .style(surface)
                    .border_style(pane_border_style(true))
                    .title("排序"),
            ),
            popup,
        );
        return;
    }
    if let InputMode::DockerSortDialog { cursor, desc, list } = mode {
        // DOCKER-UI-14：容器排序对话框——先绘制锚定栏容器列表，仅 Clear
        // 弹窗矩形（与确认弹窗、目录排序对话框同源）。
        let pane_area = docker_select_pane_area(frame.area(), state);
        if pane_area.width > 0 && pane_area.height > 0 {
            render_docker_select_list(frame, state, list, pane_area, true);
        }
        let popup = sort_dialog_rect(frame.area());
        let surface = tutor_surface_style();
        frame.render_widget(ratatui::widgets::Clear, popup);
        frame.render_widget(ratatui::widgets::Block::new().style(surface), popup);
        let cur_sort = list.sort;
        let mut lines: Vec<Line> = crate::app::docker_ui::DOCKER_SORT_FIELDS
            .iter()
            .enumerate()
            .map(|(idx, (_lo, _hi, label, field))| {
                let current = cur_sort
                    .filter(|s| s.field == *field)
                    .map(|s| if s.desc { "desc" } else { "asc" });
                let pending = if idx == *cursor {
                    Some(if *desc { "desc" } else { "asc" })
                } else {
                    None
                };
                let text = match (current, pending) {
                    (Some(cur), Some(pend)) => format!("{label}  [{cur} → {pend}]"),
                    (Some(cur), None) => format!("{label}  [{cur}]"),
                    (None, Some(pend)) => format!("{label}  [→ {pend}]"),
                    (None, None) => (*label).to_owned(),
                };
                if idx == *cursor {
                    Line::from(text).style(Style::new().add_modifier(Modifier::REVERSED))
                } else {
                    Line::from(text)
                }
            })
            .collect();
        lines.push(Line::from(""));
        lines.push(Line::from(SORT_HINT_NAV));
        lines.push(Line::from(
            "首字母直接应用；i/I(或e/E)=镜像名，小写升序，大写降序",
        ));
        frame.render_widget(
            Paragraph::new(lines).style(surface).block(
                ratatui::widgets::Block::bordered()
                    .style(surface)
                    .border_style(pane_border_style(true))
                    .title("排序（容器）"),
            ),
            popup,
        );
        return;
    }
    if let InputMode::ArchiveDialog {
        input,
        field,
        format_idx,
        checksum_idx,
        target_side: _,
        target_dir: _,
    } = mode
    {
        // M48-8：只清空/绘制对话框自身矩形，不再遮罩整个界面。
        let area = frame.area();
        let popup = crate::app::render::archive_dialog_rect(area);
        frame.render_widget(ratatui::widgets::Clear, popup);
        // M45-9c：格式/校验仅高亮选中项——用 spans 逐项着色，不再整行 REVERSED。
        let fmt_spans: Vec<Span> = ARCHIVE_FORMATS
            .iter()
            .enumerate()
            .flat_map(|(i, f)| {
                let label = format!(" {}  ", f.ext().trim_start_matches('.'));
                if i == *format_idx {
                    vec![Span::styled(
                        label,
                        Style::new().add_modifier(Modifier::REVERSED),
                    )]
                } else {
                    vec![Span::from(label)]
                }
            })
            .collect();
        let cks_spans: Vec<Span> = ARCHIVE_CHECKSUMS
            .iter()
            .enumerate()
            .flat_map(|(i, c)| {
                let label = format!(
                    " {}  ",
                    match c {
                        ops::Checksum::Md5 => "md5",
                        ops::Checksum::Sha256 => "sha256",
                        ops::Checksum::None => "none",
                    }
                );
                if i == *checksum_idx {
                    vec![Span::styled(
                        label,
                        Style::new().add_modifier(Modifier::REVERSED),
                    )]
                } else {
                    vec![Span::from(label)]
                }
            })
            .collect();
        // M45-9c：名称字段去后缀显示（后缀在格式行右侧已显式给出）。
        let shown_name = crate::app::render::strip_archive_ext(input);
        let line_name = if *field == 0 {
            Line::from(vec![
                Span::from("名称: "),
                Span::styled(
                    format!("{shown_name}▏"),
                    Style::new().add_modifier(Modifier::REVERSED),
                ),
            ])
        } else {
            Line::from(format!("名称: {shown_name}"))
        };
        // M48-8：当前字段整行背景高亮（Tab 切换后可辨），选中值仍反显。
        let field_style = Style::new().bg(Color::DarkGray).fg(Color::White);
        let mut fmt_line = vec![Span::from("格式: ")];
        fmt_line.extend(fmt_spans);
        let line_fmt = if *field == 1 {
            Line::from(fmt_line).style(field_style)
        } else {
            Line::from(fmt_line)
        };
        let mut cks_line = vec![Span::from("校验: ")];
        cks_line.extend(cks_spans);
        let line_cks = if *field == 2 {
            Line::from(cks_line).style(field_style)
        } else {
            Line::from(cks_line)
        };
        let lines = vec![
            line_name,
            line_fmt,
            line_cks,
            Line::from("Tab=切字段 ←→/空格=换值 回车=创建 Esc=取消"),
        ];
        frame.render_widget(
            Paragraph::new(lines).block(ratatui::widgets::Block::bordered().title("归档创建")),
            popup,
        );
        return;
    }
    if let InputMode::HistoryMenu { cursor, d_pending } = mode {
        // M16 NAV-2：历史菜单浮窗（居中遮罩；条目 live 取自 history[..=hist_pos]）。
        let area = frame.area();
        frame.render_widget(ratatui::widgets::Clear, area);
        frame.render_widget(
            ratatui::widgets::Block::new().style(Style::new().bg(Color::Black)),
            area,
        );
        let popup = centered_rect(area);
        let tab_hist = state.active_tab();
        let hist_pos = tab_hist.focused_hist_pos();
        let lines: Vec<Line> = tab_hist
            .focused_history()
            .iter()
            .take(hist_pos + 1)
            .enumerate()
            .map(|(idx, loc)| {
                // 标记放行首：长路径被浮窗宽度截断时标记仍可见（Windows
                // 路径可达数十列，行尾标记会被截掉）。
                let mut text = if idx == hist_pos {
                    "● ".to_owned()
                } else {
                    String::new()
                };
                text.push_str(&loc.display_path());
                if idx == *cursor {
                    Line::from(text).style(Style::new().add_modifier(Modifier::REVERSED))
                } else {
                    Line::from(text)
                }
            })
            .collect();
        frame.render_widget(
            Paragraph::new(lines).block(ratatui::widgets::Block::bordered().title(if *d_pending {
                "目录历史（再按 d 移除该条 / Esc 取消）"
            } else {
                "目录历史（Enter=导航 dd=移除 Esc=关闭）"
            })),
            popup,
        );
        return;
    }
    if let InputMode::ContextMenu { cursor, anchor } = mode {
        // FEAT-3 / POPUP-UX-2 / RCLICK-UX：右键菜单浮窗（锚定指针）；只清/绘
        // 自身矩形，边框之外的目录列表保留（OVERLAY-CONTRACT OV-1/OV-6）。
        let area = frame.area();
        let popup = context_menu_rect(area, *anchor);
        frame.render_widget(ratatui::widgets::Clear, popup);
        frame.render_widget(
            ratatui::widgets::Block::new().style(tutor_surface_style()),
            popup,
        );
        let lines: Vec<Line> = CONTEXT_MENU
            .iter()
            .enumerate()
            .map(|(idx, label)| {
                if idx == *cursor {
                    Line::from((*label).to_owned())
                        .style(Style::new().add_modifier(Modifier::REVERSED))
                } else {
                    Line::from((*label).to_owned())
                }
            })
            .collect();
        frame.render_widget(
            Paragraph::new(lines).block(overlay_block("操作菜单（Enter=执行 Esc=关闭）")),
            popup,
        );
        return;
    }
    if let InputMode::OpenMenu { cursor, items } = mode {
        // UX-FIX-1219：`:file` 浮窗只清/绘制自身矩形，边框之外保留 rvifm 原界面。
        let popup = open_menu_rect(frame.area(), items.len());
        frame.render_widget(ratatui::widgets::Clear, popup);
        frame.render_widget(
            ratatui::widgets::Block::new().style(tutor_surface_style()),
            popup,
        );
        let lines: Vec<Line> = items
            .iter()
            .enumerate()
            .map(|(idx, entry)| {
                let text = entry.display();
                if idx == *cursor {
                    Line::from(text).style(Style::new().add_modifier(Modifier::REVERSED))
                } else {
                    Line::from(text)
                }
            })
            .collect();
        frame.render_widget(
            Paragraph::new(lines).block(
                ratatui::widgets::Block::bordered()
                    .style(tutor_surface_style())
                    .title("打开方式（Enter=执行 Esc=关闭）"),
            ),
            popup,
        );
        return;
    }
    if let InputMode::DockerConfirm {
        action,
        container,
        state: list,
    } = mode
    {
        // DOCKER-UI-14 / DOCKER-UI-5-4：确认弹窗不隐藏容器列表——先绘制
        // 锚定栏容器列表（与 DockerSelect 同源），弹窗仅 Clear 自身矩形。
        let pane_area = docker_select_pane_area(frame.area(), state);
        if pane_area.width > 0 && pane_area.height > 0 {
            render_docker_select_list(frame, state, list, pane_area, true);
        }
        if let Some(dormant) = state.active_tab().docker_dormant.as_ref()
            && dormant.anchor != state.active_tab().focus
        {
            let [_, left, right, _] = pane_layout(frame.area(), state.config.ui.layout(), false);
            let anchor_area = match dormant.anchor {
                crate::tab::Focus::Left => left,
                crate::tab::Focus::Right => right,
            };
            if anchor_area.width > 0 && anchor_area.height > 0 {
                render_docker_select_list(frame, state, &dormant.list, anchor_area, false);
            }
        }
        // DOCKER-UI-3 §10.6：确认弹窗沿用既有 confirm 视觉组件（红框 + ⚠）。
        let rect = confirm_rect(frame.area(), CONFIRM_LIST_HEIGHT + 3);
        frame.render_widget(ratatui::widgets::Clear, rect);
        let border = Style::new().fg(Color::Red).add_modifier(Modifier::BOLD);
        let title = Line::from(format!("⚠ {}", action.title()))
            .style(border)
            .centered();
        let block = ratatui::widgets::Block::bordered()
            .title(title)
            .border_style(border);
        let inner = block.inner(rect);
        frame.render_widget(block, rect);
        let [body, foot] = ratatui::layout::Layout::vertical([
            ratatui::layout::Constraint::Min(1),
            ratatui::layout::Constraint::Length(1),
        ])
        .areas(inner);
        let lines = vec![
            Line::from(action.question(&container.name)),
            Line::from(format!("{} ({})", container.name, container.short_id())),
        ];
        frame.render_widget(Paragraph::new(lines), body);
        let key_yes = Span::styled(
            " y ",
            Style::new()
                .bg(Color::Red)
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        );
        let key_no = Span::styled(" n / Esc ", Style::new().add_modifier(Modifier::REVERSED));
        let footer = Line::from(vec![
            key_yes,
            Span::from(crate::i18n::confirm_footer_confirm()),
            key_no,
            Span::from(" 取消"),
        ])
        .style(Style::new().bg(Color::DarkGray).fg(Color::White));
        frame.render_widget(Paragraph::new(footer), foot);
        return;
    }
    if let InputMode::DockerSelect(list) = mode {
        let pane_area = docker_select_pane_area(frame.area(), state);
        if pane_area.width > 0 && pane_area.height > 0 {
            render_docker_select_list(frame, state, list, pane_area, true);
        }
    }
    if let InputMode::RemoteSelect(list) = mode {
        let pane_area = remote_select_pane_area(frame.area(), state);
        if pane_area.width > 0 && pane_area.height > 0 {
            render_remote_list(frame, state, list, pane_area, true);
        }
        if list.preview.open {
            let [_, left, right, _] = pane_layout(frame.area(), state.config.ui.layout(), false);
            let preview_area = if pane_area == left { right } else { left };
            if preview_area != pane_area && preview_area.width > 0 && preview_area.height > 0 {
                render_remote_preview_pane(frame, list, preview_area);
            }
        }
    }
    if let InputMode::RemotePreviewSearch { input, list } = mode {
        let pane_area = remote_select_pane_area(frame.area(), state);
        if pane_area.width > 0 && pane_area.height > 0 {
            render_remote_list(frame, state, list, pane_area, false);
        }
        let [_, left, right, _] = pane_layout(frame.area(), state.config.ui.layout(), false);
        let preview_area = if pane_area == left { right } else { left };
        if preview_area.width > 0 && preview_area.height > 0 {
            let search_style = if list.preview.focused {
                vifm_style("TopLineSel")
            } else {
                vifm_style("TopLine")
            };
            let title_area = ratatui::layout::Rect {
                height: 1,
                ..preview_area
            };
            frame.render_widget(
                Paragraph::new(Line::from(search_input_spans(input, title_area.width)))
                    .style(search_style),
                title_area,
            );
            let body = ratatui::layout::Rect {
                y: preview_area.y + 1,
                height: preview_area.height - 1,
                ..preview_area
            };
            render_remote_preview_pane(frame, list, body);
        }
        return;
    }
    if let InputMode::RemoteForm { form, list } = mode {
        render_remote_form(frame, state, form, list);
        return;
    }
    if let InputMode::RemoteDeleteConfirm {
        list,
        indices,
        cursor,
        scroll,
    } = mode
    {
        render_remote_delete_confirm(frame, state, list, indices, *cursor, *scroll);
        return;
    }
    if let InputMode::RemoteSortDialog { cursor, desc, list } = mode {
        let pane_area = remote_select_pane_area(frame.area(), state);
        if pane_area.width > 0 && pane_area.height > 0 {
            render_remote_list(frame, state, list, pane_area, true);
        }
        let popup = sort_dialog_rect(frame.area());
        let surface = tutor_surface_style();
        frame.render_widget(ratatui::widgets::Clear, popup);
        frame.render_widget(ratatui::widgets::Block::new().style(surface), popup);
        let mut lines: Vec<Line> = crate::app::remote_list::REMOTE_SORT_FIELDS
            .iter()
            .enumerate()
            .map(|(idx, (_lo, _hi, label, field))| {
                let current = (list.sort.field == *field).then_some(if list.sort.desc {
                    "desc"
                } else {
                    "asc"
                });
                let pending = (idx == *cursor).then_some(if *desc { "desc" } else { "asc" });
                let text = match (current, pending) {
                    (Some(cur), Some(pend)) => format!("{label}  [{cur} → {pend}]"),
                    (Some(cur), None) => format!("{label}  [{cur}]"),
                    (None, Some(pend)) => format!("{label}  [→ {pend}]"),
                    (None, None) => (*label).to_owned(),
                };
                if idx == *cursor {
                    Line::from(text).style(Style::new().add_modifier(Modifier::REVERSED))
                } else {
                    Line::from(text)
                }
            })
            .collect();
        lines.push(Line::from(""));
        lines.push(Line::from(SORT_HINT_NAV));
        lines.push(Line::from("首字母直接应用；小写升序，大写降序"));
        frame.render_widget(
            Paragraph::new(lines).style(surface).block(
                ratatui::widgets::Block::bordered()
                    .style(surface)
                    .border_style(pane_border_style(true))
                    .title("排序（远端）"),
            ),
            popup,
        );
        return;
    }
    // DOCKER-UI-7：驻留的容器列表固定绘在原锚定栏，焦点在对侧时用失焦样式；
    // 不随 tab.focus 搬家，也不遮住对侧目录。
    if !matches!(
        mode,
        InputMode::DockerSelect(_)
            | InputMode::DockerPreview { .. }
            | InputMode::DockerLogs { .. }
            | InputMode::DockerConfirm { .. }
            | InputMode::DockerSortDialog { .. }
    ) && let Some(dormant) = state.active_tab().docker_dormant.as_ref()
    {
        let area = frame.area();
        let [_, left, right, _] = pane_layout(area, state.config.ui.layout(), false);
        let pane_area = match dormant.anchor {
            crate::tab::Focus::Left => left,
            crate::tab::Focus::Right => right,
        };
        if pane_area.width > 0 && pane_area.height > 0 {
            render_docker_select_list(frame, state, &dormant.list, pane_area, false);
        }
    }
    if let InputMode::DockerPreview {
        detail,
        scroll,
        state: list,
        ..
    } = mode
    {
        // DOCKER-UI-4-2：`w` 预览显示在对侧，列表保留在焦点栏。
        let area = frame.area();
        let [_, left, right, _] = pane_layout(area, state.config.ui.layout(), false);
        let (focused_pane, opposite_pane) = if state.active_tab().focus == crate::tab::Focus::Right
        {
            (right, left)
        } else {
            (left, right)
        };
        // DOCKER-UI-6：列表与详情预览的标题/边框/选中行高亮随 tab.preview_focus
        // 在 S1（列表焦点）/ S2（详情焦点）切换，与目录预览契约同源。
        let preview_focused = state.active_tab().preview_focus;
        if focused_pane.width > 0 && focused_pane.height > 0 {
            render_docker_select_list(frame, state, list, focused_pane, !preview_focused);
        }
        // DOCKER-VIEW-POLISH-4：复用原预览模块标题 + 方框框体，与目录/o/O 预览一致。
        let title = format!("docker://{}", detail.name);
        let detail_area = if opposite_pane.width > 0 && opposite_pane.height > 0 {
            opposite_pane
        } else {
            // 单栏布局回退：全屏详情。
            area
        };
        let (_, inner) =
            crate::app::preview::render_view_box(frame, detail_area, &title, preview_focused);
        let lines = docker_ui::build_detail_lines(detail, inner.width);
        let max_scroll = lines.len().saturating_sub(inner.height as usize);
        let start = (*scroll).min(max_scroll);
        frame.render_widget(
            Paragraph::new(lines.into_iter().skip(start).collect::<Vec<_>>()),
            inner,
        );
    }
    if let InputMode::DockerLogs {
        container,
        lines: log_lines,
        scroll,
        ..
    } = mode
    {
        // DOCKER-UI-3 §10.5：无法打开外部终端时的内嵌只读日志快照。
        let area = frame.area();
        frame.render_widget(ratatui::widgets::Clear, area);
        let content_h = area.height.saturating_sub(1).max(1);
        let mut lines: Vec<Line<'static>> = vec![Line::from(Span::styled(
            format!(
                "docker logs {}（最近 {} 行 · 只读快照）",
                container,
                log_lines.len()
            ),
            Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        ))];
        lines.push(Line::from(""));
        if log_lines.is_empty() {
            lines.push(Line::from(Span::styled(
                "—",
                Style::new().add_modifier(Modifier::DIM),
            )));
        } else {
            lines.extend(log_lines.iter().cloned().map(Line::from));
        }
        let max_scroll = lines.len().saturating_sub(content_h as usize);
        let start = (*scroll).min(max_scroll);
        let content = ratatui::layout::Rect {
            height: content_h,
            ..area
        };
        frame.render_widget(
            Paragraph::new(lines.into_iter().skip(start).collect::<Vec<_>>()),
            content,
        );
    }
    if let InputMode::JumpSelect {
        input,
        cursor,
        entries,
        kind,
        normal,
        g_pending: _,
    } = mode
    {
        // M8-12：跳转选择器覆盖层（纯只读；分级与 pick 一致）。
        // M21-E8：80%×80% 居中、无全屏遮罩（双 pane 可见）；标题标示
        // 搜索/Normal 子态。
        let area = frame.area();
        let popup = jump_rect(area);
        let base = match kind {
            JumpKind::Unified => "跳转（合一 · 全局时钟）",
            JumpKind::Dir => "跳转（仅目录 · dir 时钟）",
            JumpKind::File => "跳转（仅文件 · file 时钟）",
            JumpKind::Recent => "跳转（近期 · 时间倒序）",
        };
        let mode_mark = if *normal {
            " · Normal（j/k/gg/G/l）"
        } else {
            " · /搜索"
        };
        let title = format!("{base}{mode_mark}");
        let visible = filter_jump(entries, input);
        let items: Vec<ListItem> = visible
            .iter()
            .enumerate()
            .map(|(idx, e)| {
                let topic_mark = if e.topic == "dir" {
                    "[目录]"
                } else {
                    "[文件]"
                };
                let bm = if e.keyword.is_empty() {
                    String::new()
                } else {
                    format!(" ✦{}", e.keyword)
                };
                ListItem::new(Line::from(format!("{topic_mark}{bm} {}", e.path))).style(
                    if idx == *cursor {
                        Style::new().add_modifier(Modifier::REVERSED)
                    } else {
                        Style::new()
                    },
                )
            })
            .collect();
        // M45-5b：与鼠标命中共用同一 geometry（jump_areas）。
        let inner = crate::app::render::jump_areas(area);
        frame.render_widget(ratatui::widgets::Block::bordered().title(title), popup);
        frame.render_widget(Paragraph::new(Line::from(format!("/{}", input))), inner[0]);
        let list = ratatui::widgets::List::new(items)
            .highlight_style(Style::new().add_modifier(Modifier::REVERSED));
        let mut list_state = ratatui::widgets::ListState::default().with_selected(Some(*cursor));
        frame.render_stateful_widget(list, inner[1], &mut list_state);
        frame.render_widget(
            Paragraph::new(if *normal {
                "j/k=移动 gg/G=顶尾 l/Enter=选定 输入字符=搜索 Esc=关闭"
            } else {
                "输入=筛选 方向键=移动 Enter=选定 Esc=Normal"
            }),
            inner[2],
        );
        return;
    }
    if let Some(session) = &state.tutor {
        let crate::tutor::TutorSession {
            module,
            idx,
            marks,
            done,
            review,
        } = session;
        // M42-1：底部 Tutor Panel——主 TUI 背景保持可见（操作上下文），
        // 面板占底部约 1/4（状态栏其下不受影响）。左列 prompt/expected，
        // 右列进度与按键提示；done 为结算 Summary。
        // TUTOR-BADGE-4：面板下限提到 8 行，窄屏也要容得下右侧三行提示；
        // 上限 10 与主渲染 `tutor_panel_height` 的收缩口径一致。
        let panel_h = (frame.area().height / 4)
            .clamp(8, 10)
            .min(frame.area().height.saturating_sub(2));
        let panel_y = frame.area().height.saturating_sub(panel_h + 1);
        let panel_area = ratatui::layout::Rect {
            x: 0,
            y: panel_y,
            width: frame.area().width,
            height: panel_h,
        };
        // FIX-5-2：仅清除面板区域的下层内容——目录列表文字不得从面板空白
        // 行透出干扰 prompt/expected 可读性（面板之外主 TUI 仍可见）。
        frame.render_widget(ratatui::widgets::Clear, panel_area);
        // M77-3：面板计数用完整模块的持久化进度，不再用本次 session 子集/本次作答。
        let base = crate::tutor::module_by_id(&module.id);
        let total = base
            .as_ref()
            .map(|b| b.items.len())
            .unwrap_or(module.items.len());
        let session_mastered = marks.iter().filter(|(_, ok)| *ok).count();
        let progress_entry = state.tutor_progress.get(&module.id);
        let mastered = progress_entry
            .map(|p| {
                base.as_ref().map_or(p.mastered.len(), |b| {
                    p.mastered
                        .iter()
                        .filter(|id| b.items.iter().any(|i| &i.id == *id))
                        .count()
                })
            })
            .unwrap_or(session_mastered);
        let skipped = progress_entry
            .map(|p| p.skipped.len())
            .unwrap_or(marks.len().saturating_sub(session_mastered));
        let display_total = base.as_ref().map(|b| b.items.len()).unwrap_or(total);
        let display_idx = module
            .items
            .get(*idx)
            .and_then(|item| {
                base.as_ref()
                    .and_then(|b| b.items.iter().position(|i| i.id == item.id))
            })
            .map(|p| p + 1)
            .unwrap_or_else(|| (*idx + 1).min(display_total));
        let review_tag = if *review {
            crate::i18n::tutor_guide("review_tag", "（复习）")
        } else {
            String::new()
        };
        let title = crate::i18n::tutor_guide(
            "panel_title",
            "🎓 向导模式: %{name}%{review} (%{idx}/%{total})",
        )
        .replace("%{name}", &module.name)
        .replace("%{review}", &review_tag)
        .replace("%{idx}", &display_idx.to_string())
        .replace("%{total}", &display_total.to_string());
        // M86-4：tutor 面板外框统一用焦点样式（与其它 pane 同源）。
        // TUTOR-BADGE-3：Clear 后用主题 surface/bg 铺满面板，内容不透出。
        let block = ratatui::widgets::Block::bordered()
            .title(title)
            .style(tutor_surface_style())
            .border_style(pane_border_style(true));
        if *done {
            let lines = vec![
                Line::from(
                    crate::i18n::tutor_guide(
                        "module_done",
                        "模块完成！掌握 %{mastered}/%{total}，未掌握 %{skipped}。",
                    )
                    .replace("%{mastered}", &mastered.to_string())
                    .replace("%{total}", &total.to_string())
                    .replace("%{skipped}", &skipped.to_string()),
                ),
                Line::from("未掌握项已记录（M42-2 起本地持久化，下次进入优先复习）。"),
                Line::from(if narrow {
                    "Enter=其它模块  Ctrl+Q 退出（已保存）"
                } else {
                    "Enter=继续学习其它模块（:tutor）  Ctrl+Q 退出（作答已即时保存）。"
                }),
            ];
            frame.render_widget(Paragraph::new(lines).block(block), panel_area);
        } else if let Some(item) = module.items.get(*idx) {
            let inner = block.inner(panel_area);
            // M120-6：移除底部按键提示行，正文占满内区（紧凑布局）。
            let body = inner;
            let (left, separator, right) = if narrow {
                // M100-1：窄屏单列——去掉竖线与右侧计数列。
                (
                    body,
                    ratatui::layout::Rect::default(),
                    ratatui::layout::Rect::default(),
                )
            } else {
                let [l, sp, r] = ratatui::layout::Layout::horizontal([
                    ratatui::layout::Constraint::Percentage(68),
                    ratatui::layout::Constraint::Length(1),
                    ratatui::layout::Constraint::Min(0),
                ])
                .areas(body);
                (l, sp, r)
            };
            let mut left_lines = vec![
                Line::from(Span::styled(
                    format!("💡 {}", item.prompt),
                    Style::new().add_modifier(Modifier::BOLD),
                )),
                Line::from(String::new()),
                Line::from(format!(
                    "{}{}",
                    crate::i18n::tutor_guide("expected_prefix", "预期: "),
                    item.expected
                )),
            ];
            if *review {
                left_lines.push(Line::from(crate::i18n::tutor_guide(
                    "review_notice",
                    "🔁 复习模式：未掌握项已排前",
                )));
            }
            if let Some(req) = &item.requires {
                left_lines.push(Line::from(format!(
                    "🔧 环境依赖（{req}）——无此环境可 Ctrl+N 跳过"
                )));
            }
            // TUTOR-BADGE-4：右侧「掌握进度」下方补三行判定/退出快捷键提示，
            // 与进度区底部的导航提示（j/k=选择 等）分工不重复；muted 前景、
            // 与「掌握进度」左对齐。窄屏无右列时并入单列内容，仍可读。
            let muted_fg = crate::theme::color_token("text.muted")
                .or_else(|| crate::theme::color_token("text.dim"))
                .unwrap_or(Color::DarkGray);
            let hint_style = Style::new().fg(muted_fg);
            let hint_lines = [
                Line::from(Span::styled(
                    crate::i18n::tutor_guide("hint_mastered", "[Ctrl+Y] 掌握"),
                    hint_style,
                )),
                Line::from(Span::styled(
                    crate::i18n::tutor_guide("hint_not_mastered", "[Ctrl+N] 未掌握"),
                    hint_style,
                )),
                Line::from(Span::styled(
                    crate::i18n::tutor_guide("hint_quit", "[Ctrl+Q] 退出"),
                    hint_style,
                )),
            ];
            let mut right_lines = vec![Line::from(Span::styled(
                crate::i18n::tutor_guide("mastery_progress", "掌握进度 %{mastered}/%{total}")
                    .replace("%{mastered}", &mastered.to_string())
                    .replace("%{total}", &total.to_string()),
                hint_style,
            ))];
            right_lines.extend(hint_lines.iter().cloned());
            if narrow {
                left_lines.extend(hint_lines.iter().cloned());
            }
            let sep_style = Style::new().fg(pane_border_style(true).fg.unwrap_or(Color::DarkGray));
            let sep_lines: Vec<Line> = (0..body.height)
                .map(|_| Line::from(Span::styled("│", sep_style)))
                .collect();
            frame.render_widget(block, panel_area);
            frame.render_widget(
                Paragraph::new(left_lines).wrap(ratatui::widgets::Wrap { trim: true }),
                left,
            );
            if !narrow {
                frame.render_widget(Paragraph::new(sep_lines), separator);
                frame.render_widget(
                    Paragraph::new(right_lines).wrap(ratatui::widgets::Wrap { trim: true }),
                    right,
                );
            }
        } else {
            // idx 越界兜底（正常不可达：done 先于越界成立）。
            frame.render_widget(
                Paragraph::new(vec![Line::from("（条目越界）")]).block(block),
                panel_area,
            );
        }
    }
    // STATUSLINE-3SEG：所有可达模式只产出 (badge, 中段文本)，统一由
    // statusline_three_segments 拼成三段式状态栏；覆盖层不得绕开此构造。
    let (badge, body): (String, Vec<Span<'static>>) = match mode {
        InputMode::LiveFind {
            normal: _,
            focus_viewer: _,
        } => (String::new(), Vec::new()), // 覆盖层提前 return，不可达
        InputMode::DuView { .. }
        | InputMode::DupView { .. }
        | InputMode::TutorResetConfirm { .. } => {
            (String::new(), Vec::new()) // 确认框提前 return，不可达（M56-8）
        }
        InputMode::JobDetail { .. } => {
            (String::new(), Vec::new()) // 详情覆盖层提前 return，不可达（M28-3）
        }
        InputMode::Queue { .. } => {
            (String::new(), Vec::new()) // 队列覆盖层提前 return，不可达（M36-7）
        }
        InputMode::TutorList { .. } | InputMode::TutorListSearch { .. } => {
            (String::new(), Vec::new()) // 列表覆盖层提前 return，不可达
        }
        InputMode::ReplaceInput => {
            // C03：REPLACE —— 交互输入阶段 badge 显式 REPLACE（STATUSLINE-CONTRACT §3）。
            (
                "REPLACE".to_owned(),
                crate::app::replace::status_body(state).unwrap_or_default(),
            )
        }
        InputMode::ReplaceConfirm | InputMode::ReplaceConfirmAll => {
            // C03：REPLACE CONFIRM —— 确认流程 badge 显式 REPLACE CONFIRM（STATUSLINE-CONTRACT §3）。
            (
                "REPLACE CONFIRM".to_owned(),
                crate::app::replace::status_body(state).unwrap_or_default(),
            )
        }
        InputMode::ViewerSearch { input } => {
            // VIEW-CONTRACT S3：查看区搜索 → VIEW badge。
            let (cur, total) = preview_live_match_counts(state, input);
            (
                "VIEW".to_owned(),
                vec![Span::from(format!("/{input}  [{cur}/{total}]"))],
            )
        }
        InputMode::ArchiveDialog { .. } => {
            // 覆盖层提前 return，实际不可达。
            (String::new(), Vec::new())
        }
        InputMode::RemotePass { name, input, .. } => {
            // M22-3：masked 渲染（`*` 逐字符替换，同 AskPass）。
            let masked = "*".repeat(input.chars().count());
            (
                "REMOTE PASS".to_owned(),
                vec![Span::from(format!(
                    "远端口令（{name}）: {masked} [Enter=连接 Esc=取消]"
                ))],
            )
        }
        InputMode::RemoteFingerprint { fp, .. } => {
            // M39-4：首连指纹确认——指纹展示 + y/n。
            (
                "REMOTE FINGERPRINT".to_owned(),
                vec![Span::from(format!(
                    "主机指纹 {fp} [y=接受并写入 known_hosts n=拒绝]"
                ))],
            )
        }
        InputMode::Rename { input, pos, .. } => {
            // M21-E4：插入光标可视化（'▏' 标记当前插入位）。
            let chars: Vec<char> = input.chars().collect();
            let mut s = String::new();
            for (i, c) in chars.iter().enumerate() {
                if i == *pos {
                    s.push('▏');
                }
                s.push(*c);
            }
            if *pos >= chars.len() {
                s.push('▏');
            }
            (
                "RENAME".to_owned(),
                vec![Span::from(format!("重命名: {s} [Enter=应用 Esc=取消]"))],
            )
        }
        InputMode::PasteConflictRename { input, pos } => {
            // PASTE-RENAME-1：复用内联重命名光标可视化。
            let chars: Vec<char> = input.chars().collect();
            let mut s = String::new();
            for (i, c) in chars.iter().enumerate() {
                if i == *pos {
                    s.push('▏');
                }
                s.push(*c);
            }
            if *pos >= chars.len() {
                s.push('▏');
            }
            (
                "CONFLICT RENAME".to_owned(),
                vec![Span::from(format!("粘贴新名称: {s} [Enter=应用 Esc=取消]"))],
            )
        }
        InputMode::SortDialog { .. } => (String::new(), Vec::new()), // 提前 return，不可达
        InputMode::DockerSortDialog { .. } => (String::new(), Vec::new()), // 覆盖层提前 return
        InputMode::ContextMenu { .. } => (String::new(), Vec::new()), // 覆盖层提前 return
        InputMode::OpenMenu { .. } => (String::new(), Vec::new()),   // 覆盖层提前 return
        InputMode::HistoryMenu { .. } => (String::new(), Vec::new()), // 覆盖层提前 return
        InputMode::Command { input, comp, .. } => {
            // CONTRACT-3/STATUSLINE-CONTRACT §3：S1=COMMAND、S2=COMMAND
            // NORMAL、S3=COMMAND VISUAL、S4=COMMAND ARGS。
            let blink = (std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
                / 500)
                .is_multiple_of(2);
            // C01/COMMAND §7：状态栏中段禁止按键提示；仅 S4 参数面板保留。
            let (name, prefix, hint) = match comp {
                None => ("COMMAND", ":", ""),
                Some(c) if c.arg.is_some() => (
                    "COMMAND ARGS",
                    ":",
                    if c.arg.as_ref().is_some_and(|a| a.filter.is_some()) {
                        " 输入过滤 · Enter 确认 · Esc 清空 · Ctrl-C 取消"
                    } else {
                        " / 搜索 · ↑↓/j/k 选择 · Enter 填充 · Esc 返回 · Ctrl-C 取消"
                    },
                ),
                Some(c) if c.normal => {
                    let visual = c.visual.is_some() || !c.tags.is_empty();
                    if visual {
                        ("COMMAND VISUAL", "", "")
                    } else {
                        ("COMMAND NORMAL", "", "")
                    }
                }
                Some(c) if c.candidates.is_empty() => ("COMMAND", ":", " 无匹配项"),
                Some(_) => ("COMMAND", ":", ""),
            };
            let text = if prefix == ":" {
                format!("{prefix}{input}{}{hint}", if blink { "▋" } else { " " })
            } else {
                format!("{input}{hint}")
            };
            (name.to_owned(), vec![Span::from(text)])
        }
        InputMode::Search { input, .. } => {
            // FIX-1：输入期实时匹配计数；无匹配 0/0 并提示。
            let query = input.trim();
            let text = if query.is_empty() {
                format!("/{input}")
            } else {
                let (cur, total) = tab.search_status(query);
                let mut text = format!("/{input}  [{cur}/{total}]");
                if total == 0 {
                    text.push_str("  无匹配");
                }
                text
            };
            ("SEARCH".to_owned(), vec![Span::from(text)])
        }
        InputMode::Filter { input } => ("FILTER".to_owned(), vec![Span::from(format!("={input}"))]),
        InputMode::FrecencyPreviewSearch { input } => {
            // VIEW-CONTRACT S3：frecency 查看区搜索 → FRECENCY VIEW badge。
            let (cur, total) = preview_live_match_counts(state, input);
            (
                "FRECENCY VIEW".to_owned(),
                vec![Span::from(format!("/{input}  [{cur}/{total}]"))],
            )
        }
        InputMode::HelpView { .. }
        | InputMode::MessagesView { .. }
        | InputMode::MessagesSearch { .. } => (String::new(), Vec::new()), // 覆盖层提前 return
        InputMode::HelpSearch { .. } => (String::new(), Vec::new()), // 同上，保持语义一致
        InputMode::RemoteSelect(list) => {
            let (cur, total) = list.search_status();
            let badge = if list.preview.focused {
                "REMOTE VIEW"
            } else if list.visual.is_some() {
                "REMOTE VISUAL"
            } else if matches!(
                list.search,
                crate::app::remote_list::RemoteSearchState::FilterInput { .. }
                    | crate::app::remote_list::RemoteSearchState::Filtered { .. }
            ) {
                "REMOTE FILTER"
            } else if list.search.is_input() {
                "REMOTE SEARCH"
            } else {
                "REMOTE NORMAL"
            };
            let text = if list.visual.is_some() {
                format!(
                    "已选中 {} 项",
                    list.visual_range().map_or(0, |(lo, hi)| hi - lo + 1)
                )
            } else if !list.tags.is_empty() {
                format!("已标记 {} 项", list.tags.len())
            } else {
                match &list.search {
                    crate::app::remote_list::RemoteSearchState::Input { query }
                    | crate::app::remote_list::RemoteSearchState::Normal { query }
                        if !query.trim().is_empty() =>
                    {
                        if total == 0 {
                            format!("/{query}  [0/0] 无匹配")
                        } else {
                            format!("/{query}  [{cur}/{total}]")
                        }
                    }
                    crate::app::remote_list::RemoteSearchState::FilterInput { query }
                    | crate::app::remote_list::RemoteSearchState::Filtered { query }
                        if !query.trim().is_empty() =>
                    {
                        if total == 0 {
                            format!("={query}  [0/0] 无匹配")
                        } else {
                            format!("={query}  [{cur}/{total}]")
                        }
                    }
                    _ => String::new(),
                }
            };
            (badge.to_owned(), vec![Span::from(text)])
        }
        InputMode::RemoteSortDialog { .. }
        | InputMode::RemotePreviewSearch { .. }
        | InputMode::RemoteForm { .. }
        | InputMode::RemoteDeleteConfirm { .. } => (String::new(), Vec::new()),
        InputMode::DockerSelect(list) => {
            let total = list.visible_len();
            let text = match &list.search {
                // DOCKER-UI-15：常规态中段置空，位置计数由右段容器信息统一承载。
                docker_ui::DockerSearchState::Off => String::new(),
                docker_ui::DockerSearchState::Input { query }
                | docker_ui::DockerSearchState::Normal { query } => {
                    // DOCKER-UI-12：搜索计数按匹配项而非可见过滤结果（与目录列表同源）。
                    let (cur, total) = list.search_status(query);
                    if total == 0 {
                        format!("/{query}  [0/0] 无匹配")
                    } else {
                        format!("/{query}  [{cur}/{total}]")
                    }
                }
                docker_ui::DockerSearchState::FilterInput { query }
                | docker_ui::DockerSearchState::Filtered { query } => {
                    let prefix = "=";
                    let cur = if total == 0 { 0 } else { list.cursor + 1 };
                    if total == 0 {
                        format!("{prefix}{query}  [0/0] 无匹配")
                    } else {
                        format!("{prefix}{query}  [{cur}/{total}]")
                    }
                }
            };
            // DOCKER-UI-13：模式名唯一事实来源 STATUSLINE-CONTRACT §3。
            let badge = match &list.search {
                docker_ui::DockerSearchState::Input { .. } => "DOCKER SEARCH",
                docker_ui::DockerSearchState::FilterInput { .. }
                | docker_ui::DockerSearchState::Filtered { .. } => "DOCKER FILTER",
                _ => "DOCKER NORMAL",
            };
            (badge.to_owned(), vec![Span::from(text)])
        }
        InputMode::DockerPreview { detail, .. } => (
            "DOCKER VIEW".to_owned(),
            vec![Span::from(format!("{}  只读详情预览", detail.name))],
        ),
        InputMode::DockerLogs { container, .. } => (
            "DOCKER LOGS".to_owned(),
            vec![Span::from(format!(
                "{container}  只读日志快照  无法打开外部终端"
            ))],
        ),
        InputMode::DockerConfirm { .. } => (String::new(), Vec::new()), // 弹窗提前 return
        InputMode::JumpSelect { .. } => (String::new(), Vec::new()),    // 覆盖层提前 return
        InputMode::Jobs { .. } => (String::new(), Vec::new()),          // 作业菜单覆盖层提前 return
        InputMode::TrashMenu { .. } => (String::new(), Vec::new()),     // 暂存区覆盖层提前 return
        InputMode::FileInfo { .. } => (String::new(), Vec::new()),      // 详情覆盖层提前 return
        InputMode::Confirm { .. }
        | InputMode::ConfirmTagDelete { .. }
        | InputMode::ConfirmPaste { .. }
        | InputMode::ConfirmExternalDelete { .. }
        | InputMode::ConfirmLiveFindDelete { .. } => {
            (String::new(), Vec::new()) // M46-10：居中弹窗提前 return，不可达
        }
        InputMode::AskPass { input, op } => {
            // M12-3：密码 masked 渲染（`*` 逐字符替换），带操作描述。
            let masked = "*".repeat(input.chars().count());
            (
                "ASKPASS".to_owned(),
                vec![Span::from(format!(
                    "sudo 密码: {masked} [Enter=确认 Esc=取消] {}",
                    op.describe()
                ))],
            )
        }
        InputMode::Normal => (
            statusline_mode_name(tab).to_owned(),
            normal_status_body(state),
        ),
    };
    // REPLACE-3：:replace 流程期间不叠加旧消息，状态栏中段只留输入行 / 进度提示。
    // FIX-REMOTE-UX-5：T1 连接失败提示由 remote_connecting.error 派生，随 T1 清理同步消失。
    let conn_error = if matches!(mode, InputMode::RemoteSelect(_)) {
        state
            .remote_connecting
            .as_ref()
            .and_then(|c| c.error.as_deref())
    } else {
        None
    };
    let msg = if crate::app::replace::is_replace_mode(mode) {
        None
    } else {
        msg.or(conn_error)
    };
    let pending_w = state
        .pending_keys
        .as_ref()
        .map_or(0, |p| unicode_width::UnicodeWidthStr::width(p.as_str()) + 1);
    let right_override = if let InputMode::DockerSelect(list) = mode {
        Some(statusline_docker_info_span(
            list,
            (status_area.width as usize).saturating_sub(pending_w),
        ))
    } else if let InputMode::RemoteSelect(list) = mode {
        Some(statusline_remote_info_span(
            list,
            (status_area.width as usize).saturating_sub(pending_w),
        ))
    } else {
        None
    };
    let status =
        statusline_three_segments(state, status_area.width, &badge, body, msg, right_override);
    // M27-2：状态行——vifm 模式套 StatusLine 样式（黑字白底回退）。
    let status_para = if state.config.ui.pane_borders {
        Paragraph::new(status)
    } else {
        Paragraph::new(status).style(vifm_style("StatusLine"))
    };
    frame.render_widget(status_para, status_area);
    // REMOTE-UX-3：首连指纹/口令居中弹窗——只清自身矩形，标签栏与状态栏保持可见。
    if let InputMode::RemoteFingerprint { name, fp, .. } = mode {
        render_remote_fingerprint_overlay(frame, name, fp);
    }
    if let InputMode::RemotePass { name, input, .. } = mode {
        render_remote_pass_overlay(frame, name, input);
    }
    // M86-2：frecency 覆盖层最后绘制——对侧目录面板保持原样，不被空白遮罩覆盖；
    // 焦点栏由搜索 UI 接管，popup 始终置顶。
    if state.active_tab().pane_frecency.is_some() {
        render_frecency_panes_with_msg(frame, state, msg);
    }
    // M50-1：命令补全浮层（复用 frecency overlay 的 List/选中样式语义）。
    if let InputMode::Command {
        input: cmd_input,
        comp: Some(comp),
        ..
    } = mode
        && !comp.candidates.is_empty()
    {
        // M58-6：多行外部命令在顶部预览（不截断为单行）。
        if let Some(candidate) = comp.candidates.get(comp.index) {
            let preview_lines = command_preview_lines(candidate);
            if preview_lines.len() > 1 {
                let h = (preview_lines.len() + 2)
                    .min(frame.area().height.saturating_sub(4) as usize)
                    .max(3) as u16;
                let preview = ratatui::layout::Rect {
                    x: frame.area().x,
                    y: frame.area().y.saturating_add(1),
                    width: frame.area().width,
                    height: h,
                };
                frame.render_widget(ratatui::widgets::Clear, preview);
                frame.render_widget(
                    Paragraph::new(
                        preview_lines
                            .into_iter()
                            .map(Line::from)
                            .collect::<Vec<_>>(),
                    )
                    .block(
                        ratatui::widgets::Block::bordered()
                            .title("命令补全（Enter 填充 / Ctrl+Enter 执行）"),
                    ),
                    preview,
                );
            }
        }
        // CMD-EXT-2/3：S4 面板高度按参数候选数计算（上方便捷说明占 2 行）。
        let arg_count = comp.arg.as_ref().map(|a| a.args.len() + 2);
        let rect =
            command_completion_rect(frame.area(), arg_count.unwrap_or(comp.candidates.len()));
        frame.render_widget(ratatui::widgets::Clear, rect);
        // M112-1：fzf 式方框——整框一个边框，顶部 `>` 输入框 + 下方候选列表。
        let box_block = ratatui::widgets::Block::bordered().border_style(vifm_style("Border"));
        let box_inner = box_block.inner(rect);
        frame.render_widget(box_block, rect);
        let [input_line, list_area] = ratatui::layout::Layout::vertical([
            ratatui::layout::Constraint::Length(1),
            ratatui::layout::Constraint::Min(0),
        ])
        .areas(box_inner);
        let blink = (std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
            / 500)
            .is_multiple_of(2);
        // M120-3：Normal 态不显示输入框/光标——用高亮背景显示 NORMAL 与
        // 当前 filter；SEARCH 态保留 `>` 输入框与闪烁光标。
        // CONTRACT-3：背景与状态栏 badge 同源（statusline_badge_style）。
        let input_display = if comp.normal {
            // M123：Normal 背景铺满命令框，只显示 filter 内容，不显示 "Normal" 字样。
            let text = format!(" {cmd_input}");
            let used = unicode_width::UnicodeWidthStr::width(text.as_str());
            let fill = (input_line.width as usize).saturating_sub(used);
            Line::from(Span::styled(
                format!("{text}{}", " ".repeat(fill)),
                statusline_badge_style(),
            ))
        } else {
            Line::from(vec![
                Span::styled("> ", Style::new().fg(Color::LightYellow)),
                Span::from(cmd_input.clone()),
                Span::styled(
                    if blink { "▋" } else { " " },
                    Style::new().fg(Color::LightYellow),
                ),
            ])
        };
        frame.render_widget(Paragraph::new(input_display), input_line);
        let visible = list_area.height as usize;
        let total = comp.candidates.len();
        // M58-4：选中项始终滚入可见区（与索引同源推导，不在多处保存状态）。
        let offset = completion_offset(comp.index, total, visible);
        let thumb_lo = offset.saturating_mul(visible) / total.max(1);
        let thumb_hi =
            ((offset + visible).saturating_mul(visible) / total.max(1)).max(thumb_lo + 1);
        let lines: Vec<Line> = if let Some(arg) = comp.arg.as_ref() {
            // CMD-EXT-2/3 + CMD-ARG-SEARCH-1：上方说明或 `/` 搜索行 + 下方参数候选。
            let mut out = vec![
                if let Some(q) = arg.filter.as_deref() {
                    Line::from(vec![
                        Span::styled("/", Style::new().fg(Color::LightYellow)),
                        Span::from(q.to_owned()),
                        Span::styled("▋", Style::new().fg(Color::LightYellow)),
                    ])
                } else {
                    Line::from(Span::styled(
                        format!(" {}", arg.help),
                        Style::new().fg(Color::LightYellow),
                    ))
                },
                Line::from(""),
            ];
            let visible_args = arg.visible();
            let arg_offset = completion_offset(arg.index, visible_args.len(), visible.max(1));
            for (row, (_, (value, desc))) in visible_args
                .iter()
                .enumerate()
                .skip(arg_offset)
                .take(visible)
            {
                let style = if row == arg.index {
                    selected_row_style(true)
                } else {
                    Style::new()
                };
                out.push(
                    Line::from(vec![
                        Span::from(format!(" {:<20}", value)),
                        Span::from(desc.as_str()),
                    ])
                    .style(style),
                );
            }
            out
        } else {
            comp.candidates
                .iter()
                .enumerate()
                .skip(offset)
                .take(visible)
                .enumerate()
                .map(|(row, (i, name))| {
                    // M58-1：描述常显（路径候选无专有说明时给通用描述）。
                    let desc = comp
                        .descs
                        .get(i)
                        .filter(|d| !d.is_empty())
                        .cloned()
                        .unwrap_or_else(|| "文件/路径".to_owned());
                    // C02：锚点 visual_cursor / 选区范围 visual_selected / 光标与
                    // tag selected_row_style 三者独立 token（缺失回退选中项样式）。
                    let is_anchor = comp.visual == Some(i);
                    let in_visual = comp
                        .visual
                        .is_some_and(|a| (a.min(comp.index)..=a.max(comp.index)).contains(&i));
                    let style = if is_anchor {
                        visual_cursor_style(true)
                    } else if in_visual {
                        visual_selected_style(true)
                    } else if i == comp.index || comp.tags.contains(&i) {
                        selected_row_style(true)
                    } else {
                        Style::new()
                    };
                    let marker = if row >= thumb_lo && row <= thumb_hi {
                        "█"
                    } else {
                        "░"
                    };
                    Line::from(vec![
                        Span::from(format!(" {:<20}", name)),
                        Span::from(desc),
                        Span::from(format!(" {marker}")),
                    ])
                    .style(style)
                })
                .collect()
        };
        frame.render_widget(Paragraph::new(lines), list_area);
    }
    // SEARCH-UX-3：搜索结果面板最后绘制——先跑完主渲染，对侧目录 pane 保持
    // 可见且不可交互；REPLACE-3 的 :replace 流程同样由面板渲染。
    if state.live_find.is_some() {
        match mode {
            InputMode::LiveFind {
                normal,
                focus_viewer,
            } => render_live_find(frame, state, msg, *normal, *focus_viewer),
            m if crate::app::replace::is_replace_mode(m) => {
                render_live_find(frame, state, msg, true, false)
            }
            _ => {}
        }
    }
    crate::app::selection::render_overlay(frame, state);
}
