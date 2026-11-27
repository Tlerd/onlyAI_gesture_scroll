# Kế hoạch triển khai chế độ cử chỉ `modes` (`PLAN-modes.md`)

Tài liệu này mô tả kế hoạch bổ sung chế độ cử chỉ mới `modes` cho ứng dụng `gesture-scroll`.
Giá trị `gesture_mode = "modes"` sẽ trở thành cấu hình mặc định mới.
Hai chế độ `pinch` và `classic` giữ nguyên hoàn toàn mã nguồn và hành vi hiện có.
Toàn bộ bộ máy mới nằm trong module thuần Python và không phụ thuộc OpenCV hay MediaPipe.

## 1. Các tệp cần thêm và chỉnh sửa

### Tệp thêm mới

- `src/gesture_scroll/modes.py`:
  - Thêm hàm thuần `count_extended_fingers(landmarks: Sequence[Landmark]) -> int` đếm số ngón đang duỗi trong 4 ngón trỏ, giữa, áp út và út.
  - Hàm này dùng `is_finger_extended` từ `gesture.py` và bỏ qua hoàn toàn ngón cái `(1..4)`.
  - Thêm lớp nội bộ `_ArrowsSubEngine` cho chế độ `ARROWS`:
    - Làm mượt tâm bàn tay `hand_anchor_point(landmarks)` bằng `apply_ema` với `smoothing_alpha`.
    - Lưu điểm neo khi vào chế độ và khi tay quay lại vùng trung tâm.
    - Tính độ lệch trên trục trội, xử lý gương theo `flip_horizontal`, lặp phím theo `arrow_repeat_delay_s` và `arrow_repeat_interval_s`, và tái kích hoạt khi khoảng cách về `<= arrow_threshold * 0.5`.
  - Thêm lớp nội bộ `_NavigateSubEngine` cho chế độ `NAVIGATE`:
    - Tái sử dụng quy tắc vuốt ngang và bộ khóa cấu hình `swipe_threshold`, `swipe_window_seconds`, `swipe_cooldown_seconds` của chế độ `classic` để phát `SWIPE_BACK` và `SWIPE_FORWARD`.
    - Nhận diện chụm ngón cái và ngón trỏ bằng `pair_ratio(landmarks, 4, 8) < pinch_close_ratio` để phát `ActionType.KEY_PRESS` với `key_name = "esc"` đúng một lần mỗi lần chụm.
    - Mở khóa chốt `Esc` khi `pair_ratio(landmarks, 4, 8) >= pinch_open_ratio` để chống rung.
  - Thêm lớp `ModesGestureEngine` tuân thủ `GestureEngineProtocol`:
    - Khi chưa khóa chế độ, chỉ đếm ngón tay để chọn `SCROLL` (1 ngón), `ARROWS` (2 ngón), hoặc `NAVIGATE` (3 ngón) sau thời gian giữ `mode_select_hold_s`.
    - Bỏ qua 0 ngón và 4 ngón khi chọn chế độ.
    - Khi đã khóa chế độ, ngừng đếm ngón và ủy quyền xử lý khung hình cho bộ máy con tương ứng.
    - Tái sử dụng nguyên vẹn `PinchGestureEngine` bên trong chế độ `SCROLL`.
    - Thoát chế độ về trạng thái chọn khi nắm đấm (`is_fist_pose`) đủ `mode_exit_hold_s` hoặc mất tay lâu hơn `mode_timeout_s`.
- `tests/test_modes_state_machine.py`:
  - Bổ sung bộ kiểm thử đơn vị thuần Python dùng điểm mốc giả lập cho toàn bộ hành vi của `ModesGestureEngine`, `_ArrowsSubEngine`, `_NavigateSubEngine`, và `WindowsSendInputController.press_key`.

### Tệp chỉnh sửa

- `src/gesture_scroll/types.py`:
  - Thêm `ActionType.KEY_PRESS = "key_press"`.
  - Thêm `GesturePhase.SELECTING = "selecting"` và `GesturePhase.ACTIVE = "active"`.
  - Thêm enum `LockedMode` gồm `SCROLL = "scroll"`, `ARROWS = "arrows"`, và `NAVIGATE = "navigate"`.
  - Thêm ba trường tùy chọn có giá trị mặc định vào `GestureAction`:
    - `key_name: str | None = None`
    - `active_mode: LockedMode | None = None`
    - `anchor_x: float | None = None`
  - Giữ nguyên mọi trường cũ, mọi thành viên enum cũ, và quy ước dấu của `scroll_delta` (số dương cuộn trang lên).
