import asyncio
import hmac
import os
import secrets
import shutil
import tempfile
import threading
import time
from collections import OrderedDict, deque
from contextlib import asynccontextmanager, contextmanager, suppress
from pathlib import Path
from typing import Literal

from fastapi import Depends, FastAPI, Request
from fastapi.exceptions import RequestValidationError
from fastapi.responses import FileResponse, JSONResponse
from fastapi.staticfiles import StaticFiles
from pydantic import BaseModel, ConfigDict, Field

from .extract import analyze
from .media import media_tool, prepare, shortcut_archive
from .network import Problem

STATIC = Path(__file__).parent / "web"
TTL = 600
lock = threading.RLock()
posts, files, hits = OrderedDict(), {}, OrderedDict()
heavy = threading.BoundedSemaphore(2)
disk = threading.BoundedSemaphore(4)


def discard(product):
    shutil.rmtree(product.path.parent, ignore_errors=True)
    disk.release()


def purge():
    now = time.monotonic()
    with lock:
        for store in (posts, files):
            for key, (until, value) in list(store.items()):
                if until <= now:
                    store.pop(key)
                    if store is files:
                        discard(value)


async def cleaner():
    while True:
        await asyncio.sleep(15)
        await asyncio.to_thread(purge)


@asynccontextmanager
async def life(app):
    token = os.environ.get("PAHANA_API_KEY", "")
    if len(token) < 32 or not token.isascii() or not token.isprintable() or token.strip() != token:
        raise RuntimeError("Set PAHANA_API_KEY to a random ASCII secret of at least 32 characters.")
    if not all(media_tool(tool) for tool in ("ffmpeg", "ffprobe")):
        raise RuntimeError("Install ffmpeg and ffprobe and add both to PATH.")
    app.state.key = token.encode()
    with tempfile.TemporaryDirectory(prefix="pahana-session-") as root:
        app.state.root = root
        timer = asyncio.create_task(cleaner())
        try:
            yield
        finally:
            timer.cancel()
            with suppress(asyncio.CancelledError):
                await timer
            with lock:
                for _, product in files.values():
                    discard(product)
                files.clear()
                posts.clear()
                hits.clear()


app = FastAPI(title="PAHANA", lifespan=life, docs_url=None, redoc_url=None, openapi_url=None)


@app.exception_handler(Problem)
async def problem(request, exc):
    return JSONResponse({"error": str(exc)}, status_code=exc.status,
                        headers={"Retry-After":"15"} if exc.status == 429 else {})


@app.exception_handler(RequestValidationError)
async def bad_input(request, exc):
    return JSONResponse({"error":"Dữ liệu gửi lên không hợp lệ."}, status_code=422)


@app.middleware("http")
async def guard(request: Request, call_next):
    if request.url.path.startswith("/api/"):
        client = request.client.host if request.client else "local"
        now = time.monotonic()
        with lock:
            bucket = hits.setdefault(client, deque())
            hits.move_to_end(client)
            while len(hits) > 2048:
                hits.popitem(last=False)
            while bucket and bucket[0] <= now - 60:
                bucket.popleft()
            if len(bucket) >= 240:
                return JSONResponse({"error":"Quá nhiều yêu cầu. Thử lại sau một phút."}, 429,
                                    headers={"Retry-After":"60"})
            bucket.append(now)
        supplied = request.headers.get("Authorization", "").encode("utf-8")
        if not hmac.compare_digest(supplied, b"Bearer " + request.app.state.key):
            return JSONResponse({"error":"Khóa API không hợp lệ."}, 401, headers={"WWW-Authenticate":"Bearer"})
        if request.method == "POST":
            size = 0
            chunks = []
            async for part in request.stream():
                size += len(part)
                if size > 16384:
                    return JSONResponse({"error":"Yêu cầu quá lớn."}, 413)
                chunks.append(part)
            request._body = b"".join(chunks)
    response = await call_next(request)
    response.headers["Cache-Control"] = "no-store"
    response.headers["Referrer-Policy"] = "no-referrer"
    response.headers["X-Content-Type-Options"] = "nosniff"
    response.headers["Content-Security-Policy"] = ("default-src 'self'; script-src 'self'; style-src 'self'; "
        "img-src 'self' blob:; media-src 'self' blob:; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'")
    return response


