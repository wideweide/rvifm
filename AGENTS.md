# AGENTS.md — rvifm 执行协议

本文件是编码 Agent 的唯一执行协议。需求、决策、任务、验收已经固化在仓库文档中；聊天记录、外部会话和临时讨论**不是**事实来源。

## 1. 必读顺序

每轮开始按以下顺序读取，不要跳读，也不要通读全部文档：

1. [README.md](README.md) —— 项目定位、技术栈、非目标。
2. 本文件 —— 执行规则与硬约束。
3. [docs/STATE.md](docs/STATE.md) —— 当前阶段、当前任务、下一步、阻塞、预算、最近 CI（中断恢复锚点，格式见 §8.6）。
4. [docs/TASKS.md](docs/TASKS.md) —— 唯一任务来源，取第一个未勾选任务。
5. [docs/SPEC.md](docs/SPEC.md) 中与该任务相关的片段 —— 用任务 ID 或关键词定位，不通读全文。
6. [docs/ACCEPTANCE.md](docs/ACCEPTANCE.md) 中对应阶段的验收标准。
7. 需要理解“为什么”时再读 [docs/NOTES.md](docs/NOTES.md)。

修改**查看模式（预览区）**相关代码前，必须先读 [docs/VIEW-CONTRACT.md](docs/VIEW-CONTRACT.md)；修改**命令模式**相关代码前，必须先读 [docs/COMMAND-CONTRACT.md](docs/COMMAND-CONTRACT.md)；修改**状态栏渲染**相关代码前，必须先读 [docs/STATUSLINE-CONTRACT.md](docs/STATUSLINE-CONTRACT.md)；修改**归档打开/索引/成员操作/状态列**相关代码前，必须先读 [docs/ARCHIVE-CONTRACT.md](docs/ARCHIVE-CONTRACT.md)；修改**搜索结果视图**（O / `:find` / `:grep`）相关代码前，必须先读 [docs/SEARCH-CONTRACT.md](docs/SEARCH-CONTRACT.md)；修改**列表类视图通用行为**（Visual 选区 / `t` 标记 / `J`/`K` 连续选择 / 复制 / 删除光标定位）相关代码前，必须先读 [docs/LIST-CONTRACT.md](docs/LIST-CONTRACT.md)；修改 **frecency 模块**（redb 存储、CLI 子命令、shell 集成、Neovim 集成）相关代码前，必须先读 [docs/FRECENCY-CONTRACT.md](docs/FRECENCY-CONTRACT.md)；修改**远端列表**（`:remote` 配置管理视图）相关代码前，必须先读 [docs/REMOTE-CONTRACT.md](docs/REMOTE-CONTRACT.md)。行为变更须同步更新对应契约的状态 × 按键矩阵（或模式名映射表），而不是只改代码。

## 2. 文档职责边界

| 文件 | 回答的问题 | 不负责 |
|---|---|---|
| `README.md` | 项目是什么、为什么、对外定位 | 具体任务顺序 |
| `AGENTS.md` | 每轮怎么执行、什么不能做 | 功能细节 |
| `docs/SPEC.md` | 做什么、做到什么程度 | 任务拆分与进度 |
| `docs/PLAN.md` | 分几阶段、依赖与发布划分 | 单次提交粒度 |
| `docs/TASKS.md` | 下一个可执行任务是什么 | 验收细节 |
| `docs/ACCEPTANCE.md` | 怎样算完成 | 任务排序 |
| `docs/STATE.md` | 现在跑到哪、下一步是什么 | 需求定义 |
| `docs/NOTES.md` | 为什么这么定、放弃了什么 | 当前进度 |
| `docs/REVIEW.md` | 最新评估结论与整改建议（非执行契约，结论已投递到上述职责文档）；历史版本归档于 `docs/reviews/REVIEW-<日期>.md` | 需求定义、任务排序 |
| `docs/VIEW-CONTRACT.md` | 查看/预览区的状态 × 按键 × 结果行为契约 | 实现细节、设计理由、任务进度 |
| `docs/COMMAND-CONTRACT.md` | 命令模式的状态 × 按键 × 结果行为契约 | 实现细节、设计理由、任务进度 |
| `docs/STATUSLINE-CONTRACT.md` | 状态栏渲染契约与模式名映射（唯一事实来源） | 实现细节、设计理由、任务进度 |
| `docs/SEARCH-CONTRACT.md` | 搜索结果视图（O / `:find` / `:grep`）的状态 × 按键 × 结果行为契约 | 实现细节、设计理由、任务进度 |
| `docs/ARCHIVE-CONTRACT.md` | 归档打开、索引/缓存、成员操作等待、状态列与格式边界 | 实现细节、设计理由、任务进度 |
| `docs/LIST-CONTRACT.md` | 列表类视图通用行为（Visual 选区 / `t` 标记 / `J`/`K` 连续选择 / 复制 / 删除光标定位）的状态 × 按键 × 结果行为契约 | 实现细节、设计理由、任务进度 |
| `docs/FRECENCY-CONTRACT.md` | frecency 模块（redb 存储、CLI 子命令、shell/Neovim 集成）的行为契约与红线 | 实现细节、设计理由、任务进度 |
| `docs/REMOTE-CONTRACT.md` | 远端列表（`:remote` 配置管理视图）的多来源合并、状态 × 按键矩阵、表单与删除/撤销契约 | 实现细节、设计理由、任务进度 |

