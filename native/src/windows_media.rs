use super::{Error, Result};
use std::{
    ffi::c_void,
    os::windows::ffi::OsStrExt,
    path::Path,
    ptr,
    time::{Duration, Instant},
};
type P = *mut c_void;
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Guid {
    a: u32,
    b: u16,
    c: u16,
    d: [u8; 8],
}
const fn guid(n: u128) -> Guid {
    Guid {
        a: (n >> 96) as u32,
        b: (n >> 80) as u16,
        c: (n >> 64) as u16,
        d: (n as u64).to_be_bytes(),
    }
}
const fn four(a: u32) -> Guid {
    guid(((a as u128) << 96) | 0x00000010800000aa00389b71)
}
const MAJOR: Guid = guid(0x48eba18ef8c94687bf110a74c9f96a8f);
const SUB: Guid = guid(0xf7e34c9a42e84714b74bcb29d72c35e5);
const SIZE: Guid = guid(0x1652c33dd6b24012b83472030849a37d);
const FPS: Guid = guid(0xc459a2e83d2c4e44b132fee5156c7bb0);
const ASPECT: Guid = guid(0xc6376a1e8d0a4027be456d9a0ad39bb6);
const INTERLACE: Guid = guid(0xe2724bb8e6764806b4b2a8d6efb44ccd);
const RATE: Guid = guid(0x20332624fb0d4d9ebd0dcbf6786c102e);
const DURATION: Guid = guid(0x6c990d33bb8e477a85980d5d96fcd88a);
const CHANNELS: Guid = guid(0x37e48bf5645e4c5b89deada9e29b696a);
const HZ: Guid = guid(0x5faeeae702904c319e8ac534f68d9dba);
const BPS: Guid = guid(0x1aab75c8cfef451cab95ac034b8e1731);
const BITS: Guid = guid(0xf2deb57f40fa4764aa33ed4f2d1ff669);
const VIDEO: Guid = four(u32::from_le_bytes(*b"vids"));
const AUDIO: Guid = four(u32::from_le_bytes(*b"auds"));
const H264: Guid = four(u32::from_le_bytes(*b"H264"));
const NV12: Guid = four(u32::from_le_bytes(*b"NV12"));
const V: u32 = 0xfffffffc;
const A: u32 = 0xfffffffd;
#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(p: P, mode: u32) -> i32;
    fn CoUninitialize();
    fn CoCreateInstance(clsid: &Guid, p: P, ctx: u32, iid: &Guid, out: *mut P) -> i32;
    fn PropVariantClear(v: *mut Prop) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryExW(name: *const u16, file: P, flags: u32) -> P;
    fn GetProcAddress(h: P, name: *const u8) -> P;
}
// Load only from System32. Cache the modules for the life of the process.
fn module(name: &str, cell: &'static std::sync::OnceLock<usize>) -> P {
    *cell.get_or_init(|| unsafe {
        LoadLibraryExW(crate::net::wide(name).as_ptr(), ptr::null_mut(), 0x800) as usize
    }) as P
}
static PLAT: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
static RW: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
macro_rules! system_api {
 ($dll:literal,$cache:ident,$name:ident($($arg:ident:$typ:ty),*)) => {
 #[allow(non_snake_case)]
 unsafe fn $name($($arg:$typ),*)->i32 {
    let h=module($dll,&$cache);
    if h.is_null(){return 0x8007007eu32 as i32}
    let p=GetProcAddress(h,concat!(stringify!($name),"\0").as_ptr());
    if p.is_null(){return 0x8007007fu32 as i32}
    std::mem::transmute::<P,unsafe extern "system" fn($($typ),*)->i32>(p)($($arg),*)
 }}}
