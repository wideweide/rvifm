//! `Location` 与 `Tab`：浏览位置模型与每标签独立状态（SPEC §4.1 / §4.2）。
//!
//! 归档浏览行为在 M7 接入；`Location::Archive` 的数据形状现在固定，
//! 避免后期改动所有 tab 相关代码。

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::config::Config;

/// 浏览位置：物理目录或归档内虚拟路径（只读）。
/// M45-3e：派生 `Hash` 以作 per-location 光标记忆的键。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Location {
    Physical(PathBuf),
    /// `host` 为归档文件的物理路径，`inner` 为归档内路径；构造与导航在 M7 接入
    /// （形状由 SPEC §4.1 现在固定）。
    #[allow(dead_code)]
    Archive {
        host: PathBuf,
        inner: PathBuf,
    },
    /// M19-2：远端位置——`remote` 为会话名（remotes.toml / ssh config
    /// Host 别名），`path` 为远端绝对路径（`/` 分隔）。
    #[allow(dead_code)]
    Remote {
        remote: String,
        path: PathBuf,
    },
}

/// M45-1a：HOME 下物理路径缩写为 `~/…`（显示层专用，bash/fish 习惯）。
/// 纯函数：`home` 注入便于测试隔离（AGENTS §7：测试不得受宿主 HOME 影响）。
/// 仅整段路径组件匹配（`/home/u2/x` 不会被 `/home/u` 误缩写）。
pub fn abbreviate_home(path: &Path, home: Option<&Path>) -> String {
    let normalized = path.to_string_lossy().replace('\\', "/");
    if let Some(home) = home {
        let h = home.to_string_lossy().replace('\\', "/");
        let h = h.trim_end_matches('/');
        if !h.is_empty() {
            if normalized == h {
                return "~".to_owned();
            }
            if let Some(rest) = normalized.strip_prefix(&format!("{h}/")) {
                return format!("~/{rest}");
            }
        }
    }
    normalized
}

/// 当前 HOME（Unix `HOME` / Windows `USERPROFILE` 回退），供显示层缩写用。
fn home_for_display() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

impl Location {
    /// 状态栏/面包屑显示。归档位置显示为 `host:/inner/path`（SPEC §4.1）；
    /// 远端位置显示为 `remote:/path`（M19-2）。物理路径在 HOME 下缩写为
    /// `~/…`（M45-1a，仅显示层；base_dir/导航仍用真实绝对路径）。
    pub fn display_path(&self) -> String {
        match self {
            Location::Physical(p) => {
                let home = home_for_display();
                abbreviate_home(p, home.as_deref())
            }
            Location::Archive { host, inner } => format!(
                "{}:/{}",
                host.display(),
                inner.to_string_lossy().replace('\\', "/")
            ),
            Location::Remote { remote, path } => {
                format!("{}:{}", remote, path.to_string_lossy().replace('\\', "/"))
            }
        }
    }

    /// `:tabnew` 的落点目录：Physical 为该目录；Archive 为宿主目录
    /// （归档内新建标签复用宿主，M7 再细化）；Remote 为远端当前路径
    /// （新标签仍在该远端会话，M19-2）。
    pub fn base_dir(&self) -> &Path {
        match self {
            Location::Physical(p) => p,
            Location::Archive { host, .. } => host,
            Location::Remote { path, .. } => path,
        }
    }

    /// M20-1：远端会话名（非远端位置返回 None）。
    pub fn remote_name(&self) -> Option<String> {
        match self {
            Location::Remote { remote, .. } => Some(remote.clone()),
            _ => None,
        }
    }
}

/// DOCKER-UI-8：远端成员全路径（根目录特判 `/name`，避免 `Path::join` 产生相对路径）。
pub(crate) fn remote_child_path(base: &Path, name: &str) -> PathBuf {
    if base == Path::new("/") {
        PathBuf::from(format!("/{name}"))
    } else {
        base.join(name)
    }
}

/// DOCKER-UI-8：远端预览逻辑 key/标题（`{remote}:{/full}`，路径归一化为 `/`）。
pub(crate) fn remote_preview_key(remote: &str, full: &Path) -> String {
    format!("{remote}:{}", full.to_string_lossy().replace('\\', "/"))
}

/// DOCKER-UI-8：归档成员预览逻辑 key/标题（`{host}:{inner/member}`）。
pub(crate) fn archive_member_key(host: &Path, inner: &Path, name: &str) -> String {
    let full = if inner.as_os_str().is_empty() {
        name.to_owned()
    } else {
        format!("{}/{}", inner.to_string_lossy().replace('\\', "/"), name)
    };
    format!("{}:{}", host.display(), full)
}

/// FILTER-ZDZF：目录列表类型过滤（互斥 toggle，每 pane 独立）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TypeFilter {
    #[default]
    All,
    DirsOnly,
    FilesOnly,
}

impl TypeFilter {
    /// 显示标签（全部时无标签）。
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "",
            Self::DirsOnly => "仅目录",
            Self::FilesOnly => "仅文件",
        }
    }
}

/// 单个目录项。M1-4 起携带大小与权限摘要。
#[derive(Debug, Clone)]
pub struct FileItem {
    /// 类型图标（M9-1 devicons）。
    pub icon: crate::icons::IconInfo,
    pub name: String,
    pub is_dir: bool,
    /// 是否符号链接（M21-F1 类型着色；unix/Windows 通用 `file_type().is_symlink()`）。
    pub is_link: bool,
    /// 是否可执行（M21-F1 类型着色；unix 按执行位，其余按扩展名近似）。
    pub is_exec: bool,
    /// 文件字节数（目录同样记录底层值，状态栏对目录省略显示）。
    pub size: u64,
    /// 平台相关权限摘要：unix 为 3 位八进制（如 `644`），Windows 为 `ro`/`rw`。
    pub perm: String,
    /// 修改时间（Unix 秒；归档/结果条目可能为 0）。
    pub mtime: u64,
}

/// DOCKER-UI-8：远端目录预览只读快照（逻辑 key + 已转换条目 + 截断标记）。
#[derive(Debug, Clone)]
pub struct RemoteDirPreview {
    /// 逻辑远端路径 key，如 `docker:name:/app`。
    pub key: String,
    /// 目录条目（已含图标与类型信息）。
    pub entries: Vec<FileItem>,
    /// 后端 `list_truncated()` 是否因上限截断。
    pub truncated: bool,
}

/// 文件类型分类（M21-F1；yazi filetype 语义 + vifm 配色参考）。
/// 分类顺序即优先级：目录 > 符号链接 > 可执行 > 归档 > 图片 > 视频 > 代码。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileTypeClass {
    Directory,
    Executable,
    Symlink,
    Archive,
    Image,
    Video,
    Code,
    Other,
}

impl FileTypeClass {
    /// UX-FIX-1219：按路径字符串推断类型（frecency / 搜索结果 / picker 与目录
    /// 列表同源着色；无文件系统 stat，按扩展名/归档/exec 名近似）。
    pub fn for_path(path: &str, is_dir: bool) -> Self {
        if is_dir {
            return FileTypeClass::Directory;
        }
        let name = path
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or(path);
        if is_exec_name(name) {
            FileTypeClass::Executable
        } else if crate::archive::is_archive_file(name)
            || crate::archive::is_unsupported_archive(name)
        {
            FileTypeClass::Archive
        } else if ext_in(name, IMAGE_EXTS) {
            FileTypeClass::Image
        } else if ext_in(name, VIDEO_EXTS) {
            FileTypeClass::Video
        } else if ext_in(name, CODE_EXTS) {
            FileTypeClass::Code
        } else {
            FileTypeClass::Other
        }
    }

    /// 状态栏/详情的类型标签（M21-F1）。
    pub fn label(self) -> &'static str {
        match self {
            FileTypeClass::Directory => "目录",
            FileTypeClass::Executable => "可执行",
            FileTypeClass::Symlink => "链接",
            FileTypeClass::Archive => "归档",
            FileTypeClass::Image => "图片",
            FileTypeClass::Video => "视频",
            FileTypeClass::Code => "代码",
            FileTypeClass::Other => "文件",
        }
    }
}

// 扩展名表（M21-F1）：与 yazi filetype 对齐的常用集合，取小写后匹配。
const IMAGE_EXTS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "bmp", "ico", "tif", "tiff", "svg", "avif", "heic",
];
const VIDEO_EXTS: &[&str] = &[
    "mp4", "mkv", "avi", "mov", "webm", "flv", "wmv", "m4v", "mpg", "mpeg", "ts", "3gp",
];
const CODE_EXTS: &[&str] = &[
    "rs", "py", "js", "mjs", "cjs", "ts", "jsx", "tsx", "c", "h", "cpp", "hpp", "cc", "go", "java",
    "rb", "php", "sh", "bash", "zsh", "fish", "lua", "pl", "swift", "kt", "scala", "cs", "vb", "r",
    "m", "sql", "html", "css", "scss", "less", "vue", "svelte", "astro", "dart", "ex", "exs", "hs",
    "ml", "clj", "nim", "zig", "v", "gradle", "cmake", "make", "ps1", "bat", "cmd",
];
/// Windows 可执行扩展名（无执行位可用，按扩展名近似；含脚本类）。
const EXEC_EXTS: &[&str] = &["exe", "bat", "cmd", "com", "scr", "msi", "ps1"];

/// 取小写扩展名（无扩展名返回空串）。
fn ext_lower(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, e)| e.to_lowercase())
        .unwrap_or_default()
}

fn ext_in(name: &str, exts: &[&str]) -> bool {
    let e = ext_lower(name);
    !e.is_empty() && exts.contains(&e.as_str())
}

/// unix：按执行位（任一 x）判定；非 unix：按扩展名近似（M21-F1）。
#[cfg(unix)]
fn is_executable(meta: &std::fs::Metadata, name: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111 != 0 || ext_in(name, EXEC_EXTS)
}

/// 非 unix（Windows）：无执行位可用，按扩展名近似。
#[cfg(not(unix))]
fn is_executable(meta: &std::fs::Metadata, name: &str) -> bool {
    let _ = meta;
    ext_in(name, EXEC_EXTS)
}

/// 按扩展名近似可执行判定——无执行位信息的来源使用
/// （远端 SFTP 元数据、归档内条目；M21-F1）。
pub fn is_exec_name(name: &str) -> bool {
    ext_in(name, EXEC_EXTS)
}

/// FIX-1221：把已取得的 metadata 写入条目属性（size/perm/mtime/is_exec 同源）。
/// lazy 可见区补齐与全量元数据补齐共用，避免漏写 `is_exec` 导致类型色/图标退化。
pub(crate) fn apply_meta_to_item(item: &mut FileItem, meta: &std::fs::Metadata) {
    item.size = meta.len();
    item.perm = perm_string(meta);
    item.mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    item.is_exec = !item.is_dir && is_executable(meta, &item.name);
}

impl FileItem {
    /// SORT-PREFETCH：worker 后台重建条目——stat 语义与 `load_entries` 一致
    /// （`std::fs::metadata` 跟随符号链接取目标元数据、断链回退 lstat；
    /// 图标按路径重算）。stat 失败（条目已消失）返回 None，调用方保留原条目。
    pub fn from_path(root: &std::path::Path, name: &str) -> Option<Self> {
        let path = root.join(name);
        let meta = std::fs::metadata(&path)
            .or_else(|_| std::fs::symlink_metadata(&path))
            .ok()?;
        let is_link = std::fs::symlink_metadata(&path)
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false);
        let is_dir = meta.is_dir();
        let size = meta.len();
        let perm = perm_string(&meta);
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let is_exec = !is_dir && is_executable(&meta, name);
        let icon = crate::icons::icon_for_entry(&path, is_exec, crate::icons::active_theme());
        Some(Self {
            icon,
            name: name.to_owned(),
            is_dir,
            is_link,
            is_exec,
            size,
            perm,
            mtime,
        })
    }

    /// 文件类型分类（M21-F1）。归档判定复用 M7 的扩展名探测
    /// （支持 + 不支持虚拟浏览的并集都算归档着色）。
    pub fn filetype_class(&self) -> FileTypeClass {
        if self.is_dir {
            FileTypeClass::Directory
        } else if self.is_link {
            FileTypeClass::Symlink
        } else if self.is_exec {
            FileTypeClass::Executable
        } else if crate::archive::is_archive_file(&self.name)
            || crate::archive::is_unsupported_archive(&self.name)
        {
            FileTypeClass::Archive
        } else if ext_in(&self.name, IMAGE_EXTS) {
            FileTypeClass::Image
        } else if ext_in(&self.name, VIDEO_EXTS) {
            FileTypeClass::Video
        } else if ext_in(&self.name, CODE_EXTS) {
            FileTypeClass::Code
        } else {
            FileTypeClass::Other
        }
    }
}

/// Unix 秒 → `yyyy-mm-dd HH:mm:ss`（本地时区，jiff；M21-F1 底部详情）。
/// 0（归档/结果条目无时间）或超范围显示 `-`。
pub fn format_mtime(secs: u64) -> String {
    if secs == 0 {
        return "-".to_owned();
    }
    let Ok(ts) = jiff::Timestamp::from_second(secs as i64) else {
        return "-".to_owned();
    };
    let z = ts.to_zoned(jiff::tz::TimeZone::system());
    let d = z.date();
    let t = z.time();
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        d.year(),
        d.month(),
        d.day(),
        t.hour(),
        t.minute(),
        t.second()
    )
}

/// M24-1：分钟精度时间格式——`yyyy-mm-dd HH:mm`（16 列，列表属性列用）。
pub fn format_mtime_min(secs: u64) -> String {
    let full = format_mtime(secs);
    if full.len() >= 16 {
        full[..16].to_owned()
    } else {
        full
    }
}

/// M124：窄栏降级日期格式 `MM-DD HH:mm`（11 列）。
pub fn format_mtime_short(secs: u64) -> String {
    if secs == 0 {
        return "-".to_owned();
    }
    let Ok(ts) = jiff::Timestamp::from_second(secs as i64) else {
        return "-".to_owned();
    };
    let z = ts.to_zoned(jiff::tz::TimeZone::system());
    format!(
        "{:02}-{:02} {:02}:{:02}",
        z.date().month() as u32,
        z.date().day(),
        z.time().hour(),
        z.time().minute()
    )
}

/// M24-2：自然排序比较器——分段解析数字/非数字，数字段按 u64 值比较、
/// 非数字段按字典序；大小写不敏感（`Config.ignore_case_sort` 在接线处
/// 分流到 [`natural_cmp_case`]）。"1.txt" < "2.txt" < "10.txt"。
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    natural_cmp_case(&a.to_lowercase(), &b.to_lowercase())
}

/// M24-2：大小写敏感的自然排序变体（`ignore_case_sort = false` 时使用）。
/// M40-3：重写为**分块比较**——字符串切分为数字段/文本段交替序列，逐段
/// 比较（数字段按 u64 值、文本段按字典序、数字段 < 文本段）。原逐字符
/// 实现在"一侧有数字段另一侧无"时丢弃数字信息，导致 Equal 非传递
/// （"1a" == "a" 但 "1a" < "2" < "a"）——std sort 检测到非全序比较器会
/// panic（M40-3 proptest 抓到的真实缺陷，见 NOTES）。
pub fn natural_cmp_case(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;

    /// 切分为 (是否数字段, 段内容) 交替序列。
    fn chunks(s: &str) -> Vec<(bool, String)> {
        let mut out: Vec<(bool, String)> = Vec::new();
        for c in s.chars() {
            let num = c.is_ascii_digit();
            match out.last_mut() {
                Some((n, buf)) if *n == num => buf.push(c),
                _ => out.push((num, c.to_string())),
            }
        }
        out
    }

    let ca = chunks(a);
    let cb = chunks(b);
    let len = ca.len().max(cb.len());
    for i in 0..len {
        match (ca.get(i), cb.get(i)) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some((na, sa)), Some((nb, sb))) => {
                if *na && *nb {
                    // 数字段按 u64 值（前导零等值继续下一段；超长段同回退
                    // u64::MAX 继续下一段，保证全序）。
                    let av: u64 = sa.parse().unwrap_or(u64::MAX);
                    let bv: u64 = sb.parse().unwrap_or(u64::MAX);
                    if av != bv {
                        return av.cmp(&bv);
                    }
                } else if !*na && !*nb {
                    let o = sa.cmp(sb);
                    if o != Ordering::Equal {
                        return o;
                    }
                } else {
                    // 数字段 < 文本段（与既有"数字在前"行为一致）。
                    return if *na {
                        Ordering::Less
                    } else {
                        Ordering::Greater
                    };
                }
            }
        }
    }
    Ordering::Equal
}

/// 搜索状态。`query` 由 `/` 设置、`n/N` 消费（M1-7）。
#[derive(Debug, Clone)]
pub struct SearchState {
    pub query: String,
}

/// 单个 pane 的最小导航状态（M14-1）：右 pane 使用。
#[derive(Debug, Clone)]
pub struct Pane {
    pub location: Location,
    pub entries: Vec<FileItem>,
    pub cursor: usize,
    pub scroll: usize,
    /// 焦点在右栏时是否选中渲染层 `..` 行。
    pub on_parent_row: bool,
    /// M45-3e：per-location 光标记忆（离开记下、重返还原）。仅内存。
    pub cursor_memory: std::collections::HashMap<Location, usize>,
    /// FIX-CURSOR-H 扩展：per-location 视口滚动记忆（与 cursor_memory 同键；
    /// h/l 导航返回上一视图时恢复，vifm 目录历史语义）。
    pub scroll_memory: std::collections::HashMap<Location, usize>,
    /// M47-2：右 pane 独立的 glob 过滤模式（`=` 设置；None = 不过滤）。
    pub filter: Option<String>,
    /// FILTER-ZDZF：右 pane 独立类型过滤（先类型、后 glob）。
    pub type_filter: TypeFilter,
    /// M47-8：右 pane 独立的 `v` 可视选择锚点与 `t` 标记集合。
    pub visual: Option<usize>,
    pub tags: HashSet<String>,
    /// M47-4：右 pane 独立的 `:sort` 规格（刷新后重应用）。
    pub sort: Option<Vec<SortSpec>>,
    /// LIST-CURSOR-1：刷新/异步加载后聚焦的目标条目名（删除/粘贴光标定位）。
    pub pending_focus_name: Option<String>,
    /// FIX-1222：右 pane 独立视图历史（完整轨迹 + back/forward 游标），与左
    /// pane / 其它 tab 互不污染。
    pub history: Vec<Location>,
    pub hist_pos: usize,
}

impl Pane {
    /// M45-3e / FIX-CURSOR-H：离开前记忆光标与视口滚动（视图快照）。
    pub fn remember_cursor(&mut self) {
        self.cursor_memory
            .insert(self.location.clone(), self.cursor);
        self.scroll_memory
            .insert(self.location.clone(), self.scroll);
    }

    /// M45-3e：进入位置后还原记忆的光标（按当前条目数钳制）。
    pub fn restore_cursor(&mut self) {
        if let Some(&saved) = self.cursor_memory.get(&self.location) {
            self.cursor = saved.min(self.entries.len().saturating_sub(1));
        }
    }

    /// FIX-CURSOR-H：`h`/`l` 返回上一视图时恢复视口滚动偏移（vifm 目录历史
    /// 语义）。原样恢复——渲染层按可见高度与条目数自行钳制。
    pub fn restore_scroll(&mut self) {
        if let Some(&saved) = self.scroll_memory.get(&self.location) {
            self.scroll = saved;
        }
    }

    /// FIX-1222：右 pane 导航到新视图——与 `Tab::navigate_to` 同源：先加载成功
    /// 再变更、截断 forward、追加历史、重应用过滤/排序并恢复记忆光标/滚动。
    pub fn navigate_to(&mut self, new: Location, config: Config) -> std::io::Result<()> {
        let entries = Tab::load_for(&new, config.clone())?;
        self.remember_cursor();
        self.history.truncate(self.hist_pos + 1);
        self.history.push(new.clone());
        self.hist_pos = self.history.len() - 1;
        self.location = new;
        self.entries = entries;
        apply_type_filter_to(&mut self.entries, self.type_filter);
        if let Some(pat) = &self.filter {
            self.entries.retain(|item| filter_matches(pat, &item.name));
        }
        if let Some(specs) = self.sort.clone() {
            if sort_needs_attr_fill(&specs, config.ui.lazy_attrs) {
                self.fill_all_attrs(&config);
            }
            sort_entries_specs(&mut self.entries, &specs, &config);
        }
        self.cursor = 0;
        self.scroll = 0;
        self.restore_cursor();
        self.restore_scroll();
        self.on_parent_row = false;
        Ok(())
    }

    /// FIX-1222：右 pane 历史后退/前进（同 Tab::hist_jump）。
    pub fn hist_jump(&mut self, forward: bool, config: Config) -> std::io::Result<bool> {
        let new_pos = if forward {
            self.hist_pos + 1
        } else {
            self.hist_pos.saturating_sub(1)
        };
        if new_pos >= self.history.len() || (!forward && self.hist_pos == 0) {
            return Ok(false);
        }
        let loc = self.history[new_pos].clone();
        let entries = Tab::load_for(&loc, config.clone())?;
        self.remember_cursor();
        self.hist_pos = new_pos;
        self.location = loc;
        self.entries = entries;
        apply_type_filter_to(&mut self.entries, self.type_filter);
        if let Some(pat) = &self.filter {
            self.entries.retain(|item| filter_matches(pat, &item.name));
        }
        if let Some(specs) = self.sort.clone() {
            if sort_needs_attr_fill(&specs, config.ui.lazy_attrs) {
                self.fill_all_attrs(&config);
            }
            sort_entries_specs(&mut self.entries, &specs, &config);
        }
        self.cursor = 0;
        self.scroll = 0;
        self.restore_cursor();
        self.restore_scroll();
        self.on_parent_row = false;
        Ok(true)
    }

    /// FIX-1222：右 pane 历史移除（`dd` 菜单；当前视图不可移除）。
    pub fn history_remove(&mut self, idx: usize) -> bool {
        if idx >= self.history.len() || idx == self.hist_pos {
            return false;
        }
        self.history.remove(idx);
        if idx < self.hist_pos {
            self.hist_pos -= 1;
        }
        true
    }

    /// FIX-CURSOR-H：补齐右 pane 全部条目的 size/perm/mtime/is_exec（与
    /// `Tab::fill_all_attrs` 同源）。lazy_attrs 下刷新后按 size/mtime 排序前
    /// 必须先补齐，否则全部条目值为 0、排序退化为名称序。
    pub fn fill_all_attrs(&mut self, config: &Config) -> usize {
        if !config.ui.lazy_attrs {
            return 0;
        }
        let crate::tab::Location::Physical(root) = &self.location else {
            return 0;
        };
        fill_attrs_from_root(root, &mut self.entries)
    }

    /// 从物理目录构建 pane（加载排序条目，M5-2 options 生效）。
    pub fn from_physical(dir: &Path, config: Config) -> std::io::Result<Self> {
        Ok(Self {
            location: Location::Physical(dir.to_path_buf()),
            entries: load_entries(dir, &config)?,
            cursor: 0,
            scroll: 0,
            on_parent_row: false,
            cursor_memory: std::collections::HashMap::new(),
            scroll_memory: std::collections::HashMap::new(),
            filter: None,
            type_filter: TypeFilter::All,
            visual: None,
            tags: HashSet::new(),
            sort: None,
            pending_focus_name: None,
            history: vec![Location::Physical(dir.to_path_buf())],
            hist_pos: 0,
        })
    }

    /// 光标移动（M14-1）：±1 环绕，其余钳制（与左 pane 语义一致）。
    pub fn move_cursor(&mut self, delta: isize) {
        if self.entries.is_empty() {
            return;
        }
        if self.on_parent_row {
            if delta < 0 {
                return;
            }
            self.on_parent_row = false;
        }
        let len = self.entries.len();
        match delta {
            1 => self.cursor = (self.cursor + 1) % len,
            -1 => self.cursor = (self.cursor + len - 1) % len,
            _ => {
                let max = len as isize - 1;
                let next = self.cursor as isize + delta;
                self.cursor = next.clamp(0, max) as usize;
            }
        }
    }

    pub fn cursor_top(&mut self) {
        self.cursor = 0;
        self.on_parent_row = self.has_parent_row();
    }

    pub fn cursor_bottom(&mut self) {
        if !self.entries.is_empty() {
            self.cursor = self.entries.len() - 1;
        }
        self.on_parent_row = false;
    }

