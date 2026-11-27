# Kế hoạch triển khai lớp `SLEEP` / `WAKE` và cơ chế kéo thả cho chế độ `modes` (`PLAN-wake.md`)

Tài liệu này trình bày kế hoạch nâng cấp chế độ cử chỉ `modes` của ứng dụng `gesture-scroll`.
Các thay đổi chỉ áp dụng cho chế độ `modes` cùng hàm dùng chung `is_fist_pose`.
Hai chế độ `pinch` và `classic` giữ nguyên hoàn toàn hành vi và bộ kiểm thử hiện có.

## 1. Các tệp cần thay đổi

### Tệp mã nguồn chỉnh sửa

- `src/gesture_scroll/types.py`:
  - Thêm `GesturePhase.SLEEPING = "sleeping"` để biểu diễn trạng thái ngủ của `ModesGestureEngine`.
  - Giữ nguyên mọi enum và trường hiện có trong `GestureAction` để không ảnh hưởng `pinch` và `classic`.
- `src/gesture_scroll/pinch.py`:
  - Thêm hàm thuần `is_thumbs_up(landmarks: Sequence[Landmark]) -> bool` nhận diện cử chỉ giơ ngón cái hướng lên.
  - Cập nhật `is_fist_pose(landmarks, pinch_close_ratio)` trả về `False` ngay khi `is_thumbs_up(landmarks)` đúng.
  - Giữ nguyên toàn bộ lớp `PinchGestureEngine` và các hàm còn lại.
- `src/gesture_scroll/config.py`:
  - Đổi giá trị mặc định của `mode_select_hold_s` từ `0.5` sang `1.0`.
  - Thêm 6 khóa cấu hình mới vào `AppConfig`:
    - `wake_hold_s: float = 1.0`
    - `sleep_after_idle_s: float = 10.0`
    - `sleep_fist_hold_s: float = 1.0`
    - `sleep_fps: int = 10`
    - `bunch_ratio: float = 0.25`
    - `clutch_hold_s: float = 1.0`
  - Bỏ 3 khóa `arrow_repeat`, `arrow_repeat_delay_s`, và `arrow_repeat_interval_s` khỏi `AppConfig` và `validate_config`.
  - Bổ sung kiểm tra miền hợp lệ cho 6 khóa mới trong `validate_config`.
  - Giữ cơ chế lọc `known_fields` trong `load_config` để bỏ qua an toàn các khóa cũ trong tệp cấu hình đời trước.
- `src/gesture_scroll/modes.py`:
  - Thêm hai hàm hình học thuần:
    - `fingertip_centroid(landmarks: Sequence[Landmark]) -> tuple[float, float]` tính tâm 5 đầu ngón tay `(4, 8, 12, 16, 20)`.
    - `is_bunched_pose(landmarks: Sequence[Landmark], bunch_ratio: float) -> bool` kiểm tra cả 5 đầu ngón nằm trong bán kính `bunch_ratio * hand_size` quanh tâm của chúng.
  - Nhập `is_thumbs_up` từ `gesture_scroll.pinch` và tái xuất cho kiểm thử cùng người gọi ngoài.
  - Thêm lớp nội bộ `_BunchClutch` thực hiện chu trình chụm 5 ngón, giữ yên để nạp (`ARMED`), kéo, và nhả sau 2 khung hình liên tiếp.
  - Thay mới `_ArrowsSubEngine` để dùng `_BunchClutch`, bỏ hoàn toàn cơ chế đẩy ra từ tâm tay và bỏ lặp phím.
  - Cập nhật `_NavigateSubEngine` để dùng `_BunchClutch` cho `SWIPE_BACK` (`Alt+Left`) và `SWIPE_FORWARD` (`Alt+Right`), bỏ hoàn toàn bộ phát hiện vuốt nhanh cũ.
  - Giữ cử chỉ chụm ngón cái-trỏ để nhấn `Esc` một lần mỗi lần chụm trong `_NavigateSubEngine`, nhưng chỉ kích hoạt khi clutch ở `WAIT`, bàn tay không chụm 5 ngón, và cặp `(4, 12)` tách rõ.
  - Bọc lớp `SLEEP` / `AWAKE` bên ngoài `ModesGestureEngine`:
    - Khởi tạo ở trạng thái `SLEEP` (`_awake = False`) và bỏ qua mọi đếm ngón, chụm ngón, hay hành động khi đang ngủ.
    - Đánh thức sang `AWAKE` khi giữ yên `is_thumbs_up` đủ `wake_hold_s`.
    - Theo dõi `_last_activity_ts` khi đang `AWAKE` và tự chuyển về `SLEEP` sau `sleep_after_idle_s` không hoạt động, đồng thời bỏ chế độ đang khóa.
    - Cho phép ngủ thủ công bằng nắm đấm giữ đủ `sleep_fist_hold_s` khi đang `AWAKE` và chưa khóa chế độ.
    - Giữ nguyên cơ chế nắm đấm `mode_exit_hold_s` (`0.3s`) trong chế độ đã khóa để chỉ thoát về chọn chế độ, kèm chốt chống tự ngủ ngay sau khi thoát.
    - Giữ nguyên hành vi `mode_timeout_s = 0.0` (không thoát chế độ khi mất tay), nhưng vẫn áp dụng tự ngủ sau `sleep_after_idle_s`.
