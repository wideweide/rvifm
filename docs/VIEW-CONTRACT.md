# VIEW-CONTRACT

> 本文定义 rvifm 浏览/查看模式（预览区）的交互契约，适用于 `:view` / `w` 与 frecency 预览。
> 只描述行为规则；设计理由见 `NOTES.md`，需求分级见 `SPEC.md`，用户教程见 `GUIDE.md`，
> 验证见 `ACCEPTANCE.md`，状态栏左段模式名见 `STATUSLINE-CONTRACT.md`。

## 1. 适用入口

| 入口 | 触发 | 预览目标 |
| --- | --- | --- |
| rvifm Normal | `w` / `:view` | 当前焦点 pane 光标条目，渲染在对侧 |
| frecency Normal | `w` | 列表当前选中项，渲染在对侧 |

两入口共享对侧预览位置、`Tab` 焦点切换、预览区 Vim Normal 按键、状态栏 `N/M` 三态、`z M` 最大化；差异仅图片策略（§4）。

上表是**预览交互**入口；§4 的预览门控约束适用于**所有列表态入口**——普通目录列表、`o` frecency、`O`/`:find`/`:grep` 搜索结果、`:replace`（目录列表/结果视图/frecency 三种上下文）。各入口在「仅列表、预览未开启」时一律不执行任何 preview 相关操作，见 §4.1。

## 2. 状态定义

- **S0** 未打开预览。
- **S1** 已打开，焦点在列表；`j/k` 切条目，预览跟随。
- **S2** 已打开，焦点在预览区；按键作用于预览文本。
- **S3** 已打开，焦点在预览区且搜索激活。
- **S4** 缩略图网格（THUMB-GRID，`:thumbs` 或 S2 图片 `Enter` 进入）：预览区渲染当前目录全部
  图片小图网格，按键焦点属于网格（`j/k/h/l/方向键` 移动焦点格，独立于列表/右栏焦点），预览对侧渲染网格。

## 3. 行为矩阵

### 3.1 状态转换

| 从 | 键 | 到 | 行为 |
| --- | --- | --- | --- |
| S0 | `w` / `:view` | S1 | 打开对侧预览；状态栏左段仍为列表模式 badge（`NORMAL` / `FRECENCY NORMAL`） |
| S1 | `w` / `Esc` | S0 | 关闭预览，焦点留列表（FIX-15：`Esc` 与 `w` 同义；有已提交 `/` 搜索时 Esc 先清搜索高亮/计数并保留预览，UX-FIX-1219） |
| S1 | `Tab` | S2 | 焦点进预览 |
| S2 | `Tab` | S1 | 焦点回列表（预览保持） |
| S2 | `w` / `Esc` | S0 | 关闭预览，焦点**显式**回列表；查看内搜索已提交 query 时 Esc 先清 query/高亮并保留预览，再次 Esc 关闭（UX-FIX-1219） |
| S2 | `/` | S3 | 进入搜索 |
| S3 | `Esc` | S2 | 退出搜索，状态栏恢复滚动/总行 |
| S1 | `:thumbs` | S4 | 进入缩略图网格（仅本地目录且有图片；否则可读报错） |
| S4 | `Esc` / `:thumbs` | S1 | 退出网格，view 模式保持，预览回普通跟随；清除 `thumb_grid` 并重置缩略图加载代次 |
| S4 | `w` | S0 | 关闭预览，焦点回列表；清除 `thumb_grid` 并重置缩略图加载代次；之后再次 `w` 显示当前文件预览而非旧网格 |
| S4 | `Enter` | S2 | 打开焦点格图片进入普通图片预览并保持预览区焦点（网格清除、列表光标同步、键位表 `view`）；可再次 `Enter` 回 S4 并定位当前图 |
| S1/S2 | `:thumbs` / S2 图片 `Enter` | S4 | 进入网格（快照顺序 = 焦点栏当前排序/过滤后的图片序列；尽量定位当前图片） |

### 3.2 S1（焦点在列表）

| 键 | 行为 |
| --- | --- |
| `j/k/gg/G` | 移动列表光标，预览内容跟随 |
| `N + j/k` | 一次移动 N 个条目，预览跟随 |
| `Ngg` / `NG` | 跳转到第 N 个条目（1-based），预览跟随（数字前缀语义与 SEARCH-CONTRACT §4.7a 一致） |
| `Tab` | 进入 S2 |
| `Esc` | 关闭预览回 S0（焦点留列表；与 `w` 同义，FIX-15） |

### 3.3 S2（焦点在预览区）

| 键 | 行为 |
| --- | --- |
| `j/k` | 预览文本逐行滚动 |
| `gg/G` | 预览文本首/尾 |
| `N + j/k` | 滚动 N 行 |
| `n/N` | 跳到下一个/上一个匹配（搜索已提交时） |
| `yy` | 复制预览当前行到系统剪贴板（OSC52） |
| `v` / `V` | 可视选择预览文本；`y` 复制选区 |
| `/` | 进入 S3，即时高亮 |
| `:N` | 跳转到预览文本第 N 行；N 超出总行数时跳到末行，状态栏提示「行号超出范围，已跳到末行」（VIEW-LINE；`N` 为空/非数字时取消，不跳转） |
| `z M` | 最大化/半屏（两键序列，先 `z` 再大写 `M`）；最大化占满整个主区（左右列表均隐藏、不覆盖），内容按最大化后的宽度重新换行/缩放渲染 |
| `zz` | 视口居中（ZKEY-4），不用于最大化 |
| `w` / `Esc` | 关闭预览，焦点回列表（S0） |
| `Tab` | 回列表（S1） |
| `[` / `]` | PDF 上一页/下一页；**大 PDF（≥64MiB）不生效**并提示「PDF 超过 64MiB，仅预览第一页（不支持翻页）」（PDF-LIMIT，2026-12-16） |
| Tab/Esc 退出（PDF-LIMIT） | S2 内 `Tab` 无条件清 `preview_focus` 回列表、`Esc` 关闭查看区并清 `view_mode`/`viewer`/`preview_focus`，并复位键位表到 Normal；不依赖 keymap 映射或 `PreviewNav` 返回路径。`:N` 行号输入态的 `Esc` 取消行为不变 |
| `gt`/`gT`/`Ngt`/`gn`/`gc`（PREVIEW-FIX，2026-12-17） | S2 预览焦点下仍支持全局标签键：`gt` 下一个、`gT` 上一个、`Ngt`/`N gT` 跳到第 N 个（越界钳制末 tab）、`gn` 新建、`gc` 关闭；计数语义与列表一致。切换后若新 tab 仍处于预览焦点则键位表保持 `view`，否则回到 Normal 列表键位表；`PreviewNav` 不得吞掉 `g` 前缀的标签序列 |

### 3.3.1 S2 图片序列、多页图片与 PDF 导航（IMGUX，2026-12-18）

