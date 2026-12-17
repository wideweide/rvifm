# REVIEW — 评估报告索引与最新结论（M35-3：归档制）

> **本文件只保留最新评估的结论摘要与历史索引**；完整报告按批次归档在
> `docs/reviews/REVIEW-<日期>.md`（AGENTS §2 职责边界；M35-3 确立的归档制——
> 避免"主文过期、附录最新"的读者陷阱）。

## 历史报告

| 日期 | 报告 | 基线 | 状态 |
|---|---|---|---|
| 2026-11-19 | [REVIEW-2026-11-19.md](reviews/REVIEW-2026-11-19.md) | `9532cd0`（v0.8.x） | 已整改（AUDIT 18/18 闭环） |
| 2026-11-21 | [REVIEW-2026-11-21.md](reviews/REVIEW-2026-11-21.md) | `ba7c995`（v0.11.0） | M35–M40 由本报告蒸馏登记 |
| 2026-11-27 | [REVIEW-2026-11-27.md](reviews/REVIEW-2026-11-27.md) | `6cded08`（v1.4.0+） | M47–M85 全面审计 + 发布门禁结论 |
| 2026-11-28 | [REVIEW-2026-11-28.md](reviews/REVIEW-2026-11-28.md) | `0538dd5`（v1.5.0） | 用户复核报告；结论蒸馏为 M90–M95 |
| 2026-12-17 | 既有审计报告复核（摘要见下） | `a866af2`（v1.6.0 后） | **最新**——已整改（AUDIT-FU 5/5 闭环） |

## 最新评估（2026-12-17，AUDIT-FU 复核）

- 复核既有只读审计报告（基线 `30c561a`）对当前 HEAD `a866af2` 的适用性：FRE-PICK-UI 已交付、终端选择器只读行为保持；未解决项按 5 簇登记为 `AUDIT-FU-1..5`（TASKS）。
- 结论投递：归档/RAR 文档与 `.deb` VFS 覆盖（FU-1）、发布停止口径（FU-2）、GUIDE 搜索/替换（FU-3）、契约与状态栏映射（FU-4）、验收/harness/文档卫生（FU-5）。
- 详情与逐项证据见 NOTES「AUDIT-FU 复核」节。

## 历史评估（2026-11-21，v0.11.0 复核）结论摘要

- **总体**：M34 的小步交付质量明显好于早期批次；但 `ops.rs` / `remote/mod.rs` 与
  v0.9.0 逐字节相同——复制与传输两条主链未动（P0：复制丢元数据/链接、双读、
  整文件入内存、同名即失败）。
- **harness**：0 个未勾任务；但 AGENTS §10 / SPEC 7z-rar / STATE-TASKS-PLAN-README
  存在 6 处漂移（H-1~H-6）——**已随 M35-1 清零**；一致性校验固化为
  `scripts/harness_check.py` 七规则（M35-2，CI required）。
- **竞品差距**（按"会不会换回 TC/DC"排序）：①搬数据不可靠（M36）；
  ②归档只能看不能取（M37-2 :extract）；③检索结果不可操作（M38-1）；
  ④批量运维缺失（M37）；⑤远端只到能用（M39-4）。
- **完整报告与证据索引**：[reviews/REVIEW-2026-11-21.md](reviews/REVIEW-2026-11-21.md)。

## 结论投递

报告结论已按 AGENTS §8.2 蒸馏：M35–M40 → SPEC/TASKS/ACCEPTANCE/PLAN；
核查记录与实现期决策 → NOTES；本文档此后只做索引与摘要更新。

## 历史评估（2026-11-27，发布前全面审计）结论摘要

- M47–M85 实现与本地门禁全绿；CI 曾因 Windows CRLF / macOS 标题截断连续失败，已在 AUDIT-1 修复，以最新 main CI 为准。
- harness 文档矛盾（「不发布」口径）与用户授权对齐；ACCEPTANCE 未勾项完成自动/manual 分诊；tutor 验证条款落实为 14 模块 105 项严格计数测试。
- 发布建议：1.5.0（minor）、tag v1.5.0、三 musl 归档 + SHA256SUMS；crates.io 不发布；人工终端项保持 deferred。
- 完整证据见 [reviews/REVIEW-2026-11-27.md](reviews/REVIEW-2026-11-27.md)。

## 发布验证（2026-11-27，v1.5.0）

