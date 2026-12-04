# STATE — 当前状态

> 本文件是中断恢复的锚点：只回答“现在跑到哪、下一步是什么”。需求定义见 [SPEC.md](SPEC.md)，任务清单见 [TASKS.md](TASKS.md)，决策理由见 [NOTES.md](NOTES.md)，评估结论见 [REVIEW.md](REVIEW.md)。详细历史以 git log 为准，本文件不重复流水账。

- **更新时间**：2026-12-04
- **当前阶段**：**M0–M126（已完成；FIX/REL-4 + FIX-7/8/9 + REL-7 全部实现关闭）；v1.6.0 GitHub Release + crates.io 1.6.0 已发布**（2026-11-28；人工项 deferred）。AUDIT-SELF 批次（2026-12-03）**3/3 完成，未发版**。SORT 批次（2026-12-03 用户指令，优先）**4/4 完成，未发版**。I18N 批次**5 项全状态落定**（I18N-1/2/3 已完成，I18N-4/5 deferred；英文 README/GUIDE 基线注释齐备）。AUDIT-EXTRACT 批次（2026-12-03 蒸馏）**8/8 完成**（CI-FLAKY、QUEUE-WORKER、DOC-METRICS-EXT、GI-MIGRATE、SORT-PREFETCH、BENCH-PR、THUMB-GRID、FTP-WEBDAV）。DOC-README 批次（2026-12-04 蒸馏）**6/6 完成，未发版**。FIX-CLIPPY 批次（2026-12-04）**1/1 完成，未发版**。
- **当前任务**：无未勾任务；FIX-11～FIX-16 均已关闭。
- **阶段状态**：M0–M38-3 + AUDIT + MISC 全部完成（checkpoint 2bff891；单测数见各批次关闭记录，当前值以 `src/` 内 `#[test]` 计数为准）；M11-6 清单第 1 项 foot 已过；**0.9.0/0.10.0 经用户决策跳过不再发布**（版本序列 0.8.0 → 0.11.0 → 0.11.1）
- **基线**：不固化 commit hash，以执行时的 `HEAD` 为准；提交文档后 HEAD 变化属正常，无需回改本文档

## 进行中 / 暂停 / 延期

- M11-6：真实终端图片显示——2026-12-03 用户在 Alacritty 预览图片呈「模糊/字符画」观感，实为 halfblocks 兜底（非 Kitty 原生协议路径）；非缺陷，属协议探测回退链。2–6 清单其余项仍按环境逐项人工补验。
- M31-5：pdf-visual 护栏量化实测——**本机（rustc 1.100 ≥ 1.97）已可执行**（升级前受 1.95 阻塞），仍 deferred 待运行；foot 定性数据已记 NOTES。
- M28-1 Windows junction 回退人工验证；M31-2 装 7z 环境 cab/lzh 提示区分（人工，随 M11-6 模式保留）。
- PROC-1：预算门控与断点落地协议已生效（用户 2026-11-19 确认），为「自动续轮」第 3 条停止条件。
- REL-3b：**已完成**——用户鉴权后回填 v1.0.0/v1.1.0 的 `SHA256SUMS.txt`（各 4 行，API 核实）。
- FIX-9-M1：真实 Linux IBus/Fcitx/Fcitx5 桌面会话人工验收——2026-12-03 用户反馈「其他窗口/GUI 输入中文后返回 rvifm 自动切回英文」，与 force_ascii/periodic probe 行为一致，视为符合预期。
- FIX-9-CI：Windows/macOS 条件编译验收 deferred；本机未安装这两个平台 target，交由对应 CI runner。
- TUTOR-BADGE-M1：真实终端徽章呼吸/扫光与弹窗遮挡视觉确认 **已解决**（2026-12-03 用户人工测试通过）。
- REVIEW-TPL（2026-12-04）：review 模板化结论已蒸馏投递并**执行关闭（3/3）**——新建 `docs/templates/REVIEW-TASK.md`、AGENTS §11 加触发规则；不做 skill 封装。
- RANK-DOC（2026-12-02，修仙境界文档汇总；6/6 完成，未发版；RANK-DOC-6 升级符号已由 TUTOR-BADGE-2 P4 落地并于 2026-12-03 用户确认）：README 修仙广告段原文照登 + GUIDE §2.5 境界章（阈值按 `TUTOR_RANKS`/`tutor_rank` 实际值：0/1/5+core_nav/15/30/45/60/75/90/100+错/100+零错，真仙哨兵 101）+ 颜色表同步 TUTOR-BADGE token + 符号列说明 + 信息行升级符号（仅信息行、徽章条不渲染、<40 列省略）。1 新增回归测试；781 单测 + 14 集成通过；fmt/clippy -D warnings/build/`--version`/harness_check 全绿；**不触发版本 bump/tag/GitHub Release**。

## 下一步

1. 无未勾任务；`README.en.md` 基线 `@ 335bb54` 落后于当前 HEAD，按 I18N 规则只输出提醒、不自动翻译（需用户手动发起翻译批次）。
2. CMD-EXT-1 真实桌面输入法往返（fcitx5/ibus/Win32 IME）因终端 TUI 环境依赖 deferred，可人工补验。
3. M11-6 真实终端大图、TUTOR-BADGE-M1 等人工项仍 deferred。


## 批次关闭记录

