use super::*;

/// Width passed to mdcat, matching the pane that displays the preview.
/// SEARCH-UX-1：搜索视图与 frecency 面板一样，查看区固定占半屏——按 `[ui] layout`
/// 取宽度会在 Single 布局下按整屏渲染，行宽超出实际窗格。
/// 查看区实际宽度 → markdown 渲染宽度（去掉行号 gutter 4 列）。
pub(crate) fn markdown_view_width(view_width: u16) -> u16 {
    view_width.saturating_sub(4).max(1)
}

pub(crate) fn markdown_preview_width(state: &AppState, terminal_width: u16) -> u16 {
    // zM 最大化：查看区占满主区，按全宽重新换行（与渲染几何同源）。
    let tab = state.active_tab();
    let zoomed = tab.viewer.as_ref().is_some_and(|v| v.zoom)
        || tab.pane_frecency.as_ref().is_some_and(|p| p.preview_zoom)
        || state.live_find.as_ref().is_some_and(|lf| lf.preview.zoom);
    if zoomed {
        return markdown_view_width(terminal_width);
    }
    let columns = if state.active_tab().pane_frecency.is_some() || state.live_find.is_some() {
        terminal_width.saturating_sub(1) / 2
    } else {
        match state.config.ui.layout() {
            crate::config::LayoutMode::Single | crate::config::LayoutMode::PreviewBottom => {
                terminal_width
            }
            crate::config::LayoutMode::Dual | crate::config::LayoutMode::PreviewRight => {
                terminal_width.saturating_sub(1) / 2
            }
        }
    };
    markdown_view_width(columns)
}

/// PREVIEW-LOADING：盲文 spinner 帧（100ms 切换）。纯函数，可测试。
pub(crate) fn braille_spinner(elapsed_ms: u64) -> &'static str {
    const FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
    FRAMES[((elapsed_ms / 100) as usize) % FRAMES.len()]
}

/// PREVIEW-LOADING：预览加载提示。animations=false 或 NO_COLOR 时静态 `[⋯]`。
pub(crate) fn preview_loading_label(state: &AppState, suffix: &str) -> String {
    let anim_on = state.config.ui.animations && std::env::var_os("NO_COLOR").is_none();
    let head = if anim_on {
        braille_spinner(crate::app::render::anim_elapsed_ms())
    } else {
        "[⋯]"
    };
    if suffix.is_empty() {
        format!("{head} 加载中…")
    } else {
        format!("{head} 加载中… {suffix}")
    }
}

/// M34-4：查看器内容渲染（M17 VIEW-1 文本 + 图片/目录/PDF/Office 分流）——
/// 对侧 pane 复用：render_right_pane（焦点左）与 render()（焦点右）分派到
/// 非焦点 pane。预览目标 = preview_path()（M34-4 起焦点感知）。
pub(crate) fn render_view_content(
    frame: &mut Frame,
    state: &AppState,
    area: ratatui::layout::Rect,
) {
    // REPLACE-3：:replace 确认流程期间，对侧查看区显示会话内存中的当前文件
    // （定位到匹配行并高亮当前匹配处；COMMAND-CONTRACT §10.5）——不读盘，
    // 已替换处即时可见。
    if crate::app::replace::viewer_in_pane(state) {
        crate::app::replace::render_viewer(frame, state, area);
        return;
    }
    let tab = state.active_tab();
    // ZOOM-FIX：查看区自持有该矩形，先清空以防最大化时底层列表内容透出。
    frame.render_widget(ratatui::widgets::Clear, area);
    // THUMB-GRID：网格模式直接渲染缩略图网格（解码/编码与单图预览
    // 同源，走 ImageEngine 同一路径）。
    if let Some(grid) = tab.thumb_grid.as_ref() {
        render_thumb_grid(frame, state, area, grid);
        return;
    }
    // DOCKER-UI-8/DOCKER-UI-9：远端目录预览按目录列表样式结构化渲染（逻辑标题 +
    // 无边框）；仅当快照 key 与当前焦点条目逻辑 key 一致时渲染，避免快速滚动
    // 后显示上一个目录的旧快照。
    if tab.view_mode
        && let Some(dir) = tab.remote_dir_preview.as_ref()
        && tab.current_preview_key().as_deref() == Some(dir.key.as_str())
    {
        render_remote_dir_preview(frame, state, area, tab, dir);
        return;
    }
    // M52-1：`:view` 恒对侧预览，目标取焦点栏光标文件（M34-4 焦点感知语义）。
    // M53-3：归档成员走临时只读副本（由事件循环按光标解出）。
    // M118-8：当前光标文件优先——防抖期间显示「预览生成中」占位，稳定后
    // 直接渲染新文件，不再停留在第一个已提交文件。
    // DOCKER-UI-9：远端/归档预览必须严格匹配当前焦点条目 key，不 fallback 到
    // 旧 viewer 文件（否则快速滚动后高亮条目与对侧预览错位）；物理目录保留
    // 既有 fallback 语义。
    let keyed_preview = matches!(
        tab.focused_location(),
        crate::tab::Location::Remote { .. } | crate::tab::Location::Archive { .. }
    );
    let path = if keyed_preview {
        tab.preview_target()
    } else {
        tab.preview_target().or_else(|| {
            if tab.view_mode {
                tab.viewer.as_ref().and_then(|v| v.path.clone())
            } else {
                None
            }
        })
    };
    let Some(path) = path else {
        // DOCKER-PREVIEW-ALIGN：不再渲染独立的无边框「预览准备中…」占位；
        // 远端/归档等待态与本地预览/目录列表同源，临时副本或目录快照就绪后
        // 同区域切换最终渲染，key 不匹配时同样只显示当前条目的等待态。
        let title = tab.preview_placeholder_title();
        let focused = preview_pane_focused(state, tab, tab.viewer.as_ref());
        let focused_item = tab.focused_entries().get(tab.focused_cursor());
        let remote_dir_wait = matches!(tab.focused_location(), crate::tab::Location::Remote { .. })
            && focused_item.is_some_and(|i| i.is_dir);
        if remote_dir_wait {
            // DOCKER-UI-12：远端目录等待期也在同一预览方框内显示加载提示，
            // 与最终目录预览及普通目录预览的「预览」标识一致。
            let (_, inner) = render_view_box(frame, area, &title, focused);
            frame.render_widget(Paragraph::new(preview_loading_label(state, "")), inner);
            return;
        }
        if matches!(
            tab.focused_location(),
            crate::tab::Location::Archive { .. } | crate::tab::Location::Remote { .. }
        ) {
            // 远端/归档文件（含归档内目录）等待期与本地文件预览同源：逻辑标题 +
            // 方框 + §9 元数据面板，字段取父目录已加载条目，不访问远端、不读内容。
            let (show_path, inner) = render_view_box(frame, area, &title, focused);
            crate::app::metadata_panel::render_entry_metadata_panel(
                frame,
                &title,
                focused_item,
                inner,
                show_path,
            );
            return;
        }
        let (_, inner) = render_preview_title_row(frame, area, &title, focused);
        frame.render_widget(Paragraph::new("无可预览内容"), inner);
        return;
    };
    render_view_path(frame, state, &path, area, tab.viewer.as_ref());
}

/// DOCKER-UI-8：预览区焦点判定——目录/远端目录/普通文件共用同一 `quick` 口径，
/// 保证等待占位、目录快照与最终预览的标题/边框焦点样式一致。
fn preview_pane_focused(
    state: &AppState,
    tab: &crate::tab::Tab,
    viewer_state: Option<&crate::tab::ViewerState>,
) -> bool {
    let quick = !tab.preview_focus && tab.pane_frecency.as_ref().is_none_or(|p| !p.preview_focus);
    if state.live_find.is_some() {
        // FIX-GREP-FOCUS-1：LiveFind（`:grep`）默认焦点在结果列表，
        // 仅 Tab 进入查看区（或 :replace 查看区接管）时才高亮预览标题/边框。
        let _ = viewer_state;
        state.live_find_focus_viewer
    } else {
        !quick
    }
}

/// DOCKER-UI-8：共享预览标题行（`TopLineSel`/`TopLine` 整行铺底），返回
/// `(标题是否超宽, 余下内容区)`。`render_view_box`、等待占位与远端目录预览共用。
pub(crate) fn render_preview_title_row(
    frame: &mut Frame,
    area: ratatui::layout::Rect,
    title: &str,
    focused: bool,
) -> (bool, ratatui::layout::Rect) {
    use ratatui::layout::{Constraint, Layout};
    use ratatui::text::Line;
    use ratatui::widgets::{Clear, Paragraph};
    let title_style = if focused {
        crate::app::render::vifm_style("TopLineSel")
    } else {
        crate::app::render::vifm_style("TopLine")
    };
    let [title_area, rest] =
        Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(area);
    let show_path = unicode_width::UnicodeWidthStr::width(title) > title_area.width as usize;
    frame.render_widget(Clear, title_area);
    frame.render_widget(
        Paragraph::new(Line::from(title.to_owned())).style(title_style),
        title_area,
    );
    (show_path, rest)
}

