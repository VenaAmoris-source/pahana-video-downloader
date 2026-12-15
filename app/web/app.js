"use strict";
const $ = id => document.getElementById(id);
let key = "", post, cached, busy = false;
if (location.hostname === "127.0.0.1") {
  const session = new URLSearchParams(location.hash.slice(1)).get("pahana-session");
  if (session && /^[A-Za-z0-9_-]{48}$/.test(session)) {
    key = session;
    history.replaceState(null, "", location.pathname + location.search);
    try { sessionStorage.setItem("pahana.desktop", session); } catch {}
  } else {
    try { key = sessionStorage.getItem("pahana.desktop") || ""; } catch {}
  }
}
const statusText = text => { $("status").textContent = text; };
const mb = bytes => (bytes / 1048576).toLocaleString("vi-VN", {maximumFractionDigits:2}) + " MiB";
async function api(path, body, binary=false) {
  const headers = {Authorization:"Bearer " + key};
  const opts = {headers, cache:"no-store"};
  if (body !== undefined) {
    opts.method="POST";
    opts.body=JSON.stringify(body);
    headers["Content-Type"]="application/json";
  }
  const response = await fetch(path, opts);
  if (!response.ok) {
    if (response.status === 401) $("config").showModal();
    throw Error((await response.json().catch(()=>({}))).error || "Máy chủ trả về lỗi " + response.status);
  }
  return binary ? response.blob() : response.json();
}
function clearMedia() {
  $("player").replaceChildren(); $("saved").replaceChildren();
  if (cached) URL.revokeObjectURL(cached.url);
  cached = null;
}
function option(value,text) { $("quality").add(new Option(text,value)); }
function present(p) {
  clearMedia(); post=p; $("title").textContent=p.title || p.post_id;
  const thumb=$("thumbnail");
  thumb.hidden=true;
  if(thumb.src.startsWith("blob:")) URL.revokeObjectURL(thumb.src);
  thumb.removeAttribute("src");
  if(p.platform==="Facebook" && p.thumbnail) {
    api("/api/posts/"+p.id+"/thumbnail",undefined,true).then(blob=>{
      if(post===p){thumb.src=URL.createObjectURL(blob);thumb.hidden=false;}
    }).catch(()=>{});
  }
  $("platform").textContent=p.platform + "  /  " + (p.kind==="album" ? p.images+" ảnh" : p.qualities.length+" nguồn video");
  $("quality").replaceChildren();
  if(p.duration) $("platform").textContent+=" · "+Math.floor(p.duration/60)+":"+String(Math.floor(p.duration)%60).padStart(2,"0");
  $("qlabel").textContent=p.kind==="album" ? "Ảnh cần tải" : "Chất lượng";
  if (p.kind==="album") {
    option("all","Toàn bộ album (.zip)");
    for (let i=0;i<p.images;i++) option(String(i),"Ảnh "+(i+1));
  } else {
    option("1080plus","Tối thiểu 1080p · đo trên file tải");
    option("best","Tốt nhất có thể truy cập");
    if(p.platform==="Facebook") $("quality").value="best";
    const wm={clean:"Nguồn phát",marked:"Watermark",unknown:"Chưa rõ watermark"};
    for (const q of p.qualities) {
      const parts=[q.width && q.height ? q.width+" × "+q.height : "Nguồn "+(Number(q.id)+1),
        q.source,q.bitrate_kbps && Math.round(q.bitrate_kbps)+" kb/s",q.fps && q.fps+" FPS",q.codec,q.bytes && mb(q.bytes),wm[q.watermark]];
      option(q.id,parts.filter(Boolean).join(" · "));
    }
  }
  $("result").hidden=false;
}
async function run(fn) {
  if (busy) return;
  busy=true;
  for (const id of ["analyze","quality","save","preview","link","settings","hdlookup"]) $(id).disabled=true;
  try { await fn(); } catch(e) {statusText(e.message);}
  finally {busy=false; for (const id of ["analyze","quality","save","preview","link","settings","hdlookup"]) $(id).disabled=false;}
}
$("settings").onclick=()=>$("config").showModal();
$("cancel").onclick=()=>$("config").close();
$("keyform").onsubmit=e=>{e.preventDefault(); key=$("key").value.trim(); $("key").value=""; $("config").close(); statusText("Đã áp dụng khóa cho trang này.");};
$("form").onsubmit=e=>{e.preventDefault(); if(!key){$("config").showModal();return;}
  run(async()=>{clearMedia(); $("result").hidden=true; post=null; statusText("Đang phân tích bài đăng…");
    present(await api("/api/analyze",{text:$("link").value,hd_lookup:$("hdlookup").checked}));
    statusText(post.hd_lookup_unavailable ? "TikWM chưa trả về nguồn HD dùng được. Vẫn có thể thử các nguồn của nền tảng." : "");});
};
$("hdlookup").onchange=()=>{clearMedia(); post=null; $("result").hidden=true; statusText("Bấm Phân tích để cập nhật danh sách nguồn.");};
$("quality").onchange=()=>{clearMedia();statusText("");};
async function media(preview) {
  let choice=$("quality").value;
  if (preview && post.kind==="album" && choice==="all") choice="0";
  if (cached && cached.choice===choice) return cached;
  clearMedia(); statusText(choice==="1080plus" ? "Đang tải và đo các nguồn để chọn bản đạt 1080p trở lên…" : "Đang lấy file và kiểm tra chất lượng…");
  const selection=post.kind==="video" ? {quality:choice} : choice==="all" ? {} : {image_index:Number(choice)};
  const meta=await prepareFile(post,selection);
  const blob=await api(meta.download_path,undefined,true);
  if (blob.size!==meta.bytes) throw Error("File nhận được chưa đủ dung lượng. Hãy thử lại.");
  cached={choice,meta,url:URL.createObjectURL(blob)};
  return cached;
}
async function prepareFile(p,selection){
  const base="/api/posts/"+p.id;
  if(p.platform!=="Facebook") return api(base+"/prepare",selection);
  const bar=$("transfer");
  bar.hidden=false;bar.removeAttribute("value");
  let active=true,timer;
  async function poll(){
    try {
      const x=await api(base+"/progress");
      if(active && x){
        if(x.stage==="mux"){bar.removeAttribute("value");statusText("Đang ghép hình và âm thanh…");}
        else {
          const label=x.stage==="audio"?"Đang tải âm thanh":"Đang tải video";
          if(x.total){bar.max=x.total;bar.value=x.bytes;}else{bar.removeAttribute("value");}
          statusText(label+" · "+mb(x.bytes)+(x.total?" / "+mb(x.total):"")+" · "+mb(x.bytes_per_second)+"/s");
        }
      }
    } catch {} finally {if(active)timer=setTimeout(poll,750);}
  }
  timer=setTimeout(poll,150);
  try{return await api(base+"/prepare",selection);}
  finally{active=false;clearTimeout(timer);bar.hidden=true;}
}
function describe(m){return [m.width && m.width+" × "+m.height,m.codec,m.fps && m.fps+" FPS",mb(m.bytes)].filter(Boolean).join(" · ");}
$("preview").onclick=()=>run(async()=>{
  const {url,meta}=await media(true);
  const el=document.createElement(post.kind==="video" ? "video":"img");
  if(post.kind==="video"){el.controls=true;el.playsInline=true;}else el.alt="Ảnh "+(meta.index+1);
  el.src=url; $("player").replaceChildren(el); statusText(describe(meta));
});
$("save").onclick=()=>run(async()=>{
  const {url,meta}=await media(false);
  const a=document.createElement("a"); a.href=url; a.download=meta.name; a.className="download"; a.textContent="Lưu "+meta.name;
  $("saved").replaceChildren(a); a.click(); statusText(describe(meta));
});
window.addEventListener("pagehide",clearMedia);
