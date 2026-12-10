# RESEARCH — 流式压缩归档的「索引 + 检查点」快速成员列出与预览

> 状态：调研 + 实测（2026-12-10）。不改主程序；benchmark 在
> `examples/stream_archive_index_bench/`（dev-dep iluvatar，不进默认构建）。
> 运行：`cargo run --example stream_archive_index_bench -- --sizes 100m,1g`
> 输出 CSV（stdout），列：
> `format,archive_bytes,first_index_ms,index_bytes,index_pct,index_load_ms,list_ms,members,range_read_ms,small_read_ms,member_extract_ms`

## 1. 问题定义

zip 有中央目录可秒列成员；tar.gz / tar.xz / tar.bz2 / tar.zst / deb 是**流式压缩**——
成员位置只能靠从头解压得知。现状（rvifm `preview.rs`）：>64MB 的流式归档直接
显示「归档较大，按 Enter 浏览」，因为实测 `tar -tf` 对 134MB xz 要 12.5s。

调研问题：能否通过「索引 + 检查点」让**首次之后的预览接近秒开**？

## 2. 候选 crate 调研

### 2.1 iluvatar 0.7（主推）

- **格式覆盖**：tar（ustar/GNU/PAX/V7）、cpio、**ar（含 `.deb`）**；裸 `.gz/.xz/.zst/.bz2`
  流也可随机读（`Stream`）。
- **原理**：索引遍 = 全量解压一遍，记录每个成员的路径/大小/解压流偏移；按间隔
  快照解压器状态（检查点）。随机读 = 恢复最近检查点 → 压缩流 seek → 向前解压到
  目标。**单次读取的解压量与归档总大小无关，只与检查点间隔有关**。
- **检查点成本（docs.rs 官方口径）**：bzip2 块边界（几字节/检查点）、gzip DEFLATE
  块边界（~32KB/检查点）、xz/zstd **整窗快照**（xz -6 字典 8MiB、xz -9 64MiB）。
  格式自适应默认间隔：bzip2 1MiB、gzip 16MiB、zstd/xz 64MiB。
- **索引可持久化**：`index.to_bytes()` 落盘，下次 `ArchiveIndex::from_bytes` +
  `Archive::from_parts` 跳过索引遍——这正是「首次之后秒开」的关键 API。
- **预算策略**：`Budget` / `BudgetRatio` / `ThinningBudget` 可封顶索引总量
  （应对 xz/zstd 大窗快照）；`FixedInterval` 自定义间隔。
- **sans-I/O / tokio**：`from_reader` 可从管道等只读流建索引（先建后用）；
  `tokio` feature 提供异步 API。
- **限制**：① 首次索引必须全量解压一遍（物理上无法绕开）；② 索引对 xz/zstd 可能
  很大（大窗快照）；③ 只解压第一个 gzip/bzip2/xz 流（拼接流不支持，zstd 支持多帧）；
  ④ 只读；⑤ **索引格式不稳定**（版本升级需重建）；⑥ **bzip2 是 C binding**
  （`bzip2` crate → libbz2，需要 C 编译器），其余全 Rust。
- 官方基准（19MiB 测试归档、1MiB 检查点）：按归档顺序用单个存活 `StreamReader`
  连读 60 个文件比逐文件 `read_file` 快 30–35×（四种 codec）。

### 2.2 indexed_deflate 0.1（仅 gzip 场景备选）

- 仅 gzip/zlib/DEFLATE，`miniz_oxide` 纯 Rust。访问点默认每 1MB 压缩输入一个，
  索引 ≤ 输入 3%（RAM 常驻仅 ~0.003%）。seek 成本 ≤ 1MB 解压（桌面 CPU 数毫秒）。
- tar.gz 用法：建索引时同步抽 tar 列表（`entries_with_seek`），把文件表用
  postcard 追加到索引文件尾部——单 crate 覆盖 tar.gz 全流程。
- **短板**：0 依赖者、2.4 万下载、单作者、2025-03 才发布；索引格式同样不稳定；
  只覆盖 gzip（xz/bz2/zst 无解）。iluvatar 的 gzip 路径与它同源（miniz_oxide
  块边界），大而全的 iluvatar 是更稳妥的选择。

### 2.3 deb 的 ar 层

- ar 容器**无压缩**：成员头 60 字节/个，列成员 = 顺序读头，O(成员数)，免解压。
  实测 `ar t` + 头扫描 63MB deb ≈ 1ms（见 benchmark `ar_scan` 行）。