/// DOCKER-UI-8 / DOCKER-UI-12：远端目录预览——逻辑标题 + 方框预览框体，
/// 内部与目录列表共享行首空白、图标、目录尾 `/`、类型着色、属性列/名称预算与窄屏 detail。
fn render_remote_dir_preview(
    frame: &mut Frame,
    state: &AppState,
    area: ratatui::layout::Rect,
    tab: &crate::tab::Tab,
    dir: &crate::tab::RemoteDirPreview,
) {
    let focused = preview_pane_focused(state, tab, tab.viewer.as_ref());
    let (_, list_area) = render_view_box(frame, area, &dir.key, focused);
    if list_area.width == 0 || list_area.height == 0 {
        return;
    }
    if dir.entries.is_empty() {
        frame.render_widget(Paragraph::new("（空目录）"), list_area);
        return;
    }
    let narrow = state.config.ui.narrow_threshold > 0
        && frame.area().width < state.config.ui.narrow_threshold;
    let narrow_detail = narrow && state.config.ui.narrow_list_mode == "detail";
    let date_format = crate::app::render::list_date_format(list_area.width as usize);
    let show_attrs = !narrow && state.config.ui.attrs_column && date_format.is_some();
    let name_budget = match (show_attrs, date_format) {
        (true, Some(fmt)) => {
            crate::app::render::list_name_budget(list_area.width as usize, false, fmt)
        }
        _ => (list_area.width as usize)
            .saturating_sub(5 + crate::app::render::LIST_LEADING_BLANK.len()),
    };
    let mut lines: Vec<Line> = Vec::new();
    let max_lines = list_area.height as usize;
    let truncated_note = dir.truncated && max_lines > 1;
    let entries_max = if truncated_note {
        max_lines.saturating_sub(1)
    } else {
        max_lines
    };
    for item in dir.entries.iter().take(entries_max) {
        let ft = crate::app::render::filetype_style(item.filetype_class());
        let budget = if item.is_dir {
            name_budget.saturating_sub(1)
        } else {
            name_budget
        };
        let display_name = crate::app::render::clip_name(&item.name, budget);
        let mut spans = vec![
            Span::from(crate::app::render::LIST_LEADING_BLANK),
            Span::from(crate::app::render::icon_prefix(
                item.icon.glyph,
                item.is_dir,
                state.config.ui.icons,
            )),
        ];
        let label = if item.is_dir {
            format!("{display_name}/")
        } else {
            display_name.clone()
        };
        spans.push(Span::styled(label, ft));
        if show_attrs {
            let name_width = crate::app::render::list_name_width(&display_name, item.is_dir);
            let pad = name_budget.saturating_sub(name_width);
            spans.push(Span::from(" ".repeat(pad)));
            let size = if item.is_dir {
                "<DIR>".to_owned()
            } else {
                crate::tab::format_size(item.size)
            };
            if let Some(fmt) = date_format {
                let attr = crate::app::render::list_attr_text(&size, item.mtime, fmt);
                spans.push(Span::styled(attr, Style::new().add_modifier(Modifier::DIM)));
            }
        }
        lines.push(Line::from(spans));
        if narrow_detail {
            let size = if item.is_dir {
                "<DIR>".to_owned()
            } else {
                crate::tab::format_size(item.size)
            };
            lines.push(Line::from(Span::styled(
                format!(
                    "    {} · {}",
                    size,
                    crate::tab::format_mtime_min(item.mtime)
                ),
                Style::new().fg(Color::DarkGray),
            )));
        }
    }
    if truncated_note && lines.len() < max_lines {
        lines.push(Line::from(Span::styled(
            "… 列表已截断",
            Style::new().fg(Color::DarkGray),
        )));
    }
    frame.render_widget(Paragraph::new(lines), list_area);
}

/// THUMB-GRID：缩略图网格渲染（标题 + 边框 + 网格；焦点格反显）。
fn render_thumb_grid(
    frame: &mut Frame,
    state: &AppState,
    area: ratatui::layout::Rect,
    grid: &crate::thumbs::ThumbGrid,
) {
    let focused = state.active_tab().preview_focus || state.active_tab().thumb_grid.is_some();
    let title_style = if focused {
        crate::app::render::vifm_style("TopLineSel")
    } else {
        crate::app::render::vifm_style("TopLine")
    };
    let title_label = format!(
        "thumbs · 缩略图网格（{}/{}，j/k 移动，Enter 打开，Esc 退出）",
        grid.focus.min(grid.paths.len().saturating_sub(1)) + 1,
        grid.paths.len()
    );
    let [title_area, box_area] = ratatui::layout::Layout::vertical([
        ratatui::layout::Constraint::Length(1),
        ratatui::layout::Constraint::Min(0),
    ])
    .areas(area);
    frame.render_widget(ratatui::widgets::Clear, title_area);
    frame.render_widget(
        ratatui::widgets::Paragraph::new(ratatui::text::Line::from(title_label)).style(title_style),
        title_area,
    );
    let box_block = ratatui::widgets::Block::bordered()
        .border_style(crate::app::render::pane_border_style(true));
    let inner = box_block.inner(box_area);
    frame.render_widget(box_block, box_area);
    crate::thumbs::render_grid(
        frame,
        &state.thumb_cache,
        &state.image_engine,
        inner,
        grid,
        state.config.ui.animations,
    );
}

/// IMGUX-FIX3：线程协议缓存的缩放/回退状态（图片与 PDF 共用）。
#[derive(Debug, Clone, Copy)]
struct PreviewScaleState {
    scale: f32,
    fallback_halfblocks: bool,
    sixel_shrink_attempts: u8,
}

impl Default for PreviewScaleState {
    fn default() -> Self {
        Self {
            scale: 1.0,
            fallback_halfblocks: false,
            sixel_shrink_attempts: 0,
        }
    }
}

/// PREVIEW-FIX：创建线程化协议缓存。worker 在后台消费 `ResizeRequest` 做
/// resize+encode；UI 线程只发请求/渲染已编码协议（图片与 PDF 视觉页共用）。
fn new_thread_preview(
    state: &AppState,
    path: &std::path::Path,
    page: Option<u32>,
    img: &image::DynamicImage,
    inner: ratatui::layout::Rect,
    scale_state: PreviewScaleState,
) -> crate::state::ThreadPreview {
    let (req_tx, req_rx): (
        std::sync::mpsc::Sender<ratatui_image::thread::ResizeRequest>,
        std::sync::mpsc::Receiver<ratatui_image::thread::ResizeRequest>,
    ) = std::sync::mpsc::channel();
    let (resp_tx, resp_rx): (
        std::sync::mpsc::Sender<crate::state::ResizeResult>,
        std::sync::mpsc::Receiver<crate::state::ResizeResult>,
    ) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        while let Ok(request) = req_rx.recv() {
            let result = request.resize_encode().map_err(|_| ());
            if resp_tx.send(result).is_err() {
                break;
            }
        }
    });
    let initial = if scale_state.fallback_halfblocks {
        state.image_engine.resize_protocol_halfblocks(img.clone())
    } else {
        state.image_engine.resize_protocol(img.clone())
    };
    let proto = ratatui_image::thread::ThreadProtocol::new(req_tx, Some(initial));
    crate::state::ThreadPreview {
        path: path.to_path_buf(),
        page,
        rect: inner,
        proto,
        rx: resp_rx,
        retry_after: None,
        pending: false,
        scale: scale_state.scale,
        sixel_shrink_attempts: scale_state.sixel_shrink_attempts,
        fallback_halfblocks: scale_state.fallback_halfblocks,
        pending_scale_rebuild: false,
    }
}

/// PREVIEW-FIX：PDF 视觉页未就绪/失败时的回退——待定只显示元数据面板
/// （避免空白帧），失败/不可用优先显示后台文本回退行，否则仍元数据面板。
/// FIX-PDF-VISUAL-WAIT / FIX-PDF-FIRST-FRAME：PDF 视觉等待统一在标题+方框内呈现，
/// 首帧与等待期直接显示元数据面板 + 尾部 `▸ ⠋ 加载中…`，翻页显示方框内盲文加载；
/// 不再出现纯加载页与元数据/路径重复之间的闪烁。
fn render_pdf_waiting(
    frame: &mut Frame,
    state: &AppState,
    path: &std::path::Path,
    page: u32,
    inner: ratatui::layout::Rect,
) {
    // 有真实文本层（有文本 PDF）→ 统一文本查看器
    if let Some((_, lines)) = state.special_preview.peek(&path.to_path_buf())
        && !lines.is_empty()
        && let Some(viewer) = state.active_tab().viewer.as_ref()
    {
        let scroll = viewer.scroll.min(lines.len());
        let end = scroll
            .saturating_add(inner.height.max(1) as usize)
            .min(lines.len());
        let slice = lines[scroll..end].to_vec();
        let occ = crate::tab::all_match_occurrences_with_base(
            &slice,
            viewer.query.as_deref().unwrap_or(""),
            scroll,
        );
        let warmup = syntax_warmup_state(std::path::Path::new("preview.md"), lines, scroll);
        render_text_viewer_lines(
            frame,
            std::path::Path::new("preview.md"),
            &slice,
            scroll,
            viewer,
            inner,
            &occ,
            None,
            &warmup,
        );
        return;
    }
    if page == 0 {
        // 首帧等待（无论 pdf_page_pending 瞬时是否置位）：统一元数据 + 尾部盲文加载
        crate::app::metadata_panel::render_metadata_panel(frame, state, path, inner, false);
        return;
    }
    // 多页翻页等待：同一方框内直接盲文加载，不另起无边框纯加载页
    frame.render_widget(Paragraph::new(preview_loading_label(state, "")), inner);
}

