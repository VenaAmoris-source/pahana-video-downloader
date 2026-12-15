import io
import json
import math
import re
from dataclasses import dataclass, field
from urllib.parse import parse_qs, unquote, urlencode, urlsplit

from yt_dlp import YoutubeDL
from yt_dlp.extractor.tiktok import DouyinIE, TikTokIE
from yt_dlp.networking.common import Response
from yt_dlp.networking.exceptions import TransportError
from yt_dlp.utils import YoutubeDLError

from .network import CDNS, PAGES, UA, Problem, Web, belongs, checked, share_url


def number(*values):
    for v in values:
        try:
            n = float(v)
            if 0 < n < 10**13 and math.isfinite(n):
                return int(n) if n.is_integer() else n
        except (TypeError, ValueError):
            continue
    return None


def links(obj):
    if isinstance(obj, dict):
        obj = obj.get("url_list") or obj.get("urlList") or obj.get("UrlList") or obj.get("Url")
    output = []
    for url in obj if isinstance(obj, list) else [obj]:
        if isinstance(url, str):
            try:
                checked(url, CDNS)
                output.append(url)
            except Problem:
                pass
    return list(dict.fromkeys(output))[:8]


@dataclass
class Variant:
    urls: list
    width: int | None = None
    height: int | None = None
    bitrate: float | None = None  # kb/s
    fps: float | None = None
    codec: str | None = None
    size: int | None = None
    watermark: str = "unknown"
    agent: str = UA
    source: str = ""
    requested_edge: int = 0

    def public(self, i):
        return dict(id=str(i), width=self.width, height=self.height, bitrate_kbps=self.bitrate,
                    fps=self.fps, codec=self.codec, bytes=self.size, watermark=self.watermark,
                    source=self.source)

    def hd_order(self):
        edge = self.requested_edge or min(self.width or 0, self.height or 0)
        return (edge, self.rank())

    def rank(self):
        return ({"clean": 2, "unknown": 1, "marked": 0}[self.watermark],
                (self.width or 0) * (self.height or 0), self.bitrate or 0, self.fps or 0,
                self.size or 0, self.codec in ("h264", "h265", "hevc", "avc1"))


@dataclass
class Post:
    platform: str
    id: str
    url: str
    web: Web
    title: str = ""
    formats: list = field(default_factory=list)
    images: list = field(default_factory=list)
    engines: list = field(default_factory=list)
    hd_lookup_unavailable: bool = False

    def info(self):
        return dict(platform=self.platform, post_id=self.id, title=self.title, source=self.url,
                    kind="album" if self.images else "video", images=len(self.images),
                    qualities=[f.public(i) for i, f in enumerate(self.formats)], engines=self.engines,
                    hd_lookup_unavailable=self.hd_lookup_unavailable)


class ExtractionWeb(Web):
    """Share the same signed page between parsers, only during one analysis."""
    page = None

    def read_page(self, url):
        if self.page is None or self.page[0] != url:
            self.page = url, self.fetch(url, roots=PAGES)
        return self.page[1]


def locate(web, text):
    url = share_url(text)
    for attempt in range(2):
        p = checked(url, PAGES)
        tiktok = belongs(p.hostname, ("tiktok.com",))
        if tiktok:
            m = re.fullmatch(r"/(@[\w.-]*|share)/(video|photo)/([0-9]{8,22})/?", p.path)
            if m:
                return Post("TikTok", m[3], f"https://www.tiktok.com/{m[1]}/{m[2]}/{m[3]}", web)
        else:
            m = re.fullmatch(r"/(?:share/)?(video|note|slides)/([0-9]{8,22})/?", p.path)
            modal = parse_qs(p.query).get("modal_id", [""])[0]
            if m or re.fullmatch(r"[0-9]{8,22}", modal):
                ident = m[2] if m else modal
                kind = "note" if m and m[1] in ("note", "slides") else "video"
                return Post("Douyin", ident, f"https://www.douyin.com/{kind}/{ident}", web)
        short = p.hostname in ("vm.tiktok.com", "vt.tiktok.com", "v.douyin.com") or p.path.startswith("/t/")
        if not short or attempt:
            break
        with web.open(url, PAGES) as (_, url):
            pass
    raise Problem("Liên kết chưa trỏ đến một bài đăng cụ thể.", 422)


def find_item(obj, ident, depth=0):
    if depth > 24:
        return
    if isinstance(obj, dict):
        if str(obj.get("id") or obj.get("aweme_id")) == ident and any(
                key in obj for key in ("video", "images", "imagePost", "image_post_info")):
            return obj
        children = obj.values()
    elif isinstance(obj, list):
        children = obj
    else:
        return
    for child in children:
        item = find_item(child, ident, depth + 1)
        if item:
            return item


