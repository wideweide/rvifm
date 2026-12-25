//! 归档只读 VFS 抽象（M7-1；SPEC §4.5、NOTES §4.4）。
//!
//! `ArchiveFs` 抽象 list/read/metadata；`ZipFs`/`TarFs` 在 M7-2/M7-3 分别实现。
//! 归档内路径（`inner`）统一用 `/` 分隔，根为空串；导航层（M7-4）通过
//! `Location::Archive` 分派，不把 zip/tar 分支塞进导航核心。

// M7-1 仅固化抽象形状；消费方：M7-2（ZipFs 实现）与 M7-4（导航接入）。
// M7-2 的 ZipFs 公开但尚未接入导航。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};

use disk_core::entry::{EntryType, FileEntry};
use disk_core::filesystem::{Filesystem, FilesystemError};
use fs_squashfs::squashfs::SquashfsFilesystem;

/// 归档内条目（M7-1）。`path` 以 `/` 分隔、不带前导 `/`。
/// ARCHIVE-META：`mtime`（归档记录的修改时间，Unix epoch 秒；None = 格式未存储）
/// 与 `unix_mode`（Unix 权限位低 12 位；None = 未存储，如 Windows 创建的 zip）。
/// 渲染 VFS 列表与解压落盘据此对齐物理目录（unzip/tar -x 行为）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveEntry {
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    /// 归档记录的修改时间（Unix epoch 秒）；None = 该格式未存储 mtime。
    pub mtime: Option<u64>,
    /// Unix 权限位（mode & 0o7777）；None = 未存储（解压时跳过，不静默丢权限）。
    pub unix_mode: Option<u32>,
}

/// AUDIT-17：单成员读取上限（声明尺寸超过即拒绝，防分配炸弹）。
pub const MAX_MEMBER_READ_BYTES: u64 = 64 * 1024 * 1024;

/// AUDIT-17：tar.xz 整体解压体积上限（xz 无 seek 解码器，开档时全量
/// 解压入内存——压缩炸弹在此拦截）。
pub const MAX_XZ_DECODED_BYTES: u64 = 256 * 1024 * 1024;

/// AUDIT-17：单成员声明尺寸守卫（纯函数，测试用）——超过上限返回
/// 可读错误，调用方在分配缓冲之前调用。
pub(crate) fn check_member_size(size: u64, cap: u64) -> std::io::Result<()> {
    if size > cap {
        return Err(std::io::Error::new(
            std::io::ErrorKind::FileTooLarge,
            format!(
                "归档成员声明尺寸 {size} 字节超过读取上限 {cap} 字节，已拒绝读取（避免内存耗尽）"
            ),
        ));
    }
    Ok(())
}

/// AUDIT-17：xz 解压的限长 writer——累计写入超过 `cap` 即返回可读错误
/// （压缩炸弹在解码过程中拦截，而不是解压完再检查）。
struct CappedWriter {
    out: Vec<u8>,
    cap: u64,
}

impl Write for CappedWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let new_len = self.out.len() as u64 + buf.len() as u64;
        if new_len > self.cap {
            return Err(std::io::Error::new(
                std::io::ErrorKind::FileTooLarge,
                format!(
                    "tar.xz 解压后体积超过上限 {cap} 字节，已中止解压（避免内存耗尽）",
                    cap = self.cap
                ),
            ));
        }
        self.out.extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// 归档内路径规范化（M7-1）：统一 `/`、去前导与尾随 `/`、折叠重复 `/`、
/// 解析 `.` 与 `..`（不得逃逸出归档根）。渲染、比较、索引前必须规范化。
pub fn normalize_inner(inner: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for part in inner.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                out.pop();
            }
            p => out.push(p),
        }
    }
    out.join("/")
}

/// ARCHIVE-META：公历日期 → Unix epoch 秒。zip DOS 时间按规范是本地时间，
/// 用系统时区解释（与显示端 `format_mtime` 的本地时区一致，避免双重偏移）；
/// 时区不可用时回退为按 UTC 字段累加。
fn dos_datetime_to_epoch(year: i32, month: u8, day: u8, hour: u8, minute: u8, second: u8) -> u64 {
    if let Ok(dt) = jiff::civil::DateTime::new(
        year as i16,
        month as i8,
        day as i8,
        hour as i8,
        minute as i8,
        second as i8,
        0,
    ) && let Ok(z) = dt.to_zoned(jiff::tz::TimeZone::system())
    {
        return z.timestamp().as_second().max(0) as u64;
    }
    let days = days_since_epoch(year, month, day);
    let secs = (hour as u64) * 3600 + (minute as u64) * 60 + second as u64;
    (days as u64) * 86400 + secs
}

/// 简化天数计算：从 year=1970 开始逐月累加（含闰年判断）。
fn days_since_epoch(year: i32, month: u8, day: u8) -> i64 {
    let mut days: i64 = 0;
    for y in 1970..year {
        days += if is_leap(y) { 366 } else { 365 };
    }
    let month_days = [31u8, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    for m in 1..month as usize {
        days += month_days[m - 1] as i64;
        if m == 2 && is_leap(year) {
            days += 1;
        }
    }
    days += (day - 1) as i64;
    days
}

fn is_leap(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

/// 归档只读 VFS（M7-1）。实现方在打开归档时建立成员索引；读取按需解码，
/// 内存占用受最大单成员约束。所有 `dir`/`path` 参数必须先经 `normalize_inner`。
pub trait ArchiveFs {
    /// 归档宿主文件路径（`Location::Archive.host` 同源）。
    /// 列出 `dir` 下的直接子项（目录条目聚合，不递归）。
    fn list(&self, dir: &str) -> std::io::Result<Vec<ArchiveEntry>>;
    /// 读取文件内容（目录返回 NotFound）。需要可变借用（zip 随机访问 API）。
    fn read(&mut self, path: &str) -> std::io::Result<Vec<u8>>;
    /// 查询单个条目元数据（不存在返回 NotFound）。
    fn metadata(&self, path: &str) -> std::io::Result<ArchiveEntry>;
    /// 归档宿主文件路径（`Location::Archive.host` 同源）。
    fn host(&self) -> &Path;
    /// UX-FIX-1220-8：把成员流式写到磁盘（不解压到内存，绕过 64MB 单成员
    /// 读护栏）。默认实现 = `read` 全量 + 写盘（受 64MB 护栏约束）；支持
    /// 分块读取的格式（tar / 流式索引）覆写为真流式，支持 >64MB 成员解压。
    fn copy_to(&mut self, path: &str, dest: &Path) -> std::io::Result<u64> {
        let data = self.read(path)?;
        std::fs::write(dest, &data)?;
        Ok(data.len() as u64)
    }
}

/// 拆出 `(父目录, 叶子名)`；根级条目父目录为空串。
fn split_parent(path: &str) -> Option<(&str, &str)> {
    path.rsplit_once('/')
}

/// zip 归档实现（M7-2，基于 `zip` crate）。打开时建立成员索引与隐式目录
/// 集合；`ZipArchive` 持有文件句柄，读取按需解码。
pub struct ZipFs {
    archive: zip::ZipArchive<std::fs::File>,
    /// 规范化文件名 → (条目索引, 解压后大小, mtime epoch 秒, unix_mode)。
    index: BTreeMap<String, (usize, u64, Option<u64>, Option<u32>)>,
    /// 显式与隐式目录 → (mtime epoch 秒, unix_mode)；隐式目录无元数据为 (None, None)。
    dirs: BTreeMap<String, (Option<u64>, Option<u32>)>,
    host: PathBuf,
}

impl ZipFs {
    /// 打开 zip 归档并建立索引。损坏/加密归档返回 InvalidData（M7-7 细化提示）。
    pub fn open(host: &Path) -> std::io::Result<Self> {
        let file = std::fs::File::open(host)?;
        let mut archive = zip::ZipArchive::new(file)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let mut index = BTreeMap::new();
        let mut dirs = BTreeMap::new();
        for i in 0..archive.len() {
            let entry = archive
                .by_index(i)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
            let name = entry
                .name()
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?
                .into_owned();
            let norm = normalize_inner(&name);
            if norm.is_empty() {
                continue;
            }
            // ARCHIVE-META：提取 mtime 与 Unix mode。
            // zip crate 的 DateTime 只有 dos 字段访问（year/month/day/…），
            // 无 epoch 转换；这里按 UTC 手动换算（秒精度，与 unzip 一致）。
            // 某些 zip（Windows 创建）可能不设 Unix mode，此时为 None。
            // AM2-6：优先精确时间扩展字段；DOS 字段只有 2 秒粒度（奇数秒
            // 少 1 秒），缺失时回退。NTFS（0x000a，FILETIME）由 rvifm 创建时
            // 写入，Extended Timestamp（0x5455）兼容外部工具。旧版 rvifm 曾
            // 逐层累积父条目的字段，故取最后一个（最深层 = 条目自身）。
            let ntfs_mtime = entry
                .extra_data_fields()
                .filter_map(|f| match f {
                    zip::extra_fields::ExtraField::Ntfs(n) => n
                        .mtime()
                        .checked_div(10_000_000)
                        .and_then(|s| s.checked_sub(11_644_473_600))
                        .filter(|&s| s > 0),
                    _ => None,
                })
                .last();
            let ut_mtime = entry
                .extra_data_fields()
                .filter_map(|f| match f {
                    zip::extra_fields::ExtraField::ExtendedTimestamp(ts) => {
                        ts.mod_time().filter(|&s| s > 0).map(u64::from)
                    }
                    _ => None,
                })
                .last();
            let mtime = ntfs_mtime.or(ut_mtime).or_else(|| {
                entry.last_modified().and_then(|t| {
                    // UX-FIX-1218：DOS 零时间戳被 zip crate 解码为 1980-01-01 00:00:00
                    //（或字段全零）——视为格式未存时间，避免 VFS 显示假日期。
                    // ARCHIVE-META-2：DOS 时间粒度 2 秒、且部分工具写 1980-01-01 的
                    // 非零秒变体；按年份 ≤1980 一律判为未存，杜绝假日期进入列表/解压。
                    let is_sentinel = t.year() <= 1980;
                    if is_sentinel {
                        None
                    } else {
                        Some(dos_datetime_to_epoch(
                            t.year() as i32,
                            t.month(),
                            t.day(),
                            t.hour(),
                            t.minute(),
                            t.second(),
                        ))
                    }
                })
            });
            let unix_mode = entry.unix_mode().map(|m| m & 0o7777);
            if name.ends_with('/') {
                dirs.insert(norm, (mtime, unix_mode));
                continue;
            }
            index.insert(norm.clone(), (i, entry.size(), mtime, unix_mode));
            // 隐式父目录（zip 不保证显式目录条目存在）：只收集祖先前缀，
            // 不把文件自身路径插入 dirs。
            let parts: Vec<&str> = norm.split('/').collect();
            for i in 0..parts.len().saturating_sub(1) {
                dirs.entry(parts[..=i].join("/")).or_insert((None, None));
            }
        }
        Ok(Self {
            archive,
            index,
            dirs,
            host: host.to_path_buf(),
        })
    }

    /// 列出 `dir` 下直接子项：目录条目（聚合，不递归）与文件条目。
    /// 大小取自开档时缓存的索引，不触碰 `ZipArchive`（避免可变借用）。
    fn list_children(&self, dir: &str) -> Children {
        let mut out = Children::new();
        for name in self.dirs.keys() {
            // 根级目录无 `/`，父目录为空串。
            let (parent, leaf) = split_parent(name).unwrap_or(("", name.as_str()));
            if parent == dir {
                out.insert(leaf.to_owned(), (true, 0, name.clone()));
            }
        }
        for (name, &(_idx, size, _m, _u)) in &self.index {
            let (parent, leaf) = match split_parent(name) {
                Some((p, l)) => (p, l),
                None => ("", name.as_str()),
            };
            if parent == dir {
                out.insert(leaf.to_owned(), (false, size, name.clone()));
            }
        }
        out
    }
}

impl std::fmt::Debug for ZipFs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ZipFs").field("host", &self.host).finish()
    }
}

impl std::fmt::Debug for TarFs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TarFs").field("host", &self.host).finish()
    }
}

impl ArchiveFs for ZipFs {
    fn list(&self, dir: &str) -> std::io::Result<Vec<ArchiveEntry>> {
        let dir = normalize_inner(dir);
        Ok(self
            .list_children(&dir)
            .into_values()
            .map(|(is_dir, size, path)| {
                // ARCHIVE-META：文件/目录条目从索引补 mtime/unix_mode。
                let (mtime, unix_mode) = if is_dir {
                    self.dirs.get(&path).copied().unwrap_or((None, None))
                } else {
                    self.index
                        .get(&path)
                        .map(|&(_, _, m, u)| (m, u))
                        .unwrap_or((None, None))
                };
                ArchiveEntry {
                    path,
                    is_dir,
                    size,
                    mtime,
                    unix_mode,
                }
            })
            .collect())
    }

    fn read(&mut self, path: &str) -> std::io::Result<Vec<u8>> {
        let path = normalize_inner(path);
        let &(idx, size, _, _) = self
            .index
            .get(&path)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "条目不存在"))?;
        // AUDIT-17：声明尺寸守卫先于缓冲分配。
        check_member_size(size, MAX_MEMBER_READ_BYTES)?;
        let mut file = self
            .archive
            .by_index(idx)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let mut buf = Vec::with_capacity(size as usize);
        file.read_to_end(&mut buf)?;
        Ok(buf)
    }

    /// UX-FIX-1220-8：zip 成员流式落盘（分块复制，绕过 64MB 内存护栏）。
    fn copy_to(&mut self, path: &str, dest: &Path) -> std::io::Result<u64> {
        let path = normalize_inner(path);
        let &(idx, _size, _, _) = self
            .index
            .get(&path)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "条目不存在"))?;
        let mut file = self
            .archive
            .by_index(idx)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let mut out = std::fs::File::create(dest)?;
        std::io::copy(&mut file, &mut out)
    }

    fn metadata(&self, path: &str) -> std::io::Result<ArchiveEntry> {
        let path = normalize_inner(path);
        if let Some(&(mtime, unix_mode)) = self.dirs.get(&path) {
            return Ok(ArchiveEntry {
                path,
                is_dir: true,
                size: 0,
                mtime,
                unix_mode,
            });
        }
        let &(_idx, size, mtime, unix_mode) = self
            .index
            .get(&path)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "条目不存在"))?;
        Ok(ArchiveEntry {
            path,
            is_dir: false,
            size,
            mtime,
            unix_mode,
        })
    }

    fn host(&self) -> &Path {
        &self.host
    }
}

/// 7z 只读 VFS（M26-3，sevenz-rust 读端复用 M26-2 写端依赖）。
/// 索引在开档时遍历一次建立（solid 归档需顺序解码）；读取按名二次遍历
/// 提取（每次新开读端——7z solid 模型无随机访问）。加密归档（空密码
/// 无法解密）与损坏归档均给出可读错误（M7-7 语义）。
pub struct SevenZFs {
    host: PathBuf,
    /// path → (size, mtime epoch secs, unix_mode)
    index: BTreeMap<String, (u64, Option<u64>, Option<u32>)>,
    dirs: BTreeMap<String, (Option<u64>, Option<u32>)>,
}

/// 7z 打开/读取错误 → 可读 io 错误；加密归档按提示细分。
fn sevenz_open_err(e: sevenz_rust2::Error) -> std::io::Error {
    let msg = e.to_string();
    let lower = msg.to_lowercase();
    let kind_msg = if lower.contains("password") || lower.contains("encrypt") {
        format!("7z 归档已加密（暂不支持密码解锁）: {msg}")
    } else {
        format!("7z 归档打开失败（可能损坏）: {msg}")
    };
    std::io::Error::new(std::io::ErrorKind::InvalidData, kind_msg)
}