fn render_pdf_fallback(
    frame: &mut Frame,
    state: &AppState,
    path: &std::path::Path,
    inner: ratatui::layout::Rect,
    allow_text: bool,
    show_path: bool,
) {
    if allow_text && let Some((_, lines)) = state.special_preview.peek(&path.to_path_buf()) {
        // FIX-PDF-UNIFY-1：PDF 提取文本为 Markdown，走统一文本查看器组件
        // （行号、语法高亮、Search/CurSearch、滚动与搜索跳转）。
        if let Some(viewer) = state.active_tab().viewer.as_ref() {
            let scroll = viewer.scroll.min(lines.len());
            let end = scroll
                .saturating_add(inner.height.max(1) as usize)
                .min(lines.len());
            let slice = lines[scroll..end].to_vec();
            let occ =
                crate::tab::all_match_occurrences(lines, viewer.query.as_deref().unwrap_or(""));
            let warmup = syntax_warmup_state(std::path::Path::new("preview.md"), lines, scroll);
            render_text_viewer_lines(
                frame,
                std::path::Path::new("preview.md"),
                &slice,
                scroll,
                viewer,
                inner,
                &occ,
                None,
                &warmup,
            );
            return;
        }
        let rendered = lines
            .iter()
            .take(inner.height.max(1) as usize)
            .map(|l| Line::from(l.clone()))
            .collect::<Vec<_>>();
        frame.render_widget(Paragraph::new(rendered), inner);
    } else {
        crate::app::metadata_panel::render_metadata_panel(frame, state, path, inner, show_path);
    }
}

/// FIX-8：按给定路径复用 `:view` 的图片、Office/PDF、目录、语法高亮与
/// 二进制信息面板渲染，供 frecency 对侧预览使用。
/// DOCKER-VIEW-POLISH-4：共享预览框体（标题行 + 完整方框边框），
/// 供目录/o/O 文件预览与 Docker 容器详情预览共用，保证样式一致。
/// 返回 `(标题是否超宽, 内容区矩形)`。
pub(crate) fn render_view_box(
    frame: &mut Frame,
    area: ratatui::layout::Rect,
    title: &str,
    focused: bool,
) -> (bool, ratatui::layout::Rect) {
    use ratatui::widgets::{Block, Clear};
    let (show_path, box_area) = render_preview_title_row(frame, area, title, focused);
    let box_block = Block::bordered().border_style(crate::app::render::pane_border_style(focused));
    let inner_box = box_block.inner(box_area);
    frame.render_widget(Clear, box_area);
    frame.render_widget(box_block, box_area);
    (show_path, inner_box)
}

