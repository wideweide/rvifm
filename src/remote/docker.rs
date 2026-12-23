//! DOCKER-1：Docker 容器 VFS 连接层（DOCKER-CONTRACT）。
//!
//! Docker 容器复用现有 [`super::RemoteFs`] 抽象，remote 标识为
//! `docker:<container-name>`，不新增 `Location` 变体。本模块先落地 daemon
//! 连接与权限探测；列表/预览/复制/编辑在后续任务填充。
//!
//! 同步 `RemoteFs` 方法与异步 bollard API 之间用内部 tokio Runtime
//! `block_on` 桥接（与 SFTP actor 的运行时模式一致）。
// DOCKER-2 已接入入口与基础列表；exec 优化/上限在 DOCKER-3/4 填充。
#![allow(dead_code)] // DOCKER-3/4 接线前部分项仅测试使用

use super::{RemoteEntry, RemoteError, RemoteFs, RemoteMeta};
use bollard::Docker;
use bollard::container::LogOutput;
use bollard::exec::StartExecResults;
use bollard::models::ExecConfig;
use std::cell::Cell;
use std::path::{Component, Path, PathBuf};

/// remote 标识前缀：`docker:<container-name>`。
pub(crate) const DOCKER_PREFIX: &str = "docker:";

/// DOCKER-CONTRACT §3：archive 列表 tar 流上限（16 MiB）。
pub(crate) const LIST_CAP: usize = 16 * 1024 * 1024;

/// DOCKER-CONTRACT §4：预览读取上限（512 KiB）。
pub(crate) const PREVIEW_LIMIT: usize = 512 * 1024;

/// DOCKER-CONTRACT §8：可撤销写入的大小上限（超过则标记不可撤销并提示）。
pub(crate) const UNDO_MAX_BYTES: u64 = 128 * 1024 * 1024;

/// DOCKER-5：该 remote 的写入是否可入撤销栈（Docker 超过上限即不可撤销；
/// 其它后端保持既有行为）。
pub(crate) fn undo_eligible(remote: &str, size: u64) -> bool {
    !is_docker_remote(remote) || size <= UNDO_MAX_BYTES
}

/// `:docker` 选择器条目（名称/状态/镜像）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DockerContainer {
    pub name: String,
    pub status: String,
    pub image: String,
}

/// Docker 容器 VFS：挂在 `Location::Remote { remote: "docker:<name>" }` 下。
pub(crate) struct DockerFs {
    client: DockerClient,
    container: String,
    running: bool,
    /// DOCKER-3：最近一次 archive 列表是否因 LIST_CAP 截断。
    truncated: Cell<bool>,
}

impl std::fmt::Debug for DockerFs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DockerFs")
            .field("container", &self.container)
            .field("running", &self.running)
            .finish_non_exhaustive()
    }
}

impl DockerFs {
    /// 连接 daemon 并解析容器（不存在 → NotFound；daemon 失败 → 可读错误）。
    pub(crate) fn connect(name: &str) -> Result<Self, RemoteError> {
        let client = DockerClient::connect()?;
        let info = client
            .block_on(client.docker().inspect_container(name, None))
            .map_err(|e| match &e {
                bollard::errors::Error::DockerResponseServerError {
                    status_code: 404, ..
                } => RemoteError::NotFound(format!("容器不存在: {name}")),
                _ => classify_docker_error(&e),
            })?;
        let running = info.state.and_then(|state| state.running).unwrap_or(false);
        Ok(Self {
            client,
            container: name.to_owned(),
            running,
            truncated: Cell::new(false),
        })
    }

    pub(crate) fn container(&self) -> &str {
        &self.container
    }

    pub(crate) fn is_running(&self) -> bool {
        self.running
    }

    /// archive API：下载 `path` 的 tar 流；超过 `cap` 时截断并标记
    /// `truncated`（DOCKER-CONTRACT §3 `complete:false` 等价状态）。
    fn download_tar(&self, path: &Path, cap: usize) -> Result<Vec<u8>, RemoteError> {
        use bollard::query_parameters::DownloadFromContainerOptionsBuilder;
        use futures_util::StreamExt;
        let path_str = path.to_string_lossy().replace('\\', "/");
        let options = DownloadFromContainerOptionsBuilder::default()
            .path(&path_str)
            .build();
        let mut stream = self
            .client
            .docker()
            .download_from_container(&self.container, Some(options));
        self.client.block_on(async {
            let mut buf = Vec::new();
            while let Some(chunk) = stream.next().await {
                let chunk = chunk.map_err(|e| classify_docker_error(&e))?;
                if buf.len() + chunk.len() > cap {
                    self.truncated.set(true);
                    break;
                }
                buf.extend_from_slice(&chunk);
            }
            Ok(buf)
        })
    }

    fn list_archive(&self, path: &Path) -> Result<Vec<RemoteEntry>, RemoteError> {
        let bytes = self.download_tar(path, LIST_CAP)?;
        // 截断时尾部条目可能不完整：保留已解析条目并容忍 EOF。
        parse_tar_listing_impl(&bytes, path, self.truncated.get())
    }

