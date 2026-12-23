# STATE — 当前状态

> 本文件是中断恢复的锚点：只回答“现在跑到哪、下一步是什么”。需求定义见 [SPEC.md](SPEC.md)，任务清单见 [TASKS.md](TASKS.md)，决策理由见 [NOTES.md](NOTES.md)，评估结论见 [REVIEW.md](REVIEW.md)。历史批次详情见 TASKS / NOTES 与 git log，本文件不累积流水账。

- **更新时间**：2026-12-23（DOCKER-UI-2-3 容器内文本打开走 opener（1/3，1/2 待做）；AP-6 归档成员预览去重/图标修复；PERF-FREC-PREVIEW-1 deferred；NUM-JUMP 3/3（NJ-M 用户复验通过）；ZOOM-FIX 追加修复（默认计数不显示 `1g`、LiveFind `dd` 确认、查看区 Clear）；ZOOM-FIX 2/2（ZM-M 人工 deferred）；PENDING-KEYS 2/2（PK-M 用户复验通过、PK-3 超时清显示人工 deferred）；AP-5 等待占位修复；SORT-RESTORE 1/1；ARCHIVE-RIGHT 3/3（AR-M 用户复验通过、AR-M2 排队文案人工 deferred）；DEB-LIMIT 1/1（DEB-M 用户真实终端复验通过）；ARCHIVE-META-2 6/6（用户真实终端复验通过）；RCLICK-UX 2/2、HELP-UX/HELP-VIM 的 HX-M/HV-M 用户复验通过；未发版）
- **完成口径**：任务列表清空指 `docs/TASKS.md` 中所有任务全部勾选或明确 `deferred`（AGENTS §3 停止条件 4）；此时输出收尾报告并停止，不自动 bump/tag/Release/publish（SPEC REL-8）；不得写「全部完成」而仍有未决任务。
- **当前阶段**：**DOCKER-UI-2（2026-12-23 用户实测）1/3 完成（DOCKER-UI-2-1/2 待做：容器列表改焦点栏、容器内预览）；AP-6（2026-12-23 用户实测）完成；PERF-FREC-PREVIEW-1 deferred（需采样）；NUM-JUMP（2026-12-23 用户实测）3/3 完成（NJ-M 用户复验通过）；ZOOM-FIX（2026-12-23 用户实测）2/2 完成（ZM-M 人工 deferred）；PENDING-KEYS（2026-12-23 用户请求）2/2 完成（PK-M 用户复验通过；PK-3 超时清显示人工 deferred）；AP-5（2026-12-23 用户实测）完成（ARCHIVE-PREVIEW-2 4/4）；SORT-RESTORE（2026-12-23 用户实测）1/1 完成；ARCHIVE-RIGHT（2026-12-22 用户实测）3/3 完成（AR-M 用户复验通过；AR-M2 排队文案人工 deferred）；DEB-LIMIT（2026-12-23 用户实测）1/1 完成（DEB-M 用户复验通过）；ARCHIVE-META-2（2026-12-22 用户实测）6/6 完成（用户真实终端复验通过）；RCLICK-UX 2/2（RCK-M/RCK-M2 用户复验通过）；ARCHIVE-PREVIEW-2（2026-12-21 用户决策 A）3/3 完成；POPUP-UX（2026-12-21 用户确认）4/4 完成；RECENT（2026-12-21 审计补登记）4/4 完成；DOCKER-AUDIT 2/2 完成；DOCKER-VFS（2026-12-21 用户蒸馏）7/7 完成；HELP-VIM 4/4 完成；HELP-UX 5/5 完成；UX-FIX-1222 7/7 完成；此前批次未发版**。M0–M126 及后续维护批次均已完成关闭；**v1.6.0 已发布（GitHub Release + crates.io 1.6.0，2026-11-28）**。L0 实测 1238 lib + 14 CLI，声明 1244 单测（`doc_metrics.py` 口径，含平台条件测试）。
- **已完成**：最近完成 DOCKER-UI-2-3（容器内文本文件走 opener 分层，默认 vim）与 AP-6（归档成员预览去重、单斜杠、目录图标）与 NUM-JUMP 3/3（NG 视口 sticky、frecency 计数跳转与 gg 卡住、查看器行号跳转）与 ZOOM-FIX 2/2（待决键全局显示；zM 最大化覆盖主区并重渲染）与 PENDING-KEYS 2/2（多键前缀在状态栏右段显示 `3d`/`g`/`f`；超时后强制重绘移除前缀）与 AP-5（归档成员预览等待占位改为「预览准备中…」，不再误报不支持）与 SORT-RESTORE 1/1（`lazy_attrs` 下右栏 size/mtime 排序先补齐元数据）与 ARCHIVE-RIGHT 3/3（右栏归档索引进度与成员刷新、poll 双栏、`Pane::reload_current`、preindex 焦点栏、右栏 `..` 行进进度、排队位置 `index/total`）与 DEB-LIMIT 1/1（移除 .deb 256MB 固定上限），以及 ARCHIVE-META-2 6/6（用户复验通过）；此前已关闭批次 RCLICK-UX 2/2（右键先聚焦命中栏与条目、右栏菜单入口、菜单动作按焦点栏取源、菜单锚定指针并钳制、撤销后双 pane 立即刷新、Copy/Move 后聚焦目标条目）；此前 ARCHIVE-META-2 1/4、ARCHIVE-PREVIEW-2 3/3、POPUP-UX 4/4、RECENT 4/4、DOCKER-AUDIT 2/2、DOCKER-VFS 7/7、HELP-VIM 4/4、HELP-UX 5/5、UX-FIX-1222 7/7；更早批次见 TASKS / NOTES / git log。
- **当前任务**：DOCKER-UI-2-1（`:docker` 容器列表改焦点栏列表；随后 DOCKER-UI-2-2 容器内预览）——本会话预算不足，已登记待续。
- **下一步**：1) 无待执行任务；人工 deferred 项见下节，可随时补验后勾选（Docker D-M、RECENT RC-M、归档预览 AP-M、ZOOM-FIX ZM-M、PERF-FREC-PREVIEW PR-2）；2) 发版仅在用户明确指令下按 PLAN §4 执行（须先写 Release 摘要 `docs/release-notes/v<x.y.z>.md`，缺摘要时 release job 失败）。
- **阻塞项**：无。人工 deferred 项不阻塞自动续轮（见下节）。
- **预算**：控制原则见 AGENTS §3（一轮一任务、只注入相关 SPEC 片段、同一任务 3 轮不过验收即 deferred、预算不足时按 MDO 落地并暂停）。
- **最近 L1 CI**：未核对（本轮 push 后由 GitHub Actions 异步运行；上一条 run `50795699566`（`3c45d48`）结论未核对；仅保留最近一条）。
- **L0 本地门禁**：`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo build`、`cargo test -- --test-threads=1`（1238 lib + 14 CLI 串行）、`python3 scripts/harness_check.py .`、`--version` / `--help` 全部通过（AP-6 提交前；本机 rustc 偶发 SIGSEGV/ICE，重试通过）。