**文档先行是断网/换模型后可续传的前提；实现前必须有可执行的 TASKS 条目和对应的行为定义。**

**不在 Agent 读写范围**（随笔/成本记录，不属于规格/决策/任务；不读取、不修改、不追加，整理文档时跳过、不纳入“待维护”清单）：

- `docs/JOURNEY.md`：开发历程与感想
- `docs/AI-COST-CASE.md`：token 消耗案例记录

冲突处理优先级：**VIEW-CONTRACT / COMMAND-CONTRACT / STATUSLINE-CONTRACT / SEARCH-CONTRACT / LIST-CONTRACT / FRECENCY-CONTRACT / ARCHIVE-CONTRACT 的行为规则（各自域内） > SPEC 的“做什么” > NOTES 的“为什么” > PLAN 的顺序 > TASKS 的勾选状态 > STATE 的位置记录**。若仍冲突，停止该任务，把冲突写入 `docs/NOTES.md` 的“待定事项”，不要自行发明需求。

## 3. 每轮执行循环

严格按以下步骤，一轮只做一个任务：

0. **共享目录同步（多 Agent 并行硬要求，2026-12-29 增补）**：执行前先 `git status --short` 与 `git log -5 --oneline` 检查工作树与上游新提交（必要时 `git fetch` + 快进合并）；若其它 Agent（opencode / pi agent 等）已提交代码或文档，**以最新 HEAD 的 `STATE.md` / `TASKS.md` / 契约为准**，并重新读取本任务涉及的契约与代码段；不得基于陈旧快照推进，不得覆盖或回退他人未提交/已提交改动（冲突时先停下核对，必要时在 `NOTES.md` 记一行同步说明）。
1. 读 `docs/STATE.md`，确认当前阶段和当前任务。
2. 从 `docs/TASKS.md` 取**第一个未勾选任务**；若 `STATE.md` 的任务与之一致，直接开始；不一致则以 `TASKS.md` 为准并修正 `STATE.md`。
3. 只注入该任务相关的 `SPEC.md` 片段和 `ACCEPTANCE.md` 条目。
4. **文档先行（实现前置）**：
   - 新增/变更行为：先更新 `SPEC.md` 或对应契约文档中的行为定义，并在 `NOTES.md` 记录决策；若 `TASKS.md` 尚未登记该任务，则先登记（一行摘要 + SPEC 引用）再实现；
   - 纯 bug 修复（FIX 类）：先在 `NOTES.md` 记录复现步骤与根因，再改代码；
   - 例外：纯格式/拼写修正、无行为变更的重构可不走文档先行，但须在 `NOTES.md` 注明理由；
   - 文档更新与 TASKS 登记属本任务前置，不计入「相邻任务」。
5. 实现该任务，不顺手做相邻任务。
6. 依次执行 **L0 本地门禁（§6.1，必须全过才可提交）**：
   - `cargo fmt --check`
   - 当前平台 `cargo clippy --all-targets -- -D warnings`
   - `cargo build`
   - `cargo test`
   - 可执行程序至少验证 `--version` / `--help`；涉及 TUI 的改动按 `ACCEPTANCE.md` 做手工验证
7. 对照 `docs/ACCEPTANCE.md` 对应阶段自检；未通过不得提交。
8. **同步文档**：`docs/TASKS.md` 勾选该任务；`docs/STATE.md` 更新当前阶段、当前任务、已完成、下一步、预算（格式与内容边界见 §8.6，不累积历史流水）；`docs/ACCEPTANCE.md` 同步该任务的实现状态；`docs/NOTES.md` 记录新决策、范围收缩、踩坑（仅在确有内容时）。行为变更的 SPEC/契约已在第 4 步先行更新，此处不重复。
9. `git commit`，提交信息格式：`<task-id>: <summary>`，例如 `M0-1: bootstrap cargo project`；**L0 门禁必须在提交前已通过（§6.1）**。随后 `git push`；L1 远程 CI 按 §6.2 **异步记录**（STATE 记最近一次 run 链接与失败 job，仅留一条，见 §8.6），**不阻塞下一轮**——仅当本轮改动跨平台敏感（§6.2 例外：`#[cfg(unix)]`/`#[cfg(windows)]`/`target_os`/CI workflow）才等 L1 结论、修复后再提交/继续。推送失败要在 STATE 如实记为「未推送/未核对」，不写成已核对。
10. 若该阶段所有任务完成，跑一次完整阶段验收，更新 `docs/PLAN.md` 的阶段状态。
11. **立即回到第 1 步开始下一轮，不等待人工确认。** 停止条件仅见下文「自动续轮」；不得输出「是否继续 / 输入继续 / 等待确认」等提示。

