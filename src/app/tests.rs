pub(crate) use super::*;
pub(crate) use crate::config::Config;
pub(crate) use crate::keymap::Key;
pub(crate) use crate::tab::{FileItem, Location};
pub(crate) use std::collections::HashSet;
pub(crate) use std::fs;
pub(crate) use std::path::Path;
pub(crate) use std::path::PathBuf;
pub(crate) use tempfile::TempDir;

fn rank_progress(
    mastered_items: usize,
    core_complete: bool,
    wrong: bool,
) -> crate::tutor::TutorProgress {
    let mut progress = crate::tutor::TutorProgress::new();
    let mut left = mastered_items;
    for module in crate::tutor::builtin_modules() {
        let mut entry = crate::tutor::ModuleProgress::default();
        for item in &module.items {
            if left > 0 {
                entry.mastered.push(item.id.clone());
                left -= 1;
            }
        }
        if core_complete && module.id == "core_nav" {
            for item in &module.items {
                if !entry.mastered.contains(&item.id) {
                    entry.mastered.push(item.id.clone());
                }
            }
        }
        if wrong && !entry.mastered.is_empty() {
            entry.skipped.push("legacy_wrong".to_owned());
        }
        progress.insert(module.id.clone(), entry);
    }
    progress
}

fn frec_state_with(entries: Vec<crate::frecency::ScoredEntry>, query: &str) -> AppState {
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().pane_frecency = Some(crate::tab::FrecencyPane {
        sort_mode: crate::tab::FrecencySortMode::Frecency,
        entries,
        query: query.to_owned(),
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
    });
    state
}

/// 测试辅助：viewport 高度 10（半页步进 4）；丢弃提示消息。
fn press(
    state: &mut AppState,
    input: &mut InputState,
    code: KeyCode,
    mods: KeyModifiers,
) -> Outcome {
    let mut msg = None;
    press_msg(state, input, &mut msg, code, mods)
}

/// 测试辅助：保留提示消息（搜索相关测试用）。
fn press_msg(
    state: &mut AppState,
    input: &mut InputState,
    msg: &mut Option<String>,
    code: KeyCode,
    mods: KeyModifiers,
) -> Outcome {
    handle_key(state, input, msg, KeyEvent::new(code, mods), 10)
}

/// 测试辅助：模拟事件循环——按键后同步预览跟随（生产代码在绘制前调用）。
fn press_follow(
    state: &mut AppState,
    input: &mut InputState,
    msg: &mut Option<String>,
    code: KeyCode,
    mods: KeyModifiers,
) -> Outcome {
    let out = press_msg(state, input, msg, code, mods);
    state.active_tab_mut().refresh_viewer_follow(0, |_| false);
    // M53-8/PREVIEW-DEBOUNCE：测试模拟「用户停顿后」——强制刷新目标。
    if state.active_tab().view_mode && !state.active_tab().preview_focus {
        state.active_tab_mut().activate_viewer();
        state.active_tab_mut().viewer_pending = None;
    }
    out
}

fn make_state(n: usize) -> (TempDir, AppState) {
    let tmp = TempDir::new().unwrap();
    for i in 0..n {
        fs::write(tmp.path().join(format!("f{i:02}")), "").unwrap();
    }
    let state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    (tmp, state)
}

fn tab_at(path: &str) -> Tab {
    Tab {
        location: Location::Physical(PathBuf::from(path)),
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
        thumb_grid: None,
        pane_frecency: None,
        sort: None,
        pending_sort: None,
        pre_remote: None,
        visual: None,
        filter: None,
        type_filter: crate::tab::TypeFilter::All,
        tags: HashSet::new(),
        char_search: None,
        tree: None,
        right: crate::tab::Pane::from_physical(Path::new("."), Config::default()).unwrap(),
        focus: Default::default(),
        view_mode: false,
        preview_focus: false,
        archive_preview_key: None,
        docker_return: None,
        docker_dormant: None,
        archive_preview_tmp: None,
        viewer_pending: None,
        archive_preview_pending: None,
        archive_preview_inflight: None,
        archive_preview_failed: None,
        remote_dir_preview: None,
        on_parent_row: false,
        name: None,
        cursor_memory: std::collections::HashMap::new(),
        scroll_memory: std::collections::HashMap::new(),
    }
}

