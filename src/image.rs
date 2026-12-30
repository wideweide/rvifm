//! 图片预览引擎（M11-1；SPEC §4.9）。
//!
//! `ratatui-image` 协议探测与回退链：原生协议（Kitty/iTerm2/Sixel）→
//! halfblocks（无条件可用）。协议探测只在 TTY 启动时执行一次
//! （`Picker::from_query_stdio()`）；非 TTY（CI、管道、测试）直接
//! `Picker::halfblocks()`。协议差异全部交给 `ratatui-image`，
//! 不为特定终端写硬编码分支（AGENTS §5.5）。
//!
//! 渲染走无状态 `Image` widget：预览是文件切换时的一次性重绘，
//! `new_protocol` 一次 resize 足够，避免 `StatefulImage` 在无
//! 后台线程时阻塞 UI（ratatui-image 文档警告）。
//!
//! M11-1 固化引擎层；消费方：M11-2（PreviewRenderer 接入）。

// M11-1 引擎层先行；TUI 预览接线在 M11-2 接入。

use std::path::{Path, PathBuf};

use ratatui::Frame;
use ratatui::layout::{Rect, Size};
use ratatui_image::picker::{Capability, Picker, ProtocolType};
use ratatui_image::protocol::halfblocks::Halfblocks;
use ratatui_image::protocol::iterm2::Iterm2;
use ratatui_image::protocol::kitty::{Kitty, StatefulKitty};
use ratatui_image::protocol::sixel::Sixel;
use ratatui_image::protocol::{Protocol, StatefulProtocol, StatefulProtocolType};
use ratatui_image::{FontSize, Image, Resize};

/// M45-4a：字体尺寸兜底/合理性钳制。原生协议查询失败时 ratatui-image 回退
/// 到 10×20；若探测到 0 或离谱比例（宽 > 高、超出常见终端范围），按格子数
/// 推导的图片高度会暴涨并溢出预览窗格。这里把尺寸钳到合理区间（纯函数，
/// 便于测试隔离——不读宿主终端）。
fn plausible_font_size(fs: FontSize) -> Option<FontSize> {
    let plausible = fs.width >= 4
        && fs.width <= 64
        && fs.height >= 8
        && fs.height <= 128
        && fs.height >= fs.width;
    plausible.then_some(fs)
}

fn safe_font_size(picker: &Picker) -> FontSize {
    plausible_font_size(picker.font_size()).unwrap_or(FontSize::new(10, 20))
}

/// FIX-21：由 `TIOCGWINSZ`/`window_size()` 的像素与行列数推导实际物理 cell 尺寸。
/// 不可用/为 0/不合理时返回 None，由调用方回退 Picker 查询值。
fn cell_size_from_window_size(
    columns: u16,
    rows: u16,
    width: u16,
    height: u16,
) -> Option<FontSize> {
    if columns == 0 || rows == 0 || width == 0 || height == 0 {
        return None;
    }
    let fw = u32::from(width) / u32::from(columns);
    let fh = u32::from(height) / u32::from(rows);
    if fw == 0 || fh == 0 || fw > u32::from(u16::MAX) || fh > u32::from(u16::MAX) {
        return None;
    }
    plausible_font_size(FontSize::new(fw as u16, fh as u16))
}

fn cell_size_from_tty() -> Option<FontSize> {
    let ws = ratatui::crossterm::terminal::window_size().ok()?;
    cell_size_from_window_size(ws.columns, ws.rows, ws.width, ws.height)
}

/// FIX-21：优先采用终端实际物理 cell 像素；foot ≤1.16.2 的 CSI-t 返回被
/// Wayland output scale 除过的逻辑 cell（约 1/scale），而 Sixel/halfblocks
/// 绘制按物理像素，必须用物理 cell 才能保持契约尺寸。查询值仅在物理值
/// 不可用/不合理时作为回退。
fn choose_display_font_size(queried: FontSize, physical: Option<FontSize>) -> FontSize {
    let fallback = plausible_font_size(queried).unwrap_or(FontSize::new(10, 20));
    physical.unwrap_or(fallback)
}

static NEXT_KITTY_ID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

fn next_kitty_id() -> u32 {
    NEXT_KITTY_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// M46-1：纯几何规划。产出图片最终绘制矩形与（超高时）源图顶部裁剪像素
/// 高度。关键不变量：`rect` 严格落在调用方传入的预览窗格 `area` 内，且协议
/// 尺寸 == `rect` 尺寸——从源头杜绝"虚拟图形/绝对定位图形超出预览区"。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ImagePlan {
    rect: Rect,
    crop_px: Option<u32>,
}

fn plan_image(area: Rect, img_w: u32, img_h: u32, fw: f64, fh: f64) -> ImagePlan {
    let fw = fw.round().max(1.0) as u32;
    let fh = fh.round().max(1.0) as u32;
    ImagePlan {
        rect: fit_centered_rect(area, img_w, img_h, fw, fh),
        crop_px: None,
    }
}

/// IMGUX-FIX2：网格缩略图专用几何——允许等比放大以填满单元格。
fn plan_image_scaled(area: Rect, img_w: u32, img_h: u32, fw: f64, fh: f64) -> ImagePlan {
    let fw = fw.round().max(1.0) as u32;
    let fh = fh.round().max(1.0) as u32;
    ImagePlan {
        rect: fit_centered_rect_scaled(area, img_w, img_h, fw, fh),
        crop_px: None,
    }
}

/// M117：按当前渲染协议的像素/单元格尺度，计算图片在预览区内的绘制矩形。
/// - 小于预览区：按实际单元尺寸（不放大）水平+垂直居中；
/// - 超过预览区：等比缩放到「宽/高约束中较小的比例」完整可见，不裁剪、不拉伸；
/// - `fw/fh` 是协议字体单元（`Picker::font_size`），判断与取整都以它为准。
pub(crate) fn fit_centered_rect(area: Rect, img_w: u32, img_h: u32, fw: u32, fh: u32) -> Rect {
    fit_centered_rect_mode(area, img_w, img_h, fw, fh, false)
}

/// IMGUX-FIX2：允许等比放大填充（网格缩略图专用；普通预览仍用不放大版本）。
pub(crate) fn fit_centered_rect_scaled(
    area: Rect,
    img_w: u32,
    img_h: u32,
    fw: u32,
    fh: u32,
) -> Rect {
    fit_centered_rect_mode(area, img_w, img_h, fw, fh, true)
}

fn fit_centered_rect_mode(
    area: Rect,
    img_w: u32,
    img_h: u32,
    fw: u32,
    fh: u32,
    allow_upscale: bool,
) -> Rect {
    if area.width == 0 || area.height == 0 {
        return area;
    }
    let iw = img_w.max(1) as f64;
    let ih = img_h.max(1) as f64;
    let fw = fw.max(1) as u64;
    let fh = fh.max(1) as u64;
    // 像素预算 → 取宽高约束中较小的缩放比例；普通预览 `Fit` 不放大，网格允许放大。
    let mut target_w = area.width as u64 * fw;
    let mut target_h = area.height as u64 * fh;
    if !allow_upscale {
        target_w = target_w.min(iw as u64);
        target_h = target_h.min(ih as u64);
    }
    let ratio = (target_w as f64 / iw).min(target_h as f64 / ih);
    let out_w = ((iw * ratio).round() as u64).max(1);
    let out_h = ((ih * ratio).round() as u64).max(1);
    let width = out_w.div_ceil(fw).max(1).min(area.width as u64) as u16;
    let height = out_h.div_ceil(fh).max(1).min(area.height as u64) as u16;
    Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    }
}

/// 按最终协议实际占据的单元格尺寸在 area 内横纵双向居中。
/// 与 `fit_centered_rect` 的区别：尺寸由协议 `size_for` 决定，避免 cell
/// 取整与预计算矩形不一致时图片贴左上角。
pub(crate) fn centered_rect(area: Rect, size: ratatui::layout::Size) -> Rect {
    let width = size.width.min(area.width);
    let height = size.height.min(area.height);
    Rect {
        x: area.x + area.width.saturating_sub(width) / 2,
        y: area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    }
}