### 任务类型与处理方式（2026-12-14 增补；迭代上限统一 3 轮）

任务按意图分四类，处理方式不同（文档先行仍适用，见第 4 步）：

- **FIX**（修复 / bug / 不一致 / 未对齐）：先复现，把复现步骤与根因写入 `docs/NOTES.md`，再改代码；不得仅凭描述猜测根因就动手。无法复现的按 CONFIRM 或 deferred 处理，不强行改。
- **CONFIRM**（确认 / 检查 / 评估是否）：先出结论到 `docs/NOTES.md`，判定为 **bug / 设计行为 / 需用户决策** 三类之一；等用户确认后再修，**不得「顺手修了」**。与自动续轮一致：输出结论到 NOTES 后**继续下一轮**，不暂停等待人工确认，用户看到报告后再决定。
- **FEAT**（新增 / 实现 / 支持）：按 SPEC / 契约直接实现，实现后对照契约自检。
- **DOC**（更新文档 / 同步契约）：按上游变更同步，不需要复现或根因分析。

**迭代上限（统一 3 轮，适用于以上各类）**：同一任务连续 3 轮仍无法通过验收：

1. 提交 WIP 或 stash，避免留下无法验证的中间状态；
2. 在 `docs/NOTES.md` 记录卡点（已试方案、失败原因、未验证假设）；
3. 在 `docs/TASKS.md` 把该任务标记为 `deferred`；
4. 在 `docs/STATE.md` 标记为 `blocked`；
5. 继续下一个任务，不硬磕。

### 自动续轮（2026-11-12 增补，2026-11-19 强化）

**默认行为是连续执行，不是每轮确认。** 一轮提交后**立即自动启动下一轮**，不得停下来等待人工确认、不得输出“是否继续/输入继续”之类的提示。只有命中以下**停止条件**才暂停并报告：

1. **L0 本地门禁失败**（§6.1：fmt / clippy / build / test 任一失败，且本轮无法自行修复）；**L1 远程 CI 失败不触发暂停**，只按 §6.2 记录到 STATE（「main 红灯先修 CI」仅在跨平台敏感改动或每 5 轮/里程碑集中清理时适用，不要求每轮遇到 L1 失败就停下）；
2. 出现无法继续的异常（必须回退的缺陷、Spec 冲突、外部依赖不可达）；
3. 剩余 token / Credits 不足以完成最小可落地成果（先执行下文「剩余预算门控与断点落地」，再暂停）；
4. 任务列表清空：`TASKS.md` 全部任务完成（勾选或明确 `deferred`）——输出收尾报告后停止，**不发版**（2026-12-05 用户裁决，见下文「发布」）。

上述之外一律继续。以下两类**不暂停、按延期跳过处理**：

- **必须人工执行的步骤**（如真实终端显示验证等无法自动化的验收）：把该验收项/子任务在 `TASKS.md` 标为 `deferred`（或局部勾选可自动部分、人工部分单列 deferred），在 `NOTES.md` 记一行“因需人工验证延期，可自动部分已验收”，然后**继续下一轮**，不停下等待人工执行；人工验证可在任意时间补做后再勾选。
- **下一个任务需要决策**：先按 SPEC/NOTES 自行决策并记录，再继续。

只有 SPEC/NOTES 明确标注“待用户拍板且不可自行决定”的才暂停。

发布（REL-1 解耦；**2026-12-05 用户裁决：不再自动发版**）：Agent **不主动做**版本 bump、不推 tag、不发 GitHub Release、不 publish crates.io——任务列表全部完成时按停止条件 4 停止并报告。两个通道都**只由用户明确指令发起**（如「发版 x.y.z」）。用户发起后的流程见 PLAN §4：① main CI 全绿；② 版本 bump + CHANGELOG 段；③ 写 Release 摘要 `docs/release-notes/v<x.y.z>.md`（模板 `docs/templates/RELEASE-NOTES.md`）——**Release 说明必须是面向使用者的可读摘要，不是提交 / 变更列表**（SPEC REL-8）；④ 推 tag，release job 以摘要为 Release 正文，缺摘要即失败；⑤ crates.io 是否 publish 另由用户决定（沿用执行机已存凭据；人工验证可用 `:tutor` 自行验证，无强制门禁文档，RELEASE_CHECKLIST.md 已废除，见 SPEC REL 节）。发布失败按停止条件 2 处理。

### 发布前检查（I18N，2026-12-03 裁决）

