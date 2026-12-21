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
use std::path::{Component, Path};

/// remote 标识前缀：`docker:<container-name>`。
pub(crate) const DOCKER_PREFIX: &str = "docker:";

/// DOCKER-CONTRACT §3：archive 列表 tar 流上限（16 MiB）。
pub(crate) const LIST_CAP: usize = 16 * 1024 * 1024;

/// DOCKER-CONTRACT §4：预览读取上限（512 KiB）。
pub(crate) const PREVIEW_LIMIT: usize = 512 * 1024;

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
        })
    }

    pub(crate) fn container(&self) -> &str {
        &self.container
    }

    pub(crate) fn is_running(&self) -> bool {
        self.running
    }

    /// archive API：下载 `path` 的 tar 流（有上限）。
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
                    return Err(RemoteError::Other(format!(
                        "Docker tar 流超过上限 {cap} 字节（列表可能不完整）"
                    )));
                }
                buf.extend_from_slice(&chunk);
            }
            Ok(buf)
        })
    }

    fn list_archive(&self, path: &Path) -> Result<Vec<RemoteEntry>, RemoteError> {
        let bytes = self.download_tar(path, LIST_CAP)?;
        parse_tar_listing(&bytes, path)
    }
}

/// 从 archive tar 流解析 `base` 目录的直接子项（纯函数，便于回归）。
/// Docker 返回的成员路径含基准目录名（如 `etc/passwd`）；根目录为相对路径。
pub(crate) fn parse_tar_listing(
    bytes: &[u8],
    base: &Path,
) -> Result<Vec<RemoteEntry>, RemoteError> {
    let base_name = base.file_name().map(|n| n.to_owned());
    let mut ar = tar::Archive::new(bytes);
    let entries = ar
        .entries()
        .map_err(|e| RemoteError::Other(format!("tar 解析失败: {e}")))?;
    let mut out: Vec<RemoteEntry> = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| RemoteError::Other(format!("tar 条目解析失败: {e}")))?;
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

impl RemoteFs for DockerFs {
    fn list(&self, path: &Path) -> Result<Vec<RemoteEntry>, RemoteError> {
        self.list_archive(path)
    }

    fn read(&self, path: &Path) -> Result<Vec<u8>, RemoteError> {
        let _ = path;
        Err(RemoteError::Unimplemented("docker read（DOCKER-4）"))
    }

    fn metadata(&self, path: &Path) -> Result<RemoteMeta, RemoteError> {
        let _ = path;
        Err(RemoteError::Unimplemented("docker metadata（DOCKER-4）"))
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
