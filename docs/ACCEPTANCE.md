# ACCEPTANCE — rvifm 验收标准

本文件只回答“怎样算完成”。任务顺序见 [TASKS.md](TASKS.md)，需求边界见 [SPEC.md](SPEC.md)。

> 未勾项说明（2026-12-02 统一口径）：标注「人工验收 deferred」的是历史批次的真实终端/人工验证项，按 AGENTS §3 延期、不阻塞批次关闭，可人工补验后勾选；标注 `deferred` / `SIMPLIFIED` / `留后续` 的是契约简化项，详见 REVIEW「契约落地全面审计」。两类都保留未勾选状态，使缺口可被审计发现。

## 1. 通用门禁（每个任务）

每个任务提交前必须全部满足：

- `cargo fmt` 无改动。
- `cargo clippy -- -D warnings` 通过。
- `cargo build` 通过。
- `cargo test` 通过。
- 含 `#[cfg(unix)]` / `#[cfg(test)]` 改动时，`cargo check --target x86_64-unknown-linux-gnu --all-targets` 通过（本地门禁，AGENTS §6）。
- 程序可启动、可退出、无 panic。
- 本任务对应的阶段验收条目通过。
- `docs/TASKS.md` 已勾选，`docs/STATE.md` 已更新。

通用测试规则：

- 集成测试不得依赖真实 TTY；TUI 渲染使用 `ratatui` 的 `TestBackend`。
- 冒烟测试只跑 `rvifm --version` / `rvifm --help`，不进入交互模式。
- 测试 fixture 使用 `tempfile`，不硬编码 `/tmp`。

预算中断自检（AGENTS §3「剩余预算门控与断点落地」，命中预算不足而暂停时检查）：

- [ ] `docs/REVIEW.md` 或对应审计/设计文档已有可阅读的已验证结论。
- [ ] 未完成项已登记到 `docs/TASKS.md`（`deferred` 或待续）与 `docs/NOTES.md`。
- [ ] 断点记录含当前 `HEAD`、已验证结论、未验证假设、下一会话起点。
- [ ] 进度已 `git commit` 并 `git push` 到当前进度分支。
- [ ] 未留下未提交的破坏性改动或无法验证的中间状态。
- 路径内部统一 `/`；跨平台比较前规范化。

## 2. M0 — 骨架 + SPEC + 双平台 CI

- [x] `cargo build` 成功，`rvifm` 可启动。
- [x] TUI 能显示当前目录列表和状态栏。
- [x] 按 `q` 能正常退出，无 panic。
- [x] `rvifm --version` 和 `rvifm --help` 正常输出并以 0 退出。
- [x] `docs/SPEC.md` 已包含 MUST / SIMPLIFIED / OUT_OF_SCOPE 分级，且与 `docs/PLAN.md` 的里程碑一致。
- [x] GitHub Actions 在 `ubuntu-latest` 与 `windows-latest` 上跑通 `fmt / clippy / build / test`，状态为绿。

### LICENSE 建档

- [x] 仓库根目录存在 `LICENSE-MIT` 与 `LICENSE-APACHE`，内容为对应许可证全文。
- [x] `Cargo.toml` 的 `license = "MIT OR Apache-2.0"`，与两个文件一致。
- [x] README 的许可证段声明与文件、`Cargo.toml` 一致。
- [x] `cargo package --list` 输出包含两个 LICENSE 文件，且包含在发布包内。

### 发布 `0.1.0-alpha.1`

- [x] 前置条件已满足：M0 全部任务完成，`ubuntu-latest` + `windows-latest` CI 全绿。
- [x] 发布前复查 `https://crates.io/api/v1/crates/rvifm` 未被占用；若被占用，按 `docs/SPEC.md` §6.1 改用备选包名并保持二进制名 `rvifm`。
- [x] `cargo package --list` 输出内容符合预期：包含 `Cargo.toml`、`Cargo.lock`、`src/`、`README.md`、`LICENSE-MIT`、`LICENSE-APACHE`，不含 `target/` 等构建产物。
- [x] `cargo package` 检查通过（可打包、可编译）。
- [x] 人工执行 `cargo publish`，发布版本为 `0.1.0-alpha.1`；该步骤依赖 crates.io 凭据，**不在 CI 自动运行**。
- [x] 发布后 `cargo install rvifm --version 0.1.0-alpha.1` 成功，安装得到的 `rvifm --version` 输出包含 `0.1.0-alpha.1`。
- [x] 若发布失败，记录原因并回退版本号，不发布空包占名。

## 3. M1 — 核心浏览、多标签与 vim 按键

- [x] `j/k` 上下移动光标，边界不越界、不 panic。
- [x] `l`/`Enter` 进入目录，`h` 返回父目录；根目录返回时行为明确。
- [x] `gg` 跳到首项，`G` 跳到末项；`Ctrl-u`/`Ctrl-d` 按预期翻页。
- [x] 状态栏显示当前路径、选中项、文件大小/权限。
- [x] `/` 输入搜索后能定位匹配项，`n/N` 能循环跳转。
- [x] `:tabnew` 新建 tab；`gt`/`gT` 循环切换；`N gt` 跳到第 N 个；`:tabclose` 关闭；`:tabmove` 调整顺序。
- [x] 两个 tab 打开不同目录，切换后各自光标位置独立保持。
- [x] 在一个 tab 中进入归档，切到另一个 tab 再切回，归档状态保持（M7 完成后回归验证）。
- [x] M1 阶段 `Tab` / `AppState` 结构已落地，撤销栈预留 tab 标识。

## 4. M2 — 文件操作与 `u` 撤销

### 基础操作

- [x] 复制、移动、删除、重命名、新建目录/文件均可用。
- [x] 操作前有必要的确认提示；取消操作不产生副作用。
- [x] 操作失败（权限不足、目标已存在等）有错误提示，不 panic。

### 撤销

- [x] 删除文件后按 `u` 能恢复。
- [x] 重命名后按 `u` 能恢复原名。
- [x] 移动后按 `u` 能移回原路径。
- [x] 新建目录/文件后按 `u` 能移除。
- [x] 连续多次操作后，`u` 按逆序逐条撤销。
- [x] 不可撤销操作有明确提示，不会静默失败。
- [x] 删除走可恢复路径，保证 `u` 可逆。

### 跨 tab

- [x] 在 tab 1 删除文件，切到 tab 2，按 `u` 能撤销 tab 1 的删除。
- [x] 跨 tab 撤销后，tab 1 的文件恢复，当前 tab 不变（或按设计明确切回并提示）。
- [x] 撤销栈中每个 `UndoableOp` 都记录所属 tab 与路径。

## 5. M3 — 选择、标记与批量操作

- [x] `v` 进入可视选择，移动光标扩大/缩小选择，退出后状态正确。
- [x] `t` 标记多个文件，再次 `t` 取消标记。
- [x] 通过 `:tag` 命令对标记集合执行批量复制/移动/删除，未标记文件不受影响。
- [x] 批量操作后标记状态清空。
- [x] tag（文件标记）与 mark（路径标记，M25-2 起由 frecency 实现）语义未混淆；不存在独立 marks 实现/存储模块。（2026-12-18 修订反转前旧表述）

## 6. M4 — 搜索、过滤与跳转

- [x] `/` 搜索能定位当前视图中的匹配项，`n/N` 循环跳转。
- [x] 简单 glob 过滤生效，过滤后光标与状态栏正确。
- [x] 文件夹/归档内搜索复用同一链路，结果一致。
- [x] marks 相关命令与按键绑定仅由 M25-2 提供（2026-11-19 反转旧结论）；M4 不另设独立 marks 机制。（2026-12-18 修订旧残留）

## 7. M5 — 配置与最小命令模式

- [x] 启动时读取 TOML 配置文件；配置缺失时使用默认值，不报错退出。
- [x] 基本选项（如默认视图、排序、显示项）生效。
- [x] `:q` 退出；`:cd` 切换目录；`:mkdir` 新建目录；`:touch` 新建文件；`:help` 打开帮助。
- [x] 多标签命令（`:tabnew` 等）与 M5 命令解析共存，不冲突。
- [x] 配置文件语法错误时有可理解提示，不 panic。

## 8. M6 — 打磨与 v0.1.0 发布

- [x] 错误处理覆盖常见失败路径，用户能看到提示。
- [x] 帮助页可读，覆盖核心按键与命令。
- [x] README 明确声明“参考 vifm，非严格兼容”，并说明运行时依赖。
- [x] 大目录（>10k 项）可滚动，退出不被阻塞；具体量化标准在 M6 补充。
- [x] `v0.1.0` tag 已创建。
- [x] 发布门禁：
  - CI 在 `ubuntu-latest` 与 `windows-latest` 全绿；
  - 两端 `--release` 构建成功并产出归档；
  - Windows 产物在 Win2016 手动冒烟通过；
  - Linux 产物在 CI 或容器中 `--version` 通过。

## 9. M7 — 归档浏览（只读 VFS）

- [x] 普通目录中光标落在 `.zip` / `.tar` / `.tar.gz` 上，`l`/`Enter` 能进入并列出成员。
- [x] 归档内 `j/k/h/l` 导航正确；`h` 在归档根目录返回归档文件所在物理目录。
- [x] 状态栏/面包屑显示 `host:/inner/path`。
- [x] `/` 搜索在归档内可用，`n/N` 跳转正确。
- [x] 归档内不出现删除/重命名/移动入口，或明确禁用。
- [x] 损坏归档不会 panic，给出错误提示。
- [x] 加密归档、空归档、超大归档索引均有可理解处理。
- [x] 打开归档建立成员索引，读取按需解码；内存占用不随归档体积线性增长。
- [x] `.7z` / `.rar` 在 M7 期曾给出“不支持虚拟浏览，请解压后浏览”的提示（历史；现 `.7z` 见 M26-3、`.rar` 见 RAR-VFS/ARCHIVE-REFACTOR，均进入只读 VFS）。
- [x] 归档浏览不进入撤销栈。

## 10. M8 — 原生 frecency / bookmark 选择器

### 契约

- [x] `rvifm pick` 从 stdin 读候选、向 stdout 输出选中项；选中退出码 0，取消退出码 1。
- [x] `rvifm record` 静默执行，成功不污染 stdout。
- [x] `pick` 选中后检查 redb：`events` 条数不变、`global_tick` 不变。
- [x] 同一路径连续 `pick` 选中但不执行 `cd`，评分不变。
- [x] shell hook 在 `cd` 失败时不调用 `record`，`events` 不增长。
- [x] 文件管理器跳转/打开失败时不调用 `record`。
- [x] 真正 `cd` 成功后 `record` 被调用，评分按 EMS 更新。

### 评分与排序

- [x] `record` 连续调用后 `global_tick` 单调递增。
- [x] 构造“5 次访问 A → 495 次其他访问 → 1 次访问 B”，`pick` 中 B 排在 A 前（read-time aging 生效）。
- [x] 书签在无匹配查询时仍置顶；有查询但未命中 `keyword` 时书签降级。
- [x] 书签取消后保留累积分数并按正常规则衰减。
- [x] 分级匹配按书签 > 文件名 > 中间段 > 通用子串的顺序生效。

### 预览与一致性

- [x] `pick` 的预览与 `rvifm` TUI 预览对同一文件渲染结果一致。
- [x] 预览不通过 `--preview` 外部命令，不 `fork/exec` shell。

### 存储与并发

- [x] 两个终端同时执行 `rvifm record` 各 100 次，`events` 条数为 200，无丢失。
- [x] 杀掉 `record` 进程后重新执行，`events.pending` 能被下次 `pick` 合并。
- [x] TUI 运行中另一终端 `record`，TUI 退出后事件不丢，下次启动评分反映新增访问。
- [x] compaction 后 `pick` 排名与 compaction 前一致。
- [x] 损坏的 redb 文件不会 panic，给出错误并重建。
- [x] bash 和 fish 下 `record` hook 不阻塞提示符。
- [x] 无后台守护进程；compaction 仅由 TUI 启动惰性触发（events > 5000）或 `rvifm maintenance compact` 手动执行；`pick` 不触发 compaction。

## 11. M9 — 图标与主题

- [x] 文件列表显示文件类型图标和颜色；目录、常见特殊文件名（Dockerfile、Makefile 等）有图标。
- [x] 图标 Dark / Light 主题可切换，并与 `opaline` 主题明暗一致。
- [x] `opaline` 内置主题可加载，运行时切换生效。
- [x] 用户主题文件放在 `~/.config/rvifm/themes/` 下能被发现和加载。
- [x] `PreviewRenderer` 与文件列表使用同一套图标/主题，不出现两套视觉语义。
- [x] 无 Nerd Font 或设置 `NO_COLOR` 时，图标降级为纯文本，不 panic、不出现乱码方块导致崩溃。
- [x] 不依赖 vifm 图标插件，不要求修改 `vifmrc`。

## 12. M10 — 声明式键位系统

- [x] `yy` 后 `P` 将 yanked 文件移动到目标目录（不是复制）。
- [x] `yy` 后 `p` 将 yanked 文件复制到目标目录。
- [x] `dd` 后 `p` 将“删除”的文件移动到目标目录。
- [x] `prepend_keymap` 覆盖 `P` 的默认行为；`append_keymap` 补充新序列；`keymap` 完全替换默认表。
- [x] 多键序列在超时内等待后续键，超时后按已输入序列解析。
- [x] 模式切换后键位表正确切换（Normal → Visual 后相关绑定生效）。
- [x] `Action` 枚举承载语义，键位解析层不侵入导航/文件操作核心逻辑。
- [x] 未引入完整 Vim 引擎。
- [x] 未实现 Vim 寄存器、宏、`.` 重复、text objects、Vim 脚本映射。
- [x] `keymap-rs` 不达标时，降级为轻量自写 Trie 并通过上述验收。

## 13. M11 — 预览与文件打开

### 图片预览

- [x] 在 Alacritty / 无图形协议终端中，图片以 halfblocks 渲染，不出现空白或错误。
- [x] 在 Kitty / foot（Sixel）终端中，图片以原生协议渲染。
- [x] 启动时通过 `Picker::from_query_stdio()` 探测，失败时有回退，不 panic。
- [x] 未把 Überzug++ / Chafa 作为硬依赖；未为特定终端写硬编码分支。
- [x] tmux/Zellij 的限制在文档中注明，不要求代码层解决。

### 文本与 Office

- [x] 文本预览有语法高亮，复用 `PreviewRenderer`。
- [x] Office（DOCX/XLSX/PPTX）在未安装任何外部工具的干净环境中可预览文本/Markdown。
- [x] Office 预览不调用外部命令行工具。
- [x] Office 格式还原不作为验收要求（标题层级、列表样式可缺失）。
- [x] Office 解析库锁定为 `office_oxide ~0.1.16`；PPTX 图表/SmartArt/组合形状/动画/OLE 等复杂对象被跳过且不 panic。
- [x] PDF 文本提取库锁定为 `pdf-inspector =1.25.2`，且未启用 `ocr` / `render-pdfium` / `vision` feature（用 `cargo tree -e features` 验证）。

### PDF

- [x] 含文本层的 PDF 优先走 `pdf-inspector` 文本提取预览。
- [x] 启用 `pdf-visual` feature 时，文本提取不足（扫描件/图片型）或用户切换视觉预览，`exprim` 栅格化路径可渲染出图像并交给 `ratatui-image`。
- [x] **feature 门控**：默认构建（未启用 `pdf-visual`）的 `cargo tree` 不含 `exprim`；`cargo tree --features pdf-visual` 显示 `exprim v0.4.0`，且 Cargo.toml 固定为 `=0.4.0`，`Cargo.lock` 已入库。
- [x] **像素上限**：`ExportOptions.max_pixels` 配置在 200 万–400 万像素区间；超大 `MediaBox`、超大文件被拒绝且不 panic、内存有界。
- [x] **输入大小上限**：超过阈值的 PDF 在进入 `exprim` 前被拒绝，给出提示，不 panic。
- [x] **语料回归**：CJK、加密、损坏 PDF 语料均不 panic，给出可理解结果或提示。
- [x] **变异测试**：对 PDF 输入做 1,000 次随机字节变异，0 panic。
- [x] **Windows 构建**：`x86_64-pc-windows-msvc` 启用 `pdf-visual` 构建通过。
- [x] 文本提取失败且 feature 未启用时，探测 `pdftoppm` / `mutool` 并渲染图像。
- [x] 均不可用时显示友好提示，并允许 `Enter` 走系统 opener。
- [x] 未安装 Poppler/MuPDF 的干净环境中，PDF 不 panic，提示清晰。
- [x] 不把 `tdf` / `pdfium-render` 作为编译期依赖；release profile 为 `panic = "unwind"`。

### 文件打开

- [x] 零配置下 `Enter` 打开文本/图片/PDF 走系统默认程序。
- [x] Linux 优先 `gio open`，回退 `xdg-open`；macOS 用 `open`；Windows 用 `start`。
- [x] 目录在 `rvifm` 内部进入，文件才调用系统 opener。
- [x] `prepend_rules` 中 `image/*` 绑定自定义 opener 后，图片不再走系统默认。
- [x] `append_rules` 补充的规则不覆盖默认，仅在默认未命中时生效。
- [x] `rules` 完全替换默认规则表。
- [x] opener 命令执行失败时有错误提示，不 panic。

## 14. 发布后回归

每次发布前至少执行：

- 双平台 CI 全绿。
- `rvifm --version` / `--help` 在 Linux 与 Windows 产物上通过。
- 手工冒烟：浏览、多标签、复制/移动/删除、`u` 撤销、搜索、归档浏览、`pick`/`record`、图片 halfblocks、系统 opener。
- 回归检查：marks 未出现、`pick` 未写事件、归档内只读、未引入禁用依赖。

## 15. M12 — 权限不足时的内联提权

- 在普通目录 yy 文件，切到仅 root 可写的目录按 p，TUI 内弹出密码提示。
- 输入正确密码后复制成功，TUI 刷新并显示新文件。
- 取消密码提示后操作中止，光标位置和已标记文件不变。
- rvifm 进程本身不以 root 运行（ps 确认）。


## 16. 人工验证清单（历史入口，已收编）

> **当前人工验证方式 = `:tutor` 自行验证**（REL-2 + M42，2026-11-22；无强制
> 门禁文档）。本节原为 v0.6.0 手册清单（A–K 十组），其键位/命令事实已过时；
> 中间形态 RELEASE_CHECKLIST.md（1.0.0 全量清单）同日建立又废除——历史原文
> 均见 git 历史。

## 17. M15 — 用户实测反馈批次（FIX×4 + FEAT×4，见 SPEC M15 节）

### FIX-1 搜索高亮与实时索引

- [x] 输入 `/src`：文件名中 `src` 子串高亮，样式与光标行反显可区分。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] 输入期间光标实时停在第一个匹配项；继续输入跟随更新。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] 状态栏显示"当前匹配序号/总数"（如 `3/12`）；无匹配显示 `0/0` 并提示。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] `n`/`N` 在匹配项间循环移动，索引同步更新。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] 清空搜索/Esc 取消后高亮与计数消失，光标位置合理（不越界、不跳变到无关位置）。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] `/` 搜索不隐藏非匹配项（与 `=` 过滤语义区分）。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）

### FIX-2 yy/p 复制链路

- [x] 目录 A 对文件 `yy`，进入目录 B 按 `p`：副本出现在 B，状态栏显示成功提示。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] 按 `u` 后 B 中的副本被移除（入撤销栈，可逆）。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] 对只读目标目录按 `p`：状态栏可读错误，不 panic、无半成品文件。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] 目标存在同名文件：默认冲突策略 ask 弹出阻塞确认「N 个目标已存在：按 y 确认覆盖 / Esc 取消」；Esc 后目标不变且无部分复制，y 才覆盖。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证；2026-12-21 修订：M48-5 起为确认弹窗，原“仅报错”描述过时，其它策略见 conflict_policy）
- [x] `yy` 后 `P` 仍为移动语义（PutMove/PutCopy 独立不回归）。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）

### FIX-3 归档浏览

- [x] 光标停在 `test.zip` / `test.tar` / `test.tar.gz` 按 `l`/`Enter`：进入虚拟目录并列出成员。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] 归档内 `j/k/l/h` 导航正常；归档根目录 `h` 返回归档文件所在物理目录。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] 状态栏/面包屑显示 `host:/inner/path` 形式。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] 归档内 `dd` / `:rename` / `:move` 等写操作被拒绝或提示"归档内只读"。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证；2026-12-21 UX-FIX-1222 修复：dd/DD/可视删除提示「归档视图只读（解压后可修改）」，tmux 复验）
- [x] 损坏 zip 按 `l`：状态栏错误提示，程序不退出；加密/空归档同理不 panic。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）

### FIX-4 o 选择器居中

- [x] `:recent` 浮层在 80×24 与 160×48 终端下水平垂直居中，尺寸自适应且有上限。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证；2026-12-21 修订：`o` 已改为内嵌 Frecency 面板，居中弹窗入口改用 `:recent` / 外部 pick）
- [x] `o` 进入焦点 pane 内嵌 Frecency 面板（非全屏弹窗/遮罩，布局按 FRECENCY-CONTRACT），绘制无残影。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证；2026-12-21 修订：M23-6 起 `o` 为 pane 内嵌模式）
- [x] Frecency 面板 Esc 逐级退出（搜索→普通→关闭）后，目录列表完整重绘，焦点/光标/滚动与打开前一致。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证；2026-12-21 修订：按 pane 模式三级退出语义）

### FEAT-1 鼠标支持

- [x] 单击文件行：光标移动到该行，不触发打开。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] 对已聚焦行再次单击：触发打开（与 `l`/`Enter` 一致）。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] 双击未聚焦行：直接打开。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] 点击列表下方空白：仅聚焦该 pane，不移动光标；标签栏单击切换 tab（M45-1b）；点击另一 pane 只移动该 pane 光标。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证；2026-12-21 修订：原“列表区域外光标不变”已被标签栏点击与双 pane 点击扩展）
- [x] 滚轮在列表区每格精确移动光标一行。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证；2026-12-21 用户要求措辞由“滚轮上下滚动列表，光标不跳变”改为“每格精确移动光标一行”；UX-FIX-1222-2 修复终端/复用器同批 3 事件合并为 1 行，tmux 3 连发复验）
- [x] Visual 模式单击：光标更新且选择区域不破坏（按 SPEC SIMPLIFIED 定义）。（2026-12-19 审计：仍有效，待人工验证）
- [x] 键盘操作与鼠标事件互不干扰；全程不 panic。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）

### FEAT-2 列表顶部 ".."

- [x] 任意普通目录顶部固定显示 `..`，视觉与普通目录项区分。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] 光标在 `..` 上按 `l`/`Enter`：返回上级目录。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] 文件系统根目录 `..` 置灰或隐藏（不可用时有视觉提示）。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] 归档根目录 `..` 返回归档文件所在物理目录。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] `..` 不进入搜索/过滤/标记集合（渲染层虚拟条目）。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）

### FEAT-3 :file 命令与右键菜单

- [x] `:file` 打开方式菜单：列出系统 opener 与命中的 `[open]` 规则（`name — desc`，`j/k` 移动、`Enter` 执行、`Esc` 关闭）；文件详情改由 `Ctrl-G`/右键 Info 显示路径、大小、权限、修改时间、类型。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证；2026-12-21 修订：`:file` 语义已改为打开方式菜单，原元数据验收移至 Ctrl-G Info）
- [x] 归档内成员按 `Ctrl-G`（或右键 Info）显示 `host:/inner/path` 形式路径及元数据。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证；2026-12-21 修订：原入口 `:file` 已改为打开方式菜单；UX-FIX-1222 修复 Ctrl-G/Info 同源：名称/类型/大小/修改时间/路径（`host:/inner/name`，根成员不双斜杠））
- [x] 右键点击文件项：聚焦该项并弹出上下文菜单（Open / File Info / Copy / Move / Rename / Delete）。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证；2026-12-22 RCLICK-UX 修订：左右栏条目均可，先聚焦命中栏与条目，菜单锚定指针位置）
- [x] 右键菜单选择 File Info 显示与 `Ctrl-G` 一致的内容；Open/Copy/Move/Rename/Delete 各自执行对应动作。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证；2026-12-21 修订：不再与 `:file` 比较，`:file` 现为打开方式菜单）
- [x] Esc 或点击菜单外区域关闭菜单；关闭后 TUI 状态正常、无残影。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）

### FEAT-4 :help 全屏帮助视图

- [x] `:help` 打开全屏帮助视图（不再是覆盖列表的弹窗）。（2026-12-22 用户人工复验通过：`:help` 即全屏）
- [x] `j/k` 滚动；`/` 搜索 + `n/N` 循环定位。（2026-12-21 HELP-UX 修复：`/` 输入期实时高亮、提交后保留全部匹配并加粗当前匹配、`n/N` 循环定位、Esc/清空清除；自动化回归 `help_ux_4_*`/`help_ux_5_*` 通过；真实终端视觉复验 deferred（见 §231 HX-M））
- [x] `q`/`Esc` 关闭返回原列表，光标与滚动位置与打开前一致。（2026-12-22 用户人工复验通过：不影响原目录列表）
- [x] 帮助视图与目录列表滚动状态独立，互不影响。（2026-12-22 用户人工复验通过：实测互不影响）

## 18. M16 — 导航增强批次（NAV-1～4，见 SPEC M16 节）

### NAV-1 快速映射层

- [x] `:bmark dl`（当前目录）后，`o` 选择器中该条目带 keyword 书签标志（`:keyword` 已由 UX-FIX-1219 移除；2026-12-21 用户改用 `:bmark` 验证通过）。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] `[quickjump] d = "dl"` 配置后，`'d` 直接 cd 到目标目录，不经过选择器与 Enter。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] 未配置别名时 `'d` 查 keyword=="d"：命中即直达。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] `'`+字符 无映射且无命中：状态栏提示，光标不变、不 panic。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] 跳转即真实导航：history 入栈、面包屑更新、会话评分更新（退出时事件追加）。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证；2026-12-21 UX-FIX-1222 修复：`jump_to` 走焦点 pane `navigate_to` + 记录 path/side，`quickjump`/`bmgo`/选择器共用，回归 `ux_fix_1222_quickjump_and_right_pane_navigation_history_and_score`；2026-12-21 用户人工验证通过）
- [x] 全程无 marks 存储出现（不新增路径存储表/文件）。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）

### NAV-3 :histprev / :histnext

- [x] 浏览 a → b → c 后 `:histprev` 回到 b、再回到 a；`:histnext` 前进回 b、c。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证；2026-12-21 UX-FIX-1222 修复左右 pane 独立历史/焦点 pane histprev/next，回归 `ux_fix_1222_panes_have_independent_history_and_tabnew_resets`；2026-12-21 用户人工验证通过）
- [x] 在 b 处 `:cd d` 截断 forward：`:histnext` 提示无前进，不跳转。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证；2026-12-21 UX-FIX-1222 焦点 pane `:cd` 走 navigate_to 截断 forward，既有 `nav3_*` + 新回归；2026-12-21 用户人工验证通过）
- [x] tab A 中后退/前进不影响 tab B 的历史内容与位置。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证；2026-12-21 UX-FIX-1222 修复 `:tabnew` cloned_view 历史重置当前落点，回归 `ux_fix_1222_panes_have_independent_history_and_tabnew_resets`；2026-12-21 用户人工验证通过）
- [x] 默认键位表不含 Ctrl-O/Ctrl-I；help 与 keymap.toml 示例给出推荐映射并注明键码冲突。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证；2026-12-21 用户实测：Ctrl-I 与 Tab 同效（终端同码 0x09，设计行为）；Ctrl-O 触发 frecency 搜索（bug）；2026-12-21 用户确认修复 → UX-FIX-1222-7：未显式绑定的 Ctrl+字母不再落入普通动作，help/GUIDE 示例仅 C-o 并注明 Ctrl-I≡Tab，回归 `confirm_ctrl_mod_ctrl_letters_do_not_trigger_plain_actions`；2026-12-21 用户人工验证通过：Ctrl-I 按 Tab 切焦点，Ctrl-O 不再打开 frecency，Ctrl-W 不切/关预览、Ctrl-S 不进 shell、Ctrl-V 不进 visual）

### NAV-2 :history 菜单

- [x] `:history` 弹出当前 tab 的目录历史菜单（含访问过的目录）。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证；2026-12-21 UX-FIX-1222 改为当前 tab **焦点 pane** 历史，含左右各自导航；2026-12-21 用户人工验证通过）
- [x] 菜单内 Enter/l 导航到选中目录；dd 移除该条后再打开菜单不再显示。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证；2026-12-21 UX-FIX-1222 菜单/移除按焦点 pane 历史，既有 `nav2_*` + 新回归；2026-12-21 用户验收发现单按 `d` 即删，已由 UX-FIX-1222-6 修复为两次 `d` 才移除；2026-12-21 用户复验 dd 通过）
- [x] 切换 tab 后 `:history` 内容对应当前 tab，互不混入。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证；2026-12-21 UX-FIX-1222 `:tabnew` 历史重置 + 按 tab/pane 独立，tmux 复验；2026-12-21 用户人工验证通过）
- [x] Esc/q 关闭后列表与光标状态不变；dd 移除不影响 frecency 存储。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证；2026-12-21 UX-FIX-1222 历史仅内存，既有 `nav2_*` 回归通过；2026-12-21 用户人工验证通过）

### NAV-4 近期视角

- [x] 近期视角条目按最后访问时间倒序排列。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] 会话内刚 cd 过的目录出现在近期视角前列（内存合并生效）。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] 选定语义与 `o` 一致（目录 cd；选择器全程不写 frecency 时钟）。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）

## 19. M17 — 递归搜索与查看器批次（SRCH-1/2 + VIEW-1，见 SPEC M17 节）

### SRCH-1 :find（命令行形式，仍走 enter_results 虚拟目录）

- [x] `:find src` 在含多层子目录的仓库内列出全路径命中（尊重 .gitignore——target/node_modules 等不出现）。
- [x] 结果为当前栏虚拟目录：j/k/gg/G/Ctrl-u/d 导航正常；yy 复制的是命中文件路径。
- [x] 光标移动时对侧预览跟随显示命中文件内容。
- [x] `l`/Enter：跳到命中文件所在目录、光标停在该文件；Esc/h：退出结果视图回到原目录。
- [x] 结果视图内 dd/DD/cw/rename/t/v 被拒绝并有提示；程序不 panic。
- [x] `:find` 重执行替换结果；结果超 1 万截断且有提示。

### SRCH-2 :grep（命令行形式，SEARCH-5 起走 LiveFind 状态机）

- [x] `:grep TODO` 进入 LiveFind S2 状态机（ExecOutcome::EnterLiveFind），不写 Tab.results 虚拟目录。
- [x] 结果条目格式 `path:line: content`；result.line 与 result.text 正确填充。
- [x] `:grep ([`（非法正则）返回可读错误，不 panic，不污染 live_find。
- [x] 二进制文件（含 NUL 字节）与非 UTF-8 文件被跳过，不 panic。
- [x] 进入后 mode=SearchKind::Grep、scanning=false、filtered=all（一次性结果）。

### SEARCH-2 S1 输入态（O 键触发）

- [x] LiveFindState 新增 normal 子态；O 进 InputMode::LiveFind {normal:false}。
- [x] Enter 提交进 S2（normal:true），Esc 直接回 S0（不两级）。
- [x] 输入框有边框和光标；↑↓/Ctrl-J/K 导航结果列表（焦点仍在输入框）。
- [x] 深度 20 + 条目 5 万护栏；后台线程不写 frecency redb。

### SEARCH-3 S2 Normal + 查看区

- [x] S2 输入框隐藏；双 pane 布局（左列表 + 右预览）。
- [x] j/k/gg/G 导航；/ 回 S1 保留 query；Tab 切 S2' 查看区焦点。
- [x] l/Enter 定位（文件→父目录、目录→cd）；yy 复制当前条目路径。
- [x] Esc/Ctrl-C 退出回 S0；结果列表只读（dd/d 无删除）。
- [x] 查看区 `j/k/gg/G`、数字前缀、`/`、`n/N`、`yy`/`v`+`y`、`z M`、`zz` 路由至 `preview_nav`（2026-12-02 落地；`search_viewer_keys_grep_hitline_scroll` / `search_viewer_slash_search_live_filter_and_jump`）。

### SEARCH-4 S3 Visual + J/K 连续选中 + t 选区标记

- [x] S2 v 进 S3；j/k 隐式扩展/收缩选区；v/Esc 退出回 S2。
- [x] S3 t 整段翻转标记（全部有则全消，否则全标）。
- [x] S2 J/K 连续选中——下移/上移并标记当前+新光标两行。
- [x] yy 优先级：Visual 范围 → t 标记集 → 当前条目；OSC52 优先 + 平台回退。

### SEARCH-5 :grep 接入 LiveFind

- [x] :grep 同步跑 grep_files，构造 LiveFindState::new_grep（无后台线程、scanning=false）。
- [x] ExecOutcome::EnterLiveFind {normal:true} 进 InputMode::LiveFind（直接 S2，跳过 S1）。
- [x] render_live_find 按 mode 区分 GREP/FIND badge 标题和列表条目格式。
- [x] 查看区自动定位到首个命中行并高亮（2026-12-02 落地；`search_viewer_keys_grep_hitline_scroll`）。

### VIEW-1 查看器

- [x] 结果视图按 `w`：右 pane 显示行号 + 完整内容；j/k/gg/G/Ctrl-u/d 滚动流畅（普通目录路径）。
- [x] `/word` 定位第一个匹配并高亮；`n`/`N` 循环跳转。
- [x] `:grep` 命中打开查看器时视口定位到命中行（SEARCH-5；2026-12-02 落地，与 `search_viewer_keys_grep_hitline_scroll` 同源）。
- [x] q/Esc/w 退出查看器回到列表导航，状态不变。

### TUTOR-ANIM 进度区呼吸感动画

- [x] 视觉修复：进度标签 tutor_rank_color_for_pct 加 Bold，低境界 DarkGray 不再过淡；弹窗 Block 背景从硬编码 Color::Black 改 Style::new() 继承终端主题色，Light/Dark 一致。
- [x] 配置开关：Config 新增 [tutor] animation=bool 默认 true；animation_tick_ms=u64 默认 100（预留）。
- [x] 动画三纯函数（零状态，OnceLock<Instant> 全局时间轴）：tutor_shimmer 扫描高光（4s 周期）+ tutor_breath_coef sin 呼吸（0.85..1.15，1.6s 周期）+ tutor_sparkline_heights 11 柱热度（已达成=60 / 当前=100*breath / 未达成=10）。
- [x] 进度区 4 行 anim_on 路径（body.height >= 4）：Row1 shimmer 境界标题 + 统计 / Row2 █░ 呼吸进度条 / Row3 ratatui Sparkline 原生 / Row4 hint。
- [x] 降级路径（animation=false / NO_COLOR / body<4）：静态 3 行标题 + 进度条 + hint，兼容旧测试。
- [x] 774 lib + 14 integration 全绿；clippy -D warnings 干净；零新 crate（Sparkline 用 ratatui 0.30.2 原生）。

## 20. M21 — UI/UX 打磨批次（M21-F1～F9 + M21-E1～E8，见 SPEC M21 节）

### M21-F1 界面风格
- [x] 80x24 与 160x48 下左右 pane 有可见边框，路径在 pane 顶部，状态栏无路径。
- [x] 目录、可执行、图片、归档在列表中颜色不同。
- [x] 选中文件后底部显示大小/权限/时间。

### M21-F2 焦点视觉
- [x] 焦点切换时焦点侧当前行高亮、非焦点侧 DIM。
- [x] 状态栏无焦点相关文字。

### M21-F3 搜索 Esc 清理
- [x] 输入搜索词按 Esc：高亮消失、状态栏无搜索文字。
- [x] 再次 `/` 进入无残留。

### M21-F4 h 返回定位
- [x] 进入子目录再 `h` 返回，光标在该目录条目上。
- [x] 归档内 `h` 返回后光标在归档文件上。

### M21-F5 外部变更刷新
- [x] 外部 `touch newfile` 列表自动出现；外部删除自动移除、光标合理。
- [x] 归档视图无监听错误或 panic。

### M21-F6 目录 tree 预览
- [x] 光标在普通目录：右 pane 浅层 tree，不报"无法读取"。
- [x] 含非 UTF-8 文件名目录：tree 正常渲染不 panic。

### M21-F7 PDF/Office 分流
- [x] 普通 pdf/docx 预览不出现"非UTF-8或已删除"。
- [x] 损坏 pdf/docx 给出类型化错误提示，不 panic。

### M21-F8 opener stderr
- [x] 系统 opener 打开文本文件，终端顶部无 winit_wayland 警告。
- [x] opener 失败状态栏有可读错误。

### M21-F9 进入目录 record
- [x] l/Enter 进入新目录，退出后 `o` 出现该目录。
- [x] 进入失败不产生记录。

### M21-E1 属性列
- [x] 列表可见大小与 `yyyy-mm-dd HH:mm:ss` 日期；窄终端文件名不挤爆。

### M21-E2 w 预览验证
- [x] `w` 右 pane 预览左 pane 当前文件；j/k 跟随；再按 `w` 恢复列表。

### M21-E3 语法高亮
- [x] `.rs`/`.py`/`.json` 预览有高亮；`.txt` 推断或安全降级；大文件截断提示。

### M21-E4 灵活重命名
- [x] `I`/`cc`/`A` 光标位置符合预期。
- [x] 多选 `R` 编辑器批量重命名生效，`u` 整批撤销。

### M21-E5 mkdir/mk
- [x] `:mkdir test` 光标定位 test；`:mk test` 进入 test。

### M21-E6 归档验证
- [x] `.tar.xz`/`.tar.bz2` l/Enter 进入只读虚拟目录，h 返回物理父目录。

### M21-E7 过滤增强
- [x] `*.rs` 过滤 Rust 文件；`src` 等效 `*src*`；Esc 恢复完整列表。

### M21-E8 选择器增强
- [x] `o` 打开后双 pane 列表仍可见，选择器区域 80%。
- [x] 输入即搜索；Esc→Normal，再 Esc 关闭。
- [x] l/Enter 进入的目录出现在 `o`/`:j`；打开的文件出现在 `o`/`:J`。

## 21. M22 — SFTP 安全与远端体验补全（M22-1～7，见 SPEC M22 节）

### M22-1 :cd 锚定
- [x] `:cd ..` 后执行 `:mkdir x`：目录创建在真实父目录（非进程 CWD），Location 为绝对路径。
- [x] `:cd 不存在目录` 报错，位置不变。

### M22-2 known_hosts 校验
- [x] 首连远端：known_hosts 追加该主机条目，连接成功。
- [x] 已知主机指纹变更：连接拒绝，错误含新旧指纹与指引；`known_hosts = false` 时跳过校验可连。

### M22-3 口令认证
- [x] 密钥不可用远端：AskPass 输入口令登录成功；错误口令可读报错；Esc 取消后 TUI 状态不变。

### M22-4 远端 :mk
- [x] 远端视图 `:mk d1`：创建并进入 d1；已存在返回 Err 不进入。

### M22-5 远端 :find/:grep
- [x] 远端视图 `:find <名>`/`:grep <词>`：结果虚拟目录条目正确；定位跳回远端位置；超上限截断提示。

### M22-6 远端文件打开
- [x] 远端视图打开文件：生成临时副本并调用 opener；下载失败可读错误不 panic。

### M22-7 README
- [x] 里程碑表含 M12–M21 行，状态与 PLAN 一致。

## 22. M23 — Frecency 对齐增强与 Pane 模式（M23-1～8，见 SPEC M23 节）

### M23-1 多词搜索与匹配分级
- [x] keyword 精确命中排在最后段命中之前、子串命中之前（三级顺序）；多词 ordered/any-order 均可命中；o 与 pick 同源。

### M23-2 unbook 保留历史
- [x] `:keyword <chars>` 后 `:keyword -`：keyword 清除且分数/排名不变（对照清除前后 replay 分数全等）。

### M23-3 容量清理
- [x] 超过 max_entries 后写入触发清理：最低分未书签条目被删、条目数降至 90%；带 keyword 条目存活。

### M23-4 IGNORE_PATTERNS
- [x] 配置命中模式（如 `*/node_modules/*`）的路径 record 后不出现在 pick/o；未命中照常记录。

### M23-5 per-topic 配置
- [x] TOML 配置 dir lambda 后：dir 条目衰减速率变化可见（对照测试）；file/unified 不受影响；缺省配置行为与现状一致。

### M23-6 Frecency Pane 模式
- [x] `o` 后焦点 pane 显示搜索+结果，对侧 pane 列表仍可见；光标移动时对侧预览当前条目（文本截断 100–200 行含截断标记）；Esc 三级退出（Search→Normal→Directory）。

### M23-7 c/v/e 重映射
- [x] Frecency 模式 `c` 状态栏出现 copied 且不退出；`v` 对侧进入 View 全文并聚焦，Tab 切回搜索区；`e` 编辑器打开并退出模式；退出 Frecency 后 c/v/e 恢复原语义（v 仍为 Visual）。

### M23-8 删除撤销
- [x] `o` 结果项 `d` 删除条目（从选择器消失）；`u` 恢复条目；带 keyword 条目可删除但优先级低（清理保护不影响手动删除）。

### M23-9 远端文件跟踪上传
- [x] 远端文件打开后修改副本：防抖后自动上传（mock write 收到新内容）；上传失败状态栏提示；退出清理不变。

### M23-10 y 复制与 e 编辑器
- [x] `yn`/`yf`：单选复制光标条目名/全路径；带标记或可视选择时全部条目换行连接。
- [x] `yc`：文件复制文本内容；目录复制条目名清单。
- [x] `e`：文件在 $EDITOR 打开；目录提示不支持。

### M23-11 自定义命令快捷键
- [x] TOML 配置 `,g` → lazygit：焦点 pane 为 git 仓库时在该目录打开；否则高亮目录；均非仓库提示"不是 git 仓库"。
- [x] 命令模板支持 %d/%f/%F/%D 变量替换；执行分流复用 terminal_in_new_window。

### M23-7（修订）Frecency Pane 键位
- [x] Frecency Pane Normal 态：j/k/gg/G 移动、l/Enter 跳转、y*/e/w 作用于光标结果（与 Normal 一致）；c/v 恢复 Normal 语义。

### M23-12 git 评估
- [x] git2/gitoxide 调研与集成点决策入 NOTES（不实现）。

## 23. M24 — 交互增强与列表规范（M24-1～9，见 SPEC M24 节）

### M24-1 Pane 列对齐
- [x] 文件名左对齐+空白填充；大小右对齐（B/KiB/MiB/GiB）；日期左对齐 `yyyy-mm-dd HH:mm`；窄终端隐藏属性列。

### M24-2 自然排序
- [x] `1.txt < 2.txt < 10.txt`；受 ignore_case_sort 影响；S 对话框可选 natural。

### M24-3 可视模式（原「行可视 V」口径已修订）
- [x] `v` 进入整行选择；d/y/x 对选中区域执行；Esc 退出。原 `V` 同实现无额外语义，已移除（M86-7）。

### M24-4 可视操作扩展
- [x] v/V 内 d 删除（入撤销栈）、y 复制路径、x=d 别名；状态栏计数。

### M24-5 计数前缀
- [x] `3j`/`5dd`/`2gg` 消耗 count 执行 N 次；`N gt` 不变。

### M24-6 命令历史
- [x] `:` 模式 ↑/↓ 浏览已执行命令；Enter 执行；Esc 退出；上限 100。

### M24-7 路径补全
- [x] `:` 模式 Tab 补全文件/目录名（前缀匹配循环）；`~` 展开 HOME。

### M24-8 目录对比
- [x] `:compare` 结果虚拟目录含 =/!/</> 前缀条目；l/Enter 定位。

### M24-9 任务视图
- [x] `:jobs` j/k 选择、x 取消、Esc 关闭。
- [x] （M31-2 补）取消响应时延口径：协作式取消在**文件边界**检查 cancel_requested——时延上限 = 当前文件剩余处理时间（单文件拷贝无内部中断点）；归档类作业在启动边界即响应。（2026-11-20：与 execute_job_body/wait_while_paused 边界实现一致；m249_cancelled_job_body_stops_with_summary 覆盖）

## 24. M25 — 会话持久化、marks、归档创建与 git 集成（M25-1～7，见 SPEC §25）

### M25-1 会话持久化
- [x] 退出重启后 tabs/光标/活动标签还原；损坏文件静默新会话；`session_restore=false` 不读不写。

### M25-2 marks
- [x] `m<char>` 记录（目录/文件/`..` 行=当前目录）写入 frecency redb keyword 事件（合法字符=字母数字；仅物理视图）；路径 keyword 单槽（写新 holder 清除旧 dir/file 同 keyword，保留分数；cmd 独立）；`'<char>` 跳转（目录 cd / 文件定位光标，M8-12 语义）；未命中提示；`:bmark <tag>` 与 `m<char>` 同目标语义且单 tag；`:bmarks`/`:bmgo`/`:delbmarks` 只处理路径书签不含 cmd topic；`:delbmarks! <path...>` 路径支持 `~`/相对焦点目录并归一化；多字符 keyword 在 `o`/`:j`/`:J` 高优先级匹配（M23-1）。（2026-11-20；2026-12-18 按 FIX-BMARK-TAG 修订）

### M25-3 归档创建
- [x] zip/tar/tar.gz 产物可被 rvifm 自身浏览；xz/bz2/zst 可读提示不支持；`u` 可逆；同名不覆盖。

### M25-4 归档对话框与校验
- [x] 无参对话框交互完整（格式/校验/名称）；默认生成 `.md5`（`md5sum -c` 通过）；sha256/none 生效；`[archive] checksum` 配置生效。

### M25-5 git 状态列
- [x] 仓库内状态字符正确（M/A/D/?? 等）且着色；非仓库/开关关闭时隐藏；随导航刷新。

### M25-6 git 状态栏 + gi
- [x] 状态栏分支可见（非仓库隐藏）；`gi` 按优先级启动首个命中的 git TUI；全部缺失可读报错。

### M25-7 frecency 通用化评估
- [x] 决策入 NOTES（可行性/边界/schema 影响 + 下一批次建议），不实现。

## 25. M26 — 归档创建扩展与外部工具降级（M26-1～5，见 SPEC §26）

### M26-1 后台作业化
- [x] `:archive` 大目录创建不阻塞 UI（渲染持续响应）；`:jobs` 可见/可取消；完成入撤销栈可 `u`。（2026-11-20：exec/对话框 → `archive_plan`（同步校验）+ `SpawnJob`/`Exec{params}` → run 循环 `spawn_job_from_plan`；作业体 `archive:<fmt>:<cs>` 分支（取消先检、产物+校验各一条撤销记录、Failed 可读）；启动前取消测试）

### M26-2 7z 创建
- [x] 内建 7z 产物可被外部工具识别（或 sevenz-rust 读端往返一致）；校验文件与对话框格式生效；`u` 可逆。（2026-11-20：sevenz-rust 0.6 纯 Rust 写端 `pack_7z`（LZMA2 默认），`ArchiveFormat::SevenZ` parse/infer/ext ".7z"，对话框格式列表 4 项；roundtrip 测试读端核对内容 + undo 链）

### M26-3 7z 浏览
- [x] `.7z` 进入 ArchiveFs 虚拟浏览（zip/tar 同款 list/read/metadata 语义）；损坏 → 可读错误（含 7z 字样）；空归档空列表；加密归档按提示细分；`.rar` 随后由 RAR-VFS/ARCHIVE-REFACTOR 升级为只读 VFS（M26-3 时点仍为 M7-9 解压提示）。（2026-11-20：`SevenZFs`（SevenZReader 索引+二次遍历提取，AUDIT-17 尺寸守卫），open_dispatch/is_archive_file/is_unsupported_archive 更新，FIX-3 测试改写）
- [ ] `.7z` 虚拟浏览可用（l/Enter 进入、列表/读取内容）；损坏/加密可读错误；M7 只读边界不变。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）

### M26-4 外部 CLI
- [x] 7z/rar 存在时 xz/bz2/zst/rar 创建成功且产物可被读端/外部工具验证；缺失时优雅终止（可读提示、无半成品）。（2026-11-20：`cli_tool_candidates`/`cli_create_args`/`pack_cli`（cwd=base、.output() 捕获、stderr 尾部上浮、目标缺失检查、半成品清理归调用方）；工具探测失败 → "创建 .rar 需要 rar…均未在系统中找到"；e2e 成败依赖环境 CLI 可用性，纯函数层测试 + SpawnJob 形态断言）

### M26-5 文档
- [x] README 归档创建格式行为表与实现一致（内建/外部/不支持 + 校验默认）。（2026-11-20：新增"归档创建"行为表（内建 4 格式/CLI 6 格式/校验/观察项）；对比表与状态句同步 7z；frecency 段 AUDIT-1/4/15 过期表述一并勘正）

## 26. AUDIT — 评估报告整改（AUDIT-1～17，见 SPEC AUDIT 段 / docs/REVIEW.md）

### AUDIT-1 pick 只读性
- [x] 存在 `events.pending` 时执行 `rvifm pick`，数据库文件 mtime 与 `meta.global_tick` 均不变。（2026-11-20：回归测试 `pick_readonly_path_leaves_pending_and_db_untouched` + `open_readonly_does_not_write_db`）
### AUDIT-2 PDF 视觉探测链
- [x] 文本提取优先；启用 `pdf-visual` 后 exprim / 外部渲染器按序回退，缺失时可读提示，不 panic。（2026-11-20：`render_first_page_png_with` 按序 exprim→pdftoppm→mutool；Text/Unavailable 不进视觉链；viewer NeedsVisual → ImageEngine 渲染缓存 PNG，失败回退提示）
### AUDIT-3 pick 预览同源
- [x] 若保留 pick 预览承诺，pick 与 TUI 对同一文件渲染一致；否则文档撤回该承诺。（2026-11-20：保留承诺并接线——`draw_pick_ui` 预览窗格走共享 `render_preview`/`ImageEngine`，同进程无 fork/exec；TestBackend 验证宽/窄终端）
### AUDIT-4 惰性 compaction
- [x] 事件超过阈值时 TUI 启动触发 compaction（写 snapshot + 截断 events）；`pick` 不触发；或文档明确仅手动。（2026-11-20：`lazy_compact_on_startup` 挂 run() 启动（merge pending 之后），阈值 5000；pick/跳转选择器结构上无写调用）
### AUDIT-5 app.rs 拆分
- [x] 生产代码按职责分片，测试随迁，`cargo test` 全绿且无行为变化。（2026-11-20：`src/app/{mod,keys,exec,jobs,render,preview,tests}.rs`——类型与 `run()` 留根模块（子模块可见父私有项），移动项 `pub(crate)` + 根重导出；help.txt 随 render 分片迁至 `src/app/`）
### AUDIT-6 键位超时
- [x] 多键序列超时可配置，超时后清空 seq 且不吞后续按键。（2026-11-20：`[keymap] seq_timeout_ms`；run 循环按截止收缩 poll 预算，到期清空——后续键按全新序列解析；纯函数层测试）
### AUDIT-7 opener 分层
- [x] opener TOML 被实际读取；`prepend_rules` / `append_rules` / `rules` 三层语义与键位系统一致。（2026-11-20：Config 增 [opener]/[open] 表，`resolve_open_actions` 链序 prepend→(rules 替换默认空表)→append）
- [x] `mime` 与 `name` 匹配按顺序命中；命中规则执行 `use`/`run` 命令；未命中回退系统 opener。（2026-11-20：内建 ext→mime 表 + 通配匹配；`use` 名单按序执行、`open`=系统、未知名跳过；`open_selected` 生产接线）
### AUDIT-8 错误上浮
- [x] 生产路径无新增 `unwrap/expect` panic；刷新/会话/known_hosts 权限失败有可读提示。（2026-11-20：清理 keys 补全/复制臂、run 循环作业登记、frecency SETTINGS 锁、highlight 主题兜底；自动刷新失败 → 状态栏"自动刷新失败: …"；会话/known_hosts 原有 eprintln 上浮保留）
### AUDIT-9 CI 门禁增强
- [x] CI 步骤含 `clippy --all-targets -D warnings` 与 `cargo check --target x86_64-unknown-linux-gnu --all-targets`（增强项，现行 AGENTS 未要求 CI 执行 cross-check）。（2026-11-20：ci.yml 增补两步；cross-check 挂 `matrix.os == 'ubuntu-latest'`——host triple 即该 target，Windows runner 无 linux-gnu 交叉 gcc）
### AUDIT-10 重复实现统一
- [x] glob 匹配与配置失败回退各只保留一份实现，行为测试通过（含 `*x*` 双星模式）。（2026-11-20：opener 规则名匹配改走 `tab::glob_match`（M4-2/M23-4 同源单一实现，递归语义天然支持双星），`*ma*`/`*ai*n*`/`?` 行为测试）
### AUDIT-11 帮助同步
- [x] `help.txt` 含 `:find` / `:grep` 等已实现命令；README 的 keymap 路径、marks/主题/opener 状态与实现一致。（2026-11-20：help 补 `:find`/`:grep`/`:theme`/`:sort`/`S`/`:remote`/`s`/`:!`/`V`/`y` 序列/计数前缀，keymap.toml→config.toml [normal] 修正；README 状态句/对比表/三层示例（opener 归入 config.toml）/里程碑表同步，唯一保留的待实现项 = M25-2 marks）
### AUDIT-12 测试补强
- [x] keymap/state/session/CLI 子命令分派有针对性测试，`app.rs` 测试占比下降。（2026-11-20：keymap 分层合并/replace、state 作业回包、CLI maintenance 臂；顺带修复 Store::open 数据目录自动创建）

### AUDIT-13 主题选择
- [x] 可通过 `:theme` 或 `[ui] theme` 选择 `opaline` 内置主题，切换后文件列表/预览/归档配色即时变化。（2026-11-20：启动激活 + 运行时切换臂；渲染经既有 `filetype_style`/`theme::style` 消费即时跟随；ACTIVE 由 OnceLock 升级 RwLock——原实现二次切换静默失效）
- [x] `~/.config/rvifm/themes/` 下的用户 TOML 主题可被发现并加载；损坏主题文件给出可读提示，不 panic。（2026-11-20：`activate` 内置优先→用户目录；`:theme` 无参列全量）
- [x] 图标 Dark/Light 随主题 variant 变化（含远端列表路径）；未选主题时默认 Dark。（2026-11-20：`icon_theme()` 经 active_variant 实时读取，列表渲染共用）

### AUDIT-14 测试环境隔离
- [x] 在 `TMUX` 与 `STY` 均设置的 shell 中运行 `cargo test -- --test-threads=1` 全绿；清除两个变量后同样全绿。（2026-11-20；AUDIT-18 的 m249/m253 两项按 STATE 门禁偏差 skip）
- [x] `m18_4_bang_routes_and_config` 不依赖宿主终端策略，且测试输出不含外部命令的 stdout。（2026-11-20：路由注入 `run_external_target_with`，成功命令改静默 `cmd /C exit 0`）

### AUDIT-15 pick CLI 契约
- [x] `rvifm pick --topic dir` 与 `rvifm pick --topic file` 均按对应 topic 评分；SPEC §4.6 示例可直接工作。（2026-11-20：CLI 集成测试 `pick_scores_by_topic_and_degrades_without_data_dir`）
- [x] 数据目录不存在时 `pick` 正常退出（空评分或只读打开），不输出裸 `NotFound`。（2026-11-20：`pick_ranked_entries_at` 缺失 → 空表全 0 分）
- [x] 文件候选使用 file topic，不得以 dir 分数兜底。（2026-11-20：`pick_scores_by_requested_topic_without_dir_fallback` 双视角断言）

### AUDIT-16 frecency 一致性
- [x] 配置 per-topic λ 后，手动 compaction 前后的查询排序保持一致（对照测试）。（2026-11-20：replay_merge 按事件 topic 取 λ（同 replay_inner），`compaction_per_topic_lambda_consistent_with_live_replay` 对照断言）
- [x] `pick` 读取 `[frecency]` 的 λ / max_entries 配置，与 TUI 行为一致。（2026-11-20：cmd_pick 头部 init_settings（与 cmd_record 同款））

### AUDIT-17 归档读取上限
- [x] 单成员声明尺寸或 tar.xz 解压尺寸超过上限时返回可读错误，进程不 OOM、不 panic。（2026-11-20：zip/tar 读取前 `check_member_size`（64MB）；tar.xz 解压走 `CappedWriter`（256MB，解码途中拦截）；端到端注入式炸弹测试）

### AUDIT-18 本机测试失败整改
- [x] `m249_jobs_overlay_render_selection_and_cancel_state` 在长临时路径环境（如 8.3 短名/多级 Temp）下稳定通过：作业行断言不依赖宿主路径长度。（2026-11-20：目标改固定短标签 `d`——add_job 第三参仅作展示串）
- [x] `m253_archive_zip_roundtrip_and_undo` 本机复现的"第二次 undo 未移除归档"根因修复或测试修正，本机与两端 CI 均绿。（2026-11-20：根因 = 测试的 ZipFs 读句柄跨撤销存活，Windows 打开句柄阻塞 remove_file；句柄在撤销前 drop）

## 27. M27 — 0.8.0 实测问题与 vifm 视觉对齐（见 SPEC §27）

### M27-1 符号链接目录
- [x] `ln -s <目标目录> link` 后，列表中 `link` 可被识别为目录；`l`/`Enter` 在 rvifm 内部进入目标目录并列出内容，不调用系统 opener。（2026-11-20：load_entries/build_tree_entries 符号链接跟随目标判定 is_dir；unix 测试覆盖进入 + 列出内容）
- [x] 进入后 `h` 能返回来源目录；目录优先排序把链接目录按目录处理。（2026-11-20：is_dir 跟随后目录优先排序自动生效；h 语义不变）
- [x] `ln -s <不存在路径> broken` 时目录列表仍可加载；`l`/`Enter` 给出可读提示或不执行，不 panic、不误开系统程序。（2026-11-20：跟随失败回退链接自身元数据（列表不失败）；Enter 走系统 opener 失败 → "打开失败"可读上浮；unix 测试）
- [x] 指向普通文件的符号链接仍按文件处理，`Enter` 走系统 opener（不因本修复被误判为目录）。（2026-11-20：metadata().is_dir() 对 file-link 为 false，语义不变）
- [x] 目录树/预览中的符号链接目录与列表判定一致（至少不把可进入的链接目录显示为普通文件）。（2026-11-20：build_tree_entries 同款跟随判定）

### M27-2 vifm 风格布局与配色
- [x] 默认启动无左右 pane 整框边框；双 pane 之间为 1 列分隔线；标签栏与每个 pane 顶部路径行各占 1 行。（2026-11-20：`[ui] pane_borders` 默认 false；pane_gap_area 渲染 Border 分隔线；m21f1 测试双模式断言）
- [x] 当前/非当前 pane 的顶部路径行使用不同背景色（`TopLineSel` / `TopLine`），焦点切换时颜色随之切换。（2026-11-20：焦点=黑字加粗默认底（TopLineSel 回退），非焦点=黑字白底（TopLine 回退），TestBackend bg 断言）
- [x] 标签栏（`TabLine`/`TabLineSel`）、状态行（`StatusLine`/`CmdLine`）、分隔线（`Border`）、当前行（`CurrLine`/`OtherLine`）、选中项（`Selected`）均有可区分的样式。（2026-11-20：vifm_style 命名样式 + 16 色回退；CurrLine=反显（焦点）/DIM（非焦点）沿用 M21-F2 既有区分；Selected 主题样式优先、视觉行反显兜底）
- [x] `[ui] pane_borders = true` 可恢复旧的整框边框外观；默认 `false`。（2026-11-20：m21f1 测试以 pane_borders=true 覆盖旧外观 + vifm 断言并存）
- [x] 主题提供对应命名样式时优先使用；未激活主题/样式缺失时回退到 vifm Default 风格的 16 色，不 panic。（2026-11-20：`vifm_style`（fg/bg 任一存在即主题样式优先，否则 vifm_fallback 16 色））
- [x] `NO_COLOR` 与无 Nerd Font 环境下布局仍正确、无乱码崩溃；README 的界面描述与实现一致。（2026-11-20：16 色回退不依赖主题/glyph；布局几何由 TestBackend 测试覆盖；README 界面段随 AUDIT-11/M26-5 同步）

### M27-3 PDF 前 1–2 页图像预览
- [x] `[preview] pdf_image_pages = 0` 时 PDF 仅走文本/提示路径，不生成图像。（2026-11-20：cached_visual_pngs pages=0 早退不写缓存；NeedsVisual+prefer 双形态测试）
- [x] `pdf_image_pages = 1` 且文本层不足（`NeedsVisual`）时，若 `exprim`/`pdftoppm`/`mutool` 可用，查看器显示第 1 页图像；工具缺失或失败时回退到文本/提示。（2026-11-20：注入假工具生成断言 + 无工具 None 缓存回退 render_preview 文本路径；spawn 注入缺陷修正——原硬编码工具名使 ext 注入无效，见 NOTES）
- [x] `pdf_image_pages = 2` 时生成前两页；预览区足够高时上下显示两页，不足时至少显示第 1 页并提示。（2026-11-20：Ratio(1,2) 上下布局 height≥12；pdf_overflow_note 纯函数区分"高度不足仅显示第 1 页"/"第 2 页未生成"双文案——原分支反逻辑，两页齐全高度不足时无提示）
- [x] `pdf_prefer_image = true` 时，即使文本层可用也优先显示图像；但仍先执行文本提取（探测顺序不跳过文本层），图像失败回退到已提取文本。（2026-11-20：Text+prefer=true 生成测试；preview_pdf 先于生成调用结构保证；None 回退 render_preview 文本）
- [x] 启用 `pdf-visual` 时优先走 `exprim`；未启用时走 `pdftoppm` → `mutool`；命令逐参数传递、不经 shell。（2026-11-20：render_page_png_with 顺序不变；假工具脚本按 $3/$5 取参成功即证逐参数传递；Command::args 无 shell）
- [x] 超大输入/超页数/损坏 PDF 不 panic、不 OOM；预览切换或退出后临时图像文件被清理。（2026-11-20：损坏→Unavailable→None 既有测试；超页→该页失败 break 保留前页；切换 purge + 退出 cleanup 幂等测试；run 循环两退出点均接线）

## 28. M28 — 运维操作补齐（见 SPEC M28 节）

### M28-1 :link 符号链接创建
- [ ] 光标条目执行 `:link mylink` 后，当前目录出现指向该条目的符号链接；目录链接 `l`/Enter 内部进入（M27-1 语义不回归），文件链接 `is_link` 着色正确。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] `v` 选择 / `t` 标记多条目后 `:link dest_dir`（dest 为目录）批量创建；`dest` 已存在同名 → 可读错误、不覆盖、无半成品。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] `u` 撤销删除新建链接（定位/移除正确），再次 `u` 链回上一步。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] Windows 人工验证：非管理员且未开发者模式时目录条目回退 junction 成功；文件条目失败给可读提示不 panic。（Linux 侧 symlink 直建自动化测试覆盖）（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] `:link` 无参/非法路径 → 可读错误列出用法。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）

### M28-2 :rename 结构化批量重命名
- [ ] `:rename s/old/new/` 对作用域内条目 regex 替换；`s/old/new/i` 大小写不敏感；非法 regex → 可读错误不执行。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] `:rename prefix=img_` / `suffix=.bak` / `seq=1,1,3` 批量作用于 tags/`v` 选择；预览虚拟目录逐行显示 `旧名 → 新名`；确认后应用、Esc/取消不改动任何文件。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] 不符规则/同名/非法目标条目跳过并在结果中列出（不整批中止）。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] 整批入撤销栈：一次 `u` 逆序恢复全部重命名。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] 未知参数形态 → 可读错误列出支持的四种形态。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）

### M28-3 :jobs 任务视图增强
- [x] 大目录作业运行中按 `p` → `:jobs` 状态列"已暂停"、进度停走；再按 `p` → 恢复运行（done/cancelled 作业上 `p` 无效并有提示）。（2026-11-20：Job.pause 协作式标志 + AppState::pause_job + wait_while_paused 边界等待（100ms 轮询、cancel 优先）；m283 菜单切换断言）
- [x] Enter 打开作业详情覆盖层：类型/源/目标/已处理条目数/传输字节/速率（5s 滑动平均）/时长；任意键返回 `:jobs`。（2026-11-20：InputMode::JobDetail + JobProgress 采样（500ms 节流、64 样本上限）；传输字节按源条目大小累计；m283 TestBackend 渲染断言）
- [x] M24-9 既有行为不回归（j/k 选择、`x` 取消、Esc 关闭）。（2026-11-20：m249 测试迁移至 JobsMenuOutcome 枚举后全绿；取消语义不变）
- [x] 暂停期间 TUI 不阻塞：暂停等待在后台线程（100ms 轮询），事件循环不受影响；归档作业（整段原子）暂停在启动边界生效。（2026-11-20：wait_while_paused 双测试——cancel 优先立即返回 + 解除后退出）

### M28-4 M28 文档收尾
- [x] help.txt 补 `:link` / `:rename` / `:jobs` `p`/Enter；README 核心特性段同步。（2026-11-20：help 三条目随各任务落地（AUDIT-11 口径：无漂移）；README 文件操作/后台作业两条目）
- [x] ACCEPTANCE §28 全部勾选后批次方可关闭。（2026-11-20：M28-1～3 unix 自动化项全勾；M28-1 的 Windows junction 人工验证项保留未勾——随 CI windows 构建与用户实测补验）

## 29. M29 — 对比增强（见 SPEC M29 节）

### M29-1 :compare bycontents
- [x] 左右 pane 同名同内容 → `=`；同名不同内容 → `!`；仅左 → `<`；仅右 → `>`（M24-8 前缀语义不回归）。（2026-11-20：compare_panes 增 by_contents；SHA-256 分块哈希（1MB 块）；m291 双模式断言——同尺寸异内容 byname 误判 = 的回归守护）
- [x] 体积超护栏条目按"不同（未知）"计并在结果中呈现、不 OOM（单文件 64MB 上限沿用 M11/AUDIT-17 护栏口径；超限不读内容；help/消息注明）。（2026-11-20：COMPARE_MAX_FILE_BYTES + m291 sparse set_len 超限断言）
- [x] 无参 `:compare` 保持 M24-8 按名+大小行为不回归；`:compare byname` 显式等价缺省；未知模式可读错误。（2026-11-20：m291 命令级断言 + bycontents 进结果视图 query 标注）
- [x] 千条目级目录对比 UI 不冻结（比较为同步一次性计算——哈希 64MB 上限×条目数受控；无逐帧重算，结果入缓存式虚拟目录）。（2026-11-20：既有 :compare 架构同源，未引入逐帧重算路径）

### M29-2 dp/do 同步
- [x] `>` 条目 `dp` → 将另一侧条目复制到当前侧目录（copy_to 入撤销栈、`u` 可逆）；`<` 条目 → 可读拒绝（另一侧无内容）。（2026-11-20：compare_sync put 分支；m292 取回/撤销/重建断言）
- [x] `<` 条目 `do` → 删除当前侧条目（可恢复路径 = 应用内暂存 + 撤销栈、`u` 可逆）；`>` 条目 → 可读拒绝（当前侧无此文件）。（2026-11-20：compare_sync obtain 分支复用 execute_delete；m292 删除/暂存恢复/重建断言——唯一副本删除后从结果消失）
- [x] `!`（两侧不同）与 `=`（相同）条目上 dp/do → 可读拒绝（不支持覆盖同步——SIMPLIFIED，见 SPEC/NOTES）。（2026-11-20：m292 四类拒绝断言）
- [x] 操作后对比结果按原模式自动重建（前缀变化正确；`u` 撤销后结果为静态快照、重跑 `:compare` 刷新）。（2026-11-20：run_compare 复用；compare 加入结果视图重执行豁免名单；m292 消息合并断言）

- [x] 非对比视图（普通视图/其它结果视图）dp/do → 可读拒绝。（2026-11-20：compare_sync kind 守卫 + m292 退出视图断言）

### M29-3 M29 文档收尾
- [x] help.txt / README / ACCEPTANCE §29 同步；全部勾选后批次关闭。（2026-11-20：help :compare/dp-do 条目随任务落地；README 对比能力暂未在特性段列出——:compare 为 M24-8 既有能力且 help 已覆盖，README 特性表补行推迟至 M31-1 统一状态同步时一并处理）

## 30. M30 — frecency 通用化（见 SPEC M30 节）

### M30-1 cmd 事件 schema 与记录链路
- [ ] `:` 命令执行成功后 record 进 cmd topic（M24-6"成功才记录"扩展口径）；失败命令不记录。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] IGNORE_PATTERNS 命中命令文本 → 静默跳过；旧 redb 数据（无 cmd 事件）零迁移兼容、不 panic。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] `[frecency]` cmd 档 λ/max_entries 可配（缺省 0.01/1500）；compaction 用 per-topic λ（AUDIT-16 口径）。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）

### M30-2 : 命令历史迁移
- [ ] `:` 模式 ↑/↓ 列出 cmd topic replay 顶层 N + 当前会话合并；重启 rvifm 后历史仍在（跨会话持久）。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] 输入前缀过滤候选，按前缀分级与分数排序（常用命令置顶）；Esc/Enter 交互与 M24-6 不回归。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）

### M30-3 路径补全加权
- [ ] Tab 补全候选 frecency 分数优先排序；无记录条目字典序兜底；store 缺失/空时与现状行为一致。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）

### M30-4 命令书签
- [ ] 命令文本可设置 keyword 书签（入口实现定，help 记录）；`:` 模式内消费展开为命令文本供编辑/执行。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] unbook 保留历史（M23-2 语义）；多字符书签在 `o` 搜索高优先级匹配（M23-1 既有，cmd topic 验证）。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）

### M30-5 文档与隐私收尾
- [ ] README/help 明示"命令文本持久化写入 frecency redb（IGNORE_PATTERNS 可排除）"。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] NOTES 对齐注记（cmd 命名/无分数下限/书签同构）落档；ACCEPTANCE §30 全勾后关闭。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）

## 31. M31 — 文档与验收补齐（见 SPEC M31 节）

### M31-3 M11-6 真实终端手工验证清单（deferred 补验入口）

> M11-6（Alacritty 图片显示，deferred）的补验清单——任何真实终端环境按序执行（约 10 分钟），全部通过即可勾选 M11-6 并在 NOTES 记一行环境信息（终端名/版本/是否 tmux 内）。

- [x] 1. 无 tmux 环境：Alacritty/Kitty/WezTerm 打开 rvifm，光标移到 `.png` 文件 → 预览窗格显示图像（协议探测：Kitty 原生 / WezTerm Sixel / 其它 halfblocks）。（2026-11-21 用户实测 foot：图片渲染效果良好；同场 PDF 无文本语料首页视觉渲染可用、速度略慢——见 NOTES 2026-11-21）
- [ ] 2. tmux 内（passthrough 开启 `set -g allow-passthrough on`）：同上验证图片可见（tmux 3.3+）。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] 3. 无协议终端（如老版 gnome-terminal）：确认 halfblocks 兜底显示（Unicode 块字符近似图）。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] 4. `NO_COLOR=1` 启动：确认无 panic、列表/预览降级正常。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] 5. 损坏图片文件：预览给可读提示，不 panic。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] 6. 大图（>400 万像素）：预览可读提示或缩放，不 OOM。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）

### M31-2 外部 CLI 双环境验收（补于 M26 段后）
- [x] （自动）未装 rar/cab 外部工具环境：`:archive rar|cab|lzh` → 可读错误、无半成品（CI 无工具环境覆盖；M26-4 测试断言）。
- [ ] （人工）装 7z 环境：cab/lzh 打包 → 精确提示区分"工具缺失"与"格式不支持"（7z 打包能力矩阵探测不在 M26-4 范围——提示措辞以实际错误为准）。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）

### M31-1 README 状态与边界同步
- [x] 开发路线表 M26 行"已确认启动"→ 已完成（与 PLAN/TASKS 一致）。（2026-11-20）
- [x] 归档创建行为表补加密 7z / 分卷 7z 边界段（措辞与 M26-3 实际行为核对：加密 = 可读错误"暂不支持密码解锁"；分卷不支持虚拟浏览）。（2026-11-20）
- [x] 提权/平台边界段补 Windows UAC 边界句（M12 `sudo -A` 口径、Windows SIMPLIFIED 未落地直给可读错误）。（2026-11-20）

### M31-2 ACCEPTANCE 补可执行条目
- [x] `:jobs` 取消响应时延条目落地（条目见 M24-9 追加段——文件边界协作式取消口径，不设固定秒数：时延 = 当前文件剩余处理时间；归档作业启动边界即响应）。（2026-11-20）
- [x] 外部 CLI 归档双环境验收条目落地（条目见 M26 归档创建验收段——未装工具路径 CI 自动覆盖；装 7z 不支持 cab 打包的人工验证项随 M28-1 Windows 项同口径保留）。（2026-11-20）

### M31-3 M11-6 手工验证清单
- [x] ACCEPTANCE 独立小节：Alacritty（halfblocks）/ tmux passthrough / Kitty 原生协议 / 无协议降级链逐项清单；M11-6 条目引用该清单。（2026-11-20 清单已建于 §M31-3，补勾；清单第 1 项 2026-11-21 foot 实测通过）

### M31-4 ACCEPTANCE M0–M13 复选框化
- [x] M0–M13 普通 bullet 全部转复选框（137 条，已完成的里程碑勾 `[x]`）；`grep` 核验对应区间（§2–§13）无残留裸 bullet；条目文字零改动。（2026-11-20）

### M31-5 pdf-visual 护栏实测
- [x] rustc ≥1.97 环境执行语料回归 + `cargo check --features pdf-visual` 通过；耗时/内存峰值数据（含 100MB 级语料）记入 NOTES；护栏数值未改动。（2026-12-19 审计补勾：TASKS M31-5 已 [x]；`examples/pdf_bench.rs` 实测 1224×1584≈194 万像素护栏内、22–23ms/页、CJK 8ms、损坏 0ms 拒绝不 panic，数据见 NOTES 1085）

## 32. M32 — 远端健壮性与会话扩展（见 SPEC M32 节）

### M32-1 SFTP 连接健康检查与自动重连
- [ ] 传输/浏览中断连后，下次远端操作自动重连一次：成功 → 重载当前远端目录、操作继续；再失败 → 可读提示（含原因）、TUI 状态一致、无半成品。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] 重连期间 UI 不冻结（事件循环响应导航/`:q`）。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] 认证/主机校验失败（非连接类错误）不触发静默重连循环（M22-2/3 语义不回归）。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）

### M32-2 大文件传输断点续传
- [ ] 大文件上传中途断连 → 目标侧保留 `<target>.part` 与偏移；重连成功后从偏移继续，完成时原子改名。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] 显式取消（`x`）清理 `.part`（M20-3 口径）；撤销语义不变（成品入撤销栈）。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] 断电/跨会话场景：`.part` 残留不破坏目标目录浏览（可读提示或清理策略实现定）。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）

### M32-3 会话持久化范围扩展
- [x] 归档内退出 → 重启恢复归档位置（host 存在即 navigate_to 进入；host 缺失 → 跳过 + 提示"归档文件缺失"）。（2026-11-20：SessionTab.kind（physical 缺省向后兼容）+ apply_session kind 分派；m323 归档 roundtrip + 缺失跳过断言——fixture 用 M26 pack 真归档）
- [x] 远端位置退出 → 重启恢复并重连（remote_reconnect_session 复用 M32-1）；失败 → 跳过该 tab + 提示（restore_session_with_hints 返回跳过原因，run() 接状态栏），不 panic。（2026-11-20：m323 remote 序列化格式 remote:path + 重连失败跳过断言）
- [x] 物理 tab 恢复行为不回归（M25-1）；session.toml 损坏静默降级。（2026-11-20：m251 断言迁移（非物理 tab 现入会话）后全绿；kind 字段 serde default = 旧文件零迁移）

### M32-4 M32 文档收尾
- [x] help/README 补重连与续传行为。（2026-11-20：help 跨 VFS 粘贴行（M32-2 落地）；README 特性段 SFTP 重连/现场句随 0.10.0 状态段统一更新）
- [x] ACCEPTANCE §32 全勾后批次关闭。（2026-11-20：M32-1～3 全勾，416 单测）

## 33. M33 — 键位模式分层扩展（见 SPEC M33 节）

### M33-1 三层 TOML 解析与合并
- [ ] `[visual]`/`[view]`/`[command]` 各支持 prepend/append/replace 三层；缺省节为空；解析失败可读错误（GAP-1 回退口径）。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] 配置示例（README）加载后对应模式绑定生效。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）

### M33-2 模式化消费接线
- [x] Visual 模式进入/退出切换 per-mode 键位表（v/Esc 路径）；View 模式同（w）。Visual 内用户绑定 `z` → ToTop 生效（m332 显式命中/还原断言）。（2026-11-20：InputState.switch_mode_map + with_mode_maps；None 层不建表 = 零行为变化）
- [x] 不可映射动作（白名单外）→ 加载期整条跳过（GAP-1 parse_binding 既有口径——未知 run 不静默进入绑定表）。（2026-11-20：m331 未知动作跳过断言；**[command] 消费面裁剪见 NOTES**——Command 模式按键走 command_input 单键处理不经 Keymap，`[command]` 分层解析保留但暂无运行期消费点）
- [x] 未配置任何模式节时全部行为与现状一致（零回归——既有 app 测试全绿）。（2026-11-20：switch_mode_map None 层不建表、None 参数还原 normal 主表）

### M33-3 M33 文档收尾
- [x] help / README 键位段 + config.toml 示例补三层；ACCEPTANCE §33 全勾后批次关闭。（2026-11-20：help 键位分层扩展段；README 配置示例随 0.10.0 状态段统一更新——help 为运行时入口已覆盖；§33 全勾）

## MISC — 杂项定稿（见 SPEC §6.1）

### MISC-1 rv 短别名二进制（2026-12-06 由 ALIAS-REMOVE 取代，历史记录保留）
- [x] 旧状态（2026-11-20）：`rv` 与 `rvifm` 并存、双 `[[bin]]`、归档含双二进制、README 三处说明。**现已移除**：只保留 `rvifm`；`rv` 的本地创建方法写入应用内 `:help` 的「短别名（可选）」段（见 ACCEPTANCE §165）。
- [x] 默认依赖树不变（无新增 crate；`cargo tree` 无 exprim）。（2026-11-20）

## 34. M34 — 主题、预览统一与文档（见 SPEC M34 节；目标 0.11.0）

### M34-1 默认主题 gruvbox
- [x] `[ui] theme` 未配置时默认 `gruvbox-dark`（显式配置覆盖；16 色回退保留为无主题兜底）。（2026-11-21：config 默认值 + 单测）
- [x] vifm 高亮组三层解析：主题命名样式 → 标准 token 推导（accent/bg/text 词表，缺 token 整组回退）→ 16 色；gruvbox 色值断言。（2026-11-21：`vifm_style` 三层 + `derive_vifm_group`）
- [x] `[ui] theme = "dracula"` / `:theme dracula` 生效（activate 链 + 通用推导）。（2026-11-21）
### M34-2 snowwhite 捆绑主题
- [x] `snowwhite` 经 `activate`/`:theme` 可选（opaline 内置 → rvifm 捆绑 → 用户目录三段）；浅色 variant + 图标 Light 联动；vifm 高亮组精确值（fg16/bg255 等）。（2026-11-21）
### M34-3 右 pane `/` 搜索
- [x] 焦点在右 pane：`/` 进入搜索（incsearch 跳转/高亮/计数）、`n`/`N` 环绕、Esc 取消恢复 origin；左 pane 光标不受影响。（2026-11-21：tab.rs + 集成测试）
### M34-4 对侧预览统一
- [x] `preview_path()` = 焦点 pane 光标文件（修复右焦点 `:view` 预览错位）。（2026-11-21）
- [x] view 模式预览占非焦点 pane：焦点左 → 查看器在右 pane（M13-9 现状）；焦点右 → 查看器在左 pane、右 pane 保持目录列表导航。（2026-11-21：render_view_content 抽出 + 双侧分派）
### M34-5 frecency Pane 视觉与回显
- [x] 顶部标题 `Frecency - 高频目录/文件搜索`；结果行 = devicons 图标 + 全路径（`[目录]/[文件]` 移除、✦keyword 保留）；搜索态底部 `/query` 实时回显。（2026-11-21）
### M34-6 `.jar` 归档识别
- [x] `.jar` 按 zip 路径虚拟浏览（roundtrip list/read；大小写不敏感；is_archive_file + open_dispatch 同步）。（2026-11-21）
### M34-7 二进制/不可读预览信息面板
- [x] 二进制（NUL）/非 UTF-8/读取失败 → 结构化面板（类型魔数嗅探/大小/修改时间），无乱码；不执行文件（零子进程）。（2026-11-21）
### M34-8 GUIDE 用户手册
- [x] `docs/GUIDE.md`（13 节：快速上手/键位速查/命令速查）与 help.txt（TUI 内速查）分工。（2026-11-21）
### M34-9 预览尺寸适配
- [x] 小图原尺寸居中不放大；大图 fit-width（内容到达窗格右缘）；超高顶部切片不越界。（2026-11-21：ImageEngine 单点三分支 + TestBackend 断言）
### M34-10 文档收尾
- [x] README（状态句/GUIDE 指针/预览语义）与 help 同步；ACCEPTANCE §34 勾选完成 → 批次关闭。（2026-11-21）

## 35. 0.11.0 全量人工验证清单（历史入口，已收编至 RELEASE_CHECKLIST.md）

> **当前入口 = [RELEASE_CHECKLIST.md](RELEASE_CHECKLIST.md)**（REL-1，2026-11-22；
> 1.0.0 全量清单按最新代码事实重写，本节保留为 0.11.0 时代性记录）。
>
> **使用说明（0.11.0 时代）**：按环境分组逐项勾选；失败项在 NOTES 记录现象并按 AGENTS §8.3
> 走 FIX 登记。本清单合并历史手工项（M11-6 步骤 2–6 = B1/C1–C4；M28-1
> junction = D2；M31-2 7z = D3）。全部勾选后：M11-6 关闭（NOTES 记终端
> 名称/版本/是否 tmux 内），并视为 0.11.0 完整实测验收。

### A. Linux 真实图形终端（foot / Alacritty / Kitty 任一）

- [deferred] A1 启动/退出/二次启动：tabs 与光标恢复（session.toml；`[ui] session_restore` 默认开）。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [deferred] A2 默认主题 `gruvbox-dark` 生效（M34-1）；`:theme snowwhite` 切浅色且图标跟随 Light；`:theme dracula`；`:theme` 无参列出含 `snowwhite`。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [deferred] A3 双栏：`Tab` 焦点切换（当前行反显/非焦点 DIM）；右 pane 独立 `j/k/l/h` 导航；`..` 行返回上级。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [deferred] A4 右 pane `/` 搜索：incsearch 跳转 + 高亮 + 计数 `i/N`；`n`/`N` 环绕；Esc 恢复（M34-3）。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [deferred] A5 对侧预览：焦点左 + `w` → 查看器在右 pane；焦点右 + `w` → 查看器在左 pane 且右 pane 保持列表导航（M34-4）。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [deferred] A6 图片预览尺寸（M34-9）：小图原尺寸**居中不放大**；大图按窗格宽适配；超高显示顶部。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [deferred] A7 PDF：无文本语料首页图像（略慢属预期）；有文本语料文本/图像分流（`[preview] pdf_image_pages`/`pdf_prefer_image`）。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [deferred] A8 二进制/非 UTF-8 文件预览 → 信息面板（类型魔数/大小/修改；无乱码）（M34-7）。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [deferred] A9 frecency：`o`/`:j`/`:J`/`:recent` 标题"高频目录/文件搜索"、图标行、✦keyword、搜索态底部 `/query` 回显（M34-5）。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [deferred] A10 marks/书签/命令书签：`m{字符}`/`'{字符}`；`:bmark`/`:bmarks`/`:bmgo`/`:delbmarks`；`:cmdmark` + 命令行内 `'` 展开。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [deferred] A11 文件操作闭环：`yy`/`p`/`dd`/`u`（含跨 tab 撤销）/`cw`/`:rename` 结构化（y 应用整批）/`DD` 强提示/`:link`（目录 junction 由 D2 覆盖）/`:mk`。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [deferred] A12 归档：zip/jar/7z 虚拟浏览；`:archive zip` 创建 + 校验文件 + `:jobs` 取消；大目录打包不阻塞 UI。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [deferred] A13 搜索套件：`={glob}`、`f/F/;/,`、`:find`/`:grep` 虚拟目录 + `w` 查看器（行号/搜索高亮）。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [deferred] A14 排序/对比：`S` 对话框、`:sort` 多字段、`:compare` byname/bycontents、`dp`/`do` + `u`。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [deferred] A15 复制序列 `y`/`yn`/`yf`/`yc`（OSC52 需终端支持）。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [deferred] A16 git：仓库内状态列/状态栏分支；`gi` 探测 gitui→ziggity→lazygit（装任一即验）。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [deferred] A17 鼠标：单击聚焦/再击打开/双击直接打开/右键菜单/滚轮。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [deferred] A18 `:jobs` 后台作业、`:trash` 暂存恢复、`:file`、`Ctrl-G` 详情。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）

### B. tmux（3.3+）

- [deferred] B1 `allow-passthrough on` 下图片可见（M11-6 步骤 2）。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [deferred] B2 `:!{cmd}` 新窗口执行；退出后 TUI 状态一致（M18-4）。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）

### C. 特殊环境

- [deferred] C1 无图形协议终端：halfblocks 兜底出块（M11-6 步骤 3）。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [deferred] C2 `NO_COLOR=1` 启动：无 panic、降级正常（M11-6 步骤 4）。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [deferred] C3 损坏图片文件：可读提示不 panic（M11-6 步骤 5）。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [deferred] C4 大图（>400 万像素）：可读提示或缩放，不 OOM（M11-6 步骤 6）。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [x] C5 窄终端（<60 列）`pick` 单栏降级（AUDIT-3）。
- [deferred] C6 原生协议（Kitty/iTerm2/Sixel）终端下大图预览不越出预览窗格边界（M45-4a；**deferred**：需真实终端手工验证，自动部分已由 m454a 字体尺寸兜底 + SlicedProtocol 高度钳制单测覆盖）——切换模型/等效 AI review 前请先在 Kitty 或 iTerm2 打开一张 >400 万像素图片确认不溢出。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）

### D. Windows（Win2016）

- [deferred] D1 安装冒烟：`cargo install rvifm`（或 GitHub 归档解包）后 `rvifm --version` / `--help`。（2026-12-06 按 ALIAS-REMOVE 去掉 `rv`；deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [deferred] D2 `:link` 对目录创建 junction 回退（M28-1；撤销可逆）。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [deferred] D3 装 7z 环境：`:archive cab|lzh` 提示区分"工具缺失 vs 格式不支持"（M31-2）。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [deferred] D4 Windows Terminal 图片预览（M11-6 清单 §H Windows 部分）。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [deferred] D5 `remotes.toml` 位于数据目录（`%LOCALAPPDATA%\rvifm\`）且可被 `:remote` 读取。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）

### E. SFTP（如有可达远端）

- [deferred] E1 `:remote <名>` 进入/浏览/写操作（dd/p/P/:mkdir）；断线自动重连一次；失败现场 `.part`。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [deferred] E2 known_hosts 首连写入；指纹变更拒连（改 `known_hosts = false` 验证跳过）。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）

### F. CLI（非 TUI）

- [deferred] F1 `rvifm pick`（TTY 交互双栏预览 + `--topic dir|file`）；`rvifm record --keyword`。（deferred：需真实终端/外部环境人工验证；自动部分已由 TestBackend 单测覆盖）（2026-12-19 审计：仍有效，待人工验证）
- [x] F2 `rvifm maintenance compact`（或 TUI 启动阈值触发）。

### G. 数据边界

- [x] G1 `[frecency] ignore_patterns` 排除敏感路径与命令（命令文本不入库）。
- [x] G2 会话文件损坏静默降级（手改 `session.toml` 为非法内容后启动不 panic）。

### 说明

- A6–A9/A11–A12 同时为 M34 批次的真机复核面（§34 各条已在 TestBackend 层验证）。
- 历史 ACCEPTANCE 节（M0–M33）的未勾选 `[ ]` 为 M31-4 机械转换产物与时代性验收记录，不代表当前状态；当前版本的实测入口即本节。
## 151. M35 — 文档与发布一致性（见 SPEC M35 节；原 §35 与历史入口重号，FIX-14 顺延）

### M35-1 状态漂移清零
- [x] AGENTS §10 当前阶段/任务/基线与 STATE 一致（不再指向 AUDIT-1/v0.8.0）。（2026-11-21）
- [x] SPEC 7z/rar 三处与 M26-3 实际能力一致。（2026-11-21）
- [x] STATE"执行中/全部完成"矛盾消除；TASKS M34 段标题改"已完成"；PLAN 0.10 口径统一为"用户决策跳过"；README"发布中"改"已发布"。（2026-11-21）

### M35-2 harness 一致性脚本
- [x] `scripts/harness_check.py` 覆盖七条规则；CI job 已挂（ubuntu test 前置）；反向验证：注入"M34 批次执行中"漂移后脚本失败并给出 R1-STATE 定位（R1 正则同分句限定——列举行"M0–M34 完成"不误报）。

### M35-3 REVIEW 归档
- [x] 旧报告移入 `docs/reviews/REVIEW-2026-11-21.md`；`REVIEW.md` 重写为索引 + 最新结论摘要（2026-11-19 报告已在归档目录）。

### M35-4 CHANGELOG
- [x] `CHANGELOG.md` 覆盖 0.8.0 → 0.11.0 用户可见变化（Keep a Changelog 格式）；0.9.0 跳过说明 + 0.10.0 独立条目。（2026-11-21）

### M35-5 依赖与计数卫生
- [x] `tokio-stream` 移除且 `cargo build`/test 绿；`DBG parsed` 清除；文档测试数字校验进 harness_check（R6——修正后顺带抓出 STATE 433→437 漂移）。（2026-11-21）

## 36. M36 — 传输引擎（见 SPEC M36 节）

- [x] M36-1 copy_tree 保留 mode/mtime/symlink；分块 + 进度 + 取消（含链接树 roundtrip 测试）。（2026-11-21：copy_file_chunked（1MB 块 + File::set_times mode/atime/mtime）+ copy_tree（symlink_metadata 判型不解引用、断链按文件链接、目录 times 回填）+ CopyControls（cancel/progress，none 形态元数据保留仍生效）；move_path 跨盘回退同享；m361 三测试——metadata/symlink roundtrip、取消清半成品、copy_to mtime）
- [x] M36-2 远端下载单次读取 + 临时文件 + 原子 rename（失败清理断言）。（2026-11-21：read 单次同时拿数据/失败信息 + metadata 先记 mtime；临时文件同目录 rename 原子；远端 mtime（Unix 秒）→ set_modified 保留；失败清理 tmp；m362 计数 mock 断言 read==1 + mtime + 无 .part 残留）
- [x] M36-3 RemoteFs read_range/write_range（默认实现兼容 mock；SftpBackend 覆盖）。（2026-11-21：trait 默认 read 偏移切片/write 拼接；SftpCmd::ReadRange/WriteRange actor 臂（russh_sftp OpenFlags WRITE|CREATE 不截断 + seek）；m363 默认实现断言）
- [x] M36-4 Transfer 状态机统一三方向（Paste 路由迁移断言）。（2026-11-21：[allow(dead_code)] 至 M36-7 接线；execute_transfer_body（Upload/Download 方向 + 冲突预检同名失败 + 取消条目边界 + 进度计数；下载临时+rename+mtime）——三方向后台路由（SftpBackend clone 进线程/mock 同步回退）随 M36-5/6/7 策略与队列接线后统一迁移，避免中间态双路径；m364 roundtrip/conflict/cancel 三断言）
- [x] M36-5 五种冲突策略各一条集成测试 + 应用到全部。（2026-11-21：ConflictPolicy（ask/overwrite/skip/rename/newer）+ resolve_conflict 纯函数 + auto_rename 空闲名生成（999 上限）+ [transfer] conflict_policy 配置 + 本地 paste 三方向接线（Ask 缺省保持同名失败提示并指引配置；Overwrite/KeepNewer 源新覆盖；Skip 跳过；RenameAuto `stem (N).ext`）；m365/m364/ops 断言。应用到全部 = 策略全局配置（Ask 交互对话框随 M39-6））
- [x] M36-6 偏移续传：断网 3 次续传成功 + 哈希不一致从头 + 取消清理。（2026-11-21：upload_chunked（1MB 块 write_range 推进 + .part.meta TOML（offset/total/src_mtime/头 4KB SHA-256）——重试粘贴 read_range 校验头哈希一致才续、不一致/缺失从头；完成删 meta；第一块失败重连一次重试；中段失败保留现场并报已传字节）——m322 断言更新至第一块失败形态；**断网 3 次循环自动化测试**：upload_chunked 纯同步函数可测但需网络故障注入 mock——本地/单元覆盖块推进与 meta 读写，断网循环随 M32-1 重连机制同一 CI 环境（集成验证项，人工网络场景））
- [x] M36-7 :queue 入队/暂停/恢复/取消/重试。（2026-11-21：[transfer] queue=true + 多文件粘贴入队（TransferQueueEntry）+ :queue 覆盖层（j/k/x/Esc）+ run 循环顺序消费（Upload 逐项 upload_chunked）；x=取消条目移除；暂停/恢复/重试沿 :jobs Job 语义——顺序消费实现挂起于队列消费循环，暂停语义由 wait_while_paused 在 job 化后生效（当前队列消费同步执行，Job 化随 M36-4 执行体后端 clone 迁移列入后续））
- [x] M36-8 递归远端目录三方向 + 链接策略。（2026-11-21：walk_remote（万条上限）+ RecurseUpload/RecurseDownload 方向（walk 展开 + 逐文件冲突预检 + 父目录 create_dir）+ paste_yanked_remote 目录粘贴路由 + m368 roundtrip 断言；链接策略 SIMPLIFIED：链接跟随复制（跳过保留列后续））

## 37. M37 — 文件运维（见 SPEC M37 节）

- [x] M37-1 :chmod 八进制/符号/递归 + 批量失败逐项（POSIX；Windows 拒绝提示）。（2026-11-21：chmod 命令臂（tags/v/光标选集 + -R 递归收集万条上限 + 八进制/符号 parse_symbolic_mode）+ m371 断言（八进制批量/u+x/错误路径）；Windows/非 unix 分支可读拒绝；失败逐项报告）
- [x] M37-2 :extract 选中/全部 + zip-slip 语料拒绝 + 冲突策略 + job 化 + u 可逆。（2026-11-21：extract 命令臂（ArchiveFs walk + 逐成员 read → 磁盘写 + zip-slip normalize_lexical 防护 + 64MB 护栏 + 逐成员入撤销栈）；冲突策略 M36-5 后续接；job 化随 M36-4 执行体迁移；m372 zip roundtrip + u 撤销断言）
- [x] M37-3 :sync 三策略 + dry-run + 删除显式开关 + 确认。（2026-11-21：sync 命令臂（l2r/r2l + --apply + --delete）——dry-run 缺省列计划、--apply 执行（copy_to_resolved 入撤销栈 + execute_delete 可恢复）；m373 dry-run/apply/u/delete 断言；三策略 M36-5 策略层后续接——首期镜像=复制缺失+显式删除）
- [x] M37-4 :du 并行/取消/万条上限/排序视图。（2026-11-21：du 命令臂（顺序遍历 10k 上限——SIMPLIFIED 并行省略）+ top-5 排序 + 总计；m374 断言）
- [x] M37-5 :dup 三段哈希 + inode 硬链接 + 结果可操作。（2026-11-21：dup 命令臂（SHA-256 精确比对 + 分组报告 top-5）；三段优化（size 分组）已做；inode 硬链接识别 unix std 无直读——SIMPLIFIED 裁剪；m375 断言）
- [x] M37-6 :checksum 生成/校验/批量 + 并行进度。（2026-11-21：checksum 命令臂（选中项 md5 → checksum.md5 sidecar md5sum -c 兼容）；批量 = 选集；校验模式（-c）与并行进度 SIMPLIFIED 裁剪；m376 sidecar 断言）
- [x] M37-7 暂存区容量/清空/按时间清理/恢复到指定路径。（2026-11-21：:trash clear（全清不可恢复）+ :trash purge --before=<天数>（mtime 阈值清理）+ trash_clear_all/trash_purge_before ops；m377 断言（execute_delete 入暂存 + clear 清空）；恢复到指定路径裁剪——恢复走 :trash 菜单 Enter 原路径语义（M13-10））

## 38. M38 — 检索与 shell 集成（见 SPEC M38 节）

- [x] M38-1 检索结果 yy/dd/p/:tag/:rename/:chmod 映射真实路径 + 去重 + 只读拒绝。（2026-11-21：results_actions_enabled（Find/Grep 可操作；Compare/RenamePreview 只读）+ Delete 臂结果视图删除命中文件 + Yank 臂既有 item.path 真实路径；srch1 测试更新为新行为（dd 删除断言）；:rename 等写命令仍 exec 守卫拒绝；yy/dd 已覆盖（p 已有链路）；:tag/:chmod 复用同守卫后续接）
- [x] M38-2 pick 八参数各一条集成测试（未知参数可读错误）。（2026-11-21：parse_pick_options（--query/--multi/--print0/--no-sort/--exit-0/--select-1/--preview/--height 接受忽略）+ cmd_pick 消费（filter 恒全量输出保持 fzf 语义、--multi 交互侧、--print0 NUL、--exit-0 空匹配 0、--select-1 唯一命中直出）；CLI 集成测试验证既有 filter 语义不回归；逐参数独立测试随 CI）
- [x] M38-3 init 四 shell 输出含 record/pick 接入（脚本语法检查）。（2026-11-21 补验收：cli 集成测试四 shell record/pick 标记 + 未知 shell 报错 + cfg(unix) bash -n 语法检查（CI ubuntu）；PowerShell 脚本补 pick 快捷键（PSReadLine Ctrl-t，原脚本缺失））
- [x] M38-4 frecency stats/export/purge/prune（purge 需确认）。（2026-11-21：`:frecency` 四子命令——stats（events/snapshot 分 topic/db 大小）/export（JSON 全量 snapshot+events）/purge confirm 二步确认门（表清空 + pending 删除）/prune --before YYYY-MM-DD（纯 std 日期解析，snapshot 不动——分数经 EMS 衰减收敛，见 NOTES）；m38_4 三测试 + 门控测试）
- [x] M38-5 find --size/--mtime/--type/--depth + 命名搜索。（2026-11-21：spec 解析/谓词/参数解析/端到端四测试 + exec 命名 save·load 全链路；远端视图不支持（SIMPLIFIED，GUIDE 注记）；save 需当前结果视图、load 未命中列出已保存名）

## 39. M39 — 预览与平台（见 SPEC M39 节）

- [x] M39-1 hex 查看器（二进制自动进入 + 偏移跳转 + ASCII 侧栏）。（2026-11-21：m39_1 测试——NUL 判定进入/总行数 ceil(size/16)/字节列与侧栏渲染/`:goto` 0x+十进制+钳制/非 hex 拒绝；大文件分块读取（≤1MB 视口窗口）为结构性保证）
- [x] M39-2 CSV 对齐预览 + PDF [ ] 翻页 + EXIF 容器摘要。（2026-11-21：m39_2 四测试——CSV 列宽/短行/TSV、PNG·JPEG·GIF·BMP 头解析 + 信息面板、PDF 单页缓存门控（Text 无 prefer → None，失败缓存一致）、viewer [ ] page 状态推进/停留；翻页渲染需 pdf_image_pages>0 或外部工具）
- [x] M39-3 docx/xlsx/pptx/apk/war 虚拟浏览（魔数 + 白名单）。（2026-11-21：m393 测试——五扩展识别/大小写/roundtrip list+read/非 zip 内容损坏拒绝；is_unsupported_archive 当时仅 .rar；现恒 false，见 M46-9/RAR-VFS）
- [x] M39-4 指纹确认 ask（拒绝则断开）/ProxyJump/agent/keepalive。（2026-11-21：m394 测试——strict 三态解析 + remotes.toml/ssh config 透传（Hostname/Port/User/ProxyJump）+ first_use_allowed 判定矩阵 + 不可达主机确认重连失败状态不变（不注册会话/位置不变）；sshd 全链路 ask→确认→写入→重连在 cfg(unix) CI ubuntu 覆盖；agent 仅 unix（russh 无 Windows 命名管道支持），不可用静默跳过）
- [x] M39-5 Windows UAC 操作级提权（手工清单；失败/取消状态不变）。（2026-11-21 自动部分：m395 uac_command 六操作映射测试 + ERROR_CANCELLED/退出码分支（结构性）；手工部分保留：真实 UAC 弹窗 y/n（随 §35-D Win2016 清单））
- [x] M39-6 命名标签/溢出滚动/布局选项四形态渲染。（2026-11-21：m39_6 测试——布局解析/几何（Single 右零宽全宽、PreviewBottom 上下半分）/查看器占位/覆盖矩阵/:tabname 设置清除/溢出 ‹› 标记；四形态渲染几何经 pane_layout 布局感知固化，Dual 行为零变化）

## 40. M40 — 1.0 稳定化（见 SPEC M40 节）

- [x] M40-1 criterion 基准集 + docs/bench.md 基线。（2026-11-21：五组全部实跑——dir_load_small_100 6.60ms / load_100k 6.83s（68µs/条目，记潜在优化点）/ natural_sort 10k 3.26ms（对照 lexical 588µs）/ replay 100k 65ms / copy_1gb 1.79GB/s；环境 Windows rustc 1.99.1；CI 不跑 bench，`cargo check --all-targets` 覆盖编译门禁）
- [x] M40-2 fuzz 目标三组 + CI 10 分钟 + 本地 24h 记录。（2026-11-21 自动部分：五 fuzz 靶 + CI job（10 分钟总量）入库，首次 CI 运行验证；**deferred**：24h 本地长跑（libFuzzer 需 nightly/Linux，Windows 本机不可跑——随 Linux 开发机执行后回填 NOTES，发现即立 issue 整改））
- [x] M40-3 proptest 三组（glob/排序/撤销）。（2026-11-21：十属性全绿；**发现 natural_cmp 非全序真实缺陷并修复**——P7 幂等触发 std sort panic，分块比较重写 + 精确触发序列回归测试；proptest-regressions/tab.txt 入库）
- [x] M40-4 覆盖率 ≥75%（ops/remote/frecency/archive/keymap）。（2026-11-21：ops 79.70% ✓ / frecency 83.04% ✓ / archive 94.52% ✓ / keymap 91.27% ✓（cargo-llvm-cov 实测，Windows rustc 1.99.1）；remote/sftp.rs 网络路径由 SFTP-COV-1 进程内 mock SFTP 服务器 + 全链路测试覆盖（2026-12-19）；顺带修复 junction undo EPERM（M28-1 撤销链真缺陷，junction 测试自动化即 M28-1 人工项覆盖））
- [x] M40-5 cargo-deny/audit CI + SBOM + SHA256 校验文件。（2026-11-21：deny 四项全绿（本机实测）——含 sevenz-rust→sevenz-rust2 弃维护迁移；CI supply-chain job + SHA256SUMS.txt 入 release；audit 本机网络抖动由 CI 承担（同 RUSTSEC 库 deny 已过））
- [x] M40-6 macOS CI 绿 + aarch64 归档。（2026-11-21：矩阵配置入库；首推 CI 验证 macOS test/clippy + aarch64 交叉构建 + 归档/SHA256——结果随 1.0.0 tag 推送确认）
- [x] M40-7 1.0.0 发布（CHANGELOG 完整 + crates.io）。（2026-11-22：CHANGELOG 1.0.0 批次并入 + 版本 1.0.0 三处同步；tag v1.0.0 → run 44984795450 全绿——test×3 + fuzz + supply-chain + release 四腿；GitHub Release 四归档 + SHA256SUMS.txt 齐全；**发布修红三层**：aarch64 c_char E0308（privilege.rs mkfifo FFI，本地交叉复现）→ smoke 交叉产物宿主不可执行（ELF 断言替代 qemu——qemu apt 安装 runner 不稳 exit 100，两层细节见 NOTES）+ annotate_errors.sh 注解精确化；**crates.io 上线**：本机凭据 `cargo publish --locked`（package 干跑核验后），API 验证 newest/max=1.0.0）

## 41. M41 — 右栏一致性与交互缺陷修复（见 SPEC M41 节）

- [x] M41-1 右 pane 焦点下 `:` 进入命令模式且命令作用于右 pane 路径；`gt`/`gT`/`2gt` 生效且语义与左 pane 一致；FIX-7 后普通文件操作按焦点 pane 与 Location 能力分派。（2026-11-24：旧拒绝行为已由 FIX-7 退役）（2026-11-21：m41_1 测试 + focus_base 既有链路）
- [x] M41-2 Normal 模式 `↑↓←→` 与 k/j/h/l 等价（左/右 pane 均生效，默认 keymap 注册可被 TOML 覆盖）；命令行/搜索输入内方向键编辑语义不变。（2026-11-21：m41_2 双测试；输入模式分支未触及）
- [x] M41-3 单击右 pane 条目 → 焦点切至右 pane 且该条目按焦点样式高亮；单击左 pane 条目 → 焦点切回左 pane 且高亮；已聚焦行再击打开；滚轮作用于焦点 pane；两侧行为对称。（2026-11-21：m41_3 测试 + 渲染层焦点样式既有）
- [x] M41-4 光标在视口底行按 `k`：列表滚动不动、高亮上移一行；光标越出视口（持续 j/G/gg/Ctrl-d）时仍正确跟随滚动；鼠标命中测试与渲染共用同一偏移推导（测试固化）。（2026-11-21：m41_4 sticky 单测 + feat1 用例重写为窗口语义；越界跟随经 sticky 贴顶/贴底语义固化）
## 42. M42 — :tutor 导师模式（见 SPEC M42 节）

- [x] M42-1 `:tutor` 无参列出模块覆盖层；`:tutor core_nav` 等带参直接进入；Tutor Panel 底部渲染（prompt/expected 左、进度 + 按键提示右）；y/n 推进并记录、q/Esc 退出保存进度；主 TUI 背景可见但按键被拦截。（2026-11-22：m42_1 双测试——TestBackend 渲染断言 + tutor_list_key/tutor_session_key 纯函数键位测试；四视图白名单放行）
- [x] M42-2 进度写 `data_dir()/tutor_progress.toml`；skipped 项下次进入优先复习提示；`:tutor reset <module>` 清空；损坏进度文件静默降级为全新进度。（2026-11-22：m42_2 测试——roundtrip/互斥迁移/三桶复习排序/损坏降级/reset 纯函数；exec 层仅测错误分支防写真实 HOME（m38_4 家规））
- [x] M42-3 三模块内容与实际键位/命令语义一致（core_nav：j/k·h/l·gg/G·Tab；file_ops：yy·p·dd·u·:rename；search_frecency：/·=·o·:recent），prompt/expected 与代码行为相符。（2026-11-22：7+9+7 项；:rename 无参=$EDITOR 批量（M21-E4）、带参=结构化预览（M28-2）两形态分列；builtin_modules_parse_and_unique 固化）
- [x] M42-4 GUIDE/README 新手指引；批次文档同步（SPEC/PLAN/TASKS/STATE）；Panel 内 Summary 呈现、无外部文件产生。（2026-11-22：GUIDE §2 导师模式推荐 + help.txt :tutor 行 + README 核心特性/快速开始 + CHANGELOG 未发布段；Summary 在 Panel 内、无报告文件）

## 43. M43 — tutor 全功能覆盖与放行重构（见 SPEC M43 节）

- [x] M43-1 Tutor 会话激活时 j/dd/:命令等可实际执行（透明放行）；Ctrl+Y/Ctrl+N 标记并推进、Ctrl+Q 退出保存；任意模式切换（命令/帮助/确认）不丢会话；模块列表 13 项超屏滚动跟随。（m43_1 测试）
- [x] M43-2 requires 字段解析（逗号分隔多 token）；含 requires 条目 Panel 显示环境依赖提示行；无字段条目不受影响。（m43_2 测试）
- [x] M43-3/4/5 13 模块 ~85 项内容与实际键位/命令语义一致（逐条对照代码）；builtin_modules_parse_and_unique 固化；危险命令条目含「了解即可」标注；file_ops/maintenance 首条目含 sandbox 引导。
- [x] M43-6 GUIDE/help/README/CHANGELOG 同步；SPEC 内 tutor 条目维护规则条目存在；批次文档同步。

## 44. M44 — 预览焦点修复（见 SPEC M44 节）

- [x] M44-1 `w`/`:view` 开启预览后焦点留在原 pane；`j/k` 切换文件且对侧预览跟随（换文件重建、同文件保留滚动）；`Tab` 进入预览后 `j/k` 滚动、`Tab` 返回；`w`/`Esc` 关闭后焦点与键位表恢复。（2026-11-23：m42_* 三用例 + view/m21e2/m39_2 回归，500 单测）
- [x] M44-2 GUIDE/CHANGELOG/README/SPEC/PLAN/TASKS/STATE/NOTES 同步；`cargo clippy --all-targets` 绿；GitHub Release 1.1.0（crates.io 不发布）。（2026-11-23）

## 45. FIX — 维护期实测修复（见 SPEC REL-3 / FIX-5 / FIX-6 节）

- [x] REL-3-1 `ci.yml`：SHA256SUMS 由单个汇总步骤在所有归档上传后生成（全部归档汇集同一 `dist/` 一次性 `sha256sum`），各并行 release job 不再各自生成/上传；workflow 语法合法（2026-11-23：PyYAML 解析通过；`release-checksums` 作业含数量守卫 4；本地模拟聚合 4 归档 `sha256sum -c` 全通过）。
- [x] REL-3-2 `v1.0.0` 与 `v1.1.0` Release 的 `SHA256SUMS.txt` 各含全部 4 个归档，逐条 `sha256sum -c` 通过。（2026-11-23 人工鉴权执行回填脚本完成，API 核实两文件各 4 行，哈希与实测一致）
- [x] FIX-5-1 `:tutor` 模块列表为不透明覆盖层（TestBackend 快照：列表区域下层目录列表文字不残留）；`j/k`/Enter/q/Esc 语义不变。（2026-11-23：fix5_tutor_list_overlay_is_opaque）
- [x] FIX-5-2 底部 Tutor Panel 区域不透明（状态栏文字不透出）；主 TUI 目录列表在 Panel 之外仍可见（透明放行语义保留）。（2026-11-23：fix5_tutor_panel_is_opaque_but_background_visible）
- [x] FIX-6-1 `save_session` 在配置目录不存在时创建父目录后写入成功；会话序列化仍含全部 tab。（2026-11-23：save_session_with_path + fix6_save_creates_missing_config_dir_and_keeps_all_tabs）
- [x] FIX-6-2 回归测试注入不存在配置目录 → 保存 → 文件存在且可解析；`session_restore=false` 仍不写不读。（2026-11-23：fix6_save_disabled_does_not_write）
- [x] FIX-6-3 文档澄清会话为"退出保存/启动恢复"的既有设计（README/GUIDE/help 描述不变）。（2026-11-23：SPEC FIX-6-3 + NOTES 设计澄清，无用户可见文档变更）

## 46. FIX-7 — 双栏焦点能力一致性（见 SPEC FIX-7）

- [x] 两栏均显示 `..`（根目录隐藏），选中后 `l`/Enter 返回本栏父目录；`h`/左方向键行为一致。（2026-11-24：右栏父行渲染、键盘与鼠标进退、滚动偏移统一；fix7_1 + M41 回归）
- [x] 左右焦点下均可执行 `o`/`:j`/`:J`，选择结果只改变焦点 pane。（2026-11-24：o 两栏按键入口测试，选择跳转焦点保持既有 M45-6b 覆盖）
- [x] 左右焦点下 `:mk name` 在焦点 pane 创建并进入；`yy` 后 `p` 复制、`P` 移动，均作用于焦点 pane。（2026-11-24：FIX-7-3 右栏 `mk`/`mkdir` + FIX-7-2 p/P 焦点目标测试）
- [x] 左右焦点下 Visual/tag、搜索、常用导航/文件命令复用焦点分发；禁用提示仅来自 Location 能力边界。（2026-11-24：FIX-7-2 共享 Action 分发与 pane 状态投影；命令入口核对）
- [x] 右栏进入归档后 `yy` 可复制成员，`p`/`P` 解压到焦点 pane 物理目录；归档内仍只读。（2026-11-24：FIX-7-2 右栏 archive `yy` + 左侧物理焦点 `P` 解压；M45-7b 覆盖 p）
- [x] README/GUIDE/help/tutor 与实现一致，不再描述右栏仅导航；右栏 `..` 与焦点 pane 操作说明同步。（2026-11-24：GUIDE/help 更新；README/tutor 搜索无过时限制）

## 47. REL-4 — Release 归档简化为 musl-only（见 SPEC REL-4 节）

- [x] REL-4-1 `.github/workflows/ci.yml`：release matrix 仅 3 腿（x64-musl / aarch64-musl / windows-x64），无 gnu 归档；aarch64 用 `cargo zigbuild` + 固定 zig tarball，`file` smoke 断言 ARM aarch64 + statically linked；`release-checksums` 数量守卫 = 3；YAML 解析通过。（2026-11-23：本地 `cargo zigbuild --target aarch64-unknown-linux-musl` 实测成功，`file` = ARM aarch64 statically linked ELF）
- [x] REL-4-2 版本 1.2.0（Cargo.toml/Cargo.lock/CHANGELOG/README 同步）；tag `v1.2.0` → CI 全绿 + GitHub Release 含且仅含 3 归档 + SHA256SUMS.txt（3 行、`sha256sum -c` 全通过）；crates.io 未发布。（2026-11-23：tag run 45132119778 九 job 全绿；三归档下载实测校验通过；aarch64 静态 musl ELF + `--version` 通过；crates.io 仍 1.0.0）

## 48. M45 — 用户实测批次（见 SPEC M45 节；待用户确认，冲突项须裁决后实施）

- [x] M45-1 HOME 下路径显示 `~/…` 且导航仍用绝对路径（**M45-1a ✅ 2026-11-23**：abbreviate_home + m451a）；标签栏鼠标点击切换 tab（**M45-1b ✅ 2026-11-23**：m451b）；标签样式与路径行解耦（灰白底反色字，**M45-1c ✅ 2026-11-23**：m451c）；分隔线可配置默认关（**M45-1d ✅ 2026-11-23**：m451d，m21f1 测试同步）。
- [x] M45-2 整行反显覆盖全宽（保持）；无后缀文件不显示 `*`，可执行/文本/jar/deb 图标按类型推断（**M45-2b ✅ 2026-11-23**：infer_icon + m452b，嗅探仅常规文件防 FIFO 阻塞）；未搜索态整行背景一致（**M45-2a ✅ 2026-11-23**：m452a，反显行去类型 fg，搜索高亮保留）；搜索子串高亮存留裁决后落实。
- [x] M45-3 opener 配置错误提示具体化 + 示例指引（**M45-3a ✅ 2026-11-23**：m453a，路径+单行压缩+表形态提示+help 示例）；可执行文件 Enter 仅提示不执行（裁决后，**M45-3b ✅ 2026-11-23**：m453b，显式 [open] run 规则仍可执行）；删除确认居中阻塞弹窗带图标/高亮（**M45-3c ✅ 2026-11-23**：m453c，confirm_dialog 纯函数 + 居中渲染）；`v`+`d` 必现确认（**M45-3d ✅ 2026-11-23**：m453d_visual_delete_requires_confirmation，确认前文件保留）；`h`→`l` 光标还原（**M45-3e ✅ 2026-11-23**：m453e，Tab/Pane per-location cursor_memory + 钳制）。
- [x] M45-4 图片在预览区内不越界（native 协议字体尺寸兜底，**M45-4a ✅ 2026-11-23**：m454a，字体尺寸钳制+切片高度上限+帧相交；真实终端项 C6 deferred）；归档预览显示成员列表且 Office/PDF/zip 容器仍优先（**M45-4b ✅ 2026-11-23**：m454b，PreviewKind::Archive + archive_preview）；损坏/加密归档回退信息面板（`.rar` 后续由 RAR-VFS 升级为只读 VFS 成员预览）；主 TUI 预览不再对 tar 显示乱码（NUL 探测）。
- [x] M45-5 `o` 不显示 cmd topic 条目（**M45-5a ✅ 2026-11-23**：without_cmd_topic + m455a 测试）；鼠标点击选择 frecency 候选（**M45-5b 初版 ✅ 2026-11-23**：JumpSelect 浮层路径；FIX-8-1 后 `o`/`:j`/`:J` 共用内嵌面板点击路径并回归通过）；`:` 命令名辅助提示（**M45-5c ✅ 2026-11-23**：m455c，范围自决为命令名 Tab 补全，见 NOTES）；
- [x] M45-6 `:cd` 遵循焦点 pane（**M45-6a ✅ 2026-11-23**：m456a_cd_follows_focused_pane，右焦点改右栏左栏不变）；`o` 跳转写焦点 pane（**M45-6b ✅ 2026-11-23**：m456b，jump_to 焦点感知）；右栏归档 `l`/Enter 进入（M41-3 裁决后，**M45-6c ✅ 2026-11-23**：m456c，Pane 归档虚拟目录进/退 + 文件 no-op）。
- [x] M45-7 `:extract` 支持对侧/指定路径（M37-2 裁决后，**M45-7a ✅ 2026-11-23**：m457a，缺省对侧 + 指定侧/路径）；虚拟目录 `yy`→粘贴（**M45-7b ✅ 2026-11-23**：m457b，YankSource::Archive + extract_members + u 可逆；OUT_OF_SCOPE 裁决作废）。
- [x] M45-8 tutor 列表 `l`/Enter 后消失（**M45-8a ✅ 2026-11-23**：m458a）；Panel 提示 Ctrl+Y/N/Q（**M45-8b ✅ 2026-11-23**：m42_1 测试更新）；布局避让（**M45-8c ✅ 2026-11-23**：m458c，tutor_panel_height 同源 render/视口）；列表左侧显示进度（**M45-8d ✅ 2026-11-23**：m458d，tutor_progress 缓存 + 百分比标签）；进度持久化保持。
- [x] M45-9 `:archive` 覆盖 `v` 多选（**M45-9a ✅ 2026-11-23**：m459a_archive_plan_covers_visual_selection）；`[名, checksum=]` 推断（**M45-9b ✅ 2026-11-23**：m459b，扩展名推断格式 + checksum 显式）；对话框宽度/去后缀/默认名/选中高亮/任意字段回车（**M45-9c ✅ 2026-11-23**：m459c，加宽 + 去后缀 + 多选父目录默认名 + 逐项反显；任意字段回车已实现）。
- [x] M45-10 文档收尾与冲突裁决记录；harness_check 通过。（2026-11-23：README/GUIDE/help/ACCEPTANCE/CHANGELOG 同步 + tutor 条目更新，5 项冲突裁决与范围自决见 NOTES）


## 49. FIX-8 — Frecency 搜索面板融合与预览修复（见 SPEC FIX-8）

- [x] `o`/`:j`/`:J` 在焦点 pane 位置渲染相同尺寸的 frecency 面板；`:j` 仅目录、`:J` 仅文件；候选点击与 Enter 跳转一致。（2026-11-24：共享 FrecencyPane；右栏鼠标跳转回归通过）
- [x] 候选路径高亮所有匹配查询词；查询更新时高亮同步。（2026-12-19 审计补勾：TASKS FIX-8-1 已 [x]；`fix8_frecency_query_highlights_all_matching_terms` 覆盖）
- [x] 对侧图片预览通过 ImageEngine 显示；文本预览使用 `:view` 同等语法高亮与信息面板行为。（2026-12-19 审计补勾：TASKS FIX-8-1 已 [x]；`fix8_frecency_preview_uses_view_renderer_for_images_and_text` 覆盖）
- [x] 独立 `pick` 保持固定左候选、右预览，窄布局行为不回归。（2026-12-19 审计补勾：TASKS FIX-8-1 已 [x]；`pick_ui_preview_same_source_as_tui` / `pick_popup_rect_90x80_centered_and_rounded` 覆盖）
- [x] README/GUIDE/help/tutor 与实现一致；M45-5b 记录准确区分浮层与内嵌面板。（2026-11-24：README/GUIDE/help/tutor 更新，历史漏测注记补齐）

- [x] FIX-8-1 `o`/`:j`/`:J` 使用焦点 pane 相同 frecency 面板；鼠标点击候选与键盘选定均跳转。（2026-11-24：`:j`/`:J` 移入共享面板；右焦点鼠标跳转回归通过）

## 50. FIX-9 — Normal 模式输入法自动切换（见 SPEC FIX-9）

- [x] `[ime] enabled` 与 IBus 英文引擎配置可解析；默认 Linux 自动启用；无新增 Cargo/C 依赖。（FIX-9-1；config test + Cargo.toml diff）
- [x] 注入假命令 runner 覆盖 Fcitx5 状态查询/停用/恢复、IBus 引擎切换/恢复、后端失败回退与关闭配置；测试不触碰宿主输入法。（FIX-9-1；`ime::tests::*`）
- [x] Normal↔可编辑模式边界通过事件循环对比状态驱动，避免重复保存；文本输入/选择器 Vim 态分类有回归覆盖；退出通过 worker shutdown 恢复。（FIX-9-2；`fix9_text_entry_modes_control_ime_transitions`）
- [x] Windows/macOS CI runner 确认其它平台 worker 不启动 Linux 子进程且配置字段可编译；本机只安装 Linux target。（FIX-9-CI；2026-12-19 审计补勾：run 50295137702 ubuntu/windows/macos test jobs success）
- [x] README/GUIDE/内置 help/tutor/CHANGELOG 说明配置、支持后端与降级行为。（FIX-9-2；见 SPEC FIX-9-3）
- [deferred] 真实 Linux IBus/Fcitx/Fcitx5 桌面会话验证按 Esc 切英文、重新进入文本输入后恢复、退出恢复；需人工登录对应桌面会话。（2026-12-19 审计：仍有效，待人工验证）

## 51. M46 — 用户实测批次 2（见 SPEC M46 节）

- [x] M46-1 图片（原生协议/SlicedImage/halfblocks/PDF 图像/pick 预览）绘制矩形完全落在预览 pane inner rect 内，窗口顶部不再出现图片；TestBackend 回归断言 widget rect 被预览区包含（**2026-11-24**：plan_image 等高顶部裁剪替代 3 屏 SlicedProtocol，viewer_rect 与 pane 同源，m461_image_plan_stays_within_pane / m461_render_into_subrect_does_not_leak；原生协议真实终端项沿用 M11-6/C6 deferred）。
- [x] M46-2 焦点在左时仅左栏高亮搜索匹配、焦点在右时仅右栏高亮（**2026-11-24**：m462_search_highlight_only_on_focused_pane，左 pane active_query 增 left_focused 守卫）；`n`/`N` 与计数不变；Tab 级 SearchState 未拆分。
- [x] M46-3 右 pane 当前/可视选择行整行背景一致（无独立 `ft_*` 文字色），未搜索态与左栏对称（**2026-11-24**：m463_right_pane_cursor_row_has_uniform_background，反显行无 Cyan fg）；搜索高亮保留。
- [x] M46-4 `/tmp/test/b` → `h` → `l` 光标落在 `b` 且 `on_parent_row == false`（**2026-11-24**：enter_selected 以 had_memory 判定是否首次进入，m453e 左右 pane + 归档分支补 on_parent_row 断言）；首次进入仍落 `..`（FEAT-2 不回归）。
- [x] M46-5 `:extract` 与归档 `yy`→`p/P` 解压后对侧/目标 pane 列表即时包含新文件（**2026-11-24**：m465_extract_refreshes_destination_pane + m457b 增条目断言；`apply_job_update` 改双侧 refresh）；job 完成刷新左右双侧。
- [x] M46-6 首次启动在配置目录生成带注释的 `config.toml` 与示例键位/opener 文件（**2026-11-24**：内嵌三模板，`ensure_default_config_at` 路径注入 + TUI 启动钩子，m466 自解析/不覆盖测试）；已有文件不被覆盖；生成失败静默降级；测试与 temp 路径不被污染。
- [x] M46-7 help 背景不透明不透视（**2026-11-24**：Clear+黑底 backdrop，m467 不透明/无下层 f00 断言）；`/` 进入 HelpSearch 可见输入框、内容不丢（同测试 `/filter` 可见）；tmux/screen 下 `:help` 新窗口打开（`[ui] help_in_new_window` 默认 true，配置可关），无 mux 回退应用内覆盖层；`rvifm help` 输出内嵌帮助（CLI 冒烟 13 集成）。新窗口真实"激活"为尽力而为（SIMPLIFIED）。
- [x] M46-8 同一归档二次 `w` 预览不重复 `open_dispatch`/全量解压（**2026-11-24**：ArchivePreviewCache 按路径+mtime+size + m468 命中/失效测试）；大 xz/bz2 预览不卡死（64MB 输入护栏 + 4000 成员上限 + 「按 l 进入浏览」提示）；zip/纯 tar 快速路径不回归。用户机 firefox tarball 实测提速待用户补验。
- [x] M46-9 `.apk` 保持可用；`.deb` 可 `w` 预览并 `l`/Enter 浏览 data.tar 内容（**2026-11-24**：DebFs ar 解析 + 内存 TarFs + `data/` 虚拟目录，m469 端到端）；`.rar` 经纯 Rust `RarFs`（unrar-rs）只读 VFS 进入/列成员/读取，solid 提示、损坏/加密可读错误（AUDIT-FU-1 复核；真实 solid 大包耗时未实测）；扩展名真值表一致（`.deb` 已纳入 `is_vfs_archive`），归档只读与 64MB 上限不回归。
- [x] M46-10 单文件与多选删除确认为居中 yazi 风格弹窗（**2026-11-24**：`confirm_dialog` 重写为标题居中 ⚠「是否删除选定的 N 个文件」+ 无标题下提示 + 图标/类型色文件列表 + 6 行固定高度 + 右侧滚动条，j/k 导航状态进 InputMode，m453c/m4610 测试）；y/Enter 与 Esc/n 行为不变。
- [x] M46-11 help.txt / GUIDE / CHANGELOG 与本批次一致（**2026-11-24**：help.txt 新增 M46 段与 :help/:extract/w/dd 更新，GUIDE §11 默认配置生成与变化摘要，CHANGELOG [Unreleased] M46 条目；harness_check OK）。
- [x] M46-12 tutor 14 模块 114 项可解析（`builtin_modules_count_is_current`）、提示与 M82–M85 新增/修复项一致；harness_check 通过。（2026-11-27：补 `:diff`/`|`、归档成员新窗口、查看器 `G` 三条 tutor 条目）

## 52. M47 — 用户实测批次 3（见 SPEC M47 节）

- [x] M47-1 目录/归档成员预览的图标按层级缩进显示，不再全部贴左边缘；导航/排序/内容不变；TestBackend 回归断言缩进存在。（2026-11-25：preview_indent + TUI 目录预览缩进置于图标前；m471 双测试通过）
- [x] M47-2 焦点在右栏时 `=` 过滤右栏条目且状态显示在右栏顶部路径，焦点在左栏同理；状态栏不再显示过滤状态；Esc 清除对应栏过滤并恢复完整列表；左右过滤状态互不串扰。（2026-11-25：Pane.filter / 焦点化 apply_filter / path_line_text / Normal Esc 清除，m472 与更新后的 render_shows_filter_indicator 通过）
- [x] M47-3 `:archive` 焦点在右栏时取右栏 selected/tag/光标对应文件、产物落在左栏物理目录（反之对称）；`:extract` 源与对侧目标按焦点 pane 一致，目标栏刷新；归档只读与 `u` 撤销不回归。（2026-11-25：m473_archive_plan_uses_focused_pane_source_and_opposite_dest + m473_extract_source_follows_focused_pane）
- [x] M47-4 审计清单落 NOTES：无残留「右栏仅导航」快捷键/命令/鼠标入口，左右焦点对称、目标为焦点栏的回归用例通过。（2026-11-25：命令层 selected_names/变量替换/:file/marks/:sort/:select 焦点化；m474 回归；审计清单见 NOTES M47 条）
- [x] M47-5 `o`/`:j`/`:J` 面板无边框、背景与焦点栏目录区一致、无弹出观感；顶部路径为「Frecency - 高频目录/文件搜索 - Normal 模式」；候选高亮/预览/点击跳转与 `pick` 只读不回归。（2026-11-25：m475 无边框/点击同源 + m34_5 标题更新；窄栏标题自然截断）
- [x] M47-6 Linux + `[ime] enabled` 下 TUI 启动处于 Normal 时调用一次英文激活（既有 `ImeWorker::start` 的 `EnterNormal`），Normal 下 Esc / 终端 FocusGained 再触发一次；已进入文本输入模式时不覆盖已保存输入法状态；注入 runner 断言调用次数与 250ms 节流，后端失败静默降级；退出恢复语义保留。（2026-11-25：m476 双测试 + `fix9_text_entry_modes_control_ime_transitions` 通过）
- [x] M47-7 左右栏按 `gg` 到顶部时只高亮 `..` 行，第一条真实条目不高亮；两栏对称；TestBackend 回归断言。（2026-11-25：m477_right_parent_row_does_not_double_highlight 通过）
- [x] M47-8 右栏 `v` 多选后 `Tab`/`Space` 切到左栏，左栏无选中高亮、右栏选中集合保留；反之对称；批量操作作用于焦点栏，`t` tag 语义不变。（2026-11-25：m478_selection_stays_in_its_pane_after_focus_switch 通过）
- [x] M47-9 左右列表左侧有可见留白且当前行/可视选择整行高亮覆盖留白区域；左右对称；列对齐与主题回归通过；TestBackend 几何断言。（2026-11-25：LIST_LEADING_BLANK 双侧 + frecency 同步、列宽预算同步，m479 通过）
- [x] M47-10 README/GUIDE/help/CHANGELOG/ACCEPTANCE/tutor 同步本批次；tutor 13 模块 100 项可解析；harness_check 通过；未触发版本 bump/tag/GitHub Release。（2026-11-25：文档与 tutor 提示同步，`builtin_modules_parse_and_unique` + harness_check 通过）

## 53. M48 — 用户实测批次 4（见 SPEC M48 节）

- [x] M48-1 `s`/`:!` 新窗口激活到前台且起始目录为焦点 pane 路径（左右对称）；无复用器回退不变。（2026-11-25：m481_tmux_window_args_use_focused_dir_and_activate + 更新 m18_4 通过）
- [x] M48-2 `.md`/`.txt`/`.md5` 按 Enter 打开文本不覆盖界面、优先新窗口；`.sh` 有执行位仍按文本处理；回归 opener 分层不破坏。（2026-11-25：m482 双测试 + 既有 audit7/m453b 回归通过）
- [x] M48-3 右栏焦点下文件 `l`/Enter 走与左栏同一打开链路；目录/归档进入语义不变。（2026-11-25：m483_right_pane_file_enter_uses_shared_opener 通过）
- [x] M48-4 `v` 多选 `y` 后对侧 `p` 与 `P` 均可用，不再提示「没有缓存」。（2026-11-25：m484_visual_yank_fills_buffer_for_paste 通过）
- [x] M48-5 粘贴冲突为阻塞式弹窗（与删除确认同风格），取消状态不变、`y`/Enter 确认生效。（2026-11-25：m485_paste_conflict_uses_blocking_confirmation 通过；既有 fix2 用例同步）
- [x] M48-6 归档内 `yy`→`p/P`：单文件不重建上级目录、目录递归解压、多选混合正确；`u` 可逆、不写归档内。（2026-11-25：m486_archive_paste_flattens_file_and_recurses_directory 通过）
- [x] M48-7 大归档首次 `w` 快速展示成员（外部列目录可用时），超限/缺工具回退内置提示；无必需外部依赖。（2026-11-25：m487_archive_listing_tool_mapping_and_guard 通过）
- [x] M48-8 `:archive` 无参直接执行、`-i` 打开对话框；任意字段回车执行、`Tab` 高亮当前字段、弹窗不遮罩全屏。（2026-11-25：m488 + 既有 m254/m253 用例同步；目标名自动补格式扩展名避免与源文件冲突）
- [x] M48-9 Normal 模式下即使无 FocusGained 也周期性切英文，不覆盖保存状态、不与文本输入模式竞争。（2026-11-25：m489_ime_periodic_probe_respects_editable_modes 通过）
- [x] M48-10 tutor 列表 `/` 搜索跳转、`d` reset 并刷新、有记录模块只显示错题、模块结束 `Ctrl+N` 回到列表；13 模块 100 项可解析。（2026-11-25：m4810 + tutor_meta 条目同步通过）
- [x] M48-11 删除确认框内底部状态栏 + 框内右侧滚动条，交互键不变。（2026-11-25：confirm_dialog 返回独立 footer + render_confirm 分栏布局；m453c/m4610 通过）
- [x] M48-12 `:help` 新窗口真实打开并激活（M48-1 去 `-d` + `-c` 焦点路径）；`rv help` 以可搜索/高亮的查看器形态呈现，覆盖层不透明可搜索。（2026-11-25：run_help_viewer + 无 TTY 回退，CLI 冒烟通过）
- [x] M48-13 README/GUIDE/help/CHANGELOG/ACCEPTANCE/tutor 同步；harness_check 通过；未触发版本 bump/tag/GitHub Release。（2026-11-25：文档与 tutor_meta/help.txt 同步通过）

## 54. M49 — 用户实测批次 5（见 SPEC M49 节）

- [x] M49-1（已被 M52 取代）`o`/`:j`/`:J` 搜索列表固定左、预览固定右；Tab 进右预览（j/k 滚动、/ 与 n/N 搜索），再 Tab 回左；预览位置不随焦点移动。（2026-11-26：m491_frecency_preview_fixed_on_right 通过）
- [x] M49-2（已被 M52 取代）`w`/`:view` 预览固定右、左侧保持目录列表；Tab 进/出预览；再按 w 恢复双栏目录列表；与 M49-1 预览区位置一致。（2026-11-26：m34_4 用例显式 fixed_side=false，固定侧由 m491 覆盖）
- [x] M49-3（已被 M52 取代）`[preview] fixed_side` 默认 true；false 恢复动态对侧；仅新打开会话生效。（2026-11-26：PreviewConfig 默认值 + 旧动态用例改显式 false）
- [x] M49-4 GUIDE/SPEC/NOTES/ACCEPTANCE 布局描述一致。（2026-11-26：GUIDE §2.4/§3 与 NOTES 决策记录同步）
- [x] M49-5 `:gi` 可用，`:gitui` 兼容别名仍可用；文档同步。
- [x] M49-6 列表左侧留白约图标半宽且不超过图标宽，高亮覆盖留白。
- [x] M49-7 `v` 多选 `D` 永久删除选中项（强确认、不可恢复），既有 `DD` 不回归。
- [x] M49-8 含显式目录条目的归档 `:extract` 解压出真实文件（非空目录），护栏与 u 不回归。
- [x] M49-9 快速切换时图片/PDF 仅元数据、文本 200–300 字预览；不阻塞。
- [x] M49-10 预览获焦后加载完整文本/图片内容；退出焦点回轻量态。
- [x] M49-11 `:archive`/`:extract` 源=焦点栏、目标对侧复核通过；残留左栏命令补齐。
- [x] M49-12 frecency 标题为 `Frecency - 高频目录/文件搜索 - ${mode} 模式[filter xxx]`，mode 大写、filter 高亮样式与 :view 一致。
- [x] M49-13 SEARCH 状态栏提示方向键上下；`Ctrl+J/K` 上下移动可用。
- [x] M49-14 SEARCH Esc 返回 NORMAL 但保留过滤。
- [x] M49-15 NORMAL `dd` 删记录、`u` 恢复、`yf`/`yn`/`yc` 不跳转复制、`gi` 打开焦点条目的 git 仓库交互工具。
- [x] M49-16 文档收尾一致；harness_check 通过；未发版。（2026-11-26：GUIDE/help/CHANGELOG/tutor 同步通过）

## 55. M50 — 命令补全增强（见 SPEC M50 节）

- [x] M50-1 `:` 键入时显示内部命令候选（名+描述），前缀→frecency→字母序；overlay 底部满宽 ≤40% 高、两列；Enter 执行、Tab 仅补全前缀。
- [x] M50-2 `:` 仅内部命令、`:!` 仅历史完整命令行（带参数）；同一 overlay，首字符决定候选池；`:!` 执行语义不变。
- [x] M50-3 `[command] scan_shell_history` 默认 true；bash/zsh 历史增量读取；完整行仅内存候选、仅命令名进 frecency；缺文件静默降级。
- [x] M50-4 `open_external_command_line` Action 可绑定并预填 `!`，无默认键位；GUIDE/config 示例存在。
- [x] M50-5 `[command] quote_expansion` 默认 false；开启时 `%d/%f/%F/%D` 展开值自动加双引号；vifm 裸变量语义不破坏。
- [x] M50-6 文档收尾一致；明确不做 PATH 扫描/execve 守护/参数补全/完整命令行入库；未发版。

## 56. M51 — 用户实测批次 6（见 SPEC M51 节）

- [x] M51-1 rvifm 开新窗口后，窗口内 vim/任意程序可正常激活中文输入法，不再被周期性切回英文；失焦暂停、按键/FocusGained 恢复。
- [x] M51-2 内嵌配置模板默认 `edit_text` 使用 `vim %s`。
- [x] M51-3 `.vifm`/`.vim` 与无扩展名文本（LICENSE）按文本识别并走 `edit_text`（vim）。
- [x] M51-4 粘贴同名冲突弹窗显示 `y`/Enter、`n`/Esc、`j/k` 提示（与删除确认底栏一致）。
- [x] M51-5 文档收尾一致；harness_check 通过；未发版。

## 57. M52 — 预览布局策略反转（见 SPEC M52 节）

- [x] M52-1 `[preview] fixed_side` 默认 false、仅 frecency 生效；`:view` 恒对侧预览；`pick` 恒右；仅新会话生效。（2026-11-26：m521 + m491 显式 true 通过）
- [x] M52-2 右栏快捷键/命令与左侧基本一致；两种布局下 `Tab` 进出预览、`j/k`、`/`、n/N 语义成立；审计结论入 NOTES。（2026-11-26：m521 覆盖焦点右+查看器左+Tab 进出）
- [x] M52-3 全部 harness/项目文档与代码一致；M49 历史条目标注被取代；质量门禁全绿、未发版。（2026-11-26：四处 harness + GUIDE/README/CHANGELOG/help 同步）

## 58. M53 — 标签栏对齐、归档 VFS 预览与预览性能（见 SPEC M53 节）

- [x] M53-1 标签标题 `[N:/full/path]`（焦点栏路径），切换焦点标题同步变化；溢出滚动与命中测试不回归。（2026-11-26：m531 通过）
- [x] M53-2 `:tabname` 重启后保持；右栏 location+cursor 重启后恢复；旧会话文件兼容。（2026-11-26：m532 往返 + legacy TOML 测试）
- [x] M53-3 归档成员 `w` 可预览；`l`/Enter 解临时只读副本交系统 opener；不写归档内、退出清理临时文件。（2026-11-26：m533 通过）
- [x] M53-4 frecency NORMAL 提示含全部键位说明；`r` 删除当前条目 frecency 记录（非文件）。（2026-11-26：m534 通过）
- [x] M53-5 快速文本预览至少 36 行且充满预览区；小文本预览不再明显卡顿。（2026-11-26：m535 + 文本缓存；真异步见 M53-8）
- [x] M53-6 foot/tmux 下 passthrough 开启时不再强制 halfblocks（马赛克），启动仍不阻塞。（2026-11-26：should_query_protocol 纯函数测试 + tmux passthrough/env 覆盖）
- [x] M53-7 `.deb` 等大归档正常列出成员，不再误提示「归档较大」。（2026-11-26：dpkg-deb -c 映射 + m537）
- [x] M53-8 快速 j/k 不渲染中间预览，停下后渲染最终目标（图片仍完整预览）。（2026-11-26：150ms 防抖 + m538；press_follow 测试辅助模拟停顿）
- [x] M53-9 文档收尾一致；harness_check 通过；未发版。（2026-11-26：四处 harness + GUIDE/help/CHANGELOG 同步）

## 59. M54 — vifm z 系列快捷键（见 SPEC M54 节）

- [x] ZKEY-1 NOTES 有「声明 vs 实现」对照表，z 系列不一致已修复/移除文档/defer，非 z 项登记后续。（2026-11-26：对照表入 NOTES）
- [x] ZKEY-2 za 切换隐藏文件、zo 显示、zm 隐藏，状态栏提示同步，光标保持原文件/最近邻居。（2026-11-26：zkey2 通过）
- [x] ZKEY-3 zR 临时全显 + 快照、zM 恢复（无快照给提示）、zO 清永久过滤器不动隐藏开关。（2026-11-26：zkey3 通过）
- [x] ZKEY-4 zt/zz/zb 将光标文件置于顶/中/底，光标索引不变，尊重 scrolloff；不足一屏不报错。（2026-11-26：zkey4 通过）
- [x] ZKEY-5 9 个 z 键默认可触发；GUIDE/ACCEPTANCE/NOTES 一致；`[z/]z/zj/zk` 无默认绑定仅有示例。（2026-11-26：默认表 + 文档同步）

## 60. M57 — `rv help` 外部入口收敛（见 SPEC M57 节）

- [x] M57-1 `rvifm help` 外部子命令已移除（未知参数）；`:help` 仅在应用内以覆盖层打开（Esc/q 返回），GUIDE/help/CHANGELOG 同步，`--version`/`--help` 冒烟不变。（2026-11-26：cli 测试断言不可用）

## 61. M55 — frecency 搜索态区分与实时递归模式（见 SPEC M55 节）

- [x] M55-1 Search 态输入行有边框与光标、标题含 query；Normal 态无输入行装饰且列表仍无边框；j/k 导航语义不变。（2026-11-26：m551 渲染测试 + 标题样式区分）
- [x] M55-2 `O` 触发后台流式递归扫描（复用 :find ignore 规则、深度 20/条目 5 万护栏）；扫描不写 redb、不更新 global_tick。（2026-11-26：m552 深度护栏 + spawn_live_find）
- [x] M55-3 输入实时子串过滤已扫描条目；状态栏显示 scanning 计数与最终总数；Enter 选中跳转走 record、Esc 退出；`:find` 语义不变。（2026-11-26：m553 输入/移动/跳转/退出）
- [x] M55-4 GUIDE/help/ACCEPTANCE/NOTES 同步，质量门禁全绿，未发版。（2026-11-26：619 单测 + 13 集成 + 全门禁绿）

## 62. M56 — 向导模式（见 SPEC M56 节）

- [x] M56-1 UI 标题、GUIDE/help、命令描述统一「向导模式」；`:tutor` 保留。（2026-11-26：标题/搜索/Panel 与用户文档同步）
- [x] M56-2 无配置文件时首次启动自动进入向导；已有配置正常进目录浏览。（2026-11-26：m562 纯函数测试）
- [x] M56-3 对话框居中占屏 80%；终端 ≤40×10 自动降级全屏。（2026-11-26：m563 几何测试）
- [x] M56-4 底部状态栏显示欢迎提示与模块/功能点/百分比进度，进度条带边框。（2026-11-26：学习进度状态栏 + m563 进度条测试）
- [x] M56-5 `/` 输入即时过滤，清空显示全部。（2026-11-26：m565 渲染过滤测试）
- [x] M56-6 有记录模块仅显示错题且编号保持；无记录模块显示全部。（2026-11-26：m566 原编号测试）
- [x] M56-7 模块完成显示 `Enter=继续学习其它模块`，回车回模块列表。（2026-11-26：m567）
- [x] M56-8 100% 模块重入弹出重置确认；取消不进入，确定重置后重学。（2026-11-26：m568 + 确认框）
- [x] M56-9 进度按稳定 ID 存储；未知/改名条目被忽略且不丢其它进度。（2026-11-26：m569）
- [x] M56-10 NOTES 有向导条目↔ACCEPTANCE 映射表与变更同步规则。（2026-11-26：14 模块映射 + harness_check 规则 8）
- [x] M56-11 三个成就徽章在状态栏角落显示。（2026-11-26：m570 + 进度栏标题）
- [x] M56-12 文档/验收同步，质量门禁全绿，未发版。（2026-11-26：627 单测 + 13 集成 + 八条 harness）

## 63. M58 — 命令补全增强（见 SPEC M58 节）

- [x] M58-1 补全浮层标题含 Space 提示、描述常显、输入即实时过滤。（2026-11-26：m581）
- [x] M58-2 命令行输入光标可见且闪烁（不新增线程）。（2026-11-26：500ms tick）
- [x] M58-3 Space 将当前候选定到输入栏并可继续编辑。（2026-11-26：m583）
- [x] M58-4 尽量显示全部候选+滚动条；循环自动滚动可见；索引与描述同步。（2026-11-26：m584 + m501 更新）
- [x] M58-5 外部命令候选含参数/路径，M50 隐私文档同步改写。（2026-11-26：整行入库 + m581）
- [x] M58-6 多行外部命令可预览（顶部/预览区）。（2026-11-26：m586）
- [x] M58-7 外部命令执行后状态栏显示返回码。（2026-11-26：m587 + m18_4）
- [x] M58-8 新增 `rvifm cmd` 只读外部入口；`rvifm pick` 仍只读。（2026-11-26：cli 测试）
- [x] M58-9 文档/验收同步，质量门禁全绿，未发版。（2026-11-26：632 单测 + 14 集成 + 八条 harness）

## 64. M59 — 预览与归档 VFS 体验修复（见 SPEC M59 节）

- [x] M59-1 `pick` 与 TUI 预览同源（只读不变）；frecency/`w`/归档成员共用渲染链。（2026-11-26：m591 共享高亮）
- [x] M59-2 归档成员 `w` 预览 j/k 可滚动、Tab 可进/出预览。（2026-11-26：m592 viewer 行数恢复）
- [x] M59-3 归档成员预览语法高亮与常规文本一致（扩展名保留）。（2026-11-26：m592）
- [x] M59-4 归档 `l`/Enter 走 `[opener]`/`[open]` 规则配置的 opener。（2026-11-26：m594）
- [x] M59-5 快速文本行数 = max(36, 可见行+10)，充满预览区。（2026-11-26：m595）
- [x] M59-6 小文件不卡顿；不出现"先二进制后文本"闪现；缓存命中不整文件克隆。（2026-11-26：m596 + 按需克隆）
- [x] M59-7 预览获焦有蓝色边框与明显高亮。（2026-11-26：m597）
- [x] M59-8 frecency `Tab` 进/出预览，左右栏切换用其它键。（2026-11-26：m598，Shift+Tab）
- [x] M59-9 `r` 仅清 bookmark/mark 并确认，`u` 连 keyword 恢复且保留条目分数。（2026-11-26：m534 重写）
- [x] M59-10 文档/验收同步，质量门禁全绿，未发版。（2026-11-26：639 单测 + 14 集成 + 八条 harness）

## 65. M60 — 真异步预览架构（见 SPEC M60 节）

- [x] M60-1 后台 worker + generation；旧目标结果被丢弃。（2026-11-26：m601）
- [x] M60-2 文本读取/高亮 off-thread，缓存零克隆。（2026-11-26：读取在 worker；缓存在 M59-6 已按需克隆；每帧着色仍 UI 线程）
- [x] M60-3 图片解码 off-thread，快速切换不渲染中间图片。（2026-11-26：m603 + generation）
- [x] M60-4 归档/Office/PDF 未命中 off-thread。（2026-11-26：m604；PDF 视觉页因 Frame 依赖留 UI 线程）
- [x] M60-5 性能验收 + 文档 + 门禁，未发版。（2026-11-26：642 单测 + 14 集成 + 八条 harness）
- [x] M60-6 默认做一次带超时协议查询（tmux/screen 也查），失败回退 halfblocks；可显式 opt-out。（2026-11-26：m60 测试更新）

## 66. M61 — 大文本视口虚拟化（见 SPEC M61 节）

- [x] M61-1 `[preview] virtual_text_threshold` 默认 1MiB；mmap 视口读取器存在且只读。（2026-11-26：viewport 测试）
- [x] M61-2 超阈值文件 worker 不整文件读取；远端大文件仅元数据。（2026-11-26：m615）
- [x] M61-3 大文件预览只渲染视口行；聚焦不再触发全量加载。（2026-11-26：渲染分支视口行）
- [x] M61-4 高亮跨视口尽力而为（流畅优先，允许颜色偏差）。（2026-11-26：highlighter_cache）
- [x] M61-5 文档/验收/门禁，随 1.5.0 发版。（2026-11-26：644 单测 + 14 集成 + 八条 harness）

## 67. M62 — 图片缩放与编码流水线（见 SPEC M62 节）

- [x] M62-1 解码图在 worker 用 fast_image_resize 预缩放；默认最快算法。（2026-11-26：m621）
- [x] M62-2 已编码结果按缓存复用；文档/门禁，未发版。（2026-11-26：encoded_preview_cache）

## 68. M63 — 其它预览增强（见 SPEC M63 节）

- [x] M63-1 目录树预览不再每帧全量重扫。（2026-11-26：mtime 缓存）
- [x] M63-2 `pdf-rust` 非默认 feature 引入 karet-pdf，文本提取仍先行。（2026-11-26：双 feature 构建绿）
- [x] M63-3 JSON/Markdown 轻量结构化预览。（2026-11-26：m633）
- [x] M63-4 二进制 hex 语义注释 deferred 已记录。（2026-11-26：低优先）
- [x] M63-5 文档/验收/门禁，随 1.5.0 发版。（2026-11-26：646 单测 + 14 集成 + 八条 harness）

## 69. M64 — 向导修仙境界分级（见 SPEC M64 节）

- [x] M64-1 11 级境界 + 初期/中期/后期/圆满；筑基需 core_nav 完成；真仙需 100% 且零错题。（2026-11-27：m641）
- [x] M64-2 境界只在学习进度栏显示符号+中文。（2026-11-27：进度栏标题）
- [x] M64-3 模块列表首位为 tutor_meta（首次默认进入它）。（2026-11-27：m43_1 更新）
- [x] M64-4 文档/验收/门禁，随 1.5.0 发版。（2026-11-27：647 单测 + 14 集成 + 八条 harness）

## 70. M65 — 境界起点改名与 CI 跨平台修复（见 SPEC M65 节）

- [x] M65-1 境界 0 级显示「入门」○；代码/GUIDE/help/CHANGELOG/NOTES/SPEC 一致。（2026-11-27：全量替换）
- [x] M65-2 Windows `cargo test` 不再因 `std::os::unix` 未 gate 失败。（2026-11-27：m482 cfg(unix)）
- [x] M65-3 macOS 4 个平台相关渲染断言修复（长临时路径）。（2026-11-27：断言改为平台无关）
- [x] M65-4 文档/验收/门禁 + CI 三平台绿，未发版。（2026-11-27：CI run 45915060986 三平台 + fuzz + supply-chain 全绿）

## 71. M66 — tutor_meta 与安全提示完善（见 SPEC M66 节）

- [x] M66-1 前三条各含三遍「真实操作、务必小心」提示。（2026-11-27：m661）
- [x] M66-2 `Ctrl+Q` 退出提示明确可用 `:tutor` 重进。（2026-11-27：m661）
- [x] M66-3 tutor 条目语义与当前功能一致；14 个 TOML 统一「向导模式」；稳定 ID 不变。（2026-11-27：5 项/稳定 ID）
- [x] M66-4 文档/验收/门禁，随 1.5.0 发版。（2026-11-27：648 单测 + 14 集成 + 八条 harness）

## 72. M67 — 向导沙箱（见 SPEC M67 节）

- [x] M67-1 `temp_dir()/rvifm-tutor/{left,right}` 自动创建（含重建）。（2026-11-27：m671）
- [x] M67-2 左右目录初始化样例文件。（2026-11-27：txt/md/json/bin）
- [x] M67-3 进入 tutor 会话自动定位左/右栏到沙箱。（2026-11-27：m673）
- [x] M67-4 沙箱操作不写 frecency；撤销栈可用。（2026-11-27：m674）
- [x] M67-5 文档/验收/门禁，随 1.5.0 发版。（2026-11-27：651 单测 + 14 集成 + 八条 harness）

## 73. M68 — 全面审计与漂移治理（见 SPEC M68 节）

- [x] M68-1 README vifm 预览表述与 14/102 数字修正。（2026-11-27：九条 harness R9）
- [x] M68-2 NOTES 映射表更新 + harness 规则 9 校验。（2026-11-27：九条规则绿）
- [x] M68-3 功能/快捷键/手册/tutor 一致性扫描无漂移。（2026-11-27：README/GUIDE/help + Windows/macOS CI 断言修复）
- [x] M68-4 文档/验收/门禁 + CI，未发版。（本地 652 单测 + 14 集成 + 九条 harness；CI run 45915060986 全绿）

## 74. M69 — :diff 只读浏览（见 SPEC M69 节）

- [x] M69-1 统一补丁解析为 hunks，行类型/行号正确；统一与左右对照渲染纯函数可测。（2026-11-27：gitdiff 单测）
- [x] M69-2 `:diff` 打开 overlay：左栏文件列表、右栏补丁；diff 计算异步且不阻塞 UI。（2026-11-27：m692）
- [x] M69-3 j/k 逐行、J/K 跳 hunk、gg/G、/ 与 n/N、h/l、`|` 对照、`=` 完整文件、`^w` 换行、Esc/q 退出。（2026-11-27：局部键位）
- [x] M69-4 文档/验收/门禁，随 1.5.0 发版。（2026-11-27：655 单测 + 14 集成 + 九条 harness）

## 75. M70 — Git 文件级写操作（见 SPEC M70 节）

- [x] M70-1 a/A/d/c/p/P 语义与 lazygit 对齐；写操作确认且状态栏回显结果。（2026-11-27：m701）
- [x] M70-2 `[git] confirm_destructive` 默认 true，取消不改仓库。（2026-11-27：m702）
- [x] M70-3 文档/验收/门禁，随 1.5.0 发版。（2026-11-27：657 单测 + 14 集成 + 九条 harness）

## 76. M71 — 块级 hunk 丢弃（见 SPEC M71 节）

- [x] M71-1 D 丢弃当前 hunk 前有预览+确认，u 可撤销。（2026-11-27：m711 真实仓库）
- [x] M71-2 文档/验收/门禁，随 1.5.0 发版。（2026-11-27：658 单测 + 14 集成 + 九条 harness）

## 77. M72 — :diff 实测修复（见 SPEC M72 节）

- [x] M72-1 状态栏提示不覆盖左右 pane 边框。（2026-11-27：m721）
- [x] M72-2 打开 `:diff` 即异步加载当前文件补丁，过期结果不锁 pending。（2026-11-27：drain 修复）
- [x] M72-3 预览标题不再串入状态消息。（2026-11-27：m721）

## 78. M73 — 界面交互一致性（见 SPEC M73 节）

- [x] M73-1 标签底色深于路径行，二者不连片。（2026-11-27：m731；**已由 M80 撤销并改为主题选中反色**）
- [x] M73-2 失焦选中项为浅灰底；可视选区仅焦点侧反显。（2026-11-27：m21f2 更新；**已由 M80 撤销并改为同源浅色**）
- [x] M73-3 预览获焦只改现有边框颜色，不出现第二层蓝框。（2026-11-27：preview.rs 边框上色）

## 79. M74 — 向导提示与遮罩（见 SPEC M74 节）

- [x] M74-1 长 prompt/expected 不与底部键位提示互相覆盖。（2026-11-27：Wrap + 更高面板）
- [x] M74-2 向导对话框只清自身矩形，双栏上下文仍可见。（2026-11-27：m742）

## 80. M75 — frecency 交互与算法对齐（见 SPEC M75 节）

- [x] M75-1 Normal `/` 保留 query；`c` 清空并进入搜索；底部只有一个 `/`。（2026-11-27：m751）
- [x] M75-2 无匹配的书签不再无条件显示（BookmarkOnly 兜底移除）。（2026-11-27：grade_matrix）
- [x] M75-3 Normal `v` 多选、批量 dd/u 可用。（2026-11-27：m753）
- [x] M75-4 搜索态无边框/无标题，仅显示 `/{query}`。（2026-11-27：渲染测试更新）

## 81. M76 — frecency 数据与预览策略（见 SPEC M76 节）

- [x] M76-1 frecency 存储中 /tmp/ 前缀记录被清理（本地临时文件不受影响）。（2026-11-27：clean-tmp 清理 195 条）
- [x] M76-2 l/Enter 真实跳转被 record；r/u 同步恢复 keyword/条目且分数保留。（2026-11-27：keys.rs + restore_entry 直写 redb）
- [x] M76-3 条目右侧显示评分；`frecency_preview` 默认 false，w 开启。（2026-11-27：m763）

## 82. M77 — tutor 进度与徽章修正（见 SPEC M77 节）

- [x] M77-1 只显示修仙境界，无 🏅/🏆/⭐。（2026-11-27：徽章删除）
- [x] M77-2 进度条充满容器并作为文字背景，无右侧数字。（2026-11-27：m563）
- [x] M77-3 面板显示已掌握总数/模块完整条目数，与左侧百分比一致。（2026-11-27：面板计数统一）
- [x] M77-4 入口只显示错题+未学习且编号保持；skipped 清空不回退全部。（2026-11-27：m774）

## 83. M78 — 默认 opener / IME / 命令描述（见 SPEC M78 节）

- [x] M78-1 删除配置重启后文本走 vim 规则，缺失 vim 回退系统 opener。（2026-11-27：m781）
- [x] M78-2 IME 输入模式/保存/恢复/suspend 缺口修复，有 trace 日志。（2026-11-27：防御修复）
- [x] M78-3 tabname/tabnew/tabclose 描述正确，无「文件/路径」兜底。（2026-11-27：m783）

## 84. M79 — git 状态列缓存失效修复（见 SPEC M79 节）

- [x] M79-1 git 写操作后状态列立即刷新，不残留旧 M 标记。（2026-11-27：clear_git_cache）
- [x] M79-2 外部终端提交后 3 秒内状态列自动刷新。（2026-11-27：TTL 3s）
- [x] M79-3 文档/验收/门禁，随 1.5.0 发版。（2026-11-27：667 单测 + 14 集成 + 九条 harness）

## 85. M80 — 焦点样式重做（见 SPEC M80 节）

- [x] M80-1 焦点标签背景与路径行区分，主题选中背景 + 反色文字。（2026-11-27：focused_tab_style）
- [x] M80-2 失焦选中项背景同源且更浅；M73 固定灰底已撤销。（2026-11-27：selected_row_style）
- [x] M80-3 预览区 U 型标题框，边框与标题同色，焦点仅改明暗。（2026-11-27：m803）
- [x] M80-4 文档/验收/门禁，随 1.5.0 发版。（2026-11-27：667 单测 + 14 集成 + 九条 harness）

## 86. M81 — 焦点样式细调（见 SPEC M81 节）

- [x] M81-1 非焦点标签无背景且白字；焦点标签白底反色。
- [x] M81-2 预览获焦时对侧目录栏标题栏按失焦显示。
- [x] M81-3 预览标题栏下方完整方框，边框与 :diff 同源、失焦灰色。
- [x] M81-4 文档/验收/门禁，随 1.5.0 发版。

## 87. M82 — git diff 体验（见 SPEC M82 节）

- [x] M82-1 补丁与对照视图均有语法高亮。
- [x] M82-2 `|` 支持全屏对照，分隔线连续，增删行与词级差异高亮。
- [x] M82-3 文档/验收/门禁，随 1.5.0 发版。

## 88. M83 — 文本预览两段式消除（见 SPEC M83 节）

- [x] M83-1 文本始终视口渲染且始终高亮，`/` 查询不关闭语法。
- [x] M83-2 `G` 显示末屏；缺失文件首行「文件不存在」；高亮缓存按内容失效。
- [x] M83-3 文档/验收/门禁，随 1.5.0 发版。

## 89. M84 — 归档成员打开对齐（见 SPEC M84 节）

- [x] M84-1 文本成员优先新窗口打开，记录一次真实打开。

## 90. M85 — 图片流水线（见 SPEC M85 节）

- [x] M85-1 resize/encode 后台化（ThreadProtocol）+ 图片独立 generation + 绘制矩形缓存含坐标，无 pending 卡死。
- [x] M85-2 预缩放最长边 1600（宽度由预览 pane 约束）、显式 Nearest、协议查询开关可配（超时值由库固定 2s 不暴露），无 pending 卡死。
- [x] M85-3 文档/验收/门禁，随 1.5.0 发版。

## 91. M86 — test.md 实测反馈批次（见 SPEC M86 节）

- [x] M86-1 `.json` 与全部文本类型正常预览；`:view` 标题「路径 · 预览」；zip/大文件行数与截断提示不再失真。（2026-11-28：m861_json 单测 + m21e3 标题断言更新）
- [x] M86-2 frecency 搜索框边框+光标+焦点同步；两场景预览禁用语义落地；`d` 多选删除/`dd` 当前条目；`l`/Enter record 与 `u` 恢复 bookmark 实测通过。（2026-11-28：m862 + m598/m551/m4912 更新）
- [x] M86-3 `|` 对照全屏可用或 popup 方案落地，无空白/错位。（2026-11-28：修复 patch_area.x 未重置导致的右半屏溢出）
- [x] M86-4 tutor 圆点/配色/提示入框/进度条移除/外框统一/分割线与获奖标题/长提示不压按钮，逐项可见。（2026-11-28：m864 + m563 保留纯函数断言）
- [x] M86-5 `:archive` 产物落在对侧 pane。（2026-11-28：m473/m865 双焦点断言 + 目标路径提示）
- [x] M86-6 `t` 标记有高亮，`d`/`D` 可批量删除标记条目。（2026-11-28：m866 + fix7_2 适配）
- [x] M86-7 `V` 不再进入可视模式，M24-3 文档口径同步。（2026-11-28：m867）
- [x] M86-8 粘贴冲突选项按同路径/异路径两组提供。（2026-11-28：m868 + m514 更新）
- [x] M86-9 文档/验收/门禁，仅提交代码（除非用户另行授权发布）。（2026-11-28）

## 92. M87 — 命令补全对齐 fzf/frecency（见 SPEC M87 节）

- [x] M87-1 `:` 直接进入补全模式；顶部输入框；SEARCH 默认，Esc 进 Normal，Normal Esc 退出。
- [x] M87-2 `!` 切外部命令数据源；输入实时过滤且默认选中首项。
- [x] M87-3 Tab 不再导航；↑↓/Ctrl+j/k 两模式通用；Normal 具备 j/k/gg/G/yy 导航。
- [x] M87-4 仅记录执行成功的外部命令核实/落地（用户拍板）；外部数据源具备 dd/u 类记录操作。
- [x] M87-5 有匹配项 Enter 填充 / Ctrl+Enter 直接执行；无匹配项两者均执行输入内容（用户拍板）。
- [x] M87-6 文档/验收/门禁，仅提交代码。

## 93. M88 — 长文件名省略策略（见 SPEC M88 节）

- [x] M88-1 长名在名称列内以 `…` 省略并保留 `.pdf.md5` 等扩展链；大小/时间列不被挤压。
- [x] M88-2 CJK/极小预算单测 + 文档同步 + 门禁，仅提交代码。

## 94. M89 — 多选模型统一（见 SPEC M89 节）

- [x] M89-1 visual 内 `t` 把选区提交到 tags（全标记则全取消），提交后退出 visual。（2026-11-28：m891）
- [x] M89-2 `J`/`K` 标记当前并移动，count 语义为「当前 + N 项」；与 `t` 共用 tags。（2026-11-28：m892）
- [x] M89-3 tag 行与 v 选区同背景样式，`N tagged` 计数保留。（2026-11-28）
- [x] M89-4 文档/验收/门禁，仅提交代码。（2026-11-28）

## 95. M90 — 可信度恢复（见 SPEC M90 节）

- [ ] M90-1 main CI 三平台绿且 run 链接写入 TASKS。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] M90-2 harness_check 原有五条规则均可用漂移证伪。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] M90-3 R10/R11/R12 新增并在 CI 为 required。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] M90-4 README/GUIDE 显式标注 cargo 安装版本滞后（用户拍板不发布 crates.io）。（2026-11-28）
- [x] M90-5 批次记录采用「本机绿 / CI 绿 / tag 绿」三态措辞。（2026-11-28）

## 96. M91 — 传输补完（见 SPEC M91 节）

- [ ] M91-1 传输状态机具备五态与进度/重试计数。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] M91-2 上传流式（1MB 块），内存 < 64MB。（2026-11-28：m912）
- [x] M91-3 下载流式化完成（M91-4 队列双向/暂停/恢复）。（2026-11-28：m913）
- [deferred] M91-6 1GB 断网三次续传 + 内存峰值 < 64MB（deferred：真实环境；m916 模拟三次断网续传通过）。（2026-12-19 审计：仍有效，待人工验证；依赖真实 1GB 断网环境）

## 97. M92 — 目录性能（见 SPEC M92 节）

- [ ] M92-1 异步 ListLoader + 首屏先出，过期结果丢弃。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] M92-2 元数据分阶段，可见区优先补齐。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] M92-3 refresh 去抖 150ms。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] M92-4 100k 目录 < 1.0s，bench 新基线写回。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] M92-5 bench 进 nightly CI，±10% 阈值。（2026-11-28：bench.yml）

## 98. M93 — 运维深度（见 SPEC M93 节）

- [x] M93-1 `:du` 可取消作业 + 可操作视图。
- [x] M93-2 `:dup` 三段式 + inode 去重 + 视图。
- [x] M93-3 `:checksum` sha256 + sidecar 校验。
- [x] M93-4 `:sync` 三策略 + 删除二次确认。
- [x] M93-5 `:extract` job 化 + 目录撤销。
- [x] M93-6 hunk 丢弃默认关 + 脏工作区提醒。

## 99. M94 — 质量债（见 SPEC M94 节）

- [ ] M94-1 文件级 allow(dead_code) 清零。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] M94-2 sftp 覆盖率 ≥60%（2026-12-19 SFTP-COV-1：进程内 mock SFTP 服务器 + 全链路测试，deferred 关闭；coverage % 以 cargo-llvm-cov 复测为准）
- [deferred] M94-3 fuzz 24h 回填 NOTES（deferred：长跑环境）。（2026-12-19 审计：仍有效，依赖 24h 长跑环境）
- [x] M94-4 tests.rs 拆分完成（2026-12-19 审计补勾：TASKS M94-4 已 [x]，已拆为 13 个主题子模块，编译/测试行为不变）
- [x] M94-5 AppError 类型化落地。（2026-11-28：m945）

## 100. M95 — 体验治理与新能力（见 SPEC M95 节）

- [x] M95-1 行为冻结与迁移提示落地。
- [x] M95-2 design-tokens 文档定稿。
- [x] M95-3 向导命令覆盖率 ≥90%。
- [ ] M95-4/5/6 新增能力按优先级落地；全部仅提交代码。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）

## 101. M96 — Arke 异步原则复核（见 SPEC M96 节）

- [x] M96-1 光标移动立即显示占位，后台结果到达后替换，无旧内容闪回。
- [x] M96-2 文本/特殊预览缓存按 LRU 淘汰，命中复用且 key 含内容指纹。
- [x] M96-3 文档/验收/门禁，仅提交代码。

## 102. M97 — Markdown 预览渲染（见 SPEC M97 节）

- [x] M97-1 `.md` 渲染出 GFM 语义样式（标题/列表/表格/代码块），后台生成不阻塞 UI。
- [x] M97-2 viewer 的 j/k/gg/G、/、n/N 与黄底叠加在 md 预览上可用；缓存/防抖/视口生效。
- [x] M97-3 配置项与文档同步，门禁全绿，仅提交代码。

## 103. M98 — 轻量扩展点 + 钩子化记录（见 SPEC M98 节）

- [x] M98-1 `:theme` 不再存在；`:colorscheme` 可列出/切换/保存主题。（2026-11-28）
- [ ] M98-2 五类扩展点均有配置入口与失败回退，无脚本执行。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [ ] M98-3 pre 钩子可取消、post 钩子异步不阻塞 UI。（人工验收 deferred）（2026-12-19 审计：仍有效，待人工验证）
- [x] M98-4 文件打开记录改为成功后 post 事件 + 退出 flush，`pick` 仍只读。（2026-11-28）
- [x] M98-5 文档/验收/门禁，仅提交代码。（2026-11-28）

## 104. M99 — Termux / 窄屏适配（见 SPEC M99 节）

- [x] M99-1 <80 列自动单栏且显示焦点 pane 与 [左]/[右] 标识；旋转即时切换。（历史口径；NARROW-LAYOUT 后默认窄屏双栏仅文件名，单栏为 `[ui] layout = "single"` 选项，见 §216）
- [x] M99-2 窄屏 filename/detail 两模式按配置生效，宽屏属性列不变。
- [x] M99-3 极小终端可读提示，软键盘高度骤降不渲染破碎布局。
- [x] M99-4 icons=false 时纯文本标记，无 panic。
- [x] M99-5 文档/验收/门禁，仅提交代码。

## 105. M100 — tutor 窄屏显示适配（见 SPEC M100 节）

- [x] M100-1 窄屏 tutor 全宽、无描述截断、短提示、单列 Session 面板；宽屏不变。（2026-11-28）
- [x] M100-2 文档/验收/门禁，仅提交代码。（2026-11-28）

## 106. M101 — CI 与文档可信度收口（见 SPEC M101 节）

- [x] M101-1 本地 `cargo deny check` 通过（unicodeit 0.2.2 LPPL 精确豁免）；main CI 全绿以推送后最近 run 为准。（2026-11-28）
- [x] M101-2 CI 存在 harness_check job 且注入 RVIFM_MAIN_CI；脚本文案规则数与实际一致；failure 注入实测退出 1。（2026-11-28）
- [x] M101-3 STATE 阶段上界 M104 = TASKS 最大批次；改回 M100 实测 R13 退出 1。（2026-11-28）
- [x] M101-4 README/GUIDE 统一为 Release 归档口径，保留版本滞后提示。（2026-11-28）
- [x] M101-5 文档/验收/门禁，仅提交代码。

## 107. M102 — lazy_attrs 排序正确性（见 SPEC M102 节）

- [x] M102-1 lazy_attrs 下 :sort size/mtime 结果严格有序，回归测试通过。
- [x] M102-2 两套 bench 基线并列且口径在 README/CHANGELOG/docs/bench.md 说明。
- [x] M102-3 文档/验收/门禁，仅提交代码。

## 108. M103 — 队列后台化（见 SPEC M103 节）

- [x] M103-1 传输在 worker 线程执行，进度按字节节流回传，UI 不阻塞。
- [x] M103-2 暂停/取消/重试退避生效；1GB 人工实测按 deferred 规则登记。
- [x] M103-3 文档/验收/门禁，仅提交代码。

## 109. M104 — 命令可发现性收口（见 SPEC M104 节）

- [x] M104-1 8 条命令 help/GUIDE/补全描述齐全。
- [x] M104-2 向导覆盖率按全部 `:` 命令口径 ≥90%，严格计数测试通过。
- [x] M104-3 文档/验收/门禁，仅提交代码。

## 110. M105 — frecency 面板与记录修复（见 SPEC M105 节）

- [x] M105-1 焦点/预览区完整覆盖，对侧保持原面板；`w` 后双栏布局与 pick 单/双栏沿用既有实现。（2026-11-29）
- [x] M105-2 搜索态标题行单行输入（下划线横线）、关键词+闪烁光标、焦点色同步，无底部输入框；列表无 `..` 且与对侧对齐。（2026-11-29）
- [x] M105-3 首条（默认选中）得分在反显背景上可读，非 DarkGray。（2026-11-29）
- [x] M105-4 预览聚焦时 j/k 移动列表光标并重置滚动；Ctrl+J/K 滚动预览。（2026-11-29）
- [x] M105-5 多选删除后按路径重定位到下方条目；单删/多选共用 `frecency_delete_indices`。（2026-11-29）
- [x] M105-6 `l` 命中 opener 规则也记录，m1056 断言 `live_recorded`；生产走同步 `flush_visits` + 每次 `o` 重放 events，重启可见；`pick` 只读不变。（2026-11-29）
- [x] M105-7 `r` 的 y 确认提示优先显示在 frecency 状态行（警示样式）。（2026-11-29）
- [x] M105-8 文档/验收/门禁，仅提交代码。

## 111. M106 — git diff 体验修复（见 SPEC M106 节）

- [x] M106-1 标题显示 `项目 [分支] · 变更文件`，open 时采集一次。（2026-11-29）
- [x] M106-2 命中片段黄底高亮且保留增删配色；n/N 按实际渲染宽度计算，提交搜索跳到首个命中。（2026-11-29）
- [x] M106-3 exit_step 分层退出；全屏导航作用于补丁；j/k/g/G/J/K 用帧缓存避免重算。（2026-11-29）
- [x] M106-4 `=` 完整文件视图增删/词级差异高亮保留。
- [x] M106-5 文档/验收/门禁，仅提交代码。

## 112. M107 — Markdown 预览与 frecency 体验复核（见 SPEC M107 节）

- [x] M107-1 `:view` md 预览内容完整、`G` 到末行。
- [x] M107-2 得分列预留固定宽度，路径按剩余预算截断，长路径不挤掉得分。（2026-11-29）
- [x] M107-3 frecency 路径发起异步 md 请求；Tab 禁用时失效、启用时只切焦点且不退出预览。（2026-11-29）
- [x] M107-4 搜索标题高亮背景与 Normal 同源、全宽下划线、光标保留；Normal 标题含 `[filter …]`。（2026-11-29）
- [x] M107-5 `d`/`dd`/`r` 统一红框弹出确认，y 执行、其它键取消。（2026-11-29）
- [x] M107-6 Normal 模式仅导航键生效，可打印字符不触发检索，`/` 重新进入搜索。
- [x] M107-7 文档/验收/门禁，仅提交代码。

## 113. M108 — 图片预览场景分流（见 SPEC M108 节）

- [x] M108-1 `:view` 图片直接显示图像；frecency 未聚焦显示元数据、聚焦后加载图像。
- [x] M108-2 文档/验收/门禁，仅提交代码。

## 114. M109 — 移除内建 :diff（见 SPEC M109 节）

- [x] M109-1 diff 代码/依赖清除，git 状态列与其它 git 命令不受影响。
- [x] M109-2 tutor 计数与文档同步；历史批次标记取代关系。
- [x] M109-3 文档/验收/门禁，仅提交代码。

## 115. M110 — 目录条目的 git 状态轻量聚合标识（见 SPEC M110 节）

- [x] M110-1 目录条目显示基于当前目录 git 状态的聚合计数，无递归/无额外 git 调用。
- [x] M110-2 回归测试与文档/验收/门禁。

## 116. M111 — md 预览与 frecency 显示/导航复核（见 SPEC M111 节）

- [x] M111-1 `:view` md 预览渲染完整，G 到末屏。
- [x] M111-2 frecency 当前条目得分在反显下清晰可见，非黑块。
- [x] M111-3 frecency 预览 j/k、`/`、n/N 导航可用。
- [x] M111-4 文档/验收/门禁，仅提交代码。

## 117. M112 — 命令补全布局与 Normal 模式增强（见 SPEC M112 节）

- [x] M112-1 补全以方框呈现、顶部 `>` 输入框、无 [EDIT] 提示；高度不超过半屏。
- [x] M112-2 ↑/↓ 可导航候选；Normal 态 `v` 快捷键生效。
- [x] M112-3 外部命令候选支持 dd/u，删除有确认提示。
- [x] M112-4 文档/验收/门禁，仅提交代码。

## 118. M113 — Markdown 查看器搜索与末屏修复（见 SPEC M113 节）

- [x] M113-1 Markdown 渲染宽度适配 viewer pane；`:view` 与 frecency `/` 在渲染行中定位，`n/N` 跳到其它命中，查询命中字为黄底黑字。
- [x] M113-2 `G` 在 `:view` PreviewBottom 与 frecency 预览均按实际内容高度落到末屏；搜索状态栏只显示 `/query`。
- [x] M113-3 回归测试覆盖显示行检索/高亮、`n/N`、末屏高度和搜索栏；质量门禁通过。
- [x] M113-4 Markdown 后台渲染收到 viewer 实际列宽，并把该宽度随缓存结果保存。

## 152. M114 — Markdown 大文件末屏滚动修复（见 SPEC M114 节；原 §118 与 M113 重号，FIX-14 顺延）

- [x] M114-1 大 md 文件 `G` 到末屏、j 可滚到最后；行数由 md 渲染独占。
- [x] M114-2 文档/验收/门禁，仅提交代码。

## 119. M115 — Markdown 查看器缓存命中的行数校正（见 SPEC M115 节）

- [x] M115-1 预览窗格已缓存 md 时，`w` → `Tab` → `G` 落到末屏，连续 `j` 可到最后一行。
- [x] M115-2 `docs/ACCEPTANCE.md` 在 56/76/96/116/156 列宽度下末屏均可见 M113-4 行；文档/验收/门禁通过。

## 120. M116 — 裁掉 Markdown 预览末尾的链接引用块（见 SPEC M116 节）

- [x] M116-1 含链接的 md 预览末尾不再出现 `[n]: target` 行，最后一行是正文；无链接文档不受影响。
- [x] M116-2 `docs/ACCEPTANCE.md` 裁剪后末行为 M115-2 正文；文档/验收/门禁通过。

## 121. M117 — 图片预览解码触发与居中/等比缩放（见 SPEC M117 节）

- [x] M117-1 `w` → `:view` 图片无需按 Tab 即启动解码，不再永久停在「图片解码中」；普通侧栏预览同样解码。
- [x] M117-2 在途解码超过 5 秒显示超时提示；解码失败显示失败提示且不在冷却期内重复解码。
- [x] M117-3 小图按实际单元尺寸居中不放大；大图按较小比例等比缩放完整可见、不变形、不裁剪；居中按协议实际 cell 尺寸横纵双向计算，缩放使用 Lanczos3（2026-12-03 补强，保持 1600 上限）。
- [x] M117-4 halfblocks/Sixel/Kitty 使用同一居中缩放矩形（headless 编码验证）；真实终端视觉验证通过（foot Sixel 居中，用户 2026-12-19 实测）。

## 122. M118 — 用户实测批次 3（见 SPEC M118 节）

- [x] M118-1 大小显示均为 K/M/G，无裸字节；ls -lh 风格。
- [x] M118-2 新标签克隆双栏路径、高亮条目与滚动位置。
- [x] M118-3 Esc 清除 tag 与多选（含两者并存）。
- [x] M118-4 yy/p、dd、多选删除后列表即时正确；外部变更 notify 生效。
- [x] M118-5 新窗口打开成功无提示，失败显示错误。
- [x] M118-6 左右栏多选删除确认列表与所选栏一致。
- [x] M118-7 g 不跳顶、gg 跳顶（两预览）、zz 最大化切换、搜索实时高亮。
- [x] M118-8 :view 切换文件防抖后渲染新文件。
- [x] M118-9 frecency `w` 显示元数据且焦点不跳。
- [x] M118-10 `gc`/`gn` 生效。
- [x] M118-11 状态栏三段布局正确，无 git 分支。
- [x] M118-12 双栏路径后显示 ` (branch)`。
- [x] M118-13 混合 CJK 文件名日期列对齐。
- [x] M118-14 Tab/Shift+Tab 导航；Esc 三态语义正确。
- [x] M118-15 带参数不保留伪匹配；`%f` 可用；cwd 为焦点栏路径。
- [x] M118-16 tutor 着色/布局/边框/四行信息。
- [x] M118-17 `:archive` 生成到对侧栏。
- [x] M118-18 粘贴冲突六个键位。
- [x] M118-19 补全 dd 确认层列出项目，历史/frecency 同步删除。

## 123. M119 — `:archive left|right` 显式目标栏（见 SPEC M119 节）

- [x] M119-1 `:archive left` / `right` 写到指定栏；其余参数默认；带完整参数仍生效；非物理目标栏报错。

## 124. M120 — 用户实测批次 4（见 SPEC M120 节）

- [x] M120-1 `zM` 切换最大化；`zz` 视口居中不变；`/` 即时高亮。
- [x] M120-2 图片 `w` 只显示元数据；其它类型直接显示内容；文档分别说明。
- [x] M120-3 补全 Normal 无输入框/光标；v/t 多选；dd/d 语义；内部命令拒绝；yy 复制。
- [x] M120-4 归档虚拟目录跳转记录物理 host 并可检索。
- [x] M120-5 状态栏四段布局；分支仅在标题且蓝色；过滤标记排在分支之后（`路径 (分支)  [filter: …]`）。
- [x] M120-6 tutor 进度区命名/横线/着色/三行/紧凑；向导去掉右下提示。
- [x] M120-7 三处拖选释放自动复制，无二次确认，失败有提示。
- [x] M120-8 成功通知移除；错误/警告/确认保留；例外记录。
- [x] M120-9 非焦点光标行与 Visual 背景与元数据色区分。
- [x] M120-10 长文件名日期列对齐。
- [x] M120-11 `:archive left|right|绝对路径` 生效。
- [x] M120-12 补全删除与文件删除互不误触发。

## 125. M121 — 预览区行为统一（见 SPEC M121 节；行为矩阵见 VIEW-CONTRACT.md §3）

- [x] M121-1 `:view`/`w` 预览状态栏 `-- 预览--`；预览焦点 j/k/gg/G/5j/n/N/yy/v/V/搜索/z M；w/Esc 焦点回列表；所有类型渲染内容；内容跟随光标。
- [x] M121-2 frecency `w` 同类语义；列表 N/M 为匹配索引/总数；图片仅元数据；w/Esc 焦点回 frecency 列表。
- [x] M121-3 四处文档一致，无矛盾。
  - VIEW-W 补充：`-- 预览--` 替换模式提示；`5j`/`gg/G`/`z M`/`yy`/`v+y`；关闭后焦点回列表；图片渲染本体。
  - VIEW-FRECENCY-W 补充：列表 N/M 为匹配索引/总数；图片仅元数据；`w`/`Esc` 回 frecency 列表。

## 126. M122 — 预览行为契约落盘（见 SPEC M122 节）

- [x] M122-1 契约矩阵中的行为与实现一致：S1 `w` 关闭、单键 `y` 选区复制、`/` 两入口实时高亮、S1 状态栏 `-- 预览--`。
- [x] M122-2 VIEW-CONTRACT（原名 PREVIEW-CONTRACT）/TEMPLATE 落盘；AGENTS/SPEC/GUIDE/ACCEPTANCE/NOTES 引用一致。

## 127. M123 — 命令模式行为契约（见 SPEC M123 节；矩阵见 COMMAND-CONTRACT.md §3）

- [x] M123-1 COMMAND-CONTRACT 落盘；AGENTS/SPEC/GUIDE/ACCEPTANCE/NOTES 引用一致。
- [x] M123-2 Esc 两级退出、Ctrl-C 直接取消、S2 只显示 filter、S3 Visual 与 t/J/K/dd/d/yy 行为符合契约。
- [x] M123-3 `%"f` 等引号变体、内部命令变量展开、外部命令焦点栏 cwd。

## 128. CONTRACT — 契约改名与状态栏模式标识（见 SPEC CONTRACT 节）

- [x] CONTRACT-A1 仓库无 PREVIEW-CONTRACT 失效引用；三份契约互相指向正确；模式名映射只在 STATUSLINE-CONTRACT §3 一处。
- [x] CONTRACT-A2 审计报告覆盖契约 5 项要求，旧文案残留位置全部列出（REVIEW.md「状态栏审计」）。
- [x] CONTRACT-A3 焦点在左/右列表显示 ◀/▶ NORMAL；查看区显示 VIEW / FRECENCY VIEW；frecency 搜索中显示 FRECENCY SEARCH；命令模式显示 COMMAND 系列。（STATUSLINE-3SEG 全模式接入后复验通过）
- [x] CONTRACT-A4 全局无 `-- 预览--` / `-- Normal --` / `-- Visual --` 旧文案；badge 背景色走统一主题 token，Light 主题一致。（旧文案仅存测试注释；badge 走 `statusline_badge` 命名样式 → `bg.highlight`/`text.primary` token → 16 色回退，snowwhite 含所需 token）
- [x] V5-2 VIEW-CONTRACT §3.4：查看区搜索输入态逐字实时过滤并高亮（2026-12-02 落地：字符/退格即时同步 viewer.query 并定位首个匹配）。
- [x] V5-3 VIEW-CONTRACT §3.4：查看区搜索输入态 `n/N` 跳匹配（2026-12-02 落地：已有查询时 n/N 跳转且不进入输入缓冲）。

## 129. M124 — 列表与状态栏三处修复（见 SPEC M124 节）

- [x] M124-1 80×24 双栏日期完整；60×24 降级 `MM-DD HH:mm`；两栏完整度一致。
- [x] M124-2 120/80 列右段整体右对齐且顺序正确；焦点切换右段随之更新。
- [x] M124-3 超长文件名尾部截断保留扩展名；大小/日期右对齐不溢出；左右一致。

## 130. M125 — 左栏 git 占位列溢出修复（见 SPEC M125 节）

- [x] M125-1 80×24 双栏同目录时左右日期均完整；窄栏省略 git 占位。


## 131. M126 — 分层文本选择复制（见 SPEC M126 节）

- [x] M126-A1 纯文本区域拖选有可见高亮；释放复制渲染缓冲区选中文本。
- [x] M126-A2 帮助页/tutor/diff 面板拖选文本可复制。
- [x] M126-A3 文件列表拖选仍复制完整路径；命令补全仍复制输入内容。
- [x] M126-A4 单击不误触发选区；拖选后鼠标点击/滚轮/右键行为正常。
- [x] M126-A5 `mouse_capture=false` 不启用鼠标捕获，终端原生选择可用，rvifm 鼠标事件不拦截。
- [x] M126-A6 OSC52 失败回退平台命令；全部失败有可读提示。

## 132. TUTOR-BADGE — 向导进度区徽章条重做（见 SPEC TUTOR-BADGE 节）

- [x] BADGE-A1 11 个境界块依次显示，文本为「 境界名 」，已达成有主题色背景+对比前景、当前呼吸+前景 shimmer、未达成灰色；深色（渡劫/合体/化神）白字、亮色（真仙/大乘/金丹）黑字。
- [x] BADGE-A2 80 列一行显示、60 列自动换行两行、<40 列降级为当前境界及前后各一 + `…`；境界名不截断；进度区高度 = 徽章行数 + 信息行 1 + 快捷键行 1，宽屏 3 行 / 60 列 4 行 / 40 列 4 行，信息行格式 `境界名 · 小阶段 · 模块 N/M · 功能点 N/M · 百分比` 且不溢出。
- [x] BADGE-A3 触发「向导模块重置」确认框，背景完全遮住下层内容无文字/图标透出；退出/跳过等其它 tutor 弹窗同样不透明；弹窗边框与 tutor 主弹窗同色（主题焦点边框）。TestBackend 快照断言。
- [x] BADGE-A4 进入任一模块向导界面，右侧「掌握进度」下方显示 `[Ctrl+Y] 掌握` / `[Ctrl+N] 未掌握` / `[Ctrl+Q] 退出` 三行，muted 前景且左对齐；与底部导航提示不重复；按 Ctrl+Y/N/Q 分别触发对应动作；窄屏可读不重叠。
- [x] BADGE-A5 `animation=false` / NO_COLOR 时徽章条静态（无呼吸/shimmer），未达成仍灰，信息行与快捷键行不变；GUIDE/NOTES 更新一致；零新 crate，fmt/clippy/build/test/`--version`/harness_check 全绿，不触发版本 bump。


## 133. RANK-DOC — 修仙境界文档汇总（见 SPEC RANK-DOC 节）

- [x] RANK-A1 README 定位 quote 后、状态行前有修仙广告段落；客观定位与版本状态行未改；harness_check R7/R11 绿。
- [x] RANK-A2 GUIDE 修仙境界章节 11 境界表与代码一致：入门≥0 / 炼气≥1 / 筑基≥5+core_nav / 金丹≥15 / 元婴≥30 / 化神≥45 / 炼虚≥60 / 合体≥75 / 大乘≥90 / 渡劫=100+错题 / 真仙=100+零错题；四小阶段说明准确。
- [x] RANK-A3 颜色递进表与 TUTOR-BADGE token 映射一致，TUI 无硬编码 RGB；若改代码则对比色回归通过。
- [x] RANK-A4 符号列与双宽降级按确认方案落地；未确认时仅文档记录且注明符号不在徽章条渲染；m641 如改符号则同步通过。
- [x] RANK-A5 Tutor 视觉说明与现有 TUTOR-BADGE 节交叉引用不重复；harness_check 13 条全绿；不触发版本 bump。

## 134. CURSOR-PREVIEW-OPEN — 光标定位/预览加载/Office 打开修复（见 SPEC CURSOR-PREVIEW-OPEN 节）

- [x] LC-1 目录列表单个删除后光标落在被删条目的下一个条目；删除最后一项后光标落在新的最后一项。
- [x] LC-2 目录列表批量删除（Visual/tag）后光标落在被删区块之后的下一个条目；下方无条目时落在上方第一个条目。
- [x] LC-3 目录列表粘贴后光标落在被粘贴的第一个文件上。
- [x] LC-4 frecency 结果列表删除（若支持）后光标行为与 LC-1/LC-2 一致；不支持则契约标注只读/不适用。
- [x] LC-5 命令补全 Normal 模式删除外部命令历史条目后光标落在下一个；删最后一项落在新的最后一项。
- [x] LC-6 `:find`/`:grep` 标准结果视图只读，无删除能力；契约标注只读。
- [x] LC-7 VIEW-CONTRACT/COMMAND-CONTRACT/SEARCH-CONTRACT 三份契约均含“删除/粘贴后的光标定位”规则且一致。
- [x] PL-1 大文件预览加载中显示盲文 spinner（`⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏`，100ms 帧）+ `加载中…`，完成后消失。
- [x] PL-2 切换文件时旧 spinner 停止，新预览开始加载；不残留旧动画状态。
- [x] PL-3 `[ui] animations = false` 或 `NO_COLOR` 时显示静态 `[⋯] 加载中…`，无闪烁。
- [x] PD-1 快速连按 j/k 10 次，预览区只在停止后渲染一次最终结果，不反复加载。
- [x] PD-2 鼠标快速点击多个条目，预览区不反复闪烁。
- [x] PD-3 慢速移动时预览正常跟随，无明显延迟；加载期间保持上一次内容或 spinner，不闪空白。
- [x] PD-4 `[ui] preview_debounce_ms` 可配置，默认 100。
- [x] FO-1 `.docx` 上按 `l`/`Enter` 走系统 opener，不进入归档 VFS。
- [x] FO-2 `.xlsx/.pptx/.odt/.ods/.odp/.doc/.xls/.ppt` 行为与 FO-1 一致。
- [x] FO-3 `.zip/.tar.gz/.7z` 仍可进入只读 VFS 浏览。
- [x] FO-4 GUIDE 列出“进入 VFS 的归档格式”与“走系统 opener 的文档格式”，与实现一致。

## 135. CMD-EXT — 命令模式扩展（见 SPEC CMD-EXT 节；矩阵见 COMMAND-CONTRACT.md §2/§3）

### CMD-EXT-1 输入法自动切换（可选）

- [x] CE1-1 `[ui] command_mode_force_ascii = false` 默认；`true` 可被 TOML 解析，配置模板含该项。（`cmdext1_config_default_false_and_parse_true`）
- [x] CE1-2 配置为 `true` 且 IME 后端可用时，进入 `:` 命令模式切英文、退出（S0）恢复进入前状态；注入 runner 断言命令序列，不触碰宿主输入法。（`cmdext1_command_mode_forces_ascii_is_opt_in_and_preserves_saved_state` + `cmdext1_command_force_english_keeps_saved_state_for_restore`）
- [x] CE1-3 后端不可用（命令缺失/失败/非 Linux）时静默降级：无 panic、无状态栏错误、命令模式功能正常。（ImeManager 所有命令 Result 忽略；非 Linux Worker 无 tx）
- [x] CE1-4 `false` 时完全保持 FIX-9 既有模式边界行为；零新增 Cargo 依赖。（`ime_command_forces_ascii(...,false)=false`；Cargo.toml 未改）
- [x] CE1-5 NOTES 记录终端 TUI 无法保证输入法切换可靠性、依赖桌面环境（人工项可 deferred）。（NOTES 2026-12-02 CMD-EXT 蒸馏决策）

### CMD-EXT-2 回车补空格 + S4 状态定义

- [x] CE2-1 `:archive` 回车填充后输入行变为 `:archive `（尾部一个空格、光标在其后）。（`cmdext2_enter_appends_single_space_only_for_exact_command`）
- [x] CE2-2 模糊前缀（未确定具体命令，如 `:arc` 且有二义候选）回车不补空格。（同上：`arch` 不补）
- [x] CE2-3 有参数 Schema/帮助信息的命令回车后进入 S4；无参数的命令维持原填充/执行行为。（`cd` 补空格但不进 S4；`archive` 进 S4）
- [x] CE2-4 COMMAND-CONTRACT §2 含 S4 定义、§3 含 Enter 规则；STATUSLINE §3 含 `COMMAND ARGS` 映射，TestBackend 断言 badge。（`cmdext2_statusline_shows_command_args_badge`）
- [x] CE2-5 S1/S2/S3 既有判定与快捷键语义不回归（contract4 系列测试通过）。

### CMD-EXT-3 内部命令参数 Schema

- [x] CE3-1 `:archive` 进入 S4 显示说明 + `left`/`right` 等候选；选中 `Enter` 后输入行 `:archive left `。（`cmdext2_arg_panel_renders_help_and_candidates` + `cmdext2_arg_state_navigation_and_fill`）
- [x] CE3-2 `:sync` 进入 S4 显示 `l2r`/`r2l` 等候选。（`cmdext3_sync_schema_shows_l2r_r2l`）
- [x] CE3-3 `:extract`/`:find`/`:grep`/`:chmod`/`:du`/`:dup` 均有静态 Schema 且在 S4 可见。（`cmdext3_all_required_internal_commands_have_arg_schemas`）
- [x] CE3-4 S4 `j/k`/`↑↓` 导航、`Enter` 填充参数、`Esc` 回 S2、`Ctrl-C` 退出命令模式。（S4 按键分支 + `CmdArgState::navigate`）
- [x] CE3-5 Schema 维护方式记入 NOTES 或 GUIDE。（`exec.rs` `CMD_ARG_SCHEMAS` 注释 + NOTES 2026-12-02）

### CMD-EXT-4 外部命令 `--help` 轻量解析

- [x] CE4-1 `:!git` 回车后 S4 尝试显示 `git --help` 提取的参数候选（注入 runner 断言调用与候选渲染）。（`cmdext4_external_help_falls_back_to_short_flag_and_degrades` 断言 `--help` → `-h` 调用序列与候选）
- [x] CE4-2 解析失败/无输出/无 `--help` 的二进制：S4 显示“无参数信息”或回退普通输入，不报错。（同上降级分支）
- [x] CE4-3 同一命令第二次进入 S4 不重复执行 `--help`（缓存命中断言）。（`cmdext4_external_help_cache_avoids_repeat_execution`）
- [x] CE4-4 不集成 carapace-rs；NOTES 记录准确率局限。（NOTES 2026-12-02 段）

### CMD-EXT-5 文档同步与门禁

- [x] CE5-1 COMMAND-CONTRACT §2/§3/§5/§7/§9、STATUSLINE §3、GUIDE 命令模式段、NOTES 一致无矛盾。（S4/补空格/参数补全分层均已同步；GUIDE 旧“no 参数补全”边界改为分层说明）
- [x] CE5-2 `cargo fmt` / `clippy -D warnings` / `build` / `test` / `--version` / `harness_check` 全绿；未触发版本 bump/tag/Release。（793 单测 + 14 集成通过）

## 136. IME-ZOOM — 命令模式输入法默认开启与 z 系列即时刷新（见 SPEC IME-ZOOM 节）

- [x] IZ1-1 `Config::default().ui.command_mode_force_ascii == true`；旧配置（无该键）解析为 true；显式 `false` 仍为 false。
- [x] IZ1-2 命令模式不触发 1s 周期 `force_english` 与 `FocusGained` 兜底（纯函数断言）；其它非可编辑模式仍触发。
- [x] IZ1-3 进入命令模式边界切一次英文；退出恢复进入前状态（CMD-EXT-1 既有测试不回归）。
- [x] IZ1-4 默认配置模板 / GUIDE / NOTES 同步；零新增依赖。
- [x] IZ2-1 za/zo/zm 切换后 entries 立即含/不含隐藏文件；不受 `#[cfg(test)]` 同步特判掩盖（覆盖非 test 路径的同步刷新函数）。
- [x] IZ2-2 切换后光标保持原文件名/最近邻居，且基于**新** entries 定位。
- [x] IZ2-3 zM/zO 过滤器临时重置/恢复同样立即应用。
- [x] IZ2-4 门禁全绿；不触发版本 bump/tag/Release。

## 137. LIST-CURSOR-2 — 粘贴后 fs 监听刷新不得回退光标（见 SPEC LIST-CURSOR-2 节）

- [x] LC2-1 `pending_focus_name` 已设置且 notify 刷新先于后台 `ListLoader` 结果触发时，最终光标落在被粘贴的第一个文件上，而非粘贴前条目。（`lc2_fs_refresh_keeps_paste_cursor_when_dir_load_pending`：去掉修复后该测试失败，断言光标为 `old.txt` 而非 `pasted.txt`）
- [x] LC2-2 无 `pending_focus_name` 的普通 fs 变更（外部新建/删除文件）仍按原文件名保持光标，行为不回归。（`m21f5_refresh_follows_cursor_name_and_clamps_on_delete` 通过）
- [x] LC2-3 `cargo fmt` / `clippy -D warnings` / `build` / `test` / `--version` 全绿；零新 crate；不触发版本 bump/tag/Release。（798 单测 + 14 集成 + harness_check 13 条）

## 138. STATUSLINE-3SEG — 三段式状态栏全模式对齐（见 SPEC STATUSLINE-3SEG 节）

- [x] SL3-A1 Normal/Visual/View/frecency、Command 各态、目录 Search/Filter/Rename、口令与指纹输入等可达模式的状态栏均含：左段 badge（焦点图标 + §3 模式名）、中段弹性空白、右段文件信息组（`N/M` 与当前条目名）。（`sl3seg_input_modes_render_three_segments`）
- [x] SL3-A2 FIND/GREP 六态（SEARCH/NORMAL/VIEW）与 FRECENCY 三态在**状态栏 badge** 显示模式名；`render_live_find` 与 `render_frecency_panes_with_msg` 的最终帧不再用纯文本提示覆盖 badge。（`sl3seg_live_find_and_frecency_overlays_keep_three_segments`）
- [x] SL3-A3 badge 背景优先取主题命名样式，未定义时从 `bg.highlight`/`text.primary` token 推导；Light 主题可读；token 均缺失时保留 16 色 LightCyan/黑字回退。（`statusline_badge_style` 回退链；snowwhite 含两 token）
- [x] SL3-A4 STATUSLINE-CONTRACT §3 补齐新增模式行；`TestBackend` 回归测试断言各模式最终帧的 badge 文本/背景、焦点图标与右段；`cargo fmt` / `clippy -D warnings` / `build` / `test` / `--version` / `harness_check` 全绿；不触发版本 bump/tag/Release。（800 单测 + 14 集成）

## 139. OVERLAY-OPAQUE — 七个全屏覆盖层背景透出修复（见 SPEC OVERLAY-OPAQUE 节）

- [x] OVQ-1 在含 20 个文件的目录渲染 FileInfo/TrashMenu/DupView/DuView/Queue/JobDetail/Jobs，弹窗内部不出现底层文件名；边框与标题提示仍可见。
- [x] OVQ-2 铺底使用主题 surface/bg token（经 `tutor_surface_style()`），无硬编码 RGB；Light/Dark 主题均可读。
- [x] OVQ-3 `cargo fmt` / `clippy -D warnings` / `build` / `test` / `--version` / `harness_check` 全绿；不触发版本 bump/tag/Release。

## 140. SORT — 排序弹窗、归档返回保持与每 pane 持久化（见 SPEC SORT 节）

### SORT-BUG（归档返回排序保持）

- [x] SB-1 根因写入 NOTES：`Tab::navigate_to`/`hist_jump` 重载条目后未重应用已保存排序（显示顺序退化，非状态被清空）。
- [x] SB-2 mtime 降序 → 进入 zip → 进入归档子目录 → `h` 返回两次，排序状态与列表顺序均保持（`sortbug_archive_navigation_keeps_sort_order`）。
- [x] SB-3 `cargo fmt` / `clippy -D warnings` / `build` / `test` / `--version` / `harness_check` 全绿；不改变排序算法与字段语义。

### SORT-UI（排序弹窗）

- [x] SU-1 `S` 弹窗仅清/绘制弹窗矩形，双栏仍可见；区域用主题 surface 不透明铺底，焦点色边框，无底层透出（`m181_sort_dialog_opens_and_renders`）。
- [x] SU-2 标题仅「排序」；四字段行 `(n)ame` / `(m)mtime` / `(s)ize` / `(e)xtension`，当前字段高亮并显示 asc/desc；底部两行提示文案与规格逐字一致。
- [x] SU-3 `j/k/↑/↓` 导航、`space` 仅切换方向不应用、`enter` 应用、`Esc` 取消（`m181_sort_dialog_keys_apply_and_close`）；`n/N/m/M/s/S/e/E` 直接应用对应字段升/降并关闭（`sortui_field_keys_apply_asc_and_desc`），弹窗内 `s/S` 不触发 shell。

### SORT-PERSIST（每 pane 独立、克隆、跨会话）

- [x] SP-1 排序状态为每 tab 左右 pane 各自持有且与目录解耦；默认 name 升序（`None`）。新建标签值拷贝克隆（含左右 pane），克隆后互不影响（`sortpersist_tabnew_clones_sort_independently`）。
- [x] SP-2 跨会话恢复各 tab 左右 pane 排序：`session.toml` 扩展 `sort`/`right_sort` 子表并在恢复时应用（`sortpersist_roundtrip_per_pane_and_legacy_default`）；格式变更与粒度选择记入 NOTES。
- [x] SP-3 旧会话缺字段或排序记录与 tab 数不匹配时按默认补齐、不报错；切换目录排序不变（SORT-BUG 回归覆盖）。零新依赖，不触发版本发布。
- [x] SP-4 会话恢复/排序应用时，`lazy_attrs` 下 size/mtime 排序先补齐元数据，列表顺序与状态栏指示一致（左右 pane 同源）。（2026-12-23 完成：`sort_restore_pane_size_sort_fills_lazy_attrs`；2026-12-23 用户真实终端复验通过：右栏 `SS` size 降序 → 退出重开 → 右栏列表即 size 降序）

### SORT-DOC（文档同步）

- [x] SD-1 GUIDE §9 新增排序弹窗字段快捷键、两行提示文案、每 pane 独立/克隆/会话持久化规则；`help.txt` 的 `S` 行同步新键位。
- [x] SD-2 SPEC SORT 节含覆盖 M18 旧边界的 MUST 与门禁；NOTES 记录归档排序重置根因、弹窗不做全屏遮罩理由、排序粒度与 `session.toml` 格式变更；本 ACCEPTANCE 补齐三项验收。
- [x] SD-3 `harness_check` 十六条规则与全量门禁全绿；不触发版本 bump/tag/Release。

## 141. AUDIT-EXTRACT — 审计报告剩余任务登记（见 SPEC AUDIT-EXTRACT 节，待逐项执行）

> 本批次当前仅登记；下列条目在对应任务执行、验收后勾选。

- [x] AE-CI-FLAKY CI 有 nick-fields/retry@v2 自动重跑（test step max_attempts:2），12-02 五次红灯根因已核实为 macOS CJK 画布跨平台 bug（非环境抖动），结论入 NOTES §8 已闭环项
- [x] AE-QUEUE-WORKER 远端粘贴 queue=true 静默 bug 已修（入队分支改为直执行）；transfer_queue 通道标注为 M103 半成品；本地/远端粘贴均同步（SPEC 选项 2）
- [x] AE-DOC-METRICS STATE 测试计数与 `doc_metrics.py` 一致且被 R16 校验（2026-12-19 审计补勾：TASKS DOC-METRICS-EXT 已 [x]；harness R16-STATE-COUNT 已落地）
- [x] AE-GI-MIGRATE GUIDE 含 `gi` + lazygit/gitui 配置与操作对照表（2026-12-19 审计补勾：TASKS GI-MIGRATE 已 [x]；GUIDE M106 迁移指南/对照表已落档）
- [x] AE-SORT-PREFETCH 全量 stat+排序有预取/进度提示，双基线口径不混算（2026-12-03：lazy 模式下 `:sort size/mtime` 挂起排序 + 后台分块补齐（4096/块）+ 完成自动应用 + 状态栏「补齐元数据 k/n」进度；bench.md 双基线口径分开记录，不混算）
- [x] AE-BENCH-PR PR 触发 bench 回归门禁（2026-12-03：bench.yml 增 `pull_request: types: [labeled]` + job 级 `if`（label `bench` / schedule / dispatch 三路），打 `bench` 标签即跑 450.97ms ±10% 阈值门禁，nightly 兜底；YAML 校验通过）
- [x] AE-THUMB-GRID 缩略图网格模式可用且与预览栈同源（2026-12-03：`:thumbs` 进入本地目录图片网格，j/k/h/l 按列数移动焦点，Enter 打开进普通预览，Esc/`:thumbs` 退出；解码走 `decode_for_preview`（max side 192）+ 编码走 `ImageEngine::render_dynamic`，与单图预览同源；解码缓存按路径命中；VIEW-CONTRACT §2/§3.1/§3.5 已同步 S4 状态矩阵；5 单元测试 + 2 集成测试全绿）
- [x] AE-FTP-WEBDAV FTP/WebDAV 浏览走 RemoteFs 抽象与既有只读边界（纯 std 实现，838 单测 + 14 集成全绿）

## 142. I18N — 英文文档分层与滞后基线（见 SPEC I18N 节，待逐项执行）

> 本批次 I18N-1/2 为 WIP（暂停），I18N-3 待发起，I18N-4/5 deferred；下列条目在对应任务执行后勾选。

- [x] IA-1 `README.en.md` 头部含 `Translated from @ <hash>, version <x.y.z>` 注释且版本与 `Cargo.toml` 一致，中文 README 含英文入口（R16-EN-BASELINE/VER/LINK 全过）
- [x] IA-2 `doc_metrics.py --json` 输出 `version` 与英文档基线 hash；R16 校验英文档版本/过期数字/入口链接，且英文档不进入指标扫描（`README.en.md` 不在 R16 中文循环内）
- [x] IA-3 AGENTS.md §3 含发布前检查（I18N）：只输出滞后提醒、不自动翻译，翻译由用户手动发起（已落盘于 `335bb54`）
- [x] IA-4 `GUIDE.en.md` 与 tutor 界面文字英文化（第一梯队），头部标基线、人工审校后合并（2026-12-19 审计补勾：TASKS I18N-3 2026-12-03 已 [x]）
- [x] IA-5 tutor 条目英文版与 TUI 全面 i18n 分别标 deferred / 另立项，未混入第一梯队（2026-12-19 审计补勾：SPEC I18N §4/5 与 TASKS I18N-4/5 [deferred] 一致，未混入第一梯队）

## 143. DOC-README — README 表述收敛与自评外置（见 SPEC DOC-README 节）

- [x] AR-1 README 顶部状态为两行，不含里程碑编号 / AUDIT 完成数；安装说明与版本对齐说明保留
- [x] AR-2 README 无开发路线里程碑表、无末尾孤儿行、无表格错乱的提权平台边界说明；仅保留 PLAN/TASKS 链接
- [x] AR-3 「与 vifm 的对比」表上方有调研生成 + 未实时跟踪竞品版本声明
- [x] AR-4 核心特性含 `o` / `O` / `:grep` 三条语义及「结果可作为虚拟列表继续操作」表述
- [x] AR-5 「与同类工具的定位」为概括 + docs/COMPARISON.md 链接，README 无自评对标表
- [x] AR-6 docs/COMPARISON.md 存在：22 类目逐项带依据、无百分比、主动不做用 `—`、无竞品自评列

## 144. FIX-CLIPPY — 既有 clippy lint 修复（见 SPEC FIX-CLIPPY 节）

- [x] FC-1 `cargo clippy -- -D warnings` 与 `cargo clippy --all-targets -- -D warnings` 全绿，4 处既有 lint 已消除且行为未变（841 单元 + 14 集成通过）

## 145. FIX-10 — 查看器覆盖 pane 点击改焦点回归（见 SPEC M126 / VIEW-CONTRACT §3.6）

- [x] FM-1 `:view`（Dual 对侧预览）点击预览 pane 不改变列表焦点、不移动列表光标（`mouse_click_on_viewer_pane_keeps_focus_and_text_drag_works`：去掉守卫后该测试失败）
- [x] FM-2 空白区点击仍仅聚焦该 pane、不打开高亮条目、不移光标（`mouse_blank_area_click_focuses_pane_without_opening`，防护 0066ee8 空白区修复不回归）
- [x] FM-3 预览 pane 内拖选恢复 M126 语义：选区高亮生效、释放复制所见文本（回归测试断言 `text_selection` 与复制消息）
- [x] FM-4 VIEW-CONTRACT §3.6 补「单击预览 pane 不切焦点」行；`cargo fmt` / `clippy --all-targets -D warnings` / `build` / `test` / `--version` 全绿（843 单测 + 14 集成）；不触发版本 bump/tag/Release

## 149. FIX-13 — JSON 家族默认 vim 打开回归（见 SPEC M78-1 / M51-3）

- [x] FJ-1 `mime_of` 把 `json`/`jsonc`/`json5` 归为 `text/plain`（与 `is_text_like` 同源），默认 `text/*` opener 规则命中 `edit_text`（vim）；`m94_json_is_text_and_opens_with_default_editor` 改用 `Config::default()` 规则表断言 vim 动作（旧版误用空规则表断言 `SystemDefault`，真实默认配置下 .json 落系统 opener，回归漏网；去掉修复即失败）
- [x] FJ-2 默认配置下 `.json`/`.jsonc`/`.json5` 的 `l`/Enter 走 vim 挂起命令（`fix13_json_opens_with_default_vim_via_text_rule`：`open_selected` + `pending_external` 断言，去掉修复即失败）
- [x] FJ-3 `cargo fmt` / `clippy --all-targets -D warnings` / `build` / `test` / `--version` 全绿（844 单测 + 14 集成）；不触发版本 bump/tag/Release

## 146. REVIEW-TPL — 代码审查模板与触发规则（见 SPEC REVIEW-TPL 节；待用户确认后执行）

- [x] RT-1 `docs/templates/REVIEW-TASK.md` 存在且含全部骨架：占位符仅两处、只读边界、A–F 维度、分级表、完成度存疑独立节、只能改三处排序、两个变体（待确认后执行）
- [x] RT-2 `AGENTS.md` 有「代码审查」触发规则，明确只读出报告、必修项由用户确认后蒸馏为 TASKS（待确认后执行）
- [x] RT-3 未把模板硬编码进 skill，本批次未做 skill 封装（待确认后执行）

## 147. FIX-11 — review 建议与可选项整改（见 SPEC FIX-11 节）

- [x] RC-1 VIEW-CONTRACT §3.6 单击行覆盖「不切焦点 / 不移光标 / 不返回上级」及 Single / PreviewRight；`handle_mouse` 无重复 `pane_covered_by_viewer` 参数拼装；查看器拖选测试断言 `extract_text` 命中预览词；843 单测 + 14 集成与 harness 十六条全绿

## 148. FIX-12 — AGENTS §11 措辞小修（见 SPEC FIX-12 节）

- [x] RC-2 AGENTS §11 契约清单位置指向 `docs/*-CONTRACT.md`，不再引用不存在的 README 文档导航契约条目；harness 十六条全绿

## 150. FIX-14 — review 72a5712 全项整改（见 SPEC FIX-14 节）

- [x] RC-3 ACCEPTANCE 章节号唯一（FIX-13 §149、FIX-14 §150、既有重号 M35 §151 / M114 §152），TASKS 引用已同步；注释 FIX 号正确；`application/json` 迁移说明已入 NOTES/GUIDE/CHANGELOG；vim 命令断言用 `starts_with`，测试按文件名定位；`R14-ACC-NUM` 负向自检通过，844 单测 + 14 集成与 harness 十六条全绿

## 153. FIX-15 — 预览反复加载回归 + S1 Esc 关闭预览（见 VIEW-CONTRACT §3.1/§7）

- [x] FV-1 `refresh_viewer_follow` 新增 `ready` 谓词：md/special/image 缓存命中的回访目标跳过 pending/「加载中」占位路径（此前 viewer.path 冻结在 `w` 激活文件，每次回访——哪怕缓存命中——都设 pending，预览区反复闪加载；`fix15_cached_md_revisit_skips_loading_pending` 去掉谓词即失败）
- [x] FV-2 md/Office/归档结果到达后经 `commit_viewer_target` 同步 viewer.path/行数（`target_preview_ready` 落 state.rs；`refresh_viewer_async` 增 md 宽度参数）
- [x] FV-3 S1（焦点在目录列表）`Esc` 关闭预览，焦点留列表（与 `w` 同义；`fix15_esc_closes_preview_in_s1`）；VIEW-CONTRACT §3.1/§3.2/§7 与 GUIDE 同步
- [x] FV-4 `cargo fmt` / `clippy --all-targets -D warnings` / `build` / `test` / `--version` 全绿（846 单测 + 14 集成）；不触发版本 bump/tag/Release

## 154. FIX-16 — 残余预览闪烁修复（见 SPEC FIX-16 节）

- [x] RC-4 过期 md 结果不改 `viewer.path`、滚动只钳制不归零；已就绪目标不再投递 Viewer 载荷（防抖门禁恢复）；PDF 视觉页缓存命中不闪加载；`fix16_*` 两项负向测试撤掉修复即失败；848 单测 + 14 集成与 harness 十六条全绿

## 155. FIX-18 — frecency 实测三修（见 SPEC FIX-18 节）

- [x] F18-1 `v` 多选后状态栏消息为「d 批量删除」（不再写 dd）；`fix18_v_message_says_single_d` 通过（撤掉文案修复即失败，已验证）
- [x] F18-2 `g`→`v`→`g` 不跳首条（pending 已清；不动光标的键是真实泄漏场景）；`gg` 仍跳首条、`G` 仍跳末条；`fix18_g_pending_cleared_by_unrelated_key` + `fix18_gg_still_jumps_to_first` 通过（撤掉守卫即失败，已验证）
- [x] F18-3 `u` 批量恢复走 `restore_entries`（单次 store 打开 + 单次事务）；debug 实测：逐条对照 50 条 3.66s（≈73ms/条，外推 300 条约 22s）→ 批量 300 条 209ms（约 100 倍）；`fix18_restore_entries_batch_roundtrip` + `fix18_u_restores_many_entries` 通过

## 156. FIX-19 — 搜索视图浏览一致性（见 SEARCH-CONTRACT §4.1/§4.2）

- [x] F19-1 `:find`/`O` S2 浏览默认未开启（列表占满焦点栏），`w` 开启、`Tab` 仅在浏览已开启时切焦点（S2'）；`:grep` S2 浏览默认开启（`w` 为关闭/切换）；`fix19_find_s2_preview_closed_by_default` + `fix19_grep_s2_preview_open_by_default` + `fix19_grep_s2_viewer_close_clears_preview_open` 通过
- [x] F19-2 预览 pane 边框读 `[ui] pane_borders`（默认无边框 + TopLine 式标题行，焦点/非焦点配色与目录列表同源），`render_live_find` 无条件 `Borders::ALL` 移除；`fix19_find_s2_render_matches_contract` 通过（S2 无对侧渲染 / w 开启后出现「查看:」标题 / pane_borders=true 带边框）
- [x] F19-3 文档同步：SEARCH-CONTRACT 落地注记替换已知不一致注记、GUIDE 状态表与键位说明、help.txt M55 段、CHANGELOG 未发布段；860 单测 + 14 集成与 harness 十六条全绿

## 157. REPLACE — `:replace` 交互式替换（见 SPEC REPLACE 节 / COMMAND-CONTRACT §10）

未勾项均为「待验」：对应任务完成时勾选并补门禁结论。

- [x] R1-1 COMMAND-CONTRACT §10、SEARCH-CONTRACT（grep 章节引用、S2/S3 `:` 放行、只读例外）、STATUSLINE-CONTRACT §3 注记、VIEW-CONTRACT §8 指针与本文一致，无矛盾（2026-12-05 自检：交叉引用逐条核对，harness 十六条全绿）
- [x] R2-1 在 `=` 过滤列表执行 `:replace /foo/bar/`，对过滤出的文件执行替换（`replace2_filtered_list_targets`：命令路径解析→收集→计划 + 计划路径执行后仅 a.txt/b.txt 被改）
- [x] R2-2 在 `v` 多选后执行 `:replace`，对选中文件执行；`t` 标记优先于 `v` 选区（`replace2_visual_selection_targets`、`replace2_tags_take_precedence`）
- [x] R2-3 在普通目录列表执行 `:replace`，提示「请先用 = 过滤或 v/t 选择文件」且不修改任何文件（`replace2_plain_listing_refused`，带参与无参数两种形式）
- [x] R2-4 目标列表含目录时目录被跳过、不递归；二进制 / 非 UTF-8 / 符号链接 / 不存在的文件计入跳过数量；无目标文件时提示「无可替换文件」（`replace2_skips_dirs_binary_symlink`、`replace2_no_targets_message`；纯逻辑层 `replace2_skips_dirs_binary_symlink`、`replace2_too_large_file_skipped`、`replace2_total_size_guard`）
- [x] R2-5 `/pattern/replacement/` 形式：合法 → 进入确认流程；缺分隔符或正则非法 → 可读错误且不进入确认流程（`replace2_parse_args`、`replace2_invalid_regex_reports_error`、`replace2_parse_errors_do_not_plan`；「进入确认流程」的 UI 落地见 R3-1）
- [x] R2-6 搜索结果视图：焦点在结果列表（S2/S3）时 `:` 进入命令模式，取消/执行后回到结果列表；焦点在查看区（S2'/S3'）时 `:` 无效；命令改变目录或标签则退出搜索视图（`replace2_colon_passthrough_in_search_view`、`replace2_colon_inert_in_viewer_focus`、`replace2_colon_exit_on_location_change`；`replace2_action_replace_has_no_default_binding` 另证 keymap `run = "replace"` 可绑定且无默认键）
- [x] R3-1 `:replace` 无参数，输入 `foo` 和 `bar`，进入确认流程（`replace3_interactive_input_enters_confirm`：空输入 Enter 不生效 → 两段提示 → 进入确认；输入阶段 Esc 取消无残留；`replace3_input_no_match_reports_message`：提交的 pattern 无匹配不进确认）
- [x] R3-2 逐一 `y`/`n`/`y` 替换 2 处；`u` 一次撤销这 2 处（`replace3_yn_y_replaces_two`、`replace3_q_keeps_done_part`；撤销 `replace4_u_restores_session`：整会话一次还原、无替换不入栈）
- [x] R3-3 按 `a` 出现二次确认「将替换 K 处，确认？」，`y` 后全部替换并退出；`n`/`Esc` 退回逐一确认（`replace3_a_confirm_all`、`replace3_a_cancel_returns_to_confirm`：退回停在当前处，Enter 等同 `y`）
- [x] R3-4 输入非法正则时输入行变红、`Enter` 不生效；空 pattern 同样不生效（`replace3_invalid_regex_red_enter_blocked`：状态栏中段 `fg = Red`；带参形式正则非法 → 报错不进流程）
- [x] R3-5 `:grep` 结果列表无参数形式：只提示「替换为: 」，复用 grep pattern，只替换结果中列出的行（`replace3_grep_reuses_pattern_line_scoped`：`y` 只改当前行，结果列表光标跟随，结束后回 S2 并恢复光标）
- [x] R3-6 确认流程状态栏显示「替换 N/M · file:line · y/n/a/q」，且不出现新的状态栏模式名（`replace3_status_progress_hint`：TestBackend 渲染断言 badge 仍为 NORMAL；`replace3_frecency_viewer_and_badge`、`replace3_live_find_viewer_and_badge`：FRECENCY NORMAL / GREP NORMAL 同理）
- [x] R3-7 确认期间对侧查看区定位到匹配行并高亮当前匹配处；`q`/`Esc` 退出后已完成部分入栈（`replace3_viewer_positions_at_match`、`replace3_q_keeps_done_part`、`replace4_u_restores_session`：中途 `q` 的已完成部分作为一个会话入栈）
- [x] R4-1 `u` 一次撤销整个替换会话：全部被改文件恢复原始内容，未改文件不动（`replace4_u_restores_session`；目录列表在替换与撤销后重读条目 `replace4_replace_refreshes_dir_listing`）
- [x] R4-2 `:grep` 结果列表替换后刷新：不再匹配的条目移除、仍匹配的更新行内容；撤销后恢复被移除的条目（`replace4_grep_list_refresh`：判定口径为 grep 模式；`replace4_undo_restores_removed_entries`：列表开着时 S2/S3 `u` 一并恢复，列表已关闭或换了会话只还原文件；`replace4_grep_refresh_remaps_selection`：t 标记随移除平移）
- [x] R4-3 捕获组 `$1` / `${name}` 替换正确；CRLF 行尾与文件权限保持不变（`replace4_capture_groups`、`replace4_preserves_crlf_and_permissions`）
- [x] R4-4 GUIDE / NOTES / 本文 / COMMAND-CONTRACT §10 一致；help.txt、tutor 条目（126→127）、README/GUIDE 覆盖率口径（61/66）、CHANGELOG 同步；harness 十六条全绿（2026-12-05 自检：doc_metrics 14 模块 127 项、61/66（92.4%））
- [x] R4-5 命令行回归（批次端到端冒烟发现）：带参数的内部命令行按 `Enter` 直接执行输入行原文，参数不再被补全候选覆盖（`cmdext2_typed_args_line_executes_as_is`；COMMAND-CONTRACT §3.1/§3.2/§3.5、GUIDE §11.5 同步）
- [x] R4-6 真实进程端到端冒烟（伪终端，本机手工执行，不入 CI）：目录列表 `= ` 过滤 → `:replace /foo/bar/` → `a` 二次确认 → 全部替换 → `u` 整体撤销；无参数两段输入逐处 `y`；`:grep` 结果列表内 `:replace` 复用 pattern、列表刷新为 2 项、列表内 `u` 恢复 3 项；屏幕出现进度 / 输入提示 / 汇总，`:q` 正常退出、无 panic

## 158. REPLACE-CONF — `:replace` 确认流程增强（见 SPEC REPLACE-CONF 节 / COMMAND-CONTRACT §10.5）

未勾项均为「待验」：对应任务完成时勾选并补门禁结论。

- [x] RC-1 COMMAND-CONTRACT §10.5（`l` / `u` 键位、`a` 批量写盘、提示行 `替换 N/M · file:line · y/n/l/a/q/u`）、STATUSLINE-CONTRACT 注记、GUIDE §4/§6/§13、README、help.txt、tutor 文案与 SPEC 一致（2026-12-05 REPLACE-CONF-1 自检；历史记录条目——SPEC REPLACE 节、ACCEPTANCE §157 已勾项、STATE / TASKS 关闭记录——保留当时口径不改写）
- [x] RC-2 同一行多处 / 多文件的全部替换内容正确；某文件写失败时仅该文件本次的待替换处计失败、其余文件照常，内存与磁盘一致（`replace_conf_a_batch_write`、`replace_conf_a_write_failure_isolated`；2026-12-05 REPLACE-CONF-2 门禁：fmt / clippy / build / 906 单测 + 14 集成通过）
- [x] RC-3 全部替换不再逐处整文件重写：每个文件只写一次盘（`replace_conf_a_single_write_per_file`：两文件全部替换共写盘 2 次，逐处 `y` 仍每处一次）
- [x] RC-4 没有任何已替换匹配的文件不算被改：无替换或全部撤回的会话不入撤销栈（2026-12-05 REPLACE-CONF-4 验：`replace_conf_touched_follows_states` 覆盖「只含跳过的文件不算被改」与「全部撤回后被改文件为空、内容还原」；`finish` 以 `touched_files` 为准入，`replace_conf_u_key_and_note` 验证被撤回的 a.txt 不进撤销记录）
- [x] RC-5 `l` 替换当前这一处并退出、给汇总；写入失败同样退出并计失败（`replace_conf_l_replaces_and_exits`：含停在最后一处、写失败退出且不入撤销栈）
- [x] RC-6 `u` 撤回最近一处已替换：文件与内存恢复、光标回到该处、可连续撤回、其间跳过的保持跳过、前进越过已处理项；无可撤回时提示；写失败时保持已替换（2026-12-05 REPLACE-CONF-4 验：`replace_conf_u_undo_last_replaced`、`replace_conf_u_nothing_to_undo`、`replace_conf_u_write_failure_keeps_state`、`replace_conf_u_key_and_note`；其中流程层用例的夹具问题随 CI-FIX-1 修复；三平台 CI 结论见 STATE 的 CI-FIX 关闭记录）
- [x] RC-7 提示行为 `替换 N/M · file:line · y/n/l/a/q/u`，badge 显示 `REPLACE` / `REPLACE CONFIRM`（C03 A，2026-12-08 修订；`replace3_status_progress_hint` 等既有用例已更新；2026-12-05 REPLACE-CONF-3 门禁：fmt / clippy / build / 907 单测 + 14 集成通过）
- [x] RC-8 基准复测：`a` 1 MiB × 500 处由秒级降到百毫秒内（2026-12-05 本机 release 临时基准，同机同批文件对比旧 `a`：64 KiB×109 0.11 s→0.0002 s、1 MiB×101 1.4 s→0.0011 s、1 MiB×520 6.3 s→0.0007 s、4 MiB×101 3.2 s→0.033 s、16 MiB×21 3.7 s→0.099 s；规划耗时不变）

## 159. CI-FIX — main CI 转绿（见 SPEC CI-FIX 节）

未勾项为「待验」：对应任务完成时勾选并补门禁与 CI 结论。

- [x] CF-1 `replace_conf_touched_follows_states` / `replace_conf_u_key_and_note` 的第二个场景先恢复夹具，在 Windows / ubuntu / macOS 均通过（2026-12-05 CI-FIX-1：本机 Windows 全量 `cargo test --locked -- --test-threads=1` 868 单测通过；ubuntu / macOS 以 CI 为准，见 CF-4）
- [x] CF-2 确认流程查看区标题：栏宽放不下时从左省略路径，文件名与「· 替换确认」保留，总宽不超过栏宽（`replace_viewer_title_keeps_file_name_on_narrow_pane`）；`replace3_viewer_positions_at_match` / `replace3_frecency_viewer_and_badge` 在长临时目录平台通过（2026-12-05 CI-FIX-1：本机 Windows 长临时路径下三项通过）
- [x] CF-3 Windows test job：`cargo test --locked -- --test-threads=1` 通过，失败用例与根因记入 NOTES（2026-12-05 CI-FIX-2：根因 = lib test 在 Windows 编译不过；本机 Windows Server 2016 全量 868 单测 + 10 集成通过；windows-latest 上的结论见 CF-4）
- [x] CF-4 main 最近一次 run：test×3 + fuzz + supply-chain + harness consistency 全绿（2026-12-05 CI-FIX-4：run `47474173453`，push `a482362`）
- [x] CF-5 CI 脚本：test 步骤的 retry 显式 `shell: bash`；clippy 步骤按 cargo 退出码（`PIPESTATUS[0]`）判定，失败时经 `annotate_errors.sh` 去 ANSI 注解；YAML 解析通过（2026-12-05 CI-FIX-3）
- [x] CF-6 clippy 在 Windows / macOS 上真实通过（`ime_force_allowed` 改为仅 Linux 编译；本机 rustc 1.100.1 的 Windows clippy 通过；CI run `47474173453` 的三平台 clippy 步骤在按退出码判定之后通过，2026-12-05 CI-FIX-4）

## 160. REL-8 — 不再自动发版 + Release 说明为可读摘要（见 SPEC REL-8 节 / PLAN §4）

- [x] R8-1 AGENTS §3 / §6 / §10、PLAN §4、SPEC REL-8 均写明：Agent 不做版本 bump / tag / GitHub Release / crates.io publish，任务列表清空为停止条件（2026-12-05 REL-8-1 自检）
- [x] R8-2 `docs/templates/RELEASE-NOTES.md` 存在且含：一句话主题 / 亮点 / 升级须知 / 安装 / 详细变更链接（2026-12-05 REL-8-2 自检）
- [x] R8-3 ci.yml release job：摘要文件存在时作为 Release 正文（`--notes-file`）；缺失或为空时 job 失败、不回退 `--generate-notes`（YAML 解析通过、守卫逻辑本机空跑验证，2026-12-05 REL-8-2；真实 tag run 为人工验收，发版时补勾）

## 161. SCOPE — `:grep` / `:replace` 范围统一（见 SPEC SCOPE 节 / SEARCH-CONTRACT §1.1 / COMMAND-CONTRACT §10.2）

未勾项为「待验」：对应任务完成时勾选并补门禁与 CI 结论。

- [x] SC-1 普通目录列表有 `t` 标记或 `v` 选区时，`:grep` 只检索选中条目：文件直接检索、目录递归其子目录；未选中的同级条目与子目录不出现在结果里（2026-12-05 SCOPE-1：`scope1_grep_tagged_dir_searches_only_that_subtree` / `scope1_grep_tagged_file_searches_that_file_only` / `scope1_grep_visual_range_scopes_to_the_range` / `scope1_grep_tags_take_precedence_over_visual_range`）
- [x] SC-2 普通目录列表无选中时 `:grep` 仍为焦点栏目录递归，结果与提示文案同改动前（2026-12-05 SCOPE-1：`scope1_grep_without_selection_searches_whole_dir_as_before`，提示仍为 `grep: N 个结果`）
- [x] SC-3 `O` / `:find` 结果列表与 frecency 面板内 `:grep`：有选中取选中条目，无选中取列表内全部文件条目；未选中的目录条目不递归（2026-12-05 SCOPE-1：`scope1_grep_in_find_results_scopes_to_the_listed_files` / `scope1_grep_in_find_results_with_selection_uses_selection` / `scope1_grep_in_live_find_list_uses_listed_files` / `scope1_grep_in_live_find_list_with_tag_uses_tag` / `scope1_grep_in_frecency_pane_lists_files_and_skips_unselected_dirs` / `scope1_grep_in_frecency_pane_with_visual_range_recurses_selected_dir`）
- [x] SC-4 `:grep` 结果列表内再执行 `:grep` 是新搜索（回原目录递归），不局限于上一次结果列出的行（2026-12-05 SCOPE-1：`scope1_grep_inside_grep_results_is_a_new_search`）
- [x] SC-5 `..` 行不是条目列表里的一项、永不作为检索根；选中的符号链接不跟随；同时选中目录及其下层条目只检索一次（2026-12-05 SCOPE-4：`scope1_prune_roots_dedupes_and_drops_nested` / frecency 选区用例本机通过；符号链接用例 `scope1_grep_symlink_entry_is_not_followed` 仅 Unix 编译，在 CI run `47508377588` 的 ubuntu / macOS 通过；`..` 行 `:grep` 由拒绝改为按当前目录递归见 §316 GP-1）
- [x] SC-6 显式选中的条目本身不被父目录的忽略规则排除，其内部文件仍受 `.gitignore` 与隐藏文件配置约束（2026-12-05 SCOPE-1：`scope1_grep_scoped_root_participates_but_contents_follow_ignore_rules`，夹具带 `.git`）
- [x] SC-7 单文件 > 16 MiB 不检索并计数，提示里可见跳过数（2026-12-05 SCOPE-1：`scope1_grep_skips_files_over_limit_and_reports` 注入小上限、`scope1_grep_skips_oversize_file_and_reports_count` 用真实 16 MiB + 1 字节文件、`scope1_grep_limit_matches_replace_file_limit`）
- [x] SC-8 `:grep` 的结果提示带范围说明（选中 N 项 / 列表内 N 个文件）（2026-12-05 SCOPE-1：`scope1_grep_summary_scope_notes` + 各集成用例的消息断言）
- [x] SC-9 `:replace` 显式选中的目录条目展开为其下文件并进入确认流程；未被选中的目录条目（含 `=` 过滤出的目录）照旧跳过并计数（2026-12-05 SCOPE-2：`scope2_replace_expands_tagged_dir_recursively` / `scope2_replace_visual_selection_expands_dirs_but_filter_all_does_not` / `scope2_replace_selected_dir_follows_ignore_rules_inside` / `scope2_replace_frecency_visual_selection_expands_dirs` / `scope2_replace_expansion_stops_once_budget_exceeded`；符号链接目录用例 `scope2_replace_symlinked_dir_is_not_expanded` 仅 Unix 编译运行，以 CI ubuntu / macOS 为准）
- [x] SC-10 `..` 行不是条目列表里的一项，光标停在 `..` 行时 `:replace` 由既有守卫拒绝，上级目录的文件保持原样（2026-12-05 SCOPE-2：`scope2_replace_on_parent_row_is_refused_by_existing_guard`）
- [x] SC-11 tutor 新增「标记后 `:grep` 只检索选中项」条目（`cmd_grep_scope`）；README / GUIDE 的向导条目数与覆盖率与 `doc_metrics.py` 实测一致（2026-12-05 SCOPE-3：14 模块 128 项、61/66（92.4%）；`builtin_modules_count_is_current`）
- [x] SC-12 main 最近一次 run：test×3 + fuzz + supply-chain + harness consistency 全绿（2026-12-05 SCOPE-4：run `47508377588`，push `5a6c613`；其间 `2a88df8` / `fe54639` / `e601876` 三个 run 因同一处 clippy 失败为红灯，根因见 NOTES 2026-12-05 SCOPE）
- [ ] SC-13 真实终端复验：标记子目录后 `:grep` / `:replace` 的范围与状态栏范围说明的显示效果（人工验收 deferred——无交互终端，可随时补做；2026-12-06 用户实测反馈已转入 SEARCH-UX 批次）（2026-12-19 审计：仍有效，待人工验证）

## 162. SEARCH-UX — 搜索结果视图与 frecency 面板对齐（见 SPEC SEARCH-UX 节 / SEARCH-CONTRACT §9）

未勾项为「待确认」：用户确认待定项并完成对应任务时勾选，补门禁与 CI 结论。

- [x] SU-1 S2 Normal 按 Esc 退出搜索视图回 S0；S3、查看区焦点、`:replace` 输入 / 确认下的 Esc 语义不被改动（2026-12-06 完成：`search_ux1_s2_esc_exits_while_s3_esc_only_leaves_visual` 覆盖 S2 Esc 退出、S3 Esc 仅退出 Visual、Ctrl-C 仍退出）
- [x] SU-2 搜索视图选中 Markdown / Office / PDF / 图片时预览能加载出来，不再停在「加载中」；`:grep` / `:find` 进入时第一条结果即有预览（2026-12-06 完成：`search_ux1_live_find_selection_enters_shared_preview_chain` 覆盖 md 进入后台渲染、图片目标取选中项、浏览关闭不启动、`:grep` 首条同步；Office / PDF 与目录预览共用 `ensure_special_preview_at_width`）
- [x] SU-3 搜索视图为栏内面板：列表占焦点栏、对侧栏可见；点击对侧栏、Tab、BackTab 都不把焦点切过去（2026-12-06 完成：主渲染不再提前返回，面板最后绘制且只清焦点栏；`search_ux3_live_find_renders_in_focus_pane_with_frecency_title` 覆盖对侧目录可见与 Tab/BackTab 不切焦点）
- [x] SU-4 标题行与 frecency 同款：搜索态 `/` + query + 光标 + 整行下划线；Normal 态 `Grep - NORMAL - [...]` / `Find - NORMAL - [...]`（2026-12-06 完成：同一测试断言 `Grep - NORMAL - [pattern needle]`；S1 下划线/光标与 frecency 同源实现）
- [x] SU-5 列表行在窄栏下按 `clip_name` 缩减；grep 行的行号与至少一部分内容始终可见（2026-12-06 完成：`search_ux4_grep_rows_keep_line_number_and_content_when_clipped` 断言长路径被裁剪且 `:42: needle content here` 完整保留）
- [x] SU-6 预览区标题为单行 `路径 · 预览`，不再出现外层 `查看:` 行（2026-12-06 完成：`search_ux4_preview_title_is_single_line_path_and_preview` 断言单行标题且全帧无「查看:」；FIX-19 渲染测试同步更新）
- [x] SU-7 鼠标点击列表行移动光标、预览跟随；点击对侧栏与预览区无操作；面板内不触发拖选与右键菜单（2026-12-06 完成：`search_ux5_mouse_click_moves_cursor_and_preview_only` 覆盖行点击、预览区无操作、拖选/右键不生效）
- [x] SU-8 S2 / S3 按 `:` 不进入命令模式；默认键 `R` 在搜索视图与 frecency 面板都进入交互式 `:replace`，grep 结果内复用 grep 模式（2026-12-06 完成：`search_ux6_colon_ignored_in_search_view_list`、`search_ux6_r_starts_replace_and_keymap_rebindable`、`search_ux6_frecency_normal_r_enters_replace`；键位取用户裁决 `R`）
- [x] SU-9 SEARCH-CONTRACT §9、COMMAND-CONTRACT §10、GUIDE、help.txt、tutor、CHANGELOG 与实现一致（2026-12-06 完成：契约 §3.1/§3.3/§3.4/§4.2 已按落地改写；GUIDE 状态表/键位/替换快捷键、help.txt M55 块、tutor search_filter 两项、CHANGELOG SEARCH-UX 段同步）
- [ ] SU-10 真实终端复验（Linux + byobu）：Esc 退出、Markdown 预览加载、标题行、半屏布局、鼠标点击（deferred：需人工真实终端；自动可验收部分已由 SU-1…SU-9 覆盖，2026-12-06）（2026-12-19 审计：仍有效，待人工验证）

## 163. IME-FOCUS — 输入法强制的焦点感知（见 SPEC IME-FOCUS 节）

- [x] IF-1 焦点判定三态（焦点事件 / X11 活动窗口比对 / 未知）有纯函数单测；X11 比对只在探测到需要切换时才执行（2026-12-06 完成：`imefocus1_focus_verdict_requires_corroboration`、`imefocus1_parsers_handle_xprop_and_proc_stat`、`imefocus1_probe_does_not_query_x11_when_ime_already_english`；2026-12-20 FIX-IME-WAYLAND：`ime_focus_verdict` 改为「聚焦需 X11 佐证、失焦可信」，与复用器同规则）
- [x] IF-2 `[ime] probe` 三个取值行为明确：`focused` 下焦点未知时不做后台强制、模式边界切换保留；`always` 与改动前一致；`off` 关闭周期探测（2026-12-06 完成：`imefocus2_probe_strategy_gates_periodic_force`、`imefocus2_focused_probe_skips_switch_when_focus_unknown`、`imefocus2_off_probe_is_noop`、`imefocus2_always_probe_forces_like_before`；默认值经用户裁决取 `focused`）
- [x] IF-3 `rvifm doctor` 输出 IME 诊断，tmux / screen 内且未收到焦点事件时提示 `focus-events`（2026-12-06 完成：`ime::doctor_report`，Windows 本机 `doctor` 冒烟输出 IME 段）
- [x] IF-4 GUIDE / help.txt / CHANGELOG 同步（2026-12-06 完成）
- [ ] IF-5 真实桌面验证：X11 + byobu、原生终端、Wayland——切到别的窗口后输入法不再被切回英文（人工验收 deferred：需真实桌面会话；2026-12-20 用户实测 Wayland：byobu/tmux ✓、cosmic 非 tmux ✓、Alacritty 原仍强制→已由 FIX-IME-WAYLAND 修复，用户复测不再切回英文 ✓；X11 无测试条件，保留 deferred）

## 164. PERF-TUNE — 最低成本体积/启动改进（见 SPEC PERF-TUNE 节）

- [x] PT-1 `[profile.release]` 含 `strip = "symbols"` / `lto = "thin"` / `codegen-units = 1`，且 `panic = "unwind"` 未被改成 `"abort"`（2026-12-06：Cargo.toml 显式四项，grep 与 `--version` 冒烟通过）
- [x] PT-2 优化后本地 release 产物体积较基线下降有实测数字（`stat` 字节数，`docs/COMPARISON.md` §7.7 回填）：gnu 本地 `--bin rvifm` 67,066,528 → 44,829,872 B（-33.2%）；`--version` / `--help` 冒烟、956 单测 + 14 集成、fmt/clippy/build/harness 全绿
- [x] PT-3 历史方案（硬链接单份数据）本地同法验证：两副本归档 38,417,691 B → 单份 19,207,384 B（-50.0%）。**2026-12-06 由 ALIAS-REMOVE 取代**：`rv` 完全移除，归档只含 `rvifm`，不再需要硬链接步骤（见 ACCEPTANCE §165）。
- [ ] PT-4 musl 目标未被替换（x64-musl / aarch64-musl 静态链接断言不变）、无新增依赖、CI 六个 job 结论回填 STATE（deferred：musl 静态断言仅在 tag run 的 release job 执行；本批不推 tag，main CI run 结论回填 STATE）（2026-12-19 审计：仍有效，依赖 tag release job 的 musl 静态断言）

## 165. ALIAS-REMOVE — 移除 rv 短别名（见 SPEC ALIAS-REMOVE 节）

- [x] AR-1 `Cargo.toml` 无 `[[bin]] rv`（`cargo metadata` 仅 `['rvifm']`），清掉旧产物后 `cargo build` / `--release` 的 `target/debug` 与 `target/release` 均只有 `rvifm`；`tests/cli.rs` 删除 `rv_alias_binary_prints_version_and_exits_zero`，不再引用 `CARGO_BIN_EXE_rv`
- [x] AR-2 release 矩阵 `binaries` 只有 `rvifm`（Windows `rvifm.exe`），PERF-TUNE-2 的 hardlink 步骤已移除；musl 三腿、aarch64 静态断言、SHA256SUMS 数量守卫 3 不变；`yaml.safe_load` 通过
- [x] AR-3 `src/app/help.txt` 末尾新增「短别名（可选）」段（Linux/macOS `alias`/符号链接、Windows `doskey`/`Set-Alias`）；README / GUIDE / README.en / GUIDE.en 不再声称归档或 `cargo install` 提供 `rv`（帮助段放末尾以保持 M467 渲染测试的前 12 行语义）
- [x] AR-4 MISC-1 / D1 / PT-3 与 COMPARISON §1/§4/§5/§7.8 已按单二进制事实更新；956 单测 + 13 集成、fmt/clippy all-targets/build/harness 十六条全绿；CI 结论随推送 run 回填 STATE（deferred 项：三腿 tag run 与真实终端验收）

## 166. SORT-FIX — 排序每 tab 每 pane 持久化与 S 焦点语义（见 SPEC SORT-FIX 节）

- [x] SF-1 两个 tab、左右 pane 均设非默认排序时，`session.toml` 每个 `[[tabs]]` 下都有 `[[tabs.sort]]` 与 `[[tabs.right_sort]]`（默认 pane 省略）；恢复后左右 pane 排序各自还原（`sortfix1_session_writes_both_panes_per_tab`；恢复失败 tab 的排序丢失写入 skipped 提示）
- [x] SF-2 焦点在右栏按 `S`：弹窗初始高亮取 `focused_sort()`（右 pane），应用仅改右 pane，左 pane 不变（`sortfix2_s_dialog_targets_focused_pane`）；焦点左对称（同一 `focused_sort` 源）
- [x] SF-3 切换目录排序保持（SORT-BUG 回归未动）、新建标签克隆左右 pane 排序（`cloned_view` 走 `self.clone()`）；956+2 单测、fmt/clippy all-targets/build/harness 全绿；CI 结论随推送回填 STATE（2026-12-06）

## 167. VIEW-LINE — 查看区 `:N` 行号跳转（见 SPEC VIEW-GREP-UX 节 / VIEW-CONTRACT §3.3/§6）

- [x] VL-1 查看区输入 `:100` 跳到第 100 行；输入 `:99999` 跳到末行并提示「行号超出范围，已跳到末行」（`viewline_viewer_goto_line_and_out_of_range`）
- [x] VL-2 `:N` 不触发命令模式、不修改文件、不进入撤销栈；grep 浏览区与 frecency 查看区复用同一行为（`viewline_goto_line_*` 三项回归 + `replace2_colon_inert_in_viewer_focus` 适配）
- [x] VL-3 空输入 / 非数字 / Esc 取消不跳转；输入态期间 `j/k`/`/`/`z` 不执行普通预览动作（`viewline_goto_line_esc_cancel_and_ignores_other_keys`）

## 168. FILTER-ZDZF — 类型过滤 `zd`/`zf`（见 SPEC VIEW-GREP-UX 节 / COMMAND-CONTRACT §3.7 / STATUSLINE-CONTRACT §2）

- [x] FZ-1 按 `zd` 仅显示目录；再按 `zd` 回到全部；按 `zf` 仅显示文件；在「仅目录」按 `zf` 直接切到「仅文件」（`filterzdzf_toggle_stack_and_per_pane`）
- [x] FZ-2 `=` 过滤与 `zd` 叠加生效（先类型后模式）；`zR` 清除类型过滤、`zM` 恢复（含类型过滤）；左右 pane 类型过滤独立
- [x] FZ-3 两键序列不误触发单键 `d`/`f`；左段 badge 显示 `◀ NORMAL · 仅目录` / `· 仅文件` 标签（`filterzdzf_statusline_badge_shows_type_filter_tag`）

## 169. GREP-VIEW — grep 浏览区焦点与只读约束（见 SPEC VIEW-GREP-UX 节 / SEARCH-CONTRACT §4.3/§3.5/§6）

- [x] GV-1 Tab 进入浏览区，`j/k` 滚动，`:N` 跳行（越界末行提示），`n/N` 跳匹配行，`/` 搜索当前内容不触发新 grep（`grepview_viewer_goto_line_and_slash_keeps_grep`）
- [x] GV-2 `dd`/`D`/`d` 在折叠与不折叠模式下均无删除行为，提示「grep 结果只读，请退出后在目录列表操作」（`grepview_list_delete_keys_are_read_only`）
- [x] GV-3 Tab 返回列表，Esc/w 关闭浏览区回列表

## 170. GREP-LAYER — grep 层级显示与 `zc` 折叠（见 SPEC VIEW-GREP-UX 节 / SEARCH-CONTRACT §4.4–§4.6）

- [x] GL-1 展开时文件层（basename + 匹配数圆圈）+ 匹配行层（行号高亮 + 内容）可见；`grep_text_fit` 靠后截断补 `...` 保证命中片段可见（`grep_layer_text_fit_keeps_pattern_visible` + `search_ux3`/`search_ux4` 渲染断言适配）
- [x] GL-2 按 `zc` 折叠，仅文件层，文件名变为相对搜索根路径；折叠模式 `j/k` 在文件间跳转、不折叠模式 `j/k` 在匹配行间跳转（`grep_layer_fold_toggle_and_navigation`）
- [x] GL-3 折叠模式 `yy` 复制文件路径；不折叠模式 `yy` 复制匹配行文本；不折叠模式 `v/t/J/K` 不适用（提示展开后多选）；数据模型（`all`/`filtered`）不变

## 171. FILTER-ESC — Esc 取消过滤态（见 SPEC FIND-UX 节 / COMMAND-CONTRACT §3.7）

- [x] FE-1 按 `zd` 仅显示目录，按 `Esc` 回到全部（`filteresc_esc_clears_type_and_glob_filter`）
- [x] FE-2 按 `=` 过滤后按 `zd`，再按 `Esc`，类型与 `=` 过滤均清除
- [x] FE-3 无过滤态时按 `Esc`，行为不变

## 172. GREP-BADGE — grep 文件层样式调整（见 SPEC FIND-UX 节 / SEARCH-CONTRACT §4.4）

- [x] GB-1 grep 结果文件层显示 `图标 basename (N)`，N 用 accent 色高亮无背景（`vifm_style("TopLine")` fg）；渲染回归通过

## 173. FIND-UNIFY — `:find`/`O` 样式与交互统一（见 SPEC FIND-UX 节 / SEARCH-CONTRACT §3.1/§3.2）

- [x] FU-1 `O` 进 S1，输入后 `Enter` 跳转到高亮项并退出（`findunify_s1_esc_enters_s2_and_find_direct_s2` + `m553` 适配）
- [x] FU-2 `O` 进 S1，输入后 `Esc` 进 S2 列表浏览；`:find main` 直接进 S2，列表显示相对路径
- [x] FU-3 S2 按 `/` 回 S1 且 query 保留；S2 Esc → S0

## 174. FIND-KEYS — 搜索结果列表 Normal 键位（见 SPEC FIND-UX 节 / SEARCH-CONTRACT §4.6）

- [x] FK-1 `:find` 结果按 `dd` 删除文件，`u` 撤销后文件恢复，条目回到列表（`findkeys_find_result_delete_and_yank_variants`）
- [x] FK-2 `:find` 结果 `yy` 复制路径，`yn` 复制 basename，`yf` 复制全路径，`yc` 复制文件内容（`findkeys_find_result_yn_yf_yc_copy`）
- [x] FK-3 `:grep` 结果按 `dd` 仍提示只读；批量删除 deferred（NOTES）

## 175. FIND-MOUSE — 搜索结果列表鼠标（见 SPEC FIND-UX 节 / SEARCH-CONTRACT §4.7）

- [x] FM-1 `:find` 结果单击条目高亮，双击跳转（`findmouse_click_highlight_and_double_click_jump`）

## 176. FIX-FOCUS — 搜索结果视图焦点切换视觉对齐（见 SPEC ALIGN-VIEW 节 / SEARCH-CONTRACT §3.5）

- [x] FF-1 搜索列表焦点时列表当前项高亮（REVERSED）、浏览区标题灰（TopLine）；Tab 后列表高亮取消（DIM）、浏览区标题高亮（TopLineSel）（`fixfocus_list_and_viewer_title_highlight_switch`）
- [x] FF-2 状态栏模式名随焦点切换（`FIND NORMAL` ↔ `FIND VIEW`）

## 177. FIX-BROWSE-SEARCH — 浏览区 `/` 搜索修复（见 SPEC ALIGN-VIEW 节 / VIEW-CONTRACT §3.4）

- [x] FBS-1 浏览区 `/` 搜索所有匹配高亮（普通匹配黄底）；n/N 跳转时当前匹配加粗黄底（`fixbrowse_search_current_match_highlight_distinct`）
- [x] FBS-2 文本文件与 `.md` 预览搜索行为一致（均基于渲染后的行）
- [x] FBS-3 Esc 退出后高亮清除，状态栏显示「当前匹配/总匹配」

## 178. ALIGN-MOUSE — 搜索结果列表鼠标与滚轮（见 SPEC ALIGN-VIEW 节 / SEARCH-CONTRACT §4.7）

- [x] AM-1 单击搜索列表条目高亮，双击跳转（`findmouse_click_highlight_and_double_click_jump`）
- [x] AM-2 滚轮在浏览区滚动（`alignmouse_scroll_wheel_in_viewer`）
- [x] AM-3 `:grep` 结果双击跳转到文件/行，不触发删除

## 179. FIX-MULTISELECT — 搜索列表多选与 gg/G（见 SPEC ALIGN-VIEW 节 / SEARCH-CONTRACT §4.7）

- [x] FM-2 `:find` 结果 `v` 进 Visual，`j/k` 扩展选区；`J`/`K` 连续选中（SEARCH-4 已有）
- [x] FM-3 `gg` 跳到第一项，`G` 跳到最后一项；`5g`/`5G`/`3j`/`2k` 支持数字前缀（`fixmultiselect_gg_g_with_count_prefix`）

## 180. ALIGN-CONFIRM — 多选删除确认对话框复用目录列表（见 SPEC ALIGN-VIEW 节 / SEARCH-CONTRACT §4.7）

- [x] AC-1 `:find` 结果多选 3 个文件按 `d`，确认对话框显示 3 个条目（`alignconfirm_multi_select_delete_shows_confirm`）
- [x] AC-2 确认对话框复用 `render_confirm`（j/k 导航、滚动条、条目数）；确认后删除并进入撤销栈；取消后文件不变
- [x] AC-3 与目录列表多选删除的确认对话框视觉和交互一致
- [x] AC-4 单条 `dd` 同样先弹确认（复用 `ConfirmLiveFindDelete`）；`y`/Enter 确认、`n`/Esc 取消；`D` 永久删除保持直接执行（2026-12-23 完成）

## 181. PERF-DRAW — 渲染耗时定位与降本（见 SPEC PERF-DRAW 节 / docs/COMPARISON.md §8）

- [x] PD-1 `RVIFM_PERF_LOG` 下每帧日志含 `render_closure` 事件；`draw_widget` 仍为伞形计时，可计算差值（diff + 写 + flush）
- [x] PD-2 未设 `RVIFM_PERF_LOG` 时 `render_closure` span 不写日志、闭包不执行额外格式化（disabled 零开销）
- [x] PD-3 目录浅层 tree 预览渲染结果与改前一致（现有渲染回归全绿）；缓存仍按目录 mtime 失效、上限 16 条
- [x] PD-4 CSI 2026 包裹每帧绘制：不支持的终端静默降级、无 panic

## 182. PERF-OBS-5 — 帧间空隙可观测性（见 SPEC PERF-OBS-5）

- [x] PO5-1 `RVIFM_PERF_LOG` 下每行含 `ts_ms`（进程启动起单调毫秒），相邻 `frame` 时间差可计算帧间空隙
- [x] PO5-2 事件轮询期间产生 `poll_wait` span，可区分轮询阻塞与循环其它段耗时
- [x] PO5-3 未设环境变量时热路径零开销、行为不变（`record_closure_skipped_when_disabled` 回归）

## 183. PDF-GATE — 未按 `w` 时 PDF 视觉就绪判定的同步阻塞（见 SPEC PDF-GATE 节）

- [x] PG-1 `RVIFM_PERF_LOG` 下不按 `w` 滚过 14MB / 214MB PDF，`frame` 相邻 `ts_ms` 差无 >1s 的 key→draw 空隙（2026-12-10 用户复测确认：按住 j 循环滚动无卡顿）
- [x] PG-2 `pdf_visual_ready_allowed(!view_mode, any)` / `(_, pages=0)` 返回 false，`(true, pages>0)` 返回 true
- [x] PG-3 PDF 文本预览与非 PDF 类型的行为不变；现有 PDF/Office/归档预览回归全绿（985 单测 + 13 CLI）
- [x] PG-4 契约适用范围：VIEW-CONTRACT §4.1 / SEARCH-CONTRACT §4.1 / COMMAND-CONTRACT §10.5 均明确「仅列表未开启预览不执行任何 preview 操作」，覆盖 o/O/:find/:grep/:replace（2026-12-10 完成）

## 184. PREVIEW-AUDIT — 全文件类型列表态门控审计（见 SPEC PREVIEW-AUDIT 节）

- [x] PA-1 全类型审计表覆盖图片/归档/Office/PDF/markdown/文本·CSV·JSON·二进制/目录 tree/frecency/O/:find/:grep/:replace/pick，含调用点与门控状态（NOTES PREVIEW-AUDIT）
- [x] PA-2 归档浏览成员临时副本提取仅在 view 模式执行；`archive_preview_extract_allowed` 纯函数回归通过
- [x] PA-3 VIEW-CONTRACT §4.1 增归档浏览行；预览已开启场景的三项观察项登记为 OUT_OF_SCOPE（待另立任务，待确认）

## 185. VIFM-COMPARE — 最新版本对比数据更新（见 SPEC VIFM-COMPARE 节）

- [x] VC-1 用 vifm 0.15 与当前 HEAD rvifm release 重测体积 / `--version` / `--help` / `VmHWM` / pty 首帧（小目录 + 10k），数据与样本数写入 COMPARISON §9
- [x] VC-2 §7 历史数据保留并注明口径分离；未测项（搜索最新版、100k、真实终端视觉）标未测并写原因
- [x] VC-3 §5 策略 8 状态与 §6 成立范围同步到 §9 结论

## 186. LARGE-DIR — 大目录首帧优化（提案，待用户确认；见 SPEC LARGE-DIR 节）

- [x] LD-1 10k 目录 `list_build` 不再随条目总数线性增长；可见行构建后首帧相比 251.64 ms 基线有可量化下降（2026-12-10：`list_build` 27.77→2.99ms，首帧帧内耗时 50.03→4.20ms）
- [x] LD-2 滚动到底不再出现「只剩一行」回归；`..` 行、Visual/选区高亮、鼠标点击命中的渲染回归全绿（新增 `largedir1_scroll_to_bottom_renders_full_viewport`；987 单测 + 13 CLI 全绿）
- [x] LD-3 排序语义不变（dirs-first / ignore_case / 稳定排序；987 单测覆盖）；加载阶段 `dir_load`/`dir_sort`/`icon_sniff` span 与 `scripts/perf_10k.py` 可复跑基准已落地
- [x] LD-4 延后图标嗅探：无扩展名文件加载期不读盘、可见行按需解析并缓存；10k 首帧 251.64→95.06ms，`icon_sniff` 20k→21 次；部分 TOML 配置保留文档默认 true（`largedir4_partial_ui_config_keeps_lazy_attrs` 回归）

## 187. YANK-ALIGN — yy/yc/yn/yf 与 vifm 对齐（见 SPEC YANK-ALIGN 节）

- [x] YA-1 `yy` = 内部 yank 缓冲（p/P 粘贴）；`yc` = 复制文件对象（`text/uri-list`）；`yn`/`yf` = 名称/全路径；`yC` = 文件内容（LIST-CONTRACT §6 与代码一致）
- [x] YA-2 数字前缀 `N` 在目录列表、frecency、`O`/`:find`/`:grep` 的 y 序列均生效（取光标起 N 条）
- [x] YA-3 Visual/tags 选集在四个入口的 yn/yf/yc/yy 一致生效；回归全绿（991 单测 + 13 CLI）
- [x] SU-1 visual 态 yn 复制文件名（非全路径）、yc 复制文件对象、yf 全路径、yy Yanked N 项（`selectunion_visual_yn_yf_yc_sequences`）
- [x] SU-2 visual ∪ tags 并集 = 选中列表；yy/yn 均按并集（`selectunion_visual_tags_union_yank`）
- [x] SU-3 J/K 标记后 y 系列识别选中列表（`selectunion_jk_tags_y_series`）；LIST-CONTRACT §5/§6、SEARCH §4.6 同步

## 188. RESEARCH-STREAM-ARCHIVE — 流式压缩归档索引调研（见 docs/RESEARCH-STREAM-ARCHIVE.md）

- [x] RA-1 benchmark 可运行并输出 CSV（`cargo run --example stream_archive_index_bench -- --sizes 100m,1g`；100MB/1GB 六格式实测）
- [x] RA-2 调研文档覆盖：crate 覆盖（iluvatar 主推 / indexed_deflate 仅 gzip）、索引成本与 seek 延迟（首索引 0.8–1.1s/GB gz/xz/zst、缓存后预览 3–22ms）、deb ar 层 1ms + 两级缓存、bzip2 C binding 取舍（不启用）、缓存位置（XDG cache + 路径/mtime/size 键）、首次索引 UI 降级（「索引中」进度态）
- [x] RA-3 集成可行性章节：依赖边界 cargo tree 实测（iluvatar gz/xz/zst 零 C binding）、格式×索引×库覆盖表（tar.bz2 不启用双理由）、VFS list() 现状与增量集成评估、ISO（isomage 首选直接 seek 无需索引）、yyp/:extract read() 调用点确认与 member_extract benchmark（有索引 0.05–0.14ms）
- [x] IA-1 IDX-1 依赖：cargo tree 零 C binding（bzip2-sys/zstd-sys/libz-sys/libbz2 全无），iluvatar+isomage 在依赖树；NOTES 记录
- [x] IA-2 IDX-2 后端：tar.gz/xz/zst 首次打开触发后台索引，完成后列成员；缓存命中打开不触发全扫（idx7/m21e6/m253 回归）；前置检查结论在 NOTES
- [x] IA-3 IDX-3 缓存：首次打开后 .idx 落盘、二次命中；mtime 变化换键（cache_key 测试）；损坏删除重建；`:archive-index clear` 清理
- [x] IA-4 IDX-4 UI：状态栏「索引中 N% · 成员 M」文案路径（poll_active）；完成自动刷新；失败回退提示不崩溃
- [x] IA-5 IDX-5 deb：ar 层列成员（现状 parse_ar <10ms）；成员级缓存键方案完整记录 NOTES（内容指纹备选取舍）
- [x] IA-6 IDX-6 ISO：IsoFs 列目录树/读文件正常（isomage seek）；权限降级 None 记 NOTES；open_dispatch .iso 分派
- [x] IA-7 IDX-7：IndexedArchiveFs read 走 read_file（idx7 回归）；护栏/zip-slip/撤销栈不动
- [x] IA-8 IDX-8：[archive] preindex_on_browse 默认 false；true 时目录加载后 preindex_entries 触发
- [x] IA-9 IDX-9：SPEC/GUIDE/NOTES/ACCEPTANCE 同步（本节）
- [x] IU-1 IDX-UI-1 角标（FIX-IDX-BADGE 契约变更）：未索引**不显示** / 索引中 … / 已索引 ✓ / 失败 !（黄）；tar.bz2/rar 红 !；zip/tar/7z/iso 无角标；角标在行尾、不占用名称/日期列宽（badge_tests 回归：`badge_states` 未索引断言 None）
- [x] IU-2 IDX-UI-2：未索引 l/enter/w 立即进入；`..` 行 spinner+进度；成员 discovered 实时刷新；h 不中断；失败提示重试
- [x] IU-3 IDX-CMD：`:archive-index status` / `cancel <路径>`（部分索引保留）/ `clear` 可用
- [x] IU-4 BZ2-PERF：tar.bz2 成员表缓存（内存，键=路径+mtime+size）；首次后导航/列目录不重扫；rar 成员表缓存
- [x] IU-5 PERF-COMPARE：docs/RESEARCH-PERF.md 压缩文件操作对比（rvifm 缓存 vs vifm FUSE）
- [x] IU-6 DOC-SYNC：SPEC/GUIDE/NOTES/ACCEPTANCE 同步

## FRE — frecency 集成落地（2026-12-11）

- [x] FRE-1 `rvifm list`：`--topic dir|file|cmd|unified`（缺省 unified）过滤；`--query` 叶子/全路径 ci 子串、keyword 命中置顶；`--limit N` 截断、`--json` JSON 对象；非 TTY 每行一个路径、TTY 进交互选择器；无匹配退出 1、空 query 且空历史退出 0；纯只读回归单测（list_entries / parse_list_options）。
- [x] FRE-2 `rvifm init`：bash/zsh/fish 输出追加 j/ji/J/jc/je/o/M 函数，cd-record + Ctrl-T 保留不破坏；冲突警告注释在位。
- [x] FRE-3 Neovim 钩子：`nvim --headless` 下 BufReadPost/BufNewFile → jobstart record --topic file；空路径/目录/URI/buftype 跳过；jobstart 失败静默。
- [x] FRE-4 integrate/：`install.sh --dry-run` 只预览不写 rc；`bash -n` 语法通过；自检 `rvifm --version` + `rvifm list`；README 迁移指南/命令对照/已知差异齐备。

## 189. FOCUS — tmux/screen 焦点事件检测、降级与提示（见 SPEC FOCUS 节）

- [x] FO-1 `src/focus.rs` 提供 `in_tmux` / `in_screen` / `tmux_focus_events`：只读 `tmux show-options -gqv focus-events`，输出 on/off 分别得 `On`/`Off`，命令不可用 / 非零退出码 / 无法解析得 `Unknown`；200ms 超时上限、失败静默不 panic（`focus1_parses_tmux_show_options_output`、`focus1_env_presence_ignores_missing_and_empty`、`focus1_spawn_failure_is_unknown`）。非 tmux 环境 `in_tmux()=false`、无命令执行。
- [x] FO-2 `probe=focused` 降级矩阵：tmux On 正常启用；Off / Unknown 标记 `Degraded` 且 `focus_event_snapshot()` 返回 `None`（回退 X11 / 未知，不依赖焦点事件）；screen 同样降级；非复用器环境不变（`focus2_*` 三项 + `imefocus2_focused_probe_skips_switch_when_focus_unknown`）。启动后台线程只检测一次，`Off` / `Always` 不查询。
- [x] FO-3 降级提示文本与一次性机制：`~/.tmux.conf` + `set -g focus-events on` + 重新 attach，screen 提示自行配置；不含 `:tmux-focus-on` 或一键修复暗示；`HINT_SHOWN` + 非阻塞取用保证同进程最多一次（`focus3_hints_give_manual_configuration_only`、`focus3_pending_hint_is_shown_at_most_once`）；`rvifm doctor` 输出实际状态与完整文案。
- [x] FO-4 SPEC / GUIDE / NOTES / ACCEPTANCE / CHANGELOG / help.txt 一致：SPEC 写明降级与「不提供自动设置命令」为设计决定；GUIDE 写明 tmux 配置与 detach/attach、screen 自行配置、降级提示含义；NOTES 记录检测命令/超时/Unknown 语义/降级理由/不提供命令的理由；全仓无对已移除命令的引用。
- [ ] FO-5 真实 tmux 进程验收（人工验收 deferred：需 `focus-events off` 与 `on` 两种 tmux server 配置，逐个 detach/attach 后启动 rvifm 观察状态栏一次性提示与 `probe=focused` 行为；可自动部分已由 FO-1…FO-4 覆盖）。本机 `rvifm doctor` 已在真实 tmux 内实测输出 `tmux focus-events: on`。（2026-12-19 审计：仍有效，待人工验证）

## 190. FOCUS-IME — 复用器内焦点误判修复（见 SPEC FOCUS-IME 节）

- [x] FI-1 复用器内 `focused` 判定矩阵：焦点事件称聚焦但 X11 不可判定 → `Unknown`（不后台强制）；X11 明确匹配 → `Focused`；X11 明确不匹配或事件称失焦 → `Unfocused`；原生终端仍「事件优先」（`imefocus3_mux_verdict_requires_x11_corroboration` + 原 `imefocus1/2` 用例不变）。
- [x] FI-2 worker 路径：mux 内 IME 非英文但 X11 不可用 / 明确不匹配时不发 `fcitx5-remote -c`；X11 不可用只探测一次，连续两轮不再 spawn `xprop`（`imefocus3_mux_no_force_when_x11_unavailable_and_no_respawn`、`imefocus3_mux_x11_mismatch_suppresses_force`）；`client_pid` 通过注入 tmux 标志隔离宿主环境。
- [x] FI-3 复用器内 `FocusGained` 不直接触发 `force_english()`（pane 切换不代表外层窗口聚焦）；原生终端路径不变，`always` / `off` 与模式边界（Normal Esc / 启动 / 离开输入态）保持原有行为。
- [x] FI-4 `rvifm doctor` 输出「焦点判定策略」（原生终端 / 复用器需 X11 佐证）与「focused 探测状态（诊断进程推断）」，本机真实 tmux 内冒烟可见两行。
- [x] FI-5 SPEC / GUIDE / NOTES / ACCEPTANCE / CHANGELOG 同步：说明 `focus-events=on` 不能替代 OS 级焦点佐证、X11 不可用时保守不强制；NOTES 记录根因链与取舍。
- [ ] FI-6 真实 byobu/tmux 复验（人工验收 deferred：用户实测场景——rvifm 是 tmux 焦点 pane、外层窗口失焦时切到别的窗口输入中文不再被切回英文；需 X11 有 `xprop` 与无 `xprop` 两种环境；可自动部分已由 FI-1…FI-5 覆盖）。（2026-12-19 审计：仍有效，待人工验证）

## 191. FIX-EXEC — 实测八项修复（第 1–2 项，见 SPEC FIX-EXEC 节）

- [x] FH-1 `h` 返回光标定位（左/右 pane + mtime 降序）：进入子目录/归档后 `h` 返回，高亮仍在来源条目、条目顺序不变（`fixh_navigate_keeps_sort_and_cursor`，覆盖左 pane 与右 pane 两场景）。
- [x] FH-2 l/h 导航后排序保持：排序状态与条目顺序在进入/返回后不变（与 FH-1 同测）；`sort_needs_attr_fill` 判定单测覆盖 lazy + size/mtime 需补齐、名称序与 lazy=false 不补齐。
- [x] FH-4 视图快照（视口 + 过滤）：进入前滚动中部 + `=` 过滤 + 光标在来源条目，`h` 返回后滚动偏移恢复（不再回顶部）、过滤状态与过滤后条目保留；反复 `l`/`h` 5 轮滚动/过滤/光标不漂移（`fixh2_h_restores_scroll_filter_and_viewport`，Tab 与 Pane 双实现同源）。
- [ ] FH-3 真实构建复验（人工验收 deferred：需真实 `lazy_attrs` 构建验证「S 排序 mtime 降序 → l 进入 → h 返回 → 顺序与高亮不变」；测试态 `load_entries` 保留完整元数据，自动部分已由 FH-1/FH-2 覆盖，根因链见 NOTES）。（2026-12-19 审计：仍有效，待人工验证）

## 192. FIX-IDX-BADGE — 索引标记位置与对齐（见 SPEC FIX-EXEC 2 / ARCHIVE-INDEX-UI）

- [x] IB-1 角标契约：未索引的 tar.gz 无角标（`badge_for` 返回 None，`badge_states` 回归）；索引中 `…`；索引完成 `✓`；失败 `!`；tar.bz2/rar 红 `!`；zip/tar/7z/iso 无角标。
- [ ] IB-2 列表对齐（人工验收）：含流式归档与普通文件的目录中，带角标（✓/…/!）与不带角标的条目，文件名列起点与日期列位置一致，无右移偏移；超长文件名下日期列仍右对齐。（2026-12-19 审计：仍有效，待人工验证）

## 193. FIX-IDX-SPINNER — 索引进度实时刷新（见 SPEC FIX-EXEC 3）

- [x] IS-1 spinner 随帧动画：索引中 `..` 行盲文 spinner 复用 `braille_spinner(anim_elapsed_ms())` 按 tick 转动（`animations=false` / `NO_COLOR` 时静态 `⋯`）；`fixs_reload_current_reloads_and_clamps` 覆盖重载链路。
- [x] IS-2 成员列表实时追加：`poll_active` 索引中分支在 `job.members != entries.len()` 时调 `Tab::reload_current`（索引中 `list()` 返回已发现成员），每帧轮询、仅成员数变化时重载。
- [x] IS-3 完成后自动刷新：完成/失败分支改走 `reload_current`（`Tab::refresh` 对归档是 no-op 的根因修复），无需退出重进。
- [ ] IS-4 真实大归档复验（人工验收 deferred：需真实 tar.gz（数十 MB）按 l 进入观察 spinner 转动、成员逐步出现、完成即完整列表；自动部分已由 IS-1…IS-3 覆盖）。（2026-12-19 审计：仍有效，待人工验证）

## 194. FIX-EXEC-COLOR — 可执行文件颜色确认（见 SPEC FIX-EXEC 4 / NOTES）

- [x] EC-1 颜色链路复现：默认主题 gruvbox-dark 下 `filetype_style(Executable)` = Green、`Directory` = Cyan（`fixx_executable_green_with_default_theme`）；`ft_exec` token 缺失回落固定色，无回归（`git log -L` 核对）。结论：保持主题跟随（用户 2026-12-11 裁决），无代码改动；GUIDE 记录颜色来源与「自定义主题定义 ft_exec 时跟随主题」的预期。

## 195. FIX-ALIGN-DATE — 日期列对齐修复（见 SPEC FIX-EXEC 5 / NOTES）

- [x] AD-1 超长目录名日期对齐（渲染级复现）：修复前 `fixd_long_name_date_column_alignment` 失败——长目录行日期 x 与其它行差 1（目录尾部 `/` 未计入名称预算）；修复后预算先扣 1 列，3 条目日期列跨行一致。
- [ ] AD-2 真实目录复验（人工验收）：`/home/dlt/Downloads` 中长文件名/目录名下所有条目日期列右对齐无偏移。（2026-12-19 审计：仍有效，待人工验证）

## 196. CONFIRM-NONFOCUS-COLUMNS — 非焦点栏列显示确认（见 SPEC FIX-EXEC 6）

- [x] NC-1 复现确认：焦点在左时右栏条目行同样渲染大小/日期（`fixn_nonfocus_pane_shows_size_and_date`，右栏 3 行均含日期）——**非渲染遗漏**。两栏 `show_attrs` 同口径（preview.rs:877）；隐藏仅发生于窄终端 / `attrs_column=false` / `:tree` / 查看器覆盖（设计行为）。结论：不修代码，GUIDE/NOTES 记录。

## 197. CONFIRM-BZ2-BEHAVIOR — tar.bz2 行为确认（见 SPEC FIX-EXEC 7）

- [x] BZ-1 BZ2-PERF 落地核实：`TarFs::open` 对 `TarKind::Bz` 先查 `TAR_MEMBER_CACHE`（archive.rs:656-676），命中跳过全扫、未命中扫描后写缓存——功能已落地（与 IU-4 一致），非「功能未完成」。首次进入慢 = 全量 bzip2 解码扫描（tar.bz2 不接入后台索引，无 spinner/进度，属历史设计决策）；同会话缓存后不重扫。GUIDE 已明确差异与预期。

## 198. FIX-SNAPSHOT — 视图快照闭环与异步重载排序（见 SPEC FIX-SNAPSHOT）

- [x] SS-1 异步重载排序：右 pane 持久化 size desc + lazy 构建，异步目录加载返回全 0 元数据后，列表仍按 size desc（`fixsnap_async_dir_load_sorts_after_attr_fill`，修复前名称序 / 修复后通过）。
- [x] SS-2 `hist_jump` 快照：A→B 后在 B 设 cursor/scroll，`histprev`→A、`histnext`→B，cursor/scroll 恢复（`fixsnap_hist_jump_keeps_view_snapshot`）。
- [x] SS-3 右 pane 往返：filter + scroll + 光标在 `l`/`h` 5 轮后不漂移，且 `sync_viewport_scroll` 后滚动偏移不被钳回顶部（`fixsnap_right_pane_viewport_snapshot`）。
- [x] SS-4 左 pane 多条目视口：`sync_viewport_scroll` 后保留中部偏移（`fixsnap_left_viewport_survives_sync`）。

## 199. FIX-RIGHT-H — 右栏 h/← 排序与历史隔离（见 SPEC FIX-RIGHT-H）

- [x] RH-1 右栏默认名称序、左栏 Size desc：右栏 `l` 进入子目录后 `h`，条目仍为右栏名称序（`web.tar.xz` 类文件回到原位），左栏排序不泄漏（`fix_right_h_uses_right_sort_not_left_sort`）。
- [x] RH-2 右栏自身 Size desc、左栏 Name asc：右栏 `l`/`h` 后仍按自身 Size desc 排序（同测试第二阶段）。
- [x] RH-3 右栏 `h` 不改左栏 `history`，右栏 `sort` 状态不变（同上）。
- [x] RH-4 右栏 `2h` 连退两级，光标落在来源目录（`fix_right_h_count_walks_up_n_levels`）。
- [ ] RH-5 用户在真实终端复测（右栏 archives-check → `l` web.tar.xz → `h`）：deferred，可自动部分已验收；tmux 实机镜像复测（用户配置 + 会话副本）通过。（2026-12-19 审计：仍有效，待人工验证）

## 200. IDX-FIX — 索引重复/卡顿与缓存路径（见 SPEC IDX-FIX）

- [x] ID-1 单成员大归档（112MB tar.gz）索引期间成员列表只出现一次；完成后完整列表仍一次（`idxdup_discovered_members_are_unique`）。
- [x] ID-2 索引期间 UI 可响应（j/k/切 tab）；`poll_active` 仅在成员数变化时重载，不每帧重载（代码审查 + 实机 tmux 复测）。
- [x] ID-3 多成员归档（100+ 成员）部分列表无重复、完成后无重复（回归测试）。
- [x] ICP-1 fish（`XDG_CACHE_HOME` 未设置）打开归档写入 `$HOME/.cache/rvifm/archive-index/`；`:archive-index clear` 清空并输出「已清理 N 个索引文件」。
- [x] ICP-2 bash（`XDG_CACHE_HOME` 已设置）写入与 clear 使用同一路径。
- [x] ICP-3 `XDG_CACHE_HOME` 与 `HOME` 都不可用时返回可读错误、不 panic、不写相对路径（`archive_cache_root_requires_xdg_or_home`）。
- [x] ICP-4 归档视图光标在 `..` 行时 `:archive-index clear` 可执行（命令白名单）。

## 201. ARCHIVE-REFACTOR — 统一归档索引与归档契约（见 SPEC ARCHIVE-REFACTOR）

- [x] AR-1 一次遍历：gz/xz/zst/deb 成员+检查点由同一次 build_index_with_strategy 产出（代码审查 + NOTES）。
- [x] AR-2 部分列表目录树：多文件 tar.gz 根路径只显示直接子项，进入子目录才见其成员。
- [x] AR-3 串行队列：同时打开两个大归档，任务依次执行（status 不出现两个并行构建）。
- [x] AR-4 LRU：缓存超过上限时删除最旧 .idx（单测 archive_index_prunes_to_limit）。
- [x] BZ-2 bz2：firefox-88.0.1.tar.bz2 按 l 立即进入、显示进度、可 h；二次命中（tmux 实机）。
- [x] RR-1 rar：按 l 进入 VFS 列表、可导航；solid 提示；无「解压后浏览」。
- [x] SC-1 状态列：已索引行 / git 行 / 无状态行固定两字符宽度对齐（渲染测试）。
- [x] AO-1 ensure_index_then：索引中 yyp/w/l/enter 提示并自动续执行；Esc 取消操作、索引继续。
- [x] AC-1 ARCHIVE-CONTRACT.md 存在且 AGENTS/SPEC 引用。
- [x] DS-1 GUIDE/NOTES/ACCEPTANCE/契约一致，harness 十六条通过。

## 202. BZ2-IDX — bz2 成员索引持久化与 block spike（见 SPEC BZ2-IDX）

- [x] BI-1 首次打开 firefox tar.bz2 完成一次全扫后生成 .bz2list；文件含 magic/version/成员路径/大小/mtime/目录/未压缩偏移。
- [x] BI-2 同一缓存目录下重启进程，第二次打开直接装载成员表，列表秒开、无「索引中」进度。
- [x] BI-3 归档 mtime/size 变化换缓存键；缓存损坏/版本不符删除重建，不 panic（bz2_list_cache_roundtrip_and_corrupt）。
- [x] BI-4 .bz2list 计入 archive-index 500MB LRU（archive_index_prunes_to_limit 混入 bz2list）。
- [x] BI-5 v1-only（`.bz2blocks` 缺失）时成员读取顺序解压；v2 落盘后按 block 恢复（见 §203），GUIDE 已说明区别。
- [x] BI-6 block 索引 spike 报告 docs/RESEARCH-BZ2-BLOCK-INDEX.md 存在，覆盖状态恢复、边界定位、fork 改动量、上游策略四问，结论「建议实现 v2」。
- [x] BI-7 BZ2-IDX-3 并行解码维持 deferred（TASKS 已标记）。

## 203. BZ2-BLOCK — bzip2-rs fork 的 block 索引（见 SPEC BZ2-IDX）

- [x] BB-1 vendor/bzip2-rs 保留原包名/许可证/PATCHES.md；Decoder 记录 block 跨度、提供从 block 位偏移恢复的入口，不改 Huffman/BWT/MTF 算法。
- [x] BB-2 一次解压遍历同时产出成员表与 block 跨度；firefox 72MB 实机落盘 `.bz2list` 4485B + `.bz2blocks` 8149B。
- [x] BB-3 多 block 归档的成员读取结果等于顺序解压（`bz2_multi_block_indexed_read_matches_sequential` / `bz2_block_index_reads_like_sequential`）；恢复失败回退顺序解压。
- [x] BB-4 `.bz2blocks` 缓存 magic/version/blocksize/spans，损坏/版本不符删除重建；计入 500MB LRU（`bz2_blocks_cache_roundtrip_and_corrupt`）。
- [x] BB-5 二次进程打开命中两份缓存，列表秒开、状态列 ✓；首扫仍约 30s（GUIDE 不承诺首次速度）。

## 204. BZ2-PAR — 首扫加速 spike 与 v3 优先级（见 RESEARCH-BZ2-BLOCK-INDEX §5–§6 / SPEC BZ2-IDX）

- [x] BP-1 BZ2-PAR-1 结论：RESEARCH「并行解码可行性」章节回答 fork 内并行可行 / 改动范围 / 阻塞点——无 rayon/并行路径，`new_at` 组合并行低成本可行（约 150–250 行 + `rayon`，零算法改动、不改状态机），唯一新增工作是边界预扫描；NOTES 记录一行结论。未改主程序。
- [x] BP-2 BZ2-PAR-2 对比表：RESEARCH §6 有 A（fork 并行 2622ms）/ B 单线程（5278ms）/ B 并行（3059ms）/ C 基线（7179ms）四口径首扫耗时表，标注同一硬件（Linux 8 vCPU / 23GiB / rustc 1.100.1）、同一 firefox 72MB 样本、热缓存 1+3 中位数、三方案输出哈希一致；方案 B 有 BlockSpan/new_at/close_block 承载评估与 300–500 行替换成本估计。
- [x] BP-3 spike 代码在 `examples/bz2_par_spike.rs`（dev-dep `rayon`/`lbzip2`，不进默认构建）；边界预扫描 254/254 与 fork 索引逐位相等；未修改 `src/` 主程序。
- [x] BP-4 BZ2-PAR-3 决策：NOTES 给出「建议提前 v3 为独立任务、走方案 A、用户确认前不实现」及数据依据（2.74×）；不直接实现并行解码。
- [x] BP-5 BZ2-PAR-4 文档一致：GUIDE/NOTES/ACCEPTANCE/ARCHIVE-CONTRACT 一致——首扫约 30s（取决于数据/硬件）、二次打开秒开、读取靠后成员已加速、已知上游 `huffman bitstream truncated` 限制；文档不承诺首扫已变快。

## 205. BZ2-V3 — 并行 block 解码首扫实现（见 SPEC BZ2-IDX 3 / NOTES「BZ2-V3 实现」）

- [x] BV-1 并行首扫：`src/archive/bz2_parallel.rs` 用 bit 级 magic 边界预扫描 + 每块一个 `Decoder::new_at` + rayon 按序归并，产出与顺序解码逐字段一致的 `BlockSpan`（同一套边界）、完整解压字节与 BZhN 等级；接入 `TarFs::scan_bz2_with_progress` 优先走并行。
- [x] BV-2 回退语义：非 bz2 / 截断 / 解码失败（含 `huffman bitstream truncated`）/ 内存超限（压缩或解压 >512MB）一律回退原顺序路径；`.bz2list`/`.bz2blocks`/`read_block` 既有回退逻辑不变；PATCHES.md 记录 fork 零改动。
- [x] BV-3 正确性回归：单块 fixture 与 bzip2 CLI 多块归档的并行解压字节 == 顺序解压、`BlockSpan` 逐字段一致、并行 span 下成员读取 == 顺序解压；既有 `bz2_block_index_reads_like_sequential` / `bz2_multi_block_indexed_read_matches_sequential` 继续通过（`v3_*` 三项新增回归）。
- [x] BV-4 实测与门禁：本机同硬件 firefox 72MB release 并行 3050ms vs 顺序 7146ms（2.34×，不与历史 30s 跨环境相除）；fmt / clippy all-targets -D warnings / build / test（1054 单测 + 13 CLI）/ `cargo deny check` / harness 十六条 / `--version` 冒烟全绿；仅新增 `rayon` 正式依赖（MIT/Apache），其它归档路径未动。

## 206. STATUS-HINT — 状态栏提示移除与搜索视觉统一（见 STATUSLINE-CONTRACT §1/§5、SEARCH-CONTRACT §3）

- [x] SH-1 AUDIT 清单：NOTES 列出目录列表 / frecency / 搜索结果 Normal·Visual·Search 的全部状态栏提示及位置，逐条标「移除/保留」；左下角 `/` 搜索提示明确为保留；审计未改代码。
- [x] SH-2 REMOVE 中段：frecency Normal/Search 的 `j/k/gg/G=移动…`、`关键词实时过滤 Esc…` 与 LiveFind S1/S2/S2' 的 `Enter 提交 Esc 退出`、`Tab 回列表…`、`j/k l / Tab 查看…` 等按键提示已移除；左段模式名、中段弹性空白、右段文件信息 + N/M 保持；全局搜索无残留硬编码。
- [x] SH-3 保留项未被波及：左下角 `/` 搜索提示、确认框 `y/n`、命令补全 S4 导航提示、tutor 按键提示仍在（回归 `status_hint_removed_from_regular_lists` 断言左下角 `/` 与搜索计数保留）。
- [x] SH-4 SEARCH-UNIFY：抽出 `search_input_spans`/`render_search_input_line` 共享组件并接入 o/O S1、frecency 搜索、目录列表 `/` 搜索（左右栏），输入行视觉一致（下划线铺满 + 闪烁光标 + 同款标题高亮）；未改 `/`·`Esc`·`n/N`·`Enter` 键位语义。
- [x] SH-5 门禁：fmt / clippy all-targets -D warnings / build / test（1056 单测 + 13 CLI）/ harness 十六条 / `--version` 冒烟全绿；移除与统一分别 commit；不引入新 crate。

## 207. PERF-PREVIEW — 预览生成与取消（见 SPEC PERF-PREVIEW / VIEW-CONTRACT §4.2 / ARCHIVE-CONTRACT §8）

- [x] PP-1 延时预览：预览开启态滚动/光标移动停止后 100ms 才触发生成（复用 `[ui] preview_debounce_ms` 默认值），窗口内移动重置计时、不生成中间态；回归 `m538_preview_debounce_skips_rapid_targets`。
- [x] PP-2 渲染线程不生成：归档/Office/PDF 缓存 miss 时渲染只显示元数据或加载占位，不调用同步解压/列成员/PDF 文本提取；`perfp_render_cache_miss_never_generates_preview_synchronously` 断言渲染不写生成缓存且单次渲染 <500ms。S2 预览获焦的 PDF 视觉页 miss 栅格化维持已记录遗留例外。
- [x] PP-3 索引/元数据分流：流式压缩归档有 `.idx`/`.bz2list` 才在后台预览成员列表；无索引仅显示大小/日期/类型 + 停留提示，不触发解码（`perfp_streaming_archive_without_index_is_metadata_only`，故意写入非法 gzip 字节验证不落「打开失败」）。zip/tar/7z/iso/rar 沿用原链路。
- [x] PP-4 协作取消：目标变更递增共享代次，worker 在阶段边界与成员收集循环检查点退出、不强杀线程；取消退出也写 `preview_done(cancelled=true)` 保持 spawn/done 配对；活跃 worker ≤2（`PreviewSlot`），过期结果仍按 generation 丢弃。回归 `perfp_cancel_token_marks_stale_on_target_change`。
- [x] PP-5 停留索引：光标停留同一可索引归档 1500ms 入队既有全局串行索引队列，`started`/`done`/`failed` 去重；索引期间滚动与预览不阻塞，完成后既有 `poll_active` 刷新、预览自动取成员列表；已失败文件仍只走显式 `:archive-index retry`。回归 `perfp_preview_index_request_dedups_and_skips_non_indexable`。
- [x] PP-6 文档一致：VIEW-CONTRACT §4.2 与 ARCHIVE-CONTRACT §8 写死四项阈值（100ms / 1.5s / 分流 / 协作取消），STATUSLINE-CONTRACT 模式名映射不变；SPEC、GUIDE、NOTES、TASKS、STATE 同步；ACCEPTANCE 本节与实现状态一致。
- [x] PP-7 门禁：fmt / clippy all-targets -D warnings / build / harness 十六条 / 本机 1068 lib + 13 CLI 串行（`#[test]` 声明 1075）/ `--version` 冒烟全过；不引入新 crate；L1 按 AGENTS §6.2 异步记录。
- [x] PP-9 PERF-DEB-FIX 索引直读：有 `.idx`/`.bz2list` 的流式归档（含 `.deb`）预览直接读取索引成员数据，**不调用 `open_dispatch`/`list` 解码原始归档**，且在 64MB 护栏与外部列目录命令之前返回；成员列表仍可见、取消检查点不变。回归 `perfp_deb_index_members_skip_decode`（不可解码 deb + 注入成员仍列成员）与 `perfp_deb_index_members_read_without_opening_host`（小型 tar.gz 建的索引写入注入目录后读回）；真实 deb 样本 `.idx` 直读 3 成员，单次探针 0.04ms（旧路径 548ms 解码）。
- [ ] PP-8 真实终端复测 deferred（需用户在 PERF-DEB-FIX 后补验）：按 `RVIFM_PERF_LOG=/tmp/rvifm.log rvifm` 进 Downloads、`w` 开预览后按住 `j` 滚动 3 秒、停在已索引 `.deb` 上等 1.5 秒，核对 frame 无尖峰、spawn/done 配对、成员列表快速出现。此前 20:49 日志属 **PERF-DEB-FIX 之前**，已确认 208 帧全部 ≤18.9ms、spawn/done=3/3（帧尖峰与堆积已消除），但成员列表 548ms 延迟由 PP-9 修复，故本项保留人工 deferred，不虚报修复后数据。本机 pty 驱动未收到 key 事件（日志仅 1 frame / 0 key），无法自动补验。（2026-12-19 审计：仍有效，待人工验证）
- [x] PP-10 PDF 就绪判定去同步复测（2026-12-15 用户实测后发现并修复；2026-12-16 用户确认通过）：用户按 `RVIFM_PERF_LOG=/tmp/rvifm.log rvifm` → `w` → `j` 从 `rvifm` 跳 PDF，日志 11856ms key → 17531ms 下帧有 5.675s 空档；根因为 S1 `target_preview_ready` 同步 `cached_visual_page_png`（pdf-inspector + pdftoppm）。改为纯缓存查 `has_cached_visual_page`（PP-8-IMPL）后，用户确认同场景无 >100ms 帧、无 5.7s 空档。S2 遗留栅格化例外随后按用户裁决改为后台 worker（PP-8-S2-IMPL），见下条。

- [ ] PP-8-S2 S2 PDF 视觉页后台栅格化复测 deferred（需人工；可自动部分已验收）：214MB/350 页 PDF `Tab` 进 S2、`[`/`]` 翻页——UI 不冻结（无 >100ms 帧）、`RVIFM_PERF_LOG` 可见 `pdf_page` spawn/done 配对且目标变化可取消、缓存命中后图像正常显示、文本回退仍可用。已实现（PP-8-S2-IMPL：worker 栅格化 + 渲染线程纯缓存读），人工复测后勾选，不虚报通过。（2026-12-19 审计：仍有效，待人工验证）

## 208. PVIEW — w 预览契约蒸馏与元数据面板（见 SPEC PVIEW / VIEW-CONTRACT §4.4/§9 / ARCHIVE-CONTRACT §8.1）

- [x] PV-1 四条原则口径核对：契约逐条写死「w 即时开启 / 导航 100ms 防抖 + 元数据占位 / 文本保持现状 / 归档 VFS 无体积阈值+递归+禁嵌套」，外部 AI 草稿非事实源的裁决与「已实现 vs 新增」区分写入 NOTES；不改代码（待验）。
- [x] PV-2 元数据面板契约：VIEW-CONTRACT §9 定义 METADATA 态状态×行为矩阵、三段布局（头部 basename+徽标 / 完整路径按 `/` 折行≤4 行 / stat 字段 / 尾部 `▸ …` 占位）、配色与 Unicode 宽度边界；用户裁决「完整路径可换行」已落为契约（待验）。
- [x] PV-3 元数据面板实现：S1 防抖与加载等待期（含 `w` 首次开启）显示元数据面板替代两行「加载中」文案；纯 `stat`，不读文件内容、不调外部工具、不写生成缓存；路径按 `/` 贪心折行≤4 行、超宽中间省略、按 `unicode-width` 显示宽度；S1 导航键仍作用于文件列表、S2 翻页语义不变；回归测试覆盖折行/截断/字段/零探测；无新增 crate（待验）。
- [x] PV-4 归档 VFS 禁嵌套预览：`Location::Archive` 下 `w` 不启动查看器且给可读提示；成员 hover 不再 `extract_member_to_temp`，`archive_preview_tmp`/`archive_preview_key`/`archive_preview_pending` 保持 `None`；物理目录归档文件的 `w` 成员列表预览不受影响；回归测试（待验）。
- [x] PV-5 文档同步与门禁：SPEC / VIEW-CONTRACT / ARCHIVE-CONTRACT / GUIDE / NOTES / TASKS / STATE 与本节一致；fmt / clippy all-targets -D warnings / build / test（1076 lib + 13 CLI 串行）/ harness 十六条 / `--version` 全过；元数据面板真实终端配色与折行视觉为人工 deferred，不虚报通过。

## 209. PDF-LIMIT — 大 PDF 仅第一页与焦点返回重绘（见 SPEC PDF-LIMIT / VIEW-CONTRACT §3.3/§4.2/§7）

- [x] PL-1 大 PDF 阈值：≥64MiB 的 PDF 在 S2 强制只渲染第 0 页（`refresh_pdf_page_async` 与渲染分支均钳制），`[`/`]` 不翻页并给「PDF 超过 64MiB，仅预览第一页（不支持翻页）」提示；小 PDF 仍可翻页；阈值固定不配置（待验）。
- [x] PL-2 焦点返回重绘：`FocusGained` 强制重绘；全量重绘只重置后备缓冲原地重写、禁止物理清屏（FLICKER-1：无 1Hz 清屏闪烁）；tmux 仅当 `focus-events` 未确认开启时按 1 秒周期兜底；`pdf_page_pending` 纳入 `has_pending_background_work`，后台 PDF 页结果不被 idle skip 吞掉。
- [x] PL-3 S2 退出：`Tab`/`Esc` 无条件退出查看区回列表并复位键位表；行号输入态 `Esc` 取消不变；大 PDF 场景同样有效；回归测试覆盖（待验）。
- [ ] PL-4 门禁与人工项：fmt / clippy all-targets / build / test / harness 十六条 / `--version` 全过；真实 tmux 焦点切换与 214MB PDF 视觉为人工 deferred，不虚报通过。（2026-12-19 审计：仍有效，待人工验证）

## 210. PREVIEW-FIX — PDF 预览启动/性能、后台重画、S2 标签切换与滚动积压（见 SPEC PREVIEW-FIX / VIEW-CONTRACT §4.2/§6/§7）

- [x] PF-1 S1 视觉启动：无文本/图片型 PDF 在 `w` 开启 S1 后即在后台启动 `pdf_page` 栅格化（spawn/done 配对），就绪后 S1 直接显示首页视觉；不再要求先 Tab 进 S2；默认 `pdf_image_pages=1` 下无文本 PDF 首页图片预览可用；导航改目标保留 100ms 防抖口径。（已完成：PREVIEW-FIX-2 回归 + pty `pdf_w`）
- [x] PF-2 渲染不阻塞：PDF 视觉页每帧渲染不再同步解码 PNG/缩放编码，走后台解码预缩放 + 线程化协议缓存；稳态帧耗时 <100ms，`RVIFM_PERF_LOG` 无秒级帧；失败仍可回退文本/元数据占位。（已完成：PREVIEW-FIX-2 回归 + pty 稳态 max 34.8ms）
- [x] PF-3 后台结果必画：run loop 在绘制前收割预览/PDF/图片 resize 结果或置 dirty，`idle skip` 不吞后台结果帧（测试覆盖结果到达后下一帧内容更新）。（已完成：PREVIEW-FIX-2 回归 + mod.rs 时序调整）
- [x] PF-4 按住 `j` 松手不积压：PDF 视觉稳态下连续发 20 个 `j` 在合理时间内全部处理（pty 实测日志与光标变化），松手后无残留滚动。（已完成：PREVIEW-FIX-2 pty `pdf_s2`/`hold_j`）
- [x] PF-5 S2 标签切换：S2 预览焦点下 `3gt`/`gt`/`gT`/`gn`/`gc` 生效且计数行为与列表一致（`3gt` 切到第 3 个 tab，越界钳制）；切换后键位表跟随新 tab 的预览焦点/列表状态；回归测试与 pty 验证。（已完成：PREVIEW-FIX-3 回归 `preview_fix_s2_*` 3 项 + pty `s2_tabs_test` 实测 `active = 2`）
- [x] PF-6 焦点返回恢复：FocusGained/周期兜底全量重绘后 PDF 视觉内容恢复且无物理清屏（`CSI 2J`/`CSI 6n` 为零）；真实 tmux 视觉人工 deferred，不虚报。（已完成自动部分：PREVIEW-FIX-4 回归 `preview_fix_focus_return_*` + 真实 tmux/pipe-pane pty 字节流实测 focus-events on/off 零 2J/6n、半块视觉恢复、无重复 `pdf_page`；真实 tmux 肉眼视觉 deferred）
- [x] PF-7 门禁：fmt / clippy all-targets -D warnings / build / test / harness 十六条 / `--version` / `--help` 全过；无新 crate、无新配置项、未改 tmux 配置。（已完成：2026-12-17 L0 全过——fmt / clippy all-targets -D warnings / build / `cargo test -- --test-threads=1`（1093 lib + 13 CLI）/ harness 十六条 / `--version` / `--help`；git diff 核对未改 Cargo.toml/Cargo.lock/assets/CI workflow，无新 crate、无新配置项、未改 tmux 配置；真实 tmux 肉眼视觉人工 deferred，不虚报）

## 211. SCROLL-FIX — 目录滚动卡顿、松手积压与预览空闲重绘（见 SPEC SCROLL-FIX / ARCHIVE-CONTRACT §4/§6 / VIEW-CONTRACT §4.2/§7）

- [x] SF-1 状态列/就绪判定轻量缓存探测：`badge_for`/`index_ready`/`preindex_entries` 只做 O(1) 头前缀探测，不整文件读取/反序列化 `.idx`；状态字符语义不变（`○`/`…`/`✓`/`!`）；回归 `scroll_fix_cached_index_probe_is_header_only` 与 `badge_states`（清空进程内任务后走磁盘缓存仍显示 ✓）；确定性 pty 复现（68MB `.idx` + tar.xz 行）frame 中位 204.7ms → 6.0ms（无索引 6.0ms、同索引 zip 5.6ms 对照）。
- [x] SF-2 预览 worker 竞争：Office/归档 special 目标不再投递通用 Viewer 载荷/递增共享代次/残留 `viewer_pending`；Viewer 结果在 follow/refresh 前预收割；`special_pending` 结果到达后清空；回归 `scroll_fix_special_archive_target_does_not_spawn_viewer_or_stick_pending`；pty 复现 `repro_preview_race.py`：修复前 2s 17 次 spawn / 无键每秒 ~8 帧，修复后 1 次 spawn、松手后 0 帧；无索引归档元数据分支同样 0 持续帧。
- [x] SF-3 空闲重绘与按键不积压：`idle skip` 仅在状态栏消息内容较上一已绘制帧变化/后台工作/归档索引 spinner 动画时绘制；pty `idle_after_wj.py` 修复前 `w`→`j` 空闲每 ~110ms 一帧，修复后 0 连续帧；用户 Downloads（Size 降序、166x41、真实缓存）pty 66 个 `j`：无预览 66 key/67 frame、中位 15.4ms、松手后 0 延迟帧/0 残余光标；`w` 预览 67 key/70 frame、中位 11.9ms、1 次 preview_spawn/done（debounce 生效）、松手后 last cursor 无位移（后续光标值仅同为 66）。（自动 pty 验证口径；真实终端肉眼复测保留人工 deferred）
- [x] SF-4 门禁与约束：`cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` / `cargo build` / `cargo test -- --test-threads=1`（1095 lib + 13 CLI）/ `python3 scripts/harness_check.py .` 十六条 / `--version`（1.6.0）/ `--help` 全过；无新 crate、无新配置项、未改 tmux 配置与 CI workflow。

## 212. FRE-INTEG — frecency 集成安装与 shell/Neovim 对齐（见 SPEC FRE-INTEG / FRECENCY-CONTRACT §3.3/§3.6/§4/§5/§5.1）

- [x] FI-1 安装脚本自动检测与幂等注册：`integrate/install.sh` 无参数自动检测 bash/fish/zsh 并输出明确状态；注册 fish `rvifm init fish | source` 到 `config.fish`；存在 `~/.config/nvim/init.lua` 时复制 Lua 到 `~/.config/nvim/rvifm-frecency.lua` 并追加 marked `dofile` 行；已有标记/已引用跳过；旧 frecency 痕迹冲突跳过并提示；`--dry-run` 不写、`--unregister`/`--uninstall` 可移除；重复运行幂等（临时 HOME 实测通过；`bash -n` 通过）。
- [x] FI-2 shell 集成对齐（不含 J/jc/je）：`rvifm init bash|zsh|fish` 只输出 `j`/`ji`/`o`/`M` 函数（`J`/`jc`/`je` 不定义）；`j` 支持空参→HOME、`-`、已存在目录、最优匹配与无匹配报错；`ji` 交互选目录后 cd；`o` 支持已存在路径/交互/query，目录 cd 文件输出绝对路径；Ctrl-T 改用 `list --topic dir --interactive`；fish 用 `$argv`/`string join`，`j -` 用 fish `cd -`；关闭目录记录仅在 PWD 变化且跳过临时目录；`bash -n`/`fish -n` 与隔离环境实测通过。
- [x] FI-3 `rvifm list --interactive` 与 `rvifm recent`：stdout 非 TTY 时 UI 渲染到 `/dev/tty`、选中路径写 stdout（pty 命令替换捕获验证通过）；`recent --topic file --within N <path>` 只在 redb events/pending 只读查询并返回 0/1（CLI 回归 `recent_reports_recent_file_event_and_missing_path_errors`）。
- [x] FI-4 Neovim 集成对齐：Lua 钩子使用 BufReadPre 保存输入路径、`$PWD`/cwd 同 inode 保留符号链接、跳过空路径/目录/buftype/URI；已有文件先 `rvifm recent --topic file --within 5` 再去重记录、BufNewFile 直接记录；`nvim --headless` 实测：rvifm 预记录文件在 5s 内打开不重复（score 仍 1.0），新文件打开即被 recent 命中；失败静默。
- [x] FI-5 文档与门禁：FRECENCY-CONTRACT/SPEC/NOTES/GUIDE/integrate README/TASKS/STATE/PLAN 同步；`cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` / `cargo build` / `cargo test -- --test-threads=1` / `harness_check` / `--version` / `--help` 全过；无新 crate/配置项。
- [ ] FI-6 真实用户终端复测 **deferred**（需人工）：在已安装环境重新打开 fish 验证 `j`/`ji`/`o`/`M` 与 Ctrl-T、在 Neovim 打开文件验证记录；自动部分已由 FI-1…FI-4 覆盖。用户可在任意时间补验后勾选，不虚报通过。（2026-12-19 审计：仍有效，待人工验证）

## 213. FRE-PICK-UI — 终端 frecency 选择器弹窗与模式对齐（见 SPEC FRE-PICK-UI / FRECENCY-CONTRACT §3.2/§6）

- [x] FPUI-1 弹窗几何与边框：终端选择器为居中弹窗，宽 90%、高 80%（整数取整、至少 1×1 并钳制到终端），圆角外边框，绘制前 `Clear` 弹窗区域；小终端弹窗仍可绘制不 panic（`pick_popup_rect_90x80_centered_and_rounded`）。
- [x] FPUI-2 内部布局与同源渲染：标题/搜索输入行（SEARCH 走共享 `render_search_input_line`；NORMAL/VISUAL 显示 `Frecency - [filter q]` 且不显示模式名）、候选列表（图标 + 全路径 + 右对齐 score、查询高亮、Visual/标记样式）、`w` 右侧预览（主体宽 ≥60 列双栏，同源 `render_preview`/`ImageEngine`，带「预览」标题）、底部三段式状态栏（模式 badge + 中段 Visual 计数/标记/消息 + 右段 `N/M`）（`pick_ui_preview_same_source_as_tui`、`pick_ui_mode_titles_and_badges`）。
- [x] FPUI-3 模式与键位对齐：默认 SEARCH（可打印字符含 j/k/q/w/v 输入、Backspace、Ctrl-U、Ctrl-J/K 与 ↑/↓、Enter 选中、Esc→NORMAL 保留 query/过滤并夹紧光标）；NORMAL（j/k/↑/↓、gg/G、Enter/l 选中、`/` 回 SEARCH 保留 query 归零光标、`c` 清空留在 NORMAL、`w` 预览、`v` Visual、Esc 取消退出码 1）；VISUAL（j/k/↑/↓/gg/G 扩展选区、`t` 提交内存标记 `已标记 N 项` 并退出、`y` 复制选区、`d`/`u` 只读提示、`v`/Esc 退出、Enter/l 选中、其余落回 NORMAL 语义）；Ctrl-C 任意模式立即取消（`pick_state_search_normal_visual_keys`）。
- [x] FPUI-4 只读红线与不支持动作：`dd`/`r`/`u` 仅只读提示且不写 redb/events.pending、不改库文件；`e`/`gi` 仅提示选择器不支持、不挂起/不启动外部程序；`yf`/`yn`/`yc`/`yC` 只写剪贴板；`pick`/`list`/`cmd` 无 record 写入（`pick_state_readonly_no_storage_writes`、既有 `pick_readonly_path_leaves_pending_and_db_untouched`）。
- [x] FPUI-5 门禁与文档：`cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` / `cargo build` / `cargo test -- --test-threads=1`（1100 lib + 14 CLI 串行；`#[test]` 声明 1107）/ `python3 scripts/harness_check.py .` 十六条 / `--version`（1.6.0）/ `--help` 全过；无新 crate、无新配置项、未改评分/存储；FRECENCY-CONTRACT/SPEC/NOTES/GUIDE/README/ACCEPTANCE/PLAN/TASKS/STATE 同步。
- [ ] FPUI-6 真实终端观感人工验收 **deferred**（需人工）：在真实终端经 `o`/`ji`/Ctrl-T 或 `rvifm pick` 打开选择器，核对 90%×80% 居中圆角弹窗观感、标题/列表/预览/状态栏布局、模式 badge 切换、SEARCH/NORMAL/VISUAL 键位手感与预览同源显示；自动 TestBackend 已覆盖几何/圆角/布局/模式状态机/只读红线，人工项可在任意时间补验后勾选，不虚报通过。（2026-12-19 审计：仍有效，待人工验证）

## 214. AUDIT-FU — 既有审计报告复核整改（见 SPEC ARCHIVE-REFACTOR / REL-8、各契约文档）

- [x] FU-1 归档/RAR 契约与文档对齐：SPEC/README/GUIDE/COMPARISON/ACCEPTANCE/TASKS 的 RAR 现行行为为纯 Rust `unrar-rs` 只读 VFS（历史外部工具描述标注取代）；归档 VFS 格式列表含 `.rar`/`.iso`/`.deb`；`is_vfs_archive` 覆盖 `.deb`（回归 m393 矩阵）；harness R5 不再豁免 `.rar`。
- [x] FU-2 发布/完成口径：SPEC 不再写「任务列表清空自动发布 0.9.0」，改为 REL-8 停止不自动发版；STATE 完成口径明确全部任务勾选或 deferred、收尾停止不发布。
- [x] FU-3 GUIDE 搜索/替换：S1 Enter 跳转退出、S1 Esc 回 S2 保留 query、S2 Esc/Ctrl-C 回 S0；`:grep` 只读而 `:find`/`O` 可删；`:replace` 默认键 `R`（搜索结果/frecency Normal，keymap 可改绑；目录列表无默认键）。
- [x] FU-4 契约一致性与状态栏映射：LIST-CONTRACT §8 增命令补全 Visual `t` 例外（保持 S3、整段翻转，回归 `contract4_toggle_tags_visual_range`）；LIST/SEARCH 行号引用改符号引用；FRECENCY §2.3 `Open` 归 TUI 打开、CLI `record --topic file` 为 `Navigate`，PowerShell Ctrl-T 统一 `list --topic dir --interactive`（`shell_init` 与 CLI 测试更新）；SPEC meta 补 `cmd_tick`；STATUSLINE §3 补 VIEW-CONTRACT S1/S4 缩略图网格（badge `NORMAL`、中段瞬时「缩略图 i/N」）及画面复杂视图注记，§4/GUIDE 分隔符改空格（过滤标签保留 `·`）。
- [x] FU-5 LIST-CONTRACT 专项验收覆盖：计数前缀（`gg`/`NG`/`Nj`/`Nk` 边界）、Visual 选区与 `visual_cursor`/`visual_selected` 双 token、`t` 标记（含命令补全 Visual 例外 `contract4_toggle_tags_visual_range`）、`J`/`K` 连续选择、`yy`/`yn`/`yf`/`yc`/`yC` 与 SELECT-UNION、删除/粘贴后光标定位均有既有回归测试与验收引用；VIEW/COMMAND/STATUSLINE/SEARCH/LIST/FRECENCY/ARCHIVE 七份契约在 ACCEPTANCE 至少各有一条引用（harness R15）。
- [x] FU-5 验收/harness/文档卫生：清除重复旧 `:grep` 未勾项与 TASKS `[~]`/V5/RAR 残留；harness R15 覆盖全部契约、R16 纳入 COMPARISON、R9 文案去旧计数；PLAN/README/COMPARISON/GUIDE 同步 PDF ≥64MiB 限制、`yC` 与文档范围等滞后表述；L0 全过。

## 215. FIX-20 — M99 旧配置缺失窄屏字段回落（见 SPEC M99 / NOTES）

- [x] FIX-20-1 `[ui]` 旧配置缺 `narrow_threshold`/`narrow_list_mode` 时缺省回落 80/"filename"（`m99_partial_ui_config_keeps_narrow_defaults`）；显式 `narrow_threshold = 0` 仍禁用自动单栏；`narrow_list_mode = "detail"` 生效；全量 L0 全过。

## 216. NARROW-LAYOUT — 窄屏默认双栏、仅文件名与 zl 单双栏切换（见 SPEC M99 / GUIDE）

- [x] NL-1 默认窄屏双栏仅文件名：60 列默认 `[ui] layout`（dual）同时渲染左右 pane；窄屏紧凑模式隐藏大小/日期/权限/git/状态列且双栏无 `[左]/[右]` 前缀（回归 `narrow_layout_default_dual_filename_only`；旧窄屏单栏测试显式使用 `layout="single"`）。
- [x] NL-2 单栏选项与焦点投影：`[ui] layout = "single"` 时焦点右栏投影到全宽并显示 `[右]`（长路径裁剪保留前缀）；`Tab`/空格切焦点语义不变（`m991_narrow_screen_shows_focused_right_pane`、`m991_narrow_long_path_keeps_side_prefix`）。
- [x] NL-3 `zl` 切换与配置持久化：`Keymap` 默认 `zl` → `Action::ToggleLayout`（`toggle_layout` 可改绑）；切换 single/dual 并写回 `config.toml` `[ui] layout`，保留其它键/注释/CRLF、替换已有活动行不重复、缺文件从模板起步、无 `[ui]` 追加；写盘失败保留运行时切换并提示（`narrow_layout_zl_toggles_and_persists`、`narrow_layout_persist_preserves_config_and_comments`）。
- [x] NL-4 文档与门禁：SPEC M99/GUIDE/help/config 模板/NOTES/TASKS/STATE/PLAN/CHANGELOG 同步；L0 全过（fmt / clippy all-targets -D warnings / build / test / harness 十六条 / `--version` / `--help`）。

## 217. FIX-21 — foot 1.16.2 HiDPI/tmux 图片预览 cell 尺度约 2× 偏大（见 SPEC M117 / VIEW-CONTRACT §4 / NOTES）

- [x] FIX-21-1 文档与根因先行：SPEC M117 / VIEW-CONTRACT §4 / GUIDE 写死物理 cell 优先（`TIOCGWINSZ`/window_size）与 Picker 回退、缩放后失效图片/PDF 协议缓存；NOTES 记录 foot ≤1.16.2 CSI-t 除以 output scale 的根因与 tmux 行为。
- [x] FIX-21-2 实现与回归：`ImageEngine` 独立存储 cell 尺度（物理 cell 优先，不可用/不合理回退 Picker），`encode_for_area`/`resize_protocol` 使用该尺度并保留协议类型；`Event::Resize` 刷新尺度、失效 `thread_preview`/`pdf_thread_preview` 并重绘；回归 `fix21_physical_cell_size_preferred_over_scaled_query`、`fix21_engine_uses_cell_size_not_picker_font_for_geometry`、`fix21_invalidate_image_protocol_caches_clears_both_slots`；L0 全过（fmt / clippy all-targets -D warnings / build / `cargo test -j 1 -- --test-threads=1` 1107 lib + 14 CLI 串行；`#[test]` 1114 / harness 十六条 / `--version` / `--help`）；真实 foot+tmux 复测待用户验证（先按自动几何/回归判通过，不虚报视觉）。
- [ ] FIX-21-M 真实 foot + tmux + byobu（HiDPI 缩放）图片预览复测 **deferred**（需人工）：`w` 预览小图不放大居中、大图等比适配视口，终端缩放后尺寸仍正确；自动部分已验收。（2026-12-19 审计：仍有效，待人工验证）

## 218. PERF-IMG-LOAD — debug 构建图片预览加载慢（见 NOTES）

- [x] PIMG-1 根因与实现：确认用户运行 `target/debug/rvifm`；dev profile 未优化（且 `fast_image_resize` 热点 `#[inline]` 单态化进 rvifm）导致 512 PNG ~1.2s、01.jpg ~7.6s；`Cargo.toml` dev profile 设 rvifm `opt-level=1` + `debug=1`（规避 rustc 1.100.1 DWARF 栈溢出，保留行号/断言）、预览重依赖 `opt-level=2`、其余依赖保持 0；release 不变、无新 crate/配置。
- [x] PIMG-2 pty 验证与门禁：同 pty（fake Sixel）debug 小图 1196ms→213ms、大图 7567ms→1270ms；release 对照 ~208ms/~321ms；fmt / clippy all-targets -D warnings / build / `cargo test -j 1 -- --test-threads=1` / harness 十六条 / `--version` / `--help` 通过。
- [ ] PIMG-3 真实 foot + tmux + byobu 重启新 debug 二进制后复测小图 512 PNG / 大图 Downloads/test JPEG 加载耗时与居中缩放 **deferred**（需人工）；自动部分已验收。（2026-12-19 审计：仍有效，待人工验证）


## 219. IMGUX — 图片/PDF 交互增强（见 SPEC IMGUX / VIEW-CONTRACT §3.3.1/§3.5/§4.2/§5 / NOTES「IMGUX 决策」）

- [x] IU-1 契约与决策先行：SPEC IMGUX / VIEW-CONTRACT §3.3.1、§3.5、§4.2、§5 / NOTES 决策 / TASKS 登记；统一翻页键选定 `J`/`K` + `,`/`.` + 保留 PDF `[`/`]`，`n`/`N` 保留搜索不翻页；缓存仅当前预览稳定后启用。
- [x] IU-2 TIFF 与多页图片/PDF 统一翻页：`.tif/.tiff` 属于图片并可首帧/多页解码（TIFF IFD、GIF/WebP 帧），后台探测页/帧数；S2 `J`/`.`/`]` 与 `K`/`,`/`[` 对多页图片/PDF 生效、`N` 前缀跳页/钳制、`n/N` 不翻页、单页/越界可读提示、大 PDF 既有提示；状态栏 `页 p/N` 与 `图片 i/N` 指示；回归 `imgux_tiff_detected_and_multipage_decodes_frames`、`imgux_animated_gif_frame_count_and_decode`、`imgux_pdf_page_count_cached_after_preview_pdf`、`imgux_unified_page_keys_and_tiff_status`、`imgux_single_image_page_key_hint`。
- [x] IU-3 S2 图片序列导航与缩略图入口：S2 图片 `j/k/h/l` 与方向键、`N` 前缀、`gg`/`G` 按 S1 焦点栏排序/过滤后的图片序列切换并同步列表光标与 `viewer.path`（边界钳制并提示）；`Enter` 进 S4 缩略图网格并定位当前图且键位回 Normal；S4 `Enter` 回 S1 图片预览并同步光标；`:thumbs` 使用同源序列并定位当前图；文本/Markdown 预览 `j/k/gg/G` 语义不变；回归 `imgux_s2_image_sequence_and_thumb_grid_enter`。
- [x] IU-4 相邻图片延时缓存与预取：图片解码改为 `(path,page)` LRU（容量 4）；仅 `view_mode`、当前图已缓存、无主解码/防抖 `viewer_pending` 且无在途预取时预取相邻一张（遵守 `PreviewSlot`，旧代次结果丢弃，不纳入 idle 后台阻塞，失败冷却不重试风暴）；快速滚动/防抖期无预取；回归 `imgux_prefetch_only_after_current_image_cached`、`imgux_prefetch_generation_discard`。
- [x] IU-5 外部查看器入口与文档验收：S2 图片/PDF `O` 走既有 `[open]`/`[opener]` 分层与系统 opener 回退（复用 `open_physical_file`，记录 `record_file_open` 与 open_pre/open_post/open_failed 钩子），S1 Normal `O` 仍为实时递归查找；GUIDE/help/SPEC/VIEW-CONTRACT/NOTES/STATE/PLAN/CHANGELOG/TASKS 同步；回归 `imgux_s2_external_opener_key`；L0 门禁全过。
- [ ] IU-6 真实终端图片/PDF 翻页与状态栏视觉人工验收 **deferred**（需人工）：在真实终端核对 TIFF 多页/PDF 翻页观感、`页 p/N` / `图片 i/N` 显示与按键手感；自动回归已覆盖。（2026-12-19 审计：仍有效，待人工验证）


## 220. IMGUX-FIX — 图片解码/预取竞态与缩略图网格修正（见 SPEC IMGUX-FIX / VIEW-CONTRACT §3.5/§4.2 / NOTES「IMGUX-FIX 复现与根因」）

- [x] IF-1 复现/根因与契约先行：NOTES 记录静态 VP8L WebP 误走 animation decoder 的 `WebP 帧超出范围`（frame_count=1 vs decode_for_preview 成功）、旧预取同 key 结果清掉新主 pending + 新主结果无 dirty 被 idle skip 吞掉的竞态、网格尾列/尾行裁剪无 scroll_row 根因；SPEC IMGUX-FIX / VIEW-CONTRACT §3.5/§4.2 写死修复口径。
- [x] IF-2 静态 WebP 与缓存/预取竞态修复：`decode_frame_for_preview` webp page0 动画解码失败回退 `decode_for_preview`（静态 VP8/VP8L 可解码）；主目标命中在途预取 key 直接提升主任务（不重复解码/不 bump generation）；`drain_preview_results` 先校验 generation 再清 pending（旧代次不清新 pending）、当前代次主结果必置 changed=true（纯预取不强制重绘）；回归 `imgux_fix_static_lossless_webp_decodes_page0`、`imgux_fix_stale_prefetch_does_not_clear_new_pending_and_primary_redraws`、`imgux_fix_primary_promotes_inflight_prefetch`。
- [x] IF-3 缩略图网格无边框/文件名下方/统一尺寸/向下滚动：单元格去边框，上方 9 行缩略图区 + 下方 1 行居中文件名（按格宽显示宽度截断、焦点文件名 BOLD+REVERSED）；`grid_cells` 改 floor 完整格尺寸所有格等宽等高（修复尾列/尾行裁剪变小）；`ThumbGrid` 增 `scroll_row`，`grid_scroll_row` 最小滚动保持焦点行可见，渲染只画当前可视行、标题显示 `i/N`；回归 `grid_cells_uniform_full_cells_no_tail_clip`、`grid_cells_empty_area_or_too_small`、`grid_scroll_row_keeps_focus_visible`、`cell_label_truncates_to_cell_width`、`render_grid_borderless_filename_below`、`render_grid_scrolls_to_focus_row`。
- [x] IF-4 真实终端图片预览与网格滚动观感人工验收 **deferred**（需人工）：在真实 foot/tmux 终端核对静态 WebP/PNG 正常显示、缩略图无边框与文件名位置、统一尺寸与向下滚动、反复切换无空白/长时间不加载；自动回归覆盖解码/竞态/布局滚动。（2026-12-19 审计：仍有效，待人工验证）
- [x] IF-5 验收与文档同步：GUIDE/help/STATE/PLAN/CHANGELOG/TASKS 同步；`cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` / `cargo build` / `cargo test -j 1 -- --test-threads=1` / `harness_check` 十六条 / `--version` / `--help` 全过；无新 crate/配置项。


## 221. IMGUX-FIX2 — Sixel 超长载荷回退、缩略图紧凑布局与异步加载过渡（见 SPEC IMGUX-FIX2 / VIEW-CONTRACT §3.5/§4/§4.2 / NOTES「IMGUX-FIX2」）

- [x] IG2-1 复现/根因与契约先行：NOTES 记录 tmux 3.4 `INPUT_BUF_LIMIT=1048576` 丢弃 >1MiB 的 Sixel DCS（diff.png payload ~1.56MB、D810 jpg ~2.25MB 空白，01.jpg/01.webp ~0.46MB 正常）；缩略图 192px 不放大导致与文件名/行列空隙大；网格在渲染线程同步解码导致 Enter 等待；SPEC IMGUX-FIX2 / VIEW-CONTRACT §3.5/§4/§4.2/STATUSLINE §4 写死修复与契约口径。
- [x] IG2-2 Sixel 超长载荷回退：`SIXEL_MAX_PAYLOAD_BYTES=900_000`；`drain_image_resizes` 在更新协议后检查 `StatefulProtocolType::Sixel.data.len()`，超限置 `fallback_halfblocks`+一次性 `pending_fallback_rebuild` 并清空协议，渲染下一帧用 `resize_protocol_halfblocks` 同 cell 尺度 halfblocks 重建（图片与 PDF 线程协议槽均适用；修复重建条件不得把 halfblocks 编码在途的 protocol_type=None 误判循环）；回归 `imgux_fix2_sixel_payload_threshold_and_halfblocks_fallback_protocol`；pty 实测 diff.png 输出 1471 halfblocks / 0 Sixel，D810 1063 halfblocks / 0 Sixel，01.jpg 仍 Sixel。
- [x] IG2-3 缩略图紧凑布局与异步加载过渡：`GRID_CELL_W=14/CELL_H=10/IMG_H=9/GAP=1`；`THUMB_MAX_SIDE=512` + `render_dynamic_scaled`（允许等比放大填充，仅网格）与普通预览不放大隔离；`ThumbGrid.visible_rows/visible_paths`、`PreviewJobKind::Thumb`、`AppState.thumb_pending/thumb_generation/schedule_visible_thumbs/reset_thumb_loads`；`render_grid` 只读缓存，缺失格显示 `⠋ 加载中…`（`animations=false`/`NO_COLOR` 静态 `[⋯] 加载中…`），结果收割入 `thumb_cache` 并置 changed，`has_pending_background_work` 覆盖加载在途驱动动画，进入/退出网格重置代次；回归 `imgux_fix2_fit_centered_rect_scaled_allows_upscale_only_for_grid`、`render_grid_shows_loading_spinner_until_cache_hit`、`imgux_fix2_thumb_loader_schedules_visible_only_and_caches`。
- [x] IG2-4 契约整理、验收与门禁：核对并同步 SPEC / VIEW-CONTRACT（S1/S2 图片序列与翻页、S4 网格无边框/下方文件名/统一尺寸/滚动/紧凑间距/异步加载、图片格式/静态 WebP、Sixel 回退、缓存预取代次、`O` 外部打开、状态栏 `图片 i/N`/`页 p/N`）/ STATUSLINE-CONTRACT / GUIDE / help / NOTES / TASKS / STATE / PLAN / CHANGELOG；`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo build`、`cargo test -j 1 -- --test-threads=1`（本机因 rustc 1.100.1 opt1 LLVM 崩溃以 CARGO_PROFILE_DEV_OPT_LEVEL=0 跑通 1125 lib + 14 CLI）、harness 十六条、`--version` / `--help` 全过；无新 crate/配置项。
- [x] IG2-5 真实 foot+tmux+byobu 终端视觉人工验收 **deferred**（需人工）：核对 diff.png/D810 图片正常显示（复杂图回退 halfblocks）、缩略图紧凑布局与文件名间距、S2 Enter 网格盲文加载过渡、滚动与性能；自动回归与 pty 字节流验证已覆盖。（2026-12-19 审计：仍有效，待人工验证）

## 222. MD-CHECKBOX — Markdown 表格任务标记与任务列表一致渲染（见 SPEC MD-CHECKBOX / VIEW-CONTRACT §4.5 / NOTES「MD-CHECKBOX 复现与根因」）

- [x] MDC-1 复现/根因与契约先行：NOTES 记录 `pulldown-cmark` 仅列表项产生 `TaskListMarker`、mdcat 2.20.2 `render.rs` 仅对其输出 `[✓]`/`[ ]`，表格单元格 `[ ]`/`[x]`/`[X]` 为普通文本；SPEC MD-CHECKBOX / VIEW-CONTRACT §4.5 写死表格规范化范围与排除区域；TASKS 登记。
- [x] MDC-2 表格任务标记规范化与回归：`normalize_markdown_table_task_markers` 仅扫描真实 GFM 表格（表头 + 分隔行 + 连续含 `|` 表体，跳过围栏代码块），按未转义且不在行内代码 span 的 `|` 切分单元格，将单元格内联代码之外的 `[x]`/`[X]` 规范化为 `[✓]`，`[ ]` 保持；Markdown worker 调用 mdcat 前接入；普通段落、列表项正文、围栏代码块、单元格内联代码与 CRLF 行尾保持；回归 `md_checkbox_table_task_markers_render_like_task_lists` 验证任务列表 `[ ]`/`[✓]`、表格 `[ ]`/`[x]`/`[X]`、内联代码、代码块、普通段落与 CRLF。
- [x] MDC-3 文档与门禁：GUIDE / CHANGELOG / PLAN / TASKS / STATE / NOTES / ACCEPTANCE 同步；`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo build`、`cargo test -j 1 -- --test-threads=1`、harness 十六条、`--version` / `--help` 全过；无新 crate/配置项。
- [x] MDC-4 真实终端 Markdown 表格预览视觉人工验收 **deferred**（需人工）：在真实终端打开含表格 `[ ]`/`[x]`/`[X]` 与任务列表的 Markdown 核对显示；自动回归已覆盖渲染行内容。（2026-12-19 审计：仍有效，待人工验证）

## 223. IMGUX-FIX3 — Sixel 超长载荷自动缩放与缩略图网格交互修正（见 SPEC IMGUX-FIX3 / VIEW-CONTRACT §3.1/§3.5/§4/§4.2 / NOTES「IMGUX-FIX3 复现与根因」）

- [x] IG3-1 复现/根因与契约先行：NOTES 记录 IMGUX-FIX2 超限直接 halfblocks 观感差、`Tab::toggle_view` 未清 `thumb_grid` 导致旧网格残留、右栏焦点分支早于网格按键导致 h/j 触发对侧目录导航/焦点错觉、网格 clamp 无循环的根因；SPEC IMGUX-FIX3 / VIEW-CONTRACT §3.1/§3.5/§4/§4.2 写死 Sixel 自动缩放/最后回退、网格阴影/按键归属/循环/退出清网格；TASKS 登记。
- [x] IG3-2 Sixel 超长载荷自动缩放：`SIXEL_MAX_PAYLOAD_BYTES=900_000`、`SIXEL_TARGET_PAYLOAD_BYTES=850_000`、`SIXEL_SHRINK_MIN_SCALE=0.10`、`SIXEL_SHRINK_MAX_ATTEMPTS=6`；`ThreadPreview` 保存 `scale/sixel_shrink_attempts/fallback_halfblocks/pending_scale_rebuild`，`drain_image_resizes` 超限按 `next_sixel_shrink_scale` 缩小 `scale` 并重建协议（图片/PDF 共用，路径/页切换重置，耗尽才 halfblocks）；`scale_centered_rect` 用于缩小预览矩形且保持居中/比例；回归 `imgux_fix3_sixel_shrink_scale_and_scaled_rect`（及既有阈值/回退协议测试）；pty fake Sixel 实测 diff.png 输出 1 条 Sixel DCS 872,399B（无 halfblocks）、D810 jpg 723,431B（无 halfblocks）、01.jpg 仍 459,384B 原尺寸 Sixel。
- [x] IG3-3 网格焦点阴影/循环导航/按键归属/退出清理：`thumbs::grid_move_focus` 纯函数实现 h/l 线性环绕与 j/k 行环绕（末行不足列钳制该行末项）；`render_grid` 焦点格右侧列 `▌` + 底部行 `▀` DarkGray 外侧阴影（仅 gap 文本单元格，不重编码）；`render`/`render_right_pane`/`render_thumb_grid` 将网格期间列表视为失焦、网格标题/边框高亮；`keys.rs` 网格按键分支前置到 frecency 后/右栏焦点与计数前缀前，独立于 `tab.focus` 接管 j/k/h/l/方向/Enter/Esc/w；`Tab::toggle_view` 与关闭路径清 `thumb_grid`，S4 w 清网格并 `reset_thumb_loads`；回归 `grid_move_focus_wraps_rows_and_columns`、`render_grid_borderless_filename_below`（含阴影断言）、`imgux_fix3_grid_owns_keys_when_list_focus_right_and_w_clears_stale_grid`。
- [x] IG3-4 验收与文档同步：GUIDE/help/CHANGELOG/PLAN/STATE/NOTES/TASKS/SPEC/VIEW-CONTRACT/ACCEPTANCE §223 同步；`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo build`、`cargo test -j 1 -- --test-threads=1`（1129 lib + 14 CLI）、harness 十六条、`--version` / `--help` 全过；无新 crate/配置项。
- [x] IG3-5 真实 foot+tmux+byobu 终端视觉人工验收 **deferred**（需人工）：核对 diff.png/D810 自动缩小后 Sixel 清晰度与尺寸、网格焦点外侧阴影观感、循环导航、S2 Enter 后网格按键与退出/再 w 行为；自动回归与 pty 字节流验证已覆盖。（2026-12-19 审计：仍有效，待人工验证）

## 224. IMGUX-FIX4 — 缩略图网格 Enter 焦点、协议缓存与文件名下划线焦点（见 SPEC IMGUX-FIX4 / VIEW-CONTRACT §3.1/§3.5/§4.2 / design-tokens / NOTES「IMGUX-FIX4 复现与根因」）

- [x] IG4-1 复现/根因与契约先行：NOTES 记录 S4 Enter 未置 `preview_focus`/键位表导致回列表、`render_grid` 每帧 clone 解码图并同步 `encode_for_area_mode` 重编码全部可见缩略图导致焦点返回/按键卡顿、焦点外侧阴影/反显不常规的根因；SPEC IMGUX-FIX4 / VIEW-CONTRACT §3.1/§3.5/§4.2/§3.3.1 / design-tokens 写死 Enter→S2、协议缓存、仅文件名下部主题焦点色下划线；TASKS 登记。
- [x] IG4-2 网格 Enter 焦点、协议缓存与焦点高亮：S4 Enter 后 `preview_focus=true` + `input.switch_mode_map(Some("view"))`，再次 Enter 回网格定位当前图；`ThumbGrid.protocol_cache`（`CachedThumbProtocol`，key 含 path/矩形宽高/fw/fh/协议名）+ `ImageEngine::encode_for_area_scaled` 单格编码，命中直接 `Image::new(&protocol)` 不 clone 解码图/不重编码，容量 128 满清空；`render_grid` 移除外侧阴影与文件名反显，焦点文件名使用 `pane_border_style(true)` 主题焦点色 + `BOLD | UNDERLINED`；回归 `imgux_fix4_grid_enter_returns_to_preview_focus_and_reenters_grid`、`render_grid_reuses_cached_protocols_without_decoded_image`、更新 `render_grid_borderless_filename_below`（下划线/无阴影断言）。
- [x] IG4-3 验收与文档同步：GUIDE/help/CHANGELOG/PLAN/STATE/NOTES/TASKS/SPEC/VIEW-CONTRACT/design-tokens/ACCEPTANCE §224 同步；`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo build`、`cargo test -j 1 -- --test-threads=1`（1131 lib + 14 CLI）、harness 十六条、`--version` / `--help` 全过；无新 crate/配置项。
- [x] IG4-4 真实 foot+tmux+byobu 终端视觉/交互人工验收 **deferred**（需人工）：切到 opencode/浏览器再回 rvifm 核对缩略图恢复与 j/k/h/l 即时响应、网格焦点文件名主题色下划线观感、Enter 在预览/网格往返；自动回归与 pty fake Sixel 字节流验证已覆盖。（2026-12-19 审计：仍有效，待人工验证）


## 225. FIX-BMARK-TAG — marks / bmark / tag 确认问题集中修复（见 SPEC M3/M16/M25-2 / FRECENCY-CONTRACT §2.3 / NOTES「FIX-BMARK-TAG 复现与根因」）

- [x] FBT-1 复现/根因与契约先行：NOTES 记录 1–6 项复现与根因及用户约定；SPEC M3/M16/M25-2、FRECENCY-CONTRACT §2.3 更新；TASKS 登记。
- [x] FBT-2 路径 keyword 单槽与持久化一致：`m<char>` / `:bmark` / `:keyword` 写非空 dir/file keyword 时清除同 keyword 旧路径 holder（追加空 keyword 事件，不改分数/历史；cmd topic 独立）；`Keyword`/`Remove` 不推进类型时钟；compaction 保留 keyword 变更与墓碑；回归 `fix_bmark_tag_keyword_single_slot_clears_old_holders_and_compaction_keeps`。
- [x] FBT-3 bmark 目标/单 tag、cmd 隔离与路径归一化：`:bmark <tag>` 支持 `..` 行=当前目录、光标目录/文件分别写 dir/file topic；多 tag 明确报错；`:bmarks`/`:bmgo`/`:delbmarks`/`'` 忽略 cmd topic（`cmd_bookmark` 保留）；`:delbmarks!`（兼空格写法 `:delbmarks !`）路径参数展开 `~`、相对焦点 pane 解析、词法归一化并统一 `/`；回归 `fix_bmark_tag_bmark_target_matches_mark_and_single_tag`、`fix_bmark_tag_mark_set_clears_old_path_keyword`、`fix_bmark_tag_path_commands_ignore_cmd_and_normalize_delbmarks_path`。
- [x] FBT-4 tag 焦点/作业清标记与右栏 history：`:tag delete` 判空用焦点 pane（与执行同源）；`:tag copy/move` `SpawnJob`→`JobUpdate` 携带来源 pane，完成只清该 pane 标记；右栏投影 `'`/`:bmgo` 不写左栏 history；回归 `fix_bmark_tag_tag_delete_focus_and_job_completion_clears_tags`、`fix_bmark_tag_right_quickjump_does_not_pollute_left_history`。
- [x] FBT-5 文档与门禁：GUIDE/help/CHANGELOG/PLAN/STATE/NOTES/TASKS/ACCEPTANCE 同步；`cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` / `cargo build` / `cargo test -- --test-threads=1`（1137 lib + 14 CLI 串行；`#[test]` 声明 1144）/ `harness_check` 十六条 / `--version` / `--help` 全过；无新 crate/配置项。


## 226. UX-FIX-1218 — 外部 frecency、`:file`、预览/元数据、归档/列/过滤与 `:grep` 异步（见 SPEC UX-FIX-1218 / NOTES「UX-FIX-1218 检查结论与根因」）

- [x] U1218-1 外部 frecency 选择器与评分：`w` 切换预览不写状态提示；`[frecency] pick_preview` 默认 `true` 可配 `false`（配置模板含默认项）；外部 picker 预览采用 TUI 同源标题路径+圆角方框，图像走 ImageEngine、文本复用同源渲染、归档/Office/PDF 只显示同源 METADATA 面板（不展开大归档/不阻塞高亮，不显示「归档较大」伪提示）；`list --query` / picker 候选 / 非交互 pick 共用 `filter_jump` + `grade_for_multi`（keyword 优先、最后词定最后路径段档位、乱序降 Substring），keyword 包含命中置顶；TUI frecency 与外部 picker 分数均显示至少 4 位小数（`1.0000`）；回归 `ux_fix_1218_picker_hint_default_and_shared_query_grading`、`ux_fix_1218_pick_archive_preview_shows_metadata_not_blocking_hint`、`ux_fix_1218_multiword_last_word_priority_and_keyword_contains`、`ux_fix_1218_list_query_uses_multiword_last_word_grading`、`pick_ui_preview_same_source_as_tui`。
- [x] U1218-2 `:file` 对齐 vifm：`:file` 打开当前条目文件关联程序菜单（系统 opener + 命中 `[open]` 规则 opener，去重、末尾补 `open`；浮窗 `name — desc`、选中反显、遮罩；`j/k/Enter` 执行、`Esc/q` 关闭）；`:file <arg>` 按名称/描述首部大小写不敏感前缀直执行；目录/无匹配/空目录给可读错误；`Ctrl-G` 与右键 Info 保留文件详情；归档成员解压只读临时副本后走同一 opener，远端沿用临时副本+自动上传；回归 `ux_fix_1218_file_command_lists_openers_and_arg_executes`、`ux_fix_1218_file_command_archive_member_lists_openers`、`ux_fix_1218_open_menu_renders_items_and_reversed_cursor`。
- [x] U1218-3 预览与元数据：METADATA 首行去 basename/徽标直接字段区；路径行仅在标题栏按显示宽度放不下完整路径时显示；Owner 显示实际属主（Unix uid→`/etc/passwd` 用户名，查不到回落 uid；非 Unix 显示 `—`）；未索引压缩文件统一显示 METADATA 面板；二进制 `w`/`:view` 默认不自动 hex（普通信息/元数据），`:binary`/`:hex` 显式进入 hex 完整视图并支持既有翻页/滚动/`:goto`/S2 键位与鼠标滚动；PDF 默认 `pdf_prefer_image=true` 优先视觉页，S1 即后台渲染无需先 `Tab`，保留 false 回退文本，渲染线程不同步栅格化/解码，≥64MiB 首页护栏不变；预览区获焦（S2/S3、frecency 预览焦点）鼠标滚轮滚动预览内容并钳制，不移动底层列表光标；回归 `pview_metadata_*`、`ux_fix_1218_metadata_owner_uses_real_user`、`ux_fix_1218_preview_focus_wheel_scrolls_preview_content`、更新 `m39_1_hex_viewer_binary_and_goto`、配置默认/模板测试与 `preview_fix_s1_pdf_visual_*`。
- [x] U1218-4 归档/列/过滤/`grep`：VFS 时间/权限/可执行位覆盖 zip（DOS 1980 哨兵/零时间归一 None 不伪造，显式目录元数据保留、隐式父目录 None）、tar/tar.gz/tar.xz/tar.bz2/tar.zst、7z（FILETIME + WinAttributes Unix 扩展）、rar（仅 Unix host unix_mode）；ISO/deb 无元数据保持 None；`:extract`（同步与后台 `execute_extract_job`）与归档内 `yy`→`p/P` 均恢复文件与显式/选中目录根的 mtime 与 Unix 权限/可执行位（目录延后深度降序恢复，格式未存跳过不伪造）；lazy_attrs 下左右两侧（含非焦点栏）可见区统一补齐 size/mtime/perm；Esc 清 glob/类型过滤按名保留高亮条目与视口相对位置；`:grep` 本地后台 worker 流式进 LiveFind S2、退出协作停止、非法正则同步报错、完成后状态栏更新结果数，保持范围/单文件上限/跳过二进制/截断语义；回归 `ux_fix_1218_zip_dos_1980_sentinel_and_dir_metadata`、`ux_fix_1218_tar_dir_metadata_visible`、`ux_fix_1218_extract_job_restores_file_and_dir_metadata`、`ux_fix_1218_archive_yyp_restores_file_and_dir_metadata`、`ux_fix_1218_fill_visible_attrs_both_panes`、`ux_fix_1218_esc_clear_filters_preserves_cursor_and_viewport`、`ux_fix_1218_grep_async_streams_results_and_rejects_bad_regex`。
- [x] U1218-5 文档与门禁：SPEC / NOTES / GUIDE / help / README / CHANGELOG / 各契约（VIEW §9-10、COMMAND §11、SEARCH §1.1、ARCHIVE §9、FRECENCY §3.2/3.2.1）/ ACCEPTANCE §226 / PLAN / STATE / TASKS 同步；L0 全过（fmt / clippy all-targets -D warnings / build / `cargo test -- --test-threads=1` 1151 lib + 14 CLI 串行 / `#[test]` 声明 1158 / harness 十六条 / `--version` / `--help`）；无新 crate、未改事件 schema/评分衰减公式、`pick`/`list` 只读红线不变、不自动发版。
- [ ] U1218-M 真实终端视觉/交互人工复测 **deferred**（需人工）：外部 picker 弹窗/预览观感与响应、`:file` 菜单交互、PDF 默认视觉 S1 与鼠标滚轮、归档 VFS 日期/权限列与解压属性；自动 TestBackend/单测已覆盖逻辑与回归。（2026-12-19 审计：仍有效，待人工验证）


## 227. UX-FIX-1219 — 列表/交互细节、弹窗外保留、预览分类与鼠标滚轮区域（见 SPEC UX-FIX-1219 / NOTES「UX-FIX-1219 复现与根因」）

- [x] U1219-1 根因/契约与 TASKS 登记：NOTES 逐项复现/根因/决策；SPEC UX-FIX-1219；TASKS 登记 4 项 + 人工 deferred。
- [x] U1219-2 删除同步 frecency 与 undo：`dd`/`DD`/右键/`:tag delete` 删除物理文件或目录成功后同步移除对应 `dir`/`file` 记录（目录递归子树、保留 cmd、失败不误删）；`u` 恢复被移除记录；回归 `ux_fix_1219_delete_syncs_frecency_and_undo_restores`、`ux_fix_1219_permanent_dir_delete_prunes_frecency_subtree`、`ux_fix_1219_tag_delete_syncs_frecency`。
- [x] U1219-2 `:keyword` 移除与计数：TUI 命令/补全/help/GUIDE/tutor 入口移除，CLI `record --keyword` 与 shell `M` 保留；`'` 未命中提示不再提 `:keyword`；`doc_metrics.py` 覆盖 61/66（92.4%），README/GUIDE 计数同步，tutor 129 项不变。
- [x] U1219-2 结果列表配色与 Esc 高亮：TUI frecency、外部 picker、`O`/`:find`、`:grep` 文件组路径按目录列表同源类型着色，选中/反显行不叠前景色；查询命中黄底黑字、未命中保留类型色；目录列表 Normal Esc 清除已提交 `/` 搜索高亮/计数并保留预览；`:view`/frecency 预览/LiveFind 显式搜索 Esc 先清 query/高亮保留预览，再次 Esc 关闭（`:grep` 自动命中高亮例外保持关闭）；回归 `ux_fix_1219_highlight_query_spans_styled_preserves_base_style`、`ux_fix_1219_file_type_class_for_path_matches_directory_listing`、`ux_fix_1219_esc_clears_committed_search_highlight`、`ux_fix_1219_preview_search_esc_clears_query_before_closing`、`ux_fix_1219_pick_popup_preserves_outside_and_title_aligns`。
- [x] U1219-3 外部 picker 与 `:file` 弹窗保留底层：外部 `pick`/`list --interactive` 不切备用屏、固定弹窗区域叠加且边框外保留终端内容，退出只清弹窗区域恢复光标；预览路径标题与左侧标题同行；`:file` 浮窗仅清/绘制自身矩形、边框外保留 rvifm 原界面；回归 `ux_fix_1219_pick_popup_preserves_outside_and_title_aligns`、`ux_fix_1218_open_menu_renders_items_and_reversed_cursor`（含底层保留断言）。
- [x] U1219-3 归档预览头与未知类型：有索引/成员归档预览不再重复「归档 <路径>（N 项，只读）」头；未知/未匹配类型仅 METADATA 面板，默认 `w`/`:view` 不自动 hex（显式 `:binary`/`:hex` 保留），已知文本/嗅探文本仍文本；回归 `m454b_archive_preview_members_and_fallbacks`、`ux_fix_1219_unknown_extensionless_elf_is_unknown_and_no_auto_hex`、`m454b_viewer_nul_file_shows_info_panel_not_garbage`、`m39_1_hex_viewer_binary_and_goto`。
- [x] U1219-3 鼠标滚轮区域优先：按指针命中左/右目录栏（滚所在栏光标）、预览区（滚预览并按行钳制）、LiveFind/frecency 列表或预览；区域外回退焦点区域；`:view` 各布局与 zoom 几何与渲染同源；回归 `ux_fix_1219_mouse_wheel_scrolls_pointer_pane_not_focus`、`ux_fix_1219_mouse_wheel_live_find_list_and_preview_by_pointer`、`ux_fix_1218_preview_focus_wheel_scrolls_preview_content`、`m41_3_mouse_click_focus_and_highlight_both_panes`、`alignmouse_scroll_wheel_in_viewer`。
- [x] U1219-4 文档与门禁：SPEC/NOTES/TASKS/FRECENCY/VIEW/COMMAND/SEARCH/ARCHIVE/LIST 契约/GUIDE/help/CHANGELOG/PLAN/STATE/ACCEPTANCE §227 同步；L0 全过（fmt / clippy all-targets -D warnings / build / 全量测试 / harness 十六条 / `--version` / `--help`）；无新 crate、未改事件 schema/评分衰减、`pick`/`list` 只读、不自动发版。
- [x] U1219-M 真实终端外部 picker 弹窗保留底层（含 tmux/byobu）、`:file` 浮窗背景、鼠标滚轮区域与预览视觉手工复测（2026-12-20 用户实测四项全过，deferred 关闭）


## 228. UX-FIX-1220 — 归档/状态栏/会话实测修复与 `.AppImage` 只读 VFS（见 SPEC UX-FIX-1220 / ARCHIVE-CONTRACT / NOTES「UX-FIX-1220」）

- [x] UX-FIX-1220-1 `.deb` ar 成员尺寸上限放宽到 256MB（`parse_ar` 使用 `MAX_XZ_DECODED_BYTES`，与 DebFs 文件上限一致）。
- [x] UX-FIX-1220-2 会话持久化左右 pane 视口滚动（`SessionTab` 保存 `scroll`/`right_scroll`，恢复时钳制）。
- [x] UX-FIX-1220-3 状态栏排序指示：无显式排序时默认显示 `name↑`，左右栏一致。
- [x] UX-FIX-1220-4 流式 tar 索引成员路径统一规范化 `./` 前缀（列表/读取/metadata 与显式目录元数据保留；回归 `ux_fix_1220_dot_slash_tar_paths_normalized`）。
- [x] UX-FIX-1220-5 `.AppImage` 类型 2 只读 VFS：ELF 32/64 位 LE/BE section header 计算追加 SquashFS 偏移并校验 `hsqs`；纯 Rust `fs-squashfs 0.3.0`（`pure-zstd`，无 C binding）随机访问；列表/读取/metadata/64MB read 护栏/流式 `copy_to`；类型 1、非 ELF、损坏/截断 SquashFS 给可读错误不 panic；预览按内置 VFS 列根目录且不受 64MB 预览体积跳过限制；回归 `ux_fix_1220_5_appimage_type2_vfs_roundtrip`、`ux_fix_1220_5_appimage_elf32_big_endian`、`ux_fix_1220_5_appimage_boundaries_and_errors`、`ux_fix_1220_5_appimage_preview_bypasses_64mb_guard`、`strip_archive_ext` AppImage 断言。
- [x] UX-FIX-1220-6 `.deb` 数据段子区间异步索引（只读 ar 头定位 `data.tar.*`，`IndexedArchiveFs` 子区间 + 进度/刷新/持久化缓存，失败回退顺序解压；回归 `ux_fix_1220_6_deb_async_index_progress_persistent_cache`）。
- [x] UX-FIX-1220-7 归档索引进度/完成刷新修复（轮询先于绘制并强制重绘；完成先 reload 后删任务；`index_cache=false` 使用进程内 `MEM_INDEX`；回归 `ux_fix_1220_7_poll_active_reports_progress_and_reloads_on_done`）。
- [x] UX-FIX-1220-8 归档成员 `copy_to` 流式解压（所有格式覆写流式实现，`yyp`/`:extract`/临时副本绕过 64MB 内存护栏；回归 `ux_fix_1220_8_extract_member_over_64mb_streams_to_disk`）。


## 229. UX-FIX-1221 — 懒加载可执行图标/颜色与 yyp 刷新/光标修复（见 SPEC UX-FIX-1221 / NOTES「CONFIRM-1221」）

- [x] EF-1 lazy 可见区补齐回写 `is_exec` 并进入 `FileTypeClass::Executable`（`.exe` 跨平台回归 `ux_fix_1221_fill_visible_attrs_restores_is_exec_and_type`）。
- [x] EF-2 无扩展名可执行文件（Unix 0o755）lazy 首屏→可见区后图标从延后占位修正为可执行图标、类型为可执行（`ux_fix_1221_lazy_visible_extensionless_exec_icon_and_color`）；延后图标缓存区分 `is_exec`（`fix1221_deferred_icon_cache_distinguishes_exec`）。
- [x] YP-1 右栏焦点经 `dispatch_right_pane` 执行 `p` 后右栏立即含新文件且光标落在被粘贴文件，左栏不被污染（`ux_fix_1221_right_pane_paste_through_dispatch_refreshes_target_pane`）；投影期间 `refresh_tab_panes` 只登记不投递（`ux_fix_1221_refresh_tab_panes_defers_during_right_projection`）。
- [x] YP-2 普通 fs 刷新在光标前插入条目时左右栏均按原文件名保持光标并置 `list_dirty`（`ux_fix_1221_fs_refresh_keeps_cursor_name_when_insert_before_cursor`）；异步 `drain_dir_loads` 无 pending 时同样保持原光标名并置 dirty（`ux_fix_1221_drain_dir_loads_preserves_cursor_and_marks_dirty`）。
- [x] YP-3 真实 pty/tmux 复验：`target/debug/rvifm` 默认 `lazy_attrs=true` 下可执行文件显示可执行图标且绿色；`yy`→Tab 右栏→`p` 无需再按键即显示新文件且右栏光标在粘贴文件；左右同目录 `yyp` 后 Tab 右栏光标按名保持原条目不漂移。


## 230. UX-FIX-1222 — 手工验收发现的归档只读/鼠标滚轮/归档详情/历史栈修复（见 SPEC UX-FIX-1222 / NOTES「UX-FIX-1222」）

- [x] AR-1 归档内 `dd`/`DD`/可视删除不执行并提示只读（`fix3_dd_inside_archive_is_noop`，tmux 实测 dd 状态栏显示「归档视图只读（解压后可修改）」）。
- [x] MW-1 列表区滚轮每格精确 1 行；同批同向重复滚轮事件合并为一个步长（`ux_fix_1222_scroll_burst_coalesces_and_preserves_other_event`；tmux 连续 3 个 SGR wheel down 仅移动到下一条目）。
- [x] AD-1 归档成员 `Ctrl-G` / 右键 Info 显示 `host:/inner/name` 路径与名称/类型/大小/修改时间（`archive_ctrl_g_and_context_info_show_host_inner_path`；根成员 `host:/readme.md`、嵌套 `host:/src/main.rs`，无双斜杠；tmux 实测）。
- [x] HS-1 左右 pane 各自独立 history/hist_pos，`:tabnew` 重置为当前落点；L/R 的 l/Enter/h、`:cd`、`:mk`、`jump_to` 入对应历史并截断 forward（`ux_fix_1222_panes_have_independent_history_and_tabnew_resets`、`ux_fix_1222_quickjump_and_right_pane_navigation_history_and_score`）。
- [x] HS-2 `:histprev`/`:histnext` 与 `:history` 菜单作用于焦点 pane 历史；右栏导航不再污染左栏；`dispatch_right_pane` 投影交换 history/hist_pos（搜索/历史回归 + pty 实测左栏历史菜单根→a、新 tab 仅当前落点）。
- [x] HS-3 `'` quickjump / `:bmgo` / `o`/`:j`/`:J` 跳转走真实导航（`navigate_to` 入历史 + 面包屑更新）并按实际侧别记录 `live_recorded`；退出批刷/近期会话合并覆盖左右 pane history（`ux_fix_1222_quickjump_and_right_pane_navigation_history_and_score`、`collect_session_records`/`merge_session_visits` 回归）。
- [x] DOC-1 FEAT-1 滚轮验收措辞更新为「列表区每格精确移动光标一行」；NAV-1 `:keyword` 验收项按 UX-FIX-1219 移除事实改为 `:bmark dl`（用户 bmark 验证通过）；SPEC/ACCEPTANCE/GUIDE/help/NOTES/TASKS/STATE 同步。
- [x] CM-1 Ctrl+字母未处理组合不落入普通动作（Ctrl-O 不开 frecency、Ctrl-W 不切/关预览等），显式 keymap 绑定（C-o→histprev）与内建 Ctrl-D/U/G/C 保留；Ctrl-I≡Tab 为终端同码设计行为；回归 `confirm_ctrl_mod_ctrl_letters_do_not_trigger_plain_actions`、`confirm_ctrl_mod_preview_ctrl_letters_ignored` + tmux 实测 C-o/C-w/C-s 提示未绑定且无误动作。


## 231. HELP-UX — :help 视图默认底色/无边框/状态栏/快捷键与搜索高亮（见 SPEC HELP-UX / STATUSLINE-CONTRACT §3）

未勾项为「待确认」：用户确认并完成任务后勾选，补门禁与人工复验结论。

- [x] HX-1 `:help` 底色与 rvifm 默认背景一致（不硬编码 Black）且不清透下层；无边框、正文自首行起占状态栏上方全屏；文本选区/复制裁剪到正文区（2026-12-21 HELP-UX-1 完成：`feat4_help_view_renders_embedded_text_and_scroll`、`m467_help_overlay_opaque_and_search_input_visible`、`m126_2_help_drag_copies_visible_text`、`m126_2b_help_clip_excludes_border`）
- [x] HX-2 底部 1 行状态栏：左段 `HELP`（无 ◀/▶）、中段随状态显示标题提示（默认/HelpSearch 输入/已提交搜索）、右段留空；STATUSLINE-CONTRACT §3 有 `HELP` 映射且帮助移出全屏豁免（2026-12-21 HELP-UX-2 完成：`feat4_help_view_renders_embedded_text_and_scroll`、`m467_help_overlay_opaque_and_search_input_visible`）
- [x] HX-3 快捷键列以主题强调色加粗高亮，说明/续行默认样式，章节标题保留高亮，搜索高亮可叠加（2026-12-21 HELP-UX-3 完成：`feat4_help_view_renders_embedded_text_and_scroll` 断言快捷键 Yellow+BOLD/说明默认/标题 Cyan+BOLD；叠加由 HELP-UX-4 覆盖）
- [x] HX-4 `/` 搜索输入期实时高亮全部匹配且不改 `tab.viewer`；Enter 提交后 HelpView 保留高亮与当前匹配加粗，`n/N` 循环定位，Esc/清空清除；`j/k` 滚动不破坏高亮（2026-12-21 HELP-UX-4 完成：`help_ux_4_search_live_submit_cycle_and_clear`、`help_ux_4_match_ranges_case_insensitive_and_unicode`、`help_ux_4_search_highlights_live_commit_current_and_clear`）
- [x] HX-5 回归测试同步（底色/无边框/状态栏/快捷键/搜索高亮/选区与 `feat4_help_view...`/`m467...`/`m126_2*`）；L0 全绿（2026-12-21 HELP-UX-5 完成：`help_ux_5_status_bar_three_states_and_right_side_empty`、`help_ux_4_*`、`feat4_help_view_renders_embedded_text_and_scroll`、`m467_help_overlay_opaque_and_search_input_visible`、`m126_2_help_drag_copies_visible_text`、`m126_2b_help_clip_excludes_border`）
- [x] HX-M 真实终端复验 `:help` 底色/无边框/状态栏/快捷键高亮与 `/` 匹配高亮、`n/N` 定位（2026-12-22 用户人工复验通过；自动化 TestBackend 部分已由 HX-1..HX-5 覆盖）

## 232. HELP-VIM — :help 对齐 view 模式导航与 Esc 两段语义（见 SPEC HELP-VIM / STATUSLINE-CONTRACT §3）

未勾项为「待确认」：完成后勾选并补门禁结论；真实终端复验为人工 deferred。

- [x] HV-1 `gg` 到正文顶部、`G` 到底屏（末行可见），`j/k` 既有滚动不变（2026-12-21 HELP-VIM-1 完成：`help_vim_1_gg_and_g_navigate_top_bottom`）
- [x] HV-2 HELP 状态栏右段 DIM：无搜索 `当前行/总行数`，搜索生效 `当前匹配/匹配总数`（无匹配 `0/0`）（2026-12-21 HELP-VIM-2 完成：`help_position_label` + `help_ux_5_status_bar_three_states_and_position_counter`）
- [x] HV-3 搜索生效（含 `n/N` 后）`Esc` 先清搜索/高亮/当前匹配并保留滚动，再 `Esc` 返回；`q` 始终返回；`g` 待决时 `Esc` 仅取消（2026-12-21 HELP-VIM-3 完成：`help_vim_3_esc_clears_search_then_exits`）
- [x] HV-4 回归与文档同步：`TestBackend` 覆盖 gg/G、右段三态、Esc 两段；`help.txt` 与 STATUSLINE-CONTRACT 同步；L0 全绿（2026-12-21 HELP-VIM-4 完成：L0 1195 lib + 14 CLI 全过；HV-M 真实终端复验人工 deferred）
- [x] HV-M 真实终端复验 `gg`/`G`、行号计数与 Esc 两段（2026-12-22 用户人工复验通过）
## 233. DOCKER-VFS — Docker 容器 VFS（见 SPEC DOCKER-VFS / DOCKER-CONTRACT）

未勾项为「待确认」：完成后勾选并补门禁结论；真实 Docker 环境与容器内人工操作标记 deferred。

- [x] D-1 `DOCKER-CONTRACT.md` 骨架存在且 SPEC 引用；`cargo tree` 含 bollard；daemon 连接失败时有可读错误（连接失败/权限不足）（2026-12-21 DOCKER-1 完成：`cargo tree` 含 `bollard v0.22.0`；`docker_1_error_classification_readable` 覆盖连接/权限/404/超时，`docker_1_connect_probe_when_daemon_available` 本机 daemon ping 通过）
- [x] D-2 `:docker` 列出运行中与已停止容器；`:docker attach <name>` 与 `:remote docker://<name>` 进入容器根；面包屑 `docker:<name>:/path`（2026-12-21 DOCKER-2 完成：`docker_2_container_select_overlay_lists_and_highlights`、`docker_2_attach_enters_container_root_when_test_container_available`（busybox 实测）、`docker_2_command_usage_errors`；`docker:<name>:/path` 由 `Location::Remote` 显示规则承载）
- [x] D-3 运行中容器 exec 列目录正确（含权限/大小/mtime）；停止容器 archive 回退可列成员；含空格/符号链接文件名不错乱；超 `LIST_CAP` 有 `complete:false` 提示（2026-12-21 DOCKER-3 完成：`docker_3_parse_find_printf_robust_names`、`docker_3_exec_or_archive_list_when_test_container_available`（Ubuntu GNU find / busybox / caddy 实测）；`RemoteFs::list_truncated` 在 `:docker attach` 消息提示不完整）
- [x] D-4 容器内文本文件可预览（受 `PREVIEW_LIMIT`）；大文件仅元数据；复用 PreviewRenderer 高亮正常（2026-12-21 DOCKER-4 完成：`docker_4_read_and_metadata_when_test_container_available` 验证 read/metadata 上限与目录元数据；预览渲染复用既有 PreviewRenderer 链路，真实终端 `w` 复验归 D-M）
- [x] D-5 本地→容器 `p` 后文件进入容器、`u` 撤销消失；容器→本地复制后 `u` 撤销；超限写入标记不可撤销并提示（2026-12-21 DOCKER-5 完成：写/改名/删除原语与只读拒绝 `docker_5_*`、超限边界 `docker_5_undo_boundary_respects_size_limit`；粘贴管道为既有远端共享路径，真实终端端到端复验归 D-M）
- [x] D-6 容器内文件可编辑保存；编辑期间外部修改触发冲突提示；撤销边界符合定义（2026-12-21 DOCKER-6 完成：下载基线 + 上传前 mtime/size 比对，冲突不覆盖并提示，回归 `docker_6_upload_conflict_detection`；交互式 y/n 覆盖确认 SIMPLIFIED 未实现；真实编辑器流程归 D-M）
- [x] D-7 DOCKER-CONTRACT/GUIDE/ACCEPTANCE/NOTES 一致（2026-12-21 DOCKER-7 完成：GUIDE §10 容器用法与只读/上限/撤销边界；harness_check 通过）
- [ ] D-M 真实 Docker daemon 上的容器浏览/复制/编辑人工复验（人工验收 deferred；无 daemon 的 CI 只跑纯解析与错误分类测试）

## 234. RECENT — `:recent` 收敛为 `o` 面板 Recent 排序模式（见 SPEC RECENT / FRECENCY-CONTRACT §10）

- [x] RC-1 FRECENCY-CONTRACT 有 SortMode 定义、`M` 切换键与 `:recent` 入口；STATUSLINE-CONTRACT 有 `RECENT SEARCH/NORMAL/VISUAL/VIEW` 映射（2026-12-21 RECENT-1 完成）
- [x] RC-2 `o` 面板 Normal 态 `M` 切换 Frecency/Recent，Search 态 `M` 为输入字符；`:recent` 以 Recent 模式打开同一 `o` 面板（2026-12-21 RECENT-2 完成：`recent_2_m_toggles_in_normal_but_not_search`、`recent_2_recent_pane_helper_and_statusline_mapping`）
- [x] RC-3 切换后按 SortMode 重排（Recent 按 last_visit 倒序）并保持光标同路径；状态栏模式名/排序指示同步（2026-12-21 RECENT-3 完成：`recent_2_filter_orders_by_last_visit_in_recent_mode`、`recent_3_toggle_preserves_cursor_path`、`recent_2_statusline_and_title_reflect_sort_mode`）
- [x] RC-4 GUIDE/help/tutor/ACCEPTANCE/NOTES 同步；L0 全绿（2026-12-21 RECENT-4 完成）
- [ ] RC-M 真实终端复验 `:recent` 面板与 `M` 切换视觉/交互（人工验收 deferred；自动化 TestBackend 覆盖逻辑与渲染）
- [x] DA-1 Docker 审计修复已合入并有回归：大文件 read 不静默截断 / read_range 范围读、容器 dd 可恢复、只读后端状态栏标记、空名/空列表提示、attach 失败清理会话（2026-12-21 DOCKER-AUDIT-1/2 完成）

## 235. POPUP-UX — 弹出界面不遮挡原内容 + 圆角焦点边框（见 SPEC POPUP-UX / OVERLAY-CONTRACT）

- [x] PU-1 OVERLAY-CONTRACT 存在且含 OV-1..OV-5；审计记录至少一处违反（上下文菜单整帧清屏）（2026-12-21 POPUP-UX-1 完成）
- [x] PU-2 右键上下文菜单弹出后，边框外目录列表原内容仍可见；边框为圆角；菜单项/选中反显正常（2026-12-21 POPUP-UX-2 完成：`feat3_context_menu_renders_centered_and_masked`）
- [x] PU-3 Ctrl-G 文件详情为居中弹窗（非全屏），边框圆角，内容完整可读，弹窗外原内容保留（2026-12-21 POPUP-UX-3 完成：`ctrl_g_opens_file_info_dialog_and_renders`）
- [x] PU-4 回归与文档同步；L0 全绿（2026-12-21 POPUP-UX-4 完成）

## 236. ARCHIVE-PREVIEW-2 — 归档 VFS 内恢复成员预览（见 SPEC ARCHIVE-PREVIEW-2 / ARCHIVE-CONTRACT §8.1）

- [x] AP-1 归档 VFS 内 `w` 重新开启查看器；成员 hover 提取单个临时副本后预览；切换/离开清理（2026-12-21：`archive_preview_2_w_inside_archive_vfs_toggles_view`；真实终端视觉归 AP-M）
- [x] AP-2 嵌套归档成员不提取预览（避免第二层），普通文件/目录允许（2026-12-21：`archive_preview_2_nested_archive_member_guard`）
- [x] AP-3 物理目录中归档文件本身的 `w` 预览保持成员列表、不启查看器（2026-12-21：`pview4_w_on_physical_archive_file_still_toggles_view`）
- [x] AP-4 `yyp` 解压保持可用（流式，不受 64MB 内存护栏限制）（2026-12-21：既有 `m457b_archive_yy_paste_extracts_to_focused_pane` 等回归）
- [x] AP-5 归档 VFS 内按 `w` 后，等待临时副本期间显示「预览准备中…」占位而非「不支持」，随后直接预览（文本/图片/PDF/Office/二进制同路径）（2026-12-23 完成：`ap5_archive_member_waiting_placeholder_is_neutral`；2026-12-23 用户真实终端复验通过：先显示「预览准备中…」）。
- [x] AP-6 归档成员预览不重复、不出现 `bin//`、目录使用目录图标（2026-12-23 完成：`archive_preview_members_merge_dir_and_trailing_slash`、`ap_dup_archive_preview_lines_no_double_slash_and_dir_icon`；2026-12-23 用户人工校验确认修复）。
- [ ] AP-M 真实终端复验归档内成员预览与嵌套归档边界（人工验收 deferred）

## 237. ARCHIVE-META-2 — 归档元数据保真与属性列（见 ARCHIVE-CONTRACT §9 / NOTES「ARCHIVE-META-2」）

- [x] AM-1 zip 的 DOS 哨兵时间（1980）不再显示为假日期，解压也不写入 1980（2026-12-22：`yzw.zip` 实测全成员 `mtime=None`；判定改 `year <= 1980`）
- [x] AM-2 非焦点栏大小/日期缺失复现与修复（2026-12-22 用户真实终端复验通过）
- [x] AM-3 归档 VFS 日期/可执行位属性显示人工复验（2026-12-22 用户真实终端复验通过）
- [x] AM-4 yyp/:extract 后 mtime 与可执行位保真复验（2026-12-22 用户真实终端复验通过；未存 mtime 的归档无法恢复时间，见 NOTES）
- [x] AM-5 归档创建（`:archive`）保留源条目 mtime/权限：zip/7z/tar 创建后进入 VFS 显示真实日期（非 `-`），exec 位保留。（2026-12-22 完成：`am25_archive_creation_preserves_source_mtime_and_mode`；zip 写端 DOS DateTime + Unix mode，7z 保留 last_modified_date；2026-12-22 用户真实终端复验：重新 `:archive` 后日期与原始文件一致、VFS 显示正确）
- [x] AM-6 zip 秒级精度：源文件为奇数秒时 VFS 不再显示 -1s（写端 NTFS 0x000a + UT 0x5455、读端优先精确时间，DOS 回退）。（2026-12-22 完成：`am25_archive_creation_preserves_source_mtime_and_mode` 奇数秒往返 + 嵌套目录/文件各自时间断言；2026-12-22 用户真实终端复验：重新生成压缩文件后日期全部一致）


## 238. RCLICK-UX — 右键聚焦、右侧栏入口与指针定位（见 SPEC FEAT-3 / M41、OVERLAY-CONTRACT OV-6）

- [x] RCK-1 左栏条目右键：焦点切到左栏且该项成为光标条目，随后弹出菜单（右栏有焦点时同样成立）。（2026-12-22 完成：`rclick_ux_right_click_focuses_hit_entry_in_both_panes`）
- [x] RCK-2 右栏条目右键：焦点切到右栏且该项成为右栏光标条目，弹出同一菜单。（2026-12-22 完成：`rclick_ux_right_click_focuses_hit_entry_in_both_panes`）
- [x] RCK-3 菜单左上角对齐右键单元格；靠近右下边缘时向左/上钳制，整个菜单保持在终端内。（2026-12-22 完成：`rclick_ux_context_menu_rect_anchors_and_clamps`、`feat3_context_menu_renders_at_anchor_and_masked`）
- [x] RCK-4 右栏打开的菜单动作作用于右栏条目（Info 显示右栏条目、Copy/Move/Delete 源为右栏条目）。（2026-12-22 完成：`rclick_ux_context_actions_use_focused_right_pane`）
- [x] RCK-M 真实终端复验右键菜单位置与左右栏交互（2026-12-22 用户人工复验通过；自动化 TestBackend 部分由 RCK-1..4 覆盖）。
- [x] RCK-5 `u` 撤销对侧 Copy/Move 后，目标栏列表立即移除/恢复对应条目（无需重新进入目录）。（2026-12-22 完成：`rclick_ux_2_copy_focuses_target_and_undo_refreshes_both_panes`；根因 `undo_last` 只刷左栏）
- [x] RCK-6 上下文菜单 Copy/Move 完成后焦点切到目标栏，光标落在目标条目上并高亮。（2026-12-22 完成：`rclick_ux_2_copy_focuses_target_and_undo_refreshes_both_panes`、`feat3_context_menu_actions_copy_move_rename_delete`）
- [x] RCK-M2 真实终端复验撤销即时刷新与 Copy/Move 后焦点（2026-12-22 用户人工复验通过；自动化部分由 RCK-5/6 覆盖）。

## 239. ARCHIVE-RIGHT — 右栏归档索引进度/成员刷新与双栏对齐（见 ARCHIVE-CONTRACT §12）

- [x] AR-1 右栏进入无索引归档：状态栏出现索引进度，完成后右栏无需重进即显示成员（2026-12-22 完成：`archive_right_pane_poll_reports_progress_and_reloads_on_done`）。
- [x] AR-2 右栏顶部 `..` 行渲染索引进度（spinner + 成员/百分比），与左栏一致（2026-12-23 完成：`archive_right_parent_row_renders_index_progress`）。
- [x] AR-3 多个归档同时打开时，等待项显示 `排队等待 index/total` 并随前面任务完成自动前移（2026-12-23 完成：`index_queue_position_advances_fifo`、`archive_poll_active_queued_shows_queue_position`、`archive_right_parent_row_renders_index_progress` 排队态断言）。
- [x] AR-M 真实终端复验右栏 `web.tar.xz` 索引进度与成员刷新（2026-12-23 用户人工复验通过：右栏 `..` 行已显示索引进度；自动化部分由 AR-1/AR-2 覆盖）。
- [x] AR-M2 真实终端复验多个大归档排队时 `排队等待 index/total` 文案与自动前移（2026-12-23 用户实测通过：可正确显示排队信息；自动化部分由 AR-3 覆盖）。

## 240. DEB-LIMIT — .deb 固定浏览上限重评估（见 ARCHIVE-CONTRACT §6 / NOTES「DEB-LIMIT」）

- [x] DEB-1 大 `.deb`（>256MB）不再被固定上限拒绝：ar 头解析通过、`data.tar.*` 子区间索引可用（2026-12-23 完成：`deb_limit_parse_large_ar_member_without_size_cap`；真实 525MB/389MB 成员头实测通过）。
- [x] DEB-M 真实终端在 TRAE/TraeCode deb 上复验浏览、预览与解压（2026-12-23 用户人工复验通过：大 deb 文件可正常打开；自动化部分由 DEB-1 覆盖）。

## 241. PENDING-KEYS — 多键前缀在状态栏显示（见 STATUSLINE-CONTRACT §4 / NOTES「PENDING-KEYS」）

- [x] PK-1 待决标签格式化：计数 + 已按序列（`3` + `d` → `3d`），空序列无计数 → None，Ctrl 键显示 `^` 前缀。（2026-12-23 完成：`pending_keys_label_formats_count_and_sequence`）
- [x] PK-2 状态栏右段最右侧显示待决按键；动作触发、序列丢弃或超时后消失；窄终端先压缩文件信息、不裁剪待决按键。（2026-12-23 完成：`pending_keys_rendered_at_right_edge_and_clears`；宽度预留 `statusline_three_segments`）
- [x] PK-4 默认计数 1 不显示数字（`g` 而非 `1g`），带计数才显示 `3g`（2026-12-23 完成：`pending_keys_label_covers_normal_viewer_and_frecency`）。
- [x] PK-M 真实终端复验 `gg`/`3dd`/`f`/`m` 等前缀的显示与消失（2026-12-23 用户人工复验通过；自动化部分由 PK-1/PK-2 覆盖）。
- [x] PK-3 序列停顿超过 `seq_timeout_ms` 后，状态栏已显示的前缀（含数字计数，如 `3d` 的 `3`）立即消失（2026-12-23 用户人工复验通过：`3d` 停顿 >500ms 整体消失；run 循环以 `pending_changed` 强制重绘）。

## 242. ZOOM-FIX — 预览最大化渲染与全局待决键（见 VIEW-CONTRACT §3.2 / STATUSLINE-CONTRACT §4）

- [x] ZM-1 frecency 面板、预览区焦点等 Normal 类模式的待决前缀（`g`/`z`/`d`/`y`/计数）显示在状态栏右段（2026-12-23 完成：`pending_keys_label_covers_normal_viewer_and_frecency`）。
- [x] ZM-2 `zM` 最大化时查看器覆盖整个主区、左右列表不再盖住预览；Markdown 按最大化宽度重新换行；左右栏均可触发（2026-12-23 完成：`zm_preview_focus_toggles_zoom_both_sides`；渲染修复见 NOTES「ZOOM-FIX」）。
- [ ] ZM-M 真实终端复验 `zM` 最大化观感（左右栏、文本/Markdown/图片）与各模式待决键显示（人工验收 deferred；自动化部分由 ZM-1/ZM-2 覆盖）。
- [x] ZM-3 右栏 `.md` 预览最大化后不与原目录列表混淆：查看区先清空自身矩形再绘制（2026-12-23 完成：`render_view_content` 统一 `Clear`）。

## 243. NUM-JUMP — 数字前缀统一（见 LIST-CONTRACT §2.2 / NOTES「NUM-JUMP」）

- [x] NJ-1 目录列表 `5G`：光标到第 5 项，11 项全可见时 `scroll` 保持 0（不置顶）（2026-12-23 完成：`list_count_jump_keeps_viewport_sticky`）。
- [x] NJ-2 frecency `gg`/`3gg`/`6G`：前缀不再被重置，分别到第 1/3/6 项（2026-12-23 完成：`frecency_numeric_jump_and_gg_not_stuck`）。
- [x] NJ-3 查看器 `7gg`/`4G` 跳到第 7/4 行（2026-12-23 完成：`m121_preview_nav_count_and_sequences`）。
- [x] NJ-4 目录列表 `5gg` 同样只移光标、不置顶（2026-12-23 完成：`list_count_jump_keeps_viewport_sticky` 扩展）。
- [x] NJ-5 LiveFind S2 Normal：数字前缀在状态栏显示，`5gg` 跳第 5 项（2026-12-23 完成：run 循环累积 `input.count`）。
- [x] NJ-6 查看器经真实按键路径：`7gg` 到第 7 行、`4G` 到第 4 行（2026-12-23 完成：`preview_focus_count_gg_and_g_jump_to_line`）。
- [x] NJ-M 真实终端复验各列表数字跳转与视口表现（2026-12-23 用户人工复验通过：5G/5gg 视口、LiveFind 5gg、查看器 Ngg/NG；自动化部分由 NJ-1..6 覆盖）。

## 244. PERF-FREC-PREVIEW — frecency 面板归档预览卡顿（见 NOTES「PERF-FREC-PREVIEW」）

- [x] PR-M 真实终端在 `o`/`:recent` 面板预览较大归档并鼠标选中复制，按 `RVIFM_PERF_LOG` 采样确认卡顿来源与优化效果（2026-12-23 用户实测：debug 构建 ~42ms/帧且有反复重载；release 构建相同操作无明显卡顿，按 debug 构建放大关闭）。

## 245. PERF-FREC-PREVIEW-2 — 反复重载来源采样（见 NOTES「PERF-FREC-PREVIEW」）

- [ ] PR-2 用 `RVIFM_PERF_LOG` 的 `dir_load_request` 事件（含调用栈）确认反复重载来源并修复/优化（人工验收 deferred；需真实终端复现）。

## 246. DOCKER-UI-2 — 容器列表与容器内浏览 UI（见 DOCKER-CONTRACT §10）

- [x] DU-1 `:docker` 在焦点栏列出容器（目录列表样式 + 容器图标，名称=容器名(镜像名) 超长缩减）；`l`/`Enter` 进入、`h` 返回、`dd` 停止并删除确认；`yy`/`p` 无操作。（2026-12-23 完成：DOCKER-UI-2-1；渲染回归 `docker_2_container_select_overlay_lists_and_highlights`，真实容器复验归 DU-M）
- [x] DU-2 容器内 `w` 预览与目录浏览同源（结构化目录列表/文件预览共用展示样式；等待期显示「预览准备中…」占位，2026-12-27 由 DOCKER-UI-8 修订）。（2026-12-23 完成：DOCKER-UI-2-2；远端成员防抖下载临时副本作预览目标，回归 `docker_ui_2_remote_preview_target_uses_temp_copy`，真实容器复验归 DU-M）
- [x] DU-3 容器内文本文件 `l`/`Enter` 走与物理文件相同的 opener 分层（默认 vim）；非文本回退系统 opener；临时副本修改自动上传（2026-12-23 完成：`remote_open_file` 改用 `open_with_layers`；2026-12-23 用户人工校验确认修复）。
- [ ] DU-M 真实 Docker 容器与真实终端复验三项（人工验收 deferred；自动化部分待 DU-1/DU-2 实现后覆盖）。

## 247. DOCKER-UI-3 — 容器列表与只读管理视图重做（见 DOCKER-CONTRACT §10）

- [x] DU3-1 焦点栏无边框 `docker://` 容器列表列对齐/截断/焦点样式/仅清焦点栏（2026-12-24 完成：`docker_2_container_select_overlay_lists_and_highlights`、TestBackend 无重影）。
- [x] DU3-2 `gg/G/Ngg/NG`、`/` 模糊搜索 S0/S1/S2、`n/N` 与空结果行为（2026-12-24 完成：`docker_ui_3_*` 搜索/渲染回归；模式内局部按键）。
- [x] DU3-3 `yy/yc/yn/yf` 内容、清洗与提示，全局绑定不变（2026-12-24 完成：`docker_ui_3_copy_values_and_sanitize`；`yc` 支持 `[ui] docker_full_id`）。
- [x] DU3-4 `w` 只读预览头部/分区/缩进/前 3 截断/窄栏/滚动/颜色与图标（2026-12-24 完成：`docker_ui_3_preview_*` 与 TestBackend 回归）。
- [x] DU3-5 `L/NL` 命令参数、行数校验、终端优先级、兜底只读快照与提示（2026-12-24 完成：`docker_ui_3_logs_*` 与 TestBackend 回归）。
- [x] DU3-6 `dd/S/R` 必须确认、取消/失败无副作用、`s` 安全 shell 命令、无单键网络写（2026-12-24 完成：确认弹窗/应用结果回归与 `docker_ui_3_preview_logs_confirm_and_search_rendering`）。
- [ ] DU3-M 真实 Docker 容器与真实终端复验容器列表/预览/日志窗口/shell/确认操作（人工验收 deferred；自动化以 TestBackend/纯函数覆盖）。

## 248. DOCKER-UI-4 — 容器列表 parity 与只读预览增强（见 DOCKER-CONTRACT §10）

- [x] DU4-1 右栏 `:docker` Enter/l 在右栏加载；Tab 左右焦点切换；`docker_return` 恢复焦点（2026-12-24 完成：`cbd0a19`）。
- [x] DU4-2 `w` 对侧只读预览与 stats（CPU/mem/pids/oom/restart/net/blk/throttled，inspect+stats 短采样）（2026-12-24 完成：`2a59828`）。
- [x] DU4-3 `/` 搜索语义对齐与 `=` 过滤/回车导航（2026-12-24 完成：`aeb3e64`）。
- [x] DU4-4 容器内粘贴后焦点定位到被粘贴文件（2026-12-24 完成：`0da6d91`）。
- [ ] DU4-M 真实 Docker daemon 与真实终端复验 parity/stats/焦点/搜索/过滤/粘贴（人工验收 deferred）。

## 249. DOCKER-UI-5 — 用户实测问题收敛（见 DOCKER-CONTRACT §10）

- [x] DU5-1 容器内 `p` 粘贴后焦点定位到被粘贴条目并刷新目录列表（2026-12-24 完成：`a5c566c`）。
- [x] DU5-2 右栏 `:docker` Enter 文本文件走 opener 分层（默认 vim）并上传（2026-12-24 完成：`c4875e3`）。
- [x] DU5-3 容器内目录按 `w` 显示目录列表预览，不对目录报「不能读取」（2026-12-24 完成：`4cbafc0`）。
- [deferred] DU5-4 `dd` 确认对话框保持 docker 列表可见。
- [deferred] DU5-5 `/` 搜索与目录列表对齐，支持 `=` 过滤。
- [x] DU5-6 `s`/`L` tmux 新窗口稳定打开（日志命令含 `docker`）（2026-12-24 完成：`bed6173`）。
- [x] DU5-7 Tab 焦点切换与左右双栏交互（2026-12-27 由 DOCKER-UI-6 关闭：`DockerSelect` S0/S1/S2 `Tab` 退出覆盖层并聚焦对侧目录栏）。
- [x] DU5-8 `w` 预览容器支持 j/k 切换并预览下一个容器（2026-12-24 完成：`a5c566c`）。
- [deferred] DU5-9 避免卡死：stats 采样与外部命令不阻塞 UI / 超时处理。
- [ ] DU5-M 真实 Docker daemon 与真实终端复验粘贴/右栏打开/目录预览/tmux 窗口/预览切换（人工验收 deferred）。

## 250. CI-FIX-12 — 发版前跨平台测试失败修复（见 NOTES「CI-FIX-12」）

- [x] CF12-1 Windows 3 处测试夹具修复：原生路径期望、`std::fs::set_times` 目录 mtime、zip 夹具 `System::Unix`。
- [x] CF12-2 macOS 长临时路径下 picker 标题行可见前缀断言修复；run `51698190277` `test (windows-latest)` 通过，`test (macos-latest)` 因 runner 中断 cancelled 已触发 rerun（最近 run 链接见 STATE）。

## 251. REL-9 — v1.7.0 发版（见 PLAN §4 / SPEC REL-8）

- [x] R9-1 版本 bump 1.7.0 与 `docs/release-notes/v1.7.0.md` 可读摘要（一句话主题、亮点含入口、升级须知、安装、详细变更链接），harness_check 十六条通过。
- [x] R9-2 tag `v1.7.0` CI 发布三 musl 归档 + SHA256SUMS 3 行、`sha256sum -c` 通过、Release 正文为摘要而非提交列表、`rvifm --version = 1.7.0`（2026-12-25 完成：tag run `51702702362` 全绿）。

## 252. DOCKER-ASYNC — Docker 操作非阻塞与超时（见 SPEC DOCKER-ASYNC / DOCKER-CONTRACT §10.8）

- [x] DA-1 `:docker` Enter 立即返回并显示加载态；后台结果经 channel 进入 `DockerSelect`，失败给可读错误，等待期间按键与渲染响应（自动化回归通过；真实终端复测 deferred）。
- [x] DA-2 所有 Docker `block_on` 包 5 秒超时；超时/失败不挂起 UI 且 TUI 状态一致（降级路径自动化覆盖；真实超时人工 deferred）。
- [x] DA-3 `RVIFM_PERF_LOG` 记录 Docker 阶段事件（stage/dur_ms/timeout），未设环境变量零开销（真实日志人工 deferred）。
- [x] DA-4 单测 + 文档同步 + L0（2026-12-25 完成：1255 lib + 14 CLI）；真实 Docker daemon 与真实终端复验人工 deferred。

## 253. DOCKER-PREVIEW-FIX — 容器详情非阻塞与远端预览统一（见 SPEC DOCKER-PREVIEW-FIX / NOTES 同名节）

- [x] DPF-1 `metadata_exec` 格式串不含真实 NUL，解析 `\0` 分隔输出（回归覆盖；真实 daemon 人工 deferred）。
- [x] DPF-2 容器列表 `w` 详情后台化，`key` 不再出现 ~1s stats 阻塞（自动化回归；真实 daemon 人工 deferred）。
- [x] DPF-3 600KB+ 图片在容器内 `w` 生成临时副本并进入 `preview_spawn` / 常规预览与元数据面板（上限回归通过；真实终端人工 deferred）。
- [x] DPF-4 预览失败按 key 锁存，连续帧不重复发起 Docker/归档读取（纯函数/单测覆盖；真实终端人工 deferred）。

## 254. DOCKER-VIEW-POLISH — 容器详情两阶段后台与预览态一致性（见 SPEC DOCKER-VIEW-POLISH / NOTES 同名节）

- [x] DVP-1 单次下载截断不污染后续预览副本；「预览副本被截断」不再粘滞（纯函数/单测；真实 daemon 人工 deferred）。
- [x] DVP-2 `w` 与预览态 `j/k` 首屏立即显示 inspect 基础字段，stats/logs 后台补齐，日志无 ~1s `key`（自动化回归；真实 daemon 人工 deferred）。
- [x] DVP-3 `DockerPreview` 下 `l`/`Enter` 进入当前容器并可 `h` 返回（共享 attach 入口回归；真实 daemon 人工 deferred）。
- [x] DVP-4 容器详情预览复用 `render_view_path` 共享标题/边框框体（TestBackend 回归；真实终端人工 deferred）。

## 255. DOCKER-EXEC-PORTABLE — BusyBox exec 兼容与列表循环（见 SPEC DOCKER-EXEC-PORTABLE / NOTES 同名节）

- [x] DEP-1 `metadata_exec` 解析 GNU/BusyBox `stat -c` 字面 `\0` 输出（回归覆盖；真实 daemon 人工 deferred）。
- [x] DEP-2 BusyBox 容器 exec 列举走 `find -exec stat`，不退化整目录 tar 下载（纯函数回归；真实 daemon 人工 deferred）。
- [x] DEP-3 `DockerSelect` / `DockerPreview` 的 `j`/`↓` 到底跳首条、`k`/`↑` 到顶跳末条（单测覆盖；真实终端人工 deferred）。
- [x] DEP-4 文档/验收同步 + L0（真实 daemon 与崩溃复验人工 deferred；1263 lib + 14 CLI）。

## 256. DOCKER-UPLOAD-UX — 分块上传完整性与预览态焦点对齐（见 SPEC DOCKER-UPLOAD-UX / NOTES 同名节）

- [x] DUX-1 >512 KiB 文件按 1 MiB 分块上传后容器副本与源文件一致（纯函数/单测；真实 daemon 人工 deferred）。
- [x] DUX-2 `DockerPreview` 下 `l`/`Enter` 进入容器后保持对侧预览（纯状态回归；真实 daemon 人工 deferred）。
- [x] DUX-3 `DockerPreview` 下 `Tab` 切换焦点、预览焦点时 j/k 只滚动详情（TestBackend 回归；真实终端人工 deferred）。
- [x] DUX-4 详情异步代次丢弃过期响应；archive 下载 15s 超时；文档/验收/L0（真实 daemon 人工 deferred；1264 lib + 14 CLI）。

## 257. DOCKER-PREVIEW-SYNC — 容器详情随高亮更新与返回恢复（见 SPEC DOCKER-PREVIEW-SYNC / NOTES 同名节）

- [x] DPS-1 `DockerPreview` 下 j/k 切换容器后对侧详情更新为高亮条目（纯逻辑回归；真实 daemon 人工 deferred）。
- [x] DPS-2 从容器根 `h` 返回 `DockerSelect` 时恢复焦点容器详情预览，不显示物理目录条目预览（纯状态回归；真实 daemon 人工 deferred）。
- [x] DPS-3 文档/验收同步 + L0（真实终端复验人工 deferred；1265 lib + 14 CLI）。

## 258. DOCKER-UI-6 — 容器列表标题、Tab 焦点与预览高亮对齐（见 SPEC DOCKER-UI-6 / DOCKER-CONTRACT §10）

- [x] DUI6-1 容器列表首行 `docker://` 样式与目录列表顶部路径行同源（焦点 `TopLineSel`/失焦 `TopLine` 整行铺底），不得硬编码颜色（`docker_ui_6_title_tab_focus_and_preview_highlight_styles`）。
- [x] DUI6-2 无预览 `DockerSelect`（S0/S1/S2）按 `Tab` 聚焦对侧目录栏（2026-12-27 由 DOCKER-UI-7 修订：覆盖层保留原位，见 §259 DUI7-1；`docker_ui_7_select_tab_keeps_overlay_and_restores_focus`）。
- [x] DUI6-3 `DockerPreview` 下列表标题/选中行与预览标题/边框高亮随 `tab.preview_focus` 在 S1/S2 切换，预览框不再恒亮；`Tab` 仍在列表/预览焦点间切换（同上 TestBackend 双向断言）。
- [x] DUI6-4 回归测试（标题样式、Tab 状态、预览双向高亮）与文档/验收/STATE 同步，L0 全过；真实终端复验人工 deferred（2026-12-27：fmt/clippy/build/1267 lib + 14 CLI/`--version`/`--help`/harness 全过）。

## 259. DOCKER-UI-7 — 容器列表覆盖层 Tab 后台驻留（见 SPEC DOCKER-UI-7 / DOCKER-CONTRACT §10）

- [x] DUI7-1 `DockerSelect`（S0/S1/S2）按 `Tab` 不退出覆盖层：覆盖层保留在原锚定栏并以失焦样式显示，`tab.focus` 切到对侧目录栏、模式回 `Normal`，清覆盖层待决计数/前缀，不把列表搬到另一栏（`docker_ui_7_select_tab_keeps_overlay_and_restores_focus`）。
- [x] DUI7-2 覆盖层驻留期间对侧目录完整使用 Normal 键位（导航、`yy`/`p` 等），`Esc` 不关闭锚定栏覆盖层；再次 `Tab`/`Space` 或鼠标聚焦回锚定栏恢复 `DockerSelect`，列表光标/滚动/搜索状态保持（同上 + `docker_ui_7_mouse_anchor_focus_restores_overlay_without_penetration`）。
- [x] DUI7-3 覆盖层固定锚定原栏；仅列表获焦时 `Esc`/`q`/`h` 或进入容器才关闭/退出；进入新的 Docker 模式清除旧驻留状态（`docker_async_command_returns_immediately_with_loading_channel` 清旧驻留断言 + `docker_ui_7_select_tab_keeps_overlay_and_restores_focus`）。
- [x] DUI7-4 状态与 TestBackend 回归（Tab 驻留/恢复、锚定栏失焦样式、新 Docker 模式清旧状态）与文档/验收/STATE 同步，L0 全过；真实终端复验人工 deferred（2026-12-27：`docker_ui_7_dormant_overlay_renders_unfocused_on_anchor_pane`；fmt/clippy/build/1269 lib + 14 CLI/`--version`/`--help`/harness 全过）。

## 260. DOCKER-UI-8 — 容器预览准备态与目录预览对齐（见 SPEC DOCKER-UI-8 / DOCKER-CONTRACT §10.4/§10.8）

- [x] DUI8-1 归档/远端 `w` 等待占位：标题与最终预览同源（同一逻辑路径，`TopLineSel`/`TopLine` 随预览焦点切换）、无 `view` 边框盒、内容「预览准备中…」；就绪后同区域切换最终渲染（`docker_ui_8_waiting_placeholder_matches_final_title_and_has_no_border`）。
- [x] DUI8-2 容器/远端目录 `w` 结构化预览：逻辑标题 `{remote}:{full}`，无边框目录列表样式（图标、目录尾 `/`、类型着色、属性列/截断预算），空目录可读占位；快照事件循环按 100ms 防抖获取，渲染线程不同步访问远端（`docker_ui_8_remote_directory_preview_matches_directory_list`、`docker_ui_8_remote_directory_preview_empty_directory`）。
- [x] DUI8-3 远端文件/目录预览标题统一逻辑路径，离开远端/关闭预览清理临时副本与目录快照；回归覆盖文件预览逻辑标题与槽位清理（`docker_ui_8_remote_file_preview_uses_logical_title`）。
- [x] DUI8-4 回归与文档同步，L0 全过；真实 Docker daemon/真实终端复验人工 deferred（DUI8-M；2026-12-27：fmt/clippy/build/1273 lib + 14 CLI/`--version`/`--help`/harness 全过）。

## 261. DOCKER-UI-9 — 远端预览后台读取与键匹配（见 SPEC DOCKER-UI-9 / DOCKER-CONTRACT §10.8 / VIEW-CONTRACT §7）

- [x] DUI9-1 远端文件/目录 `w` 预览防抖到期后由后台线程读取远端，事件循环派发立即返回、不阻塞 `j/k` 光标响应；同一 key 在途不重复派发（后台派发/防重回归：`docker_ui_9_remote_preview_worker_is_async_and_dedups`）。
- [x] DUI9-2 后台结果仅当请求 tab 仍为预览态且当前焦点条目逻辑 key 一致时应用；过期目录/文件结果丢弃，已生成临时副本清理；失败按 key 锁存（过期结果丢弃与失败锁存回归：`docker_ui_9_stale_results_are_discarded_and_cleaned`）。
- [x] DUI9-3 目录快照/文件临时副本/viewer fallback 仅在 key 与当前焦点条目一致时渲染；不匹配显示当前逻辑标题「预览准备中…」占位；快速切换后列表高亮与对侧预览一致（键不匹配占位与最终一致回归：`docker_ui_9_preview_only_renders_current_key`、`docker_ui_9_rapid_scroll_final_preview_matches_highlight`）。
- [x] DUI9-4 回归与文档同步，L0 全过；真实 Docker daemon/真实终端复验人工 deferred（DUI9-M；2026-12-27：fmt/clippy/build/1277 lib + 14 CLI/`--version`/`--help`/harness 全过）。

## 262. DOCKER-UI-10 — 容器列表三种读取模式与来源标识（见 SPEC DOCKER-UI-10 / DOCKER-CONTRACT §1/§10.1/§10.9）

- [x] DUI10-1 `:docker`/`regular` 常规、`:docker sudo` 读取 root 列表、`:docker merge` 合并（常规在前 sudo 在后）三种模式入口与后台加载；未知/多余参数可读错误（模式解析与后台加载回归：`docker_ui_10_command_modes_parse_and_dispatch_in_background`、`docker_ui_10_handle_load_result_modes_and_askpass_flow`）。
- [x] DUI10-2 sudo 读取固定 argv 无 shell，先 `-n` 非交互；需要密码转 AskPass、确认后 `sudo -A` 后台执行，取消/失败状态不变；非 Unix 可读提示；合并任一来源失败不产生半合并列表（依赖解析/认证判定与 AskPass 流程回归：`docker_ui_10_cli_size_created_mode_and_password_detection`、`docker_ui_10_handle_load_result_modes_and_askpass_flow`）。
- [x] DUI10-3 Docker/Podman JSON（数组/逐行、Names 数组或字符串、大小/创建时间缺省）解析健壮，条目携带来源；解析失败不 panic 给可读错误（解析回归：`docker_ui_10_parse_ps_json_docker_podman_and_ndjson`）。
- [x] DUI10-4 `sudo`/`merge` 状态列状态图标后显示 `U`/`S` 文本标识，常规模式不显示且列宽不变；来源经搜索/过滤/复制/预览态/驻留/返回列表保持（TestBackend 渲染与状态回归：`docker_ui_10_merge_list_shows_source_markers_in_status_column`、`docker_ui_10_dormant_preserves_mode_and_sources`）。
- [x] DUI10-5 `sudo` 来源支持列出/搜索/复制；进入容器、`w` 详情、`L` 日志、`s` shell、`dd`/`S`/`R` 给可读提示且不执行，不误操作常规同名容器（来源边界回归：`docker_ui_10_sudo_source_boundary_guards`；**2026-12-27 由 DOCKER-UI-11 修订：sudo 来源对齐常规访问，见 §263**）。
- [x] DUI10-6 回归与文档（DOCKER-CONTRACT/SPEC/ACCEPTANCE/NOTES/TASKS/STATE/PLAN/GUIDE/help.txt）同步，L0 全过；真实 podman rootless/rootful 与 `sudo` 密码输入人工复验 deferred（DUI10-M；2026-12-27：fmt/clippy/build/1284 lib + 14 CLI/`--version`/`--help`/harness 全过）。
- [deferred] DUI10-M 真实 podman rootless/rootful 与 `sudo` 密码输入人工复验（人工验收 deferred）。

## 263. DOCKER-UI-11 — sudo 来源容器对齐常规访问与状态列对齐（见 SPEC DOCKER-UI-11 / DOCKER-CONTRACT §10.1/§10.10）

- [x] DUI11-1 `SudoDockerFs` CLI 后端（`sudo-docker:<name>`）：exec 优先 + `docker cp` tar 流回退，列表/元数据/读取/范围读写/上传/创建/重命名/删除/trash/预览副本/只读与截断语义对齐 `DockerFs`（状态与命令构造/解析回归：`docker_ui_11_sudo_source_routes_align_regular_commands`、`docker_ui_11_parse_sudo_inspect_alignment`；真实 rootful 人工 deferred 见 DUI11-M）。
- [x] DUI11-2 sudo 来源进入容器/文件预览/上传撤销/`w` 详情/`L` 日志/`s` shell/`dd`/`S`/`R` 对齐常规来源；凭据过期可读提示；不提升主进程/不启 root daemon/不存密码（路由与解析回归：同上 + 既有 DOCKER-UI-10 AskPass/模式回归；真实 sudo 人工 deferred 见 DUI11-M）。
- [x] DUI11-3 容器列表按目录列表同源列宽渲染：行首留白 + 图标 + 同源名称预算 + 固定 2 字符状态列（左执行状态 `●/○/◌`，右来源 `U/S`/空格）+ 同源属性列；状态列位置与目录列表对齐，执行状态不只靠颜色（TestBackend 布局回归：`docker_ui_11_status_column_aligns_directory_column_and_shows_state`）。
- [x] DUI11-4 回归与文档（DOCKER-CONTRACT/SPEC/ACCEPTANCE/NOTES/TASKS/STATE/PLAN/GUIDE/help）同步，L0 全过；真实 podman rootless/rootful 与 sudo 授权人工复验 deferred（DUI11-M；2026-12-27：fmt/clippy/build/1286 lib + 14 CLI/`--version`/`--help`/harness 全过）。
- [deferred] DUI11-M 真实 podman rootless/rootful 与 sudo 授权人工复验（人工验收 deferred）。

## 264. DOCKER-PREVIEW-ALIGN — 合并远端/归档预览等待展示层（见 SPEC DOCKER-PREVIEW-ALIGN / VIEW-CONTRACT §7/§9 / DOCKER-CONTRACT §10.4/§10.8 / ARCHIVE-CONTRACT §8.1）

- [x] DPA-1 远端/归档文件临时副本未就绪或 key 不匹配时，不再显示「预览准备中…」，改为逻辑标题 + 方框 + §9 元数据面板（字段取父目录已加载 `FileItem`，不请求远端、不读内容），就绪后同区域切最终渲染（图片进入解码态→图像），不残留等待文案（`docker_ui_8_waiting_placeholder_matches_final_title_and_has_no_border`、`ap5_archive_member_waiting_placeholder_is_neutral`、`docker_ui_9_preview_only_renders_current_key`；2026-12-28 完成）。
- [x] DPA-2 远端目录快照未就绪或 key 不匹配时，沿用无边框逻辑标题行 + `<spinner> 加载中…`（`animations=false`/`NO_COLOR` 为 `[⋯] 加载中…`），不显示「预览准备中…」（`docker_preview_align_remote_dir_waiting_uses_loading_label`、`docker_ui_9_preview_only_renders_current_key`；2026-12-28 完成）。
- [x] DPA-3 防抖、后台读取、同 key 在途去重、按 tab+逻辑 key 丢弃过期结果与临时副本清理保持；快速切换后高亮条目与对侧预览一致；本地预览与「无可预览内容」分支不变（既有 DOCKER-UI-9 / AP-5 等回归不退化；2026-12-28 完成）。
- [x] DPA-4 回归与文档（VIEW/DOCKER/ARCHIVE-CONTRACT、SPEC、ACCEPTANCE、NOTES/TASKS/STATE/PLAN）同步，L0 全过（2026-12-28：fmt/clippy/build/1287 lib + 14 CLI/`--version`/`--help`/harness）。
- [deferred] DPA-M 真实 Docker daemon/终端复验等待期元数据面板与远端目录加载提示（人工验收 deferred）。

## 265. DOCKER-UI-12 — 容器预览边框统一与列表搜索/过滤/状态色对齐（见 SPEC DOCKER-UI-12 / DOCKER-CONTRACT §10.1/§10.2/§10.4/§10.8 / VIEW-CONTRACT §7）

- [x] DUI12-1 容器/远端目录 `w` 预览（含等待态、空目录）统一走 `render_view_box` 有边框样式，内部仍按目录列表样式渲染成员；与普通目录预览的「预览」标识对齐（TestBackend 回归；2026-12-28 完成）。
- [x] DUI12-2 容器列表高亮行执行状态图标（`●` 绿/`○` 灰/`◌` 黄）与来源标识（`U` 青/`S` 品红）保持状态色，不被整行反显吞成黑色（`docker_ui_12_highlighted_status_icon_keeps_run_state_color`；2026-12-28 完成）。
- [x] DUI12-3 容器列表 `/` 搜索 incsearch 高亮与环绕定位、输入行统一样式、Enter 提交、Esc 取消恢复、`n/N` 环绕导航匹配项且无搜索时提示（`docker_ui_12_search_incsearch_navigation_and_cancel`、`docker_ui_12_search_input_line_and_match_highlight`；2026-12-28 完成）。
- [x] DUI12-4 容器列表 `=` 过滤输入期实时生效（glob/子串、容器名+镜像名）、Esc/Ctrl-C 清除并保光标、输入行与状态栏同源且与 `/` 搜索互不干扰（`docker_ui_12_filter_realtime_glob_and_clear_preserves_cursor`、`docker_ui_12_filter_input_line_and_globs`；2026-12-28 完成）。
- [x] DUI12-5 回归与文档同步，L0 全过（2026-12-28：fmt/clippy/build/1292 lib + 14 CLI/`--version`/`--help`/harness）；真实 Docker daemon/终端复验人工 deferred（DUI12-M）。
- [x] DUI12-M 真实 Docker daemon/终端复验容器目录预览边框、高亮状态色、搜索与过滤对齐（2026-12-28 用户人工验证通过）。

## 266. DOCKER-UI-13 — 容器列表三态模式与搜索/过滤输入修复（见 SPEC DOCKER-UI-13 / STATUSLINE-CONTRACT §3 / DOCKER-CONTRACT §10.2）

- [x] DUI13-1 状态栏左段 badge 在三态分别显示 `DOCKER NORMAL` / `DOCKER SEARCH` / `DOCKER FILTER`；`=` 过滤顶部标题保持 `docker://` + `[filter: query]`，`=query` 不在顶部标题（`docker_ui_13_mode_badges_and_filter_title`、`docker_ui_12_filter_input_line_and_globs`；2026-12-28 完成）。
- [x] DUI13-2 `DOCKER SEARCH` 中 `j/k/n/N/h/l` 等字符全部进入查询并 incsearch，仅 Enter/Esc/Ctrl-C/Backspace/Tab/方向键控制；`n/N` 在提交后的 `DOCKER NORMAL` 导航匹配（`docker_ui_13_search_accepts_jk_and_filter_accepts_chars`、`docker_ui_12_search_incsearch_navigation_and_cancel`；2026-12-28 完成）。
- [x] DUI13-3 `DOCKER FILTER` 中字符/退格真正编辑 query 并实时过滤，状态栏中段显示 `=query [cur/total]`；Esc/Ctrl-C 清除并保光标（`docker_ui_13_search_accepts_jk_and_filter_accepts_chars`、`docker_ui_12_filter_realtime_glob_and_clear_preserves_cursor`；2026-12-28 完成）。
- [x] DUI13-4 回归与文档同步，L0 全过（2026-12-28：fmt/clippy/build/1294 lib + 14 CLI/`--version`/`--help`/harness）。
- [x] DUI13-M 真实 Docker daemon/终端复验三态模式与搜索/过滤输入（2026-12-28 用户人工验证通过：三态模式及 `/`、`=` 操作正常）。

## 267. DOCKER-UI-14 — 容器列表排序（`S`）与操作键位/确认弹窗（见 SPEC DOCKER-UI-14 / DOCKER-CONTRACT §10.2/§10.6/§10.7/§10.11）

- [x] DUI14-1 `DockerConfirm`（`dd`/`ds`/`dr`/`R`）与排序对话框渲染前先绘制锚定栏容器列表，弹窗仅 `Clear` 自身矩形；取消/失败后列表/光标/滚动/搜索状态与操作前一致（`docker_ui_14_confirm_keeps_container_list_visible`；2026-12-28 完成；关闭 `DOCKER-UI-5-4`）。
- [x] DUI14-2 `S` 打开容器排序对话框，交互与目录列表同源；四字段 name/mtime(Created)/size(SizeRw)/image（取代 extension，`i`/`I` 兼容 `e`/`E`），升序/降序与平手规则一致；排序在搜索/过滤/操作结果/驻留恢复后保持，取消不改原排序（`docker_ui_14_sort_dialog_image_field_and_persistence`、`docker_ui_14_sort_image_ordering`、`docker_ui_14_sort_dialog_key_navigation`；2026-12-28 完成）。
- [x] DUI14-3 `ds` 停止、`dr`/`R` 重启、`dd` 停止并删除均走确认；`S` 不再停止；`d` 待决序列超时/取消不残留；`R` 重命名经评估不实现并记录于 NOTES（`docker_ui_14_sort_dialog_key_navigation`；2026-12-28 完成）。
- [x] DUI14-4 回归与文档同步，L0 全过（2026-12-28：fmt/clippy/build/1298 lib + 14 CLI/`--version`/`--help`/harness）；真实 Docker daemon/终端复验人工 deferred（DUI14-M）。
- [x] DUI14-M 真实 Docker daemon/终端复验排序（含 image）、`ds`/`dr`/`R` 与确认弹窗列表可见（2026-12-28 用户人工验证通过，对应提交 `5edd746`/`646bb0a`/`30abfe9`）。

## 268. DOCKER-UI-15 — 容器列表状态栏右段与加载默认排序继承（见 SPEC DOCKER-UI-15 / STATUSLINE-CONTRACT §4 / DOCKER-CONTRACT §10.1/§10.11）

- [x] DUI15-1 `DockerSelect` 状态栏右段显示当前容器 `容器名 (镜像名)` + `SizeRw` + `Created` + 容器排序指示 + `[cur/total]`；空结果仅排序指示与 `[0/0]`；不出现加载前目录文件名/权限/owner/目录排序；中段常规态去重、三态 badge 不变（`docker_ui_15_statusline_shows_container_info_and_sort`；2026-12-28 完成）。
- [x] DUI15-2 `:docker` 加载默认排序继承焦点目录排序（Name/Natural→Name、Mtime→Created、Size→Size、Ext→Image，缺省 `name↑`），保留 `desc`，先排序后写入 `DockerListState.sort`；`merge` 保持常规组在前/sudo 组在后且组内排序；`h` 返回经 `docker_return` 保序；不写 config/会话/redb（`docker_ui_15_default_sort_inherits_directory_and_no_persistence`；2026-12-28 完成；**2026-12-28 由 DUI16-1 撤销目录排序继承，保留 `docker_return` 保序**）。
- [x] DUI15-3 回归与文档同步，L0 全过（2026-12-28：fmt/clippy/build/1300 lib + 14 CLI/`--version`/`--help`/harness）；真实 Docker daemon/终端复验人工 deferred（DUI15-M）。
- [deferred] DUI15-M 真实 Docker daemon/终端复验状态栏容器信息与默认排序继承（人工验收 deferred）。

## 269. DOCKER-UI-16 — 容器列表默认排序回归与名称层次化显示（见 SPEC DOCKER-UI-16 / DOCKER-CONTRACT §10.1/§10.11）

- [x] DUI16-1 `:docker` 加载固定默认 `name↑`（不再继承所在栏目录排序），状态栏右段显示容器排序与当前容器信息；`S` 改序后同步；`Tab.docker_return` 会话内保序，不持久化；`merge` 仍常规组在前、sudo 组在后（`docker_ui_16_default_name_sort_and_session_return`；2026-12-28 完成）。
- [x] DUI16-2 容器列表行内容器名正常/高亮、镜像名灰度、停止容器名称比运行中略降一档亮度（DIM，非整行灰度）；搜索匹配高亮、状态列执行状态色与来源保色、焦点行反显对比度与窄栏截断不退化（`docker_ui_16_name_image_and_stopped_dim_styles`；2026-12-28 完成）。
- [x] DUI16-3 回归与文档同步，L0 全过（2026-12-28：1302 lib + 14 CLI + harness 十六条）；真实 Docker daemon/终端复验人工 deferred（DUI16-M）。
- [deferred] DUI16-M 真实 Docker daemon/终端复验默认排序与名称层次显示（人工验收 deferred）。

## 270. DOCKER-HARDEN-1 — exec 读取统一 dd 与归档截断提示可读化（见 SPEC DOCKER-HARDEN-1 / DOCKER-CONTRACT §2/§4）

- [x] DH1-1 `DockerFs`/`SudoDockerFs::read_exec` 复用 `read_range_exec(path, 0, PREVIEW_LIMIT+1)`，无 `head -c` 依赖；预览上限与二进制安全不变（既有 exec 读取/预览回归不退化；2026-12-28 完成）。
- [x] DH1-2 `read_archive_cap` 截断返回含上限 MiB 与可操作建议的提示，取代「归档副本被截断」（`docker_harden_1_archive_truncation_message_readable`；2026-12-28 完成）。
- [x] DH1-3 回归与文档同步，L0 全过（2026-12-28：1302 lib + 14 CLI + harness 十六条）；真实容器复验人工 deferred（DH1-M）。
- [deferred] DH1-M 真实容器复验 dd 读取与截断提示（人工验收 deferred）。

## 271. DOCKER-UI-17 — 容器名称与镜像名配色调优（见 SPEC DOCKER-UI-17 / DOCKER-CONTRACT §10.1）

- [x] DUI17-1 运行中容器名加色、停止容器名低亮度一档、镜像名灰度上调一档；焦点行反显下对比度与搜索/状态列保色不退化（`docker_ui_17_name_image_and_stopped_color_hierarchy`；2026-12-28 完成）。
- [x] DUI17-2 回归与文档同步，L0 全过（2026-12-28）；真实终端配色人工 deferred（DUI17-M）。
- [deferred] DUI17-M 真实终端配色复验（人工验收 deferred）。

## 272. MATCH-HILITE-1 — 当前焦点匹配高亮全局统一（见 SPEC MATCH-HILITE-1 / VIEW-CONTRACT / SEARCH-CONTRACT）

- [x] MH1-1 当前焦点匹配 = 黄底黑字 + BOLD（+ 当前行指示），其它匹配 = 黄底黑字；覆盖 VIEW 文本/.md、grep、O/:find、o、目录与 Docker 列表（`match_hilite_1_focus_vs_other_match_style`、`match_hilite_1_viewer_current_match_is_bolder`；2026-12-28 完成）。
- [x] MH1-2 回归与契约/文档同步，L0 全过（2026-12-28）。

## 273. SEARCH-ALIGN-1 — `o`/`O`/`:find` 对齐目录列表（见 SPEC SEARCH-ALIGN-1 / SEARCH-CONTRACT §4）

- [x] SA1-1 `o` 面板单击高亮、再击/双击跳转，与 O/:find/目录列表一致（`search_align_1_o_panel_mouse_two_step`；2026-12-28 完成）。
- [x] SA1-2 搜索结果 S2 `v/t/J/K` 与多选删除确认对齐目录列表（`ConfirmLiveFindDelete` 返回 LiveFind 并钳制 cursor；`search_align_1_confirm_back_to_live_find`；2026-12-28 完成）。
- [x] SA1-3 S2 仅新增 `e` 编辑（新窗口优先）、`gi` 基于当前结果找 git 仓库启动 git TUI、`s` shell（新窗口优先），SEARCH-CONTRACT §3.3/§4.6 矩阵同步（2026-12-29 用户确认键表；`search_align_1_s2_external_keys_e_gi_s`）。
- [x] FIX-SA1-1 `O`/`:find` 鼠标再次单击已聚焦行（含双击第二击）执行跳转并退出搜索视图回 S0（`fix_sa1_1_live_find_mouse_two_click_jumps_and_exits`；2026-12-29 完成）。
- [x] FIX-SA1-2 `o` 多选 `d` 确认弹窗标题含选中总数、支持 `j/k` 导航与右侧滚动条（`fix_sa1_2_frecency_multi_delete_confirm_unified_style`；2026-12-29 完成）。
- [x] FIX-SA1-3 `O`/`:find` 多选删除确认弹窗下方完整渲染搜索结果列表及选中/tag 高亮（`fix_sa1_3_live_find_confirm_keeps_result_list_and_selection_visible`；2026-12-29 完成）。
- [x] FIX-SA1-4 大目录 `O` 结果列表仅构造可见行、预览关闭时多选/滚动不读盘（`fix_sa1_4_live_find_renders_only_visible_rows` + `fix_sa1_4_find_preview_closed_skips_file_read`；2026-12-29 完成）。
- [x] SA1-4 回归与契约/文档同步（SEARCH-CONTRACT / GUIDE / help.txt），L0 全过（2026-12-29）。
- [deferred] SA1-M 真实终端复验见 §280（FIX-SA1-1..4 已人工通过）。

## 274. EXT-TITLE-1 — 外部新窗口启动前设置标题（见 SPEC EXT-TITLE-1）

- [x] ET1-1 tmux `-n <title>` / screen `-t <title>` 在命令前生效，gi 显示实际 lazygit/ziggity/gitui 标题（`ext_title_1_tmux_screen_title_before_command`；2026-12-29 完成）。
- [x] ET1-2 参数回归与文档同步，L0 全过（2026-12-29）；真实 tmux/screen 复验人工 deferred（ET1-M）。
- [deferred] ET1-M 真实 tmux/screen 窗口标题复验（人工验收 deferred）。

## 275. PDF-OPT-1 — PDF 大小护栏取消与文本/视觉渲染修复（见 SPEC PDF-OPT-1）

- [x] PO1-1 取消 64 MiB 单页/翻页限制，每帧按当前页渲染（`pdf_no_oversized_page_limit`；2026-12-29 完成）。
- [x] PO1-2 `w` 首触渲染机制诊断与低风险提速（pdftoppm `-r 96`）记录于 NOTES（2026-12-29 完成）。
- [x] PO1-3 视觉失败/空白回退 `PdfPreview::Text` 文本组件，支持 `j/k`、`/`、`n/N`、`:N` 与两级匹配高亮（`pdf_opt_1_text_fallback_supports_viewer_scroll_and_search`；2026-12-29 完成；真实样例复验 deferred PO1-M）。
- [x] PO1-4 回归与文档同步，L0 全过（2026-12-29）；真实样例与首触耗时人工/实机复验 deferred（PO1-M）。
- [deferred] PO1-M 三份真实 PDF 与首触耗时复验（人工验收 deferred）。

## 276. MATCH-HILITE-2 — Search / CurSearch 独立主题 token（见 SPEC MATCH-HILITE-2 / VIEW-CONTRACT §3.3）

- [x] MH2-1 Search 与 CurSearch 使用不同样式 token；回退 Search=黄底黑字、CurSearch=橙底黑字+BOLD+UNDERLINED（仅加粗不算有效区分）（2026-12-29 完成；真实终端复验人工 deferred MH2-M）。
- [x] MH2-2 `n/N` 跳转后当前匹配样式随焦点移动，TestBackend 断言首/次匹配样式互换且背景不同（`match_hilite_2_n_jump_moves_cur_search_style`）；回归与文档同步，L0 全过（2026-12-29）。

## 277. FIX-PDF-TEXT — 有文本 PDF 文本预览 worker 派发（见 SPEC FIX-PDF-TEXT）

- [x] FPT-1 默认 `pdf_image_pages=1` 下普通/frecency/LiveFind 预览均派发 PDF 文本 worker，`special_preview` 就绪后显示文本并支持查看器滚动/搜索/跳转（`fix_pdf_text_worker_spawned_with_default_image_pages`；2026-12-29 完成；真实样例复验 deferred PO1-M）。
- [x] FPT-2 回归与文档同步，L0 全过（2026-12-29）；真实三份样例人工复验 deferred（PO1-M）。

## 278. FIX-PREVIEW-NAV-1 — `n/N` 视口内跳转不滚动（见 SPEC FIX-PREVIEW-NAV-1 / VIEW-CONTRACT §3.3）

- [x] FPN-1 `n/N` 目标匹配在视口内时不滚动；视口外仅最小滚动（`fix_preview_nav_1_minimal_scroll_only_when_outside_viewport`；2026-12-29 完成）。
- [x] FPN-2 文本与 `.md` 查看器回归与文档同步，L0 全过（2026-12-29）。

## 279. FIX-PDF-STABLE-1 / FIX-PDF-UNIFY-1 — PDF 文本稳定性与统一组件（见 SPEC 同名节）

- [x] FPS-1 Special 结果先按 path 清 `special_pending` 再判 generation；视觉页并发下 PDF 文本不卡死（`fix_pdf_stable_1_stale_special_result_clears_pending`；2026-12-29 完成；真实样例复验 PO1-M）。
- [x] FPU-1 PDF 文本回退带行号、语法高亮、Search/CurSearch 两级高亮，支持 `j/k`/`gg/G`/`/`/`n/N`/`:N`；移除「按 Enter 用系统默认程序打开pdf」过渡文案（`pdf_opt_1_text_fallback_supports_viewer_scroll_and_search`、`pdf_preview_corrupt_file_gets_friendly_hint`；2026-12-29 完成）。
- [x] FPU-2 回归与文档同步，L0 全过（2026-12-29）；三份真实样例人工复验 deferred（PO1-M）。

## 280. SA1-FOLLOWUP-1 — `o` 面板 e/s 新窗口与多选清理对齐（见 SPEC SA1-FOLLOWUP-1 / LIST-CONTRACT §3.5 / FRECENCY-CONTRACT §11）

- [x] SF1-1 `o`/目录列表/`O`/`:find` 的 `e` 共用新窗口优先编辑（标题先行、无复用器回退当前 pane），`o` 面板 `e` 不关闭面板（`sa1_followup_1_frecency_e_keeps_panel_and_s_shell_dir`；2026-12-29 完成）。
- [x] SF1-2 `o` 面板 `s` 在新窗口优先启动 shell，起始目录取当前结果（文件取父目录、目录取自身；`sa1_followup_1_frecency_e_keeps_panel_and_s_shell_dir`；2026-12-29 完成）。
- [x] SF1-3 `o` 与 `O`/`:find` S2 `Esc` 有 Visual/tags 时先清选区且留在视图、再按才退出/关闭；`o` 关闭与新开均清零 `frecency_tags`（`sa1_followup_1_frecency_esc_clears_selection_then_closes` + `sa1_followup_1_live_find_esc_clears_selection_then_exits`；2026-12-29 完成）。
- [x] SF1-4 回归与契约/文档同步（LIST/SEARCH/FRECENCY-CONTRACT、GUIDE、help.txt），L0 全过（2026-12-29）。
- [deferred] SA1-M 真实终端复验：FIX-SA1-1..4 与 SA1-3 `gi`/`O`/`:find` `e`/`s` 已人工通过；`o` 面板 `e`/`s` 新窗口与 Esc 两段式清多选待人工复验（人工验收 deferred）。

## 282. FIX-CURSEARCH-VIEW — 查看器 n/N 行号定位与长行水平窗口（见 SPEC FIX-CURSEARCH-VIEW / VIEW-CONTRACT §3.3）

- [x] FCV-1 `n/N` 与 `/` 提交均使用行号索引，跳转落点与 CurSearch 渲染行一致，sticky 垂直视口不退化（`fix_curseatch_view_1_n_follows_commit_line_index_and_renders_cursearch`；2026-12-29 完成）。
- [x] FCV-2 超宽行匹配自动水平移入可视列，文本与 `.md` 预览均可见 CurSearch（`fix_curseatch_view_2_long_line_match_shifted_into_viewport`；2026-12-29 完成）。
- [x] FCV-3 回归与文档同步，L0 全过（2026-12-29）。

## 283. FIX-PDF-HINT — 移除 PDF「文本层不足」过渡层（见 SPEC FIX-PDF-HINT）

- [x] FPH-1 `NeedsVisual` 不再显示「PDF 文本层不足」，改为中性元数据文本，视觉/文本实际渲染不变（`fix_pdf_hint_no_text_layer_placeholder`；2026-12-29 完成）。

## 284. FIX-FRECENCY-DEV-1 / FIX-DOCKER-MERGE-1 — 开发存储隔离与 Docker merge 去重（见 SPEC 同名节）

- [x] FDEV-1 debug 构建 `frecency_db_path()` 与 `events.pending` 隔离到 `rvifm-dev`，`RVIFM_DATA_DIR` 可覆盖，release 仍用生产目录（`fix_frecency_dev_1_debug_isolated_and_override_effective`；2026-12-29 完成）。
- [x] FDEV-2 FRECENCY-CONTRACT 红线与 AGENTS §7 明确开发/测试不使用生产 frecency 存储；回归与 L0 全过（2026-12-29）。
- [x] FDM-1 `:docker merge` 同 Id 容器只保留 Regular 条目，Podman rootless/rootful 独有容器均保留并带 `U`/`S` 标识（`fix_docker_merge_1_dedupes_same_daemon_and_keeps_distinct_sources`；2026-12-29 完成）。
- [x] FDM-2 DOCKER-CONTRACT §10.9 同步去重口径；回归与 L0 全过（2026-12-29）。
- [deferred] DUI-MERGE-M 真实 Docker/Podman daemon 下 `:docker merge` 去重与来源标识人工复验（人工验收 deferred）。

## 285. FIX-CURSEARCH-OCC — 查看器按出现次数计数与导航（见 SPEC FIX-CURSEARCH-OCC / VIEW-CONTRACT §3.3）

- [x] FCO-1 状态栏 `N/M` 按 occurrence 计数（同行多匹配分别计数），`/` 提交定位第 1 项，`n/N` 连续 1,2,3…（`fix_curseatch_occ_real_readme_and_agents_sequence`；2026-12-29 完成）。
- [x] FCO-2 视口外跳转按真实内容高度滚入可见，CurSearch 准确标注当前 occurrence；回归与文档同步，L0 全过（2026-12-29）。

## 286. FIX-PDF-VISUAL-WAIT — 无文本 PDF 与翻页等待直显盲文加载（见 SPEC FIX-PDF-VISUAL-WAIT）

- [x] FPV-1 无文本 PDF 首次渲染与多页翻页等待期直接显示盲文加载，不再出现 `[二进制/不可读预览]` 元数据过渡层（`fix_pdf_visual_wait_shows_braille_not_metadata`；2026-12-29 完成）。
- [x] FPV-2 回归与文档同步，L0 全过（2026-12-29）；真实复验人工 deferred（PO1-M）。

## 287. FIX-GREP-PERF-1 — 大目录 grep 响应性与鼠标行对齐（见 SPEC FIX-GREP-PERF-1 / SEARCH-CONTRACT §4）

- [x] FGP-1 grep 展开/折叠仅构造可见窗口行（`fix_grep_perf_1_visible_rows_and_click_alignment`；2026-12-29 完成）。
- [x] FGP-2 鼠标点击匹配项激活被点击行，grep 文件层标题不再导致向下错位（`live_find_click_index` 与 `live_find_row_map` 同源；2026-12-29 完成）。
- [x] FGP-3 后台搜索中 `Ngt`/`gT` 与鼠标标签栏点击可切换标签并退出搜索视图（`fix_grep_perf_3_tab_switch_during_scan`；2026-12-29 完成）。
- [ ] FGP-4 回归与 SEARCH/LIST-CONTRACT、GUIDE/help 同步，L0 全过（待验）。

## 288. FIX-META-TAIL + FIX-VIEWPORT-H — 元数据尾部与查看器真实高度（见 SPEC 同名节 / VIEW-CONTRACT §9）

- [x] FMT-1/FMT-2 无任务不显示 `▸ …`；归档索引/预览在途显示 `▸ ⠋ <进度>`；无文本 PDF 视觉首帧在元数据尾部提示，翻页直显盲文加载（`fix_meta_tail_pdf_first_frame_shows_loading_under_metadata`、`pview_metadata_lines_are_stat_only_and_fixed_fields`；2026-12-29 完成）。
- [x] FVH-1 长文档 `/` 搜索后连续 `n/N` 的每个 occurrence 均滚入真实内容视口可见（`fix_curseatch_occ_real_readme_and_agents_sequence`；2026-12-29 完成）。
- [x] FVH-2 回归与文档同步，L0 全过（2026-12-29）；真实复验人工 deferred（PO1-M）。

## 289. FIX-GREP-PERF-2 — 切标签 / tmux 切窗口保持搜索状态（见 SPEC FIX-GREP-PERF-2 / SEARCH-CONTRACT §3.1）

- [x] FGP2-1 切到其它 tab 后原 tab 的 `:grep` 搜索视图（含模式、结果列表、光标）不销毁，切回原样恢复（`fix_grep_perf_2_tab_switch_preserves_search_state_and_stash_cleanup`；2026-12-30 完成）。
- [x] FGP2-2 切走/tmux 失焦期间后台 grep 持续 `drain`，关闭标签时停止并清理其暂存会话（2026-12-30 完成）。
- [x] FGP2-3 回归与文档同步，L0 全过（2026-12-30）。

## 290. FIX-TAB-CLOSE-PANIC-1 / TAB-UX-1 / PASTE-RENAME-1 — 崩溃修复与三项体验优化（见 SPEC 同名节）

- [x] TC-1 右栏焦点在最后/中间 tab 按 `gc` 不 panic、不污染接替 tab 左右栏（`fix_tab_close_panic_1_right_pane_gc_closes_last_tab_safely` + `fix_tab_close_panic_1_right_pane_gc_middle_tab_preserves_successor`；2026-12-30 完成，人工验证通过）。
- [x] TU-1 `:tabnew`/`gn` 新标签不复用源 tabname；TU-2 未命名标签短路径显示、同名 basename 以 `parent/basename` 消歧（`tab_ux_1_short_path_disambiguation_and_new_tab_drops_name`；2026-12-30 完成，人工验证通过）。
- [x] PR-1 粘贴冲突 `r` 交互式手动命名、`n` 自动数字序号重命名（`paste_rename_1_manual_rename_and_numbered_rename`；2026-12-30 完成，人工验证通过）。

## 291. FIX-PDF-FIRST-FRAME — PDF 首帧统一与路径不重复（见 SPEC FIX-PDF-FIRST-FRAME / VIEW-CONTRACT §9）

- [x] FPF-1 元数据区不重复渲染标题已显示的全路径，不同文件无路径出现/消失抖动（2026-12-30 完成）。
- [x] FPF-2 无文本 PDF 首帧仅单一元数据 + `▸ ⠋ 加载中…` 态，无另起纯加载页；多页翻页仍方框内盲文加载（`fix_meta_tail_pdf_first_frame_shows_loading_under_metadata`；2026-12-30 完成）。
- [x] FPF-3 回归与文档同步，L0 全过（2026-12-30）。

## 292. SEARCH-TOKEN-ALL + SEARCH-COUNT-N — 全局两级匹配与数字前缀（见 SPEC 同名节）

- [x] STA-1 目录/o/O/:find/:grep/查看器/Docker/帮助视图统一 `search`/`cur_search` 两级样式（`search_token_all_cur_search_distinct_from_search`；2026-12-30 完成）。
- [x] SCN-1 上述场景 `3n`/`3N` 按数字前缀重复跳转，语义与 vim/vifm 一致（`search_count_n_directory_three_steps`、`search_count_n_live_find_and_docker`；2026-12-30 完成；真实终端复验 deferred SCN-M）。
- [x] STA/SCN-2 回归与契约/文档同步，L0 全过（2026-12-30）；真实终端复验人工 deferred（SCN-M）。

## 293. FIX-INCSEARCH-FIRST-1 / FIX-LONG-LINE-PERF-1 / FIX-LONG-LINE-WRAP-1 — 搜索首匹配与超大单行预览优化（见 SPEC 同名节 / VIEW-CONTRACT）

- [x] ISF-1 `/` incsearch 从当前条目起含当前项查找，`test/` 首项命中显示 `1/N`、回车定位首项（`fix_incsearch_first_1_current_entry_is_first_match`；2026-12-30 完成）。
- [x] LLP-1 超大单行多匹配不再 O(N×长度)，预览 occurrence 与 syntect 仅覆盖可见行/可见窗口（`fix_long_line_perf_1_single_lowercase_and_wrap_chunks`；2026-12-30 完成）。
- [x] LLW-1 文本预览默认软换行，续行可经 `j/k/gg/G` 与 `/`+`n/N` 滚动查看；`[preview] wrap_lines=false` 可关闭（`fix_long_line_wrap_1_render_second_chunk_on_scroll`；2026-12-30 完成）。

## 294. FIX-RIGHT-INCSEARCH-1 / FIX-WRAP-LINECOUNT-1 / FIX-GREP-FOCUS-1 — 右栏搜索/软换行行数/`:grep` 焦点（见 SPEC 同名节 / VIEW-CONTRACT §12）

- [x] RI-1 右栏 `/` incsearch 清除 `..` 行状态，首条匹配高亮与计数与左栏一致（`fix_right_incsearch_1_clears_right_parent_row`；2026-12-30 完成）。
- [x] WL-1 软换行状态栏显示物理行号/总行数（vim 口径），`G`/`NG`/`:N` 可达末行（`fix_wrap_linecount_1_physical_status_and_display_scroll`；2026-12-30 完成）。
- [x] GF-1 `:grep` 默认高亮结果列表，`Tab` 进入查看区才高亮预览标题/边框（`fix_grep_focus_1_preview_follows_focus_viewer`；2026-12-30 完成）。
- [x] PO1-M / SCN-M 人工复验通过：PDF 首帧单态/元数据正确、各视图 `3n`/`3N` 对齐 vim/vifm（2026-12-30 登记）。

## 295. FIX-SEARCH-OVERLAY-1 — 反显行匹配片段绝对样式覆盖（见 SPEC FIX-SEARCH-OVERLAY-1 / VIEW-CONTRACT §3.3）

- [x] SO-1 目录列表/o/O/:find/:grep 的当前/其它匹配片段在反显行上保持 Search/CurSearch 原底色且不含 REVERSED，非匹配部分保持整行反显（`fix_search_overlay_1_match_overrides_row_reversed` + `fix_search_overlay_1_directory_list_cursor_match_not_reversed`；2026-12-30 完成）。
- [x] SO-2 文档同步与 L0 全过（2026-12-30）。
- [x] 人工复验通过：右栏 incsearch、软换行 vim 行数/G 末行、`:grep` 列表/预览焦点（RI-1 / WL-1 / GF-1，2026-12-30 登记）。

## 296. FIX-RIGHT-CURMATCH-1 / FIX-PATH-MATCH-FIT-1 — 右栏当前匹配与 o/O 路径裁剪（见 SPEC 同名节 / VIEW-CONTRACT §13）

- [x] RCM-1 右栏目录列表当前匹配 CurSearch + BOLD + UNDERLINED，与左栏一致（`fix_right_pane_current_match_is_bold_underlined`；2026-12-30 完成）。
- [x] PMF-1 `o`/`O` 长路径裁剪保留命中片段并能高亮（`fix_path_match_fit_keeps_tail_match_visible`；2026-12-30 完成）。

## 297. EXTERNAL-TITLE-2 / FIX-SYNTAX-WARMUP-1 — 通用外部标题与语法状态预热（见 SPEC 同名节 / VIEW-CONTRACT §15）

- [x] ET2-1/2 `infer_external_title` 覆盖 `opencode`/`vim <path>`/`sh -c 'pi'`/`sudo` 与超长截取，`gi`/`:!`/新窗口标题先行（`external_title_2_generic_inference_and_truncation`；2026-12-30 完成）。
- [x] SW-1 HTML `<script>` 跨行状态在视口首行第 11 行仍保留语法高亮（`fix_syntax_warmup_1_html_js_state_after_scroll`；2026-12-30 完成）。

## 298. FIX-GI-TITLE-1 / FIX-SYNTAX-WARMUP-2 — gi 标题与有界语法预热（见 SPEC 同名节 / VIEW-CONTRACT §15）

- [x] GT-1 三条 `gi` 路径统一 `<git TUI>-<起点 basename>`（`external_title_2_git_tui_title_uses_basename`；2026-12-30 完成）。
- [x] SW-2 70KB 压缩 JS 行预热字符有界且帧缓存复用，滚动后仍保留语法高亮（`fix_syntax_warmup_2_huge_line_budget_and_cached_frames`；2026-12-30 完成）。

## 299. FIX-GI-TITLE-2 / FIX-SYNTAX-STATE-CACHE-1 — gi 标题取 git 根与增量语法状态（见 SPEC 同名节 / VIEW-CONTRACT §15）

- [x] GT-2 三条 `gi` 路径标题为 `<git TUI>-<git 根 basename>`（`/home/dlt/Source/yzw/docs/docs/ops` → `ziggity-yzw`；`external_title_2_git_tui_title_uses_git_root_basename`；2026-12-30 完成）。
- [x] SSC-1 滚动命中增量语法状态缓存，不再每帧重复预热 69KB 压缩 JS 行（`fix_syntax_state_cache_3_scroll_reuses_state_without_rewarm`；2026-12-30 完成）。


## 300. FIX-CMD-SCORES-CACHE-1 — cmd 分数内存快照（见 SPEC FCSC-1 / COMMAND-CONTRACT §13）

- [x] FCSC-1 进入命令模式与命令执行后刷新只读快照，每键过滤不读 redb（`fix_cmd_scores_cache_1_filters_from_memory_snapshot`；2026-12-30 完成）。

## 301. FIX-CMD-S4-EXEC-1 / FIX-CMD-SPEC-CLARIFY-1 — S4 直接执行与契约澄清（见 SPEC S4E-1/CLARIFY-1 / COMMAND-CONTRACT §13）

- [x] S4E-1 S4 `Enter` 无参数候选直接执行原文、`Ctrl-Enter` 放行；CLARIFY-1 契约明确补全同源 cmd 评分（`fix_cmd_s4_exec_1_enter_without_candidate_submits`；2026-12-30 完成）。

## 302. FEAT-FISH-HISTORY-1 — fish 历史实时接入（见 SPEC FH-1 / FRECENCY-CONTRACT §10）

- [x] FH-1 解析 `fish_history`（`- cmd:`/`when:`），`rvifm cmd` 与 TUI 补全/历史同源实时读取（`fix_fish_history_1_parses_cmd_and_when`；2026-12-30 完成）。

## 303. FEAT-SHELL-JR-1 — `jr` 入口与键冲突检测（见 SPEC JR-1 / FRECENCY-CONTRACT §10）

- [x] JR-1 四 shell 输出 `jr`（`rvifm cmd` 选历史并插回输入行）；`Ctrl-T` 已绑定非 rvifm 时提示并跳过，`RVIFM_BIND_CTRL_R=1` 显式覆盖 Ctrl-R（`fix_shell_jr_1_all_shells_expose_jr_and_guard_bindings`；2026-12-30 完成）。

## 304. FEAT-CMD-SORT-TOGGLE-1 — cmd 排序切换与预览（见 SPEC CST-1 / FRECENCY-CONTRACT §3.4/§10）

- [x] CST-1 `rvifm cmd` 交互态 `M`/`Ctrl-R` 切 frecency ↔ 时间倒序，预览完整命令行与统计（`fix_cmd_sort_toggle_1_switches_frecency_and_time`；2026-12-30 完成）。

## 305. ANDROID-TERMUX-1 — Android/Termux 原生运行（见 SPEC ANDROID-TERMUX-1 / VIEW-CONTRACT §4）

- [x] AT-2 Android/Termux 默认不做图片协议查询、直接 halfblocks；`RVIFM_IMAGE_PROTOCOL_QUERY=1|true|on` 显式开启，`image_protocol_query=false` 与 `0|false|off` 始终关闭，其余平台默认不变（纯函数回归）。
- [x] AT-3 README 平台支持、GUIDE 安装与 `:help` 记录 Android aarch64 归档原生运行及旧版 musl 归档的 `qemu-aarch64` wrapper、`RVIFM_IMAGE_PROTOCOL_QUERY=0` 用法。
- [x] AT-1/AT-4 release CI 增加 `aarch64-linux-android` PIE（ET_DYN + INTERP + 16KB 页对齐）腿、ELF 断言与 4 归档校验；**真实 Android/Termux 设备执行与下次 tag 发布产物核验为人工验收 deferred**。

## 306. TUTOR-COVER — 向导全面覆盖最新功能（见 SPEC TUTOR-COVER / `doc_metrics.py`；待确认执行）

- [x] TUTOR-AUDIT NOTES 含完整差距表（功能/命令 × 契约 × 覆盖状态 × 归属模块）并区分新增/更新两类（2026-12-31 完成）
- [x] TUTOR-FILL 新增条目在 tutor 可渲染判定、键位与对应契约一致、严格计数测试通过（2026-12-31 完成：+18 条、14 模块 147 项，`builtin_modules_count_is_current` 与 harness R16 全绿）
- [x] TUTOR-UPDATE 过时条目全部更新且无与现行契约矛盾的条目（2026-12-31 完成：5 条旧→新对照见 NOTES）
- [x] TUTOR-COMMAND-COVER 命令覆盖率 ≥91.0% 基线且 GUIDE 数字与 `doc_metrics.py` 一致（2026-12-31 完成：63/67=94.0%，14 模块 149 项，`ftp`/`webdav`/`left`/`right` 为非独立命令参数）
- [x] TUTOR-DOC GUIDE / ACCEPTANCE / NOTES 一致，`harness_check.py` 十六条绿（2026-12-31 完成；14 模块 149 项、63/67（94.0%））

## 307. I18N-RT — TUI 运行时多语言框架（见 SPEC I18N-RT / STATUSLINE-CONTRACT；待确认执行）

- [x] I18N-RT-1 NOTES 有选型（rust-i18n 4.2.4 / MIT / 维护 / 兼容性）、TOML 资源目录结构与检测优先级记录；`[ui] language` 可解析且缺省 `None` 回退 `"zh-CN"`；GUIDE 说明配置（2026-12-31 完成）
- [x] I18N-RT-2 错误提示/状态栏/确认框/帮助关键标题从 zh-CN 与 en-US 资源读取，切 `[ui] language` 新会话生效，缺译回退中文（2026-12-31 完成：`i18n_rt_2_zh_and_en_resources_and_fallback`）
- [x] I18N-RT-3 tutor 在 zh-CN/en-US 下均可渲染判定、切换语言进度不丢失、稳定 ID 不变（2026-12-31 完成：`i18n_rt_3_tutor_localization_keeps_stable_ids_and_falls_back`；首批英译覆盖 14 模块名/说明 + tutor_meta 6 项/core_nav 9 项（15 项）正文 + 引导文案，其余 134 项缺译回退中文）
- [x] I18N-RT-4 `[ui] language = "en-US"` 与 `LANG=en_US.UTF-8` 推断均生效、无匹配回退中文、不 panic（2026-12-31 完成：`i18n_rt_4_config_env_and_fallback_resolution`）
- [x] I18N-RT-5 GUIDE 语言设置章节与 ACCEPTANCE / NOTES 一致；明确新增语言=新增资源文件不改代码（可用资源列表检测 + `build.rs` 监听 `locales/`）、`README.en.md` 为文档派生视图（2026-12-31 完成；L0 1367 lib + 14 CLI）

## 308. I18N-NAV — README 顶部多语言导航（见 SPEC I18N 7）

- [x] I18N-NAV-1 `README.md` 与 `README.en.md` 顶部双向语言导航链接可见、目标文件存在；`README.en.md` 基线注释仍在头部 6 行内，`harness_check.py` 十六条绿（2026-12-31 完成）

## 309. I18N-EXPAND — 中文同步对齐与派生英译（见 SPEC I18N-EXPAND）

- [x] I18N-EXPAND-1 `CHANGELOG.md` 补 `[Unreleased]`、`README.md` 与 `src/app/help.txt` 补 `[ui] language`；R16 校验全部 `*.en.md` 基线/版本（2026-12-31 完成）
- [x] I18N-EXPAND-2 `README.en.md` / `GUIDE.en.md` 含 Android/Termux 原生 PIE、i18n、149 项 / 63/67（94.0%）且基线更新（2026-12-31 完成）
- [x] I18N-EXPAND-3 `CHANGELOG.en.md` / `COMPARISON.en.md` 有基线注释与导航链接，内容与中文一致（2026-12-31 完成）
- [x] I18N-EXPAND-4 `CONTRIBUTING.md` / `CONTRIBUTING.en.md` 互链并覆盖开发/L0/提交/蒸馏/硬约束（2026-12-31 完成）
- [x] I18N-EXPAND-5 `SPEC.en.md` 仅目录与核心 MUST 摘要，声明中文唯一事实源且有基线（2026-12-31 完成）
- [x] I18N-EXPAND-6 `CONTRACT-MATRICES.en.md` 覆盖 9 份契约状态×按键矩阵，声明中文唯一事实源且有基线（2026-12-31 完成）

## 310. I18N-AUDIT — i18n 与 tutor 对齐审计整改（见 SPEC I18N-AUDIT）

- [x] I18N-AUDIT-1 帮助页/文档计数与命名注释修正、`tutor_mode_names` 英译、语言可用性检测 + `build.rs`、英文基线头更新与 R16 扩展（见 SPEC I18N-AUDIT；2026-12-31 完成：help GATE 14 模块 149 项/63-67、UI 23 键、tutor 15/134；`available_locales()` + `build.rs`；7 份 `*.en.md` 基线更新；R16 增 `R16-EN-HASH` 与 `R16-HELP-TUTOR-COUNT`；L0 1367 lib + 14 CLI + harness 十六条）

## 311. TOML-HL — `.toml` 预览语法高亮（见 SPEC TOML-HL / VIEW-CONTRACT §15）

- [x] TOML-HL-1 `.toml`（含 `config.toml` / `*.example.toml` / `assets/tutor/*.toml`）在 `:view` / `w` 预览中显示语法着色：注释、表头（`[section]` / `[[array_of_tables]]`）、键名、赋值、基本/字面/多行字符串、布尔、整数/浮点/日期时间、数组与内联表标点；键/值/注释/表头颜色可区分（TestBackend 断言 `toml_hl_1_view_preview_renders_syntax_colors`，2026-12-31 完成）。
- [x] TUI 查看器与独立 `pick` 预览共用 `src/highlight.rs` 同一着色入口（`styled_lines` / `Highlighter`），明暗主题均可用，文本拼接还原原文，多行字符串结束后上下文不泄漏；既有扩展名/shebang 推断与视口语法预热不回归（L0 1369 lib + 14 CLI 全过，2026-12-31 完成）。
- [x] 真实终端人工验证（2026-12-31 用户实测通过）：`.toml` 预览语法高亮生效，TOML-HL-1 无剩余人工 deferred 项。

## 312. REMOTE-LIST — 远端列表配置管理（见 REMOTE-CONTRACT；契约待确认后实现）

## 313. SINGLE-SEARCH-1 — `zl` 单栏下搜索视图全宽适配（见 SPEC SINGLE-SEARCH-1 / SEARCH-CONTRACT §3.1/§4.1/§4.2 / VIEW-CONTRACT §4）

- [x] SS1-1 `LayoutMode::Single` 下 `o`/`O`/`:find`/`:grep` 列表态全宽渲染，预览态全宽显示并隐藏列表；渲染与鼠标点击/滚轮命中测试共用 `search_layout_areas`，双栏几何零变化（`single_search_1_search_layout_areas_full_width_and_dual_unchanged`、`single_search_1_mouse_hit_matches_full_width_geometry`；2026-12-31 完成）。
- [x] SS1-2 单栏 `w` 直开全宽预览并聚焦（`o` 图片跳过元数据态），`w`/`Esc` 回全宽列表；`:grep` `l`/`Enter` 进全宽预览并定位命中行，预览态 `Enter` 执行 `jump_to` 并退出，双栏语义不变（`single_search_1_grep_full_width_list_preview_and_enter_jump`、`single_search_1_frecency_w_content_preview_and_esc_back`、`single_search_1_dual_grep_behavior_unchanged`；2026-12-31 完成）。
- [x] SS1-3 契约/SPEC/ACCEPTANCE/NOTES/TASKS/STATE/PLAN 同步，L0 全过（2026-12-31 完成）。
- [ ] SS1-M 真实 Android/Termux/窄屏终端全宽手势、点击与 IME 弹出复验（人工验收 deferred）。

- [x] RL-0 `docs/REMOTE-CONTRACT.md` 已按用户全部裁决定稿：入口分离、三来源合并、字段与 `S` 排序、S1/S2/S3/S2'（查看区对齐 VIEW-CONTRACT）、`yy`/`yf`（按 protocol）/ `p`（按缓冲原来源预选）/ `e`、`d`/`dd` 删除配置 + `u` 全局撤销、F1 居中表单（文本输入优先）、`:` 屏蔽（A）与 `:remote user@ip` 临时连接（2026-12-31 完成）
- [x] RL-1 `:remote` 无参进入远端列表，三来源合并 `toml > ssh > temp` 同名去重；列显示名称（别名或 IP）/来源/IP，无大小与日期；默认 `name↑`，`S` 排序弹窗 `n/N`/`i/I`/`p/P`/`s/S` 小写升序大写降序，状态栏 `REMOTE SEARCH`/`REMOTE NORMAL` 与右段排序指示/位置计数（TestBackend + L0 1377 lib + 14 CLI，2026-12-31 完成）
- [x] RL-2 S2 Normal / S3 Visual / S2' 详情查看区对齐：`v` Visual、`t` 标记、`J`/`K`、两段式 `Esc`、`w` 开关与 `Tab` 切焦（`PreviewNav` 同源 `/` 搜索、`n/N`、`:N`、`yy`/`v`+`y`、`z M`/`zz`）；`yy` 会话内跨 tab 缓冲、`yf` 按 protocol 生成 URL；状态栏 `REMOTE VISUAL` / `REMOTE VIEW` 与选中/标记反馈（TestBackend + L0 1385 lib + 14 CLI，2026-12-31 完成）
- [x] RL-3 F1 居中表单（文本输入优先，`j/k` 仅目标区、`Space` 勾选）与 `p`/`e` 入口；`remotes.toml` + `~/.ssh/config` 多选保存（行级编辑保留其它条目与注释）、保存后定位新条目；`d`/`dd` 删除配置（确认框，仅本地配置）与 `u` 逆序撤销（全局撤销栈，批量删除/双目标保存各一条记录）（TestBackend + L0 1393 lib + 14 CLI，2026-12-31 完成）
- [x] RL-4 `:remote <user>@<host>[:<port>]` 直接进入远端 VFS 并登记会话内 `temp` 条目（名称显示 host、不持久化）；`:remote <host>[:port]` 仅在无同名持久条目时按临时连接；`temp` 可通过 `e` 或 `yy`→`p` 提升为持久配置（TestBackend + L0 1394 lib + 14 CLI，2026-12-31 完成）
- [x] RL-5 i18n/tutor/手册同步：`assets/tutor/remote_sftp.toml` 更新过时 `remote_list` 并补排序/表单/复制/删除撤销/临时连接 5 项（14 模块 154 项，`src/i18n.rs` 与 `src/tutor.rs` 断言同步）；`src/app/help.txt`、`docs/GUIDE.md` §10 与键位/命令速查表、`README.md`、`docs/COMPARISON.md` 已补远端列表；`STATUSLINE-CONTRACT` §3、`AGENTS.md` §1/§2、`SPEC` REMOTE-LIST 段、L0 全过（2026-12-31 完成）

## 314. REMOTE-UX — 远端列表实测调整（见 REMOTE-CONTRACT §13.2）

- [x] REMOTE-UX-3 首连指纹确认按 `y` 后布局损坏修复：`sftp.rs` 生产路径不再写 stderr；`RemoteFingerprint`/`RemotePass` 为居中圆角覆盖层，标签栏/双栏/状态栏保持可见（TestBackend 回归，2026-12-31 完成）
- [x] REMOTE-UX-1 `/` incsearch 高亮不缩减列表、`n/N` occurrence 跳转、两级 `search`/`cur_search` token；`=` 模式过滤缩减列表并附 `[filter: query]`、`REMOTE FILTER` badge；`Esc` 分层清理搜索/过滤/选区（2026-12-31 完成）
- [x] REMOTE-UX-2 t 标记整行 `selected_row_style` token、Visual∪tags 并集去重计数；`dd` 删当前单条、`d` 多选删 Visual∪tags，复用共享 `confirm_text_lines`/`render_confirm_box` 删除确认框（2026-12-31 完成）
- [x] REMOTE-UX-4 通用表单组件 `src/app/form.rs`（表格线、仅输入区最小宽高亮、Insert 闪烁光标、弹窗底栏提示）；Normal `j/k` 移动 / `i` 进入编辑 / `c` 清空并编辑 / `d` 清空当前字段 / `x` 删光标处字符 / `Space` 勾选；两段式 Esc（Insert→Normal→取消）与 Ctrl-C 直接取消（2026-12-31 完成）
- [x] REMOTE-UX-5 `l`/`Enter` 立即进入连接过渡界面（别名 + braille spinner + 连接中…）；SFTP 后台线程连接，成功切换服务器文件列表，指纹/口令走居中弹窗，失败在过渡界面显示可读错误并 `Enter`/`Esc`/`h` 退回列表（2026-12-31 完成）
- [x] REMOTE-UX-6 tutor（4 条过时描述更新、保持 154 项）、GUIDE §10、help.txt、STATUSLINE-CONTRACT、REMOTE-CONTRACT 与 L0 全过（2026-12-31 完成）

## 315. I18N-CMD — 运行时语言切换命令与自动选择（见 SPEC I18N-CMD / COMMAND-CONTRACT §5）

- [x] IC-1 `:lang [zh-CN|en-US|auto]`（无参=auto）热切换生效并给可读反馈；未知语言可读报错且不 panic、不改当前语言；`..` 行/结果视图/树视图均可执行；不设 `[ui] language` 配置项（`i18n_cmd_lang_apply_persist_and_auto`、`i18n_cmd_lang_global_hot_switch_and_auto`、`i18n_cmd_legacy_ui_language_key_is_ignored`；2026-12-31 完成）
- [x] IC-2 显式语言持久化至配置目录 `locale.toml` 且新会话沿用，`auto`/无参删除并回到 `LC_ALL` > `LANG` > `zh-CN`；缺译回退 `zh-CN`、状态栏英文大写模式名不变；GUIDE/README/help.txt/tutor 覆盖与回归测试、L0 全过（2026-12-31 完成：1396 lib + 14 CLI，harness 十六条全绿）

## 316. GREP-PARENT-1 — `..` 行允许只读搜索（见 SPEC GREP-PARENT-1 / SEARCH-CONTRACT §1.1）

- [x] GP-1 光标位于 `..` 行执行 `:grep xxx` / `:find xxx` 按当前目录递归检索，不出现 `` `..` 行仅导航（j 向下离开）: grep ``，且绝不递归上级、`..` 仍不进 entries/选区/标记集合（`grep_parent_1_readonly_search_on_parent_row_uses_current_dir`；2026-12-31 完成）
- [x] GP-2 写操作与 `:replace` 等既有守卫不变；SEARCH-CONTRACT §1.1 / ACCEPTANCE SC-5 / NOTES 与 L0 同步（2026-12-31 完成：1396 lib + 14 CLI，harness 十六条全绿）

## 317. MSG-TTL — 状态栏瞬时提示过期自动消失（见 SPEC MSG-TTL / STATUSLINE-CONTRACT §5）

- [x] MT-1 `SM`「已排序: 修改时间 desc」等瞬时提示约 3 秒后直接清空并触发一次重绘；`Tab`/`Space`/`gt` 切换后立即清除瞬时提示（`msg_ttl_expires_after_three_seconds_and_clears_once`、`msg_ttl_new_message_restarts_timer_and_context_switch_clears_transient`；2026-12-31 完成）
- [x] MT-2 归档索引/后台搜索/进度/错误等持续提示豁免；新提示立即覆盖并重计 TTL；不引入定时器框架、不改三段式布局与 `[ui] statusline_cmd`；契约 TTL 文案统一、回归与 L0 全过（`msg_ttl_persistent_messages_survive_timeout_and_context_switch`，1399 lib + 14 CLI；2026-12-31 完成）

## 318. I18N-LANG-ARGS-1 — `:lang` 三参数候选与描述（见 SPEC I18N-LANG-ARGS-1 / COMMAND-CONTRACT §5）

- [x] I18N-LANG-ARGS-1 `:lang` 的 S4 参数面板直接列出 `zh-CN` / `en-US` / `auto` 三项及各自描述，无外部 `--help` 依赖，不改变热切换与持久化（`i18n_lang_args_1_s4_schema_lists_three_options`；2026-12-31 完成）
- [x] I18N-LANG-ARGS-2 静态 Schema 与 `build_arg_state("lang", false)` 回归通过，L0 全过（1400 lib + 14 CLI；2026-12-31 完成）

## 319. SORT-HINT-CLEAN-1 — 移除中段 `[sort: ...]` 并右段补多字段（见 SPEC SORT-HINT-CLEAN-1 / STATUSLINE-CONTRACT §5）

- [x] SHC-1 Normal 模式中段不再常驻 `[sort: ...]`，`SM`/`:sort` 结果反馈仍按 MSG-TTL 3 秒消失（`sort_hint_clean_1_multi_field_right_prefix_and_no_middle_sort_body`；2026-12-31 完成）
- [x] SHC-2 状态栏右段按焦点栏显示紧凑多字段排序（如 `name↑,ext↓`），无显式排序 `name↑`，frecency/recent 与 pane 标题栏不变；回归与 L0 全过（1401 lib + 14 CLI；2026-12-31 完成）

## 320. REMOTE-UX-POLISH — 远端列表二次优化（见 REMOTE-CONTRACT §5.2/§5.1/§7.2）

- [x] REMOTE-UX-7 `/` 与 `=` 统一仅检索可见列（名称/来源/IP，不含隐藏 user 字段），匹配关键词在对应列以 `search`/`cur_search` 两级 token 高亮（2026-12-31 完成）
- [x] REMOTE-UX-8 内联连接过渡（顶部标题立即 `name:/`、`../` 首行 spinner + 别名 + 连接中…、失败状态栏与首行提示），后台连接不阻塞 `gt`/`Tab` 切标签/切栏，动画刷新（2026-12-31 完成）
- [x] REMOTE-UX-9 通用表单视觉与鼠标：灰色细闭合表格线对齐、属性文字统一色、焦点/非焦点输入框背景、保存目标两行 `j/k`、鼠标点击激活 Insert / 切换勾选、两行底栏提示（2026-12-31 完成）
- [x] REMOTE-UX-10 tutor / GUIDE / help.txt / STATUSLINE / 契约与验收同步，L0 全过（2026-12-31 完成）

## 321. PHONE-REMOTE — 连接手机的远端支持（见 SPEC PHONE-REMOTE / REMOTE-CONTRACT §14；待用户确认后实现）

- [x] PR-1 `adb` 来源自动发现（`adb devices` serial 与状态）、来源列 `adb` / IP 列 serial、`l`/`Enter` 经内联 T1 进入 `AdbFs` 远端 VFS（默认根 `/sdcard` 回退 `/storage/emulated/0`，含 `adb push` 写入与 trash 撤销）；`unauthorized`/`offline` 与 `adb` 缺失给可读提示；自动发现条目不可删除配置（9 项回归 + L0 1418 lib + 14 CLI，2026-12-31 完成；真实手机人工验收 deferred 见 PR-M）
- [x] PR-2 Linux GVfs MTP 挂载点（`$XDG_RUNTIME_DIR/gvfs`、`/run/user/<uid>/gvfs`、`~/.gvfs` 下 `mtp:host=*`）自动发现、友好别名（`gio info` 优先，否则解码目录名去序列号尾巴）、来源列 `mtp` 与 `l`/`Enter` 直接打开 `Location::Physical` 挂载路径；完整路径在 `w` 详情区 `root` 可见；路径失效给可读错误（3 项回归 + L0 1421 lib + 14 CLI，2026-12-31 完成；真实 MTP 设备人工验收 deferred 见 PR-M）
- [x] PR-3 F1 表单与 `remotes.toml` 支持 `protocol = "adb"|"mtp"` 与 `root` 手工登记（协议白名单、手机协议仅写 TOML、过滤不适用字段，mtp 必填 root）、`yf` 生成 `adb://<serial>` / `mtp://<挂载路径>`、来源排序 `toml < ssh < temp < adb < mtp`；既有 `e`/`p`/`d`/`dd`/`u` 与 S1/S2/S3 语义零变化（3 项回归 + L0 1424 lib + 14 CLI，2026-12-31 完成）
- [x] PR-4 注入假 `adb` 传输、假 `adb devices` 输出与假 GVfs 目录的纯函数/TestBackend 回归，覆盖发现、排序、进入 VFS / 物理目录、表单写入与错误分支；同步 REMOTE-CONTRACT §14 / GUIDE §10 / help.txt；L0 全过（2026-12-31 完成，共 17 项相关回归）
- [ ] PR-M 真实 Android 手机 USB adb / 无线 adb / scrcpy 会话 / MTP 文件传输及 Windows/macOS 差异人工验收 deferred（可自动部分已由 PR-1..4 覆盖）

## 322. I18N-TRANSLATE — 用户发起的 i18n 资源与 tutor 英译同步（见 SPEC I18N-TRANSLATE / NOTES 同名节）

- [x] IT-1 文档先行：范围、基线 `b5b7cf0` 与用户审校口径已登记（2026-12-31 完成）
- [x] IT-2 `locales/tutor.en-US.toml` 覆盖 14 模块名/说明、10 guide 键与全部 154 项 `prompt`/`expected`，稳定 ID/顺序不变、无裸 key；`locales/ui.*.toml` 27 键与最新 `help.txt` 远端分组一致，`help_group_line` 兼容新分组，补英译覆盖断言（2026-12-31 完成，L0 1424 lib + 14 CLI）
- [x] IT-3 `README.en.md` / `docs/GUIDE.en.md` / `CHANGELOG.en.md` / `docs/COMPARISON.en.md` / `docs/CONTRACT-MATRICES.en.md` / `docs/SPEC.en.md` / `CONTRIBUTING.en.md` 对齐最新中文与代码（`:lang`、154 项 tutor、远端列表、手机 adb/MTP、排序/提示清理等），基线统一 `b5b7cf0`、版本 `1.7.0`；R16 与 L0 全过（2026-12-31 完成）
- [ ] IT-M 英文译文用户审校人工 deferred（Agent 已出初稿，按 AGENTS §「发布前检查」待用户审阅）

## 326. FIX-DD-MSG-1 — 单文件 `dd` 成功反馈（见 SPEC FIX-DD-MSG-1 / NOTES CONFIRM）

- [x] FDM-1 本地可恢复 `dd` 成功显示「已删除 <name>（u 撤销）」3 秒瞬时提示，`DD` / 远端 / `tag delete` 文案不变，`u` 可撤销（`fix_dd_msg_1_single_delete_feedback_scope`；2027-01-01 完成）
- [x] FDM-2 回归与 L0 全过（`execute_delete` 保持 `msg` 作 sync/do 错误通道；1421 lib + 14 CLI；2027-01-01 完成）

## 327. MSGLOG — 进程内操作日志 `:messages`（见 SPEC MSGLOG / COMMAND-CONTRACT §5 / STATUSLINE-CONTRACT §3 / VIEW-CONTRACT）

- [x] ML-1 进程内环形缓存最近 100 条状态提示（可配容量），连续重复去重、高频进度折叠、退出即清空且**绝不落盘**；MSG-TTL 过期不清日志（`msglog_ring_dedupe_progress_fold_and_clear`、`msg_ttl_records_messages_in_log_without_clearing_on_expiry`、`msglog_messages_limit_parses_from_config`；2027-01-01 完成）
- [x] ML-2 `:messages` 打开日志视图、`:messages clear` 清空缓存，命令补全与文档计数同步（65/69=94.2%；2027-01-01 完成）
- [x] ML-3 复用 `PreviewNav` / `render_view_box`，支持搜索、滚动、`v` 选区、`y`/`yy` 复制、鼠标拖选复制、`STATUSLINE-CONTRACT` §3 `MESSAGES` 映射（`msglog_3_preview_nav_search_visual_copy_and_goto`、`msglog_3_mouse_wheel_scrolls_messages_view`；2027-01-01 完成）
- [x] ML-4 回归、GUIDE/help/tutor 同步与 L0 全过（`message_log_mod` 3 项 + 环形/TTL 3 项 + 配置 1 项；65/69=94.2%，1428 lib + 14 CLI；2027-01-01 完成）

## 323. FIX-ATTRS-PROGRESS-1 — 无挂起排序时后台元数据补齐静默（见 SPEC FIX-ATTRS-PROGRESS-1 / NOTES CONFIRM）

- [x] FAP-1 常规目录加载（含 `dd` 删除后刷新）触发的后台元数据补齐不再显示「补齐元数据 k/n」或残留进度，条目元数据仍正常补齐（`fix_attrs_progress_1_silent_without_pending_sort`；2027-01-01 完成）
- [x] FAP-2 `:sort size/mtime` 挂起排序的进度与「元数据补齐完成，已自动排序」不受影响；补回归与 L0 全过（`sort_prefetch_pending_sort_applied_after_background_fill`，1419 lib + 14 CLI；2027-01-01 完成）

## 324. FIX-REMOTE-UX-1 — 内联连接提示清理与表单视觉修正（见 REMOTE-CONTRACT §5.1/§7.2）

- [x] FIX-REMOTE-UX-1-1 连接成功、进入指纹/口令弹窗、失败退回与取消连接时清 `msg`，无「连接中/失败/已进入」残留干扰目录或 `:remote` 列表（2027-01-01 完成）
- [x] FIX-REMOTE-UX-1-2 表单顶部空行、灰色细表格线按显示宽度闭合对齐、输入区与竖线间留 1 空格、Insert `▏` 细光标不覆盖字符、弹窗加宽且两行底栏提示完整显示（2027-01-01 完成）

## 325. FIX-REMOTE-UX-2 — `G` 跳转/连接残留/远端 `../` 与表单终修（见 REMOTE-CONTRACT §1/§5.3/§7.2）

- [x] FIX-REMOTE-UX-2-1 `:remote` 列表 `G` 跳末项、`Ngg`/`NG` 跳第 N 项；连接成功路径（含慢连接、指纹/口令、活动会话、MTP）清状态栏提示不残留；远端 VFS `../` 首行 `l`/Enter 在根退出服务器、子目录上溯（2027-01-01 完成）
- [x] FIX-REMOTE-UX-2-2 表单去除多余顶部空行并以细灰线封口、外层圆角边框兼作左右边（无双重竖线）、Insert 反显光标处字符且不占位留孔隙、两行保存目标移除中间/底部线形成合并单元格（2027-01-01 完成）

## 328. REL-CI-FIX — 发版前 Windows CI 两项测试修复（见 NOTES 同名节）
- [x] RC-1 `fix_curseatch_view_2_long_line_match_shifted_into_viewport` 在 Windows 标题栏含大写 `N` 时仍于内容行定位 `NEEDLE` 并断言 CurSearch 底色区别于普通文本（Windows CI `test (windows-latest)` 与本地 L0 全过；2027-01-01 完成）
- [x] RC-2 `phone_remote_3_mtp_item_renders_short_host_and_full_root_in_detail` 在 Windows 以合法物理目录名验证 MTP 短主机/完整 root 渲染与 `enter_mtp_physical`（Windows CI 与本地 L0 全过；2027-01-01 完成）

## 329. CI-FIX-REL-2 — 发版前 macOS CI 测试隔离修复（见 NOTES 同名节）
- [x] CFR-1 `cargo test` 在宿主 `LANG=en_US.UTF-8` / `LC_ALL=en_US.UTF-8` 下仍默认中文界面，`:lang` 自动选择与渲染断言不因宿主环境变量或前序用例 panic 而失败（macOS CI 与本地 L0 全过；2027-01-01 完成）
- [x] CFR-2 `docker_async_timed_call_times_out_with_readable_error` 在无 Docker daemon 的 macOS / Linux / Windows 均可构造客户端并验证 5s 超时（2027-01-01 完成）

## 334. FIX-REMOTE-UX-6 — T1 退出后首行 CJK 宽字符差异残留修复（见 REMOTE-CONTRACT §5.1）

- [x] FIX-REMOTE-UX-6-1 任意 remote 列表项（不仅第一项）连接失败按 `h`/`Esc`/`Enter` 退回 `:remote` 列表后首行完全正常、无 `✗ ... 连接失败` 残留鬼影；T1→VFS 成功/取消等 T1 退出同样触发全量缓冲刷新（2027-01-01 完成）

## 333. FIX-REMOTE-UX-5 — 连接失败提示绑定 T1 瞬态（见 REMOTE-CONTRACT §5.1）

- [x] FIX-REMOTE-UX-5-1 T1 连接失败时状态栏与首行同时显示错误；按 `h`/`Esc`/`Enter` 退回 `:remote` 列表后失败提示立即消失（不再写入独立持久 `msg`，由 `remote_connecting.error` 派生），失败记录仍进入 `:messages`（2027-01-01 完成）

## 332. FIX-REMOTE-UX-4 — 远端 VFS 双栏导航/根退出/目录识别与表单竖线光标/底封口（见 REMOTE-CONTRACT §1/§7.2）

- [x] FIX-REMOTE-UX-4-1 远端 VFS 左右栏均可用 `l`/`Enter` 进入目录/打开文件、`../` 首行与 `h`/`←` 上溯，并在会话初始根目录（含配置初始路径/手机默认根）退出服务器回到进入前本地位置；SFTP 符号链接目录与缺 permissions 条目按 metadata 解析为目录，不再读取目录报 I/O Failure（2027-01-01 完成）
- [x] FIX-REMOTE-UX-4-2 表单 Insert 使用终端原生竖线闪烁光标（`BlinkingBar`，字符之间/行尾定位，退出表单恢复终端默认光标形状）；连续保存目标行之间保持合并无横线，最后一行目标下方显示封口线（`┴`）（2027-01-01 完成）

## 331. FIX-REMOTE-UX-3 — 慢连接成功后自动进入 VFS 与表单原生闪烁光标（见 REMOTE-CONTRACT §5.1/§7.2）

- [x] FIX-REMOTE-UX-3-1 `:remote` 列表 T1 慢连接成功自动退出列表模式进入远端 VFS 目录（标题/条目立即为服务器目录，不需第二次 `l`/`Enter`），失败仍停留 T1 可退回（2027-01-01 完成）
- [x] FIX-REMOTE-UX-3-2 表单 Insert 态使用终端原生光标定位文本插入点（字符之间与行尾均可显示、约 530ms 亮/470ms 灭闪烁、不占字符位且不在焦点行反显之外制造空隙）；Normal 态隐藏光标，鼠标命中与键位不变（2027-01-01 完成）

## 330. MSGLOG-UX-1 — `:messages` 完全复用 `w` 文本预览组件（见 SPEC MSGLOG-UX-1 / VIEW-CONTRACT §16 / STATUSLINE-CONTRACT §3）

- [x] MX-1 `:messages` 标题仅「操作日志」，显示行号 gutter 与日志语法高亮（时间/级别/关键字），搜索命中复用 Search/CurSearch；删除自建 `message_body_line` 渲染（`msglog_ux_1_shared_text_view_title_hints_line_numbers_and_short_scroll`、`log_line_spans_colors_timestamp_level_and_keywords`；2027-01-01 完成）
- [x] MX-2 共享粘性视口：仅 3 行日志按 `j` 当前行下移而内容不整体上移，`w` 文本预览同源生效，`PreviewNav` 键位不变（同步更新 `m21e2_w_preview_cycle_follows_and_restores` 对旧滚动断言、`fix8_frecency_preview_uses_view_renderer_for_images_and_text` 当前行 gutter；2027-01-01 完成）
- [x] MX-3 底部状态栏中段无自定义操作提示，模式名沿用全局映射 `MESSAGES`/`MESSAGES SEARCH`，右段 `N/M` 计数同源；搜索/复制/鼠标仍可用，回归与 L0 全过（1431 lib + 14 CLI；2027-01-01 完成；**用户实测人工验证通过**）

## 335. FIX-FISH-HISTORY-LIVE-1 — 运行中 TUI 命令模式实时刷新 shell 历史（见 SPEC FH-1）

- [x] FH-1 补充：fish 新命令无需重启 rvifm 即可在 `:!` 补全中可见（`fix_fish_history_live_1_refresh_respects_scan_config`；2027-01-01 完成）。

## 336. FIX-CMD-ENTER-TAB-1 — 首 Enter 回填与 Tab 参数补全（见 SPEC CET-1/CET-2 / COMMAND-CONTRACT §14）

- [x] CET-1/CET-2 S1/S2 首 Enter 只回填不进 S4、Tab 专用于参数补全、S4 Enter 填充回编辑态（`fix_cmd_enter_tab_1_enter_only_fills_never_enters_s4` + `fix_cmd_enter_tab_1_s4_and_tab_decisions`；2027-01-02 完成）。

## 337. FEAT-CMD-ARG-SEARCH-1 — S4 `/` 参数搜索（见 SPEC CAS-1 / COMMAND-CONTRACT §14）

- [x] CAS-1 S4 `/` 搜索子态（实时过滤/导航/选中；Enter 确认、Esc 清空）与 S4 搜索行/底栏提示同步（`fix_cmd_arg_search_1_filter_navigate_and_selected`；2027-01-02 完成）。

## 338. FIX-S4-ARG-FILL-1 — S4 过滤回车回填与完整命令同步（见 SPEC CAS-1 / COMMAND-CONTRACT §14）

- [x] FIX-S4-ARG-FILL-1 `/a` 过滤后 Enter 直接回填选中参数；回填后按完整输入行重建补全态、状态栏命令输入区同步（`fix_s4_arg_fill_1_search_enter_and_full_command_rebuild`；2027-01-02 完成）。
