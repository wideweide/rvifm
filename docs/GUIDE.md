# rvifm 用户手册

> **定位**：本手册面向初次使用者，按主题分节、每节给最小示例。TUI 内的
> 速查请按 `:help`（帮助页随版本内嵌）；配置细节与项目背景见
> [README](../README.md)。英文版见 [GUIDE.en.md](GUIDE.en.md)（派生视图，中文为唯一事实源）。rvifm 参考 vifm 的交互范式，非 fork、非行为级兼容。

## 1. 安装与启动

> 推荐从 GitHub Release 归档安装（v1.8.0，含 `rvifm` 与 SHA256SUMS）；
> crates.io 版本滞后（`cargo install rvifm` 对应 crates.io 1.6.0）。官方只提供 `rvifm` 一个可执行文件；
> 需要 `rv` 短别名时按应用内 `:help` 的「短别名（可选）」本地创建。

```bash
cargo install rvifm          # crates.io 1.6.0；只安装 rvifm
rvifm                        # 启动
rvifm --help                 # 命令行帮助
```

- 首次启动零配置可用：默认主题 `gruvbox-dark`（39 套内置 + 捆绑 `snowwhite`
  浅色主题可选，见 §11）。
- 建议终端：支持 Nerd Font 的终端可显示文件图标；不支持的终端自动降级为
  纯文本，功能不受影响。
- 退出会话（tabs/位置）默认自动保存并在下次启动恢复（`[ui] session_restore`）。
- Android/Termux（aarch64）：下载 `rvifm-<版本>-android-aarch64.tar.gz` 解压即可直接运行（API 24+ PIE，兼容 Android 10+ linker64）；v1.7.0 及更早 `linux-aarch64-musl` 归档报 `unexpected e_type: 2` 时可用 `qemu-aarch64` wrapper（示例见 README「平台支持」）并设置 `RVIFM_IMAGE_PROTOCOL_QUERY=0` 避免首次按键被图片协议探测吞掉。

## 2. 快速上手（5 分钟）

> 安装提示：GitHub Release 与 crates.io 均为 1.8.0，可任选归档或 `cargo install rvifm`。

> **新手推荐**：直接输入 `:tutor` 进入向导模式——**14 个模块 154 项，覆盖 65/69 条命令（94.2%）**（核心导航/文件操作/搜索/选择批量/marks/标签历史/视图排序/
> 归档/运维/命令行/剪贴板 git/远端）。面板显示期间练习键照常可用（透明放行）：
> **Ctrl+Y**=掌握、**Ctrl+N**=未掌握（错题本下次优先复习）、**Ctrl+Q**=退出。
> 进度保存在本地（按稳定 ID，忽略版本变更中移除/改名的条目）；首次打开且未读取到
> 任何配置时自动进入向导。模块列表是全宽欢迎对话框（高度 80%，极小终端全屏），
> 底部学习进度区按内容自适应高度：境界徽章条 + 信息行 + 快捷键行。
> `:tutor reset <模块>` 重置；
> 有记录模块只复习错题且保持原编号，模块完成按 `Enter` 回列表。
> 练习使用临时沙箱 `left/`、`right/` 目录（进入向导自动定位），操作真实生效但不写 frecency；
> 前三条会三遍提醒「真实操作、务必小心」。
> 模块首项为「向导模式用法」（先学使用方法）。学习进度区显示 11 段带背景色的
> 修仙境界徽章条（入门 → 炼气 → 筑基 → 金丹 → 元婴 → 化神 → 炼虚 → 合体 →
> 大乘 → 渡劫 → 真仙）与初期/中期/后期/圆满小阶段；已达成显示主题色背景、
> 当前境界呼吸并扫光、未达成灰色。筑基需完成 `core_nav`，
> 真仙需全部掌握且零错题。它既是交互教程也是发布前自验清单。

### 2.1 浏览

```
j / k      光标下移/上移（首尾环绕）
l / Enter  进入目录或可浏览归档；Office/ODF/普通文件走系统默认程序打开
h          返回上级目录
gg / G     跳到顶部 / 末项
Ctrl-d / Ctrl-u   半页下翻 / 上翻
Tab        切换左右 pane 焦点（双栏均可导航与执行普通模式操作）
```

状态栏/面包屑中 HOME 下的路径缩写为 `~/…`（导航仍用绝对路径）；标签栏可鼠标
点击切换，分隔线由 `[ui] pane_separator` 控制（默认不显示）。`h` 返回父目录后
再 `l` 重返会还原该目录此前的光标位置。

### 2.2 第一次文件操作与撤销

```
yy         复制选中条目到 yank 缓冲区
p          粘贴（复制）到当前目录        P   粘贴（移动）
dd         删除（进应用内暂存，可恢复）  DD  永久删除（强提示，不可恢复）
u          撤销上一次操作（逆序、跨 tab）
cw         批量重命名（$EDITOR 编辑名单）
```

最小闭环示例：`j` 移到文件 → `yy` → `p` → 出现副本 → `u` → 副本消失。
删除同样 `u` 可逆（暂存恢复）；`DD` 与明确提示的不可逆操作除外。

### 2.3 归档（浏览与创建）

```
l / Enter  在可浏览归档上按 l 直接进入只读 VFS
h          在归档根返回归档所在物理目录
:archive zip backup    把焦点 pane 的标记集合（无标记 = 光标条目）打包为 backup.zip，产物落在对侧 pane
:archive                无参打开交互对话框（格式/校验文件可选）
```

**进入 VFS 的归档格式**（只读虚拟目录）：`.zip` `.tar` `.tar.gz` `.tgz` `.tar.xz` `.tar.bz2` `.tar.zst` `.7z` `.rar` `.iso` `.deb` `.AppImage`（类型 2；类型 1 已废弃给可读不支持提示）。

**走系统 opener 的文档格式**（不进入 VFS）：Office `.docx/.xlsx/.pptx/.doc/.xls/.ppt`、ODF `.odt/.ods/.odp`；`l`/`Enter` 交给系统默认程序（xdg-open/gio open/open/start）。

创建支持 zip / tar / tar.gz / **7z**（内建）与 rar / cab / lzh / tar.xz / tar.bz2 /
tar.zst（外部 CLI 降级，需 PATH 有对应工具）；完成后生成校验文件
（默认 md5，可 sha256/none）。`:archive 名.zip checksum=sha256` 可省格式名参，
从扩展名推断。

`:extract`（无参）取焦点 pane 光标下的归档，解压到**对侧 pane**，也可 `left`/`right`/`当前`/`对侧`/路径指定；
归档虚拟目录内 `yy` 标记成员后到物理目录 `p`/`P` 按成员解压，均可用 `u` 撤销。解压落盘（含后台
`:extract` 与 yyp）恢复成员 mtime 与 Unix 权限/可执行位（目录也恢复；格式未存则跳过，不伪造）。
归档 VFS 列表显示各格式已有日期/权限（zip DOS 1980-01-01 哨兵或零时间视为无时间显示 `-`；7z/rar/
iso 等按已有元数据，不伪造）。压缩文件尚未生成索引时预览显示 METADATA 元数据；有索引/成员后归档预览
只列成员内容（截断尾行保留），不再在内容首行重复「归档 <路径>（N 项，只读）」标题。

### 2.4 frecency 跳转（高频目录/文件）

```
o          打开 frecency 搜索区（目录/文件合并，按使用频率排序）
M          在 frecency 面板的 Normal 态切换 Frecency / Recent 排序（Recent 按最后访问时间倒序；
           搜索输入态 M 仍是输入字符；切换后光标尽量保持在同一路径）
O          实时递归查找：后台流式扫描当前目录全部子文件，输入即时过滤（见下）
:j / :J    同一搜索区；分别只显示目录 / 文件
:recent    以 Recent 排序模式打开同一 `o` 面板（按最后访问时间倒序）
dd / u     删除/恢复 frecency 面板记录（非文件）；目录/搜索中的 dd/DD/删除也同步清理 frecency 记录，u 恢复
yf/yn/yc/yC 复制光标结果的路径/名称/文件对象/文件内容（不跳转）
gi         查找光标目录/文件所在 git 仓库并启动交互 git TUI（新窗口优先）
e          新窗口优先打开 $EDITOR 编辑当前结果文件（不关闭 o 面板；失败回退当前 pane）
s          新窗口优先在当前结果目录启动 shell（文件取父目录、目录取自身）
'{字符}    marks 跳转（先 m{字符} 标记；多字符 keyword 搜索高优先级匹配）
```

使用越多的目录/文件排名越靠前；frecency 默认布局为**搜索/列表在焦点栏、预览在对侧**（M52）：
输入筛选词后命中路径高亮，对侧预览当前候选；`l/Enter` 跳转，鼠标单击未聚焦行仅高亮、再次单击已聚焦行（含双击）跳转。
`v`/`t`/`J`/`K` 多选后，Normal 态按 `Esc` 先清空 Visual 选区与 tags（留在面板），再按 `Esc` 关闭面板；
关闭或重新打开 `o` 面板均清零多选标记，不跨会话残留（SA1-FOLLOWUP-1）。
显式设置 `[preview] fixed_side = true` 可改为「搜索/列表固定左栏、预览固定右栏」（仅新打开的会话生效）；
默认 `false` 时焦点与列表同栏、预览在对侧。NORMAL 态 `dd` 删除记录、`u` 恢复、`yf/yn/yc/yC` 复制、`gi` 打开 git TUI；
SEARCH 态标题改用焦点边框色 + 加粗，底部为**带边框输入框 + 可见光标**；NORMAL 态为纯提示行，
列表始终无边框。SEARCH 态 `j/k` 是输入字符，移动请用 `↑↓`/`Ctrl+J/K`；`Esc` 返回 NORMAL
但保留过滤（`Ctrl+U` 才清空）。快速切换时预览可配置防抖（默认 100ms，`[ui] preview_debounce_ms`），不生成中间态；M83 起文本不再两段式——始终视口渲染 + 始终语法高亮，`/` 查询以黄底叠加而不关闭高亮，查看器 `G` 跳到末屏。
数据持久化在 frecency 存储（redb），跨会话累积。

**终端 frecency 选择器（`rvifm pick` / `rvifm list --interactive` / `rvifm cmd`，FRE-PICK-UI / UX-FIX-1218）**：
选择器默认按 `[frecency] pick_preview = true` 显示右侧同源预览（顶部路径标题 + 圆角预览框；图像用
ImageEngine，归档/Office/PDF 显示元数据而不阻塞高亮，`w` 切换不写状态提示；设 false 可恢复默认关闭）；
候选与 TUI `o` 共用 `filter_jump`/`grade_for_multi` 分级（keyword 优先、多词最后词决定最后路径段档位，
乱序降档），`list --query` 同源；分数统一显示 4 位小数。
`o`/`ji`/Ctrl-T 经 shell 函数调用时也进入这个选择器。界面为居中弹窗（宽 90%、高 80%，
小终端钳制，圆角外边框；使用固定区域视口叠加、不切备用屏，边框之外保留调用方终端原有内容，
退出时只清理弹窗区域；tmux/byobu 下同样尽量保留底层）。内部自上而下为标题/搜索输入行、候选列表
（图标 + 全路径 + 与目录列表同源类型着色 + 右对齐 score + 查询命中黄色高亮）与底部三段式状态栏
（`FRECENCY SEARCH`/`FRECENCY NORMAL`/`FRECENCY VISUAL` + 中段提示/Visual 计数 + 右段 `N/M`）；
按 `w` 在主体宽 ≥60 列时于右侧打开与 TUI 同源的预览窗格（窄终端隐藏），预览路径标题与左侧标题同一行，
预览圆角方框从下一行开始。模式与键位尽量对齐 TUI `o` 面板：默认 SEARCH，
可打印字符输入（`j/k` 也是输入）、`Backspace`、`Ctrl-U` 清空、`Ctrl-J/K` 与 `↑/↓` 移动、
`Enter` 选中、`Esc` 回 NORMAL 并保留过滤；NORMAL 下 `j/k`、`gg/G`、`Enter/l` 选中、`/`
回 SEARCH、`c` 清空、`w` 开关预览、`v` 进 VISUAL、`yf/yn/yc/yC` 复制路径/名称/文件对象/
文件内容，其余可打印字符忽略并提示；VISUAL 下移动扩展选区、`t` 提交内存标记、`y` 复制选区、
`v/Esc` 退出；`Ctrl-C` 任意模式立即取消，NORMAL `Esc` 取消退出码 1。选择器仍为**纯只读**：
`dd`/`r`/`u` 只给只读提示、不写 redb，`e`/`gi` 仅提示不支持，不挂起弹窗或启动外部编辑器/git。