- FIX-16（2026-12-04，残余预览闪烁修复；1/1 完成，未发版）：review 7be2d15 全项（2 必修 + 2 建议 + 2 可选）。`commit_viewer_target` 加当前目标守卫、滚动只按新行数钳制；`refresh_viewer_async` 恢复 follow=None 早退（已缓存特例/图片不再重复投递 Viewer 载荷）、ready 按参数比对；PDF 视觉页缓存命中算就绪；`fix14_*` 测试改名 `fix15_*`；新增两项 fix16 负向测试并验证撤掉修复即失败。848 单测 + 14 集成 + fmt / clippy all-targets -D warnings / build / `--version` / harness 十六条全绿；不触发版本 bump/tag/GitHub Release。
- FIX-15（2026-12-04，预览反复加载回归 + S1 Esc 关闭预览；2/2 完成，未发版）：用户实测——`w` 打开预览后快速 j/k/↑/↓ 或鼠标点击条目，对侧预览区反复加载（md 几乎每次重现；NOTES 2026-12-03「待终端复现」项闭环）。根因：`viewer.path` 只由文本 Viewer 载荷 drain 更新，md/Office/归档/图片冻结在 `w` 激活文件——`refresh_viewer_follow` 对任何其它目标都设 pending，缓存命中也闪「加载中」占位。修复：① `refresh_viewer_follow` 增 `ready` 谓词（md/special/image 缓存命中跳过 pending/占位）；② `commit_viewer_target` 在 md/special drain 到达后同步 viewer.path/行数；③ `target_preview_ready` 落 state.rs，`refresh_viewer_async` 增 md 宽度参数；④ S1 `Esc` 关闭预览（与 `w` 同义）。回归 `fix15_cached_md_revisit_skips_loading_pending`（去掉谓词即失败）、`fix15_esc_closes_preview_in_s1`；VIEW-CONTRACT §3.1/§3.2/§7、GUIDE、ACCEPTANCE §153、TASKS FIX-15 节同步。846 单测 + 14 集成 + fmt / clippy all-targets -D warnings / build / `--version` / harness 十六条全绿；不触发版本 bump/tag/GitHub Release。
- FIX-14（2026-12-04，review 72a5712 全项整改；1/1 完成，未发版）：ACCEPTANCE 章节号去重——FIX-13 146→149、既有重号 M35→151 / M114→152，同步 TASKS 引用；两处误写 FIX-11 的注释改正；NOTES/GUIDE/CHANGELOG 补 `application/json` 旧 mime 规则迁移说明（改 name glob）；`m94_json` 断言收紧为 `starts_with("vim ")`，`fix13_*` 按文件名定位 cursor；`harness_check` R14 增 ACCEPTANCE 章节号唯一检查（R14-ACC-NUM，负向自检通过）。844 单测 + 14 集成 + fmt / clippy all-targets -D warnings / build / `--version` / harness 十六条全绿；不触发版本 bump/tag/GitHub Release。
- FIX-13（2026-12-04，JSON 家族默认 vim 打开回归；1/1 完成，未发版）：用户实测——.json 不被识别为文本，l/Enter 未用默认 vim 打开。根因：`mime_of` 把 json 归为 `application/json`，默认 `text/*` opener 规则不命中，落系统 opener（桌面默认应用）——`is_text_like` 与 opener 归类不一致；旧回归测试 `m94_json` 用**空规则表**断言 `SystemDefault`，未覆盖真实默认配置，修复形同虚设。修复：`mime_of` json/jsonc/json5 改归 `text/plain`（与 `is_text_like` 同源，name glob `*.json` 规则不受影响）；重写 `m94_json` 用 `Config::default()` 规则表断言 vim 动作；新增 `fix13_json_opens_with_default_vim_via_text_rule`（`open_selected` + `pending_external` 端到端，两个测试去掉修复均失败）。844 单测 + 14 集成 + fmt / clippy all-targets -D warnings / build / `--version` / harness 十六条全绿；不触发版本 bump/tag/GitHub Release。
- FIX-12（2026-12-04，AGENTS §11 契约清单位置措辞小修；1/1 完成，未发版）：§11 触发规则原写「README 文档导航中的契约清单」但该表无契约条目，改为指向 `docs/*-CONTRACT.md`（VIEW / COMMAND / STATUSLINE / SEARCH，见 §1 必读顺序）；review 流程语义与模板本体不变。harness 十六条全绿；不触发版本 bump/tag/GitHub Release。
- FIX-11（2026-12-04，review 93004a6 的 2 条建议 + 1 条可选；1/1 完成，未发版）：VIEW-CONTRACT §3.6 单击行补「不触发 `..` 行返回上级」及 Single / PreviewRight 适用；`handle_mouse` 抽 `covered(pane)` 局部闭包统一四处覆盖判定（只捕获 layout/viewing/focus 三个 Copy 值）；查看器拖选回归测试补 `extract_text` 所见文本断言（含预览词，非 `msg.is_none()` 弱断言）。843 单测 + 14 集成 + fmt / clippy all-targets -D warnings / build / `--version` / harness 十六条全绿；不触发版本 bump/tag/GitHub Release。
- REVIEW-TPL（2026-12-04，代码审查任务模板与触发规则；3/3 完成，未发版）：新建 `docs/templates/REVIEW-TASK.md`（占位符仅 `{{COMMIT_HASH}}` / `{{RELATED_CONTRACTS}}`；只读边界 + 上下文 + 审查范围 + A–F 维度 + 必修/建议/可选分级 + 完成度存疑独立节 + 只能改三处排序 + PR/分支与文档变更两个变体）；AGENTS §11 加触发规则（review agent 只读出报告，必修项经用户确认后蒸馏为 TASKS 走 harness）；模板不硬编码进 skill，本批次不做 skill 封装。harness 十六条全绿；不触发版本 bump/tag/GitHub Release。
- FIX-CLIPPY（2026-12-04，rustc 1.100 新 lint 使 HEAD 既有代码不再过门禁；1/1 完成，未发版）：`jobs.rs` if-let-else 改 `?`；`ftp.rs` thread_local 用 `const { ... }`；`webdav.rs` 测试 HTTP 响应改字节字面量 `.to_vec()`、删测试 State 未读 `port` 字段（WebDavParams 仍用真实端口）。`cargo test` 首跑遇 rustc 1.100.1 增量缓存 ICE，清 `target/debug/incremental` 后 841 单测 + 14 集成全绿；fmt / clippy all-targets -D warnings / build / `--version` / harness 十六条全绿；不触发版本 bump/tag/GitHub Release。
- FIX-10（2026-12-04，查看器覆盖 pane 点击改焦点回归；1/1 完成，未发版）：空白区点击修复（0066ee8）在 `hit_*_index` 返回 None 的场景（查看器覆盖 pane）也执行了 `focus = 该 pane`，导致 `:view` 对侧预览 pane 点击预览文本即切焦点，M126 拖选失效、复制退化为路径。修复：`handle_mouse` 空白区与 `..` 行四分支加 `pane_covered_by_viewer` 守卫（keys.rs），守卫内不改焦点/不移光标/不导航。新增双回归测试（`mouse_blank_area_click_focuses_pane_without_opening` 防护空白区修复、`mouse_click_on_viewer_pane_keeps_focus_and_text_drag_works` 去掉守卫即失败）；VIEW-CONTRACT §3.6 补单击行、ACCEPTANCE §145、TASKS FIX-10 节。843 单测 + 14 集成 + fmt / clippy all-targets -D warnings / build / `--version` / harness 十六条全绿；不触发版本 bump/tag/GitHub Release。
- DOC-README（2026-12-04，README 对外表述收敛与功能覆盖自评外置；6/6 完成，未发版）：顶部状态段压缩为两行（当前版本 + 定位 + TASKS/STATE 链接），开发路线里程碑表与末尾孤儿行删除、改留 PLAN/TASKS 链接，错乱残留的提权平台边界说明一并移除；「与 vifm 的对比」表上方加大模型调研生成 / 未实时跟踪竞品版本声明；核心特性补 `o` / `O` / `:grep` 三种搜索入口与「结果可继续操作」；「与同类工具的定位」改为概括 + `docs/COMPARISON.md` 链接。新建 `docs/COMPARISON.md`：22 类目 = 18 原生 / 2 部分外部 / 2 主动不做，逐项带 SPEC/TASKS 依据，删 82% 百分比与竞品自评列，主动不做用 `—`。harness 十六条全绿；不触发版本 bump/tag/GitHub Release。
- AUDIT-EXTRACT（2026-12-03，审计报告剩余任务逐项执行；8/8 完成，未发版）：CI-FLAKY（ci.yml retry 自动重跑 + macOS CJK 画布根因闭环）、QUEUE-WORKER（远端粘贴入队静默 bug 修复，同步路径明确）、DOC-METRICS-EXT（R16 增 R16-STATE-COUNT：STATE 状态行测试数与 `doc_metrics.py --json` 实测一致，负向验证通过；doc_metrics 已含 tests_src/tests_integration/version）、GI-MIGRATE（GUIDE M106 段扩展为迁移指南：PATH 探测顺序 gitui→ziggity→lazygit、推荐安装、内建只读命令 vs 外部 TUI 操作对照表、写操作分工）、SORT-PREFETCH（lazy 模式 `:sort size/mtime` 挂起排序 + 后台分块补齐 4096/块 + 完成自动应用 + 状态栏进度「补齐元数据 k/n」；drain_dir_loads 落定自动触发预取；换目录/换 pane 代次作废；814 单测 + 14 集成全绿）、BENCH-PR（bench.yml 增 PR 标签触发：label `bench` / schedule / dispatch 三路门禁，YAML 校验通过）、THUMB-GRID（`:thumbs` 缩略图网格：S4 状态，j/k/h/l 按列数移焦点、Enter 打开进普通预览、Esc/`:thumbs` 退出；解码 `decode_for_preview`（max side 192）+ 编码 `ImageEngine::render_dynamic` 与单图预览同源；按路径解码缓存；VIEW-CONTRACT §2/§3.1/§3.5 同步 S4 矩阵；README/GUIDE 覆盖率口径 60/62→60/63）、FTP-WEBDAV（FTP/WebDAV 远端支持：纯 std 实现，FTP 控制连接 Mutex 内部可变性 + PASV 数据连接，MLSD/`ls -l` 回退；WebDAV 纯 HTTP/1.1 Connection: close，PROPFIND Depth:1/0、GET/PUT/DELETE/MKCOL/MOVE，multistatus 字符串扫描解析；config `protocol` 字段路由 `:remote`；838 单测 + 14 集成全绿；README/GUIDE 覆盖率口径 60/63→60/65）。harness 十六条全绿；**不触发版本 bump/tag/GitHub Release**。
- SORT（2026-12-03，排序弹窗/归档返回排序保持/每 pane 持久化；4/4 完成，未发版）：SORT-BUG 根因入 NOTES（`navigate_to`/`hist_jump` 重载条目未重应用 sort），修复后归档内导航与 h 返回保持排序；SORT-UI 弹窗改非全屏主题不透明浮层、标题仅「排序」、四字段快捷键与固定两行提示；SORT-PERSIST 排序按 tab/pane 独立、克隆值拷贝、`session.toml` 增 `sort`/`right_sort` 子表跨会话保持，旧格式按默认补齐。新增 4 项回归测试（归档往返、弹窗渲染、八键映射、克隆、会话往返/旧格式）；812 单测 + 14 集成全绿；fmt/clippy -D warnings/build/`--version`/harness 十六条全绿；**不触发版本 bump/tag/GitHub Release**。
- AUDIT-SELF（2026-12-03，自查审计整改；3/3 完成，未发版）：文档数字自愈（向导 127→126、覆盖 100%→60/62 即 96.8%，`left`/`right` 为 `:archive` 目标栏参数不计入教学命令）；新增 `scripts/doc_metrics.py` 单一事实源 + harness_check R16（共十六条）；`preview.rs`/`render.rs` 4 处 `date_format.unwrap()` 改 `match`/`if let`（`show_attrs` 蕴含 `date_format.is_some()`，行为不变、消除 panic）。808 单测 + 14 集成全绿；fmt/clippy -D warnings/build/`--version`/harness 十六条全绿；**不触发版本 bump/tag/GitHub Release**。
- IMG-FIT-QUALITY（2026-12-03，图片双向居中与缩放清晰度；1/1 完成，未发版）：保持 `image_max_side=1600` 上限；居中改用协议实际 cell 尺寸（`centered_rect`），避免取整差导致贴边；预缩放与最终 fit 均改 Lanczos3（预缩放解码线程 ~100ms、最终 ~42ms，均为后台/worker，不阻塞 UI）。新增 `m1176_centered_rect_centers_both_axes`；808 单测 + 14 集成全绿；fmt/clippy -D warnings/build 通过；**不触发版本 bump/tag/GitHub Release**。
- FILTER-ORDER（2026-12-02，路径行过滤标记顺序调整；1/1 完成，未发版）：路径行由 `路径 [filter] (分支)` 改为 `路径 (分支)  [filter]`；`pane_path_line` 宽度预算同时扣除侧别前缀、分支与过滤段，只对路径本体裁剪。新增 `m472_filter_marker_follows_git_branch`；807 单测 + 14 集成全绿；fmt/clippy -D warnings/build 通过；**不触发版本 bump/tag/GitHub Release**。
- CI-MAC（2026-12-02，长路径标题裁剪修复；1/1 完成，未发版）：根因是 `path_line_text_fit` 在无过滤时直接返回完整路径，长路径挤占后续分支 Span 后被边框标题裁掉；改为始终按可用宽度裁剪，左栏 Block 标题与右栏（有边框时）均预留 2 列边框，且裁剪只作用于路径本体、保留窄屏 `[左]`/`[右]` 前缀。新增 `m256_long_path_keeps_branch_in_bordered_title`、`m991_narrow_long_path_keeps_side_prefix`；806 单测 + 14 集成全绿；fmt/clippy -D warnings/build 通过；**不触发版本 bump/tag/GitHub Release**。
- CI-WIN（2026-12-02，Windows 平台测试断言修复；1/1 完成，未发版）：`m21f1` 裸权限断言仅在 Unix 八进制形态校验（Windows perm 本身为 `rw`/`ro`）；`m123` 目录引号变体比较先把 `display()` 反斜杠规范化为 `/`；`m1051` TestBackend 画布 80→200，避免 Windows 长临时路径把 frecency 条目名截断。本地 804 单测 + 14 集成全绿；fmt/clippy -D warnings/build 通过；**不触发版本 bump/tag/GitHub Release**。
- V5（2026-12-02，查看区搜索输入态实时过滤与 n/N 跳转；2/2 完成，未发版）：新增 `viewer_search_input_key`（mod.rs）统一输入态处理——字符/退格即时同步 `viewer.query` 并调用 `viewer_search_commit_lines` 定位首个匹配（Markdown 用渲染样式行，索引与 S2 同源）；已有查询时 `n/N` 跳上/下一匹配且不进入输入缓冲，无查询时仍可正常键入；VIEW/ACCEPTANCE/TASKS/NOTES/REVIEW 同步。新增 1 个回归测试；804 单测 + 14 集成通过；fmt/clippy -D warnings/build 全绿；**不触发版本 bump/tag/GitHub Release**。
- SEARCH-VIEWER-GREP（2026-12-02，搜索查看区按键与 grep 命中行落地；2/2 完成，未发版）：`LiveFindState` 增加 `preview/preview_lines/viewer_search`，`live_find_key` 在查看区复用 `preview_nav`（滚动/数字前缀/n/N/yy/选区/z M/zz），`/` 查看区搜索输入态字符实时过滤高亮 + n/N 跳匹配；`:grep` 选中滚到命中行并以 pattern 高亮；LiveFind 状态栏 N/M 改为结果索引/滚动行。新增 2 个回归测试；803 单测 + 14 集成通过；fmt/clippy -D warnings/build/harness 十五条全绿；**不触发版本 bump/tag/GitHub Release**。V5-2/V5-3 仍 deferred。
- CONTRACT-ALIGN（2026-12-02，契约落地口径统一审计整改；4/4 完成，未发版）：契约加“落地状态”标注（SEARCH §3.5/§4、VIEW §3.4），ACCEPTANCE 补 3 项 deferred 原因并顺序重编号至 139、106 项历史未勾项统一标「人工验收 deferred」，harness_check 增至 15 条（R14 未勾项须有延期标记、R15 契约简化项须有验收条目，负向验证通过），STATUSLINE §3 明确全屏覆盖层豁免；契约/验收/TASKS/NOTES/REVIEW 同步。harness_check 十五条全绿；**不触发版本 bump/tag/GitHub Release**。
- OVERLAY-OPAQUE（2026-12-02，七个全屏覆盖层背景透出修复；2/2 完成，未发版）：FileInfo/TrashMenu/DupView/DuView/Queue/JobDetail/Jobs 加 `Clear` + `tutor_surface_style()` 主题 surface/bg 铺满与焦点边框；新增 `ovq1_fullscreen_overlays_are_opaque`（20 文件目录断言内部无 `file_08.txt`、标题与边框存在、背景为 surface token）。801 单测 + 14 集成通过；fmt/clippy -D warnings/build/`--version`/harness_check 全绿；**不触发版本 bump/tag/GitHub Release**。
- STATUSLINE-3SEG（2026-12-02，三段式状态栏全模式对齐；3/3 完成，未发版）：抽出 `statusline_three_segments`/`statusline_file_info_span`，所有可达模式与 FIND/GREP/frecency 覆盖层统一复用；badge 背景走 `statusline_badge` 命名样式 → `bg.highlight`/`text.primary` token → 16 色回退；STATUSLINE §3 补 6 行新模式映射，CONTRACT-A3/A4 复验勾选。新增 2 个 TestBackend 回归测试（含覆盖层最终帧），800 单测 + 14 集成通过；fmt/clippy -D warnings/build/`--version`/harness_check 全绿；**不触发版本 bump/tag/GitHub Release**。
- LIST-CURSOR-2（2026-12-02，粘贴后 fs 监听刷新不得回退光标；1/1 完成，未发版）：`refresh_on_fs_change` 在 `pending_focus_name` 待消费时跳过 `cur_name` 回退；新增 `lc2_fs_refresh_keeps_paste_cursor_when_dir_load_pending`（移除修复即失败，光标落在 `old.txt`）。798 单测 + 14 集成通过；fmt/clippy -D warnings/build/`--version`/harness_check 全绿；**不触发版本 bump/tag/GitHub Release**。
- IME-ZOOM（2026-12-02，命令模式输入法默认开启 + z 系列即时刷新；2/2 完成，未发版）：IME-ZOOM-1 默认 true + 命令模式排除 1s 周期兜底；IME-ZOOM-2 新增 `refresh_tab_panes_sync`，z 系列五个分支改同步刷新、光标在新 entries 上保持原文件。797 单测 + 14 集成通过；fmt/clippy/build/`--version`/harness 全绿；**不触发版本 bump/tag/GitHub Release**。