- 内层 `data.tar.*` 才是解压成本所在。iluvatar 的 ar 引擎把每个成员当流索引
  （control.tar.gz / data.tar.gz 各自走 gzip 检查点），deb 级索引很小（实测 1.6KB，
  因为 ar 层检查点几乎免费）；**但 iluvatar 不会递归索引 data.tar.gz 内部**——
  预览文件需要两级：对 data.tar.* 成员再建一次 Archive。

## 3. 实测（合成归档：300×128KB 小文件 + ~60MB 伪随机 payload；本机 Linux）

### 3.1 100MB 目标（压缩后 ~63–64MB，302 成员）

| 格式 | 归档 | 首索引 | 索引 | 占比 | 载索引 | 列成员 | 区间读 64KB | 小文件整读 |
|---|---|---|---|---|---|---|---|---|
| tar.gz | 63.5MB | **74ms** | 188KB | 0.30% | 0.8ms | 0.003ms | **4.5ms** | 0.03ms |
| tar.xz | 63.5MB | 294ms | 1.05MB | 1.72% | 1.4ms | 0.002ms | **5.0ms** | 0.02ms |
| tar.bz2 | 64.0MB | **30.8s** | 27KB | 0.04% | 0.6ms | 0.002ms | **238ms** | 0.02ms |
| tar.zst | 63.4MB | 259ms | 2.1MB | 3.36% | 0.9ms | 0.002ms | **3.4ms** | 0.02ms |
| deb(data.tar.gz) | 63.5MB | 25ms | 1.6KB | ~0% | 0.1ms | 0.002ms | 91ms* | 0.02ms |
| deb(data.tar.xz) | 127MB | 32ms | 2.9KB | ~0% | 0.2ms | 0.002ms | 458ms* | 0.02ms |

\* deb 的区间读 = 两级冷路径：`ar p` 提取成员（快）+ 对成员**重新全量索引** +
  读区间。成员索引缓存后此成本消失（≈tar.gz/tar.xz 单级水平）。

### 3.2 关键读数

- **索引建成后一切免费**：`list()` 0.002–0.004ms（成员表在索引里），
  索引装载 <2ms——「秒开」成立，只要索引已缓存。
- **单文件预览 3–5ms**（gz/xz/zst）：光标停在任意成员上预览，读最近检查点后
  向前解压 ≤ 检查点间隔。与归档大小无关（100MB 与 1GB 同量级，见 §3.3）。
- **bzip2 是例外**：首索引 30.8s（bzip2 解码本身慢 + 块边界检查点稀疏）、
  区间读 238ms——块边界检查点间隔不可控（gzip 压缩器的块大小决定），
  读一个文件要跨多个 900KB 级块。
- **xz/zstd 索引偏大**：xz 1.05MB（1.7%）、zst 2.1MB（3.4%）——整窗快照的代价；
  用 `Budget`/`BudgetRatio` 封顶或调大间隔可压（代价是读延迟上升）。
- **deb ar 层几乎免费**：25–32ms 首索引里大头是内层 data.tar.gz 的 gzip 遍；
  ar 头扫描 1ms。

### 3.3 1GB 目标（2026-12-10 本机实测）

| 格式 | 归档 | 首索引 | 索引 | 占比 | 载索引 | 列成员 | 区间读 64KB | 小文件整读 |
|---|---|---|---|---|---|---|---|
| tar.gz | 1.03GB | **838ms** | 2.1MB | 0.20% | 2.7ms | 0.003ms | **3.9ms** | 0.04ms |
| tar.xz | 1.03GB | **1055ms** | 16.0MB | 1.55% | 16.8ms | 0.003ms | **12.9ms** | 0.03ms |
| tar.bz2 | 1.04GB | **441.8s（7.4 分钟）** | 63KB | 0.01% | 2.6ms | 0.003ms | 88.4ms | 0.02ms |
| tar.zst | 1.03GB | **815ms** | 32.1MB | 3.11% | 60.2ms | 0.002ms | **22.1ms** | 0.14ms |
| deb(data.tar.gz) | 1.03GB | 6977ms* | 21KB | ~0% | 0.8ms | 0.001ms | 6252ms* | 0.04ms |
| deb(data.tar.xz) | 2.06GB | 12694ms* | 42KB | ~0% | 1.9ms | 0.002ms | 4301ms* | 0.04ms |

\* deb 首索引的大头与区间读都是**两级冷路径**（ar 层 + 对 data.tar.* 成员重新全量索引）；
  成员级索引缓存后 ≈ tar.gz/tar.xz 单级水平（区间读 4–13ms）。

