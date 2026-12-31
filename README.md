# rvifm

[中文](README.md) · [English](README.en.md) ｜ [用户手册](docs/GUIDE.md) · [User Guide (EN)](docs/GUIDE.en.md)

> 用 Rust 编写的 vim 风格 TUI 文件管理器。以 vifm 的交互范式为最重要的参考，但不是 fork，也不追求行为级兼容或替代——它是一次用现代 Rust 生态重新思考“文件管理器应该内建什么”的尝试：把本该由应用自己解决的问题，从用户手里拿回来。目标是**零配置就能好用，定制只是加分项**。

> 🧘 **人类历史上第一个支持修仙的文件管理系统。**
> 在向导模式中从「入门」修到「真仙」，十一重境界，每掌握一个功能，修为精进一层。
> 筑基需通 `core_nav`，渡劫方能圆满，真仙须零错题。别人用文件管理器，你在渡劫。
> 按 `:tutor` 开始你的修行。

> **安装说明**：crates.io 版本滞后（仍为 1.6.0，`cargo install rvifm` 安装 1.6.0）；
> 最新功能请下载 GitHub Release 归档（v1.7.0）。CI 三平台结论以最近一次 main run 为准。

**当前版本：v1.7.0** · 核心功能已稳定，扩展能力持续叠加中。
详细进度与任务状态见 [docs/TASKS.md](docs/TASKS.md) 和 [docs/STATE.md](docs/STATE.md)。

## 文档导航
 
| 文档 | 职责 |
|---|---|
| [AGENTS.md](AGENTS.md) | 编码 Agent 的执行协议：每轮读什么、做什么、何时提交 |
| [docs/SPEC.md](docs/SPEC.md) | 唯一需求规格：M0–M126 与后续批次（AUDIT / CONTRACT / REPLACE / FRE 等）的 MUST / SIMPLIFIED / OUT_OF_SCOPE |
| [docs/PLAN.md](docs/PLAN.md) | 里程碑顺序、依赖、发布划分与预算 |
| [docs/TASKS.md](docs/TASKS.md) | 唯一任务来源，可勾选，单次提交粒度 |
| [docs/ACCEPTANCE.md](docs/ACCEPTANCE.md) | 每阶段可手工执行的验收标准 |
| [docs/STATE.md](docs/STATE.md) | 中断恢复锚点：当前阶段、任务、已完成、下一步、阻塞、预算、最近 CI、环境 |
| [docs/NOTES.md](docs/NOTES.md) | 关键决策、取舍、已放弃方案与待定事项 |
| [docs/REVIEW.md](docs/REVIEW.md) | 全面评估报告（合规、缺陷、优化点与整改建议） |
| [docs/COMPARISON.md](docs/COMPARISON.md) | 功能覆盖自评（rvifm 侧盘点；非竞品基准，不列竞品评级） |
| [CONTRIBUTING.md](CONTRIBUTING.md) / [CONTRIBUTING.en.md](CONTRIBUTING.en.md) | 贡献者入口（开发环境 / L0 门禁 / 任务流程 / 硬约束） |
| [CHANGELOG.en.md](CHANGELOG.en.md) / [docs/COMPARISON.en.md](docs/COMPARISON.en.md) | 变更日志与功能覆盖自评英译（派生视图） |
| [docs/SPEC.en.md](docs/SPEC.en.md) / [docs/CONTRACT-MATRICES.en.md](docs/CONTRACT-MATRICES.en.md) | 规格摘要与契约矩阵英译（派生视图，中文唯一事实源） |
| [README.en.md](README.en.md) | English overview（派生视图；中文为唯一事实源） |

## 为什么做这个

vifm 是一个成熟、强大的双栏文件管理器，但它的许多核心能力建立在**外部依赖和手动配置**之上：

- 归档浏览要装 FUSE 或 `archivemount`；
- 图标要装 Nerd Font、装插件，再改 `vifmrc`；
- 图片预览靠调用外部 GUI 工具；
- 文件打开要逐条写 `filetype` / `filextype`；
- 模糊跳转要靠 fzf 薄插件加 SQLite。

这些设计在 2000 年代是合理的，但在今天，它们把大量本应由应用内建的能力推给了用户。

