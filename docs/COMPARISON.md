# 功能覆盖自评

> 本文是 **rvifm 侧能力盘点**，不是第三方基准测试。每一行都可在仓库的 SPEC / TASKS / 代码中找到依据。
> 竞品（vifm / ranger / yazi / Total Commander / Double Commander）的版本与能力**未实时跟踪**，
> 因此不列 `●` / `◐` / `○` 竞品自评列；需要比较时以各项目官方文档为准。
> README 的「与 vifm 的对比」表基于作者使用经验与大模型调研整理，同样不构成实时竞品结论。
>
> 文末「性能对比」是 2026-12-06 的**同机实测附录**，与上面的功能自评分开；其环境、方法、样本与「未测」项都写在该节，数字不做跨环境外推。

## 口径

- `●` 原生到位：默认可用，不依赖外部命令行工具或服务。
- `◐` 部分 / 外部：有明确简化，或能力需外包给外部工具。
- `—` 主动不做：产品边界，不是能力缺失。

**总计：22 个类目中，18 项原生支持，2 项部分 / 外部，2 项明确不做。**
不计算百分比——类目权重由人设定，百分比会制造不存在的精确感。

## 逐项盘点

| 类目 | rvifm | 依据 | 说明 |
|---|---|---|---|
| 双栏 / 多标签 / 命名标签 | ● | M14、M53；VIEW-CONTRACT | 每个 tab 独立持有 Location / 光标 / 滚动 / 搜索 / 排序；焦点 pane 承接导航与写操作 |
| 三种搜索入口（`o` / `O` / `:grep`） | ● | SEARCH-CONTRACT、M55、M38-1 | `o` frecency 概率跳转；`O` 递归找文件名；`:grep` 搜文件内容；结果不是终点——虚拟列表可继续导航、预览、`dd` / `:tag` 批量操作 |
| 归档浏览 | ● | M7、M26-3、M34-6、M39-3 | 内置只读 VFS：zip / tar 家族 / 7z / jar / docx 等容器；不写归档内成员 |
| 归档创建 | ● | M26、README「归档创建」 | zip / tar / tar.gz / 7z 内建；rar / cab / lzh / tar.xz 家族走外部 CLI；md5 / sha256 校验文件 |
| 归档解压到磁盘 | ● | M37-2、M93-5 | 选中或全部、zip-slip 防护、job 化、逐成员 `u` 可逆 |
| 图标与主题 | ● | M9、M34 | devicons + opaline 编译期集成；内置主题 + snowwhite；不依赖 vifm 插件 |
| 图片预览（无图形协议终端） | ● | AUDIT-2、M85、M117 | ratatui-image 协议探测；原生协议 → halfblocks 无条件回退 → 可选字符画工具 |
| 文本 / 大文本 / 十六进制查看 | ● | M61、M83、M39-1 | mmap 视口 + 跨帧高亮；二进制自动进 hex 查看器（偏移跳转、ASCII 侧栏） |
| 文件打开默认体验 | ● | AUDIT-7、M45-3 | 系统 opener 零配置；TOML 分层规则；可执行文件仅提示、不自动执行 |
| frecency 跳转与 `pick` / `record` | ● | M8、AUDIT-1、AUDIT-3 | redb events / snapshot / meta 三表；`pick` 只读、`record` 唯一写入；与 TUI 预览同源 |
| 路径 marks / bookmark | ● | M25-2 | `m<char>` / `'<char>` 与 keyword bookmark 共用 frecency 持久化；按评分排序 |
| 远程浏览与写操作 | ● | M19–M20、M22、M103、FTP-WEBDAV | SFTP + FTP / WebDAV 复用 RemoteFs；ProxyJump、agent、known_hosts 校验、自动重连 |
| 断点续传 | ● | M36-6、M91-3 | `.part` + `.part.meta`（offset / total / src mtime / 头 4KB SHA-256）；`write_range` 续写、校验不一致从头、完成原子 rename |
| 删除可恢复与全局撤销 | ● | M2、AUDIT、`u` | 删除走应用内暂存 / 回收站；撤销栈全局，记录所属 tab 与路径，跨 tab 可定位 |
| 批量操作与结构化重命名 | ● | M3、M24、M37-1、M95-5 | `v` 选择 / `t` 标记；`:rename` 多模式；批量 chmod；`:split` / `:join` |
| 运维命令组 | ● | M37、M92、M93 | `:chmod` / `:du` / `:dup` 三段式（size → 头 64KB → 全文 SHA-256，inode 去重 + DupView）/ `:checksum md5|sha256 + verify` / `:sync` 三策略 / `:extract` job |
| 目录对比与结果操作 | ● | M24、M29 | `:compare` byname / bycontents（SHA-256）；`dp` 取回、`do` 删除（可恢复） |
| 向导模式（交互式自验清单） | ● | M42、M43、M56、RANK-DOC | 14 模块 126 项；透明放行、错题本、稳定 ID 持久化、修仙境界进度；首次无配置自动进入 |
| 后台作业与传输队列 | ◐ | M28、M90、M103 | `:jobs` 六态 + 暂停 / 恢复 / 重试；队列已后台化，但暂停 / 取消不中断已在途 IO（RemoteFs 所有权约束，见 NOTES M103） |
| Git 集成 | ◐ | M25-6、M69–M72、M109、GI-MIGRATE | 异步状态列、分支 / diff 摘要、`:gi` / `gitui` 外包外部 TUI；内建 `:diff` 已移除 |
| 插件系统 | — | AGENTS §5.1、README「非目标」 | 明确不做：配置用 TOML，键位绑定到内置 Action；不实现 Vim 脚本引擎 |
| 内建 Git diff / hunk 丢弃 | — | M109、SPEC M109 | 主动移除并外包 `gi`，属于范围收缩，不是「做不到」 |