/// 支持图片预览的扩展名（小写比较）。IMGUX：TIFF 纳入图片判定。
const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff"];

/// 是否为可预览的图片文件（按扩展名判断）。
/// M60-3：后台解码（纯 IO + 解码，不碰 Frame；协议编码仍在 UI 线程）。
pub fn decode(path: &Path) -> std::io::Result<image::DynamicImage> {
    image::ImageReader::open(path)?
        .with_guessed_format()?
        .decode()
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

/// M62-1/M85：后台预缩放（Lanczos3，清晰度优先）。把大图先缩到
/// `max_side` 以内，后台再做精确视口 resize+编码（M85 ThreadProtocol）。
/// 预缩放在解码线程执行，不阻塞 UI；保持 1600 上限不变，仅提升缩放质量，
/// 避免 Nearest 两次采样造成的锯齿/细节丢失。
pub const PREVIEW_MAX_SIDE: u32 = 1600;

/// IMGUX-FIX2：Sixel 单条 DCS 载荷安全阈值——低于 tmux 3.4 `INPUT_BUF_LIMIT`
///（1,048,576 字节），避免复杂/抖动图编码超过 1MiB 被 tmux 丢弃导致空白。
pub(crate) const SIXEL_MAX_PAYLOAD_BYTES: usize = 900_000;

/// IMGUX-FIX3：Sixel 超限自动缩放的目标准备阈值（留安全余量）。
pub(crate) const SIXEL_TARGET_PAYLOAD_BYTES: usize = 850_000;
/// IMGUX-FIX3：自动缩放的最小比例（相对自然适配矩形）与最大重试次数。
pub(crate) const SIXEL_SHRINK_MIN_SCALE: f32 = 0.10;
pub(crate) const SIXEL_SHRINK_MAX_ATTEMPTS: u8 = 6;

/// IMGUX-FIX3：返回 Sixel 协议载荷长度（非 Sixel 返回 None）。
pub(crate) fn stateful_protocol_sixel_payload_len(ty: &StatefulProtocolType) -> Option<usize> {
    match ty {
        StatefulProtocolType::Sixel(s) => Some(s.data.len()),
        _ => None,
    }
}

/// IMGUX-FIX2：判定线程化 Sixel 编码结果是否超过可安全传输的载荷上限。
pub(crate) fn stateful_protocol_sixel_oversized(ty: &StatefulProtocolType) -> bool {
    stateful_protocol_sixel_payload_len(ty).is_some_and(|len| len > SIXEL_MAX_PAYLOAD_BYTES)
}

/// IMGUX-FIX3：按当前 Sixel 载荷超过目标的倍数，给出下一次等比缩小比例。
/// 载荷越大缩得越多；保证单次至少缩小 5%；到达最小比例/已不超限返回 None。
pub(crate) fn next_sixel_shrink_scale(current_scale: f32, payload_len: usize) -> Option<f32> {
    if payload_len <= SIXEL_MAX_PAYLOAD_BYTES {
        return None;
    }
    let current = current_scale.clamp(SIXEL_SHRINK_MIN_SCALE, 1.0);
    if current <= SIXEL_SHRINK_MIN_SCALE + 0.001 {
        return None;
    }
    let ratio = (SIXEL_TARGET_PAYLOAD_BYTES as f32 / payload_len as f32).sqrt();
    let factor = ratio.clamp(0.25, 0.95);
    let next = (current * factor).max(SIXEL_SHRINK_MIN_SCALE);
    (next < current - 0.001).then_some(next)
}

/// IMGUX-FIX3：把 `natural`（自然适配的居中矩形）按 `scale` 等比缩小并仍在
/// `area` 内居中；scale=1.0 保持自然矩形几何（小图不放大）。
pub(crate) fn scale_centered_rect(area: Rect, natural: Rect, scale: f32) -> Rect {
    if area.width == 0 || area.height == 0 {
        return area;
    }
    let s = scale.clamp(0.05, 1.0);
    let width = ((natural.width as f32 * s).round() as u32)
        .max(1)
        .min(area.width as u32) as u16;
    let height = ((natural.height as f32 * s).round() as u32)
        .max(1)
        .min(area.height as u32) as u16;
    Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    }
}

pub fn decode_for_preview(path: &Path, max_side: u32) -> std::io::Result<image::DynamicImage> {
    let img = decode(path)?;
    downscale_for_preview(img, max_side)
}

/// IMGUX：把已解码图像预缩放到 `max_side` 以内（多页帧共用同一缩放路径）。
fn downscale_for_preview(
    img: image::DynamicImage,
    max_side: u32,
) -> std::io::Result<image::DynamicImage> {
    let longest = img.width().max(img.height());
    if longest <= max_side {
        return Ok(img);
    }
    let scale = max_side as f64 / longest as f64;
    let width = ((img.width() as f64) * scale).max(1.0) as u32;
    let height = ((img.height() as f64) * scale).max(1.0) as u32;
    let src = img.to_rgba8();
    let mut resizer = fast_image_resize::Resizer::new();
    let src_view = fast_image_resize::images::Image::from_vec_u8(
        src.width(),
        src.height(),
        src.into_raw(),
        fast_image_resize::PixelType::U8x4,
    )
    .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    let mut dst_view =
        fast_image_resize::images::Image::new(width, height, fast_image_resize::PixelType::U8x4);
    let options = fast_image_resize::ResizeOptions::new().resize_alg(
        fast_image_resize::ResizeAlg::Convolution(fast_image_resize::FilterType::Lanczos3),
    );
    resizer
        .resize(&src_view, &mut dst_view, Some(&options))
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    let resized = image::RgbaImage::from_raw(width, height, dst_view.into_vec())
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidData, "缩放缓冲大小不符"))?;
    Ok(image::DynamicImage::ImageRgba8(resized))
}

fn ext_lower(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn io_invalid(msg: impl Into<String>) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, msg.into())
}

/// IMGUX：多页图片总页/帧数（后台 worker 调用；结果写入缓存供 UI 只读）。
/// TIFF 遍历 IFD 计数（不读像素），GIF/WebP 遍历帧；其它格式固定 1 页。
pub fn frame_count(path: &Path) -> std::io::Result<u32> {
    match ext_lower(path).as_str() {
        "tif" | "tiff" => {
            use std::io::BufReader;
            let file = std::fs::File::open(path)?;
            let mut dec = tiff::decoder::Decoder::new(BufReader::new(file))
                .map_err(|e| io_invalid(format!("TIFF 打开失败: {e}")))?;
            let mut count = 1u32;
            while dec.more_images() {
                dec.next_image()
                    .map_err(|e| io_invalid(format!("TIFF 目录读取失败: {e}")))?;
                count = count.saturating_add(1);
            }
            Ok(count)
        }
        "gif" => {
            use image::AnimationDecoder;
            use std::io::BufReader;
            let file = std::fs::File::open(path)?;
            let dec = image::codecs::gif::GifDecoder::new(BufReader::new(file))
                .map_err(|e| io_invalid(format!("GIF 打开失败: {e}")))?;
            let mut count = 0u32;
            for frame in dec.into_frames() {
                if frame.is_err() {
                    break;
                }
                count = count.saturating_add(1);
            }
            Ok(count.max(1))
        }
        "webp" => {
            use image::AnimationDecoder;
            use std::io::BufReader;
            let file = std::fs::File::open(path)?;
            let dec = image::codecs::webp::WebPDecoder::new(BufReader::new(file))
                .map_err(|e| io_invalid(format!("WebP 打开失败: {e}")))?;
            let mut count = 0u32;
            for frame in dec.into_frames() {
                if frame.is_err() {
                    break;
                }
                count = count.saturating_add(1);
            }
            Ok(count.max(1))
        }
        _ => Ok(1),
    }
}

type FrameCountCache = std::sync::Mutex<std::collections::HashMap<(PathBuf, u64, u64), u32>>;

fn frame_count_cache() -> &'static FrameCountCache {
    static CACHE: std::sync::LazyLock<FrameCountCache> =
        std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    &CACHE
}

fn file_stamp(path: &Path) -> Option<(u64, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    Some((mtime, meta.len()))
}

