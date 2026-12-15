use super::{
    json::{self, obj, J},
    net::{self, Url, Web, MEDIA, PAGES},
    Error, Result,
};
use std::collections::HashSet;
use std::sync::Arc;

#[derive(Clone, Default)]
pub struct Variant {
    pub split: bool,
    pub audio: String,
    pub urls: Vec<String>,
    pub width: u64,
    pub height: u64,
    pub bitrate: f64,
    pub fps: f64,
    pub size: u64,
    pub codec: String,
    pub mark: u8,
    pub source: String,
    pub request: u64,
}
fn n(v: f64) -> J {
    if v > 0. {
        v.into()
    } else {
        J::Null
    }
}
impl Variant {
    pub fn rank(&self) -> (u8, u64, u64, u64, u64) {
        (
            self.mark,
            self.width.saturating_mul(self.height),
            self.bitrate as u64,
            self.fps as u64,
            self.size,
        )
    }
    pub fn info(&self, i: usize) -> J {
        obj([
            ("id", i.to_string().into()),
            ("width", n(self.width as f64)),
            ("height", n(self.height as f64)),
            ("bytes", n(self.size as f64)),
            ("fps", n(self.fps)),
            (
                "codec",
                if self.codec.is_empty() {
                    J::Null
                } else {
                    self.codec.as_str().into()
                },
            ),
            ("bitrate_kbps", n(self.bitrate)),
            ("watermark", self.watermark().into()),
            ("source", self.source.as_str().into()),
        ])
    }
    pub fn watermark(&self) -> &'static str {
        match self.mark {
            2 => "clean",
            0 => "marked",
            _ => "unknown",
        }
    }
}
pub struct Post {
    pub thumbnail: String,
    pub duration: f64,
    pub progress: crate::media::Progress,
    pub transfer_lock: std::sync::Mutex<()>,
    pub web: Web,
    pub platform: &'static str,
    pub id: String,
    pub url: String,
    pub title: String,
    pub variants: Vec<Variant>,
    pub images: Vec<Vec<String>>,
    pub engines: Vec<&'static str>,
    pub lookup_failed: bool,
}
impl Post {
    pub fn qualities(&self) -> J {
        J::Arr(
            self.variants
                .iter()
                .enumerate()
                .map(|(i, v)| v.info(i))
                .collect(),
        )
    }
    pub fn info(&self) -> J {
        obj([
            ("platform", self.platform.into()),
            ("post_id", self.id.as_str().into()),
            ("source", self.url.as_str().into()),
            ("title", self.title.as_str().into()),
            ("thumbnail", self.thumbnail.as_str().into()),
            ("duration", n(self.duration)),
            (
                "kind",
                if self.images.is_empty() {
                    "video"
                } else {
                    "album"
                }
                .into(),
            ),
            ("images", (self.images.len() as u64).into()),
            (
                "engines",
                J::Arr(self.engines.iter().map(|v| (*v).into()).collect()),
            ),
            ("qualities", self.qualities()),
            ("hd_lookup_unavailable", self.lookup_failed.into()),
        ])
    }
}
fn valid_id(s: &str) -> bool {
    (8..=22).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
}
fn input_url(s: &str) -> Result<String> {
    for (i, _) in s.match_indices("https://") {
        let url = s[i..]
            .split(|c: char| c.is_whitespace() || "<>\"'，。！？、【】（）".contains(c))
            .next()
            .unwrap_or("")
            .trim_end_matches(|c: char| ".,!?);:]}…".contains(c));
        if Url::parse(url, PAGES).is_ok() {
            return Ok(url.into());
        }
    }
    Err(Error::new(
        422,
        "Hãy dán liên kết HTTPS của một bài đăng Douyin hoặc TikTok.",
    ))
}
fn locate(s: &str) -> Result<Post> {
    let web = Web::new()?;
    let mut raw = input_url(s)?;
    for round in 0..2 {
        let u = Url::parse(&raw, PAGES)?;
        let (path, q) = u.path.split_once('?').unwrap_or((&u.path, ""));
        let parts: Vec<_> = path.trim_matches('/').split('/').collect();
        let tt = net::belongs(&u.host, "tiktok.com");
        let mut id = "";
        let mut kind = "video";
        let mut owner = "";
        if tt
            && parts.len() == 3
            && (parts[0].starts_with('@') || parts[0] == "share")
            && parts[0]
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"@._-".contains(&b))
            && matches!(parts[1], "video" | "photo")
        {
            owner = parts[0];
            kind = parts[1];
            id = parts[2]
        }
        if !tt {
            let p = if parts.first() == Some(&"share") {
                &parts[1..]
            } else {
                &parts[..]
            };
            if p.len() == 2 && matches!(p[0], "note" | "slides" | "video") {
                kind = if p[0] == "video" { "video" } else { "note" };
                id = p[1]
            } else {
                id = q
                    .split('&')
                    .find_map(|pair| pair.strip_prefix("modal_id="))
                    .unwrap_or("")
            }
        }
        if valid_id(id) {
            let url = if tt {
                format!("https://www.tiktok.com/{owner}/{kind}/{id}")
            } else {
                format!("https://www.douyin.com/{kind}/{id}")
            };
            return Ok(Post {
                web,
                platform: if tt { "TikTok" } else { "Douyin" },
                id: id.into(),
                url,
                title: String::new(),
                thumbnail: String::new(),
                duration: 0.,
                progress: Default::default(),
                transfer_lock: Default::default(),
                variants: vec![],
                images: vec![],
                engines: vec![],
                lookup_failed: false,
            });
        }
        if round == 0
            && (matches!(
                u.host.as_str(),
                "vm.tiktok.com" | "vt.tiktok.com" | "v.douyin.com"
            ) || tt && path.starts_with("/t/"))
        {
            raw = web.resolve(&raw)?
        } else {
            break;
        }
    }
    Err(Error::new(422, "Liên kết chưa trỏ đến bài đăng cụ thể."))
}
fn find<'a>(v: &'a J, id: &str) -> Option<&'a J> {
    match v {
        J::Obj(o) => {
            if ["id", "aweme_id"].iter().any(|k| v.get(k).text() == id)
                && ["video", "images", "imagePost", "image_post_info"]
                    .iter()
                    .any(|k| o.contains_key(*k))
            {
                Some(v)
            } else {
                o.values().find_map(|v| find(v, id))
            }
        }
        J::Arr(a) => a.iter().find_map(|v| find(v, id)),
        _ => None,
    }
}
fn scripts(html: &str, id: &str) -> Option<J> {
    let mut tail = html;
    while let Some((_, rest)) = tail.split_once("<script") {
        let (tag, rest) = rest.split_once('>')?;
        let (body, next) = rest.split_once("</script>")?;
        tail = next;
        let raw = if [
            "api-data",
            "__UNIVERSAL_DATA_FOR_REHYDRATION__",
            "SIGI_STATE",
            "RENDER_DATA",
        ]
        .iter()
        .any(|id| tag.contains(&format!("id=\"{id}\"")) || tag.contains(&format!("id='{id}'")))
        {
            body.trim()
        } else if let Some((_, v)) = body.split_once("window._ROUTER_DATA") {
            v.trim_start().strip_prefix('=').unwrap_or("").trim()
        } else {
            continue;
        };
        let decoded;
        if raw.starts_with('%') {
            decoded = net::decode(raw).unwrap_or_default()
        } else {
            decoded = raw.into()
        }
        if let Ok((mut j, _)) = json::prefix(&decoded) {
            if let J::Str(ref s) = j {
                if let Ok(inner) = json::parse(s) {
                    j = inner
                }
            }
            if let Some(item) = find(&j, id) {
                return Some(item.clone());
            }
        }
    }
    None
}
fn links(o: &J) -> Vec<String> {
    let v = if matches!(o, J::Obj(_)) {
        o.first(&["url_list", "urlList", "UrlList", "Url"])
    } else {
        o
    };
    let vals = if let J::Arr(a) = v {
        a.iter().collect()
    } else {
        vec![v]
    };
    let mut seen = HashSet::new();
    vals.into_iter()
        .map(J::text)
        .filter(|s| Url::parse(s, MEDIA).is_ok() && seen.insert(*s))
        .take(8)
        .map(str::to_string)
        .collect()
}
fn positive(v: &J, keys: &[&str]) -> f64 {
    keys.iter()
        .map(|k| v.get(k).num())
        .find(|n| *n > 0. && *n < 1e13)
        .unwrap_or(0.)
}
fn variant(addr: &J, info: &J, base: &J, mark: u8) -> Option<Variant> {
    let urls: Vec<_> = links(addr)
        .into_iter()
        .filter(|s| {
            !s.split('?')
                .next()
                .unwrap_or("")
                .ends_with("/media-video-hvc1/")
        })
        .collect();
    let url = urls.first()?;
    let dimension = |a, b| {
        let n = positive(addr, &[a, b]);
        if n > 0. {
            n as u64
        } else {
            positive(base, &[b]) as u64
        }
    };
    let tag = addr.first(&["url_key", "UrlKey"]).text();
    let bits = positive(info, &["Bitrate", "bit_rate", "bitrate"]);
    let bitrate = if bits > 0. {
        bits
    } else {
        tag.rsplit('_')
            .next()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.)
    } / 1000.;
    let mut codec = info
        .first(&["CodecType", "codec_type", "codecType"])
        .text()
        .to_string();
    if codec.is_empty() {
        codec = if tag.contains("_bytevc1_") || tag.contains("_h265_") {
            "hevc"
        } else if tag.contains("_h264_") {
            "h264"
        } else {
            ""
        }
        .into()
    }
    Some(Variant {
        mark: if url.contains("/playwm/") { 0 } else { mark },
        urls,
        width: dimension("Width", "width"),
        height: dimension("Height", "height"),
        bitrate,
        fps: positive(info, &["FPS", "fps"]),
        size: positive(addr, &["DataSize", "data_size"]) as u64,
        codec,
        ..Default::default()
    })
}
fn parse_item(p: &mut Post, item: &J) -> Result<()> {
    p.title = item.get("desc").text().chars().take(600).collect();
    let mut imgs = item
        .first(&["imagePost", "image_post_info"])
        .get("images")
        .arr();
    if imgs.is_empty() {
        imgs = item.get("images").arr()
    }
    if imgs.len() > 100 {
        return Err(Error::new(413, "Album vượt 100 ảnh."));
    }
    if !imgs.is_empty() {
        let mut all = vec![];
        for im in imgs {
            let v = im.first(&["imageURL", "display_image"]);
            let mut urls = links(if v == &J::Null { im } else { v });
            // Prefer published Photos-compatible versions over decoding a WebP mirror.
            urls.sort_by_key(|u| {
                let path = u.split('?').next().unwrap_or("");
                ![".png", ".jpg", ".jpeg"]
                    .iter()
                    .any(|ext| path.ends_with(ext))
            });
            if urls.is_empty() {
                return Err(Error::new(422, "Nguồn không trả đủ ảnh."));
            }
            all.push(urls)
        }
        p.images = all;
        return Ok(());
    }
    let v = item.get("video");
    for f in v.first(&["bitrateInfo", "bit_rate"]).arr() {
        if let Some(x) = variant(f.first(&["PlayAddr", "play_addr"]), f, f, 2) {
            p.variants.push(x)
        }
    }
    for (k, m) in [
        ("playAddr", 2),
        ("play_addr", 2),
        ("play_addr_265", 2),
        ("play_addr_h264", 2),
        ("downloadAddr", 0),
        (
            "download_addr",
            if v.get("has_watermark") == &J::Bool(true) {
                0
            } else {
                1
            },
        ),
    ] {
        if let Some(x) = variant(v.get(k), v, v, m) {
            p.variants.push(x)
        }
    }
    let vid = v.get("play_addr").get("uri").text();
    if p.platform == "Douyin"
        && vid.starts_with('v')
        && (13..=81).contains(&vid.len())
        && vid.bytes().all(|b| b.is_ascii_alphanumeric())
    {
        for edge in [2160, 1440, 1080] {
            p.variants.push(Variant {
                urls: vec![format!(
                    "https://www.iesdouyin.com/aweme/v1/play/?video_id={vid}&ratio={edge}p&line=0"
                )],
                mark: 1,
                source: format!("Douyin · yêu cầu {edge}p"),
                request: edge,
                ..Default::default()
            })
        }
    }
    Ok(())
}
pub fn analyze(text: &str, hd: bool) -> Result<Arc<Post>> {
    let mut p = locate(text)?;
    let dy = p.platform == "Douyin";
    let page = if dy {
        p.url.replace("www.douyin.com/", "www.iesdouyin.com/share/") + "/"
    } else {
        p.url.clone()
    };
    let mut item = p
        .web
        .text(&page, PAGES, "", 10 << 20)
        .ok()
        .and_then(|b| scripts(&b, &p.id));
    if item.is_none() && dy {
        let api=format!("https://www.iesdouyin.com/web/api/v2/aweme/slidesinfo/?aweme_ids=%5B{}%5D&request_source=1",p.id);
        item = p
            .web
            .text(&api, PAGES, &page, 10 << 20)
            .ok()
            .and_then(|s| json::parse(&s).ok())
            .and_then(|j| find(&j, &p.id).cloned());
        if item.is_some() {
            p.engines.push("douyin-api")
        }
    }
    if item.is_none() && !dy {
        let api = format!("https://www.tiktok.com/share/video/{}", p.id);
        item = p
            .web
            .text(&api, PAGES, "", 10 << 20)
            .ok()
            .and_then(|b| scripts(&b, &p.id))
    }
    if let Some(i) = item {
        parse_item(&mut p, &i)?;
        if p.engines.is_empty() {
            p.engines.push("share-page")
        }
    }
    if !dy && hd && p.images.is_empty() && !p.url.contains("/photo/") {
        let api = format!(
            "https://www.tikwm.com/api/?url={}&hd=1",
            net::escape(&p.url)
        );
        let data = Web::new()?
            .text(&api, &["www.tikwm.com"], "", 1 << 20)
            .ok()
            .and_then(|s| json::parse(&s).ok());
        let mut added = false;
        if let Some(j) = data {
            let d = j.get("data");
            if j.get("code") == &J::Num(0.) && d.get("id").text() == p.id {
                let urls: Vec<_> = links(d.get("hdplay"))
                    .into_iter()
                    .filter(|u| {
                        Url::parse(
                            u,
                            &[
                                "tiktok.com",
                                "tiktokcdn.com",
                                "tiktokcdn-us.com",
                                "tiktokcdn-eu.com",
                                "tiktokv.com",
                            ],
                        )
                        .is_ok()
                    })
                    .collect();
                if !urls.is_empty() {
                    p.variants.push(Variant {
                        urls,
                        size: d.get("hd_size").num() as u64,
                        request: 1080,
                        mark: 1,
                        source: "TikWM · HD".into(),
                        ..Default::default()
                    });
                    p.engines.push("tikwm");
                    added = true
                }
            }
        }
        p.lookup_failed = !added
    }
    if p.images.is_empty()
        && (p.variants.is_empty() || p.url.contains("/photo/") || p.url.contains("/note/"))
    {
        return Err(Error::new(422, "Không tìm thấy media đầy đủ của bài đăng."));
    }
    p.variants.sort_by_key(|v| std::cmp::Reverse(v.rank()));
    let mut seen = HashSet::new();
    p.variants.retain(|v| seen.insert(v.urls[0].clone()));
    p.variants.truncate(60);
    Ok(Arc::new(p))
}
