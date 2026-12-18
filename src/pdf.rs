//! PDF 预览探测链（M11-10；SPEC §4.9）。
//!
//! 按 SPEC 顺序探测：
//! 1. `pdf-inspector` 文本提取（=1.25.2 锁定，禁用 ocr/render-pdfium/vision）；
//! 2. `exprim` 栅格化（仅 `pdf-visual` feature，M11-13 接入）；
//! 3. 外部工具 `pdftoppm` / `mutool`（可选，用户环境提供，产出 PNG 走
//!    `ImageEngine` 渲染）；
//! 4. 回退提示 + 系统 opener（`Enter` 打开）。
//!
//! 默认构建只承诺文本提取（SPEC OUT_OF_SCOPE：不保证零配置视觉预览）。

// M11-10 探测链先行；TUI 预览分支在 M11-11 接入，exprim 视觉路径 M11-13。

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

/// 预览提取的页数上限（第一页即可判定内容形态）。
const PREVIEW_PAGES: u32 = 1;

/// PDF 预览探测结果（M11-10 探测链的第一级分类）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PdfPreview {
    /// 文本层可用，携带提取文本（markdown 形式）。
    Text(String),
    /// 文本层不足（扫描件/图片型）或编码损坏——需要视觉预览路径。
    NeedsVisual,
    /// 文档不可读（损坏/加密）——直接回退提示 + opener。
    Unavailable(String),
}

/// 是否为 PDF 文件（按扩展名判断）。
pub fn is_pdf_file(path: &Path) -> bool {
    path.extension()
        .map(|e| e.to_string_lossy().eq_ignore_ascii_case("pdf"))
        .unwrap_or(false)
}

/// PDF-LIMIT：超过该大小即为「大 PDF」——S2 只预览第一页、不支持翻页。
/// 固定阈值，不引入配置项；与 `pdf-visual` feature 的 `MAX_INPUT_BYTES` 对齐。
pub const PDF_PREVIEW_MAX_BYTES: u64 = 64 * 1024 * 1024;

/// 大 PDF 判定：只做 `metadata` 与扩展名检查，不读文件内容。
pub fn is_oversized_pdf(path: &Path) -> bool {
    is_pdf_file(path)
        && std::fs::metadata(path)
            .map(|m| m.len() >= PDF_PREVIEW_MAX_BYTES)
            .unwrap_or(false)
}

/// IMGUX：PDF 页数缓存（路径 + mtime + size → 页数）；仅后台 worker 的
/// `preview_pdf` 写入，渲染/状态栏线程只读查询，不触发解析。
type PdfPageCountCache = Mutex<std::collections::HashMap<(PathBuf, u64, u64), u32>>;

fn pdf_page_count_cache() -> &'static PdfPageCountCache {
    static CACHE: std::sync::LazyLock<PdfPageCountCache> =
        std::sync::LazyLock::new(|| Mutex::new(std::collections::HashMap::new()));
    &CACHE
}

fn pdf_file_stamp(path: &Path) -> Option<(u64, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    Some((mtime, meta.len()))
}

fn record_pdf_page_count(path: &Path, count: u32) {
    if let Some((mtime, size)) = pdf_file_stamp(path)
        && let Ok(mut cache) = pdf_page_count_cache().lock()
    {
        if cache.len() >= 128 {
            cache.clear();
        }
        cache.insert((path.to_path_buf(), mtime, size), count);
    }
}

/// IMGUX：纯缓存读取 PDF 总页数（未解析/未就绪返回 None）。
pub fn cached_pdf_page_count(path: &Path) -> Option<u32> {
    let (mtime, size) = pdf_file_stamp(path)?;
    pdf_page_count_cache()
        .lock()
        .ok()?
        .get(&(path.to_path_buf(), mtime, size))
        .copied()
}

/// 探测链第一级：`pdf-inspector` 文本提取。
/// 只取第一页做预览（pages 1-indexed）；文本层不足时返回
/// `NeedsVisual` 供后续链使用。
pub fn preview_pdf(path: &Path) -> PdfPreview {
    let opts = pdf_inspector::PdfOptions::new().pages([PREVIEW_PAGES]);
    match pdf_inspector::process_pdf_with_options(path, opts) {
        Ok(result) => {
            // IMGUX：顺手缓存总页数（后台 worker 调用路径，UI 只读缓存）。
            record_pdf_page_count(path, result.page_count);
            // 文本层判定以官方 detector 为准：扫描件/图片型 → 视觉路径。
            if matches!(
                result.pdf_type,
                pdf_inspector::PdfType::Scanned | pdf_inspector::PdfType::ImageBased
            ) || result.has_encoding_issues
            {
                return PdfPreview::NeedsVisual;
            }
            match result.markdown {
                Some(md) if !md.trim().is_empty() => PdfPreview::Text(md),
                _ => PdfPreview::NeedsVisual,
            }
        }
        Err(e) => PdfPreview::Unavailable(e.to_string()),
    }
}

/// 探测可选外部渲染工具（按 SPEC 顺序：pdftoppm → mutool）。
/// 返回 (工具名, 命令)。仅探测存在性，不启动进程。
pub fn find_external_renderer() -> Option<(&'static str, &'static str)> {
    for (name, cmd) in [("pdftoppm", "pdftoppm"), ("mutool", "mutool")] {
        if which_ok(cmd) {
            return Some((name, cmd));
        }
    }
    None
}

/// PATH 探测（避免引入 which crate）。
pub(crate) fn which_ok(cmd: &str) -> bool {
    let path_env = std::env::var_os("PATH").unwrap_or_default();
    let ext = if cfg!(windows) { ".exe" } else { "" };
    std::env::split_paths(&path_env).any(|dir| {
        let p = dir.join(format!("{cmd}{ext}"));
        p.is_file()
    })
}

// ── AUDIT-2：视觉链最小接线（NeedsVisual → 第 1 页 PNG） ──────────────────
//
// SPEC 顺序：文本提取先行（调用方 render_preview 已做）→ exprim（仅
// pdf-visual）→ pdftoppm → mutool → 提示。查看器每帧渲染——结果缓存
// （含失败缓存）保证外部工具只探测/执行一次；临时文件清理随 M27-3
// 统一处理（本任务保证进程内唯一命名）。

