//! IDX：流式压缩归档（tar.gz / tar.xz / tar.zst / deb 成员）的「索引 + 检查点」
//! 后端（iluvatar 0.7，default-features=false + gzip/xz/zstandard，无 C binding）
//! 与 ISO 9660 后端（isomage 2.1，零运行时依赖，不经 iluvatar）。
//!
//! 设计（docs/RESEARCH-STREAM-ARCHIVE.md）：
//! - `open()` 先查磁盘索引缓存（sha256(路径+大小+mtime)），命中则
//!   `Archive::from_parts` 跳过全扫；未命中则**后台线程**建索引（BudgetRatio(0.02)
//!   封顶 xz/zstd 索引），期间 list() 返回空 + 「索引中」状态，完成后主循环轮询
//!   刷新。
//! - tar.bz2 不接入（C binding + 性能双输，维持现状降级，见 NOTES IDX）。

use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use iluvatar::sync::Archive;
use iluvatar::{BudgetRatio, IndexProgress};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JobKind {
    /// iluvatar 一次遍历：成员表 + 检查点。
    Iluvatar,
    /// tar.bz2：只扫成员表（无检查点），读取走顺序解压。
    Bz2,
    /// UX-FIX-1220-6：.deb 内嵌 data.tar.* 子区间（ar 文件内偏移/长度/形态）。
    DebData {
        offset: u64,
        len: u64,
        kind: crate::archive::TarKind,
    },
}

/// FIX-A1：索引失败分类——决定状态栏文案，不得把所有失败都写成「文件已损坏」。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FailureKind {
    /// 归档本身截断/损坏（gzip unexpected end of file 等）。
    Damaged,
    /// 解码器已知限制（bzip2 huffman bitstream truncated 等），已回退慢路径。
    DecoderLimit,
    /// 其它/未识别错误——回显原始原因。
    Unknown,
}

/// 按错误信息文本分类（不预设根因，依 ARCHIVE-ERR 诊断口径）。
fn classify_failure(err: &str) -> FailureKind {
    let lower = err.to_ascii_lowercase();
    if lower.contains("huffman") || lower.contains("decoder limit") || lower.contains("bitstream") {
        FailureKind::DecoderLimit
    } else if lower.contains("unexpected end of file")
        || lower.contains("unexpected eof")
        || lower.contains("damaged")
        || lower.contains("corrupt")
        || lower.contains("eof")
    {
        FailureKind::Damaged
    } else {
        FailureKind::Unknown
    }
}

/// 一次后台索引任务（跨线程共享进度/完成态）。
struct IndexJob {
    kind: JobKind,
    done: AtomicBool,
    failed: AtomicBool,
    /// ARCHIVE-ERR-FIX：失败原因（简短可读），状态栏提示用。
    error: Mutex<Option<String>>,
    /// FIX-A1：失败类型（与 NOTES 诊断结论一致）。
    failure_kind: Mutex<FailureKind>,
    cancelled: AtomicBool,
    /// IDX-DUP：只允许一个后台构建线程（并发 open 不重复解压）。
    started: AtomicBool,
    percent: AtomicU64,
    members: AtomicUsize,
    /// IDX-UI-2：索引中发现成员的路径（回调更新，list 期间先展示）。
    /// IDX-DUP：order 去重后按发现顺序展示；seen 兜底并发/重复回调。
    discovered: Mutex<DiscoveredMembers>,
    /// 首索引耗时（ms，status 命令用）。
    started_ms: u64,
}

/// IDX-DUP：已发现成员集合——顺序用于部分列表，集合用于按路径去重。
#[derive(Default)]
struct DiscoveredMembers {
    order: Vec<String>,
    seen: HashSet<String>,
}

impl DiscoveredMembers {
    /// 追加新路径；已存在返回 false（不改变顺序）。
    fn push(&mut self, path: &str) -> bool {
        if !self.seen.insert(path.to_owned()) {
            return false;
        }
        self.order.push(path.to_owned());
        true
    }

    fn snapshot(&self) -> Vec<String> {
        self.order.clone()
    }
}

impl IndexJob {
    fn new(kind: JobKind) -> Arc<Self> {
        Arc::new(Self {
            kind,
            done: AtomicBool::new(false),
            failed: AtomicBool::new(false),
            error: Mutex::new(None),
            failure_kind: Mutex::new(FailureKind::Unknown),
            cancelled: AtomicBool::new(false),
            started: AtomicBool::new(false),
            percent: AtomicU64::new(0),
            members: AtomicUsize::new(0),
            discovered: Mutex::new(DiscoveredMembers::default()),
            started_ms: {
                use std::time::{SystemTime, UNIX_EPOCH};
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0)
            },
        })
    }
}

/// 进程内任务注册表（host → job）：同一归档重复进入不重复建索引。
static JOBS: OnceLock<Mutex<HashMap<PathBuf, Arc<IndexJob>>>> = OnceLock::new();

fn jobs() -> &'static Mutex<HashMap<PathBuf, Arc<IndexJob>>> {
    JOBS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// ARCHIVE-INDEX：等待中的索引任务（FIFO，front = 下一个执行）。正在解码的
/// 任务不在表中；轮到或失败时移除，位置随前面的任务完成自动前移。
#[derive(Default)]
struct IndexQueue {
    order: Vec<PathBuf>,
}

impl IndexQueue {
    fn push(&mut self, host: &Path) {
        if !self.order.iter().any(|h| h == host) {
            self.order.push(host.to_path_buf());
        }
    }
    fn remove(&mut self, host: &Path) {
        self.order.retain(|h| h != host);
    }
    /// 1-based 位置与等待总数。
    fn position(&self, host: &Path) -> Option<(usize, usize)> {
        let idx = self.order.iter().position(|h| h == host)?;
        Some((idx + 1, self.order.len()))
    }
}

static INDEX_QUEUE: OnceLock<Mutex<IndexQueue>> = OnceLock::new();

fn index_queue() -> &'static Mutex<IndexQueue> {
    INDEX_QUEUE.get_or_init(|| Mutex::new(IndexQueue::default()))
}

/// 排队位置（1-based，总数只含等待项）；正在解码/已完成的 host 返回 None。
pub fn queue_position(host: &Path) -> Option<(usize, usize)> {
    index_queue().lock().ok()?.position(host)
}

fn queue_push(host: &Path) {
    if let Ok(mut q) = index_queue().lock() {
        q.push(host);
    }
}

fn queue_remove(host: &Path) {
    if let Ok(mut q) = index_queue().lock() {
        q.remove(host);
    }
}

/// ARCHIVE-INDEX：全局串行索引队列——多个归档排队，同一时间只有一个解码线程。
static INDEX_TX: OnceLock<mpsc::Sender<(PathBuf, Arc<IndexJob>)>> = OnceLock::new();

fn queue_sender() -> &'static mpsc::Sender<(PathBuf, Arc<IndexJob>)> {
    INDEX_TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<(PathBuf, Arc<IndexJob>)>();
        std::thread::spawn(move || {
            while let Ok((host, job)) = rx.recv() {
                // 轮到此任务：移出等待表（后续任务位置自动前移）。
                queue_remove(&host);
                if job.cancelled.load(Ordering::Acquire) {
                    job.failed.store(true, Ordering::Release);
                    continue;
                }
                match job.kind {
                    JobKind::Iluvatar | JobKind::DebData { .. } => build_index_thread(host, job),
                    JobKind::Bz2 => build_bz2_thread(host, job),
                }
            }
        });
        tx
    })
}

fn enqueue_index(host: PathBuf, job: Arc<IndexJob>) {
    queue_push(&host);
    if queue_sender().send((host.clone(), job.clone())).is_err() {
        queue_remove(&host);
        job.failed.store(true, Ordering::Release);
    }
}

/// 缓存开关（run 启动时按 `[archive] index_cache` 设置；默认开启）。
static CACHE_ENABLED: OnceLock<bool> = OnceLock::new();

/// IDX-8：run 启动时调用——按配置设置缓存开关与预热开关。
pub fn configure_archive_cache(cache_enabled: bool) {
    let _ = CACHE_ENABLED.set(cache_enabled);
}

/// IDX-3：index_cache=false 时的进程内索引缓存（仅存内存，不落盘）。
static MEM_INDEX: OnceLock<Mutex<HashMap<String, Vec<u8>>>> = OnceLock::new();

fn mem_index() -> &'static Mutex<HashMap<String, Vec<u8>>> {
    MEM_INDEX.get_or_init(|| Mutex::new(HashMap::new()))
}

fn cache_enabled() -> bool {
    CACHE_ENABLED.get().copied().unwrap_or(true)
}

fn mem_index_present(host: &Path) -> bool {
    mem_index()
        .lock()
        .ok()
        .is_some_and(|m| m.contains_key(&cache_key(host)))
}

/// IDX-3：清理进程内索引缓存（clear_cache / delete_index 同步失效）。
fn clear_mem_index(host: Option<&Path>) {
    if let Ok(mut m) = mem_index().lock() {
        match host {
            Some(h) => {
                m.remove(&cache_key(h));
            }
            None => m.clear(),
        }
    }
}

/// IDX-8：浏览目录时后台预热开关（`[archive] preindex_on_browse`，默认 false）。
static PREINDEX_ON_BROWSE: OnceLock<bool> = OnceLock::new();

pub fn set_preindex_on_browse(enabled: bool) {
    let _ = PREINDEX_ON_BROWSE.set(enabled);
}

pub fn preindex_on_browse() -> bool {
    PREINDEX_ON_BROWSE.get().copied().unwrap_or(false)
}

/// IDX-CACHE-PATH：缓存根目录的**唯一**解析入口。
/// XDG 规范：`XDG_CACHE_HOME` 非空用它，否则回退 `$HOME/.cache`；
/// 两者都不可用时返回可读错误，绝不静默退化为相对路径。
fn cache_root() -> std::io::Result<PathBuf> {
    cache_root_from(
        std::env::var_os("XDG_CACHE_HOME").as_deref(),
        std::env::var_os("HOME").as_deref(),
    )
}

/// 纯函数形式（便于不污染进程环境地测试回退规则）。
fn cache_root_from(xdg: Option<&OsStr>, home: Option<&OsStr>) -> std::io::Result<PathBuf> {
    if let Some(xdg) = xdg
        && !xdg.is_empty()
    {
        return Ok(PathBuf::from(xdg));
    }
    if let Some(home) = home
        && !home.is_empty()
    {
        return Ok(PathBuf::from(home).join(".cache"));
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        "无法确定缓存目录：XDG_CACHE_HOME 与 HOME 均未设置",
    ))
}

/// 索引缓存目录：`<cache_root>/rvifm/archive-index/`。
fn cache_dir() -> std::io::Result<PathBuf> {
    Ok(cache_root()?.join("rvifm").join("archive-index"))
}