## 维护规则

- 能力边界发生变化时，同步更新本表、SPEC / TASKS 与 README 的概括句；不要反向把自评表搬回 README。
- 不新增竞品 `●` / `◐` / `○` 评级列：现有材料无法核实竞品参考版本，自评列一旦与事实不符会连累整张表可信度。
- 不写覆盖率百分比；只写「N 项原生 / M 项部分或外部 / K 项主动不做」。
- 性能对比数字必须注明**环境、版本、方法、样本**；拿不到的数据标「未测」并写明原因，禁止估算冒充实测。

---

# 性能对比（vifm × rvifm，2026-12-06 同机实测）

> 本节是实测附录，不是功能自评。所有数字均为本次执行机实测；**未测项**单列并说明原因，不做估算填充。

## 0. 环境、版本与测量方法

- **执行机**：Windows Server 2016，`x86_64-pc-windows-msvc`；本机**无 WSL / Docker / gh / tar / strip / objcopy**（tar 借用 Git for Windows 自带的 `tar.exe` 解包）。
- **vifm**：`0.14.5`，官方 Windows 64 位 `w64-se` 构建（资产 `vifm-w64-se-0.14.5-binary.zip`，`--version` 显示 `Compiled at: Oct 20 2026 15:32:04`）。
  - 说明：任务预设「vifm 官方没有 Windows 发行版」与实测不符——vifm 官方 Release **确有** `vifm-w32` / `vifm-w32-se` / `vifm-w64-se` 三个 Windows 资产。`se` 为单可执行（curses 静态捆绑），故无需 WSL/Docker，可直接 Windows 同机对比。
- **rvifm**：`1.6.0`，GitHub Release `rvifm-v1.6.0-windows-x64.tar.gz`（`--version` = `rvifm 1.6.0`）。
- **冷启动方法**：用 .NET `Process`（`UseShellExecute=false`，重定向 stdout/stderr，`WaitForExit`）启动进程并在 `Stopwatch` 内计时到退出；每组 **3 次预热 + 20 次采样**，重复两轮；取中位数。计时含进程创建 + 镜像加载 + 退出，双方**同法同机**。
- **大目录 / 搜索方法**：两端都是 TUI，本机**无 TTY、无交互桌面**，均无 headless 入口；rvifm 侧复用仓库 criterion 基准（`benches/rvifm_bench.rs`，`--measurement-time 3 --warm-up-time 1`，`load_100k` 组 `sample_size=10`）；vifm 侧无法脚本化 → 未测。
- **重要环境限制**：本执行机是远程沙箱，文件 I/O 被虚拟化/拦截（编译期就出现数千次回收站重定向），目录加载绝对值严重失真（见 §3）。因此**目录加载只记录方法与原始值，不作为对外性能结论**；冷启动与体积不受该 I/O 拦截显著影响，是本节最可信的两组数据。

## 1. 发行版产物体积

| 项目 | 版本 | 平台 | 资产 | 压缩格式 | 压缩大小 | 解压后总量 | 主二进制 |
|---|---|---|---|---|---|---|---|
| vifm | 0.14.5 | Windows x64 | `vifm-w64-se-0.14.5-binary.zip` | ZIP (deflate) | **1,588,178 B**（≈1.51 MiB） | **3,907,408 B**（≈3.73 MiB） | `vifm.exe` **1,904,470 B**（≈1.82 MiB） |
| rvifm | 1.6.0 | Windows x64 | `rvifm-v1.6.0-windows-x64.tar.gz` | tar + gzip | **43,749,458 B**（≈41.72 MiB） | **116,416,512 B**（≈111.02 MiB） | `rvifm.exe` **58,208,256 B**（≈55.51 MiB）（v1.6.0 线上归档另含 `rv.exe`，现已移除） |

vifm 解压树构成：`vifm.exe` 1.90 MB + `win_helper.exe` 19,670 B + `data/`（配色/插件/文档/图标）1,300,740 B + 文本文档约 0.66 MB。
v1.6.0 线上 rvifm 解压树曾含 **两枚同尺寸二进制**（`rvifm.exe` 与 `rv.exe`），无额外数据文件；二者长度相同但 **SHA-256 不同**（`rvifm.exe` 以 `8509A15B…` 开头、`rv.exe` 以 `44A8FB69…` 开头），推测因 bin 名/构建元数据不同。**2026-12-06 起 `rv` 已移除（ALIAS-REMOVE），后续归档只含 `rvifm`。**

