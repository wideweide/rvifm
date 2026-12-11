# AI-COST-CASE
222
> 本文记录 rvifm 开发过程中的大模型 token 消耗，作为“AI 辅助开发大型 Rust 项目”的成本案例。
> 数据为估算与回忆，非精确账单；仅用于量级参考，不构成对任何模型的评价。

## 预估 vs 实际

| 阶段 | 预估 | 实际（至少） | 偏差 |
|---|---|---|---|
| 0.1.0 之前（M0–M6 核心闭环） | 1 亿 | 未单独统计 | — |
| 至 1.0.0（M0–M40 + AUDIT） | 1 亿 | **约 30 亿** | **约 30 倍** |

“1 亿”的预估基于“以官方文档为规格、允许简化”的路径，假设代码生成和调试各占一半。仅到 1.0.0 就已严重超出预估；1.0 之后没有逐阶段仔细统计，只在下方按模型/额度做零散记录。实际消耗远超预估，主要来自以下几个方面。

## 偏差来源

**① 需求描述的反复校对**
早期为了“把免费额度用满”而铺任务量，导致需求描述偏粗。后续用 DeepSeek 网页版校对、补全边界条件，这部分往返本身消耗了大量 token，且没有计入最初的预估。

**② 文档漂移的修复成本**
进度信息分散在多个 harness 文档中，漂移后需要多轮审计和修正。DeepSeek、千问、GLM 各自审计过一轮，每次审计都是一次完整的文档读取 + 比对 + 修改循环。

**③ 测试与验收的往返**
功能增多后，人工验收清单的生成、执行、反馈、修复形成长循环。测试失败后的定位和修复，往往比首次实现更耗 token。

**④ 平台特定代码的 CI 往返**
Windows 本地 clippy 看不到 `#[cfg(unix)]` 路径，问题在 CI 的 Linux job 才暴露。这类“本地绿、CI 红”的往返，每次都要重新读取错误、定位、修复、推送。

**⑤ 模型切换与上下文重建**
免费额度到期后的模型切换，需要重新建立项目上下文，这部分成本在预估中完全没有体现。

## 对“AI 辅助开发”的启示

- **“1 亿 token 能写完一个中型项目”是一个过于乐观的量级**。对于 10 万行级别的 Rust 项目，即使有完整的 harness 文档，实际消耗也可能在 10 亿–30 亿量级。
- **需求校对的投入应该前置**。早期把边界条件写清楚，比后期反复修复便宜得多。
- **文档职责必须单一**。进度锚点只保留一个，其余文档引用而非复制，能显著降低漂移修复成本。
- **CI 的跨平台覆盖要尽早**。本地看不到的代码路径，最终都会在 CI 上以“返工”的形式收费。

## 数据说明

本文的 token 数为量级估算，基于对话轮次、文档规模、代码增量的回忆统计，未接入精确的 API 账单。如果后续引入自动化的 token 记录机制，会更新此表。1.0 之后各阶段未做系统统计，下方记录精度更低，仅供量级参考。

## GLM

### GLM 5.3 Flash（ZCode）1.0版 约30亿

0.0.0 → 1.0.0 的主体开发阶段；上表“至 1.0.0 约 30 亿”的消耗主要发生在这里。

### GLM 5.4 :replace 交互式替换 2亿

领取周末免费额度
- 对应提交id，基本完成核心功能：commit dd1db93738d6cc51ce13dd8363d2562cb2882b08～commit 793e0110620c0c0ff0c3485fc94d2e51b1952c3f
- 核心功能：对当前列表中的文件进行可视化替换，操作模式基本对齐vim

## 天翼星辰 Xing4.1 Preview

免费领取了 10 亿 token 额度。

### 续轮执行序列任务及 bug 修复（约 6990.87 万 token）

- CI-FLAKY: ci.yml 加 nick-fields/retry 自动重跑 + 12-02 红灯根因确认非 flaky 为 macOS CJK 画布 bug
- QUEUE-WORKER: 修复远端粘贴 queue=true 入队永不执行的静默 bug + 明确同步路径
- DOC-METRICS-EXT: R16 增 STATE 测试计数与 doc_metrics 一致性校验
- GI-MIGRATE: GUIDE 补 gi/lazygit/gitui 推荐配置与操作对照表
- NOTES: 记录 git 松散对象损坏与处置
- SORT-PREFETCH: lazy 模式 :sort 挂起排序 + 后台分块补齐元数据，完成自动应用并展示进度提示
- BENCH-PR: bench 门禁扩到 PR 标签触发（label bench / nightly / dispatch）
- THUMB-GRID: 缩略图网格模式（:thumbs 进入，解码/编码与单图预览同源）
- FTP-WEBDAV: FTP/WebDAV 远端支持（纯 std，复用 RemoteFs）

## trae（模型自动）

### FIX: 粘贴光标定位三重修复（使用 105 积分）

LIST-CURSOR-3/4/5 — 粘贴后光标未定位的三重根因修复：
1. dispatch_right_pane swap 列表补 pending_focus_name（焦点在右栏时 p 粘贴，pending 被写入左栏槽位且 swap 不回，导致右栏永远 pending=None）
2. refresh_on_fs_change 删掉冗余 cur_name 回退（与 Tab/Pane::refresh 内部 keep_name 完全冗余，但在 pending 被消费后覆盖正确光标定位）
3. pending_focus_name 消费后清 on_parent_row 标志（粘贴前光标在 ../ 时 on_parent_row=true，光标虽已正确移到被粘贴条目但渲染仍显示 ../；Tab::refresh + Pane::refresh + drain_dir_loads 三处同步修复）
