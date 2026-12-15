use crate::{Error, Result};
use std::{
    cmp::Ordering,
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
};

fn bad() -> Error {
    Error::new(
        502,
        "Facebook trả cấu trúc DASH chưa hỗ trợ ghép nguyên bản.",
    )
}
fn num(b: &[u8], p: usize) -> Result<u32> {
    Ok(u32::from_be_bytes(
        b.get(p..p + 4).ok_or_else(bad)?.try_into().unwrap(),
    ))
}
fn put(b: &mut [u8], p: usize, n: u32) -> Result<()> {
    b.get_mut(p..p + 4)
        .ok_or_else(bad)?
        .copy_from_slice(&n.to_be_bytes());
    Ok(())
}
fn children(b: &[u8]) -> Result<Vec<(usize, usize, [u8; 4])>> {
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        let n = num(b, i)? as usize;
        if n < 8 || n > b.len() - i || out.len() > 8192 {
            return Err(bad());
        }
        out.push((i, n, b[i + 4..i + 8].try_into().unwrap()));
        i += n
    }
    Ok(out)
}
fn child(b: &[u8], tag: &[u8; 4]) -> Result<(usize, usize)> {
    children(b)?
        .into_iter()
        .find(|(_, _, k)| k == tag)
        .map(|(p, n, _)| (p, n))
        .ok_or_else(bad)
}
fn body<'a>(b: &'a [u8], k: &[u8; 4]) -> Result<&'a [u8]> {
    let (p, n) = child(b, k)?;
    Ok(&b[p + 8..p + n])
}
fn atom(k: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + 8);
    out.extend(((data.len() + 8) as u32).to_be_bytes());
    out.extend(k);
    out.extend(data);
    out
}
fn time_offset(b: &[u8]) -> Result<usize> {
    match b.first() {
        Some(0) => Ok(12),
        Some(1) => Ok(20),
        _ => Err(bad()),
    }
}
struct Fragment {
    ticks: u64,
    moof: Vec<u8>,
    offset: u64,
    len: u64,
}
struct Track {
    file: File,
    ftyp: Vec<u8>,
    mvhd: Vec<u8>,
    trak: Vec<u8>,
    trex: Vec<u8>,
    scale: u32,
    parts: Vec<Fragment>,
}
impl Track {
    fn load(path: &Path, handler: &[u8; 4], id: u32) -> Result<Self> {
        let mut file = File::open(path)?;
        let length = file.metadata()?.len();
        let mut pos = 0;
        let mut ftyp = vec![];
        let mut header = None;
        let mut parts: Vec<Fragment> = vec![];
        while pos < length {
            let mut h = [0; 8];
            file.seek(SeekFrom::Start(pos))?;
            file.read_exact(&mut h)?;
            let n = num(&h, 0)? as u64;
            if n < 8 || n > length - pos {
                return Err(bad());
            }
            let k = &h[4..8];
            if matches!(k, b"moov" | b"moof" | b"ftyp") {
                if n > 2 << 20 || parts.len() > 12000 {
                    return Err(bad());
                }
                let mut b = vec![0; (n - 8) as usize];
                file.read_exact(&mut b)?;
                match k {
                    b"ftyp" => ftyp = atom(b"ftyp", &b),
                    b"moov" => {
                        if header.is_some()
                            || children(&b)?
                                .iter()
                                .filter(|(_, _, k)| k == b"trak")
                                .count()
                                != 1
                        {
                            return Err(bad());
                        }
                        let mvhd = body(&b, b"mvhd")?.to_vec();
                        let mut trak = body(&b, b"trak")?.to_vec();
                        let mdia = body(&trak, b"mdia")?;
                        if body(mdia, b"hdlr")?.get(8..12) != Some(&handler[..]) {
                            return Err(bad());
                        }
                        let mdhd = body(mdia, b"mdhd")?;
                        let scale = num(mdhd, time_offset(mdhd)?)?;
                        if scale == 0 {
                            return Err(bad());
                        }
                        let (t, tn) = child(&trak, b"tkhd")?;
                        let t = &mut trak[t + 8..t + tn];
                        let at = time_offset(t)?;
                        let old = num(t, at)?;
                        put(t, at, id)?;
                        let mut trex = body(body(&b, b"mvex")?, b"trex")?.to_vec();
                        if num(&trex, 4)? != old {
                            return Err(bad());
                        }
                        put(&mut trex, 4, id)?;
                        header = Some((mvhd, trak, trex, scale, old))
                    }
                    b"moof" => {
                        let old = header.as_ref().ok_or_else(bad)?.4;
                        if parts.last().is_some_and(|p| p.len == 0)
                            || children(&b)?
                                .iter()
                                .filter(|(_, _, k)| k == b"traf")
                                .count()
                                != 1
                        {
                            return Err(bad());
                        }
                        let (p, l) = child(&b, b"traf")?;
                        let traf = &mut b[p + 8..p + l];
                        let (t, tn) = child(traf, b"tfhd")?;
                        let tfhd = &mut traf[t + 8..t + tn];
                        let flags = num(tfhd, 0)?;
                        if flags & 1 != 0 || flags & 0x020000 == 0 || num(tfhd, 4)? != old {
                            return Err(bad());
                        }
                        put(tfhd, 4, id)?;
                        let tfdt = body(traf, b"tfdt")?;
                        let ticks = match tfdt.first().copied().ok_or_else(bad)? {
                            0 => num(tfdt, 4)? as u64,
                            1 => u64::from_be_bytes(
                                tfdt.get(4..12).ok_or_else(bad)?.try_into().unwrap(),
                            ),
                            _ => return Err(bad()),
                        };
                        parts.push(Fragment {
                            ticks,
                            moof: b,
                            offset: pos + n,
                            len: 0,
                        })
                    }
                    _ => (),
                }
            } else if k == b"mdat" {
                let last = parts.last_mut().ok_or_else(bad)?;
                if last.len != 0 || last.offset != pos {
                    return Err(bad());
                }
                last.len = n
            }
            pos += n
        }
        let (mvhd, trak, trex, scale, _) = header.ok_or_else(bad)?;
        if ftyp.is_empty() || parts.is_empty() || parts.iter().any(|p| p.len == 0) {
            return Err(bad());
        }
        Ok(Self {
            file,
            ftyp,
            mvhd,
            trak,
            trex,
            scale,
            parts,
        })
    }
}
pub fn merge(video: &Path, audio: &Path, dst: &Path) -> Result<()> {
    let v = Track::load(video, b"vide", 1)?;
    let a = Track::load(audio, b"soun", 2)?;
    // tkhd durations are expressed on the movie timebase. Reject a differing timebase here.
    if num(&v.mvhd, time_offset(&v.mvhd)?)? != num(&a.mvhd, time_offset(&a.mvhd)?)? {
        return Err(bad());
    }
    let mut mvhd = v.mvhd.clone();
    let end = mvhd.len().checked_sub(4).ok_or_else(bad)?;
    put(&mut mvhd, end, 3)?;
    let mut moov = atom(b"mvhd", &mvhd);
    moov.extend(atom(b"trak", &v.trak));
    moov.extend(atom(b"trak", &a.trak));
    let mut defaults = atom(b"trex", &v.trex);
    defaults.extend(atom(b"trex", &a.trex));
    moov.extend(atom(b"mvex", &defaults));
    let mut out = File::create(dst)?;
    out.write_all(&v.ftyp)?;
    out.write_all(&atom(b"moov", &moov))?;
    let mut tracks = [v, a];
    let mut order = Vec::new();
    for (t, track) in tracks.iter().enumerate() {
        for (i, p) in track.parts.iter().enumerate() {
            order.push((t, i, p.ticks, track.scale))
        }
    }
    order.sort_by(|x, y| {
        let c = (x.2 as u128 * y.3 as u128).cmp(&(y.2 as u128 * x.3 as u128));
        if c == Ordering::Equal {
            x.0.cmp(&y.0)
        } else {
            c
        }
    });
    for (seq, (t, i, _, _)) in order.into_iter().enumerate() {
        let track = &mut tracks[t];
        let f = &mut track.parts[i];
        let (p, _) = child(&f.moof, b"mfhd")?;
        put(&mut f.moof, p + 12, (seq + 1) as u32)?;
        out.write_all(&atom(b"moof", &f.moof))?;
        track.file.seek(SeekFrom::Start(f.offset))?;
        if std::io::copy(&mut (&mut track.file).take(f.len), &mut out)? != f.len {
            return Err(bad());
        }
    }
    Ok(())
}