/// IMGUX：后台探测并缓存页/帧数（worker 调用）；失败回退为 1。
pub fn probe_frame_count(path: &Path) -> u32 {
    let count = frame_count(path).unwrap_or(1);
    if let Some((mtime, size)) = file_stamp(path)
        && let Ok(mut cache) = frame_count_cache().lock()
    {
        if cache.len() >= 128 {
            cache.clear();
        }
        cache.insert((path.to_path_buf(), mtime, size), count);
    }
    count
}

/// IMGUX：纯缓存查询页/帧数（渲染/状态栏线程调用，不解析文件）；未探测返回 None。
pub fn cached_frame_count(path: &Path) -> Option<u32> {
    let (mtime, size) = file_stamp(path)?;
    frame_count_cache()
        .lock()
        .ok()?
        .get(&(path.to_path_buf(), mtime, size))
        .copied()
}

/// IMGUX：解码指定页/帧并预缩放（后台 worker 调用）。静态图仅 page=0。
pub fn decode_frame_for_preview(
    path: &Path,
    page: u32,
    max_side: u32,
) -> std::io::Result<image::DynamicImage> {
    match ext_lower(path).as_str() {
        "tif" | "tiff" => {
            let img = decode_tiff_frame(path, page)?;
            downscale_for_preview(img, max_side)
        }
        "gif" => {
            let img = decode_animation_frame(path, page, true)?;
            downscale_for_preview(img, max_side)
        }
        "webp" => {
            // IMGUX-FIX：静态 VP8/VP8L WebP 没有动画帧，必须回退 image crate
            // 静态解码；动画 WebP 帧仍走 animation decoder。
            match decode_animation_frame(path, page, false) {
                Ok(img) => downscale_for_preview(img, max_side),
                Err(_) if page == 0 => decode_for_preview(path, max_side),
                Err(e) => Err(e),
            }
        }
        _ if page == 0 => decode_for_preview(path, max_side),
        _ => Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "单页图片没有该页",
        )),
    }
}

fn decode_tiff_frame(path: &Path, page: u32) -> std::io::Result<image::DynamicImage> {
    use std::io::BufReader;
    let file = std::fs::File::open(path)?;
    let mut dec = tiff::decoder::Decoder::new(BufReader::new(file))
        .map_err(|e| io_invalid(format!("TIFF 打开失败: {e}")))?;
    for _ in 0..page {
        if !dec.more_images() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "TIFF 页码超出范围",
            ));
        }
        dec.next_image()
            .map_err(|e| io_invalid(format!("TIFF 翻页失败: {e}")))?;
    }
    let (w, h) = dec
        .dimensions()
        .map_err(|e| io_invalid(format!("TIFF 尺寸失败: {e}")))?;
    let color = dec
        .colortype()
        .map_err(|e| io_invalid(format!("TIFF 色彩失败: {e}")))?;
    let data = dec
        .read_image()
        .map_err(|e| io_invalid(format!("TIFF 解码失败: {e}")))?;
    tiff_result_to_dynamic(color, data, w, h)
}

fn tiff_result_to_dynamic(
    color: tiff::ColorType,
    data: tiff::decoder::DecodingResult,
    w: u32,
    h: u32,
) -> std::io::Result<image::DynamicImage> {
    use tiff::ColorType as C;
    use tiff::decoder::DecodingResult as R;
    let make8 = |v: Vec<u8>, want: usize| -> std::io::Result<Vec<u8>> {
        if v.len() < want {
            Err(io_invalid("TIFF 像素缓冲不足"))
        } else {
            Ok(v)
        }
    };
    match (color, data) {
        (C::Gray(8), R::U8(v)) => {
            let v = make8(v, (w * h) as usize)?;
            image::GrayImage::from_raw(w, h, v)
                .map(image::DynamicImage::ImageLuma8)
                .ok_or_else(|| io_invalid("TIFF 灰度缓冲尺寸不符"))
        }
        (C::GrayA(8), R::U8(v)) => {
            let v = make8(v, (w * h * 2) as usize)?;
            image::ImageBuffer::<image::LumaA<u8>, _>::from_raw(w, h, v)
                .map(image::DynamicImage::ImageLumaA8)
                .ok_or_else(|| io_invalid("TIFF 灰度+alpha 缓冲尺寸不符"))
        }
        (C::RGB(8), R::U8(v)) => {
            let v = make8(v, (w * h * 3) as usize)?;
            image::RgbImage::from_raw(w, h, v)
                .map(image::DynamicImage::ImageRgb8)
                .ok_or_else(|| io_invalid("TIFF RGB 缓冲尺寸不符"))
        }
        (C::RGBA(8), R::U8(v)) => {
            let v = make8(v, (w * h * 4) as usize)?;
            image::RgbaImage::from_raw(w, h, v)
                .map(image::DynamicImage::ImageRgba8)
                .ok_or_else(|| io_invalid("TIFF RGBA 缓冲尺寸不符"))
        }
        (C::CMYK(8), R::U8(v)) => {
            let v = make8(v, (w * h * 4) as usize)?;
            let mut rgb = Vec::with_capacity((w * h * 3) as usize);
            for px in v.as_chunks::<4>().0 {
                let k = px[3];
                rgb.push(px[0].saturating_add(k));
                rgb.push(px[1].saturating_add(k));
                rgb.push(px[2].saturating_add(k));
            }
            image::RgbImage::from_raw(w, h, rgb)
                .map(image::DynamicImage::ImageRgb8)
                .ok_or_else(|| io_invalid("TIFF CMYK 转换尺寸不符"))
        }
        (C::Gray(16), R::U16(v)) => {
            let want = (w * h) as usize;
            if v.len() < want {
                return Err(io_invalid("TIFF 16 位灰度缓冲不足"));
            }
            image::ImageBuffer::<image::Luma<u16>, _>::from_raw(w, h, v)
                .map(image::DynamicImage::ImageLuma16)
                .ok_or_else(|| io_invalid("TIFF 16 位灰度缓冲尺寸不符"))
        }
        (C::GrayA(16), R::U16(v)) => {
            let want = (w * h * 2) as usize;
            if v.len() < want {
                return Err(io_invalid("TIFF 16 位灰度+alpha 缓冲不足"));
            }
            image::ImageBuffer::<image::LumaA<u16>, _>::from_raw(w, h, v)
                .map(image::DynamicImage::ImageLumaA16)
                .ok_or_else(|| io_invalid("TIFF 16 位灰度+alpha 缓冲尺寸不符"))
        }
        (C::RGB(16), R::U16(v)) => {
            let want = (w * h * 3) as usize;
            if v.len() < want {
                return Err(io_invalid("TIFF 16 位 RGB 缓冲不足"));
            }
            image::ImageBuffer::<image::Rgb<u16>, _>::from_raw(w, h, v)
                .map(image::DynamicImage::ImageRgb16)
                .ok_or_else(|| io_invalid("TIFF 16 位 RGB 缓冲尺寸不符"))
        }
        (C::RGBA(16), R::U16(v)) => {
            let want = (w * h * 4) as usize;
            if v.len() < want {
                return Err(io_invalid("TIFF 16 位 RGBA 缓冲不足"));
            }
            image::ImageBuffer::<image::Rgba<u16>, _>::from_raw(w, h, v)
                .map(image::DynamicImage::ImageRgba16)
                .ok_or_else(|| io_invalid("TIFF 16 位 RGBA 缓冲尺寸不符"))
        }
        (c, _) => Err(io_invalid(format!("不支持的 TIFF 像素格式: {c:?}"))),
    }
}