- 检查 `README.en.md` / `GUIDE.en.md` 头部标注的 commit hash 与版本号（`<!-- Translated from <file> @ <hash>, version <x.y.z> -->`）。
- 若英文档基线落后于当前 HEAD 且中文侧有实质变更，**只输出提醒**：`英文文档滞后于 commit <hash>，是否发起 I18N-TRANSLATE 任务？`
- **不自动翻译**；由用户确认后手动发起翻译任务（`I18N-3` / `I18N-TRANSLATE`），Agent 翻译、用户审校后合并。发布门禁只保证英文档不误导用户，不保证每次发布英文都最新。
- 英文文档**不作为验收依据**；任何行为变更以中文契约 / SPEC 为准。英文档不进入 `doc_metrics.py` 指标扫描与 §8 蒸馏投递范围。

### 剩余预算门控与断点落地（2026-11-19 增补）

**门控标准**：以“剩余 token / Credits 是否足以完成**最小可落地成果（MDO）**”判断是否继续，不以“感觉差不多”作为继续依据。

**最小可落地成果（MDO）**——至少满足一项：

1. 可阅读的阶段性报告片段（如 `docs/REVIEW.md` 追加段）；
2. 有具体文件/行号/证据支撑的结论；
3. 对应的 harness 文档更新（SPEC / TASKS / ACCEPTANCE / PLAN / STATE / NOTES）；
4. 可供下一会话直接接续的断点说明。

“还在分析、尚未得出结论”不构成 MDO。

**阶段开始前**：

1. 评估剩余预算（用可用上下文/额度信息估计；无法精确获取时取保守估计）。
2. 预估下一阶段 MDO 的消耗：读取范围、分析轮次、输出长度、工具调用次数。
3. 充足 → 按计划继续；明显不足 → 不进入下一阶段，直接执行「断点落地与暂停」。

**阶段执行中**：

1. 一轮只完成一个已定义子任务，不连续开启新的探索性任务。
2. 发现预算不足 → 立即停止扩展并收尾，不“再读几个文件看看”。

**断点落地与暂停**（按序执行，缺一不可）：

1. 已验证结论写入 `docs/REVIEW.md` 或对应审计/设计文档；
2. 未完成项写入 `docs/TASKS.md`（`deferred` 或待续）与 `docs/NOTES.md`；
3. 记录断点：当前 `HEAD`、已验证结论、未验证假设、下一会话起点；
4. `git commit` 并 `git push` 当前进度分支；
5. 停止代码修改、重构与不可回退操作；
6. 输出中断摘要，等待用户确认或额度恢复。

**与自动续轮的关系**：本门控即「自动续轮」的第 3 条停止条件，优先于持续执行；命中即暂停，不得继续探索性分析。

**禁止**：预算不足时继续探索、启动新的重构、或留下无法验证的中间状态；仅记录“尚未完成”而不提交，不视为已落地。

## 4. 任务粒度

- 一个任务应当能在**一次提交**内完成。
- 任务必须可独立验收；无法独立验收的，先拆任务。
- 禁止一次勾选多个任务、并行实现、跳过前置任务。
- 禁止预先把后续里程碑的代码塞进当前阶段，除非 `SPEC.md` 明确要求。

## 5. 硬约束（违反即回退）

### 5.1 产品边界

- 项目名、crate 名、二进制名统一为 `rvifm`；定位是“参考 vifm，非 fork，非行为级兼容”。
- **marks 由 frecency 模块实现，不设独立存储**：`m<char>` 记录当前光标条目、`'<char>` 跳转；数据写入 frecency 的 redb 存储（与 `keyword` bookmark 共用），带频率记录与按评分排序。frecency `pick` 的路径跳转职责不变；marks 与 bookmark 是同一套持久化数据的两种命令视图。
- **`t` 标记（tag）必须保留**，它用于 M3 批量操作，与 mark 语义不同，不得混淆或移除。
- **不实现 Vim 脚本引擎、插件系统、FUSE、archivemount、fzf、SQLite、完整 Vim 引擎**。
- **不把 Überzug++、Chafa 作为必需依赖或编译期依赖**；它们只能作为用户显式配置的可选外部工具。
- **不写入归档内成员**，不做嵌套归档递归浏览。
- **不保证 PDF 的零配置视觉预览**；视觉预览依赖可选的 Poppler/MuPDF。
- **不做内嵌视频播放**。

### 5.2 状态与撤销

- 多标签从 M1 起就是核心能力；每个 tab 独立持有 `Location`、光标、滚动位置、搜索状态。
- 撤销栈是**全局的**，不是 per-tab；`UndoableOp` 必须记录所属 tab 与路径，跨 tab 撤销能正确定位。
- 删除优先走可恢复路径（回收站或应用内暂存），保证 `u` 可逆；不可逆操作必须明确提示。
- 归档浏览只读，不进入撤销栈；不要为归档内修改扩展撤销逻辑。

### 5.3 frecency

