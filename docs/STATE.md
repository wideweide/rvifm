# STATE — 当前状态

> 本文件是中断恢复的锚点：只回答“现在跑到哪、下一步是什么”。需求定义见 [SPEC.md](SPEC.md)，任务清单见 [TASKS.md](TASKS.md)，决策理由见 [NOTES.md](NOTES.md)，评估结论见 [REVIEW.md](REVIEW.md)。历史批次详情见 TASKS / NOTES 与 git log，本文件不累积流水账。

- **更新时间**：2026-12-28（DOCKER-UI-13 1/1 完成）
- **完成口径**：任务列表清空指 `docs/TASKS.md` 中所有任务全部勾选或明确 `deferred`（AGENTS §3 停止条件 4）；此时输出收尾报告并停止，不自动 bump/tag/Release/publish（SPEC REL-8）。M0–M126 及此前维护批次已完成关闭；**v1.7.0 已发布（GitHub Release 三 musl 归档 + SHA256SUMS，2026-12-25；crates.io 仍停 1.6.0）**。
- **当前阶段**：**DOCKER-UI-13 1/1 完成**（三态 badge `DOCKER NORMAL`/`DOCKER SEARCH`/`DOCKER FILTER`、`docker:// [filter: ...]` 标题边界、修复 `/` 搜索吞 `j/k` 与 `=` 过滤无法输入；DOCKER-UI-12-1/12-2 人工实测通过）；M0–M126 及此前维护批次已关闭（含 DOCKER-UI-12、DOCKER-PREVIEW-ALIGN、DOCKER-UI-11..6，详见 TASKS / NOTES / git log）。
- **已完成**：DOCKER-UI-13-1、DOCKER-UI-12-1..4、DOCKER-PREVIEW-ALIGN-1；历史批次见 TASKS / NOTES / git log。
- **当前任务**：无（截至 DOCKER-UI-13；仅剩需用户决策的 crates.io publish、I18N 翻译；DOCKER-* 真实终端/daemon 复验人工 deferred）。
- **下一步**：1) 无待执行自动任务；用户重编后可复测 `:docker` 三态 badge、`/` 输入含 `j/k` 查询词、`=` 输入过滤内容与 `[filter: ...]` 标题，并回传 `RVIFM_PERF_LOG`；2) crates.io 是否发布、是否发起 I18N-TRANSLATE 由用户决定。
- **阻塞项**：无（自动化环境无真实 Docker daemon / 真实终端，相关验收按人工 deferred 记录）。
- **预算**：控制原则见 AGENTS §3（一轮一任务、只注入相关 SPEC 片段、同一任务 3 轮不过验收即 deferred、预算不足时按 MDO 落地并暂停）。
- **最近 L1 CI**：tag run `51702702362`（`v1.7.0`）全绿；main run `51701600110`（`608230c`）全绿；DOCKER-UI-11 及 DOCKER-PREVIEW-ALIGN push 的 L1 结论未核对（异步，不阻塞）。
- **L0 本地门禁**：`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo build`、`cargo test -j 1 -- --test-threads=1`（隔离 HOME + `CARGO_INCREMENTAL=0`：1294 lib + 14 CLI）、`--version`/`--help`、`python3 scripts/harness_check.py .` 全过（DOCKER-UI-13-1 提交前）。

## 人工 deferred（不阻塞，可随时补验）

- 最近批次：**DUI13-M** 真实 Docker daemon/终端复验三态模式与搜索/过滤输入（DOCKER-UI-12-1/12-2 已人工实测通过）；**DUI12-M** 容器目录预览方框、高亮状态色与搜索/过滤对齐；**DPA-M** 等待期元数据面板与远端目录加载提示；**DUI11-M** podman rootless/rootful 与 sudo 授权复验；**DUI10-M** `:docker sudo`/`merge` 与 AskPass；**DUI9-M** 远端预览后台加载与键一致；**DUI8-M** 容器目录/文件 `w` 预览对齐；更早 DUI6/7-M、DOCKER-ASYNC-M、DU3..5-M、ZM-M 等详见 TASKS `[deferred]` 与 ACCEPTANCE 未勾项。
- 长期项（TASKS 仍 deferred）：M91-6、M94-3、I18N-4 / I18N-5、IME-FOCUS-4。
- 详细条目与实际状态以 `docs/TASKS.md` 中 `[deferred]` 与 `docs/ACCEPTANCE.md` 未勾项为准。

## 质量门禁与环境

- **平台**：本机 Linux 开发机；另一环境 Windows Server 2016（`x86_64-pc-windows-msvc`）；其它平台由 CI 覆盖（`ubuntu-latest` / `windows-latest` / `macos-latest`，含 test / fuzz / supply-chain / harness consistency）。
- **门禁分层**：L0 本地必过才可提交（fmt / clippy / build / test / `--version` / `--help` + 验收）；L1 远程异步记录不阻塞（跨平台敏感改动除外）；L2 发版前必过。
- **注意**：含 `#[cfg(unix)]` / `#[cfg(windows)]` / `target_os` / CI workflow 的改动须以 L1 结论为准；测试须隔离 `HOME`、`TMUX`、`STY`、`EDITOR`、`SHELL`、`NO_COLOR` 等宿主环境；Linux 本机不做 aws-lc-sys 交叉构建，由 CI ubuntu job 承担。
- **发布**：仅用户明确指令发起（不自动版本 bump / tag / Release / publish）；`README.en.md` 基线落后时只提醒、不自动翻译。

## 恢复方式

1. 读本文件确认当前阶段、当前任务与最近 CI 状态。
2. 打开 [TASKS.md](TASKS.md)，取第一个未勾选任务；全部勾选或明确 deferred 时按 AGENTS §3 停止条件 4 停止，不发版。
3. 读 [AGENTS.md](../AGENTS.md) §3 执行循环（文档先行、FIX 先复现根因入 NOTES、L0 门禁）。
4. 只读该任务相关的 [SPEC.md](SPEC.md) 与 [ACCEPTANCE.md](ACCEPTANCE.md) 条目，以及对应契约文档。
5. 完成后同步 TASKS / STATE / ACCEPTANCE / NOTES，再提交并推送。
