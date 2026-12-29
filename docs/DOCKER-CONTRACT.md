# DOCKER-CONTRACT

> 本文定义 Docker 容器 VFS（`DockerFs`）的行为契约：入口、后端选择、列表/预览上限、
> 复制、编辑、权限与错误分类、撤销边界、非运行容器只读、容器内路径边界。
> 只写行为规则与边界，不写实现细节与设计理由。
>
> 理由见 `NOTES.md`，需求分级见 `SPEC.md`，教程见 `GUIDE.md`，验证见 `ACCEPTANCE.md`，
> 执行硬约束见 `AGENTS.md` §5。

---

## 1. 入口与范围

| 入口 | 行为 |
|---|---|
| `:docker` / `:docker regular` | 常规加载（当前 `DOCKER_HOST`/用户上下文）全部容器（运行中 + 已停止：名称、状态、镜像），选择后进入容器根 `/` |
| `:docker sudo` | 通过 `sudo` 读取 root 侧容器列表（来源标识 `S`）；进入/预览/日志/shell/操作对齐常规容器（`sudo-docker:<name>` 会话，DOCKER-UI-11） |
| `:docker merge` | 合并读取常规 + sudo 两套列表（常规在前、sudo 在后；状态列标识 `U`/`S` 区分） |
| `:docker attach <name>` | 主入口：进入常规容器根目录（sudo 来源由列表进入走 `sudo-docker:<name>`） |
| `:remote docker://<name>` | 等价入口（复用 `:remote` 命令族） |

- 不新增 `Location` 变体：容器视图挂在 `Location::Remote { remote: "docker:<name>", path }` 下，
  `DockerFs` 实现既有 `RemoteFs` trait（`list` / `read` / `metadata` / `write` / `rename` /
  `remove` / `create_dir`）。
- 状态栏 / 面包屑 / 标题显示 `docker:<name>:/path`，与 SFTP 的 `remote_name:/path` 一致。
- 容器内路径为绝对路径（`/` 分隔）；`h` 在容器根返回进入前的本地目录（沿用远端语义）。

## 2. 后端选择

| 条件 | 后端 |
|---|---|
| 容器运行中 | 优先 exec（`bollard::exec`：结构化列目录/读文件），延迟低、元数据完整 |
| exec 失败 / 容器未运行 / distroless 等无 shell 工具 | 回退 archive API（tar 流 upload/download） |

- exec 的列目录解析必须健壮：文件名含空格、特殊字符、符号链接不得错乱；
  解析失败**必须回退 archive**，不得崩溃或列出错误条目。
- DOCKER-HARDEN-1：exec 读取（`read_exec`）统一复用 `read_range_exec(path, 0, PREVIEW_LIMIT+1)` 的 `dd` 路径，不依赖 `head -c`；archive 截断提示包含上限 MiB 与可操作建议。
- 后端选择对上层透明：`RemoteFs` 调用方不感知 exec/archive。

## 3. 列表上限（LIST_CAP）

- archive 回退的 tar 头读取设 `LIST_CAP`（16 MiB 上限）；超出时保留已解析条目并标记
  `complete: false`，状态栏提示列表不完整。
- exec 列表同样有条目数上限（复用远端 1 万条目口径），超出提示。

## 4. 预览与元数据（PREVIEW_LIMIT）

- 文本预览读取上限 `PREVIEW_LIMIT` = 512 KiB；超出只显示元数据（大小、mtime、类型），
  不拉取全文。
- `read_range` 用于大文件局部预览；`metadata` 返回 size / mtime / is_dir。
- 超出 `PREVIEW_LIMIT` 时 `read` 返回可读错误（提示「超过预览上限（仅显示元数据）」），**不静默截断**；`read_range` 按偏移/长度读取（exec `dd`；只读容器 archive 上限 128 MiB）。
- 预览复用既有 `PreviewRenderer` 链路（文本高亮、图片回退、METADATA 面板），
  不新增独立预览路径。

## 5. 复制与撤销

