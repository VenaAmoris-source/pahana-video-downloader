from pathlib import Path
import ssl
import sys

from PyInstaller.utils.hooks import copy_metadata

project = Path(SPECPATH).parent
ffmpeg = project / ".tools" / "ffmpeg-9.1-essentials_build"
data = [(str(project / "app" / "web"), "app/web"),
        (str(ffmpeg / "LICENSE"), "licenses/ffmpeg"),
        (str(ffmpeg / "README.txt"), "licenses/ffmpeg"),
        (str(Path(sys.base_prefix) / "LICENSE.txt"), "licenses/python")]
# The desktop build of CPython reads this PEM beside its frozen ssl.py.
ssl_policy = Path(ssl.__file__).with_name("codex-rejected-cas.pem")
if ssl_policy.is_file():
    data.append((str(ssl_policy), "."))
for package in ("fastapi", "uvicorn", "yt-dlp", "pillow", "urllib3", "certifi"):
    data.extend(copy_metadata(package, recursive=True))
analysis = Analysis(
    [str(project / "desktop.py")], pathex=[str(project)],
    binaries=[(str(ffmpeg / "bin" / exe), "media-bin") for exe in ("ffmpeg.exe", "ffprobe.exe")],
    datas=data,
    hiddenimports=["uvicorn.loops.asyncio", "uvicorn.protocols.http.h11_impl", "uvicorn.lifespan.on",
                   "anyio._backends._asyncio"],
)
archive = PYZ(analysis.pure)
exe = EXE(archive, analysis.scripts, analysis.binaries, analysis.datas, [],
          name="PAHANA", console=True, upx=False)
