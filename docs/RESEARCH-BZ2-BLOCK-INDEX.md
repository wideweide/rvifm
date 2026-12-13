# RESEARCH — BZ2 block 索引 spike（2026-12-13）

> 范围：只读 `bzip2-rs 0.1.2` 源码，评估 fork 生成 block 索引的可行性。
> 报告部分不修改主程序；用户随后要求落地 v2，实现见 `vendor/bzip2-rs/`
> 与 NOTES「BZ2-BLOCK 实现」。

## 0. 结论（TL;DR）

**建议实现 v2（中等风险，独立批次）**。bzip2 的 block 是自包含的，block 边界可由
48-bit magic 精确定位；fork `bzip2-rs` 记录 block 压缩位偏移 + 未压缩偏移/长度后，
成员读取可从最近 block 恢复，预计把靠后成员的顺序解压（最坏约 30s）降到
≤1 个 block（900KB，约 0.1–0.3s）。首扫仍约 30s，v2 不解决首扫速度。

改动量估计：约 150–250 行生产代码 + 100–150 行测试；不需要重写状态机。
如果维护上不接受长期 fork，可降级 deferred；不建议从零写解码器。

## 1. bzip2-rs 现状

- 版本 0.1.2，纯 Rust，MIT/Apache-2.0，`#![forbid(unsafe_code)]`，源码约 1535 行。
- 公开入口 `DecoderReader` 包装 `Decoder`；`Decoder` 是块级状态机：
  `header_block: Option<(Header, Block)>`、`skip_bits`、`in_buf`、`eof`。
- `Block` 持有块内全部状态：BWT `tt`、RLE 计数、CRC；块解码结束即丢弃，
  下一块重新 `Block::new(header)`。
- `Block::read` 先读 48-bit magic：`0x314159265359`（块）或
  `0x177245385090`（流结束）；块头后读 CRC/randomised/origPtr/Huffman 表，
  再 BWT 反变换 + MTF + RLE。块之间没有共享解码状态（流头 `BZhN` 例外）。
- `BitReader::position()` 已是公开方法；块起点是 bit 对齐（不保证 byte 对齐）。
- 现有实现不支持从任意 block 启动，也没有公开 block 偏移/长度。

## 2. 四问回答

### Q1. 解码器状态能否从 block 边界恢复？需要重置什么？

**能**。每个 bzip2 block 自包含：Huffman 表、BWT 块、CRC 都在块头/块内；块之间
只有流头 `BZhN`（块大小）共享，且不参与块数据解码。恢复时：

1. 用已记录的 `BZhN` 构造 `Header`；
2. `Block::new(header)`（清空 `tt`/`pre_rle_used`/`t_pos`/`last_byte`/
   `byte_repeats`/`repeats`/`hasher`/`expected_crc`）；
3. `Decoder` 的 `in_buf` 从块起始 byte 开始，`skip_bits = 32 + (start_bit % 8)`
   （前置 4 字节 `BZhN` 后再跳过块内 bit 偏移）；`eof=false`；
4. 读取到目标字节数后停止（不需要流末尾 CRC；现有实现本身也未校验流 CRC）。

注意：`randomised` 块被 bzip2-rs 直接拒绝；索引路径保持同样限制，失败回退全扫。

### Q2. 如何准确定位 block 边界？

- 块起点 magic 固定 48 bit：`0x314159265359`；结束 magic `0x177245385090`。
- 正常解码时不需要扫描猜测：`Block::read` 在块循环内读取 magic，此时
  `BitReader::position()` 是块头相对 `in_buf` 的 bit 位置。给 `Decoder` 增加
  一个累计量 `stream_bytes_base`（`in_buf` 已丢弃的字节数）即可得到绝对
  `comp_bit_start = stream_bytes_base*8 + reader.position() - 48`。
- 同时维护 `decompressed_total`（`read` 返回的字节累加），得到
  `uncomp_start`；一块结束（下一次 magic 或块状态回到 NotReady）时得到
  `uncomp_len`。记录 `[comp_bit_start, next_comp_bit_start)` 与
  `[uncomp_start, uncomp_start+len)`，用块 CRC 校验。
- 不需要 `bzip2recover` 式盲扫；只有损坏/截断流才需要 magic 扫描兜底。

### Q3. fork 的改动量与形态

| 文件/结构 | 改动 |
|---|---|
| `decoder/mod.rs` | `Decoder` 增加 `stream_bytes_base`、`decompressed_total`、`blocks: Vec<BlockSpan>`；块开始时记录 start，块完成时闭合；公开 `block_index()` |
| `decoder/mod.rs` | 新增 `Decoder::from_block(header: Header, bytes: &[u8], bit_offset: usize)`（或等价 `resume_at`），复用现有 `Block::read` |
| `block/mod.rs` | 暴露块起止位/块解码长度（或由 Decoder 在 magic 处读取 `BitReader::position`，Block 只加 getter） |
| `lib.rs` | 导出 `BlockSpan`（`comp_bit_start`, `uncomp_start`, `uncomp_len`, `crc`） |
| 测试 | 用 fixture 校验全量解码输出一致；从每个 block 起点恢复并解码，拼接结果等于全量；损坏块回退 |

预计 **150–250 行生产代码 + 100–150 行测试**，不触碰 Huffman/BWT/MTF 算法本身，
状态机结构不变，只加旁路记录与 resume 入口。

### Q4. fork / vendor / 上游合并策略

- **vendor 到仓库**（如 `src/archive/bz2_rs/` 或 `third_party/bzip2-rs/`）优于
  在 Cargo.toml 引 fork 仓库：满足“不引入新 crate”，构建可复现，无需外部 Git。
- 保留 `LICENSE-APACHE` / `LICENSE-MIT` 与上游版本号；新增 `PATCHES.md` 记录
  rvifm 的 patch（block index/resume），标明基于 `bzip2-rs 0.1.2`。
- 上游合并：优先向上游提 PR（block index API 对上游也有价值）；若上游不活跃/
  不接受，保持 vendor，升级时重新应用 patch 并跑“全量解码 + 逐 block 恢复”
  对照测试。上游版本锁定在 `Cargo.toml`/vendor 头注释，升级单独提交。

## 3. 与 v1 的关系

- v1（已实现）：`.bz2list` 持久化成员表 + 未压缩偏移，二次打开秒开；读取仍顺序。
- v2：在同一索引文件追加 block 表（或独立 `.bz2blocks`），读取从最近 block 恢复；
  首扫仍一次性遍历，不增加遍历次数。索引大小约 `259 × 32B ≈ 8KB`。
- v3：并行 block 解码保持 deferred；只有 v2 落地后才值得评估。

## 4. 风险与回退

- 块位偏移/恢复实现错误 → 输出 CRC 不匹配；v2 读取失败必须回退顺序解压并记录日志。
- 多流拼接/randomised/损坏归档 → 回退现有全扫；不 panic。
- fork 维护成本 → 改动集中在 Decoder 旁路，算法零改动；vendor 补丁可审阅。
- 首扫仍 ~30s；README/GUIDE 不得把 v2 宣传成“首次变快”。
- 实测上游 bzip2-rs 0.1.2 对“压缩块略大于 max_blocksize 的不可压缩流”会在扫描时报
  `huffman bitstream truncated`（原始 crate 复现，与 fork 无关）；这类流回退顺序解压，
  不落 block 表。多 block 可压缩流已覆盖恢复一致性测试。
