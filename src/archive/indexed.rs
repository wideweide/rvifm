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
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use iluvatar::sync::Archive;
use iluvatar::{BudgetRatio, IndexProgress};

/// 一次后台索引任务（跨线程共享进度/完成态）。
struct IndexJob {
    done: AtomicBool,
    failed: AtomicBool,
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
    fn new() -> Arc<Self> {
        Arc::new(Self {
            done: AtomicBool::new(false),
            failed: AtomicBool::new(false),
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

/// 缓存开关（run 启动时按 `[archive] index_cache` 设置；默认开启）。
static CACHE_ENABLED: OnceLock<bool> = OnceLock::new();

/// IDX-8：run 启动时调用——按配置设置缓存开关与预热开关。
pub fn configure_archive_cache(cache_enabled: bool) {
    let _ = CACHE_ENABLED.set(cache_enabled);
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
    Ok(cache_dir()?.join(format!("{}.idx", cache_key(host))))
}

/// 读取缓存索引；损坏/版本不匹配返回 None（调用方删除重建）。
fn read_cached(host: &Path) -> Option<Vec<u8>> {
    if !CACHE_ENABLED.get().copied().unwrap_or(true) {
        return None;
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

/// 写入缓存（临时文件 + rename，避免半成品）。
fn write_cached(host: &Path, index: &iluvatar::ArchiveIndex) -> std::io::Result<()> {
    if !CACHE_ENABLED.get().copied().unwrap_or(true) {
        return Ok(());
    }
    let dir = cache_dir()?;
    fs::create_dir_all(&dir)?;
    let path = cache_path(host)?;
    let tmp = dir.join(format!("{}.tmp", cache_key(host)));
    let bytes = index
        .to_bytes()
        .map_err(|e| std::io::Error::other(e.to_string()))?;
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, &path)?;
    Ok(())
}

/// IDX-3：手动清理入口（`:archive-index clear`）——删除整个缓存目录。
pub fn clear_cache() -> std::io::Result<usize> {
    clear_cache_at(&cache_dir()?)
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

/// iluvatar 条目 → ArchiveEntry（mtime/mode 直接来自索引，比 TarFs 更全）。
fn map_entry(e: &iluvatar::IndexEntry) -> crate::archive::ArchiveEntry {
    use iluvatar::EntryType;
    let is_dir = matches!(e.entry_type, EntryType::Directory);
    crate::archive::ArchiveEntry {
        path: e.path.clone(),
        is_dir,
        size: e.size,
        mtime: Some(e.mtime),
        unix_mode: Some(e.mode & 0o7777),
    }
}

/// IDX-2：流式归档索引后端。`inner` 为 None 表示已就绪；索引期间 list() 空。
pub struct IndexedArchiveFs {
    inner: Option<Archive<File>>,
    host: PathBuf,
    job: Option<Arc<IndexJob>>,
}

impl IndexedArchiveFs {
    /// 打开：缓存命中 → from_parts；未命中 → 后台建索引（先返回空列表）。
    pub fn open(host: &Path) -> std::io::Result<Self> {
        if fs::metadata(host).is_err() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "归档文件不存在",
            ));
        }
        if let Some(bytes) = read_cached(host) {
            let file = File::open(host)?;
            let index = iluvatar::ArchiveIndex::from_bytes(&bytes)
                .map_err(|e| std::io::Error::other(e.to_string()))?;
            return Ok(Self {
                inner: Some(Archive::from_parts(file, index)),
                host: host.to_path_buf(),
                job: None,
            });
        }
        // 注册表去重：同 host 已有任务则挂到同一 job。
        let job = {
            let mut map = jobs().lock().expect("JOBS 锁中毒");
            let job = map
                .entry(host.to_path_buf())
                .or_insert_with(IndexJob::new)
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
            let host = host.to_path_buf();
            let job_t = job.clone();
            std::thread::spawn(move || build_index_thread(host, job_t));
        }
        Ok(Self {
            inner: None,
            host: host.to_path_buf(),
            job: Some(job),
        })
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

/// 后台线程：全量索引遍（BudgetRatio(0.02) 封顶 xz/zstd）→ 落盘 → done。
fn build_index_thread(host: PathBuf, job: Arc<IndexJob>) {
    let result = (|| -> std::io::Result<()> {
        let size = fs::metadata(&host)?.len();
        let mut file = File::open(&host)?;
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
                if let Some(path) = &p.last_entry_path
                    && last_path.as_deref() != Some(path.as_str())
                {
                    last_path = Some(path.clone());
                    if let Ok(mut d) = job.discovered.lock() {
                        new_member = d.push(path);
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
        write_cached(&host, &index)?;
        Ok(())
    })();
    match result {
        Ok(()) => {
            job.done.store(true, Ordering::Release);
        }
        Err(e) => {
            job.failed.store(true, Ordering::Release);
            crate::perf_log::record("idx_index_failed", || format!("\"err\":\"{e}\""));
        }
    }
}

impl crate::archive::ArchiveFs for IndexedArchiveFs {
    fn list(&self, dir: &str) -> std::io::Result<Vec<crate::archive::ArchiveEntry>> {
        let dir = crate::archive::normalize_inner(dir);
        // IDX-UI-2：索引中——已发现成员先展示（discovered），无 inner。
        if self.inner.is_none() {
            let disc = crate::archive::discovered_members(&self.host);
            if disc.is_empty() {
                return Ok(Vec::new());
            }
            return Ok(disc
                .iter()
                .map(|path| crate::archive::ArchiveEntry {
                    path: path.clone(),
                    is_dir: false,
                    size: 0,
                    mtime: None,
                    unix_mode: None,
                })
                .collect());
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
        for d in dirs {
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
        let Some(archive) = self.inner.as_mut() else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "归档索引尚未完成",
            ));
        };
        archive
            .read_file(path)
            .map_err(|e| std::io::Error::other(e.to_string()))
    }

    fn metadata(&self, path: &str) -> std::io::Result<crate::archive::ArchiveEntry> {
        let Some(archive) = self.inner.as_ref() else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "归档索引尚未完成",
            ));
        };
        archive
            .entry(path)
            .map(map_entry)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "条目不存在"))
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
        || n.ends_with(".deb")
}

/// IDX-UI-1：慢格式（tar.bz2 / rar）——每次打开全量解压，红色 !。
pub fn is_slow_format(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.ends_with(".tar.bz2") || n.ends_with(".rar")
}

/// IDX-UI-1 / FIX-IDX-BADGE：角标字符——None = 无角标。
/// FIX-IDX-BADGE 契约变更：未索引**不显示**角标（避免无信息噪音与列宽偏移）；
/// … 索引中 / ✓ 已索引 / ! 失败（黄）；tar.bz2/rar 恒红 !（慢格式提示）。
pub fn badge_for(host: &Path, name: &str) -> Option<&'static str> {
    if is_slow_format(name) {
        return Some("!");
    }
    if !needs_index_badge(name) {
        return None;
    }
    let job = jobs().lock().ok().and_then(|m| m.get(host).cloned());
    match job {
        Some(j) => {
            if j.done.load(Ordering::Acquire) {
                Some("✓")
            } else if j.failed.load(Ordering::Acquire) {
                Some("!")
            } else {
                Some("…")
            }
        }
        None => {
            // 无任务：仅缓存命中显示 ✓；未索引不显示角标。
            if read_cached(host).is_some() {
                Some("✓")
            } else {
                None
            }
        }
    }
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

/// IDX-CMD：status——当前任务摘要（路径/进度/成员/耗时）。
pub fn index_status() -> Vec<String> {
    let map = match jobs().lock() {
        Ok(m) => m,
        Err(_) => return Vec::new(),
    };
    map.iter()
        .map(|(host, j)| {
            let elapsed = {
                use std::time::{SystemTime, UNIX_EPOCH};
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0)
                    .saturating_sub(j.started_ms)
            };
            format!(
                "{}: {}% · {} 成员 · {}ms",
                host.display(),
                j.percent.load(Ordering::Relaxed),
                j.members.load(Ordering::Relaxed),
                elapsed
            )
        })
        .collect()
}

/// IDX-4：主循环轮询——活动 tab 在归档视图时：索引完成 → 刷新列表；
/// 索引中 → 状态栏进度文案。返回 Some(msg) 由调用方决定是否覆盖状态栏。
pub fn poll_active(
    state: &mut crate::state::AppState,
    config: &crate::config::Config,
) -> Option<String> {
    use crate::tab::Location;
    let host = match &state.active_tab().location {
        Location::Archive { host, .. } => host.clone(),
        _ => return None,
    };
    let job = jobs().lock().ok()?.get(&host).cloned()?;
    if job.done.load(Ordering::Acquire) {
        // 完成：移除任务并重载 tab 条目（归档位置 refresh 是 no-op，
        // 必须走 reload_current——否则需退出重进才见完整列表）。
        if let Ok(mut map) = jobs().lock() {
            map.remove(&host);
        }
        let cfg = config.clone();
        let _ = state.active_tab_mut().reload_current(cfg);
        let members = state.active_tab().entries.len();
        Some(format!("索引完成：{members} 个成员"))
    } else if job.failed.load(Ordering::Acquire) {
        if let Ok(mut map) = jobs().lock() {
            map.remove(&host);
        }
        Some("归档索引失败——按 Enter 浏览或退出重试".to_owned())
    } else {
        let pct = job.percent.load(Ordering::Relaxed);
        let members = job.members.load(Ordering::Relaxed);
        // FIX-IDX-SPINNER：成员数变化即重载列表（list 返回已发现成员），
        // 列表随索引推进实时追加；poll 每帧调用，仅在成员数变化时重载。
        if members != state.active_tab().entries.len() {
            let cfg = config.clone();
            let _ = state.active_tab_mut().reload_current(cfg);
        }
        Some(format!("索引中 {pct}% · 成员 {members}"))
    }
}

/// IDX-8：浏览目录完成后按配置预热——对列表中的流式归档触发后台索引
/// （不阻塞；已有任务/已缓存自动跳过）。返回触发的数量。
pub fn preindex_entries(state: &crate::state::AppState, _config: &crate::config::Config) -> usize {
    if !preindex_on_browse() {
        return 0;
    }
    let tab = state.active_tab();
    let base = match &tab.location {
        crate::tab::Location::Physical(p) => p.clone(),
        _ => return 0,
    };
    let mut triggered = 0usize;
    for item in tab.entries.iter().filter(|e| !e.is_dir) {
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
        if read_cached(&host).is_some() {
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

/// IDX-UI-2：`..` 行进度文案（spinner 由渲染层加盲文）。
pub fn indexing_hint(host: &Path) -> Option<String> {
    let j = jobs().lock().ok()?.get(host).cloned()?;
    if j.done.load(Ordering::Acquire) || j.failed.load(Ordering::Acquire) {
        return None;
    }
    Some(format!(
        "索引中 {}% · 成员 {}",
        j.percent.load(Ordering::Relaxed),
        j.members.load(Ordering::Relaxed)
    ))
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
        assert_eq!(badge_for(&p, "a.tar.gz"), None, "未索引不显示角标");
        // 索引完成 → ✓。
        let _fs = IndexedArchiveFs::open(&p).unwrap();
        wait_indexed(&p);
        assert_eq!(badge_for(&p, "a.tar.gz"), Some("✓"));
    }
    #[test]
    fn slow_format_badge() {
        // tar.bz2 / rar → 红 !。
        assert_eq!(
            badge_for(std::path::Path::new("x.tar.bz2"), "x.tar.bz2"),
            Some("!")
        );
        assert_eq!(badge_for(std::path::Path::new("x.rar"), "x.rar"), Some("!"));
    }
}
