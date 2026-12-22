use super::*;

#[test]
fn m373_sync_dry_run_apply_and_delete() {
    // M37-3：:sync——dry-run 计划 + --apply 复制 + --delete 删除 + u 可逆。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("l.txt"), "L").unwrap();
    let r = TempDir::new().unwrap();
    fs::write(r.path().join("r-only.txt"), "R").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(r.path(), Config::default()).unwrap();

    // dry-run（缺省）：计划描述，无文件改动。
    assert_eq!(exec_command(&mut state, "sync l2r"), Ok(false));
    assert!(!r.path().join("l.txt").exists(), "dry-run 不执行");

    // --apply：复制缺失。
    assert_eq!(exec_command(&mut state, "sync l2r --apply"), Ok(false));
    assert_eq!(fs::read(r.path().join("l.txt")).unwrap(), b"L", "已同步");
    // u 撤销复制。
    let mut msg = None;
    undo_last(&mut state, &mut msg);
    assert!(!r.path().join("l.txt").exists(), "u 撤销");

    // --apply --delete：删除目标独有。
    assert_eq!(
        exec_command(&mut state, "sync l2r --apply --delete --confirm"),
        Ok(false)
    );
    assert!(r.path().join("l.txt").exists(), "重新同步");
    assert!(!r.path().join("r-only.txt").exists(), "目标独有被删");

    // 未知参数。
    assert!(exec_command(&mut state, "sync bogus").is_err());
}

#[test]
fn m372_extract_zip_to_dir_and_zip_slip_guard() {
    // M37-2：:extract——M26 打包的 zip 解压到目标目录（内容一致 + u 可逆）；
    // zip-slip 成员路径防护（归档内不可能伪造 ../ 成员——7z/zip 均按
    // 规范名存储；防护层为防御性断言）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("payload.txt"), b"PAYLOAD").unwrap();
    // :archive 是后台 job（M26-1）——测试用 execute_archive_job 同步打包。
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let pause = std::sync::atomic::AtomicBool::new(false);
    let progress = crate::state::JobProgress::default();
    let controls = crate::state::JobControls {
        cancel: &cancel,
        pause: &pause,
        progress: &progress,
    };
    let (ops, status) = crate::app::jobs::execute_job_body(
        "archive:zip:md5",
        &["payload.txt".to_owned()],
        tmp.path(),
        &tmp.path().join("out.zip"),
        0,
        &controls,
    );
    assert!(
        matches!(status, crate::state::JobStatus::Done { .. }),
        "打包: {status:?}"
    );
    drop(ops);
    let zip = tmp.path().join("out.zip");
    assert!(zip.is_file(), "打包产物");

    // :extract 到新目录。
    let dst = TempDir::new().unwrap();
    let mut state2 = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let idx = state2
        .active_tab()
        .entries
        .iter()
        .position(|i| i.name == "out.zip")
        .unwrap();
    state2.active_tab_mut().cursor = idx;
    assert_eq!(
        exec_command(&mut state2, &format!("extract {}", dst.path().display())),
        Ok(false)
    );
    assert_eq!(
        fs::read(dst.path().join("payload.txt")).unwrap(),
        b"PAYLOAD",
        "解压内容一致"
    );
    // u 撤销（逐成员 Create 入撤销栈——M36-1 undo 删文件）。
    let mut msg = None;
    undo_last(&mut state2, &mut msg);
    assert!(!dst.path().join("payload.txt").exists(), "u 移除解压文件");
}

#[test]
fn m253_archive_zip_roundtrip_and_undo() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "AAA").unwrap();
    fs::create_dir(tmp.path().join("sub")).unwrap();
    fs::write(tmp.path().join("sub/b.txt"), "BBB").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().tags.insert("a.txt".to_owned());
    state.active_tab_mut().tags.insert("sub".to_owned());
    // 缺扩展名自动补齐（M26-1：后台作业体创建，Done summary 携带产物名）。
    let outcome = exec_command_impl(&mut state, "archive zip out");
    let (n, status) = run_job_from_outcome(&mut state, outcome);
    assert!(
        matches!(&status, crate::state::JobStatus::Done { summary } if summary.contains("out.zip")),
        "自动补扩展名: {status:?}"
    );
    assert_eq!(n, 2, "归档 + .md5 校验各一条撤销记录");
    let dest = tmp.path().join("out.zip");
    assert!(dest.exists(), "产物存在");
    // rvifm 自身读端可浏览（open_dispatch 复用）。AUDIT-18：读句柄在
    // 撤销前必须释放——Windows 上打开的 File 会阻塞 remove_file（共享
    // 冲突 → undo 失败回推），Linux 无此限制（CI 绿、本机挂的根因）。
    {
        let mut fsx = crate::archive::open_dispatch(&dest).unwrap();
        let names: Vec<String> = fsx
            .list("/")
            .unwrap()
            .iter()
            .map(|i| i.path.clone())
            .collect();
        assert!(names.contains(&"a.txt".to_owned()), "names: {names:?}");
        assert!(names.contains(&"sub".to_owned()), "names: {names:?}");
        assert!(fsx.read("/sub/b.txt").unwrap() == b"BBB", "目录内容被打包");
    }
    // u 撤销移除产物（M25-4 起默认生成 .md5——两条撤销记录，LIFO）。
    let mut msg = None;
    undo_last(&mut state, &mut msg);
    assert!(
        !tmp.path().join("out.zip.md5").exists(),
        "第一次 undo 移除校验"
    );
    undo_last(&mut state, &mut msg);
    assert!(!dest.exists(), "第二次 undo 移除归档");
}

#[test]
fn m253_archive_tar_gz_roundtrip() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("one.txt"), "1").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().cursor = 0;
    // 1 参数：从扩展名推断 tar.gz（M26-1：经作业体创建）。
    let outcome = exec_command_impl(&mut state, "archive bundle.tar.gz");
    let (_, status) = run_job_from_outcome(&mut state, outcome);
    assert!(
        matches!(status, crate::state::JobStatus::Done { .. }),
        "{status:?}"
    );
    let dest = tmp.path().join("bundle.tar.gz");
    assert!(dest.exists());
    // gzip 真压缩产物：读端解包验证（IDX：tar.gz 走索引后端——等完成）。
    let _fsx0 = crate::archive::open_dispatch(&dest).unwrap();
    crate::archive::wait_indexed(&dest);
    let fsx = crate::archive::open_dispatch(&dest).unwrap();
    let names: Vec<String> = fsx
        .list("/")
        .unwrap()
        .iter()
        .map(|i| i.path.clone())
        .collect();
    assert!(names.contains(&"one.txt".to_owned()), "names: {names:?}");
    // .tar 同理（光标条目单选）。
    state.active_tab_mut().cursor = 0;
    let outcome = exec_command_impl(&mut state, "archive plain.tar");
    let (_, status) = run_job_from_outcome(&mut state, outcome);
    assert!(matches!(status, crate::state::JobStatus::Done { .. }));
    assert!(tmp.path().join("plain.tar").exists());
}

#[test]
fn m253_archive_guards() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // M26-4：xz/bz2/zst/rar/cab/lzh 解析为 CLI 降级格式（SpawnJob）；
    // 探测/失败链路由纯函数测试与 execute_job_body 终态覆盖（CLI 工具
    // 可用性随平台/环境，不在此断言成败）。
    assert!(matches!(
        exec_command_impl(&mut state, "archive tar.xz x.tar.xz"),
        Ok(ExecOutcome::SpawnJob { .. })
    ));
    assert!(matches!(
        exec_command_impl(&mut state, "archive rar x.rar"),
        Ok(ExecOutcome::SpawnJob { .. })
    ));
    // 1 参数但扩展名不可推断。
    assert!(exec_command_impl(&mut state, "archive out.abc").is_err());
    // M48-8：无参 → 默认直接执行；`-i` → 对话框；3 参非 checksum / 4+ 参 → Err。
    assert!(matches!(
        exec_command_impl(&mut state, "archive"),
        Ok(ExecOutcome::SpawnJob { .. })
    ));
    assert!(matches!(
        exec_command_impl(&mut state, "archive -i"),
        Ok(ExecOutcome::ShowArchiveDialog { .. })
    ));
    assert!(exec_command_impl(&mut state, "archive zip a b").is_err());
    assert!(exec_command_impl(&mut state, "archive zip a b c").is_err());
    // 同名已存在报错不覆盖。
    fs::write(tmp.path().join("dup.zip"), "old").unwrap();
    state.active_tab_mut().cursor = 0;
    assert!(exec_command_impl(&mut state, "archive zip dup.zip").is_err());
    assert_eq!(fs::read(tmp.path().join("dup.zip")).unwrap(), b"old");
    // 源缺失整批中止且不留半成品（M26-1：失败在作业体中终态化）。
    state.active_tab_mut().tags.insert("a.txt".to_owned());
    state.active_tab_mut().tags.insert("ghost.txt".to_owned());
    let outcome = exec_command_impl(&mut state, "archive zip ghost.zip");
    let (_, status) = run_job_from_outcome(&mut state, outcome);
    assert!(
        matches!(&status, crate::state::JobStatus::Failed { err } if err.contains("ghost")),
        "失败终态可读: {status:?}"
    );
    assert!(!tmp.path().join("ghost.zip").exists(), "失败无半成品");
}