- IME-ZOOM-1（2026-12-02，命令模式输入法默认开启折中方案；1/2 子任务完成，未发版）：`command_mode_force_ascii` 默认改 true（serde `default_true` + 配置模板同步），新增 `ime_periodic_editable` 把命令模式排除出 1s 周期兜底与 FocusGained 兜底（仅进入边界切一次），状态转换边界仍用 `ime_editable_mode_for` 保 saved 状态。2 项回归测试；795 单测 + 14 集成通过；fmt/clippy/build/`--version`/harness 全绿；**不触发版本 bump/tag/Release**。

- CMD-EXT（2026-12-02，命令模式扩展批次收尾；5/5 完成，未发版）：COMMAND-CONTRACT §2/§3/§5/§7/§9 + STATUSLINE §3/§6 + GUIDE §11.5/M123/配置表 + NOTES 同步；`COMMAND-CONTRACT` §7 S1 提示与 render.rs 实际文案一致；793 单测 + 14 集成 + `--version`/`--help` + harness_check 全绿；**不触发版本 bump/tag/GitHub Release**（用户明确要求）。真实桌面输入法往返验证 deferred（环境依赖）。
- CMD-EXT-4（2026-12-02，外部命令 `--help` 轻量解析；4/5 子任务完成，未发版）：`parse_help_output` 纯函数（`-` 开头 token、去尾逗号、每行≤3、总≤40）、`external_arg_help_with` 注入 runner（`--help` → `-h` 回退）、`external_arg_help_memo` 按命令名缓存（含失败结果），全程 Result 忽略静默降级；3 项回归测试。793 单测通过；fmt/clippy -D warnings/build/`--version`/harness 全绿；**不触发版本 bump/tag/Release**。
- CMD-EXT-3（2026-12-02，内部命令静态参数 Schema；3/5 子任务完成，未发版）：`CMD_ARG_SCHEMAS` 覆盖 archive/sync/extract/find/grep/chmod/du/dup（参数名/候选/说明），S4 渲染上方说明+下方候选，维护方式注释于 `exec.rs` + NOTES；2 项回归测试。790 单测通过；fmt/clippy -D warnings/build/`--version`/harness 全绿；**不触发版本 bump/tag/Release**。
- M94-4（2026-12-03，`src/app/tests.rs` 拆分）：16k 行单文件拆为 13 个主题子模块（`archive/command/frecency/git/keys/misc/ops/preview/remote/render/search/tutor/visual`）+ 主文件保留全部 helper 与 `pub(crate) use` 重导出；helper 跨模块引用靠主文件 re-export 解析。编译/测试行为不变（拆分前后均 816 passed / 22 环境相关既有失败）。
- CMD-EXT-2（2026-12-02，回车补空格 + S4 状态定义；2/5 子任务完成，未发版）：`command_enter_decision` 纯函数（精确命令名补一个空格、模糊前缀不补、Ctrl-Enter 不进 S4）；`CmdArgState` 作为 `CmdComp` 子状态实现 S4（j/k/↑↓/Enter/Esc/Ctrl-C）；COMMAND §2/3.5 + STATUSLINE §3 `COMMAND ARGS` 映射；4 项回归测试。788 单测 + 14 集成通过；fmt/clippy -D warnings/build/`--version`/harness 全绿；**不触发版本 bump/tag/Release**。
- CMD-EXT-1（2026-12-02，命令模式输入法自动切换；1/5 子任务完成，未发版）：`[ui] command_mode_force_ascii`（默认 false）复用 FIX-9 IME worker——force=true 时 Command 不计入 editable，`force_english` 幂等切英文且不覆盖 saved，quit 时 worker shutdown 恢复；配置模板 + 3 项回归测试。784 单测 + 14 集成通过；fmt/clippy -D warnings/build/`--version`/harness 全绿；**不触发版本 bump/tag/GitHub Release**。
- CURSOR-PREVIEW-OPEN（2026-12-02，光标定位/预览加载/Office 打开修复；5/5 完成，未发版）：LIST-CURSOR-1 统一 `post_delete_cursor`/`post_paste_cursor`，覆盖目录/frecency/cmdcomp 并写入 VIEW/COMMAND/SEARCH §3.6；PREVIEW-LOADING 新增 `braille_spinner` 纯函数与 `<spinner> 加载中…`，`[ui] animations=false`/`NO_COLOR` 静态 `[⋯]` 降级；PREVIEW-DEBOUNCE `preview_debounce_ms`（默认 100）统一门控 viewer/image/special/frecency special，旧 generation 丢弃；FILE-OPEN 新增 `is_vfs_archive`（仅 .zip/.tar/.tar.gz/.tgz/.tar.xz/.tar.bz2/.tar.zst/.7z），Office/ODF 走系统 opener，GUIDE 同步格式边界。全批门禁全绿；**不触发版本 bump/tag/GitHub Release**。
- TUTOR-BADGE（2026-12-02，向导进度区徽章条重做；5/5 完成，未发版）：移除右侧 ASCII 大图与几何条，新增 `render_rank_badges` 纯函数（11 境界「 名 」背景色块 + luminance 黑/白前景 + 当前 80%–100% 呼吸 + shimmer + 按宽换行 + <40 列当前±1/`…`）；进度区高度随徽章行数自适应（信息行 + 快捷键行）；向导列表对话框改全宽以容纳 66 显示列 CJK 徽章；`TutorResetConfirm`/列表/面板/状态区统一 Clear + 主题 surface/bg + 焦点边框；模块向导右侧补 Ctrl+Y/N/Q 三行提示（窄屏并入单列）。7 个新增回归测试 + 4 个旧测试适配；780 单测 + 14 集成通过；fmt、clippy -D warnings、build、`--version`、harness_check 13 条全绿；**不触发版本 bump/tag/GitHub Release**。
- CONTRACT-3（2026-12-01，状态栏 badge；1/1 完成，未发版）：badge 构造统一（焦点图标 ◀/▶ 按 pane_covered_by_viewer 推导覆盖侧 + §3 模式名纯函数 `statusline_mode_name`）；背景走主题 `statusline_badge` 命名样式（回退 LightCyan 黑字）；补 `COMMAND`/`COMMAND NORMAL`/`COMMAND VISUAL`；移除 `-- 预览--`/`-- Normal --`/`-- Visual --`；命令补全框 Normal 填充与 badge 同源；VIEW-CONTRACT §3.1 同步；新增 2 个回归测试。769 单测 + 14 集成通过；fmt、clippy -D warnings、build、`--version` 全绿；**不触发版本 bump/tag/GitHub Release**。环境插曲：rustup 升级 stable（1.95→1.100.1）与 `~/.local/bin/clippy-driver`（clippy 0.1.95 旧拷贝）并存导致 clippy 元数据不兼容全量报错，已隔离旧 wrapper（.bak + 符号链接指向 rustup 代理）并 clean 重建。