/// 缓存键：sha256(归档绝对路径 + 大小 + mtime)（内容变化即失效）。
fn cache_key(host: &Path) -> String {
    use sha2::{Digest, Sha256};
    let meta = fs::metadata(host).ok();
    let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let mtime = meta
        .as_ref()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut hasher = Sha256::new();
    hasher.update(host.as_os_str().as_encoded_bytes());
    hasher.update(format!("{size}").as_bytes());
    hasher.update(format!("{mtime}").as_bytes());
    let out = hasher.finalize();
    let mut s = String::with_capacity(64);
    for b in out.iter() {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

fn cache_path(host: &Path) -> std::io::Result<PathBuf> {
    Ok(cache_path_in(&cache_dir()?, host))
}

fn cache_path_in(dir: &Path, host: &Path) -> PathBuf {
    dir.join(format!("{}.idx", cache_key(host)))
}

/// SCROLL-FIX：iluvatar `.idx` 文件头固定前缀（`INDEX_MAGIC = "STRIDX\0\x01"`）。
/// 状态列/就绪判定只校验前缀，不整文件读取或反序列化；真正的版本/结构校验
/// 仍由 [`read_cached`] + `ArchiveIndex::from_bytes` 在打开/预览解析时完成。
const ILUVATAR_INDEX_MAGIC_PREFIX: &[u8] = b"STRIDX\0";

/// SCROLL-FIX：轻量判断注入目录下是否存在有效前缀的 iluvatar 索引缓存。
fn cached_index_present_in(dir: &Path, host: &Path) -> bool {
    let path = cache_path_in(dir, host);
    let Ok(mut file) = File::open(&path) else {
        return false;
    };
    let mut prefix = [0u8; ILUVATAR_INDEX_MAGIC_PREFIX.len()];
    file.read_exact(&mut prefix).is_ok() && prefix == *ILUVATAR_INDEX_MAGIC_PREFIX
}

/// SCROLL-FIX：渲染/轮询热路径使用的 O(1) 索引缓存存在性探测——
/// 只读文件头前缀，禁止像 `read_cached` 那样整文件 `fs::read` + 反序列化
/// （用户 Downloads 中 68MB 级 `.idx` 逐帧解析会导致 ~230ms/帧）。
fn cached_index_present(host: &Path) -> bool {
    if !cache_enabled() {
        return mem_index_present(host);
    }
    let Ok(dir) = cache_dir() else {
        return false;
    };
    cached_index_present_in(&dir, host)
}

/// 读取缓存索引；损坏/版本不匹配返回 None（调用方删除重建）。
fn read_cached(host: &Path) -> Option<Vec<u8>> {
    if !cache_enabled() {
        let key = cache_key(host);
        let data = mem_index().lock().ok()?.get(&key).cloned()?;
        return match iluvatar::ArchiveIndex::from_bytes(&data) {
            Ok(_) => Some(data),
            Err(_) => {
                clear_mem_index(Some(host));
                None
            }
        };
    }
    let path = cache_path(host).ok()?;
    let data = fs::read(&path).ok()?;
    match iluvatar::ArchiveIndex::from_bytes(&data) {
        Ok(_) => Some(data),
        Err(_) => {
            let _ = fs::remove_file(&path);
            None
        }
    }
}

/// PERF-DEB-FIX：预览专用——只读索引文件里的成员表，不打开/解码原始归档。
/// 与 `IndexedArchiveFs` 的 `list()` 同源（含隐式父目录合成）；`.deb` 的
/// `open_dispatch` 走 `DebFs` 会解码 data.tar，预览必须绕开它。
pub fn indexed_preview_members(host: &Path) -> Option<Vec<(String, bool)>> {
    let dir = cache_dir().ok()?;
    preview_members_in(&dir, host)
}

fn preview_members_in(dir: &Path, host: &Path) -> Option<Vec<(String, bool)>> {
    if !CACHE_ENABLED.get().copied().unwrap_or(true) {
        return None;
    }
    let name = host
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let members: Vec<(String, bool)> = if name.ends_with(".tar.bz2") || name.ends_with(".tbz2") {
        read_bz2_list_at(dir, host)?
            .into_iter()
            .map(|e| (e.path, e.is_dir))
            .collect()
    } else {
        let data = fs::read(cache_path_in(dir, host)).ok()?;
        let index = iluvatar::ArchiveIndex::from_bytes(&data).ok()?;
        let mut out: Vec<(String, bool)> = index
            .list(None)
            .into_iter()
            .map(|e| {
                (
                    e.path.clone(),
                    matches!(e.entry_type, iluvatar::EntryType::Directory),
                )
            })
            .collect();
        // 与 IndexedArchiveFs::list 一致：合成隐式父目录（iluvatar 不产出目录条目）。
        let mut dirs = std::collections::BTreeSet::new();
        for (path, _) in &out {
            let parts: Vec<&str> = path.split('/').collect();
            for i in 0..parts.len().saturating_sub(1) {
                dirs.insert(parts[..=i].join("/"));
            }
        }
        out.extend(dirs.into_iter().map(|d| (d, true)));
        out
    };
    Some(merge_members(members))
}

/// ARCHIVE-PREVIEW-DUP：成员路径规范化合并——iluvatar 对目录同时给出 `bin`
/// 与 `bin/`（显式条目 + 尾斜杠形式），只按完全相等的 dedup 去不掉；剥尾斜杠
/// 后按路径合并、is_dir 取或，避免同一目录出现两行。
fn merge_members(members: Vec<(String, bool)>) -> Vec<(String, bool)> {
    let mut merged: std::collections::BTreeMap<String, bool> = std::collections::BTreeMap::new();
    for (path, is_dir) in members {
        let key = path.trim_end_matches('/').to_owned();
        if key.is_empty() {
            continue;
        }
        let slot = merged.entry(key).or_insert(false);
        *slot |= is_dir;
    }
    merged.into_iter().collect()
}

/// 写入缓存（临时文件 + rename，避免半成品）。
fn write_cached(host: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if !cache_enabled() {
        return Ok(());
    }
    let dir = cache_dir()?;
    fs::create_dir_all(&dir)?;
    let path = cache_path(host)?;
    let tmp = dir.join(format!("{}.tmp", cache_key(host)));
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, &path)?;
    // ARCHIVE-INDEX：写后按 LRU 修剪，防止 .idx 无限增长。
    let _ = prune_cache_at(&dir, INDEX_CACHE_MAX_BYTES);
    Ok(())
}

/// BZ2-IDX-1：bz2 成员索引缓存（.bz2list）magic / version。
const BZ2_LIST_MAGIC: &[u8; 8] = b"RVBZ2L\0\0";
const BZ2_LIST_VERSION: u32 = 1;
const BZ2_LIST_MAX_ENTRIES: u64 = 10_000_000;

fn bz2_list_path_in(dir: &Path, host: &Path) -> PathBuf {
    dir.join(format!("{}.bz2list", cache_key(host)))
}

/// 写入 bz2 成员索引（临时文件 + rename）；不改变成员读取路径。
fn write_bz2_list(host: &Path, entries: &[crate::archive::TarScanEntry]) -> std::io::Result<()> {
    if !CACHE_ENABLED.get().copied().unwrap_or(true) {
        return Ok(());
    }
    let dir = cache_dir()?;
    write_bz2_list_at(&dir, host, entries)
}

fn write_bz2_list_at(
    dir: &Path,
    host: &Path,
    entries: &[crate::archive::TarScanEntry],
) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let path = bz2_list_path_in(dir, host);
    let tmp = dir.join(format!("{}.bz2list.tmp", cache_key(host)));
    let mut buf = Vec::with_capacity(16 + entries.len().saturating_mul(24));
    buf.extend_from_slice(BZ2_LIST_MAGIC);
    buf.extend_from_slice(&BZ2_LIST_VERSION.to_le_bytes());
    buf.extend_from_slice(&(entries.len() as u64).to_le_bytes());
    for e in entries {
        let pb = e.path.as_bytes();
        buf.extend_from_slice(&(pb.len() as u32).to_le_bytes());
        buf.extend_from_slice(pb);
        let mut flags = 0u8;
        if e.is_dir {
            flags |= 1;
        }
        if e.mtime.is_some() {
            flags |= 2;
        }
        if e.unix_mode.is_some() {
            flags |= 4;
        }
        buf.push(flags);
        buf.extend_from_slice(&e.size.to_le_bytes());
        buf.extend_from_slice(&e.mtime.unwrap_or(0).to_le_bytes());
        buf.extend_from_slice(&e.unix_mode.unwrap_or(0).to_le_bytes());
        buf.extend_from_slice(&e.pos.to_le_bytes());
    }
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(&buf)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, &path)?;
    let _ = prune_cache_at(dir, INDEX_CACHE_MAX_BYTES);
    Ok(())
}

/// 轻量判断：内存成员表或磁盘 .bz2list 是否存在（角标用，不解析文件）。
fn bz2_list_cached(host: &Path) -> bool {
    if crate::archive::TarFs::cached_bz2(host).is_some() {
        return true;
    }
    cache_dir()
        .ok()
        .map(|d| bz2_list_path_in(&d, host).is_file())
        .unwrap_or(false)
}

fn read_bz2_list(host: &Path) -> Option<Vec<crate::archive::TarScanEntry>> {
    if !CACHE_ENABLED.get().copied().unwrap_or(true) {
        return None;
    }
    let dir = cache_dir().ok()?;
    read_bz2_list_at(&dir, host)
}

fn read_bz2_list_at(dir: &Path, host: &Path) -> Option<Vec<crate::archive::TarScanEntry>> {
    let path = bz2_list_path_in(dir, host);
    let data = fs::read(&path).ok()?;
    match parse_bz2_list(&data) {
        Some(v) => Some(v),
        None => {
            let _ = fs::remove_file(&path);
            None
        }
    }
}

fn parse_bz2_list(data: &[u8]) -> Option<Vec<crate::archive::TarScanEntry>> {
    use std::io::Read as _;
    if data.len() < 12 || &data[..8] != BZ2_LIST_MAGIC {
        return None;
    }
    let mut cur = std::io::Cursor::new(&data[8..]);
    let mut u32b = [0u8; 4];
    cur.read_exact(&mut u32b).ok()?;
    if u32::from_le_bytes(u32b) != BZ2_LIST_VERSION {
        return None;
    }
    let mut u64b = [0u8; 8];
    cur.read_exact(&mut u64b).ok()?;
    let count = u64::from_le_bytes(u64b);
    if count > BZ2_LIST_MAX_ENTRIES {
        return None;
    }
    let mut out = Vec::with_capacity(count as usize);
    for _ in 0..count {
        cur.read_exact(&mut u32b).ok()?;
        let plen = u32::from_le_bytes(u32b) as usize;
        if plen == 0 || plen > 16 * 1024 * 1024 || cur.position() as usize + plen > data.len() {
            return None;
        }
        let mut pb = vec![0u8; plen];
        cur.read_exact(&mut pb).ok()?;
        let path = String::from_utf8(pb).ok()?;
        let mut flags = [0u8; 1];
        cur.read_exact(&mut flags).ok()?;
        let mut u64b2 = [0u8; 8];
        cur.read_exact(&mut u64b2).ok()?;
        let size = u64::from_le_bytes(u64b2);
        cur.read_exact(&mut u64b2).ok()?;
        let mtime = u64::from_le_bytes(u64b2);
        cur.read_exact(&mut u32b).ok()?;
        let mode = u32::from_le_bytes(u32b);
        cur.read_exact(&mut u64b2).ok()?;
        let pos = u64::from_le_bytes(u64b2);
        out.push(crate::archive::TarScanEntry {
            path,
            is_dir: flags[0] & 1 != 0,
            size,
            mtime: (flags[0] & 2 != 0).then_some(mtime),
            unix_mode: (flags[0] & 4 != 0).then_some(mode),
            pos,
        });
    }
    Some(out)
}

/// BZ2-IDX-2：bz2 block 表缓存（.bz2blocks）magic / version。
const BZ2_BLOCK_MAGIC: &[u8; 8] = b"RVBZ2B\0\0";
const BZ2_BLOCK_VERSION: u32 = 1;
const BZ2_BLOCK_MAX_ENTRIES: u64 = 10_000_000;

fn bz2_blocks_path_in(dir: &Path, host: &Path) -> PathBuf {
    dir.join(format!("{}.bz2blocks", cache_key(host)))
}

/// 写入 block 表；失败不影响成员表（读取时回退顺序解压）。
fn write_bz2_blocks(
    host: &Path,
    blocks: &[bzip2_rs::BlockSpan],
    blocksize: u8,
) -> std::io::Result<()> {
    if !CACHE_ENABLED.get().copied().unwrap_or(true) {
        return Ok(());
    }
    let dir = cache_dir()?;
    write_bz2_blocks_at(&dir, host, blocks, blocksize)
}

fn write_bz2_blocks_at(
    dir: &Path,
    host: &Path,
    blocks: &[bzip2_rs::BlockSpan],
    blocksize: u8,
) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let path = bz2_blocks_path_in(dir, host);
    let tmp = dir.join(format!("{}.bz2blocks.tmp", cache_key(host)));
    let mut buf = Vec::with_capacity(13 + blocks.len() * 32);
    buf.extend_from_slice(BZ2_BLOCK_MAGIC);
    buf.extend_from_slice(&BZ2_BLOCK_VERSION.to_le_bytes());
    buf.push(blocksize);
    buf.extend_from_slice(&(blocks.len() as u64).to_le_bytes());
    for b in blocks {
        buf.extend_from_slice(&b.comp_bit_start.to_le_bytes());
        buf.extend_from_slice(&b.comp_bit_end.to_le_bytes());
        buf.extend_from_slice(&b.uncomp_start.to_le_bytes());
        buf.extend_from_slice(&b.uncomp_len.to_le_bytes());
    }
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(&buf)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, &path)?;
    let _ = prune_cache_at(dir, INDEX_CACHE_MAX_BYTES);
    Ok(())
}

fn read_bz2_blocks(host: &Path) -> Option<(Vec<bzip2_rs::BlockSpan>, u8)> {
    if !CACHE_ENABLED.get().copied().unwrap_or(true) {
        return None;
    }
    let dir = cache_dir().ok()?;
    read_bz2_blocks_at(&dir, host)
}

fn read_bz2_blocks_at(dir: &Path, host: &Path) -> Option<(Vec<bzip2_rs::BlockSpan>, u8)> {
    let path = bz2_blocks_path_in(dir, host);
    let data = fs::read(&path).ok()?;
    match parse_bz2_blocks(&data) {
        Some(v) => Some(v),
        None => {
            let _ = fs::remove_file(&path);
            None
        }
    }
}

fn parse_bz2_blocks(data: &[u8]) -> Option<(Vec<bzip2_rs::BlockSpan>, u8)> {
    use std::io::Read as _;
    if data.len() < 13 || &data[..8] != BZ2_BLOCK_MAGIC {
        return None;
    }
    let blocksize = data[12];
    if !(1..=9).contains(&blocksize) {
        return None;
    }
    let mut cur = std::io::Cursor::new(&data[13..]);
    let mut u64b = [0u8; 8];
    cur.read_exact(&mut u64b).ok()?;
    let count = u64::from_le_bytes(u64b);
    if count > BZ2_BLOCK_MAX_ENTRIES {
        return None;
    }
    let mut out = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let mut vals = [0u64; 4];
        for v in &mut vals {
            cur.read_exact(&mut u64b).ok()?;
            *v = u64::from_le_bytes(u64b);
        }
        out.push(bzip2_rs::BlockSpan {
            comp_bit_start: vals[0],
            comp_bit_end: vals[1],
            uncomp_start: vals[2],
            uncomp_len: vals[3],
        });
    }
    Some((out, blocksize))
}