**比值（Windows 同平台）**：压缩产物 **27.5×**、主二进制 **30.6×**、解压总量 **29.8×**（均为 rvifm / vifm）。

**Linux 资产（仅体积参考，本机未运行）**：

| 项目 | 资产 | 压缩大小 |
|---|---|---|
| vifm 0.14.5 | `vifm-v0.14.5-x86_64.AppImage` | 2,537,976 B（≈2.42 MiB） |
| vifm 0.14.5 | 源码 `vifm-0.14.5.tar.bz2` | 1,782,797 B |
| rvifm 1.6.0 | `rvifm-v1.6.0-linux-x64-musl.tar.gz` | 50,215,732 B（≈47.89 MiB） |
| rvifm 1.6.0 | `rvifm-v1.6.0-linux-aarch64-musl.tar.gz` | 39,679,996 B（≈37.84 MiB） |

> 平台口径不可混用：vifm 的 Linux 构建**动态链接**系统 ncurses/glib/libmagic，单文件体积小但依赖系统库；Windows `w64-se` 才把 curses 静态捆进 exe。rvifm 的 Linux 产物是**静态 musl** 单文件。因此「vifm 2.4 MB vs rvifm 50 MB」只描述发布形态，不等于代码量差异。

## 2. 冷启动（`--version` / `--help`）

同机两轮独立测量，单位 ms；每轮 3 预热 + 20 采样。

| 命令 | 轮次 | vifm 中位/最小/最大 | rvifm 中位/最小/最大 | 中位差 |
|---|---|---|---|---|
| `--version` | 第 1 轮 | **47.91** / 46.40 / 196.58 | **55.76** / 54.16 / 209.79 | +7.85 ms（+16.4%） |
| `--version` | 第 2 轮 | **51.24** / 49.97 / 52.63 | **58.51** / 57.28 / 184.62 | +7.27 ms（+14.2%） |
| `--help` | 第 1 轮 | 47.87 | 55.96 | +8.09 ms（+16.9%） |

两轮绝对基线受 VM 调度抖动影响有约 3 ms 漂移，但 **方向一致：rvifm 进程启动比 vifm 慢约 7–8 ms（约 14–17%）**。这是本次最可比的性能项（双方都只是加载、打印、退出，方法完全对称）。

> 真实 TUI 首帧（进入界面、渲染首屏）**未测**：本机无 TTY，无法让两端进入事件循环；`--version` 仅作为「进程级冷启动」代理，不含 UI 初始化。

## 3. 大目录加载与搜索

**rvifm（criterion，本次本机原始值）**：

| 基准 | 本次实测 | 仓库真机基线（`docs/bench.md`） |
|---|---|---|
| `dir_load_small_100`（100 条目） | 36.99 ms | 6.60 ms（2026-11-21，Windows） |
| `load_100k/load_entries_100k`（首屏，`sample_size=10`） | **39.326 s** | 450.97 ms（2026-11-28，Linux，`lazy_attrs=true`） |
| `natural_sort/sort_10k_natural` | 14.241 ms | 6.47 ms |
| `natural_sort/sort_10k_lexical` | 0.629 ms | 0.451 ms |
| `frecency_replay/replay_100k_events` | 67.197 ms | 58.1 ms |

**解读**：本机 100 条目 ≈37 ms（约 370 µs/条目）、100k 条目 ≈39 s（约 393 µs/条目），而仓库真机基线 100k 仅 0.45 s——**目录加载被沙箱文件系统拦截放大约 87×**，且每条目耗时几乎恒定，说明瓶颈是逐条目 I/O 而非 rvifm 算法。故这组绝对值**不可对外引用**，只能证明基准可复现、方法已知。

**vifm 大目录加载 / 两端 `:find` / `:grep` / `/` 搜索：未测。**
原因：vifm 与 rvifm 的加载、查找、内容匹配都在 TUI 事件循环内，无 headless 命令入口，本机无 TTY/交互桌面；vifm 亦无可脚本化的「加载目录并退出」参数。无可靠数字，不做估算。

## 4. 与「rvifm 应更小、更快」预期的差异分析

| 维度 | 预期 | 实测 | 是否相符 |
|---|---|---|---|
| 体积 | rvifm 更小 | 主二进制 30.6×、压缩产物 27.5× 于 vifm | **不符（显著更大）** |
| 冷启动 | rvifm 更快 | 慢约 7–8 ms（14–17%） | **不符（略慢）** |
| 大目录 / 搜索 | rvifm 更快 | vifm 侧未测，rvifm 侧环境失真 | **无定论** |

**体积为何更大（具体原因）**：

