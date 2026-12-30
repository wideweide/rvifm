# FRECENCY-CONTRACT

> 本文定义 rvifm frecency 模块（redb 存储、CLI 子命令、shell 集成、Neovim 集成）的
> 行为契约。只写行为规则与边界，不写实现细节与设计理由。
>
> 理由见 `NOTES.md`，需求分级见 `SPEC.md`，教程见 `GUIDE.md`，验证见 `ACCEPTANCE.md`，
> 执行硬约束见 `AGENTS.md` §5.3。

---

## 1. 入口与范围

| 入口 | 数据源 | 行为 |
|---|---|---|
| `rvifm record --topic <t> [--keyword <kw>] <path>` | 用户/shell/TUI 调用 | 追加事件到 redb events 表（**唯一写入入口**） |
| `rvifm pick [--topic <t>] [query]` | stdin 喂候选 | 按 frecency 打分排序候选，交互或非交互输出选中项 |
| `rvifm list [--topic <t>] [--query <q>] [--limit N] [--json]` | frecency redb DB | 直接列出历史条目（按 score 排序），非交互或交互选择 |
| `rvifm cmd [query]` | shell 历史文件 | 按命令名 frecency 排序的命令行选择器 |
| `rvifm maintenance compact` | redb events/snapshot | 手动 compaction |
| `rvifm maintenance clean-tmp` | redb snapshot | 清理临时目录前缀记录 |
| `rvifm init bash\|zsh\|fish\|powershell` | — | 输出 shell 集成脚本（cd-record + Ctrl-T + `j`/`ji`/`o`/`M` 导航函数；powershell 仅 cd-record + Ctrl-T，其中 Ctrl-T 同样调用 `list --topic dir --interactive`） |
| `rvifm recent --topic <dir\|file\|cmd> --within <N> <path>` | redb events | 只读判断该 topic/path 是否在最近 N 秒有事件（退出 0/1；供 Neovim 5s 去重） |
| TUI 内 `o` | redb DB | 交互选择 unified 历史（dir + file），默认 Frecency 排序模式 |
| TUI 内 `:recent` | redb DB | 以 Recent 排序模式打开同一 `o` 面板（按 `last_visit` 倒序） |
| TUI 内 `:` / `↑/↓` | cmd topic | 命令历史补全 |

**范围**：rvifm 内置 frecency 模块自身。本文不涉及原独立 frecency 项目
（`/home/dlt/Source/frecency/`，Bash+SQLite+fzf）——后者是历史上游，rvifm 方案旨在
**取代**它，但数据格式不兼容（redb vs SQLite）。

---

## 2. 数据模型

### 2.1 三层模型

```
EntryRecord (events 表, append-only)
   ↓ compaction（读方惰性触发 / maintenance compact 手动）
SnapshotEntry (snapshot 表, key = path + topic)
   ↓ 启动时重放（snapshot + events_since(last_compaction)）
ScoredEntry (运行时排序用)
```

### 2.2 Topic

| topic | 含义 | 写入方 |
|---|---|---|
| `dir` | 目录跳转历史 | shell cd、rvifm TUI 跳转、Neovim 不写 |
| `file` | 文件打开历史 | rvifm TUI 打开、Neovim 打开文件、shell 不写 |
| `cmd` | shell 命令历史 | TUI 内 `:` 命令执行成功后 |

### 2.3 Event Kind（`EntryRecord.kind`）

| kind | 触发 | 时钟推进 |
|---|---|---|
| `Navigate` | `record --topic dir`；`record --topic file` 默认（CLI 无 keyword 且非 cmd） | 对应 dir/file 时钟 +1 |
| `Open` | TUI 内打开文件成功（`record_file_open`，含归档成员临时副本） | file 时钟 +1 |
| `Command` | `record --topic cmd` 或 TUI `:` 执行 | cmd 时钟 +1 |
| `Keyword` | `record --keyword <kw>` | **不推进类型时钟**（纯元数据；全局事件序号仍递增） |
| `Remove` | TUI 内 `d` 删除条目 | **不推进类型时钟**（墓碑） |

- `Keyword` / `Remove` 不新增访问分数；写入 `dir` / `file` 条目的非空 keyword 时，先为同 keyword 的其它 `dir` / `file` 条目追加空 keyword 事件清除旧标记（保留分数与历史），保证路径书签单槽；`cmd` topic 命令书签独立，不受路径书签写入或清除影响。
- compaction 合并必须与实时重放一致：保留 `Keyword` 事件的 keyword 变更与 `Remove` 墓碑删除语义。

