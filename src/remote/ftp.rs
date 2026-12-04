//! FTP 后端（FTP-WEBDAV 批次；纯 std，无新依赖——明文 FTP 协议直连）。
//!
//! 控制连接（Mutex 内部可变性，兼容 trait `&self`）+ PASV 数据连接；
//! 支持 USER/PASS、CWD、TYPE I、PASV、MLSD（优先）/`ls -l` 回退、
//! RETR/STOR/DELE/MKD/RNFR+RNTO/SIZE/MDTM。错误按 `RemoteError` 分类。
//! 限制：明文 FTP（无 TLS/FTPS）；须支持 PASV（主动模式不实现）。

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use super::{RemoteEntry, RemoteError, RemoteFs, RemoteMeta};

/// FTP 连接参数（remotes.toml `protocol = "ftp"` 条目）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FtpParams {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: Option<String>,
    /// 连接后的初始路径（缺省 /）。
    pub root: Option<PathBuf>,
}

impl Default for FtpParams {
    fn default() -> Self {
        Self {
            host: String::new(),
            port: 21,
            user: "anonymous".to_owned(),
            password: None,
            root: Some(PathBuf::from("/")),
        }
    }
}

/// 读/写超时（控制连接与数据连接共用）。
const TIMEOUT: Duration = Duration::from_secs(15);

/// FTP 后端：控制连接常驻；数据连接按操作新建（PASV）。
pub struct FtpBackend {
    params: FtpParams,
    stream: Mutex<TcpStream>,
}

impl std::fmt::Debug for FtpBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FtpBackend")
            .field("host", &self.params.host)
            .field("port", &self.params.port)
            .finish_non_exhaustive()
    }
}

impl FtpBackend {
    /// 建立控制连接并完成 USER/PASS（失败分类为 RemoteError）。
    pub fn connect(params: FtpParams) -> Result<Self, RemoteError> {
        let addr = format!("{}:{}", params.host, params.port);
        let stream =
            TcpStream::connect(&addr).map_err(|e| RemoteError::Connect(format!("{addr}: {e}")))?;
        stream
            .set_read_timeout(Some(TIMEOUT))
            .map_err(|e| RemoteError::Connect(format!("读超时设置失败: {e}")))?;
        stream
            .set_write_timeout(Some(TIMEOUT))
            .map_err(|e| RemoteError::Connect(format!("写超时设置失败: {e}")))?;
        let backend = Self {
            params,
            stream: Mutex::new(stream),
        };
        backend.check_greeting()?;
        backend.command("TYPE", "I")?; // 二进制模式（RETR/STOR 必须）
        if let Err(e) = backend.command("USER", &backend.params.user) {
            return Err(map_err_code(Err(e), "USER"));
        }
        if let Some(pw) = backend.params.password.as_ref().filter(|p| !p.is_empty()) {
            backend
                .command("PASS", pw)
                .map_err(|e| map_err_code(Err(e), "口令"))?;
        }
        Ok(backend)
    }

    /// 检查服务器问候（220）。
    fn check_greeting(&self) -> Result<(), RemoteError> {
        match self.read_response() {
            Ok((220, _)) => Ok(()),
            Ok((code, text)) => Err(RemoteError::Connect(format!("问候异常 {code}: {text}"))),
            Err(e) => Err(e),
        }
    }

    /// 发送命令并读响应（多行响应合并：首行 `code-`、末行 `code `）。
    fn command(&self, cmd: &str, arg: &str) -> Result<(u16, String), RemoteError> {
        let arg = arg.trim_matches('/');
        let line = if arg.is_empty() {
            format!("{cmd}\r\n")
        } else {
            format!("{cmd} {arg}\r\n")
        };
        {
            let mut stream = self.stream.lock().expect("FTP 控制连接锁中毒");
            stream
                .write_all(line.as_bytes())
                .map_err(|e| RemoteError::Connect(format!("写命令失败: {e}")))?;
        }
        self.read_response()
    }