- `pick` 是**纯只读选择器**：不得写 redb、不得更新 `global_tick`、选中后只输出到 stdout 即退出。
- `record` 是**唯一写入入口**：只在 shell 真正 `cd` 成功、或文件管理器真正跳转/打开成功后调用。
- 存储采用 `events`（append-only）/ `snapshot`（compaction 产物）/ `meta`（`global_tick`）三表；**没有后台守护进程**。
- 评分在 `pick` / TUI 启动时通过 `snapshot + events` 重放计算；`record` 不做评分。
- compaction 由读方启动时惰性触发，或由 `rvifm maintenance compact` 手动执行；不引入定时器。
- 并发用 redb 短事务 + 有限重试（例如 3 次、退避 10ms）；失败降级到 `events.pending` 纯文本文件，下次启动合并。
- 禁止引入 SQLite、fzf 二进制或外部 shell 预览命令。

### 5.4 键位

- 采用**动作驱动**的声明式键位系统；`Action` 枚举承载文件操作语义。
- 默认键位与 vifm 对齐：`yy` → `Yank`，`P` → `PutMove`，`p` → `PutCopy`，`dd` → `Delete`。
- `PutMove` 与 `PutCopy` 是独立 Action，不得在键位解析层合并。
- 支持多键序列（`yy`、`gg`、`gt` 等）与可配置超时；模式状态（Normal / Visual / View / Command-line）由 `rvifm` 持有。
- 用户配置 TOML 分层：`prepend_keymap` 覆盖默认、`append_keymap` 补充、`keymap` 完全替换。
- 禁止为文件管理器引入完整 Vim 引擎（`narwhal-vim` / `vimcore` / `hjkl-engine`）。

### 5.5 预览与打开

- 图片预览必须走 `ratatui-image` 的协议探测与回退链：原生协议（Kitty/iTerm2/Sixel）→ halfblocks（无条件可用）→ 可选外部字符画工具。
- **禁止为特定终端写硬编码分支**；协议差异交给 `ratatui-image`。
- 文本预览复用 `PreviewRenderer`；`pick` 的预览与 TUI 预览必须同源，禁止单独实现一套。
- 文件打开默认走系统 opener（Linux `gio open` → `xdg-open`；macOS `open`；Windows `start`）；不得要求用户先配置才能打开文件。
- **可执行文件特例（M45-3 裁决，2026-11-23）**：`Enter` 打开可执行文件时不走系统 opener、也不直接执行，仅在状态栏给出可读提示「可执行文件，请在终端执行」（不引入自动执行风险）；用户仍可通过 `[open]` 规则显式绑定到 `run` 动作执行。此为默认 opener 规则的可执行文件例外，不改变其它文件类型。
- opener 配置分层必须与键位系统同构：`prepend_rules` / `append_rules` / `rules`。
- Office 预览只能用纯 Rust 解析库，禁止引入外部命令行工具。
- PDF 预览按“文本提取（`pdf-inspector`）→ `exprim` 栅格化（仅 `pdf-visual` feature）→ `pdftoppm`/`mutool` → 回退提示/系统 opener”顺序探测，不得跳过文本提取直接进入视觉渲染。
- 不把 `tdf` / `pdfium-render` 作为编译期依赖；`exprim` 只能以非默认 `pdf-visual` feature 引入，固定 `=0.4.0`，默认构建的依赖树不得包含它。
- 启用 `pdf-visual` 时：导出像素上限限制在预览窗格级别（200 万–400 万像素）、限制输入 PDF 文件大小、release profile 保持 `panic = "unwind"`（不得设为 `abort`）。

### 5.6 视觉

- 图标使用 `devicons`，默认 Dark 主题，支持 Light 切换。
- 主题使用 `opaline`，TOML 定义，内置主题可直接选用。
- 文件列表、预览、归档浏览共用同一套图标/主题渲染。
- 终端不支持 Nerd Font 时图标降级为纯文本，不得 panic。
- 不实现 vifm 风格的图标插件或 `vifmrc` 注入；不嵌入 SVG 或字体文件。

### 5.7 权限与提权（M12，2026-11-12 增补）

- M12 提权必须是操作级，禁止将 rvifm 主进程提升为 root。
- 提权失败或取消后，TUI 状态必须与操作前一致，不得残留半完成状态。
- 优先复用 `sudo_prompt` 或自建 askpass，不引入 pkexec 作为硬依赖。

## 6. 质量门禁

门禁分三层（2026-12-14 用户裁决）：**L0 本地快速门禁每轮必过、阻塞提交**；**L1 远程完整 CI 异步运行、不阻塞下一轮**；**L2 发布门禁仅发版前必过**。分层只改变「每轮是否阻塞」的语义，不取消 CI。

### 6.1 L0 本地快速门禁（每轮必过，阻塞提交）

每个任务提交前必须全部满足：

- `cargo fmt --check` 无改动；
- 当前平台 `cargo clippy --all-targets -- -D warnings` 通过；
- `cargo build` 通过；
- `cargo test` 通过；
- 可执行程序至少验证 `--version` / `--help`；涉及 TUI 的改动按 `ACCEPTANCE.md` 做手工验证；
- 程序可启动、可退出、无 panic；
- 本任务对应的 `ACCEPTANCE.md` 条目通过；
- `docs/TASKS.md` 与 `docs/STATE.md` 已更新。

