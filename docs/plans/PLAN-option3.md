# Kế hoạch triển khai chế độ cử chỉ `pinch` (`PLAN-option3.md`)

Tài liệu này mô tả kế hoạch thiết kế và kiểm thử cho chế độ cử chỉ mới `pinch` trong `gesture-scroll`.
Chế độ `pinch` trở thành mặc định mới qua khóa cấu hình `gesture_mode`.
Chế độ cũ (`classic`) vẫn giữ nguyên hành vi và toàn bộ 46 bài kiểm thử hiện có.
Toàn bộ logic máy trạng thái mới nằm trong module thuần Python, không phụ thuộc OpenCV hay MediaPipe.

## 1. Các tệp cần thêm và chỉnh sửa

### Tệp cần thêm

- `src/gesture_scroll/pinch.py`:
  - Định nghĩa các hàm hình học thuần dựa trên 21 `Landmark`:
    - `hand_axis_vector(landmarks) -> tuple[float, float]`: Tính vector trục bàn tay từ cổ tay `0` đến khớp gốc ngón giữa `9`.
    - `hand_size(landmarks) -> float`: Tính độ dài Euclidean 2D của trục `0 -> 9` để chuẩn hóa tỉ lệ bất biến theo khoảng cách camera.
    - `hand_tilt_degrees(landmarks) -> float`: Tính góc nghiêng trục `0 -> 9` so với phương ngang theo công thức `degrees(atan2(-dy, abs(dx)))` trong đoạn `[-90.0, 90.0]`. Cách tính này đối xứng cho cả tay trái và tay phải, không dùng bất kỳ điểm mốc nào của ngón trỏ.
    - `pinch_spread_ratio(landmarks) -> float`: Tính tỉ lệ khoảng cách giữa đầu ngón cái `4` và đầu ngón trỏ `8` chia cho `hand_size`.
    - `is_fist_pose(landmarks, pinch_close_ratio) -> bool`: Phát hiện nắm đấm thật mà không nhầm với tư thế chụm tay (`pinch`). Hàm kiểm tra cả bốn ngón trỏ, giữa, áp út và út đều gập, đồng thời đầu ngón trỏ `8` gập sát vào lòng bàn tay (`dist(8, 0) <= dist(5, 0)`) hoặc khoảng cách ngón cái và ngón trỏ không ở trạng thái chụm (`spread_ratio >= pinch_close_ratio`).
    - `compute_pinch_scroll_speed(spread_ratio, cfg) -> float`: Tính tốc độ thô `min(pinch_max_speed, max(0.0, spread_ratio - pinch_close_ratio) * pinch_sensitivity)`.
  - Định nghĩa lớp `PinchGestureEngine`:
    - Triển khai đúng giao diện `update(landmarks, timestamp_s) -> GestureAction` và `reset() -> None`.
    - Tái sử dụng `_validate_landmarks`, `is_finger_extended` và `apply_ema` từ `src/gesture_scroll/gesture.py`.
    - Vô hiệu hóa hoàn toàn các cử chỉ cũ (`V_SIGN`, `FIST` tạm dừng, `OPEN_PALM` bật/tắt, và vuốt ngang).
- `tests/test_pinch_state_machine.py`:
  - Chứa toàn bộ bài kiểm thử đơn vị cho hình học và máy trạng thái `PinchGestureEngine` trên dữ liệu 21 điểm mốc tổng hợp.

### Tệp cần chỉnh sửa

- `src/gesture_scroll/types.py`:
  - Thêm ba trạng thái mới vào `GesturePhase`: `ARMED = "armed"`, `DIRECTION = "direction"`, và `PINCHED = "pinched"`. Giữ nguyên `IDLE`, `SCROLLING`, `PAUSED`, `HOLDING_PALM`, và `DISABLED`.
  - Thêm hai trường tùy chọn có giá trị mặc định vào `GestureAction`: `locked_direction: int | None = None` (`+1` cho lên, `-1` cho xuống) và `scroll_speed: float = 0.0` (tốc độ đã làm mượt theo đơn vị wheel notches/giây).
  - Thêm giao diện `GestureEngineProtocol(Protocol)` với hai phương thức `update(landmarks, timestamp_s) -> GestureAction` và `reset() -> None`.
  - Không thay đổi chữ ký của `ActionType`, `AppMode`, hay `InputController`.