    /// DOCKER-3：exec 优先——GNU find `-printf` NUL 分隔输出（元数据完整）。
    /// busybox/distroless 无 `-printf` 或解析失败时由调用方回退 archive。
    fn list_exec(&self, path: &Path) -> Result<Vec<RemoteEntry>, RemoteError> {
        let dir = path.to_string_lossy().replace('\\', "/");
        let (stdout, code) = self.exec_capture(&[
            "find",
            &dir,
            "-mindepth",
            "1",
            "-maxdepth",
            "1",
            "-printf",
            "%f\0%y\0%s\0%T@\0%m\0%l\0",
        ])?;
        if code != 0 {
            return Err(RemoteError::Other(format!("exec find 退出码 {code}")));
        }
        parse_find_printf(&String::from_utf8_lossy(&stdout))
    }

    /// DOCKER-5：容器内执行命令并要求退出码 0（参数直传，不经 shell，
    /// 路径含空格安全）。
    fn exec_ok(&self, cmd: &[&str]) -> Result<(), RemoteError> {
        let (_, code) = self.exec_capture(cmd)?;
        if code == 0 {
            Ok(())
        } else {
            Err(RemoteError::Other(format!(
                "exec `{}` 退出码 {code}",
                cmd.join(" ")
            )))
        }
    }

    /// DOCKER-5：写操作前置条件——非运行容器只读（DOCKER-CONTRACT §7）。
    fn ensure_writable(&self) -> Result<(), RemoteError> {
        if self.running {
            Ok(())
        } else {
            Err(RemoteError::PermissionDenied(
                "容器未运行：只读浏览（DOCKER-CONTRACT §7）".to_owned(),
            ))
        }
    }

    /// DOCKER-5：单文件 tar 流（upload_to_container 解压到目标目录）。
    fn upload_file(&self, path: &Path, data: &[u8]) -> Result<(), RemoteError> {
        use bollard::query_parameters::UploadToContainerOptionsBuilder;
        self.ensure_writable()?;
        let name = path
            .file_name()
            .ok_or_else(|| RemoteError::Other(format!("无效路径: {}", path.display())))?
            .to_string_lossy()
            .into_owned();
        let mut builder = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_mtime(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        );
        header.set_entry_type(tar::EntryType::Regular);
        header.set_cksum();
        builder
            .append_data(&mut header, &name, data)
            .map_err(|e| RemoteError::Other(format!("tar 打包失败: {e}")))?;
        let tar = builder
            .into_inner()
            .map_err(|e| RemoteError::Other(format!("tar 打包失败: {e}")))?;
        let parent = path.parent().unwrap_or(Path::new("/"));
        let parent_str = parent.to_string_lossy().replace('\\', "/");
        let options = UploadToContainerOptionsBuilder::default()
            .path(&parent_str)
            .build();
        self.client
            .block_on(self.client.docker().upload_to_container(
                &self.container,
                Some(options),
                bollard::body_full(tar.into()),
            ))
            .map_err(|e| classify_docker_error(&e))
    }

    /// DOCKER-4：exec 元数据（GNU/busybox stat）。
    fn metadata_exec(&self, path: &Path) -> Result<RemoteMeta, RemoteError> {
        let p = path.to_string_lossy().replace('\\', "/");
        let (out, code) = self.exec_capture(&["stat", "-c", "%s\0%Y\0%F\0", &p])?;
        if code != 0 {
            return Err(RemoteError::Other(format!("exec stat 退出码 {code}")));
        }
        let text = String::from_utf8_lossy(&out);
        let mut fields = text.split('\0');
        let size: u64 = fields
            .next()
            .and_then(|f| f.parse().ok())
            .ok_or_else(|| RemoteError::Other("exec stat 大小解析失败".to_owned()))?;
        let mtime: u64 = fields
            .next()
            .and_then(|f| f.parse().ok())
            .ok_or_else(|| RemoteError::Other("exec stat mtime 解析失败".to_owned()))?;
        let kind = fields.next().unwrap_or("");
        Ok(RemoteMeta {
            size,
            mtime,
            is_dir: kind.starts_with("directory"),
        })
    }

    /// DOCKER-4：archive 元数据——tar 首条目头即目标本身。
    fn metadata_archive(&self, path: &Path) -> Result<RemoteMeta, RemoteError> {
        let bytes = self.download_tar(path, 1024 * 1024)?;
        let mut ar = tar::Archive::new(bytes.as_slice());
        let entries = ar
            .entries()
            .map_err(|e| RemoteError::Other(format!("tar 解析失败: {e}")))?;
        if let Some(entry) = entries.into_iter().next() {
            let entry = entry.map_err(|e| RemoteError::Other(format!("tar 条目解析失败: {e}")))?;
            let header = entry.header();
            return Ok(RemoteMeta {
                size: header.size().unwrap_or(0),
                mtime: header.mtime().unwrap_or(0),
                is_dir: header.entry_type().is_dir(),
            });
        }
        Err(RemoteError::NotFound(format!(
            "容器内路径不存在: {}",
            path.display()
        )))
    }