- `src/gesture_scroll/app.py`:
  - Thêm phương thức `set_fps(target_fps: int) -> None` cho `FrameRateLimiter` để thay đổi chu kỳ chờ linh hoạt.
  - Thêm hàm thuần `target_fps_for_action(cfg: AppConfig, action: GestureAction) -> int` trả về `min(cfg.sleep_fps, cfg.fps)` khi `action.phase == GesturePhase.SLEEPING` và trả về `cfg.fps` trong các trạng thái khác.
  - Gọi `limiter.set_fps(target_fps_for_action(cfg, action))` trước `limiter.wait()` trong vòng lặp `run_app`.
- `src/gesture_scroll/preview.py`:
  - Hiển thị rõ trạng thái `SLEEP` với màu riêng, gợi ý `"Thumbs up 1s"` khi đang chờ đánh thức, và thanh tiến trình khi đang giữ ngón cái.
  - Hiển thị tiêu đề sạch (không gắn tiền tố `ENABLED | ` hoặc `DISABLED | `) cho các trạng thái của `modes`: `SLEEP`, `AWAKE`, `SELECT`, và các chế độ đã khóa.
  - Vẽ thanh tiến trình ở cạnh dưới cho cả 5 trường hợp giữ: đánh thức (`SLEEP`), ngủ thủ công (`AWAKE`), chọn chế độ (`SELECTING`), nạp clutch (`HOLD`), và thoát chế độ (`EXIT`).
  - Vẽ dấu thập điểm neo và khung ngưỡng `arrow_threshold` cho cả `ARROWS` và `NAVIGATE` khi clutch đang `ARMED`.
  - Giữ nguyên cách hiển thị của `pinch` và `classic`.
- `config.json`:
  - Cập nhật `mode_select_hold_s` thành `1.0`.
  - Thêm 6 khóa mới với giá trị mặc định.
  - Xóa 3 khóa `arrow_repeat`, `arrow_repeat_delay_s`, và `arrow_repeat_interval_s`.
- `README.md`:
  - Cập nhật bảng cử chỉ tiếng Việt cho chế độ mặc định `modes`: thêm lớp `SLEEP` / `WAKE`, cập nhật thời gian chọn `1.0` giây, cập nhật hướng dẫn chụm-kéo-nhả cho `ARROWS` và `NAVIGATE`.
  - Cập nhật bảng cấu hình `config.json`: thêm 6 khóa mới, đổi mặc định `mode_select_hold_s`, xóa 3 khóa lặp phím mũi tên, và ghi chú các khóa vuốt chỉ còn dùng cho `classic`.

### Tệp kiểm thử chỉnh sửa

- `tests/conftest.py`:
  - Thêm hàm tạo mốc giả lập `make_thumbs_up(cx=0.5, cy=0.5, scale=1.0)`.
  - Thêm hàm tạo mốc giả lập `make_bunch(cx=0.5, cy=0.5, spread_ratio=0.12, scale=1.0)` với tâm 5 đầu ngón đặt chính xác tại `(cx, cy)`.
  - Giữ nguyên toàn bộ các hàm tạo tay và fixture cũ.
- `tests/test_config.py`:
  - Cập nhật kiểm tra giá trị mặc định cho `mode_select_hold_s = 1.0` và 6 khóa mới.
  - Cập nhật danh sách giá trị không hợp lệ trong `test_validate_rejects_invalid_modes_thresholds`.
  - Bổ sung kiểm thử `load_config` nạp thành công tệp cũ có chứa `arrow_repeat`, `arrow_repeat_delay_s`, và `arrow_repeat_interval_s`.
- `tests/test_modes_state_machine.py`:
  - Cập nhật hàm trợ giúp `_lock_mode` để đánh thức động cơ trước khi chọn chế độ và dùng `mode_select_hold_s = 1.0`.
  - Thay các bài kiểm thử cũ của cơ chế đẩy mũi tên, lặp phím, và vuốt nhanh trong `NAVIGATE` bằng bộ kiểm thử mới cho `SLEEP` / `WAKE`, auto-sleep, ngủ bằng nắm đấm, và clutch chụm-kéo-nhả.
  - Bổ sung bài kiểm thử cho `target_fps_for_action` và `FrameRateLimiter.set_fps`.