`rvifm` 的出发点很简单：**把 vifm 需要“装插件、配外部工具、写脚本”才能得到的能力，变成编译进二进制的默认行为。** 同时保留 vim 风格的操作范式，让 vifm 用户几乎不需要重新学习键位。

这不是一次逐行移植。完整评估的结论是：vifm 约 **17 万行 C**，依赖 ncurses、GLib、libmagic，忠实重写预计需要 **12–18 个月**、**1.5 亿–4 亿 token**，投入产出比并不理想。因此 `rvifm` 改为**以官方文档的特性清单为规格来源、允许简化和重新设计**，优先保证核心链路可用，再逐步叠加增强能力。
 
## 与 vifm 的对比

> 以下对比基于大模型调研与作者使用经验整理，**未实时跟踪各竞品的最新版本**；
> 竞品能力可能随版本变化，如有出入以各项目官方文档为准。

| 能力 | vifm 的做法 | rvifm 的做法 |
|---|---|---|
| **归档浏览** | 依赖 FUSE / archivemount 挂载 | 内置只读 VFS，`.zip` / `.tar` / `.tar.gz` / `.tgz` / `.tar.xz` / `.tar.bz2` / `.tar.zst` / `.7z` / `.rar` / `.iso` / `.deb` / `.AppImage`（类型 2）直接当目录浏览，**无内核模块、无外部工具**；Office/ODF 文档走系统 opener |
| **图标** | 装 Nerd Font + 装插件 + 改 `vifmrc` | 编译期集成 `devicons`，一行调用返回图标与颜色；**只需装字体** |
| **主题** | 手动配置颜色方案 | 集成 `opaline`，内置 39 套 + 捆绑 `snowwhite`（浅色）主题、TOML 定义，默认 `gruvbox-dark`；`[ui] theme` 配置与 `:colorscheme` 运行时切换已接线 |
| **图片预览** | 调用外部 GUI 看图工具 | `ratatui-image` 统一协议适配，**原生协议 → halfblocks 无条件回退**，任何终端都有图可看；小图原尺寸居中、大图按窗格宽适配 |
| **文件打开** | 逐条写 `filetype` / `filextype` | 默认走系统 opener（`gio open` / `xdg-open` / `open` / `start`），**零配置可用**；TOML 分层定制（`[opener]`+`[open]`，mime/name 规则）已接线 |
| **模糊跳转** | 依赖 fzf 薄插件 + SQLite | 原生 `pick` / `record` 子命令，redb 存储，**无 fzf、无 SQLite**，可作为独立程序供 bash/fish 使用 |
| **文档预览** | `:view` 内建文本/目录快速预览；PDF/图片/Office 靠 `fileviewer` + 外部工具 | Office 纯 Rust 内建预览；PDF 文本提取内建 + 探测式视觉回退 |
| **键位定制** | vimrc 风格脚本 | 动作驱动 + TOML 分层（`prepend` / `append` / `replace`），与文件打开定制**同构** |
| **多标签** | 支持 | 从 M1 起支持，每个 tab 独立导航状态 |

### 关键提升逐条说明

**归档即目录，不依赖 FUSE。** vifm 的归档浏览需要系统安装 FUSE 或 archivemount，这在许多受限环境（容器、Windows、无 root 的机器）里直接不可用。`rvifm` 在导航层引入 `Location` 抽象，把物理目录和归档内路径统一成同一种可浏览对象。`.zip` / `.tar` / `.tar.gz` 首批支持，`.tar.xz` / `.tar.bz2` / `.tar.zst` 随后；`.7z`（M26-3）、`.rar`（纯 Rust `unrar-rs`，solid 归档提取时提示可能较慢）、`.iso`、`.deb`（只列 `data.tar.*` 虚拟目录 `data/`）与 `.AppImage`（类型 2：ELF 运行时 + 追加 SquashFS，纯 Rust 随机访问）均为只读虚拟浏览。Office/ODF（`.docx` / `.xlsx` / `.pptx` / `.odt` 等）按 FILE-OPEN 走系统 opener，不进入归档 VFS；zip 容器 `.jar` / `.apk` / `.war` 可识别为归档但不作为 VFS 浏览目标。归档内**只读**，不污染撤销栈。

