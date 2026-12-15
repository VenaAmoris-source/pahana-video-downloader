import json
import shutil
import subprocess
import sys
import time
import warnings
import zipfile
from dataclasses import dataclass
from fractions import Fraction
from pathlib import Path

from PIL import Image, UnidentifiedImageError

from .network import Problem

MAX_FILE = 256 * 1024**2
MAX_IMAGE = 24 * 1024**2
Image.MAX_IMAGE_PIXELS = 40_000_000


def media_tool(name):
    if getattr(sys, "frozen", False):
        path = Path(sys._MEIPASS) / "media-bin" / (name + ".exe")
        return str(path) if path.is_file() else None
    return shutil.which(name)


def command(args, timeout):
    executable = media_tool(args[0])
    if not executable:
        raise Problem("Máy chủ thiếu FFmpeg hoặc FFprobe.", 503)
    try:
        proc = subprocess.run([executable, *args[1:]], capture_output=True, timeout=timeout, check=True)
        return proc.stdout
    except FileNotFoundError as exc:
        raise Problem("Máy chủ thiếu FFmpeg hoặc FFprobe.", 503) from exc
    except (subprocess.SubprocessError, UnicodeError) as exc:
        raise Problem("Không đọc được media hoặc xử lý quá thời hạn.") from exc


def inspect_video(path):
    data = json.loads(command(["ffprobe", "-v", "error", "-protocol_whitelist", "file",
        "-format_whitelist", "mov,matroska,webm", "-show_streams", "-show_format",
        "-of", "json", str(path)], 20))
    video = next((s for s in data["streams"] if s["codec_type"] == "video"
                  and not s.get("disposition", {}).get("attached_pic")), None)
    if not video or not video.get("width") or float(data["format"].get("duration") or 0) <= 0:
        raise Problem("File không chứa video có thời lượng hợp lệ.")
    return data["format"], video, next((s for s in data["streams"] if s["codec_type"] == "audio"), {})


@dataclass
class Product:
    path: Path
    mime: str
    info: dict


class BelowMinimum(Problem):
    def __init__(self, video):
        self.width = video["width"]
        self.height = video["height"]
        super().__init__(f"FFprobe đo được {self.width} × {self.height}.", 422)


def download_urls(post, urls, path, limit, agent=None):
    error = Problem("Nguồn media chưa truy cập được.")
    for url in urls:
        try:
            with path.open("wb") as stream:
                post.web.fetch(url, target=stream, limit=limit, referer=post.url,
                               **({"agent": agent} if agent else {}))
            return
        except Problem as exc:
            error = exc
    raise error


def shortcut_archive(post, folder, quality="best"):
    """Return one flat ZIP so a single iOS action can unpack videos and albums."""
    product = prepare(post, quality, None, folder)
    size = product.path.stat().st_size
    if product.mime == "application/zip":
        with zipfile.ZipFile(product.path) as archive:
            size = sum(entry.file_size for entry in archive.infolist())
        label = f"{product.info['images']}-photos"
    else:
        label = f"{product.info['width']}x{product.info['height']}"
    path = folder / f"{post.platform}-{post.id}_{label}_{size/1048576:.2f}MiB.zip"
    if product.mime == "application/zip":
        product.path.replace(path)
    else:
        with zipfile.ZipFile(path, "w", compression=zipfile.ZIP_STORED) as archive:
            archive.write(product.path, product.path.name)
        product.path.unlink()
    return Product(path, "application/zip", {})


def make_video(post, variant, folder, index, minimum=0):
    src = folder / "input.media"
    download_urls(post, variant.urls, src, MAX_FILE, variant.agent)
    fmt, video, audio = inspect_video(src)
    if min(video["width"], video["height"]) < minimum:
        raise BelowMinimum(video)
    compatible_v = ((video["codec_name"] == "h264" and video.get("pix_fmt") in ("yuv420p", "yuvj420p"))
                    or (video["codec_name"] == "hevc" and video.get("pix_fmt") in ("yuv420p", "yuv420p10le")))
    compatible_a = audio.get("codec_name") in (None, "aac", "alac", "mp3")
    dst = folder / f"{post.platform}-{post.id}.mp4"
    with src.open("rb") as f:
        magic = f.read(12)
    mp4 = magic[4:8] == b"ftyp" and magic[8:12] != b"qt  "
    hevc = video["codec_name"] == "hevc"
    if compatible_v and compatible_a and mp4 and (not hevc or video.get("codec_tag_string") == "hvc1"):
        src.replace(dst)
        method = "copy"
    else:
        args = ["ffmpeg", "-nostdin", "-hide_banner", "-loglevel", "error", "-y",
                "-protocol_whitelist", "file", "-format_whitelist", "mov,matroska,webm",
                "-threads", "2", "-i", str(src), "-map", f"0:{video['index']}"]
        if audio:
            args += ["-map", f"0:{audio['index']}"]
        args += ["-map_metadata", "-1", "-c:v", "copy" if compatible_v else "libx264"]
        if not compatible_v:
            args += ["-pix_fmt", "yuv420p", "-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2", "-crf", "18", "-preset", "veryfast"]
        elif hevc:
            args += ["-tag:v", "hvc1"]
        args += ["-c:a", "copy" if compatible_a else "aac", "-threads", "2", "-fs", str(MAX_FILE + 1),
                 "-movflags", "+faststart", str(dst)]
        command(args, 180)
        expected_duration = float(fmt["duration"])
        fmt, video, audio = inspect_video(dst)
        if min(video["width"], video["height"]) < minimum:
            raise BelowMinimum(video)
        if float(fmt["duration"]) + 0.5 < expected_duration:
            raise Problem("File sau xử lý bị cắt ngắn. Hãy chọn nguồn khác.")
        src.unlink()
        method = "remux" if compatible_v and compatible_a else "transcode"
    if dst.stat().st_size > MAX_FILE:
        raise Problem("File sau xử lý vượt giới hạn dung lượng.", 413)
    try:
        fps = round(float(Fraction(video.get("avg_frame_rate", "0/1"))), 3)
    except (ValueError, ZeroDivisionError):
        fps = None
    return Product(dst, "video/mp4", dict(width=video["width"], height=video["height"],
        codec=video["codec_name"], audio=audio.get("codec_name"), fps=fps,
        bitrate_kbps=round(int(fmt.get("bit_rate") or 0)/1000, 2), duration=float(fmt["duration"]),
        quality_id=str(index), watermark=variant.watermark, method=method))