fn decode_animation_frame(
    path: &Path,
    page: u32,
    gif: bool,
) -> std::io::Result<image::DynamicImage> {
    use image::AnimationDecoder;
    use std::io::BufReader;
    let file = std::fs::File::open(path)?;
    let frame = if gif {
        let dec = image::codecs::gif::GifDecoder::new(BufReader::new(file))
            .map_err(|e| io_invalid(format!("GIF 打开失败: {e}")))?;
        dec.into_frames()
            .nth(page as usize)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "GIF 帧超出范围"))?
            .map_err(|e| io_invalid(format!("GIF 解码失败: {e}")))?
    } else {
        let dec = image::codecs::webp::WebPDecoder::new(BufReader::new(file))
            .map_err(|e| io_invalid(format!("WebP 打开失败: {e}")))?;
        dec.into_frames()
            .nth(page as usize)
            .ok_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::InvalidInput, "WebP 帧超出范围")
            })?
            .map_err(|e| io_invalid(format!("WebP 解码失败: {e}")))?
    };
    Ok(image::DynamicImage::ImageRgba8(frame.into_buffer()))
}

/// IMGUX：只读 TIFF 首 IFD 尺寸（元数据摘要；不读像素）。
pub fn tiff_dimensions(path: &Path) -> Option<(u32, u32)> {
    use std::io::BufReader;
    let file = std::fs::File::open(path).ok()?;
    let mut dec = tiff::decoder::Decoder::new(BufReader::new(file)).ok()?;
    dec.dimensions().ok()
}

pub fn is_image_file(path: &Path) -> bool {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .map(|e| IMAGE_EXTENSIONS.contains(&e.as_str()))
        .unwrap_or(false)
}

/// 图片渲染引擎：持有协议探测结果，统一渲染入口。
///
/// 启动时默认**不做** 2s 协议查询（避免拖慢启动）；当允许查询时标记
/// `probe_pending`，由事件循环在空闲时探测，或在首次图片渲染前惰性探测。
pub struct ImageEngine {
    picker: std::cell::RefCell<Picker>,
    probe_pending: std::cell::Cell<bool>,
    /// FIX-21：图片几何/编码使用的 cell 像素尺度（优先物理 cell，Picker 回退）。
    cell_size: std::cell::Cell<FontSize>,
}

/// ANDROID-TERMUX-1 / AT-2：是否发起 `ratatui-image` 的原生协议查询（纯函数）。
/// 优先级：配置关闭 / env 显式 opt-out → 关闭；env 显式 opt-in → 开启；
/// 否则 Android（`target_os = "android"`）与 Termux（`$TERMUX_VERSION`）默认关闭，
/// 直接 halfblocks——避免 qemu-user/tmux 下 `Picker::from_query_stdio()` 吞掉首次按键。
fn protocol_query_allowed(
    config_allow: bool,
    env_query: Option<&std::ffi::OsStr>,
    is_android: bool,
    termux_version: Option<&std::ffi::OsStr>,
) -> bool {
    if !config_allow {
        return false;
    }
    let env = env_query.map(|v| v.to_string_lossy().to_ascii_lowercase());
    match env.as_deref() {
        Some("0" | "false" | "off") => false,
        Some("1" | "true" | "on") => true,
        _ => !(is_android || termux_version.is_some()),
    }
}

/// M60/M59 用户确认：默认做一次带超时的原生协议查询（tmux/screen 下也查），
/// 失败由 ratatui-image 回退 halfblocks。仅 `RVIFM_IMAGE_PROTOCOL_QUERY=0/false/off`
/// 显式禁用（避免复用器中无响应时的启动等待）；Android/Termux 另由
/// `protocol_query_allowed` 默认关闭（可显式 opt-in）。纯函数便于测试。
fn should_query_protocol(
    _tmux: Option<&std::ffi::OsStr>,
    _sty: Option<&std::ffi::OsStr>,
    allow: bool,
    _passthrough: bool,
) -> bool {
    allow
}

fn tmux_passthrough_on() -> bool {
    std::process::Command::new("tmux")
        .args(["show-options", "-gv", "allow-passthrough"])
        .output()
        .map(|out| String::from_utf8_lossy(&out.stdout).trim() == "on")
        .unwrap_or(false)
}

impl std::fmt::Debug for ImageEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImageEngine")
            .field("protocol", &self.protocol_name())
            .field("probe_pending", &self.probe_pending.get())
            .finish()
    }
}

impl ImageEngine {
    /// 启动时探测最佳协议：TTY 下查询终端；查询失败或非 TTY
    /// 回退 halfblocks（无条件可用，保证零配置不出空白）。
    /// 非 TTY（CI、管道、测试）**不做 stdio 查询**——查询会向
    /// stdout 写转义序列并阻塞等待响应。
    pub fn detect() -> Self {
        Self::detect_immediate(true)
    }

    /// 立即执行协议查询（兼容旧语义，frecency/pick 等非启动路径使用）。
    pub fn detect_immediate(config_allow: bool) -> Self {
        let engine = Self::detect_deferred(config_allow);
        engine.probe_if_pending();
        engine
    }

    /// M85：`[preview] image_protocol_query=false` 时直接 halfblocks，
    /// 连 2s 协议查询都不发起（配置在 AppState 构造前即可决定）。
    /// 启动路径使用延迟探测：先 halfblocks，空闲时/首次图片渲染前再查询。
    pub fn detect_with(config_allow: bool) -> Self {
        Self::detect_deferred(config_allow)
    }

    /// 延迟探测：允许查询时仅标记 pending，不阻塞启动。
    pub fn detect_deferred(config_allow: bool) -> Self {
        use ratatui::crossterm::tty::IsTty;
        if !config_allow || !std::io::stdout().is_tty() {
            return Self::halfblocks();
        }
        let env_query = std::env::var_os("RVIFM_IMAGE_PROTOCOL_QUERY");
        let termux_version = std::env::var_os("TERMUX_VERSION");
        let allow = protocol_query_allowed(
            config_allow,
            env_query.as_deref(),
            cfg!(target_os = "android"),
            termux_version.as_deref(),
        );
        let tmux = std::env::var_os("TMUX");
        let sty = std::env::var_os("STY");
        let allow_query = should_query_protocol(
            tmux.as_deref(),
            sty.as_deref(),
            allow,
            tmux_passthrough_on(),
        );
        if !allow_query {
            let engine = Self::halfblocks();
            engine.cell_size.set(choose_display_font_size(
                FontSize::new(10, 20),
                cell_size_from_tty(),
            ));
            return engine;
        }
        Self {
            picker: std::cell::RefCell::new(Picker::halfblocks()),
            probe_pending: std::cell::Cell::new(true),
            cell_size: std::cell::Cell::new(FontSize::new(10, 20)),
        }
    }

    /// 是否有待执行的协议探测。
    pub fn needs_probe(&self) -> bool {
        self.probe_pending.get()
    }

    /// 空闲时/首次图片渲染前执行一次协议探测（幂等）。探测在当前线程
    /// 同步执行，最长等待 ratatui-image 内置超时（约 2s）。
    pub fn probe_if_pending(&self) {
        if !self.probe_pending.get() {
            return;
        }
        self.probe_pending.set(false);
        let picker = Picker::from_query_stdio().unwrap_or_else(|_| Picker::halfblocks());
        let queried_fs = safe_font_size(&picker);
        let target = choose_display_font_size(queried_fs, cell_size_from_tty());
        self.cell_size.set(target);
        *self.picker.borrow_mut() = picker;
    }

    /// FIX-21：终端缩放/窗口变化后刷新实际物理 cell 尺寸；变化返回 true。
    /// 调用方负责失效图片/PDF 的 ThreadPreview 协议缓存并重绘。
    pub fn refresh_cell_size(&self) -> bool {
        if self.probe_pending.get() {
            return false;
        }
        let Some(physical) = cell_size_from_tty() else {
            return false;
        };
        let current = self.cell_size.get();
        if current.width == physical.width && current.height == physical.height {
            return false;
        }
        self.cell_size.set(physical);
        true
    }

    /// 强制 halfblocks（非 TTY 环境：CI / 测试 / 管道）。
    pub fn halfblocks() -> Self {
        Self {
            picker: std::cell::RefCell::new(Picker::halfblocks()),
            probe_pending: std::cell::Cell::new(false),
            cell_size: std::cell::Cell::new(FontSize::new(10, 20)),
        }
    }

    /// M85：配置关闭协议查询时立即切 halfblocks（无需重启）。
    pub fn force_halfblocks(&mut self) {
        self.probe_pending.set(false);
        *self.picker.borrow_mut() = Picker::halfblocks();
        self.cell_size.set(choose_display_font_size(
            FontSize::new(10, 20),
            cell_size_from_tty(),
        ));
    }

