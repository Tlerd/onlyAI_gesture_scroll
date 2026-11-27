# Kế hoạch triển khai `gesture-scroll`

Tài liệu này mô tả kế hoạch thiết kế và kiểm thử ứng dụng Python `gesture-scroll` trên Windows. Ứng dụng dùng webcam laptop để cuộn màn hình và điều hướng trình duyệt bằng cử chỉ tay.

## 1. Cấu trúc thư mục

Dự án dùng bố cục `src/` tiêu chuẩn với `pyproject.toml` và quản lý môi trường bằng `uv`.

```text
gesture-scroll/
├── .gitignore
├── .python-version
├── pyproject.toml
├── config.json
├── PLAN.md
├── README.md
├── models/
│   └── hand_landmarker.task
├── src/
│   └── gesture_scroll/
│       ├── __init__.py
│       ├── __main__.py
│       ├── types.py
│       ├── config.py
│       ├── gesture.py
│       ├── model_loader.py
│       ├── tracker.py
│       ├── win_input.py
│       ├── preview.py
│       └── app.py
└── tests/
    ├── conftest.py
    ├── test_gesture_poses.py
    ├── test_state_machine.py
    └── test_config.py
```

Vai trò của các tệp gốc:
- `.python-version`: Khóa phiên bản `3.12` để `uv` tự tạo môi trường tương thích MediaPipe.
- `pyproject.toml`: Khai báo dependencies (`mediapipe`, `opencv-python`), dev dependencies (`pytest`), và entry point `gesture-scroll`.
- `config.json`: Lưu cấu hình người dùng gồm độ nhạy, deadzone, chỉ số camera và tốc độ khung hình.
- `models/hand_landmarker.task`: Lưu file model MediaPipe tải tự động ở lần chạy đầu tiên và được bỏ qua trong `.gitignore`.
- `README.md`: Cung cấp hướng dẫn cài đặt, bảng cử chỉ, cấu hình và cách xử lý lỗi bằng tiếng Việt.

## 2. Các module và hàm

Thiết kế tách riêng phần xử lý cử chỉ thuần khỏi phần camera, MediaPipe và Windows I/O. Cách tách này giúp `pytest` kiểm thử toàn bộ logic mà không cần webcam.

### `src/gesture_scroll/types.py`
Module này định nghĩa các kiểu dữ liệu thuần không phụ thuộc thư viện ngoài.
- `Landmark(x: float, y: float, z: float)`: Biểu diễn một điểm mốc tay chuẩn hóa trong đoạn `[0.0, 1.0]`.
- `HandPose(Enum)`: Liệt kê các tư thế tay gồm `NONE`, `V_SIGN`, `FIST`, `OPEN_PALM`, `OTHER`.
- `AppMode(Enum)`: Liệt kê chế độ hoạt động gồm `ENABLED` và `DISABLED`.
- `GesturePhase(Enum)`: Liệt kê trạng thái chi tiết gồm `IDLE`, `SCROLLING`, `PAUSED`, `HOLDING_PALM`, `DISABLED`.
- `ActionType(Enum)`: Liệt kê hành động đầu ra gồm `NONE`, `SCROLL`, `SWIPE_BACK`, `SWIPE_FORWARD`, `TOGGLE_ENABLED`.
- `GestureAction`: Chứa `action_type`, `scroll_delta`, `phase`, `mode`, `anchor_y`, `hold_progress`, `status_text`.

### `src/gesture_scroll/config.py`
Module này đọc, hợp nhất giá trị mặc định và kiểm tra hợp lệ tệp `config.json`.
- `AppConfig`: Dataclass chứa tất cả tham số cấu hình.
- `default_config() -> AppConfig`: Trả về cấu hình mặc định an toàn.
- `load_config(path: Path) -> AppConfig`: Đọc `config.json`, điền giá trị mặc định cho trường thiếu, và kiểm tra miền giá trị.
- `validate_config(cfg: AppConfig) -> AppConfig`: Từ chối giá trị vô lý (ví dụ `fps <= 0` hoặc `deadzone < 0`) với thông báo lỗi rõ ràng.

