# Lưu từ menu chia sẻ vào album Pahana

Dùng ứng dụng **Phím tắt / Shortcuts** trên iPhone. Hướng dẫn dùng tên tác vụ tiếng Anh để dễ tìm khi bản dịch iOS khác nhau. Trước khi tạo, vào **Ảnh / Photos** tạo album **Pahana**. Mở URL `/health` của backend trên Safari ở chính iPhone và xác nhận có `{"status":"ok"}`. URL gốc phải truy cập được từ điện thoại, ví dụ IP LAN đã cấu hình trong README. `127.0.0.1` trên iPhone trỏ về chính iPhone.

## Cài nhanh bằng 3 tác vụ

Trên bản Rust Windows có Facebook, cùng phím tắt nhận link Reel, Watch, Fanpage, fb.watch, share/r và share/v. Khi không chỉ định quality, Facebook chọn nguồn tốt nhất; TikTok và Douyin vẫn yêu cầu 1080p+. MP4 Facebook giữ codec do nền tảng phân phối; khả năng lưu/phát AV1 hoặc VP9 phụ thuộc mẫu iPhone và iOS.

Video mặc định yêu cầu cạnh ngắn ít nhất 1080 pixel. Để tìm thêm nguồn TikTok, thêm trường **Boolean** `hd_lookup` bật **True** trong JSON ở tác vụ 1. Khi bật, PAHANA gửi link TikTok của bài tới TikWM. Nếu muốn lưu cả video dưới 1080p, thêm trường **Text** `quality` có giá trị `best`. Nếu phím tắt chi tiết bên dưới đang dùng `/prepare`, đổi `quality` từ `best` thành `1080plus` để áp ngưỡng. Với bài không đạt, phím tắt gọn sẽ nhận lỗi JSON và dừng ở bước giải nén. Trang web hiện kích thước đo được khi đó.

Trên PC, chạy PAHANA ở địa chỉ LAN theo mục “Dùng từ iPhone” trong README. Cùng Wi-Fi, mở `http://<IP-PC>:8788/health` bằng Safari. Khi thấy `{"status":"ok"}`, bắt đầu tạo phím tắt.

Trong ứng dụng **Phím tắt**, nhấn **+**, đặt tên **Lưu Pahana**. Mở **Chi tiết → Hiển thị trong bảng chia sẻ (Show in Share Sheet)**, chọn kiểu đầu vào **URL** và **Văn bản**. Thêm ba tác vụ theo thứ tự dưới đây. Mỗi dòng là một tác vụ.

1. **Lấy nội dung của URL (Get Contents of URL)**. Chạm ô URL, nhập `http://<IP-PC>:8788/api/shortcut` với IP máy chủ. Mở tùy chọn, chọn **POST**. Trong **Headers**, thêm `Authorization` với giá trị `Bearer KHÓA`, thay KHÓA bằng giá trị trong `.env` của PC và giữ một dấu cách sau Bearer. Ở **Request Body → JSON → Add new field → Text**, đặt tên trường `text`. Chạm ô giá trị, chọn biến **Đầu vào phím tắt (Shortcut Input)** từ thanh biến. Biến này chứa nội dung vừa chia sẻ.
2. **Giải nén (Extract Archive)**. Dùng đầu ra của tác vụ 1. Máy chủ gửi một ZIP chứa video đã chọn hoặc toàn bộ ảnh của album.
3. **Lưu vào album ảnh (Save to Photo Album)**. Dùng **Extracted Files** từ tác vụ 2 và chọn album **Pahana**. Để lưu vào thư viện chung, giữ album mặc định.

Từ TikTok hoặc Douyin, bấm **Chia sẻ → Lưu Pahana**. Lần đầu hãy cho phép kết nối tới máy chủ và thêm vào Ảnh. Chỉ cần nhập địa chỉ và khóa một lần cho phím tắt này.

**Thông báo sau khi lưu (tùy chọn).** Thêm **Show Notification** ở cuối. Trong nội dung, gõ “Đã lưu ”, chọn biến kết quả của **tác vụ 1**, chạm biến và chọn thuộc tính **Name** của File. Tên ZIP chứa độ phân giải video hoặc số ảnh, kèm tổng dung lượng media theo MiB.

Nếu tác vụ Giải nén báo lỗi, kiểm tra `/health`, khóa và URL bài đăng. Backend trả lỗi JSON nếu không thể tạo gói. Các bước bên dưới vẫn dùng được cho phím tắt cũ cần đọc lỗi và metadata từng file.

## Quy trình chi tiết trước đây

### Tạo và nhận đầu vào

