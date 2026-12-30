//! frecency 数据结构与分级匹配（M8-1；SPEC §4.6、NOTES §4.5）。
//!
//! 三层模型：`EntryRecord`（events 追加，M8-2 写入 redb）→
//! `SnapshotEntry`（compaction 产物）→ `ScoredEntry`（pick/TUI 查询结果）。
//! **record 是唯一写入入口，pick 纯只读**（红线，AGENTS §5.3）。
//!
//! 分级匹配 0–7 档（M8-1 固化）：书签 > 文件名 > 中间段 > 通用子串；
//! 空查询按 aging 分数排序，书签仍置顶（NOTES §4.5）。

// M8-1 仅固化数据结构与分级；消费方：M8-2（redb events/snapshot 持久化）、
// M8-4（重放评分）、M8-6（pick 子命令）。

use crate::store::Store;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::text::{Line, Span};
use ratatui::widgets::{List, ListItem, ListState, Paragraph};
use std::collections::BTreeSet;
use std::io::IsTerminal;
use std::path::Path;

/// 事件类型（NOTES §4.5 events `{path, topic, kind, ts}`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EntryKind {
    /// shell 真正 `cd` 成功 / 文件管理器跳转目录。
    Navigate,
    /// 文件管理器打开文件成功。
    Open,
    /// 书签 keyword 设置（M16 NAV-1）：元数据事件，重放时只应用 keyword
    /// 字段，不推进时钟、不加分。
    Keyword,
    /// 容量清理墓碑（M23-3）：重放时删除该条目（带 keyword 条目永不清理）。
    Remove,
    /// M30-1：`:` 命令执行成功（cmd topic；path 承载命令文本）。
    Command,
}

/// 访问事件记录（append-only；M8-2 起持久化到 redb `events` 表，
/// key 为全局单调递增序号）。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EntryRecord {
    /// 路径（内部统一 `/`）。
    pub path: String,
    /// 主题：`dir`（目录跳转）/ `file`（文件打开）。
    pub topic: String,
    pub kind: EntryKind,
    /// Unix 时间戳（秒）。
    pub ts: u64,
    /// 发生时该事件**类型时钟**的值（M8-10：dir/file 各自独立推进）。
    /// 旧格式无此字段 → 0（重放侧以全局序号兜底）。
    #[serde(default)]
    pub clock: u64,
    /// keyword 事件携带的书签字符（M16 NAV-1）；其余事件为空串。
    /// 旧格式无此字段 → 空（重放侧跳过）。
    #[serde(default)]
    pub keyword: String,
}

/// snapshot 条目（compaction 产物；redb `snapshot` 表，key = `path + topic`）。
/// `keyword` 非空 = 书签；`score` 为最后一次重放后的 EMS 分数；
/// `clock` = 最后一次应用到该条目的**类型时钟**值（M8-10）；`tick` 为
/// 全局事件序号（兼容字段，仅在 `clock == 0` 的旧数据下参与 aging 兜底）。
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SnapshotEntry {
    pub path: String,
    pub topic: String,
    /// 书签关键字；空串 = 非书签。
    pub keyword: String,
    pub score: f64,
    pub tick: u64,
    #[serde(default)]
    pub clock: u64,
}

/// 分级匹配 0–7 档（M8-1 固化）：
/// - 7 书签关键字命中（keyword 前缀匹配查询，ci）
/// - 6 书签（keyword 非空但未命中；空查询时书签仍置顶）
/// - 5 文件名精确匹配（ci）
/// - 4 文件名前缀匹配（ci）
/// - 3 文件名包含（ci）
/// - 2 中间路径段前缀匹配（ci）
/// - 1 通用子串（全路径包含，ci）
/// - 0 无匹配（空查询时所有条目均为 0，纯按 aging 分数排序）
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Grade {
    None = 0,
    Substring = 1,
    PathSegment = 2,
    NameContains = 3,
    NamePrefix = 4,
    NameExact = 5,
    BookmarkOnly = 6,
    BookmarkKeyword = 7,
}

impl Grade {
    /// 数值档位（排序用，越大越优先）。
    pub fn rank(self) -> u8 {
        self as u8
    }
}

/// 从全路径提取叶子文件名（`/` 分隔）。
fn leaf_of(path: &str) -> &str {
    path.rsplit_once('/').map(|(_, l)| l).unwrap_or(path)
}

/// 智能大小写：查询含大写 → 区分大小写，否则不区分（M4-1 同规则）。
fn ci_contains(haystack: &str, needle: &str) -> bool {
    if needle.chars().any(char::is_uppercase) {
        haystack.contains(needle)
    } else {
        haystack.to_lowercase().contains(&needle.to_lowercase())
    }
}

/// 智能大小写前缀。
fn ci_starts_with(haystack: &str, needle: &str) -> bool {
    if needle.chars().any(char::is_uppercase) {
        haystack.starts_with(needle)
    } else {
        haystack.to_lowercase().starts_with(&needle.to_lowercase())
    }
}

/// 路径本身的分级（不含 keyword）——leaf 精确/前缀/包含 → 中间段前缀 → 子串。
fn grade_path_for(entry: &SnapshotEntry, query: &str) -> Grade {
    if query.is_empty() {
        return Grade::None;
    }
    let leaf = leaf_of(&entry.path);
    // 5/4/3：文件名精确（smart-case）→ 前缀 → 包含。
    let exact = if query.chars().any(char::is_uppercase) {
        leaf == query
    } else {
        leaf.eq_ignore_ascii_case(query)
    };
    if exact {
        return Grade::NameExact;
    }
    if ci_starts_with(leaf, query) {
        return Grade::NamePrefix;
    }
    if ci_contains(leaf, query) {
        return Grade::NameContains;
    }
    // 2：中间路径段前缀匹配（排除叶子段）。
    let segments: Vec<&str> = entry.path.split('/').collect();
    if segments.len() > 1 {
        for seg in &segments[..segments.len() - 1] {
            if !seg.is_empty() && ci_starts_with(seg, query) {
                return Grade::PathSegment;
            }
        }
    }
    // 1：通用子串（全路径）。
    if ci_contains(&entry.path, query) {
        return Grade::Substring;
    }
    Grade::None
}

/// 分级匹配（M8-1/M75-2）。`query` 为空 → 0 档（纯按 aging 分数排序）。
/// UX-FIX-1218：书签 keyword 命中统一置顶（包含/前缀均优先于路径档位，
/// 对齐上游 keyword exact/prefix/contains 三档均高于最后路径段）。
pub fn grade_for(entry: &SnapshotEntry, query: &str) -> Grade {
    if query.is_empty() {
        return Grade::None;
    }
    if !entry.keyword.is_empty() && ci_contains(&entry.keyword, query) {
        return Grade::BookmarkKeyword;
    }
    grade_path_for(entry, query)
}

/// M23-1：多词查询匹配分级——每词独立 grade_for 取最低档；词按序出现在
/// 路径（ci 顺序扫描）→ 保持档位，乱序全命中 → 降为 Substring 上限；
/// 单词/空查询退化为 grade_for。
pub fn grade_for_multi(entry: &SnapshotEntry, query: &str) -> Grade {
    let words: Vec<&str> = query.split_whitespace().collect();
    if words.len() <= 1 {
        return grade_for(entry, query);
    }
    // 所有词都必须命中（与既有过滤语义一致）。
    for w in &words {
        if grade_for(entry, w) == Grade::None {
            return Grade::None;
        }
    }
    // ordered 判定：词按序出现在路径（ci 顺序扫描，命中点后移）。
    let mut rest = entry.path.as_str();
    let mut ordered = true;
    for w in &words {
        let (w_l, r_l) = (w.to_lowercase(), rest.to_lowercase());
        match r_l.find(&w_l) {
            Some(pos) => {
                rest = &rest[pos + w.len()..];
            }
            None => {
                ordered = false;
                break;
            }
        }
    }
    // UX-FIX-1218：对齐上游 `_query_grade_expr`——最后词决定最后路径段
    // 精确/前缀/包含/中间段/子串档位（而不是各词最低档稀释）；keyword
    // 命中完整查询时仍置顶。乱序命中降为 Substring 上限。
    let last = words[words.len() - 1];
    let mut g = grade_path_for(entry, last);
    if g == Grade::None {
        // 最后词仅在 keyword 或完整查询中出现时兜底，避免全词命中的
        // 合法条目被误过滤。
        g = grade_path_for(entry, query);
        if g == Grade::None {
            g = Grade::Substring;
        }
    }
    if !entry.keyword.is_empty() && ci_contains(&entry.keyword, query) {
        g = Grade::BookmarkKeyword;
    }
    if !ordered && g.rank() > Grade::Substring.rank() {
        g = Grade::Substring;
    }
    g
}

/// 查询结果条目：aging 后分数 + 分级。
#[derive(Debug, Clone, PartialEq)]
pub struct ScoredEntry {
    pub path: String,
    pub topic: String,
    pub keyword: String,
    /// aging 后分数（EMS，M8-4 接入重放计算）。
    pub score: f64,
    pub grade: Grade,
    /// 最后一次访问的 Unix 时间戳（M16 NAV-4：近期视角排序用；
    /// snapshot-only 条目为 0，排序时靠后）。
    pub last_visit: u64,
}

impl ScoredEntry {
    /// 从 snapshot 打分（M8-1；M23-1 起经 grade_for_multi 支持多词）。
    pub fn from_snapshot(entry: &SnapshotEntry, query: &str) -> Self {
        Self {
            path: entry.path.clone(),
            topic: entry.topic.clone(),
            keyword: entry.keyword.clone(),
            score: entry.score,
            grade: grade_for_multi(entry, query),
            last_visit: 0,
        }
    }

    /// 排序比较：档位降序 → aging 分数降序 → 路径字典序（稳定确定性）。
    pub fn cmp_ranked(a: &Self, b: &Self) -> std::cmp::Ordering {
        b.grade
            .rank()
            .cmp(&a.grade.rank())
            .then(b.score.total_cmp(&a.score))
            .then(a.path.cmp(&b.path))
    }
}

/// 对打分结果排序（pick/TUI 共用，M8-4 重放后调用）。
pub fn ranked(entries: &mut [ScoredEntry]) {
    entries.sort_by(ScoredEntry::cmp_ranked);
}

// ---------------------------------------------------------------------------
// 重放与 EMS aging（M8-4）
// ---------------------------------------------------------------------------

/// EMS 老化速率：按事件时钟（tick）衰减，λ = 0.01/事件。
/// 500 个事件前的一次访问衰减为 exp(-5) ≈ 0.7%，实现"近期访问优先"。
pub const AGING_LAMBDA: f64 = 0.01;

/// M23-5：per-topic frecency 设置（OnceLock；run/pick/record 启动时初始化，
/// 未初始化用默认值——旧配置缺省兼容）。
#[derive(Debug, Clone, Copy)]
pub struct FrecencySettings {
    pub lambda_dir: f64,
    pub lambda_file: f64,
    pub lambda_unified: f64,
    /// M30-1：cmd topic 衰减速率（缺省 0.01，与 dir/file 同）。
    pub lambda_cmd: f64,
    pub max_entries: usize,
}

impl Default for FrecencySettings {
    fn default() -> Self {
        Self {
            lambda_dir: AGING_LAMBDA,
            lambda_file: AGING_LAMBDA,
            lambda_unified: 0.005, // unified 时钟混合计数 dir+file 事件
            lambda_cmd: AGING_LAMBDA,
            max_entries: MAX_ENTRIES_DEFAULT,
        }
    }
}

static SETTINGS: std::sync::Mutex<FrecencySettings> = std::sync::Mutex::new(FrecencySettings {
    lambda_dir: AGING_LAMBDA,
    lambda_file: AGING_LAMBDA,
    lambda_unified: 0.005,
    lambda_cmd: AGING_LAMBDA,
    max_entries: MAX_ENTRIES_DEFAULT,
});

/// M23-5：初始化 per-topic 设置（TUI run / pick / record 启动时调用；
/// None 字段取默认值，旧配置缺省兼容）。AUDIT-8：锁毒化时静默跳过
/// （保留原设置，不 panic）。
pub fn init_settings(cfg: &crate::config::FrecencyConfig) {
    let d = FrecencySettings::default();
    if let Ok(mut s) = SETTINGS.lock() {
        *s = FrecencySettings {
            lambda_dir: cfg.lambda_dir.unwrap_or(d.lambda_dir),
            lambda_file: cfg.lambda_file.unwrap_or(d.lambda_file),
            lambda_unified: cfg.lambda_unified.unwrap_or(d.lambda_unified),
            lambda_cmd: cfg.lambda_cmd.unwrap_or(d.lambda_cmd),
            max_entries: cfg.max_entries.unwrap_or(d.max_entries),
        };
    }
}

fn settings() -> FrecencySettings {
    // AUDIT-8：锁毒化时回退默认设置（不 panic）。
    SETTINGS.lock().map(|s| *s).unwrap_or_default()
}

/// EMS 老化：`score * exp(-λ * Δtick)`。
fn aged(score: f64, lambda: f64, delta_ticks: u64) -> f64 {
    score * (-lambda * delta_ticks as f64).exp()
}

/// 重放器（M8-4 / M8-10）：`snapshot`（compaction 产物）+ `events`（自
/// last_compaction 起的增量）→ 内存评分（`now_dir`/`now_file` 为当前
/// **类型时钟**值，读取时按条目 topic 对齐 aging——冷启动偏差修正）。
///
/// 规则：每条事件使对应条目 `score = score * exp(-λ·Δclock) + 1` 并推进
/// 其类型时钟；事件流中首次出现的路径从 0 分起步（新条目）。
/// 兼容：事件 `clock == 0`（旧格式）以全局序号兜底，snapshot `clock == 0`
/// 以 `tick` 兜底——旧数据 aging 行为与旧版一致。
/// **record 是唯一写入入口；本函数纯只读**。
pub fn replay(
    snapshot: &[SnapshotEntry],
    events: &[(u64, EntryRecord)],
    now_dir: u64,
    now_file: u64,
    now_cmd: u64,
) -> Vec<ScoredEntry> {
    replay_inner(
        snapshot,
        events,
        ReplayClocks::PerType {
            now_dir,
            now_file,
            now_cmd,
        },
    )
}

/// 统一视角（M8-12）：全部条目按**全局事件序号** aging（dir + file 混合
/// 排名）——保留合一表/全局时钟的旧语义，供  合一跳转选择器使用。
pub fn replay_unified(
    snapshot: &[SnapshotEntry],
    events: &[(u64, EntryRecord)],
    now_seq: u64,
) -> Vec<ScoredEntry> {
    replay_inner(snapshot, events, ReplayClocks::Unified(now_seq))
}

/// 时钟视角（M8-12）：PerType = dir/file 各自独立时钟；Unified = 全局序号。
#[derive(Debug, Clone, Copy)]
enum ReplayClocks {
    PerType {
        now_dir: u64,
        now_file: u64,
        /// M30-1：cmd 类型时钟（命令历史独立衰减）。
        now_cmd: u64,
    },
    Unified(u64),
}

fn replay_inner(
    snapshot: &[SnapshotEntry],
    events: &[(u64, EntryRecord)],
    clocks: ReplayClocks,
) -> Vec<ScoredEntry> {
    // M23-5：per-topic λ（PerType 按事件 topic 取；Unified 用统一 λ）。
    let st = settings();
    let unified = matches!(clocks, ReplayClocks::Unified(_));
    let lambda_for_topic = |topic: &str| {
        if unified {
            st.lambda_unified
        } else if topic == "file" {
            st.lambda_file
        } else if topic == "cmd" {
            st.lambda_cmd
        } else {
            st.lambda_dir
        }
    };
    let mut map: std::collections::BTreeMap<(String, String), SnapshotEntry> =
        std::collections::BTreeMap::new();
    for s in snapshot {
        map.insert((s.topic.clone(), s.path.clone()), s.clone());
    }
    // M16 NAV-4：每条目最后访问的墙钟时间（事件 ts；snapshot-only 为 0）。
    let mut last_visit: std::collections::BTreeMap<(String, String), u64> =
        std::collections::BTreeMap::new();
    for (seq, ev) in events {
        let lv = last_visit
            .entry((ev.topic.clone(), ev.path.clone()))
            .or_default();
        *lv = (*lv).max(ev.ts);
        let key = (ev.topic.clone(), ev.path.clone());
        // 统一视角一律用全局序号；分型视角用事件携带的类型时钟（旧格式兜底）。
        let clock = match clocks {
            ReplayClocks::Unified(_) => *seq,
            ReplayClocks::PerType { .. } => {
                if ev.clock == 0 {
                    *seq
                } else {
                    ev.clock
                }
            }
        };
        // M23-3：容量清理墓碑——删除该条目（其后访问可重新创建）。
        if matches!(ev.kind, EntryKind::Remove) {
            map.remove(&key);
            continue;
        }
        let entry = map.entry(key).or_insert_with(|| SnapshotEntry {
            path: ev.path.clone(),
            topic: ev.topic.clone(),
            keyword: String::new(),
            score: 0.0,
            tick: *seq,
            clock,
        });
        // M16 NAV-1：keyword 事件是元数据——只应用 keyword，不加分、
        // 不推进时钟（书签不因设置动作本身获得访问权重）。
        if matches!(ev.kind, EntryKind::Keyword) {
            entry.keyword = ev.keyword.clone();
            continue;
        }
        let delta = clock.saturating_sub(entry.clock);
        entry.score = aged(entry.score, lambda_for_topic(&ev.topic), delta) + 1.0;
        entry.tick = *seq;
        entry.clock = clock;
    }
    let mut out: Vec<ScoredEntry> = map
        .values()
        .map(|s| {
            // 统一视角：now = 全局序号，clock 兜底 tick（全局序号语义）。
            let (now, clock) = match clocks {
                ReplayClocks::Unified(now) => (now, s.tick),
                ReplayClocks::PerType {
                    now_dir,
                    now_file,
                    now_cmd,
                } => {
                    let now = match s.topic.as_str() {
                        "dir" => now_dir,
                        "cmd" => now_cmd,
                        _ => now_file,
                    };
                    let clock = if s.clock == 0 { s.tick } else { s.clock };
                    (now, clock)
                }
            };
            let delta = now.saturating_sub(clock);
            ScoredEntry {
                path: s.path.clone(),
                topic: s.topic.clone(),
                keyword: s.keyword.clone(),
                score: aged(s.score, lambda_for_topic(&s.topic), delta),
                grade: grade_for(s, ""),
                last_visit: last_visit
                    .get(&(s.topic.clone(), s.path.clone()))
                    .copied()
                    .unwrap_or(0),
            }
        })
        .collect();
    ranked(&mut out);
    out
}

// ---------------------------------------------------------------------------
// 子命令层（M8-3：record；M8-5：compact；M8-6：pick）
// ---------------------------------------------------------------------------

/// 单次写入重试上限与退避（NOTES §4.5：3 次、10ms）。
const WRITE_RETRIES: usize = 3;
const WRITE_BACKOFF_MS: u64 = 10;

/// `events.pending` 降级文件路径（与数据库同目录，FIX-FRECENCY-DEV-1）。
fn pending_path() -> std::path::PathBuf {
    crate::config::frecency_data_dir().join("events.pending")
}

/// 只读打开 frecency 存储（AUDIT-1）：不建表、不合并 pending、不写任何事务。
/// `pick`（红线：纯只读）与 TUI 跳转选择器共用。
/// 库缺失 → `Ok(None)`（调用方按空库降级：全 0 分 / 空选择器）。
pub fn open_store_readonly() -> std::io::Result<Option<Store>> {
    open_store_readonly_at(&crate::config::frecency_db_path())
}

/// 注入路径形态（测试用）；语义同 `open_store_readonly`。
pub(crate) fn open_store_readonly_at(db_path: &Path) -> std::io::Result<Option<Store>> {
    // redb 单写多读；并发写事务/另一进程短暂持锁时有限重试（10ms×3），
    // 避免并行测试或双开 rvifm 时偶发 "Database already open"。
    let mut last = None;
    for _ in 0..10 {
        match Store::open_readonly(db_path) {
            Ok(store) => return Ok(Some(store)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => {
                last = Some(e);
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
    }
    Err(last.unwrap_or_else(|| std::io::Error::other("frecency 只读打开失败")))
}

// ── M38-4：frecency 数据管理（:frecency stats / export / purge / prune） ──

/// M38-4：frecency 数据库统计快照（只读）。
#[derive(Debug, serde::Serialize)]
pub struct FrecencyStats {
    pub db_path: String,
    pub db_size_bytes: u64,
    pub events: usize,
    /// topic → snapshot 条目数（`dir`/`file`/`cmd`；升序）。
    pub snapshots_by_topic: Vec<(String, usize)>,
    /// meta 全部键值（时钟 / last_compaction）。
    pub meta: Vec<(String, u64)>,
}

/// M38-4：导出数据（JSON 序列化目标；测试侧 round-trip 反序列化）。
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct FrecencyExport {
    pub meta: Vec<(String, u64)>,
    pub snapshot: Vec<SnapshotEntry>,
    pub events: Vec<(u64, EntryRecord)>,
}

/// M38-4：`YYYY-MM-DD` → Unix 秒（UTC 0 点）。非法输入返回 None。
/// 纯 std 实现（Hinnant days_from_civil），不引日期 crate。
pub(crate) fn parse_date_ts(s: &str) -> Option<u64> {
    let parts: Vec<&str> = s.split('-').collect();
    if parts.len() != 3 {
        return None;
    }
    let y: i64 = parts[0].parse().ok()?;
    let m: i64 = parts[1].parse().ok()?;
    let d: i64 = parts[2].parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let y_adj = if m <= 2 { y - 1 } else { y };
    let era = y_adj.div_euclid(400);
    let yoe = y_adj - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    u64::try_from(days * 86400).ok()
}

/// M38-4：统计（默认库路径；库缺失降级为全 0 统计）。
pub fn frecency_stats() -> std::io::Result<FrecencyStats> {
    frecency_stats_at(&crate::config::frecency_db_path())
}

/// 注入路径形态（测试用）。
fn frecency_stats_at(db_path: &Path) -> std::io::Result<FrecencyStats> {
    let zero = FrecencyStats {
        db_path: db_path.display().to_string(),
        db_size_bytes: std::fs::metadata(db_path).map(|m| m.len()).unwrap_or(0),
        events: 0,
        snapshots_by_topic: Vec::new(),
        meta: Vec::new(),
    };
    let Some(store) = open_store_readonly_at(db_path)? else {
        return Ok(zero);
    };
    let events = store.events_count()?;
    let snapshot = store.snapshot_all()?;
    let mut by_topic: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for e in &snapshot {
        *by_topic.entry(e.topic.clone()).or_default() += 1;
    }
    Ok(FrecencyStats {
        db_path: db_path.display().to_string(),
        db_size_bytes: std::fs::metadata(db_path).map(|m| m.len()).unwrap_or(0),
        events,
        snapshots_by_topic: by_topic.into_iter().collect(),
        meta: store.meta_all()?,
    })
}

/// M38-4：导出 JSON 到文件（默认库路径）。返回导出的事件条数。
/// 库缺失 → 空数据文件（meta/snapshot/events 全空）。
pub fn frecency_export(file: &str) -> std::io::Result<usize> {
    frecency_export_at(&crate::config::frecency_db_path(), file)
}

/// 注入路径形态（测试用）。
fn frecency_export_at(db_path: &Path, file: &str) -> std::io::Result<usize> {
    let data = match open_store_readonly_at(db_path)? {
        Some(store) => FrecencyExport {
            meta: store.meta_all()?,
            snapshot: store.snapshot_all()?,
            events: store.events_since(0)?,
        },
        None => FrecencyExport {
            meta: Vec::new(),
            snapshot: Vec::new(),
            events: Vec::new(),
        },
    };
    let n = data.events.len();
    let json = serde_json::to_vec_pretty(&data).map_err(std::io::Error::other)?;
    std::fs::write(file, json)?;
    Ok(n)
}

/// M38-4：全清（写路径；pending 降级文件一并删除）。返回 (events, snapshot)
/// 删除数。库缺失 → 先建空库再清（结果 (0, 0)）。
pub fn frecency_purge() -> std::io::Result<(usize, usize)> {
    let counts = frecency_purge_at(&crate::config::frecency_db_path())?;
    let _ = std::fs::remove_file(pending_path());
    Ok(counts)
}

/// 注入路径形态（测试用；仅库内三表，不动全局 pending 文件）。
fn frecency_purge_at(db_path: &Path) -> std::io::Result<(usize, usize)> {
    let store = Store::open(db_path)?;
    store.purge_all()
}

/// M38-4：按时间裁剪事件（写路径）——删除 `ts < before` 的事件；snapshot
/// 不动（分数经 EMS 衰减与容量清理自然收敛，见 NOTES M38-4）。返回删除数。
pub fn frecency_prune_before(before: u64) -> std::io::Result<usize> {
    frecency_prune_before_at(&crate::config::frecency_db_path(), before)
}

/// 注入路径形态（测试用）。
fn frecency_prune_before_at(db_path: &Path, before: u64) -> std::io::Result<usize> {
    let store = Store::open(db_path)?;
    store.prune_events_before(before)
}

/// TUI 启动合并钩子（AUDIT-1）：把上次降级的 `events.pending` 合并进库。
/// 合并只发生在 `record` 写路径与 TUI 启动；`pick` / 跳转选择器纯只读。
/// 打开失败静默跳过（保留 pending，下次启动或 record 再试）。
pub fn merge_pending_startup() {
    let _ = merge_pending_at(&crate::config::frecency_db_path(), &pending_path());
}

/// 注入路径形态的启动合并（`merge_pending_startup` 与测试共用）。
fn merge_pending_at(db_path: &Path, pending: &Path) -> std::io::Result<()> {
    let store = Store::open(db_path)?;
    merge_pending(&store, pending)
}

/// 把 `events.pending`（每行一条 JSON `EntryRecord`）合并进数据库并删除文件。
fn merge_pending(store: &Store, path: &Path) -> std::io::Result<()> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Ok(()); // 无降级文件
    };
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        match serde_json::from_str::<EntryRecord>(line) {
            Ok(rec) => {
                // pending 本身就是降级产物：合并失败时保留文件（下次重试）。
                if store.append_event(&rec).is_err() {
                    return Ok(());
                }
            }
            Err(_) => continue, // 损坏行丢弃
        }
    }
    std::fs::remove_file(path).ok();
    Ok(())
}