- `src/gesture_scroll/config.py`:
  - Thêm khóa `gesture_mode: str = "pinch"` vào `AppConfig`.
  - Thêm tất cả các khóa ngưỡng cho chế độ `pinch` với giá trị mặc định an toàn.
  - Mở rộng `validate_config(cfg)` để kiểm tra `gesture_mode` chỉ nhận `"pinch"` hoặc `"classic"` và kiểm tra miền giá trị hợp lệ của toàn bộ ngưỡng mới.
- `src/gesture_scroll/app.py`:
  - Thêm hàm nhà máy `create_gesture_engine(cfg: AppConfig) -> GestureEngineProtocol` chọn `PinchGestureEngine(cfg)` khi `cfg.gesture_mode == "pinch"` và `GestureEngine(cfg)` khi `cfg.gesture_mode == "classic"`.
  - Thay lời gọi `GestureEngine(cfg)` trong `run_app()` bằng `create_gesture_engine(cfg)`.
  - Giữ nguyên `_dispatch_action()` và `WindowsSendInputController`.
- `src/gesture_scroll/preview.py`:
  - Hiển thị tên bước hiện tại trên thanh tiêu đề (`IDLE`, `ARMED`, `DIRECTION`, `PINCHED`, `SCROLLING`) thông qua `action.status_text`.
  - Khi ở các pha của chế độ `pinch` (`anchor_y is None`), vẽ nổi trục bàn tay `0 -> 9` để người dùng thấy góc nghiêng, và vẽ đoạn nối đầu ngón cái `4` với đầu ngón trỏ `8` khi ở `PINCHED` hoặc `SCROLLING`.
  - Hiển thị khung thông tin hướng đã khóa (`UP` hoặc `DOWN`) cùng tốc độ hiện tại (ví dụ `DIR: UP | SPD: 4.5` hoặc `DIR: UP | SPD: 0.0 (LOCKED)` khi khép ngón lúc đang cuộn).
  - Không vẽ đường dẫn `deadzone` của chế độ cũ khi `action.anchor_y is None`.
- `src/gesture_scroll/__init__.py`:
  - Xuất thêm `PinchGestureEngine` và `GestureEngineProtocol` trong `__all__`.
- `config.json`:
  - Bổ sung `"gesture_mode": "pinch"` và toàn bộ khóa ngưỡng mới cùng giá trị mặc định.
- `tests/conftest.py`:
  - Thêm hàm tạo dữ liệu giả lập `make_pinch_hand(hand_tilt_deg=0.0, spread_ratio=0.8, index_tilt_deg=None, other_fingers_extended=False, facing_right=True, cx=0.5, cy=0.5, scale=1.0)`.
  - Hàm này cho phép chỉnh độc lập góc nghiêng trục `0 -> 9`, góc nghiêng riêng của ngón trỏ, và tỉ lệ mở `dist(4, 8) / dist(0, 9)`.
  - Thêm fixture `pinch_engine()` khởi tạo `PinchGestureEngine` với cấu hình mặc định.
  - Giữ nguyên tất cả các hàm và fixture hiện có (`make_v_sign`, `make_fist`, `make_open_palm`, `make_other`, `default_engine`).
- `tests/test_config.py`:
  - Bổ sung kiểm thử xác nhận `gesture_mode` mặc định là `"pinch"` và kiểm thử `validate_config` từ chối mọi giá trị sai của `gesture_mode` và các ngưỡng `pinch`.
