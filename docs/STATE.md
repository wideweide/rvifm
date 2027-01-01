# STATE — 当前状态

> 本文件是中断恢复的锚点：只回答“现在跑到哪、下一步是什么”。需求定义见 [SPEC.md](SPEC.md)，任务清单见 [TASKS.md](TASKS.md)，决策理由见 [NOTES.md](NOTES.md)，评估结论见 [REVIEW.md](REVIEW.md)。历史批次详情见 TASKS / NOTES 与 git log，本文件不累积流水账。

- **更新时间**：2027-01-01（FIX-REMOTE-UX-4 完成；v1.8.0 双通道已发布）
- **完成口径**：任务列表清空指 `docs/TASKS.md` 中全部任务勾选或明确 `deferred`（AGENTS §3 停止条件 4）；此时输出收尾报告并停止，不自动 bump/tag/Release/publish（SPEC REL-8）。M0–M126 及此前维护批次已完成关闭；**v1.7.0 已发布（2026-12-25）**，**v1.8.0 已发布（2027-01-01，GitHub Release + crates.io 双通道对齐）**。本轮由用户显式指令发起 1.8.0 发版。
- **当前阶段**：**FIX-REMOTE-UX-4 完成（v1.8.0 双通道已发布，M0–M126 与此前维护批次已关闭，详见 TASKS / NOTES / git log）**。
- **已完成**：FIX-REMOTE-UX-4-1/2（右栏远端 VFS 导航与 `remote_navigate`/`remote_up` 焦点修正、会话初始根退出、SFTP 符号链接/缺 permissions 目录 metadata 解析；表单 Insert 终端竖线光标与保存目标底封口线）；此前 FIX-REMOTE-UX-3、FIX-REMOTE-UX-1/2、MSGLOG-UX-1、MSGLOG-1..4、FIX-DD-MSG-1、REL-CI-FIX-1/2、CI-FIX-REL-2-1/2、1.8.0 双通道发布等；最近全量 L0 见本文件门禁行。
- **当前任务**：无自动可执行任务（TASKS 全部勾选或明确 deferred）。
- **下一步**：按 AGENTS §3 停止条件 4 输出收尾报告并停止，不发版；英文文档滞后于 commit `3040775`，是否发起 I18N-TRANSLATE 任务？IT-M 英文译文用户审校与 PR-M 真实手机复验可随时补做。
- **阻塞项**：无发布阻塞；自动化环境无真实 Docker daemon / 真实终端，相关验收按人工 deferred 记录。
- **预算**：控制原则见 AGENTS §3（一轮一任务、只注入相关 SPEC 片段、同一任务 3 轮不过验收即 deferred、预算不足时按 MDO 落地并暂停）。
- **最近 L1 CI**：上一轮 main run `53083179538` 全绿；tag `v1.8.0` run `53084666972` 全绿（test×3 + fuzz + supply-chain + release 四腿 + release-checksums）；本轮 FIX-REMOTE-UX-4 推送后新 run 待异步核对。
- **L0 本地门禁**：`scripts/l0.sh` 全过（含 `LANG=en_US.UTF-8 LC_ALL=en_US.UTF-8` 复现 macOS 环境；`fmt` / `clippy -j 4` / `build -j 4` / `CARGO_INCREMENTAL=0 cargo test -j 4 -- --test-threads=1`：1434 lib + 14 CLI / `--version` = `rvifm 1.8.0`·`--help` / harness 十六条；`doc_metrics.py` 14 模块 154 项、65/69=94.2%）；发布归档 `sha256sum -c` 四项全过，crates.io `rvifm 1.8.0` 未 yanked。
- **英文派生文档基线**：7 份 `*.en.md` 内容基线 `b5b7cf0`、版本头已同步 `1.8.0`（R16 通过）；`en-US` tutor 154/154 覆盖；英文译文待用户审校（IT-M deferred），中文契约/ SPEC 为唯一事实源。

## 人工 deferred（不阻塞，可随时补验）

