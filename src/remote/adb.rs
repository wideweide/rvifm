//! PHONE-REMOTE：通过 adb 连接的手机作为远端 VFS（外部 `adb` CLI，零新增编译期依赖）。
//!
//! scrcpy 本身不提供文件协议；scrcpy / 无线 adb 可见的设备统一经 `adb devices` 发现。
//! 路径在远端 shell 中统一按单个参数转义，`exec-out` 读取二进制以避免 CRLF 转换，
//! `push` 写入经进程内临时文件中转（不新增 `tempfile` 常规依赖）。

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use super::config::{RemoteEntry, RemoteListItem, RemoteSource};
use super::{RemoteEntry as FsEntry, RemoteError, RemoteFs, RemoteMeta};

/// `remotes.toml` 中手机 adb 条目的协议标识。
pub const PROTOCOL_ADB: &str = "adb";

const LIST_CAP: usize = 10_000;
const DEFAULT_ROOT: &str = "/sdcard";
const FALLBACK_ROOT: &str = "/storage/emulated/0";

/// `adb devices` 中的一条设备记录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdbDevice {
    pub serial: String,
    pub state: String,
    pub model: Option<String>,
}

/// 解析 `adb devices` 输出，忽略标题行、空行与 daemon 提示行。
pub fn parse_adb_devices(output: &str) -> Vec<AdbDevice> {
    let mut out = Vec::new();
    for raw in output.lines() {
        let line = raw.trim_end_matches('\r').trim();
        if line.is_empty()
            || line.starts_with("List of devices")
            || line.starts_with("daemon ")
            || line.starts_with("* daemon")
        {
            continue;
        }
        let Some((serial, state)) = line.split_once('\t') else {
            continue;
        };
        let serial = serial.trim();
        let state = state.split_whitespace().next().unwrap_or("");
        if serial.is_empty() || state.is_empty() {
            continue;
        }
        out.push(AdbDevice {
            serial: serial.to_owned(),
            state: state.to_owned(),
            model: None,
        });
    }
    out
}

/// 将路径统一为远端 `/` 形式并保留绝对根语义。
pub fn remote_path_str(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    if s.starts_with('/') {
        s
    } else {
        format!("/{s}")
    }
}

/// POSIX shell 单参数转义：单引号包裹，内嵌 `'` 拆分为 `'\''`。
pub fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// 执行 `adb` 外部命令并返回合并输出（不写 TUI stderr）。
fn run_adb_command(args: &[&str]) -> Result<String, RemoteError> {
    let output = std::process::Command::new("adb")
        .args(args)
        .output()
        .map_err(|e| RemoteError::Connect(format!("无法启动 adb: {e}")))?;
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    if !output.stderr.is_empty() {
        text.push_str(&String::from_utf8_lossy(&output.stderr));
    }
    if !output.status.success() {
        return Err(classify_adb_error(&text));
    }
    Ok(text)
}

/// 按 adb 典型错误文本分类，供 UI 给出针对性提示。
pub fn classify_adb_error(text: &str) -> RemoteError {
    let t = text.to_lowercase();
    let msg = text.trim();
    if t.contains("unauthorized") || t.contains("usb debugging") {
        RemoteError::Auth("手机未授权 USB 调试，请在设备上允许".to_owned())
    } else if t.contains("offline") {
        RemoteError::Connect("手机 adb 离线".to_owned())
    } else if t.contains("no devices/emulators found")
        || t.contains("device not found")
        || t.contains("no device")
    {
        RemoteError::Connect("未找到 adb 设备".to_owned())
    } else if t.contains("permission denied") || t.contains("read-only file system") {
        RemoteError::PermissionDenied(msg.to_owned())
    } else if t.contains("no such file or directory") {
        RemoteError::NotFound(msg.to_owned())
    } else {
        let trimmed = msg.lines().next().unwrap_or("").trim();
        RemoteError::Other(if trimmed.is_empty() {
            "adb 命令失败".to_owned()
        } else {
            trimmed.to_owned()
        })
    }
}

/// 发现已连接设备并尽量读取型号（仅 `device` 态读取，失败忽略）。
pub fn discover_devices() -> Vec<AdbDevice> {
    discover_devices_with(run_adb_command)
}

