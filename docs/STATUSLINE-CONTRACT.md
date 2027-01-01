# STATUSLINE-CONTRACT

> 本文定义 rvifm 状态栏的渲染契约：左段模式标识、中段弹性空白、右段文件信息。
> 各功能的状态语义和按键行为见对应功能契约（VIEW / COMMAND 等）；
> 本文只定义"状态如何显示在状态栏"。
> 只写行为规则；设计理由见 `NOTES.md`，需求分级见 `SPEC.md`，用户教程见 `GUIDE.md`，验证见 `ACCEPTANCE.md`。

## 1. 整体结构

状态栏从左到右分三段：

    [左段: 模式标识] [中段: 弹性空白] [右段: 文件信息组]

- **左段**：焦点图标 + 模式名，整体覆盖主题背景色（badge）。
- **中段**：弹性空白 + 选择/标记/进度反馈（见 §5），随终端宽度伸缩。
  常规列表中段**禁止渲染快捷键操作提示**（如 `Esc 填充`、`j/k 导航`、`Enter 直接执行`、
  `dd 删除 · v 选择 · yy 复制`）。按键提示仅允许出现在独立覆盖层：删除确认框、
  命令补全 S4 参数面板、tutor 覆盖层、帮助视图底部状态栏（`HELP`，见 SPEC HELP-UX）
  （这些覆盖层在绘制前 Clear 其区域并铺满 surface/默认背景，使用标题或底栏承载按键提示；
  除帮助视图使用单行状态栏外，其余不渲染本契约的三段式状态栏，见"全屏覆盖层豁免"条款）。
  **例外（STATUS-HINT-REMOVE）**：左下角 `/` 搜索提示（`/query`、命中计数等搜索入口标识）
  不属于快捷键操作提示，**保留**；它随搜索模式显示，不是常驻按键说明。
- **右段**：文件信息组，整体右对齐。

## 2. 左段：模式标识

格式：`<焦点图标> <模式名>`

- **焦点图标**：`◀` 表示焦点在左栏，`▶` 表示焦点在右栏。
  Nerd Font 图标可作为可选增强，但必须有 `◀`/`▶` 降级，不得 panic。
- **模式名**：英文大写，与 §3 映射表一致。
- **类型过滤附加标签（FILTER-ZDZF）**：焦点 pane 处于类型过滤时，在模式名后追加 ` · 仅目录` / ` · 仅文件`（例如 `◀ NORMAL · 仅目录`）；`全部` 时不追加。标签与模式名共用 badge 背景色，**不新增模式名**、不写入 §3 映射表；`=` 模式过滤仍在 pane 路径行显示。
- **背景色**：优先取主题命名样式 `statusline_badge`；未定义时从主题 token `bg.highlight`（背景）与 `text.primary`（前景）推导（与目录列表当前行同源，Dark/Light 自动适配）；两者均缺失时回退 16 色 LightCyan 底黑字。badge（图标 + 模式名）整体覆盖背景色。
- **废弃旧文案**：`-- 预览--` / `-- Normal --` / `-- 命令 --` 等带横线的旧文案全部废弃，统一为 §3 映射表中的英文大写格式。

## 3. 模式名映射表（唯一事实来源）

