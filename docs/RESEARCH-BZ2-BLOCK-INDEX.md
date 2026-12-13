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

## 5. 并行解码可行性（BZ2-PAR-1，2026-12-13）

> 范围：只读 fork 源码，回答「fork 内并行是否可行 / 改动范围 / 阻塞点」。本轮不改主程序。
> 结论先行：**低成本可行**，但靠「每 block 一个 `new_at` 解码器 + rayon 组合」实现，
> **不重构 `Decoder` 状态机**；新增的主要工作是首扫前的 block 边界预扫描。

### 5.1 0.1.2 是否已有并行路径：没有

- `vendor/bzip2-rs/Cargo.toml`：依赖仅 `crc32fast` + `tinyvec`；`features` 只有
  `default` / `nightly` / `rustc_1_37` / `rustc_1_40` / `rustc_1_51`（优化档），**无 rayon、无并行 feature**。
- 全仓 grep `rayon|par_iter|std::thread|spawn|scope|Mutex|Arc|Send|Sync|crossbeam` 在
  `vendor/bzip2-rs/` 零命中。
- `decoder/mod.rs:70-86`：`Decoder` 是**单块在飞**状态机——`header_block: Option<(Header, Block)>`
  一次只持一个 `Block`，外加 `skip_bits` / `in_buf` / `eof`；fork 的旁路字段
  `stream_discarded_bits` / `decompressed_total` / `pending_block` / `blocks` 也全部是单流累计量。
- `decoder/reader.rs:31-35`：`DecoderReader<R>` 包**一个** `Read`；`Read::read`（:73-101）
  是单流顺序循环。没有任何多线程解码路径。

### 5.2 bzip2 block 是否可独立解码：可以（已被 fork 自己证明）

- 背景见 §1/§2 Q1：block 自包含 Huffman 表、BWT 块、CRC；块间仅共享流头 `BZhN`，
  且不参与块数据解码；`randomised` 块被拒绝（索引路径同样限制）。
- 实证：fork 的 `Decoder::new_at`（`decoder/mod.rs:145-151`）以 `Header` + `bit_offset`
  恢复到块起点，`DecoderReader::new_at`（`reader.rs:49-55`）从字节流该点恢复；
  主程序 `TarFs::read_block_indexed`（`archive.rs:793-806`）用它从任意块读取成员；
  回归 `bz2_block_index_reads_like_sequential`（`archive.rs:1609`）与
  `bz2_multi_block_indexed_read_matches_sequential`（`archive.rs:1562`）已证明
  「逐块恢复 == 顺序解压」。**BWT/Huffman/MTF 块独立成立**，无需改算法。

### 5.3 状态机是否支持「多 block 并行 + 有序输出」：原状态机不支持，但无需改它

- 单个 `Decoder` 实例**不能**并行解多块：它的 `in_buf` 会被 drain、`skip_bits` 前移、
  `blocks` 追加都是单流顺序语义；直接并发写同一实例必然数据竞争。
- 但**不需要让一个 `Decoder` 并行**：`new_at` 已提供「从块边界造一个全新独立解码器」的入口。
  并行形态 = 每个 block 一个 `DecoderReader::new_at`（各自持有独立的 `File` 句柄与解码器
  状态，seek 到 `comp_bit_start / 8`），用 rayon `par_iter` 并发跑，每个 worker 只读
  `uncomp_len` 字节，最后按 block 索引顺序拼接。各实例零共享可变状态，**不触碰 Huffman/BWT/MTF**，
  也不改 `Decoder` 结构。这正是 BZ2-PAR-2 方案 A 的实现基础。
- 因此 BZ2-PAR-1 未触发 goal 中「需重构解码器状态机 → spike 退化为只测理论并行度」的分支；
  方案 A 可以做真实并行测量。

### 5.4 BlockSpan 记录在并模式下如何与顺序解码一致

- 顺序模式下 `comp_bit_start/comp_bit_end` 来自 magic 处的 `BitReader::position()`
  （`decoder/mod.rs:252-265`），`uncomp_start` 为累计已解压字节，`uncomp_len` 为块产出字节
  （:267-279）；`close_block()`（:160-169）收尾 tar 提前停止的最后一块。