/// ARCHIVE-INDEX：索引缓存硬上限（500MB，超出按 mtime 最旧优先删除）。
const INDEX_CACHE_MAX_BYTES: u64 = 500 * 1024 * 1024;

/// 修剪 dir 下的 .idx：总大小 ≤ max 时不动；超出时按 mtime 从旧到新删除。
/// 返回删除的文件数（测试用；生产忽略错误）。
fn prune_cache_at(dir: &Path, max: u64) -> std::io::Result<usize> {
    let mut files: Vec<(PathBuf, u64, std::time::SystemTime)> = Vec::new();
    let mut total = 0u64;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let ext = path.extension().and_then(|e| e.to_str());
        if ext != Some("idx") && ext != Some("bz2list") && ext != Some("bz2blocks") {
            continue;
        }
        let meta = entry.metadata()?;
        total = total.saturating_add(meta.len());
        files.push((
            path,
            meta.len(),
            meta.modified().unwrap_or(std::time::UNIX_EPOCH),
        ));
    }
    if total <= max {
        return Ok(0);
    }
    files.sort_by_key(|(_, _, mtime)| *mtime);
    let mut removed = 0usize;
    for (path, len, _) in files {
        if total <= max {
            break;
        }
        if fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(len);
            removed += 1;
        }
    }
    Ok(removed)
}

/// IDX-3：手动清理入口（`:archive-index clear`）——删除整个缓存目录。
pub fn clear_cache() -> std::io::Result<usize> {
    // ARCHIVE-CLEAR-SYNC：缓存删除后同时失效进程内已完成/失败的任务记录，
    // 否则 badge_for 仍读 JOBS 返回 ✓，状态列不会回到未索引。
    clear_jobs();
    clear_mem_index(None);
    clear_cache_at(&cache_dir()?)
}

/// 清掉已完成/失败的任务记录；构建中的任务保留（后台线程仍在跑）。
pub(crate) fn clear_jobs() {
    if let Ok(mut map) = jobs().lock() {
        map.retain(|_, j| !j.done.load(Ordering::Acquire) && !j.failed.load(Ordering::Acquire));
    }
}

/// IDX-CACHE-PATH：清空指定缓存目录（便于用临时目录做单元测试，避免
/// 测试污染/争用真实缓存）。返回删除的文件数。
fn clear_cache_at(dir: &Path) -> std::io::Result<usize> {
    if !dir.exists() {
        return Ok(0);
    }
    let mut n = 0usize;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let _ = fs::remove_file(entry.path());
        n += 1;
    }
    let _ = fs::remove_dir(dir);
    Ok(n)
}

/// ARCHIVE-INDEX：把「已发现成员路径」组织成 dir 的直接子项。
/// 文件按路径去重；父目录由前缀合成，根路径不会平铺嵌套成员。
fn partial_list(paths: &[String], dir: &str) -> Vec<crate::archive::ArchiveEntry> {
    use std::collections::BTreeMap;
    let dir = crate::archive::normalize_inner(dir);
    let mut dirs = std::collections::BTreeSet::new();
    for path in paths {
        // UX-FIX-1220-4：规范化 `./` 前缀（`tar czf x .` 产物）。
        let path = crate::archive::normalize_inner(path);
        if path.is_empty() {
            continue;
        }
        let parts: Vec<&str> = path.split('/').collect();
        for i in 0..parts.len().saturating_sub(1) {
            dirs.insert(parts[..=i].join("/"));
        }
    }
    let mut out: BTreeMap<String, (bool, String)> = BTreeMap::new();
    for d in &dirs {
        let (parent, leaf) = crate::archive::split_parent(d).unwrap_or(("", d.as_str()));
        if parent == dir {
            out.insert(leaf.to_owned(), (true, d.clone()));
        }
    }
    for path in paths {
        let path = crate::archive::normalize_inner(path);
        if path.is_empty() {
            continue;
        }
        let (parent, leaf) = crate::archive::split_parent(&path).unwrap_or(("", path.as_str()));
        if parent == dir {
            out.insert(leaf.to_owned(), (false, path));
        }
    }
    out.into_values()
        .map(|(is_dir, path)| crate::archive::ArchiveEntry {
            path,
            is_dir,
            size: 0,
            mtime: None,
            unix_mode: None,
        })
        .collect()
}

/// iluvatar 条目 → ArchiveEntry（mtime/mode 直接来自索引，比 TarFs 更全）。
fn map_entry(e: &iluvatar::IndexEntry) -> crate::archive::ArchiveEntry {
    use iluvatar::EntryType;
    let is_dir = matches!(e.entry_type, EntryType::Directory);
    crate::archive::ArchiveEntry {
        // UX-FIX-1220-4：iluvatar 索引原样保留 tar 的 `./` 前缀，规范化后再展示。
        path: crate::archive::normalize_inner(&e.path),
        is_dir,
        size: e.size,
        mtime: Some(e.mtime),
        unix_mode: Some(e.mode & 0o7777),
    }
}

/// UX-FIX-1220-6：归档在宿主文件内的字节区间（.deb 的 data.tar.*）。
#[derive(Debug, Clone, Copy)]
struct SubRange {
    offset: u64,
    len: u64,
    kind: crate::archive::TarKind,
}

/// UX-FIX-1220-6：限定字节区间的可 seek 读取器——让 iluvatar 直接索引
/// ar 内的 data.tar.*（不把整个 data 段读入内存）。
struct RangeReader {
    file: File,
    offset: u64,
    len: u64,
    pos: u64,
}

impl RangeReader {
    fn open(host: &Path, offset: u64, len: u64) -> std::io::Result<Self> {
        Ok(Self {
            file: File::open(host)?,
            offset,
            len,
            pos: 0,
        })
    }
}

impl Read for RangeReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.pos >= self.len || buf.is_empty() {
            return Ok(0);
        }
        let want = buf.len().min((self.len - self.pos) as usize);
        self.file.seek(SeekFrom::Start(self.offset + self.pos))?;
        let n = self.file.read(&mut buf[..want])?;
        self.pos += n as u64;
        Ok(n)
    }
}

impl Seek for RangeReader {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        let next = match pos {
            SeekFrom::Start(n) => n as i128,
            SeekFrom::End(d) => self.len as i128 + d as i128,
            SeekFrom::Current(d) => self.pos as i128 + d as i128,
        };
        if next < 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "seek before start",
            ));
        }
        self.pos = next as u64;
        // 同步底层文件位置；实际读取在 Read 中按 offset+pos 重定位。
        self.file.seek(SeekFrom::Start(self.offset))?;
        Ok(self.pos)
    }
}

/// IDX-2：流式归档索引后端。`inner` 为 None 表示已就绪；索引期间 list() 空。
pub struct IndexedArchiveFs {
    inner: Option<Archive<RangeReader>>,
    host: PathBuf,
    job: Option<Arc<IndexJob>>,
    subrange: Option<SubRange>,
}

impl IndexedArchiveFs {
    /// 打开：缓存命中 → from_parts；未命中 → 后台建索引（先返回空列表）。
    pub fn open(host: &Path) -> std::io::Result<Self> {
        Self::open_spec(host, None)
    }

    /// UX-FIX-1220-6：打开宿主文件子区间（.deb data.tar.*）的索引后端。
    pub(crate) fn open_subrange(
        host: &Path,
        offset: u64,
        len: u64,
        kind: crate::archive::TarKind,
    ) -> std::io::Result<Self> {
        Self::open_spec(host, Some(SubRange { offset, len, kind }))
    }

    fn open_spec(host: &Path, subrange: Option<SubRange>) -> std::io::Result<Self> {
        let meta = fs::metadata(host)
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::NotFound, "归档文件不存在"))?;
        let file_len = meta.len();
        if let Some(r) = subrange
            && r.offset.saturating_add(r.len) > file_len
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "deb data 段截断",
            ));
        }
        if let Some(bytes) = read_cached(host) {
            let index = iluvatar::ArchiveIndex::from_bytes(&bytes)
                .map_err(|e| std::io::Error::other(e.to_string()))?;
            let (offset, len) = match subrange {
                Some(r) => (r.offset, r.len),
                None => (0, file_len),
            };
            let reader = RangeReader::open(host, offset, len)?;
            return Ok(Self {
                inner: Some(Archive::from_parts(reader, index)),
                host: host.to_path_buf(),
                job: None,
                subrange,
            });
        }
        // 注册表去重：同 host 已有任务则挂到同一 job。
        let job = {
            let mut map = jobs().lock().expect("JOBS 锁中毒");
            let job = map
                .entry(host.to_path_buf())
                .or_insert_with(|| {
                    IndexJob::new(match subrange {
                        Some(r) => JobKind::DebData {
                            offset: r.offset,
                            len: r.len,
                            kind: r.kind,
                        },
                        None => JobKind::Iluvatar,
                    })
                })
                .clone();
            drop(map);
            job
        };
        // IDX-DUP：并发 open（列表/预览/预热）只允许一个构建线程；重复
        // spawn 会重复解压同一归档并重复追加 discovered。
        if !job.started.swap(true, Ordering::AcqRel)
            && !job.done.load(Ordering::Relaxed)
            && !job.failed.load(Ordering::Relaxed)
        {
            enqueue_index(host.to_path_buf(), job.clone());
        }
        Ok(Self {
            inner: None,
            host: host.to_path_buf(),
            job: Some(job),
            subrange,
        })
    }

    /// UX-FIX-1220-6/ARCHIVE-ERR-FIX：索引失败后的顺序解压回退——deb data 段
    /// 按子区间读取后交给 TarFs::from_bytes；普通压缩 tar 直接 TarFs::open。
    fn sequential_tar(&self) -> std::io::Result<crate::archive::TarFs> {
        if let Some(r) = self.subrange {
            let mut file = File::open(&self.host)?;
            file.seek(SeekFrom::Start(r.offset))?;
            let mut bytes = Vec::new();
            file.take(r.len).read_to_end(&mut bytes)?;
            crate::archive::TarFs::from_bytes(bytes, r.kind, self.host.clone())
        } else {
            crate::archive::TarFs::open(&self.host)
        }
    }

    /// 当前任务的进度快照（状态栏「索引中 N% · 成员 M」）。
    pub fn progress(&self) -> Option<(u64, usize)> {
        self.job.as_ref().map(|j| {
            (
                j.percent.load(Ordering::Relaxed),
                j.members.load(Ordering::Relaxed),
            )
        })
    }
}

/// ARCHIVE-INDEX：tar.bz2 只读 VFS——后台扫描成员表，索引期间按目录树展示
/// 已发现成员；扫描完成后成员表进进程内缓存，读取走 TarFs 顺序解压。
pub struct Bz2Fs {
    host: PathBuf,
    inner: Option<crate::archive::TarFs>,
    job: Option<Arc<IndexJob>>,
}

impl Bz2Fs {
    pub fn open(host: &Path) -> std::io::Result<Self> {
        if fs::metadata(host).is_err() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "归档文件不存在",
            ));
        }
        // BZ2-IDX-1/2：磁盘成员索引命中优先——block 表只在 .bz2blocks 中，
        // 进程内成员缓存不保存 block 表，因此必须先查磁盘。
        if let Some(entries) = read_bz2_list(host) {
            let (blocks, blocksize) = read_bz2_blocks(host)
                .map(|(b, s)| (b, Some(s)))
                .unwrap_or((Vec::new(), None));
            if let Some(tar) =
                crate::archive::TarFs::from_bz2_entries(host, entries, blocks, blocksize)
            {
                return Ok(Self {
                    host: host.to_path_buf(),
                    inner: Some(tar),
                    job: None,
                });
            }
        }
        if let Some(tar) = crate::archive::TarFs::cached_bz2(host) {
            return Ok(Self {
                host: host.to_path_buf(),
                inner: Some(tar),
                job: None,
            });
        }
        let job = {
            let mut map = jobs().lock().expect("JOBS 锁中毒");
            map.entry(host.to_path_buf())
                .or_insert_with(|| IndexJob::new(JobKind::Bz2))
                .clone()
        };
        if !job.started.swap(true, Ordering::AcqRel)
            && !job.done.load(Ordering::Relaxed)
            && !job.failed.load(Ordering::Relaxed)
        {
            enqueue_index(host.to_path_buf(), job.clone());
        }
        Ok(Self {
            host: host.to_path_buf(),
            inner: None,
            job: Some(job),
        })
    }

    /// 状态栏/父行进度：bz2 无压缩百分比，只报成员数。
    pub fn progress(&self) -> Option<(u64, usize)> {
        self.job.as_ref().map(|j| {
            (
                j.percent.load(Ordering::Relaxed),
                j.members.load(Ordering::Relaxed),
            )
        })
    }
}

impl crate::archive::ArchiveFs for Bz2Fs {
    fn list(&self, dir: &str) -> std::io::Result<Vec<crate::archive::ArchiveEntry>> {
        if let Some(tar) = &self.inner {
            return tar.list(dir);
        }
        let disc = crate::archive::discovered_members(&self.host);
        if disc.is_empty() {
            return Ok(Vec::new());
        }
        Ok(partial_list(&disc, dir))
    }

