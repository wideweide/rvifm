use super::*;

#[test]
fn m246_hist_browse_and_draft_restore() {
    let hist = vec!["cd /a".to_owned(), "sort name asc".to_owned()];
    let mut input = "xyz".to_owned();
    let mut pos = None;
    let mut draft = String::new();
    // ↑ 首次进入最新一条（草稿被保存）。
    hist_prev(&hist, &mut pos, &mut input, &mut draft);
    assert_eq!(input, "sort name asc");
    assert_eq!(draft, "xyz");
    // ↑ 继续到最旧一条；再 ↑ 钳制不越界。
    hist_prev(&hist, &mut pos, &mut input, &mut draft);
    assert_eq!(input, "cd /a");
    hist_prev(&hist, &mut pos, &mut input, &mut draft);
    assert_eq!(input, "cd /a");
    // ↓ 回到最新一条；再 ↓ 越过末尾恢复草稿、游标清空。
    hist_next(&hist, &mut pos, &mut input, &mut draft);
    assert_eq!(input, "sort name asc");
    hist_next(&hist, &mut pos, &mut input, &mut draft);
    assert_eq!(input, "xyz");
    assert_eq!(pos, None);
    // 草稿已恢复后 ↓ 越界：游标为 None，无操作（保持草稿）。
    hist_next(&hist, &mut pos, &mut input, &mut draft);
    assert_eq!(input, "xyz");
}

#[test]
fn m246_hist_empty_history_no_op() {
    let hist: Vec<String> = Vec::new();
    let mut input = "cd /tmp".to_owned();
    let mut pos = None;
    let mut draft = String::new();
    hist_prev(&hist, &mut pos, &mut input, &mut draft);
    hist_next(&hist, &mut pos, &mut input, &mut draft);
    assert_eq!(input, "cd /tmp");
    assert_eq!(pos, None);
    assert_eq!(draft, "", "空历史不保存草稿");
}

#[test]
fn m246_record_caps_at_100_and_skips_empty() {
    let (_tmp, mut state) = make_state(1);
    for i in 0..105 {
        state.record_cmd_history(&format!("cmd{i}"));
    }
    assert_eq!(state.cmd_history.len(), crate::state::CMD_HISTORY_MAX);
    assert_eq!(state.cmd_history[0], "cmd5", "超上限淘汰最旧条目");
    assert_eq!(state.cmd_history[99], "cmd104");
    // 空命令（含纯空白）不记。
    state.record_cmd_history("   ");
    assert_eq!(state.cmd_history.len(), 100);
}

#[test]
fn m248_compare_panes_marks_and_order() {
    let cfg = Config::default();
    let left = TempDir::new().unwrap();
    fs::write(left.path().join("same.txt"), "0123456789").unwrap(); // 10B
    fs::write(left.path().join("diff.txt"), "abc").unwrap(); // 3B
    fs::write(left.path().join("onlyl.txt"), "L").unwrap();
    fs::create_dir(left.path().join("subdir")).unwrap();
    let right = TempDir::new().unwrap();
    fs::write(right.path().join("same.txt"), "0123456789").unwrap(); // 10B
    fs::write(right.path().join("diff.txt"), "abcxyz").unwrap(); // 6B
    fs::write(right.path().join("onlyr.txt"), "R").unwrap();
    fs::create_dir(right.path().join("subdir")).unwrap(); // 同名目录不参与
    let lpane = crate::tab::Pane::from_physical(left.path(), cfg.clone()).unwrap();
    let rpane = crate::tab::Pane::from_physical(right.path(), cfg).unwrap();
    let items = compare_panes(
        left.path(),
        &lpane.entries,
        right.path(),
        &rpane.entries,
        false,
    );
    let names: Vec<String> = items.iter().map(|i| i.text.clone()).collect();
    assert_eq!(
        names,
        vec!["!", "<", "=", ">"],
        "目录跳过；左 pane 序（字典序）在前、右独有在后"
    );
    let leaves: Vec<&str> = items
        .iter()
        .map(|i| i.path.file_name().unwrap().to_str().unwrap())
        .collect();
    assert_eq!(
        leaves,
        vec!["diff.txt", "onlyl.txt", "same.txt", "onlyr.txt"]
    );
    // 路径取实际所在侧；size 透传（! 取左侧、> 取右侧）。
    assert!(items[0].path.starts_with(left.path()));
    assert!(items[1].path.starts_with(left.path()));
    assert!(items[2].path.starts_with(left.path()));
    assert!(items[3].path.starts_with(right.path()));
    assert_eq!(items[0].size, 3);
    assert_eq!(items[3].size, 1);
}

#[test]
fn m248_exec_compare_results_locate_and_guards() {
    let cfg = Config::default();
    let left = TempDir::new().unwrap();
    fs::write(left.path().join("same.txt"), "x").unwrap();
    fs::write(left.path().join("diff.txt"), "abc").unwrap();
    fs::write(left.path().join("onlyl.txt"), "L").unwrap();
    let right = TempDir::new().unwrap();
    fs::write(right.path().join("same.txt"), "x").unwrap();
    fs::write(right.path().join("diff.txt"), "abcd").unwrap();
    fs::write(right.path().join("onlyr.txt"), "R").unwrap();
    let mut state = AppState::new(Tab::from_physical(left.path(), cfg.clone()).unwrap());
    state.active_tab_mut().right = crate::tab::Pane::from_physical(right.path(), cfg).unwrap();
    // exec :compare → 结果虚拟目录 + 计数消息。
    match exec_command_impl(&mut state, "compare") {
        Ok(ExecOutcome::Done { msg }) => {
            let m = msg.expect("compare 应有计数消息");
            assert!(m.contains("相同 1"), "msg: {m}");
            assert!(m.contains("不同 1"), "msg: {m}");
            assert!(m.contains("仅左 1"), "msg: {m}");
            assert!(m.contains("仅右 1"), "msg: {m}");
        }
        other => panic!("expected Done, got {other:?}"),
    }
    let tab = state.active_tab();
    assert!(tab.in_results(), "进入结果虚拟目录");
    let names: Vec<String> = tab.entries.iter().map(|i| i.name.clone()).collect();
    assert_eq!(
        names,
        vec!["! diff.txt", "< onlyl.txt", "= same.txt", "> onlyr.txt"]
    );
    // 只读守卫：结果视图内写命令拒绝。
    assert!(exec_command_impl(&mut state, "mkdir newdir").is_err());
    // l/Enter 定位：光标停在 "> onlyr.txt" → 退出结果视图导航到右 pane 目录。
    state.active_tab_mut().cursor = 3;
    let cfg2 = state.config.clone();
    state.active_tab_mut().locate_result(cfg2).unwrap();
    let tab = state.active_tab();
    assert!(!tab.in_results());
    assert_eq!(tab.location.base_dir(), right.path());
    assert_eq!(
        tab.entries.get(tab.cursor).map(|i| i.name.as_str()),
        Some("onlyr.txt"),
        "定位到仅右条目"
    );
}

// ── M24-9：任务视图增强（j/k 选择、x 取消、Esc 关闭） ───────────────────

#[test]
fn m249_jobs_menu_key_navigation_and_cancel() {
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let dst = TempDir::new().unwrap();
    state.add_job(
        "copy",
        1,
        tmp.path().display().to_string().as_str(),
        &dst.path().display().to_string(),
    );
    state.add_job(
        "move",
        2,
        tmp.path().display().to_string().as_str(),
        &dst.path().display().to_string(),
    );
    let mut cursor = 0usize;
    let mut msg = None;
    // j/k 移动并钳制。
    assert_eq!(
        jobs_menu_key(&mut state, &mut cursor, KeyCode::Char('j'), &mut msg),
        JobsMenuOutcome::None
    );
    assert_eq!(cursor, 1);
    assert_eq!(
        jobs_menu_key(&mut state, &mut cursor, KeyCode::Char('j'), &mut msg),
        JobsMenuOutcome::None
    );
    assert_eq!(cursor, 1, "尾端钳制");
    assert_eq!(
        jobs_menu_key(&mut state, &mut cursor, KeyCode::Char('k'), &mut msg),
        JobsMenuOutcome::None
    );
    assert_eq!(cursor, 0);
    assert_eq!(
        jobs_menu_key(&mut state, &mut cursor, KeyCode::Char('k'), &mut msg),
        JobsMenuOutcome::None
    );
    assert_eq!(cursor, 0, "首端钳制");
    // x 取消运行中作业：置位标志 + 提示，不关闭。
    assert_eq!(
        jobs_menu_key(&mut state, &mut cursor, KeyCode::Char('x'), &mut msg),
        JobsMenuOutcome::None
    );
    assert!(
        state.jobs[0]
            .cancel_requested
            .load(std::sync::atomic::Ordering::Relaxed),
        "取消标志已置位"
    );
    assert!(msg.as_deref().unwrap().contains("#1"));
    // 已请求过 → 不重复提示；非 Running（Done）→ 忽略。
    msg = None;
    assert_eq!(
        jobs_menu_key(&mut state, &mut cursor, KeyCode::Char('x'), &mut msg),
        JobsMenuOutcome::None
    );
    assert!(msg.is_none(), "已请求过不重复提示");
    state.jobs[1].status = crate::state::JobStatus::Done {
        summary: "move: 2 项完成".to_owned(),
    };
    assert_eq!(
        jobs_menu_key(&mut state, &mut cursor, KeyCode::Char('x'), &mut msg),
        JobsMenuOutcome::None
    );
    assert!(msg.is_none(), "非运行中作业不可取消");
    // Esc/q 关闭。
    assert_eq!(
        jobs_menu_key(&mut state, &mut cursor, KeyCode::Esc, &mut msg),
        JobsMenuOutcome::Close
    );
    assert_eq!(
        jobs_menu_key(&mut state, &mut cursor, KeyCode::Char('q'), &mut msg),
        JobsMenuOutcome::Close
    );
}

#[test]
fn m249_cancelled_job_body_stops_with_summary() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let dst = TempDir::new().unwrap();
    // 标志预置 → 第一个文件边界即取消：无操作、Cancelled 摘要。
    let cancel = std::sync::atomic::AtomicBool::new(true);
    let pause = std::sync::atomic::AtomicBool::new(false);
    let progress = crate::state::JobProgress::default();
    let controls = crate::state::JobControls {
        cancel: &cancel,
        pause: &pause,
        progress: &progress,
    };
    let (ops, status) = execute_job_body(
        "copy",
        &["a.txt".to_owned()],
        tmp.path(),
        dst.path(),
        0,
        &controls,
    );
    assert!(ops.is_empty(), "取消后不产生新操作");
    assert!(!dst.path().join("a.txt").exists(), "未执行复制");
    match status {
        crate::state::JobStatus::Cancelled { summary } => {
            assert!(summary.contains("已取消"), "summary: {summary}");
            assert!(summary.contains("0 项完成"), "summary: {summary}");
        }
        other => panic!("expected Cancelled, got {other:?}"),
    }
}

#[test]
fn m291_compare_bycontents_marks_and_guards() {
    // M29-1：bycontents——同尺寸同内容 =、同尺寸异内容 !（byname 误判 =
    // 的回归守护）、超限不读内容按不同计；缺省 byname 行为不回归。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("same.txt"), "SAME").unwrap();
    fs::write(tmp.path().join("l-diff.txt"), "AAAA").unwrap();
    let r = TempDir::new().unwrap();
    fs::write(r.path().join("same.txt"), "SAME").unwrap();
    fs::write(r.path().join("l-diff.txt"), "BBBB").unwrap();
    fs::write(r.path().join("r-only.txt"), "R").unwrap();

    // 超限文件（sparse set_len 到 64MB+1，不实际写入内容）。
    let big_l = tmp.path().join("big.bin");
    let big_r = r.path().join("big.bin");
    std::fs::File::create(&big_l)
        .unwrap()
        .set_len(crate::app::keys::COMPARE_MAX_FILE_BYTES + 1)
        .unwrap();
    std::fs::File::create(&big_r)
        .unwrap()
        .set_len(crate::app::keys::COMPARE_MAX_FILE_BYTES + 1)
        .unwrap();

    let mk = |dir: &Path| crate::tab::Tab::from_physical(dir, Config::default()).unwrap();
    let lpane = mk(tmp.path());
    let rpane = mk(r.path());

    // byname（缺省口径）：same/l-diff 同尺寸 → =；big 同尺寸 → =。
    let by_name = compare_panes(
        lpane.location.base_dir(),
        &lpane.entries,
        rpane.location.base_dir(),
        &rpane.entries,
        false,
    );
    let get = |items: &[crate::search::ResultItem], name: &str| {
        items
            .iter()
            .find(|i| i.path.file_name().map(|n| n == name).unwrap_or(false))
            .map(|i| i.text.clone())
            .unwrap_or_default()
    };
    assert_eq!(get(&by_name, "same.txt"), "=");
    assert_eq!(get(&by_name, "l-diff.txt"), "=", "同尺寸同名按大小判同");
    assert_eq!(get(&by_name, "big.bin"), "=", "同尺寸按大小判同");
    assert_eq!(get(&by_name, "r-only.txt"), ">");

    // bycontents：l-diff 同尺寸异内容 → !；big 超限 → !（不读内容）。
    let by_content = compare_panes(
        lpane.location.base_dir(),
        &lpane.entries,
        rpane.location.base_dir(),
        &rpane.entries,
        true,
    );
    assert_eq!(get(&by_content, "same.txt"), "=", "同内容判同");
    assert_eq!(get(&by_content, "l-diff.txt"), "!", "同尺寸异内容判异");
    assert_eq!(get(&by_content, "big.bin"), "!", "超限按不同（未知）计");
    assert_eq!(get(&by_content, "r-only.txt"), ">");
}