def make_image(post, index, folder, remaining=MAX_FILE):
    tmp = folder / "image.tmp"
    download_urls(post, post.images[index], tmp, min(MAX_IMAGE, remaining))
    name = f"{post.platform}-{post.id}-{index+1:03}"
    try:
        with warnings.catch_warnings():
            warnings.simplefilter("error", Image.DecompressionBombWarning)
            with Image.open(tmp) as img:
                img.verify()
            with Image.open(tmp) as img:
                img.load()
                fmt = img.format
                size = img.size
                if fmt in ("JPEG", "PNG"):
                    dst = folder / (name + (".jpg" if fmt == "JPEG" else ".png"))
                else:
                    dst = folder / (name + ".png")
                    img.convert("RGBA" if "A" in img.getbands() or "transparency" in img.info else "RGB").save(dst)
    except (UnidentifiedImageError, OSError, ValueError, SyntaxError, Image.DecompressionBombError,
            Image.DecompressionBombWarning) as exc:
        raise Problem("Ảnh không hợp lệ hoặc vượt giới hạn kích thước.") from exc
    if fmt in ("JPEG", "PNG"):
        tmp.replace(dst)
    else:
        tmp.unlink()
    if dst.stat().st_size > remaining:
        raise Problem("Album vượt giới hạn dung lượng.", 413)
    return Product(dst, "image/jpeg" if dst.suffix == ".jpg" else "image/png",
                   dict(width=size[0], height=size[1], index=index, method="copy" if fmt in ("JPEG","PNG") else "png"))


def prepare(post, choice, image_index, folder):
    if post.images:
        if image_index is not None:
            if not 0 <= image_index < len(post.images):
                raise Problem("Số thứ tự ảnh không hợp lệ.", 422)
            return make_image(post, image_index, folder)
        path = folder / f"{post.platform}-{post.id}.zip"
        with zipfile.ZipFile(path, "w", compression=zipfile.ZIP_STORED) as archive:
            deadline = time.monotonic() + 240
            for i in range(len(post.images)):
                if time.monotonic() > deadline:
                    raise Problem("Tạo album quá thời hạn. Có thể tải từng ảnh.", 504)
                product = make_image(post, i, folder, MAX_FILE - path.stat().st_size)
                archive.write(product.path, product.path.name)
                product.path.unlink()
        if path.stat().st_size > MAX_FILE:
            raise Problem("Album vượt giới hạn dung lượng.", 413)
        return Product(path, "application/zip", dict(images=len(post.images)))
    if image_index is not None:
        raise Problem("Bài đăng là video.", 422)
    minimum = 1080 if choice == "1080plus" else 0
    if minimum:
        indices = sorted(range(len(post.formats)), key=lambda i: post.formats[i].hd_order(), reverse=True)
    else:
        indices = range(len(post.formats)) if choice == "best" else [int(choice)]
    error = Problem("Không còn nguồn video truy cập được.")
    measured = []
    best = None
    deadline = time.monotonic() + 180
    incomplete = False
    for i in indices:
        if minimum and time.monotonic() >= deadline:
            incomplete = True
            break
        if i >= len(post.formats):
            raise Problem("Chất lượng không tồn tại.", 422)
        try:
            candidate = make_video(post, post.formats[i], folder, i, minimum)
            if not minimum:
                return candidate
            # Compare measured candidates, including renditions with missing or inaccurate labels.
            v = candidate.info
            rank = (min(v["width"], v["height"]), v["width"] * v["height"],
                    {"clean": 2, "unknown": 1, "marked": 0}[v["watermark"]],
                    v["bitrate_kbps"], v["fps"] or 0)
            if best is None or rank > best[0]:
                saved = folder / "selected.mp4"
                candidate.path.replace(saved)
                best = (rank, Product(saved, candidate.mime, v))
        except Problem as exc:
            if exc.status == 503:
                raise
            error = exc
            if not minimum:
                (folder / f"{post.platform}-{post.id}.mp4").unlink(missing_ok=True)
            if isinstance(exc, BelowMinimum):
                measured.append((exc.width, exc.height))
            else:
                incomplete = True
        finally:
            (folder / "input.media").unlink(missing_ok=True)
            if minimum:
                (folder / f"{post.platform}-{post.id}.mp4").unlink(missing_ok=True)
    if best:
        product = best[1]
        path = folder / f"{post.platform}-{post.id}.mp4"
        product.path.replace(path)
        product.path = path
        return product
    if minimum and measured:
        w, h = max(measured, key=lambda wh: (min(wh), wh[0]*wh[1]))
        detail = " Một số nguồn chưa kiểm tra được." if incomplete else ""
        if post.hd_lookup_unavailable:
            detail += " TikWM chưa trả về nguồn HD dùng được."
        raise Problem(f"Chưa tìm được bản đạt 1080p. Cao nhất FFprobe đo được: {w} × {h}.{detail}", 422)
    if minimum and incomplete and not measured and time.monotonic() >= deadline:
        raise Problem("Hết thời gian kiểm tra các nguồn 1080p.", 504)
    raise error