- CONTRACT-4（2026-12-01，命令模式核查补齐；5/5 完成，未发版）：差异清单 5 项全部落地——① `CmdComp` 增 `count: usize` + helper `accumulate_digit` / `navigate` / `goto` / `toggle_tags`，S2 数字前缀 Nj/Nk/Ng/G 可用；② S3 有 visual 选区时 `t` 整段翻转（对齐 M89-1）；③ 外部删除确认层 y/Enter 与 cancel 分支均重建 `InputMode::Command`（filter/normal 保留）；④ COMMAND-CONTRACT §3.3 补 `u` 行；⑤ COMMAND-CONTRACT §3.1 S0/§4/§7 旧 `-- 命令 --`/`-- Normal --`/`-- Visual --` 残留全改为 STATUSLINE-CONTRACT §3 badge 引用。4 个 helper 单元测试。773 单测 + 14 集成通过；fmt、clippy -D warnings、build、`--version` 全绿；**不触发版本 bump/tag/GitHub Release**。

- CONTRACT-5（2026-12-01，预览区核查；1/3 差异落地，2 deferred，未发版）：V5-1 `zz` 视口居中已落地——在 `preview_nav.rs` 加 `KeyCode::Char('z') if *self.z_pending` 分支（**必须在裸 z 之前**，Rust match 按顺序匹配），scroll = saturating_sub(half).min(max_scroll)，消费 z_pending；回归 `contract5_zz_viewport_center`（preview_nav 自带 tests 模块内 3 case：正常居中、上钳制、行数未知不动）。V5-2/V5-3（§3.4 S3 实时过滤、n/N 在搜索输入态）因实现成本和渲染性能考量 deferred，需用户决策。774 单测 + 14 集成通过；fmt、clippy -D warnings、build、`--version` 全绿；**不触发版本 bump/tag/GitHub Release**。

- M125（2026-12-01，左栏 git 占位列溢出修复；1/1 完成，未发版）：双根因——窄栏 `git_col=false` 时仍无条件渲染 3 列 git 占位（名称预算未预留），且左栏属性文本仍是旧的 `{:>6}`+分钟日期，与共享预算口径不一致；改为仅 `git_col=true` 时渲染占位、左栏属性文本复用共享 `list_attr_text`，左右双栏日期完整度一致；补 80×24 双栏回归。753 单测 + 14 集成通过（760 个 `#[test]` 声明）；fmt、clippy -D warnings、build、`--version`、harness 13 条全绿；**不触发版本 bump/tag/GitHub Release**。

- M124（2026-12-01，列表与状态栏三处修复；3/3 完成，未发版）：根因是右栏仍用旧的 `{:>10}` 大小列 + 16 列分钟日期，而左栏已改为 `{:>6}`/全日期，且两栏名称预算未按 CJK/日期宽度统一；抽出共享 `list_date_format/list_attr_text/list_name_budget/list_name_width`，双栏同口径，日期列按列宽 `yyyy-mm-dd HH:mm:ss` → `MM-DD HH:mm` → 隐藏降级；状态栏改为三段弹性布局（右段文件信息组整体右对齐，焦点栏条目随焦点切换）；大小/日期右对齐、超长名尾部截断保留扩展名；GUIDE 同步。752 单测 + 14 集成通过（759 个 `#[test]` 声明）；fmt、clippy -D warnings、build、`--version`、harness 13 条全绿；**不触发版本 bump/tag/GitHub Release**。

- M123（2026-12-01，命令模式行为契约与对齐；3/3 完成，未发版）：新增 `docs/COMMAND-CONTRACT.md`；Esc 两级退出（不依赖输入）、Ctrl-C 直接取消、S2 背景只显示 filter、S3 Visual 的 j/k/t/d/yy/v/Esc、J/K 连续多选、状态栏提示三态；内部变量展开与 `%"x` 引号变体；AGENTS/SPEC/GUIDE/ACCEPTANCE/NOTES 引用契约。750 单测 + 14 集成通过（757 个 `#[test]` 声明）；fmt、clippy -D warnings、build、`--version`、harness 13 条全绿；**不触发版本 bump/tag/GitHub Release**。

- M122（2026-12-01，预览行为契约落盘；2/2 完成，未发版）：新增 `docs/PREVIEW-CONTRACT.md`（S0–S3 状态 × 按键矩阵；CONTRACT-1 起改名 `docs/VIEW-CONTRACT.md`）与 `docs/CONTRACT-TEMPLATE.md`；核对并补齐四处实现差异（S1 再按 `w` 关闭、可视选择后单键 `y` 复制选区、`:view` 搜索实时高亮/计数、S1 状态栏 `-- 预览--`）；AGENTS/SPEC/GUIDE/ACCEPTANCE/NOTES/STATE/TASKS/PLAN 均改为引用契约而非复制矩阵。748 单测 + 14 集成通过（755 个 `#[test]` 声明）；fmt、clippy -D warnings、build、`--version`、harness 13 条全绿；**不触发版本 bump/tag/GitHub Release**。

- M121（2026-12-01，预览区行为统一；3/3 完成，未发版）：抽出共享 `preview_nav` 组件；`:view`/`w` 与 frecency `w` 统一预览焦点键位（j/k/gg/G/5j/n/N/搜索/yy/v/V/z M）、状态栏 `-- 预览--` 与 N/M 三态、关闭后焦点回列表；`:view` 图片渲染本体、frecency 图片仅元数据；切文件不残留状态；GUIDE/SPEC/NOTES/ACCEPTANCE 同步。748 单测 + 14 集成通过（755 个 `#[test]` 声明）；fmt、clippy -D warnings、build、`--version`、harness 13 条全绿；**不触发版本 bump/tag/GitHub Release**。

- M120（2026-11-30，用户实测批次 4；12/12 完成，未发版）：预览 `zM`/即时搜索与 `zz`/`zt`/`zb` 语义隔离；frecency `w` 图片元数据/其它内容；补全 Normal 无输入框、v/t 多选、dd/d 仅外部命令、内部命令拒绝、yy 复制并上下文隔离；归档 VFS 记录 host 路径；状态栏四段布局 + 路径蓝色分支；tutor 进度区紧凑化/着色/去右下提示；鼠标拖选释放自动 OSC52（无成功提示）；成功通知移除并记例外；非焦点选中背景与长文件名日期列对齐；`:archive` 支持绝对路径目标。746 单测 + 14 集成通过（753 个 `#[test]` 声明）；fmt、clippy -D warnings、build、`--version`、harness 13 条全绿；**不触发版本 bump/tag/GitHub Release**。