**图标与主题内建，不靠插件。** `devicons` 直接返回 glyph 和关联颜色，内置 Dark/Light 两套图标配色；`opaline` 提供 TOML 驱动的主题引擎和 39 套内置主题，另有捆绑 `snowwhite`（浅色）主题（默认 `gruvbox-dark`；`[ui] theme` 配置与 `:colorscheme` 运行时切换已接线）。文件列表、预览窗格、归档浏览共享同一套视觉语义。用户仍然需要 Nerd Font，但**插件安装、配置片段、运行时外部进程全部消失**。

**图片预览：协议优先，halfblocks 兜底。** 这是与 yazi 最关键的差异。yazi 在支持原生图形协议的终端上体验很好，但在 Alacritty 这类不实现终端图形协议的终端上，需要用户额外安装 Überzug++ 或 Chafa。`rvifm` 用 `ratatui-image` 在启动时探测最佳协议，并建立三级回退：**原生协议（Kitty / iTerm2 / Sixel）→ Unicode halfblocks（无条件可用）→ 可选外部字符画工具**。第二级是内置的，意味着**任何能显示 Unicode 和颜色的终端都能看到图片预览**，不需要任何额外安装。

**文件打开：零配置默认，分层定制。** 普通用户不写任何配置，按 Enter 就用系统关联程序打开文件；目录在 `rvifm` 内部进入。规则支持 `mime`（内置常见扩展名映射 + 通配）与 `name`（glob）匹配，按序取第一个命中；`prepend_rules`（覆盖默认）、`append_rules`（补充规则）、`rules`（完全替换默认规则表）的设计与键位系统**结构完全一致**；**TOML 规则层已接线（AUDIT-7）：规则命中执行 `use` 名单（`block=true` 挂起 TUI 执行），未命中回退系统 opener**。

## 归档创建

`:archive [格式] <名> [checksum=md5|sha256|none]`（tags 优先、空 = 光标条目；无参打开交互对话框；后台线程执行，`:jobs` 可见可取消；产物与校验文件均可 `u` 撤销）。

| 格式 | 创建方式 | 说明 |
|---|---|---|
| zip / tar / tar.gz / 7z | **内建**（纯 Rust：`zip` / `tar`+`flate2` / `sevenz-rust`） | 零配置可用；缺扩展名自动补齐；同名不覆盖 |
| rar | 外部 CLI（`rar`） | PATH 探测；缺失时优雅终止（可读提示、无半成品） |
| cab / lzh | 外部 CLI（`7z` 族） | 当前 7z 不支持 cab/lzh 打包——预期以可读错误终止（链路保留） |
| tar.xz / tar.bz2 / tar.zst | 外部 CLI（`tar`） | 取决于平台 tar 的 xz/bz2/zstd 支持 |

校验文件默认 md5（`md5sum -c` 兼容行），`checksum=sha256|none` 可选。

**`.7z` 浏览边界（M26-3）**：虚拟浏览按归档实际内容遍历；**加密** 7z 打开/读取给出可读错误（"已加密（暂不支持密码解锁）"），**分卷**（.7z.001 等）不支持虚拟浏览。`u` 撤销语义不涉及归档内（只读边界不变）。
**观察项**：`libarchive_oxide` / `OxiArc`（统一归档库成熟后再评估，见 [docs/NOTES.md](docs/NOTES.md)）。

**原生 frecency 选择器，去掉 fzf 和 SQLite。** 通过 `rvifm pick` / `rvifm record` 两个子命令提供与 fzf 同构的 stdin/stdout 契约，可作为独立程序被 bash/fish 调用。存储用纯 Rust 的 `redb`，采用 **events + snapshot + meta** 三表结构：`record` 只追加事件，`pick` 与 TUI 选择器重放评分；compaction 支持 `rvifm maintenance compact` 手动执行，并在 TUI 启动时按阈值惰性触发（AUDIT-4）。**`pick` 是纯只读选择器**（AUDIT-1：redb 只读句柄，不写任何事件、不推进时钟），支持 `--topic dir|file`（AUDIT-15）与同源预览窗格（AUDIT-3）；交互界面为居中的 90%×80% 圆角弹窗（固定区域叠加，不切备用屏，边框外保留调用方终端内容），提供与 TUI `o` 面板对齐的 SEARCH/NORMAL/VISUAL 模式与键位（`w` 开关同源预览，选择器内写操作只提示只读）；只有 shell 真正 `cd` 成功或文件管理器真正跳转/打开成功时，才调用 `record`。**TUI 内成功执行的 `:` 命令文本也会持久化写入 frecency redb（cmd topic，M30）**——供命令历史 frecency 排序（↑/↓ 常用优先）与命令书签（`:cmdmark` / `'`+tag 展开）；`[frecency] ignore_patterns` 可 glob 排除敏感命令（命中静默跳过），请按需配置。
清理仅按容量裁剪（无分数下限）——低分重要条目永远可达（对齐同级 frecency 项目的 "no score-threshold cleanup" 不变量）。

