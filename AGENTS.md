# PAHANA Video Downloader

- Chỉ agent chính thực hiện công việc. Làm tuần tự và kiểm thử từng thay đổi trước khi chuyển việc. Không gọi subagent, công cụ delegate hoặc dịch vụ AI khác.
- Không dùng skill visualize hoặc sites trừ khi người dùng yêu cầu đích danh. Trao đổi tiến độ ngắn bằng tiếng Anh, báo cáo hoàn tất bằng tiếng Việt.
- Đọc README.md, HANDOFF.md và CHECKLIST.md trước khi sửa. Bản Rust Windows là bản chính. Docker và desktop.py chạy backend Python. Hai backend dùng chung giao diện app/web, được nhúng vào bản Rust lúc build.
- Giữ tương thích endpoint, lựa chọn chất lượng mặc định và phím tắt trong SHORTCUTS.md. Duy trì xác thực, chính sách URL/DNS/chuyển hướng và giới hạn tài nguyên ở backend. Khi sửa nhiều ngôn ngữ, xem xét target và tham số compiler. Ưu tiên giải pháp ổn định, miễn phí, nhẹ cho máy chủ.
- Với thay đổi Rust hoặc web, chạy scripts/build-portable.ps1. Với Python, cài requirements.txt và chạy python -m unittest discover -s tests. Khi thay đổi xử lý media, chạy thêm phép thử codec hoặc URL công khai có quyền sử dụng. Ghi rõ môi trường và phần chưa kiểm chứng trong HANDOFF.md.
- Chỉ đưa mã nguồn, script, lockfile và cấu hình mẫu vào Git. Giữ khóa, cookie, nhật ký phiên, URL có chữ ký, capture, fixture media và binary ngoài repository. Dùng scripts/init.ps1 để tạo khóa. Không in khóa kể cả trong log kiểm thử.
- Giữ nguyên thư mục nguồn khi bàn giao. Dùng clone độc lập để xác minh build, khởi chạy, xác thực và khôi phục dữ liệu riêng. Chỉ kiểm hash khi được yêu cầu kiểm malware hoặc kiểm bản tải về từ nguồn chưa tin cậy.