- M119（2026-11-30，`:archive left|right` 显式目标栏；1/1 完成，未发版）：首参 `left`/`right` 覆盖产物栏，缺省仍为对侧；其余参数（格式/名称/checksum/`-i`）保持原语义；源仍取焦点栏；非物理目标栏给可读错误。745 单测 + 14 集成通过（752 个 `#[test]` 声明）；fmt、clippy -D warnings、build、`--version`、harness 13 条全绿；**不触发版本 bump/tag/GitHub Release**。

- M118（2026-11-30，用户实测批次 3；19/19 项完成，未发版）：大小显示统一 K/M/G；tabnew 克隆双栏视图；Esc 清选择；双栏目录加载代次隔离 + 焦点栏 notify；移除新窗口成功提示；删除确认取焦点栏 tags；预览 g/gg/zz 与实时搜索；`:view` 跟随当前文件；frecency `w` 元数据预览；`gc`/`gn`；状态栏三段布局 + 路径分支；CJK 列宽对齐；补全 Tab/Shift+Tab/Esc 语义、完整前缀匹配、`%f`、焦点栏 cwd；tutor 布局/着色；归档产物落对侧；粘贴冲突六键；补全 dd 确认层 + shell 历史/frecency 同步。744 单测 + 14 集成通过（751 个 `#[test]` 声明）；fmt、clippy -D warnings、build、`--version`/`--help`、harness 13 条全绿；**不触发版本 bump/tag/GitHub Release**。

- M113（2026-11-30，Markdown viewer/frecency 搜索修复；2/2）：mdcat 按 pane 宽度渲染并缓存晚到结果；`:view`/frecency 检索共用显示行，修复 `n/N`、黄底黑字；`G` 按 PreviewBottom viewer 内容高度定位末屏；搜索输入栏去掉「查看器」后缀。729 单测 + 14 集成通过；fmt、stable clippy -D warnings、build、`--version`/`--help` 通过；不发布。

> 措辞约定（M90-5）：以下为**时点快照**。「本机 Linux 绿」= 本机 fmt/clippy/build/test/harness 通过；
> 「CI 三平台绿」= 最近一次 main run 的 ubuntu/windows/macos test + fuzz + supply-chain 全绿；
> 「tag 发布绿」= tag run 的 release + release-checksums 全绿。未显式标注 CI 的结论不代表当前 run 状态。

- REL-7（2026-11-27，v1.5.0 发布；已关闭）：全面审计 + 文档同步 + tutor 验证条款（14 模块 105 项）+ 代码审计整改（diff 标记/完整视图高亮/图片 id 碰撞/高亮漂移）；版本 bump 至 1.5.0，main CI 45993907109 全绿；tag `v1.5.0` → tag CI 45996577565 全绿 → GitHub Release 三 musl 归档 + SHA256SUMS 3 行，校验通过；crates.io 不发布。
- M85（2026-11-27，图片流水线；3/3 + 1 deferred，未发版）：ThreadProtocol 把 resize+encode 移出 UI 线程；图片 job 独立 generation；缓存矩形含坐标；预缩放显式 Nearest、最长边 1600；`[preview] image_max_side` / `image_protocol_query` 可配。**磁盘已编码协议缓存 deferred**（ratatui-image 不公开编码字节，见 NOTES）。671 单测 + 14 集成 + 九条 harness 全绿；**不触发版本 bump/tag/GitHub Release**。
- M84（2026-11-27，归档成员打开对齐；1/1 完成，未发版）：文本成员按 `is_text_like` + `terminal_in_new_window` 走新终端窗口（起始目录取归档所在目录，带安全回退），完成后 `record_file_open`；其它成员保持 pending_external。669 单测 + 14 集成 + 九条 harness 全绿；**不触发版本 bump/tag/GitHub Release**。
- M83（2026-11-27，文本预览两段式消除；3/3 全部落地，未发版）：文本一律视口渲染 + 始终语法高亮，`/` 查询黄底叠加不再关高亮；高亮缓存 key 含 mtime/size；`G` 定位末屏；缺失文件首行「文件不存在」；文本缓存改 `Arc` 只拷贝可视行。668 单测 + 14 集成 + 九条 harness 全绿；**不触发版本 bump/tag/GitHub Release**。
- M82（2026-11-27，git diff 体验；3/3 全部落地，未发版）：补丁/对照按路径 syntect 高亮；`|` 全屏对照（双 Block 连续分隔）；词级差异（纯 Rust `similar`）；`git diff -U1` 可配 `[git] diff_context`。667 单测 + 14 集成 + 九条 harness 全绿；**不触发版本 bump/tag/GitHub Release**。

