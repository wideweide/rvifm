# STATE — 当前状态

> 本文件是中断恢复的锚点：只回答“现在跑到哪、下一步是什么”。需求定义见 [SPEC.md](SPEC.md)，任务清单见 [TASKS.md](TASKS.md)，决策理由见 [NOTES.md](NOTES.md)，评估结论见 [REVIEW.md](REVIEW.md)。历史批次详情见 TASKS / NOTES 与 git log，本文件不累积流水账。

- **更新时间**：2026-12-25（REL-9 v1.7.0 发布 + DOCKER-ASYNC / PREVIEW-FIX / VIEW-POLISH / EXEC-PORTABLE / UPLOAD-UX 均完成）
- **完成口径**：任务列表清空指 `docs/TASKS.md` 中所有任务全部勾选或明确 `deferred`（AGENTS §3 停止条件 4）；此时输出收尾报告并停止，不自动 bump/tag/Release/publish（SPEC REL-8）。M0–M126 及此前维护批次已完成关闭；**v1.7.0 已发布（GitHub Release 三 musl 归档 + SHA256SUMS，2026-12-25；crates.io 仍停 1.6.0）**。
- **当前阶段**：**DOCKER-UPLOAD-UX 4/4 完成**（第四轮日志与文件比对定位 >512 KiB 分块上传只保留最后一块的严重数据损坏；补 `DockerFs::write_range`、预览态保持对侧预览、Tab 预览焦点与详情代次防错位、archive 15s）；此前 DOCKER-EXEC-PORTABLE / VIEW-POLISH / PREVIEW-FIX / ASYNC 均完成；REL-9 已完成；M0–M126 及此前维护批次已关闭；DOCKER-UI-5 5-4/5-5/5-7/5-9 deferred，DU3-M/DU4-M/DU5-M 等人工 deferred 不阻塞。
- **已完成**：DOCKER-UPLOAD-UX-1..4、DOCKER-EXEC-PORTABLE-1..4、DOCKER-VIEW-POLISH-1..4、DOCKER-PREVIEW-FIX-1..4、DOCKER-ASYNC-1..4、REL-9-1/9-2、CI-FIX-12 四项跨平台测试夹具修复（Windows 3 + macOS 1）；DOCKER-UI-5-1/5-2/5-3/5-6/5-8、DOCKER-UI-4-1..4-4、DOCKER-UI-3-1..3-5、DOCKER-AUDIT-3 exec 列表 1 万条上限。
- **当前任务**：无（仅剩需用户决策的 crates.io publish、I18N 翻译；DOCKER-* 真实 daemon 复验人工 deferred）。
- **下一步**：1) 无待执行自动任务；用户重编后可删除容器内损坏图片重新粘贴，复测图片预览、预览态 Tab/Enter 与对侧详情一致性并回传 `RVIFM_PERF_LOG`；2) crates.io 是否发布、是否发起 I18N-TRANSLATE 由用户决定。
- **阻塞项**：无（自动化环境无真实 Docker daemon / 真实终端，相关验收按人工 deferred 记录）。
- **预算**：控制原则见 AGENTS §3（一轮一任务、只注入相关 SPEC 片段、同一任务 3 轮不过验收即 deferred、预算不足时按 MDO 落地并暂停）。
- **最近 L1 CI**：tag run `51702702362`（`v1.7.0`）全绿（test×3 + fuzz + supply-chain + release×3 + release-checksums；macOS runner 中断后重跑通过）；main run `51701600110`（`608230c`）全绿。DOCKER-ASYNC 后续 push 的 L1 结论未核对。
- **L0 本地门禁**：`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo build`、`cargo test -- --test-threads=1`（隔离 HOME：1255 lib + 14 CLI）、`python3 scripts/harness_check.py .`、`--version` 通过（DOCKER-ASYNC 提交前）；Release v1.7.0 三归档 SHA256SUMS 3 行 `sha256sum -c` 通过。

## 人工 deferred（不阻塞，可随时补验）

- 最近批次：**DOCKER-ASYNC-M / DA-M** 真实 Docker daemon 复验 `:docker` 后台加载与 5 秒超时降级、采集 `docker_call` 阶段日志；**DOCKER-UI-5-M / DU5-M** 真实 Docker daemon 与真实终端复验粘贴/右栏打开/目录预览/tmux 窗口/预览切换；**DOCKER-UI-4-M / DU4-M** parity/stats/焦点/搜索/过滤/粘贴；**DOCKER-UI-3-M / DU3-M** 容器列表/预览/日志/shell/确认；**DU-M** 真实容器复验 DOCKER-UI-2 三项；**ZM-M** 真实终端最大化；**PR-2** 反复重载采样；历史人工项见 TASKS 中 `[deferred]` 与 ACCEPTANCE 未勾项。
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