**多标签从 M1 开始。** 每个 tab 独立持有 `Location`、光标、滚动位置和搜索状态；撤销栈全局共享，`UndoableOp` 记录所属 tab 与路径，跨 tab 撤销能正确定位。这避免了后期再改“当前 tab 上下文”导致的大范围返工。

## 核心特性

- **向导模式**：`:tutor` 交互式教程+自验清单——**14 个模块 154 项，覆盖 63/67 条命令（94.0%）**（透明放行边学边练：Ctrl+Y 掌握 / Ctrl+N 记错题本 / Ctrl+Q 退出后可 `:tutor` 重进 / 模块完成 Enter 回列表；有记录模块只显示错题且编号不变；进度按稳定 ID 持久化、`:tutor reset <模块>` 重置）。首次无配置自动进入，模块首项为「向导模式用法」；练习在临时沙箱 `left/`、`right/` 目录进行，操作真实生效但不会写入 frecency。学习进度栏显示修仙境界（入门 ○ → 真仙 ★），新手上手与发布前自验两用
- **多标签**：`:tabnew` / `:tabclose` / `gt` / `gT` / `N gt` / `:tabmove`，每个 tab 独立状态
- **三种搜索入口，各司其职**：`o` 按访问频率跳转（frecency），`O` 递归查找文件名，`:grep` 搜索文件内容；三者结果都可作为虚拟列表继续导航、预览、批量操作，`:grep` 结果可直接 `:replace` 交互式替换
- **vim 风格浏览**：`j/k/h/l`、`gg/G`、`Ctrl-u/Ctrl-d`、`/` 搜索（smart-case）、`n/N`、`=` glob 过滤（作用于焦点 pane，状态显示在该栏顶部路径，Esc 清除）
- **文件操作与撤销**：复制、移动、删除（应用内暂存可恢复）、重命名、新建、符号链接创建（`:link`，Windows 目录联接回退）、结构化批量重命名（`:rename s/<pat>/<repl>/[i]` / `prefix=` / `suffix=` / `seq=`，预览确认）、交互式内容替换（`:replace`：对当前列表的文件逐一 `y/n/l/a/q` 确认、`u` 撤回上一处，退出后 `u` 一次撤销整个会话），`u` 逆序撤销（含跨 tab）
- **后台作业**：`:jobs` 列表（j/k 选择、x 取消、p 暂停/恢复、Enter 详情——进度/速率/时长）
- **目录对比**：`:compare`（按名+大小 / `bycontents` SHA-256 内容判定）；结果视图 `dp` 取回另一侧 / `do` 删除当前侧（可恢复）
- **符号链接与结构化重命名**：`:link` 创建符号链接（Windows 目录联接回退）；`:rename s/old/new/`、`prefix=`、`suffix=`、`seq=` 批量重命名（预览确认）
- **SFTP 健壮性**：连接类错误自动重连一次；传输失败保留 `.part` 现场（重试粘贴续传/诊断）；会话恢复归档/远端标签
- **选择与批量操作**：`v` 可视选择、`t` 标记（tag）、`:tag` 批量复制/移动/删除
- **TOML 配置**：隐藏文件、排序方式等基本选项，零配置可用
- **会话与归档创建**：退出保存/启动恢复物理标签；`:archive` 创建 zip/tar/tar.gz/7z 并生成校验文件，`u` 可逆
- **git 集成**：异步状态列与分支/diff 摘要状态栏，`gi` / `:gi` 启动外部 git TUI（`:gitui` 为兼容别名）
- **声明式键位**（M10 已落地；M33 起 `[normal]`/`[visual]`/`[view]` 三层可配）：动作驱动 + TOML 分层定制
- **命令历史与命令书签**（M30 已落地）：`:` 模式 ↑/↓ 为跨会话 frecency 排序（常用优先）；`:cmdmark <chars>` 标记命令、命令行内 `'`+<chars> 展开；Tab 路径补全按访问频率加权
- **远端列表配置管理**：`:remote` 无参进入可导航/可编辑的远端列表，合并 `remotes.toml`、`~/.ssh/config` Host 与会话内临时连接（`toml > ssh > temp`）；名称/来源/IP 三列、`S` 排序、`e` 编辑与 `p` 新增居中表单（可多选保存目标）、`yy`/`yf` 复制、`d`/`dd` 删除与 `u` 撤销；`:remote user@ip` 临时连接可提升为持久配置（见 [REMOTE-CONTRACT.md](docs/REMOTE-CONTRACT.md)）
- **路径 marks**（已落地）：`m<char>` 标记当前条目、`'<char>` 跳转到该 keyword 的最高排名条目（目录 cd / 文件定位光标）；`:bmark` / `:bmarks` / `:bmgo` / `:delbmarks` 命令族与 marks 共用 frecency 持久化数据；多字符 keyword 在 `o` / `:j` / `:J` 搜索中享有高优先级匹配。TUI 的 frecency 搜索区显示在焦点 pane，对侧预览当前候选；独立 `pick` 使用左搜索、右预览布局。