预览采用后台 worker + generation（M60）：快速 `j/k` 的中间目标不会渲染，文本读取/图片解码/
归档列目录均在后台完成；加载期间显示盲文 spinner（`[ui] animations = false` 或 `NO_COLOR` 时为静态 `[⋯]`），
停下后加载最终目标；获焦预览沿用目录栏焦点边框样式（M80/M81，不再叠加蓝色第二层框）。
超过 `[preview] virtual_text_threshold`（默认 1MiB）的本地文本改用 mmap 视口读取（M61），
只渲染可见行、聚焦不再全量加载；远端大文件仅元数据。图片在后台用 SIMD 预缩放并缓存已编码
协议（M62）。目录树预览按 mtime 缓存，JSON/Markdown 有轻量结构化预览（M63）。
启用 `pdf-rust` feature 时 PDF 视觉路径使用纯 Rust 栅格化（文本提取仍先行）。

预览触发与归档分流（PERF-PREVIEW）：开启预览（`w` / `:view`）后，滚动停止 **100ms** 才生成预览
（`[ui] preview_debounce_ms` 默认值），期间的中间目标不生成；`j/k` 换目标会置取消标志，
后台 worker 在检查点自行退出，不会强杀线程、也不堆积在滚动路径上。
流式压缩归档（`.tar.gz` / `.tgz` / `.tar.xz` / `.tar.zst` / `.tar.bz2` / `.deb`）**有索引**时
在后台直接读取 `.idx` / `.bz2list` 的成员列表（不解码原始归档，`.deb` 也不会解内嵌 `data.tar`）；
**无索引**时只显示大小/日期/类型等元数据，不解码压缩流。
光标在同一可索引归档上停留 **1.5 秒**会自动在后台建立索引（不阻塞滚动，进度仍显示在状态栏），
之后预览自动显示成员列表；已失败的文件不会反复重扫，需显式 `:archive-index retry`。
按 `l` / `Enter` 立即进入归档浏览，无需等待停留触发。
预览的**就绪判定只查缓存**——`j/k` 滚动落到 PDF、Office、归档或图片上时不会在 UI 线程同步
渲染/解析/调用外部工具（PP-8）；PDF 视觉页的实际栅格化仅在焦点进入预览区（`Tab`）后按页生成。
按 `w` 首次开启会**立即**进入查看器；防抖/加载等待期间预览区显示**元数据面板**（只做 `stat`、
不读文件内容；不再重复首行 basename/徽标，路径行仅在预览标题栏放不下完整路径时显示，Owner 显示实际
属主用户名/uid：Unix 查 `/etc/passwd`，其它平台不可用显示 `—`；未索引压缩文件也显示同一面板），
就绪后自动替换为真实预览内容。宽屏双栏且开启 `[ui] attrs_column` 时，左右两栏（含非焦点栏与归档 VFS）
均显示大小/日期列。PDF 默认 `[preview] pdf_prefer_image = true` 优先视觉页，仍按后台 worker 延时加载，
无需先 `Tab`。
进入归档虚拟目录后**不支持 `w` 预览成员**（避免嵌套解压），按 `Enter` 提取成员或用 `l`/`Enter` 进入子目录；
物理目录中的归档文件本身仍可用 `w` 查看成员列表。
frecency 面板内 `Tab` **固定进/出预览**（与 `[preview] fixed_side` 无关，M59-8）；
`Shift+Tab` 才切换左右栏。frecency SEARCH 态 `j/k` 仍是输入字符，进入预览后 `j/k` 滚动。

`O` 实时递归查找（M55 + SEARCH-1..5 + SEARCH-UX）：Normal 模式在本地目录按 `O` 进入查找面板。
后台线程复用 `:find` 的 ignore 遍历（gitignore/.ignore、隐藏文件按 `show_hidden`），深度 20 / 条目 5 万护栏。
面板占焦点栏（半屏），标签栏、状态栏与对侧目录保持可见；标题行与 frecency 搜索区同款。

SEARCH 状态机（`docs/SEARCH-CONTRACT.md`）：

| 状态 | 进入方式 | 退出方式 | 特征 |
|---|---|---|---|
| **S1 输入态** | `O` 键 | Enter 跳转高亮项并退出回 S0 / Esc 回 S2（保留 query）/ `Ctrl-C` 回 S0 | 顶部输入行 `/`+query+光标；`↑↓`/`Ctrl+J/K` 导航；无匹配时 Enter 无效 |
| **S2 Normal** | S1 Esc / `:grep pattern` / `:find pattern` | Esc/Ctrl-C 回 S0 | 单行标题 `Grep/Find - NORMAL - [...]`；`:grep` 默认开对侧预览，`:find` 默认不开（`w` 开启后分屏） |
| **S2' 查看区焦点** | S2 `w` 开启预览后按 `Tab`（`:grep` 预览默认已开，直接 `Tab`） | Tab 回 S2 | 查看区可滚动/搜索 |
| **S3 Visual** | S2 按 `v` | v/Esc 回 S2 | j/k 隐式扩展/收缩选区 |
| **S3' 查看区焦点** | S3 Tab | Tab 回 S3 | 查看区可滚动/搜索 |

S2/S3 键位（SEARCH-3/4）：`j/k/gg/G` 导航、`v` 进 Visual、`t` 标记/取消标记条目、
`J/K` 连续选中、`yy` 复制（Visual 范围 → t 标记集 → 当前条目；OSC52 优先）、
`/` 回 S1 保留 query、`w` 开启/关闭对侧预览（`:find` 默认未开启）、`Tab` 切查看区（**预览须已开启**；查看区复用预览键位：`j/k/gg/G`、`/` 搜索、`n/N`、`yy`、`z M`、`zz`）、`l/Enter` 定位（文件→父目录、目录→cd）、
`e` 编辑当前结果文件、`gi` 基于当前文件/文件夹向上查找 git 仓库并启动 git TUI、`s` 在当前结果目录启动 shell（三者均 tmux/screen 新窗口优先，标题先行，无复用器时回退当前 pane）；`R` 进入交互式 `:replace`（默认键，keymap 可改绑；`:grep` 结果内复用 grep pattern）、`u` 撤销，`Esc`/`Ctrl-C` 退出回 S0；后台搜索中仍可 `gt`/`gT`/`Ngt` 或鼠标点击标签栏切走（切走即停止后台搜索并退出搜索视图）。`:grep` 结果只读（`dd`/`D`/`d` 提示只读、不删除）；`:find`/`O` 结果可 `dd`/`D`/`d` 删除命中文件（进撤销栈；批量删除仅 `:find`/`O`）。
左键单击未聚焦结果行仅高亮并让预览跟随；再次单击已聚焦行（含双击第二击）执行定位并退出搜索视图回 S0；点击对侧栏/预览区无操作，面板内不触发拖选与右键菜单。
`:` 在 S2/S3 不进入命令模式（状态栏提示已忽略，需要时先 `Esc` 退出再敲）。

`:grep pattern` 在后台工作线程执行（不阻塞 UI，结果流式进入 LiveFind S2；退出/切换可协作停止；
保持正则/范围/单文件 16MiB 上限/跳过二进制/截断与状态栏提示），条目格式 `path:line: content`；
后台同步扫描（非流式），条目上限 1 万。查看区自动定位到命中行并以 pattern 高亮。

### 2.5 修仙境界（学习进度）

向导模式按掌握进度逐级晋升，共十一重境界，每境分初期/中期/后期/圆满四个小阶段
（小阶段仅对炼气～大乘按当前区间四分位计算）。

> **当前 TUI 徽章条只显示境界名，符号列仅供文档参考**；进度阈值与符号以 tutor 代码
> 实际值为准。本表如与代码不一致，以代码为准并同步本表。

| 境界 | 文档图标 | TUI 符号 | 掌握进度 | 解锁条件 | 境界描述 |
|---|---|---|---|---|---|
| 入门 | 🌱 | `○` | ≥0% | — | 初识键位，能走能看；尚未掌握任何功能点时停在此境 |
| 炼气 | ⚗ | `⊙` | ≥1% | 掌握首项即入（整数百分比为 0 时也提升） | 气息初凝，导航成形 |
| 筑基 | ▤ | `▤` | ≥5% 且 `core_nav` 全掌握 | **完成 `core_nav`**（即使百分比更低也提升） | 道基已立，文件操作不慌 |
| 金丹 | ● | `●` | ≥15% | — | 凝丹成核，撤销/批量顺手 |
| 元婴 | ◉ | `◉` | ≥30% | — | 蜕凡出窍，搜索/归档/预览皆通 |
| 化神 | ✧ | `✧` | ≥45% | — | 神识外放，frecency 随心 |
| 炼虚 | ◇ | `◇` | ≥60% | — | 虚空炼道，远端/SFTP 如履平地 |
| 合体 | ◆ | `◆` | ≥75% | — | 道法合一，git/运维命令贯通 |
| 大乘 | ✦ | `✦` | ≥90% | — | 大乘将成，全部模块涉猎 |
| 渡劫 | ⚡ | `↯` | 100% 且有错题 | 全部掌握但存在未掌握记录 | 天劫加身，高风险操作不惧 |
| 真仙 | ★ | `★` | 100% 且零错题 | **全部掌握且零错题** | 功德圆满，出师 |

#### 境界视觉说明（颜色递进）

低阶冷灰 → 中阶暖金 → 高阶紫蓝 → 渡劫赤红 → 真仙亮金；颜色本身讲了一个
"从凡到仙"的故事。下表 TUI 列是与代码一致的主题 token 映射链。

| 境界 | 文档主色 | 色值 | TUI 主题 token |
|---|---|---|---|
| 入门 | 灰绿 | `#7A9E7E` | `text.muted` |
| 炼气 | 青灰 | `#6E8B9E` | `accent.deep` |
| 筑基 | 土棕 | `#A0846C` | `accent.tertiary` |
| 金丹 | 金色 | `#D4A017` | `accent.primary` |
| 元婴 | 琥珀 | `#E07B39` | `success` |
| 化神 | 紫色 | `#9B59B6` | `blue_dim` / `info` |
| 炼虚 | 蓝紫 | `#7B68C4` | `accent.secondary` |
| 合体 | 深蓝 | `#4A6FA5` | `orange_dim` / `warning` |
| 大乘 | 银白 | `#C0C0C0` | `yellow` / `warning` |
| 渡劫 | 赤红 | `#C0392B` | `error` |
| 真仙 | 亮金 | `#F1C40F` | `accent.gold` / `accent.bright` |

> 十六进制色值**仅供文档示意**，TUI 实际使用主题 token，不硬编码 RGB；
> 切换 gruvbox / dracula / snowwhite 时境界颜色自动跟随。`accent.gold` /
> `accent.bright` 为主题可选自定义 token，缺失时按上表回退链落到标准 token。

#### 信息行升级符号

信息行在境界名前显示一枚升级符号（muted 前景、无背景）；**徽章条内不渲染符号**：

| 入门 | 炼气 | 筑基 | 金丹 | 元婴 | 化神 | 炼虚 | 合体 | 大乘 | 渡劫 | 真仙 |
|---|---|---|---|---|---|---|---|---|---|---|
| `∘` | `◌` | `▦` | `◉` | `◎` | `✦` | `⟡` | `⬥`（fallback `◆`） | `✶` | `ϟ` | `✵` |

极窄终端（< 40 列）省略符号，信息行只留境界名；符号仅是文字装饰，不影响境界判定。
徽章条、对比前景色、换行/降级、`[tutor] animation` 开关、右侧三行提示与弹窗不透明的
完整规则见文末「TUTOR-BADGE 进度区视觉」节。

## 3. 浏览

- 双栏模型：左右是能力一致的独立目录列表，快捷键与目录/文件命令作用于焦点 pane；
  `Tab` 切换焦点，`w` 在右 pane 的列表/预览间切换（`:view` 同义）。
  `w` 开启的预览渲染在**对侧栏**（焦点左→右、焦点右→左；M52 起恢复对侧语义）；左栏/焦点栏保持目录列表。
  `w` 开启后焦点留在原栏，`j/k` 移动光标时**对侧**预览自动跟随（焦点左→右预览、焦点右→左预览）；按 `Tab` 进入预览窗格（`j/k` 滚动、`/` 搜索、`:N` 跳到第 N 行），再按 `Tab` 返回；按 `Esc` 同样关闭预览（焦点留列表）。`:view` 始终对侧预览，不受 `[preview] fixed_side` 影响（该开关只作用于 frecency）。
  文本预览默认软换行（`[preview] wrap_lines = true`）：超长单行按内容宽度折行，续行以空白 gutter 呈现，`j/k/gg/G` 与 `/`+`n/N` 按显示行滚动/搜索；`wrap_lines = false` 回到水平窗口模式。
  两栏均显示 `..`（根目录隐藏）；`h`/左方向键返回父目录，`l`/Enter 进入。普通模式快捷键和命令作用于焦点 pane，行为受当前路径类型能力约束。
  `:thumbs` 缩略图网格：预览区渲染当前目录全部图片小图（仅本地目录），路径顺序使用 S1 焦点栏当前排序/过滤后的图片序列；无单元格边框；紧凑单元格 14×10（上方 9 行缩略图区域、下方 1 行文件名），缩略图 512px 解码并在格内等比放大填充，文件名按格宽截断；焦点仅在文件名下部高亮（使用主题焦点色 `focused_border` 加粗+下划线，不反显、不画外侧阴影/边框），标题显示当前焦点序号 `i/N`；缺失缩略图异步加载，格内显示盲文 spinner + `加载中…` 过渡（`animations=false`/`NO_COLOR` 为静态 `[⋯] 加载中…`）；`j/k/h/l` 与方向键移动焦点格并循环遍历（`h/l` 左右、`j/k` 上下；首尾/首末行环绕；中段瞬时消息显示 `缩略图 i/N`，badge 仍为 `NORMAL`），网格按键归属网格本身、独立于列表/对侧焦点，不触发目录导航；焦点行超出可视区域时自动向下/向上滚动保持可见；已加载缩略图使用协议缓存（切回应用/焦点移动不再重编码全部缩略图）；`Enter` 打开选中图进入普通预览并**保持预览区焦点（S2）**、同步列表光标，再次 `Enter` 可回到网格并定位当前图；`Esc` 或再执行 `:thumbs` 退出网格回 S1，`w` 关闭预览回列表；退出/关闭时清除网格状态，之后再次 `w` 显示当前文件预览而不是旧网格。
  `:`（命令作用于焦点 pane）、`gt`/`gT`/`{N}gt`（切标签）、`gg`（跳顶部）与左栏一致；`o`、Visual/tag、`yy`/`p`/`P` 也可在右栏焦点下使用。
