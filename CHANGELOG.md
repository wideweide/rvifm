# CHANGELOG

格式参考 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)；
版本号遵循 [SemVer](https://semver.org/lang/zh-CN/)。

## [1.8.0] - 2027-01-01

### 本版概览（2026-12-26 ~ 2027-01-01）

- **远端列表与手机直连**：`:remote` 进入可导航/可编辑的多来源远端列表（`remotes.toml` / `~/.ssh/config` / 临时连接），新增 `adb`（`AdbFs`，含 `adb push` 写入与 trash 撤销）与 Linux GVfs `mtp` 自动发现；连接、表单、排序、过滤与 `G` 跳转持续打磨。
- **运行时多语言与向导英译**：`:lang [zh-CN|en-US|auto]` 热切换 + `locale.toml` 持久化（取代 `[ui] language`）；`en-US` tutor 14 模块 154 项全量英译，7 份派生英文档同步。
- **操作日志与提示清理**：`:messages [clear]` 进程内 100 条环形日志（绝不落盘，复用预览导航/搜索/复制）；瞬时提示 3 秒 TTL、移除中段常驻排序提示、单文件 `dd` 明确「（u 撤销）」反馈。
- **搜索、预览与交互一致性**：Vim 风格 `search`/`cur_search` 两级高亮与全局 `n/N` 计数、长行水平移入视口与 PDF 首帧/文本回退统一、`:grep`/`:find` 在 `..` 行按当前目录只读检索、粘贴冲突交互式重命名、标签栏与 Docker 列表/预览/状态栏持续收敛。
- **命令输入与平台覆盖**：命令补全接入 fish 历史与三语言参数候选、`Ctrl-Enter` 直接执行候选、`rvifm init` 输出 `jr` 函数；Android/Termux 原生 PIE 归档与跨平台测试夹具修正。
- **发布渠道**：GitHub Release v1.8.0 四归档 + SHA256SUMS 与 crates.io 1.8.0 均已发布并校验；`bzip2-rs` 本地 fork 独立上线为 `rvifm-bzip2-rs 0.1.2`。

### 操作日志、远端交互与提示清理（2027-01-01）

- **MSGLOG**：`AppState` 进程内 `MessageLog` 环形缓冲（默认 100、上限 1000，连续重复去重与高频进度折叠，退出清空且绝不落盘）；`StatusMessageState::tick` 单点采集；`:messages [clear]` 打开复用 `PreviewNav` 与 `render_view_box` 的只读日志视图，支持搜索、`v` 选区、`y`/`yy`/鼠标拖选复制与 `MESSAGES` 状态栏映射。
- **FIX-REMOTE-UX-1/2**：内联连接成功/失败/取消及时清 `msg`，避免残留提示；`:remote` 列表 `G`/`Ngg`/`NG` 跳转与连接提示收口，远端 VFS `../` 首行 `l`/Enter 在根退出服务器；表单去多余空行、细灰线按显示宽度封口、Insert 反显光标处字符与两行保存目标合并单元格。
- **FIX-DD-MSG-1 / FIX-ATTRS-PROGRESS-1**：本地可恢复单 `dd` 显示「已删除 <name>（u 撤销）」3 秒提示（`DD`、远端、`:tag delete` 文案不变）；后台元数据补齐仅当有挂起 `:sort` 时显示进度与完成提示，常规加载静默补齐。
- **REL-CI-FIX**：修复 Windows CI 两项跨平台测试夹具（标题栏含大写 `N` 时 CurSearch 底色误命中；Windows 禁用 `:` 目录名导致 MTP 测试创建目录失败），不改产品行为。

### 远端列表、手机连接与界面清理（2026-12-31）

- **REMOTE-LIST / REMOTE-UX**：`:remote` 无参进入可导航/可编辑的远端列表，合并 `remotes.toml`、`~/.ssh/config` Host、`temp` 临时连接；名称/来源/IP 列、`S` 排序、`/`/`=` 仅可见列搜索过滤、居中 Normal/Insert 分层表单、`yy`/`yf`/`p`/`e`/`d`/`dd`/`u` 与内联连接过渡；`:remote user@ip` 临时连接可提升为持久配置。
- **PHONE-REMOTE**：远端列表新增 `adb`（`adb devices` 自动发现，`AdbFs` 实现 `RemoteFs`，默认 `/sdcard`，支持 `adb push` 写入与 trash 撤销；scrcpy / 无线 adb 设备同理）与 `mtp`（Linux GVfs `mtp:host=*` 挂载点自动发现友好别名，直接进入物理目录）两来源；`remotes.toml` 支持 `protocol = "adb"|"mtp"` 与 `adb://`/`mtp://` 复制链接；来源排序 `toml < ssh < temp < adb < mtp`。
- **I18N-CMD / I18N-LANG-ARGS / I18N-TRANSLATE**：新增 `:lang [zh-CN|en-US|auto]` 热切换与 `locale.toml` 持久化，移除 `[ui] language`；S4 参数候选含三语言及描述；`en-US` tutor 资源全量补齐 14 模块与 154 项，7 份 `*.en.md` 派生文档按最新代码与文档进度对齐。
- **SORT-HINT-CLEAN / MSG-TTL / GREP-PARENT-1**：移除中段常驻 `[sort: ...]`、右段按焦点栏显示紧凑多字段排序；瞬时提示约 3 秒自动消失且焦点/标签切换即清；`..` 行放行只读 `:grep` / `:find`（仅检索当前目录）。

### 多语言与向导覆盖（2026-12-31）

- **I18N-RT 运行时多语言**：引入 `rust-i18n =4.2.4`（MIT，纯 Rust 编译期 codegen）与 `locales/<域>.<语言>.toml` 资源；`[ui] language` > `LC_ALL`/`LANG` > `zh-CN`，缺译回退中文、不显示裸 key、不 panic；UI 最小集 23 键与 tutor 14 模块名/说明、`tutor_meta`/`core_nav` 全部条目正文及引导文案英译，其它 tutor 条目按需追加资源键即可补全；状态栏模式名与修仙境界名不翻译。
- **TUTOR-COVER 向导全面对齐**：对照六份契约审计并补 20 条、更新 5 条过时描述；14 模块 129 → 149 项，命令覆盖 61/67（91.0%）→ 63/67（94.0%），补 `:docker`/`:thumbs` 教学；稳定 ID、判定逻辑、进度持久化与 11 段境界体系不变。
- **I18N-NAV / I18N-EXPAND**：`README.md` / `README.en.md` 顶部添加中英双语导航；中文用户文档与代码同步对齐后提供双语贡献者入口与派生英译（英译本不作为验收依据，中文为唯一事实源）。
- **I18N-AUDIT**：修正帮助页与文档计数（149 项、23 键、15/134 英译覆盖）；补 `tutor_mode_names` 英译；语言可用性改由编译嵌入资源列表检测并加 `build.rs` 监听 `locales/`；更新英文基线并扩展 R16（help 计数与基线 hash 校验）。

### 命令输入、fish 历史与 Android/Termux（2026-12-30 ~ 31）

- **CMD-UX-A/B1/B2/B3**：`AppState` 命令分数内存快照（消除每键 redb 重放）；S4 `Enter` 无参数候选直接执行原文、`Ctrl-Enter` 直接执行；解析 `~/.local/share/fish/fish_history` 并接入 `rvifm cmd` 与 TUI 补全；`rvifm init` 输出 `jr` 函数并对已绑定 `Ctrl-T`/`Ctrl-R` 做冲突提示；`rvifm cmd` 交互态 `M`/`Ctrl-R` 切 frecency ↔ 时间倒序。
- **ANDROID-TERMUX-1**：release CI 新增 `aarch64-linux-android`（NDK API 24+ PIE / 16KB 页对齐）发布目标与第四归档；Android/Termux 默认直接 halfblocks（显式 `RVIFM_IMAGE_PROTOCOL_QUERY=1` 可开启查询）；README/GUIDE/help 记录旧版 musl 归档的 `qemu-aarch64` wrapper 用法。

## [1.7.0] - 2026-12-25

### 本版概览（2026-11-28 ~ 2026-12-25）

- **Docker 容器 VFS**：`:docker` 容器列表与容器内浏览、只读详情/stats 预览、日志与 shell、文本编辑与双向复制（可撤销）、容器写操作边界与条目数上限；容器列表焦点/搜索/过滤/对侧预览/粘贴定位持续收敛。
- **归档与预览**：`.AppImage` 类型 2 只读 VFS、`.deb` 后台子区间索引、归档内成员预览恢复、1980 DOS 哨兵与 zip mtime/mode 元数据保真、创建/解压保留 mtime 与 Unix 权限、双栏索引进度与队列提示；移除 `.deb` 固定大小上限。
- **界面与交互**：弹出界面不遮挡原内容 + 圆角焦点边框、`:help` 视图与 Vim 导航对齐、右键聚焦与菜单取源、状态栏多键前缀显示、数字前缀与视口 sticky 统一、预览最大化与待决键全局处理、会话恢复后排序生效、`:recent` 收敛为 `o` 面板 `M` 排序模式。
- **跨平台测试夹具**：修复 Windows 路径期望/目录 mtime/zip Unix system 与 macOS 长临时路径标题断言，恢复双平台 CI。

### UX-FIX-1220（2026-12-21，未发版）

- 新增 `.AppImage`（类型 2：ELF 运行时 + 追加 SquashFS）只读 VFS 浏览：纯 Rust `fs-squashfs`（`pure-zstd`，无 C binding）随机访问；按 ELF section header 计算追加 SquashFS 偏移并校验 `hsqs`，列表/读取/元数据/流式落盘与 64MB 读取护栏对齐既有归档；类型 1（已废弃 ISO 9660/zisofs）与损坏/非 AppImage 给可读错误。
- 归档/会话/状态栏修正：`.deb` 放宽成员上限并改为 `data.tar.*` 子区间后台索引/进度/持久化缓存；会话恢复左右 pane 滚动视口；右栏默认排序指示 `name↑`；流式 tar 索引规范化 `./` 前缀；`yyp`/`:extract` 归档成员流式解压突破 64MB 内存护栏；索引进度轮询先于绘制并强制刷新完成列表。

### UX-FIX-1219（2026-12-19，未发版）

- `dd`/`DD`/右键/`:tag delete` 删除物理文件或目录成功后同步移除 frecency 中对应 `dir`/`file` 记录（目录递归清理子树，保留 `cmd` topic），撤销删除（`u`）时恢复被移除记录。
- 移除 TUI `:keyword` 命令、命令补全与向导教学；路径书签统一走 `:bmark`/`:bmarks`/`:bmgo`/`:delbmarks` 与 `m<char>`/`'<char>`（CLI `rvifm record --keyword` 与 shell `M <kw>` 保留）。
- `o` frecency 面板、`O`/`:find` 结果及外部 frecency 选择器路径名称按目录列表同源类型着色；查询命中仍黄底黑字，未命中片段保留类型色。
- 目录列表 Normal `Esc` 清除已提交 `/` 搜索高亮与计数；`:view`/frecency 预览内已提交搜索 `Esc` 先清除查询高亮并保留预览，再按 `Esc` 关闭/返回。
- 外部 `rvifm pick`/`list --interactive` 改用固定弹窗区域叠加（不切备用屏），边框外保留调用方终端内容，退出仅清理弹窗区域；预览路径标题与左侧 frecency 标题同行对齐。`:file` 菜单仅清/绘制自身浮窗，边框外保留 rvifm 原界面。
- 有索引/成员后归档预览不再重复「归档 <路径>（N 项，只读）」头行（无索引仍显示 METADATA）；未知/未匹配类型（如无扩展 ELF 二进制）仅显示 METADATA 面板，不再按文本/hex 渲染，`w`/`:view` 默认不自动 hex（显式 `:binary`/`:hex` 保留）。
- 鼠标滚轮按指针所在区域滚动：目录左/右栏各滚所在栏光标（不论焦点）、预览区滚预览内容（按行钳制），LiveFind 与 frecency 面板区分列表/预览；指针不在可滚区域时回退焦点区域。

### UX-FIX-1218（2026-12-18，未发版）

- 外部 `rvifm pick` / `list --interactive`：`w` 切换预览不再在状态栏写“已打开/已关闭预览”；新增 `[frecency] pick_preview`（默认 `true`）控制初次打开是否显示预览；预览改为与 TUI 同源的路径标题+圆角方框（图像走 ImageEngine、文本同源渲染、归档/Office/PDF 仅显示元数据不再阻塞高亮）；外部列表/选择器/非交互 pick 与 TUI `o` 共用 `filter_jump`/`grade_for_multi` 分级（keyword 优先、多词最后词定最后路径段档位、乱序降级）；TUI frecency 与外部选择器分数统一显示 4 位小数。
- `:file` 对齐 vifm：改为当前条目文件关联程序菜单（系统 opener + 命中 `[open]`/`[opener]` 规则），支持 `j/k/Enter` 选择、`Esc` 关闭与 `:file <arg>` 按名称/描述首部直接执行；`Ctrl-G`（与右键 Info）继续显示文件详情。
- 预览与元数据：METADATA 面板去掉首行 basename/徽标，路径仅在标题栏放不下时显示，Owner 显示实际属主；未索引压缩文件同样显示 METADATA 面板。二进制文件 `w` 不再自动进入 hex，新增 `:binary`/`:hex` 显式打开 hex 完整视图。PDF 默认 `pdf_prefer_image = true` 优先视觉页（S1 后台渲染、无需先 Tab，保留 `false` 回退文本优先）。预览区获焦时鼠标滚轮滚动预览内容而不移动列表光标。
- 列表与搜索：lazy 元数据同时补齐左右两栏（非焦点栏大小/日期列不再缺失）；Esc 清除类型/`=` 过滤后按条目名保留高亮与视口位置；本地 `:grep` 改为后台工作线程流式搜索（退出可协作停止，完成后状态栏更新结果数，保持范围/单文件上限/跳过二进制/截断语义）。
- 归档 VFS 与解压：zip 1980 默认哨兵视为无时间，7z/rar 读取已有时间与 Unix 权限，目录元数据一并保留；`:extract`（含后台作业）与归档内 `yy`→`p/P` 落盘后恢复文件/目录 mtime 与 Unix 权限/可执行位，格式未存则跳过不伪造。

### FIX-BMARK-TAG（2026-12-18，未发版）

- 写入新的 `m<char>` / `:bmark` / `:keyword` 路径标记时清除旧路径上的同 keyword：不再依赖分数在多个 holder 间竞争，`'<char>` / `:bmgo` 指向最新标记（旧条目的分数与访问历史保留；`:cmdmark` 命令书签独立不受影响）。同时修正 keyword 元数据不推进类型时钟及 compaction 保留 keyword/墓碑语义。
- `:bmark <tag>` 与 `m<char>` 统一目标语义：`..` 行记录当前目录，否则记录光标指向的目录或文件（分别写 dir/file topic）；命令语法收缩为单 tag，多 tag 明确报错（同步 help/GUIDE）。
- 路径书签命令 `:bmarks` / `:bmgo` / `:delbmarks` / `'<char>` 只处理目录/文件书签，不再混入或删除 `:cmdmark` 命令书签；`:delbmarks! <path...>` 支持 `~`、相对焦点 pane 路径、`..`/反斜杠归一化（并兼容 `:delbmarks ! <path...>` 写法）。
- 修复右栏焦点 `:tag delete` 误用左栏标记判空的问题；`:tag copy` / `:tag move` 后台作业完成后清空来源 pane 的标记（另一 pane 保留）；右栏焦点 `'<char>` / `:bmgo` 跳转不再污染左栏目录历史。

### IMGUX-FIX4（2026-12-18，未发版）

- 修复网格 `Enter` 打开当前图片后焦点切回文件列表的问题：现在进入普通图片预览并保持预览区焦点（S2、`view` 键位表），再次 `Enter` 可回到网格并定位当前图，方便连续在预览与网格间往返导航。
- 修复网格切换应用返回后卡顿/缩略图消失需重渲染的问题：缩略图已编码协议按路径/矩形/尺度/协议缓存，焦点返回全量重绘与 `j/k/h/l` 焦点移动直接渲染缓存协议，不再每帧克隆解码图或重新编码全部可见缩略图。
- 网格焦点高亮改为仅文件名下部高亮：取消外侧阴影和反显，焦点文件名使用主题焦点色（`focused_border`）加粗+下划线，与主题统一。

### IMGUX-FIX3（2026-12-18，未发版）

- 复杂/高彩大图的 Sixel 载荷超过 900KB 时不再直接回退 halfblocks：先基于已解码图像尺寸自动等比缩小预览矩形并重新编码 Sixel（目标 850KB 余量，最小比例 0.10，最多 6 次），保持居中/宽高比且不重新解码文件；仅耗尽仍超限才最后回退 halfblocks。普通小图几何不变，图片/PDF 视觉页共用。
- 缩略图网格焦点格新增外侧阴影高亮（右侧 `▌` + 底部 `▀`，DarkGray；仅 gap 文本单元格绘制，不重编码缩略图），保留文件名反显/加粗；网格激活时标题/边框高亮、左右目录栏不显示焦点样式。
- 修复退出网格后再次 `w` 仍显示旧网格的问题：S4 `w` 关闭预览并清 `thumb_grid`/缩略图加载代次，`Esc`/`:thumbs` 退出网格也清理；关闭预览后再次 `w` 显示当前文件预览。
- 修复网格按键被对侧列表/右栏焦点截获的问题：S4 按键在列表/右栏焦点路由、计数与前缀序列之前处理，独立于列表焦点；`h/l` 左右、`j/k` 上下支持首尾/首末行循环遍历（末行不足列落到该行最后一项），并保持焦点行可见。

### MD-CHECKBOX（2026-12-18，未发版）

- 修复 Markdown 预览中任务列表项 `- [x]` 显示为 `[✓]` 而表格单元格里的 `[x]`/`[X]` 仍是普通文本的问题：渲染前仅规范化 GFM 表格行（单元格内联代码之外）的独立 `[x]`/`[X]` 为 `[✓]`，`[ ]` 保持；围栏代码块、单元格内联代码、普通段落不变。

### IMGUX-FIX2（2026-12-18，未发版）

- 修复复杂/高彩图片（如 `diff.png`、`D810...jpg`）在 tmux 下按 `w` 空白的问题：tmux 3.4 对单条 DCS 有 1 MiB 输入缓冲上限，超高 Sixel 载荷会被丢弃；现 Sixel 后台编码结果超过 900KB 时当前图片自动回退 halfblocks（相同物理 cell 尺度与居中/适配几何），普通图片仍优先 Sixel。
- 缩略图网格改为紧凑布局：单元格 14×10（图 9 行 + 文件名 1 行，gap 1），缩略图解码上限提高到 512px 并允许在格内等比放大填充，缩略图与文件名/相邻行列间距明显缩小；普通大图预览仍保持小图不放大居中。
- 缩略图改为后台异步加载：进入网格或滚动露出新格时，缺失格显示盲文 spinner + `加载中…` 过渡（`animations=false`/`NO_COLOR` 静态 `[⋯] 加载中…`），按 `PreviewSlot` 限流解码并写回缓存，结果到达触发重绘；离开/重进网格丢弃旧代次结果，不再在渲染线程同步解码卡住 UI。

### IMGUX-FIX（2026-12-18，未发版）

- 修复静态 WebP（VP8/VP8L，如 `01.webp`）按 `w` 报「图片解码失败，稍后重试…」而缩略图正常的问题：静态 WebP 的页/帧探测为 1 时回退 image crate 静态解码，动画解码仅用于真正的动画帧；同步修复缩略图/全屏预览解码不同源。
- 修复图片预览偶发长时间不加载/空白、按上下键后才出现的问题：图片结果先校验 generation 再清 `image_pending`，旧代次预取不得清掉新主任务 pending；主任务命中在途预取时直接提升而不重复解码；当前代次主结果必触发重绘（不被 idle skip 吞掉），纯相邻预取不强制重绘。
- 缩略图网格改为无边框表格视图：去除单元格边框，每格上方为固定同尺寸缩略图区、下方 1 行居中文件名（超宽截断，焦点文件名反显/加粗）；所有完整可见格统一尺寸（不再裁剪末列/末行导致最后一个缩略图偏小）；焦点行超出可视行时自动垂直滚动保持可见，标题显示 `i/N`。

### IMGUX（2026-12-18，未发版）

- 图片预览新增 `.tif`/`.tiff`（TIFF）支持与多页 TIFF/GIF/WebP 手动逐帧翻页；多页图片与 PDF 在预览焦点统一使用 `J`/`.`/`]` 下一页、`K`/`,`/`[` 上一页（`N` 前缀跳页，`[`/`]` 保留 PDF 兼容），`n`/`N` 继续用于搜索匹配；状态栏显示 `页 p/N` 与 `图片 i/N`。
- S2 图片预览新增序列导航（`j/k/h/l`/方向键/`N` 前缀/`gg`/`G`，沿用 S1 列表排序过滤并同步列表光标），`Enter` 进入 `:thumbs` 缩略图网格并定位当前图，网格 `Enter` 返回预览并同步光标；`:thumbs` 同样定位当前图。
- 图片解码结果改为 `(路径, 页/帧)` LRU 缓存（容量 4）；仅在预览开启、当前图片稳定解码后于空闲槽位预取相邻一张图片，快速滚动/防抖期不预取，预取不阻塞空闲。
- 预览焦点下图片/PDF 按 `O` 使用既有 `[open]`/`[opener]` 分层与系统 opener 打开当前文件并记录 file open。

### PERF-IMG-LOAD（2026-12-18，未发版）

- 优化 debug/dev 构建的图片预览加载速度：`Cargo.toml` dev profile 将 rvifm 设为 `opt-level=1 + debug=1`（规避 rustc 1.100.1 在巨大 crate + opt1 + 完整 DWARF 的 LLVM 栈溢出，保留行号与调试断言），并将图片/PDF/Sixel 预览重依赖（`image`/`zune-jpeg`/`png`/`image-webp`/`fast_image_resize`/`ratatui-image`/`icy_sixel`/`quantette`/`pdf-inspector` 等）设为 `opt-level=2`；其余依赖保持 `opt-level=0`，release profile 不变。
- 同 pty（fake Sixel）复测：debug 512 PNG 小图 1.20s → 0.21s，2538×3484 JPEG 大图 7.57s → 1.27s；release 对照约 0.21s/0.32s。真实 foot+tmux+byobu 需重启新 debug 二进制后人工复测，追求最低延迟可直接使用 `target/release/rvifm`。

### FIX-21（2026-12-18，未发版）

- 修复 foot 1.16.2（HiDPI/Wayland 缩放）+ tmux/byobu 下图片预览约 2× 偏大的问题：单元格几何与协议编码改用终端实际物理 cell 像素（优先 `crossterm::terminal::window_size()` 的 `TIOCGWINSZ`，不可用/不合理时回退 Picker 查询值）；Picker 查询值仍用于协议探测且保留 Sixel/Kitty/iTerm2/halfblocks 类型。
- 终端字号/显示缩放触发 `Event::Resize` 且 cell 像素尺度变化时，刷新尺度并失效图片/PDF 协议缓存后重编码，保证小图不放大居中、大图等比适配视口。

### NARROW-LAYOUT（2026-12-18，未发版）

- 窄屏（`< [ui] narrow_threshold`）默认保持双栏，每个 pane 仅显示文件名与图标（隐藏大小/日期/权限/git/状态列）；`narrow_list_mode = "detail"` 时第二行仍显示大小/日期。
- 单栏保留为选项：`[ui] layout = "single"`（窄屏/宽屏通用），或按 `zl` 在单栏/双栏间切换并写回 `config.toml` 的 `[ui] layout`（保留其它配置与注释）；单栏下标题显示 `[左]`/`[右]` 与焦点 pane 投影，双栏不显示侧别前缀。

### FIX-20（2026-12-18，未发版）

- 修复旧 `[ui]` 配置缺少 `narrow_threshold` / `narrow_list_mode` 时分别解析为 `0` / 空串，导致窄屏自动单栏失效的问题；缺省现在回落 `80` / `filename`，显式 `narrow_threshold = 0` 仍可禁用自动单栏。

### FIX-EXEC（2026-12-11，未发版）

- `h` 返回后不再「重置」排序或让高亮跳位：`lazy_attrs`（默认）下重载条目后按 size/mtime 排序前先补齐元数据，mtime 降序等排序在反复 `l`/`h` 导航后保持，来源条目高亮不变。
- 归档索引角标契约变更：**未索引不再显示 `○`**（减少噪音与列宽偏移）；角标移到行尾、不占用文件名与日期列宽度，带/不带角标的条目对齐。
- 索引中的 tar.gz 等流式归档：`..` 行盲文 spinner 随帧转动，成员列表随索引推进实时追加，索引完成后列表自动完整刷新（无需退出重进）。
- 超长**目录**名的日期列不再右移一列（目录尾部 `/` 计入名称预算）。
- 可执行文件颜色确认：颜色来源为主题 `ft_exec`（缺失回落绿色），默认主题链路完好；保持主题跟随。
- 确认项：非焦点栏同样显示大小/日期列（非渲染遗漏）；tar.bz2 首次进入慢属设计（全量解码扫描，BZ2-PERF 缓存已落地，无后台索引/进度），同会话缓存后不重扫。

### FOCUS-IME（2026-12-11，未发版）

- 修复 tmux / byobu 下即使 `focus-events=on`，rvifm 仍是焦点 pane 但外层窗口已失焦时仍把中文输入法强制切回英文的问题。复用器转发的焦点事件现在只作提示，必须再用 X11 活动窗口佐证才做后台切换；`xprop` 缺失 / Wayland 等无法判定时保守不强制。
- 复用器内的 `FocusGained` 不再直接触发切英文（它可能只是 pane 切换）；原生终端、模式边界（Normal `Esc` / 启动 / 离开输入态）以及 `probe=always|off` 行为不变。
- `rvifm doctor` 新增「焦点判定策略」与「focused 探测状态」两行，便于确认当前是「事件优先」还是「需 X11 佐证」。

### FOCUS（2026-12-11，未发版）

- tmux / screen 焦点事件检测：`probe=focused` 在 tmux 内启动后只读查询 `focus-events`（200ms 超时），`on` 正常启用，`off` / 查询失败 / 在 screen 内时优雅降级，回退到不依赖焦点事件的探测（保留模式边界切换）。
- 降级时在状态栏给一次性非阻塞提示，给出在 `~/.tmux.conf` 写入 `set -g focus-events on` 并重新 attach 的手动配置方法；同一进程最多提示一次，不弹窗、不打断操作。
- `rvifm doctor` 增加 tmux `focus-events` 实际状态与完整提示文案（窄屏状态栏截断时可查）。rvifm 不执行 `tmux set`、不修改任何 tmux 配置，也不提供自动设置命令。

### ALIGN-VIEW（2026-12-07，未发版）

- 搜索结果视图焦点切换视觉对齐：焦点在列表时列表高亮、浏览区标题灰；Tab 后相反。状态栏模式名同步切换。
- 浏览区 `/` 搜索修复：普通匹配黄底、当前匹配加粗黄底（更醒目）；文本与 `.md` 预览走同一搜索实现；状态栏显示「当前匹配/总匹配」。
- 搜索列表鼠标：单击高亮、双击跳转；滚轮在浏览区滚动。
- 搜索列表多选 `v`/`t`/`J`/`K` 可用；`gg`/`G` 支持数字前缀（如 `5gg`）；多选后按 `d` 弹出确认对话框（复用目录列表确认组件，`j/k` 导航、滚动条、显示条目数）。

### FIND-UX（2026-12-07，未发版）

- Esc 取消过滤态：焦点在列表时按 Esc，类型过滤（`zd`/`zf`）与 `=` 过滤一并清除，回到全部。
- grep 文件层匹配数从圆圈背景色改为 accent 色高亮无背景（`图标 basename (N)`）。
- `O`/`:find` 交互统一：`O` 进 S1（输入 query），`Enter` 直接跳转高亮项并退出、`Esc` 进 S2 列表浏览；`:find <模式>` 直接进 S2。结果显示相对搜索起始目录的路径。
- `:find`/`O` 结果可删除（`dd`/`D`/`d` 进撤销栈，从结果移除）、`yy/yn/yf/yc` 复制路径/basename/全路径/内容；`:grep` 结果保持只读。批量删除 deferred。
- 搜索结果列表鼠标：单击高亮、双击跳转（与目录列表一致）。

### VIEW-GREP-UX（2026-12-07，未发版）

- 查看区新增 `:N` 行号跳转：焦点在查看区时输入 `:` 后跟数字与 Enter 跳到该行，越界跳末行并提示；不触发命令模式、不修改文件、不入撤销栈。grep 浏览区与 frecency 查看区复用同一行为。
- 目录列表新增类型过滤 `zd`（仅目录）/ `zf`（仅文件）：互斥 toggle，与 `=` 过滤叠加（先类型后模式），每 pane 独立；`zR` 重置时一并清除、`zM` 恢复；状态在左段模式名旁显示（`◀ NORMAL · 仅目录`）。`zf` 在 vifm 是文件名过滤，rvifm 定义为类型过滤（语义差异见 NOTES）。
- grep 结果视图分层渲染：文件层（图标 + 文件名 + 匹配数圆圈）+ 匹配行层（行号高亮 + 内容）；`zc` 切换折叠——折叠时仅文件层且文件名改显相对搜索根路径，展开时两层都显示。折叠模式 `j/k` 在文件间跳转、`yy` 复制路径；不折叠模式 `j/k` 在匹配行间跳转、`yy` 复制匹配行文本。
- grep 浏览区复用查看区导航：`Tab` 进入后 `j/k/gg/G/:N/n/N` 可用，`/` 只搜索当前内容不重新触发 grep；结果视图 `dd`/`D`/`d` 只读，提示「grep 结果只读，请退出后在目录列表操作」。

### IME-FOCUS（2026-12-06，未发版）

- 修复 tmux / byobu 下切到别的窗口后输入法仍被 rvifm 周期探测切回英文的问题：周期强制现在区分焦点三态（终端焦点事件 / X11 活动窗口比对 / 未知），焦点确认不了时不再做后台切换。
- 新增 `[ime] probe = "focused" | "always" | "off"`（默认 `focused`）：`focused` 只在确认 rvifm 所在终端是焦点窗口时后台切英文；`always` 保持旧行为；`off` 关闭周期探测。模式边界切换（进入 Normal、离开输入态、Normal 下 `Esc`、切回窗口、启动）不受影响。
- X11 比对依赖可选的 `xprop`，且只在确认当前输入法非英文时才执行；Wayland 或定位不到终端时视为焦点未知。
- `rvifm doctor` 新增 IME 诊断段（probe、输入法后端、tmux / screen、焦点事件通道、X11 判定），tmux / screen 内提示开启 `focus-events`。

### SEARCH-UX（2026-12-06，未发版）

- 搜索结果视图（`O` / `:find` / `:grep`）改为焦点栏内的结果面板：不再整屏覆盖，对侧目录保持可见，标签栏与状态栏照常；标题行与 frecency 搜索区同款（搜索态 `/`+query+光标+整行下划线，Normal 态 `Grep/Find - NORMAL - [...]`）。
- 列表行按目录列表的 `clip_name` 规则缩减；grep 行先缩路径、保住行号与部分内容。预览标题改为单行 `路径 · 预览`，去掉了外层 `查看:` 行。
- 面板内左键点击结果行移动光标并让预览跟随；点击对侧栏、预览区无操作，也不触发拖选与右键菜单。
- 修复 S2 按 `Esc` 无法退出搜索视图的问题（此前 Esc 被 Ctrl-C 分支的条件守卫吞掉）；搜索视图选中项接入与目录预览、frecency 面板同一条异步渲染链（Markdown / Office / PDF / 图片）。
- S2 / S3 不再响应 `:` 进入命令模式（状态栏提示已忽略，不保留 `:help` / `:q` 白名单）；默认键 `R` 直接进入交互式 `:replace`，搜索视图与 frecency 面板同一个键，keymap 可改绑，grep 结果内复用 grep pattern。

### SCOPE（2026-12-05，未发版）

- `:grep` 支持按选中范围检索：有 `t` 标记 / `v` 选区时只检索选中的条目（文件直接检索，目录递归其子目录）。此前选中被忽略，总是整目录递归——目录下有多个子项目时只能先 `cd` 进子目录再搜。
- `O` / `:find` 结果列表与 frecency 面板内 `:grep`：没有选中时检索列表里的全部文件条目（目录条目要选中才会递归）；在 `:grep` 结果列表里再执行 `:grep` 是一次新搜索。
- `:grep` 的结果提示带范围说明：`grep: 12 个结果（选中 3 项）`、`grep: 40 个结果（列表内 120 个文件，5 个目录未选中不递归）`；普通目录列表没有选中时提示不变。
- `:grep` 新增单文件大小上限 16 MiB（与 `:replace` 同值）：超过的文件不检索，提示里追加「跳过 N 个超过 16 MiB 的文件」。此前读文件没有上限，同步扫描遇到大日志会卡住界面。
- `:replace` 支持递归替换选中的目录：`t` 标记或 `v` 选区里的目录条目展开为其下的文件，口径与 `:find` / `:grep` 相同（尊重 `.gitignore` 与隐藏文件配置，不跟随符号链接）。此前选中的目录被直接跳过；没有被选中的目录条目（如 `=` 过滤出来的）照旧跳过，普通目录列表没有选中时仍提示先过滤或选择。
- 向导「搜索与过滤」模块新增一条「标记后 `:grep` 只检索选中项」（14 模块 128 项）。

### REL-8（2026-12-05，流程变更）

- 不再自动发版：GitHub Release 与 crates.io 发布都改为由维护者手动发起，任务清单清空后不再自动打 tag。
- GitHub Release 说明改为面向使用者的可读摘要（此前是自动生成的提交列表）；逐条变更仍以本文件为准。

### REPLACE（2026-12-05，未发版）

- 新增 `:replace` 交互式正则替换，作用于**当前列表中的文件条目**（`=` 过滤 / `v` 选区 / `t` 标记 / `:grep`·`:find`·`O` 结果 / frecency 面板）；普通目录列表提示「请先用 = 过滤或 v/t 选择文件」，不做整目录递归替换。
- 三种形式：`:replace /模式/替换/`；无参数依次提示「查找:」「替换为:」（非法正则输入行变红、`Enter` 不生效）；在 `:grep` 结果列表内无参数时复用 grep 模式、只替换结果中列出的行。替换文本支持 `$1` / `${name}`。
- 确认流程 `y`/`n`/`a`（二次确认）/`q`，状态栏进度 `替换 N/M · file:line · y/n/a/q`，对侧查看区定位到匹配行并高亮当前匹配处；不新增状态栏模式名。
- 会话级撤销：一次会话的全部替换作为一个单元入栈，`u` 一次整体还原；搜索结果列表（S2/S3）内可直接按 `u`，被移除的 grep 条目一并恢复。
- `:grep` 结果列表替换后刷新（不再匹配的条目移除、仍匹配的更新行内容）；搜索结果视图 S2/S3 内可直接按 `u` 撤销（SEARCH-UX-6 起 `:` 在搜索视图内屏蔽，替换入口改为默认键 `R`）。
- 目录、二进制、非 UTF-8、符号链接、远端、归档内成员、单个 > 16 MiB 的文件跳过并计数；总大小 > 128 MiB 拒绝执行。无默认快捷键（keymap `run = "replace"` 可绑定）。
- 命令行回归修复（本批次端到端冒烟发现，2026-12-03 命令行改动引入、未随版本发布）：带参数的内部命令行（`:grep foo`、`:cd x`、`:replace /a/b/`，以及参数面板填充参数之后）按 `Enter` 会被补全候选覆盖、参数丢失；现在直接执行输入行原文（COMMAND-CONTRACT §3.2/§3.5）。

### REPLACE-CONF（2026-12-05，未发版）

- `:replace` 确认流程新增 `u`：撤回本会话内最近一处已替换的匹配（恢复为待确认并写盘，光标回到该处，可连续撤回）；其间已跳过的匹配保持跳过，前进时自动越过已处理的匹配。
- `:replace` 确认流程新增 `l`：替换当前这一处并退出（同 Vim `:s//gc` 的 `l`）。提示行改为 `替换 N/M · file:line · y/n/l/a/q/u`。
- `:replace` 全部替换（`a`）改为内存里改完、每个文件写一次盘：此前逐处整文件重写，MB 级文件匹配稍多就会卡住界面数秒（release 实测 1 MiB × 500 处 = 6.3 秒）。某文件写失败时该文件本次全部待替换处计为失败，其余文件照常。
- 被撤回的匹配不算已替换：没有任何已替换匹配的文件不算被改，不入撤销栈。
- 确认流程对侧查看区的标题在栏宽不足时从左侧省略路径，文件名与「· 替换确认」始终可见（窄栏或长路径下此前会被裁掉）。

### FIX-18/19（2026-12-04，未发版）

- frecency：可视选择提示文案改为「d 批量删除」（与 M86-2 语义一致）；`g_pending` 泄漏修复——`g` 后按不动光标的键（v/w/d/y 等）不再残留 pending，消除「无 gg 返首」；`u` 批量恢复改走 `restore_entries`（单次事务），300 条恢复从约 22s 降到约 0.2s。
- 搜索视图浏览一致性（SEARCH-CONTRACT §4.1/§4.2）：`:find`/`O` 结果列表默认不显示对侧预览（`w` 开启、`Tab` 只切焦点，与目录列表/frecency 同模型）；`:grep` 默认显示预览（命中行上下文即结果主体）；预览 pane 边框随 `[ui] pane_borders`（默认无边框 + TopLine 式标题行），不再无条件带外边框。

### FIX-13/14（2026-12-04，未发版）

- JSON 家族（`.json` / `.jsonc` / `.json5`）按 `text/plain` 归类，默认 `text/*` 规则以 `edit_text`（vim）打开；自定义 `mime = "application/json"` 规则需改为 name glob。
- review 整改：验收章节号去重（新增规则由 harness 校验）、回归测试改用生产等价配置并按文件名定位条目。

### I18N 第一批（2026-12-03，未发版）

- `README.en.md` 头部加翻译基线注释（`Translated from README.md @ <hash>, version <x.y.z>`），中文 README 文档导航加英文入口。
- `scripts/doc_metrics.py` 输出版本号与英文档基线 hash；harness R16 扩展校验英文文档版本/过期统计/入口链接，英文档不进指标扫描。
- AGENTS.md 增「发布前检查（I18N）」：只输出滞后提醒、不自动翻译，翻译由用户手动发起。

### 审计整改（2026-12-03）

- 文档：向导计数 127→126、覆盖率 60/62（96.8%）；新增 `scripts/doc_metrics.py` 作为单一事实源。
- 门禁：`harness_check.py` 新增 R16（README/GUIDE 数字与实测一致），共十六条规则。
- 代码：`preview.rs` / `render.rs` 的 4 处守卫式 `date_format.unwrap()` 改为 `match` / `if let`。

### M117 图片预览解码触发与居中/等比缩放（仅提交代码，未授权 bump / tag / Release）

- 修复 `:view`/侧栏图片预览卡在「解码中」：完整渲染即启动后台解码，不再依赖预览焦点。
- 解码超过 5 秒显示超时提示，失败显示失败提示并在冷却后重试。
- 图片在预览区水平+垂直居中；小图不放大，大图按较小比例等比缩放、完整可见。

### M116 Markdown 预览裁掉文末链接引用块（仅提交代码，未授权 bump / tag / Release）

- 移除 mdcat 在文末追加的 `[n]: target` 链接目标列表，`G` 到末尾后最后一行是正文而非链接路径。

### M115 Markdown 查看器缓存命中行数校正（仅提交代码，未授权 bump / tag / Release）

- 修复预览窗格已缓存 md 后 `w` 打开查看器时行数取源文件行数的问题：`G`/`j` 现在按渲染样式行滚动，可到真正末行。

### M114 Markdown 大文件末屏滚动热修（仅提交代码，未授权 bump / tag / Release）

- 修复大 md 文件 G/j 停在文件中段：md 预览行数由后台渲染独占，不再被原始文本 Viewer 载荷覆盖。

### M112 命令补全布局与 Normal 增强（仅提交代码，未授权 bump / tag / Release）

- 补全改 fzf 式方框 + 顶部 `>` 输入框，取消 [EDIT]/[SEARCH]/[NORMAL] 提示，高度不超过半屏。
- ↑/↓ 直接导航候选；Normal 态 `v` 可视选择；外部命令 dd 两段确认、u 恢复。

### M111 md 预览与 frecency 显示/导航复核（仅提交代码，未授权 bump / tag / Release）

- MD 预览按实际宽度换行、行数同步不再被 generation 漂移丢弃并清 pending，G 到末屏。
- frecency 选中行得分不再黑块；预览 j/k 滚动内容、Ctrl+J/K 切条目、`/` 搜索、n/N 命中跳转与 `:view` 对齐。

### M110 目录 git 状态轻量聚合（仅提交代码，未授权 bump / tag / Release）

- 文件列表目录条目显示 `M{count}` 聚合徽标，数据仅来自当前目录 `git status` 首段聚合（无递归 git 查询）。

### M109 移除内建 :diff（仅提交代码，未授权 bump / tag / Release）

- 全删 diff overlay（`gitdiff.rs`、渲染/键位/会话/`GitOp` 写键、`similar` 依赖）；保留 git 状态列、分支摘要与 `:log`/`:blame`/`:stash`/`:branch`/`gi` 只读基础。
- 专业 git 操作继续由 `gi`/`:gi` 外部工具承载；历史 M69/M70/M71/M82/M106 标记为「已被 M109 取代」。

### M108 图片预览场景分流（仅提交代码，未授权 bump / tag / Release）

- `:view` 图片直接进入全量渲染（不再显示「仅元数据」快速态）；frecency 未聚焦预览仍先显示元数据，进入预览区后再加载图像，保留快速导航性能。

### M107 Markdown 预览与 frecency 体验复核（仅提交代码，未授权 bump / tag / Release）

- MD 渲染完成时同步查看器行数（G 到末屏）；frecency 预览也发起异步 md 渲染，消除常驻「渲染中」。
- 搜索标题沿用高亮背景与全宽下划线，Normal 标题显示 filter；得分列预留固定宽度不被长路径挤掉。
- Tab 仅在预览打开时切换焦点；删除/移除书签统一红框弹出确认；Normal 模式严格拦截非导航键，仅 `/` 进入搜索。

### M106 git diff 体验修复（仅提交代码，未授权 bump / tag / Release）

- diff 文件列表标题显示项目名与分支；补丁 `/` 搜索命中高亮并保留增删配色，n/N 按实际渲染宽度跳转。
- 双栏对照 Esc/q 分层退出；全屏导航作用于补丁并缓存行数/hunk 起点消除卡顿；`=` 完整文件视图保留差异行红绿高亮。

### M105 frecency 面板与记录修复（仅提交代码，未授权 bump / tag / Release）

- 焦点/预览区完整覆盖，对侧原面板保留；标题栏单行样式化为输入框（下划线表示输入态），移除底部 3 行输入框。
- 首条得分反显可读；`w` 预览聚焦时 `j/k` 移动列表光标、`Ctrl+J/K` 滚预览。
- 多选删除焦点落在被删条目下方，单删/多选统一删除机制。
- 命中 opener 规则的文件打开也记录访问（`o` 与重启后均可检索）；`r` 的确认提示显示在状态行。

## [1.6.0] - 2026-11-28

### M86–M104 汇总（GitHub Release + crates.io 双渠道）

- 传输引擎流式化与内存护栏；目录异步加载 + 100k 首屏 450.97ms；运维深度（du/dup/checksum/sync/extract）；Git 扩展与 doctor/undolist/split/join。
- Markdown 预览（pulldown-cmark-mdcat）、轻量扩展点（commands/providers/statusline/hooks）、frecency 成功后异步记录；Termux/窄屏与 tutor 窄屏适配。
- 可信度收口：supply-chain 绿、harness 入 CI、STATE 阶段上界规则；排序正确性回归修复；传输队列后台化；新命令 100% 可发现（14 模块 127 项）。

### M101–M104 可信度与可发现性收口（仅提交代码，发布口径见下方用户决策）

- supply-chain 修复：unicodeit 0.2.2 的 LPPL-1.3c 精确豁免；harness 接入 CI 并注入 main CI 结论；STATE 阶段上界规则 R13；README/GUIDE 安装口径统一为 Release 归档。
- lazy_attrs 下 size/mtime 排序前补齐全部元数据，新增全量 stat + 排序 bench 基线（1.48s）。
- SFTP 传输队列后台化（共享 actor 句柄 + worker + 字节进度 + 3 次重试）。
- 7 条新命令进入补全/help/GUIDE/向导，doctor 补文档；向导覆盖率按全命令口径 100%（14 模块 127 项）。

### M100 tutor 窄屏显示适配（仅提交代码，不触发版本 bump / tag / GitHub Release）

- `:tutor` 在 <80 列下对话框全宽、列表省略描述、短提示；Session 面板单列并把计数并入底部提示行；宽屏布局不变。

### M99 Termux / 窄屏适配（仅提交代码，不触发版本 bump / tag / GitHub Release）

- 宽度断点自动单栏 + 焦点侧标识；窄屏 filename/detail 列表密度；极小终端提示；图标纯文本降级；Termux `termux-open` 可选 opener 示例。

### M98 轻量扩展点 + 钩子化记录（仅提交代码，不触发版本 bump / tag / GitHub Release）

- 移除 `:theme`，统一 `:colorscheme`（分组列出、切换、`--save` 持久化）。
- `[commands]`/`[preview] providers`/`[ui] statusline_cmd`/`[hooks]`/TOML 配置包五个扩展点，全部外部进程 + JSON，无脚本执行。
- 钩子事件总线：pre 可取消（200ms 超时）、post 异步；frecency 文件访问改为成功后异步写入 + 退出 flush，`pick` 仍只读。

## 行为变更（M95 起登记）

- `V`（原与 `v` 同实现的行可视）在 M86-7 移除；统一用 `v` 进入可视选择，visual 内 `t` 提交为持久标记（M89）。
- `Space` 保持 vifm 语义（切焦点 pane），不用于标记；标记用 `t` 或 `J`/`K`（M89）。
- 焦点样式在 M73→M80→M81 经历过反复；当前口径：非焦点白字无背景、焦点白底反色，预览标题栏与 `:diff` 同源边框（M81）。

> 安装口径：crates.io 停在 1.0.0（用户决策不发布），README/GUIDE 已显式标注版本滞后；
> 最新功能请下载 GitHub Release 归档。本版本不 bump、不打 tag、不新建 Release。

### M86 test.md 实测反馈批次（仅提交代码，不触发版本 bump / tag / GitHub Release）

- 预览：扩展文本类型覆盖 + lossy 解码去乱码；`:view` 标题改「路径 · 预览」，去掉无意义行数/截断提示。
- frecency：SEARCH 带边框输入框+闪烁光标；对侧面板保留；BackTab 失效；`w` 激活预览；`d` 多选删除/`dd` 当前条目；pick 单栏默认、`w` 双栏；`l`/Enter 前记录访问。
- git：`|` 全屏对照修复左半留白（patch 区回到文件栏起点）。
- tutor：去圆点与进度条、境界图标按级着色、提示入框底、焦点外框、分割线与左对齐标题、竖线分隔。
- archive：核实产物落对侧并显示目标路径；`t` 标记可见高亮 + `d`/`D` 批量删除；移除 `V`；粘贴冲突选项扩展。

### M88 长文件名省略策略（仅提交代码，不触发版本 bump / tag / GitHub Release）

- 按 Unicode 单元格宽度在名称列内以 `…` 中间省略，保留 `.pdf.md5`/`.tar.gz` 等尾部扩展链；大小/时间列不再被挤压。

### M89 多选模型统一（仅提交代码，不触发版本 bump / tag / GitHub Release）

- `v` 选连续区间、`t` 提交/翻转到持久标记并退出 visual；`J`/`K` 标记当前并移动，count 为 N+1；标记行与 v 选区共用背景样式，`N tagged` 计数保留。

### M87 命令补全对齐 fzf/frecency（仅提交代码，不触发版本 bump / tag / GitHub Release）

- `:` 直达补全（SEARCH/Normal 双模式），`!` 切外部命令源，实时过滤默认首项；↑↓/Ctrl+j/k 导航，移除 Tab；有匹配 Enter 填充 / Ctrl+Enter 执行，无匹配均执行输入内容；外部命令 Normal 态 dd/u；仅记录成功命令。

## [1.5.0] — 2026-11-27

> M47–M85 共 39 个批次随 **1.5.0** 发布。增量功能与修复：异步预览流水线、git `:diff` 浏览与写操作、tutor 全功能覆盖、frecency 对齐、焦点样式与归档 opener 修复、图片后台编码。crates.io 不发布（沿用用户决策，仍停 1.0.0）。人工终端项保持 deferred。

### M85 图片流水线

- resize+encode 移到后台 worker（ratatui-image `ThreadProtocol`），UI 线程不再每帧重复编码；图片解码用独立代次，避免被 viewer job 串扰，修复 pending 卡死。
- 预缩放显式 Nearest、最长边 1600；新增 `[preview] image_max_side` / `image_protocol_query` 配置（关闭协议查询直接 halfblocks，免去 2s 等待）。
- 磁盘已编码协议缓存暂缓（ratatui-image 不公开编码字节，见 NOTES）。

### M84 归档成员打开对齐

- 归档内文本成员 `l`/Enter 与物理文件同路径：`terminal_in_new_window` 时优先新终端窗口打开（起始目录取归档所在目录），否则挂起执行；打开完成后记录一次访问。

### M83 文本预览两段式消除

- 文本预览不再「快速截断→获焦全量」：始终视口渲染 + 始终语法高亮；`/` 查询改黄底叠加而不关闭高亮。
- 高亮/行缓存 key 含 mtime+size，内容变化即失效；行缓存改 `Arc`，每帧只拷贝可视行。
- `G` 定位末屏而非末行置顶；缺失文件预览首行只显示「文件不存在」。

### M82 git diff 体验

- 补丁与左右对照视图按路径做 syntect 语法高亮，统一视图与对照视图同源。
- `|` 切换全屏左右对照：文件列表让位，两个相邻 Block + 连续分隔线；增删行底色 + 词级差异高亮（纯 Rust `similar`）。
- `git diff` 上下文改为 `-U1`，可用 `[git] diff_context` 配置。

### M81 焦点样式细调

- 非焦点标签统一白字无背景、焦点标签白底反色；预览获焦时对侧标题栏按失焦显示；预览标题栏下方改完整方框，边框与 :diff 弹窗同源（失焦灰色）。

### M80 焦点样式重做

- 撤销 M73 的标签调暗与失焦固定灰底：焦点标签改用主题选中背景 + 反色文字；选中项背景同源，失焦侧更浅。
- 预览区改为与目录栏同源的标题栏 + U 型边框（左/右/下），边框与标题同色，焦点仅改明暗，不再叠加蓝色第二层框。

### M79 git 状态列缓存失效修复

- git 写操作后统一清空状态缓存；目录状态缓存加 3 秒 TTL，外部终端提交后自动刷新，不再残留旧 M 标记。

### M77–M78 tutor 进度修正与默认行为修复

- 移除向导徽章，只保留修仙境界；进度条满宽作为文字背景；面板计数取完整模块持久化进度；入口只显示错题+未学习并保持编号。
- 新配置默认启用 vim 文本 opener（缺失回退系统 opener）；IME 补齐输入模式/保存恢复/鼠标与外部命令 suspend；并列命令帮助行拆分，内部命令不再显示「文件/路径」。

### M73–M76 界面、向导与 frecency 对齐

- 标签底色比路径行更深、失焦选中项浅灰底、预览焦点直接给现有边框上色（不叠加第二层框）。
- 向导长提示自动换行、对话框不再整帧清除；frecency `/` 保留查询、`c` 清空、书签不靠兜底混入、`v` 多选、输入框无边框。
- 新增 `rvifm maintenance clean-tmp` 清理 frecency 中 `/tmp/` 前缀记录（已清理 195 条，未删本地文件）；真实跳转写 record、`u` 同步恢复、行尾评分、`[preview] frecency_preview=false`（`w` 开启）。

### M72 :diff 实测修复

- 快捷键提示放回真正的状态栏，不再覆盖左右 pane 边框；打开 `:diff` 即异步加载当前文件补丁，过期 generation 结果不再把路径永久留在 pending；预览标题只显示路径与视图标记，状态消息仅进状态栏。

### M71 块级 hunk 丢弃

- `:diff` 补丁面板 `D` 对当前 hunk 做反向 `git apply -R`：先显示预览与确认，丢弃后按 `u` 可从原文备份立即恢复。
- 修复统一补丁解析器中多个 `@@` hunk 只保留最后一个的 bug。

### M70 Git 文件级写操作

- `:diff` overlay 内对齐 lazygit：`a` 暂存/取消暂存全部、`A` 修补提交、`d` 放弃文件、`c` 提交、`p` 拉取、`P` 推送；写操作弹确认并回显结果，完成后刷新 diff。
- 新增 `[git] confirm_destructive`（默认 true）。

### M69 :diff 只读 Git 差异浏览

- 新增 `:diff` overlay：左栏变更文件、右栏统一补丁/左右对照，复用 git CLI 零编译期依赖路线（自解析 `git diff`，不引第三方 diff 库）。
- 异步 worker + generation 防过期；j/k 逐行、J/K 跳 hunk、gg/G、`/`+n/N、`h/l`、`|` 对照、`=` 完整文件、`^w` 换行、Tab 切栏、Esc/q 退出；不写仓库，不替代 `gi`/`:gitui`。

### M66–M68 向导安全提示、沙箱与全面审计

- tutor_meta 前三条按「重要的事说三遍」提示真实操作风险，`Ctrl+Q` 明确 `:tutor` 可重进；14 个 TOML 统一「向导模式」。
- 新增跨平台向导沙箱 `temp_dir()/rvifm-tutor/{left,right}`，进入向导自动定位左右栏；沙箱操作不写 frecency、保留撤销栈、临时目录被清理时重建。
- README 修正 vifm `:view` 内建文本/目录预览事实与 14 模块 102 项数字；NOTES 映射表更新，harness 规则 9 校验过期数字/错误表述；修正 Windows 路径分隔符与 macOS 长路径过滤标记漂移。

### M65 境界起点改名与 CI 跨平台修复

- 境界第 0 级由「凡人」改为「入门」（能打开软件即算入门），符号 `○` 不变。
- 修复 Windows CI 测试编译：`m482` 的 POSIX 执行位测试加 `#[cfg(unix)]`；修正 macOS 4 处长临时路径导致的平台相关渲染断言。

### M64 向导修仙境界分级

- 向导新增 11 级修仙境界（入门 ○→真仙 ★）与初期/中期/后期/圆满小阶段，只在学习进度栏显示符号+中文；筑基绑定核心导航完成，真仙需 100% 且零错题。
- `tutor_meta`（向导用法）移到模块列表首位，首次打开先学使用方法。

### M63 其它预览增强

- 目录树预览按目录 mtime 缓存，不再每帧重扫；JSON 缩进 / Markdown 弱化标记的轻量结构化预览。
- 新增非默认 `pdf-rust` feature（`karet-pdf` 纯 Rust 栅格化）：文本提取仍先行，视觉路径优先纯 Rust；默认构建不含该依赖。二进制已有 hex dump，语义注释延后。

### M62 图片缩放与编码流水线

- 后台 worker 用 `fast_image_resize`（SIMD/Nearest，默认最快）把解码图预缩到 2048px 以内；UI 线程复用已编码协议缓存，不再每帧 resize+encode。

### M61 大文本视口虚拟化

- 新增 `memmap2` 视口读取器与 `[preview] virtual_text_threshold`（默认 1MiB）；超阈值本地文件不再整文件读取/内存驻留，只渲染视口行，聚焦不再触发全量加载。
- 高亮状态按路径跨帧复用（尽力而为，流畅优先）；远端 Location 不产生本地预览路径，保持仅元数据。

### M60 真异步预览架构

- 引入预览后台 worker + generation token：快速 j/k 的中间目标被丢弃，文本读取/hex 判定、图片解码、Office/归档/PDF 文本行解析均不在 UI 线程完成。
- UI 线程只做协议编码与文本高亮；PDF 视觉页因依赖 `Frame` 仍在 UI 线程（SIMPLIFIED）。
- 图片协议默认做一次带超时查询（tmux/screen 下也查），失败回退 halfblocks；`RVIFM_IMAGE_PROTOCOL_QUERY=0/false/off` 可显式关闭。

### M59 预览与归档 VFS 体验修复

- `rvifm pick` 文本预览与 TUI 查看器共用 `highlight::styled_lines`（同源语法高亮，仍纯只读）。
- 归档成员 `w` 预览恢复 j/k 滚动与 Tab 进/出（viewer 走临时副本路径）、语法高亮保留；`l`/Enter 改走 `[opener]`/`[open]` 分层而非硬编码系统 opener。
- 快速文本预览行数改为 `max(36, 视口+10)`；渲染 committed viewer 路径消除「先二进制后文本」闪现，缓存命中只克隆所需行；预览获焦蓝色边框。
- frecency `Tab` 固定进/出预览、`Shift+Tab` 切左右栏；`r` 改为两键确认仅清 bookmark/mark（保留条目与分数），`u` 连 keyword 恢复。

### M58 命令补全增强

- 补全浮层标题提示 `Space=选定到输入栏`，描述常显、输入即实时过滤；命令行 500ms 闪烁光标；Space 选定替换最后一个词。
- 修复 Tab 循环三处问题：尽量全显候选+滚动条、自动滚动使选中项可见、索引与描述同源；浮层不再固定 ≤40%/15 行。
- shell 历史补全与 frecency `cmd` 改为整行（含参数/路径），推翻 M50「仅命令名入库」边界；多行命令顶部预览；外部命令成功也显示返回码。
- 新增只读 `rvifm cmd [query]`（fzf Ctrl+R 同款）；`rvifm pick` 仍保持纯只读。

### M57 帮助外部入口收敛

- 移除 `rvifm help` 外部子命令；`:help` 只在应用内以不透明覆盖层打开（页内 `/` 搜索、Esc/q 返回），不再新开终端窗口。
- `[ui] help_in_new_window` 配置键保留以兼容旧配置，但不再生效。

### M56 向导模式

- tutor 统一更名为「向导模式」；首次无配置文件时自动进入；欢迎对话框占屏 80%（≤40×10 降级全屏），底部带边框进度状态栏显示模块/功能点/百分比。
- `/` 输入实时过滤、有记录模块仅显示错题且保持原编号、模块完成 `Enter` 回列表、100% 模块重入重置确认。
- 进度按稳定 ID 忽略未知/改名条目；NOTES 建立向导↔ACCEPTANCE 映射表并由 harness_check 规则 8 守护；🏅/🏆/⭐ 成就徽章在状态栏角落显示。

### M55 frecency 搜索态区分与实时递归查找

- frecency SEARCH 态标题改为焦点边框色+加粗，底部绘制带边框输入框 + 可见光标；列表保持无边框，NORMAL/SEARCH 明确区分。
- 新增 `O` 实时递归查找：后台线程流式扫描（复用 `:find` ignore 规则，深度 20/条目 5 万护栏），输入实时子串过滤、scanning 计数、`Enter` 定位选中（走 record）、`Esc` 退出；不写 redb、不替代 `:find`。

### M53 标签栏对齐、归档 VFS 预览与预览性能

- 标签显示 `[序号:焦点栏全路径]` 且随焦点切换；`:tabname` 与右栏活动项写入 session.toml，重启后保持（旧会话兼容）。
- 归档成员 `w` 预览、`l`/Enter 解临时只读副本交系统 opener；frecency NORMAL 全键位提示与 `r` 删记录。
- 文本快速预览 ≥36 行 + 行缓存；150ms 防抖跳过快速 j/k 的中间预览；tmux passthrough 下恢复 foot 原生图片协议；`.deb` 用 dpkg-deb -c 列成员。

### M52 预览布局策略反转

- `[preview] fixed_side` 默认改为 `false`，且只作用于 rvifm 内 `o`/`:j`/`:J` 的 frecency 模式；`:view` 恢复对侧预览（焦点左→右、焦点右→左），`rvifm pick` 恒左候选/右预览。已显式配置 `fixed_side = true` 的用户需手动移除才能回到默认对侧。
- 右栏能力审计：Normal 键位与冒号命令与左栏基本一致（焦点投影 + `focused_*` 分派），预览焦点 `Tab` 进出与侧别无关；全量文档一致性收尾。
- 稳定性：frecency 只读打开 redb 增加 10×20ms 有限重试，消除并行测试/双开实例偶发 `Database already open`。

### M51 用户实测批次 6

- IME：打开外部窗口/失焦期间暂停周期性切英文，避免干扰 vim 等程序的中文输入法；回焦或按键后恢复。
- 配置：默认 `edit_text` 改为 `vim %s`；`.vifm`/`.vim` 与 `LICENSE` 等无扩展名文本通过有界内容嗅探识别为 text/plain，走 vim 打开。
- 粘贴同名冲突弹窗补上 `y`/Enter、n/Esc、j/k 按键提示（与删除确认底栏一致）。
- 外窗：`s`/`:!`/`gi`/`:help` 新窗口前台激活，起始目录取焦点 pane（tmux 去 `-d` + `-c`；screen cd + next）。文本编辑类 opener 优先新窗口，`.md5` MIME 补齐，`.sh` 执行位文本优先。
- 浏览：右栏文件 `l`/Enter/再击走共享 opener；`v` 多选 `y` 写 yank 缓冲；粘贴冲突改阻塞式确认弹窗。
- 归档：成员粘贴剥离公共 inner 前缀（不重建上级目录）、目录递归解压、多选混合正确；`w` 预览可选外部 `unzip -Z1`/`tar -tf`/`7z l -ba` 快速列目录（4MB 输出护栏，缺工具回退内置）。
- 命令：`:archive` 无参直接执行（zip + `.zip` 名）、`-i` 交互；对话框任意字段回车执行、`Tab` 高亮当前字段、只清弹窗矩形。
- IME：Normal 模式 1s 周期切英文兜底；tutor 列表 `/` 搜索 / `d` 重置 / 仅错题 / 结束 Ctrl+N 回列表；删除确认真窗口化；`rvifm help` 改为可搜索/高亮查看器（无 TTY 回退纯文本）。

### M50 命令补全增强

- `:` 键入补全内部命令（名+描述，按 frecency 频率排序），`:!` 补全 shell 历史完整命令行；底部两列浮层 ≤40% 终端高，Tab 循环、Enter 执行。
- shell 历史读取默认开、增量记账；完整命令行仅内存候选，只有命令名进 frecency；不扫描 PATH、不做 execve 守护、不补参数。
- 新增 `open_external_command_line` Action（无默认键位，用户自定义）；`[command] quote_expansion` 开关让 `%d/%f/%F/%D` 自动加双引号。
- 测试隔离：单测不再调用真实系统 opener（避免残留 cosmic-edit 进程）；命令补全读 frecency 改只读句柄，避免并发测试锁冲突。
- 启动性能：debug 二进制 461M→152M（关闭依赖 debuginfo）；tmux/screen 内跳过阻塞的终端协议查询；shell 历史改单事务批量导入 + 字节偏移增量（首次 0.26s / 常规 0.18s）。诊断开关 `RVIFM_STARTUP_TRACE=1`。

### M49 用户实测批次 5

- 布局：frecency 与 `:view` 默认搜索/列表固定左侧、预览固定右侧（共享 `preview_layout_areas`）；`Tab` 仅切换预览焦点，位置不随焦点移动；`[preview] fixed_side = false` 恢复旧动态对侧（仅新会话生效）。**（此策略随后被 M52 反转：默认改为对侧预览，且开关仅作用于 frecency；历史条目保留供追溯。）**
- 命令/编辑：`:gi` 为主命令（`:gitui` 兼容别名）；`v` 多选 `D` 永久删除；`:extract` 显式目录条目解压出真实文件；列表左侧留白收窄为 1 空格。
- 预览：快速切换时图片/PDF 仅元数据、文本仅前 300 字；`Tab` 进入预览后全量加载。
- frecency：标题动态 `NORMAL/SEARCH` + `[filter]` 黄底高亮；SEARCH 提示方向键并支持 `Ctrl+J/K`；Esc 保留过滤；`dd` 删记录 / `u` 恢复 / `yf`·`yn`·`yc` / `gi`。

### M48 用户实测批次 4

- 外窗修复：新窗口起始目录先校验存在（失效时回退），避免 `getcwd() failed` 刷屏；`gi`/`:gitui` 非 git 仓库不再启动并循环提示。
- 外窗：`s`/`:!`/`gi`/`:help` 新窗口前台激活，起始目录取焦点 pane（tmux 去 `-d` + `-c`；screen cd + next）。文本编辑类 opener 优先新窗口，`.md5` MIME 补齐，`.sh` 执行位文本优先。
- 浏览：右栏文件 `l`/Enter/再击走共享 opener；`v` 多选 `y` 写 yank 缓冲；粘贴冲突改阻塞式确认弹窗。
- 归档：成员粘贴剥离公共 inner 前缀（不重建上级目录）、目录递归解压、多选混合正确；`w` 预览可选外部 `unzip -Z1`/`tar -tf`/`7z l -ba` 快速列目录（4MB 输出护栏，缺工具回退内置）。
- 命令：`:archive` 无参直接执行（zip + `.zip` 名）、`-i` 交互；对话框任意字段回车执行、`Tab` 高亮当前字段、只清弹窗矩形。
- IME：Normal 模式 1s 周期切英文兜底；tutor 列表 `/` 搜索 / `d` 重置 / 仅错题 / 结束 Ctrl+N 回列表；删除确认真窗口化；`rvifm help` 改为可搜索/高亮查看器（无 TTY 回退纯文本）。

### M47 用户实测批次 3

- 焦点化收尾：`=` glob 过滤作用于焦点 pane，状态从状态栏移入该栏顶部路径行、Esc 清除；`:archive` 源取焦点栏文件、产物落在对侧栏；`:extract` 源归档取焦点栏、缺省解压到对侧；批量选集、变量替换 `%d/%f/%F`、`:file`、marks、`:sort`、`:select`/`:unselect` 均按焦点栏分派。
- Frecency：`o`/`:j`/`:J` 面板去掉边框、背景/几何融合焦点栏，标题为「Frecency - 高频目录/文件搜索 - Normal 模式」，点击命中与渲染同源。
- 视觉：目录/归档成员预览图标按层级缩进；左右列表增加前导留白且整行高亮覆盖留白；右栏 `gg` 到顶部只高亮 `..` 行；左右栏 `v` 多选状态各自独立。
- IME：Linux 下切回终端窗口（FocusGained）与 Normal 模式按 `Esc` 防御性切英文，不覆盖已保存输入法状态、250ms 内重复触发节流；既有模式边界切换/恢复语义保留。
- 文档：README / GUIDE / 内置 help / tutor 条目同步。

## [1.4.0] — 2026-11-25

M46 用户实测批次 2（12 项，含 5 项"未真正修复"的回退真修复 + 配置/归档增强）：

- Linux Normal 模式自动切换英文输入状态，支持系统已有 IBus/Fcitx/Fcitx5 命令并恢复先前输入法状态；无需新增 Cargo/C 依赖，可用 `[ime]` 配置关闭或设置 IBus 英文 engine。

### M46 用户实测批次 2（缺陷真修复 + 配置/归档增强）

- 修复图片预览越界：原生协议图形不再溢出到窗口顶部，严格限制在预览窗格内。
- `/` 搜索高亮只作用于焦点 pane；右栏未搜索态整行背景与左栏一致；`h`→`l` 往返还原光标而非高亮 `..`。
- `:extract` 与归档 `yy`→`p` 解压后立即刷新目标栏；后台作业完成刷新左右双侧。
- 首次启动自动生成带注释的 `config.toml` 与 `keymap.example.toml`/`opener.example.toml`，不覆盖已有文件。
- `:help` 背景不透明、页内 `/` 搜索可用；tmux/screen 下新窗口打开（`[ui] help_in_new_window`），新增 `rvifm help` 子命令。
- 归档 `w` 预览按 (路径, mtime, size) 缓存，大包给「按 l 进入浏览」提示；新增 `.deb`（ar + 内嵌 data.tar）与 `.rar`（外部 bsdtar/unrar/7z）只读虚拟目录，`.apk` 保持可用。
- 删除确认改为居中 yazi 风格：标题 + 图标 + 待删文件列表（图标/类型色）+ 固定高度滚动条 + `j`/`k` 导航。

## [1.3.0] — 2026-11-24

M45 用户实测批次（28 子任务，冲突裁决全部落地）：

- 浏览：HOME 下路径显示 `~/…`；标签栏鼠标点击切换 tab、灰白底反色字；双 pane 分隔线改为 `[ui] pane_separator` 可配置（默认关）；未搜索态整行背景一致；无后缀/可执行/文本/jar/deb 按类型推断图标。
- 打开与确认：opener 解析错误给出路径+字段+示例指引（`:help`）；可执行文件 `Enter` 仅提示「请在终端执行」（`[open]` 显式 `run` 规则可绕过）；删除确认为居中 ⚠ 弹窗；`h`→`l` 往返还原光标。
- 预览：大图字体尺寸兜底与切片高度钳制（不越出窗格）；归档预览显示成员列表（Office/PDF 优先）；文本查看器对含 NUL 文件回退信息面板（tar 不再乱码）。
- 命令与焦点：`o`/`:j`/`:J` 选择器支持鼠标点击；`:` 首词 Tab 补全命令名；`:cd` 与 `o` 跳转写入焦点 pane；右栏归档 `l`/Enter 进入虚拟目录。
- 解压：`:extract` 缺省解压到对侧 pane（支持 `left`/`right`/`当前`/`对侧`/路径）；归档虚拟目录 `yy`→`p`/`P` 按成员解压到焦点 pane（可撤销）。
- Tutor：列表显示学习进度百分比、布局避让底部面板、进度缓存即时刷新；`:archive <名> checksum=…` 从扩展名推断格式；归档对话框加宽/去后缀/多选默认父目录名。

## [1.2.0] — 2026-11-23

发布产物简化：GitHub Release 仅分发 musl 归档，aarch64 改为静态 musl。crates.io 不发布，仅 GitHub Release。

**发布产物（REL-4）**
- Linux 归档由 gnu + musl 双份改为**仅 musl**：`linux-x64-musl.tar.gz` + `linux-aarch64-musl.tar.gz`（aarch64 由 gnu 动态链接改为 **静态 musl**，无需 glibc）；Windows 归档不变。
- SHA256SUMS 由独立汇总作业在所有归档上传后一次性生成（REL-3 修复并行覆盖缺陷），含且仅含 3 个归档。

**缺陷修复（随 1.1.0 归档修复批次，FIX）**
- `SHA256SUMS.txt` 完整性与历史回填（v1.0.0/v1.1.0）。
- `:tutor` 模块列表与底部 Panel 不透明化，消除与目录列表的视觉干扰。
- 会话保存自动创建配置目录，修复全新安装下退出未保存/重启未恢复标签的问题（会话设计本就为退出保存/启动恢复）。

## [1.1.0] — 2026-11-23

1.1 版本：tutor 导师模式（M42/M43）+ 预览焦点修复（M44）。crates.io 不发布，仅 GitHub Release 分发。

**预览焦点修复**
- `w`/`:view` 开启预览不再移动焦点：原 pane `j/k` 切换文件，对侧预览自动跟随当前文件；`Tab` 显式进入预览窗格滚动/搜索，再 `Tab` 返回原 pane；关闭预览后焦点与原键位表保持不变。

**导师模式（M42）**
- `:tutor` 导师模式：TUI 内交互式教程+自验清单（单一模式，两用）。底部 Tutor Panel（左 prompt/expected、右进度与按键提示），y=掌握 / n=未掌握记错题本 / q 退出保存；模块完成后 Panel 内结算。
- 三内嵌模块：core_nav（7 项）/ file_ops（9 项）/ search_frecency（7 项），条目与实际键位语义对齐。
- 进度持久化 `tutor_progress.toml`（数据目录，缺失/损坏静默降级）；错题本未掌握项下次进入优先复习；`:tutor reset <模块>` 清空。
- 发布流程解耦（REL）：GitHub Release 自动发布；crates.io publish 仅由人工发起（人工验证可借 `:tutor`）。

**导师模式全量覆盖与放行重构（M43）**
- 透明放行重构：Tutor 会话迁为覆盖层状态（不占输入模式，命令/帮助/确认切换不丢进度）；练习键照常可用，标记键 **Ctrl+Y 掌握 / Ctrl+N 未掌握 / Ctrl+Q 退出**；作答即时落盘。
- 模块扩至 **13 个 100 项**，覆盖全部默认键位与 `:` 命令（新增 search_filter/visual_tag/marks_frecency/tabs_history/panes_sort/archive_ops/maintenance/command_line/clipboard_git/remote_sftp/tutor_meta）。
- 条目 `requires` 环境依赖标注（editor/sudo/sftp/git/osc52/graphic/tmux），无环境可跳过；危险命令「了解即可」标注；运维模块含 sandbox 引导。
- 模块列表滚动视口；`:tutor reset <模块>` 重置进度。

## [1.0.0] — 2026-11-21

1.0 稳定化统一发布：M35–M41 各批次并入（发布节奏按用户决策，中间版本不单独发版）。自 0.8.0 以来的全部用户可见变化如下（分批次小节）。

### 新增（M35–M41 并入）

**传输引擎（M36）**
- `copy_tree` 重写：保留 mode/mtime/symlink、进度、取消（跨盘 move 同享）。
- 远端下载单次读取 + 临时文件 + 原子 rename；`RemoteFs` 范围读写（read_range/write_range）。
- `Transfer` 状态机统一进度；冲突策略五态（Ask/Overwrite/Skip/RenameAuto/KeepNewer，`[transfer] conflict_policy`）。
- 大文件偏移续传（.part + .part.meta 头哈希校验）；`:queue` 传输队列；递归远端目录传输（三方向）。

**文件运维（M37）**
- `:chmod <mode>`（八进制/符号、-R 递归；POSIX）。
- `:extract` 归档解压（zip-slip 防护、job 化、u 可撤销）。
- `:sync` 目录同步（dry-run 缺省、--apply/--delete；l2r/r2l）。
- `:du` 磁盘占用（top-5）、`:dup` 查重（SHA-256）、`:checksum` md5 sidecar（md5sum 兼容）。
- `:trash clear` / `:trash purge --before=<天数>`。

**检索与 shell 集成（M38）**
- `:find`/`:grep` 结果可操作（yy/dd/p/:tag/:rename/:chmod 映射真实路径；跨目录去重；只读条目拒绝）。
- `pick` fzf 兼容参数八项（--query/--multi/--print0/--preview/--height/--no-sort/--exit-0/--select-1）。
- `rvifm init bash|zsh|fish|powershell`（cd 后 record、快捷键调 pick；只输出不写 rc）。
- `:frecency stats | export <file> | purge confirm | prune --before <日期>`（JSON 全量导出、二步确认门、按时间裁剪）。
- `:find` 过滤器 `--size [+-=]N[bkmg]`、`--mtime [+-]N(天)`、`--type f|d`、`--depth N`；命名搜索 `:find save/load <名>`（仅本会话）。

**预览与平台（M39）**
- hex 查看器（二进制文件 w 进入：16 字节/行 + ASCII 侧栏、分块读取 ≤1MB；`:goto 0x…/十进制` 跳转）。
- CSV/TSV 表格对齐预览；PDF 查看器 `[`/`]` 任意页翻页；图片信息面板容器尺寸/格式（PNG/JPEG/GIF/BMP 头解析）。
- 通用 zip 容器虚拟浏览（.docx/.xlsx/.pptx/.apk/.war）。
- SFTP 硬化：首连指纹确认（`strict_host_key = ask|accept|no`，缺省 ask）+ ProxyJump（ssh config 透传）+ ssh-agent 认证（unix）+ keepalive。
- Windows UAC 操作级提权（ShellExecuteExW "runas"；不提升主进程；取消状态不变）。
- 命名标签（`:tabname <名>`）、标签溢出滚动（‹ ›）、`[ui] layout = single|dual|preview-right|preview-bottom`。

**右栏一致性与交互修复（M41，用户实测）**
- 右 pane `:` 命令模式（命令作用于焦点 pane）+ `gt`/`gT`/`Ngt`/`gg`（与左栏一致）。
- 方向键 `↑↓←→` = k/j/h/l 等价（双栏一致、计数/环绕/`..` 行全保持）。
- 鼠标单击切换焦点 pane 并聚焦条目（左右一致；已聚焦再击打开；滚轮作用于焦点 pane）。
- 视口滚动有状态化：光标底行按 k 列表不动、高亮上移（原实现钉底）。

**质量与工程（M40）**
- criterion 基准集五组（`cargo bench --bench rvifm_bench`；基线 docs/bench.md）。
- cargo-fuzz 五靶 + CI 10 分钟 fuzz；proptest 三组十属性。
- cargo-deny/audit + CycloneDX SBOM + Release SHA256SUMS.txt。
- macOS CI（test + clippy）+ aarch64 Linux 归档。
- src/lib 化（bench/fuzz 导入内部函数）。

### 修复
- **natural_cmp 非全序**（M40-3 proptest 抓获）：Equal 非传递可致 std sort panic——重写为分块比较（数字段/文本段交替；数字段 < 文本段）。**含日常文件名排序崩溃风险，升级强烈建议**。
- **junction undo EPERM**（M40-4）：Windows 目录联接撤销报拒绝访问——改 remove_dir 优先（reparse point 删除语义），M28-1 撤销链自动化验证。
- **sevenz-rust 弃维护**（RUSTSEC-2026-0246，M40-5）：迁移 sevenz-rust2 0.25（API 映射 + 打包/读端回归通过）。
- :sync 仅实现 l2r/r2l 与 --apply/--delete（三策略 deferred，见 SPEC M37-3）。

### 平台
- CI：test 矩阵 ubuntu/windows/**macOS**；release 归档 linux-musl / linux-gnu / **linux-aarch64-gnu** / windows + SHA256SUMS.txt；fuzz 与 supply-chain 独立 job。
- crates.io：1.0.0 统一发布（0.9.0/0.10.0 跳过；0.11.0/0.11.1 已先行上线）。

### 迁移提示
- 0.8.0 → 1.0.0 无配置破坏性变更；新增配置段：`[transfer] conflict_policy`、`[preview] pdf_image_pages/pdf_prefer_image`（1.0.0 起支持任意页翻页）、`[ui] layout`。默认键位不变；右栏 `g` 单键直跳顶部改为 `gg` 序列（与左栏统一）。
- 依赖变化：`sevenz-rust` → `sevenz-rust2`（7z 读/写行为不变；若从源码构建需重新解析依赖树）。

## [0.11.1] — 2026-11-21

### 新增
- harness 一致性检查脚本 `scripts/harness_check.py`（七条规则，CI required check）。
- `CHANGELOG.md` 本文件（0.8.0 → 0.11.0 用户可见变化回填）。
- REVIEW 评估报告归档制（`docs/reviews/REVIEW-<日期>.md`）。

### 修复
- 文档状态漂移六处（AGENTS §10 过期任务指针、SPEC 7z/rar 能力三处、STATE/TASKS/PLAN/README 状态句矛盾）。
- 依赖卫生：移除零引用 `tokio-stream`；清理测试调试输出。
- 文档测试计数与实际代码一致（437）。

## [0.11.0] — 2026-11-21

### 新增
- 默认主题 gruvbox-dark；捆绑 snowwhite 主题（`:theme` 直接可用，39 + 捆绑内置主题）。
- 右 pane `/` 搜索（焦点 pane 感知，Esc 恢复）。
- 对侧预览统一：右焦点 `:view`/预览不再错位（preview_path 焦点修复）。
- frecency 选择器视觉回显（标题、全路径、底部 query）。
- `.jar` 归档虚拟浏览。
- 二进制文件信息面板（1KB 有界读取 + 10 类魔数，不执行文件）。
- `docs/GUIDE.md` 用户手册（快速上手/键位/命令速查）。
- 图片/PDF 预览尺寸适配（小图居中不放大、超宽 fit-width、超高顶部切片）。

### 平台
- Windows CI 测试与 clippy 全绿（本版本起 cfg(unix) 测试隔离纪律固化为 CI 口径）。

## [0.10.0] — 2026-11-21（GitHub Release；crates.io 跳过）

### 新增
- `:link` 符号链接创建（Windows 目录联接回退；`u` 可撤销）。
- `:rename` 结构化批量重命名（`s/old/new/[i]`、`prefix=`、`suffix=`、`seq=start,step,width`；预览结果视图 y=应用/Esc=取消）。
- `:jobs` 任务视图增强：`p` 暂停/恢复、Enter 详情（进度/速率/时长）、状态列。
- `:compare bycontents`（SHA-256 内容判定，单文件 64MB 护栏）；对比结果视图 `dp`/`do` 同步（可恢复）。
- frecency cmd topic：`:` 命令历史跨会话 frecency 排序、Tab 补全加权、`:cmdmark` 命令书签。
- SFTP 连接类错误自动重连一次；传输失败保留 `.part` 现场。
- 会话恢复归档/远端标签（失败跳过 + 状态栏提示）。
- `[visual]`/`[view]` 键位分层 TOML（进入模式时用户绑定生效）。

### 修复
- 符号链接目录判定（DirEntry lstat 误判，M27-1 残留缺陷）。
- 归档会话路径 Windows 盘符冒号切分。

### 变更
- frecency 清理策略固化为"仅容量裁剪，无分数下限"（对齐同级项目不变量）。
- `:compare` 结果视图 `compare` 命令可重执行（结果替换）。

## [0.9.0] — 跳过发布（2026-11-21 用户决策；变更并入 0.10.0 说明）

- M24–M27 / AUDIT 18 项 / M25-2 marks / M26 归档创建扩展 / MISC-1 rv 别名的变更
  随 0.10.0 发布面世；版本序列 0.8.0 → 0.10.0 → 0.11.0。

## [0.8.0] — 2026-11-19

- SFTP 远端浏览/写/安全补全（M19–M22）、frecency 对齐增强与 Pane 模式（M23）、
  UI/UX 打磨（M21）、任务视图/对比/命令历史/补全（M24）。
