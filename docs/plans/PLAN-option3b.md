# Kế hoạch triển khai lại luồng cử chỉ `pinch` (`PLAN-option3b.md`)

Tài liệu này mô tả kế hoạch thay thế luồng cử chỉ `pinch` hiện tại bằng cơ chế chụm hai cặp ngón tay.
Chế độ `pinch` tiếp tục là giá trị mặc định của khóa `gesture_mode`.
Chế độ `classic` giữ nguyên hoàn toàn mã nguồn và hành vi hiện có.
Toàn bộ logic máy trạng thái mới nằm trong module thuần Python, không phụ thuộc OpenCV hay MediaPipe.

## 1. Các tệp cần chỉnh sửa

### Mã nguồn (`src/gesture_scroll/`)

- `src/gesture_scroll/types.py`:
  - Xóa hai trạng thái `ARMED = "armed"` và `DIRECTION = "direction"` khỏi `GesturePhase`.
  - Giữ nguyên các trạng thái `IDLE`, `PINCHED`, `SCROLLING`, `PAUSED`, `HOLDING_PALM`, và `DISABLED`.
  - Giữ nguyên `GestureAction`, `ActionType`, `AppMode`, `HandPose`, `Landmark`, và `GestureEngineProtocol`.
  - Trạng thái chờ `"AMBIGUOUS"` dùng `GesturePhase.IDLE` kết hợp `status_text = "AMBIGUOUS"` để không tạo thêm trạng thái trung gian không cần thiết.
- `src/gesture_scroll/config.py`:
  - Xóa hai khóa `pinch_horizontal_tolerance_deg` và `pinch_tilt_threshold_deg` khỏi `AppConfig` và khỏi `validate_config`.
  - Thêm khóa mới `pinch_ambiguity_margin: float = 0.15` vào `AppConfig`.
  - Bổ sung kiểm tra `cfg.pinch_ambiguity_margin >= 0.0` trong `validate_config`.
  - Giữ cơ chế lọc theo `known_fields = {f.name for f in fields(AppConfig)}` trong `load_config` để bỏ qua an toàn các khóa cũ trong tệp `config.json` đời trước.
- `src/gesture_scroll/pinch.py`:
  - Xóa hàm `hand_tilt_degrees` và toàn bộ logic kiểm tra bàn tay nằm ngang hay nghiêng trục.
  - Giữ `hand_axis_vector`, `hand_size` (độ dài `0 -> 9`), và `compute_pinch_scroll_speed`.
  - Thay `pinch_spread_ratio` bằng hàm tổng quát `pair_ratio(landmarks, tip_a, tip_b) -> float` tính `dist(tip_a, tip_b) / hand_size`.
  - Thêm hàm hỗ trợ `detect_pinch_pair(index_ratio, middle_ratio, cfg) -> Literal["index", "middle", "ambiguous"] | None`:
    - Trả về `"index"` khi `index_ratio < pinch_close_ratio` và `middle_ratio >= pinch_close_ratio + pinch_ambiguity_margin`.
    - Trả về `"middle"` khi `middle_ratio < pinch_close_ratio` và `index_ratio >= pinch_close_ratio + pinch_ambiguity_margin`.
    - Trả về `"ambiguous"` khi có ít nhất một cặp `< pinch_close_ratio` nhưng cặp còn lại `< pinch_close_ratio + pinch_ambiguity_margin`.
    - Trả về `None` khi cả hai cặp đều `>= pinch_close_ratio`.
  - Cập nhật `is_fist_pose(landmarks, pinch_close_ratio) -> bool` theo hướng đối xứng cho cả hai cặp chụm:
    - Trả về `False` nếu có bất kỳ ngón nào trong bốn ngón (trỏ, giữa, áp út, út) đang duỗi.
    - Trả về `False` nếu cặp ngón trỏ `(4, 8)` đang chụm với đầu ngón ngoài khớp gốc (`pair_ratio(4, 8) < pinch_close_ratio` và `dist(8, 0) > dist(5, 0)`).
    - Trả về `False` nếu cặp ngón giữa `(4, 12)` đang chụm với đầu ngón ngoài khớp gốc (`pair_ratio(4, 12) < pinch_close_ratio` và `dist(12, 0) > dist(9, 0)`).
    - Trả về `True` trong các trường hợp còn lại để nhận diện nắm đấm hủy lệnh chính xác.
  - Viết lại `PinchGestureEngine`:
    - Xóa thuộc tính `_pending_direction` và xóa nhánh kiểm tra `not index_ext` (tránh tự hủy khi ngón trỏ gập lúc chụm ngón giữa).
    - Ánh xạ cố định hướng khóa: cặp ngón trỏ `(4, 8)` khóa `locked_direction = -1` (`DOWN`), cặp ngón giữa `(4, 12)` khóa `locked_direction = +1` (`UP`).
    - Giữ quy ước dấu và đơn vị của `scroll_delta`: số dương cuộn trang lên (`+`), số âm cuộn trang xuống (`-`), đơn vị là wheel notches (`scroll_speed * dt`), có áp dụng `invert_scroll`.
    - Hỗ trợ đổi cặp trực tiếp khi đang ở `PINCHED` hoặc `SCROLLING` theo đúng quy tắc chống mơ hồ.
    - Áp dụng `step_timeout_s` duy nhất cho trạng thái `PINCHED`.
    - Giữ `lost_hand_grace_s = 0.3` và luôn cập nhật `_prev_timestamp` kể cả khi `landmarks is None`.