    fn read(&mut self, path: &str) -> std::io::Result<Vec<u8>> {
        if self.inner.is_none()
            && let Some(tar) = crate::archive::TarFs::cached_bz2(&self.host)
        {
            self.inner = Some(tar);
        }
        let Some(tar) = self.inner.as_mut() else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "归档索引尚未完成",
            ));
        };
        tar.read(path)
    }

    /// UX-FIX-1220-8：bz2 流式解压委托 TarFs::copy_to（顺序解码分块落盘）。
    fn copy_to(&mut self, path: &str, dest: &Path) -> std::io::Result<u64> {
        if self.inner.is_none()
            && let Some(tar) = crate::archive::TarFs::cached_bz2(&self.host)
        {
            self.inner = Some(tar);
        }
        let Some(tar) = self.inner.as_mut() else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "归档索引尚未完成",
            ));
        };
        tar.copy_to(path, dest)
    }

    fn metadata(&self, path: &str) -> std::io::Result<crate::archive::ArchiveEntry> {
        if let Some(tar) = &self.inner {
            return tar.metadata(path);
        }
        if let Some(tar) = crate::archive::TarFs::cached_bz2(&self.host) {
            return tar.metadata(path);
        }
        Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "归档索引尚未完成",
        ))
    }

    fn host(&self) -> &Path {
        &self.host
    }
}

/// ARCHIVE-INDEX：bz2 后台成员扫描线程（单次遍历，无检查点）。
fn build_bz2_thread(host: PathBuf, job: Arc<IndexJob>) {
    let mut last_emit: Option<Instant> = None;
    let mut members = 0usize;
    let mut collected: Vec<crate::archive::TarScanEntry> = Vec::new();
    let result = crate::archive::TarFs::scan_bz2_with_progress(&host, &mut |e| {
        if job.cancelled.load(Ordering::Relaxed) {
            return false;
        }
        collected.push(e.clone());
        if let Ok(mut d) = job.discovered.lock() {
            d.push(&e.path);
        }
        members += 1;
        let now = Instant::now();
        let due = last_emit.is_none_or(|t| now.duration_since(t) >= Duration::from_millis(100));
        if members == 1 || due {
            job.members.store(members, Ordering::Relaxed);
            last_emit = Some(now);
        }
        true
    });
    match result {
        Ok(Some(fs)) => {
            if let Err(e) = write_bz2_list(&host, &collected) {
                crate::perf_log::record("bz2_list_cache_write_failed", || {
                    format!("\"err\":\"{e}\"")
                });
            }
            // BZ2-IDX-2：同一遍扫描已收集 block 跨度，落盘供后续随机读使用。
            if let Some(bs) = fs.bz_blocksize()
                && let Err(e) = write_bz2_blocks(&host, fs.block_index(), bs)
            {
                crate::perf_log::record("bz2_blocks_cache_write_failed", || {
                    format!("\"err\":\"{e}\"")
                });
            }
            job.members.store(members, Ordering::Relaxed);
            job.done.store(true, Ordering::Release);
        }
        Ok(None) => {
            job.failed.store(true, Ordering::Release);
        }
        Err(e) => {
            let text = e.to_string();
            if let Ok(mut err) = job.error.lock() {
                *err = Some(text.clone());
            }
            if let Ok(mut kind) = job.failure_kind.lock() {
                *kind = classify_failure(&text);
            }
            job.failed.store(true, Ordering::Release);
            crate::perf_log::record("idx_bz2_failed", || format!("\"err\":\"{e}\""));
        }
    }
}

/// 后台线程：全量索引遍（BudgetRatio(0.02) 封顶 xz/zstd）→ 落盘 → done。
fn build_index_thread(host: PathBuf, job: Arc<IndexJob>) {
    let result = (|| -> std::io::Result<()> {
        let (offset, size) = match job.kind {
            JobKind::DebData { offset, len, .. } => (offset, len),
            _ => (0, fs::metadata(&host)?.len()),
        };
        let mut file = RangeReader::open(&host, offset, size)?;
        // IDX-DUP：回调按压缩分块触发（单成员 112MB 归档约 1500 次），
        // 进度原子量节流到 ~100ms；发现新成员时立即更新。重复的
        // last_entry_path 只锁一次集合，不再追加重复条目。
        let mut last_emit: Option<Instant> = None;
        let mut last_members = 0usize;
        let mut last_path: Option<String> = None;
        let index = Archive::build_index_with_strategy(
            &mut file,
            size,
            BudgetRatio::new(0.02),
            |p: &IndexProgress| {
                if job.cancelled.load(Ordering::Relaxed) {
                    return false; // IDX-CMD：取消——保留部分索引。
                }
                let mut new_member = false;
                if let Some(path) = &p.last_entry_path {
                    // UX-FIX-1220-4：规范化 `./` 前缀后入 discovered。
                    let norm = crate::archive::normalize_inner(path);
                    if !norm.is_empty() && last_path.as_deref() != Some(norm.as_str()) {
                        last_path = Some(norm.clone());
                        if let Ok(mut d) = job.discovered.lock() {
                            new_member = d.push(&norm);
                        }
                    }
                }
                let now = Instant::now();
                let due =
                    last_emit.is_none_or(|t| now.duration_since(t) >= Duration::from_millis(100));
                // 首个成员立即更新（UI 尽快出第一行）；其余按 100ms 节流，
                // 避免大归档每发现一个成员就触发一次 UI 全量重载。
                if (new_member && last_members == 0) || due {
                    let pct = if p.compressed_bytes_total > 0 {
                        ((p.compressed_bytes_processed as f64 / p.compressed_bytes_total as f64)
                            * 100.0) as u64
                    } else {
                        0
                    };
                    job.percent.store(pct.min(100), Ordering::Relaxed);
                    job.members.store(p.entries_found, Ordering::Relaxed);
                    last_members = p.entries_found;
                    last_emit = Some(now);
                }
                true
            },
        )
        .map_err(|e| std::io::Error::other(e.to_string()))?;
        let bytes = index
            .to_bytes()
            .map_err(|e| std::io::Error::other(e.to_string()))?;
        if cache_enabled() {
            write_cached(&host, &bytes)?;
        } else if let Ok(mut m) = mem_index().lock() {
            // IDX-3：缓存关闭时索引仅存内存，供完成刷新/重进直接使用。
            m.insert(cache_key(&host), bytes);
        }
        Ok(())
    })();
    match result {
        Ok(()) => {
            job.done.store(true, Ordering::Release);
        }
        Err(e) => {
            let text = e.to_string();
            if let Ok(mut err) = job.error.lock() {
                *err = Some(text.clone());
            }
            if let Ok(mut kind) = job.failure_kind.lock() {
                *kind = classify_failure(&text);
            }
            job.failed.store(true, Ordering::Release);
            crate::perf_log::record("idx_index_failed", || format!("\"err\":\"{e}\""));
        }
    }
}

impl crate::archive::ArchiveFs for IndexedArchiveFs {
    fn list(&self, dir: &str) -> std::io::Result<Vec<crate::archive::ArchiveEntry>> {
        let dir = crate::archive::normalize_inner(dir);
        // IDX-UI-2 / ARCHIVE-INDEX：索引中——已发现成员按虚拟目录树展示，
        // 只返回 dir 的直接子项（路径前缀合成目录），不平铺全部成员。
        if self.inner.is_none() {
            let disc = crate::archive::discovered_members(&self.host);
            if disc.is_empty() {
                return Ok(Vec::new());
            }
            return Ok(partial_list(&disc, &dir));
        }
        let Some(archive) = self.inner.as_ref() else {
            return Ok(Vec::new());
        };
        // 全量映射 + 隐式父目录合成（iluvatar 不产出目录条目——TarFs 同款），
        // 再按 dir 过滤（子目录文件参与祖先合成）。
        let mut all: Vec<crate::archive::ArchiveEntry> =
            archive.list().into_iter().map(map_entry).collect();
        let mut dirs = std::collections::BTreeSet::new();
        for e in &all {
            let parts: Vec<&str> = e.path.split('/').collect();
            for i in 0..parts.len().saturating_sub(1) {
                dirs.insert(parts[..=i].join("/"));
            }
        }
        // UX-FIX-1220-4：只合成 all 中尚不存在的隐式父目录——规范化后显式
        // 目录条目（如 `src/`→`src`）会与合成目录同名，跳过以避免重复。
        let existing: std::collections::HashSet<String> =
            all.iter().map(|e| e.path.clone()).collect();
        for d in dirs {
            if existing.contains(&d) {
                continue;
            }
            all.push(crate::archive::ArchiveEntry {
                path: d,
                is_dir: true,
                size: 0,
                mtime: None,
                unix_mode: None,
            });
        }
        Ok(all
            .into_iter()
            .filter(|e| {
                let (parent, _) = crate::archive::split_parent(&e.path).unwrap_or(("", &e.path));
                parent == dir
            })
            .collect())
    }

    fn read(&mut self, path: &str) -> std::io::Result<Vec<u8>> {
        if let Some(archive) = self.inner.as_mut() {
            // UX-FIX-1220-4：查询路径规范化，未命中回退 `./` 前缀（tar czf x . 产物）。
            let norm = crate::archive::normalize_inner(path);
            if let Ok(data) = archive.read_file(&norm) {
                return Ok(data);
            }
            return archive
                .read_file(&format!("./{norm}"))
                .map_err(|e| std::io::Error::other(e.to_string()));
        }
        // ARCHIVE-ERR-FIX：索引失败后回退顺序解压（慢路径），浏览/读取仍可用。
        // 仅失败态回退；仍在构建中保持「尚未完成」提示。
        let failed = jobs()
            .lock()
            .ok()
            .and_then(|m| m.get(&self.host).cloned())
            .is_some_and(|j| j.failed.load(Ordering::Acquire));
        if !failed {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "归档索引尚未完成",
            ));
        }
        let mut sequential = self.sequential_tar()?;
        crate::archive::ArchiveFs::read(&mut sequential, path)
    }

    /// UX-FIX-1220-8：流式索引成员分块落盘（`read_file_range` 1MB 块，
    /// 不解压到内存，支持 >64MB 成员）。
    fn copy_to(&mut self, path: &str, dest: &Path) -> std::io::Result<u64> {
        let Some(archive) = self.inner.as_mut() else {
            let failed = jobs()
                .lock()
                .ok()
                .and_then(|m| m.get(&self.host).cloned())
                .is_some_and(|j| j.failed.load(Ordering::Acquire));
            if !failed {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "归档索引尚未完成",
                ));
            }
            let mut sequential = self.sequential_tar()?;
            return crate::archive::ArchiveFs::copy_to(&mut sequential, path, dest);
        };
        let norm = crate::archive::normalize_inner(path);
        let size = archive
            .entry(&norm)
            .or_else(|| archive.entry(&format!("./{norm}")))
            .map(|e| e.size)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "条目不存在"))?;
        let mut file = std::fs::File::create(dest)?;
        let mut written = 0u64;
        while written < size {
            let len = (size - written).min(1 << 20);
            let data = archive
                .read_file_range(&norm, written, len)
                .or_else(|_| archive.read_file_range(&format!("./{norm}"), written, len))
                .map_err(|e| std::io::Error::other(e.to_string()))?;
            if data.is_empty() {
                break;
            }
            file.write_all(&data)?;
            written += data.len() as u64;
        }
        Ok(written)
    }

    fn metadata(&self, path: &str) -> std::io::Result<crate::archive::ArchiveEntry> {
        if let Some(archive) = self.inner.as_ref() {
            // UX-FIX-1220-4：查询路径规范化，未命中回退 `./` 前缀。
            let norm = crate::archive::normalize_inner(path);
            let e = archive
                .entry(&norm)
                .or_else(|| archive.entry(&format!("./{norm}")));
            return e
                .map(map_entry)
                .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "条目不存在"));
        }
        let failed = jobs()
            .lock()
            .ok()
            .and_then(|m| m.get(&self.host).cloned())
            .is_some_and(|j| j.failed.load(Ordering::Acquire));
        if !failed {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "归档索引尚未完成",
            ));
        }
        let sequential = self.sequential_tar()?;
        crate::archive::ArchiveFs::metadata(&sequential, path)
    }

    fn host(&self) -> &Path {
        &self.host
    }
}

/// IDX-CMD：取消指定归档的索引任务（部分索引保留落盘）。
pub fn cancel_index(host: &Path) -> bool {
    if let Some(j) = jobs().lock().ok().and_then(|m| m.get(host).cloned()) {
        j.cancelled.store(true, Ordering::Release);
        true
    } else {
        false
    }
}

/// IDX-UI-1：流式归档需索引集合（tar.gz/tgz/xz/zst/deb）。
pub fn needs_index_badge(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.ends_with(".tar.gz")
        || n.ends_with(".tgz")
        || n.ends_with(".tar.xz")
        || n.ends_with(".tar.zst")
        || n.ends_with(".tar.bz2")
        || n.ends_with(".deb")
}

/// ARCHIVE-INDEX：bz2 已走后台成员扫描、rar 走 VFS 成员头，两者都不再是
/// 「打开即全量解压」的红色感叹号格式；保留入口给渲染层调用，恒为 false。
pub fn is_slow_format(_name: &str) -> bool {
    false
}