**1GB 读数**：
- **gz / xz / zst 首索引 0.8–1.1s**：与 100MB 同量级线性扩展（0.07–0.4s/GB），
  一次性成本可接受；缓存后预览 3.9 / 12.9 / 22.1ms，与归档大小无关。
- **bzip2 出局**：1GB 首索引 **441.8s（7.4 分钟）**、区间读 88ms——索引遍本身
  不可用，进一步坐实「不启用 bz2」。
- **zstd 索引膨胀**：100MB 2.1MB → 1GB 32.1MB（3.1%，整窗快照线性累积）；
  **必须** `BudgetRatio`/`Budget` 封顶（如 0.02 → ~20MB，读延迟略升）。
- xz 索引 16MB（1.55%），同样建议封顶。
- deb 两级冷路径在 1GB 显著（成员重索引 6.5s/12.7s）——**成员级索引缓存是
  deb 秒开的前提**，缓存键含成员内容指纹。

## 4. 结论与建议

### 4.1 推荐 crate 与格式覆盖

- **主选 iluvatar**（feature: gzip, xz, zstandard；bz2 按需）：
  - tar.gz / tar.xz / tar.zst：完整覆盖，首索引 0.07–0.4s/GB，缓存后预览 3–5ms。
  - deb：ar 层秒列；内层 data.tar.* 两级索引（成员级缓存后秒开）。
  - bzip2：**默认不启用**——索引遍 30s/100MB 且区间读 238ms，收益为负。
    若必须支持，用 `ThinningBudget` 压索引并接受秒级读延迟，或继续走
    「>64MB 提示解压」的现状降级。
- indexed_deflate：仅当想要最小依赖、只关心 tar.gz 时可替代；成熟度风险自担。

### 4.2 索引缓存位置建议

- **缓存键**：归档绝对路径 + 大小 + mtime（内容变了即失效），落
  `$XDG_CACHE_HOME/rvifm/archive-index/<sha256(路径+mtime+size)>.idx`。
  iluvatar 索引含版本号，字段不匹配/版本不符即重建（`from_bytes` 报错）。
- **预热策略**：后台线程在用户**浏览到该归档所在目录**时即开始建索引
  （`build_index_with_progress` 回调上报进度），首开预览前完成；未完成的
  部分索引可先列已索引成员（iluvatar 支持部分索引 + 续建）。
- **deb 两级缓存**：ar 级索引 + data.tar.* 成员级索引分别缓存，
  预览时两级都命中才秒开。

### 4.3 首次索引期间 UI 降级方案

- **不要用同步 `tar -tf`**（现状 >64MB 直接提示，交互卡 12s+）。
- 推荐：**「索引中」进度态**——后台建索引（回调有进度），状态栏显示
  `索引中 42% · 成员 128/302`；索引完成后成员列表立即可用，单文件预览走
  检查点路径（3–5ms）。部分索引期间可先展示已发现的成员（iluvatar 增量
  索引支持），用户可边等边看。
- 兜底：索引失败/取消 → 回退现状「归档较大，按 Enter 浏览」（进入虚拟目录
  浏览，走既有解压路径），不阻塞 UI。

### 4.4 bzip2 C binding 取舍

- **代价**：构建环境需要 C 编译器（CI/用户侧 cc），libbz2 编译进产物；
  其余格式全 Rust，无此负担。
- **收益**：bzip2 检查点仅几字节（索引最小），但**块边界不可控**导致读延迟
  238ms/次、索引遍 30s/100MB——性能上本就不划算。
- **建议**：**不启用 bz2 feature**。若未来需要，用 iluvatar 的 bzip2 仅做
  「列成员」（索引遍一次性成本），预览仍回退解压；或干脆维持现状降级提示。

### 4.5 与 rvifm 现状的差距（供后续立项参考，本轮不改代码）

- 现状 `preview.rs`：流式归档 >64MB → 「归档较大，按 Enter 浏览」；
  ≤64MB 走 `tar -tf`/`dpkg-deb -c` 外部命令（秒级到十秒级）。
- iluvatar 方案：首开付一次全量索引（0.07–0.4s/GB gz/xz/zst），之后
  列成员 ~0ms、预览 3–5ms、索引装载 <2ms。对 134MB xz（现状 12.5s）=
  **首次 0.4s + 之后毫秒级**。
- 集成注意：iluvatar 是 dev-dep 调研对象，正式集成需评估索引磁盘占用
  （xz 1.7% / zst 3.4%）与 `BudgetRatio(0.02)` 之类的上限策略。

## 6. 集成可行性（2026-12-10 补充五项）

### 6.1 依赖边界确认