- `src/gesture_scroll/preview.py`:
  - Xóa tham chiếu `GesturePhase.ARMED`, `GesturePhase.DIRECTION`, và đường vẽ trục bàn tay `0 -> 9`.
  - Cập nhật `_draw_pinch_guides` để vẽ đường nối của đúng cặp đang khóa:
    - Vẽ đoạn `(4, 8)` khi `action.locked_direction == -1` (`DOWN`).
    - Vẽ đoạn `(4, 12)` khi `action.locked_direction == +1` (`UP`).
    - Không vẽ đường khóa khi ở `IDLE` hoặc `AMBIGUOUS`.
  - Hiển thị trạng thái trên thanh tiêu đề đúng định dạng: `IDLE`, `AMBIGUOUS`, `PINCHED (UP|DOWN)`, hoặc `SCROLLING (UP|DOWN) <speed>` (ví dụ `SCROLLING (UP) 4.5` hoặc `SCROLLING (DOWN) 0.0`).
  - Giữ thanh thông tin dưới khi đang khóa hướng để xem nhanh cặp/hướng và trạng thái dừng (`LOCKED`).

### Cấu hình và tài liệu

- `config.json`:
  - Xóa `"pinch_horizontal_tolerance_deg"` và `"pinch_tilt_threshold_deg"`.
  - Thêm `"pinch_ambiguity_margin": 0.15`.
  - Giữ `"gesture_mode": "pinch"` và các khóa còn lại không đổi.
- `README.md`:
  - Cập nhật mục bảng cử chỉ tiếng Việt cho chế độ mặc định `pinch` theo luồng 2 cặp ngón mới.
  - Ghi rõ thao tác đổi hướng trực tiếp, khép ngón dừng giữ khóa, trạng thái `AMBIGUOUS`, và nắm đấm để hủy.
  - Cập nhật bảng cấu hình `config.json`: xóa hai khóa cũ, thêm `pinch_ambiguity_margin`, và sửa mô tả `step_timeout_s` chỉ áp dụng cho `PINCHED`.
  - Giữ nguyên bảng cử chỉ của chế độ `classic`.

### Kiểm thử (`tests/`)

- `tests/conftest.py`:
  - Viết lại hàm tạo tay giả lập `make_pinch_hand(index_ratio=0.8, middle_ratio=0.8, other_fingers_extended=False, cx=0.5, cy=0.5, scale=1.0)` cho phép chỉnh độc lập hai tỉ lệ `dist(4, 8) / hand_size` và `dist(4, 12) / hand_size`.
  - Giữ nguyên `make_v_sign`, `make_fist`, `make_open_palm`, `make_other`, `default_engine`, và `pinch_engine`.
- `tests/test_config.py`:
  - Xóa các ca kiểm thử cũ của `pinch_horizontal_tolerance_deg` và `pinch_tilt_threshold_deg`.
  - Thêm ca kiểm thử từ chối `pinch_ambiguity_margin < 0.0`.
  - Thêm ca kiểm thử `load_config` bỏ qua an toàn các khóa cũ `pinch_horizontal_tolerance_deg` và `pinch_tilt_threshold_deg`.