- `src/gesture_scroll/config.py`:
  - Đổi giá trị mặc định của `gesture_mode` từ `"pinch"` sang `"modes"`.
  - Thêm 6 khóa cấu hình mới vào `AppConfig`:
    - `mode_select_hold_s: float = 0.5`
    - `mode_exit_hold_s: float = 0.3`
    - `mode_timeout_s: float = 3.0`
    - `arrow_threshold: float = 0.08`
    - `arrow_repeat_delay_s: float = 0.5`
    - `arrow_repeat_interval_s: float = 0.15`
  - Cập nhật `validate_config` để chấp nhận `"modes"`, `"pinch"`, `"classic"` và kiểm tra miền hợp lệ của 6 khóa mới.
  - Giữ nguyên cơ chế `known_fields` trong `load_config` để nạp an toàn các tệp `config.json` cũ.
- `src/gesture_scroll/win_input.py`:
  - Thêm các mã phím ảo Win32 `VK_ESCAPE = 0x1B`, `VK_UP = 0x26`, `VK_DOWN = 0x28` cùng bảng ánh xạ `_KEY_VK_MAP` cho `"left"`, `"right"`, `"up"`, `"down"`, và `"esc"`.
  - Thêm kiểu `KeyName = Literal["left", "right", "up", "down", "esc"]`.
  - Thêm phương thức `press_key(self, key: KeyName) -> None` vào `InputController` và `WindowsSendInputController`.
  - Gửi đồng thời sự kiện nhấn phím và nhả phím (`KEYEVENTF_KEYUP`) trong một lệnh `SendInput` duy nhất (`INPUT * 2`).
- `src/gesture_scroll/app.py`:
  - Cập nhật `create_gesture_engine` để trả về `ModesGestureEngine(cfg)` khi `cfg.gesture_mode == "modes"`.
  - Giữ nguyên hai nhánh `"pinch"` và `"classic"`.
  - Cập nhật `_dispatch_action` để xử lý `ActionType.KEY_PRESS` bằng cách gọi `controller.press_key(action.key_name)`.
  - Truyền `arrow_threshold=cfg.arrow_threshold` vào `PreviewWindow`.
- `src/gesture_scroll/preview.py`:
  - Nhận thêm tham số tùy chọn `arrow_threshold: float = 0.08` trong `__init__`.
  - Khi `action.phase == GesturePhase.SELECTING`, hiển thị chuỗi tiến trình chọn dạng `"SELECT: 2 fingers 60%"` trên thanh tiêu đề và vẽ thanh tiến trình ở cạnh dưới.
  - Khi `action.active_mode is not None`, hiển thị tên chế độ đã khóa (`SCROLL`, `ARROWS`, `NAVIGATE`) kèm trạng thái nội bộ trên thanh tiêu đề.
  - Khi đang giữ nắm đấm để thoát chế độ (`hold_progress > 0.0` và `action.active_mode is not None`), vẽ thanh tiến trình thoát ở cạnh dưới.
  - Khi ở chế độ `ARROWS` và có `anchor_x`, `anchor_y`, vẽ dấu thập điểm neo và vùng ngưỡng `arrow_threshold` để người dùng quan sát trực quan.
  - Giữ nguyên toàn bộ hiển thị của hai chế độ `pinch` và `classic` (khi `active_mode is None` và không ở `SELECTING`).
- `src/gesture_scroll/__init__.py`:
  - Xuất thêm `ModesGestureEngine` và `LockedMode` trong `__all__`.
- `config.json`:
  - Đổi `"gesture_mode"` thành `"modes"` và bổ sung 6 khóa mới với giá trị mặc định.
- `README.md`:
  - Thêm bảng cử chỉ tiếng Việt cho chế độ mặc định mới `modes` (chọn chế độ, khóa, thoát, `SCROLL`, `ARROWS`, `NAVIGATE`).
  - Chuyển mục `pinch` thành chế độ tùy chọn bên cạnh `classic`.
  - Cập nhật bảng cấu hình `config.json` với giá trị mặc định mới của `gesture_mode` và 6 khóa mới.
- `tests/conftest.py`:
  - Thêm hàm tạo điểm mốc `make_fingers(count, thumb_extended=True, cx=0.5, cy=0.5, scale=1.0)`.
  - Thêm hàm `make_one_finger_middle_on_thumb(cx=0.5, cy=0.5, scale=1.0)` mô phỏng ngón trỏ duỗi và ngón giữa gập chạm ngón cái.
  - Thêm fixture `modes_engine`.
  - Giữ nguyên tất cả hàm tạo tay và fixture cũ.