class AnalyzeBody(BaseModel):
    model_config = ConfigDict(extra="forbid")
    text: str = Field(min_length=1, max_length=4096)
    hd_lookup: bool = False


class ShortcutBody(AnalyzeBody):
    quality: Literal["1080plus", "best"] = "1080plus"


class Selection(BaseModel):
    model_config = ConfigDict(extra="forbid")
    quality: str = Field("best", pattern=r"^(1080plus|best|[0-9]{1,2})$")
    image_index: int | None = Field(None, ge=0, lt=100)


def slot():
    if not heavy.acquire(blocking=False):
        raise Problem("Máy chủ đang xử lý hai tác vụ. Thử lại sau.", 429)
    try:
        yield
    finally:
        heavy.release()


def get_post(key):
    purge()
    with lock:
        obj = posts.get(key)
    if not obj:
        raise Problem("Phiên phân tích đã hết hạn. Hãy phân tích lại.", 410)
    return obj[1]


@app.get("/health")
def health():
    return {"status":"ok"}


@app.post("/api/analyze", dependencies=[Depends(slot)])
def create(body: AnalyzeBody):
    post = analyze(body.text, body.hd_lookup)
    key = secrets.token_urlsafe(18)
    purge()
    with lock:
        posts[key] = (time.monotonic() + TTL, post)
        while len(posts) > 64:
            posts.popitem(last=False)
    return dict(id=key, expires_in=TTL, **post.info())


@app.get("/api/posts/{key}")
def info(key: str):
    return get_post(key).info()


@app.get("/api/posts/{key}/qualities")
def qualities(key: str):
    return get_post(key).info()["qualities"]


@contextmanager
def reserve_folder():
    if not disk.acquire(blocking=False):
        raise Problem("Bộ nhớ tạm đang đầy. Tải các file đã chuẩn bị hoặc đợi hết hạn.", 429)
    folder = None
    try:
        folder = Path(tempfile.mkdtemp(dir=app.state.root))
        yield folder
    except BaseException:
        if folder:
            shutil.rmtree(folder, ignore_errors=True)
        disk.release()
        raise


@app.post("/api/posts/{key}/prepare", dependencies=[Depends(slot)])
def materialize(key: str, body: Selection):
    post = get_post(key)
    with reserve_folder() as folder:
        product = prepare(post, body.quality, body.image_index, folder)
        file_key = secrets.token_urlsafe(24)
        result = dict(download_path="/api/files/" + file_key, name=product.path.name,
                      bytes=product.path.stat().st_size, mime=product.mime, expires_in=TTL, **product.info)
        with lock:
            files[file_key] = (time.monotonic() + TTL, product)
        return result


class Download(FileResponse):
    def __init__(self, product):
        self.product = product
        super().__init__(product.path, filename=product.path.name, media_type=product.mime,
                         headers={"Accept-Ranges": "none"})

    async def __call__(self, scope, receive, send):
        try:
            await super().__call__(scope, receive, send)
        finally:
            discard(self.product)


@app.get("/api/files/{key}")
def download(key: str, request: Request):
    if request.headers.get("Range"):
        raise Problem("Hãy tải toàn bộ file trong một yêu cầu.", 416)
    purge()
    with lock:
        row = files.pop(key, None)
    if not row:
        raise Problem("File đã được lấy hoặc hết hạn. Hãy chuẩn bị file mới.", 410)
    return Download(row[1])


@app.post("/api/shortcut", dependencies=[Depends(slot)])
def shortcut(body: ShortcutBody):
    post = analyze(body.text, body.hd_lookup)
    with reserve_folder() as folder:
        return Download(shortcut_archive(post, folder, body.quality))


app.mount("/", StaticFiles(directory=STATIC, html=True), name="web")
