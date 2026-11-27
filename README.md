# gesture-scroll

Điều khiển máy tính Windows bằng cử chỉ tay qua webcam laptop.
Ứng dụng cuộn trang, bấm phím mũi tên, quay lại trang trước và bấm `Esc`.
Bạn không cần chạm vào chuột hoặc bàn phím.

Ứng dụng chạy hoàn toàn trên máy. Hình ảnh từ webcam không gửi đi đâu.

## Tính năng

- Ngủ mặc định. Ứng dụng bỏ qua mọi cử chỉ cho tới khi bạn giơ ngón cái để đánh thức.
- Chọn chế độ bằng số ngón tay: 1 ngón là cuộn, 2 ngón là phím mũi tên, 3 ngón là điều hướng.
- Mỗi thao tác bắt đầu bằng một tư thế kích hoạt rõ ràng. Tay để yên không gây ra lệnh nào.
- Cuộn liên tục, tốc độ tăng theo độ mở của hai ngón.
- Điểm tay được lọc chống rung, nên khung xương tay ít giật.
- Cửa sổ xem trước nhỏ luôn nằm trên cùng, hiển thị trạng thái hiện tại.

## Tải về và chạy ngay (không cần cài đặt)

1. Tải `gesture-scroll-rust-windows-x64.zip` (khoảng 16 MB) từ trang [Releases](https://github.com/Tlerd/onlyAI_gesture_scroll/releases/latest).
2. Giải nén toàn bộ file zip vào một thư mục.
3. Mở thư mục `gesture-scroll` và nháy đúp vào `gesture-scroll.exe`.

Nếu Windows hiện "Windows protected your PC", bấm **More info** rồi **Run anyway**.
Cảnh báo này xuất hiện vì file exe chưa được ký số.

- Bản tải về đã có sẵn mô hình nhận diện tay, nên chạy được cả khi không có mạng.
- Bản này không cần Python. Khi chạy, ứng dụng dùng khoảng 80 MB RAM.
- Để đổi cấu hình, sửa `config.json` nằm cạnh `gesture-scroll.exe`, rồi mở lại ứng dụng.
- Để thoát ứng dụng, chọn cửa sổ xem trước rồi nhấn `q` hoặc `Esc`. Bạn cũng có thể bấm nút đóng cửa sổ.

Yêu cầu: Windows 10 hoặc 11 (64-bit) và một webcam. Webcam laptop là đủ.

## Hướng dẫn nhanh

1. Chạy ứng dụng. Thanh trạng thái hiện `SLEEP`.
2. Giơ ngón cái 👍 và giữ 1 giây. Thanh trạng thái hiện `AWAKE | SELECT`.
3. Giơ 1 ngón trỏ và giữ 0.5 giây. Ứng dụng vào chế độ `SCROLL`.
4. Chụm ngón cái với ngón trỏ, rồi tách dần ra. Trang cuộn xuống.
5. Nắm tay 0.3 giây để thoát chế độ. Nắm tay thêm 1 giây để ứng dụng ngủ lại.

## Cử chỉ

Đếm ngón tay không tính ngón cái.
Thời gian giữ trong bảng là giá trị trong `config.json` đi kèm.

### Ngủ và thức

| Đánh thức | Ngủ, thoát chế độ |
|:---:|:---:|
| <img src="docs/gestures/wake-thumbs-up.png" width="140" alt="Giơ ngón cái"> | <img src="docs/gestures/fist-exit-sleep.png" width="140" alt="Nắm tay"> |
| Giơ ngón cái, giữ 1 giây | Nắm tay |

| Cử chỉ | Kết quả |
|---|---|
| Giơ ngón cái 👍, giữ yên 1 giây | Đánh thức ứng dụng (`SLEEP` sang `AWAKE`) |
| Nắm tay 1 giây khi chưa chọn chế độ | Cho ứng dụng ngủ |
| Không thao tác trong 10 giây | Ứng dụng tự ngủ và bỏ chế độ đang chọn |

Khi ngủ, ứng dụng chạy 10 khung hình mỗi giây để tiết kiệm CPU.

### Chọn và thoát chế độ

| Chế độ 1: `SCROLL` | Chế độ 2: `ARROWS` | Chế độ 3: `NAVIGATE` |
|:---:|:---:|:---:|
| <img src="docs/gestures/mode-1-finger.png" width="140" alt="Giơ 1 ngón"> | <img src="docs/gestures/mode-2-fingers.png" width="140" alt="Giơ 2 ngón"> | <img src="docs/gestures/mode-3-fingers.png" width="140" alt="Giơ 3 ngón"> |
| Giơ 1 ngón | Giơ 2 ngón | Giơ 3 ngón |

| Cử chỉ | Kết quả |
|---|---|
| Giơ 1 ngón (trỏ), giữ 0.5 giây | Chế độ `SCROLL`: cuộn trang |
| Giơ 2 ngón (trỏ, giữa), giữ 0.5 giây | Chế độ `ARROWS`: phím mũi tên |
| Giơ 3 ngón (trỏ, giữa, áp út), giữ 0.5 giây | Chế độ `NAVIGATE`: Back, Forward, `Esc` |
| Nắm tay 0.3 giây | Thoát chế độ, quay lại bước chọn |

Sau khi chọn, chế độ bị khóa.
Đổi dáng tay hoặc đưa tay ra khỏi camera không làm đổi chế độ.
Chỉ nắm tay mới thoát chế độ.

Trong phòng tối, camera đôi khi đọc nhầm nắm tay thành vài ngón duỗi trong một khoảnh khắc.
Ứng dụng bỏ qua các lần đọc nhầm ngắn hơn 0.2 giây, nên bạn chỉ cần giữ nắm tay.

### Chế độ 1: `SCROLL` (cuộn trang)

| Cuộn xuống | Cuộn lên |
|:---:|:---:|
| <img src="docs/gestures/scroll-down-pinch-index.png" width="140" alt="Chụm ngón cái với ngón trỏ rồi tách ra"> | <img src="docs/gestures/scroll-up-pinch-middle.png" width="140" alt="Chụm ngón cái với ngón giữa rồi tách ra"> |
| Chụm cái và trỏ, rồi tách ra | Chụm cái và giữa, rồi tách ra |

| Cử chỉ | Kết quả |
|---|---|
| Chụm ngón cái với ngón trỏ, rồi tách ra | Cuộn xuống |
| Chụm ngón cái với ngón giữa, rồi tách ra | Cuộn lên |
| Tách hai ngón rộng hơn | Cuộn nhanh hơn |
| Chụm lại cặp ngón đang dùng | Dừng cuộn, giữ nguyên hướng. Mở ra để cuộn tiếp |
| Đang cuộn, chụm cặp ngón còn lại | Đổi hướng cuộn |

Khi hai ngón chụm và đứng yên, thanh trạng thái hiện `SCROLLING ... 0.0 (LOCKED)`.
Đây là trạng thái bình thường: tốc độ cuộn bằng 0 cho tới khi bạn tách ngón ra.

Nếu cả năm đầu ngón chụm sát nhau, ứng dụng hiện `AMBIGUOUS` và chờ.
Ứng dụng chỉ chọn hướng khi một cặp ngón tách rõ khỏi cặp kia.

### Chế độ 2: `ARROWS` (phím mũi tên)

Thao tác theo kiểu "chụm, kéo, thả":

<img src="docs/gestures/arrows-clutch-drag.png" width="140" alt="Co ngón, chạm ngón cái vào ngón giữa, rồi kéo theo 4 hướng">

1. Co các ngón và chạm đầu ngón cái vào đầu ngón trỏ hoặc ngón giữa. Chụm cả năm đầu ngón cũng được.
2. Giữ yên 0.5 giây. Thanh trạng thái hiện `ARMED`.
3. Giữ tư thế đó và kéo tay sang trái, phải, lên hoặc xuống. Thanh trạng thái hiện hướng, ví dụ `ARMED -> RIGHT`.
4. Nhấc ngón cái ra hoặc mở tay. Ứng dụng bấm phím mũi tên theo hướng đó đúng 1 lần.

Nếu kéo chưa đủ xa, thanh trạng thái hiện `CANCEL` và ứng dụng không bấm phím.
Muốn bấm lần nữa, lặp lại từ bước 1.

### Chế độ 3: `NAVIGATE` (điều hướng)

| Back, Forward | `Esc` |
|:---:|:---:|
| <img src="docs/gestures/navigate-clutch-drag.png" width="140" alt="Chạm ngón cái vào ngón giữa rồi kéo trái hoặc phải"> | <img src="docs/gestures/esc-touch-spread.png" width="140" alt="Chạm đầu ngón trỏ với ngón giữa rồi tách thành chữ V"> |
| Chụm như `ARROWS`, kéo trái hoặc phải, rồi thả | Chạm đầu ngón trỏ với ngón giữa, rồi tách thành chữ V |

Back và Forward dùng cùng cách chụm với chế độ `ARROWS`:

1. Chạm đầu ngón cái vào đầu ngón trỏ hoặc ngón giữa, hoặc chụm cả năm đầu ngón.
2. Giữ yên 0.5 giây. Thanh trạng thái hiện `ARMED`.
3. Kéo tay sang trái hoặc sang phải. Ứng dụng chỉ tính phần kéo ngang, nên kéo hơi chéo vẫn được.
4. Nhấc ngón cái ra hoặc mở tay. Kéo trái là Back (`Alt+Left`), kéo phải là Forward (`Alt+Right`).

Bấm `Esc`:

1. Giơ ngón trỏ và ngón giữa, gập ngón áp út và ngón út.
2. Chạm hai đầu ngón trỏ và ngón giữa vào nhau. Thanh trạng thái hiện `ESC: SPREAD`.
3. Tách hai ngón thành chữ V trong vòng 1.5 giây. Ứng dụng bấm `Esc` đúng 1 lần.

Muốn bấm `Esc` lần nữa, chạm hai đầu ngón lại rồi tách ra.
Nếu bạn bỏ tư thế hai ngón trước khi tách, ứng dụng hủy lần bấm đó.

## Thanh trạng thái

| Hiển thị | Ý nghĩa |
|---|---|
| `SLEEP \| Thumbs up 1s` | Ứng dụng đang ngủ. Giơ ngón cái để đánh thức |
| `SLEEP \| WAKE 60%` | Đang đếm thời gian giữ ngón cái |
| `AWAKE \| SELECT` | Đang chờ bạn chọn chế độ |
| `AWAKE \| SLEEP 60%` | Đang nắm tay để cho ứng dụng ngủ |
| `SELECT: 2 fingers 60%` | Đang đếm thời gian giữ số ngón |
| `SCROLL \| ...`, `ARROWS \| ...`, `NAVIGATE \| ...` | Chế độ đang khóa và bước hiện tại |
| `HOLD 60%` | Đang đếm thời gian giữ tư thế chụm |
| `ARMED -> LEFT` | Đã sẵn sàng. Thả tay để bấm phím theo hướng hiển thị |
| `ESC: SPREAD` | Hai đầu ngón đang chạm. Tách thành chữ V để bấm `Esc` |
| `EXIT 60%` | Đang nắm tay để thoát chế độ |

## Cấu hình

Chỉnh tệp `config.json` cạnh `gesture-scroll.exe`, rồi khởi động lại ứng dụng.
Tệp thiếu khóa nào thì ứng dụng dùng giá trị mặc định cho khóa đó.

### Các khóa thường chỉnh

| Khóa | Giá trị | Ý nghĩa |
|---|---|---|
| `mode_select_hold_s` | `0.5` | Thời gian giữ số ngón để chọn chế độ (giây) |
| `clutch_hold_s` | `0.5` | Thời gian giữ tư thế chụm trước khi kéo (giây) |
| `wake_hold_s` | `1.0` | Thời gian giữ ngón cái để đánh thức (giây) |
| `sleep_after_idle_s` | `10.0` | Thời gian không thao tác trước khi tự ngủ (giây). `0` tắt tự ngủ |
| `arrow_threshold` | `0.08` | Khoảng kéo tối thiểu để bấm phím (tỉ lệ so với khung hình) |
| `pinch_sensitivity` | `12.0` | Độ nhạy cuộn |
| `pinch_max_speed` | `12.0` | Tốc độ cuộn tối đa (nấc cuộn mỗi giây) |
| `invert_scroll` | `false` | Đặt `true` để đảo chiều cuộn |
| `landmark_min_cutoff` | `0.5` | Mức chống rung điểm tay. Giảm xuống để mượt hơn |
| `landmark_beta` | `10.0` | Độ bám khi tay di chuyển nhanh. Tăng lên nếu thấy trễ |
| `camera_index` | `0` | Số thứ tự webcam. Đổi sang `1` nếu máy có nhiều camera |
| `fps` | `30` | Số khung hình mỗi giây khi thức. Giảm xuống `15` để tiết kiệm pin |

### Các khóa nâng cao

| Khóa | Giá trị | Ý nghĩa |
|---|---|---|
| `mode_exit_hold_s` | `0.3` | Thời gian nắm tay để thoát chế độ (giây) |
| `fist_grace_s` | `0.2` | Thời gian bỏ qua khi camera đọc nhầm nắm tay (giây) |
| `mode_timeout_s` | `0.0` | `0`: mất tay bao lâu cũng giữ chế độ. Số lớn hơn `0`: tự thoát sau số giây đó |
| `sleep_fist_hold_s` | `1.0` | Thời gian nắm tay để cho ứng dụng ngủ (giây) |
| `sleep_fps` | `10` | Số khung hình mỗi giây khi ngủ |
| `bunch_ratio` | `0.25` | Ngưỡng nhận tư thế chụm năm ngón. Tăng lên nếu ứng dụng khó nhận |
| `esc_touch_ratio` | `0.30` | Ngưỡng nhận hai đầu ngón trỏ và giữa đang chạm. Tăng lên nếu khó nhận |
| `esc_spread_ratio` | `0.55` | Ngưỡng nhận hai ngón đã tách thành chữ V |
| `esc_window_s` | `1.5` | Thời gian tối đa từ lúc chạm tới lúc tách để bấm `Esc` (giây) |
| `pinch_close_ratio` | `0.35` | Ngưỡng nhận hai ngón đang chụm. Tăng lên nếu ứng dụng khó nhận |
| `pinch_open_ratio` | `0.45` | Ngưỡng nhận hai ngón đã mở |
| `pinch_ambiguity_margin` | `0.15` | Khoảng cách tối thiểu giữa hai cặp ngón để chọn hướng cuộn. Giảm xuống nếu hay gặp `AMBIGUOUS` |
| `lost_hand_grace_s` | `0.3` | Thời gian mất tay ngắn mà ứng dụng vẫn giữ thao tác (giây) |
| `step_timeout_s` | `2.0` | Thời gian tối đa từ lúc chụm tới lúc tách ngón khi cuộn (giây) |
| `pinch_min_hand_size` | `0.03` | Kích thước bàn tay tối thiểu để lọc khung hình lỗi |
| `smoothing_alpha` | `0.35` | Mức làm mượt tốc độ cuộn, trong khoảng `(0, 1]` |
| `flip_horizontal` | `true` | Lật gương hình webcam |
| `preview_width`, `preview_height` | `320`, `240` | Kích thước cửa sổ xem trước |

Bản Rust chỉ có bộ cử chỉ `"modes"`, nên `gesture_mode` phải là `"modes"`.
Các khóa `esc_hold_s`, `sensitivity`, `deadzone`, `palm_hold_seconds` và `swipe_*` chỉ dùng cho bản Python cũ.

## Xử lý sự cố

- **Webcam ra màn hình đen hoặc mở sai camera:** Đổi `camera_index` sang `1` hoặc `2`. Đóng các ứng dụng khác đang dùng webcam.
- **Giơ ngón cái mà ứng dụng không thức:** Giơ ngón cái thẳng đứng và gập chặt bốn ngón còn lại. Giữ tay trong khung hình và đủ sáng.
- **Bấm phím nhưng trang không phản ứng:** Ứng dụng gửi phím vào cửa sổ đang được chọn. Bấm vào trình duyệt trước, không bấm vào cửa sổ xem trước.
- **Back hoặc Forward không đổi trang:** Trang hiện tại phải có lịch sử. Nếu nút ← hoặc → của trình duyệt đang mờ, không có trang để quay lại.
- **Không cuộn hoặc không bấm phím được trong một cửa sổ:** Windows chặn ứng dụng thường gửi phím vào cửa sổ chạy quyền Administrator. Chạy `gesture-scroll.exe` với quyền Administrator nếu bạn cần điều khiển các cửa sổ đó.
- **Nhận diện chập chờn hoặc khung xương lệch:** Tăng ánh sáng phía trước mặt và giữ cả bàn tay trong khung hình.
- **Tốc độ khung hình thấp:** Trong phòng tối, webcam tự giảm còn khoảng 15 khung hình mỗi giây. Tăng ánh sáng để có lại 30.

## Dành cho nhà phát triển

Mã nguồn chính là bản Rust trong thư mục `rust/`.
Xem [rust/README.md](rust/README.md) để biết cách dựng mô hình ONNX, kiểm thử, dựng và đóng gói.

Tóm tắt các lệnh (chạy trong thư mục `rust/`):

```powershell
cargo test --release
```

```powershell
cargo build --release
```

Đóng gói file zip phát hành (chạy ở thư mục gốc, kết quả nằm trong `build/`):

```powershell
powershell -ExecutionPolicy Bypass -File rust\build-release.ps1
```

Cấu trúc mã nguồn trong `rust/src/`:

| Tệp | Vai trò |
|---|---|
| `app.rs` | Vòng lặp chính: đọc camera, nhận diện tay, gửi lệnh |
| `camera.rs` | Đọc webcam trên một luồng riêng |
| `palm.rs`, `landmark.rs`, `tracker.rs` | Tìm lòng bàn tay, cắt vùng tay, chạy mô hình 21 điểm, theo dõi tay giữa các khung hình |
| `smoothing.rs` | Bộ lọc One Euro chống rung cho 21 điểm tay |
| `modes.rs` | Bộ cử chỉ `modes`: ngủ và thức, chọn chế độ, phím mũi tên, điều hướng |
| `pinch.rs` | Cuộn bằng chụm ngón |
| `win_input.rs` | Gửi lệnh cuộn và phím bằng Win32 `SendInput` |
| `preview.rs`, `font.rs` | Cửa sổ xem trước và thanh trạng thái |
| `config.rs` | Đọc và kiểm tra `config.json` |

### Bản Python cũ

Bản Python đầu tiên nằm trong `python/` và vẫn chạy được.
Bản này có thêm bộ cử chỉ `"pinch"` và `"classic"`, nhưng `NAVIGATE` và `Esc` vẫn dùng cách cũ.
Xem [python/README.md](python/README.md) để biết cách chạy và kiểm thử.

### Cấu trúc thư mục

| Thư mục | Nội dung |
|---|---|
| `rust/` | Bản chính (Rust): mã nguồn, script đóng gói, script dựng mô hình ONNX |
| `python/` | Bản Python cũ: mã nguồn, kiểm thử, script đóng gói |
| `docs/gestures/` | Ảnh minh họa cử chỉ trong README |
| `docs/plans/` | Kế hoạch thiết kế của từng phiên bản |
| `docs/README-windows.txt` | Hướng dẫn ngắn đi kèm file zip phát hành |
| `tools/gesture-renderer/` | Công cụ dựng ảnh minh họa bằng three.js |
| `config.json` | Cấu hình mặc định, dùng chung cho cả hai bản |

### Ảnh minh họa cử chỉ

Ảnh trong `docs/gestures/` được dựng bằng three.js trong `tools/gesture-renderer/`.
Để dựng lại ảnh sau khi chỉnh tư thế tay:

1. Chạy máy chủ nhỏ ở thư mục gốc:

```powershell
uv run --no-project python tools/gesture-renderer/serve.py
```

2. Mở `http://127.0.0.1:8765/` để xem trước, hoặc `http://127.0.0.1:8765/?save=1` để ghi đè các tệp PNG.