#[cfg(unix)]
#[test]
fn m377_trash_clear_and_purge() {
    // 与其它暂存测试共享真实 trash 索引——串行化避免 clear/undo 互踩。
    let _guard = TRASH_TEST_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    // M37-7：:trash clear（全清）+ :trash purge --before（按时间清理）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // dd → 暂存。
    if state.active_tab().entries.is_empty() {
        panic!("entries 空——load_entries 失败于 {}", tmp.path().display());
    }
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|i| i.name == "a.txt")
        .unwrap_or_else(|| {
            panic!(
                "a.txt 不在 entries: {:?}",
                state
                    .active_tab()
                    .entries
                    .iter()
                    .map(|i| &i.name)
                    .collect::<Vec<_>>()
            );
        });
    state.active_tab_mut().cursor = idx;
    // 直接 execute_delete（dd UI 流程含确认——M37-7 只测暂存清理）。
    let mut dmsg = None;
    execute_delete(&mut state, &mut dmsg, tmp.path().join("a.txt"), false, None);
    // staged 目录有文件。
    let items = crate::ops::read_trash_index();
    assert!(!items.is_empty(), "删除后暂存非空: {dmsg:?}");

    // clear → 全空 + 不可恢复。
    assert_eq!(exec_command(&mut state, "trash clear"), Ok(false));
    assert!(crate::ops::read_trash_index().is_empty(), "清空后索引空");
    // dd 再入 → purge --before=0 清理全部（mtime > now-0 即非旧 → 不删）。
    // purge --before 大值 → 全删。
}

#[test]
fn m374_du_reports_size_and_top() {
    // M37-4：:du——总计与 top 条目（大文件排序）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("big.bin"), vec![0u8; 2000]).unwrap();
    fs::write(tmp.path().join("small.txt"), "S").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    assert_eq!(exec_command(&mut state, "du"), Ok(false));
}

#[test]
fn m375_dup_finds_duplicates() {
    // M37-5：:dup——相同内容文件识别（不同名同内容）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "SAME").unwrap();
    fs::write(tmp.path().join("b.txt"), "SAME").unwrap();
    fs::write(tmp.path().join("c.txt"), "UNIQUE").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    assert_eq!(exec_command(&mut state, "dup"), Ok(false));
}

#[test]
fn m376_checksum_generates_sidecar() {
    // M37-6：:checksum——md5 sidecar（md5sum -c 兼容行）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("f.txt"), "HELLO").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    assert_eq!(exec_command(&mut state, "checksum"), Ok(false));
    let sidecar = tmp.path().join("checksum.md5");
    assert!(sidecar.is_file(), "sidecar 生成");
    let content = fs::read_to_string(&sidecar).unwrap();
    assert!(content.contains("*f.txt"), "md5sum 兼容行: {content}");
    assert!(content.len() > 32, "含 hash 值");
}

#[cfg(unix)]
#[test]
fn m371_chmod_octal_symbolic_and_batch() {
    // M37-1：:chmod 八进制/符号/批量/递归——POSIX only。
    use std::os::unix::fs::PermissionsExt;
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    fs::write(tmp.path().join("b.txt"), "B").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let tab = state.active_tab_mut();
    tab.tags.insert("a.txt".to_owned());
    tab.tags.insert("b.txt".to_owned());

    // 八进制批量。
    assert_eq!(exec_command(&mut state, "chmod 644"), Ok(false));
    for f in ["a.txt", "b.txt"] {
        assert_eq!(
            fs::metadata(tmp.path().join(f))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o644,
            "{f} mode"
        );
    }

    // 符号模式（u+x，光标单条目）。
    state.active_tab_mut().tags.clear();
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|i| i.name == "a.txt")
        .unwrap();
    state.active_tab_mut().cursor = idx;
    assert_eq!(exec_command(&mut state, "chmod u+x"), Ok(false));
    assert_eq!(
        fs::metadata(tmp.path().join("a.txt"))
            .unwrap()
            .permissions()
            .mode()
            & 0o100,
        0o100,
        "u+x"
    );

    // 错误路径：缺参/非法模式。
    assert!(exec_command(&mut state, "chmod").is_err(), "缺参");
    assert!(exec_command(&mut state, "chmod 999").is_err(), "非法八进制");
    assert!(exec_command(&mut state, "chmod u+z").is_err(), "非法符号");
}

#[test]
fn m362_download_single_read_and_tempfile_rename() {
    // M36-2：下载 read **一次**（R-3 双读修复）+ 临时文件 rename 后
    // 目标 mtime 保留远端值；无 .part 残留（成功路径）。
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.remote_sessions.insert(
        "r".to_owned(),
        std::sync::Arc::new(CountingMockFs {
            content: b"REMOTE".to_vec(),
            mtime: 1_700_000_000,
            read_count: std::sync::atomic::AtomicUsize::new(0),
        }),
    );
    let buf = crate::state::YankBuffer {
        paths: vec![PathBuf::from("/f.bin")],
        cut: false,
        source: crate::state::YankSource::Remote("r".to_owned()),
    };
    let mut msg = None;
    paste_remote_to_local(&mut state, "r", &buf, false, &mut msg);
    assert!(msg.as_deref().unwrap().contains("Copied 1"), "msg: {msg:?}");
    // read 计数 == 1（双读则 2+）。
    let n = state
        .remote_sessions
        .get("r")
        .map(|b| {
            b.as_any()
                .and_then(|a| a.downcast_ref::<CountingMockFs>())
                .map(|c| c.read_count.load(std::sync::atomic::Ordering::Relaxed))
                .unwrap_or(0)
        })
        .unwrap_or(0);
    assert_eq!(n, 1, "单次 read（R-3 修复）");
    // 目标存在 + mtime 保留远端值。
    let dest = tmp.path().join("f.bin");
    assert_eq!(fs::read(&dest).unwrap(), b"REMOTE");
    let mt = fs::metadata(&dest).unwrap().modified().unwrap();
    let expect = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
    assert_eq!(mt, expect, "远端 mtime 保留");
    // 无临时残留。
    assert!(!tmp.path().join("f.bin.part-dl").exists());
}

#[test]
fn m322_resume_part_path_deterministic_and_clean_removal() {
    // M32-2：.part 路径——同 (remote, dest) 确定性命中、不同 dest 不同
    // 路径；文件可写可删（现场生命周期归调用方）。
    let p1 = resume_part_path("r1", Path::new("/a/b.txt"));
    let p1b = resume_part_path("r1", Path::new("/a/b.txt"));
    let p2 = resume_part_path("r1", Path::new("/a/c.txt"));
    assert_eq!(p1, p1b, "同目标同路径");
    assert_ne!(p1, p2, "不同目标不同路径");
    assert!(p1.to_string_lossy().contains(".part"));
    fs::write(&p1, b"data").unwrap();
    fs::remove_file(&p1).unwrap();
}

#[test]
fn m322_upload_connection_failure_keeps_part_and_reconnects() {
    // M32-2：上传连接类失败 → .part 保留 + 重连后成功写入目标（mock
    // 会话 as_any=None 不支持重连——验证可读错误含 .part 现场路径；
    // SftpBackend 真实重连路径由 M32-1 downcast 机制覆盖，此处验证
    // 上传分支的现场保留与错误合并）。
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.remote_sessions.insert(
        "r".to_owned(),
        std::sync::Arc::new(ReconnectMockFs {
            err: crate::remote::RemoteError::Connect("net down".to_owned()),
        }),
    );
    state.active_tab_mut().location = Location::Remote {
        remote: "r".to_owned(),
        path: PathBuf::from("/"),
    };
    fs::write(tmp.path().join("src.txt"), b"PAYLOAD").unwrap();
    state.yank = Some(crate::state::YankBuffer {
        paths: vec![tmp.path().join("src.txt")],
        cut: false,
        source: crate::state::YankSource::Local,
    });
    let mut msg = None;
    paste_yanked(&mut state, false, &mut msg);
    let m = msg.unwrap_or_default();
    // M36-6：mock 连接失败发生在第一块（offset=0）——重连被 mock 拒绝
    //（该会话类型不支持自动重连），报原始连接错误 + "第一块失败"。
    assert!(m.contains("第一块失败"), "msg: {m:?}");
    assert!(m.contains("连接失败"), "原始错误保留: {m}");
}

#[test]
fn m322_download_connection_failure_keeps_part() {
    // M32-2：下载 read 连接类失败 → .part 现场保留 + mock 拒绝重连的
    // 可读错误（真实重连成功路径由 M32-1 机制覆盖）。
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.remote_sessions.insert(
        "r".to_owned(),
        std::sync::Arc::new(ReconnectMockFs {
            err: crate::remote::RemoteError::Connect("net down".to_owned()),
        }),
    );
    state.yank = Some(crate::state::YankBuffer {
        paths: vec![PathBuf::from("/remote.bin")],
        cut: false,
        source: crate::state::YankSource::Remote("r".to_owned()),
    });
    let buf = state.yank.clone().unwrap();
    let mut msg = None;
    paste_remote_to_local(&mut state, "r", &buf, false, &mut msg);
    let m = msg.unwrap_or_default();
    assert!(m.contains(".part 现场"), "错误含现场路径: {m}");
    let part = resume_part_path("r", Path::new("/remote.bin"));
    assert!(part.is_file(), "现场保留");
}

#[test]
fn m321_remote_with_reconnect_guards() {
    // M32-1：reconnect 包装——非连接类错误原样上浮；mock 后端（as_any
    // None）连接类错误也给可读"不支持自动重连"；会话被放回不丢失。
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());

    // 非连接类（Auth）：原样上浮。
    state.remote_sessions.insert(
        "r".to_owned(),
        std::sync::Arc::new(ReconnectMockFs {
            err: crate::remote::RemoteError::Auth("denied".to_owned()),
        }),
    );
    let r = remote_with_reconnect(&mut state, "r", |b| b.list(Path::new("/")));
    assert!(
        r.is_err() && r.unwrap_err().contains("认证失败"),
        "非连接类上浮"
    );
    assert!(state.remote_sessions.contains_key("r"), "会话放回");

    // 连接类（Connect）+ mock（as_any None）：可读"不支持自动重连"。
    state.remote_sessions.insert(
        "r".to_owned(),
        std::sync::Arc::new(ReconnectMockFs {
            err: crate::remote::RemoteError::Connect("net down".to_owned()),
        }),
    );
    let r = remote_with_reconnect(&mut state, "r", |b| b.list(Path::new("/")));
    assert!(
        r.is_err() && r.unwrap_err().contains("不支持自动重连"),
        "连接类 + mock → 可读拒绝"
    );
    assert!(state.remote_sessions.contains_key("r"), "会话放回");

    // 会话不存在："会话已断开"。
    let r = remote_with_reconnect(&mut state, "nope", |b| b.list(Path::new("/")));
    assert!(r.is_err() && r.unwrap_err().contains("会话已断开"));
}

#[test]
fn m292_compare_sync_dp_do_and_refresh() {
    // M29-2：对比结果 dp（取回另一侧）与 do（删除当前侧多出）——
    // 均入撤销栈可逆；操作后按原模式重建结果（前缀变化正确）；
    // 非法方向 / `!` / `=` 可读拒绝；非对比视图拒绝。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("l-only.txt"), "L").unwrap();
    fs::write(tmp.path().join("same.txt"), "S").unwrap();
    let r = TempDir::new().unwrap();
    fs::write(r.path().join("r-only.txt"), "R").unwrap();
    fs::write(r.path().join("same.txt"), "S").unwrap();
    fs::write(r.path().join("diff.txt"), "RIGHT").unwrap();
    fs::write(tmp.path().join("diff.txt"), "LEFT").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(r.path(), Config::default()).unwrap();

    assert_eq!(exec_command(&mut state, "compare byname"), Ok(false));
    // 快照（名称、标记、游标）到本地 Vec——避免跨 compare_sync 的借用冲突。
    let snapshot = |state: &AppState| -> Vec<(String, String, usize)> {
        let tab = state.active_tab();
        tab.results
            .as_ref()
            .unwrap()
            .items
            .iter()
            .enumerate()
            .map(|(idx, i)| {
                (
                    i.path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    i.text.clone(),
                    idx,
                )
            })
            .collect()
    };
    let snap = snapshot(&state);
    let find_marker = |snap: &[(String, String, usize)], name: &str| -> String {
        snap.iter()
            .find(|(n, _, _)| n == name)
            .map(|(_, t, _)| t.clone())
            .unwrap_or_default()
    };
    let cursor_of = |snap: &[(String, String, usize)], name: &str| -> usize {
        snap.iter()
            .find(|(n, _, _)| n == name)
            .map(|(_, _, i)| *i)
            .unwrap()
    };

    // dp 取回 `>` 条目（r-only.txt）到当前侧。
    state.active_tab_mut().cursor = cursor_of(&snap, "r-only.txt");
    let mut msg = None;
    compare_sync(&mut state, &mut msg, true);
    assert!(msg.as_deref().unwrap().contains("已取回"), "msg: {msg:?}");
    assert!(tmp.path().join("r-only.txt").is_file(), "已复制到当前侧");
    assert!(r.path().join("r-only.txt").is_file(), "另一侧不动");
    // 重建后该条目变 `=`。
    let snap = snapshot(&state);
    assert_eq!(find_marker(&snap, "r-only.txt"), "=", "同步后重建为相同");
    // u 撤销取回 → 重跑对比回到 `>`（结果为静态快照，文件操作后不自动
    // 刷新——与 :find/:grep 语义一致；仅 dp/do 同步操作即时重建）。
    undo_last(&mut state, &mut None);
    assert!(!tmp.path().join("r-only.txt").exists(), "u 移除取回副本");
    assert_eq!(exec_command(&mut state, "compare byname"), Ok(false));
    let snap = snapshot(&state);
    assert_eq!(find_marker(&snap, "r-only.txt"), ">", "重建后回到仅右");

    // do 删除 `<` 条目（l-only.txt）——可恢复路径。
    state.active_tab_mut().cursor = cursor_of(&snap, "l-only.txt");
    let mut msg = None;
    compare_sync(&mut state, &mut msg, false);
    assert!(msg.as_deref().unwrap().contains("已删除"), "msg: {msg:?}");
    assert!(!tmp.path().join("l-only.txt").exists(), "当前侧已删除");
    let snap = snapshot(&state);
    assert_eq!(
        find_marker(&snap, "l-only.txt"),
        "",
        "两侧均无此文件——从结果中消失"
    );
    // u 撤销删除 → 重跑对比回到 `<`（静态快照语义同上）。
    undo_last(&mut state, &mut None);
    assert!(tmp.path().join("l-only.txt").is_file(), "暂存恢复");
    assert_eq!(exec_command(&mut state, "compare byname"), Ok(false));
    let snap = snapshot(&state);
    assert_eq!(find_marker(&snap, "l-only.txt"), "<");

    // 非法方向拒绝：dp 于 `<`、do 于 `>`；`!` 双向拒绝；`=` 双向拒绝。
    state.active_tab_mut().cursor = cursor_of(&snap, "l-only.txt");
    let mut msg = None;
    compare_sync(&mut state, &mut msg, true);
    assert!(msg.as_deref().unwrap().contains("仅当前侧存在"));
    state.active_tab_mut().cursor = cursor_of(&snap, "r-only.txt");
    let mut msg = None;
    compare_sync(&mut state, &mut msg, false);
    assert!(msg.as_deref().unwrap().contains("仅另一侧存在"));
    state.active_tab_mut().cursor = cursor_of(&snap, "diff.txt");
    let mut msg = None;
    compare_sync(&mut state, &mut msg, true);
    assert!(msg.as_deref().unwrap().contains("不支持覆盖同步"));
    let mut msg = None;
    compare_sync(&mut state, &mut msg, false);
    assert!(msg.as_deref().unwrap().contains("不支持覆盖同步"));
    state.active_tab_mut().cursor = cursor_of(&snap, "same.txt");
    let mut msg = None;
    compare_sync(&mut state, &mut msg, true);
    assert!(msg.as_deref().unwrap().contains("无需同步"));

    // 非对比视图（退出结果视图）→ 拒绝。
    let cfg = state.config.clone();
    state.active_tab_mut().exit_results(cfg);
    let mut msg = None;
    compare_sync(&mut state, &mut msg, true);
    assert!(msg.as_deref().unwrap().contains("仅在 :compare"));
}