- `tests/test_pinch_state_machine.py`:
  - Viết lại toàn bộ bộ kiểm thử cho luồng `pinch` hai cặp ngón mới.

### Các tệp giữ nguyên không sửa

- `src/gesture_scroll/gesture.py`, `src/gesture_scroll/app.py`, `src/gesture_scroll/win_input.py`, `src/gesture_scroll/__init__.py`.
- `tests/test_camera.py`, `tests/test_gesture_poses.py`, `tests/test_state_machine.py`.

## 2. Máy trạng thái cử chỉ `pinch`

Máy trạng thái hoạt động ở chế độ `AppMode.ENABLED` với 3 trạng thái chính: `IDLE`, `PINCHED`, và `SCROLLING`.

```mermaid
stateDiagram-v2
    [*] --> IDLE

    IDLE --> IDLE: Khong chum (status IDLE) hoac chum mo ho hai cap (status AMBIGUOUS)
    IDLE --> PINCHED: Chum ro cap (4,8) -> khoa DOWN (-1) | Chum ro cap (4,12) -> khoa UP (+1)

    PINCHED --> SCROLLING: Mo cap dang khoa (locked_ratio >= pinch_open_ratio)
    PINCHED --> PINCHED: Chum ro cap con lai -> doi huong khoa, dat lai step_entered_at
    PINCHED --> IDLE: Nam dam (is_fist_pose), tay qua nho, het step_timeout_s, hoac mat tay > lost_hand_grace_s

    SCROLLING --> SCROLLING: locked_ratio > pinch_close_ratio -> cuon theo huong khoa, toc do EMA
    SCROLLING --> SCROLLING: locked_ratio <= pinch_close_ratio -> toc do 0 ngay lap tuc, giu khoa
    SCROLLING --> PINCHED: Chum ro cap con lai -> doi huong khoa, toc do 0, dat lai step_entered_at
    SCROLLING --> IDLE: Nam dam (is_fist_pose), tay qua nho, hoac mat tay > lost_hand_grace_s
```

### Quy tắc chi tiết của từng chuyển đổi

1. **Tiền xử lý khung hình ở mọi trạng thái**:
   - Tính `dt = max(0.0, timestamp_s - _prev_timestamp)` (bằng `0.0` ở khung đầu tiên) và luôn cập nhật `_prev_timestamp = timestamp_s` trong khối `finally`.
   - Nếu `landmarks is None`:
     - Khi đang ở `PINCHED` hoặc `SCROLLING` và `timestamp_s - _last_hand_seen_ts <= lost_hand_grace_s`, giữ nguyên trạng thái cùng `locked_direction`, trả về `ActionType.NONE`, `scroll_delta = 0.0`, `scroll_speed = 0.0`, và `status_text = f"{self._phase.name} (NO HAND)"`.
     - Nếu vượt quá `lost_hand_grace_s` hoặc đang ở `IDLE`, gọi `reset()` và trả về `IDLE`.
   - Kiểm tra 21 điểm mốc hợp lệ, cập nhật `_last_hand_seen_ts = timestamp_s`, rồi tính `size = hand_size(landmarks)`.
   - Nếu `size < pinch_min_hand_size` hoặc `is_fist_pose(landmarks, pinch_close_ratio)` đúng: gọi `reset()` và trả về `IDLE` ngay lập tức.
   - Tính `index_ratio = pair_ratio(landmarks, 4, 8)` và `middle_ratio = pair_ratio(landmarks, 4, 12)`.
   - Nếu đang ở `PINCHED` và `timestamp_s - _step_entered_at >= step_timeout_s`: gọi `reset()` và trả về `IDLE`.

2. **Trạng thái `IDLE`**:
   - Gọi `detect_pinch_pair(index_ratio, middle_ratio, config)`.
   - Nếu kết quả là `"index"`: chuyển sang `PINCHED`, đặt `locked_direction = -1`, `_step_entered_at = timestamp_s`, `_smoothed_speed = 0.0`, `status_text = "PINCHED (DOWN)"`.
   - Nếu kết quả là `"middle"`: chuyển sang `PINCHED`, đặt `locked_direction = +1`, `_step_entered_at = timestamp_s`, `_smoothed_speed = 0.0`, `status_text = "PINCHED (UP)"`.
   - Nếu kết quả là `"ambiguous"`: giữ `GesturePhase.IDLE`, `locked_direction = None`, `scroll_delta = 0.0`, `status_text = "AMBIGUOUS"`.
   - Nếu kết quả là `None`: giữ `GesturePhase.IDLE`, `locked_direction = None`, `scroll_delta = 0.0`, `status_text = "IDLE"`.