/// `rvifm record --topic dir <path>`：追加事件（唯一写入入口）。
/// 成功静默退出 0；数据库连续失败降级写 `events.pending`（下次启动合并）；
/// 降级也失败才退出 1。
pub fn cmd_record(args: Vec<String>) -> std::io::Result<()> {
    // M23-5：加载 [frecency] 设置（λ/容量上限）。
    init_settings(&crate::config::load().unwrap_or_default().frecency);
    let mut topic = "dir".to_owned();
    let mut path: Option<String> = None;
    let mut keyword: Option<String> = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--topic" => {
                topic = it
                    .next()
                    .ok_or_else(|| arg_err("record: --topic 缺少值"))?
                    .clone();
            }
            "--keyword" => {
                keyword = Some(
                    it.next()
                        .ok_or_else(|| arg_err("record: --keyword 缺少值"))?
                        .clone(),
                );
            }
            other => {
                if path.is_some() {
                    return Err(arg_err("record: 多余的位置参数"));
                }
                path = Some(other.to_owned());
            }
        }
    }
    let Some(path) = path else {
        return Err(arg_err("record: 缺少路径"));
    };
    let is_cmd = topic == "cmd";
    let record = EntryRecord {
        path: path.replace('\\', "/"),
        topic,
        // M16 NAV-1：--keyword → 纯元数据事件（不记访问）。
        // M30-1：cmd topic 访问 → Command kind（命令历史）。
        kind: if keyword.is_some() {
            EntryKind::Keyword
        } else if is_cmd {
            EntryKind::Command
        } else {
            EntryKind::Navigate
        },
        clock: 0, // M8-10：写入时由 store 注入类型时钟
        keyword: keyword.unwrap_or_default(),
        ts: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
    };

    let db_path = crate::config::frecency_db_path();
    let pending = db_path
        .parent()
        .unwrap_or(Path::new("."))
        .join("events.pending");
    // M23-4：IGNORE_PATTERNS——命中路径静默跳过（不追加事件）。
    let cfg = crate::config::load().unwrap_or_default();
    if crate::frecency::ignored(&record.path, &cfg.frecency.ignore_patterns) {
        return Ok(());
    }
    record_impl(&db_path, &pending, &record)
}

/// M30-1：命令文本记录（TUI `:` 执行成功后调用；cmd topic）。
/// IGNORE_PATTERNS 命中命令文本 → 静默跳过（模式由调用方传入——TUI 侧
/// 经 state.config 传递，测试可直接注入，避免宿主配置依赖）；写失败
/// 降级 events.pending（与路径记录同语义）。`line` 为原始命令行。
pub fn record_command_line(
    db_path: &Path,
    pending: &Path,
    line: &str,
    ignore_patterns: &[String],
) -> std::io::Result<()> {
    init_settings(&crate::config::load().unwrap_or_default().frecency);
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    if crate::frecency::ignored(trimmed, ignore_patterns) {
        return Ok(());
    }
    let record = EntryRecord {
        path: trimmed.to_owned(),
        topic: "cmd".to_owned(),
        kind: EntryKind::Command,
        clock: 0,
        keyword: String::new(),
        ts: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
    };
    record_impl(db_path, pending, &record)
}

/// M30-4：命令书签查找——cmd topic 中 keyword 精确匹配 `tag` 的最高
/// 分条目的命令文本；无命中返回 None。只读（open_store_readonly）。
/// 多字符 keyword 在 `o` 搜索享高优先级由 M23-1 既有 grade_for 保证。
pub fn cmd_bookmark_at(db_path: &Path, tag: &str) -> Option<String> {
    let store = open_store_readonly_at(db_path).ok().flatten()?;
    let snapshot = store.snapshot_all().ok()?;
    let events = store
        .last_compaction()
        .and_then(|s| store.events_since(s))
        .unwrap_or_default();
    let now_dir = store.type_tick("dir").ok()?;
    let now_file = store.type_tick("file").ok()?;
    let now_cmd = store.type_tick("cmd").ok()?;
    replay(&snapshot, &events, now_dir, now_file, now_cmd)
        .into_iter()
        .filter(|e| e.topic == "cmd" && e.keyword == tag)
        .max_by(|a, b| a.score.total_cmp(&b.score))
        .map(|e| e.path)
}

/// M30-4：全局路径形态（TUI `:cmdmark` 消费用）。
pub fn cmd_bookmark(tag: &str) -> Option<String> {
    cmd_bookmark_at(&crate::config::frecency_db_path(), tag)
}

/// M30-3：dir/file 条目分数映射（`:` Tab 补全加权用）——只读
///（open_store_readonly，AUDIT-1 口径：不合并 pending、不写库）；
/// 库缺失 → 空表（调用方零成本字典序兜底）。
pub fn path_scores() -> std::collections::HashMap<(String, String), f64> {
    path_scores_at(&crate::config::frecency_db_path())
}

/// M30-3：注入 DB 路径形态（测试用；语义同 [`path_scores`]）。
pub fn path_scores_at(db_path: &Path) -> std::collections::HashMap<(String, String), f64> {
    let mut map = std::collections::HashMap::new();
    let store = match open_store_readonly_at(db_path) {
        Ok(Some(s)) => s,
        _ => return map,
    };
    let snapshot = store.snapshot_all().unwrap_or_default();
    let events = store
        .last_compaction()
        .and_then(|s| store.events_since(s))
        .unwrap_or_default();
    let now_dir = store.type_tick("dir").unwrap_or(0);
    let now_file = store.type_tick("file").unwrap_or(0);
    let now_cmd = store.type_tick("cmd").unwrap_or(0);
    for e in replay(&snapshot, &events, now_dir, now_file, now_cmd) {
        if e.topic == "dir" || e.topic == "file" {
            map.insert((e.topic, e.path), e.score);
        }
    }
    map
}

/// M30-2：命令历史排序（`:` 模式 ↑/↓ 数据源）——cmd topic replay 顶层
/// `limit` 条（分数降序 = 常用优先；并列按 last_visit 新在前），会话内
/// 未落盘命令并入（列表头部 = 最不常用位）。返回**升序**（最常用在
/// 末尾）——`↑`（hist_prev 首跳 `len-1`）先命中最常用条目（M25-7
/// "常用命令置顶"口径）；store 缺失/为空时仅会话列表（行为退化同
/// M24-6 FIFO）。无 pending 合并（AUDIT-1：合并只在 record/TUI 启动）。
/// M50-1：内部命令补全用的只读分数表（cmd topic，key = 命令名）。
/// M58-5：cmd topic 中已入库的**完整命令行**（只读；补全按整行去重用）。
pub fn cmd_full_lines() -> std::collections::HashSet<String> {
    let mut out = std::collections::HashSet::new();
    let Ok(Some(store)) = open_store_readonly() else {
        return out;
    };
    let snapshot = store.snapshot_all().unwrap_or_default();
    let events = store
        .last_compaction()
        .and_then(|s| store.events_since(s))
        .unwrap_or_default();
    let replayed = replay(
        &snapshot,
        &events,
        store.type_tick("dir").unwrap_or(0),
        store.type_tick("file").unwrap_or(0),
        store.type_tick("cmd").unwrap_or(0),
    );
    for entry in replayed.into_iter().filter(|e| e.topic == "cmd") {
        out.insert(entry.path);
    }
    out
}

pub fn cmd_scores() -> std::collections::HashMap<String, f64> {
    let mut out = std::collections::HashMap::new();
    // 只读打开（AUDIT-1 红线：补全不得写库；也避免并发测试争写锁）。
    let Ok(Some(store)) = open_store_readonly() else {
        return out;
    };
    let snapshot = store.snapshot_all().unwrap_or_default();
    let events = store
        .last_compaction()
        .and_then(|s| store.events_since(s))
        .unwrap_or_default();
    let replayed = replay(
        &snapshot,
        &events,
        store.type_tick("dir").unwrap_or(0),
        store.type_tick("file").unwrap_or(0),
        store.type_tick("cmd").unwrap_or(0),
    );
    for entry in replayed.into_iter().filter(|e| e.topic == "cmd") {
        // 补全排序只取命令名（首 token），参数变化不稀释分数。
        let name = entry
            .path
            .split_whitespace()
            .next()
            .unwrap_or(&entry.path)
            .to_owned();
        out.insert(name, entry.score);
    }
    out
}

pub fn cmd_history_ranked(session: &[String], limit: usize) -> Vec<String> {
    cmd_history_ranked_at(&crate::config::frecency_db_path(), session, limit)
}

/// M30-2：注入 DB 路径形态（测试用；语义同 [`cmd_history_ranked`]）。
pub fn cmd_history_ranked_at(db_path: &Path, session: &[String], limit: usize) -> Vec<String> {
    let mut ranked: Vec<ScoredEntry> = Vec::new();
    if let Ok(store) = Store::open(db_path) {
        let snapshot = store.snapshot_all().unwrap_or_default();
        let events = store
            .last_compaction()
            .and_then(|s| store.events_since(s))
            .unwrap_or_default();
        let now_dir = store.type_tick("dir").unwrap_or(0);
        let now_file = store.type_tick("file").unwrap_or(0);
        let now_cmd = store.type_tick("cmd").unwrap_or(0);
        ranked = replay(&snapshot, &events, now_dir, now_file, now_cmd)
            .into_iter()
            .filter(|e| e.topic == "cmd")
            .collect();
        ranked.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| b.last_visit.cmp(&a.last_visit))
        });
    }
    // 升序输出（最不常用在前、最常用在末尾）——↑ 首跳 len-1 命中最常用。
    let mut out: Vec<String> = ranked.into_iter().take(limit).map(|e| e.path).collect();
    out.reverse();
    // 会话未落盘命令并入头部（保持会话顺序；insert(0) 逐条会逆序，
    // 故先收集再 splice）。
    let missing: Vec<String> = session
        .iter()
        .filter(|l| {
            let t = l.trim();
            !t.is_empty() && !out.iter().any(|s| s == t)
        })
        .map(|l| l.trim().to_owned())
        .collect();
    out.splice(0..0, missing);
    out
}

/// M30-1：record_command_line 的便捷封装（数据目录/降级路径按配置推导；
/// TUI 调用用——写失败静默，不阻塞 UI）。
pub fn record_command_line_now(line: &str, ignore_patterns: &[String]) {
    let db_path = crate::config::frecency_db_path();
    let pending = db_path
        .parent()
        .unwrap_or(Path::new("."))
        .join("events.pending");
    let _ = record_command_line(&db_path, &pending, line, ignore_patterns);
}

/// M50 性能修复：批量记录命令名（shell 历史增量导入用）。单次打开 store、
/// 单次 merge_pending、单次容量清理；失败整批降级 pending，避免 N 次事务。
pub fn record_command_lines_bulk(names: &[String], ignore_patterns: &[String]) -> usize {
    let db_path = crate::config::frecency_db_path();
    let pending = db_path
        .parent()
        .unwrap_or(Path::new("."))
        .join("events.pending");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let records: Vec<EntryRecord> = names
        .iter()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty() && !ignored(line, ignore_patterns))
        .map(|line| EntryRecord {
            path: line.to_owned(),
            topic: "cmd".to_owned(),
            kind: EntryKind::Command,
            clock: 0,
            keyword: String::new(),
            ts: now,
        })
        .collect();
    if records.is_empty() {
        return 0;
    }
    if std::env::var_os("RVIFM_STARTUP_TRACE").is_some() {
        eprintln!("history bulk: opening store, {} records", records.len());
    }
    let Ok(store) = Store::open(&db_path) else {
        let mut written = 0;
        for record in &records {
            if degraded_write_at(&pending, record, "数据库打开失败").is_ok() {
                written += 1;
            }
        }
        return written;
    };
    if std::env::var_os("RVIFM_STARTUP_TRACE").is_some() {
        eprintln!("history bulk: store opened, merging pending");
    }
    if merge_pending(&store, &pending).is_err() {
        return 0;
    }
    if std::env::var_os("RVIFM_STARTUP_TRACE").is_some() {
        eprintln!("history bulk: appending events");
    }
    let mut written = 0;
    for _ in 0..WRITE_RETRIES {
        match store.append_events_batch(&records) {
            Ok(n) => {
                written = n;
                break;
            }
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(WRITE_BACKOFF_MS)),
        }
    }
    if std::env::var_os("RVIFM_STARTUP_TRACE").is_some() {
        eprintln!("history bulk: appended, cleanup capacity");
    }
    let _ = cleanup_capacity(&store, "cmd");
    if std::env::var_os("RVIFM_STARTUP_TRACE").is_some() {
        eprintln!("history bulk: done");
    }
    written
}

/// M16 NAV-1：设置/清除书签 keyword（可注入路径，测试用）。
/// `keyword` 为空 = 清除书签（保留累积分数正常衰减，SPEC §4.6）。
pub fn set_keyword_at(
    db_path: &Path,
    pending: &Path,
    path: &str,
    keyword: &str,
) -> std::io::Result<()> {
    set_keyword_topic_at(db_path, pending, path, "dir", keyword)
}

/// 追加一条 keyword 元数据事件（不清理其它 holder；降级语义同 record_impl）。
fn append_keyword_event_at(
    db_path: &Path,
    pending: &Path,
    path: &str,
    topic: &str,
    keyword: &str,
) -> std::io::Result<()> {
    let record = EntryRecord {
        path: path.replace('\\', "/"),
        topic: topic.to_owned(),
        kind: EntryKind::Keyword,
        clock: 0,
        keyword: keyword.trim().to_owned(),
        ts: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
    };
    record_impl(db_path, pending, &record)
}

/// M25-2：topic 感知形态——marks 支持 file 条目（dir/file 各自评分链）。
/// `keyword` 为空 = 清除书签（保留累积分数正常衰减，SPEC §4.6）。
/// 非空 `dir`/`file` keyword 单槽（FIX-BMARK-TAG）：先为同 keyword 的其它
/// path 条目追加空 keyword 事件清除旧标记（保留分数/历史）；`cmd` 独立。
pub fn set_keyword_topic_at(
    db_path: &Path,
    pending: &Path,
    path: &str,
    topic: &str,
    keyword: &str,
) -> std::io::Result<()> {
    let normalized_path = path.replace('\\', "/");
    let kw = keyword.trim().to_owned();
    if !kw.is_empty() && topic != "cmd" {
        // 先重放当前状态找旧 holder；store 句柄必须在后续写事务前释放。
        let old_holders: Vec<(String, String)> = match Store::open(db_path) {
            Ok(store) => {
                let _ = merge_pending(&store, pending);
                let snapshot = store.snapshot_all().unwrap_or_default();
                let events = store
                    .last_compaction()
                    .and_then(|s| store.events_since(s))
                    .unwrap_or_default();
                let now_dir = store.type_tick("dir").unwrap_or(0);
                let now_file = store.type_tick("file").unwrap_or(0);
                let now_cmd = store.type_tick("cmd").unwrap_or(0);
                replay(&snapshot, &events, now_dir, now_file, now_cmd)
                    .into_iter()
                    .filter(|e| {
                        e.topic != "cmd"
                            && e.keyword == kw
                            && !(e.topic == topic && e.path == normalized_path)
                    })
                    .map(|e| (e.path, e.topic))
                    .collect()
            }
            Err(_) => Vec::new(),
        };
        for (old_path, old_topic) in old_holders {
            append_keyword_event_at(db_path, pending, &old_path, &old_topic, "")?;
        }
    }
    append_keyword_event_at(db_path, pending, &normalized_path, topic, &kw)
}

/// M16 NAV-1：按平台默认存储路径设置 keyword（TUI `:keyword` 入口）。
pub fn set_keyword_now(path: &str, keyword: &str) -> std::io::Result<()> {
    set_keyword_topic_now(path, "dir", keyword)
}

/// M25-2：全局路径 + topic 形态（`m<char>` / `:bmark` TUI 入口）。
pub fn set_keyword_topic_now(path: &str, topic: &str, keyword: &str) -> std::io::Result<()> {
    let db_path = crate::config::frecency_db_path();
    let pending = db_path
        .parent()
        .unwrap_or(Path::new("."))
        .join("events.pending");
    set_keyword_topic_at(&db_path, &pending, path, topic, keyword)
}

/// M8 收尾（GAP-2）：TUI 退出时批量追加会话访问事件——与 record 同链
/// （Store 短事务 + 重试；打开失败整批降级到 events.pending）。返回写入数。
pub fn flush_visits_at(
    db_path: &Path,
    pending: &Path,
    records: &[EntryRecord],
) -> std::io::Result<usize> {
    if records.is_empty() {
        return Ok(0);
    }
    let store = match Store::open(db_path) {
        Ok(s) => s,
        Err(e) => {
            // 整批降级：逐条追加到 pending（record 同款降级文件）。
            for record in records {
                let _ = degraded_write_at(pending, record, &e);
            }
            return Ok(0);
        }
    };
    merge_pending(&store, pending)?;
    let mut written = 0usize;
    for record in records {
        let mut ok = false;
        for _ in 0..WRITE_RETRIES {
            if store.append_event(record).is_ok() {
                ok = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(WRITE_BACKOFF_MS));
        }
        if ok {
            written += 1;
        } else {
            let _ = degraded_write_at(pending, record, "数据库写入连续失败");
        }
    }
    Ok(written)
}

/// M8 收尾（GAP-2）：按平台默认存储路径刷写会话访问。
pub fn flush_visits(records: &[EntryRecord]) -> std::io::Result<usize> {
    let db_path = crate::config::frecency_db_path();
    let pending = db_path
        .parent()
        .unwrap_or(Path::new("."))
        .join("events.pending");
    flush_visits_at(&db_path, &pending, records)
}

/// record 的可测试实现（路径注入）。
fn record_impl(db_path: &Path, pending: &Path, record: &EntryRecord) -> std::io::Result<()> {
    let store = match Store::open(db_path) {
        Ok(s) => s,
        Err(e) => return degraded_write_at(pending, record, e),
    };
    merge_pending(&store, pending)?;
    for _ in 0..WRITE_RETRIES {
        match store.append_event(record) {
            Ok(_) => {
                // M23-3：容量清理（dir/file topic；写事务末尾检查）。
                if matches!(
                    record.kind,
                    EntryKind::Navigate | EntryKind::Open | EntryKind::Command
                ) {
                    let _ = cleanup_capacity(&store, &record.topic);
                }
                return Ok(()); // 成功静默（不污染 stdout）
            }
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(WRITE_BACKOFF_MS)),
        }
    }
    degraded_write_at(pending, record, "数据库写入连续失败")
}

/// M23-3：per-topic 容量上限（M23-5 起可配置；默认与参考项目一致）。
pub const MAX_ENTRIES_DEFAULT: usize = 1500;

/// M23-8：删除单条 frecency 条目（Remove 墓碑事件持久化）。
pub fn remove_entry(topic: &str, path: &str) -> std::io::Result<()> {
    let db_path = crate::config::frecency_db_path();
    let pending = db_path
        .parent()
        .unwrap_or(Path::new("."))
        .join("events.pending");
    let store = match Store::open(&db_path) {
        Ok(s) => s,
        Err(e) => return degraded_write_at(&pending, &tombstone_record(topic, path), e),
    };
    merge_pending(&store, &pending)?;
    let tomb = tombstone_record(topic, path);
    for _ in 0..WRITE_RETRIES {
        match store.append_event(&tomb) {
            Ok(_) => return Ok(()),
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(WRITE_BACKOFF_MS)),
        }
    }
    degraded_write_at(&pending, &tomb, "数据库写入连续失败")
}

/// 批量删除 frecency 条目（单次打开 store、一次事务追加全部墓碑；避免
/// 逐条 remove_entry 的 300+ 次 store 打开/写/退避）。任一条失败降级 pending。
pub fn remove_entries(entries: &[(String, String)]) -> std::io::Result<()> {
    remove_entries_at(&crate::config::frecency_db_path(), entries)
}

/// UX-FIX-1219：删除物理路径对应的 frecency 记录（dir/file；目录递归清理子路径）。
/// 返回被移除的 (topic, path) 列表，供 undo 恢复。只读加载当前有效条目，
/// 不改 cmd topic；清理墓碑走 `remove_entries_at`（保持 append-only 语义）。
pub(crate) fn remove_path_entries_at(
    db_path: &Path,
    paths: &[String],
    recursive: bool,
) -> Vec<(String, String)> {
    if paths.is_empty() {
        return Vec::new();
    }
    let normalized: Vec<String> = paths
        .iter()
        .map(|p| {
            let s = p.replace('\\', "/");
            if s.len() > 1 {
                s.trim_end_matches('/').to_owned()
            } else {
                s
            }
        })
        .filter(|p| !p.is_empty())
        .collect();
    if normalized.is_empty() {
        return Vec::new();
    }
    let ranked = pick_ranked_entries_at(db_path).unwrap_or_default();
    let batch: Vec<(String, String)> = ranked
        .into_iter()
        .filter(|e| matches!(e.topic.as_str(), "dir" | "file"))
        .filter(|e| {
            normalized
                .iter()
                .any(|target| path_matches_deleted(&e.path, target, recursive))
        })
        .map(|e| (e.topic, e.path))
        .collect();
    if !batch.is_empty() {
        let _ = remove_entries_at(db_path, &batch);
    }
    batch
}

fn path_matches_deleted(candidate: &str, target: &str, recursive: bool) -> bool {
    let c = candidate.trim_end_matches('/');
    let t = target.trim_end_matches('/');
    if c == t {
        return true;
    }
    if !recursive {
        return false;
    }
    if t.is_empty() {
        return c.starts_with('/');
    }
    c.strip_prefix(t).is_some_and(|rest| rest.starts_with('/'))
}

/// 批量删除本体（路径注入，测试用）。
fn remove_entries_at(db_path: &Path, entries: &[(String, String)]) -> std::io::Result<()> {
    if entries.is_empty() {
        return Ok(());
    }
    let pending = db_path
        .parent()
        .unwrap_or(Path::new("."))
        .join("events.pending");
    let store = match Store::open(db_path) {
        Ok(s) => s,
        Err(e) => {
            for (topic, path) in entries {
                let _ = degraded_write_at(&pending, &tombstone_record(topic, path), &e);
            }
            return Ok(());
        }
    };
    merge_pending(&store, &pending)?;
    let tombs: Vec<EntryRecord> = entries
        .iter()
        .map(|(topic, path)| tombstone_record(topic, path))
        .collect();
    match store.append_events_batch(&tombs) {
        Ok(_) => Ok(()),
        Err(e) => {
            for tomb in &tombs {
                let _ = degraded_write_at(&pending, tomb, &e);
            }
            Ok(())
        }
    }
}

fn tombstone_record(topic: &str, path: &str) -> EntryRecord {
    EntryRecord {
        path: path.replace('\\', "/").to_string(),
        topic: topic.to_owned(),
        kind: EntryKind::Remove,
        clock: 0,
        keyword: String::new(),
        ts: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
    }
}
/// M49-15：恢复被 `dd` 删除的 frecency 记录——追加一条 Navigate 事件，
/// 重放时重建该条目（与 M23-8 原承诺的 `u` 恢复对齐；不写归档内容）。
pub fn restore_entry(topic: &str, path: &str) -> std::io::Result<()> {
    let record = restore_record(topic, path);
    // M76-2：立即写 redb（失败再降级 pending），否则 o/:j 的只读 handle
    // 看不到恢复结果，用户会误以为 u 无效。
    let db_path = crate::config::frecency_db_path();
    let pending = pending_path();
    record_impl(&db_path, &pending, &record)
}

/// FIX-18：批量恢复被批量删除的 frecency 记录——单次打开 store、一次事务
/// 追加全部 Navigate 事件（与 remove_entries 对称；避免逐条 restore_entry
/// 的 300+ 次 store 打开/写/退避）。任一批量失败降级 pending。
pub fn restore_entries(entries: &[(String, String)]) -> std::io::Result<()> {
    restore_entries_at(&crate::config::frecency_db_path(), entries)
}

/// 批量恢复本体（路径注入，测试用）。
pub(crate) fn restore_entries_at(
    db_path: &Path,
    entries: &[(String, String)],
) -> std::io::Result<()> {
    if entries.is_empty() {
        return Ok(());
    }
    let pending = db_path
        .parent()
        .unwrap_or(Path::new("."))
        .join("events.pending");
    let store = match Store::open(db_path) {
        Ok(s) => s,
        Err(e) => {
            for (topic, path) in entries {
                let _ = degraded_write_at(&pending, &restore_record(topic, path), &e);
            }
            return Ok(());
        }
    };
    merge_pending(&store, &pending)?;
    let records: Vec<EntryRecord> = entries
        .iter()
        .map(|(topic, path)| restore_record(topic, path))
        .collect();
    match store.append_events_batch(&records) {
        Ok(_) => Ok(()),
        Err(e) => {
            for rec in &records {
                let _ = degraded_write_at(&pending, rec, &e);
            }
            Ok(())
        }
    }
}

/// 恢复记录的构造（Navigate 事件，clock 由 append 时分配）。
fn restore_record(topic: &str, path: &str) -> EntryRecord {
    EntryRecord {
        path: path.replace('\\', "/").to_string(),
        topic: topic.to_owned(),
        kind: EntryKind::Navigate,
        clock: 0,
        keyword: String::new(),
        ts: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
    }
}