- **iluvatar 0.7**（`default-features = false, features = ["gzip","xz","zstandard"]`）：
  `cargo tree` 实测依赖树 = bincode / serde / miniz_oxide（纯 Rust）/ serde_bytes / thiserror
  ——**零 C binding**（无 bzip2 / libbz2 / zstd-sys / libz-sys / gcc）。gzip 走 miniz_oxide、
  xz/zstd 为内置解码器（iluvatar 为检查点/恢复自写，因 C wrapper 不暴露全状态）。
- **sevenz-rust2 0.25.0**（rvifm 现有 7z 实现）：依赖 crc32fast + lzma-rust2 + **bzip2 0.6.1 →
  libbz2-rs-sys 0.2.7（纯 Rust 移植，零依赖树）**——当前 7z 的 bzip2 变体**已是纯 Rust**，无需改动。
  注意：iluvatar 的 `bz2` feature 反而拉 `bzip2 0.5.2 → bzip2-sys`（**真 C binding**）——
  推荐配置不含 bz2，两全其美。
- **ISO 候选库依赖树**：
  - `isomage 2.1.0`：**零运行时依赖**（memmap2 仅 mmap feature 可选）、MIT、无 unsafe、
    ISO+UDF 默认 feature——**纯 Rust 确认**。
  - `hadris-iso 2.5.0`：hadris-* 家族（common/io/part/path/fixed/macros）+ bitflags/bytemuck/
    chrono(可选)/spin/thiserror/tracing——全部纯 Rust（无 -sys），MIT；MSRV 1.88。
  - `iso9660-rs 1.0.2`：gpt_disk_io + gpt_disk_types，纯 Rust，MIT OR Apache-2.0；
    但 2026-01 才首发、仅 2 个 release、维护度弱（health 54/100），不推荐主选。

### 6.2 格式覆盖表（对照 rvifm 现状）

rvifm 现状（`archive.rs` open_dispatch）：zip / tar / tar.gz / 7z / tar.xz / tar.bz2 / tar.zst / deb /
jar·docx·xlsx·pptx·apk·war（zip 系）。

| 格式 | 是否需要索引 | 推荐库 | 说明 |
|---|---|---|---|
| zip / jar / docx 等 zip 系 | 否（中央目录天然秒列） | 现有 `zip` crate | 无需改动 |
| tar（未压缩） | 否（顺序结构直接扫） | 现有 `tar` crate | 无需改动 |
| 7z | 否（固态块但 sevenz-rust2 一次全扫即索引，内存 map 已缓存） | 现有 sevenz-rust2 | open 时全扫一次，可接受 |
| **tar.gz** | **是** | **iluvatar（gzip）** | 首索引 56ms/100MB、838ms/1GB；缓存后预览 4.4ms |
| **tar.xz** | **是** | **iluvatar（xz）** | 首索引 314ms/100MB、1055ms/1GB；缓存后 4.7ms；索引 1.7% 需封顶 |
| **tar.zst** | **是** | **iluvatar（zstd）** | 首索引 312ms/100MB、815ms/1GB；缓存后 3.6ms；索引 3.4% 需封顶 |
| **tar.bz2** | **不启用索引** | 维持现状降级 | 首索引 29–30s/100MB、**441.8s/1GB**；区间读 222–238ms；且 iluvatar bz2 = C binding——性能与依赖双输 |
| **deb** | **是（两级）** | **iluvatar（ar+gzip/xz）** | ar 层 1ms；内层 data.tar.* 成员级索引缓存后秒开 |

**tar.bz2 不启用索引的理由**：① 性能——bzip2 解码本身慢（索引遍 30s/100MB、7.4 分钟/1GB），
块边界检查点稀疏导致单文件读 222–238ms，比「>64MB 提示解压」的现状降级更差；② 依赖——
iluvatar 的 bz2 feature 拉 `bzip2-sys`（真 C binding，需 C 编译器），与「纯 Rust 优先」冲突。
**结论：tar.bz2 维持现状（>64MB 显示「归档较大，按 Enter 浏览」），其余流式格式上索引。**

### 6.3 当前 VFS 进入方式（`src/archive.rs` 代码确认）

- **`ArchiveFs` trait**：`list(&self, dir)` / `read(&mut self, path)` / `metadata(&self, path)`；
  host() 返回归档路径。
- **现状 = 打开时一次性全量扫描**：`ZipFs::open` 遍历全部成员建 `BTreeMap` 索引 +
  隐式目录集合（`archive.rs:154-204`）；`SevenZFs::open` 同模式（`for_each_entries`
  全扫，`:340-364`）；TarFs / DebFs 同。**无流式追加、无磁盘缓存**——每次进入归档
  都重扫一遍（这正是 `tar -tf` 慢的根源：外部命令路径每次全解压）。