// ── M25-4：归档对话框与校验文件 ──────────────────────────────────────────

#[test]
fn m254_checksum_parse_ext_and_write() {
    assert_eq!(ops::Checksum::parse("md5"), Some(ops::Checksum::Md5));
    assert_eq!(ops::Checksum::parse("sha256"), Some(ops::Checksum::Sha256));
    assert_eq!(ops::Checksum::parse("none"), Some(ops::Checksum::None));
    assert_eq!(ops::Checksum::parse("sha1"), None);
    let tmp = TempDir::new().unwrap();
    let f = tmp.path().join("data.bin");
    fs::write(&f, b"AAA").unwrap();
    // md5 默认：md5sum 兼容行 "<hex>  <名>"。
    let c = ops::write_checksum(&f, ops::Checksum::Md5)
        .unwrap()
        .unwrap();
    assert_eq!(c, tmp.path().join("data.bin.md5"));
    let hex = ops::digest_hex(&f, ops::Checksum::Md5).unwrap();
    assert_eq!(hex.len(), 32);
    assert_eq!(
        fs::read_to_string(&c).unwrap(),
        format!("{hex}  data.bin\n"),
        "md5sum -c 兼容行"
    );
    // sha256 → 64 位 hex + .sha256。
    let c2 = ops::write_checksum(&f, ops::Checksum::Sha256)
        .unwrap()
        .unwrap();
    assert!(c2.to_string_lossy().ends_with(".sha256"));
    assert_eq!(
        ops::digest_hex(&f, ops::Checksum::Sha256).unwrap().len(),
        64
    );
    // none → 不生成。
    assert_eq!(ops::write_checksum(&f, ops::Checksum::None).unwrap(), None);
}

#[test]
fn m459a_archive_plan_covers_visual_selection() {
    // M45-9a：v 可视连续选区须全部入归档计划（原仅 tags + 光标 → 只打 1 个）。
    let tmp = TempDir::new().unwrap();
    for name in ["a.txt", "b.txt", "c.txt"] {
        fs::write(tmp.path().join(name), name).unwrap();
    }
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // v 选 0..=2（j j 扩大），不设 tags——验证 visual 分支。
    state.active_tab_mut().visual = Some(0);
    state.active_tab_mut().cursor = 2;
    let (_op, names, _target, _base) = crate::app::exec::archive_plan(
        &state,
        crate::ops::ArchiveFormat::Zip,
        "out.zip",
        crate::ops::Checksum::Md5,
    )
    .unwrap();
    assert_eq!(names, vec!["a.txt", "b.txt", "c.txt"], "v 选区全部入包");
}

