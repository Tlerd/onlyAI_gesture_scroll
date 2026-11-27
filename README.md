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
- Cửa sổ xem trước nhỏ luôn nằm trên cùng, hiển thị trạng thái hiện tại.

## Tải về và chạy ngay (không cần cài đặt)

1. Tải `gesture-scroll-windows-x64.zip` từ trang [Releases](https://github.com/Tlerd/onlyAI_gesture_scroll/releases/latest).
2. Giải nén toàn bộ file zip vào một thư mục.
3. Mở thư mục `gesture-scroll` và nháy đúp vào `gesture-scroll.exe`.

Nếu Windows hiện "Windows protected your PC", bấm **More info** rồi **Run anyway**.
Cảnh báo này xuất hiện vì file exe chưa được ký số.

Bản tải về đã có sẵn mô hình MediaPipe, nên chạy được cả khi không có mạng.
Để đổi cấu hình, sửa `config.json` nằm cạnh `gesture-scroll.exe`.

Phần còn lại của tài liệu dành cho người muốn chạy từ mã nguồn.

## Yêu cầu

- Windows 10 hoặc Windows 11.
- Webcam (webcam laptop là đủ).
- [`uv`](https://docs.astral.sh/uv/) để cài Python và các gói. `uv` tự tải Python 3.12, nên máy không cần cài Python sẵn.
- Kết nối mạng ở lần chạy đầu tiên. Ứng dụng tải mô hình MediaPipe (`hand_landmarker.task`, khoảng 7.8 MB).

## Cài đặt

1. Cài `uv` nếu máy chưa có:

```powershell
winget install --id=astral-sh.uv -e
```

2. Tải mã nguồn về máy:

```powershell
git clone https://github.com/Tlerd/onlyAI_gesture_scroll.git
```

```powershell
cd onlyAI_gesture_scroll
```

3. Cài môi trường Python 3.12 và các gói phụ thuộc:

```powershell
uv sync
```

## Chạy ứng dụng

```powershell
uv run python -m gesture_scroll
```

- Một cửa sổ xem trước nhỏ mở ra, kèm hình webcam và thanh trạng thái.
- Nhấn `q` hoặc `Esc` khi cửa sổ xem trước đang được chọn để thoát. Bạn cũng có thể bấm nút đóng cửa sổ.
- Để dùng tệp cấu hình khác, thêm `--config path\to\config.json`.
- Để xem log của MediaPipe khi gỡ lỗi, thêm `--verbose`.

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

Nếu cả năm đầu ngón chụm sát nhau, ứng dụng hiện `AMBIGUOUS` và chờ.
Ứng dụng chỉ chọn hướng khi một cặp ngón tách rõ khỏi cặp kia.

### Chế độ 2: `ARROWS` (phím mũi tên)

Thao tác theo kiểu "chụm, kéo, thả":

<img src="docs/gestures/arrows-clutch-drag.png" width="140" alt="Co ngón, chạm ngón cái vào ngón giữa, rồi kéo theo 4 hướng">

1. Co các ngón và chạm đầu ngón cái vào đầu ngón trỏ hoặc ngón giữa. Chụm cả năm đầu ngón cũng được.
2. Giữ yên 0.5 giây. Thanh trạng thái hiện `ARMED`.
3. Giữ tư thế đó và kéo tay sang trái, phải, lên hoặc xuống. Thanh trạng thái hiện hướng, ví dụ `ARMED -> RIGHT`.
4. Mở ngón cái ra. Ứng dụng bấm phím mũi tên theo hướng đó đúng 1 lần.

Nếu kéo chưa đủ xa, thanh trạng thái hiện `CANCEL` và ứng dụng không bấm phím.
Muốn bấm lần nữa, lặp lại từ bước 1.

### Chế độ 3: `NAVIGATE` (điều hướng)

| Back, Forward | `Esc` |
|:---:|:---:|
| <img src="docs/gestures/navigate-bunch-drag.png" width="140" alt="Chụm 5 đầu ngón rồi kéo trái hoặc phải"> | <img src="docs/gestures/esc-pinch-hold.png" width="140" alt="Chụm ngón cái với ngón trỏ và giữ"> |
| Chụm 5 ngón, kéo trái hoặc phải, rồi mở tay | Chụm cái và trỏ, giữ 0.3 giây |

| Cử chỉ | Kết quả |
|---|---|
| Chụm cả năm đầu ngón, giữ 0.5 giây, kéo sang trái, rồi mở tay | Back (`Alt+Left`) |
| Chụm cả năm đầu ngón, giữ 0.5 giây, kéo sang phải, rồi mở tay | Forward (`Alt+Right`) |
| Chụm ngón cái với ngón trỏ, giữ yên 0.3 giây | `Esc`, một lần cho mỗi lần chụm |

Kéo lên, kéo xuống hoặc kéo chưa đủ xa sẽ hủy thao tác.

## Thanh trạng thái

| Hiển thị | Ý nghĩa |
|---|---|
| `SLEEP \| Thumbs up 1s` | Ứng dụng đang ngủ. Giơ ngón cái để đánh thức |
| `SLEEP \| WAKE 60%` | Đang đếm thời gian giữ ngón cái |
| `AWAKE \| SELECT` | Đang chờ bạn chọn chế độ |
| `SELECT: 2 fingers 60%` | Đang đếm thời gian giữ số ngón |
| `SCROLL \| ...`, `ARROWS \| ...`, `NAVIGATE \| ...` | Chế độ đang khóa và bước hiện tại |
| `HOLD 60%` | Đang đếm thời gian giữ tư thế chụm |
| `ARMED -> LEFT` | Đã sẵn sàng. Mở tay để bấm phím theo hướng hiển thị |
| `EXIT 60%` | Đang nắm tay để thoát chế độ |

## Cấu hình

Chỉnh tệp `config.json` ở thư mục gốc, rồi khởi động lại ứng dụng.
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
| `camera_index` | `0` | Số thứ tự webcam. Đổi sang `1` nếu máy có nhiều camera |
| `fps` | `30` | Số khung hình mỗi giây khi thức. Giảm xuống `15` để tiết kiệm pin |

### Các khóa nâng cao

| Khóa | Giá trị | Ý nghĩa |
|---|---|---|
| `gesture_mode` | `"modes"` | Bộ cử chỉ: `"modes"`, `"pinch"` hoặc `"classic"` |
| `mode_exit_hold_s` | `0.3` | Thời gian nắm tay để thoát chế độ (giây) |
| `mode_timeout_s` | `0.0` | `0`: mất tay bao lâu cũng giữ chế độ. Số lớn hơn `0`: tự thoát sau số giây đó |
| `sleep_fist_hold_s` | `1.0` | Thời gian nắm tay để cho ứng dụng ngủ (giây) |
| `sleep_fps` | `10` | Số khung hình mỗi giây khi ngủ |
| `bunch_ratio` | `0.25` | Ngưỡng nhận tư thế chụm năm ngón. Tăng lên nếu ứng dụng khó nhận |
| `esc_hold_s` | `0.3` | Thời gian giữ chụm để bấm `Esc` (giây) |
| `pinch_close_ratio` | `0.35` | Ngưỡng nhận hai ngón đang chụm. Tăng lên nếu ứng dụng khó nhận |
| `pinch_open_ratio` | `0.45` | Ngưỡng nhận hai ngón đã mở |
| `pinch_ambiguity_margin` | `0.15` | Khoảng cách tối thiểu giữa hai cặp ngón để chọn hướng cuộn. Giảm xuống nếu hay gặp `AMBIGUOUS` |
| `lost_hand_grace_s` | `0.3` | Thời gian mất tay ngắn mà ứng dụng vẫn giữ thao tác (giây) |
| `step_timeout_s` | `2.0` | Thời gian tối đa từ lúc chụm tới lúc tách ngón khi cuộn (giây) |
| `pinch_min_hand_size` | `0.03` | Kích thước bàn tay tối thiểu để lọc khung hình lỗi |
| `smoothing_alpha` | `0.35` | Mức làm mượt chuyển động, trong khoảng `(0, 1]` |
| `flip_horizontal` | `true` | Lật gương hình webcam |
| `preview_width`, `preview_height` | `320`, `240` | Kích thước cửa sổ xem trước |

Các khóa `sensitivity`, `deadzone`, `palm_hold_seconds`, `swipe_threshold`, `swipe_window_seconds` và `swipe_cooldown_seconds` chỉ dùng cho chế độ `classic`.

## Bộ cử chỉ khác

Đặt `gesture_mode` trong `config.json` để đổi bộ cử chỉ.

- `"pinch"`: chỉ có cuộn, giống chế độ 1. Không có bước ngủ, thức hay chọn chế độ.
- `"classic"`: bộ cử chỉ đầu tiên.
  - Giơ chữ V rồi đưa tay lên hoặc xuống để cuộn.
  - Nắm tay để dừng.
  - Giữ bàn tay mở 1 giây để bật hoặc tắt.
  - Vuốt ngang nhanh để Back hoặc Forward.

## Xử lý sự cố

- **Không tải được `hand_landmarker.task`:** Kiểm tra kết nối mạng rồi chạy lại. Nếu mạng bị chặn, tải tệp từ [Google Storage](https://storage.googleapis.com/mediapipe-models/hand_landmarker/hand_landmarker/float16/1/hand_landmarker.task) và lưu vào `models/hand_landmarker.task`.
- **Webcam ra màn hình đen hoặc mở sai camera:** Đổi `camera_index` sang `1` hoặc `2`. Đóng các ứng dụng khác đang dùng webcam.
- **Giơ ngón cái mà ứng dụng không thức:** Giơ ngón cái thẳng đứng và gập chặt bốn ngón còn lại. Giữ tay trong khung hình và đủ sáng.
- **Không cuộn hoặc không bấm phím được trong một cửa sổ:** Windows chặn ứng dụng thường gửi phím vào cửa sổ chạy quyền Administrator. Chạy PowerShell với quyền Administrator nếu bạn cần điều khiển các cửa sổ đó.
- **Nhận diện chập chờn:** Tăng ánh sáng phía trước mặt và giữ cả bàn tay trong khung hình.
- **Tốc độ khung hình thấp:** Trong phòng tối, webcam tự giảm còn khoảng 15 khung hình mỗi giây. Tăng ánh sáng để có lại 30.

## Dành cho nhà phát triển

Cài thêm gói kiểm thử rồi chạy toàn bộ kiểm thử. Kiểm thử không cần webcam:

```powershell
uv sync --extra dev
```

```powershell
uv run pytest -q
```

Cấu trúc mã nguồn trong `src/gesture_scroll/`:

| Tệp | Vai trò |
|---|---|
| `app.py` | Vòng lặp chính: đọc camera, nhận diện tay, gửi lệnh |
| `camera.py` | Đọc webcam trên một luồng riêng |
| `tracker.py` | Gọi MediaPipe Hand Landmarker |
| `modes.py` | Bộ cử chỉ `modes`: ngủ và thức, chọn chế độ, phím mũi tên, điều hướng |
| `pinch.py` | Bộ cử chỉ cuộn bằng chụm ngón |
| `gesture.py` | Bộ cử chỉ `classic` |
| `win_input.py` | Gửi lệnh cuộn và phím bằng Win32 `SendInput` |
| `preview.py` | Cửa sổ xem trước và thanh trạng thái |
| `config.py` | Đọc và kiểm tra `config.json` |

Các tệp `PLAN*.md` ghi lại kế hoạch thiết kế của từng phiên bản.

Để đóng gói bản exe và file zip phát hành (kết quả nằm trong `build/`):

```powershell
powershell -ExecutionPolicy Bypass -File packaging\build.ps1
```

Ảnh minh họa cử chỉ trong `docs/gestures/` được dựng bằng three.js trong `tools/gesture-renderer/`.
Để dựng lại ảnh sau khi chỉnh tư thế tay:

1. Chạy máy chủ nhỏ ở thư mục gốc:

```powershell
uv run python tools/gesture-renderer/serve.py
```

2. Mở `http://127.0.0.1:8765/` để xem trước, hoặc `http://127.0.0.1:8765/?save=1` để ghi đè các tệp PNG.