1. Trong **Shortcuts**, bấm **+**, đặt tên **Lưu vào Pahana**. Mở phần **Details** của phím tắt, bật **Show in Share Sheet**. Ở dòng **Receive … input from Share Sheet**, chọn hai kiểu **URLs** và **Text**.
2. Thêm **Get Text from Input**, trỏ vào biến **Shortcut Input**. Thêm **Set Variable**, đặt tên `ShareText`, lấy đầu ra của bước vừa rồi.
3. Thêm **Text**, nhập URL gốc, ví dụ `http://192.168.1.20:8788`, bỏ dấu / ở cuối. **Set Variable** tên `Base`.
4. Thêm **Text**, nhập chữ `Bearer`, một dấu cách và khóa thật từ file `.env` trên máy chủ. **Set Variable** tên `Auth`. Khi chia sẻ bản sao phím tắt cho người khác, xóa khóa trong bản sao.
5. Thêm **Text**, chèn biến `Base` bằng nút chọn biến rồi gõ `/api/analyze` ngay sau biến. Thêm **Get Contents of URL**, URL là kết quả **Text**. Mở phần tùy chọn, chọn **Method → POST**. Thêm header **Authorization** có giá trị là biến `Auth`. Ở **Request Body → JSON** thêm trường **Text** tên `text`, giá trị `ShareText`. Khi chọn JSON, Shortcuts tự đặt Content-Type.
6. Thêm **Get Dictionary from Input** từ kết quả HTTP. **Set Variable** tên `Post`. Thêm **Get Dictionary Value**, lấy key `id` trong `Post`, rồi **Set Variable** tên `PostID`.
7. Thêm **If** `PostID` **does not have any value**. Trong nhánh này, **Get Dictionary Value** lấy `error` từ `Post`, **Show Alert** hiển thị kết quả, rồi **Stop This Shortcut** (hoặc **Stop and Output** với đầu ra trống). Đóng **End If**. Lỗi kết nối do iOS cũng có thể dừng tại tác vụ mạng.
8. Thêm **Text** ghép biến `Base`, chữ `/api/posts/`, biến `PostID`, chữ `/prepare`. **Set Variable** tên `PrepareURL`. Thêm **Get Dictionary Value** lấy `kind` từ `Post`. Thêm **If** với điều kiện kết quả **is** `video`.

### Nhánh If cho video

9. Trong **If**, thêm **Get Contents of URL** với URL `PrepareURL`, **Method → POST**, header **Authorization** = `Auth`, **Request Body → JSON**, một trường **Text** tên `quality` giá trị `best`.
10. **Get Dictionary from Input** từ HTTP, **Set Variable** tên `FileInfo`. **Get Dictionary Value** lấy `download_path` trong `FileInfo`, **Set Variable** tên `Path`. **If** `Path` **does not have any value**, lấy `error` từ `FileInfo`, **Show Alert**, **Stop This Shortcut**, **End If**.
11. Thêm **Text** gồm biến `Base` nối trực tiếp biến `Path` (Path bắt đầu bằng /). **Get Contents of URL** từ Text, **Method → GET**, header **Authorization** = `Auth`. Đầu ra là file nhị phân. Thêm **Set Name** cho đầu ra này, nhập `Pahana.mp4`. Thêm **Save to Photo Album**, chọn đầu vào là kết quả **Set Name** và album **Pahana**.
12. Dùng ba tác vụ **Get Dictionary Value** để lấy lần lượt `width`, `height`, `bytes` từ chính `FileInfo`. Sau mỗi tác vụ thêm **Set Variable** tên `W`, `H`, `B` tương ứng. **Calculate** lấy `B ÷ 1048576`, rồi **Round Number** tới **Hundredths**. **Show Notification** với nội dung `Đã lưu video · [W] × [H] · [Rounded Number] MiB`. Các phần trong ngoặc vuông là biến chèn bằng giao diện.

### Nhánh Otherwise cho album ảnh

13. Trong **Otherwise** của điều kiện ở bước 8, **Get Dictionary Value** lấy `images` từ `Post`, **Set Variable** tên `Count`. Thêm **Number** giá trị 0 và **Set Variable** tên `TotalBytes`. Thêm **Repeat** với số lần là biến `Count`.
14. Trong vòng lặp, **Calculate** lấy `Repeat Index − 1`, **Set Variable** tên `Index`. **Get Contents of URL** với URL `PrepareURL`, **POST**, header **Authorization** = `Auth`, body **JSON**, thêm trường kiểu **Number** tên `image_index` với giá trị `Index`. API đánh số từ 0.
15. **Get Dictionary from Input** từ HTTP, **Set Variable** tên `PhotoInfo`. **Get Dictionary Value** lấy `download_path` từ `PhotoInfo`, **Set Variable** tên `Path`. Thêm cùng điều kiện kiểm tra Path rỗng như bước 10, dùng `error` từ `PhotoInfo`.
16. **Text** ghép `Base` và `Path`. **Get Contents of URL** từ Text, **GET** với header **Authorization** = `Auth`. **Get Images from Input** nhận kết quả GET. **Save to Photo Album** nhận ảnh từ tác vụ này và chọn album **Pahana**.
17. **Get Dictionary Value** lấy `bytes` từ `PhotoInfo`. **Calculate** cộng số đó vào `TotalBytes`, rồi **Set Variable** ghi đè `TotalBytes`. Kết thúc **End Repeat**.
18. **Calculate** lấy `TotalBytes ÷ 1048576`, **Round Number** tới **Hundredths**. **Show Notification** với nội dung `Đã lưu [Count] ảnh · [Rounded Number] MiB`. Kết thúc **End If**. Nếu tải bị ngắt giữa album thì những ảnh đã lưu vẫn còn trong Photos.

## Chạy thử trên điện thoại

Mở một bài được phép tải, bấm **Chia sẻ** và chọn **Lưu vào Pahana**. Cho phép phím tắt truy cập máy chủ và thêm vào Ảnh khi iOS hỏi. Sau thông báo, mở album Pahana, phát video kèm âm thanh hoặc kiểm tra đủ số ảnh. Nếu iOS báo hết quyền riêng tư, mở phần **Privacy** của phím tắt và cấp lại quyền tương ứng.

Backend đã được thử với cùng chuỗi JSON, GET nhị phân và tải từng ảnh. Bản bàn giao là quy trình tạo thủ công. Bước kiểm chứng cuối cùng là chạy trên iPhone thật và xác nhận Photos đã lưu đúng album. [Apple – chia sẻ dữ liệu sang phím tắt](https://support.apple.com/guide/shortcuts/launch-a-shortcut-from-another-app-apd163eb9f95/ios) · [Apple – gọi API từ Shortcuts](https://support.apple.com/guide/shortcuts/request-your-first-api-apd58d46713f/ios)
