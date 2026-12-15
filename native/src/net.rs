use super::{Error, Result};
use std::{
    ffi::c_void,
    io::Write,
    net::{IpAddr, ToSocketAddrs},
    ptr,
    time::{Duration, Instant},
};
type H = *mut c_void;
#[link(name = "winhttp")]
extern "system" {
    fn WinHttpOpen(
        agent: *const u16,
        access: u32,
        proxy: *const u16,
        bypass: *const u16,
        flags: u32,
    ) -> H;
    fn WinHttpSetTimeouts(h: H, resolve: i32, connect: i32, send: i32, recv: i32) -> i32;
    fn WinHttpConnect(h: H, host: *const u16, port: u16, reserved: u32) -> H;
    fn WinHttpOpenRequest(
        h: H,
        method: *const u16,
        path: *const u16,
        ver: *const u16,
        refer: *const u16,
        accept: *const *const u16,
        flags: u32,
    ) -> H;
    fn WinHttpSetOption(h: H, opt: u32, buf: *const c_void, size: u32) -> i32;
    fn WinHttpSendRequest(
        h: H,
        headers: *const u16,
        len: u32,
        body: *const c_void,
        bodylen: u32,
        total: u32,
        ctx: usize,
    ) -> i32;
    fn WinHttpReceiveResponse(h: H, p: *mut c_void) -> i32;
    fn WinHttpQueryHeaders(
        h: H,
        level: u32,
        name: *const u16,
        buf: *mut c_void,
        size: *mut u32,
        index: *mut u32,
    ) -> i32;
    fn WinHttpReadData(h: H, buf: *mut c_void, len: u32, n: *mut u32) -> i32;
    fn WinHttpCloseHandle(h: H) -> i32;
}
struct Handle(H);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
fn fail() -> Error {
    Error::new(
        502,
        format!("Lỗi kết nối Windows: {}", std::io::Error::last_os_error()),
    )
}
fn handle(h: H) -> Result<Handle> {
    if h.is_null() {
        Err(fail())
    } else {
        Ok(Handle(h))
    }
}
fn ok(r: i32) -> Result<()> {
    if r == 0 {
        Err(fail())
    } else {
        Ok(())
    }
}
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
pub const PAGES: &[&str] = &["tiktok.com", "douyin.com", "iesdouyin.com"];
pub const MEDIA: &[&str] = &[
    "tiktok.com",
    "douyin.com",
    "iesdouyin.com",
    "tiktokcdn.com",
    "tiktokcdn-us.com",
    "tiktokcdn-eu.com",
    "byteoversea.com",
    "ibytedtos.com",
    "musical.ly",
    "tiktokv.com",
    "tiktokv.us",
    "tiktokcdn-us.net",
    "douyinvod.com",
    "douyinpic.com",
    "byteimg.com",
    "pstatp.com",
    "amemv.com",
    "bytedance.com",
    "bytecdn.cn",
    "zjcdn.com",
    "snssdk.com",
    "tiktokcdn-eu.net",
];
pub fn belongs(host: &str, root: &str) -> bool {
    host == root || host.strip_suffix(root).is_some_and(|s| s.ends_with('.'))
}
#[derive(Clone)]
pub struct Url {
    pub host: String,
    pub path: String,
}
impl Url {
    pub fn parse(s: &str, roots: &[&str]) -> Result<Self> {
        let bad = || Error::new(422, "Địa chỉ HTTPS không thuộc miền được phép.");
        if s.len() > 16384 || s.bytes().any(|b| b <= 32 || b == 127 || b == b'\\') {
            return Err(bad());
        }
        let tail = s
            .strip_prefix("https://")
            .ok_or_else(bad)?
            .split('#')
            .next()
            .unwrap_or("");
        let n = tail.find(['/', '?']).unwrap_or(tail.len());
        let authority = &tail[..n];
        let host = authority
            .strip_suffix(":443")
            .unwrap_or(authority)
            .to_ascii_lowercase();
        if !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
            || host.contains("..")
            || !roots.iter().any(|r| belongs(&host, r))
        {
            return Err(bad());
        }
        let mut path = tail[n..].to_owned();
        if !path.starts_with('/') {
            path.insert(0, '/')
        }
        Ok(Self { host, path })
    }
    fn join(&self, s: &str) -> String {
        if s.starts_with("//") {
            format!("https:{s}")
        } else if s.starts_with('/') {
            format!("https://{}{s}", self.host)
        } else if s.contains("://") {
            s.into()
        } else if s.starts_with('?') {
            format!(
                "https://{}{}{s}",
                self.host,
                self.path.split('?').next().unwrap_or("/")
            )
        } else {
            let dir = self
                .path
                .split('?')
                .next()
                .unwrap_or("/")
                .rsplit_once('/')
                .map_or("", |x| x.0);
            format!("https://{}{dir}/{s}", self.host)
        }
    }
}
pub fn escape(s: &str) -> String {
    use std::fmt::Write;
    let mut a = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            a.push(b as char)
        } else {
            let _ = write!(a, "%{b:02X}");
        }
    }
    a
}
pub fn decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut v = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let n = u8::from_str_radix(std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?, 16).ok()?;
            v.push(n);
            i += 3
        } else {
            v.push(b[i]);
            i += 1
        }
    }
    String::from_utf8(v).ok()
}

fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            !(a == 0
                || a == 10
                || a == 127
                || a >= 224
                || (a == 100 && (64..128).contains(&b))
                || (a == 169 && b == 254)
                || (a == 172 && (16..32).contains(&b))
                || (a == 192 && (b == 168 || b == 0 || b == 88 && c == 99))
                || (a == 198 && (b == 18 || b == 19 || b == 51 && c == 100))
                || (a == 203 && b == 0 && c == 113))
        }
        IpAddr::V6(ip) => {
            let s = ip.segments();
            (s[0] & 0xe000) == 0x2000
                && s[0] != 0x2002
                && !(s[0] == 0x2001 && (s[1] <= 0x1ff || s[1] == 0xdb8))
                && !(s[0] == 0x3fff && s[1] <= 0x0fff)
        }
    }
}
fn header(h: H, id: u32) -> Option<String> {
    let mut size = 0;
    unsafe {
        WinHttpQueryHeaders(
            h,
            id,
            ptr::null(),
            ptr::null_mut(),
            &mut size,
            ptr::null_mut(),
        );
    }
    if size == 0 || size > 65536 {
        return None;
    }
    let mut buf = vec![0u16; size as usize / 2 + 1];
    unsafe {
        if WinHttpQueryHeaders(
            h,
            id,
            ptr::null(),
            buf.as_mut_ptr().cast(),
            &mut size,
            ptr::null_mut(),
        ) == 0
        {
            return None;
        }
    }
    Some(
        String::from_utf16_lossy(&buf[..size as usize / 2])
            .trim_end_matches('\0')
            .to_owned(),
    )
}
pub struct Web(Handle, bool);
// Synchronous WinHTTP sessions support concurrent independent request handles.
unsafe impl Send for Web {}
unsafe impl Sync for Web {}
impl Web {
    pub fn new() -> Result<Self> {
        Self::session(false)
    }
    pub fn facebook() -> Result<Self> {
        Self::session(true)
    }
    fn session(facebook: bool) -> Result<Self> {
        let ua = wide(if facebook {
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/153.0.0.0 Safari/537.36"
        } else {
            "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 Version/17.0 Mobile/15E148 Safari/604.1"
        });
        unsafe {
            let h = handle(WinHttpOpen(ua.as_ptr(), 1, ptr::null(), ptr::null(), 0))?;
            ok(WinHttpSetTimeouts(h.0, 4000, 5000, 10000, 12000))?;
            Ok(Self(h, facebook))
        }
    }
    fn request(&self, url: &str, roots: &[&str], refer: &str) -> Result<(Handle, Handle, String)> {
        self.request_until(url, roots, refer, |_| false)
    }
    fn request_until(
        &self,
        url: &str,
        roots: &[&str],
        refer: &str,
        found: impl Fn(&str) -> bool,
    ) -> Result<(Handle, Handle, String)> {
        let mut next = url.to_string();
        for _ in 0..7 {
            let u = Url::parse(&next, roots)?;
            let mut ips: Vec<_> = (u.host.as_str(), 443)
                .to_socket_addrs()
                .map_err(|_| Error::new(502, "DNS thất bại."))?
                .map(|a| a.ip())
                .collect();
            if ips.is_empty() || ips.iter().any(|ip| !public(*ip)) {
                return Err(Error::new(422, "DNS trả địa chỉ không công cộng."));
            }
            ips.sort_by_key(|ip| ip.is_ipv6());
            ips.dedup();
            let mut last = None;
            let mut redirected = false;
            for ip in ips.iter().take(3) {
                let result = (|| unsafe {
                    let conn = handle(WinHttpConnect(self.0 .0, wide(&u.host).as_ptr(), 443, 0))?;
                    let req = handle(WinHttpOpenRequest(
                        conn.0,
                        wide("GET").as_ptr(),
                        wide(&u.path).as_ptr(),
                        ptr::null(),
                        ptr::null(),
                        ptr::null(),
                        0x00800000 | 0x40,
                    ))?;
                    let pin = wide(&ip.to_string());
                    ok(WinHttpSetOption(
                        req.0,
                        165,
                        pin.as_ptr().cast(),
                        ((pin.len() - 1) * 2) as u32,
                    ))?;
                    let never = 0u32;
                    ok(WinHttpSetOption(
                        req.0,
                        88,
                        (&never as *const u32).cast(),
                        4,
                    ))?;
                    let mut extra=String::from("Accept: */*\r\nAccept-Encoding: identity\r\nAccept-Language: en-US,en;q=0.9\r\n");
                    if self.1 && (belongs(&u.host, "facebook.com") || belongs(&u.host, "fb.watch"))
                    {
                        extra="Accept: text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8\r\nAccept-Language: en-us,en;q=0.5\r\nAccept-Encoding: identity\r\nSec-Fetch-Mode: navigate\r\n".into()
                    }
                    if !refer.is_empty() {
                        extra.push_str(&format!("Referer: {refer}\r\n"))
                    }
                    ok(WinHttpSendRequest(
                        req.0,
                        wide(&extra).as_ptr(),
                        u32::MAX,
                        ptr::null(),
                        0,
                        0,
                        0,
                    ))?;
                    ok(WinHttpReceiveResponse(req.0, ptr::null_mut()))?;
                    Ok((conn, req))
                })();
                let (conn, req) = match result {
                    Ok(pair) => pair,
                    Err(e) => {
                        last = Some(e);
                        continue;
                    }
                };
                let status = header(req.0, 19).unwrap_or_default();
                if ["301", "302", "303", "307", "308"].contains(&status.as_str()) {
                    let loc = header(req.0, 33)
                        .ok_or_else(|| Error::new(502, "Thiếu địa chỉ chuyển hướng."))?;
                    next = u.join(&loc);
                    Url::parse(&next, roots)?;
                    if found(&next) {
                        return Ok((conn, req, next));
                    }
                    redirected = true;
                    break;
                }
                if status != "200" {
                    return Err(Error::new(502, format!("Nguồn trả HTTP {status}.")));
                }
                return Ok((conn, req, next));
            }
            if !redirected {
                return Err(last.unwrap_or_else(fail));
            }
        }
        Err(Error::new(502, "Nguồn chuyển hướng quá nhiều lần."))
    }
    pub fn resolve(&self, url: &str) -> Result<String> {
        Ok(self.request(url, PAGES, "")?.2)
    }
    pub fn resolve_on(
        &self,
        url: &str,
        roots: &[&str],
        found: impl Fn(&str) -> bool,
    ) -> Result<String> {
        Ok(self.request_until(url, roots, "", found)?.2)
    }
    pub fn resolve_media(&self, url: &str, refer: &str) -> Result<String> {
        Ok(self.request(url, MEDIA, refer)?.2)
    }
    pub fn read(
        &self,
        url: &str,
        roots: &[&str],
        refer: &str,
        max: u64,
        out: &mut impl Write,
    ) -> Result<u64> {
        self.read_progress(url, roots, refer, max, out, |_, _| {})
    }
    pub fn read_progress(
        &self,
        url: &str,
        roots: &[&str],
        refer: &str,
        max: u64,
        out: &mut impl Write,
        mut progress: impl FnMut(u64, Option<u64>),
    ) -> Result<u64> {
        let (_conn, req, _) = self.request(url, roots, refer)?;
        let len = header(req.0, 5).and_then(|v| v.parse::<u64>().ok());
        if len.is_some_and(|n| n > max) {
            return Err(Error::new(413, "File vượt giới hạn dung lượng."));
        }
        let start = Instant::now();
        progress(0, len);
        let mut n = 0;
        let mut buf = vec![0; 65536];
        loop {
            if start.elapsed() > Duration::from_secs(120) {
                return Err(Error::new(504, "Hết thời gian tải."));
            }
            let mut got = 0;
            unsafe {
                ok(WinHttpReadData(
                    req.0,
                    buf.as_mut_ptr().cast(),
                    buf.len() as u32,
                    &mut got,
                ))?
            }
            if got == 0 {
                break;
            }
            n += got as u64;
            if n > max {
                return Err(Error::new(413, "File vượt giới hạn dung lượng."));
            }
            out.write_all(&buf[..got as usize])?;
            progress(n, len);
        }
        if n == 0 || len.is_some_and(|x| x != n) {
            return Err(Error::new(502, "Nguồn trả file không đầy đủ."));
        }
        Ok(n)
    }
    pub fn text(&self, url: &str, roots: &[&str], refer: &str, max: u64) -> Result<String> {
        let mut buf = vec![];
        self.read(url, roots, refer, max, &mut buf)?;
        String::from_utf8(buf).map_err(|_| Error::new(502, "Nguồn không phải văn bản UTF-8."))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn denies_private_targets() {
        for s in [
            "127.0.0.1",
            "192.168.0.1",
            "100.64.0.1",
            "::1",
            "::ffff:127.0.0.1",
            "2002::1",
        ] {
            assert!(!public(s.parse().unwrap()))
        }
        for u in [
            "https://www.tiktok.com@localhost/",
            "https://x.tiktok.com.bad/",
            "https://douyin.com:9000/",
        ] {
            assert!(Url::parse(u, PAGES).is_err())
        }
    }
}