pub(crate) fn render_view_path(
    frame: &mut Frame,
    state: &AppState,
    path: &std::path::Path,
    area: ratatui::layout::Rect,
    viewer_state: Option<&crate::tab::ViewerState>,
) {
    let tab = state.active_tab();
    // M49-9/10：快速切换时只做轻量预览；预览获焦（Tab 进入）后才全量加载。
    let quick = !tab.preview_focus && tab.pane_frecency.as_ref().is_none_or(|p| !p.preview_focus);
    // M108：图片快判定与 `:view` 解耦——`:view` 目的就是看图，直接进入全量
    // 渲染；只有 frecency 预览未聚焦时才先显示元数据（找文件的快速导航）。
    let image_quick = tab.pane_frecency.as_ref().is_some_and(|p| !p.preview_focus);
    // M81：标题栏与目录栏同源；下方完整方框边框用 :diff 弹窗同一套焦点样式。
    // FIX-FOCUS：LiveFind 浏览区焦点由调用方传入（tab.preview_focus 不覆盖 LiveFind）。
    let focused = preview_pane_focused(state, tab, viewer_state);
    // TUNE-UI-1：预览标题只显示路径（去「· 预览」装饰）。
    // DOCKER-UI-8：归档/远端临时副本使用逻辑 key 作标题（与等待占位同源），
    // 不再暴露临时文件路径；物理路径预览保持原路径标题。
    let title_label = if tab.archive_preview_tmp.as_deref() == Some(path) {
        tab.archive_preview_key
            .clone()
            .unwrap_or_else(|| path.display().to_string().replace('\\', "/"))
    } else {
        path.display().to_string().replace('\\', "/")
    };
    let (show_path, area) = render_view_box(frame, area, &title_label, focused);
    let path = path.to_path_buf();
    // 图片：快速态只显示元数据；获焦后仍走 ImageEngine 全量渲染。
    if matches!(
        crate::preview::preview_kind(&path),
        crate::preview::PreviewKind::Image
    ) {
        if image_quick {
            crate::app::metadata_panel::render_metadata_panel(frame, state, &path, area, show_path);
            return;
        }
        let inner = area.intersection(frame.area());
        if inner.width == 0 || inner.height == 0 {
            return;
        }
        // M85：每张图独立 worker 通道——切换图片时旧发送端随协议一起丢弃，
        // 在途的旧 id 请求无法串进新图（H3）；编码失败节流重试（H2 风险）。
        let mut guard = match state.thread_preview.try_borrow_mut() {
            Ok(g) => g,
            Err(_) => return,
        };
        let now = std::time::Instant::now();
        let page = state.preview_image_page(&path);
        let image_key = (path.clone(), page);
        let cached_img = state.image_cache.peek(&image_key);
        let same_target = guard
            .as_ref()
            .is_some_and(|p| p.path.as_path() == path.as_path() && p.page == Some(page));
        let rebuild = !same_target
            || guard
                .as_ref()
                .and_then(|p| p.retry_after)
                .is_some_and(|t| t <= now)
            || guard.as_ref().is_some_and(|p| p.pending_scale_rebuild);
        if rebuild {
            let scale_state = if same_target {
                guard
                    .as_ref()
                    .map(|p| PreviewScaleState {
                        scale: p.scale,
                        fallback_halfblocks: p.fallback_halfblocks,
                        sixel_shrink_attempts: p.sixel_shrink_attempts,
                    })
                    .unwrap_or_default()
            } else {
                PreviewScaleState::default()
            };
            *guard = None;
            if let Some(img) = cached_img {
                *guard = Some(new_thread_preview(
                    state,
                    &path,
                    Some(page),
                    img,
                    inner,
                    scale_state,
                ));
            }
        }
        if let Some(preview_state) = guard.as_mut() {
            if preview_state.retry_after.is_some_and(|t| t > now) {
                preview_state.pending = true;
                frame.render_widget(Paragraph::new("图片编码失败，稍后重试…"), inner);
            } else {
                // M117：按协议实际 cell 尺寸横纵双向居中；小图保持实际大小。
                // 使用 Lanczos3 做最终缩放，避免两次 Nearest 采样导致细节发糊。
                let fit = ratatui_image::Resize::Fit(Some(ratatui_image::FilterType::Lanczos3));
                let (fw, fh) = state.image_engine.font_size_cells();
                let max_rect = cached_img
                    .map(|img| {
                        let natural = crate::image::fit_centered_rect(
                            inner,
                            img.width(),
                            img.height(),
                            fw,
                            fh,
                        );
                        crate::image::scale_centered_rect(inner, natural, preview_state.scale)
                    })
                    .unwrap_or(inner);
                let rect = preview_state
                    .proto
                    .size_for(
                        fit.clone(),
                        ratatui::layout::Size::new(max_rect.width, max_rect.height),
                    )
                    .map(|size| crate::image::centered_rect(inner, size))
                    .unwrap_or(max_rect);
                // 记录当前绘制矩形（含坐标），布局变化由 ThreadProtocol 自动发 resize。
                preview_state.rect = rect;
                let had_inner = preview_state.proto.protocol_type().is_some();
                frame.render_stateful_widget(
                    ratatui_image::StatefulImage::new().resize(fit),
                    rect,
                    &mut preview_state.proto,
                );
                preview_state.pending = !had_inner || preview_state.proto.protocol_type().is_none();
            }
        } else {
            // M117：解码超时/失败给出明确提示，不再无限停在「解码中」。
            let text = match state.image_preview_status_for(&path, page) {
                crate::state::ImagePreviewStatus::TimedOut => {
                    "图片解码超时（>5 秒），后台仍在尝试…".to_owned()
                }
                crate::state::ImagePreviewStatus::Failed => "图片解码失败，稍后重试…".to_owned(),
                _ => preview_loading_label(state, ""),
            };
            frame.render_widget(Paragraph::new(text), inner);
        }
        return;
    }
    // M21-F6：光标在目录上 → 浅层 tree（复用 M13-7 构建器，深度 2、
    // 只读快照）——不走文本读取路径，杜绝"无法读取/非 UTF-8"误报。
    if path.is_dir() {
        let inner = area;
        // M63-1：按 (目录, mtime) 缓存浅层树，超大目录不再每帧重扫。
        let stamp = std::fs::metadata(&path)
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let key = (path.clone(), stamp);
        // PERF-DRAW-2：只克隆 Arc（引用计数），不再每帧拷贝整棵浅层 tree。
        let cached = state.directory_preview_cache.borrow().get(&key).cloned();
        let items = match cached {
            Some(items) => items,
            None => match crate::tab::Tab::build_tree_entries(&path, 2) {
                Ok(items) => {
                    let items = std::sync::Arc::new(items);
                    if let Ok(mut cache) = state.directory_preview_cache.try_borrow_mut() {
                        if cache.len() >= 16 {
                            cache.clear();
                        }
                        cache.insert(key, std::sync::Arc::clone(&items));
                    }
                    items
                }
                Err(e) => {
                    frame.render_widget(Paragraph::new(format!("目录读取失败: {e}")), inner);
                    return;
                }
            },
        };
        let height = inner.height as usize;
        let mut lines: Vec<Line> = Vec::with_capacity(height);
        if items.is_empty() {
            lines.push(Line::from("（空目录）"));
        }
        for item in items.iter().take(height) {
            let depth = item.name.matches('/').count();
            let leaf = item
                .name
                .rsplit('/')
                .next()
                .unwrap_or(&item.name)
                .to_owned();
            // M47-1：缩进放在图标之前（原实现只缩进文件名，图标全部贴左边缘）。
            let indent = "  ".repeat(depth + 1);
            let label = if item.is_dir {
                format!("{leaf}/")
            } else {
                leaf
            };
            let spans = vec![
                Span::from(format!(
                    "{indent}{}",
                    crate::app::render::icon_prefix(
                        item.icon.glyph,
                        item.is_dir,
                        state.config.ui.icons
                    )
                )),
                Span::styled(label, filetype_style(item.filetype_class())),
            ];
            lines.push(Line::from(spans));
        }
        frame.render_widget(Paragraph::new(lines), inner);
        return;
    }
    let viewer = viewer_state.cloned().unwrap_or_default();
    // M21-E3：大文件截断提示前置（路径长会被 pane 宽度裁掉，放行尾不可见）。
    const VIEWER_MAX_LINES: usize = 100_000;
    // M86-1：`:view` 标题改清爽模式——只显示路径，不再塞入
    // 行号计数/「已截断」（二进制 zip 的 size/80 或 size/16 估算会给出
    // `1/11692098` 这类无意义数字）。TUNE-UI-1：去「· 预览」装饰。
    // 标题已由 render_view_box 统一绘制（TUNE-UI-1：只显示路径）。
    let inner = area;
    // M96-1：乐观占位——后台 viewer 载荷未就绪时立即给出可读反馈，
    // 不让用户盯着旧内容或空白等待。FIX-17：防抖期间 viewer_pending
    // 已被 refresh_viewer_follow 置上（目标变更但未稳定），此时渲染
    // "加载中..."会在快速 j/k 时闪个不停——必须防抖到期才进入占位。
    let debounce_ms = state.config.ui.preview_debounce_ms;
    if state
        .active_tab()
        .viewer_pending
        .as_ref()
        .is_some_and(|(p, since)| {
            p == &path && crate::tab::preview_debounce_due(*since, debounce_ms)
        })
        && tab.viewer.as_ref().and_then(|v| v.path.as_ref()) != Some(&path)
    {
        // PVIEW：防抖/加载等待期显示元数据面板（纯 stat，零内容探测），
        // 替代此前两行「加载中 + 路径」文案；不闪空白、不生成预览重活。
        crate::app::metadata_panel::render_metadata_panel(frame, state, &path, inner, show_path);
        return;
    }
    // M97：Markdown 样式行（后台渲染，复用 viewer 的滚动/检索）。
    let is_md = path.extension().is_some_and(|e| {
        matches!(
            e.to_string_lossy().to_ascii_lowercase().as_str(),
            "md" | "markdown"
        )
    });
    if is_md && state.config.preview.markdown_render {
        let width = markdown_preview_width(state, frame.area().width);
        if let Some((_, rendered_width, lines)) = state.md_preview.peek(&path)
            && *rendered_width == width
        {
            // FIX-CURSEARCH-OCC：`.md` 渲染行与文本查看器共用 occurrence 渲染，
            // 同行多个匹配分别计数，CurSearch 准确标出当前 occurrence。
            let plain_all: Vec<String> = lines
                .iter()
                .map(|l| {
                    l.spans
                        .iter()
                        .map(|span| span.content.as_ref())
                        .collect::<String>()
                })
                .collect();
            let occ = crate::tab::all_match_occurrences(
                &plain_all,
                viewer.query.as_deref().unwrap_or(""),
            );
            let scroll = viewer.scroll.min(plain_all.len());
            let end = scroll
                .saturating_add(inner.height.max(1) as usize)
                .min(plain_all.len());
            let slice = plain_all[scroll..end].to_vec();
            render_text_viewer_lines(
                frame,
                &path,
                &slice,
                scroll,
                &viewer,
                inner,
                &occ,
                None,
                &SyntaxWarmup::empty(),
            );
        } else {
            crate::app::metadata_panel::render_metadata_panel(
                frame, state, &path, inner, show_path,
            );
        }
        return;
    }
    // M21-F7：PDF/Office 分流——走共享 PreviewRenderer（pdf-inspector
    // 文本提取先行 / office_oxide 提取），失败按类型提示；不落文本读取
    // 通用路径（杜绝"无法读取（非 UTF-8 或已删除）"误报）。
    match crate::preview::preview_kind(&path) {
        crate::preview::PreviewKind::Office => {
            let inner = area;
            if let Some((_, lines)) = state.special_preview.peek(&path) {
                let rendered = lines
                    .iter()
                    .take(inner.height.max(1) as usize)
                    .map(|l| Line::from(l.clone()))
                    .collect::<Vec<_>>();
                frame.render_widget(Paragraph::new(rendered), inner);
            } else {
                // PERF-PREVIEW：渲染线程禁止同步 Office 文本提取；未就绪只显示占位。
                crate::app::metadata_panel::render_metadata_panel(
                    frame, state, &path, inner, show_path,
                );
            }
            return;
        }
        crate::preview::PreviewKind::Archive => {
            // M45-4b + M46-8：归档成员列表（Office/PDF 已在 preview_kind 中
            // 优先命中）——缓存版同源渲染，损坏/.rar 回退信息面板。
            let inner = area;
            // M46-8：按 (路径, mtime, size) 缓存成员列表，同一归档预览不再
            // 每帧重复打开/全量解压（firefox tarball 等 xz/bz2 秒出提示）。
            if let Some((_, lines)) = state.special_preview.peek(&path) {
                let rendered = lines
                    .iter()
                    .take(inner.height.max(1) as usize)
                    .map(|l| Line::from(l.clone()))
                    .collect::<Vec<_>>();
                frame.render_widget(Paragraph::new(rendered), inner);
            } else {
                // UX-FIX-1218：压缩文件尚未生成索引时也统一显示 METADATA 面板。
                crate::app::metadata_panel::render_metadata_panel(
                    frame, state, &path, inner, show_path,
                );
            }
            return;
        }
        crate::preview::PreviewKind::Pdf => {
            // AUDIT-2 + M27-3：`[preview] pdf_image_pages`（0 关）与
            // `pdf_prefer_image` 门控；M39-2：查看器改为**单页展示 + `[`/`]`
            // 翻页（任意页，按需渲染缓存）——不再 1–2 页网格。
            let pages_cfg = state.config.preview.pdf_image_pages.min(2);
            // PP-8-S2：prefer 只由后台 worker 使用（栅格化时判定文本层是否仍要图像）。
            // PREVIEW-FIX：S1（`w` 开启后列表焦点侧）同样渲染视觉页；仅 frecency /
            // live-find 的未聚焦快速预览保持文本/元数据路径。
            let s1_visual = tab.view_mode
                && !tab.preview_focus
                && tab.pane_frecency.is_none()
                && state.live_find.is_none();
            if pages_cfg > 0 && (!quick || s1_visual) {
                // PREVIEW-FIX：与 refresh_pdf_page_async 同口径——S1 换目标
                // 后 viewer.path 可能尚未追上（PAGE_CACHE 命中），此时按第 0 页
                // 渲染；与 viewer 同路径时保留 `[`/`]` 翻到的页码。
                let same_viewer_path = viewer.path.as_deref() == Some(path.as_path());
                let viewer_page = if same_viewer_path { viewer.page } else { 0 };
                // PDF-LIMIT：大 PDF 渲染分支同样钳制到第 0 页。
                let page = if crate::pdf::is_oversized_pdf(&path) {
                    0
                } else {
                    viewer_page
                };
                let inner = area;
                // PREVIEW-FIX：渲染线程只读后台解码的 `pdf_preview`，走 ThreadProtocol
                // 缓存（后台 resize+encode）；禁止每次渲染同步 decode PNG / new_protocol。
                let decoded = state
                    .pdf_preview
                    .as_ref()
                    .filter(|(p, pg, _)| p == &path && *pg == page)
                    .map(|(_, _, img)| img);
                if let Some(img) = decoded {
                    let mut guard = match state.pdf_thread_preview.try_borrow_mut() {
                        Ok(g) => g,
                        Err(_) => return,
                    };
                    let now = std::time::Instant::now();
                    let same_target = guard.as_ref().is_some_and(|p| {
                        p.path.as_path() == path.as_path() && p.page == Some(page)
                    });
                    let rebuild = !same_target
                        || guard
                            .as_ref()
                            .and_then(|p| p.retry_after)
                            .is_some_and(|t| t <= now)
                        || guard.as_ref().is_some_and(|p| p.pending_scale_rebuild);
                    if rebuild {
                        let scale_state = if same_target {
                            guard
                                .as_ref()
                                .map(|p| PreviewScaleState {
                                    scale: p.scale,
                                    fallback_halfblocks: p.fallback_halfblocks,
                                    sixel_shrink_attempts: p.sixel_shrink_attempts,
                                })
                                .unwrap_or_default()
                        } else {
                            PreviewScaleState::default()
                        };
                        *guard = None;
                        *guard = Some(new_thread_preview(
                            state,
                            &path,
                            Some(page),
                            img,
                            inner,
                            scale_state,
                        ));
                    }
                    if let Some(preview_state) = guard.as_mut() {
                        if preview_state.retry_after.is_some_and(|t| t > now) {
                            preview_state.pending = true;
                            render_pdf_waiting(frame, state, &path, page, inner);
                        } else {
                            // M117：按协议实际 cell 尺寸横纵双向居中；小图保持实际大小。
                            // IMGUX-FIX3：Sixel 超限时按当前 scale 缩小最大可用矩形。
                            let fit = ratatui_image::Resize::Fit(Some(
                                ratatui_image::FilterType::Lanczos3,
                            ));
                            let (fw, fh) = state.image_engine.font_size_cells();
                            let natural = crate::image::fit_centered_rect(
                                inner,
                                img.width(),
                                img.height(),
                                fw,
                                fh,
                            );
                            let max_rect = crate::image::scale_centered_rect(
                                inner,
                                natural,
                                preview_state.scale,
                            );
                            let rect = preview_state
                                .proto
                                .size_for(
                                    fit.clone(),
                                    ratatui::layout::Size::new(max_rect.width, max_rect.height),
                                )
                                .map(|size| crate::image::centered_rect(inner, size))
                                .unwrap_or(max_rect);
                            preview_state.rect = rect;
                            let had_inner = preview_state.proto.protocol_type().is_some();
                            frame.render_stateful_widget(
                                ratatui_image::StatefulImage::new().resize(fit),
                                rect,
                                &mut preview_state.proto,
                            );
                            let pending_now =
                                !had_inner || preview_state.proto.protocol_type().is_none();
                            preview_state.pending = pending_now;
                            if pending_now {
                                render_pdf_waiting(frame, state, &path, page, inner);
                            }
                        }
                    }
                } else if state.pdf_page_pending.as_ref() == Some(&(path.clone(), page)) {
                    render_pdf_waiting(frame, state, &path, page, inner);
                } else {
                    // 视觉失败/不可用（文本层足够且无 prefer / 解码失败）→ 文本回退。
                    render_pdf_fallback(frame, state, &path, inner, true, show_path);
                }
                return;
            }
            let inner = area;
            render_pdf_fallback(frame, state, &path, inner, true, show_path);
            return;
        }
        _ => {}
    }
    // 内容行：行号 gutter + 查询匹配高亮；视口取 viewer.scroll 起。
    // M39-1：hex 模式——二进制文件 16 字节/行（分块读取；无搜索/高亮）。
    // 显式 :binary/:hex 优先于未知类型分流。
    if viewer.hex {
        let height = inner.height as usize;
        let lines = tab.viewer_hex_lines(height).unwrap_or_default();
        let out: Vec<ratatui::text::Line> =
            lines.into_iter().map(ratatui::text::Line::from).collect();
        frame.render_widget(Paragraph::new(out), inner);
        return;
    }
    // UX-FIX-1219：未知/未匹配类型仅显示 METADATA 面板，不按文本显示。
    if crate::preview::preview_kind(&path) == crate::preview::PreviewKind::Unknown {
        crate::app::metadata_panel::render_metadata_panel(frame, state, &path, inner, show_path);
        return;
    }
    let height = inner.height as usize;
    let width = inner.width as usize;
    // M53-5/M83：按 (path, mtime, size) 缓存行，`Arc` 命中零拷贝。
    let meta = std::fs::metadata(&path).ok();
    let key: crate::state::HighlightCacheKey = (
        path.clone(),
        meta.as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0),
        meta.as_ref().map(|m| m.len()).unwrap_or(0),
    );
    // FIX-SYNTAX-WARMUP-1：缓存全文行用于语法状态预热（不参与视口行拷贝）。
    let cached_full: Option<std::sync::Arc<Vec<String>>> = state
        .text_preview_cache
        .try_borrow_mut()
        .ok()
        .and_then(|mut cache| cache.get_cloned(&key));
    // M83-1：文本一律视口渲染，不再「快速截断 → 获焦全量」。
    let query = viewer.query.as_deref().unwrap_or("");
    let (lines, base_line, occurrences): (Vec<String>, usize, Vec<(usize, usize, usize)>) =
        if let Some(view) = state
            .viewport_text
            .as_ref()
            .filter(|v| v.path() == path.as_path())
        {
            let view_lines = view.lines(viewer.scroll, height.saturating_add(1), width);
            let base = viewer.scroll;
            let occ = crate::tab::all_match_occurrences(&view_lines, query)
                .into_iter()
                .map(|(l, s, e)| (base + l, s, e))
                .collect();
            (view_lines, base, occ)
        } else {
            let parsed = if let Some(hit) = cached_full.clone() {
                hit
            } else {
                let text = std::fs::read(&path)
                    .ok()
                    .and_then(|bytes| crate::preview::decode_preview_text(&path, bytes));
                let Some(text) = text else {
                    render_fallback_lines(frame, &path, inner);
                    return;
                };
                let parsed: std::sync::Arc<Vec<String>> = std::sync::Arc::new(
                    text.lines()
                        .take(VIEWER_MAX_LINES)
                        .map(str::to_owned)
                        .collect(),
                );
                if let Ok(mut cache) = state.text_preview_cache.try_borrow_mut() {
                    cache.insert(key.clone(), parsed.clone());
                }
                parsed
            };
            // 只拷贝当前视口行（最多 height 行），不再整文件 clone。
            // MSGLOG-UX-1 共享粘性视口：scroll 作当前行，视口首行按内容高度钳制，
            // 短内容（行数 ≤ 视口高）按 j 只移当前行，内容不整体上移。
            let max_top = parsed.len().saturating_sub(height);
            let start = viewer.scroll.min(max_top);
            let end = start.saturating_add(height).min(parsed.len());
            // FIX-LONG-LINE-PERF-1：仅扫描可见行窗口（带全局行号偏移），
            // 不再每帧对全文件（含超大单行）计算 occurrence。
            let occ =
                crate::tab::all_match_occurrences_with_base(&parsed[start..end], query, start);
            (parsed[start..end].to_vec(), start, occ)
        };
    // FIX-LONG-LINE-WRAP-1：软换行模式下使用显示行（含续行）与物理行号前缀，
    // 导航/搜索按显示行进行，可滚到超大单行的右侧内容。
    let content_width = width.saturating_sub(7).max(1) as u16;
    if state.ensure_preview_wrap(&path, content_width)
        && state.viewport_text.as_ref().map(|v| v.path()) != Some(path.as_path())
        && let Ok(guard) = state.preview_wrap.try_borrow()
        && let Some((_, _, disp, map)) = guard.as_ref()
    {
        let max_top = disp.len().saturating_sub(height);
        let start = viewer.scroll.min(max_top);
        let end = start.saturating_add(height).min(disp.len());
        let lines = disp[start..end].to_vec();
        let prefixes: Vec<String> = map[start..end]
            .iter()
            .map(|&(phys, chunk)| {
                if chunk == 0 {
                    format!("{:>4} ", phys + 1)
                } else {
                    "     ".to_owned()
                }
            })
            .collect();
        let occ = crate::tab::all_match_occurrences_with_base(&lines, query, start);
        let base_phys = map.get(start).map(|(p, _)| *p).unwrap_or(start);
        let warmup_owned: SyntaxWarmup = if let Some(full) = cached_full.as_deref() {
            syntax_warmup_state(&path, full, base_phys)
        } else if let Some(view) = state
            .viewport_text
            .as_ref()
            .filter(|v| v.path() == path.as_path())
        {
            let wstart = base_phys.saturating_sub(SYNTAX_WARMUP_LIMIT);
            SyntaxWarmup {
                lines: view.lines(wstart, base_phys - wstart, 4096),
                state: None,
            }
        } else {
            SyntaxWarmup::empty()
        };
        render_text_viewer_lines(
            frame,
            &path,
            &lines,
            start,
            &viewer,
            inner,
            &occ,
            Some(&prefixes),
            &warmup_owned,
        );
        return;
    }
    let warmup: SyntaxWarmup = cached_full
        .as_deref()
        .map(|full| syntax_warmup_state(&path, full, base_line))
        .unwrap_or_default();
    render_text_viewer_lines(
        frame,
        &path,
        &lines,
        base_line,
        &viewer,
        inner,
        &occurrences,
        None,
        &warmup,
    );
}

