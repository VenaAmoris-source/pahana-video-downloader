# PAHANA Video Downloader · Bàn giao cho phiên tiếp theo

## Mốc sao lưu ngày 15/12/2026

Thư mục ban đầu có 7.510 tệp và chưa có repository Git. Snapshot Git đầu tiên lưu mã Rust/Python, web, cấu hình mẫu, lockfile, script, kiểm thử và tài liệu. Đã kiểm tra toàn kho 7-Zip mã hóa AES-256 cả tên tệp, giải nén độc lập, đối chiếu đường dẫn và kích thước của tất cả tệp, và so từng byte của `.env`.

| Dữ liệu ngoài Git | Cách khôi phục |
|---|---|
| `.env` | Lấy từ gốc kho 7-Zip, đặt tại gốc clone trước khi khởi động service. Kiểm tra một request có Bearer từ client cũ. |
| `.tools/fb-research/`, fixture codec, log và capture | Lấy từ cùng đường dẫn trong kho riêng. Capture, stdout và URL CDN có thể chứa thông tin phiên. |
| `.tools/rust-native/`, FFmpeg, Compose CLI, bản tải xuống, cache và sản phẩm build | Kho riêng giữ bản gốc. Chép bộ Rust hoặc FFmpeg khi cần build/test offline. Cargo tạo lại target/cache. |
| `dist/PAHANA.exe`, `dist/PAHANA-python.exe` | Kho riêng giữ cả hai binary gốc. Script build hiện hành tạo bản Rust. Bản Python cũ dùng PyInstaller và `scripts/portable.spec`. |
| `.venv/`, bytecode | Có trong ảnh chụp lịch sử. Tạo venv mới trên máy đích. `requirements-windows.lock` ghi phiên bản của cả môi trường phát triển, gồm công cụ đóng gói và kiểm thử. |
| Phiên API, file chờ tải, dữ liệu ngoài dự án | Phiên lưu RAM và file tải tạm hết hạn sau 10 phút. Phân tích lại bài sau khi restart. File đã lưu ở Downloads/Photos, cấu hình trên iPhone và credential tunnel nằm ngoài ảnh chụp thư mục. |

Giữ kho 7-Zip ngoài thư mục mã nguồn, lưu mật khẩu ở trình quản lý mật khẩu hoặc thiết bị độc lập. Khi chuyển máy, đăng nhập GitHub, clone, giải nén kho riêng và làm theo README. Bản sao cùng máy chỉ bảo vệ khỏi việc xóa thư mục dự án.

**Môi trường.** Windows x64 build 26300, PowerShell 7.7.0, Git 2.56.0.windows.4, rustc/Cargo 1.100.1 GNU x64, LLVM 23.1.5, CPython 3.12.16, FFmpeg/FFprobe 9.1 essentials, Compose CLI v5.8.1. Native dùng WinHTTP, WinSock, Media Foundation và WIC. Phụ thuộc Python trực tiếp ở `requirements.txt`. Docker dùng Python 3.12 slim Bookworm, ffmpeg và ca-certificates từ Debian lúc build.

**Hiện trạng và lỗi còn mở.** Bản Rust đã có phân tích, xem trước và tải Facebook/TikTok/Douyin. Backend Python phục vụ TikTok/Douyin. Link rút gọn hết hạn, bài yêu cầu đăng nhập hoặc thay đổi phía nền tảng có thể làm phân tích thất bại. Windows N/Server có thể cần thành phần media. Bước nghiệm thu tiếp theo là thử trên máy Windows thứ hai, chạy phím tắt trên iPhone thật và kiểm thử container Linux. Kiến trúc và kết quả tải thật của từng phiên bản nằm trong các mục bên dưới.

### Kiểm thử từ bản clone GitHub độc lập

Ngày 15/12/2026, clone trực tiếp nhánh main vào thư mục độc lập trên cùng máy Windows. Thư mục clone ban đầu chỉ chứa 46 tệp Git và chưa có binary, venv hoặc khóa. Bộ Rust, FFmpeg, fixture và khóa dịch vụ được lấy từ kho mã hóa.

| Phép thử | Kết quả |
|---|---|
| Build Rust bằng script chuẩn | 3 unit test đạt, 2 test có điều kiện được bỏ qua ở lượt mặc định. Build release offline tạo EXE 681.472 byte. |
| Codec với fixture khôi phục | Chạy riêng test codec đã bị bỏ qua ở lượt mặc định. Remux và transcode cho MP4 H.264/AAC, xuất được ảnh PNG 540 × 960. |
| Cài Python | Tạo venv mới trên CPython 3.12.16. Tải bộ 27 wheel, cài offline toàn bộ lockfile, `pip check` đạt, 8/8 unit test đạt. |
| Khởi chạy | Rust service và Python/Uvicorn đều trả `/health` OK và web HTTP 200. Với cùng URL phiên không tồn tại, request thiếu khóa trả 401, request dùng khóa khôi phục qua được xác thực và trả 410. |
| Tải thật | Bản Rust phân tích, chuẩn bị và tải video public-domain Facebook ID 1360528162824313. Nhận 6.376.877 byte, 1920 × 1080. FFmpeg giải mã ba frame và mẫu tiếng AAC. |
| Docker | Compose v5.8.1 đọc cấu hình thành công. Không có engine kết nối được để chạy Linux container. |

