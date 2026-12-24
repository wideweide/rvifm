# STATE — 当前状态

> 本文件是中断恢复的锚点：只回答“现在跑到哪、下一步是什么”。需求定义见 [SPEC.md](SPEC.md)，任务清单见 [TASKS.md](TASKS.md)，决策理由见 [NOTES.md](NOTES.md)，评估结论见 [REVIEW.md](REVIEW.md)。历史批次详情见 TASKS / NOTES 与 git log，本文件不累积流水账。

- **更新时间**：2026-12-24（DOCKER-UI-5 用户实测问题收敛；DOCKER-AUDIT-3 exec 列表 1 万条上限补齐；未发版）
- **完成口径**：任务列表清空指 `docs/TASKS.md` 中所有任务全部勾选或明确 `deferred`（AGENTS §3 停止条件 4）；此时输出收尾报告并停止，不自动 bump/tag/Release/publish（SPEC REL-8）。M0–M126 及此前维护批次已完成关闭；**v1.6.0 已发布（GitHub Release + crates.io 1.6.0，2026-11-28）**。
- **当前阶段**：**DOCKER-UI-5（2026-12-24 用户反馈）5/9 自动任务完成（5-1/5-2/5-3/5-6/5-8），5-4/5-5/5-7/5-9 deferred；DOCKER-UI-4（2026-12-24 用户实测）4/4 完成；DOCKER-UI-3（2026-12-24 用户要求）5/5 完成；DU3-M/DU4-M/DU5-M 与 DOCKER-UI-3-M/DU-M 真实 Docker daemon 与真实终端复验人工 deferred**（自动化以 TestBackend/纯函数覆盖）；M0–M126 及此前维护批次已关闭。此前 DOCKER-UI-2 3/3 完成（DU-M 人工 deferred）；AP-6、PERF-FREC-PREVIEW-1 deferred、NUM-JUMP 3/3、ZOOM-FIX 2/2、PENDING-KEYS 2/2、AP-5、SORT-RESTORE 1/1、ARCHIVE-RIGHT 3/3、DEB-LIMIT 1/1、ARCHIVE-META-2 6/6 等历史批次见 TASKS / NOTES / git log。
- **已完成**：DOCKER-UI-5-1 粘贴焦点与目录刷新、5-2 右栏文本打开、5-3 目录预览、5-6 `s`/`L` tmux 窗口、5-8 `w` 预览 j/k 切换；DOCKER-UI-4-1..4-4 右栏焦点/对侧 stats 预览/搜索过滤/粘贴焦点；DOCKER-UI-3-1..3-5 列表/复制/预览/日志/确认；DOCKER-AUDIT-3 exec 列表 1 万条上限（2026-12-24，L0 全过）。
- **当前任务**：无（`DOCKER-UI-5-4/5-5/5-7/5-9` deferred、`DU5-M` 人工 deferred，不阻塞；下一步按停止条件 4 输出收尾报告）。
- **下一步**：1) 无待执行自动任务；人工 deferred 项见下节，可随时补验后勾选；2) 发版仅在用户明确指令下按 PLAN §4 执行（须先写 Release 摘要 `docs/release-notes/v<x.y.z>.md`，缺摘要时 release job 失败）。
- **阻塞项**：无（自动化环境无真实 Docker daemon / 真实终端，相关验收按人工 deferred 记录）。
- **预算**：控制原则见 AGENTS §3（一轮一任务、只注入相关 SPEC 片段、同一任务 3 轮不过验收即 deferred、预算不足时按 MDO 落地并暂停）。
- **最近 L1 CI**：未核对（本轮 push 后由 GitHub Actions 异步运行；仅保留最近一条，不阻塞后续）。
- **L0 本地门禁**：`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo build`、`cargo test -- --test-threads=1`（1252 lib + 14 CLI）、`python3 scripts/harness_check.py .`、`--version` / `--help` 通过（DOCKER-AUDIT-3 提交前）。

## 人工 deferred（不阻塞，可随时补验）

- 最近批次：**DOCKER-UI-5-M / DU5-M** 真实 Docker daemon 与真实终端复验粘贴/右栏打开/目录预览/tmux 窗口/预览切换；**DOCKER-UI-4-M / DU4-M** parity/stats/焦点/搜索/过滤/粘贴；**DOCKER-UI-3-M / DU3-M** 容器列表/预览/日志/shell/确认；**DU-M** 真实容器复验 DOCKER-UI-2 三项；**ZM-M** 真实终端最大化；**PR-2** 反复重载采样；历史人工项见 TASKS 中 `[deferred]` 与 ACCEPTANCE 未勾项。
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