/// IDX-UI-1 / FIX-IDX-BADGE：角标字符——None = 无角标。
/// FIX-IDX-BADGE 契约变更：未索引**不显示**角标（避免无信息噪音与列宽偏移）；
/// 失败标记的内部 token：渲染层映射为红色 `!`（慢格式的 `!` 为黄色）。
/// 见 `status_cell_spans` 与 NOTES「ARCHIVE-ERR-FIX 颜色语义」。
pub const BADGE_FAILED: &str = "!f";

/// … 索引中 / ✓ 已索引 / `BADGE_FAILED` 失败（红 !）；tar.bz2/rar 恒黄 !（慢格式）。
pub fn badge_for(host: &Path, name: &str) -> Option<&'static str> {
    if !needs_index_badge(name) {
        return if is_slow_format(name) {
            Some("!")
        } else {
            None
        };
    }
    let job = jobs().lock().ok().and_then(|m| m.get(host).cloned());
    match job {
        Some(j) => {
            if j.done.load(Ordering::Acquire) {
                Some("✓")
            } else if j.failed.load(Ordering::Acquire) {
                Some(BADGE_FAILED)
            } else {
                Some("…")
            }
        }
        None => {
            // ARCHIVE-REFACTOR 状态列：索引类格式未开始 → ○；已缓存 → ✓。
            let cached = if host.file_name().is_some_and(|n| {
                n.to_string_lossy()
                    .to_ascii_lowercase()
                    .ends_with(".tar.bz2")
            }) {
                bz2_list_cached(host)
            } else {
                cached_index_present(host)
            };
            if cached { Some("✓") } else { Some("○") }
        }
    }
}

/// PERF-PREVIEW：归档是否已有可用索引（磁盘缓存或进程内已完成任务）。
/// 预览分流只用它判定「能否不解码直接列成员」，不改变 §1–§7 的打开流程。
pub fn index_ready(host: &Path) -> bool {
    let name = host
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let cached = if name.ends_with(".tar.bz2") || name.ends_with(".tbz2") {
        bz2_list_cached(host)
    } else {
        cached_index_present(host)
    };
    cached
        || jobs()
            .lock()
            .ok()
            .and_then(|m| m.get(host).cloned())
            .is_some_and(|j| j.done.load(Ordering::Acquire))
}

/// PERF-PREVIEW：停留 1.5s 触发的后台索引入队。复用 §2 的全局串行队列与
/// `started` 去重；已缓存/已入队/已失败均不重复入队（失败重试仍走显式
/// `retry_index`）。返回 true 表示确实新建并入队了任务。
pub fn request_preview_index(host: &Path) -> bool {
    if !needs_index_badge(
        &host
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default(),
    ) || index_ready(host)
    {
        return false;
    }
    let job = {
        let mut map = match jobs().lock() {
            Ok(m) => m,
            Err(_) => return false,
        };
        map.entry(host.to_path_buf())
            .or_insert_with(|| IndexJob::new(job_kind_for(host)))
            .clone()
    };
    if job.done.load(Ordering::Acquire)
        || job.failed.load(Ordering::Acquire)
        || job.started.swap(true, Ordering::AcqRel)
    {
        return false;
    }
    enqueue_index(host.to_path_buf(), job);
    true
}

/// ARCHIVE-OP：当前归档是否有未完成的索引任务（含 bz2 成员扫描）。
pub fn index_pending(host: &Path) -> bool {
    jobs()
        .lock()
        .ok()
        .and_then(|m| m.get(host).cloned())
        .is_some_and(|j| !j.done.load(Ordering::Acquire) && !j.failed.load(Ordering::Acquire))
}

/// IDX-UI-2：部分成员（索引中发现）——list 期间先展示。
pub fn discovered_members(host: &Path) -> Vec<String> {
    jobs()
        .lock()
        .ok()
        .and_then(|m| m.get(host).cloned())
        .and_then(|j| j.discovered.lock().ok().map(|d| d.snapshot()))
        .unwrap_or_default()
}

/// ARCHIVE-IDX-MGMT：删除指定归档的索引缓存（.idx / .bz2list / .bz2blocks），
/// 并清掉进程内任务记录，使下次打开重新构建。返回删除的文件数。
pub fn delete_index(host: &Path) -> std::io::Result<usize> {
    delete_index_in(&cache_dir()?, host)
}

/// 路径注入版（测试用，避免污染真实缓存）。
fn delete_index_in(dir: &Path, host: &Path) -> std::io::Result<usize> {
    let key = cache_key(host);
    let mut removed = 0usize;
    for suffix in [
        "idx",
        "bz2list",
        "bz2blocks",
        "idx.tmp",
        "bz2list.tmp",
        "bz2blocks.tmp",
    ] {
        let path = dir.join(format!("{key}.{suffix}"));
        if path.exists() && fs::remove_file(&path).is_ok() {
            removed += 1;
        }
    }
    if let Ok(mut map) = jobs().lock() {
        map.remove(host);
    }
    clear_mem_index(Some(host));
    Ok(removed)
}

/// IDX-CMD / ARCHIVE-IDX-MGMT：status——构建中/失败任务 + 已缓存索引文件。
/// 任务行给出状态与进度；缓存行给出文件名、大小与 mtime（Unix 秒）。
pub fn index_status() -> Vec<String> {
    index_status_from(cache_dir().ok().as_deref())
}

/// 路径注入版（测试用）。`cache` 为 None 时只列任务。
fn index_status_from(cache: Option<&Path>) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(map) = jobs().lock() {
        for (host, j) in map.iter() {
            let elapsed = {
                use std::time::{SystemTime, UNIX_EPOCH};
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0)
                    .saturating_sub(j.started_ms)
            };
            let state = if j.done.load(Ordering::Acquire) {
                "已完成"
            } else if j.failed.load(Ordering::Acquire) {
                "失败"
            } else {
                "构建中"
            };
            out.push(format!(
                "{}: {state} · {}% · {} 成员 · {}ms",
                host.display(),
                j.percent.load(Ordering::Relaxed),
                j.members.load(Ordering::Relaxed),
                elapsed
            ));
        }
    }
    if let Some(dir) = cache
        && let Ok(entries) = fs::read_dir(dir)
    {
        let mut cached: Vec<(String, u64, u64)> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            if ext != "idx" && ext != "bz2list" && ext != "bz2blocks" {
                continue;
            }
            let meta = match entry.metadata() {
                Ok(m) => m,
                Err(_) => continue,
            };
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            cached.push((
                entry.file_name().to_string_lossy().into_owned(),
                meta.len(),
                mtime,
            ));
        }
        cached.sort_by(|a, b| a.0.cmp(&b.0));
        for (name, size, mtime) in cached {
            out.push(format!("缓存 {name} · {size}B · mtime {mtime}"));
        }
    }
    out
}

/// FIX-A1：索引失败的状态栏提示——按诊断分类给文案，不统一写「文件已损坏」。
/// 文案模板见 ARCHIVE-CONTRACT §7。
fn failure_message(job: &IndexJob, host: &Path) -> String {
    let kind = job
        .failure_kind
        .lock()
        .map(|k| *k)
        .unwrap_or(FailureKind::Unknown);
    let reason = match kind {
        FailureKind::Damaged => "文件已损坏，无法建立索引；浏览/读取走顺序解压".to_owned(),
        FailureKind::DecoderLimit => "该归档包含解码器限制的压缩流，索引已回退慢路径".to_owned(),
        FailureKind::Unknown => {
            let raw = job
                .error
                .lock()
                .ok()
                .and_then(|e| e.clone())
                .unwrap_or_else(|| "未知错误".to_owned());
            // 错误信息可能很长（含路径/栈信息），只取首行并截断。
            raw.lines()
                .next()
                .unwrap_or(&raw)
                .chars()
                .take(80)
                .collect()
        }
    };
    format!("{reason} · 按 :archive-index retry {} 重试", host.display())
}

/// 按归档名判定 JobKind（tar.bz2 → Bz2，.deb → data.tar 子区间，其余 → Iluvatar）。
fn job_kind_for(host: &Path) -> JobKind {
    let name = host
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if name.ends_with(".tar.bz2") || name.ends_with(".tbz2") {
        JobKind::Bz2
    } else if name.ends_with(".deb") {
        match crate::archive::deb_data_spec(host) {
            Ok((offset, len, kind)) => JobKind::DebData { offset, len, kind },
            Err(_) => JobKind::Iluvatar,
        }
    } else {
        JobKind::Iluvatar
    }
}

/// ARCHIVE-ERR-FIX / 无参重试：重置失败/完成态并重新入队；任务不存在时
/// 新建一个（从零重扫），使「重新生成索引」在任务已被移除后仍然可用。
/// 返回 true 表示确实重新排入任务。
pub fn retry_index(host: &Path) -> bool {
    let job = {
        let mut map = match jobs().lock() {
            Ok(m) => m,
            Err(_) => return false,
        };
        match map.get(host).cloned() {
            Some(j) => j,
            None => {
                // 无既有任务：新建并注册，保证重试总能重新开始。
                let kind = job_kind_for(host);
                let j = IndexJob::new(kind);
                map.insert(host.to_path_buf(), j.clone());
                j
            }
        }
    };
    if let Ok(mut err) = job.error.lock() {
        *err = None;
    }
    if let Ok(mut d) = job.discovered.lock() {
        d.order.clear();
        d.seen.clear();
    }
    job.failed.store(false, Ordering::Release);
    job.done.store(false, Ordering::Release);
    job.cancelled.store(false, Ordering::Release);
    job.started.store(false, Ordering::Release);
    job.percent.store(0, Ordering::Release);
    job.members.store(0, Ordering::Release);
    enqueue_index(host.to_path_buf(), job);
    true
}

/// followup-2：当前状态栏文案是否属于「归档索引状态」——是则允许被下一次
/// poll_active 结果（进度/失败/完成/重排队）覆盖。防止 retry 的「已重新排队索引」
/// 挡住再次失败的信息。
pub fn is_archive_status_msg(msg: &str) -> bool {
    msg.starts_with("索引") || msg.starts_with("已重新排队索引")
}

/// IDX-4：主循环轮询——活动 tab 的**左/右栏**任一在归档视图时：索引完成 →
/// 刷新该栏列表；索引中 → 状态栏进度文案。返回 Some(msg) 由调用方决定是否
/// 覆盖状态栏。ARCHIVE-RIGHT：此前只检查左栏槽位，右栏进入归档时无进度、
/// 完成后也不刷新成员列表。
pub fn poll_active(
    state: &mut crate::state::AppState,
    config: &crate::config::Config,
) -> Option<String> {
    use crate::tab::Location;
    let tab = state.active_tab();
    let panes: [(bool, Option<std::path::PathBuf>); 2] = [
        (
            false,
            match &tab.location {
                Location::Archive { host, .. } => Some(host.clone()),
                _ => None,
            },
        ),
        (
            true,
            match &tab.right.location {
                Location::Archive { host, .. } => Some(host.clone()),
                _ => None,
            },
        ),
    ];
    if panes.iter().all(|(_, host)| host.is_none()) {
        return None;
    }
    let mut progress: Option<String> = None;
    let mut failure: Option<String> = None;
    let mut finished: Vec<std::path::PathBuf> = Vec::new();
    for (is_right, host) in panes.into_iter().filter_map(|(r, h)| h.map(|h| (r, h))) {
        let Some(job) = jobs().lock().ok().and_then(|m| m.get(&host).cloned()) else {
            continue;
        };
        let reload = |state: &mut crate::state::AppState| {
            let cfg = config.clone();
            let _ = if is_right {
                state.active_tab_mut().right.reload_current(cfg)
            } else {
                state.active_tab_mut().reload_current(cfg)
            };
        };
        if job.done.load(Ordering::Acquire) {
            // 完成：先重载对应栏条目再移除任务——归档位置 refresh 是 no-op，
            // 必须走 reload_current（否则需退出重进才见完整列表）；重载期间
            // 保留任务确保 process 内缓存/索引仍可取用。
            reload(state);
            let members = if is_right {
                state.active_tab().right.entries.len()
            } else {
                state.active_tab().entries.len()
            };
            progress = Some(format!("索引完成：{members} 个成员"));
            if !finished.contains(&host) {
                finished.push(host);
            }
        } else if job.failed.load(Ordering::Acquire) {
            // ARCHIVE-ERR-FIX：失败任务保留在注册表，状态列持续显示红色失败标记；
            // 状态栏给简短原因 + 慢路径提示，并提供 :archive-index retry 入口。
            failure.get_or_insert_with(|| failure_message(&job, &host));
        } else {
            let pct = job.percent.load(Ordering::Relaxed);
            let members = job.members.load(Ordering::Relaxed);
            let current_len = if is_right {
                state.active_tab().right.entries.len()
            } else {
                state.active_tab().entries.len()
            };
            if members != current_len {
                reload(state);
            }
            progress = Some(match queue_position(&host) {
                Some((pos, total)) => format!("排队等待 {pos}/{total}"),
                None => {
                    if job.kind == JobKind::Bz2 {
                        format!("索引中 · 成员 {members}")
                    } else {
                        format!("索引中 {pct}% · 成员 {members}")
                    }
                }
            });
        }
    }
    if !finished.is_empty() {
        if let Ok(mut map) = jobs().lock() {
            for host in &finished {
                map.remove(host);
            }
        }
        let mut msg = progress;
        crate::app::exec::resume_pending_archive(state, &mut msg);
        return msg.or(Some("索引完成".to_owned()));
    }
    failure.or(progress)
}