    /// DOCKER-4：exec 读取（head -c 限制，二进制安全）。
    fn read_exec(&self, path: &Path) -> Result<Vec<u8>, RemoteError> {
        let p = path.to_string_lossy().replace('\\', "/");
        let cap = (PREVIEW_LIMIT + 1).to_string();
        let (out, code) = self.exec_capture(&["head", "-c", &cap, &p])?;
        if code != 0 {
            return Err(RemoteError::Other(format!("exec head 退出码 {code}")));
        }
        Ok(out)
    }

    /// DOCKER-4：archive 读取单个成员（受 `limit` 字节约束）。
    fn read_archive_cap(&self, path: &Path, limit: usize) -> Result<Vec<u8>, RemoteError> {
        use std::io::Read;
        let cap = limit.saturating_add(4096);
        let bytes = self.download_tar(path, cap)?;
        let mut ar = tar::Archive::new(bytes.as_slice());
        let entries = ar
            .entries()
            .map_err(|e| RemoteError::Other(format!("tar 解析失败: {e}")))?;
        for entry in entries {
            let entry = match entry {
                Ok(e) => e,
                Err(_) => break,
            };
            if entry.header().entry_type().is_dir() {
                continue;
            }
            let mut data = Vec::new();
            entry
                .take(limit as u64)
                .read_to_end(&mut data)
                .map_err(|e| RemoteError::Other(format!("tar 成员读取失败: {e}")))?;
            return Ok(data);
        }
        Err(RemoteError::NotFound(format!(
            "容器内文件不存在: {}",
            path.display()
        )))
    }

    fn read_archive(&self, path: &Path) -> Result<Vec<u8>, RemoteError> {
        self.read_archive_cap(path, PREVIEW_LIMIT)
    }

    /// DOCKER-5：exec 范围读取（dd；优先 1 MiB 块，未对齐时按字节跳过）。
    fn read_range_exec(&self, path: &Path, offset: u64, len: u64) -> Result<Vec<u8>, RemoteError> {
        if len == 0 {
            return Ok(Vec::new());
        }
        let p = path.to_string_lossy().replace('\\', "/");
        const BS: u64 = 1024 * 1024;
        let (bs, skip, count) = if offset.is_multiple_of(BS) {
            (BS, offset / BS, len.div_ceil(BS))
        } else {
            (1, offset, len)
        };
        let if_arg = format!("if={p}");
        let bs_arg = format!("bs={bs}");
        let skip_arg = format!("skip={skip}");
        let count_arg = format!("count={count}");
        let (out, code) = self.exec_capture(&["dd", &if_arg, &bs_arg, &skip_arg, &count_arg])?;
        if code != 0 {
            return Err(RemoteError::Other(format!("exec dd 退出码 {code}")));
        }
        let out = out.into_iter().take(len as usize).collect();
        Ok(out)
    }

    /// 在容器内执行命令并捕获 stdout 与退出码。
    fn exec_capture(&self, cmd: &[&str]) -> Result<(Vec<u8>, i64), RemoteError> {
        use futures_util::StreamExt;
        let config = ExecConfig {
            cmd: Some(cmd.iter().map(|c| (*c).to_owned()).collect()),
            attach_stdout: Some(true),
            attach_stderr: Some(true),
            ..Default::default()
        };
        let created = self
            .client
            .block_on(self.client.docker().create_exec(&self.container, config))
            .map_err(|e| classify_docker_error(&e))?;
        let started = self
            .client
            .block_on(self.client.docker().start_exec(&created.id, None))
            .map_err(|e| classify_docker_error(&e))?;
        let mut stdout = Vec::new();
        if let StartExecResults::Attached { mut output, .. } = started {
            self.client.block_on(async {
                while let Some(chunk) = output.next().await {
                    match chunk.map_err(|e| classify_docker_error(&e))? {
                        LogOutput::StdOut { message } | LogOutput::Console { message } => {
                            stdout.extend_from_slice(&message);
                        }
                        _ => {}
                    }
                }
                Ok::<(), RemoteError>(())
            })?;
        }
        let inspect = self
            .client
            .block_on(self.client.docker().inspect_exec(&created.id))
            .map_err(|e| classify_docker_error(&e))?;
        Ok((stdout, inspect.exit_code.unwrap_or(-1)))
    }
}

/// 从 archive tar 流解析 `base` 目录的直接子项（纯函数，便于回归）。
/// Docker 返回的成员路径含基准目录名（如 `etc/passwd`）；根目录为相对路径。
pub(crate) fn parse_tar_listing(
    bytes: &[u8],
    base: &Path,
) -> Result<Vec<RemoteEntry>, RemoteError> {
    parse_tar_listing_impl(bytes, base, false)
}