- `README.md`:
  - Cập nhật nội dung tiếng Việt với bảng cử chỉ mới cho chế độ mặc định `pinch` (4 bước liên tiếp và điều kiện đặt lại).
  - Tách bảng cử chỉ `V_SIGN`/`FIST`/`OPEN_PALM`/vuốt ngang vào mục chế độ `classic` và hướng dẫn chuyển đổi qua `"gesture_mode": "classic"`.
  - Cập nhật bảng cấu hình `config.json` với `gesture_mode` và các khóa ngưỡng mới.

## 2. Máy trạng thái cử chỉ `pinch`

Máy trạng thái hoạt động thuần túy ở chế độ `AppMode.ENABLED` và gồm 5 trạng thái: `IDLE`, `ARMED`, `DIRECTION`, `PINCHED`, và `SCROLLING`.

```mermaid
stateDiagram-v2
    [*] --> IDLE

    IDLE --> ARMED: Tay hop le, nam ngang (abs(tilt) <= horizontal_tol), chua chum

    ARMED --> DIRECTION: Nghieng truc 0->9 (abs(tilt) >= tilt_threshold)
    ARMED --> IDLE: Nam dam, sai dang tay, het step_timeout_s, hoac mat tay > lost_hand_grace_s

    DIRECTION --> DIRECTION: Doi huong nghieng truc 0->9 (cap nhat pending_direction)
    DIRECTION --> ARMED: Ha tay ve ngang (abs(tilt) <= horizontal_tol)
    DIRECTION --> PINCHED: Cham ngon cai 4 va ngon tro 8 (spread < pinch_close_ratio), khoa direction
    DIRECTION --> IDLE: Nam dam, sai dang tay, het step_timeout_s, hoac mat tay > lost_hand_grace_s

    PINCHED --> SCROLLING: Mo rong ngon cai va ngon tro (spread >= pinch_open_ratio)
    PINCHED --> IDLE: Nam dam, sai dang tay, het step_timeout_s, hoac mat tay > lost_hand_grace_s

    SCROLLING --> SCROLLING: Mo ngon (spread > pinch_close_ratio) -> cuon theo huong khoa, toc do tang theo spread
    SCROLLING --> SCROLLING: Khep lai (spread <= pinch_close_ratio) -> toc do 0, giu nguyen huong khoa
    SCROLLING --> IDLE: Nam dam, sai dang tay, hoac mat tay > lost_hand_grace_s
```

### Quy tắc chi tiết của từng chuyển đổi

1. **Bước 1 (`IDLE -> ARMED`)**:
   - Bàn tay phải có `hand_size >= pinch_min_hand_size`, không phải nắm đấm (`not is_fist_pose`), ngón trỏ đang duỗi, và chưa chụm (`spread_ratio >= pinch_close_ratio`).
   - Góc nghiêng trục `0 -> 9` phải thỏa `abs(tilt_deg) <= pinch_horizontal_tolerance_deg`.
   - Hệ thống ghi nhận mốc thời gian vào bước `step_entered_at = timestamp_s`.
2. **Bước 2 (`ARMED -> DIRECTION`)**:
   - Khi `abs(tilt_deg) >= pinch_tilt_threshold_deg`, hệ thống chuyển sang `DIRECTION` và ghi nhận `step_entered_at = timestamp_s`.
   - Hướng chờ được xác định hoàn toàn từ dấu góc nghiêng trục `0 -> 9`: `pending_direction = +1` (lên) khi `tilt_deg > 0`, và `-1` (xuống) khi `tilt_deg < 0`.
   - Trong khoảng trễ giữa `pinch_horizontal_tolerance_deg` và `pinch_tilt_threshold_deg`, máy giữ nguyên trạng thái hiện tại để tránh rung.
   - Nếu tay quay lại phương ngang trong lúc ở `DIRECTION`, máy quay về `ARMED`.
3. **Bước 3 (`DIRECTION -> PINCHED`)**:
   - Khi `spread_ratio < pinch_close_ratio` và `not is_fist_pose`, máy chuyển sang `PINCHED`.
   - Hệ thống khóa cứng `locked_direction = pending_direction` và ghi nhận `step_entered_at = timestamp_s`.
   - Trong `PINCHED`, `scroll_delta` luôn bằng `0.0` và `action_type` là `ActionType.NONE`.
