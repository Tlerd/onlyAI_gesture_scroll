# gesture-scroll

Ứng dụng Windows dùng webcam laptop để cuộn màn hình và điều hướng trình duyệt bằng cử chỉ tay.

## Yêu cầu hệ thống

- Hệ điều hành Windows 10 hoặc Windows 11.
- Đã cài đặt `uv` và webcam hoạt động.
- Kết nối mạng ở lần chạy đầu tiên để tự động tải mô hình MediaPipe (`hand_landmarker.task`).

## Cài đặt

1. Mở PowerShell tại thư mục dự án `gesture-scroll`.
2. Đồng bộ môi trường Python 3.12 và các gói phụ thuộc:

```powershell
uv sync --extra dev
```

3. Kiểm tra phiên bản Python trong môi trường ảo:

```powershell
uv run python --version
```

## Chạy ứng dụng

- Chạy với cấu hình mặc định (`config.json`):

```powershell
uv run python -m gesture_scroll
```

- Chạy với tệp cấu hình riêng:

```powershell
uv run python -m gesture_scroll --config path\to\config.json
```

- Ứng dụng ẩn log `INFO` và `WARNING` của MediaPipe. Để xem log này khi gỡ lỗi, thêm cờ `--verbose`:

```powershell
uv run python -m gesture_scroll --verbose
```

- Nhấn `q`, `Esc`, hoặc bấm nút đóng trên cửa sổ xem trước để thoát.

## Bảng cử chỉ

### Chế độ mặc định (`modes`)

Ứng dụng mặc định dùng chế độ `modes` với lớp ngủ/thức (`SLEEP` / `AWAKE`) bảo vệ bên ngoài, sau đó chọn và khóa một trong ba chế độ con bằng số ngón tay đang duỗi (không tính ngón cái):

| Giai đoạn | Thao tác tay | Kết quả |
|---|---|---|
| Đánh thức (`SLEEP -> AWAKE`) | Giơ ngón cái hướng lên (`Thumbs up`) giữ yên `1.0` giây | Chuyển sang trạng thái `AWAKE` và bắt đầu chọn chế độ |
| Ngủ thủ công (`AWAKE -> SLEEP`) | Nắm đấm giữ `1.0` giây khi đang ở màn hình chọn `AWAKE` | Quay về trạng thái `SLEEP` (giảm tốc độ xuống `sleep_fps`) |
| Tự động ngủ | Không có hoạt động liên tục trong `10.0` giây (`sleep_after_idle_s`) | Tự về `SLEEP` và bỏ chế độ đang khóa (tạm dừng khi đang giữ/cuộn/nạp clutch) |
| Chọn `SCROLL` | Giơ 1 ngón (trỏ) giữ `1.0` giây | Khóa vào chế độ cuộn `SCROLL` |
| Chọn `ARROWS` | Giơ 2 ngón (trỏ + giữa) giữ `1.0` giây | Khóa vào chế độ phím mũi tên `ARROWS` |
| Chọn `NAVIGATE` | Giơ 3 ngón (trỏ + giữa + áp út) giữ `1.0` giây | Khóa vào chế độ điều hướng `NAVIGATE` |
| Chờ chọn | Giơ 4 ngón hoặc giơ ngón cái khi đang `AWAKE` | Giữ ở trạng thái chọn `AWAKE \| SELECT` |
| Thoát chế độ | Chỉ nắm đấm giữ `0.3` giây. Đưa tay ra khỏi camera vẫn giữ chế độ | Mở khóa và quay lại màn hình chọn `AWAKE \| SELECT` |

Chi tiết điều khiển trong từng chế độ con khi đã khóa:

- **`SCROLL`**: Dùng nguyên bộ điều khiển `PinchGestureEngine` (chụm `(4, 8)` rồi mở để cuộn xuống, chụm `(4, 12)` rồi mở để cuộn lên, khép để dừng).
- **`ARROWS`**: Co các ngón và chạm đầu ngón cái vào đầu ngón trỏ hoặc ngón giữa (hoặc chụm cả 5 đầu ngón), rồi giữ yên `1.0` giây (`clutch_hold_s`) để nạp điểm neo (`ARMED`). Kéo sang trái/phải/lên/xuống vượt `arrow_threshold` (`0.08`) theo trục trội. Mở ngón cái ra (2 khung hình liên tiếp) để bấm `Left`, `Right`, `Up`, hoặc `Down` đúng 1 lần. Kéo `<= arrow_threshold` sẽ hủy không bấm phím.
- **`NAVIGATE`**: Chụm 5 đầu ngón tay giữ yên `1.0` giây để nạp (`ARMED`), kéo sang trái hoặc phải vượt `arrow_threshold` rồi xòe 5 ngón để gửi `Alt+Left` (`BACK`) hoặc `Alt+Right` (`FWD`). Kéo dọc hoặc kéo `<= arrow_threshold` sẽ hủy. Giữ ổn định chụm ngón cái-trỏ `(4, 8)` (`< 0.35`, ngón giữa tách rõ) trong `0.3` giây (`esc_hold_s`) để nhấn `Esc` một lần mỗi lần chụm (mở đạt `>= 0.45` để nhả chốt).