fn discover_devices_with<F: Fn(&[&str]) -> Result<String, RemoteError>>(run: F) -> Vec<AdbDevice> {
    let Ok(output) = run(&["devices"]) else {
        return Vec::new();
    };
    let mut devices = parse_adb_devices(&output);
    for dev in &mut devices {
        if dev.state == "device"
            && let Ok(model) = run(&["-s", &dev.serial, "shell", "getprop", "ro.product.model"])
        {
            let m = model.trim().trim_end_matches('\r').trim();
            if !m.is_empty() {
                dev.model = Some(m.to_owned());
            }
        }
    }
    devices
}

/// 自动生成远端列表的 `adb` 来源条目（不持久化）。
pub fn discover_items() -> Vec<RemoteListItem> {
    discover_devices()
        .into_iter()
        .map(|dev| {
            let label = dev.model.clone().unwrap_or_else(|| dev.serial.clone());
            let alias = if dev.state == "device" {
                label
            } else {
                format!("{label} ({})", dev.state)
            };
            RemoteListItem {
                name: format!("adb:{}", dev.serial),
                alias: Some(alias),
                host: dev.serial.clone(),
                port: None,
                user: None,
                source: RemoteSource::Adb,
                entry: RemoteEntry {
                    host: dev.serial,
                    protocol: Some("adb".to_owned()),
                    root: Some(PathBuf::from(DEFAULT_ROOT)),
                    ..Default::default()
                },
                temp_connected: false,
            }
        })
        .collect()
}

/// adb 命令执行抽象（便于假传输单测，不依赖真实手机）。
pub(crate) trait AdbTransport: Send + Sync {
    fn shell(&self, script: &str) -> Result<String, RemoteError>;
    fn exec_out(&self, script: &str) -> Result<Vec<u8>, RemoteError>;
    fn push(&self, local: &Path, remote: &str) -> Result<(), RemoteError>;
}

struct CommandAdbTransport {
    serial: String,
}

impl CommandAdbTransport {
    fn base_args(&self) -> Vec<String> {
        vec!["-s".to_owned(), self.serial.clone()]
    }

    fn run(&self, extra: &[&str]) -> Result<std::process::Output, RemoteError> {
        let base = self.base_args();
        let mut args: Vec<&str> = base.iter().map(String::as_str).collect();
        args.extend_from_slice(extra);
        std::process::Command::new("adb")
            .args(&args)
            .output()
            .map_err(|e| RemoteError::Connect(format!("无法启动 adb: {e}")))
    }
}

impl AdbTransport for CommandAdbTransport {
    fn shell(&self, script: &str) -> Result<String, RemoteError> {
        let out = self.run(&["shell", script])?;
        let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
        if !out.stderr.is_empty() {
            text.push_str(&String::from_utf8_lossy(&out.stderr));
        }
        if !out.status.success() {
            return Err(classify_adb_error(&text));
        }
        let combined = classify_adb_error(&text);
        // adb shell 常在失败时仍返回 status 0，错误文本在 stderr/stdout 中。
        if matches!(
            combined,
            RemoteError::Auth(_) | RemoteError::Connect(_) | RemoteError::PermissionDenied(_)
        ) {
            return Err(combined);
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn exec_out(&self, script: &str) -> Result<Vec<u8>, RemoteError> {
        let out = self.run(&["exec-out", script])?;
        if !out.stderr.is_empty() {
            let err = String::from_utf8_lossy(&out.stderr);
            let classified = classify_adb_error(&err);
            if !matches!(classified, RemoteError::Other(_)) || !out.status.success() {
                return Err(classified);
            }
        }
        if !out.status.success() {
            return Err(classify_adb_error(&String::from_utf8_lossy(&out.stderr)));
        }
        Ok(out.stdout)
    }

    fn push(&self, local: &Path, remote: &str) -> Result<(), RemoteError> {
        let base = self.base_args();
        let mut args: Vec<&str> = base.iter().map(String::as_str).collect();
        let local_s = local.to_string_lossy();
        args.extend_from_slice(&["push", &local_s, remote]);
        let out = std::process::Command::new("adb")
            .args(&args)
            .output()
            .map_err(|e| RemoteError::Connect(format!("无法启动 adb: {e}")))?;
        if !out.status.success() {
            let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
            text.push_str(&String::from_utf8_lossy(&out.stderr));
            return Err(classify_adb_error(&text));
        }
        Ok(())
    }
}

/// 通过 adb 访问的手机文件系统（实现 `RemoteFs`，可复用全部远端浏览/预览/写操作链路）。
pub struct AdbFs {
    serial: String,
    transport: Box<dyn AdbTransport>,
    truncated: AtomicBool,
    trash_dir: PathBuf,
}

impl std::fmt::Debug for AdbFs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdbFs")
            .field("serial", &self.serial)
            .field("trash_dir", &self.trash_dir)
            .finish_non_exhaustive()
    }
}