- `/` 搜索**作用于焦点 pane**：实时跳转到第一个匹配、匹配子串高亮、
  状态栏计数 `i/N`；`n`/`N` 下一个/上一个；已提交搜索后按 `Esc` 清除匹配高亮/计数
  （与 visual/tag/过滤清理一并生效，不残留高亮）。
- `={glob}` 过滤（如 `=*.txt`）作用于焦点 pane，过滤状态显示在该栏顶部路径行（状态栏不再显示），Esc 清除（类型过滤与 `=` 一并清除，回到全部；清除后按条目名重定位当前高亮条目并保持视口相对位置，不丢高亮）；路径行顺序为 `路径 (分支)  [filter: pattern]`，无分支时省略 `(分支)`。
- `f/F {字符}` 按文件名首字符快速定位（`;` 同向重复、`,` 反向）。
- `z` 系列（Normal 模式，两键序列；vifm 语义，非 Vim 折叠）：
  - `za` 切换隐藏文件显示、`zo` 显示隐藏文件、`zm` 隐藏隐藏文件（与 `show_hidden` 同源，状态栏提示 `hidden: on/off`）；切换后目录立即应用，光标保持原文件/最近邻居。`zM` 临时重置全部过滤器、`zO` 恢复同样立即应用。
  - `zR` 临时重置所有过滤器为全部可见（保存快照）、`zM` 恢复快照（无快照给提示）、`zO` 清空焦点栏永久过滤器（不动隐藏开关）。快照仅会话内有效，退出不保留。
  - `zd` 切换「仅显示目录」、`zf` 切换「仅显示文件」（互斥 toggle，再按当前激活键回到全部）；与 `=` 过滤叠加（先类型后模式），每 pane 独立；状态在状态栏左段模式名旁显示（`◀ NORMAL · 仅目录`）。
  - `zt` / `zz` / `zb` 将光标文件置于视口顶部 / 中央 / 底部，**光标索引不变**，受 `[ui] scrolloff`（默认 0）影响；条目不足一屏时无视觉变化。
  - `zl` 在**单栏 / 双栏**之间切换当前布局（`[ui] layout` 在 `single` / `dual` 间切换），立即生效并写回 `config.toml` 的 `[ui] layout`，下次启动保持；状态栏提示 `layout: single` / `layout: dual`。默认窄屏为双栏且只显示文件名（窄屏紧凑模式），单栏作为可选项保留。
  - 不内置 `[z` / `]z` / `zj` / `zk`（兄弟目录跳转）；如需可在 `config.toml` 自定义（仅示例语法，需对应 Action 支持）：
    ```toml
    [normal]
    append_keymap = [
      { on = ["[", "z"], run = "cursor_up" },   # 示例语法；非内置语义
      { on = ["]", "z"], run = "cursor_down" },
    ]
    ```
- `..` 行在列表顶部（`l`/`Enter` 返回上级；根目录隐藏）。
- **列表条目颜色**：按文件类型着色——目录青、可执行绿、链接紫、归档红、
  图片亮蓝、视频黄、代码蓝。颜色来源是主题命名样式（`ft_dir` / `ft_exec` /
  `ft_link` 等），主题未定义时回落上述固定色；切换主题时颜色跟随主题（预期
  行为）。若你的自定义主题定义了 `ft_exec` 且非绿色，可执行文件会跟随主题；
  光标行（反显行）按设计统一为选中背景、不叠加类型色。`o` frecency 面板、`O`/`:find`
  结果与外部 frecency 选择器的路径名称使用同一套类型色；查询命中仍为黄底黑字，
  未命中片段保留类型色。
- 鼠标：单击切换焦点至点击 pane 并聚焦条目（左右一致）、已聚焦行再击打开、
  双击直接打开、右键上下文菜单（左右栏条目均可，菜单在指针位置）；滚轮按指针所在区域滚动——指针在左/右目录栏时每格精确移动该栏光标一行
  （不论焦点），在预览区时滚动预览内容（按行钳制），不在可滚区域时回退焦点区域（预览聚焦滚预览，否则焦点栏列表）；
  LiveFind（`O`/`:find`/`:grep`）与 frecency 面板同样区分列表区与预览区。

## 4. 文件操作

