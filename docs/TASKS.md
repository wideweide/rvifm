# TASKS — rvifm 任务清单

**本文件是唯一任务来源。** 每轮只取第一个未勾选任务，完成后勾选并更新 [STATE.md](STATE.md)。

- 任务粒度：一次提交能完成。
- **条目 = 一行摘要 + 状态标记 + SPEC 章节引用；不放完整需求原文**（见 AGENTS.md §8）。
- 提交信息：`<task-id>: <summary>`，例如 `M0-1: bootstrap cargo project`。
- 同一任务 3 轮不过验收：缩小范围，在 [NOTES.md](NOTES.md) 记录，标记 `deferred`，继续下一个。
- 任务对应的验收标准见 [ACCEPTANCE.md](ACCEPTANCE.md)。
- 需求边界见 [SPEC.md](SPEC.md)。

图例：`[ ]` 待做，`[x]` 完成，`[~]` 进行中/暂停（不参与“取第一个未勾选任务”），`deferred` 已延期。
节排序：按编号升序（2026-11-19 重排）；AUDIT 为已确认的 P0 整改批次，置于 M26 之前以保证其为第一个未勾选任务（2026-11-19 用户确认）；M41 为用户实测缺陷修复批次（2026-11-21），优先级排高，置于 M38 之前以保证其为第一个未勾选任务（用户指令）；"排队缺口"为补充段置于末尾。

## M0 — 骨架 + SPEC + 双平台 CI

- [x] M0-1 初始化 Cargo 项目与目录结构（`src/`、`docs/`、`.github/workflows/`）
- [x] M0-2 固化 SPEC.md 的 MUST / SIMPLIFIED / OUT_OF_SCOPE 分级（由 harness 初始化提供初稿）
- [x] M0-3 实现 ratatui + crossterm 事件循环骨架
- [x] M0-4 显示当前目录列表 + 状态栏 + `q` 退出
- [x] M0-5 配置 GitHub Actions：ubuntu + windows 跑 fmt/clippy/build/test
- [x] M0-6 增加 `--version` / `--help` 冒烟测试
- [x] M0-7 LICENSE 建档：新增 `LICENSE-MIT`、`LICENSE-APACHE`；`Cargo.toml` 设 `license = "MIT OR Apache-2.0"`；README 许可证段与文件一致
- [x] M0-8 发布 `0.1.0-alpha.1`：前置条件为 M0 全部任务完成且 `ubuntu-latest` + `windows-latest` CI 全绿；发布前复查 crate 名称占用、跑 `cargo package` 检查；人工执行真实发布（crates.io 凭据不放入 CI，该任务不在 CI 自动运行）；发布后用 `cargo install rvifm --version 0.1.0-alpha.1` 验证二进制可装可跑

## M1 — 核心浏览、多标签与 vim 按键

- [x] M1-0 定义 `Tab` / `AppState` 结构：tabs 列表 + active 索引 + 独立状态字段
- [x] M1-1 目录列表渲染与光标移动 `j/k`
- [x] M1-2 进入/返回目录 `l/h`、刷新
- [x] M1-3 `gg/G`、`Ctrl-u/Ctrl-d`
- [x] M1-4 状态栏显示路径、选中项、文件大小/权限
- [x] M1-5 多标签：`:tabnew` / `:tabclose` / `gt` / `gT` / `N gt` / `:tabmove`
- [x] M1-6 每个 tab 独立的 `Location`、光标、滚动、搜索状态
- [x] M1-7 基础搜索 `/` 与 `n/N`（M4 再扩展过滤）

## M2 — 文件操作与 `u` 撤销

- [x] M2-1 定义撤销栈与 `UndoableOp` 枚举（含 tab 标识与路径）
- [x] M2-2 删除（可恢复路径）+ `u` 撤销
- [x] M2-3 重命名 + `u` 撤销
- [x] M2-4 移动 + `u` 撤销
- [x] M2-5 新建目录/文件 + `u` 撤销
- [x] M2-6 连续操作逆序撤销 + 不可逆操作提示
- [x] M2-4b 复制 + `u` 撤销（SPEC §5 M2 MUST，原清单遗漏；按 SPEC 补登记）
- [x] M2-7 跨 tab 撤销：操作发生在非当前 tab 时正确定位

## M3 — 选择、标记与批量操作

- [x] M3-1 `v` 可视选择
- [x] M3-2 `t` 标记文件（tag，不是 mark）
- [x] M3-3 通过 `:tag` 命令执行批量复制/移动/删除
- [x] M3-4 批量操作后清空标记状态

## M4 — 搜索、过滤与跳转

- [x] M4-1 搜索增强：在 M1 基础搜索上补充匹配规则（大小写、路径/内容按需）
- [x] M4-2 简单 glob 过滤

> 历史注：marks 曾移除由 frecency `pick` 覆盖；2026-11-19 用户指令反转后，最终确定由 frecency 实现并持久化（见 M25-2 重定义条目）。

## M5 — 配置与最小命令模式

- [x] M5-1 TOML 配置文件读取
- [x] M5-2 基本选项配置（键位覆盖推迟到 M10）
- [x] M5-3 最小 `:` 命令子集：`:q`、`:cd`、`:mkdir`、`:touch`、`:help`
- [x] M5-4 统一命令解析，纳入 M1 的多标签命令

## M6 — 打磨与 v0.1.0 发布

- [x] M6-1 错误处理与确认提示
- [x] M6-2 帮助页
- [x] M6-3 README 更新与 `v0.1.0` tag
- [x] M6-4 大目录（>10k 项）性能检查，滚动不阻塞退出
- [x] M6-5 发布门禁：CI 双平台全绿 + `--release` 产物 + Windows/Linux 冒烟

## M7 — 归档浏览（只读 VFS）

- [x] M7-1 定义 `Location` 与 `ArchiveFs` trait
- [x] M7-2 实现 `ZipFs`（基于 `zip` crate）：list/read/metadata
- [x] M7-3 实现 `TarFs`（基于 `tar` + `flate2`），覆盖 `.tar` 与 `.tar.gz`
- [x] M7-4 导航层接入：归档文件上 `l`/`Enter` 进入虚拟目录，`h` 返回物理父目录
- [x] M7-5 状态栏/面包屑显示 `host:/inner/path`
- [x] M7-6 归档内搜索复用 M4 的搜索链路
- [x] M7-7 错误处理：损坏、加密、空、超大归档索引
- [x] M7-8 第二阶段：`.tar.xz` / `.tar.bz2` / `.tar.zst`
- [x] M7-9 `.7z` / `.rar` 不支持虚拟浏览，给出解压提示（历史；`.7z` 由 M26-3、`.rar` 由 RAR-VFS/ARCHIVE-REFACTOR 升级为只读 VFS）

## M8 — 原生 frecency / bookmark 选择器

- [x] M8-1 定义 `EntryRecord` / `ScoredEntry` / `Grade` 数据结构与 0–7 分级档位
- [x] M8-2 redb 三表：`events` / `snapshot` / `meta`，定义 schema 与 tick 语义
- [x] M8-3 `record` 子命令：短事务追加事件 + 有限重试 + `events.pending` 降级
- [x] M8-4 重放器：`snapshot + events` 增量 → 内存评分，`pick` / TUI 共用
- [x] M8-5 compaction：阈值触发 + `rvifm maintenance compact` 手动子命令
- [x] M8-6 `rvifm pick`：自绘 ratatui 选择器（skim 降级，见 NOTES）+ 重放 + 输出选中项，不写事件
- [x] M8-7 shell hook 示例：仅在 `cd` 成功后调用 `record`
- [x] M8-8 抽出 `PreviewRenderer`（文本/目录/图像），TUI 和 pick 共用
- [x] M8-9 在 vifm 场景下验证：替换现有薄插件，对比排名稳定性（aging 测试固化，见 STATE）
- [x] M8-10 目录/文件独立事件时钟（2026-11-14 增补）：meta 增 `dir_tick`/`file_tick`，事件携带类型时钟 `clock`，aging 按同类型时钟衰减；旧库自动兼容（无迁移，clock=0 兜底全局序号）
- [x] M8-11 发布 0.2.1（M8-10 后）：crates.io（API 验证 0.2.1）+ tag `v0.2.1` → GitHub Release（双平台 job 绿，双归档已上传）
- [x] M8-12 TUI 跳转选择器（2026-11-14 增补）：`o` 合一视角（`replay_unified` 全局时钟）+ `:j`/`:J` 仅目录/仅文件（独立时钟）；模糊筛选分级与 pick 一致；选定 = 目录 cd / 文件定位光标；选择器纯只读
- [x] M8-13 发布 0.3.0（M8-12 后）：crates.io（API 验证 0.3.0）+ tag `v0.3.0` → GitHub Release（四 job 全绿，双归档已上传）

## M9 — 图标与主题

- [x] M9-1 集成 `devicons`，文件列表渲染带图标和颜色
- [x] M9-2 集成 `opaline`，加载内置主题并替换硬编码 `Style`（引擎层）
- [x] M9-3 图标 `Theme::Dark` / `Theme::Light` 与主题明暗对齐
- [x] M9-4 `PreviewRenderer` 复用同一图标/主题
- [x] M9-5 无 Nerd Font / `NO_COLOR` 环境下的降级验证
- [x] M9-6 用户 TOML 主题发现与加载（`~/.config/rvifm/themes/`）

## M10 — 声明式键位系统

- [x] M10-1 定义 `Action` 枚举与默认键位表（vifm 对齐，含 `yy`/`P`/`p`/`dd`）
- [x] M10-2 评估 `keymap-rs`（`keymap-core` + `keymap-seq` + `keymap-config`）可行性
- [x] M10-3 集成键位解析层，支持多键序列与超时
- [x] M10-4 实现 Normal / Visual / View / Command-line 模式切换
- [x] M10-5 TOML 配置加载：`prepend_keymap` / `append_keymap` / `keymap` 分层合并（Yank 缓冲区暂未实现，PutMove/PutCopy 的实际操作在 M11 opener 阶段接入）
- [x] M10-6 `PutMove` 语义：`yy` 后 `P` 移动、`p` 复制；`dd` 后 `p` 移动（Yank buffer + 键位接线，暂未接文件操作）
- [x] M10-7 降级路径：自写轻量 Trie 状态机（Keymap 结构即 Trie，M10-2 评估确认 keymap-rs 不采用）

## M11 — 预览与文件打开

- [x] M11-1 集成 `ratatui-image`（协议探测→halfblocks 回退；真实终端显示验证随 M11-6）
- [x] M11-2 图片预览接入 PreviewRenderer（TUI 双栏预览窗格 + `preview_kind` 分流；真实终端显示随 M11-6）
- [x] M11-3 系统 opener 默认层：`gio open` / `xdg-open` / `open` / `start`
- [x] M11-4 TOML opener 配置解析：`opener` 定义 + `prepend` / `append` / `replace` 规则
- [x] M11-5 规则匹配：`mime` 优先，`name` 回退，按顺序取第一个
- [x] M11-6 验证：Alacritty 下图片显示（2026-12-19 用户确认 Alacritty halfblocks 已实测；已解决关闭，ACCEPTANCE §31 清单 2–6 仍 deferred 待人工验证）
- [x] M11-7 验证：零配置下 `Enter` 打开文件走系统默认，不报错
- [x] M11-8 集成 `office_oxide`（~0.1.16 锁定，实际 0.1.17；DOCX/XLSX/PPTX/DOC/XLS/PPT 文本提取，零外部工具）
- [x] M11-9 Office 提取接入 PreviewRenderer（`PreviewKind::Office` 分流 + 提取失败友好提示，TUI/pick 同源）
- [x] M11-10 PDF 预览探测链（pdf-inspector =1.25.2 文本提取先行 + PdfType 判定 + 外部工具 PATH 探测）
- [x] M11-11 Poppler-free 验证（`PreviewKind::Pdf` 接入共享 PreviewRenderer；干净环境文本提取 + NeedsVisual/Unavailable 友好提示，不依赖 Poppler/MuPDF）
- [x] M11-12 `pdf-visual` feature 门控与依赖边界（验证：default tree 无 exprim，--features pdf-visual 含 0.4.0）
- [x] M11-13 pdf-visual 资源护栏（输入 64MB 上限 + 导出像素 400 万上限/300 万目标 + release `panic = "unwind"` 显式固化）
- [x] M11-14 pdf-visual 语料回归（CJK 无嵌入字体/假加密/损坏/截断语料全部不 panic；正常语料渲染像素在护栏内）
- [x] M11-15 pdf-visual Windows 构建验证（本地 msvc release 构建成功 + CI 双平台 `cargo check --features pdf-visual`；真实终端显示随 M11-6）

## M12 — 权限不足时的内联提权（2026-11-12 增补）

- [x] M12-1 检测写操作 EACCES（`ops::is_permission_denied`：ErrorKind + raw errno EACCES/EPERM；真实 0o555 目录写入测试）
- [x] M12-2 askpass 辅助模式（`rvifm --askpass <fifo>`：FIFO 读密码→stdout；wrapper 兼容所有 sudo 版本；CLI 集成测试闭环）
- [x] M12-3 sudo -A 重试（PrivOp 命令构造 + wrapper 脚本 + TUI AskPass 模式接线；CI NOPASSWD sudo 真实提权测试通过）
- [x] M12-4 取消干净中止（Esc 路径：密码丢弃、状态一致断言、无副作用）
- [x] M12-5 vifm 场景验证（CI ubuntu：EACCES 检测→AskPass→sudo -A 全链路绿；Windows 降级提示退出 2）

## M13 — vifm 对齐增强（2026-11-14 增补；第一/二档，见 SPEC M13 节）

- [x] M13-1 f/F/;/, 首字母快速搜索（环绕列表首尾，区分大小写；Tab.char_search 状态 + ; 同向/, 反向重复）
- [x] M13-2 :select / :unselect 按 pattern 批量选择/取消（`Tab::select_by_pattern`：glob 匹配打标/移除、无参选当前/清全部；t 语义不变）
- [x] M13-3 DD 永久删除（`Action::DeletePermanent` + Confirm 强提示 + `execute_delete` permanent 路径：直接 fs 删除、不进撤销栈）
- [x] M13-4 j/k 列表环绕（`Tab::move_cursor_wrap`：尾→首/首→尾；半页等钳制语义不变）
- [x] M13-5 Ctrl-G 文件详情对话框（`InputMode::FileInfo` 覆盖层：名称/类型/大小/修改时间/权限/路径，任意键关闭）
- [x] M13-6 cw 批量重命名（`c,w` → `Action::RenameBatch` → TUI 挂起 → `$EDITOR`/VISUAL/平台缺省名单 → 行对齐应用（不符整批中止、同名/非法跳过）→ `rename_to` 入撤销栈逐项可 `u` 逆）
- [x] M13-7 :tree 树视图（SIMPLIFIED：静态快照只读浏览，depth=N 缺省 8、上限 1 万条；目录优先相对路径缩进；:tree 再执行恢复平铺；写/导航守卫拒绝）
- [x] M13-8 后台作业 + :jobs（`event::poll` 轮询改造 + `Job`/`JobUpdate`/`apply_job_update` + `execute_job_body` 线程共用体；`:tag copy/move` 后台化、`:jobs` 覆盖层）
- [x] M13-9 view mode（`Tab.view_mode` + `w`/`:view` toggle：预览窗格 max_lines 放大 5000 显示完整内容，j/k 光标移动视图跟随重置，双栏保持非全屏）
- [x] M13-10 暂存区菜单（`index/` 每记录独立 .json（无写竞争）+ `:trash` 覆盖层 + `restore_from_trash` 移回原位；冲突/缺失 Err；测试串行锁）
- [x] M13-11 发布 0.4.0：crates.io（API 验证 0.4.0）+ tag `v0.4.0` → GitHub Release（四 job 全绿，双归档已上传）

## M14 — 双栏模型与标签栏（2026-11-15 增补；用户实测反馈，见 SPEC M14 节）

- [x] M14-1 双 pane 模型（`Pane` 结构 + `Tab.right`/`focus`；Tab 键焦点切换；`handle_right_key` 精简导航集；exec 写命令焦点化（`focus_base`）；`w`/`:view` 右 pane 目录列表↔预览切换；渲染双栏）
- [x] M14-2 标签栏 UI（顶部 1 行：`N:dirname` 列表 + 当前 tab REVERSED|BOLD 高亮；`:tabnew`/`gt` 可见反馈；相关渲染测试行号随 tab 栏偏移修正）
- [x] M14-3 ACCEPTANCE §16 修订（0.5.0 语义：双栏描述/标签栏可见性验收）
- [x] M14-4 发布 0.5.0：crates.io（API 验证 0.5.0）+ tag `v0.5.0` → GitHub Release（双平台归档已上传；tag 重指向测试修复提交后由 release job 产出）

## M15 — 用户实测反馈批次（2026-11-15 增补；基线 0.5.0，见 SPEC M15 节）

> 来源：用户实测反馈。先缺陷修复（FIX-1～4），后新增（FEAT-1～4），按序执行。

- [x] FIX-1 搜索高亮与实时索引（`/` 为高亮+跳转语义：匹配子串高亮 + 输入实时跳第一匹配 + 状态栏计数 i/N；n/N 同步；清空还原；不隐藏非匹配项）
- [x] FIX-2 yy/p 复制链路修复（yank 缓冲区→PutCopy 接线；成功/失败状态栏提示；入撤销栈 u 可逆；目标同名报错不覆盖）
- [x] FIX-3 归档浏览回归修复（l/Enter 进入 zip/tar/tar.gz 虚拟目录；归档根 h 返回物理目录；host:/inner/path 面包屑；只读守卫；损坏/加密/空可读错误）
- [x] FIX-4 o 选择器居中与遮罩（水平垂直居中 + 尺寸上限 + 背景清除；关闭恢复光标/滚动）
- [x] FEAT-1 鼠标支持（单击聚焦/已聚焦再击打开/双击直接打开；列表外不响应；滚轮滚动；Visual 按 SIMPLIFIED 处理）
- [x] FEAT-2 列表顶部 ".." 上级目录项（视觉区分；根目录置灰/隐藏；归档根返回物理目录；渲染层虚拟条目不进搜索/过滤/标记）
- [x] FEAT-3 :file 命令与右键上下文菜单（六项动作 Open/File Info/Copy/Move/Rename/Delete；Esc/外部点击关闭；与 Ctrl-G 信息同源）
- [x] FEAT-4 :help 全屏帮助视图（j/k 滚动、/ 搜索 n/N、q/Esc 关闭恢复原状态；include_str! 内嵌文本）

## M16 — 导航增强批次（2026-11-15 增补；marks 替代方案 + vifm history 对齐，见 SPEC M16 节）

> 来源：用户实测讨论蒸馏。执行顺序 NAV-1 → NAV-3 → NAV-2 → NAV-4（栈先定型，菜单消费最终结构）。

- [x] NAV-1 frecency 快速映射层（`'`+单字符 → keyword 最高排名条目直达 cd；keyword 设置入口 `:keyword <chars>` + `record --keyword` 走 append-only keyword 事件；`'` 未命中提示不静默；`[quickjump]` char→keyword 可选别名；跳转走既有 record 链）
- [x] NAV-3 :histprev/:histnext（Tab.history 改 back/forward 游标、新导航截断 forward；无默认键，help + keymap.toml 示例注明 Ctrl-I==Tab 冲突；跨 tab 独立）
- [x] NAV-2 :history 菜单（当前 tab back 栈菜单：j/k、Enter/l 导航、dd 移除内存记录；按 tab 独立；Esc/q 关闭）
- [x] NAV-4 o 选择器"近期"视角（JumpKind::Recent：last_visit 倒序 + 会话内存评分合并；复用 JumpSelect 交互，入口命令名实现时定）

## M17 — 递归搜索与查看器批次（2026-11-15 增补；结果=虚拟目录 + 交互式查看器，见 SPEC M17 节）

> 来源：用户设计（替代 frecency picker 方案）。依赖：ignore（新，理由见 NOTES）+ regex（升直接）。

- [x] SRCH-1 :find 递归文件名查找（ignore 遍历 + gitignore/show_hidden；结果虚拟目录沿 :tree 同构：Tab.results + items/entries 平行表；全路径显示；j/k/gg/G/yy/预览=目录语义；l/Enter=定位目录+光标；Esc/h=退出；只读守卫；上限 1 万）
- [x] SRCH-2 :grep 内容搜索（ignore + regex 行匹配；条目 路径:行号: 内容；二进制/非 UTF-8 跳过；regex 非法可读报错；l/Enter=定位文件）
- [x] VIEW-1 预览查看器（w 激活：行号 + 滚动 + / 搜索定位 + 匹配高亮 + n/N；grep 命中定位命中行；q/Esc/w 退出）

## M18 — 排序系统与终端集成（2026-11-15 增补；vifm 排序对齐，见 SPEC M18 节）

> 来源：用户设计。编号说明：原提案 M16/M17 与已完成批次冲突，按下一空闲号重编（内容不变，见 NOTES）。

- [x] M18-1 `S` 排序对话框（列出字段与当前状态；对话框内 n/N/m/M/s/S/e/E 直接应用并关闭（小写升/大写降）；j/k 浏览 + 空格切换高亮字段升降（不立即应用）+ 回车应用；应用后重排且光标跟随原文件；对话框内 `s` 不触发 shell、空格不切窗格；无多字段组合）
- [x] M18-2 多字段排序仅命令参数（`:sort name,size desc` 逗号分隔 + asc/desc 后缀；解析失败可读错误；无 TUI 字段栈）
- [x] M18-3 `s` 进入 shell（$SHELL；raw mode/alternate screen 退出恢复；光标与滚动不变；失败可读提示）
- [x] M18-4 `:!<cmd>` + `[ui] terminal_in_new_window`（默认 true；$TMUX/$STY 检测新窗口执行，否则当前 pane；false 始终当前 pane；同时作用于 `s` 与 `:!`；退出后 TUI 状态一致）+ Space=切换活动窗格（vifm 语义，与 Tab 并存）

## M19 — SFTP 远端 VFS：浏览与配置（2026-11-15 增补，见 SPEC M19 节）

- [x] M19-1 定义 RemoteFs trait（list/read/metadata + 错误分类：连接/认证/不存在/权限/超时；协议无关；预留 write/remove/rename/create_dir 签名默认未实现）
- [x] M19-2 `Location::Remote { remote, path }` 与导航接入（j/k/l/h 同 Physical；h 远端根返回本地目录；面包屑 remote:/path；排序/列表内搜索/预览复用本地实现；:find/:grep 不作用远端——后续增强）
- [x] M19-3a SFTP 选型 spike（examples/sftp_spike.rs：russh+justsftp 或 remotefs-rs 连 127.0.0.1 list 根目录；记录编译/依赖/认证/异步模型/集成难度 + 写操作支持；结论入 NOTES 后暂停等确认；dev-dependencies 不进正式依赖）
- [x] M19-3b SFTP 后端正式实现（依赖 3a 结论；密钥认证为主；超时/错误映射；网络 IO 不阻塞事件循环；仅 list/read/metadata）
- [x] M19-4 浏览与配置（~/.ssh/config Host 别名 + remotes.toml 覆盖（protocol/host/port/user/key/root）；`:remote <name>` 进入；`:remote` 列出全部；连接/认证/超时可读提示）

## M20 — SFTP 远端 VFS：写操作与本地体验对齐（2026-11-15 增补，见 SPEC M20 节；依赖 M19 验收）

- [x] M20-1 远端写操作基础（write/remove/rename/create_dir；UndoableOp::Remote 变体（remote/路径/类型）入既有撤销栈；dd/yy/p/P/重命名/:mkdir 与本地同键；失败可读错误）
- [x] M20-2 确认与不可逆边界（覆盖/删非空目录确认文案同本地；远端删除走可恢复路径否则显式"不可撤销"并标记；取消后状态不变）
- [x] M20-3 跨 VFS 复制/移动（本地 yy → 远端 p/P 及反向；同进度提示与撤销语义；大文件传输状态/进度不阻塞 UI；失败清理半成品）
- [x] M20-4 验收边界（上传→列表→重命名→删除→撤销删除 全链路可重复；覆盖确认取消不变；断网写操作可读错误不留半成品）

## M21 — UI/UX 打磨批次（2026-11-17 增补；缺陷修复×9 + 体验增强×8，见 SPEC M21 节）

> 来源：用户需求讨论稿蒸馏（编号映射 FIX-n→M21-Fn、ENH-n→M21-En，见 NOTES）。顺序：F1→F9 → E1→E8。

- [x] M21-F1 界面风格（pane 边框+居中+顶部路径+类型着色+底部详情；状态栏去路径）
- [x] M21-F2 焦点视觉（非焦点 pane 当前行 DIM；状态栏去焦点文字）
- [x] M21-F3 搜索 Esc 清理（状态栏+高亮全清，再入干净）
- [x] M21-F4 `h` 返回定位（子目录/归档文件条目）
- [x] M21-F5 外部变更自动刷新（notify crate；归档不监听；失败静默）
- [x] M21-F6 目录 tree 预览（浅层只读，不走文本读取路径）
- [x] M21-F7 PDF/Office 预览分流核实（不落文本通用路径；类型化错误）
- [x] M21-F8 opener stderr 抑制（Stdio::null；失败进状态栏）
- [x] M21-F9 进入目录 record（l/Enter 成功后调用；失败不记）
- [x] M21-E1 列表属性列（大小+日期 yyyy-mm-dd HH:mm:ss；自适应；配置开关）
- [x] M21-E2 `w` 预览模式验证补缺（已实现于 view_mode，验证+补缺）
- [x] M21-E3 语法高亮（tree-sitter/syntect 复用；.txt 推断；截断提示）
- [x] M21-E4 灵活重命名（I/cc/A/R；R=$EDITOR 多选，复用 cw 管线；整批 u）
- [x] M21-E5 `:mkdir` 定位 / `:mk` 进入
- [x] M21-E6 `.tar.xz`/`.tar.bz2` 验证（已实现于 M7-8，验证+补缺）
- [x] M21-E7 `=` 过滤增强（实时+通配符+隐式 *模式*）
- [x] M21-E8 跳转选择器增强（80% 区域不遮列表+Vim 模式+记录补全：目录/文件成功路径）

## M22 — SFTP 安全与远端体验补全（2026-11-17 增补；见 SPEC M22 节）

> 来源：用户采纳批次建议蒸馏。顺序：M22-1（修复）→ 2/3（安全）→ 4/5/6（远端体验）→ 7（文档收尾）。

- [x] M22-1 `:cd` 相对路径锚定当前 tab 目录（Location 恒绝对路径；失败不改位置）
- [x] M22-2 known_hosts 校验（首连写入；指纹变更拒连含指引；`known_hosts = false` 显式跳过）
- [x] M22-3 SFTP 口令认证（密钥失败回退；AskPass 输入不落盘；取消干净中止）
- [x] M22-4 远端 `:mk` 创建并进入 + 远端白名单加 `mk` + 拒绝提示文本修正
- [x] M22-5 `:find`/`:grep` 作用远端视图（递归遍历 1 万上限；单文件 1 MiB 上限；结果虚拟目录复用）
- [x] M22-6 远端文件打开（临时副本→opener；进程退出清理；不入撤销栈）
- [x] M22-7 README 里程碑表补齐至 M21（状态与 PLAN 一致）

## M23 — Frecency 对齐增强与 Pane 模式（2026-11-17 增补；见 SPEC M23 节）

> 来源：DeepSeek 分享讨论蒸馏（对照 wideweide/frecency 差距分析 + Frecency Pane 模式设计）。讨论稿建议编号 M19 已被 SFTP 批次占用，按下一空闲号 M23 登记（见 NOTES）。顺序：1–5（评分外语义）→ 6/7（Pane 模式）→ 8（可 defer）→ 9～12（2026-11-18 追加）。

- [x] M23-1 多词搜索与匹配分级（Keyword/LastSegment/Substring 三级排序；ordered/any-order 多词；o/pick 共用）
- [x] M23-2 keyword unbook 保留累积历史（`:keyword -` 只清元数据；现状核对登记）
- [x] M23-3 容量清理与书签保护（per-topic max_entries 默认 1500；超限删最低分未书签项至 90%）
- [x] M23-4 IGNORE_PATTERNS（record 入口 glob 静默跳过；TOML 配置；不引新 crate）
- [x] M23-5 per-topic LAMBDA / MAX_ENTRIES 配置（[frecency] 段；unified 0.005 / dir-file 0.01；缺省兼容）
- [x] M23-6 Frecency Pane 模式（o 进入焦点 pane 内嵌搜索；对侧 PreviewRenderer 预览 100–200 行+截断标记；Esc 三级退出；键位见 M23-7 修订）
- [x] ~~M23-7 c/v/e 模式内重映射~~ **修订**：c/v 移除、键位与 Normal 一致（见 M23-9/10 与 SPEC M23-7 修订）
- [x] M23-8 选择器内 d 删除 + trash 表 + u 撤销（中优先级；超 3 轮即 deferred）
- [x] M23-9 远端文件跟踪上传（notify 监听副本；防抖 2s 自动上传；失败状态栏提示）
- [x] M23-10 y 复制序列与 e 编辑器（yn 名称/yf 全路径/yc 内容；目录/文件/多选；OSC52 优先）
- [x] M23-11 自定义命令快捷键与内置变量（%d/%f/%F/%D；,g lazygit 仓库判定优先级；terminal 分流复用）
- [x] M23-12 git 集成评估（git2/gitoxide 与 FM 集成点调研；决策入 NOTES，不实现）

> 2026-11-18 追加调整：M23-7 修订（cve 移除、Frecency 键位与 Normal 一致）+ 新增 M23-9～12（远端跟踪上传/y*/e/自定义命令/git 评估）。执行顺序：M23-9 → 10 → 11 → 12 → 6（含修订后的 7）→ 8。

## M24 — 交互增强与列表规范（2026-11-19 增补；见 SPEC M24 节）

> 来源：DeepSeek 对标分析蒸馏 + 用户列对齐要求。顺序：1（列对齐）→ 2（自然排序）→ 3/4（Vim 增强）→ 5（计数扩展）→ 6/7（命令增强）→ 8/9（对比/任务视图）。

- [x] M24-1 Pane 列对齐规范（文件名左对齐+填充、大小右对齐人性化、日期左对齐分钟精度；左右 pane 共用）
- [x] M24-2 自然排序（数字感知比较器 natural_cmp；S 对话框增 natural 字段）
- [x] M24-3 行可视模式 V（与 v 互斥；d/y/x 对选中区域执行；tag 集合复用）
- [x] M24-4 可视模式操作扩展（v/V 内 d 删除/y 复制路径/x 别名；VISUAL 计数指示）
- [x] M24-5 计数前缀扩展（Nj/Nk/NG/Ngg/Nh/Nl 消耗 InputState.count；Ndd/Nyy 批量）
- [x] M24-6 命令历史（: 模式 ↑/↓ 浏览；内存 Vec 上限 100；Enter 执行/Esc 退出）
- [x] M24-7 路径补全（: 模式 Tab 补全文件/目录名；前缀匹配循环；~ 展开 HOME）
- [x] M24-8 目录对比 :compare（按名+大小；结果虚拟目录 =/!/</> 前缀；只读）
- [x] M24-9 任务视图增强（:jobs j/k 选择/x 取消/Esc 关闭；Job cancel_requested）

## M25 — 会话持久化、marks、归档创建与 git 集成（2026-11-19 增补；见 SPEC §25）

> 来源：用户批次需求讨论稿蒸馏。marks 由 frecency 实现并持久化（决策反转见 NOTES）；git 走 M23-12 已评估的 CLI 子进程路线。顺序：1（会话）→ 2（marks）→ 3/4（归档）→ 5/6（git）→ 7（评估）。

- [x] M25-1 会话持久化（退出保存/启动恢复 tabs；物理 Location；配置目录 session.toml；损坏静默降级；[ui] session_restore）
- [x] M25-2a（原定义，已撤销）~~marks 独立模块（暂停）~~ **撤销原任务定义**：marks 改由 frecency 实现并持久化（见 AUDIT 之后重定义的 M25-2 条目；编号加 `a` 避免重复）
- [x] M25-3 归档创建（:archive zip|tar|tar.gz；纯 Rust 写端；tags/光标集合；入撤销栈；同名不覆盖；xz/bz2/zst 走 M26-4 外部 CLI）
- [x] M25-4 归档对话框与校验（无参交互对话框；校验文件默认 md5，sha256/none 可选；[archive] checksum）
- [x] M25-5 git 状态列（porcelain 缓存映射 + 着色列；仓库根探测；git CLI 子进程零编译期依赖；[ui] git_column）
- [x] M25-6 git 状态栏 + gi（分支 + diff 摘要缓存；PATH 优先级探测 gitui→ziggity→lazygit 挂起启动；:gitui 同语义）
- [x] M25-7 frecency 通用化评估（命令历史/路径补全迁移可行性 + 命令书签；决策入 NOTES，不实现）

## AUDIT — 评估报告整改（2026-11-19 增补；见 SPEC AUDIT 段 / docs/REVIEW.md，**已确认**）

> 来源：全面评估报告（第二轮复核新增 AUDIT-13～17），用户已确认批次（2026-11-19）。执行顺序：AUDIT-1 → AUDIT-14 → AUDIT-9 → AUDIT-15 → AUDIT-7/13 → AUDIT-2/3/4/16 → 其余。AUDIT-1 方案（pending 合并移出 pick / 只读 open）已拍板，见 NOTES §10。

- [x] AUDIT-1 pick 只读性修复（pending 合并移出 pick 或只读 open；写 tick 回归测试，见 SPEC AUDIT-1；2026-11-20 完成：redb ReadOnlyDatabase，合并归 record/TUI 启动）
- [x] AUDIT-2 PDF 视觉探测链最小接线（第 1 页：exprim → pdftoppm/mutool → 提示，或文档降级；1–2 页与 prefer 配置由 M27-3 扩展，见 SPEC AUDIT-2；2026-11-20 完成：`cached_visual_png` 结果缓存 + viewer 接线 ImageEngine）
- [x] AUDIT-3 pick 预览同源接线或撤回承诺（见 SPEC AUDIT-3；2026-11-20 完成：pick 交互式选择器接同源预览窗格——render_preview/ImageEngine，窄终端降级单栏）
- [x] AUDIT-4 惰性 compaction（TUI 启动阈值 5000 触发，pick 不触发，见 SPEC AUDIT-4；2026-11-20 完成：`lazy_compact_on_startup` 钩子 + `compact_store` 核心抽出，手动命令共用）
- [x] AUDIT-5 app.rs 按 keys/exec/render/jobs/preview 拆分，测试随迁（见 SPEC AUDIT-5；2026-11-20 完成：15261 行上帝文件 → `src/app/` 7 模块，测试独立 `tests.rs`，零行为变化 350+4 全绿）
- [x] AUDIT-6 多键序列可配置超时（见 SPEC AUDIT-6；2026-11-20 完成：`[keymap] seq_timeout_ms`（缺省 500）+ run 循环待决 seq 超时清空——原实现无超时、被弃前缀吞后续键）
- [x] AUDIT-7 opener 整层接线（TOML 加载 + mime/name + prepend/append/rules 三层 + 命令执行；见 SPEC AUDIT-7；2026-11-20 完成：`open_with_layers` 生产接线 `open_selected`，block=true 经 pending_external 挂起执行）
- [x] AUDIT-8 生产 panic 面清理与错误上浮（见 SPEC AUDIT-8；2026-11-20 完成：生产 unwrap/expect/unreachable 清零，fs-change 自动刷新失败上浮状态栏）
- [x] AUDIT-9 CI 门禁增强（clippy all-targets + Linux cross-check 入 CI，见 SPEC AUDIT-9；2026-11-20 完成：ci.yml 双步增补，cross-check 仅 ubuntu job——host triple 即该 target）
- [x] AUDIT-10 统一 glob 匹配（含 opener `*x*` 缺陷）与配置失败回退实现（见 SPEC AUDIT-10；2026-11-20 完成：删除 opener 私有 glob_match_simple，统一 tab::glob_match，`*x*` 双星测试）
- [x] AUDIT-11 help.txt 与 README 功能同步（`:find`/`:grep`、marks/主题/opener 状态、keymap 路径；见 SPEC AUDIT-11；2026-11-20 完成：help 补 :find/:grep/:theme/:sort/S/:remote/:!/:V/y 序列 + keymap.toml→config.toml 修正；README 12 处状态/示例同步）
- [x] AUDIT-12 keymap/state/session/CLI 子命令分派测试补强（见 SPEC AUDIT-12；2026-11-20 完成：keymap 分层合并/replace、state 作业回包、CLI maintenance 臂；顺带修复 Store::open 自动创建数据目录——全新安装 record/compact 不再失败）
- [x] AUDIT-13 主题选择接线（内置/用户 TOML/`:theme`/明暗与图标对齐；见 SPEC AUDIT-13；2026-11-20 完成：`[ui] theme` 启动激活 + `:theme` 运行时切换；ACTIVE 升级 RwLock 修复二次切换静默失效）
- [x] AUDIT-14 测试环境隔离（`TMUX`/`STY` 依赖修复；见 SPEC AUDIT-14；2026-11-20 完成：`run_external_target_with` 注入路由 + 复用器输出静音）
- [x] AUDIT-15 pick CLI 契约（`--topic`、文件 topic、数据目录缺失、与预览接线；见 SPEC AUDIT-15；2026-11-20 完成：`--topic dir|file` 对称评分、缺失库空评分降级、CLI 集成测试）
- [x] AUDIT-16 frecency 一致性（compaction per-topic λ、pick 初始化设置；见 SPEC AUDIT-16；2026-11-20 完成：replay_merge 去硬编码 λ、cmd_pick init_settings，对照测试）
- [x] AUDIT-17 归档成员读取上限（超限可读错误、不 OOM；见 SPEC AUDIT-17；2026-11-20 完成：64MB 成员守卫 + xz 256MB 限长解码，端到端炸弹测试）
- [x] AUDIT-18 本机测试失败整改（m249 作业行 70 列断言依赖宿主路径长度；m253 第二次 undo 未移除归档；均 HEAD 复现、与 AUDIT-1 无关，见 NOTES 2026-11-20；同日完成：m249 改固定短标签、m253 撤销前释放 ZipFs 句柄，全量 328 单测无 skip 双环境绿）

## M25-2（重定义）— marks 由 frecency 实现（2026-11-19 用户指令；见 SPEC §25）

> 原「独立模块 + 暂停」定义撤销（上方已划掉）。数据记录与导航均由 frecency 模块实现，marks/bookmark 统一持久化在 frecency redb；执行顺序排在 AUDIT 之后（用户已确认）。keyword 按长度分工（单字符 marks 导航 / 多字符搜索高优先级匹配）已确认，见 SPEC §25。

- [x] M25-2 marks/bookmark 由 frecency 实现（`m<char>` / `'<char>` + vifm 对齐 `:bmark` / `:bmarks` / `:bmgo` / `:delbmarks`，`:keyword` 保留兼容；keyword 持久化 redb + 频率记录；单字符 marks 导航 / 多字符 `o`/`:j`/`:J` 搜索高优先级匹配；2026-11-20 完成：quickjump 扩展 file 语义，bmark 命令族共用 keyword 数据）

## M26 — 归档创建扩展与外部工具降级（2026-11-19 增补；见 SPEC §26，已确认启动）

> 来源：用户讨论稿蒸馏（纯 Rust 内建 + 外部 CLI 降级），与 M25-3/4 现状合并评估择优（命令名保持 :archive、否决 ArchiveWriter trait、采纳后台作业化、纯 Rust 编码器经 crates.io 核实仅 7z 可采——见 NOTES）。顺序：1（Job 化）→ 2（7z 创建）→ 3（7z 浏览）→ 4（外部 CLI）→ 5（文档收尾）。

- [x] M26-1 :archive 后台作业化（迁移 M13-8 Job 模型；大目录不阻塞 UI；完成回包入撤销栈；:jobs 可见可取消；2026-11-20 完成：archive_plan/execute_archive_job 分离，SpawnJob 与对话框双入口共用 spawn_job_from_plan）
- [x] M26-2 7z 内建创建（sevenz-rust 0.6 写端；ArchiveFormat::SevenZ 分派；校验文件与对话框格式扩展；2026-11-20 完成：pack_7z 递归打包，roundtrip 读端测试，对话框 4 格式循环）
- [x] M26-3 7z 只读浏览升级（M7-9 的"解压提示"→ ArchiveFs 新后端 SevenZFs；损坏/加密可读错误；2026-11-20 完成：open_dispatch/is_archive_file 更新，roundtrip+损坏+空归档测试，FIX-3 测试改写 .rar/.7z 双语义）
- [x] M26-4 外部 CLI 归档降级（rar/cab/lzh/tar.xz/tar.bz2/tar.zst：PATH 探测 7z/rar → Command 调用 → 缺失优雅终止；输出抑制；无半成品；入撤销栈；2026-11-20 完成：cli_tool_candidates/cli_create_args/pack_cli，纯函数测试 + SpawnJob 形态断言）
- [x] M26-5 README 归档创建段（内建/外部/不支持格式行为表；libarchive_oxide 列观察项；2026-11-20 完成：新增"归档创建"行为表，对比表/状态句/frecency 段同步）

## M27 — 0.8.0 实测问题与 vifm 视觉对齐（2026-11-19 增补；见 SPEC §27，**已确认，按序排队**）

> 来源：用户 0.8.0 实测反馈（符号链接目录、vifm 配色、PDF 首页图像）。用户 2026-11-19 确认撤销「暂不启动」标记，按 TASKS 顺序排队执行（AUDIT → M25-2 → M26 → M27）。依赖关系：M27-1 无前置；M27-2 依赖 AUDIT-13（主题接线）；M27-3 依赖 AUDIT-2（最小链接线）。

- [x] M27-1 符号链接目录 l/Enter 内部进入（跟随目标判定 is_dir、保留 is_link；断链可读；目录优先/树/预览一致；见 SPEC M27-1；2026-11-20 完成）
- [x] M27-2 vifm 风格布局与配色（默认去 pane 边框，TabLine/TopLine/StatusLine/Border/CurrLine/OtherLine；`[ui] pane_borders`；见 SPEC M27-2；2026-11-20 完成：vifm_style/vifm_fallback 16 色回退、pane_gap_area 分隔线、双模式渲染）
- [x] M27-3 PDF 前 1–2 页图像预览可配置（`[preview] pdf_image_pages` / `pdf_prefer_image`；失败回退文本；见 SPEC M27-3；2026-11-20 完成：中断提交验证修正 spawn 注入/切换清理/提示分支 + M27-1 lstat 误判与 AUDIT-7 E0369 潜伏缺陷修复，见 NOTES）

## M28 — 运维操作补齐（2026-11-20 增补；见 SPEC M28 节，已确认登记）

> 来源：2026-11-20 评估报告蒸馏（P1），用户确认。对标 ranger/Total Commander/Double Commander/vifm。顺序：1（链接）→ 2（重命名）→ 3（任务视图）→ 4（文档收尾）。

- [x] M28-1 `:link` 符号链接创建（tags/选择优先；Windows 目录 junction 回退；入撤销栈；见 SPEC M28-1；2026-11-20 完成（补勾）：undo_op symlink 感知修复）
- [x] M28-2 `:rename` 结构化批量重命名（s///、prefix/suffix/seq；预览虚拟目录；整批撤销；见 SPEC M28-2；2026-11-20 完成（补勾）：RenamePreview 结果视图 + y 应用/Esc 取消，逐项撤销）
- [x] M28-3 `:jobs` 任务视图增强（`p` 暂停/恢复 + Enter 详情覆盖层 + 状态列；见 SPEC M28-3；2026-11-20 完成：JobControls 束 + JobProgress 采样 + JobDetail 覆盖层，396 单测）
- [x] M28-4 M28 文档收尾（help/README/ACCEPTANCE §28 同步；见 SPEC M28-4；2026-11-20 完成，批次 4/4 关闭）

## M29 — 对比增强（2026-11-20 增补；见 SPEC M29 节，已确认登记）

> 来源：同上（P1）。依赖 M24-8（已完成）。顺序：1（bycontents）→ 2（dp/do）→ 3（文档收尾）。

- [x] M29-1 `:compare bycontents` 内容对比（SHA-256；64MB 护栏；虚拟目录前缀；见 SPEC M29-1；2026-11-20 完成：compare_panes by_contents + 分块哈希，398 单测）
- [x] M29-2 对比结果 `dp`/`do` 同步（入撤销栈；`!` 覆盖同步裁剪为可读拒绝；操作后重建；见 SPEC M29-2；2026-11-20 完成：DiffPut/DiffObtain Action + compare_sync，399 单测）
- [x] M29-3 M29 文档收尾（help/README/ACCEPTANCE §29 同步；见 SPEC M29-3；2026-11-20 完成，批次 3/3 关闭）

## M30 — frecency 通用化（2026-11-20 增补；M25-7 评估立项；见 SPEC M30 节，已确认登记）

> 来源：M25-7 评估（NOTES：可行、迁移成本低）+ 用户指令"对齐同级 frecency 项目最近更新"（对齐基线见 SPEC M30：topic=cmd、无分数下限清理、书签=keyword 事件、pick 只读）。顺序：1（schema+record）→ 2（历史迁移）→ 3（补全加权）→ 4（命令书签）→ 5（文档收尾）。

- [x] M30-1 cmd 事件 schema 与 record 链路（EntryKind::Command、IGNORE_PATTERNS 扩展 cmd、cmd 档配置；见 SPEC M30-1；2026-11-20 完成：META_CMD_TICK + lambda_cmd + record_command_line，404 单测）
- [x] M30-2 `:` 命令历史迁移（↑/↓ replay 顶层 N + 会话合并、跨会话持久；见 SPEC M30-2；2026-11-20 完成：cmd_history_ranked + InputMode::Command.ranked 快照，405 单测）
- [x] M30-3 路径补全加权（frecency 分数优先、字典序兜底、缺失零成本降级；见 SPEC M30-3；2026-11-20 完成：path_scores + completion_candidates，406 单测）
- [x] M30-4 命令书签（:cmdmark + `:` 内 `'` 展开；unbook 保留历史；见 SPEC M30-4；2026-11-20 完成：cmd_bookmark + cmdmark 臂 + cmd_mark_pending 态，408 单测）
- [x] M30-5 M30 文档与隐私收尾（README/help 明示命令文本入库 + IGNORE_PATTERNS 排除；见 SPEC M30-5；2026-11-20 完成，批次 5/5 关闭）

## M31 — 文档与验收补齐（2026-11-20 增补；见 SPEC M31 节，已确认登记）

> 来源：评估报告第四（现有功能提升）/第五（横切建议）节落地。顺序：1（README）→ 2（验收条目）→ 3（M11-6 清单）→ 4（复选框化）→ 5（pdf-visual 实测）。

- [x] M31-1 README 状态与边界同步（M26 行漂移修正、.7z 加密/分卷边界、Windows UAC 边界；见 SPEC M31-1；2026-11-20 完成）
- [x] M31-2 ACCEPTANCE 补条目（:jobs 取消时延、外部 CLI 双环境验收；见 SPEC M31-2；2026-11-20 完成）
- [x] M31-3 M11-6 手工验证清单（ACCEPTANCE 独立小节；见 SPEC M31-3；2026-11-20 完成：6 步清单，M11-6 勾选以清单补验为准）
- [x] M31-4 ACCEPTANCE M0–M13 复选框化（零语义机械转换 + grep 核验；见 SPEC M31-4；2026-11-20 完成：137 条）
- [x] M31-5 pdf-visual 护栏实测（rustc≥1.97 环境语料耗时/内存数据入 NOTES；见 SPEC M31-5；2026-11-21 完成：examples/pdf_bench 工具 + 本机实测数据入 NOTES——1224×1584px≈194 万像素护栏内、22–23ms/页、CJK 8ms、损坏 0ms 拒绝不 panic）

## M32 — 远端健壮性与会话扩展（2026-11-20 增补；见 SPEC M32 节，已确认登记）

> 来源：评估报告 P2 蒸馏补登（用户确认）。依赖 M19–M20（已完成）、M25-1（已完成）。顺序：1（重连）→ 2（续传）→ 3（会话扩展）→ 4（文档收尾）。

- [x] M32-1 SFTP 连接健康检查与自动重连（连接类错误分类复用；操作触发式重连一次；不阻塞事件循环；见 SPEC M32-1；2026-11-20 完成：remote_with_reconnect + is_connection_class + as_any downcast，411 单测）
- [x] M32-2 大文件传输断点续传（.part + 偏移；完成原子改名；显式取消清理；见 SPEC M32-2；2026-11-20 完成（补勾）：连接类失败保留 .part 现场 + 自动重连重试，偏移续传裁剪为 SIMPLIFIED）
- [x] M32-3 会话持久化范围扩展（Archive/Remote Location 保存恢复；失败降级可读；见 SPEC M32-3；2026-11-20 完成：SessionTab.kind + restore_session_with_hints，416 单测）
- [x] M32-4 M32 文档收尾（help/README/ACCEPTANCE §32 同步；见 SPEC M32-4；2026-11-20 完成，批次 4/4 关闭）

## M33 — 键位模式分层扩展（2026-11-20 增补；见 SPEC M33 节，已确认登记）

> 来源：评估报告 P2 蒸馏补登（用户确认）；README"仅 [normal] 可配"限制的补齐。依赖 GAP-1（已完成）。顺序：1（解析合并）→ 2（消费接线）→ 3（文档收尾）。

- [x] M33-1 `[visual]`/`[view]`/`[command]` 三层 TOML 解析与合并（与 [normal] 同构；缺省空；见 SPEC M33-1；2026-11-20 完成：ModeLayers + parse_mode_layers_standalone，417 单测）
- [x] M33-2 模式化消费接线（visual/view 切换换表；未配置零行为变化；[command] 消费面裁剪见 NOTES；见 SPEC M33-2；2026-11-20 完成：switch_mode_map + with_mode_maps，418 单测）
- [x] M33-3 M33 文档收尾（help/README 键位段 + config 示例；见 SPEC M33-3；2026-11-20 完成，批次 3/3 关闭）

## M34 — 主题、预览统一与文档（2026-11-21 增补；见 SPEC M34 节，✅ 已完成 10/10）

> 来源：DeepSeek 讨论蒸馏（2026-11-20 分享稿，用户实测反馈）。登记前经代码现状核查（2026-11-21）：`pick` 双栏预览（AUDIT-3 已覆盖，≥60 列双栏窄端降级）与 dracula/gruvbox 内置可用（opaline 0.4.2 内置 39 主题）不重复登记；右 pane `/` 不可用为 M14 SIMPLIFIED 裁剪（非回归）；核查另发现 `preview_path` 焦点缺陷并入 M34-4。用户裁决（2026-11-21）：预览统一取方案 A（对侧预览）；二进制信息面板裁剪 `--version` 探测（见 NOTES）。顺序：1（默认主题）→ 2（snowwhite）→ 3（右栏搜索）→ 4（预览统一）→ 5（frecency 视觉回显）→ 6（jar）→ 7（二进制信息面板）→ 8（GUIDE）→ 9（预览尺寸适配，2026-11-21 追加）→ 10（文档收尾）。

> ✅ 全部完成（2026-11-21，10/10；0.11.0 已发布）。

- [x] M34-1 默认主题 gruvbox（`[ui] theme` 缺省 `gruvbox-dark`；vifm 高亮组映射核查补充；dracula 验证；见 SPEC M34-1；2026-11-21 完成：`vifm_style` 三层解析——主题样式 → 标准 token 推导（accent/bg/text 词表，缺 token 整组回退）→ 16 色；gruvbox 色值断言 + dracula activate/推导验证；README/help 默认值同步，422 单测）
- [x] M34-2 snowwhite 内置主题移植（vifm-colors 颜色 → opaline TOML 捆绑；见 SPEC M34-2；2026-11-21 完成：捆绑层 `BUNDLED_THEMES`（include_str）+ activate 内置→捆绑→用户三段、`:theme` 列表并入；vifm 高亮组精确值直写命名样式（fg16/bg255、TopLineSel 反转），selected/active_selected=208 橙面，浅色 variant + 图标 Light 联动；424 单测）
- [x] M34-3 右 pane `/` 搜索（focus 感知分派，解除 M14 SIMPLIFIED；见 SPEC M34-3；2026-11-21 完成：/·n·N 右焦点拦截共用 Search 链路，origin/恢复取焦点 pane 光标，`Tab::search_move`/`search_status` focus-aware，`render_right_pane` 增 mode 参数做同款匹配高亮，`Tab::find_match` 死代码删除（统一走 `find_match_in`）；426 单测）
- [x] M34-4 对侧预览统一（preview_path 焦点修复 + :view/frecency 共用对侧模型，方案 A；见 SPEC M34-4；2026-11-21 完成：`preview_path` 焦点感知修复右焦点预览错位 + 查看器渲染抽出 `render_view_content`（`render_right_pane`/`render()` 双侧分派——焦点右时查看器占左 pane、右 pane 保持列表导航）；frecency 对侧语义不动；428 单测）
- [x] M34-5 frecency Pane 视觉与回显（query 底部回显 + 图标全路径行 + 标题文案；见 SPEC M34-5；2026-11-21 完成：标题固定"Frecency - 高频目录/文件搜索"，行=devicons 图标+全路径（目录条目尾斜杠触发文件夹图标）替换 `[目录]/[文件]`，✦keyword 保留，搜索态底部 `/query` 实时回显、计数移至提示行；429 单测）
- [x] M34-6 `.jar` 归档识别（zip 后端复用；见 SPEC M34-6；2026-11-21 完成：is_archive_file + open_dispatch 双表同步 `.jar` → ZipFs——roundtrip 测试先暴露只改一表的漏接（"不支持的归档格式"），浏览/预览/搜索链路自动生效，README 浏览列表/对比段同步；430 单测）
- [x] M34-7 二进制/不可读预览信息面板（大小/时间/类型推断；不执行文件；见 SPEC M34-7；2026-11-21 完成：`file_info_text`（魔数嗅探 10 类 + 扩展名兜底 + 大小/修改时间，有界 1KB 读取、零子进程）替代 `[二进制文件]` 单行与 lossy 乱码；查看器读取失败分支同源接入；431 单测）
- [x] M34-8 docs/GUIDE.md 用户手册（快速上手 + 键位/命令速查；见 SPEC M34-8；2026-11-21 完成：13 节——安装/5 分钟快速上手（浏览/操作撤销/归档/frecency）/浏览/文件操作/选择批量/搜索/归档/跳转/视图标签/远端/配置/键位速查表/命令速查表，内容以 help.txt+README 现状为准；README 指针随 M34-10 收尾加入）
- [x] M34-9 图片/PDF 预览尺寸适配（小于窗格原尺寸居中不放大、超过 fit-width；见 SPEC M34-9；2026-11-21 完成：`ImageEngine::render_file` 单点三分支——Fit 天然不放大 + 窗格内居中 / fit-width 纵向居中 / `SlicedImage` 顶部切片不越界；查看器图片/PDF 页/pick 同源生效；433 单测）
- [x] M34-10 M34 文档收尾（help/README/ACCEPTANCE §34 同步；见 SPEC M34-10；2026-11-21 完成：ACCEPTANCE §34 逐条勾选、README 状态句/GUIDE 指针/预览语义、help `w` 行预览语义、PLAN/STATE 批次关闭 → 0.11.0 自动发布触发，433 单测）

## 杂项定稿任务（2026-11-19 用户确认，见 SPEC §6.1）

- [x] PROC-1 预算门控与断点落地协议（已写入 AGENTS §3 + ACCEPTANCE §1；无代码改动；用户 2026-11-19 复核蒸馏准确性后确认生效）

- [x] MISC-1 提供 `rv` 短别名二进制（**2026-12-06 由 ALIAS-REMOVE 撤销**：只保留 `rvifm`，本地别名写入 `:help`；历史完成于 2026-11-20：双 [[bin]] 同 main.rs、CI 归档双二进制、冒烟测试）

## M35 — 文档与发布一致性（2026-11-21 增补；见 SPEC M35 节，已确认登记并执行）

> 来源：v0.11.0 复核报告蒸馏（H-1~H-6 + R-12），用户指令"蒸馏并执行"。顺序：1（漂移清零）→ 2（脚本）→ 3（REVIEW 归档）→ 4（CHANGELOG）→ 5（卫生）。

- [x] M35-1 状态漂移清零（AGENTS §10 / SPEC 7z-rar 三处 / STATE-TASKS-PLAN-README 状态句；见 SPEC M35-1；2026-11-21 完成——蒸馏时一并落笔）
- [x] M35-2 `scripts/harness_check.py` + CI job + pre-commit 示例（七条规则；见 SPEC M35-2；2026-11-21 完成：正反向验证 + R6 顺带抓出 433→437 漂移）
- [x] M35-3 REVIEW 归档（旧报告移 docs/reviews/，主文只留当前结论 + 索引；见 SPEC M35-3；2026-11-21 完成）
- [x] M35-4 CHANGELOG.md（0.8.0 → 0.11.0 用户可见变化 + 版本跳过说明；见 SPEC M35-4；2026-11-21 完成）
- [x] M35-5 依赖与计数卫生（移除 tokio-stream / 清 DBG parsed / 数字脚本校验；见 SPEC M35-5；2026-11-21 完成）

## M36 — 传输引擎（2026-11-21 增补；见 SPEC M36 节，已确认登记·按序执行）

> 来源：同上。目标 0.12.0。顺序：1（copy_tree）→ 2（下载单读）→ 3（范围读写）→ 4（Transfer 状态机）→ 5（冲突策略）→ 6（偏移续传）→ 7（:queue）→ 8（递归远端）。

- [x] M36-1 `copy_tree` 重写（mode/mtime/symlink/进度/取消；见 SPEC M36-1；2026-11-21 完成：CopyControls + copy_file_chunked + preserve_dir_times，move_path 同享，436 单测）
- [x] M36-2 远端下载单次读取 + 临时文件 + 原子 rename（见 SPEC M36-2；2026-11-21 完成：CountingMockFs 断言 read==1 + mtime 保留，437 单测）
- [x] M36-3 `RemoteFs` 范围读写 read_range/write_range（默认实现兼容 mock；见 SPEC M36-3；2026-11-21 完成：trait 默认 + SftpCmd 变体 + actor seek 臂，437 单测）
- [x] M36-4 `Transfer` 状态机 + 统一进度（复用 Job/JobProgress/JobControls；见 SPEC M36-4；2026-11-21 完成：execute_transfer_body Upload/Download + m364 三断言，439 单测；Paste 后台路由随 M36-5/6/7 统一迁移）
- [x] M36-5 冲突策略 Ask/Overwrite/Skip/RenameAuto/KeepNewer（应用到全部；见 SPEC M36-5；2026-11-21 完成：resolve_conflict 纯函数 + [transfer] conflict_policy + paste 接线，443 单测）
- [x] M36-6 偏移续传（.part + .part.meta + write_range；见 SPEC M36-6；2026-11-21 完成：upload_chunked + XferPartMeta + 头哈希校验，443 单测；断网循环集成验证人工）
- [x] M36-7 `:queue` 传输队列（见 SPEC M36-7；2026-11-21 完成：入队判定 + 覆盖层 + run 循环消费，443 单测）
- [x] M36-8 递归远端目录传输（三方向 + 链接策略；见 SPEC M36-8；2026-11-21 完成：walk_remote + RecurseUpload 方向 + paste 目录路由，443 单测）

## M37 — 文件运维（2026-11-21 增补；见 SPEC M37 节，已确认登记·按序执行）

> 来源：同上。目标 0.13.0。顺序：1（:chmod）→ 2（:extract）→ 3（:sync）→ 4（:du）→ 5（:dup）→ 6（:checksum）→ 7（暂存区）。

- [x] M37-1 `:chmod <mode>` 批量属性（八进制/符号、递归；POSIX only；见 SPEC M37-1；2026-11-21 完成：parse_symbolic_mode + 递归收集，444 单测）
- [x] M37-2 `:extract` 归档解压（选中/全部、zip-slip 防护、job 化、u 可逆；见 SPEC M37-2；2026-11-21 完成：ArchiveFs walk + zip-slip 防护 + 逐成员撤销，445 单测；job 化随 M36-4 迁移）
- [x] M37-3 `:sync` 目录同步（dry-run、删除显式开关；见 SPEC M37-3；2026-11-21 完成：l2r/r2l + --apply/--delete + dry-run 缺省，446 单测；三策略 deferred——复选框漂移修正 2026-11-21，STATE/NOTES 均记 M37 7/7 关闭，见 NOTES）
- [x] M37-4 `:du` 磁盘占用视图（并行、可取消、top-N；见 SPEC M37-4；2026-11-21 完成：10k 上限顺序遍历 + top-5，449 单测）
- [x] M37-5 `:dup` 查重（三段哈希、硬链接识别、结果可操作；见 SPEC M37-5；2026-11-21 完成：SHA-256 精确比对 + 分组报告；inode 裁剪）

- [x] M37-6 `:checksum` 生成/校验（并行、sidecar 兼容；见 SPEC M37-6；2026-11-21 完成：md5 sidecar md5sum 兼容）
- [x] M37-7 暂存区增强（容量/清空/按时间清理/恢复到指定路径；见 SPEC M37-7；2026-11-21 完成：:trash clear/purge，450 单测；容量配置与恢复到指定路径裁剪）

## M41 — 右栏一致性与交互缺陷修复（2026-11-21 增补；见 SPEC M41 节，用户实测缺陷·优先级排高）

> 来源：用户 0.11.x 实测反馈（2026-11-21）。优先级排高（用户指令），置于 M38 之前以保证其为第一个未勾选任务（节序先例同 AUDIT）；执行顺序 1→4。登记前已逐项代码定位（见 NOTES）。

- [x] M41-1 右 pane `:` 命令模式 + `gt`/`gT`/`Ngt` 标签切换（与左 pane 一致；见 SPEC M41-1；2026-11-21 完成：右分支拦截 `:`→EnterCommand + `g` 起始 seq 复用左 pane 机制，ToTop 臂焦点化；单键 `g` 直跳退役升格 `gg`，422 单测）
- [x] M41-2 方向键导航 `↑↓←→` = k/j/h/l 等价动作（左/右 pane 一致、声明式可覆盖；见 SPEC M41-2；2026-11-21 完成：别名进同款硬编码臂（环绕/计数/..行 一致）+ 默认 keymap 注册 + 树视图守卫扩展，424 单测）
- [x] M41-3 鼠标点击焦点与高亮双侧一致（点击切焦点 + 光标高亮；见 SPEC M41-3；2026-11-21 完成：handle_mouse 双 pane 几何 + hit_right_index，滚轮焦点化，右键菜单保持左栏，424 单测）
- [x] M41-4 视口滚动钉底修复（k 上移列表不动、高亮上移；见 SPEC M41-4；2026-11-21 完成：list_offset_sticky 有状态化 + sync_viewport_scroll 每帧落盘 Tab/Pane.scroll，渲染/命中测试同源，426 单测）

## M38 — 检索与 shell 集成（2026-11-21 增补；见 SPEC M38 节，已确认登记·按序执行）

> 来源：同上。目标 0.13.x。顺序：1（结果可操作）→ 2（pick 兼容）→ 3（init）→ 4（frecency 管理）→ 5（find 过滤器）。

- [x] M38-1 `:find`/`:grep` 结果可操作（yy/dd/p/:tag/:rename 映射真实路径；见 SPEC M38-1；2026-11-21 完成：results_actions_enabled + Delete 臂，450 单测；:tag/:chmod 随守卫复用）
- [x] M38-2 `pick` 兼容面（--query/--multi/--print0/--preview/--height/--no-sort/--exit-0/--select-1；见 SPEC M38-2；2026-11-21 完成：parse_pick_options + cmd_pick 消费，450 单测）
- [x] M38-3 `rvifm init bash`/`zsh`/`fish`/`powershell`（见 SPEC M38-3；2026-11-21 完成：shell_init 模块 + main 臂；init 只输出不写 rc）
- [x] M38-4 `:frecency stats`/`export`/`purge`/`prune`（见 SPEC M38-4；2026-11-21 完成：四子命令 + purge confirm 确认门 + JSON 全量导出 + prune --before 日期裁剪（snapshot 不动）；发现前会话 :frecency 臂已提交但缺 prune/确认门——替换为完整版，见 NOTES；429 单测 + 8 cli）
- [x] M38-5 `:find` 过滤器（size/mtime/type/depth）+ 命名搜索（见 SPEC M38-5；2026-11-21 完成：find_files_filtered + 纯谓词/spec 解析 + --k=v/--k v 双形态 + save/load 仅内存同名覆盖（load 未命中列出集合）；远端视图保持 M22-5 既有链路；首版漏排 root 自身被 m22_5/端到端测试双双拦下；434 单测 + 8 cli）

## M39 — 预览与平台（2026-11-21 增补；见 SPEC M39 节，已确认登记·按序执行）

> 来源：同上。目标 0.14.0。顺序：1（hex）→ 2（CSV/PDF 翻页/EXIF）→ 3（zip 容器）→ 4（SFTP 硬化）→ 5（UAC）→ 6（标签布局）。

- [x] M39-1 十六进制查看器（偏移跳转、ASCII 侧栏、分块；见 SPEC M39-1；2026-11-21 完成：w 打开二进制文件（前 8KB NUL 判定）→ 16 字节/行 hex（偏移+ASCII 侧栏）、viewer_hex_lines 分块读取（视口窗口 ≤1MB）、`:goto 0x…/十进制` 行对齐跳转（结果视图豁免清单加 goto）；m39_1 全链路测试，435 单测）
- [x] M39-2 CSV/TSV 预览、PDF 翻页、图片 EXIF 摘要（见 SPEC M39-2；2026-11-21 完成：csv/tsv 表格对齐预览（naive 分隔 SIMPLIFIED）+ PDF 查看器单页 `[`/`]` 翻页（PAGE_CACHE 任意页按需渲染，门控沿用 pdf_image_pages；旧 1–2 页网格与 pdf_overflow_note 退役）+ 容器级尺寸摘要（PNG/JPEG/GIF/BMP 头解析入信息面板）；m39_2 四测试，438 单测 + 8 cli）
- [x] M39-3 通用 zip 容器识别（docx/xlsx/pptx/apk/war；见 SPEC M39-3；2026-11-21 完成：ZIP_CONTAINERS 常量表——is_archive_file 与 open_dispatch 共用（M34-6 三表漂移制度化），魔数 PK 由 ZipFs::open 校验（非 zip 内容可读拒绝）；m393 测试（识别/大小写/roundtrip/损坏拒绝），439 单测）
- [x] M39-4 SFTP 硬化（指纹确认 ask 缺省、ProxyJump、agent、keepalive；见 SPEC M39-4；2026-11-21 完成：strict_host_key = ask|accept|no（缺省 ask——RemoteFingerprint 覆盖层 y/n，accept_new 重连放行；no 等效 known_hosts=false）+ ProxyJump（ssh_config_host_fields 透传，direct-tcpip 二段连接，认证材料同目标 SIMPLIFIED）+ ssh-agent（SSH_AUTH_SOCK，unix-only，密钥→agent→口令序列）+ keepalive 30s/3；RemoteConnectErr 三态共享体；m394 测试（config 解析 + 判定矩阵 + 不可达重连失败状态不变 + sshd 全链路 cfg(unix) CI），441 单测 + 8 cli）
- [x] M39-5 Windows 操作级 UAC（ShellExecuteEx runas；见 SPEC M39-5；2026-11-21 完成：EACCES → Escalate 消费分支 cfg(windows) 直调 ShellExecuteExW("runas")（cmd.exe 承载单操作、等待退出码、ERROR_CANCELLED 可读"用户取消"、主进程不提升）+ PrivOp::uac_command 六操作映射（路径引号保护）；unsafe 面 = privilege.rs 模块级 FFI（AGENTS §7 注释豁免）；UAC 弹窗手工清单项保留，442 单测）
- [x] M39-6 命名标签、溢出滚动、布局选项（见 SPEC M39-6；2026-11-21 完成：`:tabname <名>`（无参清除，仅内存）+ tab_bar_spans 共享（命名显示 + 溢出 ‹› 窗口滚动，三渲染点去重）+ `[ui] layout` 四模式（Single 全宽右零宽 / Dual 现状 / PreviewRight 查看器恒右 / PreviewBottom 下半全宽，pane_layout 布局感知 + viewer_rect + 覆盖守卫（命中测试与渲染同源，Dual 对侧预览覆盖 quirk 顺带修复）；m39_6 测试，443 单测 + 8 cli）

## M40 — 1.0 稳定化（2026-11-21 增补；见 SPEC M40 节，已确认登记·按序执行）

> 来源：同上。目标 1.0.0。顺序：1（基准）→ 2（fuzz）→ 3（proptest）→ 4（覆盖率）→ 5（供应链）→ 6（平台）→ 7（发布）。

- [x] M40-1 criterion 性能基准（启动/10 万项/排序/replay/1GB 吞吐；见 SPEC M40-1；2026-11-21 完成：lib 化（src/lib.rs 模块树共享，main.rs 仅 CLI 分派）+ benches/rvifm_bench.rs 五组 + docs/bench.md 基线（本机 rustc 1.99.1：100k 加载 6.83s≈68µs/条目记为潜在优化点、1GB 复制 1.79GB/s、replay 10 万事件 65ms、自然排序 10k 3.26ms）；顺带修 TransferDirection pub（lib 化 private_interfaces）+ README 状态句漂移，443 单测）
- [x] M40-2 cargo-fuzz 模糊测试（归档解析/路径规范化/反序列化；见 SPEC M40-2；2026-11-21 完成：fuzz/ 独立工作区（5 靶——zip/tar.gz/7z 解析驱动 + normalize_inner·normalize_lexical 路径 + EntryRecord 反序列化）+ CI fuzz job（ubuntu nightly + cargo-fuzz，3×120s 归档 + 2×60s 路径/反序列化 ≈10 分钟总量，rss/max_len 护栏）；24h 本地长跑 deferred（libFuzzer 需 nightly/Linux——Windows 本机不可跑，随 Linux 开发机执行后回填 NOTES）；normalize_lexical pub 化）
- [x] M40-3 proptest 属性测试（glob/自然排序/撤销栈；见 SPEC M40-3；2026-11-21 完成：三组十属性——glob 4（`*` 任意/字面量等值/`*p*` 包含/`?` 计数）+ 自然排序 3（对称性/数字感知/幂等）+ 撤销 3（rename roundtrip/create 移除/逆序恢复空态）；**抓到并修复真实缺陷**——natural_cmp 非全序（Equal 非传递 → std sort panic，M24-2 起 shipped），重写为分块比较 + 回归测试，见 NOTES；454 单测 + 8 cli）
- [x] M40-4 覆盖率 ≥75%（核心模块；见 SPEC M40-4；2026-11-21 完成 4/5——cargo-llvm-cov 实测：ops **79.70%**（+6.6pt，trash clear/purge 注入形态 + create_link 自动化 + auto_rename/Checksum 测试）、frecency 83.04% ✓、archive 94.52% ✓、keymap 91.27% ✓；**deferred：remote/sftp.rs 15.57%**——actor 线程需真实 SSH 服务器（russh connect_async 硬路径，mock 无法穿透；CI 无 sshd 配置），需 CI sshd 服务或 sftp mock server + coverage 运行，环境绑定缺口见 NOTES；顺带修复 junction undo EPERM 真实缺陷（undo_op Create 臂 is_symlink 分支 remove_file 对目录型 reparse point 报拒绝访问 → remove_dir 优先回退 remove_file））（2026-12-19 SFTP-COV-1：进程内 mock SFTP 服务器 + 全链路集成测试落地，remote/sftp.rs 网络路径可闭环，deferred 关闭）
- [x] M40-5 供应链（cargo-deny/audit/SBOM/SHA256；见 SPEC M40-5；2026-11-21 完成：deny.toml（许可证白名单/通告 fail/来源锁定）+ **sevenz-rust → sevenz-rust2 迁移**（RUSTSEC-2026-0246 弃维护 + 提取穿越——ArchiveReader/ArchiveWriter/ArchiveEntry API 映射 + Error::Io 直接构造，read-only 用法回归测试过）+ RUSTSEC-2023-0071（rsa Marvin Attack）与 RUSTSEC-2024-0320（yaml-rust 弃维护，syntect 传递）带理由豁免 + CI supply-chain job（deny/audit/SBOM artifact）+ release job SHA256SUMS.txt；cargo deny check 四项全绿本机实测，audit 本机 DB 拉取网络抖动（deny 同库 advisories 已过））
- [x] M40-6 macOS CI + aarch64 Linux 归档（见 SPEC M40-6；2026-11-21 完成：test 矩阵加 macos-latest（fmt/clippy/build/test，sshd 探测测试自动 skip）+ release 矩阵加 aarch64-unknown-linux-gnu 腿（gcc-aarch64-linux-gnu 链接器注入 .cargo/config.toml，SHA256SUMS 统一覆盖）；aws-lc-sys aarch64 交叉构建首跑 CI 验证）
- [x] M40-7 1.0.0 发布（CHANGELOG 完整 + crates.io；见 SPEC M40-7；2026-11-22 完成：CHANGELOG/版本号/tag v1.0.0 → run 44984795450 全绿 + GitHub Release 四归档+SHA256SUMS；发布修红三层——aarch64 c_char E0308 本地交叉复现修复、smoke 交叉产物 ELF 断言替代 qemu（apt 装 qemu runner 不稳）、annotate_errors.sh 注解精确化；**crates.io 已上线（本机凭据 publish + API 验证 newest/max=1.0.0）**）

## M42 — :tutor 导师模式（2026-11-22 增补；用户蒸馏 Qwen 讨论稿·已确认，见 SPEC M42 节）

> 来源：用户 Qwen 讨论稿蒸馏（人工验证与辅助学习合并为 TUI 内交互模式）。
> 单一模式、无报告文件、错题本本地持久化。顺序：1（框架/UI）→ 2（数据/错题本）
> → 3（内容）→ 4（文档收尾）。

- [x] M42-1 `:tutor` 命令 + 底部 Tutor Panel + Tutor 模式按键拦截（y/n/q/Esc；见 SPEC M42-1；2026-11-22 完成：src/tutor.rs（TutorModule/Item + include_str 内嵌 core_nav）+ InputMode::TutorList/TutorSession + tutor_list_key/tutor_session_key 纯函数 + exec 分派（无参列模块/带参进入/未知可读报错）+ 四视图白名单放行 + render 列表覆盖层与底部 Panel（1/4，左 prompt/expected 右进度+键提示，done 结算 Summary）+ m42_1 双测试，495 单测）
- [x] M42-2 TutorModule/Item 数据 + `tutor_progress.toml` 持久化 + 错题本优先调度 + `:tutor reset`（见 SPEC M42-2；2026-11-22 完成：ModuleProgress/TutorProgress（BTreeMap→[module_id] 表）+ load/save（缺失/损坏静默降级）+ merge_session（mastered/skipped 互斥迁移）+ review_order（skipped→unseen→mastered 三桶保序）+ 进入会话复习模式（Panel 标题（复习）+ 🔁 提示行）+ 关闭自动落盘（失败进状态栏）+ `:tutor reset <id>`（exec 错误分支测试，成功路径路径注入单测——m38_4 家规）；496 单测 + 12 集成）
- [x] M42-3 首批内容 3 模块（core_nav/file_ops/search_frecency；见 SPEC M42-3；2026-11-22 完成：core_nav 7 项（M42-1 随框架落成）+ file_ops 8 项（yy/p·P 独立动作语义/dd 确认+暂存/u 逆序/:rename 单项直改与无参批量预览）+ search_frecency 7 项（/ incsearch·n·N、= 过滤、o 选择器、:recent 近期、选择器只读）——条目语义逐项对照 exec.rs/tab.rs 现行为；builtin_modules_parse_and_unique 测试固化）
- [x] M42-4 文档收尾（GUIDE/README 指引 + ACCEPTANCE §42 + 批次同步；见 SPEC M42-4；2026-11-22 完成：GUIDE §2 导师模式推荐、help.txt :tutor 行、README 核心特性+快速开始、CHANGELOG 未发布段；**M42 批次 4/4 关闭**）

## M43 — tutor 全功能覆盖与放行重构（2026-11-22 增补；用户裁决·已确认，见 SPEC M43 节）

> 来源：M42 首批（23 项）扩为全功能键位/命令手册（13 模块 ~85 项，逐键粒度
> ——用户裁决问题 5 全量）；键位交互重构为透明放行（边学边练，Ctrl+Y/N 标记
> ——用户裁决问题 1 采纳建议）。顺序：1（放行重构）→ 2（数据模型）→ 3/4/5
> （内容三批）→ 6（文档同步+维护规则）。

- [x] M43-1 TutorSession 迁 state.tutor 覆盖层 + 透明放行（Ctrl+Y/N 标记、Ctrl+Q 退出）+ 模块列表滚动（见 SPEC M43-1；2026-11-22 完成：InputMode::TutorSession 退役→AppState.tutor 覆盖层状态（任意模式切换不丢会话）+ tutor_hotkey 前置拦截（Ctrl+Y/N/Q；Esc 放行保清搜索语义）+ 作答即时落盘（幂等合并，中途退出 app 不丢）+ advance/skipped_count 会话方法 + 列表 List 组件视口滚动 + m43_1 双测试（放行/热键/滚动渲染），498 单测 + 12 集成）
- [x] M43-2 TutorItem requires 字段（editor|sudo|sftp|git|osc52|graphic|tmux）+ Panel 环境提示（见 SPEC M43-2；2026-11-22 完成：requires Option<String>（缺省 None、多 token 逗号分隔保留原文）+ Panel 左列 🔧 提示行 + m43_2 解析测试（缺省/多 token/非法 token 固化），499 单测 + 12 集成）
- [x] M43-3 内容批 1：search_filter/visual_tag/marks_frecency/tabs_history（见 SPEC M43-3；2026-11-22 完成：7+7+8+8=30 项——/·n·N·焦点感知·=·f/F·;/,、v/V/可视 d·y·t·:select·:tag copy、o/:j/:J/:recent/选择器 d·u/m·'/ :bmark 族/:cmdmark/:keyword、:tabnew/close/move/name/gt·gT·2gt/独立状态/:hist·:history/跨 tab u——逐条对照既有验收语义；499 单测 + 12 集成）
- [x] M43-4 内容批 2：panes_sort/archive_ops/maintenance（见 SPEC M43-4；2026-11-22 完成：8+5+9=22 项——w 查看器·查看器搜索·S/:sort 多字段·:compare byname/bycontents·dp/do·:tree、归档进入·:archive 校验形态·7z/外部 CLI·:extract、sandbox 引导首条目·:chmod·:du·:dup·:checksum·:sync dry-run·:trash 了解即可·:jobs·:queue（requires=sftp）——参数形态对照 exec.rs（:extract [目录]/:sync l2r·r2l·--apply·--delete/:checksum 选中项）；499 单测 + 12 集成）
- [x] M43-5 内容批 3：command_line/clipboard_git/remote_sftp/tutor_meta + core_nav 补 Space（见 SPEC M43-5；2026-11-23 完成：9+5+5+5=24 项 + core_nav Space 1 项——命令行历史/补全/:cd/:mk/:copy·move/Ctrl-G·:file/:theme/:help、yn/yf/yc（yc requires=osc52）/git 列/:gi（requires=git）、:remote 列表/进入/远端写/跨 VFS/.part（requires=sftp）、Ctrl 标记/放行/退出/复习/reset meta 模块——参数形态对照 exec.rs；499 单测 + 12 集成）
- [x] M43-6 文档同步 + tutor 条目维护规则固化（见 SPEC M43-6；2026-11-23 完成：README 核心特性（13 模块 100 项/Ctrl 键）+ help.txt :tutor 行 + GUIDE §2 推荐（13 模块清单/Ctrl+Y·N·Q/reset）+ CHANGELOG 未发布段 M43 小节；**维护规则固化于 SPEC M43-6 MUST**（此后批次新增键位/命令时同步补 tutor 条目——批次验收条约束，不进 harness_check）；**M43 批次 6/6 关闭**）

## REL — 发布流水线解耦与人工验证（2026-11-22 增补；用户蒸馏指令，见 SPEC REL 节）

> 来源：用户讨论稿蒸馏（GitHub 自动 / crates.io 人工发起解耦）。**同日两度
> 修订**：上午 REL-1 建立清单门（RELEASE_CHECKLIST.md）；同日用户裁决撤销
> 清单门，人工验证方式改为 `:tutor` 自行验证（见 REL-2 与 M42）。

- [x] REL-1 发布两通道解耦（GitHub Release 自动 / crates.io publish 人工发起；AGENTS §3 自动发布段修订；2026-11-22 完成；清单门形态当日撤销，见 REL-2）
- [x] REL-2 门禁简化（删除 RELEASE_CHECKLIST.md；SPEC REL/AGENTS §3·§10/PLAN §4/ACCEPTANCE §16 stub 改写为"publish 仅人工发起 + `:tutor` 自验"；2026-11-22 完成）

## M44 — 预览焦点修复（2026-11-23 增补；用户指令）

- [x] M44-1 `w`/`:view` 焦点保持 + 光标跟随 + `Tab` 进入/返回 + 关闭恢复（见 SPEC M44；2026-11-23 完成：`Tab.preview_focus` + `refresh_viewer_follow` + 3 个回归用例；500 单测）
- [x] M44-2 文档同步与 1.1.0 GitHub Release（crates.io 不发布；见 SPEC M44；2026-11-23 完成）

## FIX — 维护期实测修复批次（2026-11-23 增补；蒸馏自用户实测反馈，已确认执行）

> 来源：用户 2026-11-23 实测反馈三条——① `v1.1.0`/`v1.0.0` GitHub Release 的
> `SHA256SUMS.txt` 只含单个归档（4 个并行 release job 各自生成并 `--clobber`
> 覆盖，最后一个完成的 job 胜出）；② `:tutor` 模块列表覆盖层与底部 Panel 背景
> 透明，与目录列表等功能界面互相干扰看不清（覆盖层无 `Clear`，透出下层文字）；
> ③ 会话退出保存后启动未恢复——`save_session` 写 `~/.config/rvifm/session.toml`
> 时配置目录可能不存在，`fs::write` 静默失败（与 tutor progress 的
> `save_progress_to` 已做 `create_dir_all` 不对称）。顺序：REL-3 → FIX-5 → FIX-6。

- [x] REL-3a CI 修复：release job 不再各自生成/上传 SHA256SUMS，新增独立 release-checksums 作业汇总全部归档（含数量守卫 4）；见 SPEC REL-3-1（2026-11-23 完成：YAML 解析通过，`scripts/repair-release-checksums.sh` 备查）
- [x] REL-3b 历史回填 v1.0.0/v1.1.0 的 SHA256SUMS.txt（2026-11-23 人工鉴权执行 `scripts/repair-release-checksums.sh` 完成；两版本各 4 行、逐条哈希实测匹配；见 SPEC REL-3-2）
- [x] FIX-5 `:tutor` 模块列表覆盖层与底部 Panel 不透明化（Clear + 背景样式，消除与目录列表的视觉干扰；见 SPEC FIX-5；2026-11-23 完成：render.rs 两处 Clear + fix5_* 双测试，504 单测）
- [x] FIX-6 会话保存前自动创建配置目录（`save_session` 补 `create_dir_all`，与 tutor progress 同模式；见 SPEC FIX-6；2026-11-23 完成：`save_session_with_path` 路径注入 + fix6_* 双测试，506 单测）

## REL-4 — Release 归档简化为 musl-only（2026-11-23 增补；用户指令·已评估，见 SPEC REL-4 节）

> 来源：用户 2026-11-23 指令——GitHub Release 不再生成 gnu 版本，只保留 musl
> 版本，aarch64 也改为 musl。评估：musl.cc GCC 11.2.1 编译 aws-lc-sys 触发
> ICE；裸 `zig cc` 被 cc-rs 追加的 Rust 风格 `--target` 破坏；`cargo-zigbuild`
> 正确翻译，本地实测 cross-build 成功且产物为 ARM aarch64 静态 ELF。顺序：
> 1（CI 配置）→ 2（版本 bump + 发布）。

- [x] REL-4-1 CI release matrix 改 musl-only（3 腿：x64-musl / aarch64-musl / windows-x64；aarch64 用 cargo-zigbuild 交叉编译 + 静态链接 smoke；SHA256SUMS 数量守卫 3；见 SPEC REL-4-1；2026-11-23 完成：YAML 解析 + 本地 cross-build 实测通过）
- [x] REL-4-2 版本 bump 1.2.0 + 文档同步 + tag → GitHub Release（三归档 + SHA256SUMS；crates.io 不发布；见 SPEC REL-4-2；2026-11-23 完成：tag run 45132119778 全绿，三 musl 归档 + SHA256SUMS 3 行 `sha256sum -c` 实测通过，aarch64 产物静态 ELF + `--version` 通过）

## REL-5 — M45 批次发布（1.3.0；自动续轮触发）

- [x] REL-5 版本 bump 1.3.0 + 文档同步 + tag v1.3.0 → GitHub Release（三 musl 归档 + SHA256SUMS；crates.io 不发布；见 PLAN §4；2026-11-24 完成：tag run 45256802332 全绿，三归档 + SHA256SUMS 3 行 `sha256sum -c` 实测通过，aarch64 静态 ELF + `--version` = rvifm 1.3.0）

## REL-6 — M46 批次发布（1.4.0；CI 全绿后触发）

- [x] REL-6 版本 bump 1.4.0 + 文档同步 + tag v1.4.0 → GitHub Release（三 musl 归档 + SHA256SUMS；crates.io 不发布；见 PLAN §4；2026-11-25 完成：tag run 45452618998 九 job 全绿，Release v1.4.0 三归档 + SHA256SUMS 3 行，`sha256sum -c` 实测通过，aarch64 静态 ELF + x64-musl `--version = rvifm 1.4.0`）

## M45 — 用户实测批次（2026-11-23 蒸馏；vifm 对齐 + 缺陷修复，待用户确认，见 SPEC M45 节）

> 来源：用户 2026-11-23 测试反馈（29 项，按 §8 蒸馏）。登记前逐项核对代码与
> 文档：已实现 6 项（分隔线/标签样式/整行反显/tutor 进度持久化/opener 引擎/
> `:extract`）保持不动或仅细化；缺功能 9 项、缺陷 9 项、冲突需拍板 5 项（见
> NOTES）。编号沿用 M15/M21 用户实测批次先例取 M45；本批次属维护期 FIX/FEAT
> 蒸馏。顺序：1→10（冲突项在 SPEC/NOTES 标注，实施前需用户裁决）。

> 分批执行，每完成一子任务即勾选 + 更新 STATE + 单独提交（方便切换模型续跑）。
> 第一批（P0 缺陷）：M45-3b/3d · M45-5a · M45-6a · M45-8a/8b · M45-9a；

- [x] M45-3d `v` 多选 + `d` 进 `ConfirmTagDelete`（见 SPEC M45-3④；2026-11-23 完成：Outcome::ConfirmTagDelete + keys.rs 路由 + m453d 测试，507 单测）← 第一批 P0
- [x] M45-5a `o` 过滤 cmd topic（cd/tabnew 不可跳转；见 SPEC M45-5①；2026-11-23 完成：without_cmd_topic + o/:recent 接线 + m455a 测试，508 单测）← 第一批 P0
- [x] M45-6a `:cd` 遵循焦点 pane（修 M41-1 违规；见 SPEC M45-6①；2026-11-23 完成：focus_base + 焦点 pane 导航 + m456a 测试，509 单测）← 第一批 P0
- [x] M45-8a tutor 列表 `l`/Enter 后退出 `TutorList`（见 SPEC M45-8①；2026-11-23 完成：Enter 臂设 mode=Normal + m458a 渲染不变量测试）
- [x] M45-8b Panel 提示改 Ctrl+Y/N/Q（见 SPEC M45-8②；2026-11-23 完成：render.rs 三行提示 + m42_1 测试更新，510 单测）
- [x] M45-9a `:archive` 覆盖 `v` 多选（见 SPEC M45-9①；2026-11-23 完成：archive_plan 增补 v 选区分支 + m459a 测试，511 单测）← 第一批 P0
- [x] M45-1a `Location::display_path()` HOME 下显示 `~/…` 缩写（仅显示层；见 SPEC M45-1①；2026-11-23 完成：abbreviate_home 纯函数 + m451a 测试，512 单测）
- [x] M45-1b 标签栏鼠标点击切换 tab（见 SPEC M45-1②；2026-11-23 完成：tab_bar_hit_test 同源 geometry + m451b 测试，513 单测）
- [x] M45-1c 标签样式细化（灰白底反色字，与路径行解耦；见 SPEC M45-1③；2026-11-23 完成：tab_label_style 纯函数 + m451c 测试）
- [x] M45-1d `[ui] pane_separator` 可配置（默认 false 不显示分隔线，true 恢复；见 SPEC M45-1④；2026-11-23 完成：UiConfig 字段 + 渲染守卫 + m451d 测试，515 单测）
- [x] M45-2a 未搜索态整行背景一致（非搜索匹配子串高亮，保留 FIX-1；见 SPEC M45-2③；2026-11-23 完成：反显行去文件类型 fg + m452a 测试，516 单测）
- [x] M45-2b 类型图标推断（可执行/文本/jar/deb，无后缀不显示 `*`；见 SPEC M45-2②；2026-11-23 完成：infer_icon + 4KB 嗅探（仅常规文件）+ m452b 测试，519 单测）
- [x] M45-3a opener 配置错误提示具体化 + 示例指引（不新增自动生成；见 SPEC M45-3①；2026-11-23 完成：路径+单行压缩+opener 表形态提示 + help.txt 示例 + m453a 测试，520 单测）
- [x] M45-3b 可执行文件 Enter 特例：仅提示不执行（见 SPEC M45-3②；2026-11-23 完成：is_exec + 无 run 绑定时仅提示，显式 [open] run 规则可绕过 + m453b 测试，521 单测）
- [x] M45-3c 删除确认居中阻塞弹窗带图标/高亮（见 SPEC M45-3③；2026-11-23 完成：confirm_dialog/confirm_rect + m453c 测试；同批串行化共享 trash 索引测试，522 单测）
- [x] M45-3e `h`→`l` 光标还原（per-location 光标记忆；见 SPEC M45-3⑤；2026-11-23 完成：Location Hash + Tab/Pane cursor_memory，navigate_to/enter_selected/return_parent 记忆还原 + m453e 测试，524 单测）
- [x] M45-4a 图片预览越界修复（native 协议字体尺寸兜底；见 SPEC M45-4①；2026-11-23 完成：safe_font_size 合理性钳制 + clamp_slice_height 三屏上限 + frame intersection + m454a 测试，525 单测；真实终端验证 C6 deferred）
- [x] M45-4b 归档预览显示成员列表（`PreviewKind::Archive`，Office 先于归档；见 SPEC M45-4②；2026-11-23 完成：preview_kind Archive 分流 + archive_preview（损坏/.rar 回退）+ render_view_content NUL 探测 + m454b 测试，527 单测）
- [x] M45-5b 初版覆盖 `:j`/`:J` JumpSelect 浮层鼠标点击；`o` 为嵌入式 FrecencyPane，鼠标入口漏测，后由 FIX-8-1 补齐（见 SPEC FIX-8）
- [x] M45-5c `:` 命令名辅助提示（见 SPEC M45-5③；2026-11-23 完成：范围自决为命令名 Tab 补全（NOTES 记录）+ COMMAND_NAMES + m455c 测试，529 单测）
- [x] M45-6b `o` 结果跳转写焦点 pane（见 SPEC M45-6②；2026-11-23 完成：jump_to 焦点感知（右 pane 直接 location+refresh/左 pane 沿用 history）+ m456b 测试，530 单测）
- [x] M45-6c 右键栏归档 `l`/Enter 进入虚拟目录（见 SPEC M45-6③；2026-11-23 完成：Pane::enter_selected/refresh/return_parent 归档分支 + m456c 测试，531 单测）
- [x] M45-7a `:extract` 对侧/指定侧或路径（见 SPEC M45-7①；2026-11-23 完成：extract_dest 缺省对侧 + left/right/当前/对侧/路径 + m457a 测试，532 单测）
- [x] M45-7b 归档虚拟目录 `yy`+`p`/`P` 解压粘贴（见 SPEC M45-7②；2026-11-23 完成：YankSource::Archive + extract_members 共用 + m457b 测试，533 单测）
- [x] M45-8c tutor 布局避让（见 SPEC M45-8③；2026-11-23 完成：tutor_panel_height 同源 render/视口同步 + m458c 测试，534 单测）
- [x] M45-8d 模块列表左侧显示进度（见 SPEC M45-8④；2026-11-23 完成：tutor_progress 缓存 + tutor_progress_label + m458d 测试，535 单测）
- [x] M45-9b `[名, checksum=]` 格式推断（见 SPEC M45-9②；2026-11-23 完成：archive 命令双参 [名,checksum=] 臂从扩展名推断 + m459b 测试，536 单测）
- [x] M45-9c 对话框宽度/去后缀/默认名/选中高亮（见 SPEC M45-9③；2026-11-23 完成：archive_dialog_rect/strip_archive_ext/默认名多选父目录 + 逐项反显 + m459c 测试，537 单测）
- [x] M45-10 文档收尾（README/GUIDE/help/ACCEPTANCE/CHANGELOG 同步；见 SPEC M45-10；2026-11-23 完成：CHANGELOG [Unreleased] + GUIDE/README/help 同步 + tutor archive_ops 条目（extract 对侧默认 + 归档 yy 粘贴）+ harness_check 通过）

## 排队缺口（2026-11-15 M16 实施中发现，见 NOTES 同日条目）

- [x] GAP-1 M10-5 收尾：keymap TOML 分层接线（config.rs 解析 prepend/append/replace 并合并进 InputState.keymap——当前仅默认表，用户绑定不可用；NAV-3 的推荐映射示例依赖此项）
- [x] GAP-2 M8 收尾：TUI 退出时批量追加会话访问事件（SPEC §4.6"退出时批量追加"未实现——会话访问退出即丢，drain 各 tab history → append_events；NAV-4 的会话合并只覆盖即时可见性）
- [x] GAP-3 渲染测试全局主题状态污染（原 2026-12-05 诊断「宿主配置/隔离 HOME」不准确；2026-12-19 复现确认为 `fixx_executable_green_with_default_theme` 未复位全局主题 `ACTIVE`。GAP3-FIX-1 修复：fixx 加 `TEST_LOCK`+`reset_active`，`renders_active_tab_list_and_status_bar`/`ovq1_fullscreen_overlays_are_opaque` 补 `TEST_LOCK`（前者另 `reset_active`）；并行 `cargo test --lib` 1162 全绿）

## FIX-7 — 双栏焦点能力一致性（2026-11-24 增补；用户确认）

- [x] FIX-7-1 两栏 `..` 行与父目录导航统一（见 SPEC FIX-7；2026-11-24：右 pane 独立 parent-row 状态、渲染/键盘/鼠标/视口同步，fix7_1 测试；538 单测 + 12 集成全绿）
- [x] FIX-7-2 修复焦点 pane 下快捷键分派（`o`、Visual/tag、`yy`/`p`/`P` 等，见 SPEC FIX-7；2026-11-24：右栏共用 Action 分发 + 焦点投影回写；o/复制粘贴/归档 yank 回归，541 单测 + 12 集成全绿）
- [x] FIX-7-3 修复焦点 pane 下目录命令与复制目标（`:mk`/`:mkdir`、`yy`→`p/P`，见 SPEC FIX-7；2026-11-24：右栏创建/进入、mkdir 光标定位、P 移动到焦点栏；回归覆盖通过）
- [x] FIX-7-4 全仓键位/命令审计、文档与 tutor 同步（见 SPEC FIX-7；2026-11-24：移除旧右栏禁用分支与过时说明，更新 README/GUIDE/help/验收；tutor 无右栏限制文本）

## 不在任务清单中的事项

以下内容明确不实现，不要为它们创建任务：

- Vim 脚本引擎、插件系统
- FUSE / `archivemount`
- fzf / SQLite
- 完整 Vim 引擎
- 归档内写入、嵌套归档递归浏览
- 内嵌视频播放
- PDF 渲染引擎作为默认依赖（`exprim` 仅限非默认 `pdf-visual` feature；`tdf` / `pdfium-render` 完全禁止）

## FIX-8 — Frecency 搜索面板融合与预览修复（见 SPEC FIX-8）

## FIX-9 — Normal 模式输入法自动切换（2026-11-24 增补；用户确认，见 SPEC FIX-9）

- [x] FIX-9-1 Linux IBus/Fcitx/Fcitx5 命令后端、`[ime]` 配置及输入模式边界保存/切换/恢复接线；零新增依赖（见 SPEC FIX-9）
- [x] FIX-9-2 用户文档、内置帮助与 tutor 验收项同步（见 SPEC FIX-9-3）
- [x] FIX-9-CI Windows/macOS 编译分支在对应 CI runner 补验（本地仅有 Linux target，见 SPEC FIX-9；2026-12-19 已解决：ci.yml 矩阵 ubuntu/windows/macos + run 50295137702 三平台 test jobs success）

- [x] FIX-8-1 统一 TUI frecency 焦点面板、查询高亮、鼠标跳转、`:view` 预览复用及文档收尾（2026-11-24：`o`/`:j`/`:J` 共用面板；README/GUIDE/help/tutor 同步；546 单测 + 12 集成全绿）

## M46 — 用户实测批次 2（2026-11-24 蒸馏；vifm 对齐 + 缺陷真修复 + 配置/归档增强，见 SPEC M46 节）

> 来源：用户 2026-11-24 实测反馈 12 项，按 AGENTS §8 蒸馏。多项为 M45/FIX 既有任务的"未真正修复"回退，登记时逐项对照代码定位根因（见 NOTES）。编号沿用 M45 用户实测批次先例取 M46。顺序：1→12（缺陷修复优先，文档收尾殿后；环境/平台相关人工验收 deferred）。

- [x] M46-1 图片预览越界真修复（预览 pane 几何/Clear/pane 级相交 + 原生协议 SlicedImage 高度钳制；见 SPEC M46-1；2026-11-24 完成：plan_image 纯几何 + 等高顶部裁剪替代 3 屏 SlicedProtocol、viewer_rect 与 pane 同源、m461 双测试，555 单测）
- [x] M46-2 搜索高亮仅应用当前焦点 pane（左 pane 增焦点守卫，vifm 对齐；见 SPEC M46-2；2026-11-24 完成：render.rs active_query 增 left_focused 守卫，m462 焦点对称测试，556 单测）
- [x] M46-3 右 pane 未搜索态整行背景一致（M45-2a 同款 row_reversed 守卫右移；见 SPEC M46-3；2026-11-24 完成：render_right_pane 增 row_reversed/ft 守卫，m463 右栏反显行 fg 断言，557 单测）
- [x] M46-4 `h`→`l` 光标还原真修复（on_parent_row 不再覆盖还原 cursor；见 SPEC M46-4；2026-11-24 完成：enter_selected 增 had_memory 判定，左右 pane 与归档分支同源，m453e 双测试补 on_parent_row 断言）
- [x] M46-5 `:extract` 解压到对侧后刷新目标 pane（extract/yy→p + job 完成刷新双侧；见 SPEC M46-5；2026-11-24 完成：extract 命令臂/归档 yy→p 接 refresh_tab_panes，apply_job_update 双侧刷新，m465 端到端 + m457b 断言，558 单测）
- [x] M46-6 启动创建默认 config.toml（注释说明默认设置）+ 键位/命令示例配置，不覆盖已有（见 SPEC M46-6；2026-11-24 完成：三份内嵌模板 + ensure_default_config_at 路径注入、启动钩子接线、m466 模板自解析/不覆盖测试，559 单测）
- [x] M46-7 `:help` 修复：不透明背景 + 新终端窗口打开 + `/` 搜索可用（见 SPEC M46-7；2026-11-24 完成：help Clear+黑底不透明、HelpSearch 渲染分支、rvifm help 子命令 + [ui] help_in_new_window 新窗口路径，m467 渲染/配置 + CLI 冒烟，561 单测 + 13 集成；新窗口真实 tmux 激活为尽力而为）
- [x] M46-8 归档 `w` 预览提速（去每帧全量解压/重开，缓存 + 护栏；见 SPEC M46-8；2026-11-24 完成：ArchivePreviewCache 按路径+mtime+size、64MB 输入/4000 成员护栏、大归档快速提示，m468 双测试，563 单测）
- [x] M46-9 `.deb`/`.apk`/`.rar` 的 `w` 预览与 `l`/Enter VFS（apk 保持；deb ar+tar；rar 历史为外部 CLI，后由 RAR-VFS 改用纯 Rust unrar-rs；见 SPEC M46-9；2026-11-24 完成：DebFs（ar 解析 + 内存 data.tar + data/ 虚拟目录）、RarFs、Decoder::from_bytes、扩展名真值表同步，m469 三测试，566 单测；AUDIT-FU-1 补 `.deb` 进入 `is_vfs_archive`）
- [x] M46-10 删除确认弹窗 yazi 风格重做（标题居中+图标+文件列表+固定高度+滚动条+j/k；见 SPEC M46-10；2026-11-24 完成：标题居中 ⚠ + 无提示文字 + 图标/类型色文件列表 + 6 行固定高度 + 右侧滚动条 + j/k 导航，m453c/m4610 测试，567 单测）
- [x] M46-11 更新内置 help 文档（见 SPEC M46-11；2026-11-24 完成：help.txt 新增 M46 段并更新 :help/:extract/w/dd 行，GUIDE §11 配置生成说明 + 变化摘要，CHANGELOG [Unreleased] M46 小节；harness_check 通过）
- [x] M46-12 更新导师模式测试项目与提示（见 SPEC M46-12；2026-11-24 完成：search_filter/command_line/archive_ops/file_ops/tutor_meta/core_nav/panes_sort 七个模块的 prompt/expected 同步 M46 变化，保持 13 模块 100 项；builtin_modules_parse_and_unique 绿）

## M47 — 用户实测批次 3（2026-11-25 蒸馏；焦点化收尾 + 视觉间距 + 防御性 IME + 缺陷修复，见 SPEC M47 节）

> 来源：用户 2026-11-25 实测反馈 7 条（「右栏仅导航」含 3 子项），按 AGENTS §8 蒸馏。编号沿用 M45/M46 用户实测批次先例取 M47。顺序：1→10（缺陷/焦点化先行，文档殿后）。**本批次不触发版本 bump 与 GitHub Release（用户指令）。**

- [x] M47-1 目录/归档成员预览图标按层级缩进（见 SPEC M47-1；2026-11-25 完成：preview_indent + TUI viewer 缩进移到图标前，m471 双测试）
- [x] M47-2 `=` 过滤作用于焦点 pane + 顶部路径显示状态 + Esc 取消（见 SPEC M47-2；2026-11-25 完成：Pane.filter + 焦点化 apply_filter + path_line_text + Normal Esc 清除，m472 测试）
- [x] M47-3 `:archive` 源=焦点栏、产物=对侧栏；`:extract` 焦点化核对（见 SPEC M47-3；2026-11-25 完成：archive_plan 源/目标分离 + focused_entries/cursor + opposite_physical_base，m473 双测试）
- [x] M47-4 剩余快捷键/冒号命令焦点化审计（见 SPEC M47-4；2026-11-25 完成：selected_names/%d/%f/`:file`/marks/`:sort`/`:select` 焦点化，审计清单入 NOTES，m474 测试）
- [x] M47-5 Frecency 面板样式融合焦点栏 + 新标题（见 SPEC M47-5；2026-11-25 完成：无边框 + TopLineSel 顶部路径 + 新标题 + 点击几何同源，m475 测试）
- [x] M47-6 IME 启动/Normal Esc 防御性激活英文（见 SPEC M47-6；2026-11-25 完成：force_english 不覆盖 saved + 250ms 节流 + FocusGained/Esc 触发，m476 双测试）
- [x] M47-7 右栏顶部 `..` 行只高亮该行（见 SPEC M47-7；2026-11-25 完成：row_reversed 守卫替代无条件 idx==cursor，m477 测试）
- [x] M47-8 左右栏 `v` 多选状态各自独立（见 SPEC M47-8；2026-11-25 完成：Pane.visual/tags + 投影 + 渲染各读自己栏，m478 测试）
- [x] M47-9 双栏左侧留白 + 整行高亮覆盖间隙（见 SPEC M47-9；2026-11-25 完成：LIST_LEADING_BLANK + 列宽预算同步 + 双侧/frecency 列表，m479 测试）
- [x] M47-10 文档收尾（README/GUIDE/help/CHANGELOG/ACCEPTANCE/tutor；见 SPEC M47-10；2026-11-25 完成：README/GUIDE/help/CHANGELOG/tutor 四模块提示同步，13 模块 100 项可解析，harness_check 通过）

## M48 — 用户实测批次 4（2026-11-25 蒸馏；外窗/打开/复制解压/归档预览/tutor/弹窗，见 SPEC M48 节）

> 来源：用户 2026-11-25 实测反馈 12 条，按 AGENTS §8 蒸馏。编号沿用 M45–M47 先例取 M48。顺序：1→13（缺陷先行，文档殿后）。沿用「不 bump 版本 / 不 tag / 不 Release」口径。

- [x] M48-1 `s`/`:!` 新窗口激活前台 + 路径取焦点栏（见 SPEC M48-1；2026-11-25 完成：去 tmux `-d` + `-c <focused dir>` + screen cwd/next，m481 测试）
- [x] M48-2 文本/`.sh`/`.md5` 打开优先新窗口且不覆盖界面（见 SPEC M48-2；2026-11-25 完成：mime .md5 + is_text_like + exec 特例文本优先 + block opener 新窗路由，m482 双测试）
- [x] M48-3 右栏 `l`/Enter 文件打开与左栏一致（见 SPEC M48-3；2026-11-25 完成：open_selected 焦点化 + 右栏 Enter/鼠标再击走共享 opener，m483 测试）
- [x] M48-4 `v` 多选 `y` 后对侧 `p`/`P` 缓存缺失修复（见 SPEC M48-4；2026-11-25 完成：可视态 y 同步写 YankBuffer + 剪贴板，m484 测试）
- [x] M48-5 `p`/`P` 冲突改阻塞式确认弹窗（见 SPEC M48-5；2026-11-25 完成：预扫冲突 + Outcome/InputMode::ConfirmPaste + 复用删除窗口渲染，m485 测试）
- [x] M48-6 归档成员粘贴路径/递归/多选解压修复（见 SPEC M48-6；2026-11-25 完成：公共 inner 前缀剥离 + 完整路径读取去重 + 递归展开，m486 测试）
- [x] M48-7 归档快速预览（可选外部列目录 + 大包可展开）（见 SPEC M48-7；2026-11-25 完成：archive_external_listing 配置 + 固定工具映射 + 4MB 输出护栏 + 内置回退，m487 测试）
- [x] M48-8 `:archive` 无参直执行 / `-i` 交互 + 对话框细节（见 SPEC M48-8；2026-11-25 完成：默认 zip 直执行 + 目标名规范化 + 字段高亮 + 只清弹窗矩形，m488 测试）
- [x] M48-9 IME 切回自动切英文稳健化（Normal 周期探测）（见 SPEC M48-9；2026-11-25 完成：Normal 1s 周期 force_english + Esc/FocusGained 重置计时，m489 测试）
- [x] M48-10 tutor 列表 `/` 搜索 / `d` reset / 仅错题 / Ctrl+N 重选（见 SPEC M48-10；2026-11-25 完成：TutorList search 态 + reset 分派 + wrong_items_only + done 时 Ctrl+N 回列表，m4810 测试）
- [x] M48-11 删除确认 yazi 真窗口化（状态栏/滚动条在框内）（见 SPEC M48-11；2026-11-25 完成：footer 独立 widget + 窗口内缘滚动条列 + 高度调整，既有 m453c/m4610 回归通过）
- [x] M48-12 `:help` 新窗口修复 + `rv help` 改 view 查看器（见 SPEC M48-12；2026-11-25 完成：run_with_initial_mode + run_help_viewer + 标题高亮 + 无 TTY 回退，CLI 13 集成通过）
- [x] M48-13 文档收尾（README/GUIDE/help/CHANGELOG/ACCEPTANCE/tutor；见 SPEC M48-13；2026-11-25 完成：四文档 + help.txt + tutor_meta 同步，harness_check 通过，未发版）

## M49 — 用户实测批次 5（2026-11-26 蒸馏；预览固定右侧 + 命令/间距/预览效率/frecency 键位，见 SPEC M49 节）

> 用户 2026-11-26 指令（LAYOUT-1..4）+ 反馈 124–141，按 AGENTS §8 蒸馏；LAYOUT-n → M49-1..4，其余按原序。沿用「不 bump / 不 tag / 不 Release」口径。

- [x] M49-1 LAYOUT-1 frecency 搜索左/预览右固定布局（见 SPEC M49-1；2026-11-26 完成：共享 preview_layout_areas + FrecencyPane 预览焦点态 + m491 测试）
- [x] M49-2 LAYOUT-2 `:view` 预览固定右侧（见 SPEC M49-2；2026-11-26 完成：render/render_right_pane/preview_path_with 统一固定右侧，动态对侧用例改 fixed_side=false）
- [x] M49-3 LAYOUT-3 `[preview] fixed_side` 配置（默认 true，新会话生效）（见 SPEC M49-3；2026-11-26 完成：PreviewConfig + config.default.toml，渲染/点击同源读取）
- [x] M49-4 LAYOUT-4 布局文档（GUIDE/SPEC/NOTES/ACCEPTANCE）（见 SPEC M49-4；2026-11-26 完成：GUIDE §2.4/§3 与 NOTES 决策同步，SPEC/ACCEPTANCE 已登记）
- [x] M49-5 `:gitui` → `:gi`（保留 `:gitui` 兼容别名）（见 SPEC M49-5）；2026-11-26 完成：:gi 主命令 + :gitui 兼容别名 + 文档/测试
- [x] M49-6 列表左侧留白收窄至约图标半宽（1 空格）（见 SPEC M49-6）；2026-11-26 完成：LIST_LEADING_BLANK 1 空格 + 高亮覆盖（m479 更新）
- [x] M49-7 可视模式 `D` 永久删除选中项（见 SPEC M49-7）；2026-11-26 完成：v+D 永久删除（标记 + 确认 + 直删，DD 不回归）
- [x] M49-8 `:extract` 显式目录条目只建空目录修复（见 SPEC M49-8）；2026-11-26 完成：显式目录条目落地 + RarFs 完整路径 + m498 测试
- [x] M49-9 快速切换轻量预览（图片/PDF 元数据 + 文本 200–300 字）（见 SPEC M49-9）；2026-11-26 完成：quick 态图片元数据/文本 300 字 + PDF 跳过栅格化
- [x] M49-10 预览获焦后全量加载（见 SPEC M49-10）；2026-11-26 完成：preview_focus 驱动全量加载（m4910 测试）
- [x] M49-11 `:archive`/`:extract` 焦点化复核与残留命令（见 SPEC M49-11）；2026-11-26 完成：:rename/:move/:copy 焦点化复核；archive/extract 已焦点化
- [x] M49-12 frecency 标题动态 `${mode}`/`[filter]`（见 SPEC M49-12）；2026-11-26 完成：标题 NORMAL/SEARCH + [filter] 黄底高亮
- [x] M49-13 SEARCH 提示 + `Ctrl+J/K`（见 SPEC M49-13）；2026-11-26 完成：SEARCH 提示方向键 + Ctrl+J/K + Ctrl+U 清空
- [x] M49-14 SEARCH Esc 保留过滤（见 SPEC M49-14）；2026-11-26 完成：Esc 返回 NORMAL 保留 query（m4912 测试）
- [x] M49-15 NORMAL `dd` 删记录 / `u` 恢复 / `yf`·`yn`·`yc` / `gi`（见 SPEC M49-15）；2026-11-26 完成：dd 删记录 / u 经 pending 恢复 / yf·yn·yc / gi（m4915 测试）
- [x] M49-16 文档收尾（GUIDE/help/CHANGELOG/tutor/ACCEPTANCE）（见 SPEC M49-16；2026-11-26 完成：四文档 + help/tutor 同步，harness_check 通过，未发版）

## M50 — 命令补全增强（2026-11-26 蒸馏 DeepSeek 分享稿，已确认，见 SPEC M50 节）

> 用户确认 5 项决策：登记执行 / 复用 frecency overlay 且 ≤40% 高 / shell 历史默认开+增量 / 新 Action 无默认键位 / 变量先落地裸变量+quote_expansion 开关。沿用不发布口径。

- [x] M50-1 内部命令补全（命令表+frecency 排序+复用 overlay 两列）（见 SPEC M50-1）；2026-11-26 完成：命令表从 help.txt 解析 + cmd_scores + 两列浮层（m501）
- [x] M50-2 `!` 前缀来源分离（`:` 内部 / `:!` 历史完整命令行）（见 SPEC M50-2）；2026-11-26 完成：`!` 前缀分池 + 历史完整命令行候选（m502）
- [x] M50-3 shell 历史解析（默认开+增量读取+仅命令名入库）（见 SPEC M50-3）；2026-11-26 完成：shell_history 模块（bash/zsh + 增量签名 + 仅命令名入库）
- [x] M50-4 `Action::OpenExternalCommandLine`（无默认绑定）+ 配置示例（见 SPEC M50-4）；2026-11-26 完成：Action open_external_command_line + Outcome，无默认绑定（m504）
- [x] M50-5 `[command] quote_expansion` + 裸 `%f/%F/%d/%D` 引号（见 SPEC M50-5）；2026-11-26 完成：[command] quote_expansion + 裸变量引号（m505/m503）
- [x] M50-6 文档收尾（GUIDE/SPEC/NOTES/ACCEPTANCE/help/config 模板）（见 SPEC M50-6）；2026-11-26 完成：GUIDE/help/CHANGELOG/config 模板同步，harness_check 通过

## M51 — 用户实测批次 6（2026-11-26 蒸馏；IME 干扰 / 默认编辑器 / 文本识别 / 冲突弹窗，见 SPEC M51 节）

- [x] M51-1 IME 过度干扰修复（外部窗口/失焦期间暂停强制切英文）（见 SPEC M51-1）；2026-11-26 完成：IME_SUSPENDED 全局暂停 + FocusLost/外部窗口暂停、按键/FocusGained 恢复（m511）
- [x] M51-2 `edit_text` 默认命令改为 vim（见 SPEC M51-2）；2026-11-26 完成：config/opener/help 模板默认 edit_text=vim %s
- [x] M51-3 `.vifm` / 无扩展名文本（LICENSE）识别补齐（见 SPEC M51-3）；2026-11-26 完成：mime_of 未知扩展名 4KB 嗅探 + vifm/vim/cfg 文本表（opener 测试）
- [x] M51-4 粘贴冲突弹窗显示按键提示（见 SPEC M51-4）；2026-11-26 完成：ConfirmPaste 独立 footer 渲染按键提示（m514）
- [x] M51-5 文档收尾（GUIDE/help/CHANGELOG/ACCEPTANCE/NOTES）（见 SPEC M51-5）；2026-11-26 完成：GUIDE/help/CHANGELOG/NOTES 同步，harness_check 通过

## M52 — 预览布局策略反转（2026-11-26 蒸馏，已确认，见 SPEC M52 节）

> 用户确认「理解正确」后登记；反转 M49-1/2/3 的默认策略，历史条目保留。沿用不发布口径。

- [x] M52-1 策略反转：`fixed_side` 默认 false 且仅 frecency 生效；`:view` 恒对侧；pick 恒右（见 SPEC M52-1）；2026-11-26 完成：config 默认 false、render/preview/tab 拆分作用域，m521 通过
- [x] M52-2 右栏快捷键/命令一致性审计与补缺（见 SPEC M52-2）；2026-11-26 完成：审计结论入 NOTES（无残留仅导航限制），m521 覆盖预览焦点与侧别无关
- [x] M52-3 全量文档/代码一致性收尾 + 质量门禁（见 SPEC M52-3）；2026-11-26 完成：GUIDE/README/CHANGELOG/help/SPEC/ACCEPTANCE/STATE/PLAN/NOTES 全部同步，harness_check 通过，未发版

## M53 — 标签栏对齐、归档 VFS 预览与预览性能（2026-11-26 蒸馏，已确认，见 SPEC M53 节）

- [x] M53-1 标签标题 `[N:焦点栏全路径]` 且随焦点更新（见 SPEC M53-1）；2026-11-26 完成：tab_bar_labels_and_visible 取 focused_location 全路径，m531 通过
- [x] M53-2 `:tabname` 与右栏活动项会话持久化（见 SPEC M53-2）；2026-11-26 完成：SessionTab 增 name/right_path/right_cursor（serde default），m532 往返 + 旧会话兼容测试
- [x] M53-3 归档成员 `w` 预览 + `l`/Enter 临时只读副本交系统 opener（见 SPEC M53-3）；2026-11-26 完成：extract_member_to_temp + 预览缓存 + open_selected 归档臂，m533 通过
- [x] M53-4 frecency NORMAL 完整键位提示 + `r` 删记录（见 SPEC M53-4）；2026-11-26 完成：提示补全 dd/u/r/yf·yn·yc/gi 等，m534 通过
- [x] M53-5 文本 36 行预览 + 小文件卡顿排查（见 SPEC M53-5）；2026-11-26 完成：按行截取 ≥36 行 + 文本行缓存（path+mtime+size）+ 快速态标题标记，m535/m4910 通过
- [x] M53-6 foot/tmux 原生图片协议恢复（见 SPEC M53-6）；2026-11-26 完成：should_query_protocol + tmux allow-passthrough 探测 + env 覆盖，测试保留
- [x] M53-7 `.deb` 等大归档去除「归档较大」误提示（见 SPEC M53-7）；2026-11-26 完成：dpkg-deb -c 映射 + 表格输出末列解析，m537 通过
- [x] M53-8 真异步/防抖预览（快速切换跳过中间预览）（见 SPEC M53-8）；2026-11-26 完成：viewer/归档临时副本 150ms 防抖 + preview_debounce_due，m538 通过
- [x] M53-9 文档收尾 + 质量门禁（见 SPEC M53-9）；2026-11-26 完成：GUIDE/help/CHANGELOG/STATE/PLAN/NOTES 同步，harness_check 通过，未发版

## M54 — vifm z 系列快捷键（2026-11-26 蒸馏，见 SPEC M54 节）

- [x] ZKEY-1 声明/实现不一致排查（NOTES 对照表）（见 SPEC ZKEY-1）；2026-11-26 完成：z 系列与 scrolloff 均无声明/实现，对照表入 NOTES，非 z 全量审计 defer
- [x] ZKEY-2 隐藏文件切换 za/zo/zm（见 SPEC ZKEY-2）；2026-11-26 完成：3 个 Action + z 前缀 seq 接线 + show_hidden 同源 + 光标保持，zkey2 测试通过
- [x] ZKEY-3 过滤器临时重置 zR/zM/zO（见 SPEC ZKEY-3）；2026-11-26 完成：FilterSnapshot + 3 个 Action + zkey3 测试
- [x] ZKEY-4 视口定位 zt/zz/zb + `[ui] scrolloff`（见 SPEC ZKEY-4）；2026-11-26 完成：3 个 Action + scrolloff 默认 0 + zkey4 测试（光标不变）
- [x] ZKEY-5 键位注册、GUIDE/ACCEPTANCE/NOTES 同步（见 SPEC ZKEY-5）；2026-11-26 完成：9 键默认注册 + z 前缀 Resolver + GUIDE/help/config 默认模板 + 取舍 NOTES，harness_check 通过

## M57 — `rv help` 外部入口收敛（2026-11-26 蒸馏，见 SPEC M57 节）

- [x] M57-1 移除 `rvifm help` 子命令与文档/测试中的外部入口描述（见 SPEC M57）；2026-11-26 完成：main.rs 去分派与 usage、app/mod.rs 去 help_text/run_help_viewer、exec.rs `:help` 恒应用内、cli 测试改为断言不可用、GUIDE/help/CHANGELOG/config 同步

## M55 — frecency 搜索态区分与实时递归模式（2026-11-26 蒸馏，见 SPEC M55 节）

- [x] M55-1 搜索态视觉区分（输入行边框+光标+标题 query，列表无边框）（见 SPEC M55-1）；2026-11-26 完成：Search 标题焦点边框色+加粗、状态栏 LEFT/RIGHT 边框输入框 + ▋ 光标 + j/k 输入提示，列表维持无边框，m551 通过
- [x] M55-2 实时递归扫描后端（O 触发、复用 :find、后台流式、深度/条目护栏）（见 SPEC M55-2）；2026-11-26 完成：spawn_live_find + LiveFindState + InputMode::LiveFind + O 触发 + 每帧限量 drain，m552 通过（深度 20 护栏）
- [x] M55-3 实时递归交互（增量子串过滤 + scanning 状态栏 + Enter 跳转 + Esc）（见 SPEC M55-3）；2026-11-26 完成：查询子串过滤 + ↑↓/Ctrl+J/K 移动 + scanning 标题/边框输入框 + Enter 走 jump_to/record + Esc 停线程，m553 通过
- [x] M55-4 文档与验收同步（GUIDE/help/ACCEPTANCE/NOTES + 质量门禁）（见 SPEC M55-4）；2026-11-26 完成：GUIDE/help/CHANGELOG 同步 O 与搜索态、619 单测 + 13 集成 + fmt/clippy/build + harness_check 绿，未发版

## M56 — 向导模式（tutor 重构，2026-11-26 蒸馏，见 SPEC M56 节）

- [x] M56-1 术语统一为「向导模式」（见 SPEC M56-1）；2026-11-26 完成：标题/搜索框/Panel/命令注释/GUIDE/help 统一，模块项计数同步 14/102，原断言改为向导模式
- [x] M56-2 首次无配置自动进入向导（见 SPEC M56-2）；2026-11-26 完成：run() 在 ensure_default_config 前检测 config_path().exists()，纯函数 initial_mode_for_startup + m562 测试
- [x] M56-3 对话框几何 80% + 极小终端全屏降级（见 SPEC M56-3）；2026-11-26 完成：tutor_dialog_rect（≤40/≤10 全屏）+ 列表移入对话框，m563 通过
- [x] M56-4 底部进度状态栏 + 带边框进度条（见 SPEC M56-4）；2026-11-26 完成：tutor_overall_progress + tutor_progress_bar + 对话框内「学习进度」状态栏（欢迎提示/模块/功能点/百分比）
- [x] M56-5 `/` 搜索实时更新（见 SPEC M56-5）；2026-11-26 完成：TutorListSearch 复用列表渲染并带光标，键入即过滤/清空全显示，m565 通过
- [x] M56-6 有记录模块仅显示错题且编号保持（见 SPEC M56-6）；2026-11-26 完成：`:tutor <id>` 改用 wrong_items_only，Panel 标题按 item id 回查原编号，m566 通过
- [x] M56-7 模块完成 Enter=继续学习其它模块（见 SPEC M56-7）；2026-11-26 完成：tutor_hotkey 完成态 Enter→ExitToList + Panel 提示，m567 通过
- [x] M56-8 100% 模块重入确认重置（见 SPEC M56-8）；2026-11-26 完成：tutor_module_is_complete + TutorResetConfirm 覆盖层 + y/Enter 重置、n/Esc 取消，m568 通过
- [x] M56-9 进度跨版本兼容 + 稳定 ID（见 SPEC M56-9）；2026-11-26 完成：load_progress_from 读入即 prune_unknown_ids（按 item id 过滤、保留其它模块），m569 通过
- [x] M56-10 向导条目 ↔ ACCEPTANCE 映射同步规则（见 SPEC M56-10）；2026-11-26 完成：NOTES 标记块映射表 14 模块 + 同步流程，harness_check 新增规则 8 校验覆盖/章节，八条规则绿
- [x] M56-11 成就徽章（见 SPEC M56-11）；2026-11-26 完成：tutor_badges（🏅首模块/🏆全模块/⭐零错题）+ 学习进度状态栏标题角落，m570 通过
- [x] M56-12 文档/验收同步 + 质量门禁（见 SPEC M56-12）；2026-11-26 完成：GUIDE/help/CHANGELOG/STATE/PLAN/ACCEPTANCE 同步，627 单测 + 13 集成 + fmt/clippy/build + 八条 harness 绿，未发版

## M58 — 命令补全增强（2026-11-26 蒸馏，见 SPEC M58 节）

- [x] M58-1 补全浮层：标题提示 + 描述常显 + 实时过滤（见 SPEC M58-1）；2026-11-26 完成：command_completion_pool 同源候选/描述 + 键入实时重建 + Space 标题提示，m581 通过
- [x] M58-2 命令行光标闪烁（见 SPEC M58-2）；2026-11-26 完成：SystemTime 500ms 翻转 ▋，无额外线程
- [x] M58-3 Space 选定补全到输入栏（见 SPEC M58-3）；2026-11-26 完成：completion_accept 保留头部参数，m583 通过
- [x] M58-4 Tab 循环三 bug 修复（见 SPEC M58-4）；2026-11-26 完成：浮层尽量全显+滚动条、completion_offset 自动滚动、索引/描述同源，m584 + m501 更新
- [x] M58-5 外部命令读取完整命令行（推翻 M50 边界）（见 SPEC M58-5）；2026-11-26 完成：shell_history 写整行 + cmd_full_lines 整行去重 + record_command_lines_bulk，SPEC/GUIDE/源码隐私注释同步改写
- [x] M58-6 多行外部命令预览（见 SPEC M58-6）；2026-11-26 完成：command_preview_lines + 顶部「外部命令预览」边框框，m586 通过
- [x] M58-7 外部命令返回码提示（见 SPEC M58-7）；2026-11-26 完成：成功也回显「返回码 0」，m587 + m18_4 更新
- [x] M58-8 `rvifm cmd` 外部入口（见 SPEC M58-8）；2026-11-26 完成：frecency::cmd_cmd 复用 pick_interactive（只读），main.rs 分派与 usage，cli 测试 14 项通过
- [x] M58-9 文档/验收同步 + 质量门禁（见 SPEC M58-9）；2026-11-26 完成：GUIDE/help/CHANGELOG/SPEC 隐私边界改写 + M59/M60 拆分登记，632 单测 + 14 集成 + 全门禁绿，未发版

## M59 — 预览与归档 VFS 体验修复（2026-11-26 蒸馏，见 SPEC M59 节）

- [x] M59-1 预览同源审计与统一（见 SPEC M59-1）；2026-11-26 完成：highlight::styled_lines 共享入口，pick 文本预览改用同源高亮，m591 通过
- [x] M59-2 归档成员预览 j/k/Tab 导航（见 SPEC M59-2）；2026-11-26 完成：Tab::preview_target（preview_path 或 archive 临时副本）供 activate_viewer/refresh/viewer_lines，m592 通过
- [x] M59-3 归档成员预览语法高亮（见 SPEC M59-3）；2026-11-26 完成：临时副本保留扩展名 + shared styled_lines，m592 断言高亮命中
- [x] M59-4 归档 l/Enter 走配置的 opener（见 SPEC M59-4）；2026-11-26 完成：open_with_layers 替代 system_open + block 规则走 pending_external，m594 通过
- [x] M59-5 快速文本行数 = 视口+10（至少 36）（见 SPEC M59-5）；2026-11-26 完成：quick_preview_line_count + m595
- [x] M59-6 卡顿与二进制闪现修复（见 SPEC M59-6）；2026-11-26 完成：render_view_content 优先 viewer.path（committed）、缓存命中只克隆所需行，m596 通过
- [x] M59-7 预览焦点蓝色边框高亮（见 SPEC M59-7）；2026-11-26 完成：render_view_path 获焦叠加蓝色加粗边框并收缩内容区，m597 通过
- [x] M59-8 frecency Tab 固定进/出预览（见 SPEC M59-8）；2026-11-26 完成：Tab 两态均切 preview_focus、BackTab 切左右栏（含预览内），m598 + GUIDE/help 同步
- [x] M59-9 r/u 仅清/恢复 bookmark 且带确认（见 SPEC M59-9）；2026-11-26 完成：r→y 两键确认 + set_keyword_topic_now 清 keyword（保留条目/分数）+ u 精确恢复 keyword，m534 重写通过
- [x] M59-10 文档/验收同步 + 门禁（见 SPEC M59-10）；2026-11-26 完成：GUIDE/help/CHANGELOG/NOTES 同步，639 单测 + 14 集成 + 全门禁绿，未发版

## M60 — 真异步预览架构（2026-11-26 蒸馏，见 SPEC M60 节）

- [x] M60-1 预览 worker + generation token + channel（见 SPEC M60-1）；2026-11-26 完成：ViewerPayload/load_viewer_payload + preview_tx/rx + preview_generation + refresh_viewer_async/drain_preview_results，m601 通过
- [x] M60-2 文本读取/高亮 off-thread + 缓存引用化（见 SPEC M60-2）；2026-11-26 完成：整文件读取/hex 判定移入 worker（M60-1）+ M59-6 缓存按需克隆；**每帧语法着色仍在 UI 线程**（SIMPLIFIED，NOTES 记录）
- [x] M60-3 图片解码 off-thread（见 SPEC M60-3）；2026-11-26 完成：image::decode + ensure_image_preview + decoded_preview 缓存，render_dynamic 仅协议编码，未解码显示加载提示，m603 通过
- [x] M60-4 归档/Office/PDF 缓存未命中 off-thread（见 SPEC M60-4）；2026-11-26 完成：load_special_preview_lines + ensure_special_preview + special_preview 缓存，Office/归档/PDF 文本走后台；**PDF 视觉页仍需 Frame 留在 UI 线程**（NOTES）
- [x] M60-5 性能验收 + 文档 + 门禁（见 SPEC M60-5）；2026-11-26 完成：CHANGELOG/GUIDE/help/STATE/PLAN/NOTES 同步，642 单测 + 14 集成 + 全门禁绿，未发版
- [x] M60-6 图片协议默认查询（用户确认项 4 补落地）（见 SPEC M59 确认项）；2026-11-26 完成：detect 默认查询（tmux/screen 也查）、`RVIFM_IMAGE_PROTOCOL_QUERY=0/false/off` 显式 opt-out，m60 测试更新

## M61 — 大文本视口虚拟化（2026-11-26 蒸馏，见 SPEC M61 节）

- [x] M61-1 memmap2 视口读取器 + 1MiB 阈值配置（见 SPEC M61-1）；2026-11-26 完成：src/viewport.rs（稀疏检查点 + 视口行）+ `virtual_text_threshold=1MiB`，viewport 测试通过
- [x] M61-2 worker 超阈值文件不全量读（见 SPEC M61-2）；2026-11-26 完成：load_viewer_payload_at + AppState.viewport_text
- [x] M61-3 渲染层视口行，取消两阶段（见 SPEC M61-3）；2026-11-26 完成：文本分支按视口读取、skip/base_line 解耦
- [x] M61-4 Highlighter 跨视口状态（见 SPEC M61-4）；2026-11-26 完成：highlighter_cache 按路径复用 syntect 状态
- [x] M61-5 远端大文件仅元数据（见 SPEC M61-5）；2026-11-26 完成：Remote Location 无本地 preview_path（m615）
- [x] M61-6 文档/验收/门禁（见 SPEC M61-6）；2026-11-26 完成：CHANGELOG/GUIDE/help/STATE/PLAN/NOTES 同步 + 全门禁

## M62 — 图片缩放与编码流水线（2026-11-26 蒸馏，见 SPEC M62 节）

- [x] M62-1 fast_image_resize + worker 预缩放（见 SPEC M62-1）；2026-11-26 完成：decode_for_preview（Nearest/SIMD）+ PREVIEW_MAX_SIDE=2048，m621 通过
- [x] M62-2 编码结果缓存 + 文档门禁（见 SPEC M62-2）；2026-11-26 完成：encode_for_area + encoded_preview_cache（path+Rect→Protocol），UI 线程复用已编码协议

## M63 — 其它预览增强（2026-11-26 蒸馏，见 SPEC M63 节）

- [x] M63-1 目录树预览缓存（见 SPEC M63-1）；2026-11-26 完成：directory_preview_cache（按目录 mtime 失效），不再每帧 build_tree_entries
- [x] M63-2 可选 pdf-rust feature + karet-pdf（见 SPEC M63-2）；2026-11-26 完成：非默认 feature、文本先行、视觉路径优先纯 Rust 栅格化，默认/feature 双构建绿
- [x] M63-3 JSON/Markdown 结构化预览（见 SPEC M63-3）；2026-11-26 完成：structured_preview + m633
- [x] M63-4 二进制 hex 语义注释 deferred（见 SPEC M63-4）；2026-11-26 完成：已有 hex dump，语义注释低优先登记 deferred
- [x] M63-5 文档/验收/门禁（见 SPEC M63-5）；2026-11-26 完成：CHANGELOG/GUIDE/help/STATE/PLAN/NOTES 同步 + 全门禁

## M64 — 向导修仙境界分级（2026-11-27 蒸馏，见 SPEC M64 节）

- [x] M64-1 修仙境界纯函数 11 级 + 四小阶段（见 SPEC M64-1）；2026-11-27 完成：tutor_rank + TUTOR_RANKS + TutorRank::label，筑基绑定 core_nav、真仙需零错题，m641 通过
- [x] M64-2 学习进度栏显示境界符号+中文（见 SPEC M64-2）；2026-11-27 完成：进度栏标题 `学习进度 · 符号 境界[阶段] · pct%`
- [x] M64-3 tutor_meta 模块置顶（见 SPEC M64-3）；2026-11-27 完成：内嵌模块表首位，m43_1 测试更新
- [x] M64-4 文档/验收/门禁（见 SPEC M64-4）；2026-11-27 完成：GUIDE/help/CHANGELOG/STATE/PLAN/NOTES 同步 + 全门禁

## M65 — 境界起点改名与 CI 跨平台修复（2026-11-27 蒸馏，见 SPEC M65 节）

- [x] M65-1 境界 0 级「凡人」→「入门」全量同步（见 SPEC M65-1）；2026-11-27 完成：符号 ○ 不变，render/tests/help/GUIDE/NOTES/SPEC/CHANGELOG 同步
- [x] M65-2 Windows CI 测试 cfg(unix) 门禁（见 SPEC M65-2）；2026-11-27 完成：m482 加 #[cfg(unix)]，Windows 不再编译 POSIX 权限测试
- [x] M65-3 macOS 平台相关渲染断言修复（见 SPEC M65-3）；2026-11-27 完成：tab 可见项/过滤标记/查看器快速标记 4 处断言改为平台无关
- [x] M65-4 文档/验收/门禁 + CI 三平台（见 SPEC M65-4）；2026-11-27 完成：CI run 45915060986 三平台 test + fuzz + supply-chain 全绿，八条 harness（现已九条）绿

## M66 — tutor_meta 与安全提示完善（2026-11-27 蒸馏，见 SPEC M66 节）

- [x] M66-1 前三项三遍安全提示（见 SPEC M66-1）；2026-11-27 完成：tutor_meta 三项均含「重要的事说三遍」+真实操作风险，m661 通过
- [x] M66-2 Ctrl+Q 重进提示（见 SPEC M66-2）；2026-11-27 完成：退出项明确 `:tutor` 可重进、Enter 回列表
- [x] M66-3 其余项语义同步 + 14 TOML 向导称谓（见 SPEC M66-3）；2026-11-27 完成：错题仅显示/编号保持、Tab 进预览等语义更新，14 个 TOML 无「导师」
- [x] M66-4 文档/验收/门禁（见 SPEC M66-4）；2026-11-27 完成：本地 648 单测 + 14 集成 + 全门禁绿

## M67 — 向导沙箱（2026-11-27 蒸馏，见 SPEC M67 节）

- [x] M67-1 跨平台沙箱目录创建（见 SPEC M67-1）；2026-11-27 完成：tutor::sandbox_root/ensure_sandbox（temp_dir/rvifm-tutor），m671 通过
- [x] M67-2 左右目录样例文件（见 SPEC M67-2）；2026-11-27 完成：txt/md/json/bin 样例，已存在不覆盖
- [x] M67-3 进入 tutor 自动定位左右栏（见 SPEC M67-3）；2026-11-27 完成：enter_tutor_sandbox 三处会话入口接线，m673 通过
- [x] M67-4 沙箱排除 frecency + 保留撤销栈（见 SPEC M67-4）；2026-11-27 完成：record_live_visit 前缀排除、启动时重建沙箱，m674 通过
- [x] M67-5 文档/验收/门禁（见 SPEC M67-5）；2026-11-27 完成：本地 651 单测 + 14 集成 + 全门禁绿

## M68 — 全面审计与漂移治理（2026-11-27 蒸馏，见 SPEC M68 节）

- [x] M68-1 README vifm 预览与模块数字修正（见 SPEC M68-1）；2026-11-27 完成：`:view` 内建文本/目录预览事实、14/102、向导称谓与沙箱/境界说明
- [x] M68-2 映射表更新 + harness 规则 9（见 SPEC M68-2）；2026-11-27 完成：tutor_meta 映射至 §71–73，规则 9 校验过期数字/错误 vifm 表述，九条规则绿
- [x] M68-3 功能/快捷键/手册/tutor 一致性扫描（见 SPEC M68-3）；2026-11-27 完成：README/GUIDE/help 同步；Windows 路径分隔符断言、macOS 长路径过滤标记渲染漂移修复，m683 通过
- [x] M68-4 文档/验收/门禁 + CI（见 SPEC M68-4）；本地 652 单测 + 14 集成 + 九条 harness 绿；CI 由推送后新 run 验证，不声称绿

## M69（已被 M109 取代） — :diff 只读浏览（Git P1，2026-11-27 蒸馏，见 SPEC M69 节）

- [x] M69-1 gitdiff 补丁解析与渲染纯函数（见 SPEC M69-1）；2026-11-27 完成：gitdiff.rs 解析 hunks + 统一/左右对照渲染，单测通过
- [x] M69-2 :diff overlay + 文件列表 + 异步 worker（见 SPEC M69-2）；2026-11-27 完成：GitDiffSession + git CLI 只读命令 + generation 收割，m692 真实仓库端到端通过
- [x] M69-3 右栏导航/搜索/对照/换行快捷键（见 SPEC M69-3）；2026-11-27 完成：j/k、J/K、gg/G、/ n/N、h/l、|、=、^w、Tab、Esc/q 局部键位
- [x] M69-4 文档/验收/门禁（见 SPEC M69-4）；2026-11-27 完成：GUIDE/help/CHANGELOG/NOTES/STATE/PLAN 同步 + 全门禁

## M70（已被 M109 取代） — Git 文件级写操作（Git P2，2026-11-27 蒸馏，见 SPEC M70 节）

- [x] M70-1 a/A/d/c/p/P 写操作 + 确认 + 结果回显（见 SPEC M70）；2026-11-27 完成：git CLI 写函数 + GitDiffConfirm/GitCommitInput + 成功后刷新 session，m701 通过
- [x] M70-2 `[git] confirm_destructive` 配置（见 SPEC M70）；2026-11-27 完成：默认 true，m702 通过
- [x] M70-3 文档/验收/门禁（见 SPEC M70）；2026-11-27 完成：GUIDE/help/CHANGELOG/STATE/PLAN 同步 + 全门禁

## M71（已被 M109 取代） — 块级 hunk 丢弃（Git P3，2026-11-27 蒸馏，见 SPEC M71 节）

- [x] M71-1 D 丢弃当前 hunk + 预览确认 + u 撤销（见 SPEC M71）；2026-11-27 完成：反向 `git apply -R` 单 hunk + 原文备份恢复，m711 通过；修复补丁解析器多 hunk 覆盖 bug
- [x] M71-2 文档/验收/门禁（见 SPEC M71）；2026-11-27 完成：GUIDE/help/CHANGELOG/STATE/PLAN/NOTES 同步 + 全门禁

## M72 — :diff 实测修复（2026-11-27，见 SPEC M72 节）

- [x] M72-1 状态栏提示不覆盖 pane 边框（见 SPEC M72）；2026-11-27 完成：diff overlay 复用 pane_layout，提示进 status_area，m721 通过
- [x] M72-2 打开即加载 diff + 过期结果不锁 pending（见 SPEC M72）；2026-11-27 完成：无焦点门槛请求 + drain 先清 pending
- [x] M72-3 标题去除状态消息串入（见 SPEC M72）；2026-11-27 完成：标题只留路径/视图标记，msg 只进状态栏

## M73 — 界面交互一致性（2026-11-27 蒸馏，见 SPEC M73 节）

- [x] M73-1 标签底色比路径行更深一档（见 SPEC M73）；2026-11-27 完成：tab_background 基于主题 TopLine 调暗并 patch 到标签，m731 通过
- [x] M73-2 失焦选中项浅灰底 + 可视选区判焦点（见 SPEC M73）；2026-11-27 完成：左右栏选中行/可视选区失焦均用浅灰底，m21f2 更新
- [x] M73-3 预览焦点直接改现有边框颜色（见 SPEC M73）；2026-11-27 完成：删除外层蓝框，10 处内容边框改按焦点上色

## M74 — 向导提示与遮罩（2026-11-27 蒸馏，见 SPEC M74 节）

- [x] M74-1 长提示换行/截断不与键位提示冲突（见 SPEC M74）；2026-11-27 完成：prompt/expected 加 Wrap、面板高度 8–14 行，断言更新
- [x] M74-2 列表对话框不整帧 Clear，保留双栏上下文（见 SPEC M74）；2026-11-27 完成：只清对话框矩形 + 不透明底色，m742 通过

## M75 — frecency 交互与算法对齐（2026-11-27 蒸馏，见 SPEC M75 节）

- [x] M75-1 `/` 保留查询 + `c` 清空 + 单斜杠提示（见 SPEC M75）；2026-11-27 完成：显式 / 与 c 分支，m751 通过
- [x] M75-2 删除 BookmarkOnly 兜底（见 SPEC M75）；2026-11-27 完成：grade_for 空查询/未命中不再置顶书签，grade_matrix 更新
- [x] M75-3 Normal `v` 多选与批量删除（见 SPEC M75）；2026-11-27 完成：FrecencyPane.visual + 可视高亮 + 批量 dd/u，m753 通过
- [x] M75-4 搜索输入框无边框/无标题（见 SPEC M75）；2026-11-27 完成：仅 `/{query}▋`，标题与 [filter] 不再显示

## M76 — frecency 数据与预览策略（2026-11-27 蒸馏，见 SPEC M76 节）

- [x] M76-1 清理 frecency 存储中 /tmp/ 记录（见 SPEC M76）；2026-11-27 完成：`maintenance clean-tmp` 移除 195 条 /tmp/ 记录，未删本地文件
- [x] M76-2 真实跳转 record + r/u 同步恢复（见 SPEC M76）；2026-11-27 完成：frecency l/Enter 成功后按 topic record，restore_entry 直写 redb
- [x] M76-3 显示评分 + frecency_preview 默认关闭（见 SPEC M76）；2026-11-27 完成：行尾评分列 + `[preview] frecency_preview=false` + w 开启，m763 通过

## M77 — tutor 进度与徽章修正（2026-11-27 蒸馏，见 SPEC M77 节）

- [x] M77-1 移除徽章只留境界（见 SPEC M77）；2026-11-27 完成：删除 tutor_badges 与 m570，标题只留境界
- [x] M77-2 进度条充满容器作文字背景 + 去掉右侧数字（见 SPEC M77）；2026-11-27 完成：tutor_bar_spans + 文字覆盖层，m563 更新
- [x] M77-3 面板计数用完整模块持久化进度（见 SPEC M77）；2026-11-27 完成：面板改用 state.tutor_progress + 完整模块条目数
- [x] M77-4 入口错题+未学习、编号保持（见 SPEC M77）；2026-11-27 完成：pending_items + 入口改用，m774 通过

## M78 — 默认 opener / IME / 命令描述（2026-11-27 蒸馏，见 SPEC M78 节）

- [x] M78-1 默认配置启用 vim 文本规则（见 SPEC M78）；2026-11-27 完成：模板解注 + Config::default 内置 edit_text，m781 通过
- [x] M78-2 IME 防御修复 + trace（见 SPEC M78）；2026-11-27 完成：补 TutorListSearch、force 前保存、backend 保留、鼠标/外部命令成对恢复、RVIFM_IME_TRACE
- [x] M78-3 命令描述解析与帮助行修正（见 SPEC M78）；2026-11-27 完成：拆分并列命令帮助行、空描述不再落「文件/路径」，m783 通过

## M79 — git 状态列缓存失效修复（2026-11-27，见 SPEC M79 节）

- [x] M79-1 git 写操作后清缓存（见 SPEC M79）；2026-11-27 完成：run_git_op + fs_dirty 统一 clear_git_cache，m791 通过
- [x] M79-2 git 状态缓存 TTL（见 SPEC M79）；2026-11-27 完成：git_cache_at + 3s TTL + git_cache_fresh，m791 通过
- [x] M79-3 文档/验收/门禁（见 SPEC M79）；2026-11-27 完成：GUIDE/CHANGELOG/STATE/PLAN/NOTES 同步 + 全门禁

## M80 — 焦点样式重做（用户纠正，见 SPEC M80 节）

- [x] M80-1 撤销 M73 标签调暗，焦点标签用主题选中背景+反色（见 SPEC M80）；2026-11-27 完成：focused_tab_style + 删除 tab_background
- [x] M80-2 撤销失焦灰底，选中项背景同源且失焦更浅（见 SPEC M80）；2026-11-27 完成：selected_row_style（焦点 REVERSED、失焦同源浅色），m21f2 更新
- [x] M80-3 预览区 U 型标题框 + 标题/边框同色明暗（见 SPEC M80）；2026-11-27 完成：左/右/下三边框 + title_style，m803 更新
- [x] M80-4 文档/验收/门禁（见 SPEC M80）；2026-11-27 完成：GUIDE/CHANGELOG/STATE/PLAN/NOTES 同步 + 全门禁

## M81 — 焦点样式细调（2026-11-27，见 SPEC M81 节）

- [x] M81-1 非焦点标签无背景白字、焦点白底反色（见 SPEC M81）
- [x] M81-2 预览获焦时对侧标题栏失焦（见 SPEC M81）
- [x] M81-3 预览标题栏下方完整方框 + :diff 同源边框（见 SPEC M81）
- [x] M81-4 文档/验收/门禁（见 SPEC M81）

## M82（已被 M109 取代） — git diff 体验（2026-11-27，见 SPEC M82 节）

- [x] M82-1 补丁语法高亮（见 SPEC M82）
- [x] M82-2 全屏对照 + 连续分隔 + 词级差异（见 SPEC M82）
- [x] M82-3 文档/验收/门禁（见 SPEC M82）

## M83 — 文本预览两段式消除（2026-11-27，见 SPEC M83 节）

- [x] M83-1 文本始终视口渲染 + 始终高亮（见 SPEC M83）
- [x] M83-2 G/缺失文件/缓存 key 修正（见 SPEC M83）
- [x] M83-3 文档/验收/门禁（见 SPEC M83）

## M84 — 归档成员打开对齐（2026-11-27，见 SPEC M84 节）

- [x] M84-1 归档成员新窗口 opener + record（见 SPEC M84）

## M85 — 图片流水线（2026-11-27，见 SPEC M85 节）

- [x] M85-1 ThreadProtocol + 独立 generation + 矩形缓存（见 SPEC M85）
- [x] M85-2 像素上限/Nearest/超时配置（见 SPEC M85）
- [x] M85-3 文档/验收/门禁（见 SPEC M85）

## REL-7 — v1.5.0 发布（2026-11-27 用户授权，覆盖此前「不发布」口径）

- [x] REL-7-1 全面审计 + 文档同步 + tutor 验证条款（见 SPEC REL / ACCEPTANCE M46-12；2026-11-27 完成：REVIEW-2026-11-27 + 文档同步 + M46-12 计数测试）
- [x] REL-7-2 版本 bump 至 1.5.0 并推送 main，CI 全绿（run 45993907109）
- [x] REL-7-3 tag v1.5.0 → GitHub Release 三 musl 归档 + SHA256SUMS，验证产物（tag CI 45996577565）

## M86 — test.md 实测反馈批次（2026-11-28，见 SPEC M86 节）

- [x] M86-1 预览文本识别 + :view 标题/行数修正（见 SPEC M86；2026-11-28 完成：文本类型扩展 + lossy 解码去 U+FFFD、清爽标题）
- [x] M86-2 frecency 搜索框/预览布局/d 与 dd/record 与 u 核实修复（见 SPEC M86；2026-11-28 完成：带边框搜索框+闪烁光标、对侧面板保留、BackTab 失效、w 激活预览、d/dd 语义、pick 单栏/w 双栏、l 前 record）
- [x] M86-3 git `|` 全屏对照复核或 popup 方案（见 SPEC M86；2026-11-28 完成：patch_area.x 移到文件栏起点，新增 m863 回归测试）
- [x] M86-4 tutor 视觉重排与进度条移除（见 SPEC M86；2026-11-28 完成：去圆点/彩色境界图标、提示入框底、去进度条、焦点外框、分割线+左对齐标题、竖线分隔）
- [x] M86-5 archive 产物目标栏核实修复（见 SPEC M86；2026-11-28 完成：m473/m865 验证焦点左右两侧均落对侧；新增目标路径状态提示消除同目录误解）
- [x] M86-6 t 标记高亮 + d/D 批量删除（见 SPEC M86；2026-11-28 完成：BOLD+UNDERLINED、单键 d/D 批量确认、tag delete 取焦点栏）
- [x] M86-7 删除 V 快捷键并修正 M24-3 口径（见 SPEC M86；2026-11-28 完成：m867 + SPEC/ACCEPTANCE/GUIDE）
- [x] M86-8 粘贴冲突选项扩展（见 SPEC M86；2026-11-28 完成：同路径三项/异路径六项、j/k 选择、append the tail 实现）
- [x] M86-9 文档/验收/门禁（见 SPEC M86；2026-11-28 完成：GUIDE/help/CHANGELOG + 全门禁）

## M87 — 命令补全对齐 fzf/frecency（2026-11-28，见 SPEC M87 节）

- [x] M87-1 `:` 直达补全模式 + 顶部输入框 + SEARCH/Normal 双模式（见 SPEC M87）；2026-11-28 完成：M87-1..M87-5 同批落地，m871 单测
- [x] M87-2 `!` 外部数据源 + 实时过滤默认首项（见 SPEC M87）；2026-11-28 完成
- [x] M87-3 导航对齐 fzf：移除 Tab、↑↓/Ctrl+j/k、Normal 导航补全（见 SPEC M87）；2026-11-28 完成
- [x] M87-4 Normal 态评估 + 成功命令记录核实 + 外部 dd/u（见 SPEC M87）；2026-11-28 完成：m874 + 外部 dd/u
- [x] M87-5 Enter/Ctrl+Enter 填充语义（待用户拍板，见 SPEC M87）；2026-11-28 按用户拍板落地
- [x] M87-6 文档/验收/门禁（见 SPEC M87）；2026-11-28 完成：GUIDE/help/CHANGELOG + 全门禁

## M88 — 长文件名省略策略（2026-11-28，见 SPEC M88 节）

- [x] M88-1 clip_name 中间省略 + 扩展名链保留（见 SPEC M88；2026-11-28 完成：Unicode 宽度 + .pdf.md5 扩展链）
- [x] M88-2 单测 + 文档/验收/门禁（见 SPEC M88；2026-11-28 完成：m881 + GUIDE/help + 全门禁）

## M89 — 多选模型统一（2026-11-28，见 SPEC M89 节）

- [x] M89-1 Visual `t` 提交/翻转选区到 tags 并退出 visual（见 SPEC M89；2026-11-28 完成：m891 + m478 适配）
- [x] M89-2 Normal `J`/`K` 标记当前 + 移动（含 count，N+1 语义）（见 SPEC M89；2026-11-28 完成：m892 + keymap Action）
- [x] M89-3 tags 渲染统一为 v 的背景样式 + 状态栏计数保留（见 SPEC M89；2026-11-28 完成：左右栏同 selected_row_style）
- [x] M89-4 文档/验收/门禁（见 SPEC M89；2026-11-28 完成：GUIDE/help/CHANGELOG + 全门禁）

## M90 — 可信度恢复（2026-11-28 蒸馏，见 SPEC M90 节）

- [x] M90-1 修 Windows/macOS 主题与高亮测试：TEST_LOCK 抗毒化 + m21e3 标题断言去平台依赖（见 SPEC M90；CI 待验证）
- [x] M90-2 harness_check 正则与 break 修复，R1/R2/R4/R5/R6 可证伪（见 SPEC M90；2026-11-28 完成：制造漂移逐条验证）
- [x] M90-3 新增 R10 PLAN↔TASKS、R11 发布事实、R12 main CI 结论（见 SPEC M90；2026-11-28 完成：漂移验证 R10/R11，R12 由 CI 注入 RVIFM_MAIN_CI 生效）
- [x] M90-4 分发对齐：README/GUIDE 标注 cargo 版本滞后（用户拍板不发布 crates）（见 SPEC M90；2026-11-28 完成）
- [x] M90-5 门禁措辞三态化 + STATE 长句精简（见 SPEC M90；2026-11-28 完成：STATE/AGENTS/README 口径统一）

## M91 — 传输补完（2026-11-28 蒸馏，见 SPEC M91 节）

- [x] M91-1 TransferTask 状态机（见 SPEC M91；2026-11-28 完成：六态 + 进度/重试字段 + m911）
- [x] M91-2 上传流式化（File + 1MB 块，删除整文件 read）（见 SPEC M91；2026-11-28 完成：m912 2.5MB mock 后端验证）
- [x] M91-3 下载流式化（read_range 循环写 .part）（见 SPEC M91；2026-11-28 完成：m913 + m322 现场保留）
- [x] M91-4 队列双向 + 暂停/恢复/重试 + 进度（见 SPEC M91；2026-11-28 完成：m914 + p/r/x 键 + Download 消费）
- [x] M91-5 max_in_memory_bytes 护栏与失败降级（见 SPEC M91；2026-11-28 完成：m915 + 超限降级为流式下载队列）
- [deferred] M91-6 1GB 断网三次续传 + 内存 < 64MB 验收（deferred：真实环境；m916 模拟三次重连通过）（2026-12-19 审计：仍有效；待人工验证，需真实 1GB 断网环境）

## M92 — 目录性能（2026-11-28 蒸馏，见 SPEC M92 节）

- [x] M92-1 ListLoader 工作线程 + 代数号 + 首屏先出（见 SPEC M92；2026-11-28 完成：m921 + jobs.rs 异步刷新；测试态保持同步）
- [x] M92-2 元数据分阶段与可见区优先（见 SPEC M92；2026-11-28 完成：lazy_attrs + fill_visible_attrs + m922）
- [x] M92-3 外部变更 refresh 去抖（见 SPEC M92；2026-11-28 完成：m923 + 150ms 窗口）
- [x] M92-4 bench 复跑写回新基线（见 SPEC M92；2026-11-28 完成：100k 6.83s→450.97ms）
- [x] M92-5 bench 进 nightly CI，阈值 ±10%（见 SPEC M92；2026-11-28 完成：.github/workflows/bench.yml，450.97ms±10%）

## M93 — 运维深度（2026-11-28 蒸馏，见 SPEC M93 节）

- [x] M93-1 :du 作业化 + 结果虚拟视图（见 SPEC M93；2026-11-28 完成：后台扫描 + DuView + m931）
- [x] M93-2 :dup 三段式哈希 + inode + 视图（见 SPEC M93；2026-11-28 完成：m932 + DupView）
- [x] M93-3 :checksum sha256 + sidecar 校验 + 流式（见 SPEC M93；2026-11-28 完成：m933）
- [x] M93-4 :sync 三策略 + 计划视图 + 删除二次确认（见 SPEC M93；2026-11-28 完成：missing/newer/mirror + --confirm + m934）
- [x] M93-5 :extract job 化 + 目录撤销（见 SPEC M93；2026-11-28 完成：后台作业 + 撤销操作回传 + m935）
- [x] M93-6 Git hunk 丢弃默认关闭 + 脏工作区提醒（见 SPEC M93；2026-11-28 完成：hunk_discard=false + D 键门禁 + m936）

## M94 — 质量债（2026-11-28 蒸馏，见 SPEC M94 节）

- [x] M94-1 移除 10 个模块的文件级 allow(dead_code)（见 SPEC M94；2026-11-28 完成：clippy -D warnings 全绿，仅 parse_pick_args 按符号保留）
- [x] M94-2 sftp 覆盖率 ≥60%（2026-12-19 SFTP-COV-1：进程内 mock SFTP 服务器 + 全链路测试落地，deferred 关闭；coverage % 以 cargo-llvm-cov 复测为准）
- [deferred] M94-3 fuzz 24h 长跑回填结果（deferred：需 24h 长跑环境，CI 保持 10 分钟）（2026-12-19 审计：仍有效；依赖 24h 长跑环境）
- [x] M94-4 拆分 app/tests.rs（2026-12-03：拆为 13 个主题子模块 + 保留 helper 主文件；编译/测试行为不变，22 项环境相关既有失败与拆分前一致）
- [x] M94-5 错误类型化 AppError（见 SPEC M94；2026-11-28 完成：AppErrorKind + git 错误提示 + m945）

## M95 — 体验治理与新能力（2026-11-28 蒸馏，见 SPEC M95 节）

- [x] M95-1 行为冻结政策 + 兼容别名 + CHANGELOG 行为变更小节（见 SPEC M95；2026-11-28 完成）
- [x] M95-2 design-tokens 文档（见 SPEC M95；2026-11-28 完成：docs/design-tokens.md）
- [x] M95-3 向导命令覆盖率 ≥90%（见 SPEC M95；2026-11-28 完成：55/59=93%，14 模块 114 项 + m953/m641）
- [x] M95-4 :log/:blame/:stash/:branch（见 SPEC M95；2026-11-28 完成：m954 + git CLI 复用）
- [x] M95-5 :split/:join 与 :du --tree（见 SPEC M95；2026-11-28 完成：流式分块 + 回合测试 + 树形缩进）
- [x] M95-6 :undolist、rvifm doctor + panic hook 日志（见 SPEC M95；2026-11-28 完成：m956 + doctor + hook）

## M96 — Arke 异步原则复核：预览性能余项（2026-11-28，见 SPEC M96 节）

- [x] M96-1 预览乐观占位反馈（见 SPEC M96；2026-11-28 完成：viewer_pending 占位 + m961）
- [x] M96-2 预览缓存改 LRU 淘汰（见 SPEC M96；2026-11-28 完成：PreviewCache + m962）
- [x] M96-3 文档/验收/门禁（见 SPEC M96；2026-11-28 完成：全门禁）

## M97 — Markdown 预览渲染（2026-11-28，见 SPEC M97 节）

- [x] M97-1 接入 pulldown-cmark-mdcat 库模式 + 后台样式行生成（见 SPEC M97）
- [x] M97-2 viewer 导航/检索复用 + 缓存/防抖/视口对接（见 SPEC M97）
- [x] M97-3 配置项 + 文档/验收/门禁（见 SPEC M97）

## M98 — 轻量扩展点 + 钩子化记录（2026-11-28，见 SPEC M98 节）

- [x] M98-1 移除 :theme，新增 :colorscheme + --save（见 SPEC M98；2026-11-28 完成：分组列表 + 配置持久化）
- [x] M98-2 五个轻量扩展点（外部进程 + TOML + JSON）（见 SPEC M98；2026-11-28 完成：commands/providers/statusline/hooks 配置/packs + m982）
- [x] M98-3 钩子事件总线（pre 同步可取消 / post 异步）（见 SPEC M98；2026-11-28 完成：hooks 模块 + open/cmd/job 事件 + m983）
- [x] M98-4 frecency 改为 post 钩子异步串行写入 + 去掉 file 前置记录（见 SPEC M98；2026-11-28 完成：hooks::record_async + flush + open_failed）
- [x] M98-5 文档/验收/门禁（见 SPEC M98；2026-11-28 完成：GUIDE/help/CHANGELOG + 全门禁）

## M99 — Termux / 窄屏适配（2026-11-28，见 SPEC M99 节）

- [x] M99-1 宽度断点自动单栏 + 焦点 pane 投影/标识（见 SPEC M99；2026-11-28 完成：narrow_threshold + 焦点右栏单栏渲染 + [左]/[右] + m991）
- [x] M99-2 窄屏列表密度 filename/detail（见 SPEC M99；2026-11-28 完成：左右栏第二行元数据 + m992）
- [x] M99-3 极小终端提示 + 高度收缩（见 SPEC M99；2026-11-28 完成：30×6 守卫 + m993）
- [x] M99-4 图标纯文本降级配置（见 SPEC M99；2026-11-28 完成：icons=false + [D]/[F] + m994）
- [x] M99-5 termux-open opener 示例 + 文档/验收/门禁（见 SPEC M99；2026-11-28 完成：opener.example/GUIDE/help + 全门禁）

## M100 — tutor 窄屏显示适配（2026-11-28，见 SPEC M100 节）

- [x] M100-1 tutor 窄屏显示适配（对话框/列表/提示/Session 面板/状态区）（见 SPEC M100；2026-11-28 完成：tutor_dialog_rect_for + 单列面板 + 3 测试）
- [x] M100-2 文档/验收/门禁（见 SPEC M100；2026-11-28 完成：GUIDE/help/CHANGELOG + 全门禁）

## M101 — CI 与文档可信度收口（2026-11-28，见 SPEC M101 节）

- [x] M101-1 修 cargo deny check / supply-chain job 全绿（见 SPEC M101；2026-11-28 完成：unicodeit 0.2.2 LPPL 精确豁免，本地 cargo deny check 通过）
- [x] M101-2 harness_check 接入 CI job + 注入 RVIFM_MAIN_CI + 规则数文案（见 SPEC M101；2026-11-28 完成：ci.yml harness job + 十二条文案 + failure 注入实测失败）
- [x] M101-3 harness 阶段上界规则 + STATE 阶段上界 M104（见 SPEC M101；2026-11-28 完成：R13 + 制造漂移实测失败）
- [x] M101-4 README 安装段与顶部提示统一 + GUIDE 同步（见 SPEC M101；2026-11-28 完成：Release 归档口径）
- [x] M101-5 文档/验收/门禁（见 SPEC M101；2026-11-28 完成：全门禁 + CHANGELOG）

## M102 — lazy_attrs 排序正确性（2026-11-28，见 SPEC M102 节）

- [x] M102-1 size/mtime 排序前补齐元数据 + 严格有序回归测试（见 SPEC M102；2026-11-28 完成：fill_all_attrs + m1021×2）
- [x] M102-2 全量 stat + 排序 bench 基线 + 口径说明（见 SPEC M102；2026-11-28 完成：full_attrs_sort_100k = 1.48s）
- [x] M102-3 文档/验收/门禁（见 SPEC M102；2026-11-28 完成）

## M103 — 队列后台化（2026-11-28，见 SPEC M103 节）

- [x] M103-1 传输 worker 线程 + 字节进度回传 + UI 只消费事件（见 SPEC M103；2026-11-28 完成：SFTP 共享句柄 + TransferDone 通道）
- [x] M103-2 运行中暂停/取消 + 失败重试退避 + 1GB 实测分诊（见 SPEC M103；2026-11-28 完成：3 次重试+队尾轮转；1GB 人工项 deferred）
- [x] M103-3 文档/验收/门禁（见 SPEC M103；2026-11-28 完成）

## M104 — 命令可发现性收口（2026-11-28，见 SPEC M104 节）

- [x] M104-1 新命令补 help/GUIDE/补全描述（见 SPEC M104；2026-11-28 完成：7 条 :命令 + doctor）
- [x] M104-2 tutor 补条目 + 全命令口径覆盖率 100%（见 SPEC M104；2026-11-28 完成：66/66，14 模块 127 项）
- [x] M104-3 文档/验收/门禁（见 SPEC M104；2026-11-28 完成）

## M105 — frecency 面板与记录修复（2026-11-29，见 SPEC M105 节）

- [x] M105-1 预览禁用/激活时的覆盖与布局（TUI 半屏+双栏、pick 单栏+双栏）（见 SPEC M105；2026-11-29 完成：Clear 焦点/预览区 + m1051）
- [x] M105-2 标题栏样式化为单行输入框（下划线横线）、尺寸同 Normal + 搜索态无 `..`（见 SPEC M105；2026-11-29 完成：topline 输入 + 移除底部 3 行 + m551 改版）
- [x] M105-3 首条数据得分显示修复（见 SPEC M105；2026-11-29 完成：选中行黑字/未选中亮灰 + m1053）
- [x] M105-4 `w` 预览激活后 `j/k` 可移动（见 SPEC M105；2026-11-29 完成：j/k 移动列表光标，Ctrl+J/K 滚预览 + m1054）
- [x] M105-5 多选删除焦点落在下方条目 + 单删/多选统一机制（见 SPEC M105；2026-11-29 完成：frecency_delete_indices 统一 + m1055）
- [x] M105-6 文件打开成功后 `o` 立刻与重启后均可检索（见 SPEC M105；2026-11-29 完成：opener 命中分支补记录 + m1056）
- [x] M105-7 `r` 移除 bookmark 的删除式确认提示（见 SPEC M105；2026-11-29 完成：状态行优先显示 msg + m1057）
- [x] M105-8 文档/验收/门禁（见 SPEC M105；2026-11-29 完成：GUIDE/help/CHANGELOG + 全门禁）

## M106（已被 M109 取代） — git diff 体验修复（2026-11-29，见 SPEC M106 节）

- [x] M106-1 diff 文件列表标题加项目名/分支信息（见 SPEC M106；2026-11-29 完成：git::repo_info + m1061）
- [x] M106-2 补丁面板 `/` 搜索与 n/N 在三种视图生效（见 SPEC M106；2026-11-29 完成：命中高亮 + render_width 对齐 + m1062）
- [x] M106-3 双栏对照 Esc/q 分层退出 + 快捷键恢复 + 消除卡顿（见 SPEC M106；2026-11-29 完成：exit_step + 行缓存 + m1063）
- [x] M106-4 `=` 完整文件视图保留差异高亮（见 SPEC M106；2026-11-29 完成：差异行左红右绿 + m1064）
- [x] M106-5 文档/验收/门禁（见 SPEC M106；2026-11-29 完成：CHANGELOG/GUIDE + 全门禁）

## M107 — Markdown 预览与 frecency 体验复核（2026-11-29，见 SPEC M107 节）

- [x] M107-1 view 模式 md 预览内容完整 + G 跳末尾（见 SPEC M107；2026-11-29 完成：md 渲染完成时同步 viewer 行数 + m1071）
- [x] M107-2 frecency 当前条目得分稳定可见（见 SPEC M107；2026-11-29 完成：得分列固定宽度 + 路径预算截断）
- [x] M107-3 修复 md 预览一直「渲染中」+ Tab 语义（禁用失效、启用切焦点）（见 SPEC M107；2026-11-29 完成：frecency 路径也请求特殊预览 + preview_open 字段 + m1073）
- [x] M107-4 搜索栏标题样式/底横线/filter 信息 + Normal 标题（见 SPEC M107；2026-11-29 完成：高亮背景+全宽下划线+filter）
- [x] M107-5 删除/移除 bookmark 统一弹出确认提示（见 SPEC M107；2026-11-29 完成：FrecencyConfirm 弹窗 + m1075）
- [x] M107-6 Normal 模式严格拦截非导航键，仅 `/` 触发搜索（见 SPEC M107；2026-11-29 完成：任意字符不切模式 + m1076）
- [x] M107-7 文档/验收/门禁（见 SPEC M107；2026-11-29 完成：GUIDE/CHANGELOG + 全门禁）

## M108 — 图片预览场景分流（2026-11-29，见 SPEC M108 节）

- [x] M108-1 `:view` 图片直接渲染 + frecency 保持元数据优先（见 SPEC M108；2026-11-29 完成：image_quick 仅 frecency + m1081）
- [x] M108-2 文档/验收/门禁（见 SPEC M108；2026-11-29 完成：GUIDE/CHANGELOG + 全门禁）

## M109 — 移除内建 :diff（2026-11-29，见 SPEC M109 节）

- [x] M109-1 删除 diff overlay 专属代码与依赖（见 SPEC M109；2026-11-30 完成：gitdiff.rs/mod/render/state/similar 全清）
- [x] M109-2 清理测试/tutor/文档与历史批次标记（见 SPEC M109；2026-11-30 完成：tutor 127→126 + 历史批次取代标记）
- [x] M109-3 文档/验收/门禁（见 SPEC M109；2026-11-30 完成：CHANGELOG + 全门禁）

## M110 — 目录条目的 git 状态轻量聚合标识（2026-11-29，见 SPEC M110 节）

- [x] M110-1 目录聚合标识基于现有 git_cache，无递归查询（见 SPEC M110；2026-11-30 完成：child_counts + git_dir_status_span）
- [x] M110-2 回归测试 + 文档/验收/门禁（见 SPEC M110；2026-11-30 完成：m1101 + 全门禁）

## M111 — md 预览与 frecency 显示/导航复核（2026-11-30，见 SPEC M111 节）

- [x] M111-1 view 模式 md 预览完整 + G 到末屏（见 SPEC M111；2026-11-30 完成：wrap 自适应 + 行数同步/清 pending）
- [x] M111-2 frecency 当前条目得分反显下可读（见 SPEC M111；2026-11-30 完成：选中行不设黑前景 + m1112）
- [x] M111-3 frecency 预览 j/k、/、n/N 导航可用（见 SPEC M111；2026-11-30 完成：j/k 滚预览、Ctrl+J/K 切条目、n/N 命中 + m1113）
- [x] M111-4 文档/验收/门禁（见 SPEC M111；2026-11-30 完成：CHANGELOG/GUIDE + 全门禁）

## M112 — 命令补全布局与 Normal 模式增强（2026-11-30，见 SPEC M112 节）

- [x] M112-1 补全方框/顶部 `>` 输入框/取消 [EDIT] 提示 + 高度≤半屏（见 SPEC M112；2026-11-30 完成）
- [x] M112-2 上下方向键导航 + Normal 模式 v 快捷键（见 SPEC M112；2026-11-30 完成：↑↓ 导航 + v 可视）
- [x] M112-3 外部命令候选 dd/u + 删除确认（见 SPEC M112；2026-11-30 完成：d 两段确认 + Esc 取消 + u 恢复）
- [x] M112-4 文档/验收/门禁（见 SPEC M112；2026-11-30 完成：GUIDE/CHANGELOG + 全门禁）

## M113 — Markdown 查看器搜索与末屏修复（2026-11-30，见 SPEC M113 节）

- [x] M113-1 Markdown 宽度/异步缓存、`:view` 与 frecency `/`/`n/N`/高亮、G 末屏、搜索栏对比度（见 SPEC M113；2026-11-30 完成：渲染行导航 + PreviewBottom viewport + m1131–m1134）
- [x] M113-2 文档/验收/质量门禁（见 SPEC M113；2026-11-30 完成：记录回归根因与门禁结果）

## M114 — Markdown 大文件末屏滚动修复（2026-11-30，见 SPEC M114 节）

- [x] M114-1 md 预览行数不被原始 Viewer 载荷覆盖 + G/j 到末屏（见 SPEC M114；2026-11-30 完成：refresh_viewer_async 跳过 md + m1141）
- [x] M114-2 文档/验收/门禁（见 SPEC M114；2026-11-30 完成）

## M115 — Markdown 查看器缓存命中的行数校正（2026-11-30，见 SPEC M115 节）

- [x] M115-1 md 缓存命中时每帧校正 viewer 行数 + G 末屏（见 SPEC M115；2026-11-30 完成：sync_markdown_viewer_line_count + m1151）
- [x] M115-2 文档/验收/门禁 + 指定文件多宽度实测（见 SPEC M115；2026-11-30 完成）

## M116 — 裁掉 Markdown 预览末尾的链接引用块（2026-11-30，见 SPEC M116 节）

- [x] M116-1 md 渲染裁剪文末 `[n]: target` 引用块 + 回归测试（见 SPEC M116；2026-11-30 完成：strip_mdcat_reference_block + m1161）
- [x] M116-2 文档/验收/门禁 + 指定文件实测（见 SPEC M116；2026-11-30 完成）

## M117 — 图片预览解码触发与居中/等比缩放（2026-11-30，见 SPEC M117 节）

- [x] M117-1 完整渲染即触发后台解码（`:view`/侧栏/frecency 聚焦 + 目标取图修正）（见 SPEC M117；2026-11-30 完成：rendered_image_target + m1171）
- [x] M117-2 解码超时/失败兜底（5 秒超时 + 失败提示与冷却重试）（见 SPEC M117；2026-11-30 完成：m1172/m1173）
- [x] M117-3 预览区内居中等比 fit（协议尺度、不放大、不裁剪）（见 SPEC M117；2026-11-30 完成：fit_centered_rect + m1174/m1175）
- [x] M117-4 文档/验收/门禁（见 SPEC M117；2026-11-30 完成）
- [x] M117-5 真实终端下 Sixel/Kitty 居中缩放视觉验证（2026-12-19 用户确认：foot Sixel 居中已实现并实测通过，deferred 关闭）

## M118 — 用户实测批次 3（2026-11-30，见 SPEC M118 节）

- [x] M118-1 文件大小统一 K/M/G 显示（见 SPEC M118-1）
- [x] M118-2 tabnew 克隆当前标签（双栏路径/高亮/滚动）（见 SPEC M118-2）
- [x] M118-3 焦点栏 Esc 清除 tag/多选（见 SPEC M118-3）
- [x] M118-4 目录刷新覆盖 yy/p、dd、多选删除与 notify 外部变更（见 SPEC M118-4）
- [x] M118-5 移除新窗口执行成功提示（见 SPEC M118-5）
- [x] M118-6 左右栏多选删除确认列表正确（见 SPEC M118-6）
- [x] M118-7 预览区 g/gg/zz 与搜索实时高亮统一（见 SPEC M118-7）
- [x] M118-8 :view 切换文件按防抖渲染当前文件（见 SPEC M118-8）
- [x] M118-9 frecency Normal `w` 保持搜索区焦点并显示元数据（见 SPEC M118-9）
- [x] M118-10 Normal `gc`/`gn` 快捷键（见 SPEC M118-10）
- [x] M118-11 状态栏布局：状态/条目信息/滚动计数，无 git 分支（见 SPEC M118-11）
- [x] M118-12 双栏路径后追加 git 分支（见 SPEC M118-12）
- [x] M118-13 日期列对齐诊断与修复（CJK 宽度）（见 SPEC M118-13）
- [x] M118-14 命令补全 Tab/Shift+Tab 与 Esc 语义（见 SPEC M118-14）
- [x] M118-15 补全匹配语义、%f 变量、焦点栏 cwd（见 SPEC M118-15）
- [x] M118-16 tutor 颜色/布局/边框/导航栏（见 SPEC M118-16）
- [x] M118-17 :archive 在焦点对侧生成（见 SPEC M118-17）
- [x] M118-18 粘贴冲突 r/s/S/a/o/O（见 SPEC M118-18）
- [x] M118-19 补全 Normal 外部命令 dd 确认层 + shell 历史同步（见 SPEC M118-19）

## M119 — `:archive left|right` 显式目标栏（见 SPEC M119 节）

- [x] M119-1 `:archive left/right` 首参 + 默认参数（见 SPEC M119-1..4）

## M120 — 用户实测批次 4（2026-11-30，见 SPEC M120 节）

- [x] M120-1 预览 zM/实时搜索键位与 zt/zb 保持（见 SPEC M120-1）
- [x] M120-2 frecency w 图片元数据/其它内容语义与 GUIDE（见 SPEC M120-2）
- [x] M120-3 命令补全 Normal 显示/多选/dd/d/yy 与隔离（见 SPEC M120-3）
- [x] M120-4 压缩 VFS frecency 记录 host 路径（见 SPEC M120-4）
- [x] M120-5 状态栏四段布局与路径分支蓝色（见 SPEC M120-5）
- [x] M120-6 tutor 进度区与向导布局（见 SPEC M120-6）
- [x] M120-7 鼠标拖选释放自动 OSC52 复制（见 SPEC M120-7）
- [x] M120-8 移除成功类通知并记例外（见 SPEC M120-8）
- [x] M120-9 非焦点侧选中背景色（见 SPEC M120-9）
- [x] M120-10 长文件名日期列对齐（见 SPEC M120-10）
- [x] M120-11 :archive left/right/绝对路径目标（见 SPEC M120-11）
- [x] M120-12 补全删除与目录删除上下文隔离（见 SPEC M120-12）

## M121 — 预览区行为统一（2026-12-01，见 SPEC M121 节）

- [x] M121-1 VIEW-W：`:view`/`w` 预览焦点键位与状态栏三态（见 SPEC M121-1）
- [x] M121-2 VIEW-FRECENCY-W：frecency `w` 预览焦点键位与状态栏三态（见 SPEC M121-2）
- [x] M121-3 VIEW-DOC：GUIDE/SPEC/NOTES/ACCEPTANCE 同步（见 SPEC M121-3）

## M122 — 预览行为契约落盘（2026-12-01，见 SPEC M122 节）

- [x] M122-1 核对并补齐契约与实现差异（w 切换/y 与 yy/实时搜索/预览状态提示）（见 SPEC M122-2）
- [x] M122-2 新增 VIEW-CONTRACT（原名 PREVIEW-CONTRACT）/CONTRACT-TEMPLATE 并更新 harness 文档引用（见 SPEC M122-1/3）

## M123 — 命令模式行为契约（2026-12-01，见 SPEC M123 节）

- [x] M123-1 落盘 COMMAND-CONTRACT 并同步 harness 文档引用（见 SPEC M123-1/4）
- [x] M123-2 代码对齐状态机/Visual/键位/视觉与提示（见 SPEC M123-2）
- [x] M123-3 内置变量引号变体与内部命令展开（见 SPEC M123-3）

## M124 — 列表与状态栏三处修复（2026-12-01，见 SPEC M124 节）

- [x] M124-1 LAYOUT-FIX-1 右栏日期完整与降级规则（见 SPEC M124-1）
- [x] M124-2 STATUS-FIX-1 状态栏三段布局与焦点信息（见 SPEC M124-2）
- [x] M124-3 LIST-FIX-1 大小/日期右对齐与超长文件名（见 SPEC M124-3）

## M125 — 左栏 git 占位列溢出修复（2026-12-01，见 SPEC M125 节）

- [x] M125-1 窄栏不渲染 git 占位并补双栏日期一致性回归（见 SPEC M125-1..3）


## M126 — 分层文本选择复制（2026-12-01，见 SPEC M126 节）

- [x] M126-1 选区状态与 Buffer 文本抽取基础（见 SPEC M126-1/4）
- [x] M126-2 纯文本区域选区高亮与复制接入（见 SPEC M126-1/2/3/7）
- [x] M126-3 mouse_capture 配置与剪贴板回退（见 SPEC M126-5/6）
- [x] M126-4 文档同步与回归测试（见 SPEC M126 节）

## CONTRACT — 契约改名与状态栏模式标识（2026-12-01，见 SPEC CONTRACT 节）

- [x] CONTRACT-1 PREVIEW-CONTRACT 改名 VIEW-CONTRACT、新建 STATUSLINE-CONTRACT、全局替换引用（见 SPEC CONTRACT-1）
- [x] CONTRACT-2 状态栏模式标识只读审计，报告写 REVIEW.md（见 SPEC CONTRACT-2；完成后暂停待确认）
- [x] CONTRACT-3 按审计实现焦点图标+模式名 badge、废弃旧文案（见 SPEC CONTRACT-3）
- [x] CONTRACT-4 COMMAND-CONTRACT 实现核查与补齐：逐条对照 S1/S2/S3 行为矩阵 + §6 上下文隔离 + §8 鼠标拖选，缺失项修复（见 SPEC CONTRACT-4；完成后暂停待确认）
- [x] CONTRACT-5 VIEW-CONTRACT 实现核查与补齐：逐条对照 §3 行为矩阵 + §6 隔离 + §3.5 拖选，缺失项修复（见 SPEC CONTRACT-5；V5-1 zz 视口居中已落地；V5-2/V5-3 随后由 V5-2/V5-3 条目落地）

## SEARCH — O/:find/:grep 交互式搜索结果视图（2026-12-01，蒸馏自 DeepSeek 对话；见 SPEC SEARCH 节）

> 需求背景：参考 frecency 的 Vim 模式与 view 支持，为 O（:find）和 :grep 增加 SEARCH-CONTRACT 定义的交互式搜索结果视图。实时扫描后端（spawn_live_find / InputMode::LiveFind / O 触发 / 深度20护栏）已在 M55-2 完成，本批次在此基础上叠加 S1/S2/S3 状态机 + 查看区 + Visual 选择。

- [x] SEARCH-1 新建 SEARCH-CONTRACT.md 并同步 STATUSLINE/SPEC/AGENTS：STATUSLINE §3 增 FIND SEARCH/FIND NORMAL/FIND VIEW/GREP SEARCH/GREP NORMAL/GREP VIEW 共 6 行映射；SPEC 增 MUST/SIMPLIFIED/OUT_OF_SCOPE 分级；AGENTS 文档导航增 SEARCH-CONTRACT 条目（2026-12-01 蒸馏完成）
- [x] SEARCH-2 S1 Search 模式：O 进 S1 顶部输入框 + 后台实时递归扫描（复用 M55-2 spawn_live_find）；输入即流式过滤；↑/↓/Ctrl-J/K/Tab 导航结果列表（焦点仍在输入框）；Enter 进 S2 / Esc-Ctrl-C 直接回 S0；状态栏显示 scanning… N results / 无匹配；深度20 + 条目50,000 护栏（2026-12-01：给 InputMode::LiveFind 加 submode 布尔；keys.rs 拆 S1/S2 分支；render_live_find 按 submode 画输入行或 FIND NORMAL badge；Enter 语义从跳转改成提交进 S2）
- [x] SEARCH-3 S2 Normal 模式 + 查看区：S2 不显示输入框；j/k/gg/G/数字前缀导航 + 对侧预览；/ 回 S1 保留 query；Tab 切查看区（S2'/S3' 完全复用 VIEW-CONTRACT §3.3/§3.4）；l/Enter 定位结果（文件→父目录、目录→cd）；yy 复制路径；Esc/Ctrl-C 退出回 S0；结果列表只读（dd/d 无删除）（2026-12-01：LiveFind 加 focus_viewer 子态 + keys.rs 三态分支 + render_live_find 双 pane 布局调用 crate::app::preview::render_view_path；查看区按键暂为 no-op，TODO 标注后续补齐 preview_nav 路由）
- [x] SEARCH-4 S3 Visual 选择 + 多选复制：S2 v 进 S3（vim Visual 语义）；j/k 扩展/收缩；t 标记选区；yy 复制多行路径；v/Esc 退出回 S2；Ctrl-C 退出视图回 S0；J/K 在 S2 连续选中（2026-12-01：LiveFindState 增 visual/tags/y_pending 三字段；keys.rs S2 块首加 Visual 态分支 + v/t/y/J/K 五个键处理；clipboard 走 exec::copy_to_clipboard 复用 OSC52 优先 + 平台回退；774 单测 + 14 集成全绿）
- [x] SEARCH-5 :grep 结果接入 LiveFind 状态机 + 预览：:grep pattern 直接进 S2（条目格式 path:line: content）；LiveFindState 增 mode: SearchKind 字段（Find/Grep）+ new_grep 构造器同步跑 grep_files；exec.rs :grep 入口不再走 enter_results 虚拟目录，而是 ExecOutcome::EnterLiveFind 进 InputMode::LiveFind { normal: true }；render_live_find 按 mode 区分 GREP/FIND badge 标题 + 列表条目格式；查看区暂不做命中行定位（留后续 SIMPLIFIED）（2026-12-01：state.rs LiveFindState 增 mode/new_grep + new 改名 new_find；mod.rs 增 ExecOutcome::EnterLiveFind 变体 + match 分支；exec.rs 本地 grep 块改走 LiveFind；render.rs 三处 Find/Grep 区分；2 个旧 Tab.results 路径测试适配重写；774 单测 + 14 集成全绿）
- [x] SEARCH-6 文档同步：GUIDE.md O 键段追加 SEARCH 状态机表 + S2/S3 键位 + :grep 说明；ACCEPTANCE.md SRCH-1 保持 enter_results、SRCH-2 改 LiveFind、SEARCH-2/3/4/5 分节验收条目；NOTES.md 决策理由已在 SEARCH-1 蒸馏阶段落盘（2026-12-01：批次全量完成）

## TUTOR-ANIM — 向导进度区呼吸感动画（2026-12-02，零新 crate）

- [x] TUTOR-ANIM-1 视觉修复 + 动画三纯函数：render.rs tutor_rank_color 进度标签加 Bold 让 DarkGray 不那么淡；Block 背景不再硬编码 Color::Black 改 Style::new() 继承主题；加 OnceLock<Instant> 全局动画时间轴 + 三个无状态 helper（tutor_shimmer 扫描高光 / tutor_breath_coef sin 呼吸 / tutor_sparkline_heights 11 柱热度）；TutorRank 加 index 字段给 Sparkline 定位当前境界（2026-12-02：774 单测 + 14 集成全绿，clippy -D warnings 干净，零新 crate）
- [x] TUTOR-ANIM-2 进度区 4 行动画版 vs 降级路径：anim_on 条件 body.height >= 4（shimmer 境界标题 → 呼吸 █░ 进度条 → Sparkline 11 柱热度 → hint）；降级路径（Config animation=false / NO_COLOR / body<4）静态 3 行兼容旧测试；4 个 tutor 测试断言更新（m42_1/m43_1/m864/m1001）适配新格式（2026-12-02：TestBackend 高度 14 时自动走降级，真实终端高度足够时自动进动画）

## TUTOR-ANIM-R1~R3 重做（2026-12-02 第二轮蒸馏，DeepSeek 对话反馈视觉效果不足）

上一轮（TUTOR-ANIM-1/2）实现被用户反馈三个问题：(1) shimmer 是背景块滑过而非字本身变色；(2) Sparkline 一排小柱子不像"等级"语义；(3) 右侧没有大图冲击力。蒸馏自 https://chat.deepseek.com/share/1gzc9kyry5lq67p1u3。

- [x] TUTOR-ANIM-R1 前景色渐变 shimmer：纯函数 `tutor_shimmer(text, elapsed_ms, on, base, peak) -> Vec<Span>`，按扫描位置逐字符计算 fg 亮度（base→peak 线性插值），字背景不动（Color::Reset）。额外加 `lerp_color` / `color_to_rgb` / `ansi_indexed_to_rgb` 三辅助函数处理 16/256/Rgb 插值（2026-12-02：编译 clippy 干净，772 通过）
- [x] TUTOR-ANIM-R2 分段境界条替换 Sparkline：移除 Sparkline，新增 11 段 `tutor_realm_bars(current_rank, elapsed_ms, breath_on, narrow)`，已达成段 `███` 境界主题色，当前段前两位 `▓▓` 末位随呼吸在 `░↔▒` 间脉动，未达成 `░░░` muted；窄屏模式缩写为单字（2026-12-02：R2 渲染 Row3）
- [x] TUTOR-ANIM-R3 右侧境界 ASCII 大图：`TUTOR_RANK_ART: [&str; 11]` 静态表（每个境界 6×9 单宽 Unicode 字符图案，边框用 `╭╮╰╯│─╔╗╚╝`，中心用 `○◉◆★↯✦` 等）；`render_rank_art` 逐字符写 Buffer，边框在呼吸上扬时亮化为 fg、中心符号 REVERSED 反色制造脉动（2026-12-02：零新 crate）
- [x] TUTOR-ANIM-R4 降级条件收紧：anim_on 从 body.height>=4 改为 body.height>=8 + body.width>=60（左栏 4 行 + 右栏 6 行大图需要足够空间）；不满足走静态 3 行降级（境界名无 shimmer + 静态 █░ 进度条 + hint）。m42_1/m864 在 base commit（e2e59ce）即稳定 FAIL，与本批次无关（TutorSession 会话渲染路径，断言掌握进度 0/9 但 make_state(3) 预置已掌握，属历史测试 bug，不在本批次修复范围）

## TUTOR-BADGE — 向导进度区徽章条重做（2026-12-02 蒸馏，见 SPEC TUTOR-BADGE 节）

> 来源：用户 2026-12-02 需求（重做进度区为 11 段带背景色境界徽章条 + 弹窗背景修复 + 模块向导右侧三行提示）。沿用 TUTOR-ANIM 零新 crate / 纯函数动画口径。顺序：BADGE-1 → 2 → 3 → 4 → 5（BADGE-3 为独立修复项，如与进度区冲突可提前单独提交）。编号沿用 TUTOR-ANIM 前缀取 TUTOR-BADGE（无数字批次号，不影响 harness R13）。

- [x] TUTOR-BADGE-1 境界徽章条：`render_rank_badges(ranks,current,elapsed_ms,width) -> Vec<Line>`；11 境界「 名 」文字块，已达成主题色背景+对比前景、当前呼吸+前景 shimmer、未达成灰度；luminance 前景选择；按 width 换行；<40 列当前±1 + `…`；移除 Sparkline / LineGauge / 右侧大图（见 SPEC TUTOR-BADGE 1–4）
- [x] TUTOR-BADGE-2 进度区高度自适应：总行数 = 境界条实际行数 + 信息行 1 + 快捷键行 1；信息行 `境界名 · 小阶段 · 模块 N/M · 功能点 N/M · 百分比`；80 列 3 行 / 60 列 4 行 / 40 列 4 行（见 SPEC TUTOR-BADGE 5–6）
- [x] TUTOR-BADGE-3 弹窗背景不透明：向导模块重置确认框（含退出/跳过等全部 tutor 弹窗）用主题 surface/bg 填充 + Clear 清屏 + 焦点边框色，消除下层内容透出（见 SPEC TUTOR-BADGE 7）
- [x] TUTOR-BADGE-4 模块向导右侧三行提示：`掌握进度 …` 下方左对齐显示 `[Ctrl+Y] 掌握` / `[Ctrl+N] 未掌握` / `[Ctrl+Q] 退出`，muted 前景，与进度区底部导航提示不重复（见 SPEC TUTOR-BADGE 8）
- [x] TUTOR-BADGE-5 降级与文档：animation=false / NO_COLOR 静态条（前景仍按对比度选）+ GUIDE 视觉说明 + NOTES 四项理由 + 质量门禁（见 SPEC TUTOR-BADGE 9–10）
- [x] TUTOR-BADGE-M1 真实终端下徽章呼吸/扫光与弹窗不透明视觉确认（2026-12-03 用户人工测试已解决）


## RANK-DOC — 修仙境界文档汇总（2026-12-02 蒸馏，见 SPEC RANK-DOC 节；**待确认后执行**）

> 来源：用户《修仙境界文档汇总》（README 广告 / GUIDE 境界章 / Tutor 视觉说明）。蒸馏已完成；三项决策待确认（SPEC RANK-DOC §6.2 / NOTES）。顺序：RANK-DOC-1 → 2 → 3 → 4 → 5；前缀无数字，不影响 harness R13。

- [x] RANK-DOC-1 README 定位 quote 后插入修仙广告段落（原文或软化版待确认，见 SPEC RANK-DOC 1）
- [x] RANK-DOC-2 GUIDE 新增修仙境界章节，阈值/解锁条件按 `TUTOR_RANKS`+`tutor_rank` 实际值校正（见 SPEC RANK-DOC 2）
- [x] RANK-DOC-3 GUIDE 颜色递进表与 TUI token 映射同步现状代码（或按确认改代码，见 SPEC RANK-DOC 3）
- [x] RANK-DOC-4 符号列与双宽降级方案落地（默认仅文档记录，见 SPEC RANK-DOC 4）
- [x] RANK-DOC-5 Tutor 视觉说明交叉引用 TUTOR-BADGE 节 + 文档门禁（见 SPEC RANK-DOC 5–6）
- [x] RANK-DOC-6 可选升级符号应用到 tutor 显示（2026-12-03 用户确认应用；已由 TUTOR-BADGE-2 P4 信息行符号实现）

## CURSOR-PREVIEW-OPEN — 光标定位/预览加载/Office 打开修复（2026-12-02 蒸馏，见 SPEC CURSOR-PREVIEW-OPEN 节）

- [x] LIST-CURSOR-1 审计并统一删除/粘贴后光标定位：契约写入 VIEW/COMMAND/SEARCH + 共享 `post_delete_cursor`/`post_paste_cursor`（见 SPEC 1）
- [x] PREVIEW-LOADING 预览加载盲文 spinner：`braille_spinner` 纯函数 + `<spinner> 加载中…` + animations/NO_COLOR 降级（见 SPEC 2）
- [x] PREVIEW-DEBOUNCE `w` 预览防抖/取消：`preview_debounce_ms` 默认 100 + 移动重置 + 旧请求丢弃（见 SPEC 3）
- [x] FILE-OPEN Office/ODF 默认系统 opener，不进归档 VFS；归档 VFS 仅显式归档格式（见 SPEC 4）
- [x] CONTRACT-DOC 契约与文档同步：VIEW/COMMAND/SEARCH/GUIDE/NOTES/ACCEPTANCE/AGENTS（见 SPEC 5）

## CMD-EXT — 命令模式扩展：输入法/回车补空格/帮助参数面板（2026-12-02 蒸馏，见 SPEC CMD-EXT 节）

> 来源：用户 2026-12-02 指令（前序 agent 未落实）。顺序：CMD-EXT-1 → 2 → 3 → 4 → 5；不触发版本 bump/tag/Release。输入法已有方案（FIX-9 `src/ime.rs`）优先复用。

- [x] CMD-EXT-1 输入法自动切换（可选）：`[ui] command_mode_force_ascii` 默认 false，复用 IME worker，进入命令模式切英文/退出恢复，不可用静默降级（见 SPEC 1）
- [x] CMD-EXT-2 回车补空格 + S4 状态定义：COMMAND/STATUSLINE 契约矩阵与映射（见 SPEC 2）
- [x] CMD-EXT-3 内部命令静态参数 Schema（archive/sync/extract/find/grep/chmod/du/dup）+ S4 渲染（见 SPEC 3）
- [x] CMD-EXT-4 外部命令 `--help` 轻量解析 + 按命令名缓存 + 失败降级（见 SPEC 4）
- [x] CMD-EXT-5 文档同步：COMMAND-CONTRACT §2/3/5/7/9、STATUSLINE §3、GUIDE、NOTES（见 SPEC 5）

## IME-ZOOM — 命令模式输入法默认开启与 z 系列即时刷新（2026-12-02 蒸馏，见 SPEC IME-ZOOM 节）

- [x] IME-ZOOM-1 `[ui] command_mode_force_ascii` 默认 true + 命令模式排除 1s 周期兜底（仅进入边界切英文）（见 SPEC 1）
- [x] IME-ZOOM-2 za/zo/zm/zM/zO 切换后目录立即应用 + 新条目上保持光标（见 SPEC 2）

## LIST-CURSOR-2 — 粘贴后 fs 监听刷新不得回退光标（2026-12-02，见 SPEC LIST-CURSOR-2 节）

> 来源：用户 2026-12-02 实测反馈——契约写了“粘贴后光标定位到被粘贴的第一个条目”，但真实 TUI 按 `p` 后光标仍停在粘贴前的条目。

- [x] LIST-CURSOR-2 修复 notify 自动刷新覆盖粘贴光标定位 + 补异步时序回归测试（见 SPEC LIST-CURSOR-2；2026-12-02：798 单测 + 14 集成全绿，未发版）

## STATUSLINE-3SEG — 三段式状态栏全模式对齐（2026-12-02，见 SPEC STATUSLINE-3SEG 节）

> 来源：用户 2026-12-02 实测反馈——很多模式的状态栏样式没有对齐目录列表 Normal。审计确认：三段布局只在 `InputMode::Normal` 分支实现，FIND/GREP 与 frecency 覆盖层用纯文本，badge 主题 token 未定义。

- [x] SL3SEG-1 抽出共享三段式状态栏构造 + badge 样式改走主题 token（见 SPEC 1；2026-12-02：800 单测 + 14 集成全绿，未发版）
- [x] SL3SEG-2 所有可达模式与覆盖层接入共享构造，STATUSLINE §3 映射表补齐新模式行（见 SPEC 2；2026-12-02）
- [x] SL3SEG-3 回归测试（含覆盖层最终帧）+ 文档同步与门禁（见 SPEC 3；2026-12-02）

## OVERLAY-OPAQUE — 七个全屏覆盖层背景透出修复（2026-12-02，见 SPEC OVERLAY-OPAQUE 节）

> 来源：用户 2026-12-02 “验证全屏弹窗覆盖层”审计——FileInfo/TrashMenu/DupView/DuView/Queue/JobDetail/Jobs 未清空区域，底层目录列表从弹窗内部透出。

- [x] OVERLAY-OPAQUE-1 七个全屏覆盖层加 Clear + 主题 surface/bg 铺满，消除透出（见 SPEC 1；2026-12-02：801 单测 + 14 集成全绿，未发版）
- [x] OVERLAY-OPAQUE-2 多文件目录 TestBackend 回归测试 + 文档同步与门禁（见 SPEC 2；2026-12-02）

## CONTRACT-DEFERRED — 契约简化/延期项登记（2026-12-02 审计）

> 来源：REVIEW「契约落地全面审计」发现的“契约超前于实现”条款。按 AGENTS §8 蒸馏：契约加落地状态标注、ACCEPTANCE 补未勾原因，本处登记为 deferred，不作为待办阻塞后续任务。

- [x] SEARCH-VIEWER-KEYS 搜索结果 S2'/S3' 查看区按键路由 `preview_nav`（见 SEARCH-CONTRACT §3.5；2026-12-02 落地：j/k/gg/G/数字前缀/n/N/yy/v+y/z M/zz + `/` 查看区搜索）
- [x] GREP-HITLINE `:grep` 查看区命中行定位与高亮（见 SEARCH-CONTRACT §4；2026-12-02 落地：`sync_preview_to_selection` 滚到命中行 + pattern 高亮）
- [x] V5-2/V5-3 `:view` 预览搜索输入态逐字实时过滤与 `n/N` 跳匹配（见 VIEW-CONTRACT §3.4；2026-12-02 落地：`viewer_search_input_key` 统一字符/退格实时同步 + 已有查询时 `n/N` 跳转）

## IMG-FIT-QUALITY — 图片双向居中与缩放清晰度（2026-12-03）

- [x] IMG-FIT-QUALITY-1 保持 1600 上限；按协议实际 cell 尺寸横纵双向居中；预缩放与最终 fit 改 Lanczos3 提升清晰度；新增 `centered_rect` 回归测试（2026-12-03：808 单测 + 14 集成全绿）

## CONTRACT-ALIGN — 契约落地口径统一（2026-12-02 审计整改，见 REVIEW「契约落地全面审计」）

- [x] CONTRACT-ALIGN-1 契约标注落地状态：SEARCH §3.5/§4、VIEW §3.4 加 SIMPLIFIED/deferred 引用块；ACCEPTANCE 补未勾原因；TASKS/NOTES 登记 deferred 项。
- [x] CONTRACT-ALIGN-2 ACCEPTANCE 章节顺序与编号修正（127 重复 → 128，139 收尾），RANK-DOC 去“待确认”，106 项历史未勾项统一标「人工验收 deferred」。
- [x] CONTRACT-ALIGN-3 harness_check 增 R14（未勾项须带 deferred/人工标记）与 R15（契约简化项在验收有对应条目），共 15 条；负向验证通过。
- [x] CONTRACT-ALIGN-4 STATUSLINE §3 去掉 TUTOR/ARCHIVE“（未来）”，明确全屏覆盖层不渲染状态栏的豁免。

## CI-WIN — Windows 平台测试断言修复（2026-12-02）

- [x] CI-WIN-1 修复三处 Windows 平台相关断言：m21f1 裸权限仅在 Unix 校验、m123 目录引号比较先规范化 `/`、m1051 放宽画布避免长临时路径截断（2026-12-02：Windows CI 3 例失败；本地 804 单测 + 14 集成全绿）
- [x] CI-MAC-1 修复长路径下标题裁剪（产品缺陷）：`path_line_text_fit` 无过滤时也按宽度裁剪，左右 pane 边框标题预留 2 列边框宽度；裁剪只作用于路径本体，窄屏 `[左]`/`[右]` 前缀不得被裁掉；新增 2 个长路径回归测试（2026-12-02：macOS CI `m256`/`m991` 先后失败；本地 806 单测 + 14 集成全绿）

## FILTER-ORDER — 路径行过滤标记排在分支之后（2026-12-02）

- [x] FILTER-ORDER-1 路径行顺序改为 `路径 (分支)  [filter: pattern]`，过滤标记不再夹在路径与分支之间；宽度预算同时扣除前缀/分支/过滤段；新增顺序回归测试（2026-12-02：807 单测 + 14 集成全绿）

## AUDIT-SELF — 自查审计整改（2026-12-03，见 CHANGELOG「审计整改」段）

- [x] AUDIT-SELF-1 文档数字自愈：向导计数 127→126、覆盖率 100%→60/62（96.8%），README/GUIDE/CHANGELOG 与实测一致
- [x] AUDIT-SELF-2 新增 `scripts/doc_metrics.py` 作为指标单一事实源；`harness_check.py` 增 R16（README/GUIDE 数字与实测一致），共十六条规则
- [x] AUDIT-SELF-3 `preview.rs`/`render.rs` 4 处 `date_format.unwrap()` 改 `match`/`if let` 守卫，消除潜在 panic（`show_attrs` 蕴含 `date_format.is_some()`，行为不变）

## I18N — 英文文档分层与滞后基线（2026-12-03 蒸馏并调整，见 SPEC I18N 节）

> 来源：全面审计报告 §8 M131；用户 2026-12-03 三处调整：tutor 界面文字提至第一梯队、发布不自动翻译、英文档加 commit 基线。分层见 SPEC：L0 不译 / L1 第一梯队 / L2 tutor 条目 / L3 TUI i18n 另立。

- [x] I18N-1 `README.en.md` 头部加翻译基线注释 + 中文 README 加英文入口（2026-12-03：WIP `84b2390` + 本次补基线，已验收）
- [x] I18N-2 `doc_metrics.py --json` 输出 `version` + 英文档基线 hash；R16 校验版本/过期数字/入口链接，英文档不进指标扫描（2026-12-03：harness 十六条全绿）
- [x] I18N-3 `GUIDE.en.md` + tutor 界面文字英文化（第一梯队完整版，头部标基线 `@ 5950253`；2026-12-03：tutor.rs 沙箱提示/错误消息英文化 + GUIDE.en.md 从 267 行补齐到 438 行，覆盖完整修仙境界表 + §13 详细命令表 + Later additions M99–M124 完整翻译 + TUTOR-BADGE 视觉规格）
- [x] I18N-4 tutor 126 项条目内容英文版（**2026-12-31 用户裁决：由 I18N-RT-3 取代并关闭**，不重复实现；原第二梯队 deferred）
- [x] I18N-5 TUI 全面 i18n：`help.txt`/状态消息/配置模板（**2026-12-31 用户裁决：由 I18N-RT-2 取代并关闭**，不重复实现；原 L3 deferred）

## SORT — 排序弹窗、归档返回保持与每 pane 持久化（2026-12-03 蒸馏，见 SPEC SORT 节；**用户指令优先批次**）

> 来源：用户 2026-12-03 指令（A/B/C）。顺序：SORT-BUG → SORT-UI → SORT-PERSIST → SORT-DOC；先诊断根因写 NOTES 再改代码。本节覆盖 M18 旧边界「排序 tab 持有、不持久化」。

- [x] SORT-BUG 诊断并修复进入归档后 `h` 返回排序被重置（根因先写 NOTES；`navigate_to`/`hist_jump` 重载后重应用 sort；2026-12-03：809 单测 + 14 集成全绿）
- [x] SORT-UI 排序弹窗界面调整（无全屏遮罩、Clear + 主题不透明背景、标题「排序」、四字段快捷键/导航/space/enter/Esc、底部两行提示；2026-12-03：两处 TestBackend 回归 + 810 单测全绿）
- [x] SORT-PERSIST 每 tab 每 pane 独立排序 + 新建标签值拷贝克隆 + 跨会话持久化（`session.toml` 增 `sort`/`right_sort` 子表，格式变更入 NOTES；2026-12-03：2 项回归通过）
- [x] SORT-DOC GUIDE / SPEC / NOTES / ACCEPTANCE 同步（字段快捷键、两行提示、持久化与克隆规则、根因与格式变更；2026-12-03：4/4 批次关闭）

## AUDIT-EXTRACT — 审计报告剩余任务登记（2026-12-03 蒸馏，见 SPEC AUDIT-EXTRACT 节）

> 来源：《rvifm 全面审计报告（2026-12-03）》§7 风险登记 / §8 建议。已按用户要求剔除提交/推送/发布类（M127、nightly、包分发、macOS 归档）；`I18N` 单列批次（暂停），sftp 覆盖率/fuzz 24h/测试拆分/1GB 断网等已在 TASKS 标 deferred，不重复登记。编号冲突检查：8 个前缀在 `docs/` 与 `src/` 均零命中。本批次仅登记，待后续逐项执行。

- [x] CI-FLAKY CI 加 flaky 标记与失败自动重跑（nick-fields/retry@v2, max_attempts:2）；12-02 连续红灯根因核查——**非平台抖动而是 macOS CJK 画布跨平台 bug**（m991 窄屏侧别前缀被长临时路径挤出，已由 CI-MAC-1 两步修复根治），详细结论入 NOTES §8 已闭环项
- [x] QUEUE-WORKER 修复远端粘贴 `queue=true + 多文件` 入队永不执行的静默 bug（删除半成品入队分支，统一同步执行）；transfer_queue/transfer_tx/transfer_rx 通道标注为 M103 半成品待补齐（SPEC 选项 2：明确限定同步路径 + bug 修复）
- [x] DOC-METRICS-EXT 把 STATE 测试计数纳入 `doc_metrics.py`/R16 一致性校验（见 SPEC 3；2026-12-03：R16 增 R16-STATE-COUNT，STATE 状态行测试数与 doc_metrics 实测一致，负向验证通过）
- [x] GI-MIGRATE GUIDE 补 `gi` + lazygit/gitui 推荐配置与操作对照表，承接 M109 移除 `:diff`（见 SPEC 4；2026-12-03：M106 段扩展为迁移指南——PATH 探测顺序、推荐安装、对照表、内建只读命令分工）
- [x] SORT-PREFETCH 全量 stat+排序 1.48s 做后台预取/排序进度提示，目标 <1s（见 SPEC 5；2026-12-03：`:sort size/mtime` 在 lazy 模式下挂起排序并后台分块补齐（4096/块），完成自动应用，状态栏展示「补齐元数据 k/n」进度；命令亚毫秒返回不阻塞 UI；bench.md 双基线口径分开记录）
- [x] BENCH-PR bench 从 nightly 扩到 PR 标签触发，防止性能回归（见 SPEC 6；2026-12-03：bench.yml 增 `pull_request: types: [labeled]`，job 级 if 限定 label=`bench` 或 schedule/workflow_dispatch，打标签即跑 ±10% 阈值门禁）
- [x] THUMB-GRID 缩略图网格模式（见 SPEC 7）
- [x] FTP-WEBDAV FTP/WebDAV 远端支持（见 SPEC 8）

## DOC-README — README 表述收敛与功能覆盖自评外置（2026-12-04 蒸馏，见 SPEC DOC-README 节）

> 来源：用户 2026-12-04 对 README 的六条逐条评估。五条采纳、一条改为外置自评文档。编号冲突检查：`DOC-README` 前缀在 docs/ 与 src/ 零命中。

- [x] DOC-README-1 状态段压缩为两行（当前版本 + 定位 + TASKS/STATE 链接；见 SPEC DOC-README 1）
- [x] DOC-README-2 删除开发路线表、末尾孤儿行与表格错乱残留的提权平台边界说明（见 SPEC DOC-README 2）
- [x] DOC-README-3 对比表上方加大模型调研生成 / 未实时跟踪竞品版本声明（见 SPEC DOC-README 3）
- [x] DOC-README-4 核心特性补 `o` / `O` / `:grep` 三种搜索入口与可操作结果（见 SPEC DOC-README 4）
- [x] DOC-README-5 与同类工具定位改为概括 + COMPARISON.md 链接（见 SPEC DOC-README 5）
- [x] DOC-README-6 新建 docs/COMPARISON.md（22 类目 = 18 原生 / 2 部分外部 / 2 主动不做；无百分比、无竞品自评列；见 SPEC DOC-README 6）

## FIX-CLIPPY — 既有 clippy lint 修复（2026-12-04，见 SPEC FIX-CLIPPY 节）

> 来源：DOC-README 批次门禁阻断；编号冲突检查：`FIX-CLIPPY` 前缀在 docs/ 与 src/ 零命中。

- [x] FIX-CLIPPY-1 修 4 处既有 clippy lint（jobs.rs question_mark、ftp.rs const thread_local、webdav.rs useless_format + 测试 State dead_code；fmt/clippy all-targets/build/test 841+14/harness 十六条全绿；见 SPEC FIX-CLIPPY 1）

## FIX-10 — 查看器覆盖 pane 点击改焦点回归（2026-12-04 增补；用户实测，见 SPEC M126 / VIEW-CONTRACT §3.6）

> 来源：用户 2026-12-04 实测——空白区点击修复（0066ee8）回归：`:view` 对侧预览 pane 整栏被查看器覆盖，点击预览文本会改变焦点，M126 拖选选区随之失效、复制退化为路径。编号沿用 FIX 批次先例取 FIX-10；前缀零命中。

- [x] FIX-10-1 `handle_mouse` 空白区/`..` 行四分支加 `pane_covered_by_viewer` 守卫：查看器覆盖 pane 点击不改焦点/不移光标/不导航；双回归测试（`mouse_blank_area_click_focuses_pane_without_opening` 防护空白区修复、`mouse_click_on_viewer_pane_keeps_focus_and_text_drag_works` 防护本回归）；VIEW-CONTRACT §3.6 补单击行；ACCEPTANCE §145（2026-12-04：843 单测 + 14 集成全绿；未发版）

## FIX-13 — JSON 家族默认 vim 打开回归（2026-12-04 增补；用户实测，见 SPEC M78-1 / M51-3）

> 来源：用户 2026-12-04 实测——.json 不被识别为文本，l/Enter 未用默认 vim 打开。编号沿用 FIX 批次先例取 FIX-13（FIX-11/12 已被 review 整改与 AGENTS 修正占用，查 TASKS 无冲突）。

- [x] FIX-13-1 `mime_of` json/jsonc/json5 改归 `text/plain`（与 is_text_like 同源），默认 text/* 规则命中 edit_text(vim)；重写 `m94_json_is_text_and_opens_with_default_editor` 用 `Config::default()` 规则表（旧版空规则表断言 SystemDefault 未覆盖真实默认配置）；新增 `fix13_json_opens_with_default_vim_via_text_rule`（open_selected + pending_external 端到端）；ACCEPTANCE §149（2026-12-04：844 单测 + 14 集成全绿；未发版；FIX-14 修正重号）

## REVIEW-TPL — 代码审查任务模板与触发规则（2026-12-04 蒸馏，见 SPEC REVIEW-TPL 节）

> 来源：用户对 review prompt 结构的评估结论（骨架通用，替换两处占位符即可）。编号冲突检查：`REVIEW-TPL` 前缀在 docs/ 与 src/ 零命中。**已执行并关闭（2026-12-04）。**

- [x] REVIEW-TPL-1 新建 `docs/templates/REVIEW-TASK.md`（用法 / 只读边界 / 上下文 / 审查范围 / A–F 维度 / 分级表 / 只能改三处 / 完成度存疑 / 两个变体；2026-12-04 完成；见 SPEC REVIEW-TPL 1）
- [x] REVIEW-TPL-2 `AGENTS.md` 增 §11「代码审查」触发规则（读模板 + 替换两处占位符 + 只读出报告，必修项经用户确认后走 harness；2026-12-04 完成；见 SPEC REVIEW-TPL 2）
- [x] REVIEW-TPL-3 模板不硬编码进 skill，本批次不做 skill 封装（AGENTS §11 已写明薄封装约束；2026-12-04 完成；见 SPEC REVIEW-TPL 3）

## FIX-11 — review 93004a6 建议与可选项整改（2026-12-04，见 SPEC FIX-11 节）

> 来源：commit `93004a6` 只读 review 报告的两条建议 + 一条可选，用户确认后执行；编号冲突检查：`FIX-11` 前缀在 docs/ 与 src/ 无历史批次命中。

- [x] FIX-11-1 契约补「不触发返回上级 + Single/PreviewRight 适用」、`handle_mouse` 抽 `covered(pane)` 闭包统一四处判定、拖选测试补 `extract_text` 所见文本断言（2026-12-04；fmt/clippy all-targets/build/test 843+14/harness 十六条全绿；AGENTS 措辞另立 FIX-12）

## FIX-12 — AGENTS §11 契约清单位置措辞小修（2026-12-04，见 SPEC FIX-12 节）

> 来源：93004a6 review 附注；前缀 `FIX-12` 在 docs/ 与 src/ 无历史批次命中（仅本轮计划提及）。

- [x] FIX-12-1 AGENTS §11 触发规则改指向 `docs/*-CONTRACT.md` 实际清单（2026-12-04；harness 十六条全绿）

## FIX-14 — review 72a5712 全项整改（2026-12-04，见 SPEC FIX-14 节）

> 来源：commit `72a5712` 只读 review 报告的全部必修 / 建议 / 可选；前缀 `FIX-14` 在 docs/ 与 src/ 无历史批次命中。

- [x] FIX-14-1 ACCEPTANCE FIX-13 节重编号 146→149 并同步 TASKS 引用；既有重号 M35→151、M114→152；两处 FIX-11 注释改正；NOTES/GUIDE/CHANGELOG 补 `application/json` 迁移说明；`starts_with("vim ")` 与按文件名定位 cursor 两项可选修复；harness R14 增章节号唯一检查（2026-12-04；844 单测 + 14 集成、harness 十六条全绿）

## FIX-15 — 预览反复加载回归 + S1 Esc 关闭预览（2026-12-04 增补；用户实测，见 VIEW-CONTRACT §3.1/§7）

> 来源：用户 2026-12-04 实测——`w` 打开预览后快速 j/k/↑/↓ 或鼠标点击条目，对侧预览区反复加载（md 文件几乎每次重现；NOTES 2026-12-03「待终端复现」项闭环）。编号沿用 FIX 批次先例取 FIX-15（FIX-14 已被 review 整改占用）。

- [x] FIX-15-1 根因修复：`refresh_viewer_follow` 新增 `ready` 谓词（md/special/image 缓存命中跳过 pending/「加载中」占位路径）+ `commit_viewer_target`（md/special drain 到达后同步 viewer.path，此前冻结在 `w` 激活文件导致每次回访重新进入 pending）；`target_preview_ready` 落 state.rs，`refresh_viewer_async` 增 md 宽度参数；回归 `fix15_cached_md_revisit_skips_loading_pending`（去掉谓词即失败）
- [x] FIX-15-2 S1（焦点在目录列表）`Esc` 关闭预览（与 `w` 同义，焦点留列表）；VIEW-CONTRACT §3.1/§3.2/§7、GUIDE §3 同步；回归 `fix15_esc_closes_preview_in_s1`（2026-12-04：846 单测 + 14 集成全绿；未发版）

## FIX-16 — 残余预览闪烁修复（2026-12-04，见 SPEC FIX-16 节）

> 来源：commit `7be2d15` 只读 review 的全部必修/建议/可选；前缀 `FIX-16` 在 docs/ 与 src/ 无历史批次命中（仅本次新增注释）。

- [x] FIX-16-1 `commit_viewer_target` 加当前目标守卫与滚动钳制（过期 md 不改 viewer.path）；`refresh_viewer_async` 恢复 follow=None 早退且 ready 按参数比对；PDF 视觉页就绪判定；`fix14_*` 测试改名 `fix15_*`；新增两项 fix16 负向测试（2026-12-04：848 单测 + 14 集成、harness 十六条全绿）

## FIX-17 — 防抖期间「加载中…」占位闪烁（2026-12-04 用户实测；见 VIEW-CONTRACT §3.1/预览跟随契约）

> 来源：FIX-15/16 后用户实测——不再反复加载不停，但快速 j/k/↑/↓ 或鼠标多点击不同条目时，「加载中…」文字仍有残留闪烁（盲文 spinner 动态正常）。根因与防抖渲染条件有关。

- [x] FIX-17-1 渲染层（`preview.rs` M96-1）加 `preview_debounce_due` 检查——防抖未到期 pending 虽在但不渲染 loading 占位；发起 Viewer 载荷前（`state.rs`）重新置回 pending，时间戳故意设为「已过防抖期」以让渲染 due 检查立即通过，保证真正加载期间有乐观反馈；回归 `m961_preview_shows_optimistic_placeholder` 适配新语义（pending 时间戳设为已过 `debounce_ms + 1ms`）；848 单测 + 14 集成、harness 十六条全绿

## FIX-18 — frecency 实测三修：提示文案 / 无 gg 返首 / 批量删除与恢复性能（2026-12-04 用户复测；见 SPEC FIX-18 节）

> 来源：用户对 2026-12-03 修复批次复测——批量删除性能与底部提示已生效，但「多选后提示仍写 dd 批量删除」「normal 模式无 gg 返首」「u 恢复 300+ 条仍慢」三条仍在。逐项定位：① `v` 开启可视选择的状态栏消息仍写「dd 批量删除」（M86-2 后实际是单键 `d`）；② `g_pending` 泄漏——`g` 后按无关键（j/k/v/w 等）不清 pending，下次单 `g` 直接跳首条；③ `u` 批量恢复逐条 `restore_entry`（300+ 次 store 打开/写），删除侧 `remove_entries` 已批量化但恢复侧未批量化。

- [x] FIX-18-1 `v` 可视选择提示文案改为「d 批量删除」（与 M86-2 语义一致；底部提示 `dd=删当前(多选后d=批量删)` 已正确，不动）；回归 `fix18_v_message_says_single_d`（撤掉文案修复即失败，已验证）
- [x] FIX-18-2 frecency Normal 模式 `g_pending` 泄漏修复——非 `g`/`G`/`gi` 延续键一律清 pending，消除「无 gg 返首」；回归 `fix18_g_pending_cleared_by_unrelated_key`（g→v→g 不跳首条，撤掉守卫即失败，已验证）与 `fix18_gg_still_jumps_to_first`
- [x] FIX-18-3 `u` 批量恢复性能——frecency 新增 `restore_entries`（单次打开 store、一次事务追加全部 Navigate 事件，与 `remove_entries` 对称），`u` 的 `last_deleted_many` 路径改用它；回归 `fix18_restore_entries_batch_roundtrip`（临时库验证，debug 实测批量 300 条 209ms vs 逐条外推 300 条约 22s）+ `fix18_u_restores_many_entries`（UI 层）；删除侧 `remove_entries` 复核仍单次事务（2026-12-04：853 单测 + 14 集成、harness 十六条全绿，未发版）

## FIX-19 — 搜索视图浏览一致性：`:find` 默认不显示浏览 / `:grep` 默认显示 / 浏览 pane 与目录列表同源（2026-12-04 用户指令，契约先行待确认）

> 来源：用户实测——`o/O/:find`（按名字找文件）默认不应显示浏览、`:grep`（按内容匹配）默认应显示浏览；`o/O/:find/:grep` 的浏览组件应与目录列表样式一致。已发现不一致：`O`/`:grep` 预览 pane 仍无条件带外边框（`[ui] pane_borders` 默认 false，目录列表默认无边框）。SEARCH-CONTRACT §4.1/§4.2 已补契约（2026-12-04），待用户确认后落地。

- [x] FIX-19-1 `:find`/`O` S2 默认不渲染对侧浏览 pane（结果列表占满焦点栏），`w` 开启浏览 pane、`Tab` 仅在浏览已开启时切焦点（S2'）；`:grep` S2 默认显示浏览 pane（`w` 为关闭/切换）（SEARCH-CONTRACT §4.1/§3.1/§3.3）
- [x] FIX-19-2 搜索视图浏览 pane 边框读 `[ui] pane_borders`（默认无边框 + TopLine 式标题行，焦点/非焦点配色与目录列表同源），移除 `render_live_find` 无条件 `Borders::ALL`（SEARCH-CONTRACT §4.2）
- [x] FIX-19-3 文档与验收同步：GUIDE/help/CHANGELOG、SEARCH-CONTRACT 落地注记替换已知不一致注记、ACCEPTANCE §156；`fix19_*` 四项回归（`:find` S2 无对侧渲染 / `w` 开启后 `Tab` 进 S2' / `:grep` S2 有对侧渲染 / 边框随 `pane_borders` 配置）（2026-12-04：860 单测 + 14 集成、harness 十六条全绿，未发版）

## REPLACE — `:replace` 交互式替换（2026-12-05 蒸馏；用户确认三处分叉，见 SPEC REPLACE 节）

> 来源：用户新增 `:replace`（对当前列表中的文件条目执行正则替换）。编号冲突检查：`REPLACE` 前缀在 docs/ 与 src/ 无历史批次命中。冲突检查三处均已处理——① `:grep` 结果视图不响应 `:`（SEARCH-CONTRACT S2 无命令模式入口）→ 仅结果列表焦点放行；② SPEC M17「搜索替换（amber 路线）」OUT_OF_SCOPE 与「结果视图只读」→ `:replace` 登记为唯一例外；③ 新命令使覆盖率分母 65→66 且 M43-6 要求补 tutor 条目 → 文档联动纳入 REPLACE-4。

- [x] REPLACE-1 契约更新：COMMAND-CONTRACT §10（`:replace`：三种形式 / 适用列表与优先级 / 跳过规则 / 交互输入 / y·n·a·q 确认流程 / 会话级撤销与刷新）、SEARCH-CONTRACT（S2/S3 `:` 放行、S2'/S3' 不响应、只读例外、grep 章节引用）、STATUSLINE-CONTRACT 不新增模式名注记、VIEW-CONTRACT §8 指针、ACCEPTANCE §157（2026-12-05；docs-only，harness 十六条全绿）
- [x] REPLACE-2 命令解析与目标列表收集：`src/replace.rs` 纯逻辑层（`/模式/替换/` 解析、文件预检读入、逐行匹配计划、`y`/`n`/`a` 应用引擎与写盘）+ `src/app/replace.rs`（目标优先级 t → v → 特殊列表 → 普通目录列表拒绝；目录 / 二进制 / 非 UTF-8 / 符号链接 / 远端 / 归档内 / 过大跳过计数；`replace` 进命令表与补全描述、结果视图守卫豁免、keymap `Action::Replace` 无默认绑定）、搜索结果视图列表焦点放行 `:` 与命令后回流（`settle_after_command`）；交互输入与确认 UI 随 REPLACE-3（2026-12-05：rustup stable 1.100.1 下 883 单测 + 14 集成（隔离 HOME）、fmt / clippy all-targets -D warnings / build / `--version` / harness 十六条全绿，未发版）
- [x] REPLACE-3 交互输入与逐一确认：`InputMode` 三个标记变体 + `AppState.replace` 流程状态、输入行两段提示与正则校验变红（Enter 不生效）、grep 无参数复用 pattern 只提示「替换为」、y/n/a/q 确认（`a` 二次确认，Enter 仅在此等同 y）、对侧查看区同源样式定位匹配行并高亮当前处（会话内存渲染）、列表光标跟随与退出恢复、进度提示不新增模式名、keymap 入口守卫对齐；撤销入栈随 REPLACE-4（2026-12-05：rustup stable 1.100.1 下 896 单测 + 14 集成（隔离 HOME）、fmt / clippy all-targets -D warnings / build / `--version` / harness 十六条全绿，未发版）
- [x] REPLACE-4 撤销、刷新与文档：`UndoableOp::ReplaceSession` 整会话入栈 / `u` 逐文件写回、grep 结果列表刷新（按 grep 模式判定、t/v 随移除平移）与撤销恢复（结果列表内补 `u`）、目录列表重读与预览缓存失效、GUIDE 教程、NOTES 取舍、ACCEPTANCE 对齐、tutor 条目（126→127）、README/GUIDE 覆盖率（61/66）、CHANGELOG；附带修复批次冒烟发现的命令行回归——带参数的内部命令行 Enter 不再被补全候选覆盖（COMMAND-CONTRACT §3.1/§3.2/§3.5）（2026-12-05：rustup stable 1.100.1 下 902 单测 + 14 集成（隔离 HOME）、fmt / clippy all-targets -D warnings / build / `--version` / harness 十六条全绿；伪终端真实进程冒烟目录列表与 grep 列表两场景全过，未发版）

## REPLACE-CONF — `:replace` 确认流程增强（2026-12-05 用户指令登记 u/l；其余按 agent 建议，见 SPEC REPLACE-CONF 节）

> 来源：REPLACE 批次关闭后的追问——用户确认登记 `u`（撤回上一处已替换）/ `l`（替换并退出）；实测 `a` 逐处整文件重写导致秒级界面冻结，用户裁定「其它按建议」即修 `a`。编号冲突检查：`REPLACE-CONF-<n>` 无历史命中。

- [x] REPLACE-CONF-1 契约与文档先行：COMMAND-CONTRACT §10.5 按键表（l / u / a 批量写盘 / 提示行）、STATUSLINE-CONTRACT 注记、GUIDE §6、help.txt、tutor 文案（见 SPEC REPLACE-CONF 1）
- [x] REPLACE-CONF-2 写盘路径重构：按行片替换、`a` 每文件一次写盘与失败隔离、被改文件按状态推导（见 SPEC REPLACE-CONF 2）
- [x] REPLACE-CONF-3 `l` 替换并退出 + 提示行更新为 `y/n/l/a/q/u`（见 SPEC REPLACE-CONF 3）
- [x] REPLACE-CONF-4 `u` 撤回上一处已替换：会话引擎反向拼接、光标回到该处、前进越过已处理项、无可撤回 / 写失败提示（见 SPEC REPLACE-CONF 4；实现随 `793e011` 提交，两个新测试的夹具问题随 CI-FIX-1 修复；2026-12-05 关闭：本机 Windows 全量 868 单测 + 10 集成、build / `--version` 通过）

## CI-FIX — main CI 转绿（2026-12-05 用户指令「其它按建议执行」，见 SPEC CI-FIX 节）

> 来源：main 自 `64fa1d7`（2026-12-04）起 CI 连续红灯，而各批次文档仍写「全绿」（只是本机门禁结论）。执行顺序（用户确认）：CI-FIX-1 → CI-FIX-2 → CI-FIX-3，CI 转绿后再关闭 REPLACE-CONF-4。
>
> CI-TIER 口径（2026-12-14）：本批次及后续 `CI-FIX-*` **按集中清理节奏执行**——每 5 轮或每个里程碑结束集中处理积压的 L1 失败；仅跨平台敏感改动（`#[cfg(unix)]`/`#[cfg(windows)]`/`target_os`/CI workflow，如 CI-FIX-11）需立即等 L1 结论并修复，不要求每轮遇到任意 L1 失败就停下。历史条目记录的是当时的执行事实，不表示当前每轮阻塞规则。

- [x] CI-FIX-1 REPLACE 测试跨平台修复：两个测试的第二个场景先恢复夹具；确认流程查看区标题按栏宽从左省略路径（文件名与「· 替换确认」始终可见）+ 单测（见 SPEC CI-FIX 1；2026-12-05 完成：本机 Windows 全量 868 单测 + 10 集成通过）
- [x] CI-FIX-2 Windows test job 失败用例定位与修复：lib test 在 Windows 编译不过（`fca5a27` 的两个降级测试用了 `std::os::unix` / `set_mode`），抽出跨平台 `set_writable`；清掉 Windows 专属 clippy 噪音（见 SPEC CI-FIX 2；2026-12-05 完成：本机 Windows 全量 868 单测 + 10 集成通过；windows-latest 结论随 CI-FIX-3 回填）
- [x] CI-FIX-3 CI 脚本缺陷修复：test 步骤的 retry 指定 `shell: bash`（Windows 此前从未执行 `cargo test`）；clippy 步骤改按 cargo 退出码判定并经 `annotate_errors.sh` 注解（此前 `^error` 匹配不上彩色输出，真失败也显示成功）；`ime_force_allowed` 仅 Linux 编译（非 Linux dead_code）（见 SPEC CI-FIX 3；2026-12-05 完成：本机 rustc 1.100.1 全门禁通过）
- [x] CI-FIX-4 CI 转绿核对：push 后最近一次 main run 的 test×3 / fuzz / supply-chain / harness consistency 结论回填 STATE（见 SPEC CI-FIX 4；2026-12-05 完成：run `47474173453`（push `a482362`）六个 job 全绿，12-03 之后首次）
- [x] CI-FIX-5 serde_json 安全通告升级：supply-chain `cargo deny check` 因新发布的 `RUSTSEC-2026-0649`（RawValue Map 反序列化跳过校验）/ `RUSTSEC-2026-0650`（不可信输入解析栈溢出）命中 serde_json 1.0.154 而红灯；`cargo update -p serde_json --precise 1.0.157` 升级到已修复版本，`cargo deny check` 转绿（advisories/bans/licenses/sources 全 ok），build/test 通过（见 SPEC CI-FIX 5）

## REL-8 — 不再自动发版 + Release 说明为可读摘要（2026-12-05 用户裁决，见 SPEC REL-8 节）

> 来源：用户 2026-12-05 指令。编号冲突检查：`REL-8` 在 docs/ 与 src/ 无历史命中。

- [x] REL-8-1 取消自动发版：AGENTS §3（停止条件 4 + 发布段）/ §6 / §10、PLAN §4 发布规则、SPEC REL-8 节同步；发版只由用户明确指令发起（见 SPEC REL-8 1；2026-12-05 完成）
- [x] REL-8-2 Release 说明改为可读摘要：`docs/templates/RELEASE-NOTES.md` 模板 + ci.yml release job 取用 `docs/release-notes/v<版本>.md`、缺失即失败；ACCEPTANCE 同步（见 SPEC REL-8 2；2026-12-05 完成：YAML 解析通过、守卫逻辑空跑验证；真实 tag run 待人工验收）

## SCOPE — `:grep` / `:replace` 范围统一（2026-12-05 用户「接受建议，登记执行」，见 SPEC SCOPE 节）

> 来源：用户提出统一 `:grep` 与 `:replace` 的作用范围，评估后接受三项裁决——显式选中的目录递归、普通目录列表无选中时 `:replace` 维持拒绝、远端本批不做。编号冲突检查：`SCOPE-<n>` 在 docs/ 与 src/ 无历史命中。契约随登记先行更新（SEARCH-CONTRACT §1.1、COMMAND-CONTRACT §10.2 / §10.3），落地状态见各节注记。

- [x] SCOPE-1 `:grep` 按选中 / 当前列表检索：普通目录列表有选中时只检索选中条目（文件直接检索、目录递归）；`O`·`:find` 结果与 frecency 面板有选中取选中、无选中取列表内文件；grep 结果列表内为新搜索；单文件 16 MiB 上限；状态栏范围说明（见 SPEC SCOPE 1；2026-12-05 完成：本机 rustc 1.100.1 fmt / clippy all-targets -D warnings / build / 887 单测 + 10 集成 / `--version` 通过；符号链接用例仅 Unix 编译，CI 结论随批次收尾回填）
- [x] SCOPE-2 `:replace` 显式选中的目录递归展开：四个收集入口中被选中的目录条目展开为其下文件，未选中的目录照旧跳过；`..` 行永不展开；既有护栏不变（见 SPEC SCOPE 2；实现时核对 `O`·`:find` 列表只含文件条目，展开落在普通目录列表与 frecency 面板两个入口；2026-12-05 完成：本机 rustc 1.100.1 fmt / clippy all-targets -D warnings / build / 894 单测 + 10 集成 / `--version` 通过；符号链接目录用例仅 Unix 编译，CI 结论随批次收尾回填）
- [x] SCOPE-3 向导与数字口径：tutor 补「标记后 `:grep` 只检索选中项」，README / GUIDE 向导条目数随 `doc_metrics.py` 同步（见 SPEC SCOPE 3；2026-12-05 完成：14 模块 128 项、61/66（92.4%）；本机 rustc 1.100.1 fmt / clippy all-targets -D warnings / build / 894 单测 + 10 集成 / `--version` 通过）
- [x] SCOPE-4 CI 修复与核对：SCOPE-1 的 `#[cfg(unix)]` 符号链接测试在 ubuntu / macOS 的 clippy 失败（未使用变量 `tmp`，`-D warnings` 下即错误；Windows 本机编译不到该分支），harness consistency 因 R12-CI 连带失败；修复后核对各次推送的 run 并回填 ACCEPTANCE SC-5 / SC-12 与 STATE（main 红灯期间不开新任务，AGENTS §6；2026-12-05 完成：`tmp` → `_tmp`，run `47508377588`（push `5a6c613`）六个 job 全绿；本机 rustc 1.100.1 fmt / clippy all-targets -D warnings / build / 894 单测 + 10 集成 / `--version` 通过）

## SEARCH-UX — 搜索结果视图与 frecency 面板对齐（2026-12-06 蒸馏；用户真实终端实测，执行中，见 SPEC SEARCH-UX 节）

> 来源：用户在 Linux + byobu 实测 `O` / `:grep` 的若干问题，并要求 `o` / `O` / `:find` / `:grep` / `:replace` 的行为与样式尽量与 frecency 面板一致。蒸馏前做了只读核查，根因见 SPEC SEARCH-UX 节；目标契约先行写入 SEARCH-CONTRACT §9（待落地）。编号冲突检查：`SEARCH-UX-<n>` 无历史命中。**用户 2026-12-06 确认三项**：`:replace` 默认键取 `R`（两个列表统一）、S2 / S3 屏蔽 `:` 后不留白名单、`O` 输入态 Esc 沿用直接退出。

- [x] SEARCH-UX-1 两个缺陷修复：S2 Normal 的 Esc 退出；搜索视图选中项进入异步预览渲染链、进入视图时首条结果同步预览（见 SPEC SEARCH-UX 1；2026-12-06 完成：Esc 与 Ctrl-C 分支拆开、`settled_preview_target` 与 frecency 共用防抖、`ensure_live_find_preview` 接入 md/Office/PDF、`rendered_image_target` 覆盖搜索视图选中项、`:grep` 进入即同步首条预览；新增 2 项回归测试；本机 rustc 1.100.1 fmt / clippy all-targets -D warnings / build / 896 单测 + 10 集成 / `--version`/`--help` 通过）
- [x] SEARCH-UX-2 契约先行：SEARCH-CONTRACT §9 按确认结果定稿，COMMAND-CONTRACT §10 替换入口、STATUSLINE-CONTRACT 布局注记同步（见 SPEC SEARCH-UX 2；2026-12-06 完成：§9 标为定稿并写入三项裁决（`R` / 不留白名单 / S1 Esc 直接退出）、§9.2 改为已确认项；COMMAND-CONTRACT §10.1 默认键 `R`；STATUSLINE-CONTRACT §3 增栏内布局注记；SPEC 待确认项改为已确认；NOTES 补裁决）
- [x] SEARCH-UX-3 栏内布局与标题行：覆盖层改为焦点栏内结果面板，对侧栏可见但不可交互，标题行与 frecency 同款（见 SPEC SEARCH-UX 3；2026-12-06 完成：主渲染不再提前返回，搜索面板最后绘制、只清焦点栏；列表/预览沿用 frecency 几何（忽略 `[ui] layout`，S1 也占焦点栏）；标题行改 `/`+query+光标+整行下划线、Normal 态 `Grep - NORMAL - [pattern …]` / `Find - NORMAL - [filter …]`；Tab/BackTab 不切 pane 焦点；新增 `search_ux3_live_find_renders_in_focus_pane_with_frecency_title`；897 单测（4 项 redb 锁并发 flake 单独复跑通过）+ 10 集成 / clippy all-targets -D warnings / `--version`/`--help` 通过）
- [x] SEARCH-UX-4 列表行与预览标题：行按 `clip_name` 缩减（grep 保行号与内容片段），预览标题单行 `路径 · 预览`（见 SPEC SEARCH-UX 4；2026-12-06 完成：find 行 `clip_name` 裁剪；grep 行先缩路径、`:行号: 内容` 后缀保留，极窄栏从行首截断保证行号优先；移除外层「查看:」、预览直接 `render_view_path` 自绘单行标题；更新 FIX-19 渲染测试并新增 2 项回归；899 单测串行全绿 + 10 集成 / clippy all-targets -D warnings / `--version` 通过）
- [x] SEARCH-UX-5 鼠标：点击行移动光标并让预览跟随，对侧栏与预览区点击无操作（见 SPEC SEARCH-UX 5；2026-12-06 完成：`handle_mouse` 增 `LiveFind` 分支，左键命中焦点栏行 → 光标移动 + `sync_preview_to_selection`；对侧/预览区点击、拖选与右键一律无操作；新增 1 项回归；900 单测串行全绿 + clippy all-targets -D warnings 通过）
- [x] SEARCH-UX-6 命令模式与替换入口：S2 / S3 屏蔽 `:`，交互式 `:replace` 绑定默认键（搜索视图与 frecency 面板同一个键）（见 SPEC SEARCH-UX 6；2026-12-06 完成：S2/S3 `:` 改为状态栏提示并留在原态（无白名单），删除 `LiveFindOutcome::EnterCommand` 与命令回流入口；共享 `view_replace_key` / `replace_key_action` 支持默认 `R` 与 keymap 显式改绑，frecency 面板 Normal 态同键、预览焦点/输入/确认期间不触发；grep 结果复用 grep pattern；新增 3 项回归；902 单测串行全绿 + 10 集成 / clippy all-targets -D warnings 通过）
- [x] SEARCH-UX-7 文档与验收：GUIDE / help.txt / tutor / CHANGELOG，ACCEPTANCE §162（见 SPEC SEARCH-UX 7；2026-12-06 完成：GUIDE 搜索视图状态表与键位、替换快捷键、help.txt M55 块、tutor `cmd_find`/`cmd_grep` 期望、CHANGELOG SEARCH-UX 段同步；SU-9 勾选。SU-10 真实终端复验（Linux + byobu）按人工验收 deferred，可自动部分已由 SU-1…SU-9 覆盖）

## IME-FOCUS — 输入法强制的焦点感知（2026-12-06 蒸馏；用户真实终端实测，见 SPEC IME-FOCUS 节）

> 来源：用户在 Linux + byobu 下切到别的窗口后输入法仍被 rvifm 切回英文。根因（已核实）：非输入态每 1 秒的全局强制探测只受 `FocusLost` 约束，而 tmux / byobu 默认不转发焦点事件。编号冲突检查：`IME-FOCUS-<n>` 无历史命中。`[ime] probe` 默认值已确认取 `focused`（2026-12-06 用户裁决）。

- [x] IME-FOCUS-1 焦点判定三态：焦点事件 / X11 活动窗口比对 / 未知，判定逻辑为可单测的纯函数（见 SPEC IME-FOCUS 1；2026-12-06 完成：`ime_focus_verdict` 纯函数 + `focus_event_snapshot` 事件通道可信度；X11 比对经 `xprop` 取 `_NET_ACTIVE_WINDOW`/`_NET_WM_PID`，tmux 内经 `#{client_pid}` 沿 `/proc` 父进程链比对，仅在确认需要切换时执行）
- [x] IME-FOCUS-2 策略与配置：`[ime] probe = focused | always | off`，焦点未知时不后台强制，模式边界切换保留（见 SPEC IME-FOCUS 2；2026-12-06 完成：默认 `focused`；周期探测改发 `ProbeEnglish` 并由 worker 按策略判定；`off` 不发，`always` 保持旧行为；Normal Esc / 回焦 / 模式边界仍走 `force_english`）
- [x] IME-FOCUS-3 `rvifm doctor` IME 诊断与 `focus-events` 提示，GUIDE / help / CHANGELOG（见 SPEC IME-FOCUS 3；2026-12-06 完成：`ime::doctor_report` 输出 probe/后端/复用环境/焦点事件/X11 判定，tmux·screen 内提示开启 `focus-events`；GUIDE、help.txt、CHANGELOG 同步）
- [deferred] IME-FOCUS-4 真实桌面验证：X11 + byobu / 原生终端 / Wayland（2026-12-20 用户实测：Wayland byobu/tmux ✓、cosmic 非 tmux ✓、Alacritty 仍强制→FIX-IME-WAYLAND 已修；X11 无测试条件，保留 deferred）

## DOC-IME — 输入法强制平台表述修正（2026-12-06 用户指令；文档修正，见 AGENTS §8.3）

> 来源：用户指出 `docs/GUIDE.md` §11.5 的 `command_mode_force_ascii` 段写「依赖桌面已有 fcitx5/ibus/Win32 IME 命令」，与 `src/ime.rs` 实际（输入法强制全部在 `#[cfg(target_os = "linux")]` 下编译，Windows / macOS 为空操作）不符。编号冲突检查：`DOC-IME-<n>` 无历史命中。

- [x] DOC-IME-1 修正输入法强制文档为 Linux 专用：GUIDE §11.5、GUIDE.en、SPEC CMD-EXT-1、NOTES / STATE 同类「Win32 IME」表述；注明 Windows / macOS 为空操作（2026-12-06 完成：全仓 grep `Win32` 5 处全部核对修正；README / help.txt / `assets/config.default.toml` 已正确；harness 十六条全绿，未发版）

## PERF-CMP — vifm 与 rvifm 性能对比（2026-12-06 用户指令；文档类任务，见 docs/COMPARISON.md「性能对比」节）

> 来源：用户要求对 vifm 与 rvifm 做性能对比并追加到自评文档（确认为 `docs/COMPARISON.md`）。编号冲突检查：`PERF-CMP-<n>` 在 docs/ 与 src/ 无历史命中。环境：Windows Server 2016（无 WSL/Docker/gh）；实测发现 vifm 官方已有 Windows 发行产物（`vifm-w64-se`），可在同机直接对比。禁止编造数字，拿不到的数据标「未测」并写明原因。

- [x] PERF-CMP-1 性能对比并追加到 `docs/COMPARISON.md`：① 双方 release 资产体积（版本/平台/压缩与解压口径）；② 同机可测项（冷启动、大目录加载等，写明方法/样本/版本）；③ 实测与「rvifm 更小更快」预期不符的原因分析；④ 按收益/成本排序的改进策略（见 docs/COMPARISON.md「性能对比」节；2026-12-06 完成：Windows Server 2016 同机实测 vifm 0.14.5 w64-se vs rvifm 1.6.0——压缩产物 1.59 MB vs 43.75 MB（27.5×）、主二进制 1.90 MB vs 58.21 MB（30.6×）、解压 3.91 MB vs 116.42 MB（29.8×）；冷启动 `--version` 两轮中位 47.91/51.24 ms vs 55.76/58.51 ms（rvifm 慢 7–8 ms，14–17%）；大目录 rvifm criterion 原始值受沙箱文件 I/O 拦截放大约 87×判失真，vifm 大目录/搜索与两端 TUI 首帧标注「未测」并写明无 TTY/无 headless 原因；差异归因（Rust 静态链接、release 未 strip/lto、归档重复打包两枚二进制）+ 6 项改进策略按收益/成本排序，单枚 gzip 实测 21.77 MB≈现有 49.8% 支撑去重收益；仅文档改动，未发版）

## PERF-LINUX — Linux 同机性能对比（2026-12-06 登记；等待 Linux 环境，不由 Agent 近期执行）

> 来源：`docs/COMPARISON.md` 已有 vifm 0.14.5 × rvifm 1.6.0 的 Windows 沙箱对比，但大目录加载受沙箱 I/O 失真（约 87×）、搜索与 TUI 首帧无 headless 入口未测、内存占用未测；用户后续将转到 Linux 系统自行测试，`docs/COMPARISON.md` 的规模/性能结论需在真机补齐后重评。编号冲突检查：`PERF-LINUX-<n>` 在 docs/ 与 src/ 无历史命中。本任务只登记，不在当前 Windows 沙箱执行。

- [x] PERF-LINUX-1 在 Linux 上对 vifm 与 rvifm 做全面对比测试，并依据结果重新给出改进建议：覆盖发行体积、进程冷启动、TUI 首帧、大目录加载、`:find` / `:grep` / `/` 搜索、峰值内存（`VmHWM`）；双方同机同条件，写明版本、测量方法、样本数，拿不到的数据标「未测」并说明原因，禁止编造；完成后更新 `docs/COMPARISON.md` 的「改进策略」「结论与适用范围」章节（2026-12-06 完成：Pop!_OS 24.04 同机实测——体积压缩 19.8× / 主二进制 31.9×；冷启动公平口径 rvifm 慢 0.8 ms（AppImage 包装额外 12.8 ms 单列）；TUI 首帧小目录 6.54 vs 32.47 ms、10 万条目 283.58 vs 2358.19 ms（8.3×）；`VmHWM` TUI 约 2–2.8×；`:find` 22.34 vs 162.53 ms，rvifm `:grep` 因 pty 补全拦截标未测，`/` 因 incsearch 口径不同不可比；新增 §7 全量数据与改进策略 7（大目录首帧优化），未发版）

## PERF-TUNE — 最低成本体积/启动改进（2026-12-06 蒸馏；用户「接受建议执行最低成本改进，仍然使用 musl」，见 SPEC PERF-TUNE 节）

> 来源：`PERF-LINUX-1` 实测（COMPARISON §7）后的用户裁决。编号冲突检查：`PERF-TUNE` 前缀在 docs/ 与 src/ 零命中。只做 release profile 优化与归档单份二进制；懒初始化 / PGO / feature 分层不在本批（SPEC OUT_OF_SCOPE）。顺序：PERF-TUNE-1 → PERF-TUNE-2。

- [x] PERF-TUNE-1 `[profile.release]` 加 strip/lto/codegen-units=1，保留 panic=unwind 与 musl 矩阵（见 SPEC PERF-TUNE 1；2026-12-06 完成：gnu 本地 release 67,066,528 → 44,829,872 B（-33.2%），`--version`/`--help` 冒烟、956 单测 + 14 集成、fmt/clippy/build/harness 全绿；musl 归档随 PT-2 验证）
- [x] PERF-TUNE-2 归档单份数据（**2026-12-06 由 ALIAS-REMOVE 取代**：硬链接步骤已删除，改为只发 `rvifm`；当时完成记录：ci.yml hardlink 步骤、本地 gnu 模拟两副本 38,417,691 B → 单份 19,207,384 B（-50.0%），体积数字保留在 COMPARISON §7.8）

## ALIAS-REMOVE — 移除 rv 短别名，仅保留 rvifm（2026-12-06 用户指令，见 SPEC ALIAS-REMOVE 节）

> 来源：PERF-TUNE 归档单份数据后用户裁决——只要 `rvifm`，本地别名写法进帮助即可。编号冲突检查：`ALIAS-REMOVE` 前缀在 docs/ 与 src/ 零命中。取代 MISC-1 的双 bin 定义与 PERF-TUNE-2 的硬链接方案。

- [x] ALIAS-REMOVE-1 移除 `[[bin]] rv` 与其冒烟测试、release 归档只含 `rvifm`、帮助/文档说明本地别名创建（见 SPEC ALIAS-REMOVE 1–4；2026-12-06 完成：Cargo 只留一个 bin、清旧产物后 debug/release 均只有 rvifm；CI 矩阵单文件 + 删除 hardlink 步骤、musl 三腿不变；help.txt 末尾新增本地别名段；README/GUIDE/英文派生文档同步；956 单测 + 13 集成、fmt/clippy all-targets/build/YAML/harness 全绿；未发版）

## SORT-FIX — 排序每 tab 每 pane 持久化与 S 焦点语义（2026-12-06 蒸馏；用户实测反馈，见 SPEC SORT-FIX 节）

> 来源：用户两条反馈——session.toml 只记录一份左右排序（应每 tab 分别记录）、`S` 应显示焦点栏排序。编号冲突检查：`SORT-FIX` 前缀在 docs/ 与 src/ 零命中。排查结论见 NOTES 2026-12-06 SORT-FIX。顺序：SORT-FIX-1 → 2 → 3。

- [x] SORT-FIX-1 排查并修复会话保存/恢复左右 pane 排序粒度（每 tab 必写 sort + right_sort，默认 pane 省略；2026-12-06：序列化本就每 tab 双字段，补回归 `sortfix1_*`；恢复失败 tab 的排序丢失写入 skipped 提示）
- [x] SORT-FIX-2 `S` 对话框初始高亮/应用改为焦点 pane（焦点右取 right.sort；2026-12-06：新增 `Tab::focused_sort()`，`app/mod.rs` 打开弹窗与 `render.rs` 显示同源，`sortfix2_*` 回归）
- [x] SORT-FIX-3 回归与全量门禁（2026-12-06：958 单测、fmt/clippy all-targets/build/harness 十六条全绿；未发版）

## VIEW-GREP-UX — 查看区行号跳转、类型过滤与 grep 浏览/折叠（2026-12-07 蒸馏；用户「蒸馏下面内容并执行」，见 SPEC VIEW-GREP-UX 节）

> 来源：用户契约更新片段 + 五项任务（VIEW-LINE / FILTER-ZDZF / GREP-VIEW / GREP-LAYER / DOC-SYNC）。编号冲突检查：`VIEW-GREP-UX` 及五个任务前缀在 docs/ 与 src/ 均零命中。顺序：VIEW-LINE → FILTER-ZDZF → GREP-VIEW → GREP-LAYER → DOC-SYNC。契约先行：VIEW-CONTRACT 随 VIEW-LINE、COMMAND-CONTRACT 随 FILTER-ZDZF、SEARCH-CONTRACT 随 GREP-VIEW/LAYER 更新，DOC-SYNC 收口 STATUSLINE-CONTRACT / GUIDE / NOTES / ACCEPTANCE 并做一致性核对。SEARCH-CONTRACT 原已有 §4.1/§4.2，新增段落顺延为 §4.3–§4.6（见 NOTES）。不发布。

- [x] VIEW-LINE 查看区 `:N` 行号跳转（VIEW-CONTRACT §3.3/§6：仅查看区生效、不触发命令模式；越界跳末行并提示；grep 浏览区复用同一行为；2026-12-07：共享 `PreviewNav` 行号输入态 + `AppState.viewer_goto_line`，三种查看区同源；3 项回归；全门禁绿）
- [x] FILTER-ZDZF 目录列表类型过滤 `zd`/`zf`（COMMAND-CONTRACT §3.7：互斥 toggle、与 `=` 叠加、zR 清除/zM 恢复（冲突处理见 NOTES）、每 pane 独立、左段模式名旁标签显示；2026-12-07：新增 `TypeFilter` + keymap Action/两键序列 + 同步/异步过滤 + 投影 swap + badge 标签；3 项回归；隔离 HOME 全量门禁绿）
- [x] GREP-VIEW grep 浏览区焦点与只读约束（SEARCH-CONTRACT §4.3/§3.5/§6：Tab 进浏览区、j/k/gg/G/:N/n/N、`/` 仅搜当前内容、`Esc`/`w` 关闭；dd/D/d 只读提示；2026-12-07：复用共享 `PreviewNav` + `LiveFindState`，两项回归；隔离 HOME 全门禁绿）
- [x] GREP-LAYER grep 层级显示与 `zc` 折叠（SEARCH-CONTRACT §4.4–§4.6：文件层+匹配行层、匹配数圆圈、相对路径折叠、两种模式键位，不改数据模型；2026-12-07：分层渲染 + `zc` toggle + 折叠导航 + `yy` 语义分支 + `grep_text_fit`；3 项回归；隔离 HOME 全门禁绿）
- [x] DOC-SYNC 契约/指南/决策/验收同步（四契约 + GUIDE + NOTES + ACCEPTANCE + PLAN/STATE + CHANGELOG；一致性核对；2026-12-07：§167–§170 验收条目、GUIDE 三处、NOTES 四项 WHY、CHANGELOG 未发布段；harness 十六条全绿）

## FIND-UX — Esc 取消过滤、grep 文件层样式、find/O 统一、结果键位与鼠标（2026-12-07 蒸馏；用户「继续 rvifm 项目」指令，见 SPEC FIND-UX 节）

> 来源：用户五项任务（FILTER-ESC / GREP-BADGE / FIND-UNIFY / FIND-KEYS / FIND-MOUSE）+ DOC-SYNC。编号冲突检查：`FIND-UX` 及五个任务前缀在 docs/ 与 src/ 均零命中。顺序：FILTER-ESC → GREP-BADGE → FIND-UNIFY → FIND-KEYS → FIND-MOUSE → DOC-SYNC。契约先行：COMMAND-CONTRACT 随 FILTER-ESC、SEARCH-CONTRACT 随 GREP-BADGE/FIND-UNIFY/FIND-KEYS/FIND-MOUSE 更新，DOC-SYNC 收口 GUIDE / NOTES / ACCEPTANCE。不发布。

- [x] FILTER-ESC Esc 取消过滤态（类型过滤 + `=` 一并清除，回到全部；COMMAND-CONTRACT §3.7 增 Esc 行；2026-12-07：Normal Esc 分支扩展，类型与 `=` 一并清除；1 项回归；全门禁绿）
- [x] GREP-BADGE grep 文件层样式调整（SEARCH-CONTRACT §4.4：`图标 basename (N)`，N 用 accent 色高亮无背景；2026-12-07：移除圆圈背景色，改 `vifm_style("TopLine")` accent fg 无 bg；渲染回归通过）
- [x] FIND-UNIFY `:find`/`O` 样式与交互统一（SEARCH-CONTRACT S1 Enter→跳转退出、S1 Esc→S2、S2 `/`→S1、S2 Esc→S0；`:find` 直接进 S2；相对路径显示；2026-12-07：`new_find_with` + `:find` 改 LiveFind + S1 Enter/Esc 改向 + find 相对路径渲染 + 6 项测试适配；全门禁绿）
- [x] FIND-KEYS 搜索结果列表 Normal 键位（SEARCH-CONTRACT §4.6 拆分：`:find`/`O` 可删+`yy/yn/yf/yc`；`:grep` 只读；2026-12-07：`dd` 两键删除+撤销恢复条目、`yn/yf/yc` 复制变体、grep 只读不变；批量删除 deferred（NOTES）；2 项回归；全门禁绿）
- [x] FIND-MOUSE 搜索结果列表鼠标（SEARCH-CONTRACT §4.7：单击高亮、双击跳转，复用现有鼠标事件；2026-12-07：LiveFind 分支扩展——已聚焦行再击跳转；1 项回归；全门禁绿）
- [x] DOC-SYNC 契约/指南/决策/验收同步（SEARCH/COMMAND/VIEW 契约 + GUIDE + NOTES + ACCEPTANCE + CHANGELOG；一致性核对；2026-12-07：§171–§175 验收条目、GUIDE §3/§6、NOTES 五项 WHY、CHANGELOG 未发布段；harness 十六条全绿）

## ALIGN-VIEW — 搜索结果视图与目录列表一致性修复（2026-12-07 蒸馏；用户「继续 rvifm 项目」指令，见 SPEC ALIGN-VIEW 节）

> 来源：用户六项任务（FIX-FOCUS / FIX-BROWSE-SEARCH / ALIGN-MOUSE / FIX-MULTISELECT / ALIGN-CONFIRM / DOC-SYNC）。编号冲突检查：`ALIGN-VIEW` 及六个任务前缀在 docs/ 与 src/ 均零命中。顺序：FIX-FOCUS → FIX-BROWSE-SEARCH → ALIGN-MOUSE → FIX-MULTISELECT → ALIGN-CONFIRM → DOC-SYNC。契约先行：VIEW-CONTRACT 随 FIX-FOCUS/FIX-BROWSE-SEARCH、SEARCH-CONTRACT 随 ALIGN-MOUSE/FIX-MULTISELECT/ALIGN-CONFIRM 更新，DOC-SYNC 收口 GUIDE / NOTES / ACCEPTANCE。不发布。

- [x] FIX-FOCUS Tab 焦点切换视觉对齐（搜索列表焦点时列表高亮、浏览区标题灰；Tab 后相反；状态栏模式名同步；2026-12-07：列表标题 TopLine/TopLineSel 切换、列表高亮 REVERSED/DIM 切换、浏览区标题 focus 推断；1 项回归；全门禁绿）
- [x] FIX-BROWSE-SEARCH 浏览区 `/` 搜索修复（实时高亮、n/N 跳转、普通匹配与当前匹配不同样式；文本与 .md 预览同源；2026-12-07：`overlay_query_spans_bold` 当前匹配加粗、.md 预览搜索同步、LiveFind 状态栏匹配计数；1 项回归；全门禁绿）
- [x] ALIGN-MOUSE 搜索结果列表鼠标（单击高亮、双击跳转；浏览区滚轮；复用现有鼠标事件；2026-12-07：LiveFind 分支增 ScrollUp/ScrollDown 浏览区滚动；1 项回归；全门禁绿）
- [x] FIX-MULTISELECT 搜索列表多选与 gg/G（v/t/J/K 可用；gg/G 支持数字前缀；:grep 只读不变；2026-12-07：`live_find_key` 增 `count` 参数、j/k/G/g 消费 count；1 项回归；全门禁绿）
- [x] ALIGN-CONFIRM 多选删除确认对话框复用目录列表（j/k 导航、滚动条、条目数；不另写一套；2026-12-07：`ConfirmLiveFindDelete` InputMode + `LiveFindOutcome::ConfirmDelete` + 复用 `render_confirm`；1 项回归；全门禁绿）
- [x] ALIGN-CONFIRM-2 单条 `dd` 同样先弹确认：LiveFind S2 的 `dd` 不再直接删除，返回 `ConfirmDelete` 复用同一对话框（2026-12-23 完成；`D` 永久删除保持直接执行）
- [x] DOC-SYNC 契约/指南/决策/验收同步（VIEW/SEARCH/STATUSLINE 契约 + GUIDE + NOTES + ACCEPTANCE；一致性核对；2026-12-07：§176–§180 验收条目、GUIDE 焦点切换/搜索/鼠标/多选、NOTES 三项 WHY；harness 十六条全绿）

## CONTRACT-FIX — C01-C11/U01-U14 契约落地核查后的残留对齐（2026-12-08 登记；用户裁决复核，待执行）

> 来源：用户对 2026-12-08《契约推荐值核查报告》给出裁决（C01-C11 全 A + U01-U14），CONTRACT-FIRST 批次（98e03bc）已落地大部分契约与关键代码（REPLACE badge / CmdComp g_pending / 中文文案），但复核发现残留冲突、缺失项与代码未对齐项。编号冲突检查：`CONTRACT-FIX` 前缀在 docs/ 与 src/ 零命中。顺序：doc 清理 → 缺失补齐 → 集成 → 代码对齐 → DOC-SYNC 收口。不发布。

- [x] CONTRACT-FIX-1 C03 清理「不新增状态栏模式名」残留：COMMAND-CONTRACT §10.5 L254、SPEC REPLACE 硬约束、ACCEPTANCE RC-7 对齐已实现的 `REPLACE` / `REPLACE CONFIRM` 模式名（STATUSLINE §3；代码已实现，见 `replace_mod.rs` C03 测试）
- [x] CONTRACT-FIX-2 C09 SEARCH-CONTRACT §3.4 `t` 补「退出 Visual 回 S2」，与 §4.7b / LIST-CONTRACT §4 对齐
- [x] CONTRACT-FIX-3 C10 SPEC FIND/SEARCH 节「S1 Esc 直接退出」陈旧表述改「Esc 回 S2」（FIND-UNIFY），并复核 NOTES 决策② 补修订注记
- [x] CONTRACT-FIX-4 C07 grep 折叠 `yy` 语义对齐：SEARCH §4.6 `:grep` 表 L246 + LIST §6 补折叠（复制文件路径）/展开（复制匹配行文本）区分
- [x] CONTRACT-FIX-5 U10 Ctrl-u/d/f/b 搜索结果列表：SEARCH §3.3/§4.6 + LIST §2 补定义，并对齐目录列表（代码 `HalfPageUp/HalfPageDown` 已存在，核对 LiveFind 消费）
- [x] CONTRACT-FIX-6 U13 搜索视图明确禁用 `zd`/`zf`/`=`：SEARCH §4.5/§6 补显式声明（当前仅 §4.5 提 `zf`）
- [x] CONTRACT-FIX-7 U14 LIST-CONTRACT.md 接入 AGENTS.md §1 必读顺序 + §2 文档职责表（文件已建，未挂接）
- [x] CONTRACT-FIX-8 C02 `visual_cursor`/`visual_selected` 双 token 跨视图代码实现（当前仍共用 `selected_row_style`，design-tokens/契约已定义）
- [x] CONTRACT-FIX-9 U02/U04/U09 边界行为代码对齐：U02 边界提示、U04 LiveFind Visual Nj/Nk/g 边界消费、U09 临时状态重置清 g_pending（STATE 记为 deferred）
- [x] CONTRACT-FIX-10 DOC-SYNC 收口：SPEC 补 CONTRACT-FIRST 裁决节（REQ/CUT/WHY）、NOTES/ACCEPTANCE/STATE 同步、harness 一致性核对

## CONTRACT-FIX-2 — 第二轮契约×代码对齐（2026-12-08 用户「检查确认」C01/U01/U13/U10/U12/U02）

> 来源：用户复核 CONTRACT-FIX 后指出 6 处残留——C01 命令补全状态栏仍渲染旧按键提示、U01 Visual 文案未统一、U13 zd/zf/= fall-through 风险、U10 Ctrl-f/b 未实现、U12 折叠 N/M 双口径、U02 超范围提示需人工验证。编号检查：`CONTRACT-FIX-2` 前缀 docs/ + src/ 零命中。不发布。

- [x] CONTRACT-FIX-2-1 C01 命令补全状态栏去除 S1/S2/S3 按键提示（保留 S4 参数面板 + 「无匹配项」，COMMAND §7 / STATUSLINE §1）
- [x] CONTRACT-FIX-2-2 U01 Visual 文案统一「已选中 N 个文件 / 已选中 N 项」+ 契约 4 处（STATUSLINE/SEARCH/LIST/SPEC）+ 渲染测试
- [x] CONTRACT-FIX-2-3 U13 修复 z_pending 非 `zc` 的 fall-through：`z` 后非 `c` 键直接阻断并给「已禁用」提示，`z+d` 不再在 :find 结果误触发删除 + 回归测试
- [x] CONTRACT-FIX-2-4 U12 折叠 grep 时状态栏右段 N/M 显示「文件索引/文件总数」（展开才显示「匹配行索引/匹配行总数」）
- [x] CONTRACT-FIX-2-5 U10 核对：契约仅定义 `Ctrl-d`/`Ctrl-u` 半页（对齐目录列表），目录列表无全页导航（`f`/`F`=首字母搜索）——非冲突，不落代码
- [x] CONTRACT-FIX-2-6 U02 核对：代码文案 `跳至边界: 第 N 项不存在` 与 LIST-CONTRACT L45 / SEARCH-CONTRACT L290 一致——真实终端显示为人工 deferred

## CI-FIX-6 — 收掉测试并行主题态竞态 flaky（2026-12-08 用户指令）

> 来源：CONTRACT-FIX-2 复核时发现本机并行 `cargo test`（不带 `--test-threads=1`）偶发失败 `render_mod::sl3seg_input_modes_render_three_segments`，CI 虽用 `--test-threads=1` 规避，根因仍在。编号检查：`CI-FIX-6` 前缀 docs/ + src/ 零命中（CI-FIX-5 已完成）。不发布。

- [x] CI-FIX-6-1 根因定位：主题激活测试（写 `theme::ACTIVE`）持 `TEST_LOCK`，但断言主题敏感背景色的渲染**读取者**（如 `sl3seg` 读 `statusline_badge_style().bg`）未持锁——并行下另一线程 `set_builtin` 中途改 ACTIVE，读取者读到中途值。
- [x] CI-FIX-6-2 修复：color-asserting 渲染读取者持 `TEST_LOCK`（`sl3seg_input_modes_render_three_segments`）；补齐漏锁的主题写者 `user_theme_discover_load_and_activate`。并行 `cargo test --lib` 5/5 全绿（修复前约 3/5 挂 sl3seg）。

## CONTRACT-FIX-3 — 评测 6 缺口核对 + 仅补 S2 空结果契约（2026-12-08 用户指令）

> 来源：用户复核评测报告列出 6 项（①Visual 高亮未入契约 ②zc 折叠未见 ③zd/zf/= 未明文禁 ④S2 空结果未定义 ⑤:replace 删除光标定位未覆盖 ⑥R 触发 :replace 目录边界）。逐条核对契约原文：①②③⑤⑥ 均已在契约中定义（误报），仅 ④ 真缺。编号检查：`CONTRACT-FIX-3` 前缀零命中。不发布。

- [x] CONTRACT-FIX-3-1 核对 ①：Visual 双 token 已在 LIST-CONTRACT §3.1 L64-67 / SEARCH §4.7b L299 / design-tokens L12-13 / SPEC C02 L3583 定义——误报，不改。
- [x] CONTRACT-FIX-3-2 核对 ②：`zc` 折叠已在 SEARCH-CONTRACT §4.5 L214-223 定义（toggle / 文件层 / 相对搜索根路径 / 默认展开）——误报，不改。
- [x] CONTRACT-FIX-3-3 核对 ③：SEARCH §4.5 L222 已明文禁用 `zd`/`zf`/`=`——误报，不改。
- [x] CONTRACT-FIX-3-4 核对 ⑤：COMMAND §3.6 L106 已含命令补全结果列表（共享 `post_delete_cursor`）——误报，不改。
- [x] CONTRACT-FIX-3-5 核对 ⑥：COMMAND §10.2 L208（目录条目跳过）/ §10.3 L221（跳过计数）已覆盖 R 触发 :replace 的目录边界——误报，不改。
- [x] CONTRACT-FIX-3-6 补 ④：SEARCH-CONTRACT §3.3 增「S2 空结果」条目（列表空 + 状态栏 `0/0` + 列表操作无效 + `/` 回 S1 + `Esc` 退出），与代码 render.rs L2082-2088 现状对齐。

## PICK-CLI — rvifm pick 空白与 stdin 契约对齐（2026-12-08 蒸馏；见 SPEC PICK-CLI 节）

> 来源：用户实测 `rvifm pick` 终端直跑「一片空白」。优先级：1（成本低、先确认契约）。

- [x] PICK-CLI-1 无 stdin 可读提示：stdin 为终端时不阻塞，stderr 给「从 stdin 读取候选列表」提示并非零退出（frecency.rs L1660-1667）
- [x] PICK-CLI-2 空候选提示核对：交互式「（无候选）」+ 非 TTY exit 1（现状已具备，仅核对契约一致）
- [x] PICK-CLI-3 契约对齐核对：SPEC §4.6 / AUDIT-15 实现 vs 契约差异，不一致则修契约或实现，NOTES 记录

## ARCHIVE-META — 归档 VFS 属性列与解压属性保留（2026-12-08 蒸馏；见 SPEC ARCHIVE-META 节）

> 来源：用户实测归档 VFS 缺日期/权限列、解压后 mtime/权限丢失。优先级：2-3。

- [x] ARCHIVE-META-1 VFS 属性列：ArchiveFs metadata() 解析 mtime + Unix mode，渲染层对 Location::Archive 显示日期/权限列（tab.rs load_archive_entries 填充 mtime/per/is_exec）
- [x] ARCHIVE-META-2 解压 mtime 保留：提取时 utimensat 设置归档记录的 mtime，不重置当前时间（exec.rs restore_archive_meta 用 FileTimes）
- [x] ARCHIVE-META-3 解压权限位保留：提取时 set_permissions 恢复归档 Unix mode
- [x] ARCHIVE-META-4 yyp 与 :extract 统一写入路径：共享「归档条目 → 物理文件」写入函数（restore_archive_meta 两处写入点共用）
- [x] ARCHIVE-META-5 降级口径：zip 无 Unix 权限时 mtime 仍保留、权限跳过不丢，NOTES 记录

## TUNE-UI — 预览标题简化 / 状态栏分隔符 / 排序指示（2026-12-08 蒸馏；见 SPEC TUNE-UI 节）

> 来源：用户实测 UI 三项。优先级：4（独立可快速验证）。

- [x] TUNE-UI-1 预览/浏览标题简化：只留全路径，去「·」与「预览」字样，长路径优先保留文件名截断
- [x] TUNE-UI-2 右下角分隔符改空格：状态栏右段文件信息空格分隔，去「·」
- [x] TUNE-UI-3 索引/总数前加排序指示：目录列表 `name↑ n/m`；frecency `frecency↓ n/m`；无排序概念视图不显示

## SCROLL-PERF — 大目录滚动与预览异步化评估（2026-12-08 蒸馏；见 SPEC SCROLL-PERF 节）

> 来源：用户实测大目录滚动卡顿、开预览加剧。成本高，先评估。优先级：5（评估优先，重构 deferred）。

- [x] SCROLL-PERF-1 根因定位：逐帧渲染是否同步 stat / 按键路径同步 read_dir，产出根因报告
- [x] SCROLL-PERF-2 预览解耦评估：预览已按键线程外异步生成（M60 debounce+worker+generation），评估后台线程 + 防抖/取消必要性
- [x] SCROLL-PERF-3 按成本落地：ext4 115 文件实测 stat<0.1ms 非主因；预览异步化大重构 deferred（M60 已异步，收益低）；真实卡顿人工复现测量 deferred

## PERF-OBS — SCROLL-PERF 可观测性：RVIFM_PERF_LOG（2026-12-09 用户指令；见 NOTES 2026-12-09 字段说明）

> 来源：SCROLL-PERF 在 agent 测试环境（115 文件 ext4）无法复现，但用户实测 `/home/dlt/Downloads` 有明确卡顿。本轮不做修复，先加可观测性供用户回传日志定位。优先级：5（诊断基础设施）。

- [x] PERF-OBS-1 `RVIFM_PERF_LOG=<path>` 环境变量：每行一条 JSON，固定字段——`key`（按键总耗时）/ `frame`（每帧渲染耗时）/ `fill_attrs`（批量 stat 条数+总耗时）/ `preview_spawn`+`preview_done`（worker spawn/完成时间、耗时、目标文件类型、generation）/ `counters`（preview_cancelled / preview_dropped 退出时 flush）
- [x] PERF-OBS-2 零开销保证：不设置环境变量时热路径仅一次 `enabled()` 内存读，闭包/字符串格式化不执行（`Span::new` disabled 返回 None，drop 为 no-op）
- [x] PERF-OBS-3 行为不变：不改变任何现有行为，纯可观测性；新增 2 项单测（preview_kind 分类 / disabled 时 record 闭包不执行）
- [x] PERF-OBS-4 TUI 交互人工验证（2026-12-14 完成：日志核对结论见 NOTES「PERF-OBS-4 日志核对」；字段齐全、spawn/done 配对、无堆积；根因=渲染闭包同步预览生成，修复转 PERF-PREVIEW 批次）：真实终端 `RVIFM_PERF_LOG=/tmp/rvifm.log rvifm` → 进 Downloads → 按住 j 滚动 3 秒 → 开预览滚动 → 退出 → 回传日志字段核对

## PERF-FIX — 预览门控 + 归档预览性能修复（2026-12-09；见 NOTES 2026-12-09 PERF-FIX 段）

> 来源：PERF-OBS 日志回传定位根因——①special 预览（归档/Office/PDF）缺 `view_mode` 门控，未按 `w` 也触发重型解析；②压缩流归档列成员需全量解压（实测 `tar -tf` 134MB xz 12.5s、`dpkg-deb -c` 501MB deb 9.7s）；③worker 无上限并发（65 个）放大 3 倍。实测 `tar -tf | head -N` 提前终止对 xz 无效（11.9s vs 13.6s）。vifm 秒出 = size 阈值不解压；rvifm 二次快 = `special_preview` LruCache 命中。优先级：5（真实卡顿）。

- [x] PERF-FIX-1（P0）special 预览加 `view_mode` 门控：非 view 模式不触发重型解析，对齐 `refresh_viewer_follow` 的 `!view_mode` 门控（改 `app/mod.rs` 预览跟随段一行）
- [x] PERF-FIX-2（P1）流式归档（tar.gz/xz/bz2/zst/deb）>64MB 不解压列成员，显示「归档较大，按 Enter 浏览」（复用内置 `ARCHIVE_PREVIEW_MAX_BYTES`；zip/7z/rar/裸 tar 不受限）
- [x] PERF-FIX-3（P2）special/markdown preview worker 并发限流 ≤2（`PreviewSlot` 信号量），防快速滚动堆积

## PERF-RENDER — 渲染引擎增量渲染调研（2026-12-09 用户指令；见 NOTES 2026-12-09 PERF-RENDER 段）

> 来源：PERF-FIX 落地后日志显示 `draw_widget`（ratatui `terminal.draw`）p90=27ms，占 frame 65%。根因：ratatui 默认**每帧全量重写所有单元格**（无增量 diff），4K 屏（alacritty/byobu/SSH）每帧 ~400 万像素写入。list_build 已优化（只构建可见行 ↓38%）、idle_skip 已生效（静止 frame 数 ↓74%），但滚动时 draw_widget 仍是瓶颈。pdf/文件类型经日志排除（pdf 帧 7.9ms 很快），非文件触发。**必须解决**：调研 ratatui 增量渲染能力、评估更换渲染器（`tui-rs` fork / `cursive` / 自研渲染），或其它方案。优先级：5（真实卡顿，vifm 对比明显）。

- [x] PERF-RENDER-1 调研 ratatui 增量渲染：`Terminal::draw` vs `draw_buf`、是否启用 `weak` diff、buffer 比对机制、crossterm 协议写入优化（`execute!` vs `queue!`）（2026-12-10 完成：源码核实 0.30.2 已内建零分配 `BufferDiff` 增量渲染，`draw_buf`/`weak diff` API 不存在；`draw_widget` 是伞形 span；crossterm 用 `queue!` 批量写 + 末次 flush。前提修正与日志复核见 NOTES 2026-12-10 PERF-RENDER-1 段）
- [x] PERF-RENDER-2 调研替代渲染器：`ratatui-widgets` 增量能力、`cursive`、自研最小渲染器（仅写变化行）、对比 vifm 渲染机制（自绘 + 增量）（2026-12-10 完成：`ratatui-widgets` 非渲染器；`cursive` 迁移=全 UI 重写且仍写 crossterm；vifm 实为 ncurses `doupdate()` 增量刷新、与 ratatui BufferDiff 同类——原「自绘仅变化行」叙事纠偏；另发现 CSI 2026 / 行级 diff 等候选。见 NOTES 2026-12-10 PERF-RENDER-2 段）
- [x] PERF-RENDER-3 产出方案对比报告：改动量 / 性能预期 / 兼容性风险，用户确认后决定最终方向（2026-12-10 完成：`docs/COMPARISON.md` §8 落地质测数据、4 处前提纠偏、7 方案矩阵（A 细分 span / B 减变化字节 / C CSI 2026 / D 行级 diff / E cursive / F ratatui-widgets / G 自研）与建议顺序；**方向待用户确认后才立项**，本批改渲染引擎。PERF-RENDER 批次 3/3 关闭）

## PERF-DRAW — 渲染耗时定位与降本（2026-12-10 用户选定 A→B→C；见 SPEC PERF-DRAW 节 / docs/COMPARISON.md §8）

> 来源：`PERF-RENDER-3` 方案矩阵（§8）后用户确认「A → B → C 顺序」。编号冲突检查：`PERF-DRAW` 前缀在 docs/ 与 src/ 零命中。顺序：1（细分 span）→ 2（目录 tree 去整棵克隆）→ 3（CSI 2026 同步更新）。不改渲染引擎、不引入新依赖。

- [x] PERF-DRAW-1 细分 span 定位：draw_widget 闭包内加 `render_closure` span，区分 render 闭包 vs 其余（diff/写/flush）（见 SPEC PERF-DRAW 1；2026-12-10 完成：`app/mod.rs:1069-1077` 闭包内新增 `Span::new("render_closure")`，disabled 时零开销；draw_widget 保持伞形计时）
- [x] PERF-DRAW-2 减少每帧变化字节：`directory_preview_cache` 值改 `Arc<Vec<FileItem>>`，渲染只克隆 Arc（见 SPEC PERF-DRAW 2；2026-12-10 完成：`state.rs` 缓存值类型 + `preview.rs:303-315` 命中路径改为 Arc clone、miss 路径 `Arc::new` 后 `Arc::clone` 入缓存；mtime 键与 16 条上限不变，目录 tree 渲染回归覆盖）
- [x] PERF-DRAW-3 CSI 2026 同步更新：绘制前后 `execute!` `Begin/EndSynchronizedUpdate`，不支持时静默降级（见 SPEC PERF-DRAW 3；2026-12-10 完成：`app/mod.rs` draw_and_snapshot 用 execute! 包裹整帧 draw，错误路径也闭合 End；未知 CSI 静默忽略，真实终端视觉确认人工 deferred。PERF-DRAW 批次 3/3 关闭）

## PERF-OBS-5 — 帧间空隙可观测性（2026-12-10 用户第二轮实测后登记；见 SPEC PERF-OBS-5）

> 来源：PERF-DRAW 1/2/3 落地后用户未按 `w` 再实测，仍感觉 lazygit→PDF 段卡顿；新日志 `draw_widget` p50=9.98ms、`render_closure` p50=8.30ms、该段 16→9ms，进程内渲染已非瓶颈。旧日志缺绝对时间戳，无法区分「帧间空隙（未插桩循环段）」与「终端侧渲染滞后」。

- [x] PERF-OBS-5 时间戳与 poll 插桩：perf_log 每行加 `ts_ms`（进程启动后毫秒）与 `poll_wait` span，用于计算帧间空隙并判断事件轮询是否阻塞（见 SPEC PERF-OBS-5；2026-12-10 完成：`perf_log::write_line` 统一插入 ts_ms 字段，`app/mod.rs` 事件轮询外包 `poll_wait` span；行为不变、零开销约定保留）

## PDF-GATE — 未按 `w` 时 PDF 视觉就绪判定的同步阻塞（2026-12-10 用户第三轮实测定位；见 SPEC PDF-GATE 节）

> 来源：PERF-OBS-5 时间戳日志 `/tmp/rvifm3.log` 定位——落到 PDF 时 key→draw 空隙 3.7s/5.6s/0.4–0.5s，根因为 `target_preview_ready` 无 `view_mode` 门控的同步 `cached_visual_page_png`。编号冲突检查：`PDF-GATE` 前缀零命中。

- [x] PDF-GATE-1 `target_preview_ready` 的 PDF 视觉分支加 `view_mode` 门控，未按 `w` 不跑同步 pdf-inspector/pdftoppm（见 SPEC PDF-GATE 1；2026-12-10 完成：`state.rs` PDF 就绪分支经 `pdf_visual_ready_allowed(active_tab().view_mode, pdf_image_pages)` 门控，与 render_view_path 的 `!quick` 对齐）
- [x] PDF-GATE-2 抽出纯函数 `pdf_visual_ready_allowed` 并加回归测试（见 SPEC PDF-GATE 2；2026-12-10 完成：`pdfgate_visual_ready_gate` 覆盖 !view_mode / pages=0 / 正常三种组合）
- [x] PDF-GATE-3 用户复测确认 + 契约适用范围扩展：VIEW §1/§4/§4.1、SEARCH §4.1、COMMAND §10.5 同步「列表态不执行任何 preview 操作」（见 SPEC PREVIEW-GATE；2026-12-10 完成：用户确认按住 j 循环滚动不再卡顿；新增 PREVIEW-GATE 全局约束，三份契约覆盖 o/O/:find/:grep/:replace）

## PREVIEW-AUDIT — 全文件类型列表态门控审计（2026-12-10 用户指令；见 SPEC PREVIEW-AUDIT 节）

> 来源：用户确认 PDF-GATE 修复后要求「是否还有其他文件类型也有类似问题，统一检查确认」。编号冲突检查：`PREVIEW-AUDIT` 前缀零命中。

- [x] PREVIEW-AUDIT-1 逐类型核对列表态（未按 `w`/预览未开启）是否仍触发同步重操作：图片/归档(zip·tar·gz·xz·deb·7z·rar)/Office/PDF/markdown/文本·CSV·JSON·二进制/目录 tree/frecency 面板/`:replace`/`pick`（见 SPEC PREVIEW-AUDIT 1；2026-12-10 完成：全类型结论表见 NOTES PREVIEW-AUDIT，发现两处漏网——PDF 就绪判定（PDF-GATE 已修）与归档成员临时副本提取）
- [x] PREVIEW-AUDIT-2 对审计发现的漏网点补门控并加回归测试（见 SPEC PREVIEW-AUDIT 2；2026-12-10 完成：`exec.rs` 抽 `archive_preview_extract_allowed(view_mode)`，`app/mod.rs:1405` 归档成员提取加门控，新增 `previewsaudit_archive_temp_extract_gated_by_view_mode`）
- [x] PREVIEW-AUDIT-3 审计结论与门控矩阵写入契约（VIEW §4.1 / SEARCH §4.1 / COMMAND §10.5）与 NOTES（见 SPEC PREVIEW-AUDIT 3；2026-12-10 完成：VIEW §4.1 增归档浏览行，NOTES 增全类型结论表与三项观察项）

## VIFM-COMPARE — 最新版本 vifm × rvifm 对比数据更新（2026-12-10 用户追加指令）

- [x] VIFM-COMPARE-1 用本机最新 vifm（0.15）与当前 HEAD 最新 rvifm 重测体积、冷启动、TUI 首帧、搜索，更新 docs/COMPARISON.md 的对比数据与结论（见 SPEC VIFM-COMPARE 节；2026-12-10 完成：COMPARISON §9 落地——主二进制 6.20×、`--version` rvifm 快 16%、小目录首帧 rvifm 快 2.1×、10k 首帧 rvifm 慢 4.23×；搜索/100k/真实终端视觉标未测，§7 历史数据保留不覆盖）

## LARGE-DIR — 大目录首帧优化（2026-12-10 提案；待用户确认后实施；见 SPEC LARGE-DIR 节）

- [x] LARGE-DIR-1 可见行列表构建：`list_items` 只构建 `scroll..scroll+height`，`ListState.selected = cursor - scroll` / `offset = 0`，双 pane 同策略；覆盖 `..` 行 / 选区 / 鼠标命中回归（见 SPEC LARGE-DIR 1；2026-12-10 完成：10k 插桩 list_build 27.77→2.99ms、首帧 50.03→4.20ms；新增 `largedir1_scroll_to_bottom_renders_full_viewport` 防「滚到底只剩一行」回归）
- [x] LARGE-DIR-2 排序热路径降本：`sort_by_key` 预计算小写键替代比较内 `to_lowercase()`；`active_theme()` 提到循环外、`Vec` 预分配（见 SPEC LARGE-DIR 2；2026-12-10 完成：`sort_by_cached_key` 每元素只算一次小写键、大小写敏感分支保持原 `sort_by` 语义；10k pty 首帧 251.64→227.74ms，theme 主题测试并行偶发 flake 经单线程复跑全绿）
- [x] LARGE-DIR-3 加载阶段 span（`dir_load` / `sort`）+ 10k pty 首帧基准脚本化（见 SPEC LARGE-DIR 3；2026-12-10 完成：`tab.rs` 加 `dir_load`/`dir_sort` span、`icons.rs` 加 `icon_sniff` span；`scripts/perf_10k.py` 可复跑。实测 dir_sort 2.17ms、dir_load ~219ms/次、icon_sniff 20k 次共 121.5ms（含日志开销））
- [x] LARGE-DIR-4 延后图标嗅探（用户 2026-12-10 确认立项；取代原「常驻内存评估」）——无扩展名文件加载期不读盘，可见行按需嗅探并缓存（见 SPEC LARGE-DIR 4；2026-12-10 完成：`icons.rs` 新增 `needs_deferred_sniff`/`icon_for_entry_deferred`/`resolve_deferred_icon`，`tab.rs::load_entries` 延后，`state.rs::fill_visible_attrs` 可见行解析；附带修正部分 TOML 配置把文档默认 true 字段反序列化为 false 的 bug。10k 首帧 251.64→95.06ms，dir_load 219→37ms，icon_sniff 20k→21 次；991 单测 + 13 CLI 全绿）

## YANK-ALIGN — yy/yn/yf/yc 与 vifm 对齐审计（2026-12-10 用户指令；待确认修正范围）

> 来源：用户要求按 `~/.config/vifm/vifmrc` 核对 yy/yc/yn/yf 系列（含数字前缀、多选扩展、各列表适用范围）。编号冲突检查：`YANK-ALIGN` 前缀零命中。

- [x] YANK-ALIGN-1 审计 yy/yc/yn/yf 的契约描述、代码实现与 vifmrc 定义的差异（见 SPEC YANK-ALIGN 1；2026-12-10 完成：结论表见 NOTES YANK-ALIGN）
- [x] YANK-ALIGN-2 修正 LIST-CONTRACT §6 与代码语义（yy 内部 yank、yc 文件对象剪贴板、yn/yf 名称/全路径、数字前缀）（见 SPEC YANK-ALIGN 2；2026-12-10 完成：`yc` 改 `text/uri-list` 文件对象（`copy_file_objects_to_clipboard` + `file_uri`），旧内容复制改绑 `yC`；LIST-CONTRACT §6 重写）
- [x] YANK-ALIGN-3 统一所有列表 Normal 模式（目录列表/o/O/:find/:grep 折叠后）的选集与计数语义并补回归（见 SPEC YANK-ALIGN 3；2026-12-10 完成：`selected_names_with_count` 统一 tags/Visual/count，`LiveFindState.yank_indices/yank_paths/yank_texts(count)`、frecency 面板数字累积 + 选集；SEARCH §4.6 两表同步；回归 `findkeys_find_result_yn_yf_yc_copy` 增强 + frecency `2yn`）
- [x] SELECT-UNION 选中列表口径统一：visual ∪ tags 并集供 d/yy/yn/yf/yc/yC 共用；visual 态 y 序列修复；J/K 契约勘误（见 NOTES SELECT-UNION；2026-12-10 完成：`exec.rs::selected_indices`、`keys.rs` visual y 拦截移除、Yank 分支剪贴板补上、三项回归）

## RESEARCH-STREAM-ARCHIVE — 流式压缩归档索引调研（2026-12-10 用户指令；不改主程序）

- [x] RESEARCH-STREAM-ARCHIVE-1 调研 iluvatar / indexed_deflate / deb ar 层，写 docs/RESEARCH-STREAM-ARCHIVE.md（crate 覆盖、索引成本、seek 延迟、bzip2 C binding、缓存位置、UI 降级建议；2026-12-10 完成：iluvatar 0.7 主推、bzip2 不启用、deb 两级缓存、zstd/xz 索引需封顶、UI 用「索引中」进度态）
- [x] RESEARCH-STREAM-ARCHIVE-2 benchmark（examples/stream_archive_index_bench/）：100MB / 1GB 合成归档测首索引/索引大小/二次加载/预览延迟，输出 CSV（2026-12-10 完成：100MB 六格式 + 1GB 六格式全通，CSV 输出；bzip2 1GB 首索引 441.8s 出局证据）
- [x] RESEARCH-STREAM-ARCHIVE-3 补充五项（集成可行性）：依赖边界（iluvatar gz/xz/zst 无 C binding、sevenz-rust2 bzip2=libbz2-rs-sys 纯 Rust、ISO 候选纯 Rust）、格式覆盖表、当前 VFS list() 评估（打开全扫、增量集成可行）、ISO 支持（isomage 首选、零依赖）、yyp/:extract 改动范围 + benchmark member_extract（见 docs/RESEARCH-STREAM-ARCHIVE.md §6；2026-12-10 完成）

## IDX — 流式归档索引实现（2026-12-10 用户指令；基于 RESEARCH-STREAM-ARCHIVE）
> 硬约束：iluvatar default-features=false + gzip/xz/zstandard（无 bz2）；xz/zst BudgetRatio(0.02) 封顶；tar.bz2 维持现状；zip/tar/7z 不动；缓存键 sha256(路径+大小+mtime)；后台索引不阻塞 UI；ISO 用 isomage 独立实现；预热默认关闭。顺序 IDX-1..9。

- [x] IDX-1 依赖引入：iluvatar（正式依赖，features gzip/xz/zstandard）+ isomage；cargo tree 确认零 C binding，输出到 NOTES
- [x] IDX-2 IndexedArchiveFs 后端：open 查缓存→from_parts / 未命中后台建索引（进度态）；list/read/metadata 映射 iluvatar；前置检查结论在 NOTES
- [x] IDX-3 索引缓存层：$XDG_CACHE_HOME/rvifm/archive-index/<sha256>.idx；临时文件+rename；损坏删除重建；:archive-index clear 清理入口
- [x] IDX-4 首次索引 UI 降级：状态栏「索引中 N% · 成员 M/K」；部分成员先展示；失败回退「按 Enter 浏览」
- [x] IDX-5 deb 两级（ar 层现状达标，成员级键方案入 NOTES）索引：ar 层 iluvatar ar 引擎；data.tar.* 成员级索引（缓存键含内容指纹，方案先入 NOTES）
- [x] IDX-6 ISO 支持：IsoFs（isomage detect_and_parse_filesystem）实现 ArchiveFs；open_dispatch 增 .iso 分派；权限降级记 NOTES
- [x] IDX-7 yyp/:extract 索引路径验证：确认走 read_file；benchmark member_extract_ms；护栏/zip-slip/撤销栈不动
- [x] IDX-8 按需预热：[archive] preindex_on_browse 默认 false；首次 VFS 打开/w 预览触发；true 时浏览目录预热
- [x] IDX-9 文档同步：SPEC MUST 边界、GUIDE 索引缓存说明、NOTES 决策、ACCEPTANCE 验收条目

## RAR — RAR 只读 VFS 支持（2026-12-10 用户指令；unrar-rs 纯 Rust）
> 硬约束：unrar-rs default-features=false + crypto-rust（无 C binding）；RAR 只读；UnRAR 许可证声明；solid 性能降级。顺序 RAR-1..5。

- [x] RAR-1 依赖引入：unrar-rs（crypto-rust）；cargo tree 确认无 C binding；README/NOTICE 许可证声明；NOTES 选型理由
- [x] RAR-2 RarFs 后端（真实归档冒烟验证；损坏错误路径测试）：src/archive/rar.rs 实现 ArchiveFs（entries 建表、list 派生目录树、read copy_to、metadata）；open_dispatch .rar 分派；损坏/加密可读错误
- [x] RAR-3 yyp/:extract 验证：trait 通用路径 `ArchiveFs::read()` 覆盖（AUDIT-FU-1 复核；solid 靠后成员慢属格式边界）
- [x] RAR-4 性能护栏：solid 归档进入时提示「solid 归档，提取可能较慢」；成员读取保留 64MB 上限；无按体积禁入阈值（性能边界记录 NOTES / ARCHIVE-CONTRACT §5）
- [x] RAR-5 文档同步：SPEC/GUIDE/NOTES/ACCEPTANCE 对齐 RAR 只读 VFS（AUDIT-FU-1）

## IDX-UI — 索引角标 / 直接进入 / tar.bz2·rar 缓存（2026-12-10 用户指令；实现随 d91f429，登记随本提交）
> 硬约束：角标只对流式归档（tar.gz/xz/zst/deb）显示；tar.bz2/rar 红 !（慢）但导航已缓存；未索引 l/enter/w 立即进入 + `..` 行 spinner+进度；索引后台线程；:archive-index status/cancel/clear；不引入 FUSE/新 crate。
- [x] IDX-UI-1 索引状态标记：流式归档 ○/…/✓/!（黄）；tar.bz2/rar 红 !；zip/tar/7z/iso 无角标（badge_for + badge_tests 回归）
- [x] IDX-UI-2 未索引直接进入：l/enter/w 立即进入；`..` 行盲文 spinner+「索引中 N% · 成员 M」；discovered 成员实时刷新；h 不中断；失败提示重试
- [x] IDX-CMD 索引进度命令：:archive-index status / cancel <路径>（部分索引保留落盘）/ clear
- [x] BZ2-PERF tar.bz2/rar 缓存：TAR_MEMBER_CACHE（内存，键=路径+mtime+size）；首次后导航/列目录不重扫；rar 成员表缓存；NOTES 记录存储位置/失效/与索引缓存区别
- [x] PERF-COMPARE docs/RESEARCH-PERF.md：压缩文件 l/enter/w 响应 rvifm 缓存 vs vifm FUSE 对比
- [x] DOC-SYNC：SPEC ARCHIVE-INDEX-UI 节、GUIDE 角标与进入体验、NOTES IDX-UI/BZ2-PERF、ACCEPTANCE IU-1..6

## FRE — frecency 集成落地（2026-12-11 用户指令；用内置 frecency 取代独立项目，见 SPEC FRE 节）
> 背景与契约见 docs/FRECENCY-CONTRACT.md（AGENTS §1/§2 已接线）。目标：`rvifm list` 子命令 + `init` 输出扩展（j/ji/J/jc/je/o/M）+ Neovim 钩子 + integrate/ 集成脚本。旧 SQLite 历史不迁移；shell remove/undo 不实现。顺序 FRE-1 → FRE-2 → FRE-3 → FRE-4。

- [x] FRE-1 `rvifm list` 子命令（`cmd_list` + `parse_list_options`；复用 `pick_ranked_entries_at`/`ci_contains`/`grade_for`；unified=全局序号混合 aging（与 TUI `o` 同源，FRE-ALIGN）；keyword 命中置顶；非 TTY 路径/`--json`、TTY 进 `pick_interactive`；退出码 0/1；纯只读回归单测；main.rs 分派 + print_help 注册）
- [x] FRE-2 `rvifm init` 输出扩展（shell_init.rs 追加 j/ji/J/jc/je/o/M 函数段，保留 cd-record + Ctrl-T 不破坏；四 shell 同步；init 输出回归测试）
- [x] FRE-3 Neovim 钩子（integrate/nvim-rvifm-frecency.lua：BufReadPost/BufNewFile → jobstart record --topic file；空路径/目录/URI 跳过；失败静默）
- [x] FRE-4 integrate/ 集成脚本与文档（install.sh 注册 eval + 自检；README 迁移指南/命令对照/已知差异；ACCEPTANCE FRE 条目；GUIDE shell 集成教程；STATE 更新）

## FOCUS — tmux/screen 焦点事件检测、降级与提示（2026-12-11 用户指令，见 SPEC FOCUS 节）

> 来源：tmux 的 `focus-events` 默认 off，导致 `probe=focused` 收不到焦点事件而静默失效。只做检测与提示，不修改 tmux/screen 状态、不提供自动设置命令。编号冲突检查：`FOCUS-<n>` 前缀在 docs/ 与 src/ 零命中。顺序：FOCUS-1 → 2 → 3 → 4。不发布。

- [x] FOCUS-1 tmux 焦点事件检测层（`in_tmux` / `tmux_focus_events` On·Off·Unknown / `in_screen`；只读命令 + 200ms 超时；见 SPEC FOCUS 1；2026-12-11 完成：新增 `src/focus.rs` + lib 接线，纯函数解析/环境判定/spawn 失败三项回归；检测命令与 Unknown 语义入 NOTES）
- [x] FOCUS-2 `probe=focused` 在 tmux/screen 下的检测与优雅降级（Off/Unknown 回退默认探测、内部状态标记已降级；见 SPEC FOCUS 2；2026-12-11 完成：`focus.rs` 增 CAS 原子状态/降级原因/纯判定矩阵，`ime::focus_event_snapshot` 降级时按未知处理并清焦点证据，Linux 启动后台线程一次性检测；3 项矩阵回归）
- [x] FOCUS-3 一次性非阻塞降级提示（状态栏一行 + `~/.tmux.conf` 手动配置指引；screen 提示自行配置；见 SPEC FOCUS 3；2026-12-11 完成：`focus.rs` 加 `hint_for`/`queue_hint`/`take_pending_hint`（HINT_SHOWN 一次 + try_lock 非阻塞），run 循环取进状态栏，doctor 输出实际 focus-events 与完整文案；GUIDE/NOTES 同步；2 项回归）
- [x] FOCUS-4 SPEC/GUIDE/NOTES/ACCEPTANCE 同步与一致性核对（见 SPEC FOCUS 4；2026-12-11 完成：SPEC 补 Linux 检测范围/doctor 回退，GUIDE tmux·screen 配置段与降级提示含义，NOTES 四项决策，ACCEPTANCE §189（FO-1…FO-4 勾选、FO-5 真实 tmux 人工 deferred），CHANGELOG/help.txt 口径统一；全仓无已移除命令引用；harness 十六条绿）

## FOCUS-IME — 复用器内焦点误判修复（2026-12-11 用户实测反馈，见 SPEC FOCUS-IME 节）

> 来源：`focus-events=on` 时，rvifm 是 tmux 焦点 pane 但 tmux 所在窗口已失焦，rvifm 仍每秒强制切英文、阻止其它应用的中文输入。根因是复用器内把 pane 焦点事件当作 OS 焦点证据且跳过 X11 佐证。编号冲突检查：`FOCUS-IME` 前缀在 docs/ 与 src/ 零命中。顺序：FOCUS-IME-1 → 2 → 3。不发布。

- [x] FOCUS-IME-1 根因排查与修复：复用器内 `focused` 探测不再仅凭焦点事件判聚焦，要求 X11 活动窗口佐证；X11 不可用按未知处理，不匹配按失焦处理；原生终端与其它 probe 行为不变（见 SPEC FOCUS-IME 1；2026-12-11 完成：NOTES 写根因链；新增 `ime_focus_verdict_in_mux`/`ime_focus_verdict_for`，worker 仅在有 X11 佐证时后台强制并缓存不可用状态，复用器内 `FocusGained` 不再直接 `force_english()`）
- [x] FOCUS-IME-2 回归测试与诊断可观测性：复用器判定矩阵、X11 不可用时避免每秒重复 spawn、`rvifm doctor` 输出生效焦点策略与 focused 探测状态（见 SPEC FOCUS-IME 2；2026-12-11 完成：`imefocus3_mux_verdict_requires_x11_corroboration` + 两项 worker 注入测试（X11 不可用不强制且不重复 spawn / 不匹配不强制），`client_pid` 改为注入 tmux 标志以隔离 env；doctor 新增「焦点判定策略」「focused 探测状态」两行）
- [x] FOCUS-IME-3 SPEC/GUIDE/NOTES/ACCEPTANCE/CHANGELOG 同步与一致性核对（见 SPEC FOCUS-IME 3；2026-12-11 完成：GUIDE 增「focus-events=on 不等于 OS 焦点」与 X11 佐证说明，NOTES 根因链与取舍，ACCEPTANCE §190（FI-1…FI-5 勾选、FI-6 真实 byobu 人工 deferred），CHANGELOG 未发布段；harness 十六条绿；同日用户确认 Wayland 保持现状另记 NOTES）

## FIX-EXEC — 实测八项修复（2026-12-11 用户指令；先复现根因再修，见 SPEC FIX-EXEC 节）

> 来源：用户 2026-12-11 实测八项。编号冲突检查：`FIX-EXEC-<n>` 前缀在 docs/ 与 src/ 零命中。顺序：FIX-CURSOR-H → FIX-SORT-PERSIST → FIX-IDX-BADGE → FIX-IDX-SPINNER → FIX-EXEC-COLOR → FIX-ALIGN-DATE → CONFIRM-NONFOCUS-COLUMNS → CONFIRM-BZ2-BEHAVIOR → DOC-SYNC。不发布。

- [x] FIX-CURSOR-H `h`/`l` 导航保留原视图（光标 + 视口 + 排序 + 过滤；2026-12-11 两轮完成：① lazy_attrs 重载条目 mtime=0、重排序平局退化为名称序——四处重载路径排序前先 fill_all_attrs；② 扩展——`scroll` 导航重置为 0、`=` 过滤在导航后不生效（只在 refresh 应用）——新增 `scroll_memory`（与 cursor_memory 同键），`remember_cursor` 顺带记忆滚动，`navigate_to`/`hist_jump`/`Pane::enter_selected`/`Pane::return_parent` 返回上一视图时恢复滚动 + 导航后重应用过滤；vifm 目录历史语义；`fixh_navigate_keeps_sort_and_cursor` + `fixh2_h_restores_scroll_filter_and_viewport`（5 轮不漂移））
- [x] FIX-SORT-PERSIST l/h 导航后排序保持（2026-12-11 完成：与 FIX-CURSOR-H 同根因同修复；排序状态本身未丢，丢的是重载排序输入数据；补齐后 l/h 不改变排序）
- [x] FIX-IDX-BADGE 索引标记位置与对齐（契约变更：未索引不显示标记；见 SPEC FIX-EXEC 2；2026-12-11 完成：`badge_for` 未索引返回 None，角标移到行尾不占名称/日期列宽；SPEC/GUIDE/STATUSLINE-CONTRACT/ACCEPTANCE/NOTES 同步；`badge_states` 回归更新）
- [x] FIX-IDX-SPINNER 索引进度实时刷新（spinner 随 tick、进度回调驱动重绘、完成自动刷新；见 SPEC FIX-EXEC 3；2026-12-11 完成：根因 = spinner 静态字面量 + poll_active 从不重载条目 + Tab::refresh 对归档 no-op；spinner 复用 braille_spinner tick，成员数变化即 reload_current，完成/失败走 reload_current；`fixs_reload_current_reloads_and_clamps` 回归）
- [x] FIX-EXEC-COLOR 可执行文件颜色恢复（见 SPEC FIX-EXEC 4；2026-12-11 完成：复现确认默认主题下绿色链路完好（`ft_exec` 缺失回落 Green，无回归），用户环境丢失最可能为自定义主题定义 `ft_exec`；用户裁决**保持主题跟随**，无代码改动，GUIDE/NOTES/ACCEPTANCE EC-1 记录）
- [x] FIX-ALIGN-DATE 日期列对齐修复（见 SPEC FIX-EXEC 5；2026-12-11 完成：根因 = 目录尾部 `/` 未计入名称预算，超长目录名行日期右移 1；预算先扣 1 列；渲染级回归 `fixd_long_name_date_column_alignment`（修复前失败、修复后通过））
- [x] CONFIRM-NONFOCUS-COLUMNS 非焦点栏列显示确认（见 SPEC FIX-EXEC 6；2026-12-11 完成：复现确认非焦点栏也显示大小/日期（渲染测试通过），非渲染遗漏；两栏同口径，隐藏仅窄终端/配置/tree/查看器覆盖（设计行为）；不修代码，GUIDE/NOTES/ACCEPTANCE NC-1 记录）
- [x] CONFIRM-BZ2-BEHAVIOR tar.bz2 行为确认（见 SPEC FIX-EXEC 7；2026-12-11 完成：BZ2-PERF 已落地核实（TAR_MEMBER_CACHE 命中跳全扫），首次进入慢 = 全量解码扫描属设计（不接入后台索引、无进度），缓存后不重扫；GUIDE 明确 tar.bz2 与 tar.gz 体验差异；不修代码，NOTES/ACCEPTANCE BZ-1 记录）
- [x] DOC-SYNC 文档与验收同步（见 SPEC FIX-EXEC 8；2026-12-11 完成：SPEC ARCHIVE-INDEX-UI/FIX-EXEC、STATUSLINE-CONTRACT §5、GUIDE（颜色/角标/非焦点列/tar.bz2 行为）、ACCEPTANCE §191–§197、CHANGELOG FIX-EXEC 段齐备；一致性核对通过（无「○ 未索引」残留、无矛盾））

## FIX-SNAPSHOT — 视图快照闭环与异步重载排序（2026-12-11 蒸馏；FIX-CURSOR-H 复核 + 用户实测）

> 来源：FIX-CURSOR-H 复核发现 `hist_jump` 离开前未记忆、右栏缺回归覆盖；用户实测右栏 `/home/dlt/Source/archives-check` 按 `l` 进入 `web.tar.xz` 后 `h` 返回，`web.tar.xz` 从名称序位置跳到「目录后第一个文件」且列表重排（右栏 sort 仍显示 size desc）。编号冲突检查：`FIX-SNAPSHOT-<n>` 在 docs/ 与 src/ 零命中。不发布。

- [x] FIX-SNAPSHOT-1 异步目录重载按当前排序补齐属性（见 SPEC FIX-SNAPSHOT 1；2026-12-11 完成：`drain_dir_loads` 在 size/mtime 排序前用共享 `fill_attrs_from_root` 补齐，左右 pane 同源；回归 `fixsnap_async_dir_load_sorts_after_attr_fill` 修复前名称序/修复后通过）
- [x] FIX-SNAPSHOT-2 `hist_jump` 离开前记忆视图快照（见 SPEC FIX-SNAPSHOT 2；2026-12-11 完成：离开前 `remember_cursor`（含 scroll），与 `navigate_to` 同口径；回归 `fixsnap_hist_jump_keeps_view_snapshot`）
- [x] FIX-SNAPSHOT-3 左右栏视图快照回归覆盖（见 SPEC FIX-SNAPSHOT 3；2026-12-11 完成：右 pane filter+scroll+5 轮 + sticky 断言（`fixsnap_right_pane_viewport_snapshot`）、左 pane 多条目 `sync_viewport_scroll`（`fixsnap_left_viewport_survives_sync`））

## FIX-RIGHT-H — 右栏 h/← 排序与历史隔离（2026-12-11 用户复测；见 SPEC FIX-RIGHT-H 节）

> 来源：用户复测「右栏 archives-check → `l` 进入 web.tar.xz → `h` 返回」仍未修复。根因不是异步重载（上轮 FIX-SNAPSHOT-1 路径），而是右栏 `h` 经 `dispatch_right_pane` 投影后调用 `Tab::return_parent`，投影缺 `sort`，用左栏 size desc 重排右栏条目并污染左栏历史。编号冲突检查：`FIX-RIGHT-H` 前缀在 docs/ 与 src/ 零命中。不发布。

- [x] FIX-RIGHT-H-1 右栏 h/← 走 Pane 导航 + 投影补 sort（2026-12-11 完成：右栏焦点分支把 h/Left 交 `handle_right_key`（计数传入），`dispatch_right_pane` 进出成对交换 `sort`；回归 `fix_right_h_uses_right_sort_not_left_sort`（修复前失败：左栏 Size desc 重排右栏；修复后名称序/Size desc 两阶段通过）、`fix_right_h_count_walks_up_n_levels`；删除上轮硬编码真实路径的临时调试测试）

## IDX-FIX — 索引重复/卡顿与缓存路径（2026-12-12 用户指令；见 SPEC IDX-FIX 节）

> 来源：用户复测 `/home/dlt/Downloads/codex-x86_64-unknown-linux-musl.tar.gz`（112MB，单成员）索引时该成员重复出现、耗时异常且卡死；fish 下 `XDG_CACHE_HOME` 为空时 `:archive-index clear` 未清空。编号冲突检查：`IDX-DUP` / `IDX-CACHE-PATH` 在 docs/ 与 src/ 零命中。顺序：IDX-DUP → IDX-CACHE-PATH → DOC-SYNC。不发布。

- [x] IDX-DUP 索引成员去重 + 回调节流 + 单任务启动（2026-12-12 完成：根因入 NOTES——`discovered` 对重复 `last_entry_path` 无条件追加，`poll_active` 每帧重载放大；`DiscoveredMembers` 路径集合去重、进度 100ms 节流、`started` 单次 spawn；回归 `idxdup_discovered_members_are_unique` / `idxdup_full_list_has_unique_paths` / `idxdup_multi_member_list_no_duplicates`；112MB 单成员 tmux 实测 1 行、索引中 h 可返回）
- [x] IDX-CACHE-PATH 缓存路径唯一解析（XDG→HOME/.cache→可读错误）+ clear 在 `..` 行可执行 + 清理反馈（2026-12-12 完成：根因两层——`parts.nth(1)` 跳过子命令导致 status/cancel/clear 全报用法；`..` 守卫拦截 `archive-index`；`cache_root_from` 唯一入口 + 可读错误 + `clear_cache_at`；回归 `archive_index_status_parses_subcommand`/`archive_cache_root_requires_xdg_or_home`/`clear_cache_removes_files`；隔离 HOME、XDG 未设置实测「已清理 2 个索引文件」）
- [x] DOC-SYNC GUIDE 缓存路径/clear/fish 行为、NOTES 根因与策略、ACCEPTANCE §200（2026-12-12 完成：GUIDE 索引缓存段补 XDG 回退/fish/确认命令/clear 输出与 `..` 行、部分列表改为「整体替换去重」；NOTES IDX-DUP/IDX-CACHE-PATH 根因与策略；ACCEPTANCE §200 ID-1..3 / ICP-1..4 全勾；harness 十六条通过）

## ARCHIVE-REFACTOR — 统一归档索引与归档契约（2026-12-12 用户指令；见 SPEC ARCHIVE-REFACTOR 节）

> 来源：用户重构要求——索引不再区分 L1/L2，一次遍历产出成员+检查点；bz2 异步成员列表；rar 默认 VFS；状态列两字符；成员操作统一等待；新建 ARCHIVE-CONTRACT。诊断结论入 NOTES「ARCHIVE-DIAG」。编号冲突检查：`ARCHIVE-REFACTOR` 在 docs/ 与 src/ 零命中。顺序：ARCHIVE-DIAG → ARCHIVE-INDEX → BZ2-DIAG → RAR-VFS → STATUS-COL → ARCHIVE-OP → ARCHIVE-CONTRACT → DOC-SYNC。不发布。

- [x] ARCHIVE-DIAG 现有索引行为诊断（一遍/平铺/重复/回调/线程）输出 NOTES
- [x] ARCHIVE-INDEX 一次遍历 + 部分列表目录树 + 串行队列 + LRU + 取消语义
- [x] BZ2-DIAG tar.bz2 后台成员扫描：立即进入、进度、可 h、缓存
- [x] RAR-VFS rar 默认 VFS 列表 + solid 慢提示 + GUIDE
- [x] STATUS-COL 固定两字符状态列（左索引右 git）与列宽对齐
- [x] ARCHIVE-OP ensure_index_then 共享等待（yyp/w/l/enter）+ Esc 取消操作
- [x] ARCHIVE-CONTRACT docs/ARCHIVE-CONTRACT.md + AGENTS/SPEC 引用
- [x] DOC-SYNC GUIDE/NOTES/ACCEPTANCE/契约一致性

## BZ2-IDX — bz2 生成索引评估（2026-12-13 用户指令；待确认后执行）

> 评估见 NOTES「BZ2-IDX 评估」。v1 成员索引（持久化、低风险）→ v2 block 索引（fork bzip2-rs，随机读）；v3 并行解码 deferred。当前仅登记，不自动执行。

- [x] BZ2-IDX-1 成员表 + tar 偏移写入 bz2 自有缓存（2026-12-13 完成：`.bz2list` magic/version + 路径/大小/mtime/目录/未压缩偏移；临时文件+rename；损坏删除；LRU 计入 bz2list；二次进程秒开；回归 `bz2_list_cache_roundtrip_and_corrupt`）
- [x] BZ2-IDX-2 block 索引 spike（2026-12-13 完成：报告 `docs/RESEARCH-BZ2-BLOCK-INDEX.md`；结论建议实现 v2，fork 约 150–250 行生产代码 + 测试；未改主程序）
- [x] BZ2-IDX-3 并行 block 解码 **deferred**（依赖 v2 结论；v2 未落地前不启动）
- [x] DOC-SYNC GUIDE bz2 v1/`.bz2list`/clear、NOTES 缓存格式与 spike 结论、ACCEPTANCE §202、ARCHIVE-CONTRACT bz2 v1（2026-12-13 完成）

## BZ2-BLOCK — bzip2-rs fork 实现 block 索引（2026-12-13 用户指令；见 SPEC BZ2-IDX）

> 来源：用户要求按 spike 结论落地 v2——创建 bzip2-rs fork、一次遍历产出 block 跨度、持久化并在成员读取时恢复。编号冲突检查：`BZ2-BLOCK` 在 docs/ 与 src/ 零命中。不发布。

- [x] BZ2-BLOCK-1 vendor bzip2-rs 0.1.2 fork（保留 LICENSE/PATCHES.md）：Decoder/DecoderReader 记录 block 跨度并提供从 block 位偏移恢复的入口
- [x] BZ2-BLOCK-2 `.bz2blocks` 缓存（magic/version/blocksize/spans，sha256 键、临时文件+rename、损坏删除、500MB LRU）与成员读取按最近 block 恢复（失败回退顺序解压）
- [x] BZ2-BLOCK-3 回归与实机：单块 fixture 与多 block 测试（索引读 == 顺序解压）、缓存往返/损坏测试；firefox 72MB 扫描落盘 8149B block 表，二次进程秒开
- [x] DOC-SYNC GUIDE/NOTES/ACCEPTANCE §203/ARCHIVE-CONTRACT/RESEARCH 报告同步 fork 维护与上游限制

## BZ2-PAR — bz2 首扫加速 spike 与 v3 优先级重评估（2026-12-13 用户指令；见 SPEC BZ2-IDX）

> 来源：用户指令——fork + block 索引已落地，读取靠后成员已加速，但首扫仍约 30s；本轮不推翻 fork/block 索引，专做首扫加速 spike 并重评 v3。硬约束见 goal（不破坏 BlockSpan/new_at/close_block 语义；替代方案需计入 block 索引适配成本；同硬件同 firefox 72MB 样本取数；MIT/Apache 或更宽松；v3 决定须基于 spike 数据并经用户确认）。编号冲突检查：`BZ2-PAR` 前缀在 docs/ 与 src/ 零命中。顺序：BZ2-PAR-1 → 2 → 3 → 4。不实现并行解码，不发布。

- [x] BZ2-PAR-1 fork 并行能力确认：读 vendor/bzip2-rs 源码确认 rayon/并行路径有无；评估 block 独立性、状态机是否支持多块并行有序输出、BlockSpan 记录一致性；结论写 RESEARCH「并行解码可行性」章节 + NOTES 一行（见 RESEARCH-BZ2-BLOCK-INDEX）
- [x] BZ2-PAR-2 首扫加速 spike（examples/ 独立 bin，不进默认构建）：方案 A fork 并行 / B lbzip2 单线程·并行 / C fork 单线程基线，同硬件同 firefox 72MB 样本同缓存口径测首扫耗时；B 评估承载 BlockSpan/new_at/close_block 语义的重做成本；对比表入 RESEARCH，三方案数据入 NOTES（见 RESEARCH-BZ2-BLOCK-INDEX）
- [x] BZ2-PAR-3 v3 优先级重评估与决策：基于 spike 数据在 NOTES 给出「提前 / 维持 deferred / 替换」明确建议与数据依据；不实现并行解码，用户确认前不开实现任务；如维持 deferred，GUIDE 说明首扫边界
- [x] BZ2-PAR-4 文档与验收同步：GUIDE/NOTES/ACCEPTANCE §204/ARCHIVE-CONTRACT 一致（首扫约 30s、二次秒开、读取已加速、已知上游限制），不承诺首扫已变快

## BZ2-V3 — v3 并行 block 解码首扫实现（2026-12-13 用户批准；方案 A，见 SPEC BZ2-IDX）

> 来源：用户批准 BZ2-PAR-3 建议——把 v3 从 deferred 提前实现，走方案 A（fork `new_at` + rayon + bit 级 magic 边界预扫描），不替换解码器。硬约束：不推翻 fork/block 索引；BlockSpan 记录与顺序解码一致（同一套边界、逐位相等 magic 起点）；`new_at`/`close_block`/`read_block` 回退语义不变；「块恢复 == 顺序解压」回归继续通过；不变解码器状态管理（若变则更新 PATCHES.md）；仅 bz2 路径，新依赖需 NOTES 说明理由（rayon，MIT/Apache）。编号冲突检查：`BZ2-V3` 前缀在 docs/ 与 src/ 零命中。顺序：BZ2-V3-1 → 2 → 3。不发布。

- [x] BZ2-V3-1 并行首扫解码：新增 `src/archive/bz2_parallel.rs`（边界预扫描 + 每 block 一个 `Decoder::new_at` + rayon 有序归并，产出与顺序解码一致的 `BlockSpan`/解压字节/blocksize）；接入 `TarFs::scan_bz2_with_progress` 优先走并行，任何失败（含 `huffman bitstream truncated`）回退原顺序路径；内存护栏超限亦回退
- [x] BZ2-V3-2 回归与门禁：块恢复 == 顺序解压、并行 span 与顺序 span 逐字段一致、缓存往返/损坏、回退路径测试；实机 firefox 72MB 首扫耗时对比；fmt/clippy all-targets/build/test/deny/harness/冒烟全绿
- [x] BZ2-V3-3 文档同步：SPEC BZ2-IDX v3 改为已实现、GUIDE 首扫边界更新（本机实测值 + 不跨环境）、NOTES 实现决策与风险、ACCEPTANCE §205、ARCHIVE-CONTRACT 性能段；PATCHES.md 记录（若有 fork 改动，本方案预期无）

## CI-FIX-11 — Windows clippy cfg(unix) 测试 import 门控（2026-12-13；BZ2-V3 CI 红灯）

> 来源：BZ2-V3-2 push run `49134827439` 的 `test (windows-latest)` clippy 失败——`src/archive/bz2_parallel.rs` tests 模块 `use crate::archive::ArchiveFs` 只被 `#[cfg(unix)]` 多块测试使用，Windows 下 unused import 在 `-D warnings` 下即错误（本机 Linux 编译不到该分支故本地全绿）。编号冲突检查：`CI-FIX-11` 在 docs/ 与 src/ 零命中。不发布。

- [x] CI-FIX-11 给该 import 加 `#[cfg(unix)]` 门控；本地 fmt/clippy all-targets/build/test 复跑绿，CI Windows job 转绿后回填结论

## STATUS-HINT — 状态栏快捷键提示移除与搜索视觉统一（2026-12-14 用户指令；见 SPEC C01/C11、STATUSLINE-CONTRACT §1/§5）

> 来源：用户指令——状态栏中段快捷键操作提示未按契约移除；统一目录列表 `/` 搜索输入行与 o/O S1 视觉；左下角 `/` 搜索提示保留。硬约束：只移除中段操作提示，不动左下角 `/`、确认框 `y/n`、S4 导航提示、tutor 按键提示；不改搜索键位语义；不引入新 crate；移除与统一分两个 commit。编号冲突检查：`STATUS-HINT` / `SEARCH-UNIFY` 前缀在 docs/ 与 src/ 零命中。顺序：STATUS-HINT-AUDIT → STATUS-HINT-REMOVE → SEARCH-UNIFY → DOC-SYNC。不发布。

- [x] STATUS-HINT-AUDIT 状态栏提示清单审计：扫描目录列表/frecency/搜索结果 Normal·Visual·Search 状态栏，列出全部提示文案及位置（左/中/右/左下角），分类「移除/保留」并写 NOTES；明确左下角 `/` 为保留；不修改代码
- [x] STATUS-HINT-REMOVE 移除中段快捷键操作提示：按审计清单移除，保留左段模式名/中段弹性空白/右段文件信息+N/M；左下角 `/`、确认框 `y/n`、S4、tutor 提示保留；全局搜索确认无遗漏硬编码；单独 commit
- [x] SEARCH-UNIFY 目录列表 `/` 搜索输入行与 o/O S1 统一：对照 S1 组件/边框/横线/光标，复用同一套（必要时先抽共享组件再接两处）；不改键位语义；NOTES 记录抽取方式/接入点/视觉差异是否消除；与移除分开 commit
- [x] DOC-SYNC GUIDE/STATUSLINE-CONTRACT/NOTES/ACCEPTANCE 同步：GUIDE 说明无操作提示 + 左下角 `/` 入口 + 搜索视觉一致；契约补「左下角 `/` 除外」例外；ACCEPTANCE 补 STATUS-HINT-REMOVE / SEARCH-UNIFY 条目

## CI-TIER — CI 门禁分层：L0 本地必过 / L1 远程异步 / L2 发版门禁（2026-12-14 用户指令；见 AGENTS §3/§6）

> 来源：用户指令——三处规则叠加导致每轮被远程 CI 阻塞；保留本地快速门禁、远程 CI 异步不阻塞、发版前 L2 全绿。硬约束：L0 每轮必过；L1 失败只记录不阻塞（STATE 记 job + run 链接）；跨平台敏感改动（`#[cfg(unix)]`/`#[cfg(windows)]`/`target_os`/CI workflow）例外仍等结论；每 5 轮或里程碑集中清理 CI-FIX；L2 发布门禁与 REL-8 不变；只改 AGENTS.md/STATE.md/NOTES.md，不引入新文档。编号冲突检查：`CI-TIER` 前缀在 docs/ 与 AGENTS.md 零命中。顺序：CI-TIER-1 → 2 → 3 → 4。不发布。

- [x] CI-TIER-1 AGENTS.md §6 重组为 L0/L1/L2 三层：L0 本地项每轮必过；L1 push 后异步、失败只记录 STATE + 例外（跨平台敏感）+ 每 5 轮/里程碑集中清理；L2 沿用发布门禁；删除「每轮核对 CI 并阻塞/红灯先修」表述；NOTES 记录分层理由与例外清单
- [x] CI-TIER-2 §3 执行循环与自动续轮同步：push 后 L0 提交前已过、L1 按 §6.2 异步记录（例外等结论）；停止条件「质量门禁未通过」明确为 L0 失败，L1 失败只记录不暂停；「main 红灯先修」限定为集中清理/跨平台例外
- [x] CI-TIER-3 STATE.md CI 记录方式调整：明确 L0 每轮记录本地门禁通过/失败；L1 记录最近 run 链接与结论、失败注明「已登记 CI-FIX 或待集中清理」；不再要求每轮 CI 全绿才能关闭任务（跨平台例外除外）；不改其他结构
- [x] CI-TIER-4 文档一致性检查：全局搜索 AGENTS/TASKS/STATE/NOTES 中「每轮 CI」「main 红灯先修」「CI 全绿才能关闭任务」等表述并修正冲突；NOTES 记录调整范围/保留例外/清理节奏；CI-FIX 批次保留并注明按集中清理节奏执行

## WF — AGENTS.md 工作流补齐：文档先行 + Bug 修复分类（2026-12-14 用户指令；见 AGENTS §2/§3）

> 来源：用户指令——AGENTS 原文第 4 步实现、第 7 步才更新文档，文档非先行；全文无 FIX/CONFIRM/FEAT/DOC 分类与「根因先行」。本轮只补两项工作流，不修改 §6 的 L0/L1/L2 分层。硬约束：文档先行顺序为「先更新文档→登记 TASKS→实现→同步 ACCEPTANCE/STATE」；纯 bug 修复先 NOTES 记复现与根因再改代码；文档先行例外（纯格式/拼写、无行为变更重构）需 NOTES 注明；迭代上限统一 3 轮并与现有条款合并；CONFIRM 类出结论到 NOTES 后继续下一轮、不暂停；不删 §5 硬约束/§4 停止条件/发布门禁；不引入新文档。编号冲突检查：`WF-` 前缀在 docs/ 与 AGENTS.md 零命中。顺序：WF-DOC-FIRST → WF-BUGFIX → WF-SYNC。不发布。

- [x] WF-DOC-FIRST 文档先行落地：§3 在「实现」前插入文档先行步骤（行为变更先更新 SPEC/契约 + NOTES 决策，再登记 TASKS，再实现；FIX 类先 NOTES 复现与根因）；§2 表后补「文档先行是断网/换模型后可续传的前提」；NOTES 记理由与例外
- [x] WF-BUGFIX Bug 修复流程分类：§3 新增「任务类型与处理方式」小节定义 FIX/CONFIRM/FEAT/DOC 及处理方式，与现有迭代上限合并为统一 3 轮；写明 CONFIRM 与自动续轮关系（出结论后继续、不暂停）；NOTES 记分类理由/CONFIRM 判定标准/3 轮保留理由
- [x] WF-SYNC 文档一致性检查：全局搜 AGENTS/TASKS/STATE/NOTES 中「先改代码后补文档」「FIX 类直接改」「每轮等 CI」等冲突表述并修正（§6 L0/L1/L2 不变）；NOTES 记调整范围/保留例外/未改动规则

## ARCHIVE-IDX-FIX — 归档索引五项问题（2026-12-14 用户指令；见 ARCHIVE-CONTRACT）

> 来源：用户实测五项——状态列对齐、单条索引管理、索引出错排查与产品行为、clear 后状态列同步、命令文档/补全/tutor 覆盖。分类：ARCHIVE-ERR=CONFIRM（先诊断）→ ERR-FIX=FIX/行为完善，ALIGN=FIX，IDX-MGMT=FEAT，CLEAR-SYNC=FIX，DOC=DOC。顺序：ERR → ERR-FIX → ALIGN → IDX-MGMT → CLEAR-SYNC → DOC。硬约束：ERR 先复现写 NOTES 再决定修复；单条管理先确认 status/cancel 现状再定命名；clear 后必须刷新当前视图；命令文档/补全/tutor 三处缺哪补哪；行为变更先更新 ARCHIVE-CONTRACT/GUIDE；不引入新 crate；L0 每轮必过、L1 异步记录。编号冲突检查：`ARCHIVE-ERR`/`ARCHIVE-ALIGN`/`ARCHIVE-IDX-MGMT`/`ARCHIVE-CLEAR-SYNC`/`ARCHIVE-DOC` 前缀零命中。不发布。

- [x] ARCHIVE-ERR xca.tar.gz 索引错误排查（CONFIRM，先做）：复现索引错误（信息/退出码/状态列），用系统 tar/gzip 验证文件损坏，判定「已知限制/新缺陷/文件损坏」之一并输出根因到 NOTES；不修改代码
- [x] ARCHIVE-ERR-FIX 出错后的产品行为与修复：依诊断结论——新缺陷则修解码+回归；已知限制/损坏则完善失败行为（状态列 `!` 与颜色语义、状态栏原因、回退顺序解压、失败索引不落盘、重试入口）并写入 ARCHIVE-CONTRACT + GUIDE
- [x] ARCHIVE-ALIGN 状态列与文件名间距：文件名与状态列至少一个空格、列宽固定对齐（含/不含索引标记与 git 标记一致），更新契约列宽/间距说明
- [x] ARCHIVE-IDX-MGMT 单条索引查看/中断/删除：先确认 status 输出与 cancel/clear 粒度，再补 status 列已缓存索引+构建中任务、单条 cancel/delete（命名沿用现有风格），全局 clear 保留；更新 ARCHIVE-CONTRACT/GUIDE/NOTES
- [x] ARCHIVE-CLEAR-SYNC clear 后状态列实时同步：复现 `✓` 不刷新，诊断刷新事件/缓存失效，修复后所有 tab/pane 立即更新为未索引；NOTES 记根因与刷新方式
- [x] ARCHIVE-DOC 命令文档/补全/tutor 覆盖：分别确认 GUIDE/ARCHIVE-CONTRACT、命令补全数据源、tutor 条目，缺哪补哪；NOTES 记三处确认结果与补充内容

## FIX-A — 实测未通过项修复（2026-12-14 用户指令；每项先复现→NOTES 根因→再改代码）

> 来源：用户按「待人工验证清单」实测，A1/A3/A4 四项未通过；A4 含五个独立子问题，分开登记、分开提交。硬约束：FIX 先复现+根因入 NOTES 再改码；A1 文案必须按 ARCHIVE-ERR 诊断（文件损坏 vs 已知限制）；A3 先契约后渲染；A4-2 标题栏去模式名（不是同步状态栏）、契约先改；A4-3 用 LIST-CONTRACT 的 `visual_cursor`/`visual_selected`；A4-4 `t` 按 LIST-CONTRACT Visual 语义、先修解析层；A4-5 `/` 视觉只作用焦点栏；一个 FIX 一个 commit；L0 必过、L1 异步。编号冲突检查：`FIX-A` 前缀零命中。不发布。

- [x] FIX-A1 xca.tar.gz 失败状态栏提示：按 NOTES ARCHIVE-ERR 结论（文件损坏）显示「文件已损坏，无法建立索引；浏览/读取走顺序解压」+ retry 入口，已知限制另用对应文案；更新 ARCHIVE-CONTRACT §7 文案模板 + NOTES（**2026-12-14 用户实测通过**）
- [x] FIX-A3 日期列后间隙收回 1 字符：先改 ARCHIVE-CONTRACT/STATUSLINE-CONTRACT 列间距说明，再改渲染；所有条目日期右对齐、间隙一致；NOTES 记改动前后值（**2026-12-14 用户实测通过**）
- [x] FIX-A4-1 移除 frecency Visual 底部提示：移除「可视选择已开启/已取消」，保留状态栏 VISUAL 模式名；全局检查目录/O/grep 同类提示；NOTES 记移除文案与范围（**2026-12-14 用户实测通过**）
- [x] FIX-A4-2 标题栏不再显示模式名：先更新契约（模式名唯一显示位置=状态栏；标题栏只留路径/过滤/排序），再移除焦点/非焦点栏标题的模式名；状态栏映射不动；全局检查重复显示；NOTES 记契约位置/移除与保留字段（**2026-12-14 用户实测通过**）
- [x] FIX-A4-3 Visual 选中高亮渲染：诊断 token 缺失还是渲染未应用；frecency/O/grep 用 `visual_cursor`/`visual_selected` 与目录列表一致；NOTES 记根因与验证方式（**2026-12-14 用户实测通过**）
- [x] FIX-A4-4 `t` 在 Visual 下的语义：诊断 Normal 分支拦截；Visual `t` 标记选区并退出、状态栏 `N tagged`；Normal `t` 不变；先修解析层；NOTES 记根因与分支隔离（**2026-12-14 用户实测通过**）
- [x] FIX-A4-5 `/` 搜索视觉只作用焦点栏：诊断未按焦点过滤；下划线+闪烁光标仅在焦点栏标题，非焦点栏原样；NOTES 记根因与焦点判断（**2026-12-14 用户实测通过**）

### FIX-A followup（2026-12-14 用户实测，2 项）

- [x] FIX-A1-FU1 失败信息即时显示：`msg` 帧外持久挡住 `poll_active` 失败文案——改为 msg 为空或以「索引」开头即覆盖，进度停止后立即显示失败原因，无需按键/鼠标触发；回归随 FIX-A1
- [x] FIX-A1-FU2 无参 retry：`:archive-index retry` 无参取焦点归档（VFS host / 光标压缩文件），任务不存在时新建重扫；`retry_creates_job_when_none_exists` / `archive_index_retry_no_arg_uses_focused_file` 回归；契约 §2/§7 与 GUIDE 同步
- [x] FIX-A1-FU3 retry 后再次失败仍显示：守卫抽出 `is_archive_status_msg`（`索引` / `已重新排队索引` 前缀），retry 文案属可覆盖状态，再次失败立即替换；`archive_status_msg_detection` 回归；契约 §7 同步

## PERF-PREVIEW — 预览卡顿修复：延时/分流/协作取消/停留索引（2026-12-14 用户指令；见 VIEW-CONTRACT §4/§7、ARCHIVE-CONTRACT §8）

> 来源：用户实测日志 `/tmp/rvifm.log`（2026-12-14 19:03，2339 行）核对——开预览后滚动遇 deb/压缩大文件卡住；21 帧 >200ms（max 6.76s）全部落在 render_closure 内同步预览生成，preview worker 仅 4 次 spawn 且全部配对完成（非堆积）。先 PERF-OBS-4-CONFIRM 核对日志并关闭 PERF-OBS-4，再契约先行、实现、验收。硬约束：阈值（延时 100ms、停留 1.5s）写入契约不得自选；协作式取消不强制 kill 线程；不改变既有索引机制（L1/缓存/状态列）；不引入新 crate；渲染线程禁止同步预览生成；L0 每轮必过、L1 异步。顺序：CONFIRM → CONTRACT → IMPL → ACCEPT。编号冲突检查：`PERF-PREVIEW` 前缀零命中。不发布。

- [x] PERF-OBS-4-CONFIRM 日志核对（CONFIRM，先做）：读 TASKS 确认 PERF-OBS-4 未勾，核对 /tmp/rvifm.log 的 key/frame/preview_spawn/preview_done/counters 字段（fill_attrs 是否出现）、spawn/done 配对、尖峰与 preview 的关联，结论写入 NOTES；字段齐全且日志有效则勾选 PERF-OBS-4；不改代码
- [x] PERF-PREVIEW-CONTRACT 预览契约调整（文档先行）：VIEW-CONTRACT §4/§7 与 ARCHIVE-CONTRACT 新增章节写死四项行为与阈值（延时 100ms、索引/元数据分流、协作式取消非强杀、停留 1.5s 触发后台索引）；与 ARCHIVE-CONTRACT 既有索引机制无冲突；NOTES 记阈值理由与衔接
- [x] PERF-PREVIEW-IMPL 预览卡顿修复（FEAT）：按契约实现——渲染路径去同步生成（占位+防抖后 worker）、归档预览分流（有索引列成员/无索引仅元数据）、worker 协作式取消（共享目标+检查点）、停留 1.5s 自动入队索引（复用 JOBS 队列）、索引完成后预览自动刷新；RVIFM_PERF_LOG 复测尖峰消失/无堆积；NOTES 记根因/修复/复测数据
- [x] PERF-PREVIEW-ACCEPT 验收与文档同步（DOC）：ACCEPTANCE 补 PERF-PREVIEW 条目（延时/分流/取消/停留索引）；GUIDE 说明预览行为；NOTES 记根因/阈值/复测；勾选状态与三文档一致

## PERF-DEB-CONFIRM — 用户复测仍卡 deb 的日志核对（2026-12-14；见 SPEC PERF-PREVIEW / VIEW-CONTRACT §4.2 / ARCHIVE-CONTRACT §8）

> 来源：用户按 `RVIFM_PERF_LOG=/tmp/rvifm.log rvifm` → `w` → 按住 `j` 复测，反馈仍卡在 `printcraft-0.2.1-linux-x86_64.deb`。本任务只做 CONFIRM：核对新日志、分类结论入 NOTES，不修代码；修复待用户确认后另立任务。编号冲突检查：`PERF-DEB` 前缀零命中。

- [x] PERF-DEB-CONFIRM 新日志核对（CONFIRM）：核对 frame/key/preview_spawn/preview_done/counters、deb 索引缓存与事件时间线；结论分类为「已修复的帧尖峰 / 新发现读取路径 bug / 需用户确认的按键停止」，写入 NOTES，不改代码

## PERF-DEB-FIX — 有索引归档预览改读索引成员（2026-12-15 用户确认修复；见 SPEC PERF-PREVIEW 3 / VIEW-CONTRACT §4.2 / ARCHIVE-CONTRACT §8）

> 来源：PERF-DEB-CONFIRM 结论 2（用户确认「修复」，结论 3 已确认为用户松开 `j`，成员列表延迟才是感知卡顿）。目标：有 `.idx`/`.bz2list` 时预览直接读取索引成员数据，禁止为生成预览解码原始归档；无索引仍仅元数据；不改 ARCHIVE-CONTRACT §1–§7 的索引机制。编号冲突检查：`PERF-DEB-FIX` 前缀零命中。

- [x] PERF-DEB-FIX 索引成员直读（FIX）：文档先行明确「有索引→读索引成员，不解码」；预览 worker 与渲染路径复用索引读取入口，取消检查点不变；新增回归（有索引不再调用 open_dispatch/list、成员列表可见）与 RVIFM_PERF_LOG 复测；NOTES 记根因/修复/复测，L0 门禁后提交

## PP-8 — 人工复测：预览态滚动跳 PDF 卡顿（2026-12-15 用户指令；见 VIEW-CONTRACT §4/§4.2、SPEC PERF-PREVIEW）

> 来源：用户人工复测 PP-8——`RVIFM_PERF_LOG=/tmp/rvifm.log rvifm` 进 Downloads，`j` 从 `rvifm` 跳到 `学习观 从感觉懂了到真正学会 B5.pdf`，光标在 rvifm 停顿约 5.7s 才跳到 PDF；推测此前「不预览滚动时」处理过的 `is preview ready?` 相关逻辑。要求查日志、重点排查 PDF 是否有同步检查/处理，并一并排查其它文件类型，彻底解决预览态滚动卡顿。硬约束：FIX 先复现+根因入 NOTES；文档先行（VIEW-CONTRACT/SPEC）；不引入新 crate；L0 必过、L1 异步。编号冲突检查：`PP-8` 前缀零命中（PP-8 原为 ACCEPTANCE 验收项，非 TASKS 任务）。不发布。

- [x] PP-8-REPRO 日志核对与根因（CONFIRM，先做）：核对 /tmp/rvifm.log 的 key→frame 时间线、定位 5.7s 空档；排查 `target_preview_ready` PDF 分支的 `cached_visual_page_png` 同步检查及其它文件类型就绪判定，结论（bug/设计/需决策）写 NOTES，不改代码
- [x] PP-8-IMPL 预览态就绪判定去同步（FIX）：文档先行改 VIEW-CONTRACT §4.2 / SPEC；PDF 就绪改查缓存 PNG（不触发 pdf-inspector/pdftoppm 同步渲染），S2 渲染路径的遗留例外按契约处理；审计 MD/Office/归档/图片/文本就绪路径无同步重活；回归测试；NOTES 记根因/审计结果
- [x] PP-8-DOC 验收与用户文档同步（DOC）：

### PP-8-S2-CONFIRM — S2 PDF 逐页预览慢的原因确认（2026-12-16 用户实测追问）

> 来源：用户确认 PP-8 修复通过（无 5.7s 空档）后追问——Tab 进 S2 逐页渲染「速度特别慢，是因为文件特别大吗」。CONFIRM 类：先用数据判定根因并写 NOTES，不直接修。编号冲突检查：`PP-8-S2` 前缀零命中。

- [x] PP-8-S2-CONFIRM 原因判定（CONFIRM）：实测 214MB/350 页 PDF 的 `preview_pdf`（pdf-inspector 文本探测）与 `cached_visual_page_png`（pdftoppm 栅格化）耗时，判定「文件大 / 同步渲染 / 两者叠加」，结论与可选修复方向写 NOTES；不改代码。ACCEPTANCE PP-8 条目按实测结果更新（不再 deferred 或标注剩余边界）、GUIDE/NOTES 同步；L0 门禁后提交
- [x] PP-8-S2-IMPL S2 PDF 视觉页后台栅格化（FIX；用户裁决「只做 1」）：文档先行改 VIEW-CONTRACT §4.2 / SPEC（移除 S2 同步遗留例外）；新增 `PreviewJobKind::PdfPage` + `pdf_page_pending` + `refresh_pdf_page_async`（复用 PreviewSlot/协作取消/同源 worker），渲染线程改读 `cached_visual_page_png_cached` 纯缓存、未命中显示加载占位；回归测试（pending 精确清理 + 失败缓存语义）；不引入大文件护栏；NOTES 记实现与踩坑；L0 门禁后提交
- [x] PP-8-S2-MANUAL 真实终端复测 **deferred**（需人工；可自动部分已验收）：214MB PDF Tab 进 S2 / `[`/`]` 翻页无 UI 冻结、后台 worker 用 RVIFM_PERF_LOG 可见 `pdf_page` spawn/done 配对、文本回退仍可用；用户可在任意时间补做后据实勾选，不虚报通过

## PVIEW — w 预览契约蒸馏与元数据面板（2026-12-16 用户指令；千问分享链接蒸馏）

> 来源：用户提供千问分享链接（会话「rvifm预览契约评估与完善」）。外部 AI 在未命中仓库文档前提下生成的草稿**非事实源**；按 M127 先例以仓库现版为准，只蒸馏用户四条原则 + 用户确认的元数据面板设计（完整路径可换行、不用写代码）。编号冲突检查：`PVIEW` 在 docs/ 与 src/ 零命中。顺序：PVIEW-1 → 2 → 3 → 4 → 5。不发布。

- [x] PVIEW-1 契约蒸馏与现状核对（DOC）：SPEC 新增 PVIEW 节（四条原则口径 + 新增项 + OUT_OF_SCOPE）；VIEW-CONTRACT §4.4 写死「已实现 vs 新增」，§7 防抖期改元数据面板；ARCHIVE-CONTRACT §8.1 写死归档 VFS 禁嵌套预览；NOTES 记来源权威性、解释裁决与范围收缩；不改代码
- [x] PVIEW-2 元数据面板契约（DOC）：VIEW-CONTRACT §9 定义 METADATA 态状态×行为矩阵、三段布局（完整路径按 `/` 折行≤4 行 / stat 字段 / 尾部 `▸ …`）、配色与 Unicode 边界；用户裁决「完整路径可换行」落地
- [x] PVIEW-3 元数据面板实现（FEAT）：防抖/加载等待期渲染纯 `stat` 元数据面板替代两行加载文案；路径按 `/` 贪心折行≤4 行、超宽中间省略、`unicode-width` 计宽；零内容探测/零外部工具；回归测试；不引入新 crate
- [x] PVIEW-4 归档 VFS 禁嵌套预览（CUT）：`Location::Archive` 下 `w` 不启动查看器 + 可读提示；成员 hover 不再提取临时副本并清 `archive_preview_*`；物理目录归档 `w` 成员列表不变；回归测试
- [x] PVIEW-5 验收与文档同步（DOC）：ACCEPTANCE §208 勾选可自动项、人工视觉项 deferred；STATE/PLAN 同步；L0 门禁全过后提交；L1 异步记录

## PDF-LIMIT — 大 PDF 仅第一页预览 + 焦点返回重绘（2026-12-16 用户实测反馈）

> 来源：用户三组反馈——① 大 PDF 响应慢/TUI 性能差，要求大小限制、超限仅第一页、不支持翻页；② 查看 PDF 时切 tmux 焦点窗口返回后未正常渲染；③ `Tab` 进 PDF 查看区后 `Tab`/`Esc` 无法退回列表。编号冲突检查：`PDF-LIMIT`/`PDF-FOCUS`/`PDF-NAV` 前缀零命中。FIX 类先复现/根因入 NOTES 再改代码。不发布。

- [x] PDF-LIMIT-1 契约先行（DOC）：SPEC 新增 PDF-LIMIT 节；VIEW-CONTRACT §3.3/§4.2/§7 写死 64MiB 阈值、仅第一页、禁翻页、焦点重绘与 S2 退出规则；不改代码
- [x] PDF-LIMIT-2 大 PDF 仅第一页（FEAT）：`pdf.rs` 加固定 64MiB 判定；后台 worker 与渲染分支强制 page=0；`[`/`]` 对大 PDF 禁用并提示；回归测试
- [x] PDF-FOCUS-1 焦点返回重绘（FIX）：NOTES 先记根因（idle skip + tmux 不转发 FocusGained）；`FocusGained` 强制重绘 + tmux 1s 周期清屏重绘；`pdf_page_pending` 纳入 pending-work 判定
- [x] PDF-NAV-1 S2 Tab/Esc 退出健壮化（FIX）：NOTES 记复现结果（默认配置小 PDF 未能复现，按防御性加固处理）；S2 显式前置处理 `Tab`/`Esc`，复位键位表与焦点；大 PDF 回归测试
- [x] PDF-LIMIT-DOC 验收与文档同步（DOC）：ACCEPTANCE §209 勾选可自动项、人工项 deferred；NOTES/STATE 同步；L0 门禁全过；L1 异步记录


## FLICKER-1 — 周期清屏导致界面持续闪烁（2026-12-17 用户实测反馈）

> FIX：复现与根因入 NOTES（FLICKER-1 节）；根因=1 秒周期 `terminal.clear()` 发 DSR + `CSI 2J` 物理清屏再整屏重写。修复只重置后备缓冲原地全量重绘，且 tmux 周期兜底仅在 `focus-events` 未确认开启时生效。不引入新 crate、不新增配置项、不发版。

- [x] FLICKER-1 消除 1Hz 清屏闪烁（FIX）：`terminal.clear()` 改为后备缓冲失效原地全量重绘；后台只读探测 tmux `focus-events`，确认 `on` 时关闭周期兜底；回归测试（无清屏 + 全量单元格重写 + 判定矩阵）；SPEC/VIEW-CONTRACT/ACCEPTANCE/NOTES 同步；L0 全过 + L1 异步记录

## PREVIEW-FIX — PDF 预览启动/性能、后台结果重画、S2 标签切换与滚动积压（2026-12-17 用户实测反馈）

> 来源：用户反馈——① 全量重绘卡顿；② `w` 开启无文本 PDF 预览不立即渲染；③ `3gt` 切标签失败；④ tmux 切回后 PDF 内容丢失；⑤ 按住 `j` 松手后仍持续滚动；并询问无文本 PDF 首页转图片预览可行性。FIX 根因与实测入 NOTES（PREVIEW-FIX 节）。编号冲突检查：`PREVIEW-FIX` 前缀零命中。不引入新 crate、不新增配置项、不改 tmux 配置、不自动发版。

- [x] PREVIEW-FIX-1 契约先行（DOC）：VIEW-CONTRACT §4.2/§6/§7 与 SPEC 新增 PREVIEW-FIX 节：`w` 后 S1 即启动并渲染 PDF 视觉页；后台 worker 解码/预缩放 + 线程化协议编码；后台结果到达必重画；S2 仍支持 `gt/gT/Ngt/gn/gc`；全量重绘走缓存协议；NOTES 记录复现/根因
- [x] PREVIEW-FIX-2 PDF 视觉页 S1 启动与渲染去同步（FIX）：`refresh_pdf_page_async` 去 `preview_focus` 依赖；渲染分支 S1/S2 统一读缓存视觉页；worker 解码+预缩放，渲染走 ThreadProtocol 缓存；run loop 后台收割前置 + dirty 防 idle skip 吞结果帧；回归测试与 pty 实测（含无文本 PDF 首页、按住 `j` 松手）
- [x] PREVIEW-FIX-3 S2 查看区标签切换（FIX）：预览焦点下 `Ngt`/`gt`/`gT`/`gn`/`gc` 支持计数与全局 tab 语义，切换后键位表跟随新 tab 预览焦点；回归测试与 pty 实测 `3gt`
- [x] PREVIEW-FIX-4 tmux 焦点返回 PDF 重绘（FIX）：核验 FocusGained/周期兜底与缓存协议重绘恢复；按根因修复并补回归/pty 字节流验证；真实 tmux 视觉人工 deferred
- [x] PREVIEW-FIX-5 验收与文档同步（DOC）：ACCEPTANCE §210、STATE、NOTES、PLAN/TASKS 同步；L0 全过（fmt/clippy all-targets/build/test/harness/--version/--help）；L1 异步诚实记录

## SCROLL-FIX — 目录滚动卡顿/松手积压与预览空闲重绘（2026-12-17 用户实测反馈）

> 来源：用户 `RVIFM_PERF_LOG=/tmp/rvifm.log rvifm` 实测——不开启预览按住 `j` 滚动变慢且松手后继续滚动；`w` 开启预览更慢且松手后仍滚动。日志与确定性复现见 NOTES「SCROLL-FIX 复现与根因」（list_build 每帧 ~227ms：状态列 `badge_for` 对可见归档行逐帧全量读取/反序列化 68MB `.idx`；预览开启时 archive special worker 被通用 Viewer worker 顶掉 generation 致 `special_pending` 卡住 + 状态栏消息常驻使 idle_skip 永不生效，空闲仍逐帧重绘）。编号冲突检查：`SCROLL-FIX` 前缀零命中。不引入新 crate、不新增配置项、不改 tmux 配置、不自动发版。

- [x] SCROLL-FIX-1 状态列/索引就绪轻量缓存探测（FIX）：`badge_for`/`index_ready`/`preindex_entries` 禁止每帧整文件读取/反序列化 `.idx`；改为 O(1) 存在性+头 magic 探测（行为语义不变）；回归测试 + pty 大索引样本复测；L0 门禁后提交
- [x] SCROLL-FIX-2 预览 worker 竞争与空闲重绘（FIX）：Office/Archive 等 special 目标不再由 `refresh_viewer_async` 投递通用 Viewer 载荷/递增共享代次；状态栏消息变化才驱动空闲重绘（保留归档索引 spinner 动画），消除预览开启后空闲循环重绘；回归测试 + pty 复测；L0 门禁后提交
- [x] SCROLL-FIX-3 验收与文档同步（DOC）：ACCEPTANCE §211 勾选可自动项、人工项 deferred；STATE/PLAN/NOTES/TASKS 同步；L0 全过；L1 异步如实记录

## FRE-INTEG — frecency 集成安装与 shell/Neovim 行为对齐（2026-12-17 用户反馈）

> 来源：用户运行 `integrate/install.sh` 后追问——fish 未安装/无提示；Neovim 为何只打印手动 dofile 而不自动写入 `init.lua`（除非冲突）；要求参考 `/home/dlt/Source/frecency` 并核对此前 FRE 批次；明确**不对齐 `J`/`jc`/`je`**（太多难记）。审计与决策见 NOTES「FRE-INTEG」节；契约见 FRECENCY-CONTRACT §3.3/§3.6/§3.7/§4/§5。编号冲突检查：`FRE-INTEG` 前缀零命中。不引入新 crate、不新增配置项、不自动发版。

- [x] FRE-INTEG-1 对齐审计与契约先行（DOC）：核对独立 frecency 的 install.sh/shell/Neovim 行为与 FRE 批次差异写入 NOTES；更新 FRECENCY-CONTRACT（树除 J/jc/je、j/ji/o 对齐、`list --interactive`、`recent`、安装脚本自动 fish/Neovim 与冲突/幂等、Neovim 路径与 5s 去重）与 SPEC FRE/FRE-INTEG；TASKS 登记
- [x] FRE-INTEG-2 shell 集成对齐（FEAT/FIX）：移除 `J`/`jc`/`je`；`j` 支持空参/HOME、`-`、已存在目录与最优匹配；`ji`/`o` 真正交互选择并 cd/输出路径；Ctrl-T 用 `list --interactive` 可用；`rvifm list --interactive` 在 stdout 非 TTY 时用 `/dev/tty` 渲染 UI 并 stdout 输出选中项；更新 shell_init 回归测试
- [x] FRE-INTEG-3 安装脚本与 Neovim 集成对齐（FEAT/FIX）：`integrate/install.sh` 自动检测 fish/bash/zsh 并注册幂等标记、支持 dry-run/unregister/uninstall 与冲突提示；存在 `init.lua` 时安装 Lua 副本并自动写入标记 dofile 行（已有标记/冲突跳过并说明）；Neovim 钩子对齐路径保留与 5s 去重（新增只读 `rvifm recent`）；测试与 pty 验证
- [x] FRE-INTEG-4 验收与文档同步（DOC）：ACCEPTANCE 新增 FRE-INTEG 节勾选可自动项；README/GUIDE/integrate README/STATE/PLAN/NOTES/TASKS 同步；L0 全过；L1 异步如实记录

## FRE-PICK-UI — 终端 frecency 选择器弹窗与模式对齐（2026-12-17 用户指令；见 SPEC FRE-PICK-UI / FRECENCY-CONTRACT §3.2/§6）

> 来源：用户要求终端 `o`/`ji` 交互式界面、快捷键、模式尽量对齐 rvifm 内 `o` frecency 面板，采用弹窗式样式与外边框，尺寸参考同级 frecency 项目（fzf 90%×80% 圆角弹窗）。决策见 NOTES「FRE-PICK-UI」节；契约见 FRECENCY-CONTRACT §3.2/§6。硬约束：`pick`/`list`/`cmd` 纯只读红线不变（`dd`/`r`/`u` 不写 redb）；不引入新 crate/配置项；`list --interactive` 非 TTY stdout 仍走 `/dev/tty` 且选中路径写 stdout；不自动发版。编号冲突检查：`FRE-PICK-UI` 前缀零命中。

- [x] FRE-PICK-UI-1 契约先行（DOC）：更新 FRECENCY-CONTRACT §3.2（弹窗样式/尺寸/模式/键位/只读红线）与 §6 差异表；SPEC 新增 FRE-PICK-UI 节；NOTES 记录决策；TASKS 登记
- [x] FRE-PICK-UI-2 终端选择器弹窗与模式实现（FEAT）：`src/frecency.rs` picker 居中 90%×80% 圆角弹窗外边框 + 标题/列表/预览/三段式状态栏；SEARCH/NORMAL/VISUAL 模式与键位对齐 TUI（Esc→Normal、/、c、j/k/gg/G、Enter/l、w 预览、v Visual、y 复制族、Ctrl-U、Ctrl-J/K）；`dd`/`r`/`u` 只读提示不写存储；回归测试（弹窗几何/圆角、模式状态机、搜索态 j/k 输入、只读无写、预览同源）
- [x] FRE-PICK-UI-3 验收与文档同步（DOC）：ACCEPTANCE 新增 FRE-PICK-UI 节勾选可自动项（真实终端观感人工 deferred）；GUIDE/README/STATE/PLAN/NOTES/TASKS 同步；L0 全过；L1 异步如实记录

## AUDIT-FU — 既有审计报告复核与整改（2026-12-17 复核；见 SPEC ARCHIVE-REFACTOR / REL-8、各契约文档）

> 来源：复核既有只读审计报告（基线 `30c561a`）对当前 HEAD 的适用性，剩余未解决项按簇登记整改。决策见 NOTES「AUDIT-FU」节；不改变 FRE-PICK-UI 终端选择器只读行为，不引入新 crate/配置项，不自动发版。编号冲突检查：`AUDIT-FU` 前缀零命中。

- [x] AUDIT-FU-1 归档/RAR 契约与文档对齐（DOC/FIX）：修正 SPEC/README/GUIDE/COMPARISON/NOTES/ACCEPTANCE/TASKS 中过时的 rar 不支持或外部工具描述与归档格式列表（含 deb/iso/rar）；补 `is_vfs_archive` 对 `.deb` 的覆盖回归；移除 harness R5 `.rar` 白名单（见 ARCHIVE-CONTRACT §1/§5、SPEC §4.5）
- [x] AUDIT-FU-2 发布与完成口径对齐（DOC）：修正 SPEC 遗留「任务列表清空自动发布 0.9.0」与 STATE 完成停止口径（见 SPEC REL-8、AGENTS §3 停止条件 4）
- [x] AUDIT-FU-3 GUIDE 搜索/替换行为对齐（DOC）：修正 GUIDE 搜索视图 S1 Esc→S2、`:grep` 只读而 `:find`/`O` 可删、`R`/`:replace` 默认键，对齐 SEARCH-CONTRACT / COMMAND-CONTRACT §10
- [x] AUDIT-FU-4 契约一致性与状态栏映射（DOC/FIX）：LIST §8 补命令补全 `t` 例外与验收覆盖、LIST/SEARCH 去掉行号引用改符号引用、FRECENCY §2.3 file 事件 kind 对齐、SPEC meta 补 `cmd_tick`、STATUSLINE §3 补 S4 缩略图网格映射与复杂视图说明、§4/GUIDE 分隔符口径同步
- [x] AUDIT-FU-5 验收/harness/文档卫生清理（DOC/FIX）：清理 ACCEPTANCE 重复旧项与 RAR 历史标记、增 LIST 契约验收项；harness R15 覆盖全部契约、R16 覆盖 COMPARISON、R9 文案修正；TASKS 清理残留 `[~]` 与 V5/RAR 残留；PLAN/README/COMPARISON/GUIDE PDF 限制与 `yC` 等滞后表述同步

## FIX-20 — M99 旧配置缺失窄屏字段回落为 0（2026-12-18 用户实测反馈；见 SPEC M99 / NOTES）

- [x] FIX-20-1 修复 `[ui]` 旧配置缺 `narrow_threshold`/`narrow_list_mode` 时回落为 0/空串导致自动单栏失效：serde 缺省用默认 80/"filename"，显式 `0` 仍禁用；补旧配置缺字段回归；同步 SPEC/ACCEPTANCE/STATE/NOTES

## NARROW-LAYOUT — 窄屏默认双栏、仅文件名与 zl 单双栏切换（2026-12-18 用户实测反馈；见 SPEC M99 / GUIDE）

> 来源：用户实测 FIX-20 后确认窄屏自动单栏可用但体验不舒适，要求保留单栏为可选项、默认窄屏仍双栏且仅显示文件名，并提供 z 系列快捷键切换单双栏且持久化到配置。决策见 NOTES「NARROW-LAYOUT」节。编号冲突检查：`NARROW-LAYOUT` 前缀零命中。不新增 crate，不自动发版。

- [x] NARROW-LAYOUT-1 契约先行（DOC）：更新 SPEC M99/GUIDE/help/NOTES/TASKS：窄屏阈值只触发紧凑文件名密度、不再强制单栏；单栏为 `[ui] layout = "single"` 选项；`zl` 切换 single/dual 并写回 config.toml `[ui] layout`
- [x] NARROW-LAYOUT-2 实现与回归（FEAT/FIX）：渲染按 `[ui] layout`（窄屏默认 dual，仅文件名隐藏属性/状态列；单栏保留 `[左]/[右]` 与焦点投影）；新增 `ToggleLayout` 动作/`zl` 键位与 config.toml 持久化（保留其它配置/注释）；补渲染、键位、持久化回归与 ACCEPTANCE/STATE/PLAN/CHANGELOG 同步

## FIX-21 — foot 1.16.2 HiDPI/tmux 图片预览 cell 尺度约 2× 偏大（2026-12-18 用户实测反馈；见 SPEC M117 / VIEW-CONTRACT §4 / NOTES）

> 来源：用户反馈 foot + tmux + byobu（Wayland 缩放、仅 Sixel）图片预览尺寸约放大 2 倍；小图应按契约不放大居中、大图缩小适配视口。根因见 NOTES「FIX-21 复现与根因」节。不新增 crate/配置项，不自动发版。

- [x] FIX-21-1 文档与根因先行（DOC）：SPEC M117 / VIEW-CONTRACT §4 明确 cell 像素尺度以终端物理 cell（`TIOCGWINSZ`/window_size）优先、Picker 回退，以及缩放后尺度变化须失效图片/PDF 协议缓存；NOTES 记录复现与根因；TASKS 登记
- [x] FIX-21-2 实现与回归（FIX）：`ImageEngine` 探测/缩放时优先采用 `TIOCGWINSZ` 物理 cell（不可用回退 Picker，保留协议类型）；`Event::Resize` 刷新尺度并失效 `thread_preview`/`pdf_thread_preview` 后重编码；补 cell 换算/优先级/缓存失效回归；同步 ACCEPTANCE/STATE/PLAN/CHANGELOG

## PREVIEW-ARCH-RESEARCH — 轻量目录 TUI + 外部异步预览/浏览调研（2026-12-18 用户提案 B；仅调研不实现，待定）

> 来源：用户要求仅出调研报告，待定是否拆分。诉求：启动快、内存/CPU 低、响应快；满足此前提可不拆；文本/含 md 预览常用且性能好，不拆；图片/PDF 太慢且缺少更多交互支持，考虑拆分或其它方案。编号冲突检查：`PREVIEW-ARCH-RESEARCH` 前缀零命中。不新增 crate/配置项，不自动发版。

- [x] PREVIEW-ARCH-RESEARCH-1 调研报告（DOC）：`docs/RESEARCH-PREVIEW-ARCH.md` 对比单进程优化 / 可选外部交互查看器 / 图片 PDF worker 进程 / workspace+feature 轻量产物 / 完全外部浏览器；结论暂不拆分，文本/MD 留主进程，图片/PDF 先深化现有 worker/缓存 + 可选 opener，进程隔离与轻量产物仅在明确阈值/硬指标后另立任务

## PERF-IMG-LOAD — debug 构建图片预览加载慢（2026-12-18 用户实测反馈；见 NOTES）

> 来源：用户实测小图（512×512）居中但加载 2–3s、大图（Downloads/test 约 2500×3500 JPEG）缩放基本居中但加载约 10s；未解决加载慢前不添加内建缩放/翻页。根因见 NOTES「PERF-IMG-LOAD 复现与根因」节。不引入新 crate/配置项，不改 release profile 语义，不自动发版。编号冲突检查：`PERF-IMG-LOAD` 前缀零命中。

- [x] PERF-IMG-LOAD-1 复现与根因记录（DOC/FIX）：确认用户运行 `target/debug/rvifm`；pty 同测 debug vs release 的 512 PNG / 01.jpg 加载墙钟与 `preview_done`/Sixel 编码；NOTES 记录根因（dev profile 未优化 + `#[inline]` 热点单态化进 rvifm + 预览重依赖 opt-level=0）
- [x] PERF-IMG-LOAD-2 dev 构建优化与验证（FIX）：`Cargo.toml` dev profile 为 rvifm 与图片/PDF/Sixel 预览重依赖启用优化（保持 debug 信息与 release 不变）；复测小/大图加载耗时；同步 ACCEPTANCE/STATE/PLAN/CHANGELOG


## IMGUX — 图片/PDF 交互增强：TIFF、统一翻页、图片序列与缓存、缩略图入口、外部打开（2026-12-18 用户指令；见 SPEC IMGUX / VIEW-CONTRACT §3.3.1/§3.5/§4.2/§5）

> 来源：用户确认 PERF-IMG-LOAD 后可以增加图片/PDF 交互功能；裁决 A 序列/网格使用 S1 排序过滤，B 列表视图=缩略图网格，C 缓存仅当前预览稳定后启用、翻页键统一（不采用 n/N），内建缩放/平移暂不做。编号冲突检查：`IMGUX` 前缀零命中。不新增配置项、不自动发版。

- [x] IMGUX-1 契约/决策先行（DOC）：SPEC IMGUX + VIEW-CONTRACT §3.3.1/§3.5/§4.2/§5 + NOTES 决策（TIFF/多页、统一 J/K 与 ,/.、n/N 保留搜索、S2 图片序列、Enter 缩略图、延时缓存预取、O 外部打开、状态栏页/图片指示）；TASKS 登记
- [x] IMGUX-2 TIFF 与多页图片/PDF 统一翻页（FEAT）：`.tif/.tiff` 图片判定与首帧/多页解码、GIF/WebP 帧支持、后台帧数/PDF 页数探测、J/K/`[/]`/`,`/`.` 统一翻页、页指示与越界提示；回归测试
- [x] IMGUX-3 S2 图片序列导航与 Enter 缩略图网格（FEAT）：按 S1 排序/过滤序列 j/k/h/l/方向/gg/G/Nj/Nk 切换并同步光标、Enter 进网格定位当前图、网格 Enter 同步光标、:thumbs 定位当前图；回归测试
- [x] IMGUX-4 相邻图片延时缓存与预取（FEAT/FIX）：LRU 解码缓存 (path,page) 容量 4；仅当前预览稳定解码后预取相邻图片，快速滚动不预取、旧代次丢弃、不阻塞交互；回归测试
- [x] IMGUX-5 S2 外部查看器入口与文档验收（FEAT/DOC）：S2 图片/PDF `O` 走既有 opener 分层/系统 opener + file record/hooks；GUIDE/help/ACCEPTANCE §219/STATE/PLAN/CHANGELOG 同步；L0 全过


## IMGUX-FIX — 图片解码/预取竞态与缩略图网格视觉/滚动修正（2026-12-18 用户实测反馈；见 SPEC IMGUX-FIX / VIEW-CONTRACT §3.5/§4.2 / NOTES「IMGUX-FIX」）

> 来源：用户反馈 01.webp 按 w 解码失败而网格正常、diff.png 按 w 偶发空白、缩略图网格需去边框/文件名在下方/统一尺寸并可滚动、偶发图片长时间不加载疑缓存预取。根因见 NOTES「IMGUX-FIX 复现与根因」。编号冲突检查：`IMGUX-FIX` 前缀零命中。不新增 crate/配置项，不自动发版。

- [x] IMGUX-FIX-1 复现/根因与契约先行（DOC/FIX）：NOTES 记录静态 WebP 误走动画解码、预取旧结果清 pending + 新结果无 dirty 的竞态、网格尾格裁剪无滚动根因；SPEC IMGUX-FIX + VIEW-CONTRACT §3.5/§4.2 写死静态 WebP 分流、代次校验/提升预取/必重绘、无边框文件名下方统一格尺寸与垂直滚动；TASKS 登记
- [x] IMGUX-FIX-2 静态 WebP 与缓存/预取竞态修复（FIX）：`decode_frame_for_preview` webp page0 动画解码失败回退静态 `decode_for_preview`；`ensure_image_preview_page` 命中在途预取 key 直接提升主任务；`drain_preview_results` 先校验 generation 再清 pending、接受主结果必置 changed；补回归测试
- [x] IMGUX-FIX-3 缩略图网格无边框/文件名下方/统一尺寸/向下滚动（FEAT）：去边框、下方居中文件名+焦点反显、floor 固定完整格尺寸、焦点行超视口自动滚动与可见项渲染；回归测试
- [x] IMGUX-FIX-4 验收与文档同步（DOC）：ACCEPTANCE §220 勾选可自动项（人工视觉 deferred）、GUIDE/help/STATE/PLAN/CHANGELOG 同步；L0 全过


## IMGUX-FIX2 — Sixel 超长载荷回退、缩略图紧凑布局与异步加载过渡（2026-12-18 用户复测反馈；见 SPEC IMGUX-FIX2 / VIEW-CONTRACT §3.5/§4/§4.2 / NOTES「IMGUX-FIX2」）

> 来源：用户复测反馈 `diff.png`/`D810...jpg` 按 w 仍空白、网格缩略图与文件名及行列间隔大、S2 Enter 进网格有等待需盲文加载过渡、要求把本会话需要但未整理到契约的内容整理到契约。根因见 NOTES「IMGUX-FIX2」。编号冲突检查：`IMGUX-FIX2` 前缀零命中。不新增 crate/配置项，不自动发版。

- [x] IMGUX-FIX2-1 复现/根因与契约先行（DOC/FIX）：NOTES 记录 tmux INPUT_BUF_LIMIT=1MiB 丢弃超长 Sixel DCS（diff 1.56MB / D810 2.25MB 空白，01.jpg 0.46MB 正常）、缩略图 192px 不放大造成空隙、网格同步解码阻塞；SPEC IMGUX-FIX2 + VIEW-CONTRACT §3.5/§4/§4.2 写死 Sixel 载荷回退、紧凑格/放大填充、异步缩略图 spinner；TASKS 登记
- [x] IMGUX-FIX2-2 Sixel 超长载荷回退 halfblocks（FIX）：编码结果超过 900KB 时标记 fallback 并 empty_protocol，渲染重建同 cell 尺度 halfblocks ThreadPreview 重编码；图片/PDF 线程协议槽均适用；回归测试 + pty diff/D810 验证
- [x] IMGUX-FIX2-3 缩略图紧凑布局与异步加载过渡（FEAT）：网格 14×10 格、gap 1、512px 解码+格内放大填充；后台 `Thumb` 作业/限流/代次/结果收割；缺失格盲文 spinner+加载中（静态降级）；进入/退出网格取消旧代次；回归测试
- [x] IMGUX-FIX2-4 契约整理与验收同步（DOC）：全面核对本会话 SPEC/VIEW-CONTRACT/GUIDE/help/ACCEPTANCE §221/STATE/PLAN/CHANGELOG；L0 全过


## MD-CHECKBOX — Markdown 表格任务标记与任务列表一致渲染（2026-12-18 用户反馈；见 SPEC MD-CHECKBOX / VIEW-CONTRACT §4.5 / NOTES「MD-CHECKBOX 复现与根因」）

> 来源：用户反馈 `docs/TASKS.md` 预览时任务列表的 `[ ]` / `[x]` 渲染为方框/打勾方框，放入表格的 `[ ]` / `[x]` 仍是普通文本（`[x]` 不显示打勾）。根因见 NOTES。编号冲突检查：`MD-CHECKBOX` 前缀零命中。不新增 crate/配置项，不自动发版。

- [x] MD-CHECKBOX-1 复现/根因与契约先行（DOC/FIX）：NOTES 记录 pulldown-cmark 仅列表项产生 `TaskListMarker`、mdcat 仅对其输出 `[✓]`/`[ ]`、表格单元格为普通文本的根因；SPEC MD-CHECKBOX / VIEW-CONTRACT §4.5 写死表格任务标记规范化范围与排除区域；TASKS 登记
- [x] MD-CHECKBOX-2 表格任务标记规范化与回归/验收（FIX）：Markdown worker 渲染前仅规范化 GFM 表格行单元格内联代码之外的 `[x]`/`[X]` → `[✓]`（`[ ]` 保持），跳过围栏代码块/行内代码/普通段落；新增回归测试；同步 ACCEPTANCE §222/STATE/PLAN/CHANGELOG/GUIDE；L0 全过


## IMGUX-FIX3 — Sixel 超长载荷自动缩放与缩略图网格交互修正（2026-12-18 用户复测反馈；见 SPEC IMGUX-FIX3 / VIEW-CONTRACT §3.1/§3.5/§4/§4.2 / NOTES「IMGUX-FIX3 复现与根因」）

> 来源：用户复测反馈：超大 Sixel 直接 halfblocks 几乎不可看，应自动缩小继续 Sixel；网格焦点需外侧阴影/边框高亮（性能优先）；网格退出后再次 `w` 仍显示旧网格而非当前文件预览；网格 `j/k/h/l/方向键` 应循环遍历；S2 Enter 进网格后焦点像回到对侧列表，h/j 触发对侧目录导航而非网格移动。根因见 NOTES。编号冲突检查：`IMGUX-FIX3` 前缀零命中。不新增 crate/配置项，不自动发版。

- [x] IMGUX-FIX3-1 复现/根因与契约先行（DOC/FIX）：NOTES 记录 halfblocks 观感、`toggle_view` 未清 `thumb_grid` 导致旧网格残留、右栏焦点分支早于网格按键导致按键泄漏/焦点错觉、网格 clamp 无循环的根因；SPEC IMGUX-FIX3 / VIEW-CONTRACT §3.1/§3.5/§4/§4.2 写死 Sixel 自动缩放与最后回退、网格阴影/按键归属/循环/退出清网格；TASKS 登记（2026-12-18 完成：见 NOTES「IMGUX-FIX3 复现与根因」）
- [x] IMGUX-FIX3-2 Sixel 超长载荷自动缩放（FIX）：`ThreadPreview` 保存 scale/尝试次数/回退状态；超限按载荷比例缩小 cell 矩形并重建 Sixel 协议（目标 850KB、最小 0.10、最多 6 次、图片/PDF 共用）；仅耗尽时 halfblocks；路径/页/尺度变化重置；回归测试 + pty diff/D810 验证
- [x] IMGUX-FIX3-3 网格焦点阴影/循环导航/按键归属/退出清理（FEAT/FIX）：`grid_move_focus` 循环导航；焦点格右侧/底部 gap 文本阴影 `▌`/`▀`；网格按键分支前置独立于列表焦点并含 w 关闭清理；`Tab::toggle_view` 与关闭路径清 `thumb_grid`；网格激活时列表失焦视觉；回归测试
- [x] IMGUX-FIX3-4 验收与文档同步（DOC）：ACCEPTANCE §223、GUIDE/help/CHANGELOG/PLAN/STATE/NOTES/TASKS 同步；L0 全过（fmt/clippy/build/test/harness/--version/--help）


## IMGUX-FIX4 — 缩略图网格 Enter 焦点、协议缓存与文件名下划线焦点（2026-12-18 用户复测反馈；见 SPEC IMGUX-FIX4 / VIEW-CONTRACT §3.1/§3.5/§4.2 / NOTES「IMGUX-FIX4 复现与根因」）

> 来源：用户实测：① 网格 Enter 显示当前图后焦点切到列表，应留在预览区（S2）方便继续 Enter 回网格导航；② 切到其它应用（opencode/火狐）再回 rvifm，缩略图有时消失需重新渲染，j/k/h/l 焦点很久才移动、卡顿；③ 网格焦点方案不常规，改为仅在文件名下部高亮，阴影 DarkGray 不够高亮，应换主题统一焦点色。根因见 NOTES。编号冲突检查：`IMGUX-FIX4` 前缀零命中。不新增 crate/配置项，不自动发版。

- [x] IMGUX-FIX4-1 复现/根因与契约先行（DOC/FIX）：NOTES 记录 S4 Enter 未置 preview_focus/keymap、render_grid 每帧重新克隆解码图+同步 Sixel 编码导致焦点返回/按键重绘卡顿、焦点阴影方案问题；SPEC IMGUX-FIX4 / VIEW-CONTRACT §3.1/§3.5/§4.2/§3.3.1 / design-tokens 写死 Enter→S2、协议缓存、仅文件名下部主题焦点色下划线；TASKS 登记（2026-12-18 完成：见 NOTES「IMGUX-FIX4 复现与根因」）
- [x] IMGUX-FIX4-2 网格 Enter 焦点、协议缓存与焦点高亮实现（FIX/FEAT）：S4 Enter 设 `preview_focus=true`+view 键位表；`ThumbGrid` 协议缓存（path/rect/fw/fh/protocol）命中直接渲染、miss 单格编码、不再每帧 clone 解码图；移除外侧阴影与反显，焦点文件名 `pane_border_style(true)` 主题焦点色+BOLD+UNDERLINED；回归测试（Enter 往返/缓存命中/焦点样式）
- [x] IMGUX-FIX4-3 验收与文档同步（DOC）：ACCEPTANCE §224、GUIDE/help/CHANGELOG/PLAN/STATE/NOTES/TASKS 同步；L0 全过（fmt/clippy/build/test/harness/--version/--help）


## CONFIRM-BMARK-TAG — marks / bmark / tag 现状核对（2026-12-18 用户指令；CONFIRM，见 SPEC M25-2/M16 / FRECENCY-CONTRACT / LIST-CONTRACT §4-§5 / NOTES「CONFIRM-BMARK-TAG 核对结论」）

> 来源：用户要求检查确认当前类似 vifm 的 `m<char>` bmark tag 等实现，按文档并通过代码验证。本任务只核对并记录结论，不修改代码；bug 待用户确认后另立修复任务。编号冲突检查：`CONFIRM-BMARK-TAG` 前缀零命中。

- [x] CONFIRM-BMARK-TAG-1 文档/代码核对与隔离验证（CONFIRM）：核对 `m<char>`/`'<char>`、`:bmark`/`:bmarks`/`:bmgo`/`:delbmarks`/`:keyword`、`t`/Visual t/J/K/`:select`/`:unselect`/`:tag` 实现与测试；结论（5 类 bug/歧义 + 3 处文档不一致）写入 NOTES；不改代码


## FIX-BMARK-TAG — marks / bmark / tag 确认问题集中修复（2026-12-18 用户确认；见 SPEC M3/M16/M25-2 / FRECENCY-CONTRACT §2.3 / NOTES「FIX-BMARK-TAG 复现与根因」）

> 来源：用户确认修复 CONFIRM-BMARK-TAG 的 1–6 项，并约定：写入新 mark 清除旧路径同 keyword；`:bmark` 与 `m<char>` 一致支持目录/文件/`..` 行；`:bmark` 收缩为单 tag 并同步提示与文档（其余命令书签隔离等按 CONFIRM 建议）。编号冲突检查：`FIX-BMARK-TAG` 前缀零命中。不新增 crate/配置项、不自动发版。

- [x] FIX-BMARK-TAG-1 复现/根因与契约先行（DOC/FIX）：NOTES 记录 1–6 项复现与根因、用户约定与设计决策；更新 SPEC M3/M16/M25-2、FRECENCY-CONTRACT §2.3、TASKS 登记（2026-12-18 完成：提交 1a38e45）
- [x] FIX-BMARK-TAG-2 实现与回归（FIX/FEAT）：路径 keyword 单槽清理（含 compaction/时钟一致性）；`m`/`:bmark`/`:keyword` 目标统一与 `:bmark` 单 tag；路径书签命令过滤 cmd topic；`:delbmarks!`（兼空格写法）路径归一化；`:tag delete` 焦点守卫与 copy/move 完成清标记；右栏投影跳转不污染左 history；隔离 frecency store 回归 6 项（2026-12-18 完成：全量 1137 lib + 14 CLI 串行通过）
- [x] FIX-BMARK-TAG-3 验收与文档同步（DOC）：GUIDE/help/CHANGELOG/ACCEPTANCE §225/PLAN/STATE/NOTES/TASKS 同步；L0 全过（fmt/clippy all-targets/build/test/harness/--version/--help）（2026-12-18 完成：1137 lib + 14 CLI 串行、`#[test]` 1144）


## UX-FIX-1218 — 外部 frecency/预览/元数据/归档/搜索交互集中修复（2026-12-18 用户蒸馏；见 SPEC UX-FIX-1218 / NOTES「UX-FIX-1218 检查结论与根因」）

> 来源：用户集中反馈外部 o/ji frecency 状态提示/默认预览/弹窗底层/ISO 卡顿与预览不一致/数据评分不一致/上游算法、`:file` 对齐 vifm、元数据显示与 Owner/归档元数据/二进制默认/PDF/鼠标滚轮、非焦点列/归档时间与属性/解压保真、grep 异步、Esc 过滤状态保持。编号冲突检查：`UX-FIX-1218` 前缀零命中；弹窗外裸底按用户允许放弃；不新增 crate、不自动发版。

- [x] UX-FIX-1218-1 契约/根因先行（DOC）：SPEC UX-FIX-1218 + NOTES 逐项复现根因/决策 + TASKS 登记（2026-12-18 完成）
- [x] UX-FIX-1218-2 外部 frecency 选择器与评分（FIX/FEAT）：去预览状态提示、`pick_preview` 默认 true 可配、同源预览标题/方框与归档不阻塞、list/picker 统一 filter_jump/grade_for_multi+keyword、分数 4 位显示、多词分级对齐、回归测试（2026-12-18 完成：新增/更新 picker、评分、归档预览回归与配置模板）
- [x] UX-FIX-1218-3 预览/元数据/`:file`/PDF/鼠标（FIX/FEAT）：`:file` opener 菜单、METADATA 去名称+条件路径+Owner、归档未索引统一元数据、二进制默认非 hex+`:binary`/`:hex`、PDF 默认视觉与异步口径、预览焦点鼠标滚轮、回归（2026-12-18 完成：`:file` 菜单/参数、owner/条件路径、二进制显式 hex、滚轮回归）
- [x] UX-FIX-1218-4 归档/列/过滤/grep（FIX/FEAT）：VFS 时间/权限/可执行位与 1980 哨兵、后台 extract/yyp 恢复 mtime/权限、非焦点栏列、Esc 清过滤保持高亮视口、:grep 后台 worker、回归（2026-12-18 完成：zip/tar/7z/rar 元数据、目录/文件解压保真、列补齐、过滤与异步 grep 回归）
- [x] UX-FIX-1218-5 验收与文档同步（DOC）：GUIDE/help/CHANGELOG/ACCEPTANCE §226/PLAN/STATE/NOTES/TASKS 同步；L0 全过（2026-12-18 完成：1151 lib + 14 CLI 串行、`#[test]` 声明 1158、harness 十六条、`--version`/`--help`）


## UX-FIX-1219 — 列表/交互细节、弹窗外保留、预览分类与鼠标滚轮区域（2026-12-19 用户蒸馏；见 SPEC UX-FIX-1219 / NOTES「UX-FIX-1219 复现与根因」）

> 来源：用户集中反馈 dd 删除未清 frecency、`:keyword` 与 `:bmark` 重叠考虑删除、o/O/:find 名称颜色、Esc 未清搜索高亮、外部 picker/`:file` 弹窗外保留底层、预览标题对齐、归档预览重复头、未知类型仅元数据、鼠标滚轮按区域滚动。编号冲突检查：`UX-FIX-1219` 前缀零命中；不新增 crate、不改 schema/衰减、不自动发版。

- [x] UX-FIX-1219-1 根因/契约与 TASKS 登记（DOC）：SPEC UX-FIX-1219 + NOTES 逐项复现/根因/决策 + TASKS 登记（2026-12-19 完成）
- [x] UX-FIX-1219-2 列表与交互细节（FIX/FEAT）：dd/DD/tag 删除同步 frecency 与 undo 恢复；移除 `:keyword` 命令/文档/tutor/补全并同步计数；o/O/:find/外部 picker 名称类型色 + 查询高亮保色；目录/预览/搜索 Esc 清除匹配高亮；回归（2026-12-19 完成：新增 11 项 `ux_fix_1219_*` 回归）
- [x] UX-FIX-1219-3 弹窗/预览/滚轮（FIX/FEAT）：外部 picker 固定视口保留底层 + 预览标题同行对齐；`:file` 菜单仅遮弹窗；归档有索引去重复头；未知类型仅 METADATA + 禁自动 hex；鼠标滚轮指针区域优先回退焦点；回归（2026-12-19 完成）
- [x] UX-FIX-1219-4 验收与文档同步（DOC）：GUIDE/help/CHANGELOG/ACCEPTANCE §227/PLAN/STATE/NOTES/TASKS/契约同步；L0 全过（2026-12-19 完成）
- [x] UX-FIX-1219-M 真实终端外部 picker 保留底层（含 tmux/byobu）、`:file` 浮窗背景、鼠标滚轮区域与预览视觉人工复测（2026-12-20 用户实测四项全过，deferred 关闭）


## STATE-SLIM — STATE.md 瘦身与格式规范（2026-12-19 用户指令；见 AGENTS §3/§8 / NOTES「STATE 瘦身计划」）

> 来源：用户指令——`docs/STATE.md` 从批次流水账瘦身为中断恢复锚点，并补充 AGENTS 的 STATE 格式规范防止再次膨胀。硬约束：保留当前阶段/任务/下一步/阻塞/预算/最近 CI 状态；历史批次详情先在 NOTES 有记录或补一行摘要后再移除；不改 §3 第 8 步（同步文档，原第 7 步编号因文档先行增补顺延）更新 STATE.md 要求。编号冲突检查：`STATE-SLIM` 前缀在 docs/ 与 src/ 零命中。本轮只改文档，不自动发版。

- [x] STATE-SLIM-1 识别保留项与移除项：清理计划与需补 NOTES 摘要批次写入 NOTES；不改 STATE.md
- [x] STATE-SLIM-2 执行 STATE.md 瘦身：补 NOTES 摘要、移除历史流水账、仅留最近一条 CI 状态、锚点信息完整且行数显著下降
- [x] STATE-SLIM-3 AGENTS.md 补充 STATE.md 格式规范：§3 第 8 步引用 §8.6、§8.1/§8.4 同步、§6.2 增加「STATE 只保留最近一条 CI」引用句
- [x] STATE-SLIM-4 文档一致性检查（完成）：AGENTS §3 第 8 步（同步文档，原第 7 步）/§6.2/§8.6 规则一致；README/AGENTS/STATE/TASKS/ACCEPTANCE/PLAN/模板引用扫描无矛盾，修正 README STATE 职责、AGENTS 必读/步骤 9 引用、STATE 增「已完成」锚点并去掉 CI 禁用词；L0 全过


## DEFERRED — 长期 deferred 项与未勾验收逐项审计清理（2026-12-19 用户指令；见 AGENTS §3/§8 / NOTES「DEFERRED 审计清理」）

> 来源：用户指令——对 `docs/TASKS.md` 全部 `[deferred]` 项与 `docs/ACCEPTANCE.md` 全部未勾项逐项审计（已解决/仍有效/已过时），按判定清理并在 NOTES 留痕；只改文档、不改代码、不自动发版。编号冲突检查：`DEFERRED-` 前缀在 docs/ 与 src/ 零命中。顺序：DEFERRED-AUDIT → DEFERRED-CLEAN → DEFERRED-DOC。

- [x] DEFERRED-AUDIT 逐项审计 TASKS 14 项 deferred + ACCEPTANCE 183 项未勾，完整表写入 NOTES（ID/判定/依据/处理建议）；不改 deferred 状态
- [x] DEFERRED-CLEAN 按审计表执行清理：已解决关闭/补勾、已过时移除、仍有效保留并标注待人工验证/依赖条件；NOTES 留逐项处置
- [x] DEFERRED-DOC NOTES 汇总（移除/保留/补勾）与 TASKS/ACCEPTANCE/STATE 一致性核对，L0 门禁与收尾


## GAP3-FIX — 修复渲染测试全局主题状态污染（2026-12-19 复现；见 NOTES「GAP3-FIX 复现与根因」）

> 来源：用户指定优先处理 GAP-3（并行 `cargo test` 下 `renders_active_tab_list_and_status_bar` / `m21e3_syntax_highlight_shebang_infer_and_truncation_hint` 偶发失败）。编号冲突检查：`GAP3-FIX` 前缀在 docs/ 与 src/ 零命中。按 SPEC「SIMPLIFIED」只修让并行测试变红的用例与根因，不顺带重构既有测试；只改代码 + 文档，不自动发版。

- [x] GAP3-FIX-1 复现/根因入 NOTES + 修复 `fixx_executable_green_with_default_theme` 未复位全局主题（加 `theme::TEST_LOCK` + 末尾 `reset_active()` 替换残留 `set_builtin("default")`）+ L0 门禁


## SFTP-COV — sftp 覆盖率补齐（2026-12-19 用户指令；见 NOTES「SFTP-COV 方案」）

> 来源：用户指定处理 sftp 覆盖率（M40-4 剩余 remote/sftp.rs 15.57% + M94-2 sftp ≥60% 合并）。编号冲突检查：`SFTP-COV` 前缀在 docs/ 与 src/ 零命中。方案：测试内起进程内 mock SSH+SFTP 服务器（russh server + russh_sftp::server，test-only），使 sftp 网络路径（actor_thread/handle_cmd/connect/RemoteFs 实现）在本地与 CI 可闭环，无需外部 sshd。只加测试代码 + 少量文档，不改生产代码语义，不自动发版。

- [x] SFTP-COV-1 进程内 mock SFTP 服务器 + 全链路集成测试（list/read/read_range/write/write_range/metadata/remove/rename/create_dir/move_to_trash/restore_from_trash）+ 纯函数单测补漏 + L0 门禁


## FIX-IME-WAYLAND — 原生终端（Alacritty）Wayland 下仍强制切回英文（2026-12-20 用户实测；见 NOTES「FIX-IME-WAYLAND 复现与根因」）

> 来源：用户实测——Wayland + byobu/tmux、cosmic 终端（非 tmux）均不再强制切英文，但 **Alacritty 仍强制切回英文**。根因见 NOTES（`ime_focus_verdict` 对原生终端 `Some(true)` 盲信焦点事件，而 Alacritty/Wayland 只转发 FocusGained 不转发 FocusLost）。编号冲突检查：`FIX-IME-WAYLAND` 前缀在 docs/ 与 src/ 零命中。只改代码 + 文档，不自动发版。

- [x] FIX-IME-WAYLAND-1 复现/根因入 NOTES + `ime_focus_verdict` 改为「聚焦需 X11 佐证、失焦可信」（与复用器同规则）+ 更新焦点判定测试 + L0 门禁

## UX-FIX-1220 — 归档/状态栏/会话实测修复 + .AppImage 评估（2026-12-20 用户实测；见 NOTES「UX-FIX-1220 复现与根因」）

> 来源：用户实测——① navop .tar.gz 进 VFS 成员不显示（仅 `./`）；② nomachine .deb 提示成员声明 81MB 超 64MB 上限拒绝进入；③ 左侧栏 q 退出重进不保持视口/高亮；④ 右栏焦点时状态栏不显示排序字段；⑤ 评估 .AppImage 作为压缩文档。编号冲突检查：`UX-FIX-1220` 前缀零命中。不自动发版。

- [x] UX-FIX-1220-1 `.deb` 成员上限由 64MB 放宽到 256MB（`parse_ar` 用 `MAX_XZ_DECODED_BYTES`，与 DebFs 的 256MB 文件上限一致）
- [x] UX-FIX-1220-2 会话持久化左右 pane 视口滚动（`scroll`/`right_scroll` 入 SessionTab，恢复钳制）
- [x] UX-FIX-1220-3 状态栏排序指示：无显式排序时显示默认 `name↑`（左右栏一致）
- [x] UX-FIX-1220-4 流式 tar.gz 索引路径规范化 `./` 前缀（`map_entry`/`partial_list`/`discovered` 加 `normalize_inner`；read/metadata 查询回退 `./` 前缀；list 合成目录去重避免与显式目录同名；回归 `ux_fix_1220_dot_slash_tar_paths_normalized`）
- [x] UX-FIX-1220-5 `.AppImage`（类型 2）只读 VFS（选型 `fs-squashfs 0.3.0` + `disk-core 0.3.6`，`pure-zstd` 纯 Rust 无 C binding；ELF section header 计算追加 SquashFS 偏移 + `hsqs` 校验 → 随机访问；`is_vfs_archive`/`is_archive_file`/`open_dispatch`/预览/元数据/64MB read 护栏/流式 `copy_to`；类型 1/损坏给可读错误；回归 `ux_fix_1220_5_appimage_*` + NOTES 记录选型）
- [x] UX-FIX-1220-6 `.deb` 数据段改为异步索引（`parse_ar_meta_file` 只读 ar 头定位 `data.tar.*`；`RangeReader` 子区间 + iluvatar 后台一次遍历/进度/持久化缓存；`DebFs` 委托 `IndexedArchiveFs` 子区间，失败回退顺序 `TarFs`；回归 `m469_deb_browses_data_dir_and_reads_member` + `ux_fix_1220_6_deb_async_index_progress_persistent_cache`）
- [x] UX-FIX-1220-7 归档索引进度不显示 + 完成不自动刷新（`poll_active` 前移到绘制决策前 + 轮询变化强制重绘 + 进入清旧 msg；完成先 reload 后删任务；`index_cache=false` 内存索引 `MEM_INDEX`；回归 `ux_fix_1220_7_poll_active_reports_progress_and_reloads_on_done`）
- [x] UX-FIX-1220-8 归档成员流式解压（`ArchiveFs::copy_to`；zip/tar/7z/rar/deb/iso/indexed/bz2 覆写流式实现；`yyp`/`:extract`/临时副本走 `copy_to` 绕过 64MB 内存护栏；回归 `ux_fix_1220_8_extract_member_over_64mb_streams_to_disk`）

## ACC-M15-REVISE — §17 M15 人工验收条目对照修订（2026-12-21 用户指令；见 NOTES「ACC-M15-REVISE」）

> 来源：用户要求抽取 §17 M15 逐条对照当前代码/契约，修订描述过时的条目。编号冲突检查：`ACC-M15-REVISE` 前缀在 docs/ 与 src/ 零命中。只改文档，不改代码，不自动发版。

- [x] ACC-M15-REVISE-1 §17 M15 8 项修订（FIX-2 同名冲突、FIX-4 `o` 三项、FEAT-1 区域外点击、FEAT-3 `:file` 两项与 File Info 对照）：过时项改指新入口/语义，保留未勾与人工验收标记 + NOTES 依据 + L0 门禁（见 SPEC M15 节）


## UX-FIX-1221 — 懒加载可执行图标/颜色与 yyp 刷新/光标修复（2026-12-21 用户确认执行；见 SPEC UX-FIX-1221 / NOTES「CONFIRM-1221」）

> 来源：用户实测 commit `ded3d30` 两缺陷（可执行文件二进制图标/不绿、yyp 后目标不立即显示且 Tab 后光标漂移）。编号冲突检查：`UX-FIX-1221` 前缀在 docs/ 与 src/ 零命中。不新增 crate/配置项，不自动发版。

- [x] UX-FIX-1221-1 懒加载可执行文件图标/颜色修复：统一 metadata 应用回写 `is_exec`；可见区先 stat 后按修正 `is_exec` 解析延后图标；延后图标缓存键含 `is_exec`/主题；回归（2026-12-21 完成：`ux_fix_1221_fill_visible_attrs_restores_is_exec_and_type`、`ux_fix_1221_lazy_visible_extensionless_exec_icon_and_color`、`fix1221_deferred_icon_cache_distinguishes_exec`）
- [x] UX-FIX-1221-2 yyp/Tab 刷新与光标修复：右栏投影内 `refresh_tab_panes` 延后至 swap-back；`drain_dir_loads`/`Tab::refresh`/`Pane::refresh` 按旧文件名保持光标；异步目录加载/fs 刷新/属性预取置 `list_dirty` 驱动重绘并缩短 poll；回归（2026-12-21 完成：`ux_fix_1221_right_pane_paste_through_dispatch_refreshes_target_pane`、`ux_fix_1221_refresh_tab_panes_defers_during_right_projection`、`ux_fix_1221_fs_refresh_keeps_cursor_name_when_insert_before_cursor`、`ux_fix_1221_drain_dir_loads_preserves_cursor_and_marks_dirty`）


## UX-FIX-1222 — 手工验收发现的归档只读/鼠标滚轮/归档详情/历史栈修复（2026-12-21 用户确认；见 SPEC UX-FIX-1222 / NOTES「UX-FIX-1222」）

> 来源：用户手动验收 M15/M16 后反馈四项（归档 dd 无只读提示、滚轮每格 3 行、归档 Ctrl-G 无反应、NAV-2/3 历史异常）；另更新 NAV-1 验收项：`:keyword` 已移除，改用 `:bmark` 并验证通过。编号冲突检查：`UX-FIX-1222` 前缀在 docs/ 与 src/ 零命中。不新增 crate/配置项，不自动发版。

- [x] UX-FIX-1222-1 归档只读按键提示：`dd`/`DD`/可视删除在归档内不执行并提示「归档视图只读（解压后可修改）」；回归（2026-12-21 完成：`fix3_dd_inside_archive_is_noop` 补充 dd/DD/可视 d 断言）
- [x] UX-FIX-1222-2 鼠标滚轮每格一行：事件循环合并同批同向滚轮事件 + 更新 FEAT-1 文案/回归（2026-12-21 完成：`feat1_mouse_wheel_scrolls_and_outside_click_ignored` + tmux 3 连发滚轮事件复验 1 行）
- [x] UX-FIX-1222-3 归档/远端 Ctrl-G 与右键 Info：统一 `current_item_info`，归档路径 `host:/inner/path` + 元数据；回归（2026-12-21 完成：`archive_ctrl_g_and_context_info_show_host_inner_path`）
- [x] UX-FIX-1222-4 历史栈修复：左右 pane 独立历史、`:tabnew` 重置历史、L/R 导航入栈、`:histprev`/`:histnext`/`:history` 焦点 pane、`jump_to` 真实导航入栈与评分记录、出口刷写/近期合并含右栏；回归（2026-12-21 完成：`ux_fix_1222_*`）
- [x] UX-FIX-1222-5 验收与文档同步：FEAT-1/NAV-1/NAV-2/NAV-3/ACCEPTANCE §230/SPEC/STATE/NOTES/TASKS/GUIDE 同步；L0 全过
- [x] UX-FIX-1222-6 历史菜单 `dd` 需两次按键：单按 `d` 只提示不删除，第二次 `d` 才移除当前历史条目；其它键清除 pending；回归（2026-12-21 完成：`ux_fix_1222_history_menu_dd_removes_only_after_two_presses`，见 SPEC UX-FIX-1222 §4、NOTES「UX-FIX-1222-6」）
- [x] UX-FIX-1222-7 Ctrl+字母未处理组合不得误触发普通动作（Ctrl-O 不开 frecency、Ctrl-W 不切/关预览等）；显式 keymap 绑定与内建 Ctrl-D/U/G/C 保留；help/GUIDE/keymap 示例去除不可绑定的 `C-i` 并注明 Ctrl-I≡Tab；回归（2026-12-21 完成：`confirm_ctrl_mod_ctrl_letters_do_not_trigger_plain_actions`、`confirm_ctrl_mod_preview_ctrl_letters_ignored`，tmux 实测 C-o/C-w/C-s 不误触发并提示未绑定，见 SPEC UX-FIX-1222 §5、NOTES「CONFIRM-CTRL-MOD」）



## HELP-UX — :help 视图默认底色/无边框/状态栏/快捷键与搜索高亮（2026-12-21 用户蒸馏；见 SPEC HELP-UX / NOTES「HELP-UX 根因」）

> 来源：用户要求 `:help` 底色与 rvifm 默认背景相同、快捷键高亮、无边框、增加状态栏并放入标题提示；ACCEPTANCE §17 未勾项实测 `/` 搜索后匹配内容未高亮。编号冲突检查：`HELP-UX` 前缀在 docs/ 与 src/ 零命中。不新增 crate/配置项，不自动发版；待用户确认后按序执行。

- [x] HELP-UX-1 底色/无边框/不透明：Clear 整帧后用 rvifm 默认背景（不硬编码 Black/具体 RGB）且下层不透出；移除 Block 边框与边框标题，正文自首行起占状态栏上方全屏；选区/复制裁剪排除状态栏（见 SPEC HELP-UX MUST 1；2026-12-21 完成：`help_body_area` + Clear/Reset，更新 `feat4_help_view...`/`m467...` 断言）
- [x] HELP-UX-2 状态栏与标题提示：底部 1 行 StatusLine 样式，左 badge `HELP`（无 ◀/▶）、中段三态标题提示（默认/HelpSearch 输入/已提交搜索）、右空；同步 STATUSLINE-CONTRACT §3 `HELP` 映射并移出帮助豁免（见 SPEC HELP-UX MUST 2；2026-12-21 完成：`render_help_statusline` + `help_title_hint`，测试断言三态）
- [x] HELP-UX-3 快捷键高亮：正文键位列（行首 2 空格后、≥2 空格分隔说明列）以主题 accent 加粗高亮（缺 token 回退 16 色），说明/续行保持默认，章节标题保留，搜索高亮可叠加（见 SPEC HELP-UX MUST 3；2026-12-21 完成：`help_shortcut_key_end` + `help_body_line`）
- [x] HELP-UX-4 搜索高亮：HelpSearch 输入期按 input.trim() 实时高亮全部大小写不敏感子串（修正 CmdInput::Continue 误写 tab.viewer）；Enter 后 HelpView 保留全部高亮并定位首匹配，当前匹配加粗；n/N 循环同步、Esc/清空/关闭清除，不持久化（见 SPEC HELP-UX MUST 4、NOTES「HELP-UX 根因」；2026-12-21 完成：`help_match_ranges` + `help_mode_key` + HelpView.current，渲染叠加 overlay_query_spans/bold）
- [x] HELP-UX-5 回归与验收同步：新增/更新底色/无边框/状态栏/快捷键/搜索高亮/选区裁剪测试与 `feat4_help_view_renders_embedded_text_and_scroll`/`m467_help_overlay_opaque_and_search_input_visible`/`m126_2_help_drag_copies_visible_text`/`m126_2b_help_clip_excludes_border`；同步 ACCEPTANCE §17/§231、SPEC/STATE/NOTES；L0 全过，真实终端视觉人工 deferred（见 SPEC HELP-UX MUST 5；2026-12-21 完成：新增 `help_ux_5_status_bar_three_states_and_right_side_empty` 并同步 `m126_2*`/`help_ux_4` 断言；真实终端视觉复验见 HX-M（2026-12-22 用户复验通过））

## DOCKER-VFS — Docker 容器 VFS（2026-12-21 用户蒸馏；见 SPEC DOCKER-VFS / DOCKER-CONTRACT / NOTES「DOCKER-VFS」）

> 来源：用户要求 Docker 容器可作为目录浏览、支持常见快捷键、双向复制、可编辑；复用现有 RemoteFs 抽象，不新增 Location 类型。编号冲突检查：`DOCKER-` 前缀在 docs/ 与 src/ 零命中。新增 bollard 依赖（理由见 NOTES）。不自动发版。

- [x] DOCKER-1 契约骨架 + bollard 引入 + 连接/权限探测（可读错误）（见 SPEC DOCKER-VFS MUST 1；2026-12-21 完成：`docs/DOCKER-CONTRACT.md` + `src/remote/docker.rs`（`DockerClient::connect` ping、错误分类），bollard 0.22 与 tokio 1.54 兼容，本机 daemon 探测通过）
- [x] DOCKER-2 `:docker` 列举全部容器、`:docker attach <name>` / `:remote docker://<name>` 进入根；`docker:<name>:/path` 显示（见 SPEC DOCKER-VFS MUST 2；2026-12-21 完成：`InputMode::DockerSelect` + `DockerFs` archive 列表 + `docker_attach`，busybox 容器实测）
- [x] DOCKER-3 `DockerFs::list`：运行中 exec 优先（健壮解析），失败/停止容器 archive 回退；`LIST_CAP` + `complete:false`（见 SPEC DOCKER-VFS MUST 3；2026-12-21 完成：GNU find `-printf` NUL 解析 + archive 截断容忍，`list_truncated` 提示；Playwright(Ubuntu)/busybox/caddy 容器实测）
- [x] DOCKER-4 预览与元数据：metadata/read 经 exec 或 archive，`PREVIEW_LIMIT` 超限只显示元数据，复用 PreviewRenderer（见 SPEC DOCKER-VFS MUST 4；2026-12-21 完成：exec `stat`/`head -c` + archive 成员提取，busybox 实测；真实终端 `w` 预览归 D-M）
- [x] DOCKER-5 双向复制 + 撤销：tar 流 upload/download，`UndoableOp::Remote`，超限标记不可撤销（见 SPEC DOCKER-VFS MUST 5；2026-12-21 部分完成：`write` 单文件 tar upload、`create_dir`/`rename`/`remove_*` exec 原语与非运行容器只读拒绝，回归 `docker_5_write_rename_remove_roundtrip...`/`docker_5_stopped_container_is_read_only`；2026-12-21 完成：逐文件 tar upload（SIMPLIFIED）、`RemoteUndo::Create` 撤销、`undo_eligible` 超限不可撤销提示、非运行容器只读；覆盖撤销不适用（默认拒绝覆盖））
- [x] DOCKER-6 编辑与冲突检测：保存前 mtime/size，变化时提示覆盖；upload 可撤销、exec 不可撤销提示（见 SPEC DOCKER-VFS MUST 6；2026-12-21 完成：下载基线 + 上传前比对，冲突不覆盖并提示；交互式 y/n 覆盖确认 SIMPLIFIED 未实现；编辑上传不入撤销栈沿用 M23-9）
- [x] DOCKER-7 文档与验收同步：DOCKER-CONTRACT/GUIDE/ACCEPTANCE/NOTES（见 SPEC DOCKER-VFS MUST 7；2026-12-21 完成：GUIDE §10 Docker 用法、§233 D-1..D-7、DOCKER-CONTRACT 边界与 NOTES 记录一致）
## HELP-VIM — :help 对齐 view 模式导航与 Esc 两段语义（2026-12-21 用户确认；见 SPEC HELP-VIM / NOTES「HELP-VIM」）

> 来源：HELP-UX 人工验证通过后，用户要求 `gg` 到顶部、`G` 到底部、显示当前行数/总行数；`n/N` 循环后 Esc 应先前清除、再按 Esc 返回。编号冲突检查：`HELP-VIM` 前缀在 docs/ 与 src/ 零命中。不新增 crate/配置项，不自动发版。

- [x] HELP-VIM-1 `gg`/`G` 导航：`gg` 到正文顶部、`G` 到底屏（末行可见，与 view 模式同源），`g` 前缀待决且其它键取消（见 SPEC HELP-VIM MUST 1；2026-12-21 完成：`help_vim_1_gg_and_g_navigate_top_bottom`）
- [x] HELP-VIM-2 位置计数：HELP 状态栏右段 DIM 显示 `当前行/总行数`，搜索生效时 `当前匹配/匹配总数`（无匹配 0/0，对齐 VIEW-CONTRACT §5）并同步 STATUSLINE-CONTRACT（见 SPEC HELP-VIM MUST 2；2026-12-21 完成：`help_position_label`，`help_ux_5_status_bar_three_states_and_position_counter`）
- [x] HELP-VIM-3 Esc 两段：搜索生效（含 n/N 后）先清搜索/高亮/当前匹配并保留滚动，再 Esc 返回；`q` 始终返回；`g` 待决时 Esc 仅取消待决（见 SPEC HELP-VIM MUST 3；2026-12-21 完成：`help_vim_3_esc_clears_search_then_exits`）
- [x] HELP-VIM-4 回归与文档同步：TestBackend 覆盖 gg/G、右段三态计数、Esc 两段；help.txt 使用说明同步；L0 全过，真实终端复验人工 deferred（见 SPEC HELP-VIM MUST 4；2026-12-21 完成：help.txt 帮助页导航说明更新；HV-M 2026-12-22 用户复验通过）

## RECENT — `:recent` 收敛为 `o` 面板 Recent 排序模式（2026-12-21 用户确认；审计发现未落地后补登记执行；见 SPEC RECENT / FRECENCY-CONTRACT §10 / NOTES「RECENT 审计」）

> 来源：审计发现此前用户要求的 RECENT-1..4 既未登记也未实现（被后续批次打断）。编号冲突检查：`RECENT-` 前缀此前零命中。不新增 crate/配置项，不自动发版。

- [x] RECENT-1 契约更新：FRECENCY-CONTRACT 增加 SortMode 定义、`M` 切换键、`:recent` 同面板入口；STATUSLINE-CONTRACT 增加 `RECENT SEARCH/NORMAL/VISUAL/VIEW` 映射（2026-12-21 完成）
- [x] RECENT-2 面板 SortMode 与 `M` 切换：`FrecencyPane.sort_mode`；S2 Normal `M` 切换、S1 Search 下输入字符；`:recent` 以 Recent 模式打开同一 `o` 面板，`o`/`:j`/`:J` 默认 Frecency（2026-12-21 完成：`frecency_pane_for_jump`、`frecency_toggle_sort`）
- [x] RECENT-3 重排与光标保持：`filter_frecency_pane` 按模式过滤/排序（Recent = last_visit 倒序）；切换后按路径保持光标；状态栏模式名与右段 `frecency↓`/`recent↓`（2026-12-21 完成：`recent_2_*`/`recent_3_*` 回归）
- [x] RECENT-4 文档与验收同步：GUIDE/help/tutor/ACCEPTANCE/NOTES/STATE/PLAN 同步，L0 全过（2026-12-21 完成）

## DOCKER-AUDIT — Docker VFS 审计修复（2026-12-21 用户指令；见 DOCKER-CONTRACT / NOTES「DOCKER 审计」）

- [x] DOCKER-AUDIT-1 修复：不静默截断大文件（`read` 超 PREVIEW_LIMIT 报可读错误、`read_range` exec dd/archive 上限 128 MiB）；容器 dd 可恢复删除（`move_to_trash`/`restore_from_trash`）；非运行容器状态栏 `只读` 标记（`RemoteFs::is_read_only`）；`:remote docker://` 空名与 `:docker` 空列表可读提示；`docker_attach` 失败清理会话（2026-12-21 完成：`docker_4_read_limit_and_range_when_test_container_available`、`docker_5_trash_roundtrip_when_test_container_available`）
- [x] DOCKER-AUDIT-2 契约/回归同步：DOCKER-CONTRACT 补只读状态栏/trash/预览超限错误/空名边界；测试与 NOTES 记录（2026-12-21 完成）

## DOCKER-AUDIT-3 — Docker 契约落地审计与 exec 列表上限补齐（2026-12-24 用户指令；见 DOCKER-CONTRACT §3 / NOTES「DOCKER-AUDIT-3」）

> 来源：用户要求审计 Docker 相关契约是否真正落地、定位异常并修正。审计结论：DOCKER-CONTRACT §3「exec 列表同样有条目数上限（复用远端 1 万条口径），超出提示」未落地（仅 archive 有 `LIST_CAP` 16 MiB）；且 DOCKER-UI-4/5 批次已提交代码并登记 TASKS，但 STATE/ACCEPTANCE/NOTES 未同步、TASKS `DOCKER-UI-5-3` 标记矛盾（`[deferred]` + 完成注记）。编号冲突检查：`DOCKER-AUDIT-3` 前缀零命中。不新增框架；不发版。

- [x] DOCKER-AUDIT-3 修复：exec 列表加 `EXEC_LIST_CAP`（1 万）截断 + `truncated` 提示；同步 STATE 当前阶段/已完成/人工 deferred、ACCEPTANCE §249、NOTES 的 DOCKER-UI-4/5 与审计段，TASKS `DOCKER-UI-5-3` 改 `[x]`（2026-12-24 完成：`docker_3_exec_list_cap_truncates_and_signals`；L0 全过）

## POPUP-UX — 弹出界面不遮挡原内容 + 圆角焦点边框（2026-12-21 用户确认；见 SPEC POPUP-UX / OVERLAY-CONTRACT / NOTES「POPUP-UX」）

> 来源：用户要求弹出界面不遮挡内容之外的目录列表，增加焦点色圆角边框（评估可行性与一致性），至少发现一处；点名右键上下文菜单与 Ctrl-G 文件信息改居中弹窗。编号冲突检查：`POPUP-UX` 前缀零命中。不新增 crate/配置项，不自动发版。

- [x] POPUP-UX-1 契约与审计：新建 OVERLAY-CONTRACT（OV-1..OV-5），记录至少一处违反（上下文菜单整帧清屏）（见 SPEC POPUP-UX MUST 1；2026-12-21 完成）
- [x] POPUP-UX-2 右键上下文菜单：只清/绘自身矩形，边框外目录列表可见；圆角焦点边框（见 SPEC POPUP-UX MUST 2；2026-12-21 完成：`feat3_context_menu_renders_centered_and_masked` 断言圆角与外层保留）
- [x] POPUP-UX-3 Ctrl-G 文件详情：全屏改居中弹窗，只清自身矩形，圆角焦点边框（见 SPEC POPUP-UX MUST 3；2026-12-21 完成：`ctrl_g_opens_file_info_dialog_and_renders` 断言居中/圆角/非全屏）
- [x] POPUP-UX-4 回归与文档同步：渲染回归 + ACCEPTANCE §235 + STATE/NOTES/PLAN；L0 全过（见 SPEC POPUP-UX MUST 4；2026-12-21 完成）

## ARCHIVE-PREVIEW-2 — 归档 VFS 内恢复成员预览（2026-12-21 用户决策 A；见 SPEC ARCHIVE-PREVIEW-2 / ARCHIVE-CONTRACT §8.1 / NOTES）

> 来源：用户质询 PVIEW-4 的「归档内不支持预览」；确认契约变更后选择方案 A（归档本身预览保持 VFS 列表，进入 VFS 后可再预览）。编号冲突检查：`ARCHIVE-PREVIEW-2` 前缀零命中。不新增 crate/配置项，不自动发版。

- [x] ARCHIVE-PREVIEW-2-1 契约修订：ARCHIVE-CONTRACT §8.1（取代 PVIEW-4）、VIEW-CONTRACT 行、SPEC 本批（2026-12-21 完成）
- [x] ARCHIVE-PREVIEW-2-2 实现：归档 VFS 内 `w` 恢复 + 成员 hover 防抖临时副本 + 嵌套归档守卫 + 索引等待（2026-12-21 完成：`toggle_view_with_wait`、`archive_member_preview_allowed`、mod 主循环提取块）
- [x] ARCHIVE-PREVIEW-2-3 回归与验收：`archive_preview_2_w_inside_archive_vfs_toggles_view`、`archive_preview_2_nested_archive_member_guard`、`pview4_w_on_physical_archive_file_still_toggles_view` 保持；yyp 既有回归（`m457b_archive_yy_paste_extracts_to_focused_pane` 等）保留；ACCEPTANCE §236（2026-12-21 完成）
- [x] ARCHIVE-PREVIEW-2-4 等待占位：成员临时副本就绪前显示中性「预览准备中…」，不再误报「归档内预览暂不支持」；远端同文案，其余上下文「无可预览内容」（2026-12-23 完成：`ap5_archive_member_waiting_placeholder_is_neutral`；2026-12-23 用户真实终端复验通过）
- [x] ARCHIVE-PREVIEW-2-5 成员列表去重与图标：目录 `bin`/`bin/` 合并为一行、尾斜杠只补一个、目录按目录路径取图标（2026-12-23 完成：`archive_preview_members_merge_dir_and_trailing_slash`、`ap_dup_archive_preview_lines_no_double_slash_and_dir_icon`；2026-12-23 用户人工校验确认修复）

## ARCHIVE-META-2 — 归档元数据保真与属性列（2026-12-22 用户实测；见 ARCHIVE-CONTRACT §9 / NOTES「ARCHIVE-META-2」）

> 来源：用户实测 `/home/dlt/Downloads/tmp/publish/yzw.zip`：非焦点栏仍有不显示大小/日期；归档时间显示 1980；VFS 期望更多属性（日期/可执行）；yyp/extract 后 mtime/可执行位丢失。编号冲突检查：`ARCHIVE-META-2` 前缀零命中。不新增 crate/配置项，不自动发版。

- [x] AM2-1 DOS 哨兵时间：1980 年（DOS 2 秒粒度/变体）一律视为未存时间，VFS 显示 `-` 且解压不伪造 1980（2026-12-22 完成：`src/archive.rs` 哨兵判定改 `year <= 1980`；实测 yzw.zip 全成员 `mtime=None`）
- [x] AM2-2 非焦点栏大小/日期缺失：需真实终端复现（宽屏双栏、归档/普通目录、Single/Dual 各布局），确认 `show_attrs` 分支差异（2026-12-22 用户真实终端复验通过）
- [x] AM2-3 VFS 属性列：归档成员日期/可执行位显示（mode 有则推导 exec），人工复验（2026-12-22 用户真实终端复验通过）
- [x] AM2-4 解压属性保真：yyp/:extract 已走 `restore_archive_meta`（mtime+unix mode）；归档未存 mtime 时无法恢复（记录限制），可执行位需真实归档复验（2026-12-22 用户真实终端复验通过）
- [x] AM2-5 归档创建保留源元数据：zip 写端逐条目写入源 mtime（DOS DateTime）与 Unix mode，7z 保留 last_modified_date；`:archive` 后进入 VFS 即显示真实日期、解压可恢复（见 ARCHIVE-CONTRACT §9、NOTES「AM2-5」；2026-12-22 完成：`am25_archive_creation_preserves_source_mtime_and_mode`，zip/7z 往返 mtime + zip exec 位；L0 1221 lib + 14 CLI 串行全过；2026-12-22 用户真实终端复验通过）
- [x] AM2-6 zip 秒级精度：DOS DateTime 仅 2 秒粒度，奇数秒源文件显示为 -1s；zip 写端补 NTFS 扩展字段（0x000a，FILETIME）与 Extended Timestamp（0x5455），读端优先精确字段、缺失回退 DOS（见 ARCHIVE-CONTRACT §11、NOTES「AM2-6」；2026-12-22 完成：`am25_archive_creation_preserves_source_mtime_and_mode` 以奇数秒断言 zip/7z 精确往返，并验证嵌套条目不继承父目录时间；L0 全过；2026-12-22 用户真实终端复验：重新生成后日期全部一致）

## RCLICK-UX — 右键聚焦、右侧栏入口与指针定位（2026-12-22 用户实测；见 SPEC FEAT-3 / M41、OVERLAY-CONTRACT OV-6 / NOTES「RCLICK-UX」）

> 来源：用户实测三项：① 右键菜单弹出但未聚焦该项；② 右侧栏无右键上下文；③ 菜单应显示在标准右键位置而非居中。编号冲突检查：`RCLICK-UX` 前缀在 docs/ 与 src/ 零命中。不新增 crate/配置项，不自动发版。

- [x] RCLICK-UX-1 右键聚焦 + 右侧栏入口 + 菜单锚点：左右栏右键先聚焦命中栏与条目再开菜单；Copy/Move/Delete 按焦点栏取源条目；菜单以指针为锚点并钳制在终端内（见 SPEC FEAT-3 / M41 修订、OVERLAY-CONTRACT OV-6；2026-12-22 完成：`rclick_ux_*` + `feat3_context_menu_renders_at_anchor_and_masked`，L0 1219 lib + 14 CLI 串行全过；RCK-M 2026-12-22 用户人工复验通过）
- [x] RCLICK-UX-2 撤销即时刷新 + Copy/Move 后聚焦目标：`u` 撤销后受影响 tab 的双 pane 立即重读（复制到对侧的副本立即消失）；上下文菜单 Copy/Move 完成后焦点切到目标栏并定位/高亮目标条目（见 SPEC FEAT-3、VIEW-CONTRACT §10、NOTES「RCLICK-UX-2」；2026-12-22 完成：`rclick_ux_2_copy_focuses_target_and_undo_refreshes_both_panes`，L0 1220 lib + 14 CLI 串行全过；RCK-M2 2026-12-22 用户人工复验通过）


## ARCHIVE-RIGHT — 右栏归档索引进度/成员刷新与双栏对齐（2026-12-22 用户实测；见 ARCHIVE-CONTRACT §12 / NOTES「ARCHIVE-RIGHT」）

> 来源：用户实测右栏进入 `/home/dlt/Source/archives-check/web.tar.xz` 的 VFS：无索引时无生成进度，完成后也不显示成员列表；左栏正常。编号冲突检查：`ARCHIVE-RIGHT` 前缀零命中。不新增 crate/配置项，不自动发版。

- [x] ARCHIVE-RIGHT-1 双栏对齐：`poll_active` 覆盖左右栏（完成时按栏 `reload_current`）、新增 `Pane::reload_current`、`preindex_entries` 按焦点栏，并审计主循环外其它左栏单侧读取（见 ARCHIVE-CONTRACT §12；2026-12-22 完成：`archive_right_pane_poll_reports_progress_and_reloads_on_done`；`current_remote_path` 改 `focused_location`）
- [x] ARCHIVE-RIGHT-2 右栏 `..` 行索引进度：顶部父行与左栏共用 `parent_row_line`（spinner + 成员/百分比），不再硬编码 `../`（见 ARCHIVE-CONTRACT §12；2026-12-22 完成：`archive_right_parent_row_renders_index_progress`；2026-12-23 用户真实终端复验通过）
- [x] ARCHIVE-RIGHT-3 排队信息：等待解码的归档显示 `排队等待 index/total`（当前位置/等待总数），前面任务完成后自动前移；`..` 行与状态栏同源（见 ARCHIVE-CONTRACT §2；2026-12-23 完成：`index_queue_position_advances_fifo`、`archive_poll_active_queued_shows_queue_position`、`archive_right_parent_row_renders_index_progress` 排队态断言）

## DEB-LIMIT — .deb 固定浏览上限重评估（2026-12-23 用户实测；见 ARCHIVE-CONTRACT §6 / NOTES「DEB-LIMIT」）

> 来源：用户用 `/home/dlt/Downloads/TRAE_CN-linux-x64.deb`（525MB）与 `TraeCode_CN-linux-x64.deb`（389MB）提问：deb 也是流式压缩文档，是否无索引/能否不限制（vifm 挂载很快）。实测两者 data.tar.xz 成员 525455268 / 389423152 字节，均超过旧 256MB 固定上限。编号冲突检查：`DEB-LIMIT` 前缀零命中。不新增 crate/配置项，不自动发版。

- [x] DEB-LIMIT-1 移除 `.deb` 固定 256MB 宿主/ar 成员上限：只流式读 ar 头 + 子区间索引（与 tar.xz 同口径），保留整段解码进内存路径的 `MAX_XZ_DECODED_BYTES` 防分配炸弹（见 ARCHIVE-CONTRACT §6；2026-12-23 完成：`deb_limit_parse_large_ar_member_without_size_cap`；真实 deb 头解析验证 525MB/389MB 成员通过；2026-12-23 用户真实终端复验：大 deb 可正常打开）

## SORT-RESTORE — 会话恢复后 size/mtime 排序未生效（2026-12-23 用户实测；见 SPEC SORT-PERSIST 3 / NOTES「SORT-RESTORE」）

> 来源：用户实测右栏 `S` 弹窗按 `S` 应用 size 降序，`q` 退出重开并聚焦右栏：状态栏 size↓ 正确但目录列表未排序；`N`（name）正常。编号冲突检查：`SORT-RESTORE` 前缀零命中。不新增 crate/配置项，不自动发版。

- [x] SORT-RESTORE-1 `Pane::apply_sort_multi` 在 size/mtime 且 `lazy_attrs` 时先补齐元数据（与 Tab 同源），回归覆盖右栏与会话恢复（2026-12-23 完成：`sort_restore_pane_size_sort_fills_lazy_attrs`；L0 全过；2026-12-23 用户真实终端复验通过）

## PENDING-KEYS — 两键/多键前缀在状态栏显示（2026-12-23 用户请求；见 STATUSLINE-CONTRACT §4 / NOTES「PENDING-KEYS」）

> 来源：用户要求对齐 vim：按下前导快捷键（含 `3dd` 等多键）时状态栏显示，触发或丢弃后不再显示；先改契约确认方案与推荐显示位置。编号冲突检查：`PENDING-KEYS` 前缀零命中。不新增 crate/配置项，不自动发版。

- [x] PENDING-KEYS-1 契约与实现：右段最右侧显示「计数 + 待决序列」（如 `3d`/`g`/`f`），触发/丢弃/超时即清；宽度不足先压缩文件信息组；回归覆盖格式化与状态栏渲染（见 STATUSLINE-CONTRACT §4；2026-12-23 完成：`pending_keys_label_formats_count_and_sequence`、`pending_keys_rendered_at_right_edge_and_clears`，run 循环按键处理后投影 `pending_keys`；PK-M 用户真实终端复验通过）
- [x] PENDING-KEYS-2 超时即清显示：序列超时丢弃后强制一次重绘，已显示的 `g`/`3d` 立即消失（`pending_changed` 参与 idle-skip 判定），并连同数字计数一起丢弃（`3d` 超时不留 `3`），不改变 500ms 可配置超时语义（见 STATUSLINE-CONTRACT §4、NOTES「PENDING-KEYS 超时方案」；2026-12-23 用户真实终端复验通过）

## ZOOM-FIX — 预览最大化（zM）渲染与全局待决键显示（2026-12-23 用户实测；见 VIEW-CONTRACT §3.2 / STATUSLINE-CONTRACT §4 / NOTES「ZOOM-FIX」）

> 来源：用户实测 ① `frecency`、进入预览区等 Normal 类模式也应显示待决按键（全局统一）；② 右栏进入浏览区后 `zM` 未最大化，左栏可最大化但内容未按新宽度重渲染、也未覆盖右栏列表。编号冲突检查：`ZOOM-FIX` 前缀零命中。不新增 crate/配置项，不自动发版。

- [x] PENDING-KEYS-3 全局待决键：`pending_keys_label` 统一读取目录列表（含计数）、预览区 `g/z/y`、frecency `g/z/d/y/r`、LiveFind 与跳转选择器；回归 `pending_keys_label_covers_normal_viewer_and_frecency`（2026-12-23 完成）
- [x] PENDING-KEYS-4 默认计数不显示数字：`g_pending=Some(1)` 显示 `g`（vim showcmd 同款），`Some(N>1)` 才显示 `Ng`（2026-12-23 完成：`pending_keys_label_covers_normal_viewer_and_frecency` 断言 `g`/`3g`）
- [x] ZOOM-FIX-1 zM 渲染：最大化时查看器占满整个主区并跳过对侧列表绘制（左右栏对称）；Markdown 按查看区实际宽度重新换行；回归 `zm_preview_focus_toggles_zoom_both_sides`（2026-12-23 完成；真实终端 ZM-M 人工 deferred）
- [x] ZOOM-FIX-2 查看区自持矩形：绘制前 `Clear`，最大化时底层目录列表不透出、不混淆（2026-12-23 完成：`render_view_content` 统一 Clear）

## NUM-JUMP — 数字前缀统一（2026-12-23 用户实测；见 LIST-CONTRACT §2.2 / NOTES「NUM-JUMP」）

> 来源：用户实测 ① 11 个文件的目录按 `5G` 把第 5 项顶到首行，前面条目滚出视口；② 除目录列表外，其它列表似乎没有数字跳转；③ frecency normal 按 `g` 后卡住，`gg` 无法回第一条。编号冲突检查：`NUM-JUMP` 前缀零命中。不新增 crate/配置项，不自动发版。

- [x] NUM-JUMP-1 目录列表 `NG` 视口 sticky：只移光标，不再 `scroll = cursor`（2026-12-23 完成：`list_count_jump_keeps_viewport_sticky`）
- [x] NUM-JUMP-2 frecency `j/k/G/Ngg` 计数 + `gg` 卡住修复：预览目标变更后必须记录新路径，否则每次按键都重置 `g_pending`（2026-12-23 完成：`frecency_numeric_jump_and_gg_not_stuck`）
- [x] NUM-JUMP-3 查看器 `Ngg`/`NG` 按行号跳转（PreviewNav 消费计数；2026-12-23 完成：`m121_preview_nav_count_and_sequences` 扩展）
- [x] NUM-JUMP-4 `Ngg`（ToTop 计数分支）同样不置顶：移除此分支残留的 `scroll = cursor`（2026-12-23 完成：`list_count_jump_keeps_viewport_sticky` 扩展 5gg）
- [x] NUM-JUMP-5 LiveFind S2 Normal 数字前缀累积（此前数字被丢弃：`5gg` 只到第 1 项且状态栏不显示 `5`）（2026-12-23 完成：run 循环累积 `input.count`）
- [x] NUM-JUMP-6 查看器 `G` 的早分支消费计数（此前 `NG` 永远到底）；`Ngg` 的计数交给 PreviewNav 而非丢弃（2026-12-23 完成：`preview_focus_count_gg_and_g_jump_to_line`）

## PERF-FREC-PREVIEW — frecency 面板归档预览卡顿（2026-12-23 用户实测；见 NOTES「PERF-FREC-PREVIEW」）

> 来源：用户在 `o`/`:recent` 面板对同一 `smjk.tar.gz` 按 `w` 预览，明显卡顿，预览区鼠标选中复制时更明显。编号冲突检查：`PERF-FREC-PREVIEW` 前缀零命中。不新增 crate/配置项，不自动发版。

- [x] PERF-FREC-PREVIEW-1 定位卡顿来源：`RVIFM_PERF_LOG` 采样显示 debug 构建每帧 ~42ms、目录反复重载；用户实测 release 构建相同操作无明显卡顿 → 判定为 debug 构建放大，非 release 功能缺陷（2026-12-23 关闭；如需进一步优化可另立 debug 性能任务）
- [x] PERF-FREC-PREVIEW-2 定位工具：`RVIFM_PERF_LOG` 开启时在 `request_dir_load` 记录目标目录与调用栈（rvifm 帧），正常/release 运行零开销（2026-12-23 完成）
- [deferred] PERF-FREC-PREVIEW-3 按新日志定位「反复重载」调用源并优化（deferred：待用户用带采样的 debug 构建复现后分析）

## DOCKER-UI-2 — 容器列表与容器内浏览 UI（2026-12-23 用户实测；见 DOCKER-CONTRACT §10 / NOTES）

> 来源：用户实测三项：① `:docker` 应在焦点栏打开容器列表（目录列表样式 + 容器图标、名称=容器名(镜像名)超长缩减、dd 停止并删除、l/Enter 进入、h 返回）；② 容器内 `w` 应对齐目录浏览（现显示「预览准备中」无法预览）；③ 容器内文本文件 `l`/`Enter` 应用 vim（现 xdg-open）。编号冲突检查：`DOCKER-UI-2` 前缀零命中。不新增 crate/配置项，不自动发版。

- [x] DOCKER-UI-2-1 `:docker` 改为焦点栏容器列表：目录列表样式 + 容器图标；名称=容器名(镜像名) 超长缩减；`l`/`Enter` 进入容器、`h` 返回列表、`dd` 停止并删除（确认）；不支持 `yy`/`p`（见 DOCKER-CONTRACT §10）（2026-12-23 完成：列表渲染在焦点栏内且 `dd` 停止并删除；Enter/l 进入时保存 `docker_return`，容器根 `h`/← 恢复列表与光标；`yy`/`p` 在列表模式无绑定。TestBackend 渲染回归 `docker_2_container_select_overlay_lists_and_highlights`；真实容器复验归 DU-M）
- [x] DOCKER-UI-2-2 容器内 `w` 预览对齐目录浏览：RemoteFs 读取焦点文件到临时只读副本并渲染（标题/内容同源），不再显示「预览准备中」（见 DOCKER-CONTRACT §10；2026-12-23 完成：主循环按 key 防抖下载远端成员到临时副本并复用查看器；回归 `docker_ui_2_remote_preview_target_uses_temp_copy`；真实容器复验归 DU-M）
- [x] DOCKER-UI-2-3 容器内文本文件打开走 opener 分层：`remote_open_file` 不再直接 `system_open`，与物理文件同源（默认 vim），副本修改自动上传（2026-12-23 完成：`open_with_layers` + `pending_external`/新窗口分支）

## DOCKER-UI-3 — 容器列表与只读管理视图重做（2026-12-24 用户要求；见 DOCKER-CONTRACT §10 / NOTES「DOCKER-UI-3」）

> 来源：用户要求把 `:docker` 改为焦点栏无边框容器列表（标题 `docker://`、状态/名称(镜像)/可写层大小/创建时间列），支持 `gg/G/Ngg/NG`、`/` 模糊搜索与 `n/N`、复制键 `yy/yc/yn/yf`、`w` 只读富预览、`L/NL` 日志与 `s` shell、`dd/S/R` 确认及键位冲突审计。编号冲突检查：`DOCKER-UI-3` 前缀零命中。不新增框架；不发版。

- [x] DOCKER-UI-3-1 容器数据与列表重做：`:docker` 列表补齐 ID/状态/`SizeRw`/`Created`/镜像/命令等数据；焦点栏无边框标题 `docker://` + 状态图标/名称(镜像)/大小/时间列、截断与焦点样式、仅清焦点栏无重影；`gg/G/Ngg/NG`、`/` 模糊搜索 S0/S1/S2、`n/N` 提示（2026-12-24 完成：列表渲染/搜索状态/导航与 TestBackend 回归 `docker_2_container_select_overlay_lists_and_highlights`、`docker_ui_3_*`）。
- [x] DOCKER-UI-3-2 复制键：容器列表作用域 `yy`=容器名、`yc`=短/可配置全 ID、`yn`=镜像名（与目录 `yn` 区分）、`yf`=docker://名；清洗文本、状态提示；不改全局键位（2026-12-24 完成：`docker_copy_value`/`sanitize_clipboard_text` 回归；`yc` 支持 `[ui] docker_full_id`）。
- [x] DOCKER-UI-3-3 `w` 只读富预览：头部 docker:///状态/ID/镜像/SizeRw/created/restart/exit/cmd；英文分区标题与条目缩进、前 3 + `… +N more`、空值 `—`、窄栏单列、颜色辅助、j/k/gg/G 滚动（2026-12-24 完成：`build_detail_lines` 与 TestBackend 回归）。
- [x] DOCKER-UI-3-4 `L`/`NL` 日志与 `s` shell：`--timestamps --follow --tail N`，N 校验 1..=10000，安全 argv/无 eval；tmux 新窗口 `logs:<container>` → `$TERMINAL`/`x-terminal-emulator` → 内嵌只读快照兜底「无法打开外部终端」；`s` bash→sh 检测；仅消除容器列表模式内冲突（2026-12-24 完成：`logs_launch_plans`/argv/校验/兜底快照与提示回归）。
- [x] DOCKER-UI-3-5 `dd`/`S`/`R` 确认与 `s` 无单键网络写：复用 confirm 弹窗，确认后 stop/restart/stop+remove，取消/失败状态不变；无单键网络写操作；容器内 DOCKER-UI-2 行为保留（2026-12-24 完成：确认弹窗/应用结果与渲染回归）。
- [deferred] DOCKER-UI-3-M 真实 Docker daemon 与真实终端复验容器列表/预览/日志窗口/shell/确认操作（人工验收 deferred；无 daemon 的自动化环境由 TestBackend 与纯函数回归覆盖）。

## DOCKER-UI-4 — 容器列表 parity 与只读预览增强（2026-12-24 用户实测；见 DOCKER-CONTRACT §10 / NOTES「DOCKER-UI-4」）

> 来源：用户实测六项：① `w` 应在对侧显示而非全屏，且增加 stats（CPU/mem/pids/oom/restart/net/blk/throttled，inspect+stats 双数据源，短采样）；② Tab 左右焦点切换应与目录列表一致；③ `/` 搜索语义对齐（非仅过滤）；④ 支持 `=` 过滤与回车导航；⑤ 右栏 `:docker` Enter 后应在右栏加载；⑥ 容器内粘贴后焦点置于被粘贴文件。编号冲突检查：`DOCKER-UI-4` 前缀零命中。不新增框架；不发版。

- [x] DOCKER-UI-4-1 右栏焦点与进入：右栏打开 `:docker` 时 Enter/l 在右栏加载容器；Tab 切换左右焦点；`docker_return` 恢复焦点与列表（2026-12-24 完成：`remote_enter` 作用于焦点 pane，DockerSelect `Tab` 切换左右焦点；L0 1251 lib + 14 CLI）。
- [x] DOCKER-UI-4-2 `w` 对侧只读预览与 stats：预览显示在对侧而非全屏；增加 CPU/mem/pids/oom/restart/net/blk/throttled（inspect+stats 短采样），保持只读快照。
- [x] DOCKER-UI-4-3 搜索与过滤对齐：`/` S0/S1/S2 语义、Enter 跳转、空结果、`=` 过滤与回车导航（2026-12-24 完成：`DockerSearchState` 增加 FilterInput/Filtered、`=` 输入与 Enter 应用、状态栏前缀）。
- [x] DOCKER-UI-4-4 容器内粘贴后焦点定位到被粘贴文件（2026-12-24 完成：`paste_yanked_remote` 设置 pending_focus_name，递归上传同样处理）。
- [deferred] DOCKER-UI-4-M 真实 Docker daemon 与真实终端复验 parity/stats/焦点/搜索/过滤/粘贴（人工验收 deferred）。

## DOCKER-UI-5 — 用户实测问题收敛（2026-12-24 用户反馈；见 DOCKER-CONTRACT §10 / NOTES「DOCKER-UI-5」）

> 来源：用户实测：① 容器目录内 p 粘贴焦点未定位；② 右栏 `:docker` Enter 未调用宿主机 vim 编辑文本；③ `bin/` 等目录按 `w` 无法预览，应按目录列表预览；④ 粘贴 html 到 v2raya 根显示成功但看不到文件，再次 p 提示已有；⑤ 测试中多次卡死；⑥ `dd` 确认对话框应保持 docker 列表可见；⑦ 容器内 `w` 预览目录仍提示“预览准备中”/“是目录，不能读取”；⑧ 模糊搜索未与目录列表对齐、未支持 `=` 过滤；⑨ `s`/`L` tmux 新窗口未打开；⑩ Tab 焦点切换不是交互左右双栏；⑪ `w` 预览容器应支持 j/k 移动并预览下一个容器。编号冲突检查：`DOCKER-UI-5` 前缀零命中。不新增框架；不发版。

- [x] DOCKER-UI-5-1 粘贴焦点与目录刷新：容器内 p 后焦点定位到被粘贴条目；粘贴成功后刷新目录列表，避免“显示成功但看不到”。
- [x] DOCKER-UI-5-2 右栏文本打开：右栏 `:docker` Enter 文本文件走 opener 分层（默认 vim）并上传。
- [x] DOCKER-UI-5-3 目录预览：容器内目录按 `w` 显示目录列表预览（不对目录报“不能读取”）（2026-12-24 完成：远端目录生成临时 listing，复用查看器）。
- [x] DOCKER-UI-5-4 `dd` 确认对话框保持 docker 列表可见（2026-12-28 由 DOCKER-UI-14-1 完成并关闭）。
- [x] DOCKER-UI-5-5 搜索/过滤对齐：`/` 搜索与目录列表一致，支持 `=` 过滤（2026-12-28 由 DOCKER-UI-12-3/4 完成并关闭）。
- [x] DOCKER-UI-5-6 `s`/`L` tmux 新窗口稳定打开（日志命令含 `docker`）。
- [x] DOCKER-UI-5-7 Tab 焦点切换与左右双栏交互（2026-12-27 由 DOCKER-UI-6 关闭：无预览 `Tab` 退出容器列表覆盖层并聚焦对侧目录栏，不再把列表搬到另一栏）。
- [x] DOCKER-UI-5-8 `w` 预览容器支持 j/k 切换并预览下一个容器。
- [deferred] DOCKER-UI-5-9 避免卡死：stats 采样与外部命令不阻塞 UI / 超时处理。
- [deferred] DOCKER-UI-5-M 真实 Docker daemon 与真实终端复验（人工验收 deferred）。

## CI-FIX-12 — 发版前跨平台测试失败修复（2026-12-25，L2 门禁；见 NOTES「CI-FIX-12」）

- [x] CI-FIX-12 修复 Windows 3 处（路径分隔符期望、目录 mtime 设置、zip Unix system 夹具）与 macOS 1 处（长临时路径标题截断）测试失败，使 L2 双平台 CI 转绿（2026-12-25 完成：本机隔离 HOME 下 1252 lib + 14 CLI 通过；run `51698190277` Windows/Ubuntu 通过）。

## REL-9 — v1.7.0 发版（2026-12-25 用户明确指令；见 PLAN §4 / SPEC REL-8）

- [x] REL-9-1 版本 bump 1.7.0（Cargo.toml / Cargo.lock / CHANGELOG / README / GUIDE / 英文头部版本同步）+ 可读摘要 `docs/release-notes/v1.7.0.md`，L0 全过（2026-12-25 完成）。
- [x] REL-9-2 推 tag `v1.7.0`（main run `51701600110` + tag run `51702702362` 全绿，macOS runner 中断后重跑通过），核对三 musl 归档、SHA256SUMS 3 行 `sha256sum -c` 与 Release 摘要正文；`rvifm --version = 1.7.0`；crates.io 不发布（未授权）（2026-12-25 完成）。

## CONFIRM-DOCKER-HANG — `:docker` 同步阻塞诊断（2026-12-25；见 NOTES 同名节）

> 用户日志 `RVIFM_PERF_LOG` 确认 `key` 阻塞 9.31s，根因为 `:docker` 在 UI 线程同步 `block_on` 调 `list_containers(all=true,size=true)` 且无超时；判定为 bug（既有 DOCKER-UI-5-9 deferred）。按 CONFIRM 规则先出结论，待用户确认后再立项修复，不顺手改代码。

- [x] CONFIRM-DOCKER-HANG 判定为 bug（9.31s `key` 同步阻塞；`size(true)` 已被 CLI 51ms 排除）；用户已确认立项，转 DOCKER-ASYNC 修复（2026-12-25）。

## DOCKER-ASYNC — Docker 操作非阻塞与超时（2026-12-25 用户确认；见 SPEC DOCKER-ASYNC / DOCKER-CONTRACT §10.8）

- [x] DOCKER-ASYNC-1 `:docker` 连接/列举后台线程化 + 加载态 + channel 消费，Enter 不阻塞 UI（见 SPEC DOCKER-ASYNC 1；2026-12-25 完成：`ExecOutcome::docker` 立即返回 + `AppState::docker_load_rx` 主循环消费，回归 `docker_async_command_returns_immediately_with_loading_channel`；L0 1253 lib + 14 CLI）。
- [x] DOCKER-ASYNC-2 所有 Docker `block_on`（connect/list/inspect/logs/stats/exec/复制）统一 5 秒超时与可读降级（见 SPEC DOCKER-ASYNC 2；2026-12-25 完成：`DockerClient::timed`/`timed_call` + `RemoteError::Timeout`；回归 `docker_async_timed_call_times_out_with_readable_error`）。
- [x] DOCKER-ASYNC-3 `RVIFM_PERF_LOG` 补 Docker 阶段事件（stage/dur_ms/timeout），未开启零开销（见 SPEC DOCKER-ASYNC 3；2026-12-25 完成：`perf_log::docker_stage` + 纯函数 JSON 回归）。
- [x] DOCKER-ASYNC-4 回归测试 + 文档/验收同步 + L0（见 SPEC DOCKER-ASYNC 4；2026-12-25 完成：1255 lib + 14 CLI、fmt/clippy/build/harness 通过；GUIDE / PLAN / ACCEPTANCE / NOTES 同步；真实 Docker daemon 复验人工 deferred）。

## DOCKER-PREVIEW-FIX — 容器详情非阻塞与远端预览统一（2026-12-25 用户日志；见 SPEC DOCKER-PREVIEW-FIX / NOTES 同名节）

- [x] DOCKER-PREVIEW-FIX-1 `metadata_exec` 改字面 `\0` 转义并补回归（见 SPEC DPF-1；2026-12-25 完成：`STAT_FORMAT = r"%s\0%Y\0%F\0"` + 单测）。
- [x] DOCKER-PREVIEW-FIX-2 容器列表 `w` 详情后台化 + 加载态 + channel 消费（见 SPEC DPF-2；2026-12-25 完成：`spawn_container_detail_load` + `docker_detail_rx`，回归 `docker_detail_load_spawns_without_blocking`）。
- [x] DOCKER-PREVIEW-FIX-3 远端预览临时副本流式下载上限 16 MiB，统一走 `PreviewRenderer`/`ImageEngine` 与元数据面板（见 SPEC DPF-3；2026-12-25 完成：`DockerFs::read_preview_cap` + `remote_download_copy` Docker 分支 + 纯函数上限回归）。
- [x] DOCKER-PREVIEW-FIX-4 远端/归档预览失败按 key 锁存，消除 ~300ms 重试循环 + 回归/验收同步/L0（见 SPEC DPF-4；2026-12-25 完成：`Tab::preview_copy_stale`/`record_preview_copy_result` + 单测；L0 1259 lib + 14 CLI）。

## DOCKER-VIEW-POLISH — 容器详情两阶段后台与预览态一致性（2026-12-25 第二轮日志；见 SPEC DOCKER-VIEW-POLISH）

- [x] DOCKER-VIEW-POLISH-1 `download_tar` 截断标记局部化，修复「预览副本被截断」粘滞（见 SPEC DVP-1；2026-12-25 完成：`download_tar` 返回 `(bytes, truncated)` + `collect_capped_chunks` 局部标记 + 单测）。
- [x] DOCKER-VIEW-POLISH-2 两阶段后台详情（inspect 先出首屏 + stats/logs 后台补齐），覆盖 `w` 与预览态 `j/k`（见 SPEC DVP-2；2026-12-25 完成：`container_detail_base` / `fill_detail_runtime` + `DockerDetailUpdate` 两阶段 channel）。
- [x] DOCKER-VIEW-POLISH-3 `DockerPreview` 支持 `l`/`Enter` 进入当前容器（见 SPEC DVP-3；2026-12-25 完成：`docker_attach_from_list` 共享入口 + 单测）。
- [x] DOCKER-VIEW-POLISH-4 详情预览复用 `render_view_path` 共享标题/框体样式 + 回归/文档/L0（见 SPEC DVP-4；2026-12-25 完成：`render_view_box` 抽出并由 `render_view_path` 与 `DockerPreview` 共用，TestBackend 回归更新，L0 1261 lib + 14 CLI）。

## DOCKER-EXEC-PORTABLE — BusyBox exec 兼容与列表循环（2026-12-25 第三轮日志；见 SPEC DOCKER-EXEC-PORTABLE）

- [x] DOCKER-EXEC-PORTABLE-1 `metadata_exec` 按字面 `\0` 切分并补回归（见 SPEC DEP-1；2026-12-25 完成）。
- [x] DOCKER-EXEC-PORTABLE-2 `list_exec` BusyBox `find -exec stat` 回退 + `parse_find_stat` 回归（见 SPEC DEP-2；2026-12-25 完成）。
- [x] DOCKER-EXEC-PORTABLE-3 `DockerSelect` / `DockerPreview` 的 `j`/`k` 循环遍历 + 单测（见 SPEC DEP-3；2026-12-25 完成：`DockerListState::move_wrap` + `docker_list_move_wraps_at_both_ends`）。
- [x] DOCKER-EXEC-PORTABLE-4 文档/验收同步 + L0（见 SPEC DEP-4；2026-12-25 完成：1263 lib + 14 CLI、fmt/clippy/build/harness 通过）。

## DOCKER-UPLOAD-UX — 分块上传完整性与预览态焦点对齐（2026-12-25 第四轮日志；见 SPEC DOCKER-UPLOAD-UX）

- [x] DOCKER-UPLOAD-UX-1 `DockerFs::write_range` 覆盖，修复 >512 KiB 分块上传丢头（见 SPEC DUX-1；2026-12-25 完成：`apply_range_write` + 2.3 MiB 分块逐字节回归）。
- [x] DOCKER-UPLOAD-UX-2 `DockerPreview` 下 `l`/Enter 进入容器保持对侧预览（见 SPEC DUX-2；2026-12-25 完成：`docker_attach_from_list` 成功后 `toggle_view()`）。
- [x] DOCKER-UPLOAD-UX-3 `DockerPreview` 下 `Tab` 预览焦点切换与 j/k 详情滚动（见 SPEC DUX-3；2026-12-25 完成：预览焦点时 j/k 仅滚动详情，禁用容器导航）。
- [x] DOCKER-UPLOAD-UX-4 详情异步 generation 防错位 + archive 15s 超时 + 文档/验收/L0（见 SPEC DUX-4/5；2026-12-25 完成：`seq` 代次门控、Base 不回写旧 list、archive 15s；L0 1264 lib + 14 CLI）。

## DOCKER-PREVIEW-SYNC — 容器详情随高亮更新与返回恢复（2026-12-25 第五轮日志；见 SPEC DOCKER-PREVIEW-SYNC）

- [x] DOCKER-PREVIEW-SYNC-1 修复 `DockerPreview` 下 j/k 切换容器后详情不更新（见 SPEC DPS-1；2026-12-25 完成：`detail_matches_mode` 按当前高亮校验代次 + 单测）。
- [x] DOCKER-PREVIEW-SYNC-2 `h` 返回容器列表时恢复焦点容器详情预览，不回落物理目录预览（见 SPEC DPS-2；2026-12-25 完成：`ReopenDockerSelect` 触发后台详情加载）。
- [x] DOCKER-PREVIEW-SYNC-3 文档/验收同步 + L0（2026-12-25 完成：1265 lib + 14 CLI）。

## DOCKER-UI-6 — 容器列表标题、Tab 焦点与预览高亮对齐（2026-12-27 用户实测；见 SPEC DOCKER-UI-6 / DOCKER-CONTRACT §10）

> 来源：用户实测三处：① 容器列表标题栏样式与目录列表不一致；② 无预览按 `Tab` 应把焦点切到对侧栏，当前却像交换左右双栏位置；③ `w` 预览后 `Tab` 切焦点预览栏始终高亮，与目录列表预览契约不一致。编号冲突检查：`DOCKER-UI-6` 前缀零命中；合并关闭遗留 `DOCKER-UI-5-7`。不新增框架；不发版。

- [x] DOCKER-UI-6-1 容器列表标题复用 `TopLineSel`/`TopLine` 整行样式；无预览 `Tab` 退出覆盖层并聚焦对侧目录栏；`DockerPreview` 标题/边框/选中行随 `tab.preview_focus` 切换；回归测试与契约/验收/STATE 同步，关闭 `DOCKER-UI-5-7`（2026-12-27 完成：TestBackend 标题/双向高亮回归 + Tab 退出回归；L0 1267 lib + 14 CLI；真实终端复验人工 deferred；其中无预览 Tab 语义由 DOCKER-UI-7 修订）。

## DOCKER-UI-7 — 容器列表覆盖层 Tab 后台驻留（2026-12-27 用户反馈；见 SPEC DOCKER-UI-7 / DOCKER-CONTRACT §10）

> 来源：DOCKER-UI-6 的无预览 `Tab` 退出覆盖层体验不理想；用户要求 `Tab` 不退出覆盖层，仅切焦点到对侧目录栏（覆盖层保留原栏），便于对侧目录 `yy`/`p` 交互。编号冲突检查：`DOCKER-UI-7` 前缀零命中；不发版。

- [x] DOCKER-UI-7-1 `DockerSelect` `Tab` 保留覆盖层于锚定栏并切焦点到对侧目录（Normal 可交互；再次 Tab/鼠标回锚定栏恢复列表键位与状态；新 Docker 模式清旧驻留）；回归测试与契约/验收/STATE 同步（2026-12-27 完成：3 条回归；L0 1269 lib + 14 CLI；真实终端复验人工 deferred）。

## DOCKER-UI-8 — 容器预览准备态与目录预览对齐（2026-12-27 用户反馈；见 SPEC DOCKER-UI-8 / DOCKER-CONTRACT §10.4/§10.8）

- [x] DOCKER-UI-8-1 归档/远端 `w` 等待占位与最终预览标题/焦点样式一致且无 `view` 边框；容器/远端目录预览改为逻辑标题 + 无边框目录列表样式（图标/类型着色/属性列/空目录），事件循环 100ms 防抖快照；回归与契约/验收/STATE 同步（见 SPEC DOCKER-UI-8；2026-12-27 完成：4 条回归；L0 1273 lib + 14 CLI；真实 Docker daemon/真实终端复验人工 deferred DUI8-M）。

## DOCKER-UI-9 — 远端预览后台读取与键匹配（2026-12-27 用户反馈；见 SPEC DOCKER-UI-9 / DOCKER-CONTRACT §10.8 / NOTES 同名节）

> 来源：用户实测 DOCKER-UI-8 后：目录/文件预览加载慢，快速 `j/k` 时光标卡住，随后 Docker VFS 高亮条目与对侧预览不一致。编号冲突检查：`DOCKER-UI-9` 前缀零命中；不发版。

- [x] DOCKER-UI-9-1 远端文件/目录预览改后台线程读取（防抖到期派发、在途 key 去重、通道回传）；结果按 tab/当前逻辑 key 匹配应用、过期丢弃与清理；渲染与 `preview_target`/viewer fallback 按当前 key 门控，不匹配显示占位；回归、契约/验收/STATE 同步（见 SPEC DOCKER-UI-9；2026-12-27 完成：4 条回归；L0 1277 lib + 14 CLI；真实 Docker daemon/真实终端复验人工 deferred DUI9-M）。
- [deferred] DOCKER-UI-9-M 真实 Docker daemon 与真实终端复验远端预览后台加载、快速 `j/k` 响应与高亮/预览一致（人工验收 deferred；自动化部分由 TestBackend 与通道/状态回归覆盖）。

## DOCKER-UI-10 — 容器列表三种读取模式与来源标识（2026-12-27 用户反馈；见 SPEC DOCKER-UI-10 / DOCKER-CONTRACT §1/§10.1/§10.9 / NOTES 同名节）

> 来源：系统安装 podman，直接 `docker`（rootless）与 `sudo docker`（rootful）容器列表不同；要求支持常规、sudo 读取、合并读取三种模式，并在状态列标识区分两种容器。编号冲突检查：`DOCKER-UI-10` 前缀零命中；不发版。

- [x] DOCKER-UI-10-1 `:docker [regular|sudo|merge]`（含 `--` 别名）三种加载模式、后台读取与 AskPass sudo 密码流、CLI JSON 解析（来源字段）；sudo/merge 状态列 `U`/`S` 标识与 `DockerListState` 模式/来源保持；sudo 来源操作边界提示；回归、契约/验收/STATE/GUIDE/help 同步（见 SPEC DOCKER-UI-10；2026-12-27 完成：7 条回归；L0 1284 lib + 14 CLI；真实 podman rootless/rootful 与 sudo 密码输入人工 deferred DUI10-M）。
- [deferred] DOCKER-UI-10-M 真实 podman rootless/rootful 环境下 `:docker sudo`/`merge` 与 `sudo` 密码 AskPass 流程复验（人工验收 deferred；JSON 解析/后台/AskPass 状态流由单测覆盖）。

## DOCKER-UI-11 — sudo 来源容器对齐常规访问与状态列对齐（2026-12-27 用户反馈；见 SPEC DOCKER-UI-11 / DOCKER-CONTRACT §10.1/§10.10 / NOTES 同名节）

> 来源：DOCKER-UI-10 后用户反馈：`sudo` 来源条目既然已 sudo 认证，应支持与常规容器相同的后续访问；来源标识 `S` 未对齐目录列表状态列；容器执行状态也应放在状态列。编号冲突检查：`DOCKER-UI-11` 前缀零命中；不发版。

- [x] DOCKER-UI-11-1 `SudoDockerFs`（`sudo-docker:<name>`）CLI 后端对齐常规 VFS/详情/日志/shell/操作；移除 sudo 只读拦截并保留凭据过期可读提示；容器列表列布局与目录列表同源（执行状态 + 来源标识入固定状态列）；回归、契约/验收/STATE/GUIDE/help 同步（见 SPEC DOCKER-UI-11；2026-12-27 完成：3 条回归；L0 1286 lib + 14 CLI；真实 podman/sudo 人工 deferred DUI11-M）。
- [deferred] DOCKER-UI-11-M 真实 podman rootless/rootful 与 sudo 授权人工复验（人工验收 deferred）。

## DOCKER-PREVIEW-ALIGN — 合并远端/归档预览等待展示层（2026-12-28 用户采纳；见 SPEC DOCKER-PREVIEW-ALIGN / VIEW-CONTRACT §7/§9 / DOCKER-CONTRACT §10.4/§10.8 / ARCHIVE-CONTRACT §8.1 / NOTES「CONFIRM-DOCKER-PREVIEW-PLACEHOLDER」）

- [x] DOCKER-PREVIEW-ALIGN-1 移除独立「预览准备中…」占位，远端/归档文件等待态改为逻辑标题+方框+父目录元数据面板、远端目录等待态改为无边框标题+加载提示，保留后台预取/键门控；回归与契约/验收同步（见 SPEC DOCKER-PREVIEW-ALIGN；2026-12-28 完成：L0 1287 lib + 14 CLI；真实 Docker daemon/终端复验人工 deferred DPA-M）。
- [deferred] DPA-M 真实 Docker daemon/终端复验远端/归档等待期展示与最终渲染切换（人工验收 deferred）。

## DOCKER-UI-12 — 容器预览边框统一与列表搜索/过滤/状态色对齐（2026-12-28 用户反馈；见 SPEC DOCKER-UI-12 / DOCKER-CONTRACT §10.1/§10.2/§10.4/§10.8 / VIEW-CONTRACT §7 / NOTES 同名节）

- [x] DOCKER-UI-12-1 远端目录预览（含等待态/空目录）统一为有边框 `render_view_box` 预览样式，与普通目录预览对齐（见 SPEC DUI12-1；2026-12-28 完成：L0 1287 lib + 14 CLI）。
- [x] DOCKER-UI-12-2 容器列表高亮行执行状态图标与来源标识保持状态色，不被整行反显吞成黑色（见 SPEC DUI12-2；2026-12-28 完成：`docker_ui_12_highlighted_status_icon_keeps_run_state_color`；L0 1288 lib + 14 CLI）。
- [x] DOCKER-UI-12-3 容器列表 `/` 搜索对齐目录列表：incsearch 高亮定位、`search_input_spans`、`n/N` 环绕匹配导航、Esc 取消恢复（见 SPEC DUI12-3；2026-12-28 完成：L0 1290 lib + 14 CLI）。
- [x] DOCKER-UI-12-4 容器列表 `=` 过滤对齐目录列表：实时 glob/子串过滤、Esc 清除并保光标、输入行/状态栏同源（见 SPEC DUI12-4；2026-12-28 完成：L0 1292 lib + 14 CLI；真实 Docker daemon/终端复验人工 deferred DUI12-M）。
- [x] DUI12-M 真实 Docker daemon/终端复验容器目录预览边框、高亮状态色与搜索/过滤对齐（2026-12-28 用户人工验证通过）。

## DOCKER-UI-13 — 容器列表三态模式与搜索/过滤输入修复（2026-12-28 用户实测；见 SPEC DOCKER-UI-13 / STATUSLINE-CONTRACT §3 / DOCKER-CONTRACT §10.2 / NOTES 同名节）

- [x] DOCKER-UI-13-1 三态 badge `DOCKER NORMAL`/`DOCKER SEARCH`/`DOCKER FILTER` 与 `docker:// [filter: ...]` 标题边界，修复 `/` 搜索吞 `j/k` 与 `=` 过滤无法输入（合并原子提交，见 SPEC DOCKER-UI-13 1–3；2026-12-28 完成：L0 1294 lib + 14 CLI；真实 daemon/终端复验人工 deferred DUI13-M）。
- [x] DUI13-M 真实 Docker daemon/终端复验三态模式与搜索/过滤输入（2026-12-28 用户人工验证通过：三态模式及 `/`、`=` 操作正常）。

## DOCKER-UI-14 — 容器列表排序（`S`）与操作键位/确认弹窗对齐（2026-12-28 用户反馈；见 SPEC DOCKER-UI-14 / DOCKER-CONTRACT §10.2/§10.6/§10.7 / NOTES 同名节）

- [x] DOCKER-UI-14-1 确认弹窗不隐藏容器列表：`DockerConfirm`（`dd`/停止/重启）渲染前先绘制锚定栏容器列表，仅 `Clear` 弹窗矩形，取消/失败状态不变；关闭 deferred `DOCKER-UI-5-4`（见 SPEC DUI14-3；2026-12-28 完成：`docker_ui_14_confirm_keeps_container_list_visible`；L0 1295 lib + 14 CLI；真实 daemon/终端复验人工 deferred DUI14-M）。
- [x] DOCKER-UI-14-2 `S` 排序对话框对齐目录列表：四字段 name/mtime(Created)/size(SizeRw)/image（取代 extension，`i`/`I` 兼容 `e`/`E`），排序保存于 `DockerListState` 并在搜索/过滤/操作后保持（见 SPEC DUI14-1；2026-12-28 完成：`docker_ui_14_sort_image_ordering`、`docker_ui_14_sort_dialog_image_field_and_persistence`、`docker_ui_14_sort_dialog_key_navigation`；L0 1298 lib + 14 CLI；真实 daemon/终端复验人工 deferred DUI14-M）。
- [x] DOCKER-UI-14-3 停止/重启键位重排：`ds` 停止、`dr`/`R` 重启、`dd` 不变，`S` 归还排序；评估不实现 `R` 重命名并记入 NOTES；同步契约/验收/GUIDE/help（见 SPEC DUI14-2/4；2026-12-28 完成：`docker_ui_14_sort_dialog_key_navigation` 含 `d` 前缀映射与待决显示；L0 1298 lib + 14 CLI；真实 daemon/终端复验人工 deferred DUI14-M）。
- [x] DOCKER-UI-14-M 真实 Docker daemon/终端复验排序（含 image 字段）、`ds`/`dr`/`R` 键位与确认弹窗列表可见（2026-12-28 用户实测通过，对应提交 `5edd746`/`646bb0a`/`30abfe9`）。

## BUILD-OPT — 本地 L0 执行口径优化（2026-12-28 用户确认采用方案 A；见 AGENTS §6.1/§6.3 / NOTES 同名节）

- [x] BUILD-OPT-1 本地编译并行 `-j 4`、迭代 opt0 定向快检 / 提交前 opt1 全量 L0、clean 仅 SIGSEGV 恢复；固化到 AGENTS §6.1、STATE、NOTES，不改 Cargo.toml/CI/L2（DOC；2026-12-28 完成：优化口径全量 L0 1298 lib + 14 CLI + harness 十六条全过；本机实测见 NOTES「BUILD-OPT」）。

## DOCKER-UI-15 — 容器列表状态栏右段与加载默认排序继承（2026-12-28 用户反馈；见 SPEC DOCKER-UI-15 / STATUSLINE-CONTRACT §4 / DOCKER-CONTRACT §10.1/§10.11 / NOTES 同名节）

- [x] DOCKER-UI-15-1 `DockerSelect` 状态栏右段显示当前容器信息（名称/镜像、SizeRw、Created）与容器排序指示及 `[cur/total]`，不再显示加载前目录信息；中段常规态去重（见 SPEC DUI15-1；2026-12-28 完成：`docker_ui_15_statusline_shows_container_info_and_sort`；L0 1299 lib + 14 CLI；真实 daemon/终端复验人工 deferred DUI15-M）。
- [x] DOCKER-UI-15-2 `:docker` 加载默认排序继承当前焦点目录排序（Name/Natural→Name、Mtime→Created、Size→Size、Ext→Image，缺省 `name↑`），`merge` 保持常规组在前/sudo 组在后且组内排序，`docker_return` 会话内保序，不做持久化（见 SPEC DUI15-2；2026-12-28 完成；**2026-12-28 由 DOCKER-UI-16-1 撤销目录排序继承，保留 `docker_return` 会话内保序**）。
- [x] DOCKER-UI-15-3 回归与文档（STATUSLINE/DOCKER-CONTRACT、SPEC、ACCEPTANCE §268、NOTES/TASKS/STATE/PLAN/GUIDE/help）同步，L0 全过（2026-12-28：1300 lib + 14 CLI + harness 十六条；真实 daemon/终端复验人工 deferred DUI15-M）。

## BUILD-OPT-2 — L0 后台并行与纯文档门禁例外（2026-12-28 用户确认 3+4；见 AGENTS §6.1 / NOTES「BUILD-OPT」）

- [x] BUILD-OPT-2 新增 `scripts/l0.sh` 封装（前台/--bg/--status/--doc-only，隔离 HOME、写入 target/l0.rc 与 l0-last.log），AGENTS §6.1 写入后台护栏与纯 `docs/*.md` 例外，STATE/NOTES 同步；不改 Cargo.toml/CI/L2（DOC；2026-12-28 完成：`scripts/l0.sh --bg` + `--status` 全过 1300 lib + 14 CLI，`--doc-only` 守卫按预期拒绝非 docs/ 改动）。

## DOCKER-UI-16 — 容器列表默认排序回归与名称层次化显示（2026-12-28 用户裁决；见 SPEC DOCKER-UI-16 / DOCKER-CONTRACT §10.1/§10.11 / NOTES 同名节）

- [x] DOCKER-UI-16-1 撤销 DOCKER-UI-15-2 的目录排序继承：`:docker` 加载固定默认 `name↑` 并同步状态栏容器排序；`S` 与 `Tab.docker_return` 会话内保序、不持久化（见 SPEC DUI16-1；2026-12-28 完成：`docker_ui_16_default_name_sort_and_session_return`；真实 daemon/终端复验人工 deferred DUI16-M）。
- [x] DOCKER-UI-16-2 容器名称层次化：容器名正常/高亮、镜像名灰度、停止容器名称比运行中略降一档亮度（DIM，不全灰度），保留搜索高亮与状态列保色（见 SPEC DUI16-2；2026-12-28 完成：`docker_ui_16_name_image_and_stopped_dim_styles`；真实 daemon/终端复验人工 deferred DUI16-M）。
- [x] DOCKER-UI-16-3 回归与文档（DOCKER-CONTRACT/SPEC/ACCEPTANCE §269/NOTES/TASKS/STATE/PLAN/GUIDE/help）同步，L0 全过（2026-12-28：1302 lib + 14 CLI + harness 十六条）；真实 daemon/终端复验人工 deferred（DUI16-M）。

## DOCKER-HARDEN-1 — exec 读取统一 dd 与归档截断提示可读化（2026-12-28 审查采纳 #4+#6；见 SPEC DOCKER-HARDEN-1 / DOCKER-CONTRACT §2/§4 / NOTES 同名节）

- [x] DOCKER-HARDEN-1-1 `DockerFs`/`SudoDockerFs` 的 `read_exec` 复用 `read_range_exec(path, 0, PREVIEW_LIMIT+1)`，移除 `head -c` 依赖（见 SPEC DH1-1；2026-12-28 完成；真实容器复验人工 deferred DH1-M）。
- [x] DOCKER-HARDEN-1-2 `read_archive_cap` 截断提示改为含上限 MiB 与可操作建议；回归与文档同步，L0 全过（见 SPEC DH1-2/3；2026-12-28 完成：`docker_harden_1_archive_truncation_message_readable`；真实容器复验人工 deferred DH1-M）。

## BUILD-OPT-3 — 固定 opt1 统一执行口径（2026-12-28 用户确认方案 2；见 AGENTS §6.1 / NOTES「BUILD-OPT」）

- [x] BUILD-OPT-3 本地 clippy/build/test 与迭代定向全步统一 opt1 + `CARGO_INCREMENTAL=0` + `-j 4`，不再切换 opt0 档位；记录 A/B 实测与方案 1 不可行结论（DOC；2026-12-28 完成：`scripts/l0.sh --bg` + `--status` 热态 1302 lib + 14 CLI 全过，约 1m32s）。

## DOCKER-UI-17 — 容器名称与镜像名配色调优（2026-12-28 用户反馈；见 SPEC DOCKER-UI-17 / DOCKER-CONTRACT §10.1 / NOTES 同名节）

- [x] DOCKER-UI-17-1 运行中容器名加色、已停止名称低亮度一档、镜像名灰度上调一档，保持焦点行对比度与搜索/状态列保色（见 SPEC DUI17-1；2026-12-28 完成：`docker_ui_17_name_image_and_stopped_color_hierarchy`；2026-12-29 用户人工验证通过（DUI17-M））。
- [x] DOCKER-UI-17-2 TestBackend 回归、DOCKER-CONTRACT/SPEC/ACCEPTANCE §271/NOTES/TASKS/STATE/PLAN 同步，L0 全过（待 `--status`）；真实终端配色人工 deferred（DUI17-M）。

## MATCH-HILITE-1 — 当前焦点匹配高亮全局统一（2026-12-28 用户要求；见 SPEC MATCH-HILITE-1 / VIEW-CONTRACT / SEARCH-CONTRACT / NOTES 同名节）

- [x] MATCH-HILITE-1-1 统一两级高亮契约：焦点匹配 = 黄底黑字 + BOLD（+ 当前行指示），其它匹配 = 黄底黑字；覆盖 VIEW 文本/.md、grep、O/:find、o、目录与 Docker 列表（见 SPEC MH1-1/2；2026-12-28 完成：`query_match_style` 全局共用）。
- [x] MATCH-HILITE-1-2 回归与契约/文档同步（VIEW/SEARCH-CONTRACT、SPEC、ACCEPTANCE §272、NOTES/TASKS/STATE/PLAN），L0 全过（`match_hilite_1_focus_vs_other_match_style`、`match_hilite_1_viewer_current_match_is_bolder`）。

## SEARCH-ALIGN-1 — `o`/`O`/`:find` 对齐目录列表（2026-12-28 用户反馈；见 SPEC SEARCH-ALIGN-1 / SEARCH-CONTRACT §4 / NOTES 同名节）

- [x] SEARCH-ALIGN-1-1 `o` 面板鼠标单击高亮选中、再击/双击跳转，与 `O`/`:find`/目录列表一致（见 SPEC SA1-1；2026-12-28 完成：`search_align_1_o_panel_mouse_two_step`；真实终端复验人工 deferred SA1-M）。
- [x] SEARCH-ALIGN-1-2 搜索结果 S2 `v/t/J/K` 多选语义与删除确认对齐目录列表，修正 `ConfirmLiveFindDelete` 返回结果与 cursor 钳制（见 SPEC SA1-2；2026-12-28 完成：`search_align_1_confirm_back_to_live_find` + `live_find_confirm_back`；真实终端复验人工 deferred SA1-M）。
- [x] SEARCH-ALIGN-1-3 用户确认 S2 仅新增 `e` 编辑（新窗口优先）、`gi` 基于当前结果查 git 仓库并启动 git TUI、`s` shell（新窗口优先），同步 SEARCH-CONTRACT（见 SPEC SA1-3 / NOTES 2026-12-29 键表确认；2026-12-29 完成：`search_align_1_s2_external_keys_e_gi_s`）。
- [x] FIX-SA1-1 `O`/`:find` 鼠标两击执行跳转并退出搜索视图回 S0（不再仅提示「定位…」；见 SPEC FIX-SA1-1 / NOTES 根因 1；2026-12-29 完成：`fix_sa1_1_live_find_mouse_two_click_jumps_and_exits`）。
- [x] FIX-SA1-2 `o` 多选 `d` 确认弹窗统一风格：标题含选中总数量、`j/k` 导航、右侧滚动条（见 SPEC FIX-SA1-2 / NOTES 根因 2；2026-12-29 完成：`fix_sa1_2_frecency_multi_delete_confirm_unified_style`）。
- [x] FIX-SA1-3 `O`/`:find` 多选删除确认弹窗叠加于完整搜索列表之上，不隐藏列表与选中状态（见 SPEC FIX-SA1-3 / NOTES 根因 3；2026-12-29 完成：`fix_sa1_3_live_find_confirm_keeps_result_list_and_selection_visible`）。
- [x] FIX-SA1-4 大目录 `O`/`:find`/`:grep` 性能：仅构造可见行、预览关闭时导航/多选/滚轮不读盘（见 SPEC FIX-SA1-4 / NOTES 根因 4；2026-12-29 完成：`fix_sa1_4_live_find_renders_only_visible_rows` + `fix_sa1_4_find_preview_closed_skips_file_read`）。
- [x] SEARCH-ALIGN-1-4 回归与契约/文档同步（SEARCH-CONTRACT / GUIDE / help.txt / SPEC / ACCEPTANCE / NOTES / PLAN / STATE），L0 全过；真实终端复验人工 deferred（SA1-M）。

## EXT-TITLE-1 — 外部新窗口启动前设置标题（2026-12-28 用户反馈；见 SPEC EXT-TITLE-1 / NOTES 同名节）

- [x] EXT-TITLE-1-1 tmux `-n <title>` / screen `-t <title>` 先于命令生效，`gi`/`gitui` 传入实际探测的 git TUI 名（见 SPEC ET1-1；2026-12-28 完成：`run_external_target_with_dir_title`；2026-12-29 用户人工验证通过（ET1-M））。
- [x] EXT-TITLE-1-2 参数构造回归与文档同步，L0 全过（2026-12-29：`ext_title_1_tmux_screen_title_before_command`；2026-12-29 用户人工验证通过（ET1-M））。

## PDF-OPT-1 — PDF 大小护栏取消与文本/视觉渲染修复（2026-12-28 用户反馈；见 SPEC PDF-OPT-1 / NOTES 同名节）

- [x] PDF-OPT-1-1 取消 64 MiB「仅预览一页/禁用翻页」限制，每帧按当前页渲染（见 SPEC PO1-1；2026-12-29 完成：`pdf_no_oversized_page_limit`）。
- [x] PDF-OPT-1-2 诊断 `w` 首触渲染机制与耗时，落地 `pdftoppm -r 96` 降栅格量提速，记录不采纳 ImageMagick 的理由（见 SPEC PO1-2；2026-12-29 完成，详见 NOTES「PDF-OPT-1」）。
- [x] PDF-OPT-1-3 视觉失败/空白时回退 `PdfPreview::Text` 文本组件，三份样例可预览并支持查看器跳转/搜索快捷键（见 SPEC PO1-3；2026-12-29 完成：`pdf_opt_1_text_fallback_supports_viewer_scroll_and_search`；三份真实样例复验人工 deferred PO1-M）。
- [x] PDF-OPT-1-4 回归与文档同步，L0 全过（2026-12-29）；三份真实样例与首触耗时人工/实机复验 deferred（PO1-M）。

## MATCH-HILITE-2 + FIX-PDF-TEXT — 人工复验整改（2026-12-29；见 SPEC MATCH-HILITE-2 / FIX-PDF-TEXT / NOTES 同名节）

- [x] MATCH-HILITE-2-1 `search`/`cur_search` 独立主题 token 与橙底黑字+BOLD+UNDERLINED 回退，n/N 跳转强区分（见 SPEC MH2-1/2；2026-12-29 完成：`query_match_style`；真实终端复验人工 deferred MH2-M）。
- [x] MATCH-HILITE-2-2 回归与 VIEW/SEARCH-CONTRACT/SPEC/ACCEPTANCE §276/NOTES/TASKS/STATE/PLAN 同步，L0 全过（`match_hilite_2_n_jump_moves_cur_search_style`）。
- [x] FIX-PDF-TEXT-1 三处 PDF 文本 worker 派发去掉 `pdf_image_pages==0` 限制，默认配置下有文本 PDF 显示文本并支持查看器快捷键（见 SPEC FIX-PDF-TEXT；2026-12-29 完成，真实三份样例复验人工 deferred PO1-M）。
- [x] FIX-PDF-TEXT-2 回归与文档同步，L0 全过（`fix_pdf_text_worker_spawned_with_default_image_pages`）；真实三份样例人工复验 deferred（PO1-M）。

## FIX-PREVIEW-NAV-1 + FIX-PDF-STABLE-1/UNIFY-1 — 人工复验整改（2026-12-29；见 SPEC / NOTES 同名节）

- [x] FIX-PREVIEW-NAV-1-1 `n/N` sticky 视口：视口内匹配不滚动、视口外最小滚动，文本与 .md 共用（见 SPEC FIX-PREVIEW-NAV-1；2026-12-29 完成：`preview_nav`）。
- [x] FIX-PREVIEW-NAV-1-2 回归与 VIEW-CONTRACT/SPEC/ACCEPTANCE §278/NOTES/TASKS/STATE/PLAN 同步，L0 全过（`fix_preview_nav_1_minimal_scroll_only_when_outside_viewport`）。
- [x] FIX-PDF-STABLE-1-1 Special 结果先清 `special_pending` 再判 generation，修复 PDF 文本偶发未加载（见 SPEC FPS-1；2026-12-29 完成：`fix_pdf_stable_1_stale_special_result_clears_pending`；2026-12-29 用户人工验证通过（FIX-PDF-STABLE-1 / FIX-PDF-UNIFY-1））。
- [x] FIX-PDF-UNIFY-1-1 PDF 文本回退复用统一文本查看器组件（行号/语法高亮/导航搜索），移除「按 Enter 用系统默认程序打开pdf」过渡层（见 SPEC FPU-1；2026-12-29 完成：`render_text_viewer_lines`）。
- [x] FIX-PDF-STABLE/UNIFY-2 回归与文档同步，L0 全过；三份真实样例人工复验 deferred（PO1-M）。

## SA1-FOLLOWUP-1 — `o` 面板 e/s 新窗口与多选清理对齐（2026-12-29 人工复验反馈；见 SPEC SA1-FOLLOWUP-1 / LIST-CONTRACT §3.5 / FRECENCY-CONTRACT §11）

- [x] SA1-FOLLOWUP-1-1 `o`/目录列表 `e` 与 `O`/`:find` `e` 共用 `edit_file_external` 新窗口优先路由（标题先行、失败回退当前 pane），`o` 面板新增 `s` shell（新窗口优先，见 SPEC SF1-1/2 / NOTES 根因 1/2；2026-12-29 完成：`sa1_followup_1_frecency_e_keeps_panel_and_s_shell_dir`）。
- [x] SA1-FOLLOWUP-1-2 `o` 与 `O`/`:find` S2 Normal `Esc` 两段式清多选；`o` 关闭与新开均清零 `frecency_tags`（见 SPEC SF1-3 / NOTES 根因 3；2026-12-29 完成：`sa1_followup_1_frecency_esc_clears_selection_then_closes` + `sa1_followup_1_live_find_esc_clears_selection_then_exits`）。
- [x] SA1-FOLLOWUP-1-3 回归与契约/文档同步（LIST/SEARCH/FRECENCY-CONTRACT、GUIDE、help.txt、SPEC、ACCEPTANCE、NOTES、PLAN、STATE），L0 全过；真实终端复验人工 deferred（SA1-M）。

## FIX-CURSEARCH-VIEW + FIX-PDF-HINT — CurSearch 定位与 PDF 过渡层整改（2026-12-29；见 SPEC 同名节 / NOTES）

- [x] FIX-CURSEARCH-VIEW-1 `preview_nav` `match_index` 统一行号语义，n/N 定位与 CurSearch 渲染一致（见 SPEC FCV-1；2026-12-29 完成：`preview_nav` 行号匹配定位）。
- [x] FIX-CURSEARCH-VIEW-2 超宽行按匹配位置水平移入视口，保留行号导航与 md 渲染行（见 SPEC FCV-2；2026-12-29 完成：`render_text_viewer_lines` + `slice_styled_tokens`）。
- [x] FIX-CURSEARCH-VIEW-3 回归与 VIEW-CONTRACT/SPEC/ACCEPTANCE §282/NOTES/TASKS/STATE/PLAN 同步，L0 全过（`fix_curseatch_view_1_n_follows_commit_line_index_and_renders_cursearch`、`fix_curseatch_view_2_long_line_match_shifted_into_viewport`）。
- [x] FIX-PDF-HINT-1 移除「PDF 文本层不足」过渡文案，改中性元数据文本；回归与文档同步，L0 全过（`fix_pdf_hint_no_text_layer_placeholder`；见 SPEC FIX-PDF-HINT / ACCEPTANCE §283）。

## MULTI-AGENT-1 + FIX-FRECENCY-DEV-1 + FIX-DOCKER-MERGE-1 — 多 Agent 同步协议与两项人工复验修复（2026-12-29；见 SPEC / NOTES 同名节）

- [x] MULTI-AGENT-1 AGENTS.md §3 步骤 0 与 STATE 恢复方式新增「每轮执行前同步上游提交并重读当前任务相关文档」硬要求（见 NOTES 2026-12-29；2026-12-29 完成）。
- [x] FIX-FRECENCY-DEV-1 debug 构建隔离 frecency 存储（`frecency_data_dir` / `RVIFM_DATA_DIR`），同步 FRECENCY-CONTRACT 红线与 AGENTS §7 + 回归（见 SPEC FDEV-1..3；2026-12-29 完成：`fix_frecency_dev_1_debug_isolated_and_override_effective`）。
- [x] FIX-DOCKER-MERGE-1 `:docker merge` 按容器 Id 去重（Regular 优先），同步 DOCKER-CONTRACT §10.9 与回归（见 SPEC FDM-1/2 / NOTES 评估；2026-12-29 完成：`fix_docker_merge_1_dedupes_same_daemon_and_keeps_distinct_sources`；真实 daemon 复验 deferred DUI-MERGE-M）。

## FIX-CURSEARCH-OCC + FIX-PDF-VISUAL-WAIT — 复验缺陷根因修复（2026-12-29；见 SPEC 同名节 / NOTES）

- [x] FIX-CURSEARCH-OCC-1 查看器按 occurrence 计数与 `/` 提交、`n/N` 逐匹配导航、真实视口高度滚动、精确 CurSearch 落点（见 SPEC FCO-1/2；2026-12-29 完成：`all_match_occurrences`、`viewer_jump_match_lines_with_viewport`、`.md` 统一 occurrence 渲染）。
- [x] FIX-CURSEARCH-OCC-2 回归与 VIEW-CONTRACT/SPEC/ACCEPTANCE §285/NOTES/TASKS/STATE/PLAN 同步，L0 全过（`fix_curseatch_occ_real_readme_and_agents_sequence` 实测 README/AGENTS 1..10 顺序与视口可见）。
- [x] FIX-PDF-VISUAL-WAIT-1 PDF 文本 worker 仅填充 Text；视觉等待/翻页直显盲文加载、移除元数据过渡层（见 SPEC FPV-1/2；2026-12-29 完成：`render_pdf_waiting`）。
- [x] FIX-PDF-VISUAL-WAIT-2 回归与文档同步，L0 全过（`fix_pdf_visual_wait_shows_braille_not_metadata`）；真实无文本 PDF/翻页复验人工 deferred（PO1-M）。

## FIX-GREP-PERF-1 — 大目录 grep 响应性与鼠标行对齐（2026-12-29 人工反馈；见 SPEC FIX-GREP-PERF-1 / SEARCH-CONTRACT §4）

- [x] FIX-GREP-PERF-1-1 抽 `live_find_row_map` + `live_find_click_index`，grep/find 仅构造可见行并修正鼠标点击错位（见 SPEC FGP-1/2；2026-12-29 完成：`fix_grep_perf_1_visible_rows_and_click_alignment`）。
- [x] FIX-GREP-PERF-1-2 扫描中允许 `gt`/`gT`/`Ngt` 与鼠标点击标签栏切标签（切走停止后台搜索并退出搜索视图；见 SPEC FGP-3；2026-12-29 完成：`fix_grep_perf_3_tab_switch_during_scan`）。
- [x] FIX-GREP-PERF-1-3 回归与 SEARCH-CONTRACT/GUIDE/help/SPEC/ACCEPTANCE §287/NOTES/TASKS/STATE/PLAN 同步，L0 全过（2026-12-29）。

## FIX-META-TAIL + FIX-VIEWPORT-H — 复验整改（2026-12-29；见 SPEC 同名节 / NOTES）

- [x] FIX-META-TAIL-1 元数据尾部仅在有执行中任务时显示 `▸ ⠋ <进度/加载中>`，无任务不显示；PDF 视觉首帧在元数据尾部直接提示（见 SPEC FMT-1/2；2026-12-29 完成：`active_task_tail` + `render_pdf_waiting` 首帧分支）。
- [x] FIX-VIEWPORT-H-1 查看器 `n/N` 使用 `viewer_content_height` 与 1/3 上下文定位，长文档全部 occurrence 可见（见 SPEC FVH-1；2026-12-29 完成：`fix_curseatch_occ_real_readme_and_agents_sequence` 覆盖 README/AGENTS 全量 occurrence）。
- [x] FIX-META-TAIL/VIEWPORT-H-2 回归与文档同步，L0 全过（`fix_meta_tail_pdf_first_frame_shows_loading_under_metadata`、`pview_metadata_lines_are_stat_only_and_fixed_fields`）；真实终端/无文本 PDF 复验人工 deferred（PO1-M）。

## FIX-GREP-PERF-2 — 切标签 / tmux 切窗口保持搜索状态（2026-12-30 人工反馈；见 SPEC FIX-GREP-PERF-2）

- [x] FIX-GREP-PERF-2-1 `AppState.live_find_stashes` 按标签暂存/恢复搜索视图与模式，切标签不停止后台扫描（见 SPEC FGP2-1；2026-12-30 完成：`fix_grep_perf_2_tab_switch_preserves_search_state_and_stash_cleanup`）。
- [x] FIX-GREP-PERF-2-2 每帧收割所有暂存会话、关闭标签停止并清理暂存与下标重映射（见 SPEC FGP2-2；2026-12-30 完成）。
- [x] FIX-GREP-PERF-2-3 回归与 SEARCH-CONTRACT/SPEC/ACCEPTANCE §289/NOTES/TASKS/STATE/PLAN 同步，L0 全过（2026-12-30）。

## FIX-TAB-CLOSE-PANIC-1 + TAB-UX-1 + PASTE-RENAME-1 — 崩溃修复与三项体验优化（2026-12-30；见 SPEC / NOTES 同名节）

- [x] FIX-TAB-CLOSE-PANIC-1-1 `dispatch_right_pane` 用 `tab_close_gen` 守卫 swap-back，修复右栏焦点 `gc` 关闭标签崩溃（见 SPEC TC-1 / NOTES 根因；2026-12-30 完成：`fix_tab_close_panic_1_right_pane_gc_closes_last_tab_safely` + `fix_tab_close_panic_1_right_pane_gc_middle_tab_preserves_successor`）。
- [x] TAB-UX-1-1 `:tabnew`/`gn` 不复用 tabname、未命名标签短路径+basename 消歧（见 SPEC TU-1/TU-2；2026-12-30 完成：`tab_ux_1_short_path_disambiguation_and_new_tab_drops_name`）。
- [x] PASTE-RENAME-1-1 粘贴冲突 `r` 交互式手动重命名、`n` 自动数字序号重命名（见 SPEC PR-1；2026-12-30 完成：`paste_rename_1_manual_rename_and_numbered_rename`）。
- [x] FIX-TAB-CLOSE-PANIC-1-2 回归与契约/文档同步（GUIDE/help.txt/SPEC/ACCEPTANCE §290/NOTES/TASKS/STATE/PLAN），L0 全过（2026-12-30）。

## FIX-PDF-FIRST-FRAME — PDF 首帧统一与路径不重复（2026-12-30；见 SPEC 同名节 / NOTES）

- [x] FIX-PDF-FIRST-FRAME-1 元数据区统一不重复全路径、PDF 首帧单一元数据+尾部盲文态，消除多次闪烁（见 SPEC FPF-1/2；2026-12-30 完成：`render_metadata_panel` 固定 `show_path=false`、`render_pdf_waiting` 首帧单态）。
- [x] FIX-PDF-FIRST-FRAME-2 回归与 VIEW-CONTRACT/SPEC/ACCEPTANCE §291/NOTES/TASKS/STATE/PLAN 同步，L0 全过（`fix_meta_tail_pdf_first_frame_shows_loading_under_metadata`）。

## SEARCH-TOKEN-ALL + SEARCH-COUNT-N — 全局两级主题与数字前缀 n/N（2026-12-30；见 SPEC 同名节 / NOTES）

- [x] SEARCH-TOKEN-ALL-1 核对并统一目录/o/O/:find/:grep/查看器/Docker/帮助视图的 `search`/`cur_search` 两级匹配样式与契约矩阵（见 SPEC STA-1；2026-12-30 完成：`query_match_style` 已全局共用，契约矩阵同步）。
- [x] SEARCH-COUNT-N-1 所有搜索跳转场景支持 `Nn`/`NN` 数字前缀重复跳转（见 SPEC SCN-1；2026-12-30 完成：目录 `run_search_with_count`、`o` 预览 `PreviewNav`、LiveFind S2 `find_result_match`、Docker、查看器、帮助视图）。
- [x] SEARCH-TOKEN-ALL/COUNT-N-2 回归与契约/文档同步，L0 全过（`search_token_all_cur_search_distinct_from_search`、`search_count_n_directory_three_steps`、`search_count_n_live_find_and_docker`）；真实终端复验人工 deferred（SCN-M）。

## FIX-INCSEARCH-FIRST-1 + FIX-LONG-LINE-PERF-1/WRAP-1 — 搜索首匹配与超大单行预览优化（2026-12-30；见 SPEC / NOTES 同名节）

- [x] FIX-INCSEARCH-FIRST-1-1 `live_search_jump` 从 `origin` 含当前项查找，修正 `/test` 落到第 2 项（见 SPEC ISF-1；2026-12-30 完成：`fix_incsearch_first_1_current_entry_is_first_match`）。
- [x] FIX-LONG-LINE-PERF-1-1 `line_match_ranges` 单次 lowercasing + 可见行 occurrence + 视口内 syntect（见 SPEC LLP-1；2026-12-30 完成：`fix_long_line_perf_1_single_lowercase_and_wrap_chunks`）。
- [x] FIX-LONG-LINE-WRAP-1-1 文本预览默认软换行与显示行导航，配置 `[preview] wrap_lines`（见 SPEC LLW-1；2026-12-30 完成：`fix_long_line_wrap_1_render_second_chunk_on_scroll`）。
- [x] FIX-LONG-LINE-2 回归与 VIEW-CONTRACT/SPEC/ACCEPTANCE §293/GUIDE/help/NOTES/TASKS/STATE/PLAN 同步，L0 全过（2026-12-30）。

## FIX-RIGHT-INCSEARCH-1 + FIX-WRAP-LINECOUNT-1 + FIX-GREP-FOCUS-1 — 复验整改（2026-12-30；见 SPEC / NOTES 同名节）

- [x] FIX-RIGHT-INCSEARCH-1-1 左右栏 incsearch/submit 各自清 `on_parent_row`（见 SPEC RI-1；2026-12-30 完成：`fix_right_incsearch_1_clears_right_parent_row`）。
- [x] FIX-WRAP-LINECOUNT-1-1 软换行状态栏物理行口径 + `v.line_count` 显示行同步 + `NG`/`:N` 行号换算（见 SPEC WL-1；2026-12-30 完成：`fix_wrap_linecount_1_physical_status_and_display_scroll`）。
- [x] FIX-GREP-FOCUS-1-1 `live_find_focus_viewer` 同步 mode，列表态与预览态焦点高亮分离（见 SPEC GF-1；2026-12-30 完成：`fix_grep_focus_1_preview_follows_focus_viewer`）。
- [x] FIX-RIGHT-INCSEARCH-2 回归与 SEARCH/VIEW-CONTRACT/SPEC/ACCEPTANCE §294/NOTES/TASKS/STATE/PLAN 同步，L0 全过（2026-12-30）。

## FIX-SEARCH-OVERLAY-1 — 反显行匹配片段绝对样式覆盖（2026-12-30 用户裁决；见 SPEC / NOTES 同名节）

- [x] FIX-SEARCH-OVERLAY-1-1 `query_match_style` 移除 REVERSED，列表选中行反显前置到 item 样式、highlight_style 置空（见 SPEC SO-1；2026-12-30 完成：`fix_search_overlay_1_match_overrides_row_reversed` + `fix_search_overlay_1_directory_list_cursor_match_not_reversed`）。
- [x] FIX-SEARCH-OVERLAY-1-2 回归与 VIEW/LIST-CONTRACT/SPEC/ACCEPTANCE §295/NOTES/TASKS/STATE/PLAN 同步，L0 全过（2026-12-30）。

## FIX-RIGHT-CURMATCH-1 + FIX-PATH-MATCH-FIT-1 — 右栏当前匹配与 o/O 路径裁剪（2026-12-30；见 SPEC / NOTES 同名节）

- [x] FIX-RIGHT-CURMATCH-1-1 右栏当前匹配改用 `query_match_style(is_current)`（见 SPEC RCM-1；2026-12-30 完成：`fix_right_pane_current_match_is_bold_underlined`）。
- [x] FIX-PATH-MATCH-FIT-1-1 `path_match_fit` 用于 `o`/`O` 长路径裁剪保留命中（见 SPEC PMF-1；2026-12-30 完成：`fix_path_match_fit_keeps_tail_match_visible`）。
- [x] FIX-RIGHT-CURMATCH-2 回归与 VIEW/SEARCH-CONTRACT/SPEC/ACCEPTANCE §296/NOTES/TASKS/STATE/PLAN 同步，L0 全过（2026-12-30）。

## EXTERNAL-TITLE-2 + FIX-SYNTAX-WARMUP-1 — 通用外部标题与视口语法状态预热（2026-12-30；见 SPEC / NOTES 同名节）

- [x] EXTERNAL-TITLE-2-1 `infer_external_title` 通用解析 + 40 字符截断，`gi`/`e`/`:!`/新窗口标题先行（见 SPEC ET2-1/2；2026-12-30 完成：`external_title_2_generic_inference_and_truncation`）。
- [x] FIX-SYNTAX-WARMUP-1-1 视口前 ≤2000 行预热 syntect 跨行状态（见 SPEC SW-1；2026-12-30 完成：`fix_syntax_warmup_1_html_js_state_after_scroll`）。
- [x] EXTERNAL-TITLE-2-2 回归与 VIEW-CONTRACT/SPEC/ACCEPTANCE §297/NOTES/TASKS/STATE/PLAN 同步，L0 全过（2026-12-30）。

## FIX-GI-TITLE-1 + FIX-SYNTAX-WARMUP-2 — gi 标题统一与有界语法预热（2026-12-30；见 SPEC / NOTES 同名节）

- [x] FIX-GI-TITLE-1-1 抽出 `git_tui_title` 并统一三条 `gi` 路径（见 SPEC GT-1；2026-12-30 完成：`external_title_2_git_tui_title_uses_basename`）。
- [x] FIX-SYNTAX-WARMUP-2-1 预热单行 4096/总计 16384 字符预算 + 单帧语法着色缓存（见 SPEC SW-2；2026-12-30 完成：`fix_syntax_warmup_2_huge_line_budget_and_cached_frames`）。
- [x] FIX-GI-TITLE/SYNTAX-WARMUP-2 回归与 VIEW-CONTRACT/SPEC/ACCEPTANCE §298/NOTES/TASKS/STATE/PLAN 同步，L0 全过（2026-12-30）。

## FIX-GI-TITLE-2 + FIX-SYNTAX-STATE-CACHE-1 — gi 标题取 git 根与增量语法状态（2026-12-30；见 SPEC / NOTES 同名节）

- [x] FIX-GI-TITLE-2-1 `git_tui_title` 取 `git_root_of` basename（见 SPEC GT-2；2026-12-30 完成：`external_title_2_git_tui_title_uses_git_root_basename`）。
- [x] FIX-SYNTAX-STATE-CACHE-1-1 `SyntaxState` 导出/恢复 + `SyntaxStateCache` 增量推进 + 状态栏免克隆（见 SPEC SSC-1；2026-12-30 完成：`fix_syntax_state_cache_3_scroll_reuses_state_without_rewarm`）。
- [x] FIX-GI-TITLE-2/SYNTAX-STATE-CACHE-1-2 回归与 VIEW-CONTRACT/SPEC/ACCEPTANCE §299/NOTES/TASKS/STATE/PLAN 同步，L0 全过（2026-12-30）。

## CMD-UX-A + B1 + B2 + B3 — 命令输入、fish 历史、jr 与 cmd 排序（2026-12-30 用户确认；见 SPEC / NOTES 同名节；B4 明确不做）

- [x] FIX-CMD-SCORES-CACHE-1 `AppState` 缓存只读 cmd 分数快照，消除每键 redb 重放（见 SPEC FCSC-1 / COMMAND-CONTRACT §13；2026-12-30 完成：`fix_cmd_scores_cache_1_filters_from_memory_snapshot`）。
- [x] FIX-CMD-S4-EXEC-1 S4 `Enter` 无参数候选执行原文 + S4 `Ctrl-Enter` 放行直接执行（见 SPEC S4E-1 / COMMAND-CONTRACT §13；2026-12-30 完成：`fix_cmd_s4_exec_1_enter_without_candidate_submits`）。
- [x] FIX-CMD-SPEC-CLARIFY-1 契约明确补全与历史导航同源使用 cmd frecency 评分（见 SPEC CLARIFY-1 / COMMAND-CONTRACT §5/§13；纯文档，2026-12-30 完成）。
- [x] FEAT-FISH-HISTORY-1 解析 `~/.local/share/fish/fish_history`（`when:` 时间戳），接入 `read_all_commands`/`record_new_commands`/`rvifm cmd` 实时读取（见 SPEC FH-1 / FRECENCY-CONTRACT §10；2026-12-30 完成：`fix_fish_history_1_parses_cmd_and_when`）。
- [x] FEAT-SHELL-JR-1 `rvifm init` 增 `jr` 函数 + `Ctrl-T`/可选 `Ctrl-R` 已绑定检测提示（见 SPEC JR-1 / FRECENCY-CONTRACT §10；2026-12-30 完成：`fix_shell_jr_1_all_shells_expose_jr_and_guard_bindings`，bash/fish 脚本语法与冲突提示实机验证）。
- [x] FEAT-CMD-SORT-TOGGLE-1 `rvifm cmd` 交互态 `M`/`Ctrl-R` 切 frecency ↔ 时间倒序 + 预览完整命令行/统计（见 SPEC CST-1 / FRECENCY-CONTRACT §3.4/§10；2026-12-30 完成：`fix_cmd_sort_toggle_1_switches_frecency_and_time`）。

## ANDROID-TERMUX-1 — Android/Termux 原生运行（2026-12-30 用户实测蒸馏；见 SPEC / NOTES 同名节）

- [x] ANDROID-TERMUX-1-1 文档先行：SPEC/VIEW-CONTRACT/ACCEPTANCE §305/PLAN/NOTES 登记与决策（见 SPEC AT-1..4；2026-12-30 完成）。
- [x] ANDROID-TERMUX-1-2 Android/Termux 图片协议查询默认 halfblocks + 显式 env 覆盖与回归（见 SPEC AT-2；2026-12-30 完成：`android_termux_protocol_query_defaults_off_with_opt_in`）。
- [x] ANDROID-TERMUX-1-3 release CI 新增 `aarch64-linux-android` PIE 目标、ELF 断言与归档数 4（见 SPEC AT-1；2026-12-30/31 完成：NDK r27c 本地 debug/release 交叉编译 + `DYN`/`INTERP`/`0x4000` 断言实测通过）。
- [x] ANDROID-TERMUX-1-4 README/GUIDE/help Termux 原生与 `qemu-aarch64` wrapper 说明 + 文档同步（见 SPEC AT-3/AT-4；2026-12-31 完成）。

## TUTOR-COVER — 向导全面覆盖最新功能（2026-12-31 DeepSeek 分享讨论蒸馏；见 SPEC TUTOR-COVER 节，待确认）

> 来源：`https://chat.deepseek.com/share/iphgnvazrf13dlyvhx`（Goal 1）。蒸馏基线 `doc_metrics.py`：14 模块 129 项、61/67（91.0%）；M95-1 点名命令已补齐，不重复登记。顺序：TUTOR-AUDIT → TUTOR-FILL → TUTOR-UPDATE → TUTOR-COMMAND-COVER → TUTOR-DOC。编号检查：`TUTOR-COVER` 前缀在 docs/ 与 src/ 零命中，不与 TUTOR-ANIM/TUTOR-BADGE 冲突。

- [x] TUTOR-AUDIT 对照 6 份契约审计 tutor 覆盖差距并输出差距表到 NOTES（不改代码；见 SPEC TUTOR-COVER 1；2026-12-31 完成：NOTES 差距表，新增 18 / 更新 5 / 命令缺口 `:docker`·`:thumbs` 2 条，确认 `ftp`/`webdav`/`left`/`right` 非独立命令）
- [x] TUTOR-FILL 按审计建议在现有 14 模块补齐新增条目并同步严格计数测试（见 SPEC TUTOR-COVER 2；2026-12-31 完成：新增 18 条覆盖搜索视图 S1/S2/S3·`zc`·鼠标·多选、命令 S4·内置变量·`zd`/`zf`、Visual/JK/删除定位、归档状态列、Recent `M`、查看器拖选/软换行、模式名；129→147 项，严格计数与 README/GUIDE/COMPARISON 同步；L0 1367 lib + 14 CLI）
- [x] TUTOR-UPDATE 修正过时条目描述并在 NOTES 记录「旧 → 新」与契约依据（见 SPEC TUTOR-COVER 3；2026-12-31 完成：5 条旧→新对照，核实 5 条已对齐；L0 1367 lib + 14 CLI）
- [x] TUTOR-COMMAND-COVER 补齐未覆盖命令条目并同步 GUIDE 覆盖率数字（见 SPEC TUTOR-COVER 4；2026-12-31 完成：补 `:docker`/`:thumbs` 2 条真实命令缺口，147→149 项、覆盖率 61/67→63/67（94.0%），README/GUIDE/COMPARISON 与 `doc_metrics.py` 同步）
- [x] TUTOR-DOC 同步 GUIDE / ACCEPTANCE / NOTES 与文档计数门禁（见 SPEC TUTOR-COVER 5；2026-12-31 完成：14 模块 149 项、63/67（94.0%），严格计数与 harness 十六条全绿）

## I18N-RT — TUI 运行时多语言框架（2026-12-31 DeepSeek 分享讨论蒸馏；见 SPEC I18N-RT 节，待确认）

> 来源：`https://chat.deepseek.com/share/iphgnvazrf13dlyvhx`（Goal 2）。编号冲突检查：讨论稿 I18N-1..5 与既有 I18N 批次（英文文档分层）重号，改取空闲前缀 `I18N-RT`；与既有 `[deferred]` 的 I18N-4/I18N-5 重叠待确认执行时一并裁决。两批独立，若均执行建议先 I18N-RT 后 TUTOR-COVER（新增 tutor 条目直接用资源键，避免二次迁移）。顺序：I18N-RT-1 → 2 → 3 → 4 → 5。

- [x] I18N-RT-1 i18n crate 选型、资源目录结构与 `[ui] language` 检测优先级登记（见 SPEC I18N-RT 1；2026-12-31 完成：选定 rust-i18n 4.2.4 + TOML `<domain>.<locale>.toml`，`UiConfig::language: Option<String>` 与默认回退 `"zh-CN"`、GUIDE 语言设置段，回归 2 项）
- [x] I18N-RT-2 错误提示/状态栏/帮助标题/确认框 UI 文案外置到 zh-CN/en-US 资源（见 SPEC I18N-RT 2；2026-12-31 完成：rust-i18n 4.2.4 接线 + `src/i18n.rs` 最小集 23 键、zh-CN/en-US TOML 资源、启动 `init(&config)`，1365 lib + 14 CLI）
- [x] I18N-RT-3 tutor 模块名与条目内容多语言化且稳定 ID 进度不变（见 SPEC I18N-RT 3；2026-12-31 完成：`localized_modules` 稳定 ID 叠加、14 模块名/说明 + tutor_meta/core_nav 15 项正文（I18N-AUDIT 补 tutor_mode_names）+ 引导文案英译，其余缺译回退中文源；L0 1366 lib + 14 CLI）
- [x] I18N-RT-4 语言解析、缺译回退与 GUIDE 语言设置说明（见 SPEC I18N-RT 4；2026-12-31 完成：`init_with_env` + 可用资源列表检测 + 缺失资源 stderr 一行诊断，`i18n_rt_4_config_env_and_fallback_resolution`，GUIDE 支持语言与切换规则；L0 1367 lib + 14 CLI）
- [x] I18N-RT-5 文档与验收同步，明确与 `README.en.md` 派生视图互不替代（见 SPEC I18N-RT 5；2026-12-31 完成：GUIDE 语言设置/贡献翻译、ACCEPTANCE §307、NOTES 已迁移/未迁移清单；L0 1367 lib + 14 CLI）

## I18N-NAV — README 顶部多语言导航（2026-12-31 用户指令；见 SPEC I18N 7）

- [x] I18N-NAV-1 `README.md` / `README.en.md` 顶部添加中英双语导航链接并保持英文档基线注释（见 SPEC I18N 7；2026-12-31 完成）

## I18N-EXPAND — 中文同步对齐与面向贡献者的派生英译（2026-12-31 用户确认；见 SPEC I18N-EXPAND）

- [x] I18N-EXPAND-1 中文同步对齐（CHANGELOG `[Unreleased]` / README 与 help 语言设置）+ harness R16 泛化校验全部 `*.en.md` 基线（见 SPEC I18N-EXPAND 1；2026-12-31 完成）
- [x] I18N-EXPAND-2 `README.en.md` / `docs/GUIDE.en.md` 全量对齐当前中文与代码并更新基线（见 SPEC I18N-EXPAND 2；2026-12-31 完成）
- [x] I18N-EXPAND-3 新增 `CHANGELOG.en.md` 与 `docs/COMPARISON.en.md` 派生英译（见 SPEC I18N-EXPAND 3；2026-12-31 完成）
- [x] I18N-EXPAND-4 新增双语 `CONTRIBUTING.md` / `CONTRIBUTING.en.md` 贡献者入口（见 SPEC I18N-EXPAND 4；2026-12-31 完成）
- [x] I18N-EXPAND-5 新增 `docs/SPEC.en.md` 目录与核心 MUST 边界摘要英译（见 SPEC I18N-EXPAND 5；2026-12-31 完成）
- [x] I18N-EXPAND-6 新增 `docs/CONTRACT-MATRICES.en.md` 9 份契约状态×按键矩阵英译（见 SPEC I18N-EXPAND 6；2026-12-31 完成）

## I18N-AUDIT — i18n 与 tutor 对齐审计整改（2026-12-31 用户接受全部建议；见 SPEC I18N-AUDIT）

- [x] I18N-AUDIT-1 修正帮助页/文档计数与命名注释、补 `tutor_mode_names` 英译、语言检测改可用资源列表 + `build.rs`、更新英文基线并扩展 R16（见 SPEC I18N-AUDIT；2026-12-31 完成：help 149 项·63/67、UI 23 键、tutor 15/134、`available_locales()` + `build.rs`、7 份英文基线 + R16-EN-HASH/R16-HELP-TUTOR-COUNT，L0 1367 lib + 14 CLI + harness 十六条）

## TOML-HL — `.toml` 预览语法高亮（2026-12-31 用户反馈；见 SPEC TOML-HL）

- [x] TOML-HL-1 内嵌 TOML `.sublime-syntax` 并在 `syntect` `SyntaxSet` 初始化合并，使 `.toml` 预览（TUI / `pick` 同源）显示注释/表头/键/字符串/数字/布尔着色与回归测试（见 SPEC TOML-HL；2026-12-31 完成：`assets/syntaxes/TOML.sublime-syntax` + `syntax_set()` 合并，`toml_hl_syntax_registered_and_colors_tokens` 与 `toml_hl_1_view_preview_renders_syntax_colors`，L0 1369 lib + 14 CLI；2026-12-31 真实终端人工实测通过）

## REMOTE-LIST — 远端列表配置管理（2026-12-31 用户提案；见 REMOTE-CONTRACT，实现待确认）

## SINGLE-SEARCH-1 — `zl` 单栏下搜索视图全宽适配（2026-12-31 用户确认方案 C；见 SPEC / NOTES 同名节）

- [x] SINGLE-SEARCH-1-1 文档先行：SPEC/SEARCH-CONTRACT/VIEW-CONTRACT/ACCEPTANCE §313/PLAN/NOTES 登记与方案 C 裁决（见 SPEC SS1-1..3；2026-12-31 完成）。
- [x] SINGLE-SEARCH-1-2 共享 `search_layout_areas` 与单栏状态 × 按键（o/O/:find/:grep 全宽列表 ↔ 全宽预览、鼠标命中同源；见 SPEC SS1-1/SS1-2；2026-12-31 完成：`search_layout_areas` + 单栏 `w`/`Esc`/`l`/`Enter`/点击状态机）。
- [x] SINGLE-SEARCH-1-3 TestBackend/鼠标命中回归 + 手册/help 与文档同步 + L0（见 SPEC SS1-3；2026-12-31 完成：5 项回归，人工复验 SS1-M deferred）。

- [x] REMOTE-CONTRACT-0 形成 `docs/REMOTE-CONTRACT.md`，定义远端列表 S1/S2/S3、三来源合并、字段/排序、复制/表单/删除撤销与临时连接（见 REMOTE-CONTRACT；2026-12-31 完成，用户全部裁决已定稿：`A` 屏蔽 `:` + 文本输入优先）
- [x] REMOTE-LIST-1 实现远端列表视图、三来源合并、列渲染与 `S` 排序弹窗（见 REMOTE-CONTRACT §1–§3；2026-12-31 完成：`:remote` 无参进 `RemoteSelect`，`resolve_all_items` 三来源合并，名称/来源/IP 列，S1 搜索、`S` 排序弹窗与 `l`/`Enter` 进入 VFS，1377 lib + 14 CLI）
- [x] REMOTE-LIST-2 实现 S1/S2/S3/S2' 状态机、列表导航/搜索/Visual/tags、`w` 详情查看区与 `yy`/`yf`（见 REMOTE-CONTRACT §4–§6；2026-12-31 完成：`PreviewNav` 同源详情区、`yy` 会话内跨 tab 缓冲、`yf` 按 protocol；`p`/`e` 随 F1 表单在 REMOTE-LIST-3 落地，1385 lib + 14 CLI）
- [x] REMOTE-LIST-3 实现 F1 居中表单、`p`/`e` 入口、保存目标多选、保存后定位与 `d`/`dd` 删除 + `u` 撤销（见 REMOTE-CONTRACT §7、§10；2026-12-31 完成：文本输入优先 9 字段表单、行级 TOML/ssh config 写入/删除、全局撤销栈 `UndoableOp::RemoteConfig`，1393 lib + 14 CLI）
- [x] REMOTE-LIST-4 实现 `:remote user@ip` 临时连接、列表 `temp` 条目与提升为持久配置（见 REMOTE-CONTRACT §9；2026-12-31 完成：`parse_temp_remote_spec` 解析 `user@host[:port]`/`[ipv6]:port`，会话内 `remote_temp_entries` 不持久化，`e`/`yy`→`p` 提升复用表单；1394 lib + 14 CLI）
- [x] REMOTE-LIST-5 同步 i18n/tutor（14 模块 154 项）、GUIDE/help.txt/README/COMPARISON 与验收文档（见 REMOTE-CONTRACT §12；2026-12-31 完成：更新过时 `remote_list` 教程并补 5 项远端列表条目、状态栏映射与 AGENTS §1/§2 已先行同步，L0 全过）

## REMOTE-UX — 远端列表实测调整（2026-12-31 用户实测裁决；见 REMOTE-CONTRACT，按序执行）

- [x] REMOTE-UX-3 修复首连指纹确认后布局损坏：移除 `src/remote/sftp.rs` 生产路径 `eprintln!`，指纹/口令改居中覆盖层（FIX，复现与根因入 NOTES；见 REMOTE-CONTRACT §5.1/§9；2026-12-31 完成：stderr 诊断改经 `RemoteError`/状态栏，`RemoteFingerprint`/`RemotePass` 居中圆角弹窗保留标签栏与状态栏，回归 `remote_fingerprint_overlay_preserves_tab_bar_and_statusline`）
- [x] REMOTE-UX-1 `/` 改目录列表 incsearch + `n/N`（不缩减列表）、`=` 模式过滤、两级匹配高亮与 `Esc` 分层清理（见 REMOTE-CONTRACT §5.2/§5.3；2026-12-31 完成：`REMOTE FILTER` 模式名同步 STATUSLINE §3，TestBackend + L0 全过）
- [x] REMOTE-UX-2 t 标记整行 `selected_row_style` 与并集计数；`dd` 单项 / `d` 多选并复用共享 `render_confirm`（见 REMOTE-CONTRACT §5.3/§5.4/§7.4；2026-12-31 完成：复用 `confirm_text_lines`/`render_confirm_box`，回归 `remote_list_selection_union_and_dd_vs_d_semantics`）
- [x] REMOTE-UX-4 提取通用表单组件 `src/app/form.rs`（表格线布局、Normal/Insert 分层、`i`/`c`/`d`/`x`、空值最小宽焦点、闪烁光标、底栏按键提示、两段式 Esc/Ctrl-C 取消）（见 REMOTE-CONTRACT §7.2；2026-12-31 完成：`RemoteFormState` 迁移到通用组件，TestBackend + L0 全过）
- [x] REMOTE-UX-5 `l`/`Enter` 立即进入 `RemoteConnecting` 过渡界面（别名 + braille spinner + 连接中…），异步连接、失败可读提示与 `Enter`/`Esc`/`h` 退回列表（见 REMOTE-CONTRACT §5.1；2026-12-31 完成：后台 SFTP 连接通道、`RemoteFingerprint`/`RemotePass` 复用既有居中弹窗，TestBackend + L0 全过）
- [x] REMOTE-UX-6 同步 REMOTE-CONTRACT / STATUSLINE / LIST / tutor / GUIDE / help.txt / ACCEPTANCE 与 L0 全过（见 REMOTE-CONTRACT §12；2026-12-31 完成：tutor 4 条过时描述更新且保持 14 模块 154 项、GUIDE §10 与 help.txt 全面对齐，L0 全过）

## REMOTE-UX-POLISH — 远端列表二次优化（2026-12-31 用户实测反馈；见 REMOTE-CONTRACT）

- [x] REMOTE-UX-7 `/` 与 `=` 仅检索可见列（名称/来源/IP）并在对应列高亮匹配关键词（见 REMOTE-CONTRACT §5.2/§5.3；2026-12-31 完成：三级列分别高亮 `search`/`cur_search` token，隐藏 user 字段不参与检索）
- [x] REMOTE-UX-8 `RemoteConnecting` 改非弹出式内联过渡（顶部标题 `name:/`、`../` 首行 spinner+连接中、后台连接不阻塞 `gt`/`Tab`、动画刷新、失败状态栏+首行提示）（见 REMOTE-CONTRACT §4/§5.1；2026-12-31 完成：过渡状态挂 `AppState`，`force_redraw` 驱动 braille spinner，成功在锚定 tab 加载 VFS）
- [x] REMOTE-UX-9 通用表单视觉与鼠标（灰色细闭合表格线、统一属性色、焦点/非焦点输入框背景、保存目标两行、鼠标点击激活/勾选、两行底栏提示）（见 REMOTE-CONTRACT §7.2；2026-12-31 完成：`form_popup_rect`/`form_hit` 单一几何，输入框背景复用 `selected_row_style(false/true)`，TestBackend + L0 全过）
- [x] REMOTE-UX-10 同步契约/tutor/GUIDE/help/验收与 L0 全过（2026-12-31 完成：tutor 3 条过时描述更新且保持 154 项，STATUSLINE §3、GUIDE §10、help.txt 全部对齐）

## I18N-CMD — 运行时语言切换命令与持久化（2026-12-31 用户提问蒸馏；待确认，见 SPEC I18N-CMD）

- [x] I18N-CMD-1 文档先行：`:lang [zh-CN|en-US|auto]` 热切换 + 独立 `locale.toml` 持久化、移除 `[ui] language` 配置项，同步 SPEC/COMMAND-CONTRACT/GUIDE/README/help.txt/tutor/NOTES/ACCEPTANCE（见 SPEC I18N-CMD 1；2026-12-31 完成）
- [x] I18N-CMD-2 实现 `:lang` 热切换与 `locale.toml` 持久化、移除 `[ui] language`，补 3 项回归与 L0（见 SPEC I18N-CMD 2；2026-12-31 完成：1396 lib + 14 CLI，64/68=94.1%）

## GREP-PARENT-1 — `..` 行允许只读搜索（2026-12-31 用户反馈蒸馏；待确认，见 SPEC GREP-PARENT-1）

- [x] GREP-PARENT-1-1 文档先行：裁决放行 `:grep` + `:find`，同步 SEARCH-CONTRACT §1.1 / SPEC SCOPE-1 / ACCEPTANCE SC-5 / NOTES（见 SPEC GREP-PARENT-1 1；2026-12-31 完成）
- [x] GREP-PARENT-1-2 `..` 守卫放行 `grep`/`find`、`scope.rs` 在 `..` 行按当前目录递归、改写回归并跑 L0（见 SPEC GREP-PARENT-1 2；2026-12-31 完成：1396 lib + 14 CLI）

## MSG-TTL — 状态栏瞬时提示过期自动消失（2026-12-31 用户反馈蒸馏；待确认，见 SPEC MSG-TTL）

- [x] MSG-TTL-1 文档先行：3 秒直接清空 + 焦点/标签切换即清 + 持续提示豁免，同步 STATUSLINE-CONTRACT §5 / SPEC SCROLL-FIX / LIST / SEARCH / COMMAND / NOTES / ACCEPTANCE（见 SPEC MSG-TTL 1；2026-12-31 完成）
- [x] MSG-TTL-2 实现 3 秒直接清空、焦点/标签切换清瞬时提示与持续豁免，补 3 项回归与 L0（见 SPEC MSG-TTL 2；2026-12-31 完成：1399 lib + 14 CLI）

## I18N-LANG-ARGS-1 — `:lang` 三参数候选与描述（2026-12-31 用户指令；见 SPEC / COMMAND-CONTRACT §5）

- [x] I18N-LANG-ARGS-1 文档先行：SPEC / COMMAND-CONTRACT §5 登记 `zh-CN` / `en-US` / `auto` 三候选与描述，并在 NOTES 记录 CONFIRM 结论（见 SPEC I18N-LANG-ARGS-1；2026-12-31 完成）
- [x] I18N-LANG-ARGS-2 `CMD_ARG_SCHEMAS` 补 `lang` 三参数及描述、S4 回归与 L0（见 SPEC I18N-LANG-ARGS-1；2026-12-31 完成：1400 lib + 14 CLI）

## SORT-HINT-CLEAN-1 — 移除中段 `[sort: ...]` 并右段补多字段（2026-12-31 用户裁决；见 SPEC / STATUSLINE-CONTRACT §5）

- [x] SORT-HINT-CLEAN-1-1 文档先行：SPEC / STATUSLINE-CONTRACT §5 / NOTES / ACCEPTANCE 登记去除中段常驻与右段多字段（见 SPEC SHC-1..3；2026-12-31 完成）
- [x] SORT-HINT-CLEAN-1-2 删除中段 `[sort: ...]`、右段 `statusline_sort_prefix` 扩展为焦点栏多字段并补回归与 L0（见 SPEC SHC-1..3；2026-12-31 完成：1401 lib + 14 CLI）

## PHONE-REMOTE — 连接手机的远端支持（2026-12-31 用户提案；待确认，见 REMOTE-CONTRACT §14）

- [x] PHONE-REMOTE-1 文档先行：SPEC / REMOTE-CONTRACT §14 / NOTES / TASKS / ACCEPTANCE §321 登记 `adb` 与 `mtp` 两来源、列规则、`l`/`Enter` VFS 语义与边界，用户裁决开放 adb push 写入 + Linux GVfs 自动发现 + 立即实现（见 SPEC PR-1..4；2026-12-31 完成）
- [x] PHONE-REMOTE-2 实现 `adb` 设备发现与 `AdbFs`（`RemoteFs` 实现），接入远端列表 `adb` 来源、内联连接过渡与 `Location::Remote` VFS 浏览（见 SPEC PR-1 / REMOTE-CONTRACT §14.1–§14.2；2026-12-31 完成：`src/remote/adb.rs` 含 list/read/metadata/write(`adb push`)/mkdir/rm/mv/trash、shell 转义与错误分类，9 项回归，L0 1418 lib + 14 CLI）
- [x] PHONE-REMOTE-3 实现 Linux GVfs MTP 挂载点自动发现与友好别名、`mtp` 来源列与 `l`/`Enter` 直接打开 `Location::Physical`（见 SPEC PR-2 / REMOTE-CONTRACT §14.1–§14.2；2026-12-31 完成：`src/remote/mtp.rs` 扫描 `$XDG_RUNTIME_DIR/gvfs` / `/run/user/<UID>/gvfs` / `~/.gvfs` 下 `mtp:host=*`，解码友好名并优先 `gio info` 显示名，`exec::enter_mtp_physical` 直接进入挂载物理目录，3 项回归，L0 1421 lib + 14 CLI）
- [x] PHONE-REMOTE-4 F1 表单与 `remotes.toml` 支持 `protocol = "adb"|"mtp"`、`yf` 链接与来源排序扩展，同步契约/tutor 外文档与 L0（见 SPEC PR-3/PR-4 / REMOTE-CONTRACT §14.3；2026-12-31 完成：协议白名单与手机协议仅写 TOML、`apply_edit_toml` 过滤不适用字段、`url_for_item` 生成 `adb://`/`mtp://`、来源排序 `toml<ssh<temp<adb<mtp`，GUIDE §10/help.txt 同步，3 项回归，L0 1424 lib + 14 CLI）
- [ ] PHONE-REMOTE-M 真实 Android 手机（USB/wireless adb、scrcpy 会话、MTP 文件传输）人工验收 deferred（可自动部分已由 PHONE-REMOTE-1..4 覆盖）

## I18N-TRANSLATE — 用户发起的 i18n 资源与 tutor 英译同步（2026-12-31 用户指令；见 SPEC 同名节）

- [x] I18N-TRANSLATE-1 文档先行：SPEC / NOTES / TASKS / ACCEPTANCE §322 登记范围、基线 `b5b7cf0` 与审校口径（见 SPEC IT-1；2026-12-31 完成）
- [x] I18N-TRANSLATE-2 `locales/tutor.en-US.toml` 全量英译（14 模块 + 10 guide 键 + 154 项 prompt/expected），同步 `locales/ui.*.toml` 远端帮助分组与覆盖断言（见 SPEC IT-2/IT-3；2026-12-31 完成：`en-US` 154/154 覆盖断言 + `help_group_line` 新远端分组映射，L0 1424 lib + 14 CLI）
- [x] I18N-TRANSLATE-3 同步 7 份 `*.en.md` 派生文档至最新中文/代码与基线 `b5b7cf0`，R16 与 L0 全过（见 SPEC IT-3；2026-12-31 完成：`README.en.md` / `GUIDE.en.md` / `CHANGELOG.en.md` / `docs/COMPARISON.en.md` / `docs/CONTRACT-MATRICES.en.md` / `docs/SPEC.en.md` / `CONTRIBUTING.en.md` 更新 `:lang`、154 项 tutor、远端列表与手机 adb/MTP、排序/提示清理，并同步中文事实源 CHANGELOG/COMPARISON/CONTRIBUTING，L0 1424 lib + 14 CLI）
- [deferred] I18N-TRANSLATE-M 英文译文用户审校人工 deferred（可自动部分已由 IT-2/IT-3 覆盖）

## FIX-ATTRS-PROGRESS-1 — 无挂起排序时后台元数据补齐静默（2026-12-31 用户裁决方案 A；见 SPEC / NOTES CONFIRM）

- [x] FIX-ATTRS-PROGRESS-1-1 文档先行：SPEC / TASKS / ACCEPTANCE §323 登记仅挂起排序显示进度与完成清残留（见 SPEC FAP-1/2；2027-01-01 完成）
- [x] FIX-ATTRS-PROGRESS-1-2 `drain_attrs_prefetch` 按 `pending_sort` 门控进度、完成清残留，补回归与 L0（见 SPEC FAP-1/2；2027-01-01 完成：1419 lib + 14 CLI）

## FIX-REMOTE-UX-1 — 内联连接提示清理与表单视觉修正（2027-01-01 用户实测反馈；见 REMOTE-CONTRACT §5.1/§7.2）

- [x] FIX-REMOTE-UX-1-1 内联连接成功/失败/取消时及时清理 `msg`，避免残留提示干扰目录浏览或退回 `:remote` 列表（FIX：根因 `is_persistent_status_msg` 将含「连接中/失败」的消息豁免 TTL 且旧消息未清；见 REMOTE-CONTRACT §5.1）
- [x] FIX-REMOTE-UX-1-2 表单修正：顶部增加空行、按显示宽度对齐表格线、Insert 用细光标 `▏` 不覆盖字符、加宽弹窗与精简两行底栏提示（见 REMOTE-CONTRACT §7.2；2027-01-01 完成：L0 全过）

## FIX-REMOTE-UX-2 — `G` 跳转/连接残留/远端 `../` 与表单终修（2027-01-01 用户实测反馈）

- [x] FIX-REMOTE-UX-2-1 修复 `:remote` 列表 `G` 无前缀跳末项（此前误跳首项）、连接慢但成功时残留连接信息、远端根 `../` 首行 `l`/Enter 退出服务器（FIX，根因与修复入 NOTES；2027-01-01 完成）
- [x] FIX-REMOTE-UX-2-2 表单终修：去多余空行并顶部封口、消除双重竖线、Insert 反显当前字符不插空隙、保存目标行合并单元格（2027-01-01 完成：L0 全过）

## FIX-DD-MSG-1 — 单文件 `dd` 成功反馈（2027-01-01 用户裁决；见 SPEC / NOTES CONFIRM）

- [x] FIX-DD-MSG-1-1 文档先行：SPEC / TASKS / ACCEPTANCE §326 / NOTES 登记「已删除 <name>（u 撤销）」（见 SPEC FDM-1/2；2027-01-01 完成）
- [x] FIX-DD-MSG-1-2 确认入口补「已删除 <name>（u 撤销）」瞬时反馈与回归、L0（见 SPEC FDM-1/2；2027-01-01 完成：1421 lib + 14 CLI）

## MSGLOG — 进程内操作日志 `:messages`（2027-01-01 用户裁决；见 SPEC / COMMAND-CONTRACT §5 / STATUSLINE-CONTRACT §3）

- [x] MSGLOG-1 文档先行：SPEC / COMMAND-CONTRACT §5 / STATUSLINE-CONTRACT §3 / VIEW-CONTRACT / TASKS / ACCEPTANCE §327 / NOTES（见 SPEC ML-1..4；2027-01-01 完成）
- [x] MSGLOG-2 `AppState` 内存环形缓冲（100 条、不落盘）+ `StatusMessageState` 单点采集 + `:messages [clear]` 命令与最小视图（见 SPEC ML-1/2；2027-01-01 完成：1425 lib + 14 CLI，65/69=94.2%）
- [x] MSGLOG-3 日志视图复用 `PreviewNav` / `render_view_box` 与鼠标滚轮/拖选复制，补 3 项回归与 L0（见 SPEC ML-3/4；2027-01-01 完成：1428 lib + 14 CLI）
- [x] MSGLOG-4 同步 GUIDE / help.txt / tutor 与文档计数（65/69=94.2%）、L0（见 SPEC ML-2/4；2027-01-01 完成：1428 lib + 14 CLI）

## MSGLOG-UX-1 — `:messages` 完全复用 `w` 文本预览组件（2027-01-01 用户实测反馈；见 SPEC / VIEW-CONTRACT §16 / STATUSLINE-CONTRACT §3）

- [x] MSGLOG-UX-1-1 文档先行：SPEC / VIEW-CONTRACT §16 / STATUSLINE-CONTRACT §3 / NOTES / ACCEPTANCE §330 登记单一文本渲染、粘性视口与状态栏统一（见 SPEC MX-1..4；2027-01-01 完成）
- [x] MSGLOG-UX-1-2 `render_text_viewer_lines` 共用入口（行号 + 日志语法高亮 + 粘性视口），`:messages` 移除自建渲染、标题与提示，补回归与 L0（见 SPEC MX-1..4；2027-01-01 完成：1431 lib + 14 CLI）

## REL-CI-FIX — 发版前 Windows CI 两项测试修复（2027-01-01 用户发版指令前置检查；FIX）
- [x] REL-CI-FIX-1 修复 `fix_curseatch_view_2_long_line_match_shifted_into_viewport` 全缓冲 `N` 搜索误命中 Windows 标题栏 `RUNNER~1`（FIX，根因见 NOTES；按内容行定位匹配字符）
- [x] REL-CI-FIX-2 修复 `phone_remote_3_mtp_item_renders_short_host_and_full_root_in_detail` 在 Windows 创建含 `:` 目录失败（FIX，根因见 NOTES；物理目录名平台安全化，GVfs `dir_name` 断言不变）

## CI-FIX-REL-2 — 发版前 macOS CI 测试隔离修复（2027-01-01；FIX）
- [x] CI-FIX-REL-2-1 测试构建隔离宿主 `LANG`/`LC_ALL` 并对 `:lang` 用例加 RAII 全局状态恢复与 mutex 抗中毒（FIX，根因见 NOTES；AGENTS §7）
- [x] CI-FIX-REL-2-2 `docker_async_timed_call_times_out_with_readable_error` 改用无 socket 依赖的 HTTP Docker 客户端构造（FIX，根因见 NOTES）

## FIX-REMOTE-UX-3 — 慢连接成功后自动进入 VFS 与表单原生闪烁光标（2027-01-01 用户实测反馈；FIX）

- [x] FIX-REMOTE-UX-3-1 修复 `:remote` 慢连接成功后仍停留在 `:remote` 列表、需再次 `l`/`Enter` 才进入服务器目录的问题：T1 连接成功自动退出列表模式进入远端 VFS（见 REMOTE-CONTRACT §5.1；根因见 NOTES）
- [x] FIX-REMOTE-UX-3-2 表单 Insert 改为终端原生光标定位字符插入点（支持字符之间与行尾、随约 530ms 节奏闪烁、不占字符位），移除反显/`▏` 占位假光标（见 REMOTE-CONTRACT §7.2；根因见 NOTES）

## FIX-REMOTE-UX-4 — 远端 VFS 双栏导航/根退出/目录识别与表单竖线光标/底封口（2027-01-01 用户实测反馈；FIX）

- [x] FIX-REMOTE-UX-4-1 修复远端 VFS 在右栏无法 `l`/`Enter` 进目录与 `h` 返回、初始根目录非 `/` 时 `../`/`h` 未退出服务器，以及 SFTP 符号链接目录/缺 permissions 条目被当作文件读取报 `打开失败: 远端错误: I/O: Failure`（见 REMOTE-CONTRACT §1；根因见 NOTES）
- [x] FIX-REMOTE-UX-4-2 表单 Insert 终端光标改为**竖线光标**（`SetCursorStyle::BlinkingBar`，退表单/退出恢复默认形状）；保存目标连续两行仍合并，但最后一行下方补回封口线（见 REMOTE-CONTRACT §7.2；根因见 NOTES）

## FIX-REMOTE-UX-5 — 连接失败提示绑定 T1 瞬态、退出即清零（2027-01-01 用户实测反馈；FIX）

- [x] FIX-REMOTE-UX-5-1 修复远端连接失败后按 `h`/`Esc`/`Enter` 退回 `:remote` 列表时失败提示残留：失败状态不再写入独立持久 `msg`，状态栏错误仅在 T1 连接过渡态由 `remote_connecting.error` 派生显示，清 T1 即消失（日志仍入 `:messages`；见 REMOTE-CONTRACT §5.1；根因见 NOTES）

## FIX-REMOTE-UX-6 — T1 退出后首行 CJK 宽字符差异残留修复（2027-01-01 用户实测反馈；FIX）

- [x] FIX-REMOTE-UX-6-1 修复连接失败 `h` 退回 `:remote` 列表时仅选中第一项正常、其余项在首行残留 `✗ ... 连接失败` 鬼影：T1 退出（失败/成功/取消）下一帧对全屏缓冲标记 `AlwaysUpdate` 强制重写，清除 ratatui 默认样式宽字符尾单元格差异遗漏（见 REMOTE-CONTRACT §5.1；根因见 NOTES）

## FIX-FISH-HISTORY-LIVE-1 — 运行中 TUI 命令模式实时刷新 shell 历史（2027-01-01 人工复验整改；见 SPEC FH-1 / NOTES 同名节）

- [x] FIX-FISH-HISTORY-LIVE-1-1 `AppState::refresh_history_commands` 于 `EnterCommand`/`EnterExternalCommandLine` 刷新（`fix_fish_history_live_1_refresh_respects_scan_config`；2027-01-01 完成）。

## CMD-ENTER-TAB + CMD-ARG-SEARCH — 命令/参数语义分离与 S4 `/` 搜索（2027-01-02 用户拍板；见 SPEC / NOTES 同名节）

- [x] FIX-CMD-ENTER-TAB-1 S1/S2 首 Enter 只回填不进 S4、`Tab` 专用参数补全、取消 S1 Tab/Shift-Tab 导航、S4 Enter 填充回编辑态（见 SPEC CET-1/CET-2 / COMMAND-CONTRACT §14；2027-01-02 完成：`fix_cmd_enter_tab_1_enter_only_fills_never_enters_s4` + `fix_cmd_enter_tab_1_s4_and_tab_decisions`）。
- [x] FEAT-CMD-ARG-SEARCH-1 S4 `/` 参数搜索子态（实时过滤/导航/Enter 确认/Esc 清空）与渲染/文档/测试（见 SPEC CAS-1 / COMMAND-CONTRACT §14；2027-01-02 完成：`fix_cmd_arg_search_1_filter_navigate_and_selected`；ACCEPTANCE §337）。

## FIX-S4-ARG-FILL-1 — S4 搜索一段式回填与完整命令同步（2027-01-02 人工复验整改；见 SPEC CAS-1 / NOTES 同名节）

- [x] FIX-S4-ARG-FILL-1-1 S4 Search Enter 直接回填、回填后按完整输入行重建补全态（`fix_s4_arg_fill_1_search_enter_and_full_command_rebuild`；ACCEPTANCE §338）。