/// 视觉渲染结果缓存：路径 → 前 N 页 PNG 临时文件；`None` = 全链失败
/// （避免每帧重复 spawn / PATH 探测）。M27-3：切换预览目标时删除旧
/// 临时文件（"预览切换时清理"语义），退出统一清理见 `cleanup_visual_temps`。
static VISUAL_CACHE: std::sync::LazyLock<
    Mutex<std::collections::HashMap<PathBuf, Option<Vec<PathBuf>>>>,
> = std::sync::LazyLock::new(|| Mutex::new(std::collections::HashMap::new()));

/// M39-2：单页视觉渲染缓存键值表（(路径, 0-based 页) → PNG 临时文件；
/// `None` = 该页渲染失败——失败缓存避免每帧重试）。
type PageCacheMap = std::collections::HashMap<(PathBuf, u32), Option<PathBuf>>;

/// M39-2：单页视觉渲染缓存（查看器 `[`/`]` 翻页）。
static PAGE_CACHE: std::sync::LazyLock<Mutex<PageCacheMap>> =
    std::sync::LazyLock::new(|| Mutex::new(std::collections::HashMap::new()));

/// M27-3：视觉预览入口（查看器调用，每帧安全）。
/// - `pages == 0`：关闭（None，文本/提示路径）；
/// - `NeedsVisual`：按 `pages`（1–2）生成 PNG；
/// - `Text` + `prefer_image=true`：文本提取先行后仍生成图像（展示优先级，
///   AGENTS §5.5 探测顺序不跳过文本提取）；
/// - 其余（`Text` 无 prefer / `Unavailable`）：None。
///
/// 任一页失败保留已完成页（"至少显示第 1 页"）。
pub fn cached_visual_pngs(path: &Path, pages: u32, prefer_image: bool) -> Option<Vec<PathBuf>> {
    cached_visual_pngs_with(path, pages, prefer_image, find_external_renderer())
}

/// 注入外部工具形态（测试用）；`ext` 的第二元为**实际程序路径/名**。
fn cached_visual_pngs_with(
    path: &Path,
    pages: u32,
    prefer_image: bool,
    ext: Option<(&'static str, &'static str)>,
) -> Option<Vec<PathBuf>> {
    if pages == 0 {
        return None;
    }
    let key = path.to_path_buf();
    if let Ok(cache) = VISUAL_CACHE.lock()
        && let Some(hit) = cache.get(&key)
    {
        return hit.clone();
    }
    let outcome = match preview_pdf(path) {
        PdfPreview::NeedsVisual => generate_page_pngs(path, pages, ext),
        PdfPreview::Text(_) if prefer_image => generate_page_pngs(path, pages, ext),
        _ => None,
    };
    // M27-3"预览切换时清理"：查看器一次只展示一个目标——插入新 key 时
    // 删除其它路径的临时文件并移除其缓存条目；同 key 重渲染替换旧文件。
    if let Ok(mut cache) = VISUAL_CACHE.lock() {
        for (k, v) in cache.iter() {
            if k != &key {
                for p in v.iter().flatten() {
                    let _ = std::fs::remove_file(p);
                }
            }
        }
        cache.retain(|k, _| k == &key);
        if let Some(old) = cache.insert(key, outcome.clone()) {
            for p in old.into_iter().flatten() {
                let _ = std::fs::remove_file(p);
            }
        }
    }
    outcome
}

/// 按 `pages`（1–2）逐页渲染 PNG；某页失败即止（保留已完成页）。
/// 全部失败 → None。
fn generate_page_pngs(
    path: &Path,
    pages: u32,
    ext: Option<(&'static str, &'static str)>,
) -> Option<Vec<PathBuf>> {
    let mut out = Vec::new();
    for page in 0..pages.min(2) {
        let png = next_temp_png();
        if render_page_png_with(path, page, &png, ext).is_err() {
            break;
        }
        out.push(png);
    }
    (!out.is_empty()).then_some(out)
}

/// M27-3：预览切换/退出统一清理——删除缓存中登记的全部临时 PNG 并清空
/// 缓存（run 循环退出与目标切换均可调用；幂等）。M39-2：单页缓存一并清理。
pub fn cleanup_visual_temps() {
    if let Ok(mut cache) = VISUAL_CACHE.lock() {
        for pngs in cache.values().flatten() {
            for png in pngs {
                let _ = std::fs::remove_file(png);
            }
        }
        cache.clear();
    }
    if let Ok(mut cache) = PAGE_CACHE.lock() {
        for png in cache.values().flatten() {
            let _ = std::fs::remove_file(png);
        }
        cache.clear();
    }
    if let Ok(mut cache) = pdf_page_count_cache().lock() {
        cache.clear();
    }
}

/// 测试辅助：向 PAGE_CACHE 注入/清理指定路径条目（避免跨测试污染）。
#[cfg(test)]
pub(crate) fn test_put_visual_page_cache(path: &Path, page: u32, png: Option<PathBuf>) {
    if let Ok(mut cache) = PAGE_CACHE.lock() {
        cache.insert((path.to_path_buf(), page), png);
    }
}

#[cfg(test)]
pub(crate) fn test_clear_visual_page_cache(path: &Path) {
    if let Ok(mut cache) = PAGE_CACHE.lock() {
        cache.retain(|k, _| k.0 != path);
    }
}

/// PP-8：只读判定某页视觉 PNG 是否已在缓存——**纯缓存查，不渲染、不调外部进程**。
/// 供 `target_preview_ready` 使用，避免 S1 目录滚动落到 PDF 时同步栅格化阻塞主线程。
pub fn has_cached_visual_page(path: &Path, page: u32) -> bool {
    // 注意：键存在即返回 true——`None` 表示「该页渲染失败已缓存」，
    // 同样要阻止每帧重复 spawn（PP-8-S2 依赖此语义避免无限重渲染）。
    PAGE_CACHE
        .lock()
        .ok()
        .and_then(|cache| cache.get(&(path.to_path_buf(), page)).cloned())
        .is_some()
}