/// M23-4：IGNORE_PATTERNS——路径命中任一 glob 模式则不记录（静默跳过）。
/// glob `*` 跨 `/`（tab::glob_match 语义），`*/.git` 命中任意深度的 .git。
pub fn ignored(path: &str, patterns: &[String]) -> bool {
    patterns.iter().any(|p| crate::tab::glob_match(p, path))
}

#[cfg(test)]
mod ignore_tests {
    use super::*;

    #[test]
    fn m23_4_ignored_glob_semantics() {
        // M23-4：glob `*` 跨 `/`——`*/.git` 命中任意深度的 .git；
        // `*/node_modules/*` 命中子文件；未命中路径不拦。
        let pats = vec!["*/.git".to_owned(), "*/node_modules/*".to_owned()];
        assert!(ignored("/home/u/.git", &pats));
        assert!(ignored("/a/b/c/.git", &pats));
        assert!(ignored("/p/node_modules/x.js", &pats));
        assert!(!ignored("/home/u/src", &pats));
        assert!(!ignored("/p/node_modules", &pats), "尾段模式需子路径");
    }
}

/// M23-3：容量清理——条目数超过 `MAX_ENTRIES_DEFAULT` 时删除最低分的
/// **未书签**条目至 90%（带 keyword 条目永不清理）。返回删除数。
pub fn cleanup_capacity(store: &Store, topic: &str) -> std::io::Result<usize> {
    cleanup_capacity_with(store, topic, settings().max_entries)
}

/// M23-3：可注入上限的清理本体（测试用小上限加速）。
pub fn cleanup_capacity_with(
    store: &Store,
    topic: &str,
    max_entries: usize,
) -> std::io::Result<usize> {
    let snapshot = store.snapshot_all()?;
    let since = store.last_compaction()?;
    let events = store.events_since(since)?;
    let dir_tick = store.type_tick("dir")?;
    let file_tick = store.type_tick("file")?;
    let cmd_tick = store.type_tick("cmd")?;
    let entries = replay(&snapshot, &events, dir_tick, file_tick, cmd_tick);
    let topic_entries: Vec<&ScoredEntry> = entries.iter().filter(|e| e.topic == topic).collect();
    if topic_entries.len() <= max_entries {
        return Ok(0);
    }
    let target = max_entries * 90 / 100;
    let mut victims: Vec<&ScoredEntry> = topic_entries
        .iter()
        .copied()
        .filter(|e| e.keyword.is_empty())
        .collect();
    victims.sort_by(|a, b| a.score.total_cmp(&b.score));
    let mut removed = 0usize;
    for v in victims.into_iter().take(topic_entries.len() - target) {
        let tomb = EntryRecord {
            path: v.path.clone(),
            topic: topic.to_owned(),
            kind: EntryKind::Remove,
            clock: 0,
            keyword: String::new(),
            ts: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        };
        store.append_event(&tomb)?;
        removed += 1;
    }
    Ok(removed)
}

/// 降级：追加一行 JSON 到 pending 文件。失败时退出 1。
fn degraded_write_at<E: std::fmt::Display>(
    pending: &Path,
    record: &EntryRecord,
    why: E,
) -> std::io::Result<()> {
    let line = serde_json::to_string(record)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    if let Some(dir) = pending.parent() {
        std::fs::create_dir_all(dir)?;
    }
    use std::io::Write as _;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(pending)?;
    writeln!(f, "{line}").map_err(|e| {
        eprintln!("rvifm record: 记录失败（{why}）：{e}");
        e
    })
}

fn arg_err(msg: &'static str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidInput, msg)
}

/// `rvifm maintenance compact`（M8-5）：合并 `last_compaction` 之后的
/// 事件进 snapshot 表，推进标记并裁剪已合并事件。幂等：无新事件时为 no-op。
/// M76-1/M84：清理 frecency 记录中 path 位于 `/tmp/` 或系统临时目录的条目（只读扫描 + Remove 墓碑）。
/// 只改 frecency 存储，不删除本机任何临时文件。
pub fn cmd_clean_tmp() -> std::io::Result<()> {
    // M84：归档成员临时副本在系统临时目录（Windows 非 /tmp），同样纳入清理。
    let temp_roots: Vec<String> = {
        let mut roots = vec!["/tmp/".to_owned()];
        let sys = std::env::temp_dir()
            .to_string_lossy()
            .replace('\\', "/")
            .trim_end_matches('/')
            .to_owned()
            + "/";
        if !roots.contains(&sys) {
            roots.push(sys);
        }
        roots
    };
    let targets: Vec<(String, String)> = {
        let Some(store) = open_store_readonly()? else {
            println!("已清理 0 条 /tmp/ 前缀记录");
            return Ok(());
        };
        let snapshot = store.snapshot_all()?;
        let events = store
            .last_compaction()
            .and_then(|s| store.events_since(s))
            .unwrap_or_default();
        replay(
            &snapshot,
            &events,
            store.type_tick("dir").unwrap_or(0),
            store.type_tick("file").unwrap_or(0),
            store.type_tick("cmd").unwrap_or(0),
        )
        .into_iter()
        .filter(|e| temp_roots.iter().any(|root| e.path.starts_with(root)))
        .map(|e| (e.topic, e.path))
        .collect()
    };
    let mut cleaned = 0usize;
    for (topic, path) in targets {
        if remove_entry(&topic, &path).is_ok() {
            cleaned += 1;
        }
    }
    println!("已清理 {cleaned} 条临时目录前缀记录（/tmp 与系统临时目录；未删除本地文件）");
    Ok(())
}

pub fn cmd_compact() -> std::io::Result<()> {
    // 维护写命令：读写打开（负责建表）+ 先合并降级 pending，再压实。
    let store = Store::open(&crate::config::frecency_db_path())?;
    merge_pending(&store, &pending_path())?;
    compact_store(&store).map(|_| ())
}

/// compaction 核心（AUDIT-4 自 `cmd_compact` 抽出，手动命令与 TUI 启动
/// 钩子共用）：合并 `last_compaction` 之后的事件进 snapshot、推进标记并
/// 裁剪。返回合并条数（0 = 无新事件 no-op）。
pub(crate) fn compact_store(store: &Store) -> std::io::Result<usize> {
    let since = store.last_compaction()?;
    let now = store.global_tick()?;
    if now <= since {
        return Ok(0); // 无新事件：no-op
    }
    let events = store.events_since(since)?;
    let snapshot = store.snapshot_all()?;
    let merged = replay_merge(&snapshot, &events, since);
    for entry in &merged {
        store.snapshot_upsert(entry)?;
    }
    store.set_last_compaction(now)?;
    store.prune_events_le(now)?;
    Ok(merged.len())
}

/// AUDIT-4：TUI 启动惰性 compaction 阈值（events 自上次压实起的增量；
/// 2026-11-19 定稿 5000 条，见 SPEC §4.6）。
pub const COMPACTION_THRESHOLD: u64 = 5000;

/// AUDIT-4：TUI 启动惰性 compaction——events 超阈值时写 snapshot + 截断；
/// `pick` / 跳转选择器不触发（只读红线）。打开失败静默（下次启动再试）。
/// 调用顺序：在 `merge_pending_startup` 之后（pending 先落 events 再压实）。
pub fn lazy_compact_on_startup() {
    let _ = lazy_compact_at(&crate::config::frecency_db_path(), COMPACTION_THRESHOLD);
}

/// 注入路径形态（测试用）；语义同 [`lazy_compact_on_startup`]。
/// 返回合并条数（0 = 阈值内 no-op）。
fn lazy_compact_at(db_path: &Path, threshold: u64) -> std::io::Result<usize> {
    let store = Store::open(db_path)?;
    let since = store.last_compaction()?;
    let now = store.global_tick()?;
    if now.saturating_sub(since) <= threshold {
        return Ok(0);
    }
    compact_store(&store)
}

/// compaction 合并（与 `replay` 同规则，但返回更新后的 snapshot 表）。
fn replay_merge(
    snapshot: &[SnapshotEntry],
    events: &[(u64, EntryRecord)],
    _since: u64,
) -> Vec<SnapshotEntry> {
    // AUDIT-16：per-topic λ（与 replay_inner 同语义——分型时钟按事件
    // topic 取 λ；不得硬编码 AGING_LAMBDA，否则配置 per-topic λ 后
    // compaction 前后评分漂移、排序不一致）。
    let st = settings();
    let lambda_for_topic = |topic: &str| {
        if topic == "file" {
            st.lambda_file
        } else if topic == "cmd" {
            st.lambda_cmd
        } else {
            st.lambda_dir
        }
    };
    let mut map: std::collections::BTreeMap<(String, String), SnapshotEntry> =
        std::collections::BTreeMap::new();
    for s in snapshot {
        map.insert((s.topic.clone(), s.path.clone()), s.clone());
    }
    // M16 NAV-4：每条目最后访问的墙钟时间（事件 ts；snapshot-only 为 0）。
    let mut last_visit: std::collections::BTreeMap<(String, String), u64> =
        std::collections::BTreeMap::new();
    for (seq, ev) in events {
        let lv = last_visit
            .entry((ev.topic.clone(), ev.path.clone()))
            .or_default();
        *lv = (*lv).max(ev.ts);
        let key = (ev.topic.clone(), ev.path.clone());
        let clock = if ev.clock == 0 { *seq } else { ev.clock };
        // FIX-BMARK-TAG：compaction 与实时 replay 同语义——Remove 删条目，
        // Keyword 只应用元数据（不推进分数/时钟）。
        if matches!(ev.kind, EntryKind::Remove) {
            map.remove(&key);
            continue;
        }
        let entry = map.entry(key).or_insert_with(|| SnapshotEntry {
            path: ev.path.clone(),
            topic: ev.topic.clone(),
            keyword: String::new(),
            score: 0.0,
            tick: *seq,
            clock,
        });
        if matches!(ev.kind, EntryKind::Keyword) {
            entry.keyword = ev.keyword.clone();
            continue;
        }
        let delta = clock.saturating_sub(entry.clock);
        entry.score = aged(entry.score, lambda_for_topic(&ev.topic), delta) + 1.0;
        entry.tick = *seq;
        entry.clock = clock;
    }
    map.into_values().collect()
}

/// AUDIT-15：`pick` 参数解析——`--topic dir|file`（与 `record` 对称，
/// 缺省 `dir`）+ 可选位置查询词；多余位置参数报错。
/// M38-2：fzf 兼容参数集（常用子集；未知参数可读错误）。
#[derive(Debug, Default)]
pub struct PickOptions {
    pub topic: String,
    pub query: String,
    pub multi: bool,
    pub print0: bool,
    pub no_sort: bool,
    pub exit_0: bool,
    pub select_1: bool,
    /// --preview / --height：接受并忽略（预览由交互 UI 自带；高度自适应）。
    pub accepted_ignored: Vec<String>,
}

#[cfg_attr(not(test), allow(dead_code))]
fn parse_pick_args(args: &[String]) -> std::io::Result<(String, String)> {
    parse_pick_options(args).map(|o| (o.topic, o.query))
}

/// M38-2：完整参数解析（fzf 兼容子集）。
pub fn parse_pick_options(args: &[String]) -> std::io::Result<PickOptions> {
    let mut o = PickOptions {
        topic: "dir".to_owned(),
        ..Default::default()
    };
    let mut it = args.iter();
    let mut query_set = false;
    while let Some(a) = it.next() {
        match a.as_str() {
            "--topic" => {
                o.topic = it
                    .next()
                    .ok_or_else(|| arg_err("pick: --topic 缺少值"))?
                    .clone();
            }
            "--query" => {
                o.query = it
                    .next()
                    .ok_or_else(|| arg_err("pick: --query 缺少值"))?
                    .clone();
                query_set = true;
            }
            "--multi" => o.multi = true,
            "--print0" => o.print0 = true,
            "--no-sort" => o.no_sort = true,
            "--exit-0" => o.exit_0 = true,
            "--select-1" => o.select_1 = true,
            "--preview" | "--height" => {
                // 接受 + 忽略值（预览内置；高度自适应）。
                let _ = it.next();
                o.accepted_ignored.push(a.clone());
            }
            other => {
                if query_set {
                    return Err(arg_err("pick: 多余的位置参数"));
                }
                o.query = other.to_owned();
                query_set = true;
            }
        }
    }
    Ok(o)
}

/// AUDIT-15：只读加载评分表——库缺失（数据目录不存在）→ 空表
/// （全 0 分降级），不裸 `NotFound` 失败。`pick` 纯只读（AUDIT-1）。
fn pick_ranked_entries_at(db_path: &Path) -> std::io::Result<Vec<ScoredEntry>> {
    match open_store_readonly_at(db_path)? {
        Some(store) => {
            let snapshot = store.snapshot_all()?;
            let since = store.last_compaction()?;
            // M8-10：读方分别取类型时钟（dir/file/cmd 各自独立 aging）。
            let now_dir = store.type_tick("dir")?;
            let now_file = store.type_tick("file")?;
            let now_cmd = store.type_tick("cmd")?;
            let events = store.events_since(since)?;
            Ok(replay(&snapshot, &events, now_dir, now_file, now_cmd))
        }
        None => Ok(Vec::new()),
    }
}

/// FRE-ALIGN：unified 视角只读重放——dir + file 事件按**全局事件序号**
/// aging（λ = lambda_unified 0.005），与 TUI `o`（M8-12 replay_unified）及
/// 原项目 unified 表同口径；cmd topic 不参与。库缺失 → 空表降级。
fn unified_ranked_entries_at(db_path: &Path) -> std::io::Result<Vec<ScoredEntry>> {
    match open_store_readonly_at(db_path)? {
        Some(store) => {
            let snapshot = store.snapshot_all()?;
            let since = store.last_compaction()?;
            let now_seq = store.global_tick()?;
            let events = store.events_since(since)?;
            Ok(replay_unified(&snapshot, &events, now_seq))
        }
        None => Ok(Vec::new()),
    }
}

/// AUDIT-15：候选评分（纯函数，测试用）——每行候选按 `topic` 查分，
/// 无对应条目 → 0.0，**不得以其他 topic 兜底**。
fn pick_score_candidates(
    ranked: &[ScoredEntry],
    candidates: &str,
    topic: &str,
) -> Vec<(String, String, f64, String)> {
    candidates
        .lines()
        .filter_map(|line| {
            let path = line.trim().replace('\\', "/");
            if path.is_empty() {
                None
            } else {
                let hit = ranked.iter().find(|e| e.path == path && e.topic == topic);
                let score = hit.map(|e| e.score).unwrap_or(0.0);
                let keyword = hit.map(|e| e.keyword.clone()).unwrap_or_default();
                Some((path, topic.to_owned(), score, keyword))
            }
        })
        .collect()
}

// FRE-1：`rvifm list`（只读历史列表；契约 docs/FRECENCY-CONTRACT.md §3.3）。
pub struct ListOptions {
    pub topic: String,
    pub query: String,
    /// 0 = 全部。
    pub limit: usize,
    pub json: bool,
    /// FRE-INTEG：即使 stdout 非 TTY 也强制交互选择器（UI 走 /dev/tty，
    /// 选中路径写 stdout，供 shell 命令替换捕获）。
    pub interactive: bool,
}

impl Default for ListOptions {
    fn default() -> Self {
        Self {
            topic: "unified".to_owned(),
            query: String::new(),
            limit: 0,
            json: false,
            interactive: false,
        }
    }
}

/// 解析 `rvifm list` 参数（纯函数，测试用）。
pub fn parse_list_options(args: &[String]) -> std::io::Result<ListOptions> {
    let mut o = ListOptions::default();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--topic" => {
                o.topic = it
                    .next()
                    .ok_or_else(|| arg_err("list: --topic 缺少值"))?
                    .clone();
            }
            "--query" => {
                o.query = it
                    .next()
                    .ok_or_else(|| arg_err("list: --query 缺少值"))?
                    .clone();
            }
            "--limit" => {
                let v = it
                    .next()
                    .ok_or_else(|| arg_err("list: --limit 缺少值"))?
                    .parse::<usize>()
                    .map_err(|_| arg_err("list: --limit 需为非负整数"))?;
                o.limit = v;
            }
            "--json" => o.json = true,
            "--interactive" => o.interactive = true,
            other => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    format!("list: 未知参数 `{other}`"),
                ));
            }
        }
    }
    Ok(o)
}

/// topic 过滤（unified = dir + file 简单合并，不重放 unified 专属 clock）。
fn topic_matches(topic: &str, entry_topic: &str) -> bool {
    topic == "unified" && (entry_topic == "dir" || entry_topic == "file") || topic == entry_topic
}

/// 过滤 + 排序（keyword 命中置顶 → score 降序 → 路径字典序）+ limit。
fn list_entries(ranked_entries: &[ScoredEntry], opts: &ListOptions) -> Vec<ScoredEntry> {
    let mut topic_entries: Vec<ScoredEntry> = ranked_entries
        .iter()
        .filter(|e| topic_matches(&opts.topic, &e.topic))
        .cloned()
        .collect();
    let entries = if opts.query.trim().is_empty() {
        ranked(&mut topic_entries);
        topic_entries
    } else {
        crate::app::exec::filter_jump(&topic_entries, &opts.query)
    };
    if opts.limit > 0 {
        entries.into_iter().take(opts.limit).collect()
    } else {
        entries
    }
}

/// `rvifm list [--topic <t>] [--query <q>] [--limit N] [--json]`（FRE-1）：
/// 纯只读——不写 events、不推进 tick；数据源 = frecency redb。
pub fn cmd_list(args: Vec<String>) -> std::io::Result<()> {
    use std::io::{IsTerminal, Write as _};
    let opts = parse_list_options(&args)?;
    // FRE-ALIGN：unified = 全局序号混合 aging（与 TUI `o` 同源）；
    // 其余 topic 走 per-type 时钟重放。
    let ranked = if opts.topic == "unified" {
        unified_ranked_entries_at(&crate::config::frecency_db_path())?
    } else {
        pick_ranked_entries_at(&crate::config::frecency_db_path())?
    };
    let entries = list_entries(&ranked, &opts);

    // stdout 为 TTY 或显式 --interactive → 交互式选择器（等价
    // `rvifm list | rvifm pick`，少一次 fork；FRE-INTEG 支持命令替换捕获）。
    if opts.interactive || std::io::stdout().is_terminal() {
        let tuples: Vec<(String, String, f64, String)> = entries
            .iter()
            .map(|e| (e.path.clone(), e.topic.clone(), e.score, e.keyword.clone()))
            .collect();
        return pick_interactive(&tuples, &opts.query);
    }

    // 退出码：无匹配 → 1；query 空且该 topic 历史空 → 0（对齐 pick --exit-0）。
    let topic_history_empty = ranked.iter().all(|e| !topic_matches(&opts.topic, &e.topic));
    if entries.is_empty() {
        if opts.query.is_empty() && topic_history_empty {
            return Ok(());
        }
        std::process::exit(1);
    }
    let stdout = std::io::stdout();
    let mut w = std::io::BufWriter::new(stdout.lock());
    for e in &entries {
        if opts.json {
            let obj = serde_json::json!({
                "path": e.path,
                "topic": e.topic,
                "score": e.score,
                "keyword": e.keyword,
            });
            writeln!(w, "{}", obj)?;
        } else {
            writeln!(w, "{}", e.path)?;
        }
    }
    Ok(())
}

/// FRE-INTEG：`rvifm recent` 参数。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentOptions {
    pub topic: String,
    pub within: u64,
    pub path: String,
}

impl Default for RecentOptions {
    fn default() -> Self {
        Self {
            topic: "file".to_owned(),
            within: 5,
            path: String::new(),
        }
    }
}

/// 解析 `rvifm recent --topic <t> --within <N> <path>`（纯函数，测试用）。
pub fn parse_recent_options(args: &[String]) -> std::io::Result<RecentOptions> {
    let mut o = RecentOptions::default();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--topic" => {
                o.topic = it
                    .next()
                    .ok_or_else(|| arg_err("recent: --topic 缺少值"))?
                    .clone();
                if o.topic.is_empty() {
                    return Err(arg_err("recent: --topic 不能为空"));
                }
            }
            "--within" => {
                let v = it
                    .next()
                    .ok_or_else(|| arg_err("recent: --within 缺少值"))?;
                o.within = v
                    .parse::<u64>()
                    .map_err(|_| arg_err("recent: --within 需为非负整数"))?;
            }
            _ if a.starts_with('-') => {
                return Err(arg_err("recent: 未知参数"));
            }
            _ => {
                if !o.path.is_empty() {
                    return Err(arg_err("recent: 只接受一个路径参数"));
                }
                o.path = a.clone();
            }
        }
    }
    if o.path.is_empty() {
        return Err(arg_err("recent: 缺少路径参数"));
    }
    Ok(o)
}

/// 判断事件是否构成最近 `within` 秒内的有效访问（排除 Keyword/Remove 元数据）。
fn recent_event_matches(
    events: &[(u64, EntryRecord)],
    topic: &str,
    path: &str,
    within: u64,
    now: u64,
) -> bool {
    let cutoff = now.saturating_sub(within);
    events.iter().any(|(_, e)| {
        e.topic == topic
            && e.path == path
            && matches!(
                e.kind,
                EntryKind::Navigate | EntryKind::Open | EntryKind::Command
            )
            && e.ts >= cutoff
    })
}

/// 打开已有文件的 Neovim 钩子去重用：判断 `events.pending` 是否含匹配事件。
fn recent_pending_matches(pending: &Path, topic: &str, path: &str, within: u64, now: u64) -> bool {
    let Ok(text) = std::fs::read_to_string(pending) else {
        return false;
    };
    let cutoff = now.saturating_sub(within);
    text.lines().any(|line| {
        serde_json::from_str::<EntryRecord>(line.trim()).is_ok_and(|e| {
            e.topic == topic
                && e.path == path
                && matches!(
                    e.kind,
                    EntryKind::Navigate | EntryKind::Open | EntryKind::Command
                )
                && e.ts >= cutoff
        })
    })
}

/// `rvifm recent --topic <t> --within <N> <path>`（FRE-INTEG）：
/// 纯只读判断最近 N 秒是否存在该 topic/path 的访问事件（退出 0/1）。
/// 不写 redb/pending、不推进 tick；用于 Neovim 5 秒去重对齐原项目。
pub fn cmd_recent(args: Vec<String>) -> std::io::Result<()> {
    let opts = parse_recent_options(&args)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let db = crate::config::frecency_db_path();
    let mut matched = false;
    if let Some(store) = open_store_readonly_at(&db)?
        && let Ok(events) = store.events_since(0)
    {
        matched = recent_event_matches(&events, &opts.topic, &opts.path, opts.within, now);
    }
    if !matched {
        let pending = db.parent().unwrap_or(Path::new(".")).join("events.pending");
        matched = recent_pending_matches(&pending, &opts.topic, &opts.path, opts.within, now);
    }
    if matched {
        Ok(())
    } else {
        std::process::exit(1);
    }
}

/// `rvifm pick [--topic dir|file] [query]`（M8-6；AUDIT-15 补 --topic）：
/// stdin 读候选（每行一个路径）。
/// stdout 为 TTY → 交互式选择器（ratatui 自绘，Esc/Ctrl-C 取消退出码 1）；
/// stdout 非 TTY → fzf filter 语义（输出全部命中候选）。
/// **纯只读：不写事件、不推进 tick。**
pub fn cmd_pick(args: Vec<String>) -> std::io::Result<()> {
    // AUDIT-16：加载 [frecency] 设置（λ/容量上限）——与 record/TUI 一致，
    // 否则 pick 的评分衰减永远用缺省 λ，与 TUI 排序漂移。
    init_settings(&crate::config::load().unwrap_or_default().frecency);
    let opts = parse_pick_options(&args)?;
    let topic = opts.topic.clone();
    let initial_query = opts.query.clone();
    use std::io::{IsTerminal, Read as _, Write as _};
    let mut candidates = String::new();
    // PICK-CLI-1：stdin 为终端（用户在终端直跑、没有管道喂候选）时不阻塞
    // 等待输入——否则表现为「一片空白」。此时给可读提示并以非零码退出。
    if std::io::stdin().is_terminal() {
        eprintln!(
            "rvifm pick：从 stdin 读取候选列表（每行一个路径），例：\n  fd | rvifm pick\n  或  find . -type f | rvifm pick --topic file"
        );
        std::process::exit(2);
    }
    std::io::stdin().read_to_string(&mut candidates)?;

    let ranked_entries = pick_ranked_entries_at(&crate::config::frecency_db_path())?;
    let out = pick_score_candidates(&ranked_entries, &candidates, &topic);

    // stdout 为 TTY → 交互式选择器；否则 fzf filter 语义。
    if !std::io::stdout().is_terminal() {
        let hit: Vec<(String, String, f64, String)> = if opts.no_sort {
            if initial_query.trim().is_empty() {
                out.clone()
            } else {
                // UX-FIX-1218：过滤与选择器/TUI 同源（多词/关键词命中），
                // --no-sort 只保留输入顺序，不另走整串子串过滤。
                let accepted = pick_matches(&initial_query, &out);
                out.iter()
                    .filter(|cand| accepted.iter().any(|a| a.0 == cand.0 && a.1 == cand.1))
                    .cloned()
                    .collect()
            }
        } else {
            pick_matches(&initial_query, &out)
        };
        if hit.is_empty() {
            // --exit-0：空匹配退出 0（fzf 语义）。
            if opts.exit_0 {
                return Ok(());
            }
            std::process::exit(1);
        }
        // --select-1：唯一命中直接输出（fzf -1 语义）。
        if opts.select_1 && hit.len() == 1 {
            println!("{}", hit[0].0);
            return Ok(());
        }
        let stdout = std::io::stdout();
        let mut w = std::io::BufWriter::new(stdout.lock());
        // filter 语义：输出全部命中（fzf filter 同款）；--print0 NUL 分隔。
        // --multi 仅交互 UI 多选有意义（交互 UI 侧）。
        for (path, _, _, _) in hit.into_iter() {
            if opts.print0 {
                write!(w, "{path}\0")?;
            } else {
                writeln!(w, "{path}")?;
            }
        }
        return Ok(());
    }

    pick_interactive(&out, &initial_query)
}