## 技术栈

| 领域 | 选型 |
|---|---|
| TUI | `ratatui` + `crossterm` |
| 图标 | `devicons`（GitHub 仓库名 `rust-devicons`） |
| 主题 | `opaline`（备选 `tui-nuances`，90 套主题） |
| 图片预览 | `ratatui-image`（Sixel / Kitty / iTerm2 / halfblocks） |
| 归档 VFS | `zip`、`tar`、`flate2`、`virtual-filesystem`（参考） |
| 存储 | `redb`（纯 Rust，跨平台，ACID） |
| 键位解析 | 自写 `Keymap` / `Resolver` 轻量 Trie（M10-2 评估否决 `keymap-rs`） |
| 模糊匹配 | 自绘 ratatui picker + 自写多词分级（M23；未使用 `skim`） |
| 文本高亮 | `syntect` 5.3（default-fancy 纯 Rust 后端） |
| Office 预览 | `office_oxide ~0.1.16`（纯 Rust，三格式统一 IR） |
| PDF 预览 | `pdf-inspector =1.25.2`（文本提取）+ 可选 `exprim =0.4.0`（`pdf-visual` feature，纯 Rust 栅格化） |
| 配置 | TOML |

## 架构概览

```text
┌─────────────────────────────────────────────┐
│                  rvifm (binary)             │
│  rvifm          → 文件管理器 TUI               │
│  rvifm pick     → 只读模糊选择器              │
│  rvifm record   → 静默记录访问事件            │
└─────────────────────────────────────────────┘
         │                │                │
   ┌─────▼─────┐   ┌──────▼──────┐   ┌────▼────┐
   │  Keymap   │   │  Preview    │   │  Store  │
   │  Action   │   │  Renderer   │   │  redb   │
   │  TOML分层 │   │  文本/目录/ │   │ events  │
   │           │   │  图片/Office│   │ snapshot│
   └───────────┘   └─────────────┘   │ meta    │
         │                │           └─────────┘
   ┌─────▼────────────────▼─────┐
   │        Navigator            │
   │  Location::Physical         │
   │  Location::Archive{host,inner} │
   └─────────────────────────────┘
```

**设计原则：**

1. **预览不是为某个子命令单独实现的**，而是抽出 `PreviewRenderer`；`pick` 与 TUI 预览同源（AUDIT-3 已接线，宽/窄终端 TestBackend 验证）。
2. **归档浏览只读**，不进入撤销栈，与物理文件操作干净解耦。
3. **`pick` 只读、`record` 只写**，评分在重放时计算，写入入口唯一（AUDIT-1 已修正并回归测试）。
4. **每类可定制行为都遵循同一套分层模型**：默认可用 → `prepend` 覆盖 → `append` 补充 → `replace` 完全替换。

## 快速开始