| 键 | 行为 |
| --- | --- |
| 图片 `j`/`Down`/`l`/`Right`（`N` 前缀） | 下一张/下 N 张图片（跳过非图片；序列按 S1 焦点栏当前排序/过滤结果；边界钳制并提示；同步列表光标与 `viewer.path`，页重置 0） |
| 图片 `k`/`Up`/`h`/`Left`（`N` 前缀） | 上一张/上 N 张图片（同上） |
| 图片 `gg` / `G` | 序列第一张 / 最后一张图片（同步列表光标） |
| 图片 `Enter` | 进入 S4 缩略图网格并定位当前图（`preview_focus=false`、键位表回 Normal）；网格路径与序列同源 S1 排序/过滤 |
| 多页图片 / PDF `J` / `.` / `]` | 下一帧/页；`N` 前缀跳到第 N 页/帧（1-based，按已知总数钳制） |
| 多页图片 / PDF `K` / `,` / `[` | 上一帧/页；`N` 前缀语义同上；`[`/`]` 保留 PDF 既有别名 |
| 图片/PDF `O` | 用既有 `[open]`/`[opener]` 分层 + 系统 opener 打开当前预览文件（记录 file open 与钩子） |
| 单页图片翻页/越界 | 单页图片翻页给「单页图片，没有其它页」；到首页/末页/首张/末张给可读提示，不越界 |
| 大 PDF（≥64MiB） | 任何翻页键均不生效，提示既有「PDF 超过 64MiB，仅预览第一页（不支持翻页）」 |

- `n`/`N` 在 S2 仍是文本搜索匹配跳转，**不得**改为翻页；`J/K` 仅 S2 图片/PDF 上下文接管（S1 列表 `J/K` 仍为标记并移动）。
- S4 网格 `Enter` 打开焦点图后返回 S2 并保持 `preview_focus=true`（键位表 `view`）；再次 `Enter` 回到 S4 并定位当前图，支持连续“预览 ↔ 网格”往返导航。
- 图片序列仅适用于本地物理目录当前焦点栏；搜索结果/归档/远端不提供 S2 图片序列。文本/Markdown 的 S2 `j/k/gg/G` 滚动语义不变。
- 状态栏中段显示图片序列位置 `图片 i/N`；多页图片/PDF 右段显示 `页 p/N`（总数未探测完成前只显示已知页码语义，完成后回填）；模式名不变。

### 3.4 S3（搜索中）

> **落地状态（2026-12-02）**：V5-2 / V5-3 已落地。`/` 进入查看区搜索后，字符/退格即时同步查询并重算首个匹配（实时高亮）；已有查询时 `n`/`N` 跳上/下一个匹配且不进入输入缓冲；`Esc` 取消。输入态行来源与 S2 相同（Markdown 用渲染样式行）。

> **FIX-BROWSE-SEARCH / MATCH-HILITE-1/2（2026-12-29 修订）**：对齐 Vim `Search` / `CurSearch` 分离——两级使用**不同主题 token** `search` / `cur_search`；未定义时回退普通匹配 = 黄底黑字、当前焦点匹配 = 橙底黑字 + `BOLD | UNDERLINED` + 当前行 `▶` gutter。**仅加粗不构成有效区分**，CurSearch 必须在底色/修饰上明显区别于 Search（主题仅定义 Search 时 CurSearch 仍用回退强区分）。该两级语义为全局统一契约，VIEW 文本/`.md`、`:grep` 结果、`o`/`O`/`:find` 结果、目录与 Docker 列表搜索共用同一 `query_match_style(is_current)`，随 `n/N` 与 cursor 实时移动，焦点行整行反显时不得把匹配片段吞成黑块；**`n/N` 采用 sticky 视口**——目标匹配已在 `[scroll, scroll+viewport_h)` 内时不滚动，仅视口外做最小滚动（FIX-PREVIEW-NAV-1）；`match_line`/`match_index` 统一为**行号索引**（非匹配序号），跳转落点必须与 CurSearch 渲染行一致；超宽行按匹配位置水平移入可视列，不破坏行号与 `.md` 渲染行（FIX-CURSEARCH-VIEW）；**搜索计数与 `n/N` 按匹配出现次数（occurrence）逐项进行**（同行多个匹配分别计数与高亮），状态栏 `N/M` 为真实 occurrence 序号/总数（严禁行号 `% 匹配行数`），`/` 提交为第 1 项，视口外跳转按真实内容高度（扣标题与边框）滚入可见，CurSearch 仅标当前 occurrence（FIX-CURSEARCH-OCC）。

| 键 | 行为 |
| --- | --- |
| 字符输入 | 实时过滤并高亮匹配（普通匹配黄底，当前匹配加粗黄底） |
| `n/N` | 跳匹配，状态栏显示「当前匹配/总匹配」 |
| `Esc` | 回 S2，状态栏恢复滚动位置，清除高亮 |

### 3.5 S4（缩略图网格，THUMB-GRID）

> **落地状态（2026-12-03）**：`:thumbs` 进入；解码/编码与单图预览同源（`ImageEngine` +
> `decode_for_preview`，小 max side 192），网格缓存按路径命中零解码；无图片目录或
> 归档/远端目录可读报错。

| 键 | 行为 |
| --- | --- |
| `j`/`Down` | 焦点格下移一行并按行循环（底行向下回首行；末行不足列时落到该行最后一项） |
| `k`/`Up` | 焦点格上移一行并按行循环（首行向上回底行；目标行不足列时落到该行最后一项） |
| `h`/`Left` | 焦点格左移一格；首项继续左移循环到最后一项 |
| `l`/`Right` | 焦点格右移一格；末项继续右移循环到第一项 |
| `Enter` | 打开焦点格图片，进入普通图片预览（S2，网格清除，列表光标同步，`preview_focus=true`、键位表 `view`）；再次 `Enter` 回到网格并定位当前图 |
| `Esc` / `:thumbs` | 退出网格回 S1（view 模式保持，网格清除并重置加载代次） |
| `w` | 关闭预览回 S0（网格清除并重置加载代次）；再次 `w` 显示当前文件预览 |
| `:` | 放行进入命令模式（`:thumbs` 再执行即退出） |
| 其余 | 照常（`q` 退出等不受影响；列表光标不动） |

**按键归属（IMGUX-FIX3，2026-12-18）**：S4 网格按键在列表/右栏焦点路由、数字计数与前缀序列之前处理，独立于 `tab.focus`/对侧列表焦点；网格激活时左右目录栏不显示焦点样式，网格标题/边框与焦点格外侧阴影高亮。`h/l` 为左右、`j/k` 为上下，不触发对侧目录导航。

**S4 网格渲染（IMGUX-FIX / IMGUX-FIX2，2026-12-18）**：
- 不画单元格外框/边框；每个单元格固定 14 列 × 10 行、间距 1（按预览区可容纳整列/整行数向下取整，所有完整可见格尺寸一致，不裁剪尾部列/行成更小格）：上方 9 行为缩略图区域、最下方 1 行为文件名（居中并按格宽截断）；焦点格**仅在文件名下部高亮**：焦点文件名使用主题焦点色（`focused_border` / `pane_border_style(true)`）加粗并下划线（`UNDERLINED`），不反显、不画外侧阴影/边框（无 `▌`/`▀` gap 阴影）；无主题色时以加粗+下划线兜底。焦点切换仅改文本样式，不重编码缩略图/不发额外图像协议。
- 网格缩略图解码上限 512px 并在格内等比放大填充（解决小缩略图在格内留下大空隙；普通图片预览仍保持「小图不放大居中、大图缩小适配视口」契约）；缩略图与文件名/相邻行列保持紧凑。
- **异步加载过渡（IMGUX-FIX2）**：进入 S4 或滚动露出新可见格时，渲染线程不同步解码缺失缩略图；缺失格显示 `⠋ 加载中…`（盲文 spinner 100ms 帧；`animations=false`/`NO_COLOR` 静态 `[⋯] 加载中…`），后台按 `PreviewSlot` 限流解码可见格、结果写回 `thumb_cache` 并触发重绘；`idle skip` 在加载槽位在途/结果到达时不得跳过绘制；退出/重进网格取消旧代次结果。
- **缩略图协议缓存（IMGUX-FIX4）**：渲染线程对可见格按 `(path, 图像矩形宽高, cell 像素尺度, 协议)` 缓存已编码 `Protocol` 与绘制矩形；命中时直接渲染缓存协议，不 clone 解码图、不重新 resize/encode；仅缓存缺失或尺寸/尺度/协议变化时同步编码单格一次并回填。焦点返回全量重绘与 `j/k/h/l` 焦点移动必须复用缓存协议（不重编码全部缩略图），保证按键与高亮即时响应；缓存随网格生命周期销毁，容量满可清空重建。
- 焦点超当前可视行时自动垂直滚动使焦点行可见（焦点按行移动时滚动跟随）；`j/k` 等焦点移动负责滚动，图片本身由 TUI 按当前可见格重绘，不依赖终端原生滚动。标题/瞬时消息显示当前焦点序号 `i/N`。