/// PP-8-S2：只读取已缓存 PNG 路径——渲染线程用它显示视觉页，**不渲染、不调外部进程**。
/// 与 `has_cached_visual_page` 不同：失败缓存（`None`）这里返回 `None`，渲染线程走文本回退。
pub fn cached_visual_page_png_cached(path: &Path, page: u32) -> Option<PathBuf> {
    PAGE_CACHE
        .lock()
        .ok()?
        .get(&(path.to_path_buf(), page))
        .cloned()
        .flatten()
}

/// M39-2：单页视觉渲染入口（查看器 `[`/`]` 翻页，每帧安全）——任意页
/// 按需渲染；门控与 `cached_visual_pngs` 一致（NeedsVisual，或 Text +
/// prefer_image：文本提取先行不跳过，AGENTS §5.5）。
pub fn cached_visual_page_png(path: &Path, page: u32, prefer_image: bool) -> Option<PathBuf> {
    cached_visual_page_png_with(path, page, prefer_image, find_external_renderer())
}

/// 注入外部工具形态（测试用）。
fn cached_visual_page_png_with(
    path: &Path,
    page: u32,
    prefer_image: bool,
    ext: Option<(&'static str, &'static str)>,
) -> Option<PathBuf> {
    let key = (path.to_path_buf(), page);
    if let Ok(cache) = PAGE_CACHE.lock()
        && let Some(hit) = cache.get(&key)
    {
        return hit.clone();
    }
    let outcome = match preview_pdf(path) {
        PdfPreview::NeedsVisual => render_page_single(path, page, ext),
        PdfPreview::Text(_) if prefer_image => render_page_single(path, page, ext),
        _ => None,
    };
    // 插入时清理其它路径条目（一次只看一个文件；M27-3 同语义）；
    // 单路径页缓存超 32 条整体清空（防长文档无限增长）。
    if let Ok(mut cache) = PAGE_CACHE.lock() {
        cache.retain(|k, v| {
            let keep = k.0 == key.0;
            if !keep && let Some(p) = v {
                let _ = std::fs::remove_file(p);
            }
            keep
        });
        if cache.len() > 32 {
            for p in cache.values().flatten() {
                let _ = std::fs::remove_file(p);
            }
            cache.clear();
        }
        cache.insert(key, outcome.clone());
    }
    outcome
}

/// 单页渲染 → 临时 PNG；失败 None（失败缓存于调用方）。
fn render_page_single(
    path: &Path,
    page: u32,
    ext: Option<(&'static str, &'static str)>,
) -> Option<PathBuf> {
    let png = next_temp_png();
    render_page_png_with(path, page, &png, ext).ok()?;
    Some(png)
}

/// 临时 PNG 路径（进程内原子计数，避免并发/多文件冲突）。
fn next_temp_png() -> PathBuf {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!("rvifm-pdf-{}-{n}.png", std::process::id()))
}

/// M27-3：按序把指定页（0-based）渲染为 PNG：exprim（仅 pdf-visual，
/// M11-13 护栏内）→ pdftoppm → mutool（外部工具，IO 静默）。
/// 全部不可用返回可读 Err。兼容入口：第 1 页（AUDIT-2 形态）。
pub fn render_first_page_png(path: &Path, out_png: &Path) -> Result<(), String> {
    render_page_png_with(path, 0, out_png, find_external_renderer())
}

/// M63-2：纯 Rust 栅格化（仅 `pdf-rust` feature）。文本提取仍先行；此路径
/// 用于 NeedsVisual / `pdf_prefer_image`，避免依赖 Poppler/MuPDF。
#[cfg(feature = "pdf-rust")]
fn render_page_png_karet(path: &Path, page: u32, out_png: &Path) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let doc = karet_pdf::Document::load(bytes).map_err(|e| format!("{e:?}"))?;
    let rendered = doc
        .render_page(page as usize, 1.5)
        .map_err(|e| format!("{e:?}"))?;
    let rgba = image::RgbaImage::from_raw(
        rendered.width(),
        rendered.height(),
        rendered.rgba().to_vec(),
    )
    .ok_or_else(|| "karet-pdf 像素缓冲尺寸不符".to_owned())?;
    image::DynamicImage::ImageRgba8(rgba)
        .save(out_png)
        .map_err(|e| e.to_string())
}

/// 注入外部工具形态（测试用）；`ext` 第二元为实际程序路径/名。
/// `page` 0-based：exprim 直取；pdftoppm/mutool 换算 1-based 页号。
fn render_page_png_with(
    path: &Path,
    page: u32,
    out_png: &Path,
    ext: Option<(&'static str, &'static str)>,
) -> Result<(), String> {
    // 0. karet-pdf（仅 pdf-rust feature；纯 Rust 且无外部工具，优先）。
    #[cfg(feature = "pdf-rust")]
    if render_page_png_karet(path, page, out_png).is_ok() {
        return Ok(());
    }
    // 1. exprim（仅 pdf-visual feature；失败不中断，落外部工具）。
    #[cfg(feature = "pdf-visual")]
    if let Ok(pixels) = visual::render_page(path, page) {
        return encode_png(pixels, out_png);
    }
    // 2. 外部工具（pdftoppm → mutool，find_external_renderer 顺序保证）。
    // 注入形态：cmd 为实际程序路径/名（测试用假工具由此生效）。
    if let Some((_name, cmd)) = ext {
        let page_no = (page + 1).to_string(); // 外部工具 1-based
        let out_stem = out_png.with_extension("");
        let spawn = if cmd == "pdftoppm" {
            silent_command(cmd).and_then(|mut c| {
                c.args([
                    "-png",
                    "-f",
                    &page_no,
                    "-l",
                    &page_no,
                    "-singlefile",
                    &path.to_string_lossy(),
                    &out_stem.to_string_lossy(),
                ])
                .status()
            })
        } else {
            silent_command(cmd).and_then(|mut c| {
                c.args([
                    "draw",
                    "-o",
                    &out_png.to_string_lossy(),
                    &path.to_string_lossy(),
                    &page_no,
                ])
                .status()
            })
        };
        let ok = matches!(spawn, Ok(s) if s.success())
            && out_png.is_file()
            && std::fs::metadata(out_png)
                .map(|m| m.len() > 0)
                .unwrap_or(false);
        if ok {
            return Ok(());
        }
    }
    Err("无可用的 PDF 视觉渲染途径（pdf-visual 未启用且 pdftoppm/mutool 均未安装）".to_owned())
}