| 来源契约 | 状态 | 模式名 |
|---|---|---|
| 目录列表 | Normal | `NORMAL` |
| 目录列表 | Visual | `VISUAL` |
| frecency | Search 输入中 | `FRECENCY SEARCH` |
| frecency | Normal 导航 | `FRECENCY NORMAL` |
| frecency（Recent 模式） | Search 输入中 | `RECENT SEARCH` |
| frecency（Recent 模式） | Normal 导航 | `RECENT NORMAL` |
| VIEW-CONTRACT | S1，预览开启但焦点在列表 | `NORMAL` / `VISUAL`（与目录列表一致；仅焦点在查看区才显示 `VIEW`） |
| VIEW-CONTRACT | S2/S3，焦点在 `:view` 查看区 | `VIEW` |
| VIEW-CONTRACT | S2/S3，焦点在 frecency 查看区 | `FRECENCY VIEW` |
| VIEW-CONTRACT | S4 缩略图网格（`:thumbs`，焦点仍在列表） | `NORMAL`（中段瞬时消息显示「缩略图 i/N」，不新增模式名） |
| COMMAND-CONTRACT | S1 Search | `COMMAND` |
| COMMAND-CONTRACT | S2 Normal | `COMMAND NORMAL` |
| COMMAND-CONTRACT | S3 Visual | `COMMAND VISUAL` |
| COMMAND-CONTRACT | S4 Args（CMD-EXT 参数/帮助面板） | `COMMAND ARGS` |
| 目录列表 | Search 输入中（`/`） | `SEARCH` |
| 目录列表 | Filter 输入中（`=`） | `FILTER` |
| 目录列表 | 重命名输入 | `RENAME` |
| 提权 | sudo 口令输入 | `ASKPASS` |
| 远端 | 口令输入 | `REMOTE PASS` |
| 远端 | 首连指纹确认 | `REMOTE FINGERPRINT` |
| SEARCH-CONTRACT | S1 Search 输入中（O 进入） | `FIND SEARCH` |
| SEARCH-CONTRACT | S2 Normal 导航 | `FIND NORMAL` |
| SEARCH-CONTRACT | S3 Visual 选择 | `FIND VISUAL` |
| SEARCH-CONTRACT | S2'/S3' 焦点在查看区 | `FIND VIEW` |
| SEARCH-CONTRACT | S1 Search 输入中（`:grep` 交互） | `GREP SEARCH` |
| SEARCH-CONTRACT | S2 Normal 导航 | `GREP NORMAL` |
| SEARCH-CONTRACT | S3 Visual 选择 | `GREP VISUAL` |
| SEARCH-CONTRACT | S2'/S3' 焦点在查看区 | `GREP VIEW` |
| frecency | Visual 选择（v 进入） | `FRECENCY VISUAL` |
| frecency（Recent 模式） | Visual 选择（v 进入） | `RECENT VISUAL` |
| frecency（Recent 模式） | 预览区焦点 | `RECENT VIEW` |
| COMMAND-CONTRACT | `:replace` 交互输入（REPLACE-2） | `REPLACE` |
| COMMAND-CONTRACT | `:replace` 确认流程（REPLACE-4） | `REPLACE CONFIRM` |
| tutor（全屏覆盖层） | 向导模式 | 不渲染状态栏（独立覆盖层约定，见下） |
| 归档创建（全屏覆盖层） | 进行中 | 不渲染状态栏（独立覆盖层约定，见下） |
| DOCKER-UI-13 | 容器列表常规导航 | `DOCKER NORMAL` |
| DOCKER-UI-13 | 容器列表 `/` 搜索输入中 | `DOCKER SEARCH` |
| DOCKER-UI-13 | 容器列表 `=` 过滤输入/过滤态 | `DOCKER FILTER` |
| REMOTE-CONTRACT | 远端列表 S1 Search 输入中 | `REMOTE SEARCH` |
| REMOTE-CONTRACT | 远端列表 `=` 过滤输入/过滤态 | `REMOTE FILTER` |
| REMOTE-CONTRACT | 远端列表 S2 Normal 导航 | `REMOTE NORMAL` |
| REMOTE-CONTRACT | 远端列表 S3 Visual 选择 | `REMOTE VISUAL` |
| REMOTE-CONTRACT | 远端列表 S2'/S3' 焦点在只读配置详情区 | `REMOTE VIEW` |
| REMOTE-UX-8 | 连接过渡内联于锚定栏（顶部标题 `name:/`、`../` 首行 spinner） | `REMOTE NORMAL`（失败信息经中段 `msg` 与首行显示） |
| SPEC HELP-UX | 帮助视图（`:help`：HelpView / HelpSearch） | `HELP` |
| MSGLOG | 操作日志视图（`:messages`：MessagesView / MessagesSearch），中段无自定义操作提示、右段 `N/M` 与 VIEW 同源 | `MESSAGES` |

**全屏覆盖层豁免**：确认框、菜单、向导、归档对话框、作业菜单/详情（`:jobs`）、暂存区菜单（`:trash`）、传输队列与 `:du`/`:dup` 结果视图等全屏/居中弹窗在绘制前 `Clear` 其区域并以主题 surface/bg 铺满，使用标题或底栏承载按键提示，**不渲染本契约的三段式状态栏**（见 SPEC STATUSLINE-3SEG SIMPLIFIED 与 OVERLAY-OPAQUE）。因此 `TUTOR` / `ARCHIVE` 等覆盖层不进入上表映射；若未来需要为覆盖层增加状态栏，须先在本表加映射行并同步实现。

**帮助视图状态栏（HELP-UX）**：`:help` 不再豁免——底部固定 1 行状态栏，按本契约三段式布局：左段 badge 仅显示模式名 `HELP`（全屏帮助无 pane 焦点，不显示 `◀`/`▶`）；中段显示标题提示（`HelpView` 无搜索 `帮助（j/k 滚动  / 搜索  n/N 跳转  q 返回）`；`HelpSearch` 输入中 `帮助  /{query}（Enter 搜索  Esc 返回）`；已提交搜索 `帮助  /{query}（n/N 跳转）`）；右段显示位置计数（DIM，与其它状态栏 N/M 同源：无搜索 `{scroll+1}/{总行数}`；搜索生效 `{当前匹配}/{匹配行总数}`，无匹配 `0/0`，见 SPEC HELP-VIM MUST 2 与 VIEW-CONTRACT §5）。正文占状态栏上方全屏且无边框、背景为 rvifm 默认背景（SPEC HELP-UX MUST 1–2）。该状态栏中段是快捷键提示的允许位置（覆盖层底栏例外）。