### 3.6 鼠标拖选（M126，任意预览状态）

| 事件 | 行为 |
| --- | --- |
| 左键按下并拖动 ≥1 单元格 | 预览文本区叠加选区高亮（主题 Visual 色，缺失回退反色）；裁剪到边框内区 |
| 左键释放 | 复制渲染缓冲区选中的可见文本（所见字符；跨行以 `\n` 连接；行尾不补空格；行首 DIM 行号 gutter 不入复制）；释放后清除选区 |
| 左键单击（无位移） | 保持既有单击行为，不进入选区 |
| 左键单击被查看器覆盖的 pane（`:view` 对侧预览、Single / PreviewRight 的预览区） | 不切换列表焦点、不移动列表光标，也不触发 `..` 行位置的返回上级——整栏为预览文本，单击仅是拖选起点 |
| `[ui] mouse_capture=false` | 不启用捕获，本节全部不生效，终端原生选择可用 |

选区复制与 §3.2 `yy` / `v`+`y` 同走系统剪贴板（OSC52 → 平台命令回退，见 COMMAND-CONTRACT 同名规则）；成功不提示，全部失败提示「复制失败：剪贴板不可用」。

### 3.7 删除/粘贴后的光标定位（LIST-CURSOR-1）

适用于所有列表类 Normal 模式（目录列表、frecency 结果列表、`:find`/`:grep` 结果列表、命令补全结果列表）；由共享 `post_delete_cursor` / `post_paste_cursor` 实现，不各写一套。

| 操作 | 光标定位 |
| --- | --- |
| 单个删除 | 被删除条目的下一个条目；若下方无条目，定位到上方第一个条目 |
| 批量删除（Visual/tag） | 被删除区块之后的下一个条目；若下方无条目，定位到上方第一个条目 |
| 粘贴 | 被粘贴的第一个条目 |

**视图可用性**（C05 A，不同搜索/补全视图对删除的支持不同）：
- **`:grep` 结果**：只读（无删除/粘贴，不适用本表）。
- **`:find` / `O` 结果**、**命令补全外部命令**、**目录列表**、**frecency 面板**：可删除（单条 `dd` 与批量 `d`），删除后光标定位严格遵循本表。
- 详见 SEARCH-CONTRACT §3.6、SEARCH-CONTRACT §4.6、COMMAND-CONTRACT §5。

## 4. 预览触发条件与图片策略

> **PERF-FIX 契约（2026-12-09；PDF-GATE 补充 2026-12-10）**：预览（任何文件类型——图片/归档/Office/PDF/markdown）**仅在 view 模式（`w` / `:view`，S1/S2/S3/S4）触发**。S0（未开启预览）下 `j/k` 移动光标**不触发任何 preview 相关操作**——包括但不限于解码、渲染、后台解析、**就绪判定 / 缓存预热 / 外部工具调用**。此前 M117 曾为图片在 S0 也解码（"普通侧栏也要能看图"），实测 S0 滚动经过 png/jpg 每张解码 ~3s 造成卡顿；2026-12-10 又发现 PDF 就绪判定在 S0 同步跑 `pdf-inspector` + `pdftoppm`（14MB PDF 阻塞 3.7s、214MB 阻塞 5.6s），故把约束从「解码/解析」扩展到「任何 preview 相关操作」。

| 状态 | 图片 | 归档/Office/PDF/markdown |
| --- | --- | --- |
| S0（未按 `w`） | **不解码、不渲染** | **不解析** |
| S1/S2/S3（`w` 已开） | 渲染图片本体（`ratatui-image` 协议探测 → halfblocks 回退） | 后台解析 |
| S4（缩略图网格） | 网格小图解码按网格逻辑 | 不适用 |
| frecency 预览（`w`） | 只显示元数据（尺寸、格式），不渲染本体 | 后台解析 |

- **单栏搜索视图预览（SINGLE-SEARCH-1）**：`[ui] layout = single` 下 `o`/`O`/`:find`/`:grep` 的预览不再是半屏对侧分栏，而是全宽列表 ↔ 全宽预览互斥切换（`w` 开并聚焦查看区，`w`/`Esc` 返回全宽列表；`:grep` 亦可 `l`/`Enter`/再次单击已聚焦行进全宽预览，预览态 `Enter` 跳转并退出）；与目录列表 `single_viewer` 同源，双栏及 `:grep` 原语义不变，详见 SEARCH-CONTRACT §3.1/§4.1/§4.2。
- **Android/Termux 协议查询默认关闭（ANDROID-TERMUX-1 / AT-2）**：`cfg(target_os = "android")` 或 `$TERMUX_VERSION` 存在时不发起 `ratatui-image` 的 `Picker::from_query_stdio()` 探测，直接进入 halfblocks（避免 qemu/tmux 下吞掉首次按键；图片仍可正常 halfblocks 预览）；`RVIFM_IMAGE_PROTOCOL_QUERY=1|true|on` 可显式重新开启，`[preview] image_protocol_query=false` 或 env `0|false|off` 始终关闭。其余平台保持「默认查询一次 → halfblocks 回退」不变，不按终端硬编码协议分支。
- S1 快速滚动时 preview worker 并发限流 ≤2（`PreviewSlot`），超限跳过本次 spawn，停下后下一帧补触发；旧请求 generation 不匹配即丢弃（§7）。
- 流式压缩归档（tar.gz/xz/bz2/zst/deb）预览按 ARCHIVE-CONTRACT §8 分流：有索引（.idx/.bz2list）→ 成员列表；无索引 → 仅元数据，不解压（原 >64MB「归档较大」提示仅保留给非流式路径的同名护栏场景）。
- 图片几何单元必须使用终端实际物理 cell 像素：优先 `TIOCGWINSZ`/`crossterm::terminal::window_size()` 的 `(ws_xpixel/cols, ws_ypixel/rows)`（tmux 下为 pane pty 的 window cell），不可用时回退 `Picker::font_size`；不得仅信 `CSI 16 t` 上报值（foot ≤1.16.2 在 Wayland 缩放下返回 `cell/scale`，foot 1.17 起改为未缩放）。终端缩放/缩放改变 cell 像素尺度后须失效图片/PDF `ThreadPreview` 缓存并按新尺度重编码；小图不放大居中、大图等比完整适配视口不变。
- **图片格式与多页（IMGUX / IMGUX-FIX）**：支持 PNG/JPEG/GIF/WebP/BMP/TIFF（`.tif`/`.tiff`）；静态 WebP（VP8/VP8L）走 image crate 静态解码，动画 GIF/WebP 与多页 TIFF 走帧/页探测与手动翻页；首帧默认、不自动播放；页/帧数后台探测后缓存，渲染线程只读。
- **Sixel 超长载荷自动缩放（IMGUX-FIX2 / IMGUX-FIX3）**：Sixel 后台编码结果载荷超过 900,000 字节（低于 tmux 3.4 `INPUT_BUF_LIMIT=1048576`，避免整条 DCS 被截断/丢弃而空白）时，先用已解码缓存图像的尺寸元数据计算自然适配矩形，按载荷比例自动等比缩小预览 cell 矩形并重新编码 Sixel：目标 850,000 字节安全余量，单次系数 `clamp(sqrt(850000/payload), 0.25, 0.95)`，最小缩放 0.10，最多 6 次；保持窗口居中/宽高比且不重新解码文件，普通小图仍按原几何（不放大）。仅当达到最小缩放/次数上限仍超限时才最后回退 halfblocks（同 cell 尺度/当前矩形）；自动缩放与最后回退仅作用于当前图片（图片/PDF 视觉页线程协议槽共用），不改变全局协议探测、不写终端特定硬编码分支，阈值对所有终端一致。