- 本地 → 容器：选中项打包 tar 流 `upload_to_container` 解压到目标目录。
- 容器 → 本地：`download_from_container` 取 tar 流，本地解包。
- 双向写入进入 `UndoableOp::Remote` 撤销栈；粘贴确认/冲突策略复用现有实现。
- 传输在后台执行，不阻塞 UI；进度或状态提示复用现有状态栏/传输队列。
- **实现（DOCKER-5）**：上传以单文件 tar 流（`upload_to_container`）经既有粘贴管道逐文件写入（一次选择 = 多个 tar 流，非整选单流；功能等价，`SIMPLIFIED`），撤销走既有 `RemoteUndo::Create`（新建文件撤销 = 容器内删除）；超过 `UNDO_MAX_BYTES`（128 MiB）的 Docker 写入不入撤销栈，结束提示「N 项超过撤销上限，不可撤销」。覆盖已有文件的“恢复原内容”撤销未实现（粘贴默认拒绝覆盖，不静默丢失原文件）。
- 编辑上传（§6）沿用既有临时副本 + 上传监听，不进入撤销栈（既有 M23-9 语义）。

## 6. 编辑与冲突检测

- 编辑走轻量写入（exec 或 upload），保存前记录 mtime/size。
- 保存时若容器内文件已变化：检测到 mtime/size 变化即**不覆盖**并提示「文件已被修改，未覆盖 …（如需覆盖请重新打开编辑）」（交互式 y/n 覆盖确认未实现，`SIMPLIFIED`）。
- 编辑期间不锁文件；冲突判断以 mtime + size 为准（下载时记录基线，上传前比对）。

## 7. 权限、错误分类与非运行容器只读

| 分类 | 提示 |
|---|---|
| daemon 连接失败（socket 权限不足 / `DOCKER_HOST` 不可达） | 可读错误，不静默失败 |
| 容器不存在 | 可读错误 |
| 容器内路径不存在 | 可读错误 |
| 容器内权限不足 | 可读错误 |

- 非运行容器只读（仅 archive API）：不支持 exec、编辑、写入；状态栏右段显示 `只读`（`RemoteFs::is_read_only`）。
- 容器内 `dd` 可恢复删除：`move_to_trash` 移至 `/tmp/rvifm-trash/<name>.rvt<nanos>`，`u` 恢复原位；永久删除走 `rm -f` / `rmdir`。
- 空容器名（`:remote docker://` / `:docker attach`）与无容器列表（`:docker`）均给可读提示；进入容器失败时清理会话注册。

## 8. 撤销边界

| 操作 | 撤销 |
|---|---|
| upload 写入（本地→容器） | 可撤销（保存原内容或删除新增项） |
| download 写入（容器→本地） | 可撤销 |
| exec 写入（无法保存原内容） | 标记不可撤销并在状态栏提示（编辑上传不入撤销栈） |
| 超过大小上限的写入 | 标记不可撤销并提示（Docker 粘贴 > 128 MiB） |

## 9. 红线汇总

1. 不新增 `Location` 变体；不改变 SFTP 现有 `RemoteFs` 路径。
2. 非运行容器只读。
3. exec 解析失败必须回退 archive，不得崩溃或产出错误条目。
4. 冲突不静默覆盖。
5. 不可撤销写入必须显式提示。

## 10. 容器列表与容器内浏览 UI

> 2026-12-24 用户要求重做 `:docker` 容器列表交互（DOCKER-UI-3）。容器列表是焦点栏内的只读管理视图；
> `l`/`Enter` 进入容器后的浏览/预览/打开行为沿用 DOCKER-UI-2（§2–§9、§10.4 末尾）。

### 10.1 列表形态与列