- main CI run 45993907109：三平台 test + fuzz + supply-chain 全绿。
- tag CI run 45996577565：release + release-checksums 全绿；GitHub Release 含 3 个 musl 归档与 3 行 SHA256SUMS，`sha256sum -c` 通过；aarch64 静态 ELF、x64-musl `--version = rvifm 1.5.0`。
- crates.io 未发布（停 1.0.0）；人工终端项保持 deferred。

## 最新评估（2026-11-28，v1.5.0 用户复核）结论摘要

- 代码面合格：生产路径零 `unwrap`/`expect`/`panic!`，fuzz/proptest/deny 齐备；预览与渲染栈异步化是最大技术跃升。
- 可信度是主要短板：main HEAD 三平台 CI 连红（Windows/macOS 主题与高亮断言）；crates.io 仍停 1.0.0 而 README 引导 `cargo install`；harness_check 三条正则退化且 R6 提前 `break`，实际给出假绿；100k 目录 6.83s 未优化。
- 结论按类型投递：可信度恢复 → M90；传输补完 → M91；目录性能 → M92；运维深度 → M93；质量债 → M94；体验治理 → M95。原稿 M89–M94 因 M89 已占用而顺延（见 NOTES）。
- 本轮仅蒸馏登记，等待用户确认后执行；报告原文见 [reviews/REVIEW-2026-11-28.md](reviews/REVIEW-2026-11-28.md)。

## 补充评估（2026-11-28，Arke 异步原则对照）

- 用户提供的 Arke 分析核心是「UI 线程永不阻塞」；rvifm 预览链已具备同构实现（M60/M61/M62/M83/M85 + generation/debounce）。
- 剩余真实缺口为乐观占位反馈与 LRU 缓存淘汰，已登记 M96；目录/运维异步化由 M92/M93 覆盖，不重复。
- 本结论只登记，等待用户确认后执行；原文不复制，按 §8.2 投递到 SPEC/NOTES。

## 最新评估（2026-11-28 复核，`~/rc.md`）结论摘要

- 基线 `2727040`（M100-2）：比 `v1.5.0` 领先 77 提交 / 50 文件，Release 仍是 v1.5.0、crates.io 仍 1.0.0——代码改进未交付给用户。
- 三平台 test job 已全绿，但 main run 46131729042 因 supply-chain `cargo deny check`（exit 4）整体 failure；harness_check 已修好却未接入 CI，R12 休眠。
- 100k 首屏 450.97ms 达成但口径改为「跳过全量 stat」，且 `lazy_attrs` 下 `:sort size/mtime` 产生排序正确性回归（P1）。
- 8 条新命令三处文档全缺；向导覆盖率按全命令口径 78%，非 93%。
- 结论投递：CI/文档可信度 → M101；排序正确性 → M102；队列后台化 → M103；可发现性 → M104。发布建议因用户既有「不发布」决策不采纳（见 NOTES）。
- 本轮仅蒸馏登记，等待用户确认后执行；报告原文见 [reviews/REVIEW-2026-11-28-rc.md](reviews/REVIEW-2026-11-28-rc.md)。

## 发布闭环（2026-11-28，v1.6.0）

- main CI run 46143616681（最终工作流修正后）：三平台 test + fuzz + supply-chain + harness consistency 全绿（自审修复 Windows 2s 加载阈值抖动后）。
- tag `v1.6.0`（指向 35f6ea0）→ tag run 46145048740：三平台 test + supply-chain + 3 release 腿 + release-checksums 全绿；GitHub Release 含 3 musl 归档与 3 行 SHA256SUMS。
- crates.io `rvifm 1.6.0` 已发布（API `max_version=1.6.0`），实现双渠道交付闭环。
- 自审追加：首次 tag run 46140235498 因 fuzz 25m 超时 + harness 在 tag 误注入 CI 结论而取消；已放宽 fuzz 到 45m、harness 仅 main 运行，重打 tag 后 46145048740 全绿；Release 归档由 `--clobber` 重传，版本不变。
- 发布前自审修复：deny 许可证精确豁免、harness 入 CI + 阶段上界规则、排序补齐、传输队列 spawn/暂停边角、CI 性能阈值抖动。

## 评估摘要（2026-11-29，用户拍板：全删 :diff + 目录 git 轻量聚合）