3. **Đổi cặp trực tiếp khi đang ở `PINCHED` hoặc `SCROLLING`**:
   - Xác định cặp đang khóa và cặp còn lại dựa trên `locked_direction`:
     - Khi `locked_direction == -1`: `locked_ratio = index_ratio`, `other_ratio = middle_ratio`, hướng mới nếu đổi là `+1`.
     - Khi `locked_direction == +1`: `locked_ratio = middle_ratio`, `other_ratio = index_ratio`, hướng mới nếu đổi là `-1`.
   - Kiểm tra chụm rõ ràng của cặp còn lại: `other_ratio < pinch_close_ratio` và `locked_ratio >= pinch_close_ratio + pinch_ambiguity_margin`.
   - Nếu thỏa mãn: đổi `locked_direction` sang hướng mới, chuyển sang `GesturePhase.PINCHED`, đặt `_smoothed_speed = 0.0`, `_step_entered_at = timestamp_s`, và trả về `ActionType.NONE` với `status_text = f"PINCHED ({dir_label})"`.

4. **Trạng thái `PINCHED` (sau khi không đổi cặp)**:
   - Nếu `locked_ratio >= pinch_open_ratio`: chuyển sang `GesturePhase.SCROLLING`, khởi tạo `_smoothed_speed = 0.0`, và phát kết quả cuộn qua `_emit_scrolling(locked_ratio, dt)`.
   - Ngược lại: giữ `GesturePhase.PINCHED`, `scroll_delta = 0.0`, `scroll_speed = 0.0`, `status_text = f"PINCHED ({dir_label})"`.

5. **Trạng thái `SCROLLING` (sau khi không đổi cặp)**:
   - Nếu `locked_ratio <= pinch_close_ratio`:
     - Đặt ngay `_smoothed_speed = 0.0` để dừng tức thì.
     - Giữ nguyên `GesturePhase.SCROLLING` và `locked_direction`.
     - Trả về `ActionType.NONE`, `scroll_delta = 0.0`, `scroll_speed = 0.0`, `status_text = f"SCROLLING ({dir_label}) 0.0"`.
   - Nếu `locked_ratio > pinch_close_ratio`:
     - Tính tốc độ thô `raw_speed = min(pinch_max_speed, max(0.0, locked_ratio - pinch_close_ratio) * pinch_sensitivity)`.
     - Làm mượt bằng `_smoothed_speed = apply_ema(_smoothed_speed, raw_speed, smoothing_alpha)`.
     - Tính `effective_direction = -locked_direction if invert_scroll else locked_direction`.
     - Tính `scroll_delta = effective_direction * _smoothed_speed * dt`.
     - Trả về `ActionType.SCROLL` (khi `scroll_delta != 0.0`) và `status_text = f"SCROLLING ({dir_label}) {self._smoothed_speed:.1f}"`.
   - Không áp dụng `step_timeout_s` ở trạng thái `SCROLLING`.

## 3. Các ngưỡng và giá trị mặc định

Tất cả khóa sau được khai báo trong `AppConfig` (`src/gesture_scroll/config.py`) và đồng bộ vào `config.json`.
Hai khóa cũ `pinch_horizontal_tolerance_deg` và `pinch_tilt_threshold_deg` bị xóa khỏi `AppConfig` nhưng bị bỏ qua an toàn khi `load_config` đọc tệp JSON cũ.
Chế độ `pinch` tái sử dụng hai khóa sẵn có là `smoothing_alpha` (`0.35`) và `invert_scroll` (`false`).

