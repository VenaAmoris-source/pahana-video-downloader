# PAHANA Video Downloader

Tải video Facebook, video và album ảnh TikTok/Douyin bằng **`dist/PAHANA.exe`** cho Windows x64. Giao diện web và bộ phân tích Facebook nằm trong EXE Rust. Facebook dùng trang và CDN của nền tảng, không cần API bên thứ ba.

## Khôi phục trên máy Windows x64 mới

Đăng nhập Git bằng tài khoản có quyền đọc repository riêng tư. Chạy từ thư mục muốn đặt mã nguồn.

```powershell
git clone https://github.com/VenaAmoris-source/pahana-video-downloader.git
cd pahana-video-downloader
```

**Bản Windows chính.** Cài Rust/Cargo 1.100.1 với toolchain x86_64-pc-windows-gnu và linker MinGW-w64 tương ứng, hoặc giải nén riêng thư mục `.tools/rust-native` từ kho sao lưu vào đúng vị trí trong checkout để dùng bộ compiler/linker đã kiểm thử. Build cần PowerShell, Windows x64 và thư mục tạm có quyền ghi. Cargo.lock ghi đầy đủ phụ thuộc Rust. Web được nhúng lúc build, không cần trình biên dịch JavaScript.

```powershell
.\scripts\build-portable.ps1
.\dist\PAHANA.exe
```

**Dịch vụ dùng khóa cố định.** Dừng bản desktop bằng Ctrl+C. Đặt lại `.env` ở gốc checkout trước khi chạy để giữ khóa của iPhone. Khi cài mới, `.\scripts\init.ps1` tạo khóa ngẫu nhiên. Cập nhật Bearer trong phím tắt nếu đổi khóa. Xem tên biến trong `.env.example`. Chạy `.\scripts\start-local.ps1`, rồi chạy `Invoke-RestMethod http://127.0.0.1:8787/health` từ cửa sổ PowerShell thứ hai. Kết quả mong đợi là `status = ok`.

**Backend Python.** Cài CPython 3.12 x64. Thêm thư mục chứa ffmpeg và ffprobe vào PATH (bản sao lưu có `.tools/ffmpeg-9.1-essentials_build/bin`). Tạo venv mới vì venv trên máy cũ chứa đường dẫn tuyệt đối.

```powershell
py -3.12 -m venv .venv
.\.venv\Scripts\python -m pip install -r requirements.txt -c requirements-windows.lock
.\.venv\Scripts\python -m unittest discover -s tests
.\.venv\Scripts\python desktop.py
```

**Triển khai Linux.** Cài Docker Engine với Compose, đặt `.env` có `PAHANA_API_KEY` tại gốc checkout, giới hạn quyền đọc bằng `chmod 600 .env`. Nếu chưa có khóa, tạo bằng `openssl rand -hex 36` trong terminal riêng và điền vào tệp. Chạy `docker compose config --quiet`, `docker compose up -d --build`, rồi `curl --fail http://127.0.0.1:8787/health`. Điều chỉnh URL nếu đổi cổng. Container dùng một worker và /tmp tối đa 1536 MiB. Dùng `docker compose down` để dừng.

**Dữ liệu riêng.** Lấy `project-original.7z` và mật khẩu từ hai vị trí lưu riêng. Dùng 7-Zip → Test rồi giải nén vào thư mục riêng tư trống. Chép `.env` vào gốc checkout. Lấy bộ Rust/FFmpeg, fixture, nghiên cứu hoặc hai EXE gốc trong `dist/` khi cần. Giữ mã nguồn tại commit muốn phục hồi. [Danh mục dữ liệu và hiện trạng bàn giao](HANDOFF.md)

## Dùng trên PC

1. Chép `PAHANA.exe` sang máy Windows 10/11 x64 và nhấp đúp. Trình duyệt mặc định sẽ mở trang local với khóa phiên đã cấp cho tab.
2. Dán link hoặc văn bản chia sẻ. Với TikTok, có thể bật **Tìm thêm nguồn HD** để gửi link bài công khai tới TikWM. Tùy chọn này mặc định tắt.
3. Nhấn **Phân tích**, chọn chất lượng rồi xem trước hoặc tải. Với album, chọn từng ảnh hoặc ZIP. Giữ cửa sổ PAHANA mở trong lúc sử dụng. Nhấn **Ctrl+C** để dừng và dọn phiên.