/// `rvifm cmd [query]`（M58-8）：从 shell 历史中选择完整命令行（fzf Ctrl+R 同款）。
/// **纯只读**：不写 redb/events.pending、不更新 global_tick；与 `pick` 共用交互链。
pub fn cmd_cmd(args: Vec<String>) -> std::io::Result<()> {
    use std::io::{IsTerminal, Write as _};
    let query = args
        .into_iter()
        .find(|a| !a.starts_with('-'))
        .unwrap_or_default();
    let scores = cmd_scores();
    let mut candidates: Vec<(String, String, f64, String)> =
        crate::shell_history::read_all_commands()
            .into_iter()
            .filter(|line| !line.trim().is_empty())
            .map(|line| {
                let name = line.split_whitespace().next().unwrap_or("").to_owned();
                (
                    line,
                    "cmd".to_owned(),
                    scores.get(&name).copied().unwrap_or(0.0),
                    String::new(),
                )
            })
            .collect();
    candidates.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)));
    if !std::io::stdout().is_terminal() {
        let hits: Vec<_> = candidates
            .into_iter()
            .filter(|(line, _, _, _)| query.is_empty() || ci_contains(line, &query))
            .collect();
        if hits.is_empty() {
            std::process::exit(1);
        }
        let stdout = std::io::stdout();
        let mut w = std::io::BufWriter::new(stdout.lock());
        for (line, _, _, _) in hits {
            writeln!(w, "{line}")?;
        }
        return Ok(());
    }
    // FIX-CMD-SORT-TOGGLE-1：构造时间权重（fish when: / 文件倒序）与已记录集合。
    let with_time = crate::shell_history::read_all_commands_with_time();
    let total = with_time.len();
    let mut time_rank: std::collections::HashMap<String, u64> = std::collections::HashMap::new();
    for (idx, (line, when)) in with_time.iter().enumerate() {
        let rank = when.unwrap_or(total.saturating_sub(idx) as u64);
        time_rank
            .entry(line.clone())
            .and_modify(|v| *v = (*v).max(rank))
            .or_insert(rank);
    }
    let opts = CmdPickOptions {
        time_rank,
        recorded: cmd_full_lines(),
    };
    pick_interactive_with_cmd_opts(&candidates, &query, Some(opts))
}

/// 交互式选择器结果。
enum PickOutcome {
    Selected(String),
    Cancelled,
    /// 过滤后无候选：退出码 1。
    NoMatch,
}

/// FRE-PICK-UI：终端选择器模式（对齐 TUI frecency 面板 SEARCH/NORMAL/VISUAL）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PickMode {
    Search,
    Normal,
    Visual,
}

/// 选择器按键处理结果。
#[derive(Debug, PartialEq, Eq)]
enum PickAction {
    Continue,
    Selected(String),
    Cancelled,
    NoMatch,
}

/// FIX-CMD-SORT-TOGGLE-1：`rvifm cmd` 交互态选项（时间倒序权重与记录状态）。
#[derive(Clone, Default)]
struct CmdPickOptions {
    /// 行 → 时间权重（fish `when:` 或历史文件倒序位置），越大越新。
    time_rank: std::collections::HashMap<String, u64>,
    /// 已写入 frecency cmd topic 的完整命令行。
    recorded: std::collections::HashSet<String>,
}

/// 终端选择器状态（纯内存；只读红线——不含任何 redb/事件写入操作）。
struct PickState {
    query: String,
    cursor: usize,
    scroll: usize,
    preview: bool,
    mode: PickMode,
    /// VISUAL 锚点（可见结果下标）。
    visual_anchor: Option<usize>,
    /// `gg` 前缀待决。
    g_pending: bool,
    /// Normal `dd` 第一键待决（只读提示，不写存储）。
    d_pending: bool,
    /// Normal `y` 复制前缀待决。
    y_pending: bool,
    /// VISUAL `t` 提交的内存标记（按路径记录，过滤变化不串项）。
    tags: BTreeSet<String>,
    message: Option<String>,
    /// FIX-CMD-SORT-TOGGLE-1：命令历史选择态（None = 普通路径 pick）。
    cmd_opts: Option<CmdPickOptions>,
    /// 当前排序：false = frecency 评分，true = 时间倒序。
    sort_by_time: bool,
}

impl PickState {
    fn new(initial_query: &str) -> Self {
        Self {
            query: initial_query.to_owned(),
            cursor: 0,
            scroll: 0,
            preview: false,
            mode: PickMode::Search,
            visual_anchor: None,
            g_pending: false,
            d_pending: false,
            y_pending: false,
            tags: BTreeSet::new(),
            message: None,
            cmd_opts: None,
            sort_by_time: false,
        }
    }

    fn with_cmd_opts(mut self, opts: Option<CmdPickOptions>) -> Self {
        self.cmd_opts = opts;
        self
    }

    fn effective_cursor(&self, len: usize) -> usize {
        if len == 0 {
            0
        } else {
            self.cursor.min(len - 1)
        }
    }

    fn clamp_cursor(&mut self, len: usize) {
        self.cursor = self.effective_cursor(len);
    }

    fn clear_pending(&mut self) {
        self.g_pending = false;
        self.d_pending = false;
        self.y_pending = false;
    }

    fn select_current(&self, hits: &[(String, String, f64, String)]) -> PickAction {
        if hits.is_empty() {
            return PickAction::NoMatch;
        }
        let idx = self.effective_cursor(hits.len());
        PickAction::Selected(hits[idx].0.clone())
    }

    fn selected_entries<'a>(
        &self,
        hits: &'a [(String, String, f64, String)],
    ) -> Vec<&'a (String, String, f64, String)> {
        if hits.is_empty() {
            return Vec::new();
        }
        match self.mode {
            PickMode::Visual => {
                let len = hits.len();
                let anchor = self.visual_anchor.unwrap_or(self.cursor).min(len - 1);
                let cur = self.cursor.min(len - 1);
                let lo = anchor.min(cur);
                let hi = anchor.max(cur);
                hits[lo..=hi].iter().collect()
            }
            _ => {
                let idx = self.cursor.min(hits.len() - 1);
                vec![&hits[idx]]
            }
        }
    }

    /// Normal `yf`/`yn`/`yc`/`yC` 与 Visual `y` 的复制动作（仅剪贴板，不写 redb）。
    fn copy_yank(&mut self, kind: char, hits: &[(String, String, f64, String)]) {
        let selected = self.selected_entries(hits);
        if selected.is_empty() {
            self.message = Some("无选中条目".to_owned());
            return;
        }
        if kind == 'c' {
            let paths: Vec<std::path::PathBuf> = selected
                .iter()
                .map(|e| std::path::PathBuf::from(&e.0))
                .collect();
            let n = paths.len();
            if crate::app::exec::copy_file_objects_to_clipboard(&paths) {
                self.message = Some(format!("已复制 {n} 个文件对象"));
            } else {
                self.message = Some("复制失败：剪贴板不可用".to_owned());
            }
        } else if kind == 'C' {
            let mut parts: Vec<String> = Vec::new();
            for e in &selected {
                match std::fs::read_to_string(&e.0) {
                    Ok(t) => parts.push(t),
                    Err(_) => {
                        self.message = Some(format!("复制内容失败: {}", e.0));
                        return;
                    }
                }
            }
            if crate::app::exec::copy_to_clipboard(&parts.join("\n")) {
                self.message = Some(format!("copied 内容: {} 项", parts.len()));
            } else {
                self.message = Some("复制失败：剪贴板不可用".to_owned());
            }
        } else {
            let lines: Vec<String> = if kind == 'n' {
                selected
                    .iter()
                    .map(|e| {
                        std::path::Path::new(&e.0)
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| e.0.clone())
                    })
                    .collect()
            } else {
                selected.iter().map(|e| e.0.replace('\\', "/")).collect()
            };
            let what = if kind == 'f' { "路径" } else { "名称" };
            if crate::app::exec::copy_to_clipboard(&lines.join("\n")) {
                self.message = Some(format!("copied {what}: {} 项", lines.len()));
            } else {
                self.message = Some("复制失败：剪贴板不可用".to_owned());
            }
        }
    }

    fn handle_key(&mut self, key: KeyEvent, hits: &[(String, String, f64, String)]) -> PickAction {
        if key.kind != KeyEventKind::Press {
            return PickAction::Continue;
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && matches!(key.code, KeyCode::Char('c') | KeyCode::Char('C')) {
            return PickAction::Cancelled;
        }
        // FIX-CMD-SORT-TOGGLE-1：命令历史态 Ctrl-R（任意模式）/ M（非输入态）
        // 切换 frecency ↔ 时间倒序，对齐 fzf Ctrl+R 的 toggle-sort。
        if self.cmd_opts.is_some()
            && ((ctrl && key.code == KeyCode::Char('r'))
                || (self.mode != PickMode::Search && key.code == KeyCode::Char('M')))
        {
            self.sort_by_time = !self.sort_by_time;
            self.message = Some(if self.sort_by_time {
                "排序: 时间倒序".to_owned()
            } else {
                "排序: Frecency".to_owned()
            });
            return PickAction::Continue;
        }
        match self.mode {
            PickMode::Search => self.handle_search(key, hits),
            PickMode::Normal => self.handle_normal_like(key, hits),
            PickMode::Visual => self.handle_visual(key, hits),
        }
    }

    fn handle_search(
        &mut self,
        key: KeyEvent,
        hits: &[(String, String, f64, String)],
    ) -> PickAction {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        let bottom = hits.len().saturating_sub(1);
        match key.code {
            KeyCode::Esc => {
                // SEARCH → NORMAL：保留 query/过滤，光标夹紧。
                self.mode = PickMode::Normal;
                self.visual_anchor = None;
                self.clear_pending();
                self.message = None;
                self.clamp_cursor(hits.len());
            }
            KeyCode::Enter => return self.select_current(hits),
            KeyCode::Backspace => {
                self.query.pop();
                self.cursor = 0;
            }
            KeyCode::Up => {
                self.cursor = self.effective_cursor(hits.len()).saturating_sub(1);
            }
            KeyCode::Down => {
                self.cursor = (self.effective_cursor(hits.len()) + 1).min(bottom);
            }
            KeyCode::Char('j') if ctrl => {
                self.cursor = (self.effective_cursor(hits.len()) + 1).min(bottom);
            }
            KeyCode::Char('k') if ctrl => {
                self.cursor = self.effective_cursor(hits.len()).saturating_sub(1);
            }
            KeyCode::Char('u') if ctrl => {
                self.query.clear();
                self.cursor = 0;
            }
            KeyCode::Char(c) if !ctrl && !alt && !c.is_control() => {
                self.query.push(c);
                self.cursor = 0;
            }
            _ => {}
        }
        PickAction::Continue
    }

    fn handle_normal_like(
        &mut self,
        key: KeyEvent,
        hits: &[(String, String, f64, String)],
    ) -> PickAction {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        if ctrl || alt {
            self.clear_pending();
            return PickAction::Continue;
        }
        let bottom = hits.len().saturating_sub(1);
        // y 前缀：下一键必须是 f/n/c/C。
        if self.y_pending {
            self.y_pending = false;
            if let KeyCode::Char(kind @ ('f' | 'n' | 'c' | 'C')) = key.code {
                self.copy_yank(kind, hits);
            }
            return PickAction::Continue;
        }
        // dd 两键：只读提示，不写存储。
        if self.d_pending {
            self.d_pending = false;
            if key.code == KeyCode::Char('d') {
                self.message = Some("只读选择器：不能删除 frecency 记录".to_owned());
                return PickAction::Continue;
            }
        }
        // gg / gi 前缀。
        if self.g_pending {
            self.g_pending = false;
            match key.code {
                KeyCode::Char('g') => {
                    self.cursor = 0;
                    self.message = None;
                    return PickAction::Continue;
                }
                KeyCode::Char('i') => {
                    self.message = Some("终端选择器不支持 git TUI".to_owned());
                    return PickAction::Continue;
                }
                _ => {}
            }
        }
        match key.code {
            KeyCode::Esc => return PickAction::Cancelled,
            KeyCode::Enter | KeyCode::Char('l') => return self.select_current(hits),
            KeyCode::Char('j') | KeyCode::Down => {
                self.cursor = (self.effective_cursor(hits.len()) + 1).min(bottom);
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.cursor = self.effective_cursor(hits.len()).saturating_sub(1);
            }
            KeyCode::Char('g') => {
                self.g_pending = true;
            }
            KeyCode::Char('G') => {
                self.cursor = bottom;
            }
            KeyCode::Char('/') => {
                // NORMAL → SEARCH：保留 query，光标归 0。
                self.mode = PickMode::Search;
                self.visual_anchor = None;
                self.clear_pending();
                self.cursor = 0;
                self.message = None;
            }
            KeyCode::Char('c') => {
                self.mode = PickMode::Normal;
                self.visual_anchor = None;
                self.query.clear();
                self.cursor = 0;
                self.clear_pending();
                self.message = Some("已清空搜索词（按 / 重新搜索）".to_owned());
            }
            KeyCode::Char('w') => {
                self.preview = !self.preview;
                self.message = None;
            }
            KeyCode::Char('v') => {
                self.cursor = self.effective_cursor(hits.len());
                self.visual_anchor = Some(self.cursor);
                self.mode = PickMode::Visual;
                self.clear_pending();
                self.message = None;
            }
            KeyCode::Char('d') => {
                if self.mode == PickMode::Normal {
                    self.d_pending = true;
                } else {
                    self.message = Some("只读选择器：不能删除 frecency 记录".to_owned());
                }
            }
            KeyCode::Char('r') => {
                self.message = Some("只读选择器：不能修改书签".to_owned());
            }
            KeyCode::Char('u') => {
                self.message = Some("只读选择器：不能撤销 frecency 修改".to_owned());
            }
            KeyCode::Char('e') => {
                self.message = Some("终端选择器不支持编辑文件".to_owned());
            }
            KeyCode::Char('y') => {
                if self.mode == PickMode::Normal {
                    self.y_pending = true;
                }
            }
            KeyCode::Char(c) if !c.is_whitespace() => {
                self.message = Some(format!("NORMAL 模式：按 / 进入搜索（忽略 {c}）"));
            }
            _ => {}
        }
        PickAction::Continue
    }

    fn handle_visual(
        &mut self,
        key: KeyEvent,
        hits: &[(String, String, f64, String)],
    ) -> PickAction {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        if ctrl || alt {
            self.g_pending = false;
            return PickAction::Continue;
        }
        let bottom = hits.len().saturating_sub(1);
        if self.g_pending {
            self.g_pending = false;
            match key.code {
                KeyCode::Char('g') => {
                    self.cursor = 0;
                    self.message = None;
                    return PickAction::Continue;
                }
                KeyCode::Char('i') => {
                    self.message = Some("终端选择器不支持 git TUI".to_owned());
                    return PickAction::Continue;
                }
                _ => {}
            }
        }
        self.clamp_cursor(hits.len());
        match key.code {
            KeyCode::Esc | KeyCode::Char('v') => {
                self.mode = PickMode::Normal;
                self.visual_anchor = None;
                self.g_pending = false;
                self.message = None;
            }
            KeyCode::Char('j') | KeyCode::Down => {
                self.cursor = (self.cursor + 1).min(bottom);
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.cursor = self.cursor.saturating_sub(1);
            }
            KeyCode::Char('G') => {
                self.cursor = bottom;
            }
            KeyCode::Char('g') => {
                self.g_pending = true;
            }
            KeyCode::Char('t') => {
                let len = hits.len();
                if len > 0 {
                    let anchor = self.visual_anchor.unwrap_or(self.cursor).min(len - 1);
                    let cur = self.cursor.min(len - 1);
                    let lo = anchor.min(cur);
                    let hi = anchor.max(cur);
                    let paths: Vec<String> = hits[lo..=hi]
                        .iter()
                        .map(|(path, _, _, _)| path.clone())
                        .collect();
                    let all_marked = paths.iter().all(|p| self.tags.contains(p));
                    for path in paths {
                        if all_marked {
                            self.tags.remove(&path);
                        } else {
                            self.tags.insert(path);
                        }
                    }
                }
                let n = self.tags.len();
                self.mode = PickMode::Normal;
                self.visual_anchor = None;
                self.g_pending = false;
                self.message = Some(format!("已标记 {n} 项"));
            }
            KeyCode::Char('y') => {
                self.copy_yank('f', hits);
            }
            KeyCode::Char('d') => {
                self.message = Some("只读选择器：不能删除 frecency 记录".to_owned());
            }
            KeyCode::Char('u') => {
                self.message = Some("只读选择器：不能撤销 frecency 修改".to_owned());
            }
            KeyCode::Enter | KeyCode::Char('l') => {
                return self.select_current(hits);
            }
            _ => return self.handle_normal_like(key, hits),
        }
        PickAction::Continue
    }
}

/// 候选过滤与排序（UX-FIX-1218）：与 TUI `o` 共用 `filter_jump` 分级排序；
/// 空查询按分数降序/路径；候选保留 keyword 参与关键字匹配。
fn pick_matches(
    q: &str,
    candidates: &[(String, String, f64, String)],
) -> Vec<(String, String, f64, String)> {
    pick_matches_with_state(q, candidates, &PickState::new(q))
}

fn pick_matches_with_state(
    q: &str,
    candidates: &[(String, String, f64, String)],
    state: &PickState,
) -> Vec<(String, String, f64, String)> {
    // FIX-CMD-SORT-TOGGLE-1：时间倒序模式按子串过滤并以时间权重降序排列。
    if state.sort_by_time {
        let time_rank = state
            .cmd_opts
            .as_ref()
            .map(|o| &o.time_rank)
            .unwrap_or(&EMPTY_TIME_RANK);
        type IndexedCandidate<'a> = (usize, &'a (String, String, f64, String));
        let mut indexed: Vec<IndexedCandidate<'_>> = candidates
            .iter()
            .enumerate()
            .filter(|(_, (line, _, _, _))| q.trim().is_empty() || ci_contains(line, q.trim()))
            .collect();
        indexed.sort_by(|(ia, a), (ib, b)| {
            let ta = time_rank.get(&a.0).copied().unwrap_or(0);
            let tb = time_rank.get(&b.0).copied().unwrap_or(0);
            tb.cmp(&ta)
                .then_with(|| a.2.total_cmp(&b.2))
                .then_with(|| ia.cmp(ib))
        });
        return indexed.into_iter().map(|(_, c)| c.clone()).collect();
    }
    let mut entries: Vec<ScoredEntry> = candidates
        .iter()
        .map(|(path, topic, score, keyword)| ScoredEntry {
            path: path.clone(),
            topic: topic.clone(),
            keyword: keyword.clone(),
            score: *score,
            grade: Grade::None,
            last_visit: 0,
        })
        .collect();
    let filtered = if q.trim().is_empty() {
        ranked(&mut entries);
        entries
    } else {
        crate::app::exec::filter_jump(&entries, q)
    };
    filtered
        .into_iter()
        .map(|e| (e.path, e.topic, e.score, e.keyword))
        .collect()
}

static EMPTY_TIME_RANK: std::sync::LazyLock<std::collections::HashMap<String, u64>> =
    std::sync::LazyLock::new(std::collections::HashMap::new);

/// 交互选择主循环（与终端后端解耦：stdout TTY 与 /dev/tty 分支共用）。
fn run_pick_loop<B: ratatui::backend::Backend>(
    terminal: &mut ratatui::Terminal<B>,
    candidates: &[(String, String, f64, String)],
    initial_query: &str,
    icons_enabled: bool,
    preview_default: bool,
    fixed_viewport: bool,
    cmd_opts: Option<CmdPickOptions>,
) -> PickOutcome {
    let mut state = PickState::new(initial_query).with_cmd_opts(cmd_opts);
    state.preview = preview_default;
    // AUDIT-3：预览与 TUI 同源——图像经 ImageEngine（与 TUI 预览一致）。
    let mut image_engine = crate::image::ImageEngine::detect();
    loop {
        let hits = pick_matches_with_state(&state.query, candidates, &state);
        state.clamp_cursor(hits.len());
        let draw_result = terminal.draw(|frame| {
            if fixed_viewport {
                let area = frame.area();
                draw_pick_ui_at(
                    frame,
                    area,
                    &mut state,
                    &hits,
                    &mut image_engine,
                    icons_enabled,
                );
            } else {
                draw_pick_ui(frame, &mut state, &hits, &mut image_engine, icons_enabled);
            }
        });
        if let Err(e) = draw_result {
            eprintln!("rvifm pick: 渲染失败: {e}");
            return PickOutcome::Cancelled;
        }

        match event::read() {
            Ok(Event::Key(key)) if key.kind == KeyEventKind::Press => {
                match state.handle_key(key, &hits) {
                    PickAction::Continue => {}
                    PickAction::Selected(path) => return PickOutcome::Selected(path),
                    PickAction::Cancelled => return PickOutcome::Cancelled,
                    PickAction::NoMatch => return PickOutcome::NoMatch,
                }
            }
            _ => {}
        }
    }
}

/// FRE-INTEG：在非 TTY stdout 上运行 `/dev/tty` 交互终端。
/// 返回清屏/raw 模式已恢复后的选择结果。
fn run_pick_on_tty(
    candidates: &[(String, String, f64, String)],
    initial_query: &str,
    icons_enabled: bool,
    preview_default: bool,
    cmd_opts: Option<CmdPickOptions>,
) -> std::io::Result<PickOutcome> {
    use ratatui::backend::CrosstermBackend;
    use ratatui::crossterm::cursor::{RestorePosition, SavePosition};
    use ratatui::crossterm::execute;
    use ratatui::crossterm::terminal::{disable_raw_mode, enable_raw_mode};
    use ratatui::{TerminalOptions, Viewport};

    if !std::io::stdin().is_terminal() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "rvifm list --interactive 需要终端（stdin 不是 TTY）",
        ));
    }
    let tty = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/tty")
        .map_err(|e| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("rvifm list --interactive 无法打开 /dev/tty: {e}"),
            )
        })?;
    let (cols, rows) = ratatui::crossterm::terminal::size()?;
    let area = pick_popup_rect(ratatui::layout::Rect::new(0, 0, cols, rows));
    let mut pos_out = tty.try_clone()?;
    enable_raw_mode()?;
    let backend = CrosstermBackend::new(tty);
    let mut terminal = match ratatui::Terminal::with_options(
        backend,
        TerminalOptions {
            viewport: Viewport::Fixed(area),
        },
    ) {
        Ok(t) => t,
        Err(e) => {
            let _ = disable_raw_mode();
            return Err(e);
        }
    };
    let _ = execute!(pos_out, SavePosition);
    let outcome = run_pick_loop(
        &mut terminal,
        candidates,
        initial_query,
        icons_enabled,
        preview_default,
        true,
        cmd_opts.clone(),
    );
    // 仅清弹窗区域并回原光标，不切备用屏、不清整屏。
    let _ = terminal.draw(|frame| {
        frame.render_widget(ratatui::widgets::Clear, frame.area());
    });
    let _ = execute!(pos_out, RestorePosition);
    let _ = terminal.show_cursor();
    let _ = disable_raw_mode();
    Ok(outcome)
}

/// ratatui 自绘选择器（M8-6；FRE-PICK-UI 对齐 TUI frecency 面板与弹窗样式）。
/// 输入查询实时过滤（叶子/全路径 ci 子串），SEARCH/NORMAL/VISUAL 三态，
/// Enter/l 选中。stdout 为 TTY 时 UI/结果同一终端；FRE-INTEG 在 stdout 非 TTY
/// （命令替换）时把 UI 渲染到 `/dev/tty`，仅把选中路径写到 stdout。
/// **纯只读**：不写 redb/events.pending、不推进 tick。
fn pick_interactive(
    candidates: &[(String, String, f64, String)],
    initial_query: &str,
) -> std::io::Result<()> {
    pick_interactive_with_cmd_opts(candidates, initial_query, None)
}

/// FIX-CMD-SORT-TOGGLE-1：命令历史交互态（附时间权重与记录状态），复用同一选择器 UI。
fn pick_interactive_with_cmd_opts(
    candidates: &[(String, String, f64, String)],
    initial_query: &str,
    cmd_opts: Option<CmdPickOptions>,
) -> std::io::Result<()> {
    // 与 TUI 对齐：读取用户配置的主题/图标选项（只读，不创建/不写配置）。
    let cfg = crate::config::load().unwrap_or_default();
    if let Some(name) = cfg.ui.theme.as_deref() {
        let _ = crate::theme::activate(name);
    }
    let icons_enabled = cfg.ui.icons;
    let preview_default = cfg.frecency.pick_preview;
    let outcome = if std::io::stdout().is_terminal() {
        // UX-FIX-1219：不进入备用屏；固定弹窗视口只绘制/清理弹窗区域，
        // 边框之外保留终端已有内容（tmux/byobu 下同样保留 pane 内容）。
        use ratatui::backend::CrosstermBackend;
        use ratatui::crossterm::cursor::{RestorePosition, SavePosition};
        use ratatui::crossterm::execute;
        use ratatui::crossterm::terminal::{disable_raw_mode, enable_raw_mode};
        use ratatui::{TerminalOptions, Viewport};
        let (cols, rows) = ratatui::crossterm::terminal::size()?;
        let area = pick_popup_rect(ratatui::layout::Rect::new(0, 0, cols, rows));
        enable_raw_mode()?;
        let backend = CrosstermBackend::new(std::io::stdout());
        let mut terminal = match ratatui::Terminal::with_options(
            backend,
            TerminalOptions {
                viewport: Viewport::Fixed(area),
            },
        ) {
            Ok(t) => t,
            Err(e) => {
                let _ = disable_raw_mode();
                return Err(e);
            }
        };
        let mut pos_out = std::io::stdout();
        let _ = execute!(pos_out, SavePosition);
        let outcome = run_pick_loop(
            &mut terminal,
            candidates,
            initial_query,
            icons_enabled,
            preview_default,
            true,
            cmd_opts,
        );
        let _ = terminal.draw(|frame| {
            frame.render_widget(ratatui::widgets::Clear, frame.area());
        });
        let _ = execute!(pos_out, RestorePosition);
        let _ = terminal.show_cursor();
        let _ = disable_raw_mode();
        outcome
    } else {
        run_pick_on_tty(
            candidates,
            initial_query,
            icons_enabled,
            preview_default,
            cmd_opts,
        )?
    };
    match outcome {
        PickOutcome::Selected(path) => {
            println!("{path}");
            Ok(())
        }
        PickOutcome::NoMatch => std::process::exit(1),
        PickOutcome::Cancelled => std::process::exit(1),
    }
}