1. **静态链接整套 Rust 依赖**：rvifm 把 SSH（russh / rustls 系 crypto）、`syntect` 语法高亮、图片编解码（`image` + `ratatui-image`）、归档编解码（zip / flate2 / bzip2 / xz / zstd / 7z）、Office 解析（`office_oxide`）、PDF（`pdf-inspector`）、`regex`、`redb`、`tokio` 等全部编译进**单个静态可执行**；vifm 在 Linux 动态链接系统库，其 Windows `se` 构建也只把 ncurses 静态捆绑，体积仅 1.9 MB。
2. **release profile 未做体积优化**：`Cargo.toml` 的 `[profile.release]` 只设了 `panic = "unwind"`，未开 `strip` / `lto` / `codegen-units=1`，二进制保留符号表等非运行必需数据。
3. **重复打包两枚二进制（已修复）**：v1.6.0 及以前 `[[bin]]` 同时产出 `rvifm` 与 `rv`，归档里放两份各 58 MB 的文件，解压体积与压缩产物都近似翻倍（实测单枚 gzip 21.77 MB ≈ 现有 43.75 MB 的 49.8%）。2026-12-06 已由 ALIAS-REMOVE 移除 `rv`，只发 `rvifm`。

**启动为何略慢**：rvifm 进程需加载 58 MB 静态镜像（页载入、重定位、初始化内存开销）后才打印；vifm 镜像 1.9 MB，映射成本更低。这是**体积的连带后果**，不是算法回归。原「更快」主张指的是**运行时免外部进程**（内建归档/预览/opener，不必 spawn FUSE、fzf、外部看图器），这与「进程启动时间」是两个口径，不能混为一谈。

## 5. 改进策略（按收益/成本排序）

| 优先级 | 策略 | 收益 | 成本 | 状态 |
|---|---|---|---|---|
| 1 | **归档只发一枚二进制** | 下载体积实测可降约 **50%**（单枚 gzip 21.77 MB vs 43.75 MB），解压体积同比例下降 | 低；不需验证 exe 名依赖（只发 `rvifm`） | **已落地（ALIAS-REMOVE）：移除 `rv` 双 bin 与硬链接方案，归档只含 `rvifm`；本地同法实测两副本 38,417,691 B → 单份 19,207,384 B（-50.0%）** |
| 2 | **release profile 加 `strip = "symbols"` + `lto = "thin"`/`"fat"` + `codegen-units = 1`** | 移除符号等非运行数据；**已实测（PERF-TUNE-1，gnu 本地）：67,066,528 → 44,829,872 B（-33.2%）**，见 §7.7 | 低；`panic = "unwind"` 必须保留（pdf-visual 硬约束，AGENTS §5.5） | **已落地（PERF-TUNE-1）** |
| 3 | 体积敏感场景再评估 `opt-level = "s"` / `"z"` | 进一步减体积 | 中；可能牺牲运行时性能，需用 `docs/bench.md` 回归确认 | 需评估 |
| 4 | 重依赖按 feature 拆分（`syntect` / office / pdf / ssh 等）提供瘦身构建 | 可显著减体积 | 中高；影响零配置功能覆盖，与产品定位冲突，仅作可选构建 | 谨慎 |
| 5 | 冷启动随二进制变小而自然改善；另可延迟加载图标/主题/大静态表 | 缩短 TUI 首帧 | 中；需真实终端 TTY 首帧计时验证（当前未测） | 待验证 |
| 6 | 在 CI Linux 用 pty（`script` / `expect`）驱动两端 TUI 首帧，补齐「大目录 / 搜索」可比基准 | 把当前未测项变成可回归数字 | 高；需稳定的伪终端计时框架 | **已由下方 §7 的 Linux pty 实测部分补齐**（仍非真实终端显示） |
| 7 | **大目录首帧与常驻内存优化**（§7 实测：10 万条目 rvifm 首帧 2.36 s / 49.2 MB vs vifm 0.28 s / 24.1 MB） | 缩小 8.3× 的首帧差距与约 2× 的峰值内存；优先审视 `ListLoader`/`lazy_attrs` 与预览缓存常驻量 | 中高；需以 §7 方法做回归基准 | 建议立项 |
| 8 | **滚动时 `draw_widget` 优化**（§8：p50=34.55 ms，ratatui 已内建增量 diff） | 先细分 span 定位，再减少每帧变化字节；可选 CSI 2026 同步更新 | 低–中；方案矩阵与风险见 §8 | **已落地（PERF-DRAW 1/2/3）**；最新版本小目录首帧已反超 vifm 0.15（§9.2），大目录仍有 4.23× 差距 |

## 6. 结论与适用范围

- **成立范围**：Windows Server 2016 x64 原生、上述版本（vifm 0.14.5 / rvifm 1.6.0）与方法下成立。Linux 资产仅做体积参考、未运行；跨平台数字不可直接比较。**2026-12-10 最新版本复测见 §9（vifm 0.15 / rvifm 当前 HEAD release），本节结论按 2026-12-06 旧版本口径，不与 §9 混用。**
- **明确结论**：在**二进制体积**与**进程级冷启动**两项上，「rvifm 更小、更快」**不成立**——rvifm 体积约为 vifm 的 27–31 倍，冷启动慢约 7–8 ms（14–17%）。rvifm 的价值在于**免外部依赖的功能内建**（归档、图标、图片协议回退、opener、frecency 等），应以运行时能力而非安装体积衡量；体积/启动差距主要是静态链接与打包方式的代价，可通过 §5 的策略 1–2 以低风险显著收窄。
- **未测项（无数据，不估算）**：vifm 的大目录加载；双方的 `:find` / `:grep` / `/` 搜索；双方的 TUI 首帧。原因统一为「TUI 无 headless 入口 + 本机无 TTY」，以及本执行机文件 I/O 被沙箱拦截导致目录加载绝对值失真。**这些项已由下方 §7 的 Linux 同机 pty 实测部分补齐；Windows 段仍保持原结论，不混用口径。**