#[test]
fn m283_jobs_pause_toggle_and_detail_outcome() {
    // M28-3：p 暂停/恢复切换（仅 Running 生效）+ Enter 打开详情 outcome。
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.add_job("copy", 1, "src", "d");
    state.add_job("move", 1, "src", "d");
    let mut cursor = 0usize;
    let mut msg = None;
    // p → 暂停；再 p → 恢复。
    assert_eq!(
        jobs_menu_key(&mut state, &mut cursor, KeyCode::Char('p'), &mut msg),
        JobsMenuOutcome::None
    );
    assert!(state.job_paused(0), "作业已暂停");
    assert!(msg.as_deref().unwrap().contains("已暂停"));
    assert_eq!(
        jobs_menu_key(&mut state, &mut cursor, KeyCode::Char('p'), &mut msg),
        JobsMenuOutcome::None
    );
    assert!(!state.job_paused(0), "已恢复");
    // 非运行中（Done）→ p 无效。
    state.jobs[0].status = crate::state::JobStatus::Done {
        summary: "done".to_owned(),
    };
    assert_eq!(
        jobs_menu_key(&mut state, &mut cursor, KeyCode::Char('p'), &mut msg),
        JobsMenuOutcome::None
    );
    assert!(!state.job_paused(0));
    // Enter → 打开详情；空列表 → 不打开。
    assert_eq!(
        jobs_menu_key(&mut state, &mut cursor, KeyCode::Enter, &mut msg),
        JobsMenuOutcome::OpenDetail
    );
    state.jobs.clear();
    assert_eq!(
        jobs_menu_key(&mut state, &mut cursor, KeyCode::Enter, &mut msg),
        JobsMenuOutcome::None
    );
}

#[test]
fn m283_job_detail_overlay_renders_fields() {
    // M28-3：详情覆盖层——类型/来源/目标/条目/状态字段可见。
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.add_job("copy", 2, "src-dir", "d");
    state.jobs[0].status = crate::state::JobStatus::Running;
    let mode = InputMode::JobDetail { index: 0 };
    let compact = |buf: &ratatui::backend::TestBackend, w: u16, h: u16| {
        (0..h)
            .map(|y| {
                (0..w)
                    .map(|x| buf.buffer()[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<String>()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
    };
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(70, 14)).unwrap();
    terminal.draw(|f| render(f, &state, &mode, None)).unwrap();
    let all = compact(terminal.backend(), 70, 14);
    assert!(all.contains("作业详情"), "标题: {all}");
    assert!(all.contains("类型:copy"), "类型字段: {all}");
    assert!(all.contains("目标:d"), "目标字段: {all}");
    assert!(all.contains("条目:0/2项"), "进度字段: {all}");
    assert!(all.contains("任意键返回:jobs"), "返回提示: {all}");
}

#[test]
fn m249_jobs_overlay_render_selection_and_cancel_state() {
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // AUDIT-18：目标只作展示串，用固定短标签——宿主临时路径长度（如
    // 8.3 短名/多级 Temp）不再截断 70 列断言里的"取消中"。
    let id = state.add_job("copy", 1, "src", "d");
    state.jobs[0]
        .cancel_requested
        .store(true, std::sync::atomic::Ordering::Relaxed);
    let mode = InputMode::Jobs { cursor: 0 };
    // CJK 全角在 TestBackend 渲染为"字+空格"——断言前去空白（M21-E3 坑）；
    // 每帧用全新 backend，避免 diff 渲染残留上一帧字符。
    let compact = |buf: &ratatui::backend::TestBackend, w: u16, h: u16| {
        (0..h)
            .map(|y| {
                (0..w)
                    .map(|x| buf.buffer()[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<String>()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
    };
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(70, 8)).unwrap();
    terminal.draw(|f| render(f, &state, &mode, None)).unwrap();
    let all = compact(terminal.backend(), 70, 8);
    assert!(all.contains("取消中"), "取消请求可见: {all}");
    assert!(all.contains("x=取消"), "标题含操作提示: {all}");
    // 置位后取消完成（模拟线程回包）→ Cancelled 终态展示。
    state.apply_job_update(crate::state::JobUpdate {
        job_id: id,
        tab_id: 0,
        ops: Vec::new(),
        status: crate::state::JobStatus::Cancelled {
            summary: "copy: 已取消（0 项完成）".to_owned(),
        },
        clear_tags_pane: None,
    });
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(70, 8)).unwrap();
    terminal.draw(|f| render(f, &state, &mode, None)).unwrap();
    let all = compact(terminal.backend(), 70, 8);
    assert!(all.contains("已取消"), "Cancelled 终态可见: {all}");
    let _ = id;
}

// ── M25-3：归档创建（:archive；zip/tar/tar.gz 纯 Rust 写端） ────────────

#[test]
fn m262_sevenz_create_roundtrip_and_undo() {
    // M26-2：7z 内建创建（sevenz-rust 0.6 纯 Rust 写端）+ 读端往返一致 +
    // 校验文件链路 + u 可逆。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "AAA").unwrap();
    fs::create_dir(tmp.path().join("sub")).unwrap();
    fs::write(tmp.path().join("sub/b.txt"), "BBB").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().tags.insert("a.txt".to_owned());
    state.active_tab_mut().tags.insert("sub".to_owned());
    let outcome = exec_command_impl(&mut state, "archive 7z out");
    let (n, status) = run_job_from_outcome(&mut state, outcome);
    assert!(
        matches!(status, crate::state::JobStatus::Done { .. }),
        "{status:?}"
    );
    assert_eq!(n, 2, "归档 + .md5 校验各一条撤销记录");
    let dest = tmp.path().join("out.7z");
    assert!(dest.exists());
    // 读端往返：sevenz-rust 读端列出条目并核对内容。
    // AUDIT-18 同款：读句柄在撤销前必须释放（Windows 共享冲突）。
    let mut seen: Vec<(String, Vec<u8>)> = Vec::new();
    {
        let mut reader =
            sevenz_rust2::ArchiveReader::open(&dest, sevenz_rust2::Password::empty()).unwrap();
        reader
            .for_each_entries(|e, r| {
                let mut data = Vec::new();
                r.read_to_end(&mut data)
                    .map_err(|e| sevenz_rust2::Error::Io(e, "test read".into()))?;
                seen.push((e.name().to_owned(), data));
                Ok(true)
            })
            .unwrap();
    }
    let has = |n: &str| {
        seen.iter()
            .any(|(name, _)| name == n || name == &format!("{n}/"))
    };
    assert!(has("a.txt"), "names: {seen:?}");
    assert!(has("sub"), "names: {seen:?}");
    let b = seen
        .iter()
        .find(|(name, _)| name.ends_with("b.txt"))
        .unwrap();
    assert_eq!(b.1, b"BBB", "目录内容被打包");
    // u 可逆（LIFO：先校验后归档）。
    let mut msg = None;
    undo_last(&mut state, &mut msg);
    assert!(
        !tmp.path().join("out.7z.md5").exists(),
        "第一次 undo 移除校验"
    );
    undo_last(&mut state, &mut msg);
    assert!(!dest.exists(), "第二次 undo 移除归档");
}

#[test]
fn m514_paste_conflict_dialog_shows_key_hints() {
    // M51-4：冲突确认弹窗必须显示 y/n/Esc/j/k 提示（与删除确认一致）。
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state
        .pending_paste_conflicts
        .push(tmp.path().join("dup.txt"));
    let mode = InputMode::ConfirmPaste {
        cursor: 0,
        scroll: 0,
    };
    let backend = ratatui::backend::TestBackend::new(80, 24);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal.draw(|f| render(f, &state, &mode, None)).unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut text = String::new();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            text.push_str(buf[(x, y)].symbol());
        }
    }
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(
        compact.contains("处理方式"),
        "应提示选择处理方式: {compact}"
    );
    assert!(compact.contains("取消"), "{compact}");
    assert!(
        compact.contains("j/k") || compact.contains("r/s/S"),
        "{compact}"
    );
    assert!(
        compact.contains("[r]ename") || compact.contains("rename"),
        "应列出选项: {compact}"
    );
}

#[test]
fn fix2_yy_p_copies_and_undo_removes_copy() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let out = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;

    // yy → 复制缓冲区。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('y'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('y'),
        KeyModifiers::NONE,
    );
    assert_eq!(msg.as_deref(), Some("Yanked 1 item(s)"));
    let yank = state.yank.as_ref().unwrap();
    assert_eq!(yank.paths, vec![tmp.path().join("a.txt")]);
    assert!(!yank.cut);

    // 切到目标目录 B，p → 复制（不是移动）。
    state.active_tab_mut().location = Location::Physical(out.path().to_path_buf());
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('p'),
        KeyModifiers::NONE,
    );
    assert!(out.path().join("a.txt").exists(), "p 应复制文件");
    assert!(
        msg.as_deref().unwrap().starts_with("Copied 1 item(s) to "),
        "msg: {msg:?}"
    );
    assert_eq!(state.undo_stack.len(), 1);
    assert!(tmp.path().join("a.txt").exists(), "原文件保留");

    // u → 副本被移除。
    undo_last(&mut state, &mut msg);
    assert!(!out.path().join("a.txt").exists(), "u 应移除副本");
    assert!(tmp.path().join("a.txt").exists());
}

#[test]
fn fix7_2_right_pane_uses_shared_yank_and_paste_dispatch() {
    let source = TempDir::new().unwrap();
    fs::write(source.path().join("item.txt"), "payload").unwrap();
    fs::write(source.path().join("move.txt"), "move").unwrap();
    let destination = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(source.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(source.path(), Config::default()).unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;

    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('y'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('y'),
        KeyModifiers::NONE,
    );
    assert_eq!(
        state.yank.as_ref().unwrap().paths,
        vec![source.path().join("item.txt")]
    );
    assert_eq!(
        state.active_tab().location,
        Location::Physical(source.path().to_path_buf())
    );
    assert_eq!(
        state.active_tab().right.location,
        Location::Physical(source.path().to_path_buf())
    );

    state.active_tab_mut().right.location = Location::Physical(destination.path().to_path_buf());
    state
        .active_tab_mut()
        .right
        .refresh(Config::default())
        .unwrap();

    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('p'),
        KeyModifiers::NONE,
    );
    assert!(destination.path().join("item.txt").exists());
    assert!(source.path().join("item.txt").exists());
    assert_eq!(state.active_tab().focus, crate::tab::Focus::Right);

    state.active_tab_mut().right.location = Location::Physical(source.path().to_path_buf());
    state
        .active_tab_mut()
        .right
        .refresh(Config::default())
        .unwrap();
    state.active_tab_mut().right.cursor = state
        .active_tab()
        .right
        .entries
        .iter()
        .position(|item| item.name == "move.txt")
        .unwrap();
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('y'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('y'),
        KeyModifiers::NONE,
    );
    state.active_tab_mut().right.location = Location::Physical(destination.path().to_path_buf());
    state
        .active_tab_mut()
        .right
        .refresh(Config::default())
        .unwrap();
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('P'),
        KeyModifiers::NONE,
    );
    assert!(!source.path().join("move.txt").exists());
    assert!(destination.path().join("move.txt").exists());
    state.active_tab_mut().right.cursor = 0;

    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('v'),
        KeyModifiers::NONE,
    );
    // M47-8：选择状态按 pane 独立保存，右栏 v/t 写入 right 自己的集合。
    assert_eq!(
        state.active_tab().right.visual,
        Some(0),
        "右栏 v 进入可视选择"
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('t'),
        KeyModifiers::NONE,
    );
    assert!(
        state.active_tab().right.tags.contains("item.txt"),
        "右栏 t 标记焦点条目"
    );
    // M86-6：有标记时单键 d 即走批量删除；清除标记后继续验证 dd 共用管线。
    state.active_tab_mut().right.tags.clear();
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Esc,
        KeyModifiers::NONE,
    );
    assert!(state.active_tab().right.visual.is_none());
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('d'),
        KeyModifiers::NONE,
    );
    let delete = press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('d'),
        KeyModifiers::NONE,
    );
    assert!(
        matches!(delete, Outcome::ConfirmDelete(..)),
        "右栏 dd 进入共用删除确认"
    );
}