Các khóa chính trong `config.json`:
- `sensitivity`: Hệ số tốc độ cuộn (mặc định `18.0`).
- `deadzone`: Vùng chết chuẩn hóa quanh điểm neo theo trục Y (mặc định `0.04`).
- `camera_index`: Chỉ số webcam OpenCV (mặc định `0`).
- `fps`: Tốc độ xử lý mục tiêu để tiết kiệm CPU (mặc định `15`).
- `smoothing_alpha`: Hệ số làm mượt mũ EMA trong `(0, 1]` (mặc định `0.35`).
- `palm_hold_seconds`: Thời gian giữ lòng bàn tay mở để bật hoặc tắt (mặc định `1.0`).
- `swipe_threshold`: Quãng đường ngang tối thiểu để tính là vuốt (mặc định `0.22`).
- `swipe_window_seconds`: Cửa sổ thời gian đo cú vuốt ngang (mặc định `0.35`).
- `swipe_cooldown_seconds`: Thời gian khóa giữa hai lần vuốt liên tiếp (mặc định `0.8`).
- `invert_scroll`: Đảo chiều cuộn khi cần (mặc định `false`).
- `flip_horizontal`: Lật gương khung hình webcam cho tự nhiên (mặc định `true`).
- `preview_width`, `preview_height`: Kích thước cửa sổ xem trước nhỏ gọn (mặc định `320` x `240`).

### `src/gesture_scroll/gesture.py`
Module này chứa toàn bộ toán học nhận diện cử chỉ và máy trạng thái thuần. Module không nhập `cv2`, `mediapipe`, `ctypes` hay đồng hồ hệ thống.
- `is_finger_extended(landmarks, tip_idx, pip_idx, wrist_idx=0) -> bool`: Kiểm tra ngón tay duỗi bằng so sánh khoảng cách từ cổ tay tới đầu ngón và khớp giữa.
- `classify_pose(landmarks: Sequence[Landmark]) -> HandPose`: Phân loại 21 điểm mốc thành `V_SIGN`, `FIST`, `OPEN_PALM`, hoặc `OTHER`.
- `hand_anchor_point(landmarks: Sequence[Landmark]) -> tuple[float, float]`: Tính tọa độ tâm bàn tay `(x, y)` ổn định từ cổ tay và các khớp gốc ngón (0, 5, 9, 13, 17).
- `apply_ema(prev: float | None, raw: float, alpha: float) -> float`: Tính giá trị làm mượt mũ theo công thức `alpha * raw + (1 - alpha) * prev`.
- `compute_scroll_delta(current_y, anchor_y, deadzone, sensitivity, dt, invert) -> float`: Trừ vùng chết khỏi độ lệch, nhân độ nhạy theo `dt`, trả về `0.0` khi nằm trong deadzone.
- `GestureEngine`: Lớp máy trạng thái lưu trạng thái nội bộ và bộ đệm lịch sử vị trí ngang.
  - `update(landmarks: Sequence[Landmark] | None, timestamp_s: float) -> GestureAction`: Nhận khung hình landmark kèm dấu thời gian và trả về hành động tương ứng.
  - `reset() -> None`: Đặt lại điểm neo, bộ làm mượt và bộ đếm giữ tay.

Quy tắc nhận diện bốn cử chỉ:
- `V_SIGN`: Ngón trỏ và ngón giữa duỗi. Ngón áp út và ngón út gập.
- `FIST`: Cả bốn ngón trỏ, giữa, áp út và út đều gập.
- `OPEN_PALM`: Cả bốn ngón trỏ, giữa, áp út và út đều duỗi.
- `OTHER`: Các tư thế còn lại.

### `src/gesture_scroll/model_loader.py`
Module này đảm bảo tệp model MediaPipe sẵn sàng trước khi mở webcam.
- `MODEL_URL`: `https://storage.googleapis.com/mediapipe-models/hand_landmarker/hand_landmarker/float16/1/hand_landmarker.task`.
- `ensure_model(model_path: Path, url: str = MODEL_URL) -> Path`: Kiểm tra tệp tồn tại và khác rỗng. Tải về tệp tạm `.tmp` rồi đổi tên nguyên tử nếu chưa có.

