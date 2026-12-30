# STATE — 当前状态

> 本文件是中断恢复的锚点：只回答“现在跑到哪、下一步是什么”。需求定义见 [SPEC.md](SPEC.md)，任务清单见 [TASKS.md](TASKS.md)，决策理由见 [NOTES.md](NOTES.md)，评估结论见 [REVIEW.md](REVIEW.md)。历史批次详情见 TASKS / NOTES 与 git log，本文件不累积流水账。

- **更新时间**：2026-12-30（EXTERNAL-TITLE-2 + FIX-SYNTAX-WARMUP-1 完成；已按最新 HEAD 同步上游）
- **完成口径**：任务列表清空指 `docs/TASKS.md` 中所有任务全部勾选或明确 `deferred`（AGENTS §3 停止条件 4）；此时输出收尾报告并停止，不自动 bump/tag/Release/publish（SPEC REL-8）。M0–M126 及此前维护批次已完成关闭；**v1.7.0 已发布（GitHub Release 三 musl 归档 + SHA256SUMS，2026-12-25；crates.io 仍停 1.6.0）**。
- **当前阶段**：**CMD-UX-A + B1 + B2 + B3 全部完成**（B4 明确不做；命令模式分数快照/S4 执行、fish 历史实时接入、`jr` 与键冲突提示、`rvifm cmd` 排序切换与统计预览）；**FIX-GI-TITLE-2 + FIX-SYNTAX-STATE-CACHE-1 完成**（`gi` 标题取 git 根 basename；`SyntaxState` 增量缓存使 69KB 长行滚动热帧 ~2.5ms）；**FIX-GI-TITLE-1 + FIX-SYNTAX-WARMUP-2 完成**（三条 `gi` 路径统一 `<git TUI>-<basename>`；语法预热 16KB 预算 + 单帧缓存保障流畅）；**EXTERNAL-TITLE-2 + FIX-SYNTAX-WARMUP-1 完成**（通用 `<程序>-<目标名>` 窗口标题/40 字符截断，`gi`/`e`/`:!` 标题先行；视口前 ≤2000 行预热 syntect 跨行状态）；**FIX-RIGHT-CURMATCH-1 + FIX-PATH-MATCH-FIT-1 完成**（右栏当前匹配 BOLD/UNDERLINED、o/O 长路径裁剪保留命中）；**FIX-SEARCH-OVERLAY-1 完成**（反显行匹配片段绝对样式覆盖，整行反显保留而 CurSearch/Search 不反转；RI-1/WL-1/GF-1 人工复验通过）；**FIX-RIGHT-INCSEARCH-1 + FIX-WRAP-LINECOUNT-1 + FIX-GREP-FOCUS-1 完成**（右栏 incsearch 清 `..` 行、软换行状态栏 vim 物理行口径与末行导航、`:grep` 默认列表高亮）；PO1-M / SCN-M 人工复验通过；**FIX-INCSEARCH-FIRST-1 + FIX-LONG-LINE-PERF/WRAP-1 完成**（`/` incsearch 含当前项、超大单行单次 lowercasing/可见窗口高亮、文本预览默认软换行）；**FIX-PDF-FIRST-FRAME + SEARCH-TOKEN-ALL/COUNT-N 完成**（PDF 首帧单态与路径唯一、全局 Search/CurSearch 与数字前缀 `Nn`/`NN`）；**FIX-TAB-CLOSE-PANIC-1 + TAB-UX-1 + PASTE-RENAME-1 完成**（右栏焦点 `gc` 关 tab 防 panic、新 tab 不继承 tabname、未命名标签短路径、冲突 `r` 人工命名/`n` 自动序号）；FIX-GREP-PERF-2（切标签/tmux 保持 `:grep` 状态，人工复验通过）、FIX-META-TAIL + FIX-VIEWPORT-H、FIX-GREP-PERF-1 等均完成，L0 全过；M0–M126 及此前维护批次已关闭（详见 TASKS / NOTES / git log）。
- **已完成**：FEAT-CMD-SORT-TOGGLE-1、FEAT-SHELL-JR-1、FEAT-FISH-HISTORY-1、FIX-CMD-SPEC-CLARIFY-1、FIX-CMD-S4-EXEC-1、FIX-CMD-SCORES-CACHE-1、FIX-GI-TITLE-2-1、FIX-SYNTAX-STATE-CACHE-1-1、FIX-GI-TITLE-2/SYNTAX-STATE-CACHE-1-2、FIX-GI-TITLE-1-1、FIX-SYNTAX-WARMUP-2-1、FIX-GI-TITLE/SYNTAX-WARMUP-2、EXTERNAL-TITLE-2-1..2、FIX-SYNTAX-WARMUP-1-1、FIX-RIGHT-CURMATCH-1-1、FIX-PATH-MATCH-FIT-1-1、FIX-RIGHT-CURMATCH-2、FIX-SEARCH-OVERLAY-1-1..2、FIX-RIGHT-INCSEARCH-1-1、FIX-WRAP-LINECOUNT-1-1、FIX-GREP-FOCUS-1-1、FIX-RIGHT-INCSEARCH-2、FIX-INCSEARCH-FIRST-1-1、FIX-LONG-LINE-PERF-1-1、FIX-LONG-LINE-WRAP-1-1、FIX-LONG-LINE-2、FIX-PDF-FIRST-FRAME-1..2、SEARCH-TOKEN-ALL-1、SEARCH-COUNT-N-1、STA/SCN-2、FIX-TAB-CLOSE-PANIC-1-1..2、TAB-UX-1-1、PASTE-RENAME-1-1、FIX-GREP-PERF-2-1..3（人工通过）、FIX-META-TAIL-1、FIX-VIEWPORT-H-1、FIX-META-TAIL/VIEWPORT-H-2、FIX-GREP-PERF-1-1..3（人工通过）、FIX-CURSEARCH-OCC-1..2、FIX-PDF-VISUAL-WAIT-1..2、MULTI-AGENT-1、FIX-FRECENCY-DEV-1、FIX-DOCKER-MERGE-1、FIX-CURSEARCH-VIEW-1..3、FIX-PDF-HINT-1、SA1-FOLLOWUP-1-1..3（人工通过）、FIX-PREVIEW-NAV-1-1..2、FIX-PDF-STABLE-1-1、FIX-PDF-UNIFY-1-1..2（人工通过）、SA1-4、FIX-SA1-4、FIX-SA1-3、FIX-SA1-2、FIX-SA1-1、SA1-3、MATCH-HILITE-2-1..2、FIX-PDF-TEXT-1..2、PDF-OPT-1-1..4、EXT-TITLE-1-1..2（ET1-M 人工通过）、SEARCH-ALIGN-1-1..2、MATCH-HILITE-1-1..2、DOCKER-UI-17-1..2（DUI17-M 人工通过）、DOCKER-HARDEN-1-1..2、DOCKER-UI-16-1..3、BUILD-OPT-1..3；历史批次见 TASKS / NOTES / git log。
- **当前任务**：无自动可执行任务（`docs/TASKS.md` 全部勾选或明确 deferred）。
- **下一步**：右栏 `gc`、短路径标签、冲突 `r`/`n`、PO1-M、SCN-M 已人工验证通过；剩余人工项 DUI-MERGE-M；crates.io 是否发布、是否发起 I18N-TRANSLATE 由用户决定。
- **阻塞项**：无（自动化环境无真实 Docker daemon / 真实终端，相关验收按人工 deferred 记录）。
- **预算**：控制原则见 AGENTS §3（一轮一任务、只注入相关 SPEC 片段、同一任务 3 轮不过验收即 deferred、预算不足时按 MDO 落地并暂停）。
- **最近 L1 CI**：DOCKER-UI-14 push 的 L1 结论未核对（异步，不阻塞）；此前 tag run `51702702362`（`v1.7.0`）与 main run `51701600110`（`608230c`）全绿。
- **L0 本地门禁**：`scripts/l0.sh --bg` + `--status`（fmt / clippy -j 4 / build -j 4 / `CARGO_INCREMENTAL=0 cargo test -j 4 -- --test-threads=1`：1360 lib + 14 CLI / `--version`·`--help` / harness 十六条）全过（FEAT-CMD-SORT-TOGGLE-1 提交前）；后台与纯文档例外见 AGENTS §6.1。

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