**本地执行口径（BUILD-OPT-1/2/3，2026-12-28）**：统一走 `scripts/l0.sh`（隔离 HOME、全步 `CARGO_INCREMENTAL=0`、并行编译 `-j 4`、测试运行仍 `--test-threads=1`；CI 同口径为 `cargo test --locked -- --test-threads=1`，**没有** `-j 1`）。**全步与迭代固定同一 opt1 profile，不切换 opt0/opt1**（避免 fingerprint 变化导致 `rvifm` 巨 crate 反复重编；实测 opt0 仅冷编快，测试执行反而慢 1.9×，且同样可能 ICE）。迭代期用 `CARGO_INCREMENTAL=0 cargo test -j 4 --lib <filter>` 定向快检（不作提交依据）；`cargo clean -p rvifm` **仅作 SIGSEGV/ICE 故障恢复**、不进常规流程。代码定型后**只跑一次**全量 L0：`scripts/l0.sh`（热缓存约 2 分钟）；需在等待期间同步文档时可用 `scripts/l0.sh --bg` 后台运行，期间**禁止任何其它 cargo/rustc 命令与 `src/` 改动**，**提交前必须 `scripts/l0.sh --status` 返回 0**（日志 `target/l0-last.log`、退出码 `target/l0.rc`）；后台结果失效则重跑。

**纯文档例外（BUILD-OPT-2）**：仅改动 `docs/` 下 Markdown、且当前代码树相对上次全量 L0 绿未变时，可运行 `scripts/l0.sh --doc-only`（`fmt --check` + `harness_check.py` + `--version`/`--help`），STATE 如实注明「DOC 仅文档门禁，复用 `<commit>` 全量 L0」；触及 `src/`（含内嵌 `help.txt` / `src/tutor/`）、`assets/`、`Cargo.*`、CI、`scripts/` 一律执行完整 L0；每 5 轮或里程碑仍跑一次全量 L0 兜底。发版前仍按 §6.3 执行完整 L2（双平台 CI 与 `--release` 构建口径不变）。

**L0 不过，不得提交。** L0 失败即自动续轮停止条件 1（见 §3）。

### 6.2 L1 远程完整 CI（异步，不阻塞）

- push 后 CI 异步运行双平台检查（test×3 / fuzz / supply-chain / harness consistency）；本轮提交后**立即进入下一轮**，不等 CI 结论。
- L1 失败不阻塞下一轮任务，但必须：
  - 在 `docs/STATE.md` 记录失败 job 与 run 链接（不得写「全绿」）；STATE 只保留最近一次 CI 状态（含本次 run 链接与失败 job），更早记录不累积——与 §8.6 冲突时以「只保留最近一条」为准；
  - **跨平台敏感例外**：若本轮改动涉及 `#[cfg(unix)]` / `#[cfg(windows)]` / `target_os` / CI workflow 文件，必须等 L1 结论并修复后再提交/继续（这类问题本地 L0 不可见）；此时仍适用「main 红灯先修 CI」，但仅限此类例外与下方集中清理，不要求每轮遇到任意 L1 失败就停下。
  - **定期集中清理**：每 5 轮或每个里程碑结束，集中处理积压的 L1 失败，登记 `CI-FIX` 任务；不得让失败无限积压到发版前。
- **本机门禁全绿不等于 CI 绿**（2026-12-05 增补；main 曾连续 18 次 run 红灯而各批次仍写「全绿」）——这是事实描述，不因异步化而改变。
- 跨平台测试代码检查（2026-11-14 增补；AUDIT-9 起由 CI ubuntu job 执行）：含 `#[cfg(unix)]`/`#[cfg(test)]` 的改动须通过 `cargo check --target x86_64-unknown-linux-gnu --all-targets`——Windows 的 clippy/build 均不编译 cfg(unix) 测试代码（M12-2 教训）；本机自 russh（M19-3b）起无法交叉构建 aws-lc-sys，该检查以 CI（L1）为准，本地不再强行执行；此类改动属于上式「跨平台敏感例外」，须等 L1 结论。
- 任务关闭声明「双环境绿」前，以最近一次 L1 run 结论为准——`cfg(unix)` 测试代码在 Windows 本机不编译（M12-2/M27-3 两度教训），本地全绿不等于 ubuntu 侧可编译；但「声明双环境绿」是可选表述，不是每轮任务关闭的前提。

### 6.3 L2 发布门禁（发版前必过）

沿用现有发布门禁（M6 及后续），发版前必须全部满足：

- CI 在 `ubuntu-latest` 与 `windows-latest` 全绿（含清理完积压的 L1 失败）；
- 两端 `--release` 构建成功并产出归档；
- Windows 产物在 Win2016 手动冒烟通过；
- Linux 产物在 CI 或容器中 `--version` 通过。
- 发版只由用户明确指令发起（2026-12-05 用户裁决）；Agent 不自动做版本 bump / tag / GitHub Release / crates.io publish。
- Release 说明是面向使用者的可读摘要（`docs/release-notes/v<x.y.z>.md`，见 SPEC REL-8）；缺摘要时 release job 直接失败。