**RECENT 模式名映射（RECENT-1）**：TUI `o` 面板按 SortMode 映射模式名前缀——`Frecency` 模式用 `FRECENCY *`，`Recent` 模式（`:recent` 或 `M` 切换后）用 `RECENT *`（SEARCH/NORMAL/VISUAL/VIEW 对应）。右段排序指示同步显示 `frecency↓` / `recent↓`。

**只读后端标记（DOCKER-6）**：焦点栏位于只读远端后端（如未运行 Docker 容器）时，右段文件信息组追加 `只读`。

**复杂视图注记**：`:compare` 结果复用目录列表 Normal/Visual 状态，badge 仍为 `NORMAL`/`VISUAL`，中段显示 `[compare: N 项]`；`:remote` 远端目录沿用 Normal/Visual 浏览状态（标题栏显示远端位置，仅口令输入为 `REMOTE PASS`、首连指纹确认为 `REMOTE FINGERPRINT`）；`:thumbs` 网格虽在 VIEW-CONTRACT 记为 S4，但焦点仍在列表，badge 为 `NORMAL`，移动焦点格的瞬时消息「缩略图 i/N」显示在中段。

**`:replace` 模式名**（COMMAND-CONTRACT §10）：交互输入期间 badge 显示 `REPLACE`，确认流程期间 badge 显示 `REPLACE CONFIRM`（见上表）。输入提示与进度「替换 N/M · file:line · y/n/l/a/q/u」显示在中段（输入非法时该段红色；`a` 的二次确认「将替换 K 处，确认？」同位置显示；流程期间不叠加旧消息）。

**搜索结果视图布局注记（SEARCH-UX-3）**：`O` / `:find` / `:grep` 结果视图改为焦点栏内的结果面板（与 frecency 面板同模型），标签栏与本契约的三段式状态栏照常渲染，不再按全屏覆盖层豁免；§3 的 `FIND` / `GREP` 模式名映射不变。

**规则**：模式名的唯一事实来源是本表。新增模式时，在功能契约定义状态，在本表加一行映射；**不在功能契约里写状态栏文案**。

**标题栏与模式名（FIX-A4-2）**：模式名的**唯一显示位置是状态栏左段 badge**。pane 标题栏（焦点栏与非焦点栏）只显示路径/视图标签、过滤状态（如「仅目录」「仅文件」）、排序指示（如 `name↑`），**不显示** `NORMAL` / `VISUAL` / `FIND VISUAL` 等模式名——两处显示会不同步。新视图（tutor、新搜索视图等）同样遵循此边界。状态栏映射表不变，不要求标题栏去同步状态栏。

## 4. 右段：文件信息组

布局：`[文件名 大小 日期] [rwxr-xr-x owner] [排序指示 N/M] [待决按键]`（TUNE-UI 起块内与块间均以单个空格分隔，不再使用 `·`；例 `a.txt 1.2M 2026-12-17 rw-r--r-- dlt name↑ 3/10`；排序指示在目录列表/frecency/Docker 容器列表出现）。
- **Docker 容器列表（DOCKER-UI-15）**：`DockerSelect` 焦点栏时右段改显示**当前高亮容器**的 `容器名 (镜像名)`（同源名称预算裁剪）+ `SizeRw`（未知 `—`）+ `Created`（同源日期格式）+ 容器排序指示（`name↑/↓`、`mtime↑/↓`、`size↑/↓`、`image↑/↓`，缺省 `name↑`）+ `[cur/total]`，不再显示加载前目录文件信息；中段常规态置空去重，仅搜索/过滤态保留 `/query` / `=query` 反馈，三态 badge 不变。列表行的列间距（FIX-A3）统一为 1 字符：名称→状态列、状态列→属性列、日期列之后各 1 空格；日期列右对齐（详见 ARCHIVE-CONTRACT §4）。类型过滤标签 ` · 仅目录` / ` · 仅文件`（§2）是 badge 附加标签，保留 `·`，不属于右段文件信息分隔符。