- 本批次：IT-M 英文译文用户审校 deferred；PR-M 真实 Android 手机（USB/wireless adb、scrcpy 会话、MTP 文件传输）及 Windows/macOS 差异人工验收 deferred；SINGLE-SEARCH-1 / ANDROID-TERMUX-1 人工复验 deferred。**已人工通过**：TOML-HL-1 `.toml` 预览语法高亮（2026-12-31 用户实测）；本会话 `:lang` 三参数 / GREP-PARENT-1 / MSG-TTL / SORT-HINT-CLEAN-1 / FIX-ATTRS-PROGRESS-1 / FIX-DD-MSG-1 / MSGLOG-UX-1（2027-01-01 用户实测）。
- 最近批次：**DUI-MERGE-M** 真实 Docker/Podman daemon `:docker merge` 去重复验；**SA1-M** 真实终端鼠标/多选确认/新窗口外部动作/大目录滚动复验（FIX-SA1-1..4、SA1-FOLLOWUP-1、`gi` 已人工通过）；**DUI17-M** 真实终端配色复验；**DH1-M** 真实容器复验 dd 读取与截断提示；**DUI16-M** 默认排序与名称层次显示；**DUI15-M** 容器列表状态栏信息（人工验收 deferred）；**DPA-M** 等待期元数据面板与远端目录加载提示；**DUI11-M** podman rootless/rootful 与 sudo 授权复验；**DUI10-M** `:docker sudo`/`merge` 与 AskPass；**DUI9-M** 远端预览后台加载与键一致；**DUI8-M** 容器目录/文件 `w` 预览对齐；更早 DUI6/7-M、DOCKER-ASYNC-M、DU3..5-M、ZM-M 等详见 TASKS `[deferred]` 与 ACCEPTANCE 未勾项。
- 长期项（TASKS 仍 deferred）：M91-6、M94-3、I18N-4 / I18N-5、IME-FOCUS-4。
- 详细条目与实际状态以 `docs/TASKS.md` 中 `[deferred]` 与 `docs/ACCEPTANCE.md` 未勾项为准。

## 质量门禁与环境

- **平台**：本机 Linux 开发机；另一环境 Windows Server 2016（`x86_64-pc-windows-msvc`）；其它平台由 CI 覆盖（`ubuntu-latest` / `windows-latest` / `macos-latest`，含 test / fuzz / supply-chain / harness consistency）。
- **门禁分层**：L0 本地必过才可提交（fmt / clippy / build / test / `--version` / `--help` + 验收）；L1 远程异步记录不阻塞（跨平台敏感改动除外）；L2 发版前必过（双平台 CI + `--release` 构建口径不变）。
- **本机执行口径（BUILD-OPT-1/2/3）**：统一走 `scripts/l0.sh`（前台 / `--bg` + `--status` / `--doc-only`）；全步与迭代固定 opt1 + `CARGO_INCREMENTAL=0` + `-j 4`、测试 `--test-threads=1`，不切换 opt0；clean 仅故障恢复；细则见 AGENTS §6.1 与 NOTES「BUILD-OPT」。
- **注意**：含 `#[cfg(unix)]` / `#[cfg(windows)]` / `target_os` / CI workflow 的改动须以 L1 结论为准；测试须隔离 `HOME`、`TMUX`、`STY`、`EDITOR`、`SHELL`、`NO_COLOR` 等宿主环境；Linux 本机不做 aws-lc-sys 交叉构建，由 CI ubuntu job 承担。
- **发布**：仅用户明确指令发起（不自动版本 bump / tag / Release / publish）；`README.en.md` 基线落后时只提醒、不自动翻译。

## 恢复方式

0. 先 `git status --short` + `git log -5 --oneline`（必要时 `git fetch` + 快进）同步其它 Agent 的提交，以最新 HEAD 文档为准（AGENTS §3 步骤 0）。
1. 读本文件确认当前阶段、当前任务与最近 CI 状态。
2. 打开 [TASKS.md](TASKS.md)，取第一个未勾选任务；全部勾选或明确 deferred 时按 AGENTS §3 停止条件 4 停止，不发版。
3. 读 [AGENTS.md](../AGENTS.md) §3 执行循环（文档先行、FIX 先复现根因入 NOTES、L0 门禁）。
4. 只读该任务相关的 [SPEC.md](SPEC.md) 与 [ACCEPTANCE.md](ACCEPTANCE.md) 条目，以及对应契约文档。
5. 完成后同步 TASKS / STATE / ACCEPTANCE / NOTES，再提交并推送。