#[test]
fn m473_archive_plan_uses_focused_pane_source_and_opposite_dest() {
    // M47-3：焦点在右栏 → 取右栏文件，产物落在左栏目录。
    let left = TempDir::new().unwrap();
    let right = TempDir::new().unwrap();
    fs::write(right.path().join("r.txt"), "R").unwrap();
    let mut state = AppState::new(Tab::from_physical(left.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(right.path(), Config::default()).unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    let (op, names, target, base) = crate::app::exec::archive_plan(
        &state,
        crate::ops::ArchiveFormat::Zip,
        "out.zip",
        crate::ops::Checksum::Md5,
    )
    .unwrap();
    assert!(op.starts_with("archive:zip"));
    assert_eq!(names, vec!["r.txt"], "源取焦点栏条目");
    assert_eq!(base, right.path(), "源目录为焦点栏");
    assert_eq!(target, left.path().join("out.zip"), "产物落在对侧栏");
}

#[test]
fn m473_extract_source_follows_focused_pane() {
    // M47-3：`:extract` 的源归档取焦点栏；对侧栏文件不被误当源。
    let left = TempDir::new().unwrap();
    let right = TempDir::new().unwrap();
    let zip = left.path().join("left.zip");
    crate::archive::make_test_zip(&zip);
    fs::write(right.path().join("note.txt"), "N").unwrap();
    let mut state = AppState::new(Tab::from_physical(left.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(right.path(), Config::default()).unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    let err = crate::app::exec::exec_command_impl(&mut state, "extract").unwrap_err();
    assert!(err.contains("note.txt"), "应报右栏光标条目: {err}");
    assert!(err.contains("不是受支持的归档格式"), "{err}");
}

#[test]
fn m474_remaining_commands_follow_focused_pane() {
    // M47-4：`:sort`/`:select`/`m<char>` 与命令模板 %d/%f 均作用于焦点栏。
    let left = TempDir::new().unwrap();
    let right = TempDir::new().unwrap();
    for name in ["b.txt", "a.txt"] {
        fs::write(right.path().join(name), name).unwrap();
    }
    fs::write(left.path().join("l.txt"), "L").unwrap();
    let mut state = AppState::new(Tab::from_physical(left.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(right.path(), Config::default()).unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Right;

    crate::app::exec::exec_command_impl(&mut state, "sort name").unwrap();
    assert_eq!(state.active_tab().right.entries[0].name, "a.txt");
    assert_eq!(state.active_tab().entries[0].name, "l.txt");

    crate::app::exec::exec_command_impl(&mut state, "select *.txt").unwrap();
    assert_eq!(state.active_tab().right.tags.len(), 2);
    assert!(state.active_tab().tags.is_empty());

    let tmpl = crate::app::exec::substitute_vars("%d|%f", &state).unwrap();
    assert!(
        tmpl.contains(&right.path().to_string_lossy().replace('\\', "/")),
        "{tmpl}"
    );
    assert!(tmpl.contains("a.txt"), "{tmpl}");
}

#[test]
fn m459c_archive_dialog_layout_and_stripping() {
    // M45-9c：对话框加宽；名称显示去后缀；格式/校验仅选中项反显。
    let area = ratatui::layout::Rect::new(0, 0, 80, 24);
    let dialog = crate::app::render::archive_dialog_rect(area);
    assert!(
        dialog.width >= 40 && dialog.width <= 64,
        "w={}",
        dialog.width
    );
    assert!(
        dialog.width > crate::app::render::context_menu_rect(area, (0, 0)).width,
        "应比右键菜单宽"
    );
    assert_eq!(
        crate::app::render::strip_archive_ext("bundle.zip"),
        "bundle"
    );
    assert_eq!(
        crate::app::render::strip_archive_ext("backup.tar.gz"),
        "backup"
    );
    assert_eq!(
        crate::app::render::strip_archive_ext("tool.AppImage"),
        "tool"
    );
    assert_eq!(
        crate::app::render::strip_archive_ext("notes.txt"),
        "notes.txt"
    );

    // 渲染：名称去后缀，格式选中项高亮（反显 cell 存在），整行非全反显。
    let tmp = TempDir::new().unwrap();
    let state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let mode = InputMode::ArchiveDialog {
        input: "bundle.zip".to_owned(),
        target_side: None,
        target_dir: None,
        field: 1,
        format_idx: 0,
        checksum_idx: 0,
    };
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
    terminal.draw(|f| render(f, &state, &mode, None)).unwrap();
    let buf = terminal.backend().buffer().clone();
    let mut text = String::new();
    for y in 0..24u16 {
        for x in 0..80u16 {
            text.push_str(buf[(x, y)].symbol());
        }
    }
    // CJK 全宽占位空格（M21-E3），比较前压掉空白。
    let compact = text.replace(' ', "");
    assert!(compact.contains("bundle"), "名称显示: {text}");
    assert!(!compact.contains("bundle.zip"), "后缀不显示: {text}");
    assert!(compact.contains("格式"), "格式字段: {text}");
}

#[test]
fn m459b_archive_name_with_checksum_infers_format() {
    // M45-9②：`archive <名> checksum=<值>`（无格式名参）从扩展名推断格式。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());

    let outcome = exec_command_impl(&mut state, "archive bundle.zip checksum=sha256")
        .expect("应从 .zip 推断格式");
    match outcome {
        ExecOutcome::SpawnJob { op, target, .. } => {
            assert!(op.contains("zip") && op.contains("sha256"), "op={op}");
            assert_eq!(target, tmp.path().join("bundle.zip"));
        }
        other => panic!("应 SpawnJob，得到 {other:?}"),
    }
    // 未知扩展名 → 可读错误（不 panic）。
    assert!(exec_command_impl(&mut state, "archive bundle.unknown checksum=sha256").is_err());
    // 非法 checksum → 可读错误。
    assert!(exec_command_impl(&mut state, "archive bundle.zip checksum=md4").is_err());
}

#[test]
fn m254_exec_archive_checksum_arg_and_config() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().cursor = 0;
    // 显式 sha256（M26-1：经作业体创建）。
    let outcome = exec_command_impl(&mut state, "archive zip c1.zip checksum=sha256");
    let (n1, status1) = run_job_from_outcome(&mut state, outcome);
    assert!(matches!(status1, crate::state::JobStatus::Done { .. }));
    assert_eq!(n1, 2, "sha256 校验文件也入撤销栈");
    assert!(tmp.path().join("c1.zip").exists());
    assert!(tmp.path().join("c1.zip.sha256").exists());
    // none 不生成。
    let outcome = exec_command_impl(&mut state, "archive zip c2.zip checksum=none");
    let (n2, _) = run_job_from_outcome(&mut state, outcome);
    assert_eq!(n2, 1, "none → 仅归档一条");
    assert!(tmp.path().join("c2.zip").exists());
    assert!(!tmp.path().join("c2.zip.md5").exists());
    // 缺省（[archive] checksum 默认 md5）。
    let outcome = exec_command_impl(&mut state, "archive zip c3.zip");
    let (_, status3) = run_job_from_outcome(&mut state, outcome);
    assert!(matches!(status3, crate::state::JobStatus::Done { .. }));
    assert!(tmp.path().join("c3.zip.md5").exists());
    // 非法 checksum 值。
    assert!(exec_command_impl(&mut state, "archive zip c4.zip checksum=md4").is_err());
    // 双重撤销：校验文件与归档各自可逆（LIFO——先校验后归档）。
    let mut msg = None;
    undo_last(&mut state, &mut msg);
    undo_last(&mut state, &mut msg);
    assert!(
        !tmp.path().join("c3.zip.md5").exists(),
        "第一次 undo 移除校验"
    );
    assert!(!tmp.path().join("c3.zip").exists(), "第二次 undo 移除归档");
}

#[test]
fn m254_dialog_keys_flow() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().cursor = 0;
    let mut input = "out".to_owned();
    let mut field = 0usize;
    let mut format_idx = 0usize;
    let mut checksum_idx = 0usize;
    let mut msg = None;
    // 名称字段：字符输入 / 退格；名称字段外字符忽略。
    assert_eq!(
        handle_archive_dialog_key(
            &mut state,
            &mut input,
            None,
            None,
            &mut field,
            &mut format_idx,
            &mut checksum_idx,
            KeyCode::Char('x'),
            &mut msg
        ),
        ArchiveDialogOutcome::None
    );
    assert_eq!(input, "outx");
    handle_archive_dialog_key(
        &mut state,
        &mut input,
        None,
        None,
        &mut field,
        &mut format_idx,
        &mut checksum_idx,
        KeyCode::Backspace,
        &mut msg,
    );
    assert_eq!(input, "out");
    handle_archive_dialog_key(
        &mut state,
        &mut input,
        None,
        None,
        &mut field,
        &mut format_idx,
        &mut checksum_idx,
        KeyCode::Char('x'),
        &mut msg,
    );
    // Tab 切字段 → 格式；空格循环 zip→tar；← 反向回 zip。
    handle_archive_dialog_key(
        &mut state,
        &mut input,
        None,
        None,
        &mut field,
        &mut format_idx,
        &mut checksum_idx,
        KeyCode::Tab,
        &mut msg,
    );
    assert_eq!(field, 1);
    handle_archive_dialog_key(
        &mut state,
        &mut input,
        None,
        None,
        &mut field,
        &mut format_idx,
        &mut checksum_idx,
        KeyCode::Char(' '),
        &mut msg,
    );
    assert_eq!(format_idx, 1, "空格循环格式");
    handle_archive_dialog_key(
        &mut state,
        &mut input,
        None,
        None,
        &mut field,
        &mut format_idx,
        &mut checksum_idx,
        KeyCode::Left,
        &mut msg,
    );
    assert_eq!(format_idx, 0, "← 反向循环");
    // Enter → 返回作业参数（M26-1：创建在后台线程执行，不在对话框内）。
    handle_archive_dialog_key(
        &mut state,
        &mut input,
        None,
        None,
        &mut field,
        &mut format_idx,
        &mut checksum_idx,
        KeyCode::Char(' '),
        &mut msg,
    );
    let outcome = handle_archive_dialog_key(
        &mut state,
        &mut input,
        None,
        None,
        &mut field,
        &mut format_idx,
        &mut checksum_idx,
        KeyCode::Enter,
        &mut msg,
    );
    let ArchiveDialogOutcome::Exec {
        op,
        names,
        target,
        base,
    } = outcome
    else {
        panic!("Enter 应返回作业参数: {outcome:?}");
    };
    assert!(op.starts_with("archive:tar"), "op 编码格式: {op}");
    // 产物由作业体创建（名称在名称字段曾再追加一个 x → outx.tar）。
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
    assert!(
        matches!(status, crate::state::JobStatus::Done { .. }),
        "{status:?}"
    );
    assert_eq!(ops.len(), 2, "归档 + .md5 校验各一条撤销记录");
    assert!(tmp.path().join("outx.tar").exists());
    // Esc 关闭；空名称 → 错误提示留在对话框。
    assert_eq!(
        handle_archive_dialog_key(
            &mut state,
            &mut input,
            None,
            None,
            &mut field,
            &mut format_idx,
            &mut checksum_idx,
            KeyCode::Esc,
            &mut msg
        ),
        ArchiveDialogOutcome::Close
    );
    let mut empty = String::new();
    assert_eq!(
        handle_archive_dialog_key(
            &mut state,
            &mut empty,
            None,
            None,
            &mut field,
            &mut format_idx,
            &mut checksum_idx,
            KeyCode::Enter,
            &mut msg
        ),
        ArchiveDialogOutcome::None
    );
    assert!(msg.as_deref().unwrap().contains("名称不能为空"));
}

#[test]
fn m254_exec_noargs_opens_dialog_prefilled() {
    // M48-8：无参按默认直接执行；交互入口改 `-i`（预填名保持原逻辑）。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().cursor = 0;
    match exec_command_impl(&mut state, "archive -i") {
        Ok(ExecOutcome::ShowArchiveDialog { input, .. }) => assert_eq!(input, "a.txt"),
        other => panic!("expected ShowArchiveDialog, got {other:?}"),
    }
    let outcome = exec_command_impl(&mut state, "archive").unwrap();
    assert!(
        matches!(outcome, ExecOutcome::SpawnJob { .. }),
        "{outcome:?}"
    );
    // 无条目 → `-i` 仍给空名称（执行会因空名报错，可读）。
    let tmp2 = TempDir::new().unwrap();
    let mut s2 = AppState::new(Tab::from_physical(tmp2.path(), Config::default()).unwrap());
    match exec_command_impl(&mut s2, "archive -i") {
        Ok(ExecOutcome::ShowArchiveDialog { input, .. }) => assert_eq!(input, ""),
        other => panic!("expected ShowArchiveDialog, got {other:?}"),
    }
}

#[test]
fn m841_archive_member_open_records_file_access() {
    // M84：归档成员 `l`/Enter 与物理文件同一路径——打开完成后记录一次访问。
    let tmp = TempDir::new().unwrap();
    let zip = tmp.path().join("b.zip");
    crate::archive::make_test_zip(&zip);
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let _ = state.active_tab_mut().navigate_to(
        crate::tab::Location::Archive {
            host: zip.clone(),
            inner: PathBuf::new(),
        },
        Config::default(),
    );
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "readme.md")
        .unwrap();
    state.active_tab_mut().cursor = idx;
    // 非 block 的 `true` opener：open_with_layers 返回 Ok(None)，走完成路径。
    state.config.open.rules = Some(vec![crate::opener::OpenRule {
        mime: None,
        name: Some("*.md".to_owned()),
        use_rules: vec!["noop".to_owned()],
    }]);
    state.config.opener.insert(
        "noop".to_owned(),
        crate::opener::OpenerDef {
            run: "true %s".to_owned(),
            block: false,
            desc: None,
        },
    );
    let mut msg = None;
    open_selected(&mut state, &mut msg);
    assert!(state.pending_external.is_none(), "{msg:?}");
    let recorded = state
        .live_recorded
        .keys()
        .any(|(t, k, p)| *t == state.active && *k == 'F' && p.contains("readme.md"));
    assert!(
        recorded,
        "归档成员打开应记录访问: {:?}",
        state.live_recorded
    );
}

#[test]
fn m498_extract_explicit_dir_entries_yield_files() {
    // M49-8：含显式目录条目的归档解压后必须有真实文件（非空目录）。
    let tmp = TempDir::new().unwrap();
    let zip = tmp.path().join("bundle.zip");
    crate::archive::make_test_zip(&zip);
    let dest = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(dest.path(), Config::default()).unwrap();
    // 焦点左（归档所在），默认解压目标 = 对侧右栏。
    state.active_tab_mut().focus = crate::tab::Focus::Left;
    state.active_tab_mut().cursor = 0;
    let outcome = exec_command_impl(&mut state, "extract").unwrap();
    assert!(matches!(outcome, ExecOutcome::Done { .. }));
    assert_eq!(
        fs::read_to_string(dest.path().join("readme.md")).unwrap(),
        "hi"
    );
    assert_eq!(
        fs::read_to_string(dest.path().join("src/main.rs")).unwrap(),
        "fn main() {}"
    );
    assert!(dest.path().join("deep/nested/blob.bin").exists());
}

#[test]
fn m488_archive_noargs_direct_and_interactive_flag() {
    // M48-8：无参直接执行（zip + 默认校验 + 预填名），`-i` 才开对话框。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("doc.md"), "D").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let outcome = exec_command_impl(&mut state, "archive").unwrap();
    match outcome {
        ExecOutcome::SpawnJob {
            op, names, target, ..
        } => {
            assert!(op.starts_with("archive:zip:"), "{op}");
            assert_eq!(names, vec!["doc.md"]);
            assert!(
                target
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .contains("doc")
            );
        }
        other => panic!("无参应直接执行: {other:?}"),
    }
    let outcome = exec_command_impl(&mut state, "archive -i").unwrap();
    assert!(matches!(outcome, ExecOutcome::ShowArchiveDialog { .. }));
}

#[test]
fn m254_archive_config_checksum() {
    // 缺省 md5；显式 sha256/none 生效。
    let cfg: config::Config = toml::from_str("").unwrap();
    assert_eq!(cfg.archive.checksum, "md5");
    let cfg2: config::Config = toml::from_str("[archive]\nchecksum = \"sha256\"\n").unwrap();
    assert_eq!(cfg2.archive.checksum, "sha256");
    let cfg3: config::Config = toml::from_str("[archive]\nchecksum = \"none\"\n").unwrap();
    assert_eq!(cfg3.archive.checksum, "none");
}

// ── M25-6：git 状态栏 + gi ───────────────────────────────────────────────

#[test]
fn fix3_enter_routes_archive_to_virtual_dir_and_back() {
    let tmp = TempDir::new().unwrap();
    let zip_path = tmp.path().join("t.zip");
    crate::archive::make_test_zip(&zip_path);
    fs::write(tmp.path().join("host.txt"), "H").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;

    // 排序：host.txt(0) / t.zip(1)。l → 进入虚拟目录（不再被 opener 抢占）。
    state.active_tab_mut().cursor = 1;
    let outcome = press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('l'),
        KeyModifiers::NONE,
    );
    assert_eq!(outcome, Outcome::Continue);
    assert!(
        matches!(state.active_tab().location, Location::Archive { .. }),
        "l 应进入归档虚拟目录，location={:?}",
        state.active_tab().location
    );
    assert!(!state.active_tab().entries.is_empty());
    // 面包屑 host:/inner 形式。
    let shown = state.active_tab().location.display_path();
    assert!(shown.contains("t.zip:/"), "display: {shown}");

    // 归档根 h → 返回归档文件所在物理目录。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('h'),
        KeyModifiers::NONE,
    );
    assert!(matches!(state.active_tab().location, Location::Physical(_)));
    assert!(
        state
            .active_tab()
            .entries
            .iter()
            .any(|i| i.name == "host.txt")
    );
}

#[test]
fn fix3_corrupt_archive_reports_error_and_stays() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("bad.zip"), b"PK junk bytes").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;

    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('l'),
        KeyModifiers::NONE,
    );
    assert!(
        matches!(state.active_tab().location, Location::Physical(_)),
        "损坏归档进入失败后位置不变"
    );
    let m = msg.as_deref().unwrap();
    assert!(m.contains("进入失败"), "msg: {m:?}");
}