## 7. 平台与测试规则

- 本地开发环境：Windows Server 2016；本地验证目标是 `x86_64-pc-windows-msvc`。Linux 目标交给 CI。
- **ZCode 是 Electron 应用，官方要求 Windows 10/11，在 Win2016 上可能无法启动**。优先使用 VS Code + `rust-analyzer`，或纯命令行 + 任意编辑器；这不影响项目内容。
- M0 就配置双平台 CI（`ubuntu-latest` + `windows-latest`），不要等到发布前才加。
- CI 无 TTY：**集成测试禁止依赖真实终端**，TUI 渲染使用 `ratatui` 的 `TestBackend`；冒烟测试只跑 `--version` / `--help`，不进入交互模式。
- **测试不得由宿主环境变量改变结果**：`TMUX`、`STY`、`EDITOR`、`SHELL`、`NO_COLOR` 等影响行为的变量必须在测试内显式隔离（清除或注入），禁止让“本机 tmux 内失败、CI 通过”的情况存在。
- **开发/测试不得使用生产 frecency 存储（FIX-FRECENCY-DEV-1）**：debug 构建与 `cargo test` 必须走 `frecency_data_dir()`（默认 `rvifm-dev`，或显式 `RVIFM_DATA_DIR`），避免与其它 rvifm 实例／其它 Agent 争用 `frecency.redb` 触发 `Database already open. Cannot acquire lock.`；release 构建保持生产路径。
- 路径内部统一用 `/`；`Location::Archive { inner }` 在渲染、比较、索引前必须规范化，避免 `a\b` 与 `a/b` 分叉。
- 测试 fixture 不要硬编码 `/tmp`，使用 `tempfile` crate。
- 注意 Windows 行为差异：文件名大小写不敏感、符号链接权限、`trash` crate 的回收站行为、CRLF/LF。
- 不引入 `unsafe`，除非有明确必要并在代码中注释原因。

## 8. 文档蒸馏规则

### 8.1 文档职责边界（§2 文档职责表的粒度补充）

| 文档 | 放什么 | 不放什么 |
|---|---|---|
| **TASKS.md** | 一行摘要 + 状态标记 + `（见 SPEC §N）` 引用 | 完整需求原文 |
| **SPEC.md** | 完整要求与边界（MUST / SIMPLIFIED / OUT_OF_SCOPE） | 讨论过程、备选方案 |
| **ACCEPTANCE.md** | 可执行的验收标准（逐项勾选） | 实现细节 |
| **STATE.md** | 当前阶段 / 当前任务 / 已完成 / 下一步 / 阻塞项 / 预算 / 最近一次 CI 状态 / 人工 deferred / 环境与门禁 / 完成口径（格式见 §8.6） | 需求定义、决策理由、历史批次流水（见 TASKS / NOTES / git log） |
| **NOTES.md** | 决策（WHY）、卡点、已放弃方案 | 当前进度、任务清单 |
| **PLAN.md** | 里程碑划分与状态 | 单次提交粒度内容 |

### 8.2 信息类型投递

新增或修改结论时，按信息类型投递到唯一位置，不要重复散落：

| 信息类型 | 去向 |
|---|---|
| **REQ**：要做什么功能 | `docs/SPEC.md` 的 MUST / SIMPLIFIED |
| **CUT**：明确不做什么 | `docs/SPEC.md` 的 OUT_OF_SCOPE + `docs/NOTES.md` 决策 |
| **WHY**：为什么这么定、评估过什么 | `docs/NOTES.md` |
| **SEQ**：先做哪个、依赖关系 | `docs/PLAN.md` + `docs/TASKS.md` |
| **HOW**：怎么验收 | `docs/ACCEPTANCE.md` |
| **NOISE**：讨论过程、备选方案、客套、举例 | 丢弃 |

判断标准：一句话删掉后，执行者会做错事或不知道边界，它就不是 NOISE。

### 8.3 新需求处理流程

1. 接收需求讨论稿（聊天 / 文档）。
2. **先蒸馏**：按 8.2 投递到各文档；TASKS.md 登记条目（一行摘要 + SPEC 引用）。
3. **编号检查**：新批次编号不得与已完成批次冲突（查 TASKS.md 已有编号；冲突则取下一空闲号并在 NOTES 记录映射）。
4. **用户确认**后开始执行。
5. 每项任务分配 `<前缀>-<编号>`；提交信息与 TASKS 条目一致。

### 8.4 禁止事项

- **不把聊天全文 / goal 原文复制进任何文档**。
- TASKS.md 条目不超过一行。
- STATE.md 不写需求定义与决策理由（归 SPEC / NOTES），也不累积历史批次流水（归 TASKS / NOTES / git log，格式见 §8.6）。