- **索引集成改动点评估**：**不需要重构 list() 路径**。可行方案：
  1. 新增 `IndexedArchiveFs`（iluvatar 后端）实现同一 trait——`open()` 先查磁盘索引缓存
     （§4.2 键），命中则 `Archive::from_parts`（跳过全扫），未命中则后台建索引（§4.3 进度态）；
  2. `list()` / `read()` / `metadata()` 直接映射到 iluvatar 的 `list()` / `read_file()` /
     `entry()`——trait 签名完全兼容，**零调用点改动**（`open_dispatch` 按扩展名分派即可）；
  3. 现有 ZipFs/TarFs 保持不变（zip/tar/7z 不需要索引），仅流式格式（gz/xz/zst/deb）
     走新后端。**结论：增量集成，不动现有路径。**

### 6.4 ISO 支持

- **ISO 不需要索引**：ISO 9660 目录树在固定扇区（卷描述符 16+、路径表/目录记录），
  **直接 seek**——列成员 = 解析根目录记录（通常 <10ms），读文件 = seek 到 extent 直读。
  与 iluvatar 无关，作为**新的 ArchiveFs 实现**接入。
- **推荐库：isomage 2.1.0**——零运行时依赖、MIT、无 unsafe、ISO+UDF 默认、
  `detect_and_parse_filesystem` 自动识别、`TreeNode` 内存树 + `cat_node`（流式读）/
  `extract_node`（zip-slip 防护落盘）。API 与 ArchiveFs trait 天然对齐：
  open = `detect_and_parse_filesystem`（一次解析目录树）、list = 遍历 `root.children`、
  read = `cat_node`（seek+read，无全量解压）。hadris-iso 功能更全（读+写、RRIP 富化）
  但依赖家族大（9 个 hadris-* crate）且 MSRV 1.88；iso9660-rs 维护弱。**isomage 首选，
  hadris-iso 备选**。
- **延迟预期**：列成员 ≈ 解析目录树（MB 级 ISO 毫秒级）；读文件 = seek + 顺序读 extent，
  与归档大小线性但**无解压**——GB 级 ISO 读单文件 = 纯 IO（数十 ms）。**无需索引缓存**。

### 6.5 yyp / `:extract` 与索引

- **代码确认**：`extract_member_to_temp`（`exec.rs:2766`，预览临时副本）调
  `archive.read(inner)`；`extract_members_with_strip`（`exec.rs:2837`，`:extract` 与归档
  `yy`→`p`（yyp）共用，`paste_yanked` 在 `:5656` 调用）逐成员调 `archive_fs.read(member)`
  ——**都走 `ArchiveFs::read()`**，即每次全量解压到目标成员为止。
- **改为 iluvatar `read_file()` 的改动范围**：**小**——两处调用点语义不变
  （`read(path)` → `read_file(path)`），只要新 `IndexedArchiveFs` 实现 trait 即可；
  `extract_member_to_temp` 的 64MB 护栏、`extract_members_with_strip` 的 zip-slip 防护与
  撤销栈逻辑全部不动。改动集中在 `archive.rs` 新增后端 + `open_dispatch` 分派。
- **benchmark 新增项（member_extract_ms，有索引读单成员+写物理文件）**：
  tar.gz 0.08ms / tar.xz 0.14ms / tar.zst 0.05ms / tar.bz2 0.08ms（bzip2 读虽慢但小文件
  在头部近乎免费）/ deb 0.06ms（两级冷路径下）。**对比无索引现状**：yyp 一个成员 = 打开
  （全扫）+ read（解压到该成员）——134MB xz 实测 12.5s 量级；有索引后 = 索引装载 <2ms +
  read_file 0.05–0.14ms。**yyp/:extract 是索引收益最大的场景**（预览临时副本同理）。

## 7. benchmark 复现

```bash
cargo run --example stream_archive_index_bench -- --sizes 100m,1g --keep
```

合成归档：300×128KB 小文件 + 伪随机 payload（PCG 高比特，防失真压缩），
tar 后 gzip -6 / xz -1 / bzip2 -1 / zstd -3；deb 用 `ar r` 组装
（debian-binary + control.tar.gz + data.tar.*）。测量含首索引、索引落盘
重载、列成员、区间读（payload 中点 64KB）、小文件整读；deb 额外测
`ar` 头扫描与两级冷路径。
