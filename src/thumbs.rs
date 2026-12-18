//! THUMB-GRID：缩略图网格模式（竞品差距项）。
//!
//! `:thumbs` 在预览窗格渲染当前目录全部图片的小图网格；`j/k/h/l` 移动
//! 焦点格，`Enter` 打开选中图进入普通预览，`Esc` 退出网格。
//! 解码/编码与单图预览**同源**——全部走 `ImageEngine`（协议探测 →
//! halfblocks 回退），不为缩略图另写渲染路径（AGENTS §5.5）。

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use ratatui::Frame;
use ratatui::layout::Rect;

/// 缩略图解码边长上限（小图解码快、网格多格共享同一引擎路径）。
pub const THUMB_MAX_SIDE: u32 = 512;

/// 缩略图解码缓存容量（按路径；满则整体清空，简单可预期）。
pub const THUMB_CACHE_CAP: usize = 64;

/// 网格几何常量（IMGUX-FIX2）：紧凑完整格 14 列 × 10 行（上方 9 行缩略图 +
/// 下方 1 行文件名），间距 1；所有完整可见格尺寸一致，不做尾部裁剪。
pub const GRID_CELL_W: u16 = 14;
pub const GRID_CELL_H: u16 = 10;
pub const GRID_NAME_H: u16 = 1;
pub const GRID_IMG_H: u16 = GRID_CELL_H - GRID_NAME_H;
pub const GRID_GAP: u16 = 1;
pub const GRID_STRIDE_W: u16 = GRID_CELL_W + GRID_GAP;
pub const GRID_STRIDE_H: u16 = GRID_CELL_H + GRID_GAP;

/// 网格状态：图片路径快照（进入网格时冻结）+ 焦点下标 + 列数
/// （首帧渲染时按预览区宽度写入；Cell 便于渲染(&)与按键读取共用）+
/// 垂直滚动起始行（焦点行超视口时更新，保持焦点可见）。
#[derive(Debug, Clone)]
pub struct ThumbGrid {
    pub paths: Vec<PathBuf>,
    pub focus: usize,
    pub cols: std::cell::Cell<u16>,
    pub scroll_row: std::cell::Cell<usize>,
    /// 首帧渲染后写入的当前可视行数（供主循环调度可见缩略图）。
    pub visible_rows: std::cell::Cell<usize>,
}

impl ThumbGrid {
    pub fn new(paths: Vec<PathBuf>, focus: usize) -> Self {
        Self {
            paths,
            focus,
            cols: std::cell::Cell::new(1),
            scroll_row: std::cell::Cell::new(0),
            visible_rows: std::cell::Cell::new(1),
        }
    }

    /// 当前视口（按最近一次渲染写入的 cols/visible_rows/scroll_row）内的图片路径。
    pub fn visible_paths(&self) -> Vec<PathBuf> {
        let cols = usize::from(self.cols.get().max(1));
        let rows = self.visible_rows.get().max(1);
        let scroll = self.scroll_row.get();
        let start = scroll.saturating_mul(cols);
        let end = scroll
            .saturating_add(rows)
            .saturating_mul(cols)
            .min(self.paths.len());
        if start >= end || start >= self.paths.len() {
            return Vec::new();
        }
        self.paths[start..end].to_vec()
    }
}

/// 网格布局维度（纯函数）：仅按能容纳的整格计算列/行（floor），
/// 不返回被 area 边界裁剪的残格；area 小于一格返回 (0, 0)。
fn grid_dims(area: Rect, cell_w: u16, cell_h: u16, gap: u16) -> (usize, usize) {
    if area.width < cell_w || area.height < cell_h || cell_w == 0 || cell_h == 0 {
        return (0, 0);
    }
    let gap = gap
        .min(cell_w.saturating_sub(2))
        .min(cell_h.saturating_sub(2));
    let stride_w = cell_w.saturating_add(gap);
    let stride_h = cell_h.saturating_add(gap);
    let cols = (usize::from(area.width) + usize::from(gap)) / usize::from(stride_w);
    let rows = (usize::from(area.height) + usize::from(gap)) / usize::from(stride_h);
    (cols, rows)
}