### 2.4 存储位置

- DB：`${XDG_DATA_HOME:-~/.local/share}/rvifm/frecency.redb`（Windows：`%LOCALAPPDATA%\rvifm\frecency.redb`）
- 降级：写入失败时落 `<db_dir>/events.pending` 纯文本文件，下次启动合并
- **没有后台守护进程**；compaction 由读方启动时惰性触发或 `maintenance compact` 手动执行

---

## 3. CLI 子命令契约

### 3.1 `rvifm record`（唯一写入入口，红线）

| 项 | 契约 |
|---|---|
| 参数 | `--topic <dir\|file\|cmd>`（缺省 dir）、`--keyword <kw>`（可选）、`<path>`（必填，位置参数） |
| 行为 | 构造 `EntryRecord`，按 `--keyword` 决定 `kind`（有 keyword → `Keyword`，有 topic=cmd → `Command`，否则 `Navigate`）；经 `IGNORE_PATTERNS` 过滤后追加到 events |
| 路径规范化 | 内部统一 `/`（Windows 反斜杠替换） |
| 失败语义 | 写 redb 失败 → 降级 `events.pending`；静默不报错 |
| **红线** | 不得在 pick/list/cmd 内调用；不得在 TUI 启动时批量写；`record` 是唯一写入入口 |

### 3.2 `rvifm pick`（只读模糊选择器，红线）

| 项 | 契约 |
|---|---|
| 参数 | `--topic <dir\|file>`（默认 dir）、`--query <q>`、`--no-sort`、`--select-1`、`--exit-0`、`--print0`、`--multi`、`--preview`/`--height`（接受并忽略，预览内置、高度自适应）、`<query>`（位置参数） |
| stdin | 读候选列表（每行一个路径）；**stdin 为 TTY 时报错退出**（防止用户直跑时空白） |
| 评分 | 候选按 `--topic` 查 frecency 分数；无对应条目 → 0.0（**不得以其它 topic 兜底**） |
| stdout 非 TTY | fzf filter 语义：输出全部命中候选（按 score 降序）；`--select-1` 唯一命中直接输出；`--exit-0` 空匹配退出 0 |
| stdout 为 TTY | 进 ratatui 自绘交互选择器（界面见下）；`Enter`/`l` 输出选中路径到 stdout；取消/无匹配退出码 1 |
| 界面 | 居中弹窗：宽 90%、高 80%（按终端尺寸整数取整，至少 1×1 并钳制到终端范围），圆角外边框（rounded corners）；固定视口叠加（`Viewport::Fixed`，不切 alternate screen），仅清除/绘制弹窗矩形并铺主题 surface，边框之外保留调用方终端已有内容（tmux/byobu 下同样按固定区域叠加），退出时仅清弹窗区域并恢复光标/raw 模式；弹窗内自上而下：标题/搜索输入行 1 行（与右侧预览路径标题同一行左右分栏，路径标题不再低一行）、候选列表（图标 + 全路径 + 与目录列表同源类型着色 + 右对齐 score 列，分数至少 4 位小数 `{:>8.4}`，查询命中黄底黑字高亮、未命中保留类型色，无边框，与 TUI frecency 面板同源）、可选右侧预览窗格（`w` 开关，`[frecency] pick_preview` 默认 `true` 初次即显示、可设 `false` 关闭；`w` 切换不写「已打开/已关闭预览」状态提示；主体宽 ≥60 列时左右各 50%，窄终端隐藏预览；预览圆角方框自标题行下一行开始；图像与文本与 TUI 同源 `ImageEngine`/`render_preview`，归档/Office/PDF/未知类型仅显示同源 METADATA 面板以不阻塞光标高亮）、底部状态栏（左段模式 badge、中段 Visual 计数/只读提示、右段 `N/M`） |
| 候选过滤/排序 | 与 TUI `o` 共用 `filter_jump`/`grade_for_multi`（keyword 命中置顶→最后路径段精确/前缀/包含→中间段→子串→score→path；多词以最后词/完整查询定档，乱序降为 Substring 上限）；候选项携带 keyword 参与匹配；空查询按 score/path |
| 标题行 | SEARCH 走共享搜索输入行（`/` + query + 闪烁光标 + 下划线，`render_search_input_line`）；NORMAL/VISUAL 显示 `Frecency - [filter <query>]`（query 空时仅 `Frecency`），标题行不显示模式名 |
| 模式 | 默认 SEARCH；`Esc` SEARCH→NORMAL（保留 query、过滤与光标夹紧），NORMAL `Esc`→取消退出码 1；NORMAL `/`→SEARCH（保留 query、光标归 0）；NORMAL `c` 清空 query 留在 NORMAL；NORMAL `v` 进入 VISUAL（锚点=当前光标），VISUAL `v`/`Esc`→NORMAL；状态栏模式名遵循 STATUSLINE-CONTRACT §3：`FRECENCY SEARCH` / `FRECENCY NORMAL` / `FRECENCY VISUAL` |
| SEARCH 键位 | 可打印字符（含 `j`/`k`/`q`/`w`/`v` 等）追加到 query；`Backspace` 退格；`Ctrl-U` 清空 query；`Ctrl-J`/`Ctrl-K` 与 `↑`/`↓` 移动候选；`Enter` 选中当前候选（无候选按无匹配退出 1）；`Esc` 回 NORMAL；`Ctrl-C` 任意模式立即取消退出 1 |
| NORMAL 键位 | `j`/`k`/`↑`/`↓` 移动；`gg`/`G` 首/末；`Enter`/`l` 选中输出（无候选退出 1）；`/` 进 SEARCH；`c` 清空 query；`w` 开关预览；`v` 进 VISUAL；`yf`/`yn`/`yc`/`yC` 复制路径/基名/文件对象/文件内容（同 TUI frecency，只写剪贴板不写 redb）；`dd`/`r`/`u` 只读提示、不写存储；`gi`/`e` 仅提示该选择器不支持；其它可打印字符忽略并提示 NORMAL 按 `/` 进入搜索 |
| VISUAL 键位 | `j`/`k`/`↑`/`↓`/`gg`/`G` 移动光标并扩展选区；`t` 提交选区为内存标记（状态显示 `已标记 N 项`）并退出 VISUAL；`y` 按选区复制；`d`/`u` 只读提示；`v`/`Esc` 退出 VISUAL；`Enter`/`l` 选中当前；其余键落回 NORMAL 语义 |
| **红线** | 纯只读：不调 `record_impl`、不写 redb/events.pending、不更新 `global_tick`；`dd`/`r`/`u` 等 TUI 写操作不执行（仅只读提示）；唯一输出是选中后写 stdout；不启动外部编辑器/git TUI |

