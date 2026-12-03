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
pub const THUMB_MAX_SIDE: u32 = 192;

/// 缩略图解码缓存容量（按路径；满则整体清空，简单可预期）。
pub const THUMB_CACHE_CAP: usize = 64;

/// 网格几何常量：格 20x10、间距 1（stride 21 列 / 11 行）。
pub const GRID_CELL_W: u16 = 20;
pub const GRID_CELL_H: u16 = 10;
pub const GRID_GAP: u16 = 1;
pub const GRID_STRIDE_W: u16 = GRID_CELL_W + GRID_GAP;

/// 网格状态：图片路径快照（进入网格时冻结）+ 焦点下标 + 列数
/// （首帧渲染时按预览区宽度写入；Cell 便于渲染(&)与按键读取共用）。
#[derive(Debug, Clone)]
pub struct ThumbGrid {
    pub paths: Vec<PathBuf>,
    pub focus: usize,
    pub cols: std::cell::Cell<u16>,
}

/// 网格几何（纯函数）：按给定格宽高铺满 area，返回各格矩形。
/// 列数由 area 宽度推导（至少 1 列），行数由图片数决定；只返回
/// 落在 area 内的格子（area 行数有限，多余图片不占几何）。
pub fn grid_cells(area: Rect, cell_w: u16, cell_h: u16, gap: u16) -> Vec<Rect> {
    if area.width == 0 || area.height == 0 {
        return Vec::new();
    }
    let cell_w = cell_w.max(2);
    let cell_h = cell_h.max(2);
    let gap = gap
        .min(cell_w.saturating_sub(2))
        .min(cell_h.saturating_sub(2));
    let stride_w = cell_w.saturating_add(gap);
    let stride_h = cell_h.saturating_add(gap);
    let cols = area.width.div_ceil(stride_w).max(1);
    let rows = area.height.div_ceil(stride_h).max(1);
    let mut out = Vec::with_capacity(cols as usize * rows as usize);
    for r in 0..rows {
        for c in 0..cols {
            let x = area.x + c * stride_w;
            let y = area.y + r * stride_h;
            let w = cell_w.min(area.right() - x);
            let h = cell_h.min(area.bottom() - y);
            if w == 0 || h == 0 {
                continue;
            }
            out.push(Rect::new(x, y, w, h));
        }
    }
    out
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

/// 渲染缩略图网格：焦点格加边框 + 文件名标题；解码失败的格子留空，
/// 不 panic。缩略图解码走 `decode_for_preview`（小 max side），编码与
/// 单图预览共用 `ImageEngine::render_dynamic`。
pub fn render_grid(
    frame: &mut Frame,
    cache: &ThumbCache,
    engine: &crate::image::ImageEngine,
    area: Rect,
    grid: &ThumbGrid,
) {
    let cols = area.width.div_ceil(GRID_STRIDE_W).max(1);
    grid.cols.set(cols);
    let cells = grid_cells(area, GRID_CELL_W, GRID_CELL_H, GRID_GAP);
    if cells.is_empty() {
        frame.render_widget(
            ratatui::widgets::Paragraph::new("预览区太小，无法显示缩略图网格"),
            area,
        );
        return;
    }
    let focus_cell = grid.focus.min(cells.len().saturating_sub(1));
    for (i, cell) in cells.iter().enumerate() {
        let Some(path) = grid.paths.get(i) else {
            break;
        };
        let focused = i == focus_cell;
        let block = ratatui::widgets::Block::bordered()
            .border_style(if focused {
                ratatui::style::Style::new().add_modifier(
                    ratatui::style::Modifier::BOLD | ratatui::style::Modifier::REVERSED,
                )
            } else {
                ratatui::style::Style::new()
            })
            .title(cell_title(path));
        let inner = block.inner(*cell);
        frame.render_widget(block, *cell);
        let img = {
            let mut borrow = cache.borrow_mut();
            match borrow.get(path) {
                Some(hit) => hit.clone(),
                None => match crate::image::decode_for_preview(path, THUMB_MAX_SIDE) {
                    Ok(img) => {
                        if borrow.len() >= THUMB_CACHE_CAP {
                            borrow.clear();
                        }
                        borrow.insert(path.clone(), img.clone());
                        img
                    }
                    Err(_) => image::DynamicImage::new_rgba8(0, 0),
                },
            }
        };
        if img.width() == 0 || img.height() == 0 {
            frame.render_widget(ratatui::widgets::Paragraph::new("解码失败"), inner);
            continue;
        }
        if engine.render_dynamic(frame, inner, img).is_err() {
            frame.render_widget(ratatui::widgets::Paragraph::new("编码失败"), inner);
        }
    }
}

/// 格标题：文件名（过长截断到 16 字符）。
fn cell_title(path: &Path) -> ratatui::text::Span<'static> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let short = if name.chars().count() > 16 {
        name.chars().take(15).collect::<String>() + "…"
    } else {
        name
    };
    ratatui::text::Span::from(short)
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
    fn grid_cells_fills_area_with_stride() {
        let area = Rect::new(0, 0, 42, 22);
        let cells = grid_cells(area, 20, 10, 1);
        // 42 宽 → 2 列（20+1+20 ≤ 42）；22 高 → 2 行（10+1+10 ≤ 22）。
        assert_eq!(cells.len(), 4);
        assert_eq!(cells[0], Rect::new(0, 0, 20, 10));
        assert_eq!(cells[1], Rect::new(21, 0, 20, 10));
        assert_eq!(cells[2], Rect::new(0, 11, 20, 10));
        assert_eq!(cells[3], Rect::new(21, 11, 20, 10));
        // 全部落在 area 内。
        assert!(
            cells
                .iter()
                .all(|r| r.right() <= area.right() && r.bottom() <= area.bottom())
        );
    }

    #[test]
    fn grid_cells_clamps_to_area_tail() {
        // 尾列/尾行被 area 边界钳制（宽 25 → 第二列只剩 4 列）。
        let cells = grid_cells(Rect::new(0, 0, 25, 12), 20, 10, 1);
        assert_eq!(cells[1].width, 4);
        assert_eq!(cells[1].height, 10);
    }

    #[test]
    fn grid_cells_empty_area() {
        assert!(grid_cells(Rect::new(0, 0, 0, 10), 20, 10, 1).is_empty());
        assert!(grid_cells(Rect::new(0, 0, 40, 0), 20, 10, 1).is_empty());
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

    /// 网格渲染：4 张小图在 halfblocks 下应产出多区域内容（非空白）。
    #[test]
    fn render_grid_draws_multiple_cells() {
        let tmp = tempfile::TempDir::new().unwrap();
        for i in 0..4 {
            std::fs::write(tmp.path().join(format!("im{i}.png")), opaque_png(40, 20)).unwrap();
        }
        let grid = ThumbGrid {
            paths: (0..4)
                .map(|i| tmp.path().join(format!("im{i}.png")))
                .collect(),
            focus: 0,
            cols: std::cell::Cell::new(1),
        };
        let engine = crate::image::ImageEngine::halfblocks();
        let cache: ThumbCache = RefCell::new(HashMap::new());
        let backend = TestBackend::new(84, 44);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|f| {
                render_grid(f, &cache, &engine, f.area(), &grid);
            })
            .unwrap();
        let buf = terminal.backend().buffer();
        // 按实际格矩形统计有内容的格子数（焦点格边框 + 缩略图内容）。
        let area = buf.area();
        let cells = crate::thumbs::grid_cells(*area, 20, 10, 1);
        let mut filled = 0;
        for cell in cells.iter().take(grid.paths.len()) {
            let has = (0..cell.height)
                .flat_map(|dy| (0..cell.width).map(move |dx| (cell.x + dx, cell.y + dy)))
                .any(|(x, y)| {
                    let idx = (y as usize) * (area.width as usize) + (x as usize);
                    let c = &buf.content[idx];
                    c.symbol() != " " || c.bg != ratatui::style::Color::Reset
                });
            if has {
                filled += 1;
            }
        }
        assert!(filled >= 3, "至少 3 格有缩略图内容: {filled}");
    }
}
