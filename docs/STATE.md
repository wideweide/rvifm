# STATE — 当前状态

> 本文件是中断恢复的锚点：只回答“现在跑到哪、下一步是什么”。需求定义见 [SPEC.md](SPEC.md)，任务清单见 [TASKS.md](TASKS.md)，决策理由见 [NOTES.md](NOTES.md)，评估结论见 [REVIEW.md](REVIEW.md)。历史批次详情见 TASKS / NOTES 与 git log，本文件不累积流水账。

- **更新时间**：2026-12-22（ARCHIVE-META-2 1/4（其余 deferred 需真实终端）；ARCHIVE-PREVIEW-2 3/3；未发版）
- **完成口径**：任务列表清空指 `docs/TASKS.md` 中所有任务全部勾选或明确 `deferred`（AGENTS §3 停止条件 4）；此时输出收尾报告并停止，不自动 bump/tag/Release/publish（SPEC REL-8）；不得写「全部完成」而仍有未决任务。
- **当前阶段**：**ARCHIVE-META-2（2026-12-22 用户实测）1/4 完成（AM2-2/3/4 deferred）；ARCHIVE-PREVIEW-2（2026-12-21 用户决策 A）3/3 完成；POPUP-UX（2026-12-21 用户确认）4/4 完成；RECENT（2026-12-21 审计补登记）4/4 完成；DOCKER-AUDIT 2/2 完成；DOCKER-VFS（2026-12-21 用户蒸馏）7/7 完成；HELP-VIM 4/4 完成（含 HV-M 人工 deferred）；HELP-UX 5/5 完成；UX-FIX-1222 7/7 完成；此前 UX-FIX-1221 2/2 + ACC-M15-REVISE 1/1 + UX-FIX-1220（2026-12-20）8/8 + FIX-IME-WAYLAND 1/1 + SFTP-COV 1/1 + GAP3-FIX 1/1 + DEFERRED 审计清理 3/3，未发版**。M0–M126 及后续维护批次均已完成关闭；**v1.6.0 已发布（GitHub Release + crates.io 1.6.0，2026-11-28）**。L0 实测 1216 lib + 14 CLI，声明 1222 单测（`doc_metrics.py` 口径，含平台条件测试）。
- **已完成**：最近已关闭批次 UX-FIX-1222 7/7（归档只读按键提示、滚轮每格一行+批内合并、归档/远端 Ctrl-G 详情与路径修正、左右 pane/tab 独立历史栈+导航入栈+跳转真实导航评分、历史菜单 dd 需两次按键+标题提示、Ctrl+字母未处理组合不误触发普通动作+示例去除 C-i、FEAT-1/NAV-1/NAV-2/NAV-3 验收文档同步与用户手工验证标记入库）；此前 UX-FIX-1221 2/2；ACC-M15-REVISE 1/1；UX-FIX-1220 8/8；更早批次见 TASKS / NOTES / git log。
- **当前任务**：无（`docs/TASKS.md` 无未勾任务；RECENT 审计补登记与 DOCKER-AUDIT 完成后按 AGENTS §3 停止条件 4 输出收尾报告，不发版）。
- **下一步**：1) 无待执行任务；人工 deferred 项见下节，可随时补验后勾选（HELP-VIM HV-M、HELP-UX HX-M、Docker D-M、RECENT RC-M、归档预览 AP-M、归档元数据 AM2-2/3/4）；2) 发版仅在用户明确指令下按 PLAN §4 执行（须先写 Release 摘要 `docs/release-notes/v<x.y.z>.md`，缺摘要时 release job 失败）。
- **阻塞项**：无。人工 deferred 项不阻塞自动续轮（见下节）。
- **预算**：控制原则见 AGENTS §3（一轮一任务、只注入相关 SPEC 片段、同一任务 3 轮不过验收即 deferred、预算不足时按 MDO 落地并暂停）。
- **最近 L1 CI**：run `50795699566`（`3c45d48`，2026-12-21）queued，结论待异步核对（未写「全绿」；仅保留最近一条）。
- **L0 本地门禁**：`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo build`、`cargo test -- --test-threads=1`（1216 lib + 14 CLI 串行）、`python3 scripts/harness_check.py .`、`--version` / `--help` 全部通过（ARCHIVE-META-2 提交前：1216 lib + 14 CLI；本机 rustc 偶发 SIGSEGV/ICE，重试通过；`ux_fix_1220_6` 曾一次时序抖动，单跑通过）。

## 人工 deferred（不阻塞，可随时补验）

- 最近批次：UX-FIX-1222-7 Ctrl-O/W 等修复（ACCEPTANCE 354 行 2026-12-21 用户复验通过）、UX-FIX-1218 视觉/交互、FIX-21-M（foot+tmux HiDPI 图片）、PIMG-3（重启新 debug 二进制加载耗时）、IMGUX / IMGUX-FIX / IMGUX-FIX2/3/4 图片网格与翻页观感、PREVIEW-FIX / PP-8 / PP-8-S2 真实终端与 214MB PDF 视觉、SCROLL-FIX、FRE-INTEG / FI-6、FPUI-6 等。
- 长期项（TASKS 仍 deferred 5 项）：M91-6（1GB 断网验收）、M94-3（fuzz 24h）、I18N-4 / I18N-5、IME-FOCUS-4（真实桌面，X11 待测）。
- 已在本批关闭/移除：M11-6、FIX-9-CI、FIX-9-M1、GAP-3、M117-5、M40-4 + M94-2、UX-FIX-1219-M（2026-12-20 用户实测四项全过）、M85-1b（2026-12-20 用户裁决放弃，无成熟开源磁盘缓存方案）。
- 详细条目与实际状态以 `docs/TASKS.md` 中 `[deferred]` 与 `docs/ACCEPTANCE.md` 未勾项为准（ACCEPTANCE 未勾 78 项，以 `grep -c "\[ \]" docs/ACCEPTANCE.md` 实测为准）。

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
