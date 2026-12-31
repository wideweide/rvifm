# STATE — 当前状态

> 本文件是中断恢复的锚点：只回答“现在跑到哪、下一步是什么”。需求定义见 [SPEC.md](SPEC.md)，任务清单见 [TASKS.md](TASKS.md)，决策理由见 [NOTES.md](NOTES.md)，评估结论见 [REVIEW.md](REVIEW.md)。历史批次详情见 TASKS / NOTES 与 git log，本文件不累积流水账。

- **更新时间**：2026-12-31（SINGLE-SEARCH-1 3/3 完成；已同步上游 REMOTE-LIST 1–5；补记 TOML-HL-1 真实终端人工验证通过）
- **完成口径**：任务列表清空指 `docs/TASKS.md` 中全部任务勾选或明确 `deferred`（AGENTS §3 停止条件 4）；此时输出收尾报告并停止，不自动 bump/tag/Release/publish（SPEC REL-8）。M0–M126 及此前维护批次已完成关闭；**v1.7.0 已发布（GitHub Release 三 musl 归档 + SHA256SUMS，2026-12-25；crates.io 仍停 1.6.0）**。
- **当前阶段**：**REMOTE-UX 实测调整中（3/6）**（`REMOTE-UX-3` 布局修复、`REMOTE-UX-1` `/` incsearch 与 `=` 过滤、`REMOTE-UX-2` t 整行高亮与 `dd`/`d` 共享对话框已落地；SINGLE-SEARCH-1、REMOTE-LIST 1 契约 + 5 实现、M0–M126 及此前批次均已关闭，详见 TASKS / NOTES / git log）。
- **已完成**：REMOTE-CONTRACT-0、REMOTE-LIST-1…5（远端列表全流程 + i18n/tutor/手册同步，14 模块 154 项、63/67=94.0%）；SINGLE-SEARCH-1（3/3，5 项单栏/双栏回归）；此前 TOML-HL-1、CMD-UX-A + B1/B2/B3、ANDROID-TERMUX-1、I18N-RT 1–5、TUTOR-COVER 1–5 等；最近全量 L0 见本文件门禁行。
- **当前任务**：`REMOTE-UX-4` 提取通用表单组件 `src/app/form.rs`（表格线布局、Normal/Insert 分层、`i`/`c`/`d`/`x`、空值最小宽焦点、闪烁光标、底栏提示、两段式 Esc 取消）（见 REMOTE-CONTRACT §7.2）。
- **下一步**：按 `REMOTE-UX-4` → `5` → `6` 顺序落地并同步文档；英文派生文档滞后提醒见下。
- **阻塞项**：无需求阻塞；自动化环境无真实 Docker daemon / 真实终端，相关验收按人工 deferred 记录。
- **预算**：控制原则见 AGENTS §3（一轮一任务、只注入相关 SPEC 片段、同一任务 3 轮不过验收即 deferred、预算不足时按 MDO 落地并暂停）。
- **最近 L1 CI**：main run `52929905441`（`650cb97`）排队/异步未核对；上一 completed run `52919232015`（`4fe609a`）失败 job：`test (macos-latest)`、`test (windows-latest)`（按 §6.2 异步记录，不阻塞）。
- **L0 本地门禁**：`scripts/l0.sh` 全过（fmt / clippy -j 4 / build -j 4 / `CARGO_INCREMENTAL=0 cargo test -j 4 -- --test-threads=1`：1400 lib + 14 CLI / `--version`·`--help` / harness 十六条；`doc_metrics.py` 14 模块 154 项、63/67=94.0%）；后台与纯文档例外见 AGENTS §6.1。
- **英文派生文档提醒**：`README.en.md` / `GUIDE.en.md` 等基线 `6bdcebb` 落后于当前 HEAD，中文侧新增远端列表与 154 项 tutor；按 AGENTS §「发布前检查」未自动翻译——英文文档滞后于当前 HEAD，是否发起 I18N-TRANSLATE 任务？

## 人工 deferred（不阻塞，可随时补验）

- 本批次：SINGLE-SEARCH-1 真实 Android/Termux/窄屏终端全宽手势、点击与 IME 弹出复验（SS1-M，人工验收 deferred）；ANDROID-TERMUX-1 真实 Android/Termux 设备运行与下次 tag 发布 `aarch64-linux-android` 产物 ELF 断言/实机复验（人工验收 deferred）。**已人工通过**：TOML-HL-1 `.toml` 预览语法高亮（2026-12-31 用户实测，无 deferred 余项）。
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