| 项 | 行为 |
| --- | --- |
| 形态 | 仅覆盖**锚定栏**（打开容器列表时的焦点栏，左或右）：无边框，首行标题内容恒为 `docker://`；不显示按键提示；另一栏目录列表照常可见；焦点切到对侧目录栏时覆盖层仍保留在原锚定栏（失焦样式），不得随焦点搬家，也不得与底层目录列表重影、并排或局部残留 |
| 标题样式 | 首行 `docker://` 复用目录列表顶部路径行样式（主题 `vifm_style("TopLineSel")` / `TopLine`）：容器列表有焦点时 `TopLineSel`，焦点在对侧目录或详情预览时 `TopLine`，样式铺满整行宽度；不得硬编码颜色或只给文字着色 |
| 样式 | 复用目录列表的列对齐、截断（`clip_name` 语义）、行高亮/焦点样式与容器图标；焦点在容器列表时选中行整行反显，焦点在对侧目录栏或预览详情时使用目录列表失焦选中样式；窄栏按可用宽度截断；DOCKER-UI-12：反显/失焦高亮下状态列执行状态图标（`●` 绿/`○` 灰/`◌` 黄）与来源标识（`U` 青/`S` 品红）保持自身状态色，不被整行反显吞成黑色；DOCKER-UI-16/17：名称列拆段渲染——运行中容器名为醒目前景色，已停止容器名低亮度一档（可读、非全灰度），镜像名灰度但高于 DOCKER-UI-16-2 的暗度（`Color::Gray`/主题次前景），保持「容器名 > 镜像名」主次差；`/` 搜索匹配高亮（MATCH-HILITE-1 两级）与焦点行反显对比度不退化 |
| 列 | DOCKER-UI-11 对齐目录列表：① 行首留白 + 容器图标；② 名称：`容器名 (镜像名)`，按 `list_name_budget` 同源预算截断尾部 `…`，不换行；③ 固定 2 字符状态列（位于名称后、与目录列表同源位置）：左字符执行状态（运行中 `●` 绿、已停止 `○` 灰、其它 `◌` 黄，不只靠颜色），右字符来源标识（常规模式空格；`sudo`/`merge` 模式 `U` 常规 / `S` sudo，不只靠颜色）；④ 大小：容器可写层 `SizeRw`（不是镜像大小），未知 `—`；⑤ 时间：`Created`，`list_date_format`/`list_attr_text` 同源大小/日期属性列。窄栏/属性列开关遵循目录列表同源规则 |
| 数据 | `:docker` 列全部容器（运行中 + 已停止），包含短 ID（默认前 12 位十六进制）、状态、镜像名、创建时间、`SizeRw` |

### 10.2 导航与搜索（复用 SEARCH-CONTRACT 状态机）

| 状态 | 按键 | 行为 |
| --- | --- | --- |
| S0（未搜索） | `j/k`、`↑/↓` | 上下移动光标；`N j/k` 移动 N 项 |
| S0 | `gg` / `G` / `Ngg` / `NG` | 数字前缀语义与目录/搜索列表一致：首项 / 末项 / 第 N 项（1-based，越界钳制到末项并提示）；不置顶视口 |
| S0 | `/` | 进入 S1（`DOCKER SEARCH`），记录进入前光标 `origin`，复用上次 query（首次为空） |
| S1（输入，DOCKER-UI-12/13 对齐目录列表） | 输入字符/退格 | **所有可打印字符（含 `j/k/n/N/h/l` 等）全部输入查询词**，不缩减列表；按 smart-case 子串匹配**容器名 + 镜像名**，实时高亮匹配片段并从 `origin` 环绕定位首个匹配（incsearch）；标题栏复用 `search_input_spans`（下划线 + 闪烁光标），状态栏 badge `DOCKER SEARCH` |
| S1 | `↑`/`↓` | 在完整列表内移动高亮（`j/k` 作查询字符输入，与目录列表 SEARCH 同源） |
| S1 | `Enter` | 提交 query 并保留当前匹配位置回 S2（`DOCKER NORMAL`）；无匹配时保持 S1 |
| S1 | `Esc` | 取消搜索并回 S0，光标恢复 `origin`；清空高亮 |
| S1 | `Ctrl-C` | 清空搜索并回 S0（同 `Esc`） |
| S0/S1/S2 | `Tab`（列表获焦） | 不退出容器列表覆盖层：`tab.focus` 切到**对侧目录栏**，覆盖层仍保留在原锚定栏并以失焦样式显示（不得随焦点搬到另一栏造成左右内容互换）；模式回 `Normal`，对侧目录可正常导航与 `yy`/`p` 等文件操作；清覆盖层待决计数/前缀 |
| 对侧目录获焦（覆盖层驻留） | `Tab` / `Space` | 焦点切回锚定栏并恢复 `DockerSelect` 键位；保留列表光标/滚动/搜索状态，不重新加载覆盖层 |
| S2（保留搜索） | `/` | 回到 S1，保留上次 query 可继续编辑 |
| S2 | `Esc` / `Ctrl-C` | 清空 query 并回 S0，光标恢复 `origin` |
| S0/S2 | `n` / `N` | 按已提交 query 在**完整容器列表**中环绕跳到下一个/上一个匹配项（smart-case 子串）；无活动搜索给可读提示「未设置搜索词（先用 / 搜索）」 |
| 任意 | `h` / `←` | 列表内返回/关闭（与 Esc 同：`h` 在根列表不导航，状态栏提示或退出列表；`Esc` 未搜索时退出容器列表） |

