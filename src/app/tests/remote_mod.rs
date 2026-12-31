use super::*;

#[test]
fn m394_remote_confirm_and_enter_unreachable() {
    // M39-4：指纹确认重连（不可达主机）——失败返回可读错误、不注册会话、
    // TUI 状态不变（SPEC M39-4：失败/取消后状态一致）。
    let (_tmp, mut state) = make_state(1);
    let loc_before = state.active_tab().location.clone();
    let mut params = crate::remote::sftp::SftpParams::new("127.0.0.1");
    params.port = 1;
    params.name = "dead".to_owned();
    let r = remote_confirm_and_enter(&mut state, "dead", &params);
    assert!(r.is_err());
    assert!(
        !state.remote_sessions.contains_key("dead"),
        "失败不注册会话"
    );
    assert_eq!(state.active_tab().location, loc_before, "位置不变");
}

#[test]
fn m22_4_remote_mk_enters_and_reject_message_updated() {
    // ACCEPTANCE §21 M22-4：远端 `:mk d1` 创建并进入；已存在返回 Err
    // 不进入；未接命令提示已更新为"远端不支持"。
    let (_tmp, mut state) = mock_remote_state();
    remote_enter(&mut state, "dev", std::path::Path::new("/")).unwrap();

    // :mk d1 → 创建并进入。
    exec_command_impl(&mut state, "mk d1").unwrap();
    assert_eq!(
        state.active_tab().location,
        Location::Remote {
            remote: "dev".to_owned(),
            path: std::path::PathBuf::from("/d1")
        },
        ":mk 进入新目录"
    );
    // 再 :mk d1（当前已在 /d1，创建 /d1/d1）→ 成功进入 /d1/d1？——语义
    // 与本地一致：相对当前目录。测已存在失败：回根目录再 mk docs。
    remote_navigate(&mut state, std::path::Path::new("/")).unwrap();
    assert!(
        exec_command_impl(&mut state, "mk docs").is_err(),
        "已存在 Err"
    );
    assert_eq!(
        state.active_tab().location,
        Location::Remote {
            remote: "dev".to_owned(),
            path: std::path::PathBuf::from("/")
        },
        "失败不进入"
    );

    // 未接命令：提示文本已更新（无"在 M20 接入"）。
    let err = exec_command_impl(&mut state, "nosuchcmd").unwrap_err();
    assert!(err.contains("远端不支持"), "提示修正: {err}");
    assert!(!err.contains("M20"), "无过时表述: {err}");
}

#[test]
fn m22_5_remote_find_grep_and_locate() {
    // ACCEPTANCE §21 M22-5：远端 :find/:grep 结果虚拟目录 + 定位跳回远端
    // 父目录（mock 后端；read 返回固定 "mock content"）。
    let (_tmp, mut state) = mock_remote_state();
    remote_enter(&mut state, "dev", std::path::Path::new("/")).unwrap();

    // :find readme → 结果虚拟目录（远端绝对路径显示）。
    exec_command_impl(&mut state, "find readme").unwrap();
    assert!(state.active_tab().in_results());
    let names: Vec<String> = state
        .active_tab()
        .entries
        .iter()
        .map(|i| i.name.clone())
        .collect();
    assert!(
        names.iter().any(|n| n.contains("/readme.md")),
        "远端 find 命中: {names:?}"
    );

    // l 定位 → 退出结果视图 + 回远端父目录 + 光标在 readme.md。
    assert!(remote_locate_result(&mut state).is_ok());
    assert!(!state.active_tab().in_results(), "定位退出结果视图");
    assert_eq!(
        state.active_tab().location,
        Location::Remote {
            remote: "dev".to_owned(),
            path: std::path::PathBuf::from("/")
        }
    );
    assert_eq!(
        state
            .active_tab()
            .entries
            .get(state.active_tab().cursor)
            .map(|i| i.name.clone()),
        Some("readme.md".to_owned()),
        "光标定位命中文件"
    );

    // :grep content（read 固定返回 "mock content"）→ 命中 /docs/notes.md:1。
    exec_command_impl(&mut state, "grep content").unwrap();
    assert!(state.active_tab().in_results());
    let has_hit = state
        .active_tab()
        .results
        .as_ref()
        .map(|r| {
            r.items
                .iter()
                .any(|i| i.path == std::path::Path::new("/docs/notes.md") && i.line == Some(1))
        })
        .unwrap_or(false);
    assert!(has_hit, "grep 命中远端文件行: {names:?}");

    // 定位 notes.md 命中项（mock read 内容固定，readme.md 也命中——
    // cursor 移到 /docs/notes.md 条目再定位）。
    let idx = state
        .active_tab()
        .results
        .as_ref()
        .unwrap()
        .items
        .iter()
        .position(|i| i.path == std::path::Path::new("/docs/notes.md"))
        .unwrap();
    state.active_tab_mut().cursor = idx;
    assert!(remote_locate_result(&mut state).is_ok());
    assert_eq!(
        state.active_tab().location,
        Location::Remote {
            remote: "dev".to_owned(),
            path: std::path::PathBuf::from("/docs")
        },
        "grep 定位回父目录"
    );
}