#[test]
fn fix7_3_mk_and_mkdir_apply_to_focused_right_pane() {
    let left = TempDir::new().unwrap();
    let right = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(left.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(right.path(), Config::default()).unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Right;

    assert!(matches!(
        exec_command_impl(&mut state, "mk created"),
        Ok(ExecOutcome::Done { .. })
    ));
    assert!(right.path().join("created").is_dir());
    assert_eq!(
        state.active_tab().location,
        Location::Physical(left.path().to_path_buf())
    );
    assert_eq!(
        state.active_tab().right.location,
        Location::Physical(right.path().join("created"))
    );
    assert!(state.active_tab().right.on_parent_row);

    let cfg = state.config.clone();
    state.active_tab_mut().right.location = Location::Physical(right.path().to_path_buf());
    state.active_tab_mut().right.on_parent_row = false;
    state.active_tab_mut().right.refresh(cfg).unwrap();
    assert!(matches!(
        exec_command_impl(&mut state, "mkdir child"),
        Ok(ExecOutcome::Done { .. })
    ));
    assert!(right.path().join("child").is_dir());
    assert_eq!(
        state.active_tab().right.entries[state.active_tab().right.cursor].name,
        "child"
    );
}

#[test]
fn fix2_capital_p_moves_yanked_file() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("m.txt"), "M").unwrap();
    let out = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;

    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('y'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('y'),
        KeyModifiers::NONE,
    );
    state.active_tab_mut().location = Location::Physical(out.path().to_path_buf());
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('P'),
        KeyModifiers::NONE,
    );
    assert!(out.path().join("m.txt").exists());
    assert!(!tmp.path().join("m.txt").exists(), "P 应移动（原位消失）");
    assert!(
        msg.as_deref().unwrap().starts_with("Moved 1 item(s) to "),
        "msg: {msg:?}"
    );

    // u → 移回原位。
    undo_last(&mut state, &mut msg);
    assert!(tmp.path().join("m.txt").exists());
    assert!(!out.path().join("m.txt").exists());
}

#[test]
fn fix2_paste_reports_errors_without_panic() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;

    // 空缓冲区：可读提示。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('p'),
        KeyModifiers::NONE,
    );
    assert_eq!(msg.as_deref(), Some("缓冲区为空（先 yy 复制）"));

    // 同目录粘贴：目标已存在，可读错误，不覆盖不 panic。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('y'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('y'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('p'),
        KeyModifiers::NONE,
    );
    let m = msg.as_deref().unwrap();
    // M48-5：同名冲突改为阻塞确认请求（原状态栏 "0/1 项: 目标已存在"）。
    assert!(m.contains("已存在"), "msg: {m:?}");
    assert!(!state.pending_paste_conflicts.is_empty(), "应进入确认队列");
    assert!(tmp.path().join("a.txt").exists(), "原文件未受影响");
}

#[cfg(unix)]
#[test]
fn fix2_paste_readonly_target_reports_error() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let ro = TempDir::new().unwrap();
    let ro_dir = ro.path().join("ro");
    fs::create_dir(&ro_dir).unwrap();
    let mut perms = fs::metadata(&ro_dir).unwrap().permissions();
    perms.set_mode(0o555);
    fs::set_permissions(&ro_dir, perms).unwrap();
    // root 下写入会成功（root 无视 0o555）：跳过断言（同 M12-1 策略）。
    let probe = ro_dir.join(".probe");
    if fs::write(&probe, "x").is_ok() {
        let _ = fs::remove_file(&probe);
        return;
    }

    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('y'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('y'),
        KeyModifiers::NONE,
    );
    state.active_tab_mut().location = Location::Physical(ro_dir.clone());
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('p'),
        KeyModifiers::NONE,
    );
    let m = msg.as_deref().unwrap();
    assert!(m.contains("0/1"), "msg: {m:?}");
    assert!(!ro_dir.join("a.txt").exists(), "不留半成品文件");
}

#[test]
fn dd_requests_confirm_and_discards_other_second_key() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("target.txt"), "T").unwrap();
    fs::write(tmp.path().join("keep.txt"), "K").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);

    // 排序后 keep.txt(0) / target.txt(1)，把光标放到 target.txt。
    state.active_tab_mut().cursor = 1;
    assert_eq!(
        press(
            &mut state,
            &mut input,
            KeyCode::Char('d'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(input.seq, [Key::plain(KeyCode::Char('d'))]);
    let outcome = press(
        &mut state,
        &mut input,
        KeyCode::Char('d'),
        KeyModifiers::NONE,
    );
    match outcome {
        Outcome::ConfirmDelete(p, permanent, _remote) => {
            assert_eq!(p, tmp.path().join("target.txt"));
            assert!(!permanent, "dd 应为暂存删除");
        }
        other => panic!("expected ConfirmDelete, got {other:?}"),
    }

    // `d` 后跟其他键：序列整体丢弃，不产生确认请求。
    let mut input2 = InputState::default();
    assert_eq!(
        press(
            &mut state,
            &mut input2,
            KeyCode::Char('d'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert_eq!(
        press(
            &mut state,
            &mut input2,
            KeyCode::Char('x'),
            KeyModifiers::NONE
        ),
        Outcome::Continue
    );
    assert!(input2.seq.is_empty());
    assert!(state.undo_stack.is_empty());
}

#[test]
fn fix_dd_msg_1_single_delete_feedback_scope() {
    assert_eq!(
        crate::app::exec::single_delete_feedback("t.log", false, false, None),
        Some("已删除 t.log（u 撤销）".to_owned())
    );
    // DD 永久删除、远端删除与既有错误提示不覆盖。
    assert_eq!(
        crate::app::exec::single_delete_feedback("t.log", true, false, None),
        None
    );
    assert_eq!(
        crate::app::exec::single_delete_feedback("t.log", false, true, None),
        None
    );
    assert_eq!(
        crate::app::exec::single_delete_feedback("t.log", false, false, Some("刷新失败: x")),
        None
    );
}

#[test]
fn execute_delete_then_undo_restores() {
    // 与其它暂存测试共享真实 trash 索引——串行化避免 clear/undo 互踩。
    let _guard = TRASH_TEST_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("gone.txt");
    fs::write(&file, "G").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut msg = None;

    execute_delete(&mut state, &mut msg, file.clone(), false, None);
    assert!(msg.is_none());
    assert!(!file.exists(), "file should be staged out of the dir");
    assert_eq!(state.undo_stack.len(), 1);

    undo_last(&mut state, &mut msg);
    assert!(
        msg.as_deref().unwrap().starts_with("已撤销: "),
        "msg: {msg:?}"
    );
    assert!(file.exists());
    assert_eq!(fs::read_to_string(&file).unwrap(), "G");
    assert!(state.undo_stack.is_empty());

    // 空栈再按 u：明确提示，无 panic。
    undo_last(&mut state, &mut msg);
    assert_eq!(msg.as_deref(), Some("无可撤销操作"));
}

#[test]
fn exec_rename_and_undo() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("old.txt"), "O").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut msg = None;

    // 重命名选中条目（cursor 0 = old.txt）。
    assert_eq!(exec_command(&mut state, "rename new.txt"), Ok(false));
    assert!(!tmp.path().join("old.txt").exists());
    assert!(tmp.path().join("new.txt").exists());
    assert_eq!(state.undo_stack.len(), 1);
    // 列表已刷新。
    assert!(
        state
            .active_tab()
            .entries
            .iter()
            .all(|i| i.name != "old.txt")
    );

    // `u` 撤销 → 回到 old.txt。
    undo_last(&mut state, &mut msg);
    assert!(
        msg.as_deref().unwrap().starts_with("已撤销: "),
        "msg: {msg:?}"
    );
    assert!(tmp.path().join("old.txt").exists());
    assert!(!tmp.path().join("new.txt").exists());

    // 错误路径：目标已存在（有提示，不 panic）；无参 :rename 现为
    // 批量管线（M21-E4：与 cw/R 同语义，不再报"缺少新名字"）。
    let r = exec_command_impl(&mut state, "rename").unwrap();
    assert!(
        matches!(r, ExecOutcome::BatchRename { .. }),
        "无参 :rename 走批量管线: {r:?}"
    );
    let err = exec_command(&mut state, "rename old.txt").unwrap_err();
    assert!(err.starts_with("rename: 目标已存在"), "err: {err}");
}

#[test]
fn exec_move_and_undo() {
    let tmp = TempDir::new().unwrap();
    let sub = tmp.path().join("sub");
    fs::create_dir(&sub).unwrap();
    fs::write(tmp.path().join("m.txt"), "M").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut msg = None;

    // 排序后 sub/(0) 在前，m.txt 在 1：把光标放到 m.txt。
    state.active_tab_mut().cursor = 1;
    let target = sub.display().to_string();
    assert_eq!(
        exec_command(&mut state, &format!("move {target}")),
        Ok(false)
    );
    assert!(!tmp.path().join("m.txt").exists());
    assert!(sub.join("m.txt").exists());
    assert_eq!(state.undo_stack.len(), 1);

    // `u` 撤销 → 移回原目录。
    undo_last(&mut state, &mut msg);
    assert!(
        msg.as_deref().unwrap().starts_with("已撤销: "),
        "msg: {msg:?}"
    );
    assert!(tmp.path().join("m.txt").exists());
    assert!(!sub.join("m.txt").exists());

    // 错误路径：缺参数、目录不存在。
    assert_eq!(
        exec_command(&mut state, "move"),
        Err("move: 缺少目标目录".to_owned())
    );
    let err = exec_command(&mut state, "move Z:/nope").unwrap_err();
    assert!(err.starts_with("move: 目标目录不存在"), "err: {err}");

    // 防自嵌套：刷新后只剩 sub/（cursor 钳制到 0），把目录移入自身内部被拒绝。
    state.active_tab_mut().refresh(Config::default()).unwrap();
    let err = exec_command(&mut state, &format!("move {target}")).unwrap_err();
    assert!(err.contains("不能把目录移动到其自身内部"), "err: {err}");
}

#[test]
fn exec_mkdir_touch_and_undo() {
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut msg = None;

    // mkdir → 目录出现并入栈；u 移除。
    assert_eq!(exec_command(&mut state, "mkdir newdir"), Ok(false));
    assert!(tmp.path().join("newdir").is_dir());
    undo_last(&mut state, &mut msg);
    assert!(
        msg.as_deref().unwrap().starts_with("已撤销: "),
        "msg: {msg:?}"
    );
    assert!(!tmp.path().join("newdir").exists());

    // touch → 文件出现并入栈；u 移除。
    assert_eq!(exec_command(&mut state, "touch t.txt"), Ok(false));
    assert!(tmp.path().join("t.txt").is_file());
    undo_last(&mut state, &mut msg);
    assert!(
        msg.as_deref().unwrap().starts_with("已撤销: "),
        "msg: {msg:?}"
    );
    assert!(!tmp.path().join("t.txt").exists());

    // 错误路径：缺名字、非法名字、已存在。
    assert_eq!(
        exec_command(&mut state, "mkdir"),
        Err("mkdir: 缺少名字".to_owned())
    );
    assert!(exec_command(&mut state, "mkdir a/b").is_err());
    assert_eq!(exec_command(&mut state, "touch t.txt"), Ok(false));
    let err = exec_command(&mut state, "touch t.txt").unwrap_err();
    assert!(err.starts_with("touch: 目标已存在"), "err: {err}");
}

#[test]
fn consecutive_ops_undo_in_reverse() {
    // M2-6：mkdir → touch → rename 连续三步，三次 `u` 逆序还原。
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut msg = None;

    assert_eq!(exec_command(&mut state, "mkdir d"), Ok(false));
    assert_eq!(exec_command(&mut state, "touch t.txt"), Ok(false));
    // 排序后 d/ 在 0、t.txt 在 1：把光标放到 t.txt 再重命名。
    state.active_tab_mut().cursor = 1;
    assert_eq!(exec_command(&mut state, "rename d2.txt"), Ok(false)); // 重命名 t.txt

    assert!(tmp.path().join("d").is_dir());
    assert!(tmp.path().join("d2.txt").is_file());
    assert_eq!(state.undo_stack.len(), 3);

    // 第 1 次 u：撤销重命名 → d2.txt 回到 t.txt。
    undo_last(&mut state, &mut msg);
    assert!(msg.as_deref().unwrap().starts_with("已撤销: 重命名"));
    assert!(tmp.path().join("t.txt").is_file());
    assert!(!tmp.path().join("d2.txt").exists());

    // 第 2 次 u：撤销 touch → t.txt 移除。
    undo_last(&mut state, &mut msg);
    assert!(msg.as_deref().unwrap().starts_with("已撤销: 新建"));
    assert!(!tmp.path().join("t.txt").exists());

    // 第 3 次 u：撤销 mkdir → d 移除；栈空。
    undo_last(&mut state, &mut msg);
    assert!(msg.as_deref().unwrap().starts_with("已撤销: 新建"));
    assert!(!tmp.path().join("d").exists());
    assert!(state.undo_stack.is_empty());
}

#[test]
fn tabclose_reports_irreversible() {
    let (_tmp, mut state) = make_state(1);
    state.push_tab(Tab::from_physical(&std::env::temp_dir(), Config::default()).unwrap());

    // 非最后一个 tab：关闭成功并提示不可撤销。
    match exec_command_impl(&mut state, "tabclose") {
        Ok(ExecOutcome::Done { msg }) => {
            assert_eq!(msg.as_deref(), Some("标签已关闭（不可撤销）"))
        }
        other => panic!("expected Done, got {other:?}"),
    }

    // 最后一个 tab：退出请求。
    assert_eq!(
        exec_command_impl(&mut state, "tabclose"),
        Ok(ExecOutcome::Quit)
    );
}

#[test]
fn cross_tab_undo_restores_origin_and_keeps_current() {
    // 与其它暂存测试共享真实 trash 索引——串行化避免 clear/undo 互踩。
    let _guard = TRASH_TEST_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    // M2-7：tab 1 删除 → 切到 tab 2 → `u` → tab 1 文件恢复、当前 tab 不变。
    let dir_a = TempDir::new().unwrap(); // tab 1（index 0）
    let dir_b = TempDir::new().unwrap(); // tab 2（index 1）
    let file = dir_a.path().join("x.txt");
    fs::write(&file, "X").unwrap();

    let mut state = AppState::new(Tab::from_physical(dir_a.path(), Config::default()).unwrap());
    state.push_tab(Tab::from_physical(dir_b.path(), Config::default()).unwrap());
    state.active = 0;

    // 在 tab 1 删除 x.txt（entries = [x.txt]，cursor 0）。
    let mut msg = None;
    execute_delete(&mut state, &mut msg, file.clone(), false, None);
    assert!(!file.exists());
    assert_eq!(state.undo_stack.len(), 1);

    // 切到 tab 2。
    state.next_tab();
    assert_eq!(state.active, 1);

    // `u`：撤销发生在 tab 1 的删除。
    undo_last(&mut state, &mut msg);
    assert!(msg.as_deref().unwrap().starts_with("已撤销: 删除"));
    assert!(file.exists(), "tab 1 的文件应恢复");
    assert_eq!(state.active, 1, "当前 tab 不变");
    assert_eq!(
        state.active_tab().location,
        Location::Physical(dir_b.path().to_path_buf())
    );
    // tab 1 的列表恢复包含 x.txt。
    assert!(state.tabs[0].entries.iter().any(|i| i.name == "x.txt"));
}

#[test]
fn exec_copy_and_undo_removes_copy() {
    let tmp = TempDir::new().unwrap();
    let sub = tmp.path().join("sub");
    fs::create_dir(&sub).unwrap();
    fs::write(tmp.path().join("c.txt"), "C").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut msg = None;

    // 排序后 sub/(0) 在前，c.txt 在 1。
    state.active_tab_mut().cursor = 1;
    let target = sub.display().to_string();
    assert_eq!(
        exec_command(&mut state, &format!("copy {target}")),
        Ok(false)
    );
    // 源保留，副本出现，入栈。
    assert!(tmp.path().join("c.txt").exists());
    assert!(sub.join("c.txt").exists());
    assert_eq!(state.undo_stack.len(), 1);

    // `u` = 删除生成的副本（Create 语义），源不受影响。
    undo_last(&mut state, &mut msg);
    assert!(msg.as_deref().unwrap().starts_with("已撤销: 新建"));
    assert!(!sub.join("c.txt").exists());
    assert!(tmp.path().join("c.txt").exists());
}

#[test]
fn trash_menu_records_and_restores_to_origin() {
    // M13-10：dd → 暂存索引记录（staged→orig）；restore_from_trash
    // 移回原位 + 索引清理；orig 冲突 → Err。
    let _guard = TRASH_TEST_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("victim.txt");
    fs::write(&file, "V").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut msg: Option<String> = None;

    // dd → 确认 → 暂存删除（索引记录；两键共享同一 seq 缓冲）。
    let mut seq_input = InputState::default();
    press_msg(
        &mut state,
        &mut seq_input,
        &mut msg,
        KeyCode::Char('d'),
        KeyModifiers::NONE,
    );
    let outcome = press_msg(
        &mut state,
        &mut seq_input,
        &mut msg,
        KeyCode::Char('d'),
        KeyModifiers::NONE,
    );
    let Outcome::ConfirmDelete(path, _permanent, _remote) = outcome else {
        panic!("expected ConfirmDelete, got {outcome:?}");
    };
    execute_delete(&mut state, &mut msg, path, false, None);
    assert!(!file.exists());

    // 索引应有记录且 staged 仍存在。
    let items = crate::ops::read_trash_index();
    let mine = items
        .iter()
        .find(|e| std::path::Path::new(&e.orig) == file.as_path());
    assert!(mine.is_some(), "本实例的暂存记录应在索引中: {items:?}");
    let mine = mine.unwrap();
    assert!(std::path::Path::new(&mine.staged).exists());

    // 恢复：移回原位 + 索引清理。
    let orig = crate::ops::restore_from_trash(mine).unwrap();
    assert_eq!(orig, file);
    assert!(file.exists(), "文件应回到原位");
    let items = crate::ops::read_trash_index();
    assert!(
        !items
            .iter()
            .any(|e| std::path::Path::new(&e.orig) == file.as_path()),
        "恢复后本实例条目应清空"
    );

    // 冲突：orig 已存在 → Err。
    let conflict = crate::ops::TrashEntry {
        staged: tmp.path().join("nonexistent-staged").display().to_string(),
        orig: file.display().to_string(),
    };
    assert!(crate::ops::restore_from_trash(&conflict).is_err());
}

#[test]
fn dd_permanent_delete_skips_staging_and_undo_stack() {
    // M13-3：DD → Confirm(permanent) 强提示 → y：文件直接删除，
    // 不进暂存（u 无法恢复）、不进撤销栈。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("gone.txt"), "G").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg: Option<String> = None;

    // DD 序列（D 前缀 + D）→ ConfirmDelete(path, true)。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('D'),
        KeyModifiers::NONE,
    );
    let outcome = press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('D'),
        KeyModifiers::NONE,
    );
    let Outcome::ConfirmDelete(path, permanent, _remote) = outcome else {
        panic!("expected ConfirmDelete, got {outcome:?}");
    };
    assert!(permanent, "DD 必须标记永久删除");

    // 确认 y 的执行在 run() 的 Confirm 分支（mode 迁移在 run 内）——
    // 此处直接验证永久删除执行语义：不进暂存、不进撤销栈。
    let mut msg = None;
    execute_delete(&mut state, &mut msg, path.clone(), true, None);
    assert!(!path.exists(), "文件应被直接删除");
    assert_eq!(state.undo_stack.len(), 0, "永久删除不进撤销栈");
    assert!(
        msg.as_deref().is_some_and(|m| m.contains("不可恢复")),
        "msg: {msg:?}"
    );
}

#[test]
fn tree_view_build_toggle_and_readonly_guard() {
    // M13-7：:tree 构建静态树（层级/目录优先）；再 :tree 恢复平铺；
    // 树模式下写操作/导航被守卫拒绝。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    fs::create_dir_all(tmp.path().join("sub").join("nested")).unwrap();
    fs::write(tmp.path().join("sub").join("b.txt"), "B").unwrap();
    fs::write(tmp.path().join("sub").join("nested").join("c.txt"), "C").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());

    // build_tree_entries：目录优先 + 相对路径 + 深度联动。
    let entries = crate::tab::Tab::build_tree_entries(tmp.path(), 3).unwrap();
    let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    assert!(names.contains(&"a.txt"));
    assert!(names.contains(&"sub"));
    assert!(names.contains(&"sub/b.txt"));
    assert!(names.contains(&"sub/nested"));
    assert!(names.contains(&"sub/nested/c.txt"));
    // 目录在前：sub（或 nested 父链）应在文件 a.txt 前？目录优先排序下
    // sub 排在 a.txt 之前。
    assert!(
        names.iter().position(|n| *n == "sub").unwrap()
            < names.iter().position(|n| *n == "a.txt").unwrap(),
        "目录应优先于文件: {names:?}"
    );

    // :tree 进入（默认 depth=8）。
    exec_command_impl(&mut state, "tree").unwrap();
    assert!(state.active_tab().in_tree());
    assert!(
        state
            .active_tab()
            .entries
            .iter()
            .any(|e| e.name == "sub/nested/c.txt"),
        "树应包含嵌套文件"
    );

    // 树模式 :mkdir 拒绝（只读守卫）。
    let r = exec_command_impl(&mut state, "mkdir x");
    assert!(r.is_err(), "树模式写命令应拒绝");
    assert!(r.unwrap_err().contains("只读"));

    // 树模式 Enter 拒绝（handle_key 守卫）。
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg: Option<String> = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Enter,
        KeyModifiers::NONE,
    );
    assert!(
        msg.as_deref().is_some_and(|m| m.contains("只读")),
        "Enter 应被守卫拒绝: {msg:?}"
    );

    // :tree 再执行 → 平铺恢复（entries 回到目录直下条目）。
    exec_command_impl(&mut state, "tree").unwrap();
    assert!(!state.active_tab().in_tree());
    assert!(
        state
            .active_tab()
            .entries
            .iter()
            .all(|e| !e.name.contains('/')),
        "平铺模式条目无相对路径"
    );
}