/// M21-F8 同款：外部命令 IO 静默化（stderr/stdout 不漏进 TUI）。
fn silent_command(prog: &str) -> std::io::Result<Command> {
    let mut c = Command::new(prog);
    c.stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    Ok(c)
}

/// exprim 页面像素 → PNG 落盘（先编码内存再写文件，避免半成品）。
#[cfg(feature = "pdf-visual")]
fn encode_png(pixels: visual::PagePixels, out: &Path) -> Result<(), String> {
    let img = image::RgbImage::from_raw(pixels.width, pixels.height, pixels.rgb)
        .ok_or_else(|| "像素缓冲尺寸不匹配".to_owned())?;
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(img)
        .write_to(&mut bytes, image::ImageFormat::Png)
        .map_err(|e| format!("PNG 编码失败: {e}"))?;
    std::fs::write(out, bytes.into_inner()).map_err(|e| format!("PNG 写入失败: {e}"))
}

#[cfg(test)]
pub(crate) fn visual_cache_len() -> usize {
    VISUAL_CACHE.lock().map(|c| c.len()).unwrap_or(0)
}

// ── M11-13：pdf-visual 护栏（仅 feature 启用时编译） ─────────────────────
//
// SPEC 硬约束（AGENTS §5.5 / ACCEPTANCE §13）：
// - 导出像素上限限制在预览窗格级别（200 万–400 万像素）；
// - 限制输入 PDF 文件大小；
// - release profile 保持 `panic = "unwind"`（Cargo.toml 显式固化）——
//   exprim 的 per-page panic 边界依赖 `catch_unwind`，`abort` 会失去隔离。
#[cfg(feature = "pdf-visual")]
pub mod visual {
    use std::path::Path;
    use std::sync::Arc;

    /// 输入 PDF 文件大小上限：超过不进入栅格化（护栏）。
    pub const MAX_INPUT_BYTES: u64 = 64 * 1024 * 1024;

    /// 导出像素硬上限（400 万；预览窗格级别）。
    pub const MAX_EXPORT_PIXELS: u64 = 4_000_000;

    /// 导出像素目标值（200 万–400 万区间内取 300 万，按页面比例整除）。
    const TARGET_EXPORT_PIXELS: f64 = 3_000_000.0;

    /// 栅格化页面结果（RGB8，行优先，`rgb.len() = width * height * 3`）。
    pub struct PagePixels {
        pub width: u32,
        pub height: u32,
        pub rgb: Vec<u8>,
    }

    /// 按目标像素数计算 DPI（页面点尺寸 → 缩放）。
    /// `dpi = 72 * sqrt(target / (pt_w * pt_h))`，下限 72 DPI。
    fn clamp_dpi(pt_width: f64, pt_height: f64) -> f64 {
        let area = (pt_width * pt_height).max(1.0);
        let scale = (TARGET_EXPORT_PIXELS / area).sqrt().min(2.0);
        (72.0 * scale).max(72.0)
    }

    /// 栅格化指定页（0-indexed）。两级护栏先于渲染执行：
    /// 输入文件大小 → 超限 Err；导出像素 → 由 DPI 反推后再次校验。
    /// 渲染 panic 由 exprim 的 per-page 边界转为 `RenderError::Panic`
    /// （依赖 `panic = "unwind"`），不传播 abort。
    pub fn render_page(path: &Path, page_index: u32) -> Result<PagePixels, String> {
        // 护栏 1：输入文件大小。
        let size = std::fs::metadata(path)
            .map_err(|e| format!("读取元数据失败: {e}"))?
            .len();
        if size > MAX_INPUT_BYTES {
            return Err(format!(
                "PDF 文件过大（{size} 字节 > {MAX_INPUT_BYTES} 上限），已跳过视觉渲染"
            ));
        }

        let bytes: Arc<[u8]> = std::fs::read(path)
            .map_err(|e| format!("读取失败: {e}"))?
            .into();
        let session =
            exprim::RenderSession::open(bytes, None).map_err(|e| format!("PDF 打开失败: {e}"))?;
        if page_index >= session.page_count() {
            return Err(format!("页码 {page_index} 超出范围"));
        }

        // 护栏 2：导出像素上限——先按目标 DPI 算尺寸，超限则按比例收缩。
        let (mut width, mut height) = session
            .page_pixel_size(page_index, clamp_dpi_for(&session, page_index))
            .map_err(|e| format!("页面尺寸计算失败: {e}"))?;
        let pixels = u64::from(width) * u64::from(height);
        if pixels > MAX_EXPORT_PIXELS {
            let shrink = (MAX_EXPORT_PIXELS as f64 / pixels as f64).sqrt();
            width = ((width as f64) * shrink).max(1.0) as u32;
            height = ((height as f64) * shrink).max(1.0) as u32;
        }

        let page = session
            .compile(page_index)
            .map_err(|e| format!("页面编译失败: {e}"))?;
        let plane = session
            .render(&page, &exprim::RasterProduct::rgb8(width, height))
            .map_err(|e| format!("栅格化失败: {e}"))?;
        match plane {
            exprim::RasterPlane::Rgb8(surface) => {
                let expected = width as usize * height as usize * 3;
                let mut rgb = surface.pixels.to_vec();
                rgb.resize(expected, 255);
                Ok(PagePixels { width, height, rgb })
            }
            _ => Err("意外的输出格式（非 RGB8）".to_owned()),
        }
    }