### `src/gesture_scroll/tracker.py`
Module này bao bọc MediaPipe Hand Landmarker (Tasks API).
- `HandTracker`: Khởi tạo `HandLandmarker` ở chế độ `RunningMode.VIDEO` với `num_hands=1`.
  - `detect(frame_rgb: np.ndarray, timestamp_ms: int) -> list[Landmark] | None`: Chạy suy luận trên khung hình RGB và chuyển kết quả sang danh sách 21 `Landmark` thuần.
  - `close() -> None`: Giải phóng tài nguyên MediaPipe.

### `src/gesture_scroll/win_input.py`
Module này thực thi hành động lên hệ điều hành Windows bằng `ctypes.windll.user32.SendInput`. Cách này không cần `pyautogui`, tránh lỗi fail-safe góc màn hình và cho phép cuộn mượt hơn.
- `InputController(Protocol)`: Giao diện gồm `scroll(delta: float)` và `navigate(direction: Literal["back", "forward"])`.
- `WindowsSendInputController`: Cài đặt `InputController` bằng Win32 `SendInput`.
  - `scroll(delta: float) -> None`: Cộng dồn phần dư thập phân vào bộ tích lũy, sau đó gửi `INPUT_MOUSE` với cờ `MOUSEEVENTF_WHEEL` khi đủ bước cuộn.
  - `navigate(direction: Literal["back", "forward"]) -> None`: Gửi tổ hợp `Alt+Left` (`VK_MENU` + `VK_LEFT`) hoặc `Alt+Right` (`VK_MENU` + `VK_RIGHT`) rồi nhả phím đúng thứ tự.

### `src/gesture_scroll/preview.py`
Module này vẽ lớp phủ trực quan và quản lý cửa sổ xem trước nhỏ luôn nổi trên cùng.
- `PreviewWindow`: Quản lý tên cửa sổ, kích thước và thuộc tính `cv2.WND_PROP_TOPMOST = 1`.
  - `render(frame_bgr, landmarks, action, fps_actual) -> bool`: Vẽ 21 điểm mốc, đường nối xương tay, vạch neo + vùng deadzone khi cuộn, thanh tiến độ giữ lòng bàn tay, và nhãn trạng thái. Trả về `False` khi người dùng nhấn `q`, nhấn `Esc`, hoặc bấm nút đóng cửa sổ.
  - `close() -> None`: Gọi `cv2.destroyWindow` an toàn.

### `src/gesture_scroll/app.py` và `src/gesture_scroll/__main__.py`
Module `app.py` ghép toàn bộ các thành phần trong vòng lặp ~15 fps.
- `FrameRateLimiter`: Tính thời gian ngủ còn lại bằng `time.monotonic()` để duy trì `target_fps` và giảm tải CPU.
- `open_camera(camera_index: int) -> cv2.VideoCapture`: Mở webcam bằng `cv2.CAP_DSHOW` trên Windows và tự lùi về backend mặc định nếu thất bại.
- `run_app(config_path: Path) -> int`: Tải cấu hình, đảm bảo model, mở webcam, chạy vòng lặp đọc khung hình -> lật gương -> `HandTracker.detect` -> `GestureEngine.update` -> `InputController` -> `PreviewWindow.render`, cuối cùng dọn dẹp trong khối `finally`.
- `main(argv: list[str] | None = None) -> int`: Xử lý tham số CLI (như `--config`) và gọi `run_app`.

## 3. Máy trạng thái cử chỉ

Máy trạng thái tách riêng hai lớp: chế độ toàn cục (`ENABLED` hoặc `DISABLED`) và pha hoạt động hiện tại (`IDLE`, `SCROLLING`, `PAUSED`, `HOLDING_PALM`).