    /// 进入光标条目（M14-1 物理目录；M45-6c 裁决：右 pane 归档文件/归档内
    /// 虚拟目录也可进入，文件仍 no-op）。M45-3e：离开前记忆、进入后还原。
    pub fn enter_selected(&mut self, config: Config) -> std::io::Result<()> {
        let Some(item) = self.entries.get(self.cursor) else {
            return Ok(());
        };
        let name = item.name.clone();
        let is_dir = item.is_dir;
        let target = match self.location.clone() {
            Location::Physical(base) => {
                let full = base.join(&name);
                if is_dir {
                    Some(Location::Physical(full))
                } else if crate::archive::is_vfs_archive(&name) {
                    Some(Location::Archive {
                        host: full,
                        inner: std::path::PathBuf::new(),
                    })
                } else {
                    None // 普通文件 no-op（M41-3 裁决）
                }
            }
            Location::Archive { host, inner } => {
                if is_dir {
                    let inner_str = inner.to_string_lossy().replace('\\', "/");
                    let joined = if inner_str.is_empty() {
                        name.clone()
                    } else {
                        format!("{inner_str}/{name}")
                    };
                    Some(Location::Archive {
                        host,
                        inner: std::path::PathBuf::from(crate::archive::normalize_inner(&joined)),
                    })
                } else {
                    None // 归档内文件 no-op
                }
            }
            Location::Remote { .. } => None,
        };
        if let Some(target) = target {
            // M46-4：先判断目标位置是否有记忆，再进入/还原；有记忆时保留
            // 还原的光标，不再无条件高亮 `..` 行。
            let had_memory = self.cursor_memory.contains_key(&target);
            self.navigate_to(target, config)?;
            self.on_parent_row = if had_memory {
                false
            } else {
                self.has_parent_row()
            };
        }
        Ok(())
    }

    /// 返回父目录（M14-1，h；M21-F4 返回后光标定位在来源目录条目上）。
    /// M45-3e：离开前记忆子目录光标（重返时还原）；父目录光标仍按 M21-F4
    /// 定位在来源条目。M45-6c：归档虚拟目录/h 继续上溯（根回物理宿主目录）。
    pub fn return_parent(&mut self, config: Config) -> std::io::Result<()> {
        let (target, leaf) = match self.location.clone() {
            Location::Physical(base) => {
                let Some(parent) = base.parent().filter(|p| !p.as_os_str().is_empty()) else {
                    return Ok(());
                };
                (
                    Location::Physical(parent.to_path_buf()),
                    base.file_name().map(|n| n.to_string_lossy().into_owned()),
                )
            }
            Location::Archive { host, inner } => {
                let inner_str = inner.to_string_lossy().replace('\\', "/");
                if inner_str.is_empty() {
                    // 归档根 → 宿主归档文件所在物理目录。
                    let host_dir = host.parent().unwrap_or(host.as_path()).to_path_buf();
                    (
                        Location::Physical(host_dir),
                        host.file_name().map(|n| n.to_string_lossy().into_owned()),
                    )
                } else {
                    let (parent, leaf) = match inner_str.rsplit_once('/') {
                        Some((p, l)) => (p.to_owned(), l.to_owned()),
                        None => (String::new(), inner_str.clone()),
                    };
                    (
                        Location::Archive {
                            host,
                            inner: std::path::PathBuf::from(crate::archive::normalize_inner(
                                &parent,
                            )),
                        },
                        Some(leaf),
                    )
                }
            }
            Location::Remote { .. } => return Ok(()),
        };
        self.navigate_to(target, config)?;
        if let Some(name) = leaf
            && let Some(idx) = locate_entry(&self.entries, &name)
        {
            self.cursor = idx;
        }
        self.on_parent_row = false;
        Ok(())
    }

    /// FIX-IDX-SPINNER（右栏对齐）：原地重载当前位置条目（归档索引实时/完成
    /// 刷新），与 `Tab::reload_current` 同源；归档位置也生效。排序重应用与
    /// 光标钳制同左栏。
    pub fn reload_current(&mut self, config: Config) -> std::io::Result<()> {
        let entries = Tab::load_for(&self.location, config.clone())?;
        self.entries = entries;
        if let Some(specs) = self.sort.clone() {
            if sort_needs_attr_fill(&specs, config.ui.lazy_attrs) {
                self.fill_all_attrs(&config);
            }
            sort_entries_specs(&mut self.entries, &specs, &config);
        }
        if self.cursor >= self.entries.len() {
            self.cursor = self.entries.len().saturating_sub(1);
        }
        Ok(())
    }

    /// 重读当前位置条目并钳制光标。M45-6c：右 pane 进入归档虚拟目录后
    /// 也需按 Location 装载成员（原仅 Physical）。远端仍由会话驱动、no-op。
    pub fn refresh(&mut self, config: Config) -> std::io::Result<()> {
        match self.location {
            Location::Remote { .. } => {}
            Location::Physical(_) | Location::Archive { .. } => {
                // FIX-1221：先记下旧光标条目名——替换 entries 后再 import
                // 旧光标会按新列表同一下标取到别的文件；普通 fs 刷新须跟随
                // 原条目名（M21-F5 / LC2-2）。
                let keep_name = self.entries.get(self.cursor).map(|i| i.name.clone());
                self.entries = Tab::load_for(&self.location, config.clone())?;
                // FILTER-ZDZF：先类型、后 glob（右 pane 独立状态）。
                apply_type_filter_to(&mut self.entries, self.type_filter);
                // M47-2：右 pane 独立过滤在自身刷新时应用（与 Tab::refresh 同源）。
                if let Some(pat) = &self.filter {
                    self.entries.retain(|item| filter_matches(pat, &item.name));
                }
                // M47-4：右 pane 的 :sort 在刷新后重应用（与左 pane 对称）。
                // FIX-CURSOR-H：lazy 下重载条目元数据未补齐，size/mtime 排序前先补齐。
                if let Some(specs) = self.sort.clone() {
                    if sort_needs_attr_fill(&specs, config.ui.lazy_attrs) {
                        self.fill_all_attrs(&config);
                    }
                    sort_entries_specs(&mut self.entries, &specs, &config);
                }
                if let Some(name) = self.pending_focus_name.clone() {
                    if let Some(idx) = post_paste_cursor(
                        std::slice::from_ref(&name),
                        self.entries.iter().map(|e| e.name.as_str()),
                    ) {
                        self.pending_focus_name = None;
                        self.cursor = idx;
                        // LIST-CURSOR-4：定位到 entries 内后必须清 on_parent_row——
                        // entries 不含 `../`，渲染时会看 on_parent_row 决定高亮目标。
                        self.on_parent_row = false;
                    } else {
                        // 目标尚未出现（旧列表/时序）：保留 pending 等后台加载再定位。
                        self.cursor = self.cursor.min(self.entries.len().saturating_sub(1));
                    }
                } else if let Some(name) = keep_name
                    && let Some(idx) = self.entries.iter().position(|i| i.name == name)
                {
                    self.cursor = idx;
                } else {
                    self.cursor = self.cursor.min(self.entries.len().saturating_sub(1));
                }
            }
        }
        if !self.has_parent_row() {
            self.on_parent_row = false;
        }
        Ok(())
    }

    /// SORT-PERSIST：会话恢复时把持久化的排序应用到右 pane（与 `refresh`
    /// 的重应用同源），光标按原文件名重新定位。
    pub fn apply_sort_multi(&mut self, specs: Vec<SortSpec>, config: &Config) {
        if specs.is_empty() {
            return;
        }
        // SORT-RESTORE：lazy_attrs 下会话恢复时条目尚无 size/mtime，直接排序
        // 会平局退化为名称序（状态栏却显示 size↓）。与 Tab::apply_sort_multi
        // 同源，先补齐元数据再排序。
        if sort_needs_attr_fill(&specs, config.ui.lazy_attrs) {
            let _ = self.fill_all_attrs(config);
        }
        let keep = self.entries.get(self.cursor).map(|e| e.name.clone());
        self.sort = Some(specs.clone());
        sort_entries_specs(&mut self.entries, &specs, config);
        if let Some(name) = keep
            && let Some(idx) = self.entries.iter().position(|e| e.name == name)
        {
            self.cursor = idx;
        }
    }

    pub fn has_parent_row(&self) -> bool {
        match &self.location {
            Location::Physical(p) => p
                .parent()
                .is_some_and(|parent| !parent.as_os_str().is_empty()),
            Location::Archive { .. } | Location::Remote { .. } => true,
        }
    }

    pub fn move_cursor_wrap(&mut self, delta: isize) {
        if self.entries.is_empty() {
            if delta < 0 && self.has_parent_row() {
                self.on_parent_row = true;
            } else if delta > 0 {
                self.on_parent_row = false;
            }
            return;
        }
        if delta == -1 {
            if self.on_parent_row {
                return;
            }
            if self.cursor == 0 && self.has_parent_row() {
                self.on_parent_row = true;
                return;
            }
        }
        if delta == 1 && self.on_parent_row {
            self.on_parent_row = false;
            return;
        }
        let len = self.entries.len();
        match delta {
            1 => self.cursor = (self.cursor + 1) % len,
            -1 => self.cursor = (self.cursor + len - 1) % len,
            _ => self.move_cursor(delta),
        }
    }
}

/// 焦点 pane（M14-1）：左 = 活动工作区（完整能力）；右 = 导航 pane。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    #[default]
    Left,
    Right,
}

/// 每标签独立状态：位置、条目、光标、滚动、搜索、历史（SPEC §4.2）。
/// `visual` 为可视选择锚点（M3-1）；`tags` 为文件标记（M3-2）；`scroll` 为
/// 显式偏移预留（视口滚动当前由 `ListState` 从 cursor 派生，显式存储待 M10）。
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct Tab {
    pub location: Location,
    pub entries: Vec<FileItem>,
    pub cursor: usize,
    pub scroll: usize,
    pub search: Option<SearchState>,
    pub history: Vec<Location>,
    /// 可视选择锚点（`v` 进入时的 cursor；None = 非可视模式，M3-1）。
    pub visual: Option<usize>,
    /// glob 过滤模式（M4-2，`=` 设置；None = 不过滤）。
    pub filter: Option<String>,
    /// FILTER-ZDZF：左 pane 独立类型过滤（与 `filter` 叠加：先类型后 glob）。
    pub type_filter: TypeFilter,
    /// `t` 标记的文件名集合（tag：文件级标记，供 M3 批量操作。
    /// **tag ≠ mark**——mark 是路径跳转标记，本项目不实现，见 SPEC OUT_OF_SCOPE）。
    pub tags: HashSet<String>,
    /// 首字母快速搜索状态（M13-1）：上次 (字符, 正向?)；分号同向重复、
    /// 逗号反向重复。
    pub char_search: Option<(char, bool)>,
    /// 树视图模式（M13-7）：Some(depth) = 当前列表为当前目录的静态树
    /// （只读浏览，`:tree` 再执行恢复平铺）。
    pub tree: Option<u32>,
    /// view 模式（M13-9/M14-1）：右 pane 显示活动 pane 光标文件的完整
    /// 内容预览（false = 右 pane 显示目录列表）。
    pub view_mode: bool,
    /// M42：预览窗格焦点——`w`/`:view` 开启后仍为 false（焦点留在原
    /// pane，j/k 移动光标、对侧预览跟随）；`Tab` 显式进入预览窗格后为
    /// true，此时按键路由给查看器（滚动/搜索），`Tab` 返回原 pane。
    pub preview_focus: bool,
    /// M53-8：待稳定的预览目标（防抖；快速 j/k 不重建中间预览）。
    pub viewer_pending: Option<(PathBuf, std::time::Instant)>,
    pub archive_preview_pending: Option<(String, std::time::Instant)>,
    /// DOCKER-UI-9：远端文件/目录后台预览在途 key（防重复派发；结果到达清）。
    pub archive_preview_inflight: Option<String>,
    /// DOCKER-UI-2：进入容器前保存的容器列表（容器/光标/原目录），
    /// `h` 从容器根返回时恢复。
    pub(crate) docker_return: Option<crate::app::docker_ui::DockerReturnState>,
    /// DOCKER-UI-7：容器列表覆盖层后台驻留（锚定栏 + 列表状态）；焦点回到
    /// 锚定栏时恢复 `DockerSelect`。
    pub(crate) docker_dormant: Option<crate::app::docker_ui::DockerDormant>,
    /// M53-3：归档成员预览的临时只读副本（key = host:member）。
    pub archive_preview_key: Option<String>,
    pub archive_preview_tmp: Option<PathBuf>,
    /// DOCKER-PREVIEW-FIX-4：按 key 锁存预览失败，避免防抖周期反复请求 Docker/归档。
    pub archive_preview_failed: Option<String>,
    /// DOCKER-UI-8：远端目录预览只读快照（Some = 当前 key 已拉取目录列表）。
    pub remote_dir_preview: Option<RemoteDirPreview>,
    /// 右 pane（M14-1）：独立目录列表（独立 Location/光标/滚动）。
    pub right: Pane,
    /// 焦点 pane（M14-1）：Tab 键切换；导航与文件操作作用于焦点 pane。
    pub focus: Focus,
    /// FEAT-2：焦点在列表顶部 `..` 虚拟行（渲染层条目，不占用 cursor 空间、
    /// 不进入 entries/搜索/过滤/标记集合）。`l`/Enter = return_parent；
    /// 写操作被守卫拒绝。
    pub on_parent_row: bool,
    /// M39-6：命名标签（`:tabname <名>`；None = 标签栏显示目录名）。
    /// M53-2：命名标签（随 session.toml 持久化，无参清除）。
    pub name: Option<String>,
    /// M16 NAV-3：当前视图在 `history` 中的下标（history 从 M16 起为
    /// **完整访问轨迹**，含当前视图；新导航截断 forward）。
    pub hist_pos: usize,
    /// M17 SRCH：搜索结果虚拟目录（:find/:grep；沿 :tree 同构——静态
    /// 条目 + 只读守卫，items/entries 平行表）。
    pub results: Option<crate::search::SearchResults>,
    /// M28-2：`:rename` 结构化预览待应用计划（(旧路径, 新名) 对；仅含将
    /// 重命名的条目）。进入 RenamePreview 结果视图时设置，退出/应用时清空。
    pub pending_rename: Option<Vec<(PathBuf, String)>>,
    /// LIST-CURSOR-1：刷新/异步加载后聚焦的目标条目名（删除/粘贴光标定位）。
    pub pending_focus_name: Option<String>,
    /// M18-1/M18-2：运行时排序状态（`S` 对话框 / `:sort`；None = 默认顺序；
    /// 多字段经 :sort，对话框写单元素）。
    pub sort: Option<Vec<SortSpec>>,
    /// SORT-PREFETCH：元数据补齐完成前挂起的排序（lazy_attrs 下 `:sort size`
    /// 先挂起、后台补齐完成后由 `drain_attrs_prefetch` 自动应用）。
    pub pending_sort: Option<PendingSort>,
    /// M17 VIEW-1：交互式查看器状态（view_mode 激活时右 pane）。
    pub viewer: Option<ViewerState>,
    /// THUMB-GRID：缩略图网格模式（`:thumbs` 进入；路径快照 + 焦点下标）。
    pub thumb_grid: Option<crate::thumbs::ThumbGrid>,
    /// M23-6：焦点 pane 的 Frecency 内嵌搜索（Pane 模式，非浮层）。
    pub pane_frecency: Option<FrecencyPane>,
    /// M19-2：进入远端前的本地位置（`h` 在远端根目录时返回此地）。
    pub pre_remote: Option<Location>,
    /// M45-3e：per-location 光标记忆（离开记下、重返还原，`h`→`l` 往返）。
    /// 仅内存，不入会话序列化（SIMPLIFIED）；键为 Location 本身。
    pub cursor_memory: std::collections::HashMap<Location, usize>,
    /// FIX-CURSOR-H 扩展：per-location 视口滚动记忆（与 cursor_memory 同键；
    /// `h`/`l` 导航返回上一视图时恢复，vifm 目录历史语义）。
    pub scroll_memory: std::collections::HashMap<Location, usize>,
}

/// RECENT-2：`o` 面板排序模式——Frecency（评分排序，默认）或 Recent
/// （按 last_visit 时间倒序）；`:recent` 以 Recent 模式打开同一面板。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FrecencySortMode {
    #[default]
    Frecency,
    Recent,
}

impl FrecencySortMode {
    pub fn toggled(self) -> Self {
        match self {
            FrecencySortMode::Frecency => FrecencySortMode::Recent,
            FrecencySortMode::Recent => FrecencySortMode::Frecency,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            FrecencySortMode::Frecency => "Frecency",
            FrecencySortMode::Recent => "Recent",
        }
    }
}

/// M23-6：Frecency Pane 状态（焦点 pane 内嵌搜索，非浮层）。
#[derive(Debug, Clone)]
pub struct FrecencyPane {
    /// 打开时一次性读入的候选项。
    pub entries: Vec<crate::frecency::ScoredEntry>,
    /// RECENT-2：排序模式（Frecency | Recent）。
    pub sort_mode: FrecencySortMode,
    /// 搜索词（M23-1 多词分级过滤）。
    pub query: String,
    /// 可见结果光标。
    pub cursor: usize,
    /// Normal 子态（Esc 一次后）；可打印字符回搜索态。
    pub normal: bool,
    /// FIX-GPENDING：gg 待决（Option<usize>，None=未挂起，Some(n)=挂起且含第一键 count）。
    pub g_pending: Option<usize>,
    /// M118-7：zz 待决（仅预览区生效）。
    pub z_pending: bool,
    /// M118-7：预览最大化（zz 切换）。
    pub preview_zoom: bool,
    /// M118-9：`w` 打开的元数据预览（不渲染整图、焦点留在搜索区）。
    pub preview_metadata_only: bool,
    /// M99/M107-3：预览区是否已由 `w` 打开（与焦点分离）；禁用预览时 Tab 失效。
    pub preview_open: bool,
    /// M49-1：预览区是否获得焦点（Tab 切换，列表始终可见）。
    pub preview_focus: bool,
    /// M49-1：预览滚动与搜索态（复用 ViewerState 渲染链）。
    pub preview_scroll: usize,
    pub preview_query: Option<String>,
    pub preview_match: usize,
    /// M49-15：`dd` 删除记录待决 / 最近删除项（供 `u` 恢复）。
    pub d_pending: bool,
    pub y_pending: bool,
    /// YANK-ALIGN-3：y 序列数字前缀（跨两键保存）。
    pub y_count: Option<usize>,
    pub last_deleted: Option<(String, String)>,
    /// M59-9：`r` 待确认（两键序列 r→y）；last_keyword 保存被清的 keyword 供 u 恢复。
    pub r_pending: bool,
    pub last_keyword: Option<(String, String, String)>,
    /// M75-3：Normal 态可视选择锚点（对可见结果下标）。
    pub visual: Option<usize>,
    /// M75-3：批量 dd 删除的记录，供 u 批量恢复。
    pub last_deleted_many: Vec<(String, String)>,
    /// M107-5：待确认操作（弹出层，y 确认，其它键取消）。
    pub pending_confirm: Option<FrecencyConfirm>,
    /// M121：预览区文本可视选择锚点。
    pub preview_visual: Option<usize>,
    /// M121：预览区 `yy` 两键待决。
    pub preview_y_pending: bool,
    /// M121：上次预览目标路径（用于切文件重置滚动/搜索状态）。
    pub preview_last_path: Option<String>,
    /// PREVIEW-DEBOUNCE：预览目标防抖（路径, 时间戳）。
    pub preview_debounce_since: Option<(String, std::time::Instant)>,
}

impl Default for FrecencyPane {
    fn default() -> Self {
        Self {
            sort_mode: FrecencySortMode::Frecency,
            entries: Vec::new(),
            query: String::new(),
            cursor: 0,
            normal: true,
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
            z_pending: false,
            preview_zoom: false,
            preview_metadata_only: false,
            g_pending: None,
            preview_visual: None,
            preview_y_pending: false,
            preview_last_path: None,
            preview_debounce_since: None,
        }
    }
}

/// M107-5：frecency 面板内的弹出确认（删除记录/移除书签共用同风格）。
#[derive(Debug, Clone)]
pub struct FrecencyConfirm {
    pub title: String,
    pub lines: Vec<String>,
    pub action: FrecencyConfirmAction,
    /// FIX-SA1-2：弹窗内 j/k 导航光标与滚动偏移。
    pub cursor: usize,
    pub scroll: usize,
}

#[derive(Debug, Clone)]
pub enum FrecencyConfirmAction {
    /// (topic, path) 列表——删除记录。
    Delete(Vec<(String, String)>),
    /// (topic, path, keyword)——移除书签（保留条目与分数）。
    RemoveBookmark(String, String, String),
}

/// M18-1：运行时排序字段。SORT-PERSIST：会话 TOML 序列化需 serde 派生。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SortField {
    Name,
    /// M24-2：自然排序（数字感知，1.txt < 2.txt < 10.txt）。
    Natural,
    Mtime,
    Size,
    Ext,
}

/// M18-1：排序规格（字段 + 方向）。SORT-PERSIST：会话 TOML 序列化需 serde 派生。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SortSpec {
    pub field: SortField,
    pub desc: bool,
}

/// SORT-PREFETCH：元数据补齐完成前挂起的排序请求（补齐后自动应用）。
#[derive(Debug, Clone)]
pub struct PendingSort {
    pub specs: Vec<SortSpec>,
    pub right: bool,
}

impl SortField {
    /// 中文名（对话框显示）。
    pub fn label(self) -> &'static str {
        match self {
            SortField::Name => "名称",
            SortField::Natural => "自然",
            SortField::Mtime => "修改时间",
            SortField::Size => "大小",
            SortField::Ext => "扩展名",
        }
    }

    /// 文件扩展名（小写；无扩展名 = 空串）。
    fn ext_of(name: &str) -> String {
        name.rsplit_once('.')
            .map(|(_, e)| e.to_lowercase())
            .unwrap_or_default()
    }
}

/// M17 VIEW-1：查看器状态（行号滚动 + 搜索定位）。
#[derive(Debug, Clone, Default)]
pub struct ViewerState {
    /// 视口首行（0-based）。
    pub scroll: usize,
    /// 文件总行数（激活时一次性读取，滚动钳制用；超过 100,000 行封顶，
    /// 完整行数在 `total_lines`）。hex 模式 = 16 字节/行的总行数。
    pub line_count: usize,
    /// 完整行数（M21-E3 截断提示用；未截断时与 `line_count` 相等）。
    pub total_lines: usize,
    /// `/` 搜索词（None = 未搜索）。
    pub query: Option<String>,
    /// 当前匹配出现序号（0-based，FIX-CURSEARCH-OCC；同行多个匹配分别计数）。
    pub match_line: usize,
    /// M39-1：hex 模式——二进制文件的完整视图（16 字节/行，分块读取）。
    pub hex: bool,
    /// M39-2：PDF 查看器当前页（0-based；`[`/`]` 翻页）。
    pub page: u32,
    /// M42：当前查看的目标文件（预览跟随：光标换文件时据此判断重建）。
    pub path: Option<std::path::PathBuf>,
    /// M118-7 / FIX-GPENDING：`g` 序列待决（Option<usize>，None=未挂起，Some(n)=挂起且含 count）。
    pub g_pending: Option<usize>,
    /// M118-7：`z` 序列待决 / 查看器最大化。
    pub z_pending: bool,
    pub zoom: bool,
    /// M121：预览区文本可视选择锚点（`y`/`v`/`V` 用）。
    pub visual: Option<usize>,
    /// M121：预览区 `yy` 两键待决。
    pub y_pending: bool,
}

/// M47-4：左右 pane 共用的排序比较器（目录优先 + 逐字段链 + 名称平手）。
/// FIX-CURSOR-H/SORT-PERSIST：lazy_attrs 下重载条目后重应用 size/mtime 排序前
/// 是否必须先补齐元数据（否则全部条目值为 0，比较器平局退化为加载序 = 名称序）。
pub(crate) fn sort_needs_attr_fill(specs: &[SortSpec], lazy: bool) -> bool {
    lazy && specs
        .iter()
        .any(|s| matches!(s.field, SortField::Size | SortField::Mtime))
}

/// FIX-SNAPSHOT-1：按物理目录根补齐条目元数据（lazy 首屏跳过的
/// size/perm/mtime/is_exec）。同步刷新、异步目录加载与 (:sort) 补齐共用
/// 同一实现——任何“按 size/mtime 排序”的路径都必须先补齐，否则未补齐条目
/// 全为 0，比较器平局退化为名称序。返回实际补齐条数。
pub(crate) fn fill_attrs_from_root(root: &Path, items: &mut [FileItem]) -> usize {
    let mut filled = 0usize;
    for item in items.iter_mut() {
        if item.mtime != 0 || !item.perm.is_empty() {
            continue;
        }
        let path = root.join(&item.name);
        let Ok(meta) = std::fs::metadata(&path).or_else(|_| std::fs::symlink_metadata(&path))
        else {
            continue;
        };
        apply_meta_to_item(item, &meta);
        filled += 1;
    }
    filled
}