### 4.1 各入口的列表态门控（PERF-FIX / PDF-GATE）

上表与 S0 规则对**所有入口**一致适用。「仅列表、预览未开启」= 该入口的预览开关为关（`o` 的 `frecency_preview` 默认 false；`O`/`:find` 的 `preview_open` 默认 false；`:replace` 未进入确认会话）。

| 入口 | 列表态（预览未开启） | 预览开启后 |
| --- | --- | --- |
| 普通目录列表（`w`/`:view`） | **不执行任何 preview 操作**（含 PDF 视觉就绪判定、图片解码、归档/Office/PDF/markdown 解析） | S1/S2/S3/S4 按 §4 主表 |
| `o` frecency 面板 | `frecency_preview=false` 且不按 `w` 时同上；显式开启后只显示元数据（尺寸/格式），不渲染图片本体 | 后台解析按 §4 主表 |
| `O` / `:find` 结果 | `preview_open=false`（默认）时同上，列表占满焦点栏 | 按 `w` 开启后按 §4 主表，默认显隐见 SEARCH-CONTRACT §4.1 |
| `:grep` 结果 | 默认 `preview_open=true`（内容搜索显式开启，按 S1 规则）；按 `w`/`Esc` 关闭后同上 | S1/S2'/S3' 按 §4 主表与 SEARCH-CONTRACT §3.5 |
| `:replace`（三种上下文） | 未进入确认会话时不接管对侧查看区、不触发任何 preview 操作 | 确认会话期间显示会话内存内容，见 COMMAND-CONTRACT §10.5 |
| 归档浏览（`Location::Archive`） | 未按 `w` 时**不提取成员临时副本**（`extract_member_to_temp`，同步读取 + 写盘至 64MB）；光标停在成员上也不生成 | 按 `w` 后按防抖生成临时副本供预览 |

- PREVIEW-AUDIT-2（2026-12-10）：归档成员临时副本提取被明确纳入 S0 门控，与 PDF 就绪判定同为「非解码/非解析的旁路 preview 操作」，不得绕过 §4 约束。

理由见 `NOTES.md`。

### 4.2 预览生成与取消（PERF-PREVIEW，2026-12-14）

以下规则对 §1 全部入口的**预览开启态**生效（S0 门控见 §4.1，不变）：

| 项 | 行为（固定阈值，实现不得自选） |
| --- | --- |
| 延时预览 | 滚动/光标移动停止后延迟 **100ms**（复用 `[ui] preview_debounce_ms` 既有默认，取建议 100–150ms 下限）触发生成；窗口内再次移动只重置计时，不生成中间预览 |
| 生成位置 | 预览生成一律在后台 worker 执行；**渲染线程禁止同步生成**——`special_preview` 缓存 miss 时渲染只显示占位（加载中）或元数据，不得在渲染闭包内调用归档解压/成员列表/PDF 文本提取等同步生成 |
| 协作式取消 | 光标/滚动改变预览目标即置取消标志（共享目标代次）；worker 在**阶段边界检查点**（provider 匹配后、读取索引前/后、成员列表收集循环中、md 读取后）发现目标已变更即退出、不发结果；**不得强制 kill 线程**；活跃 worker ≤2（`PreviewSlot`）；结果到达时代次不匹配仍丢弃（兜底，不变） |
| 归档分流 | 有索引（`.idx` / `.bz2list`）→ worker **直接读取索引中的成员数据产出成员列表，禁止为生成预览再 `open_dispatch` / `list` 解码原始归档**（PERF-DEB-FIX 写死）；无索引 → **仅元数据**（大小/日期/类型 + 提示），不触发解码；详见 ARCHIVE-CONTRACT §8 |
| 停留触发索引 | 光标在同一可索引归档上停留 **1.5 秒**（1500ms）后自动入队后台索引；索引走既有全局串行队列，不阻塞预览与滚动；索引期间预览显示「索引中」或元数据；完成后预览自动刷新（无需按键） |
| 索引状态栏 | 不新增状态栏模式名或中段提示；索引进度/失败仍由 ARCHIVE-CONTRACT §7 的既有状态栏文案与状态列承载（STATUSLINE-CONTRACT 模式名映射不变） |
| 就绪判定（PP-8） | `target_preview_ready` 一律**只查缓存**（md/special/decoded/PAGE_CACHE 命中），**禁止**在就绪判定里同步调 `cached_visual_page_png`、pdf-inspector、pdftoppm 或任何外部进程；S0/S1 目录滚动（`j/k` 落到 PDF/Office/归档/图片）不得因就绪判定阻塞主线程 |
| S1/S2 PDF 视觉页（PP-8-S2 / PREVIEW-FIX） | `w`/`:view` 首次开启进入 S1 即派发当前 PDF 视觉页的**后台 worker**（`pdf_page`，不要求先 `Tab` 进 S2、不等防抖）；S1 就绪后直接渲染视觉页（默认 `pdf_image_pages=1` 下无文本/图片型 PDF 首页可预览）。S1 导航换目标仍按 100ms 防抖到期后才派发新页，窗口内移动不生成中间页；S2 `Tab`/`[`/`]` 同样走后台 worker（协作取消 + `PreviewSlot` 限流）。渲染线程只查 PAGE_CACHE 命中显示 PNG，未命中显示加载占位/文本回退，**不再同步调用** `cached_visual_page_png` |
| PDF 视觉页渲染去同步（PREVIEW-FIX） | 渲染线程**禁止每帧同步解码 PNG / 缩放 / 协议编码**（原 `render_file` 每帧 `decode(path)` + `new_protocol`，halfblocks 842KB PNG 单帧 ~1.7s）：PNG 解码与预缩放放后台，渲染走线程化协议缓存（`ThreadProtocol`，键覆盖 `(path, page, area, 协议/字体尺寸)`）；稳态帧耗时 <100ms，无秒级帧；失败/超时回退文本或元数据占位。缓存协议在布局/主题变化外可跨帧复用，全量重绘也直接复用缓存协议 |
| special 预览 worker 归属（SCROLL-FIX，2026-12-17） | Office/归档等由 `special_preview` 后台 worker 负责的目标，`refresh_viewer_async` 不得再投递通用文本 Viewer 载荷或递增共享 `preview_generation`（否则顶掉在途 special 结果、`special_pending` 永真并触发空闲逐帧重绘/重复 spawn）；`viewer_pending` 对这类目标不得残留。special worker 结果到达后正常写入缓存并提交 viewer 目标。 |
| 后台结果必画（PREVIEW-FIX） | run loop 在绘制前收割 preview/PDF/图片 resize 等后台结果，或把「有结果到达」置为 dirty/force 重绘；`idle skip` 不得吞掉后台结果帧（结果到达后的下一帧必须反映新内容，不能停在旧帧直到下次按键）。`has_pending_background_work` 覆盖所有预览结果通道（含 viewer/special/md/image/pdf_page/线程化协议 resize 结果） |
| 图片解码缓存与相邻预取（IMGUX） | 解码结果按 `(path, page)` 进 LRU（容量 4）；仅在 `view_mode`、当前预览目标已过 100ms 防抖且当前图片已解码后才预取序列相邻图，每次至多一个预取任务、遵守 `PreviewSlot` ≤2；快速滚动/防抖窗口/非预览态不触发预取或缓存预热；目标变更后旧 `image_generation` 结果丢弃；预取结果不改变当前帧、不强制重绘；线程化协议缓存仍按 path/page/area/cell 尺度失效（FIX-21 `Event::Resize` 同时失效协议缓存） |
| 图片结果代次与预取安全（IMGUX-FIX） | 静态 WebP 按 image crate 解码（动画解码仅用于动画帧）；drain 结果先校验 `image_generation` 再清 `image_pending`，旧代次不得清当前 pending；当前代次主预览结果必置 dirty 重绘（即使 `was_pending=false`）；主目标命中在途预取 key 时提升该预取为当前主任务避免重复解码；纯预取结果不强制重绘、不污染失败状态 |
| Sixel 缩放重建（IMGUX-FIX3） | Sixel 超限响应触发当前 `ThreadPreview` 记录更小 `scale`/次数并重建协议（保留同一图片/页，不递增图片解码 generation、不等防抖）；重建期间 `has_pending_background_work` 与必重绘覆盖，旧协议结果作废；路径/页切换重置 scale=1.0/尝试次数/回退标记，cell 尺度变化仍失效整个协议缓存 |
| 大 PDF 限制（PDF-LIMIT） | 文件 **≥64MiB** 视为大 PDF：`refresh_pdf_page_async` 与渲染分支强制 `page=0`，`[`/`]` 不翻页并给可读提示；进入查看区时 `viewer.page>0` 重置为 0。阈值固定、不配置；小 PDF 行为不变。此限制只约束页数，不改变后台 worker/取消语义 |
| 网格协议缓存与焦点返回（IMGUX-FIX4） | 网格缩略图已编码协议按 `(path, 图像矩形宽高, cell 像素尺度, 协议)` 缓存，命中直接渲染 `Image::new(&protocol)`，不 clone 解码图、不每帧重编码；`FocusGained` 强制全量重绘与 `j/k/h/l` 焦点移动复用缓存，仅 miss/变尺寸时编码单格；缓存随网格销毁 |