4. **Bước 4 (`PINCHED -> SCROLLING` và điều chỉnh tốc độ)**:
   - Khi `spread_ratio >= pinch_open_ratio`, máy chuyển sang `SCROLLING` với `smoothed_speed` khởi tạo bằng `0.0`.
   - Khi `spread_ratio > pinch_close_ratio`, tốc độ thô là `min(pinch_max_speed, (spread_ratio - pinch_close_ratio) * pinch_sensitivity)`.
   - Hệ thống làm mượt tốc độ bằng `apply_ema(prev_speed, raw_speed, smoothing_alpha)` rồi tính `scroll_delta = effective_direction * smoothed_speed * dt`.
   - Biến `effective_direction` bằng `-locked_direction` nếu `invert_scroll` là `True`, ngược lại bằng `locked_direction`.
   - Nếu người dùng khép hai ngón lại (`spread_ratio <= pinch_close_ratio`), hệ thống đặt ngay `smoothed_speed = 0.0` và `scroll_delta = 0.0` để dừng tức thì. Máy vẫn ở trạng thái `SCROLLING` và giữ nguyên `locked_direction` để người dùng mở tay cuộn tiếp.
   - Trong cả `PINCHED` và `SCROLLING`, mọi thay đổi góc nghiêng của ngón trỏ hay trục `0 -> 9` đều không làm đổi `locked_direction`.
5. **Điều kiện đặt lại về `IDLE`**:
   - **Mất bàn tay có thời gian chờ (`lost_hand_grace_s`)**: Khi `landmarks is None`, hệ thống tính thời gian vắng mặt `timestamp_s - last_hand_seen_ts`. Nếu thời gian này `<= lost_hand_grace_s`, máy giữ nguyên trạng thái và trả về `ActionType.NONE` với `scroll_delta = 0.0`. Nếu vượt quá `lost_hand_grace_s`, máy đặt lại toàn bộ về `IDLE`. Biến `prev_timestamp` luôn được cập nhật ở mọi khung hình để tránh bước nhảy `dt` lớn khi bàn tay xuất hiện lại.
   - **Cử chỉ khác hoặc sai dáng tay**: Nếu xuất hiện nắm đấm (`is_fist_pose`), bàn tay quá nhỏ (`hand_size < pinch_min_hand_size`), hoặc ngón trỏ gập mà không phải tư thế chụm (`not index_extended` khi `spread_ratio >= pinch_close_ratio`), máy đặt lại ngay về `IDLE`.
   - **Hết thời gian chờ bước (`step_timeout_s`)**: Nếu ở `ARMED`, `DIRECTION`, hoặc `PINCHED` mà `timestamp_s - step_entered_at >= step_timeout_s`, máy đặt lại về `IDLE`. Trạng thái `SCROLLING` không áp dụng `step_timeout_s` để người dùng có thể cuộn dài hoặc khép ngón nghỉ giữa chừng.

## 3. Các ngưỡng và giá trị mặc định

Tất cả khóa mới được khai báo trong `AppConfig` (`src/gesture_scroll/config.py`) và đồng bộ vào `config.json`.
Chế độ `pinch` tái sử dụng hai khóa sẵn có là `smoothing_alpha` (mặc định `0.35`) và `invert_scroll` (mặc định `false`).

