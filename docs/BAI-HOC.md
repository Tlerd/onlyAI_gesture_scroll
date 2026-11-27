# Bài học: các lỗi đã gặp và cách khắc phục

Tài liệu này ghi lại các lỗi gặp khi làm gesture-scroll, nguyên nhân và cách khắc phục.
Mỗi mục có 4 phần: triệu chứng, nguyên nhân, cách khắc phục, bài học.
Phần cuối liệt kê các lỗi trong cách làm việc, không phải lỗi trong code.

## Tóm tắt

| # | Lỗi | Nhóm | Trạng thái |
|---|---|---|---|
| 1 | Tốc độ khung hình thấp | Camera | Đã sửa |
| 2 | Log MediaPipe làm rối cửa sổ dòng lệnh | Giao diện | Đã sửa |
| 3 | Giơ 1 ngón tự cuộn trang | Cử chỉ | Đã sửa |
| 4 | Chế độ nhảy lung tung khi tay ra khỏi khung | Cử chỉ | Đã sửa |
| 5 | Phím mũi tên bấm lặp liên tục | Cử chỉ | Đã sửa |
| 6 | ARROWS không nhận tư thế chụm của người dùng | Cử chỉ | Đã sửa |
| 7 | Ảnh minh họa do AI tạo bị sai, rồi hết hạn mức | Tài liệu | Đã thay bằng three.js |
| 8 | Ngón cái 3D không chạm tới đầu ngón | Tài liệu | Đã sửa |
| 9 | Exe không tìm thấy `config.json` và mô hình | Đóng gói | Đã sửa |
| 10 | Bản Python quá nặng (139 MB) | Đóng gói | Đã chuyển sang Rust (15.6 MB) |
| 11 | Bản Rust mất tay, khung xương méo | Nhận diện tay | Đã sửa |
| 12 | Điểm tay rung, giật | Nhận diện tay | Đã sửa |
| 13 | Chụm 5 ngón ở NAVIGATE khó giữ | Cử chỉ | Đã đổi cử chỉ |
| 14 | `Esc` cần cử chỉ dễ hơn | Cử chỉ | Đã đổi cử chỉ |
| 15 | Nắm tay không thoát, không ngủ | Cử chỉ | Đã sửa |
| 16 | 4 lỗi do Gemini Neon tìm ra | Review | Đã sửa |
| 17 | 6 điểm do Gemini Carbon tìm ra | Review | Đã sửa 5, giữ 1 |
| 18 | Chạy lệnh sai thư mục sau khi sắp xếp lại | Tài liệu | Đã ghi rõ |

## 1. Tốc độ khung hình thấp

- **Triệu chứng:** Ứng dụng chạy chậm. Cuộn trang bị giật.
- **Nguyên nhân:** Webcam mất khoảng 90 ms cho mỗi lần đọc khi phòng tối. Vòng lặp chính chờ camera, nên mọi bước khác phải chờ theo.
- **Cách khắc phục:** Đọc camera trên một luồng riêng. Vòng lặp chính luôn lấy khung hình mới nhất. Đặt `fps` là 30.
- **Bài học:** Tách việc chờ thiết bị khỏi vòng lặp xử lý. Phòng tối làm webcam tự giảm còn khoảng 15 khung hình mỗi giây. Code không sửa được điều này, chỉ ánh sáng sửa được.

Lưu ý thêm: script đo tốc độ đã đổi chế độ phơi sáng của webcam. Sau khi đo, phải trả lại chế độ phơi sáng tự động.

## 2. Log MediaPipe làm rối cửa sổ dòng lệnh

- **Triệu chứng:** Cửa sổ dòng lệnh đầy cảnh báo của thư viện.
- **Nguyên nhân:** MediaPipe ghi log từ code C++ thẳng ra stderr. Cài đặt log của Python không chặn được.
- **Cách khắc phục:** Chuyển stderr của tiến trình sang thiết bị rỗng (null device). Cờ `--verbose` bật log lại.

## 3. Giơ 1 ngón tự cuộn trang

- **Triệu chứng:** Khi chọn chế độ bằng 1 ngón, ứng dụng hiểu nhầm thành tư thế chụm và cuộn trang.
- **Nguyên nhân:** Ứng dụng nhận cử chỉ của mọi chế độ cùng lúc.
- **Cách khắc phục:** Khóa chế độ sau khi chọn. Chỉ cử chỉ của chế độ đang khóa mới có tác dụng.

## 4. Chế độ nhảy lung tung khi tay ra khỏi khung