| Khóa cấu hình | Kiểu | Mặc định | Quy tắc kiểm tra hợp lệ | Ý nghĩa |
|---|---|---|---|---|
| `gesture_mode` | `str` | `"pinch"` | Chỉ nhận `"pinch"` hoặc `"classic"` | Chọn bộ máy cử chỉ khi khởi chạy |
| `pinch_close_ratio` | `float` | `0.35` | `0.0 < val < pinch_open_ratio` | Ngưỡng tỉ lệ `dist / hand_size` để nhận diện cặp ngón đang chụm hoặc dừng về tốc độ `0` |
| `pinch_open_ratio` | `float` | `0.45` | `val > pinch_close_ratio` | Ngưỡng mở cặp đang khóa để chuyển từ `PINCHED` sang `SCROLLING` |
| `pinch_ambiguity_margin` | `float` | `0.15` | `val >= 0.0` | Khoảng cách biên tăng thêm yêu cầu cho cặp còn lại (`>= pinch_close_ratio + pinch_ambiguity_margin`) để tránh nhận nhầm hướng |
| `pinch_sensitivity` | `float` | `12.0` | `val > 0.0` | Hệ số chuyển độ mở `(locked_ratio - pinch_close_ratio)` thành tốc độ cuộn (notches/giây) |
| `pinch_max_speed` | `float` | `12.0` | `val > 0.0` | Tốc độ cuộn tối đa cho phép (notches/giây) |
| `lost_hand_grace_s` | `float` | `0.3` | `val >= 0.0` | Thời gian giữ trạng thái (giây) khi tạm mất bàn tay |
| `step_timeout_s` | `float` | `2.0` | `val > 0.0` | Thời gian chờ mở ngón tối đa (giây) ở trạng thái `PINCHED` |
| `pinch_min_hand_size` | `float` | `0.03` | `val > 0.0` | Độ dài trục `0 -> 9` tối thiểu để lọc khung hình bàn tay lỗi |

## 4. Danh sách kiểm thử (`pytest`)

### Bảo toàn các bộ kiểm thử không thuộc `pinch`

- Giữ nguyên toàn bộ bài kiểm thử đang chạy xanh trong:
  - `tests/test_camera.py` (5 bài)
  - `tests/test_gesture_poses.py` (11 bài)
  - `tests/test_state_machine.py` (13 bài)
  - Các bài kiểm thử cấu hình `classic` và `create_gesture_engine` trong `tests/test_config.py`.

### Kiểm thử cấu hình trong `tests/test_config.py`

1. `test_default_gesture_mode_is_pinch`: Xác nhận `default_config().gesture_mode == "pinch"` và `pinch_ambiguity_margin == 0.15`.
2. `test_validate_rejects_invalid_gesture_mode_and_pinch_thresholds`: Kiểm tra `validate_config` từ chối `gesture_mode` sai, `pinch_close_ratio <= 0`, `pinch_open_ratio <= pinch_close_ratio`, `pinch_ambiguity_margin < 0`, `pinch_sensitivity <= 0`, `pinch_max_speed <= 0`, `lost_hand_grace_s < 0`, `step_timeout_s <= 0`, và `pinch_min_hand_size <= 0`.
3. `test_load_config_ignores_legacy_horizontal_and_tilt_keys`: Nạp tệp JSON cũ có `pinch_horizontal_tolerance_deg` và `pinch_tilt_threshold_deg` cùng khóa hợp lệ khác. Xác nhận `load_config` không ném ngoại lệ, bỏ qua hai khóa cũ, giữ đúng các khóa hợp lệ và điền mặc định cho `pinch_ambiguity_margin`.

### Kiểm thử viết lại trong `tests/test_pinch_state_machine.py`

1. `test_geometry_pair_ratios_and_speed`: Kiểm tra `hand_size`, `pair_ratio(4, 8)`, `pair_ratio(4, 12)`, và `compute_pinch_scroll_speed` (vùng dưới ngưỡng, vùng tuyến tính, vùng chạm trần `pinch_max_speed`).
2. `test_index_pinch_then_spread_scrolls_down`: Chụm rõ cặp ngón trỏ `(4, 8)` (`index_ratio = 0.20`, `middle_ratio = 0.70`) chuyển `IDLE -> PINCHED (DOWN)` với `locked_direction == -1`, `scroll_delta == 0.0`. Mở rộng cặp `(4, 8)` lên `>= 0.45` chuyển sang `SCROLLING` và phát `ActionType.SCROLL` với `scroll_delta < 0.0`.
3. `test_middle_pinch_then_spread_scrolls_up`: Chụm rõ cặp ngón giữa `(4, 12)` (`middle_ratio = 0.20`, `index_ratio = 0.70`) chuyển `IDLE -> PINCHED (UP)` với `locked_direction == +1`, `scroll_delta == 0.0`. Mở rộng cặp `(4, 12)` lên `>= 0.45` chuyển sang `SCROLLING` và phát `ActionType.SCROLL` với `scroll_delta > 0.0`.
4. `test_bunched_fingers_ambiguous_waits_without_direction`: Kiểm tra hai kịch bản mơ hồ từ `IDLE`:
   - Cả hai cặp đều chụm (`index_ratio = 0.20`, `middle_ratio = 0.25`).
   - Một cặp chụm (`0.20`) nhưng cặp kia nằm trong biên mơ hồ (`0.42 < 0.35 + 0.15`).
   - Cả hai trường hợp phải giữ `GesturePhase.IDLE`, `locked_direction is None`, `scroll_delta == 0.0`, và `status_text == "AMBIGUOUS"`.