- 整体右对齐；内部字段固定分隔，不参与弹性拉伸。
- 显示当前焦点栏当前条目；焦点切换时更新。
- **待决按键（PENDING-KEYS）**：多键序列的未完成前缀显示在右段最右侧（数字计数在前，如 `3d`、`g`、`f`、`m`、`'`）；目录列表、预览区、frecency/recent 面板、LiveFind 结果视图与跳转选择器统一（各自读取本视图的待决状态）；动作触发、整条序列被丢弃或序列超时后立即消失（超时连同数字计数一起丢弃并强制重绘一次）。仅在按键分发模式出现，输入行/覆盖层不显示。宽度不足时先压缩文件信息组，不裁剪待决按键。前缀超过 `[keymap] seq_timeout_ms`（默认 500ms）即丢弃，与 vim 的无限等待不同（取舍见 NOTES「PENDING-KEYS 超时方案」）。
- `N/M` 三态语义见 VIEW-CONTRACT §5（列表/查看/搜索三态）；图片/PDF 视觉页 S2 时右段可在 `N/M` 前加 `页 `（如 `页 2/8`），图片序列位置 `图片 i/N` 显示在中段，不新增模式名。

## 5. 中段：选择/标记反馈 + 进度提示

吸收左段和右段之外的剩余宽度。**常规列表中段禁止渲染快捷键操作提示**（如 `Esc 填充`、`j/k 导航`、`dd 删除 · v 选择 · yy 复制`）；按键提示仅允许出现在独立覆盖层（删除确认框、命令补全 S4 参数面板、tutor 覆盖层、帮助视图底部状态栏 `HELP`，见 SPEC HELP-UX）。左下角 `/` 搜索入口提示（`/query`、命中计数）为例外，保留不删。

中段承载以下四类内容（互斥，按优先级显示）：

| 优先级 | 来源 | 中段文案 |
| --- | --- | --- |
| 1 | `:replace` 流程 | 交互输入期间显示输入提示；确认流程期间显示「替换 N/M · file:line · y/n/l/a/q/u」等进度（COMMAND-CONTRACT §10） |
| 2 | Visual 选择中 | 目录列表 `已选中 N 个文件`、搜索结果 `已选中 N 项`（N 为选区条目数，随 j/k 实时更新；与 SEARCH-CONTRACT §4.7b 对齐） |
| 3 | 存在 tag 标记 | `已标记 N 项`，N 为标记条目数 |
| 4 | 无选择无标记、无 replace 流程 | 不追加，仅弹性空白 |

**排序显示边界（SORT-HINT-CLEAN-1）**：中段**不再渲染**常驻 `[sort: ...]`（原实现固定取左 pane 排序，切标签/右栏聚焦时误导且不过期）；焦点栏完整排序在右段位置计数前以紧凑多字段形式显示（如 `name↑,ext↓`，无显式排序为 `name↑`），pane 标题栏仍显示首字段（§2）。`SM` / `:sort` 的排序结果反馈走中段瞬时 `msg`，按 MSG-TTL 约 3 秒后直接清空。

**瞬时提示过期（MSG-TTL）**：中段 `[text]` 形式的瞬时反馈（排序结果、复制/删除/搜索完成、
边界提示等）默认约 **3 秒后直接清空**（不闪烁）并触发一次重绘；焦点切换（`Tab`/`Space`）
与标签切换（`gt`/`gT`）时立即清除瞬时提示，避免旧操作的提示跨上下文残留误导。
以下**持续提示豁免**，不按 TTL 清除，直至完成、被覆盖或显式清空：归档索引进度与状态
（`is_archive_status_msg`）、后台搜索/索引/连接/传输中提示、命令错误与失败/不支持/未知/
只读/用法类报错，以及 `:replace` 确认流程进度。主循环复用既有 `Instant` 与 `last_drawn_msg` /
`idle_skip` 变更检测实现，不引入定时器框架；新提示立即覆盖旧提示并重计 TTL。

**归档索引进度与状态列（ARCHIVE-CONTRACT）**：流式归档索引进行中时，中段显示
「索引中 N% · 成员 M」（bz2 只显示「索引中 · 成员 M」）；列表使用固定两字符状态列
（左索引：`○` 未索引 / `…` 索引中 / `✓` 已索引 / `!` 失败，不需要索引的格式为空格；
右 git：`M`/`A`/`?`/`!` 等，无状态为空格），位置在名称与大小列之间，宽度固定 2、
所有行对齐（详见 ARCHIVE-CONTRACT §4）。

## 6. 与其它文档的关系

- **VIEW-CONTRACT.md**：查看模式状态语义（S0–S3）与 `N/M` 三态；本文 §3 引用其状态名映射为 `VIEW` / `FRECENCY VIEW`。
- **COMMAND-CONTRACT.md**：命令模式状态语义（S1/S2/S3 + CMD-EXT 的 S4 参数面板）；本文 §3 把其映射为 `COMMAND` 系列与 `COMMAND ARGS`。
- **SPEC.md**：状态栏的 MUST 边界引用本文。
- **GUIDE.md**：用户说明链接本文，不复制映射表。
- **NOTES.md**：`VIEW` 代替 `-- 预览--`、`◀`/`▶` 不依赖 Nerd Font 的决策。
- **AGENTS.md**：修改状态栏渲染代码前先读本文并同步映射表。