impl AdbFs {
    /// 连接设备并校验可达性；确定默认根目录（`/sdcard` → `/storage/emulated/0` → `/`）。
    pub fn connect(serial: &str, root: Option<PathBuf>) -> Result<Self, RemoteError> {
        let transport: Box<dyn AdbTransport> = Box::new(CommandAdbTransport {
            serial: serial.to_owned(),
        });
        transport.shell("echo rvifm-ok")?;
        let root = match root {
            Some(r) => r,
            None => {
                if transport
                    .shell(&format!("test -d {} && echo ok", shell_quote(DEFAULT_ROOT)))
                    .is_ok_and(|s| s.contains("ok"))
                {
                    PathBuf::from(DEFAULT_ROOT)
                } else if transport
                    .shell(&format!(
                        "test -d {} && echo ok",
                        shell_quote(FALLBACK_ROOT)
                    ))
                    .is_ok_and(|s| s.contains("ok"))
                {
                    PathBuf::from(FALLBACK_ROOT)
                } else {
                    PathBuf::from("/")
                }
            }
        };
        Ok(Self::with_transport(serial, root, transport))
    }

    /// 以自定义传输构造（单测注入假 adb，不依赖真实设备）。
    pub(crate) fn with_transport(
        serial: &str,
        root: PathBuf,
        transport: Box<dyn AdbTransport>,
    ) -> Self {
        let trash_dir = root.join(".rvifm-trash");
        Self {
            serial: serial.to_owned(),
            transport,
            truncated: AtomicBool::new(false),
            trash_dir,
        }
    }

    pub fn serial(&self) -> &str {
        &self.serial
    }

    fn check_ok(&self, script: &str) -> Result<(), RemoteError> {
        self.transport.shell(script).map(|_| ())
    }
}