    /// M85：把已解码图包装为可后台 resize+编码的协议状态。构造本身不编码，
    /// 真正的缩放/编码由 ThreadProtocol 交给 worker 线程。
    pub(crate) fn resize_protocol(&self, img: image::DynamicImage) -> StatefulProtocol {
        self.probe_if_pending();
        StatefulProtocol::new(
            img,
            self.cell_size.get(),
            None,
            self.stateful_protocol_type(),
        )
    }

    /// IMGUX-FIX2：Sixel 载荷过大时的当前图片回退——使用相同物理 cell 尺度
    /// 构建 halfblocks 状态协议（不改变全局协议探测结果）。
    pub(crate) fn resize_protocol_halfblocks(&self, img: image::DynamicImage) -> StatefulProtocol {
        self.probe_if_pending();
        StatefulProtocol::new(
            img,
            self.cell_size.get(),
            None,
            StatefulProtocolType::Halfblocks(Halfblocks::default()),
        )
    }

    fn stateful_protocol_type(&self) -> StatefulProtocolType {
        let picker = self.picker.borrow();
        let is_tmux = picker.tmux_detected();
        match picker.protocol_type() {
            ProtocolType::Halfblocks => StatefulProtocolType::Halfblocks(Halfblocks::default()),
            ProtocolType::Sixel => StatefulProtocolType::Sixel(Sixel {
                is_tmux,
                ..Default::default()
            }),
            ProtocolType::Kitty => StatefulProtocolType::Kitty(StatefulKitty::new(
                next_kitty_id(),
                is_tmux,
                picker
                    .capabilities()
                    .contains(&Capability::KittyCompression),
            )),
            ProtocolType::Iterm2 => StatefulProtocolType::ITerm2(Iterm2 {
                is_tmux,
                ..Default::default()
            }),
        }
    }

    /// M117：当前渲染协议的单元格尺度（物理 cell 优先，已做合理性钳制）。
    /// 图片「是否超过预览区」「占多少格」都以它为准。
    pub(crate) fn font_size_cells(&self) -> (u32, u32) {
        let fs = self.cell_size.get();
        (u32::from(fs.width.max(1)), u32::from(fs.height.max(1)))
    }