- 用户判断内建 `:diff` 与 lazygit/ziggity 同质且更弱，决定方案 A 全删以瘦身；专业 git 操作继续由 `gi`/`:gi` 外部工具承载（符合不做插件边界）。
- diff 专属足迹约 1000+ 行 + `similar` 依赖；git 状态列与其它 git 命令基础设施保留。
- 新增目录聚合标识需求：复用 `parse_status` 已有的首段聚合数据，不做递归 git 查询。
- 结论投递：SPEC M109/M110、TASKS/PLAN/ACCEPTANCE/STATE/NOTES；本轮仅登记，等待确认执行。

## 状态栏审计（2026-12-01，CONTRACT-2，对照 STATUSLINE-CONTRACT §2/§3）

审计范围：`src/app/render.rs` 状态栏渲染（约 L3100–L3450）与 `src/state.rs` 的 `InputMode` 分派。只读审计，未改代码。

| 契约要求 | 当前实现 | 状态 | 代码位置 |
|---|---|---|---|
| ① 焦点图标 ◀/▶（badge 前缀） | 无焦点图标；badge 只有模式名文本 | ❌ 缺失 | render.rs:3201/3206/3431 |
| ② 模式名英文大写、与 §3 映射一致 | 仅 ` NORMAL `；无 `VISUAL`/`FRECENCY NORMAL`/`FRECENCY SEARCH`/`VIEW`/`FRECENCY VIEW`/`COMMAND` 系列；预览焦点统一显示 `-- 预览--`，未区分 ：view 与 frecency 查看 | ❌ 不一致 | render.rs:3189-3208（Normal 分支）；frecency 复用同一 NORMAL badge |
| ③ 无 `-- 预览--` / `-- Normal --` 旧文案残留 | 存在 3 处：`-- 预览--`（preview_focus badge）、`-- Normal --`（命令 S2）、`-- Visual --`（命令 S3）；命令 S1 仅 `:` 前缀提示、无模式 badge | ❌ 残留 | render.rs:3201、3140±、3143±（Command S2/S3 分支文本） |
| ④ 背景色统一主题 token（与目录列表 Normal 一致） | 硬编码 `Color::LightCyan` + `Color::Black` 前景，共 3 处；未走主题 token，Light 主题下不一致 | ❌ 不一致 | render.rs:3201、3206、3431 |
| ⑤ 焦点切换时模式名正确更新 | badge 随 `tab.preview_focus`/输入模式重渲染，逻辑上联动；但因无焦点图标且未区分 :view/frecency，切换后显示内容不满足映射表 | ⚠️ 部分 | render.rs:3189-3208（按 mode/preview_focus 分派） |

**附加发现**：
- 命令模式 S1（Search 输入中）左段是 `:` + 输入 + 按键提示，无 badge 背景（M123 设计），需按契约补 `COMMAND` badge 或在 STATUSLINE §3 明示豁免——建议 CONTRACT-3 一并实现。
- 目录列表 Visual 状态：左段仍 ` NORMAL `，VISUAL 信息在中段 `VISUAL (n selected)` 文本（render.rs:3250-3252）；契约要求左段 badge 为 `VISUAL`，中段计数可保留。
- 状态栏自定义文本 `state.statusline_text`（render.rs:3209）优先级高于 badge，不受本契约约束，保留。

**整改建议**（供 CONTRACT-3）：新增主题 token（如 `statusline_badge_bg`，回退 LightCyan）→ 统一 badge 构造函数（焦点图标 + 模式名）→ 按 InputMode + tab 状态查 §3 映射产出模式名 → 移除 3 处旧文案分支。

**CONTRACT-3 整改结果**（2026-12-01）：①–⑤ 全部落地。badge 背景走主题 `statusline_badge` 命名样式（缺失回退 LightCyan 黑字，Light 主题可配）；模式名映射固化为纯函数 `statusline_mode_name`（frecency 三态 / VIEW / VISUAL / NORMAL），焦点图标 `statusline_focus_icon` 按查看器实际覆盖侧推导；命令模式补 `COMMAND` / `COMMAND NORMAL` / `COMMAND VISUAL` badge（S1 保留 `:` 输入与按键提示）；`-- 预览--` / `-- Normal --` / `-- Visual --` 三处旧文案移除；命令补全框 Normal 态填充与 badge 同源。回归：`contract3_mode_name_matches_statusline_mapping` + `contract3_statusline_badge_rendered_no_legacy_text`（TestBackend）。VIEW-CONTRACT §3.1 同步（S1 badge 语义）。