- `tests/test_config.py`:
  - Cập nhật bài kiểm thử mặc định từ `"pinch"` sang `"modes"` và kiểm tra 6 giá trị mặc định mới.
  - Thêm ca kiểm thử `validate_config` từ chối giá trị sai của 6 khóa mới.
  - Thêm ca kiểm thử `create_gesture_engine` chọn đúng `ModesGestureEngine`, `PinchGestureEngine`, và `GestureEngine`.
  - Thêm ca kiểm thử nạp tệp `config.json` cũ (thiếu khóa mới hoặc chứa khóa đời trước).

### Các tệp giữ nguyên không sửa

- `src/gesture_scroll/gesture.py`, `src/gesture_scroll/pinch.py`, `src/gesture_scroll/camera.py`, `src/gesture_scroll/tracker.py`, `src/gesture_scroll/model_loader.py`, `src/gesture_scroll/native_logs.py`, `src/gesture_scroll/__main__.py`.
- `tests/test_camera.py`, `tests/test_gesture_poses.py`, `tests/test_state_machine.py`, `tests/test_pinch_state_machine.py`.

## 2. Máy trạng thái (Mermaid)

### Vòng đời chọn, khóa và thoát chế độ (`ModesGestureEngine`)

```mermaid
stateDiagram-v2
    [*] --> IDLE

    IDLE --> SELECTING: Dem duoc 1, 2, hoac 3 ngon
    IDLE --> IDLE: 0 ngon, 4 ngon, tay qua nho, hoac mat tay

    SELECTING --> SELECTING: Giu cung so ngon, thoi gian < mode_select_hold_s
    SELECTING --> IDLE: Doi ve 0/4 ngon, tay qua nho, hoac mat tay
    SELECTING --> LOCKED_SCROLL: Giu 1 ngon >= mode_select_hold_s
    SELECTING --> LOCKED_ARROWS: Giu 2 ngon >= mode_select_hold_s
    SELECTING --> LOCKED_NAVIGATE: Giu 3 ngon >= mode_select_hold_s

    LOCKED_SCROLL --> LOCKED_SCROLL: Uy quyen PinchGestureEngine hoac mat tay <= mode_timeout_s
    LOCKED_ARROWS --> LOCKED_ARROWS: Xu ly neo/phim mui ten hoac mat tay <= mode_timeout_s
    LOCKED_NAVIGATE --> LOCKED_NAVIGATE: Xu ly vuot/Esc hoac mat tay <= mode_timeout_s

    LOCKED_SCROLL --> IDLE: Nam dam >= mode_exit_hold_s hoac mat tay > mode_timeout_s
    LOCKED_ARROWS --> IDLE: Nam dam >= mode_exit_hold_s hoac mat tay > mode_timeout_s
    LOCKED_NAVIGATE --> IDLE: Nam dam >= mode_exit_hold_s hoac mat tay > mode_timeout_s
```

### Quy tắc chi tiết của từng giai đoạn

1. **Đếm ngón tay và chọn chế độ (khi chưa khóa)**:
   - Nếu `landmarks is None` hoặc `hand_size(landmarks) < pinch_min_hand_size`, xóa trạng thái chọn và trả về `IDLE`.
   - Tính `count = count_extended_fingers(landmarks)` chỉ trên 4 ngón `(8, 6)`, `(12, 10)`, `(16, 14)`, `(20, 18)`.
   - Nếu `count` bằng `0` hoặc `4`, xóa bộ đếm giữ và trả về `IDLE` với `status_text = "SELECT"`.
   - Nếu `count` bằng `1`, `2`, hoặc `3`:
     - Đặt lại `_select_hold_start = timestamp_s` mỗi khi `count` đổi giá trị.
     - Tính `progress = min(1.0, (timestamp_s - _select_hold_start) / mode_select_hold_s)`.
     - Khi `elapsed < mode_select_hold_s`, trả về `GesturePhase.SELECTING`, `hold_progress = progress`, và `status_text = f"SELECT: {count} {'finger' if count == 1 else 'fingers'} {int(progress * 100)}%"`.
     - Khi `elapsed >= mode_select_hold_s`, khóa chế độ tương ứng (`1 -> SCROLL`, `2 -> ARROWS`, `3 -> NAVIGATE`) và khởi tạo mới bộ máy con.
   - Ở khung hình vừa khóa chế độ, không chuyển tiếp khung hình chọn đó vào bộ máy con để tránh kích hoạt nhầm hành động.
   - Khi chưa khóa, `PinchGestureEngine` không chạy nên tư thế giơ 1 ngón với ngón giữa gập lên ngón cái không gây lỗi `PINCHED (UP)`.

