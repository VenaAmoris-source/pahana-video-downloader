mod archive;
mod extract;
mod facebook;
mod fmp4;
mod json;
mod media;
mod mp4;
mod net;
mod platform;
mod windows_media;
use json::{obj, J};
use std::{
    collections::{HashMap, VecDeque},
    fs::{self, File},
    io::{self, Read, Write},
    net::{IpAddr, Ipv4Addr, TcpListener, TcpStream},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
#[derive(Debug)]
pub struct Error {
    code: u16,
    msg: String,
}
impl Error {
    pub fn new(code: u16, msg: impl Into<String>) -> Self {
        Self {
            code,
            msg: msg.into(),
        }
    }
}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::new(500, format!("Lỗi I/O: {e}"))
    }
}
type Result<T> = std::result::Result<T, Error>;
#[link(name = "bcrypt")]
extern "system" {
    fn BCryptGenRandom(h: usize, p: *mut u8, n: u32, flags: u32) -> i32;
}
#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(
        h: usize,
        op: *const u16,
        file: *const u16,
        args: *const u16,
        dir: *const u16,
        show: i32,
    ) -> isize;
}
#[link(name = "kernel32")]
extern "system" {
    fn SetConsoleCtrlHandler(handler: extern "system" fn(u32) -> i32, add: i32) -> i32;
}
static STOP: AtomicBool = AtomicBool::new(false);
extern "system" fn interrupt(code: u32) -> i32 {
    if code <= 1 {
        STOP.store(true, Ordering::Release);
        1
    } else {
        0
    }
}
fn random() -> Result<String> {
    use std::fmt::Write;
    let mut b = [0u8; 24];
    if unsafe { BCryptGenRandom(0, b.as_mut_ptr(), 24, 2) } != 0 {
        return Err(Error::new(500, "Bộ tạo khóa Windows không sẵn sàng."));
    }
    let mut s = String::with_capacity(48);
    for v in b {
        write!(s, "{v:02x}").unwrap()
    }
    Ok(s)
}
struct Dir(PathBuf);
impl Dir {
    fn new(root: &std::path::Path) -> Result<Self> {
        let p = root.join(format!("pahana-{}", random()?));
        fs::create_dir(&p)?;
        Ok(Self(p))
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
struct Permit(Arc<AtomicUsize>);
impl Permit {
    fn new(v: &Arc<AtomicUsize>, max: usize) -> Result<Self> {
        v.try_update(Ordering::AcqRel, Ordering::Acquire, |n| {
            (n < max).then_some(n + 1)
        })
        .map_err(|_| Error::new(429, "Máy chủ đang bận. Thử lại sau."))?;
        Ok(Self(v.clone()))
    }
}
impl Drop for Permit {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}
struct Download {
    product: media::Product,
    _dir: Dir,
    _permit: Permit,
}
struct Cache {
    posts: HashMap<String, (Instant, Arc<extract::Post>)>,
    files: HashMap<String, (Instant, Download)>,
    hits: HashMap<IpAddr, VecDeque<Instant>>,
}
struct Server {
    key: String,
    host: String,
    root: Dir,
    cache: Mutex<Cache>,
    heavy: Arc<AtomicUsize>,
    disk: Arc<AtomicUsize>,
}
const TTL: Duration = Duration::from_secs(600);
impl Server {
    fn lock(&self) -> std::sync::MutexGuard<'_, Cache> {
        self.cache.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn purge(&self) {
        let mut c = self.lock();
        c.posts.retain(|_, (t, _)| t.elapsed() < TTL);
        c.files.retain(|_, (t, _)| t.elapsed() < TTL);
        c.hits.retain(|_, q| {
            q.back()
                .is_some_and(|t| t.elapsed() < Duration::from_secs(60))
        })
    }
    fn post(&self, key: &str) -> Result<Arc<extract::Post>> {
        self.lock()
            .posts
            .get(key)
            .filter(|(t, _)| t.elapsed() < TTL)
            .map(|(_, p)| p.clone())
            .ok_or_else(|| Error::new(410, "Phiên hết hạn. Hãy phân tích lại."))
    }
    fn limit(&self, ip: IpAddr) -> Result<()> {
        let mut c = self.lock();
        if c.hits.len() >= 2048 && !c.hits.contains_key(&ip) {
            return Err(Error::new(429, "Đã đạt giới hạn kết nối."));
        }
        let q = c.hits.entry(ip).or_default();
        while q
            .front()
            .is_some_and(|t| t.elapsed() >= Duration::from_secs(60))
        {
            q.pop_front();
        }
        if q.len() >= 240 {
            return Err(Error::new(429, "Quá nhiều yêu cầu. Thử lại sau một phút."));
        }
        q.push_back(Instant::now());
        Ok(())
    }
    fn make(
        &self,
        p: &extract::Post,
        choice: &str,
        idx: Option<usize>,
        zip: bool,
    ) -> Result<Download> {
        let _fb_guard = if p.platform == "Facebook" {
            let guard = p.transfer_lock.try_lock().map_err(|_| {
                Error::new(
                    429,
                    "Phiên Facebook này đang tải. Hãy chờ tác vụ hiện tại hoàn tất.",
                )
            })?;
            p.progress.reset();
            Some(guard)
        } else {
            None
        };
        let permit = Permit::new(&self.disk, 4)?;
        let dir = Dir::new(&self.root.0)?;
        let result = if zip {
            media::shortcut(p, choice, &dir.0)
        } else {
            media::prepare(p, choice, idx, &dir.0)
        };
        if _fb_guard.is_some() {
            p.progress.reset();
        }
        let product = result?;
        Ok(Download {
            product,
            _dir: dir,
            _permit: permit,
        })
    }
}
struct Request {
    method: String,
    path: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}
fn input() -> Error {
    Error::new(422, "Dữ liệu gửi lên không hợp lệ.")
}
impl Request {
    fn read(s: &mut TcpStream) -> Result<Self> {
        let start = Instant::now();
        let mut buf = Vec::new();
        let mut chunk = [0; 4096];
        let head = loop {
            if start.elapsed() > Duration::from_secs(10) {
                return Err(Error::new(408, "Hết thời gian đọc yêu cầu."));
            }
            let n = s.read(&mut chunk)?;
            if n == 0 {
                return Err(input());
            }
            buf.extend_from_slice(&chunk[..n]);
            if let Some(i) = buf.windows(4).position(|a| a == b"\r\n\r\n") {
                break i;
            }
            if buf.len() > 16384 {
                return Err(Error::new(413, "Header quá lớn."));
            }
        };
        if head > 16384 {
            return Err(input());
        }
        let mut lines = std::str::from_utf8(&buf[..head])
            .map_err(|_| input())?
            .split("\r\n");
        let mut line = lines.next().ok_or_else(input)?.split(' ');
        let method = line.next().ok_or_else(input)?.to_string();
        let path = line
            .next()
            .ok_or_else(input)?
            .split('?')
            .next()
            .unwrap_or("")
            .to_string();
        if !matches!(line.next(), Some("HTTP/1.1" | "HTTP/1.0")) || line.next().is_some() {
            return Err(input());
        }
        let mut headers = HashMap::new();
        for l in lines {
            let (k, v) = l.split_once(':').ok_or_else(input)?;
            let k = k.to_ascii_lowercase();
            if k.is_empty() || !k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
                return Err(input());
            }
            if headers.insert(k, v.trim().to_string()).is_some() {
                return Err(input());
            }
        }
        if headers.contains_key("transfer-encoding") {
            return Err(input());
        }
        let len = headers
            .get("content-length")
            .map(|s| s.parse::<usize>())
            .transpose()
            .map_err(|_| input())?
            .unwrap_or(0);
        if len > 16384 {
            return Err(Error::new(413, "Yêu cầu quá lớn."));
        }
        let mut body = buf.split_off(head + 4);
        if body.len() > len {
            return Err(input());
        }
        while body.len() < len {
            if start.elapsed() > Duration::from_secs(15) {
                return Err(input());
            }
            let left = (len - body.len()).min(chunk.len());
            let n = s.read(&mut chunk[..left])?;
            if n == 0 {
                return Err(input());
            }
            body.extend_from_slice(&chunk[..n])
        }
        Ok(Self {
            method,
            path,
            headers,
            body,
        })
    }
    fn data(&self, keys: &[&str]) -> Result<J> {
        let j = json::parse(std::str::from_utf8(&self.body).map_err(|_| input())?)?;
        if !matches!(&j,J::Obj(o) if o.keys().all(|k|keys.contains(&k.as_str()))) {
            return Err(input());
        }
        Ok(j)
    }
}
enum Reply {
    Data(&'static str, Vec<u8>),
    File(Download),
}
fn json_reply(j: J) -> Reply {
    Reply::Data(
        "application/json; charset=utf-8",
        j.stringify().into_bytes(),
    )
}
fn authenticated(key: &str, s: &str) -> bool {
    let Some(s) = s.strip_prefix("Bearer ") else {
        return false;
    };
    s.len() == key.len() && s.bytes().zip(key.bytes()).fold(0, |a, (b, c)| a | (b ^ c)) == 0
}
fn route(s: &Server, r: Request, ip: IpAddr) -> Result<Reply> {
    let host = r.headers.get("host").map(String::as_str).unwrap_or("");
    if host != s.host {
        return Err(Error::new(400, "Host không hợp lệ."));
    }
    if r.path.starts_with("/api/") {
        s.limit(ip)?;
        if !authenticated(
            &s.key,
            r.headers
                .get("authorization")
                .map(String::as_str)
                .unwrap_or(""),
        ) {
            return Err(Error::new(401, "Khóa API không hợp lệ."));
        }
    }
    match (r.method.as_str(), r.path.as_str()) {
        ("GET", "/health") => return Ok(json_reply(obj([("status", "ok".into())]))),
        ("GET", "/" | "/index.html") => {
            return Ok(Reply::Data(
                "text/html; charset=utf-8",
                include_bytes!("../../app/web/index.html").to_vec(),
            ))
        }
        ("GET", "/style.css") => {
            return Ok(Reply::Data(
                "text/css; charset=utf-8",
                include_bytes!("../../app/web/style.css").to_vec(),
            ))
        }
        ("GET", "/app.js") => {
            return Ok(Reply::Data(
                "text/javascript; charset=utf-8",
                include_bytes!("../../app/web/app.js").to_vec(),
            ))
        }
        ("POST", "/api/analyze" | "/api/shortcut") => {
            let zip = r.path.ends_with("/shortcut");
            let keys: &[&str] = if zip {
                &["text", "hd_lookup", "quality"]
            } else {
                &["text", "hd_lookup"]
            };
            let j = r.data(keys)?;
            let text = j.get("text").text();
            if text.is_empty() || text.chars().count() > 4096 {
                return Err(input());
            }
            let hd = match j.get("hd_lookup") {
                J::Null => false,
                J::Bool(b) => *b,
                _ => return Err(input()),
            };
            let choice = match j.get("quality") {
                J::Null => "1080plus",
                J::Str(s) if s == "best" || s == "1080plus" => s,
                _ => return Err(input()),
            };
            let _slot = Permit::new(&s.heavy, 2)?;
            let p = platform::analyze(text, hd)?;
            let choice = if p.platform == "Facebook" && j.get("quality") == &J::Null {
                "best"
            } else {
                choice
            };
            if zip {
                return Ok(Reply::File(s.make(&p, choice, None, true)?));
            }
            let key = random()?;
            let J::Obj(mut info) = p.info() else {
                unreachable!()
            };
            info.insert("id".into(), key.as_str().into());
            info.insert("expires_in".into(), 600u64.into());
            let mut c = s.lock();
            if c.posts.len() >= 64 {
                if let Some(k) = c
                    .posts
                    .iter()
                    .min_by_key(|(_, v)| v.0)
                    .map(|(k, _)| k.clone())
                {
                    c.posts.remove(&k);
                }
            }
            c.posts.insert(key, (Instant::now(), p));
            return Ok(json_reply(J::Obj(info)));
        }
        _ => (),
    }
    let parts = r.path.split('/').collect::<Vec<_>>();
    match (r.method.as_str(), parts.as_slice()) {
        ("GET", ["", "api", "posts", k]) => Ok(json_reply(s.post(k)?.info())),
        ("GET", ["", "api", "posts", k, "qualities"]) => Ok(json_reply(s.post(k)?.qualities())),
        ("GET", ["", "api", "posts", k, "thumbnail"]) => {
            let p = s.post(k)?;
            if p.platform != "Facebook" || p.thumbnail.is_empty() {
                return Err(Error::new(404, "Bài không có ảnh đại diện."));
            }
            let _slot = Permit::new(&s.heavy, 2)?;
            let mut bytes = Vec::new();
            p.web.read(
                &p.thumbnail,
                crate::facebook::CDN,
                &p.url,
                6 << 20,
                &mut bytes,
            )?;
            let mime = if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
                "image/jpeg"
            } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
                "image/png"
            } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
                "image/webp"
            } else {
                return Err(Error::new(422, "Ảnh đại diện không được hỗ trợ."));
            };
            Ok(Reply::Data(mime, bytes))
        }
        ("GET", ["", "api", "posts", k, "progress"]) => {
            Ok(json_reply(s.post(k)?.progress.snapshot()))
        }
        ("POST", ["", "api", "posts", k, "prepare"]) => {
            let _slot = Permit::new(&s.heavy, 2)?;
            let p = s.post(k)?;
            let j = r.data(&["quality", "image_index"])?;
            let choice = match j.get("quality") {
                J::Null => "best",
                J::Str(q)
                    if matches!(q.as_str(), "best" | "1080plus")
                        || q.len() <= 2
                            && !q.is_empty()
                            && q.bytes().all(|b| b.is_ascii_digit()) =>
                {
                    q
                }
                _ => return Err(input()),
            };
            let idx = match j.get("image_index") {
                J::Null => None,
                J::Num(n) if n.fract() == 0. && (0.0..100.0).contains(n) => Some(*n as usize),
                _ => return Err(input()),
            };
            let d = s.make(&p, choice, idx, false)?;
            let key = random()?;
            let J::Obj(mut info) = d.product.info.clone() else {
                unreachable!()
            };
            for (k, v) in [
                ("download_path", format!("/api/files/{key}").into()),
                ("bytes", d.product.path.metadata()?.len().into()),
                ("name", d.product.name().into()),
                ("mime", d.product.mime.into()),
                ("expires_in", 600u64.into()),
            ] {
                info.insert(k.into(), v);
            }
            s.lock().files.insert(key, (Instant::now(), d));
            Ok(json_reply(J::Obj(info)))
        }
        ("GET", ["", "api", "files", k]) => {
            if r.headers.contains_key("range") {
                return Err(Error::new(416, "Hãy tải toàn bộ file."));
            }
            let (t, d) = s
                .lock()
                .files
                .remove(*k)
                .ok_or_else(|| Error::new(410, "File đã tải hoặc hết hạn."))?;
            if t.elapsed() >= TTL {
                return Err(Error::new(410, "File đã hết hạn."));
            }
            Ok(Reply::File(d))
        }
        _ => Err(Error::new(404, "Không tìm thấy.")),
    }
}
fn send(s: &mut TcpStream, code: u16, reply: Reply) -> Result<()> {
    let (mime, size, name) = match &reply {
        Reply::Data(m, b) => (*m, b.len() as u64, None),
        Reply::File(d) => (
            d.product.mime,
            d.product.path.metadata()?.len(),
            Some(d.product.name()),
        ),
    };
    let reason = match code {
        200 => "OK",
        401 => "Unauthorized",
        404 => "Not Found",
        410 => "Gone",
        413 => "Content Too Large",
        422 => "Unprocessable Content",
        429 => "Too Many Requests",
        502 => "Bad Gateway",
        _ => "Error",
    };
    write!(s,"HTTP/1.1 {code} {reason}\r\nContent-Type: {mime}\r\nContent-Length: {size}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'self'; img-src 'self' blob:; media-src 'self' blob:; frame-ancestors 'none'; base-uri 'none'; form-action 'self'\r\n")?;
    if let Some(n) = name {
        write!(
            s,
            "Content-Disposition: attachment; filename=\"{n}\"\r\nAccept-Ranges: none\r\n"
        )?
    }
    if code == 401 {
        write!(s, "WWW-Authenticate: Bearer\r\n")?
    }
    if code == 429 {
        write!(s, "Retry-After: 15\r\n")?
    }
    write!(s, "\r\n")?;
    match reply {
        Reply::Data(_, b) => s.write_all(&b)?,
        Reply::File(d) => {
            io::copy(&mut File::open(&d.product.path)?, s)?;
        }
    }
    Ok(())
}
fn start() -> Result<()> {
    let mut bind = Ipv4Addr::LOCALHOST;
    let mut port = 8787;
    let mut custom_port = false;
    let mut browser = true;
    let mut service = false;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--no-browser" => browser = false,
            "--service" => {
                service = true;
                browser = false;
                custom_port = true;
            }
            "--bind" => {
                bind = args
                    .next()
                    .and_then(|v| v.parse::<Ipv4Addr>().ok())
                    .filter(|ip| ip.is_loopback() || ip.is_private())
                    .ok_or_else(input)?
            }
            "--port" => {
                port = args
                    .next()
                    .and_then(|v| v.parse::<u16>().ok())
                    .ok_or_else(input)?;
                custom_port = true
            }
            _ => {
                return Err(Error::new(
                    422,
                    "Options: --no-browser --service --bind <private IPv4> --port <port>",
                ))
            }
        }
    }
    let listener = match TcpListener::bind((bind, port)) {
        Ok(s) => s,
        Err(e)
            if bind.is_loopback()
                && !custom_port
                && matches!(
                    e.kind(),
                    io::ErrorKind::AddrInUse | io::ErrorKind::PermissionDenied
                ) =>
        {
            TcpListener::bind((bind, 0))?
        }
        Err(e) => return Err(e.into()),
    };
    let host = listener.local_addr()?.to_string();
    let key = if bind.is_loopback() && !service {
        random()?
    } else {
        std::env::var("PAHANA_API_KEY")
            .ok()
            .filter(|s| s.len() >= 32 && s.is_ascii() && s.bytes().all(|b| b > 32 && b < 127))
            .ok_or_else(|| {
                Error::new(
                    422,
                    "LAN/service requires PAHANA_API_KEY (32+ ASCII characters).",
                )
            })?
    };
    let link = if bind.is_loopback() && !service {
        format!("http://{host}/#pahana-session={key}")
    } else {
        format!("http://{host}/")
    };
    let state = Arc::new(Server {
        key,
        host: host.clone(),
        root: Dir::new(&std::env::temp_dir())?,
        cache: Mutex::new(Cache {
            posts: HashMap::new(),
            files: HashMap::new(),
            hits: HashMap::new(),
        }),
        heavy: Default::default(),
        disk: Default::default(),
    });
    println!("PAHANA native - http://{host}/\nKeep this window open. Ctrl+C to stop.");
    if !browser
        || unsafe {
            ShellExecuteW(
                0,
                net::wide("open").as_ptr(),
                net::wide(&link).as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
            )
        } <= 32
    {
        println!("{link}")
    }
    unsafe {
        SetConsoleCtrlHandler(interrupt, 1);
    }
    listener.set_nonblocking(true)?;
    let workers: Arc<AtomicUsize> = Default::default();
    let mut cleaned = Instant::now();
    let mut pool = vec![];
    while !STOP.load(Ordering::Acquire) {
        if cleaned.elapsed() > Duration::from_secs(10) {
            state.purge();
            cleaned = Instant::now()
        }
        match listener.accept() {
            Ok((mut s, addr)) => {
                s.set_nonblocking(false)?;
                s.set_read_timeout(Some(Duration::from_secs(8)))?;
                s.set_write_timeout(Some(Duration::from_secs(30)))?;
                let permit = match Permit::new(&workers, 32) {
                    Ok(p) => p,
                    Err(_) => {
                        drop(s);
                        continue;
                    }
                };
                let srv = state.clone();
                let task = thread::spawn(move || {
                    let _permit = permit;
                    let r = Request::read(&mut s).and_then(|r| route(&srv, r, addr.ip()));
                    let (code, body) = match r {
                        Ok(reply) => (200, reply),
                        Err(e) => (e.code, json_reply(obj([("error", e.msg.into())]))),
                    };
                    let _ = send(&mut s, code, body);
                });
                pool.push(task);
                pool.retain(|j| !j.is_finished())
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(20))
            }
            Err(e) => return Err(e.into()),
        }
    }
    for h in pool {
        let _ = h.join();
    }
    Ok(())
}
fn main() {
    if let Err(e) = start() {
        eprintln!("{}", e.msg);
        std::process::exit(1)
    }
}