---

## 7. Linux 同机实测（2026-12-06，PERF-LINUX）

> 本节由 `PERF-LINUX-1` 在 Pop!_OS 24.04 Linux 真机执行；与 §1–§6 的 Windows 沙箱数据**分开**、不混用口径。所有数字均为本机实测；拿不到的标「未测」并写明原因，不做估算。

### 7.1 环境、版本与方法

- **执行机**：Pop!_OS 24.04 LTS，内核 `7.2.15-76070215-generic`，`x86_64`，8 vCPU，23 GiB RAM（可用约 16 GiB）。无交互桌面/真实 TTY 会话，TUI 用 Python `pty`（24×80，`TERM=xterm-256color`）驱动——是**伪终端首帧/按键响应**计时，不是真实显示器的视觉渲染计时。
- **环境隔离**：每次启动清空 `TMUX` / `STY` / `NO_COLOR` / `EDITOR` / `SHELL`，隔离 `HOME`，设置 `RVIFM_IMAGE_PROTOCOL_QUERY=0`（无终端响应时避免图形协议探测等待）。
- **vifm**：`0.14.5`，官方 `vifm-v0.14.5-x86_64.AppImage`（2,537,976 B）；计时用 `--appimage-extract` 解出的原生二进制 `usr/bin/vifm`（去掉 AppImage 运行时开销，该项单列）；另测本机安装版 `0.15`（`v0.14-503-gcd9fb2fa830b-dirty`，2026-09-14 编译）作旁证。
- **rvifm**：**发行产物体积与进程冷启动**用官方 `v1.6.0` musl 归档（`rvifm-v1.6.0-linux-x64-musl.tar.gz`）；**TUI 行为测试**用当前 HEAD 的本地 `cargo build --release`（`rvifm 1.6.0`，含 REPLACE-4 对带参内部命令行的修复——v1.6.0 线上包有该已知回归，见 TASKS REPLACE-4）。两者版本字符串相同但源码不同，已分列。
- **冷启动方法**：`subprocess` 启动并等待 `--version` / `--help` 退出，3 次预热 + 20 次采样 × 两轮，取中位数；`VmHWM` 由 `/usr/bin/time -v` 读取。
- **TUI 方法**：pty 内启动，等待「路径标记出现 + 首个条目出现」判定首帧；小目录 1 次预热 + 8 次采样，10 万条目 1+3 次；峰值内存由 `/proc/<pid>/status` 的 `VmHWM` 读取。搜索：首帧后注入按键，等待结果标记出现，1+6 次采样；按键注入耗时不计入。
- **数据目录**：5 文件小目录、10 万个空文件的扁平大目录、`deep/nested/FIND_TARGET_7QZ.txt` + `corpus/GREP_TARGET_7QZ.txt` 的搜索目录。

### 7.2 发行体积

| 项目 | 资产 | 压缩大小 | 解压总量 | 主二进制 |
|---|---|---|---|---|
| vifm 0.14.5 | `vifm-v0.14.5-x86_64.AppImage` | **2,537,976 B**（≈2.42 MiB） | **7,177,835 B**（≈6.85 MiB） | **2,101,000 B**（≈2.00 MiB） |
| rvifm 1.6.0 | `rvifm-v1.6.0-linux-x64-musl.tar.gz` | **50,215,732 B**（≈47.89 MiB） | **133,954,400 B**（≈127.7 MiB） | **66,977,224 B**（≈63.88 MiB） |

比值（rvifm / vifm）：压缩 **19.8×**、解压 **18.7×**、主二进制 **31.9×**。与 Windows 段方向一致（那里是 27.5× / 29.8× / 30.6×），但**不可跨平台直接比较**：vifm AppImage 动态链接系统库并把资源打包进 SquashFS，rvifm 是静态 musl 单文件。

### 7.3 进程冷启动与进程级内存

单位 ms，每格 3 预热 + 20 采样 × 两轮中位数。

| 二进制 | `--version` 轮1 / 轮2 | `--help` 轮1 / 轮2 | `VmHWM`（`--version`） |
|---|---|---|---|
| vifm 0.14.5 AppImage（含运行时包装） | 13.88 / 13.85 | 见附注 | 3,672 KB |
| **vifm 0.14.5 提取后的原生二进制** | **1.08 / 1.08** | 约 1.0 | **2,888 KB** |
| vifm 0.15 本机安装版（旁证） | 2.59 / 2.54 | 约 2.6 | 5,748 KB |
| **rvifm 1.6.0 musl 官方包** | **1.91 / 1.89** | 约 2.3 | **4,520 KB** |

- 公平口径（都取原生二进制）：**rvifm 比 vifm 慢约 0.8 ms（约 76%）**，峰值内存约 **1.57×**。AppImage 包装额外约 12.8 ms，不能算进 vifm 的进程启动能力；Windows 段曾出现 rvifm 慢 7–8 ms，Linux 上差距缩小到亚毫秒级。
- 本机旁证：`vifm 0.15`（本机源码构建、带 GLib/magic/X11）启动 2.55 ms，介于两者之间，说明构建方式对冷启动影响显著。