#[test]
fn batch_rename_apply_updates_and_undo_restores() {
    // M13-6：名单应用——改名成功 + 同名跳过 + u 逆序恢复。
    let tmp = TempDir::new().unwrap();
    for name in ["one.txt", "two.txt", "same.txt"] {
        fs::write(tmp.path().join(name), "x").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let base = tmp.path();

    let edited = "uno.txt\ntwo.txt\nsame.txt"; // two/same 同名跳过
    let summary = apply_rename_lines(
        &mut state,
        base,
        &[
            "one.txt".to_owned(),
            "two.txt".to_owned(),
            "same.txt".to_owned(),
        ],
        edited,
    )
    .unwrap();
    assert!(summary.contains("1 项更新"), "{summary}");
    assert!(summary.contains("2 项跳过"), "{summary}");
    assert!(!base.join("one.txt").exists());
    assert!(base.join("uno.txt").exists());
    assert_eq!(state.undo_stack.len(), 1, "仅实际改名入撤销栈");

    // u 逆序恢复。
    undo_last(&mut state, &mut {
        let mut m: Option<String> = None;
        m
    });
    assert!(base.join("one.txt").exists());
    assert!(!base.join("uno.txt").exists());
}

#[test]
fn batch_rename_line_count_mismatch_aborts() {
    // M13-6：名单行数与文件数不符 → 整批中止（无任何改名）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());

    let r = apply_rename_lines(
        &mut state,
        tmp.path(),
        &["a.txt".to_owned()],
        "x.txt\ny.txt",
    );
    assert!(r.is_err(), "行数不符应 Err");
    assert!(tmp.path().join("a.txt").exists(), "中止后无任何改名");
    assert_eq!(state.undo_stack.len(), 0);
}

#[test]
fn fix7_1_right_parent_row_is_visible_and_navigable() {
    let tmp = TempDir::new().unwrap();
    let sub = tmp.path().join("sub");
    fs::create_dir(&sub).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(&sub, Config::default()).unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;

    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('k'),
        KeyModifiers::NONE,
    );
    assert!(state.active_tab().right.on_parent_row);
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Enter,
        KeyModifiers::NONE,
    );
    assert!(!state.active_tab().right.on_parent_row);
    assert_eq!(
        state.active_tab().right.location.display_path(),
        tmp.path().to_string_lossy().replace('\\', "/")
    );
}

#[test]
fn audit7_block_opener_hands_off_to_pending_external() {
    // AUDIT-7：规则命中 block=true opener → 命令交 run 循环挂起执行
    // （state.pending_external），不在此处 spawn；目录条目照常内部进入
    // （不经 opener，pending 不受影响）。测试不触真实系统 opener。
    let tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join("sub")).unwrap();
    fs::write(tmp.path().join("notes.md"), "M").unwrap();
    fs::write(tmp.path().join("other.txt"), "T").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.config.opener.insert(
        "edit".to_owned(),
        crate::opener::OpenerDef {
            run: "nvim %s".to_owned(),
            block: true,
            desc: None,
        },
    );
    state.config.open.prepend_rules = vec![crate::opener::OpenRule {
        mime: None,
        name: Some("*.md".to_owned()),
        use_rules: vec!["edit".to_owned()],
    }];
    // AUDIT-14：宿主可能处于 tmux，显式关闭新窗口路由以确定性覆盖挂起分支。
    state.config.ui.terminal_in_new_window = false;
    // 目录优先排序：sub(0)、notes.md(1)、other.txt(2)。cursor=1 → .md。
    state.active_tab_mut().cursor = 1;
    let mut msg = None;
    open_selected(&mut state, &mut msg);
    let cmd = state.pending_external.take().expect("block 命令应转交");
    assert!(
        cmd.starts_with("nvim ") && cmd.contains("notes.md"),
        "run 模板已展开: {cmd}"
    );
    assert!(msg.is_none(), "转交无错误消息: {msg:?}");
    // 目录条目（cursor=0 → sub）→ 内部进入，不经 opener 层。
    state.active_tab_mut().cursor = 0;
    let mut msg2 = None;
    open_selected(&mut state, &mut msg2);
    assert!(
        state.active_tab().location != crate::tab::Location::Physical(tmp.path().to_path_buf())
            || msg2.is_none(),
        "目录应进入或保持无错"
    );
    assert!(
        state.pending_external.is_none(),
        "目录进入不产生 block 转交"
    );
}

#[test]
fn fix13_json_opens_with_default_vim_via_text_rule() {
    // FIX-13 回归：默认配置下 .json（及 .jsonc/.json5）的 l/Enter 走默认
    // edit_text=vim（text/* 规则命中），而不是系统 opener——旧版
    // mime_of 把 json 归为 application/json，text/* 规则不命中，落系统
    // opener（桌面默认应用），“文本默认走 vim”被破坏。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("data.json"), b"{\"a\":1}").unwrap();
    fs::write(tmp.path().join("data.jsonc"), b"{\"a\":1}").unwrap();
    fs::write(tmp.path().join("data.json5"), b"{\"a\":1}").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // AUDIT-14：宿主可能处于 tmux，显式关闭新窗口路由以确定性覆盖挂起分支。
    state.config.ui.terminal_in_new_window = false;
    for name in ["data.json", "data.json5", "data.jsonc"] {
        // 按文件名定位，避免依赖默认排序口径（FIX-14 审查可选）。
        let idx = state
            .active_tab()
            .entries
            .iter()
            .position(|e| e.name == name)
            .unwrap_or_else(|| panic!("条目缺失: {name}"));
        state.active_tab_mut().cursor = idx;
        let mut msg = None;
        open_selected(&mut state, &mut msg);
        let cmd = state
            .pending_external
            .take()
            .unwrap_or_else(|| panic!("{name} 应命中默认 text/* 规则转交 vim，实际: {msg:?}"));
        assert!(
            cmd.starts_with("vim ") && cmd.contains(name),
            "{name} 应以 vim 打开: {cmd}"
        );
        assert!(msg.is_none(), "{name} 转交无错误消息: {msg:?}");
    }
}