/// 网格几何（纯函数）：返回当前 area 内全部固定完整格矩形（cols × rows）。
/// 所有格严格等宽等高（cell_w × cell_h），剩余不足一格的空间留空不裁剪。
pub fn grid_cells(area: Rect, cell_w: u16, cell_h: u16, gap: u16) -> Vec<Rect> {
    if cell_w == 0 || cell_h == 0 {
        return Vec::new();
    }
    let gap = gap
        .min(cell_w.saturating_sub(2))
        .min(cell_h.saturating_sub(2));
    let (cols, rows) = grid_dims(area, cell_w, cell_h, gap);
    if cols == 0 || rows == 0 {
        return Vec::new();
    }
    let stride_w = cell_w.saturating_add(gap);
    let stride_h = cell_h.saturating_add(gap);
    let mut out = Vec::with_capacity(cols * rows);
    for r in 0..rows {
        for c in 0..cols {
            out.push(Rect::new(
                area.x + (c as u16) * stride_w,
                area.y + (r as u16) * stride_h,
                cell_w,
                cell_h,
            ));
        }
    }
    out
}

/// 网格滚动起始行（纯函数）：按当前滚动行做最小调整，使 `focus_row`
/// 落在 [scroll, scroll + visible_rows) 内，并钳制在 [0, max_scroll]。
pub fn grid_scroll_row(
    current_scroll: usize,
    focus_row: usize,
    total_rows: usize,
    visible_rows: usize,
) -> usize {
    if visible_rows == 0 || total_rows == 0 {
        return 0;
    }
    let max_scroll = total_rows.saturating_sub(visible_rows);
    let mut scroll = current_scroll.min(max_scroll);
    if focus_row < scroll {
        scroll = focus_row;
    } else if focus_row >= scroll.saturating_add(visible_rows) {
        scroll = focus_row + 1 - visible_rows;
    }
    scroll.min(max_scroll)
}

/// IMGUX-FIX3：网格移动方向。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridMove {
    Up,
    Down,
    Left,
    Right,
}

/// IMGUX-FIX3：网格循环聚焦（纯函数）。`h/l` 线性环绕（首项左移到末项、
/// 末项右移到首项）；`j/k` 按行环绕，末行不足列时落到该行最后一项。
pub fn grid_move_focus(focus: usize, total: usize, cols: usize, mv: GridMove) -> usize {
    if total == 0 {
        return 0;
    }
    let cols = cols.max(1);
    let focus = focus.min(total - 1);
    match mv {
        GridMove::Left => (focus + total - 1) % total,
        GridMove::Right => (focus + 1) % total,
        GridMove::Up | GridMove::Down => {
            let rows = total.div_ceil(cols);
            if rows <= 1 {
                return focus;
            }
            let row = focus / cols;
            let col = focus % cols;
            let target_row = match mv {
                GridMove::Down => {
                    if row + 1 < rows {
                        row + 1
                    } else {
                        0
                    }
                }
                GridMove::Up => {
                    if row > 0 {
                        row - 1
                    } else {
                        rows - 1
                    }
                }
                _ => row,
            };
            let row_start = target_row * cols;
            let row_end = ((target_row + 1) * cols).min(total);
            let target = row_start + col;
            if target < row_end {
                target
            } else {
                row_end - 1
            }
        }
    }
}

/// 从条目收集图片路径（保持列表顺序；目录/归档不算图片）。
pub fn image_files_in(entries: &[crate::tab::FileItem], root: &Path) -> Vec<PathBuf> {
    entries
        .iter()
        .filter(|e| {
            !e.is_dir
                && root.join(&e.name).is_file()
                && crate::image::is_image_file(&root.join(&e.name))
        })
        .map(|e| root.join(&e.name))
        .collect()
}