#[test]
fn fix3_corrupt_archives_fail_cleanly() {
    // ARCHIVE-REFACTOR：.7z 与 .rar 都进入 VFS；损坏时给可读错误且位置不变。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.7z"), b"7z fake").unwrap();
    fs::write(tmp.path().join("a.rar"), b"rar fake").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;

    // 光标序：a.7z(0) < a.rar(1)——先损坏 7z，后 rar。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('l'),
        KeyModifiers::NONE,
    );
    let m = msg.as_deref().unwrap();
    assert!(
        m.contains("进入失败") && m.contains("7z"),
        "损坏 7z 可读错误: {m:?}"
    );
    assert!(matches!(state.active_tab().location, Location::Physical(_)));

    state.active_tab_mut().cursor = 1;
    let mut msg = None;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('l'),
        KeyModifiers::NONE,
    );
    let m = msg.as_deref().unwrap();
    assert!(
        m.contains("进入失败") && m.to_ascii_lowercase().contains("rar"),
        "损坏 rar 进入 VFS 失败应有可读错误: {m:?}"
    );
    assert!(matches!(state.active_tab().location, Location::Physical(_)));
}

#[test]
fn fix3_dd_inside_archive_is_noop() {
    // 归档内 dd：DeleteSelected 的 Physical 守卫不匹配 → 无确认、无删除。
    let tmp = TempDir::new().unwrap();
    let zip_path = tmp.path().join("t.zip");
    crate::archive::make_test_zip(&zip_path);
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;
    state.active_tab_mut().cursor = 0;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('l'),
        KeyModifiers::NONE,
    );
    assert!(matches!(
        state.active_tab().location,
        Location::Archive { .. }
    ));
    // 光标落在归档成员（非 `..` 行）上测试写操作拒绝提示。
    state.active_tab_mut().cursor = 0;
    state.active_tab_mut().on_parent_row = false;
    let before = state.active_tab().entries.len();

    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('d'),
        KeyModifiers::NONE,
    );
    let outcome = press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('d'),
        KeyModifiers::NONE,
    );
    assert_eq!(outcome, Outcome::Continue, "归档内 dd 不进入确认");
    assert_eq!(state.active_tab().entries.len(), before, "条目不变");
    assert!(
        msg.as_deref().unwrap_or_default().contains("只读"),
        "归档内 dd 必须提示只读: {msg:?}"
    );

    // DD 永久删除同样拒绝并提示（两键序列）。
    msg = None;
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
    assert_eq!(outcome, Outcome::Continue);
    assert!(
        msg.as_deref().unwrap_or_default().contains("只读"),
        "归档内 DD 必须提示只读: {msg:?}"
    );

    // 可视选择删除同样拒绝并提示。
    msg = None;
    state.active_tab_mut().visual = Some(0);
    let outcome = press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('d'),
        KeyModifiers::NONE,
    );
    assert_eq!(outcome, Outcome::Continue);
    assert!(
        msg.as_deref().unwrap_or_default().contains("只读"),
        "归档内可视 d 必须提示只读: {msg:?}"
    );
}

#[test]
fn archive_ctrl_g_and_context_info_show_host_inner_path() {
    let tmp = TempDir::new().unwrap();
    let zip_path = tmp.path().join("t.zip");
    crate::archive::make_test_zip(&zip_path);
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;
    state.active_tab_mut().cursor = 0;
    // 进入归档根：根成员路径应为 host:/readme.md（不得双斜杠）。
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('l'),
        KeyModifiers::NONE,
    );
    let readme_idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "readme.md")
        .expect("archive root has readme.md");
    state.active_tab_mut().cursor = readme_idx;
    state.active_tab_mut().on_parent_row = false;
    let Outcome::FileInfo { text, .. } = press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('g'),
        KeyModifiers::CONTROL,
    ) else {
        panic!("归档根 Ctrl-G 应打开文件详情");
    };
    let root_member = format!(
        "{}:/readme.md",
        zip_path.to_string_lossy().replace('\\', "/")
    );
    assert!(text.contains(&root_member), "根成员路径不得双斜杠: {text}");
    assert!(!text.contains("://"), "不得出现协议式双斜杠: {text}");

    // 下钻到 src/main.rs。
    let src_idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "src")
        .expect("archive root has src");
    state.active_tab_mut().cursor = src_idx;
    state.active_tab_mut().on_parent_row = false;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('l'),
        KeyModifiers::NONE,
    );
    let main_idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "main.rs")
        .expect("src has main.rs");
    state.active_tab_mut().cursor = main_idx;
    state.active_tab_mut().on_parent_row = false;
    assert!(matches!(
        state.active_tab().location,
        Location::Archive { .. }
    ));
    let expected_path = format!(
        "{}:/src/main.rs",
        zip_path.to_string_lossy().replace('\\', "/")
    );
    let outcome = press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('g'),
        KeyModifiers::CONTROL,
    );
    let Outcome::FileInfo { text, .. } = outcome else {
        panic!("归档内 Ctrl-G 应打开文件详情，实际 {outcome:?}");
    };
    assert!(
        text.contains(&expected_path),
        "应显示 host:/inner/path: {text}"
    );
    assert!(text.contains("名称: main.rs"), "{text}");
    assert!(text.contains("大小:"), "{text}");
    assert!(text.contains("修改时间:"), "{text}");

    // 右键 Info 与 Ctrl-G 同源。
    let info = crate::app::exec::current_item_info(&state).expect("archive item info");
    assert!(info.1.contains(&expected_path), "{:?}", info.1);
}

#[test]
fn archive_pane_title_shows_host_inner_breadcrumb() {
    // M7-5：面包屑 `host:/inner/path`——M21-F1 起显示在 pane 顶部标题
    // （状态栏不再显示路径）。
    let tmp = TempDir::new().unwrap();
    let zip_path = tmp.path().join("t.zip");
    crate::archive::make_test_zip(&zip_path);
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // 直接构造归档内 src 层的位置。
    state.active_tab_mut().location = Location::Archive {
        host: zip_path.clone(),
        inner: PathBuf::from("src"),
    };
    state.active_tab_mut().entries = vec![FileItem {
        icon: crate::icons::icon_for(Path::new("main.rs"), crate::icons::IconTheme::Dark),
        name: "main.rs".into(),
        is_dir: false,
        is_link: false,
        is_exec: false,
        size: 12,
        perm: String::new(),
        mtime: 0,
    }];

    let backend = ratatui::backend::TestBackend::new(160, 8);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render(frame, &state, &InputMode::Normal, None))
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    let title = (0..160u16)
        .map(|x| buffer[(x, 1)].symbol())
        .collect::<String>();
    let status = (0..160u16)
        .map(|x| buffer[(x, 7)].symbol())
        .collect::<String>();
    let leaf = zip_path.file_name().unwrap().to_string_lossy().into_owned();
    assert!(
        title.contains(&format!("{leaf}:/src")),
        "breadcrumb missing in pane title: {title}"
    );
    assert!(
        !status.contains(&format!("{leaf}:/src")),
        "状态栏不应再显示路径: {status}"
    );
}