### Tệp giữ nguyên không chỉnh sửa

- `src/gesture_scroll/gesture.py`, `src/gesture_scroll/camera.py`, `src/gesture_scroll/tracker.py`, `src/gesture_scroll/model_loader.py`, `src/gesture_scroll/native_logs.py`, `src/gesture_scroll/win_input.py`, `src/gesture_scroll/__init__.py`, `src/gesture_scroll/__main__.py`.
- `tests/test_camera.py`, `tests/test_gesture_poses.py`, `tests/test_state_machine.py`, `tests/test_pinch_state_machine.py`.

## 2. Máy trạng thái (Mermaid)

### Lớp ngoài `ModesGestureEngine` (`SLEEP` / `AWAKE` / chế độ khóa)

```mermaid
stateDiagram-v2
    [*] --> SLEEP

    SLEEP --> SLEEP: "Khong phai thumbs-up hoac giu < wake_hold_s (sleep_fps)"
    SLEEP --> AWAKE_IDLE: "Giu yen thumbs-up >= wake_hold_s"

    AWAKE_IDLE --> AWAKE_SELECTING: "Dem duoc 1, 2, hoac 3 ngon"
    AWAKE_IDLE --> SLEEP: "Nam dam >= sleep_fist_hold_s hoac nhan roi >= sleep_after_idle_s"

    AWAKE_SELECTING --> AWAKE_SELECTING: "Giu cung so ngon < mode_select_hold_s"
    AWAKE_SELECTING --> AWAKE_IDLE: "Doi ve 0/4 ngon, tay nho, hoac mat tay"
    AWAKE_SELECTING --> LOCKED_SCROLL: "Giu 1 ngon >= mode_select_hold_s"
    AWAKE_SELECTING --> LOCKED_ARROWS: "Giu 2 ngon >= mode_select_hold_s"
    AWAKE_SELECTING --> LOCKED_NAVIGATE: "Giu 3 ngon >= mode_select_hold_s"

    LOCKED_SCROLL --> AWAKE_IDLE: "Nam dam >= mode_exit_hold_s hoac mode_timeout_s > 0 va mat tay qua han"
    LOCKED_ARROWS --> AWAKE_IDLE: "Nam dam >= mode_exit_hold_s hoac mode_timeout_s > 0 va mat tay qua han"
    LOCKED_NAVIGATE --> AWAKE_IDLE: "Nam dam >= mode_exit_hold_s hoac mode_timeout_s > 0 va mat tay qua han"

    LOCKED_SCROLL --> SLEEP: "Nhan roi >= sleep_after_idle_s va khong dang pinch/scroll"
    LOCKED_ARROWS --> SLEEP: "Nhan roi >= sleep_after_idle_s va clutch khong HOLDING/ARMED"
    LOCKED_NAVIGATE --> SLEEP: "Nhan roi >= sleep_after_idle_s va clutch khong HOLDING/ARMED"
```

### Lớp trong `_BunchClutch` (dùng chung cho `ARROWS` và `NAVIGATE`)

```mermaid
stateDiagram-v2
    [*] --> WAIT

    WAIT --> WAIT: "Khong chum 5 ngon hoac mat tay"
    WAIT --> HOLDING: "Chum 5 ngon (is_bunched_pose)"

    HOLDING --> WAIT: "Mo tay hoac mat tay truoc clutch_hold_s"
    HOLDING --> HOLDING: "Giu chum yen < clutch_hold_s (dich qua nguong on dinh thi dat lai bo dem)"
    HOLDING --> ARMED: "Giu chum yen >= clutch_hold_s (luu anchor = tam 5 dau ngon)"

    ARMED --> ARMED: "Con chum (cap nhat EMA va hien huong) hoac 1 khung khong chum hoac mat tay <= lost_hand_grace_s"
    ARMED --> WAIT: "Mat tay > lost_hand_grace_s hoac giu nam dam thoat (huy, khong phat phim)"
    ARMED --> RELEASE_EVAL: "Khong chum 2 khung lien tiep"

    RELEASE_EVAL --> WAIT: "Offset > arrow_threshold -> phat 1 lan (ARROWS: mui ten, NAVIGATE: Back/Forward), con lai -> huy"
```

### Quy tắc chi tiết