Bộ wheel ngoại tuyến nằm trong thư mục `wheels-cp312-win64` đi cùng kho riêng. Với Windows x64 và Python 3.12, từ clone mới chạy `py -3.12 -m venv .venv`, sau đó `.\.venv\Scripts\python -m pip install --no-index --find-links "X:\backup\wheels-cp312-win64" -r requirements-windows.lock` (thay đường dẫn), rồi `.\.venv\Scripts\python -m pip check`. Gói wheel có cả công cụ đóng gói bản cũ. Có thể tải lại bằng `python -m pip download --only-binary=:all: -d wheels-cp312-win64 -r requirements-windows.lock` trên máy Windows tương ứng.

Trước khi bỏ máy cũ, chuyển `project-original.7z` và thư mục wheel sang ổ sao lưu độc lập, lưu mật khẩu ở nơi riêng có thể truy cập từ máy mới và chạy lại 7-Zip Test tại đích. Trên exFAT, Git có thể yêu cầu xác nhận quyền sở hữu thư mục. Dùng ổ NTFS cho bản clone mới, hoặc sau khi kiểm đúng đường dẫn, dùng `git -c safe.directory="D:/duong-dan/checkout" status` để cho phép riêng lệnh đó.

**Cập nhật ngày 14/12/2026.** Bản đang phát triển là EXE Rust cho Windows x64 (`dist/PAHANA.exe` sau build), kích thước 681.472 byte. Bản này tải video công khai Facebook, TikTok, Douyin và album ảnh TikTok/Douyin. Docker Linux vẫn chạy backend Python cũ với TikTok và Douyin. Kết quả nghiệm thu theo từng phiên bản nằm phía dưới.

## Bắt đầu một phiên làm việc

1. Từ thư mục gốc, chạy `Invoke-RestMethod http://127.0.0.1:8787/health`. Nếu cần chạy dịch vụ với khóa của dự án, dùng `.\scripts\start-local.ps1`. Nếu cần mở ứng dụng như người dùng cuối, nhấp đúp `dist\PAHANA.exe`; trình duyệt sẽ nhận khóa phiên tự động. [Cách chạy và cấu hình LAN](README.md)
2. Chọn điểm sửa theo bảng dưới. Mặc định trên web và phím tắt gọn là **best** cho Facebook, **1080plus** cho video TikTok/Douyin. Qua API, gọi `/prepare` với body rỗng vẫn dùng **best**. Các client cũ phụ thuộc vào khác biệt này.
3. Sau khi sửa Rust hoặc giao diện nhúng, chạy `.\scripts\build-portable.ps1`. Script chạy unit test và build Cargo release offline. Nếu Windows báo EXE đang được dùng, đóng đúng phiên PAHANA đang chạy file đó trước khi build lại. Một phép thử tải thật qua EXE mới sẽ kiểm tra cả frontend nhúng, parser và đầu ra media.

| Khi cần sửa | Điểm vào |
|---|---|
| Nhận diện link hoặc thêm nền tảng | [platform.rs](native/src/platform.rs) điều phối URL tới parser riêng. |
| Metadata, nguồn video hoặc chất lượng | [facebook.rs](native/src/facebook.rs) xử lý Watch/player nhúng; [extract.rs](native/src/extract.rs) xử lý TikTok/Douyin và định nghĩa Post/Variant. |
| Tải, ghép, kiểm độ phân giải | [media.rs](native/src/media.rs) chọn nguồn; [fmp4.rs](native/src/fmp4.rs) ghép DASH; [windows_media.rs](native/src/windows_media.rs) đo và chuyển codec bằng Windows. |
| API, xác thực, file tạm, kết nối ra ngoài | [main.rs](native/src/main.rs) quản lý request/phiên/file; [net.rs](native/src/net.rs) kiểm HTTPS, DNS và chuyển hướng. |
| Web, iPhone, nghiệm thu | [Giao diện dùng chung](app/web), [phím tắt 3 tác vụ](SHORTCUTS.md), [checklist](CHECKLIST.md), [bộ 30 URL Facebook kèm nguồn quyền sử dụng](tests/facebook-public-cases.json). |

## Việc còn mở