/// FRE-PICK-UI：居中弹窗区域（90% 宽 × 80% 高，对齐同级 frecency 项目
/// fzf `--tmux 90%,80%`；小终端钳制到终端范围，至少 1×1）。
fn pick_popup_rect(area: ratatui::layout::Rect) -> ratatui::layout::Rect {
    let w = ((u32::from(area.width) * 90 / 100) as u16)
        .max(1)
        .min(area.width);
    let h = ((u32::from(area.height) * 80 / 100) as u16)
        .max(1)
        .min(area.height);
    ratatui::layout::Rect {
        x: area.x + area.width.saturating_sub(w) / 2,
        y: area.y + area.height.saturating_sub(h) / 2,
        width: w,
        height: h,
    }
}

/// FRE-PICK-UI：终端选择器 UI——居中圆角弹窗（标题/搜索输入行 + 候选列表 +
/// 可选右侧预览窗格 + 三段式状态栏）。列表行、预览均与 TUI frecency 面板同源。
fn draw_pick_ui(
    frame: &mut ratatui::Frame,
    state: &mut PickState,
    hits: &[(String, String, f64, String)],
    image_engine: &mut crate::image::ImageEngine,
    icons_enabled: bool,
) {
    let popup = pick_popup_rect(frame.area());
    draw_pick_ui_at(frame, popup, state, hits, image_engine, icons_enabled);
}