（原 S2 同步遗留例外已按用户 2026-12-16 裁决移除——只做后台化，不引入大文件护栏。）

### 4.3 状态列与索引衔接

停留触发索引、索引完成后预览自动刷新（无需按键）的行为见 ARCHIVE-CONTRACT §8；本文不重复。

### 4.4 w 预览触发模型（PVIEW 蒸馏，2026-12-16）

> 来源：用户四条原则（千问分享链接蒸馏），外部 AI 草稿非事实源；以仓库现版为准。此节只写**已确认口径**，不是新状态机——S0–S4 定义见 §2/§3。

| 原则 | 落地口径 | 状态 |
| --- | --- | --- |
| `w` 首次开启立即启动浏览 | `w`/`:view` 走**即时通道**：当帧 `toggle_view` + `activate_viewer`，不等 `preview_debounce_ms`、不阻塞列表绘制；预览区先显示元数据/加载态，就绪后回填 | 既有行为，写死 |
| 导航键进入新文件延时预览 | `j/k/gg/G` 等改目标走 **100ms** 防抖（`[ui] preview_debounce_ms`）；窗口内再移动只重置计时；防抖期间只显示元数据面板（§9），不生成中间预览 | 既有防抖 + 新增元数据态 |
| 文本保持现状 | S1 仅读开头 `max_lines` 行；大文件走 `viewport` 虚拟视口（`virtual_text_threshold`）；S2 浏览区翻页看全部。本批次不改文本读取/翻页 | 既有行为，明确不改 |
| 压缩文件不按大小限制、复用 VFS 递归、成员预览（ARCHIVE-PREVIEW-2） | 归档打开无体积阈值、VFS 支持递归进入子目录（既有）；**`Location::Archive` 内 `w` 恢复成员预览**：成员 hover 防抖提取为单个临时只读副本后走正常预览；成员本身是嵌套归档时不提取（避免第二层）；归档文件本身的 `w` 成员列表预览不变（ARCHIVE-CONTRACT §8/§8.1）；64MB 成员内存读取护栏保留（不是打开/落盘阈值） | 取代 PVIEW-4 CUT |

### 4.5 Markdown 预览渲染（M97 / MD-CHECKBOX）

| 项 | 行为 |
| --- | --- |
| 任务列表 | `markdown_render = true` 时 GFM 任务列表项 `- [ ]` 渲染为 `[ ]`，`- [x]` / `- [X]` 渲染为 `[✓]`（mdcat `TaskListMarker`） |
| 表格单元格任务标记 | GFM 表格行（表头/表体）单元格内联代码之外的独立 `[ ]` 渲染为 `[ ]`，`[x]` / `[X]` 与任务列表一致渲染为 `[✓]`；渲染前规范化，保持列对齐；`[✓]` 为 1 个宽度的字形，不改表格列语义 |
| 不受影响区域 | 单元格内联代码 `` `[x]` ``、围栏代码块、普通段落中的裸 `[x]` / `[X]` 保持字面量，不按任务标记转换 |
| 其它 | 沿用 mdcat 库模式 GFM 渲染、后台 worker、md_cache、按宽度换行与 viewer 搜索/滚动链；不新增配置项 |

## 5. 状态栏 `N/M`

`N/M` 三态语义如下；状态栏左段模式名（`VIEW` / `FRECENCY VIEW`）与布局见 `STATUSLINE-CONTRACT.md`。

| 上下文 | 状态 | 含义 |
| --- | --- | --- |
| 列表（rvifm） | 任意 | 当前文件索引 / 目录条目总数 |
| 列表（frecency） | 任意 | 当前匹配索引 / 过滤后匹配总数 |
| 预览区 | 非搜索 | 滚动位置 / 总行数 |
| 预览区 | 搜索中或 `n/N` 后 | 当前匹配 / 总匹配 |
| 预览区 | `Esc` 退出搜索后 | 恢复滚动位置 / 总行数 |
| 预览区（图片 S2） | 非搜索 | 右段 N/M 为图片序列位置/图片总数（中段另示 `图片 i/N`）；多页图片页指示见下 |
| 预览区（图片/PDF 视觉 S2） | 非搜索且页数已知 | 右段 `页 p/N`（页/帧 1-based）优先于行滚动；图片序列位置仍在中段 `图片 i/N` |

## 6. 键位上下文隔离

预览区的 `yy` / `v` / `V` / `y` / `/` / `n` / `N` 只作用于预览文本，不触发目录列表的文件操作或跳转语义。预览内容随列表光标移动自动更新；切换条目不残留上次渲染状态。

**`:` 的上下文隔离（VIEW-LINE）**：查看区（S2/S3）的 `:` 是**行号跳转前缀**，不是命令模式入口——输入 `:` 后跟数字与 `Enter` 跳到该行；不触发命令模式、不修改文件、不进入撤销栈。与目录列表的 `:`（进入命令模式）语义不同；这是刻意的 TUI 阅读器取舍（理由见 `NOTES.md`）。grep 浏览区（SEARCH-CONTRACT §4.3）的 `:N` 复用同一行为。