## 命令模式审计（2026-12-01，CONTRACT-4，对照 COMMAND-CONTRACT）

审计范围：`src/app/mod.rs` 命令补全按键处理器（约 L1611–L2100）、`src/app/exec.rs`（`build_command_list_comp`/`substitute_vars`/`copy_to_clipboard`）、`src/app/render.rs` 状态栏 Command 分支（L3191）、`src/app/keys.rs` 拖选分层（L2807/L2897）。用户指令「检查并修复，排队后顺序执行」，本节为审计 + 修复规格。

**已符合契约**（抽查通过，不改）：§3.1 全部状态转换（`:` 建 comp 进 S1、Esc 两级、`/` 回 S1、v 进出 S3、Ctrl-C 直接取消、Enter 填充/Ctrl-Enter 执行）；§3.2 实时过滤默认首项、↑↓/Ctrl-J/K/Tab/BackTab 导航、无匹配提示原文；§3.3 j/k/g/G、t、J/K、dd/d 两键+仅外部、yy（OSC52+平台回退）、内部命令拒绝文案原文；§4 S2 补全框只显示 filter；§5 内外边界；§6 `%f/%F/%d/%D` + `%"x` 强制引号 + 焦点栏 cwd；§7 S1/S3 提示文案；§8 键位隔离（独立处理器不共享目录删除路径）；§8.1 拖选语义复制（补全区返回 None + `mouse_drag_text` 复制输入行）。

**差异清单与修复规格**：

| # | 契约条款 | 现状 | 修复 |
|---|---|---|---|
| C4-1 | §3.3 「`j/k/gg/G`、数字前缀」导航 | 无数字前缀（Nj/Nk/Ngg 不可用） | `CmdComp` 增 `count: usize` 字段（`#[derive(Default)]` 兼容既有构造点）；S2 Normal 态数字键累计计数，`j/k` 乘以计数、`g`（gg）按 `count-1` 绝对定位；非数字键或导航后清零；`0` 单独按下不开计数（避免与候选冲突时歧义，纯计数语义） |
| C4-2 | §3.4 「t 标记当前项或选区内条目」 | S3 下 t 仅切换光标当前项 | 有 visual 选区（anchor 存在）时：选区范围已全部在 tags → 整段移除，否则整段插入（翻转，与文件列表 M89-1 同语义）；无选区维持现状；停留 S3 |
| C4-3 | §3.4 「d 删除…；清空选区回 S2」 | 经 `ConfirmExternalDelete` 确认层后 `mode = InputMode::Normal` 直接退出命令模式 | 确认层 y/Enter 与取消分支均改为：重建 `InputMode::Command`（保留 filter 输入行、`build_command_list_comp` 重建候选、`normal=true`）回到 S2；删除执行与 `last_removed_external` 撤销链路不变 |
| C4-4 | §3.3 矩阵缺 `u` 行 | 实现已支持 S2 `u` 恢复最近删除的外部命令记录 | 文档同步：§3.3 增「`u` | 恢复最近删除的外部命令记录（仅外部）」 |
| C4-5 | §2 已声明「本文不写状态栏文案」，但 §3.1 S0 行残留 `-- 命令 --`、§4 残留 `-- Normal --`/`-- Visual --`、§7 S2/S3 行残留旧文案 | CONTRACT-3 已废弃三处旧文案（现 COMMAND/COMMAND NORMAL/COMMAND VISUAL badge，唯一事实来源 STATUSLINE-CONTRACT §3）；§7 S2 实际提示为「Esc 填充当前输入内容 · Ctrl-C 取消」 | 文档同步：§3.1 S0 行去掉状态栏文案；§4 第二条改为引用 STATUSLINE-CONTRACT §3；§7 S2/S3 行改为 badge 名 + 实际提示文案 |

验证：`cargo fmt` → `cargo clippy --all-targets -- -D warnings` → `cargo build` → `cargo test` → `--version`；新增回归测试（数字前缀导航、S3 t 选区标记、确认删除后回 S2）置于 `src/app/tests.rs`。CONTRACT-5（VIEW-CONTRACT）按同一流程排队在后。