- 并模式要保持**同一套边界、同一次遍历的语义**，条件是：
  1. **边界集相同**：并行的每个 worker 起点必须是顺序解码观察到的同一组 magic 位偏移
     （首扫需先做一次 bit 级 magic 扫描，或复用顺序遍产出的 `.bz2blocks`；两者必须得到同一集合）。
  2. **span 由边界推导**：`comp_bit_start[i] = boundary[i]`、`comp_bit_end[i] = boundary[i+1]`、
     `uncomp_start[i] = Σ uncomp_len[<i]`、`uncomp_len[i] = worker 实际产出字节`；不得让 worker
     各自 `push` 到共享 `Vec`（乱序），应在主线程按索引归并。
  3. **`close_block` 语义不变**：worker 读完本块 `uncomp_len` 字节即停，`close_block()` 仍只用于
     tar 结束标记处的收尾；不得在 worker 内改变 `pending_block` 的闭合规则。
  4. **不变量测试 continua**：`bz2_block_index_reads_like_sequential` /
     `bz2_multi_block_indexed_read_matches_sequential` 必须继续通过；并行实现需额外断言
     「并行拼接输出哈希 == 顺序全量输出哈希」，否则回退顺序解压。

### 5.5 改动范围与预计行数（低成本可行）

| 工作项 | 形态 | 预计行数 |
|---|---|---|
| 边界预扫描（首扫并行必需） | bit 级 magic `0x314159265359` 扫描 + CRC 校验 + 收集绝对位偏移；新增独立函数，不改 fork 算法 | 50–80 |
| 每块并行解码 | rayon `par_iter` + 每 worker 一个 `DecoderReader::new_at` + 独立 `File` seek + 读 `uncomp_len` 字节 | 60–100 |
| 有序归并 + 成员表/span 写入 | 按索引拼接输出、喂 `tar::Archive` 建成员表、推导 `BlockSpan` 落 `.bz2list`/`.bz2blocks` | 40–70 |
| 依赖 | `rayon`（MIT OR Apache-2.0），正式依赖 +1 crate | — |
| fork 本身 | **零改动**（`new_at`/`close_block`/`block_index` 已够用）；若改状态机反而放大风险，不采用 | 0 |

生产化合计约 **150–250 行**，与 §1 v2 同量级；**不引入 C、不改 fork 算法**。
不采用「在一个 `Decoder` 内并行多块」的方案（需拆 `header_block`/`in_buf` 状态 + 输出重排缓冲，
风险与内存翻倍，正是 v3 当初 deferred 的理由）。

### 5.6 阻塞点（若不走组合方案）

- **首扫边界发现**：`.bz2blocks` 是顺序遍的副产物；并行首扫必须先知道块边界才能 resume。
  若不做 bit 级 magic 预扫描（约 50–80 行，需处理位对齐与假阳性 CRC 校验），并行首扫无从下手
  ——这是唯一新增的实质工作，也是 lbzip2 用 `block_scan` 解决的同一问题。
- **上游不可压缩块限制**：`huffman bitstream truncated` 的块在并模式下同样失败，必须单块回退顺序解压。
- **内存**：并行持有 N 个块的 BWT 状态 + 233MB 输出归并；8 核 / 23GB 机器可承受，窄内存机器需限并发。
- **块恢复 == 顺序解压不变量**：任何并行实现都必须保持上述回归测试通过，否则不得上线。

**结论**：fork 内**低成本可行**（组合方案，约 150–250 行 + `rayon`，零算法改动）；
主要新增工作是首扫边界预扫描；无「必须重构状态机」的阻塞点。是否提前 v3 取决于 BZ2-PAR-2
的实测收益，本轮不实现。

## 6. 首扫加速 spike：fork 并行 vs 替代方案（BZ2-PAR-2，2026-12-13）

> Spike 代码 `examples/bz2_par_spike.rs`（dev-dep `rayon`/`lbzip2`，不进默认构建）。
> 重复：`cargo run --release --example bz2_par_spike -- all --runs 3`。
> 原始输出留存于本机 `/tmp/opencode/bz2_par_spike_final.txt`（非仓库事实源，数字已固化于此）。

### 6.1 测量条件（同一硬件、同一文件、同一口径）

| 项 | 值 |
|---|---|
| 硬件 | Linux x86_64，8 vCPU，23 GiB 内存；无其它负载 |
| 工具链 | rustc/cargo 1.100.1，`--release`，`rayon 1.12.0`，`lbzip2 0.5.13` |
| 样本 | `/mnt/shared-data/dlt/Downloads/firefox-88.0.1.tar.bz2`，75,637,451 B，BZh9，254 个真实 block，解压后 232,990,720 B，sha256 `c6c72206…`（历史 72MB 同一文件） |
| 口径 | **热缓存**：每方案 1 次预热 + 3 次采样取中位数；三方案均从同一文件全量解压，不建 tar 成员表（tar 解析为 ~ms 级、三方案同口径略去） |
| 正确性 | 三方案输出 FNV-1a 哈希一致（`907438f69a0c606a`）、字节数一致；`matches_C=true` |