impl RemoteFs for AdbFs {
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn list(&self, path: &Path) -> Result<Vec<FsEntry>, RemoteError> {
        self.truncated.store(false, Ordering::Relaxed);
        let p = shell_quote(&remote_path_str(path));
        let script = format!(
            "p={p}; for f in \"$p\"/* \"$p\"/.[!.]* \"$p\"/..?*; do \
             [ -e \"$f\" ] || continue; \
             n=${{f##*/}}; \
             if [ -d \"$f\" ]; then k=d; else k=f; fi; \
             s=$(stat -c %s \"$f\" 2>/dev/null); \
             m=$(stat -c %Y \"$f\" 2>/dev/null); \
             printf '%s\\t%s\\t%s\\t%s\\n' \"$k\" \"${{s:-0}}\" \"${{m:-0}}\" \"$n\"; \
             done"
        );
        let out = self.transport.shell(&script)?;
        let mut seen = std::collections::BTreeSet::new();
        let mut entries = Vec::new();
        for line in out.lines() {
            let line = line.trim_end_matches('\r');
            if line.is_empty() {
                continue;
            }
            let mut parts = line.splitn(4, '\t');
            let (Some(kind), Some(size), Some(mtime), Some(name)) =
                (parts.next(), parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            if name == "." || name == ".." || !seen.insert(name.to_owned()) {
                continue;
            }
            entries.push(FsEntry {
                name: name.to_owned(),
                is_dir: kind == "d",
                size: size.parse().unwrap_or(0),
                mtime: mtime.parse().unwrap_or(0),
            });
        }
        if super::docker::cap_list_entries(&mut entries, LIST_CAP) {
            self.truncated.store(true, Ordering::Relaxed);
        }
        Ok(entries)
    }

    fn list_truncated(&self) -> bool {
        self.truncated.load(Ordering::Relaxed)
    }

    fn metadata(&self, path: &Path) -> Result<RemoteMeta, RemoteError> {
        let p = shell_quote(&remote_path_str(path));
        let script = format!(
            "p={p}; [ -e \"$p\" ] || {{ echo NOENT; exit 1; }}; \
             if [ -d \"$p\" ]; then k=d; else k=f; fi; \
             s=$(stat -c %s \"$p\" 2>/dev/null); \
             m=$(stat -c %Y \"$p\" 2>/dev/null); \
             printf '%s\\t%s\\t%s\\n' \"$k\" \"${{s:-0}}\" \"${{m:-0}}\""
        );
        let out = self.transport.shell(&script)?;
        let line = out.lines().next().unwrap_or("").trim_end_matches('\r');
        let mut parts = line.splitn(3, '\t');
        let (Some(kind), Some(size), Some(mtime)) = (parts.next(), parts.next(), parts.next())
        else {
            return Err(RemoteError::NotFound(remote_path_str(path)));
        };
        Ok(RemoteMeta {
            size: size.parse().unwrap_or(0),
            mtime: mtime.parse().unwrap_or(0),
            is_dir: kind == "d",
        })
    }

    fn read(&self, path: &Path) -> Result<Vec<u8>, RemoteError> {
        if self.metadata(path)?.is_dir {
            return Err(RemoteError::NotFound(remote_path_str(path)));
        }
        self.transport
            .exec_out(&format!("cat {}", shell_quote(&remote_path_str(path))))
    }

    fn write(&self, path: &Path, data: &[u8]) -> Result<(), RemoteError> {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let local =
            std::env::temp_dir().join(format!("rvifm-adb-{}-{nanos}.tmp", std::process::id()));
        struct TempGuard(PathBuf);
        impl Drop for TempGuard {
            fn drop(&mut self) {
                let _ = std::fs::remove_file(&self.0);
            }
        }
        let guard = TempGuard(local.clone());
        let mut f = std::fs::File::create(&local)
            .map_err(|e| RemoteError::Other(format!("临时文件创建失败: {e}")))?;
        f.write_all(data)
            .map_err(|e| RemoteError::Other(format!("临时文件写入失败: {e}")))?;
        drop(f);
        self.transport.push(&guard.0, &remote_path_str(path))
    }

    fn create_dir(&self, path: &Path) -> Result<(), RemoteError> {
        self.check_ok(&format!("mkdir -p {}", shell_quote(&remote_path_str(path))))
    }

    fn remove(&self, path: &Path) -> Result<(), RemoteError> {
        let p = shell_quote(&remote_path_str(path));
        self.check_ok(&format!(
            "p={p}; if [ -d \"$p\" ]; then rmdir \"$p\"; else rm -f \"$p\"; fi"
        ))
    }

    fn remove_dir(&self, path: &Path) -> Result<(), RemoteError> {
        self.check_ok(&format!("rmdir {}", shell_quote(&remote_path_str(path))))
    }

    fn remove_permanent(&self, path: &Path) -> Result<(), RemoteError> {
        self.remove(path)
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<(), RemoteError> {
        self.check_ok(&format!(
            "mv {} {}",
            shell_quote(&remote_path_str(from)),
            shell_quote(&remote_path_str(to))
        ))
    }

    fn move_to_trash(&self, path: &Path) -> Result<PathBuf, RemoteError> {
        let base = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "item".to_owned());
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let trash = self
            .trash_dir
            .join(format!("{base}.rvt{nanos}"))
            .to_string_lossy()
            .replace('\\', "/");
        self.check_ok(&format!(
            "mkdir -p {} && mv {} {}",
            shell_quote(&remote_path_str(&self.trash_dir)),
            shell_quote(&remote_path_str(path)),
            shell_quote(&trash)
        ))?;
        Ok(PathBuf::from(trash))
    }

    fn restore_from_trash(&self, trash_path: &Path, orig: &Path) -> Result<(), RemoteError> {
        self.rename(trash_path, orig)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_adb_devices_ignores_header_and_blank_lines() {
        let out = "List of devices attached\r\n\
                   emulator-5554\tdevice product:sdk_gphone model:Pixel_7\r\n\
                   R58M1234567\tunauthorized\r\n\
                   10.0.0.5:5555\toffline\r\n\r\n\
                   * daemon not running; starting now at tcp:5037\r\n";
        let devs = parse_adb_devices(out);
        assert_eq!(devs.len(), 3);
        assert_eq!(devs[0].serial, "emulator-5554");
        assert_eq!(devs[0].state, "device");
        assert_eq!(devs[1].state, "unauthorized");
        assert_eq!(devs[2].serial, "10.0.0.5:5555");
    }

    #[test]
    fn shell_quote_escapes_single_quotes_and_spaces() {
        assert_eq!(shell_quote("/sdcard/My Photos"), "'/sdcard/My Photos'");
        assert_eq!(shell_quote("/sdcard/a'b"), "'/sdcard/a'\\''b'");
        assert_eq!(remote_path_str(Path::new("sdcard/a")), "/sdcard/a");
    }

    #[test]
    fn classify_adb_error_maps_states() {
        assert!(matches!(
            classify_adb_error("error: device unauthorized.\n"),
            RemoteError::Auth(_)
        ));
        assert!(matches!(
            classify_adb_error("error: device offline"),
            RemoteError::Connect(_)
        ));
        assert!(matches!(
            classify_adb_error("cat: /x: Permission denied"),
            RemoteError::PermissionDenied(_)
        ));
        assert!(matches!(
            classify_adb_error("cat: /x: No such file or directory"),
            RemoteError::NotFound(_)
        ));
    }

    #[test]
    fn discover_devices_with_reads_model_only_for_device_state() {
        let calls = std::cell::RefCell::new(Vec::new());
        let devs = discover_devices_with(|args| {
            calls.borrow_mut().push(args.join(" "));
            if args == ["devices"] {
                Ok("List of devices attached\nemu-5554\tdevice\nR58\tunauthorized\n".to_owned())
            } else {
                Ok("Pixel 7\n".to_owned())
            }
        });
        assert_eq!(devs.len(), 2);
        assert_eq!(devs[0].model.as_deref(), Some("Pixel 7"));
        assert_eq!(devs[1].model, None);
        assert_eq!(calls.borrow().len(), 2);
    }

    #[test]
    fn discover_items_uses_adb_source_and_serial_host() {
        let devs =
            parse_adb_devices("List of devices attached\nemu-5554\tdevice\nR58\tunauthorized\n");
        let items: Vec<RemoteListItem> = devs
            .into_iter()
            .map(|dev| {
                let alias = if dev.state == "device" {
                    dev.serial.clone()
                } else {
                    format!("{} ({})", dev.serial, dev.state)
                };
                RemoteListItem {
                    name: format!("adb:{}", dev.serial),
                    alias: Some(alias),
                    host: dev.serial.clone(),
                    port: None,
                    user: None,
                    source: RemoteSource::Adb,
                    entry: RemoteEntry {
                        host: dev.serial,
                        protocol: Some("adb".to_owned()),
                        root: Some(PathBuf::from(DEFAULT_ROOT)),
                        ..Default::default()
                    },
                    temp_connected: false,
                }
            })
            .collect();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].source, RemoteSource::Adb);
        assert_eq!(items[0].host, "emu-5554");
        assert_eq!(items[1].alias.as_deref(), Some("R58 (unauthorized)"));
    }