/// M32-1 测试用 mock：可控返回连接类/非连接类错误（as_any None →
/// 不支持重连——原样放回并上浮，不 panic）。
struct ReconnectMockFs {
    err: crate::remote::RemoteError,
}

impl crate::remote::RemoteFs for ReconnectMockFs {
    fn list(
        &self,
        _path: &Path,
    ) -> Result<Vec<crate::remote::RemoteEntry>, crate::remote::RemoteError> {
        Err(self.err.clone())
    }
    fn read(&self, _path: &Path) -> Result<Vec<u8>, crate::remote::RemoteError> {
        Err(self.err.clone())
    }
    fn metadata(
        &self,
        _path: &Path,
    ) -> Result<crate::remote::RemoteMeta, crate::remote::RemoteError> {
        Err(self.err.clone())
    }
    fn write(&self, _path: &Path, _data: &[u8]) -> Result<(), crate::remote::RemoteError> {
        Err(self.err.clone())
    }
}

/// M36-2 计数 mock：read 成功 + 计数（验证单次读取——R-3 双读修复）。
struct CountingMockFs {
    content: Vec<u8>,
    mtime: u64,
    read_count: std::sync::atomic::AtomicUsize,
}

impl crate::remote::RemoteFs for CountingMockFs {
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }
    fn list(
        &self,
        _path: &Path,
    ) -> Result<Vec<crate::remote::RemoteEntry>, crate::remote::RemoteError> {
        Ok(Vec::new())
    }
    fn read(&self, _path: &Path) -> Result<Vec<u8>, crate::remote::RemoteError> {
        self.read_count
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok(self.content.clone())
    }
    fn metadata(
        &self,
        _path: &Path,
    ) -> Result<crate::remote::RemoteMeta, crate::remote::RemoteError> {
        Ok(crate::remote::RemoteMeta {
            size: self.content.len() as u64,
            mtime: self.mtime,
            is_dir: false,
        })
    }
}

/// M26-1：SpawnJob → 执行作业体 → 回包入撤销栈（模拟 run 循环回包路径）。
/// 返回（撤销记录数, 终态）。
fn run_job_from_outcome(
    state: &mut AppState,
    outcome: Result<ExecOutcome, String>,
) -> (usize, crate::state::JobStatus) {
    match outcome {
        Ok(ExecOutcome::SpawnJob {
            op,
            names,
            target,
            base,
            ..
        }) => {
            let (ops, status) = execute_job_body(
                &op,
                &names,
                &base,
                &target,
                0,
                &crate::state::JobControls {
                    cancel: &std::sync::atomic::AtomicBool::new(false),
                    pause: &std::sync::atomic::AtomicBool::new(false),
                    progress: &crate::state::JobProgress::default(),
                },
            );
            let n = ops.len();
            for uop in ops {
                state.undo_stack.push(uop);
            }
            (n, status)
        }
        other => panic!("expected SpawnJob, got {other:?}"),
    }
}

#[test]
#[cfg(unix)]
fn m256_find_git_tui_priority() {
    use std::os::unix::fs::PermissionsExt as _;
    let d1 = TempDir::new().unwrap();
    let d2 = TempDir::new().unwrap();
    // d1 有 lazygit、d2 有 gitui → 优先级取 gitui。
    let mk = |dir: &TempDir, name: &str| {
        let p = dir.path().join(name);
        fs::write(&p, "#!/bin/sh\n").unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
    };
    mk(&d1, "lazygit");
    mk(&d2, "gitui");
    assert_eq!(
        crate::git::find_git_tui_in(&[d1.path().to_path_buf(), d2.path().to_path_buf()]),
        Some("gitui"),
        "优先级 gitui > ziggity > lazygit"
    );
    // 仅 ziggity → 命中中间档。
    let d3 = TempDir::new().unwrap();
    mk(&d3, "ziggity");
    assert_eq!(
        crate::git::find_git_tui_in(&[d3.path().to_path_buf()]),
        Some("ziggity")
    );
    // 全部缺失 → None（空目录）。
    let d4 = TempDir::new().unwrap();
    assert_eq!(
        crate::git::find_git_tui_in(&[d4.path().to_path_buf()]),
        None
    );
}