/// `tolerate_eof`：流被上限截断时容忍尾部不完整条目（保留已解析部分）。
fn parse_tar_listing_impl(
    bytes: &[u8],
    base: &Path,
    tolerate_eof: bool,
) -> Result<Vec<RemoteEntry>, RemoteError> {
    let base_name = base.file_name().map(|n| n.to_owned());
    let mut ar = tar::Archive::new(bytes);
    let entries = ar
        .entries()
        .map_err(|e| RemoteError::Other(format!("tar 解析失败: {e}")))?;
    let mut out: Vec<RemoteEntry> = Vec::new();
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) if tolerate_eof => break,
            Err(e) => return Err(RemoteError::Other(format!("tar 条目解析失败: {e}"))),
        };
        let path = entry
            .path()
            .map_err(|e| RemoteError::Other(format!("tar 路径解析失败: {e}")))?;
        let comps: Vec<String> = path
            .components()
            .filter_map(|c| match c {
                Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect();
        let rest: &[String] = match (&base_name, comps.as_slice()) {
            (Some(base), [first, rest @ ..]) if first == &base.to_string_lossy() => rest,
            (Some(_), _) => continue,
            (None, all) => all,
        };
        if rest.len() != 1 {
            continue;
        }
        let header = entry.header();
        out.push(RemoteEntry {
            name: rest[0].clone(),
            is_dir: header.entry_type().is_dir(),
            size: header.size().unwrap_or(0),
            mtime: header.mtime().unwrap_or(0),
        });
    }
    out.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.cmp(&b.name)));
    out.dedup_by(|a, b| a.name == b.name);
    Ok(out)
}

/// DOCKER-3：解析 GNU find `-printf '%f\\0%y\\0%s\\0%T@\\0%m\\0%l\\0'` 输出。
/// 字段数不完整/非法即报错（调用方回退 archive，不产出错误条目）。
pub(crate) fn parse_find_printf(out: &str) -> Result<Vec<RemoteEntry>, RemoteError> {
    let fields: Vec<&str> = out.split('\0').collect();
    // 末尾 NUL 产生一个空尾字段。
    let fields = fields.strip_suffix(&[""]).unwrap_or(&fields);
    if !fields.len().is_multiple_of(6) {
        return Err(RemoteError::Other(format!(
            "exec 输出字段数 {} 不是 6 的倍数",
            fields.len()
        )));
    }
    let mut entries = Vec::with_capacity(fields.len() / 6);
    for chunk in fields.chunks(6) {
        let name = chunk[0];
        if name.is_empty() {
            return Err(RemoteError::Other("exec 输出空文件名".to_owned()));
        }
        let kind = chunk[1];
        let size: u64 = chunk[2]
            .parse()
            .map_err(|e| RemoteError::Other(format!("exec 大小解析失败: {e}")))?;
        let mtime: u64 = chunk[3]
            .split('.')
            .next()
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| RemoteError::Other("exec mtime 解析失败".to_owned()))?;
        entries.push(RemoteEntry {
            name: name.to_owned(),
            is_dir: kind == "d",
            size,
            mtime,
        });
    }
    entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.cmp(&b.name)));
    Ok(entries)
}

impl RemoteFs for DockerFs {
    fn list(&self, path: &Path) -> Result<Vec<RemoteEntry>, RemoteError> {
        self.truncated.set(false);
        if self.running
            && let Ok(entries) = self.list_exec(path)
        {
            return Ok(entries);
        }
        self.list_archive(path)
    }

    fn write(&self, path: &Path, data: &[u8]) -> Result<(), RemoteError> {
        self.upload_file(path, data)
    }

    fn create_dir(&self, path: &Path) -> Result<(), RemoteError> {
        self.ensure_writable()?;
        let p = path.to_string_lossy().replace('\\', "/");
        self.exec_ok(&["mkdir", "-p", &p])
    }

    fn remove_permanent(&self, path: &Path) -> Result<(), RemoteError> {
        self.ensure_writable()?;
        let p = path.to_string_lossy().replace('\\', "/");
        self.exec_ok(&["rm", "-f", &p])
    }