/// 缩略图解码缓存（AppState 持有；命中零解码）。
pub type ThumbCache = RefCell<HashMap<PathBuf, image::DynamicImage>>;

/// 渲染缩略图网格：无边框表格视图——每格上方缩略图区域、最下方 1 行文件名，
/// 固定紧凑完整格尺寸；焦点格文件名行反显/加粗；焦点行超出可视行时垂直滚动
/// 保持焦点可见。渲染线程只读缓存：缺失格显示盲文 spinner + 加载中…（由主循环
/// 后台调度解码并写回缓存）；解码失败格以可读提示显示，不 panic。
/// 网格缩略图允许等比放大填充格内（`render_dynamic_scaled`），普通预览仍保持
/// 小图不放大契约。
pub fn render_grid(
    frame: &mut Frame,
    cache: &ThumbCache,
    engine: &crate::image::ImageEngine,
    area: Rect,
    grid: &ThumbGrid,
    animate: bool,
) {
    let (cols, rows) = grid_dims(area, GRID_CELL_W, GRID_CELL_H, GRID_GAP);
    grid.cols.set(cols.max(1) as u16);
    grid.visible_rows.set(rows.max(1));
    let cells = grid_cells(area, GRID_CELL_W, GRID_CELL_H, GRID_GAP);
    if cells.is_empty() || cols == 0 || rows == 0 {
        frame.render_widget(
            ratatui::widgets::Paragraph::new("预览区太小，无法显示缩略图网格"),
            area,
        );
        return;
    }
    let total = grid.paths.len();
    let focus = grid.focus.min(total.saturating_sub(1));
    let total_rows = total.div_ceil(cols);
    let focus_row = if total == 0 { 0 } else { focus / cols };
    let scroll_row = grid_scroll_row(grid.scroll_row.get(), focus_row, total_rows, rows);
    grid.scroll_row.set(scroll_row);
    frame.render_widget(ratatui::widgets::Clear, area);
    let loading = grid_loading_label(animate);
    let mut focused_cell: Option<Rect> = None;
    for (slot, cell) in cells.iter().enumerate() {
        let row = slot / cols;
        let col = slot % cols;
        let item_idx = (scroll_row + row) * cols + col;
        let Some(path) = grid.paths.get(item_idx) else {
            break;
        };
        let focused = item_idx == focus;
        if focused {
            focused_cell = Some(*cell);
        }
        let img_rect = Rect::new(cell.x, cell.y, cell.width, GRID_IMG_H);
        let name_rect = Rect::new(cell.x, cell.y + GRID_IMG_H, cell.width, GRID_NAME_H);
        let cached = cache.borrow().get(path).cloned();
        match cached {
            Some(img) if img.width() > 0 && img.height() > 0 => {
                if engine.render_dynamic_scaled(frame, img_rect, img).is_err() {
                    frame.render_widget(
                        ratatui::widgets::Paragraph::new("编码失败").centered(),
                        img_rect,
                    );
                }
            }
            Some(_) => {
                frame.render_widget(
                    ratatui::widgets::Paragraph::new("解码失败").centered(),
                    img_rect,
                );
            }
            None => {
                let y = img_rect.y + img_rect.height / 2;
                let loading_rect = Rect::new(img_rect.x, y, img_rect.width, 1);
                frame.render_widget(
                    ratatui::widgets::Paragraph::new(loading.clone()).centered(),
                    loading_rect,
                );
            }
        }
        render_cell_name(frame, name_rect, path, focused);
    }
    if let Some(cell) = focused_cell {
        render_focus_shadow(frame, area, cell);
    }
}