- M81（2026-11-27，焦点样式细调；4/4 全部落地，未发版）：非焦点标签白字无底、焦点标签白底反色；预览获焦时对侧标题栏失焦；预览标题栏下方完整方框且与 :diff 边框同源。667 单测 + 14 集成 + 九条 harness 全绿；**不触发版本 bump/tag/GitHub Release**。
- M80（2026-11-27，焦点样式重做；4/4 全部落地，未发版）：撤销 M73 标签调暗/固定灰底，焦点标签主题选中反色、选中项同源明暗、预览 U 型标题框；667 单测 + 14 集成 + 九条 harness 全绿；**不触发版本 bump/tag/GitHub Release**。
- M79（2026-11-27，git 状态列缓存失效修复；3/3 全部落地，未发版）：写操作清缓存 + 3s TTL；外部终端提交后自动刷新。667 单测 + 14 集成 + 九条 harness 全绿；**不触发版本 bump/tag/GitHub Release**。
- M77–M78（2026-11-27，tutor 进度修正与默认行为修复；7/7 全部落地，未发版）：去徽章/满宽背景进度条/完整模块计数/错题+未学习入口；新配置默认 vim 文本 opener、IME 防御修复与 trace、命令描述不再落「文件/路径」。666 单测 + 14 集成 + 九条 harness 全绿；**不触发版本 bump/tag/GitHub Release**。
- M73–M76（2026-11-27，界面/向导/frecency 对齐；12/12 本地落地，未发版）：标签/失焦/预览边框、向导换行与对话框、frecency `/`/`c`/书签 grading/多选/输入框、`clean-tmp` 清理 195 条 /tmp 记录、跳转 record 与 u 同步、评分列与预览默认关。664 单测 + 14 集成 + 九条 harness 全绿；**不触发版本 bump/tag/GitHub Release**。
- M72（2026-11-27，`:diff` 实测修复；3/3 全部落地，未发版）：状态栏与 pane 边框解耦、打开即加载补丁、过期结果清 pending、标题不串状态消息；659 单测 + 14 集成 + 九条 harness 全绿；**不触发版本 bump/tag/GitHub Release**。
- M71（2026-11-27，块级 hunk 丢弃；2/2 全部落地，未发版）：D 反向应用单 hunk + 预览确认 + u 原文恢复（实验性），并修复多 hunk 解析覆盖 bug；658 单测 + 14 集成 + 九条 harness 全绿；**不触发版本 bump/tag/GitHub Release**。
- M70（2026-11-27，Git 文件级写操作；3/3 全部落地，未发版）：a/A/d/c/p/P 对齐 lazygit、写操作确认 + 结果回显 + diff 刷新、`[git] confirm_destructive` 默认 true；657 单测 + 14 集成 + 九条 harness 全绿；**不触发版本 bump/tag/GitHub Release**。
- M69（2026-11-27，`:diff` 只读 Git 差异浏览；4/4 全部落地，未发版）：git CLI 零编译期依赖路线 + 自解析补丁、异步 worker + generation、左文件列表/右补丁 overlay、j/k 行、J/K hunk、`|`/`=`/`^w`、搜索与导航；655 单测 + 14 集成 + 九条 harness 全绿；**不触发版本 bump/tag/GitHub Release**。
- M66–M68（2026-11-27，tutor_meta 安全提示、沙箱与全面审计；14/14 本地落地，未发版）：三遍安全提示、`:tutor` 重进提示、14 TOML 向导称谓、跨平台沙箱（真实操作但不写 frecency、保留撤销栈）、README vifm 预览事实与 14/102 数字修正、NOTES 映射表 + harness 规则 9、Windows/macOS 平台断言漂移修复。652 单测 + 14 集成 + 九条 harness_check 本地全绿；CI 以新 run 结论为准，**不触发版本 bump/tag/GitHub Release**。
- M64（2026-11-27，向导修仙境界分级；4/4 全部落地，未发版）：11 级境界 + 四小阶段、进度栏中文符号、筑基绑 core_nav、真仙零错题；tutor_meta 置顶。647 单测 + 14 集成 + fmt/clippy/build + 八条 harness_check 全绿；**不触发版本 bump/tag/GitHub Release**。
- M63（2026-11-26/27，其它预览增强；5/5 全部落地，未发版）：目录树快照缓存、非默认 `pdf-rust` feature（karet-pdf，文本先行）、JSON/Markdown 结构化预览；二进制 hex 语义注释 deferred。646 单测 + 14 集成 + 八条 harness 全绿；**不触发版本 bump/tag/GitHub Release**。
- M62（2026-11-26/27，图片缩放与编码流水线；2/2 全部落地，未发版）：fast_image_resize SIMD 预缩放 + 已编码协议缓存，645 单测 + 14 集成 + 八条 harness 全绿；未发版。
- M61（2026-11-26/27，大文本视口虚拟化；6/6 全部落地，未发版）：memmap2 视口读取器 + 1MiB 阈值 + 视口渲染 + 跨帧高亮状态 + 远端仅元数据；644 单测 + 14 集成 + 八条 harness 全绿；未发版。
- M60（2026-11-26，真异步预览架构；6/6 全部落地，未发版）：generation worker + channel，文本读取/hex 判定、图片解码、Office/归档/PDF 文本行解析全部后台化；UI 线程只做协议编码与逐帧着色（PDF 视觉页因 Frame 依赖保留）。642 单测 + 14 集成 + fmt/clippy/build + 八条 harness_check 全绿；**不触发版本 bump/tag/GitHub Release**。
- M59（2026-11-26，预览与归档 VFS 体验修复；10/10 全部落地，未发版）：pick 与 TUI 预览同源高亮；归档成员预览 j/k/Tab + 高亮 + 配置 opener；快速预览 max(36,视口+10)；committed viewer 消除二进制闪现、缓存按需克隆、预览获焦蓝框；frecency Tab 固定进预览（Shift+Tab 切栏）、r→y 仅清 bookmark 且 u 连 keyword 恢复。639 单测 + 14 集成 + fmt/clippy/build + 八条 harness_check 全绿；**不触发版本 bump/tag/GitHub Release**。
- M58（2026-11-26，命令补全增强；9/9 全部落地，未发版）：浮层 Space 提示/描述常显/输入实时过滤、500ms 闪烁光标、Space 选定、Tab 循环三 bug（全显+滚动条/自动滚动/索引描述同源）、shell 历史整行入库（推翻 M50 边界）、多行命令预览、成功返回码、只读 `rvifm cmd`。632 单测 + 14 集成 + fmt/clippy/build + 八条 harness_check 全绿；**不触发版本 bump/tag/GitHub Release**。
- M56（2026-11-26，向导模式 tutor 重构；12/12 全部落地，未发版）：术语统一、首次无配置自动进入、80% 对话框（极小终端全屏）、带边框进度状态栏、`/` 实时过滤、错题过滤+原编号、完成 Enter 回列表、100% 重入重置确认、稳定 ID 跨版本兼容、ACCEPTANCE 映射规则 8、三徽章。627 单测 + 13 集成 + fmt/clippy/build + 八条 harness_check 全绿；**不触发版本 bump/tag/GitHub Release**。
- M55（2026-11-26，frecency 搜索态区分与实时递归查找；4/4 全部落地，未发版）：SEARCH 态标题焦点色+加粗、底部带边框输入框+光标（列表无边框）；`O` 后台流式递归扫描（深度 20/条目 5 万护栏）+ 实时子串过滤 + scanning 计数 + Enter 走 record + Esc 停线程。619 单测 + 13 集成 + fmt/clippy/build + harness_check 全绿；**不触发版本 bump/tag/GitHub Release**。M55-2/3 因共享状态机在同一提交落地。
- M57（2026-11-26，`rv help` 外部入口收敛；1/1 落地，未发版）：移除 `rvifm help` 子命令，`rvifm help` 现报「未知参数」；`:help` 恒应用内不透明覆盖层（页内 `/` 搜索、Esc/q 返回），`help_in_new_window` 配置保留兼容但失效。GUIDE/help/CHANGELOG/config 默认模板/cli 测试同步。616 单测 + 13 集成 + fmt/clippy/build + harness_check 全绿；**不触发版本 bump/tag/GitHub Release**。
- M54（2026-11-26，vifm z 系列快捷键；5/5 全部落地，未发版）：声明/实现排查对照表入 NOTES；za/zo/zm 共享 show_hidden、zR/zM/zO 会话内过滤器快照、zt/zz/zb 视口定位 + `[ui] scrolloff`；9 键默认注册两键序列；GUIDE/help/config/ACCEPTANCE/NOTES 同步。616 单测 + 13 集成 + fmt/clippy/build + harness_check 全绿；**不触发版本 bump/tag/GitHub Release**，代码提交并推送当前分支。
- M53（2026-11-26，标签栏对齐/归档 VFS 预览/预览性能；9/9 全部落地，未发版）：标签 `[N:焦点栏全路径]`、`:tabname` 与右栏活动项持久化、归档成员 w 预览与临时只读副本系统打开、frecency `r` 键与全键位提示、36 行文本预览+缓存、tmux passthrough 原生图片协议、`.deb` 列目录、150ms 预览防抖、文档同步。613 单测 + 13 集成 + fmt/clippy/build + harness_check 全绿；**不触发版本 bump/tag/GitHub Release**，代码提交并推送当前分支。
- M52（2026-11-26，预览布局策略反转；3/3 全部落地，未发版）：`fixed_side` 默认 false 且仅 frecency 生效，`:view` 恒对侧预览、`pick` 恒右；右栏能力审计无残留「仅导航」限制；全量 harness/项目文档与 M49 历史条目标注同步。606 单测 + 13 集成 + fmt/clippy/build + harness_check 全绿；**不触发版本 bump/tag/GitHub Release**，代码提交并推送当前分支。
- M51（2026-11-26，用户实测批次 6；5/5 全部落地，未发版）：IME 外部窗口/失焦暂停（不再干扰 vim 中文输入）、edit_text 默认 vim、`.vifm`/无扩展名文本嗅探识别、粘贴冲突弹窗按键提示、文档同步。605 单测 + 13 集成 + fmt/clippy/build + harness_check 全绿；**不触发版本 bump/tag/GitHub Release**，代码提交并推送当前分支。
- M50（2026-11-26，命令补全增强；6/6 全部落地，未发版）：内部命令补全（help.txt 描述 + cmd 频率 + 两列浮层）、`:!` 来源分离、shell 历史增量读取（默认开、仅命令名入库）、`open_external_command_line` Action（无默认键位）、`[command] quote_expansion`、文档同步。603 单测 + 13 集成 + fmt/clippy/build + harness_check 全绿；**不触发版本 bump/tag/GitHub Release**，代码提交并推送当前分支。
- M49（2026-11-26，用户实测批次 5；16/16 全部落地，未发版；**布局策略已被 M52 反转**）：frecency/`:view` 预览固定右侧（共享 `preview_layout_areas` + `[preview] fixed_side`，Tab 只切焦点）、`:gi` 主命令、栏间距收窄、`v+D` 永久删除、`:extract` 显式目录修复、快速/全量双态预览、frecency 标题与键位（`dd`/`u`/`yf·yn·yc`/`gi`/Esc 保留过滤/Ctrl+J/K）、文档同步。596 单测 + 13 集成 + fmt/clippy/build + harness_check 全绿；**不触发版本 bump/tag/GitHub Release**，代码提交并推送当前分支。
- M48（2026-11-25，用户实测批次 4；13/13 全部落地，未发版）：外窗前台激活+焦点目录（tmux 去 `-d`/`-c`、screen cd+next）、文本 opener 新窗优先与 `.md5`/`.sh` 识别、右栏文件共享 opener、`v` 多选 y 写 yank、粘贴冲突阻塞确认、归档成员前缀剥离/递归/多选解压、外部列目录加速预览（可配置回退）、`:archive` 无参直执行/`-i` 交互与对话框细节、IME 1s 周期兜底、tutor 列表增强、删除确认真窗口化、`rv help` 查看器。590 单测 + 13 集成 + fmt/clippy/build + harness_check 全绿；**不触发版本 bump/tag/GitHub Release**，代码提交并推送当前分支。
- M47（2026-11-25，用户实测批次 3；10/10 全部落地，未发版）：过滤/归档/解压焦点化（Pane.filter/visual/tags/sort + focused_* 访问器 + opposite_physical_base）、frecency 面板无边框融合与新标题、目录预览图标分层缩进、右栏 `..` 单高亮、左右栏独立多选、列表前导留白与整行高亮、IME 启动/Esc/FocusGained 防御性切英文（force_english 不覆盖 saved + 250ms 节流）。579 单测 + 13 集成 + fmt/clippy/build + harness_check 全绿；**用户指令不触发版本 bump/tag/GitHub Release**，代码提交并推送当前分支。
- REL-6（2026-11-25，1.4.0 发布）：版本 bump 1.4.0（Cargo.toml + Cargo.lock rvifm 项 + CHANGELOG/README/AGENTS/PLAN/STATE/TASKS/NOTES）；main bump run 45448879782 全绿 → tag v1.4.0 → tag run 45452618998 九 job 全绿（三平台 test + fuzz + supply-chain + 3 release 腿 + release-checksums）；GitHub Release v1.4.0 三 musl 归档 + SHA256SUMS 3 行，下载实测 `sha256sum -c` 全通过、aarch64 静态 ELF、x64-musl `--version = rvifm 1.4.0`。crates.io 不发布。
- M46（2026-11-25，用户实测批次 2）：12/12 全部落地——图片越界真修复（plan_image 顶部裁剪替代 3 屏虚拟图形 + viewer_rect 同源）、搜索高亮仅焦点 pane、右栏整行背景一致、h→l 光标还原不覆盖 `..`、extract 双侧刷新、首次启动生成带注释默认配置 + 示例、help 三修（不透明/新窗口/rvifm help）、归档预览缓存 + 大小护栏、deb/rar 只读 VFS、yazi 删除确认、help/GUIDE/CHANGELOG/tutor 同步。567 单测 + 13 集成 + fmt/clippy/build + harness_check 全绿。原生协议真实终端大图、用户机 firefox tarball 提速与 rar 工具环境验证 deferred；未触发版本发布（待 CI）。