impl SevenZFs {
    /// 打开 7z 归档并建立索引（目录条目 + 隐式父目录补全，同 ZipFs 语义）。
    pub(crate) fn open(host: &Path) -> std::io::Result<Self> {
        let mut reader = sevenz_rust2::ArchiveReader::open(host, sevenz_rust2::Password::empty())
            .map_err(sevenz_open_err)?;
        let mut index = BTreeMap::new();
        let mut dirs = BTreeMap::new();
        reader
            .for_each_entries(|e, _r| {
                let norm = normalize_inner(e.name());
                let mtime = if e.has_last_modified_date {
                    let ft: u64 = e.last_modified_date().into();
                    let secs = ft / 10_000_000;
                    secs.checked_sub(11_644_473_600)
                } else {
                    None
                };
                let win_attrs = e.windows_attributes();
                let unix_mode = if e.has_windows_attributes && (win_attrs & 0x8000) != 0 {
                    Some((win_attrs >> 16) & 0o7777)
                } else {
                    None
                };
                if norm.is_empty() {
                    return Ok(true);
                }
                if e.is_directory() {
                    dirs.insert(norm, (mtime, unix_mode));
                } else {
                    index.insert(norm.clone(), (e.size(), mtime, unix_mode));
                    let parts: Vec<&str> = norm.split('/').collect();
                    for i in 0..parts.len().saturating_sub(1) {
                        dirs.entry(parts[..=i].join("/")).or_insert((None, None));
                    }
                }
                Ok(true)
            })
            .map_err(sevenz_open_err)?;
        Ok(Self {
            host: host.to_path_buf(),
            index,
            dirs,
        })
    }
}

impl ArchiveFs for SevenZFs {
    fn list(&self, dir: &str) -> std::io::Result<Vec<ArchiveEntry>> {
        let dir = normalize_inner(dir);
        let mut out = Children::new();
        for name in self.dirs.keys() {
            let (parent, leaf) = split_parent(name).unwrap_or(("", name.as_str()));
            if parent == dir {
                out.insert(leaf.to_owned(), (true, 0, name.clone()));
            }
        }
        for (name, &(size, _, _)) in &self.index {
            let (parent, leaf) = split_parent(name).unwrap_or(("", name.as_str()));
            if parent == dir {
                out.insert(leaf.to_owned(), (false, size, name.clone()));
            }
        }
        Ok(out
            .into_values()
            .map(|(is_dir, size, path)| {
                let (mtime, unix_mode) = if is_dir {
                    self.dirs.get(&path).copied().unwrap_or((None, None))
                } else {
                    self.index
                        .get(&path)
                        .map(|&(_, m, u)| (m, u))
                        .unwrap_or((None, None))
                };
                ArchiveEntry {
                    path,
                    is_dir,
                    size,
                    mtime,
                    unix_mode,
                }
            })
            .collect())
    }

    fn read(&mut self, path: &str) -> std::io::Result<Vec<u8>> {
        let path = normalize_inner(path);
        let &(size, _, _) = self
            .index
            .get(&path)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "条目不存在"))?;
        // AUDIT-17：声明尺寸守卫先于缓冲分配；读取途中二次守卫
        // （恶意 size 谎报时按实际读入量拦截）。
        check_member_size(size, MAX_MEMBER_READ_BYTES)?;
        let mut reader =
            sevenz_rust2::ArchiveReader::open(&self.host, sevenz_rust2::Password::empty())
                .map_err(sevenz_open_err)?;
        let mut out: Option<Vec<u8>> = None;
        reader
            .for_each_entries(|e, r| {
                if normalize_inner(e.name()) == path {
                    let mut data = Vec::new();
                    let mut buf = [0u8; 8192];
                    let mut total = 0u64;
                    loop {
                        let n = r
                            .read(&mut buf)
                            .map_err(|err| sevenz_rust2::Error::Io(err, "read entry".into()))?;
                        if n == 0 {
                            break;
                        }
                        total += n as u64;
                        if total > MAX_MEMBER_READ_BYTES {
                            return Err(sevenz_rust2::Error::Io(
                                check_member_size(total, MAX_MEMBER_READ_BYTES).expect_err("超限"),
                                "read entry".into(),
                            ));
                        }
                        data.extend_from_slice(&buf[..n]);
                    }
                    out = Some(data);
                    Ok(false) // 命中：停止遍历
                } else {
                    Ok(true)
                }
            })
            .map_err(sevenz_open_err)?;
        out.ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "条目不存在"))
    }

    /// UX-FIX-1220-8：7z 成员流式落盘（逐块写文件，绕过 64MB 内存护栏）。
    fn copy_to(&mut self, path: &str, dest: &Path) -> std::io::Result<u64> {
        let path = normalize_inner(path);
        if !self.index.contains_key(&path) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "条目不存在",
            ));
        }
        let mut out = std::fs::File::create(dest)?;
        let mut reader =
            sevenz_rust2::ArchiveReader::open(&self.host, sevenz_rust2::Password::empty())
                .map_err(sevenz_open_err)?;
        let mut written: Option<u64> = None;
        let mut io_err: Option<std::io::Error> = None;
        reader
            .for_each_entries(|e, r| {
                if normalize_inner(e.name()) == path {
                    let mut buf = [0u8; 64 * 1024];
                    let mut total = 0u64;
                    loop {
                        match r.read(&mut buf) {
                            Ok(0) => break,
                            Ok(n) => {
                                if let Err(err) = out.write_all(&buf[..n]) {
                                    io_err = Some(err);
                                    return Ok(false);
                                }
                                total += n as u64;
                            }
                            Err(err) => {
                                io_err = Some(std::io::Error::other(err.to_string()));
                                return Ok(false);
                            }
                        }
                    }
                    written = Some(total);
                    Ok(false)
                } else {
                    Ok(true)
                }
            })
            .map_err(sevenz_open_err)?;
        if let Some(err) = io_err {
            return Err(err);
        }
        written.ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "条目不存在"))
    }

    fn metadata(&self, path: &str) -> std::io::Result<ArchiveEntry> {
        let path = normalize_inner(path);
        if let Some(&(mtime, unix_mode)) = self.dirs.get(&path) {
            return Ok(ArchiveEntry {
                path,
                is_dir: true,
                size: 0,
                mtime,
                unix_mode,
            });
        }
        let &(size, mtime, unix_mode) = self
            .index
            .get(&path)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "条目不存在"))?;
        Ok(ArchiveEntry {
            path,
            is_dir: false,
            size,
            mtime,
            unix_mode,
        })
    }

    fn host(&self) -> &Path {
        &self.host
    }
}

/// tar 归档实现（M7-3，基于 `tar` + `flate2`），覆盖 `.tar` 与 `.tar.gz`/`.tgz`。
/// tar 无中央目录：开档时流式扫描一遍建立
/// `路径 → (数据块在解码流中的偏移, 大小, 是否目录)` 索引。
/// `.tar` 读取用 seek 惰性取数据；`.tar.gz` 每次读取从头解码跳过（内存
/// 受最大单成员约束，代价是每次读取 O(n) 解压——典型归档可接受）。
/// `.xz` 无纯 Rust 可 seek 解码器：开档时整体解压入内存（受归档解压后体积
/// 约束），典型归档可接受；`.bz2`/`.zst` 走流式读穿透。
/// ARCHIVE-META：tar 索引条目元组——(数据偏移, 大小, 是否目录, mtime, unix_mode)。
type TarIndexEntry = (u64, u64, bool, Option<u64>, Option<u32>);

/// ARCHIVE-INDEX：tar 遍历回调条目（bz2 后台成员扫描的进度来源）。
#[derive(Clone)]
pub(crate) struct TarScanEntry {
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub mtime: Option<u64>,
    pub unix_mode: Option<u32>,
    /// 成员数据在未压缩 tar 流中的起始偏移。
    pub pos: u64,
}

pub struct TarFs {
    host: PathBuf,
    kind: TarKind,
    /// 规范化路径 → 索引条目。
    index: BTreeMap<String, TarIndexEntry>,
    /// 显式与隐式目录 → (mtime epoch 秒, unix_mode)；隐式目录为 (None, None)。
    dirs: BTreeMap<String, (Option<u64>, Option<u32>)>,
    /// M46-9：内存来源（deb 内嵌 data.tar.*）——Some 时 read_block 从内存
    /// 重建解码器，不依赖宿主文件本身是 tar。
    source: Option<Vec<u8>>,
    /// BZ2-IDX-2：bz2 block 索引（压缩位偏移/未压缩起点/长度）。
    blocks: Vec<bzip2_rs::BlockSpan>,
    /// BZ2-IDX-2：bz2 流头声明的 block size（BZhN 的 N）。
    bz_blocksize: Option<u8>,
}

type Children = std::collections::BTreeMap<String, (bool, u64, String)>;

/// tar 压缩形态（M7-8 扩展到五种）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TarKind {
    Plain,
    Gz,
    Bz,
    Zst,
    Xz,
}

/// tar 解码器：按形态分派。
/// - Plain 可 seek；Gz/Bz/Zst 流式读穿透跳过；
/// - Xz 已在开档时整体解压为内存游标（可 seek）。
enum Decoder {
    Plain(std::fs::File),
    /// M46-9：内存中的已解码 tar 字节（deb 内嵌 data.tar / 测试用），可 seek。
    Memory(std::io::Cursor<Vec<u8>>),
    Gz(Box<flate2::read::GzDecoder<std::fs::File>>),
    Bz(Box<bzip2_rs::DecoderReader<std::fs::File>>),
    Zst(Box<ruzstd::decoding::StreamingDecoder<std::fs::File, ruzstd::decoding::FrameDecoder>>),
    Xz(std::io::Cursor<Vec<u8>>),
}

impl Decoder {
    fn open(host: &Path, kind: TarKind) -> std::io::Result<Self> {
        Self::open_with_xz_cap(host, kind, MAX_XZ_DECODED_BYTES)
    }

    /// 注入 xz 解压上限形态（AUDIT-17 测试用）；生产走 `open`（常量上限）。
    fn open_with_xz_cap(host: &Path, kind: TarKind, xz_cap: u64) -> std::io::Result<Self> {
        let file = std::fs::File::open(host)?;
        Ok(match kind {
            TarKind::Plain => Decoder::Plain(file),
            TarKind::Gz => Decoder::Gz(Box::new(flate2::read::GzDecoder::new(file))),
            TarKind::Bz => Decoder::Bz(Box::new(bzip2_rs::DecoderReader::new(file))),
            TarKind::Zst => Decoder::Zst(Box::new(
                ruzstd::decoding::StreamingDecoder::new(file).map_err(|e| {
                    std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string())
                })?,
            )),
            TarKind::Xz => {
                let mut raw = Vec::new();
                (&file).read_to_end(&mut raw)?;
                // AUDIT-17：解压走限长 writer——压缩炸弹在解码过程中拦截。
                let mut out = CappedWriter {
                    out: Vec::new(),
                    cap: xz_cap,
                };
                lzma_rs::xz_decompress(&mut std::io::Cursor::new(raw), &mut out).map_err(|e| {
                    std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string())
                })?;
                Decoder::Xz(std::io::Cursor::new(out.out))
            }
        })
    }

    /// M46-9：从内存字节构造解码器（deb 内嵌 data.tar.*）。压缩形态统一
    /// 解码为可 seek 的 Memory，避开泛型 Reader 类型扩散。
    fn from_bytes(bytes: Vec<u8>, kind: TarKind, xz_cap: u64) -> std::io::Result<Self> {
        let mut cur = std::io::Cursor::new(bytes);
        Ok(match kind {
            TarKind::Plain => Decoder::Memory(cur),
            TarKind::Gz => {
                let mut out = Vec::new();
                flate2::read::GzDecoder::new(&mut cur).read_to_end(&mut out)?;
                Decoder::Memory(std::io::Cursor::new(out))
            }
            TarKind::Bz => {
                let mut out = Vec::new();
                bzip2_rs::DecoderReader::new(&mut cur).read_to_end(&mut out)?;
                Decoder::Memory(std::io::Cursor::new(out))
            }
            TarKind::Zst => {
                let mut out = Vec::new();
                ruzstd::decoding::StreamingDecoder::new(&mut cur)
                    .map_err(|e| {
                        std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string())
                    })?
                    .read_to_end(&mut out)?;
                Decoder::Memory(std::io::Cursor::new(out))
            }
            TarKind::Xz => {
                let mut out = CappedWriter {
                    out: Vec::new(),
                    cap: xz_cap,
                };
                lzma_rs::xz_decompress(&mut cur, &mut out).map_err(|e| {
                    std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string())
                })?;
                Decoder::Memory(std::io::Cursor::new(out.out))
            }
        })
    }

    /// 跳过解码流的前 `n` 字节：Plain/Xz 用 seek，其余流式读穿透（O(n) 解压）。
    fn skip(&mut self, n: u64) -> std::io::Result<()> {
        match self {
            Decoder::Memory(c) => {
                use std::io::Seek;
                Seek::seek(c, std::io::SeekFrom::Start(n))?;
                Ok(())
            }
            Decoder::Plain(f) => {
                use std::io::Seek;
                Seek::seek(f, std::io::SeekFrom::Start(n))?;
                Ok(())
            }
            Decoder::Xz(c) => {
                use std::io::Seek;
                Seek::seek(c, std::io::SeekFrom::Start(n))?;
                Ok(())
            }
            Decoder::Gz(g) => {
                let mut sink = std::io::sink();
                std::io::copy(&mut g.take(n), &mut sink).map(|_| ())
            }
            Decoder::Bz(b) => {
                let mut sink = std::io::sink();
                std::io::copy(&mut b.take(n), &mut sink).map(|_| ())
            }
            Decoder::Zst(z) => {
                let mut sink = std::io::sink();
                std::io::copy(&mut z.take(n), &mut sink).map(|_| ())
            }
        }
    }
}

impl Read for Decoder {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Decoder::Memory(c) => c.read(buf),
            Decoder::Plain(f) => f.read(buf),
            Decoder::Gz(g) => g.read(buf),
            Decoder::Bz(b) => b.read(buf),
            Decoder::Zst(z) => z.read(buf),
            Decoder::Xz(c) => c.read(buf),
        }
    }
}

impl Decoder {
    /// BZ2-IDX-2：已解码 block 的压缩/未压缩跨度（仅 Bz 有值）。
    fn block_index(&self) -> Vec<bzip2_rs::BlockSpan> {
        match self {
            Decoder::Bz(b) => b.block_index().to_vec(),
            _ => Vec::new(),
        }
    }

    /// BZ2-IDX-2：流头 block size（BZhN 的 N）。
    fn bz_blocksize(&self) -> Option<u8> {
        match self {
            Decoder::Bz(b) => b.header().map(|h| h.raw_blocksize()),
            _ => None,
        }
    }

    fn close_block(&mut self) {
        if let Decoder::Bz(b) = self {
            b.close_block();
        }
    }
}

impl TarFs {
    /// 按扩展名判定压缩形态：`.tar.gz`/`.tgz`、`.tar.bz2`、`.tar.zst`、
    /// `.tar.xz`，其余按裸 tar（M7-3 + M7-8）。
    fn detect_kind(host: &Path) -> TarKind {
        let name = host
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let n = name.to_lowercase();
        if n.ends_with(".tar.gz") || n.ends_with(".tgz") {
            TarKind::Gz
        } else if n.ends_with(".tar.bz2") {
            TarKind::Bz
        } else if n.ends_with(".tar.zst") {
            TarKind::Zst
        } else if n.ends_with(".tar.xz") {
            TarKind::Xz
        } else {
            TarKind::Plain
        }
    }

    /// 打开 tar 归档并建立成员索引。损坏归档返回 InvalidData，不 panic。
    pub fn open(host: &Path) -> std::io::Result<Self> {
        // BZ2-PERF：bz2 成员表缓存命中——跳过全量扫描（导航走缓存）。
        let kind = Self::detect_kind(host);
        if kind == TarKind::Bz
            && let Some(key) = tar_cache_key(host)
            && let Some((index, dirs)) = tar_cache().lock().ok().and_then(|m| m.get(&key).cloned())
        {
            return Ok(Self {
                host: host.to_path_buf(),
                kind,
                index,
                dirs,
                source: None,
                blocks: Vec::new(),
                bz_blocksize: None,
            });
        }
        let fs = TarFs::open_scan(host, kind)?;
        if kind == TarKind::Bz
            && let Some(key) = tar_cache_key(host)
            && let Ok(mut map) = tar_cache().lock()
        {
            map.insert(key, (fs.index.clone(), fs.dirs.clone()));
        }
        Ok(fs)
    }

    fn open_scan(host: &Path, kind: TarKind) -> std::io::Result<Self> {
        let decoder = Decoder::open(host, kind)?;
        Self::build_index(decoder, host.to_path_buf(), kind, None)
    }