    /// 读一条（可能多行）FTP 响应。逐行累积；首行 `code-` 为多行头，
    /// 末行 `code `（三位数字 + 空格）收尾。
    fn read_response(&self) -> Result<(u16, String), RemoteError> {
        let mut stream = self.stream.lock().expect("FTP 控制连接锁中毒");
        let mut buf = String::new();
        let mut first = String::new();
        loop {
            let mut byte = [0u8; 1];
            let n = stream
                .read(&mut byte)
                .map_err(|e| RemoteError::Timeout(format!("读响应: {e}")))?;
            if n == 0 {
                return Err(RemoteError::Connect("连接被服务器关闭".to_owned()));
            }
            let ch = byte[0] as char;
            buf.push(ch);
            if ch != '\n' {
                continue;
            }
            let line = buf.trim_end_matches(['\r', '\n']).to_owned();
            buf.clear();
            if first.is_empty() {
                first = line.clone();
                if first.len() >= 4 && &first[3..4] == "-" {
                    continue;
                }
            } else if line.len() >= 3 && line[0..3] == first[0..3] {
                return Ok((first[0..3].parse().unwrap_or(0), format!("{first} {line}")));
            }
            if first.len() < 4 {
                return Err(RemoteError::Other(format!("响应格式异常: {first}")));
            }
            return Ok((
                first[0..3].parse().unwrap_or(0),
                first[3..].trim().to_owned(),
            ));
        }
    }

    /// PASV 数据连接（227 响应内嵌地址）。
    fn passive_stream(&self) -> Result<TcpStream, RemoteError> {
        let (code, text) = self.command("PASV", "")?;
        if code != 227 {
            return Err(RemoteError::Other(format!("PASV 失败 {code}: {text}")));
        }
        let digits = parse_pasv_digits(&text)
            .ok_or_else(|| RemoteError::Other(format!("PASV 响应无法解析: {text}")))?;
        let host = format!("{}.{}.{}.{}", digits[0], digits[1], digits[2], digits[3]);
        let port = digits[4] * 256 + digits[5];
        let addr = format!("{host}:{port}");
        let stream = TcpStream::connect(&addr)
            .map_err(|e| RemoteError::Connect(format!("数据连接 {addr}: {e}")))?;
        stream
            .set_read_timeout(Some(TIMEOUT))
            .map_err(|e| RemoteError::Connect(format!("读超时设置失败: {e}")))?;
        Ok(stream)
    }

    /// MLSD 优先；服务器回 ls -l 形态时回退 LIST。
    fn list_dir(&self, path: &Path) -> Result<Vec<RemoteEntry>, RemoteError> {
        let arg = path_to_ftp_arg(path);
        let data = self.fetch_data("MLSD", &arg)?;
        if data.is_empty() {
            return Ok(Vec::new());
        }
        if let Ok(entries) = parse_mlsd(&data) {
            return Ok(entries);
        }
        let data = self.fetch_data("LIST", &arg)?;
        parse_ls_list(&data)
    }

    /// 启数据连接（命令 → 150 开闸）→ 读尽 → 收 226。
    fn fetch_data(&self, cmd: &str, arg: &str) -> Result<Vec<u8>, RemoteError> {
        let mut data_stream = self.passive_stream()?;
        let (code, text) = self.command(cmd, arg)?;
        if code != 150 && code != 125 {
            return Err(map_err_code(Ok((code, text)), cmd));
        }
        let mut buf = Vec::new();
        let _ = data_stream.read_to_end(&mut buf);
        let _ = self.read_response(); // 226 传输完成
        Ok(buf)
    }
}

impl RemoteFs for FtpBackend {
    fn list(&self, path: &Path) -> Result<Vec<RemoteEntry>, RemoteError> {
        self.list_dir(path)
    }

    fn read(&self, path: &Path) -> Result<Vec<u8>, RemoteError> {
        let data = self.fetch_data("RETR", &path_to_ftp_arg(path))?;
        if data.is_empty() {
            return Err(RemoteError::NotFound(format!("空响应: {}", path.display())));
        }
        Ok(data)
    }

    fn metadata(&self, path: &Path) -> Result<RemoteMeta, RemoteError> {
        let arg = path_to_ftp_arg(path);
        let (size_code, size_text) = self.command("SIZE", &arg)?;
        let size: u64 = if size_code == 213 {
            size_text.trim().parse().unwrap_or(0)
        } else {
            0 // 目录通常无 SIZE（550）
        };
        let (mcode, mtext) = self.command("MDTM", &arg)?;
        let mtime: u64 = if mcode == 213 {
            parse_ftp_mtime(&mtext).unwrap_or(0)
        } else {
            0
        };
        let is_dir = if size == 0 {
            // SIZE 不可用时按 CWD 试探（成功 = 目录）。
            let (code, _) = self.command("CWD", &arg)?;
            code == 250
        } else {
            false
        };
        Ok(RemoteMeta {
            size,
            mtime,
            is_dir,
        })
    }