| Khóa cấu hình | Kiểu | Mặc định | Quy tắc kiểm tra hợp lệ | Ý nghĩa |
|---|---|---|---|---|
| `gesture_mode` | `str` | `"pinch"` | Chỉ nhận `"pinch"` hoặc `"classic"` | Chọn bộ máy cử chỉ khi chạy ứng dụng |
| `pinch_horizontal_tolerance_deg` | `float` | `20.0` | `0.0 < val < 90.0` và `< pinch_tilt_threshold_deg` | Dung sai góc (độ) quanh phương ngang để vào `ARMED` |
| `pinch_tilt_threshold_deg` | `float` | `25.0` | `pinch_horizontal_tolerance_deg < val < 90.0` | Ngưỡng góc nghiêng (độ) của trục `0 -> 9` để chọn hướng ở `DIRECTION` |
| `pinch_close_ratio` | `float` | `0.35` | `0.0 < val < pinch_open_ratio` | Tỉ lệ `dist(4, 8) / hand_size` dưới mức này là chụm ngón (`PINCHED` hoặc tốc độ `0`) |
| `pinch_open_ratio` | `float` | `0.45` | `val > pinch_close_ratio` | Tỉ lệ mở ngón để chuyển từ `PINCHED` sang `SCROLLING` (tránh nhiễu rung) |
| `pinch_sensitivity` | `float` | `12.0` | `val > 0.0` | Hệ số đổi độ mở `(spread_ratio - pinch_close_ratio)` thành tốc độ cuộn (notches/giây) |
| `pinch_max_speed` | `float` | `12.0` | `val > 0.0` | Giới hạn tốc độ cuộn tối đa (notches/giây) |
| `lost_hand_grace_s` | `float` | `0.3` | `val >= 0.0` | Thời gian chờ (giây) giữ trạng thái khi tạm mất tay |
| `step_timeout_s` | `float` | `2.0` | `val > 0.0` | Thời gian chờ tối đa (giây) ở mỗi bước `ARMED`, `DIRECTION`, `PINCHED` |
| `pinch_min_hand_size` | `float` | `0.03` | `val > 0.0` | Độ dài trục `0 -> 9` tối thiểu để tránh chia gần 0 khi bàn tay xoay ngang cạnh |

## 4. Danh sách kiểm thử (`pytest`)

### Bảo toàn 46 bài kiểm thử hiện có

- Giữ nguyên toàn bộ 46 bài kiểm thử hiện có trong `tests/test_camera.py` (5), `tests/test_config.py` (17), `tests/test_gesture_poses.py` (11), và `tests/test_state_machine.py` (13).
- `GestureEngine` không đổi hành vi nên toàn bộ fixture `default_engine` trong `tests/test_state_machine.py` tiếp tục vượt qua không cần sửa.

### Bài kiểm thử mới trong `tests/test_pinch_state_machine.py`

1. **Chuyển đổi trạng thái cơ bản**:
   - `test_idle_to_armed_horizontal_left_and_right_hand`: Tay nằm ngang trong `pinch_horizontal_tolerance_deg` (cả hướng trái và hướng phải) chuyển `IDLE -> ARMED`. Tay dựng dọc giữ ở `IDLE`.
   - `test_armed_to_direction_up_and_down`: Nghiêng trục `0 -> 9` vượt `pinch_tilt_threshold_deg` lên tạo hướng `+1`, nghiêng xuống tạo hướng `-1`. Nghiêng trong vùng giữa `20` và `25` độ vẫn giữ `ARMED`.
   - `test_direction_returns_to_armed_when_leveled`: Đang ở `DIRECTION`, hạ tay về ngang quay lại `ARMED`.
   - `test_direction_to_pinched_locks_direction`: Chụm ngón cái và ngón trỏ (`spread_ratio < pinch_close_ratio`) chuyển `DIRECTION -> PINCHED`, khóa `locked_direction`, trả về `scroll_delta == 0.0`.
   - `test_pinch_pose_not_misclassified_as_fist`: Xác nhận tư thế chụm tay với 3 ngón còn lại gập (vốn bị `classify_pose` xếp vào `HandPose.FIST`) vẫn vào đúng `PINCHED`.
   - `test_pinched_to_scrolling_and_speed_scales_with_spread`: Mở rộng vượt `pinch_open_ratio` chuyển sang `SCROLLING`. Độ mở lớn hơn tạo tốc độ lớn hơn.
   - `test_scrolling_respects_smoothing_max_speed_and_invert`: Xác nhận EMA làm mượt bước nhảy tốc độ, tốc độ không vượt `pinch_max_speed`, và `invert_scroll=True` đảo dấu `scroll_delta`.
