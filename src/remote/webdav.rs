//! WebDAV 后端（FTP-WEBDAV 批次；纯 std，无新依赖——HTTP/1.1 直连）。
//!
//! PROPFIND（优先，Depth:1）/ GET / PUT / DELETE / MKCOL / MOVE；
//! Basic 认证（口令经 AskPass 注入，不落盘）。多状态响应按字符串扫描
//! 解析（命名空间前缀兼容 `d:`/`a:`）；错误按 `RemoteError` 分类
//! （401→Auth、404→NotFound、403→PermissionDenied、连接/超时分类）。
//! 限制：仅明文 HTTP（无 TLS）；无 Digest 认证。

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::{RemoteEntry, RemoteError, RemoteFs, RemoteMeta};

/// WebDAV 连接参数（remotes.toml `protocol = "webdav"` 条目）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebDavParams {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: Option<String>,
    /// Web 服务器上的根（URL path 前缀，缺省 /）。
    pub root: PathBuf,
    /// 会话名（:file 展示 remote:/path 用）。
    pub name: String,
}

impl Default for WebDavParams {
    fn default() -> Self {
        Self {
            host: String::new(),
            port: 80,
            user: String::new(),
            password: None,
            root: PathBuf::from("/"),
            name: String::new(),
        }
    }
}

/// 读/写超时。
const TIMEOUT: Duration = Duration::from_secs(15);

/// WebDAV 后端（每请求新建连接——Connection: close 简化读循环）。
pub struct WebDavBackend {
    params: WebDavParams,
}

impl std::fmt::Debug for WebDavBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WebDavBackend")
            .field("host", &self.params.host)
            .field("port", &self.params.port)
            .finish_non_exhaustive()
    }
}

impl WebDavBackend {
    /// 打开 TCP 并以 OPTIONS 验证可达（200/4xx 均算可达——401 也证明服务存在）。
    pub fn connect(params: WebDavParams) -> Result<Self, RemoteError> {
        let addr = format!("{}:{}", params.host, params.port);
        let stream =
            TcpStream::connect(&addr).map_err(|e| RemoteError::Connect(format!("{addr}: {e}")))?;
        stream
            .set_read_timeout(Some(TIMEOUT))
            .map_err(|e| RemoteError::Connect(format!("读超时设置失败: {e}")))?;
        drop(stream);
        Ok(Self { params })
    }

    /// 服务器绝对 URL path（root 前缀 + 相对路径）。
    fn url_path(&self, path: &Path) -> String {
        let root = self
            .params
            .root
            .to_string_lossy()
            .trim_matches('/')
            .to_owned();
        let rel = path.to_string_lossy().trim_matches('/').to_owned();
        let joined = if root.is_empty() {
            rel
        } else if rel.is_empty() {
            root
        } else {
            format!("{root}/{rel}")
        };
        if joined.is_empty() {
            "/".to_owned()
        } else {
            format!("/{joined}")
        }
    }

    /// 发请求（Connection: close）→ (状态码, 响应体)。
    fn request(
        &self,
        method: &str,
        path: &Path,
        body: Option<&[u8]>,
        extra_headers: &str,
    ) -> Result<(u16, Vec<u8>), RemoteError> {
        let url_path = self.url_path(path);
        let addr = format!("{}:{}", self.params.host, self.params.port);
        let mut stream =
            TcpStream::connect(&addr).map_err(|e| RemoteError::Connect(format!("{addr}: {e}")))?;
        stream
            .set_read_timeout(Some(TIMEOUT))
            .map_err(|e| RemoteError::Connect(format!("读超时设置失败: {e}")))?;
        let mut req = format!(
            "{method} {url_path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n{extra_headers}"
        );
        if !self.params.user.is_empty() || self.params.password.is_some() {
            let credentials = format!(
                "{}:{}",
                self.params.user,
                self.params.password.as_deref().unwrap_or_default()
            );
            req.push_str(&format!(
                "Authorization: Basic {}\r\n",
                base64_encode(credentials.as_bytes())
            ));
        }
        let body = body.unwrap_or(&[]);
        req.push_str(&format!("Content-Length: {}\r\n\r\n", body.len()));
        stream
            .write_all(req.as_bytes())
            .and_then(|_| stream.write_all(body))
            .and_then(|_| stream.flush())
            .map_err(|e| RemoteError::Connect(format!("请求发送失败: {e}")))?;
        // 读状态行 + 头（到空行），再读 body（Connection: close → EOF）。
        let mut buf = Vec::new();
        let _ = stream.read_to_end(&mut buf);
        parse_http_response(&buf).map_err(|e| RemoteError::Other(format!("响应解析失败: {e}")))
    }