**CONTRACT-4 整改结果**（2026-12-01）：①–⑤ 全部落地。`CmdComp` 新增 `count: usize` 字段（normal 态数字前缀计数），抽出 `accumulate_digit` / `navigate(down)` / `goto(go_bottom)` / `toggle_tags` 四个 helper 方法，match 块简化为单行调用。`InputMode::ConfirmExternalDelete` 增 `input_snapshot` / `was_normal` 字段，确认层 y/Enter 与 cancel 分支均重建 `InputMode::Command`（filter 保留、`comp.normal` 恢复原状态）——删除后不再把用户扔回目录浏览。COMMAND-CONTRACT 文档：§3.1 S0 行改 badge 引用；§3.3 增 `u` 行、`t` 改"无选区时标记当前项；S3 有 visual 时整段翻转"、`d` 补"确认后回 S2"；§3.4 `t` 改翻转语义；§4/§7 旧 `-- 命令 --` / `-- Normal --` / `-- Visual --` 全改为引用 STATUSLINE-CONTRACT §3。回归 4 个（helper 单元测试 + 边界覆盖）：`contract4_digit_accumulate` / `contract4_navigate_jump_by_count` / `contract4_goto_absolute_position` / `contract4_toggle_tags_visual_range`。773 单测 + 14 集成通过；fmt、clippy -D warnings、build、`--version` 全绿；**不触发版本 bump/tag/GitHub Release**。

## 预览区审计（2026-12-01，CONTRACT-5，对照 VIEW-CONTRACT）

审计范围：`src/app/preview_nav.rs`（两入口共享的键位组件）、`src/app/keys.rs`（preview_focus 路由 + `[`/`]` 翻页）、`src/app/mod.rs`（ViewerSearch InputMode）、`src/app/render.rs`（预览渲染）。用户指令「检查并修复」，本节为审计 + 修复规格。

**已符合契约**（抽查通过，不改）：§3.1 全部状态转换（w/`:view`→S1、w/Esc→S0、Tab↔S1/S2、`/`→S3）；§3.2 S1 态 j/k/gg/G 跟随光标→预览重渲染；§3.3 j/k/gg/G/N+j/k 滚动、n/N 匹配循环、yy/v/V/y、`/`、z M 最大化、w/Esc 关闭、Tab 回列表、Ctrl-d/u 翻半屏；`[`/`]` 翻页（keys.rs 拦截在 preview_nav 之前走 `viewer_prev/next_page`）；§3.5 拖选叠加 + 边框裁剪（M126 实现已过 CONTRACT-3）；§5 N/M 目录 vs 预览 vs 搜索语义。

**差异清单与修复规格**：

| # | 契约条款 | 现状 | 修复 |
|---|---|---|---|
| V5-1 | §3.3 `zz` 视口居中（光标不动，scroll 调视口中央） | preview_nav 只处理 zM 最大化；`z_pending` 遇到第二 z 会被 `_` 分支清掉，什么也不做 | 在 preview_nav match 块加 `KeyCode::Char('z') if *self.z_pending` 分支（**必须在裸 z 之前**，Rust match 按顺序），scroll = saturating_sub(half).min(max_scroll)；消费 z_pending |
| V5-2 | §3.4 字符输入 → 实时过滤并高亮匹配 | ViewerSearch InputMode 只有 Enter 提交（`viewer_search_commit`），无逐字实时 | 轻量方案：在 command_input 处理字符追加后，立即调 `viewer_search_live` 重算 query + match_index + 重渲染高亮（代价：大文件时每敲一个字 O(行数) 重算 + 可能引发渲染抖动）。**重决策**：当前 commit 方案与实时过滤差异较大，先做 V5-1 确定性修复，V5-2/V5-3 列入待决策（需用户拍板） |
| V5-3 | §3.4 `n/N` 在 S3 搜索输入态跳匹配 | ViewerSearch InputMode 不识别 n/N，command_input 把它们当普通字符追加 | 同上：待决策 |

验证（V5-1 实现）：`cargo fmt` → `cargo clippy --all-targets -- -D warnings` → `cargo build` → `cargo test` → `--version`；新增回归测试 `contract5_zz_viewport_center`（preview_nav 自带 tests 模块内，覆盖正常居中、上钳制、行数未知不动）。V5-2/V5-3 记录为 deferred，不阻塞 CONTRACT-5 批次关闭。


## 契约落地全面审计（2026-12-02）

