# STATE — 当前状态

> 本文件是中断恢复的锚点：只回答“现在跑到哪、下一步是什么”。需求定义见 [SPEC.md](SPEC.md)，任务清单见 [TASKS.md](TASKS.md)，决策理由见 [NOTES.md](NOTES.md)，评估结论见 [REVIEW.md](REVIEW.md)。历史批次详情见 TASKS / NOTES 与 git log，本文件不累积流水账。

- **更新时间**：2026-12-29（FIX-CURSEARCH-OCC + FIX-PDF-VISUAL-WAIT 完成；已按最新 HEAD 同步上游）
- **完成口径**：任务列表清空指 `docs/TASKS.md` 中所有任务全部勾选或明确 `deferred`（AGENTS §3 停止条件 4）；此时输出收尾报告并停止，不自动 bump/tag/Release/publish（SPEC REL-8）。M0–M126 及此前维护批次已完成关闭；**v1.7.0 已发布（GitHub Release 三 musl 归档 + SHA256SUMS，2026-12-25；crates.io 仍停 1.6.0）**。
- **当前阶段**：**FIX-CURSEARCH-OCC + FIX-PDF-VISUAL-WAIT 完成**（查看器按 occurrence 计数/导航与真实视口滚动、无文本 PDF 与翻页等待直显盲文加载）；**MULTI-AGENT-1 + FIX-FRECENCY-DEV-1 + FIX-DOCKER-MERGE-1 完成**（多 Agent 共享目录执行前同步协议、debug 构建隔离 frecency 存储、`:docker merge` 按 Id 去重）；**SA1-FOLLOWUP-1 三项人工验证通过**；FIX-CURSEARCH-VIEW / FIX-PDF-HINT / FIX-PDF-STABLE/UNIFY 与 SEARCH-ALIGN-1/FIX-SA1 均完成，L0 全过；M0–M126 及此前维护批次已关闭（详见 TASKS / NOTES / git log）。
- **已完成**：FIX-CURSEARCH-OCC-1..2、FIX-PDF-VISUAL-WAIT-1..2、MULTI-AGENT-1、FIX-FRECENCY-DEV-1、FIX-DOCKER-MERGE-1、FIX-CURSEARCH-VIEW-1..3、FIX-PDF-HINT-1、SA1-FOLLOWUP-1-1..3（2026-12-29 用户人工验证通过）、FIX-PREVIEW-NAV-1-1..2、FIX-PDF-STABLE-1-1、FIX-PDF-UNIFY-1-1..2（人工通过）、SA1-4、FIX-SA1-4、FIX-SA1-3、FIX-SA1-2、FIX-SA1-1、SA1-3、MATCH-HILITE-2-1..2、FIX-PDF-TEXT-1..2、PDF-OPT-1-1..4、EXT-TITLE-1-1..2（ET1-M 人工通过）、SEARCH-ALIGN-1-1..2、MATCH-HILITE-1-1..2、DOCKER-UI-17-1..2（DUI17-M 人工通过）、DOCKER-HARDEN-1-1..2、DOCKER-UI-16-1..3、BUILD-OPT-1..3；历史批次见 TASKS / NOTES / git log。
- **当前任务**：无自动可执行任务（`docs/TASKS.md` 全部勾选或明确 deferred）。
- **下一步**：人工复验 DUI-MERGE-M（真实 Docker/Podman `:docker merge` 去重）、PO1-M（含 occurrence 计数/导航、无文本 PDF 与翻页盲文加载、三份有文本 PDF 稳定渲染）；crates.io 是否发布、是否发起 I18N-TRANSLATE 由用户决定。
- **阻塞项**：无（自动化环境无真实 Docker daemon / 真实终端，相关验收按人工 deferred 记录）。
- **预算**：控制原则见 AGENTS §3（一轮一任务、只注入相关 SPEC 片段、同一任务 3 轮不过验收即 deferred、预算不足时按 MDO 落地并暂停）。
- **最近 L1 CI**：DOCKER-UI-14 push 的 L1 结论未核对（异步，不阻塞）；此前 tag run `51702702362`（`v1.7.0`）与 main run `51701600110`（`608230c`）全绿。
- **L0 本地门禁**：`scripts/l0.sh --bg` + `--status`（fmt / clippy -j 4 / build -j 4 / `CARGO_INCREMENTAL=0 cargo test -j 4 -- --test-threads=1`：1328 lib + 14 CLI / `--version`·`--help` / harness 十六条）全过（FIX-CURSEARCH-OCC + FIX-PDF-VISUAL-WAIT 提交前）；后台与纯文档例外见 AGENTS §6.1。

## 人工 deferred（不阻塞，可随时补验）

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