2. **Khóa chế độ và điều kiện thoát**:
   - Khi một chế độ đã khóa, `ModesGestureEngine` không chạy `count_extended_fingers` nên mọi thay đổi hình dạng bàn tay đều giữ nguyên chế độ hiện tại.
   - Nếu `landmarks is None`:
     - Đặt `_fist_hold_start = None`.
     - Tính `absence = max(0.0, timestamp_s - _last_hand_seen_ts)`.
     - Nếu `absence > mode_timeout_s`, thoát chế độ, đặt lại bộ máy con, và trả về `IDLE` (`status_text = "NO HAND"`).
     - Nếu `absence <= mode_timeout_s`, giữ nguyên chế độ đã khóa và chuyển tiếp `landmarks = None` cho bộ máy con áp dụng `lost_hand_grace_s`.
   - Nếu có bàn tay hợp lệ (`hand_size >= pinch_min_hand_size`):
     - Cập nhật `_last_hand_seen_ts = timestamp_s`.
     - Kiểm tra nắm đấm thoát bằng `is_fist_pose(landmarks, pinch_close_ratio)` để không nhầm thao tác chụm ngón với nắm đấm.
     - Khi `is_fist_pose` đúng:
       - Khởi tạo `_fist_hold_start = timestamp_s` ở khung đầu tiên của nắm đấm.
       - Nếu `timestamp_s - _fist_hold_start >= mode_exit_hold_s`, thoát ngay về `IDLE` và đặt lại bộ máy con.
       - Nếu chưa đủ `mode_exit_hold_s`:
         - Trong `SCROLL`, vẫn chuyển tiếp vào `PinchGestureEngine` để cơ chế hủy cuộn tức thì bằng nắm đấm tiếp tục hoạt động.
         - Trong `ARROWS` và `NAVIGATE`, tạm chặn phát phím mũi tên, vuốt, hoặc `Esc` trong lúc giữ nắm đấm để tránh kích hoạt nhầm.
     - Khi `is_fist_pose` sai, đặt `_fist_hold_start = None` và ủy quyền cho bộ máy con.

3. **Chế độ `SCROLL`**:
   - Khởi tạo một `PinchGestureEngine(self.config)` mới mỗi lần khóa vào `SCROLL`.
   - Ủy quyền trực tiếp `inner = self._scroll_engine.update(landmarks, timestamp_s)`.
   - Giữ nguyên `action_type`, `scroll_delta`, `phase`, `locked_direction`, và `scroll_speed` từ `inner`.
   - Gắn `active_mode = LockedMode.SCROLL` và định dạng `status_text = f"SCROLL | {inner.status_text}"` (hoặc hiển thị tiến trình thoát nếu đang giữ nắm đấm).

4. **Chế độ `ARROWS`**:
   - Làm mượt `(raw_x, raw_y) = hand_anchor_point(landmarks)` qua `apply_ema` với `smoothing_alpha`.
   - Khung đầu tiên sau khi vào chế độ (hoặc sau khi bộ máy con tự đặt lại vì mất tay quá `lost_hand_grace_s`) lưu `_anchor = (smoothed_x, smoothed_y)` và `_armed = True`.
   - Xử lý gương theo đúng chuỗi tọa độ của `app.py`:
     - `app.py` lật khung hình ngang trước khi chạy MediaPipe khi `flip_horizontal = True`.
     - Khi `flip_horizontal = True`, đưa tay sang phải của người dùng làm `smoothed_x` tăng (`raw_dx > 0`).
     - Khi `flip_horizontal = False`, đưa tay sang phải của người dùng làm `smoothed_x` giảm (`raw_dx < 0`).
     - Vì vậy tính `dx = raw_dx if flip_horizontal else -raw_dx` và `dy = smoothed_y - anchor_y`.
   - Chọn trục trội:
     - Nếu `abs(dx) >= abs(dy)`, hướng là `"right"` khi `dx > 0` và `"left"` khi `dx < 0`, với `dom_offset = abs(dx)`.
     - Nếu `abs(dy) > abs(dx)`, hướng là `"down"` khi `dy > 0` và `"up"` khi `dy < 0`, với `dom_offset = abs(dy)`.
   - Khi `_armed == True`:
     - Nếu `dom_offset > arrow_threshold`, phát `ActionType.KEY_PRESS` với `key_name`, đặt `_armed = False`, lưu `_active_key = key_name`, và đặt `_next_repeat_ts = timestamp_s + arrow_repeat_delay_s`.
   - Khi `_armed == False`:
     - Nếu khoảng cách Euclidean `hypot(dx, dy) <= arrow_threshold * 0.5`, tái kích hoạt `_armed = True`, cập nhật điểm neo mới `_anchor = (smoothed_x, smoothed_y)`, và xóa trạng thái lặp.
     - Nếu chưa về vùng trung tâm, `dom_offset > arrow_threshold`, và `key_name == _active_key`:
       - Khi `_next_repeat_ts is not None` và `timestamp_s >= _next_repeat_ts`, phát lại `ActionType.KEY_PRESS` với `_active_key` và đặt `_next_repeat_ts = timestamp_s + arrow_repeat_interval_s`.
     - Nếu tay rời khỏi vùng vượt ngưỡng hoặc đổi hướng mà chưa qua vùng trung tâm, dừng lặp và chờ tay về vùng trung tâm để tái kích hoạt.
   - Khi mất tay trong `<= lost_hand_grace_s`, giữ điểm neo và tạm dừng lặp phím.
   - Khi mất tay `> lost_hand_grace_s` (nhưng `<= mode_timeout_s`), xóa điểm neo và trạng thái EMA để tái định vị sạch khi tay xuất hiện lại.