    fn remove_dir(&self, path: &Path) -> Result<(), RemoteError> {
        self.ensure_writable()?;
        let p = path.to_string_lossy().replace('\\', "/");
        self.exec_ok(&["rmdir", &p])
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<(), RemoteError> {
        self.ensure_writable()?;
        let a = from.to_string_lossy().replace('\\', "/");
        let b = to.to_string_lossy().replace('\\', "/");
        self.exec_ok(&["mv", &a, &b])
    }

    /// DOCKER-3：archive 列表因 LIST_CAP 截断时为 true（调用方提示不完整）。
    fn list_truncated(&self) -> bool {
        self.truncated.get()
    }

    fn read(&self, path: &Path) -> Result<Vec<u8>, RemoteError> {
        // DOCKER-4：先看元数据——超过 PREVIEW_LIMIT 只给可读错误（仅元数据可用），
        // 不静默截断也不拉取全文。
        let meta = self.metadata(path)?;
        if meta.is_dir {
            return Err(RemoteError::Other(format!(
                "是目录，不能读取: {}",
                path.display()
            )));
        }
        if meta.size > PREVIEW_LIMIT as u64 {
            return Err(RemoteError::Other(format!(
                "文件大小 {} 超过预览上限 {} 字节（仅显示元数据）",
                meta.size, PREVIEW_LIMIT
            )));
        }
        if self.running
            && let Ok(data) = self.read_exec(path)
        {
            return Ok(data);
        }
        self.read_archive(path)
    }

    fn read_range(&self, path: &Path, offset: u64, len: u64) -> Result<Vec<u8>, RemoteError> {
        if len == 0 {
            return Ok(Vec::new());
        }
        let meta = self.metadata(path)?;
        if meta.is_dir {
            return Err(RemoteError::Other(format!(
                "是目录，不能读取: {}",
                path.display()
            )));
        }
        if self.running
            && let Ok(chunk) = self.read_range_exec(path, offset, len)
        {
            return Ok(chunk);
        }
        // archive 回退：整成员读取有上限（不静默截断）。
        if meta.size > UNDO_MAX_BYTES {
            return Err(RemoteError::Other(format!(
                "只读容器文件 {} 字节超过上限 {}（无法范围读取）",
                meta.size, UNDO_MAX_BYTES
            )));
        }
        let data = self.read_archive_cap(path, meta.size as usize)?;
        let start = (offset as usize).min(data.len());
        let end = start.saturating_add(len as usize).min(data.len());
        Ok(data[start..end].to_vec())
    }

    fn metadata(&self, path: &Path) -> Result<RemoteMeta, RemoteError> {
        if self.running
            && let Ok(meta) = self.metadata_exec(path)
        {
            return Ok(meta);
        }
        self.metadata_archive(path)
    }

    fn is_read_only(&self) -> bool {
        !self.running
    }

    fn move_to_trash(&self, path: &Path) -> Result<std::path::PathBuf, RemoteError> {
        // DOCKER-5：远端 dd 可恢复删除——容器内 /tmp/rvifm-trash 暂存。
        self.ensure_writable()?;
        let base = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "item".to_owned());
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let trash = PathBuf::from(format!("/tmp/rvifm-trash/{base}.rvt{nanos}"));
        let dir = trash.parent().unwrap_or(Path::new("/tmp/rvifm-trash"));
        let dir_s = dir.to_string_lossy().replace('\\', "/");
        self.exec_ok(&["mkdir", "-p", &dir_s])?;
        let from = path.to_string_lossy().replace('\\', "/");
        let to = trash.to_string_lossy().replace('\\', "/");
        self.exec_ok(&["mv", &from, &to])?;
        Ok(trash)
    }

    fn restore_from_trash(&self, trash_path: &Path, orig: &Path) -> Result<(), RemoteError> {
        self.ensure_writable()?;
        let from = trash_path.to_string_lossy().replace('\\', "/");
        let to = orig.to_string_lossy().replace('\\', "/");
        self.exec_ok(&["mv", &from, &to])
    }
}

/// 连接探测得到的 Docker 客户端与桥接运行时。
pub(crate) struct DockerClient {
    docker: Docker,
    runtime: tokio::runtime::Runtime,
}

impl std::fmt::Debug for DockerClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DockerClient").finish_non_exhaustive()
    }
}

impl DockerClient {
    /// 连接本机 Docker daemon 并 `ping` 探测可达性/权限。
    /// 失败返回可读 [`RemoteError`]（连接失败 / 权限不足）。
    pub(crate) fn connect() -> Result<Self, RemoteError> {
        let docker = Docker::connect_with_local_defaults().map_err(|e| {
            RemoteError::Connect(format!(
                "Docker daemon 客户端初始化失败（检查 DOCKER_HOST）: {e}"
            ))
        })?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| RemoteError::Other(format!("tokio runtime 启动失败: {e}")))?;
        runtime
            .block_on(docker.ping())
            .map_err(|e| classify_docker_error(&e))?;
        Ok(Self { docker, runtime })
    }

    /// bollard 客户端句柄。
    pub(crate) fn docker(&self) -> &Docker {
        &self.docker
    }

    /// 在桥接运行时上执行异步 Docker 调用。
    pub(crate) fn block_on<F: std::future::Future>(&self, f: F) -> F::Output {
        self.runtime.block_on(f)
    }

    /// 列出全部容器（运行中 + 已停止），供 `:docker` 选择器使用。
    /// DOCKER-UI-2：停止容器（已停止按成功处理）。
    pub(crate) fn stop_container(&self, name: &str) -> Result<(), RemoteError> {
        let options = bollard::query_parameters::StopContainerOptionsBuilder::default().build();
        self.block_on(self.docker.stop_container(name, Some(options)))
            .map(|_| ())
            .map_err(|e| classify_docker_error(&e))
    }

    /// DOCKER-UI-2：强制删除容器（调用方先 stop；不清理卷）。
    pub(crate) fn remove_container(&self, name: &str) -> Result<(), RemoteError> {
        let options = bollard::query_parameters::RemoveContainerOptionsBuilder::default()
            .force(true)
            .build();
        self.block_on(self.docker.remove_container(name, Some(options)))
            .map_err(|e| classify_docker_error(&e))
    }

    pub(crate) fn list_containers(&self) -> Result<Vec<DockerContainer>, RemoteError> {
        use bollard::query_parameters::ListContainersOptionsBuilder;
        let options = ListContainersOptionsBuilder::default().all(true).build();
        let summaries = self
            .block_on(self.docker.list_containers(Some(options)))
            .map_err(|e| classify_docker_error(&e))?;
        Ok(summaries
            .into_iter()
            .map(|c| DockerContainer {
                name: c
                    .names
                    .unwrap_or_default()
                    .first()
                    .map(|n| n.trim_start_matches('/').to_owned())
                    .unwrap_or_else(|| c.id.unwrap_or_default().chars().take(12).collect()),
                status: c.status.unwrap_or_else(|| "unknown".to_owned()),
                image: c.image.unwrap_or_default(),
            })
            .collect())
    }
}

