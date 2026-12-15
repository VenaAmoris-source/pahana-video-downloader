"""Run against a live PAHANA instance. Download real files and independently verify."""
import argparse
import io
import json
import os
import subprocess
import tempfile
import zipfile
from pathlib import Path
from urllib.request import Request, urlopen

from PIL import Image


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("links", nargs="+")
    parser.add_argument("--base", default="http://127.0.0.1:8787")
    args = parser.parse_args()
    token = os.environ["PAHANA_API_KEY"]

    def api(path, payload=None, binary=False):
        body = json.dumps(payload).encode() if payload is not None else None
        req = Request(args.base.rstrip("/") + path, data=body,
                      headers={"Authorization":"Bearer " + token, "Content-Type":"application/json"})
        with urlopen(req, timeout=300) as response:
            return response.read() if binary else json.load(response)

    for link in args.links:
        p = api("/api/analyze", {"text":link})
        base = "/api/posts/" + p["id"]
        assert api(base)["post_id"] == p["post_id"]
        assert api(base + "/qualities") == p["qualities"]
        m = api(base + "/prepare", {})
        with tempfile.TemporaryDirectory(prefix="pahana-check-") as temp:
            path = Path(temp) / Path(m["name"]).name
            path.write_bytes(api(m["download_path"], binary=True))
            assert path.stat().st_size == m["bytes"]
            if p["kind"] == "video":
                cmd = ["ffprobe", "-v", "error", "-show_streams", "-show_format", "-of", "json", str(path)]
                raw = json.loads(subprocess.check_output(cmd, timeout=30))
                v = next(s for s in raw["streams"] if s["codec_type"] == "video")
                assert (v["width"],v["height"],v["codec_name"]) == (m["width"],m["height"],m["codec"])
                assert int(raw["format"]["size"]) == m["bytes"]
            else:
                with zipfile.ZipFile(path) as z:
                    assert len(z.namelist()) == p["images"] and z.testzip() is None
                    for index, name in enumerate(z.namelist(), 1):
                        assert Path(name).stem.endswith(f"-{index:03}")
                        with Image.open(io.BytesIO(z.read(name))) as img:
                            img.load()
                first = api(base + "/prepare", {"image_index":0})
                with Image.open(io.BytesIO(api(first["download_path"], binary=True))) as img:
                    img.load()
                    assert img.size == (first["width"], first["height"])
        print(json.dumps({**{k:v for k,v in m.items() if k != "download_path"},
                          "engines":p["engines"],"variants":len(p["qualities"])}, ensure_ascii=True), flush=True)


if __name__ == "__main__":
    main()