### 3.3 `rvifm list`（历史列表，新增，只读）

| 项 | 契约 |
|---|---|
| 参数 | `--topic <dir\|file\|cmd\|unified>`（默认 unified）、`--query <term>`（可选）、`--limit N`（默认 0 = 全部）、`--json`（可选）、`--interactive`（强制交互选择器） |
| 数据源 | frecency redb DB（unified → `unified_ranked_entries_at` → `replay_unified`；其余 topic → `pick_ranked_entries_at` → per-type 重放） |
| `--topic unified` | dir + file 事件按**全局事件序号**混合 aging（λ = `lambda_unified` 0.005），与 TUI `o`（`replay_unified`）同源；cmd 不参与 |
| `--query` 过滤 | 与 TUI `o`/外部 picker 共用 `filter_jump` + `grade_for_multi` 排序（keyword 命中置顶→最后路径段精确/前缀/包含→中间段→子串→score→path；多词最后词定档，乱序降级；不对无匹配条目显示）；`--json` 保持 `score` 原值不截断 |
| stdout 非 TTY | 每行一个路径（按 score 降序）；`--json` 时每行一个 JSON 对象 `{"path","topic","score","keyword"}` |
| stdout 为 TTY | 直接进 `pick_interactive`（等价 `rvifm list \| rvifm pick`，但少一次 fork） |
| `--interactive` | 即使 stdout 非 TTY 也进交互选择器：UI 渲染到 `/dev/tty`，选中路径写到 stdout（供 shell 命令替换捕获）；无 TTY 时返回可读错误 |
| 退出码 | 无匹配 → 1；`--query` 空且历史空 → 0（与 pick --exit-0 对齐） |
| **红线** | 纯只读：不调 `record_impl`、不写 events、不推进 tick |

### 3.4 `rvifm cmd`（shell 命令历史选择）