5. **Chế độ `NAVIGATE`**:
   - Kiểm tra chụm ngón cái và ngón trỏ bằng `index_ratio = pair_ratio(landmarks, 4, 8)`:
     - Nếu chưa chốt (`_esc_latched == False`) và `index_ratio < pinch_close_ratio`: chốt `_esc_latched = True`, xóa lịch sử vuốt `_motion_history`, và phát `ActionType.KEY_PRESS` với `key_name = "esc"`.
     - Nếu đang chốt (`_esc_latched == True`) và `index_ratio >= pinch_open_ratio`: mở chốt `_esc_latched = False`.
   - Nếu khung hiện tại không phát `Esc`, ghi `(timestamp_s, raw_x, raw_y)` vào `_motion_history` và kiểm tra vuốt ngang theo đúng quy tắc của chế độ `classic`:
     - Cửa sổ thời gian `swipe_window_seconds`.
     - Điều kiện `abs(dx) >= swipe_threshold` và `abs(dx) > 2.0 * abs(dy)`.
     - Hướng `dx < 0` phát `ActionType.SWIPE_BACK` (`Alt+Left`), hướng `dx > 0` phát `ActionType.SWIPE_FORWARD` (`Alt+Right`).
     - Khóa khoảng nghỉ `swipe_cooldown_seconds` và xóa `_motion_history` sau mỗi lần phát.
   - Khi mất tay `<= lost_hand_grace_s`, giữ trạng thái chốt và cooldown.
   - Khi mất tay `> lost_hand_grace_s` (nhưng `<= mode_timeout_s`), xóa `_motion_history` và mở chốt `_esc_latched`.

## 3. Các khóa cấu hình và giá trị mặc định

Tất cả khóa dưới đây nằm trong `AppConfig` (`src/gesture_scroll/config.py`) và đồng bộ vào `config.json`.

### Khóa mới và khóa đổi mặc định

| Khóa cấu hình | Kiểu | Mặc định | Quy tắc kiểm tra hợp lệ | Ý nghĩa |
|---|---|---|---|---|
| `gesture_mode` | `str` | `"modes"` | Chỉ nhận `"modes"`, `"pinch"`, hoặc `"classic"` | Chọn bộ máy cử chỉ khi khởi chạy |
| `mode_select_hold_s` | `float` | `0.5` | `val > 0.0` | Thời gian giữ ổn định số ngón tay (giây) để khóa chế độ |
| `mode_exit_hold_s` | `float` | `0.3` | `val > 0.0` | Thời gian giữ nắm đấm (giây) để thoát chế độ về màn hình chọn |
| `mode_timeout_s` | `float` | `3.0` | `val > 0.0` | Thời gian mất tay tối đa (giây) trước khi tự thoát chế độ |
| `arrow_threshold` | `float` | `0.08` | `val > 0.0` | Độ lệch chuẩn hóa theo trục trội để nhấn phím mũi tên (vùng tái kích hoạt bằng `0.5 * arrow_threshold`) |
| `arrow_repeat_delay_s` | `float` | `0.5` | `val >= 0.0` | Thời gian chờ (giây) trước khi bắt đầu lặp phím mũi tên khi giữ lệch |
| `arrow_repeat_interval_s` | `float` | `0.15` | `val > 0.0` | Chu kỳ lặp phím mũi tên (giây) sau khi hết thời gian chờ |

### Khóa hiện có được chế độ `modes` tái sử dụng

