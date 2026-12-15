use super::{
    archive::Archive,
    extract::{Post, Variant},
    json::{obj, J},
    net::MEDIA,
    windows_media as mf, Error, Result,
};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
const MAX: u64 = 256 << 20;
#[derive(Default)]
pub struct Progress(std::sync::Mutex<Option<(Instant, u64, Option<u64>, String)>>);
impl Progress {
    pub fn reset(&self) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
    pub fn snapshot(&self) -> J {
        let lock = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((t, n, size, stage)) = lock.as_ref() {
            obj([
                ("stage", stage.as_str().into()),
                ("bytes", (*n).into()),
                ("total", size.map(J::from).unwrap_or(J::Null)),
                (
                    "bytes_per_second",
                    (*n as f64 / t.elapsed().as_secs_f64().max(0.001)).into(),
                ),
            ])
        } else {
            J::Null
        }
    }
}
fn fb_transfer(p: &Post, url: &str, path: &Path, limit: u64, stage: &str) -> Result<u64> {
    let mut out = File::create(path)?;
    let start = Instant::now();
    p.web.read_progress(
        url,
        crate::facebook::CDN,
        &p.url,
        limit,
        &mut out,
        |n, len| {
            *p.progress.0.lock().unwrap_or_else(|e| e.into_inner()) =
                Some((start, n, len, stage.into()))
        },
    )
}
pub struct Product {
    pub path: PathBuf,
    pub mime: &'static str,
    pub info: J,
}
impl Product {
    pub fn name(&self) -> &str {
        self.path.file_name().unwrap().to_str().unwrap()
    }
}
fn fetch(p: &Post, urls: &[String], path: &Path, limit: u64) -> Result<u64> {
    let mut last = Error::new(502, "Nguồn media chưa truy cập được.");
    for u in urls {
        let mut f = File::create(path)?;
        match p.web.read(u, MEDIA, &p.url, limit, &mut f) {
            Ok(n) => return Ok(n),
            Err(e) => last = e,
        }
    }
    Err(last)
}
fn image(p: &Post, i: usize, dir: &Path, limit: u64) -> Result<Product> {
    let urls = p
        .images
        .get(i)
        .ok_or_else(|| Error::new(422, "Số thứ tự ảnh không hợp lệ."))?;
    let src = dir.join("input.image");
    let name = format!("{}-{}-{:03}", p.platform, p.id, i + 1);
    let png = dir.join(format!("{name}.png"));
    let mut decoded = Err(Error::new(502, "Windows không đọc được ảnh này."));
    for url in urls {
        decoded = fetch(p, std::slice::from_ref(url), &src, limit.min(24 << 20))
            .and_then(|_| mf::image(&src, &png));
        if decoded.is_ok() {
            break;
        }
        if png.exists() {
            fs::remove_file(&png)?;
        }
    }
    let (w, h, ext) = decoded?;
    let path = if ext == "converted" {
        fs::remove_file(src)?;
        png
    } else {
        let dest = dir.join(format!("{name}.{ext}"));
        fs::rename(src, &dest)?;
        dest
    };
    if path.metadata()?.len() > limit {
        return Err(Error::new(413, "Ảnh vượt giới hạn."));
    }
    Ok(Product {
        path,
        mime: if ext == "jpg" {
            "image/jpeg"
        } else {
            "image/png"
        },
        info: obj([
            ("width", (w as u64).into()),
            ("height", (h as u64).into()),
            ("index", (i as u64).into()),
            (
                "method",
                if ext == "converted" { "png" } else { "copy" }.into(),
            ),
        ]),
    })
}
fn album(p: &Post, dir: &Path) -> Result<Product> {
    let path = dir.join(format!("{}-{}.zip", p.platform, p.id));
    let mut zip = Archive::new(&path)?;
    let start = Instant::now();
    let mut total = 0;
    for i in 0..p.images.len() {
        if start.elapsed() > Duration::from_secs(240) {
            return Err(Error::new(504, "Tạo album quá thời hạn."));
        }
        let img = image(p, i, dir, MAX - total)?;
        total += img.path.metadata()?.len();
        zip.add(&img.path, img.name())?;
        fs::remove_file(img.path)?
    }
    zip.finish()?;
    Ok(Product {
        path,
        mime: "application/zip",
        info: obj([
            ("images", (p.images.len() as u64).into()),
            ("media_bytes", total.into()),
        ]),
    })
}
fn make_video(
    p: &Post,
    v: &Variant,
    i: usize,
    dir: &Path,
    min: u32,
    highest: &mut (u32, u32),
) -> Result<Option<Product>> {
    let src = dir.join("input.media");
    let mut merged = false;
    if p.platform == "Facebook" {
        let size = fb_transfer(p, &v.urls[0], &src, MAX, "video")?;
        let mut signature = [0; 8];
        File::open(&src)?.read_exact(&mut signature)?;
        if &signature[4..8] != b"ftyp" {
            return Err(Error::new(
                502,
                "Facebook chưa trả về file video MP4 hợp lệ.",
            ));
        }
        let info = mf::probe(&src)?;
        if info.audio.is_empty() && !v.audio.is_empty() {
            let audio = dir.join("audio.m4a");
            fb_transfer(p, &v.audio, &audio, MAX - size, "audio")?;
            File::open(&audio)?.read_exact(&mut signature)?;
            if &signature[4..8] != b"ftyp" {
                return Err(Error::new(
                    502,
                    "Facebook chưa trả về file âm thanh MP4 hợp lệ.",
                ));
            }
            *p.progress.0.lock().unwrap_or_else(|e| e.into_inner()) =
                Some((Instant::now(), 0, None, "mux".into()));
            let dst = dir.join("joined.mp4");
            if crate::fmp4::merge(&src, &audio, &dst).is_err() {
                if dst.exists() {
                    fs::remove_file(&dst)?
                }
                mf::join_tracks(&src, &audio, &dst)?;
            }
            let joined = mf::probe(&dst)?;
            if joined.audio.is_empty()
                || joined.w != info.w
                || joined.h != info.h
                || (joined.duration - info.duration).abs() > 1.0
            {
                return Err(Error::new(
                    502,
                    "Không ghép được đầy đủ hình và âm thanh Facebook.",
                ));
            }
            fs::remove_file(&src)?;
            fs::rename(dst, &src)?;
            fs::remove_file(audio)?;
            merged = true;
        } else if v.split && info.audio.is_empty() {
            return Err(Error::new(502, "Nguồn DASH thiếu âm thanh."));
        }
    } else {
        fetch(p, &v.urls, &src, MAX)?;
    }
    // Only hand local MP4/MOV or Matroska/WebM containers to the Windows handler.
    let mut magic = [0; 12];
    File::open(&src)?.read_exact(&mut magic)?;
    let iso = &magic[4..8] == b"ftyp";
    if !iso && !magic.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) {
        return Err(Error::new(
            502,
            "Nguồn trả về container video không được hỗ trợ.",
        ));
    }
    let mut info = mf::probe(&src)?;
    let edge = info.w.min(info.h);
    if edge > highest.0.min(highest.1) {
        *highest = (info.w, info.h)
    }
    if edge < min {
        return Ok(None);
    }
    let mp4 = iso && &magic[8..12] != b"qt  ";
    let dst = dir.join(format!("candidate-{i}.mp4"));
    let cv = info.compatible_video;
    let ca = matches!(info.audio.as_str(), "" | "aac" | "mp3");
    let tag_ok = info.codec != "hevc" || mp4 && crate::mp4::video_entry(&src)? == Some(*b"hvc1");
    let method = if mp4 && (cv && ca && tag_ok || p.platform == "Facebook") {
        fs::rename(&src, &dst)?;
        if merged {
            "remux"
        } else {
            "copy"
        }
    } else {
        let before = info.duration;
        mf::convert(&src, &dst, cv, ca, !info.audio.is_empty())?;
        info = mf::probe(&dst)?;
        if info.duration + 0.5 < before || info.w.min(info.h) < min {
            return Err(Error::new(
                502,
                "File sau xử lý không đủ chất lượng hoặc thời lượng.",
            ));
        }
        if cv && ca {
            "remux"
        } else {
            "transcode"
        }
    };
    let size = dst.metadata()?.len();
    if size > MAX {
        return Err(Error::new(413, "Video vượt giới hạn."));
    }
    Ok(Some(Product {
        path: dst,
        mime: "video/mp4",
        info: obj([
            ("width", (info.w as u64).into()),
            ("height", (info.h as u64).into()),
            ("codec", info.codec.into()),
            (
                "audio",
                if info.audio.is_empty() {
                    J::Null
                } else {
                    info.audio.into()
                },
            ),
            ("fps", info.fps.into()),
            ("bitrate_kbps", (size as f64 * 0.008 / info.duration).into()),
            ("duration", info.duration.into()),
            ("quality_id", i.to_string().into()),
            ("method", method.into()),
            ("watermark", v.watermark().into()),
        ]),
    }))
}
pub fn prepare(p: &Post, choice: &str, index: Option<usize>, dir: &Path) -> Result<Product> {
    let _com = mf::Apartment::new()?;
    if !p.images.is_empty() {
        return if let Some(i) = index {
            image(p, i, dir, MAX)
        } else {
            album(p, dir)
        };
    }
    if index.is_some() {
        return Err(Error::new(422, "Bài đăng là video."));
    }
    let strict = choice == "1080plus";
    let compare_fb = p.platform == "Facebook" && choice == "best";
    let mut indices = (0..p.variants.len()).collect::<Vec<_>>();
    if strict {
        indices.sort_by_key(|i| {
            let v = &p.variants[*i];
            std::cmp::Reverse((
                if v.request > 0 {
                    v.request
                } else {
                    v.width.min(v.height)
                },
                v.rank(),
            ))
        })
    } else if choice != "best" {
        let i = choice
            .parse::<usize>()
            .ok()
            .filter(|i| *i < p.variants.len())
            .ok_or_else(|| Error::new(422, "Chất lượng không tồn tại."))?;
        indices = vec![i]
    }
    let mut best: Option<Product> = None;
    let mut best_rank = (0, 0, 0, 0, 0);
    let mut highest = (0, 0);
    let start = Instant::now();
    let mut last = Error::new(502, "Không còn nguồn video truy cập được.");
    let mut seen = HashSet::new();
    for i in indices {
        if (strict || compare_fb) && start.elapsed() > Duration::from_secs(180) {
            break;
        }
        let v = &p.variants[i];
        // Known lower-resolution DASH encodes cannot win. Measure progressive/unknown
        // alternatives too, since Facebook's "HD" label has no guaranteed dimensions.
        if compare_fb
            && best.is_some()
            && v.width > 0
            && v.height > 0
            && v.width.min(v.height) < best_rank.0
        {
            continue;
        }
        let mut resolved = v.clone();
        if v.request > 0 && p.platform == "Douyin" {
            // The origin commonly redirects all requested resolutions to exactly the same CDN URL.
            // Check and follow each redirect through the media allowlist even when resolving a mirror.
            if let Ok(url) = p.web.resolve_media(&v.urls[0], &p.url) {
                resolved.urls = vec![url]
            }
        }
        if !seen.insert(resolved.urls[0].clone()) {
            continue;
        }
        match make_video(
            p,
            &resolved,
            i,
            dir,
            if strict { 1080 } else { 0 },
            &mut highest,
        ) {
            Ok(Some(prod)) => {
                let j = &prod.info;
                let w = j.get("width").num() as u64;
                let h = j.get("height").num() as u64;
                let rank = (
                    w.min(h),
                    w * h,
                    v.mark,
                    j.get("bitrate_kbps").num() as u64,
                    j.get("fps").num() as u64,
                );
                if best.is_none() || rank > best_rank {
                    if let Some(prev) = best.take() {
                        fs::remove_file(prev.path)?
                    }
                    best_rank = rank;
                    best = Some(prod)
                } else {
                    fs::remove_file(prod.path)?
                }
                if !strict && !compare_fb {
                    break;
                }
            }
            Ok(None) => (),
            Err(e) => {
                let _ = fs::remove_file(dir.join(format!("candidate-{i}.mp4")));
                last = e;
            }
        }
    }
    let _ = fs::remove_file(dir.join("input.media"));
    if let Some(mut prod) = best {
        let final_path = dir.join(format!("{}-{}.mp4", p.platform, p.id));
        fs::rename(prod.path, &final_path)?;
        prod.path = final_path;
        return Ok(prod);
    }
    if strict && highest.0 > 0 && highest.0.min(highest.1) < 1080 {
        return Err(Error::new(
            422,
            format!(
                "Chưa tìm được bản đạt 1080p. Cao nhất đo được: {} × {}.",
                highest.0, highest.1
            ),
        ));
    }
    Err(last)
}
pub fn shortcut(p: &Post, choice: &str, dir: &Path) -> Result<Product> {
    let mut prod = prepare(p, choice, None, dir)?;
    let (label, size) = if prod.mime == "application/zip" {
        (
            format!("{}-photos", p.images.len()),
            prod.info.get("media_bytes").num() as u64,
        )
    } else {
        (
            format!(
                "{}x{}",
                prod.info.get("width").num(),
                prod.info.get("height").num()
            ),
            prod.path.metadata()?.len(),
        )
    };
    let dest = dir.join(format!(
        "{}-{}_{label}_{:.2}MiB.zip",
        p.platform,
        p.id,
        size as f64 / 1048576.
    ));
    if prod.mime == "application/zip" {
        fs::rename(&prod.path, &dest)?
    } else {
        let mut z = Archive::new(&dest)?;
        z.add(&prod.path, prod.name())?;
        z.finish()?;
        fs::remove_file(&prod.path)?
    }
    prod.path = dest;
    prod.mime = "application/zip";
    Ok(prod)
}