| 键 | 作用 | 可逆 |
|---|---|---|
| `yy` / `Nyy` | 复制到 yank 缓冲区（可视选择/标记优先） | — |
| `p` / `P` | 粘贴复制 / 粘贴移动 | `u` |
| `dd` | 删除（应用内暂存） | `u` 或 `:trash` 恢复 |
| `DD` | 永久删除（强提示） | 否 |
| `cw` | 批量重命名（$EDITOR） | `u`（整批） |
| `:rename s/旧/新/[i]`、`prefix=`/`suffix=`/`seq=` | 结构化批量重命名（结果视图 `y` 应用） | `u`（逐项） |
| `:replace /模式/替换/` | 对当前列表的文件做正则**内容**替换（`:rename` 改文件名，`:replace` 改文件内容）；逐一 `y/n/l/a/q/u` 确认（`u` 撤回最近一处，`a` 二次确认批量），流程内 `u` 撤回上一处 | `u`（整个会话一次） |
| `:copy` / `:move <目录>` | 复制/移动 | `u` |
| `:link <dest>` | 创建符号链接（dest 为目录时批量建链） | `u` |
| `:mkdir` / `:touch` / `:mk` | 创建目录/文件；`:mk` 创建并进入 | `u` |
| `y`/`yn`/`yf`/`yc` | 复制条目名/名称/全路径/**文件对象**（`text/uri-list`，OSC52 优先） | — |
| `yC` | 复制**文件内容**（目录复制条目清单；非 UTF-8 或读取失败给提示） | — |

同名目标默认报错不覆盖；删除默认走可恢复路径（暂存区，`:trash` 菜单可
浏览恢复）。

## 5. 选择与批量

```
v          可视选择（整行/目录；j/k 扩展选区，Esc 退出）
t          标记/取消当前条目；visual 内 t=提交/翻转选区到标记并退出；J/K 标记并移动（3K 标 4 项）
:select {glob} / :unselect   按 pattern 批量标记/取消
:tag copy|move|delete <目录>  对标记集合批量操作（复制/移动后台执行，:jobs 可见；完成后清空焦点 pane 标记）
```

## 6. 搜索与过滤

```
/{词}      焦点 pane 内搜索（incsearch + 高亮 + i/N）
n / N      下一个 / 上一个匹配
={glob}    过滤（作用于焦点 pane；状态显示在该栏顶部路径；Esc 清除）
f / F {字符}  首字符快速定位
:find {模式}  递归文件名查找（结果 = 虚拟目录；上限 1 万）
              过滤器：--size [+-=]N[bkmg]、--mtime [+-]N（天）、
              --type f|d、--depth N；命名搜索：:find save <名> /
              :find load <名>（仅本会话）
:grep {模式}  内容搜索（regex；条目 = 路径:行号: 内容；上限 1 万；范围见下文）
:replace            交互式内容替换（作用于当前列表里的文件；见下）
:replace /模式/替换/  直接给出模式与替换文本，进入逐一确认
```

**`:grep` 的检索范围**——有选中（`t` 标记 / `v` 选区）时只检索选中的条目：文件直接检索，目录递归其子目录。

| 所在列表 | 没有选中时 |
|---|---|
| 普通目录列表 | 焦点栏目录及其子目录 |
| `O` / `:find` 结果列表、frecency 面板（`o`） | 列表里的全部文件条目；目录条目要选中才会递归 |
| `:grep` 结果列表 | 一次新搜索，回原目录递归 |

状态栏会写明这次检索了什么：`grep: 12 个结果（选中 3 项）`、`grep: 40 个结果（列表内 120 个文件，5 个目录未选中不递归）`；普通目录列表没有选中时仍是 `grep: N 个结果`。单文件超过 16 MiB 不检索，提示里追加「跳过 N 个超过 16 MiB 的文件」。

**交互式替换 `:replace`**——改的是文件**内容**（`:rename` 改的是文件名）：

| 形式 | 语义 |
|---|---|
| `:replace /模式/替换/` | 直接进入逐一确认 |
| `:replace` | 状态栏依次提示「查找: 」「替换为: 」（非法正则时输入行变红，`Enter` 不生效） |
| `:replace`（在 `:grep` 结果列表内） | 复用该次 grep 的模式，只提示「替换为: 」，且只替换结果里列出的那些行 |
| `R`（搜索结果面板 / frecency 面板 Normal 态） | 与 `:replace` 等效：默认键，keymap 可改绑；grep 结果复用其 pattern |

- 作用对象 = **当前列表中的文件条目**：`=` 过滤结果、`v` 选区、`t` 标记（优先级 `t` → `v` → 整个列表）、`:grep` / `:find` / `O` 结果、frecency 面板。普通目录列表上会提示「请先用 = 过滤或 v/t 选择文件」——不做整目录递归替换。
- **选中的目录会递归**：`t` 标记或 `v` 选区里的目录条目展开为其下的文件，口径与 `:find` / `:grep` 相同（尊重 `.gitignore` 与隐藏文件配置，不跟随符号链接）。想替换整个目录，用 `t` 选中它即可。没有被选中的目录条目（比如 `=` 过滤出来的）照旧跳过。
- 目录（未被选中）、二进制、非 UTF-8、符号链接、归档内成员、单个 > 16 MiB 的文件自动跳过并在汇总里计数。
- 匹配口径同 `:grep`：大小写敏感正则、逐行；替换文本支持 `$1` / `${name}` 捕获组，可为空（即删除匹配）。
- 确认流程：状态栏显示 `替换 N/M · file:line · y/n/l/a/q/u`，对侧查看区定位到匹配行并高亮当前匹配处。`y` 替换并前进、`n` 跳过、`l` 替换这一处并退出、`a` 二次确认「将替换 K 处，确认？」后全部替换、`q` / `Esc` 中途退出（已完成部分保留）、`u` 撤回最近一处已替换的匹配（可连续撤回，光标回到该处）。
- 撤销：一次会话的全部替换是**一个**撤销单元，`u` 一次整体还原；在 `:grep` 结果列表内可直接按 `u`，被移除的条目一并恢复。原始内容只存在内存里，退出 rvifm 后不可再撤销；替换之后又编辑过同一文件的话，撤销会把该文件整体写回替换前的内容。
- `:grep` 结果列表在流程结束时刷新：不再匹配的条目消失，仍匹配的更新行内容。
- 默认键 `R`：在搜索结果面板 S2/S3 与 frecency 面板 Normal 态进入交互式替换（keymap 可用 `run = "replace"` 改绑）；普通目录列表没有默认快捷键，可在 keymap 里用 `run = "replace"` 自行绑定，目录列表侧仍执行只读守卫（树视图、`..` 行、远端视图拒绝）。

`O` 进入交互搜索（输入框 + 实时过滤），输入后 `Enter` 直接跳转高亮项并退出、`Esc` 进列表浏览；
`:find <模式>` 直接进结果列表（跳过输入）。`O`/`:find` 列表显示相对搜索起始目录的路径。结果列表
`j/k` 浏览、`l/Enter` 定位、`dd`/`D`/`d` 删除命中文件（进撤销栈）、`yy/yn/yf/yc/yC` 复制路径/
basename/全路径/文件对象/内容、`v/t/J/K` 选择标记、`u` 撤销；单击高亮、双击跳转。远端（SFTP）视图内
同样可用（远端 `:find` 不支持过滤器与命名搜索）。

**grep 结果视图**：`:grep` 默认分屏显示浏览区，`Tab` 进入后 `j/k/gg/G` 滚动、`:N` 跳行、
`n/N` 跳匹配行、`/` 搜索当前内容（不重新触发 grep）。结果分层显示：文件层（图标 + 文件名 +
匹配数），匹配行层（行号 + 内容）；按 `zc` 切换折叠——折叠时仅文件层（文件名改显相对搜索
根路径），展开时文件层 + 匹配行层。折叠模式 `j/k` 在文件间跳转、`yy` 复制文件路径；不折叠
模式 `j/k` 在匹配行间跳转、`yy` 复制匹配行文本。结果视图**只读**：`dd`/`D`/`d` 不删除文件，
提示「grep 结果只读，请退出后在目录列表操作」。

**焦点切换**：`Tab` 进入浏览区后列表高亮取消、浏览区标题高亮；`Tab` 回列表后浏览区标题
取消高亮、列表恢复高亮。浏览区 `/` 搜索时所有匹配高亮（普通匹配黄底），`n/N` 跳转时当前
匹配加粗黄底（更醒目）。滚轮在浏览区滚动。搜索列表 `v`/`t`/`J`/`K` 多选、`gg`/`G` 跳转（支持
数字前缀如 `5gg`）；`O`/`:find` 搜索列表多选后按 `d` 弹出确认对话框（复用目录列表确认组件，`j/k` 导航、滚动条、
显示条目数），叠加于完整搜索列表之上不隐藏选中状态，`y` 确认删除；`o` 面板多选 `d` 删除
frecency 记录也使用同款弹窗（标题含选中总条数、`j/k` 导航与滚动条）；`:grep` 结果只读，
`dd`/`D`/`d` 仅提示只读、不弹删除确认。

## 7. 归档

- **VFS 浏览**（只读虚拟目录）：`.zip` `.tar` `.tar.gz` `.tgz` `.tar.xz` `.tar.bz2` `.tar.zst` `.7z` `.rar` `.iso` `.deb` `.AppImage`（类型 2；类型 1 已废弃给可读不支持提示）。
- **系统 opener**（不进入 VFS）：Office `.docx/.xlsx/.pptx/.doc/.xls/.ppt`、ODF `.odt/.ods/.odp`。
- **创建**：`:archive [zip|tar|tar.gz|7z] <名> [checksum=md5|sha256|none]`（内建四种）；
  rar/cab/lzh/tar.xz/tar.bz2/tar.zst 走外部 CLI（PATH 探测，缺失时优雅终止）。
- 大目录打包后台执行（`:jobs` 可见/可取消）；完成后生成校验文件。
- 归档成员读取有 64MB 上限、xz 有解压上限——超限给可读错误，不会 OOM。

## 8. 跳转（frecency / marks / 书签）

```
o / :j / :J             焦点 pane 内嵌 frecency 搜索（见 §2.4）
O                      实时递归查找（后台扫描 + 输入即时过滤，见 §2.4）
:recent                  同一 `o` 面板的 Recent 排序模式（按最后访问时间倒序）
m{字符}    标记焦点条目（".." 行 = 当前目录；写入时清除旧路径同 keyword）
'{字符}    跳到该 keyword 的最高排名条目（目录 cd / 文件定位光标）
:bmark <tag> / :bmarks [tag...] / :bmgo <tag...> / :delbmarks [! <path...>]
           书签命令族（与 marks 共用 frecency 数据；:bmark 与 m<char> 同目标语义且仅单 tag，
           路径书签不含 :cmdmark 命令书签；:delbmarks! 路径支持 ~/相对焦点栏并归一化；
           清除保留累积分数）
```

隐私：命令文本与访问记录会写入 frecency 存储；`[frecency] ignore_patterns`
可排除敏感路径与命令（见 README 配置说明）。

### Shell 集成（`rvifm init`）

```bash
eval "$(rvifm init bash)"    # bash/zsh 同理
rvifm init fish | source     # fish
```

`cd` 后仅在目录变化时自动记录（跳过 `/tmp`、`/run`、`/sys`、`/proc`），
Ctrl-T、`ji` 与空参 `o` 打开同一终端 frecency 弹窗选择器（界面/键位见 §2.4），并提供 frecency shell 函数：

```
j [query]    cd 到最优匹配目录（空参 → $HOME；`-` / 已存在目录直通）
ji [query]   交互目录选择器，选中后 cd
o [query]    unified 历史：选目录 cd / 选文件输出路径（空参交互）
M <keyword>  给当前目录打 keyword 书签
```

> 按用户裁决，不提供原项目的 `J`/`jc`/`je` 三个 shell 辅助函数（命令过多难记）；
> TUI 内 `:J` 命令仍可用。

Neovim 集成：`integrate/install.sh` 会自动把 `nvim-rvifm-frecency.lua`
安装到 `~/.config/nvim/rvifm-frecency.lua` 并在存在的 `~/.config/nvim/init.lua`
末尾写入带标记的 `dofile(...)` 行（已有标记/旧 frecency 冲突时跳过并提示）；
也可手动 `dofile("<rvifm>/integrate/nvim-rvifm-frecency.lua")`。打开已有文件时
自动用 `rvifm recent --topic file --within 5` 去重（避免 rvifm 打开 + Neovim
钩子重复计分）。

安装脚本 `integrate/install.sh`（自动检测 bash/fish/zsh 并注册幂等行、自动
安装并注册 Neovim、输出每个集成状态；支持 `--dry-run` / `--unregister` /
`--uninstall`；自检 `rvifm --version` / `rvifm list`；旧 SQLite 历史不迁移，
shell 端 remove/undo 不实现——用 TUI 内 `d` 键）。

## 9. 视图与标签

```
:tabnew / :tabclose / gt / gT / {N}gt / :tabmove   多标签
:tabname <名>    命名当前标签（无参清除；会话持久化，重启后保持）；未命名标签显示 [序号:焦点目录短路径]（basename，同名时 parent/basename 消歧），溢出自动滚动（‹ ›）；:tabnew/gn 不继承源 tabname
S                排序对话框；:sort 字段,... 多字段排序
:tree [depth]    树视图（只读快照）
:compare [byname|bycontents]   左右 pane 目录对比；dp/do 同步（只读边界内可逆）
:jobs            后台作业（x 取消、p 暂停/恢复、Enter 详情）
:colorscheme [名]      切换主题（运行时即时生效）
:trash           暂存区菜单
:histprev / :histnext / :history   目录历史（左右 pane 各自独立；:tabnew 历史重置为当前落点）
:goto <偏移>     hex 查看器偏移跳转（0x 十六进制或十进制）
```

`w` 打开二进制文件默认显示普通信息/元数据预览（不再自动进入 hex）；用 `:binary`（兼容 `:hex`）显式进入
**hex 完整视图**：16 字节/行（偏移 + 十六进制 + ASCII 侧栏），内容分块读取（视口窗口 ≤1MB，大文件不整读）；
`:goto 0x100` 或 `:goto 256` 按 16 字节行对齐跳转。无编辑；`w` 关闭后恢复默认行为。
未识别的文件类型（如无扩展名 ELF 可执行文件）只显示 METADATA 元数据面板，不按文本或 hex 渲染内容；
已知文本类型/内容嗅探为文本的文件仍正常预览。`w`/`:view` 打开未知类型或二进制时默认不进入 hex；
预览内搜索已提交 query 时，`Esc` 先清除查询高亮并保留预览，再次 `Esc` 才关闭预览/返回列表。

PDF 查看器：`[`/`]`（及 `J`/`.`/`]`、`K`/`,`/`[`）逐页翻页（任意页按需渲染；S1 `w` 即后台渲染首页，
无需先 `Tab`；`[preview] pdf_prefer_image` 默认 `true` 优先视觉页，设 `false` 可回退文本优先；
`pdf_image_pages = 0` 关闭视觉页）。**大小 ≥64MiB 的 PDF 仅渲染第一页并禁止翻页**（按文件大小判定、固定阈值不配置；
`[`/`]` 给出「PDF 超过 64MiB，仅预览第一页（不支持翻页）」提示）。CSV/TSV 文件预览为表格对齐形态；图片信息面板显示容器尺寸/格式
（PNG/JPEG/GIF/BMP 头解析，无 EXIF 全字段）。

布局选项：`[ui] layout = dual|single|preview-right|preview-bottom`（缺省 dual；`zl` 在 single/dual 间切换并写回配置）。
`single` 单栏全宽（view 模式查看器占全宽）；`preview-right` 查看器恒在右半；
`preview-bottom` 查看器占下半全宽（列表上半双栏）。

### 排序弹窗与排序状态（SORT 批次）

`S` 打开**非全屏**排序弹窗：只清/绘制弹窗矩形，双栏仍可见；弹窗用主题 surface
不透明铺底、焦点色边框，无底层透出，标题仅「排序」。字段列表与快捷键：

```
(n)ame   (m)mtime   (s)ize   (e)xtension
```

左侧字母即快捷键：`n/N`、`m/M`、`s/S`、`e/E` 直接按对应字段升/降序应用并关闭
（小写升序、大写降序；弹窗内 `s/S` 是大小，不触发 shell 入口）。`j/k`/`↑/↓`
导航字段，`space` 只切换当前高亮字段的升降序（不立即应用），`enter` 应用并关闭，
`Esc` 取消且排序不变。当前字段高亮并显示 asc/desc 状态。弹窗底部两行提示：

```
j/k/↑/↓=导航  space=切换升降序  enter=应用排序
首字母直接应用排序，小写升序，大写降序
```

排序状态**挂在 tab 的每个 pane 上，与目录解耦**：切换目录、进入归档后用 `h`
返回，排序均保持不变（默认 name 升序）。新建标签按值拷贝当前标签左右 pane 的
排序，之后两个标签互不影响。排序随会话持久化到 `session.toml`（每 tab 左右 pane
独立；旧会话缺排序字段按默认补齐），不写入 TOML 配置。`:sort name,size desc`
的多字段排序仍是命令专属能力，不在弹窗内组合。
`[ui] lazy_attrs`（默认开）下首屏只 stat 可见区，其余元数据由后台线程补齐；
大目录 `:sort size`/`:sort mtime` 若补齐未完成，先提示「元数据补齐中」并挂起排序，
补齐完成后自动生效——不再有秒级卡顿。性能口径（首屏 vs 全量 stat+排序）见
`docs/bench.md`，两套基线不混算。

## 10. 远端（SFTP / FTP / WebDAV / 手机 adb / MTP）

```
:remote                         打开远端配置列表（配置管理）
:remote <名>                     进入已配置远端 VFS
:remote <user>@<ip>[:port]      临时连接并直接进入远端 VFS
```

### 远端列表（配置管理）

`:remote` 无参进入焦点栏内的**远端配置列表**（不是连接后浏览），合并三个配置来源：
`remotes.toml` 显式配置（`toml`）、`~/.ssh/config` 裸 `Host` 别名（`ssh`）、
`:remote user@ip` 产生的会话内临时连接（`temp`），并按 `toml > ssh > temp > adb > mtp` 去重；
另自动发现手机来源：`adb`（`adb devices` 设备，scrcpy / 无线 adb 同理，名称取型号或 serial、
来源列 `adb`、主机列 serial）与 Linux GVfs 下已挂载的 USB 文件传输（`mtp:host=*` 目录，
自动取友好设备名、长路径在 `w` 详情区 `root` 显示）。自动发现条目不持久化、不可删除配置。
列对齐目录列表：名称（别名，无别名显示 IP/主机）、来源列（原大小列）、IP 列（原日期列），
不显示大小与日期。完整行为见 [REMOTE-CONTRACT.md](REMOTE-CONTRACT.md) §14。

**手机访问要点**：① `adb` 条目在 `l`/`Enter` 后经内联连接过渡进入 `Location::Remote` VFS
（默认根目录 `/sdcard`，回退 `/storage/emulated/0`；浏览/预览/下载/`adb push` 写入与撤销沿用远端链路；
设备 `unauthorized` / `offline` 或本机无 `adb` 时给可读提示，不依赖 scrcpy 进程）；
② MTP 条目在 `l`/`Enter` 后直接进入 GVfs 挂载的物理目录（本地浏览/预览/复制/删除/撤销全链路）；
Windows / macOS 无自动 GVfs 挂载，可在 F1 表单以 `protocol = "mtp"` + `root = <挂载绝对路径>` 手工登记，
或开启 USB 调试改用 `adb`（`remotes.toml` 支持 `protocol = "adb"|"mtp"`，仅写 `remotes.toml`）。

| 状态/操作 | 按键与结果 |
|---|---|
| S1 Search | `/` 输入 query 仅检索**条目可见列（名称 + 来源 + IP）**（不含 user 等隐藏字段），**incsearch 两级高亮对应列关键词、不缩减列表**，`↑↓` 导航，`n/N` 按匹配 occurrence 跳转，`Enter` 提交查询回 S2，`Esc` 保留 query 进 S2，`Ctrl-C` 退出；`=` 同范围**模式过滤**缩减列表（标题 `[filter: query]`、`REMOTE FILTER` badge） |
| S2 Normal | `j/k`/`gg/G`/`Ctrl-d`/`Ctrl-u`/数字前缀导航；`v` 进 S3 Visual、`t` 标记（整行 `selected_row_style` 高亮）、`J/K` 连续标记；`S` 排序弹窗（`n/N` 名称、`i/I` IP、`p/P` 端口、`s/S` 来源，小写升序大写降序，默认 `name↑`）；`w` 开关只读配置详情、`Tab` 切进详情区（对齐 VIEW 查看区：`/` 详情内搜索、`n/N`、`:N`、`yy`/`v`+`y`、`z M`/`zz`）；`l`/`Enter` 进入连接过渡界面；`h`/`Esc` 退出（有选区/搜索/过滤时 `Esc` 先清） |
| 复制与新增 | `yy` 内部复制配置快照（会话内跨 tab，不污染文件 yank）；`yf` 按条目 `protocol` 复制 `sftp://`/`ftp://`/`webdav://` 完整链接；`p` 打开居中新增表单（有缓冲则预填并按原来源预选目标，否则空白新增） |
| 编辑与保存 | `e` 编辑当前条目。表单基于通用表单组件（灰色细闭合表格线、统一属性色、焦点/非焦点输入框背景、Insert 闪烁光标、两行底栏按键提示），**vim Normal/Insert 分层**：Normal `j/k` 逐行移动（含两行保存目标）、`i` 进入编辑、`c` 清空并编辑、`d` 清空当前字段、`x` 删光标处字符、`Space` 勾选 `remotes.toml` 与/或 `~/.ssh/config`（可多选）；鼠标点击输入区激活焦点并进入 Insert，点击目标行切换勾选；Insert `Esc` 回 Normal，Normal `Esc` 或 `Ctrl-C` 取消；`Enter` 保存并定位到新条目；口令不写入配置 |
| 删除与撤销 | `dd` 删除当前单条配置，`d`（Visual/tags 选集）批量删除，复用目录列表共享确认框；**仅删本地配置，不影响远端服务器文件**；保存与删除均入全局撤销栈，`u` 逆序撤销（批量删除/双目标保存各一条记录） |
| 连接与临时连接 | `l`/`Enter` 立即进入**非弹出式内联过渡**（顶部标题 `name:/`、`../` 首行别名 + braille spinner +「连接中…」），SFTP 后台连接不阻塞 `gt` 切标签与 `Tab` 切对侧栏，成功在该栏加载目录列表，失败在状态栏与首行显示错误并 `Enter`/`Esc`/`h` 退回；首连指纹/口令为居中弹窗，诊断不写 stderr；`:remote <user>@<ip>[:port]` 直接连接并登记 `temp` 行（名称显示 IP、不持久化），按 `e` 提升为持久配置；`:` 在远端列表内屏蔽 |

远端协议由 `remotes.toml` 的 `protocol` 字段决定：`"sftp"`（缺省）、`"ftp"`、`"webdav"`。
FTP/WebDAV 纯 std 实现，口令经 AskPass 注入不落盘。

远端内浏览/搜索/文件操作与本地同键；连接失败自动重连一次、失败现场保留
`.part`。首连指纹确认：`strict_host_key = ask|accept|no`（缺省 **ask**——
覆盖层展示指纹，`y` 接受写入 known_hosts、`n`/Esc 拒绝中止且状态不变；
`accept` = 旧 TOFU 自动写入；`no` 等效 `known_hosts = false`）；指纹变更
仍默认拒连。连接增强：ProxyJump（`~/.ssh/config` 透传）、ssh-agent 认证
（`SSH_AUTH_SOCK`，unix）、keepalive 30s。

### Docker 容器

```
:docker                    常规加载：列出当前用户上下文全部容器，选择后进入
:docker regular            等价常规加载（也可写 --regular）
:docker sudo               通过 sudo 读取 root 侧容器列表（需密码时弹出加密输入框）
:docker merge              合并读取常规 + sudo 两套列表（也可写 --merge）
:docker attach <容器名>     进入常规容器根目录
:remote docker://<容器名>   等价入口
```

在系统同时有 rootless 与 rootful 容器（例如 podman 下直接 `docker` 与 `sudo docker`
列表不同）时，可用 `:docker sudo` 查看 root 侧列表，或用 `:docker merge` 合并两套
列表：常规条目在前、sudo 条目在后。列表列布局对齐目录列表：状态列固定 2 字符，
左字符为执行状态（运行 `●` 绿 / 停止 `○` 灰 / 其它 `◌` 黄），右字符为来源标识
（`sudo`/`merge` 模式 `U`=常规、`S`=sudo；常规模式留空）。
容器列表按键对齐目录列表：`S` 打开排序对话框（name / mtime=Created / size=SizeRw /
image=镜像名，取代目录的 extension；`i`/`I` 直选并兼容 `e`/`E`，`Space` 换向，
`Enter` 应用）；进入容器列表固定默认 `name↑`（不继承所在栏目录排序，不做持久化；
`S` 可在会话内改序，`h` 返回保序；`merge` 模式常规组在前、sudo 组在后且组内排序）；
状态栏右段随容器列表显示当前容器 `容器名 (镜像名)` / `SizeRw` / `Created`、
容器排序指示与 `[cur/total]`；`dd` 停止并删除、`ds` 停止、`dr`/`R` 重启（均需确认，弹窗不隐藏
容器列表），`s` shell、`L` 日志、`w` 只读详情；不提供容器重命名。
sudo 读取先尝试免密 `sudo -n`，需要密码时转入既有密码输入框（Esc 取消、状态不变），
密码只经内存 FIFO 传递不落盘。进入 sudo 来源容器后使用 `sudo-docker:<名>:/path`
会话与常规同样的文件浏览/预览/上传/撤销、`w` 详情、`L` 日志、`s` shell 与 `dd`/`ds`/`dr`/`R`
操作（每步经 `sudo -n docker ...`，依赖 sudo 凭据缓存；过期时状态栏提示重新执行
`:docker sudo`/`:docker merge` 认证或 `sudo -v`）。

容器作为只读/可写目录浏览，常规来源路径显示 `docker:<名>:/path`，sudo 来源显示 `sudo-docker:<名>:/path`，`h` 在容器根返回本地。
运行中容器优先进程内 exec 列目录；容器未运行、无 shell 工具（distroless）或解析
失败时回退 tar 归档接口。列表与预览有上限（16 MiB / 512 KiB），超出提示不完整。
非运行容器**只读**（不能编辑/写入）。运行中容器内可粘贴上传、下载到本地，写入
默认进入撤销栈；超过 128 MiB 的写入标记不可撤销并提示。编辑远端文件走临时副本 +
自动回写，若编辑期间容器内文件已变化则不覆盖并提示。
`:docker` 连接与列举、容器列表 `w` 详情均在后台执行（显示加载提示，期间界面仍可操作）；
所有 Docker API 调用带 5 秒超时，超时或 daemon 不可达给可读提示而非卡住界面。容器内文件 `w`
预览临时副本上限 16 MiB（含较大图片），与本地文件共用同一套图片与元数据预览；失败的预览按条目
锁存，不周期性重复请求。排查响应慢时可用 `RVIFM_PERF_LOG=<日志路径> rvifm`，日志中的
`docker_call` 事件记录各阶段耗时与超时标记。

## 11. 配置

配置目录：Linux/macOS `~/.config/rvifm/`，Windows `%APPDATA%\rvifm\`。

**首次启动会自动生成带中文注释的 `config.toml`**，逐节说明默认值；同时生成
`keymap.example.toml` 与 `opener.example.toml` 作为定制参考。已有文件不会被覆盖，
生成失败静默降级，不影响启动。

| 文件 | 作用 |
|---|---|
| `config.toml` | 键位分层（`[normal]`/`[visual]`/`[view]` 的 prepend/append/replace）、opener 规则、`[ui]`（theme/pane_borders/help_in_new_window/command_mode_force_ascii…）、`[preview]`、`[frecency]`、`[keymap]`、`[command]`（scan_shell_history / quote_expansion）、Linux `[ime]` |
| `keymap.example.toml` / `opener.example.toml` | 首次启动生成的键位/打开规则示例（复制片段到 `config.toml` 即可生效） |
| `themes/<名>.toml` | 用户主题（opaline TOML） |
| `remotes.toml` | SFTP 远端覆盖（在**数据目录**：Linux/macOS `~/.local/share/rvifm/`、Windows `%LOCALAPPDATA%\rvifm\`） |
| `session.toml` | 会话自动保存（可关） |

> **迁移提示（FIX-13）**：`.json` / `.jsonc` / `.json5` 现按 `text/plain` 归类，默认 `text/*` 规则会以 `edit_text`（vim）打开。若你原有的 opener 规则写的是 `mime = "application/json"`，该规则不再命中，请改为 `name = "*.json"` 等 name glob；默认配置无此规则，不受影响。

最小示例（键位 + 主题）：

```toml
[ui]
theme = "gruvbox-dark"      # 或 dracula / snowwhite / 用户主题名

[normal]
prepend_keymap = [
  { on = ["C-o"], run = "histprev" },
  # C-i 与 Tab 同键码(0x09)，终端层无法区分，不能单独绑定；histnext 可用 :histnext 或改绑其它键
]

[ime]
enabled = true                 # Linux 默认自动检测；false 可关闭
ibus_english_engine = "xkb:us::eng" # IBus 英文键盘引擎回退标识
probe = "focused"              # 周期探测策略：focused（默认）/ always / off
```

### 操作日志（`:messages`）

状态栏瞬时提示（排序、复制/删除反馈、命令错误等）按 MSG-TTL 约 3 秒后直接清空；`:messages` 可回看最近 **100 条**内存日志（`[ui] messages_limit` 可读取自定义容量，上限 1000；配置只读取、绝不写回），**仅存于进程内存、退出即清空、任何分支都不落盘**以保护隐私。`:messages clear` 清空缓存。

日志视图复用文本预览组件：`j/k` 滚动、`gg`/`G`、`/` 搜索高亮、`n/N` 跳转、`v` 选区、`y`/`yy` 复制、`:N` 跳行、鼠标滚轮与拖选复制、`q`/`Esc` 返回；状态栏模式名为 `MESSAGES`。连续重复提示去重，高频后台进度折叠为单条，MSG-TTL 过期不会删除日志。

### 语言设置（`:lang`）

支持语言：`zh-CN`（默认与唯一事实源）、`en-US`（首个派生语言）。
默认按环境变量 `LC_ALL` > `LANG` > `zh-CN` 自动选择系统语言（`C` / `POSIX` 视为无匹配），
`config.toml` 不再提供 `[ui] language` 配置项（旧配置中的该键静默忽略）。

运行时用内部命令热切换，选择持久化在配置目录独立 `locale.toml`（不写 `config.toml`）：

```vim
:lang en-US    " 立即切英文，写入 locale.toml，下次启动沿用
:lang zh-CN    " 立即切中文，写入 locale.toml
:lang auto     " 或无参：删除 locale.toml，回到系统语言自动选择
```

参数为未知/不可用语言时给可读错误（列出可用语言），不 panic、不改当前语言。
缺译回退链为「当前语言 → `zh-CN`」，不显示裸 key；修仙境界名保留中文专有名词；
状态栏模式名保持英文大写（见 `STATUSLINE-CONTRACT`），不随语言切换。

资源文件位于仓库 `locales/`（TOML，按 `<域>.<语言>.toml` 命名，如
`locales/ui.zh-CN.toml` / `locales/ui.en-US.toml` / `locales/tutor.zh-CN.toml`
/ `locales/tutor.en-US.toml`）；新增语言只需新增对应语言的两个资源文件，不改代码。
新增或修改 `locales/` 下资源后重新编译即可生效（`build.rs` 监听该目录变化，无需改动源码）。
`README.en.md` / `GUIDE.en.md` 是文档派生视图，与运行时界面语言互不替代。

**如何贡献翻译**：复制 `locales/ui.en-US.toml` 与 `locales/tutor.en-US.toml` 为
`locales/ui.<语言>.toml`、`locales/tutor.<语言>.toml`，保持键名（含 tutor 模块/条目
稳定 ID）不变、只翻译值，再用 `:lang <语言标签>` 即可；未翻译的键自动回退中文，
无需改动任何 Rust 代码，也无需更新 tutor 计数测试。`README.en.md` /
`GUIDE.en.md` 仍按文档翻译流程单独维护（头部标注基线 hash 与版本），不与运行时语言混用。

Linux 下离开文本输入模式进入 Normal 时，rvifm 会保存当前输入法状态并切到英文；
重新进入命令、搜索、过滤、重命名等文本输入模式时恢复之前的状态。Fcitx/Fcitx5
优先停用当前输入法状态以保留所选引擎；IBus 使用配置的英文 engine 后再恢复原
engine。从其它窗口切回 rvifm（终端 FocusGained）或在 Normal 模式按 `Esc` 时也会
防御性切换到英文（不覆盖已进入文本输入模式时保存的状态；250ms 内重复触发节流）。
功能调用系统已有的 `fcitx5-remote`、`fcitx-remote`、`ibus` 命令，不增加
编译依赖；命令缺失或失败时保持原行为。可用 `[ime] enabled = false` 关闭。
`s` 打开新终端窗口或 rvifm 失焦期间会暂停强制切英文（输入法是桌面全局状态，避免干扰窗口内的 vim/中文输入）；回到 rvifm 并按键或 FocusGained 后恢复。

周期探测由 `[ime] probe` 控制（默认 `focused`）：只有确认 rvifm 所在终端是焦点窗口时才在后台切英文。tmux / byobu 内焦点事件只代表 pane / 窗口焦点，**不等于外层终端的 OS 焦点**；即使 `focus-events=on`，rvifm 仍需 X11 活动窗口（`xprop`）佐证才后台切英文，判断不了就不做后台强制，模式边界切换（进入 Normal、离开输入态、Normal 下 `Esc`、启动）仍然保留。`always` 恢复旧行为（每秒强制），`off` 完全关闭周期探测。`rvifm doctor` 会输出 IME 诊断、当前焦点判定策略与 focused 探测状态；tmux / screen 下 rvifm 还会只读检测 `focus-events` 是否开启并按需降级提示（详见下节）。

### tmux / screen 焦点事件（`probe=focused`，FOCUS 批次）

tmux 的 `focus-events` 是服务器级选项、默认关闭；未开启时 tmux 不向 pane 内应用
转发焦点事件（`\e[O` / `\e[I`），`[ime] probe = "focused"` 因此拿不到焦点结论。
rvifm 只**检测并提示**，不会替你修改 tmux 状态、执行 `tmux set`，也不会写
`~/.tmux.conf`。检测使用只读命令 `tmux show-options -gqv focus-events`（200ms
超时），只在启动时后台执行一次；命令不可用或超时按「未知」降级，静默处理。

- **tmux**：请在自己的 `~/.tmux.conf` 中加入 `set -g focus-events on`，然后
  **detach / attach**（或重启 tmux server）才真正开始转发。会话中直接执行
  `tmux set -g focus-events on` 只在当前 server 临时生效、重启即失效，且仍需
  重新 attach，因此 rvifm 不提供这样的一键命令。
- **screen**：rvifm 检测到 `$STY` 时会提示你自行配置 screen 的焦点报告机制；
  本版本不探测 screen 报告的具体开关，也不修改 screen 配置。
- **降级提示**：`focus-events` 关闭 / 查询未知或在 screen 内时，状态栏出现一行
  非阻塞提示，例如
  `[tmux focus-events 未开启，focused 探测已降级；请在 ~/.tmux.conf 中加入 set -g focus-events on，重新 attach 后生效]`。
  同一进程最多提示一次，不弹窗、不打断操作；提示只是手动配置指引，不代表有
  自动修复命令。窄屏下若状态栏截断，可用 `rvifm doctor` 查看完整的 focus-events
  状态与提示文案。
- **降级后的行为**：不再把焦点事件当作可信信号，`focused` 回退到不依赖焦点事件
  的探测（可用时参考 X11 活动窗口，否则不做后台强制）；进入 Normal、离开文本
  输入模式、Esc 与启动等模式边界切换不受影响。非 tmux / screen 环境下
  `probe=focused` 行为不变。
- **`focus-events=on` 仍不等于 OS 焦点（FOCUS-IME）**：tmux / byobu 转发的
  `FocusGained`/`FocusLost` 只表示 pane / 窗口焦点切换，外层终端失焦时未必
  转发 `FocusLost`。因此复用器内 `focused` 探测**必须**再用 X11 活动窗口比对
  佐证：明确匹配才后台切英文，明确不匹配（如已切到其它应用）直接按失焦处理，
  `xprop` 缺失 / Wayland / 定位不到终端时按未知处理（不做后台强制，回到 rvifm
  按一次 `Esc` 即可切英文）。这样不会在 rvifm 仍是 tmux 焦点 pane 时误把别的
  窗口的中文输入法切回英文。`rvifm doctor` 的「焦点判定策略」一行会显示当前
  是否处于「需 X11 佐证」模式。

完整字段与示例见 README「配置」章节；主题可用名可用 `:colorscheme` 无参列出。

> 最近批次（M46）的用户可见变化：`/` 搜索高亮只作用于焦点 pane；`h`→`l` 往返还原
> 光标；`:extract` 解压后立即刷新目标栏；`:help` 不透明、支持页内 `/` 搜索，并在
> `:help` 只在应用内打开（M57 起移除 `rvifm help` 外部子命令）；归档 `w` 预览带缓存，
> 新增 `.deb`/`.rar` 只读虚拟目录（`.apk` 原已支持）；删除确认为居中 yazi 风格弹窗，
> 可 `j`/`k` 查看待删文件列表。
>
> 最近批次（M47）的用户可见变化：`=` 过滤作用于焦点栏且状态移入该栏顶部路径、Esc 清除；
> `:archive` 源=焦点栏/产物=对侧栏、`:extract` 源=焦点栏；`o`/`:j`/`:J` 面板无边框并融合
> 焦点栏样式（标题「Frecency - 高频目录/文件搜索 - Normal 模式」）；目录/归档预览图标按层级
> 缩进；右栏顶部 `..` 只高亮该行；左右栏 `v` 多选状态各自独立；列表左侧留白且整行高亮覆盖留白；
> M88：文件名过长时在**名称列内**用 `…` 中间省略并保留 `.pdf.md5`/`.tar.gz` 等扩展链（按 Unicode 单元格宽度截断），大小/时间列固定不被挤压；
> Linux 下切回窗口/Normal `Esc` 防御性切英文。
>
> 最近批次（M48）的用户可见变化：`s`/`:!`/`gi`/`:help` 新窗口前台激活且起始目录取焦点栏；
> `.md`/`.txt`/`.md5` 编辑优先新窗口、`.sh` 文本优先；右栏文件 `l`/Enter 走同一打开链路；
> `v` 多选 `y` 写 yank 缓冲、对侧 `p`/`P` 可用，冲突改阻塞式确认；归档内 yy→p 不建上级目录且目录递归；
> 归档 `w` 预览优先系统 `unzip`/`tar`/`7z` 列目录（`[preview] archive_external_listing`，缺工具回退内置）；
> `:archive` 无参直接执行、`-i` 交互；Normal 模式每 1s 周期切英文；`:tutor` 列表 `/` 搜索 / `d` 重置 /
> 有记录模块只显示错题 / 模块结束 `Ctrl+N` 回列表；删除确认框内状态栏与滚动条；`:help` 为应用内可搜索查看器。
>
> 最近批次（M53 / TAB-UX-1）的用户可见变化：标签栏 `[序号:焦点目录短路径]` 且随焦点变，`:tabname` 与右栏活动项
> 重启后保持；归档成员 `w` 预览可 j/k/Tab（临时副本保留扩展名与高亮），`l`/Enter 走配置的 opener；
> frecency `r`→y 两键确认仅清 bookmark（保留条目/分数）、`u` 连 keyword 恢复；`Tab` 进预览/`Shift+Tab` 切栏；
> 文本按视口渲染 + 始终高亮 + 可配置防抖（默认 100ms）（M83）；加载显示盲文 spinner（`[ui] animations=false`/`NO_COLOR` 静态）；预览获焦与目录栏同源边框（M80/M81）；图片协议查询可配（M85）；
> `.deb` 用 `dpkg-deb -c` 列成员，不再误提示「归档较大」。

## 11.5 命令补全（M50 / M87 fzf 对齐）

命令模式下键入即显示底部补全浮层（满宽，在可用空间内尽量显示全部候选、超出有滚动条，两列：命令 | 说明）：

- M87：按 `:` 即进入补全模式（默认 SEARCH，顶部输入框 + 560ms 闪烁光标）；`Esc` 进 Normal，Normal 下 `Esc` 退出。
- 数据源：输入以 `!` 开头取外部命令历史，否则取内部命令列表；SEARCH 输入实时过滤并默认选中首项。
- 导航：`↑/↓`、`Ctrl+j/Ctrl+k` 两模式通用；Normal 另支持 `j/k/gg/G` 与 `yy`；`Tab` 不再作为导航键。
- 选定：**有匹配项时** `Enter` 把选中项填充到命令区（可再编辑后回车执行），`Ctrl+Enter` 直接执行；无匹配项时两者都执行输入内容。
- CMD-EXT 回车补空格：填充**具体命令名**（内部精确命令或已匹配的外部命令历史行）时自动补一个空格，光标停在空格后（如 `:archive ` → 输入 `left` 后回车执行）；模糊前缀（仅作过滤词，非精确命令名）不补。
- CMD-EXT 帮助/参数面板（S4）：`:archive`/`:sync`/`:extract`/`:find`/`:grep`/`:chmod`/`:du`/`:dup` 等有参数的命令回车后进入参数面板，上方显示命令说明、下方显示参数候选；`j/k`/`↑↓` 导航、`Enter` 填充参数（无选中候选时直接执行当前输入行）、`Ctrl-Enter` 直接执行、`Esc` 返回补全列表、`Ctrl-C` 退出命令模式。外部命令（`:!git` 等）会轻量尝试其 `--help`/`-h` 提取 `-` 开头参数作候选，失败则显示“无参数信息”（不保证覆盖率）。参数候选仅为文本填充，不做语义校验。
- 输入法自动切换（IME-ZOOM-1，默认开启）：`[ui] command_mode_force_ascii = true`（默认 `true`）时，进入命令模式切一次英文、退出恢复原输入法状态；命令模式**不参与** 1 秒周期兜底，中文用户可在命令模式内自行切中文输入而不被周期打断。该功能仅在 Linux 下实现，依赖桌面已有的 `fcitx5-remote` / `fcitx-remote` / `ibus` 命令，工具不可用时静默降级、不阻塞命令模式；Windows / macOS 不启用输入法强制（空操作），选项无副作用。显式设 `false` 可关闭。终端 TUI 无法保证切换可靠性，详见 NOTES。
- `Enter` 规则：输入行只有命令名（如 `:grep`、`:replace`）时填充候选——精确命令名补一个空格，需**再按一次 `Enter`** 才执行（有参数面板的命令进入参数面板）；输入行已带参数（如 `:grep foo`、`:replace /a/b/`、参数面板填充之后）时 `Enter` 直接执行输入行原文。
- 多行外部命令在顶部「外部命令预览」框显示；外部命令执行后状态栏显示返回码（成功为 0）。
- 外部命令（含参数/路径）写入 frecency `cmd` topic；独立 `rvifm cmd [query]` 可用只读选择器（fzf Ctrl+R 同款）。

- `:` 开头：仅补全**内部命令**（名 + 描述，按使用频率 frecency 排序 → 前缀 → 字母序）。
- `:!` 开头：仅补全 **shell 历史中的完整命令行**（带参数）；fzf Ctrl+R 同款，读已落盘历史，当前仍打开的 shell 会话中新命令可能缺失。
- Normal 态外部命令源支持 `dd` 删除误输命令、`u` 恢复；只记录执行成功的命令。不做 PATH 扫描、不做 `execve` 守护；参数补全仅限上文 CMD-EXT 的静态 Schema 与外部 `--help` 轻量提取，不做全量补全引擎。
- `[command] scan_shell_history = true`（默认开，增量读取）：完整命令行（含参数/路径）作为候选并写入 frecency `cmd` topic（M58-5）；可在配置中关闭。
- 无内置 `!` 快捷键；需要快捷入口时自定义：
  ```toml
  [normal]
  append_keymap = [
    { on = "!", run = "open_external_command_line", desc = "打开 :! 命令行" }
  ]
  ```
- `[command] quote_expansion = true` 时，自定义命令里的 `%d`/`%f`/`%F`/`%D` 展开值自动加双引号（默认 false，对齐 vifm 裸变量）。

## 12. 键位速查表

| 分类 | 键位 |
|---|---|
| 导航 | `j/k` `↑↓←→`（同 k/j/h/l）`l/Enter` `h` `gg/G` `Ctrl-d/u` `..` |
| 焦点/视图 | `Tab` `w`/`:view` `S` `:sort` `:tree` `:colorscheme` `Ctrl-G` |
| 图片/PDF（S2） | 图片序列 `j/k/h/l` `↑↓←→` `gg/G` `Enter`；翻页 `J/K` `,/.` `[ ]`（`N` 前缀跳页）；`O` 外部打开 |
| 搜索 | `/` `n/N` `={glob}` `f/F{字符}` `:find` `:grep` |
| 选择/批量 | `v` `t` `:select` `:unselect` `:tag` |
| 粘贴冲突 | 同名时弹选项：`r`=交互式人工命名（vifm 风格）、`n`=自动数字序号重命名、`s`/`S`=skip/skip all；异路径另加 `a`=append tail、`o`/`O`=overwrite/overwrite all |
| 多选模型 | `v` 选连续区间 → `t` 提交为持久标记；`J`/`K` 标记当前并移动（count=N+1） |
| 文件操作 | `yy` `p/P` `dd` `DD` `u` `cw` `:rename` `:replace` `:copy` `:move` `:link` `:mkdir` `:touch` `:mk` `y/yn/yf/yc/yC` |
| 跳转 | `o` `:j/:J` `:recent`（Recent 模式） `M`（切换排序） `'{字符}` `m{字符}` `:bmark` 族 `:cmdmark` |
| 标签/历史 | `:tabnew` `gt/gT` `:tabmove` `:histprev` `:histnext` `:history` |
| 归档/对比/作业 | `:archive` `:compare` `dp/do` `:jobs` `:trash` |
| 远端列表 | `:remote` `S` `e` `p` `yy` `yf` `d`/`dd` `u` `w`；`:remote user@ip` 临时连接 |
| 其他 | `s`（shell）`:!<cmd>` `gi` `:q` `:help` `Esc` |

## 13. 命令速查表

| 命令 | 作用 |
|---|---|
| `:cd` `:mkdir` `:touch` `:mk` | 目录/文件创建与切换 |
| `:rename` `:copy` `:move` `:link` | 重命名 / 复制 / 移动 / 建链 |
| `:archive` `:extract` `:compare` | 归档创建（支持 `名 checksum=…` 推断格式）/ 解压到对侧或指定侧 / 目录对比 |
| `:find` `:grep` | 递归搜索 / 内容搜索 |
| `:replace` | 交互式正则内容替换（`/模式/替换/` 或无参数两段输入；逐处 `y/n/l/a/q` 确认、`u` 撤回上一处，退出后 `u` 整体撤销） |
| `:select` `:unselect` `:tag` | 批量选择与操作 |
| `:bmark` `:bmarks` `:bmgo` `:delbmarks` | 书签族（TUI `:keyword` 已移除，路径书签统一 `:bmark`；CLI `record --keyword`/shell `M` 仍可用） |
| `:tabnew` `:tabclose` `:tabmove` | 标签管理 |
| `:sort` `:tree` `:view` `:colorscheme` | 视图控制 |
| `:remote` | 远端列表配置管理 / `:remote <名>` 进入 VFS / `:remote user@ip` 临时连接（SFTP / FTP / WebDAV） |
| `:jobs` `:trash` `:file` `:history` | 任务 / 暂存区 / 文件关联程序菜单（`[opener]`/`[open]`；`arg` 直执行；菜单浮窗仅覆盖自身、边框外保留原界面；详情见 Ctrl-G）/ 历史 |
| `:binary` / `:hex` | 显式以 hex 完整视图打开当前物理文件 |
| `:!` `s` `gi` | 外部命令 / shell / git TUI |
| `:q` `:help` | 退出 / 帮助 |

---

问题排查：预览不可用（图像）时确认终端图形协议与字体（§1）；PDF 图像预览
按"文本提取 → 栅格化（`pdf-visual` feature）/外部工具 → 提示"顺序回退；
提权仅作用于单次写操作（`sudo -A`，取消后状态不变）。

## M99 移动端 / 窄屏适配

- 宽度 < `[ui] narrow_threshold`（默认 80，0 禁用）进入**窄屏紧凑模式**：默认仍为双栏（`[ui] layout` 缺省 dual），各 pane 只显示文件名+图标（隐藏大小/日期/权限/git/状态列）；`[ui] narrow_list_mode = "detail"` 时第二行显示 `大小 · 日期`。
- 单栏作为可选项：`[ui] layout = "single"`，或按 `zl` 在 single/dual 间切换并写回配置；单栏下显示焦点侧内容，标题标注 `[左]`/`[右]`（双栏不显示侧别前缀），`Tab`/空格切换焦点，旋转即时生效。
- 单栏下 `o`/`O`/`:find`/`:grep` 为**全宽列表 ↔ 全宽预览**互斥（不再半屏分栏）：`w` 打开全宽预览并聚焦查看区，`w`/`Esc` 返回全宽列表；`:grep` 也可按 `l`/`Enter` 或再次单击已聚焦行打开全宽内容预览（定位命中行），预览态 `Enter` 执行跳转并退出；双栏下搜索视图行为不变。
- 极小终端（<30 列或 <6 行）显示可读提示；`[ui] icons = false` 把图标降级为 `[D]`/`[F]` 纯文本。
- Termux 可选：在 `opener.example.toml` 中启用 `termux-open` 规则，让打开行为走 Android 系统流程。

## M100 tutor 窄屏显示

- 窄屏（< `[ui] narrow_threshold`）下 `:tutor` 模块列表用全宽对话框、只显示 `进度 · id · 名称`（省略描述），底部提示精简为 `j/k Enter / q`。
- 向导 Session 面板窄屏改单列（去掉右侧计数列与竖线），「掌握 x/y」并入底部提示行，面板高度上限降到 8 行；宽屏布局完全不变。

## M104 新增命令速查

- Git 集成：`git log`（`:log`）、`:blame`、`:stash`、`:branch`——均在 git 仓库内可用，非仓库给可读提示；写操作需确认。
- 文件维护：`:split` 按大小分块、`:join` 合并分块、`:undolist` 查看撤销栈。
- 命令行诊断：`rvifm doctor` 输出版本、配置路径、主题与远端依赖快照，不修改文件。
- 上述命令均已进入 `:命令` 补全与 `:help`，向导相应模块可练习。

## M106 git diff 体验（已于 M109 移除）→ GI-MIGRATE 迁移指南

内建 `:diff` overlay 已在 M109 全删（lazygit/ziggity 的简化复刻，瘦身决策见 NOTES）；专业 git 操作由 `gi`/`:gi` 外部工具承载。迁移路径：

**推荐配置（装一个即可，均零配置可用）**

- `gi`/`:gi` 按 PATH 顺序探测 `gitui` → `ziggity` → `lazygit`，命中即在新窗口（或 `[ui] terminal_in_new_window = false` 时当前 pane）启动，起始目录取焦点栏目录；三个工具均未安装时给可读提示（不报错退出）。
- 安装示例：`brew install gitui` / `brew install lazygit` / `cargo install gitui`；Windows scoop/choco 均有包。装好后无需任何 rvifm 配置。
- 焦点目录不在 git 仓库时 `gi` 直接拒绝启动（防 gitui 在非仓库目录刷屏）。

**操作对照表（内建只读命令 vs 外部 TUI）**

| 需求 | rvifm 内建 | lazygit / gitui 对应操作 |
|---|---|---|
| 看 diff / 逐 hunk 应用 | ~~`:diff`~~（M109 已删） | `gi` 打开后 `空格` 展开文件、`e` 进入 hunk 模式 |
| 暂存 / 取消暂存 | —（内建无写操作） | 外部 TUI 内 `空格` 切换暂存 |
| 提交 | — | 外部 TUI 内 `c`（信息面板） |
| 分支切换 / 新建 | `:branch`（只读列表 + checkout 提示） | 外部 TUI `b` 一键切换 |
| 日志浏览 | `:log`（只读分页） | 外部 TUI `F` 过滤日志 |
| 谁改了这行 | `:blame`（只读行级注释） | 外部 TUI `b` blame 模式 |
| 暂存现场管理 | `:stash`（只读列表） | 外部 TUI `S` stash 面板 |
| 文件级写操作（a/A/d/c/p/P） | —（M109 一并移除） | 外部 TUI 内直接操作 |

内建 git 命令（`：log`/`:blame`/`:stash`/`:branch`）保持只读定位用途：快速看一眼、不想离开 rvifm 时用；需要暂存/提交/写操作时按 `gi` 切外部 TUI，完成后 rvifm 的 git 状态列与分支摘要自动刷新。

## M107 frecency 体验细化

- `:o` 搜索标题即输入框（高亮背景 + 全宽下划线 + 光标），Normal 标题显示 `[filter …]`；`Tab` 仅在 `w` 打开预览后切换焦点。
- `d`/`dd`/`r` 统一弹出确认（`y` 执行）；Normal 模式仅导航键生效，按 `/` 重新搜索。

## M108 图片预览场景

- `:view` 预览图片直接渲染图像（目的就是看图）；frecency Normal 模式按 `w`：图片只显示元数据（尺寸/格式，不渲染本体），其它类型直接显示内容；按 `Tab` 进入完整预览（目的是找文件，保持导航性能）。这与 `:view` 的 `w`（开关查看器）语义不同。

## M110 目录 git 聚合标识

- 开启 `[ui] git_column` 时，目录条目显示 `M3` 形式徽标（该子目录内变更条目数），数据来自当前目录已有 git 状态缓存，不递归查询子目录。

## M111 frecency 预览导航

- 预览聚焦时 `j/k` 滚动预览内容，`Ctrl+J/K` 切换列表条目（预览跟随），`/` 进入预览搜索并即时高亮，`n/N` 命中跳转；与 `:view` 预览导航一致。`zM` 切换预览最大化/半屏（`zz` 仍是列表视口居中，`zt`/`zb` 为视口滚动）。
- `:view` 的 Markdown 预览按预览区宽度换行，`G` 跳末屏。
- Markdown 预览中任务列表项 `- [ ]` / `- [x]`（及 `- [X]`）显示为 `[ ]` / `[✓]`；GFM 表格单元格内、内联代码之外的 `[ ]` / `[x]` / `[X]` 同样显示为 `[ ]` / `[✓]`（`[x]`/`[X]` 渲染前规范化为 `[✓]`），单元格内联代码 `` `[x]` ``、代码块与普通段落中的文字保持原样。

## M112 命令补全

- `:` 补全为 fzf 式方框，顶部 `>` 显示输入，↑/↓ 导航候选；Normal 态 `v` 可视选择；外部命令候选用 `dd` 删除（两段确认）、`u` 恢复。

## M117 图片预览

- 图片在预览区横纵双向居中；小图保持实际大小，大图等比缩放到完整可见。缩放使用 Lanczos3（预缩放与最终 fit 同）以保持清晰度；图片预缩放上限仍为 `[preview] image_max_side`（默认 1600）。单元格几何以终端实际物理 cell 像素为准（`TIOCGWINSZ`/window_size 优先，Picker 回退；兼容 foot ≤1.16.2 的缩放 CSI-t 查询），终端字号/显示缩放后按新 cell 尺度重算。
- 解码超过 5 秒提示超时；解码失败提示失败并在稍后自动重试。

## IMGUX 图片/PDF 交互（2026-12-18）

- **图片格式**：`.tif`/`.tiff` 纳入图片预览；多页 TIFF 与动态 GIF/WebP 按页/帧静态切换（首帧默认、不自动播放）；多页/帧数由后台探测。
- **S2 图片序列**：焦点在查看区且目标是本地目录图片时，`j`/`k`（及 `h`/`l`、方向键）切换上一张/下一张，`N` 前缀切 N 张，`gg`/`G` 首张/末张；序列使用 S1 焦点栏当前排序/过滤后的图片条目，切换同步列表光标，边界钳制并提示；文本/Markdown 预览的 `j/k/gg/G` 滚动不变。
- **缩略图入口**：S2 图片按 `Enter` 进入 `:thumbs` 网格并定位当前图；网格焦点属于网格（`h/l` 左右、`j/k` 上下循环移动，不触发对侧目录导航），`Enter` 回到普通图片预览并保持预览区焦点（S2，同步光标，可再次 `Enter` 回网格定位当前图）；`Esc` 退出网格，`w` 关闭预览；退出后再次 `w` 显示当前文件预览而非旧网格。
- **统一翻页**：多页图片与 PDF 在 S2 统一使用 `J` / `.` / `]` 下一页（帧），`K` / `,` / `[` 上一页（帧）；`N` 前缀 + 翻页键跳第 N 页（帧）；`n`/`N` 仍是搜索匹配跳转，不用于翻页。大 PDF（≥64MiB）仍只预览第一页并提示；单页图片给「单页图片，没有其它页」。
- **状态栏指示**：S2 图片中段显示 `图片 i/N`（图片序列位置）；多页图片/PDF 视觉页右段显示 `页 p/N`。
- **延时缓存/预取**：图片解码 LRU 缓存 `(路径, 页/帧)` 容量 4；只有预览开启、当前目标稳定且当前图已解码后，才在空闲槽位预取相邻一张图片，快速滚动/防抖期不预取；预取结果不改变当前帧、不阻塞空闲。
- **外部打开**：S2 图片/PDF 按 `O` 用既有 `[open]`/`[opener]` 分层与系统 opener 打开当前文件（记录 file open 与 hooks）；列表 Normal 的 `O` 仍是实时递归查找。
- **图片协议回退**：Sixel 后台编码载荷超过 900KB（低于 tmux 等复用器对单条转义序列的缓冲上限）时，优先利用已解码图像尺寸自动等比缩小预览矩形并重新编码 Sixel（目标 850KB 余量，最小 0.10、最多 6 次），保持居中/宽高比且不重新解码；仅耗尽仍超限时最后回退 halfblocks；普通小图仍按原尺寸不放大，小图仍优先 Sixel。

## 预览区 Vim Normal 模式（M121）

按 `w` 打开对侧预览，焦点留在列表；`Tab` 切进预览区后，按键按 Vim Normal 方式操作文本（`z M` 最大化、`yy`/`v`/`V` 复制文本、`/` 即时搜索），`w`/`Esc` 关闭预览并回到列表。`:view`/`w` 渲染图片本体，frecency 图片只显示元数据。

完整状态 × 按键 × 结果矩阵与状态栏 `N/M` 三态见 [VIEW-CONTRACT.md](VIEW-CONTRACT.md)；行为理由见 `NOTES.md`。

## 命令模式（M123）

`:` 进入内部命令补全、`:!` 进入外部命令历史；Tab/方向键导航，Enter 填充（具体命令名补一个空格）、`Ctrl-Enter` 直接执行；有参数信息的命令 Enter 后进入 S4 参数面板（见 §11.5）；Esc 从搜索进 Normal 再退出（vim 的 `Enter` 在本模式被“执行”占用，故用 Esc），`Ctrl-C` 直接取消。Normal 下 `v` 进 Visual、`t` 标记、`dd`/`d` 删除外部命令历史、`yy` 复制；内部命令不允许删除。完整状态矩阵见 [COMMAND-CONTRACT.md](COMMAND-CONTRACT.md)。

## 状态栏布局（M124）

状态栏从左到右三段：`[模式/提示]`、`[弹性空白]`、`[焦点栏文件信息组]`。右段整体右对齐，内部顺序为 `文件名 大小 日期 → rwxr-xr-x owner → 排序指示 N/M`，各字段/块用单个空格分隔（TUNE-UI：不再使用 `·`；例如 `a.txt 1.2M 2026-12-17 rw-r--r-- dlt name↑ 3/10`，frecency 用 `frecency↓ N/M`，无排序概念的视图省略前缀）。焦点切换时右段显示对应栏当前条目。类型过滤标签 ` · 仅目录` / ` · 仅文件` 仍在 badge 模式名后保留 `·`。

列宽不足时按优先级降级：先缩短日期为 `MM-DD HH:mm`，再尾部截断文件名（保留扩展名），最后才压缩 rwxr/所有者与 `N/M`。左右栏日期完整度一致；完整日期列固定预留，文件名超长不会挤偏大小/日期列（大小、日期均右对齐）。目录名的尾部 `/` 也计入名称预算——超长目录名截断后日期列仍与其它行对齐（FIX-ALIGN-DATE）。**焦点/非焦点两栏都显示大小与日期列**（属性列不按焦点区分）；仅在窄终端（内区 < 26 列无属性、< 34 列短日期）、`[ui] attrs_column = false`、`:tree` 视图或查看器覆盖的 pane（`:view` 对侧预览整栏被查看器占据）时隐藏——均为设计行为（M21-E1 / M124 / CONFIRM-NONFOCUS-COLUMNS 确认）。

**中段不显示快捷键操作提示**（STATUS-HINT-REMOVE）：目录列表、frecency、搜索结果的状态栏中段只保留选择/标记反馈（如「已选中 N 个文件」）、瞬时消息与替换进度，不再常驻 `dd 删除 · v 选择 · yy 复制` 一类按键说明；需要查键位见本文「键位速查表」或 `:tutor` 向导。按键提示仍会出现在删除确认框（`y/n`）、命令补全 S4 参数面板与 tutor 覆盖层——这些是覆盖层，不受此约束。**左下角的 `/` 提示保留**：它是搜索模式的视觉入口标识（如 `/query`、命中计数），不是操作提示，故不在移除范围。目录列表按 `/` 进入搜索时，输入行与 o/O 的 S1 搜索共用同一套组件与样式（下划线铺满、闪烁光标），视觉一致；`Esc` 退出、`n/N` 跳转、`Enter` 提交等键位语义不变（SEARCH-UNIFY）。

## TUTOR-BADGE 进度区视觉（2026-12-02）

- **境界徽章条**：11 个境界按「 境界名 」（前后各一空格）渲染为带背景色的文字块，
  顺序为 入门 → 炼气 → 筑基 → 金丹 → 元婴 → 化神 → 炼虚 → 合体 → 大乘 → 渡劫 → 真仙。
  颜色递进取自主题 token：入门 `text.muted` → 炼气 `accent.deep` → 筑基
  `accent.tertiary` → 金丹 `accent.primary` → 元婴 `success` → 化神 `blue_dim` →
  炼虚 `accent.secondary` → 合体 `orange_dim` → 大乘 `yellow` → 渡劫 `error` →
  真仙 `accent.gold`/`accent.bright`（主题未提供自定义 token 时回退标准 token/色板）。
- **状态区分**：已达成 = 主题色背景 + 对比前景色；当前境界 = 主题色背景在 80%–100%
  亮度间呼吸 + 文字前景扫光；未达成 = 灰背景 + 灰文字。
- **对比前景色**：按背景 luminance 自动选黑/白（亮度 > 0.5 用黑字，否则白字），
  不逐境界硬编码；深色背景（渡劫/合体/化神）白字，亮色背景（真仙/大乘/金丹）黑字。
  随主题切换自动适配明/暗主题。
- **换行与降级**：宽度不足按整块换行、境界名不截断；80 列一行、60 列两行；
  极窄终端（< 40 列）只显示当前境界及前后各一个，中间用 `…` 表示省略。
  进度区总高度 = 徽章条实际行数 + 信息行 1 行 + 快捷键行 1 行，不预留固定空行。
- **信息行**：`境界名 · 小阶段 · 模块 N/M · 功能点 N/M · 百分比`（窄屏去空格分隔防溢出）。
- **animation 开关**：`[tutor] animation = false` 或环境变量 `NO_COLOR` 时徽章条静态
  （不呼吸、不扫光），前景色仍按对比度选择；右侧三行提示与信息行不变。
- **模块向导右侧提示**：「掌握进度 N/M」下方三行左对齐提示
  `[Ctrl+Y] 掌握`、`[Ctrl+N] 未掌握`、`[Ctrl+Q] 退出`（muted 前景）；窄屏并入单列。
  进度区底部快捷键行只保留 `j/k=选择` 等导航类提示，二者不重复。
- **弹窗背景**：向导模块重置确认框以及 tutor 的列表/面板/状态区一律先 `Clear`
  再用主题 surface/bg 铺满，边框用主题焦点色；无需用户配置（修复项，不产生新选项）。

### 归档索引（tar.gz / tar.xz / tar.zst / ISO）

流式压缩归档首次打开时后台建索引（状态栏显示「索引中 N% · 成员 M」），完成后成员列表
毫秒级列出、单文件预览走检查点（3–5ms，与归档大小无关）。索引缓存路径由同一解析规则
决定：`XDG_CACHE_HOME` 非空时用 `$XDG_CACHE_HOME/rvifm/archive-index/`，否则回退
`$HOME/.cache/rvifm/archive-index/`（XDG 规范默认；fish 中 `$XDG_CACHE_HOME` 为空即走
此后备）。两者都不可用时命令返回可读错误，**不会**写入当前目录的相对路径。缓存键 =
归档路径+大小+mtime，二次打开秒级；归档修改后自动重建。清理：`:archive-index clear`
（清空实际缓存目录并显示「已清理 N 个索引文件」；归档视图光标在 `..` 行也可执行）。
确认缓存位置：bash 用 `echo ${XDG_CACHE_HOME:-$HOME/.cache}/rvifm/archive-index`；fish 用
`ls $HOME/.cache/rvifm/archive-index`（设置了 `XDG_CACHE_HOME` 时改看该目录）。
关闭缓存：`[archive] index_cache = false`。
`[archive] preindex_on_browse = true` 可在浏览目录时后台预热（默认关，避免大目录持续后台 IO）。
ISO 9660 直接 seek 浏览（isomage），无需索引；无 Unix 权限显示。
tar.bz2 走后台成员扫描（不构建 gz/xz 那样的检查点）：按 `l`/`Enter` 立即进入，显示「索引中 · 成员 N」，成员按目录树逐步出现，可 `j/k`/`h`；首次扫描完成后写入 `.bz2list`（成员表）与 `.bz2blocks`（block 跨度），之后（含重启进程）直接装载、列表秒开。读取成员优先从最近 block 恢复（只需解压约一个 900KB block），比 gz/xz 检查点慢但不再全流顺序解压；两份缓存缺失/损坏时回退顺序解压。**首次扫描仍可能约 30s（72MB 典型值，取决于数据与硬件）**——这是历史异构机器上的观感；当前版本已改为**按 block 并行首扫**（bit 级 magic 边界预扫描 + 每块一个 `Decoder::new_at` + rayon 按序归并），本机同硬件 firefox 72MB 实测约 3.1s（原顺序约 7.1s，约 2.34×）。并行仍只加速「解压」部分，首次扫描仍需完整解码一次；超大输入（压缩或解压 >512MB）或遇上游不可压缩块限制时回退顺序解压，此时耗时回到旧口径。无论并行与否，二次打开（含重启进程）都直接装载 `.bz2list`/`.bz2blocks`、列表秒开。

已知上游限制：bzip2-rs 0.1.2 对「压缩块略大于 max_blocksize 的不可压缩流」会报 `huffman bitstream truncated`（原始 crate 同样复现）；这类流回退顺序解压、不落 block 表，属格式/上游边界，非缺陷。

首扫加速说明：并行实现（BZ2-V3）保留既有 block 索引与「块恢复 == 顺序解压」不变量——并行产出的 `BlockSpan` 与顺序解码在同一套 magic 边界上逐字段一致，块读取仍可回退顺序解压。本机实测数字仅用于同硬件对比；历史约 30s 来自另一台异构机器，不与本机数字相除。

### 归档索引角标与进入体验

流式归档（tar.gz / tar.xz / tar.zst / deb / tar.bz2）在**固定两字符状态列**显示索引状态：
`○` 未索引、`…` 索引中、`✓` 已索引、`!` 失败；不需要索引的格式（zip / tar / 7z /
ISO / rar）左字符为空格。状态列位于名称与大小列之间，右字符为 git 状态（无则空格），
两字符固定宽度、所有行对齐。

**未索引时按 `l` / `Enter` / `w`**：立即进入（`w` 打开预览），第一行 `../` 位置显示随帧
转动的盲文 spinner + 「索引中 N% · 成员 M」；成员列表随索引推进刷新（每次整体替换已
发现成员、按路径去重，不重复追加；无需退出重进），可 `j/k` 滚动、`l/Enter` 进入已发现
的子目录；`h` 返回不中断索引；索引完成后列表自动完整刷新。索引失败时提示「按 Enter
重新尝试」。索引未完成时打开成员（`l`/`Enter`）、预览（`w`/`:view`）或解压粘贴
（`yy` 后 `p`）会提示「正在准备索引，完成后自动执行」，完成后自动续执行；`Esc` 取消
当前等待，索引继续构建。

**索引管理命令**：`:archive-index status` 同时列出构建中/失败的任务与已缓存的索引文件（文件名、大小、
时间）；`:archive-index cancel <归档路径>` 只取消该文件的构建任务（其它不受影响）；`:archive-index delete <归档路径>`
只删除该文件的索引缓存，下次打开重建；`:archive-index clear` 清理全部缓存，并**立即刷新当前所有标签/栏**，
状态列的 `✓` 当场回到未索引，无需退出重进；`:archive-index retry <归档路径>`
重试失败的索引任务。单条操作与全局 clear 粒度不同，按需要选。

**索引失败时**：状态列显示**红色** `!`（与 tar.bz2/rar 的黄色慢格式 `!` 区分），状态栏给出简短
失败原因。此时部分成员仍可浏览，读取会自动回退顺序解压（较慢）；失败索引不写入缓存，不会
默默反复重扫。确认归档已修复后，用上面的 `retry` 命令重新索引即可——**无参时自动取焦点归档**（在归档 VFS 内或光标停在压缩文件上均可），重新打开归档不会自动重扫。
典型场景：归档本身截断（系统 `gzip -t` 报 `unexpected end of file`）属文件损坏，应换完整文件；
bzip2 不可压缩流触发的 `huffman bitstream truncated` 属已知限制，同样按失败态处理。

**tar.bz2 / rar 缓存**：tar.bz2 首次进入后台扫描成员表（显示「索引中 · 成员 N」），
完成后写入 `.bz2list` 与 `.bz2blocks`（archive-index 目录，`:archive-index clear`
一并清理）；第二次打开（含重启进程）直接装载、列表秒开。成员读取按 `.bz2blocks`
从最近 block 恢复，提取/预览仍比 gz/xz 慢；缓存缺失时回退顺序解压。
rar 默认直接进入 VFS（读成员头，按目录树导航），solid RAR 会在进入时提示
「solid 归档，提取可能较慢」，靠后成员解压更慢。两者都不构建磁盘检查点。