/// IMGUX-FIX3：焦点格外侧阴影——仅用现有 gap 单元格绘制文本半块，
/// 不重编码缩略图、不发额外图像协议；裁剪在预览区内。
fn render_focus_shadow(frame: &mut Frame, area: Rect, cell: Rect) {
    let style = ratatui::style::Style::new().fg(ratatui::style::Color::DarkGray);
    let right_x = cell.x.saturating_add(cell.width);
    if right_x < area.right() && cell.y < area.bottom() {
        let height = cell.height.min(area.bottom().saturating_sub(cell.y));
        let lines: Vec<ratatui::text::Line> = (0..height)
            .map(|_| ratatui::text::Line::from(ratatui::text::Span::styled("▌", style)))
            .collect();
        frame.render_widget(
            ratatui::widgets::Paragraph::new(lines),
            Rect::new(right_x, cell.y, 1, height),
        );
    }
    let bottom_y = cell.y.saturating_add(cell.height);
    if bottom_y < area.bottom() {
        let start_x = cell.x.saturating_add(1).max(area.x);
        let end_x = cell
            .x
            .saturating_add(cell.width)
            .saturating_add(1)
            .min(area.right());
        if end_x > start_x {
            let width = end_x - start_x;
            let line = ratatui::text::Line::from(ratatui::text::Span::styled(
                "▀".repeat(width as usize),
                style,
            ));
            frame.render_widget(
                ratatui::widgets::Paragraph::new(line),
                Rect::new(start_x, bottom_y, width, 1),
            );
        }
    }
}

fn grid_loading_label(animate: bool) -> String {
    let anim_on = animate && std::env::var_os("NO_COLOR").is_none();
    let head = if anim_on {
        crate::app::braille_spinner(crate::app::anim_elapsed_ms())
    } else {
        "[⋯]"
    };
    format!("{head} 加载中…")
}

fn render_cell_name(frame: &mut Frame, rect: Rect, path: &Path, focused: bool) {
    let label = cell_label(path, rect.width);
    let style = if focused {
        ratatui::style::Style::new()
            .add_modifier(ratatui::style::Modifier::BOLD | ratatui::style::Modifier::REVERSED)
    } else {
        ratatui::style::Style::new()
    };
    let line = ratatui::text::Line::from(ratatui::text::Span::styled(label, style)).centered();
    frame.render_widget(
        ratatui::widgets::Paragraph::new(line).style(ratatui::style::Style::new()),
        rect,
    );
}

