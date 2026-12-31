# LIST-CONTRACT — 列表类视图共享交互语义

> 本文件定义 rvifm 所有**列表类视图**共享的光标导航、Visual 选择、标记、删除等交互语义。
> 各功能契约（SEARCH / COMMAND / VIEW / STATUSLINE）不再重复写这些规则，
> 只引用本文并说明自身的视图特定覆盖层行为（如 grep 只读、`:replace` 流程）。

## 1. 适用范围

以下视图是"列表"，遵循本文全部规则（除非明确标注例外）：

| 视图 | 入口 | 例外（不遵循的规则） |
|---|---|---|
| 目录列表 | Normal 模式默认态 | 无 |
| frecency 面板 | `o` | 无（与目录列表完全对齐） |
| 搜索结果列表 | `O` / `:find` | `:grep` 只读（§6 约束）；折叠层级仅 grep 有 |
| 命令补全候选列表 | `:` 后输入 | 外部命令可删除，内置命令只读（COMMAND-CONTRACT §5） |
| 命令补全历史列表 | `:` 无参数时 | 外部命令可删除，内置命令只读 |

**非列表视图**：查看区（S2'/S3'，VIEW-CONTRACT）、`JumpSelect` 跳转选择器、tutor、确认框、帮助页——不适用本文。

## 2. 光标导航（§2.1）

### 2.1 基础导航

| 按键 | 行为 |
|---|---|
| `j` / `↓` | 光标下移 1 项；对侧预览跟随 |
| `k` / `↑` | 光标上移 1 项；对侧预览跟随 |
| `gg`（两键序列） | 光标跳首项（index = 0）；滚动位置重置 |
| `G`（无数字前缀） | 光标跳末项（index = len-1）；滚动到底 |
| `Ctrl-d` | 半页下移（对齐目录列表，U10） |
| `Ctrl-u` | 半页上移（对齐目录列表，U10） |

### 2.2 数字前缀（统一语义，FIX-COUNT）

**数字前缀的含义是"跳到第 N 项"**，不是"重复 N 次操作"（§2.3 例外）。

| 按键序列 | 行为 |
|---|---|
| `Ngg`（两键序列，第一键 g 挂起 pending 并存 count） | 光标跳第 **N** 项（1-based，index = N-1） |
| `NG`（G 直接消费 count，无两键序列） | 光标跳第 **N** 项（1-based） |
| `Nj` | 光标下移 **N** 项 |
| `Nk` | 光标上移 **N** 项 |

**边界行为**（U02）：N 超出列表长度时，光标跳到末项（或首项，Nk 超界），状态栏中段追加临时提示 `跳至边界: 第 N 项不存在`，按 MSG-TTL（STATUSLINE-CONTRACT §5）约 3 秒后直接清空，或被下一次提示覆盖/焦点与标签切换清除。

**视口规则**（NUM-JUMP）：`NG`/`Ngg` 只移动光标，滚动偏移由 sticky 视口同步决定——光标仍在视口内时列表不滚动，不得把第 N 项顶到首行。

**各视图实现方式**（落地规则，统一口径）：
- **目录列表**：`Action::ToTop` 分支消费 count（`execute_action`）；`G` 键在 `handle_key` 的 `KeyCode::Char('G')` 分支消费 count；左右 pane 焦点分派对称；`NG` 不再写 `scroll = cursor`。
- **搜索结果**：`LiveFindState.g_pending: Option<usize>` 存第一键 g 的 count；第二键 g 消费（`j/k/G/gg` 均支持 count）。
- **frecency 面板**：`FrecencyPane.g_pending: Option<usize>` 同上；`j/k/G/gg` 均支持 count。
- **命令补全**：`CmdComp.g_pending: Option<usize>` 同上。
- **查看器（PreviewNav）**：`ViewerState.g_pending: Option<usize>` 同上（跳第 N 行；`NG` 同）。

## 3. Visual 选择（§3.1）

## 3. Visual 选择（§3.1）

### 3.1 基础 Visual 语义

**Visual 是"锚点 + 范围"模型**（Vim 语义）：

- 按 `v` 进入 Visual：当前行是"锚点"（anchor，不移动），光标继续停在该行
- 按 `j/k` 移动光标：**扩展/收缩选区**（范围 = min(anchor, cursor)…max(anchor, cursor)）
- 再按 `v` 或 `Esc` 退出 Visual：清空选区；**tags 不清**（Vim 语义）

**visual_cursor / visual_selected 双 token**（design-tokens.md C02）：
- 选区起点锚点行：`visual_cursor`（独立 token，跨视图一致）
- 选区扩展范围内的所有行：`visual_selected`（独立 token，跨视图一致）
- 起点行同时渲染两种样式时只渲染 `visual_selected`（光标停在起点行时额外用 `visual_cursor` 高亮 cursor position + visual range 起点重叠）

