# 功能覆盖自评

> 本文是 **rvifm 侧能力盘点**，不是第三方基准测试。每一行都可在仓库的 SPEC / TASKS / 代码中找到依据。
> 竞品（vifm / ranger / yazi / Total Commander / Double Commander）的版本与能力**未实时跟踪**，
> 因此不列 `●` / `◐` / `○` 竞品自评列；需要比较时以各项目官方文档为准。
> README 的「与 vifm 的对比」表基于作者使用经验与大模型调研整理，同样不构成实时竞品结论。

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