1. **Nhận diện `is_thumbs_up(landmarks)` và loại trừ khỏi `is_fist_pose`**:
   - Tính `size = hand_size(landmarks)`. Trả về `False` nếu `size <= 0.0`.
   - Bốn ngón trỏ, giữa, áp út và út đều gập theo `is_finger_extended`.
   - Ngón cái duỗi hướng lên: `dist(4, 0) > dist(3, 0)`, `dist(4, 2) > dist(3, 2)`, và `landmarks[4].y < landmarks[3].y`.
   - Đầu ngón cái `(4)` nằm cao hơn rõ rệt khớp gốc ngón cái `(2)`: `landmarks[2].y - landmarks[4].y >= 0.25 * size`.
   - Đầu ngón cái `(4)` nằm cao hơn cả bốn khớp gốc ngón còn lại `(5, 9, 13, 17)`: `min_knuckle_y - landmarks[4].y >= 0.05 * size`.
   - `is_fist_pose` kiểm tra `if is_thumbs_up(landmarks): return False` nên giơ ngón cái không bao giờ bị xem là nắm đấm ở bất kỳ nơi nào.
   - Tư thế `make_fist()` hiện tại có `landmarks[4].y = cy - 0.02` lớn hơn `mcp_y = cy - 0.03`, nên `is_thumbs_up(make_fist())` luôn bằng `False`.

2. **Trạng thái `SLEEP` và đánh thức (`WAKE`)**:
   - Động cơ khởi tạo với `_awake = False` và không chạy đếm ngón hay bộ máy con.
   - Khi `landmarks is None`, `hand_size < pinch_min_hand_size`, hoặc `not is_thumbs_up(landmarks)`: đặt lại bộ đếm giữ và trả về `GesturePhase.SLEEPING`, `ActionType.NONE`, `mode = AppMode.DISABLED`, `hold_progress = 0.0`, `status_text = "SLEEP | Thumbs up 1s"`.
   - Khi `is_thumbs_up(landmarks)` đúng:
     - Lưu `_wake_hold_start = timestamp_s` và `_wake_hold_origin = hand_anchor_point(landmarks)` ở khung đầu tiên.
     - Nếu tâm tay lệch quá `palm_stability_threshold` (`0.06`) so với `_wake_hold_origin`, đặt lại `_wake_hold_start` và `_wake_hold_origin`.
     - Nếu `elapsed < wake_hold_s`, trả về `GesturePhase.SLEEPING`, `hold_progress = elapsed / wake_hold_s`, `status_text = f"SLEEP | WAKE {int(progress * 100)}%"`.
     - Nếu `elapsed >= wake_hold_s`, đặt `_awake = True`, `_last_activity_ts = timestamp_s`, xóa bộ đếm đánh thức, và trả về `GesturePhase.IDLE`, `mode = AppMode.ENABLED`, `status_text = "AWAKE | SELECT"`.

3. **Tự động ngủ (`auto sleep`) và ngủ thủ công (`manual sleep`)**:
   - Một khung hình khi đang `AWAKE` được coi là "có hoạt động" nếu thỏa ít nhất một điều kiện:
     - Phát hành động thực (`action.action_type` thuộc `SCROLL`, `KEY_PRESS`, `SWIPE_BACK`, `SWIPE_FORWARD`).
     - Đang chọn chế độ (`action.phase == GesturePhase.SELECTING`) hoặc vừa khóa chế độ ở khung hiện tại.
     - Đang giữ nắm đấm để thoát chế độ, hoặc vừa thoát chế độ về `AWAKE` ở khung hiện tại.
     - Đang trong chế độ `SCROLL` và `PinchGestureEngine` đang ở `GesturePhase.PINCHED` hoặc `GesturePhase.SCROLLING`.
     - Đang trong chế độ `ARROWS` hoặc `NAVIGATE` và `_BunchClutch` đang ở `HOLDING` hoặc `ARMED`.
   - Khi có hoạt động, cập nhật `_last_activity_ts = timestamp_s`.
   - Khi không có hoạt động và `sleep_after_idle_s > 0.0`: nếu `timestamp_s - _last_activity_ts >= sleep_after_idle_s`, gọi `_enter_sleep()` để xóa chế độ đang khóa cùng mọi bộ máy con và trả về `GesturePhase.SLEEPING`.
   - Ngủ thủ công bằng nắm đấm khi `AWAKE` chưa khóa chế độ:
     - Chỉ kích hoạt khi `is_fist_pose` đúng và `_sleep_fist_latched` là `False`.
     - Giữ liên tục đủ `sleep_fist_hold_s` (`1.0s`) sẽ chuyển sang `SLEEP`.
     - Khi chưa đủ `sleep_fist_hold_s`, trả về `GesturePhase.IDLE`, `hold_progress = progress`, `status_text = f"AWAKE | SLEEP {int(progress * 100)}%"`.
     - Khi thoát một chế độ đã khóa bằng nắm đấm (`0.3s`), đặt `_sleep_fist_latched = True` và chỉ mở chốt sau khi bàn tay không còn là nắm đấm hoặc rời khung hình.