def read_item(post):
    url = post.url
    if post.platform == "Douyin":
        url = url.replace("www.douyin.com/", "www.iesdouyin.com/share/") + "/"
    try:
        content = post.web.read_page(url)[0].decode("utf-8", "replace")
    except Problem:
        if post.platform != "Douyin":
            raise
        content = ""
    patterns = (r'<script\b[^>]*\bid=["\x27](?:api-data|__UNIVERSAL_DATA_FOR_REHYDRATION__|SIGI_STATE|RENDER_DATA)["\x27][^>]*>(.*?)</script>',
                r'window\._ROUTER_DATA\s*=\s*(.*?)</script>')
    for pattern in patterns:
        for m in re.finditer(pattern, content, re.I | re.S):
            raw = m[1].strip()
            try:
                data = json.JSONDecoder().raw_decode(unquote(raw) if raw.startswith("%") else raw)[0]
                if isinstance(data, str):
                    data = json.loads(data)
                item = find_item(data, post.id)
                if item:
                    return item
            except (ValueError, RecursionError):
                continue
    if post.platform == "Douyin":
        api = f"https://www.iesdouyin.com/web/api/v2/aweme/slidesinfo/?aweme_ids=%5B{post.id}%5D&request_source=1"
        item = find_item(json.loads(post.web.fetch(api, roots=PAGES, referer=url)[0]), post.id)
        if item:
            return item
    raise Problem("Trang chia sẻ không cung cấp media cho bài đăng này.")


def page_formats(post):
    item = read_item(post)
    post.title = str(item.get("desc") or "")[:600]
    images = (item.get("imagePost") or item.get("image_post_info") or {}).get("images") or item.get("images")
    if images:
        if len(images) > 100:
            raise Problem("Album vượt giới hạn 100 ảnh.", 413)
        album = [links(img.get("imageURL") or img.get("display_image") or img) for img in images]
        if not all(album):
            raise Problem("Nguồn chưa cung cấp đủ tất cả ảnh.")
        post.images = album
        return
    v = item.get("video") or {}

    def add(addr, info, mark, base=False):
        urls = [u for u in links(addr) if not urlsplit(u).path.endswith("/media-video-hvc1/")]
        if not urls:
            return
        a = addr if isinstance(addr, dict) else {}
        tag = str(a.get("url_key") or a.get("UrlKey") or "")
        encoding = re.search(r"_(h264|h265|bytevc1|av1)_\d+p_(\d+)", tag)
        bps = number(info.get("Bitrate"), info.get("bit_rate"), info.get("bitrate"),
                     encoding[2] if encoding else None)
        codec = info.get("CodecType") or info.get("codec_type") or info.get("codecType")
        if not codec and encoding:
            codec = {"bytevc1":"hevc", "h265":"hevc"}.get(encoding[1], encoding[1])
        post.formats.append(Variant(urls, number(a.get("Width"), a.get("width"), info.get("width"), v.get("width") if base else None),
            number(a.get("Height"), a.get("height"), info.get("height"), v.get("height") if base else None),
            bps / 1000 if bps else None, number(info.get("FPS"), info.get("fps")),
            codec,
            number(a.get("DataSize"), a.get("data_size")), "marked" if "/playwm/" in urls[0] else mark))

    for f in v.get("bitrateInfo") or v.get("bit_rate") or []:
        add(f.get("PlayAddr") or f.get("play_addr"), f, "clean")
    for key in ("playAddr", "play_addr", "play_addr_h264", "play_addr_265"):
        add(v.get(key), v, "clean", True)
    for key in ("downloadAddr", "download_addr"):
        add(v.get(key), v, "marked" if post.platform == "TikTok" or v.get("has_watermark") else "unknown", True)
    if post.platform == "Douyin":
        vid = (v.get("play_addr") or {}).get("uri")
        if isinstance(vid, str) and re.fullmatch(r"v[A-Za-z0-9]{12,80}", vid):
            for edge in (2160, 1440, 1080):
                query = urlencode({"video_id": vid, "ratio": f"{edge}p", "line": 0})
                url = "https://www.iesdouyin.com/aweme/v1/play/?" + query
                post.formats.append(Variant([url], source=f"Douyin · yêu cầu {edge}p", requested_edge=edge))