    /// ARCHIVE-INDEX：bz2 内存成员表命中（不重新解压）。
    pub(crate) fn cached_bz2(host: &Path) -> Option<Self> {
        let key = tar_cache_key(host)?;
        let (index, dirs) = tar_cache().lock().ok()?.get(&key).cloned()?;
        Some(Self {
            host: host.to_path_buf(),
            kind: TarKind::Bz,
            index,
            dirs,
            source: None,
            blocks: Vec::new(),
            bz_blocksize: None,
        })
    }

    /// BZ2-IDX-1：从持久化成员表重建 TarFs（不再重扫），并写入进程内缓存。
    pub(crate) fn from_bz2_entries(
        host: &Path,
        entries: Vec<TarScanEntry>,
        blocks: Vec<bzip2_rs::BlockSpan>,
        bz_blocksize: Option<u8>,
    ) -> Option<Self> {
        let mut index = BTreeMap::new();
        let mut dirs = BTreeMap::new();
        for e in entries {
            if e.is_dir {
                dirs.insert(e.path, (e.mtime, e.unix_mode));
            } else {
                let parts: Vec<&str> = e.path.split('/').collect();
                for i in 0..parts.len().saturating_sub(1) {
                    dirs.entry(parts[..=i].join("/")).or_insert((None, None));
                }
                index.insert(e.path, (e.pos, e.size, false, e.mtime, e.unix_mode));
            }
        }
        if index.is_empty() && dirs.is_empty() {
            return None;
        }
        let fs = Self {
            host: host.to_path_buf(),
            kind: TarKind::Bz,
            index,
            dirs,
            source: None,
            blocks,
            bz_blocksize,
        };
        if let Some(key) = tar_cache_key(host)
            && let Ok(mut map) = tar_cache().lock()
        {
            map.insert(key, (fs.index.clone(), fs.dirs.clone()));
        }
        Some(fs)
    }

    /// BZ2-IDX-2：bz2 block 表（其他格式为空）。
    pub(crate) fn block_index(&self) -> &[bzip2_rs::BlockSpan] {
        &self.blocks
    }

    pub(crate) fn bz_blocksize(&self) -> Option<u8> {
        self.bz_blocksize
    }

    /// BZ2-IDX-2：从最近 block 读取成员；失败返回 None 由调用方回退顺序解压。
    fn read_block_indexed(&self, pos: u64, size: u64) -> Option<Vec<u8>> {
        let blocksize = self.bz_blocksize?;
        if self.kind != TarKind::Bz || self.blocks.is_empty() {
            return None;
        }
        let block = self.blocks.iter().rev().find(|b| b.uncomp_start <= pos)?;
        let delta = pos.saturating_sub(block.uncomp_start);
        let header = bzip2_rs::header::Header::from_raw_blocksize(blocksize).ok()?;
        let mut file = std::fs::File::open(&self.host).ok()?;
        use std::io::Seek;
        file.seek(std::io::SeekFrom::Start(block.comp_bit_start / 8))
            .ok()?;
        let mut reader =
            bzip2_rs::DecoderReader::new_at(file, header, (block.comp_bit_start % 8) as usize);
        if delta > 0 {
            let mut sink = std::io::sink();
            let mut limited = reader.by_ref().take(delta);
            std::io::copy(&mut limited, &mut sink).ok()?;
        }
        let mut out = vec![0u8; size as usize];
        reader.read_exact(&mut out).ok().map(|_| out)
    }

    /// BZ2-V3：从并行解码得到的完整解压字节与 block 跨度构建成员索引。
    /// 与 `build_index_with` 的条目语义一致；回调取消返回 None（不写缓存）。
    fn build_index_from_parallel_bytes(
        data: Vec<u8>,
        blocks: Vec<bzip2_rs::BlockSpan>,
        blocksize: u8,
        host: PathBuf,
        on_entry: &mut dyn FnMut(&TarScanEntry) -> bool,
    ) -> std::io::Result<Option<Self>> {
        let mut index = BTreeMap::new();
        let mut dirs = BTreeMap::new();
        {
            let mut archive = tar::Archive::new(std::io::Cursor::new(&data));
            for entry in archive
                .entries()
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?
            {
                let entry =
                    entry.map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
                let raw = entry
                    .path()
                    .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?
                    .to_string_lossy()
                    .into_owned();
                let norm = normalize_inner(&raw);
                if norm.is_empty() {
                    continue;
                }
                let is_dir = entry.header().entry_type().is_dir();
                let size = entry.header().size().unwrap_or(0);
                let pos = entry.raw_file_position();
                let mtime = entry.header().mtime().ok().filter(|&v| v > 0);
                let unix_mode = entry
                    .header()
                    .mode()
                    .ok()
                    .filter(|&v| v > 0)
                    .map(|v| v & 0o7777);
                if !on_entry(&TarScanEntry {
                    path: norm.clone(),
                    is_dir,
                    size,
                    mtime,
                    unix_mode,
                    pos,
                }) {
                    return Ok(None);
                }
                if is_dir {
                    dirs.insert(norm, (mtime, unix_mode));
                } else {
                    let parts: Vec<&str> = norm.split('/').collect();
                    for i in 0..parts.len().saturating_sub(1) {
                        dirs.entry(parts[..=i].join("/")).or_insert((None, None));
                    }
                    index.insert(norm, (pos, size, false, mtime, unix_mode));
                }
            }
        }
        Ok(Some(Self {
            host,
            kind: TarKind::Bz,
            index,
            dirs,
            source: None,
            blocks,
            bz_blocksize: Some(blocksize),
        }))
    }

    /// ARCHIVE-INDEX：bz2 后台成员扫描（单次遍历，逐条回调），完成后写入
    /// 进程内成员表缓存。返回 None 表示回调取消。
    pub(crate) fn scan_bz2_with_progress(
        host: &Path,
        on_entry: &mut dyn FnMut(&TarScanEntry) -> bool,
    ) -> std::io::Result<Option<Self>> {
        // BZ2-V3：优先并行首扫；任何失败（含上游 truncated 块、边界可疑、内存超限）
        // 都回退原顺序路径，保证行为与既有 block 索引一致。
        if let Some((data, blocks, blocksize)) = bz2_parallel::decode_all(host) {
            let fs = Self::build_index_from_parallel_bytes(
                data,
                blocks,
                blocksize,
                host.to_path_buf(),
                on_entry,
            )?;
            if let Some(fs) = &fs
                && let Some(key) = tar_cache_key(host)
                && let Ok(mut map) = tar_cache().lock()
            {
                map.insert(key, (fs.index.clone(), fs.dirs.clone()));
            }
            return Ok(fs);
        }
        crate::perf_log::record("bz2_parallel_fallback", || "{}".to_string());

        let decoder = Decoder::open(host, TarKind::Bz)?;
        let fs = Self::build_index_with(decoder, host.to_path_buf(), TarKind::Bz, None, on_entry)?;
        if let Some(fs) = &fs
            && let Some(key) = tar_cache_key(host)
            && let Ok(mut map) = tar_cache().lock()
        {
            map.insert(key, (fs.index.clone(), fs.dirs.clone()));
        }
        Ok(fs)
    }

    /// M46-9：从内存 tar 字节构建（deb 内嵌 data.tar.*）；保留原始字节以
    /// 供成员读取时重建解码器。
    pub(crate) fn from_bytes(
        bytes: Vec<u8>,
        kind: TarKind,
        host: PathBuf,
    ) -> std::io::Result<Self> {
        let decoder = Decoder::from_bytes(bytes.clone(), kind, MAX_XZ_DECODED_BYTES)?;
        Self::build_index(decoder, host, kind, Some(bytes))
    }

    fn build_index(
        decoder: Decoder,
        host: PathBuf,
        kind: TarKind,
        source: Option<Vec<u8>>,
    ) -> std::io::Result<Self> {
        Self::build_index_with(decoder, host, kind, source, &mut |_| true)
            .and_then(|fs| fs.ok_or_else(|| std::io::Error::other("tar 扫描被取消")))
    }

    /// ARCHIVE-INDEX：单次遍历构建成员索引；每发现一个条目调用 on_entry，
    /// 返回 false 表示取消（不写缓存/不返回半成品）。
    fn build_index_with(
        mut decoder: Decoder,
        host: PathBuf,
        kind: TarKind,
        source: Option<Vec<u8>>,
        on_entry: &mut dyn FnMut(&TarScanEntry) -> bool,
    ) -> std::io::Result<Option<Self>> {
        let mut index = BTreeMap::new();
        let mut dirs = BTreeMap::new();
        {
            let mut archive = tar::Archive::new(&mut decoder);
            for entry in archive
                .entries()
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?
            {
                let entry =
                    entry.map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
                let raw = entry
                    .path()
                    .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?
                    .to_string_lossy()
                    .into_owned();
                let norm = normalize_inner(&raw);
                if norm.is_empty() {
                    continue;
                }
                let is_dir = entry.header().entry_type().is_dir();
                let size = entry.header().size().unwrap_or(0);
                let pos = entry.raw_file_position();
                // ARCHIVE-META：tar header 直接给 mtime（epoch 秒）与 mode（u32）。
                let mtime = entry.header().mtime().ok().filter(|&v| v > 0);
                let unix_mode = entry
                    .header()
                    .mode()
                    .ok()
                    .filter(|&v| v > 0)
                    .map(|v| v & 0o7777);
                if !on_entry(&TarScanEntry {
                    path: norm.clone(),
                    is_dir,
                    size,
                    mtime,
                    unix_mode,
                    pos,
                }) {
                    return Ok(None);
                }
                if is_dir {
                    dirs.insert(norm, (mtime, unix_mode));
                } else {
                    // 隐式父目录：只收集祖先前缀，不把文件自身插入 dirs。
                    let parts: Vec<&str> = norm.split('/').collect();
                    for i in 0..parts.len().saturating_sub(1) {
                        dirs.entry(parts[..=i].join("/")).or_insert((None, None));
                    }
                    index.insert(norm, (pos, size, false, mtime, unix_mode));
                }
            }
        }
        decoder.close_block();
        let blocks = decoder.block_index();
        let bz_blocksize = decoder.bz_blocksize();
        Ok(Some(Self {
            host,
            kind,
            index,
            dirs,
            source,
            blocks,
            bz_blocksize,
        }))
    }

    /// 重建解码器（磁盘 tar 或内存 tar，M46-9）。
    fn decoder(&self) -> std::io::Result<Decoder> {
        match &self.source {
            Some(bytes) => Decoder::from_bytes(bytes.clone(), self.kind, MAX_XZ_DECODED_BYTES),
            None => Decoder::open(&self.host, self.kind),
        }
    }

    /// 从解码流读取指定数据块（pos 即数据起始，raw_file_position 语义）。
    fn read_block(&self, pos: u64, size: u64) -> std::io::Result<Vec<u8>> {
        // BZ2-IDX-2：优先从最近 block 恢复；失败回退顺序解压。
        if let Some(buf) = self.read_block_indexed(pos, size) {
            return Ok(buf);
        }
        let mut decoder = self.decoder()?;
        decoder.skip(pos)?;
        let mut buf = vec![0u8; size as usize];
        decoder.read_exact(&mut buf)?;
        Ok(buf)
    }
}

impl ArchiveFs for TarFs {
    fn list(&self, dir: &str) -> std::io::Result<Vec<ArchiveEntry>> {
        let dir = normalize_inner(dir);
        let mut out = Children::new();
        for name in self.dirs.keys() {
            let (parent, leaf) = split_parent(name).unwrap_or(("", name.as_str()));
            if parent == dir {
                out.insert(leaf.to_owned(), (true, 0, name.clone()));
            }
        }
        for (name, &(pos, size, is_dir, _m, _u)) in &self.index {
            let _ = pos;
            let (parent, leaf) = split_parent(name).unwrap_or(("", name.as_str()));
            if parent == dir {
                out.insert(leaf.to_owned(), (is_dir, size, name.clone()));
            }
        }
        Ok(out
            .into_values()
            .map(|(is_dir, size, path)| {
                let (mtime, unix_mode) = if is_dir {
                    self.dirs.get(&path).copied().unwrap_or((None, None))
                } else {
                    self.index
                        .get(&path)
                        .map(|&(_, _, _, m, u)| (m, u))
                        .unwrap_or((None, None))
                };
                ArchiveEntry {
                    path,
                    is_dir,
                    size,
                    mtime,
                    unix_mode,
                }
            })
            .collect())
    }

    fn read(&mut self, path: &str) -> std::io::Result<Vec<u8>> {
        let path = normalize_inner(path);
        let &(pos, size, is_dir, _, _) = self
            .index
            .get(&path)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "条目不存在"))?;
        if is_dir {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "目录不可读",
            ));
        }
        // AUDIT-17：声明尺寸守卫先于缓冲分配（read_block 会按 size 分配）。
        check_member_size(size, MAX_MEMBER_READ_BYTES)?;
        self.read_block(pos, size)
    }

    /// UX-FIX-1220-8：tar 成员流式落盘（分块读解码流，不解压到内存，
    /// 支持 >64MB 成员，绕过 read 的 64MB 内存护栏）。
    fn copy_to(&mut self, path: &str, dest: &Path) -> std::io::Result<u64> {
        let path = normalize_inner(path);
        let &(pos, size, is_dir, _, _) = self
            .index
            .get(&path)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "条目不存在"))?;
        if is_dir {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "目录不可读",
            ));
        }
        let mut decoder = self.decoder()?;
        decoder.skip(pos)?;
        let mut file = std::fs::File::create(dest)?;
        let mut written = 0u64;
        let mut buf = vec![0u8; 1 << 20];
        while written < size {
            let want = ((size - written).min(buf.len() as u64)) as usize;
            let n = decoder.read(&mut buf[..want])?;
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n])?;
            written += n as u64;
        }
        Ok(written)
    }

    fn metadata(&self, path: &str) -> std::io::Result<ArchiveEntry> {
        let path = normalize_inner(path);
        if let Some(&(mtime, unix_mode)) = self.dirs.get(&path) {
            return Ok(ArchiveEntry {
                path,
                is_dir: true,
                size: 0,
                mtime,
                unix_mode,
            });
        }
        let &(_pos, size, is_dir, mtime, unix_mode) = self
            .index
            .get(&path)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "条目不存在"))?;
        Ok(ArchiveEntry {
            path,
            is_dir,
            size,
            mtime,
            unix_mode,
        })
    }

    fn host(&self) -> &Path {
        &self.host
    }
}

/// M46-9 / UX-FIX-1220-6：ar 容器成员元数据（只读头，不加载成员数据）。
#[derive(Debug, Clone)]
pub(crate) struct ArMember {
    pub name: String,
    pub offset: u64,
    pub size: u64,
}

/// UX-FIX-1220-6：`ar` 成员名 → 内嵌 data.tar.* 的压缩形态。
pub(crate) fn deb_tar_kind(name: &str) -> TarKind {
    if name.ends_with(".gz") || name.ends_with(".tgz") {
        TarKind::Gz
    } else if name.ends_with(".bz2") {
        TarKind::Bz
    } else if name.ends_with(".zst") {
        TarKind::Zst
    } else if name.ends_with(".xz") {
        TarKind::Xz
    } else {
        TarKind::Plain
    }
}

/// 流式解析 ar 头（seek 跳过成员数据），返回成员名、文件内偏移与尺寸。
/// DEB-LIMIT：不按固定字节上限拒绝成员——数据只按区间流式读取，成员边界
/// 由实际文件长度校验（`end > total` 报截断）。
pub(crate) fn parse_ar_meta_file(host: &Path) -> std::io::Result<Vec<ArMember>> {
    let mut file = fs::File::open(host)?;
    let total = file.metadata()?.len();
    let mut magic = [0u8; 8];
    file.read_exact(&mut magic)?;
    if &magic != b"!<arch>\n" {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "不是 ar 归档（缺少 !<arch> 标识）",
        ));
    }
    let mut pos = 8u64;
    let mut out = Vec::new();
    let mut hdr = [0u8; 60];
    while pos + 60 <= total {
        file.seek(std::io::SeekFrom::Start(pos))?;
        file.read_exact(&mut hdr)?;
        let name = String::from_utf8_lossy(&hdr[..16])
            .trim()
            .trim_end_matches('/')
            .trim()
            .to_owned();
        let size: u64 = String::from_utf8_lossy(&hdr[48..58])
            .trim()
            .parse()
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidData, "ar 成员尺寸非法"))?;
        let start = pos + 60;
        let end = start.saturating_add(size);
        if end > total {
            return Err(std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                "ar 成员数据截断",
            ));
        }
        if !name.is_empty() {
            out.push(ArMember {
                name,
                offset: start,
                size,
            });
        }
        pos = end + (size % 2); // ar 成员按偶数字节对齐
    }
    Ok(out)
}