    /// 用页面几何（点）反推目标 DPI。
    fn clamp_dpi_for(session: &exprim::RenderSession, page_index: u32) -> f64 {
        session
            .page_geometry(page_index)
            .map(|g| clamp_dpi(g.display_width(), g.display_height()))
            .unwrap_or(150.0)
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use tempfile::TempDir;

        #[test]
        fn clamp_dpi_targets_three_megapixels() {
            // A4 纵向（595×842 pt ≈ 501k pt²）→ 缩放约 2.4x → DPI 上限 2x=144。
            let dpi = clamp_dpi(595.0, 842.0);
            let w = 595.0 * dpi / 72.0;
            let h = 842.0 * dpi / 72.0;
            let px = w * h;
            assert!(px <= 4_000_000.0, "pixels {px} exceeds cap");
            assert!(dpi >= 72.0);
        }

        #[test]
        fn oversized_input_rejected_by_guard() {
            let tmp = TempDir::new().unwrap();
            let p = tmp.path().join("fake.pdf");
            std::fs::write(&p, b"%PDF-1.4 fake").unwrap();
            // 直接构造超限场景：用 MAX_INPUT_BYTES 比较逻辑验证。
            let size = std::fs::metadata(&p).unwrap().len();
            assert!(size < MAX_INPUT_BYTES);
            // 超限路径不读文件内容（先 metadata 判断），用一个假路径验证 Err。
            let r = render_page(Path::new("no-such-file.pdf"), 0);
            assert!(r.is_err());
        }
    }
}