#[test]
fn m22_6_remote_open_downloads_temp_copy_and_cleanup() {
    // ACCEPTANCE §21 M22-6：远端文件打开生成临时副本（read→write）并
    // 登记清理；cleanup_temp_opens 删除副本。opener 调用本身不可测
    // （Windows cmd start 阻塞——FEAT-3 教训），下载/清理直测。
    let (_tmp, mut state) = mock_remote_state();
    let copy = remote_download_copy(&mut state, "dev", std::path::Path::new("/readme.md")).unwrap();
    let bytes = fs::read(&copy).unwrap();
    assert_eq!(bytes, b"mock content", "副本内容与远端一致");
    assert!(
        copy.file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("rvifm-open-"),
        "副本前缀: {}",
        copy.display()
    );
    assert!(state.temp_opens.contains(&copy), "登记待清理");

    cleanup_temp_opens(&mut state);
    assert!(!copy.exists(), "退出清理删除副本");
    assert!(state.temp_opens.is_empty(), "登记清空");

    // 会话缺失：可读错误。
    let r = remote_download_copy(&mut state, "nope", std::path::Path::new("/x"));
    assert!(r.unwrap_err().contains("会话已断开"));
}

#[test]
fn m912_upload_is_streamed_and_content_matches() {
    use std::sync::{Arc, Mutex};
    struct MemFs(Arc<Mutex<std::collections::HashMap<std::path::PathBuf, Vec<u8>>>>);
    impl crate::remote::RemoteFs for MemFs {
        fn list(
            &self,
            _path: &std::path::Path,
        ) -> Result<Vec<crate::remote::RemoteEntry>, crate::remote::RemoteError> {
            Ok(Vec::new())
        }
        fn read(&self, path: &std::path::Path) -> Result<Vec<u8>, crate::remote::RemoteError> {
            Ok(self
                .0
                .lock()
                .unwrap()
                .get(path)
                .cloned()
                .unwrap_or_default())
        }
        fn metadata(
            &self,
            path: &std::path::Path,
        ) -> Result<crate::remote::RemoteMeta, crate::remote::RemoteError> {
            let size = self
                .0
                .lock()
                .unwrap()
                .get(path)
                .map(|v| v.len() as u64)
                .unwrap_or(0);
            Ok(crate::remote::RemoteMeta {
                size,
                mtime: 0,
                is_dir: false,
            })
        }
        fn write_range(
            &self,
            path: &std::path::Path,
            offset: u64,
            data: &[u8],
        ) -> Result<(), crate::remote::RemoteError> {
            let mut map = self.0.lock().unwrap();
            let buf = map.entry(path.to_path_buf()).or_default();
            let start = (offset as usize).min(buf.len());
            buf.resize(start.max(buf.len()), 0);
            buf.extend_from_slice(data);
            Ok(())
        }
    }
    let tmp = TempDir::new().unwrap();
    let src = tmp.path().join("big.bin");
    let data: Vec<u8> = (0..2_500_000u64).map(|i| (i % 251) as u8).collect();
    fs::write(&src, &data).unwrap();
    let store = Arc::new(Mutex::new(std::collections::HashMap::new()));
    let fs = MemFs(store.clone());
    let dest = std::path::PathBuf::from("/remote/big.bin");
    crate::app::exec::upload_chunked(&fs, &src, &dest).unwrap();
    assert_eq!(store.lock().unwrap().get(&dest).cloned().unwrap(), data);
}