4. **Chế độ `ARROWS` và `NAVIGATE` dùng `_BunchClutch`**:
   - Nhận diện chụm 5 ngón bằng `is_bunched_pose(landmarks, bunch_ratio)`.
   - Khi `ARMED`, mỗi khung hình còn chụm sẽ làm mượt `fingertip_centroid(landmarks)` qua `apply_ema(..., smoothing_alpha)` và tính `raw_dx = smoothed_x - anchor_x`, `dy = smoothed_y - anchor_y`.
   - Áp dụng xử lý gương như hiện nay: `dx = raw_dx if flip_horizontal else -raw_dx`.
   - Xác định trục trội: nếu `abs(dx) >= abs(dy)` thì chọn `"right"` (`dx > 0`) hoặc `"left"` (`dx < 0`) với `dom_offset = abs(dx)`. Ngược lại chọn `"down"` (`dy > 0`) hoặc `"up"` (`dy < 0`) với `dom_offset = abs(dy)`.
   - Khi không chụm: tăng `_unbunch_frames` và giữ nguyên giá trị EMA cuối cùng lúc còn chụm.
   - Đủ 2 khung hình liên tiếp không chụm mới thực hiện nhả (`release`), đặt clutch về `WAIT`, và kiểm tra `dom_offset > arrow_threshold`:
     - Trong `ARROWS`: phát `ActionType.KEY_PRESS` với `key_name` tương ứng đúng 1 lần, ngược lại hủy (`ActionType.NONE`).
     - Trong `NAVIGATE`: phát `ActionType.SWIPE_BACK` cho `"left"` và `ActionType.SWIPE_FORWARD` cho `"right"` đúng 1 lần. Hướng `"up"`, `"down"`, hoặc `dom_offset <= arrow_threshold` đều hủy.
   - Trong `NAVIGATE`, cử chỉ `Esc` kiểm tra chụm ngón cái-trỏ chỉ khi clutch ở `WAIT`, `not is_bunched_pose(...)`, và `detect_pinch_pair(index_ratio, middle_ratio, config) == "index"` để chụm 5 ngón không bao giờ bấm nhầm `Esc`. Chốt mở lại khi `pair_ratio(landmarks, 4, 8) >= pinch_open_ratio`.
   - Khi `is_fist_pose` đúng trong `ARROWS` hoặc `NAVIGATE` (và không phải `is_bunched_pose`), phương thức `on_fist_hold` sẽ gọi `clutch.reset()` để hủy kéo an toàn trong lúc đếm `mode_exit_hold_s`.
   - Mọi tư thế khác ngoài chụm 5 ngón (và ngoài chụm `Esc` trong `NAVIGATE`) không tạo ra hành động nào.

5. **Tốc độ khung hình `sleep_fps` trong `app.py`**:
   - Vòng lặp chính đọc `action.phase == GesturePhase.SLEEPING` qua `target_fps_for_action(cfg, action)`.
   - Khi `SLEEPING`, `FrameRateLimiter` chạy ở `min(cfg.sleep_fps, cfg.fps)` (mặc định `10` fps) để giảm tải CPU và MediaPipe.
   - Ngay khi `ModesGestureEngine` thức dậy (`phase != GesturePhase.SLEEPING`), `FrameRateLimiter` quay lại `cfg.fps` (mặc định `30` fps).
   - Hai chế độ `pinch` và `classic` không bao giờ trả về `GesturePhase.SLEEPING`, nên luôn chạy ở `cfg.fps`.

## 3. Các khóa cấu hình và giá trị mặc định

### Khóa mới và khóa đổi mặc định

| Khóa cấu hình | Kiểu | Mặc định | Quy tắc kiểm tra hợp lệ | Ý nghĩa |
|---|---|---|---|---|
| `wake_hold_s` | `float` | `1.0` | `val > 0.0` | Thời gian giữ yên cử chỉ giơ ngón cái (giây) để đánh thức từ `SLEEP` |
| `sleep_after_idle_s` | `float` | `10.0` | `val >= 0.0` | Thời gian nhàn rỗi (giây) trước khi tự ngủ và bỏ chế độ khóa (`0` = tắt tự ngủ) |
| `sleep_fist_hold_s` | `float` | `1.0` | `val > 0.0` | Thời gian giữ nắm đấm (giây) để ngủ thủ công khi đang `AWAKE` chưa khóa chế độ |
| `sleep_fps` | `int` | `10` | `val > 0` | Tốc độ khung hình tối đa của vòng lặp chính khi ở trạng thái `SLEEP` |
| `bunch_ratio` | `float` | `0.25` | `val > 0.0` | Ngưỡng tỉ lệ `dist(tip, centroid) / hand_size` tối đa để nhận diện chụm 5 đầu ngón tay |
| `clutch_hold_s` | `float` | `1.0` | `val > 0.0` | Thời gian giữ yên chụm 5 ngón (giây) để nạp trạng thái `ARMED` trong `ARROWS` và `NAVIGATE` |
| `mode_select_hold_s` | `float` | `1.0` (cũ: `0.5`) | `val > 0.0` | Thời gian giữ ổn định số ngón tay (giây) để khóa chế độ |