> 推荐下载 GitHub Release 归档（v1.7.0，含 `rvifm` 与 SHA256SUMS）；crates.io 版本滞后（`cargo install rvifm` 安装 1.6.0），本地开发用 `cargo run`。需要 `rv` 短别名时请本地自行创建（见应用内 `:help` 的「短别名（可选）」）。

```bash
# 构建
git clone https://github.com/wideweide/rvifm
cd rvifm
cargo build --release

# 运行（官方只提供 rvifm 一个可执行文件）
./target/release/rvifm

# 帮助（应用内）
:help

# 新手推荐：向导模式（交互教程 + 自验清单，错题本下次优先复习）
:tutor
```

> `pick` / `record` 子命令已随 M8 落地，契约见 [docs/SPEC.md](docs/SPEC.md) §4.6。

### 平台支持

Linux 与 Windows 为优先目标，macOS 尽力支持；**Android/Termux（aarch64）原生支持**：GitHub Release 提供 `rvifm-<版本>-android-aarch64.tar.gz`（Android NDK API 24+ 构建的 PIE 二进制，兼容 Android 10+ linker64 与 16KB 页内核）。Rust 对 `x86_64-pc-windows-msvc` 和 `x86_64-unknown-linux-gnu` 提供一级支持；GitHub Actions 在 tag 推送时自动构建并发布 Linux / Windows / Android 产物。

**Termux 旧版归档兼容**：v1.7.0 及更早的 `linux-aarch64-musl` 归档是静态非 PIE（ET_EXEC），Android 10+ 直接执行会报 `unexpected e_type: 2`（linker64 拒绝 ET_EXEC）。可用 `qemu-aarch64` wrapper 运行：

```sh
#!/data/data/com.termux/files/usr/bin/sh
exec /data/data/com.termux/files/usr/bin/qemu-aarch64 /path/to/rvifm "$@"
```

旧版在 qemu + tmux 下若首次按键被图片协议探测吞掉，设 `RVIFM_IMAGE_PROTOCOL_QUERY=0`（或 `[preview] image_protocol_query = false`）；Android aarch64 归档默认直接走 halfblocks，无需设置。`termux-open` opener 规则仍为可选（见 `opener.example.toml`）。

### 运行时依赖说明

- **Nerd Font**：显示文件图标所需，由终端提供。
- **PDF 预览**：文本提取内建（`pdf-inspector =1.25.2`，零配置、无外部依赖）；文本层不足时按链回退视觉渲染（`pdf-visual` feature 的 exprim → Poppler/MuPDF → 可读提示），前 1–2 页图像在查看器中已接线；均不可用时回退系统 opener。图像页数与展示优先级经 `[preview]` 表配置：`pdf_image_pages = 0|1|2`（缺省 1；0 关闭；2 = 前两页上下排列、高度不足仅显示第 1 页并提示）、`pdf_prefer_image = false|true`（缺省 true：文本提取先行后仍优先展示图像，失败回退已提取文本；false = 仅文本层不足时走图像）。默认构建的依赖树不包含 `exprim`。
- **其余能力**（归档浏览、图片 halfblocks 回退、Office 预览、frecency）**无外部依赖**。

## 配置哲学

`rvifm` 的定制模型统一为三层，**全部在同一个 `config.toml` 中落地**（键位 / opener / 主题）：

```toml
# ~/.config/rvifm/config.toml
[ui]
# 界面语言：zh-CN（默认与唯一事实源）| en-US；不设置按 LANG/LC_ALL 推断，失败回退 zh-CN
language = "en-US"

[normal]
prepend_keymap = [
    { on = "P", run = "put_move" },      # 覆盖默认
]
append_keymap = [
    { on = ["g", "t"], run = "next_tab" }, # 补充
]

# opener 分层（已接线；规则命中执行 use 名单，未命中回退系统 opener）
[opener]
preview_image = { run = "imv %s" }
edit_text = { run = "nvim %s", block = true }

[open]
prepend_rules = [
    { mime = "image/*", use = ["preview_image"] },
    { mime = "text/*", use = ["edit_text", "open"] },
]
append_rules = [
    { name = "*.md", use = ["edit_text"] },
]

# Linux 输入法模式切换（系统已有 IBus/Fcitx/Fcitx5 命令时生效）
[ime]
enabled = true
ibus_english_engine = "xkb:us::eng" # 仅 IBus 英文引擎回退使用
```