/// IDX-8：浏览目录完成后按配置预热——对**焦点栏**列表中的流式归档触发后台
/// 索引（不阻塞；已有任务/已缓存自动跳过）。返回触发的数量。
pub fn preindex_entries(state: &crate::state::AppState, _config: &crate::config::Config) -> usize {
    if !preindex_on_browse() {
        return 0;
    }
    let tab = state.active_tab();
    let base = match tab.focused_location() {
        crate::tab::Location::Physical(p) => p.clone(),
        _ => return 0,
    };
    let mut triggered = 0usize;
    for item in tab.focused_entries().iter().filter(|e| !e.is_dir) {
        let name = &item.name;
        let n = name.to_ascii_lowercase();
        if !(n.ends_with(".tar.gz")
            || n.ends_with(".tgz")
            || n.ends_with(".tar.xz")
            || n.ends_with(".tar.zst"))
        {
            continue;
        }
        let host = base.join(name);
        if cached_index_present(&host) {
            continue;
        }
        {
            if let Ok(map) = jobs().lock()
                && map.contains_key(&host)
            {
                continue;
            }
        }
        let _ = IndexedArchiveFs::open(&host);
        triggered += 1;
    }
    triggered
}

// ─── ISO 9660（IDX-6：isomage，零运行时依赖，不经 iluvatar） ────────────────

/// ISO 9660 虚拟浏览：open = 一次解析目录树（固定扇区直接 seek，无需索引）。
pub struct IsoFs {
    root: isomage::TreeNode,
    file: File,
    host: PathBuf,
}

impl IsoFs {
    pub fn open(host: &Path) -> std::io::Result<Self> {
        let file = File::open(host)?;
        let mut reader = std::io::BufReader::new(file.try_clone()?);
        let root = isomage::detect_and_parse_filesystem(&mut reader, &host.to_string_lossy())
            .map_err(|e| std::io::Error::other(e.to_string()))?;
        Ok(Self {
            root,
            file,
            host: host.to_path_buf(),
        })
    }

    /// 在内存树中按归档内路径（前缀匹配）找节点。
    fn find(&self, dir: &str, leaf: &str) -> Option<&isomage::TreeNode> {
        let dir = crate::archive::normalize_inner(dir);
        let mut cur = &self.root;
        for seg in dir.split('/').filter(|s| !s.is_empty()) {
            cur = cur.children.iter().find(|c| c.name == *seg)?;
        }
        cur.children.iter().find(|c| c.name == leaf)
    }
}

/// ISO 无 Unix 权限/时间——统一给默认值（IDX-6 权限降级，记 NOTES）。
fn iso_entry(e: &isomage::TreeNode, path: String) -> crate::archive::ArchiveEntry {
    crate::archive::ArchiveEntry {
        path,
        is_dir: e.is_directory,
        size: if e.is_directory { 0 } else { e.size },
        mtime: None,
        unix_mode: None,
    }
}

impl crate::archive::ArchiveFs for IsoFs {
    fn list(&self, dir: &str) -> std::io::Result<Vec<crate::archive::ArchiveEntry>> {
        let dir = crate::archive::normalize_inner(dir);
        let mut cur = &self.root;
        for seg in dir.split('/').filter(|s| !s.is_empty()) {
            match cur.children.iter().find(|c| c.name == *seg) {
                Some(d) if d.is_directory => cur = d,
                _ => {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::NotFound,
                        "ISO 目录不存在",
                    ));
                }
            }
        }
        Ok(cur
            .children
            .iter()
            .map(|c| {
                iso_entry(c, {
                    let mut p = dir.clone();
                    if !p.is_empty() && !p.ends_with('/') {
                        p.push('/');
                    }
                    p.push_str(&c.name);
                    p
                })
            })
            .collect())
    }

    fn read(&mut self, path: &str) -> std::io::Result<Vec<u8>> {
        let (dir, leaf) = crate::archive::split_parent(path).unwrap_or(("", path));
        let (is_dir, location, length) = {
            let node = self.find(dir, leaf).ok_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::NotFound, "ISO 条目不存在")
            })?;
            (node.is_directory, node.file_location, node.file_length)
        };
        if is_dir {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "目录不可读",
            ));
        }
        let mut out = Vec::new();
        self.file.seek(SeekFrom::Start(location.unwrap_or(0)))?;
        let remaining = length.unwrap_or(0) as usize;
        let mut buf = vec![0u8; remaining.min(1024 * 1024)];
        let mut left = remaining;
        while left > 0 {
            let n = self.file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            out.extend_from_slice(&buf[..n]);
            left -= n;
        }
        Ok(out)
    }

    /// UX-FIX-1220-8：ISO 成员流式落盘（直接 seek + 分块复制，不经内存缓冲）。
    fn copy_to(&mut self, path: &str, dest: &Path) -> std::io::Result<u64> {
        let (dir, leaf) = crate::archive::split_parent(path).unwrap_or(("", path));
        let (is_dir, location, length) = {
            let node = self.find(dir, leaf).ok_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::NotFound, "ISO 条目不存在")
            })?;
            (node.is_directory, node.file_location, node.file_length)
        };
        if is_dir {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "目录不可读",
            ));
        }
        self.file.seek(SeekFrom::Start(location.unwrap_or(0)))?;
        let mut out = std::fs::File::create(dest)?;
        let mut left = length.unwrap_or(0);
        let mut buf = vec![0u8; 1 << 20];
        let mut written = 0u64;
        while left > 0 {
            let want = left.min(buf.len() as u64) as usize;
            let n = self.file.read(&mut buf[..want])?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n])?;
            written += n as u64;
            left -= n as u64;
        }
        Ok(written)
    }

    fn metadata(&self, path: &str) -> std::io::Result<crate::archive::ArchiveEntry> {
        let (dir, leaf) = crate::archive::split_parent(path).unwrap_or(("", path));
        let node = self
            .find(dir, leaf)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "条目不存在"))?;
        Ok(iso_entry(
            node,
            path.split('/').skip(1).collect::<Vec<_>>().join("/"),
        ))
    }

    fn host(&self) -> &Path {
        &self.host
    }
}