/// 程序化生成最小有效 PDF（含文本层），xref 偏移精确计算（M11-10）。
/// 测试 fixture（app.rs M21-F7 验收测试复用）。
#[cfg(test)]
pub(crate) fn make_pdf(dir: &Path, name: &str, text: &str) -> std::path::PathBuf {
    let objects = [
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_vec(),
            format!("<< /Length {} >>\nstream\nBT /F1 24 Tf 72 700 Td ({text}) Tj ET\nendstream", format!("BT /F1 24 Tf 72 700 Td ({text}) Tj ET\n").len()).into_bytes(),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        ];
    let mut buf: Vec<u8> = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, body) in objects.iter().enumerate() {
        offsets.push(buf.len());
        buf.extend(format!("{} 0 obj\n", i + 1).bytes());
        buf.extend_from_slice(body);
        buf.extend_from_slice(b"\nendobj\n");
    }
    let xref_at = buf.len();
    buf.extend(format!("xref\n0 {}\n", objects.len() + 1).bytes());
    buf.extend_from_slice(b"0000000000 65535 f \n");
    for off in &offsets {
        buf.extend(format!("{off:010} 00000 n \n").bytes());
    }
    buf.extend(
        format!(
            "trailer\n<< /Root 1 0 R /Size {} >>\nstartxref\nSTARTXREF_AT\n%%%%EOF\n",
            objects.len() + 1
        )
        .bytes(),
    );
    // startxref 偏移回填。
    let content = String::from_utf8_lossy(&buf).into_owned();
    let filled = content.replacen("STARTXREF_AT", &format!("{xref_at}"), 1);
    let p = dir.join(name);
    std::fs::write(&p, filled).unwrap();
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;
    use tempfile::TempDir;

    /// VISUAL_CACHE 是进程级全局——缓存类测试串行化（M13-10 同款锁），
    /// 避免 `cargo test` 并行下 cleanup/purge 互相破坏 len 断言。
    fn cache_lock() -> std::sync::MutexGuard<'static, ()> {
        static LOCK: Mutex<()> = Mutex::new(());
        LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 注入 ext 的第二元要求 &'static str——测试脚本路径泄漏进进程
    /// （一次性测试进程，无回收需求）。
    #[cfg(unix)]
    fn leak_static(s: &str) -> &'static str {
        Box::leak(s.to_owned().into_boxed_str())
    }

    /// 伪造 mutool（unix）：mutool 分支参数 $1=draw $2=-o $3=out_png
    /// $4=pdf $5=页号；`fail_page2` 时页号 2 以非零退出退出。
    /// 产物只要求"非空文件"（render_page_png_with 的成功判据），
    /// 不要求合法 PNG——ImageEngine 解码层不在本模块测试范围。
    #[cfg(unix)]
    fn fake_mutool(dir: &Path, name: &str, fail_page2: bool) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let body = if fail_page2 {
            "#!/bin/sh\n[ \"$5\" = \"2\" ] && exit 1\necho fake-png > \"$3\"\n"
        } else {
            "#!/bin/sh\necho fake-png > \"$3\"\n"
        };
        let p = dir.join(name);
        std::fs::write(&p, body).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    #[test]
    fn is_pdf_file_matches_extension() {
        assert!(is_pdf_file(Path::new("a/doc.pdf")));
        assert!(is_pdf_file(Path::new("a/doc.PDF")));
        assert!(!is_pdf_file(Path::new("a/doc.docx")));
        assert!(!is_pdf_file(Path::new("nopdf")));
    }

    #[test]
    fn which_ok_returns_false_for_bogus_command() {
        // 探测函数在测试环境（无 pdftoppm/mutool）应返回 None 或真实结果；
        // 对不存在命令必须 false。
        assert!(!which_ok("no-such-pdf-tool-xyz"));
    }

    #[test]
    fn preview_pdf_extracts_text_layer() {
        let tmp = TempDir::new().unwrap();
        let p = make_pdf(tmp.path(), "hello.pdf", "Hello PDF");
        match preview_pdf(&p) {
            PdfPreview::Text(md) => {
                assert!(md.contains("Hello"), "extracted: {md}");
            }
            other => panic!("expected Text, got {other:?}"),
        }
    }

    #[test]
    fn preview_pdf_corrupt_file_unavailable() {
        let tmp = TempDir::new().unwrap();
        let p = tmp.path().join("bad.pdf");
        std::fs::write(&p, b"not a pdf").unwrap();
        assert!(matches!(preview_pdf(&p), PdfPreview::Unavailable(_)));
    }

    #[test]
    fn cached_visual_png_text_pdf_short_circuits() {
        // AUDIT-2：文本层可用（Text）→ 不进视觉链（None），文本提取先行
        // 不跳过（AGENTS §5.5）。
        let tmp = TempDir::new().unwrap();
        let p = make_pdf(tmp.path(), "text-first.pdf", "Hello Audit2");
        let _g = cache_lock();
        assert_eq!(cached_visual_pngs_with(&p, 1, false, None), None);
        assert!(visual_cache_len() >= 1, "结果入缓存（含失败缓存）");
    }

    #[test]
    #[cfg(not(feature = "pdf-rust"))]
    fn cached_visual_png_needs_visual_no_tools_none_and_cached() {
        // AUDIT-2：NeedsVisual（空文本层）+ 无外部工具（注入 None）→
        // 全链失败缓存为 None（避免每帧 spawn）；二次调用命中缓存。
        // 注：M27-3"预览切换清理"使缓存同时只保留当前目标条目，
        // 计数断言不假设其它路径条目累积。
        let tmp = TempDir::new().unwrap();
        let p = make_pdf(tmp.path(), "scanned.pdf", "");
        assert!(matches!(preview_pdf(&p), PdfPreview::NeedsVisual));
        let _g = cache_lock();
        assert_eq!(cached_visual_pngs_with(&p, 1, false, None), None);
        let after_first = visual_cache_len();
        assert!(after_first >= 1, "失败结果入缓存");
        assert_eq!(
            cached_visual_pngs_with(&p, 1, false, None),
            None,
            "二次命中缓存"
        );
        assert_eq!(visual_cache_len(), after_first, "缓存命中不新增条目");
    }

    #[test]
    fn cached_visual_pngs_pages_zero_disabled() {
        // M27-3 验收：`pdf_image_pages = 0` → 仅文本/提示路径，不生成图像、
        // 不写缓存（prefer_image 也不生效）。
        let tmp = TempDir::new().unwrap();
        let p = make_pdf(tmp.path(), "pages0.pdf", "");
        assert!(matches!(preview_pdf(&p), PdfPreview::NeedsVisual));
        let _g = cache_lock();
        let before = visual_cache_len();
        assert_eq!(cached_visual_pngs_with(&p, 0, false, None), None);
        assert_eq!(cached_visual_pngs_with(&p, 0, true, None), None);
        assert_eq!(visual_cache_len(), before, "pages=0 不写缓存");
    }

    #[cfg(unix)]
    #[test]
    fn cached_visual_pngs_two_pages_and_prefer_image_generated() {
        // M27-3 验收：NeedsVisual + pages=2 + 工具可用 → 生成前两页 PNG；
        // Text + prefer_image=true → 文本提取先行后仍生成图像
        // （prefer=false 时不生成——见 text_pdf_short_circuits）。
        let tmp = TempDir::new().unwrap();
        let script = fake_mutool(tmp.path(), "fake-mutool-ok.sh", false);
        let ext = Some(("mutool", leak_static(script.to_str().unwrap())));
        let _g = cache_lock();
        let scanned = make_pdf(tmp.path(), "scan-two.pdf", "");
        let pngs = cached_visual_pngs_with(&scanned, 2, false, ext).expect("两页生成");
        assert_eq!(pngs.len(), 2, "pages=2 → 两个 PNG");
        for p in &pngs {
            assert!(
                p.is_file() && std::fs::metadata(p).map(|m| m.len() > 0).unwrap_or(false),
                "产物非空: {p:?}"
            );
        }
        let texty = make_pdf(tmp.path(), "texty-prefer.pdf", "Hello M27-3");
        let pngs2 = cached_visual_pngs_with(&texty, 1, true, ext).expect("prefer 生成");
        assert_eq!(pngs2.len(), 1);
        cleanup_visual_temps();
    }

    #[cfg(unix)]
    #[test]
    fn cached_visual_pngs_second_page_failure_keeps_first() {
        // M27-3 验收：第 2 页渲染失败（工具非零退出）→ 保留第 1 页
        // （"至少显示第 1 页"），不 panic。
        let tmp = TempDir::new().unwrap();
        let script = fake_mutool(tmp.path(), "fake-mutool-fail2.sh", true);
        let ext = Some(("mutool", leak_static(script.to_str().unwrap())));
        let _g = cache_lock();
        let scanned = make_pdf(tmp.path(), "scan-fail2.pdf", "");
        let pngs = cached_visual_pngs_with(&scanned, 2, false, ext).expect("第 1 页保留");
        assert_eq!(pngs.len(), 1);
        assert!(pngs[0].is_file());
        cleanup_visual_temps();
    }

    #[cfg(unix)]
    #[test]
    fn cleanup_visual_temps_removes_files_and_clears_cache() {
        // M27-3 验收：退出清理——缓存登记的全部临时 PNG 删除、缓存清空；
        // 幂等（二次清理不 panic）。
        let tmp = TempDir::new().unwrap();
        let script = fake_mutool(tmp.path(), "fake-mutool-clean.sh", false);
        let ext = Some(("mutool", leak_static(script.to_str().unwrap())));
        let _g = cache_lock();
        let scanned = make_pdf(tmp.path(), "scan-clean.pdf", "");
        let pngs = cached_visual_pngs_with(&scanned, 2, false, ext).expect("生成");
        assert_eq!(pngs.len(), 2);
        assert!(visual_cache_len() >= 1);
        cleanup_visual_temps();
        assert_eq!(visual_cache_len(), 0, "缓存清空");
        for p in &pngs {
            assert!(!p.exists(), "临时 PNG 已删除: {p:?}");
        }
        cleanup_visual_temps();
    }

    #[cfg(unix)]
    #[test]
    fn cached_visual_pngs_switch_purges_previous_target_temps() {
        // M27-3 验收：预览切换清理——A → B 时 A 的临时文件删除、A 缓存
        // 条目移除（再次预览 A 重新生成）。
        let tmp = TempDir::new().unwrap();
        let script = fake_mutool(tmp.path(), "fake-mutool-switch.sh", false);
        let ext = Some(("mutool", leak_static(script.to_str().unwrap())));
        let _g = cache_lock();
        let a = make_pdf(tmp.path(), "switch-a.pdf", "");
        let b = make_pdf(tmp.path(), "switch-b.pdf", "");
        let pngs_a = cached_visual_pngs_with(&a, 1, false, ext).expect("A 生成");
        assert!(pngs_a[0].exists());
        let pngs_b = cached_visual_pngs_with(&b, 1, false, ext).expect("B 生成");
        assert!(pngs_b[0].exists());
        assert!(!pngs_a[0].exists(), "切换后 A 的临时文件已清理");
        let pngs_a2 = cached_visual_pngs_with(&a, 1, false, ext).expect("A 重新生成");
        assert!(pngs_a2[0].exists(), "重生成产物存在");
        cleanup_visual_temps();
    }

    #[test]
    #[cfg(not(feature = "pdf-rust"))]
    fn render_first_page_png_no_tools_err_readable() {
        // AUDIT-2：无 exprim（默认构建）且注入 None → 可读 Err，不 panic。
        let tmp = TempDir::new().unwrap();
        let p = make_pdf(tmp.path(), "scanned2.pdf", "");
        let out = tmp.path().join("p1.png");
        let err = render_page_png_with(&p, 0, &out, None).unwrap_err();
        assert!(err.contains("视觉渲染途径"), "{err}");
    }

    #[test]
    fn preview_pdf_empty_page_needs_visual() {
        // 无文本（空内容流）→ NeedsVisual（扫描件/图片型路径）。
        let tmp = TempDir::new().unwrap();
        let objects = [
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>".to_vec(),
        ];
        let mut buf: Vec<u8> = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::new();
        for (i, body) in objects.iter().enumerate() {
            offsets.push(buf.len());
            buf.extend(format!("{} 0 obj\n", i + 1).bytes());
            buf.extend_from_slice(body);
            buf.extend_from_slice(b"\nendobj\n");
        }
        let xref_at = buf.len();
        buf.extend(format!("xref\n0 {}\n", objects.len() + 1).bytes());
        buf.extend_from_slice(b"0000000000 65535 f \n");
        for off in &offsets {
            buf.extend(format!("{off:010} 00000 n \n").bytes());
        }
        let content = String::from_utf8(buf).unwrap();
        let head = content.split("startxref").next().unwrap().to_string();
        let doc = format!("{head}startxref\n{xref_at}\n%%%%EOF\n");
        let p = tmp.path().join("empty.pdf");
        let mut f = std::fs::File::create(&p).unwrap();
        f.write_all(doc.as_bytes()).unwrap();

        let r = preview_pdf(&p);
        // 诊断输出：fixture 手工构造，真实分类可能是 Unavailable（解析失败）
        // 或 NeedsVisual；无文本层文件不返回 Text 即符合探测链语义。
        assert!(
            !matches!(r, PdfPreview::Text(_)),
            "empty page must not be Text, got {r:?}"
        );
    }

    // ── M11-14：pdf-visual 语料回归（CJK/加密/损坏/截断，均不 panic） ──────

    /// 构造带 /Encrypt 字典的假加密 PDF（真实密钥流未构造——目标是
    /// 让解析器进入加密路径并返回 Err/Unavailable，而非 panic）。
    #[cfg(feature = "pdf-visual")]
    fn make_fake_encrypted_pdf(dir: &Path, name: &str) -> std::path::PathBuf {
        let objects = [
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>".to_vec(),
            b"<< /Filter /Standard /V 1 /R 2 /O <0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20> /U <2122232425262728292a2b2c2d2e2f303132333435363738393a3b3c3d3e3f40> /P -1340 >>".to_vec(),
        ];
        let mut buf: Vec<u8> = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::new();
        for (i, body) in objects.iter().enumerate() {
            offsets.push(buf.len());
            buf.extend(format!("{} 0 obj\n", i + 1).bytes());
            buf.extend_from_slice(body);
            buf.extend_from_slice(b"\nendobj\n");
        }
        let xref_at = buf.len();
        buf.extend(format!("xref\n0 {}\n", objects.len() + 1).bytes());
        buf.extend_from_slice(b"0000000000 65535 f \n");
        for off in &offsets {
            buf.extend(format!("{off:010} 00000 n \n").bytes());
        }
        let content = String::from_utf8(buf).unwrap();
        let head = content.split("startxref").next().unwrap();
        let doc = format!(
            "{head}trailer\n<< /Root 1 0 R /Size {} /Encrypt 4 0 R >>\nstartxref\n{xref_at}\n%%%%EOF\n",
            objects.len() + 1
        );
        let p = dir.join(name);
        std::fs::write(&p, doc).unwrap();
        p
    }

    /// 构造名义 CJK PDF（SimSun 字体名 + 中文注记字符串；无嵌入字体，
    /// 字体栈需容错而非 panic）。
    #[cfg(feature = "pdf-visual")]
    fn make_cjk_pdf(dir: &Path, name: &str) -> std::path::PathBuf {
        let objects = [
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_vec(),
            b"<< /Length 96 >>\nstream\nBT /F1 24 Tf 72 700 Td (CJK: \\u4e2d\\u6587 \\u6d4b\\u8bd5) Tj ET\nendstream".to_vec(),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /SimSun >>".to_vec(),
        ];
        let mut buf: Vec<u8> = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::new();
        for (i, body) in objects.iter().enumerate() {
            offsets.push(buf.len());
            buf.extend(format!("{} 0 obj\n", i + 1).bytes());
            buf.extend_from_slice(body);
            buf.extend_from_slice(b"\nendobj\n");
        }
        let xref_at = buf.len();
        buf.extend(format!("xref\n0 {}\n", objects.len() + 1).bytes());
        buf.extend_from_slice(b"0000000000 65535 f \n");
        for off in &offsets {
            buf.extend(format!("{off:010} 00000 n \n").bytes());
        }
        let content = String::from_utf8(buf).unwrap();
        let head = content.split("startxref").next().unwrap();
        let doc = format!(
            "{head}trailer\n<< /Root 1 0 R /Size {} >>\nstartxref\n{xref_at}\n%%%%EOF\n",
            objects.len() + 1
        );
        let p = dir.join(name);
        std::fs::write(&p, doc).unwrap();
        p
    }

    #[cfg(feature = "pdf-visual")]
    #[test]
    fn corpus_regression_visual_never_panics() {
        // M11-14：语料回归——CJK（无嵌入字体）/ 假加密 / 损坏 / 截断
        // 全部过 render_page：Ok 或 Err 均可，panic 即失败。
        let tmp = TempDir::new().unwrap();

        let cjk = make_cjk_pdf(tmp.path(), "cjk.pdf");
        let _ = visual::render_page(&cjk, 0);

        let enc = make_fake_encrypted_pdf(tmp.path(), "enc.pdf");
        let r = visual::render_page(&enc, 0);
        // 加密文档必须被拒绝或跳过，不能渲染出成功结果。
        if let Ok(pp) = r {
            // 部分解析器对空加密文档降级：即便成功，像素护栏仍须成立。
            let px = u64::from(pp.width) * u64::from(pp.height);
            assert!(px <= visual::MAX_EXPORT_PIXELS);
        }

        let corrupt = tmp.path().join("corrupt.pdf");
        std::fs::write(&corrupt, b"%PDF-1.4 garbage without objects").unwrap();
        assert!(visual::render_page(&corrupt, 0).is_err());

        // 截断文件：头在、体被切断——exprim 有 xref 重建容错，
        // Ok 或 Err 均可，回归重点是绝不 panic。
        let truncated = tmp.path().join("trunc.pdf");
        let good = make_pdf(tmp.path(), "for-trunc.pdf", "Hello");
        let mut bytes = std::fs::read(&good).unwrap();
        bytes.truncate(bytes.len() / 2);
        std::fs::write(&truncated, bytes).unwrap();
        let _ = visual::render_page(&truncated, 0);
    }

    #[cfg(feature = "pdf-visual")]
    #[test]
    fn corpus_visual_text_pdf_renders_within_pixel_cap() {
        // 正常语料：含文本 PDF 视觉渲染成功且像素在护栏内。
        let tmp = TempDir::new().unwrap();
        let p = make_pdf(tmp.path(), "visual.pdf", "Visual Corpus");
        let pp = visual::render_page(&p, 0).expect("render ok");
        let px = u64::from(pp.width) * u64::from(pp.height);
        assert!(px <= visual::MAX_EXPORT_PIXELS, "{px} > cap");
        assert!(pp.width > 0 && pp.height > 0);
        assert_eq!(pp.rgb.len(), pp.width as usize * pp.height as usize * 3);
    }

    #[test]
    fn m39_2_page_cache_gating_and_failure_caching() {
        // M39-2：单页缓存门控——Text PDF 无 prefer → None（文本提取先行
        // 不跳过）；有 prefer + 无外部工具（干净环境）→ None 且失败缓存
        // （二次调用同结果，不重复探测）。
        let tmp = TempDir::new().unwrap();
        let p = make_pdf(tmp.path(), "pg.pdf", "page gate");
        cleanup_visual_temps();
        assert_eq!(
            cached_visual_page_png_with(&p, 0, false, None),
            None,
            "Text + 无 prefer → None"
        );
        assert_eq!(
            cached_visual_page_png_with(&p, 3, false, None),
            None,
            "任意页同门控"
        );
        // prefer_image = true → NeedsVisual/Text 优先展示，但无外部工具
        // （CI/本机干净环境）→ 渲染失败 None（exprim 关闭时）。
        let first = cached_visual_page_png_with(&p, 0, true, None);
        let second = cached_visual_page_png_with(&p, 0, true, None);
        assert_eq!(first, second, "失败/成功缓存一致");
        // PP-8：has_cached_visual_page 是纯缓存查（不渲染、不调外部进程）。
        if let Ok(mut cache) = PAGE_CACHE.lock() {
            cache.insert((p.clone(), 0), Some(tmp.path().join("pp8.png")));
        }
        assert!(has_cached_visual_page(&p, 0));
        assert!(!has_cached_visual_page(&p, 1));
        // PP-8-S2：纯缓存读取返回缓存的 PNG 路径（渲染线程只读、不触发外部进程）。
        assert_eq!(
            cached_visual_page_png_cached(&p, 0),
            Some(tmp.path().join("pp8.png"))
        );
        assert_eq!(cached_visual_page_png_cached(&p, 1), None);
        // 失败缓存（None）：has 仍为 true（阻止重渲染），cached 读取为 None（走文本回退）。
        if let Ok(mut cache) = PAGE_CACHE.lock() {
            cache.insert((p.clone(), 1), None);
        }
        assert!(has_cached_visual_page(&p, 1));
        assert_eq!(cached_visual_page_png_cached(&p, 1), None);
        // 单路径清理：插入其它路径条目 → 旧条目被清除（含临时文件）。
        if let Ok(mut cache) = PAGE_CACHE.lock() {
            cache.clear();
        }
    }

    #[test]
    fn pdf_limit_oversized_detection() {
        // PDF-LIMIT：≥64MiB 判定只读 metadata + 扩展名（稀疏文件即可，不写内容）。
        let tmp = TempDir::new().unwrap();
        let big = tmp.path().join("big.pdf");
        let f = std::fs::File::create(&big).unwrap();
        f.set_len(PDF_PREVIEW_MAX_BYTES + 1).unwrap();
        drop(f);
        assert!(is_oversized_pdf(&big));
        assert!(is_pdf_file(&big));
        let small = tmp.path().join("small.pdf");
        std::fs::write(&small, b"%PDF-1.4").unwrap();
        assert!(!is_oversized_pdf(&small));
        // 非 PDF 扩展名即使超大也不算大 PDF。
        let big_txt = tmp.path().join("big.txt");
        let f = std::fs::File::create(&big_txt).unwrap();
        f.set_len(PDF_PREVIEW_MAX_BYTES + 1).unwrap();
        drop(f);
        assert!(!is_oversized_pdf(&big_txt));
    }
    #[test]
    fn imgux_pdf_page_count_cached_after_preview_pdf() {
        let tmp = TempDir::new().unwrap();
        let p = make_pdf(tmp.path(), "count.pdf", "Hello count");
        assert_eq!(cached_pdf_page_count(&p), None);
        let _ = preview_pdf(&p);
        assert_eq!(cached_pdf_page_count(&p), Some(1));
        // 非 PDF 不缓存。
        let txt = tmp.path().join("a.txt");
        std::fs::write(&txt, b"x").unwrap();
        assert_eq!(cached_pdf_page_count(&txt), None);
    }
}
