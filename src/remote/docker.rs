//! DOCKER-1：Docker 容器 VFS 连接层（DOCKER-CONTRACT）。
//!
//! Docker 容器复用现有 [`super::RemoteFs`] 抽象，remote 标识为
//! `docker:<container-name>`，不新增 `Location` 变体。本模块先落地 daemon
//! 连接与权限探测；列表/预览/复制/编辑在后续任务填充。
//!
//! 同步 `RemoteFs` 方法与异步 bollard API 之间用内部 tokio Runtime
//! `block_on` 桥接（与 SFTP actor 的运行时模式一致）。
// DOCKER-1 只落地连接探测；入口/列表在 DOCKER-2/3 接线前这些项仅测试使用。
#![cfg_attr(not(test), allow(dead_code))]

use super::RemoteError;
use bollard::Docker;

/// remote 标识前缀：`docker:<container-name>`。
pub(crate) const DOCKER_PREFIX: &str = "docker:";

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
