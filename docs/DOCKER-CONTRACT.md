# DOCKER-CONTRACT

> 本文定义 Docker 容器 VFS（`DockerFs`）的行为契约：入口、后端选择、列表/预览上限、
> 复制、编辑、权限与错误分类、撤销边界、非运行容器只读、容器内路径边界。
> 只写行为规则与边界，不写实现细节与设计理由。
>
> 理由见 `NOTES.md`，需求分级见 `SPEC.md`，教程见 `GUIDE.md`，验证见 `ACCEPTANCE.md`，
> 执行硬约束见 `AGENTS.md` §5。

---

## 1. 入口与范围

| 入口 | 行为 |
|---|---|
| `:docker` | 列出全部容器（运行中 + 已停止：名称、状态、镜像），选择后进入容器根 `/` |
| `:docker attach <name>` | 主入口：进入容器根目录 |
| `:remote docker://<name>` | 等价入口（复用 `:remote` 命令族） |

- 不新增 `Location` 变体：容器视图挂在 `Location::Remote { remote: "docker:<name>", path }` 下，
  `DockerFs` 实现既有 `RemoteFs` trait（`list` / `read` / `metadata` / `write` / `rename` /
  `remove` / `create_dir`）。
- 状态栏 / 面包屑 / 标题显示 `docker:<name>:/path`，与 SFTP 的 `remote_name:/path` 一致。
- 容器内路径为绝对路径（`/` 分隔）；`h` 在容器根返回进入前的本地目录（沿用远端语义）。

## 2. 后端选择

| 条件 | 后端 |
|---|---|
| 容器运行中 | 优先 exec（`bollard::exec`：结构化列目录/读文件），延迟低、元数据完整 |
| exec 失败 / 容器未运行 / distroless 等无 shell 工具 | 回退 archive API（tar 流 upload/download） |

- exec 的列目录解析必须健壮：文件名含空格、特殊字符、符号链接不得错乱；
  解析失败**必须回退 archive**，不得崩溃或列出错误条目。
- 后端选择对上层透明：`RemoteFs` 调用方不感知 exec/archive。

## 3. 列表上限（LIST_CAP）

- archive 回退的 tar 头读取设 `LIST_CAP`（16 MiB 上限）；超出时保留已解析条目并标记
  `complete: false`，状态栏提示列表不完整。
- exec 列表同样有条目数上限（复用远端 1 万条目口径），超出提示。

## 4. 预览与元数据（PREVIEW_LIMIT）

- 文本预览读取上限 `PREVIEW_LIMIT` = 512 KiB；超出只显示元数据（大小、mtime、类型），
  不拉取全文。
- `read_range` 用于大文件局部预览；`metadata` 返回 size / mtime / is_dir。
- 超出 `PREVIEW_LIMIT` 时 `read` 返回可读错误（提示「超过预览上限（仅显示元数据）」），**不静默截断**；`read_range` 按偏移/长度读取（exec `dd`；只读容器 archive 上限 128 MiB）。
- 预览复用既有 `PreviewRenderer` 链路（文本高亮、图片回退、METADATA 面板），
  不新增独立预览路径。

## 5. 复制与撤销

- 本地 → 容器：选中项打包 tar 流 `upload_to_container` 解压到目标目录。
- 容器 → 本地：`download_from_container` 取 tar 流，本地解包。
- 双向写入进入 `UndoableOp::Remote` 撤销栈；粘贴确认/冲突策略复用现有实现。
- 传输在后台执行，不阻塞 UI；进度或状态提示复用现有状态栏/传输队列。
- **实现（DOCKER-5）**：上传以单文件 tar 流（`upload_to_container`）经既有粘贴管道逐文件写入（一次选择 = 多个 tar 流，非整选单流；功能等价，`SIMPLIFIED`），撤销走既有 `RemoteUndo::Create`（新建文件撤销 = 容器内删除）；超过 `UNDO_MAX_BYTES`（128 MiB）的 Docker 写入不入撤销栈，结束提示「N 项超过撤销上限，不可撤销」。覆盖已有文件的“恢复原内容”撤销未实现（粘贴默认拒绝覆盖，不静默丢失原文件）。
- 编辑上传（§6）沿用既有临时副本 + 上传监听，不进入撤销栈（既有 M23-9 语义）。

## 6. 编辑与冲突检测

- 编辑走轻量写入（exec 或 upload），保存前记录 mtime/size。
- 保存时若容器内文件已变化：检测到 mtime/size 变化即**不覆盖**并提示「文件已被修改，未覆盖 …（如需覆盖请重新打开编辑）」（交互式 y/n 覆盖确认未实现，`SIMPLIFIED`）。
- 编辑期间不锁文件；冲突判断以 mtime + size 为准（下载时记录基线，上传前比对）。

## 7. 权限、错误分类与非运行容器只读

| 分类 | 提示 |
|---|---|
| daemon 连接失败（socket 权限不足 / `DOCKER_HOST` 不可达） | 可读错误，不静默失败 |
| 容器不存在 | 可读错误 |
| 容器内路径不存在 | 可读错误 |
| 容器内权限不足 | 可读错误 |

- 非运行容器只读（仅 archive API）：不支持 exec、编辑、写入；状态栏右段显示 `只读`（`RemoteFs::is_read_only`）。
- 容器内 `dd` 可恢复删除：`move_to_trash` 移至 `/tmp/rvifm-trash/<name>.rvt<nanos>`，`u` 恢复原位；永久删除走 `rm -f` / `rmdir`。
- 空容器名（`:remote docker://` / `:docker attach`）与无容器列表（`:docker`）均给可读提示；进入容器失败时清理会话注册。

## 8. 撤销边界

| 操作 | 撤销 |
|---|---|
| upload 写入（本地→容器） | 可撤销（保存原内容或删除新增项） |
| download 写入（容器→本地） | 可撤销 |
| exec 写入（无法保存原内容） | 标记不可撤销并在状态栏提示（编辑上传不入撤销栈） |
| 超过大小上限的写入 | 标记不可撤销并提示（Docker 粘贴 > 128 MiB） |

## 9. 红线汇总

1. 不新增 `Location` 变体；不改变 SFTP 现有 `RemoteFs` 路径。
2. 非运行容器只读。
3. exec 解析失败必须回退 archive，不得崩溃或产出错误条目。
4. 冲突不静默覆盖。
5. 不可撤销写入必须显式提示。

## 10. 容器列表与容器内浏览 UI（DOCKER-UI-2，2026-12-23 用户实测）

| 项 | 行为 |
| --- | --- |
| `:docker` | 在**焦点栏**打开容器列表（不再用独立覆盖层）：样式兼容目录列表、使用容器图标；名称 = 容器名（镜像名），超长按列宽缩减 |
| 列表操作 | 对齐目录列表常见操作：`l`/`Enter` 进入容器；`h` 返回容器列表；`dd` = 停止并删除容器（走确认）；不支持 `yy`/`p` 等不适合的语义 |
| 容器内 `w` | 与目录浏览一致（标题样式、内容渲染同源）；不得显示「预览准备中」占位 |
| 容器内打开 | `l`/`Enter` 文件读写对齐目录列表：文本类走与物理文件相同的 opener 分层（默认 `edit_text = vim`），临时副本修改后自动上传；非文本回退系统 opener |