| 项 | 契约 |
|---|---|
| 参数 | `<query>`（位置参数，可选） |
| 数据源 | `~/.bash_history` / `~/.zsh_history` / fish 历史（经 `shell_history::read_all_commands`） |
| 评分 | 按命令名（首词）在 cmd topic 的 frecency 分数排序 |
| stdout 非 TTY | 输出全部命中命令行（按 score 降序）；无匹配退出 1 |
| stdout 为 TTY | 进 `pick_interactive`（命令历史态 badge `CMD SEARCH/NORMAL/VISUAL`；交互态 `M`（NORMAL）/`Ctrl-R`（任意模式）切换 Frecency ↔ 时间倒序，预览显示完整命令行、Frecency 评分、最近使用与记录状态；不写 redb） |
| **红线** | 纯只读：不写 redb、不更新 `global_tick` |

### 3.5 `rvifm maintenance compact`

| 项 | 契约 |
|---|---|
| 行为 | 把 events 表全部条目合并到 snapshot，清空 events（保留 last_compaction 标记）；**先合并降级 `events.pending` 再压实** |
| 触发 | 读方启动时惰性触发（容量超限时）或本命令手动调用 |
| 并发 | redb 短事务 + 有限重试（3 次、退避 10ms）；失败降级 `events.pending` |

### 3.6 `rvifm init <shell>`

| shell | 输出脚本内容 |
|---|---|
| bash | cd 后 record（PROMPT_COMMAND）+ Ctrl-T 调 `list --topic dir --interactive` + `j`/`ji`/`o`/`M` 函数 |
| zsh | cd 后 record（add-zsh-hook chpwd）+ Ctrl-T 调 `list --topic dir --interactive` + 同上函数 |
| fish | cd 后 record（`--on-variable PWD`）+ Ctrl-T 调 `list --topic dir --interactive` + 同上函数（参数用 `$argv` 拼接，不写 fish 不支持的 `$*`） |
| powershell | cd 后 record（prompt 函数）+ Ctrl-T 调 `list --topic dir --interactive`（PSReadLine Insert；不调无管道输入的 `pick`） |

**脚本只输出，不写用户 rc 文件**（SPEC OUT_OF_SCOPE）。用户自己 `eval "$(rvifm init bash)"`。

---

## 4. Shell 集成函数契约（`rvifm init` 输出）

| 函数 | 语义 | 实现（参考，非契约） |
|---|---|---|
| `j [query]` | cd 到最优匹配目录（cd 兼容） | 空参 → `$HOME`；单参 `-` → 上一目录（fish 用 `cd -`，其 `builtin cd` 不支持 `-`）；单参且为已存在目录 → 直接进入；否则取 `rvifm list --topic dir --query "$*"` 首行最优匹配并 `builtin/command cd`；无匹配 stderr 报错、退出 1 |
| `ji [query]` | 交互目录选择器并进入选中目录 | `rvifm list --topic dir --interactive [--query ...]` 捕获选中路径后 cd；取消/空输出安静返回 0 |
| `o [query]` | unified 历史跳转（对齐原项目 o） | 单参已存在目录 → cd、已存在文件 → 输出绝对路径；非空 query → 取 `rvifm list --topic unified --query "$*"` 首行；空参 → `--interactive` 交互选择；选中目录 cd，选中文件输出绝对路径；无匹配 stderr 报错、退出 1 |
| `M <kw>` | 给当前 `$PWD` 打关键词书签 | `rvifm record --topic dir --keyword <kw> "$PWD"` |

**不对齐 `J`/`jc`/`je`（2026-12-17 用户裁决）**：原项目的 shell `J`（选文件输出路径）/`jc`（选文件复制剪贴板）/`je`（选文件编辑）不再提供，认为命令过多且难记；`rvifm init` 输出不定义这三个函数。TUI 内 `:J` 命令不受影响，保持既有。**冲突警告**：脚本头部注释「如 `j`/`ji`/`o`/`M` 与现有 alias 冲突，手动改名」。

---

## 5. Neovim 集成契约