system_api!("mfplat.dll", PLAT, MFStartup(v: u32, flags: u32));
system_api!("mfplat.dll", PLAT, MFShutdown());
system_api!("mfplat.dll", PLAT, MFCreateMediaType(out: *mut P));
system_api!("mfplat.dll", PLAT, MFCreateSample(out: *mut P));
system_api!(
    "mfplat.dll",
    PLAT,
    MFCreateMemoryBuffer(size: u32, out: *mut P)
);
system_api!(
    "mfreadwrite.dll",
    RW,
    MFCreateSourceReaderFromURL(s: *const u16, attr: P, out: *mut P)
);
system_api!(
    "mfreadwrite.dll",
    RW,
    MFCreateSinkWriterFromURL(s: *const u16, stream: P, attr: P, out: *mut P)
);
#[track_caller]
fn check(h: i32) -> Result<()> {
    if h < 0 {
        #[cfg(test)]
        eprintln!("HRESULT {h:#x} at {}", std::panic::Location::caller());
        Err(Error::new(
            502,
            format!(
                "Windows không xử lý được media (HRESULT 0x{:08X}).",
                h as u32
            ),
        ))
    } else {
        Ok(())
    }
}
pub struct Apartment;
impl Apartment {
    pub fn new() -> Result<Self> {
        unsafe {
            check(CoInitializeEx(ptr::null_mut(), 0))?;
            if let Err(e) = check(MFStartup(0x00020070, 0)) {
                CoUninitialize();
                return Err(e);
            }
        }
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            MFShutdown();
            CoUninitialize();
        }
    }
}
struct Com(P);
macro_rules! method {
    ($o:expr,$i:expr,$ty:ty) => {{
        let p = $o.0;
        let table = *(p as *const *const *const c_void);
        std::mem::transmute::<*const c_void, $ty>(*table.add($i))
    }};
}
macro_rules! call{($o:expr,$i:expr,$($t:ty => $v:expr),* )=>{method!($o,$i,unsafe extern "system" fn(P,$($t),*)->i32)($o.0,$($v),*)}}
impl Drop for Com {
    fn drop(&mut self) {
        unsafe {
            method!(self, 2, unsafe extern "system" fn(P) -> u32)(self.0);
        }
    }
}
fn com(f: impl FnOnce(*mut P) -> i32) -> Result<Com> {
    let mut p = ptr::null_mut();
    check(f(&mut p))?;
    if p.is_null() {
        return Err(Error::new(502, "Thiếu đối tượng codec Windows."));
    }
    Ok(Com(p))
}
fn widepath(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(Some(0)).collect()
}
fn reader(path: &Path) -> Result<Com> {
    com(|o| unsafe { MFCreateSourceReaderFromURL(widepath(path).as_ptr(), ptr::null_mut(), o) })
}
fn typ(r: &Com, index: u32) -> Result<Com> {
    com(|o| unsafe { call!(r,5,u32=>index,u32=>0,*mut P=>o) })
}
fn u64val(t: &Com, k: &Guid) -> u64 {
    let mut v = 0;
    unsafe { call!(t,8,&Guid=>k,*mut u64=>&mut v) };
    v
}
fn u32val(t: &Com, k: &Guid) -> u32 {
    let mut v = 0;
    unsafe { call!(t,7,&Guid=>k,*mut u32=>&mut v) };
    v
}
fn subtype(t: &Com) -> Guid {
    let mut g = Guid::default();
    unsafe { call!(t,10,&Guid=>&SUB,*mut Guid=>&mut g) };
    g
}
fn set32(t: &Com, k: &Guid, v: u32) -> Result<()> {
    unsafe { check(call!(t,21,&Guid=>k,u32=>v)) }
}
fn set64(t: &Com, k: &Guid, v: u64) -> Result<()> {
    unsafe { check(call!(t,22,&Guid=>k,u64=>v)) }
}
fn media_type(major: &Guid, sub: &Guid) -> Result<Com> {
    let t = com(|o| unsafe { MFCreateMediaType(o) })?;
    unsafe {
        check(call!(t,24,&Guid=>&MAJOR,&Guid=>major))?;
        check(call!(t,24,&Guid=>&SUB,&Guid=>sub))?
    }
    Ok(t)
}
#[repr(C)]
#[derive(Default)]
struct Prop {
    vt: u16,
    pad: [u16; 3],
    data: [u64; 2],
}
pub struct Info {
    pub w: u32,
    pub h: u32,
    pub fps: f64,
    pub duration: f64,
    pub codec: String,
    pub audio: String,
    pub compatible_video: bool,
}
pub fn probe(path: &Path) -> Result<Info> {
    let r = reader(path)?;
    let t = typ(&r, V)?;
    let size = u64val(&t, &SIZE);
    let fps = u64val(&t, &FPS);
    let mut d = Prop::default();
    unsafe { check(call!(r,12,u32=>0xffffffff,&Guid=>&DURATION,*mut Prop=>&mut d))? };
    let duration = if matches!(d.vt, 20 | 21) {
        d.data[0] as f64 / 1e7
    } else {
        0.
    };
    unsafe { PropVariantClear(&mut d) };
    let code = subtype(&t).a.to_le_bytes();
    let codec = match &code {
        b"H264" | b"AVC1" => "h264".into(),
        b"HEVC" | b"H265" | b"HEVS" => "hevc".into(),
        _ => String::from_utf8_lossy(&code)
            .trim_matches('\0')
            .to_ascii_lowercase(),
    };
    let audio = typ(&r, A)
        .ok()
        .map(|t| {
            match subtype(&t).a {
                0x1610 | 0xff => "aac",
                0x55 => "mp3",
                _ => "other",
            }
            .to_string()
        })
        .unwrap_or_default();
    let profile = u32val(&t, &guid(0xad76a80b2d5c4e0bb37564e520137036));
    let compatible_video = match codec.as_str() {
        "h264" => matches!(profile, 0 | 66 | 77 | 88 | 100),
        "hevc" => matches!(profile, 0..=3),
        _ => false,
    };
    let (w, h) = ((size >> 32) as u32, size as u32);
    if w == 0 || h == 0 || w > 16384 || h > 16384 || duration <= 0. {
        return Err(Error::new(502, "Thông số video không hợp lệ."));
    }
    Ok(Info {
        w,
        h,
        fps: if fps as u32 != 0 {
            (fps >> 32) as f64 / (fps as u32) as f64
        } else {
            0.
        },
        duration,
        codec,
        audio,
        compatible_video,
    })
}