/// 把 bollard 错误分类为可读 [`RemoteError`]（DOCKER-CONTRACT §7）。
pub(crate) fn classify_docker_error(e: &bollard::errors::Error) -> RemoteError {
    match e {
        bollard::errors::Error::IOError { err }
            if err.kind() == std::io::ErrorKind::PermissionDenied =>
        {
            RemoteError::PermissionDenied(format!(
                "Docker socket 权限不足（确认当前用户可访问 /var/run/docker.sock 或 DOCKER_HOST）: {err}"
            ))
        }
        bollard::errors::Error::IOError { err } => RemoteError::Connect(format!(
            "Docker daemon 不可达（检查 DOCKER_HOST 或 socket 是否存在）: {err}"
        )),
        bollard::errors::Error::DockerResponseServerError {
            status_code,
            message,
        } => match status_code {
            401 | 403 => {
                RemoteError::PermissionDenied(format!("Docker daemon 拒绝访问: {message}"))
            }
            404 => RemoteError::NotFound(format!("Docker 对象不存在: {message}")),
            _ => RemoteError::Other(format!("Docker daemon 错误 {status_code}: {message}")),
        },
        bollard::errors::Error::RequestTimeoutError => {
            RemoteError::Timeout("Docker daemon 请求超时".to_owned())
        }
        other => RemoteError::Connect(format!("Docker daemon 连接失败: {other}")),
    }
}

/// remote 标识是否属于 Docker（`docker:<name>`）。
pub(crate) fn is_docker_remote(remote: &str) -> bool {
    remote.starts_with(DOCKER_PREFIX)
}