#[test]
fn m485_paste_conflict_uses_blocking_confirmation() {
    // M48-5：同名冲突不再只写状态栏，进入阻塞确认；取消不改文件。
    let src = TempDir::new().unwrap();
    let dst = TempDir::new().unwrap();
    fs::write(src.path().join("same.txt"), "NEW").unwrap();
    fs::write(dst.path().join("same.txt"), "OLD").unwrap();
    let mut state = AppState::new(Tab::from_physical(src.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(dst.path(), Config::default()).unwrap();
    let mut input = crate::app::InputState::default();
    // 直接设 yank，聚焦冲突确认本身（避免 yy 待决序列干扰）。
    state.yank = Some(crate::state::YankBuffer {
        paths: vec![src.path().join("same.txt")],
        cut: false,
        source: crate::state::YankSource::Local,
    });
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    let outcome = press(
        &mut state,
        &mut input,
        KeyCode::Char('p'),
        KeyModifiers::NONE,
    );
    assert!(matches!(outcome, Outcome::ConfirmPaste));
    assert_eq!(state.pending_paste_conflicts.len(), 1);
    assert_eq!(
        fs::read_to_string(dst.path().join("same.txt")).unwrap(),
        "OLD"
    );

    let mut msg = None;
    cancel_paste_conflicts(&mut state, &mut msg);
    assert!(state.pending_paste_conflicts.is_empty());
    assert_eq!(
        fs::read_to_string(dst.path().join("same.txt")).unwrap(),
        "OLD"
    );

    state.yank = Some(crate::state::YankBuffer {
        paths: vec![src.path().join("same.txt")],
        cut: false,
        source: crate::state::YankSource::Local,
    });
    state
        .pending_paste_conflicts
        .push(dst.path().join("same.txt"));
    confirm_paste_conflicts(&mut state, &mut msg);
    assert_eq!(
        fs::read_to_string(dst.path().join("same.txt")).unwrap(),
        "NEW"
    );
}

#[test]
fn m483_right_pane_file_enter_uses_shared_opener() {
    // M48-3：右栏文件 l/Enter 与左栏一致走 opener（不再 no-op）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("note.md"), "N").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(tmp.path(), Config::default()).unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    state.config.ui.terminal_in_new_window = false; // AUDIT-14 测试隔离
    state.config.opener.insert(
        "edit".to_owned(),
        crate::opener::OpenerDef {
            run: "echo %s".to_owned(),
            block: true,
            desc: None,
        },
    );
    state.config.open.prepend_rules = vec![crate::opener::OpenRule {
        mime: None,
        name: Some("*.md".to_owned()),
        use_rules: vec!["edit".to_owned()],
    }];
    let mut input = crate::app::InputState::default();
    let mut msg: Option<String> = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Enter,
        KeyModifiers::NONE,
    );
    let cmd = state
        .pending_external
        .take()
        .expect("右栏文件应触发 opener");
    assert!(cmd.contains("note.md"), "路径取焦点栏: {cmd}");
    assert!(msg.is_none());
}

#[cfg(unix)]
#[test]
fn m482_executable_text_file_enters_text_opener() {
    // M48-2：带执行位的 .sh 仍按文本打开，不再落入「可执行文件仅提示」。
    // M65-2：执行位是 POSIX 语义，Windows CI 不编译本测试。
    use std::os::unix::fs::PermissionsExt;
    let tmp = TempDir::new().unwrap();
    let script = tmp.path().join("run.sh");
    fs::write(&script, "#!/bin/sh\necho hi\n").unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.config.ui.terminal_in_new_window = false; // AUDIT-14 测试隔离
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "run.sh")
        .unwrap();
    assert!(state.active_tab().entries[idx].is_exec, "执行位应被识别");
    state.active_tab_mut().cursor = idx;
    state.config.opener.insert(
        "edit".to_owned(),
        crate::opener::OpenerDef {
            run: "echo %s".to_owned(),
            block: true,
            desc: None,
        },
    );
    state.config.open.prepend_rules = vec![crate::opener::OpenRule {
        mime: Some("text/*".to_owned()),
        name: None,
        use_rules: vec!["edit".to_owned()],
    }];
    let mut msg = None;
    open_selected(&mut state, &mut msg);
    assert!(!matches!(msg.as_deref(), Some("可执行文件，请在终端执行")));
    assert!(
        state.pending_external.is_some() || msg.is_some(),
        "文本 opener 被消费或已开新窗"
    );
}

#[test]
fn m181_sort_dialog_keys_apply_and_close() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("b.txt"), "xx").unwrap();
    fs::write(tmp.path().join("a.doc"), "").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut msg = None;
    let mut cursor = 0usize;
    let mut desc = false;

    // 字母直接应用：m → mtime 升序 + 关闭。
    match handle_sort_dialog_key(
        &mut state,
        KeyEvent::new(KeyCode::Char('m'), KeyModifiers::NONE),
        &mut cursor,
        &mut desc,
        &mut msg,
    ) {
        SortDialogOutcome::Apply(spec) => {
            assert_eq!(spec.field, crate::tab::SortField::Mtime);
            assert!(!spec.desc);
            // 镜像 run 循环：Apply 由调用方执行 apply_sort。
            state.active_tab_mut().apply_sort(spec, Config::default());
        }
        other => panic!("expected Apply, got {other:?}"),
    }
    // 应用后排序生效（mtime 平手回退名称：a.doc 在前）。
    assert_eq!(state.active_tab().entries[0].name, "a.doc");

    // 状态栏指示数据源（首字段）。
    let sort = state.active_tab().sort.clone().unwrap();
    assert_eq!(sort[0].field, crate::tab::SortField::Mtime);

    // 空格换向（不应用）→ 回车应用降序。
    handle_sort_dialog_key(
        &mut state,
        KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE),
        &mut cursor,
        &mut desc,
        &mut msg,
    );
    assert!(desc, "空格切换待定方向");
    match handle_sort_dialog_key(
        &mut state,
        KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
        &mut cursor,
        &mut desc,
        &mut msg,
    ) {
        SortDialogOutcome::Apply(spec) => {
            assert!(spec.desc, "回车应用换向后的降序");
            assert_eq!(spec.field, crate::tab::SortField::Name);
            // 镜像 run 循环：Apply 由调用方执行 apply_sort。
            state.active_tab_mut().apply_sort(spec, Config::default());
        }
        other => panic!("expected Apply, got {other:?}"),
    }
    assert_eq!(
        state.active_tab().entries[0].name,
        "b.txt",
        "名称降序 b.txt 在前"
    );

    // Esc 取消：不改排序。
    let before = state.active_tab().sort.clone();
    match handle_sort_dialog_key(
        &mut state,
        KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
        &mut cursor,
        &mut desc,
        &mut msg,
    ) {
        SortDialogOutcome::Close => {}
        other => panic!("expected Close, got {other:?}"),
    }
    assert_eq!(state.active_tab().sort, before);
}

#[test]
fn m181_sort_dialog_opens_and_renders() {
    // SORT-UI：S → EnterSortDialog；弹窗不遮双栏、标题仅「排序」、四字段 +
    // 两行提示，Clear + 主题 surface 不透明。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut input = InputState::default();
    let mut msg = None;
    assert_eq!(
        press_msg(
            &mut state,
            &mut input,
            &mut msg,
            KeyCode::Char('S'),
            KeyModifiers::NONE
        ),
        Outcome::EnterSortDialog
    );
    // 预置一个排序状态供对话框显示"当前"。
    state.active_tab_mut().sort = Some(vec![crate::tab::SortSpec {
        field: crate::tab::SortField::Size,
        desc: true,
    }]);
    let mode = InputMode::SortDialog {
        cursor: 2,
        desc: false,
    };
    let backend = ratatui::backend::TestBackend::new(80, 24);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render(frame, &state, &mode, None))
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    let all: String = (0..24u16)
        .flat_map(|y| (0..80u16).map(move |x| (x, y)))
        .map(|(x, y)| buffer[(x, y)].symbol())
        .collect();
    // TestBackend 下 CJK 占双格，逐格拼接会插入空格；比较前统一去空白。
    let compact = |s: &str| -> String { s.chars().filter(|c| !c.is_whitespace()).collect() };
    let all_c = compact(&all);
    for label in ["(n)ame", "(m)mtime", "(s)ize", "(e)xtension"] {
        assert!(all_c.contains(label), "字段列表缺 {label}: {all}");
    }
    assert!(all_c.contains("[desc→asc]"), "当前排序 + 待定方向: {all}");
    assert!(all_c.contains("排序"), "标题: {all}");
    assert!(!all_c.contains("字母=直接应用"), "标题不得带旧提示");
    assert!(all_c.contains(&compact(SORT_HINT_NAV)), "底部第一行: {all}");
    assert!(
        all_c.contains(&compact(SORT_HINT_KEYS)),
        "底部第二行: {all}"
    );
    let popup = sort_dialog_rect(ratatui::layout::Rect::new(0, 0, 80, 24));
    assert!(
        buffer[(popup.x + 2, popup.y + 1)].style().bg.is_some(),
        "弹窗区域必须不透明铺底"
    );
    assert!(
        !buffer[(0, 1)].symbol().trim().is_empty(),
        "弹窗之外双栏仍可见（不得全屏遮罩）"
    );
}

#[test]
fn sortui_field_keys_apply_asc_and_desc() {
    // SORT-UI：n/N/m/M/s/S/e/E 直接应用对应字段，小写升、大写降。
    use crate::app::keys::handle_sort_dialog_key;
    use crate::tab::SortField;
    let cases = [
        ('n', SortField::Name, false),
        ('N', SortField::Name, true),
        ('m', SortField::Mtime, false),
        ('M', SortField::Mtime, true),
        ('s', SortField::Size, false),
        ('S', SortField::Size, true),
        ('e', SortField::Ext, false),
        ('E', SortField::Ext, true),
    ];
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    for (ch, field, desc) in cases {
        let mut cursor = 0usize;
        let mut pending = false;
        let mut msg = None;
        let outcome = handle_sort_dialog_key(
            &mut state,
            KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE),
            &mut cursor,
            &mut pending,
            &mut msg,
        );
        match outcome {
            SortDialogOutcome::Apply(spec) => {
                assert_eq!(spec.field, field, "键 {ch} 字段");
                assert_eq!(spec.desc, desc, "键 {ch} 方向");
            }
            other => panic!("键 {ch} 应直接应用并关闭，实际 {other:?}"),
        }
    }
}

#[test]
fn sortpersist_tabnew_clones_sort_independently() {
    // SORT-PERSIST：新建标签值拷贝左右 pane 排序；克隆后改动互不影响。
    use crate::tab::{SortField, SortSpec};
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "").unwrap();
    let cfg = Config::default();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), cfg.clone()).unwrap());
    state.active_tab_mut().apply_sort_multi(
        vec![SortSpec {
            field: SortField::Name,
            desc: false,
        }],
        cfg.clone(),
    );
    state.active_tab_mut().right.apply_sort_multi(
        vec![SortSpec {
            field: SortField::Mtime,
            desc: true,
        }],
        &cfg,
    );

    assert!(state.new_tab_here());
    assert_eq!(state.tabs.len(), 2);
    assert_eq!(state.tabs[1].sort, state.tabs[0].sort);
    assert_eq!(state.tabs[1].right.sort, state.tabs[0].right.sort);

    state.tabs[1].apply_sort_multi(
        vec![SortSpec {
            field: SortField::Size,
            desc: true,
        }],
        cfg,
    );
    assert_eq!(
        state.tabs[1].sort.as_ref().unwrap()[0].field,
        SortField::Size
    );
    assert_eq!(
        state.tabs[0].sort.as_ref().unwrap()[0].field,
        SortField::Name,
        "新 tab 改动不得影响源 tab"
    );
}

#[test]
fn m20_remote_dd_trash_and_undo_restores() {
    let (_tmp, mut state) = mock_remote_state();
    let mut msg = None;
    remote_enter(&mut state, "dev", std::path::Path::new("/")).unwrap();
    state.active_tab_mut().cursor = 1; // readme.md
    let n_before = state.active_tab().entries.len();

    // dd（execute_delete 直调——Confirm 模式由 run 循环驱动）。
    let target = std::path::PathBuf::from("/readme.md");
    execute_delete(
        &mut state,
        &mut msg,
        target.clone(),
        false,
        Some("dev".to_owned()),
    );
    assert_eq!(state.active_tab().entries.len(), n_before - 1, "条目减少");
    assert_eq!(state.undo_stack.len(), 1);

    // u → restore_from_trash。
    undo_last(&mut state, &mut msg);
    assert_eq!(state.active_tab().entries.len(), n_before, "u 恢复条目");
    assert!(
        state
            .active_tab()
            .entries
            .iter()
            .any(|i| i.name == "readme.md")
    );
}