2. **Độc lập giữa trục bàn tay và ngón trỏ**:
   - `test_direction_uses_hand_axis_not_index_finger`: Ở bước `DIRECTION`, trục `0 -> 9` nghiêng lên nhưng ngón trỏ chúi xuống vẫn chọn hướng lên (`+1`), và ngược lại.
   - `test_locked_direction_does_not_change_when_index_or_hand_tilts_during_scrolling`: Sau khi khóa hướng lên ở `PINCHED`, khi mở ngón trong `SCROLLING` dù ngón trỏ chúi mạnh xuống hay cả trục `0 -> 9` nghiêng xuống, `locked_direction` vẫn là `+1` và `scroll_delta > 0`.
3. **Khép ngón tạm dừng mà không đặt lại**:
   - `test_pinch_close_sets_speed_zero_without_reset`: Đang `SCROLLING`, khép hai ngón (`spread_ratio <= pinch_close_ratio`) lập tức cho `scroll_delta == 0.0`, `scroll_speed == 0.0`, `action_type == ActionType.NONE`, giữ nguyên `SCROLLING` và `locked_direction`.
   - `test_reopen_after_pinch_close_resumes_same_direction`: Sau khi khép ngón lâu hơn `step_timeout_s` (ví dụ `2.5s`), mở lại vẫn cuộn tiếp đúng `locked_direction` mà không đặt lại.
4. **Thời gian chờ mất tay (`lost_hand_grace_s`)**:
   - `test_short_hand_loss_keeps_state_and_emits_zero_scroll`: Mất tay trong `0.2s` (`<= 0.3s`) ở `ARMED`, `DIRECTION`, `PINCHED`, và `SCROLLING` giữ nguyên trạng thái và `locked_direction`, phát `scroll_delta == 0.0` trong lúc mất tay, và không gây nhảy đột biến `dt` khi tay quay lại.
   - `test_long_hand_loss_resets_to_idle`: Mất tay quá `0.3s` (ví dụ `0.35s`) đặt lại về `IDLE` và xóa `locked_direction`.
5. **Hết thời gian chờ bước (`step_timeout_s`)**:
   - `test_timeout_resets_from_armed_direction_and_pinched`: Dùng `parametrize` kiểm tra ở nguyên trong `ARMED`, `DIRECTION`, hoặc `PINCHED` đủ `2.0s` đều tự đặt lại về `IDLE`.
   - `test_scrolling_does_not_timeout`: Giữ `SCROLLING` liên tục hơn `5.0s` không bị đặt lại.
6. **Cử chỉ khác và dáng tay sai**:
   - `test_fist_resets_from_every_active_phase`: Đưa `make_fist()` ở `ARMED`, `DIRECTION`, `PINCHED`, và `SCROLLING` lập tức đặt lại về `IDLE`.
   - `test_invalid_shape_and_tiny_hand_reset`: Bàn tay bị bẹp (`hand_size < pinch_min_hand_size`) hoặc gập ngón trỏ sai dáng (không chụm) đặt lại về `IDLE`.
7. **Bỏ qua hoàn toàn cử chỉ `classic` trong chế độ `pinch`**:
   - `test_classic_open_palm_hold_never_toggles_disabled`: Giữ `OPEN_PALM` (cả dọc và ngang) hơn `1.5s` không bao giờ phát `ActionType.TOGGLE_ENABLED` và giữ `AppMode.ENABLED`.
   - `test_classic_swipe_never_navigates`: Di chuyển ngang nhanh với `make_open_palm()` hoặc `make_other()` không bao giờ phát `SWIPE_BACK` hay `SWIPE_FORWARD`.
   - `test_classic_v_sign_never_scrolls`: Giơ `make_v_sign()` và di chuyển lên xuống không bao giờ phát `ActionType.SCROLL`.
   - `test_classic_fist_never_enters_paused_phase`: Giơ `make_fist()` không bao giờ vào `GesturePhase.PAUSED`.

### Bài kiểm thử mới trong `tests/test_config.py`