/// FIX-CURSEARCH-VIEW：按字符窗口 `[start, start+width)` 裁剪语法高亮 token 流，
/// 与 `display` 水平窗口对齐（保留 token 样式与跨行高亮状态）。
fn slice_styled_tokens(
    tokens: Vec<(String, Style)>,
    start: usize,
    width: usize,
) -> Vec<Span<'static>> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    let end = start.saturating_add(width);
    for (text, style) in tokens {
        let chars: Vec<char> = text.chars().collect();
        let len = chars.len();
        let s = pos;
        let e = pos + len;
        pos = e;
        if e <= start || s >= end {
            continue;
        }
        let a = start.saturating_sub(s).min(len);
        let b = end.saturating_sub(s).min(len);
        let sliced: String = chars[a..b].iter().collect();
        if !sliced.is_empty() {
            out.push(Span::styled(sliced, style));
        }
    }
    out
}

/// FIX-CURSEARCH-OCC：对同一行的多个匹配 occurrence 分别叠加 Search/CurSearch 样式。
fn overlay_match_spans(
    spans: Vec<Span<'static>>,
    ranges: Vec<(usize, usize, Style)>,
) -> Vec<Span<'static>> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    for span in spans {
        let len = span.content.len();
        let span_start = pos;
        let span_end = pos + len;
        pos = span_end;
        let mut pts = vec![0, len];
        for (s, e, _) in &ranges {
            if *s > span_start && *s < span_end {
                pts.push(*s - span_start);
            }
            if *e > span_start && *e < span_end {
                pts.push(*e - span_start);
            }
        }
        pts.sort_unstable();
        pts.dedup();
        for w in pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            if a >= b {
                continue;
            }
            let mid = span_start + (a + b) / 2;
            let style = ranges
                .iter()
                .find(|(s, e, _)| mid >= *s && mid < *e)
                .map(|(_, _, st)| *st)
                .unwrap_or(span.style);
            out.push(Span::styled(span.content[a..b].to_owned(), style));
        }
    }
    out
}