- `=` 过滤（DOCKER-UI-12 / DOCKER-UI-13）：`=` 进入 `DOCKER FILTER` 输入态，所有字符/退格编辑 query，按 `filter_matches`（glob `*`/`?` 或大小写不敏感子串）对**容器名 + 镜像名**实时过滤；顶部标题保持 `docker://` 并附目录列表同源 `[filter: query]` 标记，**`=query` 不出现在顶部标题**，仅在状态栏中段显示 `=query [cur/total]`；`Enter` 提交、`Esc`/`Ctrl-C` 清除过滤并尽量按容器名恢复原高亮条目；与 `/` 搜索互不干扰。
- 搜索无匹配时状态栏显示 `无匹配`，光标回 `origin`；过滤结果为空时列表为空、状态栏显示 `[0/0] 无匹配`，条目操作无效。
- 状态栏显示搜索/过滤态（S1 输入行 `/query`，S2 保留 `[cur/N]`），与目录搜索观感一致。
- 覆盖层驻留（焦点在对侧目录栏）期间，对侧目录使用全局 Normal 键位与操作（含 `yy`/`p` 文件交互）；`Esc` 等作用于对侧目录，不关闭锚定栏覆盖层。关闭覆盖层须先返回锚定栏（`Tab` 或鼠标点击）再按 `Esc`/`q`/`h`。

### 10.3 复制键（非“文件名”语义）

| 键 | 复制内容 | 说明 |
| --- | --- | --- |
| `yy` | 容器名 | 不带 `docker://`，不带镜像名；进入容器后目录列表的 `yy` 仍为既有路径/文件名语义 |
| `yc` | 容器 ID（默认 12 位短 ID；`[ui] docker_full_id = true` 时为完整 64 位 ID） | 与目录列表 `yc`（文件对象）键名相同但作用域仅限容器列表 |
| `yn` | 镜像名 | **变更点**：目录列表 `yn` 为 basename/名称；在容器列表改为镜像名，避免与 `yy` 的容器名重复 |
| `yf` | `docker://<容器名>` | 供粘贴/记录引用的完整 remote 标识 |

- 复制走既有系统剪贴板（OSC52 → 平台剪贴板回退），成功后状态栏给可读提示（如 `已复制容器名: <name>`）；失败给出可读提示。
- 复制文本必须清理：去除换行/回车/控制字符与 ANSI 转义，避免终端转义注入；日志/预览文本另按原样只读展示，不参与 shell 拼接。
- 仅当光标位于有效条目时生效；空列表/空过滤结果无操作并提示。

### 10.4 只读详情预览（`w`）

- 容器列表 `w` 打开**只读**详情预览（不得执行 stop/restart/delete/network 写操作）；双栏布局显示在**对侧 pane**（单栏布局回退全屏），`j/k`、`gg`/`G` 与数字前缀滚动，`Esc`/`q`/`w` 关闭回列表且保留光标。
- 头部字段（不同颜色区分字段名与值；字段缩写/符号保持英文）：
  - `docker://<容器名>`，状态（running/stopped/other，含状态图标与颜色辅助）、`id`（短 ID）、`image`、`size`（`SizeRw`，未知 `—`）、`created`、`restart`（restart policy 及次数）、`exit`（退出码，未知 `—`）、`cmd`（command/entrypoint，未知 `—`）。
- 头部除基础字段外，还显示只读 stats 快照（inspect + stats 短采样，约 1 秒）：`cpu`、`mem used/limit (percent)`、`pids`、`oom`、`restart`，以及 `net ↓/↑`、`blk r/w`、`throttled`；采样失败时对应值显示 `—`，不阻断预览。
- 分区标题仅英文：`▸ Mounts (N)`、`▸ Ports (N)`、`▸ Networks (N)`、`▸ Logs (last 5 / 200)`。
  - `Mounts`：source → target、type、rw（使用 `rw`/`ro` 标记）；无挂载仍显示 `(0)` 标题与 `—`。
  - `Ports`：host addr/port → container port/proto；无端口仍显示 `(0)` 与 `—`。
  - `Networks`：name / IP / gateway；无网络仍显示 `(0)` 与 `—`。
  - `Logs`：明确标注为最近 5 行/最近 200 行的快照；缺失显示 `—`；只读，不 follow。