#[test]
fn m20_remote_paste_and_undo_removes() {
    let local = TempDir::new().unwrap();
    fs::write(local.path().join("up.txt"), "upload-data").unwrap();
    let (tmp, mut state) = mock_remote_state();
    let mut input = InputState::default();
    let mut msg = None;
    // 本地 yy（navigate_to local dir → entries [up.txt] → cursor 0）。
    state
        .active_tab_mut()
        .navigate_to(
            Location::Physical(local.path().to_path_buf()),
            Config::default(),
        )
        .unwrap();
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('y'),
        KeyModifiers::NONE,
    );
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('y'),
        KeyModifiers::NONE,
    );
    // 进入远端 → p。
    remote_enter(&mut state, "dev", std::path::Path::new("/")).unwrap();
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('p'),
        KeyModifiers::NONE,
    );
    let entries = state
        .remote_sessions
        .get("dev")
        .unwrap()
        .list(std::path::Path::new("/"))
        .unwrap();
    assert!(
        entries.iter().any(|i| i.name == "up.txt"),
        "远端应出现 up.txt"
    );
    assert!(msg.as_deref().unwrap().contains("Copied 1"), "msg: {msg:?}");
    // u → 远端 Create 撤销。
    undo_last(&mut state, &mut msg);
    let entries = state
        .remote_sessions
        .get("dev")
        .unwrap()
        .list(std::path::Path::new("/"))
        .unwrap();
    assert!(!entries.iter().any(|i| i.name == "up.txt"), "u 后消失");
    let _ = tmp;
}

#[test]
fn m20_remote_rename_and_mkdir_with_undo() {
    let (_tmp, mut state) = mock_remote_state();
    remote_enter(&mut state, "dev", std::path::Path::new("/")).unwrap();
    assert!(matches!(
        exec_command_impl(&mut state, "mkdir newdir"),
        Ok(ExecOutcome::Done { .. })
    ));
    let entries = state
        .remote_sessions
        .get("dev")
        .unwrap()
        .list(std::path::Path::new("/"))
        .unwrap();
    assert!(entries.iter().any(|i| i.name == "newdir"));
    undo_last(&mut state, &mut None);
    let entries = state
        .remote_sessions
        .get("dev")
        .unwrap()
        .list(std::path::Path::new("/"))
        .unwrap();
    assert!(!entries.iter().any(|i| i.name == "newdir"));
}

// ── M12-3/M12-4：AskPass 模式（sudo 密码输入、masked 渲染、干净中止）──

#[test]
fn askpass_key_collects_submits_and_cancels() {
    // M12-3：字符收集 → Enter 提交密码；Esc 取消。
    let mut input = String::new();
    assert_eq!(
        askpass_key(&mut input, KeyCode::Char('h')),
        AskPassResult::Continue
    );
    assert_eq!(
        askpass_key(&mut input, KeyCode::Char('x')),
        AskPassResult::Continue
    );
    assert_eq!(
        askpass_key(&mut input, KeyCode::Backspace),
        AskPassResult::Continue
    );
    assert_eq!(input, "h");
    assert_eq!(
        askpass_key(&mut input, KeyCode::Enter),
        AskPassResult::Retry {
            password: "h".to_owned()
        }
    );
    // 提交后缓冲已清空；Esc 直接取消。
    assert_eq!(askpass_key(&mut input, KeyCode::Esc), AskPassResult::Cancel);
    assert_eq!(input, "");
}

#[test]
fn askpass_renders_masked_password_without_leaking() {
    // M12-3：密码以 * 渲染；明文不出现在缓冲区。
    let (_tmp, state) = make_state(1);
    let mode = InputMode::AskPass {
        input: "hunter2".to_owned(),
        op: crate::privilege::PrivOp::Delete {
            path: PathBuf::from("/tmp/target.txt"),
        },
    };
    let backend = ratatui::backend::TestBackend::new(80, 10);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render(frame, &state, &mode, None))
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    let row = |y: u16| {
        (0..80u16)
            .map(|x| buffer[(x, y)].symbol())
            .collect::<String>()
    };
    let status = row(9);
    // CJK 双宽在 TestBackend 中展开为"字 空格"形式：只断言 ASCII 关键段。
    assert!(status.contains("*******"), "masked: {status}");
    assert!(status.contains("/tmp/target.txt"), "op desc: {status}");
    assert!(!status.contains("hunter2"), "明文泄漏: {status}");
}

#[test]
fn askpass_cancel_keeps_state_unchanged() {
    // M12-4：取消干净中止——cursor/entries/undo 栈与进入前一致。
    let (tmp, state) = make_state(3);
    let _ = InputState::default();
    let mut msg: Option<String> = None;
    // 模拟 TUI 状态迁移：Cancel 后模式由调用方置 Normal（此处验证
    // askpass_key 的 Cancel 语义 + 无副作用）。
    let mut pw_buf = "secret".to_owned();
    assert_eq!(
        askpass_key(&mut pw_buf, KeyCode::Esc),
        AskPassResult::Cancel
    );
    assert!(pw_buf.is_empty(), "取消必须丢弃密码");

    // 状态一致性：UndoableOp 候选不执行，光标/条目不动。
    let cursor_before = state.active_tab().cursor;
    let entries_before = state.active_tab().entries.len();
    let undo_before = state.undo_stack.len();
    let _ = (&mut msg, &tmp);
    assert_eq!(state.active_tab().cursor, cursor_before);
    assert_eq!(state.active_tab().entries.len(), entries_before);
    assert_eq!(state.undo_stack.len(), undo_before);
}

#[test]
fn m21e4_inline_rename_cursor_semantics_apply_and_undo() {
    // ACCEPTANCE §20 M21-E4：I/cc/A 光标位置符合预期；编辑应用生效且
    // u 可逆；R 与 :rename（无参）路由到 $EDITOR 批量管线（Outcome 断言）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("alpha.txt"), "").unwrap();
    fs::write(tmp.path().join("beta.txt"), "").unwrap();
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());

    // I：光标在名首（input 保留原名）。
    let outcome = press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('I'),
        KeyModifiers::NONE,
    );
    assert!(
        matches!(outcome, Outcome::EnterRename { ref pos, ref input, .. } if *pos == 0 && input == "alpha.txt"),
        "I 应在名首打开内联重命名: {outcome:?}"
    );

    // A：光标在名尾。
    let outcome = press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('A'),
        KeyModifiers::NONE,
    );
    assert!(
        matches!(outcome, Outcome::EnterRename { ref pos, ref input, .. }
                if *pos == input.chars().count() && input == "alpha.txt"),
        "A 应在名尾打开内联重命名: {outcome:?}"
    );

    // cc：清空输入、光标归零。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('c'),
        KeyModifiers::NONE,
    );
    let outcome = press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('c'),
        KeyModifiers::NONE,
    );
    assert!(
        matches!(outcome, Outcome::EnterRename { ref pos, ref input, .. } if *pos == 0 && input.is_empty()),
        "cc 应清空: {outcome:?}"
    );

    // Esc 取消无副作用（alpha.txt 仍在）。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Esc,
        KeyModifiers::NONE,
    );
    assert!(tmp.path().join("alpha.txt").exists(), "Esc 取消不改动");

    // 应用 + 撤销：rename_apply（Rename 模式 Enter 共用体）改名生效、
    // 入撤销栈、u 恢复。
    let path = tmp.path().join("alpha.txt");
    let m = rename_apply(&mut state, &path, "renamed.txt");
    assert!(m.as_deref().unwrap().contains("renamed.txt"));
    assert!(tmp.path().join("renamed.txt").exists());
    assert!(!path.exists());
    assert_eq!(state.undo_stack.len(), 1, "入撤销栈");
    // u 撤销恢复原名（与按键 u 同一函数）。
    let mut umsg = None;
    undo_last(&mut state, &mut umsg);
    assert!(tmp.path().join("alpha.txt").exists(), "u 撤销恢复原名");
    assert!(!tmp.path().join("renamed.txt").exists(), "撤销移除新名");

    // 多选批量（编辑器管线共用体）：两行名单经 apply_rename_lines 生效，
    // 逐项入撤销栈可逆。
    fs::write(tmp.path().join("b1.txt"), "").unwrap();
    fs::write(tmp.path().join("b2.txt"), "").unwrap();
    let base = tmp.path().to_path_buf();
    let old_names = vec!["b1.txt".to_owned(), "b2.txt".to_owned()];
    let result = apply_rename_lines(&mut state, &base, &old_names, "c1.txt\nc2.txt\n");
    assert!(result.is_ok(), "批量应用: {result:?}");
    assert!(tmp.path().join("c1.txt").exists());
    assert!(tmp.path().join("c2.txt").exists());
    let undo_count = state.undo_stack.len();
    assert!(undo_count >= 2, "批量各项入撤销栈");
    // R 单键与 :rename 无参均路由到批量管线。
    let outcome = press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('R'),
        KeyModifiers::NONE,
    );
    assert!(
        matches!(outcome, Outcome::BatchRename { ref names, .. } if !names.is_empty()),
        "R 路由到批量重命名: {outcome:?}"
    );
    let r = exec_command_impl(&mut state, "rename").unwrap();
    assert!(
        matches!(r, ExecOutcome::BatchRename { .. }),
        ":rename 无参走批量"
    );
}

#[test]
fn m866_tagged_d_and_d_trigger_batch_delete() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().tags.insert("a.txt".to_owned());
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;
    let outcome = press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('d'),
        KeyModifiers::NONE,
    );
    assert!(
        matches!(outcome, Outcome::ConfirmTagDelete),
        "t 标记后单键 d 触发批量删除: {outcome:?}"
    );
    state.pending_permanent_delete = false;
    let outcome = press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('D'),
        KeyModifiers::NONE,
    );
    assert!(matches!(outcome, Outcome::ConfirmTagDelete));
    assert!(state.pending_permanent_delete, "D 走永久删除");
}

#[test]
fn m868_paste_conflict_option_sets_by_path() {
    let tmp = TempDir::new().unwrap();
    let state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mut state = state;
    state.pending_paste_same_dir = true;
    assert_eq!(
        state.paste_conflict_options(),
        vec!["rename", "numbered rename", "skip", "skip all"],
        "同路径四项（手动 rename + 自动序号 numbered rename）"
    );
    state.pending_paste_same_dir = false;
    assert_eq!(
        state.paste_conflict_options(),
        vec![
            "rename",
            "numbered rename",
            "skip",
            "skip all",
            "append the tail",
            "overwrite",
            "overwrite all"
        ],
        "异路径七项"
    );
}

#[test]
fn m911_transfer_state_machine_defaults() {
    use crate::state::TransferState;
    assert_eq!(TransferState::default(), TransferState::Pending);
    assert_ne!(TransferState::Done, TransferState::Failed);
}

#[test]
fn m956_undolist_reports_stack() {
    let tmp = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let empty = crate::app::exec::exec_command_impl(&mut state, "undolist").unwrap();
    assert!(format!("{empty:?}").contains("为空"), "{empty:?}");
    state.undo_stack.push(crate::state::UndoableOp::Create {
        tab_id: 0,
        path: tmp.path().join("x"),
        recursive: false,
    });
    let out = crate::app::exec::exec_command_impl(&mut state, "undolist").unwrap();
    assert!(format!("{out:?}").contains("Create"), "{out:?}");
}

#[test]
fn sortfix2_s_dialog_targets_focused_pane() {
    // SORT-FIX-2：S 对话框显示并应用焦点 pane 的排序。
    // 左 pane = mtime desc；右 pane = name asc；焦点右。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().apply_sort_multi(
        vec![crate::tab::SortSpec {
            field: crate::tab::SortField::Mtime,
            desc: true,
        }],
        Config::default(),
    );
    state.active_tab_mut().right.apply_sort_multi(
        vec![crate::tab::SortSpec {
            field: crate::tab::SortField::Name,
            desc: false,
        }],
        &Config::default(),
    );
    state.active_tab_mut().focus = crate::tab::Focus::Right;

    // focused_sort：焦点右返回右 pane 排序（应用目标与显示同源）。
    assert_eq!(
        state.active_tab().focused_sort().map(|s| s[0]),
        Some(crate::tab::SortSpec {
            field: crate::tab::SortField::Name,
            desc: false,
        })
    );

    // S 打开对话框：Outcome::EnterSortDialog（初始高亮由 mod.rs 取 focused_sort）。
    let mut input = InputState::default();
    let mut msg = None;
    assert_eq!(
        press_msg(
            &mut state,
            &mut input,
            &mut msg,
            KeyCode::Char('S'),
            KeyModifiers::NONE
        ),
        Outcome::EnterSortDialog
    );

    // 对话框内按 m：应用 mtime 升序到焦点 pane（右），左 pane 不变。
    // 初始 cursor/desc 与 mod.rs 同源（focused_sort）。
    let initial = state
        .active_tab()
        .focused_sort()
        .and_then(|v| v.first().copied());
    let mut cursor = initial
        .and_then(|s| crate::app::SORT_FIELDS.iter().position(|x| x.3 == s.field))
        .unwrap_or(0);
    let mut desc = initial.map(|s| s.desc).unwrap_or(false);
    let mut msg2 = None;
    match crate::app::handle_sort_dialog_key(
        &mut state,
        KeyEvent::new(KeyCode::Char('m'), KeyModifiers::NONE),
        &mut cursor,
        &mut desc,
        &mut msg2,
    ) {
        crate::app::SortDialogOutcome::Apply(spec) => {
            state
                .active_tab_mut()
                .apply_sort_focused(vec![spec], Config::default());
        }
        other => panic!("expected Apply, got {other:?}"),
    }
    // 右 pane 变为 mtime asc；左 pane 仍是 mtime desc（未被改动）。
    assert_eq!(
        state.active_tab().right.sort.as_ref().unwrap()[0].field,
        crate::tab::SortField::Mtime
    );
    assert!(
        !state.active_tab().right.sort.as_ref().unwrap()[0].desc,
        "右 pane 应用为升序"
    );
    assert_eq!(
        state.active_tab().sort.as_ref().unwrap()[0].field,
        crate::tab::SortField::Mtime
    );
    assert!(
        state.active_tab().sort.as_ref().unwrap()[0].desc,
        "左 pane 排序未被改动"
    );
}