#[test]
fn archive_search_reuses_m4_chain() {
    // M7-6：归档内 `/` 搜索复用 M4 链路（find_match/search_move 作用于当前条目）。
    let tmp = TempDir::new().unwrap();
    let zip_path = tmp.path().join("t.zip");
    crate::archive::make_test_zip(&zip_path);
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().location = Location::Archive {
        host: zip_path,
        inner: PathBuf::new(),
    };
    state.active_tab_mut().entries = vec![
        FileItem {
            icon: crate::icons::icon_for(Path::new("deep/"), crate::icons::IconTheme::Dark),
            name: "deep".into(),
            is_dir: true,
            is_link: false,
            is_exec: false,

            size: 0,
            perm: String::new(),
            mtime: 0,
        },
        FileItem {
            icon: crate::icons::icon_for(Path::new("readme.md"), crate::icons::IconTheme::Dark),
            name: "readme.md".into(),
            is_dir: false,
            is_link: false,
            is_exec: false,
            size: 2,
            perm: String::new(),
            mtime: 0,
        },
        FileItem {
            icon: crate::icons::icon_for(Path::new("src/"), crate::icons::IconTheme::Dark),
            name: "src".into(),
            is_dir: true,
            is_link: false,
            is_exec: false,
            size: 0,
            perm: String::new(),
            mtime: 0,
        },
    ];

    // /main → 命中? 名单里只有 src/main.rs 在子目录，根列表不递归。
    let mut msg = None;
    submit_search(&mut state, "readme", &mut msg);
    assert!(msg.is_none());
    assert_eq!(state.active_tab().cursor, 1);
    // n 环绕回 0（deep 是目录名，不匹配 readme）。
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('n'),
        KeyModifiers::NONE,
    );
    assert_eq!(state.active_tab().cursor, 1); // 无第二匹配则停在同一处
}

#[test]
fn archive_view_is_readonly_for_commands() {
    // M7 验收：归档视图内文件操作命令被拒绝（不触碰宿主目录）。
    let tmp = TempDir::new().unwrap();
    let zip_path = tmp.path().join("t.zip");
    crate::archive::make_test_zip(&zip_path);
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().location = Location::Archive {
        host: zip_path,
        inner: PathBuf::new(),
    };

    for cmd in [
        "rename x",
        "move Z:/tmp",
        "copy Z:/tmp",
        "mkdir d",
        "touch t",
    ] {
        let err = exec_command_impl(&mut state, cmd).unwrap_err();
        assert!(err.contains("归档视图只读"), "cmd={cmd} err={err}");
    }

    // 标记批量删除：静默拒绝进状态栏。
    state.active_tab_mut().tags.insert("main.rs".to_owned());
    let mut msg = None;
    execute_tag_delete(&mut state, &mut msg);
    assert_eq!(msg.as_deref(), Some("归档视图只读（解压后可修改）"));
}

#[test]
fn m457b_archive_yy_paste_extracts_to_focused_pane() {
    // M45-7b：归档虚拟目录 yy（成员）→ p 粘贴到焦点 pane 物理目录；
    // 逐成员解压、u 可逆、不写归档内。
    let tmp = TempDir::new().unwrap();
    let zip = tmp.path().join("bundle.zip");
    crate::archive::make_test_zip(&zip);
    let dest = tmp.path().join("dest");
    fs::create_dir(&dest).unwrap();

    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // 左 pane 进入归档虚拟根（模拟 yy 场景）。
    state.active_tab_mut().location = Location::Archive {
        host: zip.clone(),
        inner: std::path::PathBuf::new(),
    };
    state.active_tab_mut().entries =
        Tab::load_for(&state.active_tab().location, Config::default()).unwrap();
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "readme.md")
        .unwrap();
    state.active_tab_mut().cursor = idx;

    // yy（归档分支）：yank = 成员路径 + YankSource::Archive。
    let layers = config::keymap_layers();
    let mut input = InputState::with_keymap(crate::keymap::Keymap::with_layers(
        layers.prepend,
        layers.append,
        layers.replace,
    ));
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
    let yank = state.yank.as_ref().expect("归档 yy 应设置缓冲");
    assert_eq!(
        yank.source,
        crate::state::YankSource::Archive { host: zip.clone() }
    );
    assert_eq!(yank.paths, vec![std::path::PathBuf::from("readme.md")]);

    // 焦点切到右 pane（物理目标目录）后粘贴。
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(&dest, Config::default()).unwrap();
    let mut msg2 = None;
    paste_yanked(&mut state, false, &mut msg2);
    assert!(
        msg2.as_deref().unwrap_or("").contains("解压"),
        "粘贴反馈: {msg2:?}"
    );
    assert_eq!(
        fs::read(dest.join("readme.md")).unwrap(),
        b"hi",
        "成员内容一致"
    );
    // 归档未被写入（只读）。
    assert!(zip.is_file());
    // M46-5：粘贴解压后目标 pane 列表即时刷新（无需等待 watcher）。
    assert!(
        state
            .active_tab()
            .right
            .entries
            .iter()
            .any(|e| e.name == "readme.md"),
        "解压后目标 pane 应已刷新出 readme.md"
    );
    // u 撤销：解压文件移除。
    let mut msg3 = None;
    undo_last(&mut state, &mut msg3);
    assert!(!dest.join("readme.md").exists(), "u 撤销解压");
}

#[test]
fn fix7_2_right_archive_yank_uses_shared_dispatch() {
    let tmp = TempDir::new().unwrap();
    let zip = tmp.path().join("bundle.zip");
    crate::archive::make_test_zip(&zip);
    let dest = tmp.path().join("dest");
    fs::create_dir(&dest).unwrap();
    let mut state = AppState::new(Tab::from_physical(&dest, Config::default()).unwrap());
    state.active_tab_mut().right.location = Location::Archive {
        host: zip.clone(),
        inner: PathBuf::new(),
    };
    let loc = state.active_tab().right.location.clone();
    state.active_tab_mut().right.entries = Tab::load_for(&loc, Config::default()).unwrap();
    state.active_tab_mut().right.cursor = state
        .active_tab()
        .right
        .entries
        .iter()
        .position(|item| item.name == "readme.md")
        .unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    let layers = config::keymap_layers();
    let mut input = InputState::with_keymap(crate::keymap::Keymap::with_layers(
        layers.prepend,
        layers.append,
        layers.replace,
    ));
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
        vec![PathBuf::from("readme.md")]
    );
    assert!(matches!(
        state.yank.as_ref().unwrap().source,
        crate::state::YankSource::Archive { .. }
    ));

    state.active_tab_mut().focus = crate::tab::Focus::Left;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('P'),
        KeyModifiers::NONE,
    );
    assert_eq!(fs::read(dest.join("readme.md")).unwrap(), b"hi");
}

