use crate::{
    extract::{Post, Variant},
    json::{self, J},
    net::{self, Url, Web},
    Error, Result,
};
use std::{collections::HashSet, sync::Arc};
pub const PAGES: &[&str] = &["facebook.com", "fb.watch"];
pub const CDN: &[&str] = &["fbcdn.net", "fbsbx.com", "facebook.com"];
const PAGE_LIMIT: u64 = 16 << 20;

fn digits(s: &str) -> bool {
    (5..=23).contains(&s.len()) && s.bytes().all(|n| n.is_ascii_digit())
}
fn video_id(url: &str) -> Option<String> {
    let url = Url::parse(url, PAGES).ok()?;
    if net::belongs(&url.host, "fb.watch") {
        return None;
    }
    let (path, query) = url.path.split_once('?').unwrap_or((&url.path, ""));
    let parts: Vec<_> = path.trim_matches('/').split('/').collect();
    let id = match parts.as_slice() {
        ["reel", id] | ["reels", id] => *id,
        [_, "videos", rest @ ..] => *rest.last()?,
        ["watch"] | ["video.php"] | ["video", "video.php"] => {
            query.split('&').find_map(|q| q.strip_prefix("v="))?
        }
        _ => return None,
    };
    digits(id).then(|| id.to_owned())
}
fn is_short(u: &Url) -> bool {
    let path = u.path.split('?').next().unwrap_or("").trim_matches('/');
    let parts: Vec<_> = path.split('/').collect();
    let token = if net::belongs(&u.host, "fb.watch") && parts.len() == 1 {
        parts[0]
    } else if matches!(parts.as_slice(), ["share", "r" | "v", _]) {
        parts[2]
    } else {
        return false;
    };
    (2..=100).contains(&token.len())
        && token
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}
fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut tail = s;
    while let Some((before, after)) = tail.split_once('&') {
        out.push_str(before);
        let entity = after.find(';').filter(|n| *n <= 12);
        let ch = entity.and_then(|n| match &after[..n] {
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" | "#039" => Some('\''),
            "lt" => Some('<'),
            "gt" => Some('>'),
            v if v.starts_with("#x") => u32::from_str_radix(&v[2..], 16)
                .ok()
                .and_then(char::from_u32),
            v if v.starts_with('#') => v[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        });
        if let Some(ch) = ch {
            out.push(ch);
            tail = &after[entity.unwrap() + 1..]
        } else {
            out.push('&');
            tail = after
        }
    }
    out.push_str(tail);
    out
}
fn attr(tag: &str, name: &str) -> Option<String> {
    let mut pos = tag.find(char::is_whitespace)?;
    let b = tag.as_bytes();
    while pos < b.len() {
        while pos < b.len() && b[pos].is_ascii_whitespace() {
            pos += 1
        }
        let start = pos;
        while pos < b.len() && (b[pos].is_ascii_alphanumeric() || b"-_:".contains(&b[pos])) {
            pos += 1
        }
        if start == pos {
            break;
        }
        let key = &tag[start..pos];
        while pos < b.len() && b[pos].is_ascii_whitespace() {
            pos += 1
        }
        if b.get(pos) != Some(&b'=') {
            continue;
        }
        pos += 1;
        while pos < b.len() && b[pos].is_ascii_whitespace() {
            pos += 1
        }
        let quote = *b.get(pos)?;
        if !matches!(quote, b'"' | b'\'') {
            return None;
        }
        pos += 1;
        let end = pos + b[pos..].iter().position(|c| *c == quote)?;
        if key.eq_ignore_ascii_case(name) {
            return Some(unescape(&tag[pos..end]));
        }
        pos = end + 1;
    }
    None
}
fn og(html: &str, key: &str) -> Option<String> {
    html.split("<meta ")
        .skip(1)
        .filter_map(|s| s.split_once('>').map(|(s, _)| format!("meta {s}")))
        .find_map(|t| {
            (attr(&t, "property").as_deref() == Some(key))
                .then(|| attr(&t, "content"))
                .flatten()
        })
}
fn cdn(s: &str) -> bool {
    Url::parse(s, CDN).is_ok()
}
fn number_id(j: &J, id: &str) -> bool {
    match j {
        J::Str(s) => s == id,
        J::Num(n) if *n <= 9007199254740991. => format!("{n:.0}") == id,
        _ => false,
    }
}
fn ratio(s: &str) -> f64 {
    let (a, b) = s.split_once('/').unwrap_or((s, "1"));
    let n = a.parse::<f64>().unwrap_or(0.) / b.parse::<f64>().unwrap_or(1.);
    if n.is_finite() && n > 0. {
        n
    } else {
        0.
    }
}
#[derive(Default)]
struct Sources {
    video: Vec<Variant>,
    audio: Vec<(u64, String)>,
    manifest_urls: Vec<String>,
    thumb: String,
    duration: f64,
    title: String,
}
fn mpd(xml: &str, set: &mut Sources) {
    if xml.len() > 4 << 20
        || xml.contains("<ContentProtection")
        || xml.contains("<!DOCTYPE")
        || xml.contains("<SegmentTemplate")
        || xml.contains("<SegmentList")
    {
        return;
    }
    for adapt in xml.split("<AdaptationSet").skip(1) {
        let Some((head, body)) = adapt.split_once('>') else {
            continue;
        };
        let head = format!("AdaptationSet{head}");
        let kind = attr(&head, "contentType").unwrap_or_default();
        for rep in body
            .split("</AdaptationSet>")
            .next()
            .unwrap_or("")
            .split("<Representation")
            .skip(1)
        {
            let Some((attrs, data)) = rep.split_once('>') else {
                continue;
            };
            let attrs = format!("Representation{attrs}");
            let read = |k| {
                attr(&attrs, k)
                    .or_else(|| attr(&head, k))
                    .unwrap_or_default()
            };
            let Some((_, base)) = data.split_once("<BaseURL>") else {
                continue;
            };
            let Some((base, _)) = base.split_once("</BaseURL>") else {
                continue;
            };
            let url = unescape(base.trim());
            if !cdn(&url) {
                continue;
            }
            let rate = read("bandwidth").parse::<u64>().unwrap_or(0);
            let mime = read("mimeType");
            let codec = read("codecs");
            if kind == "audio" || mime.starts_with("audio/") {
                if codec.starts_with("mp4a") {
                    set.audio.push((rate, url))
                }
            } else if kind == "video" || mime.starts_with("video/") {
                set.video.push(Variant {
                    urls: vec![url],
                    width: read("width").parse().unwrap_or(0),
                    height: read("height").parse().unwrap_or(0),
                    fps: ratio(&read("frameRate")),
                    bitrate: rate as f64 / 1000.,
                    codec,
                    source: "Facebook DASH".into(),
                    mark: 1,
                    split: true,
                    ..Default::default()
                })
            }
        }
    }
}
fn formats(o: &J, s: &mut Sources, depth: u8) {
    if depth > 12 {
        return;
    }
    match o {
        J::Obj(map) => {
            for (k, v) in map {
                let value = v.text();
                match k.as_str() {
                    "dash_manifest_url" | "manifest_url" | "playable_url_dash" if cdn(value) => {
                        if !s.manifest_urls.iter().any(|url| url == value)
                            && s.manifest_urls.len() < 4
                        {
                            s.manifest_urls.push(value.into())
                        }
                    }
                    "browser_native_hd_url"
                    | "playable_url_quality_hd"
                    | "hd_src"
                    | "browser_native_sd_url"
                    | "playable_url"
                    | "sd_src"
                    | "progressive_url"
                        if cdn(value) =>
                    {
                        let hd =
                            k.contains("hd") || o.get("quality").text().eq_ignore_ascii_case("HD");
                        s.video.push(Variant {
                            urls: vec![value.into()],
                            width: o.get("width").num() as u64,
                            height: o.get("height").num() as u64,
                            source: if hd { "Facebook HD" } else { "Facebook SD" }.into(),
                            mark: 1,
                            ..Default::default()
                        })
                    }
                    "dash_manifest" | "dash_manifest_xml_string" | "manifest_xml" | "playlist"
                        if !value.is_empty() =>
                    {
                        if value.starts_with('%') {
                            if let Some(x) = net::decode(value) {
                                mpd(&x, s)
                            }
                        } else {
                            mpd(value, s)
                        }
                    }
                    "videoDeliveryLegacyFields"
                    | "videoDeliveryResponseFragment"
                    | "videoDeliveryResponseResult"
                    | "dash_manifests"
                    | "dash_manifest_urls"
                    | "progressive_urls"
                    | "progressive"
                    | "result"
                    | "dash"
                    | "video_delivery_response_result" => formats(v, s, depth + 1),
                    _ => (),
                }
            }
        }
        J::Arr(a) => {
            for v in a {
                formats(v, s, depth + 1)
            }
        }
        _ => (),
    }
}
fn walk(o: &J, id: &str, s: &mut Sources) {
    match o {
        J::Obj(m) => {
            if ["id", "video_id", "videoID"]
                .iter()
                .any(|k| number_id(o.get(k), id))
            {
                formats(o, s, 0);
                let dur = o.get("playable_duration_in_ms").num() / 1000.;
                if dur > 0. {
                    s.duration = dur
                }
                let t = o.get("preferred_thumbnail").get("image").get("uri").text();
                if cdn(t) {
                    s.thumb = t.into()
                }
                let title = o.get("title");
                let title = if title.text().is_empty() {
                    title.get("text").text()
                } else {
                    title.text()
                };
                if !title.is_empty() {
                    s.title = title.chars().take(600).collect()
                }
                // Embed prefetch lists byte ranges separately; each URL identifies the complete MP4.
                if number_id(o.get("videoID"), id) {
                    for a in o.get("audio").arr() {
                        let u = a.get("url").text();
                        if cdn(u) && a.get("mime_codec").text().contains("mp4a") {
                            s.audio.push((0, u.into()));
                            break;
                        }
                    }
                    for v in o.get("video").arr() {
                        let u = v.get("url").text();
                        if cdn(u) && v.get("segment_type").text() == "init" {
                            s.video.push(Variant {
                                urls: vec![u.into()],
                                source: "Facebook player DASH".into(),
                                mark: 1,
                                split: true,
                                ..Default::default()
                            })
                        }
                    }
                }
            }
            for v in m.values() {
                walk(v, id, s)
            }
        }
        J::Arr(a) => {
            for v in a {
                walk(v, id, s)
            }
        }
        _ => (),
    }
}
fn parse_page(html: &str, id: &str, embed: bool) -> Sources {
    let mut s = Sources::default();
    let mut rest = html;
    while let Some((_, script)) = rest.split_once("<script") {
        let Some((tag, body)) = script.split_once('>') else {
            break;
        };
        let Some((code, next)) = body.split_once("</script>") else {
            break;
        };
        rest = next;
        if !code.contains(id) {
            continue;
        }
        if embed {
            for part in code.split(".handle(").skip(1) {
                if let Ok((j, _)) = json::prefix(part) {
                    walk(&j, id, &mut s)
                }
            }
        } else if tag.contains("application/json") {
            if let Ok(j) = json::parse(code.trim()) {
                walk(&j, id, &mut s)
            }
        }
    }
    if let Some(t) = og(html, "og:title") {
        s.title = t.chars().take(600).collect()
    }
    if let Some(t) = og(html, "og:image").filter(|u| cdn(u)) {
        s.thumb = t
    }
    s
}
fn attach_audio(s: &mut Sources) {
    let audio = s
        .audio
        .iter()
        .max_by_key(|(rate, _)| *rate)
        .map(|(_, u)| u.clone())
        .unwrap_or_default();
    for v in &mut s.video {
        v.audio = audio.clone()
    }
    s.video.retain(|v| !v.split || !v.audio.is_empty());
}
pub fn analyze(input: &str) -> Result<Arc<Post>> {
    let web = Web::facebook()?;
    let u = Url::parse(input, PAGES)?;
    let id = if let Some(id) = video_id(input) {
        id
    } else if is_short(&u) {
        let final_url = web.resolve_on(input, PAGES, |u| video_id(u).is_some())?;
        if let Some(id) = video_id(&final_url) {
            id
        } else {
            let page = web.text(&final_url, PAGES, "", PAGE_LIMIT)?;
            og(&page,"og:url").and_then(|v|video_id(&v)).ok_or_else(||Error::new(422,"Liên kết chia sẻ Facebook đã hết hạn, không công khai hoặc chưa trỏ đến video."))?
        }
    } else {
        return Err(Error::new(
            422,
            "Hãy dùng liên kết Facebook Reel, video, Watch hoặc liên kết chia sẻ video.",
        ));
    };
    let url = format!("https://www.facebook.com/watch/?v={id}");
    let page = web.text(&url, PAGES, "", PAGE_LIMIT);
    let mut s = page
        .as_ref()
        .map(|p| parse_page(p, &id, false))
        .unwrap_or_default();
    let mut engines = vec![];
    if !s.video.iter().any(|v| v.split) {
        for manifest in std::mem::take(&mut s.manifest_urls) {
            if let Ok(xml) = web.text(&manifest, CDN, &url, 4 << 20) {
                mpd(&xml, &mut s);
            }
        }
    }
    attach_audio(&mut s);
    if !s.video.is_empty() {
        engines.push("facebook-watch")
    }
    if !s.video.iter().any(|v| v.split) || !s.video.iter().any(|v| !v.split) {
        let player = format!(
            "https://www.facebook.com/plugins/video.php?href={}&show_text=false",
            net::escape(&url)
        );
        let other = web.text(&player, PAGES, "", PAGE_LIMIT);
        if page.is_err() && other.is_err() {
            return Err(other.unwrap_err());
        }
        if let Ok(html) = other {
            let mut e = parse_page(&html, &id, true);
            attach_audio(&mut e);
            if !e.video.is_empty() {
                engines.push("facebook-embed");
                s.video.extend(e.video)
            }
            if s.title.is_empty() {
                s.title = e.title
            }
            if s.thumb.is_empty() {
                s.thumb = e.thumb
            }
        }
    }
    if s.video.is_empty() {
        return Err(Error::new(422,"Facebook không cung cấp video công khai này. Bài có thể đã bị xóa, giới hạn người xem hoặc yêu cầu đăng nhập."));
    }
    let mut seen = HashSet::new();
    s.video
        .retain(|v| seen.insert((v.urls[0].clone(), v.split)));
    s.video.sort_by_key(|v| {
        std::cmp::Reverse((
            v.width.saturating_mul(v.height),
            v.split,
            v.source.contains("HD"),
            v.bitrate as u64,
        ))
    });
    s.video.truncate(60);
    Ok(Arc::new(Post {
        web,
        platform: "Facebook",
        id,
        url,
        title: s.title,
        thumbnail: s.thumb,
        duration: s.duration,
        variants: s.video,
        images: vec![],
        engines,
        lookup_failed: false,
        progress: Default::default(),
        transfer_lock: Default::default(),
    }))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "uses the public Facebook embedded player and a real source video"]
    fn independent_embed_download() {
        let id = "1360528162824313";
        let url = format!("https://www.facebook.com/watch/?v={id}");
        let web = Web::facebook().unwrap();
        let page = web
            .text(
                &format!(
                    "https://www.facebook.com/plugins/video.php?href={}&show_text=false",
                    net::escape(&url)
                ),
                PAGES,
                "",
                PAGE_LIMIT,
            )
            .unwrap();
        let mut s = parse_page(&page, id, true);
        attach_audio(&mut s);
        assert!(!s.video.is_empty());
        let p = Post {
            web,
            platform: "Facebook",
            id: id.into(),
            url,
            title: s.title,
            thumbnail: s.thumb,
            duration: s.duration,
            variants: s.video,
            images: vec![],
            engines: vec!["facebook-embed"],
            lookup_failed: false,
            progress: Default::default(),
            transfer_lock: Default::default(),
        };
        let dir = crate::Dir::new(&std::env::temp_dir()).unwrap();
        let out = crate::media::prepare(&p, "best", None, &dir.0).unwrap();
        assert!(out.info.get("height").num() >= 360.);
        assert_eq!(out.info.get("audio").text(), "aac");
        eprintln!(
            "Facebook player alone: {}x{}, {}, {} bytes",
            out.info.get("width").num(),
            out.info.get("height").num(),
            out.info.get("audio").text(),
            out.path.metadata().unwrap().len()
        );
    }
    #[test]
    fn ids() {
        assert_eq!(
            video_id("https://www.facebook.com/NASA/videos/title/123456789/").as_deref(),
            Some("123456789")
        );
        assert!(video_id("https://facebook.com/profile.php?id=123456789").is_none())
    }
}
