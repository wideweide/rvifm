# STATE — 当前状态

> 本文件是中断恢复的锚点：只回答“现在跑到哪、下一步是什么”。需求定义见 [SPEC.md](SPEC.md)，任务清单见 [TASKS.md](TASKS.md)，决策理由见 [NOTES.md](NOTES.md)，评估结论见 [REVIEW.md](REVIEW.md)。历史批次详情见 TASKS / NOTES 与 git log，本文件不累积流水账。

- **更新时间**：2026-12-31（新增 `docs/REMOTE-CONTRACT.md` 远端列表契约，待用户确认 §13 后实现）
- **完成口径**：任务列表清空指 `docs/TASKS.md` 中全部任务勾选或明确 `deferred`（AGENTS §3 停止条件 4）；此时输出收尾报告并停止，不自动 bump/tag/Release/publish（SPEC REL-8）。M0–M126 及此前维护批次已完成关闭；**v1.7.0 已发布（GitHub Release 三 musl 归档 + SHA256SUMS，2026-12-25；crates.io 仍停 1.6.0）**。
- **当前阶段**：**REMOTE-LIST 契约已裁决、待澄清 F1 输入键位**（M0–M126、TOML-HL、I18N-RT 5/5、TUTOR-COVER 5/5、I18N-NAV、I18N-EXPAND 6/6、I18N-AUDIT 1/1 均已关闭，详见 TASKS / NOTES / git log）。
- **已完成**：REMOTE-CONTRACT-0（`docs/REMOTE-CONTRACT.md` 按 2026-12-31 用户裁决更新：S1 确认、`yf` 按 protocol、yy 缓冲、w 详情对齐预览、IP 列、temp 同名、p 原来源预选、表单键位、无 @ 临时连接、`S` 排序、删除与撤销）；此前 TOML-HL-1、CMD-UX-A + B1/B2/B3、ANDROID-TERMUX-1、I18N-RT 1–5、TUTOR-COVER 1–5（14 模块 149 项、63/67=94.0%）、I18N-NAV、I18N-EXPAND 1–6、I18N-AUDIT-1；最近全量 L0 1369 lib + 14 CLI + harness 十六条。
- **当前任务**：仅澄清 `REMOTE-CONTRACT.md` §13-2：F1 表单文本字段中 `j/k` 输入与字段导航的冲突（方案 1 文本输入优先 / 方案 2 vim Normal/Insert 分层）；§13-6 已选 A（屏蔽 `:`）。
- **下一步**：用户选定方案后按 `REMOTE-LIST-1` → `2` → `3` → `4` → `5` 顺序实现并同步 STATUSLINE/AGENTS/SPEC/GUIDE/help/ACCEPTANCE；未确认前不改代码。
- **阻塞项**：实现待 §13-2 裁决；自动化环境无真实 Docker daemon / 真实终端，相关验收按人工 deferred 记录。
- **预算**：控制原则见 AGENTS §3（一轮一任务、只注入相关 SPEC 片段、同一任务 3 轮不过验收即 deferred、预算不足时按 MDO 落地并暂停）。
- **最近 L1 CI**：main run `52882903194`（`3a0ae5f`）排队/未核对；此前 `52879458873` 的 `test (windows-latest)` / `test (macos-latest)` 失败（按 §6.2 异步记录，不阻塞）。
- **L0 本地门禁**：本轮仅改 `docs/*.md`，走 `scripts/l0.sh --doc-only`（复用 `32c1425` 全量 L0：fmt / clippy / build / 1369 lib + 14 CLI / `--version`·`--help` / harness 十六条）；后台与纯文档例外见 AGENTS §6.1。

## 人工 deferred（不阻塞，可随时补验）

- 本批次：ANDROID-TERMUX-1 真实 Android/Termux 设备运行与下次 tag 发布 `aarch64-linux-android` 产物 ELF 断言/实机复验（人工验收 deferred）。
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