def tikwm_formats(post):
    query = urlencode({"url": post.url, "hd": 1})
    raw, _, _ = Web().fetch("https://www.tikwm.com/api/?" + query,
                            roots=("www.tikwm.com",), limit=1024 * 1024)
    payload = json.loads(raw)
    item = payload.get("data") or {}
    if payload.get("code") != 0 or str(item.get("id")) != post.id:
        return
    # Accept media only on TikTok domains. The label "hdplay" is not a measurement.
    urls = [url for url in links(item.get("hdplay"))
            if belongs(urlsplit(url).hostname, ("tiktok.com", "tiktokcdn.com", "tiktokcdn-us.com",
                                               "tiktokcdn-eu.com", "tiktokv.com"))]
    if urls:
        post.formats.append(Variant(urls, size=number(item.get("hd_size")), source="TikWM · HD",
                                    requested_edge=1080))


class Quiet:
    def debug(self, msg): pass
    def warning(self, msg): pass
    def error(self, msg): pass


class TikTokPublicIE(TikTokIE):
    """Adapt the pinned extractor to TikTok's mobile api-data script."""
    def _get_universal_data(self, webpage, display_id):
        data = super()._get_universal_data(webpage, display_id)
        if not data.get("webapp.video-detail"):
            match = re.search(r'<script[^>]+id="api-data"[^>]*>(.*?)</script>', webpage, re.S)
            if match:
                obj = json.loads(match[1])
                if isinstance(obj, str):
                    obj = json.loads(obj)
                detail = obj.get("videoDetail", {})
                if str(detail.get("itemInfo", {}).get("itemStruct", {}).get("id")) == display_id:
                    data["webapp.video-detail"] = detail
        return data


class RestrictedYDL(YoutubeDL):
    def __init__(self, web):
        self.web = web
        super().__init__({"quiet": True, "logger": Quiet(), "noplaylist": True,
                          "cachedir": False, "extractor_retries": 0}, auto_init=False)

    def urlopen(self, req):
        try:
            url = req if isinstance(req, str) else req.url
            body, url, headers = self.web.read_page(url) if belongs(urlsplit(url).hostname or "", PAGES) else self.web.fetch(url)
            return Response(io.BytesIO(body), url, headers)
        except Problem as exc:
            raise TransportError(str(exc)) from exc


def ydl_formats(post):
    cls = DouyinIE if post.platform == "Douyin" else TikTokPublicIE
    url = post.url.replace("/note/", "/video/").replace("/photo/", "/video/")
    if not cls.suitable(url):
        return
    with RestrictedYDL(post.web) as ydl:
        data = cls(ydl).extract(url)
    post.title = post.title or str(data.get("description") or data.get("title") or "")[:600]
    for f in data.get("formats") or []:
        urls = links(f.get("url"))
        if not urls or f.get("acodec") == "none" or f.get("vcodec") == "none" or f.get("has_drm"):
            continue
        if f.get("protocol") not in (None, "https") or f.get("ext") in ("m3u8", "mp3", "m4a"):
            continue
        label = f"{f.get('format_id', '')} {f.get('format_note', '')}".lower()
        mark = "marked" if "watermark" in label or "/playwm/" in urls[0] else "unknown"
        if mark == "unknown" and ("play" in label or "direct video" in label):
            mark = "clean"
        post.formats.append(Variant(urls, number(f.get("width")), number(f.get("height")),
            number(f.get("tbr"), f.get("vbr")), number(f.get("fps")), f.get("vcodec"),
            number(f.get("filesize"), f.get("filesize_approx")), mark,
            UA))


def analyze(text, hd_lookup=False):
    post = locate(ExtractionWeb(), text)
    engines = [("share-page", page_formats), ("yt-dlp", ydl_formats)]
    if hd_lookup and post.platform == "TikTok" and "/photo/" not in post.url:
        engines.append(("tikwm", tikwm_formats))
    for name, engine in engines:
        before = len(post.formats)
        try:
            engine(post)
        except Problem as exc:
            if exc.status == 413:
                raise
        except (YoutubeDLError, ValueError, TypeError, AttributeError, KeyError, RecursionError):
            pass
        if post.images or len(post.formats) > before:
            post.engines.append(name)
        elif name == "tikwm":
            post.hd_lookup_unavailable = True
        if post.images:
            break
    if not post.images and ("/note/" in post.url or "/photo/" in post.url):
        raise Problem("Nguồn không trả về album ảnh đầy đủ.", 422)
    if not post.images and not post.formats:
        raise Problem("Không lấy được media từ hai bộ phân tích. Kiểm tra bài còn công khai và thử lại.", 422)
    unique = {}
    for f in sorted(post.formats, key=Variant.rank, reverse=True):
        original = unique.setdefault(f.urls[0], f)
        for attr in ("codec", "size", "fps", "bitrate", "width", "height"):
            if not getattr(original, attr):
                setattr(original, attr, getattr(f, attr))
    post.formats = list(unique.values())[:60]
    post.web.page = None
    return post