/// FIX-LONG-LINE-WRAP-1：把逻辑行按内容宽度软换行为显示行，返回
/// `(显示行文本, 每个显示行对应的 (物理行号, 段序号))`；逻辑行号不变。
pub(crate) fn wrap_plain_lines(
    lines: &[String],
    content_width: usize,
) -> (Vec<String>, Vec<(usize, usize)>) {
    let width = content_width.max(1);
    let mut display = Vec::new();
    let mut map = Vec::new();
    for (phys, line) in lines.iter().enumerate() {
        let chars: Vec<char> = line.chars().collect();
        if chars.len() <= width {
            display.push(line.clone());
            map.push((phys, 0));
            continue;
        }
        for (chunk, slice) in chars.chunks(width).enumerate() {
            display.push(slice.iter().collect());
            map.push((phys, chunk));
        }
    }
    (display, map)
}

/// FIX-PDF-UNIFY-1 / FIX-CURSEARCH-OCC：统一文本查看器行渲染（行号 gutter +
/// 当前 occurrence `▶` + `Highlighter::for_path` 自动语法 + 逐 occurrence 的
/// Search/CurSearch 两级叠加），供普通文本、`.md` 与 PDF 文本回退共用。
/// `occurrences` 为 `(全局行号, byte_start, byte_end)` 出现列表，`match_line`
/// 为当前 occurrence 序号。
/// FIX-SYNTAX-WARMUP-1：HTML `<script>` 等跨行语法状态需从视口前有限行推进；
/// FIX-SYNTAX-WARMUP-2/3：严格限制预热字符预算并缓存可克隆 syntect 状态，
/// 使 `j`/`k` 滚动时无需每帧重新解析前置长行（流畅性优先）。
const SYNTAX_WARMUP_LIMIT: usize = 2000;
const SYNTAX_WARMUP_LINE_CHARS: usize = 4096;
const SYNTAX_WARMUP_CHAR_BUDGET: usize = 8192;

#[derive(Default)]
pub(crate) struct SyntaxWarmup {
    /// 尚未喂入 state 的预热行（缓存命中时为空）。
    pub(crate) lines: Vec<String>,
    /// 预热后的 syntect 状态（缓存命中时直接使用）。
    pub(crate) state: Option<crate::highlight::SyntaxState>,
}

impl SyntaxWarmup {
    pub(crate) fn empty() -> Self {
        Self::default()
    }
}

pub(crate) fn syntax_warmup_lines(full: &[String], base: usize) -> Vec<String> {
    let end = base.min(full.len());
    let start = end.saturating_sub(SYNTAX_WARMUP_LIMIT);
    let mut out: Vec<String> = Vec::new();
    let mut used = 0usize;
    for line in full[start..end].iter().rev() {
        let clipped: String = line.chars().take(SYNTAX_WARMUP_LINE_CHARS).collect();
        let len = clipped.len();
        if used + len > SYNTAX_WARMUP_CHAR_BUDGET && !out.is_empty() {
            break;
        }
        used += len;
        out.push(clipped);
    }
    out.reverse();
    out
}

struct SyntaxStateCache {
    path: std::path::PathBuf,
    dark: bool,
    base: usize,
    state: Option<crate::highlight::SyntaxState>,
}

std::thread_local! {
    static SYNTAX_STATE_CACHE: std::cell::RefCell<Option<SyntaxStateCache>> =
        const { std::cell::RefCell::new(None) };
}

/// 返回视口前的语法状态：同文件同主题滚动时从缓存位置增量推进；未命中时
/// 用有界预热行重建并缓存状态（含「无语法」的 None 缓存）。
pub(crate) fn syntax_warmup_state(
    path: &std::path::Path,
    full: &[String],
    base: usize,
) -> SyntaxWarmup {
    let dark = crate::theme::active_variant() != opaline::schema::ThemeVariant::Light;
    SYNTAX_STATE_CACHE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let first = full.first().map(String::as_str).unwrap_or("");
        if let Some(c) = guard.as_ref()
            && c.path == path
            && c.dark == dark
            && c.state.is_none()
        {
            return SyntaxWarmup::empty();
        }
        if let Some(c) = guard.as_ref()
            && c.path == path
            && c.dark == dark
            && c.base <= base
            && base.saturating_sub(c.base) <= SYNTAX_WARMUP_LIMIT
        {
            let mut h = crate::highlight::Highlighter::for_path_with_state(
                path,
                first,
                dark,
                c.state.clone().unwrap(),
            );
            let mut used = 0usize;
            let mut pos = c.base;
            let end = base.min(full.len());
            while pos < end {
                let clipped: String = full[pos].chars().take(SYNTAX_WARMUP_LINE_CHARS).collect();
                let len = clipped.len();
                if used + len > SYNTAX_WARMUP_CHAR_BUDGET {
                    break;
                }
                if let Some(hh) = h.as_mut() {
                    let _ = hh.highlight_line(&clipped);
                }
                used += len;
                pos += 1;
            }
            if pos == base || (pos == full.len() && base >= full.len()) {
                let state = h.map(crate::highlight::Highlighter::into_state);
                *guard = Some(SyntaxStateCache {
                    path: path.to_path_buf(),
                    dark,
                    base,
                    state: state.clone(),
                });
                return SyntaxWarmup {
                    lines: Vec::new(),
                    state,
                };
            }
        }
        let lines = syntax_warmup_lines(full, base);
        let mut h = crate::highlight::Highlighter::for_path(path, first, dark);
        if let Some(hh) = h.as_mut() {
            for line in &lines {
                let _ = hh.highlight_line(line);
            }
        }
        let state = h.map(crate::highlight::Highlighter::into_state);
        *guard = Some(SyntaxStateCache {
            path: path.to_path_buf(),
            dark,
            base,
            state: state.clone(),
        });
        SyntaxWarmup { lines, state }
    })
}

/// MSGLOG-UX-1：操作日志视图借用共享文本渲染器时使用的伪路径标记，
/// 命中后由 `cached_syntax_rows` 切换为日志专用高亮（无需磁盘路径）。
pub(crate) const LOG_SYNTAX_PATH: &str = "<rvifm-messages-log>";

/// FIX-SYNTAX-WARMUP-2：同一视口的语法着色结果按帧缓存，避免无内容变化时
/// 反复着色；仅保留最近一帧，内存有界。
struct SyntaxSpanCache {
    path: std::path::PathBuf,
    dark: bool,
    base_line: usize,
    width: usize,
    displays: Vec<String>,
    h_bytes: Vec<usize>,
    warmup_lines: Vec<String>,
    warmup_state: Option<crate::highlight::SyntaxState>,
    rows: Vec<Vec<Span<'static>>>,
}

std::thread_local! {
    static SYNTAX_SPAN_CACHE: std::cell::RefCell<Option<SyntaxSpanCache>> =
        const { std::cell::RefCell::new(None) };
}

#[allow(clippy::too_many_arguments)] // 视口语法缓存键与输入行集合
fn cached_syntax_rows(
    path_for_syntax: &std::path::Path,
    dark: bool,
    base_line: usize,
    width: usize,
    displays: &[String],
    h_bytes: &[usize],
    warmup: &SyntaxWarmup,
    lines: &[String],
) -> Vec<Vec<Span<'static>>> {
    SYNTAX_SPAN_CACHE.with(|cell| {
        let mut guard = cell.borrow_mut();
        if let Some(entry) = guard.as_ref()
            && entry.path == path_for_syntax
            && entry.dark == dark
            && entry.base_line == base_line
            && entry.width == width
            && entry.displays == displays
            && entry.h_bytes == h_bytes
            && entry.warmup_lines == warmup.lines
            && entry.warmup_state == warmup.state
        {
            return entry.rows.clone();
        }
        let first = lines.first().map(String::as_str).unwrap_or("");
        let mut highlighter = match warmup.state.clone() {
            Some(state) => crate::highlight::Highlighter::for_path_with_state(
                path_for_syntax,
                first,
                dark,
                state,
            ),
            None => crate::highlight::Highlighter::for_path(path_for_syntax, first, dark),
        };
        if let Some(h) = highlighter.as_mut() {
            for line in &warmup.lines {
                let _ = h.highlight_line(line);
            }
        }
        // FIX-LONG-LINE-PERF-1：仅把视口可见字符窗口（加少量上下文）交给 syntect。
        let hl_chars = width.saturating_add(32).clamp(512, 4096);
        let log_mode = path_for_syntax == std::path::Path::new(LOG_SYNTAX_PATH);
        let rows: Vec<Vec<Span<'static>>> = lines
            .iter()
            .zip(h_bytes.iter())
            .zip(displays.iter())
            .map(|((line, &h_byte), display)| {
                let visible_end = line[h_byte..]
                    .char_indices()
                    .nth(hl_chars)
                    .map(|(b, _)| h_byte + b)
                    .unwrap_or(line.len());
                let toks = if log_mode {
                    crate::highlight::log_line_spans(&line[h_byte..visible_end], dark)
                } else {
                    highlighter
                        .as_mut()
                        .map(|h| h.highlight_line(&line[h_byte..visible_end]))
                        .unwrap_or_default()
                };
                if toks.is_empty() {
                    vec![Span::from(display.clone())]
                } else {
                    slice_styled_tokens(toks, 0, width)
                }
            })
            .collect();
        *guard = Some(SyntaxSpanCache {
            path: path_for_syntax.to_path_buf(),
            dark,
            base_line,
            width,
            displays: displays.to_vec(),
            h_bytes: h_bytes.to_vec(),
            warmup_lines: warmup.lines.clone(),
            warmup_state: warmup.state.clone(),
            rows: rows.clone(),
        });
        rows
    })
}