- `smoothing_alpha` (`0.35`): làm mượt EMA cho tâm bàn tay trong `ARROWS` và tốc độ cuộn trong `SCROLL`.
- `flip_horizontal` (`true`): xác định chiều gương ngang trong `ARROWS`.
- `lost_hand_grace_s` (`0.3`): giữ trạng thái ngắn cho các bộ máy con khi tạm mất tay.
- `pinch_close_ratio` (`0.35`), `pinch_open_ratio` (`0.45`), `pinch_ambiguity_margin` (`0.15`), `pinch_sensitivity` (`12.0`), `pinch_max_speed` (`12.0`), `step_timeout_s` (`2.0`), `pinch_min_hand_size` (`0.03`), `invert_scroll` (`false`): dùng bởi `PinchGestureEngine` trong `SCROLL`, nhận diện nắm đấm thoát, và ngưỡng chụm/nhả `Esc` trong `NAVIGATE`.
- `swipe_threshold` (`0.22`), `swipe_window_seconds` (`0.35`), `swipe_cooldown_seconds` (`0.8`): dùng cho vuốt ngang trong `NAVIGATE`.

### Tương thích ngược với tệp `config.json` cũ

- `load_config` trộn dữ liệu JSON đọc được vào `asdict(default_config())` và lọc qua `known_fields`.
- Tệp `config.json` cũ thiếu 6 khóa mới vẫn nạp thành công và nhận đủ giá trị mặc định.
- Tệp `config.json` cũ có đặt `"gesture_mode": "pinch"` hoặc `"classic"` vẫn giữ nguyên chế độ người dùng đã chọn.
- Tệp `config.json` cũ còn sót các khóa đã bỏ (như `pinch_horizontal_tolerance_deg`) vẫn bị bỏ qua an toàn.

## 4. Danh sách kiểm thử (`pytest`)

### Bảo toàn các bộ kiểm thử hiện có

- Giữ nguyên và chạy xanh toàn bộ bài kiểm thử trong:
  - `tests/test_camera.py` (5 bài)
  - `tests/test_gesture_poses.py` (11 bài)
  - `tests/test_state_machine.py` (13 bài)
  - `tests/test_pinch_state_machine.py` (18 ca kiểm thử kể cả parametrize)

### Cập nhật kiểm thử cấu hình trong `tests/test_config.py`

1. `test_default_gesture_mode_is_modes`: Cập nhật từ bài kiểm thử mặc định cũ để xác nhận `default_config().gesture_mode == "modes"` cùng toàn bộ giá trị mặc định của 6 khóa mới.
2. `test_validate_rejects_invalid_modes_thresholds`: Kiểm tra `validate_config` từ chối `mode_select_hold_s <= 0`, `mode_exit_hold_s <= 0`, `mode_timeout_s <= 0`, `arrow_threshold <= 0`, `arrow_repeat_delay_s < 0`, và `arrow_repeat_interval_s <= 0`.
3. `test_create_gesture_engine_selects_by_mode`: Xác nhận `create_gesture_engine` trả về đúng `ModesGestureEngine`, `PinchGestureEngine`, và `GestureEngine`.
4. `test_load_old_config_json_without_modes_keys`: Xác nhận tệp `config.json` cũ (chỉ chứa khóa đời trước, có hoặc không có `gesture_mode`) nạp không lỗi và điền đủ giá trị mặc định mới.

### Kiểm thử mới trong `tests/test_modes_state_machine.py`

1. `test_finger_counting_ignores_thumb`: Kiểm tra `count_extended_fingers` trả về đúng `0, 1, 2, 3, 4` bất kể ngón cái duỗi hay gập.
2. `test_mode_selection_requires_hold_time_and_reports_progress`: Xác nhận giữ ngón chưa đủ `0.5s` chưa khóa chế độ, cập nhật `hold_progress`, hiển thị đúng chuỗi dạng `"SELECT: 2 fingers 60%"`, và đổi số ngón giữa chừng đặt lại bộ đếm.
3. `test_each_finger_count_selects_expected_mode`: Dùng `parametrize` xác nhận giữ 1 ngón chọn `SCROLL`, 2 ngón chọn `ARROWS`, và 3 ngón chọn `NAVIGATE`.
4. `test_zero_and_four_fingers_select_nothing`: Xác nhận giữ 0 ngón hoặc 4 ngón vượt quá `mode_select_hold_s` vẫn giữ trạng thái chưa khóa `IDLE`.
5. `test_locked_mode_ignores_hand_shape_changes_including_one_finger_middle_on_thumb`:
   - Kiểm tra tư thế 1 ngón kèm ngón giữa gập lên ngón cái (`make_one_finger_middle_on_thumb`) chọn đúng `SCROLL` mà không báo `PINCHED (UP)` trong giai đoạn chọn.
   - Sau khi khóa vào từng chế độ (`SCROLL`, `ARROWS`, `NAVIGATE`), đổi bàn tay sang 1/2/3/4 ngón, chụm ngón, hoặc tư thế 1 ngón + ngón giữa chạm ngón cái đều không đổi chế độ đã khóa.