#[test]
fn m913_download_is_streamed_and_content_matches() {
    struct MemFs(Vec<u8>);
    impl crate::remote::RemoteFs for MemFs {
        fn list(
            &self,
            _p: &std::path::Path,
        ) -> Result<Vec<crate::remote::RemoteEntry>, crate::remote::RemoteError> {
            Ok(Vec::new())
        }
        fn read(&self, _p: &std::path::Path) -> Result<Vec<u8>, crate::remote::RemoteError> {
            Ok(self.0.clone())
        }
        fn metadata(
            &self,
            _p: &std::path::Path,
        ) -> Result<crate::remote::RemoteMeta, crate::remote::RemoteError> {
            Ok(crate::remote::RemoteMeta {
                size: self.0.len() as u64,
                mtime: 0,
                is_dir: false,
            })
        }
    }
    let tmp = TempDir::new().unwrap();
    let data: Vec<u8> = (0..2_500_000u64).map(|i| (i % 239) as u8).collect();
    let fs = MemFs(data.clone());
    let dest = tmp.path().join("downloaded.bin");
    crate::app::exec::download_chunked(&fs, std::path::Path::new("/remote.bin"), &dest).unwrap();
    assert_eq!(fs::read(&dest).unwrap(), data);
}

#[test]
fn m914_queue_overlay_shows_states_and_bidirectional_entries() {
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    for (i, dir) in [
        crate::app::jobs::TransferDirection::Upload,
        crate::app::jobs::TransferDirection::Download,
    ]
    .into_iter()
    .enumerate()
    {
        state.transfer_queue.push(crate::state::TransferQueueEntry {
            direction: dir,
            src: PathBuf::from(format!("/src{i}")),
            dest: PathBuf::from(format!("/dst{i}")),
            tab_id: 0,
            remote: "r".to_owned(),
            state: if i == 0 {
                crate::state::TransferState::Paused
            } else {
                crate::state::TransferState::Failed
            },
            transferred: 128,
            retries: 1,
            error: None,
            in_flight: false,
        });
    }
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 10)).unwrap();
    terminal
        .draw(|f| render(f, &state, &InputMode::Queue { cursor: 0 }, None))
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut text = String::new();
    for y in 0..10u16 {
        for x in 0..100u16 {
            text.push_str(buf[(x, y)].symbol());
        }
    }
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(compact.contains("已暂停"), "{compact}");
    assert!(compact.contains("失败(重试1)"), "{compact}");
    assert!(
        compact.contains('↑') && compact.contains('↓'),
        "双向条目: {compact}"
    );
}