## 人工 deferred（不阻塞，可随时补验）

- 最近批次：PERF-FREC-PREVIEW PR-2（反复重载调用栈采样，待复现日志）、UX-FIX-1222-7 Ctrl-O/W 等修复（ACCEPTANCE 354 行 2026-12-21 用户复验通过）、UX-FIX-1218 视觉/交互、FIX-21-M（foot+tmux HiDPI 图片）、PIMG-3（重启新 debug 二进制加载耗时）、IMGUX / IMGUX-FIX / IMGUX-FIX2/3/4 图片网格与翻页观感、PREVIEW-FIX / PP-8 / PP-8-S2 真实终端与 214MB PDF 视觉、SCROLL-FIX、FRE-INTEG / FI-6、FPUI-6 等。
- 长期项（TASKS 仍 deferred 5 项）：M91-6（1GB 断网验收）、M94-3（fuzz 24h）、I18N-4 / I18N-5、IME-FOCUS-4（真实桌面，X11 待测）。
- 已在本批关闭/移除：M11-6、FIX-9-CI、FIX-9-M1、GAP-3、M117-5、M40-4 + M94-2、UX-FIX-1219-M（2026-12-20 用户实测四项全过）、M85-1b（2026-12-20 用户裁决放弃，无成熟开源磁盘缓存方案）。
- 详细条目与实际状态以 `docs/TASKS.md` 中 `[deferred]` 与 `docs/ACCEPTANCE.md` 未勾项为准（ACCEPTANCE 未勾 82 项，以 `grep -c "\[ \]" docs/ACCEPTANCE.md` 实测为准）。

## 质量门禁与环境

- **平台**：本机 Linux 开发机（CachyOS，rustup stable 1.100；foot 实测终端，匿名 GitHub API 可读 run / job）；另一环境 Windows Server 2016（`x86_64-pc-windows-msvc`，crates.io 凭据所在）；其它平台由 CI 覆盖（`ubuntu-latest` / `windows-latest` / `macos-latest`，含 test / fuzz / supply-chain / harness consistency）。
- **门禁分层**：L0 本地必过才可提交（fmt / clippy / build / test / `--version` / `--help` + 验收）；L1 远程异步记录不阻塞（跨平台敏感改动除外，须等结论）；L2 发版前必过、两端 `--release` 构建与 Win2016 冒烟（AGENTS §6）。
- **注意**：含 `#[cfg(unix)]` / `#[cfg(windows)]` / `target_os` / CI workflow 的改动须以 L1 结论为准（Windows 本机不编译 cfg(unix) 测试）；测试须隔离 `HOME`、`TMUX`、`STY`、`EDITOR`、`SHELL`、`NO_COLOR` 等宿主环境；Linux 本机不做 aws-lc-sys 交叉构建，由 CI ubuntu job 承担；`gh` 未安装，crates.io / static.rust-lang.org 直连需代理。
- **发布**：仅用户明确指令发起（不自动版本 bump / tag / Release / publish）；`README.en.md` 基线落后时只提醒、不自动翻译。

## 恢复方式

1. 读本文件确认当前阶段、当前任务与最近 CI 状态。
2. 打开 [TASKS.md](TASKS.md)，取第一个未勾选任务；全部勾选或明确 deferred 时按 AGENTS §3 停止条件 4 停止，不发版。
3. 读 [AGENTS.md](../AGENTS.md) §3 执行循环（文档先行、FIX 先复现根因入 NOTES、L0 门禁）。
4. 只读该任务相关的 [SPEC.md](SPEC.md) 与 [ACCEPTANCE.md](ACCEPTANCE.md) 条目，以及对应契约文档。
5. 完成后同步 TASKS / STATE / ACCEPTANCE / NOTES，再提交并推送。