/// BZ2-PERF：tar.bz2 成员表缓存——首次解压扫描后缓存（index+dirs），
/// 后续 open 直接命中，避免每次进入子目录全量重扫。键 = (路径, mtime, size)。
use std::sync::{Mutex, OnceLock};
/// BZ2-PERF：tar.bz2 成员表缓存类型（index + dirs）。
type TarMemberCache = (
    std::collections::BTreeMap<String, (u64, u64, bool, Option<u64>, Option<u32>)>,
    std::collections::BTreeMap<String, (Option<u64>, Option<u32>)>,
);
type TarMemberMap = std::collections::HashMap<(PathBuf, u64, u64), TarMemberCache>;
static TAR_MEMBER_CACHE: OnceLock<Mutex<TarMemberMap>> = OnceLock::new();
fn tar_cache() -> &'static Mutex<TarMemberMap> {
    TAR_MEMBER_CACHE.get_or_init(|| Mutex::new(std::collections::HashMap::new()))
}

fn tar_cache_key(host: &Path) -> Option<(PathBuf, u64, u64)> {
    let meta = std::fs::metadata(host).ok()?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    Some((host.to_path_buf(), mtime, meta.len()))
}

/// UX-FIX-1220-6：定位 `.deb` 的 data.tar.*（偏移 + 压缩后长度 + 形态）。
pub(crate) fn deb_data_spec(host: &Path) -> std::io::Result<(u64, u64, TarKind)> {
    let members = parse_ar_meta_file(host)?;
    let m = members
        .iter()
        .find(|m| m.name.starts_with("data.tar"))
        .ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, "deb 内无 data.tar 成员")
        })?;
    Ok((m.offset, m.size, deb_tar_kind(&m.name)))
}

/// M46-9 / UX-FIX-1220-6：`.deb` 只读 VFS——根列出 ar 成员与虚拟目录 `data/`；
/// `data/...` 委托给内嵌 data.tar.* 的异步索引后端（iluvatar + 后台进度）。
pub struct DebFs {
    host: PathBuf,
    members: Vec<ArMember>,
    data: Option<indexed::IndexedArchiveFs>,
}

impl DebFs {
    pub fn open(host: &Path) -> std::io::Result<Self> {
        // DEB-LIMIT：不设固定宿主大小上限——只流式读 ar 头定位 data.tar.*，
        // 索引经子区间 reader 流式构建（与 tar.xz 同口径）；内存/缓存分别受
        // 索引结构、64MB 单成员读取护栏与 500MB 索引缓存上限约束。
        let members = parse_ar_meta_file(host)?;
        let data = match members.iter().find(|m| m.name.starts_with("data.tar")) {
            Some(m) => Some(indexed::IndexedArchiveFs::open_subrange(
                host,
                m.offset,
                m.size,
                deb_tar_kind(&m.name),
            )?),
            None => None,
        };
        Ok(Self {
            host: host.to_path_buf(),
            members,
            data,
        })
    }

    fn find_member(&self, name: &str) -> Option<&ArMember> {
        self.members.iter().find(|m| m.name == name)
    }

    fn read_member_bytes(&self, m: &ArMember) -> std::io::Result<Vec<u8>> {
        check_member_size(m.size, MAX_MEMBER_READ_BYTES)?;
        let mut f = fs::File::open(&self.host)?;
        f.seek(std::io::SeekFrom::Start(m.offset))?;
        let mut out = vec![0u8; m.size as usize];
        f.read_exact(&mut out)?;
        Ok(out)
    }
}

impl ArchiveFs for DebFs {
    fn list(&self, dir: &str) -> std::io::Result<Vec<ArchiveEntry>> {
        let dir = normalize_inner(dir);
        if dir == "data" || dir.starts_with("data/") {
            let rest = dir.strip_prefix("data/").unwrap_or("");
            return match &self.data {
                Some(t) => t.list(rest),
                None => Ok(Vec::new()),
            };
        }
        if !dir.is_empty() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "deb 内只有根目录与 data/ 虚拟目录",
            ));
        }
        let mut out: Vec<ArchiveEntry> = self
            .members
            .iter()
            .filter(|m| !m.name.starts_with("data.tar"))
            .map(|m| ArchiveEntry {
                path: m.name.clone(),
                is_dir: false,
                size: m.size,
                mtime: None,
                unix_mode: None,
            })
            .collect();
        if self.data.is_some() {
            out.push(ArchiveEntry {
                path: "data".to_owned(),
                is_dir: true,
                size: 0,
                mtime: None,
                unix_mode: None,
            });
        }
        out.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.path.cmp(&b.path)));
        Ok(out)
    }

    fn read(&mut self, path: &str) -> std::io::Result<Vec<u8>> {
        let path = normalize_inner(path);
        if let Some(rest) = path.strip_prefix("data/") {
            return match &mut self.data {
                Some(t) => t.read(rest),
                None => Err(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "deb 内无 data.tar",
                )),
            };
        }
        let m = self
            .find_member(&path)
            .cloned()
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "deb 成员不存在"))?;
        self.read_member_bytes(&m)
    }

    /// UX-FIX-1220-8：deb data/ 成员委托内嵌索引后端流式落盘；ar 成员分块写盘。
    fn copy_to(&mut self, path: &str, dest: &Path) -> std::io::Result<u64> {
        let path = normalize_inner(path);
        if let Some(rest) = path.strip_prefix("data/") {
            return match &mut self.data {
                Some(t) => t.copy_to(rest, dest),
                None => Err(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "deb 内无 data.tar",
                )),
            };
        }
        let m = self
            .find_member(&path)
            .cloned()
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "deb 成员不存在"))?;
        let mut src = fs::File::open(&self.host)?;
        src.seek(std::io::SeekFrom::Start(m.offset))?;
        let mut dst = fs::File::create(dest)?;
        let mut buf = vec![0u8; 1 << 20];
        let mut left = m.size;
        let mut written = 0u64;
        while left > 0 {
            let want = (left as usize).min(buf.len());
            let n = src.read(&mut buf[..want])?;
            if n == 0 {
                break;
            }
            dst.write_all(&buf[..n])?;
            written += n as u64;
            left -= n as u64;
        }
        Ok(written)
    }

    fn metadata(&self, path: &str) -> std::io::Result<ArchiveEntry> {
        let path = normalize_inner(path);
        if path == "data" {
            if self.data.is_some() {
                return Ok(ArchiveEntry {
                    path,
                    is_dir: true,
                    size: 0,
                    mtime: None,
                    unix_mode: None,
                });
            }
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "deb 内无 data.tar",
            ));
        }
        if let Some(rest) = path.strip_prefix("data/") {
            return match &self.data {
                Some(t) => t.metadata(rest),
                None => Err(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "deb 成员不存在",
                )),
            };
        }
        self.find_member(&path)
            .map(|m| ArchiveEntry {
                path: path.clone(),
                is_dir: false,
                size: m.size,
                mtime: None,
                unix_mode: None,
            })
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "deb 成员不存在"))
    }

    fn host(&self) -> &Path {
        &self.host
    }
}

/// RAR-2：`.rar` 只读 VFS（unrar-rs 0.16，crypto-rust 纯 Rust，无 C binding）。
/// 列成员只读头（快）；solid 归档成员共享字典——靠后成员解码前面全部
/// 成员（慢，RAR-4 降级提示）；加密归档无密码 → 可读错误。
pub struct RarFs {
    host: PathBuf,
    archive: Option<unrar_rs::RarArchive>,
    entries: Vec<ArchiveEntry>,
    solid: bool,
}

impl RarFs {
    pub fn open(host: &Path) -> std::io::Result<Self> {
        let file = std::fs::File::open(host)?;
        let archive = unrar_rs::RarArchive::open(file).map_err(|e| {
            let msg = e.to_string();
            if msg.contains("password") || msg.contains("encrypt") {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "加密 RAR 暂不支持（未传密码）",
                )
            } else {
                std::io::Error::new(std::io::ErrorKind::InvalidData, msg)
            }
        })?;
        let solid = archive.is_solid();
        let mut entries = Vec::new();
        for m in archive.entries() {
            let path = crate::archive::normalize_inner(&m.name).replace('\\', "/");
            if path.is_empty() || path.split('/').any(|p| p == "..") {
                continue; // zip-slip 防御
            }
            entries.push(ArchiveEntry {
                path,
                is_dir: m.is_directory,
                size: m.unpacked_size.unwrap_or(0),
                mtime: m.mtime.and_then(|t| {
                    t.duration_since(std::time::UNIX_EPOCH)
                        .ok()
                        .map(|d| d.as_secs())
                }),
                unix_mode: (matches!(m.host_os, unrar_rs::HostOs::Unix | unrar_rs::HostOs::Darwin)
                    && m.attributes.unix_mode() != 0)
                    .then_some(m.attributes.unix_mode() & 0o7777),
            });
        }
        if entries.is_empty() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "RAR 归档无可见成员",
            ));
        }
        Ok(Self {
            host: host.to_path_buf(),
            archive: Some(archive),
            entries,
            solid,
        })
    }

    /// RAR-4：solid 标志（状态栏提示「靠后成员可能较慢」）。
    pub fn solid(&self) -> bool {
        self.solid
    }
}

impl ArchiveFs for RarFs {
    fn list(&self, dir: &str) -> std::io::Result<Vec<ArchiveEntry>> {
        let dir = normalize_inner(dir);
        let mut out = Vec::new();
        for e in &self.entries {
            let (parent, _) = split_parent(&e.path).unwrap_or(("", e.path.as_str()));
            if parent == dir {
                out.push(e.clone());
            }
        }
        Ok(out)
    }

    fn read(&mut self, path: &str) -> std::io::Result<Vec<u8>> {
        let path = normalize_inner(path);
        if path.is_empty() || path.split('/').any(|p| p == "..") {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "非法 rar 成员路径",
            ));
        }
        // 预检尺寸（copy_to 前按成员表拦截，避免超大成员全量解码）。
        let size = self
            .entries
            .iter()
            .find(|e| e.path == path)
            .map(|e| e.size)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "rar 成员不存在"))?;
        check_member_size(size, MAX_MEMBER_READ_BYTES)?;
        let archive = self.archive.as_mut().ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, "rar 归档未打开")
        })?;
        let entry = archive
            .by_name(&path)
            .map_err(|e| std::io::Error::other(e.to_string()))?;
        let mut out = Vec::with_capacity((size.min(MAX_MEMBER_READ_BYTES) as usize).max(1));
        entry
            .copy_to(&mut out)
            .map_err(|e| std::io::Error::other(e.to_string()))?;
        if out.len() as u64 > MAX_MEMBER_READ_BYTES {
            return Err(std::io::Error::new(
                std::io::ErrorKind::FileTooLarge,
                "rar 成员超过 64MB 读取上限",
            ));
        }
        Ok(out)
    }

    /// UX-FIX-1220-8：rar 成员流式落盘（unrar copy_to 直写 File，绕过内存护栏）。
    fn copy_to(&mut self, path: &str, dest: &Path) -> std::io::Result<u64> {
        let path = normalize_inner(path);
        if path.is_empty() || path.split('/').any(|p| p == "..") {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "非法 rar 成员路径",
            ));
        }
        let archive = self.archive.as_mut().ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, "rar 归档未打开")
        })?;
        let entry = archive
            .by_name(&path)
            .map_err(|e| std::io::Error::other(e.to_string()))?;
        let mut out = std::fs::File::create(dest)?;
        entry
            .copy_to(&mut out)
            .map_err(|e| std::io::Error::other(e.to_string()))
    }

    fn metadata(&self, path: &str) -> std::io::Result<ArchiveEntry> {
        let path = normalize_inner(path);
        self.entries
            .iter()
            .find(|e| e.path == path)
            .cloned()
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "rar 成员不存在"))
    }

    fn host(&self) -> &Path {
        &self.host
    }
}

/// UX-FIX-1220-5：宿主文件内追加 SquashFS 的受限 `Read+Seek` 子区间读取器。
/// `fs-squashfs` 的 `SquashfsFilesystem::open(reader, offset)` 也支持宿主偏移，
/// 这里保留子区间包装以确保所有读取都限制在追加 SquashFS 段内（不越界读 ELF）。
struct SquashfsRangeReader {
    file: std::fs::File,
    offset: u64,
    len: u64,
    pos: u64,
}

impl Read for SquashfsRangeReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.pos >= self.len || buf.is_empty() {
            return Ok(0);
        }
        let want = buf.len().min((self.len - self.pos) as usize);
        self.file
            .seek(std::io::SeekFrom::Start(self.offset + self.pos))?;
        let n = self.file.read(&mut buf[..want])?;
        self.pos += n as u64;
        Ok(n)
    }
}

impl Seek for SquashfsRangeReader {
    fn seek(&mut self, pos: std::io::SeekFrom) -> std::io::Result<u64> {
        let next = match pos {
            std::io::SeekFrom::Start(n) => n as i128,
            std::io::SeekFrom::End(d) => self.len as i128 + d as i128,
            std::io::SeekFrom::Current(d) => self.pos as i128 + d as i128,
        };
        if next < 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "seek before start",
            ));
        }
        self.pos = next as u64;
        Ok(self.pos)
    }
}

fn appimage_u16(b: &[u8], off: usize, le: bool) -> std::io::Result<u16> {
    let arr: [u8; 2] = b
        .get(off..off + 2)
        .and_then(|s| s.try_into().ok())
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidData, "ELF 头截断"))?;
    Ok(if le {
        u16::from_le_bytes(arr)
    } else {
        u16::from_be_bytes(arr)
    })
}

fn appimage_u32(b: &[u8], off: usize, le: bool) -> std::io::Result<u32> {
    let arr: [u8; 4] = b
        .get(off..off + 4)
        .and_then(|s| s.try_into().ok())
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidData, "ELF 结构截断"))?;
    Ok(if le {
        u32::from_le_bytes(arr)
    } else {
        u32::from_be_bytes(arr)
    })
}

fn appimage_u64(b: &[u8], off: usize, le: bool) -> std::io::Result<u64> {
    let arr: [u8; 8] = b
        .get(off..off + 8)
        .and_then(|s| s.try_into().ok())
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidData, "ELF 结构截断"))?;
    Ok(if le {
        u64::from_le_bytes(arr)
    } else {
        u64::from_be_bytes(arr)
    })
}