#[test]
fn m915_in_memory_guard_rejects_large_remote_file() {
    struct LargeMetaFs;
    impl crate::remote::RemoteFs for LargeMetaFs {
        fn list(
            &self,
            _p: &std::path::Path,
        ) -> Result<Vec<crate::remote::RemoteEntry>, crate::remote::RemoteError> {
            Ok(Vec::new())
        }
        fn read(&self, _p: &std::path::Path) -> Result<Vec<u8>, crate::remote::RemoteError> {
            panic!("不应整文件读取")
        }
        fn metadata(
            &self,
            _p: &std::path::Path,
        ) -> Result<crate::remote::RemoteMeta, crate::remote::RemoteError> {
            Ok(crate::remote::RemoteMeta {
                size: 100 * 1024 * 1024,
                mtime: 0,
                is_dir: false,
            })
        }
    }
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state
        .remote_sessions
        .insert("r".to_owned(), std::sync::Arc::new(LargeMetaFs));
    let err =
        crate::app::exec::remote_download_copy(&mut state, "r", std::path::Path::new("/big.bin"))
            .unwrap_err();
    assert!(err.contains("max_in_memory_bytes"), "{err}");
}

#[test]
fn m916_upload_resumes_after_two_simulated_disconnects() {
    use std::sync::{Arc, Mutex};
    struct FlakyFs {
        data: Arc<Mutex<Vec<u8>>>,
        attempts: Arc<Mutex<usize>>,
    }
    impl crate::remote::RemoteFs for FlakyFs {
        fn list(
            &self,
            _p: &std::path::Path,
        ) -> Result<Vec<crate::remote::RemoteEntry>, crate::remote::RemoteError> {
            Ok(Vec::new())
        }
        fn read(&self, _p: &std::path::Path) -> Result<Vec<u8>, crate::remote::RemoteError> {
            Ok(self.data.lock().unwrap().clone())
        }
        fn metadata(
            &self,
            _p: &std::path::Path,
        ) -> Result<crate::remote::RemoteMeta, crate::remote::RemoteError> {
            Ok(crate::remote::RemoteMeta {
                size: self.data.lock().unwrap().len() as u64,
                mtime: 0,
                is_dir: false,
            })
        }
        fn write_range(
            &self,
            _p: &std::path::Path,
            offset: u64,
            bytes: &[u8],
        ) -> Result<(), crate::remote::RemoteError> {
            let mut a = self.attempts.lock().unwrap();
            *a += 1;
            if *a <= 2 {
                // 前两次写入在首块之后失败，模拟断网。
                let cur = self.data.lock().unwrap().len();
                let mut d = self.data.lock().unwrap();
                d.resize((offset as usize).max(cur), 0);
                return Err(crate::remote::RemoteError::Connect("net down".to_owned()));
            }
            let start = (offset as usize).min(self.data.lock().unwrap().len());
            let mut d = self.data.lock().unwrap();
            let new_len = start.max(d.len());
            d.resize(new_len, 0);
            d.extend_from_slice(bytes);
            Ok(())
        }
    }
    let tmp = TempDir::new().unwrap();
    let src = tmp.path().join("big.bin");
    let data: Vec<u8> = (0..2_500_000u64).map(|i| (i % 253) as u8).collect();
    fs::write(&src, &data).unwrap();
    let store = Arc::new(Mutex::new(Vec::new()));
    let attempts = Arc::new(Mutex::new(0));
    let fs = FlakyFs {
        data: store.clone(),
        attempts,
    };
    let dest = std::path::PathBuf::from("/remote/resume.bin");
    for _ in 0..3 {
        if crate::app::exec::upload_chunked(&fs, &src, &dest).is_ok() {
            break;
        }
    }
    assert_eq!(store.lock().unwrap().clone(), data, "三次重试后内容完整");
}

#[test]
fn m921_dir_load_discards_stale_generation() {
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let original = state.active_tab().entries.len();
    let stale = crate::state::DirLoadResult {
        generation: state.dir_generation.wrapping_add(1),
        tab_id: 0,
        right: false,
        path: tmp.path().to_path_buf(),
        entries: Ok(Vec::new()),
    };
    state.dir_load_tx.send(stale).unwrap();
    let cfg = state.config.clone();
    state.drain_dir_loads(&cfg);
    assert_eq!(
        state.active_tab().entries.len(),
        original,
        "过期代次结果被丢弃"
    );
    let fresh = crate::state::DirLoadResult {
        generation: state.dir_generation,
        tab_id: 0,
        right: false,
        path: tmp.path().to_path_buf(),
        entries: Ok(Vec::new()),
    };
    state.dir_load_tx.send(fresh).unwrap();
    state.drain_dir_loads(&cfg);
    assert!(state.active_tab().entries.is_empty(), "当前代次结果应用");
}