### 7.4 TUI 首帧与大目录

| 场景 | vifm 0.14.5（原生二进制） | rvifm 1.6.0（本地 HEAD release） | 比值 |
|---|---|---|---|
| 小目录（5 文件）首帧 | **6.54 ms**（n=8） | **32.47 ms**（n=8） | 4.96× |
| 10 万条目首帧 | **283.58 ms**（n=3） | **2,358.19 ms**（n=3） | 8.31× |
| 小目录 `VmHWM` | 5,080 KB | 14,376 KB | 2.83× |
| 10 万条目 `VmHWM` | 24,050 KB | 49,198 KB | 2.05× |

- 10 万条目下 rvifm 首帧慢约 8 倍、常驻内存约 2 倍，是本次 Linux 实测中差距最大的项目；与 §1 Windows 段「目录加载不可引用」不同，这里沙箱文件 I/O 拦截不存在，数字可作**本机同条件结论**。
- 首帧判定是「路径标记 + 首个条目出现」，**不等于 10 万条目全部加载完成**；完整加载耗时两端均无稳定可脚本化终点，标「未测」。
- 未测：真实终端图形协议（Kitty/Sixel/iTerm2）下的视觉渲染耗时——pty 无终端响应，无法计时。

### 7.5 搜索（pty 按键驱动；按键注入时间不计入）

| 操作 | vifm 0.14.5 | rvifm 1.6.0（本地 HEAD） | 说明 |
|---|---|---|---|
| `:find` 文件名查找 | **22.34 ms**（n=6） | **162.53 ms**（n=6） | rvifm 慢约 7.3×；两者都调用外部/内建遍历，入口语义相同 |
| `:grep` 内容搜索 | **20.54 ms**（n=6） | **未测** | rvifm 带参内部命令行在 pty 注入时被命令补全层拦截字符，无法可靠复现；需真实键盘验证，不做估算 |
| `/` 列表搜索 | **14.23 ms**（n=6） | **1.09 ms**（n=6） | **不可直接比较**：rvifm 是 incsearch（键入时实时跳转+高亮），Enter 仅确认；vifm 在 Enter 时执行。测量口径不同 |

- vifm 的 `:find` / `:grep` 默认调用外部 `find` / `grep`；rvifm 为内建实现。这是实现差异，不是结论优劣。

### 7.6 Linux 结论与对建议的修正

- **体积与内存**：Linux 同样不成立「rvifm 更小」——压缩产物 19.8×、主二进制 31.9× 于 vifm；TUI 常驻内存约 2–2.8×。§5 策略 1（归档去重）、2（strip/lto）在 Linux 同样适用。
- **冷启动**：公平口径下 rvifm 慢约 0.8 ms（76%），远小于 Windows 段的 7–8 ms；AppImage 包装使 vifm 表面启动变慢约 12.8 ms，识别这一点后结论才不被误读。
- **大目录**：新增实测证据支持 §5 **策略 7 立项**——10 万条目首帧 8.3× 差距、峰值内存 2×，是 Linux 上最值得投入的优化点。
- **搜索**：`:find` rvifm 慢 7.3×，但都属毫秒级；`/` 因 incsearch 口径不同不可比；rvifm `:grep` 未测不估算。
- **成立范围**：Pop!_OS 24.04 / 内核 7.2.15 / x86_64 / 上述版本 / pty 24×80 / 环境隔离条件下成立；不代表真实终端视觉性能、不代表 macOS / Windows，也不与 §1–§6 数字混用。

### 7.7 PERF-TUNE-1 体积优化实测（2026-12-06，本地 gnu 构建）

| 构建 | 主二进制（`stat` 字节） | 相对基线 |
|---|---|---|
| 基线（`panic = "unwind"`，无 strip/lto） | 67,066,528 B（≈63.95 MiB） | 1.00 |
| `strip = "symbols"` + `lto = "thin"` + `codegen-units = 1` | **44,829,872 B**（≈42.75 MiB） | **0.668（-33.2%）** |

- 方法与口径：本机 `cargo build --release --bin rvifm`（`x86_64-unknown-linux-gnu`），同一 rustc、同一源码、仅改 `[profile.release]`；`panic = "unwind"` 保留（pdf-visual 的 `catch_unwind` 边界，AGENTS §5.5）；零新增依赖。
- 与 §7.2 官方 musl 归档（50,215,732 B 压缩 / 66,977,224 B 主二进制）**不可直接相减**：这里是 gnu 动态链接本地构建，那里是 musl 静态发布产物；musl 侧的同类数字随 PERF-TUNE-2 验证后回填。
- 与 vifm 的比值仍按静态发布形态对比（§7.2 的 31.9×），本项只说明「同一构建方式下 strip/lto 可省约三分之一」，不改写对外结论。

### 7.8 归档单二进制实测（2026-12-06；PERF-TUNE-2 硬链接方案已被 ALIAS-REMOVE 取代）