- 布局层次：`▸` 标题、条目缩进 2 空格并使用对齐的 key/value；标题与条目间留空行；头部字段间 1–2 空格；每个分区最多列前 3 条，其余以 `… +N more` 概括；窄窗格自动退化为单列 key/value（值换行或截断，不横向溢出）。
- 颜色仅辅助（running 绿、stopped 灰、异常红/黄），状态图标始终保留。
- 预览态焦点样式与目录预览契约（VIEW-CONTRACT §3.1–§3.3）同源：S1（焦点在容器列表）列表标题 `TopLineSel`、选中行焦点样式，详情标题 `TopLine`、边框失焦；S2（焦点在详情预览）列表标题 `TopLine`、选中行失焦样式，详情标题 `TopLineSel`、边框聚焦；`Tab` 在 S1/S2 间切换，不切左右目录焦点。
- 容器内 `w` 仍按 DOCKER-UI-2：远端成员经临时只读副本与既有 `PreviewRenderer`/查看器同源渲染；远端文件/目录预览标题统一为逻辑远端路径 `{remote}:{full}`（DOCKER-UI-8）。
- 等待展示层（DOCKER-PREVIEW-ALIGN / DOCKER-UI-12，取代 DOCKER-UI-8 独立占位）：不再显示「预览准备中…」。文件临时副本未就绪时按本地预览同源渲染逻辑标题 + 方框 + 元数据面板（字段取父目录 `FileItem`，不请求远端）；目录快照未就绪时在同一方框内显示 `<spinner> 加载中…`（`animations=false`/`NO_COLOR` 为 `[⋯] 加载中…`）；就绪后同区域切换最终渲染（图片进入解码态→图像）。
- 容器目录 `w` 预览（DOCKER-UI-8 / DOCKER-UI-12）：统一走 `render_view_box`（逻辑标题 + 方框边框，与普通目录预览同源标识「预览」），内部按目录列表样式结构化渲染成员（行首空格 + 图标、目录尾 `/`、类型着色、可选属性列 size/date 与名称截断预算）；空目录在方框内显示 `（空目录）`；条目快照按 100ms 防抖由后台线程读取，渲染线程不同步访问远端，不生成临时 `.txt`。

### 10.5 日志（`L` / `NL`）与只读窗口

| 项 | 行为 |
| --- | --- |
| `L` | 打开容器日志：默认最近 200 行且带 `--follow`；使用 `--timestamps`；参数为容器名（不经 shell 拼接/eval） |
| `NL` | 数字前缀设置初始行数（如 `500L`），正整数范围 `1..=10000`；越界/0 给可读提示且不启动；不得与 `NG`/`Ngg` 计数冲突（`N` 仅在 `L` 前作为 L 的行数） |
| 外部终端优先级 | 检测到 tmux（`TMUX`）→ `tmux new-window`，窗口标题 `logs:<容器名>`；否则 `$TERMINAL`（按既有外部终端解析）→ `x-terminal-emulator`；启动失败进入兜底 |
| 兜底 | 无法打开外部终端时，在 rvifm 内显示只读日志快照（最近 `N` 行、200 默认，使用同一 Docker logs API，不 follow），状态栏/预览提示「无法打开外部终端」；`Esc`/`q` 关闭 |
| 只读/生命周期 | 外部日志窗口只读；退出日志窗口不影响 rvifm；`--follow` 维持实时输出；需要更早历史用更大 `N` |
| 安全 | 容器名与行数均先校验；命令以 argv/安全引用构造，禁止 `eval`/`sh -c` 插值未转义输入 |

### 10.6 容器操作与确认

| 键 | 行为 | 确认 |
| --- | --- | --- |
| `dd` | 停止并删除当前容器（stop → remove；删除成功从列表移除并钳制光标） | 必须确认（`y`/Enter 执行；`n`/Esc 取消） |
| `ds` | 停止当前容器（DOCKER-UI-14；`d` 前缀族，与 `dd` 同源） | 必须确认 |
| `dr` / `R` | 重启当前容器（`R` 为单键助记别名；`R` 不绑定重命名，见 NOTES「DOCKER-UI-14」） | 必须确认 |
| `s` | 在容器内打开交互 shell（写操作，独立动作）：自动检测 bash → sh，执行 argv 等价 `docker exec -it <container> sh -c 'if command -v bash >/dev/null 2>&1; then exec bash; else exec sh; fi'`；容器名先校验，禁止 `eval`；非 shell/不可用时给可读错误 | 无需额外确认（交互式） |
| `w` | 只读详情预览 | — |
| 网络 | 列表/预览中网络信息只读；**不提供单键网络写操作**（网络管理走命令模式或独立视图） | — |
| 取消/失败 | 任何确认取消或操作失败后，TUI 状态（列表、光标、滚动、搜索）与操作前一致，不留半完成状态 | — |