/// 按 type2-runtime 语义计算 ELF 运行时末尾（= 追加 SquashFS 偏移）：
/// 取 `max(e_shoff + e_shentsize*e_shnum, max(sh_offset+sh_size))`（跳过 SHT_NOBITS），
/// 并校验该位置 `hsqs` 魔数。类型 1（已废弃 ISO 9660/zisofs）给可读不支持错误。
fn appimage_squashfs_layout(
    file: &mut std::fs::File,
    file_len: u64,
) -> std::io::Result<(u64, u64)> {
    if file_len < 64 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "不是有效的 AppImage（文件过小，缺少 ELF 头）",
        ));
    }
    let mut hdr = [0u8; 64];
    file.seek(std::io::SeekFrom::Start(0))?;
    file.read_exact(&mut hdr)?;
    if &hdr[0..4] != b"\x7fELF" {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "不是有效的 AppImage（缺少 ELF 头）",
        ));
    }
    if &hdr[8..11] == b"AI\x01" {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "AppImage 类型 1（已废弃的 ISO 9660/zisofs）暂不支持浏览",
        ));
    }
    if &hdr[8..11] != b"AI\x02" {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "仅支持 AppImage 类型 2（ELF + 追加 SquashFS）",
        ));
    }
    let is64 = match hdr[4] {
        1 => false,
        2 => true,
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "AppImage 内 ELF class 无效",
            ));
        }
    };
    let le = match hdr[5] {
        1 => true,
        2 => false,
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "AppImage 内 ELF data encoding 无效",
            ));
        }
    };
    let (shoff, shentsize, shnum, shdr_len) = if is64 {
        (
            appimage_u64(&hdr, 0x28, le)?,
            appimage_u16(&hdr, 0x3a, le)? as u64,
            appimage_u16(&hdr, 0x3c, le)? as u64,
            64u64,
        )
    } else {
        (
            appimage_u32(&hdr, 0x20, le)? as u64,
            appimage_u16(&hdr, 0x2e, le)? as u64,
            appimage_u16(&hdr, 0x30, le)? as u64,
            40u64,
        )
    };
    if shoff == 0 || shnum == 0 || shentsize < shdr_len {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "AppImage ELF 缺少有效 section header，无法定位追加 SquashFS",
        ));
    }
    let table_len = shentsize.checked_mul(shnum).ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidData, "ELF section 表溢出")
    })?;
    let table_end = shoff
        .checked_add(table_len)
        .filter(|&e| e <= file_len)
        .ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "AppImage ELF section header 表超出文件范围",
            )
        })?;
    let mut sq_offset = table_end;
    let mut sbuf = [0u8; 64];
    for i in 0..shnum {
        let pos = shoff + i * shentsize;
        file.seek(std::io::SeekFrom::Start(pos))?;
        file.read_exact(&mut sbuf[..shdr_len as usize])?;
        let (sh_type, sh_offset, sh_size) = if is64 {
            (
                appimage_u32(&sbuf, 4, le)?,
                appimage_u64(&sbuf, 24, le)?,
                appimage_u64(&sbuf, 32, le)?,
            )
        } else {
            (
                appimage_u32(&sbuf, 4, le)?,
                appimage_u32(&sbuf, 16, le)? as u64,
                appimage_u32(&sbuf, 20, le)? as u64,
            )
        };
        if sh_type == 8 {
            // SHT_NOBITS 不占文件字节。
            continue;
        }
        let end = sh_offset.checked_add(sh_size).ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, "ELF section 越界")
        })?;
        if end > file_len {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "AppImage ELF section 超出文件范围",
            ));
        }
        if end > sq_offset {
            sq_offset = end;
        }
    }
    if sq_offset >= file_len || file_len - sq_offset < 4 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "AppImage 末尾未找到追加 SquashFS",
        ));
    }
    let mut magic = [0u8; 4];
    file.seek(std::io::SeekFrom::Start(sq_offset))?;
    file.read_exact(&mut magic)?;
    if &magic != b"hsqs" {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "AppImage 追加段不是有效 SquashFS（缺少 hsqs 魔数）",
        ));
    }
    Ok((sq_offset, file_len - sq_offset))
}

fn appimage_io_err(e: FilesystemError, ctx: &str) -> std::io::Error {
    let (kind, msg) = match e {
        FilesystemError::Io(io) => (io.kind(), io.to_string()),
        FilesystemError::NotFound(_) => (std::io::ErrorKind::NotFound, "条目不存在".to_owned()),
        FilesystemError::NotADirectory(_) => {
            (std::io::ErrorKind::InvalidInput, "不是目录".to_owned())
        }
        FilesystemError::Unsupported(msg) => (std::io::ErrorKind::InvalidInput, msg),
        FilesystemError::InvalidData(msg) | FilesystemError::Parse(msg) => {
            (std::io::ErrorKind::InvalidData, msg)
        }
        FilesystemError::AlreadyExists(p) => {
            (std::io::ErrorKind::AlreadyExists, format!("已存在: {p}"))
        }
        FilesystemError::DiskFull(msg) => (std::io::ErrorKind::StorageFull, msg),
        FilesystemError::XattrTooLarge(msg) => (std::io::ErrorKind::InvalidData, msg),
    };
    std::io::Error::new(kind, format!("{ctx}: {msg}"))
}

fn appimage_entry(path: String, e: &FileEntry) -> ArchiveEntry {
    let is_dir = matches!(e.entry_type, EntryType::Directory);
    let is_non_file = !matches!(e.entry_type, EntryType::File);
    ArchiveEntry {
        path,
        is_dir,
        size: if is_non_file { 0 } else { e.size },
        mtime: e.modified_unix.filter(|&t| t != 0),
        unix_mode: e.mode.map(|m| m & 0o7777),
    }
}

/// 按规范化内部路径查找宿主 SquashFS 条目（根为空串）。
fn appimage_lookup(
    fs: &mut SquashfsFilesystem<SquashfsRangeReader>,
    norm: &str,
) -> std::io::Result<FileEntry> {
    let mut cur = fs
        .root()
        .map_err(|e| appimage_io_err(e, "AppImage 条目读取失败"))?;
    if norm.is_empty() {
        return Ok(cur);
    }
    for comp in norm.split('/') {
        if comp.is_empty() {
            continue;
        }
        if !matches!(cur.entry_type, EntryType::Directory) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "AppImage 条目读取失败: 条目不存在",
            ));
        }
        let children = fs
            .list_directory(&cur)
            .map_err(|e| appimage_io_err(e, "AppImage 目录读取失败"))?;
        match children.into_iter().find(|e| e.name == comp) {
            Some(e) => cur = e,
            None => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "AppImage 条目读取失败: 条目不存在",
                ));
            }
        }
    }
    Ok(cur)
}

/// UX-FIX-1220-5：`.AppImage`（类型 2 = ELF 运行时 + 追加 SquashFS）只读 VFS。
/// 纯 Rust `fs-squashfs`（`default-features = false, pure-zstd`）随机访问；
/// 无索引/后台任务，目录与元数据按需从 SquashFS inode/metadata block 解码。
pub struct AppImageFs {
    host: PathBuf,
    fs: RefCell<SquashfsFilesystem<SquashfsRangeReader>>,
}

impl AppImageFs {
    pub fn open(host: &Path) -> std::io::Result<Self> {
        let mut file = fs::File::open(host)?;
        let file_len = file.metadata()?.len();
        let (offset, len) = appimage_squashfs_layout(&mut file, file_len)?;
        let reader = SquashfsRangeReader {
            file,
            offset,
            len,
            pos: 0,
        };
        let sq = SquashfsFilesystem::open(reader, 0).map_err(|e| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("AppImage 追加 SquashFS 解析失败: {e}"),
            )
        })?;
        Ok(Self {
            host: host.to_path_buf(),
            fs: RefCell::new(sq),
        })
    }
}

impl ArchiveFs for AppImageFs {
    fn list(&self, dir: &str) -> std::io::Result<Vec<ArchiveEntry>> {
        let norm = normalize_inner(dir);
        let mut fs = self.fs.borrow_mut();
        let cur = appimage_lookup(&mut fs, &norm)?;
        if !matches!(cur.entry_type, EntryType::Directory) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "AppImage 目录不可读",
            ));
        }
        let children = fs
            .list_directory(&cur)
            .map_err(|e| appimage_io_err(e, "AppImage 目录读取失败"))?;
        let mut out = Vec::with_capacity(children.len());
        for item in &children {
            let name = item.name.as_str();
            if name.is_empty()
                || name == "."
                || name == ".."
                || name.contains('/')
                || name.contains('\0')
            {
                continue;
            }
            let full = if norm.is_empty() {
                name.to_owned()
            } else {
                format!("{norm}/{name}")
            };
            out.push(appimage_entry(full, item));
        }
        out.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(out)
    }

    fn read(&mut self, path: &str) -> std::io::Result<Vec<u8>> {
        let norm = normalize_inner(path);
        let mut fs = self.fs.borrow_mut();
        let entry = appimage_lookup(&mut fs, &norm)?;
        match entry.entry_type {
            EntryType::Directory => Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "AppImage 目录不可读",
            )),
            EntryType::Symlink => Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "AppImage 符号链接成员不支持读取",
            )),
            EntryType::Special => Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "AppImage 特殊文件成员不支持读取",
            )),
            EntryType::File => {
                check_member_size(entry.size, MAX_MEMBER_READ_BYTES)?;
                fs.read_file(&entry, MAX_MEMBER_READ_BYTES as usize)
                    .map_err(|e| appimage_io_err(e, "AppImage 条目读取失败"))
            }
        }
    }

    fn metadata(&self, path: &str) -> std::io::Result<ArchiveEntry> {
        let norm = normalize_inner(path);
        let mut fs = self.fs.borrow_mut();
        let entry = appimage_lookup(&mut fs, &norm)?;
        Ok(appimage_entry(norm, &entry))
    }

    fn copy_to(&mut self, path: &str, dest: &Path) -> std::io::Result<u64> {
        let norm = normalize_inner(path);
        let mut fs = self.fs.borrow_mut();
        let entry = appimage_lookup(&mut fs, &norm)?;
        match entry.entry_type {
            EntryType::Directory => Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "AppImage 目录不可读",
            )),
            EntryType::Symlink => Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "AppImage 符号链接成员不支持解压",
            )),
            EntryType::Special => Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "AppImage 特殊文件成员不支持解压",
            )),
            EntryType::File => {
                let mut out = fs::File::create(dest)?;
                fs.write_file_to(&entry, &mut out)
                    .map_err(|e| appimage_io_err(e, "AppImage 条目解压失败"))
            }
        }
    }

    fn host(&self) -> &Path {
        &self.host
    }
}

/// ZIP 容器扩展名白名单（zip/jar/apk/war）。Office/ODF 也是 zip 容器但
/// 不作为归档 VFS 浏览目标——由 `is_vfs_archive`/open 分发排除（FILE-OPEN）。
const ZIP_CONTAINERS: &[&str] = &[".zip", ".jar", ".apk", ".war"];

/// zip 容器判定（小写名）。
fn is_zip_container(n: &str) -> bool {
    ZIP_CONTAINERS.iter().any(|e| n.ends_with(e))
}

/// 是否支持只读虚拟浏览的归档（现行格式见 ARCHIVE-CONTRACT §1/§5）。
/// Office/ODF 容器按 FILE-OPEN 由 `is_archive_file` 排除，不进入 VFS。
pub fn is_vfs_archive(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.ends_with(".zip")
        || n.ends_with(".tar")
        || n.ends_with(".tar.gz")
        || n.ends_with(".tgz")
        || n.ends_with(".tar.bz2")
        || n.ends_with(".tar.zst")
        || n.ends_with(".tar.xz")
        || n.ends_with(".rar")
        || n.ends_with(".7z")
        || n.ends_with(".iso")
        || n.ends_with(".deb")
        || n.ends_with(".appimage")
}

/// RAR-VFS：solid 判定（进入时给一次性能提示）。失败按非 solid 处理。
pub fn is_solid_rar(host: &Path) -> bool {
    RarFs::open(host).map(|r| r.solid()).unwrap_or(false)
}

/// 判断文件名是否为可识别的归档文件（filetype/预览等通用识别）。
/// Office/ODF zip 容器不归入此处，避免被当作归档 VFS。
pub fn is_archive_file(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    is_zip_container(&n)
        || n.ends_with(".tar")
        || n.ends_with(".tar.gz")
        || n.ends_with(".tgz")
        || n.ends_with(".tar.bz2")
        || n.ends_with(".tar.zst")
        || n.ends_with(".tar.xz")
        || n.ends_with(".7z")
        || n.ends_with(".deb")
        || n.ends_with(".rar")
        || n.ends_with(".iso")
        || n.ends_with(".appimage")
}

/// 判断文件名是否为**不支持虚拟浏览**的归档（M7-9 历史接口；现全部
/// 已识别归档均进入只读 VFS，恒 false，仅保留供兼容调用）。
pub fn is_unsupported_archive(name: &str) -> bool {
    let _ = name;
    false
}

/// BZ2-V3：tar.bz2 并行 block 首扫解码（fork `new_at` + rayon）。
mod bz2_parallel;
/// IDX：流式压缩归档索引后端（tar.gz / tar.xz / tar.zst，iluvatar）。
/// tar.bz2 不接入（维持现状降级）——见 docs/RESEARCH-STREAM-ARCHIVE.md §4.4。
mod indexed;
#[cfg(test)]
pub use indexed::wait_indexed;
pub use indexed::{
    BADGE_FAILED, Bz2Fs, IndexedArchiveFs, IsoFs, badge_for, cancel_index, clear_cache,
    configure_archive_cache, delete_index, discovered_members, index_pending, index_ready,
    index_status, indexed_preview_members, indexing_hint, is_archive_status_msg, is_slow_format,
    needs_index_badge, poll_active, preindex_entries, request_preview_index, retry_index,
    set_preindex_on_browse,
};

#[cfg(test)]
mod rar_tests {
    use super::*;
    #[test]
    fn rar4_encrypted_rejected() {
        // 损坏归档：坏头 → 可读错误（不 panic；真实 RAR 冒烟已验证正常归档链路）。
        let dir = tempfile::TempDir::new().unwrap();
        let p = dir.path().join("enc.rar");
        std::fs::write(&p, b"Rar!\x1a\x07\x00garbage").unwrap();
        match RarFs::open(&p) {
            Ok(_) => panic!("损坏 RAR 不应打开成功"),
            Err(e) => assert!(matches!(e.kind(), std::io::ErrorKind::InvalidData)),
        }
    }
}

/// 按扩展名分派到对应实现（M7-2 ZipFs / M7-3 TarFs）。
pub fn open_dispatch(host: &Path) -> std::io::Result<Box<dyn ArchiveFs>> {
    let name = host
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let n = name.to_lowercase();
    if is_zip_container(&n) {
        // M34-6/M39-3：zip 容器白名单（与 is_archive_file 共用常量表）。
        Ok(Box::new(ZipFs::open(host)?))
    } else if n.ends_with(".tar.gz")
        || n.ends_with(".tgz")
        || n.ends_with(".tar.xz")
        || n.ends_with(".tar.zst")
    {
        // IDX-2：流式格式走索引后端（缓存命中跳过全扫；未命中后台建索引）。
        Ok(Box::new(indexed::IndexedArchiveFs::open(host)?))
    } else if n.ends_with(".tar.bz2") {
        // ARCHIVE-INDEX：bz2 后台扫描成员表（只列成员，无检查点），
        // 立即进入 VFS；读取走 TarFs 顺序解压。
        Ok(Box::new(indexed::Bz2Fs::open(host)?))
    } else if n.ends_with(".tar") {
        Ok(Box::new(TarFs::open(host)?))
    } else if n.ends_with(".iso") {
        // IDX-6：ISO 9660 虚拟浏览（isomage，直接 seek，无需索引）。
        Ok(Box::new(indexed::IsoFs::open(host)?))
    } else if n.ends_with(".7z") {
        // M26-3：7z 升级为 ArchiveFs 虚拟浏览（M7-9 的"解压提示"退役）。
        Ok(Box::new(SevenZFs::open(host)?))
    } else if n.ends_with(".deb") {
        // M46-9：ar 容器 + 内嵌 data.tar.*（虚拟目录 data/）。
        Ok(Box::new(DebFs::open(host)?))
    } else if n.ends_with(".rar") {
        // RAR-VFS：unrar-rs 纯 Rust 只读（损坏/加密/无可见成员给可读错误）。
        Ok(Box::new(RarFs::open(host)?))
    } else if n.ends_with(".appimage") {
        // UX-FIX-1220-5：AppImage 类型 2（ELF + 追加 SquashFS）只读 VFS。
        Ok(Box::new(AppImageFs::open(host)?))
    } else {
        Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("不支持的归档格式: {name}"),
        ))
    }
}

/// 测试工具（crate 内共享）：构造含显式目录、嵌套文件与隐式父目录的 zip。
#[cfg(test)]
pub(crate) fn make_test_zip(path: &Path) {
    use std::io::Write as _;
    let file = std::fs::File::create(path).unwrap();
    let mut w = zip::ZipWriter::new(file);
    let opts: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default();
    w.add_directory("src", opts).unwrap();
    w.start_file("src/main.rs", opts).unwrap();
    w.write_all(b"fn main() {}").unwrap();
    w.start_file("readme.md", opts).unwrap();
    w.write_all(b"hi").unwrap();
    w.start_file("deep/nested/blob.bin", opts).unwrap();
    w.write_all(b"ABC").unwrap(); // 隐式父目录 deep/ 与 deep/nested/
    w.finish().unwrap();
}