pub(crate) fn sort_entries_specs(entries: &mut [FileItem], specs: &[SortSpec], config: &Config) {
    let dirs_first = config.sort_dirs_first;
    entries.sort_by(|a, b| {
        let dir_cmp = if dirs_first {
            b.is_dir.cmp(&a.is_dir)
        } else {
            std::cmp::Ordering::Equal
        };
        dir_cmp.then_with(|| {
            let mut ord = std::cmp::Ordering::Equal;
            for spec in specs {
                let base = match spec.field {
                    SortField::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                    // M24-2：自然排序受 ignore_case_sort 影响（大小写敏感变体）。
                    SortField::Natural => {
                        if config.ignore_case_sort {
                            natural_cmp(&a.name, &b.name)
                        } else {
                            natural_cmp_case(&a.name, &b.name)
                        }
                    }
                    SortField::Mtime => a.mtime.cmp(&b.mtime),
                    SortField::Size => a.size.cmp(&b.size),
                    SortField::Ext => SortField::ext_of(&a.name).cmp(&SortField::ext_of(&b.name)),
                };
                ord = ord.then_with(|| if spec.desc { base.reverse() } else { base });
            }
            ord.then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        })
    });
}

/// PREVIEW-DEBOUNCE：预览防抖到期判定（纯函数；默认 100ms，可配置）。
pub(crate) fn preview_debounce_due(since: std::time::Instant, debounce_ms: u64) -> bool {
    since.elapsed() >= std::time::Duration::from_millis(debounce_ms)
}

/// LIST-CURSOR-1：删除后光标定位（所有列表类 Normal 模式共用）。
///
/// 规则：定位到被删区块之后的下一个条目；若下方无条目，定位到上方第一个条目。
/// `deleted` 为旧列表中的下标（可乱序/重复）；返回新列表中的光标下标。
pub fn post_delete_cursor(deleted: &[usize], old_len: usize) -> usize {
    if old_len == 0 {
        return 0;
    }
    let mut seen = std::collections::BTreeSet::new();
    for &i in deleted {
        if i < old_len {
            seen.insert(i);
        }
    }
    let new_len = old_len.saturating_sub(seen.len());
    if new_len == 0 {
        return 0;
    }
    let min_d = seen.iter().next().copied();
    let max_d = seen.iter().next_back().copied();
    let new_idx = |old: usize| -> usize { old.saturating_sub(seen.range(..old).count()) };
    if let Some(max_d) = max_d {
        for old in (max_d + 1)..old_len {
            if !seen.contains(&old) {
                return new_idx(old).min(new_len - 1);
            }
        }
    }
    if let Some(min_d) = min_d {
        for old in (0..min_d).rev() {
            if !seen.contains(&old) {
                return new_idx(old).min(new_len - 1);
            }
        }
    }
    0
}

/// LIST-CURSOR-1：粘贴后光标定位（所有列表类 Normal 模式共用）。
///
/// 规则：定位到被粘贴的第一个条目。`pasted_names` 按粘贴顺序；返回新列表中
/// 第一个能匹配的条目下标，找不到则 None（调用方回退 clamp）。
pub fn post_paste_cursor<'a>(
    pasted_names: &[String],
    entries: impl IntoIterator<Item = &'a str>,
) -> Option<usize> {
    let names: Vec<&str> = entries.into_iter().collect();
    for p in pasted_names {
        if let Some(idx) = names.iter().position(|n| *n == p.as_str()) {
            return Some(idx);
        }
    }
    None
}

impl Tab {
    /// M45-3e / FIX-CURSOR-H：离开前记忆光标与视口滚动（视图快照）。
    fn remember_cursor(&mut self) {
        self.cursor_memory
            .insert(self.location.clone(), self.cursor);
        self.scroll_memory
            .insert(self.location.clone(), self.scroll);
    }

    /// M45-3e：进入位置后还原记忆的光标（按当前条目数钳制）。
    fn restore_cursor(&mut self) {
        if let Some(&saved) = self.cursor_memory.get(&self.location) {
            self.cursor = saved.min(self.entries.len().saturating_sub(1));
        }
    }

    /// FIX-CURSOR-H：`h`/`l` 返回上一视图时恢复视口滚动偏移（vifm 目录历史
    /// 语义）。原样恢复——过滤后条目数可能少于记忆时，渲染层按可见高度与
    /// 条目数自行钳制（`vis_start = scroll.min(entries.len())`），此处不钳。
    fn restore_scroll(&mut self) {
        if let Some(&saved) = self.scroll_memory.get(&self.location) {
            self.scroll = saved;
        }
    }

    /// 从物理目录构建标签：按配置加载并排序条目（M5-2 起 options 生效）。
    pub fn from_physical(dir: &Path, config: Config) -> std::io::Result<Self> {
        Ok(Self {
            location: Location::Physical(dir.to_path_buf()),
            entries: load_entries(dir, &config)?,
            cursor: 0,
            scroll: 0,
            search: None,
            history: vec![Location::Physical(dir.to_path_buf())],
            hist_pos: 0,
            results: None,
            pending_rename: None,
            pending_focus_name: None,
            viewer: None,
            docker_return: None,
            docker_dormant: None,
            thumb_grid: None,
            pane_frecency: None,
            sort: None,
            pending_sort: None,
            pre_remote: None,
            visual: None,
            filter: None,
            type_filter: TypeFilter::All,
            tags: HashSet::new(),
            char_search: None,
            tree: None,
            view_mode: false,
            preview_focus: false,
            archive_preview_key: None,
            archive_preview_tmp: None,
            viewer_pending: None,
            archive_preview_pending: None,
            archive_preview_inflight: None,
            archive_preview_failed: None,
            remote_dir_preview: None,
            // M14-1：右 pane 默认同目录（vifm 启动行为），独立导航。
            right: Pane::from_physical(dir, config)?,
            focus: Focus::Left,
            on_parent_row: false,
            name: None,
            cursor_memory: std::collections::HashMap::new(),
            scroll_memory: std::collections::HashMap::new(),
        })
    }

    /// M118-2：克隆当前视图——双栏路径、高亮条目与滚动位置；不复制
    /// tag/可视选择/搜索/过滤/预览等瞬态状态（新标签应保持干净）。
    pub fn cloned_view(&self) -> Self {
        let mut tab = self.clone();
        // FIX-1222：新 tab 继承当前视图落点但历史独立——不得继承源 tab 轨迹。
        tab.history = vec![tab.location.clone()];
        tab.hist_pos = 0;
        tab.right.history = vec![tab.right.location.clone()];
        tab.right.hist_pos = 0;
        // TAB-UX-1：新标签不复用源标签的 :tabname（常规使用习惯）。
        tab.name = None;
        tab.search = None;
        tab.visual = None;
        tab.docker_dormant = None;
        tab.tags.clear();
        tab.filter = None;
        tab.pending_rename = None;
        tab.pending_focus_name = None;
        tab.right.pending_focus_name = None;
        tab.viewer = None;
        tab.pane_frecency = None;
        tab.clear_preview_slots();
        tab.viewer_pending = None;
        tab.preview_focus = false;
        tab.visual = None;
        tab.right.visual = None;
        tab.right.tags.clear();
        tab.right.filter = None;
        tab
    }

    /// 任意 Location 的条目加载（NAV-3：历史跳转后恢复条目列表用）。
    /// M19-2：远端位置由会话驱动（remote_navigate），此处不支持。
    pub(crate) fn load_for(location: &Location, config: Config) -> std::io::Result<Vec<FileItem>> {
        match location {
            Location::Physical(p) => load_entries(p, &config),
            Location::Archive { host, inner } => {
                load_archive_entries(host, &inner.to_string_lossy())
            }
            Location::Remote { .. } => Err(std::io::Error::other("远端条目由会话驱动加载")),
        }
    }

    /// M16 NAV-3：导航到新视图——截断 forward（游标之后全部丢弃），
    /// 追加并落位。cursor/scroll/`..` 焦点重置，条目按新位置加载。
    /// 注意：进入目录/归档后需调用方补 `on_parent_row = has_parent_row()`
    /// （落在 ".." 行的 vifm 语义）。
    pub fn navigate_to(&mut self, new: Location, config: Config) -> std::io::Result<()> {
        // 先加载，成功才变更状态（损坏归档等失败路径无副作用，M7-4 契约）。
        let entries = Self::load_for(&new, config.clone())?;
        // M45-3e：离开前记忆当前光标（失败路径无副作用——记忆亦不写）。
        self.remember_cursor();
        self.history.truncate(self.hist_pos + 1);
        self.history.push(new.clone());
        self.hist_pos = self.history.len() - 1;
        self.location = new;
        self.entries = entries;
        // FIX-CURSOR-H 扩展：`=` 过滤在导航重载后重新应用（此前只在
        // Tab::refresh 生效，l/h 后过滤静默丢失）；排序在过滤后的条目集上应用。
        if let Some(pat) = &self.filter {
            self.entries.retain(|item| filter_matches(pat, &item.name));
        }
        // SORT-BUG：导航重新载入的条目是 load_entries 默认名序，必须在此
        // 重应用已保存的排序（状态本身未清空）；先排序再恢复光标。
        // FIX-CURSOR-H：lazy_attrs 下重载条目元数据未补齐，size/mtime 排序前
        // 必须先补齐，否则全部条目值 0、比较器平局退化为名称序（排序「被重置」）。
        if let Some(specs) = &self.sort
            && sort_needs_attr_fill(specs, config.ui.lazy_attrs)
        {
            self.fill_all_attrs(&config);
        }
        if self.sort.is_some() {
            self.sort_entries(&config);
        }
        self.cursor = 0;
        self.scroll = 0;
        // M45-3e：重返已访问位置时还原其记忆光标（首次进入仍为 0）。
        self.restore_cursor();
        // FIX-CURSOR-H：`h`/`l` 返回上一视图时恢复视口滚动偏移（视口不回顶部）。
        self.restore_scroll();
        self.on_parent_row = false;
        Ok(())
    }

    /// M16 NAV-2：从历史移除第 idx 条（菜单内 dd）。当前视图不可移除；
    /// 移除游标之前的条目时 hist_pos 前移。返回是否移除。
    pub fn history_remove(&mut self, idx: usize) -> bool {
        if idx >= self.history.len() || idx == self.hist_pos {
            return false;
        }
        self.history.remove(idx);
        if idx < self.hist_pos {
            self.hist_pos -= 1;
        }
        true
    }

    /// M16 NAV-3：`histprev`/`histnext`——沿当前 tab 的视图历史后退/前进。
    /// 返回是否移动；边界（无更早/更新）返回 false 且不产生副作用。
    pub fn hist_jump(&mut self, forward: bool, config: Config) -> std::io::Result<bool> {
        let new_pos = if forward {
            self.hist_pos + 1
        } else {
            self.hist_pos.saturating_sub(1)
        };
        if new_pos >= self.history.len() || (!forward && self.hist_pos == 0) {
            return Ok(false);
        }
        let loc = self.history[new_pos].clone();
        let entries = Self::load_for(&loc, config.clone())?;
        // FIX-SNAPSHOT-2：历史跳转也是视图切换——离开当前视图前记忆光标/滚动
        // （与 navigate_to 同口径），否则前进/后退回到该视图时视口被清 0。
        self.remember_cursor();
        self.hist_pos = new_pos;
        self.location = loc;
        self.entries = entries;
        // FIX-CURSOR-H 扩展：与 navigate_to 同口径——过滤重应用 + 排序前补齐 +
        // 光标/滚动恢复（历史跳转也是视图切换）。
        if let Some(pat) = &self.filter {
            self.entries.retain(|item| filter_matches(pat, &item.name));
        }
        // SORT-BUG：历史跳转同样重载入条目，需保持与 navigate_to 一致的排序。
        // FIX-CURSOR-H：与 navigate_to 同源，lazy 下先补齐再排序。
        if let Some(specs) = &self.sort
            && sort_needs_attr_fill(specs, config.ui.lazy_attrs)
        {
            self.fill_all_attrs(&config);
        }
        if self.sort.is_some() {
            self.sort_entries(&config);
        }
        self.cursor = 0;
        self.scroll = 0;
        self.restore_cursor();
        self.restore_scroll();
        self.on_parent_row = false;
        Ok(true)
    }

    /// FEAT-2：列表顶部是否渲染 `..` 行——物理目录存在父目录时显示；
    /// 归档视图恒显示（`..`/`h` 返回归档文件所在物理目录，M7-5）；
    /// 远端视图恒显示（`..`/`h` 返回上级或本地目录，M19-2）。
    pub fn has_parent_row(&self) -> bool {
        match &self.location {
            Location::Physical(p) => p
                .parent()
                .is_some_and(|parent| !parent.as_os_str().is_empty()),
            Location::Archive { .. } | Location::Remote { .. } => true,
        }
    }

    /// M41-4：视口偏移同步（每帧输入处理后、绘制前调用）——左/右 pane
    /// 各自按光标与既有偏移重算：光标在窗口内 → 偏移不变（列表不动、
    /// 高亮上移）；越界 → 光标贴顶/贴底。左 pane `..` 行占用首行
    /// （结果视图除外，与渲染同口径）；左右 pane 均计入可见的 `..` 行。
    /// `list_h` 为单 pane 内区行数（左右同高）。
    pub fn sync_viewport_scroll(&mut self, list_h: usize) {
        let parent_taken = self.has_parent_row() && !self.in_results();
        let left_h = list_h.saturating_sub(parent_taken as usize);
        let left_cur = if self.on_parent_row { 0 } else { self.cursor };
        self.scroll = list_offset_sticky(left_cur, left_h, self.scroll);
        let right_h = list_h.saturating_sub((self.right.has_parent_row()) as usize);
        let right_cur = if self.right.on_parent_row {
            0
        } else {
            self.right.cursor
        };
        self.right.scroll = list_offset_sticky(right_cur, right_h, self.right.scroll);
    }

    /// 焦点 pane 的基准目录（M14-1）：exec 写命令作用于焦点 pane。
    pub fn focus_base(&self) -> &Path {
        match self.focus {
            Focus::Right => self.right.location.base_dir(),
            Focus::Left => self.location.base_dir(),
        }
    }

    /// 光标移动（M1-1）：`delta` 为正向下。空目录为 no-op，两端钳制不越界。
    pub fn move_cursor(&mut self, delta: isize) {
        if self.entries.is_empty() {
            return;
        }
        // FEAT-2：Ctrl-u/d/滚轮离开 `..` 行；向上停留不动。
        if self.on_parent_row {
            if delta < 0 {
                return;
            }
            self.on_parent_row = false;
        }
        let max = self.entries.len() as isize - 1;
        let next = self.cursor as isize + delta;
        self.cursor = next.clamp(0, max) as usize;
    }

    /// 光标环绕移动（M13-4，`j`/`k`）：尾行向下环绕到首行、首行向上环绕到
    /// 尾行（官方 issue #874）；`delta` 仅支持 ±1，其余回退钳制语义。
    /// 空目录为 no-op。
    pub fn move_cursor_wrap(&mut self, delta: isize) {
        if self.entries.is_empty() {
            if delta < 0 && self.has_parent_row() {
                self.on_parent_row = true;
            } else if delta > 0 {
                self.on_parent_row = false;
            }
            return;
        }
        // FEAT-2：k 在首条目时上到 `..` 行（有父行时替代"首→尾"环绕）；
        // j 从 `..` 行回首条目。
        if delta == -1 {
            if self.on_parent_row {
                return; // 已在 `..` 行，停留。
            }
            if self.cursor == 0 && self.has_parent_row() {
                self.on_parent_row = true;
                return;
            }
        }
        if delta == 1 && self.on_parent_row {
            self.on_parent_row = false;
            return;
        }
        let len = self.entries.len();
        match delta {
            1 => self.cursor = (self.cursor + 1) % len,
            -1 => self.cursor = (self.cursor + len - 1) % len,
            _ => self.move_cursor(delta),
        }
    }

    /// 跳到首项（M1-3，`gg`）。FEAT-2：gg 落在 `..` 行（vifm 语义）。
    pub fn cursor_top(&mut self) {
        self.cursor = 0;
        self.on_parent_row = self.has_parent_row();
    }

    /// 跳到末项（M1-3，`G`）。空目录停在 0。
    pub fn cursor_bottom(&mut self) {
        self.cursor = self.entries.len().saturating_sub(1);
        self.on_parent_row = false;
    }

    /// 首字母快速搜索（M13-1）：从 `start` 沿方向查找**文件名首字符**为
    /// `c` 的条目（环绕列表首尾，官方 f/F 语义）。区分大小写。
    pub fn find_first_char(&self, c: char, start: usize, forward: bool) -> Option<usize> {
        if self.entries.is_empty() {
            return None;
        }
        let len = self.entries.len();
        for i in 0..len {
            let idx = if forward {
                (start + i) % len
            } else {
                (start + len - i % len) % len
            };
            if self.entries[idx].name.starts_with(c) {
                return Some(idx);
            }
        }
        None
    }

    /// 跳到下一个首字符匹配（M13-1）：更新 `char_search` 状态；
    /// 无匹配时光标不动并返回 `false`。
    pub fn jump_first_char(&mut self, c: char, forward: bool) -> bool {
        self.char_search = Some((c, forward));
        let start = if forward {
            self.cursor + 1
        } else {
            self.cursor + self.entries.len().saturating_sub(1)
        };
        match self.find_first_char(c, start, forward) {
            Some(idx) => {
                self.cursor = idx;
                self.on_parent_row = false;
                true
            }
            None => false,
        }
    }

    /// 从当前位置沿 `forward` 方向移动到下一个匹配（M1-7，`n`/`N`）。
    /// 未找到时 cursor 不变并返回 `false`。
    /// M34-3：作用对象 = 焦点 pane；两侧 pane 均维护 `..` 行状态。
    pub fn search_move(&mut self, query: &str, forward: bool) -> bool {
        let (entries, cursor) = match self.focus {
            Focus::Right => (&mut self.right.entries, &mut self.right.cursor),
            Focus::Left => (&mut self.entries, &mut self.cursor),
        };
        let start = if forward {
            *cursor + 1
        } else {
            *cursor + entries.len().saturating_sub(1)
        };
        match find_match_in(entries, query, start, forward) {
            Some(idx) => {
                *cursor = idx;
                if self.focus == Focus::Left {
                    self.on_parent_row = false;
                }
                true
            }
            None => false,
        }
    }

    /// 搜索匹配计数（FIX-1）：`(当前匹配序号, 总匹配数)`；光标项不匹配时
    /// 序号为 0（调用方据此显示 `i/N` 或 `0/0`）。
    /// M34-3：计数对象 = 焦点 pane。
    pub fn search_status(&self, query: &str) -> (usize, usize) {
        let (entries, cursor) = match self.focus {
            Focus::Right => (&self.right.entries, &self.right.cursor),
            Focus::Left => (&self.entries, &self.cursor),
        };
        let matched = |item: &FileItem| query_matches(&item.name, query);
        let total = entries.iter().filter(|item| matched(item)).count();
        let cur = match entries.get(*cursor) {
            Some(item) if matched(item) => entries[..=*cursor]
                .iter()
                .filter(|item| matched(item))
                .count(),
            _ => 0,
        };
        (cur, total)
    }

    /// M102-1：补齐 `entries`（左槽）全部条目的 size/perm/mtime/is_exec。
    /// 用于 lazy_attrs 下按 size/mtime 排序——排序必须基于完整元数据，
    /// 否则所有未补齐条目值均为 0，结果退化为按名称（静默错误）。
    /// 返回补齐条数；非物理目录或 lazy_attrs 关闭时为 0。
    pub fn fill_all_attrs(&mut self, config: &Config) -> usize {
        if !config.ui.lazy_attrs {
            return 0;
        }
        let crate::tab::Location::Physical(root) = &self.location else {
            return 0;
        };
        fill_attrs_from_root(root, &mut self.entries)
    }

    /// SORT-PREFETCH：目标槽位未补齐元数据的条目数（lazy_attrs 首屏跳过的
    /// stat 代价；> 0 时 `:sort size/mtime` 应走后台补齐而非同步阻塞）。
    pub fn attrs_missing(&self, right: bool) -> usize {
        let entries = if right {
            &self.right.entries
        } else {
            &self.entries
        };
        entries
            .iter()
            .filter(|i| i.mtime == 0 && i.perm.is_empty())
            .count()
    }

    /// SORT-PREFETCH：目标槽位目录根（仅物理目录；归档/结果视图无 stat 补齐）。
    pub fn slot_root(&self, right: bool) -> Option<std::path::PathBuf> {
        let loc = if right {
            &self.right.location
        } else {
            &self.location
        };
        match loc {
            Location::Physical(p) => Some(p.clone()),
            _ => None,
        }
    }

    /// SORT-PREFETCH：目标槽位条目名快照（worker 后台 stat 用）。
    pub fn slot_names(&self, right: bool) -> Vec<String> {
        let entries = if right {
            &self.right.entries
        } else {
            &self.entries
        };
        entries.iter().map(|i| i.name.clone()).collect()
    }

    /// M18-1：就地应用单字段排序（对话框入口；光标保持在同一文件上）。
    pub fn apply_sort(&mut self, spec: SortSpec, config: Config) {
        self.apply_sort_multi(vec![spec], config);
    }

    /// M18-2：就地应用多字段排序（按序比较；目录优先保持 + 名称平手）；
    /// 光标保持在同一文件上。
    pub fn apply_sort_multi(&mut self, specs: Vec<SortSpec>, config: Config) {
        if specs.is_empty() {
            return;
        }
        // M102-1：size/mtime 排序前补齐全部元数据（lazy_attrs 首屏跳过 stat）。
        if specs
            .iter()
            .any(|s| matches!(s.field, SortField::Size | SortField::Mtime) && config.ui.lazy_attrs)
        {
            let _ = self.fill_all_attrs(&config);
        }
        self.sort = Some(specs);
        let keep = self.entries.get(self.cursor).map(|i| i.name.clone());
        self.sort_entries(&config);
        if let Some(name) = keep
            && let Some(idx) = self.entries.iter().position(|i| i.name == name)
        {
            self.cursor = idx;
        }
    }

    /// 排序比较器（目录优先 + 逐字段链 + 名称平手，确定性）。
    fn sort_entries(&mut self, config: &Config) {
        sort_entries_specs(
            &mut self.entries,
            self.sort.as_deref().unwrap_or(&[]),
            config,
        );
    }

    /// M47-4：右 pane 的 `:sort`——复用左 pane 的 `apply_sort_multi`，临时
    /// 投影右栏条目/光标/排序状态后交换回来，保证比较器只有一份实现。
    pub fn apply_sort_multi_focused(&mut self, specs: Vec<SortSpec>, config: Config) {
        // M102-1：位置也投影，补齐元数据时才能 stat 到右栏目录。
        std::mem::swap(&mut self.location, &mut self.right.location);
        std::mem::swap(&mut self.entries, &mut self.right.entries);
        std::mem::swap(&mut self.cursor, &mut self.right.cursor);
        std::mem::swap(&mut self.sort, &mut self.right.sort);
        self.apply_sort_multi(specs, config);
        std::mem::swap(&mut self.location, &mut self.right.location);
        std::mem::swap(&mut self.entries, &mut self.right.entries);
        std::mem::swap(&mut self.cursor, &mut self.right.cursor);
        std::mem::swap(&mut self.sort, &mut self.right.sort);
    }

    /// SORT-FIX-2：焦点 pane 当前的排序（焦点右取 right.sort，左取 sort）。
    /// 用于 `S` 对话框的初始高亮与显示，保证「显示 = 应用目标」。
    pub fn focused_sort(&self) -> Option<Vec<SortSpec>> {
        match self.focus {
            Focus::Right => self.right.sort.clone(),
            Focus::Left => self.sort.clone(),
        }
    }

    /// 焦点 pane 应用排序（左右 pane 各自独立持有排序状态，与目录解耦；
    /// 切换目录不影响已保存排序）。焦点在右栏时投影右栏，左栏时直接应用。
    pub fn apply_sort_focused(&mut self, specs: Vec<SortSpec>, config: Config) {
        if self.focus == Focus::Right {
            self.apply_sort_multi_focused(specs, config);
        } else {
            self.apply_sort_multi(specs, config);
        }
    }

    /// FIX-IDX-SPINNER：原地重载当前位置条目（归档索引实时刷新 / 完成刷新）。
    /// 与 `refresh` 同源但归档位置也生效——load_for 按 Location 分派，
    /// 索引中的 IndexedArchiveFs::list 返回已发现成员；排序重应用与
    /// navigate_to 同源（含 lazy 元数据补齐守卫）。光标按条目数钳制。
    pub fn reload_current(&mut self, config: Config) -> std::io::Result<()> {
        let entries = Self::load_for(&self.location, config.clone())?;
        self.entries = entries;
        if let Some(specs) = &self.sort {
            if sort_needs_attr_fill(specs, config.ui.lazy_attrs) {
                self.fill_all_attrs(&config);
            }
            self.sort_entries(&config);
        }
        if self.cursor >= self.entries.len() {
            self.cursor = self.entries.len().saturating_sub(1);
        }
        Ok(())
    }

