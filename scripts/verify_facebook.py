"""Run against a local native server. Requires test-only yt-dlp, FFmpeg and FFprobe on PATH."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile
from urllib.error import HTTPError
from urllib.request import Request, urlopen

from yt_dlp import YoutubeDL

def run(args, **kw):
    return subprocess.run(args, capture_output=True, check=True, timeout=100, **kw).stdout

def frame(path, t):
    return run(["ffmpeg","-v","error","-ss",str(t),"-i",str(path),"-frames:v","1",
                "-vf","scale=32:32,format=gray","-f","rawvideo","-"])

def inspect(path):
    report=json.loads(run(["ffprobe","-v","error","-show_streams","-show_format","-of","json",str(path)]))
    v=next(s for s in report["streams"] if s["codec_type"]=="video")
    a=next((s for s in report["streams"] if s["codec_type"]=="audio"),{})
    return v,a,float(report["format"]["duration"])

def verify(args,row):
    def api(path,body=None,binary=False):
        req=Request(args.base+path,data=json.dumps(body).encode() if body is not None else None,
                    headers={"Authorization":"Bearer "+os.environ["PAHANA_API_KEY"],"Content-Type":"application/json"})
        with urlopen(req,timeout=300) as r:return r.read() if binary else json.load(r)
    post=api("/api/analyze",{"text":row["url"]})
    key=post["id"]
    assert post["platform"]=="Facebook" and post["post_id"].isdigit()
    variants=api(f"/api/posts/{key}/qualities")
    assert variants==post["qualities"] and api(f"/api/posts/{key}")["post_id"]==post["post_id"]
    with tempfile.TemporaryDirectory(prefix="pahana-fb-verify-") as tmp:
        meta=api(f"/api/posts/{key}/prepare",{"quality":"best"})
        dst=Path(tmp)/"delivered.mp4"
        dst.write_bytes(api(meta["download_path"],binary=True))
        assert dst.stat().st_size==meta["bytes"]
        video,audio,duration=inspect(dst)
        assert (video["width"],video["height"])==(meta["width"],meta["height"])
        if post["duration"]:
            assert abs(duration-post["duration"])<max(1.0,duration*.015)
        # Decode frames and actual audio samples, not just container stream headers.
        times=[min(1.0,duration*.12),duration*.38,duration*.71]
        frames=[frame(dst,t) for t in times]
        assert all(len(f)==1024 for f in frames)
        if audio:
            assert run(["ffmpeg","-v","error","-ss",str(times[0]),"-i",str(dst),"-t","0.5",
                        "-map","0:a:0","-ar","8000","-ac","1","-f","s16le","-"])
        row.update(id=post["post_id"],title=post["title"][:180],engines=post["engines"],variants=len(variants),
                   width=video["width"],height=video["height"],audio=audio.get("codec_name"),
                   codec=video["codec_name"],duration=duration,size=meta["bytes"],method=meta["method"],
                   thumbnail=bool(post.get("thumbnail")),source=meta["quality_id"])
        if args.compare:
            # Independently resolve the same ID and decode a second rendition for content identity.
            with YoutubeDL({"quiet":True,"no_warnings":True,"socket_timeout":15,"retries":0,
                            "noplaylist":True,"cachedir":False}) as y:
                witness=y.extract_info(post["source"],download=False)
                assert witness["id"]==post["post_id"]
                candidates=[f for f in witness["formats"] if f.get("format_id") in ("sd","hd")]
                if not candidates: raise ValueError("No independent progressive reference for visual comparison")
                witness_url=candidates[0]["url"]
                # yt-dlp keeps the reference's session-specific CDN headers/cookies.
                from yt_dlp.networking import Request as YRequest
                ref=Path(tmp)/"reference.mp4"
                with y.urlopen(YRequest(witness_url,headers=candidates[0].get("http_headers") or {})) as res,ref.open("wb") as f:
                    total=0
                    while chunk:=res.read(131072):
                        total+=len(chunk)
                        if total>256*1024**2:raise ValueError("Reference exceeds size limit")
                        f.write(chunk)
                errors=[]
                for t,got in zip(times,frames):
                    expected=frame(ref,t)
                    if len(expected)!=len(got):raise ValueError("Reference frame missing")
                    errors.append(round(sum(abs(a-b) for a,b in zip(got,expected))/len(got),2))
                row["gray_frame_mae"]=errors
                assert sum(errors)/len(errors)<25, "Frame content differs; manual review required"
                _,ref_audio,_=inspect(ref)
                if ref_audio and not audio:raise ValueError("Output lost source audio")
        row["result"]="pass"

def main():
    p=argparse.ArgumentParser()
    p.add_argument("cases",type=Path,help="JSON list with url, file, license and commons source")
    p.add_argument("report",type=Path,help="Newline-delimited JSON results")
    p.add_argument("--base",default="http://127.0.0.1:8787")
    p.add_argument("--compare",action="store_true",help="Independently resolve, download and compare three frames")
    args=p.parse_args()
    failures=0
    for num,case in enumerate(json.loads(args.cases.read_text(encoding="utf-8")),1):
        row=dict(case)
        try:verify(args,row)
        except HTTPError as e:
            row.update(result="fail",error=f"HTTP {e.code}: "+e.read().decode(errors="replace")[:240])
        except Exception as e:
            # Exception messages from an external extractor may contain signed media URLs.
            row.update(result="fail",error=(str(e)[:240] if isinstance(e,(ValueError,AssertionError)) else type(e).__name__))
        with args.report.open("a",encoding="utf-8") as log:log.write(json.dumps(row,ensure_ascii=False)+"\n")
        print(num,row["result"],row.get("id",""),row.get("gray_frame_mae"),row.get("error",""),flush=True)
        failures += row["result"]!="pass"
    if failures:
        raise SystemExit(f"{failures} Facebook cases failed")

if __name__=="__main__":main()