**S2 标签切换（PREVIEW-FIX，2026-12-17）**：S2 预览焦点下 `gt`/`gT`/`Ngt`/`N gT`/`gn`/`gc` 仍按全局标签语义生效，计数与列表一致（`3gt` 跳第 3 个 tab、越界钳制末 tab）。数字计数与 `g` 前缀序列必须先于 `PreviewNav` 的预览滚动语义识别，不得把 `3g` 当预览计数/前缀并把 `t` 丢弃。切换 tab 后：若新 tab 的 `viewer.is_some() && preview_focus` 则键位表保持 `Some("view")`，否则 `switch_mode_map(None)`，避免新 tab 在列表焦点却沿用查看区映射（或反之）。`gn`/`gc` 新建/关闭后活动 tab 与键位表同步更新。

## 7. 加载指示与防抖（PREVIEW-LOADING / PREVIEW-DEBOUNCE）

| 场景 | 行为 |
| --- | --- |
| 异步预览生成中（文本/图片/Office/PDF/目录 tree 等） | 显示 `<spinner> 加载中…`；spinner 帧 `⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏`，100ms 切换，复用现有 tick |
| `[ui] animations = false` 或 `NO_COLOR` | 显示静态 `[⋯] 加载中…`，不闪烁 |
| 光标移动/鼠标点击切换预览目标 | 延迟 `[ui] preview_debounce_ms`（默认 100）后发起渲染；窗口内再次移动重置计时 |
| 回访**已渲染完成**的目标（md/Office/归档/图片缓存命中） | 直接渲染缓存内容，不进入 pending/「加载中」占位（FIX-15：此前 viewer.path 冻结导致缓存命中也反复闪加载） |
| 旧请求在光标已移动后返回 | 丢弃，不渲染（generation/request-id 或目标快照比对） |
| 防抖/加载等待期间 | **显示元数据面板**（PVIEW，见 §9），不闪空白、不生成预览重活；`animations=false` / `NO_COLOR` 时面板静态渲染，spinner 退化为 `[⋯]` |
| 空闲重绘（SCROLL-FIX） | 状态栏静态消息不驱动每 100ms 重绘：`idle skip` 仅在消息内容较上一已绘制帧变化、事件到达、有后台工作或归档索引 spinner 动画时绘制；后台结果到达仍必画一帧。 |
| 后台结果到达（PREVIEW-FIX） | 绘制前收割 preview/PDF/图片 resize 结果或置 dirty；结果到达必画一帧，`idle skip` 不吞后台结果帧；PDF 视觉稳态渲染走缓存协议、不每帧解码重编码 |
| 焦点返回（PDF-LIMIT / FLICKER-1 / PREVIEW-FIX） | `FocusGained` 置强制重绘；全量重绘只重置后备缓冲后原地重写全部内容单元格，**禁止物理清屏**（无 `CSI 2J`、无空白帧、无 DSR 往返），因此不闪烁；PDF 视觉内容经已缓存协议原地重写恢复，不重新解码 PNG。tmux 下仅当 `focus-events` 未确认开启时按 1 秒周期执行同款原地全量重绘（确认 `on` 时不做周期重绘，仅靠事件）；`pdf_page_pending` 与后台结果通道算作后台工作，禁止 idle skip 吞掉结果帧 |
| 已提交但目标已变的 worker | 只丢弃回写，不强制取消（§4.2 协作取消语义不变） |
| 归档/远端文件临时副本等待（DOCKER-PREVIEW-ALIGN，取代 DOCKER-UI-8 独立占位） | 不再显示无边框「预览准备中…」：与本地预览同源渲染 `render_view_box`（同一逻辑路径 `{host}:{member}` / `{remote}:{full}`，焦点 `TopLineSel`/失焦 `TopLine` 随 S1/S2 切换，方框边框）与 §9 元数据面板，字段取父目录已加载 `FileItem`（size/mtime/权限/MIME，缺值 `—`），不请求远端、不读内容；副本就绪后同区域切最终渲染（图片进解码态→图像） |
| 远端目录预览（DOCKER-UI-8 / DOCKER-PREVIEW-ALIGN / DOCKER-UI-12） | 容器/远端目录 `w` 统一走 `render_view_box`（逻辑标题 `{remote}:{full}` + 方框边框，与普通目录预览同源标识「预览」），内容按目录列表样式结构化渲染（`LIST_LEADING_BLANK`、图标、目录尾 `/`、类型着色、可选属性列）；等待期在同一方框内显示 §7 `<spinner> 加载中…`（`animations=false`/`NO_COLOR` 为 `[⋯] 加载中…`），不显示「预览准备中…」；条目快照按 §4.2 防抖由后台线程读取，渲染线程不同步访问远端 |
| 远端预览后台读取与键一致（DOCKER-UI-9 / DOCKER-PREVIEW-ALIGN / DOCKER-UI-12） | 防抖到期后文件/目录预览在后台线程读取远端，UI 线程立即返回并继续响应 `j/k`；同一逻辑 key 在途去重；后台结果仅在 tab 与当前焦点条目 key 一致时应用，过期结果丢弃；目录快照/文件临时副本/viewer fallback 仅在与当前焦点逻辑 key 一致时渲染，否则显示当前逻辑标题的同源等待态（均在 `render_view_box` 方框内：文件显示元数据面板、目录显示加载提示），快速滚动后高亮条目与预览始终一致 |

同步预览类型无 spinner。

## 8. 与其它文档的关系

- `SPEC.md`：MUST / SIMPLIFIED / OUT_OF_SCOPE 分级。
- `NOTES.md`：`z M`、图片策略、上下文隔离、spinner/防抖的设计理由。
- `GUIDE.md`：用户向简述并链接本文，不复制矩阵。
- `ACCEPTANCE.md`：验收引用本文 §3。
- `STATUSLINE-CONTRACT.md`：状态栏左段模式名（`VIEW` / `FRECENCY VIEW`）与布局；本文 §5 的 `N/M` 语义被其引用。
- `AGENTS.md`：修改查看模式代码前先读本文；行为变更须同步矩阵。
- `COMMAND-CONTRACT.md` §10：`:replace` 确认流程的对侧查看区样式与本文查看区同源（标题行 / 行号 gutter / 语法高亮 / 命中叠加），内容由会话内存提供并定位到匹配行；它不是本文 §3 的查看器状态——不接收查看区按键，不改变用户的预览开关，退出后恢复进入前的开关与光标。

## 9. METADATA 态与元数据面板（PVIEW，2026-12-16）

> 防抖/加载等待期间的预览区占位。来源为千问分享链接中用户确认的设计（「需要完整路径，可换行显示，不用写代码」），外部 AI 草稿其余部分非事实源。本态**只做 `stat`，不读文件内容**；不生成预览重活、不新增按键语义。

### 9.1 状态 × 行为矩阵

| 状态 | 输入 | 预览区输出 |
| --- | --- | --- |
| S0（未按 `w`） | 任意 | 不触发本态（§4 门控不变） |
| S1，`w` 首次开启 | 目标已确定、载荷未就绪 | 立即渲染元数据面板（不等 100ms 防抖） |
| S1，导航键改目标、防抖窗口内 | `j/k/gg/G`/鼠标点击 | 元数据面板随目标切换；不生成预览、不闪空白、不跑 worker |
| S1，防抖到期、载荷未就绪 | 计时到期 | 元数据面板继续显示，直到载荷到达回填 |
| S1，载荷就绪 | worker 结果 | 替换元数据面板为真实预览内容；远端/归档临时副本就绪后同样替换（DOCKER-PREVIEW-ALIGN） |
| S2（焦点在预览区） | `Tab` 进入 | 同 S1 占位规则；只有 S2 才响应 `[`/`]`/翻页键（§3.3 不变） |
| `animations=false` / `NO_COLOR` | 任意 | 面板静态渲染；若有 spinner 语义，退化为 `[⋯]` |