/// 测试辅助：等待后台索引完成（小 fixture 索引 µs 级）。
#[cfg(test)]
pub fn wait_indexed(host: &Path) {
    for _ in 0..2000 {
        if let Some(j) = jobs().lock().ok().and_then(|m| m.get(host).cloned()) {
            while !j.done.load(Ordering::Acquire) && !j.failed.load(Ordering::Acquire) {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_badge_and_message_are_distinct_from_slow_format() {
        let dir = tempfile::TempDir::new().unwrap();
        let host = dir.path().join("bad.tar.gz");
        let job = IndexJob::new(JobKind::Iluvatar);
        *job.error.lock().unwrap() = Some("unexpected end of file".to_owned());
        *job.failure_kind.lock().unwrap() = classify_failure("unexpected end of file");
        job.failed.store(true, Ordering::Release);
        jobs().lock().unwrap().insert(host.clone(), job.clone());

        assert_eq!(
            badge_for(&host, "bad.tar.gz"),
            Some(BADGE_FAILED),
            "失败态必须返回独立 token"
        );
        let msg = failure_message(&job, &host);
        assert!(msg.contains("文件已损坏"), "{msg}");
        assert!(msg.contains("顺序解压"), "{msg}");
        assert!(msg.contains("retry"), "{msg}");
        assert!(msg.contains(&host.display().to_string()), "{msg}");

        // 渲染层映射：失败 token 显示红色 `!`，慢格式 `!` 仍为黄色。
        let [failed_cell, _] = crate::app::status_cell_spans(Some(BADGE_FAILED), None);
        assert_eq!(failed_cell.content, "!");
        assert_eq!(failed_cell.style.fg, Some(ratatui::style::Color::Red));
        let [slow_cell, _] = crate::app::status_cell_spans(Some("!"), None);
        assert_eq!(slow_cell.style.fg, Some(ratatui::style::Color::Yellow));

        jobs().lock().unwrap().remove(&host);
    }

    #[test]
    fn archive_status_msg_detection() {
        // followup-2：retry 的「已重新排队索引」也属归档索引状态，允许被失败信息覆盖。
        assert!(is_archive_status_msg("索引中 2% · 成员 834"));
        assert!(is_archive_status_msg("已重新排队索引"));
        assert!(is_archive_status_msg("索引失败：文件已损坏"));
        assert!(!is_archive_status_msg("已取消"));
        assert!(!is_archive_status_msg("已清理 3 个索引文件"));
    }

    #[test]
    fn retry_creates_job_when_none_exists() {
        // 无参/重生成：任务不存在时 retry 也能新建并重新排队。
        let dir = tempfile::TempDir::new().unwrap();
        let host = dir.path().join("fresh.tar.gz");
        std::fs::write(&host, b"x").unwrap();
        assert!(!jobs().lock().unwrap().contains_key(&host));
        assert!(retry_index(&host));
        assert!(jobs().lock().unwrap().contains_key(&host));
        jobs().lock().unwrap().remove(&host);
    }

    #[test]
    fn decoder_limit_failure_uses_limit_wording() {
        // FIX-A1：不得把所有失败都写成「文件已损坏」。
        assert_eq!(
            classify_failure("block: huffman bitstream truncated"),
            FailureKind::DecoderLimit
        );
        assert_eq!(
            classify_failure("gzip: unexpected end of file"),
            FailureKind::Damaged
        );
        let dir = tempfile::TempDir::new().unwrap();
        let host = dir.path().join("limited.tar.bz2");
        let job = IndexJob::new(JobKind::Bz2);
        *job.failure_kind.lock().unwrap() = classify_failure("huffman bitstream truncated");
        let msg = failure_message(&job, &host);
        assert!(msg.contains("解码器限制"), "{msg}");
        assert!(!msg.contains("文件已损坏"), "{msg}");
    }

    #[test]
    fn retry_resets_failed_job() {
        let dir = tempfile::TempDir::new().unwrap();
        let host = dir.path().join("retry.tar.gz");
        let job = IndexJob::new(JobKind::Iluvatar);
        job.failed.store(true, Ordering::Release);
        job.started.store(true, Ordering::Release);
        jobs().lock().unwrap().insert(host.clone(), job.clone());

        assert!(retry_index(&host));
        assert!(!job.failed.load(Ordering::Acquire));
        assert!(!job.done.load(Ordering::Acquire));
        assert!(job.error.lock().unwrap().is_none());

        // 清掉测试任务，避免其后台线程污染其它测试。
        job.cancelled.store(true, Ordering::Release);
        jobs().lock().unwrap().remove(&host);
    }

    #[test]
    fn clear_jobs_drops_done_but_keeps_building() {
        let dir = tempfile::TempDir::new().unwrap();
        let done_host = dir.path().join("done.tar.gz");
        let busy_host = dir.path().join("busy.tar.gz");
        let done = IndexJob::new(JobKind::Iluvatar);
        done.done.store(true, Ordering::Release);
        let busy = IndexJob::new(JobKind::Iluvatar);
        {
            let mut map = jobs().lock().unwrap();
            map.insert(done_host.clone(), done);
            map.insert(busy_host.clone(), busy);
        }
        clear_jobs();
        let map = jobs().lock().unwrap();
        assert!(!map.contains_key(&done_host));
        assert!(map.contains_key(&busy_host));
        drop(map);
        jobs().lock().unwrap().remove(&busy_host);
    }

    #[test]
    fn single_index_delete_and_status_lists_cache() {
        let dir = tempfile::TempDir::new().unwrap();
        let host = dir.path().join("a.tar.gz");
        std::fs::write(&host, b"x").unwrap();
        let cache = dir.path().join("cache");
        std::fs::create_dir_all(&cache).unwrap();
        let key = cache_key(&host);
        std::fs::write(cache.join(format!("{key}.idx")), b"fake").unwrap();
        std::fs::write(cache.join(format!("{key}.bz2list")), b"fake").unwrap();

        let rows = index_status_from(Some(&cache));
        assert!(
            rows.iter()
                .any(|r| r.contains("缓存") && r.contains(".idx"))
        );
        assert!(rows.iter().any(|r| r.contains(".bz2list")));

        assert_eq!(delete_index_in(&cache, &host).unwrap(), 2);
        assert!(
            index_status_from(Some(&cache))
                .iter()
                .all(|r| !r.contains("缓存"))
        );
    }

    #[test]
    fn cache_key_changes_with_mtime() {
        let dir = tempfile::TempDir::new().unwrap();
        let p = dir.path().join("a.tar.gz");
        std::fs::write(&p, b"x").unwrap();
        let k1 = cache_key(&p);
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&p, b"xx").unwrap();
        let k2 = cache_key(&p);
        assert_ne!(k1, k2, "内容变化（mtime+size）应换键");
    }

    #[test]
    fn partial_list_is_tree_shaped() {
        let paths = vec![
            "root.txt".to_owned(),
            "dir/a.txt".to_owned(),
            "dir/sub/b.txt".to_owned(),
        ];
        let root: Vec<String> = partial_list(&paths, "")
            .into_iter()
            .map(|e| format!("{}{}", e.path, if e.is_dir { "/" } else { "" }))
            .collect();
        assert_eq!(root, vec!["dir/", "root.txt"], "根只显示直接子项");
        let dir: Vec<String> = partial_list(&paths, "dir")
            .into_iter()
            .map(|e| format!("{}{}", e.path, if e.is_dir { "/" } else { "" }))
            .collect();
        assert_eq!(dir, vec!["dir/a.txt", "dir/sub/"], "子目录只显示其成员");
    }

    #[test]
    fn bz2_blocks_cache_roundtrip_and_corrupt() {
        let dir = tempfile::TempDir::new().unwrap();
        let host = dir.path().join("a.tar.bz2");
        std::fs::write(&host, b"x").unwrap();
        let blocks = vec![
            bzip2_rs::BlockSpan {
                comp_bit_start: 32,
                comp_bit_end: 2159,
                uncomp_start: 0,
                uncomp_len: 10240,
            },
            bzip2_rs::BlockSpan {
                comp_bit_start: 2159,
                comp_bit_end: 2239,
                uncomp_start: 10240,
                uncomp_len: 12,
            },
        ];
        write_bz2_blocks_at(dir.path(), &host, &blocks, 9).unwrap();
        let (got, blocksize) = read_bz2_blocks_at(dir.path(), &host).unwrap();
        assert_eq!(blocksize, 9);
        assert_eq!(got.len(), 2);
        assert_eq!(got[1].comp_bit_start, 2159);
        assert_eq!(got[1].uncomp_start, 10240);
        assert_eq!(got[1].uncomp_len, 12);
        let path = bz2_blocks_path_in(dir.path(), &host);
        std::fs::write(&path, b"bad").unwrap();
        assert!(read_bz2_blocks_at(dir.path(), &host).is_none());
        assert!(!path.exists(), "损坏 block 缓存应删除");
    }

    #[test]
    fn bz2_list_cache_roundtrip_and_corrupt() {
        let dir = tempfile::TempDir::new().unwrap();
        let host = dir.path().join("a.tar.bz2");
        std::fs::write(&host, b"x").unwrap();
        let entries = vec![
            crate::archive::TarScanEntry {
                path: "dir".to_owned(),
                is_dir: true,
                size: 0,
                mtime: None,
                unix_mode: None,
                pos: 0,
            },
            crate::archive::TarScanEntry {
                path: "dir/file.txt".to_owned(),
                is_dir: false,
                size: 42,
                mtime: Some(123),
                unix_mode: Some(0o644),
                pos: 512,
            },
        ];
        write_bz2_list_at(dir.path(), &host, &entries).unwrap();
        let got = read_bz2_list_at(dir.path(), &host).unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!(got[1].path, "dir/file.txt");
        assert_eq!(got[1].pos, 512);
        assert_eq!(got[1].size, 42);
        assert_eq!(got[1].mtime, Some(123));
        assert_eq!(got[1].unix_mode, Some(0o644));
        // 损坏缓存 → 删除并返回 None。
        let path = bz2_list_path_in(dir.path(), &host);
        std::fs::write(&path, b"bad magic").unwrap();
        assert!(read_bz2_list_at(dir.path(), &host).is_none());
        assert!(!path.exists(), "损坏缓存应删除");
    }

    #[test]
    fn archive_index_prunes_to_limit() {
        let dir = tempfile::TempDir::new().unwrap();
        for i in 0..3 {
            let ext = if i == 0 { "bz2list" } else { "idx" };
            std::fs::write(dir.path().join(format!("{i}.{ext}")), b"x").unwrap();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let removed = prune_cache_at(dir.path(), 2).unwrap();
        assert_eq!(removed, 1, "超过上限删除最旧 1 个");
        let total: u64 = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.metadata().unwrap().len())
            .sum();
        assert!(total <= 2, "修剪后总大小不超上限: {total}");
    }

    #[test]
    fn archive_cache_root_requires_xdg_or_home() {
        use std::ffi::OsStr;
        let xdg = OsStr::new("/tmp/xdg-cache");
        let home = OsStr::new("/tmp/home");
        let home_cache = PathBuf::from(home).join(".cache");
        assert_eq!(
            cache_root_from(Some(xdg), Some(home)).unwrap(),
            PathBuf::from(xdg),
            "XDG 非空优先"
        );
        assert_eq!(
            cache_root_from(Some(OsStr::new("")), Some(home)).unwrap(),
            home_cache,
            "XDG 为空回退 HOME/.cache"
        );
        assert_eq!(
            cache_root_from(None, Some(home)).unwrap(),
            home_cache,
            "XDG 未设置回退 HOME/.cache"
        );
        assert!(
            cache_root_from(None, None).is_err(),
            "两者皆无必须报可读错误，不写相对路径"
        );
        assert!(
            cache_root_from(Some(OsStr::new("")), Some(OsStr::new(""))).is_err(),
            "空 HOME 同样报错"
        );
    }

    #[test]
    fn clear_cache_removes_files() {
        let dir = tempfile::TempDir::new().unwrap();
        let cache = dir.path().join("archive-index");
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::write(cache.join("a.idx"), b"junk").unwrap();
        std::fs::write(cache.join("b.idx"), b"junk").unwrap();
        let n = clear_cache_at(&cache).unwrap();
        assert_eq!(n, 2, "清点删除的索引文件数");
        assert!(!cache.exists(), "缓存目录应被删除");
    }

    /// IDX-DUP：构造单成员大 tar.gz（不可压缩数据，触发多次进度回调）。
    fn write_big_single_member_gz(path: &Path, size: usize) {
        let file = File::create(path).unwrap();
        let enc = flate2::write::GzEncoder::new(file, flate2::Compression::default());
        let mut b = tar::Builder::new(enc);
        let mut data = vec![0u8; size];
        let mut x = 0x9e37_79b9u32;
        for byte in data.iter_mut() {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            *byte = x as u8;
        }
        let mut hdr = tar::Header::new_gnu();
        hdr.set_path("member.bin").unwrap();
        hdr.set_size(data.len() as u64);
        hdr.set_cksum();
        b.append(&hdr, data.as_slice()).unwrap();
        b.into_inner().unwrap().finish().unwrap();
    }

    // UX-FIX-1220-7：进入归档 VFS 后 poll_active 必须立即回报进度，并在 done
    // 后自行刷新列表（无需退出重进）。
    #[test]
    fn ux_fix_1220_7_poll_active_reports_progress_and_reloads_on_done() {
        let dir = tempfile::TempDir::new().unwrap();
        let p = dir.path().join("big.tar.gz");
        write_big_single_member_gz(&p, 16 * 1024 * 1024);
        let _ = fs::remove_file(cache_path(&p).unwrap());
        let mut state = crate::state::AppState::new(
            crate::tab::Tab::from_physical(dir.path(), crate::config::Config::default()).unwrap(),
        );
        let idx = state
            .active_tab()
            .entries
            .iter()
            .position(|e| e.name == "big.tar.gz")
            .unwrap();
        state.active_tab_mut().cursor = idx;
        let cfg = crate::config::Config::default();
        let mut msg = None;
        crate::app::exec::open_selected(&mut state, &mut msg);
        assert!(
            matches!(
                state.active_tab().location,
                crate::tab::Location::Archive { .. }
            ),
            "应已进入归档 VFS: {:?}",
            state.active_tab().location
        );
        let mut saw_progress = false;
        let mut done = None;
        for _ in 0..4000 {
            if let Some(m) = poll_active(&mut state, &cfg) {
                if m.starts_with("索引中") {
                    saw_progress = true;
                }
                if m.starts_with("索引完成") {
                    done = Some(m);
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(saw_progress, "索引期间应返回进度文案");
        assert!(done.is_some(), "索引完成应返回完成文案");
        let names: Vec<String> = state
            .active_tab()
            .entries
            .iter()
            .map(|e| e.name.clone())
            .collect();
        assert!(
            names.iter().any(|n| n == "member.bin"),
            "完成刷新后无需重进即见成员，实际 {names:?}"
        );
        let _ = fs::remove_file(cache_path(&p).unwrap());
    }

    #[test]
    fn archive_right_pane_poll_reports_progress_and_reloads_on_done() {
        // ARCHIVE-RIGHT：右栏进入归档 VFS 时，poll_active 同样要回报进度并在
        // 完成后刷新右栏成员列表（此前只看左栏槽位）。
        let dir = tempfile::TempDir::new().unwrap();
        let p = dir.path().join("big.tar.gz");
        write_big_single_member_gz(&p, 16 * 1024 * 1024);
        let _ = fs::remove_file(cache_path(&p).unwrap());
        let mut state = crate::state::AppState::new(
            crate::tab::Tab::from_physical(dir.path(), crate::config::Config::default()).unwrap(),
        );
        state.active_tab_mut().right =
            crate::tab::Pane::from_physical(dir.path(), crate::config::Config::default()).unwrap();
        state.active_tab_mut().focus = crate::tab::Focus::Right;
        let idx = state
            .active_tab()
            .right
            .entries
            .iter()
            .position(|e| e.name == "big.tar.gz")
            .unwrap();
        state.active_tab_mut().right.cursor = idx;
        let cfg = crate::config::Config::default();
        let mut msg = None;
        crate::app::exec::open_selected(&mut state, &mut msg);
        assert!(
            matches!(
                state.active_tab().right.location,
                crate::tab::Location::Archive { .. }
            ),
            "右栏应已进入归档 VFS: {:?}",
            state.active_tab().right.location
        );
        let mut saw_progress = false;
        let mut done = None;
        for _ in 0..4000 {
            if let Some(m) = poll_active(&mut state, &cfg) {
                if m.starts_with("索引中") {
                    saw_progress = true;
                }
                if m.starts_with("索引完成") {
                    done = Some(m);
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(saw_progress, "右栏索引期间应返回进度文案");
        assert!(done.is_some(), "右栏索引完成应返回完成文案");
        let names: Vec<String> = state
            .active_tab()
            .right
            .entries
            .iter()
            .map(|e| e.name.clone())
            .collect();
        assert!(
            names.iter().any(|n| n == "member.bin"),
            "完成刷新后右栏无需重进即见成员，实际 {names:?}"
        );
        let _ = fs::remove_file(cache_path(&p).unwrap());
    }

    #[test]
    fn archive_preview_members_merge_dir_and_trailing_slash() {
        let merged = merge_members(vec![
            ("bin".to_owned(), true),
            ("bin/".to_owned(), true),
            ("bin/app.js".to_owned(), false),
            ("a.txt".to_owned(), false),
        ]);
        assert_eq!(
            merged,
            vec![
                ("a.txt".to_owned(), false),
                ("bin".to_owned(), true),
                ("bin/app.js".to_owned(), false),
            ]
        );
    }

    #[test]
    fn archive_right_parent_row_renders_index_progress() {
        use crate::tab::Location;
        let dir = tempfile::TempDir::new().unwrap();
        let host = dir.path().join("pending.tar.xz");
        std::fs::write(&host, b"x").unwrap();
        {
            let mut map = jobs().lock().unwrap();
            map.insert(host.clone(), IndexJob::new(JobKind::Iluvatar));
        }
        let mut state = crate::state::AppState::new(
            crate::tab::Tab::from_physical(dir.path(), crate::config::Config::default()).unwrap(),
        );
        state.active_tab_mut().right.location = Location::Archive {
            host: host.clone(),
            inner: std::path::PathBuf::new(),
        };
        state.active_tab_mut().focus = crate::tab::Focus::Right;
        let area = ratatui::layout::Rect::new(0, 0, 100, 30);
        let render_row = |state: &crate::state::AppState| {
            let backend = ratatui::backend::TestBackend::new(area.width, area.height);
            let mut terminal = ratatui::Terminal::new(backend).unwrap();
            terminal
                .draw(|f| crate::app::render(f, state, &crate::app::InputMode::Normal, None))
                .unwrap();
            let buf = terminal.backend().buffer().clone();
            let [_, _, right, _] =
                crate::app::pane_layout(area, crate::config::LayoutMode::Dual, false);
            let inner = crate::app::left_list_area(state.config.ui.pane_borders, right);
            (inner.x..inner.x + inner.width)
                .map(|x| buf[(x, inner.y)].symbol())
                .collect::<String>()
                .replace(' ', "")
        };
        // 排队等待：显示当前位置/总数。
        queue_push(&host);
        let row = render_row(&state);
        assert!(
            row.contains("排队等待"),
            "右栏 `..` 行应显示排队信息: {row:?}"
        );
        // 轮到执行：切换为索引进度。
        queue_remove(&host);
        let row = render_row(&state);
        assert!(
            row.contains("索引中"),
            "右栏 `..` 行应显示索引进度: {row:?}"
        );
        jobs().lock().unwrap().remove(&host);
    }

    #[test]
    fn index_queue_position_advances_fifo() {
        let mut q = IndexQueue::default();
        let a = PathBuf::from("/tmp/queue-a.tar.xz");
        let b = PathBuf::from("/tmp/queue-b.tar.xz");
        q.push(&a);
        q.push(&b);
        q.push(&b); // 同一 host 去重
        assert_eq!(q.position(&a), Some((1, 2)));
        assert_eq!(q.position(&b), Some((2, 2)));
        q.remove(&a);
        assert_eq!(q.position(&b), Some((1, 1)), "前面完成后自动前移");
        q.remove(&b);
        assert_eq!(q.position(&b), None);
    }

    #[test]
    fn archive_poll_active_queued_shows_queue_position() {
        use crate::tab::Location;
        let dir = tempfile::TempDir::new().unwrap();
        let host = dir.path().join("queued.tar.xz");
        std::fs::write(&host, b"x").unwrap();
        {
            jobs()
                .lock()
                .unwrap()
                .insert(host.clone(), IndexJob::new(JobKind::Iluvatar));
            queue_push(&host);
        }
        let mut state = crate::state::AppState::new(
            crate::tab::Tab::from_physical(dir.path(), crate::config::Config::default()).unwrap(),
        );
        state.active_tab_mut().right.location = Location::Archive {
            host: host.clone(),
            inner: std::path::PathBuf::new(),
        };
        // 刚进入归档：列表为空，poll 不会触发重载（假任务没有真实工作线程，
        // 重载会把它当作未启动任务再次入队）。
        state.active_tab_mut().right.entries.clear();
        let msg = poll_active(&mut state, &crate::config::Config::default()).unwrap();
        assert!(msg.starts_with("排队等待"), "{msg}");
        queue_remove(&host);
        jobs().lock().unwrap().remove(&host);
    }

    #[test]
    fn idxdup_discovered_members_are_unique() {
        use crate::archive::ArchiveFs as _;
        let dir = tempfile::TempDir::new().unwrap();
        let p = dir.path().join("big.tar.gz");
        write_big_single_member_gz(&p, 4 * 1024 * 1024);
        let _fs = IndexedArchiveFs::open(&p).unwrap();
        wait_indexed(&p);
        let disc = discovered_members(&p);
        assert_eq!(
            disc,
            vec!["member.bin".to_owned()],
            "同一成员在部分列表中只出现一次；实际 {} 条",
            disc.len()
        );
        // 完整索引（缓存命中）同样只出现一次。
        let fs = IndexedArchiveFs::open(&p).unwrap();
        let entries = fs.list("").unwrap();
        let files: Vec<_> = entries.iter().filter(|e| !e.is_dir).collect();
        assert_eq!(files.len(), 1, "完整列表成员数");
        assert_eq!(files[0].path, "member.bin");
        let _ = fs::remove_file(cache_path(&p).unwrap());
    }

    #[test]
    fn idxdup_full_list_has_unique_paths() {
        use crate::archive::ArchiveFs as _;
        let dir = tempfile::TempDir::new().unwrap();
        let plain = dir.path().join("a.tar");
        crate::archive::make_test_tar(&plain, false);
        let p = dir.path().join("a.tar.gz");
        let mut f = std::fs::File::open(&plain).unwrap();
        let mut gz = flate2::write::GzEncoder::new(
            std::fs::File::create(&p).unwrap(),
            flate2::Compression::default(),
        );
        let _ = std::io::copy(&mut f, &mut gz);
        gz.finish().unwrap();
        drop(f);
        let _fs = IndexedArchiveFs::open(&p).unwrap();
        wait_indexed(&p);
        let fs = IndexedArchiveFs::open(&p).unwrap();
        let entries = fs.list("").unwrap();
        let mut paths: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
        paths.sort_unstable();
        let mut dedup = paths.clone();
        dedup.dedup();
        assert_eq!(paths, dedup, "完整列表路径重复: {paths:?}");
        let _ = fs::remove_file(cache_path(&p).unwrap());
    }

    #[test]
    fn idxdup_multi_member_list_no_duplicates() {
        use crate::archive::ArchiveFs as _;
        let dir = tempfile::TempDir::new().unwrap();
        let p = dir.path().join("many.tar.gz");
        let file = File::create(&p).unwrap();
        let enc = flate2::write::GzEncoder::new(file, flate2::Compression::default());
        let mut b = tar::Builder::new(enc);
        for i in 0..120 {
            let data = b"x";
            let mut hdr = tar::Header::new_gnu();
            hdr.set_path(format!("file-{i:03}.txt")).unwrap();
            hdr.set_size(1);
            hdr.set_cksum();
            b.append(&hdr, &data[..]).unwrap();
        }
        b.into_inner().unwrap().finish().unwrap();
        let _fs = IndexedArchiveFs::open(&p).unwrap();
        wait_indexed(&p);
        let fs = IndexedArchiveFs::open(&p).unwrap();
        let entries = fs.list("").unwrap();
        let mut paths: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
        paths.sort_unstable();
        let mut dedup = paths.clone();
        dedup.dedup();
        assert_eq!(paths.len(), 120, "120 成员应全部列出");
        assert_eq!(
            paths,
            dedup,
            "多成员列表存在重复: {} vs {}",
            paths.len(),
            dedup.len()
        );
        let _ = fs::remove_file(cache_path(&p).unwrap());
    }

    #[test]
    fn ux_fix_1220_dot_slash_tar_paths_normalized() {
        use crate::archive::ArchiveFs as _;
        let dir = tempfile::TempDir::new().unwrap();
        let p = dir.path().join("dot.tar.gz");
        // `tar czf x.tgz .` 产物：条目带 `./` 前缀（含根目录条目 `./`）。
        let file = File::create(&p).unwrap();
        let enc = flate2::write::GzEncoder::new(file, flate2::Compression::default());
        let mut b = tar::Builder::new(enc);
        let mut root = tar::Header::new_gnu();
        root.set_entry_type(tar::EntryType::Directory);
        root.set_path("./").unwrap();
        root.set_size(0);
        root.set_cksum();
        b.append(&root, std::io::empty()).unwrap();
        for name in ["./navop", "./navop.portable"] {
            let mut hdr = tar::Header::new_gnu();
            hdr.set_path(name).unwrap();
            hdr.set_size(1);
            hdr.set_cksum();
            b.append(&hdr, &b"x"[..]).unwrap();
        }
        b.into_inner().unwrap().finish().unwrap();

        let _fs = IndexedArchiveFs::open(&p).unwrap();
        wait_indexed(&p);
        let fs = IndexedArchiveFs::open(&p).unwrap();
        let entries = fs.list("").unwrap();
        let names: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
        assert!(names.contains(&"navop"), "根列表应含 navop，实际 {names:?}");
        assert!(
            names.contains(&"navop.portable"),
            "根列表应含 navop.portable，实际 {names:?}"
        );
        assert!(!names.contains(&"."), "不得出现 . 目录: {names:?}");
        // read/metadata 查询回退 `./` 前缀。
        let meta = fs.metadata("navop").unwrap();
        assert!(!meta.is_dir);
        let _ = fs::remove_file(cache_path(&p).unwrap());
    }

    #[test]
    fn indexed_open_missing_archive_fails_cleanly() {
        let dir = tempfile::TempDir::new().unwrap();
        let p = dir.path().join("nope.tar.gz");
        match IndexedArchiveFs::open(&p) {
            Ok(_) => panic!("缺失归档不应打开成功"),
            Err(e) => assert_eq!(e.kind(), std::io::ErrorKind::NotFound),
        }
    }

    #[test]
    fn iso_open_missing_fails_cleanly() {
        let dir = tempfile::TempDir::new().unwrap();
        let p = dir.path().join("nope.iso");
        match IsoFs::open(&p) {
            Ok(_) => panic!("缺失 ISO 不应打开成功"),
            Err(e) => assert!(matches!(
                e.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::InvalidData
            )),
        }
    }
}

/// IDX-UI-2：`..` 行进度文案（spinner 由渲染层加盲文）。等待解码时显示
/// 队列位置 `排队等待 index/total`，轮到时自动切换为百分比/成员进度。
pub fn indexing_hint(host: &Path) -> Option<String> {
    let j = jobs().lock().ok()?.get(host).cloned()?;
    if j.done.load(Ordering::Acquire) || j.failed.load(Ordering::Acquire) {
        return None;
    }
    if let Some((pos, total)) = queue_position(host) {
        return Some(format!("排队等待 {pos}/{total}"));
    }
    Some(if j.kind == JobKind::Bz2 {
        format!("索引中 · 成员 {}", j.members.load(Ordering::Relaxed))
    } else {
        format!(
            "索引中 {}% · 成员 {}",
            j.percent.load(Ordering::Relaxed),
            j.members.load(Ordering::Relaxed)
        )
    })
}

#[cfg(test)]
mod badge_tests {
    use super::*;
    #[test]
    fn badge_states() {
        // zip 无角标。
        assert_eq!(badge_for(std::path::Path::new("x.zip"), "x.zip"), None);
        // 流式归档未索引 → 不显示角标（FIX-IDX-BADGE 契约变更）。
        let dir = tempfile::TempDir::new().unwrap();
        let plain = dir.path().join("a.tar");
        crate::archive::make_test_tar(&plain, false);
        let p = dir.path().join("a.tar.gz");
        let mut f = std::fs::File::open(&plain).unwrap();
        let mut gz = flate2::write::GzEncoder::new(
            std::fs::File::create(&p).unwrap(),
            flate2::Compression::default(),
        );
        let _ = std::io::copy(&mut f, &mut gz);
        gz.finish().unwrap();
        drop(f);
        assert_eq!(badge_for(&p, "a.tar.gz"), Some("○"), "未索引显示 ○");
        // 索引完成 → ✓。
        let _fs = IndexedArchiveFs::open(&p).unwrap();
        wait_indexed(&p);
        assert_eq!(badge_for(&p, "a.tar.gz"), Some("✓"));
        // SCROLL-FIX：无进程内任务（重启后）走磁盘缓存轻量探测仍显示 ✓。
        jobs().lock().unwrap().remove(&p);
        assert_eq!(badge_for(&p, "a.tar.gz"), Some("✓"));
    }

    #[test]
    fn scroll_fix_cached_index_probe_is_header_only() {
        let dir = tempfile::TempDir::new().unwrap();
        let host = dir.path().join("big.tar.xz");
        std::fs::write(&host, b"not-an-archive").unwrap();
        let cache = cache_path_in(dir.path(), &host);
        assert!(
            !cached_index_present_in(dir.path(), &host),
            "无缓存文件应为未索引"
        );
        // 仅合法前缀 + 尾随垃圾：完整反序列化会失败，但状态列只做头探测，
        // 不应读取/解析 68MB 级负载（真正打开时 read_cached 会校验并删除）。
        let mut fake = b"STRIDX\0\x01".to_vec();
        fake.extend_from_slice(&[0u8; 4096]);
        std::fs::write(&cache, &fake).unwrap();
        assert!(
            cached_index_present_in(dir.path(), &host),
            "合法前缀应判为已缓存（O(1) 探测，不解析负载）"
        );
        std::fs::write(&cache, b"BADMAGIC").unwrap();
        assert!(
            !cached_index_present_in(dir.path(), &host),
            "非法前缀不得误报已索引"
        );
    }
    #[test]
    fn slow_format_badge() {
        // bz2 有后台成员索引（○），rar 走 VFS 成员头（无索引列）。
        assert_eq!(
            badge_for(std::path::Path::new("x.tar.bz2"), "x.tar.bz2"),
            Some("○")
        );
        assert_eq!(badge_for(std::path::Path::new("x.rar"), "x.rar"), None);
    }

    #[test]
    fn perfp_deb_index_members_read_without_opening_host() {
        let dir = tempfile::TempDir::new().unwrap();
        let fixture = dir.path().join("fixture.tar.gz");
        let mut tar_bytes = Vec::new();
        {
            use flate2::write::GzEncoder;
            let encoder = GzEncoder::new(&mut tar_bytes, flate2::Compression::fast());
            let mut builder = tar::Builder::new(encoder);
            let mut header = tar::Header::new_gnu();
            header.set_size(4);
            header.set_mode(0o644);
            header.set_cksum();
            builder
                .append_data(&mut header, "inside.txt", &b"data"[..])
                .unwrap();
            builder.into_inner().unwrap().finish().unwrap();
        }
        std::fs::write(&fixture, &tar_bytes).unwrap();
        let size = std::fs::metadata(&fixture).unwrap().len();
        let mut file = std::fs::File::open(&fixture).unwrap();
        let index =
            Archive::build_index_with_strategy(&mut file, size, BudgetRatio::new(0.02), |_| true)
                .unwrap();

        // host 是不可解码的假 deb；成员表只从注入目录里的 .idx 读取。
        let host = dir.path().join("pkg.deb");
        std::fs::write(&host, b"not a real deb").unwrap();
        std::fs::write(cache_path_in(dir.path(), &host), index.to_bytes().unwrap()).unwrap();
        let members = preview_members_in(dir.path(), &host).expect("索引应可读");
        assert!(
            members
                .iter()
                .any(|(p, is_dir)| p == "inside.txt" && !is_dir),
            "成员应来自索引: {members:?}"
        );
        assert!(
            preview_members_in(dir.path(), &dir.path().join("missing.deb")).is_none(),
            "无索引不应返回成员"
        );
    }

    #[test]
    fn perfp_preview_index_request_dedups_and_skips_non_indexable() {
        let dir = tempfile::TempDir::new().unwrap();
        let host = dir.path().join("dwell.tar.gz");
        std::fs::write(&host, b"junk").unwrap();
        assert!(request_preview_index(&host), "首次停留请求应入队");
        assert!(!request_preview_index(&host), "已入队不得重复排队");
        cancel_index(&host);
        let plain = dir.path().join("plain.zip");
        std::fs::write(&plain, b"junk").unwrap();
        assert!(
            !request_preview_index(&plain),
            "无需索引的格式不应因停留入队"
        );
    }
}