### Chế độ tùy chọn `pinch`

Để dùng trực tiếp chế độ `pinch` không qua bước chọn ngón, đặt `"gesture_mode": "pinch"` trong `config.json`:

| Trạng thái | Thao tác tay | Kết quả |
|---|---|---|
| `IDLE -> PINCHED (DOWN)` | Chụm rõ đầu ngón cái và đầu ngón trỏ `(4, 8)` (`< pinch_close_ratio`) trong khi cặp `(4, 12)` mở đủ biên (`>= pinch_close_ratio + pinch_ambiguity_margin`) | Khóa hướng cuộn xuống (`DOWN`) |
| `IDLE -> PINCHED (UP)` | Chụm rõ đầu ngón cái và đầu ngón giữa `(4, 12)` (`< pinch_close_ratio`) trong khi cặp `(4, 8)` mở đủ biên (`>= pinch_close_ratio + pinch_ambiguity_margin`) | Khóa hướng cuộn lên (`UP`) |
| `IDLE` (`AMBIGUOUS`) | Cả hai cặp cùng chụm hoặc cặp còn lại chưa vượt ngưỡng `pinch_close_ratio + pinch_ambiguity_margin` | Chờ ở `IDLE`, chưa khóa hướng |
| `PINCHED -> SCROLLING` | Mở rộng cặp ngón đang khóa đạt `>= pinch_open_ratio` | Cuộn liên tục theo độ mở của cặp ngón đang khóa |

Quy tắc điều khiển, đổi hướng và hủy trong chế độ `pinch`:

- **Khép ngón để dừng, giữ nguyên khóa**: Khi đang `SCROLLING`, khép cặp đang khóa xuống `<= pinch_close_ratio` sẽ đưa tốc độ về `0.0` ngay lập tức nhưng vẫn giữ hướng đã khóa; mở lại cặp đó để tiếp tục cuộn cùng hướng.
- **Đổi hướng trực tiếp**: Khi đang ở `PINCHED` hoặc `SCROLLING`, mở cặp đang khóa đạt `>= pinch_close_ratio + pinch_ambiguity_margin` và chụm rõ cặp còn lại (`< pinch_close_ratio`) sẽ chuyển thẳng sang `PINCHED` với hướng mới và đặt lại thời gian chờ `step_timeout_s`.
- **Trạng thái `AMBIGUOUS`**: Nếu hai ngón chụm quá sát nhau khi bắt đầu từ `IDLE`, cửa sổ xem trước hiển thị `AMBIGUOUS` và không khóa hướng cho tới khi một cặp tách rõ.
- **Hủy bằng nắm đấm hoặc điều kiện an toàn**: Nắm chặt cả bàn tay (`FIST`), bàn tay quá nhỏ (`< pinch_min_hand_size`), hết `step_timeout_s` khi đang ở `PINCHED`, hoặc mất tay quá `lost_hand_grace_s` sẽ đặt lại về `IDLE`.
- Các cử chỉ của chế độ `classic` không hoạt động ở chế độ `pinch`.

### Chế độ cổ điển (`classic`)

Để quay lại bộ cử chỉ cũ, đặt `"gesture_mode": "classic"` trong `config.json`.

| Cử chỉ | Điều kiện nhận diện | Hành động |
|---|---|---|
| Chữ V (`V_SIGN`) | Duỗi ngón trỏ và ngón giữa, gập hai ngón còn lại | Đặt điểm neo khi bắt đầu và cuộn lên/xuống theo độ lệch dọc |
| Nắm đấm (`FIST`) | Gập cả bốn ngón trỏ, giữa, áp út và út | Tạm dừng cuộn ngay lập tức và xóa điểm neo |
| Lòng bàn tay mở (`OPEN_PALM`) | Duỗi cả bốn ngón, giữ yên trong 1.0 giây | Bật hoặc tắt chế độ điều khiển (`ENABLED` / `DISABLED`) |
| Vuốt sang trái | Di chuyển ngang nhanh về bên trái trong 0.35 giây | Quay lại trang trước (`Alt+Left`) |
| Vuốt sang phải | Di chuyển ngang nhanh về bên phải trong 0.35 giây | Tiến tới trang sau (`Alt+Right`) |

