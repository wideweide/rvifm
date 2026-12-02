# COMMAND-CONTRACT

> 本文定义 rvifm 命令模式（`:` 与 `:!`）的交互契约。只写行为规则；
> 理由见 `NOTES.md`，需求分级见 `SPEC.md`，教程见 `GUIDE.md`，验证见 `ACCEPTANCE.md`。

## 1. 入口与范围

| 入口 | 数据源 | 选定行为 |
| --- | --- | --- |
| `:` | 内置命令表 | 填充输入行，可编辑后执行 |
| `:!` | shell 历史完整命令行 | 填充输入行，可编辑后执行 |
| `↑/↓` | frecency 排序的命令历史 | 取出到输入行 |
| `'`+字符 | `:cmdmark` 书签 | 展开为命令文本 |

命令模式与目录列表是不同上下文，但遵循相同的键位隔离原则（§8）。

## 2. 状态

- **S0** 未激活（目录浏览）。
- **S1** Search：补全列表可见，输入框有光标，输入实时过滤。
- **S2** Normal：补全列表内导航；不显示输入框/光标，高亮背景只显示 filter 内容。
- **S3** Visual：S2 按 `v` 进入；`j/k` 扩展/收缩选区，`t` 标记。
- **S4** Args（CMD-EXT）：S1/S2 选中“有参数信息的命令”后按 `Enter` 进入；上方显示命令说明（内部）或 `--help` 摘要（外部），下方显示参数候选列表。`j/k`/`↑↓` 导航、`Enter` 填充参数、`Esc` 返回 S2、`Ctrl-C` 退出命令模式。作为补全状态的子状态实现，不改变 S1/S2/S3 判定逻辑。

状态栏左段显示名（`COMMAND` / `COMMAND NORMAL` / `COMMAND VISUAL`）见 `STATUSLINE-CONTRACT.md` §3；本文不写状态栏文案。

## 3. 行为矩阵

### 3.1 状态转换

| 从 | 键 | 到 | 行为 |
| --- | --- | --- | --- |
| S0 | `:` / `:!` | S1 | 进入补全；状态栏左段 badge 见 STATUSLINE-CONTRACT §3 |
| S1 | `Esc` | S2 | 输入框/光标隐藏，filter 保留为只读 |
| S2 | `/` | S1 | 恢复输入框与光标 |
| S2 | `v` | S3 | 进入 Visual |
| S3 | `v` / `Esc` | S2 | 退出 Visual，清空选区 |
| S2 | `Esc` | S0 | 退出命令模式；filter 内容填入输入行可继续编辑 |
| S1/S2/S3 | `Ctrl-C` | S0 | 直接取消，不保留 filter 内容 |
| S1/S2 | `Enter` | 见 §3.2 / §3.5 | 填充**具体命令名**到输入行并追加**一个空格**；有参数信息则进 S4，否则停留/继续编辑 |
| S3 | `Enter` | 见 §3.2 | 填充选中项（不追加空格） |
| S4 | `Enter` | S2 | 填充选中参数到输入行（尾部保留一个空格） |
| S4 | `j/k`/`↑↓` | S4 | 参数候选导航 |
| S4 | `Esc` | S2 | 返回命令补全 Normal 态 |
| S4 | `Ctrl-C` | S0 | 退出命令模式 |
| S1/S2/S3 | `Ctrl-Enter` | S0 | 直接执行选中项 |

说明：vim 用 `/`+`Enter` 进 Normal，本命令模式的 `Enter` 已被“执行”占用，
故用 `Esc` 进 Normal；理由见 NOTES。Esc 语义不依赖输入是否为空。

### 3.2 S1（Search）

| 键 | 行为 |
| --- | --- |
| 字符 | 实时过滤，默认选中首项 |
| `↑/↓`、`Ctrl-J/K`、`Tab/Shift-Tab` | 上下导航 |
| `Enter` | 有选中项则填充；无选中项则执行输入行原文 |
| `Ctrl-Enter` | 直接执行选中项 |
| `Esc` | → S2 |
| `Ctrl-C` | → S0 |

无匹配时列表为空但输入行可用，提示“无匹配项 · Enter 直接执行”。

### 3.3 S2（Normal）

| 键 | 行为 |
| --- | --- |
| `j/k/gg/G`、数字前缀 | 导航 |
| `/` | → S1 |
| `v` | → S3 |
| `t` | 无选区时标记/取消标记当前项；S3 有 visual 选区时整段翻转标记 |
| `J/K` | 连续选中当前及下一条/上一条 |
| `dd` | 删除光标单条（仅外部命令） |
| `d`（有选中/标记） | 删除全部选中/标记（仅外部命令）；确认后回 S2（保留 filter） |
| `yy` | 复制当前行（OSC52） |
| `u` | 恢复最近删除的外部命令记录（仅外部） |
| `dd/d`（内部命令） | 提示“内部命令不允许删除” |
| `Esc` | → S0（保留 filter 内容） |
| `Ctrl-C` | → S0（不保留） |

### 3.4 S3（Visual）

| 键 | 行为 |
| --- | --- |
| `j/k` | 移动光标并扩展/收缩选区（Vim Visual 语义） |
| `t` | 有 visual 选区时整段翻转标记；无选区时标记/取消标记当前项 |
| `d` | 删除选区内的外部命令历史；清空选区回 S2 |
| `yy` | 复制选区命令（每行一条）；停留 S3 |
| `v/Esc` | 退出 Visual，清空选区回 S2 |
| `Ctrl-C` | → S0 |