- 除上表外，容器列表作用域内不提供其他单键破坏性操作；没有确认的 `ds`/`dr`/`R`/`dd` 不得执行。
- 确认弹窗沿用既有 `confirm` 视觉/交互组件，`ds`/`dr`/`R`/`dd` 共用；执行成功后状态栏给可读结果。
- **DOCKER-UI-14 弹窗不隐藏容器列表**：`DockerConfirm` 与排序对话框绘制前先渲染锚定栏容器列表，弹窗仅 `Clear` 自身矩形（与目录列表删除确认/排序对话框同源），容器列表在弹窗外保持可见；关闭 deferred `DOCKER-UI-5-4`。

### 10.11 排序（`S`，DOCKER-UI-14）

- `S` 对齐目录列表排序入口：打开容器排序对话框（`j`/`k`/`↑`/`↓` 选字段、`Space` 切换升降序、`Enter` 应用高亮字段、`Esc`/`Ctrl-C` 取消；小写/大写首字母直接应用升序/降序），不改变全局 `Keymap`/`SortDialog`。
- 四字段（与目录列表位置对齐，第 4 项由 `extension` 改为 `image`）：`name`/`N`（容器名）、`mtime`/`M`（Created 创建时间）、`size`/`S`（SizeRw 可写层大小，未知视 0）、`image`/`I`（镜像名；兼容 `e`/`E` 位置键）；比较用小写文本，升序/降序同目录列表，平手按容器名升序。
- 排序保存在 `DockerListState`，对话框取消不改变原排序；`/` 搜索、`=` 过滤、容器操作结果、`Tab` 驻留与恢复均保持当前排序；`:docker` 重新加载回到默认列表序。
- **DOCKER-UI-15 / DOCKER-UI-16 默认排序与状态栏**：DOCKER-UI-16 撤销目录排序继承，`:docker`（含 regular/sudo/merge）加载固定默认 `name↑`（`DockerSortSpec { field: Name, desc: false }`）；`S` 可在会话内改序，`h` 从容器根返回经 `Tab.docker_return` 内存保序；**不做持久化**（不写 config/会话/redb）。`DockerSelect` 状态栏右段显示当前容器 `容器名 (镜像名)` / `SizeRw` / `Created` 与容器排序指示及 `[cur/total]`（见 STATUSLINE-CONTRACT §4），不显示加载前目录文件信息。
- 排序对话框同样不隐藏容器列表（仅 `Clear` 弹窗矩形），所有模式名只显示于状态栏 badge（弹窗为全屏豁免覆盖层，不渲染三段式状态栏）。

### 10.7 键位冲突审计（作用域仅限容器列表）

- 容器列表键位为**模式内局部处理**（`InputMode::DockerSelect`），不修改全局 `Keymap`/用户 TOML 绑定，也不新增全局 `Action` 抢占：
  - 全局既有：`yy`→Yank、`yn`→CopyName、`yf`→CopyPath、`yc`→CopyFileObject、`w`→ToggleView、`R`→RenameBatch、`gg`→ToTop、`G`→ToBottom、`dd`→DeleteSelected、`/`→StartSearch、`n/N`→SearchNext/Prev、`s`/`S` 为既有 raw 处理。
  - 焦点在容器列表覆盖层时按键按 §10.2–§10.6 的局部语义执行；按 `Tab` 切到对侧目录栏后覆盖层保留在原锚定栏，对侧目录使用全局 Normal 绑定（含 `yy`/`p` 等）；退出容器列表覆盖层（列表获焦时 `Esc`/`q`/`h` 或进入容器）后全局绑定与用户显式绑定原样生效。
- 既有 DOCKER-UI-2 行为保留：`l`/`Enter` 进入容器根；容器根 `h`/`←` 返回容器列表并恢复光标；`w` 在容器内预览同源。

### 10.8 非阻塞与超时（DOCKER-ASYNC）