**状态栏反馈**（STATUSLINE-CONTRACT §4.7b / §5 / SEARCH-CONTRACT §4.7b）：
- Visual 中：badge 模式名追加 "VISUAL"；中段 `已选中 N 个文件`，N 随 j/k 实时更新
- 退出 Visual：badge 恢复非 Visual 模式名；中段 `已选中` 消失

### 3.2 Visual 下的扩展（§3.2，U04/U06）

| 按键 | 行为 |
|---|---|
| `Nj` | 一次扩展/收缩 **N** 项（Vim 语义） |
| `Nk` | 一次扩展/收缩 **N** 项（Vim 语义） |
| `Ctrl-d` | 半页扩展选区（对齐目录列表 Visual，U10） |
| `Ctrl-u` | 半页收缩选区（对齐目录列表 Visual，U10） |
| `gg`（Visual 态） | 光标跳首项，选区扩展/收缩为 anchor 到首项 |
| `G`（Visual 态） | 光标跳末项，选区扩展/收缩为 anchor 到末项 |
| `NG`（Visual 态） | 光标跳第 N 项，选区扩展/收缩为 anchor 到第 N 项 |

### 3.3 Tab 切焦点保留选区（§3.3，U05）

Visual 态（S3 / Visual）按 `Tab` 切到 S3'（查看区焦点）：
- **Visual 选区完整保留**；Tab 切回列表后继续扩展/收缩

### 3.4 S2'/S3' 查看期间预览停响（§3.4，U07）

焦点在查看区（S2'/S3'）期间：
- 结果列表的光标位置、Visual 选区、tags **保留但不触发预览自动跟随**（防止查看文本时光标乱跳干扰）
- 按 Tab 切回列表（S2）后，恢复预览跟随（当前光标位置立即触发一次预览加载）

### 3.5 临时状态重置（§3.5，U09）

Visual 选区、tags、count/g_pending 等均为**本次视图临时状态**：
- 重新搜索（S1 回车重扫）或退出视图（Esc/Ctrl-C）后自动重置
- 不跨搜索会话保留
- **SA1-FOLLOWUP-1 对齐**：目录列表、`o`/frecency 面板、`O`/`:find` S2 的 Normal `Esc` 统一为两段式——存在 Visual 选区或 tags 时第一下 `Esc` 清空当前视图 visual/tags（留在视图，状态栏选中/标记提示消失），再按 `Esc` 才关闭/退出；`o` 面板关闭路径（Esc/Enter/l/鼠标两击）与新开面板均清零全局 `state.frecency_tags`，避免跨会话残留多选状态。Visual 态 `v`/`Esc` 仅清 Visual 范围、不清已提交 tags（§3.1 不变）。

## 4. t 标记（§4.1）

**t 有两种行为**（与目录列表/搜索视图/命令补全对齐）：

| 前置状态 | 按键 | 行为 |
|---|---|---|
| Normal 态（无 Visual），光标在未标记项 | `t` | 标记该项（toggle 为已标记）；状态栏中段追加 `已标记 1 项` |
| Normal 态（无 Visual），光标在已标记项 | `t` | 取消标记；状态栏中段移除 |
| Visual 态（有选区） | `t` | **退出 Visual**；选区范围提交为 tags（与已有的 tags 合并去重）；状态栏中段追加 `已标记 N 项`；badge 恢复非 Visual 模式名 |

**t 不移动光标**（vifm 语义）。命令补全候选列表的 Visual `t` 例外（保持 S3、整段翻转 tags）见 §8。

## 5. J/K 连续选择（§5.1）

| 按键 | 行为 |
|---|---|
| `J` | 连续标记当前及下一条（tags，可累加）；光标下移 |
| `K` | 连续标记当前及上一条（tags，可累加）；光标上移 |

J/K 直接把途经条目加入 **tags 标记集合**（与 `t` 同属选中列表）；2026-12-10 勘误——此前契约误写为「隐式 Visual」，代码与用户对齐为「J/K = 标记」。

## 6. 复制（§6.1；YANK-ALIGN 对齐 vifm）

| 按键 | 行为 |
|---|---|
| `yy`（Normal 态） | 复制当前条目（Visual/tags 时为选集）到 **rvifm 内部 yank 缓冲**，供 `p`/`P` 粘贴；**不移动光标**（U11）。Visual 态顺带写系统剪贴板 |
| `yy`（Visual 态） | 复制 Visual 选区所有条目，每行一条到内部 yank 缓冲；**不移动光标** |
| `yn` | 复制**文件名**（每行一条）到系统剪贴板 |
| `yf` | 复制**全路径**（每行一条）到系统剪贴板 |
| `yc` | 复制**文件对象**到系统剪贴板（`text/uri-list`），供其它文件管理器右键/ctrl-v 粘贴文件本体 |
| `yC` | 复制**文件内容**（原 yc 语义保留；目录复制条目清单） |

四项均支持数字前缀 `N`（取光标起 N 条），与 Visual/tags 选集同源（对齐 vifmrc 的 `yc`/`yf`/`yn` 与 `v`/`t` 多选）。