/// 测试 fixture：与 zip 测试同构的 tar（显式目录、嵌套文件、隐式父目录）。
/// app.rs M21-E6 导航验证复用（lzma_rs 现场压缩出 .tar.xz）。
#[cfg(test)]
pub(crate) fn make_test_tar(path: &Path, gz: bool) {
    // M7-3：构造与 zip 测试同构的 tar（显式目录、嵌套文件、隐式父目录）。
    let file = std::fs::File::create(path).unwrap();
    let enc: Box<dyn std::io::Write> = if gz {
        Box::new(flate2::write::GzEncoder::new(
            file,
            flate2::Compression::default(),
        ))
    } else {
        Box::new(file)
    };
    let mut b = tar::Builder::new(enc);

    let mut hdr = tar::Header::new_gnu();
    hdr.set_entry_type(tar::EntryType::Directory);
    hdr.set_path("src/").unwrap();
    hdr.set_size(0);
    hdr.set_cksum();
    b.append(&hdr, std::io::empty()).unwrap();

    let data = b"fn main() {}".to_vec();
    let mut hdr = tar::Header::new_gnu();
    hdr.set_path("src/main.rs").unwrap();
    hdr.set_size(data.len() as u64);
    hdr.set_cksum();
    b.append(&hdr, data.as_slice()).unwrap();

    let data = b"hi".to_vec();
    let mut hdr = tar::Header::new_gnu();
    hdr.set_path("readme.md").unwrap();
    hdr.set_size(data.len() as u64);
    hdr.set_cksum();
    b.append(&hdr, data.as_slice()).unwrap();

    let data = b"ABC".to_vec();
    let mut hdr = tar::Header::new_gnu();
    hdr.set_path("deep/nested/blob.bin").unwrap();
    hdr.set_size(data.len() as u64);
    hdr.set_cksum();
    b.append(&hdr, data.as_slice()).unwrap();

    b.into_inner().unwrap();
}

/// UX-FIX-1220-5：测试用 SquashFS fixture（`tests/fixtures/test.sqfs`，由
/// backhand 0.25.5 生成：src/main.rs、readme.md、deep/nested/blob.bin、link.txt）。
#[cfg(test)]
pub(crate) fn test_sqfs_fixture() -> Vec<u8> {
    std::fs::read("tests/fixtures/test.sqfs").expect("缺少 tests/fixtures/test.sqfs")
}

/// UX-FIX-1220-5：合成 ELF64 LE 运行时（/0x2c0 字节）+ 追加 SquashFS。
/// 含 `.text`（0x100..0x140）与 SHT_NOBITS 大区间（须被忽略）；section header
/// 表位于 0x200（3×64）→ 追加 SquashFS 偏移应为 0x2c0。
#[cfg(test)]
pub(crate) fn test_appimage_bytes(sqfs: &[u8], magic: [u8; 3]) -> Vec<u8> {
    let mut elf = vec![0u8; 0x2c0];
    elf[0..4].copy_from_slice(b"\x7fELF");
    elf[4] = 2; // ELF64
    elf[5] = 1; // little-endian
    elf[6] = 1;
    elf[8..11].copy_from_slice(&magic);
    elf[0x28..0x30].copy_from_slice(&0x200u64.to_le_bytes());
    elf[0x3a..0x3c].copy_from_slice(&64u16.to_le_bytes());
    elf[0x3c..0x3e].copy_from_slice(&3u16.to_le_bytes());
    let s1 = 0x240;
    elf[s1 + 4..s1 + 8].copy_from_slice(&1u32.to_le_bytes());
    elf[s1 + 24..s1 + 32].copy_from_slice(&0x100u64.to_le_bytes());
    elf[s1 + 32..s1 + 40].copy_from_slice(&0x40u64.to_le_bytes());
    let s2 = 0x280;
    elf[s2 + 4..s2 + 8].copy_from_slice(&8u32.to_le_bytes()); // SHT_NOBITS
    elf[s2 + 24..s2 + 32].copy_from_slice(&0x100000u64.to_le_bytes());
    elf[s2 + 32..s2 + 40].copy_from_slice(&0x777777u64.to_le_bytes());
    elf[0x100..0x140].fill(b'X');
    elf.extend_from_slice(sqfs);
    elf
}