| 项 | 行为 |
| --- | --- |
| `:docker` 连接/列举 | 在后台线程执行 `connect()` + `list_containers()`；命令 Enter 立即返回并显示「正在连接 Docker daemon…」，等待期间按键与渲染保持响应；结果到达后进入 `DockerSelect`，失败显示可读错误 |
| 容器列举/进入/详情/复制 | 所有 Docker API `block_on` 调用统一包 5 秒超时；超时或 daemon 不可达返回可读提示，不改变列表/光标/滚动状态，不留半完成状态 |
| stats / logs 快照 | `container_stats_snapshot` 两段取样与 `logs_snapshot` 同受超时约束；采样失败对应字段显示 `—`，不阻断 `w` 详情预览 |
| 可观测性 | 开启 `RVIFM_PERF_LOG` 时记录 Docker 阶段事件（`stage` / `dur_ms` / 超时），未开启时零开销；用于定位慢调用 |
| 容器列表 `w` 详情 | `inspect` + `logs_snapshot` + `container_stats_snapshot` 在后台线程执行，`w` 立即显示加载提示；等待期间 UI 响应，结果到达后进入只读预览，失败给可读错误 |
| 远端预览副本 | 容器文件 `w` 的临时只读副本走磁盘流式下载（上限 16 MiB），与物理文件共用 `PreviewRenderer`/`ImageEngine` 与元数据面板；失败按 key 锁存，不周期性重复请求；单次下载截断不污染后续请求 |
| 远端目录预览 | 容器/远端目录 `w` 按既有 `preview_debounce_ms` 防抖生成只读条目快照（含图标/类型/大小/mtime）；防抖到期后由后台线程经 `RemoteFs::list`/`list_truncated` 读取并回传事件循环（UI 线程不阻塞、快速 `j/k` 光标即时响应）；渲染线程只读 `Tab` 快照，不同步访问远端；标题逻辑 `{remote}:{full}`、无边框目录列表样式；空目录可读占位；失败按 key 锁存；不写临时 `.txt` |
| 远端预览后台与键一致 | DOCKER-UI-9 / DOCKER-PREVIEW-ALIGN / DOCKER-UI-12：文件/目录预览均在防抖到期后后台读取，同一逻辑 key 在途去重；结果携带 tab 与逻辑 key，仅当前焦点 key 一致时应用，过期结果丢弃并清理已生成临时副本；渲染层与 `preview_target` 仅展示与当前焦点条目 key 一致的目录快照/文件临时副本，否则在当前逻辑标题的同源方框内显示等待态（文件：元数据面板；目录：加载提示）；目录列表高亮条目与对侧预览始终一致 |
| 详情两阶段 | `w` 与预览态 `j/k` 先在首屏显示 inspect 基础字段，logs/stats 由后台补齐；`DockerPreview` 下 `l`/`Enter` 进入当前预览容器根，样式与目录/o/O 预览同源 |
| exec 兼容与循环 | GNU `find -printf` 优先，BusyBox 容器回退 `find -exec stat` 字面 `\0` 分隔输出，避免整目录 tar 回退；`DockerSelect` 与 `DockerPreview` 的 `j`/`↓`、`k`/`↑` 循环遍历 |
| 分块上传完整性 | 容器 `write_range` 不受 512 KiB 预览读取上限影响，多块（1 MiB）上传 >512 KiB 文件按偏移拼装，结果与源文件逐字节一致 |
| 预览态焦点 | `DockerPreview` 下 `Tab` 切换预览/列表焦点；预览焦点时 `j/k` 等只滚动详情；列表标题/选中行与预览标题/边框高亮按 `tab.preview_focus` 在 S1/S2 切换（不得恒亮）；`l`/`Enter` 进入容器后保持对侧预览；详情异步结果按代次丢弃过期响应，`j/k` 切换容器后详情随高亮更新，`h` 返回列表时恢复焦点容器详情预览 |
| 无预览 Tab 后台驻留 | `DockerSelect` 按 `Tab` 不移除覆盖层：覆盖层锚定在原栏（失焦样式）保留，焦点切到对侧目录栏使用 Normal 键位（可 `yy`/`p` 交互）；再次 `Tab`/`Space` 或鼠标聚焦回锚定栏恢复容器列表键位，光标/滚动/搜索状态保持 |

### 10.9 来源读取模式与 sudo 列表（DOCKER-UI-10）