### 9.2 布局（三段，顶部锚定向下生长）

```
┌────────────────────────────────────────┐
│  Size        12.4 KB                   │  首行直接字段区（UX-FIX-1218 去
│  Modified    2026-12-14 09:32          │  basename/[FILE] 徽标头）
│  Permissions -rw-r--r--  (644)          │
│  Owner       dlt                       │  Owner：真实属主（Unix uid → 用户名，
│  MIME        text/x-rust               │  查不到回落 uid；不可用平台 `—`）
├────────────────────────────────────────┤
│                                        │  尾部：仅在有执行中任务时显示 ▸ ⠋ 进度
└────────────────────────────────────────┘
```

- **首行**：UX-FIX-1218 起不再显示 basename/`[FILE]`/`[DIR]` 标题行，直接进入字段区。
- **路径区（条件显示）**：仅当预览标题栏（1 行）不足以按显示宽度完整显示路径时才插入：

```
│ /home/dlt/apps/rvifm/src/               │  路径区：完整路径，按 / 折行，≤4 行
│ components/preview/renderer.rs          │
```

  按 `/` 分段贪心填充，超宽才在段内硬断；`/` 留在上一行末尾；续行不缩进；超过 4 行从中间省略；按显示宽度（`unicode-width`，中文/emoji 计 2）计算。标题栏完整显示路径时不再重复路径，避免占位。
- **字段区**：键名 `DarkGray` 左对齐填充，值列垂直对齐；大小 `Cyan`、时间 `Yellow`、可执行权限 `Green`、其它值 `White`；单行截断加 `…`，不换行。目录的大小/MIME 显示 `—`。**Owner**：Unix 由 `uid` 查 `/etc/passwd` 得用户名（查不到回落 uid），不可用平台显示 `—`，不伪造当前用户名。权限复用 `tab::perm_string`（Unix 八进制 / Windows `ro`/`rw`），大小复用 `tab::format_size`。
- **路径唯一（FIX-PDF-FIRST-FRAME）**：标题栏唯一显示路径，元数据渲染区统一不重复全路径（与 `/home/dlt/Downloads/d4s` 参考一致），消除不同文件因标题截断宽度差异导致的路径抖动。
- **尾部（FIX-META-TAIL）**：不再无条件显示 `▸ …` 静态占位；仅当前预览目标存在执行中任务时显示 `▸ ⠋ <具体进度>`（归档索引 `索引中 N% · 成员 M`，其它在途预览 `加载中…`），无任务时不显示该行。行数、图片尺寸、归档条目数等需读文件头的信息不在元数据态探测。
- **分隔线**：`─`（非 `━`），`DarkGray`。

### 9.3 边界

| 情况 | 处理 |
| --- | --- |
| 根目录 `/` | 标题栏放不下时元数据路径区显示 `/` |
| 相对路径 | 展开为绝对路径再显示 |
| 路径含空格 | 正常显示，空格不是断点 |
| Unicode 路径 | 按 `unicode-width` 显示宽度计，不按字符数 |
| 文件不存在 / stat 失败 | 首行字段区显示可读失败提示，不 panic（不再伪造 basename/[—] 头） |
| 无 `stat` 权限 | 同上，不探测内容 |

**不变量**：本态不写任何生成缓存、不调外部工具、不改变 S1/S2 键位矩阵、不新增状态栏模式名。实现细节与测试见 SPEC PVIEW / ACCEPTANCE §208。


## 10. UX-FIX-1218 预览/元数据/二进制/PDF/鼠标补充契约（2026-12-18）

| 状态 × 输入 | 行为 | 实现/回归 |
| --- | --- | --- |
| S1/S2 二进制文件（前 8KB 含 NUL）按 `w`/`:view` | 不自动进入 hex；按普通信息/元数据预览渲染。`w` 关闭后恢复默认行为 | `ux_fix_1218` / 更新 `m39_1_hex_viewer_binary_and_goto` |
| `:binary` / `:hex`（物理文件） | 显式打开 hex 完整视图（16 字节/行，`preview_focus=true`、`view_mode=true`；分页/滚动/`:goto`/搜索关闭沿用；S2 键位与鼠标滚动生效）；目录/无物理目标给可读错误 | 同上 |
| PDF 预览（默认配置） | `[preview] pdf_prefer_image` 缺省 `true`：S1 首次 `w` 即后台栅格化视觉页，无需先 `Tab`；默认视觉优先，保留 `pdf_prefer_image=false` 回退文本优先；渲染线程禁止同步栅格化/解码；翻页键与图片一致；≥64MiB 仅首页护栏不变 | `preview_fix_s1_pdf_visual_dispatches_*` / 配置默认测试 |
| 鼠标滚轮（UX-FIX-1219 起按指针区域优先） | 指针在预览区 → 逐行滚动该预览内容（按行钳制，不移动底层列表光标）；指针在左/右列表 → 滚所在栏光标（不论焦点）；指针不在可滚区域 → 回退焦点区域（预览聚焦滚预览，否则列表焦点栏）；frecency/LiveFind 预览与列表分别判定。详见 §11 | `ux_fix_1219_mouse_wheel_scrolls_pointer_pane_not_focus` / `ux_fix_1219_mouse_wheel_live_find_list_and_preview_by_pointer` / `ux_fix_1218_preview_focus_wheel_scrolls_preview_content` |
| 压缩文件未索引 | 预览区统一显示 §9 METADATA 面板（不再用专用「归档较大/尚无索引」文本替代；仅渲染线程做 O(1) stat，不触发解码） | `perfp_render_cache_miss_never_generates_preview_synchronously` |
| 外部 `pick`/`list --interactive` 预览 | 顶部 1 行路径标题 + 下方圆角方框预览区；图像同源 ImageEngine，文本同源 render_preview；归档/Office/PDF 仅同源 METADATA 面板（不展开大归档、不阻塞光标高亮）；`w` 切换不写状态提示；`[frecency] pick_preview` 默认 `true`，可设 `false` 关闭；TUI frecency 面板 `[preview] frecency_preview` 语义不变 | `ux_fix_1218_picker_*` / `pick_ui_preview_same_source_as_tui` |


## 11. UX-FIX-1219 预览分类、归档预览、Esc 与鼠标滚轮区域（2026-12-19）