6. `test_fist_hold_exits_mode_and_short_fist_does_not`:
   - Giữ nắm đấm ngắn hơn `mode_exit_hold_s` (ví dụ `0.2s`) không thoát chế độ đã khóa (riêng `SCROLL` vẫn hủy cuộn bên trong).
   - Giữ nắm đấm đủ `mode_exit_hold_s` (`0.3s`) thoát về `IDLE` từ cả `SCROLL`, `ARROWS`, và `NAVIGATE`.
   - Xác nhận chụm ngón cái-trỏ hoặc cái-giữa kéo dài hơn `0.3s` không bị nhận nhầm là nắm đấm thoát chế độ.
7. `test_hand_absence_short_keeps_mode_and_long_exits`:
   - Mất tay `<= lost_hand_grace_s` (`0.2s`) giữ nguyên chế độ và trạng thái bộ máy con.
   - Mất tay giữa `lost_hand_grace_s` và `mode_timeout_s` (ví dụ `1.5s`) giữ nguyên chế độ đã khóa nhưng bộ máy con đặt lại trạng thái nội bộ (ví dụ `SCROLL` về `IDLE`, `ARROWS` đặt lại điểm neo khi tay quay lại).
   - Mất tay `> mode_timeout_s` (ví dụ `3.1s`) thoát chế độ về `IDLE`.
8. `test_arrows_all_four_directions_and_dominant_axis`: Khi đã khóa `ARROWS`, kiểm tra dịch chuyển vượt `arrow_threshold` theo 4 hướng phát đúng `ActionType.KEY_PRESS` với `key_name` lần lượt là `"left"`, `"right"`, `"up"`, `"down"`, và chọn đúng trục trội khi di chuyển chéo.
9. `test_arrows_mirror_handling`: Kiểm tra `flip_horizontal = True` (`dx > 0` nhấn `"right"`, `dx < 0` nhấn `"left"`) và `flip_horizontal = False` (`dx < 0` nhấn `"right"`, `dx > 0` nhấn `"left"`), đồng thời xác nhận EMA `smoothing_alpha` làm mượt tâm bàn tay.
10. `test_arrows_repeat_delay_and_interval`: Giữ độ lệch vượt ngưỡng không lặp trước `arrow_repeat_delay_s` (`0.5s`), lặp đúng tại `0.5s`, rồi lặp tiếp sau mỗi `arrow_repeat_interval_s` (`0.15s`).
11. `test_arrows_rearm_at_half_threshold_and_reanchor`: Sau khi nhấn phím, quay lại trong vùng hysteresis (`0.06`, lớn hơn `0.04`) không tái kích hoạt. Quay về `<= 0.04` (`arrow_threshold * 0.5`) tái kích hoạt, lưu điểm neo mới, và cho phép nhấn ngay ở lần đẩy tiếp theo.
12. `test_navigate_swipe_left_right_and_cooldown`: Trong `NAVIGATE`, vuốt ngang nhanh sang trái phát `SWIPE_BACK`, sang phải phát `SWIPE_FORWARD`, di chuyển chéo hoặc chậm không phát, và vuốt thứ hai trong thời gian `swipe_cooldown_seconds` bị bỏ qua.
13. `test_navigate_esc_once_per_pinch_requires_release`: Trong `NAVIGATE`, chụm ngón cái-trỏ (`< 0.35`) phát `ActionType.KEY_PRESS` với `key_name = "esc"` đúng một lần. Giữ nguyên chụm hoặc rung quanh `0.36` không phát lại. Chỉ sau khi mở đạt `>= pinch_open_ratio` (`0.45`) rồi chụm lại mới phát lần thứ hai.
14. `test_scroll_mode_delegates_to_pinch_engine`: Khi đã khóa `SCROLL`, kiểm tra chụm `(4, 8)` rồi mở cuộn xuống (`scroll_delta < 0`), chụm `(4, 12)` rồi mở cuộn lên (`scroll_delta > 0`), đổi hướng trực tiếp, và khép ngón dừng tốc độ về `0` giống hệt `PinchGestureEngine`.
15. `test_win_input_press_key_sends_atomic_down_and_up`: Giả lập `_send` trên `WindowsSendInputController`, kiểm tra `press_key` cho 5 phím (`"left"`, `"right"`, `"up"`, `"down"`, `"esc"`) gửi đúng mảng 2 phần tử `INPUT` (nhấn rồi nhả với `KEYEVENTF_KEYUP`) trong một lần gọi, và ném `ValueError` với tên phím không hợp lệ.

## 5. Rủi ro và hướng xử lý