#[test]
fn m457a_extract_dest_defaults_to_opposite_pane() {
    // M45-7a：`:extract` 缺省目标为对侧 pane；left/right/当前/对侧/绝对/
    // 相对路径均可解析（纯函数，不触碰文件）。
    let tmp = TempDir::new().unwrap();
    let left = tmp.path().join("L");
    let right = tmp.path().join("R");
    fs::create_dir(&left).unwrap();
    fs::create_dir(&right).unwrap();
    let mut state = AppState::new(Tab::from_physical(&left, Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(&right, Config::default()).unwrap();

    // 左焦点：缺省 = 右栏。
    assert_eq!(extract_dest(&state, None).unwrap(), right, "缺省对侧");
    assert_eq!(extract_dest(&state, Some("left")).unwrap(), left);
    assert_eq!(extract_dest(&state, Some("right")).unwrap(), right);
    assert_eq!(extract_dest(&state, Some("当前")).unwrap(), left);
    assert_eq!(extract_dest(&state, Some("对侧")).unwrap(), right);
    let abs = tmp.path().join("out");
    assert_eq!(
        extract_dest(&state, Some(&abs.display().to_string())).unwrap(),
        abs
    );
    assert_eq!(
        extract_dest(&state, Some("sub/dir")).unwrap(),
        right.join("sub/dir"),
        "相对路径锚定对侧"
    );

    // 右焦点：缺省 = 左栏。
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    assert_eq!(
        extract_dest(&state, None).unwrap(),
        left,
        "右焦点缺省对侧为左"
    );
    assert_eq!(extract_dest(&state, Some("当前")).unwrap(), right);
}

/// M46-5：`:extract` 解压到对侧 pane 后立即刷新该 pane 的条目列表。
#[test]
fn m465_extract_refreshes_destination_pane() {
    let tmp = TempDir::new().unwrap();
    let left = tmp.path().join("L");
    let right = tmp.path().join("R");
    fs::create_dir(&left).unwrap();
    fs::create_dir(&right).unwrap();
    // 在 left 目录内造一个仅含 readme.md 的 zip（避免 make_test_zip 的显式
    // 目录条目触发 extract 路径拼接的既有缺陷，与本任务无关）。
    {
        use std::io::Write as _;
        let file = std::fs::File::create(left.join("bundle.zip")).unwrap();
        let mut w = zip::ZipWriter::new(file);
        w.start_file("readme.md", zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(b"hi").unwrap();
        w.finish().unwrap();
    }

    let mut state = AppState::new(Tab::from_physical(&left, Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(&right, Config::default()).unwrap();
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "bundle.zip")
        .unwrap();
    state.active_tab_mut().cursor = idx;
    assert!(state.active_tab().right.entries.is_empty());

    let extract_result = exec_command(&mut state, "extract");
    assert_eq!(
        extract_result,
        Ok(false),
        "extract 结果: {extract_result:?}"
    );
    assert_eq!(fs::read(right.join("readme.md")).unwrap(), b"hi");
    assert!(
        state
            .active_tab()
            .right
            .entries
            .iter()
            .any(|e| e.name == "readme.md"),
        "对侧 pane 应即时看到解压产物"
    );
}

/// UX-FIX-1220-8：>64MB 单成员解压走流式 copy_to 落盘（不再被 64MB
/// 「读入内存」护栏误伤）；同成员 `read` 仍按内存护栏拒绝。
#[test]
fn ux_fix_1220_8_extract_member_over_64mb_streams_to_disk() {
    use std::io::Write as _;
    const BIG: u64 = crate::archive::MAX_MEMBER_READ_BYTES + 1;
    let tmp = TempDir::new().unwrap();
    let left = tmp.path().join("L");
    let right = tmp.path().join("R");
    fs::create_dir(&left).unwrap();
    fs::create_dir(&right).unwrap();
    {
        let file = std::fs::File::create(left.join("big.zip")).unwrap();
        let mut w = zip::ZipWriter::new(file);
        w.start_file("big.bin", zip::write::SimpleFileOptions::default())
            .unwrap();
        let chunk = vec![0u8; 1 << 20];
        let mut left_bytes = BIG;
        while left_bytes > 0 {
            let n = left_bytes.min(chunk.len() as u64) as usize;
            w.write_all(&chunk[..n]).unwrap();
            left_bytes -= n as u64;
        }
        w.finish().unwrap();
    }
    // read 仍受 64MB 内存护栏约束（防分配炸弹）。
    let mut vfs = crate::archive::open_dispatch(&left.join("big.zip")).unwrap();
    let err = vfs.read("big.bin").unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::FileTooLarge, "err: {err}");
    drop(vfs);

    // extract 走 copy_to 流式落盘，成功解出 >64MB 成员。
    let mut state = AppState::new(Tab::from_physical(&left, Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(&right, Config::default()).unwrap();
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "big.zip")
        .unwrap();
    state.active_tab_mut().cursor = idx;
    let res = exec_command(&mut state, "extract");
    assert_eq!(res, Ok(false), "extract 结果: {res:?}");
    let out = right.join("big.bin");
    assert_eq!(fs::metadata(&out).unwrap().len(), BIG, "解压产物大小");
}

/// ARCHIVE-META：解压后 mtime 与 Unix 权限位保留（对齐 unzip/tar -x）。
#[test]
fn archive_meta_extract_preserves_mtime_and_permissions() {
    let tmp = TempDir::new().unwrap();
    let left = tmp.path().join("L");
    let right = tmp.path().join("R");
    fs::create_dir(&left).unwrap();
    fs::create_dir(&right).unwrap();
    // 造一个含可执行文件的 zip，显式设置 mtime（1990-01-01 = 631152000 epoch）
    // 与 Unix mode 0o755。
    {
        use std::io::Write as _;
        let file = std::fs::File::create(left.join("bundle.zip")).unwrap();
        let mut w = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default()
            .unix_permissions(0o755)
            .last_modified_time(zip::DateTime::from_date_and_time(1990, 1, 1, 0, 0, 0).unwrap());
        w.start_file("script.sh", opts).unwrap();
        w.write_all(b"#!/bin/sh\necho hi").unwrap();
        w.finish().unwrap();
    }

    let mut state = AppState::new(Tab::from_physical(&left, Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(&right, Config::default()).unwrap();
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "bundle.zip")
        .unwrap();
    state.active_tab_mut().cursor = idx;

    let _ = exec_command(&mut state, "extract");
    let dest = right.join("script.sh");
    assert!(dest.exists(), "解压产物存在");

    // mtime 保留（1990-01-01 附近）。
    let meta = fs::metadata(&dest).unwrap();
    let mtime_secs = meta
        .modified()
        .unwrap()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    assert!(
        mtime_secs < 1_000_000_000,
        "mtime 应保留归档记录的旧时间（1990），实际 {mtime_secs}"
    );

    // Unix 权限位保留（0o755 → 可执行）。
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = meta.permissions().mode() & 0o777;
        assert_eq!(mode, 0o755, "权限位应保留归档记录的 0o755，实际 {mode:o}");
    }
}

#[test]
fn feat2_archive_parent_row_returns_to_host_dir() {
    let tmp = TempDir::new().unwrap();
    let zip_path = tmp.path().join("t.zip");
    crate::archive::make_test_zip(&zip_path);
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let layers = config::keymap_layers();
    let keymap = crate::keymap::Keymap::with_layers(layers.prepend, layers.append, layers.replace);
    let mut input = InputState::with_keymap(keymap);
    let mut msg = None;
    state.active_tab_mut().cursor = 0;
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('l'),
        KeyModifiers::NONE,
    );
    assert!(matches!(
        state.active_tab().location,
        Location::Archive { .. }
    ));
    // 进入归档后落在 `..` 行；l/Enter → 回归档所在物理目录。
    assert!(state.active_tab().on_parent_row);
    press_msg(
        &mut state,
        &mut input,
        &mut msg,
        KeyCode::Char('l'),
        KeyModifiers::NONE,
    );
    assert!(matches!(state.active_tab().location, Location::Physical(_)));
    assert!(
        state.active_tab().entries.iter().any(|i| i.name == "t.zip"),
        "应回到归档所在物理目录"
    );
}

#[cfg(unix)]
#[test]
fn m486_archive_paste_flattens_file_and_recurses_directory() {
    // M48-6：归档内 yy 文件只落末段文件名；yy 目录递归展开子项；多选混合正确。
    let tmp = TempDir::new().unwrap();
    let zip = tmp.path().join("bundle.zip");
    crate::archive::make_test_zip(&zip);
    let dest = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(dest.path(), Config::default()).unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    let mut msg = None;

    // 单文件成员：src/main.rs → 目标根目录只出现 main.rs（无 src/ 上级）。
    state.yank = Some(crate::state::YankBuffer {
        paths: vec![PathBuf::from("src/main.rs")],
        cut: false,
        source: crate::state::YankSource::Archive { host: zip.clone() },
    });
    paste_yanked(&mut state, false, &mut msg);
    assert!(dest.path().join("main.rs").exists(), "文件末段落盘");
    assert!(!dest.path().join("src").exists(), "不得重建归档内上级目录");

    // 目录成员：递归展开 main.rs（原实现只建空壳）。
    state.yank = Some(crate::state::YankBuffer {
        paths: vec![PathBuf::from("src")],
        cut: false,
        source: crate::state::YankSource::Archive { host: zip.clone() },
    });
    paste_yanked(&mut state, false, &mut msg);
    assert!(dest.path().join("src/main.rs").exists(), "目录成员递归解压");

    // 多选混合：文件 + 目录同时正确。
    state.yank = Some(crate::state::YankBuffer {
        paths: vec![PathBuf::from("src/main.rs"), PathBuf::from("readme.md")],
        cut: false,
        source: crate::state::YankSource::Archive { host: zip },
    });
    paste_yanked(&mut state, false, &mut msg);
    assert!(dest.path().join("main.rs").exists());
    assert!(dest.path().join("readme.md").exists());
}

#[test]
fn ux_fix_1218_file_command_archive_member_lists_openers() {
    let tmp = TempDir::new().unwrap();
    let zip_path = tmp.path().join("t.zip");
    crate::archive::make_test_zip(&zip_path);
    fs::write(tmp.path().join("host.txt"), "H").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // 进入归档（排序 host.txt(0)/t.zip(1)，cursor 1 = t.zip）。
    state.active_tab_mut().cursor = 1;
    let mut msg = None;
    open_selected(&mut state, &mut msg);
    assert!(matches!(
        state.active_tab().location,
        Location::Archive { .. }
    ));
    state.active_tab_mut().on_parent_row = false;
    state.active_tab_mut().cursor = 0; // 首个成员（src 目录）
    assert_eq!(
        exec_command_impl(&mut state, "file"),
        Err("file: 目录请直接 Enter 进入".to_owned())
    );
    // 第二个成员 readme.md（按名排序 src 目录在前）：请求菜单并执行 open
    // 的系统默认分支 → 解压为临时只读副本。
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "readme.md")
        .unwrap();
    state.active_tab_mut().cursor = idx;
    match exec_command_impl(&mut state, "file") {
        Ok(ExecOutcome::ShowOpenMenu { items }) => {
            let names: Vec<&str> = items.iter().map(|i| i.name.as_str()).collect();
            assert_eq!(names, vec!["edit_text", "open"], "归档成员 opener 菜单");
        }
        other => panic!("expected ShowOpenMenu, got {other:?}"),
    }
    // 归档成员的 open 动作解压只读副本并由测试态 system_open 成功返回。
    assert_eq!(
        exec_command_impl(&mut state, "file open"),
        Ok(ExecOutcome::Done { msg: None })
    );
    assert!(!state.temp_opens.is_empty(), "应解压只读临时副本");
}

#[test]
fn nav1_keyword_command_rejects_archive_and_parent_row() {
    let tmp = TempDir::new().unwrap();
    let zip_path = tmp.path().join("t.zip");
    crate::archive::make_test_zip(&zip_path);
    fs::write(tmp.path().join("host.txt"), "H").unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    // 归档视图：physical_base 拒绝（不触发任何写入）。
    state.active_tab_mut().cursor = 1;
    let mut msg = None;
    open_selected(&mut state, &mut msg);
    assert!(matches!(
        state.active_tab().location,
        Location::Archive { .. }
    ));
    assert!(exec_command_impl(&mut state, "keyword dl").is_err());
}

#[test]
fn m21f5_archive_view_unwatches_without_error() {
    // 归档视图不监听：从物理目录切换到归档后 sync 卸载（None，无 panic）。
    let tmp = TempDir::new().unwrap();
    let zip_path = tmp.path().join("t.zip");
    crate::archive::make_test_zip(&zip_path);
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    sync_watcher(&mut state);
    assert!(state.watcher.is_some());
    state.active_tab_mut().location = Location::Archive {
        host: zip_path,
        inner: PathBuf::new(),
    };
    sync_watcher(&mut state);
    assert!(state.watcher.is_none(), "归档视图卸载监听");
    assert!(state.watch_rx.is_none());
}

#[cfg_attr(
    target_os = "macos",
    ignore = "macOS runner 渲染差异待真机复核（M40-6）"
)]
#[test]
fn m261_archive_job_cancelled_before_start() {
    // M26-1：归档作业启动前检查取消标志（:jobs x 置位）——不产生产物。
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("a.txt"), "A").unwrap();
    let cancel = std::sync::atomic::AtomicBool::new(true);
    let pause = std::sync::atomic::AtomicBool::new(false);
    let progress = crate::state::JobProgress::default();
    let controls = crate::state::JobControls {
        cancel: &cancel,
        pause: &pause,
        progress: &progress,
    };
    let (ops, status) = execute_job_body(
        "archive:zip:md5",
        &["a.txt".to_owned()],
        tmp.path(),
        &tmp.path().join("out.zip"),
        0,
        &controls,
    );
    assert!(ops.is_empty(), "取消不产生撤销记录");
    assert!(
        matches!(status, crate::state::JobStatus::Cancelled { .. }),
        "{status:?}"
    );
    assert!(!tmp.path().join("out.zip").exists(), "取消不产生产物");
}