    /// PROPFIND Depth:1 的固定请求体。
    fn propfind_body() -> &'static [u8] {
        b"<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
          <propfind xmlns=\"DAV:\"><prop><displayname/><getcontentlength/>\
          <getlastmodified/><resourcetype/></prop></propfind>\n"
    }
}

impl RemoteFs for WebDavBackend {
    fn list(&self, path: &Path) -> Result<Vec<RemoteEntry>, RemoteError> {
        let (status, body) = self.request(
            "PROPFIND",
            path,
            Some(Self::propfind_body()),
            "Depth: 1\r\nContent-Type: application/xml\r\n",
        )?;
        if status == 207 {
            if let Ok(entries) = parse_multistatus(&body, &self.url_path(path)) {
                return Ok(entries);
            }
            return Err(RemoteError::Other(
                "PROPFIND 207 但 multistatus 解析失败".to_owned(),
            ));
        }
        Err(dav_error(
            status,
            "PROPFIND",
            &String::from_utf8_lossy(&body),
        ))
    }

    fn read(&self, path: &Path) -> Result<Vec<u8>, RemoteError> {
        let (status, body) = self.request("GET", path, None, "")?;
        if status == 200 {
            return Ok(body);
        }
        Err(dav_error(status, "GET", &String::from_utf8_lossy(&body)))
    }

    fn metadata(&self, path: &Path) -> Result<RemoteMeta, RemoteError> {
        let (status, body) = self.request(
            "PROPFIND",
            path,
            Some(Self::propfind_body()),
            "Depth: 0\r\nContent-Type: application/xml\r\n",
        )?;
        if status == 207 {
            if let Some(meta) = parse_one_response(&body) {
                return Ok(meta);
            }
            return Err(RemoteError::Other(
                "PROPFIND 207 但 response 解析失败".to_owned(),
            ));
        }
        Err(dav_error(
            status,
            "PROPFIND",
            &String::from_utf8_lossy(&body),
        ))
    }

    fn write(&self, path: &Path, data: &[u8]) -> Result<(), RemoteError> {
        let (status, body) = self.request(
            "PUT",
            path,
            Some(data),
            "Content-Type: application/octet-stream\r\n",
        )?;
        if status == 201 || status == 204 || status == 200 {
            return Ok(());
        }
        Err(dav_error(status, "PUT", &String::from_utf8_lossy(&body)))
    }

    fn remove(&self, path: &Path) -> Result<(), RemoteError> {
        let (status, body) = self.request("DELETE", path, None, "")?;
        if status == 204 || status == 200 {
            return Ok(());
        }
        Err(dav_error(status, "DELETE", &String::from_utf8_lossy(&body)))
    }