- FIX-9（2026-11-24）：Linux IBus/Fcitx/Fcitx5 Normal 模式自动切英文并在文本输入模式恢复原状态；新增 `[ime]` 配置与命令 runner，不增 Cargo/C 依赖。553 单测 + 12 集成、clippy/build/CLI 冒烟全绿，harness_check 通过。真实桌面往返验证与 Windows/macOS 编译留 deferred。

- FIX 批次（2026-11-23，用户实测反馈，蒸馏后确认执行）：3 任务——REL-3a CI 修复（4 并行 release job 各自生成/`--clobber` 上传 SHA256SUMS 导致只含 1 行 → 新增独立 `release-checksums` 汇总作业 + 数量守卫 4 + `scripts/repair-release-checksums.sh` 回填脚本）；FIX-5 tutor 覆盖层不透明（render.rs `TutorList`/底部 Panel 两处 Clear，fix5_* 双测试）；FIX-6 会话保存建目录（`save_session_with_path` 路径注入 + `create_dir_all`，fix6_* 双测试）。宿主门禁 506 单测 + 12 集成 + clippy/fmt/build 全绿；**CI run 45119651902 全绿**（test ubuntu/macos/windows + fuzz + supply-chain；release/release-checksums 在分支推送正确 skipped，仅 tag 触发）。FIX-5 初版测试在 macOS 暴露 TestBackend CJK 续格伪影（见 NOTES），已加固后 CI 复验通过。**REL-3b 历史回填已由用户人工完成**（v1.0.0/v1.1.0 各 4 行，API 核实）——批次 3/3 全清零。
- REL-4 + 1.2.0 发布（2026-11-23）：发布产物 musl-only——release matrix 3 腿（x64-musl / aarch64-musl / windows-x64），移除 gnu 腿；aarch64 由 gnu 动态链接改静态 musl，用 cargo-zigbuild + zig 0.14.1 交叉编译（musl.cc GCC 11 ICE / 裸 zig cc target 冲突，评估见 NOTES）；SHA256SUMS 数量守卫 3；版本 bump 1.2.0。首跑 tag run 45129475971 的 `release-checksums` 因无 checkout、gh 未显式 `--repo` 而上传失败（归档已上传，SHA256SUMS 缺）；加 `--repo "$GITHUB_REPOSITORY"` + tag 重指向后 **run 45132119778 九 job 全绿**；GitHub Release 三归档 + SHA256SUMS 3 行，下载实测 `sha256sum -c` 全通过，aarch64 产物静态 ELF + `--version` 通过。crates.io 未发布（停在 1.0.0）。
- M44 + 1.1.0 发布（2026-11-23）：预览焦点修复——`w`/`:view` 不再移动焦点，原 pane `j/k` 切换文件且对侧预览跟随；`Tab` 显式进入预览窗格滚动/搜索、再 `Tab` 返回；关闭恢复 normal 键位表。新增 `Tab.preview_focus` + `refresh_viewer_follow` + `ViewerState.path`，更新 3 个旧用例并新增 3 个回归用例；500 lib 单测通过（2 个 opener 用例在沙箱挂起已跳过）+ clippy all-targets 绿；**GitHub Release 1.1.0，crates.io 不发布（用户指令）**。
- M40 + 1.0.0 发布（2026-11-22）：M40-7 收官——发布修红三层：① aarch64 `c_char` E0308（privilege.rs mkfifo FFI `*const i8` 硬编码，aarch64 上 c_char=u8；匿名 API 日志通道全失效后本地 apt+dpkg 装交叉工具链完整复现，f955c67 修复）；② smoke 步骤对交叉产物不可执行（exit 2）→ qemu 冒烟在 runner 不稳（apt exit 100）→ 确定性 ELF 断言（ab102ec）；③ annotate_errors.sh 注解精确化（行首 error 锚定 + 仅失败发射）——tag 第 5 次重指向后 run 44984795450 全绿，GitHub Release 四归档 + SHA256SUMS；**crates.io publish 本机凭据执行成功**（用户 2026-11-22 在 Linux 机配置 `~/.cargo/credentials.toml`；`cargo package --locked` 干跑核验 73 文件 2.3MiB 后 `cargo publish --locked`，API 验证 newest/max=1.0.0）——**1.0.0 双渠道闭环，批次清单全清零**。宿主门禁 490 单测 + 12 集成 + aarch64 交叉构建 EXIT=0 全绿。
- M42 :tutor 导师模式（2026-11-22）：4/4 完成——src/tutor.rs（TutorModule/Item + assets/tutor 三模块 23 项 include_str + 进度持久化/错题本/review_order）+ InputMode::TutorList/TutorSession + 底部 Panel（左 prompt/expected 右进度键提示，复习态提示行，done 结算 Summary）+ `:tutor`/`:tutor <id>`/`:tutor reset <id>` 分派 + 四视图白名单；496 单测（m42_1×2 + m42_2 + tutor 单测×4）+ 12 集成；GUIDE/help/README/CHANGELOG 同步。
- M43 tutor 全功能覆盖（2026-11-22/23）：6/6 完成——M43-1 透明放行（TutorSession 迁 state.tutor 覆盖层、Ctrl+Y/N/Q 前置拦截、Esc 放行保清搜索语义、作答即时落盘、列表 List 滚动）+ M43-2 requires 字段（7 种 token，Panel 🔧 提示行）+ M43-3/4/5 内容三批（13 模块 100 项：core_nav 8/file_ops 9/search_frecency 7/search_filter 7/visual_tag 7/marks_frecency 8/tabs_history 8/panes_sort 8/archive_ops 5/maintenance 9/command_line 9/clipboard_git 5/remote_sftp 5/tutor_meta 5——含 core_nav 补 Space）+ M43-6 文档同步（README/help/GUIDE/CHANGELOG）与维护规则（SPEC M43-6 MUST）；499 单测（m43_1×2/m43_2）+ 12 集成。
- M43 登记（2026-11-22）：用户裁决——问题 5 全量 85 项/8 自评无异议/其余采纳建议（放行重构 Ctrl+Y/N·requires 字段·sandbox 引导·危险命令了解即可·M43 编号·维护规则入 SPEC）。批次 6 任务，见 SPEC M43 节。
- REL-2 门禁简化 + M42 登记（2026-11-22）：用户裁决撤销清单门——RELEASE_CHECKLIST.md 删除，SPEC REL/AGENTS §3·§10/PLAN §4/ACCEPTANCE §16 stub 改写为"crates.io publish 仅人工发起 + `:tutor` 自验"；M42 :tutor 导师模式登记（4 任务，SPEC M42 节/PLAN 批次表/ACCEPTANCE §42，目标 1.1.0 人工发起）。WHY 见 NOTES 同日条目。
- REL-1 发布流水线解耦 + 人工验证清单（2026-11-22）：GitHub Release 自动 / crates.io publish 人工验证门（AGENTS §3 修订 + SPEC REL 节 + PLAN §4 新规则）；`docs/RELEASE_CHECKLIST.md` 1.0.0 全量清单（11 组 ~68 项，按代码事实核验命令语法）；ACCEPTANCE §16（v0.6.0）/§35-A（0.11.0）收编为历史入口。WHY 见 NOTES 同日条目。
- M41：右栏一致性与交互缺陷修复 4 项全部完成（2026-11-21，用户实测当日闭环）——M41-1 右 pane `:` 命令模式 + gt/gT/Ngt/gg（seq 机制复用，ToTop 焦点化；单键 `g` 直跳退役，见 NOTES）、M41-2 方向键 ↑↓←→ = k/j/h/l（别名臂 + 默认 keymap + 树视图守卫扩展）、M41-3 鼠标点击切焦点 + 高亮双侧一致（hit_right_index + 滚轮焦点化，右键菜单保持左栏）、M41-4 视口滚动钉底修复（list_offset_sticky 有状态化 + 每帧 sync_viewport_scroll）；顺带修复 M37-1 chmod POSIX 死代码的 Windows clippy 违规；426 单测 + 6 集成全绿。

