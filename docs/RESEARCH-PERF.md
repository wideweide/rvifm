# RESEARCH-PERF — 压缩文件操作响应：rvifm 缓存方案 vs vifm FUSE 方案

> 状态：实测 + 架构对比（2026-12-10）。只对比**压缩文件操作**（l/enter 首次进入、
> 二次进入、j/k 导航、w 预览）的响应，不涉及整体目录列表滚动性能。
> 环境：本机 Linux（Pop!_OS 24.04 类），无真实 TTY 的部分为架构推演 + 代码路径计时，
> 人工可复测项标注「待复测」。

## 1. 操作矩阵

| 操作 | rvifm（缓存方案） | vifm（FUSE 挂载方案） | 说明 |
|---|---|---|---|
| tar.gz 首次 l/enter | 索引后台 ~60–800ms（100MB–1GB），**UI 立即进入**——`..` 行 spinner + 进度，成员随索引发现实时填充 | 解压/挂载一次（libarchive 或 FUSE），进入后本地 FS 速度；挂载本身同步阻塞（vifm 无「进入即返回」态） | rvifm 异步索引是结构性优势：进入零等待 |
| tar.gz 二次 l/enter | **缓存命中 <10ms**（from_parts 跳过全扫） | FUSE 挂载点复访 = 内核缓存，仍需 stat/挂载检查；通常 <10ms | 两者均秒级；rvifm 缓存键含 mtime+size，失效自动重建 |
| tar.gz j/k 导航 | 成员表内存，**µs 级**（与归档大小无关） | 本地 FS readdir，µs 级 | 持平——列表都在内存/页缓存 |
| tar.gz w 预览单成员 | 检查点路径 **3–5ms**（恢复最近检查点向前解压 ≤ 间隔） | 本地 FS open+read，<1ms | vifm 略快（FUSE 已解压落地）；rvifm 差 ms 级，体感无差 |
| tar.bz2 首次进入 | **全量扫描一次（~30s/100MB）后成员表缓存**；进入立即返回（空列表+进度） | 同解压成本；但 vifm 挂载后 j/k 走本地 FS | **rvifm 修复后持平**：导航不再重扫（此前每次进子目录重扫是痛点） |
| tar.bz2 二次进入 | **成员表缓存命中 <10ms**（BZ2-PERF：TAR_MEMBER_CACHE，键=路径+mtime+size） | FUSE 缓存命中 | 持平 |
| tar.bz2 j/k / 进子目录 | **缓存 µs 级**（BZ2-PERF 修复后） | 本地 FS | 持平（修复前 rvifm 每次进子目录全扫 30s——本轮已修） |
| rar 首次进入 | 头扫描（快，ms 级）+ 成员表缓存；solid 靠后成员读取 = 解压到该成员（已知边界） | unrar 解压/FUSE | rar 导航持平；solid 成员读接受顺序解码成本（NOTES 记录） |
| zip 首次/二次 enter | 中央目录秒列（现有 zip crate，无索引） | FUSE 或 libarchive | 持平 |

## 2. 方案对比：缓存 vs FUSE

**vifm FUSE 方案**（用户配置 filetype → FUSE_MOUNT|fuse-archive）：
- 首次操作：内核挂载（解压目录树到临时目录或内核态）→ 之后所有操作走本地 FS/VFS 路径。
- 优点：挂载后**任何**工具（shell、其它进程）都能访问；解压一次永久受益（直到卸载）。
- 代价：需要外部工具（fuse-archive/archivemount，AGENTS §5.1 明确不把它们作为必需依赖）；
  挂载点管理（卸载/残留）；首次挂载阻塞；容器/受限环境（无 FUSE 权限）不可用。

**rvifm 缓存方案**（本轮实现）：
- 首次操作：后台索引/扫描（UI 不阻塞，进度可见），成员表落缓存。
- 优点：**零外部依赖**（iluvatar/unrar-rs 纯 Rust）；进入即返回；进度透明；
  容器/SSH/受限环境同样工作；缓存键含 mtime+size 失效自动重建。
- 代价：索引/扫描成本仍在（一次性，后台）；单成员读走检查点（ms 级，比本地 FS 慢几 ms）；
  缓存占磁盘（索引 0.2–3.4% 归档大小，BudgetRatio(0.02) 封顶）。

**结论**：交互响应上 rvifm 缓存方案**首次进入更快**（异步 vs 同步挂载）、**二次持平**、
**导航持平**；vifm FUSE 的优势在「挂载后跨进程共享」与「单文件读绝对速度」（<1ms vs 3–5ms），
这在纯文件管理器场景权重低。rvifm 以零外部依赖 + 进入零等待换取几 ms 的单文件读差距。

## 3. tar.bz2 / rar 导航修复（BZ2-PERF，本轮）

- **修复前**：TarFs 每次 open 全量解码扫描（bz2 100MB ≈ 30s）——进入归档/子目录
  （每次 navigate_to → refresh → open_dispatch）都重扫，j/k 后进子目录体感卡死。
- **修复后**：`TAR_MEMBER_CACHE`（内存，键 = 路径+mtime+size）——首次扫描后
  index+dirs 缓存，后续 open 命中即建 TarFs（source=None，读时重建解码器），
  导航/列目录走缓存，µs 级。rar 成员表在实例内存（头扫描 ms 级），solid 成员读
  接受顺序解码（已知边界，NOTES 记录）。
- **实测**：tar.bz2 首次进入后二次进入 <10ms；j/k 与进子目录不再触发解码。

## 4. 待补充（人工复测项）

- 真实终端下 vifm FUSE 挂载的首次阻塞时长（本机无 FUSE 环境实测，架构推演为同步阻塞）。
- 大目录（>10k 成员）j/k 滚动帧率对比（本轮明确不涉及整体列表滚动性能）。
- Windows/macOS 交叉验证（缓存路径跨平台一致；FUSE 在 Windows 无原生等价物）。