**普通用户不需要写任何配置。** 定制是让已经好用的东西变得更好用，而不是使用的前提。界面语言默认 `zh-CN`，设 `[ui] language = "en-US"` 后新会话切换英文；缺译回退中文，状态栏模式名与修仙境界名不随语言翻译（详见 [GUIDE §11](docs/GUIDE.md)）。

Linux 下进入 Normal（包括启动和从文本输入模式按 Esc 返回）时，rvifm 会保存当前
输入法状态并切到英文；进入命令、搜索、过滤、重命名等文本输入模式时恢复先前状态。
Fcitx/Fcitx5 优先停用当前输入法状态并保留所选引擎；IBus 使用配置的英文 engine
回退。从其它窗口切回 rvifm（终端 FocusGained）或 Normal 模式按 `Esc` 时也会防御性切到英文
（不覆盖已进入文本输入模式时保存的状态，250ms 内重复触发节流）。实现只调用系统已有命令，
不增加 Cargo 或 C 库依赖；未安装或命令不可用时保持原行为。设置 `[ime] enabled = false` 可关闭；`ibus_english_engine` 可配置
为桌面已安装的英文键盘 engine 标识。

## 开发路线

采用 harness 模式分阶段交付，里程碑与任务状态见 [docs/PLAN.md](docs/PLAN.md) 和 [docs/TASKS.md](docs/TASKS.md)。

## 非目标

明确不做的事，避免范围蔓延：

- **不追求与 vifm 行为级兼容**。参考其交互范式，但不逐条对齐 man page。
- **不实现 Vim 脚本引擎**。配置用 TOML，键位绑定到内置 Action。
- **不嵌入完整 Vim 引擎**（`narwhal-vim` / `vimcore` / `hjkl-engine`）。文件管理器需要的是文件操作语义，不是文本缓冲区变异。
- **不把 FUSE、archivemount、fzf、SQLite、Überzug++、Chafa 作为必需依赖**。
- **marks 由 frecency 模块实现**（M25-2 已落地：`m<char>` 记录、`'<char>` 跳转，数据持久化在 frecency redb，与 bookmark 共用）；不设独立 marks 存储模块。
- **不实现插件系统**。
- **不写入归档内成员**，不做嵌套归档递归浏览。
- **不保证 PDF 的零配置视觉预览**，视觉预览需要可选的 exprim（`pdf-visual` feature）或 Poppler/MuPDF。
- **不做内嵌视频播放**。

## 与同类工具的定位

rvifm 在归档、预览、远端、搜索、向导模式等方向做了内建化尝试；
完整的功能覆盖对比见 [docs/COMPARISON.md](docs/COMPARISON.md)（自评，非实时跟踪竞品版本）。

## 致谢

首先感谢 [vifm](https://vifm.info/)：rvifm 的双栏模型、vim 键位语义、命令模式与 marks 语义都以它为最重要的参考对象。本项目不是它的 fork，也不追求行为级兼容，但这份借鉴应当明确说出来。

`rvifm` 也站在许多优秀开源项目之上：`ratatui` 生态提供了 TUI 基础设施，`devicons` 和 `opaline` 解决了图标与主题，`ratatui-image` 统一了图形协议适配，`redb` 提供了纯 Rust 的嵌入式存储。ranger 与 yazi 在预览与异步方向的探索也提供了重要参考。

## 许可证

`MIT OR Apache-2.0` 双许可。rvifm 是独立重实现，不包含 vifm 源码；仅参考其公开行为与文档，不构成衍生作品。

**RAR 支持声明**：rvifm 的 RAR 只读浏览/预览/提取依赖 [`unrar-rs`](https://crates.io/crates/unrar-rs)
（Apache-2.0 + UnRAR 许可证限制）。UnRAR 源代码可免费用于处理 RAR 归档，但**不得用于开发
RAR（WinRAR）兼容的压缩器或重实现 RAR 压缩算法**。rvifm 仅以**只读**方式使用 unrar-rs
（列成员、解压、提取），不实现任何 RAR 创建/写入/压缩功能，符合该许可证约束。
完整许可证文本见 unrar-rs crate 的 LICENSE。