- **iPhone thật:** backend đã trả đúng ZIP qua `/api/shortcut`. Bước còn thiếu là chia sẻ một video và một album từ điện thoại, cấp quyền Photos, mở album Pahana và xác nhận phát được âm thanh, đủ ảnh. Với Facebook, kiểm thêm AV1/VP9 trên đúng đời iPhone sẽ dùng.
- **Máy đích khác:** bản portable đã chạy trong thư mục trống trên máy phát triển. Cần thử trên PC Windows x64 thứ hai để xác nhận codec hệ thống. Docker Linux là nhánh Python, chưa chạy container trong môi trường nghiệm thu đã ghi.
- **Khi phát triển tiếp:** lấy link thật còn hoạt động và có quyền tải. Ghi ID, dạng link, bộ phân tích, độ phân giải/codec do FFprobe đo và kết quả kiểm hình/tiếng. Khi thay bộ chọn chất lượng hoặc luồng chung, kiểm lại cả Facebook lẫn TikTok/Douyin. Cloudflare Tunnel cần phê duyệt riêng trước khi public hoặc phát sinh phí.

## Facebook · nghiệm thu bản Rust ngày 14/12/2026

Bản Windows x64 tại `dist/PAHANA.exe` có kích thước 681,472 byte. Đã chạy thực tế 30 video khác ID tới bước nhận file và giải mã, gồm 18 Reel, 3 Watch, 1 permalink Fanpage, 3 share/r, 4 share/v và 1 fb.watch. Các liên kết quyền sử dụng tương ứng ở bảng dưới. Với hai clip CCTV, bản tham chiếu cũng không có audio. 28 file còn lại đều chứa AAC giải mã được. Có 17 file ghép lại container và 13 file sao chép trực tiếp trong lượt đo cuối.

### Kiểm chứng hình, tiếng và chất lượng

Bộ thử gọi analyze → info/qualities → prepare → download. FFprobe đọc đúng độ phân giải và số byte của file client nhận. FFmpeg giải mã video ở ba thời điểm và đọc mẫu PCM khi có track tiếng. yt-dlp chạy độc lập trên máy kiểm thử để xác nhận cùng post ID, lấy một rendition tham chiếu khác và so ba frame xám 32 × 32. Phép so đo sai khác pixel trung bình nhằm phát hiện lấy nhầm nội dung; không phải phép đánh giá độ nét. Tất cả 90 frame qua ngưỡng so sánh. Trên Reel 1360528162824313, so trực tiếp hai track CDN với file ghép cho kết quả 938/938 packet video và 737/737 packet audio giống hệt payload. Mỗi lượt xử lý sử dụng danh sách nguồn Facebook trả về lúc đó; cùng bài có thể thấy bộ chất lượng khác nhau khi chạy lại.