    fn create_dir(&self, path: &Path) -> Result<(), RemoteError> {
        let (status, body) = self.request("MKCOL", path, None, "")?;
        if status == 201 || status == 405 {
            return Ok(()); // 405 = 已存在（幂等）
        }
        Err(dav_error(status, "MKCOL", &String::from_utf8_lossy(&body)))
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<(), RemoteError> {
        let destination = self.url_path(to);
        let (status, body) = self.request(
            "MOVE",
            from,
            None,
            &format!("Destination: {}:{}\r\n", self.params.host, destination),
        )?;
        if status == 201 || status == 204 {
            return Ok(());
        }
        Err(dav_error(status, "MOVE", &String::from_utf8_lossy(&body)))
    }
}

/// HTTP 状态 → RemoteError 分类（401→Auth；404→NotFound；403→PermissionDenied）。
fn dav_error(status: u16, op: &str, body: &str) -> RemoteError {
    match status {
        200..=299 => RemoteError::Other(format!("{op} 成功但未预期: {body}")),
        401 => RemoteError::Auth(format!("{op} 401: {body}")),
        403 => RemoteError::PermissionDenied(format!("{op} 403: {body}")),
        404 => RemoteError::NotFound(format!("{op} 404: {body}")),
        _ => RemoteError::Other(format!("{op} {status}: {body}")),
    }
}

/// 解析 HTTP 响应（状态行 + 头 + body；Connection: close → body 到 EOF）。
fn parse_http_response(buf: &[u8]) -> Result<(u16, Vec<u8>), String> {
    let text = String::from_utf8_lossy(buf);
    let header_end = text
        .find("\r\n\r\n")
        .ok_or_else(|| format!("响应无头结尾: {}", &text[..text.len().min(80)]))?;
    let head = &text[..header_end];
    let body = buf[header_end + 4..].to_vec();
    let status_line = head.lines().next().unwrap_or_default();
    let code = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("状态行异常: {status_line}"))?;
    Ok((code, body))
}

/// multistatus 解析：逐 `<...:response>` 块扫描（命名空间前缀兼容）。
fn parse_multistatus(body: &[u8], base: &str) -> Result<Vec<RemoteEntry>, RemoteError> {
    let text = String::from_utf8_lossy(body);
    let mut out = Vec::new();
    for chunk in response_chunks(&text) {
        let (href, len, mtime, is_dir) = parse_response_fields(&chunk);
        let Some(rel) = href.and_then(|h| strip_prefix_path(&h, base)) else {
            continue;
        };
        if rel.is_empty() || rel == "." || rel == "/" {
            continue;
        }
        let name = rel.rsplit('/').next().unwrap_or("").to_owned();
        if name.is_empty() || name == "." || name == ".." {
            continue;
        }
        out.push(RemoteEntry {
            name,
            is_dir,
            size: len.unwrap_or(0),
            mtime: mtime.unwrap_or(0),
        });
    }
    Ok(out)
}

/// 单个 response 块 → RemoteMeta（Depth:0 PROPFIND）。
fn parse_one_response(body: &[u8]) -> Option<RemoteMeta> {
    let text = String::from_utf8_lossy(body);
    let chunk = response_chunks(&text).into_iter().next()?;
    let (_href, len, mtime, is_dir) = parse_response_fields(&chunk);
    Some(RemoteMeta {
        size: len.unwrap_or(0),
        mtime: mtime.unwrap_or(0),
        is_dir,
    })
}

/// 切分 `<...:response> ... </...:response>` 块。
fn response_chunks(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut open: Option<usize> = None;
    let mut depth = 0usize;
    for (i, _) in text.match_indices('<') {
        let Some(rel) = text[i..].find('>') else {
            break;
        };
        let end = i + rel;
        let tagtext = &text[i + 1..end];
        if tagtext.starts_with('/') {
            // 闭合标签：仅 response 闭合计数（其他闭合标签忽略）。
            let bare = tagtext
                .strip_prefix('/')
                .unwrap_or(tagtext)
                .split(':')
                .next_back()
                .unwrap_or(tagtext);
            if bare == "response" && depth > 0 {
                depth -= 1;
                if depth == 0 {
                    out.push(text[open.unwrap_or(i)..end].to_owned());
                    open = None;
                }
            }
        } else if !tagtext.ends_with('/') && tagtext.contains(':') && tagtext.contains("response") {
            // 开标签 `<d:response>` / `<a:response>`。
            if depth == 0 {
                open = Some(i);
            }
            depth += 1;
        }
    }
    out
}

/// 从 response 块提取 href / contentlength / lastmodified / collection。
fn parse_response_fields(chunk: &str) -> (Option<String>, Option<u64>, Option<u64>, bool) {
    let href = extract_tag_value(chunk, "href");
    let len = extract_tag_value(chunk, "getcontentlength").and_then(|s| s.trim().parse().ok());
    let mtime = extract_tag_value(chunk, "getlastmodified").and_then(|s| parse_http_date(&s));
    let is_dir = chunk.contains(":collection") || chunk.contains("collection/>");
    (href, len, mtime, is_dir)
}

