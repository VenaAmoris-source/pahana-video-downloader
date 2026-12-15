use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};

// Inspect only length-delimited ISO boxes. A fourcc in mdat or metadata is not a sample entry.
fn entry(f: &mut File, mut pos: u64, end: u64, level: usize) -> io::Result<Option<[u8; 4]>> {
    while end.saturating_sub(pos) >= 8 {
        f.seek(SeekFrom::Start(pos))?;
        let mut head = [0; 8];
        f.read_exact(&mut head)?;
        let size = u32::from_be_bytes(head[..4].try_into().unwrap()) as u64;
        let (size, header) = match size {
            0 => (end - pos, 8),
            1 => {
                let mut b = [0; 8];
                f.read_exact(&mut b)?;
                (u64::from_be_bytes(b), 16)
            }
            _ => (size, 8),
        };
        if size < header || size > end - pos {
            break;
        }
        let tag: [u8; 4] = head[4..].try_into().unwrap();
        let chain = [*b"moov", *b"trak", *b"mdia", *b"minf", *b"stbl", *b"stsd"];
        if level == chain.len() {
            if matches!(&tag, b"hvc1" | b"hev1" | b"avc1" | b"avc3") {
                return Ok(Some(tag));
            }
        } else if tag == chain[level] {
            let skip = if tag == *b"stsd" { 8 } else { 0 };
            if let Some(found) = entry(f, pos + header + skip, pos + size, level + 1)? {
                return Ok(Some(found));
            }
        }
        pos += size;
    }
    Ok(None)
}
pub fn video_entry(path: &Path) -> io::Result<Option<[u8; 4]>> {
    let mut f = File::open(path)?;
    let len = f.metadata()?.len();
    entry(&mut f, 0, len, 0)
}