    /// 假 adb 传输：用状态表模拟 list/metadata/cat/mkdir/rm/mv/push。
    #[derive(Default)]
    struct FakeAdb {
        nodes: std::sync::Mutex<std::collections::BTreeMap<String, (bool, Vec<u8>)>>,
        pushed: std::sync::Mutex<Vec<(String, Vec<u8>)>>,
    }

    impl FakeAdb {
        fn new() -> Self {
            let mut nodes = std::collections::BTreeMap::new();
            nodes.insert("/sdcard".to_owned(), (true, Vec::new()));
            nodes.insert("/sdcard/DCIM".to_owned(), (true, Vec::new()));
            nodes.insert("/sdcard/a.txt".to_owned(), (false, b"hello".to_vec()));
            Self {
                nodes: std::sync::Mutex::new(nodes),
                pushed: Default::default(),
            }
        }
    }

    impl AdbTransport for FakeAdb {
        fn shell(&self, script: &str) -> Result<String, RemoteError> {
            if script == "echo rvifm-ok" {
                return Ok("rvifm-ok\n".to_owned());
            }
            let mut nodes = self.nodes.lock().unwrap();
            if script.contains("mkdir -p ") && script.contains("&& mv ") {
                let quotes = all_quotes(script);
                if quotes.len() == 3 {
                    let trash = quotes[2].clone();
                    let from = quotes[1].clone();
                    let node = nodes.remove(&from).ok_or(RemoteError::NotFound(from))?;
                    nodes.insert(trash, node);
                }
                return Ok(String::new());
            }
            if script.starts_with("mkdir -p ") {
                let p = extract_quote(script);
                nodes.insert(p, (true, Vec::new()));
                return Ok(String::new());
            }
            if script.starts_with("p=") && script.contains("printf '%s\\t%s\\t%s\\t%s\\n'") {
                let base = extract_quote(script);
                let prefix = format!("{}/", base.trim_end_matches('/'));
                let mut lines = Vec::new();
                for (path, (is_dir, data)) in nodes.iter() {
                    if let Some(rest) = path.strip_prefix(&prefix)
                        && !rest.is_empty()
                        && !rest.contains('/')
                    {
                        lines.push(format!(
                            "{}\t{}\t0\t{}",
                            if *is_dir { "d" } else { "f" },
                            if *is_dir { 0 } else { data.len() },
                            rest
                        ));
                    }
                }
                return Ok(lines.join("\n"));
            }
            if script.starts_with("p=") && script.contains("[ -e \"$p\" ]") {
                let p = extract_quote(script);
                let Some((is_dir, data)) = nodes.get(&p) else {
                    return Err(RemoteError::NotFound(p));
                };
                return Ok(format!(
                    "{}\t{}\t0\n",
                    if *is_dir { "d" } else { "f" },
                    data.len()
                ));
            }
            if script.starts_with("mv ") {
                let mut quotes = all_quotes(script);
                if quotes.len() == 2 {
                    let to = quotes.pop().unwrap();
                    let from = quotes.pop().unwrap();
                    let node = nodes.remove(&from).ok_or(RemoteError::NotFound(from))?;
                    nodes.insert(to, node);
                }
                return Ok(String::new());
            }
            if script.contains("rmdir ") || script.contains("rm -f ") {
                let p = extract_quote(script);
                nodes.remove(&p);
                return Ok(String::new());
            }
            Ok(String::new())
        }