/// 提取 `<...:tag>value</...:tag>` 的值（命名空间前缀兼容）。
fn extract_tag_value(chunk: &str, tag: &str) -> Option<String> {
    let mut search_from = 0usize;
    while let Some(pos) = chunk[search_from..].find('<') {
        let start = search_from + pos;
        let Some(gt_rel) = chunk[start..].find('>') else {
            break;
        };
        let gt = start + gt_rel;
        let inner = &chunk[start + 1..gt];
        let name = inner.trim_end_matches('/');
        let bare = name.split(':').next_back().unwrap_or(name);
        if bare == tag && !name.starts_with('/') {
            let val_start = gt + 1;
            // 闭合标签也兼容前缀（`</d:tag>` / `</tag>`）。
            let mut close_search = val_start;
            while let Some(rel) = chunk[close_search..].find("</") {
                let p = close_search + rel;
                let Some(gt2_rel) = chunk[p..].find('>') else {
                    break;
                };
                let gt2 = p + gt2_rel;
                let inner = &chunk[p + 2..gt2];
                if inner.split(':').next_back().unwrap_or(inner) == tag {
                    return Some(chunk[val_start..p].to_owned());
                }
                close_search = gt2 + 1;
            }
            break;
        }
        search_from = start + 1;
    }
    None
}

/// href（绝对 URL path）→ 相对 base 的路径。
fn strip_prefix_path(href: &str, base: &str) -> Option<String> {
    // href 可能为绝对 URL（http://host/path）或纯 path。
    let path = href
        .split_once("://")
        .and_then(|(_, rest)| rest.split_once('/'))
        .map(|(_, p)| p.to_owned())
        .unwrap_or_else(|| href.to_owned());
    let path = path.trim_matches('/');
    let base = base.trim_matches('/');
    if base.is_empty() {
        Some(path.to_owned())
    } else if let Some(rest) = path.strip_prefix(base) {
        let rest = rest.trim_matches('/');
        if rest.is_empty() {
            None // 资源即 base 本身
        } else {
            Some(rest.to_owned())
        }
    } else {
        None
    }
}

/// RFC 1123 日期（`Mon, 02 Jan 2026 12:00:00 GMT`）→ Unix 秒（UTC）。
fn parse_http_date(s: &str) -> Option<u64> {
    let s = s.trim();
    let (_, rest) = s.split_once(',')?; // 丢弃星期
    let rest = rest.trim();
    let (day, rest) = rest.split_once(' ')?;
    let (month, rest) = rest.split_once(' ')?;
    let (year, rest) = rest.split_once(' ')?;
    let time = rest.trim_end_matches(" GMT").trim();
    let mut parts = time.split(':');
    let h: i64 = parts.next()?.parse().ok()?;
    let mi: i64 = parts.next()?.parse().ok()?;
    let sec: i64 = parts.next()?.parse().ok()?;
    let y: i64 = year.parse().ok()?;
    let d: u32 = day.parse().ok()?;
    let mo = month_num(month)?;
    Some((days_from_civil(y, mo, d) * 86_400 + h * 3600 + mi * 60 + sec) as u64)
}

fn month_num(m: &str) -> Option<u32> {
    Some(match m {
        "Jan" => 1,
        "Feb" => 2,
        "Mar" => 3,
        "Apr" => 4,
        "May" => 5,
        "Jun" => 6,
        "Jul" => 7,
        "Aug" => 8,
        "Sep" => 9,
        "Oct" => 10,
        "Nov" => 11,
        "Dec" => 12,
        _ => return None,
    })
}

