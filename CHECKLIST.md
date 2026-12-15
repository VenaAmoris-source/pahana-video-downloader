# Checklist nghiệm thu · 10/12/2026

## Có kết quả kiểm thử

- [x] Facebook trên Rust Windows. 30 ID thật đạt đến file cuối, đủ Reel, Watch, Fanpage, fb.watch, share/r và share/v. Đối chiếu FFprobe, ba frame mỗi bài và audio với bản tham chiếu cùng ID.
- [x] Parser Watch và player nhúng được thử độc lập; đối chiếu packet audio/video sau ghép. Đã thử thumbnail, tiến độ, tốc độ, byte, preview và tải trong Chrome.
- [x] Hồi quy TikTok qua API/web/ZIP Shortcut: link thường, rút gọn, album, ảnh riêng, HD, lựa chọn thủ công và ngưỡng 1080+. [Chi tiết nghiệm thu Facebook](HANDOFF.md)

- [x] EXE Windows Rust 574 KiB, không crate ngoài; kiểm lockfile, PE x64 và danh sách DLL import.
- [x] Dùng bản native tải video TikTok/Douyin 1080p, từ chối mẫu 540p ở chế độ nghiêm ngặt; FFprobe đo các file giao.
- [x] Kiểm ZIP album TikTok 16 ảnh, album Douyin, ảnh riêng lẻ, Shortcut ZIP, preview/tải bằng Chrome và bảo vệ API của bản Rust.
- [x] Kiểm Media Foundation/WIC bằng remux, chuyển VP9/Opus và xuất PNG từ frame thật.

- [x] 14/12/2026 · EXE và web có chế độ tối thiểu 1080p. FFprobe xác nhận hai file 1080 × 1920 thật; một bài 540 × 960 trả 422 đúng yêu cầu. Đã kiểm album không bị lọc độ phân giải và chạy tám unit test.

- [x] Build `dist/PAHANA.exe` một file cho Windows x64; chạy bản sao độc lập, chọn cổng dự phòng, xác thực tab, tải TikTok/Douyin và kiểm tra album 16 ảnh. [Kết quả thử](HANDOFF.md)

- [x] 13/12/2026 · Đầu tải một yêu cầu cho phím tắt gọn đã trả đúng ZIP trên hai video và hai album thật. FFprobe và kiểm tra giải mã ảnh đạt. Việc lưu Photos trên thiết bị thật vẫn chờ xác nhận.

- [x] Đọc bốn repository, đối chiếu giấy phép và ghi rõ dự án nào có phép đo trực tiếp trong [RESEARCH.md](RESEARCH.md).
- [x] Nhận dạng TikTok/Douyin, link thường, link rút gọn thực của cả hai nền tảng và văn bản chia sẻ.
- [x] Liệt kê nguồn, chọn chất lượng cụ thể trên web, chọn tự động theo tín hiệu watermark và thông số khả dụng.
- [x] Tải hai MP4 thật qua API, đo lại bản máy khách nhận bằng FFprobe; thử nhánh dự phòng TikTok.
- [x] Xác minh copy, remux và chuyển codec. Hai nhánh chuyển đổi được thử trên bản dẫn xuất từ video thật.
- [x] Tải album ZIP ở cả hai nền tảng, kiểm CRC, thứ tự, giải mã ảnh, tải file ảnh riêng.
- [x] Xem trước video, xem ảnh và tải qua trình duyệt desktop. Đã thử viewport di động.
- [x] Kiểm tra xác thực, giới hạn yêu cầu, body, domain, public DNS và redirect, dùng một lần và dọn file.
- [x] Backend hoạt động ở loopback Windows. `docker compose config --quiet` thành công.
- [x] Bàn giao cấu hình Cloudflare ở trạng thái chưa triển khai, hướng dẫn phím tắt và quy trình chạy lại phép đo.
- [x] Không sử dụng dịch vụ tải trả phí; chưa tạo bất kỳ endpoint công cộng nào.

## Cần môi trường đích

- [ ] Chạy container Linux qua Docker, test health và tải lại một video/album thật trong container.
- [ ] Thực thi phím tắt từ Share Sheet trên iPhone, kiểm Photos lưu video và toàn bộ ảnh đúng album Pahana.
- [ ] Nếu chủ hệ thống phê duyệt truy cập từ Internet, kiểm tra tunnel thực tế bằng hostname đã duyệt.