fn scored(path: &str, topic: &str, score: f64) -> crate::frecency::ScoredEntry {
    crate::frecency::ScoredEntry {
        path: path.to_owned(),
        topic: topic.to_owned(),
        keyword: String::new(),
        score,
        grade: crate::frecency::Grade::None,
        last_visit: 0,
    }
}

static TRASH_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// 打开全局 frecency store 的测试须串行（M21-F1 踩坑，同 M13-10
/// trash 锁先例）：redb `Database already open` 无重试，并行下偶发
/// 互斥冲突（本机 3/3 复现）。
static STORE_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// 内存 mock 远端（M19-2/M20 测试用）——flat path → entry 模型。
struct MockRemote {
    entries: std::sync::Mutex<std::collections::BTreeMap<String, crate::remote::RemoteEntry>>,
}
impl MockRemote {
    fn seed(&self, path: &str, name: &str, is_dir: bool, size: u64) {
        let key = format!("{}/{}", path.trim_end_matches('/'), name);
        self.entries.lock().unwrap().insert(
            key,
            crate::remote::RemoteEntry {
                name: name.to_owned(),
                is_dir,
                size,
                mtime: 0,
            },
        );
    }
}
impl crate::remote::RemoteFs for MockRemote {
    fn list(
        &self,
        path: &std::path::Path,
    ) -> Result<Vec<crate::remote::RemoteEntry>, crate::remote::RemoteError> {
        let prefix = format!(
            "{}/",
            path.to_string_lossy()
                .replace('\\', "/")
                .trim_end_matches('/')
        );
        let out: Vec<crate::remote::RemoteEntry> = self
            .entries
            .lock()
            .unwrap()
            .iter()
            .filter(|(k, _)| k.starts_with(&prefix) && !k[prefix.len()..].contains('/'))
            .map(|(_, v)| v.clone())
            .collect();
        Ok(out)
    }
    fn read(&self, path: &std::path::Path) -> Result<Vec<u8>, crate::remote::RemoteError> {
        let key = path.to_string_lossy().replace('\\', "/");
        self.entries
            .lock()
            .unwrap()
            .get(&key)
            .map(|_| b"mock content".to_vec())
            .ok_or(crate::remote::RemoteError::NotFound(key))
    }
    fn metadata(
        &self,
        path: &std::path::Path,
    ) -> Result<crate::remote::RemoteMeta, crate::remote::RemoteError> {
        let key = path.to_string_lossy().replace('\\', "/");
        self.entries
            .lock()
            .unwrap()
            .get(&key)
            .map(|e| crate::remote::RemoteMeta {
                size: e.size,
                mtime: e.mtime,
                is_dir: e.is_dir,
            })
            .ok_or(crate::remote::RemoteError::NotFound(key))
    }
    fn write(&self, path: &std::path::Path, data: &[u8]) -> Result<(), crate::remote::RemoteError> {
        let key = path.to_string_lossy().replace('\\', "/");
        let name = key.rsplit('/').next().unwrap_or_default().to_owned();
        self.entries.lock().unwrap().insert(
            key,
            crate::remote::RemoteEntry {
                name,
                is_dir: false,
                size: data.len() as u64,
                mtime: 0,
            },
        );
        Ok(())
    }
    fn remove(&self, path: &std::path::Path) -> Result<(), crate::remote::RemoteError> {
        self.entries
            .lock()
            .unwrap()
            .remove(&path.to_string_lossy().replace('\\', "/"));
        Ok(())
    }
    fn rename(
        &self,
        from: &std::path::Path,
        to: &std::path::Path,
    ) -> Result<(), crate::remote::RemoteError> {
        let fk = from.to_string_lossy().replace('\\', "/");
        let tk = to.to_string_lossy().replace('\\', "/");
        let mut map = self.entries.lock().unwrap();
        let entry = map
            .remove(&fk)
            .ok_or(crate::remote::RemoteError::NotFound(fk))?;
        map.insert(tk, entry);
        Ok(())
    }
    fn create_dir(&self, path: &std::path::Path) -> Result<(), crate::remote::RemoteError> {
        let key = path.to_string_lossy().replace('\\', "/");
        // M22-4：镜像 SFTP 语义——已存在返回 Err（此前 mock 静默覆盖）。
        if self.entries.lock().unwrap().contains_key(&key) {
            return Err(crate::remote::RemoteError::Other(format!(
                "mkdir: 已存在: {key}"
            )));
        }
        let name = key.rsplit('/').next().unwrap_or_default().to_owned();
        self.entries.lock().unwrap().insert(
            key,
            crate::remote::RemoteEntry {
                name,
                is_dir: true,
                size: 0,
                mtime: 0,
            },
        );
        Ok(())
    }
    fn move_to_trash(
        &self,
        path: &std::path::Path,
    ) -> Result<std::path::PathBuf, crate::remote::RemoteError> {
        let trash = std::path::PathBuf::from(format!(
            "/tmp/rvifm-mock-trash/{}",
            path.file_name().unwrap_or_default().to_string_lossy()
        ));
        self.rename(path, &trash)?;
        Ok(trash)
    }
    fn restore_from_trash(
        &self,
        trash_path: &std::path::Path,
        orig: &std::path::Path,
    ) -> Result<(), crate::remote::RemoteError> {
        self.rename(trash_path, orig)
    }
    fn remove_permanent(&self, path: &std::path::Path) -> Result<(), crate::remote::RemoteError> {
        self.remove(path)
    }
    fn remove_dir(&self, path: &std::path::Path) -> Result<(), crate::remote::RemoteError> {
        self.remove(path)
    }
}