5. `test_spread_increases_speed_with_ema_and_cap`: Mở rộng cặp đang khóa nhiều hơn tạo `scroll_speed` và `abs(scroll_delta)` lớn hơn. Xác nhận EMA `smoothing_alpha` làm mượt tốc độ, tốc độ bị chặn trần bởi `pinch_max_speed`, và `invert_scroll=True` đảo dấu `scroll_delta`.
6. `test_close_locked_pair_sets_speed_zero_and_keeps_lock`: Khi đang `SCROLLING` (kiểm tra cả `UP` và `DOWN`), khép cặp đang khóa (`locked_ratio <= 0.35`) lập tức đặt `scroll_speed == 0.0`, `scroll_delta == 0.0`, `action_type == ActionType.NONE`, giữ nguyên `SCROLLING` và `locked_direction`. Mở lại (kể cả sau quá `step_timeout_s`) cuộn tiếp cùng hướng đã khóa.
7. `test_switch_pair_from_pinched_and_scrolling`:
   - Từ `PINCHED (DOWN)` hoặc `SCROLLING (DOWN)`, mở cặp `(4, 8) >= 0.50` và chụm cặp `(4, 12) < 0.35` -> chuyển sang `PINCHED (UP)`, `locked_direction == +1`, `scroll_speed == 0.0`, đặt lại bộ đếm `step_timeout_s`.
   - Kiểm tra tương tự chiều ngược lại `UP -> DOWN`.
   - Xác nhận khi đang `SCROLLING (DOWN)`, nếu khép `(4, 8)` xuống `0.30` cùng lúc `(4, 12)` ở `0.30` (không đạt biên mơ hồ) thì không đổi hướng mà chỉ dừng tốc độ về `0.0`.
8. `test_fist_cancels_from_every_state`: Dùng `parametrize` kiểm tra `make_fist()` đặt lại ngay về `IDLE` từ `PINCHED (DOWN)`, `PINCHED (UP)`, `SCROLLING (DOWN)`, `SCROLLING (UP)`, và cả sau khung hình `AMBIGUOUS`.
9. `test_pinch_poses_not_misclassified_as_fist`: Tạo khung hình chụm `(4, 8)` và khung hình chụm `(4, 12)` có cả 4 ngón bị `classify_pose` xếp vào `HandPose.FIST` nhưng đầu ngón đang chụm vẫn nằm ngoài khớp MCP. Xác nhận `is_fist_pose` trả về `False` và máy vào đúng `PINCHED`.
10. `test_hand_lost_grace_period_keeps_then_resets`: Mất tay `<= 0.3s` ở cả `PINCHED` và `SCROLLING` giữ nguyên trạng thái và `locked_direction`, trả về `scroll_delta == 0.0`, và không gây bước nhảy `dt` lớn khi bàn tay quay lại. Mất tay `> 0.3s` (ví dụ `0.35s`) đặt lại về `IDLE`.
11. `test_step_timeout_applies_only_to_pinched`:
    - Giữ ở `PINCHED` đủ `2.0s` không mở ngón sẽ đặt lại về `IDLE`.
    - Giữ ở `SCROLLING` (cả khi đang mở cuộn và khi đang khép dừng) hơn `5.0s` không bị đặt lại.