```mermaid
stateDiagram-v2
    [*] --> IDLE
    IDLE --> SCROLLING: V_SIGN (lưu anchor_y)
    SCROLLING --> SCROLLING: V_SIGN (cuộn theo offset đã làm mượt)
    SCROLLING --> PAUSED: FIST (dừng cuộn, xóa anchor)
    SCROLLING --> IDLE: Mất tay hoặc OTHER
    PAUSED --> SCROLLING: V_SIGN (lưu anchor_y mới)
    PAUSED --> IDLE: Mất tay hoặc OTHER

    IDLE --> HOLDING_PALM: OPEN_PALM (tay giữ ổn định)
    PAUSED --> HOLDING_PALM: OPEN_PALM (tay giữ ổn định)
    SCROLLING --> HOLDING_PALM: OPEN_PALM (tay giữ ổn định)
    HOLDING_PALM --> DISABLED: Giữ đủ 1.0s (khi đang ENABLED)
    HOLDING_PALM --> IDLE: Nhả OPEN_PALM hoặc di chuyển mạnh

    DISABLED --> HOLDING_PALM: OPEN_PALM (tay giữ ổn định)
    HOLDING_PALM --> IDLE: Giữ đủ 1.0s (khi đang DISABLED)
```

Quy tắc chống nhiễu và xử lý xung đột giữa các cử chỉ:
1. **Khóa lặp khi giữ lòng bàn tay (palm-hold latch)**: Khi giữ `OPEN_PALM` đủ `1.0s`, hệ thống đảo `ENABLED <-> DISABLED` đúng một lần và đặt cờ `palm_latched = True`. Người dùng phải bỏ tư thế `OPEN_PALM` ít nhất một khung hình thì mới kích hoạt lần đảo tiếp theo.
2. **Tách biệt vuốt ngang và giữ lòng bàn tay**: Nếu bàn tay di chuyển nhanh hơn ngưỡng ổn định (ví dụ `|dx|` vượt `0.06` trong lúc đang đếm `HOLDING_PALM`), bộ đếm `1.0s` bị đặt lại. Khi đang `ENABLED`, không ở pha `FIST`/`SCROLLING`, và `|dx| >= swipe_threshold` trong cửa sổ `swipe_window_seconds` với `|dx| > 2 * |dy|`, hệ thống phát sự kiện `SWIPE_BACK` hoặc `SWIPE_FORWARD` rồi kích hoạt cooldown `0.8s`.
3. **Vùng chết và làm mượt khi cuộn**: Khi vào `SCROLLING`, hệ thống lưu `anchor_y` bằng vị trí Y đã làm mượt. Ở các khung hình sau, tính `offset = smoothed_y - anchor_y`. Nếu `|offset| <= deadzone`, trả về `scroll_delta = 0.0`. Nếu `|offset| > deadzone`, tính `effective = sign(offset) * (|offset| - deadzone)` để tốc độ tăng liên tục từ `0` thay vì giật cục.
4. **Mất bàn tay ngắn hạn**: Nếu khung hình không phát hiện tay, dừng cuộn ngay lập tức, đặt lại `anchor_y` và bộ đếm `HOLDING_PALM`, nhưng giữ nguyên chế độ `ENABLED`/`DISABLED`.
5. **Làm mượt chống nhấp nháy tư thế (pose debounce)**: Cho phép trễ 1-2 khung hình (tùy cấu hình, mặc định `2`) khi chuyển từ `V_SIGN` sang `OTHER` để tránh mất neo khi landmark rung nhẹ, nhưng luôn phản hồi tức thì với `FIST` để dừng cuộn an toàn.

## 4. Danh sách kiểm thử (`pytest`)

Toàn bộ bài kiểm thử chạy nhanh trong vài giây trên dữ liệu 21 điểm mốc giả lập, không cần webcam hay màn hình.

### `tests/conftest.py`
- Cung cấp các hàm sinh 21 điểm mốc tổng hợp: `make_v_sign(cx, cy)`, `make_fist(cx, cy)`, `make_open_palm(cx, cy)`, `make_other(cx, cy)`.
- Cung cấp fixture `default_engine()` khởi tạo `GestureEngine` với cấu hình xác định.