#[allow(clippy::too_many_arguments)] // 统一文本查看器渲染参数（含软换行 gutter 前缀与预热行）
pub(crate) fn render_text_viewer_lines(
    frame: &mut Frame,
    path_for_syntax: &std::path::Path,
    lines: &[String],
    base_line: usize,
    viewer: &crate::tab::ViewerState,
    inner: ratatui::layout::Rect,
    occurrences: &[(usize, usize, usize)],
    gutter_prefixes: Option<&[String]>,
    warmup: &SyntaxWarmup,
) {
    let height = inner.height as usize;
    let width = inner.width as usize;
    let dark = crate::theme::active_variant() != opaline::schema::ThemeVariant::Light;
    let visible_lines = &lines[..lines.len().min(height)];
    let mut displays: Vec<String> = Vec::with_capacity(visible_lines.len());
    let mut h_bytes: Vec<usize> = Vec::with_capacity(visible_lines.len());
    let mut occs_per_line: Vec<Vec<(usize, usize, usize, bool)>> =
        Vec::with_capacity(visible_lines.len());
    for (i, line) in visible_lines.iter().enumerate() {
        let lineno = base_line + i;
        let line_occs: Vec<(usize, usize, usize, bool)> = occurrences
            .iter()
            .enumerate()
            .filter(|(_, (l, _, _))| *l == lineno)
            .map(|(ord, (_, s, e))| (ord, *s, *e, ord == viewer.match_line))
            .collect();
        let anchor = line_occs
            .iter()
            .find(|&&(_, _, _, cur)| cur)
            .map(|&(_, s, _, _)| s)
            .or_else(|| line_occs.first().map(|&(_, s, _, _)| s));
        let h_byte = anchor
            .map(|s| {
                let safe = s.min(line.len());
                let col = line[..safe].chars().count();
                let h_offset = col.saturating_sub(width.saturating_div(3));
                line.char_indices()
                    .nth(h_offset)
                    .map(|(b, _)| b)
                    .unwrap_or(line.len())
            })
            .unwrap_or(0);
        displays.push(line[h_byte..].chars().take(width).collect());
        h_bytes.push(h_byte);
        occs_per_line.push(line_occs);
    }
    let syntax_rows = cached_syntax_rows(
        path_for_syntax,
        dark,
        base_line,
        width,
        &displays,
        &h_bytes,
        warmup,
        visible_lines,
    );
    let mut out: Vec<Line> = Vec::with_capacity(height);
    for (i, line_occs) in occs_per_line.iter().enumerate() {
        let gutter_no = base_line + i + 1;
        // FIX-LONG-LINE-WRAP-1：软换行续行使用空白行号前缀，首段显示物理行号。
        let prefix = gutter_prefixes
            .and_then(|p| p.get(i))
            .cloned()
            .unwrap_or_else(|| format!("{gutter_no:>4} "));
        let gutter =
            if line_occs.iter().any(|&(_, _, _, cur)| cur) || base_line + i == viewer.scroll {
                format!("{prefix}▶ ")
            } else {
                format!("{prefix}│ ")
            };
        let mut spans = vec![Span::styled(
            gutter,
            Style::new().add_modifier(Modifier::DIM),
        )];
        let h_byte = h_bytes[i];
        let display = &displays[i];
        let mut content_spans = syntax_rows.get(i).cloned().unwrap_or_default();
        let ranges: Vec<(usize, usize, Style)> = line_occs
            .iter()
            .filter_map(|&(_, s, e, cur)| {
                let a = s.saturating_sub(h_byte);
                let b = e.saturating_sub(h_byte);
                (a < b && b <= display.len()).then_some((
                    a,
                    b,
                    crate::app::render::query_match_style(cur),
                ))
            })
            .collect();
        if !ranges.is_empty() {
            content_spans = overlay_match_spans(content_spans, ranges);
        }
        spans.extend(content_spans);
        out.push(Line::from(spans));
    }
    frame.render_widget(Paragraph::new(out), inner);
}

/// M83-2：缺失文件首行只显示「文件不存在」，其余情况沿用结构化信息面板。
fn render_fallback_lines(frame: &mut Frame, path: &std::path::Path, area: ratatui::layout::Rect) {
    let lines: Vec<Line<'static>> = if !path.exists() {
        vec![Line::from(format!(
            "文件不存在: {}",
            path.display().to_string().replace('\\', "/")
        ))]
    } else {
        crate::preview::file_info_text(path)
            .lines()
            .map(|l| Line::from(l.to_owned()))
            .collect()
    };
    frame.render_widget(Paragraph::new(lines), area);
}

/// M83/M113：查询命中字节区间叠加黄底和黑字，确保高亮文字对比清晰。
/// REPLACE-3：`:replace` 确认流程的查看区复用同一叠加（当前匹配处）。
/// FIX-BROWSE-SEARCH：当前匹配行——与普通匹配同色但加 BOLD，更醒目。
pub(crate) fn overlay_query_spans_bold(
    spans: Vec<Span<'static>>,
    start: usize,
    end: usize,
) -> Vec<Span<'static>> {
    let mut out = Vec::with_capacity(spans.len() + 2);
    let mut pos = 0usize;
    for span in spans {
        let len = span.content.len();
        let s = pos;
        let e = pos + len;
        pos = e;
        if len == 0 || e <= start || s >= end {
            out.push(span);
            continue;
        }
        let a = start.saturating_sub(s).min(len);
        let b = end.saturating_sub(s).min(len);
        if a > 0 {
            out.push(Span::styled(span.content[..a].to_owned(), span.style));
        }
        if b > a {
            out.push(Span::styled(
                span.content[a..b].to_owned(),
                span.style
                    .patch(crate::app::render::query_match_style(true)),
            ));
        }
        if b < len {
            out.push(Span::styled(span.content[b..].to_owned(), span.style));
        }
    }
    out
}

pub(crate) fn overlay_query_spans(
    spans: Vec<Span<'static>>,
    start: usize,
    end: usize,
) -> Vec<Span<'static>> {
    let mut out = Vec::with_capacity(spans.len() + 2);
    let mut pos = 0usize;
    for span in spans {
        let len = span.content.len();
        let s = pos;
        let e = pos + len;
        pos = e;
        if len == 0 || e <= start || s >= end {
            out.push(span);
            continue;
        }
        let a = start.saturating_sub(s).min(len);
        let b = end.saturating_sub(s).min(len);
        if a > 0 {
            out.push(Span::styled(span.content[..a].to_owned(), span.style));
        }
        if b > a {
            out.push(Span::styled(
                span.content[a..b].to_owned(),
                span.style
                    .patch(crate::app::render::query_match_style(false)),
            ));
        }
        if b < len {
            out.push(Span::styled(span.content[b..].to_owned(), span.style));
        }
    }
    out
}