- 0.11.0 发布（2026-11-21）：M34 完成后自动发布——tag 首推 windows test 失败（M34-5 测试 runner 长路径截断，短合成路径修复）→ **tag 重指向后 CI 全绿 + GitHub Release + crates.io 上线**（本机凭据，用户部署；`cargo publish` + API 验证）；**0.9.0/0.10.0 经用户决策跳过不再发布**（版本序列 0.8.0 → 0.11.0）。
- M34：主题、预览统一与文档 10 项全部完成（2026-11-21）——M34-1 默认 gruvbox-dark（vifm 高亮组三层解析）、M34-2 捆绑 snowwhite、M34-3 右 pane `/` 搜索（焦点感知）、M34-4 对侧预览统一（preview_path 焦点修复 + render_view_content）、M34-5 frecency 视觉回显、M34-6 `.jar`、M34-7 二进制信息面板、M34-8 GUIDE.md、M34-9 预览尺寸适配（Fit 居中/fit-width/顶部切片）；433 单测 + 9 集成，本机 rustc 1.100 门禁绿（含 pdf-visual）。
- 0.10.0 发布（2026-11-21）：M28–M33 全部完成后自动发布——GitHub Release 三归档发布并验证（CI 5 job 全绿；发布期间修复 windows clippy dead-code 与 M32-3 Windows 盘符路径两缺陷，tag 重指向 2 次，CI 诊断注解通道固化，见 NOTES）；crates.io 停在 0.8.0，0.9.0/0.10.0 待 Windows（用户执行）。
- M0–M6：核心浏览、多标签、`u` 撤销闭环、选择批量、搜索过滤、配置与 v0.1.0 发布。
- M7–M11：只读归档 VFS、frecency（`pick`/`record`）、图标主题、声明式键位、预览与打开；M11-6 真实终端验证 deferred。
- M12：操作级内联提权（`sudo -A` + `--askpass`）；M12-2 教训固化为 Linux target 检查门禁。
- M13–M14：vifm 对齐增强（DD/tree/cw/:jobs/view）与双栏/标签栏；发布 0.4.0 / 0.5.0。
- M15–M17：用户实测反馈、导航增强、递归搜索与查看器；发布 0.6.0。
- M18–M20：排序与终端集成、SFTP 浏览/配置、远端写与跨 VFS。
- M21：UI/UX 打磨（F1–F9 + E1–E8），273 单测；发布 0.7.0。
- M22：SFTP 安全与远端体验补全（7 项），283 单测；发布 0.8.0。
- M23：frecency 对齐增强与 Pane 模式（12 项），292 单测；0.8.0。
- M24：交互增强与列表规范（9 项），318 单测 + 6 集成；列对齐、自然排序、行可视、计数前缀、命令历史、路径补全、`:compare`、`:jobs`。
- M25：会话持久化、归档创建/校验、异步 git 状态列与 `gi`、frecency 通用化评估；**M25-2 marks/bookmark 由 frecency 实现补齐（2026-11-20）**——`m<char>` 写入 keyword 事件（dir/file topic、`..` 行=当前目录）、`'<char>` 经 jump_to 支持 file 语义、`:bmark`/`:bmarks`/`:bmgo`/`:delbmarks` 命令族（`:delbmarks` 清除 = 空 keyword 事件保留累积分数）、多字符 keyword 搜索高优先级（M23-1 既有）。**M25 批次自此全部完成**；361 单测 + 5 集成。
- AUDIT：评估整改 18 项全部完成（2026-11-20）——pick 只读红线（redb ReadOnlyDatabase）、opener/主题/预览整层接线、app.rs 拆分 `src/app/` 7 模块、CI 门禁增强（clippy all-targets + Linux cross-check）、测试隔离与可移植性整改（含 Store::open 数据目录自动创建）、生产 panic 面清零、glob 统一修 `*x*`、help/README 同步、惰性 compaction 与 per-topic λ 一致性、归档成员/xz 解压上限；357 单测 + 5 集成双环境绿。
- M33：键位模式分层扩展 3 项全部完成（2026-11-20）——M33-1 三层 TOML 解析（ModeLayers）、M33-2 消费接线（visual/view 切换换表；[command] 消费面裁剪见 NOTES）、M33-3 文档收尾；418 单测 + 9 集成。**任务列表（M28–M33）自此全部完成，进入 0.10.0 自动发布。**
- M32：远端健壮性与会话扩展 4 项全部完成（2026-11-20）——M32-1 SFTP 自动重连（is_connection_class + as_any downcast）、M32-2 传输现场 .part（偏移续传裁剪见 NOTES/SPEC）、M32-3 会话持久化扩展（SessionTab.kind + 跳过提示接状态栏）、M32-4 文档收尾；416 单测 + 9 集成。
- M31：文档与验收补齐（2026-11-20）——M31-1～4 完成（README 边界/验收条目/M11-6 清单 6 步/复选框化 137 条）；M31-5 pdf-visual 实测 deferred（本机 rustc 1.95 < 1.97，CI 编译验证持续绿）。
- M29：对比增强 3 项全部完成（2026-11-20）——M29-1 `:compare bycontents`（SHA-256 分块哈希 + 64MB 护栏）、M29-2 dp/do 同步（DiffPut/DiffObtain Action + 可恢复删除 + 操作后重建；`!` 覆盖同步裁剪见 NOTES）、M29-3 文档收尾；399 单测 + 9 集成。
- M28：运维操作补齐 4 项全部完成（2026-11-20）——M28-1 `:link` 符号链接创建（junction 回退；undo_op symlink 感知修复）、M28-2 `:rename` 结构化批量重命名（RenamePreview 预览 + y 应用）、M28-3 `:jobs` 暂停/详情（JobControls/JobProgress）、M28-4 文档收尾；396 单测 + 9 集成；Windows junction 人工验证项随 M11-6 模式保留。
- MISC-1：`rv` 短别名二进制（2026-11-20）——Cargo 双 `[[bin]]` 同 `src/main.rs`（rv `test=false`）、CI release 归档含双二进制、README 三处说明、冒烟测试；385 单测 + 9 集成。**任务列表自此全部完成，进入 0.9.0 自动发布。**
- M27：0.8.0 实测问题与 vifm 视觉对齐 3 项全部完成（2026-11-20）——M27-1 符号链接目录跟随（lstat→path metadata 修正随 M27-3 验证落地）、M27-2 vifm 布局配色（pane_borders=false 默认 + 16 色回退）、M27-3 PDF 前 1–2 页图像可配置（[preview] 表 + 中断提交 3 缺陷修正，见 NOTES）；M27 批次自此全部完成；385 单测 + 8 集成。
- M26：归档创建扩展 5 项全部完成（2026-11-20）——`:archive` 后台作业化（archive_plan/execute_archive_job 分离，对话框携带作业参数）、7z 内建创建（sevenz-rust 0.6）、7z 虚拟浏览（SevenZFs，加密/损坏可读）、外部 CLI 降级（rar/cab/lzh/tar.xz/tar.bz2/tar.zst，PATH 探测 + 输出捕获）、README 归档创建行为表；362 单测 + 5 集成。

## 质量门禁

- 本地：`cargo fmt` → `cargo clippy --all-targets -- -D warnings` → `cargo build` → `cargo test` → `--version` / `--help` 冒烟。
- **当前已知门禁偏差**：Windows 本机不可执行 fuzz 靶编译（需 nightly+Linux）与 aws-lc-sys 交叉构建（AUDIT-9 固化进 ubuntu job）；**Linux 本机已全量绿**（2026-11-23：500 单测（沙箱跳过 2 个 opener 挂起用例）+ fuzz 工作区 `cargo check` + clippy all-targets）。**已闭环**：`cargo check --features pdf-visual` 双本机均可执行（≥ exprim MSRV 1.97）。
- 含 `cfg(unix)` / `cfg(test)` 改动：Windows 本机不编译 cfg(unix) 测试代码——以 CI ubuntu job 或 Linux 开发机全量运行为准（M12-2/M27-3 两度教训）；**fuzz 靶改动须在 Linux/CI 编译验证**（本轮两处编译错误 Windows 门禁天然不可见，教训见 NOTES）。
- 本地 rustc（Arch 1.99.1）的 dead-code 分析比 CI stable（≥1.100）更严——sftp 测试 `backend()` 死函数仅本地 clippy 报错，已删除；版本差异本身不构成门禁分叉，以 CI 结论为准。
- CI：`ubuntu-latest` + `windows-latest` + `macos-latest` 全绿；tag `v*` 触发三 target + aarch64 release 归档。

## 预算与风险

- 控制原则：一轮一任务，只注入相关 SPEC 片段；同一任务 3 轮不过验收即缩小范围并 `deferred`；一轮结束自动进入下一轮，无需人工确认（AGENTS §3）；M41 用户实测缺陷批次按 TASKS 节序先行。
- 主要风险：`pick` 只读红线（结构性保证，回归测试固化）；cfg(unix) 测试代码 Windows 本机不编译——以 CI ubuntu job 与 Linux 开发机全量运行为准（M27-3 连续发现两例潜伏缺陷，见 NOTES）；`pdf-visual` 在 rustc <1.97 的本机不可检查，CI 覆盖。
- 环境：双本机——Windows Server 2016（`x86_64-pc-windows-msvc`；crates.io 凭据所在）+ Linux 开发机（近期会话所在，foot 实测终端，rustup stable 1.100）；其它平台交给 CI（ubuntu-latest / windows-latest）。

## 环境

- 本机：双环境——Windows Server 2016（目标 `x86_64-pc-windows-msvc`；crates.io publish 在此执行）+ Linux 开发机（CachyOS，系统 rust **1.99.1**，**rustup 已不在**——夜间 fuzz 长跑需先装 rustup+nightly；crates.io 与 static.rust-lang.org 直连超时，走用户代理 `socks5://192.168.1.88:15235`；gh 未安装，匿名 GitHub API 可读 run/job/check-run 注解）；foot 终端实测。
- CI：`ubuntu-latest` + `windows-latest` + `macos-latest`（fmt --check / clippy -D warnings / build --locked / test --locked / pdf-visual check / fuzz job / supply-chain job）。
- 发布外循环：`push/tag` → CI 矩阵构建 → 测试 → 归档 → GitHub Release（crates.io 发布沿用 Windows 机器凭据）。

## FIX-7 关闭记录（2026-11-24）

- FIX-7-1…7-4 已完成；双栏父目录导航、焦点键位/命令及用户文档已同步。
- 验收与质量门禁记录见 `docs/ACCEPTANCE.md` FIX-7；本地 HEAD 为当前维护基线。

## 恢复方式

1. 读本文件确认当前阶段与任务。
2. 打开 [TASKS.md](TASKS.md)，取第一个未勾选任务——**当前无可自动执行任务（全部勾选或明确 deferred）**。
3. 读 [AGENTS.md](../AGENTS.md) §3 执行循环。
4. 只读该任务相关的 [SPEC.md](SPEC.md) 片段与 [ACCEPTANCE.md](ACCEPTANCE.md) 条目。
5. 完成后更新本文件与 TASKS，再提交。