#[test]
fn m922_fill_visible_attrs_completes_lazy_metadata() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "payload").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let target = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "a.txt")
        .unwrap();
    {
        let item = &mut state.active_tab_mut().entries[target];
        item.size = 0;
        item.mtime = 0;
        item.perm.clear();
    }
    state.fill_visible_attrs(state.active, false, target, 1);
    let item = &state.active_tab().entries[target];
    assert_eq!(item.size, 7, "可见行补齐 size");
    assert!(!item.perm.is_empty(), "可见行补齐 perm");
}

#[test]
fn sort_prefetch_pending_sort_applied_after_background_fill() {
    let tmp = TempDir::new().unwrap();
    // 大小各异：按 size 升序应为 b(1) < a(4) < c(10)。
    fs::write(tmp.path().join("a"), "aaaa").unwrap();
    fs::write(tmp.path().join("b"), "a").unwrap();
    fs::write(tmp.path().join("c"), "aaaaaaaaaa").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.config.ui.lazy_attrs = true;
    // 模拟 lazy 首屏：清空元数据（cfg(test) 下 load_entries 全量 stat）。
    for item in state.active_tab_mut().entries.iter_mut() {
        item.size = 0;
        item.mtime = 0;
        item.perm.clear();
    }
    // SORT-PREFETCH：元数据未补齐时 `:sort size` 挂起 + 提示，不同步阻塞。
    let outcome = crate::app::exec::exec_command_impl(&mut state, "sort size").unwrap();
    match outcome {
        crate::app::ExecOutcome::Done { msg } => {
            assert!(
                msg.as_ref().unwrap().contains("元数据补齐中"),
                "进度提示: {msg:?}"
            );
        }
        _ => panic!("应返回 Done"),
    }
    assert!(
        state.active_tab().pending_sort.is_some(),
        "排序已挂起（等待后台补齐）"
    );
    // 后台补齐完成后自动应用挂起排序。
    let mut applied = false;
    let mut last_progress: Option<String> = None;
    for _ in 0..200 {
        let cfg = state.config.clone();
        if let Some(progress) = state.drain_attrs_prefetch(&cfg) {
            last_progress = Some(progress);
        }
        if state.active_tab().pending_sort.is_none() {
            applied = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(applied, "补齐完成自动应用挂起排序");
    if let Some(p) = last_progress {
        assert!(
            p.contains("补齐元数据") || p.contains("元数据补齐完成"),
            "进度提示: {p}"
        );
    }
    let names: Vec<&str> = state
        .active_tab()
        .entries
        .iter()
        .map(|i| i.name.as_str())
        .collect();
    assert_eq!(names, vec!["b", "a", "c"], "按 size 升序");
    assert!(
        state
            .active_tab()
            .entries
            .iter()
            .all(|i| i.mtime != 0 || !i.perm.is_empty()),
        "补齐后全部条目带元数据"
    );
}

#[test]
fn drain_dir_loads_triggers_attrs_prefetch() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("x"), "12345").unwrap();
    let mut cfg = Config::default();
    cfg.ui.lazy_attrs = true;
    let mut state = AppState::new(Tab::from_physical(tmp.path(), cfg.clone()).unwrap());
    // 模拟后台 lazy 首屏结果：条目在、元数据未 stat。
    let loaded: Vec<crate::tab::FileItem> = state
        .active_tab()
        .entries
        .iter()
        .cloned()
        .map(|mut e| {
            e.size = 0;
            e.mtime = 0;
            e.perm.clear();
            e
        })
        .collect();
    state
        .dir_load_tx
        .send(crate::state::DirLoadResult {
            generation: 0,
            tab_id: 0,
            right: false,
            path: tmp.path().to_path_buf(),
            entries: Ok(loaded),
        })
        .unwrap();
    let cfg = state.config.clone();
    state.drain_dir_loads(&cfg);
    assert!(
        state.attrs_inflight.contains(&(0, false)),
        "目录加载落定后自动触发后台补齐"
    );
    let mut filled = false;
    for _ in 0..200 {
        let cfg = state.config.clone();
        state.drain_attrs_prefetch(&cfg);
        if state
            .active_tab()
            .entries
            .iter()
            .all(|i| i.mtime != 0 || !i.perm.is_empty())
        {
            filled = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(filled, "后台补齐完成（条目带元数据）");
    assert!(
        !state.attrs_inflight.contains(&(0, false)),
        "完成后清除在飞标记"
    );
}

#[test]
fn fix_attrs_progress_1_silent_without_pending_sort() {
    let tmp = TempDir::new().unwrap();
    for name in ["a", "b", "c"] {
        fs::write(tmp.path().join(name), "12345").unwrap();
    }
    let mut cfg = Config::default();
    cfg.ui.lazy_attrs = true;
    let mut state = AppState::new(Tab::from_physical(tmp.path(), cfg.clone()).unwrap());
    let loaded: Vec<crate::tab::FileItem> = state
        .active_tab()
        .entries
        .iter()
        .cloned()
        .map(|mut e| {
            e.size = 0;
            e.mtime = 0;
            e.perm.clear();
            e
        })
        .collect();
    state
        .dir_load_tx
        .send(crate::state::DirLoadResult {
            generation: 0,
            tab_id: 0,
            right: false,
            path: tmp.path().to_path_buf(),
            entries: Ok(loaded),
        })
        .unwrap();
    state.drain_dir_loads(&cfg);
    assert!(state.attrs_inflight.contains(&(0, false)));

    // 无挂起排序：整个补齐周期（含末块 done:false 与 done:true）都不返回进度。
    let mut filled = false;
    for _ in 0..200 {
        let cfg = state.config.clone();
        let progress = state.drain_attrs_prefetch(&cfg);
        assert!(progress.is_none(), "常规预取不应显示补齐进度: {progress:?}");
        if state
            .active_tab()
            .entries
            .iter()
            .all(|i| i.mtime != 0 || !i.perm.is_empty())
        {
            filled = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(filled, "常规预取仍补齐全部元数据");
    assert!(!state.attrs_inflight.contains(&(0, false)));
}

#[test]
fn m923_fs_refresh_debounce_window() {
    let now = std::time::Instant::now();
    assert!(crate::app::fs_refresh_due(None, now));
    assert!(!crate::app::fs_refresh_due(
        Some(now),
        now + std::time::Duration::from_millis(100)
    ));
    assert!(crate::app::fs_refresh_due(
        Some(now),
        now + std::time::Duration::from_millis(200)
    ));
}

#[test]
fn m932_dup_three_stage_finds_identical_files() {
    let tmp = TempDir::new().unwrap();
    let payload = vec![42u8; 300_000];
    fs::write(tmp.path().join("a.bin"), &payload).unwrap();
    fs::write(tmp.path().join("b.bin"), &payload).unwrap();
    fs::write(tmp.path().join("c.bin"), vec![43u8; 300_000]).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let outcome = crate::app::exec::exec_command_impl(&mut state, "dup").unwrap();
    assert!(
        matches!(outcome, crate::app::ExecOutcome::EnterDupView),
        "{outcome:?}"
    );
    let result = state.dup_result.as_ref().unwrap();
    assert_eq!(result.entries.len(), 1, "一组重复: {:?}", result.entries);
    assert_eq!(result.entries[0].1, 2);
}

#[test]
fn m933_checksum_sha256_generate_and_verify() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), b"checksum payload").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().tags.insert("a.txt".to_owned());
    let r = crate::app::exec::exec_command_impl(&mut state, "checksum sha256").unwrap();
    assert!(format!("{r:?}").contains("checksum"), "{r:?}");
    let sidecar = tmp.path().join("checksum.sha256");
    assert!(sidecar.is_file());
    let v = crate::app::exec::exec_command_impl(&mut state, "checksum sha256 verify").unwrap();
    assert!(format!("{v:?}").contains("1 项通过"), "{v:?}");
}

#[test]
fn m934_sync_newer_strategy_copies_only_newer_source() {
    let left = TempDir::new().unwrap();
    let right = TempDir::new().unwrap();
    fs::write(left.path().join("a.txt"), b"new").unwrap();
    fs::write(right.path().join("a.txt"), b"old").unwrap();
    let mut state = AppState::new(Tab::from_physical(left.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(right.path(), Config::default()).unwrap();
    // 让源文件 mtime 明显更新。
    let newer = std::time::SystemTime::now() + std::time::Duration::from_secs(10);
    std::fs::File::options()
        .write(true)
        .open(left.path().join("a.txt"))
        .unwrap()
        .set_times(std::fs::FileTimes::new().set_modified(newer))
        .unwrap();
    let outcome =
        crate::app::exec::exec_command_impl(&mut state, "sync l2r newer --apply").unwrap();
    assert!(
        matches!(outcome, crate::app::ExecOutcome::Done { .. }),
        "{outcome:?}"
    );
    assert_eq!(
        fs::read_to_string(right.path().join("a.txt")).unwrap(),
        "new"
    );
}

#[test]
fn m936_hunk_discard_defaults_off() {
    let cfg = Config::default();
    assert!(!cfg.git.hunk_discard, "实验性 hunk 丢弃默认关闭");
}

#[test]
fn m1032_queue_part_offset_reads_resume_meta() {
    let dest = std::path::PathBuf::from("/tmp/rvifm-m1032-target.bin");
    let part = crate::app::exec::resume_part_path("xfer", &dest);
    let meta = format!(
        "{}\n",
        "offset = 4096\ntotal = 8192\nsrc_mtime = 1700000000\nhead_hash = \"abc\""
    );
    fs::write(format!("{}.meta", part.display()), meta).unwrap();
    assert_eq!(
        crate::app::exec::queue_part_offset("xfer", &dest, true),
        4096
    );
    fs::remove_file(format!("{}.meta", part.display())).ok();
}

#[test]
fn docker_2_command_usage_errors() {
    let (_tmp, mut state) = make_state(1);
    let e = exec_command_impl(&mut state, "docker bogus").unwrap_err();
    assert!(e.contains("未知子命令"), "{e}");
    let e = exec_command_impl(&mut state, "docker attach").unwrap_err();
    assert!(e.contains("用法"), "{e}");
}

/// DOCKER-2：有本地测试容器时 `:docker attach` 进入容器根；否则跳过。
/// 手动准备：`docker run -d --name rvifm-docker-test busybox sleep 300`
#[test]
fn docker_2_attach_enters_container_root_when_test_container_available() {
    let (_tmp, mut state) = make_state(1);
    match docker_attach(&mut state, "rvifm-docker-test") {
        Ok(m) => {
            assert!(m.contains("docker:rvifm-docker-test:/"), "{m}");
            match &state.active_tab().location {
                Location::Remote { remote, path } => {
                    assert_eq!(remote, "docker:rvifm-docker-test");
                    assert_eq!(path, std::path::Path::new("/"));
                }
                other => panic!("应进入 Location::Remote: {other:?}"),
            }
        }
        Err(e) => {
            // 无 daemon / 无测试容器：跳过（不把宿主环境差异判为失败）。
            assert!(
                e.contains("连接失败")
                    || e.contains("不可达")
                    || e.contains("权限")
                    || e.contains("容器不存在"),
                "意外错误: {e}"
            );
        }
    }
}