### Khóa bị xóa khỏi `AppConfig` và `config.json`

- `arrow_repeat`
- `arrow_repeat_delay_s`
- `arrow_repeat_interval_s`

`load_config` lọc dữ liệu JSON qua `known_fields`, nên các tệp `config.json` cũ còn chứa 3 khóa này vẫn nạp thành công và không phát sinh lỗi.

### Khóa hiện có tiếp tục giữ nguyên

- Dùng bởi `modes`: `gesture_mode` (`"modes"`), `mode_exit_hold_s` (`0.3`), `mode_timeout_s` (`0.0`), `arrow_threshold` (`0.08`), `smoothing_alpha` (`0.35`), `flip_horizontal` (`true`), `fps` (`30`), `lost_hand_grace_s` (`0.3`), `palm_stability_threshold` (`0.06`), và nhóm khóa `pinch_*` / `step_timeout_s` / `invert_scroll`.
- Dùng bởi `classic`: `sensitivity`, `deadzone`, `palm_hold_seconds`, `pose_debounce_frames`, `swipe_threshold`, `swipe_window_seconds`, `swipe_cooldown_seconds`.

## 4. Danh sách kiểm thử (`pytest`)

Toàn bộ kiểm thử mới là kiểm thử đơn vị thuần Python dùng điểm mốc giả lập, không cần webcam hay Win32 GUI.

### Nhóm kiểm thử mới trong `tests/test_modes_state_machine.py`