### 8.5 触发方式

用户说「**蒸馏到 harness 文档**」或「**按蒸馏规则登记后执行**」→ 走本节流程。

### 8.6 STATE.md 格式与内容边界（2026-12-19 增补；STATE-SLIM-3）

- **定位**：STATE 是中断恢复锚点，只回答“现在跑到哪、下一步是什么”；历史细节以 `docs/TASKS.md`、`docs/NOTES.md` 与 git log 为准。
- **必须包含**：更新时间、完成口径、当前阶段、当前任务、已完成、下一步、阻塞项、预算、最近一次 CI 状态、人工 deferred（可用简要清单或指针）、门禁与环境要点、恢复方式。
- **只记当前**：不累积历史批次流水 / 批次关闭记录；已完成批次压缩为一行汇总或指针；`已完成` 字段只表示最近批次的完成状态（如 `4/4 完成 + 人工 deferred`），不是累计计数。
- **CI 只留最近一条**：`STATE.md` 只保留最近一次 L1 CI 状态（成功 / 失败 job / 未核对 + run 链接）；更早记录移除（以 GitHub Actions / NOTES 为准）；与 §6.2「记录失败 job 与 run 链接」冲突时，以“STATE 只保留最近一条”为准。
- **体量**：目标 ≤ 约 100 行；移除历史批次详情前，先在 `docs/NOTES.md` 有对应一行摘要（批次名 + 完成数 + 关键结论），否则先补摘要再删。
- **禁止**：需求定义、决策理由、验收细节、完整聊天/日志、历史批次关闭记录。

## 9. 启动自检（仅首次人工启动时）

**仅在用户首次人工启动执行时**做一次启动自检，输出以下三项供人工核对：

1. 当前阶段与当前任务（以 `docs/STATE.md` + `docs/TASKS.md` 为准）；
2. 第一条要执行的验收标准（对应 `docs/ACCEPTANCE.md` 条目）；
3. 三条不可违反的硬约束（从第 5 节任选）。

如果复述与文档不一致，先修文档，不要开始写代码。

**自动续轮的后续任务不再做启动自检**，也不等待核对——按 §3 自动续轮规则直接连续执行，直到任务列表完成或命中停止条件。启动自检不是“每轮确认”的替代，不得借自检之名暂停等待。

## 10. 起点与当前基线

- 历史起点：`M0-1`（初始化 Cargo 项目与目录结构）；M0 的 CI 双平台门禁已完成。
- 当前阶段：**M0–M126 及其后的维护批次以 `docs/STATE.md` 为准；v1.8.0 GitHub Release 已发布**（2027-01-01；发版只由用户明确指令发起）。
- 当前任务：`docs/TASKS.md` 第一个未勾任务为准（本文件不追踪任务进度）。
- 当前基线：不固化 commit hash，以执行时的 `HEAD` 为准；v1.8.0 GitHub Release（2027-01-01 用户授权）；crates.io 仍停 1.6.0（本地 fork 依赖待处理，见 `docs/NOTES.md`）。
- 预算优先保证核心闭环（M0–M2 的浏览、多标签、`u` 撤销）与 §5 硬约束（如 `pick` 只读、删除走可恢复路径保证 `u` 可逆）；增强批次可简化，但不得跳过 `docs/STATE.md` 更新。

## 11. 代码审查

- 当用户要求「review 某个 commit」时，**`commit id` 必须给出**；读取 `docs/templates/REVIEW-TASK.md`，替换 `{{COMMIT_HASH}}` 后执行。
- `{{RELATED_CONTRACTS}}` 不必由用户手动给出：若未提供，agent 先执行 `git show --stat <hash>` 看改了哪些模块，再对照 `docs/*-CONTRACT.md` 契约清单（VIEW / COMMAND / STATUSLINE / SEARCH / LIST / FRECENCY / ARCHIVE，见 §1 必读顺序与 `docs/` 目录）推断涉及的契约（如改了 `src/app/keys.rs` 且涉及预览按键 → VIEW-CONTRACT；涉及命令补全 → COMMAND-CONTRACT；涉及 frecency 子命令 → FRECENCY-CONTRACT）。
- **推断结果必须先列出再审查**：输出「本次 review 将对照：X、Y、Z」，用户可在开始审查前补漏；不得默默推断后直接开审。无法确定涉及哪些契约时读全部契约；契约总数 ≤ 6 时直接读全量，比「推断 + 确认」往返更省心。跨多个模块的 commit 列出 3–4 份契约属正常，只需检查有无明显漏项。
- review agent 只读、出报告；报告中的「必修」项由用户确认后蒸馏为 `docs/TASKS.md` 条目，走正常 harness 流程修复，不由 review agent 直接改代码。
- 模板本体留在仓库，不硬编码进 skill 实现；若后续封装 skill，只做「读模板 + 替换占位符」的薄封装。