fn set_reader_type(r: &Com, i: u32, t: &Com) -> Result<()> {
    unsafe { check(call!(r,7,u32=>i,P=>ptr::null_mut(),P=>t.0)) }
}
fn selected(r: &Com, i: u32, on: i32) -> Result<()> {
    unsafe { check(call!(r,4,u32=>i,i32=>on)) }
}
fn stream_pair(r: &Com, w: &Com, index: u32, copy: bool) -> Result<u32> {
    let native = typ(r, index)?;
    let (output, input) = if copy {
        (typ(r, index)?, native)
    } else if index == V {
        let out = media_type(&VIDEO, &H264)?;
        let size = u64val(&native, &SIZE);
        let fps = u64val(&native, &FPS);
        let aspect = u64val(&native, &ASPECT);
        set64(&out, &SIZE, size)?;
        set64(
            &out,
            &FPS,
            if fps as u32 == 0 { (30 << 32) | 1 } else { fps },
        )?;
        set64(
            &out,
            &ASPECT,
            if aspect == 0 { (1 << 32) | 1 } else { aspect },
        )?;
        set32(&out, &INTERLACE, 2)?;
        set32(
            &out,
            &RATE,
            ((size >> 32) * (size as u32 as u64) * 6).clamp(1_500_000, 45_000_000) as u32,
        )?;
        let raw = media_type(&VIDEO, &NV12)?;
        set_reader_type(r, index, &raw)?;
        let actual = com(|o| unsafe { call!(r,6,u32=>index,*mut P=>o) })?;
        (out, actual)
    } else {
        let out = media_type(&AUDIO, &four(0x1610))?;
        let hz = u32val(&native, &HZ);
        let hz = if hz == 44100 { 44100 } else { 48000 };
        let channels = u32val(&native, &CHANNELS).clamp(1, 2);
        set32(&out, &CHANNELS, channels)?;
        set32(&out, &HZ, hz)?;
        set32(&out, &BPS, 16000)?;
        set32(&out, &BITS, 16)?;
        let raw = media_type(&AUDIO, &four(1))?;
        set32(&raw, &CHANNELS, channels)?;
        set32(&raw, &HZ, hz)?;
        set32(&raw, &BITS, 16)?;
        set_reader_type(r, index, &raw)?;
        let actual = com(|o| unsafe { call!(r,6,u32=>index,*mut P=>o) })?;
        (out, actual)
    };
    let mut n = 0;
    unsafe {
        check(call!(w,3,P=>output.0,*mut u32=>&mut n))?;
        check(call!(w,4,u32=>n,P=>input.0,P=>ptr::null_mut()))?
    }
    Ok(n)
}
// Some Windows decoders return IMF2DBuffer surfaces with a zero IMFMediaBuffer
// current length. Give the software encoder a linear NV12 sample in that case.
fn linear_sample(sample: &Com, timestamp: i64) -> Result<Option<Com>> {
    unsafe {
        let mut bytes = 0u32;
        check(call!(sample,45,*mut u32=>&mut bytes))?;
        if bytes != 0 {
            return Ok(None);
        }
        let buffer = com(|o| call!(sample,40,u32=>0,*mut P=>o))?;
        let surface =
            com(|o| call!(buffer,0,&Guid=>&guid(0x7dc9d5f99ed944ec9bbf0600bb589fbb),*mut P=>o))?;
        check(call!(surface,7,*mut u32=>&mut bytes))?;
        if bytes == 0 || bytes > 128 << 20 {
            return Err(Error::new(502, "Buffer video không hợp lệ."));
        }
        let raw = com(|o| MFCreateMemoryBuffer(bytes, o))?;
        let mut dst = ptr::null_mut();
        check(
            call!(raw,3,*mut *mut u8=>&mut dst,*mut u32=>ptr::null_mut(),*mut u32=>ptr::null_mut()),
        )?;
        let hr = call!(surface,8,*mut u8=>dst,u32=>bytes);
        check(call!(raw, 4,))?;
        check(hr)?;
        check(call!(raw,6,u32=>bytes))?;
        let out = com(|o| MFCreateSample(o))?;
        check(call!(out,42,P=>raw.0))?;
        check(call!(out,36,i64=>timestamp))?;
        let mut dur = 0;
        if call!(sample,37,*mut i64=>&mut dur) >= 0 {
            check(call!(out,38,i64=>dur))?
        }
        Ok(Some(out))
    }
}
pub fn convert(src: &Path, dst: &Path, copy_v: bool, copy_a: bool, has_audio: bool) -> Result<()> {
    write_tracks(src, None, dst, copy_v, copy_a, has_audio)
}
pub fn join_tracks(src: &Path, audio: &Path, dst: &Path) -> Result<()> {
    write_tracks(src, Some(audio), dst, true, true, true)
}
fn write_tracks(
    src: &Path,
    audio: Option<&Path>,
    dst: &Path,
    copy_v: bool,
    copy_a: bool,
    has_audio: bool,
) -> Result<()> {
    let r = reader(src)?;
    let separate = audio.map(reader).transpose()?;
    let ar = separate.as_ref().unwrap_or(&r);
    selected(&r, 0xfffffffe, 0)?;
    selected(&r, V, 1)?;
    if has_audio {
        if separate.is_some() {
            selected(ar, 0xfffffffe, 0)?;
        }
        selected(ar, A, 1)?
    }
    let w = com(|o| unsafe {
        MFCreateSinkWriterFromURL(widepath(dst).as_ptr(), ptr::null_mut(), ptr::null_mut(), o)
    })?;
    let vi = stream_pair(&r, &w, V, copy_v)?;
    let ai = if has_audio {
        stream_pair(ar, &w, A, copy_a)?
    } else {
        0
    };
    unsafe { check(call!(w, 5,))? }
    let start = Instant::now();
    let mut done = [false, !has_audio];
    let mut clocks = [0i64; 2];
    while !done[0] || !done[1] {
        if start.elapsed() > Duration::from_secs(180)
            || dst.metadata().is_ok_and(|m| m.len() > 256 << 20)
        {
            return Err(Error::new(413, "Vượt giới hạn xử lý video."));
        }
        let a = if done[0] || !done[1] && clocks[1] < clocks[0] {
            1
        } else {
            0
        };
        let mut flags = 0;
        let mut sample = ptr::null_mut();
        let mut ts = 0i64;
        let source = if a == 1 { ar } else { &r };
        unsafe {
            check(
                call!(source,9,u32=>[V,A][a],u32=>0,*mut u32=>ptr::null_mut(),*mut u32=>&mut flags,*mut i64=>&mut ts,*mut P=>&mut sample),
            )?;
        }
        if !sample.is_null() {
            let s = Com(sample);
            let linear = if a == 0 && !copy_v {
                linear_sample(&s, ts)?
            } else {
                None
            };
            let input = linear.as_ref().unwrap_or(&s);
            unsafe { check(call!(w,6,u32=>[vi,ai][a],P=>input.0))? }
        }
        if flags & 1 != 0 {
            return Err(Error::new(502, "Windows không đọc được frame."));
        }
        done[a] = flags & 2 != 0;
        clocks[a] = ts.saturating_add(1)
    }
    unsafe { check(call!(w, 11,)) }
}
const PNG: Guid = guid(0x1b7cfaf4713f473cbbcd6137425faeaf);

