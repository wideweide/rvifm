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
| `rvifm init bash\|zsh\|fish\|powershell` | — | 输出 shell 集成脚本（cd-record + Ctrl-T + 导航函数） |
| TUI 内 `o` | redb DB | 交互选择 unified 历史（dir + file） |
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
| `Navigate` | `record --topic dir` | dir 时钟 +1 |
| `Open` | `record --topic file`（含 TUI 内打开） | file 时钟 +1 |
| `Command` | `record --topic cmd` 或 TUI `:` 执行 | cmd 时钟 +1 |
| `Keyword` | `record --keyword <kw>` | **不推进时钟**（纯元数据） |
| `Remove` | TUI 内 `d` 删除条目 | **不推进时钟**（墓碑） |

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
| stdout 为 TTY | 进 ratatui 自绘交互选择器；Enter 输出选中路径到 stdout；Esc/Ctrl-C 退出码 1 |
| **红线** | 纯只读：不写 redb、不更新 `global_tick`、选中后只输出到 stdout |

### 3.3 `rvifm list`（历史列表，新增，只读）

| 项 | 契约 |
|---|---|
| 参数 | `--topic <dir\|file\|cmd\|unified>`（默认 unified）、`--query <term>`（可选）、`--limit N`（默认 0 = 全部）、`--json`（可选） |
| 数据源 | frecency redb DB（unified → `unified_ranked_entries_at` → `replay_unified`；其余 topic → `pick_ranked_entries_at` → per-type 重放） |
| `--topic unified` | dir + file 事件按**全局事件序号**混合 aging（λ = `lambda_unified` 0.005），与 TUI `o`（`replay_unified`）同源；cmd 不参与 |
| `--query` 过滤 | 叶子/全路径 ci 子串（复用 `ci_contains`）；命中 keyword 字段的条目**纳入结果且置顶**（grade 7） |
| stdout 非 TTY | 每行一个路径（按 score 降序）；`--json` 时每行一个 JSON 对象 `{"path","topic","score","keyword"}` |
| stdout 为 TTY | 直接进 `pick_interactive`（等价 `rvifm list \| rvifm pick`，但少一次 fork） |
| 退出码 | 无匹配 → 1；`--query` 空且历史空 → 0（与 pick --exit-0 对齐） |
| **红线** | 纯只读：不调 `record_impl`、不写 events、不推进 tick |

### 3.4 `rvifm cmd`（shell 命令历史选择）

| 项 | 契约 |
|---|---|
| 参数 | `<query>`（位置参数，可选） |
| 数据源 | `~/.bash_history` / `~/.zsh_history` / fish 历史（经 `shell_history::read_all_commands`） |
| 评分 | 按命令名（首词）在 cmd topic 的 frecency 分数排序 |
| stdout 非 TTY | 输出全部命中命令行（按 score 降序）；无匹配退出 1 |
| stdout 为 TTY | 进 `pick_interactive` |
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
| bash | cd 后 record（PROMPT_COMMAND）+ Ctrl-T 调 pick + `j`/`ji`/`J`/`jc`/`je`/`o`/`M` 函数 |
| zsh | cd 后 record（add-zsh-hook chpwd）+ Ctrl-T 调 pick + 同上函数 |
| fish | cd 后 record（`--on-variable PWD`）+ Ctrl-T 调 pick + 同上函数 |
| powershell | cd 后 record（prompt 函数）+ Ctrl-T 调 pick（PSReadLine） |

**脚本只输出，不写用户 rc 文件**（SPEC OUT_OF_SCOPE）。用户自己 `eval "$(rvifm init bash)"`。

---

## 4. Shell 集成函数契约（`rvifm init` 输出）

| 函数 | 语义 | 实现（参考，非契约） |
|---|---|---|
| `j [query]` | cd 到最优匹配目录 | 空参 → `cd $HOME`；非空 → `cd "$(rvifm list --topic dir --query "$*")"`；无匹配 stderr 报错、退出 1 |
| `ji [query]` | 交互目录选择器 | `rvifm list --topic dir`（TTY 自动进交互 UI） |
| `J [query]` | 选文件，输出路径 | 空参 → `rvifm list --topic file`；非空 → `rvifm list --topic file --query "$*"` |
| `jc [query]` | 选文件 + 复制到剪贴板 | `J` 选中后 `wl-copy -p`（缺省 `xclip -selection clipboard`）；不换行 |
| `je [query]` | 选文件 + `$EDITOR` 打开 | `J` 选中后 `${EDITOR:-vi} -- "$sel"` |
| `o [query]` | 交互 unified 历史 | `rvifm list --topic unified` |
| `M <kw>` | 给当前 `$PWD` 打关键词书签 | `rvifm record --topic dir --keyword <kw> "$PWD"` |

**冲突警告**：脚本头部注释「如 `j`/`J`/`o`/`M` 与现有 alias 冲突，手动改名」。

---

## 5. Neovim 集成契约

| 项 | 契约 |
|---|---|
| 钩子 | `BufReadPost` + `BufNewFile` |
| 行为 | 取当前 buffer 绝对路径（跳过空路径与目录），异步调 `rvifm record --topic file <path>` |
| 去重 | **无**（rvifm 与 Neovim 是两个独立二进制，各自写各自的 redb DB，不存在原项目共用 SQLite 时的「vifm 5 秒去重」问题） |
| 失败 | `jobstart` 失败静默（不阻塞 Neovim） |

---

## 6. 与原独立 frecency 项目的差异（迁移边界）

| 维度 | 原项目（Bash+SQLite+fzf） | rvifm 方案 |
|---|---|---|
| 存储 | SQLite WAL `file.db`（`entries`/`dir_entries`/`file_entries`） | redb `frecency.redb`（events/snapshot/meta） |
| 评分 | EMS 指数衰减（事件时钟 + LAMBDA） | 同模型（replay 重放计算） |
| UI | fzf（NORMAL/SEARCH 双模） | ratatui 自绘（↑/↓/j/k/Esc/Enter） |
| 依赖 | sqlite3 ≥ 3.35 + exp()、fzf ≥ 0.48、flock、gawk | rvifm 二进制本身（Rust 编译） |
| 历史迁移 | — | **不迁移**：旧 SQLite 历史废弃，新历史从 0 开始 |
| shell remove | `frecency file remove` + undo | **shell 端未实现**（用 rvifm TUI 内 `d` 键） |

---

## 7. 与其它文档的关系

| 文档 | 关系 |
|---|---|
| `AGENTS.md` §5.3 | frecency 硬约束（record 唯一写入入口、pick 只读、无后台守护进程）——**优先级最高** |
| `SPEC.md` §4.6 | 需求分级（MUST / SIMPLIFIED / OUT_OF_SCOPE） |
| `NOTES.md` §4.5 | 为什么这么定（grade 0-7、type clock、pending 降级） |
| `ACCEPTANCE.md` | 各 CLI 子命令、shell 集成、Neovim 集成的验收标准 |
| `GUIDE.md` | 用户教程（`j`/`ji`/`J`/`M` 怎么用） |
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