### `tests/test_gesture_poses.py`
- `test_classify_v_sign`: Xác nhận 21 điểm mốc chữ V trả về `HandPose.V_SIGN`.
- `test_classify_fist`: Xác nhận nắm đấm trả về `HandPose.FIST`.
- `test_classify_open_palm`: Xác nhận bàn tay mở trả về `HandPose.OPEN_PALM`.
- `test_classify_other_single_finger`: Xác nhận chỉ giơ một ngón trỏ trả về `HandPose.OTHER`.
- `test_classify_scale_invariant`: Xác nhận phân loại đúng khi bàn tay lớn hơn hoặc nhỏ hơn trong khung hình.
- `test_invalid_landmark_count_raises`: Xác nhận truyền sai số lượng điểm mốc (khác 21) báo `ValueError`.

### `tests/test_state_machine.py`
- `test_v_sign_sets_anchor_and_scrolls_zero_initially`: Khung hình `V_SIGN` đầu tiên lưu `anchor_y` và không cuộn.
- `test_scroll_within_deadzone_is_zero`: Di chuyển trong phạm vi `deadzone` tạo `scroll_delta == 0.0`.
- `test_scroll_speed_proportional_to_offset`: Độ lệch lớn hơn tạo `|scroll_delta|` lớn hơn và đúng dấu lên/xuống.
- `test_scroll_invert_flag`: Bật `invert_scroll=True` đảo dấu `scroll_delta`.
- `test_ema_smoothing_dampens_spike`: Một khung hình nhiễu đột biến bị làm mượt bởi `smoothing_alpha`.
- `test_fist_pauses_scrolling_and_clears_anchor`: Chuyển sang `FIST` dừng cuộn ngay và xóa `anchor_y`.
- `test_open_palm_hold_toggles_disabled_and_enabled`: Giữ `OPEN_PALM` dưới `1.0s` chưa đảo. Đạt `1.0s` thì đảo sang `DISABLED`. Giữ tiếp không đảo lặp. Thả ra rồi giữ lại `1.0s` để bật về `ENABLED`.
- `test_disabled_mode_ignores_scroll_and_swipe`: Khi đang `DISABLED`, cả `V_SIGN` và vuốt ngang đều không phát hành động cuộn hoặc điều hướng.
- `test_horizontal_swipe_left_and_right`: Dịch ngang nhanh trong cửa sổ `swipe_window_seconds` phát `SWIPE_BACK` hoặc `SWIPE_FORWARD` đúng hướng.
- `test_diagonal_or_slow_movement_does_not_swipe`: Di chuyển chậm hoặc chéo góc (`|dx| <= 2 * |dy|`) không kích hoạt vuốt.
- `test_swipe_respects_cooldown`: Vuốt liên tiếp trong thời gian `swipe_cooldown_seconds` chỉ phát một sự kiện.
- `test_fast_horizontal_motion_cancels_palm_hold`: Đang giữ `OPEN_PALM` mà vuốt ngang nhanh thì hủy bộ đếm `1.0s` và phát lệnh vuốt.
- `test_missing_hand_resets_transient_state_only`: Mất tay xóa `anchor_y` và tiến độ giữ tay nhưng giữ nguyên chế độ `ENABLED`/`DISABLED`.

### `tests/test_config.py`
- `test_load_missing_file_uses_defaults`: Khi không có `config.json`, trả về cấu hình mặc định.
- `test_load_partial_json_merges_defaults`: Tệp thiếu vài khóa vẫn giữ đúng giá trị mặc định cho khóa còn thiếu.
- `test_validate_rejects_invalid_values`: Các giá trị `fps <= 0`, `deadzone < 0`, `smoothing_alpha` ngoài `(0, 1]` gây `ValueError`.
- `test_malformed_json_raises_clear_error`: Tệp JSON sai cú pháp báo lỗi rõ vị trí tệp.

## 5. Các bước cài đặt