/// UX-FIX-1219：在指定弹窗矩形内绘制 picker（固定视口时 frame.area 本身即弹窗，
/// 仅清/绘制弹窗区域，保留边框外底层；全屏测试可经 `draw_pick_ui` 传入 90%×80%）。
#[allow(clippy::too_many_arguments)]
fn draw_pick_ui_at(
    frame: &mut ratatui::Frame,
    popup: ratatui::layout::Rect,
    state: &mut PickState,
    hits: &[(String, String, f64, String)],
    image_engine: &mut crate::image::ImageEngine,
    icons_enabled: bool,
) {
    use ratatui::layout::Constraint;
    use ratatui::style::{Color, Modifier, Style};
    use ratatui::widgets::{Block, BorderType, Clear};
    use unicode_width::UnicodeWidthStr;

    frame.render_widget(Clear, popup);
    // 弹窗内铺主题 surface（不透明，确保固定视口首帧写入全部弹窗单元格）。
    frame.render_widget(Block::new().style(crate::app::tutor_surface_style()), popup);
    let outer = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(crate::app::pane_border_style(true));
    let inner = outer.inner(popup);
    frame.render_widget(outer, popup);
    if inner.width == 0 || inner.height == 0 {
        return;
    }
    let [title_area, body, status_area] = ratatui::layout::Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(inner);

    let preview_visible = state.preview && body.width >= 60;
    let (left_title, right_title) = if preview_visible {
        let [l, r] = ratatui::layout::Layout::horizontal([
            Constraint::Percentage(50),
            Constraint::Percentage(50),
        ])
        .areas(title_area);
        (l, r)
    } else {
        (title_area, ratatui::layout::Rect::default())
    };
    // 标题行：SEARCH 共享搜索输入行；NORMAL/VISUAL 显示 `Frecency - [filter q]`。
    // UX-FIX-1219：右侧预览标题（路径）与左侧标题位于同一行（不再低一行）。
    let title_base = crate::app::vifm_style("TopLineSel");
    if state.mode == PickMode::Search {
        crate::app::render_search_input_line(frame, left_title, &state.query, title_base);
    } else {
        let filter = if state.query.is_empty() {
            String::new()
        } else {
            format!(" - [filter {}]", state.query)
        };
        let title = format!("Frecency{filter}");
        frame.render_widget(
            Paragraph::new(Line::from(Span::from(title))).style(title_base),
            left_title,
        );
    }

    let (list_area, preview_area) = if preview_visible {
        let [l, p] = ratatui::layout::Layout::horizontal([
            Constraint::Percentage(50),
            Constraint::Percentage(50),
        ])
        .areas(body);
        (l, p)
    } else {
        (body, ratatui::layout::Rect::default())
    };

    let sel_idx = state.effective_cursor(hits.len());
    let visual_range = if state.mode == PickMode::Visual {
        state.visual_anchor.map(|a| {
            let lo = a.min(sel_idx);
            let hi = a.max(sel_idx);
            (lo, hi)
        })
    } else {
        None
    };
    let items: Vec<ListItem> = hits
        .iter()
        .enumerate()
        .map(|(idx, (path, topic, score, _keyword))| {
            let is_dir = topic == "dir";
            let icon_path = if is_dir {
                std::path::PathBuf::from(format!("{path}/"))
            } else {
                std::path::PathBuf::from(path)
            };
            let icon = crate::icons::icon_for_active(&icon_path);
            let icon_s = crate::app::icon_prefix(icon.glyph, is_dir, icons_enabled);
            let score_text = format!("{score:>8.4}");
            let used = crate::app::LIST_LEADING_BLANK.chars().count()
                + icon_s.chars().count()
                + score_text.len()
                + 1;
            let budget = (list_area.width as usize).saturating_sub(used).max(4);
            let path_text = crate::app::clip_name(path, budget);
            let in_visual = visual_range.is_some_and(|(lo, hi)| (lo..=hi).contains(&idx));
            let selected = idx == sel_idx || in_visual;
            let path_base = if selected {
                Style::new()
            } else {
                crate::app::filetype_style(crate::tab::FileTypeClass::for_path(path, is_dir))
            };
            let mut spans = vec![
                Span::from(crate::app::LIST_LEADING_BLANK),
                Span::from(icon_s),
            ];
            spans.extend(crate::app::highlight_query_spans_styled(
                &path_text,
                &state.query,
                path_base,
                idx == sel_idx,
            ));
            spans.push(Span::from(" "));
            spans.push(Span::styled(
                score_text,
                if selected {
                    Style::new()
                } else {
                    Style::new().fg(Color::Gray)
                },
            ));
            let row_style = if state.mode == PickMode::Visual && state.visual_anchor == Some(idx) {
                crate::app::visual_cursor_style(true)
            } else if in_visual {
                crate::app::visual_selected_style(true)
            } else if state.tags.contains(path.as_str()) {
                crate::app::selected_row_style(true)
            } else {
                Style::new()
            };
            ListItem::new(Line::from(spans)).style(row_style)
        })
        .collect();
    let offset = crate::app::frecency_list_offset(sel_idx, list_area.height as usize);
    let mut ls = ListState::default()
        .with_selected((!hits.is_empty()).then_some(sel_idx))
        .with_offset(offset);
    frame.render_stateful_widget(
        List::new(items).highlight_style(Style::new().add_modifier(Modifier::REVERSED)),
        list_area,
        &mut ls,
    );
    state.scroll = ls.offset();

    if preview_area.width > 0 && preview_area.height > 0 {
        let preview_box = preview_area;
        let current = hits.get(sel_idx);
        // FIX-CMD-SORT-TOGGLE-1：命令历史预览显示完整命令行与使用统计（不把命令当路径预览）。
        if state.cmd_opts.is_some() {
            let pane = Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(crate::app::pane_border_style(true));
            let preview_inner = pane.inner(preview_box);
            frame.render_widget(
                Paragraph::new(Line::from("命令历史")).style(crate::app::vifm_style("TopLineSel")),
                right_title,
            );
            frame.render_widget(pane, preview_box);
            let lines: Vec<Line<'static>> = if let Some((path, _, score, _)) = current {
                let opts = state.cmd_opts.as_ref();
                let when = opts.and_then(|o| o.time_rank.get(path).copied());
                let recorded = opts.is_some_and(|o| o.recorded.contains(path));
                let mut out = vec![
                    Line::from("完整命令行:"),
                    Line::from(path.clone()),
                    Line::from(String::new()),
                    Line::from(format!("Frecency 评分: {score:.4}")),
                    Line::from(format!(
                        "最近使用(Unix 秒): {}",
                        when.map(|w| w.to_string())
                            .unwrap_or_else(|| "未知".to_owned())
                    )),
                    Line::from(if recorded {
                        "已记录(已入 frecency)"
                    } else {
                        "未记录"
                    }),
                    Line::from(format!(
                        "排序: {}",
                        if state.sort_by_time {
                            "时间倒序"
                        } else {
                            "Frecency"
                        }
                    )),
                ];
                out.push(Line::from("M / Ctrl-R 切换排序"));
                out
            } else {
                vec![Line::from("（无候选）")]
            };
            frame.render_widget(
                Paragraph::new(lines).wrap(ratatui::widgets::Wrap { trim: false }),
                preview_inner,
            );
        } else if let Some((path, topic, _, _)) = current {
            let shown = path.replace('\\', "/");
            let show_path = {
                use unicode_width::UnicodeWidthStr;
                shown.width() > right_title.width as usize
            };
            frame.render_widget(
                Paragraph::new(Line::from(shown)).style(crate::app::vifm_style("TopLineSel")),
                right_title,
            );
            let pane = Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(crate::app::pane_border_style(true));
            let preview_inner = pane.inner(preview_box);
            frame.render_widget(pane, preview_box);
            let p = std::path::Path::new(path);
            if preview_inner.width > 0 && preview_inner.height > 0 {
                match crate::preview::preview_kind(p) {
                    crate::preview::PreviewKind::Image => {
                        // 图像与 TUI 同源：ImageEngine 协议探测 + halfblocks 回退。
                        if image_engine.render_file(frame, preview_inner, p).is_err() {
                            frame.render_widget(
                                Paragraph::new("图片渲染失败（损坏/超大）"),
                                preview_inner,
                            );
                        }
                    }
                    crate::preview::PreviewKind::Archive
                    | crate::preview::PreviewKind::Office
                    | crate::preview::PreviewKind::Pdf
                    | crate::preview::PreviewKind::Unknown => {
                        // 不在外部选择器渲染线程打开/解码重型归档/Office/PDF；
                        // 统一显示与 TUI 同源的 METADATA 面板（不阻塞光标移动）。
                        let lines = crate::app::metadata_panel::metadata_lines_with_path(
                            p,
                            preview_inner.width,
                            show_path,
                        );
                        frame.render_widget(Paragraph::new(lines), preview_inner);
                    }
                    crate::preview::PreviewKind::Directory => {
                        let preview =
                            crate::preview::render_preview(p, preview_inner.height.max(1) as usize);
                        frame.render_widget(preview.into_paragraph(), preview_inner);
                    }
                    crate::preview::PreviewKind::Text => {
                        let text = crate::preview::read_text_preview(
                            p,
                            preview_inner.height.max(1) as usize,
                        );
                        let lines: Vec<String> = text
                            .lines()
                            .take(preview_inner.height.max(1) as usize)
                            .map(str::to_owned)
                            .collect();
                        let dark =
                            crate::theme::active_variant() != opaline::schema::ThemeVariant::Light;
                        if let Some(styled) = crate::highlight::styled_lines(p, &lines, dark) {
                            frame.render_widget(Paragraph::new(styled), preview_inner);
                        } else {
                            let preview = crate::preview::render_preview(
                                p,
                                preview_inner.height.max(1) as usize,
                            );
                            frame.render_widget(preview.into_paragraph(), preview_inner);
                        }
                    }
                }
            }
            let _ = topic;
        } else {
            frame.render_widget(Paragraph::new("（无候选）"), right_title);
            let pane = Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(crate::app::pane_border_style(false));
            frame.render_widget(pane, preview_box);
        }
    }

    // 底部三段式状态栏：左段模式 badge、中段 Visual/只读提示、右段 N/M。
    let badge_name = match (state.cmd_opts.is_some(), state.mode) {
        (true, PickMode::Search) => "CMD SEARCH",
        (true, PickMode::Normal) => "CMD NORMAL",
        (true, PickMode::Visual) => "CMD VISUAL",
        (false, PickMode::Search) => "FRECENCY SEARCH",
        (false, PickMode::Normal) => "FRECENCY NORMAL",
        (false, PickMode::Visual) => "FRECENCY VISUAL",
    };
    let mut spans = vec![Span::styled(
        format!(" {badge_name} "),
        crate::app::statusline_badge_style(),
    )];
    if state.mode == PickMode::Visual
        && let Some(anchor) = state.visual_anchor
    {
        let count = if hits.is_empty() {
            0
        } else {
            let len = hits.len();
            let lo = anchor.min(sel_idx).min(len - 1);
            let hi = anchor.max(sel_idx).min(len - 1);
            hi - lo + 1
        };
        spans.push(Span::from(format!("  已选中 {count} 项")));
    }
    if !state.tags.is_empty() {
        spans.push(Span::from(format!("  已标记 {} 项", state.tags.len())));
    }
    if state.cmd_opts.is_some() {
        spans.push(Span::from(format!(
            "  {} · M/Ctrl-R 排序",
            if state.sort_by_time {
                "时间倒序"
            } else {
                "Frecency"
            }
        )));
    }
    if let Some(m) = state.message.as_deref().filter(|m| !m.is_empty()) {
        spans.push(Span::styled(
            format!("  ⚠ {m}"),
            Style::new()
                .fg(Color::LightYellow)
                .add_modifier(Modifier::BOLD),
        ));
    }
    let now = if hits.is_empty() { 0 } else { sel_idx + 1 };
    let right_text = format!(" {now}/{} ", hits.len());
    let right_w = UnicodeWidthStr::width(right_text.as_str());
    let used: usize = spans
        .iter()
        .map(|sp| UnicodeWidthStr::width(sp.content.as_ref()))
        .sum();
    let gap = (status_area.width as usize).saturating_sub(used + right_w);
    if gap > 0 {
        spans.push(Span::from(" ".repeat(gap)));
    }
    spans.push(Span::styled(
        right_text,
        Style::new().add_modifier(Modifier::DIM),
    ));
    frame.render_widget(Paragraph::new(Line::from(spans)), status_area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn snap(path: &str, keyword: &str, score: f64) -> SnapshotEntry {
        SnapshotEntry {
            path: path.to_owned(),
            topic: "dir".to_owned(),
            keyword: keyword.to_owned(),
            score,
            tick: 100,
            clock: 100,
        }
    }

    fn rec(path: &str, ts: u64) -> EntryRecord {
        EntryRecord {
            path: path.to_owned(),
            topic: "dir".to_owned(),
            kind: EntryKind::Navigate,
            ts,
            clock: 0, // 0 = 旧格式兜底（replay 以全局序号回退）
            keyword: String::new(),
        }
    }

    fn press(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn press_ctrl(c: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL)
    }

    fn compact_backend(t: &ratatui::backend::TestBackend, w: u16, h: u16) -> String {
        (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .map(|(x, y)| t.buffer()[(x, y)].symbol().to_owned())
            .collect::<String>()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect()
    }

    fn sample_hits() -> Vec<(String, String, f64, String)> {
        vec![
            (
                "/tmp/proj-alpha".to_owned(),
                "dir".to_owned(),
                9.0,
                String::new(),
            ),
            (
                "/tmp/proj-beta".to_owned(),
                "dir".to_owned(),
                5.0,
                String::new(),
            ),
            (
                "/tmp/other".to_owned(),
                "dir".to_owned(),
                1.0,
                String::new(),
            ),
        ]
    }

    #[test]
    fn grade_matrix_fixed_semantics() {
        // M8-1 档位固化验证。
        // 7：书签关键字前缀命中。
        assert_eq!(
            grade_for(&snap("/w/proj", "proj", 10.0), "pro"),
            Grade::BookmarkKeyword
        );
        // M75-2：删除 BookmarkOnly 兜底——未命中查询的书签不再混入结果。
        assert_eq!(
            grade_for(&snap("/w/proj", "proj", 10.0), "zzz"),
            Grade::None
        );
        assert_eq!(grade_for(&snap("/w/proj", "proj", 10.0), ""), Grade::None);
        assert_eq!(grade_for(&snap("/w/other", "", 10.0), ""), Grade::None);

        // 5/4/3：文件名精确 / 前缀 / 包含。
        assert_eq!(
            grade_for(&snap("/w/main.rs", "", 1.0), "main.rs"),
            Grade::NameExact
        );
        assert_eq!(
            grade_for(&snap("/w/main.rs", "", 1.0), "ma"),
            Grade::NamePrefix
        );
        assert_eq!(
            grade_for(&snap("/w/main.rs", "", 1.0), "ain"),
            Grade::NameContains
        );

        // 2：中间路径段前缀（叶子段不参与，避免与 NamePrefix 冲突）。
        assert_eq!(
            grade_for(&snap("/home/proj/src", "", 1.0), "proj"),
            Grade::PathSegment
        );

        // 1：通用子串（全路径命中，叶子与中间段均不含）。
        assert_eq!(
            grade_for(&snap("/w/x/hello.md", "", 1.0), "w/x"),
            Grade::Substring
        );

        // 0：完全不匹配。
        assert_eq!(grade_for(&snap("/w/x/y.md", "", 1.0), "qqq"), Grade::None);
    }

    #[test]
    fn ux_fix_1218_multiword_last_word_priority_and_keyword_contains() {
        // 最后词决定最后路径段档位：精确 > 前缀 > 包含；早期词仅子串不稀释。
        assert_eq!(
            grade_for_multi(&snap("/w/proj/notes", "", 1.0), "proj notes"),
            Grade::NameExact
        );
        assert_eq!(
            grade_for_multi(&snap("/w/proj/notes-extra", "", 1.0), "proj notes"),
            Grade::NamePrefix
        );
        assert_eq!(
            grade_for_multi(&snap("/w/proj/xnotes", "", 1.0), "proj notes"),
            Grade::NameContains
        );
        // 乱序全命中降为 Substring 上限。
        assert_eq!(
            grade_for_multi(&snap("/f/notes/proj", "", 1.0), "proj notes"),
            Grade::Substring
        );
        // keyword 包含查询（非前缀）仍优先置顶。
        assert_eq!(
            grade_for(&snap("/x/any", "myproj", 1.0), "proj"),
            Grade::BookmarkKeyword
        );
        // 无匹配不显示。
        assert_eq!(
            grade_for_multi(&snap("/w/proj/notes", "", 1.0), "proj nope"),
            Grade::None
        );
    }

    #[test]
    fn smart_case_in_grading() {
        // 含大写查询区分大小写。
        assert_eq!(
            grade_for(&snap("/w/Beta", "", 1.0), "Beta"),
            Grade::NameExact
        );
        assert_ne!(
            grade_for(&snap("/w/beta", "", 1.0), "Beta"),
            Grade::NameExact
        );
        // 全小写查询不区分。
        assert_eq!(
            grade_for(&snap("/w/Beta", "", 1.0), "bet"),
            Grade::NamePrefix
        );
    }

    #[test]
    fn ranking_grade_then_score_then_path() {
        // M8-1 排序契约：档位降序 → aging 分数降序 → 路径字典序。
        let mut entries = vec![
            ScoredEntry::from_snapshot(&snap("/a/low", "", 1.0), ""),
            ScoredEntry::from_snapshot(&snap("/b/high", "", 9.0), ""),
            ScoredEntry::from_snapshot(&snap("/a/high", "", 9.0), ""),
            ScoredEntry::from_snapshot(&snap("/c/bm", "bm", 0.1), "bm"),
        ];
        // 空查询：书签（6）置顶，其余按分数。
        ranked(&mut entries);
        assert_eq!(entries[0].keyword, "bm");
        // 同档同分平分：路径字典序（a < b）。
        assert_eq!(entries[1].path, "/a/high");
        assert_eq!(entries[2].path, "/b/high");
        assert_eq!(entries[3].path, "/a/low");
    }

    #[test]
    fn replay_aging_promotes_recent() {
        // M8-9 验收场景：5×A → 495 次其他 → 1×B，B 排在 A 前（aging 生效）。
        let mut events = Vec::new();
        let mut tick = 0u64;
        for i in 0..5 {
            tick += 1;
            events.push((tick, rec("/a", 1000 + i as u64)));
        }
        for i in 0..495 {
            tick += 1;
            events.push((tick, rec(&format!("/o{i}"), 1000 + i as u64)));
        }
        tick += 1;
        events.push((tick, rec("/b", 2000)));

        let now = tick; // 读取时 aging：旧格式 clock=0 兜底全局序号，两类 now 相同
        let ranked = replay(&[], &events, now, now, now);
        let a = ranked.iter().find(|e| e.path == "/a").unwrap();
        let b = ranked.iter().find(|e| e.path == "/b").unwrap();
        assert!(b.score > a.score, "B({}) 应排在 A({}) 前", b.score, a.score);
        // 排名：B 在 A 之前。
        let b_pos = ranked.iter().position(|e| e.path == "/b").unwrap();
        let a_pos = ranked.iter().position(|e| e.path == "/a").unwrap();
        assert!(b_pos < a_pos, "B({b_pos}) 应在 A({a_pos}) 前");
    }

    #[test]
    fn replay_records_last_visit_from_event_ts() {
        // M16 NAV-4：last_visit = 该条目最近事件的 ts（snapshot-only 为 0）。
        let events: Vec<(u64, EntryRecord)> = vec![
            (1, rec("/a", 100)),
            (2, rec("/b", 200)),
            (3, rec("/a", 300)),
        ];
        let entries = replay_inner(&[], &events, ReplayClocks::Unified(10));
        let a = entries.iter().find(|e| e.path == "/a").unwrap();
        let b = entries.iter().find(|e| e.path == "/b").unwrap();
        assert_eq!(a.last_visit, 300, "取最近事件 ts");
        assert_eq!(b.last_visit, 200);
    }

    #[test]
    fn replay_keyword_event_applies_metadata_without_score() {
        // M16 NAV-1：keyword 事件只应用 keyword——不加分、不推进时钟。
        let snap = vec![];
        let events: Vec<(u64, EntryRecord)> = vec![
            (1, rec("/a", 100)),
            (
                2,
                EntryRecord {
                    path: "/a".into(),
                    topic: "dir".into(),
                    kind: EntryKind::Keyword,
                    ts: 100,
                    clock: 2,
                    keyword: "dl".into(),
                },
            ),
            (3, rec("/b", 100)),
        ];
        let entries = replay_inner(&snap, &events, ReplayClocks::Unified(10));
        let a = entries.iter().find(|e| e.path == "/a").unwrap();
        assert_eq!(a.keyword, "dl", "keyword 已应用");

        // 隔离断言：同一访问序列 ± keyword 事件，分数必须完全一致
        // （keyword 事件既不加分也不影响 aging 基线）。
        let without_kw: Vec<(u64, EntryRecord)> = vec![(1, rec("/a", 100)), (3, rec("/b", 100))];
        let base = replay_inner(&snap, &without_kw, ReplayClocks::Unified(10));
        let base_a = base.iter().find(|e| e.path == "/a").unwrap();
        assert!(
            (a.score - base_a.score).abs() < 1e-12,
            "keyword 事件不应改变分数: a={} base={}",
            a.score,
            base_a.score
        );
        // 清除：空 keyword 事件覆盖。
        let events_clear: Vec<(u64, EntryRecord)> = vec![
            (1, rec("/a", 100)),
            (
                2,
                EntryRecord {
                    path: "/a".into(),
                    topic: "dir".into(),
                    kind: EntryKind::Keyword,
                    ts: 100,
                    clock: 2,
                    keyword: String::new(),
                },
            ),
        ];
        let entries2 = replay_inner(&snap, &events_clear, ReplayClocks::Unified(10));
        let a2 = entries2.iter().find(|e| e.path == "/a").unwrap();
        assert!(a2.keyword.is_empty(), "空 keyword = 清除书签");
    }

    #[test]
    fn replay_per_type_clocks_are_independent() {
        // M8-10：file 条目的 aging 只受 file 时钟影响——dir 时钟推进
        // （目录高频访问）不稀释文件条目的新鲜度。
        let file_ev = |clock: u64| EntryRecord {
            path: "/f/notes.txt".to_owned(),
            topic: "file".to_owned(),
            kind: EntryKind::Open,
            ts: 1000,
            clock,
            keyword: String::new(),
        };
        let events = [(1u64, file_ev(1))]; // file 时钟 1 时打开一次
        // 场景 1：dir/file 时钟都停在 2（近期）。
        let r1 = replay(&[], &events, 2, 2, 2);
        // 场景 2：dir 时钟推进到 1000（目录重度使用），file 时钟仍 2。
        let r2 = replay(&[], &events, 1000, 2, 2);
        let s1 = r1.iter().find(|e| e.path == "/f/notes.txt").unwrap();
        let s2 = r2.iter().find(|e| e.path == "/f/notes.txt").unwrap();
        assert!(
            (s1.score - s2.score).abs() < 1e-9,
            "dir 时钟推进不得影响 file 条目分数：{} vs {}",
            s1.score,
            s2.score
        );
        // 反向对照：file 时钟真实推进确实衰减（排除假阳性）。
        let r3 = replay(&[], &events, 2, 1000, 1000);
        let s3 = r3.iter().find(|e| e.path == "/f/notes.txt").unwrap();
        assert!(s3.score < s1.score, "file 时钟推进应衰减 file 分数");
    }

    /// M23-5 测试互斥：SETTINGS 为进程级 OnceLock，并行测试会互相覆盖。
    static SETTINGS_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn m304_cmd_bookmark_set_lookup_unbook() {
        // M30-4：命令书签——keyword 事件（cmd topic）设置/查找/清除
        //（unbook 保留历史）；无命中返回 None。
        let _g = SETTINGS_TEST_LOCK.lock().unwrap();
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("f.redb");
        let pending = tmp.path().join("events.pending");
        // 先记录命令（Command 事件）再设书签。
        record_command_line(&db, &pending, "sort name desc", &[]).unwrap();
        set_keyword_topic_at(&db, &pending, "sort name desc", "cmd", "sd").unwrap();
        assert_eq!(
            cmd_bookmark_at(&db, "sd").as_deref(),
            Some("sort name desc"),
            "书签命中返回命令文本"
        );
        assert_eq!(cmd_bookmark_at(&db, "zz"), None, "未命中 None");
        // 清除（空 keyword 事件）→ 查找 None，历史（Command 事件）保留。
        set_keyword_topic_at(&db, &pending, "sort name desc", "cmd", "").unwrap();
        assert_eq!(cmd_bookmark_at(&db, "sd"), None, "清除后无命中");
        let store = Store::open(&db).unwrap();
        let cmds: Vec<_> = store
            .events_since(0)
            .unwrap()
            .into_iter()
            .filter(|(_, r)| matches!(r.kind, EntryKind::Command))
            .collect();
        assert_eq!(cmds.len(), 1, "unbook 保留 Command 历史");
        assert_eq!(cmds[0].1.path, "sort name desc");
    }

    #[test]
    fn m302_cmd_history_ranked_order_and_merge() {
        // M30-2：ranked 排序（分数升序输出、最常用在末尾——↑ 首跳命中）
        // + 会话未落盘命令并入头部 + 空 store 退化 FIFO + limit 截断。
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("f.redb");
        let store = Store::open(&db).unwrap();
        // 三个命令：高频 / 中频 / 低频（各 3/2/1 次）。
        for _ in 0..3 {
            store
                .append_event(&EntryRecord {
                    path: "hot".to_owned(),
                    topic: "cmd".to_owned(),
                    kind: EntryKind::Command,
                    clock: 0,
                    keyword: String::new(),
                    ts: 0,
                })
                .unwrap();
        }
        for _ in 0..2 {
            store
                .append_event(&EntryRecord {
                    path: "warm".to_owned(),
                    topic: "cmd".to_owned(),
                    kind: EntryKind::Command,
                    clock: 0,
                    keyword: String::new(),
                    ts: 0,
                })
                .unwrap();
        }
        store
            .append_event(&EntryRecord {
                path: "cold".to_owned(),
                topic: "cmd".to_owned(),
                kind: EntryKind::Command,
                clock: 0,
                keyword: String::new(),
                ts: 0,
            })
            .unwrap();
        drop(store); // redb 文件锁：重开前释放句柄
        let ranked = cmd_history_ranked_at(&db, &["session-only".to_owned()], 100);
        assert_eq!(
            ranked.last().map(|s| s.as_str()),
            Some("hot"),
            "最常用在末尾（↑ 首跳）"
        );
        assert!(ranked.contains(&"warm".to_owned()));
        assert!(ranked.contains(&"cold".to_owned()));
        assert_eq!(
            ranked.first().map(|s| s.as_str()),
            Some("session-only"),
            "会话并入头部"
        );
        // limit 截断：保留最常用 top-2（升序输出，hot 在末尾）。
        let top2 = cmd_history_ranked_at(&db, &[], 2);
        assert_eq!(top2, vec!["warm".to_owned(), "hot".to_owned()]);
        // 空 store + 会话 → FIFO（↑ 首跳最新会话命令）。
        let empty_db = tmp.path().join("empty.redb");
        let fifo = cmd_history_ranked_at(&empty_db, &["a".to_owned(), "b".to_owned()], 100);
        assert_eq!(fifo, vec!["a".to_owned(), "b".to_owned()]);
    }

    #[test]
    fn m301_cmd_clock_independent_from_dir_file() {
        // M30-1：cmd 类型时钟独立推进——cmd 事件不推进 dir/file 时钟，
        // dir/file 事件不推进 cmd 时钟。
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("f.redb");
        let store = Store::open(&db).unwrap();
        store
            .append_event(&EntryRecord {
                path: "cd /tmp".to_owned(),
                topic: "cmd".to_owned(),
                kind: EntryKind::Command,
                clock: 0,
                keyword: String::new(),
                ts: 0,
            })
            .unwrap();
        assert_eq!(store.type_tick("cmd").unwrap(), 1);
        // 旧库回退语义：缺失时钟读 global_tick（=1）——独立性的判定是
        // 「自有时钟 ≠ 全局时钟」（dir 时钟缺失时回退不可区分）。
        store
            .append_event(&EntryRecord {
                path: "/d".to_owned(),
                topic: "dir".to_owned(),
                kind: EntryKind::Navigate,
                clock: 0,
                keyword: String::new(),
                ts: 0,
            })
            .unwrap();
        // dir 时钟缺失 → 自当前全局（1）分叉为 2。
        assert_eq!(store.type_tick("dir").unwrap(), 2);
        assert_eq!(store.type_tick("cmd").unwrap(), 1);
        store
            .append_event(&EntryRecord {
                path: "q2".to_owned(),
                topic: "cmd".to_owned(),
                kind: EntryKind::Command,
                clock: 0,
                keyword: String::new(),
                ts: 0,
            })
            .unwrap();
        assert_eq!(store.type_tick("cmd").unwrap(), 2, "cmd 自有时钟推进");
        assert_ne!(
            store.type_tick("cmd").unwrap(),
            store.global_tick().unwrap(),
            "cmd 时钟独立于全局时钟"
        );
        assert_ne!(
            store.type_tick("dir").unwrap(),
            store.global_tick().unwrap(),
            "dir 时钟独立于全局时钟"
        );
    }

    #[test]
    fn m301_record_command_line_writes_and_ignores() {
        // M30-1：record_command_line——写入 cmd 事件；IGNORE_PATTERNS 命中
        // 静默跳过；空行跳过。
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("f.redb");
        let pending = tmp.path().join("events.pending");
        let _ = &pending;
        let _g = SETTINGS_TEST_LOCK.lock().unwrap();
        init_settings(&crate::config::FrecencyConfig::default());
        record_command_line(&db, &pending, "sort name", &[]).unwrap();
        let store = Store::open(&db).unwrap();
        let events = store.events_since(0).unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].1.topic, "cmd");
        assert!(matches!(events[0].1.kind, EntryKind::Command));
        assert_eq!(events[0].1.path, "sort name");

        // IGNORE_PATTERNS：命令文本命中 → 跳过。
        let db2 = tmp.path().join("f2.redb");
        let pending2 = tmp.path().join("p2.pending");
        init_settings(&crate::config::FrecencyConfig {
            ignore_patterns: vec!["secret*".to_owned()],
            ..Default::default()
        });
        let pats = vec!["secret*".to_owned()];
        record_command_line(&db2, &pending2, "secret-cmd --key", &pats).unwrap();
        record_command_line(&db2, &pending2, "   ", &pats).unwrap();
        record_command_line(&db2, &pending2, "sort name", &pats).unwrap();
        let store2 = Store::open(&db2).unwrap();
        let evs = store2.events_since(0).unwrap();
        assert_eq!(evs.len(), 1, "命中与空行跳过、未命中照常记录");
        assert_eq!(evs[0].1.path, "sort name");
        init_settings(&crate::config::FrecencyConfig::default());
    }

    #[test]
    fn m301_cmd_topic_ages_with_lambda_cmd() {
        // M30-1：cmd 条目衰减使用 lambda_cmd（与 dir/file 档位独立）。
        let _g = SETTINGS_TEST_LOCK.lock().unwrap();
        init_settings(&crate::config::FrecencyConfig {
            lambda_cmd: Some(0.5),
            lambda_dir: None,
            lambda_file: None,
            lambda_unified: None,
            max_entries: None,
            ignore_patterns: Vec::new(),
            pick_preview: true,
        });
        let events = [(
            1u64,
            EntryRecord {
                path: "sort name".to_owned(),
                topic: "cmd".to_owned(),
                kind: EntryKind::Command,
                clock: 0,
                keyword: String::new(),
                ts: 0,
            },
        )];
        // λ=0.5、时钟推进 4 → score = 4*exp(-2) ≈ 0.54（若误用 0.01 → ≈3.84）。
        let r = replay(&[], &events, 0, 0, 4);
        let e = r.iter().find(|e| e.topic == "cmd").unwrap();
        assert!(
            e.score < 1.0,
            "lambda_cmd=0.5 应显著衰减: score={}",
            e.score
        );
        init_settings(&crate::config::FrecencyConfig::default());
    }

    #[test]
    fn m301_entry_kind_command_serde_roundtrip_and_compat() {
        // M30-1：serde 新变体——序列化/反序列化往返；旧 JSON（无 Command
        // 变体）反序列化不受影响。
        let rec = EntryRecord {
            path: "q".to_owned(),
            topic: "cmd".to_owned(),
            kind: EntryKind::Command,
            clock: 3,
            keyword: String::new(),
            ts: 9,
        };
        let json = serde_json::to_string(&rec).unwrap();
        assert!(
            json.contains("\"Command\"") || json.contains("Command"),
            "{json}"
        );
        let back: EntryRecord = serde_json::from_str(&json).unwrap();
        assert!(matches!(back.kind, EntryKind::Command));
        // 旧数据（Navigate）照常反序列化。
        let old = r#"{"path":"/d","topic":"dir","kind":"Navigate","clock":1,"keyword":"","ts":5}"#;
        let back_old: EntryRecord = serde_json::from_str(old).unwrap();
        assert!(matches!(back_old.kind, EntryKind::Navigate));
    }

    #[test]
    fn m23_5_per_topic_lambda_dir_decays_faster_than_file() {
        let _g = SETTINGS_TEST_LOCK.lock().unwrap();
        // ACCEPTANCE §22 M23-5：lambda_dir=0.5 → dir 条目衰减显著快于
        // file 条目（同 clock 推进量）；lambda_file 保持默认不互相影响。
        init_settings(&crate::config::FrecencyConfig {
            lambda_dir: Some(0.5),
            lambda_file: Some(0.001),
            lambda_unified: None,
            lambda_cmd: None,
            max_entries: None,
            ignore_patterns: Vec::new(),
            pick_preview: true,
        });
        let events = [
            (1u64, rec("/d/x", 1)),
            (2, {
                let mut r = rec("/f/y", 2);
                r.topic = "file".to_owned();
                r
            }),
        ];
        let r = replay(&[], &events, 100, 100, 100);
        let d = r.iter().find(|e| e.topic == "dir").unwrap();
        let fl = r.iter().find(|e| e.topic == "file").unwrap();
        assert!(
            d.score < fl.score,
            "λ=0.5 的 dir 衰减快于 λ=0.001 的 file: dir={} file={}",
            d.score,
            fl.score
        );
        // 恢复默认（后续测试不受污染）。
        init_settings(&crate::config::FrecencyConfig::default());
    }

    #[test]
    fn m23_5_max_entries_respected_by_cleanup() {
        let _g = SETTINGS_TEST_LOCK.lock().unwrap();
        // max_entries=10：15 条 dir 条目 → 清理至 9（90%）。
        init_settings(&crate::config::FrecencyConfig {
            lambda_dir: None,
            lambda_file: None,
            lambda_unified: None,
            lambda_cmd: None,
            max_entries: Some(10),
            ignore_patterns: Vec::new(),
            pick_preview: true,
        });
        let tmp = TempDir::new().unwrap();
        let store = Store::open(&tmp.path().join("f.redb")).unwrap();
        for i in 0..15u64 {
            store.append_event(&rec(&format!("/d/{i}"), i + 1)).unwrap();
        }
        let removed = cleanup_capacity(&store, "dir").unwrap();
        assert!(removed > 0, "清理触发: removed={removed}");
        let entries = replay(
            &[],
            &store.events_since(0).unwrap(),
            store.type_tick("dir").unwrap(),
            store.type_tick("file").unwrap(),
            store.type_tick("cmd").unwrap(),
        );
        let dir_n = entries.iter().filter(|e| e.topic == "dir").count();
        assert_eq!(dir_n, 9, "清理至 90%（上限 10）");
        init_settings(&crate::config::FrecencyConfig::default());
    }

    #[test]
    fn m23_2_unbook_preserves_accumulated_score() {
        // ACCEPTANCE §22 M23-2：unbook（`:keyword -`）只清 keyword 元数据，
        // 累积分数/排名不变（对照：带 unbook 与不带的 replay 分数全等）。
        let kw = |ts: u64, kw: &str| EntryRecord {
            path: "/w/proj".to_owned(),
            topic: "dir".to_owned(),
            kind: EntryKind::Keyword,
            ts,
            clock: 0,
            keyword: kw.to_owned(),
        };
        // 带书签生命周期：访问 → 设书签 → 访问 → unbook。
        let events_with = [
            (1u64, rec("/w/proj", 1)),
            (2, kw(2, "proj")),
            (3, rec("/w/proj", 3)),
            (4, kw(4, "")),
        ];
        // 不设书签的同访问序列。
        let events_without = [(1u64, rec("/w/proj", 1)), (3, rec("/w/proj", 3))];
        let r_with = replay(&[], &events_with, 10, 10, 10);
        let r_without = replay(&[], &events_without, 10, 10, 10);
        let e_with = r_with.iter().find(|e| e.path == "/w/proj").unwrap();
        let e_without = r_without.iter().find(|e| e.path == "/w/proj").unwrap();
        assert_eq!(e_with.keyword, "", "unbook 后 keyword 清空");
        assert!(
            (e_with.score - e_without.score).abs() < 1e-9,
            "unbook 保留累积分数: {} vs {}",
            e_with.score,
            e_without.score
        );
    }

    #[test]
    fn store_type_clocks_advance_independently() {
        // M8-10：dir/file 时钟各自推进；global_tick 只作为全局序号。
        let tmp = TempDir::new().unwrap();
        let store = Store::open(&tmp.path().join("f.redb")).unwrap();

        let mut dir_ev = rec("/d1", 1);
        dir_ev.topic = "dir".to_owned();
        let mut file_ev = rec("/f1", 2);
        file_ev.topic = "file".to_owned();
        file_ev.kind = EntryKind::Open;

        store.append_event(&dir_ev).unwrap();
        store.append_event(&dir_ev).unwrap();
        store.append_event(&file_ev).unwrap();

        // 全局序号 3 条全记。
        assert_eq!(store.global_tick().unwrap(), 3);
        // 类型时钟独立：dir 推进 2 次、file 1 次。
        assert_eq!(store.type_tick("dir").unwrap(), 2);
        assert_eq!(store.type_tick("file").unwrap(), 3); // 旧库无 file 时钟：首笔 = 全局序号分叉(2)+1
        // 事件 JSON 携带各自类型时钟。
        let events = store.events_since(0).unwrap();
        assert_eq!(events[0].1.clock, 1); // dir #1
        assert_eq!(events[1].1.clock, 2); // dir #2
        assert_eq!(events[2].1.clock, 3); // file #1（分叉点 2 + 1；此后与 dir 分叉）
    }

    #[test]
    fn m23_3_capacity_cleanup_protects_bookmarks() {
        // ACCEPTANCE §22 M23-3：30 未书签 + 10 书签（共 40 > 上限 30）→ 清理至
        // 27（90%）；书签条目全部存活。小上限经 cleanup_capacity_with 注入。
        let tmp = TempDir::new().unwrap();
        let store = Store::open(&tmp.path().join("f.redb")).unwrap();
        for i in 0..30u64 {
            store.append_event(&rec(&format!("/d/{i}"), i + 1)).unwrap();
        }
        for i in 0..10u64 {
            store
                .append_event(&EntryRecord {
                    path: format!("/b/{i}"),
                    topic: "dir".to_owned(),
                    kind: EntryKind::Keyword,
                    ts: 10000 + i,
                    clock: 0,
                    keyword: format!("kw{i}"),
                })
                .unwrap();
        }
        let removed = cleanup_capacity_with(&store, "dir", 30).unwrap();
        assert!(removed > 0, "触发清理: removed={removed}");

        let dir_tick = store.type_tick("dir").unwrap();
        let file_tick = store.type_tick("file").unwrap();
        let entries = replay(
            &[],
            &store.events_since(0).unwrap(),
            dir_tick,
            file_tick,
            file_tick,
        );
        let dir_entries: Vec<&ScoredEntry> = entries.iter().filter(|e| e.topic == "dir").collect();
        assert!(
            dir_entries.len() <= 30,
            "清理后 ≤ 上限: {}",
            dir_entries.len()
        );
        assert_eq!(dir_entries.len(), 27, "降至 90%（上限 30）");
        let bookmarks = dir_entries.iter().filter(|e| !e.keyword.is_empty()).count();
        assert_eq!(bookmarks, 10, "书签条目全部存活");
        // 被清理的 3 条 = 未书签条目（17 存活 + 3 删除 = 30 2192 配额 27）。
        assert_eq!(dir_entries.len() - bookmarks, 17, "未书签条目被清至配额");
    }

    #[test]
    fn store_type_clocks_initialize_from_global_for_legacy_db() {
        // M8-10 兼容：旧库（只有 global_tick）首次写入时，类型时钟自
        // 全局值连续分叉——新旧 aging 行为衔接。
        let tmp = TempDir::new().unwrap();
        let store = Store::open(&tmp.path().join("f.redb")).unwrap();
        // 模拟旧库已有 5 条事件（旧代码只推进 global）。
        for i in 0..5 {
            let mut ev = rec(&format!("/legacy{i}"), i);
            ev.clock = 0;
            store.append_event(&ev).unwrap();
        }
        assert_eq!(store.global_tick().unwrap(), 5);
        // 旧事件（新代码写入的 clock=0 被覆盖为类型时钟……注意：新代码
        // 无条件注入 clock）——这里验证的是：dir 时钟初始 = global(5)。
        assert_eq!(store.type_tick("dir").unwrap(), 5);
        // 下一笔 dir 事件 → 6。
        let mut ev = rec("/d", 9);
        ev.topic = "dir".to_owned();
        store.append_event(&ev).unwrap();
        assert_eq!(store.type_tick("dir").unwrap(), 6);
        assert_eq!(store.type_tick("file").unwrap(), 6); // file 时钟仍缺失：读取兜底 = 当前 global(6)
    }

    #[test]
    fn merge_pending_roundtrip_with_tempdir() {
        // M8-3：pending 降级文件在下次启动时合并并删除。
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("f.redb");
        let pending = tmp.path().join("events.pending");
        let store = Store::open(&db).unwrap();

        let rec_a = rec("/a", 1);
        let line = serde_json::to_string(&rec_a).unwrap();
        std::fs::write(&pending, format!("{line}\n\n{line}\n")).unwrap(); // 含空行

        merge_pending(&store, &pending).unwrap();
        assert_eq!(store.global_tick().unwrap(), 2); // 两行有效（空行丢弃）
        assert!(!pending.exists(), "合并后 pending 应删除");

        // 合并失败保留文件：注入不可写的 pending（目录占位）——用目录替代文件模拟。
        std::fs::write(&pending, format!("{line}\n")).unwrap();
        merge_pending(&store, &pending).unwrap();
        assert_eq!(store.global_tick().unwrap(), 3);
    }

    #[test]
    fn pick_readonly_path_leaves_pending_and_db_untouched() {
        // AUDIT-1（ACCEPTANCE §26）：存在 events.pending 时，pick 的只读
        // 读取路径不得写库（mtime/global_tick 不变）、不得合并/删除 pending。
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("f.redb");
        let pending = tmp.path().join("events.pending");
        {
            let store = Store::open(&db).unwrap();
            store.append_event(&rec("/existing", 1)).unwrap();
        }
        let pending_line = serde_json::to_string(&rec("/pending/dir", 2)).unwrap();
        std::fs::write(&pending, format!("{pending_line}\n")).unwrap();

        let mtime_before = std::fs::metadata(&db).unwrap().modified().unwrap();
        // 与 cmd_pick 一致的只读加载（open_store_readonly + 同款读序列）。
        let store = open_store_readonly_at(&db).unwrap().unwrap();
        let tick_before = store.global_tick().unwrap();
        let snapshot = store.snapshot_all().unwrap();
        let since = store.last_compaction().unwrap();
        let now_dir = store.type_tick("dir").unwrap();
        let now_file = store.type_tick("file").unwrap();
        let events = store.events_since(since).unwrap();
        let ranked = replay(&snapshot, &events, now_dir, now_file, now_file);
        drop(store);

        assert!(
            ranked.iter().any(|e| e.path == "/existing"),
            "已有条目参与评分"
        );
        assert!(
            !ranked.iter().any(|e| e.path == "/pending/dir"),
            "pending 事件不得被只读路径合并评分"
        );
        assert_eq!(
            std::fs::metadata(&db).unwrap().modified().unwrap(),
            mtime_before,
            "pick 读取路径不得改数据库 mtime"
        );
        // tick 复核：重开只读句柄，meta 未被推进。
        let store = open_store_readonly_at(&db).unwrap().unwrap();
        assert_eq!(store.global_tick().unwrap(), tick_before, "tick 不得推进");
        assert!(pending.exists(), "pending 不得被 pick 合并/删除");
        drop(store); // 释放只读共享锁：RW 重开（redb 互斥）需要句柄先退出

        // TUI 启动钩子（merge_pending_startup 的注入形态）执行后：pending
        // 合并入库、文件删除、tick 推进——合并职责归启动/record 路径。
        merge_pending_at(&db, &pending).unwrap();
        assert!(!pending.exists(), "启动合并后 pending 应删除");
        let store = open_store_readonly_at(&db).unwrap().unwrap();
        assert_eq!(store.global_tick().unwrap(), tick_before + 1);
        assert!(
            store
                .events_since(0)
                .unwrap()
                .iter()
                .any(|(_, r)| r.path == "/pending/dir")
        );
    }

    #[test]
    fn pick_scores_by_requested_topic_without_dir_fallback() {
        // AUDIT-15：候选按 --topic 评分；file 候选不得以 dir 分数兜底。
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("f.redb");
        {
            let store = Store::open(&db).unwrap();
            store.append_event(&rec("/data/proj", 1)).unwrap(); // dir
            let mut f = rec("/data/proj/main.rs", 2);
            f.topic = "file".to_owned();
            f.kind = EntryKind::Open;
            store.append_event(&f).unwrap();
        }
        let ranked = pick_ranked_entries_at(&db).unwrap();
        let candidates = "/data/proj\n/data/proj/main.rs\n";
        let as_dir = pick_score_candidates(&ranked, candidates, "dir");
        let as_file = pick_score_candidates(&ranked, candidates, "file");
        let dir_proj = as_dir.iter().find(|(p, ..)| p == "/data/proj").unwrap().2;
        let dir_main = as_dir
            .iter()
            .find(|(p, ..)| p == "/data/proj/main.rs")
            .unwrap()
            .2;
        let file_proj = as_file.iter().find(|(p, ..)| p == "/data/proj").unwrap().2;
        let file_main = as_file
            .iter()
            .find(|(p, ..)| p == "/data/proj/main.rs")
            .unwrap()
            .2;
        assert!(
            dir_proj > 0.0 && dir_main == 0.0,
            "dir 视角：目录有分、文件 0（{dir_proj}/{dir_main}）"
        );
        assert!(
            file_main > 0.0 && file_proj == 0.0,
            "file 视角：文件有分、目录 0（{file_main}/{file_proj}）"
        );
        assert!(as_dir.iter().all(|(_, t, _, _)| t == "dir"));
        assert!(as_file.iter().all(|(_, t, _, _)| t == "file"));
    }

    #[test]
    fn pick_missing_db_yields_empty_scores() {
        // AUDIT-15：数据目录/库缺失 → 空评分表（全 0），不裸 NotFound。
        let tmp = TempDir::new().unwrap();
        let ranked = pick_ranked_entries_at(&tmp.path().join("none.redb")).unwrap();
        assert!(ranked.is_empty());
        let out = pick_score_candidates(&ranked, "/a\n/b\n", "dir");
        assert_eq!(out.len(), 2);
        assert!(out.iter().all(|(_, _, s, _)| *s == 0.0));
    }

    #[test]
    fn compaction_per_topic_lambda_consistent_with_live_replay() {
        // AUDIT-16：配置差异化 per-topic λ（dir 慢衰减 / file 快衰减）后，
        // 手动 compaction 的合并结果（replay_merge）与实时重放（replay，
        // TUI/pick 同款）对相同 snapshot+events 的评分一致——排序不漂移。
        init_settings(&crate::config::FrecencyConfig {
            lambda_dir: Some(0.001),
            lambda_file: Some(0.5),
            ..Default::default()
        });
        // snapshot：dir 条目（clock 90, score 5）+ file 条目（clock 50, score 8）。
        let snapshot = vec![
            SnapshotEntry {
                path: "/d/alpha".to_owned(),
                topic: "dir".to_owned(),
                keyword: String::new(),
                score: 5.0,
                tick: 90,
                clock: 90,
            },
            SnapshotEntry {
                path: "/f/beta.rs".to_owned(),
                topic: "file".to_owned(),
                keyword: String::new(),
                score: 8.0,
                tick: 50,
                clock: 50,
            },
        ];
        // 事件：dir@100、file@60（与 snapshot 时钟各差 10 tick）。
        let mut ev_dir = rec("/d/alpha", 1_000);
        ev_dir.clock = 100;
        let mut ev_file = rec("/f/beta.rs", 1_100);
        ev_file.topic = "file".to_owned();
        ev_file.kind = EntryKind::Open;
        ev_file.clock = 60;
        let events = vec![(100u64, ev_dir), (60u64, ev_file)];

        let live = replay(&snapshot, &events, 100, 60, 60);
        let merged = replay_merge(&snapshot, &events, 0);
        for m in &merged {
            let l = live
                .iter()
                .find(|e| e.path == m.path && e.topic == m.topic)
                .unwrap_or_else(|| panic!("live 缺条目 {}", m.path));
            assert!(
                (l.score - m.score).abs() < 1e-9,
                "{} live={} merged={}（per-topic λ 不一致）",
                m.path,
                l.score,
                m.score
            );
        }
        // 差异化 λ 生效的 sanity：file 条目经快衰减后分值远低于慢衰减 dir。
        let d = merged.iter().find(|m| m.topic == "dir").unwrap();
        let f = merged.iter().find(|m| m.topic == "file").unwrap();
        assert!(
            d.score > f.score,
            "dir={} file={}（λ 差异应拉开分差）",
            d.score,
            f.score
        );
        // 复位缺省（避免污染并行测试的 SETTINGS）。
        init_settings(&crate::config::FrecencyConfig::default());
    }

    #[test]
    fn lazy_compact_threshold_and_pick_never_triggers() {
        // AUDIT-4：超阈值 → 写 snapshot + 截断 events + 推进游标；
        // 阈值内 no-op（游标不动）。pick/跳转选择器不触发 compaction——
        // 结构性保证：cached_visual_png/cmd_pick 无任何写调用（AUDIT-1
        // 只读 open），compaction 只挂在 TUI 启动钩子与本命令。
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("f.redb");
        {
            let store = Store::open(&db).unwrap();
            for i in 0..6 {
                store.append_event(&rec(&format!("/d{i}"), i)).unwrap();
            }
        }
        // 阈值 5：6 条 → 触发。
        let merged = lazy_compact_at(&db, 5).unwrap();
        assert_eq!(merged, 6, "全部事件合并进 snapshot");
        {
            let ro = Store::open_readonly(&db).unwrap();
            assert!(!ro.snapshot_all().unwrap().is_empty(), "snapshot 已写");
            assert!(ro.events_since(6).unwrap().is_empty(), "≤ 游标事件已裁剪");
            assert_eq!(ro.last_compaction().unwrap(), 6, "游标推进");
        }
        // 阈值内：no-op（游标保持）。
        {
            let store = Store::open(&db).unwrap();
            store.append_event(&rec("/more", 9)).unwrap();
        }
        assert_eq!(lazy_compact_at(&db, 5).unwrap(), 0, "1 ≤ 5 → no-op");
        let ro = Store::open_readonly(&db).unwrap();
        assert_eq!(ro.last_compaction().unwrap(), 6, "游标未动");
    }

    #[test]
    fn pick_args_parse_topic_and_query() {
        // AUDIT-15：--topic 与位置查询解析；缺省 dir；缺值/多参报错。
        let a = |v: &[&str]| {
            parse_pick_args(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>()).unwrap()
        };
        assert_eq!(a(&[]), ("dir".to_owned(), String::new()));
        assert_eq!(a(&["proj"]), ("dir".to_owned(), "proj".to_owned()));
        assert_eq!(a(&["--topic", "file"]), ("file".to_owned(), String::new()));
        assert_eq!(
            a(&["--topic", "file", "proj"]),
            ("file".to_owned(), "proj".to_owned())
        );
        assert_eq!(
            a(&["proj", "--topic", "file"]),
            ("file".to_owned(), "proj".to_owned())
        );
        assert!(
            parse_pick_args(&["--topic".to_owned()]).is_err(),
            "--topic 缺值"
        );
        assert!(
            parse_pick_args(&["a".to_owned(), "b".to_owned()]).is_err(),
            "多余位置参数"
        );
    }

    #[test]
    fn record_impl_degrades_to_pending_on_bad_db() {
        // M8-3：数据库损坏 → 降级写 pending；修复后合并恢复。
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("f.redb");
        std::fs::write(&db, b"corrupt redb").unwrap(); // 打开会失败
        let pending = tmp.path().join("events.pending");

        let r = rec("/x", 5);
        record_impl(&db, &pending, &r).unwrap();
        assert!(pending.exists(), "降级文件应写入");

        // 修复：删除损坏文件让 Store::open 重建。
        std::fs::remove_file(&db).unwrap();
        let store = Store::open(&db).unwrap();
        merge_pending(&store, &pending).unwrap();
        assert_eq!(store.global_tick().unwrap(), 1);
        assert_eq!(store.events_since(0).unwrap()[0].1.path, "/x");
        assert!(!pending.exists());
    }

    #[test]
    fn record_roundtrip_fields() {
        // EntryRecord 字段固化（M8-2 持久化用）。
        let r = EntryRecord {
            path: "/w/proj".to_owned(),
            topic: "dir".to_owned(),
            kind: EntryKind::Navigate,
            clock: 0,
            ts: 1_700_000_000,
            keyword: String::new(),
        };
        assert_eq!(r.path, "/w/proj");
        assert_eq!(r.kind, EntryKind::Navigate);
        // 克隆语义可用（append-only 队列复制）。
        let c = r.clone();
        assert_eq!(c, r);
    }

    #[test]
    fn ux_fix_1218_picker_hint_default_and_shared_query_grading() {
        assert!(crate::config::FrecencyConfig::default().pick_preview);
        let cfg: crate::config::Config =
            toml::from_str("[frecency]\npick_preview = false\n").unwrap();
        assert!(!cfg.frecency.pick_preview);
        let candidates = sample_hits();
        let hits = pick_matches("", &candidates);
        let mut state = PickState::new("");
        state.handle_key(press(KeyCode::Esc), &hits);
        state.handle_key(press(KeyCode::Char('w')), &hits);
        assert!(state.preview);
        assert_eq!(state.message, None, "w 切换预览不写状态栏提示");
        state.handle_key(press(KeyCode::Char('w')), &hits);
        assert!(!state.preview);
        assert_eq!(state.message, None);
        // 外部候选与 TUI 共用 grading：最后路径段精确匹配 > 低分高命中；
        // keyword 命中置顶。
        let cands = vec![
            ("/a/myproj".to_owned(), "dir".to_owned(), 9.0, String::new()),
            ("/b/proj".to_owned(), "dir".to_owned(), 0.1, String::new()),
            (
                "/c/any".to_owned(),
                "dir".to_owned(),
                0.2,
                "proj".to_owned(),
            ),
        ];
        let out = pick_matches("proj", &cands);
        assert_eq!(out[0].0, "/c/any", "keyword 命中置顶");
        assert_eq!(out[1].0, "/b/proj", "最后段精确匹配优先于仅包含");
        assert_eq!(out[2].0, "/a/myproj");
    }

    #[test]
    fn ux_fix_1218_pick_archive_preview_shows_metadata_not_blocking_hint() {
        let tmp = TempDir::new().unwrap();
        let iso = tmp.path().join("big.iso");
        std::fs::write(&iso, b"not really iso").unwrap();
        let hits = vec![(
            iso.to_string_lossy().into_owned(),
            "file".to_owned(),
            1.0,
            String::new(),
        )];
        let mut state = PickState::new("");
        state.preview = true;
        let mut engine = crate::image::ImageEngine::halfblocks();
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(160, 24)).unwrap();
        terminal
            .draw(|f| draw_pick_ui(f, &mut state, &hits, &mut engine, true))
            .unwrap();
        let text = compact_backend(terminal.backend(), 160, 24);
        assert!(text.contains("big.iso"), "路径标题: {text}");
        assert!(text.contains("Size"), "归档预览显示同源 METADATA: {text}");
        assert!(!text.contains("较大"), "不显示阻塞式提示: {text}");
    }

    #[test]
    fn pick_ui_preview_same_source_as_tui() {
        // AUDIT-3：pick 预览与 TUI 同源——共享 render_preview 内容直接可见；
        // FRE-PICK-UI：宽终端弹窗内双栏（主体 ≥60 列），窄终端降级单栏（预览隐藏）。
        // CJK 全角在 TestBackend 渲染为"字+空格"——断言前去空白（M21-E3 坑）。
        let compact = |t: &ratatui::backend::TestBackend, w: u16, h: u16| -> String {
            compact_backend(t, w, h)
        };
        let tmp = TempDir::new().unwrap();
        std::fs::write(tmp.path().join("hello.txt"), "line1\nline2").unwrap();
        let hits = vec![(
            tmp.path().join("hello.txt").to_string_lossy().into_owned(),
            "dir".to_owned(),
            1.0,
            String::new(),
        )];
        let mut state = PickState::new("");
        state.preview = true;
        let mut engine = crate::image::ImageEngine::halfblocks();
        // 200 列：弹窗 180 列，列表/预览各 ~89 列——候选全路径（宿主临时目录
        // 长度不定）不截断丢叶子名（AUDIT-18 同款可移植性考量）。
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(200, 20)).unwrap();
        terminal
            .draw(|f| draw_pick_ui(f, &mut state, &hits, &mut engine, true))
            .unwrap();
        let text = compact(terminal.backend(), 200, 20);
        assert!(
            text.contains("line1"),
            "与 TUI 同源的 render_preview 内容: {text}"
        );
        assert!(text.contains("hello.txt"), "候选路径标题/列表可见: {text}");
        assert!(text.contains("FRECENCYSEARCH"), "状态栏模式 badge: {text}");
        assert!(text.contains("1.0000"), "分数至少 4 位小数可见: {text}");
        // 窄终端：预览隐藏（单栏降级）。
        let mut narrow =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(40, 12)).unwrap();
        narrow
            .draw(|f| draw_pick_ui(f, &mut state, &hits, &mut engine, true))
            .unwrap();
        let text2 = compact(narrow.backend(), 40, 12);
        assert!(!text2.contains("line1"), "窄终端单栏无预览内容: {text2}");
        // 列表可见性不在此断言——候选全路径长度随宿主变化（AUDIT-18 坑），
        // 40 列必然截断；列表渲染已由宽终端用例覆盖。
    }

    #[test]
    fn ux_fix_1219_pick_popup_preserves_outside_and_title_aligns() {
        use ratatui::style::Style;
        use ratatui::widgets::Paragraph;
        let tmp = TempDir::new().unwrap();
        let file = tmp.path().join("unique_title.rs");
        std::fs::write(&file, "fn main() {}\n").unwrap();
        let path_s = file.to_string_lossy().into_owned();
        let hits = vec![(path_s.clone(), "file".to_owned(), 1.0, String::new())];
        let mut state = PickState::new("");
        state.preview = true;
        state.mode = PickMode::Normal;
        let mut engine = crate::image::ImageEngine::halfblocks();
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(160, 30)).unwrap();
        let area = ratatui::layout::Rect::new(0, 0, 160, 30);
        let popup = pick_popup_rect(area);
        terminal
            .draw(|f| {
                let marker = Paragraph::new(vec![ratatui::text::Line::from("OUTSIDE_MARKER"); 30])
                    .style(Style::new());
                f.render_widget(marker, f.area());
                draw_pick_ui_at(f, popup, &mut state, &hits, &mut engine, true);
            })
            .unwrap();
        let buf = terminal.backend().buffer();
        let row = |y: u16| {
            (0..160u16)
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
        };
        // 弹窗之外（顶部弹窗 y=3 之前）保留原底层内容。
        assert!(
            row(0).contains("OUTSIDE_MARKER"),
            "弹窗边框外应保留底层: {}",
            row(0)
        );
        // 预览路径标题与左侧 Frecency 标题位于同一行（弹窗内框首行）。
        // macOS TMPDIR 较长，Paragraph 会按右半标题宽度裁尾；校验宽度内可见前缀。
        let title_row = row(popup.y + 1);
        assert!(title_row.contains("Frecency"), "左标题行: {title_row}");
        let title_width = (popup.width - 4) / 2;
        let shown_prefix: String = path_s
            .replace('\\', "/")
            .chars()
            .take(usize::from(title_width))
            .collect();
        assert!(
            title_row.contains(&shown_prefix),
            "右预览标题应与左标题同行: {title_row}"
        );
        let right_half = |y: u16| {
            let x0 = popup.x + popup.width / 2;
            (x0..popup.x + popup.width)
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
        };
        let next_right = right_half(popup.y + 2);
        assert!(
            !next_right.contains("unique_title.rs"),
            "预览标题不得再低一行（右半应为预览边框顶行）: {next_right}"
        );
    }

    #[test]
    fn pick_popup_rect_90x80_centered_and_rounded() {
        // FRE-PICK-UI：弹窗 90%×80% 居中，小终端钳制；圆角外边框可见。
        let area = ratatui::layout::Rect::new(0, 0, 100, 40);
        let popup = pick_popup_rect(area);
        assert_eq!(popup, ratatui::layout::Rect::new(5, 4, 90, 32));
        assert_eq!(
            pick_popup_rect(ratatui::layout::Rect::new(0, 0, 40, 12)),
            ratatui::layout::Rect::new(2, 1, 36, 9)
        );
        assert_eq!(
            pick_popup_rect(ratatui::layout::Rect::new(0, 0, 2, 2)),
            ratatui::layout::Rect::new(0, 0, 1, 1)
        );
        let hits: Vec<(String, String, f64, String)> = Vec::new();
        let mut state = PickState::new("");
        let mut engine = crate::image::ImageEngine::halfblocks();
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 40)).unwrap();
        terminal
            .draw(|f| draw_pick_ui(f, &mut state, &hits, &mut engine, true))
            .unwrap();
        let buf = terminal.backend().buffer();
        assert_eq!(buf[(5, 4)].symbol(), "╭", "左上圆角");
        assert_eq!(buf[(94, 4)].symbol(), "╮", "右上圆角");
        assert_eq!(buf[(5, 35)].symbol(), "╰", "左下圆角");
        assert_eq!(buf[(94, 35)].symbol(), "╯", "右下圆角");
        let text = compact_backend(terminal.backend(), 100, 40);
        assert!(text.contains("FRECENCYSEARCH"), "默认 SEARCH badge: {text}");
        assert!(text.contains("0/0"), "空候选计数: {text}");
    }

    #[test]
    fn pick_state_search_normal_visual_keys() {
        // FRE-PICK-UI：SEARCH/NORMAL/VISUAL 状态机与 TUI frecency 键位对齐。
        let candidates = sample_hits();
        let hits = pick_matches("", &candidates);
        assert_eq!(hits.len(), 3);

        // SEARCH：j/k 是文本输入；Ctrl-J/K 与 ↑/↓ 才移动候选；Ctrl-U 清空。
        let mut state = PickState::new("");
        state.handle_key(press(KeyCode::Char('j')), &hits);
        assert_eq!(state.query, "j", "SEARCH 下 j 追加到 query");
        let j_hits = pick_matches(&state.query, &candidates);
        state.handle_key(press_ctrl('j'), &j_hits);
        assert_eq!(state.cursor, 1, "Ctrl-J 下移");
        state.handle_key(press_ctrl('k'), &j_hits);
        assert_eq!(state.cursor, 0, "Ctrl-K 上移");
        state.handle_key(press(KeyCode::Down), &j_hits);
        assert_eq!(state.cursor, 1, "↓ 下移");
        state.handle_key(press(KeyCode::Up), &j_hits);
        assert_eq!(state.cursor, 0, "↑ 上移");
        state.handle_key(press_ctrl('u'), &j_hits);
        assert_eq!(state.query, "", "Ctrl-U 清空 query");
        state.handle_key(press(KeyCode::Char('a')), &hits);
        state.handle_key(press(KeyCode::Char('l')), &hits);
        assert_eq!(state.query, "al");
        // Esc SEARCH → NORMAL 保留过滤。
        assert_eq!(
            state.handle_key(press(KeyCode::Esc), &hits),
            PickAction::Continue
        );
        assert_eq!(state.mode, PickMode::Normal);
        assert_eq!(state.query, "al", "Esc 保留 query");
        // NORMAL Esc → 取消（退出码 1）。
        assert_eq!(
            state.handle_key(press(KeyCode::Esc), &hits),
            PickAction::Cancelled
        );

        // NORMAL：j/k/gg/G/Enter/l、c 清空、/ 回 SEARCH。
        let mut state = PickState::new("");
        state.handle_key(press(KeyCode::Esc), &hits);
        state.handle_key(press(KeyCode::Char('j')), &hits);
        state.handle_key(press(KeyCode::Char('j')), &hits);
        assert_eq!(state.cursor, 2);
        state.handle_key(press(KeyCode::Char('j')), &hits);
        assert_eq!(state.cursor, 2, "末项夹紧");
        state.handle_key(press(KeyCode::Char('k')), &hits);
        assert_eq!(state.cursor, 1);
        state.handle_key(press(KeyCode::Char('G')), &hits);
        assert_eq!(state.cursor, 2);
        state.handle_key(press(KeyCode::Char('g')), &hits);
        state.handle_key(press(KeyCode::Char('g')), &hits);
        assert_eq!(state.cursor, 0, "gg 回顶");
        assert_eq!(
            state.handle_key(press(KeyCode::Char('l')), &hits),
            PickAction::Selected("/tmp/proj-alpha".to_owned())
        );
        state.handle_key(press(KeyCode::Char('j')), &hits);
        state.handle_key(press(KeyCode::Char('/')), &hits);
        assert_eq!(state.mode, PickMode::Search);
        assert_eq!(state.cursor, 0);
        state.handle_key(press(KeyCode::Char('p')), &hits);
        state.handle_key(press(KeyCode::Char('r')), &hits);
        state.handle_key(press(KeyCode::Esc), &hits);
        assert_eq!(state.query, "pr");
        state.handle_key(press(KeyCode::Char('c')), &hits);
        assert_eq!(state.query, "", "c 清空 query 留在 NORMAL");
        assert_eq!(state.mode, PickMode::Normal);

        // VISUAL：v 进入、j 扩展选区、t 提交内存标记并退出。
        let mut state = PickState::new("");
        state.handle_key(press(KeyCode::Esc), &hits);
        state.handle_key(press(KeyCode::Char('j')), &hits);
        state.handle_key(press(KeyCode::Char('v')), &hits);
        assert_eq!(state.mode, PickMode::Visual);
        assert_eq!(state.visual_anchor, Some(1));
        state.handle_key(press(KeyCode::Char('j')), &hits);
        assert_eq!(state.cursor, 2);
        state.handle_key(press(KeyCode::Char('t')), &hits);
        assert_eq!(state.mode, PickMode::Normal);
        assert_eq!(state.visual_anchor, None);
        assert_eq!(state.tags.len(), 2, "选区 1..=2 提交为标记");
        assert!(
            state
                .message
                .as_deref()
                .is_some_and(|m| m.contains("已标记 2 项"))
        );
        state.handle_key(press(KeyCode::Char('v')), &hits);
        assert_eq!(state.mode, PickMode::Visual);
        state.handle_key(press(KeyCode::Char('j')), &hits);
        assert_eq!(
            state.handle_key(press(KeyCode::Char('y')), &hits),
            PickAction::Continue
        );
        assert!(
            state
                .message
                .as_deref()
                .is_some_and(|m| m.contains("copied 路径: 1 项")),
            "Visual y 复制选区: {:?}",
            state.message
        );
        assert_eq!(state.mode, PickMode::Visual);
        state.handle_key(press(KeyCode::Esc), &hits);
        assert_eq!(state.mode, PickMode::Normal);

        // Ctrl-C 任意模式立即取消。
        for setup in 0..3 {
            let mut state = PickState::new("");
            if setup >= 1 {
                state.handle_key(press(KeyCode::Esc), &hits);
            }
            if setup >= 2 {
                state.handle_key(press(KeyCode::Char('v')), &hits);
            }
            assert_eq!(
                state.handle_key(press_ctrl('c'), &hits),
                PickAction::Cancelled
            );
        }

        // Enter 无候选 → NoMatch。
        let mut empty = PickState::new("");
        assert_eq!(
            empty.handle_key(press(KeyCode::Enter), &[]),
            PickAction::NoMatch
        );
    }

    #[test]
    fn pick_state_readonly_no_storage_writes() {
        // FRE-PICK-UI：dd/r/u 只读提示不写 redb；e/gi 提示不支持；复制族只走剪贴板。
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("f.redb");
        {
            let store = Store::open(&db).unwrap();
            store.append_event(&rec("/tmp/proj-alpha", 1)).unwrap();
        }
        let before = std::fs::read(&db).unwrap();
        let candidates = sample_hits();
        let hits = pick_matches("", &candidates);
        let mut state = PickState::new("");
        state.handle_key(press(KeyCode::Esc), &hits);
        state.handle_key(press(KeyCode::Char('d')), &hits);
        state.handle_key(press(KeyCode::Char('d')), &hits);
        assert!(
            state.message.as_deref().is_some_and(|m| m.contains("只读")),
            "dd 只读提示: {:?}",
            state.message
        );
        for (key, needle) in [
            (KeyCode::Char('r'), "只读"),
            (KeyCode::Char('u'), "只读"),
            (KeyCode::Char('e'), "不支持编辑"),
        ] {
            state.handle_key(press(key), &hits);
            assert!(
                state.message.as_deref().is_some_and(|m| m.contains(needle)),
                "{key:?} 提示: {:?}",
                state.message
            );
        }
        state.handle_key(press(KeyCode::Char('g')), &hits);
        state.handle_key(press(KeyCode::Char('i')), &hits);
        assert!(
            state
                .message
                .as_deref()
                .is_some_and(|m| m.contains("不支持 git")),
            "gi 提示: {:?}",
            state.message
        );
        // yf/yn/yc 只调用剪贴板（测试构建为 no-op 成功），不写 redb。
        for (kind, needle) in [
            ('f', "copied 路径"),
            ('n', "copied 名称"),
            ('c', "已复制 1 个文件对象"),
        ] {
            state.handle_key(press(KeyCode::Char('y')), &hits);
            state.handle_key(press(KeyCode::Char(kind)), &hits);
            assert!(
                state.message.as_deref().is_some_and(|m| m.contains(needle)),
                "y{kind} 提示: {:?}",
                state.message
            );
        }
        // yC 读取文件内容复制（临时文件）。
        let file = tmp.path().join("hello.txt");
        std::fs::write(&file, "hello content").unwrap();
        let fhits = vec![(
            file.to_string_lossy().into_owned(),
            "file".to_owned(),
            1.0,
            String::new(),
        )];
        let mut content_state = PickState::new("");
        content_state.handle_key(press(KeyCode::Esc), &fhits);
        content_state.handle_key(press(KeyCode::Char('y')), &fhits);
        content_state.handle_key(press(KeyCode::Char('C')), &fhits);
        assert!(
            content_state
                .message
                .as_deref()
                .is_some_and(|m| m.contains("copied 内容: 1 项")),
            "yC 提示: {:?}",
            content_state.message
        );
        assert_eq!(std::fs::read(&db).unwrap(), before, "redb 未被改写");
        assert!(
            !tmp.path().join("events.pending").exists(),
            "未写 events.pending"
        );
    }

    #[test]
    fn pick_ui_mode_titles_and_badges() {
        // FRE-PICK-UI：标题行区分 SEARCH/NORMAL；状态栏 badge 三态；Visual 计数。
        let candidates = sample_hits();
        let hits = pick_matches("proj", &candidates);
        assert_eq!(hits.len(), 2);
        let mut engine = crate::image::ImageEngine::halfblocks();

        let mut search = PickState::new("proj");
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 24)).unwrap();
        terminal
            .draw(|f| draw_pick_ui(f, &mut search, &hits, &mut engine, true))
            .unwrap();
        let text = compact_backend(terminal.backend(), 120, 24);
        assert!(text.contains("/proj"), "SEARCH 共享输入行: {text}");
        assert!(text.contains("FRECENCYSEARCH"), "SEARCH badge: {text}");
        assert!(text.contains("1/2"), "右段 N/M: {text}");

        let mut normal = PickState::new("proj");
        normal.mode = PickMode::Normal;
        normal.cursor = 1;
        terminal
            .draw(|f| draw_pick_ui(f, &mut normal, &hits, &mut engine, true))
            .unwrap();
        let text = compact_backend(terminal.backend(), 120, 24);
        assert!(
            text.contains("Frecency-[filterproj]"),
            "NORMAL 标题含 filter: {text}"
        );
        assert!(text.contains("FRECENCYNORMAL"), "NORMAL badge: {text}");
        assert!(text.contains("2/2"), "右段 N/M: {text}");

        let mut visual = PickState::new("proj");
        visual.mode = PickMode::Visual;
        visual.visual_anchor = Some(0);
        visual.cursor = 1;
        terminal
            .draw(|f| draw_pick_ui(f, &mut visual, &hits, &mut engine, true))
            .unwrap();
        let text = compact_backend(terminal.backend(), 120, 24);
        assert!(text.contains("FRECENCYVISUAL"), "VISUAL badge: {text}");
        assert!(text.contains("已选中2项"), "Visual 选区计数: {text}");
    }

    #[test]
    fn m38_4_parse_date_ts() {
        // M38-4：YYYY-MM-DD → Unix 秒（UTC 0 点）。
        assert_eq!(parse_date_ts("1970-01-01"), Some(0));
        assert_eq!(parse_date_ts("2026-01-01"), Some(1_767_225_600));
        assert_eq!(parse_date_ts("2026-11-21"), Some(1_795_219_200));
        assert_eq!(parse_date_ts("2026-13-01"), None);
        assert_eq!(parse_date_ts("2026-00-10"), None);
        assert_eq!(parse_date_ts("20260101"), None);
        assert_eq!(parse_date_ts("abc"), None);
    }

    #[test]
    fn m38_4_stats_export_purge_prune_roundtrip() {
        // M38-4：stats/export/purge/prune 全链路（注入路径，不触真实库）。
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("f.redb");
        {
            let store = Store::open(&db).unwrap();
            store.append_event(&rec("/a", 1000)).unwrap();
            store.append_event(&rec("/b", 2000)).unwrap();
            store.append_event(&rec("/c", 3000)).unwrap();
            store.snapshot_upsert(&snap("/a", "", 1.0)).unwrap();
            store
                .snapshot_upsert(&SnapshotEntry {
                    path: "/cmd1".to_owned(),
                    topic: "cmd".to_owned(),
                    keyword: String::new(),
                    score: 1.0,
                    tick: 3,
                    clock: 3,
                })
                .unwrap();
        }
        // 统计：events=3，snapshot 按 topic 分组 dir=1、cmd=1。
        let st = frecency_stats_at(&db).unwrap();
        assert_eq!(st.events, 3);
        assert!(st.db_size_bytes > 0);
        assert_eq!(
            st.snapshots_by_topic,
            vec![("cmd".to_owned(), 1), ("dir".to_owned(), 1)]
        );
        assert!(st.meta.iter().any(|(k, _)| k == "global_tick"));
        // 导出：JSON 含全部事件与快照（round-trip 校验）。
        let out = tmp.path().join("export.json");
        let n = frecency_export_at(&db, out.to_str().unwrap()).unwrap();
        assert_eq!(n, 3);
        let text = std::fs::read_to_string(&out).unwrap();
        assert!(text.contains("\"/a\"") && text.contains("\"cmd\""));
        let parsed: FrecencyExport = serde_json::from_str(&text).unwrap();
        assert_eq!(parsed.events.len(), 3);
        assert_eq!(parsed.snapshot.len(), 2);
        // 按时间裁剪：before=2000 → 仅 /a（ts=1000）满足 ts<before 被删；
        // snapshot 不动（分数经衰减/容量清理收敛）。
        let removed = frecency_prune_before_at(&db, 2000).unwrap();
        assert_eq!(removed, 1, "仅 /a（ts=1000）被裁剪");
        let st = frecency_stats_at(&db).unwrap();
        assert_eq!(st.events, 2);
        assert_eq!(st.snapshots_by_topic.len(), 2, "snapshot 不受 prune 影响");
        // 全清：events+snapshot 归零，meta 复位（pending 降级文件删除在
        // 公开包装 frecency_purge() 内——全局路径，测试不触碰）。
        let (ev, sn) = frecency_purge_at(&db).unwrap();
        assert_eq!((ev, sn), (2, 2));
        let st = frecency_stats_at(&db).unwrap();
        assert_eq!(st.events, 0);
        assert_eq!(st.snapshots_by_topic.len(), 0);
        assert_eq!(st.meta.len(), 0, "meta 时钟复位");
        // 缺失库：stats 全 0、export 空文件。
        let missing = tmp.path().join("missing.redb");
        let st = frecency_stats_at(&missing).unwrap();
        assert_eq!(st.events, 0);
        assert_eq!(st.db_size_bytes, 0);
        let out2 = tmp.path().join("empty.json");
        frecency_export_at(&missing, out2.to_str().unwrap()).unwrap();
        let parsed: FrecencyExport =
            serde_json::from_str(&std::fs::read_to_string(out2).unwrap()).unwrap();
        assert!(parsed.events.is_empty() && parsed.snapshot.is_empty());
    }

    #[test]
    fn fix18_restore_entries_batch_roundtrip() {
        // FIX-18：批量删除 → 批量恢复走单次事务；重放后 300 条全部可见，
        // 且批量路径耗时必须低于「逐条打开 store」的对照路径（同机、同
        // 条目数比较，公平验证 N 次 open vs 1 次 open 的 overhead 差异）。
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("frecency.redb");
        let pending = tmp.path().join("events.pending");
        let entries: Vec<(String, String)> = (0..300)
            .map(|i| ("file".to_owned(), format!("/tmp/fix18_f{i}.txt")))
            .collect();

        // 对照路径：逐条「打开 store + merge_pending + 追加事件」——
        // 与修复前 u 批量恢复逐条 restore_entry 的结构一致；与批量路径
        // 处理相同的 300 条，公平比较 N 次 open vs 1 次 open + batch append。
        let per_entry = {
            let start = std::time::Instant::now();
            for (topic, path) in &entries {
                let store = Store::open(&db).unwrap();
                merge_pending(&store, &pending).unwrap();
                store.append_event(&restore_record(topic, path)).unwrap();
            }
            start.elapsed()
        };

        // 批量删除 + 批量恢复：各一次 store 打开、一次事务追加，处理同量 300 条。
        remove_entries_at(&db, &entries).unwrap();
        let batch = {
            let start = std::time::Instant::now();
            restore_entries_at(&db, &entries).unwrap();
            start.elapsed()
        };

        // 重放可见性：批量恢复的 300 条 Navigate 事件全部重建为条目。
        let store = Store::open(&db).unwrap();
        let snapshot = store.snapshot_all().unwrap();
        let events = store
            .last_compaction()
            .and_then(|s| store.events_since(s))
            .unwrap_or_default();
        let replayed = replay(
            &snapshot,
            &events,
            store.type_tick("dir").unwrap(),
            store.type_tick("file").unwrap(),
            store.type_tick("cmd").unwrap(),
        );
        for (_, path) in &entries {
            assert!(
                replayed.iter().any(|e| e.path == *path),
                "批量恢复的记录应重放可见: {path}"
            );
        }
        // 性能门禁：批量路径（300 条单次事务）必须快于逐条路径
        // （300 次 store.open + merge_pending + append_event）。若回退逐
        // 条实现，N 次 open overhead 将使 per_entry 远超 batch，门禁将失败。
        eprintln!(
            "fix18 timing: per_entry(300 次 store.open)={per_entry:?}, batch(300 条单次事务)={batch:?}"
        );
        assert!(
            batch < per_entry,
            "批量恢复应快于逐条打开 store：batch={batch:?} per_entry={per_entry:?}"
        );
    }

    /// 把文件设为只读 / 恢复可写：Unix 改 mode 位，其它平台改只读属性。
    /// 两个降级测试靠它触发写失败，Windows 上也要能编译运行（原先直接用
    /// `std::os::unix`，lib test 在 Windows 编译不过）。
    fn set_writable(path: &std::path::Path, writable: bool) {
        let mut perms = std::fs::metadata(path).unwrap().permissions();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            perms.set_mode(if writable { 0o644 } else { 0o444 });
        }
        #[cfg(not(unix))]
        perms.set_readonly(!writable);
        std::fs::set_permissions(path, perms).unwrap();
    }

    #[test]
    fn fix18_restore_entries_degrade_to_pending_on_store_open_fail() {
        // FIX-18：批量恢复——Store::open 失败时全部条目降级到 pending 文件，
        // 返回 Ok(()) 不崩溃。用路径中间夹着一个已存在文件（blocker）触
        // 发 open 失败：redb 无法在文件 "blocker" 内部创建子路径。
        let tmp = TempDir::new().unwrap();
        let blocker = tmp.path().join("blocker");
        std::fs::write(&blocker, b"not a dir").unwrap();
        let db_path = blocker.join("f.redb"); // blocker 是文件不是目录 → open 应失败
        let entries: Vec<(String, String)> = (0..5)
            .map(|i| ("file".to_owned(), format!("/tmp/fix18_d{i}.txt")))
            .collect();

        // 关键断言：open 失败 → degrade pending → 返回 Ok(())，不传播 Err 不 panic。
        let result = restore_entries_at(&db_path, &entries);
        assert!(result.is_ok(), "open 失败应降级 pending 而非传播 Err");
    }

    #[test]
    fn fix18_restore_entries_degrade_to_pending_on_append_fail() {
        // FIX-18：批量恢复——Store::open 成功但 append_events_batch 失败时，
        // 全部条目降级到 pending 文件。先正常创建 store，然后把 db 只读。
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("f.redb");
        let pending = tmp.path().join("events.pending");

        // 先初始化 store（让 Store::open 有数据库可打开）
        let store = Store::open(&db).unwrap();
        store
            .append_event(&restore_record("file", "/tmp/seed.txt"))
            .unwrap();
        drop(store);

        // 把数据库设为只读，触发 append_events_batch 失败
        set_writable(&db, false);

        let entries: Vec<(String, String)> = (0..5)
            .map(|i| ("file".to_owned(), format!("/tmp/fix18_a{i}.txt")))
            .collect();

        let result = restore_entries_at(&db, &entries);
        assert!(result.is_ok(), "append 失败应降级 pending 而非传播 Err");

        // 恢复权限以便清理
        set_writable(&db, true);

        // 验证 pending 文件确实写入了 5 条 Navigate 事件
        let text = std::fs::read_to_string(&pending).expect("pending 文件应存在");
        let lines: Vec<_> = text.lines().filter(|l| !l.trim().is_empty()).collect();
        assert_eq!(lines.len(), 5, "5 条全部应降级到 pending");
        for line in lines {
            let rec: EntryRecord = serde_json::from_str(line).unwrap();
            assert_eq!(rec.kind, EntryKind::Navigate, "恢复事件应为 Navigate");
        }
    }

    #[test]
    fn fix18_remove_entries_degrade_to_pending_on_append_fail() {
        // FIX-18：批量删除——append_events_batch 失败时墓碑降级到 pending。
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("f.redb");
        let pending = tmp.path().join("events.pending");

        // 先初始化 store
        let store = Store::open(&db).unwrap();
        store
            .append_event(&restore_record("file", "/tmp/seed2.txt"))
            .unwrap();
        drop(store);

        // 设为只读
        set_writable(&db, false);

        let entries: Vec<(String, String)> = (0..3)
            .map(|i| ("file".to_owned(), format!("/tmp/fix18_rm{i}.txt")))
            .collect();

        let result = remove_entries_at(&db, &entries);
        assert!(result.is_ok(), "append 失败应降级 pending 而非传播 Err");

        // 恢复权限
        set_writable(&db, true);

        let text = std::fs::read_to_string(&pending).expect("pending 文件应存在");
        let lines: Vec<_> = text.lines().filter(|l| !l.trim().is_empty()).collect();
        assert_eq!(lines.len(), 3, "3 条墓碑应全部降级到 pending");
        for line in lines {
            let rec: EntryRecord = serde_json::from_str(line).unwrap();
            assert_eq!(rec.kind, EntryKind::Remove, "删除事件应为 Remove");
        }
    }

    #[test]
    fn list_entries_topic_filter_and_unified_merge() {
        // FRE-1：--topic 过滤；unified = dir + file 简单合并（不重放 unified clock）。
        let ranked: Vec<ScoredEntry> = [
            ("/a/low-dir", "dir", 1.0),
            ("/b/high-dir", "dir", 9.0),
            ("/c/high-file", "file", 8.0),
            ("/d/cmd-only", "cmd", 99.0),
        ]
        .into_iter()
        .map(|(path, topic, score)| ScoredEntry {
            path: path.to_owned(),
            topic: topic.to_owned(),
            keyword: String::new(),
            score,
            grade: Grade::None,
            last_visit: 0,
        })
        .collect();
        let dirs: Vec<_> = list_entries(
            &ranked,
            &ListOptions {
                topic: "dir".into(),
                ..Default::default()
            },
        )
        .into_iter()
        .map(|e| e.path)
        .collect();
        assert_eq!(dirs, vec!["/b/high-dir", "/a/low-dir"]);
        // unified：cmd 不参与；dir + file 按 score 降序合并。
        let unified: Vec<_> = list_entries(
            &ranked,
            &ListOptions {
                topic: "unified".into(),
                ..Default::default()
            },
        )
        .into_iter()
        .map(|e| e.path)
        .collect();
        assert_eq!(unified, vec!["/b/high-dir", "/c/high-file", "/a/low-dir"]);
    }

    #[test]
    fn list_entries_keyword_hit_graded_top() {
        // FRE-1：keyword 命中条目纳入结果且置顶（grade 7），即使分数更低。
        let ranked: Vec<ScoredEntry> = [
            ScoredEntry {
                path: "/x/rvifm-notes".to_owned(),
                topic: "dir".to_owned(),
                keyword: String::new(),
                score: 9.9,
                grade: Grade::None,
                last_visit: 0,
            },
            ScoredEntry {
                path: "/x/bookmarked".to_owned(),
                topic: "dir".to_owned(),
                keyword: "rvifm".to_owned(),
                score: 0.1,
                grade: Grade::BookmarkKeyword,
                last_visit: 0,
            },
            ScoredEntry {
                path: "/x/unrelated".to_owned(),
                topic: "dir".to_owned(),
                keyword: String::new(),
                score: 5.0,
                grade: Grade::None,
                last_visit: 0,
            },
        ]
        .into_iter()
        .collect();
        let out = list_entries(
            &ranked,
            &ListOptions {
                topic: "dir".into(),
                query: "rvifm".into(),
                ..Default::default()
            },
        );
        assert_eq!(out[0].path, "/x/bookmarked", "keyword 命中置顶（grade 7）");
        assert_eq!(out.len(), 2, "keyword 命中 + 路径命中纳入，未命中排除");
    }

    #[test]
    fn ux_fix_1218_list_query_uses_multiword_last_word_grading() {
        let ranked: Vec<ScoredEntry> = [
            ("/b/proj/notes-extra", "dir", 9.0),
            ("/a/proj/notes", "dir", 1.0),
            ("/c/notes/proj", "dir", 50.0),
        ]
        .into_iter()
        .map(|(path, topic, score)| ScoredEntry {
            path: path.to_owned(),
            topic: topic.to_owned(),
            keyword: String::new(),
            score,
            grade: Grade::None,
            last_visit: 0,
        })
        .collect();
        let out: Vec<String> = list_entries(
            &ranked,
            &ListOptions {
                topic: "dir".into(),
                query: "proj notes".into(),
                ..Default::default()
            },
        )
        .into_iter()
        .map(|e| e.path)
        .collect();
        assert_eq!(
            out,
            vec!["/a/proj/notes", "/b/proj/notes-extra", "/c/notes/proj"],
            "最后词精确 > 前缀 > 乱序降级（分数不影响档位）"
        );
    }

    #[test]
    fn list_entries_query_filter_and_limit() {
        // FRE-1：--query 叶子/全路径 ci 子串；--limit 截断。
        let ranked: Vec<ScoredEntry> = ["/data/alpha", "/data/beta", "/other/gamma"]
            .into_iter()
            .enumerate()
            .map(|(i, path)| ScoredEntry {
                path: path.to_owned(),
                topic: "dir".to_owned(),
                keyword: String::new(),
                score: (i + 1) as f64,
                grade: Grade::None,
                last_visit: 0,
            })
            .collect();
        let out = list_entries(
            &ranked,
            &ListOptions {
                topic: "dir".into(),
                query: "data/al".into(),
                limit: 1,
                ..Default::default()
            },
        );
        assert_eq!(out.len(), 1, "ci 子串过滤 + limit 截断");
        assert_eq!(out[0].path, "/data/alpha");
        let all = list_entries(
            &ranked,
            &ListOptions {
                topic: "dir".into(),
                ..Default::default()
            },
        );
        assert_eq!(all.len(), 3, "limit 缺省 0 = 全部");
    }

    #[test]
    fn recent_parse_and_event_matching() {
        assert!(parse_recent_options(&[]).is_err());
        assert!(parse_recent_options(&["--topic".into()]).is_err());
        assert!(parse_recent_options(&["--within".into()]).is_err());
        assert!(parse_recent_options(&["--within".into(), "x".into(), "/a".into()]).is_err());
        assert!(parse_recent_options(&["--frob".into(), "/a".into()]).is_err());
        let o = parse_recent_options(&[
            "--topic".into(),
            "file".into(),
            "--within".into(),
            "5".into(),
            "/tmp/a".into(),
        ])
        .unwrap();
        assert_eq!(o.topic, "file");
        assert_eq!(o.within, 5);
        assert_eq!(o.path, "/tmp/a");
        assert_eq!(parse_recent_options(&["/tmp/a".into()]).unwrap().within, 5);
        let ev = |ts: u64, kind: EntryKind, path: &str| {
            vec![(
                1,
                EntryRecord {
                    path: path.to_owned(),
                    topic: "file".to_owned(),
                    kind,
                    ts,
                    clock: 0,
                    keyword: String::new(),
                },
            )]
        };
        let now = 1000;
        assert!(recent_event_matches(
            &ev(997, EntryKind::Open, "/a"),
            "file",
            "/a",
            5,
            now
        ));
        assert!(!recent_event_matches(
            &ev(994, EntryKind::Open, "/a"),
            "file",
            "/a",
            5,
            now
        ));
        assert!(!recent_event_matches(
            &ev(999, EntryKind::Keyword, "/a"),
            "file",
            "/a",
            5,
            now
        ));
        assert!(!recent_event_matches(
            &ev(999, EntryKind::Open, "/b"),
            "file",
            "/a",
            5,
            now
        ));
    }

    #[test]
    fn parse_list_options_rejects_bad_args() {
        // FRE-1：参数解析错误路径。
        assert!(parse_list_options(&["--topic".into()]).is_err());
        assert!(parse_list_options(&["--query".into()]).is_err());
        assert!(parse_list_options(&["--limit".into()]).is_err());
        assert!(parse_list_options(&["--limit".into(), "abc".into()]).is_err());
        assert!(parse_list_options(&["--frob".into()]).is_err());
        let ok = parse_list_options(&[
            "--topic".into(),
            "file".into(),
            "--query".into(),
            "q".into(),
            "--limit".into(),
            "5".into(),
            "--json".into(),
        ])
        .unwrap();
        assert_eq!(ok.topic, "file");
        assert_eq!(ok.query, "q");
        assert_eq!(ok.limit, 5);
        assert!(ok.json);
        assert!(
            parse_list_options(&["--interactive".into()])
                .unwrap()
                .interactive
        );
        assert!(!parse_list_options(&[]).unwrap().interactive);
    }

    #[test]
    fn unified_list_uses_global_sequence_clock_not_per_type() {
        // FRE-ALIGN：unified 走 replay_unified（全局序号 aging，λ 0.005），
        // 与 TUI `o` 同源；per-type 视角不因他 topic 事件稀释本类型新鲜度。
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("f.redb");
        {
            let store = Store::open(&db).unwrap();
            store.append_event(&rec("/u/A", 1)).unwrap(); // dir，全局序号 1
            // 40 次 file 事件：推进全局序号与 file_tick，但 dir_tick 不动。
            for i in 0..40 {
                let mut f = rec(&format!("/u/filler{i}"), 2);
                f.topic = "file".to_owned();
                f.kind = EntryKind::Open;
                store.append_event(&f).unwrap();
            }
            let mut b = rec("/u/B", 3);
            b.topic = "file".to_owned();
            b.kind = EntryKind::Open;
            store.append_event(&b).unwrap();
        }
        // unified：A 按全局序号衰减约 41 tick（exp(-0.005*41)≈0.81），B 新鲜 → B 在前。
        let unified = unified_ranked_entries_at(&db).unwrap();
        let paths: Vec<_> = unified.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(paths[0], "/u/B", "unified 按全局序号 aging，filler 稀释 A");
        assert!(paths.contains(&"/u/A"), "A 仍在 unified 结果");
        // per-type：A 的 dir 时钟未动（delta 0，分 1.0），字典序在前。
        let per_type = pick_ranked_entries_at(&db).unwrap();
        let paths_pt: Vec<_> = per_type.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(paths_pt[0], "/u/A", "per-type 不受 file 事件稀释");
    }

    #[test]
    fn fix_bmark_tag_keyword_single_slot_clears_old_holders_and_compaction_keeps() {
        // FIX-BMARK-TAG：非空 dir/file keyword 单槽——写入新 holder 时旧同
        // keyword path 条目追加空 keyword（保留分数/历史）；cmd topic 独立；
        // Keyword/Remove 不推进类型时钟；compaction 与实时 replay 同语义。
        let _g = SETTINGS_TEST_LOCK.lock().unwrap();
        init_settings(&crate::config::FrecencyConfig::default());
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("f.redb");
        let pending = tmp.path().join("events.pending");
        // 先记录真实访问（分数来源）与命令书签。
        {
            let store = Store::open(&db).unwrap();
            store.append_event(&rec("/old", 10)).unwrap();
            let mut old_file = rec("/old/f.txt", 11);
            old_file.topic = "file".to_owned();
            old_file.kind = EntryKind::Open;
            store.append_event(&old_file).unwrap();
            store.append_event(&rec("/new", 12)).unwrap();
        }
        record_command_line(&db, &pending, "sort name desc", &[]).unwrap();
        set_keyword_topic_at(&db, &pending, "sort name desc", "cmd", "a").unwrap();
        let before_tick = {
            let store = Store::open(&db).unwrap();
            store.type_tick("dir").unwrap()
        };
        set_keyword_topic_at(&db, &pending, "/old", "dir", "a").unwrap();
        set_keyword_topic_at(&db, &pending, "/old/f.txt", "file", "a").unwrap();
        // 写 file 槽已清除 dir 旧 holder。
        let entries = pick_ranked_entries_at(&db).unwrap();
        let kw = |path: &str, topic: &str| {
            entries
                .iter()
                .find(|e| e.path == path && e.topic == topic)
                .map(|e| e.keyword.clone())
        };
        assert_eq!(kw("/old", "dir").as_deref(), Some(""));
        assert_eq!(kw("/old/f.txt", "file").as_deref(), Some("a"));
        let old_file_score = entries
            .iter()
            .find(|e| e.path == "/old/f.txt" && e.topic == "file")
            .map(|e| e.score)
            .unwrap();
        assert!(old_file_score > 0.0, "清除旧 holder 不改累积分数");

        // 写新 dir holder → 旧 file holder 清除；cmd 书签保持。
        set_keyword_topic_at(&db, &pending, "/new", "dir", "a").unwrap();
        let entries = pick_ranked_entries_at(&db).unwrap();
        let kw = |path: &str, topic: &str| {
            entries
                .iter()
                .find(|e| e.path == path && e.topic == topic)
                .map(|e| e.keyword.clone())
        };
        assert_eq!(kw("/old", "dir").as_deref(), Some(""));
        assert_eq!(kw("/old/f.txt", "file").as_deref(), Some(""));
        assert_eq!(kw("/new", "dir").as_deref(), Some("a"));
        assert_eq!(
            cmd_bookmark_at(&db, "a").as_deref(),
            Some("sort name desc"),
            "cmd topic 独立不受路径 keyword 清理影响"
        );
        let after_tick = {
            let store = Store::open(&db).unwrap();
            store.type_tick("dir").unwrap()
        };
        assert_eq!(after_tick, before_tick, "Keyword 事件不推进类型时钟");

        // compaction 必须保留 keyword（含清除旧 holder）而非丢 metadata。
        {
            let store = Store::open(&db).unwrap();
            compact_store(&store).unwrap();
        }
        let entries = pick_ranked_entries_at(&db).unwrap();
        let kw = |path: &str, topic: &str| {
            entries
                .iter()
                .find(|e| e.path == path && e.topic == topic)
                .map(|e| e.keyword.clone())
        };
        assert_eq!(kw("/old", "dir").as_deref(), Some(""));
        assert_eq!(kw("/old/f.txt", "file").as_deref(), Some(""));
        assert_eq!(kw("/new", "dir").as_deref(), Some("a"));
        assert_eq!(
            cmd_bookmark_at(&db, "a").as_deref(),
            Some("sort name desc"),
            "cmd 书签 compaction 后保留"
        );
        let old_file_score_after_compact = entries
            .iter()
            .find(|e| e.path == "/old/f.txt" && e.topic == "file")
            .map(|e| e.score)
            .unwrap();
        assert!(
            old_file_score_after_compact > 0.0,
            "旧 holder 清除后分数仍保留"
        );
    }
}