**重要口径说明**：历史文档中的「首扫约 30s」来自另一台 Windows Server 2016 机器；
本 spike 在同一台 Linux 机器上测得基线约 7.2s。**不跨环境拼接数字**——下表仅用于本机的
三方案横向对比（A/B/C 全部本机同样本），不把 7.2s 与 30s 直接相除。

### 6.2 三方案首扫耗时对比（本机）

| 方案 | 实现 | 耗时（ms） | 相对 C | 输出一致 |
|---|---|---:|---:|---|
| **C 基线** | 现有 fork 单线程 `DecoderReader::read_to_end` | **7179** | 1.00× | 基准 |
| scan | bit 级 magic 边界预扫描（方案 A 的前置） | 770 | — | 254 边界与 fork 索引**完全一致**（missing=0/extra=0） |
| **A 并行** | fork `new_at` 每 block 一个解码器 + rayon；`解码 1852 + 预扫 770` | **2622** | **2.74×** | ✓ |
| B 单线程 | `lbzip2::stream::decompress` | 5278 | 1.36× | ✓ |
| **B 并行** | `lbzip2::parallel::decompress_parallel_capped`（8 线程） | **3059** | **2.35×** | ✓ |

读数：
- **方案 A 在本机最快**（2622ms），即使把边界预扫描的 770ms 计入，仍比 C 快 2.74×；
  比 lbzip2 并行（3059ms）还快约 14%。
- lbzip2 单线程（5278ms）比 fork 单线程（7179ms）快约 26%——替代解码器确实更快，但**并行收益
  两者相近**，且 lbzip2 并行未超过 fork 组合并行。
- 方案 A 的每个 worker 走的是主程序现有 `TarFs::read_block_indexed` 生产路径
  （`File::seek` + `DecoderReader::new_at` + `read_exact(uncomp_len)`），未改 fork 算法/状态机；
  预扫描得到的 254 个边界与 fork 顺序索引的真实 block 起点逐位相等，验证了 §5.4 的
  「同一套边界」前提。

### 6.3 方案 B（lbzip2）替换成本评估

API 承载 `BlockSpan` / `new_at` / `close_block` 语义的能力（读 `lbzip2 0.5.13` 源码）：

| 需求 | lbzip2 能力 | 差距 |
|---|---|---|
| 块边界 / `comp_bit_start·end` | `block_scan::find_all_blocks(_parallel)` → `BlockBoundary { bit_offset }` | 只有 bit 偏移；EOS 终点需另扫 `FINAL_MAGIC`，可推导，成本低 |
| 从块边界恢复解码（≈`new_at`） | `block::decode_block(&mut BitReader, max_blocksize)` / `decode_block_into` | 需自建 `BitReader`（`&[u8]`，**要求整文件常驻内存/mmap**），无 fork 的 `Read`-based `DecoderReader::new_at(File)` 流式随机读 |
| `uncomp_start` / `uncomp_len` | `decode_block_into` 返回写入前偏移 `(start, crc)`，可由 `out.len()-start` 推出 | 并行入口 `decompress_parallel*` 只返回**整段** Vec，不暴露逐块偏移；须自己逐块调低层 API 才能记录 span |
| 块 CRC | 低层 `decode_block` 返回 per-block CRC | 可记录；与 fork 既有 CRC 字段语义一致 |
| `close_block`（tar 提前停止） | lbzip2 按显式边界逐块解，天然不需要 | 语义可等价实现 |
| 输出护栏 | `limits::DEFAULT_MAX_OUTPUT` 默认封顶，整段解码可能误拒大流 | 需显式用 `capped`/`uncapped`/`reader` 流式口径 |

**若替换，block 索引重做量估计：约 300–500 行**——重实现顺序遍的 span 记录（150–250 行，
对应 fork 的 patch）、把 `TarFs::read_block_indexed` 从 `new_at(File)` 改为 lbzip2 `BitReader` +
整文件/mmap（50–100 行）、改写两处 block-index 对照回归测试到 lbzip2 类型（50–100 行）、
依赖转正式 + 护栏/许可证复核。且要重新验证「块恢复 == 顺序解压」不变量。

**权衡**：lbzip2 单线程更快，但并行首扫（3059ms）并未优于 fork 组合并行（2622ms），
而替换要重做 block 索引并改动生产读取路径 → **收益不足以抵消适配成本**，建议继续 fork。

### 6.4 结论（供 BZ2-PAR-3 决策）

- 本机三方案数据表明「并行首扫」收益显著（2.35–2.74×），v3 不再是「收益与复杂度不成比例」。
- 推荐路径 = 方案 A（fork `new_at` + `rayon` + 边界预扫描），不替换解码器。
- 所有数据仅代表本机同样本；历史 30s 为异构环境，不得混用。并行解码本轮**不实现**，
  由 BZ2-PAR-3 给出 v3 优先级建议、用户确认后再立实现任务。