**范围**：`VIEW-CONTRACT` / `COMMAND-CONTRACT` / `SEARCH-CONTRACT` / `STATUSLINE-CONTRACT` 四份契约（`CONTRACT-TEMPLATE` 为模板，无行为规则）；对照 `src/` 实现、`ACCEPTANCE` / `SPEC` / `TASKS` / `NOTES` / `GUIDE` / `AGENTS` / `STATE` / `PLAN`，并复核 `scripts/harness_check.py` 十三条规则。

**重要前提**：`harness_check` 只校验文档间一致性（版本、批次勾选、测试计数、发布事实、向导映射等），**不校验契约条款是否被代码落实，也不校验 ACCEPTANCE 未勾项**。因此“十三条全绿”不能作为契约落地的证据。

### 逐份结论

| 契约 | 落地结论 | 依据 |
|---|---|---|
| STATUSLINE-CONTRACT | 已落地 | STATUSLINE-3SEG 后所有可达模式走共享三段式构造；FIND/GREP/FRECENCY badge 在覆盖层最终帧生效；`statusline_badge` token 回退链完整；CONTRACT-A3/A4 已复验勾选。全屏弹窗按 SPEC SIMPLIFIED 的独立覆盖层约定处理。 |
| COMMAND-CONTRACT | 基本落地 | CONTRACT-4 与 CMD-EXT 各节验收全勾；LIST-CURSOR-1 的 §3.6 已由共享 `post_delete_cursor`/`post_paste_cursor` 落地；未发现新增差距。 |
| VIEW-CONTRACT | 部分落地 | §3.4 的“字符输入实时过滤并高亮匹配”与“`n/N` 在搜索输入态跳匹配”（V5-2/V5-3）仍 deferred；其余 §3.1/§3.2/§3.3/§3.5/§4/§5/§6/§7 抽查通过。 |
| SEARCH-CONTRACT | 部分落地 | §3.5 S2'/S3' 查看区按键矩阵未落地（仅 Tab/Esc/w/Ctrl-C 可用）；§4 `:grep` 结果“定位到命中行并高亮”未落地。其余 S1/S2/S3 交互抽查通过。 |

### 具体差距（含证据）

1. **SEARCH-CONTRACT §3.5 与实现冲突（高）**：契约列出查看区 `j/k/gg/G`、数字前缀、`/`、`n/N`、`yy`/`v`+`y`、`z M`、`zz` 全部复用 VIEW §3.3/§3.4；但 `src/app/keys.rs:642-644` 明确写着“查看区按键暂为 no-op，TODO(SEARCH-3-full)”，实际只处理 `Tab`/`Esc`/`w`/`Ctrl-C`。`TASKS.md` SEARCH-3 自述“查看区按键暂为 no-op”，`GUIDE.md:136/138` 却写“查看区可滚动/搜索”，`ACCEPTANCE.md` SEARCH-3 也未覆盖查看区按键。同一事实出现三种口径。
2. **SEARCH-CONTRACT §4 与验收/GUIDE 冲突（高）**：契约称 `:grep` 结果“文本预览并定位到命中行；命中行高亮”；`render_live_find` 调用 `render_view_path(..., None)` 未传行号，`ACCEPTANCE.md:412` 该项仍未勾选并注明“SIMPLIFIED，留后续”，`GUIDE.md:146` 也写“查看区暂不自动定位到命中行”。契约是唯一声称已实现的文档。
3. **VIEW-CONTRACT §3.4 与 TASKS 冲突（中）**：契约把 V5-2/V5-3 写成规范行为；`TASKS.md:1313` CONTRACT-5 勾选说明明确“V5-2/V5-3 实时过滤 deferred”，本文件前文 V5 差异表亦已记录为待决策。契约未标注例外，读者会误以为已实现。
4. **STATUSLINE-CONTRACT §3 措辞陈旧（低）**：`TUTOR` / `ARCHIVE` 仍标“（未来）”，而 tutor 与归档创建均已存在；两者作为全屏覆盖层不渲染状态栏，按 SPEC STATUSLINE-3SEG/OVERLAY-OPAQUE 的独立约定处理，但映射表未说明该豁免。

### 跨文档一致性问题