12. `test_scroll_delta_sign_and_unit_matches_classic_and_win_input`: Xác nhận quy ước dấu và đơn vị khớp giữa `PinchGestureEngine`, `GestureEngine` (`classic`), và `WindowsSendInputController`: cặp `(4, 12)` (`UP`) tạo `scroll_delta > 0` (`+WHEEL_DELTA`), cặp `(4, 8)` (`DOWN`) tạo `scroll_delta < 0` (`-WHEEL_DELTA`).
13. `test_tiny_hand_and_classic_gestures_ignored`: Bàn tay có `hand_size < pinch_min_hand_size` đặt lại về `IDLE`. Các cử chỉ `classic` (`V_SIGN`, giữ `OPEN_PALM`, vuốt ngang, `FIST` vào `PAUSED`) không kích hoạt hành động nào ở chế độ `pinch`.

## 5. Rủi ro và hướng xử lý

| Rủi ro | Ảnh hưởng | Biện pháp giảm thiểu |
|---|---|---|
| `is_fist_pose` cũ chỉ bảo vệ cặp `(4, 8)`, không bảo vệ cặp `(4, 12)` | Chụm ngón cái và ngón giữa khi các ngón khác gập tự nhiên bị nhận nhầm là nắm đấm và tự hủy về `IDLE` | Mở rộng đối xứng `is_fist_pose` kiểm tra cả `(4, 8)` so với khớp `5` và `(4, 12)` so với khớp `9` |
| Điều kiện cũ `not index_ext` còn sót trong `PinchGestureEngine.update` | Người dùng gập ngón trỏ để dễ chụm ngón giữa sẽ bị hủy phiên cuộn `UP` | Xóa hoàn toàn kiểm tra `not index_ext`. Chỉ hủy khi `is_fist_pose`, bàn tay quá nhỏ, mất tay quá hạn, hoặc timeout ở `PINCHED` |
| Ngón trỏ và ngón giữa có xu hướng di chuyển cùng nhau (liên động gân) | Dễ làm cả hai tỉ lệ cùng nhỏ gây chọn sai hướng cuộn | Áp dụng `pinch_ambiguity_margin = 0.15` (cặp kia phải `>= 0.50`) và giữ trạng thái chờ `AMBIGUOUS` khi hai cặp đều gần nhau |
| Khép cặp đang khóa để dừng cuộn nhưng cặp còn lại vô tình ở gần ngón cái | Có nguy cơ nhảy sang đổi hướng thay vì chỉ dừng cuộn | Quy tắc đổi cặp đòi hỏi `locked_ratio >= pinch_close_ratio + pinch_ambiguity_margin`, nên khi khép cặp đang khóa (`<= 0.35`) máy chắc chắn giữ khóa và đặt tốc độ `0` |
| Che khuất đầu ngón giữa `(12)` hoặc ngón cái `(4)` khi tay xoay nghiêng | MediaPipe làm nhiễu tọa độ hoặc rớt bàn tay ngắn gây giật tốc độ cuộn | Giữ `lost_hand_grace_s = 0.3`, luôn cập nhật `_prev_timestamp` ở mọi khung hình, giữ ngưỡng `pinch_min_hand_size`, và làm mượt tốc độ bằng EMA |
| Rung giá trị tỉ lệ quanh ranh giới `pinch_close_ratio` (`0.35`) | Máy nhảy qua lại liên tục giữa `PINCHED` và `SCROLLING` | Duy trì khoảng trễ hysteresis từ `0.35` đến `0.45` (`pinch_open_ratio`) và đặt tức thì `smoothed_speed = 0.0` khi khép `<= 0.35` |
| Tệp `config.json` cũ của người dùng còn chứa `pinch_horizontal_tolerance_deg` và `pinch_tilt_threshold_deg` | Ứng dụng có thể văng lỗi `TypeError` khi khởi tạo `AppConfig` | Dựa vào bộ lọc `known_fields` trong `load_config` để bỏ qua khóa cũ và khóa chặt bằng bài kiểm thử hồi quy trong `tests/test_config.py` |
| Chuỗi trạng thái `ENABLED \| SCROLLING (DOWN) 12.0` dài hơn trên cửa sổ xem trước rộng `320px` | Chữ trạng thái có thể đè lên chỉ số `fps` ở góc phải | Kiểm tra cỡ chữ và căn lề trong `preview.py` khi hiển thị chuỗi dài nhất (`SCROLLING (DOWN) 12.0`) |