    /// 重读当前物理目录条目并钳制光标（删除/撤销后刷新，M2-2）。
    /// M18-1：刷新后重应用 tab 排序，光标尽量保持在同一文件。
    /// 归档位置为 no-op（M7 接入；归档刷新走 reload_current）。
    pub fn refresh(&mut self, config: Config) -> std::io::Result<()> {
        let Location::Physical(dir) = &self.location else {
            return Ok(());
        };
        // FIX-1221：旧光标条目名必须在替换 entries 之前捕获。
        let keep_name = self.entries.get(self.cursor).map(|i| i.name.clone());
        let mut entries = load_entries(dir, &config)?;
        apply_type_filter_to(&mut entries, self.type_filter);
        if let Some(pat) = &self.filter {
            entries.retain(|item| filter_matches(pat, &item.name));
        }
        self.entries = entries;
        // FIX-CURSOR-H：刷新重载的 lazy 条目元数据未补齐，size/mtime 排序前先补齐。
        if let Some(specs) = &self.sort
            && sort_needs_attr_fill(specs, config.ui.lazy_attrs)
        {
            self.fill_all_attrs(&config);
        }
        if self.sort.is_some() {
            self.sort_entries(&config);
        }
        if let Some(name) = self.pending_focus_name.clone() {
            if let Some(idx) = post_paste_cursor(
                std::slice::from_ref(&name),
                self.entries.iter().map(|e| e.name.as_str()),
            ) {
                self.pending_focus_name = None;
                self.cursor = idx;
                // LIST-CURSOR-4：同 Pane::refresh——定位到 entries 内后清 on_parent_row。
                self.on_parent_row = false;
            } else {
                // 目标尚未出现在当前列表（旧列表/时序）：保留 pending，
                // 等后台加载结果（drain）再定位，避免 fs-watch 同步刷新提前消费。
                self.cursor = self.cursor.min(self.entries.len().saturating_sub(1));
            }
        } else if let Some(name) = keep_name
            && let Some(idx) = self.entries.iter().position(|i| i.name == name)
        {
            self.cursor = idx;
        } else {
            self.cursor = self.cursor.min(self.entries.len().saturating_sub(1));
        }
        self.visual = self
            .visual
            .map(|a| a.min(self.entries.len().saturating_sub(1)));
        Ok(())
    }

    /// 应用/清除 glob 过滤（M4-2，`=`；M47-2 焦点化）。空 pattern 清除过滤；
    /// 应用后光标与选区归零。焦点在右时写入右 pane 的独立过滤状态。
    /// FILTER-ZDZF：焦点 pane 的类型过滤（每 pane 独立）；切换后尽量把光标
    /// 保持在同一文件，`All` 时不显示标签。与 `=` 过滤叠加：先类型后 glob。
    pub fn apply_type_filter(&mut self, tf: TypeFilter, config: Config) {
        let old_cursor = self.focused_cursor();
        let keep = self
            .focused_entries()
            .get(old_cursor)
            .map(|i| i.name.clone());
        if self.focus == Focus::Right {
            self.right.type_filter = tf;
            let _ = self.right.refresh(config);
        } else {
            self.type_filter = tf;
            let _ = self.refresh(config);
        }
        if let Some(name) = keep {
            let idx = self
                .focused_entries()
                .iter()
                .position(|i| i.name == name)
                .unwrap_or(old_cursor);
            if self.focus == Focus::Right {
                self.right.cursor = idx.min(self.right.entries.len().saturating_sub(1));
            } else {
                self.cursor = idx.min(self.entries.len().saturating_sub(1));
            }
        }
    }

    /// FILTER-ZDZF：焦点 pane 当前类型过滤（状态栏左段标签读取）。
    pub fn focused_type_filter(&self) -> TypeFilter {
        if self.focus == Focus::Right {
            self.right.type_filter
        } else {
            self.type_filter
        }
    }

    pub fn apply_filter(&mut self, pattern: &str, config: Config) {
        let pat = pattern.trim().to_owned();
        let filter = if pat.is_empty() { None } else { Some(pat) };
        let clearing = filter.is_none();
        if self.focus == Focus::Right {
            let keep = clearing
                .then(|| {
                    self.right
                        .entries
                        .get(self.right.cursor)
                        .map(|e| e.name.clone())
                })
                .flatten();
            let offset = self.right.cursor.saturating_sub(self.right.scroll);
            self.right.filter = filter;
            if self.right.refresh(config).is_ok() {
                if let Some(name) = keep
                    && let Some(idx) = self.right.entries.iter().position(|e| e.name == name)
                {
                    self.right.cursor = idx;
                    self.right.scroll = idx.saturating_sub(offset);
                } else {
                    self.right.cursor = 0;
                }
                self.right.visual = None;
            }
        } else {
            let keep = clearing
                .then(|| self.entries.get(self.cursor).map(|e| e.name.clone()))
                .flatten();
            let offset = self.cursor.saturating_sub(self.scroll);
            self.filter = filter;
            if self.refresh(config).is_ok() {
                if let Some(name) = keep
                    && let Some(idx) = self.entries.iter().position(|e| e.name == name)
                {
                    self.cursor = idx;
                    self.scroll = idx.saturating_sub(offset);
                } else {
                    self.cursor = 0;
                }
                self.visual = None;
            }
        }
    }

    /// UX-FIX-1218：Esc / 清除过滤时保留当前高亮条目（按名重定位）与它在
    /// 视口中的相对行位置，并清空 glob/类型过滤。
    pub fn clear_filters_preserve(&mut self, config: Config) {
        let right = self.focus == Focus::Right;
        let (keep_name, keep_visual, offset) = if right {
            (
                self.right
                    .entries
                    .get(self.right.cursor)
                    .map(|e| e.name.clone()),
                self.right
                    .visual
                    .and_then(|i| self.right.entries.get(i).map(|e| e.name.clone())),
                self.right.cursor.saturating_sub(self.right.scroll),
            )
        } else {
            (
                self.entries.get(self.cursor).map(|e| e.name.clone()),
                self.visual
                    .and_then(|i| self.entries.get(i).map(|e| e.name.clone())),
                self.cursor.saturating_sub(self.scroll),
            )
        };
        if right {
            self.right.filter = None;
            self.right.type_filter = TypeFilter::All;
            if self.right.refresh(config).is_ok() {
                if let Some(name) = keep_name
                    && let Some(idx) = self.right.entries.iter().position(|e| e.name == name)
                {
                    self.right.cursor = idx;
                    self.right.scroll = idx.saturating_sub(offset);
                } else {
                    self.right.cursor = 0;
                }
                self.right.visual = keep_visual
                    .and_then(|name| self.right.entries.iter().position(|e| e.name == name));
            }
        } else {
            self.filter = None;
            self.type_filter = TypeFilter::All;
            if self.refresh(config).is_ok() {
                if let Some(name) = keep_name
                    && let Some(idx) = self.entries.iter().position(|e| e.name == name)
                {
                    self.cursor = idx;
                    self.scroll = idx.saturating_sub(offset);
                } else {
                    self.cursor = 0;
                }
                self.visual =
                    keep_visual.and_then(|name| self.entries.iter().position(|e| e.name == name));
            }
        }
    }

    /// M47-3/4：焦点 pane 的条目/光标/选择集合——命令层（不经键位投影）
    /// 用它把源文件、批量集合等从"恒左栏"改为焦点栏。
    pub fn focused_entries(&self) -> &[FileItem] {
        if self.focus == Focus::Right {
            &self.right.entries
        } else {
            &self.entries
        }
    }

    pub fn focused_cursor(&self) -> usize {
        if self.focus == Focus::Right {
            self.right.cursor
        } else {
            self.cursor
        }
    }

    pub fn focused_location(&self) -> &Location {
        if self.focus == Focus::Right {
            &self.right.location
        } else {
            &self.location
        }
    }

    /// FIX-1222：焦点 pane 的视图历史（左右 pane 各自独立）。
    pub fn focused_history(&self) -> &[Location] {
        if self.focus == Focus::Right {
            &self.right.history
        } else {
            &self.history
        }
    }

    pub fn focused_hist_pos(&self) -> usize {
        if self.focus == Focus::Right {
            self.right.hist_pos
        } else {
            self.hist_pos
        }
    }

    pub fn focused_history_remove(&mut self, idx: usize) -> bool {
        if self.focus == Focus::Right {
            self.right.history_remove(idx)
        } else {
            self.history_remove(idx)
        }
    }

    pub fn focused_hist_jump(&mut self, forward: bool, config: Config) -> std::io::Result<bool> {
        if self.focus == Focus::Right {
            self.right.hist_jump(forward, config)
        } else {
            self.hist_jump(forward, config)
        }
    }

    pub fn navigate_focused_to(&mut self, new: Location, config: Config) -> std::io::Result<()> {
        if self.focus == Focus::Right {
            self.right.navigate_to(new, config)
        } else {
            self.navigate_to(new, config)
        }
    }

    pub fn focused_on_parent_row(&self) -> bool {
        if self.focus == Focus::Right {
            self.right.on_parent_row
        } else {
            self.on_parent_row
        }
    }

    /// M48-3：焦点栏的进入/返回上级——右栏走 Pane 自身实现（无 Tab 历史栈）。
    pub fn focused_enter_selected(&mut self, config: Config) -> std::io::Result<()> {
        if self.focus == Focus::Right {
            self.right.enter_selected(config)
        } else {
            self.enter_selected(config)
        }
    }

    pub fn focused_return_parent(&mut self, config: Config) -> std::io::Result<()> {
        if self.focus == Focus::Right {
            self.right.return_parent(config)
        } else {
            self.return_parent(config)
        }
    }

    pub fn focused_tags(&self) -> &HashSet<String> {
        if self.focus == Focus::Right {
            &self.right.tags
        } else {
            &self.tags
        }
    }

    pub fn focused_visual_range(&self) -> Option<(usize, usize)> {
        if self.focus == Focus::Right {
            self.right
                .visual
                .map(|a| (a.min(self.right.cursor), a.max(self.right.cursor)))
        } else {
            self.visual_range()
        }
    }

    /// M47-4：`:select`/`:unselect` 作用于焦点 pane 的条目与标记集合。
    pub fn select_by_pattern_focused(&mut self, pattern: Option<&str>, select: bool) -> usize {
        if self.focus == Focus::Right {
            std::mem::swap(&mut self.entries, &mut self.right.entries);
            std::mem::swap(&mut self.cursor, &mut self.right.cursor);
            std::mem::swap(&mut self.tags, &mut self.right.tags);
            let affected = self.select_by_pattern(pattern, select);
            std::mem::swap(&mut self.entries, &mut self.right.entries);
            std::mem::swap(&mut self.cursor, &mut self.right.cursor);
            std::mem::swap(&mut self.tags, &mut self.right.tags);
            affected
        } else {
            self.select_by_pattern(pattern, select)
        }
    }

    /// M118-3：清空焦点 pane 的 tag 与可视选择（两者并存时一并清除）。
    pub fn clear_selection_focused(&mut self) {
        if self.focus == Focus::Right {
            self.right.visual = None;
            self.right.tags.clear();
        } else {
            self.visual = None;
            self.tags.clear();
        }
    }

    pub fn clear_tags_focused(&mut self) {
        if self.focus == Focus::Right {
            self.right.tags.clear();
        } else {
            self.tags.clear();
        }
    }

    pub fn tagged_count_focused(&self) -> usize {
        self.focused_tags().len()
    }

    /// M47-2：焦点 pane 当前是否处于过滤态（Normal 模式 Esc 清除用）。
    pub fn focused_filter(&self) -> Option<&str> {
        let filter = if self.focus == Focus::Right {
            &self.right.filter
        } else {
            &self.filter
        };
        filter.as_deref()
    }

    /// 进入/退出可视选择（M3-1，`v`）。空目录为 no-op。
    pub fn toggle_visual(&mut self) {
        // FEAT-2：`..` 行不可作为可视选择起点。
        if self.on_parent_row {
            return;
        }
        self.visual = match self.visual {
            Some(_) => None,
            None if !self.entries.is_empty() => Some(self.cursor),
            None => None,
        };
    }

    /// 退出可视选择（M3-1，Esc）。
    pub fn exit_visual(&mut self) {
        self.visual = None;
    }

    /// 可视选择范围（含锚点与光标的闭区间）；非可视模式返回 None。
    pub fn visual_range(&self) -> Option<(usize, usize)> {
        self.visual
            .map(|a| (a.min(self.cursor), a.max(self.cursor)))
    }

    /// 切换光标所在条目的 tag 标记（M3-2，`t`）。空目录为 no-op。
    /// tag 按文件名记录；目录重读后仍按名匹配（改名/删除的条目在批量操作时跳过）。
    pub fn toggle_tag(&mut self) {
        // FEAT-2：`..` 行无 tag 语义。
        if self.on_parent_row {
            return;
        }
        if let Some(item) = self.entries.get(self.cursor) {
            let name = item.name.clone();
            if !self.tags.remove(&name) {
                self.tags.insert(name);
            }
        }
    }

    /// 已标记数量（M3-2 状态栏与 M3-3 批量操作用）。
    pub fn tagged_count(&self) -> usize {
        self.tags.len()
    }

    /// 清空全部标记（M3-4：批量操作完成后调用；`:unselect` 无参同此语义）。
    pub fn clear_tags(&mut self) {
        self.tags.clear();
    }

    /// 按 pattern 批量选择/取消（M13-2，对齐 vifm `:select`/`:unselect`）：
    /// glob 匹配当前列表条目名，`select` 加入 tag 集合、`unselect` 移除。
    /// 返回本次受影响的条目数（用于状态栏提示）。
    /// pattern 缺失 = 仅当前光标条目（对齐官方无 range 时选当前文件）。
    pub fn select_by_pattern(&mut self, pattern: Option<&str>, select: bool) -> usize {
        let mut affected = 0;
        match pattern {
            Some(pat) => {
                for item in &self.entries {
                    if crate::tab::glob_match(pat, &item.name) {
                        if select {
                            if self.tags.insert(item.name.clone()) {
                                affected += 1;
                            }
                        } else if self.tags.remove(&item.name) {
                            affected += 1;
                        }
                    }
                }
            }
            None => {
                if let Some(item) = self.entries.get(self.cursor) {
                    let name = item.name.clone();
                    if select {
                        if self.tags.insert(name) {
                            affected += 1;
                        }
                    } else if self.tags.remove(&name) {
                        affected += 1;
                    }
                }
            }
        }
        affected
    }

    /// 构建静态树条目（M13-7）：以 `root` 为根递归收集 `depth` 层内的
    /// 条目，`name` 为相对路径（渲染按层缩进）；目录优先 + 字典序。
    /// 条目总数超过 `MAX_TREE_ITEMS` 截断（防超大目录爆炸）。
    /// SIMPLIFIED：静态快照（不做 FS 状态自动同步），树模式为只读浏览。
    pub fn build_tree_entries(root: &Path, depth: u32) -> std::io::Result<Vec<FileItem>> {
        const MAX_TREE_ITEMS: usize = 10_000;
        let mut out = Vec::new();
        let mut truncated = false;
        fn walk(
            dir: &Path,
            prefix: &str,
            level: u32,
            depth: u32,
            out: &mut Vec<FileItem>,
            truncated: &mut bool,
        ) {
            if *truncated {
                return;
            }
            let mut items: Vec<(String, bool, bool)> = match std::fs::read_dir(dir) {
                Ok(rd) => rd
                    .filter_map(|e| e.ok())
                    .filter_map(|e| {
                        let ft = e.file_type().ok()?;
                        let is_link = ft.is_symlink();
                        // M27-1：符号链接跟随目标判定目录（同 load_entries；
                        // path 版 std::fs::metadata 穿越，e.metadata() 是
                        // lstat——M27-3 验证修正）。
                        let is_dir = if is_link {
                            std::fs::metadata(e.path())
                                .map(|m| m.is_dir())
                                .unwrap_or(false)
                        } else {
                            ft.is_dir()
                        };
                        Some((
                            e.file_name().to_string_lossy().into_owned(),
                            is_dir,
                            is_link,
                        ))
                    })
                    .collect(),
                Err(_) => return,
            };
            items.sort_by(|a, b| {
                let bd_cmp = b.1.cmp(&a.1);
                bd_cmp.then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
            });
            for (name, is_dir, is_link) in items {
                if *truncated {
                    return;
                }
                let rel = if prefix.is_empty() {
                    name.clone()
                } else {
                    format!("{prefix}/{name}")
                };
                let full = dir.join(&name);
                if level < depth {
                    out.push(FileItem {
                        icon: crate::icons::icon_for_active(&full),
                        name: rel.clone(),
                        is_dir,
                        is_link,
                        is_exec: !is_dir
                            && std::fs::metadata(&full)
                                .map(|m| is_executable(&m, &name))
                                .unwrap_or(false),
                        size: if is_dir {
                            0
                        } else {
                            std::fs::metadata(&full).map(|m| m.len()).unwrap_or(0)
                        },
                        mtime: std::fs::metadata(&full)
                            .ok()
                            .and_then(|m| m.modified().ok())
                            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                            .map(|d| d.as_secs())
                            .unwrap_or(0),
                        perm: String::new(),
                    });
                    if out.len() >= MAX_TREE_ITEMS {
                        *truncated = true;
                        return;
                    }
                    if is_dir {
                        walk(&full, &rel, level + 1, depth, out, truncated);
                    }
                }
            }
        }
        walk(root, "", 0, depth, &mut out, &mut truncated);
        Ok(out)
    }

    /// 切换 view 模式（M13-9）：预览窗格在摘要预览与完整内容视图间切换。
    /// 返回切换后的状态（true = 完整视图开启）。
    /// M42：开关预览不改变焦点 pane——焦点留在原 pane，`Tab` 才显式进入
    /// 预览窗格；这样原 pane 的 j/k 仍切换文件，对侧预览自动跟随。
    pub fn toggle_view(&mut self) -> bool {
        // IMGUX-FIX3：退出/关闭查看器不得残留缩略图网格（否则下次 w 仍显示旧网格）。
        self.thumb_grid = None;
        self.view_mode = !self.view_mode;
        self.preview_focus = false;
        if self.view_mode {
            self.activate_viewer();
        } else {
            self.viewer = None;
        }
        self.view_mode
    }

    /// DOCKER-UI-9：当前焦点条目的远端/归档预览逻辑 key（物理位置返回 None）。
    pub(crate) fn current_preview_key(&self) -> Option<String> {
        let name = self
            .focused_entries()
            .get(self.focused_cursor())?
            .name
            .as_str();
        match self.focused_location() {
            Location::Remote { remote, path } => {
                Some(remote_preview_key(remote, &remote_child_path(path, name)))
            }
            Location::Archive { host, inner } => Some(archive_member_key(host, inner, name)),
            Location::Physical(_) => None,
        }
    }

    /// DOCKER-UI-8：等待占位标题——与最终预览使用同一逻辑路径（远端/归档为
    /// `{remote}:{full}` / `{host}:{member}`，物理为当前光标文件路径）。
    pub(crate) fn preview_placeholder_title(&self) -> String {
        if let Some(key) = self.current_preview_key() {
            return key;
        }
        let name = self
            .focused_entries()
            .get(self.focused_cursor())
            .map(|i| i.name.as_str());
        match self.focused_location() {
            Location::Remote { .. } | Location::Archive { .. } => {
                self.focused_location().display_path()
            }
            Location::Physical(base) => match name {
                Some(name) => base.join(name).display().to_string().replace('\\', "/"),
                None => base.display().to_string().replace('\\', "/"),
            },
        }
    }

    /// M42：按当前焦点 pane 的光标文件初始化/重建查看器（toggle 开启与
    /// 光标换文件时共用）。
    pub(crate) fn preview_target(&self) -> Option<PathBuf> {
        if let Some(path) = self.preview_path() {
            return Some(path);
        }
        // DOCKER-UI-9：远端/归档临时副本只匹配当前焦点条目的逻辑 key；
        // 快速滚动/切换中旧副本不得继续作为预览目标（否则高亮与预览错位）。
        match self.focused_location() {
            Location::Remote { .. } | Location::Archive { .. } => {
                let key = self.current_preview_key()?;
                if self.archive_preview_key.as_deref() == Some(key.as_str()) {
                    self.archive_preview_tmp.clone()
                } else {
                    None
                }
            }
            Location::Physical(_) => self.archive_preview_tmp.clone(),
        }
    }

    /// DOCKER-PREVIEW-FIX-4：目标 key 是否需要（或允许）解临时副本；
    /// 同一 key 失败后锁存，避免防抖周期反复请求 Docker/归档。
    pub(crate) fn preview_copy_stale(&self, key: &str) -> bool {
        self.archive_preview_failed.as_deref() != Some(key)
            && self.archive_preview_key.as_deref() != Some(key)
    }

    pub(crate) fn record_preview_copy_result(
        &mut self,
        key: String,
        result: Result<PathBuf, String>,
    ) -> Option<String> {
        self.archive_preview_pending = None;
        self.archive_preview_inflight = None;
        self.remote_dir_preview = None;
        match result {
            Ok(tmp) => {
                self.archive_preview_key = Some(key);
                self.archive_preview_tmp = Some(tmp);
                self.archive_preview_failed = None;
                None
            }
            Err(e) => {
                self.archive_preview_failed = Some(key);
                Some(format!("预览失败: {e}"))
            }
        }
    }

    /// DOCKER-UI-8：离开远端/归档或关闭预览时清理临时副本、目录快照与防抖槽位。
    pub(crate) fn clear_preview_slots(&mut self) {
        self.archive_preview_key = None;
        self.archive_preview_tmp = None;
        self.archive_preview_pending = None;
        self.archive_preview_inflight = None;
        self.archive_preview_failed = None;
        self.remote_dir_preview = None;
    }

    /// DOCKER-UI-8：记录远端目录预览快照结果（成功替换旧文件副本/快照）。
    pub(crate) fn record_remote_dir_preview_result(
        &mut self,
        key: String,
        result: Result<(Vec<FileItem>, bool), String>,
    ) -> Option<String> {
        self.archive_preview_pending = None;
        self.archive_preview_inflight = None;
        match result {
            Ok((entries, truncated)) => {
                self.archive_preview_key = Some(key.clone());
                self.archive_preview_tmp = None;
                self.archive_preview_failed = None;
                self.remote_dir_preview = Some(RemoteDirPreview {
                    key,
                    entries,
                    truncated,
                });
                None
            }
            Err(e) => {
                self.archive_preview_failed = Some(key);
                self.remote_dir_preview = None;
                Some(format!("预览失败: {e}"))
            }
        }
    }

    pub(crate) fn activate_viewer(&mut self) {
        let target = self.preview_target();
        // M17 VIEW-1：激活查看器；grep 命中定位到命中行（上移 2 行上下文）。
        // M39-1：二进制文件（前 8KB 含 NUL）→ hex 模式（16 字节/行，
        // 总行数 = ceil(size/16)，滚动走同一行机制、内容分块读取）。
        let hex = false;
        let hit_line = if hex {
            None
        } else {
            self.results
                .as_ref()
                .and_then(|r| r.items.get(self.cursor))
                .and_then(|i| i.line)
        };
        let (capped, total) = if hex {
            let size = target
                .as_ref()
                .and_then(|p| std::fs::metadata(p).ok())
                .map(|m| m.len())
                .unwrap_or(0);
            let total = size.div_ceil(16) as usize;
            (total, total)
        } else {
            self.viewer_lines()
                .map(|(lines, total)| (lines.len(), total))
                .unwrap_or((0, 0))
        };
        let scroll = hit_line
            .map(|l| l.saturating_sub(2))
            .unwrap_or(0)
            .min(capped.saturating_sub(1));
        self.viewer = Some(ViewerState {
            scroll,
            line_count: capped,
            total_lines: total,
            query: None,
            match_line: 0,
            hex,
            page: 0,
            path: target,

            g_pending: None,
            z_pending: false,
            zoom: false,
            visual: None,
            y_pending: false,
        });
    }

    /// UX-FIX-1218：显式打开当前物理文件的 hex 二进制完整视图（`:binary`/`:hex`）。
    pub(crate) fn activate_binary_viewer(&mut self) -> bool {
        let Some(target) = self.preview_target() else {
            return false;
        };
        if !target.is_file() {
            return false;
        }
        let size = std::fs::metadata(&target).map(|m| m.len()).unwrap_or(0);
        let total = size.div_ceil(16) as usize;
        self.thumb_grid = None;
        self.view_mode = true;
        self.preview_focus = true;
        self.viewer = Some(ViewerState {
            scroll: 0,
            line_count: total,
            total_lines: total,
            query: None,
            match_line: 0,
            hex: true,
            page: 0,
            path: Some(target),
            g_pending: None,
            z_pending: false,
            zoom: false,
            visual: None,
            y_pending: false,
        });
        true
    }