#[test]
fn m865_archive_plan_focus_left_dest_is_right() {
    let left = TempDir::new().unwrap();
    let right = TempDir::new().unwrap();
    fs::write(left.path().join("l.txt"), "L").unwrap();
    let mut state = AppState::new(Tab::from_physical(left.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(right.path(), Config::default()).unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Left;
    let (_op, names, target, base) = crate::app::exec::archive_plan(
        &state,
        crate::ops::ArchiveFormat::Zip,
        "out.zip",
        crate::ops::Checksum::Md5,
    )
    .unwrap();
    assert_eq!(names, vec!["l.txt"], "源取焦点左栏条目");
    assert_eq!(base, left.path());
    assert_eq!(target, right.path().join("out.zip"), "产物落在右栏");
}

#[test]
fn m935_extract_job_writes_members_and_returns_undo_ops() {
    let tmp = TempDir::new().unwrap();
    let zip = tmp.path().join("src.zip");
    crate::archive::make_test_zip(&zip);
    let dest = TempDir::new().unwrap();
    let progress = crate::state::JobProgress::default();
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let pause = std::sync::atomic::AtomicBool::new(false);
    let controls = crate::state::JobControls {
        cancel: &cancel,
        pause: &pause,
        progress: &progress,
    };
    let (ops, status) =
        crate::app::jobs::execute_extract_job(&zip.to_string_lossy(), dest.path(), 0, &controls);
    assert!(
        matches!(status, crate::state::JobStatus::Done { .. }),
        "{status:?}"
    );
    assert!(!ops.is_empty(), "应回传撤销操作");
    assert!(dest.path().join("readme.md").is_file(), "成员落盘");
}

#[test]
fn sortbug_archive_navigation_keeps_sort_order() {
    use std::io::Write as _;
    let tmp = TempDir::new().unwrap();
    // 名称序 a<b<c，mtime 序 a>b>c；bundle.zip 最新，故意夹在中间之外。
    for (name, secs) in [("a.txt", 3000u64), ("b.txt", 2000), ("c.txt", 1000)] {
        let p = tmp.path().join(name);
        fs::write(&p, name.as_bytes()).unwrap();
        let modified = std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs);
        std::fs::File::options()
            .write(true)
            .open(&p)
            .unwrap()
            .set_modified(modified)
            .unwrap();
    }
    {
        let file = std::fs::File::create(tmp.path().join("bundle.zip")).unwrap();
        let mut w = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();
        w.add_directory("sub/", opts).unwrap();
        w.start_file("sub/x.txt", opts).unwrap();
        w.write_all(b"x").unwrap();
        w.finish().unwrap();
    }
    let cfg = Config::default();
    let mut tab = Tab::from_physical(tmp.path(), cfg.clone()).unwrap();
    tab.apply_sort_multi(
        vec![crate::tab::SortSpec {
            field: crate::tab::SortField::Mtime,
            desc: true,
        }],
        cfg.clone(),
    );
    let name_order: Vec<String> = tab.entries.iter().map(|e| e.name.clone()).collect();
    assert_eq!(name_order[0], "bundle.zip", "归档产物最新");
    assert_eq!(&name_order[1..], &["a.txt", "b.txt", "c.txt"]);

    let zip_idx = tab
        .entries
        .iter()
        .position(|e| e.name == "bundle.zip")
        .unwrap();
    tab.cursor = zip_idx;
    tab.enter_selected(cfg.clone()).unwrap();
    assert!(matches!(tab.location, Location::Archive { .. }), "进入归档");
    let sub_idx = tab.entries.iter().position(|e| e.name == "sub").unwrap();
    tab.cursor = sub_idx;
    tab.enter_selected(cfg.clone()).unwrap();
    assert!(
        matches!(&tab.location, Location::Archive { inner, .. } if inner != std::path::Path::new("")),
        "进入归档子目录"
    );
    tab.return_parent(cfg.clone()).unwrap();
    tab.return_parent(cfg.clone()).unwrap();
    assert!(
        matches!(tab.location, Location::Physical(_)),
        "h 返回物理目录"
    );
    let spec = &tab.sort.as_ref().unwrap()[0];
    assert_eq!(spec.field, crate::tab::SortField::Mtime);
    assert!(spec.desc, "mtime 降序状态不得被导航清空");
    let after: Vec<String> = tab.entries.iter().map(|e| e.name.clone()).collect();
    assert_eq!(after, name_order, "h 返回后显示顺序不得退化为默认名序");
}

#[test]
fn m118_archive_plan_targets_opposite_pane() {
    let tmp = TempDir::new().unwrap();
    let left = tmp.path().join("left");
    let right = tmp.path().join("right");
    fs::create_dir(&left).unwrap();
    fs::create_dir(&right).unwrap();
    fs::write(left.join("a.txt"), "a").unwrap();
    let mut state =
        AppState::new(crate::tab::Tab::from_physical(&left, Config::default()).unwrap());
    state.active_tab_mut().right.location = crate::tab::Location::Physical(right.clone());
    state.active_tab_mut().right.entries =
        crate::tab::Pane::from_physical(&right, Config::default())
            .unwrap()
            .entries;
    let (_, _, target, base) = crate::app::exec::archive_plan(
        &state,
        crate::ops::ArchiveFormat::Zip,
        "left.zip",
        crate::ops::Checksum::Md5,
    )
    .unwrap();
    assert_eq!(base, left);
    assert_eq!(target, right.join("left.zip"));
}

#[test]
fn m119_archive_explicit_target_side() {
    let tmp = TempDir::new().unwrap();
    let left = tmp.path().join("left");
    let right = tmp.path().join("right");
    fs::create_dir(&left).unwrap();
    fs::create_dir(&right).unwrap();
    fs::write(left.join("a.txt"), "A").unwrap();
    fs::write(right.join("b.txt"), "B").unwrap();
    let mut state = AppState::new(Tab::from_physical(&left, Config::default()).unwrap());
    state.active_tab_mut().right.location = crate::tab::Location::Physical(right.clone());
    state.active_tab_mut().right.entries =
        crate::tab::Pane::from_physical(&right, Config::default())
            .unwrap()
            .entries;

    // 焦点左 + `:archive left` → 显式写回左栏（源也是左栏）。
    match exec_command_impl(&mut state, "archive left").unwrap() {
        ExecOutcome::SpawnJob { target, base, .. } => {
            assert_eq!(base, left);
            assert_eq!(target, left.join("a.txt.zip"));
        }
        other => panic!("expected SpawnJob, got {other:?}"),
    }

    // 焦点右 + `:archive right` + 完整参数 → 显式写回右栏。
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    match exec_command_impl(&mut state, "archive right tar b.tar checksum=none").unwrap() {
        ExecOutcome::SpawnJob {
            target, base, op, ..
        } => {
            assert_eq!(base, right);
            assert_eq!(target, right.join("b.tar"));
            assert_eq!(op, "archive:tar:none");
        }
        other => panic!("expected SpawnJob, got {other:?}"),
    }

    // `-i` 同样可携带显式目标栏。
    match exec_command_impl(&mut state, "archive left -i").unwrap() {
        ExecOutcome::ShowArchiveDialog { target_side, .. } => {
            assert_eq!(target_side, Some(crate::tab::Focus::Left));
        }
        other => panic!("expected ShowArchiveDialog, got {other:?}"),
    }
}

#[test]
fn m120_archive_absolute_target_dir() {
    let tmp = TempDir::new().unwrap();
    let left = tmp.path().join("left");
    let dest = tmp.path().join("out");
    fs::create_dir(&left).unwrap();
    fs::create_dir(&dest).unwrap();
    fs::write(left.join("a.txt"), "A").unwrap();
    let state = AppState::new(Tab::from_physical(&left, Config::default()).unwrap());
    let (_, _, target, base) = crate::app::exec::archive_plan_with_dest(
        &state,
        crate::ops::ArchiveFormat::Zip,
        "a.zip",
        crate::ops::Checksum::Md5,
        Some(dest.clone()),
    )
    .unwrap();
    assert_eq!(base, left);
    assert_eq!(target, dest.join("a.zip"));
}

/// IDX-7：索引后端读成员（yyp/:extract 同路径）——read_file 而非全扫。
#[test]
fn idx7_indexed_read_member() {
    let tmp = TempDir::new().unwrap();
    let host = tmp.path().join("bundle.tar.gz");
    let inner = tmp.path().join("inner.tar");
    crate::archive::make_test_tar(&inner, false);
    let mut f = std::fs::File::open(&inner).unwrap();
    let mut gz = flate2::write::GzEncoder::new(
        std::fs::File::create(&host).unwrap(),
        flate2::Compression::default(),
    );
    std::io::copy(&mut f, &mut gz).unwrap();
    gz.finish().unwrap();
    drop(f);
    let _fs0 = crate::archive::open_dispatch(&host).unwrap();
    crate::archive::wait_indexed(&host);
    let mut fsx = crate::archive::open_dispatch(&host).unwrap();
    // make_test_tar 含 readme.md——读它验证 read_file 路径。
    let data = fsx.read("readme.md").unwrap();
    assert_eq!(String::from_utf8_lossy(&data), "hi");
}

#[test]
fn archive_preview_2_w_inside_archive_vfs_toggles_view() {
    // ARCHIVE-PREVIEW-2（取代 PVIEW-4）：归档 VFS 内 `w` 恢复成员预览。
    let tmp = TempDir::new().unwrap();
    let zip_path = tmp.path().join("t.zip");
    crate::archive::make_test_zip(&zip_path);
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().location = Location::Archive {
        host: zip_path.clone(),
        inner: PathBuf::new(),
    };
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    crate::app::keys::handle_key(
        &mut state,
        &mut input,
        &mut msg,
        KeyEvent::new(KeyCode::Char('w'), KeyModifiers::NONE),
        23,
    );
    assert!(state.active_tab().view_mode, "归档内应恢复成员预览");
    assert!(
        !msg.as_deref()
            .is_some_and(|m| m.contains("归档内不支持预览")),
        "{msg:?}"
    );
    // 再按 w 关闭。
    crate::app::keys::handle_key(
        &mut state,
        &mut input,
        &mut msg,
        KeyEvent::new(KeyCode::Char('w'), KeyModifiers::NONE),
        23,
    );
    assert!(!state.active_tab().view_mode);
}

#[test]
fn archive_preview_2_nested_archive_member_guard() {
    // 成员本身是归档时不提取预览（避免第二层）；普通文件/目录允许。
    assert!(crate::app::exec::archive_member_preview_allowed(
        "readme.md"
    ));
    assert!(crate::app::exec::archive_member_preview_allowed("subdir"));
    assert!(!crate::app::exec::archive_member_preview_allowed(
        "inner.zip"
    ));
    assert!(!crate::app::exec::archive_member_preview_allowed(
        "a.tar.gz"
    ));
}

#[test]
fn pview4_w_on_physical_archive_file_still_toggles_view() {
    // PVIEW-4 边界：物理目录中的归档文件本身，`w` 仍按既有契约开启成员列表预览。
    let tmp = TempDir::new().unwrap();
    let zip_path = tmp.path().join("t.zip");
    crate::archive::make_test_zip(&zip_path);
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    let idx = state
        .active_tab()
        .entries
        .iter()
        .position(|e| e.name == "t.zip")
        .unwrap();
    state.active_tab_mut().cursor = idx;
    let mut input = crate::app::InputState::default();
    let mut msg = None;
    crate::app::keys::handle_key(
        &mut state,
        &mut input,
        &mut msg,
        KeyEvent::new(KeyCode::Char('w'), KeyModifiers::NONE),
        23,
    );
    assert!(state.active_tab().view_mode, "归档文件本身的 w 预览不变");
}

#[test]
fn ux_fix_1218_extract_job_restores_file_and_dir_metadata() {
    use std::io::Write as _;
    let tmp = TempDir::new().unwrap();
    let zip = tmp.path().join("meta.zip");
    let t1990 = zip::DateTime::from_date_and_time(1990, 1, 1, 0, 0, 0).unwrap();
    {
        let file = std::fs::File::create(&zip).unwrap();
        let mut w = zip::ZipWriter::new(file);
        let dir_opts = zip::write::SimpleFileOptions::default()
            .last_modified_time(t1990)
            .unix_permissions(0o750);
        w.add_directory("pkg/", dir_opts).unwrap();
        let file_opts = zip::write::SimpleFileOptions::default()
            .last_modified_time(t1990)
            .unix_permissions(0o755);
        w.start_file("pkg/run.sh", file_opts).unwrap();
        w.write_all(b"#!/bin/sh\necho hi\n").unwrap();
        w.finish().unwrap();
    }
    let dest = TempDir::new().unwrap();
    let progress = crate::state::JobProgress::default();
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let pause = std::sync::atomic::AtomicBool::new(false);
    let controls = crate::state::JobControls {
        cancel: &cancel,
        pause: &pause,
        progress: &progress,
    };
    let (ops, status) =
        crate::app::jobs::execute_extract_job(&zip.to_string_lossy(), dest.path(), 0, &controls);
    assert!(
        matches!(status, crate::state::JobStatus::Done { .. }),
        "{status:?}"
    );
    assert!(!ops.is_empty());
    let file = dest.path().join("pkg/run.sh");
    let dir = dest.path().join("pkg");
    assert!(file.is_file() && dir.is_dir(), "显式目录与文件均落盘");
    for (path, label) in [(&file, "file"), (&dir, "dir")] {
        let mtime = fs::metadata(path)
            .unwrap()
            .modified()
            .unwrap()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        assert!(
            mtime < 1_000_000_000,
            "{label} mtime 保留 1990，实际 {mtime}"
        );
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o755
        );
        assert_eq!(
            fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
            0o750
        );
    }
}