/// 从 `docker:<name>` 取容器名。
pub(crate) fn container_name(remote: &str) -> Option<&str> {
    remote
        .strip_prefix(DOCKER_PREFIX)
        .map(str::trim)
        .filter(|n| !n.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn docker_1_remote_prefix_and_container_name() {
        assert!(is_docker_remote("docker:web"));
        assert!(!is_docker_remote("sftp-web"));
        assert_eq!(container_name("docker:web"), Some("web"));
        assert_eq!(container_name("docker:"), None);
        assert_eq!(container_name("docker:  "), None);
        assert_eq!(container_name("web"), None);
    }

    #[test]
    fn docker_1_error_classification_readable() {
        let perm = classify_docker_error(&bollard::errors::Error::IOError {
            err: std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied"),
        });
        assert!(matches!(perm, RemoteError::PermissionDenied(_)));
        assert!(perm.to_string().contains("权限不足"));

        let missing = classify_docker_error(&bollard::errors::Error::IOError {
            err: std::io::Error::new(std::io::ErrorKind::NotFound, "no socket"),
        });
        assert!(matches!(missing, RemoteError::Connect(_)));
        assert!(missing.to_string().contains("DOCKER_HOST"));

        let server = classify_docker_error(&bollard::errors::Error::DockerResponseServerError {
            status_code: 404,
            message: "no such container".to_owned(),
        });
        assert!(matches!(server, RemoteError::NotFound(_)));

        let timeout = classify_docker_error(&bollard::errors::Error::RequestTimeoutError);
        assert!(matches!(timeout, RemoteError::Timeout(_)));
    }

    #[test]
    fn docker_2_parse_tar_listing_direct_children_only() {
        // 构造 tar：base/、base/a.txt、base/sub/、base/sub/inner、base/sp ace、base/link -> a.txt
        let mut builder = tar::Builder::new(Vec::new());
        let mut add = |path: &str, data: &[u8], dir: bool, link: bool| {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mtime(1_700_000_000);
            header.set_mode(0o644);
            if dir {
                header.set_entry_type(tar::EntryType::Directory);
            } else if link {
                header.set_entry_type(tar::EntryType::Symlink);
                header.set_link_name("a.txt").unwrap();
            } else {
                header.set_entry_type(tar::EntryType::Regular);
            }
            header.set_cksum();
            builder.append_data(&mut header, path, data).unwrap();
        };
        add("etc/", b"", true, false);
        add("etc/a.txt", b"hello", false, false);
        add("etc/sub/", b"", true, false);
        add("etc/sub/inner", b"x", false, false);
        add("etc/sp ace", b"y", false, false);
        add("etc/link", b"", false, true);
        let bytes = builder.into_inner().unwrap();

        let entries = parse_tar_listing(&bytes, Path::new("/etc")).unwrap();
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["sub", "a.txt", "link", "sp ace"],
            "目录优先、仅直接子项"
        );
        let a = entries.iter().find(|e| e.name == "a.txt").unwrap();
        assert_eq!(a.size, 5);
        assert_eq!(a.mtime, 1_700_000_000);
        assert!(!a.is_dir);
        assert!(entries.iter().find(|e| e.name == "sub").unwrap().is_dir);
        let sp = entries.iter().find(|e| e.name == "sp ace").unwrap();
        assert_eq!(sp.size, 1, "含空格文件名不错乱");

        // 根目录：相对路径直接作为子项。
        let mut builder = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_size(0);
        header.set_entry_type(tar::EntryType::Directory);
        header.set_cksum();
        builder.append_data(&mut header, "bin/", &b""[..]).unwrap();
        let root_bytes = builder.into_inner().unwrap();
        let root = parse_tar_listing(&root_bytes, Path::new("/")).unwrap();
        assert_eq!(root.len(), 1);
        assert_eq!(root[0].name, "bin");
        assert!(root[0].is_dir);
    }

    #[test]
    fn docker_3_parse_find_printf_robust_names() {
        // GNU find 输出：名含空格/中文、目录、符号链接；NUL 分隔。
        let out = concat!(
            "sp ace\x00f\x005\x001700000000.123\x00644\x00\x00",
            "sub dir\x00d\x000\x001700000001.5\x00755\x00\x00",
            "link\x00l\x003\x001700000002\x00777\x00target\x00",
        );
        let entries = parse_find_printf(out).unwrap();
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["sub dir", "link", "sp ace"],
            "目录优先、名称原样"
        );
        let sp = entries.iter().find(|e| e.name == "sp ace").unwrap();
        assert_eq!(sp.size, 5);
        assert_eq!(sp.mtime, 1_700_000_000);
        assert!(!sp.is_dir);
        assert!(entries.iter().find(|e| e.name == "sub dir").unwrap().is_dir);
        // 字段数不合法 → Err（调用方回退 archive）。
        assert!(parse_find_printf("a\x00f\x001\x00").is_err());
    }

    /// DOCKER-3：有本地测试容器时验证 exec 优先或 archive 回退。
    /// 手动准备：`docker run -d --name rvifm-docker-test --entrypoint sleep caddy:2.9.1 300`
    /// （GNU find 走 exec）或 `busybox sleep 300`（无 -printf 走 archive）。
    #[test]
    fn docker_3_exec_or_archive_list_when_test_container_available() {
        let Ok(fs) = DockerFs::connect("rvifm-docker-test") else {
            return;
        };
        if !fs.is_running() {
            return;
        }
        match fs.list_exec(Path::new("/")) {
            Ok(entries) => {
                // GNU find：元数据完整（mtime 非零）。
                assert!(entries.iter().any(|e| e.name == "etc" && e.is_dir));
                assert!(entries.iter().any(|e| e.mtime > 0));
            }
            Err(_) => {
                // busybox/distroless：必须回退 archive 且可用。
                let entries = fs.list(Path::new("/")).expect("archive 回退");
                assert!(entries.iter().any(|e| e.name == "bin" || e.name == "etc"));
                // 大镜像的整树 tar 可能超 LIST_CAP：允许 truncated，但不得 panic
                // 且已解析条目仍可用（DOCKER-CONTRACT §3 complete:false 语义）。
            }
        }
    }

    /// DOCKER-5：有可写测试容器时 write/rename/remove 往返可用；否则跳过。
    /// 手动准备：`docker run -d --name rvifm-docker-test busybox sleep 300`
    #[test]
    fn docker_5_write_rename_remove_roundtrip_when_test_container_available() {
        let Ok(fs) = DockerFs::connect("rvifm-docker-test") else {
            return;
        };
        if !fs.is_running() {
            return;
        }
        let dir = Path::new("/tmp/rvifm-docker-test");
        fs.create_dir(dir).expect("mkdir");
        let file = dir.join("a b.txt");
        fs.write(&file, b"hello docker\n").expect("write");
        assert_eq!(fs.read(&file).unwrap(), b"hello docker\n");
        let renamed = dir.join("c.txt");
        fs.rename(&file, &renamed).expect("rename");
        assert!(fs.metadata(&renamed).unwrap().size > 0);
        fs.remove_permanent(&renamed).expect("rm");
        assert!(fs.metadata(&renamed).is_err());
        fs.remove_dir(dir).expect("rmdir");
    }

    /// DOCKER-5：容器内 dd 可恢复删除（move_to_trash → restore_from_trash）。
    #[test]
    fn docker_5_trash_roundtrip_when_test_container_available() {
        let Ok(fs) = DockerFs::connect("rvifm-docker-test") else {
            return;
        };
        if !fs.is_running() {
            return;
        }
        let dir = Path::new("/tmp/rvifm-docker-trash-test");
        fs.create_dir(dir).expect("mkdir");
        let file = dir.join("del.txt");
        fs.write(&file, b"bye\n").expect("write");
        let trash = fs.move_to_trash(&file).expect("move_to_trash");
        assert!(fs.metadata(&file).is_err(), "原路径已移走");
        assert!(fs.metadata(&trash).unwrap().size == 4);
        fs.restore_from_trash(&trash, &file).expect("restore");
        assert_eq!(fs.read(&file).unwrap(), b"bye\n");
        fs.remove_permanent(&file).expect("rm");
        fs.remove_dir(dir).expect("rmdir");
    }

    /// DOCKER-4/5：超过 PREVIEW_LIMIT 的 read 返回可读错误（不静默截断），
    /// read_range 仍可范围读取。
    #[test]
    fn docker_4_read_limit_and_range_when_test_container_available() {
        let Ok(fs) = DockerFs::connect("rvifm-docker-test") else {
            return;
        };
        if !fs.is_running() {
            return;
        }
        let dir = Path::new("/tmp/rvifm-docker-big-test");
        fs.create_dir(dir).expect("mkdir");
        let file = dir.join("big.bin");
        let data: Vec<u8> = (0..(PREVIEW_LIMIT + 4096))
            .map(|i| (i % 251) as u8)
            .collect();
        fs.write(&file, &data).expect("write big");
        assert!(fs.metadata(&file).unwrap().size > PREVIEW_LIMIT as u64);
        let err = fs.read(&file).unwrap_err();
        assert!(err.to_string().contains("预览上限"), "{err}");
        let chunk = fs.read_range(&file, 1024, 64).unwrap();
        assert_eq!(chunk, data[1024..1088]);
        fs.remove_permanent(&file).expect("rm");
        fs.remove_dir(dir).expect("rmdir");
    }

    /// 非运行容器写操作必须只读拒绝。
    #[test]
    fn docker_5_stopped_container_is_read_only() {
        // 用不存在的容器无法构造 DockerFs；此处用真实已停止容器（v2raya）
        // 可用时验证，否则跳过。
        let Ok(fs) = DockerFs::connect("v2raya") else {
            return;
        };
        if fs.is_running() {
            return;
        }
        assert!(matches!(
            fs.write(Path::new("/tmp/x"), b"x"),
            Err(RemoteError::PermissionDenied(_))
        ));
    }

    /// DOCKER-4：有本地测试容器时 read/metadata 可用；否则跳过。
    /// 手动准备：`docker run -d --name rvifm-docker-test busybox sleep 300`
    #[test]
    fn docker_4_read_and_metadata_when_test_container_available() {
        let Ok(fs) = DockerFs::connect("rvifm-docker-test") else {
            return;
        };
        if !fs.is_running() {
            return;
        }
        let meta = fs.metadata(Path::new("/etc")).expect("metadata /etc");
        assert!(meta.is_dir);
        let data = fs.read(Path::new("/etc/hostname")).expect("read hostname");
        assert!(!data.is_empty(), "hostname 非空");
        assert!(data.len() <= PREVIEW_LIMIT, "受 PREVIEW_LIMIT 约束");
        assert!(!String::from_utf8_lossy(&data).contains('\n') || data.len() < PREVIEW_LIMIT);
    }

    #[test]
    fn docker_5_undo_boundary_respects_size_limit() {
        assert!(undo_eligible("docker:web", UNDO_MAX_BYTES));
        assert!(!undo_eligible("docker:web", UNDO_MAX_BYTES + 1));
        // 非 Docker 后端不受该上限影响。
        assert!(undo_eligible("sftp-dev", u64::MAX));
    }

    /// DOCKER-2：容器不存在 → NotFound（无 daemon 时跳过，CI 无 Docker）。
    #[test]
    fn docker_2_connect_unknown_container_is_not_found_when_daemon_available() {
        match DockerFs::connect("rvifm-no-such-container") {
            Err(RemoteError::NotFound(m)) => assert!(m.contains("容器不存在"), "{m}"),
            Err(
                RemoteError::Connect(_)
                | RemoteError::PermissionDenied(_)
                | RemoteError::Timeout(_),
            ) => {
                // 无 daemon / 无权限：跳过（错误分类已由 docker_1 覆盖）。
            }
            other => panic!("意外结果: {other:?}"),
        }
    }

    /// DOCKER-2：有本地测试容器时 archive 列表可用；否则跳过。
    /// 手动准备：`docker run -d --name rvifm-docker-test busybox sleep 300`
    #[test]
    fn docker_2_list_busybox_root_when_test_container_available() {
        let Ok(fs) = DockerFs::connect("rvifm-docker-test") else {
            return;
        };
        if !fs.is_running() {
            return;
        }
        let entries = fs.list(Path::new("/")).expect("列容器根目录");
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"bin"), "busybox 根目录应含 bin: {names:?}");
        assert!(
            entries.iter().find(|e| e.name == "bin").unwrap().is_dir,
            "bin 应为目录"
        );
    }

    /// 本机有 Docker daemon 时探测成功；无 daemon（CI/其它机器）时跳过，
    /// 不把宿主环境差异变成失败（连接失败分类已由上一测试覆盖）。
    #[test]
    fn docker_1_connect_probe_when_daemon_available() {
        match DockerClient::connect() {
            Ok(client) => {
                let info = client
                    .block_on(client.docker().ping())
                    .expect("ping after successful connect");
                assert!(!info.is_empty());
            }
            Err(e) => {
                assert!(
                    matches!(
                        e,
                        RemoteError::Connect(_)
                            | RemoteError::PermissionDenied(_)
                            | RemoteError::Timeout(_)
                    ),
                    "无 daemon 时应为可读连接类错误: {e}"
                );
            }
        }
    }
}