| 归档方式 | 压缩产物 | 相对 |
|---|---|---|
| 两份独立二进制（v1.6.0 及以前：`rvifm` + `rv` 各 44,829,872 B） | 38,417,691 B（≈36.64 MiB） | 1.00 |
| **只发一枚 `rvifm`（ALIAS-REMOVE 当前方案）** | **19,207,384 B**（≈18.32 MiB） | **0.500（-50.0%）** |

- 方法：本机 GNU tar `tar czf`，比较「两枚独立二进制」与「只打包一枚 `rvifm`」；PERF-TUNE-2 曾用硬链接达到同字节数（本地验证 `tar tvf` 显示 `rv 连接到 rvifm`），但 ALIAS-REMOVE 直接移除 `rv`，不再需要硬链接步骤。
- CI 当前实现：release 矩阵 `binaries` 只有 `rvifm`（Windows `rvifm.exe`）；musl 目标矩阵、aarch64 静态 ELF 断言、SHA256SUMS 数量守卫 3（归档数）均不变；无新增依赖。
- 口径：本地 gnu 模拟只为验证减幅；真正三条 musl/windows 腿的归档在 tag run 产出，按 REL-8 不自动发版，待人工 tag 验收。

---

## 8. 渲染引擎方案对比（2026-12-10，PERF-RENDER-3）

> 本节是 `PERF-RENDER-1/2/3` 调研交付物，只给结论与方案矩阵，**不在本批改渲染引擎**。最终方向须用户确认后另行立项（见 AGENTS §3「下一个任务需要决策」）。

### 8.1 实测与前提纠偏

- 用户第三轮日志（`/tmp/rvifm.log`，38 帧，`~/Downloads` 按住 `j` 滚动）：`draw_widget` p50=34.55 / p90=39.44 / max=43.55 ms；`list_build` p50=13.20 ms；`buf_clone` p50=0.77 ms；`key` p50=0.02 ms。按正确帧对齐（cursor 事件在 draw_widget 之后记录）：pdf 8.97 ms、txt 10.86 ms 最快；目录 34.67 ms、gz 35.37 ms、js 35.55 ms、deb 33.28 ms 最慢——**慢与预览内容相关**。
- **纠偏 1**：ratatui 0.30.2 **已内建零分配增量渲染**（`Terminal::flush` → `BufferDiff`，仅变化单元格交给 `Backend::draw`）。「每帧全量重写所有单元格」的前提不成立；`draw_buf`/`weak diff` 在该版本不存在。
- **纠偏 2**：`draw_widget` span 包住整个 `terminal.draw(...)`，是「render 闭包 + diff/写 + syscall」的伞形计时，不能直接等同于「ratatui 渲染慢」。
- **纠偏 3**：vifm 是 ncurses 应用，增量刷新由 `doupdate()` 的虚拟屏/物理屏 diff 完成，与 ratatui 同类；不存在「vifm 自绘仅变化行 vs rvifm 全量重写」的机制差。
- **纠偏 4**：`PERF-LIST` 的 `list_build` ↓38% 已由 HEAD `1706a22`（PERF-LIST-REVERT）因滚动越界回归回退，不再作为已生效优化计入。

### 8.2 方案矩阵

| 方案 | 改动量 | 性能预期 | 兼容性风险 | 建议 |
|---|---|---|---|---|
| **A. 细分 span 定位**（`draw_widget` 拆成 render 闭包 / `flush` diff+写 / `Backend::flush` syscall 三段） | 极小（perf_log 加 3 span） | 不直接提速，但决定后续所有方向 | 无（disabled 时零开销约定不变） | **先做** |
| **B. 减少每帧变化单元格/字节**（目录 tree 缓存 `cloned()` 去拷贝、列表/预览样式稳定化） | 小–中（render/preview 局部） | 中：直接减少 diff 输出字节；与日志「预览内容相关」吻合 | 低：现有渲染回归测试覆盖，逐项可验证 | **推荐，A 之后** |
| **C. CSI 2026 同步更新**包裹 draw（`BeginSynchronizedUpdate`/`EndSynchronizedUpdate`） | 小（draw 前后两条命令） | 中：消除 4K/多窗格刷新撕裂闪烁；**不减字节量** | 中：不支持的终端由 crossterm 降级；tmux/byobu 透传需实测 | 可与 A/B 叠加 |
| **D. 行级 diff 包装**（`oxi_tui` 式 u64 行校验 / 自研 backend 层） | 高（新依赖或自研 Backend） | 中–高：只写变化行 | 中高：宽字符/VS16/尾格清理易错（ratatui `diff.rs` 已有大量边界修复） | 待 A 实测收益后再定 |
| **E. 换 `cursive`（retained mode）** | 极高（immediate-mode `render` 全量改写成 view 树） | 不确定：写入端仍是 crossterm | 高：双栏/覆盖层/键位模式全改 | **不推荐** |
| **F. 换 `ratatui-widgets`** | 低 | 无（widgets 不控制终端写入） | 低 | **无效** |
| **G. 自研最小渲染器**（仅写变化行） | 极高（重写 render + ANSI 协议 + 宽字符 + 图片协议链） | 理论高，实际与 ratatui 同类 | 极高：`ratatui-image` 协议链、主题图标、跨平台 | **不推荐** |