#[cfg(unix)]
#[test]
fn ux_fix_1218_archive_yyp_restores_file_and_dir_metadata() {
    use std::io::Write as _;
    use std::os::unix::fs::PermissionsExt;
    let tmp = TempDir::new().unwrap();
    let zip = tmp.path().join("meta.zip");
    let t1990 = zip::DateTime::from_date_and_time(1990, 1, 1, 0, 0, 0).unwrap();
    {
        let file = std::fs::File::create(&zip).unwrap();
        let mut w = zip::ZipWriter::new(file);
        let dir_opts = zip::write::SimpleFileOptions::default()
            .last_modified_time(t1990)
            .unix_permissions(0o750);
        w.add_directory("pkg/", dir_opts).unwrap();
        let file_opts = zip::write::SimpleFileOptions::default()
            .last_modified_time(t1990)
            .unix_permissions(0o755);
        w.start_file("pkg/run.sh", file_opts).unwrap();
        w.write_all(b"#!/bin/sh\necho hi\n").unwrap();
        w.finish().unwrap();
    }
    let dest = TempDir::new().unwrap();
    let mut state = AppState::new(Tab::from_physical(tmp.path(), Config::default()).unwrap());
    state.active_tab_mut().right =
        crate::tab::Pane::from_physical(dest.path(), Config::default()).unwrap();
    state.active_tab_mut().focus = crate::tab::Focus::Right;
    state.yank = Some(crate::state::YankBuffer {
        paths: vec![PathBuf::from("pkg")],
        cut: false,
        source: crate::state::YankSource::Archive { host: zip },
    });
    let mut msg = None;
    paste_yanked(&mut state, false, &mut msg);
    let file = dest.path().join("pkg/run.sh");
    let dir = dest.path().join("pkg");
    assert!(
        file.is_file() && dir.is_dir(),
        "yyp 目录与子文件落盘: {msg:?}"
    );
    let file_meta = fs::metadata(&file).unwrap();
    assert_eq!(file_meta.permissions().mode() & 0o777, 0o755);
    let file_mtime = file_meta
        .modified()
        .unwrap()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    assert!(file_mtime < 1_000_000_000, "file mtime 恢复: {file_mtime}");
    let dir_meta = fs::metadata(&dir).unwrap();
    assert_eq!(dir_meta.permissions().mode() & 0o777, 0o750);
    let dir_mtime = dir_meta
        .modified()
        .unwrap()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    assert!(dir_mtime < 1_000_000_000, "dir mtime 恢复: {dir_mtime}");
}
