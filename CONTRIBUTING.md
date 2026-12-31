<!-- Contributing guide (Chinese canonical); English: [CONTRIBUTING.en.md](CONTRIBUTING.en.md) -->

[中文](CONTRIBUTING.md) · [English](CONTRIBUTING.en.md) ｜ [README](README.md) · [用户手册](docs/GUIDE.md)

# 参与贡献

rvifm 采用 **harness 文档驱动** 的开发方式：需求、决策、任务与验收固化在仓库文档中，聊天记录与外部会话不是事实来源。本文是面向人类贡献者的精简入口；权威执行协议见 [AGENTS.md](AGENTS.md)，需求见 [docs/SPEC.md](docs/SPEC.md)，当前任务见 [docs/TASKS.md](docs/TASKS.md)。

## 1. 开发环境

- Rust（edition 2024；CI 覆盖 `ubuntu-latest` / `windows-latest` / `macos-latest`）。
- 推荐 VS Code + `rust-analyzer`，或纯命令行 + 任意编辑器。
- 本地门禁统一走 `scripts/l0.sh`（隔离 HOME、`CARGO_INCREMENTAL=0`、`-j 4`、测试 `--test-threads=1`）：
  - 前台：`scripts/l0.sh`；后台：`scripts/l0.sh --bg` + `scripts/l0.sh --status`；仅改动 `docs/*.md` 且代码树未变时可用 `scripts/l0.sh --doc-only`。
  - 迭代期可用 `CARGO_INCREMENTAL=0 cargo test -j 4 --lib <filter>` 定向快检，**不作提交依据**。
- 测试须隔离宿主环境变量（`HOME`、`TMUX`、`STY`、`EDITOR`、`SHELL`、`NO_COLOR` 等），CI 无 TTY，TUI 渲染使用 `ratatui::TestBackend`。
- 开发与 `cargo test` 使用 `frecency_data_dir()`（默认 `rvifm-dev` 或 `RVIFM_DATA_DIR`），不争用生产 frecency 存储。

## 2. 提交前门禁（L0，必须全过）

1. `cargo fmt --check`
2. 当前平台 `cargo clippy --all-targets -- -D warnings`
3. `cargo build`
4. `cargo test`
5. 可执行程序至少验证 `--version` / `--help`
6. 对应 `docs/ACCEPTANCE.md` 条目通过
7. `scripts/harness_check.py` 十六条全绿
8. `docs/TASKS.md` 与 `docs/STATE.md` 已同步

L0 全过后提交并 `git push`；格式 `<task-id>: <summary>`（如 `I18N-NAV-1: add bilingual README links`）。L1 远程 CI 异步运行，不阻塞下一任务，但跨平台敏感改动（`#[cfg(unix)]` / `#[cfg(windows)]` / `target_os` / CI workflow）必须等 L1 结论。

## 3. 任务与文档先行

- 从 `docs/TASKS.md` 取第一个未勾选任务，一轮只做一个任务、一次提交完成。
- **文档先行**：新增/变更行为先更新 `docs/SPEC.md` 或对应 `docs/*-CONTRACT.md` 并在 `docs/NOTES.md` 记 WHY；纯 bug 修复先在 NOTES 写复现步骤与根因；文档更新与任务登记不计入「相邻任务」。
- 完成后勾选 TASKS、更新 `docs/STATE.md`（中断恢复锚点）与 ACCEPTANCE；同一任务 3 轮不过验收即标 `deferred` 并继续下一任务。
- 外部需求/讨论稿按 AGENTS §8 蒸馏：REQ→SPEC、CUT→SPEC OUT_OF_SCOPE + NOTES、WHY→NOTES、SEQ→PLAN/TASKS、HOW→ACCEPTANCE，不复制聊天全文。
- 执行前先 `git status --short` 与 `git log -5 --oneline` 同步上游，避免基于陈旧快照推进。

## 4. 硬约束速览（详见 AGENTS §5）

- 项目名 / crate 名 / 二进制名统一 `rvifm`；定位是「参考 vifm，非 fork，非行为级兼容」。
- marks 由 frecency redb 实现，不设独立存储；`t` 标记（tag）与 mark 语义不同，必须保留。
- 不做 Vim 脚本引擎、插件系统、FUSE / archivemount、fzf / SQLite、内嵌视频播放；归档只读，不写成员、不嵌套递归。
- `pick` 纯只读、`record` 唯一写入入口；无后台守护进程或定时器。
- 动作驱动声明式键位：默认对齐 vifm（`yy`/`P`/`p`/`dd`），`PutMove` 与 `PutCopy` 独立 Action；TOML 分层 `prepend_keymap` / `append_keymap` / `keymap`。
- 图片预览走 `ratatui-image` 协议探测与 halfblocks 回退链，禁为特定终端写硬编码分支；文件打开默认系统 opener，可执行文件仅提示。
- 多标签从 M1 起是核心能力；撤销栈全局，`UndoableOp` 记录所属 tab 与路径；删除优先可恢复路径。

## 5. 文档与翻译

- **中文是唯一事实源**；`README.en.md` / `GUIDE.en.md` / `CHANGELOG.en.md` / `docs/COMPARISON.en.md` / `CONTRIBUTING.en.md` / `docs/SPEC.en.md` / `docs/CONTRACT-MATRICES.en.md` 均为派生英译，不作为验收依据，头部标 `Translated from @ <hash>, version <x.y.z>`，由 `harness_check.py` R16 校验。
- harness 执行协议（AGENTS / PLAN / TASKS / ACCEPTANCE / STATE / NOTES / REVIEW）不翻译；`docs/JOURNEY.md` 与 `docs/AI-COST-CASE.md` 不在 Agent 读写范围。
- 运行时界面语言经 `locales/<domain>.<locale>.toml` 扩展：默认 `LC_ALL`/`LANG` > `zh-CN`，`:lang [zh-CN|en-US|auto]` 热切换并持久化到 `locale.toml`，缺译回退中文（当前 `en-US` 覆盖 14 模块 154 项）。新增语言只需加资源文件，不改代码。
- 不主动发版：版本 bump、tag、GitHub Release、crates.io publish 只由用户明确指令发起。