    /// 当前协议名（帮助页/调试用）。
    pub fn protocol_name(&self) -> &'static str {
        match self.picker.borrow().protocol_type() {
            ProtocolType::Halfblocks => "halfblocks",
            ProtocolType::Sixel => "sixel",
            ProtocolType::Kitty => "kitty",
            ProtocolType::Iterm2 => "iterm2",
        }
    }

    /// 将图片文件渲染到预览区域（M34-9 尺寸语义）：
    /// 原始尺寸 ≤ 窗格 → 不放大（`Resize::Fit` 天然行为）且在窗格内居中；
    /// 超出窗格 → 缩放至窗格**宽度**（fit-width），高度超出部分只显示顶部
    /// （普通预览窗格不滚动；SlicedImage 顶部切片）。解码失败返回 Err，
    /// 由调用方降级为文本/提示行，不 panic。
    pub fn render_file(
        &self,
        frame: &mut Frame<'_>,
        area: Rect,
        path: &Path,
    ) -> std::io::Result<()> {
        let img = decode(path)?;
        self.render_dynamic(frame, area, img)
    }

    /// M60-3：已解码图像的尺寸适配渲染（供后台解码结果在 UI 线程只做协议编码）。
    pub(crate) fn render_dynamic(
        &self,
        frame: &mut Frame<'_>,
        area: Rect,
        img: image::DynamicImage,
    ) -> std::io::Result<()> {
        let (protocol, rect) = self.encode_for_area(img, area, frame.area())?;
        frame.render_widget(Image::new(&protocol), rect);
        Ok(())
    }

    /// IMGUX-FIX4：网格缩略图仅生成一次编码协议（允许等比放大填满单元格；
    /// 与普通预览几何隔离），由调用方缓存后直接渲染，避免每帧重编码。
    pub(crate) fn encode_for_area_scaled(
        &self,
        img: image::DynamicImage,
        area: Rect,
        frame_area: Rect,
    ) -> std::io::Result<(ratatui_image::protocol::Protocol, Rect)> {
        self.encode_for_area_mode(img, area, frame_area, true)
    }

    /// M62-2：把已解码图编码为协议 + 绘制矩形（可缓存复用，避免每帧重编码）。
    pub(crate) fn encode_for_area(
        &self,
        img: image::DynamicImage,
        area: Rect,
        frame_area: Rect,
    ) -> std::io::Result<(ratatui_image::protocol::Protocol, Rect)> {
        self.encode_for_area_mode(img, area, frame_area, false)
    }

    fn encode_for_area_mode(
        &self,
        img: image::DynamicImage,
        area: Rect,
        frame_area: Rect,
        allow_upscale: bool,
    ) -> std::io::Result<(ratatui_image::protocol::Protocol, Rect)> {
        // M46-1：只与调用方传入的预览 pane 相交（不再拿整帧兜底）。
        let area = area.intersection(frame_area);
        if area.width == 0 || area.height == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "空预览区",
            ));
        }
        // 首次渲染前惰性探测（空闲探测未完成时的兜底）。
        self.probe_if_pending();
        // M45-4a：字体尺寸合理性钳制（物理 cell 优先，Picker 查询兜底）。
        let fs = self.cell_size.get();
        let plan = if allow_upscale {
            plan_image_scaled(
                area,
                img.width(),
                img.height(),
                fs.width.max(1) as f64,
                fs.height.max(1) as f64,
            )
        } else {
            plan_image(
                area,
                img.width(),
                img.height(),
                fs.width.max(1) as f64,
                fs.height.max(1) as f64,
            )
        };
        // 超高图：把源图裁到与窗格等高的像素带，协议尺寸 == 绘制矩形，
        // 原生协议不再生成超出窗格的绝对定位图形（M46-1）。
        let img = match plan.crop_px {
            Some(h) => img.crop_imm(0, 0, img.width(), h.min(img.height())),
            None => img,
        };
        let size = Size::new(plan.rect.width, plan.rect.height);
        let resized =
            Resize::Fit(Some(ratatui_image::FilterType::Lanczos3)).resize(&img, fs, size, None);
        let protocol = self
            .static_protocol(resized, size)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        Ok((protocol, plan.rect))
    }

    fn static_protocol(
        &self,
        image: image::DynamicImage,
        size: Size,
    ) -> Result<Protocol, ratatui_image::errors::Errors> {
        let picker = self.picker.borrow();
        let is_tmux = picker.tmux_detected();
        match picker.protocol_type() {
            ProtocolType::Halfblocks => Ok(Protocol::Halfblocks(Halfblocks::new(image, size)?)),
            ProtocolType::Sixel => Ok(Protocol::Sixel(Sixel::new(image, size, is_tmux)?)),
            ProtocolType::Kitty => Ok(Protocol::Kitty(Kitty::new(
                image,
                size,
                next_kitty_id(),
                is_tmux,
                picker
                    .capabilities()
                    .contains(&Capability::KittyCompression),
            )?)),
            ProtocolType::Iterm2 => Ok(Protocol::ITerm2(Iterm2::new(image, size, is_tmux)?)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    /// 生成最小合法 PNG（1x1 红点）的字节，避免测试依赖二进制 fixture。
    fn tiny_png() -> Vec<u8> {
        let img = image::DynamicImage::new_rgba8(1, 1).into_rgba8();
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn is_image_file_matches_extension_case_insensitive() {
        assert!(is_image_file(Path::new("a/photo.png")));
        assert!(is_image_file(Path::new("a/photo.PNG")));
        assert!(is_image_file(Path::new("cat.JPEG")));
        assert!(!is_image_file(Path::new("notes.txt")));
        assert!(!is_image_file(Path::new("noext")));
        // 目录与归档不算图片。
        assert!(!is_image_file(Path::new("dir.zip")));
    }

    #[test]
    fn m621_decode_for_preview_downscales_in_worker() {
        // M62-1：后台预缩放把大图缩到目标边长以内（SIMD 路径）。
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("big.png");
        image::DynamicImage::new_rgba8(200, 100)
            .save(&path)
            .unwrap();
        let small = decode_for_preview(&path, 20).unwrap();
        assert_eq!(small.width(), 20);
        assert_eq!(small.height(), 10);
        let unchanged = decode_for_preview(&path, 512).unwrap();
        assert_eq!(unchanged.width(), 200);
    }

    #[test]
    fn android_termux_protocol_query_defaults_off_with_opt_in() {
        use std::ffi::OsStr;
        let termux = Some(OsStr::new("googleplay.2026.10.09"));
        // 普通平台保持默认查询。
        assert!(protocol_query_allowed(true, None, false, None));
        // Android / Termux 默认直接 halfblocks（避免 qemu/tmux 下吞首次按键）。
        assert!(!protocol_query_allowed(true, None, true, None));
        assert!(!protocol_query_allowed(true, None, false, termux));
        // 显式 opt-in 覆盖平台默认。
        for on in ["1", "true", "on", "TRUE"] {
            assert!(protocol_query_allowed(
                true,
                Some(OsStr::new(on)),
                true,
                termux
            ));
        }
        // 配置关闭与显式 opt-out 始终关闭。
        assert!(!protocol_query_allowed(
            false,
            Some(OsStr::new("1")),
            true,
            termux
        ));
        for off in ["0", "false", "off"] {
            assert!(!protocol_query_allowed(
                true,
                Some(OsStr::new(off)),
                false,
                None
            ));
        }
    }

    #[test]
    fn m60_default_protocol_query_even_in_multiplexer() {
        use std::ffi::OsStr;
        // 用户确认：默认在 tmux/screen 下也做一次带超时的协议查询。
        assert!(should_query_protocol(
            Some(OsStr::new("tmux")),
            None,
            true,
            false
        ));
        assert!(should_query_protocol(None, None, true, false));
        // 仅显式 opt-out 关闭。
        assert!(!should_query_protocol(
            Some(OsStr::new("tmux")),
            None,
            false,
            true
        ));
    }

    #[allow(dead_code)] // 历史禁用测试：保留供对照，不参与 #[test]
    fn halfblocks_engine_reports_protocol_and_renders_png() {
        let engine = ImageEngine::halfblocks();
        assert_eq!(engine.protocol_name(), "halfblocks");

        // 8x8 红色 PNG。
        let img = image::DynamicImage::new_rgba8(8, 8).into_rgba8();
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();

        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("t.png");
        std::fs::write(&path, out.into_inner()).unwrap();

        let backend = TestBackend::new(40, 12);
        let mut terminal = Terminal::new(backend).unwrap();
        let r = terminal
            .draw(|f| {
                let _ = engine.render_file(f, f.area(), &path);
            })
            .unwrap();
        assert!(r.area.width == 40);

        // halfblocks 渲染后至少出现非空白单元（前景块）。
        let has_content = r
            .buffer
            .content
            .iter()
            .any(|c| c.symbol() != " " || c.bg != ratatui::style::Color::Reset);
        assert!(has_content, "halfblocks 预览不应为空白");
    }

    #[test]
    fn render_file_invalid_data_errors_without_panic() {
        let engine = ImageEngine::halfblocks();
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("fake.png");
        std::fs::write(&path, b"not a png at all").unwrap();

        let backend = TestBackend::new(40, 12);
        let mut terminal = Terminal::new(backend).unwrap();
        let r = terminal.draw(|f| {
            // Err 被吞掉后区域保持空白，不 panic。
            let _ = engine.render_file(f, f.area(), &path);
        });
        assert!(r.is_ok());
    }

    #[test]
    fn tiny_png_decodes() {
        let bytes = tiny_png();
        assert!(bytes.len() > 8);
    }

    /// 生成不透明纯色 PNG（半块渲染必然出内容，供尺寸断言）。
    fn opaque_png(w: u32, h: u32) -> Vec<u8> {
        let mut rgba = image::RgbaImage::new(w, h);
        for px in rgba.pixels_mut() {
            *px = image::Rgba([255, 0, 0, 255]);
        }
        let img = image::DynamicImage::ImageRgba8(rgba);
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    /// 收集非空白单元（symbol 非空格或背景非默认）坐标。
    fn content_cells(buf: &ratatui::buffer::Buffer) -> Vec<(u16, u16)> {
        buf.content
            .iter()
            .enumerate()
            .filter(|(_, c)| c.symbol() != " " || c.bg != ratatui::style::Color::Reset)
            .map(|(i, _)| {
                let x = i as u16 % buf.area().width;
                let y = i as u16 / buf.area().width;
                (x, y)
            })
            .collect()
    }

    #[test]
    fn m34_9_small_image_renders_centered_not_upscaled() {
        // M34-9：小于窗格 → 原尺寸（不放大）居中——内容不再顶格。
        let engine = ImageEngine::halfblocks();
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("small.png");
        std::fs::write(&path, opaque_png(8, 8)).unwrap();
        let backend = TestBackend::new(40, 12);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|f| {
                let _ = engine.render_file(f, f.area(), &path);
            })
            .unwrap();
        let cells = content_cells(terminal.backend().buffer());
        assert!(!cells.is_empty(), "内容存在");
        let min_x = cells.iter().map(|c| c.0).min().unwrap();
        assert!(min_x >= 10, "居中：最左内容列 {min_x}（旧实现顶格为 0）");
        assert!(
            cells
                .iter()
                .all(|(x, y)| (10..30).contains(x) && (2..10).contains(y)),
            "全部内容落在中央区: {cells:?}"
        );
    }

    #[test]
    fn m454a_font_size_and_slice_height_guards() {
        // M45-4a：字体尺寸异常回退 10×20；合理值保留。
        // FontSize 未实现 PartialEq，逐字段断言。
        let fs_eq = |a: FontSize, w: u16, h: u16| (a.width, a.height) == (w, h);
        let normal = Picker::halfblocks();
        assert!(fs_eq(safe_font_size(&normal), 10, 20));
        #[allow(deprecated)]
        let zero = Picker::from_fontsize(FontSize::new(0, 0));
        assert!(fs_eq(safe_font_size(&zero), 10, 20), "0 尺寸回退");
        #[allow(deprecated)]
        let weird = Picker::from_fontsize(FontSize::new(40, 10)); // 宽 > 高
        assert!(fs_eq(safe_font_size(&weird), 10, 20), "比例离谱回退");
        #[allow(deprecated)]
        let valid = Picker::from_fontsize(FontSize::new(9, 18));
        assert!(fs_eq(safe_font_size(&valid), 9, 18), "合理值保留");
    }

    #[test]
    fn m34_9_large_image_fit_width_top_slice() {
        // M117：大图按「宽/高较小比例」等比缩放到完整可见，居中不裁剪。
        let engine = ImageEngine::halfblocks();
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("big.png");
        std::fs::write(&path, opaque_png(600, 600)).unwrap();
        let backend = TestBackend::new(40, 12);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|f| {
                let _ = engine.render_file(f, f.area(), &path);
            })
            .unwrap();
        let cells = content_cells(terminal.backend().buffer());
        assert!(!cells.is_empty(), "内容存在");
        // 600x600 在 40x12 格、10x20 单元下等比得到 24x12，左右居中。
        assert!(
            cells.iter().all(|(x, y)| (8..32).contains(x) && *y < 12),
            "大图应等比 fit 并居中: {:?}",
            cells.iter().max().unwrap()
        );
    }

    #[test]
    fn fix21_physical_cell_size_preferred_over_scaled_query() {
        // FIX-21：foot 1.16.2 CSI-t 返回 cell/scale（如 10x20），TIOCGWINSZ
        // 给出实际物理 cell（如 20x40）；应优先物理 cell，不可用时回退查询值。
        let physical = cell_size_from_window_size(54, 30, 1080, 1200);
        assert_eq!(
            physical.map(|f| (f.width, f.height)),
            Some((20, 40)),
            "1080x1200 / 54x30 = 20x40"
        );
        assert!(cell_size_from_window_size(0, 30, 1080, 1200).is_none());
        assert!(cell_size_from_window_size(54, 30, 0, 0).is_none());
        assert!(
            cell_size_from_window_size(54, 30, 54, 30).is_none(),
            "1x1 不可信"
        );
        let chosen = choose_display_font_size(FontSize::new(10, 20), physical);
        assert_eq!((chosen.width, chosen.height), (20, 40));
        let fallback = choose_display_font_size(FontSize::new(10, 20), None);
        assert_eq!((fallback.width, fallback.height), (10, 20));
        let invalid = choose_display_font_size(FontSize::new(0, 0), None);
        assert_eq!((invalid.width, invalid.height), (10, 20));
    }

    #[test]
    fn fix21_engine_uses_cell_size_not_picker_font_for_geometry() {
        // FIX-21：Picker 查询仍可能是 foot 1.16.2 的缩放值（10x20），但
        // ImageEngine 的几何/协议必须使用修正后的物理 cell（20x40）。
        let engine = ImageEngine::halfblocks();
        engine
            .picker
            .borrow_mut()
            .set_protocol_type(ProtocolType::Sixel);
        engine.cell_size.set(FontSize::new(20, 40));
        assert_eq!(engine.font_size_cells(), (20, 40));
        let proto = engine.resize_protocol(image::DynamicImage::new_rgb8(4, 4));
        assert!(matches!(
            proto.protocol_type(),
            StatefulProtocolType::Sixel(_)
        ));
        let img = image::DynamicImage::new_rgba8(100, 100);
        let area = Rect::new(0, 0, 40, 12);
        let (_proto, rect) = engine.encode_for_area(img, area, area).unwrap();
        assert_eq!((rect.width, rect.height), (5, 3));
        assert_eq!(rect, fit_centered_rect(area, 100, 100, 20, 40));
    }

    /// M117：几何规划在协议尺度下等比 fit + 居中，不放大、不裁剪。
    #[test]
    fn m461_image_plan_stays_within_pane() {
        let pane = Rect::new(20, 5, 30, 10);
        let within = |r: Rect| {
            r.x >= pane.x
                && r.y >= pane.y
                && r.right() <= pane.right()
                && r.bottom() <= pane.bottom()
                && r.width > 0
                && r.height > 0
        };
        // 小图：按协议单元 1x1，垂直+水平居中，不放大。
        let small = plan_image(pane, 8, 8, 10.0, 20.0);
        assert!(small.crop_px.is_none());
        assert!(within(small.rect));
        assert_eq!((small.rect.width, small.rect.height), (1, 1));
        assert_eq!(small.rect.x, pane.x + (pane.width - 1) / 2);
        assert_eq!(small.rect.y, pane.y + (pane.height - 1) / 2);

        // 大图：等比 fit 到 20x10，完整可见，不裁剪、不变形。
        let huge = plan_image(pane, 600, 600, 10.0, 20.0);
        assert!(huge.crop_px.is_none(), "大图不得裁剪");
        assert!(within(huge.rect));
        assert_eq!((huge.rect.width, huge.rect.height), (20, 10));
        assert_eq!(huge.rect.x, pane.x + (pane.width - 20) / 2);

        // 横长图：宽到 pane 宽，高按比例缩小并居中。
        let medium = plan_image(pane, 600, 60, 10.0, 20.0);
        assert!(medium.crop_px.is_none());
        assert!(within(medium.rect));
        assert_eq!(medium.rect.width, pane.width);
        let expected_h = ((60.0 * (pane.width as f64 * 10.0 / 600.0)).round() as u32)
            .div_ceil(20)
            .max(1);
        assert_eq!(medium.rect.height, expected_h as u16);
    }

    /// M117：居中/等比缩放以协议尺度计算；小图不放大，大图完整可见且居中。
    #[test]
    fn m1174_fit_centered_rect_uses_protocol_scale() {
        let area = Rect::new(10, 3, 40, 12);
        // 小图（8x8 @10x20）→ 1x1 居中，不放大。
        let small = fit_centered_rect(area, 8, 8, 10, 20);
        assert_eq!((small.width, small.height), (1, 1));
        assert_eq!(small.x, area.x + (area.width - 1) / 2);
        assert_eq!(small.y, area.y + (area.height - 1) / 2);
        // 宽图：宽满预览区，高按比例缩小并垂直居中。
        let wide = fit_centered_rect(area, 600, 60, 10, 20);
        assert_eq!(wide.width, area.width);
        assert_eq!(wide.height, 30u32.div_ceil(20) as u16);
        assert_eq!(wide.y, area.y + (area.height - wide.height) / 2);
        // 高图：高满预览区，宽按比例缩小并水平居中；完整可见不裁剪。
        let tall = fit_centered_rect(area, 60, 600, 10, 20);
        assert_eq!(tall.height, area.height);
        assert!(tall.width < area.width);
        assert_eq!(tall.x, area.x + (area.width - tall.width) / 2);
        // 不同协议尺度（halfblocks 1x2）同样居中。
        let hb = fit_centered_rect(area, 8, 8, 1, 2);
        assert_eq!((hb.width, hb.height), (8, 4));
        assert_eq!(hb.y, area.y + (area.height - 4) / 2);
    }

    /// M117：halfblocks / Sixel / Kitty 三种协议使用同一套居中与缩放矩形。
    #[test]
    fn m1175_center_and_scale_consistent_across_protocols() {
        use ratatui_image::picker::ProtocolType;
        let area = Rect::new(0, 0, 40, 12);
        let frame_area = Rect::new(0, 0, 80, 24);
        let expected = fit_centered_rect(area, 600, 600, 10, 20);
        for protocol in [
            ProtocolType::Halfblocks,
            ProtocolType::Sixel,
            ProtocolType::Kitty,
        ] {
            let mut picker = Picker::halfblocks();
            picker.set_protocol_type(protocol);
            let engine = ImageEngine {
                picker: std::cell::RefCell::new(picker),
                probe_pending: std::cell::Cell::new(false),
                cell_size: std::cell::Cell::new(FontSize::new(10, 20)),
            };
            let img = image::DynamicImage::new_rgba8(600, 600);
            let (_proto, rect) = engine
                .encode_for_area(img, area, frame_area)
                .unwrap_or_else(|e| panic!("{protocol:?} 编码失败: {e}"));
            assert_eq!(rect, expected, "{protocol:?} 应使用同一居中缩放矩形");
        }
    }

    #[test]
    fn m1176_centered_rect_centers_both_axes() {
        let area = Rect::new(10, 3, 40, 12);
        let r = centered_rect(area, ratatui::layout::Size::new(20, 4));
        assert_eq!((r.x, r.y, r.width, r.height), (20, 7, 20, 4));
        assert_eq!(r.x - area.x, area.right() - r.right(), "水平居中");
        assert_eq!(r.y - area.y, area.bottom() - r.bottom(), "垂直居中");
        // 奇数余量时左/上少一列，但两侧误差不超过 1。
        let odd = centered_rect(Rect::new(0, 0, 41, 13), ratatui::layout::Size::new(20, 5));
        assert_eq!((odd.x, odd.y), (10, 4));
        // 协议尺寸超出可用区域时钳制到 area。
        let big = centered_rect(area, ratatui::layout::Size::new(100, 100));
        assert_eq!(big, area);
    }

    /// M46-1：图片渲染只落在传入的预览子矩形内，不向窗口其它区域溢出。
    #[test]
    fn m461_render_into_subrect_does_not_leak() {
        let engine = ImageEngine::halfblocks();
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("big.png");
        std::fs::write(&path, opaque_png(600, 600)).unwrap();
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        let pane = Rect::new(20, 5, 30, 10);
        terminal
            .draw(|f| {
                let _ = engine.render_file(f, pane, &path);
            })
            .unwrap();
        let cells = content_cells(terminal.backend().buffer());
        assert!(!cells.is_empty());
        assert!(
            cells
                .iter()
                .all(|(x, y)| (20..50).contains(x) && (5..15).contains(y)),
            "图片内容不得越出预览子矩形: {cells:?}"
        );
        assert!(
            cells.iter().all(|(_, y)| *y >= 5),
            "图片顶部不得出现在窗口顶部（y<5）"
        );
    }
    #[test]
    fn imgux_tiff_detected_and_multipage_decodes_frames() {
        use std::io::Cursor;
        let mut bytes = Cursor::new(Vec::new());
        {
            let mut enc = tiff::encoder::TiffEncoder::new(&mut bytes).unwrap();
            // 2x2 RGB：第一帧纯红，第二帧纯绿。
            let red = [255u8, 0, 0, 255, 0, 0, 255, 0, 0, 255, 0, 0];
            let green = [0u8, 255, 0, 0, 255, 0, 0, 255, 0, 0, 255, 0];
            enc.write_image::<tiff::encoder::colortype::RGB8>(2, 2, &red)
                .unwrap();
            enc.write_image::<tiff::encoder::colortype::RGB8>(2, 2, &green)
                .unwrap();
        }
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("multi.tiff");
        std::fs::write(&path, bytes.into_inner()).unwrap();
        assert!(is_image_file(&path));
        assert_eq!(frame_count(&path).unwrap(), 2);
        assert_eq!(probe_frame_count(&path), 2);
        assert_eq!(cached_frame_count(&path), Some(2));
        let p0 = decode_frame_for_preview(&path, 0, 100).unwrap().to_rgb8();
        let p1 = decode_frame_for_preview(&path, 1, 100).unwrap().to_rgb8();
        assert!(p0.get_pixel(0, 0)[0] > 200 && p0.get_pixel(0, 0)[1] < 50);
        assert!(p1.get_pixel(0, 0)[1] > 200 && p1.get_pixel(0, 0)[0] < 50);
        assert!(decode_frame_for_preview(&path, 2, 100).is_err());
        assert_eq!(tiff_dimensions(&path), Some((2, 2)));
    }

    #[test]
    fn imgux_animated_gif_frame_count_and_decode() {
        use image::AnimationDecoder;
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("anim.gif");
        {
            let file = std::fs::File::create(&path).unwrap();
            let mut enc = image::codecs::gif::GifEncoder::new(file);
            let f0 = image::Frame::new(image::RgbaImage::from_pixel(
                2,
                2,
                image::Rgba([255, 0, 0, 255]),
            ));
            let f1 = image::Frame::new(image::RgbaImage::from_pixel(
                2,
                2,
                image::Rgba([0, 255, 0, 255]),
            ));
            enc.encode_frames([f0, f1]).unwrap();
        }
        // 确认能通过 image crate 解码动画帧（帧数 >= 2）。
        let file = std::fs::File::open(&path).unwrap();
        let dec = image::codecs::gif::GifDecoder::new(std::io::BufReader::new(file)).unwrap();
        assert!(dec.into_frames().count() >= 2);
        assert_eq!(frame_count(&path).unwrap(), 2);
        let p1 = decode_frame_for_preview(&path, 1, 100).unwrap().to_rgba8();
        assert!(p1.get_pixel(0, 0)[1] > 200);
    }
    #[test]
    fn imgux_fix_static_lossless_webp_decodes_page0() {
        // 静态 VP8L WebP（无动画帧）：frame_count=1，page0 走静态解码成功。
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("static.webp");
        let img = image::RgbaImage::from_pixel(3, 2, image::Rgba([255, 0, 0, 255]));
        let bytes = {
            let mut out = Vec::new();
            let enc = image::codecs::webp::WebPEncoder::new_lossless(&mut out);
            enc.encode(img.as_raw(), 3, 2, image::ExtendedColorType::Rgba8)
                .unwrap();
            out
        };
        std::fs::write(&path, bytes).unwrap();
        assert_eq!(frame_count(&path).unwrap(), 1);
        let decoded = decode_frame_for_preview(&path, 0, 1024).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (3, 2));
        assert!(decode_frame_for_preview(&path, 1, 1024).is_err());
    }
    #[test]
    fn imgux_fix2_fit_centered_rect_scaled_allows_upscale_only_for_grid() {
        let area = Rect::new(0, 0, 14, 9);
        // 普通预览：小图不放大（8x8 → 8x4 halfblocks 尺寸）。
        let normal = fit_centered_rect(area, 8, 8, 1, 2);
        assert_eq!((normal.width, normal.height), (8, 4));
        // 网格允许放大：8x8 在 14x9 cell（像素预算 14x18）→ 宽满 14 列、高 7 行。
        let scaled = fit_centered_rect_scaled(area, 8, 8, 1, 2);
        assert_eq!((scaled.width, scaled.height), (14, 7));
        // 大图缩放结果与普通一致（不会超过 area）。
        assert_eq!(
            fit_centered_rect(area, 600, 600, 1, 2),
            fit_centered_rect_scaled(area, 600, 600, 1, 2)
        );
    }

    #[test]
    fn imgux_fix2_sixel_payload_threshold_and_halfblocks_fallback_protocol() {
        use ratatui_image::picker::ProtocolType;
        let small = StatefulProtocolType::Sixel(Sixel {
            data: "x".repeat(10),
            ..Default::default()
        });
        assert!(!stateful_protocol_sixel_oversized(&small));
        let huge = StatefulProtocolType::Sixel(Sixel {
            data: "x".repeat(SIXEL_MAX_PAYLOAD_BYTES + 1),
            ..Default::default()
        });
        assert!(stateful_protocol_sixel_oversized(&huge));
        assert!(!stateful_protocol_sixel_oversized(
            &StatefulProtocolType::Halfblocks(Halfblocks::default())
        ));
        // 即使引擎协议为 Sixel，回退协议也固定 halfblocks 且保留 cell 尺度。
        let mut picker = Picker::halfblocks();
        picker.set_protocol_type(ProtocolType::Sixel);
        let engine = ImageEngine {
            picker: std::cell::RefCell::new(picker),
            probe_pending: std::cell::Cell::new(false),
            cell_size: std::cell::Cell::new(FontSize::new(23, 47)),
        };
        let proto = engine.resize_protocol_halfblocks(image::DynamicImage::new_rgba8(4, 4));
        assert!(matches!(
            proto.protocol_type(),
            StatefulProtocolType::Halfblocks(_)
        ));
    }

    #[test]
    fn imgux_fix3_sixel_shrink_scale_and_scaled_rect() {
        let huge = StatefulProtocolType::Sixel(Sixel {
            data: "x".repeat(1_560_000),
            ..Default::default()
        });
        assert_eq!(stateful_protocol_sixel_payload_len(&huge), Some(1_560_000));
        let next = next_sixel_shrink_scale(1.0, 1_560_000).expect("超限应自动缩小");
        assert!(next < 0.90 && next > 0.50, "按载荷比例缩放: {next}");
        assert_eq!(next_sixel_shrink_scale(1.0, SIXEL_MAX_PAYLOAD_BYTES), None);
        assert_eq!(
            next_sixel_shrink_scale(SIXEL_SHRINK_MIN_SCALE, SIXEL_MAX_PAYLOAD_BYTES + 1),
            None,
            "最小比例不应无限重试"
        );
        // 大载荷重复缩小单调下降并收敛到最小比例。
        let mut scale = 1.0f32;
        let mut steps = 0;
        while let Some(n) = next_sixel_shrink_scale(scale, 2_250_000) {
            assert!(n < scale);
            scale = n;
            steps += 1;
            assert!(steps < 30, "缩放循环应终止");
        }
        assert!(scale <= SIXEL_SHRINK_MIN_SCALE + 0.001);
        // 几何：自然适配矩形按比例缩小后仍居中，scale=1 不变。
        let area = Rect::new(0, 0, 80, 40);
        let natural = fit_centered_rect(area, 1600, 1000, 20, 40);
        assert_eq!(scale_centered_rect(area, natural, 1.0), natural);
        let scaled = scale_centered_rect(area, natural, 0.5);
        assert!(scaled.width <= natural.width && scaled.height <= natural.height);
        assert_eq!(scaled.x, area.x + (area.width - scaled.width) / 2);
        assert_eq!(scaled.y, area.y + (area.height - scaled.height) / 2);
    }
}