fn mock_remote_state() -> (TempDir, AppState) {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("local.txt"), "").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mock = MockRemote {
        entries: std::sync::Mutex::new(std::collections::BTreeMap::new()),
    };
    mock.seed("/", "docs", true, 0);
    mock.seed("/", "readme.md", false, 13);
    // M22-5：远端 :grep 测试需要 /docs/notes.md（read 固定返回 mock content）。
    mock.seed("/docs", "notes.md", false, 12);
    register_remote_session(&mut state, "dev", Box::new(mock));
    (tmp, state)
}

fn frecency_pane_fixture(normal: bool, preview_focus: bool) -> crate::tab::FrecencyPane {
    crate::tab::FrecencyPane {
        sort_mode: crate::tab::FrecencySortMode::Frecency,
        entries: Vec::new(),
        query: String::new(),
        cursor: 0,
        normal,
        preview_focus,
        preview_open: preview_focus,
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

fn cmd_comp(candidates: &[&str]) -> CmdComp {
    CmdComp {
        candidates: candidates.iter().map(|s| s.to_string()).collect(),
        ..Default::default()
    }
}

fn badge_test_badges() -> Vec<crate::app::render::RankBadge> {
    [
        "入门", "炼气", "筑基", "金丹", "元婴", "化神", "炼虚", "合体", "大乘", "渡劫", "真仙",
    ]
    .iter()
    .map(|name| crate::app::render::RankBadge {
        name: (*name).to_owned(),
        color: crate::app::render::tutor_rank_theme_color(name),
    })
    .collect()
}

fn badge_flat(lines: &[ratatui::text::Line<'static>]) -> String {
    lines
        .iter()
        .flat_map(|l| l.spans.iter())
        .map(|s| s.content.as_ref())
        .collect()
}

// ── 子模块（按主题拆分，见 src/app/tests/） ──
mod archive_mod;
mod command_mod;
mod docker_ui_14_mod;
mod docker_ui_15_mod;
mod docker_ui_16_mod;
mod ext_title_1_mod;
mod fix_curseatch_view_mod;
mod frecency_mod;
mod git_mod;
mod keys_mod;
mod match_hilite_1_mod;
mod message_log_mod;
mod misc_mod;
mod ops_mod;
mod pdf_opt_1_mod;
mod preview_mod;
mod remote_list_mod;
mod remote_mod;
mod render_mod;
mod replace_mod;
mod search_align_1_mod;
mod search_mod;
mod search_token_count_mod;
mod single_search_1_mod;
mod tutor_mod;
mod visual_mod;