    /// M42：预览跟随——焦点留在原 pane 时，光标移动/目录切换后把对侧预览
    /// 切到当前光标文件；同一文件只钳制滚动位置（保留滚动）。
    /// PREVIEW-DEBOUNCE：目标稳定 `debounce_ms` 才重建（快速 j/k 不生成中间预览）。
    /// FIX-15：`ready` 谓词报告目标内容是否已就绪（md/special/image 缓存命中）——
    /// 已就绪目标直接跳过 pending/「加载中」占位路径，否则回访已预览过的文件
    /// 也会闪加载（viewer.path 只由文本 Viewer 载荷更新，md/归档/图片冻结在
    /// `w` 激活文件，导致每次回访都重新进入 pending）。
    /// M60-1：稳定后返回待加载目标（不再同步读盘）；由 AppState 交给后台 worker。
    pub fn refresh_viewer_follow<F>(&mut self, debounce_ms: u64, ready: F) -> Option<PathBuf>
    where
        F: Fn(&PathBuf) -> bool,
    {
        if !self.view_mode || self.preview_focus {
            return None;
        }
        let target = self.preview_target();
        if self.viewer.as_ref().and_then(|v| v.path.clone()) == target {
            self.viewer_pending = None;
            let max = self
                .viewer
                .as_ref()
                .map(|v| v.line_count.saturating_sub(1))
                .unwrap_or(0);
            if let Some(v) = self.viewer.as_mut() {
                v.scroll = v.scroll.min(max);
            }
            return None;
        }
        let target = target?;
        if ready(&target) {
            // 缓存命中：不设 pending（渲染直接走缓存分支，不闪「加载中」）。
            self.viewer_pending = None;
            return None;
        }
        let stable = self
            .viewer_pending
            .as_ref()
            .is_some_and(|(p, since)| p == &target && preview_debounce_due(*since, debounce_ms));
        if stable {
            self.viewer_pending = None;
            Some(target)
        } else {
            if self.viewer_pending.as_ref().map(|(p, _)| p) != Some(&target) {
                self.viewer_pending = Some((target, std::time::Instant::now()));
            }
            None
        }
    }

    /// FIX-15：后台预览结果到达后同步查看器目标（md/special 走各自 drain，
    /// 此前只更新缓存不更新 `viewer.path`——`viewer.path` 冻结在 `w` 激活
    /// 文件，回访任意其它文件都重新进入 pending/占位路径，缓存命中也闪
    /// 「加载中」。统一在此落盘，`refresh_viewer_follow` 的同目标快路径
    /// 与行数同步（`G` 到末尾）随之生效。非 view 模式/预览获焦时不落盘。
    pub(crate) fn commit_viewer_target(&mut self, path: PathBuf, line_count: usize, total: usize) {
        if !self.view_mode || self.preview_focus {
            return;
        }
        // FIX-16：md drain 按 M111-1 忽略 generation 同步行数，但过期结果
        // 不得改写查看目标——否则 viewer.path 指回旧文件，follow 又对当前
        // 目标设 pending，残余闪烁即由此而来。
        if self.preview_target().as_ref() != Some(&path) {
            return;
        }
        if let Some(v) = self.viewer.as_mut() {
            v.path = Some(path);
            v.line_count = line_count;
            v.total_lines = total;
            // FIX-16：保留用户滚动位置，仅按新行数钳制（结果晚到不跳回顶部）。
            v.scroll = v.scroll.min(total.saturating_sub(1));
        }
    }

    /// M17 VIEW-1：查看器内容行（激活时一次性读取；上限 10 万行）。
    /// 查看器内容行（封顶 100,000 行）与完整行数（M21-E3 截断提示）。
    pub fn viewer_lines(&self) -> Option<(Vec<String>, usize)> {
        let path = self.preview_target()?;
        let bytes = std::fs::read(&path).ok()?;
        let text = crate::preview::decode_preview_text(path.as_path(), bytes)?;
        let total = text.lines().count();
        let lines = text.lines().take(100_000).map(|l| l.to_owned()).collect();
        Some((lines, total))
    }

    /// M39-1：hex 查看器内容行——分块读取（仅视口对应窗口，单次读 ≤1MB），
    /// 16 字节/行：偏移 + 十六进制 + ASCII 侧栏。非 hex 模式返回 None。
    pub fn viewer_hex_lines(&self, height: usize) -> Option<Vec<String>> {
        let v = self.viewer.as_ref()?;
        if !v.hex {
            return None;
        }
        let path = self.preview_path()?;
        let mut file = std::fs::File::open(&path).ok()?;
        use std::io::{Read, Seek, SeekFrom};
        let start = v.scroll.min(v.line_count.saturating_sub(1)) * 16;
        file.seek(SeekFrom::Start(start as u64)).ok()?;
        let want = height.saturating_mul(16).min(1024 * 1024);
        let mut buf = vec![0u8; want];
        let mut filled = 0usize;
        while filled < want {
            let n = file.read(&mut buf[filled..]).ok()?;
            if n == 0 {
                break;
            }
            filled += n;
        }
        let mut out = Vec::with_capacity(height);
        for row in 0..height {
            let base = row * 16;
            if base >= filled {
                break;
            }
            let chunk = &buf[base..(base + 16).min(filled)];
            let mut hexs = String::with_capacity(49);
            let mut ascii = String::with_capacity(16);
            for i in 0..16 {
                match chunk.get(i) {
                    Some(&b) => {
                        hexs.push_str(&format!("{b:02x}"));
                        ascii.push(if (0x20..0x7f).contains(&b) {
                            b as char
                        } else {
                            '.'
                        });
                    }
                    None => hexs.push_str("  "),
                }
                if i == 7 {
                    hexs.push(' ');
                }
                hexs.push(' ');
            }
            out.push(format!("{:08x}  {}|{}|", start + base, hexs, ascii));
        }
        Some(out)
    }

    /// M39-1：`:goto <偏移>`——hex 查看器跳到偏移（16 字节行对齐、钳制）。
    pub fn viewer_goto_offset(&mut self, offset: u64) {
        let Some(v) = self.viewer.as_mut() else {
            return;
        };
        let line = (offset / 16) as usize;
        v.scroll = line.min(v.line_count.saturating_sub(1));
    }

    /// M39-2：PDF 查看器翻页——`[` 上一页（第 1 页停留）、`]` 下一页
    /// （越界页渲染失败由查看器显示失败提示，用户 `[` 退回）。
    pub fn viewer_prev_page(&mut self) {
        if let Some(v) = self.viewer.as_mut()
            && v.page > 0
        {
            v.page -= 1;
        }
    }

    pub fn viewer_next_page(&mut self) {
        if let Some(v) = self.viewer.as_mut() {
            v.page += 1;
        }
    }

    /// M17 VIEW-1：查看器滚动（delta 行，钳制到内容范围）。
    pub fn viewer_scroll(&mut self, delta: isize, half: usize) {
        let Some(v) = self.viewer.as_mut() else {
            return;
        };
        let max = v.line_count.saturating_sub(1);
        let delta = match delta {
            i if i.abs() > 1 => {
                let sign = if i < 0 { -1 } else { 1 };
                sign * half as isize
            }
            i => i,
        };
        let next = v.scroll as isize + delta;
        v.scroll = next.clamp(0, max as isize) as usize;
    }

    /// M17 VIEW-1/M83-2：查看器跳顶/跳底（gg/G）。`G` 定位到**末屏**
    /// （`总行数 - 视口高度`），而不是把末行置顶只剩一行。
    pub fn viewer_goto(&mut self, top: bool, viewport_h: usize) {
        let Some(v) = self.viewer.as_mut() else {
            return;
        };
        v.scroll = if top {
            0
        } else {
            // 大文件视口没有精确行数，用估算总行数兜底。
            let total = if v.line_count > 0 {
                v.line_count
            } else {
                v.total_lines
            };
            total.saturating_sub(viewport_h.max(1))
        };
    }

    /// M17 VIEW-1：查看器搜索提交——定位第一个匹配（自当前滚动行起，
    /// 环绕）；空查询清除。
    pub fn viewer_search_commit(&mut self, query: &str) {
        if query.is_empty() {
            if let Some(v) = self.viewer.as_mut() {
                v.query = None;
            }
            return;
        }
        let Some((lines, _total)) = self.viewer_lines() else {
            return;
        };
        self.viewer_search_commit_lines(query, &lines);
    }

    /// Search a rendered Markdown line set so match indexes use the same rows
    /// that the viewer displays (including generated headings/list/table rows).
    /// FIX-CURSEARCH-OCC：按**匹配出现次数**计数，首个匹配为序号 0。
    pub(crate) fn viewer_search_commit_lines(&mut self, query: &str, lines: &[String]) {
        if query.is_empty() {
            if let Some(v) = self.viewer.as_mut() {
                v.query = None;
                v.match_line = 0;
            }
            return;
        }
        let Some(v) = self.viewer.as_mut() else {
            return;
        };
        v.query = Some(query.to_owned());
        let occ = crate::tab::all_match_occurrences(lines, query);
        if occ.is_empty() {
            v.match_line = 0;
            return;
        }
        // 从当前视口首行起找第一个出现；若后面没有则环绕到文件头第 1 个。
        let start = v.scroll;
        let ord = occ
            .iter()
            .position(|&(line, _, _)| line >= start)
            .unwrap_or(0);
        let target_line = occ[ord].0;
        v.match_line = ord;
        v.scroll = target_line.saturating_sub(2);
    }

    /// M17 VIEW-1：查看器 n/N——上一/下一匹配（环绕，按 occurrence 步进）。
    pub fn viewer_jump_match(&mut self, forward: bool) -> bool {
        let Some(v) = self.viewer.clone() else {
            return false;
        };
        let Some(query) = &v.query else { return false };
        let Some((lines, _total)) = self.viewer_lines() else {
            return false;
        };
        let viewport_h = v.line_count.max(3);
        self.viewer_jump_match_lines_with_viewport(forward, query, &lines, viewport_h)
    }

    /// FIX-CURSEARCH-OCC：按 occurrence 步进；`viewport_h` 为真实内容可视高度，
    /// 目标已在视口内则不滚动，视口外做最小滚动。
    pub(crate) fn viewer_jump_match_lines_with_viewport(
        &mut self,
        forward: bool,
        query: &str,
        lines: &[String],
        viewport_h: usize,
    ) -> bool {
        let Some(v) = self.viewer.clone() else {
            return false;
        };
        let occ = crate::tab::all_match_occurrences(lines, query);
        if occ.is_empty() {
            return false;
        }
        let cur = v.match_line.min(occ.len().saturating_sub(1));
        let ord = if forward {
            (cur + 1) % occ.len()
        } else {
            (cur + occ.len().saturating_sub(1)) % occ.len()
        };
        let target_line = occ[ord].0;
        let h = viewport_h.max(1);
        let scroll = if target_line < v.scroll {
            target_line
        } else if target_line >= v.scroll.saturating_add(h) {
            // FIX-VIEWPORT-H：目标落在视口上 1/3，带上下文，避免精确贴底越界。
            target_line.saturating_sub(h.saturating_div(3))
        } else {
            v.scroll
        };
        if let Some(vv) = self.viewer.as_mut() {
            vv.match_line = ord;
            vv.scroll = scroll;
        }
        true
    }

    pub(crate) fn viewer_jump_match_lines(
        &mut self,
        forward: bool,
        query: &str,
        lines: &[String],
    ) -> bool {
        let viewport_h = self
            .viewer
            .as_ref()
            .map(|v| v.line_count.max(3))
            .unwrap_or(3);
        self.viewer_jump_match_lines_with_viewport(forward, query, lines, viewport_h)
    }

    /// 进入树视图（M13-7）：记录深度并把 entries 替换为静态树。
    pub fn enter_tree(&mut self, depth: u32) -> std::io::Result<()> {
        let base = self.location.base_dir().to_path_buf();
        let entries = Self::build_tree_entries(&base, depth)?;
        self.entries = entries;
        self.tree = Some(depth);
        self.cursor = 0;
        self.scroll = 0;
        Ok(())
    }

    /// 退出树视图（M13-7）：恢复平铺目录列表。
    pub fn exit_tree(&mut self) -> std::io::Result<()> {
        self.tree = None;

        let cfg = Config::default();
        let _ = self.refresh(cfg);
        Ok(())
    }

    /// 树视图守卫（M13-7 只读边界）：树模式下拒绝写操作/导航操作。
    pub fn in_tree(&self) -> bool {
        self.tree.is_some()
    }

    /// M17 SRCH-1：进入搜索结果虚拟目录——items/entries 平行表，
    /// entries 的 name 为显示串（find=全路径；grep=路径:行号: 内容；
    /// M24-8 compare=前缀标记 + 文件名，size 透传到属性列）。
    pub fn enter_results(
        &mut self,
        kind: crate::search::SearchKind,
        query: String,
        root: PathBuf,
        items: Vec<crate::search::ResultItem>,
        truncated: bool,
    ) {
        self.entries = items
            .iter()
            .map(|item| {
                // 显示层统一 /（AGENTS §7；Windows display 为反斜杠）。
                let shown = item.path.display().to_string().replace('\\', "/");
                let name = if kind == crate::search::SearchKind::RenamePreview {
                    // M28-2：预览行——新名（text）为普通名时显示 "旧 → 新"；
                    // 跳过原因（（…）形态）时显示 "旧 （原因）"。
                    let old_name = item
                        .path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    if item.text.starts_with('（') {
                        format!("{old_name} {}", item.text)
                    } else {
                        format!("{old_name} → {}", item.text)
                    }
                } else if kind == crate::search::SearchKind::Compare {
                    let file = item
                        .path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    format!("{} {}", item.text, file)
                } else {
                    match item.line {
                        Some(line) => format!("{}:{}: {}", shown, line, item.text),
                        None => shown,
                    }
                };
                FileItem {
                    icon: crate::icons::icon_for(&item.path, crate::icons::IconTheme::Dark),
                    name,
                    is_dir: false,
                    is_link: false,
                    is_exec: false,
                    size: item.size,
                    perm: String::new(),
                    mtime: 0,
                }
            })
            .collect();
        self.results = Some(crate::search::SearchResults {
            kind,
            query,
            root,
            truncated,
            items,
        });
        self.cursor = 0;
        self.scroll = 0;
        self.on_parent_row = false;
        self.tree = None;
    }

    /// M17 SRCH-1：退出结果视图——恢复原目录列表。
    pub fn exit_results(&mut self, config: Config) {
        self.results = None;
        self.pending_rename = None;
        let _ = self.refresh(config);
    }

    /// IMGUX：S1 焦点栏当前本地物理目录的图片序列（保持 entries 现有排序/过滤）。
    pub(crate) fn focused_image_sequence(&self) -> Vec<PathBuf> {
        if self.results.is_some() {
            return Vec::new();
        }
        let (base, entries) = match self.focus {
            Focus::Right => (&self.right.location, &self.right.entries),
            Focus::Left => (&self.location, &self.entries),
        };
        let Location::Physical(root) = base else {
            return Vec::new();
        };
        entries
            .iter()
            .filter(|e| !e.is_dir && crate::image::is_image_file(Path::new(&e.name)))
            .map(|e| root.join(&e.name))
            .collect()
    }

    /// IMGUX：图片在 S1 图片序列中的 (1-based 位置, 总数)。
    pub(crate) fn image_sequence_position(&self, path: &Path) -> Option<(usize, usize)> {
        let seq = self.focused_image_sequence();
        let idx = seq.iter().position(|p| p == path)?;
        Some((idx + 1, seq.len()))
    }

    /// IMGUX：把焦点栏光标同步到指定物理文件路径（网格/图片序列切换共用）。
    pub(crate) fn select_focused_path(&mut self, path: &Path) -> bool {
        if self.results.is_some() {
            return false;
        }
        let (base, entries, cursor, on_parent) = match self.focus {
            Focus::Right => (
                &self.right.location,
                &self.right.entries,
                &mut self.right.cursor,
                &mut self.right.on_parent_row,
            ),
            Focus::Left => (
                &self.location,
                &self.entries,
                &mut self.cursor,
                &mut self.on_parent_row,
            ),
        };
        let Location::Physical(root) = base else {
            return false;
        };
        if let Some(idx) = entries.iter().position(|e| root.join(&e.name) == path) {
            *cursor = idx;
            *on_parent = false;
            return true;
        }
        false
    }

    /// M17 SRCH：结果虚拟目录守卫（只读边界）。
    pub fn in_results(&self) -> bool {
        self.results.is_some()
    }
    /// M38-1：find/grep 结果视图可操作（Delete/Yank/Rename 映射真实
    /// 路径）；compare/rename-preview 保持只读。
    pub fn results_actions_enabled(&self) -> bool {
        self.results
            .as_ref()
            .map(|r| {
                matches!(
                    r.kind,
                    crate::search::SearchKind::Find | crate::search::SearchKind::Grep
                )
            })
            .unwrap_or(false)
    }

    /// M17 SRCH：预览/操作的目标文件路径——结果模式取命中项，
    /// 物理视图取 base.join(name)；归档视图 None（预览未接入）；
    /// 远端视图 None（预览经 RemoteFs read 的链路在 M20 后接入）。
    /// M52-1：恒取焦点栏光标文件（`:view` 对侧预览语义）；frecency 预览走显式路径。
    pub fn preview_path(&self) -> Option<PathBuf> {
        if let Some(r) = &self.results {
            return r.items.get(self.cursor).map(|i| i.path.clone());
        }
        let (base, entries, cursor) = match self.focus {
            Focus::Right => (
                &self.right.location,
                &self.right.entries,
                &self.right.cursor,
            ),
            Focus::Left => (&self.location, &self.entries, &self.cursor),
        };
        match base {
            Location::Physical(p) => entries.get(*cursor).map(|i| p.join(&i.name)),
            Location::Archive { .. } | Location::Remote { .. } => None,
        }
    }

    /// M17 SRCH-1：定位当前命中文件——退出结果视图 + 导航到其父目录
    /// + 光标停在该文件（navigate_to 入历史）。
    pub fn locate_result(&mut self, config: Config) -> std::io::Result<()> {
        let Some(path) = self.result_path_at(self.cursor) else {
            return Ok(());
        };
        let parent = path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.results = None;
        self.pending_rename = None;
        self.navigate_to(Location::Physical(parent), config)?;
        if let Some(idx) = self.entries.iter().position(|i| i.name == name) {
            self.cursor = idx;
        }
        Ok(())
    }

    /// M17 SRCH：结果条目的文件路径。
    pub fn result_path_at(&self, cursor: usize) -> Option<PathBuf> {
        self.results
            .as_ref()?
            .items
            .get(cursor)
            .map(|i| i.path.clone())
    }

    /// 进入光标选中的条目（M1-2 目录；M7-4 归档虚拟目录）。
    /// `l`/`Enter`。目录重读即刷新；读取失败时返回 Err 且不产生副作用
    /// （错误经 M6-1 提示进状态栏）。普通文件 no-op（打开走 M11 opener）。
    pub fn enter_selected(&mut self, config: Config) -> std::io::Result<()> {
        let Some(item) = self.entries.get(self.cursor) else {
            return Ok(());
        };
        let name = item.name.clone();
        let is_dir = item.is_dir;
        match self.location.clone() {
            // M19-2：远端导航由 app 层会话驱动（remote_navigate）。
            Location::Remote { .. } => Ok(()),
            Location::Physical(base) => {
                let target = base.join(&name);
                if is_dir {
                    let target = Location::Physical(target);
                    // M46-1/M46-4：重返已记忆位置时保留还原的光标；只有首次
                    // 进入（无记忆）才落 `..` 行（FEAT-2）。旧实现无条件置
                    // true，视觉上高亮 `..` 覆盖了还原值。
                    let had_memory = self.cursor_memory.contains_key(&target);
                    self.navigate_to(target, config)?;
                    self.on_parent_row = if had_memory {
                        false
                    } else {
                        self.has_parent_row()
                    };
                    return Ok(());
                }
                // FILE-OPEN：归档 VFS 仅对显式归档格式生效。
                if crate::archive::is_vfs_archive(&name) {
                    let target = Location::Archive {
                        host: target,
                        inner: PathBuf::new(),
                    };
                    let had_memory = self.cursor_memory.contains_key(&target);
                    self.navigate_to(target, config)?;
                    self.on_parent_row = if had_memory {
                        false
                    } else {
                        self.has_parent_row()
                    };
                    return Ok(());
                }
                // 普通文件：由调用方（handle_key M11-7）决定是否调用系统 opener。
                Ok(())
            }
            Location::Archive { host, inner } => {
                if !is_dir {
                    return Ok(()); // 归档内文件：只读，打开在 M11 接入
                }
                let inner_str = inner.to_string_lossy().into_owned();
                let new_inner = if inner_str.is_empty() {
                    name
                } else {
                    format!("{inner_str}/{name}")
                };
                let target = Location::Archive {
                    host,
                    inner: PathBuf::from(crate::archive::normalize_inner(&new_inner)),
                };
                let had_memory = self.cursor_memory.contains_key(&target);
                self.navigate_to(target, config)?;
                self.on_parent_row = if had_memory {
                    false
                } else {
                    self.has_parent_row()
                };
                Ok(())
            }
        }
    }

    /// 返回父目录（M1-2，`h`）。
    /// 物理目录：已在文件系统根时为 no-op（ACCEPTANCE §3）。
    /// 归档内（M7-4）：上一层虚拟目录；归档根处返回宿主目录。
    /// M19-2：远端视图的 h 由 app 层 remote_up 驱动，此处 no-op。
    /// 读取失败时返回 Err 且不产生副作用（提示经 M6-1 进状态栏）。
    /// 返回父目录（h；M21-F4 返回后光标定位在来源条目上——子目录返回落在
    /// 该目录条目，归档根返回物理目录落在归档文件条目）。
    pub fn return_parent(&mut self, config: Config) -> std::io::Result<()> {
        match self.location.clone() {
            Location::Remote { .. } => Ok(()),
            Location::Archive { host, inner } => {
                let inner_str = inner.to_string_lossy().into_owned();
                if inner_str.is_empty() {
                    // 归档根：`h` 返回归档文件所在的物理目录（host 的父目录），
                    // 光标落在归档文件条目上（M21-F4）。
                    let leaf = host.file_name().map(|n| n.to_string_lossy().into_owned());
                    let host_dir = host.parent().unwrap_or(host.as_path()).to_path_buf();
                    self.navigate_to(Location::Physical(host_dir), config)?;
                    if let Some(name) = leaf
                        && let Some(idx) = locate_entry(&self.entries, &name)
                    {
                        self.cursor = idx;
                    }
                    return Ok(());
                }
                // 归档内：上一层虚拟目录（parent 为空串 = 归档根，仍留在归档内），
                // 光标落在来源虚拟目录条目上（M21-F4）。
                let (parent, leaf) = match inner_str.rsplit_once('/') {
                    Some((p, leaf)) => (crate::archive::normalize_inner(p), leaf.to_owned()),
                    None => (String::new(), inner_str.clone()),
                };
                self.navigate_to(
                    Location::Archive {
                        host,
                        inner: PathBuf::from(parent),
                    },
                    config,
                )?;
                if let Some(idx) = locate_entry(&self.entries, &leaf) {
                    self.cursor = idx;
                }
                Ok(())
            }
            Location::Physical(base) => {
                let Some(parent) = base.parent() else {
                    return Ok(());
                };
                if parent == base {
                    return Ok(());
                }
                // M21-F4：返回后光标落在来源目录条目上。
                let leaf = base.file_name().map(|n| n.to_string_lossy().into_owned());
                self.navigate_to(Location::Physical(parent.to_path_buf()), config)?;
                if let Some(name) = leaf
                    && let Some(idx) = locate_entry(&self.entries, &name)
                {
                    self.cursor = idx;
                }
                Ok(())
            }
        }
    }
}

/// M21-F4：在条目列表中定位名称对应的索引（渲染层的 `/` 后缀不进 name，
/// 直接按原名匹配；条目被隐藏/过滤时返回 None，调用方回落 cursor 0）。
fn locate_entry(entries: &[FileItem], name: &str) -> Option<usize> {
    entries.iter().position(|i| i.name == name)
}

/// FEAT-1/M41-4：列表视口偏移——保证光标可见（offset ≤ cursor <
/// offset+height）。渲染（ListState.with_offset）与鼠标命中测试共用同一
/// 推导，避免偏差。
/// M41-4 修复：**有状态**——光标在既有窗口 [prev, prev+height) 内时保持
/// prev（列表不动、高亮上移）；越出上界光标贴顶、越出下界光标贴底。prev
/// 取 `Tab.scroll` / `Pane.scroll`（每帧 `sync_viewport_scroll` 落盘）；
/// 原无状态推导每帧由 cursor 重算，会把光标钉在视口底行。
pub(crate) fn list_offset_sticky(cursor: usize, height: usize, prev: usize) -> usize {
    if height == 0 {
        return 0;
    }
    if cursor >= prev && cursor < prev + height {
        prev
    } else if cursor < prev {
        cursor
    } else {
        cursor + 1 - height
    }
}