- **Triệu chứng:** Đưa tay ra khỏi camera rồi đưa vào lại thì chế độ đổi.
- **Nguyên nhân:** Mất tay một lúc làm ứng dụng tự thoát chế độ. Khi tay quay lại, ứng dụng đếm ngón và chọn chế độ khác.
- **Cách khắc phục:** Đặt `mode_timeout_s` là `0`. Chỉ nắm tay mới thoát chế độ.
- **Bài học:** Mỗi lần chuyển trạng thái phải do một cử chỉ rõ ràng gây ra, không do mất tín hiệu.

## 5. Phím mũi tên bấm lặp liên tục

- **Triệu chứng:** Giữ tay ở một hướng thì phím bị bấm nhiều lần.
- **Cách khắc phục:** Tắt bấm lặp. Mỗi lần "chụm, kéo, thả" chỉ bấm phím 1 lần.

## 6. ARROWS không nhận tư thế chụm của người dùng

- **Triệu chứng:** Người dùng chụm tay theo ảnh chụp màn hình gửi kèm, nhưng ứng dụng không nhận.
- **Nguyên nhân:** Tư thế chụm 5 ngón có tỉ lệ 0.25, đúng bằng ngưỡng `bunch_ratio`. Ứng dụng nhận lúc được lúc không.
- **Cách khắc phục:** Nhận thêm tư thế ngón cái chạm đầu ngón trỏ hoặc ngón giữa. Đã kiểm tra bằng MediaPipe trên chính ảnh chụp đó.
- **Bài học:** Đo ngưỡng trên dữ liệu thật của người dùng, không đoán.

## 7. Ảnh minh họa do AI tạo bị sai, rồi hết hạn mức

- **Triệu chứng:** Ảnh cử chỉ do agy tạo sai tư thế tay. Sau đó agy báo lỗi `HTTP 429 RESOURCE_EXHAUSTED`.
- **Cách khắc phục:** Dựng ảnh bằng three.js trong `tools/gesture-renderer/`. Bàn tay ghép từ các khối trụ, có viền kiểu hoạt hình. Ảnh tạo lại được bằng một lệnh.
- **Bài học:** Ảnh tạo bằng code thì chính xác và sửa được. Ảnh do AI tạo khó kiểm soát tư thế tay.

## 8. Ngón cái 3D không chạm tới đầu ngón

- **Triệu chứng:** Trong ảnh chụm, ngón cái cách đầu ngón kia 0.29 đến 0.50 đơn vị.
- **Cách khắc phục:**
  - Kéo dài ngón cái.
  - Dùng thuật toán CCD (inverse kinematics) để đặt đầu ngón cái vào đúng điểm đích. Khoảng hở còn 0.000.
  - Xoay bàn tay sang góc 3/4 để ngón co không bị lòng bàn tay che.
- Người dùng chê ảnh ngón cái giơ lên xấu. Đã vẽ lại với ngón cái dày hơn, ngắn hơn và nghiêng nhẹ.

## 9. Exe không tìm thấy `config.json` và mô hình

- **Triệu chứng:** Bản exe đóng gói bằng PyInstaller tìm `config.json` theo thư mục đang đứng, không theo thư mục chứa exe.
- **Cách khắc phục:** Thêm hàm `app_base_dir()`. Khi chạy từ exe, hàm trả về thư mục chứa exe. Bản Rust làm giống vậy.

## 10. Bản Python quá nặng

- **Triệu chứng:** File zip 139 MB, giải nén ra 345 MB, chạy tốn 165 MB RAM.
- **Nguyên nhân:** Thư viện MediaPipe và OpenCV rất lớn. Tốc độ không phải vấn đề: logic cử chỉ chỉ tốn 2.7 µs mỗi khung hình.
- **Cách khắc phục:** Viết lại bằng Rust. Chuyển mô hình MediaPipe sang ONNX và tự viết lại các bước tìm lòng bàn tay, cắt vùng tay và theo dõi tay.
- **Kết quả:** File zip 15.6 MB, giải nén 38 MB, chạy tốn 81 MB RAM.

## 11. Bản Rust mất tay, khung xương méo

- **Triệu chứng:** Lần thử tay thật đầu tiên: khung xương bị kéo dài, tay rõ mà báo `NO HAND`, chọn chế độ mất khoảng 3 giây.
- **Nguyên nhân:** Hàm `landmarks_to_roi` tính vùng cắt tay cho khung sau từ cả 21 điểm, kể cả đầu ngón tay. MediaPipe chỉ dùng 12 điểm ở lòng bàn tay. Đầu ngón đoán sai làm vùng cắt lệch, và lệch dần qua các khung tới khi mất tay.
- **Cách khắc phục:** Dùng đúng 12 điểm như MediaPipe.
- **Kết quả đo:** Trên 447 khung cắt từ video người dùng, Rust bắt tay 399/399 khung giống MediaPipe. Sai lệch trung bình giảm từ 0.034 xuống 0.0018.
- **Bài học:**
  - Một ảnh thử là không đủ. Lỗi theo dõi tay chỉ hiện ra trên chuỗi khung hình liên tục.
  - Đã thêm chế độ `--image <thư mục>` để chạy cả chuỗi ảnh như một video.
  - So sánh với bản gốc (MediaPipe) trên cùng dữ liệu thật.