Máy hiện chỉ có Python `3.14.5` (64-bit) và đã có sẵn `uv` (`0.11.19`). Vì `mediapipe` chưa có wheel Windows chính thức cho Python 3.14, dự án dùng `uv` để tự động tải và tạo môi trường Python 3.12 độc lập.

1. Mở PowerShell tại thư mục `D:\idea\gesture-scroll`.
2. Đảm bảo tệp `.python-version` chứa `3.12` và `pyproject.toml` đặt `requires-python = ">=3.12,<3.13"`.
3. Chạy lệnh đồng bộ môi trường và cài đặt gói:
   ```powershell
   uv sync --extra dev
   ```
4. Kiểm tra phiên bản Python trong môi trường ảo (kỳ vọng `Python 3.12.x`):
   ```powershell
   uv run python --version
   ```

Lưu ý: Lần đầu chạy `uv sync`, `uv` sẽ tự động tải bản dựng Python 3.12 và tạo `.venv` trong thư mục dự án mà không ảnh hưởng tới Python 3.14 của hệ thống.

## 6. Lệnh chạy và lệnh kiểm tra

- **Chạy ứng dụng**:
  ```powershell
  uv run python -m gesture_scroll
  ```
- **Chạy với tệp cấu hình tùy chọn**:
  ```powershell
  uv run python -m gesture_scroll --config config.json
  ```
- **Một lệnh kiểm tra toàn bộ (check command)**:
  ```powershell
  uv run pytest -v
  ```

## 7. Rủi ro và hướng xử lý

| Rủi ro | Ảnh hưởng | Biện pháp giảm thiểu |
|---|---|---|
| `mediapipe` không có wheel cho Python 3.14 | Cài đặt thất bại trên Python hệ thống | Khóa Python 3.12 qua `.python-version` và `requires-python`, dùng `uv sync` tạo `.venv` riêng |
| Tải `hand_landmarker.task` bị gián đoạn hoặc mất mạng | Model bị lỗi một nửa khiến MediaPipe crash | Tải vào tệp `.tmp`, kiểm tra kích thước tối thiểu rồi đổi tên. In hướng dẫn tải thủ công nếu lỗi mạng |
| Xung đột giữa `OPEN_PALM` giữ 1s và vuốt ngang | Vuốt tay vô tình bật/tắt ứng dụng hoặc ngược lại | Hủy bộ đếm `HOLDING_PALM` khi vận tốc ngang vượt ngưỡng. Yêu cầu `|dx| > 2 * |dy|` và cooldown `0.8s` cho cú vuốt |
| Webcam khởi động chậm hoặc lỗi trên Windows Media Foundation | Trễ 5-10 giây khi mở hoặc trả khung hình đen | Ưu tiên mở bằng `cv2.CAP_DSHOW` trên Windows và tự fallback sang backend mặc định nếu thất bại |
| Gửi cuộn chuột/phím tắt vào ứng dụng chạy quyền Administrator | Windows UIPI chặn `SendInput` từ tiến trình thường | Ghi chú rõ trong `README.md` giới hạn UIPI của Windows và hướng dẫn chạy cùng mức quyền khi cần |
| `SendInput` gửi `Alt+Left`/`Alt+Right` bị dính phím `Alt` nếu lỗi giữa chừng | Phím `Alt` kẹt trên hệ thống | Luôn gửi sự kiện nhấn và nhả trong cùng một mảng `SendInput` nguyên tử |
| Điều kiện ánh sáng yếu hoặc tay ở rìa khung hình làm rung landmark | Cuộn bị giật hoặc thoát trạng thái `V_SIGN` đột ngột | Áp dụng EMA smoothing, deadzone trừ biên mượt, và debounce 1-2 khung hình khi mất nhận diện `V_SIGN` |
| Tiêu thụ CPU cao khi chạy nền liên tục | Laptop nóng và tốn pin | Giới hạn vòng lặp ở `15 fps` bằng `FrameRateLimiter` ngủ đúng khoảng thời gian còn lại và giảm độ phân giải suy luận |