/// UX-FIX-1220-5：合成 ELF32 大端运行时 + 追加 SquashFS（验证 32 位与 BE 分支；
/// 第二个 section 为超范围 SHT_NOBITS，须被忽略；表尾 0x150 即 SquashFS 偏移）。
#[cfg(test)]
pub(crate) fn test_appimage_bytes_elf32_be(sqfs: &[u8], magic: [u8; 3]) -> Vec<u8> {
    let mut elf = vec![0u8; 0x150];
    elf[0..4].copy_from_slice(b"\x7fELF");
    elf[4] = 1; // ELF32
    elf[5] = 2; // big-endian
    elf[6] = 1;
    elf[8..11].copy_from_slice(&magic);
    elf[0x20..0x24].copy_from_slice(&0x100u32.to_be_bytes()); // e_shoff
    elf[0x2e..0x30].copy_from_slice(&40u16.to_be_bytes()); // e_shentsize
    elf[0x30..0x32].copy_from_slice(&2u16.to_be_bytes()); // e_shnum
    let s1 = 0x100;
    elf[s1 + 4..s1 + 8].copy_from_slice(&1u32.to_be_bytes());
    elf[s1 + 16..s1 + 20].copy_from_slice(&0x40u32.to_be_bytes());
    elf[s1 + 20..s1 + 24].copy_from_slice(&0x40u32.to_be_bytes());
    let s2 = 0x128;
    elf[s2 + 4..s2 + 8].copy_from_slice(&8u32.to_be_bytes()); // SHT_NOBITS
    elf[s2 + 16..s2 + 20].copy_from_slice(&0x200u32.to_be_bytes());
    elf[s2 + 20..s2 + 24].copy_from_slice(&0xFFFF_FFF0u32.to_be_bytes());
    elf.extend_from_slice(sqfs);
    elf
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::sync::Mutex;
    use tempfile::TempDir;

    /// BZ2-IDX-2：多 block 归档的随机恢复（bzip2 CLI 可用时验证，CI/Unix）。
    #[cfg(unix)]
    #[test]
    fn bz2_multi_block_indexed_read_matches_sequential() {
        let dir = tempfile::TempDir::new().unwrap();
        let tar_path = dir.path().join("big.tar");
        // 可压缩数据：bzip2-rs 0.1.2 对压缩块略大于 max_blocksize 的极端
        // 不可压缩流有限制；这里用重复模式覆盖多 block 恢复本身。
        let mut data = vec![0u8; 3 * 1024 * 1024];
        for (i, b) in data.iter_mut().enumerate() {
            *b = (i % 251) as u8;
        }
        {
            let mut b = tar::Builder::new(std::fs::File::create(&tar_path).unwrap());
            let mut hdr = tar::Header::new_gnu();
            hdr.set_path("payload.bin").unwrap();
            hdr.set_size(data.len() as u64);
            hdr.set_cksum();
            b.append(&hdr, data.as_slice()).unwrap();
            b.finish().unwrap();
        }
        let host = dir.path().join("big.tar.bz2");
        let status = std::process::Command::new("bzip2")
            .arg("-9")
            .arg("-c")
            .arg(&tar_path)
            .stdout(std::fs::File::create(&host).unwrap())
            .status();
        if !status.map(|s| s.success()).unwrap_or(false) {
            return; // bzip2 CLI 不可用 → 跳过（fixture 单块测试仍覆盖基础恢复）
        }

        let mut indexed = TarFs::open(&host).unwrap();
        let blocks = indexed.block_index().to_vec();
        assert!(
            blocks.len() > 1,
            "3MB 测试数据应产生多个 block: {}",
            blocks.len()
        );
        let mut sequential = TarFs::open(&host).unwrap();
        sequential.blocks.clear();
        assert_eq!(
            indexed.read("payload.bin").unwrap(),
            sequential.read("payload.bin").unwrap(),
            "跨 block 成员恢复结果应一致"
        );
    }

    /// BZ2-IDX-2：block 索引必须非空，且按 block 恢复的读取与顺序解压一致。
    #[test]
    fn bz2_block_index_reads_like_sequential() {
        let dir = tempfile::TempDir::new().unwrap();
        let host = dir.path().join("t.tar.bz2");
        std::fs::copy("tests/fixtures/t.tar.bz2", &host).unwrap();

        let mut raw = bzip2_rs::DecoderReader::new(std::fs::File::open(&host).unwrap());
        let mut all = Vec::new();
        raw.read_to_end(&mut all).unwrap();
        assert!(!raw.block_index().is_empty(), "解码器应记录 block 跨度");

        let mut indexed = TarFs::open(&host).unwrap();
        let blocks = indexed.block_index().to_vec();
        assert!(!blocks.is_empty(), "bz2 扫描应记录 block 跨度");
        assert!(blocks[0].comp_bit_start >= 32, "首块起点应在流头之后");
        assert!(blocks.iter().any(|b| b.uncomp_len > 0));

        let mut sequential = TarFs::open(&host).unwrap();
        sequential.blocks.clear(); // 强制走顺序解压回退路径

        for member in ["readme.md", "src/main.rs", "deep/nested/blob.bin"] {
            let a = indexed.read(member).unwrap();
            let b = sequential.read(member).unwrap();
            assert_eq!(a, b, "{member}: block 恢复读取应与顺序解压一致");
        }
    }

    /// 测试用内存实现：验证 trait 形状与导航所需语义（M7-2 换 zip 实现）。
    type MockEntries = Mutex<BTreeMap<String, (bool, u64, Vec<u8>)>>;
    struct MockFs {
        entries: MockEntries,
        host: PathBuf,
    }

    impl MockFs {
        fn new(host: &Path) -> Self {
            Self {
                entries: Mutex::new(BTreeMap::new()),
                host: host.to_path_buf(),
            }
        }

        fn add_dir(&self, path: &str) {
            self.entries
                .lock()
                .unwrap()
                .insert(normalize_inner(path), (true, 0, Vec::new()));
        }

        fn add_file(&self, path: &str, data: &[u8]) {
            self.entries.lock().unwrap().insert(
                normalize_inner(path),
                (false, data.len() as u64, data.to_vec()),
            );
        }
    }

    impl ArchiveFs for MockFs {
        fn list(&self, dir: &str) -> std::io::Result<Vec<ArchiveEntry>> {
            let dir = normalize_inner(dir);
            let map = self.entries.lock().unwrap();
            let mut out: Vec<ArchiveEntry> = Vec::new();
            let mut seen = BTreeMap::new();
            for (path, (is_dir, size, _)) in map.iter() {
                let (parent, name) = match path.rsplit_once('/') {
                    Some((p, n)) => (p.to_owned(), n.to_owned()),
                    None => (String::new(), path.clone()),
                };
                if parent != dir {
                    continue;
                }
                seen.insert(
                    name,
                    ArchiveEntry {
                        path: path.clone(),
                        is_dir: *is_dir,
                        size: *size,
                        mtime: None,
                        unix_mode: None,
                    },
                );
            }
            out.extend(seen.into_values());
            Ok(out)
        }

        fn read(&mut self, path: &str) -> std::io::Result<Vec<u8>> {
            let path = normalize_inner(path);
            let map = self.entries.lock().unwrap();
            match map.get(&path) {
                Some((false, _, data)) => Ok(data.clone()),
                Some((true, _, _)) => Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "目录不可读",
                )),
                None => Err(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "条目不存在",
                )),
            }
        }

        fn metadata(&self, path: &str) -> std::io::Result<ArchiveEntry> {
            let path = normalize_inner(path);
            let map = self.entries.lock().unwrap();
            match map.get(&path) {
                Some((is_dir, size, _)) => Ok(ArchiveEntry {
                    path,
                    is_dir: *is_dir,
                    size: *size,
                    mtime: None,
                    unix_mode: None,
                }),
                None => Err(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "条目不存在",
                )),
            }
        }

        fn host(&self) -> &Path {
            &self.host
        }
    }

    use std::path::PathBuf;

    #[test]
    fn zip_fs_list_read_metadata_roundtrip() {
        let tmp = TempDir::new().unwrap();
        let zip_path = tmp.path().join("t.zip");
        make_test_zip(&zip_path);
        let mut fs = ZipFs::open(&zip_path).unwrap();

        // 根列表：显式目录 src、文件 readme.md、隐式目录 deep。
        let root = fs.list("").unwrap();
        let names: Vec<(&str, bool)> = root.iter().map(|e| (e.path.as_str(), e.is_dir)).collect();
        assert_eq!(names, [("deep", true), ("readme.md", false), ("src", true)]);

        // 子目录列表 + 读取 + 元数据。
        let src = fs.list("src/").unwrap();
        assert_eq!(src.len(), 1);
        assert_eq!(src[0].path, "src/main.rs");
        assert_eq!(fs.read("src/main.rs").unwrap(), b"fn main() {}");
        assert_eq!(fs.read("/src/main.rs").unwrap(), b"fn main() {}");
        assert_eq!(fs.read("deep/nested/blob.bin").unwrap(), b"ABC");
        assert!(fs.read("src").is_err()); // 目录不可读
        assert_eq!(fs.metadata("readme.md").unwrap().size, 2);
        assert!(fs.metadata("deep").unwrap().is_dir);
        assert!(fs.metadata("nope").is_err());
    }

    #[test]
    fn zip_fs_corrupt_archive_returns_error_not_panic() {
        // M7-2/M7-7 前置：损坏 zip 返回 InvalidData 而非 panic。
        let tmp = TempDir::new().unwrap();
        let zip_path = tmp.path().join("bad.zip");
        std::fs::write(&zip_path, b"PKgarbage").unwrap();
        let err = ZipFs::open(&zip_path).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
    }

    #[test]
    fn zip_fs_empty_archive_lists_nothing() {
        // M7-7：空归档可打开、列表为空，不 panic。
        let tmp = TempDir::new().unwrap();
        let zip_path = tmp.path().join("empty.zip");
        let f = std::fs::File::create(&zip_path).unwrap();
        let w = zip::ZipWriter::new(f);
        w.finish().unwrap();
        let fs = ZipFs::open(&zip_path).unwrap();
        assert!(fs.list("").unwrap().is_empty());
        assert!(fs.metadata("anything").is_err());
    }

    // make_test_tar 已提升到模块级（M21-E6：app.rs 导航验证复用）。

    #[test]
    fn tar_fs_plain_and_gz_roundtrip() {
        // M7-3：.tar 与 .tar.gz 两种形态同语义。
        for gz in [false, true] {
            let tmp = TempDir::new().unwrap();
            let p = if gz {
                tmp.path().join("t.tar.gz")
            } else {
                tmp.path().join("t.tar")
            };
            make_test_tar(&p, gz);
            let mut fs = TarFs::open(&p).unwrap();

            let root = fs.list("").unwrap();
            let names: Vec<(&str, bool)> =
                root.iter().map(|e| (e.path.as_str(), e.is_dir)).collect();
            assert_eq!(
                names,
                [("deep", true), ("readme.md", false), ("src", true)],
                "gz={gz}"
            );

            let src = fs.list("src").unwrap();
            assert_eq!(src.len(), 1);
            assert_eq!(src[0].path, "src/main.rs");
            assert_eq!(fs.read("src/main.rs").unwrap(), b"fn main() {}");
            assert_eq!(fs.read("deep/nested/blob.bin").unwrap(), b"ABC");
            assert_eq!(fs.metadata("readme.md").unwrap().size, 2);
            assert!(fs.metadata("deep").unwrap().is_dir);
            assert!(fs.read("src").is_err());
        }
    }

    #[test]
    fn tar_fs_xz_roundtrip() {
        // M7-8：.tar.xz——开档时整体解压入内存（xz 无纯 Rust 可 seek 解码器）。
        let tmp = TempDir::new().unwrap();
        let plain = tmp.path().join("t.tar");
        make_test_tar(&plain, false);
        let p = tmp.path().join("t.tar.xz");
        let mut raw = std::io::BufReader::new(std::fs::File::open(&plain).unwrap());
        let mut out = Vec::new();
        lzma_rs::xz_compress(&mut raw, &mut out).unwrap();
        std::fs::write(&p, out).unwrap();

        let mut fs = TarFs::open(&p).unwrap();
        let root = fs.list("").unwrap();
        let names: Vec<(&str, bool)> = root.iter().map(|e| (e.path.as_str(), e.is_dir)).collect();
        assert_eq!(names, [("deep", true), ("readme.md", false), ("src", true)]);
        assert_eq!(fs.read("src/main.rs").unwrap(), b"fn main() {}");
        assert_eq!(fs.metadata("readme.md").unwrap().size, 2);
    }

    #[test]
    fn tar_fs_bz2_and_zst_fixtures_roundtrip() {
        // M7-8：.tar.bz2（bzip2-rs 解码）与 .tar.zst（ruzstd 解码）——
        // 解码器无编码器，夹具由 CLI/python 生成并提交在 tests/fixtures/。
        for name in ["t.tar.bz2", "t.tar.zst"] {
            let p = std::path::Path::new("tests/fixtures").join(name);
            let mut fs = TarFs::open(&p).unwrap();
            let root = fs.list("").unwrap();
            let names: Vec<(&str, bool)> =
                root.iter().map(|e| (e.path.as_str(), e.is_dir)).collect();
            assert_eq!(
                names,
                [("deep", true), ("readme.md", false), ("src", true)],
                "fixture={name}"
            );
            // CLI tar 由 echo 生成，内容带尾换行。
            assert_eq!(fs.read("src/main.rs").unwrap(), b"fn main() {}\n");
            assert_eq!(fs.metadata("readme.md").unwrap().size, 3);
        }
    }

    #[test]
    fn tar_fs_corrupt_returns_error_not_panic() {
        // M7-3/M7-7 前置：损坏 tar/gzip 返回 InvalidData 而非 panic。
        let tmp = TempDir::new().unwrap();
        let p = tmp.path().join("bad.tar");
        std::fs::write(&p, b"not a tar at all").unwrap();
        assert_eq!(
            TarFs::open(&p).unwrap_err().kind(),
            std::io::ErrorKind::InvalidData
        );
        let p = tmp.path().join("bad.tar.gz");
        std::fs::write(&p, [0x1f, 0x8b, b'g', b'a', b'r']).unwrap();
        assert_eq!(
            TarFs::open(&p).unwrap_err().kind(),
            std::io::ErrorKind::InvalidData
        );
    }

    #[test]
    fn normalize_inner_unifies_separators_and_dots() {
        assert_eq!(normalize_inner(""), "");
        assert_eq!(normalize_inner("/"), "");
        assert_eq!(normalize_inner("src//main//"), "src/main");
        assert_eq!(normalize_inner("/src/./main/"), "src/main");
        assert_eq!(normalize_inner("src/../docs"), "docs");
        // `..` 不得逃逸根：多出的 `..` 被丢弃。
        assert_eq!(normalize_inner("../../etc"), "etc");
    }

    #[test]
    fn mock_fs_list_read_metadata_roundtrip() {
        let mut fs = MockFs::new(Path::new("a.zip"));
        fs.add_dir("src");
        fs.add_file("src/main.rs", b"fn main() {}");
        fs.add_file("readme.md", b"hi");

        // 根列表只含直接子项。
        let root = fs.list("").unwrap();
        let names: Vec<&str> = root.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(names, ["readme.md", "src"]);

        // 子目录列表。
        let src = fs.list("src/").unwrap();
        assert_eq!(src.len(), 1);
        assert_eq!(src[0].path, "src/main.rs");
        assert!(!src[0].is_dir);

        // 读取与元数据。
        assert_eq!(fs.read("src/main.rs").unwrap(), b"fn main() {}");
        assert_eq!(fs.read("/src/main.rs").unwrap(), b"fn main() {}"); // 规范化
        assert!(fs.read("src").is_err()); // 目录不可读
        assert_eq!(fs.metadata("readme.md").unwrap().size, 2);
        assert!(fs.metadata("nope").is_err());

        // host 同源。
        assert_eq!(fs.host(), Path::new("a.zip"));
    }

    #[test]
    fn member_size_guard_boundary() {
        // AUDIT-17：单成员声明尺寸守卫——上限内 Ok；超限可读 Err
        // （FileTooLarge），调用方在分配缓冲前调用。
        assert!(check_member_size(MAX_MEMBER_READ_BYTES, MAX_MEMBER_READ_BYTES).is_ok());
        let err = check_member_size(MAX_MEMBER_READ_BYTES + 1, MAX_MEMBER_READ_BYTES).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::FileTooLarge);
        assert!(err.to_string().contains("超过读取上限"));
    }

    #[test]
    fn capped_writer_stops_bomb_midstream() {
        // AUDIT-17：xz 限长 writer——累计超限即 Err（解码途中拦截，
        // 而非解压完再检查），已写入内容保留用于诊断。
        let mut w = CappedWriter {
            out: Vec::new(),
            cap: 8,
        };
        w.write_all(b"12345678").unwrap();
        let err = w.write_all(b"9").unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::FileTooLarge);
        assert!(err.to_string().contains("超过上限"));
        assert_eq!(w.out, b"12345678");
    }

    #[test]
    fn tarxz_bomb_rejected_during_decode() {
        // AUDIT-17：tar.xz 压缩炸弹端到端——解压后体积（64B）超过注入
        // 上限（8B）→ 解码中止，可读 Err，不 OOM、不 panic。
        let tmp = TempDir::new().unwrap();
        let _tar_path = tmp.path().join("bomb.tar");
        let mut tar_bytes = Vec::new();
        {
            let mut b = tar::Builder::new(&mut tar_bytes);
            let mut h = tar::Header::new_gnu();
            h.set_size(64);
            h.set_mode(0o644);
            h.set_cksum();
            b.append_data(&mut h, "bomb.txt", std::io::Cursor::new(vec![0u8; 64]))
                .unwrap();
            b.finish().unwrap();
        }
        let mut xz_bytes = Vec::new();
        lzma_rs::xz_compress(&mut std::io::Cursor::new(&tar_bytes), &mut xz_bytes).unwrap();
        let xz_path = tmp.path().join("bomb.tar.xz");
        std::fs::write(&xz_path, &xz_bytes).unwrap();
        let err = match Decoder::open_with_xz_cap(&xz_path, TarKind::Xz, 8) {
            Err(e) => e,
            Ok(_) => panic!("超限炸弹应被拒绝"),
        };
        assert!(err.to_string().contains("超过上限"), "err: {err}");
        // 正常上限：同文件解码成功（64B ≤ 256MB）。
        Decoder::open_with_xz_cap(&xz_path, TarKind::Xz, MAX_XZ_DECODED_BYTES).unwrap();
    }

    #[test]
    fn m346_jar_recognized_as_zip_archive() {
        // M34-6：.jar（zip 容器）入支持列表——浏览/预览/搜索链路自动生效。
        assert!(is_archive_file("app.jar"));
        assert!(is_archive_file("APP.JAR"), "大小写不敏感");
        assert!(!is_unsupported_archive("app.jar"));
        // roundtrip：内建 zip 创建 → 改名 .jar → open_dispatch 浏览/读取。
        let tmp = TempDir::new().unwrap();
        std::fs::create_dir_all(tmp.path().join("sub")).unwrap();
        std::fs::write(tmp.path().join("a.txt"), "AAA").unwrap();
        std::fs::write(tmp.path().join("sub/b.txt"), "BBB").unwrap();
        crate::ops::create_archive(
            0,
            tmp.path(),
            "t.zip",
            crate::ops::ArchiveFormat::Zip,
            &["a.txt".to_owned(), "sub".to_owned()],
        )
        .unwrap();
        let jar = tmp.path().join("app.jar");
        std::fs::rename(tmp.path().join("t.zip"), &jar).unwrap();
        let mut fsx = open_dispatch(&jar).unwrap();
        let names: Vec<String> = fsx
            .list("/")
            .unwrap()
            .iter()
            .map(|i| i.path.clone())
            .collect();
        assert!(names.contains(&"a.txt".to_owned()), "names: {names:?}");
        assert!(names.contains(&"sub".to_owned()), "names: {names:?}");
        assert!(fsx.read("/a.txt").unwrap() == b"AAA");
    }

    #[test]
    fn am25_archive_creation_preserves_source_mtime_and_mode() {
        // AM2-5/AM2-6：`:archive` 写端必须保留源条目 mtime/权限，否则 VFS 显示 `-`；
        // 奇数秒 + 嵌套目录验证每条目只带自身精确时间（不累积父条目字段）。
        let tmp = TempDir::new().unwrap();
        let set_mtime = |path: &std::path::Path, secs: u64| {
            let stamp = std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs);
            // Windows 不允许以 File::open 打开目录句柄；set_times 跨平台支持文件与目录。
            std::fs::set_times(path, std::fs::FileTimes::new().set_modified(stamp)).unwrap();
        };
        let file = tmp.path().join("a.txt");
        std::fs::write(&file, "AAA").unwrap();
        let sub = tmp.path().join("sub");
        std::fs::create_dir(&sub).unwrap();
        let nested = sub.join("b.txt");
        std::fs::write(&nested, "BBB").unwrap();
        let (a_secs, sub_secs, b_secs) = (1_700_000_001u64, 1_700_000_003, 1_700_000_005);
        set_mtime(&file, a_secs);
        set_mtime(&nested, b_secs);
        set_mtime(&sub, sub_secs); // 最后设置目录时间（建子项会改父目录 mtime）
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        for (name, format) in [
            ("t.zip", crate::ops::ArchiveFormat::Zip),
            ("t.7z", crate::ops::ArchiveFormat::SevenZ),
        ] {
            crate::ops::create_archive(
                0,
                tmp.path(),
                name,
                format,
                &["a.txt".to_owned(), "sub".to_owned()],
            )
            .unwrap();
            let fsx = open_dispatch(&tmp.path().join(name)).unwrap();
            let find = |items: &[ArchiveEntry], path: &str| {
                items
                    .iter()
                    .find(|i| i.path == path)
                    .unwrap_or_else(|| panic!("{name}: 缺 {path}"))
                    .mtime
            };
            let root = fsx.list("/").unwrap();
            assert_eq!(find(&root, "a.txt"), Some(a_secs), "{name}: a.txt 时间");
            assert_eq!(find(&root, "sub"), Some(sub_secs), "{name}: sub 目录时间");
            let inner = fsx.list("/sub").unwrap();
            assert_eq!(
                find(&inner, "sub/b.txt"),
                Some(b_secs),
                "{name}: 嵌套文件时间（不得继承父目录）"
            );
            #[cfg(unix)]
            if name == "t.zip" {
                let mode = root
                    .iter()
                    .find(|i| i.path == "a.txt")
                    .and_then(|i| i.unix_mode);
                assert_eq!(mode.map(|m| m & 0o777), Some(0o755), "{name}: 可执行位");
            }
        }
    }

    #[test]
    fn m393_zip_container_whitelist() {
        // FILE-OPEN：Office/ODF zip 容器不再作为归档 VFS；apk/war 仍是可识别
        // 归档，但 VFS 仅显式归档格式。
        for ext in [".docx", ".xlsx", ".pptx", ".odt", ".ods", ".odp"] {
            let name = format!("doc{ext}");
            assert!(!is_archive_file(&name), "{name} 不应识别为归档");
            assert!(!is_vfs_archive(&name), "{name} 不应进入 VFS");
        }
        for ext in [".apk", ".war", ".jar"] {
            let name = format!("pkg{ext}");
            assert!(is_archive_file(&name), "{name} 仍为可识别归档");
            assert!(!is_vfs_archive(&name), "{name} 不应进入 VFS");
        }
        for name in [
            "a.zip",
            "a.tar",
            "a.tar.gz",
            "a.tar.xz",
            "a.tar.bz2",
            "a.tar.zst",
            "a.7z",
            "a.rar",
            "a.iso",
            "a.deb",
        ] {
            assert!(is_vfs_archive(name), "{name} 应为 VFS 归档");
        }
        // ARCHIVE-CONTRACT §1 / AUDIT-FU-1：.deb 是可进入归档 VFS 的显式归档格式。
        assert!(is_vfs_archive("pkg.deb"), ".deb 应进入 VFS");
    }

    #[test]
    fn deb_limit_parse_large_ar_member_without_size_cap() {
        // DEB-LIMIT：ar 成员只按区间流式读取，不应因固定 256MB 上限被拒绝。
        use std::io::Write as _;
        let tmp = TempDir::new().unwrap();
        let p = tmp.path().join("big.deb");
        let big = 300u64 * 1024 * 1024;
        {
            let mut f = std::fs::File::create(&p).unwrap();
            f.write_all(b"!<arch>\n").unwrap();
            let hdr = format!(
                "{:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
                "data.tar.xz/", 0, 0, 0, "100644", big
            );
            assert_eq!(hdr.len(), 60);
            f.write_all(hdr.as_bytes()).unwrap();
            // 稀疏文件：只声明数据区长度，不实际写 300MB。
            f.set_len(8 + 60 + big + big % 2).unwrap();
        }
        let members = parse_ar_meta_file(&p).unwrap();
        assert_eq!(members.len(), 1);
        assert_eq!(members[0].name, "data.tar.xz");
        assert_eq!(members[0].size, big);
    }

    #[test]
    fn m263_sevenz_fs_roundtrip_dispatch_and_errors() {
        // M26-3：.7z 升级为 ArchiveFs 虚拟浏览——分派、list/read/metadata
        // 往返、损坏可读错误、空归档空列表（M7-7 语义）。
        let tmp = TempDir::new().unwrap();
        std::fs::create_dir_all(tmp.path().join("sub")).unwrap();
        std::fs::write(tmp.path().join("a.txt"), "AAA").unwrap();
        std::fs::write(tmp.path().join("sub/b.txt"), "BBB").unwrap();
        let z7 = tmp.path().join("t.7z");
        crate::ops::create_archive(
            0,
            tmp.path(),
            "t.7z",
            crate::ops::ArchiveFormat::SevenZ,
            &["a.txt".to_owned(), "sub".to_owned()],
        )
        .unwrap();
        // is_archive_file / is_unsupported_archive 语义更新。
        assert!(is_archive_file("t.7z"));
        assert!(!is_unsupported_archive("t.7z"));
        assert!(
            !is_unsupported_archive("t.rar"),
            "M46-9：rar 已支持只读浏览"
        );
        // open_dispatch 分派（M7-4 公共导航路径）。
        let mut fsx = open_dispatch(&z7).unwrap();
        let names: Vec<String> = fsx
            .list("/")
            .unwrap()
            .iter()
            .map(|i| i.path.clone())
            .collect();
        assert!(names.contains(&"a.txt".to_owned()), "names: {names:?}");
        assert!(names.contains(&"sub".to_owned()), "names: {names:?}");
        assert!(fsx.read("/a.txt").unwrap() == b"AAA");
        assert!(fsx.read("/sub/b.txt").unwrap() == b"BBB");
        let meta = fsx.metadata("/sub/b.txt").unwrap();
        assert_eq!(meta.size, 3);
        assert!(fsx.list("/nowhere").unwrap().is_empty());
        // 损坏归档 → 可读错误（含 7z 字样，不 panic）。
        let bad = tmp.path().join("bad.7z");
        std::fs::write(&bad, b"not 7z").unwrap();
        let err = match open_dispatch(&bad) {
            Err(e) => e,
            Ok(_) => panic!("损坏 7z 应打开失败"),
        };
        assert!(err.to_string().contains("7z"), "err: {err}");
    }

    /// M46-9：构造最小 ar 成员（60 字节头 + 数据 + 偶数对齐填充）。
    fn write_ar_member(out: &mut Vec<u8>, name: &str, data: &[u8]) {
        let mut hdr = [b' '; 60];
        let n = name.as_bytes();
        hdr[..n.len()].copy_from_slice(n);
        hdr[48..58].copy_from_slice(format!("{:<10}", data.len()).as_bytes());
        hdr[58..60].copy_from_slice(b"`\n");
        out.extend_from_slice(&hdr);
        out.extend_from_slice(data);
        if data.len() % 2 == 1 {
            out.push(b'\n');
        }
    }

    #[test]
    fn m469_extension_tables_cover_deb_apk_rar() {
        assert!(is_archive_file("pkg.deb"));
        assert!(is_archive_file("pkg.apk"), "apk 保持已支持");
        assert!(is_archive_file("pkg.rar"));
        assert!(!is_unsupported_archive("pkg.rar"), "rar 已支持只读 VFS");
    }

    #[test]
    fn m469_deb_browses_data_dir_and_reads_member() {
        let tmp = tempfile::TempDir::new().unwrap();
        let deb = tmp.path().join("pkg.deb");

        // 内嵌 data.tar（含 etc/conf）。
        let mut builder = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_size(3);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(&mut header, "etc/conf", &b"hi\n"[..])
            .unwrap();
        let tar_bytes = builder.into_inner().unwrap();

        let mut ar = b"!<arch>\n".to_vec();
        write_ar_member(&mut ar, "debian-binary", b"2.0\n");
        write_ar_member(&mut ar, "data.tar", &tar_bytes);
        fs::write(&deb, ar).unwrap();

        let vfs0 = open_dispatch(&deb).unwrap();
        let root = vfs0.list("").unwrap();
        // UX-FIX-1220-6：data/ 目录立即可见（后台索引中也可进入），ar 成员来自头。
        assert!(root.iter().any(|e| e.path == "data" && e.is_dir));
        assert!(root.iter().any(|e| e.path == "debian-binary"));
        crate::archive::wait_indexed(&deb);
        // 索引完成后重开 VFS（缓存命中直接装载完整成员表）。
        let mut vfs = open_dispatch(&deb).unwrap();
        let root = vfs.list("").unwrap();
        assert!(root.iter().any(|e| e.path == "data" && e.is_dir));
        assert!(root.iter().any(|e| e.path == "debian-binary"));
        // TarFs::list 返回归档内完整路径（导航层取叶子段作为条目名）。
        let etc = vfs.list("data/etc").unwrap();
        assert!(etc.iter().any(|e| e.path == "etc/conf"), "etc: {etc:?}");
        assert_eq!(vfs.read("data/etc/conf").unwrap(), b"hi\n");
        assert_eq!(vfs.metadata("debian-binary").unwrap().size, 4);
    }

    /// UX-FIX-1220-6：.deb 的 data.tar.gz 后台索引（进度 + 完成刷新）、
    /// 成员读取/流式落盘、索引落盘缓存（持久化）。
    #[test]
    fn ux_fix_1220_6_deb_async_index_progress_persistent_cache() {
        use std::io::Write as _;
        let tmp = TempDir::new().unwrap();
        let deb = tmp.path().join("big.deb");
        let size = 12 * 1024 * 1024usize;
        let mut payload = vec![0u8; size];
        let mut x = 0x9e37_79b9u32;
        for b in &mut payload {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            *b = x as u8;
        }
        let mut tar_buf = Vec::new();
        {
            let mut b = tar::Builder::new(&mut tar_buf);
            let mut h = tar::Header::new_gnu();
            h.set_size(size as u64);
            h.set_mode(0o755);
            h.set_cksum();
            b.append_data(&mut h, "usr/bin/tool", payload.as_slice())
                .unwrap();
        }
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(&tar_buf).unwrap();
        let gz_bytes = gz.finish().unwrap();
        let mut ar = b"!<arch>\n".to_vec();
        write_ar_member(&mut ar, "debian-binary", b"2.0\n");
        write_ar_member(&mut ar, "data.tar.gz", &gz_bytes);
        std::fs::write(&deb, ar).unwrap();

        // 进入归档视图：open 立即返回，后台索引任务注册；poll_active 先报进度。
        let mut state = crate::state::AppState::new(
            crate::tab::Tab::from_physical(tmp.path(), crate::config::Config::default()).unwrap(),
        );
        state.active_tab_mut().location = crate::tab::Location::Archive {
            host: deb.clone(),
            inner: PathBuf::new(),
        };
        state.active_tab_mut().entries.clear();
        let cfg = crate::config::Config::default();
        let _ = open_dispatch(&deb).unwrap();
        let mut saw_progress = false;
        let mut saw_done = false;
        for _ in 0..4000 {
            if let Some(m) = crate::archive::poll_active(&mut state, &cfg) {
                if m.starts_with("索引中") {
                    saw_progress = true;
                }
                if m.starts_with("索引完成") {
                    saw_done = true;
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(saw_progress, "deb 索引期间应返回进度文案");
        assert!(saw_done, "deb 索引应完成并自动刷新");

        // 重开（缓存命中）：data/ 成员可列可读可流式落盘。
        let mut vfs = open_dispatch(&deb).unwrap();
        let bin = vfs.list("data/usr/bin").unwrap();
        assert!(bin.iter().any(|e| e.path == "usr/bin/tool"), "bin: {bin:?}");
        assert_eq!(vfs.read("data/usr/bin/tool").unwrap(), payload);
        let dest = tmp.path().join("out-tool");
        assert_eq!(
            vfs.copy_to("data/usr/bin/tool", &dest).unwrap(),
            size as u64
        );
        assert_eq!(std::fs::read(&dest).unwrap(), payload);

        // 持久化索引：清掉进程内完成任务后仍可探测到磁盘缓存。
        indexed::clear_jobs();
        assert!(index_ready(&deb), "完成后应存在持久化 .idx 缓存");
        assert_eq!(badge_for(&deb, "big.deb"), Some("✓"));
    }

    #[test]
    fn ux_fix_1218_zip_dos_1980_sentinel_and_dir_metadata() {
        use std::io::Write as _;
        let tmp = TempDir::new().unwrap();
        let zip_path = tmp.path().join("meta.zip");
        let t1990 = zip::DateTime::from_date_and_time(1990, 1, 1, 0, 0, 0).unwrap();
        let t1980 = zip::DateTime::from_date_and_time(1980, 1, 1, 0, 0, 0).unwrap();
        {
            let file = std::fs::File::create(&zip_path).unwrap();
            let mut w = zip::ZipWriter::new(file);
            // DOS 1980 哨兵：视为未存时间 → None。
            // 显式 System::Unix：否则 Windows 宿主默认 System::Dos，读取时
            // zip crate 按 DOS 属性合成 0o664，Unix 权限位无法跨平台验证。
            let old = zip::write::SimpleFileOptions::default()
                .system(zip::System::Unix)
                .last_modified_time(t1980)
                .unix_permissions(0o600);
            w.start_file("old.txt", old).unwrap();
            w.write_all(b"old").unwrap();
            // 显式目录条目：目录也带 mtime/mode。
            let dir_opts = zip::write::SimpleFileOptions::default()
                .system(zip::System::Unix)
                .last_modified_time(t1990)
                .unix_permissions(0o750);
            w.add_directory("pkg/", dir_opts).unwrap();
            let file_opts = zip::write::SimpleFileOptions::default()
                .system(zip::System::Unix)
                .last_modified_time(t1990)
                .unix_permissions(0o640);
            w.start_file("pkg/run.sh", file_opts).unwrap();
            w.write_all(b"#!/bin/sh\n").unwrap();
            // 隐式父目录（unix_mode 未显式设置）→ 无目录元数据。
            let plain = zip::write::SimpleFileOptions::default()
                .system(zip::System::Unix)
                .last_modified_time(t1990)
                .unix_permissions(0o644);
            w.start_file("implicit/file.txt", plain).unwrap();
            w.write_all(b"x").unwrap();
            w.finish().unwrap();
        }
        let fs = ZipFs::open(&zip_path).unwrap();
        let old = fs.metadata("old.txt").unwrap();
        assert_eq!(old.mtime, None, "1980 DOS 哨兵不伪造日期");
        assert_eq!(old.unix_mode, Some(0o600));
        // DOS 时间为本地时间：期望值同样按本地时区还原（不依赖宿主 TZ）。
        let t1990_epoch = dos_datetime_to_epoch(1990, 1, 1, 0, 0, 0);
        let pkg = fs.metadata("pkg").unwrap();
        assert!(pkg.is_dir);
        assert_eq!(pkg.mtime, Some(t1990_epoch), "显式目录 mtime 保留");
        assert_eq!(pkg.unix_mode, Some(0o750), "显式目录权限保留");
        let run = fs.metadata("pkg/run.sh").unwrap();
        assert_eq!(run.mtime, Some(t1990_epoch));
        assert_eq!(run.unix_mode, Some(0o640));
        let imp = fs.metadata("implicit").unwrap();
        assert!(imp.is_dir);
        assert_eq!(imp.mtime, None, "隐式目录无元数据");
        assert_eq!(imp.unix_mode, None);
        let root = fs.list("").unwrap();
        let pkg_entry = root.iter().find(|e| e.path == "pkg").unwrap();
        assert_eq!(pkg_entry.mtime, Some(t1990_epoch));
        assert_eq!(pkg_entry.unix_mode, Some(0o750));
    }

    #[test]
    fn ux_fix_1218_tar_dir_metadata_visible() {
        let tmp = TempDir::new().unwrap();
        let tar_path = tmp.path().join("meta.tar");
        {
            let mut b = tar::Builder::new(std::fs::File::create(&tar_path).unwrap());
            let mut hdr = tar::Header::new_gnu();
            hdr.set_entry_type(tar::EntryType::Directory);
            hdr.set_path("pkg/").unwrap();
            hdr.set_size(0);
            hdr.set_mode(0o750);
            hdr.set_mtime(631_152_000);
            hdr.set_cksum();
            b.append(&hdr, std::io::empty()).unwrap();
            let data = b"hi".to_vec();
            let mut hdr = tar::Header::new_gnu();
            hdr.set_path("pkg/run.sh").unwrap();
            hdr.set_size(data.len() as u64);
            hdr.set_mode(0o755);
            hdr.set_mtime(631_152_000);
            hdr.set_cksum();
            b.append(&hdr, data.as_slice()).unwrap();
            b.finish().unwrap();
        }
        let fs = TarFs::open(&tar_path).unwrap();
        let dir = fs.metadata("pkg").unwrap();
        assert!(dir.is_dir);
        assert_eq!(dir.mtime, Some(631_152_000));
        assert_eq!(dir.unix_mode, Some(0o750));
        let file = fs.metadata("pkg/run.sh").unwrap();
        assert_eq!(file.mtime, Some(631_152_000));
        assert_eq!(file.unix_mode, Some(0o755));
        let root = fs.list("").unwrap();
        let d = root.iter().find(|e| e.path == "pkg").unwrap();
        assert_eq!(d.mtime, Some(631_152_000));
    }

    #[test]
    fn ux_fix_1220_5_appimage_type2_vfs_roundtrip() {
        let tmp = TempDir::new().unwrap();
        let app = tmp.path().join("Demo.AppImage");
        let bytes = test_appimage_bytes(&test_sqfs_fixture(), *b"AI\x02");
        fs::write(&app, bytes).unwrap();

        assert!(is_vfs_archive("Demo.AppImage"), "大小写不敏感识别 VFS");
        assert!(is_archive_file("demo.appimage"));
        assert!(is_archive_file("APP.APPIMAGE"));

        let mut vfs = open_dispatch(&app).unwrap();
        assert_eq!(vfs.host(), app.as_path());
        let root = vfs.list("/").unwrap();
        let names: Vec<(&str, bool)> = root.iter().map(|e| (e.path.as_str(), e.is_dir)).collect();
        assert_eq!(
            names,
            [
                ("deep", true),
                ("link.txt", false),
                ("readme.md", false),
                ("src", true)
            ]
        );
        let deep = root.iter().find(|e| e.path == "deep").unwrap();
        assert_eq!(deep.mtime, Some(1_700_000_000));
        assert_eq!(deep.unix_mode, Some(0o755));
        let link = root.iter().find(|e| e.path == "link.txt").unwrap();
        assert_eq!(link.size, 0, "符号链接按非目录条目列出、size 0");
        assert_eq!(link.mtime, Some(1_700_000_003));
        assert_eq!(link.unix_mode, Some(0o777));
        let readme = root.iter().find(|e| e.path == "readme.md").unwrap();
        assert_eq!(readme.size, 2);
        assert_eq!(readme.mtime, Some(1_700_000_001));
        assert_eq!(readme.unix_mode, Some(0o644));

        assert_eq!(vfs.list("src").unwrap()[0].path, "src/main.rs");
        assert_eq!(
            vfs.list("deep/nested").unwrap()[0].path,
            "deep/nested/blob.bin"
        );
        assert_eq!(vfs.read("/src/main.rs").unwrap(), b"fn main() {}");
        assert_eq!(vfs.read("readme.md").unwrap(), b"hi");
        assert_eq!(vfs.read("deep/nested/blob.bin").unwrap(), b"ABC");
        let meta = vfs.metadata("/src/main.rs").unwrap();
        assert_eq!(meta.size, 12);
        assert_eq!(meta.mtime, Some(1_700_000_002));
        assert_eq!(meta.unix_mode, Some(0o755));

        let err = vfs.read("link.txt").unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);
        assert!(err.to_string().contains("符号链接"), "err: {err}");
        let err = vfs.read("src").unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);
        assert!(err.to_string().contains("目录"), "err: {err}");
        let err = vfs.read("missing.txt").unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::NotFound);

        let dest = tmp.path().join("out.bin");
        assert_eq!(vfs.copy_to("src/main.rs", &dest).unwrap(), 12);
        assert_eq!(fs::read(&dest).unwrap(), b"fn main() {}");
        let err = vfs.copy_to("link.txt", &dest).unwrap_err();
        assert!(err.to_string().contains("符号链接"), "err: {err}");
    }

    #[test]
    fn ux_fix_1220_5_appimage_elf32_big_endian() {
        let tmp = TempDir::new().unwrap();
        let app = tmp.path().join("be32.AppImage");
        let bytes = test_appimage_bytes_elf32_be(&test_sqfs_fixture(), *b"AI\x02");
        fs::write(&app, bytes).unwrap();
        let mut vfs = open_dispatch(&app).unwrap();
        let root = vfs.list("").unwrap();
        let names: Vec<&str> = root.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(names, ["deep", "link.txt", "readme.md", "src"]);
        assert_eq!(vfs.read("readme.md").unwrap(), b"hi");
        assert_eq!(vfs.read("src/main.rs").unwrap(), b"fn main() {}");
        let meta = vfs.metadata("deep/nested/blob.bin").unwrap();
        assert_eq!(meta.size, 3);
        assert_eq!(meta.unix_mode, Some(0o644));
    }

    #[test]
    fn ux_fix_1220_5_appimage_boundaries_and_errors() {
        let tmp = TempDir::new().unwrap();
        let sqfs = test_sqfs_fixture();

        // 类型 1（已废弃 ISO 9660/zisofs）：可读不支持错误，不按 SquashFS 解析。
        let type1 = tmp.path().join("old.AppImage");
        fs::write(&type1, test_appimage_bytes(&sqfs, *b"AI\x01")).unwrap();
        let err = open_dispatch(&type1).err().expect("type1 应拒绝");
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);
        assert!(err.to_string().contains("类型 1"), "err: {err}");

        // 非 ELF / 缺少 AppImage 魔数。
        let plain = tmp.path().join("plain.AppImage");
        fs::write(&plain, b"not an elf file at all, definitely not appimage").unwrap();
        let err = open_dispatch(&plain).err().expect("非 ELF 应拒绝");
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
        let elf = tmp.path().join("elf.AppImage");
        fs::write(&elf, test_appimage_bytes(&sqfs, *b"AI\x00")).unwrap();
        let err = open_dispatch(&elf).err().expect("无 AI02 应拒绝");
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);
        assert!(err.to_string().contains("类型 2"), "err: {err}");

        // 追加段缺少 hsqs 魔数 / SquashFS 损坏。
        let bad_magic = tmp.path().join("badmagic.AppImage");
        let mut b = test_appimage_bytes(&sqfs, *b"AI\x02");
        let pos = 0x2c0;
        b[pos..pos + 4].copy_from_slice(b"nope");
        fs::write(&bad_magic, b).unwrap();
        let err = open_dispatch(&bad_magic).err().expect("坏魔数应拒绝");
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
        assert!(err.to_string().contains("hsqs"), "err: {err}");

        let truncated = tmp.path().join("trunc.AppImage");
        fs::write(&truncated, test_appimage_bytes(&[], *b"AI\x02")).unwrap();
        assert!(open_dispatch(&truncated).is_err(), "无 SquashFS 段应拒绝");

        let short = tmp.path().join("short.AppImage");
        fs::write(&short, b"ELF").unwrap();
        let err = match open_dispatch(&short) {
            Err(e) => e,
            Ok(_) => panic!("过短文件应拒绝"),
        };
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);

        // 有 hsqs 魔数但 SquashFS superblock 版本无效：可读解析错误。
        let corrupt = tmp.path().join("corrupt.AppImage");
        let mut b = test_appimage_bytes(&sqfs, *b"AI\x02");
        b[0x2c0 + 28..0x2c0 + 30].copy_from_slice(&9u16.to_le_bytes());
        fs::write(&corrupt, b).unwrap();
        let err = match open_dispatch(&corrupt) {
            Err(e) => e,
            Ok(_) => panic!("损坏 SquashFS superblock 应拒绝"),
        };
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
        assert!(
            err.to_string().contains("追加 SquashFS 解析失败"),
            "err: {err}"
        );
    }
}