| 项 | 行为 |
| --- | --- |
| 模式选择 | `:docker`（`regular`/`--regular`）常规；`:docker sudo`（`--sudo`）sudo 读取；`:docker merge`（`--merge`）合并读取；未知参数/多余参数给用法提示；`attach` 既有语法不变 |
| 异步与加载 | 三种模式均在后台线程读取，命令立即返回加载提示；`sudo`/`merge` 失败给出可读错误，TUI 列表/光标/模式保持加载前状态（不残留半合并结果） |
| sudo CLI 口径 | 固定 argv：`sudo [-n | -A] docker ps -a --no-trunc --size --format json`；不经 shell、不拼接用户输入；先 `sudo -n` 非交互，检测到需要密码则进入既有 AskPass 输入，确认后 `sudo -A` + `rvifm --askpass` 后台执行；取消无副作用；非 Unix 返回可读不支持 |
| JSON 解析 | 接受 Docker/Podman 的 JSON 数组或逐行 JSON；字段名称兼容大小写/数组或字符串 `Names`；名称去前导 `/`、缺失回退短 ID；状态映射运行中/已停止/其它；创建时间与大小不可得时显示 `—`，解析失败可读错误不 panic |
| 合并顺序与去重 | 常规列表在前、sudo 列表在后；**FIX-DOCKER-MERGE-1：按容器 `id`（空 ID 回退 `name`）去重，Regular 优先**；每条目带来源 `Regular`/`Sudo`。Docker 单 daemon（用户在 `docker` 组）两边集合相同，去重后不再显示两遍；Podman rootless/rootful 两套存储独有容器仍保留并分别标 `U`/`S`。DOCKER-UI-15 起两组各自按继承的默认排序排列（加载时规则见 §10.11） |
| 来源标识 | DOCKER-UI-11：固定 2 字符状态列左执行状态、右来源标识 `U`（常规）/`S`（sudo）；常规模式右字符为空格；搜索/过滤仅按名称/镜像匹配，不改变来源；来源随 `DockerSelect`/`DockerPreview`/`DockerDormant`/`docker_return` 保持 |
| 来源访问 | DOCKER-UI-11（取代 DOCKER-UI-10 只读边界）：`sudo` 来源条目与常规来源对齐，进入容器、文件浏览/预览/上传/撤销、`w` 详情、`L` 日志、`s` shell、`dd`/`S`/`R` 均按来源走 `sudo -n docker` CLI；`sudo-docker:<name>` 会话区分常规同名容器；sudo 凭据过期给可读提示需重新认证，不存密码 |
| 安全 | 不启动 root rvifm 实例、不新增 root 守护进程/常驻 socket；sudo 命令 argv 固定不经 shell；密码只经既有 FIFO/askpass 流程内存传递，不落盘、不写入状态栏/日志 |

### 10.10 sudo 来源访问对齐与状态列布局（DOCKER-UI-11）

| 项 | 行为 |
| --- | --- |
| sudo 容器会话 | 从列表进入 `sudo` 来源容器使用 `sudo-docker:<name>:/path` 远端会话（`SudoDockerFs`），与常规 `docker:<name>` 区分避免合并列表同名冲突 |
| 文件 VFS | 运行中 `sudo -n docker exec` 列目录/stat/read/range/dd/mkdir/mv/rm；exec 失败或无 shell 工具时回退 `sudo -n docker cp <container>:<path> -` tar 流（列表 `LIST_CAP` 16 MiB 截断、预览 512 KiB/`PREVIEW_COPY_LIMIT`、范围读 `UNDO_MAX_BYTES`）；上传 `sudo -n docker cp - <container>:<parent>`；非运行容器只读 |
| 详情/日志/shell/操作 | `w` 详情用 `sudo -n docker inspect` JSON 映射同结构字段 + `sudo -n docker logs --timestamp --tail` 日志（stats 缺失显示 `—`）；`L` 外部终端/内嵌快照命令前缀 `sudo -n docker logs`；`s` 走 `sudo -n docker exec -it`；`dd`/`S`/`R` 走 `sudo -n docker stop/restart/rm -f`；失败按可读错误返回且保留操作前状态 |
| 授权与安全 | 复用首次 sudo 认证凭据缓存；过期/仍需密码时返回「请重新 :docker sudo/merge 认证或 sudo -v」可读提示；不保存 sudo 密码、不提升主进程、不启动 root daemon/socket、argv 固定不经 shell |
| 状态列布局 | 容器列表按目录列表同源列宽：`LIST_LEADING_BLANK` + 容器图标 + `list_name_budget`/`list_date_format` 名称列 + 固定 2 字符状态列（左执行状态 `●/○/◌`，右来源 `U/S` 或空格）+ `list_attr_text` 属性列；状态列 x 坐标与目录列表一致（同宽同配置），不只靠颜色 |