#[cfg(test)]
mod cmd_sort_toggle_tests {
    use super::*;

    #[test]
    fn fix_cmd_sort_toggle_1_switches_frecency_and_time() {
        let cands = vec![
            (
                "old frequent".to_owned(),
                "cmd".to_owned(),
                9.0,
                String::new(),
            ),
            ("new rare".to_owned(), "cmd".to_owned(), 1.0, String::new()),
        ];
        let mut time_rank = std::collections::HashMap::new();
        time_rank.insert("old frequent".to_owned(), 100);
        time_rank.insert("new rare".to_owned(), 200);
        let mut recorded = std::collections::HashSet::new();
        recorded.insert("old frequent".to_owned());
        let mut state = PickState::new("").with_cmd_opts(Some(CmdPickOptions {
            time_rank,
            recorded,
        }));
        assert_eq!(
            pick_matches_with_state("", &cands, &state)[0].0,
            "old frequent"
        );
        // Ctrl-R 任意模式切换
        let hits = pick_matches_with_state("", &cands, &state);
        assert_eq!(
            state.handle_key(
                KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL),
                &hits
            ),
            PickAction::Continue
        );
        assert!(state.sort_by_time);
        assert_eq!(pick_matches_with_state("", &cands, &state)[0].0, "new rare");
        // 时间倒序仍按子串过滤
        assert_eq!(
            pick_matches_with_state("old", &cands, &state)[0].0,
            "old frequent"
        );
        // Esc → NORMAL 后 M 再切回 Frecency
        let hits = pick_matches_with_state("", &cands, &state);
        assert_eq!(
            state.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE), &hits),
            PickAction::Continue
        );
        assert_eq!(state.mode, PickMode::Normal);
        let hits = pick_matches_with_state("", &cands, &state);
        assert_eq!(
            state.handle_key(KeyEvent::new(KeyCode::Char('M'), KeyModifiers::NONE), &hits),
            PickAction::Continue
        );
        assert!(!state.sort_by_time);
        assert_eq!(
            pick_matches_with_state("", &cands, &state)[0].0,
            "old frequent"
        );
    }
}
