# SPEC — rvifm 需求规格

本文件是 `rvifm` 的唯一需求来源。所有“做什么、做到什么程度”的结论都在这里；讨论过程与取舍理由见 [NOTES.md](NOTES.md)。

- 项目定位：Rust 编写的 vim 风格 TUI 文件管理器，参考 vifm 交互范式，**非 fork，非行为级兼容**。
- 规格来源：vifm 官方文档/wiki 的特性清单 + 本项目已拍板的简化与重设计。
- 范围分级：**MUST**（必须）、**SIMPLIFIED**（允许简化）、**OUT_OF_SCOPE**（明确不做）。
- 执行顺序以 [TASKS.md](TASKS.md) 为准；验收标准见 [ACCEPTANCE.md](ACCEPTANCE.md)。

## 1. 术语

| 术语 | 含义 |
|---|---|
| Physical | 真实文件系统路径 |
| Archive | 归档文件内部的虚拟路径，形如 `host:/inner/path` |
| Tab | 一个独立的浏览上下文，持有自己的 `Location`、光标、滚动、搜索状态 |
| tag | `t` 键标记文件，用于批量操作；**不是** marks |
| mark | `m` + 字母标记路径、`'` + 字母跳转；由 frecency 实现并持久化（M25-2），与 bookmark 共用数据 |
| Action | 文件操作语义的原子动作，如 `Yank`、`PutMove`、`PutCopy` |
| UndoableOp | 可撤销操作的记录，带所属 tab 与路径 |
| frecency | 基于访问频率与时间衰减的排序机制 |
| pick | 只读模糊选择器子命令 |
| record | 唯一写入访问事件的子命令 |
| PreviewRenderer | 文件管理器与 pick 共用的预览渲染抽象 |
| opener | 文件打开规则与命令配置 |

## 2. 总原则

1. **零配置可用**：不写配置文件也能完成日常浏览、打开、预览、归档浏览、撤销。
2. **定制是加分项**：所有可定制行为遵循同一套分层模型：默认可用 → `prepend` 覆盖 → `append` 补充 → `replace` 完全替换。
3. **核心先闭环**：M0–M2 必须可用，尤其是 `u` 撤销；后续里程碑是增强，不阻塞 v0.1.0。
4. **不追求行为等价**：不逐条复刻 vifm man page；允许简化、重新设计和不兼容。
5. **内建优先**：能在编译期解决的能力，不推给插件、外部脚本或内核模块。
6. **只读边界清晰**：归档内只读；frecency 的 `pick` 只读；写入入口唯一。

## 3. 全局范围分级

### 3.1 全局 MUST

- Linux / Windows 优先；macOS 尽力支持。
- 目录浏览、多标签、文件操作、撤销、选择与批量操作、搜索、配置、帮助。
- 归档浏览不依赖 FUSE 或外部挂载工具。
- 图标与主题内建，不依赖 vifm 插件。
- 图片预览在无原生图形协议的终端上仍有 halfblocks 回退。
- 文件打开零配置可用，且支持 TOML 分层定制。
- frecency 不依赖 fzf、SQLite 或后台守护进程。
- CI 在 M0 起覆盖 Linux + Windows。

### 3.2 全局 SIMPLIFIED

- 配置使用 TOML，不支持 Vim 脚本。
- 命令模式只实现最小 `:` 子集。
- 归档首批支持 `.zip` / `.tar` / `.tar.gz`；压缩 tar 变体随后支持。
- Office 预览只做文本/Markdown 提取，不保证格式还原。
- PDF 预览优先文本提取；视觉预览走可选纯 Rust 后端（`pdf-visual` feature）或可选外部工具。
- 归档虚拟浏览覆盖 `.zip` / tar 家族 / `.7z` / `.rar` / `.iso` / `.deb` / `.AppImage`（类型 2）；Office/ODF zip 容器不走归档 VFS（系统 opener）。
- 主题数量以 `opaline` 内置为准；主题数量优先时可换 `tui-nuances`。
- 键位解析优先复用 `keymap-rs` 系列；不达标时降级为轻量自写 Trie。

### 3.3 全局 OUT_OF_SCOPE

- 与 vifm 的行为级兼容、man page 逐条等价。
- Vim 脚本引擎、插件系统、用户自定义 Action 实现。
- 完整 Vim 引擎（`narwhal-vim` / `vimcore` / `hjkl-engine`）。
- FUSE、`archivemount`、fzf、SQLite、Überzug++、Chafa 作为必需依赖。
- 写入、删除、重命名、移动归档内成员。
- 嵌套归档（归档内的归档）递归浏览。
- 内嵌视频播放。
- AppImage 类型 1（已废弃的 ISO 9660/zisofs 格式）浏览。
- PDF 渲染引擎作为默认/必需依赖（`tdf` / `pdfium-render` 完全禁止；`exprim` 仅允许以非默认 `pdf-visual` feature 引入）。
- 保证 PDF 的零配置视觉预览（默认构建只承诺文本提取 + 可选外部工具回退）。
- 内嵌 SVG 或字体文件；Nerd Font 仍由终端提供。

## 4. 全局行为契约

### 4.1 导航与路径

- 支持双栏与单栏浏览；进入/返回目录、刷新。
- 内部路径统一用 `/`；归档内部路径必须规范化后再渲染、比较、索引。
- 归档位置用显式模型表示，禁止把 `/home/a.zip/src/main.rs` 误判为真实路径：

```rust
enum Location {
    Physical(PathBuf),
    Archive { host: PathBuf, inner: PathBuf },
}
```

- 状态栏/面包屑对归档位置显示为 `host:/inner/path`。
- 归档根目录按 `h` 返回归档文件所在的物理目录。

### 4.2 多标签与状态

- 每个 tab 独立持有 `Location`、光标位置、滚动位置、搜索状态、前进/后退历史。
- 多标签是 M1 的核心浏览能力，不得推迟到后期增强。
- 撤销栈全局共享，`UndoableOp` 记录所属 tab 与路径；跨 tab 撤销能正确定位。

```rust
struct Tab {
    location: Location,
    cursor: usize,
    scroll: usize,
    search: Option<SearchState>,
    history: Vec<Location>,
}

struct AppState {
    tabs: Vec<Tab>,
    active: usize,
    undo_stack: UndoStack, // 全局，操作记录带 tab 标识
}
```

### 4.3 撤销

- `u` 按操作逆序撤销。
- 至少覆盖：删除、重命名、移动、新建目录/文件。
- 删除优先走可恢复路径（回收站或应用内暂存），保证 `u` 可逆。
- 不可逆操作入栈时标记为不可撤销，并给出明确提示。
- 连续多次操作后，`u` 按逆序逐条撤销。
- 跨 tab 撤销：操作发生在非当前 tab 时，撤销能正确定位；必要时自动切回该 tab 或提示。
- 重做 `Ctrl-r` 为可选能力（SIMPLIFIED），不阻塞 M2 验收。
- 归档浏览只读，不进入撤销栈。

### 4.4 搜索、过滤与跳转

- `/` 搜索当前视图，`n/N` 循环跳转。
- 简单 glob 过滤。
- 路径跳转由 frecency 的 `pick` 覆盖；M25-2 marks 由 frecency 实现并持久化（见 §25），与 quickjump 共用 keyword 链路。
- 归档内搜索复用同一套搜索链路。

### 4.5 归档浏览

- 只读虚拟文件系统，不依赖 FUSE / `archivemount`。
- 首批格式：`.zip`、`.tar`、`.tar.gz`。
- 第二阶段：`.tar.xz`、`.tar.bz2`、`.tar.zst`，通过解码层包一层实现。
- 已支持 `.7z` / `.rar` / `.iso` / `.deb` / `.AppImage`（类型 2）等只读虚拟浏览（`.rar` 经纯 Rust `unrar-rs` 读端，solid 归档提取时提示可能较慢；`.7z` 加密/损坏可读错误）。
- `.AppImage` 类型 2 = ELF 运行时 + 末尾追加 SquashFS（纯 Rust 解码，随机访问、直接打开无需索引）：按 ELF 文件头与 section header 计算追加 SquashFS 偏移并校验 superblock；列出/读取成员、`copy_to` 流式落盘、mtime/permissions 元数据；`read` 仍受 64MB 单成员护栏。类型 1（已废弃 ISO 9660/zisofs）或未找到有效 SquashFS 追加段给可读错误，不 panic。
- 打开归档时建立成员索引；读取时按需解码请求的成员，内存占用不随整个归档体积线性增长。
- 归档内导航按键与物理目录一致：`j/k/h/l`、`gg/G`、`/` 搜索、`n/N`。
- 归档内不提供删除、重命名、移动入口（或明确禁用）。
- 错误处理：损坏归档、加密归档、空归档、超大归档索引均不得 panic，给出可理解提示。

抽象接口：

```rust
trait ArchiveFs {
    fn list(&self, inner: &Path) -> Result<Vec<Entry>>;
    fn read(&self, inner: &Path) -> Result<Box<dyn Read>>;
    fn metadata(&self, inner: &Path) -> Result<EntryMeta>;
}
```

`ZipFs` 与 `TarFs` 各自实现该 trait；导航层通过 `Location` 分派，不得在导航层直接塞 `zip`/`tar` 分支。

### 4.6 frecency 选择器

#### 子命令与契约

```text
rvifm           → 文件管理器 TUI
rvifm pick      → 只读模糊选择器（替代 fzf 的角色）
rvifm record    → 静默记录一次访问事件
```

- `pick` 的 stdin/stdout 契约与 fzf 同构：
  - stdin：候选列表，每行一个；
  - stdout：选中的一行；
  - 退出码：0 选中 / 1 取消。
- `pick` **只读**：不写 redb、不更新任何时钟（`global_tick`/`dir_tick`/`file_tick`）、选中后不追加事件。
- `record` 是**唯一写入入口**；只在 shell 真正 `cd` 成功、或文件管理器真正跳转/打开成功后调用。
- 典型用法：

```bash
selected=$(rvifm pick --topic dir < <(fd -t d))
rvifm record --topic dir "$PWD"
```

#### 存储模型

redb 三表，无后台守护进程：

| 表 | 内容 | 写入方 | 读取方 |
|---|---|---|---|
| `events` | append-only 事件：`{path, topic, kind, ts, clock}`，key 为全局单调序号 | `record`、TUI 退出时批量追加 | `pick` / TUI 启动时读增量 |
| `snapshot` | compaction 产物：key = `path+topic`，value = `{content, keyword, score, tick, clock}` | compaction | `pick` / TUI 启动时读 |
| `meta` | `global_tick`（全局事件序号）、`dir_tick` / `file_tick` / `cmd_tick`（类型时钟，后者 M30-1 增补）、`last_compaction` | `record`、compaction | 所有读方 |

- `record` 追加事件、推进 `global_tick` 并推进**对应类型时钟**（dir → `dir_tick`，file → `file_tick`，cmd → `cmd_tick`），**不做评分**；`cmd` 事件由 TUI 内 `:` 执行成功后写入。

**独立事件时钟（2026-11-14 增补；cmd 时钟 M30-1 增补）**：目录（`topic = dir`）、文件（`topic = file`）与命令（`topic = cmd`）事件分别推进 `dir_tick` / `file_tick` / `cmd_tick`，事件 JSON 携带其类型时钟值 `clock`；EMS aging 的 Δtick 一律取**同类型时钟差**——目录高频访问不得稀释文件条目的新鲜度，反之亦然（cmd 同理）。`global_tick` 退化为全局事件序号：仅作 events 表 key 与 compaction 增量游标，不参与 aging。兼容：旧库缺 `clock` 字段时以全局序号兜底（旧语义等价）；`dir_tick`/`file_tick`/`cmd_tick` 缺失时以 `global_tick` 当前值初始化（新旧 aging 连续分叉）。
- `pick` / TUI 启动时读取 `snapshot`，以 `meta.last_compaction` 为增量起点读取 `tick > last_compaction` 的事件，在内存中重放得到当前评分；`snapshot` 中每条记录的 `tick` 用于 aging。
- TUI 运行中所有跳转先在内存中更新评分，不每次写盘；退出时把本次会话访问批量追加到 `events`。
- compaction 在 `events` 超过阈值（默认 5000 条，2026-11-19 定稿）时由 **TUI 启动**惰性触发，或由 `rvifm maintenance compact` 手动执行；写 `snapshot` 后截断已合并事件。惰性触发由 AUDIT-4 实现。**不在 `pick` 路径触发**——`pick` 只读，不得写 snapshot/截断 events（见 AUDIT-1）。
- 无定时器、无守护进程。

#### 评分与分级

- EMS 评分 + event clock。
- 读时统一 aging：存储分数只在其最后一次访问的类型时钟值上有效，查询时按 `score * exp(-λ * (clock_now - clock))` 对齐后再比较；`clock_now` 取该条目 topic 对应的类型时钟（dir → `dir_tick`，file → `file_tick`）。
- 分级匹配（0–7 档，具体档位在 M8-1 固化）：书签 > 文件名 > 中间段 > 通用子串；在 Rust 内存中排序。
- 书签：`keyword != ''` 作为分级标志，书签自身也参与 EMS 评分；取消书签后保留累积分数正常衰减。

#### FRE — frecency 集成落地（2026-12-11 增补；用内置 frecency 取代独立项目）

**背景**：独立项目 `frecency`（Bash+SQLite+fzf）提供 shell 命令与 Neovim 钩子、安装脚本；本批次改写为调用 rvifm 内置 frecency 模块（redb 存储、Rust CLI），砍掉 sqlite3/fzf/gawk 依赖链。行为契约以 [FRECENCY-CONTRACT.md](FRECENCY-CONTRACT.md) 为准。2026-12-17 用户裁决**不对齐 `J`/`jc`/`je`**（命令过多难记），其余集成行为按 FRE-INTEG 与独立项目对齐（详见 FRECENCY-CONTRACT §4/§5.1）。

**MUST**

- **FRE-1 `rvifm list [--topic <t>] [--query <q>] [--limit N] [--json]`**：只读历史条目列表（复用 `pick_ranked_entries_at` / unified 走 `replay_unified`）；`--topic unified` = dir+file 按全局事件序号混合 aging（λ 0.005，与 TUI `o` 同源，FRE-ALIGN 修正）；`--query` 叶子/全路径 ci 子串过滤，keyword 命中条目置顶（grade 7）；非 TTY 每行一个路径（`--json` 时 JSON 对象）；TTY 进 `pick_interactive`；无匹配退出 1、空 query 且空历史退出 0。纯只读：不写 events、不推进 tick。
- **FRE-2 `rvifm init <shell>` 输出扩展**：保留现有 cd-record + Ctrl-T 段，追加 `j`/`ji`/`o`/`M` 函数（语义见契约 §4）；不提供 `J`/`jc`/`je`（2026-12-17 用户裁决）；不写用户 rc 文件。
- **FRE-3 Neovim 集成**：`BufReadPre` 保存输入路径 + `BufReadPost` + `BufNewFile` 钩子，跳过空路径/目录/非 file buftype/URI，异步 `rvifm record --topic file <path>`；打开已有文件先用 `rvifm recent --topic file --within 5 <path>` 去重（避免 rvifm 打开记录 + Neovim 钩子重复计分）；jobstart 失败静默。

**SIMPLIFIED**

- `o` = `rvifm list --topic unified`（空参交互选择、非空 query 取最优，目录 cd / 文件输出路径）；`j` 具备 cd 兼容（`-`/已存在目录优先）；`ji` 交互选择后 cd；`M <kw>` = `record --topic dir --keyword`；Ctrl-T 用 `rvifm list --topic dir --interactive`。

**OUT_OF_SCOPE**

- 不迁移旧 SQLite `file.db` 历史（新历史从 0 开始）。
- 不实现 shell 端 remove/undo（用 rvifm TUI 内 `d` 键）。
- 不保留 fzf UI（ratatui 自绘）；不做 vifm 集成。

#### FRE-PICK-UI — 终端 frecency 选择器弹窗与模式对齐（2026-12-17 用户指令）

**背景**：终端执行 `o`/`ji`/Ctrl-T 经 `rvifm list --interactive` 进入的交互选择器此前为全屏、单模式（↑/↓/j/k/Esc/Enter/w/字符输入），与 TUI 内 `o` frecency 面板的 SEARCH/NORMAL/VISUAL 模式、快捷键与视觉不一致；同级独立 frecency 项目以 90%×80% 圆角弹窗呈现。本批次将终端选择器改为居中圆角弹窗并尽量对齐 TUI 效果，行为契约见 FRECENCY-CONTRACT §3.2/§6。

**MUST**

- **FPU-1 弹窗样式与尺寸**：交互选择器绘制为居中弹窗，宽 90%、高 80%（小终端钳制），圆角外边框，绘制前 `Clear`；弹窗内标题/搜索输入行、候选列表（图标+全路径+右对齐 score+查询高亮，与 TUI frecency 面板同源）、`w` 预览（≥60 列双栏，预览与 TUI 同源）、底部状态栏（模式 badge `FRECENCY SEARCH/NORMAL/VISUAL` + 中段 + 右段 `N/M`）。
- **FPU-2 模式与键位对齐**：默认 SEARCH（可打印字符输入、Backspace、Ctrl-U 清空、Ctrl-J/K 与 ↑/↓ 移动、Enter 选中、Esc→NORMAL 保留过滤）；NORMAL（j/k/↑/↓、gg/G、Enter/l 选中、`/` 回 SEARCH、`c` 清空留在 NORMAL、`w` 开关预览、`v` 进 VISUAL、yf/yn/yc/yC 复制；其它可打印字符忽略并提示）；VISUAL（v/Esc 退出、移动扩展选区、t 内存标记、y 复制、状态显示选中项数）；Ctrl-C 任意模式立即取消，NORMAL Esc 取消退出码 1。
- **FPU-3 只读边界**：`pick`/`list`/`cmd` 仍纯只读——`dd`/`r`/`u` 只显示只读提示，不写 redb/events.pending、不推进 tick；`e`/`gi` 仅提示选择器不支持；`list --interactive` 在 stdout 非 TTY 时仍 UI 走 `/dev/tty`、选中路径写 stdout。

**SIMPLIFIED**

- 预览窗格不实现独立预览焦点/滚动/搜索（Tab 不切换预览焦点）；终端选择器不挂起弹窗启动外部编辑器或 git TUI。
- 列表沿用现有 3 元组候选（路径/topic/score），不额外回传 keyword 标记列；候选排序与过滤语义不变。

**OUT_OF_SCOPE**

- 不改变 frecency 评分、存储、记录入口与只读红线；不引入 SQLite/fzf/新 crate；不新增配置项。
- 不把 TUI 内 `o` 面板改成弹窗（仅调整终端 `o`/`ji`/Ctrl-T 选择器）；不自动发版。

#### M17 — 递归搜索与查看器批次（2026-11-15 增补；用户设计：结果=虚拟目录 + 交互式查看器）

**背景**：vifm 的 :find/:grep 是外部工具封装（findprg/grepprg），结果进一次性菜单；社区靠 fzf 管道弥补。rvifm 用 ripgrep 拆出的 `ignore` crate（并行遍历 + gitignore 感知）+ `regex` 原生实现，且结果以**虚拟目录**形态进入既有导航体系——比"一次性 picker"更符合工作流（用户拍板的设计修订，替代 frecency picker 方案）。

**MUST**

- **SRCH-1 `:find [pattern]`**：
  - `ignore` crate 递归遍历当前 tab 物理目录；尊重 .gitignore/.ignore；隐藏文件开关跟随 show_hidden 配置；结果上限 1 万（截断时状态栏提示）。
  - 结果以**虚拟目录**呈现（沿 :tree 同构：`Tab.results`，items/entries 平行表）——条目显示**全路径**，既有导航操作（j/k/gg/G/Ctrl-u/d/yy/Ctrl-G/w）与对侧预览跟随即目录语义。
  - `l`/Enter：定位到命中文件所在目录 + 光标停在该文件（退出结果视图）；Esc/h：退出回到原目录。
  - 只读守卫：M17 首版在结果视图内拒绝写操作（dd/DD/cw/rename/copy/move/t/v）；**M38-1 起 `:find`/`:grep` 结果视图的 `yy`/`dd`/`p`/`:tag`/`:rename`/`:chmod` 映射回真实路径**，`:compare`/`:rename` 预览视图保持只读；`:replace` 修改条目指向的文件内容（REPLACE 批次，2026-12-05）；`:find`/`:grep` 重执行 = 替换结果。
- **SRCH-2 `:grep [pattern]`**：
  - `ignore` 遍历 + `regex` 逐行匹配；条目显示 `路径:行号: 内容`；二进制（含 NUL）/非 UTF-8 文件跳过。
  - regex 非法表达式返回可读错误（不 panic）；其余语义与 SRCH-1 一致。
- **VIEW-1 预览查看器**：
  - `w` 在结果视图（或任意文件上）激活交互式查看器（右 pane）：**行号** + j/k/gg/G/Ctrl-u/d 滚动 + `/` 搜索（定位第一个匹配 + 匹配子串高亮）+ `n/N` 循环 + q/Esc/w 退出。
  - `:grep` 命中打开查看器时定位到命中行。
  - 查看器状态由 tab 持有；光标移动/重进重置。

**SIMPLIFIED**

- 遍历只收文件（目录不进结果）；匹配为大小写不敏感子串（:find）/正则（:grep）；非 UTF-8 文件跳过。
- 查看器不做语法高亮（tree-sitter 另立任务）；匹配高亮复用 FIX-1 的 match_range。
- 会话结果不缓存（重执行即重新遍历）；无后台化（M13-8 基础设施后续可接）。

**OUT_OF_SCOPE**

- 外部 find/grep 二进制封装（findprg/grepprg 路线）。
- 归档内递归搜索（M7 只读 VFS 边界）；树视图/右 pane 结果模式。
- 搜索替换：amber 路线已放弃，改由内建 `:replace` 交付（REPLACE 批次，2026-12-05，见文末 REPLACE 节）；外部搜索 TUI 工具集成。
- opener 行号插值（"打开并跳行"）；语法高亮。

#### M21 — UI/UX 打磨批次（2026-11-17 增补；缺陷修复×9 + 体验增强×8）

**硬约束**：界面调整只做视觉/布局，不改键位语义与文件操作行为；目录 tree 预览只读不导航；`w` 激活后焦点留在左 pane，j/k/gg/G 右 pane 跟随；重命名键位 `I`/`cc`/`A`/`R`，`R`=`:rename` 走 $EDITOR 多选列表；跳转选择器不隐藏双 pane 列表、默认搜索模式；不引入新 GUI 依赖（语法高亮复用 tree-sitter/syntect 已有路径）；不新建事件总线——record 调用点直接落在既有"目录切换/文件打开成功"路径。

**缺陷修复（MUST）**
- **M21-F1 界面风格**：左右 pane 各带边框（焦点态高亮）；居中分开；pane 顶部显示各自路径，状态栏不再显示路径；按文件类型着色（目录/可执行/符号链接/归档/图片/视频/代码，参考 yazi filetype + vifm 配色语义）；选中文件时底部显示详情（大小/权限/时间/类型）。
- **M21-F2 焦点视觉**：状态栏不显示"当前焦点 pane"文字；焦点 pane 当前行正常高亮，非焦点侧当前行 DIM 灰化（vifm TopLineSel/TopLine 语义）。
- **M21-F3 搜索 Esc 清理**：Esc 退出搜索后状态栏与列表高亮全部清除；再次 `/` 干净进入，不残留上次匹配。
- **M21-F4 `h` 返回定位**：从 B 返回 A 时光标落在 B 条目；归档内 `h` 返回物理目录时光标落在归档文件上。
- **M21-F5 外部变更自动刷新**：`notify` crate 监听当前物理目录（创建/删除/重命名/修改）→ 自动刷新并保持光标；归档视图不监听；远端不在本轮；监听失败静默降级。
- **M21-F6 目录 tree 预览**：光标在目录上时右 pane 浅层 tree（深度 1–2，条目数上限）；走 tree 渲染路径不走文本读取（不报"无法读取/非 UTF-8"）。
- **M21-F7 PDF/Office 预览分流**：核实预览分流——pdf 走文本提取+可选视觉、doc/docx 走 office_oxide，均不得落"文本文件读取"通用路径；失败提示按类型（"PDF 文本提取失败"/"Office 文档解析失败"）。
- **M21-F8 opener stderr 抑制**：`system_open` 不把 GUI 程序 stderr 漏到终端（重定向 Stdio::null 或等效）；失败错误进状态栏。
- **M21-F9 进入目录 record**：TUI 中 `l`/`Enter` 成功进入目录后调用 `record`；失败/取消不记录；与 shell hook 语义一致不重复。

**体验增强（MUST）**
- **M21-E1 列表属性列**：大小列（目录 `<DIR>`）+ 修改时间列（`yyyy-mm-dd HH:mm:ss`）；列宽自适应，窄终端优先文件名；配置开关（默认布局 + 显示/隐藏）。
- **M21-E2 `w` 预览模式验证补缺**：现状 view_mode（M13-9/M14-1/VIEW-1）已实现"焦点不离开左 pane + j/k 跟随预览"——本任务为验证 + 补缺（无则修）。
- **M21-E3 语法高亮**：文本预览语法高亮（复用 tree-sitter/syntect）；`.txt` 内容推断（shebang/配置模式），失败降级纯文本；大文件截断提示。
- **M21-E4 灵活重命名**：`I`（光标在名首）、`cc`（清空）、`A`（光标在名尾）、`R`/`:rename`（$EDITOR 多选列表，批量应用）；批量入撤销栈整批 `u` 可逆（`R` 复用 M13-6 cw 管线）。
- **M21-E5 `:mkdir` 定位 / `:mk` 进入**：`:mkdir <名>` 后光标定位新目录；`:mk <名>` 创建并进入；失败不改光标。
- **M21-E6 归档 `.tar.xz`/`.tar.bz2` 验证**：现状已实现（M7-8 五压缩形态）——本任务为验证 + 补缺。
- **M21-E7 `=` 过滤增强**：实时过滤 + `*` 通配符；无通配符时隐式 `*模式*`（vifm 语义）；Esc 清除恢复。
- **M21-E8 跳转选择器增强**：区域 80%×80% 不隐藏双 pane；默认搜索模式，Esc→Normal 再 Esc 退出；Vim 操作（j/k/gg/G/Enter/l）；记录补全（目录：l/Enter/:cd/鼠标点击进入成功；文件：l/Enter/鼠标点击打开成功；失败/取消/预览不记录）；`:j`/`:J` topic 过滤复用（现状已有，验证）。

**SIMPLIFIED**
- M21-F5：若迭代超 5 轮缩到"仅当前目录刷新"；M21-F9/记录补全缩到"仅目录进入记录"。
- M21-E1：列顺序定制后续增强，本轮仅开关。
- M21-E8：记录补全不新建事件系统，调用点直接落既有成功路径。

**OUT_OF_SCOPE**
- 键位语义与文件操作行为变更（视觉/布局限定）。
- 归档视图监听外部变更；远端 VFS 自动刷新。
- 新外部 GUI 依赖；新事件总线/钩子系统。

#### M24 — 交互增强与列表规范（2026-11-19 增补；来源：DeepSeek 对标分析蒸馏 + 用户列对齐要求）

**硬约束**：列对齐使用固定列宽 + 填充（非终端 tab）；自然排序不引外部 crate（自写数字感知比较器）；可视模式操作与 M2/M3 撤销栈集成；命令历史仅内存（不持久化）；所有新键位经 keymap.rs Action 驱动。

**MUST**
- **M24-1 Pane 列对齐规范**：文件列表条目行——文件名**左对齐** + 空白填充至固定列宽；大小**右对齐** + 人性化展示（B/KiB/MiB/GiB，复用 format_size）；日期**左对齐** （分钟精度，format_mtime 截取）；三列间距 2 空格；窄终端隐藏属性列（复用 M21-E1 自适应）；左右 pane 共用。
- **M24-2 自然排序**：文件名含数字段时按数值排序（1.txt < 2.txt < 10.txt）；实现为 `natural_cmp(a, b) -> Ordering`（分段解析数字/非数字，数字段按 u64 值比较、非数字段按字典序）；受 Config.ignore_case_sort 影响；S 对话框增加 "natural" 字段。
- **M24-3 可视模式（2026-11-28 修订）**：仅 `v` 进入可视选择（选中整行/目录），j/k 扩展选区、d/y/x 复用 M3 批量管线、Esc 退出；原 `V` 与 `v` 同实现且无额外语义，按用户裁决移除（见 M86-7）。
- **M24-4 可视模式操作扩展**：可视模式（v/V）内 `d` 删除选中项（入撤销栈）、`y` 复制选中项路径（M23-10 yf 同语义）、`x` 删除（=d 别名）；状态栏显示选中项计数（复用 VISUAL 指示）。
- **M24-5 计数前缀扩展**：`Nj`/`Nk`/`NG`/`Ngg`/`Nh`/`Nl` 消耗 `InputState.count` 执行 N 次；`Ndd`/`Nyy` 对 N 个条目批量执行；现有 `N gt` 不变。
- **M24-6 命令历史**：`:` 模式按 ↑/↓ 浏览已执行命令（内存 Vec，会话内有效）；Enter 执行选中历史命令；Esc 退出；无持久化。
- **M24-7 路径补全**：`:` 模式按 Tab 补全当前输入词为文件/目录名（前缀匹配，循环切换候选）；`~` 展开为 HOME；补全候选来自当前 pane 目录列表（M21-E1 同源）。
- **M24-8 目录对比 :compare**：`:compare` 比较左右 pane 目录内容（按文件名+大小），结果复用 Tab.results 虚拟目录（条目前缀：`=` 相同、`!` 不同、`<` 仅左、`>` 仅右）；只读不入撤销栈；l/Enter 定位到实际路径。
- **M24-9 任务视图增强**：`:jobs` 覆盖层增交互——j/k 选择作业、x 取消运行中作业（通过 JobStatus 标记取消）、Esc 关闭；取消实现：Job 增 cancel_requested 标志，后台线程检查后终止。

**SIMPLIFIED**
- M24-2：自然排序支持小数（1.5.txt < 2.txt）；不支持负数/科学计数法。
- M24-3：V 模式选中即打 tag（复用 M3-2 tag 集合），不新建选择结构。
- M24-6：命令历史仅存本轮会话已成功执行的命令（失败不记）；上限 100 条。
- M24-7：补全仅前缀匹配（无模糊）；候选超过 10 个显示计数。

**OUT_OF_SCOPE**
- 块可视模式 Ctrl-v；命令别名（% 变量已有）；符号链接创建（deferred）；磁盘用量 :du（deferred）；过滤历史循环（= 已有实时过滤）。会话持久化 / 归档创建 / Git 状态列已于 2026-11-19 经用户指令重新立项为 M25（见 §25），不再属于本节范围。

#### M26 — 归档创建扩展与外部工具降级（2026-11-19 增补；来源：用户讨论稿蒸馏，与 M25-3/4 现状合并评估择优）

**硬约束**：内建写端仅纯 Rust crate（零 C 编译期依赖原则不变）；外部 CLI 仅显式探测后调用，缺失优雅终止（可读提示、不生成半成品、不 panic）；不改写已有归档、不做嵌套归档递归浏览（AGENTS §5.1 边界维持）；产物与校验文件入撤销栈（`u` 可逆）；外部命令参数逐项传递不经 shell 解释（防注入）。

**MUST**
- **M26-1 :archive 后台作业化**：迁移 M13-8 Job 模型（同 :tag copy/move）——创建过程后台线程执行，UI 不阻塞；完成回包（撤销栈入栈 + 刷新 + 提示）；:jobs 可见、x 可取消（M24-9 cancel_requested）。
- **M26-2 7z 内建创建**：`sevenz-rust 0.6`（纯 Rust，crates.io 核实 2026-11-19）`ArchiveFormat::SevenZ` 分派；缺扩展名补齐、同名不覆盖、校验文件链路（M25-4）与对话框格式列表同步扩展。
- **M26-3 7z 只读浏览升级**：M7-9 的 7z"解压提示"升级为 ArchiveFs 虚拟浏览（sevenz-rust 读端复用同一依赖；损坏/加密/空可读错误；M7 只读边界不变）。
- **M26-4 外部 CLI 归档降级**：rar / cab / lzh / tar.xz / tar.bz2 / tar.zst 创建——PATH 探测（7z/7za/7zr、rar；M25-6 find_git_tui 同款探测模式）→ `std::process::Command` 调用 → 输出抑制（M21-F8 同款）→ 缺失优雅终止（"创建 .rar 需要 rar/7z，未在系统中找到"）；CLI 失败按退出码/stderr 给可读错误；不生成半成品；产物入撤销栈。
- **M26-5 README 归档创建文档**：格式行为表（内建：zip/tar/tar.gz/7z；外部 CLI：xz/bz2/zst/rar/cab/lzh；校验默认 md5）；libarchive_oxide / OxiArc 列观察项（统一归档库成熟后再评估，见 NOTES）。

**SIMPLIFIED**
- M26-1：作业粒度 = 单次 :archive 命令（无进度百分比，完成/失败二元提示 + :jobs 状态）。
- M26-2：7z 压缩方法缺省 LZMA2 默认参数（不暴露压缩级别配置）。
- M26-4：外部 CLI 命令模板按格式硬编码（`7z a <归档> <条目...>` / `rar a ...`）；探测在首次创建该格式时执行（不缓存启动态）。
- 通用：M25-4 的对话框/校验/撤销语义对所有新格式透明复用，不新增配置面。

**OUT_OF_SCOPE**
- ArchiveWriter trait 抽象层（评估否决：枚举分派 + pack_* 函数已满足，格式数少不值得间接层——见 NOTES M26 立项）；归档内写入；7z 加密归档创建；分卷（multi-volume）；xz/bz2/zst 纯 Rust 编码器（crates.io 核实不可用/不成熟——lzma-rust 不产出 .xz 容器、bzip2 纯编码器不存在、yolowzstd 0.1.x 过年轻，走 M26-4 外部 CLI）。

#### M27 — 0.8.0 实测问题与 vifm 视觉对齐（2026-11-19 增补；来源：用户 0.8.0 实测反馈）

**硬约束**：符号链接目录必须在 rvifm 内部导航，不得因类型判定错误落到系统 opener；视觉调整不得引入新依赖、不得为特定终端写硬编码分支（AGENTS §5.5/§5.6），主题缺失、`NO_COLOR`、无 Nerd Font 时必须安全回退；PDF 仍遵守 AGENTS §5.5 的探测顺序——文本提取必须先执行，`prefer_image` 只改变“展示优先级”，不得跳过文本提取。

**MUST**
- **M27-1 符号链接目录进入**：物理视图分类条目时必须跟随符号链接目标判定 `is_dir`（保留 `is_link` 用于着色）；`ln -s <dir> link` 后 `l`/`Enter` 进入目标目录（rvifm 内部 `navigate_to`），不得调用 `system_open()`；目录优先排序、`..` 返回、目录树/预览的目录判定与之一致；断链不得使目录列表加载失败，`Enter` 给出可读提示且不 panic。
- **M27-2 vifm 风格布局与配色**：默认去掉左右 pane 的整框边框，改为 vifm 式布局——标签栏 1 行、每个 pane 顶部路径行 1 行、双 pane 之间 1 列分隔线（**M45-1 裁决后改为可配置 `[ui] pane_separator`，默认 false = 不显示；true 恢复分隔线**）、底部状态行；用背景色而非边框区分：`TabLine`/`TabLineSel`、`TopLine`/`TopLineSel`（非焦点/焦点 pane 路径行）、`Border`（分隔线）、`StatusLine`/`CmdLine`、`CurrLine`/`OtherLine`、`Selected`；文件类型映射 vifm 组名（`Directory`/`Link`/`BrokenLink`/`Executable` 等），缺失时回退现有 `ft_*`/16 色；新增 `[ui] pane_borders`（默认 false；true 恢复旧整框外观）；主题样式存在时优先，未激活主题时使用 vifm Default 风格的 16 色回退。
- **M27-3 PDF 首页/前两页图像预览（可配置）**：TUI 查看器（`w`/view）在 PDF 文本提取后，可按配置生成前 1–2 页图像交给 `ImageEngine` 渲染；`[preview] pdf_image_pages = 0|1|2`（默认 1；0 关闭）与 `pdf_prefer_image = false|true`（默认 true；见 UX-FIX-1218）；`prefer_image=false` 时仅在文本层不足（`NeedsVisual`）才走图像，`true` 时文本提取成功后仍优先展示图像；探测顺序仍为 `pdf-inspector` 文本 → `exprim`（仅 `pdf-visual`）→ `pdftoppm`/`mutool`；任一环节失败（工具缺失/非零退出/解码失败/超页数）回退到已提取文本或可读提示，不 panic；外部命令逐参数传递、不经 shell，临时图像文件在预览切换/退出时清理；输入文件大小与导出像素沿用 M11/AUDIT-2 护栏；`pick` 的 PDF 预览不在本任务（AUDIT-3 决定）。

**SIMPLIFIED**
- M27-1：进入后路径可显示链接路径或解析后的目标路径；不实现“编辑链接目标/创建链接”UI。
- M27-2：只覆盖 TUI 主界面（列表/预览/归档共用样式）；不实现 vifm 的完整 `:highlight` 语法或目录级 colorscheme；不新增第二行命令栏，状态行沿用 1 行。
- M27-3：只渲染前 1–2 页，不做任意页跳转/缩略图/连续滚动；DPI 固定（约 150），不暴露配置；2 页在预览区上下排列，空间不足时至少显示第 1 页并提示。

**OUT_OF_SCOPE**
- 符号链接创建/修改、链接目标解析对话框。
- vifmrc/完整 vifm 颜色方案解析、运行时 `:highlight` 命令。
- PDF 全页渲染、文本层重建、OCR、PDF 编辑。

#### M28 — 运维操作补齐（2026-11-20 增补；来源：评估报告蒸馏，用户确认 P1；对标 ranger/Total Commander/Double Commander/vifm）

**硬约束**：新建链接/批量重命名均为可逆写操作——必须入撤销栈且失败无半成品；`M27` 曾把"符号链接创建"列为该里程碑 OUT_OF_SCOPE，本批次以独立任务将其转入范围；Windows 平台差异（符号链接权限）只做回退与可读提示，不引入提权路径。

**MUST**
- **M28-1 `:link` 符号链接创建**：`:link <dest>`（作用域 = tags / `v` 选择 / 光标条目，与 `:archive` 同口径；dest 相对当前目录或绝对路径）为条目创建符号链接；Windows 目录条目在符号链接权限不足时回退目录联接（junction），文件条目无回退、可读提示；成功入撤销栈（`u` = 删除新建链接）；失败（已存在/权限/非法路径）可读提示、不覆盖、无半成品。
- **M28-2 `:rename` 结构化批量重命名**：`:rename s/<pat>/<repl>/[i]`（regex 替换，`i` 大小写不敏感标志可选）、`:rename prefix=<str>`、`:rename suffix=<str>`、`:rename seq=<start>,<step>,<width>`（序号插入）；作用域同 `:archive`；执行前在虚拟结果目录预览 `旧名 → 新名`（M24-8 结果前缀语义复用），确认后整批应用、取消不动；不符规则条目跳过并列出（沿用 M13-6 cw 的"同名/非法跳过"口径）；整批经既有 rename 撤销链路（`u` 一次逆序恢复全部）。
- **M28-3 `:jobs` 任务视图增强**：`p` 暂停/恢复运行中作业（`Job` 增 paused 协作式标志，检查点在条目循环边界，与 cancel_requested 同模式）；Enter 打开作业详情覆盖层（类型/源/目标/已处理条目数/传输字节数/速率滑动平均/已运行时长），Esc 返回；`:jobs` 列表增状态列（running/paused/done/cancelled）；暂停期间事件循环不阻塞（导航/`:q` 照常响应）。
- **M28-4 M28 文档收尾**：help.txt 补 `:link` / `:rename` / `:jobs` 增强键位；README 核心特性段同步；ACCEPTANCE §28 全部勾选后批次方可关闭。

**SIMPLIFIED**
- `:rename` 第一期仅上述结构化形态；大小写转换/扩展名专用子命令不做（`s///` 已覆盖）；预览仅确认/取消，不可逐行编辑。
- `:jobs` 详情速率用滑动平均估算，不做精确 ETA；暂停粒度为作业级。
- `:link` 不做硬链接；链接目标按用户输入原样（不做相对化/绝对化选项）。

**OUT_OF_SCOPE**
- 硬链接创建与硬链接计数列、符号链接循环检测。
- 作业优先级、多作业并行暂停编排。

#### M29 — 对比增强（2026-11-20 增补；来源：评估报告蒸馏，用户确认 P1；对标 vifm `:compare bycontents` + `dp`/`do`）

**硬约束**：`dp`/`do` 是写操作——复制走既有确认与撤销链路，删除走可恢复路径；内容对比必须有单文件体积上限（沿用 M11/AUDIT-17 护栏口径），不 OOM、不 panic。

**MUST**
- **M29-1 `:compare bycontents`**：`:compare bycontents` 对比左右 pane 目录内容（无参 `:compare` 保持 M24-8 按名+大小行为）；内容判定 = SHA-256（现有 `sha2` 依赖）；单文件读取超护栏上限的条目标注跳过、不 OOM；结果复用 `Tab.results` 虚拟目录前缀（`=` 相同 / `!` 不同 / `<` 仅左 / `>` 仅右）；不递归（与 M24-8 同口径）。
- **M29-2 对比结果 `dp`/`do` 同步**：`dp` = 将另一侧差异条目复制到当前侧（仅 `>` 条目；`<`/`!`/`=` 可读拒绝）；`do` = 删除当前侧多出条目（仅 `<` 条目，走可恢复路径）；均入撤销栈（`u` 可逆）；操作后对比结果自动重建（前缀变化正确；`u` 撤销后结果为静态快照、重跑 `:compare` 刷新——与 :find/:grep 语义一致）。**覆盖同步裁剪（2026-11-20 实现期决策，见 NOTES）**：`!` 条目不支持覆盖同步（copy 链路无覆盖确认流，引入属新范围）——可读拒绝，键位沿用 vimdiff 借名（dp/d 键序列经 Keymap 注册）。
- **M29-3 M29 文档收尾**：help.txt / README 补对比增强条目；ACCEPTANCE §29 逐项勾选后批次关闭。

**SIMPLIFIED**
- 内容对比为顶层条目级；`!` 条目预览显示大小/哈希差异信息行，不做逐字节 diff 视图。
- `dp`/`do` 仅顶层条目；不做目录树合并与双向自动 sync。
- `!`（两侧内容不同）条目不支持覆盖同步——可读拒绝（copy 覆盖确认流不在既有基建中，引入属新范围）。

**OUT_OF_SCOPE**
- 时间戳比较策略切换（内容哈希判定已足够）；递归目录树对比。

#### M30 — frecency 通用化（2026-11-20 增补；来源：M25-7 评估立项（NOTES"可行、迁移成本低"）+ 用户指令"对齐同级 frecency 项目最近更新"）

**对齐基线**（同级项目 `frecency`（bash+SQLite+fzf），2026-11-19 HEAD `d7e03d0`）：topic 命名用 `cmd`（其架构注释 dir/file/cmd/自定义 topic）；清理仅容量裁剪、**无分数下限**——同级项目 2026-11-18 引入 per-topic score floor 当日撤销（理由：分数是序数、绝对值跨使用模式无意义、阈值是 MAX_ENTRIES 的不可预测替身、低分重要条目必须可达），REGRESSION 固化 "no score-threshold cleanup" 不变量；书签 = keyword 事件、unbook 保留历史（rvifm M25-2/M23-2 已同构）；pick 只读、选择不计访问（rvifm AUDIT-1 已同构）；其 picker `g` action（gitui/ziggity/lazygit 优先级探测）与 rvifm M25-6 `gi` 同源，无需改动。

**MUST**
- **M30-1 cmd 事件 schema 与记录链路**：`EntryKind` 增 `Command` 变体（serde 新变体，旧数据零迁移兼容）；topic = `"cmd"`；`:` 命令 Enter 执行成功后 record（M24-6"成功才记录"语义扩展到写命令路径，失败不记录）；`IGNORE_PATTERNS` 扩展到 cmd topic（glob 匹配命令文本，命中静默跳过）；`[frecency]` per-topic λ / max_entries 增 cmd 档（λ 缺省 0.01，与 dir/file 同；compaction/pick 一致性沿用 AUDIT-16 口径）。
- **M30-2 `:` 命令历史迁移**：↑/↓ 数据源从会话内存 Vec 切换为 replay cmd topic 顶层 N 条（跨会话持久；排序 = 前缀分级 M23-1 + EMS 分数）；当前会话未落盘命令并入显示（NAV-4 会话合并语义）；↑/↓ 交互形态与 Esc/Enter 行为不变。
- **M30-3 路径补全加权**：`:` 模式 Tab 补全候选排序 = frecency 分数（Navigate/Open 事件，TUI 启动 replay 只读读取）优先、无记录条目字典序兜底；store 缺失/空时零成本降级（行为与现状一致）；候选来源仍为焦点 pane 条目（不引入全库模糊搜索）。
- **M30-4 命令书签**：命令文本可设为 keyword 书签（设置入口实现时定——历史菜单标记或 `:cmdmark <chars>`；消费 = `:` 模式内展开为命令文本供编辑/执行）；unbook 保留历史（M23-2 语义）；多字符书签在 `o` 搜索享高优先级（M23-1 既有，cmd topic 验证）。
- **M30-5 文档与隐私收尾**：README / help 明示"命令文本持久化写入 frecency redb（IGNORE_PATTERNS 可排除）"；对齐结论入 NOTES；ACCEPTANCE §30 勾选后批次关闭。

**SIMPLIFIED**
- 第一期 pick 不加命令视角（仅 TUI 命令行消费；同级项目 picker 已含 command preview——列为后续增强，不阻塞本期）。
- 命令书签设置/消费键位在实现批次内定，help 记录即可。

**OUT_OF_SCOPE**
- 不引入分数下限清理（对齐同级项目不变量）；清理仅容量裁剪（M23-3 既有语义）。
- shell 集成级命令自动记录（bash `PROMPT_COMMAND` 等）——rvifm 只记录 TUI `:` 内命令，同级项目的 shell 侧记录不属于 rvifm 职责。

#### M31 — 文档与验收补齐（2026-11-20 增补；来源：评估报告第四/五节建议，用户确认采纳）

**MUST**
- **M31-1 README 状态与边界同步**：开发路线表 M26 行"已确认启动"→ 已完成（漂移修正）；归档创建行为表补加密 7z / 分卷 7z 支持边界两行（措辞以 M26-3 实际行为为准——加密与损坏均给可读错误、分卷不支持虚拟浏览）；提权/运行时依赖段补 Windows UAC 边界句（M12 为 `sudo -A` 口径，Windows 尽力而为）。
- **M31-2 ACCEPTANCE 补可执行条目**：`:jobs` 取消响应时延条目（长传输作业中途 `x` 的终止时延上限，数值实现时定并写入条目）；外部 CLI 归档"安装/不安装"双环境验收（未装工具 → 可读错误；装 7z 但不支持 cab 打包 → 精确提示）。
- **M31-3 M11-6 手工验证清单**：ACCEPTANCE 独立小节列出真实终端逐项清单（Alacritty halfblocks / tmux passthrough / Kitty 原生协议 / 无协议降级链），M11-6 条目引用该清单——使 deferred 项可在任意真实终端 10 分钟补验。
- **M31-4 ACCEPTANCE M0–M13 复选框化**：普通 bullet 转 `- [ ]` 复选框（零语义、机械转换；REVIEW P2-3 既有建议）；转完后以 grep 核验无残留裸 bullet。
- **M31-5 pdf-visual 护栏实测**：在 rustc ≥ 1.97 环境（CI ubuntu 或 Windows 本机）跑 pdf-visual 语料回归 + `cargo check --features pdf-visual`，记录 exprim 渲染耗时与内存峰值（含 100MB 级输入语料）到 NOTES；本任务只测不改护栏，若超预期则另行登记收紧任务。

**SIMPLIFIED**
- M31-4 一次提交内完成机械转换，不重写条目文字。
- M31-5 实测环境二选一（CI 临时 job 或 Windows 本机），一组数据即结论。

**OUT_OF_SCOPE**
- 不为实测引入新语料生成工具；护栏数值调整不在本任务范围。

#### M32 — 远端健壮性与会话扩展（2026-11-20 增补；来源：评估报告 P2 蒸馏，用户确认补登）

**硬约束**：断线重连不得产生半成品（M20-3 口径维持：显式取消清理）；重连失败后 TUI 状态与操作前一致；会话文件损坏静默降级（M25-1 口径维持）。

**MUST**
- **M32-1 SFTP 连接健康检查与自动重连**：远端操作（list/read/write）失败且错误分类为连接类（M19-1 分类复用）时，标记连接断开；同会话后续操作自动重连一次，成功则重载当前远端目录继续，再失败给可读提示（含重连失败原因）；重连过程不阻塞事件循环（后台线程，复用 M19-3b 异步模型）。
- **M32-2 大文件传输断点续传**：M20-3 跨 VFS 上传/下载因连接类失败中断时保留传输现场 `<target>.part`（本地临时目录）；自动重连（M32-1 机制）成功后重写目标并移除 `.part`；显式取消（`x`）不产生半成品（M20-3 口径）；撤销语义不变（入撤销栈为成品）。**SIMPLIFIED 修订（2026-11-20 实现期）**：会话 write/read 无偏移参数——重连后整文件重写，`.part` 为诊断/重试现场而非偏移续传；跨进程断电恢复不在范围。
- **M32-3 会话持久化范围扩展**：session.toml 保存/恢复 `Location::Archive { host, inner }` 与 `Location::Remote { remote, path }`；启动恢复时归档 host 存在即直接进入，远端尝试重连（失败降级为跳过该 tab + 状态栏可读提示，不 panic）；物理 tab 恢复行为不回归。
- **M32-4 M32 文档收尾**：help/README 补重连与续传行为说明；ACCEPTANCE §32 勾选后批次关闭。

**SIMPLIFIED**
- 重连后整文件重写（会话接口无偏移参数——偏移续传需 RemoteFs 增接口，列入后续）；不保证跨进程断电恢复（会话级现场）。
- 重连为操作触发式（下次操作时重连一次），不做后台保活心跳。
- 结果虚拟目录（`:find`/`:grep`）与树视图不持久化（只恢复 base 目录）。

**OUT_OF_SCOPE**
- 分块并行传输、rsync 协议级续传。
- 远端目录树缓存的离线浏览。

#### M33 — 键位模式分层扩展（2026-11-20 增补；来源：评估报告 P2 蒸馏，用户确认补登；README"仅 [normal] 可配"限制的补齐）

**硬约束**：分层模型与 `[normal]` 同构（prepend/append/replace）；未配置的模式必须零行为变化（回退内建默认）；序列超时沿用全局 `[keymap] seq_timeout_ms`。

**MUST**
- **M33-1 三层 TOML 解析与合并**：`[visual]` / `[view]` / `[command]` 三节支持 `prepend_keymap` / `append_keymap` / `keymap`（replace），解析与合并复用 `[normal]` 既有机制（GAP-1 代码路径）；缺省节为空。
- **M33-2 模式化消费接线**：Visual / View / Command-line 模式的 Resolver 挂接对应层；`on` → `run` 语义与 `[normal]` 一致（动作名白名单按模式校验——不可映射动作给可读错误）；未配置模式行为与现状完全一致。
- **M33-3 M33 文档收尾**：help / README 键位段与 config.toml 示例补三层用法；ACCEPTANCE §33 勾选后批次关闭。

**SIMPLIFIED**
- Command-line 模式可映射集合较小（历史/补全/Esc 类动作），白名单实现时定并写入 help。
- 不做 per-mode 独立序列超时（沿用全局配置）；不做模式间绑定继承（visual 不自动继承 normal 绑定）。

**OUT_OF_SCOPE**
- 每模式独立 seq 超时、绑定继承规则、用户自定义 Action（全局 OUT_OF_SCOPE 既有）。

#### M34 — 主题、预览统一与文档（2026-11-21 增补；来源：DeepSeek 讨论蒸馏·用户实测反馈，用户确认登记；裁决见 NOTES 2026-11-21）

**硬约束**：预览渲染同源红线不变（TUI 预览与 pick 共用 `render_preview` / `ImageEngine`，M8-8 / AUDIT-3）；高亮组映射走数据（opaline token / TOML），不为特定主题写死代码分支；二进制预览信息面板**不执行文件内容、不 spawn 子进程**（`--version` 探测已裁剪）；主题默认值变更只影响未显式配置 `[ui] theme` 的安装。

**MUST**
- **M34-1 默认主题 gruvbox**：`[ui] theme` 缺省值 None → `gruvbox-dark`（opaline 内置；fresh install 视觉等价 vifm gruvbox，显式配置不受影响）。核查 M27-2 vifm 高亮组（TopLine/TabLine/TopLineSel/TabLineSel/Border/CurrLine/OtherLine/StatusLine/Selected）在激活主题下的映射——缺 token 的组按 gruvbox 色板补映射或明确回退；验证 `[ui] theme = "dracula"` 与 `:theme dracula` 生效；M27-2 的 16 色 vifm 回退保留为无主题兜底，不删除。
- **M34-2 snowwhite 内置主题移植**：从 vifm-colors 仓库 `snowwhite.vifm`（约 32 行高亮组）一次性提取颜色映射 opaline token schema，生成 rvifm 捆绑 TOML（include_str! 或等价机制，经 AUDIT-13 activate 链路可发现）；`[ui] theme = "snowwhite"` / `:theme snowwhite` 可选。
- **M34-3 右 pane `/` 搜索**：解除 M14"搜索仅左 pane"SIMPLIFIED——`/` 按 `tab.focus` 分派，焦点在右 pane 时对右 pane 目录列表执行搜索（匹配高亮 + 实时跳转 + 计数 + n/N + Esc 清理，与左 pane M15 FIX-1 语义一致）；后续 FIX-7 统一左右 pane 的普通模式键位分派。
- **M34-4 对侧预览统一（用户裁决方案 A）**：`preview_path()` 焦点感知修复——预览目标 = 当前焦点 pane 光标文件（与其自身文档"活动 pane 光标文件"一致；含归档/远端 Location 语义）。:view（M13-9 交互查看器）与 frecency Pane（M23-6）统一为同一"焦点 pane 交互 + 对侧 pane 预览"模型——预览渲染在非焦点 pane（焦点在左预览在右，与现状兼容；焦点在右预览渲染到左 pane）；无预览模式时右 pane 保持第二目录列表默认；两处共用同一"对侧预览"定位/渲染路径（消除两套预览逻辑），Tab 切回焦点语义不变。
- **M34-5 frecency Pane 视觉与输入回显**：搜索模式实时回显当前 query（底部状态栏，键入即时更新、清空同步）；结果行渲染 devicons 图标 + 全路径（图标链路与文件列表/预览共用，无 Nerd Font 降级同 M9-5；`[目录]/[文件]` 文本标记移除，`✦keyword` 标记保留）；顶部标题文案 `Frecency - 高频目录/文件搜索`。
- **M34-6 `.jar` 归档识别**：`is_archive_file` 增加 `.jar`（复用 M7-2 ZipFs zip 后端）；浏览/预览/搜索链路自动生效；roundtrip 与损坏归档测试同 M26-3 模式。
- **M34-7 二进制/不可读预览信息面板**：NUL 二进制、非 UTF-8、读取失败统一渲染结构化信息面板——文件大小、修改时间、类型推断（扩展名 + 魔数嗅探），替代现有 lossy 乱码渲染与单一错误行；不执行文件（硬约束）；TUI 预览与 pick 预览同源。
- **M34-8 docs/GUIDE.md 用户手册**：快速上手（安装 → 首次浏览/文件操作/撤销 → 归档 → frecency 跳转）+ 键位/命令速查表；分节参考 ranger(1) 结构（浏览/文件操作/选择/搜索/归档/跳转/配置），每节最小示例；README 不扩写；GUIDE（仓库侧手册）与 help.txt（TUI 内速查）分工；内容以实现现状为准，不描写未实现功能。
- **M34-9 图片/PDF 预览尺寸适配（2026-11-21 用户实测后追加）**：ImageEngine 图像与 PDF 视觉页（AUDIT-2 / M27-3 链路）渲染尺寸语义——原始尺寸不大于预览窗格时按实际尺寸**不放大、窗格内居中**；超过窗格时**按宽度缩放至预览窗格宽度**，高度超出部分**显示顶部不滚动**（与文本预览"前 N 行"语义一致；M45 裁决去除旧"查看器内可滚动"措辞，与 SIMPLIFIED 统一）；实现基线 ratatui-image `Resize::Fit`（天然不放大，`Fill` 会放大不使用）；pick 预览同源适用。
- **M34-10 M34 文档收尾**：help.txt（右 pane 搜索语义、主题列表）、README（默认主题、jar 支持）与 ACCEPTANCE §34 逐条同步；批次勾选完成后关闭。

**SIMPLIFIED**
- M34-1：opaline 缺 token 的组允许整组回退 16 色兜底（不逐组造 token）；不新增主题管理界面（沿用 `:theme` + 配置）。
- M34-2：颜色映射为一次性手工移植；snowwhite 为 rvifm 捆绑而非回传 opaline。
- M34-4：只统一"预览目标与放置"，不合并 :view 与 frecency 的全部交互细节（M17 查看器能力维持现状）。
- M34-5：query 回显仅搜索模式（Normal 模式底部提示维持现状）。
- M34-7：类型推断做到"目录/文本/二进制/归档/已知扩展名"粒度，不追求完整 MIME 数据库。
- M34-9：普通预览窗格不提供滚动（超出高度显示顶部，同文本预览语义）；fit-width 仅在图像大于窗格时生效，小于窗格绝不放大。

**OUT_OF_SCOPE**
- `.vifm` 配色文件解析器（一次性提取移植替代；与 AGENTS §5.6"不实现 vifmrc 注入"一致）。
- 可执行文件 `--version` 子进程探测（用户裁决裁剪：预览即执行未知二进制有安全风险）。
- `.war` / `.apk` 等其它 zip 衍生格式的归档识别（仅 `.jar`）。
- 主题热重载（文件监视自动刷新）。

#### M25 — 会话持久化、marks、归档创建与 git 集成（2026-11-19 增补；来源：用户批次需求讨论稿蒸馏）

**硬约束**：marks 由 frecency 模块实现，数据持久化在 frecency 的 redb 存储中（与 `keyword` bookmark 共用），带频率记录，不设独立 marks 存储/模块；归档创建仅纯 Rust 编码器（zip / tar / tar.gz），`.tar.xz` / `.tar.bz2` / `.tar.zst` 保持只读（**M26-4 起改为外部 CLI 降级，见 §26**）；git 集成零编译期依赖——`git` CLI 子进程实现，不引入 git2/gitoxide（M23-12 评估路线）；会话/校验文件损坏静默降级不 panic；所有新键位经 keymap.rs Action 驱动。

**MUST**
- **M25-1 会话持久化**：TUI 退出（既有退出清理点）保存会话到配置目录 `session.toml`——tabs（物理 Location + cursor + on_parent_row + focus）+ active tab 索引；启动恢复（仅物理目录 tab；非物理 Location 的 tab 丢弃）；文件缺失/损坏/空 → 静默新会话；`[ui] session_restore` 默认开（false = 不读不写）。
- **M25-2 marks（frecency 实现）**：`m<char>` 把当前光标条目（目录或文件；`..` 行 = 当前目录）以 keyword = `<char>` 写入 frecency redb（与 bookmark 共用 `EntryRecord.keyword`），复用已有访问频率评分（keyword 元数据本身不加分）；`'<char>` 跳转复用 NAV-1 quickjump 链路——按该 keyword 的 frecency 评分选最高条目，目录 cd（navigate_to 入历史）、文件父目录定位光标（M8-12 文件语义）；未命中提示不静默；合法字符 = `[a-z][A-Z][0-9]`（vifm marks 口径）。
  - **路径 keyword 单槽（2026-12-18 用户确认）**：设置 `dir`/`file` 条目的非空 keyword 时，先为同 keyword 的其它 `dir`/`file` 条目追加空 keyword 事件清除旧标记（保留分数与历史，对齐 vifm 单槽 mark 习惯）；`cmd` topic 的命令书签独立不受影响；`m<char>` / `:bmark` 均遵循（TUI `:keyword` 已移除，CLI `record --keyword` 仍遵循）。
  - **keyword 长度分工（2026-11-19 用户确认）**：**单字符** keyword 用于 `'<char>` 两键导航（marks 语义）；**多字符** keyword 用于 `o` / `:j` / `:J` 交互选择器搜索时的**高优先级匹配**——输入多字符 keyword（如 `rvifm`）时，该 keyword 命中的条目排在候选列表前面，Enter 后在当前 pane 跳转到对应路径或文件（`:j` 仅目录、`:J` 仅文件）。两种长度共用同一份 `EntryRecord.keyword` 数据与 frecency 评分，不建第二套索引。
  - **命令视图**：`:bmark <tag>`（单 tag，tag 限字母数字）与 `m<char>` 相同地作用于焦点物理视图：`..` 行 = 当前目录，否则记录光标指向的目录或文件（分别写 `dir`/`file` topic）；多 tag 参数报错。`:bmarks [tag...]` 列出（无参全部）、`:bmgo <tag>...` 按 tag 顺序取首个命中的最高分条目跳转、`:delbmarks [tag...]` 清除（空 keyword 事件保留累积分数），`! <path...>` 按路径清除（路径参数展开 `~`、相对焦点 pane 解析、词法归一化并统一 `/`）；这些路径书签命令只处理 `dir`/`file`，忽略 `cmd` topic 命令书签（由 `:cmdmark` 独立管理）。TUI `:keyword <chars>` 已于 2026-12-19（UX-FIX-1219）移除；当前目录/条目书签统一由 `:bmark`（`..` 行=当前目录）设置，`rvifm record --topic dir --keyword <kw>` 仍为 CLI 写入入口。marks/bookmark 统一持久化于 frecency redb，不设独立数据文件。
- **M25-3 归档创建**：`:archive [zip|tar|tar.gz] <名>` 将标记集合（tags；空 = 光标条目）打包为当前目录下 `<名>`；纯 Rust 写端（zip crate / tar + flate2 rust backend）；目标同名已存在报错不覆盖；入撤销栈（Create，`u` 可逆）；`.tar.xz` / `.tar.bz2` / `.tar.zst` 创建请求可读提示不支持（只读边界；**M26-4 起该三类格式改为外部 CLI 降级路径，见 §26**）。
- **M25-4 归档对话框与校验文件**：`:archive` 无参 → 交互对话框（名称输入预填光标条目名；j/k/空格切换格式与校验；Enter 执行 Esc 取消）；归档完成后生成校验文件，默认 md5（`<名>.md5`，md5sum 兼容行格式），可选 sha256 / none（命令参数 + 配置 `[archive] checksum = "md5"`）；md5/sha2 纯 Rust crate。
- **M25-5 git 状态列（异步）**：目录加载时探测仓库根（逐级 .git）；`git --no-optional-locks status --porcelain -z --untracked-files=normal -- <当前目录>/` 子进程查询（pathspec 限定当前目录；不加锁不写 index）；**后台线程异步执行、UI 不等待**——列表先渲染，状态列就绪后填充（gitui 同款体感策略）；per-目录缓存，导航与 watcher 事件触发刷新；文件列表追加状态字符列（M/A/D/R/?? 等，着色；非仓库或开关关闭时隐藏）；`[ui] git_column` 默认开。
- **M25-6 git 状态栏与 gi 快捷键**：状态栏显示分支名 + diff 摘要（porcelain `-b` / `git diff --shortstat`）——**per-仓库缓存 + 异步刷新**（同 M25-5 线程模式，非每键重算）；`gi`（Action::GitUi）按优先级探测 PATH：gitui → ziggity → lazygit，首个命中挂起 TUI 启动（M18-4/M23-11 分流复用）；全部未命中可读报错；`:gitui` 命令同语义。
- **M25-7 frecency 通用化评估**（评估任务，不实现）：评估命令历史/路径补全迁移到 frecency 记录评分体系——记录与评分查询方法泛化（EntryKind 扩展命令类事件、命令书签 = keyword 事件泛化、补全候选 = 目录数据 + 当前路径邻近加权）的可行性、schema 影响、迁移成本；结论与边界入 NOTES；若可行给出下一批次任务建议。

**SIMPLIFIED**

- M25-1：会话文件不存归档/远端视图、不存 marks；无备份/迁移机制。
- M25-2：marks 持久化在 frecency redb（与 bookmark 同源），不设 session.toml 存储；合法字符不含符号；每条记录仅保存一个 keyword（`:bmark` 仅接受单 tag，多 tag 请求拒绝）。
- M25-3：目录递归打包，软链接按链接本身收录；打包条目数/总大小无上限护栏（用户显式发起）。
- M25-5：状态映射仅对当前目录直接子项；异步结果未就绪时状态列暂空（不阻塞列表渲染）；超大仓库进一步提速建议用户侧开启 `core.fsmonitor` + `core.untrackedCache`（README 提示，rvifm 不代改配置）。
- M25-6：diff 摘要仅工作区（staged 不分列）；gitui/ziggity/lazygit 为外部工具，用户自行安装。

#### M22 — SFTP 安全与远端体验补全（2026-11-17 增补）

**硬约束**：known_hosts 校验为安全默认——指纹变更**拒绝连接**并给出可读错误，跳过校验必须是用户显式配置（`[remotes.toml] known_hosts = false`）；口令**不得**写入任何配置/日志；远端文件打开走临时副本（FUSE 仍 OUT_OF_SCOPE），临时副本不进撤销栈；远端 `:find`/`:grep` 无 gitignore 语义（不读远端 ignore 文件），须有单文件大小与总量上限防大文件拖垮。

**MUST**
- **M22-1 `:cd` 相对路径锚定**：相对路径（`..`/`./x`/`sub`）相对**当前 tab 目录**解析，不相对进程 CWD；解析成功后 `Location::Physical` 恒为绝对路径（归一化）。失败（目录不存在）不改位置。
- **M22-2 known_hosts 校验**：SFTP 连接时读取 `~/.ssh/known_hosts`（OpenSSH 格式：明文 hostname 与 `|1|` hashed 两种；`@revoked`/`@cert-authority` 等标记行跳过不解析）。首连（无记录）：接受并**追加写入** known_hosts（含端口非 22 的 `[host]:port` 形式）；已记录：指纹比对，**变更即拒连**，错误含新旧指纹与处理指引；`known_hosts = false` 时跳过全部校验（用户显式配置）。known_hosts 文件权限保持 0600（存在则不改写权限）。
- **M22-3 SFTP 口令认证**：密钥探测/认证失败后回退口令认证；口令经 TUI AskPass 模式（M12-3 通道）输入，masked 渲染，不落盘不进配置；认证失败可读错误，取消干净中止（TUI 状态不变）。
- **M22-4 远端 `:mk` 与提示修正**：远端视图 `:mk <名>` = `create_dir` + 进入该目录（已存在/失败报错不进入）；远端白名单加 `mk`；未接命令的拒绝提示去掉过时的"在 M20 接入"表述，改为"远端不支持: {cmd}"。
- **M22-7 README 补齐**：里程碑表补 M12–M21 行（状态与 PLAN 一致）；状态行核对。

**SIMPLIFIED**
- **M22-5 远端 `:find`/`:grep`**：远端视图下递归遍历当前远端子树（RemoteFs list，条目上限复用 1 万）；`:find` 文件名子串匹配、`:grep` 逐行 regex（read 字节 → UTF-8 lossy）；单文件 read 上限 1 MiB（超限跳过）；结果复用既有 results 虚拟目录与定位链路；无 ignore 语义（硬约束）。
- **M22-6 远端文件打开**：RemoteFs read → 临时副本（系统临时目录，`rvifm-open-` 前缀 + 随机后缀）→ system opener；副本保留至进程退出统一清理（Windows opener 可能锁定文件，不做即时删除）；只读用途，不入撤销栈；下载失败可读错误。

**OUT_OF_SCOPE**
- `cd -` 前目录跳转（histprev/:history 已覆盖）；known_hosts 的 `@cert-authority` 证书校验；SFTP 主机口令改存配置；远端流式/断点打开大文件；远端自动刷新（M21-F5 同界）。

#### M23 — Frecency 对齐增强与 Pane 模式（2026-11-17 增补；来源：DeepSeek 分享讨论蒸馏）

**硬约束**：不动已对齐的评分核心（events+snapshot+meta 三表、write-time 记录 + read-time 重放、dir/file 独立时钟、EMS 数学形式）；`pick` 保持纯只读；`c`/`v`/`e` 仅在 Frecency 模式下重映射，退出后恢复原语义（`v` 不得侵入 Visual、`e` 不与其他绑定冲突）；keyword 事件仍是元数据事件（不推进时钟、不加分）；容量清理永不删除带 keyword 的条目；IGNORE_PATTERNS 在 record 入口静默跳过（不追加事件）；Frecency 模式不新建独立预览渲染路径（复用既有 `:view` / PreviewRenderer 路径）。

**MUST**
- **M23-1 多词搜索与匹配分级**：`o`/`pick` 筛选升级——`MatchGrade`（Keyword > LastSegment > Substring）分级排序（grade 升序、score 降序）；多词查询 `split_whitespace`：ordered（按序命中路径）与 any-order（全词命中）两种模式；无命中降级现状子串过滤。
- **M23-2 keyword unbook 保留历史**：取消书签（`:delbmarks` / CLI 空 keyword）只移除 keyword 元数据，**保留累积分数与历史**（现状核对：若已满足则登记验证）。
- **M23-3 容量清理与书签保护**：record 写事务/compaction 时检查 per-topic `max_entries`（默认 1500）；超限删除最低分的**未书签**条目至 90%；带 keyword 条目永不删除。
- **M23-4 IGNORE_PATTERNS**：record 入口 glob 匹配配置模式（如 `*/.git`、`*/node_modules/*`），命中静默跳过不追加事件；模式列表来自 TOML 配置（复用既有 glob 匹配能力，不引新 crate）。
- **M23-5 per-topic LAMBDA / MAX_ENTRIES 配置**：`[frecency]` TOML 段按 topic（dir/file/unified）各自配置 `lambda` 与 `max_entries`；默认值 unified 0.005、dir/file 0.01（与参考项目一致）；旧配置缺省兼容。
- **M23-6 Frecency Pane 模式**：`o` 让**焦点 pane** 进入 Frecency 内嵌搜索（非浮层），对侧 pane 保持可见；结果光标移动时对侧自动预览当前条目（目录浅层 tree、图片、Office/PDF、文本）；FIX-8 起复用 `:view` 的按路径渲染链（ImageEngine、语法高亮与信息面板），不再使用纯文本摘要预览；Esc 逐级退出（Search → Normal → Directory）。
- **M23-7 `c`/`v`/`e` 模式内重映射**：`c` 复制选中路径到剪贴板（状态栏 `copied <path>`，不退出）；`v` 对侧进入 View 全文模式并聚焦（j/k/gg/G、`/` 搜索、n/N；Tab 切回 Frecency 搜索区）；`e` `$EDITOR` 打开选中文件并退出 Frecency（不自动跳转）；View 超大文件上限 10 万行（超出提示"文件过大，仅显示前 N 行"）。

**SIMPLIFIED**
- **M23-8 选择器内删除 + 撤销**：`o` 结果项 `d` 删除条目 → redb `trash` 表，`u` 可撤销移回；设合理上限（如 200 条）；实现超 3 轮不过验收即 deferred（讨论稿标注中优先级）。

**OUT_OF_SCOPE**
- SQL/SQLite 技巧与 bash 实现（以 redb + Rust 内存排序等价表达）；修改 EMS 数学形式；keyword 事件推进时钟或加分；删除带 keyword 条目；`d` 物理删除文件（仅删除 frecency 条目记录）。

**MUST（2026-11-18 追加与调整）**
- **M23-9 远端文件跟踪上传**：远端文件经临时副本打开后，监听副本修改（notify）；修改**停止**（防抖 2s）→ 自动上传回服务器（RemoteFs write）；上传失败状态栏可读提示（下次修改自然重试）；多次修改多次上传；退出清理逻辑不变（M22-6）。
- **M23-10 y 复制序列与 e 编辑器（Normal 模式；目录/文件通用；多选）**：`yn` 复制名称（单选=光标条目；多选=标记/可视选择全部，换行连接）；`yf` 复制全路径（多选语义同）；`yc` 复制内容（文件=文本内容；目录=目录内条目名清单，每行一个）；`e` = `$EDITOR` 打开当前光标**文件**（目录提示"目录不支持编辑"）；剪贴板写入机制实现时定（OSC52 零依赖优先），状态栏 `copied <目标>` 反馈。
- **M23-11 自定义命令快捷键与内置变量（vifm 风格）**：TOML 键位可绑定到**外部命令模板**，模板支持内置变量（vifm 对齐：`%d` 焦点 pane 目录、`%f` 光标文件名、`%F` 光标完整路径、`%D` 对侧 pane 目录；其余参考其它 FM 调研取用）；示例配置 `,g` 打开 lazygit——**判定优先级**：焦点 pane 为 git 仓库（存在 .git）→ 在该目录打开；否则当前高亮条目目录在仓库内 → 打开；否则提示"不是 git 仓库"；外部命令执行复用 `[ui] terminal_in_new_window` 分流。
- **M23-7（修订 2026-11-18）Frecency Pane 键位与 Normal 一致**：除 `l`/`Enter`（跳转选定）外，其余键与 Normal 模式一致——**作用于光标所在的结果条目**（y*/e/w/view_mode 等照常可用）；原计划的 `c`/`v` 模式内重映射**移除**（c/v 恢复 Normal 语义：c=rename 前缀、v=Visual）；Esc 三级退出（Search → Normal → Directory）不变。

**SIMPLIFIED（2026-11-18 追加）**
- **M23-12 git 集成评估（研究型）**：调研 Rust 可用 git 模块（git2/libgit2、gitoxide）与其它 FM/工具的 git 集成点（状态装饰、分支显示、gitscape 等）；可行性决策与功能清单写入 NOTES——可行再立项，本轮只评估不实现。

#### M18 — 排序系统与终端集成（2026-11-15 增补；vifm 排序对齐）

**硬约束**：`s` 保持 shell 入口；`S` 为排序唯一入口（对话框内字母直接触发，无快速排序前缀）；空格=切换活动窗格（vifm 语义，与 Tab 并存），仅对话框内用于升降切换；排序快捷键成对（小写升/大写降）；多字段仅经 :sort 参数，无 TUI 字段栈。

**MUST**
- `S` 排序对话框：列出字段（name/mtime/size/ext）与当前排序状态；对话框内 n/N/m/M/s/S/e/E 直接应用并关闭（小写升、大写降）；j/k 浏览、空格切换高亮字段升降（不立即应用）、回车应用；Esc 取消。应用后列表立即重排，光标保持在同一文件。
- `:sort <字段列表>`：逗号分隔，字段后可跟 asc/desc（如 `:sort name,size desc`）；解析失败可读错误；无多字段 TUI 栈。
- `s`：当前 pane 启动 $SHELL，退出后 raw mode/alternate screen 恢复、光标滚动不变；失败可读提示。
- `:!<cmd>`：执行外部命令；`[ui] terminal_in_new_window`（默认 true）：true 时 $TMUX/$STY 检测新窗口执行否则当前 pane，false 始终当前 pane；同时作用于 `s` 与 `:!`。
- Space：Normal 模式切换活动窗格（vifm 语义，与 Tab 等效）。

**SIMPLIFIED**：排序状态为单字段（tab 持有）；重排仅当前条目集（跟随刷新恢复 tab 排序）；新窗口执行先支持 tmux。

**OUT_OF_SCOPE**：多字段 TUI 栈；排序持久化到配置。

#### M19 — SFTP 远端 VFS：浏览与配置（2026-11-15 增补）

**MUST**
- RemoteFs trait（协议无关）：list/read/metadata；错误分类：连接失败/认证失败/路径不存在/权限不足/超时；预留 write/remove/rename/create_dir 签名（M19 返回未实现）。
- `Location::Remote { remote, path }`：导航 j/k/l/h 与 Physical 一致；h 在远端根返回进入前本地目录；面包屑 `remote:/path`。
- 选型 spike（examples/sftp_spike.rs，dev-dependencies）：候选 russh+justsftp / remotefs-rs；对 127.0.0.1 SSH 完成根目录 list；记录编译/依赖体积/认证/异步模型/集成难度与写操作支持；结论入 NOTES 后**暂停等确认**再集成。
- 正式后端（按 NOTES 锁定方案）：密钥认证为主、密码可选增强；超时与错误映射；网络 IO 不阻塞事件循环；M19 仅 list/read/metadata。
- 浏览与配置：`~/.ssh/config` Host 别名 + `~/.config/rvifm/remotes.toml`（优先级最高，可覆盖同名 Host，protocol/host/port/user/key/root）；`:remote <name>` 进入远端根；`:remote` 列出全部；连接/认证/超时可读提示。

**SIMPLIFIED**：远端排序与列表内 `/` 搜索复用本地实现（entries 基）；`:find`/`:grep` 不作用远端（ignore 遍历仅本地 fs，远端递归搜索为后续增强）；远端归档不进入虚拟目录；预览经 RemoteFs read 的文本/图片按本地同链路（SFTP read 供数据）。

**OUT_OF_SCOPE**：写操作（M20）；远端递归搜索；密码交互式认证（可选增强）。

#### M20 — SFTP 远端 VFS：写操作与本地体验对齐（2026-11-15 增补；依赖 M19 验收）

**MUST**
- RemoteFs write/remove/rename/create_dir 实现；远端写操作进入既有撤销栈（`UndoableOp::Remote` 变体：remote 名/路径/类型）；dd/yy/p/P/重命名/:mkdir 与本地同键同语义；失败可读错误。
- 不可逆边界：覆盖远端已存在文件、删除非空目录弹确认（文案同本地场景）；远端删除走可恢复路径（后端支持临时目录）否则显式提示"远端删除不可撤销"并在撤销栈标记不可逆；取消后状态不变。
- 跨 VFS 复制/移动：本地 yy → 远端 p/P 及反向；同进度提示与撤销语义；大文件传输显示状态/进度且不阻塞 UI 输入；失败清理半成品。
- 验收边界：上传→列表→重命名→删除→撤销删除全链路可重复；断网写操作可读错误、不留半成品。

**SIMPLIFIED**：进度先做"传输中"状态行，细粒度进度条后续；可恢复删除依赖后端能力探测。

**OUT_OF_SCOPE**：SFTP 之外的协议（scp/rsync/ftp）；并发多远端连接池。

#### M16 — 导航增强批次（2026-11-15 增补；marks 替代方案 + vifm history 对齐）

**背景**：用户实测提出"两键直达"诉求（`'d` 对比 `o d <Enter>` 少一次确认，高频跳转可感知）。M16 当时结论为 **marks 不回归**，以 frecency 快速映射层补齐体验差异；history 对齐 vifm 的"菜单 + 可映射命令"机制（非单键跳转）。**2026-11-19 用户指令反转**：marks 定案由 frecency 实现并持久化（M25-2），与 bookmark 统一，原结论仅作历史背景。决策与调研结论见 NOTES 2026-11-15 / 2026-11-19 条目。

**MUST**

- **NAV-1 frecency 快速映射层**：
  - Normal 模式 `'` + 单字符：直接跳到 frecency 中该 keyword 的最高排名条目（重放评分 + 读时 aging）；选定目录即 cd（等价 `:cd`，history 入栈，跳转即真实导航，走既有 record 链）。
  - 缺省语义 `'d` 即查 `keyword == "d"`；配置 `~/.config/rvifm/` TOML `[quickjump]` 提供 char→keyword 可选别名（如 `d = "dl"`，配置不存路径）。
  - keyword 设置入口（补 M8 缺口）：append-only keyword 事件（replay 时应用到条目）；`rvifm record --keyword <chars> <path>` 与 TUI `m<char>`/`:bmark` 同链产生（TUI `:keyword` 已于 UX-FIX-1219 移除，CLI `record --keyword` 保留）。
  - `'` 未配置且无命中：状态栏提示（如"无 keyword d 的条目（m<char> / :bmark 设置）"），不静默失败。
- **NAV-3 `:histprev` / `:histnext`**：
  - `Tab.history`（左 pane）与 `Pane.history`（右 pane）均为 back/forward 游标结构；新导航（enter/return/`:cd` 等）按焦点 pane 截断 forward（FIX-1222）。
  - `:histprev` 后退、`:histnext` 前进，作用于当前 tab **焦点 pane** 的视图历史；边界（无后退/前进）给提示；左右 pane 历史互不污染。
  - **不设默认键位**；help 与 GUIDE/keymap 示例仅推荐可用的 `C-o = histprev`（`C-i` 与 Tab 同键码 0x09，终端层不可区分、不能作为独立绑定）；未显式绑定的 `Ctrl+字母` 不得落入普通动作（见 UX-FIX-1222 §5）。
  - 跨 tab 独立：tab A 的后退/前进不影响 tab B；`:tabnew` 克隆视图时两 pane 历史重置为各自当前落点。
- **NAV-2 `:history` 菜单**：
  - `:history` / `:his` 弹出当前 tab 焦点 pane 的目录历史菜单（back 栈）。
  - 菜单内 j/k 移动、Enter/l 导航到选中目录、dd 移除该条记录（纯内存操作，不触碰 frecency 存储）。
  - 按 tab 且按 pane 独立（切 tab/焦点后菜单内容对应当前焦点 pane）；Esc/q 关闭，列表与光标状态不变。
- **NAV-4 `o` 选择器"近期"视角**：
  - JumpKind::Recent：按最后访问时间倒序（last_visit desc）；数据 = frecency replay + 当前会话内存评分合并（会话内跳转即时可见）。
  - 复用 JumpSelect 覆盖层交互（模糊筛选/j/k/Enter/Esc）；Enter 语义与 `o` 一致；选择器只读红线不变。

**SIMPLIFIED**

- NAV-1：`'` 仅支持单字符第二键（f/F 通配序列模式）；多字符 keyword 不进快速层（仍可经 `o` 检索）；跳转目标支持 dir 与 file（目录 cd、文件父目录定位光标）。
- NAV-3：历史只含目录导航（不含命令行/搜索历史）；历史不持久化（会话内存态）。
- NAV-2：菜单只做目录历史（不做 vifm 的 c[md]/s[earch] 变体）；dd 移除仅会话内有效。
- NAV-4：视角入口命令名实现时定（写 NOTES）；条目量级与 `o` 一致（内存重放）。

**OUT_OF_SCOPE**

- M16 阶段不实现 marks；2026-11-19 用户指令反转后定案由 frecency 实现并持久化（M25-2，见 §25），此处不再作为永久边界。
- 命令行历史 / 搜索历史菜单（`:history` 的 c/s 变体）。
- Ctrl-O / Ctrl-I 默认绑定（不设默认；Ctrl-O 可经 keymap 显式映射为 histprev 等，Ctrl-I 与 Tab 同键码冲突无法独立绑定；未显式绑定的 Ctrl+字母不触发普通动作，见 UX-FIX-1222 §5）。
- 目录历史持久化到磁盘。

#### M15 — 用户实测反馈批次（2026-11-15 增补；基线 0.5.0，缺陷修复×4 + 新增×4）

**缺陷修复（MUST）**

- **FIX-1 搜索高亮与实时索引**：`/` 搜索为"高亮 + 跳转"语义（vifm hlsearch 模型）——列表完整保留（与 `=` 过滤的"隐藏非匹配项"明确区分）；输入期间所有匹配子串实时高亮（样式与光标行反显可区分），光标实时跳到第一个匹配项；状态栏显示"当前匹配序号/总匹配数"（如 `3/12`，无匹配 `0/0` 并提示）；`n/N` 在匹配项间循环且索引同步；清空/取消后高亮与计数消失，光标位置合理。
- **FIX-2 yy/p 复制链路**：修复 yank 缓冲区与 PutCopy 动作之间的断链——`yy` 后 `p` 在焦点 pane 所在目录执行**复制**（不是移动）；成功后状态栏提示（如 `Copied 1 item to <path>`）；失败（权限、目标同名、跨设备等）状态栏可读错误，不 panic、不留半成品；复制入撤销栈，`u` 可逆（M2-4b 的 Create 语义：undo = 删除副本）。
- **FIX-3 归档浏览回归**：`.zip` / `.tar` / `.tar.gz` 光标 `l`/`Enter` 进入只读虚拟目录（M7 规格不变，此为 0.4.x 回归修复）；归档内 `j/k/h/l` 正常；归档根 `h`/`..` 返回归档文件所在物理目录；状态栏/面包屑显示 `host:/inner/path`；归档内删除/重命名/移动入口禁用或明确提示"归档内只读"；损坏/加密/空归档可读错误，不 panic、不退出。
- **FIX-4 `o` 选择器居中**：跳转选择器界面在终端内水平垂直居中，尺寸按终端自适应并设上限；打开时背景列表被遮罩/清除，无残影；关闭后恢复原列表渲染，光标与滚动位置不变（80×24 与 160×48 两档验证）。

**新增（MUST）**

- **FEAT-1 鼠标支持**：crossterm 鼠标捕获启用；单击文件行仅移动光标（不触发打开）；对已聚焦行再次单击触发 `l`/`Enter` 对应的打开事件；双击直接触发打开；点击列表区域外不改变光标；**滚轮在列表区每格精确移动光标一行**（边界钳制；终端把单格拆成同向连续事件时批内合并为一步）；鼠标与键盘事件互不干扰；Visual/Command 等模式下行为按 SIMPLIFIED 定义，不 panic。
- **FEAT-2 列表顶部 `..`**：目录列表顶部固定显示 `..` 条目，视觉与普通目录项区分（如置灰/特殊图标）；光标在 `..` 上 `l`/`Enter` 跳上级目录；文件系统根目录 `..` 置灰或隐藏；归档根目录 `..` 行为与 `h` 一致：返回归档文件所在物理目录。
- **FEAT-3 文件详情与右键菜单**：Ctrl-G 显示当前选中项详情（路径、大小、权限、修改时间、类型；归档内成员显示 `host:/inner/path`；右键菜单 Info 同源）。`:file [arg]` 自 UX-FIX-1218 起对齐 vifm 为文件关联程序菜单（系统默认 + `[open]`/`[opener]` 命中规则，j/k/Enter 执行、Esc 关闭，`arg` 匹配名称/描述首部直接执行；详 SPEC UX-FIX-1218）。鼠标右键点击文件项（左右栏一致）：先聚焦该栏与该条目，再在指针位置弹出上下文菜单，至少含 Open、File Info (Ctrl-G)、Copy、Move、Rename、Delete 六项；菜单项选择后执行对应既有动作（复用 exec 链，含撤销语义，源条目取焦点栏）；Copy/Move 完成后焦点切到目标栏，光标定位到目标条目并高亮；`u` 撤销后受影响 tab 的双 pane 立即重读；Esc 或点击菜单外区域关闭；关闭后 TUI 状态正常、无残影。
- **FEAT-4 `:help` 全屏帮助视图**：`:help` 打开独立的全屏帮助视图（对齐 vim/vifm help buffer，替代弹窗覆盖）；`j/k` 滚动、`/` 搜索（`n/N` 跳转）、`q`/`Esc` 关闭返回原列表且光标/滚动不变；帮助视图与目录列表滚动状态独立；内容从内嵌 help 文本（`include_str!`）加载，便于维护。

**SIMPLIFIED**

- FEAT-1：Visual 模式下单击更新光标位置（延伸/收缩选择），再击/双击打开仅在 Normal 模式生效；Command/Search 等输入模式下鼠标事件忽略；鼠标捕获默认开启，配置开关留待后续。
- FEAT-2：`..` 为渲染层虚拟条目，不进入 entries 数据与搜索/过滤/标记集合。
- FEAT-3：右键菜单为内建单级列表菜单（无子菜单）；Rename 复用既有输入行；菜单不含 frecency/主题等非文件动作。
- FEAT-4：帮助 `/` 搜索为大小写不敏感子串匹配（`n/N` 循环定位并高亮匹配，当前匹配更醒目，关闭帮助后不持久化）；帮助内容单文件，不做多章节跳转。

**OUT_OF_SCOPE**

- 鼠标拖拽多选、右键拖拽、点击标签栏切换 tab（键盘 `gt`/`gT` 已覆盖）。
- Vim 式帮助多 buffer / 多标签帮助体系。

#### M14 — 双栏模型与标签栏（2026-11-15 增补；用户实测反馈 + vifm 官方模型）

**背景**：v0.4.0 实测（Linux/CachyOS）发现两处与 vifm 模型不符——①rvifm 右窗格为常驻预览，vifm 默认左右两个 pane 均为**目录列表**（可各自导航），w/:view 才把非活动 pane 切换为预览；②多标签功能已实现但无标签栏 UI，切换无可见反馈。

**MUST**
- 双 pane：左右各自持有独立 `Location`/条目列表/光标/滚动，均可导航（j/k/gg/G/l/h/Enter）；两栏均显示 `..`（根目录隐藏），`Tab` 键切换焦点，导航、键位与命令均作用于焦点 pane。
- `w` / `:view`：右 pane 在“目录列表”与“活动 pane 光标文件的预览视图”之间切换（预览内容跟随活动 pane 光标移动重置）；再按恢复。
- 标签栏 UI：显示每个 tab 的索引与目录名、当前 tab 高亮；`:tabnew`/`gt`/`gT` 切换有可见反馈。
- 每个标签内含完整双 pane 状态；多标签命令语义不变。

**SIMPLIFIED**
- 左右 pane 的普通模式键位及目录/文件命令按焦点 pane 分派，不得因 pane 在右侧而拒绝（包括 `/`、`o`/`:j`/`:J`、Visual/tag、`yy`/`p`/`P`、`:mk` 与归档成员复制）。操作受当前 Location 能力限制（如归档只读、远端能力白名单）时，按该能力边界提示；树视图、选择器、提权等专用交互的显示位置可沿用现有布局，但其路径来源/目标须遵循焦点 pane。
- 右 pane 无独立撤销语义：撤销恢复后双 pane 均刷新。

**OUT_OF_SCOPE**
- 超过两个 pane（vifm issue #1062）。

#### vifm 对齐增强（M13，2026-11-14 增补；依据：vifm 官方文档 + GitHub issues）

**第一批（低成本）**
- f/F/;/,：首字母快速搜索（按文件名首字符正向/反向移动，官方定义环绕列表首尾；;/, 为重复导航）。
- :select / :unselect：按 pattern 批量选择/取消（如 :select *.md），形态对齐官方 [range]select {pattern}；t 单文件切换语义不变（官方 t = select or unselect (tag)）。
- DD：永久删除——跳过应用内暂存，不可逆强提示（官方：like dd but always omits trash）。
- j/k 列表环绕（wrap-around）：光标到列表尾/首后继续移动则环绕（官方 issue #874）。
- Ctrl-G：文件详情对话框（名称/大小/权限/时间/路径等，比状态栏更全）。

**第二批（中成本）**
- cw 批量重命名：多选时生成名单文件并交 $EDITOR 编辑，应用后每文件可 u 逆（官方：cw 多选时 behaves as :rename without arguments；issues #515/#682）。
- :tree 树视图：当前目录为根的树形浏览，与文件系统状态和过滤器联动（官方：automatically kept in sync）。
- 后台作业 + :jobs：重操作（复制/移动）后台执行不阻塞 UI（官方：background command by adding " &"；issues #481 最高呼声/#210/#336）。
- view mode（w / :view）：切换**非活动窗格（右预览窗格）**为当前光标文件的完整内容视图（**非全屏**：保持双栏布局；j/k 在列表移动时视图跟随光标文件重置）；再次 w 或 :view 关闭并恢复摘要预览。用户澄清：vifm 默认 w 映射 :view，显示于对侧窗格、受窗格布局限制、光标保持在列表窗格。
- 暂存区菜单（对齐官方 :lstrash）：列出应用内暂存文件并可逐项恢复（对 u 逆序撤销的补充，纯导航语义）。
- 选择器与上述新命令均不触碰 frecency 时钟（只读红线不变）。

#### TUI 跳转选择器（2026-11-14 增补）

- 合一的 events 表与全局时钟（`global_tick` 序号）**保留**：统一视角 = 全部条目按全局序号 aging（dir + file 混合排名）。
- Normal 模式 `o`：打开**合一跳转选择器**——数据取合一表，统一视角排名；模糊查询实时筛选（分级与 `pick` 一致）；`j/k` 移动、`Enter` 选定、`Esc` 取消。
- `:j`：打开**仅目录**选择器（`topic = dir` 条目，独立 `dir_tick` 排名）；`:J`：**仅文件**选择器（`topic = file` 条目，独立 `file_tick` 排名）。交互与 `o` 一致。
- 选定语义（纯导航，不调系统 opener）：目录条目 → 当前 tab cd 到该目录；文件条目 → 切换到其父目录并光标定位该文件。
- 选择器**纯只读**：不写事件、不推进任何时钟（与 `pick` 同红线）。
- 1000–2000 条记录量级要求在内存中完成重放与排序，不引入 SQL。

#### 并发

- 多终端同时 `record` 是唯一真实并发场景。
- redb 短事务 + 有限重试（例如 3 次、每次退避 10ms）。
- 重试仍失败时降级追加到纯文本 `events.pending`，下次 `pick` / TUI 启动时合并。
- `record` 不得读取 `snapshot` 做评分，避免读-改-写长事务。

#### 模糊匹配与预览

- 优先使用 `skim` 库嵌入；`skim` 自带 bash/fish/zsh 集成脚本，可作为独立程序能力的参考。
- 若 `skim` 库 API 在 3 轮内无法满足验收，降级为 `nucleo` + 自绘列表。
- `pick` 的预览必须通过共享的 `PreviewRenderer`，不得通过 `--preview` 外部命令。

### 4.7 图标与主题

- 图标：`devicons`，默认 Dark，支持 Light；覆盖常见文件类型与特殊文件名（Dockerfile、Makefile 等）。
- 主题：`opaline`，TOML 定义，token 驱动，内置 39 套主题（另含 rvifm 捆绑 snowwhite，M34-2），支持运行时切换、深色/浅色变体、渐变，`zero unsafe`。
- 图标颜色与主题语义色协调；文件列表、预览、归档浏览共用同一套渲染。
- 终端不支持 Nerd Font 或设置 `NO_COLOR` 时，图标降级为纯文本，不 panic。
- 不实现 vifm 风格的图标插件或 `vifmrc` 注入；不嵌入 SVG 或字体文件。
- 主题文件可放在 `~/.config/rvifm/themes/` 下被自动发现。
- 主题数量优先时可替换为 `tui-nuances`（90 套、WCAG AA）；图标层与主题层解耦。

### 4.8 声明式键位

- 动作层：`Action` 枚举承载文件操作语义，例如：

```rust
enum Action {
    MoveCursor(Direction),
    Enter,
    GoParent,
    Yank,
    PutMove,
    PutCopy,
    Delete,
    Rename,
    Mkdir,
    Search,
    Tag,
    Visual,
    // 后续按需扩展
}
```

- 默认键位与 vifm 对齐：
  - `yy` → `Yank`
  - `P` → `PutMove`
  - `p` → `PutCopy`
  - `dd` → `Delete`
- 语义：
  - `yy` 后 `P` 将 yanked 文件移动到目标目录；
  - `yy` 后 `p` 将 yanked 文件复制到目标目录；
  - `dd` 后 `p` 将“删除”的文件移动到目标目录。
- `Yank` / `Delete` 把路径放入 yank 缓冲区，并记录缓冲区类型（copy / cut）；`PutMove` / `PutCopy` 消费缓冲区，实际执行移动还是复制由缓冲区类型决定。`dd` 的 `Delete` 同时把对象放入 cut 缓冲区，因此后续 `p` 按移动处理。
- 键位解析层负责多键序列与模式，不侵入导航/文件操作核心逻辑。
- 模式：Normal / Visual / View / Command-line；模式状态由 `rvifm` 持有。
- 多键序列支持前缀树与超时；超时行为可配置。
- 用户配置 TOML：

```toml
[normal]
prepend_keymap = [
    { on = "P", run = "put_move", desc = "移动 yanked 文件" },
]
append_keymap = [
    { on = ["g", "t"], run = "next_tab" },
]
```

- `prepend_keymap` 优先级高于默认；`append_keymap` 低于默认；`keymap` 完全替换默认。
- 不实现 Vim 寄存器、宏、`.` 重复、text objects、Vim 脚本映射。
- 只允许绑定到内置 Action，不开放用户自定义动作实现。

### 4.9 预览与文件打开

#### 统一预览

```rust
enum PreviewContent {
    Text { lines: Vec<Line<'static>> },
    Directory { entries: Vec<Entry> },
    Image { widget: StatefulImage },
    Empty,
}

trait PreviewRenderer {
    fn render(&self, path: &Path, area: Rect) -> PreviewContent;
}
```

- `PreviewRenderer` 由文件管理器与 `pick` 共用。
- 文本：`tree-sitter` + `tui-syntax` 高亮。
- 目录：复用文件管理器目录列表渲染逻辑，不响应光标移动。
- 图片：`ratatui-image` 的 `StatefulImage`。
- `pick` 的预览在同一进程内完成，不 `fork/exec` 外部命令。

#### 图片预览回退链

| 层级 | 协议/方式 | 适用条件 | 质量 |
|---|---|---|---|
| 第一级 | Kitty / iTerm2 / Sixel | 终端原生支持，`Picker` 探测成功 | 像素级或调色板位图 |
| 第二级 | Halfblocks（Unicode 半块） | **所有终端，无条件可用** | 字符画近似，但始终有图 |
| 第三级 | 外部字符画工具（可选） | 用户显式配置 | 依赖 `chafa` 等外部工具 |

- 启动时用 `Picker::from_query_stdio()` 探测终端支持的协议与单元格像素尺寸。
- 第二级必须内建且无条件可用；Alacritty 等无原生协议终端不得出现空白。
- 不把 Überzug++ / Chafa 作为编译期或运行期硬依赖。
- 不解决 tmux/Zellij 的 passthrough 协议问题；在文档中注明所需终端配置。

#### 文档预览

- **Office（内建，2026-11-11 定稿）**：编译期依赖 `office_oxide`，固定 `~0.1.16`（纯 Rust，MIT OR Apache-2.0，MSRV 1.88），支持 DOCX/XLSX/PPTX 的文本/Markdown 提取；零外部工具依赖。PPTX 的图表、SmartArt、组合形状、动画、OLE 等复杂对象跳过该 shape 继续渲染，不 panic；解析失败或提取为空时提示并允许 `Enter` 用系统 opener。
- **PDF（探测回退，2026-11-11 定稿）**：
  1. 文本提取：`pdf-inspector =1.25.2`（纯 Rust，MIT，MSRV 1.88）；
  2. 视觉预览：编译期启用 `pdf-visual` feature 时用 `exprim =0.4.0` 栅格化页面，输出 RGB 平面交给 `ratatui-image`，无外部工具依赖；
  3. `pdf-visual` 未启用或渲染失败时，探测 `pdftoppm`（Poppler）或 `mutool`（MuPDF）转图像；
  4. 均不可用时，显示“PDF 视觉预览需要启用 `pdf-visual` 或安装 Poppler/MuPDF”的友好提示，并允许 `Enter` 用系统 opener 打开。
- `exprim` 是非默认可选依赖：`exprim = { version = "=0.4.0", optional = true }`，仅在 `pdf-visual` feature 下编译；版本固定 + `Cargo.lock` 入库。
- 启用 `pdf-visual` 时的硬约束：导出像素上限限制在预览窗格级别（200 万–400 万像素）、限制输入 PDF 文件大小、release profile 保持 `panic = "unwind"`（exprim 依赖 `catch_unwind` 做错误隔离）。
- 不保证 PDF 的零配置视觉预览（默认构建只承诺文本提取）；这是已声明的边界。
- 不做 PDF/视频的内嵌完整解码。

#### 文件打开

- 默认层：系统 opener 兜底，零配置可用。
  - Linux：`gio open`（优先）→ `xdg-open`（回退）
  - macOS：`open`
  - Windows：`start`（或 `cmd /c start`）
- 目录在 `rvifm` 内部进入；文件才调用系统 opener。
- 用户覆盖层 TOML：

```toml
[opener]
preview_image = { run = "imv %s", desc = "用 imv 打开图片" }
edit_text = { run = "nvim %s", block = true, desc = "用 nvim 编辑" }

[open]
prepend_rules = [
    { mime = "image/*", use = ["preview_image"] },
    { mime = "text/*", use = ["edit_text", "open"] },
]
append_rules = [
    { name = "*.md", use = ["edit_text"] },
]
```

- `prepend_rules` 插入默认规则之前，优先级更高；`append_rules` 插入之后；`rules` 完全替换默认规则表。
- 规则支持 `mime` 与 `name` 匹配，按顺序取第一个命中；`mime` 优先，`name` 回退。
- opener 命令执行失败时有错误提示，不 panic。

### 4.10 平台与 CI

- 本地开发内循环：`cargo fmt` → `clippy -D warnings` → `build` → `test` → `commit`。
- 发布外循环：`push/tag` → CI 矩阵构建（Linux + Windows）→ 测试 → 归档产物 → 发布 Release。
- M0 就加入最小 CI：`ubuntu-latest` + `windows-latest` 跑 `fmt / clippy / build / test`。
- M2 完成（`u` 撤销闭环）后，CI 增加 `--release` 构建 + 产物归档。
- M6 发布前，加 tag 触发 Release 上传。
- 发布后验证：Windows 产物在 Win2016 手动冒烟；Linux 产物在 CI 或容器中 `--version` 冒烟。
- 不要求 macOS 进入首批发布矩阵；尽力支持即可。

## 5. 里程碑规格

### M0 — 骨架 + SPEC + 双平台 CI

**MUST**
- 初始化 Cargo 项目与目录结构。
- 搭好 `ratatui + crossterm` 事件循环。
- 最小可运行 TUI：显示当前目录列表、状态栏、`q` 退出。
- 固化 `SPEC.md` 的 MUST / SIMPLIFIED / OUT_OF_SCOPE 分级（本仓库已预置初稿）。
- GitHub Actions：`ubuntu-latest` + `windows-latest` 跑 `fmt / clippy / build / test`。
- `--version` / `--help` 冒烟测试。

**SIMPLIFIED**
- TUI 只显示当前目录，不做导航与文件操作。

**OUT_OF_SCOPE**
- 任何文件修改、归档、预览、frecency 能力。

### M1 — 核心浏览、多标签与 vim 按键

**MUST**
- 目录列表渲染、光标移动 `j/k`。
- 进入/返回目录 `l/h`、刷新。
- `gg/G`、`Ctrl-u/Ctrl-d`。
- 状态栏显示路径、选中项、文件大小/权限。
- 多标签：`:tabnew` / `:tabclose` / `gt` / `gT` / `N gt` / `:tabmove`。
- 每个 tab 独立持有 `Location`、光标、滚动、搜索状态。
- 基础搜索：`/` 与 `n/N`（M4 再扩展过滤能力）。
- `Tab` / `AppState` 结构在 M1 落地；撤销栈全局共享，`UndoableOp` 预留 tab 标识。

**SIMPLIFIED**
- 双栏布局（M14 起为默认，对齐 vifm）：左/右两个 pane 各自独立导航；M11–M13 时期的“单栏 + 常驻右预览窗格”模型由 M14 改造取代。

**OUT_OF_SCOPE**
- 文件修改、归档浏览（marks 由 frecency 实现，见 M25-2）。

### M2 — 文件操作与 `u` 撤销

**MUST**
- 复制、移动、删除、重命名、新建目录/文件。
- `u` 撤销：删除、重命名、移动、新建，按逆序撤销。
- 删除优先走可恢复路径（回收站或应用内暂存），保证 `u` 可逆。
- 连续操作后 `u` 按逆序逐条撤销。
- 不可逆操作有明确提示。
- 撤销栈记录 tab 标识；跨 tab 撤销能正确定位。

**SIMPLIFIED**
- 重做 `Ctrl-r` 可选，不阻塞 M2 验收。
- 批量操作在 M3 实现。

**OUT_OF_SCOPE**
- 归档内修改、永久删除不可恢复路径（除非用户显式确认不可撤销）。

### M3 — 选择、标记与批量操作

**MUST**
- `v` 可视选择。
- `t` 标记文件（tag）。
- 通过 `:tag` 命令对标记集合执行批量复制/移动/删除（如 `:tag copy` / `:tag move`）。
- 批量操作（`:tag copy` / `:tag move` 后台作业完成、`:tag delete` 确认执行）后清空该焦点 pane 的标记状态；另一 pane 的标记不受影响。
- 明确区分 tag（文件标记）与 mark（路径标记）；mark 由 frecency 实现并持久化（M25-2），不得混用。

**SIMPLIFIED**
- 可视选择可先支持行选择，再扩展矩形/块选择。

**OUT_OF_SCOPE**
- 跨目录持久化 tag。

### M4 — 搜索、过滤与跳转

**MUST**
- 在 M1 基础搜索之上增强匹配能力（大小写、路径/内容匹配等，具体范围在 M4-1 定）。
- `n/N` 在基础搜索与增强搜索下行为一致。
- 简单 glob 过滤。
- 搜索链路保持可复用，供 M7 归档内搜索接入。

**SIMPLIFIED**
- 搜索可先做名称匹配，再扩展路径/内容匹配。

**OUT_OF_SCOPE**
- 持久化全文检索索引（`:grep` 为按需逐行扫描，不是 Elasticsearch 式倒排索引；后者不实现）。
- marks 独立存储模块（marks 由 frecency 实现并持久化于其 redb，见 M25-2）。

### M5 — 配置与最小命令模式

**MUST**
- 启动时读取 TOML 配置文件。
- 基本选项配置。
- 最小 `:` 命令子集：`:q`、`:cd`、`:mkdir`、`:touch`、`:help`。
- 多标签命令在 M1 已实现，M5 将其纳入统一命令解析。

**SIMPLIFIED**
- 键位覆盖不在 M5 实现，统一由 M10 的声明式键位系统接管。
- 配置用 TOML，不支持 Vim 脚本。

**OUT_OF_SCOPE**
- Vim 脚本、完整 vifm 命令兼容。

### M6 — 打磨与 v0.1.0 发布

**MUST**
- 错误处理、确认提示、帮助页。
- README 与使用说明。
- 大目录（>10k 项）可滚动、不阻塞退出。
- 打 tag `v0.1.0`。
- 发布门禁：CI 双平台全绿；两端 `--release` 构建成功并产出归档；Windows 产物在 Win2016 手动冒烟；Linux 产物 `--version` 通过。
- README 明确声明“参考 vifm，非严格兼容”。

**SIMPLIFIED**
- 性能优化先保证可用，不做极致调优。

**OUT_OF_SCOPE**
- M7–M11 的增强能力不阻塞 v0.1.0。

### M7 — 归档浏览（只读 VFS）

**MUST**
- `Location::Physical` / `Location::Archive { host, inner }` 抽象。
- `ArchiveFs` trait 与 `ZipFs` / `TarFs` 实现。
- `.zip` / `.tar` / `.tar.gz` 光标 `l`/`Enter` 进入只读虚拟目录。
- 归档内 `j/k/h/l`、`gg/G`、`/` 搜索、`n/N` 与物理目录一致。
- `h` 在归档根目录返回归档文件所在物理目录。
- 状态栏/面包屑显示 `host:/inner/path`。
- 打开归档建立成员索引；读取按需解码；内存占用受最大单成员约束。
- 错误处理：损坏、加密、空、超大归档索引不 panic。

**SIMPLIFIED**
- `.tar.xz` / `.tar.bz2` / `.tar.zst` 作为第二阶段支持。
- `.rar` / `.7z` / `.iso` / `.deb` / `.AppImage` 后续均升级为只读虚拟浏览（`.7z` 见 M26-3，`.deb`/`.iso`/`.rar` 见 M46-9、IDX-6、RAR-VFS/ARCHIVE-REFACTOR，`.AppImage` 见 UX-FIX-1220-5）。
- 可复用 `virtual-filesystem` 的 `ZipFS` / `TarFS`，但导航层仍需包一层 `Location`。

**OUT_OF_SCOPE**
- 归档内删除/重命名/移动。
- 嵌套归档递归浏览。
- FUSE / `archivemount`。
- 归档内修改进入撤销栈。

### M8 — 原生 frecency / bookmark 选择器

**MUST**
- 子命令 `rvifm pick` / `rvifm record`；stdin/stdout 契约与 fzf 同构。
- 存储 redb 三表：`events` / `snapshot` / `meta`。
- `record` 只追加事件、推进 `global_tick`，不做评分。
- `pick` / TUI 启动时通过 `snapshot + events` 重放评分。
- EMS + event clock；读时 aging。
- 分级匹配：书签 > 文件名 > 中间段 > 通用子串；内存排序。
- 书签：`keyword != ''` 作为分级标志，参与 EMS 评分；取消后正常衰减。
- `pick` 只读，不写事件；`record` 是唯一写入入口。
- 预览通过共享 `PreviewRenderer`。
- bash/fish 集成示例：仅在 `cd` 成功后调用 `record`。
- compaction 惰性触发或 `rvifm maintenance compact` 手动执行；无守护进程。
- 并发：短事务 + 有限重试；失败降级 `events.pending`。

**SIMPLIFIED**
- 模糊匹配优先 `skim` 库；3 轮不达标降级为 `nucleo` + 自绘 picker。
- 多进程 `record` 先采用 append-only 事件 + pending 兜底，不强制复杂并发控制。
- 不实现 SQLite SQL 兼容层。

**OUT_OF_SCOPE**
- fzf 的 `--preview` 外部命令模式。
- zoxide 的目录跳转语法。
- 后台守护进程、定时 compaction。

### M9 — 图标与主题

**MUST**
- 集成 `devicons`，文件列表渲染带图标和颜色。
- 集成 `opaline`，加载内置主题并替换硬编码 `Style`。
- 图标 `Theme::Dark` / `Theme::Light` 与主题明暗对齐。
- `PreviewRenderer` 复用同一图标/主题。
- 无 Nerd Font / `NO_COLOR` 环境下图标降级为纯文本，不 panic。
- 用户 TOML 主题发现与加载（`~/.config/rvifm/themes/`）。

**SIMPLIFIED**
- 主题选择器可先使用 `opaline` 自带 `ThemeSelector`，不做完整设置界面。
- 主题数量优先时可换 `tui-nuances`。

**OUT_OF_SCOPE**
- vifm 风格图标插件或 `vifmrc` 注入。
- 嵌入 SVG 或字体文件。
- 自定义图标映射用户脚本。
- 非 Nerd Font 的图片图标渲染（Sixel/Kitty 图像与文件图标是不同层级）。

### M10 — 声明式键位系统

**MUST**
- `Action` 枚举承载文件操作语义，键位解析与动作执行分离。
- 多键序列（`yy`、`gg`、`gt` 等）与可配置超时。
- 模式：Normal / Visual / View / Command-line；模式状态由 `rvifm` 持有。
- 默认键位与 vifm 对齐：`yy` → `Yank`，`P` → `PutMove`，`p` → `PutCopy`，`dd` → `Delete`。
- `PutMove` / `PutCopy` 为独立 Action。
- TOML 分层：`prepend_keymap` / `append_keymap` / `keymap`。
- 默认表与用户表分层合并：prepend 高于默认，append 低于默认。
- 评估 `keymap-rs`（`keymap-core` + `keymap-seq` + `keymap-config`）；不达标时降级为轻量自写 Trie。

**SIMPLIFIED**
- 不实现 Vim 寄存器、宏、`.` 重复、text objects。
- 不嵌入完整 Vim 引擎。
- 用户只能绑定到内置 Action。

**OUT_OF_SCOPE**
- Vim 脚本映射（`:map` 的完整 RHS 表达式）。
- 用户自定义动作实现。

### M11 — 预览与文件打开

**MUST**
- 图片预览使用 `ratatui-image`，启动时 `Picker::from_query_stdio()` 探测最佳协议。
- 回退链：原生协议 → Halfblocks（无条件可用）→ 可选外部字符画（用户显式配置）。
- 文本预览复用 `PreviewRenderer`，支持 `tree-sitter` 语法高亮。
- 文件打开默认走系统 opener：Linux `gio open` → `xdg-open`；macOS `open`；Windows `start`。
- 目录在 `rvifm` 内部进入，文件才调用系统 opener。
- 用户配置 TOML 分层：`prepend_rules` / `append_rules` / `rules`。
- opener 规则支持 `mime` 和 `name` 匹配，按顺序取第一个命中。
- Office：编译期依赖纯 Rust 解析库，支持 DOCX/XLSX/PPTX 文本/Markdown 提取，零外部工具依赖。
- PDF：按“`pdf-inspector` 文本提取 → `exprim` 栅格化（仅 `pdf-visual` feature）→ `pdftoppm`/`mutool` → 回退提示/系统 opener”顺序探测。
- 可选 `pdf-visual` feature：`exprim = { version = "=0.4.0", optional = true }`；非默认依赖，关闭 feature 时依赖树不含 exprim。
- 启用 `pdf-visual` 时的护栏：导出像素上限、输入文件大小上限、`panic = "unwind"`、CJK/加密/损坏 PDF 回归语料。
- `pick` 的预览与 TUI 预览对同一文件渲染结果一致。

**SIMPLIFIED**
- 不内置 Überzug++ / Chafa；它们仅作为用户可选外部 opener。
- 不解决 tmux/Zellij 的 passthrough 协议问题；文档注明所需终端配置。
- 不做 PDF/视频的内嵌完整解码；PDF 视觉预览走可选纯 Rust 后端（`pdf-visual` feature）或可选外部工具。
- Office 只提取文本/Markdown，不保证标题层级、列表样式等格式还原。

**OUT_OF_SCOPE**
- 内嵌视频播放。
- PDF 渲染引擎作为默认/必需依赖（`tdf` / `pdfium-render` 完全禁止；`exprim` 仅限可选 `pdf-visual` feature）。
- 保证 PDF 零配置视觉预览（默认构建只承诺文本提取）。
- 终端图形协议的底层实现（由 `ratatui-image` 和终端负责）。

### M12 — 权限不足时的内联提权（2026-11-12 增补）

**MUST**
- 文件操作（复制/移动/删除/重命名）因权限失败时，TUI 内弹出 sudo 密码提示。
- 使用 `sudo -A` + `rvifm --askpass` 辅助模式实现，不启动新的 rvifm 实例。
- 密码提示可取消，取消后操作中止，TUI 状态与光标不变。
- 提权仅作用于**当前单个操作**，不将整个 rvifm 进程提升为 root。

**SIMPLIFIED**
- 优先支持 Linux/macOS；Windows 的提权行为尽力而为（UAC 机制不同）。
- 可复用 `sudo_prompt` crate 作为 askpass 的轻量封装。

**OUT_OF_SCOPE**
- 不实现"重启一个 root rvifm 实例"的模式（vifm 的 `:!sudo vifm %c` 路线）。
- 不将整个文件管理器进程以 root 身份运行。

#### AUDIT — 评估报告整改（2026-11-19 增补；第二轮复核扩充至 17 项；见 docs/REVIEW.md，已确认执行）

**硬约束**：整改不得削弱 AGENTS §5 已定红线；`pick` 只读性优先于 `events.pending` 合并便利；文档声称的能力要么接线、要么降级表述，不得两头并存。

**MUST**
- **AUDIT-1 pick 只读性**：`pick` 路径不得写 redb、不得推进任何 tick；`events.pending` 合并移出 pick 路径或提供只读 open。与“下次启动合并”的冲突决策入 NOTES §8。
- **AUDIT-2 PDF 视觉探测链（最小接线）**：按 `pdf-inspector` 文本提取 → `exprim`（仅 pdf-visual）→ `pdftoppm`/`mutool` → 提示 + opener 接线，或明确文档降级；本任务先接通第 1 页，前 1–2 页与 `prefer_image` 配置由 M27-3 扩展。
- **AUDIT-3 pick 预览同源**：pick 接入 `PreviewRenderer`，或从 SPEC/README 删除“同源”承诺。
- **AUDIT-4 惰性 compaction**：TUI 启动时按阈值（默认 5000 条）触发写 snapshot + 截断 events；`pick` 不触发（只读）；原“读方启动”表述已按 AUDIT-1 修正为“TUI 启动”。
- **AUDIT-5 app.rs 拆分**：按 keys/exec/render/jobs/preview 分片，测试随迁，单文件生产代码降到可维护规模。
- **AUDIT-6 键位超时**：多键序列支持可配置超时。
- **AUDIT-7 opener 分层**：整层接线——读取 opener TOML（`prepend_rules` / `append_rules` / `rules`）、支持 `mime` 与 `name` 匹配、执行 `use`/`run` 命令；当前 `OpenerConfig` 无 TOML 来源、无 mime、无 `rules`、无执行器，仅测试可达。
- **AUDIT-8 错误上浮**：清理生产 `unwrap/expect/unreachable`，刷新/会话/known_hosts 权限失败不得静默。
- **AUDIT-9 CI 增强**：clippy 覆盖 all-targets；将 AGENTS §6 现为本地门禁的 Linux target cross-check 纳入 CI（非现行规范违反）。
- **AUDIT-10 重复实现统一**：glob 匹配与配置失败回退各保留一份实现；修复 `opener::glob_match_simple` 对 `*x*` 的匹配缺陷（`strip_prefix('*')` 分支先返回导致双星模式失效）。
- **AUDIT-11 帮助与 README 同步**：`help.txt` 补齐 `:find`/`:grep` 等已实现命令；README 修正 keymap 配置路径（`config.toml` 的 `[normal]`，非 `keymap.toml`）、marks/主题/opener 的实施状态、致谢去 `skim`。
- **AUDIT-12 测试补强**：`keymap`/`state`/`session`/CLI 子命令分派补测，降低 `app.rs` 测试占比。
- **AUDIT-13 主题选择接线**：`theme::set_builtin` / 用户主题发现与加载必须有生产调用方（`:theme` 命令或 `[ui] theme` 配置）；切换后列表/预览/归档共用样式立即生效；图标 Dark/Light 跟随主题 variant；无主题文件时默认 Dark 且不 panic。
- **AUDIT-14 测试环境隔离**：测试不得由宿主的 `TMUX` / `STY` 等环境变量改变结果；`m18_4_bang_routes_and_config` 在 tmux 内、外均须稳定通过，且不向测试 stdout 泄漏外部命令输出。
- **AUDIT-15 pick CLI 契约**：支持 `--topic dir|file`（与 `record` 对称）；候选按对应 topic 评分；数据目录缺失时 `pick` 不得以裸 `NotFound` 失败（空评分或只读打开）；与 AUDIT-3 的预览承诺统一。
- **AUDIT-16 frecency 一致性**：`cmd_pick` 初始化 `[frecency]` 设置；`compaction` 使用 per-topic λ（不得硬编码 `AGING_LAMBDA`），与实时查询结果一致。
- **AUDIT-17 归档读取上限**：单成员读取与 tar.xz 整体解压设置体积上限；超限返回可读错误，不 OOM、不 panic。

**SIMPLIFIED**
- 整改按 P0 → P1 → P2 分批提交；AUDIT-1、AUDIT-14 与 AUDIT-9 优先。
- 不要求一次性完成全部 17 项，但每项必须独立可验收。
- 主题接线仅要求“可选择 + 可加载 + 即时生效”，不要求完整设置界面（沿用 `opaline` 内置列表即可）。

**OUT_OF_SCOPE**
- 不为整改引入新依赖或重写 TUI 框架。

#### M35 — 文档与发布一致性（2026-11-21 增补；来源：评估复核报告蒸馏，用户确认执行）

**MUST**
- **M35-1 状态漂移清零**：AGENTS §10（当前阶段/任务/基线指向 STATE 实际值）、SPEC 7z/rar 三处（已随本蒸馏修正）、STATE"执行中/全部完成"矛盾、TASKS M34 段标题、PLAN 0.10 发布口径、README"发布中"句——六处全部与代码实际一致。
- **M35-2 harness 一致性脚本**：`scripts/harness_check.py`（CI + 可 pre-commit）至少七条规则——STATE 批次关闭后不得写"执行中"；AGENTS §10 与 STATE 一致；TASKS 批次标题与勾选状态一致；PLAN 版本小节标题与正文一致；SPEC SIMPLIFIED/OUT_OF_SCOPE 与 README 能力表不冲突（人工白名单）；文档测试数字 = `grep -c '#[test]'`；README 版本状态与 STATE 发布状态一致。
- **M35-3 REVIEW 归档**：旧报告移入 `docs/reviews/REVIEW-<日期>.md`；`REVIEW.md` 只保留当前结论 + 历史索引。
- **M35-4 CHANGELOG**：`CHANGELOG.md` 补 0.8.0 → 0.11.0 用户可见变化；说明 0.9.0/0.10.0 跳过（用户决策）。
- **M35-5 依赖与计数卫生**：移除零引用 `tokio-stream`；清 `config.rs` `DBG parsed` 调试输出；文档测试数字由脚本校验。

**SIMPLIFIED**
- harness 脚本七条规则允许"人工白名单"处理无法自动判定的一致性项；pre-commit 只做示例说明（不强制安装）。

**OUT_OF_SCOPE**
- 不做全量文档自动生成（标题/表格手写，脚本只校验）。

#### M36 — 传输引擎（2026-11-21 增补；来源：评估复核报告蒸馏，用户确认执行）

**硬约束**：撤销栈语义不变（成品入栈）；临时文件（`.part`/临时副本）失败可清理或明确标记；不新增重量级依赖（时间戳/权限用 std `File::set_times`/`set_permissions`）；`RemoteFs` 现有 `read`/`write` 签名不变（范围读写为默认实现的增量方法）。

**MUST**
- **M36-1 `copy_tree` 重写**：本地复制保留 mode/mtime/symlink（`symlink_metadata` 判型，链接不解引用）；分块读写；进度回调（接 `JobProgress`）；支持取消；与 `copy_to`/`move_to` 接线。
- **M36-2 远端下载单次读取**：消除"成功路径读两遍"；`read` → 本地临时文件 → 校验 → 原子 rename；失败清理临时文件；保留远端 mtime（`metadata` 先查）。
- **M36-3 `RemoteFs` 范围读写**：`read_range(path, offset, len)` / `write_range(path, offset, data)` 默认实现 = `read`+截拼/整写（兼容 mock 与现有后端）；SftpBackend 覆盖为真范围调用。
- **M36-4 `Transfer` 状态机**：Pending/Running/Paused/Done/Failed/Cancelled 统一状态 + 进度；复用 `Job`/`JobProgress`/`JobControls`；`paste_yanked*` 三方向（本地/上传/下载）路由到 Transfer。
- **M36-5 冲突策略**：Ask / Overwrite / Skip / RenameAuto / KeepNewer；策略为纯函数；"应用到全部"；Ask 为覆盖确认对话框扩展。

- **M36-6 偏移续传**：`.part` + `.part.meta`（offset/size/mtime/分块哈希）；`write_range` 续写；完成原子 rename；取消清理；哈希不一致从头。
- **M36-7 传输队列 `:queue`**：多选入队、顺序执行、全部暂停/恢复/取消、失败重试；TUI 退出可选持久化（`session.toml` 同目录）。
- **M36-8 递归远端目录**：list walk + `create_dir` + 逐文件 Transfer；链接策略（跟随/跳过）；三方向（本地↔远端、远端↔远端经本地中转）。

**SIMPLIFIED**
- 冲突策略"应用到全部"按 (方向+策略) 一次记忆，不做跨会话持久。
- 队列持久化仅在 `session.queue = true` 时启用（缺省关）。
- 远端↔远端经本地中转（不做服务器端 copy）。

**OUT_OF_SCOPE**
- 带宽限制、并行多连接传输。
- rsync 协议兼容。

#### M37 — 文件运维（2026-11-21 增补；来源：评估复核报告蒸馏，用户确认执行）

**硬约束**：全部入撤销栈或明确不可逆提示；`:extract` 是"从归档读出写到磁盘"（不写归档内成员——OUT_OF_SCOPE 边界不变）；zip-slip 防护（路径规范化拒绝 `..`/绝对路径成员）。

**MUST**
- **M37-1 `:chmod <mode>`**：八进制/符号模式；作用于光标/tags/v 选集；`-R` 递归；批量失败逐项报告；POSIX only（Windows 给可读"不支持"）。
- **M37-2 `:extract [目标]`**：归档内选中项/全部解压到目标目录（**M45-7 裁决推翻旧默认**：缺省 = 对侧物理 pane；`:extract left|right|当前|对侧|绝对路径` 指定侧/路径，`left`/`right` 取对应 pane 的物理目录，左右栏都可调用）；zip-slip 防护；单成员 64MB 上限沿用护栏；冲突走 M36-5 策略；后台 job 化；逐条入撤销栈（`u` 可逆）。**M45-7 追加**：归档虚拟目录内 `yy` 标记成员后 `p`/`P` 粘贴到焦点 pane 物理目录 = 按成员解压（推翻 NOTES 2026-11-21「归档 yy 不支持」决策，仍不写归档内）。
- **M37-3 `:sync left→right|right→left`**：基于 `:compare` 结果的镜像同步；三策略（仅复制缺失/覆盖较新/镜像含删除）；删除需显式 `--delete` 开关 + 确认；先 dry-run 预览再应用。
- **M37-4 `:du`**：并行遍历当前目录；按大小排序虚拟视图（目录聚合 + 总计）；可取消；万条上限。
- **M37-5 `:dup`**：三段查重（size → 头部哈希 → 全文 SHA-256）；硬链接识别（inode）；结果虚拟视图可 `dd`/`:tag`。
- **M37-6 `:checksum [md5|sha256]`**：生成 sidecar（`md5sum -c` 兼容）/ 校验已有 / 批量比对；并行哈希 + 进度。
- **M37-7 暂存区增强**：容量与条目数配置、`:trash` 清空/按时间清理、恢复到指定路径。

**SIMPLIFIED**
- `:extract` 首期 zip/tar/tar.gz/7z，后续随只读 VFS 覆盖 tar 家族、iso、deb、rar（与浏览同表；写盘仍只在物理目录）。
- `:du` 不做可视化 treemap（列表排序足够）。
- `:sync` 不做双向合并。

**OUT_OF_SCOPE**
- 归档内不许写：不提供写入、删除、重命名、移动；`:extract`/yyp 读取成员仅落到物理目录。

#### M38 — 检索与 shell 集成（2026-11-21 增补；来源：评估复核报告蒸馏，用户确认执行）

**MUST**
- **M38-1 检索结果可操作**：`:find`/`:grep` 结果视图 `yy`/`dd`/`p`/`:tag`/`:rename`/`:chmod`（M37-1 后）映射回真实路径；跨目录去重；只读条目（无对应文件）拒绝写并提示。
- **M38-2 `pick` 兼容面**：`--query`、`--multi`、`--print0`、`--preview`、`--height`、`--no-sort`、`--exit-0`、`--select-1`（覆盖 fzf 常用子集；未知参数可读错误）。
- **M38-3 `rvifm init <shell>`**：bash/zsh/fish/powershell 输出初始化脚本（`cd` 后 record、快捷键调 pick）；shell hook 示例文档同步。
- **M38-4 frecency 管理**：`:frecency stats`（条目数/占用/各 topic 统计）、`export <file>`（JSON）、`purge`（全清，确认）、`prune --before <date>`（按时间清理）。
- **M38-5 `:find` 过滤器**：`--size`、`--mtime`、`--type`、`--depth` 参数 + 命名搜索（`:find save <名>` / `:find load <名>`，会话内）。

**SIMPLIFIED**
- `pick --multi` 输出以换行分隔（`--print0` 才是 NUL）。
- 命名搜索仅内存（不跨会话）。

**OUT_OF_SCOPE**
- `pick` 完整 fzf 兼容（模糊算法、布局选项）。
- shell 集成自动安装（init 只输出，不写用户 rc 文件）。

#### M39 — 预览与平台（2026-11-21 增补；来源：评估复核报告蒸馏，用户确认执行）

**MUST**
- **M39-1 十六进制查看器**：view 模式二进制文件自动进入 hex；偏移跳转（`:goto`）、ASCII 侧栏、分块读取（1MB 窗口）。
- **M39-2 预览扩展**：CSV/TSV 表格对齐预览；PDF 翻页（`[`/`]`，基于 pdf_image_pages 机制扩展到任意页）；图片 EXIF 摘要（尺寸/格式，不引依赖——解析文件头）。
- **M39-3 通用 zip 容器**：`.docx`/`.xlsx`/`.pptx`/`.apk`/`.war` 只读虚拟浏览（魔数 PK + 扩展名白名单；`.docx` 等已有 Office 提取，浏览为增量）。
- **M39-4 SFTP 硬化**：首次指纹确认（`strict_host_key = ask|accept|no`，缺省 ask——TOFU 改为交互确认）；ProxyJump（ssh config 解析透传）；ssh-agent 认证；keepalive。
- **M39-5 Windows UAC**：`ShellExecuteExW("runas")` 操作级提权（EACCES → UAC 弹窗）；失败/取消状态不变；不提升主进程。
- **M39-6 标签与布局**：命名标签（`:tabname <名>`）；标签溢出滚动；`[ui] layout = single|dual|preview-right|preview-bottom`。

**SIMPLIFIED**
- hex 查看器不做编辑。
- EXIF 只做容器级摘要（不做 EXIF 全字段）。
- ProxyJump 只透传 ssh config 已配置项（不做 UI 配置）。

**OUT_OF_SCOPE**
- hex 编辑、CSV 编辑。
- Windows UAC 主进程提升（不变）。

#### M40 — 1.0 稳定化（2026-11-21 增补；来源：评估复核报告蒸馏，用户确认执行）

**MUST**
- **M40-1 性能基准**：criterion 基准集——冷启动、10 万项目录、自然排序、frecency 重放 10 万事件、1GB 复制吞吐；结果入 `docs/bench.md` 基线。
- **M40-2 模糊测试**：cargo-fuzz 目标——zip/tar/7z 解析、路径规范化、EntryRecord 反序列化；24h 无 crash 记录入 NOTES。
- **M40-3 属性测试**：proptest——glob 匹配、自然排序、撤销栈逆序恢复。
- **M40-4 覆盖率**：cargo-llvm-cov；核心模块（ops/remote/frecency/archive/keymap）≥ 75%。
- **M40-5 供应链**：cargo-deny + cargo-audit（CI job）；SBOM 生成；Release 归档 SHA256 校验文件。
- **M40-6 平台**：macOS CI job（test + clippy）；aarch64 Linux release 归档。
- **M40-7 1.0 发布**：CHANGELOG 完整、版本 1.0.0、crates.io 发布、发布说明含迁移提示。

**SIMPLIFIED**
- fuzz 时长 CI 内 10 分钟（24h 本地跑一次记录）。
- Win2016 冒烟保持人工清单（无自动机）。

**OUT_OF_SCOPE**
- 覆盖率目标不含 tests.rs。
- 文档站（GUIDE.md 已覆盖首版需求）。

#### M41 — 右栏一致性与交互缺陷修复（2026-11-21 增补；来源：用户 0.11.x 实测反馈，优先级排高）

**MUST**
- **M41-1 右 pane 命令模式与标签切换**：右 pane 焦点下 `:` 进入命令模式，输入的内部命令作用于焦点 pane（沿用 focus_base 既有语义）；`gt`/`gT`/`Ngt` 切换标签，语义与计数行为与左 pane 完全一致。普通模式键位与命令按焦点 pane 分派；文件操作依 Location 能力判定。实现语义升格：M14-1 的右 pane 单键 `g` 直跳顶部退役，统一为 `gg` 序列（经待决序列机制，与左 pane 一致；未知第二键整体丢弃）。
- **M41-2 方向键导航**：Normal 模式 `↑/↓/←/→` 等价 `k/j/h/l` 对应动作（左 pane 经默认 keymap 声明式注册，用户 TOML 三层覆盖规则对其生效；右 pane 处理器同步支持四键）。输入模式（命令行/搜索/对话框）内方向键既有编辑语义不变。
- **M41-3 鼠标点击焦点与高亮一致**：单击任一 pane 的条目行 → 焦点切换到该 pane 且该 pane 光标移至命中条目（CurrLine/OtherLine 样式随焦点呈现）；已聚焦行再次单击 = 打开（**M45-6 裁决改规格**：右 pane 打开 = 进入目录语义，物理目录与归档虚拟目录均可进入，文件仍 no-op）；滚轮滚动作用于焦点 pane。左右双侧表现一致。
- **M41-4 视口滚动钉底修复**：列表视口偏移改为有状态——仅当光标越出可见窗口（offset ≤ cursor < offset+height）时才滚动；光标自视口底行按 `k` 上移时列表保持不动、高亮上移一行。渲染（ListState offset）与鼠标命中测试共用同一偏移推导，不得分叉。

**SIMPLIFIED**
- 右键上下文菜单左右 pane 均可打开：打开前先聚焦命中栏与条目，菜单动作的源条目取焦点栏；键盘与命令的目标仍按焦点 pane 判定。
- 上下文菜单以右键指针位置为锚点（越界向左/上钳制），不再固定居中。
- 右 pane 打开语义沿用 M45-6 裁决（物理目录与归档虚拟目录可进入，文件 no-op）。
- 方向键不新增 Action，复用既有动作（CursorUp/CursorDown/ReturnParent/EnterSelected）。

**OUT_OF_SCOPE**
- 鼠标拖拽选择、拖拽滚动。

## M42 — :tutor 导师模式（2026-11-22 增补；用户蒸馏 Qwen 讨论稿·已确认，见 NOTES 同日条目）

> 目标：把人工验证与新手上手合并为 TUI 内交互模式——既是教程也是自验清单
> 执行器。单一模式（学习/测试双模式已裁剪）；无外部报告文件；进度本地持久化
> + 错题本。顺序：1（框架/UI）→ 2（数据/错题本）→ 3（内容）→ 4（文档收尾）。

**MUST**
- **M42-1 框架与 UI**：`:tutor` 命令（无参 → 模块列表覆盖层；`:tutor <module_id>` → 直接进入该模块）；底部约 1/4 Tutor Panel（左侧 prompt + expected 多行渲染，右侧进度 n/m 与按键提示）；Tutor 模式（InputMode::Tutor）拦截全局按键，仅响应 y（掌握/下一项）、n（未掌握记错题本/下一项）、q 与 Esc（退出并保存进度）；主 TUI 背景保持可见作为操作上下文。
- **M42-2 数据与错题本**：`TutorModule`/`TutorItem` 数据结构（`assets/tutor/*.toml`，`include_str!` 编译期内嵌——先例 help.txt/BUNDLED_THEMES）；进度持久化 `data_dir()/tutor_progress.toml`（复用 M8-3 既有数据目录路径）；再次进入模块时未掌握项优先复习（Panel 提示"优先复习未掌握项"）；`:tutor reset <module_id>` 清空该模块进度。
- **M42-3 首批内容**：core_nav（j/k、h/l、gg/G、Tab 焦点切换）、file_ops（yy、p、dd、u、:rename）、search_frecency（/、=、o、:recent）三模块，每模块 5–10 项，条目含 prompt（操作指引）与 expected（预期结果），语义与实际键位/命令一致。
- **M42-4 文档收尾**：GUIDE.md/README 增"新手推荐：`:tutor` 快速上手"指引；ACCEPTANCE §42 逐条勾选；批次文档同步（SPEC/PLAN/TASKS/STATE）；模块结算 Summary 在 Panel 内呈现（掌握/未掌握计数），不生成外部文件。

**SIMPLIFIED**
- Tutor 模式键位硬编码（y/n/q/Esc），不进 ModeLayers 用户映射（M33 三层覆盖不适用此模式）。
- 无报告文件生成（tutor_report 废弃）；无学习/测试双模式；无间隔重复调度（错题本 = skipped 项优先的简单队列）。
- 进度文件损坏静默降级为全新进度（沿用 session.toml 容错模式）。
- 模块内条目线性顺序执行，不跨模块混合调度。

**OUT_OF_SCOPE**
- 外部报告/导出文件；学习/测试双模式切换；Anki 式间隔重复；多语言内容；
  Tutor 键位用户映射；Agent 自动读取验证结果（结果供人看，不进自动化）。

## M43 — tutor 全功能覆盖与放行重构（2026-11-22 增补；用户裁决·已确认，见 NOTES 同日条目）

> 目标：tutor 扩为全功能键位/命令手册（13 模块 ~85 项，逐键粒度——用户裁决
> 问题 5 全量），并重构键位交互为透明放行（边学边练）。M42 首批 23 项保留
> 并入。顺序：1（放行重构）→ 2（数据模型）→ 3/4/5（内容三批）→ 6（文档同步
> + 维护规则）。

**MUST**
- **M43-1 透明放行重构**：TutorSession 从 InputMode 迁移为 **AppState.tutor
  覆盖层状态**（不再占用 InputMode——命令/帮助/确认等任意模式切换不丢会话）；
  会话激活时按键照常进入 Normal 处理器（j/dd/:命令等可实际执行，Panel 保持
  显示）；标记键前置拦截：**Ctrl+Y 掌握 / Ctrl+N 未掌握（错误题本）/
  Ctrl+Q 退出并保存**（Ctrl 组合当前全部空闲，已核实；Esc 放行保留清搜索/
  过滤语义）；结算态 Summary 持续显示至 Ctrl+Q。模块列表覆盖层改 List 组件
  渲染（13 模块超屏时视口跟随）。
- **M43-2 数据模型扩展**：TutorItem 增可选 `requires` 字段（逗号分隔 token：
  editor|sudo|sftp|git|osc52|graphic|tmux）；条目含 requires 时 Panel 左列
  显示「环境依赖（…），无此环境可 Ctrl+N 跳过」提示行；不做环境探测、不过滤
  条目。
- **M43-3 内容批 1**：search_filter（`/`·n·N·`=`·f/F·;/,）+ visual_tag
  （v/V/t/:select/:unselect/:tag copy·move·delete）+ marks_frecency
  （o/:j/:J/:recent/m·'/ :bmark 族/:cmdmark·'展开）+ tabs_history
  （:tabnew/:tabclose/:tabmove/gt·gT·Ngt/:tabname/:histprev·next/:history/
  跨 tab u）。
- **M43-4 内容批 2**：panes_sort（w/:view/:sort/S/:compare/dp/do/:tree/
  [ui] layout）+ archive_ops（归档进入/:archive/:extract/校验文件）+
  maintenance（:chmod/:du/:dup/:checksum/:sync/:trash/:jobs/:queue）。
- **M43-5 内容批 3**：command_line（: 模式 ↑↓ 历史/Tab 补全/'展开/:cd/:mk/
  :mkdir/:touch/:copy/:move/:file/Ctrl-G/:theme/:help/:q）+ clipboard_git
  （yn/yf/yc/:gi/:gitui/git 列）+ remote_sftp（:remote/:mk/远端写/.part）+
  tutor_meta（:tutor reset/错题本用法）+ core_nav 补 Space。
- **M43-6 文档同步与维护规则**：GUIDE/help/README/CHANGELOG 更新；**tutor
  条目维护规则固化**（此后批次新增键位/命令时同步补 tutor 条目——批次验收
  条约束，不进 harness_check 自动检查）；批次文档同步。

**SIMPLIFIED**
- 危险/不可逆命令条目（:frecency purge confirm/:trash purge/:sync --apply/
  DD 等）prompt 标注「了解即可」，不要求真实执行；file_ops/maintenance 模块
  首条目引导先建 sandbox 目录（`:mkdir tutor-sandbox` + `:cd`）；GUIDE 注明
  建议在临时目录跑 tutor（写路径 sandbox 重定向不做）。
- 标记键硬编码 Ctrl 组合（同 M42，不进 ModeLayers）；requires 不做环境探测；
  条目不过滤；自评为用户自证（非自动化验收，ACCEPTANCE 不受影响）。

**OUT_OF_SCOPE**
- 写路径 sandbox 重定向；环境自动探测；逐条自动判定对错；学习/测试双模式；
  间隔重复调度；报告文件。

## M44 — 预览焦点修复（2026-11-23 增补；用户指令，见 NOTES 同日条目）

> 目标：修复 `w` / `:view` 预览模式的焦点行为——开启预览后焦点留在原 pane，
> 原 pane 的 `j/k` 继续切换文件、对侧预览自动跟随；`Tab` 显式进入预览窗格
> 滚动/搜索，再 `Tab` 返回；关闭预览焦点不变。

**MUST**
- **M44-1 焦点与跟随**：`w` / `:view` 开关预览不得改写 `Tab.focus`；`Tab.preview_focus` 仅在预览窗格内为 true。焦点在原 pane 时 `j/k`、`gg/G`、`Ctrl-u/d`、目录切换与搜索结果移动必须使对侧预览同步到当前光标文件（同一文件保留滚动，换文件重置到顶部/命中行）；预览窗格内 `Tab` 返回原 pane，`w`/`Esc`/`q` 关闭预览并恢复 normal 键位表。
- **M44-2 验收与文档**：ACCEPTANCE §44 逐项通过；GUIDE/CHANGELOG/README/harness 文档同步；CI 三平台绿后随 1.1.0 发布（crates.io 不发布，用户 2026-11-23 指令）。

**SIMPLIFIED**
- 预览跟随在每帧绘制前统一刷新（不做文件监听）；同一路径的外部修改不主动重载，仅光标换文件时重建。
- 预览焦点是 `Tab` 上的布尔状态，不扩展 `Focus` 枚举，避免影响既有左右 pane 语义。

**OUT_OF_SCOPE**
- 鼠标在预览窗格内滚动/搜索；预览窗格独立历史；文件内容热更新监听。

## REL — 发布流水线解耦（2026-11-22 增补；同日用户裁决修订：门禁简化为人工发起，见 NOTES）

> 背景：GitHub Release（二进制归档）可逆可覆盖；crates.io 版本号发布后不可
> 回收。据此两通道解耦——自动化止步于 GitHub，crates.io 仅由人工发起。
>
> **2026-12-05 修订（REL-8）**：tag 只由用户指令发起——Agent 不再因任务清空自动 bump / 推 tag。下文 REL-1 的「自动发布」仅指 tag 推送之后的流水线行为；Release 正文必须是摘要（见 REL-8 节）。

**MUST**
- **REL-1 发布两通道解耦**：tag `v*` 推送 → CI（test×3 + fuzz + supply-chain）
  全绿 → **GitHub Release 自动发布**（四平台归档 + SHA256SUMS，既有 ci.yml
  release job 承担），此段无需人工干预；**crates.io publish 仅由人工发起**
  ——何时发布由人决定（2026-11-22 裁决撤销清单门：原 RELEASE_CHECKLIST.md
  删除，人工验证方式改为 `:tutor` 自行验证（随 M42 落地），测试人员知悉
  即可，无强制门禁文档）。
- **REL-2 人工验证形态**：`:tutor`（M42）既是新手教程也是自验清单执行器；
  发布前是否跑、跑哪些模块由人工自行判断；结果不生成外部文件（进度仅本地
  持久化，见 M42）。

**SIMPLIFIED**
- crates.io 在持凭据机器人工执行（凭据可随环境配置，见 NOTES 2026-11-22
  环境事实修正）。
- 历史清单（ACCEPTANCE §16 v0.6.0、§35-A 0.11.0、RELEASE_CHECKLIST v1.0.0）
  全部退役：当前入口为 :tutor，历史原文见 git 历史。

**OUT_OF_SCOPE**
- 自动化 UI 回归（截图比对/UI 测试框架）。
- crates.io 自动 publish（任何形式）。
- 强制门禁文档/勾选清单（RELEASE_CHECKLIST.md 模式废弃）。

## REL-3 — SHA256SUMS.txt 完整性（2026-11-23 增补；维护期发布修复，见 NOTES 同日条目）

> 来源：用户 2026-11-23 验证 v1.1.0 GitHub Release 发现——`SHA256SUMS.txt`
> 只含 1 个归档（v1.1.0 仅 Windows 行、v1.0.0 仅 aarch64 行）；根因为 4 个
> 并行 release job 各自 `cd dist && sha256sum *.tar.gz > SHA256SUMS.txt`
> （其 `dist/` 只含本 target 归档）再 `gh release upload ... --clobber`，最后
> 完成的 job 覆盖前面全部。

**MUST**
- **REL-3-1 单一汇总步骤**：SHA256SUMS 必须由**一个**在全部 release 归档上传
  后执行的步骤/作业生成——下载/汇集全部已上传归档到同一 `dist/`，对全部
  `*.tar.gz` 一次性 `sha256sum`，再 `--clobber` 上传；不得由各并行 job 各自生成。
  最终 `SHA256SUMS.txt` 必须包含全部 4 个归档且与各归档实际 sha256 一致。
- **REL-3-2 历史回填**：用各归档的真实 sha256 回填已发布的 `v1.0.0` 与
  `v1.1.0` 的 `SHA256SUMS.txt`（两版本四归档齐全），回填后逐条校验通过。

**OUT_OF_SCOPE**
- 不改归档内容、不改 tag、不发布 crates.io（certs 停在 1.0.0，版本序列不变）。

## FIX-5 — tutor 覆盖层不透明化（2026-11-23 增补；用户实测反馈，见 NOTES 同日条目）

**MUST**
- **FIX-5-1 模块列表覆盖层**：`InputMode::TutorList` 全屏渲染前必须清除下层
  TUI 内容（`ratatui::widgets::Clear` 或等价不透明背景），使目录列表/状态栏
  不透出；保留 `j/k` 选择、Enter/l 进入、q/Esc 关闭与键提示语义。
- **FIX-5-2 底部 Panel**：该覆盖层渲染期间底部 Tutor Panel 区域必须不透明
  （清屏/背景色），其下的状态栏文字不得透出干扰 prompt/expected/进度可读性；
  Panel 主 TUI 背景保持可见（操作上下文）的意图保留——即**仅面板自身区域**
  不透明，面板之外的目录列表仍可见。
- **FIX-5-3 不透明化仅限 tutor 面板/列表区域**，不得改动其它视图的渲染或
  M43-1 的透明放行（按键路由）语义。

## FIX-6 — 会话保存目录自动创建（2026-11-23 增补；用户实测反馈，见 NOTES 同日条目）

> 来源：用户 2026-11-23 反馈——多个 tab、`:q` 退出、再打开未恢复。代码核查：
> 退出路径（`:q` 与 `q` 键）均调用 `save_session`，序列化含全部 tab；但
> `save_session` 直接 `fs::write(session_path(), text)`，而 `session_path()` =
> `~/.config/rvifm/session.toml`，该目录在全新安装（无 config.toml）时不存在，
> 写入静默失败（仅 `eprintln`），启动恢复读不到文件 → 保持初始 CWD tab。
> `tutor::save_progress_to` 已做 `create_dir_all`，二者不对称。

**MUST**
- **FIX-6-1** `save_session` 写文件前必须创建父目录（`create_dir_all`），
  与 `save_progress_to` 同模式；失败仍 `eprintln` 不阻塞退出。
- **FIX-6-2** 补回归测试：注入不存在的配置目录 → `save_session` → 文件存在
  且可解析；`session_restore=false` 时仍不写不读（既有语义不变）。
- **FIX-6-3** 设计澄清：会话**原设计即自动保存**（M25-1 退出保存/启动恢复），
  本次修复是实现缺陷，不改变需求；文档（README/GUIDE/help）维持既有描述。

## FIX-8 — Frecency 搜索面板融合与预览修复（2026-11-24 增补；用户指令）

**设计裁决**
- TUI 内 `o`/`:j`/`:J` 共用焦点 pane 的嵌入式 frecency 搜索面板；候选来自 frecency 存储并以虚拟列表呈现（仅展示路径与条目，不挂载或修改原路径）。面板替换焦点 pane 的列表，对侧 pane 显示当前候选预览；焦点左右两侧的布局尺寸相同。
- 独立 `rvifm pick` 没有原文件管理器 pane 焦点，固定左侧为候选搜索区、右侧为预览区；窄终端仍可降级单栏。
- TUI 候选路径按查询词高亮；点击候选与键盘选定走同一跳转行为。

**MUST**
- **FIX-8-1** `o`、`:j`、`:J` 共用相同嵌入式面板、焦点 pane 位置与几何；`:j`/`:J` 保持类型过滤与跳转语义。候选路径高亮查询词；鼠标点击候选与 Enter 同样跳转；对侧预览复用 `:view` 的图片协议引擎与文本语法高亮/信息面板分流，跟随当前候选。同步 SPEC / ACCEPTANCE / NOTES / README / GUIDE / 内置 help 与 tutor；独立 `pick` 仍固定左候选、右预览；更正 M45-5b 历史验收描述。

**OUT_OF_SCOPE**
- 不把独立 `pick` 重新设计成可切换左右候选区；不变更 frecency 评分、存储、记录或只读边界。

## FIX-7 — 双栏焦点能力一致性（2026-11-24 增补；用户确认）

**MUST**
- 左右 pane 使用同一套 Normal 模式键位与文件/目录命令分派；除当前 Location 的能力限制外，不因焦点在右栏而禁用操作。操作目标始终为焦点 pane。
- 两栏均显示 `..` 行（根目录隐藏），`h`/左方向键与选择 `..` 后 `l`/Enter 均返回各自上级目录。
- 焦点 pane 支持 `o`/`:j`/`:J`、`yy`/`p`/`P`、`:mk`、Visual/tag 与搜索；选择器跳转写回焦点 pane。归档焦点 pane 的 `yy` 复制成员，`p`/`P` 按既有语义解压到焦点 pane 物理目录。
- 逐项审计键盘快捷键、冒号命令、鼠标入口、帮助/指南/tutor 内容及代码注释，移除“右栏仅导航”的 pane 限制；归档只读、远端能力白名单、输入模态键语义等既有能力边界保留。
- 回归验收覆盖左右焦点对称、操作目标、`..` 进退、复制粘贴、归档成员复制与解压。

## FIX-9 — Normal 模式输入法自动切换（2026-11-24 增补；用户确认）

**MUST**
- **FIX-9-1** Linux 上从可编辑输入模式进入 Normal 时，若检测到 IBus、Fcitx 或 Fcitx5，保存原输入法状态并切换为英文输入状态；优先通过停用当前中文输入状态保留已选引擎。IBus 无可用英文状态接口时切换到可配置英文引擎（默认 `xkb:us::eng`）；Fcitx 系列使用已有远程命令接口，不引入 D-Bus crate。
- **FIX-9-2** 从 Normal 重新进入命令、搜索、过滤、重命名、查看器搜索及其它文本编辑模式时恢复切换前状态；退出 rvifm 时尽力恢复。只在实际模式边界切换，不重复覆盖已保存状态。
- **FIX-9-3** 增加 `[ime]` 配置，允许关闭自动切换并配置 IBus 英文引擎标识；默认在 Linux 自动检测支持的后端后启用。子进程通过 `std::process::Command` 传固定可执行文件名及独立参数，不经 shell；后端不存在、命令失败或不支持时静默降级，不阻塞 TUI 主循环或妨碍键盘输入。
- **FIX-9-4** 覆盖 Linux 外平台：配置可解析；不尝试调用 IBus/Fcitx 命令，保持原键盘行为。

**SIMPLIFIED**
- 仅支持 Linux 用户会话里的 IBus、Fcitx 与 Fcitx5 命令接口；不添加 Rust crate、C 库、D-Bus 绑定或必需的输入法依赖。Fcitx5 可用 `fcitx5-remote`，旧 Fcitx 可用 `fcitx-remote`，IBus 使用 `ibus engine`。
- Fcitx 只在此前处于激活状态时保存并恢复激活状态；IBus 保存并恢复输入引擎。外部桌面状态被用户或其他程序并发改变时，不保证合并这些并发状态变更。

**OUT_OF_SCOPE**
- 不修改系统键盘布局、不安装/启动输入法、不注入终端按键、不实现 Windows/macOS 输入法控制或桌面全局快捷键。

## REL-4 — Release 归档简化为 musl-only（2026-11-23 增补；用户指令，见 NOTES 同日条目）

> 来源：用户 2026-11-23 指令——GitHub Release 不再生成 gnu 版本，只保留 musl
> 版本，aarch64 也改为 musl。评估结论（本地实测见 NOTES）：musl.cc GCC 11.2.1
> 编译 aws-lc-sys 触发 ICE；裸 `zig cc` 被 cc-rs 追加的 Rust 风格 `--target`
> 破坏（`UnknownOperatingSystem`）；`cargo-zigbuild` 正确翻译，本地
> `cargo zigbuild --release --locked --target aarch64-unknown-linux-musl` 成功，
> 产物 `file` = ARM aarch64 statically linked ELF。

**MUST**
- **REL-4-1** release matrix 仅 3 腿：`x86_64-unknown-linux-musl`、
  `aarch64-unknown-linux-musl`、`x86_64-pc-windows-msvc`；移除两个 gnu 归档腿
  （x64-gnu 与 aarch64-gnu）。aarch64 腿用 `cargo zigbuild` + zig 交叉编译
  （CI 下载固定版本 zig tarball 到 `$RUNNER_TEMP`，`cargo install cargo-zigbuild`），
  smoke 断言 `ARM aarch64` + `statically linked`（静态 musl 无 `libc.so.6`
  NEEDED，原 gnu 断言不再适用）。`release-checksums` 数量守卫由 4 改为 3。
  归档命名：`rvifm-<tag>-linux-x64-musl.tar.gz` /
  `rvifm-<tag>-linux-aarch64-musl.tar.gz` / `rvifm-<tag>-windows-x64.tar.gz`。
- **REL-4-2** 版本 bump 至 `1.2.0`（产物矩阵用户可见变更，semver minor），
  CHANGELOG / README / SPEC / PLAN / STATE / NOTES / `scripts/repair-release-checksums.sh`
  （数量守卫容错）同步；tag `v1.2.0` → GitHub Release 自动发布三归档 +
  `SHA256SUMS.txt`（3 行）；**crates.io 不发布**（沿用 REL-1 解耦与用户
  2026-11-23 "仅 GitHub Release"决策，crates.io 仍停在 1.0.0）。

**OUT_OF_SCOPE**
- 不保留任何 gnu 归档（含旧版本不改，历史 Release 保持原样）。
- 不引入 FUSE/外部 CLI 依赖；不发布 crates.io。

## M45 — 用户实测批次（2026-11-23 蒸馏；vifm 对齐 + 缺陷修复，见 NOTES 同日条目）

> 来源：用户 2026-11-23 测试反馈 29 项，按 AGENTS §8 蒸馏。登记前已逐项核对
> 代码（三个并行只读调查）与既有文档。**5 项冲突 + 34-9 矛盾已于 2026-11-23
> 用户拍板并落 NOTES/相关节**（分隔线=可配置默认关 / 搜索高亮保留仅修未搜索态 /
> 可执行文件特例 / 右栏归档进入改 M41-3 / extract 对侧+归档 yy 推翻 /
> 34-9 去可滚动）。已实现项（分隔线引擎、标签样式、整行反显、tutor 进度持久化、
> opener 引擎、`:extract` 存在）不重复登记。

**MUST**
- **M45-1 路径与标签栏**：① `Location::display_path()` 对 HOME 下路径显示
  `~/…` 缩写（仅显示层，导航/比较仍用绝对路径）；② 标签栏支持鼠标点击切换
  tab（`handle_mouse` 增 tab_bar 命中，复用 Tab 切换逻辑）；③ 标签样式与
  `TopLine`/`TopLineSel` 解耦、灰白底反色字（现状已用独立 `TabLine`/`TabLineSel`
  组，仅需细化）；④ **分隔线（裁决）**：`[ui] pane_separator` 可配置，默认
  false 不显示、true 恢复，M27-2 同步已修（不需要按原样删除代码，仅默认关）。
- **M45-2 列表视觉**：① 确认整行反显已覆盖全宽（代码现状即如此，无需改）；
  ② 图标按实际类型推断（可执行文件/文本/jar/deb），无后缀不得显示 `*`
  （现状无 `*` 也好，仅补类型推断）；devicons 优先，特殊类型在 `icon_for`
  增兜底；③ **未搜索态文字背景（裁决）**：用户反馈的"文字部分单独颜色"指
  未搜索时的 `ft_*` 文字色，修为未搜索态整行背景一致；**搜索匹配子串
  `bg(LightYellow)` 高亮保留**（FIX-1 不推翻）。
- **M45-3 打开与确认**：① opener 覆盖层排查——无 config.toml 自动生成，且
  `edit_text = "nvim %s"` 字符串形态 TOML 反序列化失败（正确形态
  `edit_text = { run = "nvim %s", block = true }`，解析失败整体回退默认）；
  修复方向：配置解析错误提示保留具体字段 + 提供示例配置生成命令或文档指引，
  不改分层引擎；② **可执行文件（裁决）**：Enter 仅状态栏提示「可执行文件，
  请在终端执行」，不走系统 opener 也不直接执行作为特例（AGENTS §5.5 已增条）；
  ③ 删除等确认由状态栏 `[y/N]` 改为居中阻塞弹窗（带图标/高亮强调）；④ `v`
  多选 + `d` 必须进 `ConfirmTagDelete`（现状直接删，缺陷）；⑤ `h` 回父后 `l`
  重返还原光标（Tab 增 per-location 光标记忆，`navigate_to` 当前重置 0）。
- **M45-4 预览**：① 图片越界——`ImageEngine::render_file` 三分支均用 inner rect，
  原生协议/字体尺寸探测（fallback 10×20）是疑似根因；修字体尺寸兜底与
  `SlicedProtocol` 高度钳制；真实终端验证补入 M11-6 清单。② 新增
  `PreviewKind::Archive`：归档预览显示成员文件名列表（复用 `ArchiveFs::list`
  + `directory_preview`），**必须保持 Office/PDF 先于归档命中**（ZIP 容器
  docx/xlsx/pptx/jar/apk/war），损坏/加密归档回退 `file_info_text`（`.rar` 后续由 RAR-VFS 升级为只读 VFS 成员预览）；修主 TUI
  `render_view_content` 用 `read_to_string` 无 NUL 探测导致 tar 乱码。
  与 SPEC M34-9「超高可滚动」/M34-9 SIMPLIFIED「无滚动显示顶部」既有内部
  矛盾一并澄清（见 NOTES）。
- **M45-5 命令与 frecency**：① `o` 的 `JumpKind::Unified` 过滤掉 `topic=cmd`
  条目（cd/tabnew 不可跳转，缺陷）；② `o`/`:j`/`:J` 选择器支持鼠标点击选中
  （`handle_mouse` 非 Normal 立即返回的现状需改）；③ `:` 命令名辅助提示
  （现状仅有 Tab 路径补全/↑↓ 历史/`'` 书签，无命令名补全）——新增需求，
  原需求未要求，需用户确认范围（命令名补全 vs 参数提示）。
- **M45-6 右栏一致性**：① `:cd` 用 `focus_base()` 解析相对路径并导航写入焦点
  pane（2026-12-21 FIX-1222 起右 pane 持有独立 history 栈，`:cd` 走其 navigate_to；
  原「右 pane 无 history 栈」旧实现已被取代；原用 `active_tab().location` 恒左违反 M41-1，缺陷）；② `o` 结果跳转
  写入焦点 pane（现恒写 `tab.location` 左）；③ **右栏归档（裁决）**：右键栏
  归档 `l`/Enter 进入虚拟目录——M41-3 已改规格（文件仍 no-op）。
- **M45-7 解压与虚拟目录（裁决已推翻旧决策）**：① `:extract` 支持解压到对侧/
  指定侧或路径（M37-2 默认已改为对侧）；② 虚拟目录 `yy` + `p`/`P` 粘贴到焦点
  pane 物理目录 = 按成员解压（旧 OUT_OF_SCOPE 决策作废，仍不写归档内）。
- **M45-8 tutor**：① 列表 `l`/Enter 后退出 `InputMode::TutorList`（现状只设
  `state.tutor` 不改 mode，列表残留，缺陷）；② Panel 右栏提示改
  `Ctrl+Y/Ctrl+N/Ctrl+Q`（现状 `y/n/q`，与 M43-1 必需 Ctrl 修饰矛盾）；③
  布局避让（G 跳转底部不被 Panel 挡住）；④ 模块列表左侧显示学习进度；
  进度持久化已实现（M42-2），用户「未持久化」疑似因按错提示键未记分。
- **M45-9 archive**：① `archive_plan` 用 `selected_names()` 覆盖 `v` 连续选择
  （现仅 tags + 光标，缺陷）；② 格式单参推断已支持，补 `[名, checksum=…]`
  形态；③ 对话框：宽度增大、文件名不显示后缀（后缀按格式右侧自动显示）、
  默认名单文件→原名/多选→父目录名、格式/校验仅高亮选中项、任意字段回车执行
  （最后一项已实现）。
- **M45-10 文档收尾**：README/GUIDE/help/ACCEPTANCE/CHANGELOG 同步；冲突裁决
  落 NOTES；核对 tutor 条目维护规则（M43-6）补新增命令对应条目。

**SIMPLIFIED**
- M45-1 路径缩写只做 `~`/`~/…`，不做多级路径缩写；M45-6 右栏归档进入仅
  虚拟目录，不写归档内；M45-9 对话框保留现有字段结构，不做可视化拖拽。
- 所有新行为沿用既有 `Action`/Keymap 与主题/图标渲染路径，不引入新依赖。

**OUT_OF_SCOPE**
- 不改归档内写入/嵌套递归；不做 vifm 脚本引擎或 `:highlight` 语法；
  不自动执行可执行文件；命令辅助不做外部 shell 补全脚本。

## M46 — 用户实测批次 2（2026-11-24 蒸馏；vifm 对齐 + 缺陷真修复 + 配置/归档增强，见 NOTES 同日条目）

> 来源：用户 2026-11-24 实测反馈 12 项，按 AGENTS §8 蒸馏。其中 M46-1/3/4/5 分别为 M45-4a/M45-2a/M45-3e/M45-7/M37-2 的"未真正修复"回退，登记时逐项对照代码定位根因（见 NOTES）。`.apk` 经代码核实已支持，保持不动；`.deb`/`.rar` 需新增只读后端。

**MUST**
- **M46-1 图片预览越界真修复**：图片（含原生 Kitty/iTerm2/Sixel、halfblocks、PDF 首页图像、`pick` 预览）必须严格绘制在预览窗格 inner rect 内，顶部不得出现在整个 rvifm 窗口顶部。修正三处：① `image.rs` 的相交从 `frame.area()` 改为调用方传入的预览 pane rect（禁止用整屏兜底）；② `SlicedImage`/`clamp_slice_height` 的虚拟高度与 widget 实际绘制区域一致，原生协议的绝对定位图形不得超出窗格；③ `render.rs` 中 `viewer_rect`（PreviewBottom）与经 tutor 面板收缩后的 pane rect 同源，消除几何错位。补 TestBackend 回归断言（图片 widget 目标 rect 完全落在预览 inner rect 内）；真实终端大图验证沿用 M11-6/C6 deferred。
- **M46-2 搜索高亮仅焦点 pane**：`/` 搜索的 LightYellow 匹配子串高亮只渲染在当前焦点 pane（左 pane `render()` 的 active_query 增焦点守卫，与右 pane `render_right_pane` 现有守卫对称）。Tab 级共享 `SearchState` 存储不变（不改成 per-pane），`n`/`N` 与状态栏计数行为不变。
- **M46-3 右 pane 整行背景一致**：`render_right_pane` 对当前行/可视选择行应用与 M45-2a 左 pane 相同的 `row_reversed` 守卫（反显/选中行去除 `ft_*` 文字前景色，未搜索态整行背景一致）；搜索匹配子串高亮保留（FIX-1 不推翻）；补右 pane 回归测试。
- **M46-4 `h`→`l` 光标还原真修复**：`enter_selected`（左右 pane）在通过 `restore_cursor()` 还原目标目录光标后，不得再无条件把 `on_parent_row` 置为 `true` 覆盖还原结果；仅当还原后的光标确实指向 `..` 行时才设 `on_parent_row=true`。`/tmp/test/b` → `h` → `l` 光标必须落在 `b` 而非 `..`。补断言 `on_parent_row == false` 的回归测试。
- **M46-5 `:extract` 目标 pane 刷新**：`:extract`、归档 `yy`→`p/P` 解压写入目标 pane（含对侧）后，必须立即刷新目标 pane 的目录条目；同步修正 `apply_job_update` 用 `refresh_tab_panes`（左右双侧）替代仅 `tab.refresh`。补"解压后对侧列表包含新文件"的回归测试。
- **M46-6 启动生成默认配置**：TUI 启动时若 `config.toml` 不存在，在 `config_path()` 的目录（`create_dir_all`）写入带中文注释的默认 `config.toml`，逐节说明 `ui`/`preview`/`frecency`/`archive`/`transfer`/`ime`/`[normal]`/`[opener]`/`[open]` 等默认项；同时生成键位与 opener 示例文件（如 `keymap.example.toml`/`opener.example.toml`）供参考。已存在文件绝不覆盖；生成失败静默降级不影响启动；仅 TUI 启动钩子生成，`load_from(temp)` 与 `cargo test` 不得被污染。补纯函数/路径注入测试。
- **M46-7 `:help` 修复**：① help 覆盖层与 `HelpSearch` 渲染分支用 `Clear` + 不透明背景，不再透出下层列表；② `/` 进入 `HelpSearch` 后可见输入框、可键入并 Enter 搜索、Esc 返回，内容不再被清空；③ `:help` 在检测到 tmux/screen 且 `[ui] help_in_new_window`（默认 true）为真时，通过既有 `run_external_target_with` 在新复用器窗口打开并激活 `rvifm help`（新增子命令，输出内嵌 help 文本）；无复用器或关闭时回退到应用内不透明覆盖层。补渲染/键位/CLI 冒烟测试。
- **M46-8 归档 `w` 预览提速**：预览不得在每一帧重新 `open_dispatch` 并全量解压（尤其 `tar.xz` 整文件解码）；按 (路径, mtime, size) 缓存成员列表，首次打开后复用；为预览打开加输入文件大小护栏与轻量成员上限，超限给可读提示而非卡死；大归档优先给出"按 l 进入浏览"的快速提示。zip/纯 tar 等快速路径保持。补"同路径二次预览不重复 open"与护栏测试。
- **M46-9 新增归档格式**：`.apk` 已在 `ZIP_CONTAINERS` 中，`w` 预览与 `l`/Enter VFS 均可用，保持不变并补文档。新增 `.deb`（`ar` 容器解析 + 内嵌 `data.tar.*` 复用 `TarFs`）与 `.rar`（历史实现为外部 `unrar`/`7z`/`bsdtar` 只读列出/抽取，缺失给可读提示；后续 RAR-1/2 已改用 `unrar-rs` 纯 Rust 只读 VFS，见 ARCHIVE-CONTRACT §1/§5）的 `w` 预览成员列表与 `l`/Enter 虚拟目录进入；所有扩展名真值表（`ZIP_CONTAINERS`/`is_archive_file`/`is_unsupported_archive`/`open_dispatch`/`detect_kind`/`strip_archive_ext`）同步，统一单一来源避免漂移；沿用 64MB 成员上限与只读边界，不写归档内。补识别/浏览/损坏回退测试。
- **M46-10 删除确认 yazi 风格**：删除确认（单文件与 `v`/`t` 多选）改为居中弹窗：标题「⚠ 是否删除选定的 N 个文件」居中并带确认图标；标题下方不再显示提示文字；列出待删除文件，图标/颜色与双栏列表一致；高度固定，条目过多时右侧显示滚动条，`j`/`k`（含方向键）导航查看，`y`/Enter 确认、Esc/`n` 取消。补渲染/交互测试。
- **M46-11 help 文档同步**：`src/app/help.txt` 与 `docs/GUIDE.md`、`CHANGELOG.md` 同步本批次新增/修复项（图片越界、焦点高亮、右栏整行、h→l、extract 刷新、默认配置生成、help 新窗口与 `/` 搜索、归档预览提速与 deb/apk/rar、yazi 删除确认）。
- **M46-12 tutor 同步**：按 SPEC M43-6 维护规则，`assets/tutor/*.toml` 与提示同步本批次变化（如帮助新窗口/搜索、归档格式、删除确认等），更新相关 `prompt`/`expected` 与 Panel 提示，保持 13 模块 100 项结构可解析。

**SIMPLIFIED**
- M46-2 不把 `SearchState` 拆成 per-pane（仅渲染层焦点守卫）。
- M46-6 生成的示例文件为静态模板，不做交互式配置向导；不引入 `dirs`/`xdg` crate，复用 `config_path()`。
- M46-7 "激活"在新复用器窗口为尽力而为（tmux `new-window` 切换/可选中），不抢占用户当前工作区焦点；非复用器终端回退应用内覆盖层，不强制启动 GUI 终端模拟器。
- M46-8 缓存仅内存态（不落盘），进程重启后重建；预览成员上限给提示而非完整虚拟滚动。
- M46-9 `.deb` 只浏览 `data.tar.*` 内容（`debian-binary`/`control.tar` 不展示）；`.rar` 已由纯 Rust `unrar-rs` 读端实现只读 VFS（solid 归档读取成员时提示可能较慢；不再依赖系统只读工具）。
- 所有改动沿用既有 `Action`/Keymap、主题/图标与 `TestBackend` 测试路径，不引入必需外部依赖。

**OUT_OF_SCOPE**
- 不修改 `pick` 只读红线、frecency 评分/存储、撤销栈语义。
- 不实现归档内写入/嵌套递归浏览、不嵌入视频播放、不引入 Vim 脚本/插件系统。
- 不为 help 引入内嵌文档查看器依赖或外部终端模拟器的硬依赖。
- 不改动 crates.io 发布状态（仍停在 1.0.0）。

## M47 — 用户实测批次 3（2026-11-25 蒸馏；焦点化收尾 + 视觉间距 + 防御性 IME + 缺陷修复，见 NOTES 同日条目）

> 来源：用户 2026-11-25 实测反馈 7 条（其中「右栏仅导航」含 3 个子项），按 AGENTS §8
> 蒸馏。登记前逐项对照代码定位根因（见 NOTES）。编号沿用 M45/M46 用户实测批次先例取 M47。
> 顺序：1→10（缺陷与焦点化先行，文档收尾殿后）。本批次不触发版本 bump 与 GitHub Release。

**MUST**
- **M47-1 目录预览图标缩进**：目录/归档成员预览中的条目按层级缩进，图标紧跟缩进之后显示，不再全部贴左边缘；缩进只作用于预览显示层，不改变条目内容、排序或导航。
- **M47-2 `=` 过滤焦点化**：① `=` 过滤（含 glob 实时筛选）作用于当前焦点 pane，左右对称；② 取消状态栏中的过滤状态提示，改为在对应 pane 顶部路径行追加显示过滤状态（如 `path (main)  [filter: pattern]`，顺序为 路径 → 分支 → 过滤标记），左右各自显示自己的过滤状态；③ 在过滤态按 Esc 清除该 pane 的过滤并恢复完整列表；过滤状态与搜索状态相互独立。
- **M47-3 `:archive` / `:extract` 焦点化**：`:archive` 的压缩源改为焦点 pane 的对应文件（tag / `v` 选择 / 光标的既有关联不变），产物目录改为对侧 pane 的物理目录；`:extract` 的源与解压目标按焦点 pane 决定（缺省对侧），与 M45-7/M46-5 的对侧刷新语义一致。归档只读边界与 `u` 撤销不变。
- **M47-4 剩余快捷键与命令焦点化**：继续 FIX-7 未完成的审计，把仍硬编码左栏或写死 `active_tab().location` 的快捷键/冒号命令/鼠标入口改为按焦点 pane 分派、操作目标为焦点 pane；不改变归档只读、远端白名单、输入模态等既有能力边界。审计结果落 NOTES。
- **M47-5 Frecency 搜索栏融合**：`o`/`:j`/`:J` 的搜索面板样式复用原焦点栏（不显示边框、背景色与焦点栏目录区完全一致、无弹出/浮层观感），仅替换该栏的列表内容；顶部路径行标题改为「Frecency - 高频目录/文件搜索 - Normal 模式」；候选高亮、预览、鼠标跳转与只读语义不变。
- **M47-6 IME 防御性激活英文（增补实现）**：在 Linux 且 `[ime] enabled` 时，TUI 启动后若处于 Normal 模式即调用一次切换到英文输入（覆盖「在其它终端/应用激活中文输入后切入 rvifm」的场景）；Normal 模式下按 Esc 同样触发一次英文激活（比依赖模式边界更可靠）。重复触发须节流，不得覆盖已进入文本输入模式时保存的输入法状态；后端缺失/失败静默降级，不阻塞主循环。保留 FIX-9 既有的「离开可编辑模式保存并切英文、重新进入恢复」语义。
- **M47-7 右栏顶行高亮修复**：右 pane 按 `gg` 或其它方式移动光标到顶部 `..` 行时，只高亮 `..` 一行，不再同时高亮第一条真实条目；左右栏行为对称。
- **M47-8 左右栏独立选择状态**：`v`/`V` 多选状态按 pane 独立保存；在右栏多选后用 `Tab`/`Space` 切换焦点到左栏，左栏不得呈现右栏的多选状态，两栏各自保持自己的选择集合。批量操作仍作用于焦点 pane；`t` tag 语义不变。
- **M47-9 界面间距与高亮覆盖**：左右双栏列表左侧增加一定留白（对齐 vifm 的栏间距观感），当前行/可视选择行的整行高亮必须覆盖该留白区域，不留彩色断层；左右对称，已有列对齐与主题语义不回归。
- **M47-10 文档收尾**：README / GUIDE / 内置 help / CHANGELOG / ACCEPTANCE / tutor 条目（按 SPEC M43-6 维护规则）同步本批次变化，保持 13 模块 100 项结构可解析。

**SIMPLIFIED**
- M47-1 缩进仅按成员路径深度（预定义层级），不做树形连接线或可折叠目录。
- M47-2 过滤状态为纯显示层追加，不新增配置文件字段；每个 pane 各自持有一个过滤模式。
- M47-5 面板复用焦点栏自身的样式与几何；独立 `rvifm pick` 仍保持既有固定左候选/右预览布局，不改评分、存储与只读边界。
- M47-6 终端「窗口获得焦点」事件在多数终端不可靠，故用「启动 + Normal 模式 Esc」两处触发近似，不引入全局快捷键或桌面级监听；不修改系统键盘布局。
- M47-8 选择集合按 pane 拆分存储（左/右各一份），不引入新的 Action；`t` tag 仍沿用 Tab 级集合。
- 所有改动沿用既有 `Action`/Keymap、主题/图标与 `TestBackend` 测试路径，不引入必需外部依赖。

**OUT_OF_SCOPE**
- 不恢复「右栏仅导航」限制，不新增 Vim 脚本、插件、FUSE 或外部预览命令。
- 不修改 frecency 评分/存储/`pick` 只读红线、撤销栈语义、归档只读边界。
- 不实现终端焦点事件的桌面级监听、不安装/启动输入法、不注入终端按键。
- **本批次不执行版本 bump、不推送 tag、不触发 GitHub Release**（用户 2026-11-25 指令）。

## M48 — 用户实测批次 4（2026-11-25 蒸馏；外窗/打开/复制解压/归档预览/tutor/弹窗，见 NOTES 同日条目）

> 来源：用户 2026-11-25 实测反馈 12 条，按 AGENTS §8 蒸馏。登记前逐项代码定位（见 NOTES）。
> 编号沿用 M45–M47 用户实测批次先例取 M48。顺序：1→13（缺陷先行，文档收尾殿后）。
> 沿用用户 2026-11-25「只提交并推送代码、不触发版本 bump / tag / GitHub Release」的保守口径（见 NOTES）。

**MUST**
- **M48-1 外窗 shell 修复**：`s` 与 `:!` 在 `[ui] terminal_in_new_window=true` 时创建的新终端窗口必须激活到前台，且新窗口的起始目录为**当前焦点 pane 的路径**（左右均可），不再固定为进程 CWD / 左栏路径；无复用器回退行为不变。
- **M48-2 文本打开优先新窗口**：`l`/Enter 在 `.md`/`.txt`/`.md5` 等文本类文件上不得覆盖 rvifm 界面；文本编辑类 opener（含 `[open]` 中 `block=true` 的 `edit_text` 类规则）优先在**新终端窗口**打开；键入/编辑器进程退出后 rvifm 界面保持完整。`.sh` 等带执行位的文本文件优先按文本识别，不走「可执行文件仅提示」特例；`.md5`、`.txt` 的扩展名/魔数识别不得再出现按 Enter 无反应。
- **M48-3 右栏文件打开一致性**：右栏焦点下 `l`/Enter 落在文件上时，与左栏一致执行打开/编辑链路（复用同一 opener 与配置），不再 no-op；目录仍走进入虚拟/物理目录，归档只读边界不变。
- **M48-4 `yyp` 缓存缺失修复**：`v` 多选（文件/目录）后 `y` 复制，到对侧 `p`/`P` 不得再报「没有缓存」；`p` 与 `P` 走同一套 yank 缓冲区读取，焦点投影不得丢失缓冲区。
- **M48-5 冲突确认弹窗**：`p`/`P` 目标已存在时的确认从状态栏提示改为**阻塞式居中弹窗**，视觉风格与删除确认一致（标题/图标/条目列表/固定高度/滚动条、`y`/Enter 确认、Esc/`n` 取消），取消后状态不变。
- **M48-6 归档成员粘贴修正**：`yy` 归档内成员后 `p`/`P` 解压：① 只按成员相对路径的**文件名/末段**落盘，不得重建归档内的上级目录（如 `zip/a/c.json` 只产出 `c.json`）；② 目录成员必须**递归**解压其下所有子目录与文件；③ 多选文件与目录混合时逐项正确落盘。仍不写归档内，保持只读与 `u` 可逆。
- **M48-7 归档快速预览提速**：`w` 预览大归档首次耗时与「文件过大未展开」问题：增加**可选外部列目录工具**快速路径（zip → `unzip -l`、tar → `tar -tf`、7z/rar → `7z l`、deb → `bsdtar -tf`），命中且输出在护栏内时按行渲染；内置 VFS 仍为回退且为默认能力，不引入必需依赖、不经 shell、不注入拼接参数，保留输出与成员数上限。对齐 vifm `fileviewer` 的体验。
- **M48-8 `:archive` 行为调整**：① 无参数 = 按默认方式**直接执行**（不打开对话框）；② `-i` = 打开交互对话框；③ 对话框任意字段回车即执行；④ `Tab` 切换字段时当前字段背景高亮可辨；⑤ 弹出层不再遮罩整个界面（缩小为居中窗口）。原无参打开对话框行为作废。
- **M48-9 IME 切回自动切英文（稳健化）**：从其它应用切回 rvifm 时 Normal 模式自动切英文必须在终端不发送 FocusGained 时仍生效；以 Normal 模式下的**周期探测**（仅发必要命令、不覆盖已保存状态、不与文本输入模式竞争）作为兜底，Esc/FocusGained 仍保留。
- **M48-10 tutor 列表增强**：`:tutor` 列表界面新增 `/` 搜索并跳转（复用现有搜索态语义）、`d` 对光标模块执行 reset 并刷新进度、`l`/Enter 进入「有记录模块」时仅展示错题本条目、模块全部结束时 `Ctrl+N` 退出当前会话并回到 `:tutor` 列表重新选模块。保持 13 模块 100 项结构与进度持久化语义。
- **M48-11 删除确认 yazi 真窗口化**：删除确认弹窗的状态栏文字置于**方框内部底部**，滚动条置于**方框内部右侧**，形成完整窗口观感；`j/k` 导航、`y`/Enter 确认、Esc/`n` 取消不变。
- **M48-12 `:help` 修复**：`:help` 新窗口路径必须真实打开并激活（不再只写状态栏提示）；`rvifm help` 子命令从「打印即退出」改为「以 `view` 形式打开内嵌帮助文本」的查看器体验（支持语法/高亮与页内 `/` 搜索、`n/N`、`q`/Esc 退出）；应用内覆盖层路径保持不透明可搜索。
- **M48-13 文档收尾**：README / GUIDE / 内置 help / CHANGELOG / ACCEPTANCE / tutor 条目（按 SPEC M43-6 维护规则）同步本批次变化。

**SIMPLIFIED**
- M48-1 新窗口「激活」为尽力而为（tmux `select-window` / 可选中），不抢占用户桌面全局焦点；无复用器仍回退当前 pane。
- M48-2 文本优先按扩展名（含 `.txt`/`.md`/`.md5`/`.sh`）+ 有界魔数嗅探判定；不引入新依赖；编辑器路径仍遵循既有 `[opener]`/`[open]` 分层。
- M48-7 外部列目录工具为**可选加速**：缺失、失败、超输出上限时静默回退内置 VFS；不新增 crate，不把外部工具作为必需依赖；不改 frecency 与归档只读边界。
- M48-8 对话框字段结构保持既有形态（即使用新触发方式也不新增字段）。
- M48-9 周期探测节流（≥1s），仅 Normal 模式生效；不提供桌面级全局快捷键。
- M48-10 列表搜索仅过滤模块名（不做全文内容搜索）；「有记录模块」= 进度文件或错题本中存在该模块记录。
- M48-12 内嵌帮助查看器复用 `PreviewRenderer` 的文本渲染链，不引入内嵌文档查看器依赖。
- 所有改动沿用既有 `Action`/Keymap、主题/图标与 `TestBackend` 测试路径，不引入必需外部依赖。

**OUT_OF_SCOPE**
- 不实现 Vim 脚本、插件、FUSE、归档写入、嵌套归档递归浏览。
- 不移除「可执行文件 Enter 仅提示」的默认特例（仅 `.sh` 等文本文件按文本优先识别），不自动执行用户文件。
- 不把外部列目录工具作为必需/编译期依赖，不经 shell 执行用户可控字符串。
- 不 bump 版本、不推送 tag、不触发 GitHub Release（沿用用户 2026-11-25 指令）。

## M49 — 用户实测批次 5（2026-11-26 蒸馏；预览固定右侧 + 命令/间距/预览效率/frecency 键位，见 NOTES 同日条目）

> 来源：用户 2026-11-26 指令（LAYOUT-1..4 硬约束）+ 实测反馈 124–141 条，按 AGENTS §8 蒸馏。
> 编号沿用 M45–M48 用户实测批次先例取 M49；用户给出的 LAYOUT-n 映射到 M49-1..4，124–141 按原序随后。
> **注意：M49-1/2/3 的「默认固定右侧」策略已被 M52 反转（默认改为对侧、仅 frecency 受开关控制）；历史条目保留供追溯。**
> 沿用「只提交并推送代码、不 bump / tag / GitHub Release」口径。

**MUST**
- **M49-1（LAYOUT-1）frecency 固定右侧预览**：`o`/`:j`/`:J` 激活时，搜索/结果列表固定左侧、预览固定右侧，与焦点无关。焦点初始在左搜索区，`j/k` 切结果且右侧预览跟随；`Tab` 进右预览（`j/k` 滚动、`/`、`n/N` 搜索，左列表可见但不响应 `j/k`），再 `Tab` 回左；Esc 逐级退出语义不变。
- **M49-2（LAYOUT-2）`:view` 固定右侧预览**：`w`/`:view` 预览固定右侧、左侧保持原 pane 目录列表；焦点默认留左侧、`j/k` 切文件右侧跟随；`Tab` 进预览行为与 M49-1 一致，再 `Tab` 返回；再按 `w` 恢复双 pane 目录列表。
- **M49-3（LAYOUT-3）配置开关**：新增 `[preview] fixed_side = true|false`（默认 `true` 固定右侧；`false` = 焦点 pane 搜索/列表 + 对侧预览的动态布局）。仅对**新打开**的 frecency/`:view` 生效，不热切换已打开会话。
- **M49-4（LAYOUT-4）布局文档**：GUIDE / SPEC / NOTES / ACCEPTANCE 四处同步 LAYOUT-1..3 决策与验收，无矛盾描述。
- **M49-5（124）命令别名**：`:gitui` 改为 `:gi`（gitui 是外部软件名）。为避免破坏脚本，`:gitui` 保留为兼容别名，`:gi` 为新主命令；help/GUIDE/README/tutor 同步。
- **M49-6（125）栏间距收窄**：`LIST_LEADING_BLANK` 从 2 空格改为约图标半宽且不超过图标宽（用 1 空格），整行高亮仍覆盖留白；左右对称。
- **M49-7（126）可视模式 D**：`v` 多选下 `D` 对选中项执行永久删除（跳过暂存、不可恢复、强确认），与 `dd` 单文件永久删除语义一致；确认沿用 yazi 风格弹窗（M46-10/M48-11）；与既有「`dd`/`DD` 永久删除」文档不冲突（新增 v+D，不改 DD）。
- **M49-8（127）`:extract` 空目录修复**：修复含显式目录条目的归档（如用户样本 micro-archives）解压后只建空目录、无文件的问题；成员路径不得重复拼接父目录；保持 zip-slip / 64MB 护栏 / `u` 可逆 / 对侧刷新。
- **M49-9（128–130）预览效率**：frecency/`:view` 快速切换时，图片/PDF 预览先展示元数据/轻量信息（不触发重栅格化）；文本/文本类仅先展示 200–300 字预览；复用既有缓存与 `PreviewRenderer`，不引入必需依赖、不改 `pick` 同源。
- **M49-10（131）预览焦点全量加载**：预览区获得焦点（`Tab` 进入）后触发异步/按需全量加载（完整文本或图片渲染）；退出焦点回到轻量态；不阻塞事件循环。
- **M49-11（132–134）焦点化复核**：复核 `:archive` 源=焦点栏/产物=对侧栏、`:extract` 源=焦点栏/目标对侧，在 M47-3/M48-6/M49-8 之后仍成立；补齐残留左栏硬编码命令。
- **M49-12（136）frecency 动态标题**：顶部路径显示 `Frecency - 高频目录/文件搜索 - ${mode} 模式[filter xxx]`，mode 为实际 `NORMAL`/`SEARCH`（大写），filter 段样式与 `:view` 搜索态一致（黄底高亮）。
- **M49-13（137）SEARCH 提示与 Ctrl+J/K**：SEARCH 模式状态栏增加「方向键上下移动」提示；评估并加入 `Ctrl+J`/`Ctrl+K` 作为上下移动别名（符合 fzf/阅读习惯，不与既有键位冲突）。
- **M49-14（138）Esc 保留过滤**：SEARCH 模式按 Esc 返回 NORMAL 但**保留**当前 query/filter；清空 query 用其它显式键（如 Ctrl+U/退格），不得再静默清空。
- **M49-15（139）NORMAL 键位调整**：删除 frecency **记录**（非文件）从 `d` 改为 `dd`；`u` 恢复被删记录（接 frecency trash）；`y` 系列改为与目录列表一致的 `yf`/`yn`/`yc`（不跳转复制路径/名称/内容）；`gi` 查找当前目录或文件所在 git 仓库并调用交互 git TUI。Esc 逐级退出与其它 Normal 键位不变。
- **M49-16 文档收尾**：GUIDE / help / CHANGELOG / tutor / ACCEPTANCE 同步本批次其余变化（命令别名、间距、v+D、预览效率、frecency 键位）。

**SIMPLIFIED**
- M49-1/2 抽出共享「右侧预览区」布局函数供 frecency 与 `:view` 共用；独立 `rvifm pick` 保持左候选/右预览不变。
- M49-3 配置仅新会话生效（用户授权：热切换成本高则直接按新会话交付，NOTES 记录）。
- M49-9 轻量预览为显示层降级：图片/PDF 不加载像素而显示魔数/尺寸/页数等元数据；文本截断有明确省略提示；全量仍走 `PreviewRenderer`。
- M49-10 全量加载可在事件循环空闲时同步重建（不引入线程），以"不卡顿"为准；记录决策于 NOTES。
- M49-12 `[filter xxx]` 仅在 query 非空时显示，样式复用 `:view` 搜索高亮 span。
- M49-15 `gi` 在非 git 仓库给可读错误、不 spawn（M48-fix 已建立口径）。
- 所有改动沿用既有 `Action`/Keymap、主题/图标与 `TestBackend` 测试路径，不引入新 TUI 框架或必需外部依赖。

**OUT_OF_SCOPE**
- 不改变 frecency 评分/候选来源/只读语义/Esc 逐级退出/Ctrl+Y·N 判定；不改变普通双 pane 目录浏览模型。
- 预览区位置不随焦点切换移动（默认模式）；动态对侧仅显式配置开启。
- 不实现 Vim 脚本/插件/FUSE；不自动执行用户文件；不 bump 版本 / tag / GitHub Release。

## M50 — 命令补全增强（2026-11-26 蒸馏 DeepSeek 分享稿；用户已确认，见 NOTES 同日条目）

> 来源：用户提供的 DeepSeek 分享对话（4 轮 Q&A）蒸馏，用户 2026-11-26 确认 5 项决策：
> ① 登记执行；② UI 复用现有 frecency overlay、高度 ≤40% 终端，不做 Tridactyl 半屏；
> ③ 采纳 shell 历史解析、默认开、优先增量读取；④ 新增 Action 但**不设默认绑定**；
> ⑤ 变量先落地裸 `%f/%F/%d/%D` + `[command] quote_expansion` 配置开关，`%"f` 引号变体本批次不做。
> 沿用「不 bump / 不 tag / 不 GitHub Release」口径。

**MUST**
- **M50-1 内部命令补全**：`:` 命令模式键入时提供补全候选：内部命令表（名称 + 功能描述）+ 使用频率（frecency `cmd` topic）。排序 = 前缀匹配优先 → frecency 分数降序 → 字母序。UI 复用现有 frecency overlay 骨架，底部满宽、高度 ≤40% 终端（候选 <5 时约 5 行，最多 12–15 行），左列命令名、右列描述，选中项用主题 `selected` token；`Enter` 执行、`Tab` 仅补全前缀不执行。内部命令元数据从内嵌 help 文本（`include_str!`）或轻量表生成，避免描述重复维护。
- **M50-2 `!` 前缀来源分离**：`:` 开头仅补全内部命令；`:!` 开头仅补全 shell 历史中的**完整命令行（带参数）**。两者共用同一 overlay 与评分/过滤逻辑，候选池按首字符决定；不改变 vim/vifm 的 `:!` 执行语义。外部候选右侧显示：已记录次数 / 「外部命令」占位（不做 PATH 主动扫描）。
- **M50-3 shell 历史解析**：新增 shell 历史读取（至少 bash `~/.bash_history`、zsh `~/.zsh_history`），配置 `[command] scan_shell_history = true`（**默认开**）；支持**增量读取**（记录文件 size/mtime/offset，只解析新增行）。完整命令行作内存补全候选并写入 frecency `cmd` topic（M58-5 起按整行；旧「只有命令名」隐私边界已由用户确认推翻）。读取失败/文件缺失静默降级；不读参数/路径入库。
- **M50-4 新 Action（无默认键位）**：新增 `Action::OpenExternalCommandLine`（字符串名 `open_external_command_line`），进入命令模式并预填 `!`；**不设置任何默认绑定**，仅在 config.toml / GUIDE 给出 `[normal] append_keymap` 示例由用户自选按键。
- **M50-5 变量引号配置**：新增 `[command] quote_expansion = true|false`（默认 `false`，与 vifm 裸变量对齐）；现有 `%d`/`%f`/`%F`/`%D` 在该开关开启时展开值自动加双引号；引号变体 `%"f` 等本批次**不做**。
- **M50-6 文档收尾**：GUIDE / SPEC / NOTES / ACCEPTANCE / 内嵌 help / config 默认模板同步；记录「不做 PATH 扫描 / 不做 execve 守护 / 不做参数补全」边界。

**SIMPLIFIED**
- M50-1 命令表从内嵌帮助文本解析（编译时 `include_str!`，运行期一次性构建），不引入新 crate。
- M50-2 外部补全候选来自历史文件（完整行）而非 PATH 扫描；评分按命令名聚合、展示完整行。
- M50-3 shell 历史文件可能有「当前仍打开的 shell 会话尚未落盘」的已知边界，写入文档说明。
- M50-4 用户自定义键位沿用既有 Action 驱动 TOML 分层；不新增模式。
- M50-5 只做配置开关 + 裸变量引号；`%"f` 变体列为后续增强，不在本批次。
- 所有改动复用既有 overlay / 双栏渲染 / 键位系统，不引入 fzf、SQLite、PATH 扫描守护进程或新必需依赖。

**OUT_OF_SCOPE**
- 不扫描 PATH 发现外部命令、不实现 `execve` 守护进程监控、不补全参数/子命令（如 `git commit` 的 `commit`）。
- 不内置 `!` 快捷键；不为补全单独写一套浮层；完整命令行持久化到 frecency（M58-5 推翻旧边界；见 SPEC M58）。
- 不 bump 版本、不推送 tag、不触发 GitHub Release。

## M52 — 预览布局策略反转（2026-11-26 蒸馏，已确认；见 NOTES 同日条目）

> 来源：用户 2026-11-26 指令，确认「理解正确」后登记。本批次**反转 M49 LAYOUT-1..3 的默认策略**；
> M49 历史条目保留不抹除，在 SPEC/NOTES/CHANGELOG 显式标注「已被 M52 取代」。
> 沿用「不 bump / 不 tag / 不 GitHub Release」口径。

**MUST**
- **M52-1 策略反转**：`[preview] fixed_side` 默认值由 `true` 改为 **`false`**，且**只作用于 rvifm 内的 `o`/`:j`/`:J` frecency 模式**。
  - `:view`（`w`）：左右双栏，**始终在对侧栏预览**（焦点左→右预览，焦点右→左预览），恢复 M34-4/M39-6 语义，不再读取 `fixed_side`。
  - `rvifm pick`（外部调用）：始终**左侧候选、右侧预览**（现状保持，不改）。
  - rvifm 内 frecency：默认**对侧预览**（焦点栏搜索/列表、对侧预览）；显式 `fixed_side = true` 时固定右侧预览。
  - 配置仅对**新打开**的会话生效，不热切换（延续 M49-3 口径）。
- **M52-2 右栏能力审计**：右侧 pane 可用快捷键/冒号命令与左侧基本一致（焦点投影 + 命令分派）；`Tab` 进入预览、`j/k` 滚动、`/`、`n/N`、`Tab` 返回的语义在两种布局下均成立；审计结果落 NOTES。
- **M52-3 全量一致性收尾**：检查并统一全部 harness 文档（SPEC/TASKS/ACCEPTANCE/STATE/PLAN/NOTES）与项目文档（GUIDE/README/CHANGELOG/内置 help/tutor）及相关代码/测试，消除 M49 遗留的「默认固定右侧」描述冲突；质量门禁全绿。

**SIMPLIFIED**
- 不改 frecency 评分/候选来源/只读语义、Esc 逐级退出、Ctrl+Y/N 判定、标题与过滤态。
- 不移除 `fixed_side` 配置键（仅改默认值与作用域），避免已有配置解析失败；显式 `true` 仍可用。
- 共享几何函数保留，但 `:view` 路径不再传入该开关；`preview_path_with` 按用途分派（`:view` 焦点感知 / frecency 按开关）。

**OUT_OF_SCOPE**
- 不改变普通双栏目录浏览模型；不引入新依赖或新 TUI 框架；不 bump / tag / Release。

## M51 — 用户实测批次 6（2026-11-26 蒸馏；IME 干扰 / 默认编辑器 / 文本识别 / 冲突弹窗）

> 来源：用户 2026-11-26 实测反馈 4 条，按 AGENTS §8 蒸馏。沿用「不 bump / 不 tag / 不 GitHub Release」口径。

**MUST**
- **M51-1 IME 过度干扰修复**：rvifm 通过 `s` 等打开新终端窗口后，在该窗口运行 vim 或任意程序时**不得**被 rvifm 的 Normal 模式周期探测强制切回英文（输入法状态是桌面全局的）。要求：启动外部窗口/挂起 TUI 时暂停 IME 强制；收到 `FocusLost` 时暂停；回到 rvifm 并收到按键 / `FocusGained` 时恢复。Esc/FocusGained 触发与 FIX-9 既有保存/恢复语义不变。
- **M51-2 默认编辑器**：内嵌 `config.toml` / `keymap.example.toml` / `opener.example.toml` 中的 `edit_text` 默认命令由 `nvim` 改为 `vim`。
- **M51-3 文本类型识别**：补齐 `.vifm`（以及 `.vim` 等配置文本）与**无扩展名文本文件**（如 `LICENSE`）的识别——扩展名表补齐 + 有界内容嗅探（无 NUL 且 UTF-8 可解码即文本），使 `text/*` opener 规则命中并调用 `edit_text`（vim），不再落到系统 opener/无反应。不引入新依赖，读取有界（≤4KB）。
- **M51-4 粘贴冲突弹窗提示**：`p`/`P` 同名冲突的阻塞确认弹窗必须显示按键提示（`y`/Enter 确认、`n`/Esc 取消、`j/k` 浏览），与删除确认的窗口底栏一致；不得只显示文件列表而没有提示行。
- **M51-5 文档收尾**：GUIDE / help / CHANGELOG / ACCEPTANCE / NOTES 同步本批次，保持 harness_check 通过。

**SIMPLIFIED**
- M51-1 暂停标志用进程内原子量，不引入桌面级监听；tmux 内无焦点事件时以「外部窗口 spawn 时暂停、收到任意按键时恢复」为准。
- M51-3 内容嗅探只读前 4KB；路径不可读/二进制时回退既有分类，不改变 `pick` 与预览同源。
- 所有改动沿用既有键位/主题/TestBackend 测试路径，不引入必需外部依赖。

**OUT_OF_SCOPE**
- 不移除「可执行文件 Enter 仅提示」特例；不把外部编辑器作为必需依赖；不改变 frecency/撤销栈/归档只读边界。
- 不 bump 版本、不推送 tag、不触发 GitHub Release。

## M53 — 标签栏对齐、归档 VFS 预览与预览性能（2026-11-26 蒸馏，已确认）

> 来源：用户 2026-11-26 需求，确认「理解正确」且明确：① `r` = 删除当前条目的 frecency bookmark/mark 记录；
> ② 归档内 `l`/Enter 允许系统 opener 打开**临时只读副本**。沿用「不 bump / 不 tag / 不 Release」。

**MUST**
- **M53-1 标签栏全路径**（TAB-UX-1 起未命名标签改为短路径：basename / 同名 `parent/basename` 消歧；具名仍显示 `:tabname`）：标签标题 `[序号:名称]`，随焦点切换同步更新；路径用 `/` 分隔，归档/远端用既有 `host:inner` / `remote:path` 显示；溢出滚动沿用同一几何。
- **M53-2 标签状态持久化**：`:tabname <名>` 修改的标签名**持久化到会话**并在重启后保持（无参清除）；各标签**右侧 pane 的当前活动项（location + cursor）**记录并在重启后恢复；会话结构增字段须 `#[serde(default)]` 保持向后兼容。
- **M53-3 归档 VFS 预览/打开**：归档虚拟目录内文件支持 `w` 预览；`l`/Enter 将该成员解到**临时只读副本**并交系统 opener 打开；不写归档内，临时副本登记清理（复用 temp_opens），大成员沿用 64MB 护栏。
- **M53-4 frecency NORMAL 提示与 r 键**：NORMAL 底部提示显示**全部**可用键位及说明（至少 `dd`/`u`/`yf`/`yn`/`yc`/`gi`/`e`/`w`/`l`/`Tab`/`Esc`）；新增 `r` 删除当前光标条目的 frecency bookmark/mark 记录（与 `dd` 同源 Remove 墓碑），不删对应文件。
- **M53-5 文本预览**：快速态文本按**行**截取至少 36 行（至少充满预览区），替代 M49-9 的 300 字截断；排查并修复小文本文件（如 JOURNEY.md）预览卡顿（有界读取 + 缓存，避免每帧重复解析/高亮）。
- **M53-6 foot 原生图片预览**：修复 tmux/foot 下被强制 halfblocks（马赛克）的问题——仅在实际未启用 passthrough 时降级；启用 passthrough 时走 `ratatui-image` 协议探测；保留 M50 启动性能修复（不在无 passthrough 环境阻塞查询）。
- **M53-7 大归档误提示**：`.deb`（及同类）不再提示「归档较大」——补 `dpkg-deb -c` / `ar t` 外部列目录回退；列表场景避免 64MB 护栏误伤；成员数/输出上限保留。
- **M53-8 真异步/防抖预览**：快速 `j/k` 导航时不生成中间预览（避免卡顿），停下后再渲染最终目标（图片仍完整预览）；用目标路径 + 稳定时间戳/生成序号实现，不引入新线程或必需依赖。
- **M53-9 文档收尾**：GUIDE / help / CHANGELOG / SPEC / ACCEPTANCE / STATE / PLAN / NOTES 同步；质量门禁全绿、未发版。

**SIMPLIFIED**
- M53-2 右栏恢复仅当前活动项（location + cursor），不持久化完整 cursor_memory（保留内存态语义）。
- M53-3 临时副本放在系统临时目录，退出时尽力清理；系统 opener 失败给可读提示。
- M53-5 缓存仅内存态（路径 + mtime + size 键），与 ArchivePreviewCache 同模式。
- M53-6 以 tmux `allow-passthrough` 判定 + 显式 env 覆盖实现，不做全局桌面焦点监听。
- M53-8 防抖阈值约 120–200ms；不引入新 TUI 框架。

**OUT_OF_SCOPE**
- 不写入归档内成员；不做嵌套归档递归浏览；不引入 fzf/SQLite/新必需依赖。
- 不 bump / tag / GitHub Release。

## M54 — vifm z 系列快捷键（2026-11-26 蒸馏，按顺序执行）

> 范围决策：内置 `za/zo/zm`（隐藏文件）、`zR/zM/zO`（过滤器临时重置/恢复）、`zt/zz/zb`（视口定位）；
> 不内置 `[z / ]z / zj / zk`（兄弟目录跳转，仅 keymap 示例）。只 Normal 模式生效，
> 不覆盖其它模式的 z 语义。沿用不发布口径。

**MUST**
- **ZKEY-1 声明/实现排查**：扫描 GUIDE/help/Keymap 默认表/Action 枚举，列出「文档或键位表声明但按下去无效果」的键，判定 handler 缺失 / 未注册 Resolver / 文档错误，在 NOTES 写「声明 vs 实现」对照表（修复/移除文档/defer）；本轮只修 z 系列，非 z 系列登记后续。
- **ZKEY-2 隐藏文件**：`za` 切换、`zo` 显示、`zm` 隐藏；与 `:set showhidden` / 现有 `show_hidden` 共享**同一状态源**，不引入第二份开关；切换后光标尽量保持原文件或最近可见邻居；状态栏轻量提示（`hidden: on/off`）。
- **ZKEY-3 过滤器重置**：`zR` 保存当前过滤器状态（含隐藏规则与永久过滤器）为**会话内临时快照**并临时全部可见；`zM` 恢复该快照（无快照给轻量提示、不报错）；`zO` 清空永久过滤器（不动隐藏开关）。快照不写配置、退出不保留。
- **ZKEY-4 视口定位**：`zt`/`zz`/`zb` 将光标文件置于视口顶部/中央/底部，**不改变光标索引**；尊重 `[ui] scrolloff`（无则新增，默认 0，zt/zb 计算时扣除）；条目不足一屏时无视觉变化但不报错。
- **ZKEY-5 注册与文档**：Keymap 默认表注册 9 个两键序列并保证 Resolver 识别；GUIDE 列出语义与「受 scrolloff 影响」，明确不内置 `[z/]z/zj/zk` 并给自定义示例；ACCEPTANCE 补 ZKEY-2..4 手工验收；NOTES 记录取舍理由。

**SIMPLIFIED**
- 光标保持策略：优先原文件，消失时取最近可见邻居（不做复杂历史栈）。
- `scrolloff` 仅 zt/zb 使用；普通 j/k 滚动行为不变。
- 两键序列复用既有 Keymap Resolver，不新增输入模式。

**OUT_OF_SCOPE**
- 不内置兄弟目录跳转；不引入 Vim 脚本/插件；不 bump / tag / Release。

## M57 — `rv help` 外部入口收敛（2026-11-26 蒸馏，已确认）

> 用户确认：移除 `rvifm help` 子命令（外部入口），帮助只在应用内执行。
> 沿用「不 bump / 不 tag / 不 Release」口径。

**MUST**
- 从 `src/main.rs` 移除 `help` 子命令分派与 usage 中的外部入口；`app::help_text()` 仅保留给应用内 `:help` 覆盖层与查看器使用。
- 同步内置 help / GUIDE / CHANGELOG / ACCEPTANCE / TASKS / STATE / NOTES，移除「`rvifm help` 可单独输出帮助」等外部入口描述。
- 集成测试不再断言 `rvifm help` 子命令；`--version` / `--help` 冒烟不变。

**OUT_OF_SCOPE**
- 不改变应用内 `:help` 的不透明覆盖层、`/` 搜索与查看器语义。
- 不 bump / tag / Release。

## M55 — frecency 搜索态区分与实时递归模式（2026-11-26 蒸馏，已确认）

> 用户确认按编号执行 M55。沿用「不 bump / 不 tag / 不 Release」口径。
> 链接讨论结论：列表保持无边框；改为**输入行加边框 + 光标 + 标题带 query** 区分 Normal/Search，
> 避免用户在 Normal 下误以为处于搜索态；`O` 递归模式复用 `:find` 遍历后端、后台流式扫描、
> 增量子串过滤，不替代 `:find`。

**MUST**
- **M55-1 搜索态视觉区分**：frecency 面板输入行在 Search 态加边框与闪烁/可见光标、标题带当前 query；Normal 态明确区分（无输入框光标/边框提示）；**列表区保持无边框**（不引入列表边框）；`j/k` 语义不变。
- **M55-2 递归扫描后端**：`O` 在 frecency/Normal 下触发实时递归文件查找；复用 `:find` 的目录遍历与 ignore 规则；后台线程 + channel 流式产出；深度上限 20、条目上限 5 万护栏，超限在状态栏提示；不写 frecency redb、不改 `global_tick`。
- **M55-3 递归交互**：维护 `all_entries` / `filtered_entries`，输入时对已扫描条目做**增量子串过滤**（不做评分）；状态栏显示 `scanning: N` / 最终总数；Enter 跳转选中项并记为一次真实 cd/打开（走 `record` 唯一写入入口）、Esc 退出；`O` 不替代 `:find`（`:find` 保持原语义）。
- **M55-4 文档与验收**：GUIDE/help/ACCEPTANCE/NOTES 同步；记录 `O` 与 `:find` 关系、护栏取值、搜索态视觉方案；质量门禁全绿，未发版。

**SIMPLIFIED**
- 过滤只做大小写不敏感子串匹配，不做模糊评分/正则。
- 扫描结果仅内存，不写盘、不进 frecency 直到用户真实选中跳转。
- 光标渲染复用既有输入行绘制路径，不新增独立 TUI 引擎。

**OUT_OF_SCOPE**
- 不引入 fzf 二进制/外部 walker 依赖；不递归进归档内部；不 bump / tag / Release。

## M56 — 向导模式（tutor 重构，2026-11-26 蒸馏，已确认）

> 用户确认：标题优选「向导模式」；成就徽章纳入本批；进度与版本解耦。
> 沿用「不 bump / 不 tag / 不 Release」口径。共 12 任务，按依赖顺序执行。

**MUST**
- **M56-1 术语统一**：tutor 在 UI 标题、GUIDE/help/命令描述中统一称「向导模式」；`:tutor` 命令保留。
- **M56-2 首次自动进入**：仅当启动时**未读取到任何配置文件**视为首次打开，自动进入向导；已有配置则正常进目录浏览。
- **M56-3 对话框几何**：向导不再全屏，改为宽/高各占终端 80% 的欢迎对话框；终端 ≤40 列或 ≤10 行时自动降级为全屏（避免过小不可读）。居中显示。
- **M56-4 底部进度状态栏**：对话框底部更高状态栏，显示欢迎提示（可学习全部功能、`:tutor` 可再次进入）与总体进度 `模块 N/M 功能点 A/B 已掌握本系统 X% 的功能`；进度带边框进度条。
- **M56-5 搜索实时更新**：`/` 搜索输入即时过滤，无输入时显示全部条目（Edit-as-you-type，不按 Enter 才生效）。
- **M56-6 错题过滤修复**：进入**有记录**的模块时只显示错题，且编号与此前保持一致（不能被重排）；无记录模块显示全部。
- **M56-7 模块完成提示**：模块全部结束后显示 `Enter=继续学习其它模块`，按 Enter 退出当前学习并执行 `:tutor`（回模块列表）。
- **M56-8 100% 模块重入**：已 100% 模块再次 `l`/Enter 进入时提示「本模块已全部掌握，重置后将重新显示所有条目。是否重置？」；取消不进入，确定则重置该模块进度后重新学习。
- **M56-9 进度持久化跨版本**：进度数据与 rvifm 版本解耦；条目被移除/重命名时按**稳定字符串 ID**忽略未知 ID，不报错、不丢失其它进度；旧格式（按索引）能优雅迁移或忽略。
- **M56-10 同步机制**：在 `docs/NOTES.md` 记录「向导条目 ↔ ACCEPTANCE 验收项映射表」；新增规则：ACCEPTANCE 变更时必须检查向导条目是否需同步（文档职责边界 + harness_check 校验）。
- **M56-11 成就徽章**：完成首个模块 🏅「初窥门径」；全部模块 100% 🏆「rvifm 大师」；零错题通过 ⭐「完美通关」；状态栏角落显示小图标。
- **M56-12 文档与验收同步**：GUIDE/help/ACCEPTANCE/CHANGELOG/STATE/PLAN/NOTES 同步；质量门禁全绿，未发版。

**SIMPLIFIED**
- 对话框进度条为单条文本进度条（带边框），不引入新绘图引擎。
- 进度文件沿用现有格式，以字符串 ID 为主键扩展，兼容旧索引文件（忽略未知项）。
- 徽章仅状态栏图标展示，不解锁额外功能。

**OUT_OF_SCOPE**
- 不引入外部教程引擎/网络内容；不 bump / tag / Release。

## M58 — 命令补全增强（2026-11-26 蒸馏，用户已确认）

> 推翻 M50 的边界决策「只读取命令名、不读参数/路径」→ 改为读取**完整命令行**作为补全候选
> （用户 2026-11-26 确认接受隐私文档改写）。沿用不 bump / 不 tag / 不 Release。

**MUST**
- **M58-1 补全浮层**：标题增加 `Space=选定到输入栏` 提示；内置命令描述**始终显示**；输入时**实时过滤**候选（不按 Tab 才刷新）。
- **M58-2 光标闪烁**：命令行输入行显示闪烁光标（复用事件循环 tick，不引入新线程）。
- **M58-3 Space 选定**：补全浮层中按 Space 将当前候选定到输入栏（含参数占位），可继续编辑。
- **M58-4 Tab 循环三 bug**：①在可用空间内尽量显示全部候选、超出显示滚动条；②循环到不可见项时自动滚动使其可见；③选中索引变更时同步更新描述文本（索引与描述同源）。
- **M58-5 外部命令策略**：补全候选读取 shell 历史的**完整命令行（含参数/路径）**，不再只读命令名；frecency `cmd` 写入口径与隐私文档同步改写。
- **M58-6 多行外部命令**：在顶部/预览区显示多行命令内容，避免单行截断。
- **M58-7 返回码提示**：外部命令执行完成后在状态栏显示返回码，成功/失败可辨。
- **M58-8 `rvifm cmd` 外部入口**：新增独立调用（对标 fzf Ctrl+R）；`rvifm pick` 仍保持纯只读，不写 redb/不更新 `global_tick`。
- **M58-9 文档与验收**：GUIDE/help/CHANGELOG/ACCEPTANCE/STATE/PLAN/NOTES 同步，质量门禁全绿，未发版。

**SIMPLIFIED**
- 光标闪烁由渲染层按事件循环 tick 推导，不新增后台线程。
- `rvifm cmd` 复用 `pick` 的只读选择器框架，仅新增命令行来源与输出。

**OUT_OF_SCOPE**
- 不引入 fzf 二进制；不修改 `record` 唯一写入红线；不 bump / tag / Release。

## M59 — 预览与归档 VFS 体验修复（2026-11-26 蒸馏，用户已确认）

> 用户确认：拆分登记；`r` 只清 bookmark/mark、保留条目与分数并可由 `u` 恢复；
> frecency `Tab` 固定进/出预览；图片协议允许默认后台查询。沿用不发布口径。

**MUST**
- **M59-1 预览同源**：`rvifm pick` 改用 TUI 预览渲染链（保持只读）；锁定 frecency / `w`/`:view` / 归档成员同源测试。
- **M59-2 归档预览导航**：archive 成员的 `w` 预览 j/k 可滚动、`Tab` 可进/出预览（修 `activate_viewer` 对 archive 取 `preview_path()=None` 导致 `line_count=0`）。
- **M59-3 归档预览高亮**：确认临时副本保留成员扩展名，语法高亮与常规文本一致。
- **M59-4 归档 opener**：归档成员 `l`/Enter 改走 `opener::open_with_layers`（现为 `system_open`，绕过 `[opener]`/`[open]` 规则）。
- **M59-5 快速预览行数**：`max(36, 视口可见行+10)`，保证充满预览区。
- **M59-6 卡顿与二进制闪现**：渲染 committed `viewer.path`；缓存命中零克隆；按视口读取/高亮；复用 Highlighter。
- **M59-7 预览焦点视觉**：预览获焦时蓝色边框（沿用 theme `focused_border`）+ 明显高亮。
- **M59-8 frecency Tab**：`Tab` 固定进/出预览；左右栏切换改由其它键承担（用户确认保留 Tab 进预览）。
- **M59-9 r/u 语义**：`r` 仅清 keyword/mark（保留条目与分数），带确认；`u` 连 keyword 一起恢复；不新增 redb 写入口。
- **M59-10 文档与验收**：GUIDE/help/SPEC/ACCEPTANCE/STATE/PLAN/NOTES 同步 + 质量门禁。

**OUT_OF_SCOPE**：不写归档内成员；`pick` 不写 redb；不 bump / tag / Release。

## M60 — 真异步预览架构（2026-11-26 蒸馏，用户已确认）

> 依赖 M59；generation token 同时解决快速导航中间态与图片加载卡顿。

**MUST**
- **M60-1** `preview_tx/rx` + `preview_generation` 后台 worker，事件循环只接受 generation 匹配的结果。
- **M60-2** 文本读取/切行/高亮移入 worker；缓存改引用/Cow，消除整文件克隆。
- **M60-3** 图片解码移入 worker（UI 线程只做协议编码）；快速切换不渲染中间图片。
- **M60-4** 归档列目录、Office、PDF 缓存未命中移入 worker。
- **M60-5** 性能验收 + 文档 + 门禁；不 bump / tag / Release。

**SIMPLIFIED**：不新增异步运行时，复用 `std::thread` + `mpsc`（与 git/jobs 同源）。

## M61 — 大文本视口虚拟化（2026-11-26 蒸馏，用户已确认）

> 用户确认：自建 `memmap2` 视口读取器（不引 `vix-large-file`/`qem`）；阈值 **1MB**；
> 远端大文件仅预览元数据。沿用不发布口径。

**MUST**
- **M61-1** 新增 `[preview] virtual_text_threshold`（默认 1 MiB）与 `src/viewport.rs`（mmap + 稀疏行检查点 + 视口按需读取，纯只读）。
- **M61-2** 工作线程对超阈值文件不再 `read_to_string` 全量，仅判定 hex/估算行数；AppState 持有视口读取器。
- **M61-3** 渲染层对大文件走视口行，取消「快速截断→聚焦全量」两步；小文件保持现状。
- **M61-4** `Highlighter` 跨视口状态尽力而为（准确性可让步，流畅性优先）。
- **M61-5** 远端大文件仅元数据提示，不下载、不写回。
- **M61-6** 文档/验收/门禁。

## M62 — 图片缩放与编码流水线（2026-11-26 蒸馏，用户已确认）

**MUST**
- **M62-1** 新增 `fast_image_resize`（默认 `Nearest`，可选 `Box`），在 worker 内把解码图缩到目标像素。
- **M62-2** resize 结果交 UI 只做协议编码；缓存已编码结果（path+mtime+size+视口尺寸）。
- **M62-3** 文档/验收/门禁。

## M63 — 其它预览增强（2026-11-26 蒸馏，用户已确认）

**MUST**
- **M63-1** 目录树预览缓存（不再每帧 `build_tree_entries` 重扫）。
- **M63-2** 新增可选 `pdf-rust` feature 引入 `karet-pdf`：文本仍先行，视觉路径优先纯 Rust 栅格化；默认构建不含该依赖。
- **M63-3** JSON 折叠缩进 / Markdown 弱化标记的轻量结构化预览。
- **M63-4** 二进制 hex 已有，仅记录「文件头语义注释」为 deferred（低优先）。
- **M63-5** 文档/验收/门禁。

## M64 — 向导修仙境界分级（2026-11-27 蒸馏，用户已确认）

> 用户确认：11 级（入门→真仙）；符号+中文界面；筑基严格绑定 `core_nav` 完成；
> 每级再分初期/中期/后期/圆满；境界只在学习进度栏展示；`tutor_meta` 模块置顶，
> 首次进入先学使用方法。沿用不发布口径。

**MUST**
- **M64-1** 纯函数 `tutor_rank(progress)`：11 级 + 四小阶段；筑基需 `core_nav` 全部掌握；真仙需 100% 且无错题。
- **M64-2** 学习进度栏显示 `符号 境界[小阶段]`（中文），模块列表不显示。
- **M64-3** `tutor_meta` 移到内嵌模块表首位（列表第一个、首次默认光标 0 即它）。
- **M64-4** 文档/验收/门禁，未发版。

**OUT_OF_SCOPE**：不改进度文件格式；不新增依赖；不 bump / tag / Release。

## M65 — 境界起点改名与 CI 跨平台修复（2026-11-27 蒸馏，用户已确认）

> 用户确认：境界第 0 级由「入门」改为「入门」（能打开软件即算入门）；
> 修复 GitHub CI `test (windows-latest)` 失败，并检查其它冲突。沿用不发布口径。

**MUST**
- **M65-1** 境界 0 级改名「入门」（符号 `○` 不变），全量同步代码/文档/测试/验收。
- **M65-2** Windows CI：含 `std::os::unix::fs::PermissionsExt` 的测试加 `#[cfg(unix)]` 门禁。
- **M65-3** macOS CI：修正 4 个长临时路径导致的平台相关渲染断言（tab 可见项、过滤指示、查看器标题）。
- **M65-4** 文档/验收/门禁，CI 三平台跑绿，未发版。

## M66 — tutor_meta 与安全提示完善（2026-11-27 蒸馏，用户已确认）

> 用户确认：改写现有 3 项（保持 102 项）；「重要的事说三遍」；`Ctrl+Q` 明确 `:tutor` 重进；
> 14 个模块 TOML 的「导师模式」统一为「向导模式」。沿用不发布口径。

**MUST**
- **M66-1** `tutor_meta` 前三项加入三遍安全提示：向导期间的文件操作是**真实操作**，练习务必小心。
- **M66-2** `tutor_exit.expected` 明确 `Ctrl+Q` 退出后可 `:tutor` 重新进入。
- **M66-3** `tutor_meta` 其余项同步最新语义（错题仅显示且编号不变、模块完成 `Enter` 回列表、`Tab` 进预览）；14 个 TOML 统一「向导模式」称谓，稳定 ID 不变。
- **M66-4** 文档/验收/门禁。

## M67 — 向导沙箱（2026-11-27 蒸馏，用户已确认）

**MUST**
- **M67-1** 新增沙箱目录 `std::env::temp_dir()/rvifm-tutor/{left,right}`，跨平台；进入 tutor 会话时若不存在则创建。
- **M67-2** 初始化样例文件（文本/Markdown/JSON/二进制）于左右两目录。
- **M67-3** 进入 tutor 会话时左 pane 定位 `left/`、右 pane 定位 `right/`，焦点左。
- **M67-4** 沙箱内操作**不写 frecency**（路径前缀排除 `record`），但**保留撤销栈**以便练 `u`；会话恢复遇已清理路径时重建。
- **M67-5** 文档/验收/门禁。

## M68 — 全面审计与漂移治理（2026-11-27 蒸馏，用户已确认）

**MUST**
- **M68-1** 修正 README：vifm `:view` 有内建文本/目录快速预览（富格式/图片才依赖外部工具）；13 模块 100 项 → 14 模块 102 项。
- **M68-2** 更新 NOTES 向导↔ACCEPTANCE 映射表至 M66–M68；harness 规则 9 校验 README/GUIDE/help 无过期数字与错误 vifm 表述。
- **M68-3** 功能列表/快捷键/使用手册/tutor 条目一致性扫描并修正发现项。
- **M68-4** 文档/验收/门禁 + CI，未发版。

## M69（已被 M109 取代：内建 :diff 全删，仅保留历史索引）
**本节要求已作废**：内建 `:diff` overlay 于 M109 全删，专业 git 操作由 `gi`/`:gi` 外部工具承载；保留本节仅作历史索引，执行时以 M109 为准。

## M70（已被 M109 取代：内建 :diff 全删，仅保留历史索引）
**本节要求已作废**：内建 `:diff` overlay 于 M109 全删，专业 git 操作由 `gi`/`:gi` 外部工具承载；保留本节仅作历史索引，执行时以 M109 为准。

## M71（已被 M109 取代：内建 :diff 全删，仅保留历史索引）
**本节要求已作废**：内建 `:diff` overlay 于 M109 全删，专业 git 操作由 `gi`/`:gi` 外部工具承载；保留本节仅作历史索引，执行时以 M109 为准。

## M72 — :diff 实测修复（2026-11-27 用户实测，已确认问题）

**MUST**
- 状态栏快捷键提示放进真正的 status area，不覆盖左右 pane 边框/内容。
- 打开 `:diff` 即异步加载当前光标文件的补丁（不等 `Tab` 进右栏）；过期 generation 结果不得永久把路径留在 pending。
- 补丁区标题只显示路径与视图标记，状态消息只进状态栏，不再串入标题。

## M73 — 界面交互一致性（2026-11-27 蒸馏，用户已确认）

**MUST**
- 顶部标签底色比路径行更深一档，避免连片（主题派生、不破坏纯函数测试）。
- 失焦 pane 的选中项用浅灰底而非反显/残留高亮；可视选区同步判焦点。
- 预览获焦不再叠加第二层蓝框，改为直接给现有 pane 边框上蓝色焦点样式。

## M74 — 向导提示与遮罩（2026-11-27 蒸馏，用户已确认）

**MUST**
- prompt/expected 长文本按面板宽度换行/截断，不被底部键位提示覆盖。
- `:tutor` 列表对话框不整帧 Clear：只清对话框矩形并用不透明底色填充，保留双栏上下文；确认弹窗同口径。

## M75 — frecency 交互与算法对齐（2026-11-27 蒸馏，用户已确认）

**MUST**
- Normal `/` 只进入 SEARCH 且保留 query；`c` 清空并进入 SEARCH；底部只有一个 `/`。
- 删除 `BookmarkOnly` 兜底：无匹配的书签不再无条件显示；对齐上游 keyword 命中优先但需真实匹配。
- Normal `v` 多选（范围高亮 + 批量 dd/u）。
- 搜索输入框改为无边框/无标题、只显示 `/{query}`（参考 `pick`）。

## M76 — frecency 数据与预览策略（2026-11-27 蒸馏，用户已确认）

**MUST**
- 清理 **frecency 存储中 path 以 `/tmp/` 开头的记录**（不是删除本地临时文件）。
- `l`/Enter 真实跳转后按 topic 写 record；`r` 清 keyword、`u` 同步恢复 keyword/整条删除并保留分数。
- 条目右侧显示评分；新增 `[preview] frecency_preview`（默认 false），`w` 在 frecency Normal 开启预览。

## M77 — tutor 进度与徽章修正（2026-11-27 蒸馏，用户已确认）

**MUST**
- 移除 🏅/🏆/⭐ 徽章，只保留修仙境界；进度条充满状态栏容器并作为进度文字背景，去掉右侧数字进度。
- 面板右侧计数改为「已掌握总数 / 模块完整条目数」（来自持久化进度），不再用本次 session 子集/本次作答数。
- 进入有记录模块只显示**错题 + 未学习**、排除已掌握，并保持原模块编号；skipped 清空但仍有未见项时不得回退显示全部；全掌握仍走重置确认。

## M78 — 默认 opener / IME / 命令描述修复（2026-11-27 蒸馏，用户已确认）

**MUST**
- 生成配置与 `Config::default()` 内置 `vim %s` 文本规则（缺 vim 仍回退系统 opener）。
- IME 防御性修复：补齐输入模式、force 前保存、恢复失败保留 saved、所有事件恢复、`suspend_execute` 成对 suspend/resume，加 trace 日志。
- 拆分 `:tabnew`/`:tabclose` 等合并帮助行，解析全部 `:name`；内部命令空描述不再回退「文件/路径」。

## M79 — git 状态列缓存失效修复（2026-11-27 用户实测，已确认）

**MUST**
- git 写操作（a/A/d/c/p/P / hunk discard）后清空 `git_cache` / `git_pending` / 时间戳缓存。
- git 目录状态缓存加 TTL（默认 3 秒）；超时由 `sync_status_trigger` 重新查询，不依赖 watcher 感知 `.git`。
- 文档/验收/门禁，未发版。

## M80 — 焦点样式重做（2026-11-26/27 用户纠正，已确认）

> 用户纠正：M73 对「标签调暗/失焦灰底」的理解有误，全部撤销。

**MUST**
- 焦点标签用主题选中背景色（偏白）+ 文本反色，与焦点栏路径标题背景区分；非焦点标签保持普通样式。
- 左右栏/预览区焦点通过标题栏 + 边框明暗变化标记；选中项背景同源，失焦侧更浅。
- 预览区改为与目录栏同风格标题栏 + U 型边框（左/右/下，顶部开口由标题承担），边框色与标题栏同色；不再叠加第二层蓝框。

## M81 — 焦点样式细调（2026-11-27 用户实测，已确认）

**MUST**
- 非焦点标签无背景、文字统一白色；焦点标签白底黑字反色。
- 预览获焦时对侧目录栏标题栏走失焦样式；左右目录栏焦点语义同步。
- 预览标题栏下方绘制完整方框（不再 U 型三边），边框用 `:diff` 弹窗同一套 `pane_border_style`，失焦为灰色。

## M82（已被 M109 取代：内建 :diff 全删，仅保留历史索引）
**本节要求已作废**：内建 `:diff` overlay 于 M109 全删，专业 git 操作由 `gi`/`:gi` 外部工具承载；保留本节仅作历史索引，执行时以 M109 为准。

## M83 — 文本预览两段式消除（2026-11-27 蒸馏，用户已确认）

**MUST**
- 文本不再「快速截断→获焦全量」：始终视口渲染 + 始终语法高亮（对齐本机 vifm `batcat --color=always -n --line-range=:200`）。
- `/` 查询不关闭语法高亮，改为叠加黄底；高亮缓存 key = `(path,mtime,size)`；扩展名优先 shebang。
- `G` = `line_count - 视口高度`；缺失文件首行只显示「文件不存在」，抑制二进制/不可读面板。
- 小文件也走轻量视口/`Arc` 缓存，避免每帧整文件 clone/逐行分配。

## M84 — 归档成员打开对齐（2026-11-27 蒸馏，用户已确认）

**MUST**
- 归档成员 `l`/Enter 与物理文件同一路径：`text_like` 且 `terminal_in_new_window` 时新窗口打开；否则 pending_external；成功后 `record_file_open`。

## M85 — 图片流水线（2026-11-27 蒸馏，用户已确认）

**MUST**
- `ThreadProtocol` 把 resize+encode 移出 UI 线程；图片 job 独立 generation；缓存矩形含坐标；修复 pending 卡死。
- 像素上限默认贴近 vifm（预缩放最长边 1600，宽度由预览 pane 约束）；显式 `Nearest`；协议查询提供开关（`image_protocol_query`，超时数值由 ratatui-image 固定不暴露）。
- **OUT_OF_SCOPE（2026-11-27 范围收缩；2026-12-20 用户裁决放弃）**：磁盘缓存已编码协议——ratatui-image 不公开编码字节，除非 fork 或自写编码器；曾登记为 M85-1b deferred，已取消（无成熟稳定的开源磁盘缓存方案，见 NOTES「M85-1b 取消」）。

## M86 — test.md 实测反馈批次（2026-11-28 蒸馏，待用户确认）

来源：`/home/dlt/Downloads/test/test.md`（基于本地 debug 二进制 `/home/dlt/Source/rvifm/target/debug/rv`）。

**MUST**
- **预览/`:view`**：`.json` 不再误判二进制；按本机 vifm `vifmrc` 的 `text/*` 定义覆盖全部文本类型（含无扩展名场景）；`:view` 标题简化为「路径 · 预览」（对齐 frecency 清爽模式）；归档/大文件不再用 `size/80` 估算行数与「已截断」提示（实测 11MB zip 显示 `1/11692098`，实际仅 292 行）。
- **frecency**：SEARCH 标题为带边框输入框，显示关键词 + 闪烁光标，边框随焦点/失焦与其它组件同步；预览禁用逻辑分场景——rvifm 中对侧保持原面板、不被空白遮罩覆盖，frecency 保持 popup 置顶且原 tab 焦点快捷键失效，`w` 激活预览栏；独立 `pick` 搜索框充满 popup 为单栏，`w` 进入阅览双栏。NORMAL 多选后 `d` 删除（与目录列表一致）、`dd` 仅删当前条目。核实并修复：`l`/Enter 打开的条目未追加统一库/file（无返回状态时打开前异步记录）；`r` 仅移除 bookmark 不删条目，`u` 应恢复移除的 bookmark。
- **git diff**：复核 `|` 全屏对照未生效（左半空白、右半显示左栏、原右栏出屏）；若布局无法修复，改用 popup 覆盖原 diff 内容的对照方案（用户建议）。
- **tutor**：去「学习进度/实际进度」间小圆点改空格；不同境界图标按级别着色（自行参考设定）；底部快捷键提示移入进度方框底部（不再压框线）；去掉进度条；tutor 外框统一为焦点样式；学习进度去边框、顶部用一条分割线与上方分隔，获奖标题置于分割线下方左对齐（评估推荐）；长提示自动换行时不再覆盖按钮提示，提示区与按钮区间加竖线分隔并右移。
- **archive**：`:archive` 产物应落在焦点 pane 选中文件 → **对侧 pane**；核实并修复「又生成到同侧」。
- **多选**：`t` 标记条目需可见高亮；`d`/`D` 对 `t` 多选条目触发删除（与目录列表一致）。
- **V 键**：删除 `V` 快捷键（`v` 已覆盖可视模式；与 SPEC M24-3「行可视」声称互斥的漂移一并清理）。
- **粘贴冲突**：同路径粘贴提供 `rename` / `skip` / `skip all`；异路径粘贴在此基础上增加 `append the tail` / `overwrite` / `overwrite all`。

**OUT_OF_SCOPE / 决策**
- 用户确认 `V` 无实际用途 → 移除；保留 `v` 单一可视模式，SPEC M24-3 / ACCEPTANCE M24-3 的「V 行可视」口径同步修正。
- tutor 获奖标题位置由本批次自决：分割线下方左对齐（不压线，避免视觉抖动）。

## M87 — 命令补全对齐 fzf/frecency（2026-11-28 蒸馏，待用户确认）

**MUST**
- 按 `:` 直接进入命令补全模式，自带顶部输入框；模式默认为 SEARCH；`Esc` 进入 Normal，Normal 下 `Esc` 退出补全模式。
- 数据源：输入首字母为 `!` 时使用外部命令列表，否则内部命令列表；SEARCH 态实时过滤，默认选中第一项。
- 导航对齐 fzf：移除 `Tab` 作为补全导航键；↑/↓ 与 `Ctrl+j`/`Ctrl+k` 上下移动列表（两种模式都可用）。
- Normal 态补齐 `j/k/gg/G/yy` 等导航/复制；外部命令列表（数据源为 `!`）评估并引入 `dd`/`u` 等记录删除/恢复能力（内部命令列表不支持且不可用）。
- 选定操作（用户 2026-11-28 拍板）：**有匹配项时** `Enter` = 把选中项填充到 `:` 命令输入区（可再次编辑后回车执行），`Ctrl+Enter` = 直接执行选中项；**无匹配项时**两者均直接执行当前输入内容。
- 外部命令历史**只记录执行成功的命令**（用户 2026-11-28 拍板）；核实当前行为，若失败/取消路径也会记录则改为成功后记录，使 Normal 态仅用于偶发删除误输外部命令。

## M88 — 长文件名省略策略（2026-11-28 蒸馏，用户要求调研后执行）

**调研结论（主流 TUI 文件管理器）**
- ranger：`linemode filename` 以 `<basename>...<size>` 呈现，`unicode_ellipsis` 控制 `...`/`…`；列宽由 `column_ratios` 固定，文件名在自身列内截断，不挤占大小列。
- vifm（本机 `vifm-help.txt:4753-4763`）：超长文本用 Unicode 省略号；pane 标题过长时活动栏左侧截断、非活动栏右侧截断，可用 `l`/`r` 强制方向。
- 结论：文件名应在**固定宽度的名称列内**截断并加省略号，大小/时间列保持固定，不给文件名让位。

**选定方案**
- `clip_name` 改为预算不足时**中间省略 + 保留尾部扩展名链**（如 `学习观 从感觉懂了到真正学会 B5.pdf.md5` → `学习观 从…B5.pdf.md5`），扩展名链按连续 `.<alnum>` 后缀识别（最多保留末 2 段），确保 `.pdf.md5`/`.tar.gz` 可辨。
- 极小预算（`<=1`）退化为尾部字符，不输出单独省略号；纯 ASCII 超长名同样适用。

**MUST**
- 名称列按预算截断并加 `…`，不再直接 `chars().take(budget)`；属性/大小/时间列宽度不变。
- 新增 `clip_name` 纯函数单测（含 CJK、`.pdf.md5`、极小预算）。
- GUIDE/help 同步省略策略；验收与门禁通过。

## M89 — 多选模型统一：v 选择 → t 提交标记 + J/K 标记移动（2026-11-28 蒸馏，待用户确认）

**调研依据**
- 本机 vifm `vifm-help.txt:824`：visual 模式下 Normal 键「作用于已选条目」；`t` 在 Normal 下是 toggle 当前文件标记（:623）；`av`/`Ctrl-G` 提供 append/remove/invert 选区编辑；count 走操作符（`d[count]j`）。
- yazi：`Space` toggle 当前项并自动下移一项；非连续多段 = `v` 选段 → `Space` 提交 → 移动 → 重复（官方讨论 sxyazi/yazi#1581）。
- ranger：`Space` 离散标记、`V` 连续 visual、`J/K` 仅半页移动；vim 只支持单一连续 visual，无 `J/K` 选择键。

**MUST**
- Normal `t`：保持现状（开关当前条目标记）。
- Visual `t`：把当前 visual 区间提交/翻转到焦点栏 `tags` 集合——区间内存在未标记项则全部标记，已全部标记则全部取消；**提交后退出 visual**（用户按推荐确认），便于继续选下一段。
- Normal `J` / `K`：标记当前条目并向下/上移动；支持 count，`N K` = 标记当前 + 向上移动 N 项（共 N+1 项，与 yazi `Space` 同款语义）；与 `t` 共用同一 `tags` 集合。
- 视觉统一：`t` 标记行改用与 `v` 相同的背景样式（`selected_row_style`），使「v 临时区间 → t 提交为持久标记」在视觉上不跳变；状态栏保留 `N tagged` 计数区分来源。
- 每栏独立的 `tags` 集合语义不变；`d`/`D` 与 `:unselect` 行为不变（前者删文件、后者只清标记）。

**OUT_OF_SCOPE**
- 不引入 vifm `av`/`Ctrl-G` 的 append/remove/invert 选区编辑状态机（用户选方案 2 的简洁路线，保留未来扩展空间）。
- 不改 `Space` 的切 pane 语义。


## M90 — 可信度恢复（2026-11-28 蒸馏；原评估稿 M89，因编号冲突顺延；目标 1.5.1）

**MUST**
- 修 Windows/macOS 主题与高亮测试：主题全局状态改为可注入（`ThemeCtx`）或 `TEST_LOCK` 覆盖所有颜色断言；排查 syntect 资源跨平台加载差异。main CI 三平台全绿，run 链接写入 TASKS。
- 修 `scripts/harness_check.py` 正则（`\.` 退化、版本模式写死 `0.x`）与 R6 的提前 `break`；R1 覆盖全部 `Mxx/FIX-x/REL-x` 批次段；用故意制造的漂移逐条证伪。
- 新增 R10（PLAN↔TASKS 状态一致）、R11（Release 资产集合 = CI 矩阵集合、SHA256SUMS 行数 = 归档数、crates `max_version` 与 Cargo 一致或文档显式标注滞后）、R12（main 最近 run 必须为 success 才能写「全绿」），在 CI 中为 required。
- 分发对齐（用户 2026-11-28 拍板：**不发布 crates.io、不 bump 版本、不做 GitHub Release**）：在 README/GUIDE 顶部标注「cargo 安装版本滞后（1.0.0），最新功能请用 GitHub Release 归档」。
- 术语治理：批次记录区分「本机 Linux 绿 / CI 三平台绿 / tag 发布绿」三态；STATE 精简自相矛盾长句。

## M91 — 传输补完（原评估稿 M90；目标 1.6.0）

**MUST**
- `TransferTask` 状态机（Pending/Running/Paused/Done/Failed/Cancelled）+ 每任务进度/速率/ETA/重试计数。
- 上传流式化：`File::open` + 1MB 读块 + `write_range`，删除 `std::fs::read(src)`；下载 `read_range` 循环写 `.part`；全程内存 < 64MB。
- 队列双向（Upload/Download/Recurse）+ `p` 暂停、`r` 重试、`x` 取消（运行中可中断）+ 进度/失败原因显示。
- `[transfer] max_in_memory_bytes` 护栏与失败降级为重试队列项。
- 验收：1GB 上传断网 3 次续传成功且内存峰值 < 64MB；队列 10 项混合上下传可暂停恢复。

## M92 — 目录性能（原评估稿 M91；目标 1.6.0）

**MUST**
- `ListLoader`：工作线程 + 代数号丢弃过期结果 + 首屏先出（前 2k 条）。
- 元数据分阶段：先名/类型，可见区再补 size/mtime；`[ui] lazy_attrs = true`。
- 并行 stat（有界 rayon 或手写）+ 外部变更 refresh 去抖（150ms 合并窗口）。
- bench 复跑写回 `docs/bench.md`，并入 nightly CI；100k 目录 < 1.0s（第一阶段），回归阈值 ±10%。

## M93 — 运维深度（原评估稿 M92；目标 1.7.0）

**MUST**
- `:du` 作业化 + 结果虚拟视图（可 `dd`/`:tag`/排序/取消，目录聚合）。
- `:dup` 三段式（size 分组 → 头部 64KB → 全文流式）+ inode 去重 + 结果视图可操作。
- `:checksum sha256|md5` 生成 + **校验 sidecar** + 流式读取 + 进度。
- `:sync` 三策略（缺失/较新/镜像）+ 计划视图 + 删除二次确认；`:sync --delete` 强制列出删除清单。
- `:extract` job 化 + 空目录撤销 + 大归档进度。
- Git 安全收口：hunk 丢弃加 `[git] hunk_discard = false`（缺省关），`:diff` 增加「工作区脏」提醒。

## M94 — 质量债（原评估稿 M93；目标 1.7.x）

**MUST**
- 移除 10 个模块的文件级 `#![allow(dead_code)]`，改按符号标注或删除；CI 临时跑 `-D dead_code` 盘点。
- sftp 覆盖率 ≥ 60%（CI sshd 容器或 mock server），收口 M40-4 `[~]`。
- fuzz 24h 长跑并回填 NOTES；CI 保持 10 分钟。
- 拆分 `app/tests.rs`（约 15.6k 行 → keys/render/exec/jobs/remote/tutor 六文件）。
- 错误类型化 `AppError { kind, context, hint }`，状态栏区分「可重试/需确认/需提权」。

## M95 — 体验治理与新能力（原评估稿 M94；目标 1.8.0）

**MUST**
- 行为冻结政策：键位/布局变更留兼容别名（如 `V` 至少保留一个大版本并提示新键），CHANGELOG 增加「行为变更」小节与迁移提示；视觉决策沉淀为 `docs/design-tokens.md`。
- 向导命令覆盖率 ≥ 90%（补 `:view`/`:grep`/`:frecency`/`:link`/`:goto`/`:gitui`）。
- 新增能力候选（按价值排序）：Git `:log`/`:blame`/`:stash`/`:branch`、`:split`/`:join`、`:du --tree`、`:undolist`、`rvifm doctor` + panic hook 环形日志、缩略图网格、包分发 manifest、向导 `:tutor --role ops|dev|new`、国际化 `[ui] language = en`。

## M96 — Arke 异步原则复核：预览性能余项（2026-11-28 蒸馏，待确认）

**评估结论（投递到 REVIEW/NOTES）**
- Arke 的「Listing / sorting / thumbnails / folder sizes / search / file operations 全部 off UI thread」原则与 rvifm 已落地架构同源：M60 真异步预览（worker + generation）、M61 mmap 视口、M62/M85 图片后台预缩放与 ThreadProtocol 编码、M83 文本两段式消除、M53-8/M60 150ms 防抖与 generation 丢弃过期结果——**用户建议的多数项已经实现，不重复立项**。
- 目录列举/排序、文件夹大小（`:du`）、运维命令的同步阻塞仍是真实短板，但已登记为 **M92（目录性能）与 M93（运维深度）**，本批次不重复。
- 真正剩余且可独立落地的只有两项：预览乐观占位反馈、缓存淘汰策略（现为 16 条即整表 clear，非 LRU）。

**MUST**
- 光标移动后预览区立即显示轻量占位（路径 + 「预览生成中…」或上次内容的半透明底），后台结果到达后替换；文本/图片/PDF/Office 统一语义，避免旧内容闪回或空白等待。
- 预览缓存淘汰由「满 16 条整表 clear」改为 LRU：`text_preview_cache` 与 `special_preview`（单槽）改为有容量上限的最近最少使用缓存；命中直接复用，key 仍含 mtime/size。
- 保持现有 150ms 防抖与 generation 取消机制不变；不引入新线程模型，复用 `preview_tx/rx` 与 `image_generation`。
- 文档/验收/门禁，仅提交代码。

**OUT_OF_SCOPE**
- 不重做已在 M60/M61/M62/M83/M85 落地的异步预览、视口裁剪、图片后台编码、debounce 与 generation 取消。
- 不重复登记 M92/M93 的目录/运维异步化。

## M97 — Markdown 预览渲染（2026-11-28 蒸馏，用户选定方案 A）

**调研结论**
- 当前 `.md` 预览走 `structured_preview` 的近似实现（删 `#`/`**`/反引号），无 GFM 语义、无代码高亮、无表格。
- 候选：`pulldown-cmark-mdcat` 2.20.2（ratatui ^0.30，与项目 0.30.2 匹配，MPL-2.0 AND Apache-2.0）；`ratatui-markdown` 0.3.6（ratatui ^0.29，版本冲突）；`mdfrier` 3.0.7（GPL-3.0，许可冲突）；`termimad`（非 ratatui，集成摩擦大）；自写 pulldown-cmark 渲染（可控但工作量大）。
- 用户选定 **A：`pulldown-cmark-mdcat` 库模式**，只产出 `ratatui::Text`/样式行，不引入自带事件循环的 widget。

**MUST**
- 依赖 `pulldown-cmark-mdcat = 2.20.2`，关闭默认 feature，按最小需要启用库模式（不用 `MdcatWidget` 的图片/公式叠加）；若 `text_from_str` 已满足则不加 `ratatui` feature。
- `.md`/`.markdown` 预览改走 M60 的 special preview worker：后台解析+渲染为 `Vec<Line<'static>>`，替换 `structured_preview` 的标记剥离近似实现；支持 GFM 标题/列表/表格/引用/代码块，代码块复用现有 syntect 主题。
- 渲染结果进入现有 `:view` viewer：直接复用 `j/k/gg/G`、`/`、`n/N`、视口裁剪、黄底查询叠加；不新增键位。
- 性能：按 `(path,mtime,size)` 缓存（M96 LRU 落地后受益）、150ms 防抖 + generation 丢弃过期结果、仅渲染可见行；缓存未命中时显示占位（M96-1）。
- `[preview] markdown_render = true` 配置开关（默认开），false 回退现有纯文本近似预览。
- 文档/验收/门禁，仅提交代码。

**OUT_OF_SCOPE**
- 不启用内嵌图片/公式的协议叠加（与 rvifm 自己的 ImageEngine 重复）；图片先显示为 alt 文本。
- 不降级 ratatui 版本、不引入第二份 ratatui。

## M95 — 体验治理与新能力（2026-11-28 蒸馏，排队执行）

**MUST**
- **行为冻结政策**：自 1.5 起，键位/布局类变更必须保留至少一个版本的兼容别名或显式迁移提示；CHANGELOG 增加「行为变更」小节。已发生且用户批准的变更（`V` 移除、`Space` 仍为切 pane、M73→M80→M81 焦点样式反复）以迁移说明形式补记，不回滚。
- 视觉决策沉淀为 `docs/design-tokens.md`：颜色/边框/焦点语义一次定稿，后续只做参数化调整。
- 向导命令覆盖率 ≥90%：补 `:view`/`:grep`/`:frecency`/`:link`/`:goto`/`:gitui` 到 maintenance/search_filter 模块（保持 14 模块结构，条目数随之增长并更新严格计数测试）。
- 新增能力按优先级：Git `:log`/`:blame`/`:stash`/`:branch`；`:split`/`:join` 与 `:du --tree`；`:undolist` 与 `rvifm doctor` + panic hook 环形日志。

## M98 — 轻量扩展点 + 钩子化记录（2026-11-28 蒸馏，待确认执行）

**评估结论（投递 NOTES/REVIEW）**
- 维持 AGENTS §5.1「不做插件系统」。所有扩展走**外部进程 + TOML 声明 + stdin/stdout JSON**，无 in-process 脚本、无 unsafe、无新编译期依赖。
- `:theme` 移除，统一为 `:colorscheme`（vim/vifm 通用名）：无参分组列出「内置 39 / 捆绑 snowwhite / 用户目录」，带参切换，`--save` 写回配置。
- 外部打开器记录口径（用户 2026-11-28 修正）：**以「调用成功」为准**，不为等 vim 退出而阻塞；系统 opener `Ok(None)`、复用器新窗口成功、block opener 挂起前均立即发 `open_post`。`suspend_execute` 的 `ExitStatus` 仅用于可选 `open_failed` 补偿（best-effort），不进记录关键路径；无复用器时编辑器可走分离进程避免阻塞。
- 全部 frecency 记录改为**钩子事件驱动、异步串行写入**：核心只发事件（带唯一 id），后台单线程 worker 写 redb；退出前 flush，保证不丢。pre 钩子因需可取消，保留同步+超时（默认 200ms）；post 钩子全异步。

**MUST**
- M98-1 移除 `:theme`，新增 `:colorscheme`（含无参列表、`--save` 持久化、用户主题目录展示）。
- M98-2 轻量扩展点：`[commands]` 用户命令注册表、`[preview] providers` 外部预览 provider、`[ui] statusline_cmd` 外部状态栏生成器、`[hooks]` 事件钩子、纯 TOML 配置包；全部外部进程 + JSON，超时与失败回退明确。
- M98-3 钩子事件总线：`open_pre/open_post`、`delete_pre/delete_post`、`rename_pre/rename_post`、`enter_dir`、`job_done`、`cmd_ok`；pre 可配 `abort_on_error`，post 异步排队。
- M98-4 frecency 记录统一改为 post 钩子异步写入：目录导航、文件打开（调用即成功）、命令成功、bookmark 变更、删除/恢复全部发事件；去掉散落的 `record_*` 直调与 file 条目前置记录；`pick` 仍纯只读；非零退出可用可选 `open_failed` 事件冲销。
- M98-5 文档/验收/门禁（仅提交代码，不 bump / tag / Release）。

**OUT_OF_SCOPE**
- 不引入 Lua/WASM/动态库插件；不做 Vim 脚本引擎；不改变 §5.1 边界。
- 外部 provider/钩子不做应用内代码执行，不回写核心状态。

## M99 — Termux / 窄屏适配（2026-11-28 蒸馏，待确认执行）

**调研结论（来源：用户提供的 DeepSeek 分享对话）**
- 关键事实：Termux 手机竖屏典型 45–60 列，双栏每栏不足 30 列不可读；TUI 通用准则是「<80 列提供单栏回退」。nnn 内建 1-column mode；yazi 通过 `auto-layout.yazi` 插件按宽度切 1/2/3 栏（断点约 50/100）；ranger 只靠用户手改 `column_ratios`，无自动回退。
- 用户澄清：**Termux 支持 Esc 与 F1/F2 自定义映射**，所以键位体系无需为移动端做妥协；适配本质是「屏幕空间 + 渲染性能 + 字体兼容」。
- rvifm 现状：`LayoutMode::Single` 已存在但仅由 `[ui] layout` 静态配置，未按宽度自动切换；单栏下焦点在右栏时仍呈现左栏内容（`pane_layout` 右区 width=0，`render_right_pane` 提前 return），需要按焦点投影；`devicons` glyph 无字体检测，仅保证不 panic，终端缺 Nerd Font 会显示豆腐块；异步预览/防抖/generation 已由 M60/M61/M83/M85/M96 落地，不是新增工作。

**MUST**
- `[ui] narrow_threshold`（默认 80；旧配置缺字段时同样回落 80，仅显式 `0` 表示禁用）：每帧按 `frame.area().width` 判断是否进入**窄屏紧凑模式**；该阈值只控制列表密度与侧别标识，**不再强制单栏**，也不覆盖 `[ui] layout`（默认 dual 双栏）。旋转屏幕即时生效，不为 Termux 写特殊分支。
- 窄屏默认保持双栏（`[ui] layout` 缺省 dual）：`narrow_list_mode = "filename"` 时每个 pane 只显示文件名+图标（隐藏大小/日期/权限/git/状态列）；`detail` 时第二行较暗样式显示 `大小 · 日期（MM-DD HH:mm）`。≥阈值按现有属性列渲染。
- **单栏作为选项**：`[ui] layout = "single"` 时单栏渲染；窄屏/宽屏都遵循该配置。单栏必须渲染**当前焦点 pane** 的内容（Left/Right 投影），标题栏/状态栏明确显示 `[左]`/`[右]` + 路径，焦点样式沿用 `design-tokens.md`；`Tab`/空格切换焦点在单栏下直接替换所显示内容。双栏时不显示 `[左]/[右]` 前缀。
- **z 系列快捷键 `zl`（目录列表 Normal 模式）**：在 `single` 与 `dual` 间切换当前布局并立即生效；同时写回用户配置 `~/.config/rvifm/config.toml` 的 `[ui] layout = "single"|"dual"`（保留其它配置与注释；写盘失败时保留运行时切换并给可读提示）。状态栏给出 `layout: single` / `layout: dual` 反馈；`zl` 可经 `[normal] append/prepend/replace` keymap 改绑（动作名 `toggle_layout`）。
- 极小终端（宽 <30 或高 <6）显示「终端过小」提示，不渲染破碎布局；软键盘弹出导致高度骤降时状态栏/标签栏/标题栏不堆叠，列表优雅收缩。
- `[ui] icons = true|false`（默认 true）：false 时降级纯文本标记（如 `[D]`）；缺字体时用户可一键关闭，不 panic。
- `termux-open` 作为可选 opener 规则示例写入 `opener.example.toml` 与 GUIDE（纯配置，无编译期依赖）。
- 文档/验收/门禁（仅提交代码，不 bump / tag / Release）。

**OUT_OF_SCOPE**
- 不新增键位/手势（Termux 已支持 Esc/F1/F2）；不改导航/文件操作/frecency 核心逻辑。
- 不把宽度断点做成插件（维持 §5.1 不做插件系统边界）。

## M100 — tutor 窄屏显示适配（2026-11-28 蒸馏，用户确认执行）

**WHY**：M99 已让主界面在 <80 列切到窄屏紧凑列表（默认双栏仅文件名），但 tutor 仍按宽屏排版：80% 居中对话框浪费横向空间、列表行显示描述导致截断、标题底部提示过长、Session 面板 68/30 横切右栏过窄、状态区固定 5 行挤压列表。逻辑/进度/键位无需改动。

**MUST**
- 复用 `[ui] narrow_threshold`（不新增配置）：窄屏 tutor 对话框全宽、列表行省略描述、标题底部用短提示。
- 窄屏 Session 面板改单列（去掉竖线与右侧计数列），「掌握 x/y」并入底部提示行；面板高度上限从 10 降到 8。
- 窄屏 tutor 列表状态区预留从 5 行降到 3 行；宽屏保持不变。
- 文档/验收/门禁（仅提交代码，不 bump / tag / Release）。

## M101 — CI 与文档可信度收口（2026-11-28 蒸馏，原报告 M101；P0）

**评估结论（来源：用户提供的复核报告，归档 `docs/reviews/REVIEW-2026-11-28-rc.md`）**
- 三平台 test job 全绿（run 46131729042），但同一 run 的 supply-chain `cargo deny check` exit 4，整条 main run 仍 failure；时间上与 M97 Markdown 依赖树引入重合。
- `scripts/harness_check.py` 正则/R6 已修、R10/R11/R12 已实现，但 `.github/` 无调用、无 `RVIFM_MAIN_CI` 注入，R12 休眠；尾部仍打印「九条规则全部通过」，实际已达 12 条。
- `STATE.md` 当前阶段仍写 M0–M85（代码已到 M100），R1 只匹配「执行中」字样，抓不到阶段上界过期。
- README 顶部已标 crates 滞后，但安装段仍写 `cargo install rvifm` 可直接安装发布版本，与顶部提示矛盾；GUIDE 同类矛盾。

**MUST**
- 定位并修复 `cargo deny check` 命中项（新 Markdown 依赖树优先排查），必要时在 `deny.toml` 加带理由的豁免；main run 全绿（三平台 test + fuzz + supply-chain）。
- 把 `harness_check.py` 接入 CI required job，注入 `RVIFM_MAIN_CI`；修正脚本尾部规则数文案为实际条数。
- 新增 harness 静态规则：STATE「当前阶段」批次上界须等于 TASKS 最大批次号；据此把 STATE 阶段上界更新到 M100。
- README 安装段与顶部提示统一为「GitHub Release 归档安装」口径（当前 Release v1.5.0）；GUIDE 同步。CI 注入 failure 时 README/STATE 不得写「全绿」（R12 可证伪）。

**OUT_OF_SCOPE**
- **不发布 1.6.0 / 1.5.1、不 bump 版本、不 tag、不新建 GitHub Release，crates.io 仍停 1.0.0**：这是用户已明确口径，报告 P0「尽快发版」建议不采纳；如需改变须用户显式指令（见 NOTES）。

## M102 — lazy_attrs 排序正确性（2026-11-28 蒸馏，原报告 M102；P1）

**评估结论**：100k 首屏 450.97ms（旧 6.83s）达成，但新 bench 测的是「首屏跳过全量 stat」，口径与旧值不同；`tab.rs:2276` 在 `lazy_attrs` 下把 size/mtime/perm 置 0，`apply_sort_multi` 直接对现有 `entries` 排序，大目录 `:sort size` / `:sort mtime` 结果错误（退化为按名称），比慢更伤信任。

**MUST**
- 按 `Size` / `Mtime` 排序且 `lazy_attrs` 开启时，先补齐全部条目元数据（异步、带进度、可取消）再排序；或在无法补齐时禁用 lazy 并给出明确提示。补 1000 个随机大小文件的严格有序回归测试。
- 增加「全量 stat + 排序」bench 基线，与首屏基线并列；在 README/CHANGELOG/`docs/bench.md` 说明「首屏 vs 全量」两套口径，不得混用 6.83s→450ms 的倍数表述。

## M103 — 队列后台化（2026-11-28 蒸馏，原报告 M103；P1）

**评估结论**：`TransferState` 六态与流式内存护栏已落地，但队列消费仍在 UI 线程的 `event::poll` 循环内同步执行；1GB 文件在该 tick 阻塞 UI，进度只能按条目更新。流式内存目标达成，后台执行目标未达成。

**MUST**
- 传输消费移到 worker 线程，按字节回传进度（建议 100ms 节流），UI 只消费事件；运行中暂停/取消真正生效，失败重试计数与退避。
- 1GB + 断网三次 + 内存峰值 <64MB 的真实实测按 AGENTS「需人工验证延期」规则处理，可自动部分须有断言。

## M104 — 命令可发现性收口（2026-11-28 蒸馏，原报告 M104；P1）

**评估结论**：14 模块 / 114 项向导质量高，但按「全部 `:` 命令」口径覆盖率仅 49/63 = 78%，TASKS 的 55/59 = 93% 分母更窄；8 条新命令（`:log`/`:blame`/`:stash`/`:branch`/`:split`/`:join`/`:undolist`/`rvifm doctor`）在 help/GUIDE/tutor 三处全缺，命令补全也无描述，处于「暗功能」状态。

**MUST**
- 补齐上述命令的 help.txt、GUIDE、补全描述与向导条目；向导按「全部 `:` 命令」口径覆盖率 ≥90%，更新严格计数测试。
- 文档/验收/门禁（仅提交代码，不 bump / tag / Release）。

**OUT_OF_SCOPE**
- 报告 M104-3「行为变更政策落地」与 M95-1 已完成的 `CHANGELOG.md`「行为变更（M95 起登记）」小节及迁移提示重合，不重复立项；若需为 `V`/单键 `g` 增加实际兼容别名，须另行拍板（见 NOTES）。

## M105 — frecency 面板与记录修复（2026-11-29 蒸馏，待确认执行）

**来源**：用户逐条实测反馈（本轮对话）；按 §8.2 投递，不复制原文。

**MUST**
- 覆盖/遮罩：禁用预览时 frecency 只占焦点侧半屏；TUI 场景对侧保持原目录面板，不被空白遮罩层覆盖，仅供查看，frecency 保持 popup 置顶，原 tab 焦点切换快捷键失效；`w` 激活预览后显示区域扩展为双栏。独立 `pick` 场景搜索框充满整个弹出层、默认单栏，`w` 激活阅览模式后改双栏。
- 搜索栏（2026-11-29 用户澄清）：**仍复用标题栏那一行**，尺寸尽量与 Normal 模式一致，把它**样式化成输入框**——显示用户输入的关键词与闪烁光标，焦点/失焦状态与其它组件同源同步；不再在列表底部预留 3 行输入框。优先让输入框边框贴合标题区域；若边框观感不佳，退化为在标题行下方画一条横线表示输入状态。列表数据紧随其后并与对侧对齐；搜索态不渲染 `..` 虚拟行。
- 第一条 frecency 数据得分须正确显示（行尾 `{:>7.1}` 布局/取值修复）。
- `w` 激活预览后 `j/k` 须能移动（恢复可操作性：列表光标移动或明确预览滚动语义，二者不可同时失效）。
- 多选删除后焦点定位到**被删条目原本下方的条目**（即使删除后条目上移），不再保持高亮行号不动；单选删除与多选删除共用同一删除机制。
- 文件打开记录：`l`/Enter 打开文件成功后，`o` 立刻可检索到该条目；退出 rvifm 后再次 `o` 仍可检索到（成功才记录 + 退出前 flush 在途写入）。`pick` 仍严格只读。
- `r` 移除 bookmark 须采用与删除一致的确认风格：按下 `r` 即给明确提示，不再要求再按 `y` 才实际移除。
- 文档/验收/门禁（仅提交代码，是否发布另行授权）。

**OUT_OF_SCOPE**
- 不改 frecency 评分算法、事件 schema、`keyword`/marks 语义；不为这些修复引入插件或新依赖。
- 不把 `pick` 改成可写入（仍只读）。

## M106（已被 M109 取代：内建 :diff 全删，仅保留历史索引）
**本节要求已作废**：内建 `:diff` overlay 于 M109 全删，专业 git 操作由 `gi`/`:gi` 外部工具承载；保留本节仅作历史索引，执行时以 M109 为准。

## M107 — Markdown 预览与 frecency 体验复核（2026-11-29 蒸馏，待确认执行）

**来源**：用户新一轮实测反馈（本轮对话）；按 §8.2 投递，不复制原文。

**MUST**
- `:view` 模式下 `.md` 预览有内容但**渲染不完整**（内容截断/未铺满），且 `G` 无法跳到最后一行：修复 Markdown 样式行的生成完整性与查看器 `G`/滚动到末尾的语义（复用 viewer 导航/search 链，不另起一套）。
- 用户澄清（2026-11-29）：`.md`「一直渲染中」只在 **frecency 预览**出现，`:view` 模式预览正常；根因是 run 循环只对 `active_tab().preview_target()` 调 `ensure_special_preview`，frecency 选中路径从未发起异步 Markdown 渲染请求（见 NOTES）。
- frecency 搜索列表**当前光标条目的分数被遮挡/未显示**：M105-3 的黑字方案仍未达预期，需在反显高亮下保证行尾得分稳定可见（如得分列单独 Span 不被整行 REVERSED 吞掉、或调整布局）。
- `.md` 条目在 frecency 预览一直显示「渲染中…」：修复 `md_preview` 缓存命中与异步渲染完成后的刷新/通知链，使结果真正落到预览面板。
- 预览文本文件按 `Tab` 未进入预览区而是退出了 frecency 预览：明确 `Tab` 语义——**禁用预览时 Tab 失效（不切焦点、不退出）；启用预览后 Tab 仅切换搜索区/预览区焦点**；退出预览用 `Esc`/`w` 等既有键，不再由 Tab 触发退出。
- 搜索栏标题样式与此前保持一致（高亮背景），底部横线拉长至与标题栏同宽；搜索字体/颜色与标题一致，保留闪烁光标。进入 Normal 模式时标题显示 filter 相关信息（如当前 query/`[filter …]`）。
- 删除条目（`d`/`dd`）与移除 bookmark（`r`）统一使用同风格的**弹出确认提示**（不再用状态栏一行 msg 替代）。
- Normal 模式严格拦截输入：除 j/k/gg/G/l/Enter 等既有导航键外，**其它可打印字符不得直接触发检索/进入搜索态**；仅 `/` 再次触发搜索模式。
- 文档/验收/门禁（仅提交代码，是否发布另行授权）。

**OUT_OF_SCOPE**
- 不引入新依赖；Markdown 仍用 `pulldown-cmark-mdcat` 库模式；`pick` 仍只读；不改 frecency 评分算法与 marks/keyword 语义。

## M108 — 图片预览场景分流（2026-11-29 蒸馏，待确认执行）

**来源**：用户实测反馈（本轮对话），按 §8.2 投递，不复制原文。

**MUST**
- `:view` 模式预览图片：直接进入完整图像渲染，不再显示「仅元数据」快速态（该场景目的就是看图）。
- frecency 预览图片：保持「先元数据、进入预览区（Tab/`w` 聚焦）后再加载完整图像」的两阶段模式，维持快速导航性能（该场景主要目的是找文件）。
- 仅调整图片快的判定，不改 ImageEngine/协议探测/预览缓存与 PDF/文本/OFFICE 的现有逻辑。

**OUT_OF_SCOPE**
- 不引入新依赖；不改变 `pick` 只读与 frecency 评分语义。

## M109 — 移除内建 :diff（2026-11-29 蒸馏，用户拍板 A 全删，待确认执行）

**来源**：用户评估结论——内建 `:diff` 是 lazygit/ziggity 的简化复刻、功能少且不专业，全删以瘦身；专业 git 操作由 `gi`/`:gi` 外部工具承载。按 §8.2 投递。

**MUST**
- 删除 diff overlay 及其专属代码：`src/gitdiff.rs`（654 行）、`render_git_diff`/`highlight_diff_line`、`InputMode::{GitDiff,GitDiffSearch,GitDiffConfirm,GitCommitInput}`、`GitDiffSession`/`GitOp`/`DiffFocus`、`git_diff`/`git_undo` 状态、`run_git_op` 及 mod.rs 中约 176 行 GitDiff 处理分支。
- 删除只服务 diff 的 git 写辅助（`stage_all`/`amend_last`/`discard_file`/`commit`/`pull`/`push`/`discard_hunk`/`repo_info`）；**保留**被状态列、`:log`/`:blame`/`:stash`/`:branch`、`gi` 共用的只读 git 基础设施（`run_git`/`query_status`/`parse_status`/`repo_root`/`require_repo_root`/`find_git_tui` 等）。
- 移除 `similar` 依赖（仅 `gitdiff.rs` 词级差异使用）；核对 `Cargo.lock`。
- 清理测试（app/tests.rs 约 49 处 diff 断言）、tutor 条目 `git_diff_fullscreen`（严格计数 127→126）、help/GUIDE/README/CHANGELOG 中的 `:diff` 与写键说明。
- 历史批次 M69/M70/M71/M82/M106 标记为**已被 M109 取代**（保留历史记录，不改写勾选状态）；TASKS/PLAN/ACCEPTANCE 增 M109 行。
- 文档/验收/门禁（仅提交代码，是否发布另行授权）。

**OUT_OF_SCOPE**
- 不删除 git 状态列与分支/diff 摘要状态栏（属文件列表能力，继续保留）；不引入新依赖；不改 `gi` 外包边界。

## M110 — 目录条目的 git 状态轻量聚合标识（2026-11-29 蒸馏，待确认执行）

**来源**：用户在拍板全删 diff 的同时提出——在文件夹上标识基于当前目录 git 状态的轻量聚合，不做递归查询。

**MUST**
- 文件列表目录条目显示 git 聚合标识，数据**只来自当前目录已有的 `GitDirStatus.entries`**（`git status --porcelain` 已在 `parse_status` 中按首段把子目录变更聚合为直接子项），**不得对每个子目录再发起 git 子进程或递归扫描**。
- 聚合标识至少体现「该目录下有 N 个变更项」（如 `M3` 数字徽标），冲突优先与未跟踪语义与现有文件状态列一致；无变更的目录保持占位对齐。
- 沿用 `git_column` 开关与 `git_cache` 缓存；窄屏行为与现有属性列一致；不增加新配置段。
- 补回归测试：构造 `GitDirStatus`（含 `dir/a.txt`、`dir/b.txt` 两条变更）断言目录条目得到计数 2 且无额外 git 调用。
- 文档/验收/门禁（仅提交代码，是否发布另行授权）。

**OUT_OF_SCOPE**
- 不做子目录递归遍历、不新增 git 查询、不显示完整差异内容；不恢复 `:diff` overlay。

## M111 — md 预览与 frecency 显示/导航复核（2026-11-30 蒸馏，待确认执行）

**来源**：用户新一轮实测反馈（本轮对话），按 §8.2 投递，不复制原文。

**MUST**
- `:view` 模式 Markdown 预览「有内容但渲染不完整、G 到不了最后」：修正 MD 样式行生成与实际预览区宽度的匹配（当前 `text_from_str(&text, 100)` 硬编码 100 列），并确保查看器 `line_count`/`total_lines` 与渲染行数一致、`G` 落到末屏；复用 viewer 导航/search 链，不另起一套。
- frecency 搜索列表当前光标条目的得分显示为「黑色块」：M105-3 的选中行 `Color::Black` + `REVERSED` 叠加导致前景/背景反转后不可读；修正为在反显背景下明确可读的得分前景（或让得分 Span 不参与整行 REVERSED），并补渲染断言。
- frecency 预览补齐 `:view` 预览的导航能力：`j/k`（列表光标移动/预览滚动语义明确）、`/` 进入预览内搜索、`n/N` 命中跳转须真正可用。核查 `handle_key` 顶端 `pane_frecency.is_some()` 提前路由是否吞掉 `FrecencyPreviewSearch` 输入态的按键。
- 文档/验收/门禁（仅提交代码，是否发布另行授权）。

**OUT_OF_SCOPE**
- 不恢复已删除的 `:diff`（M109）；不引入新依赖；Markdown 仍用 `pulldown-cmark-mdcat` 库模式；`pick` 仍只读。

## M112 — 命令补全布局与 Normal 模式增强（2026-11-30 蒸馏，待确认执行）

**来源**：用户实测反馈（本轮对话），按 §8.2 投递，不复制原文。

**MUST**
- 补全模式布局：取消标题上的 `[EDIT]/[SEARCH]/[NORMAL]` 提示；补全以方框体现，顶部显示输入框（前置 `>`），整体仿照 fzf。
- 补全模式尺寸：当前无输入时几乎占满整屏，改为高度不超过半屏（`command_completion_rect` 上限 `area.height/2`，候选多时用滚动条）。
- 修复：补全填充内容后状态栏仍显示 `[EDIT]`，该提示干扰继续输入——按上条取消。
- 导航：命令补全列表支持 ↑/↓ 方向键上下导航（现仅 Tab/Ctrl+N 等），与 j/k 行为一致。
- Normal 模式增强：补全 Normal 态增加更多快捷键，至少 `v`（进入可视/选择候选）。
- 外部命令支持 `dd`/`u` 等：注册表外部命令（`:` 用户命令）获得的候选项支持删除（dd）与恢复（u），删除须走确认提示（与文件删除一致的风格），不直接执行。
- 文档/验收/门禁（仅提交代码，是否发布另行授权）。

**OUT_OF_SCOPE**
- 不引入插件系统/脚本引擎；外部命令仍为外部进程 + TOML + stdin/stdout 边界。
- 不恢复已删的 `:diff`（M109）；`pick` 仍只读。

## M113 — Markdown 查看器搜索与末屏修复（2026-11-30 用户实测）

**来源**：用户要求检查并修复 Markdown 预览与查看器检索体验；M111 关闭后仍复现，作为新回归任务跟踪。

**MUST**
- Markdown viewer 的渲染列宽适配当前 pane；异步结果即使遇到其它预览抬高 generation 也必须缓存。`:view` 与 frecency 的 `/`、`n/N` 使用已渲染 Markdown 行进行匹配、定位与高亮，避免搜索原始标记后索引偏离显示行；`n/N` 必须跳过当前命中行并循环到其它命中。
- `G` 使用实际 viewer 内容区高度计算末屏；`:view` 的 `PreviewBottom` 按下半屏计算，frecency 预览也应跳至预览内容末屏。
- Viewer 搜索状态栏只显示 `/输入`，模式说明不得占用输入区域。
- 黄色查询背景使用清晰的前景色（黑色）保证对比度；Markdown viewer 同样叠加查询高亮。
- 回归测试覆盖 Markdown 显示行搜索/高亮/n/N、`PreviewBottom` 的 `G`、搜索状态栏。
- 文档/验收/质量门禁，仅提交代码，不 bump/tag/Release。

**OUT_OF_SCOPE**
- 不改 Markdown 渲染库与依赖，不改变 frecency 评分或 `pick` 只读语义。

## M114 — Markdown 大文件末屏滚动修复（2026-11-30 蒸馏并执行，热修）

**来源**：用户复测 M113 反馈——小文件正常，`docs/ACCEPTANCE.md`（1598 源行）大文件 `G` 停在 M40-3（源 980 行），反复 j 停在 M43-3/4/5（源 1003 行），到不了末尾 M113-4。

**根因**：`refresh_viewer_async()` 每帧为预览目标投递**原始文本** Viewer 载荷；`drain_preview_results()` 用它覆盖 `tab.viewer.line_count`（原文 1598 行），而渲染用的是 md 后台渲染的**样式行**（宽度 80 → 2597 行）。`G`/j 用错误的 1598 行钳制滚动 → 停在文件中段。

**MUST**
- Markdown（`markdown_render` 开启）目标不得由原始文本 Viewer 载荷覆盖行数；由 md 后台渲染结果独占 `line_count`/`total_lines`。
- 回归测试固化：md 预览不发起原始 Viewer 载荷、渲染行数不被覆盖。
- 文档/验收/门禁（仅提交代码，是否发布另行授权）。

**OUT_OF_SCOPE**
- 不恢复 `:diff`（M109）；不改渲染宽度/缓存策略；`pick` 仍只读。

## M115 — Markdown 查看器缓存命中的行数校正（2026-11-30 蒸馏并执行，热修）

**来源**：用户复测 M114 反馈仍未解决——`docs/ACCEPTANCE.md` 按 `w` → `Tab` → `G`，停在 M40-3；连续 `j` 停在 M43-3/4/5，到不了末行 M113-4（该文件当时源 1603 行）。

**根因**：`w` 调用 `toggle_view()`，用 `viewer_lines()` 的**原始文本行数**初始化 `viewer.line_count`；而 Markdown 展示的是后台渲染的**样式行**（宽度换行后约为源行数 1.4–2 倍）。若该文件此前已在预览窗格渲染并命中 `md_preview` 缓存，`ensure_special_preview_at_width()` 直接返回，不会再有异步结果来同步行数（M114 只阻止了原始 Viewer 载荷覆盖，未覆盖此路径）。`G` 用源行数钳制滚动 → 停在文件中段。

**MUST**
- Markdown（`markdown_render` 开启）查看器每帧按 `md_preview` 缓存（路径 + 实际列宽匹配）校正 `line_count`/`total_lines`，并钳制 `scroll`；缓存未命中时保持原行为（异步结果到达后同步）。
- 回归测试固化：预览窗格先缓存 → `w` 打开查看器 → 校正后 `G` 落在末屏。
- 用上一轮用户指定文件（`docs/ACCEPTANCE.md`）在多个终端宽度下验证末屏可见 M113-4 行。
- 文档/验收/门禁（仅提交代码，是否发布另行授权）。

**OUT_OF_SCOPE**
- 不改渲染宽度/缓存键策略；不恢复 `:diff`（M109）；`pick` 仍只读。

## M116 — 裁掉 Markdown 预览末尾的链接引用块（2026-11-30 蒸馏并执行，热修）

**来源**：用户复测 M115 反馈——`G` 已能到末尾，但末尾多出 `[1]:TASKS.md` `[2]:SPEC.md` `[3]:RELEASE_CHECKLIST.md`（与 `docs/ACCEPTANCE.md` 中的 3 个链接一一对应）。

**判定**：不是文档正文，也不是 rvifm 自身追加的内容，而是 `pulldown-cmark-mdcat` 的 Ratatui 渲染器行为——Ratatui span 不能携带超链接，渲染器把链接目标统一以 `[n]: target` 形式追加在文末。文件预览中这些目标不可点击，属于噪声，应裁剪。

**MUST**
- Markdown 渲染结果在写入缓存前裁剪末尾「空行 + 连续 `[数字]: 目标` 行」块；正文、代码块、无链接文档不受影响。
- 回归测试固化：含链接文档裁掉引用块且保留最后一行正文；无链接文档行数不变。
- 用 `docs/ACCEPTANCE.md` 实测裁剪后末行为 M115-2 正文。
- 文档/验收/门禁（仅提交代码，是否发布另行授权）。

**OUT_OF_SCOPE**
- 不实现预览内可点击链接；不升级/替换 mdcat；不改渲染宽度/缓存策略。

## M117 — 图片预览解码触发与居中/等比缩放（2026-11-30 蒸馏并执行）

**来源**：用户反馈 M108 图片预览场景分流后，预览卡在「解码中」长时间不渲染。

**根因**：后台解码只由 `preview_focus` 触发；M108 让 `:view`（`w`）与普通侧栏直接完整渲染图片，但焦点未进入预览区时解码根本不会投递，于是渲染层永远拿不到 `decoded_preview`，一直显示「图片解码中…」。frecency 预览聚焦时也存在按 tab 预览目标取图的错位。

**MUST**
- 只要图片会被完整渲染就启动后台解码：普通侧栏、`:view`（未按 Tab）、frecency 预览获焦均覆盖；frecency 未获焦仍只显示元数据、不解码。
- 解码超时兜底：在途超过 5 秒显示「解码超时」，不无限等待；解码失败记录失败态并显示「解码失败」，5 秒冷却后允许重试，不得每帧重复失败。
- 显示策略：
  - 小于预览区：按实际单元尺寸（不放大）水平+垂直居中；
  - 超过预览区：等比缩放到宽/高约束中较小的比例，完整可见，不裁剪、不拉伸；
  - 尺寸判断与取整以当前渲染协议的 `Picker::font_size` 尺度为准（halfblocks 允许单元格近似误差）；但终端上报的 cell 像素值明显偏离实际物理单元时（如 foot ≤1.16.2 的 CSI-t 查询把 cell 除以 Wayland output scale），以终端实际物理 cell 像素为准：优先 `TIOCGWINSZ`/`crossterm::terminal::window_size()` 的 `(ws_xpixel/cols, ws_ypixel/rows)`（tmux 下即 pane pty 的 window cell），不可用或不可信时才回退 `Picker::font_size` 并保留协议探测结果。
  - 终端字号/显示缩放（`Event::Resize` 或探测时 window cell 变化）后 cell 像素尺度变化须更新几何尺度并失效图片/PDF 的 `ThreadPreview` 协议缓存后重新编码，继续满足小图不放大居中、大图等比完整适配视口；`safe_font_size` 仍保留合理区间钳制。
  - 居中按协议实际 cell 尺寸计算并横纵双向生效；预缩放与最终 fit 均使用 Lanczos3，保持与 vifm 接近的清晰度。
  - 保持 `[preview] image_max_side` 默认 1600 上限不变；上限导致预览像素大于 1600 时，图上限即显示上限，不额外放大。
- 回归测试覆盖：`:view` 无焦点也触发解码、超时/失败状态、居中等比几何、halfblocks/Sixel/Kitty 使用同一矩形。

**OUT_OF_SCOPE**
- 不做 PDF/视频内嵌；不改 `ratatui-image` 依赖或协议探测；不做图片缩放交互。
- 真实终端下的原生协议视觉验证属人工项（几何层已用 headless 编码验证）。

## M118 — 用户实测批次 3（2026-11-30 蒸馏）

**来源**：用户测试反馈，按 AGENTS §8 蒸馏。逐项编号 M118-1..M118-18，缺陷优先、体验调整随后。

**MUST**

1. **文件大小单位**：所有界面/弹窗的文件大小显示统一用 K/M/G（以 1024 为基、保留合适小数），对齐 `ls -lh` 的紧凑风格；不得再出现裸字节数。
2. **tabnew 克隆**：新标签克隆当前标签——左右双栏路径、各自高亮条目、滚动位置；不复制 tag/搜索等瞬态。
3. **Esc 清理选择**：焦点栏按 Esc 时清除 tagged 条目与多选（visual）选择；两者都存在时一并清除。
4. **目录刷新覆盖**：yy 后 p、dd、多选 d 确认删除、外部工具对当前目录的下载/修改/删除，焦点栏列表须及时刷新。检查 M21-F5 notify 链路是否覆盖这些入口，缺则补齐。
5. **移除成功提示**：`[已在新窗口执行 'vim ..']` 仅在启动失败/异常时显示错误信息，成功不提示。
6. **左右栏删除确认列表**：右侧栏 v/t 多选后 d，确认弹窗必须列出右侧选中项（当前为空）；左栏多选后切到右栏再选，弹窗只列右侧项（当前误列左栏）。
7. **预览区导航统一**（frecency 预览与 `:view`）：
   - `g` 单独不得触发 `gg` 行为；`gg` 到顶端，frecency 预览与 `:view` 均支持；
   - `zz` 仅在预览区切换最大化/半屏显示（评估键位冲突并记录惯例）；
   - `/` 输入时状态栏实时显示 `/` 与查询内容，并即时高亮匹配（对齐 vim）。
8. **:view 跟随切换**：`w`/`:view` 后 j/k 切换文件应按防抖后渲染当前文件（同 frecency 预览），不得停留在第一个渲染文件。
9. **frecency Normal `w`**：图片上按 `w` 激活预览时显示元数据、焦点保持在搜索区，不渲染整图、不跳焦点。
10. **Normal 快捷键**：`gc` 关闭标签，`gn` 新建标签（克隆语义同 M118-2）。
11. **状态栏布局**：左=模式/状态提示；次右=焦点栏当前条目信息（权限 rwxr、所有者等，在现有基础上增加）；最右=滚动计数 `当前位置/总数`；不再显示 git 分支。
12. **路径后 git 分支**：左右栏顶部路径末尾追加 ` (branch)`（仿 fish），无仓库/无分支时不显示。
13. **日期列对齐**：诊断并修复目录列表日期列错位（列宽计算 vs CJK/宽字符宽度），用 `/home/dlt/Downloads` 的混合宽度文件名验证。
14. **命令补全**：恢复 Tab/Shift+Tab 上下导航（Normal 与输入模式），方向键与 Ctrl-J/K 保持；输入模式 Esc：空输入退出补全，有输入回 Normal；Normal 模式 Esc 必须能退出补全。
15. **补全匹配语义**：外部命令带路径/参数时不保留伪匹配，允许“无匹配直接执行”；支持内建变量（如 `%f` → 当前焦点文件），例 `!chmod +x %f`；外部命令在焦点栏当前路径执行。
16. **tutor**：进度等级图标按等级着色；底部快捷键提示移到进度标题下一行；弹窗边框使用主题焦点/强调色；导航栏竖线与边框同色并连通；右侧信息四行（掌握进度、Ctrl+Y 掌握、Ctrl+N 未掌握、Ctrl+Q 退出）。
17. **:archive 对侧生成**：左栏执行生成到右栏，右栏执行生成到左栏。
18. **粘贴冲突键位**（PASTE-RENAME-1 更新）：对齐 vifm，支持 `r`ename（交互式人工命名）/ `n`umbered rename（自动数字序号）/ `s`kip / `S`kip all / `a`ppend tail / `o`verwrite / `O`verwrite all。
19. **补全 Normal 外部命令删除**：`dd` 弹出与文件删除一致的确认层并列出被删项；评估 shell 历史增量写入；若同时写入 frecency，删除时同步移除 shell 历史文件中的对应记录。

**OUT_OF_SCOPE**
- 不引入新依赖；不改 frecency `pick` 只读约束；不做 Vim 脚本/插件。
- tutor 为终端内教学面板，不做图形化。


## M119 — `:archive left|right` 显式目标栏（2026-11-30 蒸馏）

**来源**：用户在 M118 后追加（"直接写 `:archive left` 可以吗？其它使用默认参数"）。按 AGENTS §8 蒸馏，单任务。

**MUST**
1. `:archive left` / `:archive right` 作为首参时，指定产物写入左/右栏的物理目录；其余参数沿用现有默认值（格式 zip、名称同无参默认、校验取 `[archive] checksum`）。
2. `left|right` 之后仍可跟完整原参数（格式/名称/checksum/`-i`），语义为"显式目标栏 + 原参数"。
3. 源条目仍取焦点栏（tag/v/光标），与目标栏是否相同无关；显式目标栏非物理目录时给出可读错误。
4. 内置帮助与 SPEC/ACCEPTANCE/TASKS 同步。

**OUT_OF_SCOPE**
- 不增加"目标栏通配符/绝对路径"；`:extract` 的 left/right/当前/对侧/路径 语义不因此改变。

## M120 — 用户实测批次 4（2026-11-30 蒸馏，以本清单为准）

**来源**：用户 2026-11-30 蒸馏清单；与既有文档冲突时以本清单为准，冲突记 NOTES。

**MUST**

1. **预览焦点键位**：frecency/`:view` 预览获焦后 `/` 输入即时高亮（vim incsearch）；最大化/半屏用 `zM`（大写 M），不用 `zz`（`zz` 仍为列表视口居中，ZKEY-4）；`zt`/`zb` 保持视口滚动语义。
2. **frecency `w` 语义**：Normal 模式按 `w`，图片选中项只显示元数据（尺寸、格式），不渲染图片本体；其它类型直接显示内容。此语义与 `:view` 的 `w` 不同，GUIDE/help 分别说明。
3. **命令补全 Normal 态**：不显示输入框/光标，以高亮背景显示 `NORMAL` 与当前 filter；支持 `v`/`t` 多选，选中背景与焦点目录列表一致；`dd` 删光标单条（仅外部命令），多选 `d` 删全部选中（仅外部命令）；内部命令 `dd`/`d` 提示「内部命令不允许删除」；`yy` 复制命令内容到系统剪贴板。补全编辑与目录列表删除上下文隔离，不得互相误触发。
4. **压缩 VFS frecency**：`l`/Enter 进入 zip/tar 等虚拟目录时记录物理 host 路径（如 `~/a.zip`），不记录虚拟内路径；`o`/`:j`/`:J` 可检索到该记录。
5. **状态栏**：从左到右 `[模式/提示] [文件名 · 大小 · 日期] [rwxr-xr-x owner] [N/M]`；移除 git 分支；git 分支追加到双栏顶部路径后（如 `~/src/project (main)`，分支名蓝色）。
6. **:tutor 列表布局**：底部称「学习进度区」；上方横线用焦点/强调色并与边框连通；第一行等级图标按等级着色（需检查确认）；第二行 `模块 1/14 · 功能点 1/126`；第三行集中显示快捷键提示（普通样式、不高亮）；删除提示下方空行。模块向导移除右下角多余 `[Ctrl+Y]/[Ctrl+N]/[Ctrl+Q]` 提示。
7. **鼠标拖选释放自动复制**：目录列表（选中路径）、预览区（选中文本或当前文件路径）、命令补全（命令内容）三处优先；释放后自动 OSC52/系统剪贴板，无二次确认；失败回退并提示。
8. **移除成功提示**：移除「已在高窗口执行 vim」「已从归档解压」等成功完成通知；保留错误/警告/确认；例外写 NOTES。
9. **非焦点侧选中背景**：光标行（TopLine）与 Visual 可视选区均调整背景色，与大小/日期色区分。
10. **日期列对齐**：修复长文件名条目日期列错位（截断/宽度计算），以 `/home/dlt/Downloads` 样本验证。
11. **:archive 显式目标**：支持 `left` / `right` / 目标绝对路径（类似 `:extract`），其它参数默认。
12. **上下文隔离**：补全 Normal 的 `dd`/`d` 仅作用于外部命令历史，不与目录删除共享实现。

**OUT_OF_SCOPE**
- 不引入新依赖；不把成功提示扩展到警告/错误；不做鼠标拖选的图形化选择。

## M121 — 预览区行为统一（2026-12-01 蒸馏）

**来源**：用户 2026-12-01 goal（顺序 VIEW-W → VIEW-FRECENCY-W → VIEW-DOC）。冲突以本清单为准。

**MUST**

1. **VIEW-W（`:view`/`w`）**：关预览时打开对侧预览，状态栏左显示 `-- 预览--`；再按 `w` 关闭并把焦点显式还给列表。所有类型（含图片）直接渲染内容，图片走 ratatui-image 协议探测/halfblocks 回退。焦点在列表时 `w` 后焦点仍在列表，`Tab` 进入预览。预览焦点支持 `Tab` 返回列表、`j/k/gg/G/n/N/yy/v/V`、`/` 即时高亮、数字前缀（如 `5j`）、`z M` 最大化/半屏、`w`/`Esc` 退出预览且焦点回列表。yy 复制当前行，`v`/`V` 选择文本、`y` 复制选区；不得触发目录文件操作。状态栏 `N/M`：列表=文件索引/条目数；预览=滚动位置/总行数；预览搜索=当前匹配/总匹配。内容随列表光标自动更新、切文件不残留。
2. **VIEW-FRECENCY-W**：同预览焦点键位与状态栏三态，但列表态 `N/M`=过滤后当前匹配索引/匹配总数；选中图片仅显示元数据（尺寸/格式），其它类型直接渲染内容；`w` 开/关焦点回 frecency 列表。
3. **VIEW-DOC**：GUIDE/SPEC/NOTES/ACCEPTANCE 四处同步，说明焦点切换、`z M` 两键序列、`yy/v/V` 文本上下文语义、状态栏三态、frecency 图片仅元数据的理由。

**OUT_OF_SCOPE**
- 不改 frecency 评分/候选来源/pick 只读/Esc 逐级退出；不引入新 TUI 框架或依赖。
**MUST 补充（VIEW-W / VIEW-FRECENCY-W / VIEW-DOC）**
- `:view`/`w` 与 frecency `w` 共享同一预览区 Vim Normal 键位组件；`yy`/`v`/`V`/`y` 仅作用于预览文本，按上下文隔离，不得触发文件删除/跳转等列表语义。
- 关闭预览（`w`/`Esc`）后焦点显式回原列表 pane；`Tab` 只切换焦点，不关闭预览。
- `z M` 为两键序列、大小写敏感；`zz` 保留视口居中（ZKEY-4），`zt/zb` 不变。
- 状态栏 `N/M` 三态见 M121-1/M121-2 列表；搜索输入与 `n/N` 跳转显示匹配计数，`Esc` 后恢复滚动/总行。
- 图片：`w`/`:view` 渲染本体（ratatui-image 协议探测/halfblocks 回退）；frecency 仅元数据。
- 预览区状态 × 按键 × 结果的完整行为矩阵见 `docs/VIEW-CONTRACT.md` §3–§6；本节只保留 MUST 边界，不复制键位表。

## M122 — 预览行为契约落盘（2026-12-01 蒸馏）

**来源**：用户提供的对话分享（DeepSeek），内容是「把预览行为提取为持续有效的行为契约，而非一次性执行指令」。按 AGENTS §8 蒸馏；代码主体已在 M121 实现，本批次负责核对差异并落盘。

**MUST**
1. 新增 `docs/VIEW-CONTRACT.md`（原名 PREVIEW-CONTRACT，CONTRACT-1 起改名）与 `docs/CONTRACT-TEMPLATE.md`：用 S0–S3 状态定义 + 行为矩阵描述 `:view`/`w` 与 frecency `w` 两个入口的共享/差异；只写行为规则，不写理由/任务编号。
2. 核对并补齐契约与实现的差异：S1 再按 `w` 关闭预览；预览焦点单键 `y`（可视选择后）复制选区、`yy` 复制当前行；`/` 输入期两入口均实时高亮并显示匹配计数；S1（预览已开、焦点在列表）状态栏也显示 `-- 预览--`。
3. 更新 `AGENTS / SPEC / GUIDE / ACCEPTANCE / NOTES / STATE / TASKS / PLAN`：行为规则只写一次（CONTRACT），其它文档引用；理由进 NOTES。

**OUT_OF_SCOPE**
- 不把 goal 原文或聊天全文复制进文档；不为其它功能域新建契约（仅提供模板）。

## M123 — 命令模式行为契约（2026-12-01 蒸馏）

**来源**：用户提供的 DeepSeek 分享（对上一版命令补全契约的修正）。按 AGENTS §8 蒸馏；行为规则只写入 `docs/COMMAND-CONTRACT.md`，本 SPEC 仅保留 MUST 边界。

**MUST**
1. 新增 `docs/COMMAND-CONTRACT.md`：S0 未激活 / S1 Search / S2 Normal / S3 Visual 的状态定义与行为矩阵；S1↔S2 用 `Esc` 与 `/`，`Tab` 仅 S1 导航；`Ctrl-C` 在 S1/S2/S3 直接取消回 S0；S3 为 Vim Visual（`j/k` 扩展选区、`t` 标记、`d` 删除、`yy` 复制、`v/Esc` 退出）。
2. 代码对齐：Esc 语义不依赖输入是否为空；S2 背景覆盖整个命令框且只显示 filter 内容，不显示 “Normal” 字样；状态栏左侧显示 `-- Normal --` / `-- Visual --` / 命令提示；S2 支持 `v/t/J/K`、`/`、`dd/d`、`yy`；S3 `j/k` 扩展选区、`v/Esc` 退出；内部命令 `dd/d` 拒绝删除。
3. 内置变量对内部/外部命令都生效，新增带引号变体 `%"f`/`%"F`/`%"d`/`%"D`；外部命令在焦点栏当前目录执行。
4. 文档同步：AGENTS/SPEC/GUIDE/ACCEPTANCE/NOTES/STATE/TASKS/PLAN 引用契约，不复制矩阵。

**OUT_OF_SCOPE**
- 不复制聊天原文或 goal 全文；不引入新依赖；命令历史/frecency 评分语义不变。

**契约引用**：命令模式的完整状态矩阵见 `docs/COMMAND-CONTRACT.md` §2–§8；本节只保留 MUST 边界。

## M124 — 列表与状态栏三处修复（2026-12-01 蒸馏）

**来源**：用户 2026-12-01 goal，按 AGENTS §8 蒸馏；先诊断根因再改。

**MUST**
1. LAYOUT-FIX-1：诊断右栏日期截断根因；左右栏等宽且日期列完整显示 `yyyy-mm-dd HH:mm:ss`；宽度不足时降级为 `MM-DD HH:mm`，再不足才截断文件名（日期优先完整）；两栏日期完整度一致。
2. STATUS-FIX-1：状态栏三段 `[左:模式/提示] [中:弹性空白] [右:文件信息组]`，右段整体右对齐，内部 `文件名·大小·日期 → rwxr owner → N/M`；取当前焦点栏条目；GUIDE 同步。窄终端按 短日期→尾部截断文件名→最后压缩 rwx/NM 降级。
3. LIST-FIX-1：大小/日期列右对齐；文件名超长时尾部截断且保留扩展名；列宽自适应但大小/日期有固定最小宽度；左右一致。
4. 文件名截断默认尾部截断（保留扩展名）；若用中间截断须在 NOTES 记录理由。

**OUT_OF_SCOPE**
- 不改双栏焦点/导航语义；不改 N/M 与模式提示的位置语义（除本需求明确要求）。

## M125 — 左栏 git 占位列溢出修复（2026-12-01 蒸馏）

**来源**：用户实测确认后授权修复（超长文件名在左栏日期溢出，右栏正常）。

**MUST**
1. 仅当 `git_col == true` 时渲染 3 列 git 状态占位；为 false 时不得写入占位空格。
2. 名称预算与渲染同源，左右双栏分别按各自宽度计算；80×24 下两栏日期完整度一致。
3. 补一条回归测试。

**OUT_OF_SCOPE**：不改双栏 50% 比例、导航/焦点语义。

## M126 — 分层文本选择复制（2026-12-01 蒸馏）

**来源**：用户 2026-12-01 需求确认；取代 M120-7 “无图形化选区、预览复制文件路径”的限制（M120 OUT_OF_SCOPE 中“图形化选择”条目不再适用，以本节为准）。

**MUST**
1. **文本选区复制（纯文本区域）**：预览区（`:view`/`w`、frecency 预览）、帮助页、tutor、diff 补丁面板支持鼠标拖选；释放后复制**渲染缓冲区中选中的可见文本**（所见字符），不复制文件路径。选区按单元格/显示宽度计算，宽字符续格不重复计入，支持跨行；行尾不补人造空格。
2. **语义复制保持不变**：文件列表拖选复制条目完整路径（按行拼接）；命令补全拖选复制输入内容。语义区域不绘制文本选区高亮，不改现有语义。
3. **视觉反馈**：文本选区在渲染后叠加高亮，样式复用主题 Visual/选中色；主题缺失时回退反色。仅在 `mouse_capture=true` 且选区活跃时显示。
4. **鼠标交互共存**：按下后移动超过 1 个单元格进入选区；单击仍保持焦点/打开/菜单/滚轮既有行为；拖选释放后清除选区。鼠标捕获启用时，终端原生选择不作为默认路径。
5. **逃生舱**：新增 `[ui] mouse_capture = true|false`（默认 `true`）。`false` 时启动及外部命令恢复后均不启用鼠标捕获，rvifm 不处理鼠标事件，终端原生选择生效；鼠标点击/滚轮/右键菜单不可用。
6. **剪贴板回退**：OSC52 优先；失败后按平台 best-effort 尝试剪贴板命令（`wl-copy`/`xclip -selection clipboard`/`pbcopy`/Windows `clip`）；均失败时状态栏给出可读错误。复制成功不强制状态栏提示（沿用 M120-8 静默成功口径）。
7. **冲突决策**：有有效文本选区时复制选中文本；无有效文本选区时，文件列表/命令补全保持原语义；纯文本区域无选区释放不做文件路径兜底复制，状态栏提示“无可复制内容”。

**OUT_OF_SCOPE**：不做全局任意屏幕区域的通用文本选区；不改变文件列表拖选为文本复制；不引入 GUI 剪贴板 crate；不承诺所有终端/复用器的 OSC52 行为一致。

## M127 — 契约改名与状态栏模式标识（CONTRACT 批次，2026-12-01 蒸馏）

**来源**：用户 2026-12-01 需求确认（DeepSeek 分享链接蒸馏）：`PREVIEW-CONTRACT` 改名 `VIEW-CONTRACT`，新建 `STATUSLINE-CONTRACT`，统一状态栏模式标识。偏差裁决（用户已确认）：VIEW-CONTRACT 内容以仓库现版为准（保留 M126 §3.5 鼠标拖选矩阵），不整体替换为链接草稿版；只改名 + 调整状态栏引用。

**MUST**
1. **CONTRACT-1 改名与新建**：`docs/PREVIEW-CONTRACT.md` 重命名为 `docs/VIEW-CONTRACT.md`（保留现版内容）；新建 `docs/STATUSLINE-CONTRACT.md`（状态栏三段结构 + 模式名映射表）；全局替换 `PREVIEW-CONTRACT` 引用（AGENTS/SPEC/GUIDE/NOTES/ACCEPTANCE/STATE/代码注释），仓库无残留；COMMAND-CONTRACT 更新引用并注明"状态栏显示名见 STATUSLINE §3"；AGENTS 文档导航加 STATUSLINE-CONTRACT 条目。
2. **CONTRACT-2 只读审计**：对照契约逐项检查状态栏实现：①焦点图标 ◀/▶；②模式名英文大写且与映射表一致；③`-- 预览--`/`-- Normal --` 等旧文案残留；④背景色统一 token；⑤焦点切换时模式名更新。报告写 `docs/REVIEW.md`「状态栏审计」章节（| 契约要求 | 当前实现 | 状态 | 代码位置 |），不改代码。完成后暂停，输出审计摘要待用户确认。
3. **CONTRACT-3 按审计实现**：`<焦点图标> <模式名>` badge（主题背景 token）；替换全部旧文案为映射表模式名（`NORMAL`/`VISUAL`/`FRECENCY SEARCH`/`FRECENCY NORMAL`/`VIEW`/`FRECENCY VIEW`/`COMMAND` 系列）；焦点切换联动；移除旧文案分支。可按"旧文案→焦点图标→背景色"分三次提交，同一轮内完成。
4. **职责边界**：模式名映射唯一事实来源是 STATUSLINE-CONTRACT §3；功能契约只定义状态、不写状态栏文案；三份契约职责不重叠。
5. **焦点图标**：`◀`/`▶` 纯文本，不依赖 Nerd Font；Nerd Font 图标仅作可选增强。
6. **停止规则**：任一任务编译/测试迭代超过 5 轮，NOTES 记卡点、STATE 标 blocked。

**OUT_OF_SCOPE**：不改变状态栏右段（文件信息 + 权限 + N/M）布局；不引入 Nerd Font 硬依赖；不改 VIEW/COMMAND 契约的行为矩阵（仅引用调整）。

**MUST（2026-12-01 用户增补）**
7. **CONTRACT-4/5 契约实现核查**：用户指出 COMMAND-CONTRACT 与 VIEW-CONTRACT 实测未全部落地。逐条对照契约矩阵核查实现（只读审计先行，差异清单写 REVIEW.md），缺失项逐条修复；行为变更须回归测试；每份核查完成后暂停向用户汇报差异与修复方案，确认后修复。顺序：CONTRACT-3 → 4 → 5。

## 6. 待定事项

6.1 为已定稿项，作为执行依据，不再需要每轮决策；6.2 为仍未拍板项，执行到对应任务时必须先决策并写入 `NOTES.md`。

### 6.1 已定稿（2026-11-11）

- **许可证**：`MIT OR Apache-2.0` 双许可。前提是独立重实现，不复制、不逐行翻译 vifm 源码。
- **crates.io 名称**：`rvifm` 已确认可用（2026-11-10 查询返回 404）；若未来被占用，包名改用 `rvifm-tui` 或 `rvifm-cli`，二进制名始终保持 `rvifm`。发布时机为 M0 全部任务完成且 Linux + Windows CI 全绿之后，首个版本号 `0.1.0-alpha.1`，不发布空包占名。
- **Office 解析库**：`office_oxide`，固定 `~0.1.16`；PPTX 复杂对象按上述退化策略处理。
- **PDF 文本提取库**：`pdf-inspector =1.25.2`，关闭 `ocr` / `render-pdfium` / `vision` feature。
- **PDF 视觉后端（exprim，2026-11-11 定稿）**：
  - **非默认依赖**：`exprim = { version = "=0.4.0", optional = true }`，只在非默认 `pdf-visual` feature 下编译；**默认构建的依赖树不得包含 `exprim`**（用 `cargo tree` 验证）。`Cargo.lock` 入库以锁定完整传递依赖。
  - **探测顺序**：`pdf-inspector =1.25.2` 文本提取 →（启用 `pdf-visual` 时）`exprim =0.4.0` 栅格化 → 可选 `pdftoppm`（Poppler）/ `mutool`（MuPDF）→ 提示 + 系统 opener。不得跳过文本提取直接进入视觉渲染。
  - **护栏**：`ExportOptions.max_pixels` 限制在预览窗格级别（**200 万–400 万像素**，覆盖 exprim 默认的 1 亿像素预算）；限制输入 PDF 文件大小；release profile 保持 `panic = "unwind"`（不得设为 `abort`，exprim 依赖 `catch_unwind` 隔离渲染错误）。
  - **转正复评条件**（不阻塞当前方案）：见 [NOTES.md](NOTES.md) §4.8。
- **pending 合并职责（2026-11-19 定稿）**：`events.pending` 合并只在 `record` / TUI 启动路径执行；`pick` 走只读 open，不写 redb、不更新任何 tick。理由与放弃方案见 NOTES §10「AUDIT-1 方案拍板」；执行 AUDIT-1。
- **keyword 长度分工（2026-11-19 定稿；2026-12-19 TUI `:keyword` 移除）**：单字符 keyword = marks 两键导航（`'<char>`）；多字符 keyword = `o` / `:j` / `:J` 搜索的高优先级匹配。`:bmark` 等 vifm 命令与 `m<char>` 共用 frecency 数据；TUI `:keyword` 已移除，CLI `record --keyword` / shell `M` 保留。见 M25-2 与 NOTES §10。
- **发布规则（2026-11-19 定稿；2026-12-05 由 REL-8 取代）**：任务列表全部完成（所有任务已勾选或明确 `deferred`）时，Agent 输出收尾报告并停止，**不**自动更新版本、推送 tag、创建 GitHub Release 或 publish crates.io；两个发布通道都只由用户明确指令发起（见 SPEC REL-8、AGENTS §3 停止条件 4）。历史记录：本规则曾要求在任务全部完成后自动发布 0.9.0（0.9.0 已于 2026-11-20 发布；0.10.0 于 2026-11-21 经用户决策跳过）。
- **compaction 阈值（2026-11-19 定稿）**：默认 5000 条事件触发 compaction；惰性触发机制由 AUDIT-4 实现，阈值配置面随该任务落地。
- **短别名（2026-11-19 定稿，2026-12-06 撤销）**：曾提供 `rv` 二进制别名；现由 ALIAS-REMOVE 移除，只保留 `rvifm`，本地别名创建方法见应用内 `:help`。项目名、crate 名、主二进制名仍为 `rvifm`。

### 6.2 仍待定

（无。RANK-DOC 四项已于 2026-12-02 由用户拍板并落地：P1 广告语原文照登；P2 符号仅文档记录、零代码改动；P3 GUIDE 颜色表同步现有代码 token；P4 升级符号**仅用于信息行**，徽章条不渲染符号，作为 TUTOR-BADGE-2 附加项落地、不新增任务编号。理由见 NOTES。）

> RANK-DOC 决策已落定并执行，不再列为待定。

> 已定稿不再列此处：keymap-rs 降级（自写 Trie，NOTES 2026-11-13）、tar 变体排期（M7-8/M26-4）、大目录性能阈值（M6-4 已验收）、pending 合并职责、keyword 长度分工、发布规则、compaction 阈值、短别名 `rv`（均 2026-11-19）。

## SEARCH — O/:find/:grep 交互式搜索结果视图（2026-12-01，蒸馏自 DeepSeek 对话）

**背景**：参考 frecency 的 Vim 模式与 view 支持，为 O（:find）和 :grep 增加完整的交互式搜索结果视图契约。实时扫描后端（M55-2 的 spawn_live_find / InputMode::LiveFind / O 触发 / 深度20护栏）已完成，本批次在此基础上叠加 S1/S2/S3 状态机。

**MUST**：
- 新建 `docs/SEARCH-CONTRACT.md`，定义 S0–S3 状态 + S2'/S3' 查看区的完整行为矩阵
- O 进 S1（Search 模式）：顶部输入框 + 实时递归扫描 + ↑/↓/Ctrl-J/K/Tab 导航结果列表（焦点在输入框）+ Enter 进 S2 + Esc/Ctrl-C 直接回 S0
- `:find pattern` / `:grep pattern` 保持一次性扫描、直接进 S2 的语义，不破坏现有命令行形式
- S2（Normal 模式）：j/k/gg/G 导航结果 + 对侧预览跟随（`:find` 默认不显示对侧、`Tab` 进入；`:grep` 默认显示，见 SEARCH-CONTRACT §4.1）+ `/` 回 S1（保留 query）+ Tab 切 S2' + v 进 S3 + t 标记 + J/K 连续选中 + l/Enter 定位结果（文件→父目录、目录→cd）+ yy 复制路径 + Esc/Ctrl-C 回 S0
- S3（Visual 选择）：v 进 Visual + j/k 扩展/收缩 + t 标记选区 + yy 复制多行路径 + v/Esc 回 S2 + Ctrl-C 回 S0
- S2'/S3' 查看区**完全复用** VIEW-CONTRACT §3.3/§3.4，不另写一套查看逻辑
- STATUSLINE-CONTRACT §3 增 6 行映射：FIND SEARCH / FIND NORMAL / FIND VIEW / GREP SEARCH / GREP NORMAL / GREP VIEW
- 结果列表只读：dd/d 不执行删除（搜索结果是只读视图）；唯一例外是 `:replace` 修改条目指向的文件内容并刷新列表（REPLACE 批次，见 SEARCH-CONTRACT §6）
- 深度 20 + 条目 50,000 护栏；超出停止并提示
- `:grep pattern` 结果条目为 `路径:行号:内容`，查看区定位到命中行并高亮

**SIMPLIFIED**：
- SEARCH-2 实时流式 UI 若实现成本过高，可先交付"输入后回车才扫描"的简化版，实时流式标记为 deferred
- `:grep` 的 S1 交互模式（无 pattern 进 S1 输入）可选，若实现则与 O 共享 S1 但数据源为内容搜索
- `J/K` 在 S2 连续选中可在 SEARCH-4 内落地，不阻塞 SEARCH-3

**OUT_OF_SCOPE**：
- 搜索结果列表的 dd/d 删除语义（只读视图）
- 远端（SSH/SFTP）递归搜索（SPEC M17 已定）
- 异步并发 grep（当前 grep 走后台线程流式即可）
- 结果持久化（搜索结果是临时虚拟目录，退出视图即清）
- 搜索结果的多标签共享（每个 tab 独立）
- 搜索历史 / query 历史（不进 frecency，退出即丢）

**硬约束**：
- S1 的 Esc 回 S2（不退出）——FIND-UNIFY 2026-12-07 修订，替代早前「直接退出到 S0」；与 frecency 的"S1→S2→S0"仍不同，理由见 NOTES
- 查看区完全复用 VIEW-CONTRACT 组件，零新增逻辑
- 不破坏 `:find pattern` / `:grep pattern` 现有命令行形式语义
- 扫描在后台线程，UI 不阻塞
- 不引入新的 TUI 框架或外部依赖

## TUTOR-BADGE — 向导进度区徽章条重做（2026-12-02 蒸馏；取代 TUTOR-ANIM-R1~R4 视觉方案）

**来源**：用户 2026-12-02 需求。重做 tutor 进度区视觉：移除右侧境界大图与 LineGauge 进度条，改为 11 段带背景色的境界徽章条；修复「向导模块重置」确认弹窗背景透出；模块向导右侧补三行判定/退出快捷键提示。保持 tutor 判定逻辑、进度持久化格式、快捷键语义不变。

**MUST**

1. **进度区结构**：移除右侧境界 ASCII 大图（`TUTOR_RANK_ART` / `render_rank_art`）与 `LineGauge` 进度条；进度区不再固定行数，按实际内容调整高度。
2. **境界徽章条纯函数**：`render_rank_badges(ranks, current, elapsed_ms, width) -> Vec<Line>`；11 个境界各渲染为一个 `Span`，文本格式为「 境界名 」（前后各一空格），背景色 = 该境界主题色；返回实际行数。已达成 = 主题色背景 + 对比前景色；当前 = 主题色背景呼吸（亮度 80%–100% 脉动）+ 文字前景色 shimmer；未达成 = muted 灰背景 + 灰文字。所有动画为纯函数，仅传 `elapsed_ms`，零新 crate。
3. **前景色对比**：按背景 luminance 自动选黑/白（luminance > 0.5 用黑字，否则白字），不硬编码每个境界的前前景色；`animation=false` / NO_COLOR 时静态（不呼吸、不 shimmer），前景色仍按对比度选择。
4. **颜色映射**：严格按境界表取主题 token（入门 muted → 真仙 accent.gold/bright），使用主题 token，不硬编码 RGB。深色背景（渡劫/合体/化神）白字，亮色背景（真仙/大乘/金丹）黑字。
5. **换行与降级**：按 width 自动换行，进度区高度随行数增加，不截断境界名；80 列一行、60 列两行；极窄终端（< 40 列）降级为只显示当前境界及前后各一个，中间用 `…` 表示省略（宽屏不省略）。
6. **进度区高度自适应**：总高度 = 境界条实际行数 + 信息行 1 行 + 快捷键提示行 1 行；不预留固定空行。信息行格式 `境界名 · 小阶段 · 模块 N/M · 功能点 N/M · 百分比`。宽屏（≥80 列）3 行、60 列 4 行、40 列 4 行；信息行不溢出。
7. **弹窗不透明**：tutor 全部弹窗（含「向导模块重置」确认框、退出确认、跳过确认等）背景不透明，使用主题 surface/bg 填充；弹窗区域先 `Clear` 清屏再绘制；边框使用主题焦点边框色，与 tutor 主弹窗一致。不要求用户配置。
8. **模块向导右侧三行提示**：选中具体模块后的模块向导界面，在右侧「掌握进度 …」下方显示三行左对齐提示 `[Ctrl+Y] 掌握`、`[Ctrl+N] 未掌握`、`[Ctrl+Q] 退出`，muted 前景色；与进度区底部导航类提示不重复（底部保留 `j/k=选择` 等），窄屏仍可读且不挤压左侧学习内容区。按键行为与提示一致（Ctrl+Y/N/Q 分别掌握/未掌握/退出）。
9. **文档**：GUIDE.md 更新 tutor 视觉说明（徽章条、颜色递进表、对比前景色规则、换行/降级、animation 开关、右侧三行提示、弹窗不透明为修复项）；NOTES.md 记录放弃右侧大图与 LineGauge 的理由、徽章条替代 Sparkline 的理由、luminance 前景判断的设计、弹窗背景透明根因与修复。
10. **门禁**：每任务 `cargo fmt` / `cargo clippy -- -D warnings` / `cargo build` / `cargo test` / `--version` 全绿；TUI 改动按 ACCEPTANCE 用 `TestBackend` 验证；`harness_check` 通过；零新 crate、不触发版本 bump。

**SIMPLIFIED**

- 徽章条换行若与现有布局冲突，优先保证 80 列一行显示；窄屏换行作为增强。
- 呼吸/ shimmer 用纯函数按 `elapsed_ms` 计算，不引入定时器、不改主循环（沿用 TUTOR-ANIM 的 `OnceLock<Instant>` 时间轴口径）。

**OUT_OF_SCOPE**

- 不改 tutor 判定逻辑（Ctrl+Y/N/Q、Mastered/Skipped/错题本）、进度持久化格式、快捷键语义与 tutor 条目维护规则。
- 不恢复 Sparkline / LineGauge / 右侧大图；不引入图形化或新 TUI 框架；不为弹窗引入用户配置项（修复项默认生效）。


## RANK-DOC — 修仙境界文档汇总（2026-12-02 蒸馏自用户文档；**待确认后执行**）

**来源**：用户 2026-12-02 提供的《修仙境界文档汇总》三块内容（README 广告段落 / GUIDE 修仙境界章节 / Tutor 界面视觉说明）。按 AGENTS §8 蒸馏：REQ 入本节、WHY 与冲突入 NOTES、验证入 ACCEPTANCE §132、任务登记 TASKS。文档自带"以代码为准"要求，故阈值/符号/颜色表须先核对实际代码再落笔。

**MUST**

1. **README 广告段落**：在 README 定位 quote（第 3 行）之后、当前状态行之前插入用户给定原文（🧘 修仙广告 4 行）；不改变 README 既有客观定位（"参考 vifm 的交互范式，但不是 fork，也不追求行为级兼容"），不新增安装/版本状态表述（避免与 harness R7/R11 冲突）。
2. **GUIDE 修仙境界章节**：置于 tutor 章节内，含 11 境界表（文档图标 / TUI 符号 / 掌握进度 / 解锁条件 / 境界描述）+ 初期/中期/后期/圆满四小阶段说明。表的阈值与符号**必须以代码为准**，不得照抄草稿的均分映射。代码实际值（`TUTOR_RANKS` + `tutor_rank`）：入门 ≥0%（且 0 掌握）、炼气 ≥1%（首项掌握即使整数百分比为 0 也入炼气）、筑基 ≥5% **且 `core_nav` 全部掌握**（core_done 时即使更低百分比也提升）、金丹 ≥15%、元婴 ≥30%、化神 ≥45%、炼虚 ≥60%、合体 ≥75%、大乘 ≥90%、渡劫 = 100% 且有错题、真仙 = 100% 且零错题（代码哨兵 101）。四小阶段仅对炼气～大乘按当前区间四分位计算。
3. **颜色递进说明**：颜色表须与 TUTOR-BADGE 已落地的 token 映射同步（入门 `text.muted` → 炼气 `accent.deep` → 筑基 `accent.tertiary` → 金丹 `accent.primary` → 元婴 `success` → 化神 `blue_dim`/`info` → 炼虚 `accent.secondary` → 合体 `orange_dim`/`warning` → 大乘 `yellow`/`warning` → 渡劫 `error` → 真仙 `accent.gold`/`accent.bright`）；文档中的十六进制色值仅作"从凡到仙"叙事示意，TUI 不硬编码 RGB；`accent.purple` 不是 opaline 标准 token，若采用须给出回退链。
4. **符号处理（默认仅文档）**：TUTOR-BADGE 的进度区只渲染境界名、不渲染符号，符号仅存于 `TutorRank.symbol`（`label()` 为 dead_code，测试 m641 断言 ▤）。默认文档表保留"文档图标 / TUI 符号"两列并注明符号不在徽章条渲染；是否改代码符号或重新引入符号需用户拍板（见 §6.2）。
5. **Tutor 界面视觉说明**：与 GUIDE 现有「TUTOR-BADGE 进度区视觉」节交叉引用，不重复整套徽章规则；用户第三块"将升级符号应用到 tutor 相关显示中"归为可选升级，默认不执行（见 §6.2）。
6. **门禁**：仅文档改动时不引入依赖；`harness_check` 13 条全绿；README/GUIDE/help 无过期数字；若改代码则 fmt/clippy -D warnings/build/test/`--version` 全绿并更新 m641；不触发版本 bump/tag/GitHub Release（除非用户另行授权）。

**SIMPLIFIED**
- 颜色表与境界表的说明文字可精简为"代码为准"句 + 单表，不必同时维护两份完整表格。
- 可选升级符号（∘/◌/▦/◉/◎/✦/⟡/⬥/✶/ϟ/✵）默认 deferred，不阻塞本批次。

**OUT_OF_SCOPE**
- 不改 tutor 判定逻辑、进度持久化、键位语义、TUTOR-BADGE 视觉与验收（除非用户对颜色 token / 符号显式拍板）。
- 不把广告语写进 SPEC 客观定位或版本状态行；不生成新文档文件（内容并入 README/GUIDE）。

**待用户拍板（阻塞执行，见 §6.2 与 NOTES）**
- P1 README 绝对化广告语"人类历史上第一个…"是否原文照登或软化为梗。
- P2 符号方案：仅文档记录（推荐）/ 改 `TutorRank.symbol` 为 ⊙、↯ 并更新 m641 / 重新引入徽章条（不推荐）。
- P3 颜色方案：GUIDE 表同步现状代码（推荐）/ 改代码 token 为文档建议（需处理非标准 token 与对比色回归）。
- P4 可选升级符号是否应用（默认否）。


## CURSOR-PREVIEW-OPEN — 光标定位/预览加载/Office 打开修复（2026-12-02 蒸馏）

**来源**：用户 2026-12-02 指令。按 AGENTS §8 蒸馏：REQ 入本节，WHY/根因入 NOTES，验证入 ACCEPTANCE，任务登记 TASKS。执行顺序：LIST-CURSOR-1 → PREVIEW-LOADING → PREVIEW-DEBOUNCE → FILE-OPEN → CONTRACT-DOC。

**MUST**

1. **LIST-CURSOR-1 光标定位规则**：规则适用于所有列表类 Normal 模式（目录列表、frecency 结果列表、`:find`/`:grep` 结果列表、命令补全结果列表）。单个删除后光标定位到被删除条目的下一个条目；若下方无条目，定位到上方第一个条目。批量删除（Visual/tag）后光标定位到被删除区块之后的下一个条目；若下方无条目，定位到上方第一个条目。粘贴后光标定位到被粘贴的第一个条目。规则写入 VIEW-CONTRACT/COMMAND-CONTRACT/SEARCH-CONTRACT；代码统一实现 `post_delete_cursor` 与 `post_paste_cursor`，各列表模式共用，不各写一套。`:find`/`:grep` 标准结果视图只读，无删除，跳过。
2. **PREVIEW-LOADING 盲文 spinner**：新增纯函数 `braille_spinner(elapsed_ms) -> &'static str`，帧序列 `⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏`，100ms 切换。所有异步生成的预览类型（文本/图片/Office/PDF/目录 tree 等）加载中显示 `<spinner> 加载中…`，随 tick 动画；加载完成后消失。`[ui] animations = false` 或 `NO_COLOR` 时显示静态 `[⋯] 加载中…`，不闪烁。复用现有 tick 机制，不新增定时器，不引入新依赖。
3. **PREVIEW-DEBOUNCE `w` 预览防抖/取消**：诊断根因后修复。光标移动/鼠标点击后延迟 `[ui] preview_debounce_ms`（默认 100，范围 80–120ms 语义由默认值覆盖；可配置）再发起预览渲染；延迟窗口内再次移动重置计时。已发起旧请求返回时若当前光标已移动则丢弃，不渲染（请求序号/光标快照比对）。加载期间保持上一次内容或显示 spinner，不闪烁空白。优先复用现有 generation/request-id 机制。
4. **FILE-OPEN Office/ODF 默认系统 opener**：诊断根因后修正。归档 VFS 仅对显式归档格式生效：`.zip/.tar/.tar.gz/.tar.xz/.tar.bz2/.tar.zst/.7z`。Office（`.docx/.xlsx/.pptx/.doc/.xls/.ppt`）与 ODF（`.odt/.ods/.odp`）不进入 VFS，`l`/`Enter` 走系统 opener。更具体的 opener 规则优先（对齐 vifm `filextype`/`filetype`、yazi opener 顺序）。不破坏现有 zip/tar VFS 浏览。更新 GUIDE “进入 VFS 的归档格式”与“走系统 opener 的文档格式”。
5. **CONTRACT-DOC 契约与文档同步**：VIEW/COMMAND/SEARCH 契约更新光标定位规则；GUIDE 更新预览加载动画、防抖说明、Office 打开与归档 VFS 适用范围；NOTES 记录统一实现、盲文序列理由、防抖根因方案、Office 误判归档根因修复；ACCEPTANCE 补四项验收；AGENTS 文档导航区确认相关契约引用完整。
6. **门禁**：每任务 `cargo fmt` / `cargo clippy -- -D warnings` / `cargo build` / `cargo test` / `rvifm --version`；TUI 改动按 ACCEPTANCE 用 `TestBackend` 验证；`harness_check` 通过；零新 crate；不改 tutor 判定/持久化/快捷键语义；不触发版本 bump/tag/GitHub Release（除非用户另行授权）。任一任务编译/测试迭代超过 5 轮：提交 WIP 或 stash，NOTES 记录卡点，STATE 标记 blocked，继续下一个不依赖它的任务。

**SIMPLIFIED**

- LIST-CURSOR-1 若 frecency/`:find`/`:grep` 在某模式下确无删除/粘贴能力，契约写明“只读/不适用”，代码不强行加能力。
- PREVIEW-LOADING 可先覆盖已有 `预览生成中…`/`图片解码中…`/`Markdown 渲染中…` 占位；同步预览类型无 spinner。
- PREVIEW-DEBOUNCE 若现有 generation 机制已足够丢弃旧结果，仅补时间防抖与配置项；不重写预览架构。

**OUT_OF_SCOPE**

- 不引入新依赖；不改变 tutor 判定逻辑、持久化格式、快捷键语义。
- 不扩展归档 VFS 支持 Office 写入；不改变 zip/tar/7z 等显式归档的只读 VFS 行为。
- 不新增通用动画框架；spinner 仅用于预览加载提示。

## CMD-EXT — 命令模式扩展：输入法/回车补空格/帮助参数面板（2026-12-02 蒸馏）

> 来源：用户 2026-12-02 指令（前序 agent 从 `ed59c326` 起未落实）。按 AGENTS §8 蒸馏；行为矩阵只写入 `docs/COMMAND-CONTRACT.md`，模式名只写入 `docs/STATUSLINE-CONTRACT.md` §3。顺序：CMD-EXT-1 → 2 → 3 → 4 → 5。

**MUST**

1. **CMD-EXT-1 输入法自动切换（可选）**：新增 `[ui] command_mode_force_ascii = true|false`（默认 `false`）。为 `true` 时进入命令模式（S1）尝试切英文、退出（S0）恢复进入前状态；工具不可用/无输入法框架时静默降级，不阻塞命令模式、不在状态栏报错。**复用现有 `src/ime.rs` 命令后端**（Fcitx/Fcitx5/IBus，零新增 Cargo 依赖），不引入 `im-switch` crate、不硬依赖。此功能仅在 Linux 下实现，依赖用户桌面的 fcitx5/ibus 命令；Windows / macOS 不启用输入法强制（空操作）。终端 TUI 无法保证可靠性，理由记 NOTES。
2. **CMD-EXT-2 回车补空格 + S4 状态定义**：COMMAND-CONTRACT §2 新增 S4 参数补全状态；§3 矩阵更新：S1/S2 中 `Enter` 填充**具体命令名**（内部命令或已匹配的外部命令）到输入行时自动追加**一个**空格，光标在其后；模糊前缀（未确定具体命令）不追加。S2 选中命令后若该命令有参数 Schema 或参数信息 → `Enter` 进入 S4；否则维持原行为（填充/执行）。STATUSLINE §3 增 `COMMAND ARGS` 映射。
3. **CMD-EXT-3 内部命令参数 Schema**：为至少 `:archive` / `:sync` / `:extract` / `:find` / `:grep` / `:chmod` / `:du` / `:dup` 定义静态参数 Schema（Rust 表）：参数名、候选值、说明。S4 上方显示命令说明、下方显示参数候选；`j/k`/`↑↓` 导航、`Enter` 填充参数到输入行（保持尾部一个空格）、`Esc` 返回 S2、`Ctrl-C` 退出命令模式。Schema 维护方式记 NOTES/GUIDE。
4. **CMD-EXT-4 外部命令 `--help` 轻量解析**：外部命令首次进入 S4 时尝试 `<cmd> --help`（或 `-h`），启发式提取以 `-` 开头的参数行作候选；失败/无输出时 S4 仅显示说明或“无参数信息”，不报错。按命令名缓存结果，避免重复执行。**不集成 carapace-rs**，不追求全量覆盖；局限记 NOTES。
5. **CMD-EXT-5 文档同步**：COMMAND-CONTRACT §2/§3/§5/§7/§9、STATUSLINE §3、GUIDE、NOTES 一致无矛盾；ACCEPTANCE 补 CMD-EXT 节。

**SIMPLIFIED**

- 输入法切换复用 FIX-9 既有 IME worker 与 `[ime]` 后端；`[ui] command_mode_force_ascii` 仅决定命令模式是否单独触发“进入切英文/退出恢复”，不替换既有 Normal/文本输入边界策略。
- 外部 `--help` 解析尽力而为：仅取 `--help`/`-h` 首行输出、启发式匹配 `^\s*-{1,2}[A-Za-z]`，超时不等待；不解析 man、不执行 shell、不引入正则 crate。
- S4 复用命令补全浮层几何与 `CmdComp` 骨架，不新建独立 overlay 组件。

**OUT_OF_SCOPE**

- 不引入新依赖（`im-switch` 仅作可选外部工具概念，不作为 crate）；不集成 carapace-rs 作为全量补全引擎。
- 不改变 S1/S2/S3 既有判定逻辑和快捷键语义（仅 `Enter` 行为按本批扩展）。
- 不做参数值语义校验（S4 仅填充文本）；不修改 `%` 变量展开与命令执行链路。

**门禁**：每任务 `cargo fmt` / `cargo clippy -- -D warnings` / `cargo build` / `cargo test` / `--version`；TUI 改动按 ACCEPTANCE 用 `TestBackend` 验证；`harness_check` 通过；不触发版本 bump/tag/GitHub Release。

## IME-ZOOM — 命令模式输入法默认开启与 z 系列即时刷新（2026-12-02 蒸馏）

**MUST**

1. **IME-ZOOM-1 命令模式输入法默认开启（折中方案）**：`[ui] command_mode_force_ascii` 默认值由 `false` 改为 `true`；进入命令模式时切一次英文，退出恢复进入前状态。命令模式**不参与** 1 秒周期 `force_english` 兜底与 `FocusGained` 兜底——仅进入边界触发一次，避免中文用户在命令模式输入中文内容时被周期打断。工具不可用/无输入法框架时静默降级，不阻塞命令模式、不在状态栏报错。
2. **IME-ZOOM-2 z 系列切换后目录立即应用**：`za`/`zo`/`zm`（隐藏文件切换）与 `zM`/`zO`（过滤器临时重置/恢复）改变 `show_hidden`/过滤器后，目录条目**立即应用**，不等待后台异步加载的下一帧；光标在**新**条目集合上保持原文件/最近邻居。

**SIMPLIFIED**

- 保持 `src/ime.rs` worker 与 `[ime]` 后端，零新增依赖。折中方案仅调整"默认开关"与"周期兜底适用范围"，不改变 FIX-9 既有 Normal/文本输入边界策略。
- 即时刷新仅针对 z 系列低频操作同步刷新目录；其它路径维持 M92-1 后台 `ListLoader`。

**OUT_OF_SCOPE**

- 不改变 za/zo/zm/zM/zO 的键位映射与语义（仅修复应用时机与光标落点）。
- 不改变 tutor 判定逻辑、持久化格式与快捷键语义。

**门禁**：每任务 `cargo fmt` / `cargo clippy --all-targets -- -D warnings` / `cargo build` / `cargo test` / `--version` / `harness_check`；不触发版本 bump/tag/GitHub Release。

## LIST-CURSOR-2 — 粘贴后 fs 监听刷新不得回退光标（2026-12-02 蒸馏）

**来源**：用户 2026-12-02 实测反馈。LIST-CURSOR-1 已写入“粘贴后光标定位到被粘贴的第一个条目”并实现 `post_paste_cursor`，但真实 TUI 按 `p` 后光标仍停在粘贴前条目。根因与方案记 NOTES。

**MUST**

1. 粘贴写入的 `pending_focus_name` 被本轮刷新（`Tab::refresh` / `Pane::refresh`）消费并完成定位后，禁止再用刷新前记录的 `cur_name` 把光标改写回旧条目；无 pending focus 的普通 fs 变更保持原“按名字保持光标”语义不变。
2. 回归测试必须覆盖真实异步时序：粘贴已落盘、`pending_focus_name` 已设置、后台 `ListLoader` 结果尚未收割时 notify 刷新先触发，断言最终光标落在被粘贴文件。
3. 不改变删除后光标定位（`post_delete_cursor`）、普通 fs 变更光标跟随、右栏粘贴定位语义；不触发版本 bump/tag/GitHub Release。

**SIMPLIFIED**

- 仅修正 `refresh_on_fs_change` 中的“旧名回退”分支，不重写 fs 监听/刷新架构，也不改 `pending_focus_name` 的传递方式。

**OUT_OF_SCOPE**

- 不调整 `post_paste_cursor` 的匹配规则；不扩展到右栏光标保持（右栏粘贴定位由 `Pane::refresh` 消费 pending focus 完成，不受该回退影响）。

**门禁**：`cargo fmt` / `cargo clippy -- -D warnings` / `cargo build` / `cargo test` / `--version`；零新 crate；不触发版本 bump/tag/GitHub Release。

## STATUSLINE-3SEG — 三段式状态栏全模式对齐（2026-12-02 蒸馏）

**来源**：用户 2026-12-02 实测反馈与审计（见 REVIEW「状态栏审计」）。STATUSLINE-CONTRACT §1/§2/§4 要求所有模式统一“左 badge + 中段弹性空白 + 右段文件信息组”，实际只有目录列表 Normal 分支完整实现。

**MUST**

1. **SL3SEG-1 共享构造与主题 token**：在 `src/app/render.rs` 抽出唯一的三段式状态栏构造函数（左段 badge + 中段弹性空白 + 右段文件信息组），所有模式复用，不各写一套。badge 背景优先取主题命名样式 `statusline_badge`；未定义时从主题 token `bg.highlight`（背景）与 `text.primary`（前景）推导；两者均缺失才回退 16 色 LightCyan/黑字。回退链与 Light 主题可读性须有测试。
2. **SL3SEG-2 全模式接入**：公共 `status` 分派的所有**可达**分支（Normal/Visual/View/frecency、Command 各态、ViewerSearch、FrecencyPreviewSearch、目录 Search/Filter/Rename、口令与指纹输入）以及 `render_live_find`（FIND/GREP 六态）与 `render_frecency_panes_with_msg` 覆盖层，最终渲染都必须经过共享构造。FIND/GREP 与 FRECENCY 的模式名须显示在**状态栏 badge**（带焦点图标与统一背景），不得只在 pane 标题行或纯文本提示里出现；覆盖层不得在绘制后清空状态栏。
3. **SL3SEG-3 映射表与回归测试**：STATUSLINE-CONTRACT §3 为新增 badge 的模式补映射行（模式名英文大写）；ACCEPTANCE 补对应条目。回归测试用 `TestBackend` 断言各模式状态栏最终帧含 badge 文本、焦点图标、右段文件信息（`N/M` 与当前条目名）及 badge 背景色；覆盖层用例须断言最终帧而非中间帧。

**SIMPLIFIED**

- 全屏弹窗（确认框、菜单、帮助、向导、作业详情等）有独立的覆盖层状态栏约定，不在本批次改造范围；保持“提前 return，不可达”分支现状。
- 中段弹性空白沿用现有 `unicode_width` 计算口径；右段沿用 M124 的三段文件信息格式，不重排字段。

**OUT_OF_SCOPE**

- 不改变任何模式按键语义、键位映射、状态机转换；不新增 crate；不改 tutor 判定与持久化。
- 不修改 STATUSLINE-CONTRACT §3 已有映射行的模式名；仅追加新行。

**门禁**：`cargo fmt` / `cargo clippy -- -D warnings` / `cargo build` / `cargo test` / `--version` / `harness_check`；不触发版本 bump/tag/GitHub Release。

## OVERLAY-OPAQUE — 七个全屏覆盖层背景透出修复（2026-12-02 蒸馏）

**来源**：用户 2026-12-02 “验证全屏弹窗覆盖层”审计。21 个覆盖层均渲染无 panic，但 FileInfo/TrashMenu/DupView/DuView/Queue/JobDetail/Jobs 七个全屏带边框覆盖层未 Clear 也未铺主题背景，底层目录列表从弹窗内部透出（与 TUTOR-BADGE-3 / M46-7 同类问题）。

**MUST**

1. **OVERLAY-OPAQUE-1** 上述七个覆盖层在绘制前对 `frame.area()` 执行 `Clear`，并用主题 surface/bg 样式铺满整块区域（复用 `tutor_surface_style()`：surface → bg.base → bg.panel → Black/White 回退）；不得硬编码具体 RGB。边框仍用主题焦点色，标题提示文案不变。
2. **OVERLAY-OPAQUE-2** 新增 `TestBackend` 回归测试：在含 20 个文件的目录渲染七个模式，断言弹窗内部行不出现底层文件名、边框与提示标题仍存在；`cargo fmt` / `clippy -D warnings` / `build` / `test` / `--version` / `harness_check` 全绿；不触发版本 bump/tag/GitHub Release。

**SIMPLIFIED**

- 居中弹窗（Confirm 系列、TutorResetConfirm、TutorList/Search、ArchiveDialog、JumpSelect）已对自身矩形 Clear，外围露出底层属预期，不改。
- HelpView/HelpSearch、SortDialog/HistoryMenu/ContextMenu 已不透明，不改。

**OUT_OF_SCOPE**

- 不改变七个覆盖层的按键语义、标题文案与数据加载逻辑；不调整三段式状态栏。

## I18N — 英文文档分层与滞后基线（2026-12-03 蒸馏，同日调整）

**来源**：全面审计报告（2026-12-03）§8 M131「英文界面/文档」，用户 2026-12-03 裁决范围与三处调整（tutor 界面文字提级、发布不自动翻译、补滞后基线；见 NOTES 同日条目）。核心原则：**中文唯一事实源，英文派生视图**。

**分层**

| 层 | 内容 | 处理 |
|---|---|---|
| L0 | AGENTS / PLAN / TASKS / ACCEPTANCE / STATE / NOTES / REVIEW | 不译（Agent 执行协议与每轮流水；英文档不作为验收依据） |
| L1（第一梯队，发布前更新） | `README.en.md`、`GUIDE.en.md`、tutor 界面文字（导航提示 / 按钮 / 状态栏） | 手动发起翻译；头部标 commit 基线；不进指标扫描 |
| L2（第二梯队，派生译本，2026-12-31 裁决） | `CHANGELOG.en.md`、`COMPARISON.en.md`、双语 `CONTRIBUTING.md`、部分译 `SPEC.en.md`（目录/核心 MUST 边界摘要）、`CONTRACT-MATRICES.en.md`（9 份契约状态×按键矩阵摘要） | 面向用户/贡献者的派生译本；中文为唯一事实源，英译本不作为验收依据、不进 `doc_metrics` 扫描、头部标基线 |
| L3（部分落地） | TUI 其他界面文字（`help.txt` / 状态消息）全量 i18n | 已由 `I18N-RT-2/3` 最小集与 tutor 分批英译部分落地，其余硬编码标 TODO 后续批次 |

**MUST**

1. **I18N-1 英文 README**：`README.en.md` 作为对外分享最小集（定位 / 与 vifm 对比 / 核心特性 / 安装 / 快速开始 / 配置理念 / 非目标 / 链接回中文文档）；首行标「译自 README.md（中文权威）；数字勿手改」**并加滞后基线注释** `<!-- Translated from README.md @ <commit-hash>, version <x.y.z> -->`；中文 README 文档导航加英文入口。
2. **I18N-2 数字门禁**：`scripts/doc_metrics.py --json` 输出 `version`（读 `Cargo.toml`）与英文档头部基线 hash；harness R16 扩展校验英文档版本号与 `Cargo.toml` 一致、不含过期统计（127 项 / 100% 覆盖等）、中文 README 含英文入口链接。英文档**不进指标扫描**。
3. **I18N-3 第一梯队完整版**：`GUIDE.en.md` + tutor 界面文字英文化；两者头部同样标 commit 基线。手动发起、用户审校后合并；不在发布时自动执行。
4. **I18N-4（可延期；2026-12-31 由 I18N-RT-3 取代并关闭）**：tutor 126 项条目内容英文版；不进入 `doc_metrics` 扫描，不冲击 126 项计数。
5. **I18N-5（另立项；2026-12-31 由 I18N-RT-2 取代并关闭）**：TUI 全面 i18n（`help.txt` / 状态消息 / 配置模板），与文档翻译分开。
6. **发布前检查**（见 AGENTS.md §3「发布前检查（I18N）」）：只检查基线 hash/版本并输出滞后提醒，不自动翻译；翻译由用户确认后作为独立任务发起。
7. **I18N-NAV 多语言导航**：`README.md` 与 `README.en.md` 顶部提供双向语言导航链接（中文/英文，并可指向对应语言的用户手册）；英文基线注释仍位于 `README.en.md` 头部 6 行内，不因导航链接破坏 `harness_check` R16 校验；不自动翻译滞后英文档。

**SIMPLIFIED**

- 英文档不硬编码向导项数/命令覆盖率等统计，只写版本号与基线 hash；这些数字以中文 README/GUIDE 与 `doc_metrics.py` 为事实源。
- tutor 界面文字先译、条目内容后译；「计数翻倍」担忧由「英文文件不进指标扫描」解决，不构成降级理由。
- 不翻译 harness 文档；发布门禁只保证英文档不误导用户，不保证每次发布都最新。

**OUT_OF_SCOPE**

- 不把发布流程改为自动翻译；不新增 crate；不触发版本 bump/tag/GitHub Release。
- 英文文档不作为验收依据；行为变更以中文契约 / SPEC 为准。

**门禁**：`harness_check` 十六条规则全绿；`--version` 冒烟；英文档头部基线可解析；不触发版本发布。

## I18N-EXPAND — 中文同步对齐与面向贡献者的派生英译（2026-12-31 用户确认；见 NOTES 同名节）

**MUST**

1. **I18N-EXPAND-1 中文同步 + 门禁扩展**：补 `CHANGELOG.md` `[Unreleased]`（ANDROID-TERMUX-1 / CMD-UX-A·B1·B2·B3 / I18N-RT / TUTOR-COVER / I18N-NAV）、`README.md` `[ui] language` 与 i18n 说明、`src/app/help.txt` 语言设置行；`harness_check.py` R16 泛化为校验所有 `*.en.md` 的头 6 行基线注释与版本号，仍保留 README.en/GUIDE.en 过期数字与入口链接检查。
2. **I18N-EXPAND-2 既有英文档全量对齐**：`README.en.md` / `docs/GUIDE.en.md` 对齐当前中文与代码（Android/Termux 原生 PIE、i18n `[ui] language`、14 模块 149 项 / 63/67（94.0%）、导航链接），更新基线 hash 至本批起点。
3. **I18N-EXPAND-3 新增用户向英译**：`CHANGELOG.en.md`、`docs/COMPARISON.en.md`（头 6 行基线注释 + 中英导航链接）。
4. **I18N-EXPAND-4 双语贡献者入口**：新增 `CONTRIBUTING.md` 与 `CONTRIBUTING.en.md`（开发环境、L0 门禁、提交格式、任务与蒸馏流程、硬约束摘要、互链与基线注释），非逐行翻译 AGENTS。
5. **I18N-EXPAND-5 SPEC 部分英译**：新增 `docs/SPEC.en.md`，只译目录与核心 MUST 边界摘要，显式声明「非全文、行为以中文 SPEC 为准」，头部标基线。
6. **I18N-EXPAND-6 契约矩阵部分英译**：新增 `docs/CONTRACT-MATRICES.en.md`，汇总 9 份 `*-CONTRACT.md` 的状态 × 按键矩阵英译，显式声明「中文契约是唯一行为事实源」，头部标基线。

**OUT_OF_SCOPE**

- 不全文翻译 `SPEC.md`、9 份契约、`ACCEPTANCE.md`、`PLAN.md`、`STATE.md`、`TASKS.md`、`NOTES.md`、`AGENTS.md`、`REVIEW.md`。
- 不改动 `docs/JOURNEY.md` / `docs/AI-COST-CASE.md`（AGENTS §2 不在读写范围）；不自动发版、不自动翻译后续中文变更。

**门禁**：每轮 L0 全过；`harness_check.py` R16 对所有 `*.en.md` 基线与版本校验通过；英译本不作为验收依据。

## SORT — 排序弹窗、归档返回保持与每 pane 持久化（2026-12-03 蒸馏；优先批次）

**来源**：用户 2026-12-03 指令三件事（A 弹窗 / B 归档返回排序重置 / C 持久化与克隆）。顺序 SORT-BUG → SORT-UI → SORT-PERSIST → SORT-DOC。本节覆盖 M18 的 `SIMPLIFIED`「排序状态为单字段（tab 持有）」与 `OUT_OF_SCOPE`「排序持久化到配置」两条旧边界；M18/M24-2 的排序字段语义与算法不变。

**MUST**

1. **SORT-BUG** 先诊断根因（进入归档是否重建 pane、`h` 返回是否恢复原 pane 排序字段、Location 切换是否触发重置），把根因写入 NOTES 后再改代码。修复后：mtime 降序 → `l`/`Enter` 进入 zip → `h` 返回 → 排序仍为 mtime 降序；归档内切目录再返回同样保持。归档内浏览不得改变物理 pane 的排序状态。
2. **SORT-UI** `S` 弹出排序弹窗：不做全屏遮罩，双栏保持可见；弹窗区域 `Clear` 后填主题 surface 不透明背景，边框用焦点色，无底层透出。标题仅「排序」。字段行格式 `(n)ame` / `(m)mtime` / `(s)ize` / `(e)xtension`，左侧字母即快捷键；当前字段高亮并显示升/降序。底部两行提示严格为：`j/k/↑/↓=导航  space=切换升降序  enter=应用排序` 与 `首字母直接应用排序，小写升序，大写降序`。弹窗内 `j/k/↑/↓` 导航、`space` 仅切换当前字段升降不应用、`enter` 应用并关闭；`n/N/m/M/s/S/e/E` 直接应用对应字段升/降并关闭；`Esc` 取消不改变排序。弹窗内 `s/S` 为 size 升/降，不触发 Normal 的 shell。
3. **SORT-PERSIST** 排序状态为 tab 的每个 pane 独立持有、与目录解耦（切换目录不影响）；默认 name 升序。新建标签时值拷贝当前 tab 左右 pane 排序到新 tab，克隆后互不影响。跨会话保持每 tab 每 pane 的排序；依赖现有会话持久化机制，未覆盖则扩展会话文件格式并在 NOTES 记录格式变更。会话记录与 tab 数不匹配时按默认补齐，不报错。恢复或应用 size/mtime 排序时，`lazy_attrs` 下必须先补齐条目元数据再排序（左右 pane 同源），否则状态栏指示与列表顺序不一致。
4. **SORT-DOC** GUIDE/SPEC/NOTES/ACCEPTANCE 同步：弹窗字段快捷键与两行提示、持久化与克隆规则、归档排序重置根因、不做全屏遮罩理由、会话格式变更。

**SIMPLIFIED**

- 不改变排序字段语义（`name`/`mtime`/`size`/`extension`/`natural`）与现有排序算法（`sort_entries_specs`、`natural_cmp`、`fill_all_attrs`）。
- 会话排序扩展保持向后兼容：缺字段的旧会话按默认 name 升序补齐；不引入新依赖。
- 若跨会话持久化扩展成本过高，可先交付「当前会话内每 tab 每 pane 独立 + 克隆」，跨会话项标 `deferred` 并在 NOTES 记录拆分原因。

**OUT_OF_SCOPE**

- 不做全屏遮罩、不改状态栏/列表其它渲染、不改键位系统。
- 不新增 crate；不触发版本 bump/tag/GitHub Release。
- 不把排序写入 TOML 配置（只走会话持久化）。

**门禁**：`cargo fmt` / `cargo clippy -- -D warnings` / `cargo build` / `cargo test` / `--version` / `harness_check`；新增 `TestBackend` 回归测试；每任务独立提交。

## AUDIT-EXTRACT — 审计报告剩余任务（2026-12-03 蒸馏）

**来源**：《rvifm 全面审计报告（2026-12-03）》§7 风险登记 / §8 建议。用户要求剔除提交/推送/发布相关内容；8 项前缀编号冲突检查通过（docs/ 与 src/ 零命中）。本批次仅登记，后续逐项执行、逐项补验收。

**MUST**

1. **CI-FLAKY**：`.github/workflows/ci.yml` 增加失败自动重跑（`nick-fields/retry@v2`，test step `max_attempts: 2`）；12-02 连续红灯根因核查——结论非平台抖动而是跨平台 CJK 画布真实 bug（见 NOTES §8 已闭环项）。
2. **QUEUE-WORKER**：远端粘贴 `queue=true + 多文件` 入队后 worker 不消费的静默 bug 修复（跳过入队直执行同步路径）；transfer_queue / transfer_tx / transfer_rx 通道标注为 M103 半成品待补齐；当前本地 + 远端粘贴均为同步执行（SPEC 选项 2）。
3. **DOC-METRICS-EXT**：`scripts/doc_metrics.py` 输出版本号与测试计数；harness R16 扩展校验 `STATE.md` 的测试数与 `doc_metrics.py` 一致，消除手写数字漂移。
4. **GI-MIGRATE**：GUIDE 增加 `gi` + lazygit/gitui 的推荐配置与操作对照表，承接 M109 移除内建 `:diff` 后的迁移路径。
5. **SORT-PREFETCH**：全量 stat + 排序 1.48s 基线做后台预取或排序进度提示，目标 <1s；与首屏 450ms 基线口径分开记录，不得混算。
6. **BENCH-PR**：bench 从 nightly 扩到 PR 标签触发（或同等 PR 门禁），防止性能回归无人发现。
7. **THUMB-GRID**：新增缩略图网格模式（竞品差距项）；与现有半blocks 图片预览栈同源，不做内嵌视频。
8. **FTP-WEBDAV**：新增 FTP/WebDAV 远端支持（竞品差距项）；复用现有 RemoteFs 抽象与会话/预览边界。

**SIMPLIFIED**

- 各项可独立拆分提交；硬约束按 §5（尤其预览回退链、远端只读边界、无新必需依赖）。
- THUMB-GRID / FTP-WEBDAV 属可选产品增强，可排在上述工程项之后。

**OUT_OF_SCOPE**

- 不重复登记已 deferred 的 sftp 覆盖率、fuzz 24h、`app/tests.rs` 拆分、1GB 断网验收。
- 不做版本 bump/tag/GitHub Release；不含提交/推送/发布流程本身。

**门禁**：逐项按 `AGENTS.md` §3 执行；当前批次仅登记，不触发版本发布。

## DOC-README — README 对外表述收敛与功能覆盖自评外置（2026-12-04 蒸馏）

**来源**：用户 2026-12-04 对 README 的六条逐条评估结论。五条采纳；第六条（对标表入 README）谨慎处理，改为外置 `docs/COMPARISON.md`。

**MUST**

1. **DOC-README-1** 顶部状态段压缩为两行：当前版本 + 一句话定位 + TASKS/STATE 链接；不列举里程碑编号、AUDIT 完成数等会持续过期的信息。安装说明段（含 `已对齐 <版本>`）保留——harness R11 依赖。
2. **DOC-README-2** 删除「开发路线」里程碑表与末尾孤儿行，改为一句 harness 模式 + PLAN/TASKS 链接；表格错乱残留的「提权平台边界」说明一并删除。
3. **DOC-README-3** 「与 vifm 的对比」表上方加「基于大模型调研与作者使用经验、未实时跟踪竞品版本、以官方文档为准」声明；措辞避免“我们更强”的暗示。
4. **DOC-README-4** 「核心特性」补三种搜索入口一条：`o` frecency / `O` 递归文件名 / `:grep` 内容；结果作为虚拟列表可继续导航、预览、批量操作。
5. **DOC-README-5** 「与同类工具的定位」表改为概括 + `docs/COMPARISON.md` 链接；README 不放自评对标表。
6. **DOC-README-6** 新建 `docs/COMPARISON.md`：逐项核实 rvifm 侧能力并标注 SPEC/TASKS 依据；删除百分比；主动不做用 `—`；不列竞品 `●`/`◐`/`○` 自评列（版本不可核实）。

**OUT_OF_SCOPE**

- 不把 22 类目自评表、82% 百分比、竞品评级放进 README。
- 不自动翻译 `README.en.md`；英文基线滞后只做提醒（I18N 规则）。
- 不改版本号，不触发版本 bump / tag / GitHub Release。

**门禁**：`harness_check` 十六条；docs-only 改动无需新增单测；不触发发布。

## FIX-CLIPPY — 既有 clippy -D warnings 失败修复（2026-12-04 蒸馏）

**来源**：DOC-README 批次执行质量门禁时，`cargo clippy -- -D warnings` 在 HEAD 既有代码上失败；rustc 1.100 新增 lint 使旧代码不再通过。此批次仅修 lint，不改行为。

**MUST**

1. **FIX-CLIPPY-1** 修复 4 处既有 lint：`src/app/jobs.rs` 的 `clippy::question_mark`（if-let-else 改 `?`）、`src/remote/ftp.rs` 的 `clippy::missing_const_for_thread_local`（`const { RefCell::new(None) }`）、`src/remote/webdav.rs` 测试中的 `clippy::useless_format`（字节字面量 `.to_vec()`）与 `dead_code`（删除测试 State 未使用的 `port` 字段及构造参数）。

**SIMPLIFIED**

- 不改函数行为与测试语义；`e2e_webdav_roundtrip` 中 `addr` 仍用于 `WebDavParams.port`，只删测试 State 内的冗余字段。
- `cargo test` 前清理 `target/debug/incremental`：rustc 1.100.1 增量缓存曾触发 ICE（rmeta decoder `Box<dyn Any>`），清缓存后全绿。

**OUT_OF_SCOPE**

- 不处理 `Cargo.toml` 的 `main.rs` 多 bin target 警告（非 `-D warnings` 范围）。
- 不改版本号、不触发发布。

**门禁**：`cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` / `cargo build` / `cargo test`（841 单测 + 14 集成）/ `--version` / `harness_check` 十六条。

## REVIEW-TPL — 代码审查任务模板与触发规则（2026-12-04 蒸馏）

**来源**：用户对 review prompt 结构的评估结论——「先只读、对照契约、分级、完成度存疑单独列」是通用骨架，不依赖具体 commit 或具体功能；模板化后每次只替换 `{{COMMIT_HASH}}` 与 `{{RELATED_CONTRACTS}}` 两处。

**MUST**

1. **REVIEW-TPL-1** 新建 `docs/templates/REVIEW-TASK.md`：模板含用法（仅替换两处占位符）、只读边界、上下文（AGENTS / SPEC / TASKS / STATE / NOTES + 相关契约）、审查范围（`git show --stat` → 完整 diff，>500 行按文件分组）、A–F 审查维度（契约对齐 / 正确性 / 现有抽象复用 / 测试 / 可维护性 / 性能）、分级输出表（必修 / 建议 / 可选）、「如果只能改三处」排序、「完成度存疑」独立章节、边界（不改代码 / 不提交 / 不评价该不该做 / 必修须有契约或正确性依据）。附两个变体：PR / 分支（`git diff main...{{BRANCH}}`）、文档变更（维度替换为 SPEC 一致性 / 术语统一 / 会过期的硬编码数字）。
2. **REVIEW-TPL-2** `AGENTS.md` 增「代码审查」触发规则：用户要求 review 某 commit 时读取模板、替换两处占位符后执行；review agent 只读出报告；报告「必修」项由用户确认后蒸馏为 TASKS 条目，走正常 harness 流程修复。
3. **REVIEW-TPL-3** 模板不得硬编码进 skill 实现；若后续做 skill，只做「读模板 + 替换占位符」薄封装，模板本体留在仓库。

**OUT_OF_SCOPE**

- 不把模板内容塞进 `AGENTS.md`（每轮必读，避免膨胀）。
- 不自动执行 review、不修改代码、不提交、不建分支。
- 本批次不做 skill 封装（理由见 NOTES 同日条目）。

**门禁**：`harness_check` 十六条；docs-only；不触发发布。

## FIX-11 — review 93004a6 建议与可选项整改（2026-12-04 蒸馏）

**来源**：对 commit `93004a6` 的结构化审查报告（只读 review，未改代码）。无必修项；两条建议 + 一条可选经用户确认后执行。

**MUST**

1. **FIX-11-1** 三项整改一并落地：① `VIEW-CONTRACT.md` §3.6 单击行补「也不触发 `..` 行位置的返回上级」并标明 Single / PreviewRight 同适用；② `handle_mouse` 抽局部闭包 `covered(pane)`，四处覆盖判定共用一份参数快照（layout / viewing / focus）；③ 查看器拖选回归测试补所见文本断言（`extract_text` 结果含预览词），不只断言 `msg.is_none()`。

**OUT_OF_SCOPE**

- 不改鼠标行为语义（仅消除契约措辞缺口、重复参数与弱断言）。
- AGENTS.md 触发规则措辞不严谨问题另立 FIX-12 小修，不在本批次。
- 不改版本号、不触发发布。

**门禁**：`cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` / `cargo build` / `cargo test`（843 单测 + 14 集成）/ `harness_check` 十六条。

## FIX-12 — AGENTS §11 契约清单位置措辞小修（2026-12-04 蒸馏）

**来源**：93004a6 review 的附注——§11 原写「对照 `README.md`「文档导航」中的契约清单」，但该表并无契约条目；实际清单为 `docs/*-CONTRACT.md`。

**MUST**

1. **FIX-12-1** 将 §11 触发规则中的清单位置改为 `docs/*-CONTRACT.md`（VIEW / COMMAND / STATUSLINE / SEARCH，见 §1 必读顺序与 `docs/` 目录），其余触发步骤（先 `git show --stat`、先列推断结果、只读出报告）不变。

**OUT_OF_SCOPE**

- 不改 review 流程语义、不改模板本体、不改版本号、不触发发布。

**门禁**：`harness_check` 十六条；docs-only。

## FIX-14 — review 72a5712 全项整改（2026-12-04 蒸馏）

**来源**：对 commit `72a5712`（FIX-13）的结构化审查报告：1 必修 + 2 建议 + 2 可选，以及「harness 未检出重复章节号」的门禁缺口；用户确认后全项执行。

**MUST**

1. **FIX-14-1** ACCEPTANCE 中 FIX-13 新节由 `§146` 改为 `§149`（原 `§146` 已被 REVIEW-TPL 占用，FIX-11/12 占 147/148），同步 `TASKS.md` 的 §146 引用为 §149；R14 全量查重另检出两处既有重号——M35 批次（原 §35，历史入口占用）顺延 `§151`，M114（原 §118，M113 占用）顺延 `§152`，两者无外部 `§` 引用。
2. **FIX-14-2** `src/opener.rs` 与 `src/app/tests/ops_mod.rs` 中误写的「FIX-11」注释改为 FIX-13。
3. **FIX-14-3** 补 `application/json` → `text/plain` 的迁移说明（NOTES / GUIDE / CHANGELOG）：旧 `mime = "application/json"` 自定义规则不再命中，需改 name glob；默认配置不受影响。
4. **FIX-14-4** `m94_json` 的 `cmd.contains("vim")` 改 `starts_with("vim ")`；`fix13_*` 按文件名定位 cursor 而非假设字典序。
5. **FIX-14-5** `harness_check.py` R14 增「ACCEPTANCE 章节号唯一」检查（R14-ACC-NUM），不新增规则编号，保持「十六条」口径。

**OUT_OF_SCOPE**

- 不改 FIX-13 的运行时行为（mime 归类与默认 vim 打开语义不变）。
- 不改版本号、不触发发布。

**门禁**：`cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` / `cargo build` / `cargo test`（844 单测 + 14 集成）/ `harness_check` 十六条（含 R14-ACC-NUM 负向自检）。

## FIX-16 — 残余预览闪烁修复（review 7be2d15 全项，2026-12-04 蒸馏）

**来源**：对 commit `7be2d15`（FIX-15）的只读 review 报告，用户确认后连可选一并执行；实测「单次加载中闪烁、稍后正常且不再反复刷新」指向两处残留路径。

**MUST**

1. **FIX-16-1** `commit_viewer_target` 增当前目标守卫（`preview_target() == path`），过期 md 结果只按 M111-1 同步行数、不得改写 `viewer.path`；滚动保留、只按新行数钳制，不再无条件归零。
2. **FIX-16-2** `refresh_viewer_async` 恢复门禁：`refresh_viewer_follow` 返回 `None`（同目标 / 防抖未到 / 缓存已就绪）时早退，不再对已缓存特例/图片重复投递文本 Viewer 载荷；`ready` 闭包按参数比对目标，不再忽略实参。
3. **FIX-16-3** `target_preview_ready` 补 PDF 视觉页缓存命中（`pdf_image_pages > 0` 时查 `cached_visual_page_png(path, 0, prefer)`，文本回退缓存也算就绪）。
4. **FIX-16-4** 两个 FIX-15 测试改名 `fix14_*` → `fix15_*`；新增 `fix16_stale_result_does_not_commit_viewer_target`、`fix16_ready_special_target_skips_viewer_job` 两项负向测试（撤掉对应修复即失败，已验证）。

**OUT_OF_SCOPE**

- 不改 FIX-15 的 Esc 关闭预览语义与 VIEW-CONTRACT 既有矩阵。
- 不改版本号、不触发发布。

**门禁**：`cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` / `cargo build` / `cargo test`（848 单测 + 14 集成）/ `harness_check` 十六条；两项负向自检通过。

## FIX-18 — frecency 实测三修：提示文案 / 无 gg 返首 / 批量删除与恢复性能（2026-12-04 用户复测蒸馏）

**来源**：用户对 2026-12-03 修复批次（NOTES 同日条目）复测——批量删除性能与底部提示已生效，三条仍在：`v` 多选后提示仍写「dd 批量删除」（实际单键 `d`）、Normal 模式「无 gg 返首」、`u` 恢复 300+ 条仍慢。

**MUST**

1. **FIX-18-1** `v` 开启可视选择的状态栏消息改为「d 批量删除」，与 M86-2 语义一致（多选后单键 `d` 即批量删除，`dd` 仅删当前条目）；底部提示行已正确，不动。
2. **FIX-18-2** frecency Normal 模式 `g_pending` 泄漏修复：`g` 后按任何无关键（`j`/`k`/`v`/`w`/`d` 等）必须清 pending，消除「下一次单 `g` 直接跳首条」；`g`/`G`/`gi` 延续键语义不变（`gg` 仍跳首条、`G` 跳末条、`gi` 仍查 git 仓库）。
3. **FIX-18-3** `u` 批量恢复性能：frecency 新增 `restore_entries`（单次打开 store、一次事务追加全部 Navigate 事件，与 `remove_entries` 对称），`u` 的 `last_deleted_many` 路径改用它；单条 `last_deleted` 路径保持 `restore_entry`。

**OUT_OF_SCOPE**

- 不改 M86-2 的键位语义（多选后单键 `d` 批量删除、无多选 `dd` 删当前）。
- 不引入 g 前缀超时（清除无关键 pending 已消除误跳首条；超时属增强另议）。
- 不改版本号、不触发发布。

## REPLACE — `:replace` 交互式替换（2026-12-05 蒸馏；用户确认三处分叉后执行）

**来源**：用户新增 `:replace`，对当前列表中的文件条目执行正则替换。`O` 是按文件名的实时递归搜索，与替换的匹配语义无关；`:grep` 是内容搜索，其结果列表是替换的适用场景之一。冲突检查结论：本节推翻 M17 OUT_OF_SCOPE「搜索替换（amber 路线）」，并把「结果视图只读」收窄为「条目结构只读」——`:replace` 是唯一例外（已同步 M17 SRCH-1 与 SEARCH MUST）。

**MUST**

1. **REPLACE-1 契约更新**：`COMMAND-CONTRACT.md` 新增 §10（`:replace`）——三种调用形式与语义、适用列表类型、普通目录列表不支持及提示文案、确认流程键位与 `a` 二次确认、跳过规则、会话级撤销、状态栏进度格式、不绑定默认快捷键；`SEARCH-CONTRACT.md` grep 章节加「grep 结果列表支持 `:replace`」并同步 §3/§6（列表焦点放行 `:`、只读例外）；`STATUSLINE-CONTRACT.md` §3 新增 `REPLACE` / `REPLACE CONFIRM` 模式名映射；`ACCEPTANCE.md` 补 §157（REPLACE-2/3/4 验收条目）。
2. **REPLACE-2 命令解析与目标列表收集**：
   - `replace` 进 `COMMAND_NAMES` 与补全描述；解析三种形式，`/pattern/replacement/` 形式解析失败或正则非法时给可读错误、不进入确认流程。
   - 目标列表优先级：`t` 标记 → `v` 可视选择 → 特殊列表（`=` 过滤的目录列表 / grep 结果 / `O`·`:find` 结果 / frecency 面板）→ 普通目录列表提示「请先用 = 过滤或 v/t 选择文件」且不执行。
   - 过滤掉目录、二进制、非 UTF-8、符号链接，记录跳过数量；无目标文件时提示「无可替换文件」，不进入确认流程。
   - 搜索结果视图（`O` / 本地 `:grep`）焦点在结果列表时放行 `:` 进入命令模式——否则「grep 结果列表执行 `:replace`」不可达。
3. **REPLACE-3 交互输入与逐一确认**：
   - 无参数形式：输入行依次提示「查找: 」「替换为: 」；输入时校验正则，非法时输入行变红、Enter 不生效。
   - grep 结果视图无参数形式：复用该次 grep 的 pattern，只提示「替换为: 」，替换范围仅为结果中列出的匹配行。
   - 确认流程：对侧查看区定位并高亮当前匹配，状态栏显示「替换 N/M · file:line · y/n/a/q」（REPLACE-CONF 起增 `l` / `u`，见该节）；`y` 替换并前进、`n` 跳过并前进、`q`/`Esc` 退出（已完成部分入栈）、`a` 二次确认「将替换 K 处，确认？」后全部替换并退出。
   - 每处替换写入磁盘；整个会话作为一个撤销单元。
4. **REPLACE-4 撤销、刷新与文档**：
   - 撤销栈新增 `ReplaceSession`（被替换文件 + 原始内容快照），`u` 一次还原整个会话。
   - grep 结果列表替换完成后刷新，不再匹配的条目移除。
   - GUIDE 增 `:replace` 教程（三种形式、适用列表、y/n/a/q、撤销）；NOTES 记录四项取舍；ACCEPTANCE 与 COMMAND-CONTRACT §10 对齐。
   - 文档联动（既有规则强制，需求原未列）：`help.txt` 命令条目与补全描述、tutor 条目（M43-6：新增命令须补 tutor 条目）、README/GUIDE 覆盖率口径（harness R16，分母 65→66）、CHANGELOG 未发布段。

**硬约束（违反即回退）**

- `:replace` 只作用于当前列表中的文件条目；目录一律跳过，不递归进入。
- 三种调用形式：`/pattern/replacement/` 直填；无参数进入交互输入；grep 结果列表无参数时复用该次 grep 的 pattern，且只替换结果中列出的匹配行。
- replacement 支持 `$1` / `${name}` 捕获组；pattern 非法时状态栏报错，不进入确认流程。
- 确认流程键位 `y`/`n`/`a`/`q`；`a` 执行前二次确认。
- 二进制、非 UTF-8、符号链接跳过，状态栏汇总跳过数量。
- 一次 `:replace` 会话的全部替换作为整体入撤销栈，`u` 一次撤销整个会话；中途 `q` 退出时已完成部分作为会话入栈。
- 替换后刷新当前列表；被替换后不再匹配的条目从列表移除（仅 grep 结果列表）。
- 不新增 STATUSLINE 模式名；进度用状态栏提示行显示。
- 不引入新 crate；复用现有 regex、撤销栈、状态栏、输入行、keymap。
- 不绑定默认快捷键；用户可在 keymap 用 `run = "replace"` 自行绑定。

**用户裁决（2026-12-05）**

- **搜索视图 `:` 放行范围**：仅焦点在结果列表（S2/S3）时响应 `:`；焦点在查看区（S2'/S3'）时 `:` 仍无效。命令取消或执行完毕后回到结果列表；命令改变了目录或标签则退出搜索视图。
- **grep 结果视图的作用范围**：三种调用形式一律只替换结果中列出的行（条目 = 文件:行）；`t`/`v` 选择即选中这些行。
- **匹配高亮**：确认期间对侧查看区显示当前文件、滚到匹配行并高亮当前匹配处，样式复用现有查看区（标题 / 行号 / 语法高亮 / 命中叠加）；不改变用户的预览开关，退出后恢复进入前的开关与光标。

**SIMPLIFIED**

- 匹配语义与 `:grep` 同口径：`regex::Regex::new`（大小写敏感）、逐行匹配（`^`/`$` 为行首行尾，不支持跨行匹配）。
- 跳过规则在硬约束四类之外补充：不存在的文件、远端条目（SFTP/FTP/WebDAV）、归档内成员（AGENTS §5.1 归档只读）、单文件 > 16 MiB；目标总大小 > 128 MiB 时拒绝执行并提示缩小范围。
- 写入失败（权限/占用）计入失败数并继续下一处；不接入 M12 提权。
- `a` 二次确认：`y`/Enter 执行，其余键退回逐一确认；K = 含当前在内的剩余处数。
- `:compare` / `:rename` 预览视图、远端结果视图不支持 `:replace`。
- 撤销时若 grep 列表仍开着，一并恢复被移除的条目；列表已关闭则只还原文件。
- REPLACE-4 的会话级撤销若成本过高，可先交付「每次替换独立入栈」，会话级标记 deferred 并在 NOTES 记录。

**OUT_OF_SCOPE**

- 远端文件内容替换；归档内成员替换。
- 替换标志（`g`/`i`）、大小写不敏感匹配、跨行匹配、回退到上一处、替换前后 diff 预览。
- 原始内容的落盘备份（仅存内存，退出 rvifm 后不可再撤销）。
- 普通目录列表（未过滤、未多选、未标记）上的整目录递归替换。
- 不改版本号，不触发版本 bump / tag / GitHub Release。

**执行顺序与停止规则**

- 顺序：REPLACE-1 → REPLACE-2 → REPLACE-3 → REPLACE-4。
- 任一任务编译/测试迭代超过 5 轮：提交 WIP 或 stash，NOTES 记录卡点，STATE 标记 blocked，继续下一个不依赖它的任务（验收连续 3 轮不过仍按 AGENTS §3 缩范围并 deferred）。

**门禁**：AGENTS §6 全量（fmt / clippy all-targets -D warnings / build / test / `--version` / harness 十六条）；TUI 行为按 ACCEPTANCE §157 用 TestBackend 验证；不触发发布。

## REPLACE-CONF — `:replace` 确认流程增强（2026-12-05 用户指令「登记 u/l」；其余按 agent 建议处理）

**来源**：REPLACE 批次关闭后的追问与实测。Vim / Neovim 的 `:s//gc` 确认提示只有 `y` / `l` / `n` / `a` / `q` / `Esc`，没有逐项撤销；用户确认登记 `u`（撤回上一处已替换，Emacs `query-replace` 语义）与 `l`（替换这一处并退出）。实测另暴露 `a` 逐处整文件重写（release 下 1 MiB × 500 处 = 6.3 秒界面冻结），用户裁定「其它按建议」——即修 `a`，其余不动。编号冲突检查：`REPLACE-CONF-<n>` 在 docs/ 与 src/ 无历史命中。

**MUST**

1. **REPLACE-CONF-1 契约与文档先行**：`COMMAND-CONTRACT.md` §10.5 按键表加 `l` / `u`，`a` 改为「内存里改完、每个文件写一次盘」，提示行改为 `替换 N/M · file:line · y/n/l/a/q/u`；`STATUSLINE-CONTRACT.md` 注记、GUIDE §6、`help.txt`、tutor 文案同步。
2. **REPLACE-CONF-2 写盘路径重构**：
   - 一处替换 = 只改该行的行片，再整文件写盘（不再每次重新切分行）；「先写盘后改内存」不变。
   - `a`（二次确认后的全部替换）：剩余各处先在内存里改完，**每个文件写一次盘**；某文件写失败时该文件本次全部待替换处记为失败、其余文件照常，内存与磁盘保持一致。
   - 「被改文件」按「仍有已替换的匹配」推导：没有任何已替换匹配的文件不算被改、不入撤销栈。
3. **REPLACE-CONF-3 `l` 替换并退出**：替换当前这一处（同 `y`，立即写盘）后结束流程并给汇总；写入失败同样计入失败并退出。
4. **REPLACE-CONF-4 `u` 撤回上一处**：
   - 撤回本会话内**最近一处已替换**的匹配：该处恢复为待确认并立即写盘，光标回到该处，查看区显示恢复后的行；可连续按 `u` 依次撤回更早的替换。
   - 其间已被 `n` 跳过的匹配保持跳过；之后按 `y` / `n` 前进时自动越过已处理的匹配。
   - 没有可撤回的替换时留在原处并提示；撤回写盘失败时该处保持已替换并提示。
   - 撤回只存在于流程内：最后一处处理完流程即结束，之后只能整体 `u`。

**硬约束（违反即回退）**

- 不改变三种调用形式、目标收集、跳过规则与 REPLACE 节 §10.6 的会话级撤销语义。
- 逐处 `y` / `l` / `u` 仍然即时写盘（一次按键对应一次整文件写盘）。
- 状态栏模式名改为 `REPLACE` / `REPLACE CONFIRM`（C03 A）；不引入新 crate；不发版（沿用 REPLACE 批次约定）。

**用户裁决（2026-12-05）**

- `u` / `l` 登记（原话「登记u/l，看起来有用」）。
- 其余按 agent 建议处理：修 `a` 的逐处重写；逐处 `y` 的即时写盘、`:grep` 本地读文件无上限、进入会话前的同步匹配**维持现状**（后两者不在本批次范围）。

**SIMPLIFIED**

- `u` 之后光标停在被撤回处，不重问其间跳过的匹配。
- 不做「撤回全部」（Emacs `U`）、「回到上一处而不撤回」（Emacs `,`）、替换文本编辑（Emacs `e`）。
- 提示行只列键位，不逐键说明。

**OUT_OF_SCOPE**

- `:grep` 本地文件读取上限 / 流式扫描；进入会话前匹配的后台化；行片存储（每行一个 `String`）的内存优化。
- 逐处 `y` 的写盘粒度（仍为整文件写盘）。

**执行顺序**：REPLACE-CONF-1 → 2 → 3 → 4；每任务提交并推送，双平台结论以 push 后最近一次 CI run 为准。

## CI-FIX — main CI 转绿（2026-12-05 用户指令「其它按建议执行」）

**来源**：main 自 `64fa1d7`（2026-12-04）起 CI 连续红灯，而各批次文档仍写「全绿」——那些只是本机门禁结论，没人核对 CI。失败面：① Windows test job（`64fa1d7` 起）：`nick-fields/retry` 在 Windows 上默认用 PowerShell 执行 bash 语法的命令，test 步骤瞬间失败、`cargo test` 从未运行；另有 lib test 在 Windows 上编译不过（`fca5a27` 的测试用了 Unix 专有 API）；② macOS test job：`replace3_viewer_positions_at_match` / `replace3_frecency_viewer_and_badge`——确认流程查看区标题渲染完整路径，半栏宽度放不下 macOS 的长临时目录路径，`a.txt · 替换确认` 被裁掉；③ ubuntu / macOS test job（`793e011` 起）：`replace_conf_touched_follows_states` / `replace_conf_u_key_and_note` 的第二个场景没有恢复夹具（新会话从磁盘读文件）。编号冲突检查：`CI-FIX` 在 docs/ 与 src/ 无历史命中。

**MUST**

1. **CI-FIX-1 REPLACE 测试跨平台修复**：两个测试的第二个场景先恢复夹具再开新会话；确认流程查看区标题 `路径 · 替换确认` 在栏宽放不下时从左侧省略路径，文件名与后缀始终可见（窄栏下的真实缺陷，不只是测试问题），总宽不超过栏宽；补单测。
2. **CI-FIX-2 Windows lib test 编译修复**：本机以 CI 同口径（`cargo test --locked -- --test-threads=1`）复现并修复；测试不得依赖宿主环境（AGENTS §7）。
3. **CI-FIX-3 CI 脚本缺陷修复**：test 步骤的 retry 显式 `shell: bash`（Windows 上必须真的执行 `cargo test`）；clippy 步骤按 cargo 退出码判定、失败时去 ANSI 注解真实错误（不得依赖对彩色输出的行首 grep）；test 步骤失败分支同样注解编译 / 链接错误；修掉因此暴露的非 Linux dead_code。
4. **CI-FIX-4 结论回填**：以 push 后最近一次 main run 为准，把 test×3 / fuzz / supply-chain / harness consistency 的结论回填 STATE；此后关闭任务前先核对 CI（AGENTS §6）。
5. **CI-FIX-5 serde_json 安全通告升级（2026-12-08）**：`cargo deny check` 因新发布 `RUSTSEC-2026-0649`（RawValue Map 反序列化跳过 JSON 校验）/ `RUSTSEC-2026-0650`（从不可信输入解析 Value 可栈溢出）命中 serde_json 1.0.154 而红灯——两通告均已在上游 1.0.157 修复，无需进 `ignore` 名单；`cargo update -p serde_json --precise 1.0.157` 升级（1.0.154→1.0.157 补丁级，所有依赖 `^1.0.x` 约束兼容），`cargo deny check` 转绿（advisories/bans/licenses/sources 全 ok），build/test 通过。

**SIMPLIFIED**：只修让 CI 变红的用例与其根因，不顺带重构既有测试；GAP-3（渲染测试受宿主配置影响）保持 deferred。

**OUT_OF_SCOPE**：发版（REL-8：不再自动发版）；release job 行为（归 REL-8-2）。

**执行顺序**：CI-FIX-1 → CI-FIX-2 → CI-FIX-3 → CI-FIX-4 → CI-FIX-5；REPLACE-CONF-4 在本机门禁通过后即可关闭，CI 结论由 CI-FIX-4/CI-FIX-5 回填。

## REL-8 — 不再自动发版 + Release 说明为可读摘要（2026-12-05 用户裁决）

**来源**：用户 2026-12-05 指令——「调整 agents 规则，不再自动发版了，github 发版时生成摘要，而不仅仅是变更列表，不易阅读」。此前口径（REL-1：任务列表全部完成且 CI 全绿即自动 bump + tag / GitHub Release）自此作废。编号沿用 REL 前缀取下一空闲号 REL-8（冲突检查无命中）。

**MUST**

1. **REL-8-1 不再自动发版**：Agent 在任何情况下都不主动做版本 bump、不推 tag、不发 GitHub Release、不 publish crates.io。任务列表全部完成（勾选或明确 deferred）时，Agent 输出收尾报告并停止（AGENTS §3 停止条件 4）。GitHub Release 与 crates.io 两个通道都只由用户明确指令发起。
2. **REL-8-2 Release 说明是面向使用者的可读摘要**：
   - 发版时在仓库内提交 `docs/release-notes/v<x.y.z>.md`，按 `docs/templates/RELEASE-NOTES.md` 撰写：一句话主题、亮点（3–6 条、按对使用者的影响排序、写明入口）、升级须知、安装、详细变更链接。
   - 摘要面向使用者：不出现内部批次号 / 任务号 / 提交号，不按提交逐条罗列；同一主题的小改动合并成一条。
   - release job 以该文件作为 GitHub Release 正文；文件缺失或为空时 release job 失败，**不回退**到 GitHub 自动生成的提交列表。

**SIMPLIFIED**

- 摘要由执行发版的 Agent 起草，用户可直接改文件后再推 tag；不提供自动生成工具。
- 历史版本不补写摘要；详细变更仍由 CHANGELOG 与 compare 链接承载。

**OUT_OF_SCOPE**

- 从 CHANGELOG 自动生成摘要；多语言摘要；crates.io 自动发布；改写既有 tag / Release。

**执行顺序**：REL-8-1 → REL-8-2（docs + 工作流，不发版）。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §158 验证；真实进程冒烟覆盖 `l` / `u` / `a`（本机手工，不入 CI）。

## SCOPE — `:grep` / `:replace` 范围统一（2026-12-05 用户「接受建议，登记执行」）

**来源**：用户提出统一 `:grep` 与 `:replace` 的作用范围并要求评估。现状是 `:replace` 已按「`t` 标记 → `v` 选区 → 特殊列表全部」收集目标，而 `:grep` 完全不看选中状态（只取焦点栏目录递归），两者不对称：目录下有多个子项目时无法只检索其中两三个，`o` / `O` 列表对 `:grep` 的范围也没有任何影响。评估后用户接受三项裁决：① 显式选中的目录递归（对 `:replace` 意味着写文件）；② 普通目录列表无选中时 `:replace` 维持拒绝；③ 远端视图本批不做。编号冲突检查：`SCOPE-<n>` 在 docs/ 与 src/ 无历史命中。

**范围规则**（`:grep` 与 `:replace` 共用同一条判定；「选中」= `t` 标记 / `J``K` 连续标记，或 `v` 选区，标记优先于选区）：

| 当前列表 | 有选中 | 无选中 |
| --- | --- | --- |
| 普通目录列表 | 选中条目；目录递归其子目录 | `:grep` 焦点栏目录递归；`:replace` 拒绝（有 `=` 过滤时为过滤出的条目） |
| `O` / `:find` 结果列表、frecency 面板 | 选中条目；目录递归其子目录 | 列表内全部文件条目；目录条目跳过 |
| `:grep` 结果列表 | `:grep` 为新搜索（回原目录递归）；`:replace` 只替换列出的行 | 同左 |

**MUST**

1. **SCOPE-1 `:grep` 按选中 / 当前列表检索**：
   - 普通目录列表有选中时只检索选中条目：文件直接检索，目录递归其子目录；`..` 行与符号链接不参与。无选中时行为不变（焦点栏目录递归，不看 `=` 过滤）；GREP-PARENT-1 起光标停在 `..` 行亦放行 `:grep` / `:find`，按当前目录递归，不展开上级树。
   - `O` / `:find` 结果列表与 frecency 面板：有选中取选中条目，无选中取列表内全部文件条目；目录条目只在被显式选中时递归。
   - `:grep` 结果列表内再执行 `:grep` 是一次新搜索，回原目录递归。
   - 选中的条目里同时包含目录及其下层条目时只检索一次；结果顺序稳定。
   - 显式选中的条目本身一定参与（不被父目录的忽略规则排除），其内部的文件仍受 `.gitignore` / `.ignore` 与隐藏文件配置约束，与整目录递归同口径。
   - 单文件超过 16 MiB 不检索并计数（与 `:replace` 的单文件上限同值）。
   - 状态栏的结果提示带范围说明（选中了几项 / 列表内几个文件），让人看得出这次检索了什么。
2. **SCOPE-2 `:replace` 显式选中的目录递归**：目录列表、`O` / `:grep` 结果、frecency 面板、静态结果四个收集入口里，被显式选中的目录条目展开为其下的文件（遍历口径同上；`..` 行永不展开）；未被选中的目录条目照旧跳过并计数。单文件 16 MiB、合计 128 MiB、逐处确认、会话级撤销等既有护栏不变。
3. **SCOPE-3 向导与数字口径**：tutor 补一条「标记后 `:grep` 只检索选中项」；README / GUIDE 的向导条目数与覆盖率随 `scripts/doc_metrics.py` 实测同步。

**SIMPLIFIED**：远端视图保持现状（`:grep` 仍为当前远端目录递归，`:replace` 不支持）；遍历仍是同步扫描，不做后台化；`:grep` 结果上限（1 万条）与截断提示不变。

**OUT_OF_SCOPE**：普通目录列表无选中时的整目录 `:replace`；`:compare` / `:rename` 预览视图里的 `:grep` 范围（仍回原目录递归）；`:grep` 后台化与流式输出。

**执行顺序**：SCOPE-1 → SCOPE-2 → SCOPE-3。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §161 验证；真实终端复验为人工项。

## SEARCH-UX — 搜索结果视图与 frecency 面板对齐（2026-12-06 蒸馏；用户真实终端实测，执行中）

**来源**：用户在 Linux + byobu 的真实终端实测 `O` / `:grep`，并要求 `o` / `O` / `:find` / `:grep` / `:replace` 的行为模式与样式尽量与 frecency 面板保持一致。蒸馏前做了一次只读核查，以下是已核实的现状（逐条读过代码，不是推测）：

- **S2 Normal 按 Esc 不退出**：`live_find_key` 的退出分支写成 `KeyCode::Esc | KeyCode::Char('c') if ctrl`——守卫作用于整个或模式，Esc 落到默认分支被忽略，只有 Ctrl-C 能退出；契约与状态栏提示都写着「Esc 退出」，也没有覆盖这一条的测试。
- **预览区永远「加载中」**：Markdown 预览只读渲染缓存，而异步渲染只为「目录光标的预览目标」和 frecency 面板启动，搜索视图的选中项从不触发，`.md` 因此一直是占位。`:grep` 进入时也没有为第一条结果同步预览。
- **预览区多一行标题**：外层画 `查看: 文件名`，内层 `render_view_path` 再画 `路径 · 预览`；frecency 面板与普通预览只有一行。
- **行不裁剪**：grep 行是图标 + 完整的 `路径:行号: 内容`，长路径把行号和内容挤出屏幕；frecency 面板与目录列表都按 `clip_name` 缩减。
- **鼠标无响应**：`handle_mouse` 在搜索视图模式下直接返回。
- **整屏覆盖层**：标签栏、主区、状态栏全被替换，对侧栏不可见；frecency 面板是栏内面板（列表占焦点栏，对侧栏保持可见）。
- **标题行不同**：搜索视图是 `grep 内容搜索  GREP SEARCH  /query [N 项]`，无下划线、无输入光标；frecency 是 `/` + query + 闪烁光标 + 整行下划线。
- **命令模式没有边界**：S2 / S3 放行 `:`，但没有任何白名单，任意命令都作用在底层 tab 上。
- **`:replace` 没有按键入口**：只能经 `:`；frecency 面板里 `:` 被忽略，所以 COMMAND-CONTRACT §10.2 写的「frecency 面板」在按键上到不了。
- **`:find` 静态结果视图**沿用目录列表模型，行样式与裁剪本来就和目录列表同源——核查结论是不需要改。

**目标态**：搜索视图成为与 frecency 面板同一模型的「栏内结果面板」。逐项矩阵见 SEARCH-CONTRACT §9，要点：

| 维度 | 目标态 | 与 frecency 面板 |
| --- | --- | --- |
| 布局 | 列表占焦点栏（半屏），对侧栏保持可见但不可点击、不可切焦点；预览开启时占对侧栏 | 一致 |
| 标题行 | 搜索态 `/` + query + 闪烁光标 + 整行下划线；Normal 态 `Grep - NORMAL - [pattern …]` | 一致（仅名称） |
| 列表行 | 空格 + 图标 + 文本，按 `clip_name` 缩减；grep 行保住行号与部分内容 | 一致（grep 多行号与内容） |
| 预览 | `w` 开关，默认显隐沿用 FIX-19；标题单行 `路径 · 预览` | 一致 |
| 鼠标 | 点击列表行 = 移动光标、预览跟随 | 不一致（frecency 点击即跳转） |
| 命令模式 | S2 / S3 不放行 `:` | 一致 |
| `:replace` | 默认键进入交互式替换，搜索视图与 frecency 面板同一个键 | 一致 |

**MUST**

1. **SEARCH-UX-1 两个缺陷修复**：① S2 Normal 的 Esc 退出搜索视图（补回归测试，S3、查看区焦点、`:replace` 输入 / 确认下的 Esc 语义不得被改动）；② 搜索视图选中项进入与目录预览、frecency 面板同一条异步渲染链（Markdown / Office / PDF / 图片），`:grep` / `:find` 进入时为第一条结果同步预览。
2. **SEARCH-UX-2 契约先行**：SEARCH-CONTRACT §9 按确认结果定稿；COMMAND-CONTRACT §10（替换入口）、STATUSLINE-CONTRACT（模式名不变，布局改栏内）同步。
3. **SEARCH-UX-3 栏内布局与标题行**：覆盖层改为焦点栏内的结果面板；对侧栏可见但不可交互（鼠标点击、Tab、BackTab 都不切焦点）；标题行与 frecency 同款；`LayoutMode::Single` 与窄屏下同口径。
4. **SEARCH-UX-4 列表行与预览标题**：行文本按 `clip_name` 缩减，grep 行保证行号与至少一部分内容可见；移除外层 `查看:` 标题行。
5. **SEARCH-UX-5 鼠标**：点击列表行移动光标并让预览跟随；点击对侧栏、预览区无操作；面板内不触发拖选与右键菜单。
6. **SEARCH-UX-6 命令模式与替换入口**：S2 / S3 不再放行 `:`；交互式 `:replace` 绑定默认键，在搜索视图 S2 / S3 与 frecency 面板 Normal 态都生效；keymap 可改绑。
7. **SEARCH-UX-7 文档与验收**：GUIDE、help.txt、tutor、CHANGELOG 同步；真实终端复验为人工项。

**SIMPLIFIED**：`:find` 静态结果视图保留虚拟目录模型（可操作、命名搜索、过滤器），呈现不并入本批；`O` 仍直接进 S1 输入态。

**OUT_OF_SCOPE**：把 `:find` 静态结果迁到结果面板（涉及 M17 / M38-1 的可操作语义）；结果列表的 dd / d 删除；frecency 面板自身行为的调整。

**已确认（2026-12-06 用户裁决；2026-12-07 FIND-UNIFY 修订③）**：① `:replace` 默认键取 `R`（搜索视图与 frecency 面板统一）；② S2 / S3 屏蔽 `:` 后不留 `:help` / `:q` 白名单；③ `O` 输入态 Esc 回 S2（不退出）——FIND-UNIFY 替代早前「直接退出」裁决。

**执行顺序**：SEARCH-UX-1 → SEARCH-UX-2 → SEARCH-UX-3 → SEARCH-UX-4 → SEARCH-UX-5 → SEARCH-UX-6 → SEARCH-UX-7。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §162 验证。

## IME-FOCUS — 输入法强制的焦点感知（2026-12-06 蒸馏；用户真实终端实测；默认策略已由用户确认 `focused`）

**来源**：用户在 Linux + byobu 下实测——只要 rvifm 所在的 byobu 窗口还在，切到别的 GUI / 终端后输入法也经常被 rvifm 强制切回英文。已核实的现状：Linux 上 rvifm 在所有非输入态每 1 秒探测一次输入法，非英文就执行 `fcitx5-remote -c` / `fcitx-remote -c` / `ibus engine xkb:us::eng`；这是会话级全局切换，改的是当前有焦点的那个窗口的输入法。唯一的闸门是 `FocusLost` 触发的挂起标志，而 tmux / byobu 默认不向面板转发焦点事件（需要 `focus-events on`），rvifm 收不到 `FocusLost`，探测就不会停。此前把「切回 rvifm 自动变英文」记为符合预期，没有看到它的另一面。

**MUST**

1. **IME-FOCUS-1 焦点判定**：周期探测区分「rvifm 所在终端是焦点窗口」与「确认不了焦点」两种结论。判定信号按优先级：① 终端焦点事件（已有：失焦挂起、回焦恢复）；② X11 下活动窗口比对（`_NET_ACTIVE_WINDOW` / `_NET_WM_PID` 与 rvifm 所在终端的进程比对，tmux 内经 `TMUX` 与客户端 tty 定位），且只在探测到需要切换时才查询，不每秒拉起进程；③ 都不可用（Wayland、定位不到终端窗口）→「焦点未知」。判定逻辑写成可单测的纯函数。
2. **IME-FOCUS-2 焦点未知时的策略**：新增配置 `[ime] probe`，取值 `focused`（默认，2026-12-06 用户确认）/ `always`（旧行为）/ `off`。`focused` 下焦点未知时不做后台强制，只保留模式边界切换（进入 Normal、离开输入态、Normal 下 Esc、回焦、启动）。`always` 留给不介意影响的用户，`off` 完全关闭周期探测。
3. **IME-FOCUS-3 诊断**：`rvifm doctor` 输出 IME 诊断（是否启用、探测到的输入法框架、是否收到过焦点事件、是否在 tmux / screen 内、活动窗口判定结果）；在 tmux / screen 内且从未收到焦点事件时提示开启 `focus-events`。GUIDE、help.txt、CHANGELOG 同步。
4. **IME-FOCUS-4 真实桌面验证**（人工）：X11 + byobu、原生终端、Wayland 各一轮。

**SIMPLIFIED**：X11 比对依赖可选的 `xprop`，不存在时视为焦点未知；不做桌面级监听服务。

**OUT_OF_SCOPE**：Windows / macOS 的输入法（现状为空操作）；Wayland 各合成器的专用接口。

**已确认（2026-12-06 用户裁决）**：`[ime] probe` 默认取 `focused`——不再影响别的窗口，代价是焦点未知时回到 rvifm 可能要按一次 Esc 才切英文。

**执行顺序**：IME-FOCUS-1 → IME-FOCUS-2 → IME-FOCUS-3 → IME-FOCUS-4。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §163 验证。

## PERF-TUNE — 最低成本体积/启动改进（2026-12-06 蒸馏；用户「接受建议执行最低成本改进，仍然使用 musl，避免依赖缺失」）

**来源**：`PERF-LINUX-1` 实测（docs/COMPARISON.md §7）显示 rvifm 体积 19.8–31.9× 于 vifm、冷启动慢约 0.8 ms、10 万条目首帧慢 8.3×。用户裁决只执行**最低成本**三项中的前两项：release profile 体积优化、归档单份二进制；懒初始化 / PGO / feature 分层留作后续，不在本批。

**MUST**

1. **PERF-TUNE-1 release profile 体积优化**：在 `[profile.release]` 增加 `strip = "symbols"`、`lto = "thin"`、`codegen-units = 1`；**必须保留 `panic = "unwind"`**（AGENTS §5.5 pdf-visual 硬约束）；不新增依赖、不改变默认 feature、不改变 musl 目标矩阵；优化后 `--version` / `--help` 冒烟与全量门禁不变。
2. **PERF-TUNE-2 归档单份二进制（已被 ALIAS-REMOVE 取代，历史记录）**：原方案为 `rv` 与 `rvifm` 硬链接共享一份数据；2026-12-06 用户裁决直接移除 `rv`，只发 `rvifm`，硬链接步骤已删除。musl 静态链接断言与 SHA256SUMS 数量守卫（3 个归档）不变。

**SIMPLIFIED**：当前为「单二进制归档」——不自动创建别名、不在安装脚本里做硬链接；`rv` 完全移除，本地创建方法见 `help.txt` 的「短别名（可选）」。

**OUT_OF_SCOPE**：懒初始化（IME/notify/预览 worker/redb 延迟启动）、PGO、feature 分层瘦身、动态链接系统库、更换分配器、ratatui 渲染层改造——成本高或涉及产品边界，留待后续批次评估，本批不做。

**执行顺序**：PERF-TUNE-1 → PERF-TUNE-2。

**门禁**：AGENTS §6 全量；musl 归档需 `--version` / 静态链接断言 / SHA256SUMS 三条守卫通过；体积数字写入 `docs/COMPARISON.md` §7 并注明方法。

## ALIAS-REMOVE — 移除 rv 短别名，仅保留 rvifm（2026-12-06 用户指令）

**来源**：用户在 PERF-TUNE 归档单份数据讨论后裁决——「移除别名 `rv` 吧，编译测试都不生成，发布也不带了，仅使用一个 `rvifm`，仅在帮助说明中本地如何创建别名就好」。取代 MISC-1 的 `rv` 双 bin 定义与 PERF-TUNE-2 的硬链接方案。

**MUST**

1. **ALIAS-REMOVE-1 单一可执行文件**：删除 `Cargo.toml` 的 `[[bin]] rv` 块，`cargo build` / `cargo build --release` / `cargo install rvifm` 只产出 `rvifm`（Windows `rvifm.exe`）；删除 `tests/cli.rs` 中依赖 `CARGO_BIN_EXE_rv` 的冒烟测试。
2. **发布归档只含 `rvifm`**：`.github/workflows/ci.yml` release 矩阵 `binaries` 改为单文件（Windows `rvifm.exe`），移除 PERF-TUNE-2 的 hardlink 步骤；musl 三腿、aarch64 静态 ELF 断言、SHA256SUMS 数量守卫 3（归档数）不变。
3. **帮助说明本地别名做法**：`src/app/help.txt` 增「短别名（可选）」段，给出 Linux/macOS 的 `alias rv=rvifm` 或符号链接、Windows 的 `doskey` / PowerShell `Set-Alias` 示例；README / GUIDE 及英文派生文档去掉「归档含 rv / `cargo install` 同时安装 rv」的表述（英文仅同步事实，不作为验收依据）。
4. **文档一致性**：TASKS MISC-1 条目标注被本批取代；ACCEPTANCE MISC-1 / D1 / PT-3 段落按当前事实更新；`docs/COMPARISON.md` §1 / §4 / §5 / §7.8 的「双二进制 / 硬链接」改为「单二进制」；STATE / NOTES 记录决策与 WHY。

**SIMPLIFIED**：不在安装脚本或 Cargo 构建脚本里自动创建别名；别名完全由用户本地自行选择（shell alias / 符号链接 / doskey）。

**OUT_OF_SCOPE**：不删除 `:gitui` 等命令级兼容别名（与二进制名无关）；不重写历史 Release/评审文档中的旧事实（它们是当时记录）。

**门禁**：AGENTS §6 全量；`cargo build --release` 产物只有 `rvifm`；`cargo test` 集成测试不再引用 `CARGO_BIN_EXE_rv`；CI YAML 解析通过；musl 矩阵与静态断言不变。

## SORT-FIX — 排序状态每 tab 每 pane 独立持久化与 S 对话框焦点语义（2026-12-06 蒸馏；用户实测反馈）

**来源**：用户反馈两条——①「违反『排序状态为 tab 的每个 pane 独立持有、与目录解耦（切换目录不影响）』；从 session.toml 记录只记录了一份 `[[tabs.sort]]` `[[tabs.right_sort]]`，应该每个 `[[tabs]]` 分别记录左栏与右栏的排序，仅当使用默认排序时可以不记录」；②「按下 `S` 时，默认显示标签栏的焦点栏的排序」。

**MUST**

1. **SORT-FIX-1 会话保存粒度**：`serialize_session` 对**每个** `[[tabs]]` 都写 `sort` 与 `right_sort`（左右 pane 各自独立）；仅当某 pane 使用默认排序（`None`）时该字段可省略；不得因 location 类型（物理/归档/远端）或恢复失败而丢掉某个 tab 已设置的排序。恢复侧同样按 tab 逐条应用左右 pane 排序，失败 tab 的排序不静默并入其它 tab。
2. **SORT-FIX-2 S 对话框焦点语义**：`S` 打开排序弹窗时，初始高亮字段与方向取自**焦点 pane**（焦点在右栏取 `right.sort`，左栏取 `sort`）；对话框内应用（字母/回车）写到同一焦点 pane；非焦点 pane 的排序不被显示或改动。
3. **SORT-FIX-3 回归**：每 tab 左右 pane 排序跨会话往返（含右栏非默认时 `[[tabs.right_sort]]` 必现）；`S` 在左右焦点下分别显示对应 pane 的排序；切换目录后排序保持（SORT-BUG 不回归）；新建标签克隆左右 pane 排序。

**SIMPLIFIED**：会话文件格式不变（`[[tabs.sort]]` / `[[tabs.right_sort]]` 子表）；默认排序仍不落盘（`None` 省略）。

**OUT_OF_SCOPE**：多字段 TUI 栈；把排序写入 TOML 配置；`:sort` 多字段语义改动。

**门禁**：AGENTS §6 全量；`session.toml` 双 tab 双 pane 非默认排序往返断言；S 对话框焦点感知渲染/按键单测。

## VIEW-GREP-UX — 查看区行号跳转、类型过滤与 grep 浏览/折叠（2026-12-07 蒸馏；用户「蒸馏下面内容并执行」）

**来源**：用户给出四份契约的更新片段与五项任务（VIEW-LINE / FILTER-ZDZF / GREP-VIEW / GREP-LAYER / DOC-SYNC）；任务顺序 VIEW-LINE → FILTER-ZDZF → GREP-VIEW → GREP-LAYER → DOC-SYNC。契约先行，GREP 两任务依赖 SEARCH-CONTRACT 更新。SEARCH-CONTRACT 已有 §4.1/§4.2，新增内容顺延为 §4.3–§4.6（编号冲突处理见 NOTES）。不引入新 crate。

**MUST**

1. **VIEW-LINE**：查看区（VIEW S2/S3、grep 浏览区 S2'/S3'）输入 `:` 后跟数字与 `Enter` 跳到该行；N 超出总行数跳末行并提示「行号超出范围，已跳到末行」；`N` 不是命令模式入口，不改文件、不入撤销栈；非数字/空输入取消时不跳转。
2. **FILTER-ZDZF**：`zd` 切「仅目录」、`zf` 切「仅文件」，互斥 toggle——已是该状态时再按回到全部（从「仅目录」按 `zf` 直接切到「仅文件」，反之亦然）；与 `=` 模式过滤叠加（先类型过滤、后模式过滤）；`zR` 重置时一并清除类型过滤、`zO` 恢复时一并恢复；每个 pane 独立；两键序列不误触发单键 `d`/`f`（`f` 是首字母跳转）。状态在左段模式名旁以 `· 仅目录` / `· 仅文件` 附加标签显示。
3. **GREP-VIEW**：grep 结果视图 Tab 进入浏览区后复用 VIEW S2/S3：`j/k/gg/G`/数字前缀滚动、`:N` 跳行、`n/N` 跳下一个/上一个 grep 匹配行（不改结果列表）、`/` 只搜索当前浏览内容（不重新触发 grep）、Tab 回列表、Esc/`w` 关闭浏览区；浏览区为当前选中文件全文并高亮命中行。结果列表（折叠与不折叠模式）`dd`/`D`/`d` 不执行删除，提示「grep 结果只读，请退出后在目录列表操作」。
4. **GREP-LAYER**：grep 结果分层渲染——文件层（图标 + basename + 匹配数圆圈背景色数字，长名尾部截断），匹配行层（相对缩进 + 行号高亮 + 冒号 + 匹配文本，靠后截断以 `...` 开头保证匹配可见）；`zc` toggle 折叠：折叠时仅文件层且文件名显示相对搜索根路径的相对路径，展开时文件层 basename + 匹配行层。折叠模式 `j/k/gg/G`/数字前缀在文件层跳转、`yy/yc/yn/yf` 复制文件路径、`v/t/J/K` 可用、`l`/Enter 打开；不折叠模式 `j/k` 只在匹配行层跳转、`yy` 系列复制匹配行文本、`v/t/J/K` 不适用、`Tab` 切浏览区。`zf` 保留类型过滤语义，`zc` 是 grep 折叠.toggle。保持搜索结果数据模型不变，只改渲染/交互层。
5. **DOC-SYNC**：VIEW / SEARCH / COMMAND / STATUSLINE 四契约按片段更新（SEARCH 段落顺延），GUIDE 增加 `:N` / `zd`/`zf` / grep 浏览与折叠 / 只读说明，NOTES 记录四项 WHY（`:N` 不进命令模式、`zf` 与 vifm 语义差异、grep 只读取舍、`zc` 取代 `zf`），ACCEPTANCE 新增四项验收，PLAN/STATE 同步；四契约/GUIDE/NOTES/ACCEPTANCE 一致无矛盾。

**SIMPLIFIED**：类型过滤状态只在左段 badge 旁显示标签，不新增状态栏模式名；grep 匹配数用文本圆圈数字（不引入图形字体）；折叠只做一级（文件层/匹配行层），不递归。

**OUT_OF_SCOPE**：不改搜索结果数据模型、不新增 crate、不在 grep 结果视图执行删除/移动/重命名、`zc` 不复用 `zf`、`zf` 不做 vifm 的文件名过滤语义、不新增命令模式白名单。

**门禁**：AGENTS §6 全量（fmt/clippy all-targets -D warnings/build/test/`--version`/harness 十六条）；每项对应 ACCEPTANCE 条目通过；`:N` / `zd`/`zf` / `zc` / grep 只读各至少一项回归测试；真实终端视觉渲染人工 deferred。

## FIND-UX — Esc 取消过滤、grep 文件层样式、find/O 统一、结果键位与鼠标（2026-12-07 蒸馏；用户「继续 rvifm 项目」指令）

**来源**：用户五项任务（FILTER-ESC / GREP-BADGE / FIND-UNIFY / FIND-KEYS / FIND-MOUSE）+ DOC-SYNC。顺序 FILTER-ESC → GREP-BADGE → FIND-UNIFY → FIND-KEYS → FIND-MOUSE → DOC-SYNC。不引入新 crate。

**MUST**

1. **FILTER-ESC**：焦点在列表时按 Esc，存在任何过滤态（类型过滤或 `=`）则一并清除并刷新；无过滤态时 Esc 走原有行为（不拦截）。分不分层——类型与 `=` 一并清除。
2. **GREP-BADGE**：grep 文件层格式 `图标 basename (N)`，N 用 accent 色高亮、无背景；N 为匹配数。移除圆圈背景色数字。
3. **FIND-UNIFY**：`O` 进 S1；`:find xx` 直接进 S2；两者 S2 之后行为一致。S1 Enter → 跳转高亮项并退出；S1 Esc → S2；S2 `/` → S1 保留 query；S2 Esc → S0。`O`/`:find` 列表显示相对搜索起始目录的相对路径（搜索根为文件系统根时显示全路径）。
4. **FIND-KEYS**：SEARCH-CONTRACT §4.6 拆分两套——`:find`/`O` 结果（文件名搜索，可写）：`j/k/↑/↓/gg/G/数字前缀`、`yy/yc/yn/yf/数字前缀`、`v/t/J/K`、`dd/D/d`（删除，进撤销栈，删除后从结果移除）、`l/Enter` 跳转、`Tab` 进浏览区；`:grep` 结果（内容搜索，只读）：保持只读约束。`yy/yn/yf/yc` 在 `:find`/`O` 结果中分别复制文件路径、basename、全路径、文件对象；删除后列表刷新、光标落被删条目下一个（无则上一个）。
5. **FIND-MOUSE**：搜索结果列表（`:find`/`O`/`:grep`）支持鼠标单击高亮、双击跳转，与目录列表一致；复用现有鼠标事件处理。

**SIMPLIFIED**：批量删除标记（v/t 选区 + dd）若与撤销栈集成成本过高可先交付单条删除、批量 deferred（NOTES 记录）；相对路径仅用于 `O`/`:find`，grep 沿用现有显示。

**OUT_OF_SCOPE**：不改 grep 只读约束；不新增 crate；不在 grep 结果执行删除；`O`/`:find` 不进入命令模式（S2/S3 仍屏蔽 `:`）。

**门禁**：AGENTS §6 全量；每项对应 ACCEPTANCE 条目通过；Esc 取消过滤 / grep badge / S1 Enter 跳转 / `:find` 删除 / 鼠标各至少一项回归测试；真实终端视觉渲染人工 deferred。

## ALIGN-VIEW — 搜索结果视图与目录列表一致性修复（2026-12-07 蒸馏；用户「继续 rvifm 项目」指令）

**来源**：用户六项任务（FIX-FOCUS / FIX-BROWSE-SEARCH / ALIGN-MOUSE / FIX-MULTISELECT / ALIGN-CONFIRM / DOC-SYNC）。顺序 FIX-FOCUS → FIX-BROWSE-SEARCH → ALIGN-MOUSE → FIX-MULTISELECT → ALIGN-CONFIRM → DOC-SYNC。不引入新 crate。

**MUST**

1. **FIX-FOCUS**：搜索结果视图焦点切换视觉对齐——焦点在搜索列表时列表当前项高亮、浏览区标题不高亮；焦点在浏览区时浏览区标题高亮、列表当前项高亮取消（变灰/降亮）。状态栏模式名随焦点切换（`FIND NORMAL` → `FIND VIEW`）。复用目录列表的焦点样式 token 和渲染逻辑。
2. **FIX-BROWSE-SEARCH**：浏览区 `/` 搜索——实时高亮所有匹配（普通匹配样式）；`n/N` 在匹配间跳转，当前匹配用更醒目的样式（加粗 + 更亮底色，或主题 `CurSearch` token）；状态栏显示「当前匹配/总匹配」；Esc 退出搜索清除高亮恢复滚动位置。文本预览与 `.md` 预览走同一搜索实现（`.md` 基于渲染后的行）。
3. **ALIGN-MOUSE**：搜索结果列表鼠标单击高亮、双击跳转（与目录列表一致）；浏览区支持滚轮滚动；复用现有鼠标事件处理。
4. **FIX-MULTISELECT**：`v`/`t`/`J`/`K` 在搜索列表（`:find`/`O` 结果、`:grep` 非只读层）可用；`gg` 跳转第一项、`G` 跳最后一项；支持数字前缀（如 `5gg`）。
5. **ALIGN-CONFIRM**：搜索列表（`:find`/`O` 结果）多选后按 `d` 弹出的删除确认对话框复用目录列表的确认组件——`j/k` 导航、右侧滚动条、显示选中条目数；不另写一套确认 UI。

**SIMPLIFIED**：确认对话框完整复用（含滚动条）若成本过高可先交付简版（无滚动条），完整复用 deferred（NOTES 记录）；`.md` 预览搜索基于渲染行（VIEW-CONTRACT §3.4 已有此约定）。

**OUT_OF_SCOPE**：不改 `:grep` 只读约束；不新增 crate；不在 grep 结果执行删除；搜索列表不进入命令模式。

**门禁**：AGENTS §6 全量；每项对应 ACCEPTANCE 条目通过；焦点切换 / 浏览区搜索 / 鼠标 / 多选 / 确认各至少一项回归测试；真实终端视觉渲染人工 deferred。

## CONTRACT-FIRST — 契约×推荐值一致性核查裁决（2026-12-08 用户裁决；C01-C11 全 A + U01-U14）

**来源**：用户对 2026-12-08《契约×推荐值一致性核查报告》给出裁决——冲突清单 C01-C11 全部选 A，不确定项 U01-U14 逐项定口径。契约文档（VIEW/COMMAND/STATUSLINE/SEARCH/LIST）与 `design-tokens.md` 是行为唯一事实来源；本节只记录裁决结论，不复制契约矩阵。

**MUST**

1. **C01 A**：状态栏禁止渲染快捷键提示；按键提示只允许出现在删除确认框、命令补全 S4 参数面板、tutor 覆盖层。`STATUSLINE-CONTRACT` 增硬约束，`COMMAND-CONTRACT` §7 删 S1/S2/S3 按键提示行（保留 S4）。
2. **C02 A**：Visual 高亮分 `visual_cursor`（光标所在选中项）/ `visual_selected`（非光标选中项）两个主题 token；`design-tokens.md` 改双 token，各列表视图统一引用、不得自选颜色。
3. **C03 A**：状态栏模式名映射新增 `REPLACE`（交互输入期间）/ `REPLACE CONFIRM`（确认流程期间）。
4. **C04 A**：空结果时 `l`/`Enter` 无效（不进 S2），状态栏显示 `0 results`。
5. **C05 A**：`:find` 结果可删除（`dd`/`d`/`D`），`:grep` 结果只读；`VIEW-CONTRACT` §3.7 改为「`:grep` 只读；`:find` 可删除」。
6. **C06 A**：搜索结果 S2/S3 屏蔽 `:`（与 frecency 对齐，不响应 `:`）；重写 SEARCH §7 该条。
7. **C07 A**：折叠（`zc`）仅 `:grep` 结果适用；`:find` 不折叠，删除「折叠误套到 `:find`」尾段。
8. **C08 A**：状态栏 `GREP VISUAL` 只表示 Visual，删除「（折叠模式）」误标；折叠不改模式名。
9. **C09 A**：`t` 在 Visual 下标记整个选区并退出 Visual 回 S2（tags 保留）；§3.4 补「退出 Visual 回 S2」。
10. **C10 A**：删除/改写 §9 落地状态块中「`O` 输入态 Esc 沿用直接退出」的旧表述，统一为「Esc 回 S2（不退出）」（FIND-UNIFY 替代早前裁决）。
11. **C11 A**：状态栏中段只放选择/标记/进度反馈，禁止放按键提示（与 C01 合并处理）。
12. **U01**：Visual / tagged 状态栏反馈文案统一中文——目录列表 `已选中 N 个文件`、搜索结果 `已选中 N 项` / `已标记 N 项`。
13. **U02**：数字前缀超范围时跳到边界项并提示（固定文案「跳至边界」）。
14. **U04**：Visual 下 `5j`/`5k` 扩展/收缩选区 5 项（Vim 语义）；**U06**：Visual 下 `gg`/`G` 移动并扩展选区到首/尾。
15. **U05**：Visual 下 `Tab` 切焦点并保留选区。
16. **U07**：S2'（焦点在查看区）时列表停止响应 j/k；`Tab` 回 S2 恢复预览跟随。
17. **U08**：空结果状态栏 `0 results`。
18. **U09**：折叠状态仅本次视图有效（重新搜索 / 退出搜索视图后重置为展开）。
19. **U10**：搜索结果列表启用 `Ctrl-u`/`Ctrl-d`（半页步进），对齐目录列表。
20. **U11**：复制（`yy`/`yc` 等）不移动光标；批量删除（Visual/tags 选区 + `d`）作为一次撤销单元（一次撤销全部）。
21. **U12**：折叠时状态栏计数显示「文件索引/文件总数」；展开时显示「匹配行索引/匹配行总数」。
22. **U13**：搜索结果视图明确禁用 `zd`/`zf`/`=`（不写即可能被误实现）。
23. **U14**：新增 `docs/LIST-CONTRACT.md`，作为目录列表 / 搜索结果 / frecency / 命令补全共享的列表类交互语义唯一事实来源，接入 AGENTS §1/§2/§11。

**OUT_OF_SCOPE**：不改 `:grep` 只读约束（除 `:replace` 外）；不新增 crate；搜索结果列表不进入命令模式（S2/S3 屏蔽 `:`）；不自动发版（REL-8）。

**门禁**：AGENTS §6 全量；`cargo fmt` / `clippy -D warnings` / `build` / `test` / `--version` 通过；harness 一致性核对通过；真实终端视觉渲染人工 deferred。

---

## ARCHIVE-META — 归档 VFS 属性列与解压属性保留（2026-12-08 蒸馏；用户实测反馈）

**背景**：进入压缩包 VFS 后文件列表只显示名称/大小，缺日期与权限；解压后 mtime 被重置为当前时间、可执行位丢失。对齐 `unzip` / `tar -x` 行为。

**MUST**

1. **ARCHIVE-META-1 VFS 属性列**：归档条目列表显示与物理目录对齐的属性列——至少修改日期与权限/可执行标识（若归档格式本身存储该元数据）。`ArchiveFs` 的 metadata() 解析归档条目的 mtime 与 Unix mode/permission；渲染层对 `Location::Archive` 不禁用这些列。
2. **ARCHIVE-META-2 解压 mtime 保留**：从归档提取文件到物理目录时，保留归档记录的 mtime（调用 `filetime` / `utimensat`），不重置为当前时间。
3. **ARCHIVE-META-3 解压权限位保留**：提取时恢复归档记录的 Unix mode（`set_permissions`），保留可执行位。
4. **ARCHIVE-META-4 yyp 与 :extract 统一写入路径**：归档内 yank → 物理目录 paste（`yyp`）与 `:extract` 共享同一「归档条目 → 物理文件」写入函数（含 mtime + 权限），避免两套实现漂移。
5. **ARCHIVE-META-5 降级而非静默丢弃**：某些归档格式（如 zip 在 Windows 创建）本身不存 Unix 权限——此时 mtime 仍尽量保留，权限缺失则跳过（不 panic、不丢已有权限），并在 NOTES 记录降级口径。

**SIMPLIFIED**：仅支持 zip / tar 两类主流格式的完整元数据保留；rar/7z/deb 等内部权限差异降级为 None（不 panic、不丢已有权限）。

**OUT_OF_SCOPE**：不改归档只读边界（§5.1）；不实现嵌套归档递归浏览；不新增解压必需依赖（`filetime` 若已在依赖树内则复用，否则用 `std::fs::set_permissions` + `utimensat` 等价 syscall，禁止硬加新 crate）。

**门禁**：AGENTS §6；含可执行文件 + 过去日期的 zip/tar 提取后 `ls -l` 权限位保留、`stat` mtime 未被重置。

---

## PICK-CLI — rvifm pick 空白与 stdin 契约对齐（2026-12-08 蒸馏；用户实测「一片空白」）

**背景**：`rvifm pick` 在终端直接运行（无管道输入）时表现为空白；空 stdin 无提示。核对 SPEC §4.6 / AUDIT-15 的预期行为并对齐实现。

**MUST**

1. **PICK-CLI-1 无 stdin 可读提示**：`rvifm pick` 在 stdin 为终端（非管道、非重定向）时，不阻塞等待输入，给出可读提示（如「从 stdin 读取候选列表，例：fd | rvifm pick」）到 stderr 并以非零码退出，而非静默空白或挂起。
2. **PICK-CLI-2 空候选提示**：stdin 已 EOF 但无任何候选行时，交互式选择器显示「（无候选）」（现状已有 L1906），并在非 TTY filter 语义下以 exit 1 退出（现状已有）；契约与实现一致即可。
3. **PICK-CLI-3 契约对齐核对**：核对 SPEC §4.6 / AUDIT-15——stdin 每行一个候选、`--topic dir|file`、空数据库降级（不裸 NotFound）、退出码语义；实现与契约不一致时先修契约或修实现，并在 NOTES 记录差异。

**OUT_OF_SCOPE**：不改 pick 只读红线（§5.3）；不新增 fzf 兼容参数子集（M38-2 已定）；不改 frecency 评分。

**门禁**：`printf "a\nb\nc\n" | rvifm pick` 能显示候选并选中输出到 stdout；无 stdin（终端直跑）给出可读提示而非空白。

---

## TUNE-UI — 预览标题简化 / 状态栏分隔符 / 排序指示（2026-12-08 蒸馏；用户实测）

**背景**：预览标题含装饰字符、右下角信息用 · 分隔、索引总数无排序信息。

**MUST**

1. **TUNE-UI-1 预览/浏览标题简化**：预览区标题只保留全路径，去掉小圆点「·」与「预览」字样；路径过长按统一截断原则（优先保留文件名部分，中间或尾部截断）。
2. **TUNE-UI-2 右下角分隔符改空格**：状态栏右段文件信息（名称、大小、日期等）之间用空格分隔，去掉「·」。
3. **TUNE-UI-3 索引/总数前加排序指示**：
   - 目录列表：`n/m` 前显示当前排序字段与方向（如 `name↑` / `mtime↓`）。
   - frecency 列表：固定 `frecency↓`（仅降序）。
   - `:find` / `:grep` / `:replace` 等无排序概念的视图：**不显示**排序前缀（不加占位符）。

**OUT_OF_SCOPE**：不改排序弹窗（SORT-UI 已定）；不改排序算法本身。

**门禁**：目录列表右下角显示 `name↑ 1/21` 样式；预览标题无装饰字符；右段信息空格分隔无 ·。

---

## SCROLL-PERF — 大目录滚动与预览异步化评估（2026-12-08 蒸馏；用户实测卡顿）

**背景**：大目录（/home/dlt/Downloads）按住 j 滚动卡顿；开预览后加剧。成本高，先评估根因再决定是否重构。

**MUST**

1. **SCROLL-PERF-1 根因定位**：逐帧渲染是否对每个可见条目同步 `metadata()`/stat（大小/日期/权限）；按键路径是否有同步 read_dir 重排。对照 vifm 惰性/缓存行为。产出根因报告（含证据：profile 或定点插桩）。
2. **SCROLL-PERF-2 预览解耦评估**：预览生成是否在按键线程同步（文本读取/语法高亮/图片解码）；评估是否需移后台线程 + 防抖/取消。参考 VIEW-CONTRACT 预览异步化约定（如有）。
3. **SCROLL-PERF-3 按成本决定落地范围**：若根因是「属性逐帧同步 stat」→ 用现有懒加载缓存（state.rs M92-2 已按可见行补齐 size/mtime/perm）即可收掉小卡顿；若需预览异步化大范围重构 → 拆独立里程碑，本批次只出评估结论，不强行重构。

**SIMPLIFIED**：优先复用既有缓存与懒加载，不新增大范围异步框架。

**OUT_OF_SCOPE**：不引入新渲染框架；不重写预览引擎（M60 已定异步架构，若已实现则核对对齐即可）。

**门禁**：评估结论入 NOTES；小卡顿（属性同步）修复后 5000+ 文件目录按住 j 滚动 3 秒无 >100ms 卡顿（人工测量可 deferred）。

---

## PERF-DRAW — 渲染耗时定位与降本（2026-12-10 用户在 PERF-RENDER 报告后确认 A→B→C；见 docs/COMPARISON.md §8）

**背景**：PERF-RENDER 报告确认 ratatui 0.30.2 已内建增量 `BufferDiff`，`draw_widget` p50=34.55 ms 是伞形计时。用户选定顺序 A → B → C，本批不改渲染引擎、不换依赖。

**MUST**

1. **PERF-DRAW-1 细分 span 定位**：在 `draw_and_snapshot` 的 `terminal.draw` 闭包内增加 `render_closure` span（包住 `render(frame, state, mode, msg)`），使日志可直接对比「render 闭包耗时」与「draw_widget − render_closure = diff + 写 + flush」两段；disabled 时零开销约定与「行为不变」不变；不新增依赖。
2. **PERF-DRAW-2 减少每帧变化字节**：把 `AppState.directory_preview_cache` 的值改为 `Arc<Vec<FileItem>>`，渲染时只克隆 Arc（引用计数）而非整棵浅层 tree；渲染结果、缓存失效键（目录 mtime）与 16 条上限均不变。
3. **PERF-DRAW-3 CSI 2026 同步更新**：每帧绘制前后用 crossterm `BeginSynchronizedUpdate` / `EndSynchronizedUpdate`（`execute!`，确保字节立即下发）包裹；终端不支持时静默降级；不改变键位/焦点/alt-screen 的一次性命令语义；真实终端视觉验证可 deferred。

**SIMPLIFIED**：只拆两段（render 闭包 / 其余），不自研 Backend 包装做 syscall 级第三段计时。

**OUT_OF_SCOPE**：更换渲染器（cursive / ratatui-widgets / 自研）、引入新依赖、行级 diff（PERF-RENDER §8 方案 D 未选）、重新引入 PERF-LIST 的可见行截断（HEAD `1706a22` 已因越界回归回退）。

**门禁**：未设 `RVIFM_PERF_LOG` 时热路径零开销；设日志后每帧有 `render_closure` 与 `draw_widget` 两条事件；目录浅层树预览渲染结果与改前一致（现有渲染回归）；CSI 2026 不支持的终端不 panic、状态栏/列表无残影（人工 deferred）。

---

## PERF-OBS-5 — 帧间空隙可观测性（2026-12-10 用户第二轮实测；见 TASKS PERF-OBS-5）

**背景**：PERF-DRAW 后 `draw_widget` p50≈10ms、`render_closure`≈8ms、diff/写仅≈2ms，lazygit→PDF 段 16→9ms，进程内渲染已快。用户感知的卡顿未落在现有 span 内；旧日志无绝对时间戳，无法计算帧间空隙。

**MUST**

1. **PERF-OBS-5 时间戳**：`perf_log` 每条 JSON 记录增加 `ts_ms`（进程启动起的单调毫秒数），使相邻 `frame` 的差值可反映帧间空隙；未开启 `RVIFM_PERF_LOG` 时仍保持零开销。
2. **PERF-OBS-5 poll 插桩**：事件循环的 `event::poll` 外包 `poll_wait` span，区分「循环其它段耗时」与「轮询阻塞」。
3. **行为不变**：不改变任何功能行为、不新增依赖；现有日志消费方（人工分析）兼容新增字段。

**OUT_OF_SCOPE**：据本轮日志直接改渲染引擎或预览逻辑（需时间戳数据先定位）。

**门禁**：未设环境变量时热路径零开销；设日志后每行含 `ts_ms`、轮询期间出现 `poll_wait`，`cargo test` 全绿。

---

## PDF-GATE — 未按 `w` 时 PDF 视觉就绪判定的同步阻塞（2026-12-10 用户第三轮实测定位）

**背景**：用户第三轮带 `ts_ms` 日志定位——光标落到 PDF 时 UI 线程阻塞：14MB PDF 3.7s、214MB PDF 5.6s、小 PDF 0.4–0.5s；`lazygit→pdf` 的「卡住」实际是落到 PDF 那一刻。根因：`src/state.rs` 的 `target_preview_ready` 对 `PreviewKind::Pdf` 无条件调用 `cached_visual_page_png`（同步 `pdf-inspector` 解析 + `pdftoppm`/`mutool` 外部进程），且不受 `view_mode` 门控；而 `render_view_path` 的视觉分支本就有 `!quick`（未按 `w`）门控，两侧不一致。

**MUST**

1. **PDF-GATE-1 补齐 view_mode 门控**：`target_preview_ready` 的 PDF 视觉就绪分支仅在 `view_mode` 为真且 `pdf_image_pages > 0` 时调用 `cached_visual_page_png`；未按 `w` 时只查 `special_preview` 文本缓存，不做任何同步 PDF 解析/外部渲染。
2. **PDF-GATE-2 纯函数回归**：抽出「是否允许 PDF 视觉就绪检查」的纯函数并测试 `!view_mode` / `pdf_image_pages=0` 均返回 false，防止门控被再次摘除。
3. **行为对齐**：与 `render_view_path` 的 `!quick` 门控、PERF-FIX P0 的「非 view 模式不触发重型解析」一致；不按 `w` 时 PDF 帧不得出现秒级阻塞。

**OUT_OF_SCOPE**：`view_mode` 已开启时的 PDF 视觉渲染仍同步（既有行为，另立任务评估异步化）；不引入新依赖、不改 PDF 探测链顺序（AGENTS §5.5）；不改渲染引擎。

**门禁**：`RVIFM_PERF_LOG` 下不按 `w` 滚过 14MB/214MB PDF，相邻 `frame` 的 `ts_ms` 差不再出现 >1s 的「key→draw」空隙；984+ 单测与 13 CLI 全绿。真实终端复测人工 deferred。

---

## PREVIEW-GATE — 列表态不执行任何 preview 操作（2026-12-10 用户确认；见 VIEW-CONTRACT §4/§4.1、SEARCH-CONTRACT §4.1、COMMAND-CONTRACT §10.5）

**背景**：PERF-FIX（2026-12-09）已定「未按 `w` 不触发重型解析」，但 2026-12-10 PDF-GATE 实测发现 `target_preview_ready` 的 PDF 就绪判定（同步 `pdf-inspector` + `pdftoppm`）绕过该约束——14MB PDF 阻塞 3.7s、214MB 阻塞 5.6s。用户确认：该约束为全局规则，且同样适用于 `o`/`O`/`:find`/`:replace` 仅列表、未开启预览的场景。

**MUST**

1. **全局门控**：任何入口处于「仅列表、预览未开启」状态时，`j/k` 导航与光标变化**不执行任何 preview 相关操作**——解码、渲染、后台解析、**就绪判定、缓存预热、外部工具调用**一律不触发。
2. **入口覆盖**：普通目录列表（`w`/`:view`）、`o` frecency、`O`/`:find`、`R`/`:replace` 三种上下文一致适用；`:grep` 默认预览已开启（按 VIEW-CONTRACT S1 规则），按 `w`/`Esc` 关闭后同样适用。
3. **契约同步**：行为规则以 VIEW-CONTRACT §4/§4.1、SEARCH-CONTRACT §4.1、COMMAND-CONTRACT §10.5 为准；修改相关代码须同步对应契约的状态 × 按键矩阵，不得只改代码。

**SIMPLIFIED**：`o` frecency 显式开启预览时仍只显示图片元数据（尺寸/格式），不渲染本体。

**OUT_OF_SCOPE**：预览已开启后的异步化（按 `w` 的 PDF 视觉渲染仍同步，另立任务评估）；不改变各入口的默认显隐（`O`/`:find` 默认关、`:grep` 默认开）。

**门禁**：未设 `RVIFM_PERF_LOG` 时零开销；设日志后不按 `w` 滚过 14MB/214MB PDF 不出现秒级 key→draw 空隙；三份契约矩阵与代码一致。

---

## PREVIEW-AUDIT — 全文件类型列表态门控审计（2026-12-10 用户指令）

**背景**：PDF-GATE 修复并复测确认后，用户要求统一确认其它文件类型是否有同类「列表态仍同步跑重操作」的问题。

**MUST**

1. **PREVIEW-AUDIT-1 全类型审计**：逐类型核对列表态（未按 `w` / 预览未开启）是否仍触发同步重操作——图片解码、归档成员列举（zip/tar/gz/xz/bz2/zst/deb/7z/rar）、Office 提取、PDF 解析与视觉渲染、markdown 渲染、文本/CSV/JSON 读取、目录 tree 构建、frecency 预览、`:replace` 确认前的查看区、`pick` 选择器；给出文件:行号证据与触发条件。
2. **PREVIEW-AUDIT-2 漏网修复**：对审计确认的列表态重操作补门控，加回归测试；不扩大到「预览已开启」场景的异步化（另立任务）。
3. **PREVIEW-AUDIT-3 契约同步**：审计结论写入 VIEW-CONTRACT §4.1 / SEARCH-CONTRACT §4.1 / COMMAND-CONTRACT §10.5 与 NOTES；不改契约以外的行为。

**OUT_OF_SCOPE**：按 `w` 后的渲染异步化；引入新依赖；改变各入口默认显隐。

**门禁**：审计覆盖每个文件类型且给出调用点与门控状态；985+ 单测与 13 CLI 全绿；harness 十六条通过。

---

## VIFM-COMPARE — 最新版本 vifm × rvifm 对比数据更新（2026-12-10 用户追加指令）

**MUST**：用本机最新 `vifm 0.15`（`/usr/local/bin/vifm`，2026-09-14 编译）与当前 HEAD 最新 rvifm（重新 `cargo build --release`）重测：发行/主二进制体积、进程冷启动（`--version`，预热 + 多采样取中位数）、`VmHWM`、pty TUI 首帧（小目录与较大目录）、可可靠的搜索入口；更新 `docs/COMPARISON.md` §7 数据与结论，注明版本、环境、方法与样本数，拿不到的标「未测」并写原因，禁止编造或混用旧口径。

**OUT_OF_SCOPE**：不改产品行为；不把 Windows 沙箱数据与 Linux 真机数据混用；不重测真实终端视觉协议。

---

## LARGE-DIR — 大目录首帧优化方案（2026-12-10 提案；待用户确认后立项）

**背景**：COMPARISON §9.2 实测 10k 条目首帧 rvifm 251.64 ms vs vifm 0.15 59.50 ms（4.23×）。补充插桩（`/tmp/rvifm-10k.log`）：首帧 `frame`=50.03 ms，其中 `list_build`=27.77 ms（构建全部 10,000 个 `ListItem`）、`render_closure`=49.64 ms、`buf_clone`=0.04 ms；约 200 ms 落在目录加载/排序阶段（尚无 span）。结论：差距由「加载/排序」与「全量列表构建」两段共同构成。

**推荐策略与顺序**（按顺序实施，每项独立可验收）：

1. **LARGE-DIR-1 可见行列表构建（核心）**：`render` 中 `list_items` 只构建 `scroll..scroll+height` 可见行；`ListState` 的 `selected` 改为 `cursor - scroll`、`offset = 0`，使索引与截断后的向量一致——这是 PERF-LIST 被 `1706a22` 回退的正确重做（上次失败根因是保留完整 entries 索引导致 offset/selected 越界、滚到底只剩一行）。双 pane 同策略。须覆盖 `..` 行、Visual/选区高亮、鼠标命中与滚动同步的渲染回归。
2. **LARGE-DIR-2 排序热路径降本**：`load_entries` 中 `ignore_case_sort`（默认 true）当前在 `sort_by` 比较里反复 `to_lowercase()`（O(n log n) 次分配）；改为 `sort_by_key` 预计算小写键（O(n) 次），保持 dirs-first 与稳定排序语义不变。`active_theme()` 提到循环外、`Vec` 预分配容量。
3. **LARGE-DIR-3 加载阶段可观测性 + 回归基准**：目录加载 worker 加 `dir_load` / `sort` span（disabled 零开销），把 §9 的 pty 首帧测量脚本化，形成 10k 目录前后可比基准；不引入新依赖。
4. **LARGE-DIR-4 延后图标嗅探（用户追加确认，取代原常驻内存评估）**：无扩展名普通文件在 `load_entries` 阶段不做 `File::open` + 4KB 嗅探，统一给默认图标；`fill_visible_attrs` 在可见行按需嗅探并按路径缓存；同时修正部分 TOML 配置把文档默认 true 的字段反序列化为 false 的问题（`lazy_attrs` 等）。常驻内存优化（`VmHWM` ~2×）未在本批处理，若仍需则另立任务。

**SIMPLIFIED**：不做渐进式/骨架首帧（改变「首帧即可见完整列表」语义）；不引入新依赖、不改渲染引擎。

**OUT_OF_SCOPE**：按 `w` 后的预览异步化、真实终端视觉协议、Windows 平台数据混用、重新引入 PERF-LIST 的旧截断实现。

**门禁**：10k pty 首帧相比基线 251.64 ms 有可量化下降；`list_build` 不再随条目总数线性增长；现有渲染/滚动/鼠标回归全绿；986+ 单测与 13 CLI 通过。**未获用户确认前不实施。**

---

## YANK-ALIGN — yy/yc/yn/yf 与 vifm 对齐（2026-12-10 审计，用户确认后实施）

**背景**：用户 `vifmrc` 定义 `yc` = `copy-file-to-clipboard.sh %f %i`（**复制文件对象**供其它文件管理器右键/ctrl-v 粘贴），`yf`/`yn` 为全路径/文件名（小写多行、大写单行），且支持 `v` 视觉多选与 `t` 标记。rvifm 现状与之存在差距（见 TASKS YANK-ALIGN-1 审计结论）。

**MUST**

1. **YANK-ALIGN-1 审计**：逐入口列出 yy/yc/yn/yf 的实际语义、选集范围、计数支持与契约文本差异，给出文件:行号证据。
2. **YANK-ALIGN-2 语义对齐**：`yy` = 复制到 rvifm 内部 yank 缓冲供 `p`/`P` 粘贴；`yc` = 复制**文件对象**到系统剪贴板（非文件内容）；`yn` = 文件名；`yf` = 全路径；四项支持数字前缀 `N`（取光标起 N 条），与 Visual/tags 选集同源。
3. **YANK-ALIGN-3 适用范围**：目录列表、`o` frecency、`O`/`:find`、`:grep`（含折叠后）Normal 模式行为一致；同步 LIST-CONTRACT §6 与 SEARCH-CONTRACT §4.6 的复制表，补齐回归。

**OUT_OF_SCOPE**：vifm 的大写 `YF`/`YN` 单行空格模式（用户本轮未要求）；命令补全/查看区文本的既有复制语义。

**门禁**：契约矩阵与代码一致；各入口 yy/yc/yn/yf 的单选、多选、数字前缀回归全绿。

---

## ARCHIVE-INDEX — 流式归档索引（IDX，2026-12-10 用户指令）

**MUST**

1. **格式覆盖**：tar.gz / tar.xz / tar.zst（及 .tgz）走 `IndexedArchiveFs`（iluvatar 0.7，default-features=false + gzip/xz/zstandard，**无 bz2**——C binding + 性能双输）；zip/tar/tar.bz2/7z 现有路径不动；`.iso` 走 `IsoFs`（isomage 2.1，零运行时依赖，不经 iluvatar）。
2. **缓存**：`$XDG_CACHE_HOME/rvifm/archive-index/<sha256(路径+大小+mtime)>.idx`；`[archive] index_cache = false` 可关；写用临时文件+rename；损坏/版本不匹配删除重建；`:archive-index clear` 清理。
3. **首次索引**：后台线程（注册表去重），UI 不阻塞——空列表 + 「索引中 N% · 成员 M」文案；完成主循环自动刷新；失败回退「按 Enter 浏览」。xz/zstd 索引用 `BudgetRatio(0.02)` 封顶。
4. **预热**：`[archive] preindex_on_browse` 默认 **false**（仅首次 VFS 打开/w 预览触发；true 时浏览目录后台预热）。
5. **ISO 权限降级**：无 Unix 权限/mtime，`ArchiveEntry` 给 None（与 DebFs/RarFs 同款）。

**OUT_OF_SCOPE**：tar.bz2 索引（维持 >64MB 降级提示）；deb 成员级索引缓存（键方案在 NOTES，实现待后续）；预览已开启场景的其它异步化。

---

## FOCUS — tmux/screen 焦点事件检测、降级与提示（2026-12-11 用户指令，见 docs/TASKS.md）

**来源**：tmux 的 `focus-events` 是服务器级选项、默认 off；未开启时 tmux 不转发焦点事件（`\e[O` / `\e[I`），`probe=focused` 拿不到焦点结论。screen 的焦点报告机制不同且使用较少，本批只检测 `$STY` 并提示用户自行配置。

**MUST**

1. **FOCUS-1 检测层**：新增只读检测模块（`src/focus.rs` 或等价位置）：`in_tmux()` 检查 `$TMUX`、`in_screen()` 检查 `$STY`（仅用于提示）；`tmux_focus_events() -> On | Off | Unknown` 由 `tmux show-options -gqv focus-events` 判定，命令不可用 / 200ms 超时 / 非零退出码 / 输出无法解析一律 `Unknown`。检测在 Linux 的 TUI 启动后台线程执行一次（Windows / macOS 的 IME 为空操作，不查询）；`rvifm doctor` 作为用户显式触发可做一次只读查询。不进热路径、不每帧执行、不反复刷屏；失败静默降级，不报错、不 panic。不引入新 crate，用 `std::process::Command`。
2. **FOCUS-2 优雅降级**：`[ime] probe = focused` 且 `in_tmux()` 时：`On` 正常启用；`Off` / `Unknown` 不启用 focused 探测，内部状态标记「已降级」，焦点事件通道按不可信处理（回退到不依赖焦点事件的默认探测——焦点未知时不做后台强制，保留模式边界切换与 X11 活动窗口比对），不得保留「focused 已启用」标记。`in_screen()` 且 probe=focused 同样降级。非 tmux / screen 环境行为不变。
3. **FOCUS-3 非阻塞提示**：降级时在状态栏给一次性提示——tmux 场景文案给出在 `~/.tmux.conf` 中加入 `set -g focus-events on` 并重新 attach；screen 场景提示需自行配置焦点报告。同一进程内同一提示最多一次，不弹窗、不打断操作、不含「一键修复」暗示；窄屏状态栏截断时以 `rvifm doctor` 的完整文案为准。
4. **FOCUS-4 文档**：SPEC / GUIDE / NOTES / ACCEPTANCE 同步，无矛盾，无对已移除命令的引用。

**SIMPLIFIED**：screen 只检查 `$STY` 并提示，不实现 screen 焦点报告机制的细节探测。

**OUT_OF_SCOPE / 设计决定（CUT）**：不提供 `:tmux-focus-on` 或任何自动设置 tmux 选项的命令；rvifm 不执行 `tmux set`、不修改 `~/.tmux.conf` 或任何 tmux 配置文件。理由（WHY，详见 NOTES）：`tmux set` 仅临时生效（server 重启即失效，且需 detach/attach 才真正转发），一键式命令会误导用户以为问题已持久解决；持久化应由用户在自己的配置中掌握。screen 细节探测不在本批范围。

**执行顺序**：FOCUS-1 → FOCUS-2 → FOCUS-3 → FOCUS-4。**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §189 验证。

---

## FOCUS-IME — 复用器内焦点误判修复（2026-12-11 用户实测反馈，见 docs/TASKS.md）

**来源**：`rvifm doctor` 显示 `tmux focus-events: on`，但在 byobu/tmux 中 rvifm 是当前焦点 pane、而 byobu/tmux 所在窗口已失焦时，rvifm 仍阻止其它应用启动中文输入法。根因（详见 NOTES）：复用器转发的焦点事件只代表 pane/窗口焦点，不等于外层终端的 OS 焦点；`ime_focus_verdict` 把 `(Some(true), _)` 直接判为聚焦且跳过 X11 佐证，`FocusLost` 又可能未被转发，导致 `FOCUS_FOCUSED=true` 长期残留并被每秒 `force_english()` 使用。

**MUST**

1. **FOCUS-IME-1 修复**：`probe=focused` 且处于 tmux / screen 内时，终端焦点事件不得单独作为「OS 层已聚焦」的证据——必须补充 X11 活动窗口比对（`xprop` + 客户端进程祖先链）：明确匹配才后台强制，明确不匹配按失焦处理，无法判定（缺 `xprop` / Wayland / 定位不到终端）按未知处理且不后台强制。复用器内 `FocusGained` 不得直接触发 `force_english()`（该事件可能只是 pane 切换）。原生终端的焦点判定、`always` / `off` 策略及 Normal Esc / 模式边界切换保持原有行为。
2. **FOCUS-IME-2 测试与诊断**：复用器焦点判定的纯函数矩阵有回归测试；X11 不可用时不得每秒重复 spawn 外部命令；`rvifm doctor` 输出当前生效的焦点策略（原生终端 / 复用器需 X11 佐证）与 focused 探测状态，便于用户确认。
3. **FOCUS-IME-3 文档**：SPEC / GUIDE / NOTES / ACCEPTANCE / CHANGELOG 同步，说明 tmux `focus-events=on` 仍不能替代 OS 级焦点佐证。

**OUT_OF_SCOPE**：不引入新 crate；不实现 Wayland 专用焦点接口；不更改 `[ime] probe` 的三个取值；不修改 tmux / screen 配置。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §190 验证。

---

## FIX-EXEC — 实测八项修复（2026-12-11 用户指令，见 docs/TASKS.md）

**来源**：用户实测八项（h 返回光标、排序保持、索引角标、索引进度刷新、可执行文件颜色、日期对齐、非焦点列显示确认、tar.bz2 行为确认）。每项先复现/确认根因写入 NOTES 再修。

**MUST**

1. **FIX-CURSOR-H / FIX-SORT-PERSIST**：`l`/`h` 导航后保留进入前的完整视图快照——光标条目、视口滚动偏移、排序规则、过滤状态。根因（已复现）：① `[ui] lazy_attrs` 默认 true 下 `load_entries` 置 `mtime/size=0`，`navigate_to` / `Tab::refresh` / `Pane::refresh` / `hist_jump` 重载后重应用排序前未补齐元数据 → size/mtime 排序全部平局退化为名称序；② `navigate_to` 无条件 `scroll=0`（视口跳回顶部）且 `=` 过滤只在 `Tab::refresh` 应用（导航后静默丢失）。修复：排序前按 M102-1 同源守卫先 `fill_all_attrs`；新增 `scroll_memory`（与 `cursor_memory` 同键），离开前记忆、返回上一视图时原样恢复（渲染层钳制）；`navigate_to` / `hist_jump` 重载后重应用过滤 retain。vifm 目录历史语义：`h` 是「返回上一视图」不是「重新打开父目录」。
2. **FIX-IDX-BADGE 契约变更**：索引标记语义改为——未索引**不显示**标记；索引中显示进度（`…`/进度）；已索引 `✓`；失败 `!`。位置优先在图标上覆盖显示，宽度不计入文件名列/日期列。同步 SPEC / STATUSLINE-CONTRACT / IDX-UI-1 验收条目。
3. **FIX-IDX-SPINNER**：索引进度随 tick 动画刷新、进度回调驱动 UI 重绘与成员实时追加、索引完成后自动刷新列表（无需退出重进）。
4. **FIX-EXEC-COLOR**：可执行文件恢复可区分颜色。**已确认（2026-12-11）**：颜色来源 = 主题 token `ft_exec`（缺失回落固定绿），默认主题下链路完好无回归；用户裁决保持主题跟随（自定义主题定义 `ft_exec` 时跟随主题属预期）。
5. **FIX-ALIGN-DATE**：日期列右对齐不因超长文件名/角标偏移（列宽计入角标）。
6. **CONFIRM-NONFOCUS-COLUMNS**：**已确认（2026-12-11）**：非焦点 pane 也显示大小/日期（渲染复现通过），两栏同口径，非渲染遗漏；隐藏仅窄终端 / `attrs_column=false` / `:tree` / 查看器覆盖（设计行为），不修代码。
7. **CONFIRM-BZ2-BEHAVIOR**：**已确认（2026-12-11）**：BZ2-PERF 已落地（`TAR_MEMBER_CACHE` 命中跳过全扫）；首次进入慢 = 全量 bzip2 解码扫描属设计（tar.bz2 不接入后台索引、无 spinner/进度），缓存后不重扫；不修代码，GUIDE 明确与 tar.gz 的体验差异。

**SIMPLIFIED**：CONFIRM 类任务以结论记录为主，用户确认后再决定是否修。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §191 验证。

---

## FIX-SNAPSHOT — 视图快照闭环与异步重载排序（2026-12-11 蒸馏）

**MUST**

1. **异步目录重载排序完整性（FIX-SNAPSHOT-1 / 用户实测）**：`State::drain_dir_loads` 在应用持久化的 size/mtime 排序前，lazy_attrs 下必须先按目录根补齐 `size/perm/mtime/is_exec`（共享 `fill_attrs_from_root`），左右 pane 同源。禁止出现「排序状态正确（状态栏显示 size/mtime）但列表按名称序」的状态——否则下一次同步刷新（h/l）会突然重排。用户实测的右栏 `archives-check` `web.tar.xz` 在 `h` 后跳位、列表整体重排，另由 FIX-RIGHT-H 定位为右栏 `h` 投影路径泄漏左栏排序（非本条异步路径）；本条仍作为异步重载排序正确性约束保留。
2. **`hist_jump` 视图快照（FIX-SNAPSHOT-2）**：`histprev`/`histnext` 离开当前视图前必须 `remember_cursor`（含 scroll），返回时恢复 cursor/scroll/过滤/排序；与 `navigate_to` 同口径，避免前进/后退把未记忆视图的视口清 0。
3. **回归覆盖（FIX-SNAPSHOT-3）**：右 pane 必须有 filter + scroll + 光标 + `sync_viewport_scroll` 的往返回归（不再只测左 Tab）；左 pane 的多条目滚动测试需经 `sync_viewport_scroll` 断言视口不被钳回顶部。

**SIMPLIFIED**：接口与存储不变（`scroll_memory` / `cursor_memory` 仅内存）；不新增键位；不改变 vifm 目录历史语义。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §198 验证。

---

## FIX-RIGHT-H — 右栏 h/← 排序与历史隔离（2026-12-11 用户复测）

**MUST**

1. **右栏 `h`/`←` 走 Pane 导航**：右栏焦点下 `h`/`←` 必须由 `Pane::return_parent` 处理（右栏独立 `cursor_memory`/`scroll_memory`/`history`），不得经 `dispatch_right_pane` 投影后调用 `Tab::return_parent`；`Nh` 计数与左栏一致，逐级上溯。
2. **投影含排序状态**：`dispatch_right_pane` 的进入/退出成对交换必须包含 `sort`，保证共享分发器中的刷新/导航按焦点 pane 的排序重排；禁止把对侧 pane 的排序泄漏到当前 pane。
3. **历史隔离（FIX-1222 更新）**：右栏 `h`/`l`/`Enter` 等导航写入**右栏独立 history**，不得写入左栏 `history`/`cursor_memory`/`scroll_memory`，也不得改变左栏排序状态；投影同步交换 history/hist_pos。

**SIMPLIFIED**：不新增键位；归档根返回物理目录、光标落在归档文件条目上的行为不变。FIX-1222 起右栏拥有独立历史栈（原「右栏无 history」旧语义由本批更新）。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §199 验证。

---

## ARCHIVE-INDEX-UI — 索引角标 / 直接进入 / tar.bz2·rar 缓存（2026-12-10）

**MUST**

1. **索引角标（IDX-UI-1 / FIX-IDX-BADGE 契约变更）**：流式归档（tar.gz/tgz/xz/zst/deb）
   列表角标——**未索引不显示角标**（无信息噪音，且避免占位列宽）；`…` 索引中 /
   `✓` 已索引 / `!` 索引失败（黄）；tar.bz2/rar 红 `!`（慢格式）；zip/tar/7z/iso
   无角标。角标渲染在行尾（git/size/日期之后），**不占用文件名列与日期列宽度**——
   带角标与不带角标的条目，名称列与日期列对齐。
2. **未索引直接进入（IDX-UI-2）**：按 l/enter/w 立即进入 VFS 不阻塞；`..` 行盲文
   spinner + 「索引中 N% · 成员 M」；成员随索引发现实时刷新（discovered 回调收集）；
   h 返回不中断索引；失败提示「按 Enter 重新尝试」。
3. **tar.bz2/rar 缓存（BZ2-PERF）**：成员表首次扫描后缓存（内存，键=路径+mtime+size），
   后续 open/导航/列目录走缓存不重扫；成员读取接受顺序解码成本（solid rar 已知边界）。
4. **命令（IDX-CMD）**：`:archive-index status`（任务进度）/ `cancel <路径>`（取消，
   部分索引保留落盘）/ `clear`（清缓存）。

**OUT_OF_SCOPE**：FUSE 挂载；整体列表滚动性能；vifm 对比的跨进程共享场景。
---

## IDX-FIX — 索引重复/卡顿与缓存路径（2026-12-12 用户指令）

**MUST**

1. **IDX-DUP 数据去重**：索引发现成员按归档内路径去重；进度回调只追加新成员，重复的 `last_entry_path`（同一大成员被分块读取时反复上报）不得重复写入。同一 host 的索引任务只允许启动一个后台线程。
2. **IDX-DUP 部分列表替换**：索引中的部分成员列表每次刷新必须整体替换（不得追加）；索引完成时清空部分列表并以完整索引重载。
3. **IDX-DUP 回调节流**：进度原子量（percent/members）更新节流到约 100ms 一次；首个成员可立即更新，其余成员数随节流更新。UI 依据成员数变化重载的具体列表，重载频率同样不超过约 10Hz。回调内只写任务状态，不做渲染、解析、同步 IO 或 stat。
4. **IDX-DUP 线程模型**：索引全程在后台线程；UI 线程只读取任务快照并在成员数变化时重载，不得每帧重载；索引期间 UI 保持可响应。
5. **IDX-CACHE-PATH 路径唯一入口**：缓存根路径统一由单一解析函数决定——`XDG_CACHE_HOME` 非空用其值，否则回退 `$HOME/.cache`；两者都不可用时返回可读错误，禁止静默退化为相对路径。写入、读取、角标探测与 `:archive-index clear` 必须共用该函数。
6. **IDX-CACHE-PATH clear 可用**：`:archive-index` 的子命令必须取 `cmd_head` 之后的第一个 token（status / cancel / clear），`cancel` 的路径再取下一个 token，不得跳过；`clear` 在归档视图（含光标位于 `..` 行）可执行，清空缓存目录下的 `rvifm/archive-index/`，并反馈「已清理 N 个索引文件」。

**SIMPLIFIED**：不引入新 crate；不改变缓存文件格式、键算法与索引后端；不做线程模型重构（现有后台线程 + 原子快照保留），只加任务启动去重与节流。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §200 验证。

---

## ARCHIVE-REFACTOR — 统一归档索引与归档契约（2026-12-12 用户指令）

行为细节（打开流程、缓存/LRU、等待逻辑、状态列、格式边界）以 [ARCHIVE-CONTRACT.md](ARCHIVE-CONTRACT.md) 为准，本节只列边界。

**MUST**

1. **一次遍历**：gz/xz/zst/deb 的归档索引必须在一次解码遍历中同时产出成员列表与检查点（iluvatar `build_index_with_strategy`）；禁止先列成员再建检查点的两遍实现。tar.bz2 只产出成员列表，不构建检查点。
2. **部分列表按目录树**：索引构建期间 `list(dir)` 只返回 `dir` 的直接子项，子目录由路径前缀合成；根路径不得平铺全部成员。完成后整体替换为完整列表。
3. **单任务与串行队列**：同一归档同一时间只允许一个索引任务；多个归档的索引任务进入全局队列串行构建，不并发堆积。
4. **缓存上限与 LRU**：`.idx` 总占用超过上限（默认 500MB）时按最近使用时间（文件 mtime）删除最旧索引，禁止无限增长。
5. **取消语义**：`:archive-index cancel` / Esc 取消当前读取操作可终止构建；已产出的部分缓存保留，下次可续建或重建（依 iluvatar 能力）。
6. **bz2 异步**：tar.bz2 按 l/Enter 立即进入 VFS，后台线程扫描成员并显示进度（成员数），UI 可滚动/可 h；只建成员列表，读取成员走顺序解压；第二次进入命中缓存。
7. **rar VFS**：`.rar` 按 l/Enter 默认进入只读 VFS（读成员头），成员按目录树导航；solid RAR 读取成员时提示可能较慢；不再显示「解压后浏览」。
8. **状态列**：列表行使用固定两字符状态列——左字符索引状态（`○`/`…`/`✓`/`!`，不需要索引的格式为空格），右字符 git 状态（`M`/`A`/`?`/`!` 等，无状态为空格）；列宽固定、所有条目对齐，位置在名称与大小列之间。
9. **成员操作统一等待**：yyp/w/l/enter 读取归档成员前必须经共享 `ensure_index_then(action)`：已完成直接执行；构建中提示「正在准备索引，完成后自动执行」并等待；未开始则触发构建后执行。Esc 取消当前读取操作但索引继续。
10. **契约文档**：`docs/ARCHIVE-CONTRACT.md` 收敛打开流程、索引/缓存/LRU、成员操作、状态列、格式边界；AGENTS 导航与 SPEC 引用该契约，不重复细节。

**SIMPLIFIED**：不引入新 crate；不改变现有 `.idx` 格式与缓存键；不实现 bz2 检查点；rar 检查点构建默认关闭（solid 仅提示）。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §201 验证。

---

## BZ2-IDX — bz2 成员索引持久化与 block spike（2026-12-13 用户指令）

**MUST**

1. **v1 成员索引持久化**：tar.bz2 首次扫描的成员表（路径/大小/mtime/是否目录/未压缩流偏移）写入 `.bz2list`（magic + version + 成员表）；键 = sha256(path+size+mtime)，路径沿用 `XDG_CACHE_HOME/rvifm/archive-index/`（HOME 回退），临时文件+rename，损坏/版本不符删除重建，计入 500MB LRU。构建仍走一次遍历；成员读取仍顺序解压，不构建检查点。
2. **v2 block 索引**：spike（`docs/RESEARCH-BZ2-BLOCK-INDEX.md`）确认后已落地——vendor bzip2-rs fork 在一次解压遍历中记录每个 block 的压缩位跨度与未压缩跨度，写入 `.bz2blocks`（与 `.bz2list` 同键、临时文件+rename、损坏删除、计入 LRU）。成员读取优先从最近 block 恢复解码；恢复失败回退顺序解压。不重写 Huffman/BWT/MTF 算法；只给 Decoder/DecoderReader 增加旁路记录与 `new_at` 恢复入口。
3. **v3 并行 block 解码**：用户 2026-12-13 批准后已实现（方案 A）——bit 级 magic 边界预扫描定位所有 block 起点，每个 block 一个 `bzip2_rs::Decoder::new_at` 解码器，rayon 并发解码后按块序归并；产出与顺序解码逐字段一致的 `BlockSpan`（同一套边界）、完整解压字节与 BZhN 等级。接入 `TarFs::scan_bz2_with_progress`（VFS 首扫路径）优先走并行；任何失败（含上游 `huffman bitstream truncated`）、非 bz2/截断输入、内存护栏超限（压缩 >512MB 或解压 >512MB）都回退原顺序路径，不破坏 `.bz2list`/`.bz2blocks`/`read_block` 回退语义。不改 fork 解码器状态机（PATCHES.md 无需新增条目）；仅新增 `rayon` 正式依赖（MIT/Apache，理由见 NOTES）。「块恢复 == 顺序解压」回归必须继续通过。

**SIMPLIFIED**：bz2 不接入 iluvatar；fork 保留原包名/许可证与 PATCHES.md，不依赖 C bzip2；并行首扫的 rayon 是唯一新增正式依赖（MIT/Apache，无 C binding）；为控制内存，超限归档回退顺序路径而非分块落盘；bzip2-rs 0.1.2 对“压缩块略大于 max_blocksize 的不可压缩流”有上游限制，回退顺序解压。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §202/§203/§205 验证。

---

## PERF-PREVIEW — 预览生成与取消（2026-12-14 用户实测；见 VIEW-CONTRACT §4.2 / ARCHIVE-CONTRACT §8）

**MUST**

1. **延时预览**：预览开启态下滚动/光标移动停止 **100ms** 后触发生成（复用 `[ui] preview_debounce_ms` 默认值），窗口内移动重置计时；不生成中间态预览。
2. **渲染线程禁同步生成**：归档/Office/PDF/markdown 的重型生成只允许在后台 worker；渲染缓存 miss 时显示占位或元数据，禁止在渲染闭包内解码、列成员、做 PDF 文本提取或 PDF 视觉页栅格化。**就绪判定（`target_preview_ready`）一律只查缓存，不得同步渲染/解析/调外部进程**（PP-8：S1 目录滚动落到 PDF 时原同步 `cached_visual_page_png` 阻塞 5.7s，属 bug）。S2 预览获焦的 PDF 视觉页 miss 栅格化同样走后台 worker（PP-8-S2，2026-12-16 用户裁决「只做后台化」），原遗留例外取消——渲染线程不再同步调用 `cached_visual_page_png`；不引入大文件护栏。
3. **索引/元数据分流**：流式压缩归档有 `.idx`/`.bz2list` → worker **直接读取索引成员数据**生成成员列表，禁止再解码原始归档（PERF-DEB-FIX 写死）；无索引 → 仅元数据，不解码。zip/tar/7z/iso/rar 沿用既有链路。
4. **协作式取消**：光标/目标变更置取消标志，worker 在阶段边界与成员收集循环检查点退出；不得强制 kill 线程；活跃 worker ≤2；过期结果仍由代次检查丢弃。
5. **停留触发索引**：预览开启态光标停留同一可索引归档 **1.5 秒（1500ms）** 自动入队既有全局串行索引队列；已缓存/已入队/已失败不重复入队，失败重试仍走显式 `:archive-index retry`；索引期间滚动与预览不阻塞，完成后预览自动刷新。
6. **不改变既有索引机制**：缓存键/格式/LRU/状态列/失败语义均按 ARCHIVE-CONTRACT §1–§7；不新增状态栏模式名（STATUSLINE-CONTRACT 不变）。

**SIMPLIFIED**：不引入新 crate；复用 `PreviewRenderer`、既有 `preview_debounce_ms`、`PreviewSlot`、索引任务队列与主循环轮询；不重构 worker 管理模型，协作取消用共享代次 + 检查点最小适配。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE PERF-PREVIEW 条目验证。

---

## PVIEW — w 预览契约蒸馏与元数据面板（2026-12-16 用户指令；千问分享链接蒸馏）

**来源与权威性**：用户提供千问分享链接（会话标题「rvifm预览契约评估与完善」，2026-12-16）。该会话是外部 AI 在**联网检索未命中 rvifm 仓库文档**前提下，基于假设生成的草稿，**不是事实源**。按 M127 先例「契约以仓库现版为准，不整体替换为链接草稿版」处理：只蒸馏**用户原始四条原则**与**用户最终确认的元数据面板设计**，丢弃 AI 自造的配置项名、状态机图与未拍板的开放问题。冲突以 VIEW-CONTRACT / ARCHIVE-CONTRACT / SPEC 既有条款为准；无法自行裁决的分歧写 NOTES。

**MUST**

1. **四条原则的落地口径（现状核对，不重复实现）**：
   - ① `w` 首次开启 = 显式意图，立即进入查看器（即时通道），不等 `[ui] preview_debounce_ms`、不阻塞列表渲染；现有 `Tab::toggle_view` + `activate_viewer` 行为保持。
   - ② 查看器内导航键进入新文件 = 延时预览（100ms 防抖），窗口内再次移动重置计时；防抖期间只显示**元数据面板**（不生成预览重活、不闪空白）；已提交的 worker 只丢弃回写、不强制取消（VIEW-CONTRACT §4.2 既有协作取消语义不变）。
   - ③ 文本保持现状：S1 预览只读取开头 `max_lines` 行（`read_text_preview`），大文件走 `viewport` 虚拟视口（`virtual_text_threshold`），S2 浏览区可翻页查看全部——**本批次不改文本读取与翻页实现**。
   - ④ 压缩文件：归档 VFS 打开无体积阈值（既有），支持递归进入子目录（既有）；**归档 VFS 内不启动预览**（`w` 与成员 hover 临时副本均禁用），避免嵌套解压流与状态机嵌套，给可读提示；归档文件本身的 `w` 成员列表预览（ARCHIVE-CONTRACT §8）保持不变。
2. **元数据面板（新增 FEAT）**：防抖/加载等待期间，预览区显示元数据面板替代两行「加载中」文案。三段布局：头部 basename + `[FILE]`/`[DIR]` 徽标（1 行，不换行）；路径区显示**完整路径**、按 `/` 分隔符贪心折行、最多 4 行、顶部锚定向下生长、续行不缩进；字段区 Size / Modified / Permissions / Owner / MIME；尾部类型摘要占位 `▸ …`。**METADATA 态只做 `stat`，不读文件内容**——行数/图片尺寸等需探测的信息留到 LOADING 态回填。
3. **配色与截断**：键名暗灰、数值白色、大小青色、时间黄色、可执行权限绿色、目录徽标蓝色粗体、路径目录段暗灰而末段白色、分隔线用 `─`；半屏下超长 basename 中间省略（头尾 3:2）、字段单行截断不换行；按显示宽度（`unicode-width`，已是既有依赖）计算，中文按宽 2 处理。
4. **零新增依赖**：复用 ratatui 与既有 `unicode-width`；不新增 crate；不引入内容探测（不增加 IO）；不新增状态栏模式名（STATUSLINE-CONTRACT 不变）。
5. **职责边界**：METADATA 态的按键上下文与 S1 一致——导航键仍作用于文件列表，只有 `Tab` 进 S2 后翻页键才作用于浏览区；本批次不改 VIEW-CONTRACT §3 的 S1/S2 键位矩阵。
6. **门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §208 验证；元数据面板的真实终端配色/折行视觉为人工 deferred，不虚报。

**SIMPLIFIED**：Owner 字段无跨平台 API，统一显示 `—`（不伪造当前用户名）；权限复用既有 `tab::perm_string`（Unix 三位八进制 / Windows `ro`/`rw`），大小复用 `tab::format_size`；时间由 Unix 秒纯算术换算到 `YYYY-MM-DD`，无新依赖、无 TZ 依赖；面板颜色按确认的设计直接取 ratatui 语义色，主题细粒度映射留后续。

**OUT_OF_SCOPE**：不替换 VIEW-CONTRACT 现版状态矩阵（沿用 M127 裁决）；不实现 AI 草稿中的 `nav_debounce_ms` 等自造配置项；不做 VFS 内单文件透明解压预览的替代方案（直接禁用嵌套预览）；不改文本虚拟渲染与 S2 翻页；不改归档索引机制与体积护栏（64MB 成员读取护栏保留，仅针对大成员分配，不是归档打开阈值）；不做 AI 草稿提议的「段缓存 LRU」（文本保持现状）。

---

## PDF-LIMIT — 大 PDF 仅第一页预览 + 焦点返回重绘（2026-12-16 用户实测反馈）

**来源**：用户反馈三组问题：① PDF 文件太大响应慢、TUI 性能差，期望增加大小限制，超限仅渲染第一页、不支持翻页看全部；② bug——查看 PDF 时切换 tmux 焦点窗口返回 rvifm 未保持正常渲染；③ bug——`Tab` 进入 PDF 查看区后无法用 `Tab`/`Esc` 退回列表栏。

**MUST**

1. **大 PDF 阈值**：`pdf.rs` 定义固定阈值 **64MiB**（`PDF_PREVIEW_MAX_BYTES = 64 * 1024 * 1024`，与 `pdf-visual` feature 的 `MAX_INPUT_BYTES` 对齐，不引入配置项）。文件大小 **≥** 阈值即「大 PDF」；判定只读 `metadata().len()`，不读内容。
2. **仅第一页**：大 PDF 的 S2 视觉页预览强制 `page = 0`——`refresh_pdf_page_async` 忽略 `viewer.page` 只请求第 0 页；渲染分支同样钳制到第 0 页；`[`/`]` 翻页对大 PDF 不生效并给可读提示「PDF 超过 64MiB，仅预览第一页（不支持翻页）」。进入查看区时若 `viewer.page > 0` 重置为 0。小 PDF 行为不变（仍可翻页）。
3. **后台化保持**：大 PDF 的首页栅格化仍走 PP-8-S2 后台 worker（不阻塞 UI）；阈值只限制页数与翻页，不改变 worker/取消/`PreviewSlot` 语义。
4. **焦点返回重绘（FIX，2026-12-17 FLICKER-1 修正）**：`FocusGained` 事件置强制重绘标志；全量重绘**禁止物理清屏**（不得调用 `terminal.clear()` / 发 `CSI 2J`），改为重置后备缓冲（`terminal.swap_buffers()`）后下一帧原地重写全部内容单元格（无空白帧、无 DSR 往返）——`FocusGained` 与周期兜底共用此机制，避免 1Hz 清屏闪烁。周期兜底仅当在 tmux 且 `focus-events` **未确认开启**时按 **1 秒**周期执行（启动后台只读探测 `tmux show-options -gqv focus-events` 缓存；确认 `on` 则不做周期重绘，仅靠焦点事件）；`pdf_page_pending` 纳入 `has_pending_background_work`，避免后台 PDF 页结果到达后因 idle skip 不重画。
5. **S2 退出健壮化（FIX）**：查看区（S2）内 `Tab` 直接清 `preview_focus` 回列表、`Esc` 关闭查看区并清 `view_mode`/`viewer`/`preview_focus`，统一 `input.switch_mode_map(None)`；不依赖 keymap 映射或 `PreviewNav` 返回路径。行号输入态（`:N`）的 `Esc` 取消行为不变。
6. **职责边界**：阈值/页数规则写 VIEW-CONTRACT §4.2 与 §3.3；焦点重绘与 S2 退出写 VIEW-CONTRACT §7/§3.3；不改 ARCHIVE-CONTRACT / STATUSLINE-CONTRACT 模式名；不引入新 crate、不新增配置项。

**SIMPLIFIED**：阈值固定不配置；周期兜底重绘为 1 秒一次且仅限 tmux 且焦点事件未确认开启（原地全量重绘、不物理清屏，非 tmux 或 `focus-events on` 维持零周期空转）；S2 退出用显式前置分支而非修改 `PreviewNav` 的通用映射。

**OUT_OF_SCOPE**：不优化 pdf-inspector 文本探测本身（保持 PP-8-S2 现有后台路径）；不实现大 PDF 的分页流式栅格化；不改 tmux 配置或要求 `passthrough`；不改 PDF 缓存格式与PAGE_CACHE 淘汰策略。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §209 验证；真实 tmux 焦点切换与真实大 PDF 视觉为人工 deferred，不虚报。

---

## PREVIEW-FIX — PDF 预览启动/性能、后台结果重画、S2 标签切换与滚动积压（2026-12-17 用户实测反馈）

**来源**：用户反馈五组问题：① 全量重绘卡顿/闪烁（FLICKER-1 已修物理清屏，本批处理 PDF 视觉每帧重解码重编码）；② `w` 开启无文本 PDF 预览不立即渲染；③ `3gt` 切标签失败；④ tmux 切回后 PDF 内容丢失；⑤ 按住 `j` 松手后仍持续滚动；并询问无文本 PDF 能否将首页转图片预览。复现与根因见 `NOTES.md`（PREVIEW-FIX 节）、行为矩阵见 VIEW-CONTRACT §3.3/§4.2/§6/§7。

**MUST**

1. **S1 PDF 视觉启动与渲染**：`w`/`:view` 首次开启后**在 S1**（焦点仍在列表）即启动当前 PDF 视觉页的后台 `pdf_page` 栅格化，不等 `Tab` 进 S2、不等防抖；后台结果到达后 S1 直接渲染视觉页（默认 `pdf_image_pages=1` 下无文本/图片型 PDF 首页可图像预览，`pdftoppm`/`mutool` 回退链不变）。S1 导航改目标仍保留 **100ms** 防抖口径，窗口内移动不生成中间页；S0 门控（PREVIEW-GATE）不变——未按 `w` 不执行任何 preview 操作。
2. **PDF 视觉渲染去同步**：渲染线程禁止每帧同步解码 PNG / 缩放 / 协议编码（原 `ImageEngine::render_file` 每帧 `decode` + `new_protocol`）。PNG 解码与预缩放放后台线程，协议编码走线程化协议缓存（`ThreadProtocol`，缓存键覆盖 path/page/area/协议与字体尺寸）；稳态帧耗时 <100ms，无秒级帧（原实测 ~1.7s/帧）；失败/超时仍回退文本或元数据占位，不 panic。全量重绘（焦点返回/周期兜底）复用同一缓存协议，不重新解码 PNG。
3. **后台结果到达必画**：run loop 在绘制前收割预览/PDF 视觉页/图片 resize 等后台结果，或据此置 dirty/force 重绘；`idle skip` 不得吞掉后台结果帧。`has_pending_background_work` 覆盖全部预览结果通道（special/md/image/pdf_page/viewer 及线程化协议 resize 结果），不能用恒 false 的占位判断。
4. **按住 `j` 松手不积压**：PDF 视觉稳态下连续按键无秒级帧阻塞；连续 20 个 `j` 在合理时间内全部处理，松手后不残留后继续滚动（事件队列不积压）。实测口径以 pty 日志/光标变化验证。
5. **S2 标签切换**：S2 预览焦点下 `gt`/`gT`/`Ngt`/`N gT`/`gn`/`gc` 按全局标签语义生效，计数与列表一致（`3gt` 切第 3 个 tab，越界钳制末 tab）；数字计数与 `g` 前缀先于 `PreviewNav` 识别；切换后键位表跟随新 tab 的预览焦点/列表状态（新 tab 预览焦点保持 `view`，否则 Normal）。
6. **焦点返回恢复**：沿用 FLICKER-1 原地全量重绘（禁止 `terminal.clear()` / `CSI 2J` / DSR 往返）；`FocusGained` 或 tmux 周期兜底重写后 PDF 视觉内容经缓存协议恢复；真实 tmux 视觉人工 deferred，不虚报。
7. **约束**：不引入新 crate、不新增配置项、不修改 tmux 配置；不改 PDF 缓存格式与 PAGE_CACHE 淘汰策略；不改 ARCHIVE-CONTRACT / STATUSLINE-CONTRACT 模式名；不实现内嵌视频、不改 PDF 文本提取器。

**SIMPLIFIED**：复用既有 `PreviewSlot`、`preview_cancel`、`preview_tx/rx`、`ThreadProtocol` 与 `ThreadPreview` 思路；PDF 视觉缓存键/文件名保持既有 PAGE_CACHE，去同步只改渲染线程到后台解码/编码路径；S2 标签键复用既有 keymap 动作与 `goto_tab`/`next_tab`/`prev_tab`/`new_tab_here`/`close_tab`，不新造状态机。

**OUT_OF_SCOPE**：不引入 PDF 引擎/外部新依赖、不改 `pdf-visual` feature 边界、不做 PDF 分页流式栅格化、不保证 PDF 零配置视觉预览（仍需 `pdftoppm`/`mutool` 或 `pdf-visual`）、不改 tmux 配置、不自动发版。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §210（PF-1~PF-7）验证；真实 tmux 视觉人工 deferred。

---

## SCROLL-FIX — 目录滚动卡顿、松手积压与预览空闲重绘（2026-12-17 用户实测反馈）

**来源**：用户实测 `RVIFM_PERF_LOG=/tmp/rvifm.log rvifm`——① 不开启预览按住 `j` 滚动较之前变慢且松手后继续滚动；② `w` 开启预览后按住 `j` 更慢且松手后仍滚动。日志与确定性复现见 `NOTES.md`（SCROLL-FIX 节）。

**MUST**

1. **目录渲染热路径 O(1) 索引状态探测**：列表状态列（`badge_for`）、预览分流就绪判定（`index_ready`）与浏览预热（`preindex_entries`）只允许做 O(1) 的缓存文件存在性/头 magic 检查；禁止在渲染线程或每帧路径上整文件读取/反序列化 `.idx`（大索引 68MB 级时单帧可达 ~200ms）。状态列语义（`○`/`…`/`✓`/`!`）与 ARCHIVE-CONTRACT §4/§7/§8 不变；真实打开/预览解析索引仍走既有 `read_cached` 完整校验。
2. **special 预览与通用 Viewer worker 互不取消**：Office/归档等由 `special_preview` 后台 worker 负责的目标，`refresh_viewer_async` 不得为其投递通用文本 Viewer 载荷、不得递增共享 `preview_generation`、不得残留 `viewer_pending`；`special_pending` 在结果到达/目标变更时必须收敛清空，禁止空闲后反复 spawn 或 `has_pending_background_work` 永真。
3. **空闲不因静态状态栏消息持续重绘**：`idle skip` 以状态栏消息是否较上一已绘制帧发生变化（或仍有后台工作/归档索引 spinner 动画）为条件，不因静态 `msg` 常驻而无限循环绘制；按键触发的新消息仍必须立即绘制，MSG-TTL 的 3 秒到期清空恰产生一次重绘后立即恢复 `idle skip`。
4. **滚动输入不积压**：无预览与 `w` 预览两种场景下，常规目录滚动帧耗时不再被状态列索引解析拖到百毫秒级；连续按键松手后无残余按键积压导致光标继续移动；自动验证以 `RVIFM_PERF_LOG` / pty 光标变化为准。
5. **约束**：不引入新 crate、不新增配置项、不改 tmux 配置、不改归档缓存格式与状态列契约语义、不自动发版；不顺手重构无关预览加载路径。

**SIMPLIFIED**：头 magic 探测只校验 iluvatar 索引前缀（`STRIDX\0`）与文件可读；损坏缓存仍由真正打开时的 `read_cached` 校验并删除重建；`msg` 变化追踪与 MSG-TTL 过期在主循环内以轻量 `Instant` 比较完成，不引入定时器框架。

**OUT_OF_SCOPE**：不改归档索引构建/LRU/失败语义；不改 PDF 视觉页渲染路径；不优化 ratatui diff/终端输出；不做按键队列合并丢弃（修复帧耗时后自然不积压）。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §211（SF-1~SF-4）验证；真实终端肉眼复测为人工 deferred，不虚报。

---

## FRE-INTEG — frecency 集成安装与 shell/Neovim 对齐（2026-12-17 用户反馈）

**来源**：用户运行 `integrate/install.sh` 后发现 fish 未安装/无提示、Neovim 仅打印手动 dofile 提示；要求参考 `/home/dlt/Source/frecency` 并核对 FRE 批次，同时明确**不对齐 `J`/`jc`/`je`**。

**MUST**

1. **安装脚本自动检测与幂等注册**：无参数运行 `integrate/install.sh` 时自动检测已安装 shell（bash/fish/zsh）并注册 marked 幂等行到对应 rc；fish 已安装（`command -v fish`）时注册 `rvifm init fish | source` 并输出明确状态（已注册/已存在/未安装跳过）；`~/.config/nvim/init.lua` 存在时安装 Lua 副本到 `~/.config/nvim/rvifm-frecency.lua` 并自动追加 marked `dofile` 行到 `init.lua`；已有标记/已引用该文件则跳过；检测到旧 frecency 集成标记则报告冲突并跳过该目标；`--dry-run` 只预览不写入；`--unregister` 移除标记块、`--uninstall` 额外删 Lua 副本。
2. **shell 函数对齐（不含 J/jc/je）**：`j` 支持空参→`$HOME`、`j -`→上一目录、已存在目录直接进入、否则最优目录匹配并 cd（无匹配 stderr 报错退出 1，使用 builtin/command cd）；`ji`/`o` 交互选择结果必须真正 cd 目录或输出文件绝对路径（依赖 `rvifm list --interactive` 的 stdout 捕获）；Ctrl-T 使用 `rvifm list --topic dir --interactive` 且可用；fish 参数用 `$argv`（禁止 fish 不支持的 `$*`）；不输出 `J`/`jc`/`je` 函数。
3. **`rvifm list --interactive`**：stdout 非 TTY 时仍强制交互选择器，UI 渲染到 `/dev/tty`、选中路径写 stdout（命令替换可捕获）；stdout 为 TTY 保持既有行为；无 TTY 返回可读错误。
4. **Neovim 路径与去重**：保存 `BufReadPre` 输入路径；相对路径在 cwd/`$PWD` 同 inode 时保留 `$PWD` 符号链接形式；跳过空路径/目录/非空 buftype/URI；打开已有文件前用只读 `rvifm recent --topic file --within 5 <path>` 判断最近 5 秒精确路径事件，命中则跳过 record；`BufNewFile` 直接 record；jobstart 失败静默。
5. **`rvifm recent`**：`--topic <dir|file|cmd> --within <N> <path>` 纯只读查 redb events（含降级 `events.pending` 语义保持既有读取路径）；最近 N 秒存在同 topic/path 事件退出 0，否则 1；不推进 tick、不写库。
6. **约束**：不新增 crate/配置项；不改变 `record` 唯一写入入口与 `pick`/`list`/`recent` 只读红线；不自动发版。

**SIMPLIFIED**：安装脚本以 bash 编写，标记块最小化；Neovim 安装副本+marker dofile；交互选择器复用既有 `pick_interactive` 逻辑，仅增加 `/dev/tty` 输出分支。

**OUT_OF_SCOPE**：不实现 `J`/`jc`/`je` shell 函数（用户裁决）；不实现原项目 vifm 脚本集成（rvifm TUI 内置）；不迁移旧 SQLite 历史；不实现 shell 端 remove/undo。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE FRE-INTEG 验证。


---

## IMGUX — 图片/PDF 交互增强：TIFF、统一翻页、图片序列、缓存预取与外部打开（2026-12-18 用户指令；见 VIEW-CONTRACT §3.3/§3.5/§4.2/§5/§6、NOTES「IMGUX 决策」）

**来源**：用户在 PERF-IMG-LOAD 后确认「可以增加一些功能交互了」，并裁决：A 图片序列/缩略图排序使用 S1 列表排序；B「列表视图」指缩略图网格；C 缓存仅在当前预览图片且停止时延时启用（快速滚动不缓存），翻页键需统一（评估 `,`/`.` 与 `n/N`）；内建缩放/平移暂不做。

**MUST**

1. **TIFF 与多页图片**：`.tif` / `.tiff` 纳入图片判定（`PreviewKind::Image`、S2 图片序列、`:thumbs` 网格）；支持多页 TIFF 与动态 GIF/WebP 的逐帧预览，首帧默认显示、不自动播放；单页/静态图行为不变。多页总帧数由后台探测，渲染线程只读缓存。
2. **统一翻页键（仅 S2 预览焦点）**：PDF 与多页图片统一使用 `J` / `.` / `]` 下一页（帧）、`K` / `,` / `[` 上一页（帧）；`[` / `]` 保留为 PDF 既有别名。`N` + 翻页键跳到第 N 页（帧）（1-based，按已知总数钳制；未知总数时由后台探测完成后生效）。`n` / `N` 在 S2 仍是搜索匹配跳转，**不得**用作翻页。大 PDF（≥64MiB）仍只第一页，任何翻页键给既有提示；单页图片给可读提示「单页图片，没有其它页」。翻页键不改变文件列表光标。
3. **S2 图片序列导航**：焦点在预览区且当前目标是图片（本地物理目录）时：`j`/`Down`/`l`/`Right` 下一张、`k`/`Up`/`h`/`Left` 上一张、`N` + `j/k` 移动 N 张、`gg` 第一张、`G` 最后一张；序列 = S1 焦点栏当前列表条目按同一排序/过滤结果筛出图片，边界钳制并给可读提示；切换同步列表光标与 `viewer.path`，重置页/帧为 0；文本/Markdown 预览的 `j/k/gg/G` 滚动语义不变。
4. **Enter 进缩略图网格**：S2 图片预览下 `Enter` 进入 S4 缩略图网格并定位当前图（焦点回列表、键位表回 Normal）；S4 网格路径同源 S1 排序/过滤后的图片序列，`Enter` 打开焦点图回 S1 并同步列表光标与 `viewer.path`；`:thumbs` 进入同样使用 S1 排序并尽量定位当前图片；`Esc` 退出网格。
5. **延时缓存与相邻预取**：解码后的图片 LRU 缓存（容量 4，键 `(path, page)`）；**仅在当前预览目标已稳定（防抖通过）且当前图片已解码后**才预取序列相邻图（每次至多一个预取任务，遵守 `PreviewSlot` 限流，目标变更时旧代次结果丢弃）；快速滚动/防抖窗口/非预览态不触发任何缓存预热；相邻预取不阻塞交互、不因预取结果强制重绘。
6. **外部查看器入口**：S2 图片/PDF 预览下 `O` 用既有 `[open]`/`[opener]` 分层与系统 opener 链路打开当前预览文件（记录 `record_file_open` 与 open_post/open_failed 钩子；不新增必需依赖）；`O` 在列表 Normal 仍是实时查找，S2 上下文隔离。
7. **状态栏指示**：S2 图片显示 `图片 i/N`（当前图在 S1 图片序列中的位置/总数）；多页图片与 PDF 视觉页显示 `页 p/N`（页/帧索引，1-based，总数由后台探测缓存）；模式名与右段 N/M 布局语义不变。
8. **约束**：不新增配置项；不实现内建缩放/平移；不改文本/Markdown 预览与现有键位语义；不自动发版；不引入与图片/PDF 无关的新 crate（TIFF/多页复用已解析到依赖树的 `image`/`tiff` 能力）。

**SIMPLIFIED**：GIF/WebP 动画按帧静态翻页而非自动播放；多页 TIFF/GIF/WebP 通过后台 worker 逐帧解码；历史/归档/远端/搜索结果不提供 S2 图片序列（仅本地物理目录）；缩略图网格继续使用既有解码/编码同源路径与缓存容量。

**OUT_OF_SCOPE**：内建图片缩放/平移；图片旋转/裁剪/编辑；PDF 文本层内搜索增强或分页流式栅格；大 PDF（≥64MiB）翻页；自动幻灯片播放；新增图片格式（除 TIFF 已登记）；内建外部图形程序依赖。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §219（IMGUX-1..5）验证；真实终端视觉/交互手感人工项 deferred。


---

## IMGUX-FIX — 图片解码/预取竞态与缩略图网格视觉/滚动修正（2026-12-18 用户实测反馈；见 VIEW-CONTRACT §3.5/§4.2、NOTES「IMGUX-FIX」）

**来源**：用户实测：① `01.webp`（静态 VP8L WebP）按 `w` 提示「图片解码失败，稍后重试…」，但缩略图网格可正常显示；② `diff.png` 按 `w` 偶发空白、缩略图正常；③ 缩略图网格应去掉图片边框，文件名显示在缩略图下方，像常见文件管理器表格视图；`/home/dlt/Downloads/test` 网格最后一个文件缩略图偏小，应统一尺寸并在显示不下时向下滚动；④ 偶有图片长时间不加载，上下切换后恢复，怀疑缓存/预取异常。复现与根因见 NOTES。

**MUST**

1. **静态 WebP 与动画帧分流**：`.webp` 在页面/帧探测为 1 页时必须按静态图路径解码（image crate `ImageReader`，支持 VP8/VP8L），仅在动画解码成功时使用 animation decoder；禁止对静态 WebP 使用 animation decoder 导致「WebP 帧超出范围」误报。缩略图与全屏预览必须同源解码能力。
2. **缓存/预取竞态修复**：图片结果清理 `image_pending` 前必须先校验 `image_generation`，旧代次结果不得清除新主任务的 pending；接受当前代次且用于主预览的结果即使 `was_pending=false` 也必须置 dirty/重绘（`idle skip` 不得吞掉结果帧）；当主目标正好命中在途预取 key 时直接提升为待取主任务而非重复解码；纯相邻预取结果不强制重绘、失败保持冷却。
3. **缩略图网格无边框与文件名下方**：`render_grid` 不绘制单元格边框/标题边框；每个单元格上方为缩略图区域、最下方 1 行为文件名（居中/宽度预算内截断）；焦点用文件名行反显/加粗表示，不再画框。
4. **统一格尺寸与滚动**：所有完整可见单元格固定同宽同高（按 `area` 能容纳的整列/整行数 floor 计算，不再用尾部裁剪出更小格）；焦点超出可视行时垂直滚动保持焦点行可见（网格内部维护 scroll_row，标题/消息可体现当前项）；显示不下时可通过 `j/k` 等焦点移动向下滚动（图片协议本身由 TUI 每次渲染当前可见格，不依赖终端原生滚动）。
5. **约束**：不新增配置项/新 crate；不改变图片预览尺寸契约（小图不放大居中、大图缩小适配视口，仅网格缩略图统一单元格）；不改变 S4 既有键位语义（`j/k/h/l/方向/Enter/Esc/:thumbs`）；不自动发版。

**SIMPLIFIED**：网格缩略图仍走既有 `decode_for_preview(THUMB_MAX_SIDE=192)` + `ImageEngine::render_dynamic` 同源路径与容量 64 缓存；滚动仅按焦点行最小滚动，不引入滚动条/PageUp/PageDown 新键。

**OUT_OF_SCOPE**：网格内图片缩放/平移/旋转；鼠标滚轮网格滚动（后续另立）；后台异步生成缩略图（本批只修竞态与布局）；非本地目录缩略图。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §220（IF-1..IF-4）验证；真实终端观感人工 deferred。


---

## IMGUX-FIX2 — Sixel 超长载荷回退、缩略图紧凑布局与异步加载过渡（2026-12-18 用户复测反馈；见 VIEW-CONTRACT §3.5/§4/§4.2、NOTES「IMGUX-FIX2」）

**来源**：用户复测：① `diff.png`（与 `D8102D658C6555C857EFCBE7EA3CC1E7.jpg` 同类）按 `w` 仍空白；② 缩略图与文件名间隙、行列间隔太大；③ S2 图片按 `Enter` 进网格有等待，要求增加盲文加载动画并提示「加载中」过渡；④ 要求把本会话需要但未整理到契约的内容整理到契约文档。根因见 NOTES。

**MUST**

1. **Sixel 载荷上限回退 halfblocks（FIX）**：Sixel 协议后台编码结果若载荷长度超过安全阈值（`900_000` 字节，低于 tmux 3.4 `INPUT_BUF_LIMIT=1048576`，避免整条 DCS 被复用器丢弃导致空白），则对当前图片放弃该 Sixel 结果并以既有 halfblocks 协议（相同物理 cell 尺度、相同预览矩形）重新编码渲染；其他协议（Halfblocks/Kitty/Iterm2）不触发；回退仅针对当前图片，不改变全局协议探测结果；不增加终端硬编码分支（阈值对所有终端一致）。
2. **缩略图紧凑布局**：网格单元格缩窄为 14 列 × 10 行（上方 9 行缩略图、下方 1 行文件名），间距保持 1；缩略图解码上限提高到 512px 并支持在网格单元格内等比放大填充（`Resize::Scale`/允许放大的居中可缩放 fit；普通大图预览仍保持小图不放大契约不变）；减少缩略图与文件名、相邻行列间的空白，同时保持所有完整格等宽等高。
3. **缩略图异步加载与盲文过渡**：进入 S4 网格（含 S2 `Enter` / `:thumbs`）后不在渲染线程同步解码缩略图；可见格未命中缓存时显示盲文 spinner + `加载中…` 占位（`[ui] animations=false` 或 `NO_COLOR` 时静态 `[⋯] 加载中…`），后台按 `PreviewSlot` 限流解码可见格，结果经既有预览结果通道收割进 `thumb_cache` 并触发重绘；加载中/结果到达不得被 `idle skip` 吞掉；离开网格/重新进入时取消旧代次结果，不得泄漏到新网格。缓存命中即直接渲染；失败图缓存占位避免重试风暴。
4. **契约同步**：SPEC / VIEW-CONTRACT / GUIDE / help / NOTES / ACCEPTANCE / TASKS / STATE 同步本轮及 IMGUX/IMGUX-FIX 新增行为（TIFF/WebP、统一翻页键、S2 图片序列、Enter 缩略图、外部 `O`、状态栏图片/页指示、延时缓存预取、Sixel 回退、网格无边框/文件名下方/滚动/紧凑间距/异步加载）。
5. **约束**：不新增配置项；不引入新 crate（复用 `ratatui-image`/`ratatui`/既有依赖）；不改文本/Markdown 与图片预览几何契约；不自动发版。

> 注（2026-12-18 IMGUX-FIX3）：本节第 1 条的「超限直接回退 halfblocks」已由 IMGUX-FIX3 改为优先自动等比缩小 Sixel、耗尽次数/最小比例后才最后回退 halfblocks；900_000 字节阈值与其余契约继续有效。

**SIMPLIFIED**：Sixel 载荷阈值固定 900_000 字节；缩略图可见格按当前 `scroll_row` 调度，每轮最多占满 `PreviewSlot` 空闲槽位；网格占位仅显示单行 `⠋ 加载中…`（不新增动画框架）。

**OUT_OF_SCOPE**：不自定义 Sixel 编码器/调色板；不为 tmux 编写特殊协议；不做后台缩略图磁盘缓存/进度条；不改变网格既有键位语义。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §221（IG2-1..IG2-4）验证；真实 foot+tmux 视觉人工 deferred。


---

## MD-CHECKBOX — Markdown 表格任务标记与任务列表一致渲染（2026-12-18 用户反馈；见 VIEW-CONTRACT §4.5、NOTES「MD-CHECKBOX 复现与根因」）

**来源**：用户反馈 `docs/TASKS.md` 预览时任务列表的 `[ ]` / `[x]` 渲染为方框 / 打勾方框，但放入 Markdown 表格单元格的 `[ ]` / `[x]` 仍是普通文本（`[x]` 不显示为打勾）。根因见 NOTES。

**MUST**

1. **任务列表既有行为不变**：`markdown_render = true` 时，GFM 任务列表项 `- [ ]` 显示 `[ ]`，`- [x]` / `- [X]` 显示 `[✓]`（沿用 mdcat `TaskListMarker`）。
2. **表格单元格规范化**：GFM 表格行（表头与表体）单元格内、内联代码之外的独立任务标记 `[x]` / `[X]` 在渲染前规范化为 `[✓]`，使表格内已勾选标记与任务列表一致显示为 `[✓]`；`[ ]` 保持 `[ ]`。只处理真实 GFM 表格行，代码围栏、普通段落、列表项正文不受影响；单元格内联代码 `` `[x]` `` 保持字面量。
3. **实现约束**：不新增 crate、不新增配置项；不改变 Markdown 渲染库（`pulldown-cmark-mdcat` 2.20.2 库模式）与缓存/宽度/搜索/滚动语义；在后台 Markdown worker 调用 mdcat 前完成规范化。

**SIMPLIFIED**：表格检测按 GFM 行语法扫描（表头行 + 分隔行 + 连续含 `|` 表体行，跳过围栏代码块）；不实现其他 Markdown 扩展的复选框语法。

**OUT_OF_SCOPE**：不修改 mdcat 依赖源码/vendor；不改变任务列表 marker 字形（仍为 `[ ]` / `[✓]`）；不新增 Markdown 配置项；不在普通段落中把裸 `[x]` 当任务标记转换。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §222（MDC-1..MDC-3）验证。


---

## IMGUX-FIX3 — Sixel 超长载荷自动缩放与缩略图网格交互修正（2026-12-18 用户复测反馈；见 VIEW-CONTRACT §3.1/§3.5/§4/§4.2、NOTES「IMGUX-FIX3 复现与根因」）

**来源**：用户复测反馈：① 超大 Sixel 直接回退 halfblocks 几乎不可看，不如自动缩小尺寸继续用 Sixel；② 网格焦点图需要外侧阴影/边框高亮（按性能选方案）；③ 网格退出后再次 `w` 仍显示旧网格而非当前文件预览；④ 网格 `j/k/h/l/方向键` 应循环遍历；⑤ 从 S2 Enter 进网格后焦点像回到对侧列表，h/j 触发对侧目录导航而不是网格移动。根因与决策见 NOTES。

**MUST**

1. **Sixel 超长载荷自动缩放（替代 IMGUX-FIX2 的直接 halfblocks 回退）**：Sixel 后台编码结果载荷 > 900,000 字节时，先基于已解码缓存图像的尺寸元数据计算当前自然适配矩形，按载荷比例等比缩小预览 cell 矩形并重新编码 Sixel（目标 850,000 字节安全余量；单次缩放系数 `clamp(sqrt(850000/payload), 0.25, 0.95)`，最小缩放 0.10，最多 6 次）；保持居中与宽高比，不重新解码文件；普通图片仍按原几何（小图不放大居中、大图适配视口）。仅当达到最小缩放/次数上限仍超限时才最后回退 halfblocks；回退/缩放仅针对当前图片（图片与 PDF 视觉页线程协议槽均适用），不改变全局协议探测、不写终端硬编码分支。
2. **网格焦点高亮（性能优先）**：S4 焦点格在保持文件名反显/加粗的同时，于格右侧/下侧 1 cell 间隙绘制外侧阴影（文本单宽半块 `▌` 右侧列 + `▀` 底部行，DarkGray 样式，裁剪在预览区内）；不改单元格几何/不重编码缩略图/不发额外图像协议；网格激活时标题/边框与格阴影共同高亮，左右目录栏不显示焦点样式。
3. **退出网格不残留**：S4 `Esc` / `:thumbs` 退出网格回 S1（view 模式保持）；S4 `w` 关闭预览回 S0；退出/关闭时清除 `thumb_grid` 并重置缩略图加载代次（取消旧结果）。关闭预览后再次 `w` 必须显示当前光标文件预览，绝不重新显示旧网格；`:thumbs` / S2 图片 `Enter` 才重新进入网格。
4. **网格按键归属与循环导航**：S4 网格按键在列表/右栏焦点路由、计数前缀与前缀序列之前处理，独立于当前列表焦点（Tab/右栏焦点不得截获）；`j/k/Up/Down` 按行循环（底行向下回到首行、首行向上回到底行；末行不足列时落到该行最后一项），`h/l/Left/Right` 线性循环（首项左移到最后一项、末项右移回第一项），并保持焦点行可见；`Enter` 打开焦点图回普通预览并同步列表光标，`Esc` 退出网格。
5. **约束**：不新增配置项/crate；不改变普通预览小图不放大、大图适配视口契约；不改变 S2 图片序列/缩略图加载异步/六色回退等既有契约；不自动发版。

**SIMPLIFIED**：自动缩放以 cell 矩形等比缩小实现（不重采样到磁盘、不新增缓存）；网格外侧阴影仅用文本单元格字符与样式，不做像素级阴影/额外协议渲染；循环导航不含翻页键。

**OUT_OF_SCOPE**：内建缩放/平移、网格内旋转/编辑；自定义 Sixel 调色板/编码器；终端专用规避分支；重新设计网格布局或增加滚动条。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §223（IG3-1..IG3-4）验证；真实终端视觉人工 deferred。


---

## IMGUX-FIX4 — 缩略图网格 Enter 焦点、协议缓存与文件名下划线焦点（2026-12-18 用户复测反馈；见 VIEW-CONTRACT §3.1/§3.5/§4.2、design-tokens、NOTES「IMGUX-FIX4 复现与根因」）

**来源**：用户实测：① 网格 Enter 打开当前图后焦点切到文件列表，应留在预览区（S2）方便继续 Enter 回网格导航；② 切到其它应用（opencode/浏览器）再回 rvifm，网格缩略图有时消失/需重新渲染，j/k/h/l 按下后焦点很久才移动，响应卡顿；③ 网格焦点高亮方案不常规，改为仅在文件名下部高亮；原 DarkGray 阴影不够醒目，应换用更体现焦点、与主题统一的颜色。根因见 NOTES。

**MUST**

1. **网格 Enter 返回预览焦点（S2）**：S4 网格 `Enter` 打开焦点图后进入普通图片预览并保持预览区焦点（`preview_focus=true`、键位表 `view`），同时同步列表光标；之后可继续在 S2 用图片序列键导航，或再次 `Enter` 回到 S4 网格并定位当前图。不得把焦点切回文件列表（S1）。
2. **网格缩略图协议缓存（性能）**：网格渲染线程不得每帧对已缓存缩略图重新 decode/resize/encode；按 `(path, 图像矩形宽高, cell 像素尺度, 协议)` 缓存已编码 `Protocol` 与绘制矩形，命中时直接渲染缓存协议（`Image::new(&protocol)`），不再克隆解码图；缺失/尺寸或协议变化时才同步编码一次并回填缓存。焦点返回强制全量重绘、j/k/h/l 焦点移动与滚动必须复用协议缓存，不重编码全部可见缩略图；缓存随网格生命周期销毁，容量满可清空重建；后台缩略图解码 worker 与加载占位机制不变。不得新增 crate/配置项。
3. **网格焦点仅文件名下部高亮**：S4 焦点格取消外侧阴影（无右侧 `▌` 列、无底部 `▀` 阴影、不画边框），不改单元格几何；焦点仅以文件名样式体现——文件名使用主题焦点色（`focused_border` 推导的 `pane_border_style(true)`）加粗并下划线（`UNDERLINED`，即文件名下部高亮），去掉反显（REVERSED）；无主题/无焦点色时仍用加粗+下划线保证可辨识。焦点移动只改文本样式，不重编码/不影响性能。
4. **约束**：不改变网格 14×10 布局、异步加载占位、循环导航、退出清理（`w`/`Esc` 清网格、再次 `w` 显示当前文件预览）等既有契约；不自动发版。

**SIMPLIFIED**：协议缓存为网格内存缓存（随 ThumbGrid 生命周期），不写磁盘；焦点高亮不使用额外图像协议/像素阴影，仅文件名文本样式（`BOLD | UNDERLINED` + 主题焦点色）。

**OUT_OF_SCOPE**：自定义主题 token、像素级阴影/边框绘制、后台预编码线程（缓存 miss 时仍同步编码单格一次）、网格内缩放/旋转、磁盘缩略图缓存。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §224（IG4-1..IG4-3）验证；真实终端切换应用/观感人工 deferred。


---

## UX-FIX-1218 — 外部 frecency 选择器、预览/元数据、归档属性与搜索交互集中修复（2026-12-18 用户蒸馏；见 NOTES「UX-FIX-1218 检查结论与根因」）

**来源**：用户集中反馈外部 `o`/`ji` frecency、`:file`、预览/元数据、归档 VFS 属性与解压保真、`:grep` 卡顿、Esc 退出过滤状态保持等。**不做**：弹窗外裸底显示（终端 alternate screen 无法可靠保留 shell 内容且无通用透明合成，用户允许做不到则放弃）。

**MUST**

1. **外部 frecency 选择器（o/ji/list --interactive）**：
   - `w` 切换预览不写「已打开预览/已关闭预览」状态提示（有明显视觉反馈，列表项/预览区域直接变化）。
   - `[frecency] pick_preview`（默认 `true`）控制外部选择器初次打开是否显示预览；用户可设 `false` 关闭。TUI frecency 面板保持既有 `[preview] frecency_preview`（默认 false）语义不变。
   - 外部选择器预览与 rvifm 内预览采用同一视觉结构：顶部 1 行路径标题（`TopLine`/`TopLineSel` 风格）+ 下方圆角/方框预览区；图像使用 ImageEngine 同源渲染，文本/归档/Office 不阻塞；归档未索引时只显示快速元数据（不复用大文件展开阻断交互）；不得在光标移入大归档时长时间卡住高亮。禁止用另一套「归档较大…」提示冒充预览。
   - 外部 `list --query` 与选择器内搜索使用与 TUI `o` 相同的 `filter_jump`/`grade_for_multi` 排序（keyword 优先 → 最后路径段精确/前缀/包含 → 文件名/路径分段 → score → path）；`rvifm list --topic unified` 与 TUI `o` 使用同一 `replay_unified` 数据/评分；交互候选保留 keyword 参与过滤。
   - 分数显示不再因 1 位小数截成 `0.0`：列表/选择器统一显示至少 4 位小数（宽度自适应，不破坏列对齐）。
   - 多词分级对齐上游 `frecency`：所有词均命中前提下，以最后词/完整查询决定 keyword 与最后路径段档位（最后段精确/前缀/包含优先于中间段/任意子串），乱序匹配按既有规则降档；不对无匹配条目显示。
2. **`:file` 对齐 vifm**：`/home/dlt/Source/frecency` 无关；vifm `:file` 是当前文件类型关联程序菜单（`[opener]`/`[open]` 规则），不是元数据查看器。`:file [arg]` 改为列出当前条目可用打开方式（系统默认 + 配置规则命中 opener），菜单 j/k/Enter 执行、Esc 关闭；`arg` 匹配名称/描述首部直接执行；`Ctrl-G` 仍保留文件详情。归档/远端视图按既有只读规则处理。
3. **预览与元数据**：
   - METADATA 面板去掉首行 basename/徽标标题；路径行仅在预览标题栏宽度不足以完整显示路径时才显示（按显示宽度计算，不是字符数）；Owner 使用实际属主（Unix `uid` → `/etc/passwd` 用户名，查不到回落 uid；其它平台可用时显示，否则保持 `—`）；字段/分隔线与现有 stat-only 约束保持。
   - 压缩文件尚未生成索引（含流式/流式后台索引未完成）时也显示同一 METADATA 面板，不用专用「归档较大/尚无索引」文本替代元数据。
   - 二进制默认不自动进入 hex 浏览器：`w`/`:view` 打开二进制文件仍显示非 hex 的普通信息/元数据预览（不自动切换 hex）；新增命令 `:binary`（兼容 `:hex`）显式以 hex 完整视图打开当前物理文件（支持既有分页/滚动/`:goto`/搜索关闭等，S2 键位/鼠标滚动生效）；`w` 关闭后恢复默认行为。
   - PDF 与图片采用基本一致的延时/后台按目标稳定加载与缓存策略：S1 即后台渲染视觉页、无需先 Tab 进 S2；默认展示视觉页优先（`[preview] pdf_prefer_image` 缺省改 true，保留可配 false 走文本回退）；`J/K/`,`/`.`/`[`/`]` 等翻页键与图片一致，渲染线程不得同步栅格化/解码；大文件仍受既有 64MiB 首页护栏，超限/工具缺失给可读回退，后台加载期间显示占位而非冻结。
   - 预览区获得焦点（S2/S3 或 frecency 预览焦点，含 `:view`）时，鼠标滚轮作用于预览内容滚动（按行钳制），不移动底层列表光标；焦点在列表时滚轮仍滚动列表。
4. **列显示与列表过滤**：
   - 宽屏双栏且 `[ui] attrs_column` 开启时，左右 pane（包含非焦点栏、归档 VFS）统一显示大小/日期列（窄屏紧凑模式/文件名字段隐藏规则不变）；修复非焦点侧或右侧因布局/刷新条件漏列。
   - Esc 退出 `=`/类型过滤（或清除过滤）后，保留当前高亮条目在完整列表中的位置并滚动到视口内（按条目名重定位），不清掉当前光标高亮；Visual/tag 状态按既有规则（过滤/清过滤不误清标记）保持。
5. **归档 VFS 属性与解压保真**：
   - 进入 VFS 显示各格式已有元数据：日期（zip DOS/扩展时间、tar/tar.gz/tar.xz/tar.bz2/tar.zst、7z 修改时间；ISO 无时间则显示 `-` 不回退 1980 假时间）、权限/可执行位（zip unix_mode、tar mode、7z Unix 扩展属性/Windows attrs、rar unix_mode；缺省按扩展名回退）。
   - 显式把无时间默认值（如 zip DOS 1980-01-01 00:00:00、0）归一为 None/`-`，不把哨兵当真实日期。
   - `:extract`（含后台 `execute_extract_job`）、归档内 `yy`→`p/P` 解压落盘后均恢复成员 mtime 与 Unix 权限/可执行位（目录也恢复权限/时间；格式未存则跳过不伪造）；修复当前后台解压路径未恢复属性的缺口。
6. **`:grep` 后台化**：本地 `:grep` 与 `:find` 一样在工作线程执行（不阻塞 UI 事件循环），结果流式/完成后进入 LiveFind S2；保持正则/范围/单文件上限/跳过二进制/结果截断与状态栏提示语义；取消/退出可协作停止；远端 `:grep` 保持既有或同样不阻塞。
7. **约束**：不新增不必要 crate；`pick`/`list` 只读红线不变；不改事件 schema/评分衰减公式；不自动发版。

**SIMPLIFIED**：外部弹窗外裸终端保留已由后续 UX-FIX-1219 改为固定弹窗视口（不切备用屏）实现；`:file` 菜单只列当前配置规则命中的 opener 与系统 opener，不读取 `.desktop` 文件；`:grep` 异步先保证 UI 不卡，结果通过既有 LiveFind 收割，不新增进度条框架；大 PDF 仍首页限制。

**OUT_OF_SCOPE**：终端特定 overlay/透明弹窗；完整 mimetype 数据库/`.desktop` 解析；忍受后台全解码换取外部透明预览；为 7z/ISO 自写格式解码新 crate。


## UX-FIX-1219 — 列表/交互细节、弹窗外保留、预览分类与鼠标滚轮区域（2026-12-19 用户蒸馏）

**来源**：用户反馈 `dd` 删除未同步 frecency、`:keyword` 与 `:bmark` 语义重叠考虑删除、`o`/`O`/`:find` 名称着色与目录列表同步、目录/内容搜索 Esc 未清除匹配高亮、外部 frecency 弹窗边框外不应遮挡底层且 tmux/byobu 尽量保留、预览标题与 frecency 标题行对齐、`:file` 边框外保留 rvifm 原内容、压缩文件未索引显示元数据且索引后不重复“归档 /*.deb（3 项，只读）”、未知类型文件（如无扩展 ELF `d4s`/`mdview`）不应按文本/二进制预览而仅显示元数据、鼠标滚动应作用于鼠标所在区域（不可行时回退焦点区域）。**不做**：不引入新 crate；不改 frecency 事件 schema/评分衰减公式；`pick`/`list` 仍只读；不自动发版。

**MUST**
1. **`dd`/删除与 frecency 同步**：通过 `dd`/`DD`、右键删除、`:tag delete` 等删除物理文件或目录成功后，同步从 frecency 去除对应 `dir`/`file` 记录（目录递归去除其下路径；保留 `cmd` topic）；`u` 撤销删除时恢复被移除记录（可接受的恢复事件；至少不再出现已删除条目的旧记录）。删除失败不误删记录；归档/远端不适用保持既有只读规则。
2. **移除 `:keyword` TUI 命令**：`:keyword` 与 `:bmark` 共用路径 keyword 但有“当前目录 vs 光标条目”重叠语义，按用户“考虑删除”移除 TUI 命令/命令补全/help/tutor 教学；`rvifm record --keyword` 与 shell `M <kw>` 保留（外部记录入口）；路径书签统一走 `:bmark`/`:bmarks`/`:bmgo`/`:delbmarks`/`m<char>`/`'<char>`；`'` 未命中提示不再提 `:keyword`。
3. **结果列表名称颜色**：TUI frecency 面板、外部选择器候选、`O`/`:find` 结果（以及 grep 文件组名）的名称按与目录列表同一 `FileTypeClass`/`filetype_style` 着色（目录/可执行/归档/图片/视频/代码；选中反显行不叠加类型前景色）；查询匹配高亮保留黄底黑字，未匹配片段保留类型色。
4. **Esc 清除匹配高亮**：目录列表 Normal 态 Esc 清除已提交的 `/` 搜索 query（高亮/计数消失，可与既有 visual/tag/filter 清理一并完成，不因 view 模式提前返回而残留）；预览内容搜索（`:view`、frecency 预览、LiveFind 查看区显式搜索）已提交 query 时，Esc 先清除 query/高亮并保留预览，下一次 Esc 执行既有返回/关闭；`:grep` 自动把主查询写入预览用于命中高亮不属于查看区显式搜索，Esc 仍按 SEARCH-CONTRACT 关闭查看区；不影响未搜索时既有 Esc 语义。
5. **外部 frecency 选择器弹窗保留底层**：外部 `pick`/`list --interactive` 不使用全屏 alternate-screen/整屏清底；改用固定区域视口（`Viewport::Fixed`）仅绘制居中弹窗（弹窗内铺主题 surface/清除），边框之外保留调用方终端已有内容；退出时仅清除弹窗区域并恢复光标/raw 模式。tmux/byobu 中同样按固定区域叠加；如终端/复用器无法保留底层则保持只读降级（不 panic）。预览区标题（路径）与左侧 frecency 标题/搜索行位于同一行（左右各半），预览方框在下一行起，不再比左侧标题低一行。
6. **`:file` 菜单不遮挡边框外**：浮窗仅清除/绘制自身矩形，边框之外继续显示 rvifm 原界面内容（列表/预览无整屏黑底遮罩）；菜单键位/执行/`arg` 语义不变。
7. **预览分类与归档预览**：压缩文件未生成索引时显示 METADATA 面板（现有）；有索引/成员可列时只显示成员内容，不再在内容首行重复“归档 <路径>（N 项，只读）”（截断提示仍可保留）。未知/未匹配类型（无视频/图片/Office/PDF/归档/目录/文本识别，如无扩展 ELF 二进制 `d4s`/`mdview`）仅显示 METADATA 面板，不按 Text/hex 显示内容；默认 `w`/`:view` 不自动 hex（`load_viewer_payload` 不再自动置 hex，显式 `:binary`/`:hex` 仍可用）。已知文本类型/内容嗅探为文本的文件保持文本预览；缺文件/null 占位不 panic。
8. **鼠标滚轮区域优先**：滚轮按指针所在区域决定目标：预览区→滚动该预览内容（按行钳制）；目录左/右列表→滚动所在栏光标（不论焦点）；LiveFind/frecency 面板分别区分列表区与预览区；指针不在任何可滚区域时回退滚动焦点区域（预览聚焦滚预览，否则列表焦点栏）。焦点在列表而指针在预览可滚预览；坐标几何与渲染同源；不移动无关区域/不 panic。
9. **约束**：不新增 crate；不改事件 schema/评分衰减；`pick`/`list` 只读；无新配置文件项。


## UX-FIX-1221 — 懒加载可执行图标/颜色与 yyp 刷新/光标修复（2026-12-21 用户实测；见 NOTES「CONFIRM-1221」）

**来源**：用户实测 commit `ded3d30` 两缺陷：① 无扩展名可执行文件在默认 `lazy_attrs=true` 下显示二进制图标且无绿色；② `yyp` 后目标 pane 不立即显示新文件，Tab 切换焦点后才显示且光标跳到其它文件。根因与修复记录见 NOTES。

**MUST**

1. **懒加载元数据补全含 `is_exec` 且图标按修正后的类型解析**：`lazy_attrs` 可见区补齐必须通过统一 metadata 应用助手回写 `size/perm/mtime/is_exec`，再按修正后的 `is_exec` 解析延后图标；延后图标缓存键必须区分 `is_exec`（以及图标主题），不得让未知期缓存污染可执行图标。无扩展名可执行文件显示可执行图标并按 `Executable` 类型着色（默认主题 `ft_exec` 回落绿色），保持 FIX-EXEC-4 主题跟随裁决。
2. **右栏投影内刷新延后到 swap-back 后执行**：`dispatch_right_pane` 投影期间禁止按交换后的侧别投递异步目录加载；登记刷新请求，swap-back 后按真实左右侧投递。`drain_dir_loads` 应用新列表时，无 pending 时按旧光标条目名保持光标；`pending_focus_name` 仍定位被粘贴条目。
3. **异步目录加载 / fs 刷新 / 属性预取必须驱动重绘**：三类更新应用后置列表 dirty，主循环不得被 `idle_skip` 吞掉（并缩短当轮 poll 立即进入下一帧）；`refresh_on_fs_change` 的 left/right 刷新均按旧光标条目名保持光标（`Tab::refresh` 与 `Pane::refresh` 同源），修复 `yyp` 后必须再按键/Tab 才显示与光标漂移。

**SIMPLIFIED**：不新增配置项/crate；`lazy_attrs` 语义保持（仅可见区/异步预取补齐）；不改 `post_paste_cursor` 匹配规则与归档只读边界。

**OUT_OF_SCOPE**：不改变主题跟随策略；不重写 M92 ListLoader 架构；不引入全目录常驻 stat。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §229 验证。


## UX-FIX-1222 — 手工验收发现的归档只读/鼠标滚轮/归档详情/历史栈修复（2026-12-21 用户实测；见 NOTES「UX-FIX-1222」）

**来源**：用户手动验收 M15/M16 后反馈四项待修正：① 归档内 `dd` 未执行但无「归档内只读」提示；② FEAT-1 滚轮应改为「列表区每格精确移动光标一行」，实测每格 3 行；③ 归档内成员 `Ctrl-G`（及右键 Info）无反应，需显示 `host:/inner/path` 与元数据；④ `:histprev`/`:histnext`、`:history` 实测异常，需确认/修复 tab 独立、导航入栈、双栏历史栈与 `'`/`o` 跳转真实导航记录。根因与验证见 NOTES。

**MUST**

1. **归档只读按键提示**：归档视图内 `dd`/`DD`/可视删除等写操作不得进入确认/修改流程，且状态栏给出可读「归档视图只读（解压后可修改）」提示；`..` 行仍提示仅导航。
2. **鼠标滚轮每格一行**：列表区滚轮（左/右目录、LiveFind/frecency 列表）每次物理滚轮事件/每格精确移动光标 1 行并钳制边界；对终端/复用器把单个物理滚轮拆成同向连续事件的情况，在事件循环同批合并为一个滚动步长。FEAT-1 验收措辞同步为「滚轮在列表区每格精确移动光标一行」。
3. **归档/远端成员详情**：归档内成员任意焦点 pane 按 `Ctrl-G` 或右键 Info 均打开文件详情，显示 `host:/inner/path` 路径与名称/类型/大小/权限/修改时间等元数据；右键 Info 与 Ctrl-G 同源；`..` 行保持仅导航提示。
4. **历史栈按 tab 且按 pane 独立**：
   - 左右 pane 各自持有 `history`/`hist_pos`，互不污染；`:tabnew` 克隆视图时两 pane 历史重置为各自当前落点（不继承源 tab 旧历史）。
   - 左/右 pane 的 `l`/`Enter`/`h`/`:cd`/`:mk`/frecency 跳转/`'`/`:bmgo` 等真实导航均按焦点 pane 入历史并截断 forward；`:histprev`/`:histnext`、`:history` 菜单、菜单 Enter 导航 / dd 移除均作用于当前焦点 pane 历史。**菜单内 `dd` 移除必须两次 `d`**：单按 `d` 只置 pending（不删除），菜单标题在 pending 期显示「再按 d 移除该条 / Esc 取消」提示，第二次 `d` 才移除当前条目；期间按其它移动/导航/关闭键清除 pending（2026-12-21 用户验收反馈补入：原实现单按 `d` 即删）。
   - 会话退出刷写（`collect_session_records`）与 `:recent` 会话合并（`merge_session_visits`）覆盖左右 pane 历史；所有真实导航（含 `'` 快速跳转、`:bmgo`、`o`/`:j`/`:J` 跳转）按实际侧别更新 `live_recorded`/文件打开记录，满足「跳转即真实导航：history 入栈、面包屑更新、会话评分更新（退出时事件追加）」。`dispatch_right_pane` 投影同步交换 history/hist_pos，移除投影期截断左历史的旧补丁，保持右栏导航只写右历史。
5. **Ctrl 组合键不得误触发普通动作（CONFIRM-CTRL-MOD）**：显式 keymap 绑定的 Ctrl 键与内建 Ctrl 动作（Ctrl-D/U 半页、Ctrl-G 详情、Ctrl-C 退出）保持有效；未显式绑定的 `Ctrl+字母` 在 Normal 列表/搜索结果/远端/预览焦点不得落入对应普通字母动作（Ctrl-O 不得打开 frecency、Ctrl-W 不得切预览或关闭预览、Ctrl-S 不得进 shell/排序、Ctrl-V 不得进 visual 等），忽略并给可读提示「该 Ctrl 组合未绑定」。help/GUIDE/keymap 示例去除不可匹配的 `C-i` 并注明 Ctrl-I≡Tab 键码冲突；Ctrl-I 恒按 Tab 处理属终端同码的设计行为。

**SIMPLIFIED**：历史仍为会话内存态、不持久化；仅目录/归档/远端导航视图（不含命令行/搜索历史）；右栏 `h` 等自按钮导航写入右栏自身历史。

**OUT_OF_SCOPE**：历史持久化、`:history` c/s 变体、跨 pane 合并历史。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §230 验证。


## HELP-UX — `:help` 视图默认底色、无边框、状态栏、快捷键与搜索高亮（2026-12-21 用户蒸馏并确认执行）

**来源**：用户对 `:help` 提出视觉与交互整理：① 调整底色与 rvifm 默认背景色相同；② 快捷键高亮显示；③ 不用带边框；④ 增加状态栏，并将标题提示放入状态栏；⑤ ACCEPTANCE §17 未勾项 `j/k 滚动；/ 搜索 + n/N 循环定位` 实测 `/` 搜索后匹配内容未高亮。只读核查的根因见 NOTES「HELP-UX 根因」。本批替代 M46-7 / M48-12 中的硬编码黑底、`Block` 边框与边框标题视觉；不透明、不搜索清空、可搜索与滚动状态独立等既有要求保持不变。

**MUST**

1. **HELP-UX-1 默认底色、不透明与无边框**：`:help` 覆盖层绘制前 `Clear` 整帧，并以 rvifm 默认背景铺满（与普通目录列表背景同源：使用默认/Reset 背景，不硬编码 `Color::Black` 或具体 RGB）；下层双栏内容不得透出。移除边框（`Block::bordered`）与边框标题：帮助正文自首行起占满状态栏上方的全屏区域，左右不留边框列。文本选区/拖选复制裁剪到帮助正文区（不含底部状态栏）。
2. **HELP-UX-2 底部状态栏与标题提示**：底部固定 1 行状态栏（`StatusLine` 样式，主题/16 色回退与其他状态栏同源）；左段 badge 显示模式名 `HELP`（全屏帮助无 pane 焦点，不显示 `◀`/`▶`）；中段承载原标题提示并随状态变化：
   - `HelpView` 无搜索：`帮助（j/k 滚动  / 搜索  n/N 跳转  q 返回）`
   - `HelpSearch` 输入中：`帮助  /{query}（Enter 搜索  Esc 返回）`（正文底部继续保留可见可编辑输入行 `/query█`）
   - `HelpView` 已提交搜索：`帮助  /{query}（n/N 跳转）`
   右段留空（HELP-VIM 起改为显示位置计数，见下节）；状态栏不得遮挡正文末行。同步 `STATUSLINE-CONTRACT` §3 新增 `HELP` 映射行，并将帮助从全屏覆盖层豁免中移出（状态栏中段允许承载该按键提示）。
3. **HELP-UX-3 快捷键高亮**：帮助正文中每行左侧快捷键列（行首缩进 2 空格后、与说明列以 ≥2 空格分隔的首列文本）以主题强调色加粗高亮（优先主题 token `accent.primary`，缺失回退 16 色高亮；不得硬编码 RGB）；说明文本、续行与普通段落保持默认前景；`== 段名 ==` 章节标题保留既有高亮。搜索高亮可与快捷键/章节标题样式叠加，不得互相吞没。
4. **HELP-UX-4 `/` 搜索高亮与实时/循环语义**：帮助搜索为大小写不敏感子串匹配（与 `help_find_match` 同源）。`HelpSearch` 输入期按当前输入即时高亮正文全部匹配（不得修改底层 `tab.viewer.query` / `match_line`）；`Enter` 提交后 `HelpView` 保留全部匹配高亮，并滚动到首个匹配行；`n/N` 在匹配行间循环定位并同步当前匹配；普通匹配用黄底黑字，当前匹配使用更醒目样式（加粗，复用 `overlay_query_spans` / `overlay_query_spans_bold` 同源样式）；`Esc` / 空查询 / 关闭帮助清除高亮与搜索态，不持久化、不 panic。搜索生效后 `j/k` 滚动仍正常且不丢失高亮。
5. **HELP-UX-5 回归测试与验收同步**：新增/更新 `TestBackend` 回归：覆盖层不透明且下层文件名不透出、底色为默认背景而非硬编码黑、无边框且首行为正文、底行状态栏含 `HELP` 与三种标题提示、快捷键样式区别于说明、`HelpSearch` 实时高亮与提交后 `HelpView` 高亮/当前匹配/`n/N`/Esc 清除、选区裁剪排除状态栏；同步更新受影响旧测试（`feat4_help_view_renders_embedded_text_and_scroll`、`m467_help_overlay_opaque_and_search_input_visible`、`m126_2_help_drag_copies_visible_text`、`m126_2b_help_clip_excludes_border`）与 ACCEPTANCE §17 / §231 描述。真实终端视觉复验为人工 deferred。

**SIMPLIFIED**：不改变帮助键位（`q`/`Esc`、`j/k`、`/`、`n/N`）与 `help.txt` 文本语义；不做多章节跳转/折叠/搜索历史；搜索高亮仅在本次帮助视图内，不写入配置或跨会话持久化；状态栏右段留空（不显示文件信息）。

**OUT_OF_SCOPE**：帮助文本编辑、超链接跳转、帮助内执行命令、新增主题 token/配置开关；不改变 `:help` 入口与打开方式。

**执行顺序**：HELP-UX-1 → HELP-UX-2 → HELP-UX-3 → HELP-UX-4 → HELP-UX-5。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §17 与 §231 验证。

## DOCKER-VFS — Docker 容器 VFS（2026-12-21 用户蒸馏；见 DOCKER-CONTRACT / NOTES「DOCKER-VFS」）

**来源**：用户要求把 Docker 容器作为目录浏览，复用现有 `RemoteFs` 抽象（已为 SFTP 落地），不新增 `Location` 类型；容器可读写、可编辑，双向复制进入撤销栈。行为契约以 [DOCKER-CONTRACT.md](DOCKER-CONTRACT.md) 为准。

**MUST**

1. **DOCKER-1 契约骨架 + 依赖 + 连接探测**：建立 `DOCKER-CONTRACT.md` 骨架并在本节引用；引入 `bollard`（记录理由、版本与 tokio 兼容性）；探测 Docker daemon（socket 可达性/权限），失败给可读错误（连接失败 / 权限不足）。
2. **DOCKER-2 入口与容器列举**：`:docker` 列出全部容器（运行中 + 已停止，名称/状态/镜像）并可选择进入；`:docker attach <name>` 与 `:remote docker://<name>` 进入容器根；remote 标识 `docker:<name>`，面包屑/状态栏显示 `docker:<name>:/path`。
3. **DOCKER-3 列表（exec 优先 + archive 回退）**：运行中容器优先 exec 结构化列目录（名称/类型/大小/mtime/权限/符号链接目标）；exec 失败或容器未运行回退 archive tar 流，受 `LIST_CAP` 限制并标记 `complete:false`；解析失败必须回退，不得崩溃或列出错误条目。
4. **DOCKER-4 预览与元数据**：`metadata`/`read` 走 exec（cat/head）或 archive 提取，受 `PREVIEW_LIMIT` 限制；超限只显示元数据；复用既有 `PreviewRenderer`。
5. **DOCKER-5 双向复制与撤销**：本地↔容器经 tar 流 upload/download，复用粘贴确认/冲突策略；写入进入 `UndoableOp::Remote`，超限或不可保存原内容的写入标记不可撤销并提示。
6. **DOCKER-6 编辑与冲突检测**：编辑保存前记录 mtime/size，保存时已变化则提示「文件已被修改，是否覆盖」；upload 写入可撤销、exec 写入标记不可撤销。
7. **DOCKER-7 文档与验收同步**：`DOCKER-CONTRACT` 补全、GUIDE 用法、ACCEPTANCE 条目、NOTES 记录已知限制。

**SIMPLIFIED**：`:docker` 容器列举复用现有列表/选择器组件；容器内搜索、归档嵌套、图片原生预览、远端归档按现有远端能力边界处理（不额外增强）；容器内 `:find`/`:grep` 复用远端递归上限；不做容器创建/启动/停止/删除，不做 `docker compose`。

**OUT_OF_SCOPE**：Podman/其它容器运行时（仅 Docker API）、容器生命周期管理、镜像管理、Docker Compose、容器内 FUSE 挂载、新增 `Location` 变体。

**执行顺序**：DOCKER-1 → DOCKER-2 → DOCKER-3 → DOCKER-4 → DOCKER-5 → DOCKER-6 → DOCKER-7。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §233 验证。

## DOCKER-ASYNC — Docker 操作非阻塞与超时（2026-12-25 用户实测确认，见 DOCKER-CONTRACT §10.8 / NOTES「CONFIRM-DOCKER-HANG」）

**来源**：用户以 `RVIFM_PERF_LOG` 实测 `:docker` Enter 触发 `key dur_ms=9310.091` 几乎卡死；宿主机 `docker ps -a --size` 仅 51.59ms，排除 daemon 侧慢。根因是 Docker 调用在 UI 事件循环内经 `block_on` 同步等待且无超时/后台化。

**MUST**

1. **DOCKER-ASYNC-1 `:docker` 后台化**：`:docker` 无参的连接/列举移入后台线程，Enter 立即返回并显示可读加载提示；结果经 channel 在事件循环消费，到达后进入 `DockerSelect`，失败给可读错误；等待期间按键与渲染保持响应。
2. **DOCKER-ASYNC-2 统一超时**：所有 Docker `block_on` 调用（含 connect/ping、list_containers、exec/archive 列举、inspect/logs/stats 流、复制上传/下载、写操作）必须包 `tokio::time::timeout`；超时返回可读 `RemoteError` 并保住 TUI 状态一致，不挂起主线程。
3. **DOCKER-ASYNC-3 阶段打点**：开启 `RVIFM_PERF_LOG` 时记录 Docker 各阶段事件（`stage`、`dur_ms`、结果/超时），未开启时热路径零开销；便于后续精确定位慢调用。
4. **DOCKER-ASYNC-4 回归与文档**：后台加载、超时降级与渲染响应以纯函数 / TestBackend 回归覆盖；同步 DOCKER-CONTRACT §10.8、GUIDE、ACCEPTANCE 与 NOTES；L0 全过。

**SIMPLIFIED**：超时统一 5 秒（stats/logs 流两段取样合计不超过该上限）；不引入新的后台作业 UI 类型，复用现有事件循环 channel 模式；不移除 `list_containers` 的 `size(true)`。

**OUT_OF_SCOPE**：Docker daemon 端性能优化、Podman 支持、容器生命周期管理。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §252 验证。

## DOCKER-PREVIEW-FIX — 容器详情非阻塞与远端预览统一（2026-12-25 用户实测日志确认；见 DOCKER-CONTRACT §10.4/§10.8、NOTES 同名节）

**来源**：`RVIFM_PERF_LOG` 定位 `w` 容器详情每次卡 ~1s（stats 第二样本）、`stat -c` argv 含真实 NUL 恒失败退化为 tar 下载、600KB 图片被 `PREVIEW_LIMIT=512KiB` 拒绝且无预览事件、失败后每 ~300ms 无限重试。

**MUST**

1. **DPF-1 `stat` 参数修复**：`metadata_exec` 传字面 `r"%s\0%Y\0%F\0"`（由 stat 解释转义），不得在 argv 中传真实 NUL 字节；回归测试覆盖格式串无 NUL 且解析 NUL 分隔输出。
2. **DPF-2 容器 `w` 详情后台化**：`container_detail`（inspect + logs + stats）在后台线程执行，`w` 立即返回并显示加载提示，结果经 channel 进入 `DockerPreview`；等待期间 UI 不冻结。
3. **DPF-3 远端预览副本上限与同源渲染**：远端文件预览临时副本走磁盘流式下载，上限 16 MiB（不再受 `read()` 的 512 KiB `PREVIEW_LIMIT` 限制）；生成副本后统一走 `preview_spawn`/`ImageEngine`/`PreviewRenderer` 与常规元数据面板，样式与物理文件一致。
4. **DPF-4 预览失败锁存**：远端与归档成员预览按 key 锁存失败原因，光标/模式/key 未变化时不重复发起 Docker/归档读取；消除 ~300ms 重试循环。

**SIMPLIFIED**：stats 仍保留两段取样口径（后台化后不阻塞 UI）；16 MiB 上限仅用于预览临时副本，不改变 `read()` / 队列下载上限。

**OUT_OF_SCOPE**：容器 daemon 端性能优化、内嵌视频播放。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §253 验证。

## DOCKER-VIEW-POLISH — 容器详情两阶段后台与预览态一致性（2026-12-25 第二轮日志；见 NOTES 同名节）

**来源**：`/tmp/rvifm-docker3.log` 与用户实测：「预览副本被截断」后彻底不能预览、v2raya 首次/跳转预览慢、预览态不能 `l`/Enter 进入容器、预览样式需与目录/o/O 一致。

**MUST**

1. **DVP-1 截断标记局部化**：`download_tar` 返回本次调用的 `(bytes, truncated)`，读/元数据路径不再读取共享粘滞 `Cell`；单次超 cap 不影响后续预览副本。
2. **DVP-2 两阶段后台详情**：容器 `w` 打开与 `DockerPreview` 内 `j/k` 切换均不阻塞 UI；先显示 inspect 基础字段（首屏立即出现），stats/logs 在后台到达后增量更新；不再有任何同步 `container_detail()` 调用。
3. **DVP-3 预览态进入容器**：`DockerPreview` 下 `l`/`Enter` 进入当前预览容器根，语义与 `DockerSelect` 的 `Enter`/`l` 一致（保存 `docker_return` 供 `h` 返回）。
4. **DVP-4 预览样式复用**：容器详情预览复用 `render_view_path` 的共享标题 + 边框框体组件，与目录列表 / `o` / `O` 预览样式一致，不另写一套渲染框体。

**SIMPLIFIED**：两阶段详情仍以 5 秒超时保护；基础字段阶段仅 inspect（约 1ms），后台阶段补齐 logs 与两段 stats。

**OUT_OF_SCOPE**：容器 daemon 端性能优化、新增预览模式。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §254 验证。

## DOCKER-EXEC-PORTABLE — BusyBox 容器 exec 兼容与列表循环（2026-12-25 第三轮日志；见 NOTES 同名节）

**来源**：`/tmp/rvifm-docker4.log` 显示 `docker_download_tar` 5 秒超时与 `key≈5085ms`；根因为 `stat -c` 输出字面 `\0` 被按真实 NUL 切分、BusyBox `find` 不支持 `-printf`，使元数据与列表恒退化整目录 tar 下载。

**MUST**

1. **DEP-1 `stat` 输出解析**：`metadata_exec` 按字面 `"\\0"` 切分 GNU/BusyBox `stat -c r"%s\0%Y\0%F\0"` 输出；回归覆盖真实输出样例。
2. **DEP-2 BusyBox 列举优先 exec**：`list_exec` 先试 GNU `-printf`，失败回退 `find <dir> -mindepth 1 -maxdepth 1 -exec stat -c r"%n\0%s\0%Y\0%F\0%l\0" {} +` + `parse_find_stat`，避免在 BusyBox/distroless 容器退化为整目录 tar 流。
3. **DEP-3 容器列表循环遍历**：`DockerSelect` 与 `DockerPreview` 的 `j`/`↓` 到底后跳第一条、`k`/`↑` 到顶后跳最后一条，对齐目录列表（LIST-CONTRACT）。

**SIMPLIFIED**：`parse_find_stat` 复用现有 `RemoteEntry` 字段（不新增符号链接目标列）；不支持 `-exec` 的极简镜像仍保留 archive 回退与 5 秒超时。

**OUT_OF_SCOPE**：Docker daemon 端性能优化。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §255 验证。

## DOCKER-UPLOAD-UX — 分块上传完整性与预览态焦点对齐（2026-12-25 第四轮日志；见 NOTES 同名节）

**来源**：`/tmp/rvifm-docker5.log` 与实测：>512 KiB 图片上传容器后只剩最后一个 1 MiB 分块导致解码失败；`DockerPreview` 态 `l`/Enter 丢失对侧预览、Tab 焦点与 j/k 语义不对齐、详情异步结果竞态错位。

**MUST**

1. **DUX-1 `write_range` 覆盖**：`DockerFs` 必须覆盖 `RemoteFs::write_range`，偏移写前用不受 `PREVIEW_LIMIT` 限制的读取入口取已有内容（上限 `UNDO_MAX_BYTES`）再整文件写回；多块上传 >512 KiB 文件后容器文件与源文件字节一致（回归覆盖）。
2. **DUX-2 预览态进入容器保持预览**：`DockerPreview` 下 `l`/`Enter` 进入容器根后保持对侧预览开启（`view_mode` 与 viewer 激活），与目录列表按 `w` 后进入目录的行为一致。
3. **DUX-3 预览焦点与键位**：`DockerPreview` 下 `Tab` 切换详情预览焦点/容器列表焦点；预览焦点时 `j`/`k`/`↓`/`↑`/`gg`/`G` 只滚动详情，不切换容器，再按 `Tab` 返回容器列表；离开该模式清预览焦点。
4. **DUX-4 详情异步 generation**：容器详情请求带代次，仅最新代次结果可更新 `DockerPreview`，防止旧 `list` 快照覆盖新光标造成「高亮与详情错位」。
5. **DUX-5 archive 超时余量**：`download_tar` 使用独立 15s 超时，其余 Docker API 仍 5s。

**OUT_OF_SCOPE**：容器 daemon 端性能优化、新增预览布局模式。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §256 验证。

## DOCKER-PREVIEW-SYNC — 容器详情随高亮更新与返回恢复（2026-12-25 第五轮日志；见 NOTES 同名节）

**MUST**

1. **DPS-1 详情随高亮更新**：`DockerPreview` 态 `j`/`k` 切换容器后，最新代次的 `Base`/`Runtime` 详情必须更新为当前高亮容器（不要求与旧 `detail.name` 相同）；光标已再次移动时的过期代次结果应丢弃。
2. **DPS-2 `h` 返回容器列表恢复详情预览**：从容器根 `h` 返回 `DockerSelect` 时若 `view_mode` 仍开启，立即加载该列表焦点容器的详情并在结果到达后进入 `DockerPreview`，不得回落显示原物理目录条目预览。

**OUT_OF_SCOPE**：停止容器 archive 端性能优化。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §257 验证。

## DOCKER-UI-6 — 容器列表标题、Tab 焦点与预览高亮对齐（2026-12-27 用户实测；见 DOCKER-CONTRACT §10 / NOTES 同名节）

**来源**：用户实测容器列表三处与目录列表契约不一致：① 标题栏样式不同；② 无预览按 `Tab` 应把焦点切到对侧栏，当前却像交换左右双栏内容位置；③ `w` 预览后 `Tab` 切焦点时预览栏始终高亮。

**MUST**

1. **DUI6-1 标题样式同源**：容器列表首行 `docker://` 使用目录列表顶部路径行同一主题样式（焦点 `TopLineSel` / 失焦 `TopLine`），整行铺底；不得硬编码颜色或只给文字着色。
2. **DUI6-2 无预览 Tab 聚焦对侧栏（2026-12-27 由 DOCKER-UI-7 修订）**：`DockerSelect`（S0/S1/S2）按 `Tab` 将焦点切到对侧目录栏，但**保留**容器列表覆盖层在原锚定栏；具体行为以 DUI7-1..3 为准。
3. **DUI6-3 预览焦点高亮对齐**：`DockerPreview` 的列表标题/选中行与预览标题/边框高亮随 `tab.preview_focus` 在 S1/S2 切换（列表焦点：列表 `TopLineSel` + 选中行反显、预览 `TopLine` + 失焦边框；预览焦点：列表 `TopLine` + 失焦选中样式、预览 `TopLineSel` + 聚焦边框）；`Tab` 仍在列表/预览焦点间切换。
4. **DUI6-4 回归与文档**：`TestBackend` 与状态回归覆盖标题样式、无预览 Tab 行为、预览焦点双向高亮；同步 DOCKER-CONTRACT、ACCEPTANCE §258、NOTES/TASKS/STATE；L0 全过。

**OUT_OF_SCOPE**：改变预览键位（`j/k` 等）语义、新增持久分栏容器列表、改变容器列表无边框形态。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §258 验证。

## DOCKER-UI-7 — 容器列表覆盖层 Tab 后台驻留（2026-12-27 用户反馈；见 DOCKER-CONTRACT §10 / NOTES 同名节）

**来源**：用户复验 DOCKER-UI-6 后确认标题样式与预览高亮已修复，但无预览 `Tab` 退出覆盖层不理想：按 `Tab` 不应退出容器列表覆盖层，只需把焦点切到对侧目录栏，覆盖层留在原栏，以便对侧目录正常 `yy`/`p` 交互文件。

**MUST**

1. **DUI7-1 覆盖层后台驻留**：`DockerSelect`（S0/S1/S2）按 `Tab` 不退出覆盖层：容器列表保留在打开时的锚定栏（失焦样式 `TopLine` 与失焦选中样式），`tab.focus` 切到对侧目录栏，模式回 `Normal`，清覆盖层待决计数/前缀；不得让列表跟随焦点搬到另一栏。
2. **DUI7-2 对侧目录正常交互与恢复**：覆盖层驻留期间，对侧目录栏完整使用 Normal 键位与操作（导航、`yy`/`p` 等），`Esc` 等不关闭锚定栏覆盖层；再次 `Tab`/`Space` 或鼠标聚焦回锚定栏时恢复 `DockerSelect` 模式与键位，列表光标/滚动/搜索状态保持。
3. **DUI7-3 锚定不搬家与生命周期**：覆盖层固定锚定打开时的栏，不随 `tab.focus` 切栏；只有列表获焦时 `Esc`/`q`/`h` 或进入容器才关闭/退出；进入新的 Docker 模式时清掉旧驻留状态，不残留旧覆盖层。
4. **DUI7-4 回归与文档**：状态/渲染回归覆盖 Tab 驻留、对侧 Normal 交互与恢复、锚定栏失焦样式；同步 DOCKER-CONTRACT、ACCEPTANCE §259、NOTES/TASKS/STATE；L0 全过。

**OUT_OF_SCOPE**：改变 `DockerPreview`（`w`）的 Tab 焦点语义；允许覆盖层随焦点搬家；为容器列表新增文件粘贴操作。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §259 验证。

## DOCKER-UI-8 — 容器预览准备态与目录预览对齐（2026-12-27 用户反馈；见 DOCKER-CONTRACT §10.4/§10.8 / NOTES 同名节）

**来源**：用户实测：容器目录/文件按 `w` 时「预览准备中」占位是带 `view` 边框的独立框体，与最终预览标题不一致；容器目录预览仅显示临时 `.txt` 文本列表，没有图标且不对齐目录列表。

**MUST**

1. **DUI8-1 等待占位与最终预览一致**：归档/远端（含 Docker）成员临时副本未就绪时显示「预览准备中…」；标题行与最终预览同源（同一逻辑路径标题，`TopLineSel`/`TopLine` 按预览焦点切换），去除 `view` 边框盒；副本/目录快照就绪后同一区域切换为最终渲染，不残留占位。
2. **DUI8-2 远端目录结构化预览**：容器/远端目录条目按目录列表样式渲染（`LIST_LEADING_BLANK`、图标、目录尾 `/`、类型着色、可选属性列 size/date 与名称截断预算，无边框），标题为逻辑远端路径 `{remote}:{full}`；空目录显示可读占位；条目快照由事件循环按既有 100ms 防抖获取，渲染线程禁止同步访问远端。
3. **DUI8-3 逻辑标题与清理**：远端文件/目录预览标题统一显示逻辑远端路径（如 `docker:name:/app`），归档成员同理显示 `host:member`；离开远端/归档或关闭预览清理临时副本与目录快照槽位；条目切换仍按 key 防抖并锁存失败。
4. **DUI8-4 回归与文档**：TestBackend/状态回归覆盖占位标题样式与无边框、就绪切换、目录预览图标/着色/属性对齐/空目录/逻辑标题，以及既有 DOCKER-UI-6/7 与预览框回归不退化；同步 DOCKER-CONTRACT §10.4/§10.8、VIEW-CONTRACT §7、ACCEPTANCE §260、NOTES/TASKS/STATE/PLAN；L0 全过。

**SIMPLIFIED**：远端目录预览为只读快照（不进入、不排序/过滤、不创建临时 `.txt`）；不新增预览模式/配置；本地目录预览与普通文件最终预览框体保持不变。

**OUT_OF_SCOPE**：远端目录预览内交互/光标选择、嵌套归档、改变容器/远端浏览键位、预览可编辑。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §260 验证。

## DOCKER-UI-9 — 远端预览后台读取与键匹配（2026-12-27 用户反馈；见 DOCKER-CONTRACT §10.8 / VIEW-CONTRACT §7 / NOTES 同名节）

**来源**：用户实测 DOCKER-UI-8 后：① Docker/远端目录与文件 `w` 预览加载慢（尤其目录）；② 快速 `j/k` 滚动时光标响应卡住；③ 快速滚动后 Docker VFS 目录列表高亮条目与对侧预览文件不一致。

**MUST**

1. **DUI9-1 后台读取**：远端（含 Docker VFS）文件/目录预览在既有 `preview_debounce_ms` 防抖到期后由后台线程调用 `RemoteFs`（目录 `list` + `list_truncated`，文件预览副本读取/写临时副本），事件循环只在派发前取快照、派发后经通道收割结果；UI 线程不得同步调用远端阻塞方法。`j/k` 快速滚动期间光标立即响应，中间目标不生成同步等待。
2. **DUI9-2 去重与过期丢弃**：同一逻辑 key 已有在途请求时不重复派发；后台结果携带请求 tab 与逻辑 key，回到事件循环后仅当该 tab 仍处于预览态且当前焦点条目 key 一致时应用；过期结果丢弃，若已生成临时副本立即删除；失败仍按 key 锁存，不形成重试循环。
3. **DUI9-3 键匹配渲染**：目录快照 `RemoteDirPreview.key`、文件临时副本 `archive_preview_key` 与当前焦点条目的逻辑 key（`{remote}:{full}`）不一致时，渲染层与 `Tab::preview_target()`/viewer fallback 不得显示旧目录快照、旧临时副本或旧 viewer 内容，而是显示当前条目逻辑标题的「预览准备中…」占位；结果就绪后同区域切换，目录列表高亮与对侧预览始终同一条目；目录/文件槽位互斥，离开远端/归档或关闭预览清空槽位与在途标记。
4. **DUI9-4 回归与文档**：新增确定性回归覆盖后台派发不阻塞/防重、后台结果应用与过期丢弃、键不匹配不渲染旧内容、快速切换后最终预览一致、临时副本清理；既有 DOCKER-UI-8/7/6 与预览框回归不退化；同步 DOCKER-CONTRACT §10.8、VIEW-CONTRACT §7、ACCEPTANCE §261、NOTES/TASKS/STATE/PLAN；L0 全过。

**SIMPLIFIED**：不引入请求协作取消/线程池（防抖后每 key 至多一个在途后台线程，过期结果按 key 丢弃）；不缓存多份远端预览；不改变本地目录/普通文件预览链路与存档成员既有同步解压语义。

**OUT_OF_SCOPE**：远端预览后台预取相邻条目、预览内交互、改键位、更改 Docker API/超时配置。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §261 验证。

## DOCKER-UI-10 — 容器列表三种读取模式与来源标识（2026-12-27 用户反馈；见 DOCKER-CONTRACT §1/§10.1/§10.9 / NOTES 同名节）

**来源**：用户系统安装 podman，当前 `DOCKER_HOST`/`docker` 指向用户 rootless，`sudo docker` 指向上游 rootful，两套容器列表不同；要求增加参数支持三种模式：常规加载、sudo 读取列表、合并读取列表，并在列表状态列位置增加标识区分两种容器。

**MUST**

1. **DUI10-1 三种模式入口**：`:docker`（等价 `:docker regular` / `:docker --regular`）保持现有常规加载；`:docker sudo`（或 `--sudo`）通过 `sudo` 读取 root 侧容器列表；`:docker merge`（或 `--merge`）同时读取常规与 sudo 两套列表并按“常规在前、sudo 在后”顺序合并；`:docker attach <name>` 与既有行为保留。读取均在后台线程执行，命令 Enter 立即返回加载提示，期间 UI 保持响应；失败给可读错误且不改变原 TUI 状态。
2. **DUI10-2 sudo 读取与认证**：sudo 模式通过固定 argv 的 CLI `docker ps -a --no-trunc --size --format json`（`sudo` 非交互优先 `-n`，`LC_ALL=C`）读取，不经 shell、不拼接用户输入；若返回需要密码，转入既有 AskPass 密码输入模式（取消干净中止、状态不变）；确认后经 `sudo -A` + `rvifm --askpass` 在后台读取。非 Unix 平台给可读不支持提示。合并模式任一来源失败返回可读错误，不产生半合并列表。
3. **DUI10-3 JSON 解析与来源字段**：兼容 Docker/Podman 的 JSON 数组与逐行 JSON，解析容器 ID、名称（去前导 `/`，缺失回退短 ID）、镜像、状态（映射 `●`/`○`/`◌`）、创建时间、可写层大小（不可得 `—`）；每个条目携带来源 `Regular` / `Sudo`。解析失败给可读错误（不 panic）。
4. **DUI10-4 来源标识与状态保持**（状态列位置由 DOCKER-UI-11 修订为对齐目录列表的固定 2 字符列）：`sudo` 与 `merge` 模式在容器列表状态列显示来源标识 `U`（常规/当前用户）或 `S`（sudo/root），不只靠颜色；常规模式来源列为空；来源随条目贯穿搜索/过滤/复制/预览态列表/`DockerDormant`/`docker_return` 返回列表保持；合并列表保留两套来源顺序。
5. **DUI10-5 来源边界与安全**（访问边界由 DOCKER-UI-11 修订为 sudo 来源对齐常规访问）：`sudo` 来源条目在 DOCKER-UI-10 支持列出、搜索/过滤与复制（`yy`/`yc`/`yn`/`yf`）；进入容器、详情预览 `w`、日志 `L`、shell `s`、停止/重启/删除确认按 DOCKER-UI-11 对齐常规来源，不误操作常规侧同名容器。
6. **DUI10-6 回归与文档**：解析/模式参数/后台加载与 AskPass 密码流/来源标识渲染/来源保持/来源边界回归；同步 DOCKER-CONTRACT、ACCEPTANCE §262、NOTES/TASKS/STATE/PLAN、GUIDE 与 help.txt；L0 全过。

**SIMPLIFIED**：三种模式仅通过 `:docker` 命令参数选择，不新增配置项或 CLI 启动参数；sudo 列表走 CLI 而非 rootful API socket；合并列表不去重；不新增后台守护进程。

**OUT_OF_SCOPE**：自动探测/切换 rootless/rootful socket；Windows 提权读取；容器列表排序模式（sudo 来源访问对齐见 DOCKER-UI-11）。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §262 验证。

## DOCKER-UI-11 — sudo 来源容器对齐常规访问与状态列对齐（2026-12-27 用户反馈；见 DOCKER-CONTRACT §10.1/§10.10 / NOTES 同名节）

**来源**：用户反馈 DOCKER-UI-10 对 sudo 来源容器只读拦截体验不一致（已 sudo 授权后应支持后续相同访问）；来源标识 `S` 未对齐目录列表状态列；Docker 容器执行状态也应放在状态列。

**MUST**

1. **DUI11-1 sudo 容器 VFS 后端**：新增 `SudoDockerFs`（remote 前缀 `sudo-docker:<name>`）实现 `RemoteFs`，对齐 `DockerFs` 的文件浏览/读取/元数据/写入/范围写/创建/重命名/删除/trash/预览副本/截断与只读语义：运行中优先 `sudo -n docker exec`（GNU find `-printf` → BusyBox `stat` 回退），失败或容器未运行回退 `sudo -n docker cp <container>:<path> -` tar 流（上限/截断同现有 `LIST_CAP`/`PREVIEW_LIMIT`/`UNDO_MAX_BYTES`）；上传走 `sudo -n docker cp - <container>:<parent>`；非运行容器只读；不经 shell、不提升 rvifm 主进程、不启动 root 守护进程/socket。
2. **DUI11-2 sudo 来源后续操作对齐**：`sudo` 来源条目进入容器、文件预览/目录预览/上传/删除撤销、`w` 详情预览（sudo `docker inspect`/日志）、`L` 日志（外部窗口与内嵌快照）、`s` shell、`dd`/`S`/`R` 操作均按来源走 sudo CLI，与常规来源体验一致；移除 DOCKER-UI-10 的 sudo 只读拦截；依赖已认证的 sudo 凭据缓存（过期返回可读提示引导重新 `:docker sudo/merge` 或 `sudo -v`），不把密码写入磁盘/日志/状态栏。
3. **DUI11-3 状态列对齐**：容器列表列布局对齐目录列表：行首留白 + 容器图标 + 名称按 `list_name_budget`/`list_date_format` 同源预算填充，随后在目录列表同一状态列位置渲染固定 2 字符状态列（`sudo`/常规布局一致，窄栏/属性列开关遵循目录列表同源规则）；状态列左字符为容器执行状态（运行中 `●` 绿、已停止 `○` 灰、其它 `◌` 黄，不只靠颜色），右字符为来源标识（常规模式空格；`sudo`/`merge` 模式 `U` 常规 / `S` sudo）；随后为同源大小/日期属性列；不改变容器列表标题、搜索、吸引焦点/驻留行为。
4. **DUI11-4 回归与文档**：新增回归覆盖 sudo 后端构造/命令不含 shell 前缀/预览副本/详情 inspect 解析/操作参数、列布局状态列位置与执行状态/来源标识、移除只读边界与路由；既有 DOCKER-UI-10 解析/模式/AskPass、DOCKER-UI-6/7/8/9 回归不退化；同步 DOCKER-CONTRACT、ACCEPTANCE §263、NOTES/TASKS/STATE/PLAN/GUIDE/help；L0 全过。

**SIMPLIFIED**：sudo 来源容器使用每操作 `sudo -n docker` CLI（依赖 sudo 凭据缓存，不存储密码）；sudo 来源路径显示 `sudo-docker:<name>:/path` 以区分常规同名容器；sudo 预览 stats 可缺失显示 `—`，不阻断详情预览。

**OUT_OF_SCOPE**：自动延长 sudo 凭据、保存 sudo 密码、rootful API socket 守护进程、修改 Docker/Podman 配置、Windows sudo。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §263 验证。

## DOCKER-PREVIEW-ALIGN — 合并远端/归档预览等待展示层（2026-12-28 用户采纳；见 VIEW-CONTRACT §7/§9、DOCKER-CONTRACT §10.4/§10.8、ARCHIVE-CONTRACT §8.1、NOTES「CONFIRM-DOCKER-PREVIEW-PLACEHOLDER」）

**来源**：用户质询 Docker 预览「预览准备中…」是否与目录列表预览对等、是否多余一层、属历史遗留还是远端较慢；评估判定为设计行为但展示层不对等，用户采纳「合并等待展示层」。

**MUST**

1. **DPA-1 远端/归档文件等待期与本地同源**：临时副本未就绪或当前焦点逻辑 key 不匹配时，不再渲染无边框的独立「预览准备中…」占位；改为与本地预览同源的 `render_view_box`（逻辑标题 `{remote}:{full}` / `{host}:{member}` + 方框边框）与元数据面板（VIEW-CONTRACT §9 三段布局），字段来自父目录已加载的 `FileItem`（size/mtime/权限/MIME；无值显示 `—`），不调用远端、不读文件内容；就绪后同区域切换最终渲染（图片进入解码态→图像），不残留等待文案。
2. **DPA-2 远端目录等待期与目录预览同源**：远端目录条目快照未就绪或 key 不匹配时，沿用最终渲染的无边框逻辑标题行 + VIEW-CONTRACT §7 的 `<spinner> 加载中…`（`animations=false` / `NO_COLOR` 退化为 `[⋯] 加载中…`），不显示「预览准备中…」。
3. **DPA-3 后台预取与键门控不变**：DOCKER-UI-9 的防抖、后台读取、同 key 在途去重、按 tab+逻辑 key 丢弃过期结果与临时副本清理均保留；渲染层与 `preview_target()` 仍不得显示 key 不匹配的旧快照/旧副本/旧 viewer；本地物理预览与「无可预览内容」分支不变。
4. **DPA-4 回归与文档**：更新既有等待占位 TestBackend 回归并新增等待期元数据/加载提示断言；同步 VIEW-CONTRACT/DOCKER-CONTRACT/ARCHIVE-CONTRACT/SPEC/ACCEPTANCE/NOTES/TASKS/STATE/PLAN；L0 全过。

**SIMPLIFIED**：等待期元数据仅取父目录已加载条目，不额外请求远端 `stat`，不新增配置项或模式。

**OUT_OF_SCOPE**：删除后台预取/临时副本/key 门控；让渲染线程同步访问远端；改变本地目录/普通文件预览链路或目录列表无边框样式。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §264 验证。

## DOCKER-UI-12 — 容器预览边框统一与列表搜索/过滤/状态色对齐（2026-12-28 用户反馈；见 DOCKER-CONTRACT §10.1/§10.2/§10.4/§10.8、VIEW-CONTRACT §7、NOTES 同名节）

**来源**：用户 2026-12-28 实测四项：① `:docker` 目录预览应有边框标识「预览」，与普通目录预览统一样式，未就绪也在边框中显示；② 容器列表绿色状态圆球在高亮行变为黑色，应保持绿色以准确体现状态；③ 容器列表 `/` 检索未对齐目录列表（输入未高亮并定位匹配项，不支持 `n/N` 导航）；④ 容器列表 `=` 过滤未对齐目录列表。

**MUST**

1. **DUI12-1 远端目录预览统一样式**：容器/远端目录 `w` 预览（含条目快照未就绪等待态、空目录）统一使用 `render_view_box`（逻辑标题行 + 方框边框），内容仍按目录列表样式渲染（行首留白、图标、目录尾 `/`、类型着色、属性列/名称预算、窄屏 detail、截断提示）；取代 DOCKER-UI-8 / DOCKER-PREVIEW-ALIGN 中远端目录「无边框」边界；文件等待态元数据面板与就绪切换保持 DOCKER-PREVIEW-ALIGN。
2. **DUI12-2 高亮行状态列保色**：容器列表高亮行的执行状态图标（`●` 绿 / `○` 灰 / `◌` 黄）与来源标识（`U` 青 / `S` 品红）保持各自状态色，不得被整行反显吞成黑色；其它列的高亮/反显语义不变。
3. **DUI12-3 `/` 搜索对齐目录列表**：S1 输入期不缩减列表，按 smart-case 子串实时高亮匹配片段、从进入前光标环绕定位首个匹配（incsearch），输入行复用 `search_input_spans`；Enter 提交保留匹配位置；Esc 取消并恢复搜索前光标；`n`/`N` 在完整容器中环绕导航下一个/上一个匹配（无活动搜索给可读提示）；匹配口径沿用容器名 + 镜像名。
4. **DUI12-4 `=` 过滤对齐目录列表**：输入期实时过滤（glob `*`/`?` 与子串同 `filter_matches`，按容器名 + 镜像名），光标定位在首个/当前可见项；Esc/Ctrl-C 取消过滤并尽量按容器名恢复原高亮条目；输入行与状态栏与目录列表同源（`=query` 前缀 + `[cur/total]`）；与 `/` 搜索状态互不干扰。
5. **DUI12-5 回归与文档**：TestBackend/纯函数回归覆盖以上四项与既有 docker 列表/预览回归不退化；同步 DOCKER-CONTRACT、VIEW-CONTRACT、SPEC、ACCEPTANCE §265、NOTES/TASKS/STATE/PLAN；L0 全过。

**SIMPLIFIED**：不新增配置项或独立模式；远端目录预览仍为只读快照（不交互/不选行）；不缓存多份远端预览。

**OUT_OF_SCOPE**：改变普通目录列表的预览/搜索/过滤行为；Docker 容器列表以外的列表；让渲染线程同步访问远端。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §265 验证。

## DOCKER-UI-13 — 容器列表三态模式与搜索/过滤输入修复（2026-12-28 用户实测；见 STATUSLINE-CONTRACT §3、DOCKER-CONTRACT §10.2、NOTES 同名节）

**来源**：用户实测 DOCKER-UI-12-1/12-2 通过；搜索/过滤仍不对齐：要求显式三态 `DOCKER NORMAL` / `DOCKER SEARCH` / `DOCKER FILTER`；`/` 搜索模式下 `j/k` 被截获为导航导致无法输入；`=` 过滤顶部标题出现 `=query` 且无法输入内容。

**MUST**

1. **DUI13-1 三态模式名与标题边界**：状态栏左段 badge 按容器列表状态显示 `DOCKER NORMAL`（Off/Normal）、`DOCKER SEARCH`（Input）、`DOCKER FILTER`（FilterInput/Filtered）；模式名只出现在状态栏 badge，不写入顶部标题。`=` 过滤态顶部标题保持 `docker://` 并附目录列表同源的 `[filter: query]` 标记，`=query` 仅显示在状态栏中段。
2. **DUI13-2 `/` 搜索输入修复**：`DOCKER SEARCH` 中所有可打印字符（含 `j/k/n/N/h/l` 等）全部输入查询词并触发 incsearch；仅 `Enter`（提交保留匹配→`DOCKER NORMAL`）、`Esc`/`Ctrl-C`（取消恢复原光标）、`Backspace`、`Tab` 与方向键为控制键；`n/N` 匹配导航在提交后的 `DOCKER NORMAL` 执行；标题栏维持下划线 `/query▋` 输入行。
3. **DUI13-3 `=` 过滤输入修复**：`DOCKER FILTER` 中字符/退格真正编辑 `FilterInput.query`，输入期按 glob/子串实时过滤并定位可见项；`Enter` 提交、`Esc`/`Ctrl-C` 清除并按容器名恢复高亮；状态栏中段显示 `=query [cur/total]`。
4. **DUI13-4 回归与文档**：TestBackend/状态回归覆盖三态 badge、`j/k` 可输入、`=` 可输入、标题 `[filter: …]` 与 `=query` 不出现在顶部；同步 STATUSLINE/DOCKER-CONTRACT、SPEC、ACCEPTANCE §266、NOTES/TASKS/STATE/PLAN；L0 全过。

**SIMPLIFIED**：不拆出新的全局 `InputMode` 变体；三态由 `DockerSearchState` 投影到状态栏 badge 与按键分派。

**OUT_OF_SCOPE**：改变普通目录列表的 SEARCH/FILTER 行为；改变 DOCKER-UI-12-1/12-2 已通过项。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §266 验证。

## DOCKER-UI-14 — 容器列表排序（`S`）与操作键位/确认弹窗对齐（2026-12-28 用户反馈；见 DOCKER-CONTRACT §10.2/§10.6/§10.7、NOTES 同名节）

**来源**：用户要求 docker normal（`DockerSelect`）的 `S` 对齐目录列表排序（extension 改用镜像 image 名称排序），评估 `R` 是否也对齐目录列表重命名，重排重启/停止键位使其符合 vifm 习惯，并修复重启/停止确认弹窗临时隐藏容器列表。

**MUST**

1. **DUI14-1 `S` 排序对话框对齐目录列表**：`DockerSelect` 常规态按 `S` 打开排序对话框（不修改全局 `Keymap`/`SortDialog`）；交互与目录列表同源（`j`/`k`/`↑`/`↓` 选字段、`Space` 切升降序、`Enter` 或字母键直接应用、`Esc`/`Ctrl-C` 取消）；四字段为 `name`（容器名）、`mtime`（Created）、`size`（SizeRw）、`image`（镜像名，**取代目录列表的 extension**，`i`/`I` 直选并兼容 `e`/`E` 位置键）；排序保存在 `DockerListState`，搜索/过滤/操作结果/驻留恢复后保持；平手按容器名升序，未知 SizeRw 视为 0。
2. **DUI14-2 停止/重启键位与 `R` 评估落地**：`S` 归还排序；停止容器绑定 `ds`（保留确认），重启容器绑定 `dr` 并保留 `R` 单键别名（保留确认），`dd` 停止并删除不变；`d` 待决前缀与数字前缀/超时语义与既有 `dd` 同源；`R` 重命名经评估**不实现**（单条目 `docker rename`、无批量语义、容器名是外部标识），结论记入 `NOTES.md`。
3. **DUI14-3 确认弹窗不隐藏容器列表**：`DockerConfirm`（`dd`/`ds`/`dr`/`R`）与容器排序对话框渲染前先绘制锚定栏容器列表，弹窗仅 `Clear` 自身矩形（与目录列表删除确认/排序对话框同源），列表在弹窗外保持可见；取消或失败后列表/光标/滚动/搜索状态与操作前一致；关闭 deferred `DOCKER-UI-5-4`。
4. **DUI14-4 回归与文档**：TestBackend/纯函数回归覆盖排序四字段与 image 取代 extension、排序保持、确认弹窗容器列表可见、`ds`/`dr`/`R` 键位；同步 `DOCKER-CONTRACT`、`SPEC`、`ACCEPTANCE` §267、`NOTES`/`TASKS`/`STATE`/`PLAN`/`GUIDE`/`help.txt`；L0 全过。

**SIMPLIFIED**：不新增全局 `Action`/`SortField` 变体、不新增配置项；容器排序为会话内状态（不跨 `:docker` 重载持久化）；不做 `docker rename` 与批量重命名对话框。

**OUT_OF_SCOPE**：修改普通目录列表排序/重命名行为；容器名写操作；改变全局键位或用户 TOML 绑定。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §267 验证。

## DOCKER-UI-15 — 容器列表状态栏右段与加载默认排序继承（2026-12-28 用户反馈；见 STATUSLINE-CONTRACT §4、DOCKER-CONTRACT §10.1/§10.11、NOTES 同名节）

**来源**：用户反馈 `:docker` 容器列表为焦点栏时，状态栏仍显示加载前的目录列表信息与目录排序；并要求加载时默认排序继承目录列表排序规则、不做持久化。

**MUST**

1. **DUI15-1 容器列表状态栏右段**：`DockerSelect` 右段改为容器列表信息——当前高亮容器的 `容器名 (镜像名)`（同源名称预算裁剪）、`SizeRw`（未知 `—`）、`Created`（同源日期格式）、当前容器排序指示与 `[cur/total]`；空结果仅显示排序指示与 `[0/0]`；不再显示加载前目录文件的名称/大小/日期/权限/owner/目录排序。排序指示用 DOCKER-UI-14 字段标签 `name↑/↓`、`mtime↑/↓`、`size↑/↓`、`image↑/↓`，无显式排序 = `name↑`。中段常规态置空去重，搜索/过滤态保留 `/query [cur/total]` / `=query [cur/total]`；三态 badge 不变。
2. **DUI15-2 加载默认排序继承、不持久化（2026-12-28 由 DOCKER-UI-16 修订：不再继承所在栏目录排序，改为固定默认 `name↑`；`docker_return` 会话内保序与不持久化保持）**：`:docker`（含 regular/sudo/merge）后台加载就绪时，读取**当前焦点目录 pane** 的排序 `tab.focused_sort()`（缺省 `name↑`），映射 `Name`/`Natural`→`Name`、`Mtime`→`Created`、`Size`→`Size`、`Ext`→`Image` 并保留 `desc`，先按该规格排序容器再写入 `DockerListState.sort`（`merge` 保持常规组在前、sudo 组在后，**各组内**按该规格排序，不改 DOCKER-UI-10 分组顺序）；`S` 对话框初始高亮/方向随之统一。`h` 从容器根返回列表时在 `Tab.docker_return` 内存中保留本次排序（会话内，不落盘）；重新 `:docker` 重新继承当时焦点目录排序。
3. **DUI15-3 回归与文档**：TestBackend/纯函数回归覆盖右段容器信息与排序指示、不泄漏目录条目、默认排序映射与继承、`docker_return` 保序；同步 STATUSLINE-CONTRACT/DOCKER-CONTRACT/SPEC/ACCEPTANCE §268/NOTES/TASKS/STATE/PLAN/GUIDE/help；L0 全过。

**SIMPLIFIED**：不新增配置项、CLI 或持久化（config.toml / 会话 / redb 均不写）；`Natural` 映射到 `Name`（容器名无自然序比较器）；`sudo`/`merge` 来源标识仍由列表状态列承担，状态栏右段不重复显示。

**OUT_OF_SCOPE**：改变目录列表排序/状态栏；改变全局 `Keymap`/`SortDialog`；容器排序跨重启或跨 `:docker` 重载持久化。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §268 验证。

## DOCKER-UI-16 — 容器列表默认排序回归与名称层次化显示（2026-12-28 用户反馈；见 DOCKER-CONTRACT §10.1/§10.11、NOTES 同名节）

**来源**：用户反馈排序不持久化则不必继承所在栏目录排序，仅打开容器列表后同步状态栏排序信息；容器名突出、镜像名灰度；停止容器名称比运行中略降一档亮度以区分。

**MUST**

1. **DUI16-1 默认排序回归 `name↑`**：撤销 DOCKER-UI-15-2 的目录排序继承，`:docker`（regular/sudo/merge）加载固定默认 `name↑`（`SortSpec { field: Name, desc: false }`），并同步状态栏右段容器排序指示；`S` 对话框与 `DockerListState.sort` 保持会话内可用；`Tab.docker_return` 保留会话内 `S` 排序，`h` 返回不丢序；不做持久化。`merge` 仍保持常规组在前、sudo 组在后（各组内按当前排序）。
2. **DUI16-2 名称层次化显示**：容器列表行内 `容器名 (镜像名)` 拆为两段 Span——容器名用正常/行高亮语义，镜像名灰度（DIM + 灰），突出容器名；**已停止容器名称比运行中容器名称略降一档亮度**（`Modifier::DIM`，不做整行全灰度），运行中容器名保持常规前景；`/` 搜索匹配高亮、状态列执行状态色与来源 `U`/`S` 保色、窄栏截断预算、焦点行反显对比度均不退化。
3. **DUI16-3 回归与文档**：TestBackend/纯函数回归覆盖默认 `name↑` 不随目录排序变化、`docker_return` 保序、名称/镜像/停止态样式层次，以及既有 DOCKER-UI-12/13/14/15 回归；同步 DOCKER-CONTRACT/SPEC/ACCEPTANCE §269/NOTES/TASKS/STATE/PLAN/GUIDE/help；L0 全过。

**SIMPLIFIED**：不加配置项、不改目录列表渲染；停止态区分仅作用于名称亮度，状态图标 `●/○/◌` 与来源标识承担主要状态语义。

**OUT_OF_SCOPE**：容器排序持久化；整行灰度化；改变 `S` 排序对话框与状态栏布局。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §269 验证。

## DOCKER-HARDEN-1 — exec 读取统一 dd 与归档截断提示可读化（2026-12-28 审查采纳；见 DOCKER-CONTRACT §2/§4、NOTES 同名节）

**来源**：对 `src/remote/docker.rs` 的审查建议中采纳两项低风险改进；`split("0")` / `list_exec` 冗余回退 / `sudo` Locale 三项核实为误报，批量撤销合计口径暂不采纳（见 NOTES）。

**MUST**

1. **DH1-1 `read_exec` 复用 `dd`**：`DockerFs::read_exec` 与 `SudoDockerFs::read_exec` 统一调用各自 `read_range_exec(path, 0, (PREVIEW_LIMIT + 1) as u64)`，移除 `head -c` 依赖，与 `read_range_exec` 同源；预览上限与二进制安全语义不变。
2. **DH1-2 截断提示可读化**：`read_archive_cap` 在 `download_tar` 截断时返回包含上限值（MiB）与可操作建议的提示（如「文件超过预览副本上限 (16 MiB)，无法生成预览副本，仅显示元数据」），取代笼统的「归档副本被截断」；不改变 `PREVIEW_LIMIT`/`PREVIEW_COPY_LIMIT` 与返回值类型。
3. **DH1-3 回归与文档**：纯函数/状态回归覆盖 `read_exec` 上限与截断提示文案；同步 DOCKER-CONTRACT/NOTES/TASKS/STATE/PLAN/ACCEPTANCE §270；L0 全过。

**SIMPLIFIED**：不引入新 crate/配置项、不改 archive 下载上限与超时策略。

**OUT_OF_SCOPE**：批量撤销上限改为整批合计或拒绝写入；`split("0")` 等已验证无误的实现；CI/release。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §270 验证。

## HELP-VIM — `:help` 对齐 view 模式导航与 Esc 两段语义（2026-12-21 用户确认；见 NOTES「HELP-VIM」）

**来源**：HELP-UX 人工验证通过后，用户要求 `:help` 对齐 vim/view 模式：`gg` 到顶部、`G` 到底部、显示当前行数/总行数；且 `n/N` 循环后 `Esc` 直接退出，应为先清空搜索高亮、再按 `Esc` 才返回。

**MUST**

1. **HELP-VIM-1 `gg`/`G` 导航**：`HelpView` 中 `gg`（两键序列，首个 `g` 待决）跳正文顶部（scroll=0）；`G` 跳到底屏（scroll = 总行数 − 视口高度，钳制 ≥0，保证末行可见，与 VIEW-CONTRACT §3 预览 `G` 同源）；`j/k` 既有滚动不变；`g` 待决期间其它键取消待决并按原语义处理。
2. **HELP-VIM-2 位置计数**：`HELP` 状态栏右段显示位置（DIM，样式与其它状态栏 N/M 同源）：无搜索 `{scroll+1}/{总行数}`；搜索生效（输入中或已提交）`{当前匹配序号}/{匹配行总数}`（无匹配 `0/0`），对齐 VIEW-CONTRACT §5 预览区三态。右段不再留空（取代 HELP-UX MUST 2 的“右段留空”；同步 STATUSLINE-CONTRACT §3/§4）。
3. **HELP-VIM-3 `Esc` 两段语义**：`HelpView` 搜索生效（含 `n/N` 循环后）时 `Esc` 先清除搜索词、当前匹配与高亮并保留滚动位置；再次 `Esc` 才返回列表。`g` 待决时 `Esc` 仅取消待决。`q` 始终返回列表；`HelpSearch` 中 `Esc` 维持“取消输入并清除搜索态”。
4. **HELP-VIM-4 回归与文档同步**：新增/更新 `TestBackend` 回归：`gg`/`G` 边界、状态栏右段三态计数、Esc 两段与 `q` 直退、`g` 待决取消；同步 `help.txt` 的 `:help` 使用说明、STATUSLINE-CONTRACT、ACCEPTANCE §232 与 STATE/NOTES/PLAN；L0 全过。真实终端复验为人工 deferred。

**SIMPLIFIED**：不加入 `Ctrl-u/Ctrl-d`、行号跳转、gutter 行号或章节折叠；位置计数仅为状态栏右段文本，不改变 `HelpView`/`HelpSearch` 既有模式名与其余键位。

**OUT_OF_SCOPE**：帮助内编辑、超链接、执行命令、改变 `:help` 入口与打开方式；不新增 crate/配置项。

**执行顺序**：HELP-VIM-1 → HELP-VIM-2 → HELP-VIM-3 → HELP-VIM-4。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §232 验证。

## RECENT — `:recent` 收敛为 `o` 面板的 Recent 排序模式（2026-12-21 用户确认；审计发现未落地后补执行；见 FRECENCY-CONTRACT §10 / NOTES「RECENT 审计」）

**MUST**

1. **RECENT-1 契约更新**：FRECENCY-CONTRACT 增加 SortMode 定义（Frecency | Recent）、`M` 切换键、`:recent` 同面板定位；STATUSLINE-CONTRACT 增加 `RECENT SEARCH/NORMAL/VISUAL/VIEW` 映射。
2. **RECENT-2 面板 SortMode 与 `M` 切换**：`o` 面板（`FrecencyPane`）增加 SortMode 状态；S2（Normal）`M` 切换，S1（Search）下 `M` 仍为输入字符；`:recent` 以 Recent 模式打开同一面板，不重复实现 UI；`o`/`:j`/`:J` 保持 Frecency 模式。
3. **RECENT-3 重排与光标保持**：切换排序后从同一数据源重载重排（Recent = `last_visit` 倒序），光标按路径保持在同一过滤后条目；状态栏模式名随 SortMode 映射；不改变 frecency 评分/存储与 SEARCH-CONTRACT 搜索结果排序。
4. **RECENT-4 文档与回归**：GUIDE/help/tutor/ACCEPTANCE/NOTES 同步；`TestBackend`/状态机回归覆盖 `:recent` 面板模式、`M` 切换（Normal/Search）、顺序差异、光标保持、状态栏模式名；L0 全过。

**SIMPLIFIED**：SortMode 仅面板会话态，不持久化、不新增配置；`:recent` 不保留旧独立浮层入口；帮助/命令补全文案沿用既有命令名。

**OUT_OF_SCOPE**：改变 frecency 评分公式/存储/写入入口；搜索/查找结果按时间排序；新增用户配置项。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §234 验证。

## POPUP-UX — 弹出界面不遮挡原内容 + 圆角焦点边框（2026-12-21 用户确认；见 OVERLAY-CONTRACT / NOTES「POPUP-UX」）

**来源**：用户要求：弹出界面不要遮挡其内容之外的目录列表等原内容，为防止内容混淆增加焦点颜色的圆角边框（评估可行性与一致性），至少发现一处；并点名右键上下文菜单不遮挡边框外原内容、Ctrl-G 文件信息改为居中弹窗（全屏浪费）。

**MUST**

1. **POPUP-UX-1 契约与审计**：建立 `docs/OVERLAY-CONTRACT.md` 规则（OV-1..OV-5：不遮挡、圆角焦点边框、单一几何、自身不透明、全屏例外）；审计局部覆盖层并至少记录一处违反（上下文菜单整帧清屏）。
2. **POPUP-UX-2 上下文菜单**：右键菜单只 `Clear`/绘制自身矩形，边框外目录列表保持可见；圆角 + 焦点色边框；鼠标命中几何不变。
3. **POPUP-UX-3 Ctrl-G 文件详情**：由全屏改为居中弹窗（按正文行数定高、宽度钳制），只清自身矩形，圆角 + 焦点色边框；内容完整可读。
4. **POPUP-UX-4 回归与文档同步**：更新渲染回归（背景保留、圆角、居中）、ACCEPTANCE §235、TASKS/STATE/NOTES/PLAN；L0 全过。

**SIMPLIFIED**：只统一局部覆盖层的边框外观；不改全屏视图与确认弹窗的既有语义；不新增 crate/配置项。

**OUT_OF_SCOPE**：重做全部弹窗布局、自定义边框绘制、鼠标拖拽弹窗。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §235 验证。

## ARCHIVE-PREVIEW-2 — 归档 VFS 内恢复成员预览（2026-12-21 用户决策 A；取代 PVIEW-4；见 ARCHIVE-CONTRACT §8.1 / NOTES「ARCHIVE-PREVIEW-2」）

**来源**：用户质询「归档内不支持预览」是否契约变更；确认为 PVIEW-4（2026-12-16）的有意变更后，用户选择方案 A：归档文件被预览时仍保持 VFS 成员列表、不启查看器；但通过 `l/Enter` 进入归档 VFS 后应再次支持预览。同时确认 `yyp` 解压保持可用。

**MUST**

1. **成员预览恢复**：`Location::Archive` 内 `w`/`:view` 重新开启查看器；光标停留成员时按防抖提取**单个**成员临时只读副本（流式落盘，登记 `temp_opens`）并走既有预览链；切换成员或离开归档清理缓存。
2. **只允许一层归档**：成员本身是嵌套归档（`archive_member_preview_allowed` 为 false）时不提取、不预览，保持 VFS 列表并可用 `l/Enter` 进入。
3. **归档文件预览不变**：物理目录中光标停在归档文件时，预览仍为成员列表/元数据，不启动查看器。
4. **`yyp` 解压保持**：归档内 `yy` → `p/P` 继续解压到焦点 pane 物理目录（流式，不受 64MB 内存护栏约束）。
5. **64MB 护栏口径**：64MB 仅限制把成员整体读入内存（如测试/整体 `read`），不限制流式解压/临时副本；预览使用流式临时副本。

**SIMPLIFIED**：不做多层嵌套归档预览；不做预览内归档成员搜索。

**OUT_OF_SCOPE**：改变归档打开阈值、撤销/存储语义、64MB 内存护栏本身。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §236 验证。

## DOCKER-UI-17 — 容器名称与镜像名配色调优（2026-12-28 用户反馈；见 DOCKER-CONTRACT §10.1、NOTES 同名节）

**来源**：用户实测 DOCKER-UI-16-2 后反馈「镜像名灰度太暗」；要求运行中容器名称加颜色、未运行低亮度颜色、镜像名调高亮度。

**MUST**

1. **DUI17-1 名称/镜像亮度层次**：运行中容器名称使用醒目前景色（主题高亮/绿色系，不只靠状态图标）；已停止容器名称用较低亮度颜色但保持可读（比运行名称暗一档，非全灰度）；镜像名灰度上调一档（高于 DOCKER-UI-16-2 的 `DarkGray`+`DIM`，用 `Color::Gray` 或同源主题次前景，保留与容器名的主次差）。
2. **DUI17-2 保色与回归**：焦点行 `REVERSED` 下不产生黑底黑字或低对比；`/` 搜索匹配高亮、状态列 `●/○/◌` 与 `U/S` 保色、窄栏截断预算不退化；TestBackend 回归覆盖三类文本前景/修饰差异；同步 DOCKER-CONTRACT §10.1、SPEC/ACCEPTANCE §271、NOTES/TASKS/STATE/PLAN；L0 全过。

**SIMPLIFIED**：不新增配置项；颜色取主题/16 色固定梯度，不引入新依赖。

**OUT_OF_SCOPE**：改变列表内容、排序、状态列布局或全局主题引擎。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §271 验证。

## MATCH-HILITE-1 — 当前焦点匹配高亮全局统一契约（2026-12-28 用户要求；见 VIEW-CONTRACT / SEARCH-CONTRACT / NOTES 同名节）

**来源**：用户要求「当前焦点的匹配高亮应区别于其它匹配项高亮」，涵盖 VIEW 文本/`.md` 预览 `/` 搜索与 `:grep` 搜索匹配项，采用全局统一方案。

**MUST**

1. **MH1-1 统一高亮契约**：所有带搜索匹配高亮的视图统一两级语义——**当前焦点匹配** = 黄底黑字 + `BOLD`（并保留当前行 `▶`/反显指示）；**其它匹配** = 黄底黑字（无 BOLD）；焦点行整行反显时不得把匹配片段吞成黑块。
2. **MH1-2 覆盖范围**：VIEW 文本/Markdown 查看器 `/` 搜索、`:grep` 结果（折叠文件层与展开匹配行层）、`O`/`:find` 结果、`o` frecency 搜索、目录列表 `/` 搜索与 Docker 容器列表 `/` 搜索共用同一 `Style` 构造函数；更新 VIEW-CONTRACT §3、SEARCH-CONTRACT §4、STATUSLINE-CONTRACT（不改模式名）。
3. **MH1-3 回归与文档**：TestBackend 回归断言当前焦点匹配 style 含 `BOLD`、其它匹配不含 `BOLD`、匹配文本保持可读；同步契约/SPEC/ACCEPTANCE §272/NOTES/TASKS/STATE/PLAN；L0 全过。

**SIMPLIFIED**：不新增配置项；颜色沿用既有 `Black`/`LightYellow`，仅以 `BOLD` 与焦点行指示区分层级。

**OUT_OF_SCOPE**：改变搜索匹配算法（smart-case / glob）、n/N 导航、或引入多色匹配分级。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §272 验证。

## SEARCH-ALIGN-1 — `o`/`O`/`:find` 对齐目录列表（2026-12-28 用户反馈；见 SEARCH-CONTRACT §4 / LIST-CONTRACT.md / NOTES 同名节）

**来源**：用户要求 `o` / `O` / `:find` 整体样式与操作习惯尽量与目录列表一致；明确列出鼠标点击、多选、删除确认、`e` 编辑等待对齐项；**操作键全表须经用户确认后再实现 `e` 编辑等扩展绑定**。

**MUST**

1. **SA1-1 鼠标点击对齐**：`o`（frecency 面板）、`O`/`:find`（LiveFind 结果）、目录列表统一——单击未聚焦行高亮选中并同步预览，再次单击已聚焦行（或双击）执行跳转；修正 `o` 面板当前首击即跳转的行为；更新 SEARCH-CONTRACT §4.8。
2. **SA1-2 Normal 多选与删除确认对齐**：核对并对齐 `v`/`t`/`J`/`K` 在 LiveFind S2 与目录列表的语义；多选删除复用目录列表同一 `render_confirm`（j/k 导航、右侧滚动条、选中条目数），修正 `ConfirmLiveFindDelete` 确认/取消后应返回结果视图而非直接 Normal、并钳制 cursor 到 `paths.len()-1`；更新 SEARCH-CONTRACT §4.7b。
3. **SA1-3 操作键全表确认后对齐 `e`/`gi`/`s`（2026-12-29 用户已确认键表）**：S2 搜索结果 Normal 仅新增 `e` 编辑（新窗口优先，无复用器回退当前 pane `$EDITOR`）、`gi` 基于当前文件/文件夹向上查找 git 仓库并启动 git TUI（新窗口优先）、`s` shell（新窗口优先，起始目录取当前结果所在目录）；其余候选键不开放。同步 SEARCH-CONTRACT 状态 × 按键矩阵。
4. **SA1-4 回归与文档**：TestBackend/状态回归覆盖鼠标两击行为、多选与确认返回、已确认的键位与四项 FIX；同步 SEARCH-CONTRACT/LIST-CONTRACT/SPEC/ACCEPTANCE §273/NOTES/TASKS/STATE/PLAN/GUIDE/help；L0 全过。
5. **FIX-SA1-1 鼠标两击执行跳转并退出**：`O`/`:find` 结果行再次单击（含双击第二击）执行与 `l`/Enter 同源的跳转，并退出搜索视图回 S0（清空 `live_find`、停后台扫描、mode→Normal），不得停留在搜索面板仅显示「定位…」。
6. **FIX-SA1-2 `o` 多选删除确认统一风格**：`o` 面板多选 `d` 的确认弹窗与目录列表同源 `render_confirm`——标题含选中总数量（`⚠ 是否删除选定的 N 条记录`）、`j/k` 导航光标钳制到 `N-1`、右侧模拟滚动条 `▮`/`│`、`y`/Enter 确认、`n`/Esc 取消。
7. **FIX-SA1-3 确认弹窗不隐藏来源搜索列表**：`ConfirmLiveFindDelete` 弹窗叠加于完整的 `O`/`:find` 搜索结果列表之上，底层列表、光标与选中/tag 高亮保持可见；取消后焦点回原位置，确认后回 S2。
8. **FIX-SA1-4 大目录搜索结果性能**：`O`/`:find`/`:grep` 结果列表每帧仅构造可见行（`ListState::with_offset`），且 `preview_open=false` 时导航/多选/滚轮不读盘同步预览，保证大目录（数万条）滚动与多选不卡顿。

**SIMPLIFIED**：不修改全局 `Keymap`/用户 TOML 绑定；grep 展开匹配行层仍只读且不支持多选（对齐既有 SEARCH-4 约束）；`e` 在新窗口路径复用既有 `[ui] terminal_in_new_window` + tmux/screen 路由与标题先行机制。

**OUT_OF_SCOPE**：改变目录列表与 Visual/tag 通用行为；未经确认擅自新增或改写 S2 其它操作键；改变 `o` 面板删除的是 frecency 记录（非物理文件）这一语义。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §273 验证。

## EXT-TITLE-1 — 外部新窗口启动前设置标题（2026-12-28 用户反馈；见 NOTES 同名节）

**来源**：`gi` 打开的 tmux/screen 新窗口标题仍是 `fish`，应先设置窗口标题再调用对应功能（如 `gi` 显示 `lazygit` / `ziggity`）。

**MUST**

1. **ET1-1 标题先行**：为 `run_external_target_with_dir` 增带 `title` 的变体——tmux 走 `new-window -n <title> -c <dir> ...`，screen 走 `-t <title>`；`gi`/`gitui` 传入实际探测到的 git TUI 名（`lazygit`/`ziggity`/`gitui`），在启动命令前生效；复用器失败回退当前 pane 语义不变。
2. **ET1-2 回归与文档**：纯函数断言 tmux/screen 新窗口参数含 `-n <bin>` / `-t <bin>` 且不含 shell 注入；既有外部命令测试不退化；同步 NOTES/TASKS/STATE/PLAN/ACCEPTANCE §274；L0 全过。

**SIMPLIFIED**：不改 `terminal_in_new_window` 配置、不新增配置项；其它外部命令可沿用既有默认标题（后续按需扩展）。

**OUT_OF_SCOPE**：改变 tmux/screen 探测与挂起/恢复 IME 流程；CI/release。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §274 验证。

## PDF-OPT-1 — PDF 大小护栏取消与文本/视觉渲染修复（2026-12-28 用户反馈；见 SPEC PDF 节 / NOTES 同名节）

**来源**：① 取消「超过 64 MiB 仅预览一页」限制；② `w` 首次渲染慢，评估生成图片机制与外部工具/渲染器；③ 三份样例 PDF 无法预览，疑似有文本分支未正确渲染，改用文本组件并支持跳转/搜索快捷键。

**MUST**

1. **PO1-1 取消 64 MiB 单页/翻页限制**：移除 `PDF_PREVIEW_MAX_BYTES` 对预览页数的限制（`is_oversized_pdf` 不再把页码钳到 0、不再把 `preview_page_counts` 总页数压成 1）；每帧仍只按需渲染当前页（默认 1 页，`pdf_image_pages=2` 时 2 页），保留 `MAX_INPUT_BYTES` 作为 exprim 栅格化护栏（仅对超大输入降级文本/提示，不影响页数上限与翻页）。
2. **PO1-2 首次渲染延迟诊断与优化**：核实现有机制（pdftoppm/exprim 生成临时 PNG → `ImageEngine` 解码渲染），测量 `w` 首触耗时；评估低成本改进（pdftoppm 低 DPI 首帧、缓存/异步、是否调用本机 ImageMagick `convert`/`magick` 或更优渲染器）；**不得把 Überzug++/Chafa/ImageMagick 作为必需或编译期依赖**（AGENTS §5.5）；仅在不违反探测链（文本提取先行 → exprim → pdftoppm → mutool）且评测确有收益时落地。
3. **PO1-3 文本层 PDF 渲染修复**：三份样例（`📄 流程图和时序图.pdf`、`2611124145710003313.pdf`、`2611120449410016533.pdf`）实测 `preview_pdf` 均返回有效 `Text`（768/698/698 字节），问题在视觉分支覆盖或图像渲染；当视觉 PNG 为空/解码失败/`pdf_prefer_image` 未成功时**必须回退到 `PdfPreview::Text` 文本组件**，并支持查看器既有 `j/k`、`gg/G`、`/` 搜索、`n/N`、`:N` 跳转快捷键。
4. **PO1-4 回归与文档**：回归覆盖大 PDF（>64 MiB）不再压缩页数、文本回退与查看器快捷键、首次渲染优化不退化；同步 SPEC PDF 节/README 运行时依赖说明/ACCEPTANCE §275/NOTES/TASKS/STATE/PLAN；L0 全过；三份真实样例复验人工 deferred（PO1-M）。

**SIMPLIFIED**：不引入新 crate/编译期依赖；ImageMagick 等仅作为用户环境已存在时的可选后端候选，默认仍走既有探测链。

**OUT_OF_SCOPE**：内嵌视频播放、PDF 编辑/写入、把 `exprim` 变为默认构建依赖。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §275 验证。

## MATCH-HILITE-2 — Search / CurSearch 独立主题 token（2026-12-29 人工复验整改；见 VIEW-CONTRACT §3.3、NOTES 同名节）

**来源**：人工复验 MATCH-HILITE-1 反馈「仅首个 +BOLD、后续 n/N 跳转仍不明显」；对齐 Vim `Search` / `CurSearch` 分离设计。

**MUST**

1. **MH2-1 独立 token 与强区分**：`query_match_style(is_current)` 分别读取主题 `search` / `cur_search` token；未定义时回退 Search = 黄底黑字，CurSearch = 橙底黑字 + `BOLD | UNDERLINED`；CurSearch 必须在底色/修饰上明显区别于 Search（仅加粗不构成有效区分），主题仅定义 Search 时 CurSearch 仍须保持回退强区分。
2. **MH2-2 焦点随 n/N 移动**：VIEW 文本/`.md`、grep、o/O/:find、目录与 Docker 列表共用同一函数，当前匹配样式随 `match_line`/cursor 实时切换；TestBackend 断言跳转前后首/次匹配样式互换且背景不同。
3. **MH2-3 文档与回归**：同步 VIEW-CONTRACT / SEARCH-CONTRACT / SPEC / ACCEPTANCE §276 / NOTES/TASKS/STATE/PLAN；L0 全过。

**SIMPLIFIED**：不新增配置项；token 由用户 TOML 主题定义（opaline 命名样式 `search`/`cur_search`）。

**OUT_OF_SCOPE**：改变搜索匹配算法或模式名。

**门禁**：AGENTS §6 全量；行为按 ACCEPTANCE §276 验证。

## FIX-PDF-TEXT — 有文本 PDF 文本预览 worker 派发修复（2026-12-29 人工复验整改；见 SPEC PDF-OPT-1、NOTES 同名节）

**来源**：人工复验 PDF-OPT-1 反馈「有文本的 PDF 仍仅显示元数据」。

**MUST**：普通预览、frecency 预览与 LiveFind 预览对 `PreviewKind::Pdf` 一律派发文本后台 worker（不再限定 `pdf_image_pages == 0`），使 `special_preview` 就绪后 `render_pdf_fallback` 显示文本并支持查看器滚动/搜索/跳转；保留防抖、`PreviewSlot` 并发上限 ≤2 与 cancel 语义；回归覆盖默认 `pdf_image_pages=1` 下 PDF 文本 worker 派发与显示；同步 NOTES/TASKS/STATE/PLAN/ACCEPTANCE §277；L0 全过。**OUT_OF_SCOPE**：改变 `pdf_image_pages` 配置或视觉探测链顺序。

## FIX-PREVIEW-NAV-1 — `n/N` 视口内跳转不滚动（2026-12-29 人工复验整改；见 VIEW-CONTRACT §3.3、NOTES 同名节）

**MUST**：VIEW 文本/`.md` 查看器 `n/N` 跳转采用 sticky 视口——目标匹配行已在 `[scroll, scroll+viewport_h)` 内时不得改变 `scroll`；仅目标在视口外时做最小滚动（上越界滚到 `target`，下越界滚到 `target+1-viewport_h`）。覆盖文本与 `.md` 预览共用 `preview_nav`；回归覆盖视口内不滚动与视口外最小滚动；同步 VIEW-CONTRACT/SPEC/ACCEPTANCE §278/NOTES/TASKS/STATE/PLAN；L0 全过。

## FIX-PDF-STABLE-1 / FIX-PDF-UNIFY-1 — PDF 文本加载稳定性与统一查看器组件（2026-12-29 人工复验整改；见 SPEC PDF-OPT-1 / NOTES 同名节）

**MUST**
1. **FPS-1 稳定性**：`PreviewJobKind::Special` 结果先按 path 清 `special_pending`，再判 `generation` 丢弃；确保视觉页 worker 推进代次后文本重试用不被卡死，尤其 `📄 流程图和时序图.pdf` 可稳定加载。
2. **FPU-1 统一文本组件**：PDF 文本回退复用文本查看器同一渲染函数——行号 gutter、当前匹配 `▶`、`Highlighter::for_path` 自动语法/纯文本首行推断高亮、Search/CurSearch 两级高亮，支持 `j/k`/`gg/G`/`/`/`n/N`/`:N` 导航跳转与搜索；移除 PDF 分支「按 Enter 用系统默认程序打开pdf」非必要过渡提示文案。
3. **FPU-2 回归与文档**：TestBackend/状态回归覆盖 `special_pending` 过期代次复位与 PDF 文本行号/高亮/导航；同步 SPEC/ACCEPTANCE §279/NOTES/TASKS/STATE/PLAN；L0 全过；三份真实样例人工复验 deferred（PO1-M）。

**OUT_OF_SCOPE**：改变 PDF 视觉探测链顺序、新增必需依赖或配置项。

## SA1-FOLLOWUP-1 — `o` 面板 e/s 新窗口与多选清理对齐（2026-12-29 人工复验反馈；见 LIST-CONTRACT §3.5 / SEARCH-CONTRACT §3.1 / §3.3 / §4.6）

**来源**：人工验证 FIX-SA1-1..4 通过、`SA1-3` 的 `gi` 与 `O`/`:find` 的 `e`/`s` 通过；反馈 `o` 面板 `e` 覆盖当前窗口、未绑定 `s`、以及 `o` 退出后多选状态残留。

**MUST**
1. **SF1-1 `e` 新窗口优先全视图一致**：`o`/frecency 面板 Normal 与 Visual 的 `e`、目录列表 `Outcome::EditFile`、`O`/`:find` S2 `e` 共用同一外部编辑执行路径——`[ui] terminal_in_new_window` + tmux/screen 可用时新窗口打开 `$EDITOR`（标题先行，不覆盖 rvifm TUI），失败/无复用器回退当前 pane；`o` 面板 `e` 不关闭结果面板。
2. **SF1-2 `o` 面板 `s` shell（新窗口优先）**：起始目录取当前结果条目（文件取父目录、目录取自身，无结果回焦点目录）；tmux/screen 新窗口优先，否则回退当前 pane；与 S2 `s` 同语义。
3. **SF1-3 多选状态清理与退出重置**：`o` 面板与 `O`/`:find` S2 的 Normal `Esc` 对齐目录列表——存在 Visual 选区或 tags 时第一下 `Esc` 清空当前视图 visual/tags（留在视图，状态栏反馈消失），再按 `Esc` 关闭/退出；`o` 面板所有关闭路径（Esc、Enter/l、鼠标两击）与新开面板均清零 `state.frecency_tags`，不跨会话持有多选状态；`O`/`:find` 退出仍销毁 `live_find`（临时状态不跨搜索会话）。
4. **SF1-4 回归与文档**：TestBackend/状态回归覆盖 `e`/`s` 新窗口路由与 `o`/S2 的 `Esc` 两段式清理、frecency_tags 关闭清零；同步 LIST/SEARCH/FRECENCY-CONTRACT、SPEC、ACCEPTANCE §282、NOTES/TASKS/STATE/PLAN/GUIDE/help；L0 全过。

**SIMPLIFIED**：`gi` 在 `o` 面板既有实现保持不变；不改变 `t`/`v`/`J`/`K` 的选择语义与 `:unselect` 对目录列表的语义。

**OUT_OF_SCOPE**：新增独立「清空多选」快捷键（沿用 Normal `Esc` 两段式与 `t` 逐条切换）；改变全局 `Keymap`/用户 TOML 绑定。

## FIX-CURSEARCH-VIEW — 查看器 `n/N` 行号定位与长行水平窗口（2026-12-29 人工复验整改；见 VIEW-CONTRACT §3.3、NOTES 同名节）

**MUST**
1. **FCV-1 行号语义统一**：`preview_nav` 的 `match_index` 与 `viewer.match_line`/`lf.preview.match_line`/`pane.preview_match` 统一为**行号索引**（非匹配序号）；`n/N` 按当前行号在 `matches(lines)` 中找后/前一个匹配行并写入行号，sticky 垂直视口（视口内不滚动、视口外最小滚动）保持；文本与 `.md` 渲染行共用。
2. **FCV-2 长行匹配可见**：查看器文本渲染对超宽行按当前查询匹配位置计算水平窗口偏移，使 CurSearch 片段进入可视列（保留少量左侧上下文），不引入自动换行、不破坏 md 行号与跳转；无查询或匹配已在视口内时保持原渲染。
3. **FCV-3 回归与文档**：TestBackend/纯函数回归覆盖 `/` 后 `n/N` 行号与 CurSearch 落点一致、长行匹配水平可见、`.md` 渲染行同样有效；同步 VIEW-CONTRACT/SPEC/ACCEPTANCE §282/NOTES/TASKS/STATE/PLAN；L0 全过。

## FIX-PDF-HINT — 移除 PDF「文本层不足」过渡层（2026-12-29 人工复验整改；见 NOTES 同名节）

**MUST**：`render_preview` 对 `PdfPreview::NeedsVisual` 不再输出「[PDF 文本层不足] …」提示文案，改为中性元数据文本（同源 `file_info_text`，与 pick/等待态 METADATA 面板一致）；`w` 文本/视觉实际渲染仍由统一查看器与探测链承担；同步 SPEC/ACCEPTANCE §283/NOTES/TASKS/STATE/PLAN；L0 全过。**OUT_OF_SCOPE**：改变 PDF 探测链顺序或 `pdf_image_pages` 配置。

## FIX-FRECENCY-DEV-1 — 开发/测试构建隔离 frecency 存储（2026-12-29；见 FRECENCY-CONTRACT §8 / AGENTS §7）

**MUST**
1. **FDEV-1 隔离路径**：debug 构建（`cfg!(debug_assertions)`）的 `frecency_db_path()` 与 `events.pending` 使用独立 `frecency_data_dir()`——默认位于原数据目录同级的 `rvifm-dev`；release 构建保持 `rvifm`；`RVIFM_DATA_DIR` 环境变量可显式覆盖（供多实例/多 Agent 并行测试）。
2. **FDEV-2 契约与门禁约束**：FRECENCY-CONTRACT 红线与 AGENTS §7 明确「开发/测试不得读写生产 frecency.redb」，避免并发锁错误 `[frecency 存储打开失败: Database already open. Cannot acquire lock.]`。
3. **FDEV-3 回归**：纯函数断言 debug 路径不含生产 `rvifm/frecency.redb`、显式覆盖生效、pending 与 db 同目录；L0 全过。

**OUT_OF_SCOPE**：改变 release 构建的数据目录、redb 锁策略或 `record` 唯一写入入口语义。

## FIX-DOCKER-MERGE-1 — `:docker merge` 按容器 Id 去重（2026-12-29；见 DOCKER-CONTRACT §10.9 / NOTES 评估）

**MUST**
1. **FDM-1 去重**：`load_containers_for_mode(Merge)` 合并常规与 sudo 列表时按容器 `id`（空 ID 回退 `name`）去重，Regular 在前且优先；Sudo 仅追加常规侧没有的容器，消除 Docker 同 daemon 下的重复读取，保留 Podman rootless/rootful 独有容器与 `U`/`S` 来源标识。
2. **FDM-2 契约与回归**：DOCKER-CONTRACT §10.9「不去重」改为按 Id 去重并说明 Docker/Podman 差异；TestBackend/纯函数回归覆盖同 ID 去重与不同 ID 保留；L0 全过。

**OUT_OF_SCOPE**：改变 sudo 侧固定 CLI argv、AskPass 流程或 Dockerfile VFS/操作语义。

## FIX-CURSEARCH-OCC — 查看器按匹配出现次数计数与导航（2026-12-29 复验整改；见 VIEW-CONTRACT §3.3、NOTES 同名节）

**MUST**
1. **FCO-1 出现次数统计**：VIEW 查看器（文本与 `.md` 渲染行）搜索状态栏 `N/M` 以**匹配出现次数**为单位（同行多个匹配分别计数），当前序号为真实 occurrence 序号 `ord+1`（严禁行号 `% 匹配行数`）；`/` 提交从文件头/视口首行起定位第 1 个 occurrence。
2. **FCO-2 逐匹配导航与 CurSearch**：`n/N` 按 occurrence 逐项前进/后退（环绕），目标不匹配已在视口内时不滚动、视口外按**真实内容高度**（扣除标题与边框）最小滚动到可见；CurSearch 仅标注当前 occurrence，同一行其它 occurrence 使用 Search 样式；长行按当前 occurrence 水平移入可视列。
3. **FCO-3 回归与文档**：TestBackend/纯函数回归覆盖一行多匹配计数、`n/N` 连续 occurrence 顺序、视口外跳转与 CurSearch 落点；同步 VIEW-CONTRACT/SPEC/ACCEPTANCE §285/NOTES/TASKS/STATE/PLAN；L0 全过。

## FIX-PDF-VISUAL-WAIT — 无文本 PDF 与翻页等待态直显盲文加载（2026-12-29 复验整改；见 NOTES 同名节）

**MUST**
1. **FPV-1**：PDF `special_preview` 仅在 `PdfPreview::Text(md)` 时填充文本行；`NeedsVisual`（无文本层）不填充元数据文本。
2. **FPV-2**：PDF 视觉页首次渲染/多页翻页等待期直接显示盲文 `preview_loading_label`（与目录预览加载态同源），**不显示 `[二进制/不可读预览]` 元数据过渡层**；视觉全链确定失败时才回退元数据面板；有文本 PDF 文本视图与 `pdf_image_pages` 配置不变。
3. **FPV-3**：回归与文档同步（SPEC/ACCEPTANCE §286/NOTES/TASKS/STATE/PLAN），L0 全过；真实无文本 PDF 与翻页人工 deferred（PO1-M）。

## FIX-GREP-PERF-1 — 大目录 grep 响应性与鼠标行对齐（2026-12-29 人工反馈；见 SEARCH-CONTRACT §4 / LIST-CONTRACT）

**MUST**
1. **FGP-1 仅构造可见行**：`render_live_find` 的 grep 展开/折叠两分支与 find 分支统一按可见窗口构造 `ListItem`（`grep_groups`/行映射同源），避免大结果集每帧 O(N) 构造导致卡顿；后台 `drain` 限量与 `Esc` 快速取消保持。
2. **FGP-2 鼠标点击行对齐**：抽 `live_find_row_map(lf)`（渲染行 → filtered 下标；grep 文件层 `None`）与 `live_find_click_index`，render 与鼠标命中测试同源；grep 含文件层标题时点击激活的就是被点击的匹配项，不再错位到下方条目。
3. **FGP-3 扫描期允许切标签**：`LiveFind`（含 `scanning=true` 的「后台搜索中」）期间 `gt`/`gT`/`Ngt` 与鼠标点击标签栏可切换活动标签（切走即停止后台扫描并退出搜索视图回目标标签 Normal），不再锁死当前标签。
4. **FGP-4 回归与文档**：TestBackend/纯函数覆盖 grep 可见行、点击映射、扫描期切标签；同步 SEARCH-CONTRACT / SPEC / ACCEPTANCE §287 / NOTES / TASKS / STATE / PLAN；L0 全过。

**SIMPLIFIED**：`state.live_find` 仍为全局单份（不做 per-tab live_find 重构）；切走标签即结束当前搜索视图。

**OUT_OF_SCOPE**：改变 `:grep` 后台检索算法/上限、`Esc` 取消语义或 grep 只读边界。

## FIX-META-TAIL + FIX-VIEWPORT-H — 元数据尾部任务提示与查看器真实高度（2026-12-29 复验整改；见 VIEW-CONTRACT §9、NOTES 同名节）

**MUST**
1. **FMT-1 `▸ …` 尾部**：元数据段尾不再无条件显示 `▸ …` 静态占位；仅当当前预览目标存在执行中任务时显示 `▸ ⠋ <具体进度>`——归档索引用 `archive::indexing_hint`（如 `索引中 N% · 成员 M`），其它在途预览（viewer/special/pdf_page）显示 `⠋ 加载中…`；无任务时不显示尾部行。
2. **FMT-2 无文本 PDF 视觉首帧**：首帧等待在元数据面板尾部 `▸ ⠋ 加载中…` 直接提示，不另起纯加载过渡页；多页翻页等待仍直接显示独立盲文 `⠋ 加载中…`。
3. **FVH-1 查看器 `n/N` 真实内容高度**：使用 `viewer_content_height(state, viewport_h)`（与 `G` 同源）判定目标 occurrence 是否在视口内；视口外跳转按 `target - h/3` 定位视口首行（目标落在上 1/3，带上下文），确保长文档第 11+ 与第 20+ 匹配均可见。
4. **FVH-2 回归与文档**：TestBackend 回归覆盖无任务无尾部/有任务盲文进度、PDF 首帧尾部提示、README/AGENTS 全量 occurrence 视口可见；同步 VIEW-CONTRACT/SPEC/ACCEPTANCE §288/NOTES/TASKS/STATE/PLAN；L0 全过。

## FIX-GREP-PERF-2 — 切标签 / tmux 切窗口保持搜索状态（2026-12-30 人工反馈；见 SEARCH-CONTRACT §3.1）

**MUST**
1. **FGP2-1 按标签暂存/恢复**：切换 rvifm 标签时不停止也不销毁当前标签的 `LiveFind` 会话（含 `:grep` 后台扫描）；按旧标签下标暂存 `(LiveFindState, InputMode)`，切回该标签时原样恢复搜索视图、光标、滚动与已收集结果。
2. **FGP2-2 后台持续收割**：切走标签或 tmux 失焦期间，所有暂存的 `LiveFindState` 每帧继续限量 `drain(256)`，后台 grep 不中断；关闭标签时停止并移除其暂存会话、重映射下标。
3. **FGP2-3 回归与文档**：TestBackend/状态回归覆盖切走暂存、切回恢复、后台 drain 与关闭标签清理；同步 SEARCH-CONTRACT / SPEC / ACCEPTANCE §289 / NOTES / TASKS / STATE / PLAN；L0 全过。

**SIMPLIFIED**：`state.live_find` 仍为活动标签的当前视图，非活动标签存于 `AppState.live_find_stashes`（不迁移到 `Tab` 以保留其 `Clone`/`Debug` 派生）。

**OUT_OF_SCOPE**：改变 `Esc` 取消、搜索结果只读边界或后台 grep 检索算法。

## FIX-TAB-CLOSE-PANIC-1 / TAB-UX-1 / PASTE-RENAME-1 — 崩溃修复与三项体验优化（2026-12-30；见 NOTES 同名节）

**MUST**
1. **TC-1 右栏投影关闭标签不 panic**：`dispatch_right_pane` 在 `handle_key` 期间若发生 tab 移除（generation 变化），跳过 swap-back；关闭最后一个或中间标签均不越界、不污染接替标签的左右栏。
2. **TU-1 新标签不复用 tabname**：`:tabnew` / `gn` 通过 `Tab::cloned_view()` 创建的新标签 `name = None`。
3. **TU-2 短路径标签**：未命名标签显示焦点目录 basename；多标签 basename 冲突时显示 `parent/basename` 消歧；超长按 `clip_name` 截断。具名标签仍显示 `:tabname` 名称。
4. **PR-1 冲突 rename 对齐 vifm**：粘贴冲突选项 `r` = 交互式手动命名（内联输入新名并使用该结果粘贴），自动数字序号重命名保留为 `n`；`s`/`S`/`a`/`o`/`O` 与 j/k/Enter/Esc 不变。
5. **回归与文档**：TestBackend/状态回归覆盖以上四项；同步对应契约、SPEC、ACCEPTANCE §290、NOTES/TASKS/STATE/PLAN；L0 全过。

**OUT_OF_SCOPE**：改变 `gc`/`gn`/`:tabnew` 键位绑定、粘贴撤销粒度或自动序号命名算法。

## FIX-PDF-FIRST-FRAME — PDF 首帧统一元数据与路径不重复（2026-12-30 人工复验整改；见 VIEW-CONTRACT §9、NOTES 同名节）

**MUST**
1. **FPF-1 路径唯一**：预览标题栏显示路径，元数据渲染区**统一不重复全路径**（`render_metadata_panel` 固定 `show_path=false`，与 `/home/dlt/Downloads/d4s` 参考一致），消除不同文件因标题截断宽度差异导致的路径出现/消失抖动。
2. **FPF-2 首帧单一渲染态**：无文本/视觉等待 PDF 首帧（`page==0`）无论 `pdf_page_pending` 瞬时状态一律渲染同一元数据面板 + 尾部 `▸ ⠋ 加载中…`，不再出现「带路径元数据+加载 → 无路径元数据+加载 → 另起纯加载页」多次闪烁；多页翻页等待保持方框内盲文加载。
3. **FPF-3 回归与文档**：TestBackend 覆盖相同 `show_path` 无关性、首帧单渲染态与翻页盲文；同步 VIEW-CONTRACT/SPEC/ACCEPTANCE §291/NOTES/TASKS/STATE/PLAN；L0 全过。

## SEARCH-TOKEN-ALL + SEARCH-COUNT-N — 全局 Search/CurSearch 与数字前缀 n/N（2026-12-30 用户追加；见 VIEW/SEARCH-CONTRACT、NOTES 同名节）

**MUST**
1. **STA-1 全局独立主题**：目录列表、`o` frecency 面板、`O`/`:find`/`:grep` 结果、查看器文本/`.md`/PDF 文本、Docker 列表、帮助视图的搜索匹配统一使用 `search` / `cur_search` 独立主题 token 与 `query_match_style(is_current)`；当前焦点匹配在底色/修饰上明显区别于其它匹配；VIEW/SEARCH-CONTRACT 状态 × 按键矩阵同步。
2. **SCN-1 数字前缀 `Nn`/`NN`**：目录列表 `/` 搜索、`o` 面板预览搜索、`O`/`:find`/`:grep` 结果列表（含匹配行层）、Docker 列表 `/` 搜索、查看器文本/`.md`/PDF 文本与帮助视图的 `n`/`N` 均支持数字前缀重复对应次数（如 `3n` 前进 3 个匹配、`3N` 后退 3 个），对齐 vim/vifm；无数字前缀 = 1；环绕与视口滚动语义不变。
3. **SCN-2 回归与文档**：TestBackend/纯函数回归覆盖 `3n`/`3N` 在目录、`o`、LiveFind、查看器、Docker 列表中的重复跳转与两级匹配 token；同步契约/SPEC/ACCEPTANCE §292/NOTES/TASKS/STATE/PLAN/GUIDE/help；L0 全过。

**OUT_OF_SCOPE**：改变搜索算法（smart-case/glob）、新增配置项、修改全局 `Keymap` 用户绑定。

## FIX-INCSEARCH-FIRST-1 / FIX-LONG-LINE-PERF-1 / FIX-LONG-LINE-WRAP-1 — 搜索首匹配与超大单行预览优化（2026-12-30；见 VIEW-CONTRACT / NOTES 同名节）

**MUST**
1. **ISF-1 incsearch 含当前项**：目录列表 `/` 输入期 `live_search_jump` 从 `origin`（含当前条目）起环绕查找首个匹配；光标已在首匹配时状态栏显示 `1/N`、回车停在该项。
2. **LLP-1 单行匹配 O(N)**：`line_match_ranges` 对大小写不敏感查询只 `to_lowercase` 一次并用单次 `match_indices` 扫描（不再每匹配重复 lowercasing）；预览 occurrence 计算限定当前可见行（带全局行号偏移），语法高亮仅处理视口可见字符窗口（syntect 不扫整条超大单行）。
3. **LLW-1 预览自动换行**：文本预览默认软换行显示超长行（对齐 vim/viewer），逻辑行号不变，续行以空白 gutter 呈现，`j/k/gg/G` 与 `/`+`n/N` 按显示行平滑滚动；`[preview] wrap_lines = false` 可关闭回到水平窗口模式。
4. **回归与文档**：TestBackend/纯函数覆盖首匹配、单行大匹配性能与换行显示；同步 VIEW-CONTRACT、SPEC、ACCEPTANCE §293、NOTES/TASKS/STATE/PLAN；L0 全过。

**OUT_OF_SCOPE**：改变 `/` 的 `n/N` 环绕顺序、语法高亮引擎或 PDF 视觉探测链。

## FIX-RIGHT-INCSEARCH-1 / FIX-WRAP-LINECOUNT-1 / FIX-GREP-FOCUS-1 — 右栏搜索/软换行行数/`:grep` 焦点修复（2026-12-30；见 VIEW-CONTRACT §12 / SEARCH-CONTRACT §4.2）

**MUST**
1. **RI-1 右栏 incsearch 与左栏一致**：`live_search_jump` 与 `submit_search` 在右栏聚焦时清除 `tab.right.on_parent_row`，使 `/` 命中首条匹配时高亮与计数均为该匹配而非 `..` 行。
2. **WL-1 软换行行数与导航 vim 对齐**：状态栏无搜索时显示物理行号/物理总行数（与 vim 一致，如 1/449），显示行导航 `j/k/G` 与滚动钳制使用软换行显示行数，`NG`/`:N` 按物理行号换算到该行首段，确保 `G` 可达最后一行。
3. **GF-1 `:grep` 默认焦点在结果列表**：列表态高亮标题与条目，仅 `Tab` 进入查看区（或 `:replace` 接管）才高亮预览标题/边框。
4. **回归与文档**：TestBackend/状态回归覆盖以上三项；同步 SEARCH/VIEW-CONTRACT、SPEC、ACCEPTANCE §294、NOTES/TASKS/STATE/PLAN；L0 全过。

**OUT_OF_SCOPE**：改变 Search/CurSearch 主题 token（CONFIRM 判定为设计行为差异）、`wrap_lines` 默认值或 `:grep` 只读边界。

## FIX-SEARCH-OVERLAY-1 — 反显行上的匹配片段绝对样式覆盖（2026-12-30 用户裁决；见 VIEW-CONTRACT §3.3 / LIST-CONTRACT §3）

**MUST**
1. **SO-1 绝对样式覆盖**：`query_match_style(is_current)` 返回明确 fg/bg 并 `remove_modifier(Modifier::REVERSED)`；目录列表、`o`/frecency、`O`/`:find`/`:grep` 结果列表的选中行反显前置到 `ListItem` 样式、`List::highlight_style` 置空，使整行反显保留（光标行一眼可辨），但匹配片段维持 Search 黄底黑字、CurSearch 橙底黑字+BOLD+UNDERLINED，不被反转为黑底橙字。
2. **SO-2 回归与文档**：TestBackend 断言反显行上匹配片段 bg=CurSearch 且不含 REVERSED、非匹配片段仍 REVERSED；同步 VIEW/LIST-CONTRACT、SPEC、ACCEPTANCE §295、NOTES/TASKS/STATE/PLAN；L0 全过。

## FIX-RIGHT-CURMATCH-1 / FIX-PATH-MATCH-FIT-1 — 右栏当前匹配与 o/O 路径裁剪保命中（2026-12-30；见 VIEW-CONTRACT §13 / SEARCH-CONTRACT §4.7）

**MUST**
1. **RCM-1 右栏当前匹配两级样式**：右栏目录列表当前匹配使用 `query_match_style(true)`（CurSearch 橙底黑字+BOLD+UNDERLINED），其它匹配用 `query_match_style(false)`，与左栏一致。
2. **PMF-1 长路径裁剪保命中**：`o`/frecency 与 `O`/`:find` 结果长路径按预算截断时用 `path_match_fit`（smart-case 命中范围完整可见，行首补 `...`；无命中回退 `clip_name`），避免末尾 `yzw-login.html` 的 `yzw` 被裁掉且无法高亮。
3. **回归与文档**：TestBackend/纯函数覆盖右栏 BOLD|UNDERLINED 与长路径命中可见；同步 VIEW/SEARCH-CONTRACT、SPEC、ACCEPTANCE §296、NOTES/TASKS/STATE/PLAN；L0 全过。

## EXTERNAL-TITLE-2 / FIX-SYNTAX-WARMUP-1 — 通用外部窗口标题与视口语法状态预热（2026-12-30）

**MUST**
1. **ET2-1 通用标题推断**：`infer_external_title(cmd, dir)` 从命令解析实际程序与目标名生成 `<程序>-<目标名>`（跳过环境变量赋值与 sudo、解开 `sh/bash/zsh/fish -c`，目标名仅取路径/文件名形态参数，否则回退起始目录 basename），超过 40 字符截断；禁止为 opencode/vim/pi/ziggity 等逐个硬编码。
2. **ET2-2 标题先行**：新窗口沿用 `tmux new-window -n` / `screen -X screen -t` 在命令前生效；`:!` 挂起当前 pane 前调用 `tmux rename-window` / `screen -X title` 提前设置窗口标题；`gi` 使用 `<实际 git TUI>-<起点 basename>`，`e` 使用 `<编辑器>-<文件名>`。
3. **SW-1 语法状态预热**：文本查看器视口起点非第 1 行时，先用视口前有限行（`SYNTAX_WARMUP_LIMIT = 2000`）推进 syntect 跨行状态（如 HTML `<script>` → JS），再渲染可见行；缓存全文缺失时回退 `ViewportText` 读取；超大单行仅渲染/高亮可见窗口（FIX-LONG-LINE-PERF-1 上限保持不变）。
4. **回归与文档**：覆盖通用标题推断与截断、滚动后多 token 语法高亮；同步 VIEW/SPEC/ACCEPTANCE §297/NOTES/TASKS/STATE/PLAN；L0 全过。

## FIX-GI-TITLE-1 / FIX-SYNTAX-WARMUP-2 — gi 标题统一与有界语法预热缓存（2026-12-30 人工复验整改；见 VIEW-CONTRACT §15）

**MUST**
1. **GT-1 统一 `gi` 标题**：普通模式 `gi`、`o` frecency `gi` 与 `git_tui_for_dir` 全部使用 `exec::git_tui_title(bin, dir)` 生成 `<实际 git TUI>-<起点 basename>`（40 字符截断），与 `:!` 标题一致；不得留裸 `Some(bin)` 分支。
2. **SW-2 有界预热与帧缓存**：`syntax_warmup` 从视口前向最近行收集，单行最多 4096 字符、累计最多 16384 字符（+ 最近一行保底）；视口语法着色按 `(path, dark, base_line, width, displays, h_bytes, warmup)` 在每线程单帧缓存，未变化时零 syntect 重算。流畅性优先于超长距离跨行语法完备性。
3. **回归与文档**：覆盖 `git_tui_title` 与 70KB 压缩 JS 行的预热预算/缓存渲染；同步 VIEW/SPEC/ACCEPTANCE §298/NOTES/TASKS/STATE/PLAN；L0 全过。

## FIX-GI-TITLE-2 / FIX-SYNTAX-STATE-CACHE-1 — gi 标题取 git 根与增量语法状态缓存（2026-12-30 实测再整改；见 VIEW-CONTRACT §15）

**MUST**
1. **GT-2 `gi` 标题取 git 根**：`git_tui_title(bin, dir)` 以 `git_root_of(dir)` 的 basename 构造 `<git TUI>-<git 根名>`（40 字符截断），非 git 仓库回退起点目录 basename；如 `/home/dlt/Source/yzw/docs/docs/ops` → `ziggity-yzw`。
2. **SSC-1 增量语法状态缓存**：`highlight::SyntaxState` 导出/恢复 `HighlightLines` 跨行状态；`syntax_warmup_state` 按 `(path, dark, base_phys)` 缓存状态并增量推进（≤8192 字符、单行 ≤4096 字符）；视口语法着色帧缓存键纳入 `SyntaxWarmup` 状态，滚动时不再每帧重解析前置长行；`preview_status_counts` 在无搜索查询时免克隆软换行显示行集合。
3. **回归与文档**：覆盖 git 根 basename 与状态缓存增量命中；同步 VIEW/SPEC/ACCEPTANCE §299/NOTES/TASKS/STATE/PLAN；L0 全过。

## CMD-UX-A/B1/B2/B3 — 命令输入流畅、fish 历史、jr 入口与 cmd 排序切换（2026-12-30 用户确认；见 COMMAND-CONTRACT §3/§5、FRECENCY-CONTRACT §3.4/§3.6/§4）

**MUST**
1. **FCSC-1（A）命令分数内存快照**：`AppState` 持有只读 `cmd_scores` 快照；进入命令模式时刷新一次，成功执行 `record_command_line_now` 后局部更新/失效；每键补全过滤只查内存，**不每键打开 redb 重放**，不引入防抖/后台查询线程。
2. **S4E-1（A）S4 直接执行**：S4 `Enter` 在无选中参数候选时直接执行当前输入行原文（有候选仍填充）；S4 `Ctrl-Enter` 放行「直接执行选中项/输入行」，与 S1/S2/S3 一致；不新增 `Alt-Enter`。
3. **CLARIFY-1（A，纯文档）**：`COMMAND-CONTRACT §1/§5` 明确 `:`/`:!` 补全与 `↑/↓` 历史同源使用 cmd topic frecency 评分。
4. **FH-1（B1）fish 历史实时接入**：`shell_history` 解析 `~/.local/share/fish/fish_history`（`- cmd:` 行与 `when:` 时间戳），与 bash/zsh 合并去重；`rvifm cmd` 每次调用实时读取全部历史文件并按 cmd frecency 分数加权（无「等下次 TUI 启动入库」延迟）；TUI 启动 `record_new_commands` 与 `state.history_commands` 同源覆盖 fish，且**进入命令模式时同步刷新 `history_commands`**（FIX-FISH-HISTORY-LIVE-1，运行中 TUI 无需重启即可见最新 shell 命令）。
5. **JR-1（B2）`jr` 与键冲突检测**：`rvifm init <shell>` 输出 `jr [query]` 函数（`rvifm cmd` 交互选择并把选中命令行插回当前输入行，不直接执行）；对 `Ctrl-T` 与可选 `Ctrl-R` 做运行时已绑定检测：已绑到非 rvifm 函数则 stderr 提示并跳过绑定，不静默覆盖 fzf；`RVIFM_BIND_CTRL_R=1` 显式允许绑定 Ctrl-R。脚本仍只输出、不写 rc、不交互阻塞。
6. **CST-1（B3）`rvifm cmd` 排序切换与预览**：交互态支持 `M` / `Ctrl-R` 切换「frecency 评分」↔「时间倒序（按历史时间戳/原始顺序）」；预览区显示完整命令行与 cmd topic 使用统计（次数/最近时间/分数），复用现有预览窗格。

**OUT_OF_SCOPE**
- **B4（用户裁决，2026-12-30）**：不新增 shell `preexec` 实时 `record --topic cmd` hook；保持 `record` 唯一写入入口与既有 TUI/CLI 写入语义不变。
- 不为命令模式引入 100–150ms 防抖定时器或后台查询线程；不给 `pick` 增加 `--topic cmd`。

## ANDROID-TERMUX-1 — Android/Termux 原生运行（2026-12-30 用户实测蒸馏；见 NOTES 同名节）

**背景**：Android 16（API 36）/ Termux 下 Release 的 `aarch64-unknown-linux-musl` 静态二进制为 ET_EXEC（无 `INTERP`），Android 10+ 的 `/system/bin/linker64` 拒绝加载（`./rvifm --version` → `unexpected e_type: 2`）。PRoot 下 TUI 报 `Os { code: 38, Unsupported }`；`qemu-aarch64` wrapper 可运行但 TCG 有性能损耗，且默认 `[preview] image_protocol_query = true` 时 `ratatui-image` 的 `Picker::from_query_stdio()` 在 qemu + tmux 下吞掉首次按键。

**MUST**
1. **AT-1 `aarch64-linux-android` 发布目标**：release CI 新增 Android aarch64 matrix 腿，用 Android NDK（API 24+）交叉编译，产出 PIE（ET_DYN + `INTERP`）归档 `rvifm-<tag>-android-aarch64.tar.gz`；ELF 断言检查 ARM aarch64、ET_DYN、16KB 页对齐（兼容 Android 15/16 内核）；`release-checksums` 归档数 3 → 4。发布摘要/README 说明 Android/Termux 直接运行方式。
2. **AT-2 Android/Termux 图片协议查询默认关闭**：`cfg(target_os = "android")` 或 `TERMUX_VERSION` 存在时，`ImageEngine::detect_deferred` 默认直接 halfblocks，避免协议查询吞掉首次按键；显式 `RVIFM_IMAGE_PROTOCOL_QUERY=1|true|on` 可重新开启，配置 `image_protocol_query=false` 或 env `0|false|off` 始终关闭，普通平台默认行为不变；VIEW-CONTRACT §4 同步。
3. **AT-3 Termux 兼容说明**：README/GUIDE/help 记录 v1.7.0 及更早 musl aarch64 归档的 `qemu-aarch64` wrapper 用法与 `RVIFM_IMAGE_PROTOCOL_QUERY=0` 规避方式；现有 `termux-open` opener 示例保持可选。
4. **AT-4 回归与文档**：纯函数覆盖平台默认关闭、显式 env 开启、配置与 env 关闭优先级；同步 VIEW-CONTRACT/SPEC/ACCEPTANCE §305/NOTES/TASKS/STATE/PLAN；L0 全过；真实 Android/Termux 设备验证与下次 tag 发布 ELF 断言列为人工 deferred。

**OUT_OF_SCOPE**
- 不修复 PRoot 下的 ENOSYS（疑似 crossterm/mio syscall 与 PRoot seccomp 交互，非项目可控）。
- 不把现有 musl aarch64 静态构建改为 static-pie（Android linker 接受度需真机实测，留后续评估）。
- 不为特定终端写硬编码图形协议分支；协议差异仍由 `ratatui-image` 决定，本批仅调整「是否发起查询」的平台默认值。
- 不把 Android NDK / `cargo-ndk` 加入编译期或运行期依赖（仅 CI 发布工具链）。

## TUTOR-COVER — 向导全面覆盖最新功能（2026-12-31 DeepSeek 分享讨论蒸馏；待用户确认执行）

**来源**：`https://chat.deepseek.com/share/iphgnvazrf13dlyvhx` 的 Goal 1（与 Goal 2 相互独立）。**蒸馏时基线核查**（`scripts/doc_metrics.py --json`）：14 模块 / 129 项 / 61/67 条命令（91.0%），未覆盖项为 `docker`/`ftp`/`thumbs`/`webdav` 与 `left`/`right`（`:archive left|right` 目标栏参数，非独立教学命令）；M95-1 曾点名的 `:view`/`:grep`/`:frecency`/`:link`/`:goto`/`:gitui` 已在历史批次补齐，不重复登记。目标是「用户需要知道的」最新功能行为均可学到，而非逐条对应契约。

**MUST**

1. **TUTOR-AUDIT 覆盖差距审计**：读 GUIDE 向导章节、TASKS 中 tutor 条目与 `assets/tutor/*.toml`，对照 COMMAND / SEARCH / VIEW / ARCHIVE / LIST / FRECENCY 六份契约（含 STATUSLINE 模式名映射）的状态 × 按键矩阵，在 NOTES 输出差距表（`| 功能/命令 | 所属契约 | 当前覆盖状态 | 建议归属模块 |`），区分「契约已定义但未覆盖」「已覆盖但描述过时」「命令覆盖缺口」三类，并明确「建议新增条目 / 建议更新条目」；本任务不修改代码。
2. **TUTOR-FILL 补齐新增条目**：按审计建议分配到现有 14 模块（不新增模块），覆盖搜索视图（`:find`/`O` 的 S1/S2/S3、`zc` 折叠、鼠标、多选）、归档索引（`:archive-index` status/clear/retry、索引状态列、非运行容器只读若已落地）、命令模式（S4 参数面板、`Ctrl-Enter`、内置变量 `%f`/`%d`）、列表通用（Visual 选区高亮、Visual 下 `t`、删除后光标定位）、frecency Recent 模式与 `:recent`（若已落地）。每条含稳定 ID、所属模块、标题、操作说明、预期结果；键位与契约一致；条目数变化同步严格计数测试。
3. **TUTOR-UPDATE 更新过时条目**：修正键位、面板名与行为语义变更；每条在 NOTES 记录「旧描述 → 新描述」与契约依据；更新后不得有条目与现行契约矛盾。
4. **TUTOR-COMMAND-COVER 命令覆盖率补齐**：对照 COMMAND-CONTRACT 内置命令表补未覆盖命令条目（每条含命令名、用途、最小示例；不要求覆盖全部参数），覆盖率不低于当前 91.0% 基线，GUIDE 覆盖率数字与 `doc_metrics.py` 一致；若命令在契约中已定义但实际未实现，仅记 NOTES、不教学不存在的命令。
5. **TUTOR-DOC 文档与验收同步**：更新 GUIDE 的模块数/条目数/覆盖率，ACCEPTANCE 补可手工执行的验收条目，NOTES 记录审计结论、新增/更新条目清单与覆盖率变化；`doc_metrics.py --json` 与 `harness_check.py` 十六条全绿。

**SIMPLIFIED**

- 不要求条目逐条对应契约，只要求用户需要知道的行为可学到。
- 需真实终端才能验证的条目（图片协议、焦点事件）标 deferred，不阻塞其余条目。
- 建议新增条目 >30 时可分批实现，每批在 NOTES 记录进度。

**OUT_OF_SCOPE**

- 不改变 tutor 判定逻辑、进度持久化格式、快捷键（Ctrl+Y/N/Q、Esc）与修仙境界体系（11 段徽章条）。
- 不新增模块、不引入新 crate；复用现有 tutor 渲染/进度/境界组件。
- 不跳过审计直接重写整个 tutor。

**门禁**：每轮 L0 必过、L1 按 AGENTS §6.2 异步记录；不自动发版。

## I18N-RT — TUI 运行时多语言框架（2026-12-31 DeepSeek 分享讨论蒸馏；待用户确认执行）

**来源**：`https://chat.deepseek.com/share/iphgnvazrf13dlyvhx` 的 Goal 2。与既有 SPEC `I18N — 英文文档分层与滞后基线`（2026-12-03）**分属不同层**：既有 I18N-1..3 处理文档与 tutor 界面文字英文化；本批建立面向用户 UI 字符串与 tutor 教学内容的运行时 i18n 框架。既有 `[deferred]` 的 `I18N-4`（tutor 条目内容英文版）与 `I18N-5`（TUI 全面 i18n，原标 L3 暂不做）与本批 I18N-RT-2/3 重叠，用户确认执行本批时一并裁决关闭或替换，不重复实现。

**MUST**

1. **I18N-RT-1 选型与资源结构**：在 NOTES 记录 fluent-rs vs rust-i18n（或其它纯 Rust 方案）的选型理由、许可证、维护状态与 ratatui/TUI 兼容性，不自行实现翻译引擎、不引入 gettext 运行时；**已选定 `rust-i18n 4.2.4`（MIT，纯 Rust 编译期 codegen，`t!` + `set_locale()` + `fallback`）与 TOML 资源格式**，资源目录 `locales/<domain>.<locale>.toml`（`ui`/`tutor` × `zh-CN`/`en-US`，新增语言只加资源文件不改代码）；语言检测优先级 `[ui] language`（`UiConfig::language: Option<String>`，缺省 `None`）> `LC_ALL`/`LANG` > `zh-CN`；GUIDE 说明 `[ui] language` 配置与默认回退 `"zh-CN"`。
2. **I18N-RT-2 UI 字符串外置（最小集）**：错误提示、状态栏提示、帮助页关键标题与分组名、确认框按钮/提示迁出渲染代码至 zh-CN（源）/ en-US（初稿）资源，渲染代码经资源键获取；未迁移硬编码标 TODO 列入后续批次。
3. **I18N-RT-3 Tutor 内容多语言**：模块名、条目标题、操作说明、预期结果与引导文案从资源文件加载；稳定 ID 不随语言变化，进度按 ID 持久化不受语言切换影响；修仙境界名翻译策略（保留中文专有名词或提供英文翻译）在 NOTES 记录用户选择。
4. **I18N-RT-4 语言解析与回退**：启动读 `[ui] language`，未设按 `LC_ALL`/`LANG` 推断，失败回退 `zh-CN`；缺译回退 `当前语言 → zh-CN`，不得 panic、不显示裸 key（讨论稿回退链末端「显示 key」与硬约束冲突，见 NOTES 待定事项）；修改配置在新会话生效，不要求热切换；GUIDE 说明切换方式、支持语言与回退规则。
5. **I18N-RT-5 文档与验收同步**：GUIDE 增「语言设置」（配置项/支持语言/回退规则/新增语言=新增资源目录不改代码），ACCEPTANCE 补 I18N-RT-1..4 验收，NOTES 记录选型、资源结构、境界名决策与已迁移/未迁移清单；明确 `README.en.md`/`GUIDE.en.md` 是文档派生视图，与运行时 i18n 互不替代。

**SIMPLIFIED**

- 英文翻译由 Agent 生成初稿、用户审阅修正；帮助页全文翻译 deferred。
- tutor 条目量大时可先迁移「模块名 + 条目标题」，操作说明/预期结果分批补；首批英译覆盖 14 模块名/说明、`tutor_meta`（6 项）与 `core_nav`（9 项）全部条目正文及引导文案，其余 134 项缺译回退中文源，后续仅加 `locales/tutor.en-US.toml` 键即可扩充，不改代码。
- 不要求运行期热切换语言。

**OUT_OF_SCOPE**

- 不翻译 harness 文档（AGENTS / SPEC / PLAN / TASKS / ACCEPTANCE / STATE / NOTES / 契约），英文文档不作为验收依据。
- 不改变现有键位、模式名（状态栏模式名保持英文大写，见 STATUSLINE-CONTRACT）、判定逻辑与持久化格式。
- 不引入重量级框架（gettext 运行时）；不自动发版。

**门禁**：每轮 L0 必过、L1 异步记录；`harness_check.py` 十六条全绿；`[ui] language` 默认解析 `"zh-CN"`，语言推断、缺译回退与切换有自动化测试。

## I18N-AUDIT — i18n 与 tutor 对齐审计整改（2026-12-31 用户接受全部建议）

**背景**：2026-12-31 对 I18N-RT / TUTOR-COVER / I18N-NAV / I18N-EXPAND 的只读审计发现文档计数、英文资源覆盖、语言资源诊断、注释/顺序与英文基线元数据不一致；用户接受全部建议，登记 `I18N-AUDIT-1`。

**MUST**

1. 帮助页与文档计数纠正：`src/app/help.txt` 向导行改为 14 模块 149 项、覆盖 63/67 条命令；所有当前口径的 UI 最小集改为 23 键（2 error + 3 status + 5 confirm + 1 help title + 12 group）；tutor 覆盖口径改为 `tutor_meta` 6 项 + `core_nav` 9 项 = 15 项英译、其余 134 项缺译回退；历史条目仅注明当时基线差异。
2. `locales/tutor.en-US.toml` 补 `items.tutor_meta.tutor_mode_names` 的 prompt/expected 英译，稳定 ID 不变；回归测试断言该条目英文生效。
3. 新增语言不改代码：移除硬编码 `SUPPORTED_LOCALES`，改为从 `rust_i18n` 编译嵌入的可用 locale 列表（`_rust_i18n_available_locales()`）检测资源是否存在，未知 locale 仍输出一行 stderr 诊断并回退中文；新增 `build.rs` 监听 `locales/` 目录变化，新增/修改资源文件后重新编译即可嵌入，无需触碰源文件；GUIDE 同步说明。
4. 修正命名注释与顺序：资源命名统一 `<domain>.<locale>.toml`；语言优先级统一 `[ui] language` > `LC_ALL` > `LANG` > `zh-CN`；`README.en.md` 去掉重复的 `COMPARISON.en.md` 链接；修正 TASKS 历史命名笔误。
5. 英文基线元数据与门禁：`README.en.md` 基线更新至 `6bdcebb`（README.md 最近改动），`CONTRIBUTING.en.md` 更新至 `262902c`（CONTRIBUTING.md 创建/最近改动），本批改动的英文档基线同步至本批起点 `6bdcebb`；R16 增加基线 hash 存在/可达校验（完整 Git 历史下 `git cat-file -e` + `merge-base --is-ancestor`，浅克隆/非仓库降级跳过）及 `src/app/help.txt` 向导计数校验，避免再次出现 127 项漂移。

**门禁**：L0 全过；`harness_check.py` 十六条（含扩展子检查）全绿；`scripts/doc_metrics.py` 仍为 14 模块 149 项 / 63/67（94.0%）；不自动发版。

## TOML-HL — `.toml` 预览语法高亮（2026-12-31 用户反馈）

**背景**：rvifm 配置文件为 TOML，但 `syntect` 5.3 默认语法集不含 TOML 语法，`.toml` 预览退化为纯文本无着色。

**MUST**

1. **TOML-HL-1 `.toml` 语法高亮**：预览中 `.toml` 文件（含 `config.toml` / `keymap.example.toml` / `opener.example.toml` / `assets/tutor/*.toml` 与用户 TOML）显示语法着色，覆盖注释、表头（`[section]` / `[[array_of_tables]]`）、键名、赋值 `=`、基本/字面/多行字符串与转义、布尔、整数/浮点/日期时间、数组与内联表标点。
2. **同源与零新依赖**：语法定义以项目内嵌 `.sublime-syntax` 资源提供，在既有 `syntect` 的 `SyntaxSet` 初始化时合并（复用 `SyntaxSetBuilder` + `yaml-load` feature，不新增 crate、不读取外部语法文件）；TUI 查看器、`:view`、`o`/`:j` 对侧预览、独立 `pick` 预览与 `:replace` 确认查看区共用 `src/highlight.rs` 同一入口，高亮结果一致。
3. **降级与不回归**：语法解析失败或未知扩展名仍按既有纯文本降级，不 panic；既有 `.rs`/`.py`/`.md`/shebang 推断与视口预热/跨行状态缓存语义不变；查询匹配高亮仍叠加在语法着色之上。

**SIMPLIFIED**

- 内嵌语法定义覆盖 TOML 1.0 常用语法，不追求 Sublime Text 全量上下文精确性；多行字符串与转义按行内上下文处理。

**OUT_OF_SCOPE**

- 不引入新高亮引擎、不替换 `syntect`、不改动配置格式与键位/状态×按键矩阵。
- 不为其它缺失语法（INI / properties 等）批量补定义。

**门禁**：L0 全过；`.toml` 语法命中与多 token 着色有自动化测试；VIEW-CONTRACT §15、ACCEPTANCE、NOTES、TASKS、STATE 同步；不自动发版。

## REMOTE-LIST — 远端列表配置管理（2026-12-31 用户提案与裁决）

**背景**：`:remote` 无参当前仅打印名字清单；配置管理需要与连接后浏览分离，成为可导航、可编辑、可排序、可撤销的列表视图。行为契约以 `docs/REMOTE-CONTRACT.md` 为唯一事实源。

**MUST**

1. **REMOTE-LIST-1 入口与列表**：`:remote` 无参进入远端列表（焦点栏内栏内面板，锚定栏驻留）；合并 `remotes.toml`（`toml`）、`~/.ssh/config` 裸 `Host`（`ssh`）与 `:remote user@ip` 会话内临时连接（`temp`），优先级 `toml > ssh > temp`，同名去重且 `temp` 不持久化；列对齐目录列表：名称（别名，无别名显示 IP）、来源列（原大小列）、IP 列（原日期列），不显示大小/日期；默认 `name↑`，`S` 排序弹窗支持 `n/N` name、`i/I` ip、`p/P` port、`s/S` source，小写升序大写降序。
2. **REMOTE-LIST-2 状态机与键位**：对齐 `SEARCH-CONTRACT` 的 S1（Search 实时过滤）/ S2（Normal）/ S3（Visual），以及 S2'/S3' 查看区对齐 `VIEW-CONTRACT` 预览导航；复用 `LIST-CONTRACT` 导航/Visual/tags/`J`/`K`/光标定位；`l`/`Enter` 进入远端 VFS；`yy` 内部配置快照缓冲（会话内跨 tab）；`yf` 按条目 `protocol` 生成 `sftp://`/`ftp://`/`webdav://` 链接；`p` 用缓冲预填新增并按原来源预选目标；`:` 屏蔽（SEARCH-UX-6）。
3. **REMOTE-LIST-3 F1 表单与删除/撤销**：居中表单（文本输入优先，`j/k` 仅目标区移动、`Space` 勾选、`↑↓`/`Tab` 切字段）；保存目标可多选 `remotes.toml` 与 `~/.ssh/config`，保存后定位到新条目；`d`/`dd` 删除来源配置条目（确认框，仅影响本地配置），保存与删除入全局撤销栈，`u` 逆序撤销（批量删除/双目标保存各一条记录）。
4. **REMOTE-LIST-4 临时连接**：`:remote user@ip[:port]` 直接进入 VFS 并登记 `temp` 行（不持久化），可经 `e` 或 `yy`→`p` 提升为持久配置；`:remote <host>[:port]` 仅在无同名持久条目时按临时连接处理。
5. **REMOTE-LIST-5 文档与门禁**：同步 `STATUSLINE-CONTRACT` §3（`REMOTE SEARCH`/`NORMAL`/`VISUAL`/`VIEW`）、`AGENTS.md` §1、`GUIDE.md`、`src/app/help.txt`、`ACCEPTANCE.md`；L0 全过。

**SIMPLIFIED**：`~/.ssh/config` 不解析 `Match` / `Include` / `ProxyCommand`，`ProxyJump` 仅透传；口令不入表单、不入配置与日志；`temp` 删除不强制断开已建立连接。

**OUT_OF_SCOPE**：在远端列表列远端服务器文件；把 `d`/`dd` 解释为删除远端服务器文件；改变 `Location::Remote` / `RemoteFs` 连接后浏览语义。

**门禁**：L0 全过；`REMOTE-CONTRACT` §1–§12 有 TestBackend 回归；不自动发版。

## SINGLE-SEARCH-1 — `zl` 单栏下搜索视图全宽适配（2026-12-31 用户确认方案 C；见 SEARCH-CONTRACT / VIEW-CONTRACT / NOTES）

**背景**：`zl` 切 `[ui] layout = single` 后目录列表与查看器已全宽，但 `o`/`O`/`:find`/`:grep` 仍固定按 Dual 几何左右半屏渲染（窄屏特别拥挤，输入法弹出后更甚）。

**MUST**
1. **SS1-1 共享单栏几何**：抽出 `search_layout_areas` 并由 `render_frecency_panes_with_msg`、`render_live_find`、鼠标点击/滚轮命中测试共用；`LayoutMode::Single` 下预览关 = 全宽列表，预览开 = 全宽预览（列表隐藏、焦点在查看区）；双栏 / PreviewRight / PreviewBottom 几何与行为零变化，不改 `[ui] layout`、不自动旋转屏幕。
2. **SS1-2 单栏状态 × 按键矩阵**：`o`/`O`/`:find`/`:grep` 进入单栏均为全宽列表；`w` 开全宽预览并直接聚焦查看区（省去 `Tab`，`o` 图片跳过「仅元数据」态），`w`/`Esc` 回全宽列表；`:grep` 单击另一行移光标、再次单击已聚焦行或 `l`/`Enter` 进全宽内容预览并定位命中行，预览态 `Enter` 执行 `jump_to` 并退出搜索视图；`SEARCH-CONTRACT §3.1/§4.1/§4.2` 与 `VIEW-CONTRACT §4` 同步。
3. **SS1-3 回归与文档**：TestBackend 覆盖单栏全宽列表/预览几何、鼠标命中与 `w`/`Esc`/`Enter` 状态转换，以及双栏零变化；同步 SPEC/SEARCH/VIEW-CONTRACT/ACCEPTANCE §313/NOTES/TASKS/STATE/PLAN；L0 全过。

**OUT_OF_SCOPE**：方案 A（自动切双栏）与方案 B（自动横屏）；改变双栏下 `o`/`O`/`:find`/`:grep` 任何行为；修改 `[ui] layout` 持久化或 `zl` 键位；引入屏幕旋转/IME 控制。

## I18N-CMD — 运行时语言切换命令与自动选择回归（2026-12-31 用户裁决；见 COMMAND-CONTRACT §5 / NOTES）

**背景（现状核对）**：I18N-RT 已实现按 `LC_ALL`/`LANG` > `zh-CN` 自动推断系统语言（`src/i18n.rs`、`src/app/mod.rs`），可用语言来自编译嵌入的 `locales/<domain>.<locale>.toml` 资源，缺译回退 `zh-CN`；但 `[ui] language` 配置项与运行时切换命令并存且语义割裂。用户裁决：**新增 `:lang` 热切换命令、支持 `auto` / 无参回到系统语言自动选择、移除 `[ui] language` 配置项**。I18N-RT / I18N-AUDIT 中的 `[ui] language` 检测优先级为历史基线，由本批取代；旧 `config.toml` 中的 `[ui] language` 因 serde 忽略未知字段而静默失效，不破坏既有配置。

**MUST**

1. **IC-1 内部命令与热切换**：新增 `:lang [zh-CN|en-US|auto]`（无参等同 `auto`），全局命令，不受 `..` 行 / 结果视图 / 树视图守卫限制；S4 参数面板（`CMD_ARG_SCHEMAS`）直接给出 3 个可选参数及描述（`zh-CN` 中文、`en-US` 英文、`auto` 回到系统语言自动选择，见 I18N-LANG-ARGS-1）；参数为可用 locale 时立即 `rust_i18n::set_locale` 热切换并刷新文案，状态栏给出可读反馈；`auto` 或无参清除显式选择并回到 `LC_ALL` > `LANG` > `zh-CN` 自动选择；未知 locale 给可读错误（列出可用语言），不 panic、不改当前语言；同步 `COMMAND-CONTRACT.md` §5、GUIDE、README、`src/app/help.txt` 与 tutor 覆盖。
2. **IC-2 移除配置项与持久化**：移除 `UiConfig::language`、`language_or_default()`、`assets/config.default.toml` 中的 `language` 行及相关文档说明；命令显式选择的语言持久化在配置目录独立 `locale.toml`（`language = "<tag>"`，仅存命令选择，不写回 `config.toml`），`auto`/无参删除该文件；启动按「`locale.toml` 显式选择 > `LC_ALL` > `LANG` > `zh-CN`」解析，新会话沿用；缺译回退链与状态栏英文大写模式名不变。
3. **IC-3 回归与门禁**：覆盖语言解析、热切换、持久化/自动回退、错误分支与 `[ui] language` 忽略的自动化测试；`COMMAND_NAMES` 与 `doc_metrics.py` 命令覆盖计数同步；L0 全过。

**SIMPLIFIED**：仅热切换已外置的 UI / tutor 文案，未迁移硬编码文案仍按既有回退策略；新增语言仍=新增 `locales/*.toml` 资源并重编译。

**OUT_OF_SCOPE**：不引入 gettext 运行时或自动翻译未迁移 UI 文案；不把英文派生文档作为验收依据；不改变键位与状态栏模式名映射；不在 `config.toml` 保留 `[ui] language` 兼容开关。

## I18N-LANG-ARGS-1 — `:lang` 三参数候选与描述（2026-12-31 用户指令；见 COMMAND-CONTRACT §5）

**MUST**：在 `CMD_ARG_SCHEMAS` 登记 `lang`，S4 参数面板直接给出 3 个可选参数及描述：`zh-CN`（中文，默认与唯一事实源）、`en-US`（英文，派生初稿）、`auto`（回到系统语言自动选择，与无参同义）；`Enter` 填充选中值并留空格、再次回车执行；补静态 Schema 与 `build_arg_state` 回归，L0 全过。

**OUT_OF_SCOPE**：不新增运行时动态语言枚举或外部 `--help` 解析；不改变 `:lang` 热切换与持久化语义。

## SORT-HINT-CLEAN-1 — 移除中段 `[sort: ...]` 并右段显示多字段排序（2026-12-31 用户裁决；见 STATUSLINE-CONTRACT §2/§5 / NOTES）

**背景**：Normal 模式中段常驻渲染 `&tab.sort`（恒为左 pane），切标签后与焦点栏不一致、右栏聚焦时给出错误排序，且不受 MSG-TTL 过期；右段 `statusline_sort_prefix` 已按焦点栏统一显示排序，但仅含首字段。

**MUST**

1. **SHC-1 移除中段常驻排序**：删除 Normal 模式中段 `[sort: {field} {asc|desc}]` 渲染；不恢复为常驻左栏提示，排序结果提示仍由既有 `SM` / `:sort` 的瞬时 `msg` 承担（MSG-TTL 3 秒自动消失）。
2. **SHC-2 右段补多字段排序**：`statusline_sort_prefix` 用 `tab.focused_sort()` 的全部字段渲染紧凑多字段（如 `name↑,ext↓`），无显式排序仍为 `name↑`；frecency/recent 面板指示不变；pane 标题栏仍显示首字段（STATUSLINE-CONTRACT §2）。
3. **SHC-3 契约与回归**：同步 `STATUSLINE-CONTRACT.md` §5、`NOTES.md`；补右段多字段/焦点栏切换与中段无 `[sort: ...]` 回归，L0 全过。

**OUT_OF_SCOPE**：不在中段恢复任何常驻排序文案；不改变排序规则、`:sort` 参数与 pane 标题栏语义。

## GREP-PARENT-1 — `..` 行允许只读搜索（2026-12-31 用户反馈蒸馏；待确认）

**背景（现状核对）**：`src/app/exec.rs:4007-4021` 的 `..` 行统一守卫在命令分派前拒绝 `grep`/`find` 等未列入白名单的命令，产生 `` `..` 行仅导航（j 向下离开）: grep ``；而实际检索根 `physical_base` / `scope::grep_scope` (`src/app/exec.rs:2652-2666`、`src/app/scope.rs:64-82`) 本就指向焦点栏**当前目录**，不会递归上级。既有契约 `SEARCH-CONTRACT.md` §1.1、`SPEC` SCOPE-1 / FEAT-2、`ACCEPTANCE` SC-5 与测试 `scope1_grep_parent_row_is_never_a_search_root` 明确固化了「`..` 行拒绝 `:grep`」。

**MUST（待用户确认后执行）**

1. **GP-1 守卫白名单放行**：允许光标位于 `..` 行时执行 `:grep`（推荐同时放行只读 `:find`，待确认），按当前目录递归检索，不再出现 `` `..` 行仅导航（j 向下离开）: grep `` 提示；`..` 仍为渲染层虚拟行，不进入 entries / 选区 / 标记集合，永不作为检索根展开上级树；写操作、`:replace`、`:archive-index` 等既有 `..` 守卫不变。
2. **GP-2 契约与测试同步**：先行更新 `SEARCH-CONTRACT.md` §1.1、`SPEC` SCOPE-1/FEAT-2 注记、`ACCEPTANCE` SC-5、`NOTES.md`（含 SCOPE 决策修订）；改写 `scope1_grep_parent_row_is_never_a_search_root` 为「`..` 行 `:grep` 检索当前目录、不递归上级」并补 `:find` 口径回归；L0 全过。

**待确认项**：① 放行范围仅 `:grep` 还是 `:grep` + `:find`（推荐两者）；② 其余命令保留原 `` `..` 行仅导航（j 向下离开）`` 提示还是改为中性措辞（用户提出「不能鄙视 `../`」）。

**OUT_OF_SCOPE**：不改变 `..` 的虚拟行语义与写操作限制；不递归上级目录；不恢复「右栏仅导航」。

## MSG-TTL — 状态栏瞬时提示过期自动消失（2026-12-31 用户裁决；见 STATUSLINE-CONTRACT §5 / NOTES）

**背景（现状核对）**：瞬时提示是 TUI `run()` 循环的局部变量 `msg: Option<String>`（`src/app/mod.rs:2094`），无时间戳/TTL/定时器。`SM` 排序提示「已排序: 修改时间 desc」（`src/app/mod.rs:6369-6377`）、焦点切换 `Tab`/`Space` 与 `gt` 标签切换都不清空 `msg`，导致失效提示跨操作与跨标签常驻。用户裁决：**约 3 秒后直接清空**（不闪烁），焦点/标签切换时立即清除瞬时提示，后台进度与错误等持续提示豁免。

**MUST**

1. **MT-1 轻量过期机制**：复用主循环既有 `Instant` 与 `last_drawn_msg` / `idle_skip` 变更检测（不引入定时器框架），给瞬时提示附 3 秒过期时刻，到点直接清空并触发一次重绘；新提示立即覆盖旧提示并重计 TTL。
2. **MT-2 消息分类与上下文切换**：瞬时反馈（排序结果、复制/删除/搜索完成、边界提示等）自动过期；持续信息（归档索引进度、后台搜索/索引/连接/传输中、命令错误与失败/不支持/未知/只读/用法类报错、`:replace` 确认进度）豁免；焦点切换（`Tab`/`Space`）与标签切换（`gt`/`gT`）立即清除瞬时提示、保留持续提示。
3. **MT-3 契约与回归同步**：`STATUSLINE-CONTRACT.md` §5 定义 TTL 与豁免；修订 `SPEC` SCROLL-FIX MUST 3 / SIMPLIFIED（轻量化变更追踪与 3 秒过期并存）；将 `LIST` / `SEARCH` / `COMMAND` 契约中未落地的 1.5s / 下一次按键清除文案统一到本机制；补过期、切换清空与豁免回归测试，同步 ACCEPTANCE/NOTES/TASKS/STATE；L0 全过。

**SIMPLIFIED**：不引入定时器框架，仅在主循环事件/空闲检查中比较 `Instant`；不改变三段式布局与 `[ui] statusline_cmd` 的持久状态栏文本（与瞬时 `msg` 不同源）。

**OUT_OF_SCOPE**：闪烁后再清空；改变状态栏三段式结构与模式名映射；清除 `[ui] statusline_cmd` 外部生成器文本；引入独立定时器或后台线程。

## PHONE-REMOTE — 连接手机的远端支持（2026-12-31 用户提案与裁决；见 REMOTE-CONTRACT §14 / NOTES）

**背景与可行性结论**：远端列表现有三来源 `toml` / `ssh` / `temp` 均为 SSH 系协议，未覆盖手机。两条用户提问的结论：
① **scrcpy 本身不是文件协议**，它只是经 adb 做投屏与控制；scrcpy 可见的设备（含无线 `adb connect IP:5555`）都出现在 `adb devices` 中，
故手机接入以 **adb 为传输层**、新增 `AdbFs` 实现既有 `RemoteFs` trait，与 `Location::Remote` / `remote_sessions` 同构，
可作为远端列表条目并在 `l`/`Enter` 后进入 VFS 目录列表。
② **USB 文件传输（MTP）在 Linux 由 GVfs 自动挂载为长路径目录**（`/run/user/<uid>/gvfs/mtp:host=<厂商>_<型号>_<序列号>`），
文件管理器凭 GIO 显示名自动识别；rvifm 自动发现该挂载点并以友好别名列入远端列表，`l`/`Enter` 直接按 `Location::Physical` 打开，
复用本地浏览/复制/删除/撤销全链路；Windows/macOS 无通用 MTP 挂载路径，不自动发现，可手动填入已挂载路径。

**MUST**

1. **PR-1 `adb` 来源与 VFS**：远端列表新增来源 `adb`（自动解析 `adb devices` 的 serial 与状态；`unauthorized`/`offline` 仍在列表显示但进入时给可读提示），
   来源列 `adb`、IP/主机列显示设备 serial；`l`/`Enter` 经内联连接过渡进入 `Location::Remote`，由 `AdbFs`（调用外部 `adb` CLI，不新增 Rust crate 依赖）
   实现 `list`/`read`/`metadata` 及 **写操作（`write` 经 `adb push`、`create_dir`/`remove`/`rename` 经 `adb shell`）**，默认根 `/sdcard`（不存在回退 `/storage/emulated/0`）；
   进入后浏览/预览/写操作/撤销沿用既有远端链路（用户 2026-12-31 裁决：开放 `adb push` 写入，非只读）。
2. **PR-2 `mtp` 来源与长路径识别**：远端列表新增来源 `mtp`，在 Linux 扫描 `$XDG_RUNTIME_DIR/gvfs`、`/run/user/<uid>/gvfs`、`~/.gvfs` 下的 `mtp:host=*` 挂载点，
   名称取解码后的设备友好名（去掉 `mtp:host=` 与序列号尾巴，或 `gio info -a standard::display-name` 可用时取显示名），IP/主机列显示挂载点短路径（完整路径在 `w` 详情区可见）；
   `l`/`Enter` 直接以 `Location::Physical(挂载路径)` 打开，不另造 VFS 后端。
3. **PR-3 表单与持久化**：`remotes.toml` 的 `protocol` 扩展 `"adb"`（按 serial 连接、可选 `root`）与 `"mtp"`（`root` = 挂载绝对路径），
   F1 表单可手工填写手机条目一次并保存；`e`/`p`/`d`/`dd`/`u`、排序 `s/S` 来源序、S1/S2/S3 与详情区全部沿用 `REMOTE-CONTRACT` 既有语义。
4. **PR-4 契约与回归**：`REMOTE-CONTRACT.md` §14 定义两来源的状态 × 按键与列规则；`STATUSLINE-CONTRACT` / `GUIDE.md` / `help.txt` / `ACCEPTANCE.md` 同步；
   用可注入的假 `adb` 设备输出与假 GVfs 目录覆盖发现、排序、进入 VFS 与错误分支；真实手机人工验收 deferred；L0 全过。

**SIMPLIFIED**：不依赖 scrcpy 进程存在（只依赖 `adb`）；不解析 Android 非 `/sdcard` 权限模型，访问受限目录给可读错误；
MTP 仅自动发现 GVfs 已挂载目录，不自行调用 `gio mount` / FUSE / `libmtp`；来源排序扩展为 `toml < ssh < temp < adb < mtp`（按既有 §3.1 平局规则）。

**OUT_OF_SCOPE**：内建 adb 协议实现（不引入 Rust adb crate）、把 scrcpy 作为独立协议、Windows Shell MTP COM 命名空间解析、
macOS MTP 挂载、手机端 root/提权、在 MTP 自动挂载点之外写 FUSE 守护进程、改变既有 `toml`/`ssh`/`temp` 连接语义。

**门禁**：L0 全过；`REMOTE-CONTRACT` §14 有 TestBackend/纯函数回归；不自动发版。

## I18N-TRANSLATE — 用户发起的 i18n 资源与 tutor 英译同步（2026-12-31 用户指令；见 NOTES 同名节）

**背景**：用户明确发起「同步翻译 i18n，更新 tutor，注意读取最新代码及文档进度」。当前基线 HEAD `b5b7cf0`：
`locales/tutor.en-US.toml` 仅 15/154 项（其余缺译回退中文）、`locales/ui.en-US.toml` 与最新 `help.txt` 远端分组不一致、
7 份 `*.en.md` 派生文档基线多数停在 `6bdcebb`/`92d0630`/`262902c`，仍含旧 `[ui] language`、旧 tutor 统计（149 项 / 63/67）且未覆盖远端列表与手机 adb/MTP 支持。

**MUST**

1. **IT-1 文档先行**：SPEC / NOTES / TASKS / ACCEPTANCE §322 登记任务范围、基线 `b5b7cf0` 与审校口径（见 I18N §6）。
2. **IT-2 tutor 全量英译**：`locales/tutor.en-US.toml` 补齐 14 模块名/说明、`[guide]` 10 键与全部 **154 项** `prompt`/`expected`；
   稳定 ID、顺序与 `requires` 不变，缺译回退链仍保留；补断言验证 `en-US` 覆盖全部 154 项且不出现裸 key。
3. **IT-3 UI 资源与英文派生文档同步**：`locales/ui.zh-CN.toml` / `ui.en-US.toml` 同步最新 `help.txt` 远端分组与 27 键；
   `README.en.md`、`GUIDE.en.md`、`CHANGELOG.en.md`、`docs/COMPARISON.en.md`、`docs/CONTRACT-MATRICES.en.md`、
   `docs/SPEC.en.md`、`CONTRIBUTING.en.md` 对齐最新中文事实源与代码（含 `:lang`、远端列表、手机 adb/MTP、`SORT-HINT-CLEAN`、`MSG-TTL`、`I18N-LANG-ARGS` 等），
   头部基线统一更新为本批起点 `b5b7cf0`，版本号保持 `1.7.0`；`harness_check` R16 与 L0 全过。
4. **IT-M 人工审校 deferred**：英文译文由 Agent 出初稿、用户审校后合并（AGENTS §「发布前检查」）；英文派生文档不作为验收依据。

**SIMPLIFIED**：`src/app/help.txt` 与硬编码状态消息仍保持中文唯一事实源，不做全量 TUI 文案外置（沿用 I18N-RT 最小集边界）。

**OUT_OF_SCOPE**：不翻译 harness 文档（AGENTS / SPEC / TASKS / ACCEPTANCE / STATE / NOTES / PLAN / REVIEW / 契约全文）、
不动 `docs/JOURNEY.md` / `docs/AI-COST-CASE.md`、不触发版本 bump/tag/Release/publish、不把英文派生文档作为行为验收依据。

## FIX-ATTRS-PROGRESS-1 — 无挂起排序时后台元数据补齐静默（2026-12-31 用户裁决方案 A；见 NOTES 同名 CONFIRM）

**背景**：`drain_dir_loads` 在 `lazy_attrs`（默认 true）下对每次物理目录重载（含 `dd` 删除后的刷新）无条件投递后台元数据补齐；`drain_attrs_prefetch` 在末块 `done: false` 设「补齐元数据 k/n」，而后续 `done: true` 且无 `pending_sort` 时未清除，导致 `dd` 后状态栏误显示「补齐元数据 142/142」。

**MUST**

1. **FAP-1 仅挂起排序显示进度**：`drain_attrs_prefetch` 仅当该 pane 存在 `pending_sort`（用户请求了 size/mtime 排序）时返回「补齐元数据 k/n」进度与「元数据补齐完成，已自动排序」；无挂起排序的常规预取全程静默，`chunk.done` 时清除残留 progress，不覆盖其它 pane 的排序完成提示。
2. **FAP-2 回归与门禁**：补「目录加载触发预取但无挂起排序时 `drain_attrs_prefetch` 恒不返回进度、元数据仍补齐」回归；挂起排序自动应用与进度回归不变；L0 全过。

**OUT_OF_SCOPE**：不改变 `lazy_attrs` 后台补齐本身与 `drain_dir_loads` 触发条件；不改变 `pending_sort` 的排序应用语义。

## FIX-DD-MSG-1 — 单文件 `dd` 成功反馈（2027-01-01 用户裁决；见 NOTES CONFIRM）

**背景**：`execute_delete` 可恢复 `dd`（`ops::delete_to_trash` 成功）分支显式 `*msg = None`（`src/app/exec.rs:8550`），而 `DD` 永久删除、`tag delete`、远端 `dd` 均有成功提示；删除后状态栏直接空白，易被后台进度误认为删除反馈。用户裁决补「已删除 <name>（u 撤销）」3 秒瞬时提示（MSG-TTL 自动消失）。

**MUST**

1. **FDM-1 单删反馈**：本地可恢复 `dd` 成功后设 `*msg = Some(format!("已删除 {}（u 撤销）", name))`，其中 `name` 为文件/目录名；不改变 `DD` 永久删除、远端删除、`tag delete` 及权限提权分支既有文案与语义；提示纳入 MSG-TTL 3 秒过期并进入操作日志（MSGLOG）。
2. **FDM-2 回归与门禁**：补 `execute_delete` 成功反馈回归（含子路径名、撤销栈入栈、`msg` 文案），L0 全过。

**OUT_OF_SCOPE**：不改变删除走暂存与 `u` 撤销语义；不为批量/tag 删除改文案。

## MSGLOG — 进程内操作日志 `:messages`（2027-01-01 用户裁决；见 COMMAND-CONTRACT §5 / STATUSLINE-CONTRACT §3 / VIEW-CONTRACT）

**背景**：MSG-TTL 让 3 秒瞬时提示自动消失，用户希望可在进程内回看这些反馈；出于隐私，默认**绝不落盘**，仅进程内存缓存最近 100 条（可配置容量，但不写回配置文件），通过内部命令查看并复用文本预览组件。

**MUST**

1. **ML-1 内存环形缓冲**：`AppState` 持有 `VecDeque<MessageLogEntry>`（文本、时间、`kind`: info/error/progress），默认容量 100（`[ui] messages_limit` 读取，上限护栏如 1000）；唯一采集点在 `src/app/status_msg.rs` `StatusMessageState::tick`（`msg` 转为新的非空文本时记录，含 `Err` 分支 `mark_persistent()` 的错误提示）；连续重复文本去重、高频进度折叠为单条、多行消息按一条存储、日志视图自身提示不入日志；进程退出即清空，**任何分支均不写磁盘**。
2. **ML-2 内部命令**：新增 `:messages [clear]`（`:log` 已占用于 git 日志，故取 `:messages`），无参打开日志视图，`clear` 清空内存缓冲并给瞬时反馈；同步 `COMMAND_NAMES`、S4 参数 Schema、GUIDE / `src/app/help.txt` / tutor 覆盖与 `doc_metrics.py` 计数。
3. **ML-3 复用文本预览组件**：日志视图复用 `src/app/preview_nav.rs` `PreviewNav`（j/k 滚动、`gg`/`G`、`/` 搜索高亮、`n/N` 跳转、`v` 选区、`y`/`yy` 复制、`:N` 行号）与 `src/app/preview.rs` `render_view_box`，并接入 `handle_mouse` 滚轮、拖选与复制到剪贴板；`STATUSLINE-CONTRACT.md` §3 增 `MESSAGES` / `MESSAGES SEARCH` 映射与 `VIEW-CONTRACT.md` 只读行为说明。
4. **ML-4 回归与门禁**：覆盖环形上限/去重/进度折叠/无磁盘写入、`:messages` 开关与文本预览键位/鼠标复制、MSG-TTL 不清日志；L0 全过。

**SIMPLIFIED**：不提供按级别过滤、导出文件或跨进程复用；不新增 crate。

**OUT_OF_SCOPE**：任何形式的磁盘持久化（含配置开启落盘、临时文件、崩溃转储）；改动 `:log` git 命令或删除提示既有文案；改变 `PreviewNav` 既有键位。

## MSGLOG-UX-1 — `:messages` 完全复用 `w` 文本预览组件（2027-01-01 用户实测反馈；见 VIEW-CONTRACT §16 / STATUSLINE-CONTRACT §3 / NOTES）

**背景（现状核对）**：`render_messages_overlay` 自建了 `message_body_line` + `Paragraph::wrap` 的独立文本渲染，导致：① 标题带「（:messages，q 返回）」冗余括号、底部状态栏带自定义操作提示；② 无行号 gutter、无日志语法高亮、无共用 Search/CurSearch 样式；③ 以 `scroll` 直接作视口首行且未按内容高度钳制，只有 3 行时按 `j` 内容整体上移（用户实测）。既有 `w` 预览的 `render_text_viewer_lines`（`src/app/preview.rs:1445`）已具备行号 gutter、语法着色、匹配高亮与水平窗口，应作为唯一文本渲染实现。

**MUST**

1. **MX-1 单一文本渲染组件**：`:messages` 视图删除自建文本渲染，直接调用 `w` 预览的 `render_text_viewer_lines`（经 `SyntaxSource::Log` 提供日志专用语法高亮：时间 `[HH:MM:SS]`、级别 `[INFO]`/`[ERR ]`/`[PROG]`、成功/失败/撤销等关键字），显示行号 gutter 与 Search/CurSearch 命中样式；标题仅「操作日志」。
2. **MX-2 共享粘性视口**：在共享文本渲染（`render_view_path` 与 `render_text_viewer_lines`）按 `top = scroll.min(line_count.saturating_sub(content_height))` 推导视口首行并以 `scroll` 作当前行标记（`▶`），短内容（如仅 3 行）按 `j` 只移动当前行、内容不再整体上移；`PreviewNav` 键位与测试口径不变。
3. **MX-3 状态栏统一**：移除 `:messages` 底部自定义操作提示，中段留空；模式名沿用 `STATUSLINE-CONTRACT` §3 全局映射（`MESSAGES` / `MESSAGES SEARCH`），右段按全局 `preview_status_counts` 同源口径显示 `N/M`（搜索时匹配序/总数），无独立按键提示。
4. **MX-4 回归与门禁**：覆盖短内容 `j` 不滚内容、行号与日志高亮、标题与状态栏无提示、`:messages` 搜索/复制/鼠标仍可用；L0 全过。

**OUT_OF_SCOPE**：新日志命令或配置；落盘；改变 `PreviewNav` 既有键位与状态栏模式名映射表。

## CMD-ENTER-TAB / CMD-ARG-SEARCH — 命令与参数语义分离（2027-01-02 用户拍板；见 COMMAND-CONTRACT §3/§13）

**MUST**
1. **CET-1 命令匹配优先**：S1/S2 输入实时过滤（cmd frecency 排序，首项高亮）；首个 `Enter` 将选中命令/完整历史行回填输入行并追加一个空格，**停留编辑、不自动进入 S4**；输入行已带参数文本时直接执行原文；第二个 `Enter` 直接执行输入行。
2. **CET-2 `Tab` 专用于参数补全**：取消 S1/S2 `Tab`/`Shift-Tab` 候选导航（保留 `↑↓`/`Ctrl-J/K` 与 S2 `j/k`）；`Tab` 在当前命令有参数候选（内部 Schema / 外部 `--help`）时进入 S4，无候选时提示「无参数信息」且不进面板；S4 `Enter` 填充选中参数（尾随一个空格）并**回到编辑态**，不自动执行；`Esc` 返回 S1/S2、`Ctrl-C` 取消。
3. **CAS-1 S4 `/` 参数搜索**：S4 Normal 按 `/` 进入搜索子态：输入字符/退格对参数名与说明做大小写不敏感子串实时过滤，`↑↓`/`j/k` 在过滤结果中导航；`Enter` **直接确认并回填**选中参数（按完整输入行重建补全态、同步状态栏命令输入区），`Esc` 清空过滤回 S4 Normal，`Ctrl-C` 退出命令模式（2027-01-02 人工复验后由两段式改为一段式）。
4. **回归与文档**：纯函数与状态机测试覆盖首 Enter 只回填、Tab 激活、无候选提示、S4 `/` 过滤/导航/退出；同步 COMMAND-CONTRACT §2/§3/§5/§7/§13、GUIDE、help.txt、TASKS/ACCEPTANCE/NOTES/PLAN/STATE；L0 全过。

**OUT_OF_SCOPE**
- 第一版不做 S4 多参数槽位递进管理，也不启用 kitty keyboard 增强协议以区分 `Ctrl-Enter`。