| 状态 × 输入 | 行为 | 实现/回归 |
| --- | --- | --- |
| 未知/未匹配类型（非 Image/Office/PDF/Archive/Directory，且 `is_text_like` 为 false，如无扩展 ELF） | TUI 预览仅显示 METADATA 面板，不按文本/hex 显示内容；pick 走同源 metadata；`render_preview` 回退信息面板；已知文本/内容嗅探为文本（如 `Makefile`）保持文本预览；缺文件/null 不 panic | `ux_fix_1219_unknown_extensionless_elf_is_unknown_and_no_auto_hex` / `m454b_viewer_nul_file_shows_info_panel_not_garbage` |
| 默认 `w`/`:view` 未知或二进制文件 | `load_viewer_payload(_at)` 不自动置 `hex`；未知类型走 METADATA；显式 `:binary`/`:hex` 仍打开 hex 完整视图（优先于 Unknown 分流） | `m39_1_hex_viewer_binary_and_goto` / `ux_fix_1219_unknown_extensionless_elf_is_unknown_and_no_auto_hex` |
| 归档文件有索引/可列成员 | 预览只列成员内容（及既有截断尾行），不再在首行重复「归档 <路径>（N 项，只读）」；无索引仍显示 METADATA（UX-FIX-1218） | `m454b_archive_preview_members_and_fallbacks` |
| `/` 搜索已提交后 Normal Esc | 清除 `tab.search`（匹配高亮与计数消失），并与既有 visual/tag/过滤清理一并处理；有搜索时不清预览/不顺手关闭预览；第二次 Esc 执行既有预览关闭 | `ux_fix_1219_esc_clears_committed_search_highlight` |
| 预览内容搜索已提交 query 后 Esc（`:view` S2、frecency 预览焦点、LiveFind 查看区显式搜索） | 先清除 query/高亮并保留预览；下一次 Esc 执行既有返回/关闭；`:grep` 自动命中高亮（主查询）不视为显式预览搜索，仍按 SEARCH-CONTRACT §3.5/§9.1 关闭查看区 | `ux_fix_1219_preview_search_esc_clears_query_before_closing` / `fix19_grep_s2_viewer_close_clears_preview_open` |
| 鼠标滚轮（`:view` 各布局/普通双栏/frecency/LiveFind） | 指针命中预览矩形（含 Single/PreviewBottom/PreviewRight/Dual/zoom 与 frecency zoom）→ 滚预览；指针命中左/右目录内区 → 滚对应 pane 光标；LiveFind/frecency 列表 → 移光标并同步预览；区域外回退焦点区域（预览聚焦优先，否则焦点栏）；坐标几何与渲染同源 | 同上鼠标滚轮回归 |
| 鼠标拖选/点击 | 既有 M126 拖选与左键点击语义不变（预览区点击不切焦点）；右键上下文菜单见下条 | 既有 `m126_*` / `mouse_*` 回归 |
| 右键上下文菜单 | 左/右栏条目均可打开：先聚焦命中栏与条目，再以指针为锚点弹出（越界左/上钳制）；菜单动作源条目取焦点栏；`..` 行、空白区与预览区无菜单 | `rclick_ux_*` |
| 右键菜单 Copy/Move 完成 / 撤销 | Copy/Move 完成后焦点切到目标栏，光标定位并高亮目标条目；`u` 撤销后受影响 tab 的双 pane 立即重读（对侧副本即刻消失，无需重新进入目录） | `rclick_ux_2_*` |

## 12. 文本预览软换行与超大单行性能（FIX-LONG-LINE-PERF-1 / WRAP-1，2026-12-30）

| 维度 | 契约 |
|---|---|
| 软换行 | `[preview] wrap_lines` 默认 `true`：文本预览将超长逻辑行按内容宽度软换行为多个显示行（续行空白 gutter），`j/k/gg/G` 与 `/`+`n/N` 按显示行滚动/搜索，右侧视口外内容可达；`wrap_lines = false` 回到水平窗口模式（匹配时水平移入视口） |
| 性能边界 | `line_match_ranges` 大小写不敏感查询只 lowercasing 一次并单次 `match_indices` 扫描；预览 occurrence 与语法高亮仅覆盖可见行/可见字符窗口，不因超大单行（如压缩 HTML/JS）整行 lowercasing 或 syntect 卡死 UI |
| 导航计数 | 软换行模式下状态栏 `N/M` 与 `当前匹配/总匹配` 以显示行为单位，逻辑行号仍显示在各首段 gutter |

## 13. 反显行匹配片段绝对样式覆盖（FIX-SEARCH-OVERLAY-1，2026-12-30）

- 目录列表、`o`/frecency、`O`/`:find`/`:grep` 结果列表的选中行/Visual 行保持整行反显（光标行一眼可辨），但匹配片段使用 `query_match_style(is_current)` 的**绝对样式**（明确 fg/bg + `remove_modifier(REVERSED)`）：Search 黄底黑字、CurSearch 橙底黑字+BOLD+UNDERLINED，不被行级反显翻成黑底橙字；行级反显前置到 `ListItem` 样式（`highlight_style` 置空），保证 span 覆盖生效。

## 14. 右栏当前匹配与长路径裁剪保命中（FIX-RIGHT-CURMATCH-1 / FIX-PATH-MATCH-FIT-1，2026-12-30）

- 右栏目录列表当前匹配使用与左栏同源的 `query_match_style(is_current)`（CurSearch 橙底黑字+BOLD+UNDERLINED），其它匹配用 Search 黄底黑字。
- `o`/frecency 与 `O`/`:find` 的长路径按显示预算截断时须保证查询命中片段完整可见（行首 `...`、smart-case 同 `match_range`），无命中回退 `clip_name`。

## 15. 视口语法状态预热（FIX-SYNTAX-WARMUP-1，2026-12-30）

## 16. MSGLOG 操作日志视图（2027-01-01）

`:messages` 打开的只读操作日志视图**完全复用** `w` 文本预览的 `render_text_viewer_lines` 与 `PreviewNav`：标题仅「操作日志」，显示行号 gutter 与日志专用语法高亮（时间/级别/关键字），搜索命中复用 Search/CurSearch；j/k 滚动、`gg`/`G`、`/` 搜索高亮、`n/N` 跳转、`v` 选区、`y`/`yy` 复制、鼠标滚轮与拖选复制；短内容按 `j` 仅移动当前行、内容不整体上移（共享粘性视口，见 MSGLOG-UX-1）。数据来自进程内 `AppState.messages`（最近 100 条，不落盘），状态栏中段无自定义操作提示、模式名沿用全局映射 `MESSAGES`（见 STATUSLINE-CONTRACT §3），不参与目录操作与撤销栈。

- 文本查看器滚动后视口首行非第 1 行时，须用视口前最多 2000 行推进 syntect 跨行状态（HTML `<script>` → 内嵌 JS 等），再渲染可见行，保证滚动后语法高亮不消失；缓存全文缺失时回退 `ViewportText` 有限读取；超大单行仍仅高亮可见窗口（上限 4096 字符）。

- **FIX-SYNTAX-WARMUP-2（2026-12-30 流畅性优先）**：语法预热按视口前最近行收集，单行 ≤4096 字符、累计 ≤16384 字符；视口语法着色结果按帧缓存，未变化时零重算。若跨行语法块起点距视口超过预热预算，跨行状态可能不完备，以保证大文件/压缩长行滚动流畅。
- **FIX-SYNTAX-STATE-CACHE-1（2026-12-30）**：视口前语法状态以 `(path, dark, base_phys)` 增量缓存（`SyntaxState` 可克隆导出/恢复），`j`/`k` 滚动只推进新增行且累计 ≤8192 字符、单行 ≤4096 字符；状态栏无查询时不克隆软换行显示行集合。超长单行不再造成每帧预热，仅首帧语法集冷加载与跨物理行边界有一次性成本。
- **TOML-HL-1（2026-12-31）**：`.toml` 文本预览走内嵌 TOML `.sublime-syntax` 语法高亮（注释 / 表头 / 键 / 赋值 / 字符串 / 数字 / 布尔 / 数组与内联表标点），与 TUI 查看器、`o` 对侧预览、独立 `pick` 预览同源；不改变任何状态 × 按键矩阵，未知扩展名与解析失败仍降级纯文本；真实终端人工实测通过。