/// 列出归档虚拟目录条目（M7-4 / ARCHIVE-META）：`ArchiveEntry` → `FileItem`
/// （名字取叶子段；mtime/perm/unix_mode 由归档元数据填充，缺失时降级为空）。
fn load_archive_entries(host: &Path, inner: &str) -> std::io::Result<Vec<FileItem>> {
    let fs = crate::archive::open_dispatch(host)?;
    let entries = fs.list(&crate::archive::normalize_inner(inner))?;
    Ok(entries
        .into_iter()
        .map(|e| {
            let name = e
                .path
                .rsplit_once('/')
                .map(|(_, l)| l.to_owned())
                .unwrap_or(e.path.clone());
            // 归档内路径为虚拟路径：icon 按叶子名/目录推断。
            let icon_path = if e.is_dir {
                format!("/{}/", name)
            } else {
                format!("/{name}")
            };
            let icon = crate::icons::icon_for_active(Path::new(&icon_path));
            // ARCHIVE-META：执行位优先用归档记录的 unix_mode（x 位）；
            // 无 unix_mode（如 Windows zip）时回退扩展名近似（M21-F1）。
            let is_exec = if e.is_dir {
                false
            } else if let Some(mode) = e.unix_mode {
                mode & 0o111 != 0
            } else {
                is_exec_name(&name)
            };
            // ARCHIVE-META：perm 显示归档记录的 Unix 权限（若有）。
            let perm = e.unix_mode.map(unix_mode_to_rwx).unwrap_or_default();
            FileItem {
                icon,
                name,
                is_dir: e.is_dir,
                is_link: false,
                is_exec,
                size: e.size,
                perm,
                mtime: e.mtime.unwrap_or(0),
            }
        })
        .collect())
}

/// ARCHIVE-META：Unix mode 低 12 位 → 10 位 rwx 串（对齐 ls -l 观感）。
/// 仅取 user/group/other 的 rwx（忽略 setuid/setgid/sticky，归档视图不强调）。
fn unix_mode_to_rwx(mode: u32) -> String {
    const RWX: [&str; 8] = ["---", "--x", "-w-", "-wx", "r--", "r-x", "rw-", "rwx"];
    let mut s = String::with_capacity(9);
    for shift in [6, 3, 0] {
        s.push_str(RWX[((mode >> shift) & 0o7) as usize]);
    }
    s
}

/// 智能大小写匹配（M4-1）：查询含大写字母时区分大小写，否则不区分（vim/vifm smartcase）。
/// 环绕查找切片级实现（M34-3 抽出）：大小写不敏感子串；`start` 为起始
/// 扫描索引。`Tab::find_match`（左 pane）与右 pane 搜索共用。
pub(crate) fn find_match_in(
    entries: &[FileItem],
    query: &str,
    start: usize,
    forward: bool,
) -> Option<usize> {
    if entries.is_empty() || query.is_empty() {
        return None;
    }
    let len = entries.len();
    for i in 0..len {
        let idx = if forward {
            (start + i) % len
        } else {
            (start + len - i % len) % len
        };
        if query_matches(&entries[idx].name, query) {
            return Some(idx);
        }
    }
    None
}

fn query_matches(name: &str, query: &str) -> bool {
    if query.chars().any(char::is_uppercase) {
        name.contains(query)
    } else {
        name.to_lowercase().contains(query)
    }
}

/// `name` 中查询子串的字节区间（FIX-1 渲染高亮用；smart-case 同 M4-1）。
/// 查询为空返回 `None`；不区分大小写匹配若改变字节布局（非常规 Unicode
/// 大小写映射）则放弃高亮，返回 `None`（匹配判定仍以 `query_matches` 为准）。
pub fn match_range(name: &str, query: &str) -> Option<(usize, usize)> {
    if query.is_empty() {
        return None;
    }
    if query.chars().any(char::is_uppercase) {
        return name.find(query).map(|pos| (pos, pos + query.len()));
    }
    let lower_name = name.to_lowercase();
    let lower_query = query.to_lowercase();
    let pos = lower_name.find(&lower_query)?;
    (lower_name.len() == name.len()).then_some((pos, pos + lower_query.len()))
}

/// FIX-CURSEARCH-OCC / FIX-LONG-LINE-PERF-1：一行内所有匹配出现次数的 byte range
/// （smart-case 同源）。单次 lowercasing + 一次 `match_indices` 扫描，
/// 避免超大单行多匹配时每次命中都对剩余整行重复分配小写副本。
pub(crate) fn line_match_ranges(line: &str, query: &str) -> Vec<(usize, usize)> {
    if query.is_empty() {
        return Vec::new();
    }
    if query.chars().any(char::is_uppercase) {
        return line
            .match_indices(query)
            .map(|(s, m)| (s, s + m.len()))
            .collect();
    }
    let lower_query = query.to_lowercase();
    let lower = line.to_lowercase();
    if lower.len() == line.len() {
        return lower
            .match_indices(&lower_query)
            .map(|(s, m)| (s, s + m.len()))
            .collect();
    }
    // 非等长 Unicode 大小写映射：回退逐段扫描保持 byte range 与原行对齐。
    let mut out = Vec::new();
    let mut offset = 0usize;
    while offset < line.len() {
        let Some((s, e)) = match_range(&line[offset..], query) else {
            break;
        };
        let start = offset + s;
        let end = offset + e;
        out.push((start, end));
        offset = end.max(start + 1).min(line.len());
    }
    out
}

/// FIX-CURSEARCH-OCC / FIX-LONG-LINE-PERF-1：从 `base` 行号起计算匹配出现列表
/// `(全局行号, byte_start, byte_end)`，供仅扫描可见行窗口使用。
pub(crate) fn all_match_occurrences_with_base(
    lines: &[String],
    query: &str,
    base: usize,
) -> Vec<(usize, usize, usize)> {
    let mut out = Vec::new();
    for (line_idx, line) in lines.iter().enumerate() {
        for (s, e) in line_match_ranges(line, query) {
            out.push((base + line_idx, s, e));
        }
    }
    out
}

/// 全部行的匹配出现列表 `(行号, byte_start, byte_end)`。
pub(crate) fn all_match_occurrences(lines: &[String], query: &str) -> Vec<(usize, usize, usize)> {
    all_match_occurrences_with_base(lines, query, 0)
}

/// 简单 glob 匹配（M4-2）：支持 `*`（任意序列）与 `?`（单字符），不区分大小写。
pub(crate) fn glob_match(pattern: &str, name: &str) -> bool {
    let p: Vec<char> = pattern.chars().flat_map(char::to_lowercase).collect();
    let s: Vec<char> = name.chars().flat_map(char::to_lowercase).collect();
    fn m(p: &[char], s: &[char]) -> bool {
        if p.is_empty() {
            return s.is_empty();
        }
        match p[0] {
            '*' => (0..=s.len()).any(|i| m(&p[1..], &s[i..])),
            '?' => !s.is_empty() && m(&p[1..], &s[1..]),
            c => !s.is_empty() && s[0] == c && m(&p[1..], &s[1..]),
        }
    }
    m(&p, &s)
}

/// `=` 过滤匹配（M21-E7）：含通配符（`*`/`?`）按 glob；无通配符时隐式
/// `*模式*`（vifm 语义：`src` 等效 `*src*`）。大小写不敏感。
/// FILTER-ZDZF：先按类型过滤（目录/文件），再交给 `=` glob 过滤。
pub fn apply_type_filter_to(entries: &mut Vec<FileItem>, tf: TypeFilter) {
    match tf {
        TypeFilter::All => {}
        TypeFilter::DirsOnly => entries.retain(|item| item.is_dir),
        TypeFilter::FilesOnly => entries.retain(|item| !item.is_dir),
    }
}

pub fn filter_matches(pattern: &str, name: &str) -> bool {
    if pattern.contains('*') || pattern.contains('?') {
        glob_match(pattern, name)
    } else {
        let p: String = pattern.chars().flat_map(char::to_lowercase).collect();
        let s: String = name.chars().flat_map(char::to_lowercase).collect();
        s.contains(&p)
    }
}

/// 读取并排序目录条目：按配置决定隐藏文件与排序（M5-2）。
pub fn load_entries(dir: &Path, config: &Config) -> std::io::Result<Vec<FileItem>> {
    // LARGE-DIR-3：目录加载（read_dir + 图标嗅探 + 排序）整体计时；
    // disabled 时 Span::new 返回 None、零开销。
    let _dir_load_span = crate::perf_log::Span::new("dir_load");
    // LARGE-DIR-2：10k 目录每条目都调 active_theme()（RwLock 读 + 环境判断），
    // 提前取一次（IconTheme 为 Copy）；容量预分配减少 realloc。
    let theme = crate::icons::active_theme();
    let mut deferred_icons = 0usize;
    let mut items = Vec::with_capacity(1024);
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let ft = entry.file_type()?;
        let is_link = ft.is_symlink();
        // M27-1：符号链接跟随目标判定目录（file_type/DirEntry::metadata 均
        // 是 lstat 语义、不穿越链接——link-to-dir 会误判为文件，M27-3 验证
        // 修正为 path 版 std::fs::metadata 穿越）——`l`/Enter 进入目标目录
        // 而非误开系统程序；断链（目标不存在）回退链接自身语义
        // （is_dir=false，列表不失败）。
        let is_dir = if is_link {
            std::fs::metadata(entry.path())
                .map(|m| m.is_dir())
                .unwrap_or(false)
        } else {
            ft.is_dir()
        };
        let name = entry.file_name().to_string_lossy().into_owned();
        // show_hidden = false 时跳过 `.` 开头的隐藏条目。
        if !config.show_hidden && name.starts_with('.') {
            continue;
        }
        // 跟随目标取元数据（path 版穿越链接）；断链回退链接自身
        // （列表加载不受断链影响）。
        // M92-2：lazy_attrs 时首屏跳过逐条 metadata（10k+ 目录的主要开销），
        // size/mtime/perm 由可见区按需补齐；测试态保持完整元数据语义。
        let (size, perm, mtime, is_exec) = if config.ui.lazy_attrs && !cfg!(test) {
            (0u64, String::new(), 0u64, false)
        } else {
            let meta = std::fs::metadata(entry.path())
                .or_else(|_| std::fs::symlink_metadata(entry.path()))?;
            let size = meta.len();
            let perm = perm_string(&meta);
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let is_exec = !is_dir && is_executable(&meta, &name);
            (size, perm, mtime, is_exec)
        };
        // M45-2b：类型感知图标——devicons 默认 `*` 时按可执行/文本/二进制推断，
        // jar/deb 给专用图标（替代无后缀 `*`）。
        // LARGE-DIR-4：lazy_attrs（默认）下无扩展名文件不在加载期嗅探，
        // 由 fill_visible_attrs 在可见行按需解析，避免 10k 次 open + 读 4KB。
        let path = entry.path();
        let icon =
            if config.ui.lazy_attrs && crate::icons::needs_deferred_sniff(&name, is_dir, is_exec) {
                deferred_icons += 1;
                crate::icons::icon_for_entry_deferred(&path, is_exec, theme)
            } else {
                crate::icons::icon_for_entry(&path, is_exec, theme)
            };
        items.push(FileItem {
            icon,
            name,
            is_dir,
            is_link,
            is_exec,
            size,
            perm,
            mtime,
        });
    }
    // LARGE-DIR-2：ignore_case_sort（默认 true）原先在每次比较里都对两个
    // 名字 `to_lowercase()`（O(n log n) 次分配）；`sort_by_cached_key` 每元素
    // 只算一次键（O(n)），保持 dirs-first / 大小写不敏感 / 稳定排序语义。
    let _sort_span = crate::perf_log::Span::new("dir_sort");
    if config.ignore_case_sort {
        items.sort_by_cached_key(|item| {
            (
                if config.sort_dirs_first {
                    !item.is_dir
                } else {
                    false
                },
                item.name.to_lowercase(),
            )
        });
    } else {
        items.sort_by(|a, b| {
            let dir_cmp = if config.sort_dirs_first {
                b.is_dir.cmp(&a.is_dir)
            } else {
                std::cmp::Ordering::Equal
            };
            dir_cmp.then_with(|| a.name.cmp(&b.name))
        });
    }
    crate::perf_log::record("icon_deferred", || format!("\"count\":{deferred_icons}"));
    Ok(items)
}

/// M118-11：八进制权限串（如 `644`）转 `rw-r--r--` 形式；非 3 位输入
/// 原样返回（Windows 的 `ro`/`rw` 等）。
pub(crate) fn rwx_string(perm: &str) -> String {
    let digits: Vec<u8> = perm.bytes().filter(|b| b.is_ascii_digit()).collect();
    if digits.len() != 3 {
        return perm.to_owned();
    }
    let mut out = String::with_capacity(9);
    for (i, d) in digits.iter().enumerate() {
        let v = d - b'0';
        out.push(if v & 4 != 0 { 'r' } else { '-' });
        out.push(if v & 2 != 0 { 'w' } else { '-' });
        // 执行位在目录语义上仍是 x；保持与 chmod 一致的原始位。
        out.push(if v & 1 != 0 { 'x' } else { '-' });
        let _ = i;
    }
    out
}

/// M118-11：状态栏所有者名。Unix 读一次 `/etc/passwd` 建 uid→name 缓存；
/// 其它平台或查不到时回退 uid 数字/空串。
#[cfg(unix)]
pub(crate) fn owner_name(path: &std::path::Path) -> String {
    use std::os::unix::fs::MetadataExt;
    static CACHE: std::sync::OnceLock<std::collections::HashMap<u32, String>> =
        std::sync::OnceLock::new();
    let uid = match std::fs::metadata(path) {
        Ok(m) => m.uid(),
        Err(_) => return String::new(),
    };
    let map = CACHE.get_or_init(|| {
        let mut map = std::collections::HashMap::new();
        if let Ok(text) = std::fs::read_to_string("/etc/passwd") {
            for line in text.lines() {
                let mut parts = line.split(':');
                let (Some(name), Some(_pw), Some(uid)) = (parts.next(), parts.next(), parts.next())
                else {
                    continue;
                };
                if let Ok(uid) = uid.parse::<u32>() {
                    map.entry(uid).or_insert_with(|| name.to_owned());
                }
            }
        }
        map
    });
    map.get(&uid).cloned().unwrap_or_else(|| uid.to_string())
}

#[cfg(not(unix))]
pub(crate) fn owner_name(_path: &std::path::Path) -> String {
    String::new()
}

/// 权限摘要：unix 用 3 位八进制；Windows 仅区分只读。
#[cfg(unix)]
pub(crate) fn perm_string(meta: &std::fs::Metadata) -> String {
    use std::os::unix::fs::PermissionsExt;
    format!("{:03o}", meta.permissions().mode() & 0o777)
}

/// 权限摘要：Windows 仅区分只读。
#[cfg(windows)]
pub(crate) fn perm_string(meta: &std::fs::Metadata) -> String {
    if meta.permissions().readonly() {
        "ro".to_owned()
    } else {
        "rw".to_owned()
    }
}