- `ACCEPTANCE.md` 章节编号乱序：`## 127. CONTRACT` 出现在 `## 130` 之后，`## 137. STATUSLINE-3SEG` 出现在 `## 136` 之前。
- `ACCEPTANCE.md` 的 `## 132. RANK-DOC（待确认）` 与 `TASKS.md` 全勾、`STATE.md` “5/5 完成”冲突。
- `ACCEPTANCE.md` 仍有 **114 项未勾选**，集中在 M15（40）、M16（17）、M28（10）、M30（10）等历史批次，而对应 TASKS 批次已全勾；多为人工验收未闭合，`harness_check` 不检查这一维度。
- `harness_check` 规则未覆盖“契约矩阵行 ↔ 验收条目”的映射完整性，也未覆盖 ACCEPTANCE 未勾与 TASKS 勾选的一致性。

### 整改建议（按优先级）

1. 先统一口径：若暂不实现，给 SEARCH §3.5/§4、VIEW §3.4 加“SIMPLIFIED/deferred”标注并在 ACCEPTANCE 明确未勾原因；若决定实现，则补 `preview_nav` 路由与 grep 命中行定位，再同步三份文档。
2. 修正 ACCEPTANCE 章节编号与 RANK-DOC 标题，对 114 项历史未勾项统一处理（勾选或标 deferred）。
3. 增强 `harness_check`：新增规则校验 ACCEPTANCE 未勾项与 TASKS 勾选状态的关系，以及契约矩阵关键行在 ACCEPTANCE 中有对应条目。
4. STATUSLINE §3 的“（未来）”改为“全屏覆盖层不渲染状态栏（见 SPEC STATUSLINE-3SEG SIMPLIFIED）”。

**结论**：契约体系本身结构清晰、职责边界文档化完整，且 STATUSLINE/COMMAND 已基本落地；但 SEARCH 与 VIEW 存在契约超前于实现的条款，harness 自动化无法发现这类漂移，属于“文档一致但行为未兑现”的盲区。

### 2026-12-02 — 契约落地审计整改执行结果（CONTRACT-ALIGN 4/4）

1. **口径统一（已完成）**：SEARCH-CONTRACT §3.5/§4 与 VIEW-CONTRACT §3.4 加“落地状态”引用块，明确哪些按键/行为为 deferred；ACCEPTANCE 对应补未勾原因；TASKS 新增 `CONTRACT-DEFERRED` 三条 `[deferred]`；NOTES 记录“契约保留目标行为但显式标注未落地”的决策。
2. **验收文档整理（已完成）**：ACCEPTANCE 章节按 127–139 顺序重排（消除重复 127 与乱序），RANK-DOC 去“待确认”；106 项历史未勾项统一标「人工验收 deferred」，并在文件头说明两类未勾项含义。
3. **自动化补强（已完成）**：`scripts/harness_check.py` 增 R14（未勾项必须带 deferred/人工验收标记）与 R15（契约简化项必须在 ACCEPTANCE 有对应条目），输出改为十五条；已做负向验证（去掉标记/token 后规则如期报错）。
4. **措辞修正（已完成）**：STATUSLINE-CONTRACT §3 的 `TUTOR`/`ARCHIVE` 由“（未来）”改为全屏覆盖层豁免说明，与 SPEC STATUSLINE-3SEG SIMPLIFIED、OVERLAY-OPAQUE 一致。

**保留的已知缺口**（未改实现，已登记 deferred）：SEARCH §3.5 查看区按键路由、SEARCH §4 grep 命中行定位、VIEW §3.4 V5-2/V5-3。若后续决定实现，按契约目标行为补齐后同步撤销对应 deferred 标注并勾选验收项。

### 2026-12-02 — SEARCH 查看区与 grep 命中行落地（用户指令「其它真正执行」）

- **SEARCH-VIEWER-KEYS 已实现**：`LiveFindState` 增加 `preview: ViewerState` / `preview_lines` / `viewer_search`；`live_find_key` 在 `focus_viewer` 下复用 `preview_nav`（j/k/gg/G/数字前缀/Ctrl-d/u/n/N/yy/v+y/z M/zz），`/` 进入查看区搜索输入态（字符实时过滤高亮、n/N 跳匹配、Enter 提交、Esc 取消）；S2 列表导航与进入查看区时调用 `sync_preview_to_selection` 对齐状态。
- **GREP-HITLINE 已实现**：`:grep` 选中条目在 `sync_preview_to_selection` 中按 `ResultItem.line` 滚到命中行，并以 grep pattern 作为 `query` 高亮；`render_live_find` 将 `lf.preview` 传给 `render_view_path`。
- **SEARCH-CONTRACT §5 N/M 已补齐**：LiveFind 状态栏右段改为 S1/S2 结果索引、S2' 滚动行/总行。
- **回归测试**：`search_viewer_keys_grep_hitline_scroll`、`search_viewer_slash_search_live_filter_and_jump`；803 单测 + 14 集成通过。
- **仍保留 deferred**：仅 V5-2/V5-3（`:view` 预览搜索输入态实时过滤与 n/N）仍需用户拍板。