#[cfg(test)]
mod native_codec_tests {
    use super::*;
    // Supply a directory containing real media derivatives (see scripts/test-native-codecs.ps1).
    #[test]
    #[ignore = "requires real media fixtures"]
    fn process_local_media() {
        let dir = std::path::PathBuf::from(std::env::var_os("PAHANA_CODEC_TEST_DIR").unwrap());
        let _com = Apartment::new().unwrap();
        for (name, copy) in [("remux", true), ("convert", false)] {
            eprintln!("Testing {name}");
            let input = dir.join(format!("{name}.mkv"));
            let output = dir.join(format!("{name}.mp4"));
            convert(&input, &output, copy, copy, true).unwrap();
            let v = probe(&output).unwrap();
            assert_eq!(v.codec, "h264");
            assert_eq!(v.audio, "aac");
            assert!((v.duration - probe(&input).unwrap().duration).abs() < 0.5);
        }
        let (_, _, kind) = image(&dir.join("frame.bmp"), &dir.join("frame.png")).unwrap();
        assert_eq!(kind, "converted");
    }
}
const JPEG: Guid = guid(0x19e4a5aa56624fc5a0c01758028e1057);
pub fn image(src: &Path, png: &Path) -> Result<(u32, u32, &'static str)> {
    let factory = com(|o| unsafe {
        CoCreateInstance(
            &guid(0xcacaf26293704615a13b9f5539da4c0a),
            ptr::null_mut(),
            1,
            &guid(0xec5ec8a9c39543149c7754d7a935ff70),
            o,
        )
    })?;
    let decoder = com(|o| unsafe {
        call!(factory,3,*const u16=>widepath(src).as_ptr(),*const Guid=>ptr::null(),u32=>0x80000000,u32=>0,*mut P=>o)
    })?;
    let frame = com(|o| unsafe { call!(decoder,13,u32=>0,*mut P=>o) })?;
    let (mut w, mut h) = (0, 0);
    unsafe { check(call!(frame,3,*mut u32=>&mut w,*mut u32=>&mut h))? }
    if w == 0 || h == 0 || w > 32768 || h > 32768 || w as u64 * h as u64 > 40_000_000 {
        return Err(Error::new(413, "Kích thước ảnh vượt giới hạn."));
    }
    let mut fmt = Guid::default();
    unsafe { check(call!(decoder,5,*mut Guid=>&mut fmt))? }
    if fmt == JPEG || fmt == PNG {
        // Decode in narrow horizontal bands to catch corrupt media while bounding memory.
        let mut row = vec![0u8; w as usize * 16 * 8];
        for y in (0..h).step_by(8) {
            let rows = (h - y).min(8);
            let rect = [0i32, y as i32, w as i32, rows as i32];
            unsafe {
                check(
                    call!(frame,7,*const i32=>rect.as_ptr(),u32=>w*16,u32=>row.len()as u32,*mut u8=>row.as_mut_ptr()),
                )?
            }
        }
        return Ok((w, h, if fmt == JPEG { "jpg" } else { "png" }));
    }
    let stream = com(|o| unsafe { call!(factory,14,*mut P=>o) })?;
    unsafe { check(call!(stream,15,*const u16=>widepath(png).as_ptr(),u32=>0x40000000))? }
    let enc = com(|o| unsafe { call!(factory,8,&Guid=>&PNG,*const Guid=>ptr::null(),*mut P=>o) })?;
    unsafe { check(call!(enc,3,P=>stream.0,u32=>2))? }
    let target = com(|o| unsafe { call!(enc,10,*mut P=>o,*mut P=>ptr::null_mut()) })?;
    let mut px = Guid::default();
    unsafe {
        check(call!(target,3,P=>ptr::null_mut()))?;
        check(call!(target,4,u32=>w,u32=>h))?;
        check(call!(frame,4,*mut Guid=>&mut px))?;
        check(call!(target,6,*mut Guid=>&mut px))?;
        check(call!(target,11,P=>frame.0,P=>ptr::null_mut()))?;
        check(call!(target, 12,))?;
        check(call!(enc, 11,))?;
    }
    Ok((w, h, "converted"))
}