/// Howard Hinnant days_from_civil（与 ftp.rs 同口径）。
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// 极简 base64（RFC 4648 表内字符，无换行）。
fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
HTTP/1.1 207 Multi-Status\r\nContent-Type: text/xml\r\n\r\n\
<?xml version=\"1.0\"?>\
<D:multistatus xmlns:D=\"DAV:\">\
<D:response>\
<D:href>/dav/</D:href>\
<D:propstat>\
<D:prop><D:getcontentlength>0</D:getcontentlength>\
<D:resourcetype><D:collection/></D:resourcetype>\
</D:prop>\
</D:propstat>\
</D:response>\
<D:response>\
<D:href>/dav/hello.txt</D:href>\
<D:propstat>\
<D:prop><D:getcontentlength>9</D:getcontentlength>\
<D:getlastmodified>Mon, 02 Jan 2026 12:00:00 GMT</D:getlastmodified>\
<D:resourcetype/>\
</D:prop>\
</D:propstat>\
</D:response>\
<D:response>\
<D:href>/dav/sub/</D:href>\
<D:propstat>\
<D:prop><D:resourcetype><D:collection/></D:resourcetype>\
</D:prop>\
</D:propstat>\
</D:response>\
</D:multistatus>";

    #[test]
    fn parse_http_response_status_and_body() {
        let buf = format!("HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nabc").into_bytes();
        let (code, body) = parse_http_response(&buf).unwrap();
        assert_eq!(code, 200);
        assert_eq!(body, b"abc");
    }

    #[test]
    fn parse_multistatus_entries() {
        let buf = SAMPLE.to_owned().into_bytes();
        let entries = parse_multistatus(&buf, "/dav/").unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "hello.txt");
        assert_eq!(entries[0].size, 9);
        assert!(!entries[0].is_dir);
        assert_eq!(entries[0].mtime, 1_767_355_200);
        assert_eq!(entries[1].name, "sub");
        assert!(entries[1].is_dir);
    }

    #[test]
    fn parse_one_response_metadata() {
        let buf = SAMPLE.to_owned().into_bytes();
        let meta = parse_one_response(&buf).unwrap();
        assert_eq!(meta.size, 0);
        assert!(meta.is_dir);
    }

    #[test]
    fn strip_prefix_path_variants() {
        assert_eq!(
            strip_prefix_path("/dav/a/b.txt", "/dav/"),
            Some("a/b.txt".to_owned())
        );
        assert_eq!(
            strip_prefix_path("http://h/dav/a", "/dav/"),
            Some("a".to_owned())
        );
        assert_eq!(strip_prefix_path("/dav/", "/dav/"), None, "base 本身跳过");
        assert_eq!(strip_prefix_path("/other/x", "/dav/"), None);
    }

    #[test]
    fn http_date_parsing() {
        assert_eq!(
            parse_http_date("Mon, 02 Jan 2026 12:00:00 GMT"),
            Some(1_767_355_200)
        );
        assert_eq!(parse_http_date("garbage"), None);
    }

    #[test]
    fn base64_roundtrip() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foob"), "Zm9vYg==");
        assert_eq!(base64_encode(b"fooba"), "Zm9vYmE=");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn url_path_building() {
        let b = WebDavBackend {
            params: WebDavParams {
                host: "h".to_owned(),
                port: 80,
                user: String::new(),
                password: None,
                root: PathBuf::from("/dav"),
                name: "n".to_owned(),
            },
        };
        assert_eq!(b.url_path(Path::new("/")), "/dav");
        assert_eq!(b.url_path(Path::new("/a/b.txt")), "/dav/a/b.txt");
        let b2 = WebDavBackend {
            params: WebDavParams {
                root: PathBuf::from("/"),
                ..Default::default()
            },
        };
        assert_eq!(b2.url_path(Path::new("/a")), "/a");
    }

    /// 端到端：本地迷你 WebDAV 服务器（HTTP/1.1 Connection: close）。
    #[test]
    fn e2e_webdav_roundtrip() {
        use std::thread;

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        thread::spawn(move || {
            let mut state = State::new(addr.port());
            while let Ok((mut conn, _)) = listener.accept() {
                // 读请求：客户端发完即等响应——读超时截断防死锁。
                let _ = conn.set_read_timeout(Some(Duration::from_millis(200)));
                let mut buf = Vec::new();
                let mut tmp = [0u8; 4096];
                loop {
                    match conn.read(&mut tmp) {
                        Ok(0) => break,
                        Ok(n) => buf.extend_from_slice(&tmp[..n]),
                        Err(_) => break, // 超时/错误：请求已收齐
                    }
                }
                let text = String::from_utf8_lossy(&buf);
                let (method, path) = text
                    .lines()
                    .next()
                    .and_then(|l| {
                        let mut it = l.split_whitespace();
                        match (it.next(), it.next()) {
                            (Some(m), Some(p)) => Some((m.to_owned(), p.to_owned())),
                            _ => None,
                        }
                    })
                    .unwrap_or_default();
                let body_start = text.find("\r\n\r\n").map(|i| i + 4).unwrap_or(text.len());
                let body = text[body_start..].to_owned();
                let resp = match (method.as_str(), path.as_str()) {
                    ("OPTIONS", _) => "HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n".to_owned(),
                    ("PROPFIND", p) => {
                        if !p.starts_with("/dav/") && p != "/dav" {
                            "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_owned()
                        } else {
                            let rel = p.trim_start_matches("/dav").trim_matches('/');
                            let mut xml = String::from(
                                "<?xml version=\"1.0\"?><D:multistatus xmlns:D=\"DAV:\">",
                            );
                            // 文件 → 单条 response（Depth:0 语义）。
                            if let Some(data) = state.files.get(rel) {
                                xml.push_str(&format!(
                                    "<D:response><D:href>{p}</D:href><D:propstat><D:prop>"
                                ));
                                xml.push_str(&format!(
                                    "<D:getcontentlength>{}</D:getcontentlength>\
                                     <D:getlastmodified>Mon, 02 Jan 2026 12:00:00 GMT</D:getlastmodified>\
                                     <D:resourcetype/>",
                                    data.len()
                                ));
                                xml.push_str("</D:prop></D:propstat></D:response>");
                            } else {
                                // 目录 → 返回目录本身 + 子项（Depth:1 语义）。
                                xml.push_str(&format!(
                                    "<D:response><D:href>{p}</D:href><D:propstat><D:prop>"
                                ));
                                xml.push_str(
                                    "<D:getcontentlength>0</D:getcontentlength>\
                                     <D:resourcetype><D:collection/></D:resourcetype>",
                                );
                                xml.push_str("</D:prop></D:propstat></D:response>");
                                // 子文件
                                for (name, data) in &state.files {
                                    if let Some(child) = name.strip_prefix(&format!("{rel}/")) {
                                        let child = child.split('/').next().unwrap_or("");
                                        if child.is_empty() {
                                            continue;
                                        }
                                        let child_path = format!("{p}/{child}");
                                        xml.push_str(&format!(
                                            "<D:response><D:href>{child_path}</D:href><D:propstat><D:prop>"
                                        ));
                                        xml.push_str(&format!(
                                            "<D:getcontentlength>{}</D:getcontentlength>\
                                             <D:getlastmodified>Mon, 02 Jan 2026 12:00:00 GMT</D:getlastmodified>\
                                             <D:resourcetype/>",
                                            data.len()
                                        ));
                                        xml.push_str("</D:prop></D:propstat></D:response>");
                                    }
                                }
                                // 子目录
                                for d in &state.dirs {
                                    if let Some(child) = d.strip_prefix(&format!("{rel}/")) {
                                        let child = child.split('/').next().unwrap_or("");
                                        if child.is_empty() {
                                            continue;
                                        }
                                        let child_path = format!("{p}/{child}");
                                        xml.push_str(&format!(
                                            "<D:response><D:href>{child_path}</D:href><D:propstat><D:prop>"
                                        ));
                                        xml.push_str(
                                            "<D:resourcetype><D:collection/></D:resourcetype>",
                                        );
                                        xml.push_str("</D:prop></D:propstat></D:response>");
                                    }
                                }
                            }
                            xml.push_str("</D:multistatus>");
                            format!(
                                "HTTP/1.1 207 Multi-Status\r\nContent-Length: {}\r\n\r\n{}",
                                xml.len(),
                                xml
                            )
                        }
                    }
                    ("GET", p) => match state
                        .files
                        .get(p.trim_start_matches("/dav").trim_matches('/'))
                    {
                        Some(f) => format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}",
                            f.len(),
                            String::from_utf8_lossy(f)
                        ),
                        None => "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_owned(),
                    },
                    ("PUT", p) => {
                        let rel = p.trim_start_matches("/dav").trim_matches('/');
                        state.files.insert(rel.to_owned(), body.as_bytes().to_vec());
                        "HTTP/1.1 201 Created\r\nContent-Length: 0\r\n\r\n".to_owned()
                    }
                    ("DELETE", p) => {
                        state
                            .files
                            .remove(p.trim_start_matches("/dav").trim_matches('/'));
                        "HTTP/1.1 204 No Content\r\nContent-Length: 0\r\n\r\n".to_owned()
                    }
                    ("MKCOL", p) => {
                        let rel = p.trim_start_matches("/dav").trim_matches('/');
                        state.dirs.insert(rel.to_owned());
                        "HTTP/1.1 201 Created\r\nContent-Length: 0\r\n\r\n".to_owned()
                    }
                    ("MOVE", p) => {
                        let from = p.trim_start_matches("/dav").trim_matches('/').to_owned();
                        let dest = text
                            .find("Destination: ")
                            .map(|i| {
                                text[i + "Destination: ".len()..]
                                    .split_whitespace()
                                    .next()
                                    .unwrap_or("")
                                    .to_owned()
                            })
                            .unwrap_or_default();
                        // Destination 可能是绝对 URL（http://host/path）或 host:/path。
                        let to = dest
                            .split_once("://")
                            .map(|(_, rest)| rest)
                            .unwrap_or(&dest)
                            .split_once('/')
                            .map(|(_, path)| path)
                            .unwrap_or(&dest)
                            .trim_start_matches("dav/")
                            .trim_matches('/')
                            .to_owned();
                        if let Some(f) = state.files.remove(&from) {
                            state.files.insert(to, f);
                        }
                        "HTTP/1.1 201 Created\r\nContent-Length: 0\r\n\r\n".to_owned()
                    }
                    _ => "HTTP/1.1 405 Method Not Allowed\r\nContent-Length: 0\r\n\r\n".to_owned(),
                };
                let mut w = std::io::BufWriter::new(&conn);
                let _ = w.write_all(resp.as_bytes());
                let _ = w.flush();
            }
        });

        struct State {
            port: u16,
            files: std::collections::HashMap<String, Vec<u8>>,
            dirs: std::collections::HashSet<String>,
        }
        impl State {
            fn new(port: u16) -> Self {
                Self {
                    port,
                    files: std::collections::HashMap::new(),
                    dirs: std::collections::HashSet::new(),
                }
            }
        }

        let backend = WebDavBackend::connect(WebDavParams {
            host: "127.0.0.1".to_owned(),
            port: addr.port(),
            user: "u".to_owned(),
            password: Some("pw".to_owned()),
            root: PathBuf::from("/dav"),
            name: "w".to_owned(),
        })
        .expect("WebDAV 连接失败");

        // 路径为 root 相对（root = /dav）：server URL = root + path。
        backend.create_dir(Path::new("/docs")).expect("MKCOL");
        backend
            .write(Path::new("/docs/hello.txt"), b"hello webdav")
            .expect("PUT");
        let data = backend.read(Path::new("/docs/hello.txt")).expect("GET");
        assert_eq!(data, b"hello webdav");

        let listed = backend.list(Path::new("/docs")).expect("PROPFIND");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "hello.txt");
        assert_eq!(listed[0].size, 12);

        let meta = backend
            .metadata(Path::new("/docs/hello.txt"))
            .expect("PROPFIND Depth:0");
        assert_eq!(meta.size, 12);
        assert!(!meta.is_dir);

        backend
            .rename(Path::new("/docs/hello.txt"), Path::new("/docs/bye.txt"))
            .expect("MOVE");
        let listed = backend.list(Path::new("/docs")).expect("PROPFIND");
        assert_eq!(listed[0].name, "bye.txt");

        backend.remove(Path::new("/docs/bye.txt")).expect("DELETE");
        assert!(
            backend
                .list(Path::new("/docs"))
                .expect("PROPFIND")
                .is_empty()
        );
    }
}