EXE chạy trực tiếp, chỉ cần kết nối Internet khi lấy bài. Bản desktop dùng loopback, ưu tiên cổng 8787 và chọn cổng trống nếu đã có ứng dụng khác dùng. Chạy `.\PAHANA.exe --no-browser` để tự mở liên kết phiên được in ra. Windows cần có WinHTTP, Media Foundation và Windows Imaging Component. Các bản Windows N/Server thiếu thành phần media hoặc máy thiếu decoder cho codec nguồn có thể báo lỗi khi xử lý một số file.

## Dùng từ iPhone

Phím tắt hiện có dùng tiếp được nếu địa chỉ và khóa máy chủ giữ nguyên. Với dự án này trên PC, dùng PowerShell sau, thay địa chỉ ví dụ bằng **IPv4 LAN thực của PC**.

```powershell
.\scripts\start-local.ps1 -BindAddress 192.168.1.20 -Port 8788
```

Script chạy EXE Rust và đọc khóa từ `.env`, tự tạo nếu chưa có. Nếu chỉ mang EXE sang máy khác, đặt biến môi trường `PAHANA_API_KEY` thành khóa ngẫu nhiên dài ít nhất 32 ký tự ASCII mà bạn dùng trong phím tắt, rồi chạy `.\PAHANA.exe --service --bind 192.168.1.20 --port 8788`. Trên iPhone cùng Wi-Fi, mở `http://192.168.1.20:8788/health` để kiểm kết nối. Nếu cần cấu hình firewall, giới hạn cổng trong subnet LAN tin cậy. Dùng HTTPS khi đi qua mạng ngoài. [Cài phím tắt trong 3 tác vụ](SHORTCUTS.md#cài-nhanh-bằng-3-tác-vụ)

## Nguồn tải và chất lượng

**Facebook.** Dán Reel, Watch, video trên Fanpage, `fb.watch`, `facebook.com/share/r/` hoặc `facebook.com/share/v/`. Ứng dụng tìm video theo ID và hiển thị tiêu đề, thumbnail, thời lượng cùng các nguồn có sẵn. Mặc định **Tốt nhất có thể truy cập** chọn theo kích thước thực, rồi bitrate và FPS. Khi hình và tiếng tách riêng, máy chủ ghép chúng vào MP4. Web hiển thị tiến độ từng luồng, số byte đã nhận, tốc độ và tổng dung lượng nếu CDN cung cấp. Khả năng phát AV1/VP9 trên thiết bị đích phụ thuộc codec của thiết bị. Bài riêng tư, bài bị xóa, livestream và nguồn chỉ cung cấp playlist phân đoạn không thuộc phạm vi VOD công khai đã kiểm. Phần Facebook này có trong bản Rust Windows; Docker/Python cũ vẫn phục vụ TikTok và Douyin.

Chế độ **Tối thiểu 1080p** dùng Media Foundation đo cạnh ngắn của video tải về. PAHANA chọn bản đủ ngưỡng có kích thước lớn nhất đã đo trong thời hạn xử lý. Các bản có cùng kích thước được so theo thông tin watermark, bitrate và FPS. Bài chỉ có nguồn thấp hơn sẽ báo mức đo được. Muốn lấy bản đó, chọn **Tốt nhất có thể truy cập** hoặc một nguồn cụ thể. Kích thước 1080 × 1920 và 1920 × 1080 đều đạt. Nhãn HD của nhà cung cấp không quyết định kết quả. Độ phân giải đóng góp vào chất lượng cùng với bitrate và codec; file tải về là bản nền tảng phân phối.

Rust đọc dữ liệu nhúng của trang chia sẻ, thử đường chia sẻ TikTok và API metadata Douyin khi trang thiếu dữ liệu. Với Douyin, các yêu cầu 1080p/1440p/2160p có thể trả cùng một luồng. Với TikWM đã bật, ứng dụng đối chiếu ID bài và chỉ nhận URL media trên miền CDN TikTok được phép. Bài riêng tư, hết hạn, yêu cầu đăng nhập hoặc thay đổi schema có thể báo lỗi. Mỗi bộ phân tích chỉ tìm được các nguồn truy cập được tại thời điểm tải.

MP4 tương thích được giữ nguyên byte. Khi cần, hệ thống dùng Media Foundation để remux hoặc chuyển stream cần thiết sang H.264/AAC. Ảnh JPEG/PNG tương thích được giữ nguyên, ảnh định dạng khác dùng decoder Windows và xuất PNG. Nếu nguồn đưa nhiều lựa chọn cho cùng ảnh, ứng dụng ưu tiên JPEG/PNG và thử mirror khi đọc lỗi. ZIP giữ thứ tự slide. Album tối đa 100 ảnh, mỗi ảnh nguồn 24 MiB, mỗi video/ZIP 256 MiB.

## API, xác thực và file tạm

Gửi header `Authorization: Bearer <khóa>` cho mọi request `/api/*`. POST dùng JSON. Desktop sinh khóa mới khi khởi động. Khi dùng khóa cố định ở loopback, chạy `.\scripts\start-local.ps1` hoặc đặt biến môi trường rồi chạy `PAHANA.exe --service --port 8787`.

| Phương thức | Đường dẫn | Kết quả |
|---|---|---|
| GET | `/health` | Trạng thái tiến trình |
| POST | `/api/analyze` | Body `{"text":"<đoạn chia sẻ>","hd_lookup":false}`. Trả ID phiên, thông tin bài, ảnh, chất lượng và bộ phân tích |
| GET | `/api/posts/{id}` | Metadata bài |
| GET | `/api/posts/{id}/qualities` | Độ phân giải, bitrate, FPS, codec, kích thước nếu nguồn cung cấp |
| GET | `/api/posts/{id}/thumbnail` | Ảnh đại diện Facebook cùng origin, có xác thực, nếu có |
| GET | `/api/posts/{id}/progress` | Trạng thái truyền video/audio hoặc ghép của phiên Facebook đang tải; trả null khi rảnh |
| POST | `/api/posts/{id}/prepare` | `{"quality":"1080plus"}`, `{"quality":"best"}`, hoặc ID nguồn dạng chuỗi. Dùng `{}` cho ZIP album, `{"image_index":0}` cho ảnh đầu. Trả metadata đã đo và `download_path` |
| GET | giá trị `download_path` | File nhị phân, một lần tải trọn file |
| POST | `/api/shortcut` | Body như analyze, có thể thêm `"quality":"best"`. Mặc định video 1080+, ZIP phẳng cho Shortcuts |

Máy chủ giới hạn 240 request/phút theo IP kết nối, hai tác vụ nặng đồng thời, bốn file tải đang xử lý/chờ nhận. Phiên và file chờ hết hạn sau 10 phút. Tệp được dọn sau khi gửi, khi lỗi, khi hết hạn hoặc khi dừng bình thường. Tắt cưỡng bức có thể để lại thư mục phiên trong TEMP. Outbound chỉ dùng HTTPS, kiểm từng chuyển hướng và DNS, ghim IP công cộng đã kiểm vào WinHTTP và xác minh TLS theo hostname. API trả 401 khi sai khóa, 410 khi hết phiên/file, 413 khi vượt giới hạn, 422 cho input/độ phân giải không phù hợp, 429 khi quá tải.

## Build và kiểm thử

Mã nguồn native ở [native/src](native/src). Dùng toolchain Rust x64 cho Windows (đã build bằng Rust 1.100.1 GNU). Cargo.lock chỉ có package `pahana`. Khi máy đã có toolchain, chạy từ thư mục dự án:

```powershell
.\scripts\build-portable.ps1
```

Script chạy test, build `--release --locked --offline` và chép kết quả vào `dist/PAHANA.exe`. Trên workspace hiện tại, script tự nhận toolchain riêng trong `.tools/rust-native`. FFprobe/FFmpeg và Pillow được dùng ở **máy kiểm thử** để đối chiếu file cuối và tạo fixture codec từ video thật. Để lặp lại, có thể dùng `scripts/verify_live.py` với `--base`, khóa API trong môi trường và danh sách URL. Với Cargo, FFmpeg và FFprobe trong PATH, chạy `.\scripts\test-native-codecs.ps1 -Video <file-H264-AAC-thật>` để kiểm remux, transcode và PNG. [Kết quả đo và giới hạn đã kiểm](HANDOFF.md) · [Checklist](CHECKLIST.md)

## Triển khai và bản trước

Windows EXE sử dụng DLL media của Windows. Cấu hình Docker Linux trong dự án vẫn chạy backend Python trước đây. Trên máy có Docker Engine, dùng `.\scripts\init.ps1`, `docker compose config --quiet`, `docker compose up -d --build`; đặt `PAHANA_PORT` vào `.env` nếu cổng 8787 đang dùng. Bản sao lưu riêng giữ bản portable Python tại `dist/PAHANA-python.exe`.

Cloudflare Tunnel có cấu hình mẫu cho origin local và Host header tương ứng; chạy EXE chế độ `--service` khi cần khóa cố định. Mẫu chỉ có tác dụng khi người vận hành điền thông tin và chủ động triển khai. [Cấu hình mẫu](deploy/cloudflared.example.yml) · [Đánh giá các dự án nguồn mở](RESEARCH.md)