/// 字节数格式化：`B` / `KiB` / `MiB` / `GiB`（1 位小数）。
pub(crate) fn format_size(size: u64) -> String {
    // M118-1：统一为紧凑的 K/M/G（1024 基，对齐 `ls -lh` 观感）——小于 10
    // 保留一位小数，否则取整，避免列表/弹窗被宽单位挤占列宽。
    const KIB: f64 = 1024.0;
    fn scaled(v: f64, unit: char) -> String {
        if v < 10.0 {
            format!("{v:.1}{unit}")
        } else {
            format!("{v:.0}{unit}")
        }
    }
    let s = size as f64;
    if size < 1024 {
        format!("{size}B")
    } else if size < 1024_u64.pow(2) {
        scaled(s / KIB, 'K')
    } else if size < 1024_u64.pow(3) {
        scaled(s / KIB / KIB, 'M')
    } else {
        scaled(s / KIB / KIB / KIB, 'G')
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Ordering;
    use std::fs;

    #[test]
    fn m832_viewer_goto_end_lands_on_last_screen() {
        // M83-2：G 定位末屏（总行数 - 视口高度），不是把末行置顶。
        let tmp = tempfile::TempDir::new().unwrap();
        let mut tab = Tab::from_physical(tmp.path(), Config::default()).unwrap();
        tab.viewer = Some(ViewerState {
            scroll: 0,
            line_count: 100,
            total_lines: 100,
            query: None,
            match_line: 0,
            hex: false,
            page: 0,
            path: None,

            g_pending: None,
            z_pending: false,
            zoom: false,
            visual: None,
            y_pending: false,
        });
        tab.viewer_goto(false, 10);
        assert_eq!(tab.viewer.as_ref().unwrap().scroll, 90);
        tab.viewer_goto(true, 10);
        assert_eq!(tab.viewer.as_ref().unwrap().scroll, 0);
    }

    #[test]
    fn m40_3_natural_cmp_total_order_regression() {
        // M40-3 proptest 抓到的真实缺陷回归：原逐字符实现的 Equal 非传递
        // （"1a" == "a" 但 "1a" < "2" < "a"）→ std sort panic。分块实现下
        // "1a" < "2"（数字段 < 文本段）且 "1a" < "a"，全序成立。
        // 精确触发序列（std sort 抽样输入）：
        let v = vec![
            "a", "0", "a", "0a", "n", "800", "0g", "a", "000", "000", "0", "a", "0", "a", "a", "0",
            "1", "a", "0", "0", "0", "0", "a", "a", "0", "0", "0", "0", "0", "0", "a", "a", "a",
            "a",
        ];
        let mut sorted = v.clone();
        sorted.sort_by(|a, b| natural_cmp(a, b));
        let once = sorted.clone();
        sorted.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(once, sorted, "排序幂等（全序）");
        // 语义断言：数字段 < 文本段；"1a" 与 "a" 不再相等。
        assert_eq!(natural_cmp("1a", "2"), Ordering::Less);
        assert_eq!(natural_cmp("1a", "a"), Ordering::Less);
        assert_eq!(natural_cmp("a", "2"), Ordering::Greater);
        assert_eq!(natural_cmp("00", "0"), Ordering::Equal, "前导零等值保持");
        assert_eq!(natural_cmp("a0", "a"), Ordering::Greater, "后缀数字段");
    }

    #[test]
    fn m24_2_natural_sort_digit_aware() {
        // ACCEPTANCE §23 M24-2：1.txt < 2.txt < 10.txt（数字感知）。
        assert_eq!(natural_cmp("1.txt", "2.txt"), Ordering::Less);
        assert_eq!(natural_cmp("2.txt", "10.txt"), Ordering::Less);
        assert_eq!(natural_cmp("10.txt", "2.txt"), Ordering::Greater);
        assert_eq!(natural_cmp("1.5.txt", "2.txt"), Ordering::Less, "小数段");
        assert_eq!(natural_cmp("abc", "abd"), Ordering::Less, "纯字母");
        assert_eq!(natural_cmp("same", "same"), Ordering::Equal);
        // 前导零：01 == 1（数值相同，继续下一段）。
        assert_eq!(natural_cmp("file01.txt", "file1.txt"), Ordering::Equal);
        // 混合：字母段不同 → 字典序。
        assert_eq!(natural_cmp("a1", "b1"), Ordering::Less);
    }

    #[test]
    fn m24_2_natural_cmp_case_variant() {
        // ACCEPTANCE §23 M24-2：受 ignore_case_sort 影响——接线处按配置分流。
        // 默认（ignore_case_sort=true）：大小写不敏感。
        assert_eq!(natural_cmp("a.txt", "B.txt"), Ordering::Less);
        assert_eq!(natural_cmp("B.txt", "a.txt"), Ordering::Greater);
        // ignore_case_sort=false：字节序 B(66) < a(97)。
        assert_eq!(natural_cmp_case("B.txt", "a.txt"), Ordering::Less);
        assert_eq!(natural_cmp_case("a.txt", "B.txt"), Ordering::Greater);
        // 敏感变体数字感知不变。
        assert_eq!(natural_cmp_case("2.txt", "10.txt"), Ordering::Less);
        assert_eq!(
            natural_cmp_case("File02", "file10"),
            Ordering::Less,
            "F(70) < f(102) 且数值段 2 < 10"
        );
    }
    use std::path::PathBuf;
    use tempfile::TempDir;

    #[test]
    fn move_cursor_wrap_round_trips_ends() {
        // M13-4：j/k 环绕——尾行向下回首行、首行向上回尾行；非 ±1 回退钳制。
        let mut tab = Tab::from_physical(std::path::Path::new("."), Config::default()).unwrap();
        tab.entries = vec![
            FileItem {
                name: "a".to_owned(),
                ..make_item("a", false)
            },
            FileItem {
                name: "b".to_owned(),
                ..make_item("b", false)
            },
        ];
        tab.cursor = 1;
        tab.move_cursor_wrap(1);
        assert_eq!(tab.cursor, 0, "尾行向下环绕到首行");
        tab.move_cursor_wrap(-1);
        assert_eq!(tab.cursor, 1, "首行向上环绕到尾行");
        tab.move_cursor(5); // 钳制语义保持（半页等非环绕路径不受影响）
        assert_eq!(tab.cursor, 1);
    }

    #[test]
    fn find_first_char_wraps_and_respects_direction() {
        // M13-1：f/F 首字母搜索——环绕列表首尾；区分方向。
        let mut tab = Tab::from_physical(std::path::Path::new("."), Config::default()).unwrap();
        tab.entries = vec![
            FileItem {
                name: "alpha".to_owned(),
                ..make_item("alpha", true)
            },
            FileItem {
                name: "beta".to_owned(),
                ..make_item("beta", false)
            },
            FileItem {
                name: "Beta2".to_owned(),
                ..make_item("Beta2", false)
            },
        ];

        // f 'b' 正向：从 0 出发 → 1（beta）。
        assert_eq!(tab.find_first_char('b', 0, true), Some(1));
        // 区分大小写：'B' 正向 → 2（Beta2），跳过 beta。
        assert_eq!(tab.find_first_char('B', 0, true), Some(2));
        // 环绕：从 2 正向找 'a' → 0（alpha）。
        assert_eq!(tab.find_first_char('a', 2, true), Some(0));
        // F 反向：从 1 出发找 'a' → 0。
        assert_eq!(tab.find_first_char('a', 1, false), Some(0));
        // 无匹配。
        assert_eq!(tab.find_first_char('z', 0, true), None);
        // jump_first_char 更新状态并移动光标。
        assert!(tab.jump_first_char('b', true));
        assert_eq!(tab.cursor, 1);
        assert_eq!(tab.char_search, Some(('b', true)));
    }

    fn make_item(name: &str, is_dir: bool) -> FileItem {
        FileItem {
            icon: crate::icons::icon_for(std::path::Path::new(name), crate::icons::IconTheme::Dark),
            name: name.to_owned(),
            is_dir,
            is_link: false,
            is_exec: false,
            size: 0,
            perm: String::new(),
            mtime: 0,
        }
    }

    #[test]
    fn filetype_class_priority_and_extensions() {
        // M21-F1：分类优先级 目录 > 链接 > 可执行 > 归档 > 图片 > 视频 > 代码。
        assert_eq!(
            make_item("d", true).filetype_class(),
            FileTypeClass::Directory
        );

        let mut item = make_item("link", false);
        item.is_link = true;
        assert_eq!(item.filetype_class(), FileTypeClass::Symlink);

        let mut item = make_item("tool", false);
        item.is_exec = true;
        assert_eq!(item.filetype_class(), FileTypeClass::Executable);

        // 归档：支持虚拟浏览（zip/tar.gz）与不支持（7z）都按归档着色。
        assert_eq!(
            make_item("a.zip", false).filetype_class(),
            FileTypeClass::Archive
        );
        assert_eq!(
            make_item("a.tar.gz", false).filetype_class(),
            FileTypeClass::Archive
        );
        assert_eq!(
            make_item("a.7z", false).filetype_class(),
            FileTypeClass::Archive
        );
        assert_eq!(
            make_item("pic.PNG", false).filetype_class(),
            FileTypeClass::Image
        );
        assert_eq!(
            make_item("clip.mkv", false).filetype_class(),
            FileTypeClass::Video
        );
        assert_eq!(
            make_item("main.rs", false).filetype_class(),
            FileTypeClass::Code
        );
        assert_eq!(
            make_item("notes.txt", false).filetype_class(),
            FileTypeClass::Other
        );
    }

    #[test]
    fn ux_fix_1219_file_type_class_for_path_matches_directory_listing() {
        use crate::tab::FileTypeClass as C;
        assert_eq!(C::for_path("/a/b", true), C::Directory);
        assert_eq!(C::for_path("/a/run.exe", false), C::Executable);
        assert_eq!(C::for_path("/a/pic.PNG", false), C::Image);
        assert_eq!(C::for_path("/a/clip.mp4", false), C::Video);
        assert_eq!(C::for_path("/a/main.rs", false), C::Code);
        assert_eq!(C::for_path("/a/data.tar.gz", false), C::Archive);
        assert_eq!(C::for_path("/a/readme", false), C::Other);
    }

    #[test]
    fn is_exec_name_by_extension() {
        // M21-F1：扩展名近似可执行（Windows 本地/远端/归档内共用）。
        assert!(is_exec_name("tool.EXE"));
        assert!(is_exec_name("run.bat"));
        assert!(!is_exec_name("readme.md"));
        assert!(!is_exec_name("noext"));
    }

    #[test]
    fn format_mtime_shapes_local_and_zero() {
        // M21-F1：0 → "-"；正常值输出 `yyyy-mm-dd HH:mm:ss`（本地时区，
        // 期望值用 jiff 同源计算，跨时区可复现）。
        assert_eq!(format_mtime(0), "-");
        let expected = {
            let z = jiff::Timestamp::from_second(86_400)
                .unwrap()
                .to_zoned(jiff::tz::TimeZone::system());
            let (d, t) = (z.date(), z.time());
            format!(
                "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
                d.year(),
                d.month(),
                d.day(),
                t.hour(),
                t.minute(),
                t.second()
            )
        };
        assert_eq!(format_mtime(86_400), expected);
        assert_eq!(format_mtime(86_400).len(), 19);
    }

    #[test]
    fn archive_navigation_roundtrip() {
        // M7-4：l 进 zip 虚拟目录 → 进子目录 → h 逐层返回 → 根处 h 回宿主目录。
        let tmp = TempDir::new().unwrap();
        let zip_path = tmp.path().join("t.zip");
        crate::archive::make_test_zip(&zip_path);
        fs::write(tmp.path().join("host.txt"), "H").unwrap();
        let mut tab = Tab::from_physical(tmp.path(), Config::default()).unwrap();

        // 排序：host.txt(0) / t.zip(1)。
        tab.cursor = 1;
        tab.enter_selected(Config::default()).unwrap();
        eprintln!(
            "DBG loc={:?} names={:?}",
            tab.location,
            tab.entries
                .iter()
                .map(|i| (&i.name, i.is_dir))
                .collect::<Vec<_>>()
        );
        match &tab.location {
            Location::Archive { host, inner } => {
                assert_eq!(host, &zip_path);
                assert!(inner.as_os_str().is_empty(), "根 inner 为空");
            }
            other => panic!("expected Archive, got {other:?}"),
        }
        let names: Vec<&str> = tab.entries.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["deep", "readme.md", "src"]);

        // 进入 src/ 虚拟子目录。
        tab.cursor = 2;
        tab.enter_selected(Config::default()).unwrap();
        match &tab.location {
            Location::Archive { inner, .. } => {
                assert_eq!(inner, &PathBuf::from("src"))
            }
            other => panic!("expected Archive, got {other:?}"),
        }
        let names: Vec<&str> = tab.entries.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["main.rs"]);

        // h → 回归档根；h → 回宿主目录。
        tab.return_parent(Config::default()).unwrap();
        assert_eq!(
            tab.location,
            Location::Archive {
                host: zip_path.clone(),
                inner: PathBuf::new()
            }
        );
        tab.return_parent(Config::default()).unwrap();
        assert_eq!(tab.location, Location::Physical(tmp.path().to_path_buf()));
        assert!(tab.entries.iter().any(|i| i.name == "host.txt"));
    }

    #[test]
    fn corrupt_archive_enter_returns_error() {
        // M7-4：损坏归档进入返回 Err（M6-1 提示进状态栏），位置不变。
        let tmp = TempDir::new().unwrap();
        let p = tmp.path().join("bad.zip");
        fs::write(&p, b"PK junk bytes").unwrap();
        let mut tab = Tab::from_physical(tmp.path(), Config::default()).unwrap();
        tab.cursor = 0; // bad.zip
        assert!(tab.enter_selected(Config::default()).is_err());
        assert_eq!(tab.location, Location::Physical(tmp.path().to_path_buf()));
    }

    #[test]
    fn physical_display_is_path() {
        let loc = Location::Physical(PathBuf::from("C:/tmp"));
        assert_eq!(loc.display_path(), "C:/tmp");
    }

    #[test]
    fn m451a_abbreviate_home_display_only() {
        // M45-1a：HOME 下缩写 ~/…，组件边界精确，仅显示（不修改 Location）。
        let home = Path::new("/home/u");
        assert_eq!(
            super::abbreviate_home(Path::new("/home/u/Downloads"), Some(home)),
            "~/Downloads"
        );
        assert_eq!(
            super::abbreviate_home(Path::new("/home/u"), Some(home)),
            "~"
        );
        assert_eq!(
            super::abbreviate_home(Path::new("/home/u2/shx"), Some(home)),
            "/home/u2/shx",
            "不得把 /home/u2 误缩写"
        );
        assert_eq!(
            super::abbreviate_home(Path::new("/tmp/x"), Some(home)),
            "/tmp/x"
        );
        assert_eq!(
            super::abbreviate_home(Path::new("/home/u/x"), None),
            "/home/u/x",
            "无 HOME 时原样"
        );
        // 真实 Location 的 base_dir 不受缩写影响。
        let loc = Location::Physical(PathBuf::from("/home/u/Downloads"));
        assert_eq!(loc.base_dir(), Path::new("/home/u/Downloads"));
    }

    #[test]
    fn archive_display_uses_host_inner_form() {
        let loc = Location::Archive {
            host: PathBuf::from("host.zip"),
            inner: PathBuf::from("src/main"),
        };
        assert_eq!(loc.display_path(), "host.zip:/src/main");
    }

    /// LARGE-DIR-4：加载期不嗅探无扩展名文件图标（可见行再解析）。
    #[test]
    fn largedir4_load_entries_defers_icon_sniff() {
        let tmp = tempfile::TempDir::new().unwrap();
        std::fs::write(tmp.path().join("plainname"), "hello text").unwrap();
        let items = load_entries(tmp.path(), &Config::default()).unwrap();
        assert_eq!(items.len(), 1);
        let full = crate::icons::icon_for_entry(
            &tmp.path().join("plainname"),
            false,
            crate::icons::active_theme(),
        );
        assert_ne!(items[0].icon, full, "加载期应延后嗅探，不应得到完整图标");
    }

    #[test]
    fn from_physical_loads_sorted_entries() {
        let tmp = TempDir::new().unwrap();
        fs::create_dir(tmp.path().join("zdir")).unwrap();
        fs::write(tmp.path().join("apple.txt"), "").unwrap();

        let tab = Tab::from_physical(tmp.path(), Config::default()).unwrap();
        assert_eq!(tab.cursor, 0);
        assert!(tab.search.is_none());
        // M16 NAV-3：history 为完整轨迹（含当前视图），hist_pos 指向末尾。
        assert_eq!(tab.history.len(), 1);
        assert_eq!(tab.hist_pos, 0);
        assert_eq!(tab.location, Location::Physical(tmp.path().to_path_buf()));
        let names: Vec<&str> = tab.entries.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["zdir", "apple.txt"]);
    }

    #[test]
    fn move_cursor_clamps_at_bounds() {
        let tmp = TempDir::new().unwrap();
        for name in ["a", "b", "c"] {
            fs::write(tmp.path().join(name), "").unwrap();
        }
        let mut tab = Tab::from_physical(tmp.path(), Config::default()).unwrap();
        assert_eq!(tab.cursor, 0);
        tab.move_cursor(1);
        assert_eq!(tab.cursor, 1);
        tab.move_cursor(10);
        assert_eq!(tab.cursor, 2); // 末尾钳制
        tab.move_cursor(-10);
        assert_eq!(tab.cursor, 0); // 顶部钳制
        tab.move_cursor(-1);
        assert_eq!(tab.cursor, 0);
    }

    #[test]
    fn move_cursor_is_noop_on_empty_dir() {
        let tmp = TempDir::new().unwrap();
        let mut tab = Tab::from_physical(tmp.path(), Config::default()).unwrap();
        tab.move_cursor(1);
        tab.move_cursor(-1);
        assert_eq!(tab.cursor, 0);
    }

    #[test]
    fn query_matches_smart_case() {
        // 全小写查询：不区分大小写。
        assert!(query_matches("Beta2.txt", "beta"));
        assert!(query_matches("beta.txt", "beta"));
        // 含大写查询：区分大小写。
        assert!(query_matches("Beta2.txt", "Beta"));
        assert!(!query_matches("beta.txt", "Beta"));
        assert!(!query_matches("BETA.txt", "Beta"));
        // 子串语义保持。
        assert!(query_matches("report-2026.txt", "2026"));
    }

    #[test]
    fn format_size_units() {
        assert_eq!(format_size(0), "0B");
        assert_eq!(format_size(512), "512B");
        assert_eq!(format_size(2048), "2.0K");
        assert_eq!(format_size(12 * 1024), "12K");
        assert_eq!(format_size(1024 * 1024), "1.0M");
        assert_eq!(format_size(3 * 1024 * 1024 * 1024), "3.0G");
    }

    #[test]
    fn m118_rwx_string_and_owner() {
        assert_eq!(rwx_string("644"), "rw-r--r--");
        assert_eq!(rwx_string("755"), "rwxr-xr-x");
        assert_eq!(rwx_string("ro"), "ro");
    }

    #[test]
    fn entries_carry_size_and_perm() {
        let tmp = TempDir::new().unwrap();
        fs::write(tmp.path().join("hello.txt"), "hello").unwrap(); // 5 字节
        let tab = Tab::from_physical(tmp.path(), Config::default()).unwrap();
        let f = &tab.entries[0];
        assert_eq!(f.name, "hello.txt");
        assert_eq!(f.size, 5);
        // perm 只需与同一元数据的 perm_string 一致；Unix 八进制随 umask
        // 变化（022→644、002→664），不能硬编码。
        let meta = fs::metadata(tmp.path().join("hello.txt")).unwrap();
        assert_eq!(f.perm, perm_string(&meta));
    }

    #[test]
    fn enter_selected_navigates_and_records_history() {
        let tmp = TempDir::new().unwrap();
        fs::create_dir(tmp.path().join("sub")).unwrap();
        fs::write(tmp.path().join("sub").join("inner.txt"), "").unwrap();
        fs::write(tmp.path().join("file.txt"), "").unwrap();
        let mut tab = Tab::from_physical(tmp.path(), Config::default()).unwrap();

        // 排序后 "sub/" 在第 0 位（目录优先）。
        tab.enter_selected(Config::default()).unwrap();
        assert_eq!(tab.location, Location::Physical(tmp.path().join("sub")));
        let names: Vec<&str> = tab.entries.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["inner.txt"]);
        assert_eq!(tab.cursor, 0);
        // M16 NAV-3：完整轨迹 [tmp, sub]，pos 指向当前（sub）。
        assert_eq!(
            tab.history,
            vec![
                Location::Physical(tmp.path().to_path_buf()),
                Location::Physical(tmp.path().join("sub")),
            ]
        );
        assert_eq!(tab.hist_pos, 1);
    }

    #[test]
    fn enter_selected_ignores_files_and_missing_dirs() {
        let tmp = TempDir::new().unwrap();
        fs::write(tmp.path().join("file.txt"), "").unwrap();
        fs::create_dir(tmp.path().join("gone")).unwrap();
        let mut tab = Tab::from_physical(tmp.path(), Config::default()).unwrap();

        // 光标落在文件上：no-op。
        tab.cursor = 1; // "file.txt"（"gone" 为目录在前）
        tab.enter_selected(Config::default()).unwrap();
        assert_eq!(tab.location, Location::Physical(tmp.path().to_path_buf()));
        assert_eq!(tab.history.len(), 1);

        // 目录在加载后被删除：读取失败返回 Err，不导航（M6-1 错误提示接入）。
        fs::remove_dir(tmp.path().join("gone")).unwrap();
        tab.cursor = 0;
        assert!(tab.enter_selected(Config::default()).is_err());
        assert_eq!(tab.location, Location::Physical(tmp.path().to_path_buf()));
        assert_eq!(tab.history.len(), 1, "失败无副作用");
    }

    #[test]
    fn m453e_cursor_restored_on_h_l_roundtrip() {
        // M45-3e：在子目录移动光标 → h 回父 → l 重返，光标还原到离开时的位置。
        let tmp = TempDir::new().unwrap();
        let child = tmp.path().join("child");
        fs::create_dir(&child).unwrap();
        for i in 0..4 {
            fs::write(child.join(format!("f{i}.txt")), "").unwrap();
        }
        fs::write(tmp.path().join("sibling.txt"), "").unwrap();
        let cfg = Config::default();
        let mut tab = Tab::from_physical(tmp.path(), cfg.clone()).unwrap();

        // 进入 child（首次 → cursor 0）。
        let child_idx = tab.entries.iter().position(|e| e.name == "child").unwrap();
        tab.cursor = child_idx;
        tab.enter_selected(cfg.clone()).unwrap();
        assert_eq!(tab.location, Location::Physical(child.clone()));
        assert_eq!(tab.cursor, 0, "首次进入落 0");
        assert!(tab.on_parent_row, "首次进入无记忆 → 落 `..` 行（FEAT-2）");
        assert!(
            !tab.cursor_memory
                .contains_key(&Location::Physical(child.clone()))
        );

        // 在 child 内移动光标到 2。
        tab.cursor = 2;
        // h 回父（记忆 child=2；父目录光标按 M21-F4 落在 child 条目）。
        tab.return_parent(cfg.clone()).unwrap();
        assert_eq!(tab.location, Location::Physical(tmp.path().to_path_buf()));
        assert_eq!(tab.cursor_memory[&Location::Physical(child.clone())], 2);

        // l 重返 child → 还原 2。
        let child_idx = tab.entries.iter().position(|e| e.name == "child").unwrap();
        tab.cursor = child_idx;
        tab.enter_selected(cfg.clone()).unwrap();
        assert_eq!(tab.cursor, 2, "h→l 往返还原光标");
        assert!(
            !tab.on_parent_row,
            "M46-4：h→l 往返后不得高亮 `..` 覆盖还原的光标"
        );
    }

    #[test]
    fn m456c_pane_enters_archive_virtual_dir_and_returns() {
        // M45-6c：右 pane 归档文件 `l`/Enter 进入虚拟目录；h 上溯；文件 no-op。
        let tmp = TempDir::new().unwrap();
        let zip_path = tmp.path().join("bundle.zip");
        crate::archive::make_test_zip(&zip_path);
        fs::write(tmp.path().join("plain.txt"), "x").unwrap();
        let cfg = Config::default();
        let mut pane = Pane::from_physical(tmp.path(), cfg.clone()).unwrap();

        let zip_idx = pane
            .entries
            .iter()
            .position(|e| e.name == "bundle.zip")
            .unwrap();
        pane.cursor = zip_idx;
        pane.enter_selected(cfg.clone()).unwrap();
        assert_eq!(
            pane.location,
            Location::Archive {
                host: zip_path.clone(),
                inner: PathBuf::new()
            },
            "进入归档虚拟根"
        );
        let names: Vec<&str> = pane.entries.iter().map(|e| e.name.as_str()).collect();
        assert!(
            names.contains(&"readme.md") && names.contains(&"src"),
            "{names:?}"
        );

        // 归档内虚拟目录继续进入。
        let src_idx = pane.entries.iter().position(|e| e.name == "src").unwrap();
        pane.cursor = src_idx;
        pane.enter_selected(cfg.clone()).unwrap();
        assert_eq!(
            pane.location,
            Location::Archive {
                host: zip_path.clone(),
                inner: PathBuf::from("src")
            }
        );
        assert!(pane.entries.iter().any(|e| e.name == "main.rs"));

        // h 上溯回归档根。
        pane.return_parent(cfg.clone()).unwrap();
        assert_eq!(
            pane.location,
            Location::Archive {
                host: zip_path.clone(),
                inner: PathBuf::new()
            }
        );
        // 再 h 回物理宿主目录。
        pane.return_parent(cfg.clone()).unwrap();
        assert_eq!(pane.location, Location::Physical(tmp.path().to_path_buf()));

        // 归档内普通文件 no-op。
        let zip_idx = pane
            .entries
            .iter()
            .position(|e| e.name == "bundle.zip")
            .unwrap();
        pane.cursor = zip_idx;
        pane.enter_selected(cfg.clone()).unwrap();
        let file_idx = pane
            .entries
            .iter()
            .position(|e| e.name == "readme.md")
            .unwrap();
        let before = pane.location.clone();
        pane.cursor = file_idx;
        pane.enter_selected(cfg.clone()).unwrap();
        assert_eq!(pane.location, before, "文件 no-op");
    }

    #[test]
    fn m453e_cursor_restored_clamped_and_pane() {
        // 钳制：记忆的光标超出新条目数时取末尾；右 pane 同源。
        let tmp = TempDir::new().unwrap();
        let child = tmp.path().join("child");
        fs::create_dir(&child).unwrap();
        fs::write(child.join("only.txt"), "").unwrap(); // 仅 1 项
        fs::write(tmp.path().join("sibling.txt"), "").unwrap();
        let cfg = Config::default();

        // 左 pane：手工注入超限记忆。
        let mut tab = Tab::from_physical(tmp.path(), cfg.clone()).unwrap();
        tab.cursor_memory
            .insert(Location::Physical(child.clone()), 99);
        let child_idx = tab.entries.iter().position(|e| e.name == "child").unwrap();
        tab.cursor = child_idx;
        tab.enter_selected(cfg.clone()).unwrap();
        assert_eq!(tab.cursor, 0, "99 钳制到仅 1 项的末位 0");
        assert!(!tab.on_parent_row, "有记忆时不落 `..` 行（M46-4）");

        // 右 pane：h→l 往返同样还原。
        let mut pane = Pane::from_physical(tmp.path(), cfg.clone()).unwrap();
        let child_idx = pane.entries.iter().position(|e| e.name == "child").unwrap();
        pane.cursor = child_idx;
        pane.enter_selected(cfg.clone()).unwrap();
        assert_eq!(pane.location, Location::Physical(child.clone()));
        pane.cursor = 0; // 唯一条目
        pane.return_parent(cfg.clone()).unwrap();
        assert_eq!(pane.cursor_memory[&Location::Physical(child.clone())], 0);
        let child_idx = pane.entries.iter().position(|e| e.name == "child").unwrap();
        pane.cursor = child_idx;
        pane.enter_selected(cfg.clone()).unwrap();
        assert_eq!(pane.cursor, 0, "右 pane 还原");
        assert!(!pane.on_parent_row, "右 pane 重返不落 `..` 行（M46-4）");
    }

    #[test]
    fn docker_preview_fix_4_failure_is_latched_per_key() {
        // DOCKER-PREVIEW-FIX-4：同 key 失败后不再每 ~300ms 重复请求；换 key 恢复。
        let tmp = TempDir::new().unwrap();
        let mut tab = Tab::from_physical(tmp.path(), Config::default()).unwrap();
        let key = "docker:v2raya:/01.jpg".to_owned();
        assert!(tab.preview_copy_stale(&key));
        let msg = tab.record_preview_copy_result(key.clone(), Err("超过上限".to_owned()));
        assert!(msg.unwrap().contains("预览失败"));
        assert!(!tab.preview_copy_stale(&key), "同 key 失败应锁存");
        assert!(tab.preview_copy_stale("docker:v2raya:/02.jpg"));
        let copy = tmp.path().join("01.jpg");
        std::fs::write(&copy, b"ok").unwrap();
        assert!(
            tab.record_preview_copy_result(key.clone(), Ok(copy.clone()))
                .is_none()
        );
        assert!(!tab.preview_copy_stale(&key));
        assert_eq!(tab.preview_target(), Some(copy));
    }

    #[test]
    fn docker_ui_2_remote_preview_target_uses_temp_copy() {
        // 容器/远端成员预览：临时副本作为预览目标（preview_path 对 Remote 为 None）；
        // DOCKER-UI-9：副本需与当前焦点条目的逻辑 key 匹配。
        let tmp = TempDir::new().unwrap();
        let mut tab = Tab::from_physical(tmp.path(), Config::default()).unwrap();
        tab.location = Location::Remote {
            remote: "docker:x".to_owned(),
            path: PathBuf::from("/"),
        };
        tab.entries = vec![FileItem {
            icon: crate::icons::icon_for(Path::new("/member.txt"), crate::icons::IconTheme::Dark),
            name: "member.txt".to_owned(),
            is_dir: false,
            is_link: false,
            is_exec: false,
            size: 2,
            perm: String::new(),
            mtime: 0,
        }];
        tab.cursor = 0;
        assert!(tab.preview_target().is_none());
        let copy = tmp.path().join("member.txt");
        std::fs::write(&copy, "hi").unwrap();
        tab.archive_preview_tmp = Some(copy.clone());
        assert!(
            tab.preview_target().is_none(),
            "未记录匹配 key 的旧副本不应作为当前目标"
        );
        tab.archive_preview_key = Some(crate::tab::remote_preview_key(
            "docker:x",
            Path::new("/member.txt"),
        ));
        assert_eq!(tab.preview_target(), Some(copy));
    }

    #[test]
    fn fixh_navigate_keeps_sort_and_cursor() {
        let tmp = TempDir::new().unwrap();
        let dir = tmp.path();
        let child = dir.join("zzz");
        fs::create_dir(&child).unwrap();
        // 25 个文件，mtime 递增（最旧 a00 → 最新 a24）；目录 zzz 设为最新。
        for i in 0..25 {
            let p = dir.join(format!("a{i:02}.txt"));
            fs::write(&p, "").unwrap();
            let ago = (25 - i) as i64 * 60;
            set_mtime_ago(&p, ago);
        }
        set_mtime_ago(&child, 60); // zzz 比所有文件新
        let cfg = Config::default();
        let mut tab = Tab::from_physical(dir, cfg.clone()).unwrap();
        tab.apply_sort(
            SortSpec {
                field: SortField::Mtime,
                desc: true,
            },
            cfg.clone(),
        );
        let zzz_idx = tab.entries.iter().position(|e| e.name == "zzz").unwrap();
        tab.cursor = zzz_idx;
        // 模拟真实构建 lazy_attrs 首屏：条目元数据未补齐（mtime/size=0）。
        for e in &mut tab.entries {
            e.mtime = 0;
            e.size = 0;
        }
        tab.enter_selected(cfg.clone()).unwrap();
        assert_eq!(tab.location, Location::Physical(child.clone()));
        tab.return_parent(cfg.clone()).unwrap();
        let zzz_idx2 = tab.entries.iter().position(|e| e.name == "zzz").unwrap();
        assert_eq!(tab.cursor, zzz_idx2, "h 返回后高亮应仍在来源条目");
        assert_eq!(
            tab.sort,
            Some(vec![SortSpec {
                field: SortField::Mtime,
                desc: true
            }]),
            "h 返回后排序应保持 mtime 降序"
        );
        assert_eq!(tab.entries.first().unwrap().name, "zzz", "zzz 应在首位");

        // 右 pane 同场景。
        let mut pane = Pane::from_physical(dir, cfg.clone()).unwrap();
        pane.apply_sort_multi(
            vec![SortSpec {
                field: SortField::Mtime,
                desc: true,
            }],
            &cfg,
        );
        let zzz_idx = pane.entries.iter().position(|e| e.name == "zzz").unwrap();
        pane.cursor = zzz_idx;
        for e in &mut pane.entries {
            e.mtime = 0;
            e.size = 0;
        }
        pane.enter_selected(cfg.clone()).unwrap();
        pane.return_parent(cfg.clone()).unwrap();
        let zzz_idx2 = pane.entries.iter().position(|e| e.name == "zzz").unwrap();
        assert_eq!(pane.cursor, zzz_idx2, "右 pane h 返回后高亮应仍在来源条目");
        assert_eq!(
            pane.sort,
            Some(vec![SortSpec {
                field: SortField::Mtime,
                desc: true
            }])
        );
    }

    #[test]
    fn fixh2_h_restores_scroll_filter_and_viewport() {
        // FIX-CURSOR-H（扩展）：h 返回应恢复进入前的完整视图快照——
        // 光标、视口滚动偏移、过滤状态；视口不回顶部、过滤不丢。
        let tmp = TempDir::new().unwrap();
        let child = tmp.path().join("child");
        fs::create_dir(&child).unwrap();
        for i in 0..30 {
            fs::write(child.join(format!("f{i:02}.txt")), "").unwrap();
            fs::write(child.join(format!("g{i:02}.bin")), "").unwrap();
        }
        let cfg = Config::default();
        let mut tab = Tab::from_physical(tmp.path(), cfg.clone()).unwrap();
        // 父目录态：光标在 child 目录（dirs_first 首位）+ 过滤 + 滚动中部。
        tab.cursor = 0;
        tab.filter = Some("c*".to_owned());
        tab.scroll = 7;
        // 反复 l/h 5 次——视图快照不漂移（滚动/过滤/光标稳定）。
        for round in 0..5 {
            tab.enter_selected(cfg.clone()).unwrap();
            assert_eq!(
                tab.location,
                Location::Physical(child.clone()),
                "round {round}"
            );
            tab.return_parent(cfg.clone()).unwrap();
            assert_eq!(
                tab.location,
                Location::Physical(tmp.path().to_path_buf()),
                "round {round}"
            );
            assert_eq!(
                tab.filter,
                Some("c*".to_owned()),
                "round {round} 过滤状态应保留"
            );
            assert_eq!(
                tab.entries
                    .iter()
                    .map(|e| e.name.clone())
                    .collect::<Vec<_>>(),
                vec!["child".to_owned()],
                "round {round} 返回后条目应按过滤保留"
            );
            assert_eq!(tab.scroll, 7, "round {round} 视口滚动偏移应恢复");
            let child_idx = tab.entries.iter().position(|e| e.name == "child").unwrap();
            assert_eq!(tab.cursor, child_idx, "round {round} 光标应落在来源条目");
        }
    }

    #[test]
    fn fixs_reload_current_reloads_and_clamps() {
        let tmp = TempDir::new().unwrap();
        for i in 0..5 {
            fs::write(tmp.path().join(format!("f{i}.txt")), "").unwrap();
        }
        let mut tab = Tab::from_physical(tmp.path(), Config::default()).unwrap();
        let idx = tab.entries.iter().position(|e| e.name == "f3.txt").unwrap();
        tab.cursor = idx;
        // 模拟归档索引推进/完成后的条目重载（外部新增一条）。
        fs::write(tmp.path().join("zzz.txt"), "").unwrap();
        tab.reload_current(Config::default()).unwrap();
        assert_eq!(tab.entries.len(), 6, "重载后条目数更新");
        assert_eq!(tab.cursor, idx, "重载后光标保持原位");
    }

    #[test]
    fn fixh_sort_needs_attr_fill_guard() {
        // lazy + size/mtime 规格需先补齐；名称/扩展序与 lazy=false 不需要。
        assert!(sort_needs_attr_fill(
            &[SortSpec {
                field: SortField::Mtime,
                desc: true
            }],
            true
        ));
        assert!(sort_needs_attr_fill(
            &[SortSpec {
                field: SortField::Size,
                desc: false
            }],
            true
        ));
        assert!(!sort_needs_attr_fill(
            &[SortSpec {
                field: SortField::Name,
                desc: false
            }],
            true
        ));
        assert!(!sort_needs_attr_fill(
            &[SortSpec {
                field: SortField::Mtime,
                desc: true
            }],
            false
        ));
        assert!(!sort_needs_attr_fill(&[], true));
    }

    #[test]
    fn sort_restore_pane_size_sort_fills_lazy_attrs() {
        // SORT-RESTORE：右栏（Pane）恢复 size 降序时 lazy 条目必须先补元数据，
        // 否则全部 size=0 平局退化为名称序，而状态栏已显示 size↓。
        let tmp = TempDir::new().unwrap();
        std::fs::write(tmp.path().join("a_small.txt"), b"1").unwrap();
        std::fs::write(tmp.path().join("z_big.txt"), vec![b'x'; 4096]).unwrap();
        let mut config = Config::default();
        config.ui.lazy_attrs = true;
        let mut pane = Pane::from_physical(tmp.path(), config.clone()).unwrap();
        // 名称升序时 a_small 在前；size 降序必须把 z_big 排到最前。
        pane.apply_sort_multi(
            vec![SortSpec {
                field: SortField::Size,
                desc: true,
            }],
            &config,
        );
        let names: Vec<&str> = pane.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(
            names.first().copied(),
            Some("z_big.txt"),
            "size 降序应把大文件排前: {names:?}"
        );
    }

    fn set_mtime_ago(path: &std::path::Path, secs_ago: i64) {
        use std::time::{SystemTime, UNIX_EPOCH};
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        let target = now - secs_ago;
        let file_times = std::fs::FileTimes::new().set_modified(
            std::time::SystemTime::UNIX_EPOCH
                + std::time::Duration::from_secs(target.max(1) as u64),
        );
        let _ = std::fs::File::options()
            .write(true)
            .open(path)
            .and_then(|f| f.set_times(file_times));
    }

    #[test]
    fn fixsnap_hist_jump_keeps_view_snapshot() {
        let tmp = TempDir::new().unwrap();
        let a = tmp.path().join("a");
        let b = tmp.path().join("b");
        fs::create_dir(&a).unwrap();
        fs::create_dir(&b).unwrap();
        for i in 0..20 {
            fs::write(a.join(format!("f{i:02}")), "").unwrap();
            fs::write(b.join(format!("f{i:02}")), "").unwrap();
        }
        let cfg = Config::default();
        let mut tab = Tab::from_physical(&a, cfg.clone()).unwrap();
        tab.navigate_to(Location::Physical(b.clone()), cfg.clone())
            .unwrap();
        tab.scroll = 5;
        tab.cursor = 10;
        assert!(tab.hist_jump(false, cfg.clone()).unwrap());
        assert_eq!(tab.location, Location::Physical(a.clone()));
        assert!(tab.hist_jump(true, cfg.clone()).unwrap());
        assert_eq!(tab.location, Location::Physical(b.clone()));
        assert_eq!(tab.scroll, 5, "histnext 回到 B 应恢复离开前滚动");
        assert_eq!(tab.cursor, 10, "histnext 回到 B 应恢复离开前光标");
    }

    #[test]
    fn return_parent_goes_up_and_noop_at_root() {
        let tmp = TempDir::new().unwrap();
        fs::create_dir(tmp.path().join("sub")).unwrap();
        let mut tab = Tab::from_physical(&tmp.path().join("sub"), Config::default()).unwrap();

        tab.return_parent(Config::default()).unwrap();
        assert_eq!(tab.location, Location::Physical(tmp.path().to_path_buf()));
        // M16 NAV-3：完整轨迹 [sub, tmp]。
        assert_eq!(tab.history.len(), 2);
        assert_eq!(tab.hist_pos, 1);
        // histprev 回 sub；histnext 前进回 tmp；再 prev 到底 false。
        assert!(tab.hist_jump(false, Config::default()).unwrap());
        assert_eq!(tab.location, Location::Physical(tmp.path().join("sub")));
        assert!(tab.hist_jump(true, Config::default()).unwrap());
        assert_eq!(tab.location, Location::Physical(tmp.path().to_path_buf()));
        assert!(!tab.hist_jump(true, Config::default()).unwrap());
        assert!(tab.hist_jump(false, Config::default()).unwrap());
        assert!(!tab.hist_jump(false, Config::default()).unwrap());

        // 根目录：parent() 为 None（Windows 盘根同理），no-op。
        // 根路径平台相关：Windows 盘根 "C:\"，Unix "/"。
        let root = if cfg!(windows) {
            PathBuf::from("C:\\")
        } else {
            PathBuf::from("/")
        };
        let mut root_tab = Tab {
            location: Location::Physical(root.clone()),
            entries: Vec::new(),
            cursor: 0,
            scroll: 0,
            search: None,
            history: Vec::new(),
            hist_pos: 0,
            results: None,
            pending_rename: None,
            pending_focus_name: None,
            viewer: None,
            docker_return: None,
            docker_dormant: None,
            thumb_grid: None,
            pane_frecency: None,
            sort: None,
            pending_sort: None,
            pre_remote: None,
            visual: None,
            filter: None,
            type_filter: TypeFilter::All,
            tags: HashSet::new(),
            char_search: None,
            tree: None,
            view_mode: false,
            preview_focus: false,
            archive_preview_key: None,
            archive_preview_tmp: None,
            viewer_pending: None,
            archive_preview_pending: None,
            archive_preview_inflight: None,
            archive_preview_failed: None,
            remote_dir_preview: None,
            right: Pane::from_physical(&root, Config::default()).unwrap(),
            focus: Focus::Left,
            on_parent_row: false,
            name: None,
            cursor_memory: std::collections::HashMap::new(),
            scroll_memory: std::collections::HashMap::new(),
        };
        let _ = root_tab.return_parent(Config::default()); // 根目录 no-op 返回 Ok
        assert_eq!(root_tab.location, Location::Physical(root));
        assert!(root_tab.history.is_empty());
    }

    #[test]
    fn nav3_forward_truncated_on_new_navigation() {
        // 嵌套 a/b/c：逐层进入 → 历史四条；后退两步到 a 再进 b → c 被截断。
        let tmp = TempDir::new().unwrap();
        fs::create_dir_all(tmp.path().join("a").join("b").join("c")).unwrap();
        let mut tab = Tab::from_physical(tmp.path(), Config::default()).unwrap();
        for _ in 0..3 {
            tab.cursor = 0; // 唯一条目即下一层目录
            tab.enter_selected(Config::default()).unwrap();
        }
        assert_eq!(tab.history.len(), 4);
        assert_eq!(tab.hist_pos, 3);
        // 后退两步到 a（entries=[b]），再进 b → forward（c）被截断。
        assert!(tab.hist_jump(false, Config::default()).unwrap());
        assert!(tab.hist_jump(false, Config::default()).unwrap());
        assert_eq!(tab.location, Location::Physical(tmp.path().join("a")));
        let b_idx = tab.entries.iter().position(|i| i.name == "b").unwrap();
        tab.cursor = b_idx;
        tab.enter_selected(Config::default()).unwrap();
        assert_eq!(tab.history.len(), 3, "forward 已截断");
        assert_eq!(tab.hist_pos, 2);
        assert!(!tab.hist_jump(true, Config::default()).unwrap(), "无前进");
    }

    #[test]
    fn nav3_history_restores_archive_locations() {
        // 归档位置在历史中往返：条目按归档索引重新加载。
        let tmp = TempDir::new().unwrap();
        let zip_path = tmp.path().join("t.zip");
        crate::archive::make_test_zip(&zip_path);
        fs::write(tmp.path().join("host.txt"), "H").unwrap();
        let mut tab = Tab::from_physical(tmp.path(), Config::default()).unwrap();
        tab.cursor = tab.entries.iter().position(|i| i.name == "t.zip").unwrap();
        tab.enter_selected(Config::default()).unwrap();
        assert!(matches!(tab.location, Location::Archive { .. }));
        tab.return_parent(Config::default()).unwrap();
        assert!(matches!(tab.location, Location::Physical(_)));
        // histprev 回归档：条目重新从归档索引加载。
        assert!(tab.hist_jump(false, Config::default()).unwrap());
        assert!(matches!(tab.location, Location::Archive { .. }));
        assert!(!tab.entries.is_empty(), "归档条目已恢复");
    }

    #[test]
    fn nav2_history_remove_adjusts_cursor() {
        // M16 NAV-2：dd 移除历史条目——当前视图不可删；删游标前条目时 pos 前移。
        let tmp = TempDir::new().unwrap();
        fs::create_dir_all(tmp.path().join("a").join("b")).unwrap();
        let mut tab = Tab::from_physical(tmp.path(), Config::default()).unwrap();
        tab.cursor = 0;
        tab.enter_selected(Config::default()).unwrap(); // → a（pos 1）
        tab.cursor = 0;
        tab.enter_selected(Config::default()).unwrap(); // → b（pos 2）
        assert_eq!(tab.hist_pos, 2);
        // 当前视图（idx 2）不可删。
        assert!(!tab.history_remove(2));
        // 删 idx 0（tmp）→ pos 前移到 1。
        assert!(tab.history_remove(0));
        assert_eq!(tab.hist_pos, 1);
        assert_eq!(tab.history.len(), 2);
        assert_eq!(
            tab.history[1],
            Location::Physical(tmp.path().join("a").join("b"))
        );
    }

    #[test]
    fn m181_apply_sort_fields_and_cursor_retention() {
        // 手工条目：mtime/size 显式可控（不依赖真实 fs 时间戳）。
        let mk = |name: &str, is_dir: bool, size: u64, mtime: u64| FileItem {
            icon: crate::icons::icon_for(std::path::Path::new(name), crate::icons::IconTheme::Dark),
            name: name.to_owned(),
            is_dir,
            is_link: false,
            is_exec: false,
            size,
            perm: String::new(),
            mtime,
        };
        let mut tab = Tab {
            location: Location::Physical(PathBuf::from("/x")),
            entries: vec![
                mk("b.txt", false, 2, 100),
                mk("a.doc", false, 0, 200),
                mk("c.md", false, 15, 300),
            ],
            cursor: 0,
            scroll: 0,
            search: None,
            history: Vec::new(),
            hist_pos: 0,
            results: None,
            pending_rename: None,
            pending_focus_name: None,
            viewer: None,
            docker_return: None,
            docker_dormant: None,
            thumb_grid: None,
            pane_frecency: None,
            sort: None,
            pending_sort: None,
            pre_remote: None,
            visual: None,
            filter: None,
            type_filter: TypeFilter::All,
            tags: HashSet::new(),
            char_search: None,
            tree: None,
            view_mode: false,
            preview_focus: false,
            archive_preview_key: None,
            archive_preview_tmp: None,
            viewer_pending: None,
            archive_preview_pending: None,
            archive_preview_inflight: None,
            archive_preview_failed: None,
            remote_dir_preview: None,
            right: Pane::from_physical(Path::new("."), Config::default()).unwrap(),
            focus: Focus::Left,
            on_parent_row: false,
            name: None,
            cursor_memory: std::collections::HashMap::new(),
            scroll_memory: std::collections::HashMap::new(),
        };
        let cfg = Config::default(); // sort_dirs_first 默认 true（无目录，不影响）

        // 名称升序 → 光标跟随原文件（b.txt）。
        tab.apply_sort(
            SortSpec {
                field: SortField::Name,
                desc: false,
            },
            cfg.clone(),
        );
        let names: Vec<&str> = tab.entries.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["a.doc", "b.txt", "c.md"]);
        assert_eq!(tab.entries[tab.cursor].name, "b.txt", "光标跟随");

        // 名称降序。
        tab.apply_sort(
            SortSpec {
                field: SortField::Name,
                desc: true,
            },
            cfg.clone(),
        );
        let names: Vec<&str> = tab.entries.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["c.md", "b.txt", "a.doc"]);
        assert_eq!(tab.entries[tab.cursor].name, "b.txt");

        // 大小升序：a.doc(0) < b.txt(2) < c.md(15)。
        tab.apply_sort(
            SortSpec {
                field: SortField::Size,
                desc: false,
            },
            cfg.clone(),
        );
        let names: Vec<&str> = tab.entries.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["a.doc", "b.txt", "c.md"]);

        // mtime 降序：c.md(300) 最前。
        tab.apply_sort(
            SortSpec {
                field: SortField::Mtime,
                desc: true,
            },
            cfg.clone(),
        );
        assert_eq!(tab.entries[0].name, "c.md");

        // 扩展名升序：doc < md < txt。
        tab.apply_sort(
            SortSpec {
                field: SortField::Ext,
                desc: false,
            },
            cfg.clone(),
        );
        let names: Vec<&str> = tab.entries.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["a.doc", "c.md", "b.txt"]);
    }

    #[test]
    fn match_range_smart_case() {
        // FIX-1：渲染高亮用匹配区间，smart-case 同 M4-1。
        // 小写查询：不区分大小写。
        assert_eq!(match_range("Beta2.txt", "ta2"), Some((2, 5)));
        assert_eq!(match_range("beta.txt", "eta"), Some((1, 4)));
        // 大写查询：区分大小写。
        assert_eq!(match_range("Beta2.txt", "B"), Some((0, 1)));
        assert_eq!(match_range("beta.txt", "B"), None);
        assert_eq!(match_range("beta.txt", "Eta"), None);
        // 不匹配 / 空查询。
        assert_eq!(match_range("alpha", "zz"), None);
        assert_eq!(match_range("alpha", ""), None);
    }

    #[test]
    fn m34_3_right_pane_search_move_and_status() {
        // M34-3：focus=Right 时搜索作用于 right pane（左 pane 不动）。
        let tmp = tempfile::TempDir::new().unwrap();
        for n in ["alpha.txt", "beta.txt", "gamma.txt"] {
            std::fs::write(tmp.path().join(n), "x").unwrap();
        }
        let mut tab = Tab::from_physical(tmp.path(), Config::default()).unwrap();
        tab.right = Pane::from_physical(tmp.path(), Config::default()).unwrap();
        tab.focus = Focus::Right;
        assert_eq!(tab.search_status("gam"), (0, 1), "光标在 alpha → 序号 0");
        assert!(tab.search_move("gam", true));
        assert_eq!(tab.right.cursor, 2);
        assert_eq!(tab.cursor, 0, "左 pane 光标不动");
        assert_eq!(tab.search_status("gam"), (1, 1));
        // 单匹配自回绕（M1-7 既有语义）：反向下一个仍是 gamma。
        assert!(tab.search_move("gam", false));
        assert_eq!(tab.right.cursor, 2);
        // 多匹配查询（三个文件名均含 'a'）：反向 → beta（第 2 个匹配）。
        assert!(tab.search_move("a", false));
        assert_eq!(tab.right.cursor, 1);
        assert_eq!(tab.search_status("a"), (2, 3));
    }

    #[test]
    fn m34_4_preview_path_follows_focus() {
        // M34-4：preview_path = 焦点 pane 光标文件（修复右焦点预览错位）。
        let left = tempfile::TempDir::new().unwrap();
        std::fs::write(left.path().join("left-a.txt"), "L").unwrap();
        let right = tempfile::TempDir::new().unwrap();
        std::fs::write(right.path().join("right-b.txt"), "R").unwrap();
        let mut tab = Tab::from_physical(left.path(), Config::default()).unwrap();
        tab.right = Pane::from_physical(right.path(), Config::default()).unwrap();
        assert_eq!(tab.preview_path(), Some(left.path().join("left-a.txt")));
        tab.focus = Focus::Right;
        assert_eq!(tab.preview_path(), Some(right.path().join("right-b.txt")));
    }

    #[test]
    fn search_status_counts_current_and_total() {
        let tmp = TempDir::new().unwrap();
        for name in ["alpha", "src.txt", "srconly", "beta"] {
            fs::write(tmp.path().join(name), "").unwrap();
        }
        let mut tab = Tab::from_physical(tmp.path(), Config::default()).unwrap();
        // 排序后：alpha(0) beta(1) src.txt(2) srconly(3)；"src" 匹配 2、3。
        assert_eq!(tab.entries[2].name, "src.txt");
        assert_eq!(tab.cursor, 0);
        assert_eq!(tab.search_status("src"), (0, 2), "光标项非匹配 → 序号 0");
        tab.cursor = 2;
        assert_eq!(tab.search_status("src"), (1, 2));
        tab.cursor = 3;
        assert_eq!(tab.search_status("src"), (2, 2));
        tab.cursor = 1;
        assert_eq!(tab.search_status("src"), (0, 2));
        assert_eq!(tab.search_status("zzz"), (0, 0), "无匹配 → 0/0");
    }
    #[test]
    fn fixsnap_right_pane_viewport_snapshot() {
        // 右 pane：filter + 光标 + 滚动经 l/h 5 轮不漂移；渲染层 sticky 偏移保持。
        let tmp = TempDir::new().unwrap();
        for i in 0..20 {
            fs::create_dir(tmp.path().join(format!("d{i:02}"))).unwrap();
            fs::write(tmp.path().join(format!("f{i:02}")), "").unwrap();
        }
        let cfg = Config::default();
        let mut pane = Pane::from_physical(tmp.path(), cfg.clone()).unwrap();
        pane.filter = Some("d*".to_owned());
        pane.refresh(cfg.clone()).unwrap();
        assert_eq!(pane.entries.len(), 20, "filter 后仅目录");
        let target = pane.entries.iter().position(|e| e.name == "d10").unwrap();
        pane.cursor = target;
        pane.scroll = 5;
        for round in 0..5 {
            pane.enter_selected(cfg.clone()).unwrap();
            assert_eq!(
                pane.location,
                Location::Physical(tmp.path().join("d10")),
                "round {round} 应进入 d10"
            );
            pane.return_parent(cfg.clone()).unwrap();
            assert_eq!(pane.filter, Some("d*".to_owned()), "round {round} 过滤保留");
            assert_eq!(pane.entries.len(), 20, "round {round} 过滤条目保留");
            assert_eq!(pane.cursor, target, "round {round} 光标回来源条目");
            assert_eq!(pane.scroll, 5, "round {round} 滚动恢复");
        }
        assert_eq!(list_offset_sticky(pane.cursor, 8, pane.scroll), 5);
    }

    #[test]
    fn fixsnap_left_viewport_survives_sync() {
        // 左 pane：多条目 + 中部滚动，导航往返后 sync_viewport_scroll 不回顶部。
        let tmp = TempDir::new().unwrap();
        let child = tmp.path().join("child");
        fs::create_dir(&child).unwrap();
        for i in 0..40 {
            fs::write(tmp.path().join(format!("f{i:02}")), "").unwrap();
        }
        let cfg = Config::default();
        let mut tab = Tab::from_physical(tmp.path(), cfg.clone()).unwrap();
        tab.cursor = 20;
        tab.scroll = 15;
        tab.navigate_to(Location::Physical(child), cfg.clone())
            .unwrap();
        tab.navigate_to(Location::Physical(tmp.path().to_path_buf()), cfg.clone())
            .unwrap();
        assert_eq!(tab.cursor, 20, "光标恢复");
        assert_eq!(tab.scroll, 15, "滚动恢复");
        tab.sync_viewport_scroll(10);
        assert_eq!(tab.scroll, 15, "光标在窗口内 → sticky 偏移保持，不回顶部");
    }
}