| Rủi ro | Ảnh hưởng | Biện pháp giảm thiểu |
|---|---|---|
| Đảo dấu trục X sai hai lần trong chế độ `ARROWS` | `app.py` đã lật gương khung hình khi `flip_horizontal = True`. Nếu `ARROWS` đảo dấu `dx` lần nữa thì đưa tay sang phải sẽ nhấn `Left` | Định nghĩa rõ `dx = raw_dx if flip_horizontal else -raw_dx` và khóa chặt bằng bài kiểm thử cả hai cấu hình `flip_horizontal = True/False` |
| Dùng đếm 0 ngón làm nắm đấm thoát chế độ | Khi người dùng chụm ngón trong `SCROLL` hoặc `NAVIGATE` quá `0.3s`, 4 ngón có thể đều gập và làm thoát chế độ ngoài ý muốn | Dùng `is_fist_pose(landmarks, pinch_close_ratio)` cho điều kiện thoát bằng nắm đấm và kiểm thử riêng ca chụm giữ lâu |
| Tư thế 1 ngón kèm ngón giữa chạm ngón cái vẫn còn ở khung ngay sau khi khóa `SCROLL` | Khung hình chọn không kích hoạt nhầm, nhưng nếu người dùng chưa buông ngón ở khung tiếp theo thì `PinchGestureEngine` có thể vào `PINCHED (UP)` | Không chuyển tiếp khung hình chọn sang bộ máy con ở thời điểm khóa. Người dùng mở nhẹ ngón hoặc chờ `step_timeout_s` tự hủy nếu không mở cuộn |
| Nhiễu tọa độ quanh `pinch_close_ratio` (`0.35`) trong `NAVIGATE` | Một lần chụm ngón cái-trỏ có thể phát `Esc` nhiều lần liên tiếp | Áp dụng chốt hysteresis: kích hoạt khi `< pinch_close_ratio` (`0.35`) và chỉ mở chốt khi `>= pinch_open_ratio` (`0.45`) |
| Nắm tay lại để thoát `ARROWS` hoặc `NAVIGATE` làm trượt tâm tay | Dễ vô tình kích hoạt thêm một phím mũi tên, cú vuốt, hoặc `Esc` trước khi đủ `0.3s` nắm đấm | Khi `is_fist_pose` đúng trong `ARROWS` hoặc `NAVIGATE`, tạm chặn phát hành động con trong lúc đếm `mode_exit_hold_s` |
| Tay rời khung hình rồi quay lại ở vị trí khác trong khoảng `lost_hand_grace_s..mode_timeout_s` | Chế độ `ARROWS` có thể tính độ lệch lớn so với điểm neo cũ và nhấn phím ngoài ý muốn | Sau khi mất tay quá `lost_hand_grace_s`, bộ máy con `ARROWS` tự xóa điểm neo và EMA để lấy lại neo mới khi tay quay lại |
| `_prev_timestamp` cũ trong `PinchGestureEngine` còn lưu sau khi thoát và vào lại `SCROLL` | Có thể tạo giá trị `dt` lớn bất thường ở khung đầu tiên nếu chỉ gọi `reset()` | Khởi tạo mới đối tượng `PinchGestureEngine(self.config)` mỗi lần khóa vào `SCROLL` để làm sạch toàn bộ trạng thái thời gian |
| Chuỗi tiêu đề dài trên cửa sổ xem trước rộng `320px` (ví dụ `SCROLL \| SCROLLING (DOWN) 12.0`) | Văn bản trạng thái có thể đè lên chỉ số `fps` ở góc phải | Bỏ tiền tố `ENABLED \| ` thừa khi hiển thị chế độ `modes` và giảm nhẹ cỡ chữ khi chuỗi dài |
| Bài kiểm thử cũ `test_default_gesture_mode_is_pinch` trong `tests/test_config.py` | Thất bại ngay khi đổi mặc định `gesture_mode` sang `"modes"` | Cập nhật có chủ đích bài kiểm thử mặc định này sang `"modes"`, đồng thời giữ nguyên toàn bộ kiểm thử còn lại |
| Người dùng cấu hình `mode_timeout_s < lost_hand_grace_s` | Hai ngưỡng mất tay có thể chồng chéo thứ tự ưu tiên | Luôn kiểm tra `absence > mode_timeout_s` ở lớp ngoài trước để thoát chế độ dứt khoát |
| Cấu hình `flip_horizontal = False` trong `NAVIGATE` | Quy tắc vuốt ngang tái sử dụng từ `classic` tính theo trục X khung hình nên sẽ ngược chiều khi tắt lật gương | Ghi rõ trong `README.md` rằng `NAVIGATE` giữ đúng quy tắc vuốt của `classic` và khuyến nghị bật `flip_horizontal = true` |