## 12. Điểm tay rung, giật

- **Triệu chứng:** Các điểm vàng trên tay rung liên tục.
- **Cách khắc phục:** Thêm bộ lọc One Euro, giống cách MediaPipe làm, cho cả 21 điểm (`rust/src/smoothing.rs`).
  - Tay đứng yên: lọc mạnh.
  - Tay di chuyển nhanh: lọc nhẹ, nên ít trễ.
  - Đã thử nhiều bộ tham số trên dữ liệu thật, chọn `landmark_min_cutoff 0.5` và `landmark_beta 10`. Độ rung giảm khoảng 60%.
- **Lưu ý:** Ảnh 2 của người dùng (chụm kiểu chữ OK trong phòng tối) có khung xương lệch do giới hạn của model nhận dạng tay. Bộ lọc không sửa được lỗi hình dạng.

## 13. Chụm 5 ngón ở NAVIGATE khó giữ

- **Triệu chứng:** Thanh `HOLD` liên tục quay về 0.
- **Nguyên nhân:** Chụm 5 ngón khó giữ đúng ngưỡng, nhất là khi phòng tối.
- **Cách khắc phục:** Theo yêu cầu của người dùng, NAVIGATE dùng cùng cách chụm với ARROWS: ngón cái chạm ngón trỏ hoặc ngón giữa. Chỉ phần kéo ngang được tính: trái là Back, phải là Forward.

## 14. `Esc` cần cử chỉ dễ hơn

- **Yêu cầu:** Chạm đầu ngón trỏ với ngón giữa, rồi tách ra để bấm `Esc` một lần.
- **Cách làm:**
  - Đo trên dữ liệu thật: hai ngón khép có tỉ lệ khoảng 0.17–0.30, xòe chữ V khoảng 0.6–0.85.
  - Chọn ngưỡng chạm `< 0.30` và ngưỡng tách `> 0.55`.
  - Ngón áp út và ngón út phải gập, để xòe cả bàn tay không bấm nhầm.
  - Mô phỏng luật mới trên dữ liệu của 2 video: không có lần bấm nhầm nào khi đang ở NAVIGATE.

## 15. Nắm tay không thoát, không ngủ

- **Triệu chứng:** Nắm tay gần 10 giây mới vào được chế độ ngủ. Thanh trạng thái nhảy giữa `SLEEP x%` và `SELECT: 2 fingers`.
- **Nguyên nhân:** Model đọc nhầm nắm tay thành 1–4 ngón duỗi trong 1–2 khung hình. Mỗi lần đọc nhầm, bộ đếm thời gian giữ bị đặt lại về 0.
- **Cách đã thử và bỏ:** Đo nắm tay theo góc gập 3D của ngón. Cách này nhận nhầm tư thế chụm khi đang cuộn thành nắm tay, nên sẽ thoát chế độ ngoài ý muốn.
- **Cách khắc phục:** Bỏ qua khung đọc nhầm nếu 0.2 giây trước vẫn thấy nắm tay (`fist_grace_s`). Chỉ khung nắm tay thật mới hoàn thành việc thoát hoặc ngủ.
- **Kết quả:** Mô phỏng trên video: ngủ bằng nắm tay xong ở giây 4.8 thay vì giây 10. Mức 0.4 giây gây thoát nhầm khi đang cuộn, nên chọn 0.2.
- **Bài học:** Với tín hiệu nhiễu, thêm khoảng chịu lỗi ngắn tốt hơn đổi luật nhận dạng. Phải kiểm tra cả trường hợp nhận nhầm (thoát khi không muốn), không chỉ trường hợp nhận thiếu.

## 16. 4 lỗi do Gemini Neon tìm ra

Neon review ở chế độ chỉ đọc (`--mode plan`). Claude kiểm tra lại từng lỗi trên code trước khi sửa.