/// M40-3：属性测试（proptest）——glob 匹配 / 自然排序不变量。
#[cfg(test)]
mod proptests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        /// P1：`*` 匹配任意名称（任意字符含空串）。
        #[test]
        fn glob_star_matches_anything(name in "[^\n]{0,40}") {
            prop_assert!(glob_match("*", &name));
        }

        /// P2：无通配符 pattern → 匹配当且仅当小写相等。
        #[test]
        fn glob_literal_pattern_is_equality(
            p in "[a-z0-9._]{0,12}",
            n in "[a-z0-9._]{0,12}",
        ) {

            let expected = p.to_lowercase() == n.to_lowercase();
            prop_assert_eq!(glob_match(&p, &n), expected);
        }

        /// P3：`*p*` 等价包含语义（p 不含通配符）。
        #[test]
        fn glob_star_p_star_is_contains(
            p in "[a-z0-9._]{1,12}",
            n in "[a-z0-9._]{0,20}",
        ) {
            let contains = n.to_lowercase().contains(&p.to_lowercase());
            prop_assert_eq!(glob_match(&format!("*{p}*"), &n), contains);
        }

        /// P4：`?` 计数——n 个 `?` 匹配当且仅当长度为 n（按字符）。
        #[test]
        fn glob_question_marks_count_length(
            qs in 1usize..6,
            n in "[a-z0-9]{0,10}",
        ) {
            let pattern = "?".repeat(qs);
            prop_assert_eq!(glob_match(&pattern, &n), n.chars().count() == qs);
        }

        /// P5：自然排序对称性——cmp(a,b) 与 cmp(b,a) 严格互逆。
        #[test]
        fn natural_cmp_symmetric(a in "[a-z0-9]{0,12}", b in "[a-z0-9]{0,12}") {
            let ab = natural_cmp(&a, &b);
            let ba = natural_cmp(&b, &a);
            prop_assert_eq!(ab, ba.reverse());
        }

        /// P6：数字感知——同数字前缀下 m < n 必排在前（含 10 vs 9 陷阱）。
        #[test]
        fn natural_cmp_numeric_aware(
            prefix in "[a-z]{1,6}",
            m in 0u64..1_000_000,
            n in 0u64..1_000_000,
        ) {
            prop_assume!(m < n);
            let a = format!("{prefix}{m}.txt");
            let b = format!("{prefix}{n}.txt");
            prop_assert_eq!(natural_cmp(&a, &b), std::cmp::Ordering::Less);
        }

        /// P7：排序幂等——自然排序两次结果一致。
        #[test]
        fn natural_sort_idempotent(names in proptest::collection::vec("[a-z0-9]{1,10}", 0..200)) {
            let mut v = names;
            v.sort_by(|a, b| natural_cmp(a, b));
            let once = v.clone();
            v.sort_by(|a, b| natural_cmp(a, b));
            prop_assert_eq!(once, v);
        }
    }
}