/// 右 pane 渲染（M14-1；M21-F1 带路径标题与焦点边框）：M34-4 起预览渲染在
/// 非焦点 pane——焦点左 + view 模式时此函数渲染查看器/图片预览（M13-9 现状），
/// 焦点右时保持右 pane 独立目录列表（查看器由 render() 分派到左 pane）。
pub(crate) fn render_right_pane(
    frame: &mut Frame,
    state: &AppState,
    mode: &InputMode,
    area: ratatui::layout::Rect,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let tab = state.active_tab();
    let preview_focused = tab.preview_focus
        || tab.thumb_grid.is_some()
        || tab.pane_frecency.as_ref().is_some_and(|p| p.preview_focus);
    let focused = tab.focus == crate::tab::Focus::Right && !preview_focused;
    // M34-4：预览渲染在非焦点 pane——焦点左时查看器占右 pane（M13-9 现状）；
    // 焦点右时右 pane 保持目录列表导航，查看器由左侧渲染（render() 分派）。
    // M39-6：PreviewRight 布局——查看器恒在右侧（不看焦点）。
    let layout = state.config.ui.layout();
    if tab.view_mode
        && (layout == crate::config::LayoutMode::PreviewRight
            || (layout == crate::config::LayoutMode::Dual && tab.focus == crate::tab::Focus::Left))
    {
        // zM 最大化：查看器占满主区（不再局限于右栏矩形）。
        let area = if tab.viewer.as_ref().is_some_and(|v| v.zoom) {
            crate::app::render::zoomed_preview_area(frame.area())
        } else {
            area
        };
        render_view_content(frame, state, area);
        return;
    }

    // 默认：右 pane 目录列表（独立导航；M21-F1 路径标题 + 类型着色）。
    // M27-2：vifm 模式（pane_borders=false）——顶部路径行（TopLine/
    // TopLineSel 背景色区分焦点），无整框边框。
    let borders = state.config.ui.pane_borders;
    // M99-1 / NARROW-LAYOUT：只有窄屏单栏时明确标注焦点侧别；窄屏双栏不加前缀。
    let narrow = state.config.ui.narrow_threshold > 0
        && frame.area().width < state.config.ui.narrow_threshold;
    let narrow_single = narrow && layout == crate::config::LayoutMode::Single;
    // SEARCH-UNIFY：右栏焦点且目录列表 `/` 搜索时，标题行让位给共用搜索输入行。
    let right_search_input = match mode {
        crate::app::InputMode::Search { input, .. } if tab.focus == crate::tab::Focus::Right => {
            Some(input.as_str())
        }
        _ => None,
    };
    let title_width = area.width.saturating_sub(if borders { 2 } else { 0 });
    let right_path_line = match right_search_input {
        Some(q) => Line::from(crate::app::render::search_input_spans(q, title_width)),
        None => crate::app::render::pane_path_line(
            state,
            &tab.right.location,
            if narrow_single { "[右] " } else { "" },
            tab.right.filter.as_deref(),
            title_width,
        ),
    };
    let inner = if borders {
        let pane = ratatui::widgets::Block::bordered()
            .title(right_path_line.clone())
            .border_style(pane_border_style(focused));
        let inner = pane.inner(area);
        frame.render_widget(pane, area);
        inner
    } else {
        let [topline, rest] =
            Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(area);
        let path_style = if focused {
            vifm_style("TopLineSel")
        } else {
            vifm_style("TopLine")
        };
        match right_search_input {
            Some(q) => crate::app::render::render_search_input_line(frame, topline, q, path_style),
            None => frame.render_widget(Paragraph::new(right_path_line).style(path_style), topline),
        }
        rest
    };
    let parent_available = tab.right.has_parent_row();
    let list_area = if parent_available {
        let [parent, rest] =
            Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(inner);
        let style = if tab.right.on_parent_row && focused {
            Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD)
        } else {
            Style::new().add_modifier(Modifier::DIM)
        };
        // IDX-UI-2 / ARCHIVE-RIGHT-2：右栏 `..` 行同样渲染归档索引进度
        //（spinner + 成员/百分比），与左栏共用 parent_row_line。
        let animated = state.config.ui.animations && std::env::var_os("NO_COLOR").is_none();
        let parent_line = crate::app::render::parent_row_line(&tab.right.location, animated);
        frame.render_widget(Paragraph::new(parent_line).style(style), parent);
        rest
    } else {
        inner
    };
    // M34-3：右 pane 搜索高亮——焦点在右时生效（搜索输入期用实时输入，
    // 其余用已提交 tab.search；与左 pane FIX-1 同款式）。
    let active_query: Option<String> = if tab.focus != crate::tab::Focus::Right {
        None
    } else {
        match mode {
            InputMode::Search { input, .. } => {
                let q = input.trim();
                (!q.is_empty()).then(|| q.to_owned())
            }
            _ => tab
                .search
                .as_ref()
                .map(|s| s.query.clone())
                .filter(|q| !q.is_empty()),
        }
    };
    // M47-8：右栏选择状态独立——不再读 Tab 级（左栏）visual/tags。
    let visual_range = tab
        .right
        .visual
        .map(|anchor| (anchor.min(tab.right.cursor), anchor.max(tab.right.cursor)));
    // LARGE-DIR-1：右栏同样只构建可见行；ListState 用相对索引（见下方）。
    let rvis_start = tab.right.scroll.min(tab.right.entries.len());
    let rvis_len =
        (list_area.height as usize).min(tab.right.entries.len().saturating_sub(rvis_start));
    let items: Vec<ListItem> = tab
        .right
        .entries
        .iter()
        .enumerate()
        .skip(rvis_start)
        .take(rvis_len)
        .map(|(idx, item)| {
            // M21-E1：属性列自适应（与左 pane 同口径）。
            let narrow = state.config.ui.narrow_threshold > 0
                && frame.area().width < state.config.ui.narrow_threshold;
            let narrow_detail = narrow && state.config.ui.narrow_list_mode == "detail";
            // M124：右栏与左栏共用日期格式/列宽推导，消除右栏日期被截断。
            let date_format = crate::app::render::list_date_format(list_area.width as usize);
            let show_attrs = !narrow && state.config.ui.attrs_column && date_format.is_some();
            // M25-5：git 状态列（与左 pane 同口径；右 pane 独立目录缓存）。
            let git_col = show_attrs && state.config.ui.git_column && list_area.width >= 42;
            let git_map = if git_col {
                match &tab.right.location {
                    Location::Physical(p) => state.git_cache.get(p).and_then(|o| o.as_ref()),
                    _ => None,
                }
            } else {
                None
            };
            let name_budget = match (show_attrs, date_format) {
                (true, Some(fmt)) => {
                    crate::app::render::list_name_budget(list_area.width as usize, git_col, fmt)
                }
                _ => (list_area.width as usize)
                    .saturating_sub(4 + crate::app::render::LIST_LEADING_BLANK.len()),
            };
            let display_name = clip_name(&item.name, name_budget);
            // M46-3：与左 pane M45-2a 同款守卫——当前行/可视选择行去除文件
            // 类型前景色，避免反显行上"文字部分单独着色"（整行背景一致）。
            let is_visual = visual_range.is_some_and(|(lo, hi)| idx >= lo && idx <= hi);
            let row_reversed = (!tab.right.on_parent_row && idx == tab.right.cursor) || is_visual;
            let ft = if row_reversed {
                Style::new()
            } else {
                filetype_style(item.filetype_class())
            };
            let mut spans = vec![
                Span::from(crate::app::render::LIST_LEADING_BLANK),
                Span::from(crate::app::render::icon_prefix(
                    item.icon.glyph,
                    item.is_dir,
                    state.config.ui.icons,
                )),
            ];
            match active_query
                .as_deref()
                .and_then(|query| crate::tab::match_range(&display_name, query))
            {
                // FIX-1 同款：匹配子串黄底黑字（M34-3：右 pane 同等高亮）。
                Some((start, end)) => {
                    if !display_name[..start].is_empty() {
                        spans.push(Span::styled(display_name[..start].to_owned(), ft));
                    }
                    spans.push(Span::styled(
                        display_name[start..end].to_owned(),
                        crate::app::render::query_match_style(
                            !tab.right.on_parent_row && idx == tab.right.cursor,
                        ),
                    ));
                    let after = &display_name[end..];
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
            if show_attrs {
                let name_width = crate::app::render::list_name_width(&display_name, item.is_dir);
                let pad = name_budget.saturating_sub(name_width);
                spans.push(Span::from(" ".repeat(pad)));
                // ARCHIVE-ALIGN：右栏同款——名称与状态列至少一个空格。
                if git_col {
                    spans.push(Span::from(" "));
                }
                // ARCHIVE-REFACTOR：右栏同款固定两字符状态列（左索引 / 右 git）。
                if git_col {
                    let index = match &tab.right.location {
                        Location::Physical(base) if !item.is_dir => {
                            crate::archive::badge_for(&base.join(&item.name), &item.name)
                        }
                        _ => None,
                    };
                    let git = git_map.and_then(|m| m.entries.get(&item.name).copied());
                    spans.extend(crate::app::render::status_cell_spans(index, git));
                }
                let size = if item.is_dir {
                    "<DIR>".to_owned()
                } else {
                    crate::tab::format_size(item.size)
                };
                // FIX-A3：状态列→属性列 1 空格（右栏同口径）。
                if git_col {
                    spans.push(Span::from(" "));
                }
                if let Some(fmt) = date_format {
                    let attr = crate::app::render::list_attr_text(&size, item.mtime, fmt);
                    spans.push(Span::styled(attr, Style::new().add_modifier(Modifier::DIM)));
                }
            }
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
                    Style::new().fg(ratatui::style::Color::DarkGray),
                ));
                ListItem::new(vec![Line::from(spans), detail])
            } else {
                ListItem::new(Line::from(spans))
            };
            // M89-3：右栏 v 选区与 t 标记同背景样式（与左栏一致）。
            if row_reversed || tab.right.tags.contains(&item.name) {
                li = li.style(crate::app::render::selected_row_style(focused));
            }
            li
        })
        .collect();
    // M41-4：偏移有状态（Pane.scroll，每帧 sync_viewport_scroll 落盘）；
    // 不再依赖 ListState 从 0 起的自动调整（会把光标钉在视口底行）。
    // LARGE-DIR-1：items 已按 scroll 截断，offset 归零、selected 为相对索引。
    let mut list_state = ListState::default().with_offset(0);
    if !tab.right.on_parent_row
        && tab.right.cursor >= rvis_start
        && tab.right.cursor < rvis_start.saturating_add(rvis_len)
    {
        list_state = list_state.with_selected(Some(tab.right.cursor - rvis_start));
    }
    frame.render_stateful_widget(
        ratatui::widgets::List::new(items),
        list_area,
        &mut list_state,
    );
}