**SELECT-UNION 选集口径（2026-12-10）**：Visual 选区与 tags 标记**并集**（去重，Visual 在前）视为选中列表——`d` 删除、`yy` 内部 yank、`yn`/`yf`/`yc`/`yC` 全部按此并集执行；两者皆空时取光标起 N 条。Visual 态下 `y` 落入两键序列分发（不再直接拦截），故 `yn`/`yf`/`yc`/`yC`/`yy` 在 Visual 态同样生效；Visual 态 `yy` 顺带写系统剪贴板。

**复制的标的**由各功能契约定义：
- 目录列表：`yy` = 选中文件路径；`yn`/`yf` = 名称/全路径；`yc` = 文件对象；`yC` = 内容
- frecency：`yy` = 书签路径；`yn`/`yf`/`yc` 与目录列表同语义
- `:find`/`O`：`yy` = 命中文件路径（grep 展开时 = 匹配行文本）；`yn`/`yf`/`yc` 同上
- `:grep`：折叠时 `yy` 复制文件路径、展开时复制匹配行文本
- 命令补全：命令候选/历史行的完整命令文本

## 7. 删除光标定位（§7.1，LIST-CURSOR-1）

适用于所有列表类 Normal 模式可写的视图（目录列表、frecency、`:find`/`O`、命令补全外部命令）。grep 只读不适用。

| 操作 | 光标定位 |
|---|---|
| 单个删除（`dd`） | 被删除条目的下一个条目；若下方无条目，定位到上方第一个条目 |
| 批量删除（tags / Visual 选区 → `d`） | 被删除区块之后的下一个条目；若下方无条目，定位到上方第一个条目 |
| 粘贴 | 被粘贴的第一个条目 |

**批量删除一次撤销全部**（U11）：tags/Visual 合并后的批量删除产生**一条撤销记录**，`u` 一次恢复全部被删文件；不做"每删一个一条"的拆批撤销。

详细确认对话框 overlay 行为见 SEARCH-CONTRACT §4.7c。

## 8. 例外：各视图可覆盖的规则

| 视图 | 覆盖的规则 |
|---|---|
| `:grep` 结果 | §3 Visual（grep 不折叠时屏蔽 v/t/J/K；折叠模式下正常）；§6 删除（grep 只读，`d/dd/D` 提示只读） |
| 命令补全内置命令 | §7 删除（内置命令禁止删除） |
| JumpSelect 跳转选择器 | 全文不适用——JumpSelect 是两键跳转，不是浏览列表 |
| 查看区（S2'/S3'） | §3 Visual（改用 PreviewNav 的文本选区，不产出 tags/视觉标记） |
| 命令补全候选列表 | §4 Visual `t`：S3 下 `t` 整段翻转 tags 且保留 Visual（不退出 S3；实现见 COMMAND-CONTRACT §3.4 与回归 `contract4_toggle_tags_visual_range`） |

## 9. 与其它契约的关系

- **SEARCH-CONTRACT.md**：搜索结果视图的 S1/S2/S3/S2'/S3' 状态转换、`:find` vs `:grep` 差异、grep 折叠层级、`:replace` 例外；交互语义引用本文。
- **COMMAND-CONTRACT.md**：命令模式 S1/S2/S3/S4 状态转换、内部/外部命令差异、`:replace` 交互；交互语义引用本文。
- **VIEW-CONTRACT.md**：查看区 S0/S1/S2/S3 状态、图片策略、`:replace` 例外；光标定位语义引用本文 §7（LIST-CURSOR-1）。
- **STATUSLINE-CONTRACT.md**：状态栏布局、模式名映射；Visual/t 的渲染语义引用本文 §3/§4。
- **design-tokens.md**：`visual_cursor` / `visual_selected` / `selected_row_style` 三个视觉 token 定义（C02）；本文只引用，不重复定义样式。
- **SPEC.md**：列表类交互的 MUST 边界。
- **NOTES.md**：Vim 语义对齐决策、数字前缀"跳第 N 项而非重复 N 次"的理由、双 token 视觉选择的设计理由。


## 10. UX-FIX-1219 列表配色与删除同步补充（2026-12-19）

- **结果/选择器配色**：frecency 面板、外部 frecency 选择器、`O`/`:find` 结果与 `:grep` 文件组名的路径按目录列表同源 `FileTypeClass`/`filetype_style` 着色；选中/反显行不叠前景色；查询命中黄底黑字、未命中保留类型色（详见 FRECENCY-CONTRACT §9、SEARCH-CONTRACT §4.7）。
- **删除同步 frecency**：目录列表/搜索结果/frecency 面板对物理文件或目录执行 `dd`/`DD`/批量删除成功后，同步移除 frecency 中对应 `dir`/`file` 记录（目录递归子树，保留 `cmd`）；`u` 恢复删除成功时恢复被移除记录；删除失败不误删。契约细节见 FRECENCY-CONTRACT §9。
- **鼠标滚轮**：按指针所在区域滚动（列表所在栏/预览区），区域外回退焦点区域；详见 VIEW-CONTRACT §11。