/// 格文件名：按显示宽度截断到格宽（中文按 2 计，末尾省略号）。
fn cell_label(path: &Path, width: u16) -> String {
    use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let budget = usize::from(width.max(1));
    if UnicodeWidthStr::width(name.as_str()) <= budget {
        return name;
    }
    if budget <= 1 {
        return "…".to_owned();
    }
    let mut out = String::new();
    let mut used = 0usize;
    for ch in name.chars() {
        let cw = UnicodeWidthChar::width(ch).unwrap_or(0);
        if used + cw >= budget {
            break;
        }
        out.push(ch);
        used += cw;
    }
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    fn opaque_png(w: u32, h: u32) -> Vec<u8> {
        let rgba = image::RgbaImage::from_pixel(w, h, image::Rgba([255, 0, 0, 255]));
        let img = image::DynamicImage::ImageRgba8(rgba);
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn grid_cells_uniform_full_cells_no_tail_clip() {
        // 42 宽 → 2 列（14+1+14 ≤ 42）；22 高 → 2 行（10+1+10 ≤ 22）。
        let area = Rect::new(0, 0, 42, 22);
        let cells = grid_cells(area, GRID_CELL_W, GRID_CELL_H, GRID_GAP);
        assert_eq!(cells.len(), 4);
        assert_eq!(cells[0], Rect::new(0, 0, 14, 10));
        assert_eq!(cells[1], Rect::new(15, 0, 14, 10));
        assert_eq!(cells[2], Rect::new(0, 11, 14, 10));
        assert_eq!(cells[3], Rect::new(15, 11, 14, 10));
        assert!(cells.iter().all(|r| r.width == 14 && r.height == 10));
        // 25 宽只容纳 1 整列；不产生 11 宽尾部残格（旧实现裁剪 bug 回归）。
        let narrow = grid_cells(Rect::new(0, 0, 25, 22), GRID_CELL_W, GRID_CELL_H, GRID_GAP);
        assert_eq!(narrow.len(), 2);
        assert!(narrow.iter().all(|r| r.width == 14 && r.height == 10));
        // 高度 12 只容纳 1 整行（不产生高 1 的残行格）。
        let short = grid_cells(Rect::new(0, 0, 42, 12), GRID_CELL_W, GRID_CELL_H, GRID_GAP);
        assert_eq!(short.len(), 2);
        assert!(short.iter().all(|r| r.height == 10));
    }

    #[test]
    fn grid_cells_empty_area_or_too_small() {
        assert!(grid_cells(Rect::new(0, 0, 0, 10), 20, 10, 1).is_empty());
        assert!(grid_cells(Rect::new(0, 0, 40, 0), 20, 10, 1).is_empty());
        assert!(grid_cells(Rect::new(0, 0, 19, 10), 20, 10, 1).is_empty());
        assert!(grid_cells(Rect::new(0, 0, 20, 9), 20, 10, 1).is_empty());
    }

    #[test]
    fn grid_scroll_row_keeps_focus_visible() {
        // 5 行、视口 2 行：最小滚动使焦点行落在可视区。
        assert_eq!(grid_scroll_row(0, 0, 5, 2), 0);
        assert_eq!(grid_scroll_row(0, 2, 5, 2), 1);
        assert_eq!(grid_scroll_row(1, 2, 5, 2), 1);
        assert_eq!(grid_scroll_row(3, 1, 5, 2), 1);
        assert_eq!(grid_scroll_row(4, 4, 5, 2), 3);
        assert_eq!(grid_scroll_row(0, 0, 4, 4), 0);
        assert_eq!(grid_scroll_row(9, 0, 0, 2), 0);
    }

    #[test]
    fn cell_label_truncates_to_cell_width() {
        assert_eq!(cell_label(Path::new("short.png"), 20), "short.png");
        assert_eq!(
            cell_label(Path::new("012345678901234567890.png"), 10)
                .chars()
                .count(),
            10
        );
        assert!(cell_label(Path::new("abcdefghij.png"), 10).ends_with('…'));
        // 中文按显示宽度 2 计：5 列宽只能放 2 个汉字 + 省略号。
        assert_eq!(cell_label(Path::new("图片名称.png"), 5), "图片…");
    }

    #[test]
    fn image_files_in_filters_images_only() {
        let tmp = tempfile::TempDir::new().unwrap();
        std::fs::write(tmp.path().join("a.png"), opaque_png(4, 4)).unwrap();
        std::fs::write(tmp.path().join("b.txt"), b"hello").unwrap();
        std::fs::create_dir(tmp.path().join("c_dir")).unwrap();
        let mk = |name: &str, is_dir: bool| crate::tab::FileItem {
            icon: crate::icons::IconInfo {
                glyph: ' ',
                color: "",
            },
            name: name.to_owned(),
            is_dir,
            is_link: false,
            is_exec: false,
            size: 0,
            perm: String::new(),
            mtime: 0,
        };
        let entries = vec![mk("b.txt", false), mk("a.png", false), mk("c_dir", true)];
        let paths = image_files_in(&entries, tmp.path());
        assert_eq!(paths, vec![tmp.path().join("a.png")]);
    }

    #[test]
    fn grid_move_focus_wraps_rows_and_columns() {
        // 5 项 3 列：row0=[0,1,2], row1=[3,4]。
        assert_eq!(grid_move_focus(0, 5, 3, GridMove::Left), 4);
        assert_eq!(grid_move_focus(4, 5, 3, GridMove::Right), 0);
        assert_eq!(grid_move_focus(0, 5, 3, GridMove::Down), 3);
        assert_eq!(
            grid_move_focus(3, 5, 3, GridMove::Down),
            0,
            "底行向下回首行"
        );
        assert_eq!(
            grid_move_focus(2, 5, 3, GridMove::Down),
            4,
            "末行不足列落到末项"
        );
        assert_eq!(grid_move_focus(4, 5, 3, GridMove::Up), 1);
        assert_eq!(grid_move_focus(1, 5, 3, GridMove::Up), 4, "首行向上回底行");
        assert_eq!(grid_move_focus(3, 5, 3, GridMove::Left), 2);
        assert_eq!(grid_move_focus(2, 5, 3, GridMove::Right), 3);
        assert_eq!(grid_move_focus(1, 3, 5, GridMove::Down), 1, "单行不移动");
        assert_eq!(grid_move_focus(9, 0, 3, GridMove::Right), 0);
    }

    /// 网格渲染：无单元格边框；文件名在单元格最下方一行；焦点行反显。
    #[test]
    fn render_grid_borderless_filename_below() {
        let tmp = tempfile::TempDir::new().unwrap();
        for i in 0..2 {
            std::fs::write(tmp.path().join(format!("im{i}.png")), opaque_png(40, 20)).unwrap();
        }
        let paths: Vec<PathBuf> = (0..2)
            .map(|i| tmp.path().join(format!("im{i}.png")))
            .collect();
        let grid = ThumbGrid::new(paths.clone(), 0);
        let engine = crate::image::ImageEngine::halfblocks();
        let cache: ThumbCache = RefCell::new(HashMap::new());
        for path in &paths {
            let img = crate::image::decode_for_preview(path, THUMB_MAX_SIDE).unwrap();
            cache.borrow_mut().insert(path.clone(), img);
        }
        let backend = TestBackend::new(42, 22);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|f| {
                render_grid(f, &cache, &engine, f.area(), &grid, false);
            })
            .unwrap();
        let buf = terminal.backend().buffer();
        let area = buf.area();
        let cells = grid_cells(*area, GRID_CELL_W, GRID_CELL_H, GRID_GAP);
        assert_eq!(cells.len(), 4, "2 列 x 2 行");
        // 无边框：网格顶部不应出现旧 Block 边框字符。
        let row0: String = (0..20)
            .map(|x| buf[(x, 0)].symbol().to_owned())
            .collect::<Vec<_>>()
            .join("");
        assert!(
            !row0.contains('┌') && !row0.contains('─'),
            "不应画框: {row0:?}"
        );
        // 文件名在格内最后一行（y+9），且首格焦点反显。
        let name0: String = (0..14)
            .map(|x| buf[(x, cells[0].y + GRID_IMG_H)].symbol().to_owned())
            .collect::<Vec<_>>()
            .join("");
        assert!(name0.contains("im0.png"), "文件名应在缩略图下方: {name0:?}");
        let name_row = cells[0].y + GRID_IMG_H;
        let has_reversed = (0..14).any(|x| {
            buf[(x, name_row)]
                .modifier
                .contains(ratatui::style::Modifier::REVERSED)
        });
        assert!(has_reversed, "焦点格文件名应反显");
        // IMGUX-FIX3：焦点格外侧阴影（右侧 gap 列 `▌`、底部 gap 行 `▀`，DarkGray）。
        let shadow_x = cells[0].x + cells[0].width;
        let shadow_y = cells[0].y;
        let right_shadow = &buf[(shadow_x, shadow_y)];
        assert_eq!(right_shadow.symbol(), "▌", "右侧 gap 应有阴影");
        assert_eq!(right_shadow.fg, ratatui::style::Color::DarkGray);
        let bottom_shadow = &buf[(cells[0].x + 1, cells[0].y + cells[0].height)];
        assert_eq!(bottom_shadow.symbol(), "▀", "底部 gap 应有阴影");
        assert_eq!(bottom_shadow.fg, ratatui::style::Color::DarkGray);
        // 缩略图区域（上方 9 行）有非空内容。
        let has_img = (0..GRID_IMG_H).any(|dy| {
            (0..GRID_CELL_W).any(|dx| {
                let c = &buf[(cells[0].x + dx, cells[0].y + dy)];
                c.symbol() != " " || c.bg != ratatui::style::Color::Reset
            })
        });
        assert!(has_img, "缩略图区域应有内容");
    }

    #[test]
    fn render_grid_shows_loading_spinner_until_cache_hit() {
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("im0.png");
        std::fs::write(&path, opaque_png(40, 20)).unwrap();
        let grid = ThumbGrid::new(vec![path.clone()], 0);
        let engine = crate::image::ImageEngine::halfblocks();
        let cache: ThumbCache = RefCell::new(HashMap::new());
        let backend = TestBackend::new(30, 22);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|f| {
                render_grid(f, &cache, &engine, f.area(), &grid, false);
            })
            .unwrap();
        let buf = terminal.backend().buffer();
        let text: String = (0..buf.area.height)
            .flat_map(|y| (0..buf.area.width).map(move |x| (x, y)))
            .map(|(x, y)| buf[(x, y)].symbol().to_owned())
            .collect::<String>()
            .replace(' ', "");
        assert!(
            text.contains("加载中"),
            "缺失缩略图应显示加载中过渡: {text}"
        );
        assert_eq!(grid.visible_rows.get(), 2);
        // 写入缓存后重绘为图片，不再显示加载中。
        cache.borrow_mut().insert(
            path.clone(),
            crate::image::decode_for_preview(&path, THUMB_MAX_SIDE).unwrap(),
        );
        terminal
            .draw(|f| {
                render_grid(f, &cache, &engine, f.area(), &grid, false);
            })
            .unwrap();
        let buf = terminal.backend().buffer();
        let text: String = (0..buf.area.height)
            .flat_map(|y| (0..buf.area.width).map(move |x| (x, y)))
            .map(|(x, y)| buf[(x, y)].symbol().to_owned())
            .collect::<String>()
            .replace(' ', "");
        assert!(!text.contains("加载中"), "缓存命中后不应再显示加载占位");
        assert!(text.contains("im0.png"));
    }

    /// 网格向下滚动：焦点移动到屏外行时渲染最后一项并隐藏首项。
    #[test]
    fn render_grid_scrolls_to_focus_row() {
        let tmp = tempfile::TempDir::new().unwrap();
        let names: Vec<String> = (0..8).map(|i| format!("img{i}.png")).collect();
        for name in &names {
            std::fs::write(tmp.path().join(name), opaque_png(40, 20)).unwrap();
        }
        // 3 列 x 2 行视口（44 宽 22 高）：8 项共 3 行；焦点 7 属第 3 行
        // （0-based row 2），滚动后显示第 2、3 行，首项不可见、末项可见。
        let grid = ThumbGrid::new(names.iter().map(|n| tmp.path().join(n)).collect(), 7);
        let engine = crate::image::ImageEngine::halfblocks();
        let cache: ThumbCache = RefCell::new(HashMap::new());
        let backend = TestBackend::new(44, 22);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|f| {
                render_grid(f, &cache, &engine, f.area(), &grid, false);
            })
            .unwrap();
        assert_eq!(grid.cols.get(), 3);
        assert_eq!(grid.scroll_row.get(), 1, "焦点 row2 应滚动 1 行");
        let buf = terminal.backend().buffer();
        let text: String = (0..buf.area.height)
            .flat_map(|y| (0..buf.area.width).map(move |x| (x, y)))
            .map(|(x, y)| buf[(x, y)].symbol().to_owned())
            .collect::<String>();
        let compact = text.replace(' ', "");
        assert!(compact.contains("img7.png"), "末项应可见: {compact}");
        assert!(compact.contains("img3.png"), "首可见行起点 img3（row1）");
        assert!(!compact.contains("img0.png"), "首行滚出不应渲染: {compact}");
    }
}