| 项 | 契约 |
|---|---|
| 钩子 | `BufReadPre`（保存输入路径）+ `BufReadPost` + `BufNewFile` |
| 行为 | 取当前 buffer 绝对路径（跳过空路径/目录/buftype 非空/URI），异步调 `rvifm record --topic file <path>`；相对路径沿用用户输入形式，并在 cwd 与 `$PWD` 同 inode 时使用 `$PWD` 保留符号链接路径 |
| 去重 | 与独立项目对齐：打开已有 buffer 前先 `rvifm recent --topic file --within 5 <path>`；最近 5 秒已有该精确路径的 file 事件则跳过本次 record（避免 rvifm 打开文件记录后 Neovim 钩子重复计分）；`BufNewFile` 无法被 vifm 预先记录，直接 record |
| 失败 | `jobstart` 失败静默（不阻塞 Neovim） |

### 5.1 `integrate/install.sh`（安装与自动注册，FRE-INTEG）

| 项 | 契约 |
|---|---|
| 检测 | 无参数时自动检测可用 shell（bash/fish/zsh，fish 需 `command -v fish`）与 Neovim 配置；也可显式传 shell 名限定（`bash|zsh|fish`） |
| shell 注册 | 向对应 rc 文件（`~/.bashrc`、`~/.zshrc`、`~/.config/fish/config.fish`）追加带标记的幂等注册行（bash/zsh `eval "$(rvifm init <shell>)"`；fish `rvifm init fish \| source`）；已含 `rvifm init` 则跳过；检测到旧 frecency 集成标记/行则报告冲突并跳过该目标；每个 shell 都输出明确状态（已注册/已存在/未安装跳过） |
| Neovim 自动注册 | 若 `~/.config/nvim/init.lua` 存在：复制 `nvim-rvifm-frecency.lua` 到 `~/.config/nvim/rvifm-frecency.lua`，并在 `init.lua` 追加标记 `-- #rvifm frecency for nvim` + `dofile("<安装后路径>")`；已有该标记或已引用 `rvifm-frecency.lua` 则跳过；检测到旧 `#frecency for nvim` 标记则报告冲突并跳过；`init.lua` 不存在时仍安装副本并打印手动加入提示（不创建 init.lua） |
| 选项 | `--dry-run` 只预览不写入；`--unregister` 删除已注册标记块；`--uninstall` 额外删除安装的 Lua 副本；自检 `rvifm --version` / `rvifm list` 失败即中止 |
| 约束 | 不修改旧 frecency 项目的文件；不自动安装/替换 rvifm 二进制；不写配置项；重复运行幂等 |

---

## 6. 与原独立 frecency 项目的差异（迁移边界）

| 维度 | 原项目（Bash+SQLite+fzf） | rvifm 方案 |
|---|---|---|
| 存储 | SQLite WAL `file.db`（`entries`/`dir_entries`/`file_entries`） | redb `frecency.redb`（events/snapshot/meta） |
| 评分 | EMS 指数衰减（事件时钟 + LAMBDA） | 同模型（replay 重放计算） |
| UI | fzf（NORMAL/SEARCH 双模；90%×80% 圆角弹窗） | ratatui 自绘居中圆角弹窗（90%×80%；SEARCH/NORMAL/VISUAL 键位与 TUI frecency 面板对齐；标题/列表/预览/状态栏同源） |
| picker 写操作 | `d`/`r`/`u` 直接改 SQLite/撤销 | TUI frecency 支持；终端选择器 `dd`/`r`/`u` 仅提示只读、不写 redb（只读红线） |
| picker 外部动作 | `v` 预览、`e` 编辑、`g` git TUI | `w` 内置同源预览；`e`/`gi` 在终端选择器仅提示不支持（不挂起弹窗/不启动外部程序） |
| 依赖 | sqlite3 ≥ 3.35 + exp()、fzf ≥ 0.48、flock、gawk | rvifm 二进制本身（Rust 编译） |
| 历史迁移 | — | **不迁移**：旧 SQLite 历史废弃，新历史从 0 开始 |
| shell remove | `frecency file remove` + undo | **shell 端未实现**（用 rvifm TUI 内 `d` 键） |
| shell 辅助命令 | `J` / `jc` / `je` | 不提供（2026-12-17 用户裁决不对齐：命令过多难记；`J` shell 函数移除，TUI `:J` 保留） |

---

## 7. 与其它文档的关系