1. `test_starts_asleep_and_ignores_all_gestures`: Khởi tạo `ModesGestureEngine` ở `SLEEP`, kiểm tra đếm 1/2/3/4 ngón, nắm đấm, chụm ngón `pinch`, và chụm 5 ngón đều trả về `GesturePhase.SLEEPING`, `ActionType.NONE`, `active_mode is None`, và hiển thị gợi ý `"Thumbs up 1s"`.
2. `test_thumbs_up_hold_wakes_and_shorter_hold_does_not`: Giữ `make_thumbs_up()` ngắn hơn `wake_hold_s` (`0.5s`, `0.9s`) báo đúng `hold_progress` nhưng vẫn ở `SLEEP`. Giữ đủ `1.0s` chuyển sang `AWAKE` (`GesturePhase.IDLE`). Di chuyển tay mạnh hoặc bỏ cử chỉ giữa chừng đặt lại bộ đếm.
3. `test_thumbs_up_is_not_treated_as_fist`: Kiểm tra `is_thumbs_up(make_thumbs_up())` đúng, `is_fist_pose(make_thumbs_up(), 0.35)` sai, `is_thumbs_up(make_fist())` sai, và `is_fist_pose(make_fist(), 0.35)` đúng. Xác nhận giữ `make_thumbs_up()` lâu trong `AWAKE` không kích hoạt ngủ bằng nắm đấm và trong chế độ đã khóa không thoát chế độ.
4. `test_auto_sleep_after_idle_drops_locked_mode`: Kiểm tra cả hai trường hợp `AWAKE` chưa khóa và đang khóa chế độ (`SCROLL`, `ARROWS`, `NAVIGATE`, kể cả khi mất tay với `mode_timeout_s = 0.0`). Sau `< 10s` nhàn rỗi vẫn thức và giữ nguyên chế độ. Đạt `10s` tự về `SLEEP` và xóa `active_mode`.
5. `test_auto_sleep_paused_while_clutch_armed_or_pinch_active`: Xác nhận không tự ngủ quá `10s` khi đang giữ chọn chế độ, khi clutch trong `ARROWS` / `NAVIGATE` đang `HOLDING` hoặc `ARMED`, và khi `SCROLL` đang ở `PINCHED` hoặc `SCROLLING` (kể cả khi dừng tốc độ `0.0`). Sau khi kết thúc cử chỉ và nhàn rỗi thêm `10s` mới ngủ.
6. `test_fist_hold_1s_when_unlocked_sleeps_and_shorter_does_not`: Khi `AWAKE` chưa khóa, giữ nắm đấm `0.5s` hiển thị tiến trình ngủ nhưng chưa ngủ, thả ra thì đặt lại. Giữ đủ `1.0s` chuyển sang `SLEEP`.
7. `test_fist_hold_0_3s_in_locked_mode_exits_to_selection_only`: Trong cả `SCROLL`, `ARROWS`, và `NAVIGATE`, giữ nắm đấm `0.3s` chỉ thoát về `AWAKE` (chọn chế độ) và không chuyển sang `SLEEP`, kể cả nếu người dùng chưa kịp thả nắm đấm trong các khung ngay sau đó.
8. `test_mode_selection_requires_1_0s_hold`: Xác nhận giữ 1/2/3 ngón tại `0.5s` và `0.9s` vẫn ở `SELECTING` với đúng `hold_progress`, chỉ khóa chế độ khi đủ `1.0s`, và đổi số ngón đặt lại bộ đếm.
9. `test_arrows_bunch_hold_drag_each_direction_and_release_once`: Trong `ARROWS`, giữ `make_bunch()` chưa đủ `1.0s` ở trạng thái `HOLD`, đủ `1.0s` vào `ARMED` và đặt `anchor_x`/`anchor_y`. Kéo sang trái, phải, lên, xuống, và kéo chéo (kiểm tra trục trội) chỉ cập nhật chuỗi preview `ARMED -> <DIR>` mà chưa phát phím. Nhả 1 khung chưa phát (chống rung). Nhả khung thứ 2 phát `ActionType.KEY_PRESS` đúng 1 lần rồi quay về `WAIT`.
10. `test_arrows_short_drag_cancels_mirror_and_other_poses_ignored`: Trong `ARROWS`, kéo `<= arrow_threshold` (`0.08`) rồi nhả 2 khung hủy không phát phím. Kiểm tra cả `flip_horizontal = True` và `flip_horizontal = False` cùng tác dụng làm mượt EMA. Kiểm tra các tư thế khác (1/2/3/4 ngón, `make_pinch_hand`) không làm gì.
11. `test_navigate_bunch_drag_left_right_release_and_vertical_cancel`: Trong `NAVIGATE`, chụm-giữ `1.0s` rồi kéo trái và nhả 2 khung phát `SWIPE_BACK` đúng 1 lần. Kéo phải và nhả 2 khung phát `SWIPE_FORWARD` đúng 1 lần. Kéo lên, xuống, hoặc kéo ngắn `<= 0.08` đều hủy, đồng thời xử lý đúng `flip_horizontal`. Xác nhận vuốt ngang nhanh kiểu cũ không còn kích hoạt điều hướng.
12. `test_navigate_esc_once_per_pinch_and_bunch_does_not_trigger_esc`: Trong `NAVIGATE`, chụm ngón cái-trỏ (`detect_pinch_pair == "index"`) phát `Esc` đúng 1 lần và cần mở `>= pinch_open_ratio` để nhả chốt. Xác nhận chụm 5 ngón (`make_bunch()`) không bao giờ kích hoạt nhầm `Esc`.
13. `test_sleep_fps_selected_when_asleep_and_normal_fps_when_awake`: Kiểm tra `target_fps_for_action` trả về `cfg.sleep_fps` (`10`) khi `action.phase == GesturePhase.SLEEPING`, trả về `cfg.fps` (`30`) khi `AWAKE` hoặc ở chế độ `pinch`/`classic`, và `FrameRateLimiter.set_fps` cập nhật chính xác `interval`.

### Cập nhật kiểm thử trong `tests/test_config.py` và các bài hiện có

- `tests/test_config.py`:
  - Cập nhật `test_default_gesture_mode_is_modes` kiểm tra 6 mặc định mới, `mode_select_hold_s == 1.0`, và xác nhận không còn 3 thuộc tính `arrow_repeat*`.
  - Cập nhật `test_validate_rejects_invalid_modes_thresholds` cho 6 khóa mới (`wake_hold_s <= 0`, `sleep_after_idle_s < 0`, `sleep_fist_hold_s <= 0`, `sleep_fps <= 0`, `bunch_ratio <= 0`, `clutch_hold_s <= 0`).
  - Thêm `test_load_config_ignores_removed_arrow_repeat_keys` xác nhận `load_config` nạp tệp chứa `arrow_repeat`, `arrow_repeat_delay_s`, và `arrow_repeat_interval_s` mà không lỗi.