## Cấu hình (`config.json`)

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `gesture_mode` | `"modes"` | Chọn bộ máy cử chỉ (`"modes"`, `"pinch"`, hoặc `"classic"`) |
| `mode_select_hold_s` | `1.0` | Thời gian giữ số ngón tay (giây) để khóa chế độ trong `modes` |
| `mode_exit_hold_s` | `0.3` | Thời gian giữ nắm đấm (giây) để thoát chế độ trong `modes` |
| `mode_timeout_s` | `0.0` | `0` nghĩa là chỉ nắm tay mới thoát chế độ, mất tay bao lâu cũng giữ chế độ. Đặt số giây lớn hơn `0` để tự thoát khi mất tay quá thời gian đó |
| `arrow_threshold` | `0.08` | Độ lệch chuẩn hóa theo trục trội để nhấn phím mũi tên trong `ARROWS` hoặc điều hướng trong `NAVIGATE` |
| `wake_hold_s` | `1.0` | Thời gian giữ yên cử chỉ giơ ngón cái (giây) để đánh thức từ `SLEEP` |
| `sleep_after_idle_s` | `10.0` | Thời gian nhàn rỗi (giây) trước khi tự ngủ và bỏ chế độ khóa (`0` = tắt tự ngủ) |
| `sleep_fist_hold_s` | `1.0` | Thời gian giữ nắm đấm (giây) để ngủ thủ công khi đang `AWAKE` chưa khóa chế độ |
| `sleep_fps` | `10` | Tốc độ khung hình tối đa khi ở trạng thái `SLEEP` |
| `bunch_ratio` | `0.25` | Ngưỡng tỉ lệ `dist(tip, centroid) / hand_size` tối đa để nhận diện chụm 5 đầu ngón |
| `clutch_hold_s` | `1.0` | Thời gian giữ yên chụm 5 ngón (giây) để nạp `ARMED` trong `ARROWS` và `NAVIGATE` |
| `esc_hold_s` | `0.3` | Thời gian giữ yên chụm ngón cái-trỏ (giây) để nhấn `Esc` trong `NAVIGATE` |
| `pinch_close_ratio` | `0.35` | Ngưỡng tỉ lệ `dist / hand_size` dưới mức này là chụm ngón hoặc dừng cuộn về `0` |
| `pinch_open_ratio` | `0.45` | Tỉ lệ mở cặp đang khóa để chuyển từ `PINCHED` sang `SCROLLING` |
| `pinch_ambiguity_margin` | `0.15` | Biên cách ly tối thiểu cho cặp còn lại (`>= pinch_close_ratio + pinch_ambiguity_margin`) để tránh nhận nhầm hướng |
| `pinch_sensitivity` | `12.0` | Hệ số đổi độ mở ngón thành tốc độ cuộn (notches/giây) |
| `pinch_max_speed` | `12.0` | Tốc độ cuộn tối đa (notches/giây) |
| `lost_hand_grace_s` | `0.3` | Thời gian chờ (giây) giữ trạng thái khi tạm mất tay |
| `step_timeout_s` | `2.0` | Thời gian chờ mở ngón tối đa (giây) ở trạng thái `PINCHED` |
| `pinch_min_hand_size` | `0.03` | Độ dài tối thiểu của trục `0 -> 9` để lọc khung hình lỗi |
| `sensitivity` | `18.0` | Hệ số tốc độ cuộn của chế độ `classic` |
| `deadzone` | `0.04` | Vùng chết quanh điểm neo theo trục dọc của chế độ `classic` |
| `camera_index` | `0` | Chỉ số webcam OpenCV |
| `fps` | `30` | Tốc độ khung hình tối đa. Giảm xuống `15` để tiết kiệm CPU và pin |
| `smoothing_alpha` | `0.35` | Hệ số làm mượt EMA trong đoạn `(0, 1]` |
| `palm_hold_seconds` | `1.0` | Thời gian giữ lòng bàn tay để bật hoặc tắt ở chế độ `classic` |
| `swipe_threshold` | `0.22` | Quãng đường ngang tối thiểu để tính cú vuốt ở chế độ `classic` |
| `swipe_window_seconds` | `0.35` | Cửa sổ thời gian đo cú vuốt ngang ở chế độ `classic` |
| `swipe_cooldown_seconds` | `0.8` | Thời gian khóa giữa hai lần vuốt liên tiếp ở chế độ `classic` |
| `invert_scroll` | `false` | Đảo chiều cuộn khi đặt `true` |
| `flip_horizontal` | `true` | Lật gương khung hình webcam |
| `preview_width` | `320` | Chiều rộng cửa sổ xem trước |
| `preview_height` | `240` | Chiều cao cửa sổ xem trước |

## Chạy kiểm thử

Chạy toàn bộ bài kiểm thử đơn vị mà không cần webcam:

```powershell
uv run pytest -v
```

## Xử lý sự cố

- **Lỗi không tải được `hand_landmarker.task`**: Kiểm tra kết nối mạng rồi chạy lại ứng dụng. Nếu mạng bị chặn, tải thủ công từ [Google Storage](https://storage.googleapis.com/mediapipe-models/hand_landmarker/hand_landmarker/float16/1/hand_landmarker.task) và lưu vào `models/hand_landmarker.task`.
- **Webcam mở chậm hoặc ra khung hình đen**: Đổi `camera_index` trong `config.json` sang `1` hoặc `2`, và tắt các ứng dụng khác đang chiếm webcam.
- **Không cuộn được trong cửa sổ đang mở**: Windows UIPI chặn tiến trình thường gửi `SendInput` vào cửa sổ chạy quyền Administrator. Hãy chạy PowerShell với quyền Administrator nếu bạn cần điều khiển các cửa sổ đó.
- **Nhận diện chập chờn khi thiếu sáng**: Tăng ánh sáng phía trước, đặt bàn tay gọn trong khung hình, hoặc tăng nhẹ `deadzone`.