| 文档 | 关系 |
|---|---|
| `AGENTS.md` §5.3 | frecency 硬约束（record 唯一写入入口、pick 只读、无后台守护进程）——**优先级最高** |
| `SPEC.md` §4.6 | 需求分级（MUST / SIMPLIFIED / OUT_OF_SCOPE） |
| `NOTES.md` §4.5 | 为什么这么定（grade 0-7、type clock、pending 降级） |
| `ACCEPTANCE.md` | 各 CLI 子命令、shell 集成、Neovim 集成的验收标准 |
| `GUIDE.md` | 用户教程（`j`/`ji`/`o`/`M` 怎么用） |
| `STATUSLINE-CONTRACT.md` | TUI 内 frecency 相关状态栏提示 |

---

## 8. 红线汇总（违反即回退）

1. `record` 是**唯一**写入入口；`pick`/`list`/`cmd` 纯只读。
2. 不得在 `pick`/`list`/`cmd` 内调用 `record_impl`、写 events、推进 tick。
3. 不得引入 SQLite、fzf 二进制、外部 shell 预览命令作为依赖。
4. 不得在 TUI 事件循环内同步执行 frecency 命令（用后台线程或进程外调用）。
5. 并发用 redb 短事务 + 有限重试（3 次、退避 10ms）；失败降级 `events.pending`。
6. 不与 rvifm TUI 内建的 marks/bookmark 冲突——`record --keyword` 是元数据事件，
   不推进时钟、不加分，只是给已有条目打标签。
7. **开发/测试构建（FIX-FRECENCY-DEV-1）不得读写生产 `frecency.redb`**：debug 构建使用
   `frecency_data_dir()`（默认 `rvifm-dev` 或显式 `RVIFM_DATA_DIR`），release 才使用 `rvifm`；
   `events.pending` 与数据库同目录，避免多实例/多 Agent 并发触发 redb 独占锁报错。


### 3.2.1 外部选择器预览与多词分级（UX-FIX-1218，2026-12-18）

- `[frecency] pick_preview` 默认 `true`，只影响外部 `pick` / `list --interactive` 初次打开是否显示预览；TUI frecency 面板仍由 `[preview] frecency_preview`（默认 `false`）控制。
- 分数显示在 TUI frecency 面板与外部选择器统一为至少 4 位小数（宽度 8 字符右对齐），不再因 1 位小数显示成 `0.0`。
- 多词分级：所有词命中前提下，keyword 用完整查询匹配（包含/前缀均置顶），路径档位由最后词决定最后路径段的精确(5)/前缀(4)/包含(3)/中间段(2)/子串(1)；词序乱序时上限降为 Substring；无匹配返回 None 不显示。


## 9. UX-FIX-1219 删除同步、外部弹窗保留底层与结果配色（2026-12-19）

| 状态 × 输入 | 行为 | 实现/回归 |
| --- | --- | --- |
| TUI `dd`/`DD`/右键/`:tag delete` 删除物理文件或目录成功 | 同步移除 frecency 中对应 `dir`/`file` 条目（目录按路径边界递归清理子路径；`cmd` topic 不受影响）；删除失败不写墓碑；归档/远端不处理本地记录 | `ux_fix_1219_delete_syncs_frecency_and_undo_restores` / `ux_fix_1219_permanent_dir_delete_prunes_frecency_subtree` / `ux_fix_1219_tag_delete_syncs_frecency` |
| `u` 撤销删除成功 | 恢复删除时移除的 frecency 条目（追加恢复事件；分数重放重建） | 同上 |
| 外部 `pick`/`list --interactive` 渲染 | 固定弹窗视口、不进入 alternate screen；弹窗内主题 surface 不透明；边框外终端内容保留；退出仅 Clear 弹窗区域并恢复光标；预览路径标题与左侧 Frecency/搜索标题同行 | `ux_fix_1219_pick_popup_preserves_outside_and_title_aligns` |
| 外部选择器/TUI frecency/`O`/`:find` 候选名称 | 与目录列表同源 `FileTypeClass`/`filetype_style` 着色；选中反显行不叠前景色；查询命中黄底黑字，未命中片段保留类型色 | `ux_fix_1219_highlight_query_spans_styled_preserves_base_style` / `ux_fix_1219_file_type_class_for_path_matches_directory_listing` |
| `:keyword` | TUI 命令移除（不在 `COMMAND_NAMES`/help/tutor/GUIDE）；路径书签统一 `:bmark` 族/`m<char>`/`'<char>`；`rvifm record --keyword` 与 shell `M` 保留；`'` 未命中提示不再引用 `:keyword` | `doc_metrics.py`（61/66，92.4%） |