- `tests/test_modes_state_machine.py`:
  - Cập nhật `test_zero_and_four_fingers_select_nothing` vì giữ nắm đấm (`make_fingers(0)`) đủ `1.0s` khi chưa khóa nay chuyển sang `SLEEP`, còn 4 ngón và `make_thumbs_up()` giữ ở `IDLE`.
  - Cập nhật `test_default_only_fist_exits_mode_never_hand_absence` tách rõ giữ chế độ khi mất tay `< sleep_after_idle_s` và tự ngủ khi mất tay `>= sleep_after_idle_s`.
  - Cập nhật `test_hand_absence_short_keeps_mode_and_long_exits`, `test_each_finger_count_selects_expected_mode`, `test_locked_mode_ignores_hand_shape_changes_including_one_finger_middle_on_thumb`, và `test_scroll_mode_delegates_to_pinch_engine` để đánh thức trước và dùng `1.0s` chọn chế độ.
- Giữ nguyên và chạy xanh toàn bộ `tests/test_camera.py`, `tests/test_gesture_poses.py`, `tests/test_state_machine.py`, và `tests/test_pinch_state_machine.py`.

## 5. Rủi ro và hướng xử lý

| Rủi ro | Ảnh hưởng | Biện pháp giảm thiểu |
|---|---|---|
| Chụm 5 ngón trong `NAVIGATE` làm nhỏ khoảng cách `(4, 8)` | Có thể kích hoạt nhầm `Esc` mỗi khi người dùng bắt đầu chụm để kéo Back/Forward | Chỉ cho phép `Esc` khi clutch ở `WAIT`, `not is_bunched_pose`, và `detect_pinch_pair == "index"` (tức ngón giữa tách rõ khỏi ngón cái) |
| Tư thế chụm 5 ngón bị biến dạng phối cảnh khi hướng thẳng camera | Có thể bị `is_fist_pose` nhận nhầm là nắm đấm và thoát chế độ sau `0.3s` | Trong `ARROWS` và `NAVIGATE`, không tính là nắm đấm thoát khi `is_bunched_pose` đang đúng, đồng thời giữ `clutch_hold_s` tách biệt với nắm đấm |
| Mở ngón tay lúc nhả clutch làm tâm 5 đầu ngón nhảy lệch | Có thể đổi hướng hoặc vượt ngưỡng ngoài ý muốn ở 2 khung nhả | Đóng băng giá trị EMA cuối cùng từ khung còn chụm trong suốt 2 khung hình kiểm tra nhả |
| Người dùng vẫn giữ nắm đấm thêm một lúc ngay sau khi thoát chế độ (`0.3s`) | Dễ vô tình kích hoạt ngủ thủ công sau khi vừa thoát chế độ | Đặt chốt `_sleep_fist_latched = True` khi thoát chế độ bằng nắm đấm và chỉ cho ngủ thủ công sau khi đã thả nắm đấm ít nhất 1 khung |
| Định nghĩa `is_thumbs_up` quá lỏng làm ảnh hưởng `make_fist()` cũ | Phá vỡ các bài kiểm thử `is_fist_pose` và `PinchGestureEngine` hiện có | Yêu cầu đầu ngón cái `(4)` cao hơn khớp gốc ngón cái `(2)` tối thiểu `0.25 * hand_size` và cao hơn cả 4 khớp gốc ngón `(5, 9, 13, 17)` tối thiểu `0.05 * hand_size` |
| Giơ 0 ngón (`make_fingers(0)`) trùng với nắm đấm trong bài kiểm thử cũ | Bài kiểm thử `test_zero_and_four_fingers_select_nothing` sẽ thất bại tại `t = 1.0s` vì chạm ngưỡng ngủ thủ công | Cập nhật bài kiểm thử cũ để phân biệt rõ 4 ngón / giơ ngón cái (không ngủ) với nắm đấm `1.0s` (ngủ) |
| Kéo chụm trong lúc đang `ARMED` rồi nắm đấm để thoát hoặc rút tay ra khỏi camera | Nếu coi là nhả clutch thì sẽ bấm nhầm phím mũi tên hoặc Back/Forward | Khi `on_fist_hold` chạy hoặc mất tay quá `lost_hand_grace_s`, gọi `clutch.reset()` để hủy an toàn mà không phát hành động |
| Người dùng cấu hình `fps` nhỏ hơn `sleep_fps` (ví dụ `fps = 8`, `sleep_fps = 10`) | Ứng dụng có thể chạy nhanh hơn lúc ngủ thay vì tiết kiệm CPU | Dùng `min(cfg.sleep_fps, cfg.fps)` trong `target_fps_for_action` để đảm bảo tốc độ ngủ không bao giờ vượt tốc độ thức |
| Chuỗi trạng thái mới trên cửa sổ xem trước rộng `320px` (như `NAVIGATE \| ARMED -> CANCEL`) | Chữ có thể tràn sang vùng hiển thị `fps` bên phải | Dùng chữ viết tắt gọn (`FWD`, `BACK`, `WAIT`, `HOLD`, `ARMED`) và giữ cơ chế tự thu nhỏ `title_scale` trong `preview.py` |