- `test_default_gesture_mode_is_pinch`: Xác nhận `default_config().gesture_mode == "pinch"`.
- `test_validate_rejects_invalid_gesture_mode_and_pinch_thresholds`: Mở rộng danh sách `parametrize` kiểm tra `gesture_mode="invalid"`, `pinch_horizontal_tolerance_deg <= 0` hoặc `>= 90`, `pinch_tilt_threshold_deg <= pinch_horizontal_tolerance_deg` hoặc `>= 90`, `pinch_close_ratio <= 0`, `pinch_open_ratio <= pinch_close_ratio`, `pinch_sensitivity <= 0`, `pinch_max_speed <= 0`, `lost_hand_grace_s < 0`, `step_timeout_s <= 0`, và `pinch_min_hand_size <= 0`.
- `test_create_gesture_engine_selects_by_mode`: Xác nhận hàm nhà máy trong `app.py` trả về `PinchGestureEngine` cho `"pinch"` và `GestureEngine` cho `"classic"`.

## 5. Rủi ro và hướng xử lý

| Rủi ro | Ảnh hưởng | Biện pháp giảm thiểu |
|---|---|---|
| Tư thế chụm ngón (`PINCHED`) bị nhầm thành nắm đấm (`FIST`) khi ba ngón giữa, áp út và út gập tự nhiên | Luồng cử chỉ tự reset ngay lúc người dùng đang chụm tay khóa hướng | Dùng hàm `is_fist_pose` riêng kiểm tra thêm độ vươn của đầu ngón trỏ `8` so với khớp `5` và tỉ lệ chụm `spread_ratio`, thay vì gọi `classify_pose` của chế độ cũ |
| Ngón trỏ nghiêng theo góc khác khi người dùng chụm rồi mở hai ngón | Hướng cuộn bị đảo ngược hoặc nhận nhầm hướng ngay lúc thao tác | Tính góc nghiêng thuần từ trục `0 -> 9` ở bước `DIRECTION` và khóa cứng `locked_direction` ngay khi vào `PINCHED` |
| Nhiễu landmark gần ranh giới `pinch_close_ratio` hoặc góc `20` độ | Máy trạng thái nhảy qua lại liên tục giữa `ARMED`/`DIRECTION` hoặc `PINCHED`/`SCROLLING` | Áp dụng hai khoảng trễ (hysteresis): góc `20° -> 25°` và tỉ lệ mở `0.35 -> 0.45` |
| Ngón cái bị che khuất một phần khi tay xoay nghiêng cạnh so với webcam | MediaPipe tạm mất bàn tay vài khung hình hoặc làm co ngắn trục `0 -> 9` | Áp dụng `lost_hand_grace_s = 0.3s` để giữ trạng thái qua các khung hình rớt ngắn và đặt ngưỡng `pinch_min_hand_size` lọc khung hình lỗi |
| Nhảy cuộn đột ngột khi bàn tay quay lại sau khoảng mất tay `0.25s` | Màn hình giật mạnh một đoạn dài ngay khung hình đầu tiên phục hồi | Luôn cập nhật `prev_timestamp` ở mỗi lần gọi `update()` (kể cả khi `landmarks is None`) và giữ `scroll_delta = 0.0` trong các khung hình vắng tay |
| Độ trễ dừng do EMA khi người dùng khép nhanh hai ngón để dừng cuộn | Trang web vẫn trôi thêm vài khung hình sau khi khép tay | Đặt ngay `smoothed_speed = 0.0` và `scroll_delta = 0.0` khi `spread_ratio <= pinch_close_ratio` thay vì đợi EMA giảm dần |
| Người dùng cũ nâng cấp tệp `config.json` chưa có khóa mới | Ứng dụng lỗi khi đọc cấu hình hoặc bất ngờ khi đổi chế độ mặc định | `load_config` tự gộp giá trị mặc định cho khóa thiếu và ghi chú rõ trong `README.md` cách đặt `"gesture_mode": "classic"` nếu muốn quay lại chế độ cũ |