| Bài gốc · nguồn quyền sử dụng | ID | Kích thước đo | Codec | Byte | Cách giao |
|---|---:|---:|---|---:|---|
| [Looking Back at NASA’s Copernicus — NASA Universe](https://fb.watch/BF-HXknjsZ/) · [NASA media usage guidance (informational use)](https://www.nasa.gov/nasa-brand-center/images-and-media/) | 1849023639381497 | 1440 × 1080 | vp9 / aac | 23,709,292 | remux |
| [Bear inside Mammoth Lakes Library](https://www.facebook.com/reel/1360528162824313/) · [Public domain](https://commons.wikimedia.org/wiki/File:Bear_inside_Mammoth_Lakes_Library.webm) | 1360528162824313 | 1920 × 1080 | av1 / aac | 6,376,877 | remux |
| [1 deputy, 5 questions. Meet Deputy Tellez of our Kendall Dist…](https://m.facebook.com/watch/?v=3660990410873812&_rdr) · [Public domain](https://commons.wikimedia.org/wiki/File:1_deputy%2C_5_questions._Meet_Deputy_Tellez_of_our_Kendall_District%21_Learn_more_about_our_-MDSO_deputies_during_question_Friday._-_Miami_Dade_Sheriff%E2%80%99s_Office.webm) | 3660990410873812 | 1080 × 1920 | av1 / aac | 4,114,924 | remux |
| [Daniel was looking for a way to bridge the gap between high s…](https://m.facebook.com/watch/?v=1524473255850826&_rdr) · [Public domain](https://commons.wikimedia.org/wiki/File:Daniel_was_looking_for_a_way_to_bridge_the_gap_between_high_school_and_a_future_in_service._He_found_it_in_the_Sea_Cadets..webm) | 1524473255850826 | 1080 × 1920 | av1 / aac | 22,076,129 | remux |
| [Downtown Beirut 1974](https://www.facebook.com/reel/1298334838981683) · [Public domain](https://commons.wikimedia.org/wiki/File:Downtown_Beirut_1974.webm) | 1298334838981683 | 960 × 720 | h264 / aac | 3,404,078 | copy |
| [First National Bank Mayfield CCTV](https://www.facebook.com/KAKEnews/videos/tornado-hits-bank-in-mayfield-ky/1318025762047313/) · [Public domain](https://commons.wikimedia.org/wiki/File:First_National_Bank_Mayfield_CCTV.webm) | 1318025762047313 | 1272 × 720 | vp9 / im lặng | 6,719,710 | copy |
| [JD Vance enters Oval Office for the first time (January 21, 2…](https://www.facebook.com/watch/?v=2969762769837382&ref=sharing) · [Public domain](https://commons.wikimedia.org/wiki/File:JD_Vance_enters_Oval_Office_for_the_first_time_%28January_21%2C_2025%29.webm) | 2969762769837382 | 1280 × 720 | h264 / aac | 6,067,199 | copy |
| [48th Lebanese Government](https://www.facebook.com/reel/2217272962186884) · [Public domain](https://commons.wikimedia.org/wiki/File:48th_Lebanese_Government.webm) | 2217272962186884 | 352 × 264 | av1 / aac | 1,901,631 | remux |
| [Adib Shishakli's Election Day](https://www.facebook.com/reel/774566755276761) · [Public domain](https://commons.wikimedia.org/wiki/File:Adib_Shishakli%27s_Election_Day.webm) | 774566755276761 | 960 × 720 | av1 / aac | 49,324,225 | remux |
| [DPWH Vince Dizon, Rogelio Singson, and officials of the Toll …](https://www.facebook.com/reel/1317229803640637) · [Public domain](https://commons.wikimedia.org/wiki/File:DPWH_Vince_Dizon%2C_Rogelio_Singson%2C_and_officials_of_the_Toll_Regulatory_Board_%28TRB%29%2C_NLEX_Corp.%2C_Japanese_consultant_of_Nippon_Koei-CTI_Engineers_discuss_the_flood_mitigation_at_the_North_Luzon_Expressway%2C_Philippines.webm) | 1317229803640637 | 1916 × 1078 | av1 / aac | 16,736,465 | remux |
| [DepEd Mahayahay Elementary School, Malita, Davao Occidental, …](https://www.facebook.com/reel/1036999812335095) · [Public domain](https://commons.wikimedia.org/wiki/File:DepEd_Mahayahay_Elementary_School%2C_Malita%2C_Davao_Occidental%2C_Mindanao%2C_Philippines_-_7.8_Mw_Earthquake_-_8_June_2026.webm) | 1036999812335095 | 1920 × 1080 | vp9 / aac | 63,167,932 | remux |
| [Emir Faisal in Damascus](https://www.facebook.com/reel/886101300588728) · [Public domain](https://commons.wikimedia.org/wiki/File:Emir_Faisal_in_Damascus.webm) | 886101300588728 | 1440 × 1080 | av1 / aac | 94,227,750 | remux |
| [Fort Pierce Warehouse Camera](https://www.facebook.com/reel/1059852562507125) · [Public domain](https://commons.wikimedia.org/wiki/File:Fort_Pierce_Warehouse_Camera.webm) | 1059852562507125 | 1226 × 720 | h264 / im lặng | 3,421,478 | copy |
| [Installation of FlexMac DT, a portable flood control barriers…](https://www.facebook.com/reel/961247747008338) · [Public domain](https://commons.wikimedia.org/wiki/File:Installation_of_FlexMac_DT%2C_a_portable_flood_control_barriers%2C_in_the_San_Simon_Interchange_and_Tulaoc_Bridge_of_the_North_Luzon_Expressway_%28NLEX%29%2C_Philippines.webm) | 961247747008338 | 1916 × 1080 | av1 / aac | 14,940,188 | remux |
| [Lag-on tornado 2025-09-14](https://www.facebook.com/reel/1814625585926964) · [Public domain](https://commons.wikimedia.org/wiki/File:Lag-on_tornado_2025-09-14.webm) | 1814625585926964 | 886 × 506 | av1 / aac | 3,400,884 | copy |
| [Mary Jane Veloso speaking at Siena College in Quezon City, Ph…](https://www.facebook.com/reel/3676655425846116) · [Public domain](https://commons.wikimedia.org/wiki/File:Mary_Jane_Veloso_speaking_at_Siena_College_in_Quezon_City%2C_Philippines_-_26_September_2026.webm) | 3676655425846116 | 1024 × 576 | vp9 / aac | 11,313,767 | remux |
| [Mig29 west downing drone](https://www.facebook.com/reel/1695209974951334) · [CC BY 4.0](https://commons.wikimedia.org/wiki/File:Mig29_west_downing_drone.webm) | 1695209974951334 | 1920 × 1080 | vp9 / aac | 2,023,419 | remux |
| [Mon to Korean teach](https://www.facebook.com/share/r/1EouV7AMs5/) · [CC0](https://commons.wikimedia.org/wiki/File:Mon_to_Korean_teach.webm) | 1411011503510528 | 720 × 1280 | vp9 / aac | 798,794 | copy |
| [Mon to Malay teach](https://www.facebook.com/share/r/1G35VNJpwk/) · [CC0](https://commons.wikimedia.org/wiki/File:Mon_to_Malay_teach.webm) | 2776662002519656 | 720 × 1280 | vp9 / aac | 1,576,117 | copy |
| [Mon to Urdu teach](https://www.facebook.com/share/r/16MvcRPGGz/) · [CC0](https://commons.wikimedia.org/wiki/File:Mon_to_Urdu_teach.webm) | 1058108436311748 | 720 × 1280 | vp9 / aac | 583,506 | copy |
| [Nevada en La Rosilla](https://www.facebook.com/reel/1598678394448924) · [CC BY-SA 4.0](https://commons.wikimedia.org/wiki/File:Nevada_en_La_Rosilla.webm) | 1598678394448924 | 384 × 864 | av1 / aac | 3,802,495 | remux |
| [Nieva en Ciudad Santa Catarina de Tepehuanes](https://www.facebook.com/reel/1793131041373182) · [CC BY-SA 4.0](https://commons.wikimedia.org/wiki/File:Nieva_en_Ciudad_Santa_Catarina_de_Tepehuanes.webm) | 1793131041373182 | 576 × 1024 | vp9 / aac | 5,319,061 | copy |
| [Pixel Art - Urban setting in Bangladesh](https://www.facebook.com/reel/1349630950480641) · [CC BY 4.0](https://commons.wikimedia.org/wiki/File:Pixel_Art_-_Urban_setting_in_Bangladesh.webm) | 1349630950480641 | 1440 × 1440 | av1 / aac | 1,958,745 | remux |
| [Statement on the Events at the Senate of the Philippines](https://www.facebook.com/reel/1152104017102274) · [Public domain](https://commons.wikimedia.org/wiki/File:Statement_on_the_Events_at_the_Senate_of_the_Philippines.webm) | 1152104017102274 | 1280 × 720 | h264 / aac | 30,883,637 | copy |
| [The Third Meeting of the Lebanese National Dialogue Committee…](https://www.facebook.com/reel/1658887929081788) · [Public domain](https://commons.wikimedia.org/wiki/File:The_Third_Meeting_of_the_Lebanese_National_Dialogue_Committee_%281975%29.webm) | 1658887929081788 | 352 × 264 | av1 / aac | 1,930,185 | remux |
| [Tormenta en La Rosilla](https://www.facebook.com/reel/1388222892980269) · [CC BY-SA 4.0](https://commons.wikimedia.org/wiki/File:Tormenta_en_La_Rosilla.webm) | 1388222892980269 | 848 × 478 | h264 / aac | 9,267,173 | copy |
| [Beirut 1960](https://www.facebook.com/share/v/19reH1haeV/) · [Public domain](https://commons.wikimedia.org/wiki/File:Beirut_1960.webm) | 1141914158359830 | 1280 × 720 | h264 / aac | 20,608,027 | copy |
| [Culiat Bridge 2 in Congressional Avenue in Quezon City, Phili…](https://www.facebook.com/share/v/196HN9ihM4/) · [Public domain](https://commons.wikimedia.org/wiki/File:Culiat_Bridge_2_in_Congressional_Avenue_in_Quezon_City%2C_Philippines_after_a_fire_razed_informal_settlements_there_-_13_July_2026.webm) | 883280004839811 | 1918 × 1080 | vp9 / aac | 26,903,276 | copy |
| [Reopening of Culiat Bridge 2 in Congressional Avenue in Quezo…](https://www.facebook.com/share/v/1GTo4m9Lwv/) · [Public domain](https://commons.wikimedia.org/wiki/File:Reopening_of_Culiat_Bridge_2_in_Congressional_Avenue_in_Quezon_City%2C_Philippines_-_27_July_2026.webm) | 1754555485671017 | 1916 × 1078 | av1 / aac | 17,985,474 | remux |
| [Vince Dizon of DPWH inspects EDSA in Makati, Metro Manila, Ph…](https://www.facebook.com/share/v/1Gfkp4q3LH/) · [Public domain](https://commons.wikimedia.org/wiki/File:Vince_Dizon_of_DPWH_inspects_EDSA_in_Makati%2C_Metro_Manila%2C_Philippines_-_9_August_2026.webm) | 1055255156868577 | 1916 × 1078 | av1 / aac | 28,841,793 | remux |

### Vận hành và bảo trì

- `native/src/platform.rs` nhận diện URL; `facebook.rs` xử lý redirect công khai, metadata, ID, nguồn progressive, DASH và thumbnail. Parser chỉ chọn video trùng ID. Page Watch và embedded player có schema riêng; kiểm thử chỉ dùng player thật đã trả 1920 × 1080 có AAC.
- `net.rs` giữ kiểm tra domain, redirect, IP và TLS. `media.rs` thu media, đo thực, theo dõi byte của từng luồng và chọn chất lượng. `fmp4.rs` ghép init/trak/fragment, remap track ID và xen kẽ theo decode timestamp; Media Foundation có nhánh ghép bằng stream copy khi layout không phù hợp. Không có dịch vụ tải Facebook bên thứ ba hoặc runtime mới. [Nghiên cứu năm repo](RESEARCH.md)
- Web Chrome thật ở viewport 390 px đã hiển thị thumbnail, chọn mặc định best, quan sát tốc độ/byte/tổng và thanh tiến trình, xem trước rồi tải file fb.watch NASA 1440 × 1080. Cùng phiên web đã tải lại TikTok 1080 × 1920. Các ca hồi quy TikTok gồm link thường, văn bản chia sẻ, link rút gọn, 16 ảnh ZIP và ảnh lẻ, tùy chọn TikWM, ngưỡng 1080+, chọn thủ công, Shortcut video và ảnh. Douyin video HD và album cũng đã kiểm lại.
- Facebook Shortcut đã giao ZIP chứa hình và tiếng cho link share/r; chưa chạy thao tác thêm vào Photos trên iPhone thật. Video AV1/VP9 giữ codec gốc nên khả năng phát/lưu phụ thuộc thiết bị. Giới hạn file 256 MiB. Hỗ trợ download VOD tự chứa (progressive MP4, DASH BaseURL/SegmentBase); livestream, nội dung chỉ có HLS/SegmentTemplate/DRM và video riêng tư cần đăng nhập chưa được hỗ trợ. Linux Docker/Python là backend cũ.
- Lượt sàng lọc 37 file Commons có 8 link không cho lấy nguồn; chỉ URL có media thực mới vào kết quả đạt. Facebook có thể dùng cùng một phản hồi cho nội dung bị xóa, yêu cầu đăng nhập hoặc giới hạn vùng. PAHANA báo không truy cập được thay vì kết luận một nguyên nhân chưa xác nhận. Tám link trả 422: [1](https://www.facebook.com/WSOTK/videos/2187228151502453/), [2](https://www.facebook.com/reel/994898683256974), [3](https://www.facebook.com/share/v/16UEG1cSzx/), [4](https://www.facebook.com/share/v/19fyRFyqPE/), [5](https://www.facebook.com/share/v/1Eo9h7kttC/), [6](https://www.facebook.com/share/v/17BGZbtDTQ/), [7](https://web.facebook.com/PAO15thStrikeWing/videos/375868064287137), [8](https://www.facebook.com/DLIFLC/videos/hangul-day-video-contest-winner/10155286652317763/). Một số bài khác vẫn hoạt động bình thường trong cùng phiên mạng.
- Để chạy lại trên máy QA, đưa FFprobe/FFmpeg vào PATH, dùng môi trường Python có yt-dlp, đặt `PAHANA_API_KEY`, rồi chạy `python scripts/verify_facebook.py --base http://127.0.0.1:8787 --compare tests/facebook-public-cases.json results.jsonl`. Dùng tên report mới cho mỗi lần nghiệm thu. Có thể chạy phép thử parser dự phòng riêng với `cargo test --manifest-path native/Cargo.toml independent_embed_download -- --ignored --nocapture`. Mẫu đã hết hiệu lực phải thay bằng bài có giấy phép xác minh được. [Bộ mẫu](tests/facebook-public-cases.json)

## 14/12/2026 · Bản Rust native cho Windows

- Bản giao hiện tại là `dist/PAHANA.exe`, **587.776 byte (574 KiB)**; bản Python cũ `dist/PAHANA-python.exe` là 110.194.082 byte. Chênh lệch kích thước trên đĩa là 99,47%. Chưa benchmark RAM/CPU. Dịch vụ Rust đã trả `health=ok` trên 127.0.0.1:8787 với khóa cũ trong `.env`.
- Build release bằng Rust 1.100.1 Windows x64, Cargo offline. Lockfile chỉ chứa package `pahana`. Giao diện nhúng trong EXE; WinHTTP/TLS, Media Foundation và WIC dùng thành phần Windows. Mã ứng dụng xử lý JSON, ZIP và kiểm CRC trong kiểm thử. Đã chạy bản sao trong thư mục tạm với PATH chỉ có System32. Docker Linux vẫn dùng backend Python.
- FFprobe chạy độc lập trên MP4 lấy từ ZIP của EXE cuối: TikTok 7558410119273549079 trả HEVC/hvc1 + AAC, 1080 × 1920, 4.234.921 byte (bật TikWM); Douyin 7604779420431320485 trả H.264/avc1 + AAC, 1080 × 1920, 6.984.907 byte. Mẫu TikTok 6742501081818877190 chỉ đạt 540 × 960, chế độ 1080+ trả 422, chọn nguồn thủ công tải thành công.
- Đã tải và giải mã đủ ZIP album TikTok 16 ảnh và Douyin 1 ảnh qua link rút gọn; kiểm CRC, tệp ảnh riêng lẻ và ZIP của endpoint Shortcut. Máy thử thiếu decoder WebP cho một nguồn Douyin. Parser ưu tiên JPEG/PNG cùng ảnh do nền tảng công bố và thử mirror nếu decoder thất bại.
- Test codec thực: lấy video TikTok thật làm đầu vào, tạo MKV H.264/AAC để remux và đoạn MKV VP9/Opus để transcode. Windows tạo hai MP4 H.264/AAC và PNG từ frame BMP; FFprobe xác nhận cả ba file. Lệnh test chính xác dùng `scripts/test-native-codecs.ps1 -Video <file>` trong README.
- Chrome headless ở viewport 390 px đã phân tích, preview và tải video TikTok 1080p từ EXE. Kiểm tra HTTP thực gồm xác thực, Host, URL sai, giới hạn body/rate, từ chối Range và lượt tải dùng một lần. Chưa thực thi Share Sheet và lưu Photos trên iPhone thật; chưa chạy trên PC Windows thứ hai hay Windows N. Media Foundation/WIC trên máy đích quyết định các codec chuyển đổi được.

Các ghi nhận bên dưới mô tả các bản Python trước ngày chuyển sang Rust.

**Cập nhật 14/12/2026 · 1080p+.** Đã build lại `dist/PAHANA.exe` (110.194.082 byte). FFprobe độc lập đo file lấy qua HTTP của EXE: TikTok 7558410119273549079 trước đây trả 576 × 1024, nay tùy chọn TikWM tìm thấy HEVC/AAC 1080 × 1920, 25 FPS, 4.234.921 byte từ CDN TikTok. Douyin 7604779420431320485 từ 720 × 1280 lên H.264/AAC 1080 × 1920, 30 FPS, 6.984.907 byte nhờ URL phát chính thức. Cả hai file đều dùng `copy`. TikTok 6742501081818877190 trả 422 ở chế độ 1080+, báo mức đo 540 × 960; chọn `best` vẫn lấy được file 2.748.647 byte. Đã kiểm đường tải web bằng Chrome, endpoint ZIP album Douyin và tám unit test. Chưa có mẫu tải thật 1440p/2160p để xác nhận trên hai nền tảng. TikWM chỉ được gọi khi bật tùy chọn gửi link ra ngoài, không nhận khóa PAHANA. [Mẫu TikTok HD](https://www.tiktok.com/@solid.coast.editing/video/7558410119273549079) · [Mẫu Douyin HD](https://www.douyin.com/video/7604779420431320485)

**Bản portable Windows x64.** Sản phẩm giao là `dist/PAHANA.exe` (110.190.730 byte). Đã chép riêng EXE sang thư mục tạm có dấu và khoảng trắng, loại Python cùng FFmpeg khỏi PATH của tiến trình và khởi chạy chế độ `--no-browser`. Cổng 8787 đang bận nên EXE tự chọn được cổng trống. Chrome dùng liên kết phiên, tải lại trang rồi tải MP4 qua giao diện mà không cần nhập khóa. Qua API của EXE, FFprobe đo lại video TikTok 540 × 960 (2.748.647 byte) và Douyin 720 × 1280 (2.570.903 byte); ZIP 16 ảnh TikTok (6.045.943 byte) qua kiểm tra CRC và giải mã từng ảnh. Đã kiểm tra bundle chứa web, hai chương trình FFmpeg/FFprobe, runtime Python và CA, không chứa `.env`. Đã chạy trên máy Windows phát triển, chưa chạy trên máy vật lý thứ hai. [Cách dùng và build lại](README.md#bản-exe-cho-windows-x64)

**Cập nhật 13/12/2026.** Phím tắt mới gọi `POST /api/shortcut`, giải nén rồi lưu thẳng vào Photos. Đã kiểm qua HTTP với 4 bài trong bảng dưới. Hai ZIP video chứa MP4 540 × 960 và 720 × 1280 theo FFprobe, hai ZIP album chứa 16 và 1 ảnh, tất cả ảnh giải mã được. Khóa sai hoặc thiếu quyền và URL ngoài miền được xử lý bởi lớp API hiện có; đã thử thiếu khóa (401) và URL ngoài miền (422). Đã sửa đường dẫn runtime của môi trường Python riêng và chạy lại backend ở loopback. Chưa thử ứng dụng Shortcuts trên iPhone thật. [Cài nhanh](SHORTCUTS.md#cài-nhanh-bằng-3-tác-vụ)

PAHANA đang phục vụ bằng Python native trên Windows tại **http://127.0.0.1:8787/**. Khóa truy cập đặt trong `.env` tại thư mục dự án. Docker Engine, Docker Desktop và môi trường WSL Linux chưa sẵn có trên máy kiểm thử. Docker Compose CLI đã xác thực mô hình triển khai bằng `config --quiet`. Chưa chạy container. Cloudflare Tunnel mới có file cấu hình mẫu, chưa tạo tunnel, DNS, hostname hay tài nguyên có phí.

## Kết quả tải từ nền tảng qua HTTP local

Máy khách đã gọi analyze → info/qualities → prepare → download, so số byte thực nhận với phản hồi, chạy FFprobe độc lập trên MP4 nhận được và mở từng ảnh trong ZIP bằng Pillow.

| Bài thực | Kết quả thực nhận | Kiểm chứng |
|---|---|---|
| [Video TikTok](https://www.tiktok.com/@patroxofficial/video/6742501081818877190) | 540 × 960, H.264/AAC, 30 FPS, 27,467 giây, 800,58 kb/s, **2.748.647 byte** | 2 nguồn sau hợp nhất. FFprobe xác nhận thông số file đã giao. Server dùng `copy`. |
| [Video Douyin](https://www.douyin.com/video/7604779420431320485) | 720 × 1280, HEVC/AAC, 30 FPS, 25,145 giây, 817,94 kb/s, **2.570.903 byte** | 4 nguồn. FFprobe xác nhận thông số file đã giao. Server dùng `copy`. |
| [Album TikTok](https://www.tiktok.com/@chillezy/photo/7240568259186019630) | 16 ảnh, ZIP **6.045.943 byte** | CRC đạt, đủ 16 entry theo thứ tự, mở được từng ảnh. Đã thử endpoint ảnh số 0. |
| [Album Douyin, link rút gọn](https://v.douyin.com/7RQpnjlTaQU/) | 1 ảnh, ZIP **795.927 byte** | Chuyển hướng sang bài 7654894655079708646, đọc được ZIP và lấy riêng ảnh. |

Kiểm tra thêm với link TikTok rút gọn `https://vt.tiktok.com/ZSpaTVxRj/` phân giải tới bài ảnh 7706556456627096852. Một link rút gọn cũ khác đã chuyển về trang chủ, một bài Douyin note không trả đủ media. Các trường hợp đó trả lỗi thay vì lưu bài khác. Mẫu bài chỉ chứng minh kết quả ở thời điểm kiểm thử.

## Kiểm tra các nhánh

- Chủ động làm parser trang chia sẻ báo lỗi trong một ca kiểm thử. Adapter yt-dlp độc lập tiếp tục lấy media TikTok thật, API giao file H.264 đúng 2.748.647 byte.
- Từ video TikTok thật, tạo bản MKV chứa H.264/AAC để kiểm nhánh remux và một đoạn VP9/Opus dài 2 giây để kiểm nhánh chuyển codec. Cả hai trả MP4 H.264/AAC qua FFprobe. Hai file dẫn xuất chỉ dùng kiểm nhánh chuyển đổi.
- Chrome headless trên Windows phát metadata video 540 × 960, kích hoạt download có tên đúng, xem được ảnh album rộng 1080 px ở viewport 390 px, chiều rộng trang bằng viewport. Trong lần thử này không phát sinh lỗi JavaScript.
- Đạt 5 kiểm thử URL/DNS/redirect/ranking. API thực trả 401 khi thiếu khóa. Đã thử giới hạn kích thước body, từ chối URL ngoài miền, lỗi phiên, 429 khi vượt hạn mức, từ chối Range, file dùng một lần và dọn tệp sau khi nhận. Kiểm tra thu hồi file quá hạn bằng thời điểm hết hạn được đẩy về quá khứ trong test.
- Bản Windows chạy FFmpeg/FFprobe 9.1. File ZIP runtime và bản Compose CLI được đối chiếu với digest của release chính thức tương ứng. Không cần 2 binary Windows này trong Docker image.

## Điểm bàn giao còn mở

1. Thiết bị iPhone thật. Làm theo SHORTCUTS.md trên Wi-Fi LAN đã cấu hình hoặc hostname HTTPS đã duyệt, cấp quyền Photos, thử video và album rồi xác nhận album đích. Chưa có file phím tắt đã ký hoặc kết quả nhập Photos trên thiết bị thật.
2. Chạy `docker compose up -d --build` trên host có Linux container engine, kiểm tra health rồi chạy lại `scripts/verify_live.py` tới cổng container. Chỉ cấu hình Compose đã được thẩm định trong phiên này.
3. Nếu cần truy cập ngoài LAN, quyết định hostname và việc triển khai Cloudflare trước khi tạo DNS hoặc chạy connector. Listener đang hoạt động chỉ gắn loopback.

## Bảo trì

- Sau khi nâng yt-dlp, chạy lại các bài trong README; adapter TikTok có điểm tích hợp với phương thức nội bộ của bản đã ghim. Khi liên kết cũ hết hạn hãy dùng bài được phép tải còn công khai.
- Khi 410, phân tích lại nếu hết phiên hoặc chuẩn bị file mới nếu link file đã dùng. Với 429, tôn trọng `Retry-After`. Phiên và job được lưu trong RAM của một worker.
- Luồng web, API, trích xuất và xử lý media lần lượt nằm ở `app/web/`, `app/main.py`, `app/extract.py`, `app/media.py`. Chính sách outbound tập trung ở `app/network.py`. Các quyết định vận hành và thao tác khởi động lại có trong [README](README.md).