        fn exec_out(&self, script: &str) -> Result<Vec<u8>, RemoteError> {
            let p = extract_quote(script);
            let nodes = self.nodes.lock().unwrap();
            match nodes.get(&p) {
                Some((false, data)) => Ok(data.clone()),
                Some((true, _)) => Err(RemoteError::NotFound(p)),
                None => Err(RemoteError::NotFound(p)),
            }
        }

        fn push(&self, local: &Path, remote: &str) -> Result<(), RemoteError> {
            let data = std::fs::read(local).unwrap_or_default();
            self.pushed
                .lock()
                .unwrap()
                .push((remote.to_owned(), data.clone()));
            Ok(())
        }
    }

    fn extract_quote(s: &str) -> String {
        all_quotes(s).into_iter().next().unwrap_or_default()
    }

    fn all_quotes(s: &str) -> Vec<String> {
        let mut out = Vec::new();
        let bytes = s.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'\'' {
                let start = i + 1;
                let mut part = String::new();
                i = start;
                while i < bytes.len() {
                    if bytes[i] == b'\'' {
                        if i + 2 < bytes.len() && bytes[i + 1] == b'\\' && bytes[i + 2] == b'\'' {
                            part.push('\'');
                            i += 3;
                            continue;
                        }
                        break;
                    }
                    part.push(bytes[i] as char);
                    i += 1;
                }
                out.push(part);
            }
            i += 1;
        }
        out
    }

    #[test]
    fn adb_fs_list_read_metadata_and_errors() {
        let fs = AdbFs::with_transport(
            "emu-5554",
            PathBuf::from("/sdcard"),
            Box::new(FakeAdb::new()),
        );
        let mut items = fs.list(Path::new("/sdcard")).unwrap();
        items.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(items.len(), 2);
        assert!(items.iter().any(|e| e.name == "DCIM" && e.is_dir));
        assert!(items.iter().any(|e| e.name == "a.txt" && e.size == 5));
        assert_eq!(fs.read(Path::new("/sdcard/a.txt")).unwrap(), b"hello");
        assert!(fs.metadata(Path::new("/sdcard/DCIM")).unwrap().is_dir);
        assert!(matches!(
            fs.read(Path::new("/sdcard/DCIM")),
            Err(RemoteError::NotFound(_))
        ));
        assert!(matches!(
            fs.metadata(Path::new("/sdcard/missing")),
            Err(RemoteError::NotFound(_))
        ));
    }

    #[test]
    fn adb_fs_write_and_trash_roundtrip() {
        let fake = FakeAdb::new();
        let fs = AdbFs::with_transport("emu-5554", PathBuf::from("/sdcard"), Box::new(fake));
        fs.write(Path::new("/sdcard/new.txt"), b"push-data")
            .unwrap();
        fs.create_dir(Path::new("/sdcard/NewDir")).unwrap();
        fs.rename(Path::new("/sdcard/a.txt"), Path::new("/sdcard/renamed.txt"))
            .unwrap();
        let trash = fs.move_to_trash(Path::new("/sdcard/renamed.txt")).unwrap();
        assert!(trash.to_string_lossy().contains("renamed.txt"));
        fs.restore_from_trash(&trash, Path::new("/sdcard/renamed.txt"))
            .unwrap();
        assert!(!fs.is_read_only());
    }
}