### 2026-12-02 — V5-2/V5-3 落地（用户拍板）

- **V5-2**：`viewer_search_input_key` 在字符/退格后即时同步 `viewer.query` 并重算首个匹配，预览高亮随输入更新。
- **V5-3**：已有查询时 `n`/`N` 跳上/下一匹配且不进入输入缓冲；无查询时仍作普通字符输入。
- **回归**：`v52_v53_viewer_search_input_live_filter_and_jump`；804 单测 + 14 集成通过。VIEW §3.4 deferred 标注撤销，ACCEPTANCE V5-2/V5-3 勾选。
- **已知取舍**：输入态 n/N 为保留键，查询中后续 n/N 不可键入，与 SEARCH S3' 一致。

### 2026-12-04 — README 对外表述评估（已投递 DOC-README）

- 六条评估：五条采纳（状态段两行、开发路线删表留链、删孤儿行、对比表加调研声明、三种搜索入口分开写）；第六条（功能覆盖对标表入 README）不直接采纳。
- 理由：自评表的竞品版本与 82% 百分比无法从现有文档核实，README 容错率低；改为 `docs/COMPARISON.md` + README 概括链接，删百分比、主动不做用 `—`、不列竞品自评列。
- 蒸馏投递：REQ/CUT 见 SPEC DOC-README 节；SEQ 见 TASKS / PLAN；HOW 见 ACCEPTANCE §143；WHY 见 NOTES 同日条目。

### 2026-12-04 — FIX-CLIPPY 门禁阻断与闭环（已投递）

- DOC-README 的 cargo 门禁被 HEAD 既有 clippy lint 阻断（rustc 1.100 新 lint），单独登记 FIX-CLIPPY 并修复 4 处；全部门禁复绿后与 DOC-README 一并提交。

### 2026-12-04 — 代码审查模板化评估（已投递 REVIEW-TPL）

- 结论：采纳——review prompt 骨架通用，模板化后只需替换 commit hash 与相关契约两处；不依赖具体功能。
- 组织：模板放 `docs/templates/REVIEW-TASK.md`，`AGENTS.md` 只加触发规则；skill 薄封装暂不做（条件不具备且不必要）。
- 投递：REQ 见 SPEC REVIEW-TPL；SEQ 见 TASKS / PLAN；HOW 见 ACCEPTANCE §146；WHY / CUT 见 NOTES 同日条目。

### 2026-12-04 — 93004a6 review 整改闭环（已投递 FIX-11）

- 报告的 2 条建议 + 1 条可选已执行：契约补「不返回上级 + 适用布局」、`covered(pane)` 闭包统一四处判定、拖选测试补所见文本断言；无必修项，行为语义未变。
- AGENTS §11 触发规则引用的契约清单位置不严谨，已由 FIX-12 小修：改指向 `docs/*-CONTRACT.md`。

### 2026-12-04 — 72a5712 review 全项整改闭环（已投递 FIX-14）

- 1 必修（ACCEPTANCE 章节重号）+ 2 建议（FIX 号注释、迁移说明）+ 2 可选（vim 断言、cursor 定位）全部执行；harness R14 补章节号唯一检查并做负向自检。
- FIX-13 运行时行为未变；不触发版本发布。

### 2026-12-04 — 7be2d15 review 全项整改闭环（已投递 FIX-16）

- 2 必修（过期 md 结果改目标、已就绪目标重复投递 Viewer 载荷）+ 2 建议（滚动归零、测试 FIX 号）+ 2 可选（PDF 视觉就绪、ready 实参失配）全部执行。
- 补两项负向测试并完成「撤掉修复即失败」自检；FIX-15 的 Esc 语义与契约未变，不触发发布。