### 8.3 结论与待确认事项

- **没有「换个渲染器就解决」的选项**：所有候选写入端仍是 ANSI 字节流，而 ratatui 已在做与 vifm/ncurses 同类的增量 diff。
- **建议顺序**：A（细分 span，拿到真实成本归属）→ B（减少变化字节）→ C（按需加同步更新）；D 仅当 A 显示 diff/写仍是大头且实测收益明确时再评估；E/F/G 否决。
- **待用户拍板**：是否按 A → B → C 顺序立项落地；若用户希望直接试某方案（如 D），须先明确接受新依赖或自研成本。本报告完成后 PERF-RENDER 批次关闭，不发版（REL-8）。

---

## 9. 最新版本复测（2026-12-10，VIFM-COMPARE）

> 用户追加指令「使用最新版本测试，并更新文档中与 vifm 的对比数据」。本节全部为 2026-12-10 本机实测；§7 是 2026-12-06 的历史数据，**保留不覆盖**，两节因版本/目录规模不同不可直接相减。

### 9.1 环境、版本与方法

- **执行机**：同一台 Pop!_OS 24.04 Linux（x86_64），无真实 TTY，TUI 用 Python `pty`（24×80，`TERM=xterm-256color`）驱动。
- **vifm**：**0.15**（`/usr/local/bin/vifm`，源码编译于 2026-09-14，主二进制 7,248,640 B）。§7 用的是 0.14.5 AppImage，本节改用本机最新版。
- **rvifm**：**当前 HEAD 的 `cargo build --release`**（版本字符串仍为 1.6.0，含 2026-12-10 PERF-DRAW / PERF-OBS-5 / PDF-GATE / PREVIEW-AUDIT 全部修复），主二进制 44,908,512 B（gnu 动态链接；与 §7 的 musl 静态产物不同口径）。
- **环境隔离**：清空 `TMUX` / `STY` / `NO_COLOR` / `EDITOR` / `SHELL`，隔离 `HOME`，设 `RVIFM_IMAGE_PROTOCOL_QUERY=0`。
- **冷启动**：3 次预热 + 20 次采样 × 两轮，`--version` / `--help`，取中位数；`VmHWM` 取 `/usr/bin/time -v`。
- **TUI 首帧**：pty 内启动，等待「路径标记 + 首个条目 marker」同时出现；每端 1 次预热，小目录（5 文件）8 次、10k 空文件目录 3 次采样，取中位数。

### 9.2 实测结果

| 项目 | vifm 0.15 | rvifm HEAD release | 比值（rvifm/vifm） |
|---|---|---|---|
| 主二进制大小 | **7,248,640 B** | **44,908,512 B** | **6.20×** |
| `--version` 冷启动（中位数） | 2.69 ms | **2.25 ms** | **0.84×（rvifm 快 0.44 ms / 16%）** |
| `--help` 冷启动（中位数） | 2.66 ms | **2.22 ms** | 0.83× |
| `VmHWM`（`--version`） | 5,544 KB | 5,820 KB | 1.05× |
| 小目录 TUI 首帧（n=8） | 34.54 ms | **16.37 ms** | **0.47×（rvifm 快 2.1×）** |
| 10k 条目 TUI 首帧（n=3） | **59.50 ms** | 251.64 ms | **4.23×（rvifm 慢）** |

- 首次采样有冷页缓存影响（vifm 曾出现 204 ms 首样本），已按 1 次预热排除。
- 10k 不是 §7.4 的 10 万条目，**不可直接与 8.31× 比较**；只能说明同一规模下 rvifm 仍慢约 4 倍，差距较 §7 的 100k 场景缩小但方向一致。

### 9.3 与 §7 结论的差异及原因

- **体积**：仍不成立「rvifm 更小」，但口径变了——gnu 动态构建对源码编译的 vifm 是 6.20×，远小于 §7 静态 musl 对 AppImage 的 31.9×。两者对比对象不同，不可混用。
- **冷启动反转**：§7 中 rvifm 慢约 0.8 ms，本节 rvifm 快约 0.44 ms。差异来自两端构建方式（musl 静态 vs gnu 动态）与 vifm 版本（0.14.5 AppImage vs 0.15 本机源码编译）；**结论口径必须以同节同版本为准**。
- **小目录首帧反转**：§7 中 rvifm 慢 4.96×，本节快 2.1×。这与 PERF-DRAW（A 细分 span / B 目录 tree 缓存去整棵克隆 / C CSI 2026）、PDF-GATE 与 PREVIEW-AUDIT 的预览门控修复方向一致，但本节是 pty 伪终端首帧、非真实显示，不能据此宣称视觉体验已追平。
- **大目录仍是主要差距**：10k 首帧 4.23×，支持 §5 **策略 7（大目录首帧与常驻内存优化）**继续立项。
- **未测项**：真实终端图形协议视觉渲染、100k 同规模复测、双方 `:find`/`:grep`/`/` 搜索的最新版对比（上节数据为 2026-12-06 旧版，未重测，不混用）。