## 10. TUI 面板排序模式（RECENT-1，2026-12-21）

- **SortMode**：TUI `o` 面板（`FrecencyPane`）持有排序模式 `Frecency | Recent`，默认 `Frecency`。
  - `Frecency`：按既有 frecency 评分/分级排序（`o` / `:j` / `:J` 入口）。
  - `Recent`：同一数据源（redb 只读重放 + 会话内访问合并）按 `last_visit` 时间倒序（同时间按 score 降序）；仅排序视图变化，不改变评分逻辑、存储或写入入口。
- **入口**：`:recent` 以 `Recent` 模式打开焦点 pane 的同一 `o` 面板（不再使用独立浮层 UI）。
- **`M` 切换键**：仅 S2（Normal）生效，切换 `Frecency ↔ Recent`；S1（Search）下 `M` 仍是输入字符（追加 query）；`preview_focus` / Visual / 二次确认期间不触发。
- **重排与光标**：切换后从同一数据源重载目标模式条目并重排；光标尽量保持在同一 `path` 条目上（按过滤后列表定位），找不到则归 0。
- **状态栏模式名**：按 SortMode 映射——`FRECENCY SEARCH/NORMAL/VISUAL/VIEW` ↔ `RECENT SEARCH/NORMAL/VISUAL/VIEW`；右段排序指示对应 `frecency↓` / `recent↓`。
- **边界**：不改变 SEARCH-CONTRACT 的搜索结果排序（那是匹配度排序）；不持久化 SortMode（仅面板会话态）；不新增 crate/配置项。

## 11. TUI `o` 面板外部动作与多选清理（SA1-FOLLOWUP-1，2026-12-29）

| 维度 | 行为 |
|---|---|
| `e`（Normal / Visual） | 编辑当前结果文件（目录提示「目录不支持编辑」）：与目录列表、`O`/`:find` S2 共用 `edit_file_external`——`[ui] terminal_in_new_window` + tmux/screen 可用时新窗口打开 `$EDITOR`（标题先行，不覆盖 rvifm TUI），否则回退挂起当前 pane；**不关闭 `o` 面板** |
| `s`（Normal） | 在当前结果所在目录（文件取父目录、目录取自身，无结果回焦点目录）启动 shell，新窗口优先（标题先行），否则回退当前 pane；与 `O`/`:find` S2 `s` 同语义 |
| `gi`（Normal） | 保持既有语义：基于当前结果目录向上查找 git 仓库并启动探测到的 git TUI（新窗口优先） |
| `Esc`（Normal） | 两段式：存在 Visual 选区或 `state.frecency_tags` 时第一下仅清空它们（留在面板），再按 `Esc` 关闭面板；Visual 态 `v`/`Esc` 仅清 Visual、不清已提交 tags |
| 关闭与新开 | Esc / Enter / `l` / 鼠标两击关闭面板及新开 `o`/`:recent`/`:j`/`:J` 面板均清零 `state.frecency_tags`，多选状态不跨会话残留 |

## 10. CMD-UX-B1/B2/B3 — fish 历史、`jr` 与 `cmd` 排序切换（2026-12-30；见 SPEC FH-1/JR-1/CST-1）

| 项 | 契约 |
|---|---|
| `§3.4 rvifm cmd` 数据源 | 实时读取 bash / zsh / fish 历史文件（fish：`~/.local/share/fish/fish_history`，`- cmd:` / `when:`），按 cmd topic frecency 分数加权；不依赖 TUI 启动批量导入；交互态 `M` / `Ctrl-R` 切换 frecency ↔ 时间倒序，预览显示完整命令行与 cmd 使用统计 |
| `§3.6 rvifm init` 函数 | 新增 `jr [query]`：`rvifm cmd` 交互选择并把选中命令行插入当前输入行（不直接执行） |
| `§3.6` 键绑定冲突 | `Ctrl-T` 与可选 `Ctrl-R`（`RVIFM_BIND_CTRL_R=1` 显式启用）绑定前检测当前绑定：已绑到非 rvifm 函数则 stderr 提示并跳过，不静默覆盖 fzf；脚本只输出、不写 rc、不交互阻塞 |
| `§4` 函数表 | 追加 `jr [query]` |
| 红线补充 | B4 明确不做：不新增 shell `preexec` 实时 `record --topic cmd` hook；`record` 仍是唯一写入入口，`pick`/`cmd` 纯只读不写 |
