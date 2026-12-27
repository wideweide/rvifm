# STATE — 当前状态

> 本文件是中断恢复的锚点：只回答“现在跑到哪、下一步是什么”。需求定义见 [SPEC.md](SPEC.md)，任务清单见 [TASKS.md](TASKS.md)，决策理由见 [NOTES.md](NOTES.md)，评估结论见 [REVIEW.md](REVIEW.md)。历史批次详情见 TASKS / NOTES 与 git log，本文件不累积流水账。

- **更新时间**：2026-12-27（DOCKER-UI-11 完成）
- **完成口径**：任务列表清空指 `docs/TASKS.md` 中所有任务全部勾选或明确 `deferred`（AGENTS §3 停止条件 4）；此时输出收尾报告并停止，不自动 bump/tag/Release/publish（SPEC REL-8）。M0–M126 及此前维护批次已完成关闭；**v1.7.0 已发布（GitHub Release 三 musl 归档 + SHA256SUMS，2026-12-25；crates.io 仍停 1.6.0）**。
- **当前阶段**：**DOCKER-UI-11 1/1 完成**（sudo 来源条目对齐常规访问：新增 `SudoDockerFs`（`sudo-docker:<name>`）CLI 后端，进入/文件浏览与预览/上传撤销/`w` 详情/`L` 日志/`s` shell/`dd`/`S`/`R` 按来源走 `sudo -n docker`；移除只读拦截，凭据过期可读提示；容器列表列布局复用目录列表预算，固定 2 字符状态列左执行状态 `●/○/◌`、右来源 `U/S`（常规留空））；此前 DOCKER-UI-10/9/8/7/6、DOCKER-PREVIEW-SYNC / UPLOAD-UX / EXEC-PORTABLE / VIEW-POLISH / PREVIEW-FIX / ASYNC、REL-9 均完成；M0–M126 及此前维护批次已关闭；DOCKER-UI-5 5-4/5-5/5-9/S-M deferred，DU3-M/DU4-M/DU5-M/DUI9-M/DUI10-M/DUI11-M 等人工 deferred 不阻塞。
- **已完成**：DOCKER-UI-11-1、DOCKER-UI-10-1、DOCKER-UI-9-1、DOCKER-UI-8-1、DOCKER-UI-7-1、DOCKER-UI-6-1、DOCKER-PREVIEW-SYNC-1..3、DOCKER-UPLOAD-UX-1..4、DOCKER-EXEC-PORTABLE-1..4、DOCKER-VIEW-POLISH-1..4、DOCKER-PREVIEW-FIX-1..4、DOCKER-ASYNC-1..4、REL-9-1/9-2、CI-FIX-12 四项跨平台测试夹具修复（Windows 3 + macOS 1）；DOCKER-UI-5-1/5-2/5-3/5-6/5-7/5-8、DOCKER-UI-4-1..4-4、DOCKER-UI-3-1..3-5、DOCKER-AUDIT-3 exec 列表 1 万条上限。
- **当前任务**：无（截至 DOCKER-UI-11；仅剩需用户决策的 crates.io publish、I18N 翻译；DOCKER-* 与 DUI6-M/DUI7-M/DUI8-M/DUI9-M/DUI10-M/DUI11-M 真实终端/daemon 复验人工 deferred）。
- **下一步**：1) 无待执行自动任务（截至 DOCKER-UI-11）；用户重编后可复测：`:docker sudo`/`:docker merge` 后 sudo 来源容器进入、预览、日志、shell、确认操作对齐常规；列表状态列 `●/○/◌` 与 `U/S` 对齐目录状态列；并回传 `RVIFM_PERF_LOG`；2) crates.io 是否发布、是否发起 I18N-TRANSLATE 由用户决定。
- **阻塞项**：无（自动化环境无真实 Docker daemon / 真实终端，相关验收按人工 deferred 记录）。
- **预算**：控制原则见 AGENTS §3（一轮一任务、只注入相关 SPEC 片段、同一任务 3 轮不过验收即 deferred、预算不足时按 MDO 落地并暂停）。
- **最近 L1 CI**：tag run `51702702362`（`v1.7.0`）全绿（test×3 + fuzz + supply-chain + release×3 + release-checksums；macOS runner 中断后重跑通过）；main run `51701600110`（`608230c`）全绿；DOCKER-UI-11 push 的 L1 结论未核对（异步，不阻塞）。
- **L0 本地门禁**：`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo build`、`cargo test -j 1 -- --test-threads=1`（隔离 HOME：1286 lib + 14 CLI）、`--version`/`--help`、`python3 scripts/harness_check.py .` 全过（DOCKER-UI-11 提交前）；Release v1.7.0 三归档 SHA256SUMS 3 行 `sha256sum -c` 通过。

## 人工 deferred（不阻塞，可随时补验）

- 最近批次：**DUI11-M** 真实 podman rootless/rootful 与 sudo 授权复验 sudo 来源容器完整访问与状态列对齐；**DUI10-M** 真实 podman rootless/rootful 与 `sudo` 密码输入复验 `:docker sudo`/`merge` 与来源标识；**DUI9-M** 真实 Docker daemon 与真实终端复验远端预览后台加载、快速 `j/k` 响应与高亮/预览一致；**DUI8-M** 真实 Docker daemon 与真实终端复验容器目录/文件 `w` 占位标题与焦点样式/无边框、就绪切换与目录预览对齐目录列表；**DUI7-M** 真实终端复验容器列表 `Tab` 后台驻留（覆盖层留原栏失焦样式、对侧 `yy`/`p`、恢复列表状态）、锚定栏鼠标点击恢复与标题/预览高亮；**DUI6-M** 真实终端复验容器列表标题样式与 `DockerPreview` `Tab` 双向高亮；**DOCKER-ASYNC-M / DA-M** 真实 Docker daemon 复验 `:docker` 后台加载与 5 秒超时降级、采集 `docker_call` 阶段日志；**DOCKER-UI-5-M / DU5-M** 真实 Docker daemon 与真实终端复验粘贴/右栏打开/目录预览/tmux 窗口/预览切换；**DOCKER-UI-4-M / DU4-M** parity/stats/焦点/搜索/过滤/粘贴；**DOCKER-UI-3-M / DU3-M** 容器列表/预览/日志/shell/确认；**DU-M** 真实容器复验 DOCKER-UI-2 三项；**ZM-M** 真实终端最大化；**PR-2** 反复重载采样；历史人工项见 TASKS 中 `[deferred]` 与 ACCEPTANCE 未勾项。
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