### 3.5 S4（Args，CMD-EXT）回车补空格规则

| 场景 | `Enter` 行为 |
| --- | --- |
| 选中项是内部命令精确名（如 `:archive`） | 填充 `archive `（**尾部一个空格**）；有参数 Schema → S4，否则继续编辑 |
| 选中项是已匹配的外部命令历史行（如 `git status`） | 填充 `git status `（尾部一个空格）；进入 S4 尝试 `--help` 解析（CMD-EXT-4） |
| 模糊前缀（非精确命令名，如 `arch` 仅作过滤词） | 填充原文，**不追加空格**；不进 S4 |
| S1/S2 `Ctrl-Enter` | 直接执行选中项，不进 S4 |

“具体命令名”判定：内部命令必须在 `COMMAND_NAMES` 精确表中；外部命令为补全池中的完整历史行。参数面板只填充文本，不做语义校验。

### 3.6 删除/粘贴后的光标定位（LIST-CURSOR-1）

适用于所有列表类 Normal 模式（目录列表、frecency 结果列表、`:find`/`:grep` 结果列表、命令补全结果列表）；由共享 `post_delete_cursor` / `post_paste_cursor` 实现，不各写一套。

| 操作 | 光标定位 |
| --- | --- |
| 单个删除 | 被删除条目的下一个条目；若下方无条目，定位到上方第一个条目 |
| 批量删除（Visual/tag） | 被删除区块之后的下一个条目；若下方无条目，定位到上方第一个条目 |
| 粘贴 | 被粘贴的第一个条目 |

命令补全 Normal 模式仅支持外部命令历史删除；内部命令拒绝删除。

## 4. 视觉约定

- S2：高亮背景铺满命令框宽度，**只显示 filter 内容**，不显示 “Normal” 字样；
  状态栏左段 badge（`COMMAND NORMAL`）见 STATUSLINE-CONTRACT §3。
- S3：选中项背景与焦点目录列表的 Visual 选中色一致；badge `COMMAND VISUAL` 见 STATUSLINE-CONTRACT §3。
- S4：补全浮层上方显示命令说明（内部 Schema / 外部 `--help` 摘要），下方为参数候选；badge `COMMAND ARGS` 见 STATUSLINE-CONTRACT §3。

## 5. 内部 / 外部命令边界

- 补全候选：内置表 / shell 历史完整行。
- 删除历史：内部命令禁止；外部命令允许单条（`dd`）与批量（`d`）。
- 命令书签与内置变量：两者都支持。
- 参数候选（CMD-EXT）：内部命令来自静态 Schema（`CMD_ARG_SCHEMAS`，含参数名/候选值/说明，覆盖 `archive`/`sync`/`extract`/`find`/`grep`/`chmod`/`du`/`dup`）；外部命令来自 `<cmd> --help`（或 `-h`）轻量提取 `-` 开头参数行，按命令名缓存、失败显示“无参数信息”，不集成全量补全引擎。

## 6. 内置变量

`%f`/`%F`/`%d`/`%D` 对内部与外部命令都生效；带引号变体 `%"f`/`%"F`/`%"d`/`%"D`
自动包围双引号。外部命令在焦点栏当前目录执行。

## 7. 状态栏提示

| 状态 | 提示 |
| --- | --- |
| S1 有选中 | `Enter 填充（具体命令名补一个空格）· Ctrl-Enter 直接执行 · Esc 进入 Normal · Ctrl-C 取消` |
| S1 无选中 | `无匹配项 · Enter 直接执行 · Esc 进入 Normal · Ctrl-C 取消` |
| S2 | badge `COMMAND NORMAL` · filter 内容 · `Esc 填充 · Ctrl-C 取消` |
| S3 | badge `COMMAND VISUAL` · `d 删除 · t 标记 · yy 复制 · Esc 返回 · Ctrl-C 取消` |
| S4 | badge `COMMAND ARGS` · `↑↓/j/k 选择参数 · Enter 填充 · Esc 返回 · Ctrl-C 取消` |

## 8. 键位上下文隔离

`dd/d/yy/v/t/J/K` 在命令模式只作用于命令历史/候选，不触发目录列表的文件操作；
实现上不与目录删除共享路径（§5）。

## 8.1 鼠标拖选（M126）

命令补全区域（S1/S2/S3）的鼠标左键拖选保持**语义复制**：复制输入行/候选文本，
不进入预览区那样的文本选区高亮。纯文本区域的分层规则见 `SPEC.md` M126-7；
文件列表拖选复制条目完整路径同样不变。

## 9. 与其它文档的关系

SPEC 写 MUST；NOTES 写理由；GUIDE 写用户用法；ACCEPTANCE 引用 §3 验证；
AGENTS 规定修改命令模式代码前先读本文并同步矩阵。预览区隔离原则见 `VIEW-CONTRACT.md` §6；状态栏左段模式名（`COMMAND` / `COMMAND ARGS` 系列）见 `STATUSLINE-CONTRACT.md` §3。
CMD-EXT 批次文档同步范围：本文 §2/§3/§5/§7/§9、`STATUSLINE-CONTRACT.md` §3、`GUIDE.md` §11.5、`NOTES.md` 决策记录；输入法切换可靠性依赖用户环境，见 `SPEC.md` CMD-EXT 节与 NOTES。
