use super::{Error, Result};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
};
const fn crc_table() -> [u32; 256] {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        let mut x = i as u32;
        let mut k = 0;
        while k < 8 {
            x = if x & 1 != 0 {
                0xedb88320 ^ (x >> 1)
            } else {
                x >> 1
            };
            k += 1
        }
        t[i] = x;
        i += 1
    }
    t
}
const TABLE: [u32; 256] = crc_table();
fn w16(w: &mut File, n: u16) -> Result<()> {
    Ok(w.write_all(&n.to_le_bytes())?)
}
fn w32(w: &mut File, n: u32) -> Result<()> {
    Ok(w.write_all(&n.to_le_bytes())?)
}
struct Entry {
    name: String,
    size: u32,
    crc: u32,
    at: u32,
}
pub struct Archive {
    file: File,
    entries: Vec<Entry>,
}
impl Archive {
    pub fn new(path: &Path) -> Result<Self> {
        Ok(Self {
            file: File::create(path)?,
            entries: vec![],
        })
    }
    pub fn add(&mut self, path: &Path, name: &str) -> Result<()> {
        let mut f = File::open(path)?;
        let size = f.metadata()?.len();
        let at = self.file.stream_position()?;
        if size + at + name.len() as u64 + 30 > 256 << 20 {
            return Err(Error::new(413, "Album vượt 256 MiB."));
        }
        let w = &mut self.file;
        w32(w, 0x04034b50)?;
        for v in [20, 0x800, 0, 0, 33] {
            w16(w, v)?
        }
        w32(w, 0)?;
        w32(w, size as u32)?;
        w32(w, size as u32)?;
        w16(w, name.len() as u16)?;
        w16(w, 0)?;
        w.write_all(name.as_bytes())?;
        let mut crc = u32::MAX;
        let mut buf = vec![0; 65536];
        loop {
            let n = f.read(&mut buf)?;
            if n == 0 {
                break;
            }
            for &b in &buf[..n] {
                crc = TABLE[((crc ^ b as u32) & 255) as usize] ^ (crc >> 8)
            }
            w.write_all(&buf[..n])?
        }
        let crc = !crc;
        w.seek(SeekFrom::Start(at + 14))?;
        w32(w, crc)?;
        w.seek(SeekFrom::End(0))?;
        self.entries.push(Entry {
            name: name.into(),
            size: size as u32,
            crc,
            at: at as u32,
        });
        Ok(())
    }
    pub fn finish(mut self) -> Result<()> {
        let w = &mut self.file;
        let start = w.stream_position()? as u32;
        for e in &self.entries {
            w32(w, 0x02014b50)?;
            for v in [20, 20, 0x800, 0, 0, 33] {
                w16(w, v)?
            }
            for v in [e.crc, e.size, e.size] {
                w32(w, v)?
            }
            for v in [e.name.len() as u16, 0, 0, 0, 0] {
                w16(w, v)?
            }
            w32(w, 0)?;
            w32(w, e.at)?;
            w.write_all(e.name.as_bytes())?
        }
        let len = w.stream_position()? as u32 - start;
        w32(w, 0x06054b50)?;
        for v in [0, 0, self.entries.len() as u16, self.entries.len() as u16] {
            w16(w, v)?
        }
        w32(w, len)?;
        w32(w, start)?;
        w16(w, 0)?;
        if w.stream_position()? > 256 << 20 {
            return Err(Error::new(413, "ZIP vượt giới hạn."));
        }
        Ok(())
    }
}