1. **Nặng nhất:** ở SCROLL, khung đọc nhầm trong 0.2 giây bỏ qua nhiễu vẫn đi vào bộ cuộn. App có thể cuộn trang đúng lúc đang thoát chế độ. Đã sửa: khung đọc nhầm không bao giờ tới bộ cuộn.
2. `Esc` vẫn chờ tách ngón sau khi người dùng bỏ tư thế 2 ngón. Một chữ V bất kỳ sau đó sẽ bấm `Esc`. Đã sửa: bỏ tư thế là hủy.
3. Phép so sánh hết hạn chờ `Esc` thiếu dung sai làm tròn (`TIME_EPS`). Đã sửa.
4. Một test cho thời gian chạy lùi. Đã sửa.

Đã thêm test cho từng lỗi. Code lỗi đã được tạm đưa lại để chắc test bắt được lỗi.

## 17. 6 điểm do Gemini Carbon tìm ra

Lần đầu Carbon High chạy quá 15 phút nên bị ngắt. Lần chạy lại với `--print-timeout 0` và phạm vi gọn hơn thì xong.

1. **Nặng nhất:** ở ARROWS/NAVIGATE, kéo xong rồi chỉ nhấc ngón cái (các ngón khác vẫn co) thì app hiểu là nắm tay. App xóa cú kéo và không bấm phím. Đã sửa: khi đang `ARMED`, app bấm phím trước, rồi mới tính nắm tay.
2. Khung bỏ qua nhiễu nắm tay xóa luôn tư thế chụm 5 ngón. Đã sửa.
3. Điểm tay bị làm mượt hai lần: One Euro rồi thêm EMA trong phần chụm. Hai lớp chồng nhau làm cú kéo nhanh bị hủy. Đã bỏ lớp EMA thứ hai.
4. Mất tay 1 khung trong lúc nắm tay xóa trạng thái giữ, nên app có thể tự ngủ khi người dùng chỉ muốn thoát chế độ. Đã sửa.
5. Vùng cắt tay có thể co về 0 và kẹt. Đã đặt kích thước tối thiểu 32 px.
6. Chọn chế độ chậm thêm 0.2 giây ngay sau khi thoát. Giữ nguyên, vì đây là cái giá chấp nhận được của việc bỏ qua nhiễu.

**Bài học:** Hai model review khác nhau tìm ra các lỗi khác nhau. Neon bỏ sót lỗi nặng nhất mà Carbon tìm thấy.

## 18. Chạy lệnh sai thư mục sau khi sắp xếp lại

- **Triệu chứng:** `uv run --project python ...` báo `Project directory 'python' does not exist`.
- **Nguyên nhân:** Lệnh chạy ở `D:\idea`, không phải thư mục gốc của repo.
- **Cách khắc phục:** Chạy ở `D:\idea\gesture-scroll`. Sau đó bản Python đã bị xóa khỏi repo. Bản Rust chạy trực tiếp bằng `gesture-scroll.exe`.

## Lỗi trong cách làm việc

| Lỗi | Hậu quả | Cách khắc phục |
|---|---|---|
| Gọi agy với cờ `--dangerously-skip-permissions` | Bộ phân loại an toàn chặn lệnh | Dùng `--mode accept-edits`, `--mode auto` hoặc `--mode plan` |
| Sau khi nén phiên, Claude tự code các bản sửa, không qua quy trình Neon lên kế hoạch, Hydrogen viết code | Tốn token phía Claude, ngược ý người dùng | Đã nhận lỗi. Neon và Carbon review lại toàn bộ phần đã sửa |
| Đọc ảnh tĩnh từ video thấy `ARMED -> CANCEL` và tưởng là lỗi | Suýt sửa nhầm một tính năng đang chạy đúng | Xem dày hơn (5 khung mỗi giây) trước khi kết luận |
| Kết luận Back/Forward lỗi vì trang không đổi | Thật ra trang thử không có lịch sử trình duyệt | Kiểm tra nút ←/→ của trình duyệt trước |
| Gọi `python` trong heredoc của bash trên Windows | Lệnh treo 2 phút vì `python` trỏ tới bản cài từ Microsoft Store | Luôn dùng `uv run python` và ghi script ra file trước |
| Phím được gửi vào cửa sổ đang chọn | Nếu vừa bấm vào cửa sổ xem trước, phím không tới trình duyệt | Ghi vào mục xử lý sự cố của README |

## Quy trình đã dùng để tìm lỗi

1. Người dùng quay video màn hình khi thử với tay thật.
2. Cắt các khung hình theo thời gian rồi ghép thành lưới để xem trạng thái app.
3. Chạy MediaPipe trên vùng cửa sổ xem trước để lấy 21 điểm tay thật.
4. Mô phỏng luật mới trên các điểm đó trước khi viết code Rust.
5. Viết test cho lỗi. Tạm đưa lại code cũ để chắc test bắt được lỗi.
6. Cho một model khác review ở chế độ chỉ đọc, rồi kiểm tra lại từng điểm trước khi sửa.