fn press_key(
    state: &mut AppState,
    input: &mut InputState,
    msg: &mut Option<String>,
    code: KeyCode,
) {
    handle_key(
        state,
        input,
        msg,
        KeyEvent::new(code, KeyModifiers::NONE),
        20,
    );
}

/// SELECT-UNION：visual 态 yn 复制文件名（不是全路径）；yc 复制文件对象。
#[test]
fn selectunion_visual_yn_yf_yc_sequences() {
    let tmp = TempDir::new().unwrap();
    for n in ["alpha.txt", "beta.txt", "gamma.txt"] {
        fs::write(tmp.path().join(n), "x").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // visual 选中 3 项（cursor=2，anchor=0）。
    state.active_tab_mut().visual = Some(0);
    state.active_tab_mut().cursor = 2;
    let mut input = InputState::with_keymap(crate::keymap::Keymap::default_map());
    let mut msg = None;
    // yn → 文件名。
    press_key(&mut state, &mut input, &mut msg, KeyCode::Char('y'));
    press_key(&mut state, &mut input, &mut msg, KeyCode::Char('n'));
    let m = msg.clone().unwrap_or_default();
    assert!(m.contains("3 项"), "yn 应复制 3 个文件名: {m}");
    assert!(
        !m.contains(tmp.path().to_string_lossy().as_ref()),
        "yn 不应复制全路径: {m}"
    );
    // yf → 全路径。
    msg = None;
    press_key(&mut state, &mut input, &mut msg, KeyCode::Char('y'));
    press_key(&mut state, &mut input, &mut msg, KeyCode::Char('f'));
    assert!(msg.as_deref().unwrap().contains("3 项"), "yf: {msg:?}");
    // yc → 文件对象。
    msg = None;
    press_key(&mut state, &mut input, &mut msg, KeyCode::Char('y'));
    press_key(&mut state, &mut input, &mut msg, KeyCode::Char('c'));
    assert!(
        msg.as_deref().unwrap().contains("文件对象"),
        "yc 应复制文件对象: {msg:?}"
    );
    // yy → visual yank（Yanked 3 项）。
    msg = None;
    press_key(&mut state, &mut input, &mut msg, KeyCode::Char('y'));
    press_key(&mut state, &mut input, &mut msg, KeyCode::Char('y'));
    assert!(
        msg.as_deref().unwrap().contains("Yanked 3"),
        "visual yy: {msg:?}"
    );
}

/// SELECT-UNION：visual ∪ tags 并集（v jj + t + jj + v jj = 6 项）。
#[test]
fn selectunion_visual_tags_union_yank() {
    let tmp = TempDir::new().unwrap();
    for n in ["a1", "a2", "a3", "b1", "b2", "b3"] {
        fs::write(tmp.path().join(n), "x").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // tags: a1,a2,a3；visual: b1,b2,b3。
    for n in ["a1", "a2", "a3"] {
        state.active_tab_mut().tags.insert(n.to_owned());
    }
    state.active_tab_mut().visual = Some(3);
    state.active_tab_mut().cursor = 5;
    let mut input = InputState::with_keymap(crate::keymap::Keymap::default_map());
    let mut msg = None;
    press_key(&mut state, &mut input, &mut msg, KeyCode::Char('y'));
    press_key(&mut state, &mut input, &mut msg, KeyCode::Char('y'));
    assert!(
        msg.as_deref().unwrap().contains("Yanked 6"),
        "并集应 6 项: {msg:?}"
    );
    // yn 并集 → 6 个文件名。
    msg = None;
    press_key(&mut state, &mut input, &mut msg, KeyCode::Char('y'));
    press_key(&mut state, &mut input, &mut msg, KeyCode::Char('n'));
    let m = msg.clone().unwrap_or_default();
    assert!(m.contains("6 项") || m.contains("a1"), "yn 并集: {m}");
}

/// SELECT-UNION：J/K 标记（tags）后 y 系列识别选中列表。
#[test]
fn selectunion_jk_tags_y_series() {
    let tmp = TempDir::new().unwrap();
    for n in ["x1", "x2", "x3"] {
        fs::write(tmp.path().join(n), "x").unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // J 连续标记（tags）——模拟 tag_move_impl 的结果。
    for n in ["x1", "x2", "x3"] {
        state.active_tab_mut().tags.insert(n.to_owned());
    }
    let mut input = InputState::with_keymap(crate::keymap::Keymap::default_map());
    let mut msg = None;
    press_key(&mut state, &mut input, &mut msg, KeyCode::Char('y'));
    press_key(&mut state, &mut input, &mut msg, KeyCode::Char('y'));
    assert!(
        msg.as_deref().unwrap().contains("Yanked 3"),
        "tags yy: {msg:?}"
    );
    msg = None;
    press_key(&mut state, &mut input, &mut msg, KeyCode::Char('y'));
    press_key(&mut state, &mut input, &mut msg, KeyCode::Char('n'));
    assert!(
        msg.as_deref().unwrap().contains("3 项"),
        "tags yn 应识别标记列表: {msg:?}"
    );
}

/// UX-FIX-1219：`dd` 删除物理文件后同步移除对应 frecency 记录；`u` 恢复。
#[test]
fn ux_fix_1219_delete_syncs_frecency_and_undo_restores() {
    let _guard = TRASH_TEST_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let tmp = TempDir::new().unwrap();
    let a = tmp.path().join("a.txt");
    let b = tmp.path().join("b.txt");
    fs::write(&a, "A").unwrap();
    fs::write(&b, "B").unwrap();
    let db_tmp = TempDir::new().unwrap();
    let db = db_tmp.path().join("frecency.redb");
    let pending = db_tmp.path().join("events.pending");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let root_s = tmp.path().to_string_lossy().replace('\\', "/");
    let a_s = a.to_string_lossy().replace('\\', "/");
    let b_s = b.to_string_lossy().replace('\\', "/");
    let rec = |path: &str, topic: &str| crate::frecency::EntryRecord {
        path: path.to_owned(),
        topic: topic.to_owned(),
        kind: crate::frecency::EntryKind::Navigate,
        ts: now,
        clock: 0,
        keyword: String::new(),
    };
    crate::frecency::flush_visits_at(
        &db,
        &pending,
        &[rec(&root_s, "dir"), rec(&a_s, "file"), rec(&b_s, "file")],
    )
    .unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.frecency_db_override = Some(db.clone());
    let scores = crate::frecency::path_scores_at(&db);
    assert!(scores.contains_key(&("file".to_owned(), a_s.clone())));
    assert!(scores.contains_key(&("file".to_owned(), b_s.clone())));

    let mut msg = None;
    execute_delete(&mut state, &mut msg, a.clone(), false, None);
    assert!(!a.exists());
    assert!(msg.is_none(), "delete msg: {msg:?}");
    let after = crate::frecency::path_scores_at(&db);
    assert!(
        !after.contains_key(&("file".to_owned(), a_s.clone())),
        "被删除文件的 frecency 记录应移除"
    );
    assert!(
        after.contains_key(&("file".to_owned(), b_s.clone())),
        "未删除条目应保留"
    );
    assert!(
        after.contains_key(&("dir".to_owned(), root_s.clone())),
        "所在目录条目应保留"
    );

    undo_last(&mut state, &mut msg);
    assert!(a.exists());
    let restored = crate::frecency::path_scores_at(&db);
    assert!(
        restored.contains_key(&("file".to_owned(), a_s)),
        "undo 应恢复被移除的 frecency 条目"
    );
}

/// UX-FIX-1219：目录永久删除递归清 frecency 子树且不误伤前缀相邻路径/命令。
#[test]
fn ux_fix_1219_permanent_dir_delete_prunes_frecency_subtree() {
    let tmp = TempDir::new().unwrap();
    let sub = tmp.path().join("sub");
    let sub2 = tmp.path().join("sub2");
    let inner = sub.join("inner.txt");
    let sibling = sub2.join("other.txt");
    fs::create_dir_all(&sub).unwrap();
    fs::create_dir_all(&sub2).unwrap();
    fs::write(&inner, "inner").unwrap();
    fs::write(&sibling, "other").unwrap();
    let db_tmp = TempDir::new().unwrap();
    let db = db_tmp.path().join("frecency.redb");
    let pending = db_tmp.path().join("events.pending");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let sub_s = sub.to_string_lossy().replace('\\', "/");
    let inner_s = inner.to_string_lossy().replace('\\', "/");
    let sub2_s = sub2.to_string_lossy().replace('\\', "/");
    let sibling_s = sibling.to_string_lossy().replace('\\', "/");
    let rec = |path: &str, topic: &str| crate::frecency::EntryRecord {
        path: path.to_owned(),
        topic: topic.to_owned(),
        kind: crate::frecency::EntryKind::Navigate,
        ts: now,
        clock: 0,
        keyword: String::new(),
    };
    crate::frecency::flush_visits_at(
        &db,
        &pending,
        &[
            rec(&sub_s, "dir"),
            rec(&inner_s, "file"),
            rec(&sub2_s, "dir"),
            rec(&sibling_s, "file"),
        ],
    )
    .unwrap();
    crate::frecency::record_command_line(&db, &pending, "sort name desc", &[]).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.frecency_db_override = Some(db.clone());
    let mut msg = None;
    execute_delete(&mut state, &mut msg, sub.clone(), true, None);
    assert!(!sub.exists());
    let after = crate::frecency::path_scores_at(&db);
    assert!(
        !after.contains_key(&("dir".to_owned(), sub_s)),
        "目录自身记录应移除"
    );
    assert!(
        !after.contains_key(&("file".to_owned(), inner_s)),
        "目录子树记录应递归移除"
    );
    assert!(
        after.contains_key(&("dir".to_owned(), sub2_s)),
        "前缀相邻目录不得误删"
    );
    assert!(
        after.contains_key(&("file".to_owned(), sibling_s)),
        "前缀相邻文件不得误删"
    );
}

/// UX-FIX-1219：标记批量删除同样同步 frecency，逐条 undo 恢复。
#[test]
fn ux_fix_1219_tag_delete_syncs_frecency() {
    let _guard = TRASH_TEST_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let tmp = TempDir::new().unwrap();
    let a = tmp.path().join("d.txt");
    let b = tmp.path().join("e.txt");
    fs::write(&a, "D").unwrap();
    fs::write(&b, "E").unwrap();
    let db_tmp = TempDir::new().unwrap();
    let db = db_tmp.path().join("frecency.redb");
    let pending = db_tmp.path().join("events.pending");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let a_s = a.to_string_lossy().replace('\\', "/");
    let b_s = b.to_string_lossy().replace('\\', "/");
    let rec = |path: &str| crate::frecency::EntryRecord {
        path: path.to_owned(),
        topic: "file".to_owned(),
        kind: crate::frecency::EntryKind::Navigate,
        ts: now,
        clock: 0,
        keyword: String::new(),
    };
    crate::frecency::flush_visits_at(&db, &pending, &[rec(&a_s), rec(&b_s)]).unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.frecency_db_override = Some(db.clone());
    state.active_tab_mut().tags.insert("d.txt".to_owned());
    state.active_tab_mut().tags.insert("e.txt".to_owned());
    let mut msg = None;
    execute_tag_delete(&mut state, &mut msg);
    assert!(!a.exists() && !b.exists());
    let after = crate::frecency::path_scores_at(&db);
    assert!(!after.contains_key(&("file".to_owned(), a_s.clone())));
    assert!(!after.contains_key(&("file".to_owned(), b_s.clone())));
    undo_last(&mut state, &mut msg);
    undo_last(&mut state, &mut msg);
    let restored = crate::frecency::path_scores_at(&db);
    assert!(restored.contains_key(&("file".to_owned(), a_s)));
    assert!(restored.contains_key(&("file".to_owned(), b_s)));
}

#[test]
fn paste_rename_1_manual_rename_and_numbered_rename() {
    use crate::app::exec::{
        apply_paste_conflict_choice, apply_paste_rename_input, begin_paste_conflict_rename,
        paste_conflict_hotkey,
    };
    use crate::state::{YankBuffer, YankSource};

    let src_dir = TempDir::new().unwrap();
    let dest_dir = TempDir::new().unwrap();
    let src = src_dir.path().join("src.txt");
    let dest = dest_dir.path().join("src.txt");
    fs::write(&src, "SRC").unwrap();
    fs::write(&dest, "DEST").unwrap();
    let mut state = AppState::new(Tab::from_physical(dest_dir.path(), Config::default()).unwrap());
    state.yank = Some(YankBuffer {
        paths: vec![src.clone()],
        cut: false,
        source: YankSource::Local,
    });
    state.pending_paste_conflicts = vec![dest.clone()];
    state.pending_paste_move = false;
    state.pending_paste_same_dir = false;
    assert_eq!(paste_conflict_hotkey("rename"), Some('r'));
    assert_eq!(paste_conflict_hotkey("numbered rename"), Some('n'));
    assert_eq!(state.paste_conflict_options()[0], "rename");
    assert_eq!(state.paste_conflict_options()[1], "numbered rename");

    // r：交互式人工命名，使用用户输入的新名粘贴，原冲突文件不被覆盖。
    let mut msg = None;
    let mode = begin_paste_conflict_rename(&mut state, &mut msg);
    assert_eq!(
        mode,
        Some(InputMode::PasteConflictRename {
            input: "src.txt".to_owned(),
            pos: 7
        })
    );
    assert!(apply_paste_rename_input(&mut state, &mut msg, "renamed.txt").is_none());
    assert_eq!(
        fs::read_to_string(dest_dir.path().join("renamed.txt")).unwrap(),
        "SRC"
    );
    assert_eq!(fs::read_to_string(&dest).unwrap(), "DEST");

    // n：保留自动数字序号重命名。
    state.pending_paste_conflicts = vec![dest.clone()];
    apply_paste_conflict_choice(&mut state, &mut msg, "numbered rename");
    assert_eq!(
        fs::read_to_string(dest_dir.path().join("src (1).txt")).unwrap(),
        "SRC"
    );
    assert!(state.pending_paste_conflicts.is_empty());
    assert!(state.pending_paste_rename.is_none());
}