    fn write(&self, path: &Path, data: &[u8]) -> Result<(), RemoteError> {
        let mut data_stream = self.passive_stream()?;
        let (code, text) = self.command("STOR", &path_to_ftp_arg(path))?;
        if code != 150 && code != 125 {
            return Err(map_err_code(Ok((code, text)), "STOR"));
        }
        data_stream
            .write_all(data)
            .map_err(|e| RemoteError::Connect(format!("写数据失败: {e}")))?;
        data_stream
            .flush()
            .map_err(|e| RemoteError::Connect(format!("flush 失败: {e}")))?;
        let _ = data_stream.shutdown(std::net::Shutdown::Both);
        let (code, text) = self.read_response()?;
        if !(code == 226 || code == 250) {
            return Err(map_err_code(Ok((code, text)), "STOR"));
        }
        Ok(())
    }

    fn remove(&self, path: &Path) -> Result<(), RemoteError> {
        let (code, text) = self.command("DELE", &path_to_ftp_arg(path))?;
        if code != 250 {
            return Err(map_err_code(Ok((code, text)), "DELE"));
        }
        Ok(())
    }

    fn create_dir(&self, path: &Path) -> Result<(), RemoteError> {
        let (code, text) = self.command("MKD", &path_to_ftp_arg(path))?;
        if code != 257 {
            return Err(map_err_code(Ok((code, text)), "MKD"));
        }
        Ok(())
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<(), RemoteError> {
        let (code, text) = self.command("RNFR", &path_to_ftp_arg(from))?;
        if code != 350 {
            return Err(map_err_code(Ok((code, text)), "RNFR"));
        }
        let (code, text) = self.command("RNTO", &path_to_ftp_arg(to))?;
        if code != 250 {
            return Err(map_err_code(Ok((code, text)), "RNTO"));
        }
        Ok(())
    }
}

/// 错误码 → RemoteError 分类（530→Auth；550 按文本分 NotFound/PermissionDenied）。
fn map_err_code(res: Result<(u16, String), RemoteError>, op: &str) -> RemoteError {
    match res {
        Err(e) => e,
        Ok((code, text)) => match code {
            530 => RemoteError::Auth(format!("{op}: {text}")),
            550 => {
                if text.contains("not found") || text.contains("No such") {
                    RemoteError::NotFound(format!("{op}: {text}"))
                } else {
                    RemoteError::PermissionDenied(format!("{op}: {text}"))
                }
            }
            _ => RemoteError::Other(format!("{op} {code}: {text}")),
        },
    }
}

/// 解析 PASV 括号内 6 个数字。
fn parse_pasv_digits(text: &str) -> Option<[u16; 6]> {
    let start = text.find('(')?;
    let end = text[start..].find(')')? + start;
    let inner = &text[start + 1..end];
    let nums: Vec<u16> = inner
        .split(',')
        .filter_map(|p| p.trim().parse().ok())
        .collect();
    if nums.len() == 6 {
        Some([nums[0], nums[1], nums[2], nums[3], nums[4], nums[5]])
    } else {
        None
    }
}

/// MDTM YYYYMMDDHHMMSS → Unix 秒（UTC）。
fn parse_ftp_mtime(text: &str) -> Option<u64> {
    // 响应形如 `213 20260102120000`：取末尾 14 位数字（跳过状态码前缀）。
    let digits: String = text.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() < 14 {
        return None;
    }
    let d14 = &digits[digits.len() - 14..];
    let y: i64 = d14[0..4].parse().ok()?;
    let mo: u32 = d14[4..6].parse().ok()?;
    let d: u32 = d14[6..8].parse().ok()?;
    let h: u32 = d14[8..10].parse().ok()?;
    let mi: u32 = d14[10..12].parse().ok()?;
    let s: u32 = d14[12..14].parse().ok()?;
    if !(1..=12).contains(&mo) || d == 0 || d > 31 {
        return None;
    }
    Some(
        (days_from_civil(y, mo, d) * 86_400 + (h as i64 * 3600 + mi as i64 * 60 + s as i64)) as u64,
    )
}

/// Howard Hinnant days_from_civil（纯 std 无 chrono 依赖的日历换算）。
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// 远端绝对路径 → FTP 参数形态（`/` 分隔，保留前导斜杠，去尾部斜杠；根 = `/`）。
fn path_to_ftp_arg(path: &Path) -> String {
    let s = path.to_str().unwrap_or_default().trim_end_matches('/');
    if s.is_empty() {
        "/".to_owned()
    } else {
        s.to_owned()
    }
}

/// MLSD 事实行解析（`type=file;size=123;modify=...; name`）。
fn parse_mlsd(data: &[u8]) -> Result<Vec<RemoteEntry>, RemoteError> {
    let text = String::from_utf8_lossy(data);
    let mut out = Vec::new();
    for line in text.lines() {
        let (facts, name) = match line.split_once(' ') {
            Some((f, n)) => (f, n.trim().to_owned()),
            None => continue,
        };
        let mut size = 0u64;
        let mut mtime = 0u64;
        let mut is_dir = false;
        for fact in facts.split(';') {
            let (k, v) = fact.split_once('=').unwrap_or(("", ""));
            match k.trim() {
                "type" => is_dir = v.trim() == "dir",
                "size" => size = v.trim().parse().unwrap_or(0),
                "modify" => mtime = parse_ftp_mtime(v.trim()).unwrap_or(0),
                _ => {}
            }
        }
        if name.is_empty() || name == "." || name == ".." {
            continue;
        }
        out.push(RemoteEntry {
            name,
            is_dir,
            size,
            mtime,
        });
    }
    Ok(out)
}

/// `ls -l` 形态回退解析（`drwxr-xr-x 2 u g 4096 Jan 02 12:00 name`）。
fn parse_ls_list(data: &[u8]) -> Result<Vec<RemoteEntry>, RemoteError> {
    let text = String::from_utf8_lossy(data);
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("total ") {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 9 {
            continue;
        }
        let is_dir = parts[0].starts_with('d');
        let size: u64 = parts[4].parse().unwrap_or(0);
        let name = parts[8..].join(" ");
        if name == "." || name == ".." {
            continue;
        }
        // `ls -l` 无年份信息——mtime 留 0（排序/预览可容忍）。
        out.push(RemoteEntry {
            name,
            is_dir,
            size,
            mtime: 0,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, is_dir: bool, size: u64, mtime: u64) -> RemoteEntry {
        RemoteEntry {
            name: name.to_owned(),
            is_dir,
            size,
            mtime,
        }
    }

    #[test]
    fn parse_mlsd_basic() {
        let data = b"type=file;size=1234;modify=20260102120000; name.txt\r\n\
                     type=dir;perm=el;modify=20260101100000; subdir\r\n\
                     type=file;size=0;modify=20260102120000; empty.bin\r\n";
        let out = parse_mlsd(data).unwrap();
        assert_eq!(out.len(), 3);
        assert_eq!(out[0], entry("name.txt", false, 1234, 1_767_355_200));
        assert_eq!(out[1], entry("subdir", true, 0, 1_767_261_600));
        assert_eq!(out[2], entry("empty.bin", false, 0, 1_767_355_200));
    }

    #[test]
    fn parse_mlsd_skips_dot_entries() {
        let data = b"type=dir; .\r\ntype=dir; ..\r\ntype=file;size=5; a.txt\r\n";
        let out = parse_mlsd(data).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].name, "a.txt");
    }

    #[test]
    fn parse_ls_list_basic() {
        let data = b"total 8\r\n\
                     drwxr-xr-x 2 user group 4096 Jan 02 12:00 subdir\r\n\
                     -rw-r--r-- 1 user group 1234 Jan 02 12:00 a.txt\r\n";
        let out = parse_ls_list(data).unwrap();
        assert_eq!(out.len(), 2);
        assert_eq!(out[0], entry("subdir", true, 4096, 0));
        assert_eq!(out[1], entry("a.txt", false, 1234, 0));
    }

    #[test]
    fn parse_ls_list_handles_double_space() {
        let data = b"-rw-r--r-- 1 user group 99 Jan  2 12:00 spaced.txt\r\n";
        let out = parse_ls_list(data).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].name, "spaced.txt");
        assert_eq!(out[0].size, 99);
    }

    #[test]
    fn pasv_digits_parsing() {
        assert_eq!(
            parse_pasv_digits("227 Entering Passive Mode (192,168,1,5,4,1)"),
            Some([192, 168, 1, 5, 4, 1])
        );
        assert_eq!(
            parse_pasv_digits("227 (0,0,0,0,0,0) extra"),
            Some([0, 0, 0, 0, 0, 0])
        );
        assert_eq!(parse_pasv_digits("bad"), None);
    }

    #[test]
    fn parse_ftp_mtime_valid_and_invalid() {
        assert_eq!(parse_ftp_mtime("213 20260102120000"), Some(1_767_355_200));
        assert_eq!(parse_ftp_mtime("garbage"), None);
        assert_eq!(parse_ftp_mtime("213 20261302120000"), None, "非法月份");
    }

    #[test]
    fn days_from_civil_epoch() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2026, 1, 1), 20_454);
        assert_eq!(
            days_from_civil(2024, 3, 1),
            days_from_civil(2024, 2, 29) + 1
        );
        assert_eq!(days_from_civil(2024, 2, 29), 19_782);
    }

    #[test]
    fn path_to_ftp_arg_encoding() {
        assert_eq!(path_to_ftp_arg(Path::new("/")), "/");
        assert_eq!(path_to_ftp_arg(Path::new("/a/b/")), "/a/b");
        assert_eq!(path_to_ftp_arg(Path::new("/a/b.txt")), "/a/b.txt");
    }

    /// 端到端：本地迷你 FTP 服务器（控制线程 + PASV 数据连接）。
    /// 覆盖 list（MLSD）/ read / write / metadata / create_dir / remove。
    #[test]
    fn e2e_ftp_roundtrip() {
        use std::cell::RefCell;
        use std::collections::HashMap;
        use std::io::{BufRead, BufReader, Write};
        use std::sync::mpsc;
        use std::thread;

        thread_local! {
            static DATA: RefCell<Option<std::net::TcpListener>> = const { RefCell::new(None) };
        }

        fn reply(w: &mut impl Write, s: &str) {
            let _ = w.write_all(format!("{s}\r\n").as_bytes());
            let _ = w.flush();
        }

        fn read_line<R: BufRead>(r: &mut R) -> Option<String> {
            let mut buf = String::new();
            match r.read_line(&mut buf) {
                Ok(0) | Err(_) => None,
                Ok(_) => Some(buf.trim_end_matches(['\r', '\n']).to_owned()),
            }
        }

        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            tx.send(listener.local_addr().unwrap()).unwrap();
            let conn = listener.accept().unwrap().0;
            let mut writer = std::io::BufWriter::new(&conn);
            reply(&mut writer, "220 mini-ftp ready");
            let mut reader = BufReader::new(&conn);
            let mut files: HashMap<String, Vec<u8>> = HashMap::new();
            let mut dirs: Vec<String> = vec!["/".to_owned()];
            let mut pending: Option<String> = None;
            while let Some(line) = read_line(&mut reader) {
                let (cmd, arg) = line.split_once(' ').unwrap_or((&line, ""));
                match cmd {
                    "TYPE" => reply(&mut writer, "200 Type set to I"),
                    "USER" => reply(&mut writer, "331 Need password"),
                    "PASS" => reply(&mut writer, "230 Login successful"),
                    "PASV" => {
                        let dl = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
                        let p = dl.local_addr().unwrap();
                        reply(
                            &mut writer,
                            &format!(
                                "227 Entering Passive Mode (127,0,0,1,{},{})",
                                p.port() / 256,
                                p.port() % 256
                            ),
                        );
                        DATA.with(|m| *m.borrow_mut() = Some(dl));
                    }
                    "MLSD" | "LIST" => {
                        let dl = DATA.with(|m| m.borrow_mut().take()).unwrap();
                        let dc = dl.accept().unwrap().0;
                        reply(&mut writer, "150 Opening data connection");
                        let mut listing = String::new();
                        let prefix = arg.trim_end_matches('/');
                        for (name, bytes) in &files {
                            if name.starts_with(prefix) {
                                listing.push_str(&format!(
                                    "type=file;size={};modify=20260102120000; {}\r\n",
                                    bytes.len(),
                                    name.trim_start_matches(prefix).trim_start_matches('/')
                                ));
                            }
                        }
                        for d in &dirs {
                            if d != "/" && d.starts_with(&format!("{prefix}/")) {
                                listing.push_str(&format!(
                                    "type=dir;perm=el;modify=20260101100000; {}\r\n",
                                    d.trim_start_matches(prefix).trim_start_matches('/')
                                ));
                            }
                        }
                        let mut dw = std::io::BufWriter::new(&dc);
                        let _ = dw.write_all(listing.as_bytes());
                        let _ = dw.flush();
                        reply(&mut writer, "226 Transfer complete");
                    }
                    "RETR" => {
                        let dl = DATA.with(|m| m.borrow_mut().take()).unwrap();
                        let dc = dl.accept().unwrap().0;
                        reply(&mut writer, "150 Opening data connection");
                        let bytes = files.get(arg).cloned().unwrap_or_default();
                        let mut dw = std::io::BufWriter::new(&dc);
                        let _ = dw.write_all(&bytes);
                        let _ = dw.flush();
                        reply(&mut writer, "226 Transfer complete");
                    }
                    "STOR" => {
                        let dl = DATA.with(|m| m.borrow_mut().take()).unwrap();
                        let dc = dl.accept().unwrap().0;
                        reply(&mut writer, "150 Opening data connection");
                        let mut dr = BufReader::new(&dc);
                        let mut buf = Vec::new();
                        let _ = dr.read_to_end(&mut buf);
                        files.insert(arg.to_owned(), buf);
                        reply(&mut writer, "226 Transfer complete");
                    }
                    "SIZE" => match files.get(arg).map(|b| b.len()) {
                        Some(n) if n > 0 => reply(&mut writer, &format!("213 {n}")),
                        _ => reply(&mut writer, "550 not found"),
                    },
                    "MDTM" => reply(&mut writer, "213 20260102120000"),
                    "CWD" => {
                        let ok = dirs.iter().any(|d| *d == arg || *d == format!("/{arg}"));
                        if ok {
                            reply(&mut writer, "250 CWD ok");
                        } else {
                            reply(&mut writer, "550 not found");
                        }
                    }
                    "MKD" => {
                        dirs.push(arg.to_owned());
                        reply(&mut writer, "257 Created");
                    }
                    "DELE" => {
                        files.remove(arg);
                        reply(&mut writer, "250 Deleted");
                    }
                    "RNFR" => {
                        pending = Some(arg.to_owned());
                        reply(&mut writer, "350 Ready for RNTO");
                    }
                    "RNTO" => {
                        if let Some(from) = pending.take() {
                            if let Some(b) = files.remove(&from) {
                                files.insert(arg.to_owned(), b);
                            }
                            reply(&mut writer, "250 Renamed ok");
                        } else {
                            reply(&mut writer, "503 No RNFR");
                        }
                    }
                    "QUIT" => {
                        reply(&mut writer, "221 Goodbye");
                        break;
                    }
                    _ => reply(&mut writer, "502 Not implemented"),
                }
            }
        });
        let addr = rx.recv().unwrap();

        let backend = FtpBackend::connect(FtpParams {
            host: "127.0.0.1".to_owned(),
            port: addr.port(),
            user: "test".to_owned(),
            password: Some("pw".to_owned()),
            root: None,
        })
        .expect("FTP 连接失败");

        // metadata 根目录（CWD 试探判定目录）。
        assert!(backend.metadata(Path::new("/")).expect("metadata").is_dir);

        backend.create_dir(Path::new("/docs")).expect("MKD");
        backend
            .write(Path::new("/docs/hello.txt"), b"hello ftp")
            .expect("STOR");
        let data = backend.read(Path::new("/docs/hello.txt")).expect("RETR");
        assert_eq!(data, b"hello ftp");

        let listed = backend.list(Path::new("/docs")).expect("MLSD");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "hello.txt");
        assert_eq!(listed[0].size, 9);

        let meta = backend
            .metadata(Path::new("/docs/hello.txt"))
            .expect("SIZE");
        assert_eq!(meta.size, 9);
        assert!(!meta.is_dir);

        backend
            .rename(Path::new("/docs/hello.txt"), Path::new("/docs/bye.txt"))
            .expect("RNFR/RNTO");
        let listed = backend.list(Path::new("/docs")).expect("MLSD");
        assert_eq!(listed[0].name, "bye.txt");

        backend.remove(Path::new("/docs/bye.txt")).expect("DELE");
        assert!(backend.list(Path::new("/docs")).expect("MLSD").is_empty());
    }
}
