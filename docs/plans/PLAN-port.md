# Kế hoạch port `gesture-scroll` sang Rust

## Mục tiêu và phạm vi

Mục tiêu là tạo một tệp thực thi Rust duy nhất (`gesture-scroll.exe`) trong thư mục `rust/`.
Ứng dụng Rust tái hiện đầy đủ hành vi của chế độ mặc định `gesture_mode = "modes"` trong bản Python.

Các hành vi bắt buộc phải khớp bản Python:

- Đánh thức từ `SLEEP` bằng cử chỉ giơ ngón cái (`wake_hold_s`, kiểm tra độ ổn định).
- Chọn chế độ theo số ngón tay mở không tính ngón cái (`1` là `SCROLL`, `2` là `ARROWS`, `3` là `NAVIGATE`).
- Cuộn trang trong `SCROLL` bằng máy trạng thái `PinchGestureEngine` (cái-trỏ cuộn xuống, cái-giữa cuộn lên, làm mượt EMA, đổi hướng, tạm dừng về `0.0`).
- Bấm phím mũi tên trong `ARROWS` bằng chụm 5 ngón hoặc chụm cái-trỏ/cái-giữa (`clutch_hold_s` -> kéo -> thả 2 khung hình).
- Điều hướng trong `NAVIGATE` bằng kéo 5 ngón trái/phải (`Alt+Left`, `Alt+Right`) và giữ chụm cái-trỏ để bấm `Esc`.
- Nắm tay để thoát chế độ (`mode_exit_hold_s`, có chốt `sleep_fist_latched`) hoặc cho ứng dụng ngủ (`sleep_fist_hold_s`).
- Tự động ngủ khi rảnh (`sleep_after_idle_s`) và hạ tốc độ khung hình khi ngủ (`sleep_fps`).
- Đọc cùng các khóa trong `config.json` với đúng giá trị mặc định của `config.py`.
- Gửi lệnh chuột và phím qua Win32 `SendInput` với cùng quy ước dấu và bộ tích lũy cuộn.
- Đọc webcam trên luồng nền và chỉ giữ khung hình mới nhất.
- Hiển thị cửa sổ xem trước lật gương, luôn nằm trên cùng, có khung xương tay, các đường dẫn hướng và thanh trạng thái.

Các phần chủ động bỏ qua trong bản port này:

- Không port chế độ `gesture_mode = "pinch"` chạy độc lập. Máy trạng thái `PinchGestureEngine` vẫn tồn tại để phục vụ chế độ `SCROLL` bên trong `ModesGestureEngine`.
- Không port chế độ `gesture_mode = "classic"` (`GestureEngine` trong `gesture.py`).
- Không cần tự tải mô hình từ mạng (`model_loader.py`). Bản Rust dùng sẵn hai tệp ONNX cục bộ trong `models/`.

## Bố cục module

Tổ chức `rust/` thành một crate có cả thư viện (`src/lib.rs`) và tệp thực thi (`src/main.rs`).
Đổi tên gói và tệp thực thi trong `rust/Cargo.toml` từ `hand-spike` sang `gesture-scroll`.

```text
rust/
├── Cargo.toml
├── build-release.ps1          # Script đóng gói thư mục phát hành và file zip
├── models/
│   ├── hand_detector.onnx
│   └── hand_landmarks.onnx
└── src/
    ├── lib.rs                 # Khai báo và export các module
    ├── main.rs                # Điểm vào CLI, gọi app::run()
    ├── types.rs               # [Thuần logic] Landmark, enum trạng thái, GestureAction, trait GestureEngine
    ├── config.rs              # [Thuần logic] AppConfig, default, validate_config, load_config
    ├── geometry.rs            # [Thuần logic] Hàm hình học 21 điểm mốc, EMA, nhận dáng tay
    ├── pinch.rs               # [Thuần logic] PinchGestureEngine và tốc độ cuộn
    ├── modes.rs               # [Thuần logic] ModesGestureEngine, BunchClutch, Arrows, Navigate
    ├── pacing.rs              # [Thuần logic] FrameRateLimiter, target_fps_for_action, app_base_dir
    ├── font.rs                # [Thuần logic] Font bitmap 5x7 ASCII nhúng sẵn (0 phụ thuộc)
    ├── tracker.rs             # [ONNX] HandTracker bọc palm + landmark + theo dõi ROI
    ├── palm.rs                # [ONNX] Giữ nguyên từ spike: anchor, letterbox, NMS, palm_to_roi
    ├── landmark.rs            # [ONNX] Giữ nguyên từ spike: warp ROI 224x224, unproject, landmarks_to_roi
    ├── camera.rs              # [I/O] Trait FrameSource, luồng nền CameraStream, NokhwaCapture, lật gương
    ├── win_input.rs           # [Win32] Trait InputController, WindowsSendInputController (SendInput)
    ├── preview.rs             # [UI] Cửa sổ minifb, vẽ khung xương, đường dẫn hướng, thanh trạng thái
    ├── app.rs                 # [Điều phối] Vòng lặp chính kết nối camera, tracker, engine, input, preview
    └── test_helpers.rs        # [#[cfg(test)]] Tạo 21 điểm mốc tổng hợp như tests/conftest.py
```

Nguyên tắc tách phụ thuộc:

- Các module `[Thuần logic]` không nhập `nokhwa`, `minifb`, `ort` hay `windows-sys`.
- Toàn bộ bài kiểm thử máy trạng thái và cấu hình chạy độc lập, không cần webcam và không mở cửa sổ.
- `camera.rs` và `win_input.rs` định nghĩa trait trừu tượng để kiểm thử luồng nền và chuỗi `INPUT` mà không gọi phần cứng thật.

## Bảng ánh xạ tệp Python sang module Rust

| Tệp Python | Module Rust | Ghi chú |
|---|---|---|
| `src/gesture_scroll/types.py` | `src/types.rs` | Giữ `Landmark` (`f64`), `AppMode`, `GesturePhase`, `LockedMode`, `ActionType`, `KeyName`, `GestureAction`. Bỏ `HandPose` của chế độ `classic`. |
| `src/gesture_scroll/config.py` | `src/config.rs` | Giữ toàn bộ trường và giá trị mặc định của `AppConfig`. Hỗ trợ đọc thiếu khóa, bỏ qua khóa cũ không còn dùng và kiểm tra biên. |
| `src/gesture_scroll/gesture.py` | `src/geometry.rs` | Chỉ port các hàm dùng chung: `is_finger_extended`, `hand_anchor_point`, `apply_ema`. Bỏ `classify_pose`, `compute_scroll_delta`, `GestureEngine`. |
| `src/gesture_scroll/pinch.py` | `src/geometry.rs`, `src/pinch.rs` | Đưa hàm hình học (`hand_axis_vector`, `hand_size`, `pair_ratio`, `detect_pinch_pair`, `is_thumbs_up`, `is_fist_pose`) vào `geometry.rs`. Giữ `PinchGestureEngine` ở `pinch.rs`. |
| `src/gesture_scroll/modes.py` | `src/geometry.rs`, `src/modes.rs` | Đưa `count_extended_fingers`, `fingertip_centroid`, `is_bunched_pose`, `is_thumb_pinch_clutch` vào `geometry.rs`. Giữ `BunchClutch`, `ArrowsSubEngine`, `NavigateSubEngine`, `ModesGestureEngine` ở `modes.rs`. |
| `src/gesture_scroll/tracker.py` | `src/tracker.rs`, `src/palm.rs`, `src/landmark.rs` | Giữ nguyên thuật toán phát hiện lòng bàn tay, theo dõi ROI và mô hình điểm mốc từ spike. Chuyển đổi tọa độ từ `f32` sang `Landmark` (`f64`). |
| `src/gesture_scroll/model_loader.py` | Không port | Bản Rust tải trực tiếp `models/hand_detector.onnx` và `models/hand_landmarks.onnx` cạnh tệp exe. Báo lỗi rõ nếu thiếu tệp. |
| `src/gesture_scroll/camera.py` | `src/camera.rs` | Port cơ chế `CameraStream` (luồng nền, biến đếm `seq`/`read_seq`, `Condvar`, `timeout`, chỉ giữ khung mới nhất) bọc quanh `nokhwa`. |
| `src/gesture_scroll/win_input.py` | `src/win_input.rs` | Port `WindowsSendInputController` dùng `windows-sys` (`SendInput`), `WHEEL_DELTA = 120`, tích lũy phần lẻ, `Alt+Left/Right` nguyên tử 4 sự kiện, phím đơn 2 sự kiện. |
| `src/gesture_scroll/preview.py` | `src/preview.rs`, `src/font.rs` | Port cửa sổ `minifb` luôn trên cùng, lật gương, vẽ khung xương, khung kéo `ARROWS`/`NAVIGATE`, vạch chụm `SCROLL`, thanh tiến trình giữ, thanh thông tin dưới và thanh trạng thái trên kèm FPS. |
| `src/gesture_scroll/app.py` | `src/app.rs`, `src/pacing.rs`, `src/main.rs` | Port `app_base_dir`, `FrameRateLimiter`, `target_fps_for_action`, phân tích tham số CLI (`--config`, `--models-dir`, `--verbose`) và vòng lặp chính. |
| `src/gesture_scroll/native_logs.py` | `src/tracker.rs`, `src/main.rs` | Không cần chuyển hướng `stderr` của MediaPipe. Mặc định đặt mức log ONNX Runtime ở mức lỗi và chỉ in thông tin chi tiết khi có `--verbose`. |
| `tests/conftest.py` | `src/test_helpers.rs` | Port toàn bộ hàm tạo 21 điểm mốc tổng hợp dưới `#[cfg(test)]`. |

## Các máy trạng thái cần port

Dùng kiểu `f64` cho toàn bộ tọa độ `Landmark`, thời gian `timestamp_s`, ngưỡng cấu hình và hằng số `_TIME_EPS = 1e-9`.
Cách này giữ sai số dấu phẩy động trùng khớp với Python và giúp toàn bộ phép so sánh mốc thời gian chính xác.

### 1. `PinchGestureEngine` (`src/pinch.rs`)

Phục vụ cuộn liên tục bên trong chế độ `SCROLL`.

- Trạng thái: `phase` (`Idle`, `Pinched`, `Scrolling`), `locked_direction` (`Option<i8>`: `-1` cho xuống, `+1` cho lên), `smoothed_speed`, `step_entered_at`, `last_hand_seen_ts`, `prev_timestamp`.
- Quy ước dấu và tốc độ:
  - Chụm cái-trỏ (`4-8`) khóa hướng `-1` (`DOWN`, `scroll_delta < 0`).
  - Chụm cái-giữa (`4-12`) khóa hướng `+1` (`UP`, `scroll_delta > 0`).
  - Nếu cả hai cặp đều gần trong biên `pinch_close_ratio + pinch_ambiguity_margin`, giữ `Idle` và hiện `AMBIGUOUS`.
  - Khi cặp khóa mở đạt `>= pinch_open_ratio`, chuyển sang `Scrolling`.
  - Tốc độ thô là `min(pinch_max_speed, max(0, ratio - pinch_close_ratio) * pinch_sensitivity)`, qua EMA `smoothing_alpha`.
  - Khi cặp khóa đóng về `<= pinch_close_ratio`, đặt tốc độ về `0.0` và giữ nguyên hướng khóa.
  - Nếu đảo chiều (`invert_scroll = true`), đổi dấu `effective_direction`.
  - `scroll_delta = effective_direction * smoothed_speed * dt`.
- Chuyển đổi và bảo vệ:
  - Đang `Pinched` hoặc `Scrolling` mà cặp còn lại đóng `< pinch_close_ratio` trong khi cặp khóa mở `>= clear_locked`, lập tức đổi hướng sang `Pinched` và đặt lại `step_entered_at`.
  - Hết hạn `step_timeout_s` chỉ áp dụng cho `Pinched`, không áp dụng cho `Scrolling`.
  - Mất tay trong `<= lost_hand_grace_s` giữ nguyên pha, trả `scroll_delta = 0.0` và vẫn cập nhật `prev_timestamp` để tránh nhảy vọt `dt`.
  - Nắm tay thật (`is_fist_pose`) hoặc tay quá nhỏ (`hand_size < pinch_min_hand_size`) lập tức đặt lại về `Idle`.

### 2. `BunchClutch` (`src/modes.rs`)

Máy trạng thái dùng chung cho thao tác "chụm -> giữ -> kéo -> thả" của `ARROWS` và `NAVIGATE`.

- Cờ `allow_thumb_pinch`: bật `true` cho `ARROWS`, tắt `false` cho `NAVIGATE`.
- Trạng thái: `Wait`, `Holding`, `Armed`.
- Nhận tư thế chụm:
  - Kiểm tra `is_bunched_pose(landmarks, bunch_ratio)` (cả 5 đầu ngón nằm trong bán kính `bunch_ratio * hand_size` quanh tâm 5 đầu ngón).
  - Nếu chưa đạt và `allow_thumb_pinch = true`, kiểm tra thêm `is_thumb_pinch_clutch` với độ trễ (`pinch_close_ratio` khi chưa `Armed`, `pinch_open_ratio` khi đang `Armed`, loại trừ nắm tay).
- Chuyển trạng thái:
  - `Wait -> Holding`: lưu `hold_start` và `hold_origin` tại tâm 5 đầu ngón.
  - `Holding`: nếu lệch khỏi `hold_origin` quá `palm_stability_threshold` theo trục X hoặc Y, đặt lại `hold_start` và `hold_origin`. Khi giữ đủ `clutch_hold_s`, chuyển sang `Armed` và ghi `anchor`, `smoothed_x`, `smoothed_y`.
  - `Armed`: khi còn chụm, cập nhật `smoothed_x`/`smoothed_y` bằng EMA và tính hướng chính (`left`, `right`, `up`, `down`) cùng độ lệch `dom_offset`. Đảo dấu `dx` khi `flip_horizontal = false`.
  - Thả tay: cần đúng `2` khung hình liên tiếp không chụm (`UNBUNCH_RELEASE_FRAMES = 2`) mới phát sự kiện `Released` và đặt lại về `Wait`.
  - Mất tay khi đang `Holding` đặt lại ngay. Mất tay khi đang `Armed` chờ tối đa `lost_hand_grace_s`.

### 3. `ArrowsSubEngine` và `NavigateSubEngine` (`src/modes.rs`)

- `ArrowsSubEngine`:
  - Dùng `BunchClutch` với `allow_thumb_pinch = true`.
  - Khi `Armed`: nếu `dom_offset > arrow_threshold`, hiện `ARROWS | ARMED -> <DIR>`, ngược lại hiện `ARROWS | ARMED -> CANCEL`.
  - Khi `Released`: nếu vượt `arrow_threshold`, phát đúng một `ActionType::KeyPress` (`left`/`right`/`up`/`down`), ngược lại hủy (`ARROWS | CANCEL`).
  - Giữ cờ `just_released` để khung hình thả tay vẫn được tính là hoạt động.
- `NavigateSubEngine`:
  - Dùng `BunchClutch` với `allow_thumb_pinch = false`.
  - Khi `Released`: chỉ phát `SwipeBack` (`left`) hoặc `SwipeForward` (`right`) khi vượt `arrow_threshold`. Kéo dọc hoặc kéo ngắn đều hủy.
  - Phím `Esc`: chỉ kích hoạt khi `clutch` đang `Wait`, chưa `esc_latched`, không ở tư thế chụm 5 ngón, và `detect_pinch_pair` trả về `Index`. Giữ đủ `esc_hold_s` phát một lần `KeyPress(Esc)` và đặt `esc_latched = true`. Chỉ mở chốt khi `index_ratio >= pinch_open_ratio` hoặc mất tay khi `clutch` đang `Wait`.

### 4. `ModesGestureEngine` (`src/modes.rs`)

Lớp ngoài quản lý ngủ/thức, chọn chế độ và thoát chế độ.

- Trạng thái khởi đầu: `awake = false` (`GesturePhase::Sleeping`, `AppMode::Disabled`, thanh trạng thái `SLEEP | Thumbs up 1s`).
- Nhánh `SLEEP`:
  - Bỏ qua mọi dáng tay trừ `is_thumbs_up` có `hand_size >= pinch_min_hand_size`.
  - Kiểm tra ổn định `hand_anchor_point` trong `palm_stability_threshold`. Giữ đủ `wake_hold_s` để chuyển sang `AWAKE | SELECT` và ghi `last_activity_ts`.
- Nhánh `AWAKE` chưa khóa chế độ:
  - Kiểm tra nắm tay (`is_fist_pose`): nếu `sleep_fist_latched = true` thì bỏ qua cho đến khi mở tay hoặc mất tay. Ngược lại, giữ đủ `sleep_fist_hold_s` để về `SLEEP`.
  - Đếm ngón tay mở (`count_extended_fingers`, chỉ tính ngón 8, 12, 16, 20): `1 -> SCROLL`, `2 -> ARROWS`, `3 -> NAVIGATE`. Số `0` và `4` không chọn gì.
  - Khi giữ đúng số ngón, cập nhật `last_activity_ts` và đếm `mode_select_hold_s`. Đổi số ngón đặt lại bộ đếm. Đủ thời gian thì khóa chế độ và khởi tạo sub-engine tương ứng.
  - Kiểm tra tự ngủ `should_auto_sleep` (`sleep_after_idle_s > 0` và `idle >= sleep_after_idle_s`).
- Nhánh `AWAKE` đã khóa chế độ:
  - Khi mất tay hoặc tay nhỏ: nếu `mode_timeout_s > 0` và vắng quá ngưỡng thì thoát về `AWAKE | NO HAND` (hoặc ngủ nếu đã hết hạn rảnh). Ngược lại ủy quyền `None` cho sub-engine.
  - Ức chế nắm tay (`suppress_fist`): trong `ARROWS` và `NAVIGATE`, tư thế `is_bunched_pose` không bị coi là nắm tay thoát.
  - Khi có nắm tay hợp lệ: cập nhật `last_activity_ts`, đếm `mode_exit_hold_s`. Giữ đủ thì thoát về `AWAKE | SELECT` và bật `sleep_fist_latched = true`. Trong lúc chưa đủ, báo tiến trình `EXIT <pct>%` và gọi `on_fist_hold` trên sub-engine tương ứng (với `SCROLL` vẫn gọi `scroll_engine.update`).
  - Các khung hình khác: ủy quyền cho sub-engine. Nếu khung hình là hoạt động (`is_active_frame`: có lệnh phát ra, `SCROLL` đang `Pinched`/`Scrolling`, hoặc `ARROWS`/`NAVIGATE` đang `is_busy`), cập nhật `last_activity_ts`. Ngược lại kiểm tra tự ngủ.

## Danh sách kiểm thử

Toàn bộ kiểm thử dùng 21 điểm mốc tổng hợp từ `src/test_helpers.rs` (port từ `tests/conftest.py`).
Mọi bài kiểm thử chạy qua một lệnh kiểm tra duy nhất:

```powershell
cargo test --release && cargo clippy -- -D warnings
```

### Port từ `tests/test_modes_state_machine.py` (24 bài)

1. `test_finger_counting_ignores_thumb`
2. `test_starts_asleep_and_ignores_all_gestures`
3. `test_thumbs_up_hold_wakes_and_shorter_hold_does_not`
4. `test_thumbs_up_is_not_treated_as_fist`
5. `test_auto_sleep_after_idle_drops_locked_mode`
6. `test_auto_sleep_paused_while_clutch_armed_or_pinch_active`
7. `test_fist_hold_1s_when_unlocked_sleeps_and_shorter_does_not`
8. `test_fist_hold_0_3s_in_locked_mode_exits_to_selection_only`
9. `test_mode_selection_requires_1_0s_hold`
10. `test_each_finger_count_selects_expected_mode` (1 -> `SCROLL`, 2 -> `ARROWS`, 3 -> `NAVIGATE`)
11. `test_zero_and_four_fingers_select_nothing`
12. `test_locked_mode_ignores_hand_shape_changes_including_one_finger_middle_on_thumb`
13. `test_default_only_fist_exits_mode_never_hand_absence`
14. `test_hand_absence_short_keeps_mode_and_long_exits`
15. `test_arrows_bunch_hold_drag_each_direction_and_release_once` (đủ 8 trường hợp trục chính và đường chéo)
16. `test_arrows_thumb_pinch_hold_drag_release` (cả hai cặp `index` và `middle`)
17. `test_arrows_short_drag_cancels_mirror_and_other_poses_ignored` (kéo ngắn, `flip_horizontal = false`, EMA `0.35`, dáng khác)
18. `test_navigate_bunch_drag_left_right_release_and_vertical_cancel` (trái, phải, dọc, ngắn, `flip_horizontal = false`, vuốt ngang cổ điển không kích hoạt)
19. `test_navigate_esc_once_per_pinch_and_bunch_does_not_trigger_esc`
20. `test_navigate_esc_pinch_turning_into_bunch_within_hold_never_fires_esc`
21. `test_scroll_mode_delegates_to_pinch_engine`
22. `test_sleep_fps_selected_when_asleep_and_normal_fps_when_awake` (bao gồm `FrameRateLimiter::set_fps` và lỗi khi `fps = 0`)
23. `test_bunch_geometry_helpers`
24. `test_win_input_press_key_sends_atomic_down_and_up` (cả 5 phím `left`, `right`, `up`, `down`, `esc` qua mock sink)

### Port từ `tests/test_pinch_state_machine.py` (13 bài)

1. `test_geometry_pair_ratios_and_speed`
2. `test_index_pinch_then_spread_scrolls_down`
3. `test_middle_pinch_then_spread_scrolls_up`
4. `test_bunched_fingers_ambiguous_waits_without_direction` (3 cặp tỷ lệ `(0.20, 0.25)`, `(0.20, 0.42)`, `(0.42, 0.20)`)
5. `test_spread_increases_speed_with_ema_and_cap`
6. `test_close_locked_pair_sets_speed_zero_and_keeps_lock` (hướng `+1` và `-1`)
7. `test_switch_pair_from_pinched_and_scrolling`
8. `test_fist_cancels_from_every_state` (5 trường hợp: `AMBIGUOUS`, `PINCHED -1/+1`, `SCROLLING -1/+1`)
9. `test_pinch_poses_not_misclassified_as_fist` (bỏ khẳng định `classify_pose`, kiểm tra trực tiếp 4 ngón gập và `is_fist_pose == false`)
10. `test_hand_lost_grace_period_keeps_then_resets`
11. `test_step_timeout_applies_only_to_pinched`
12. `test_scroll_delta_sign_and_unit_matches_win_input` (giữ kiểm tra dấu `PinchGestureEngine` và `WindowsSendInputController::scroll` với `WHEEL_DELTA = 120` và số bù hai `0xFFFFFF88`; bỏ phần so sánh `GestureEngine` của `classic`)
13. `test_tiny_hand_and_classic_gestures_ignored`

### Port từ `tests/test_config.py` (11 bài)

1. `test_load_missing_file_uses_defaults`
2. `test_load_partial_json_merges_defaults`
3. `test_validate_rejects_invalid_values` (đủ 14 trường hợp biên cơ bản)
4. `test_malformed_json_raises_clear_error` (thông báo lỗi chứa tên tệp)
5. `test_default_gesture_mode_is_modes`
6. `test_validate_rejects_invalid_gesture_mode_and_pinch_thresholds` (đủ 11 trường hợp)
7. `test_load_config_ignores_legacy_horizontal_and_tilt_keys`
8. `test_create_gesture_engine_selects_by_mode` (điều chỉnh: kiểm tra `"modes"` tạo `ModesGestureEngine`, còn `"pinch"` và `"classic"` trả lỗi rõ không được hỗ trợ)
9. `test_validate_rejects_invalid_modes_thresholds` (đủ 20 trường hợp)
10. `test_load_old_config_json_without_modes_keys`
11. `test_load_config_ignores_removed_arrow_repeat_keys`

### Kiểm thử bổ sung cho hạ tầng (9 bài)

- 5 bài từ `tests/test_camera.py` (dùng `FakeCapture`): thứ tự khung tăng dần, không trả trùng khung, bỏ qua khung cũ khi xử lý chậm, trả `None` khi camera kết thúc, gọi `release` khi đóng.
- 2 bài từ `tests/test_app_paths.py`: ưu tiên thư mục chứa exe khi có `config.json`/`models/`, rơi về thư mục làm việc hiện tại khi chạy phát triển.
- 2 bài bổ sung cho `win_input.rs`: tích lũy phần lẻ cuộn chuột (ví dụ hai lần `+0.6` phát đúng một lần `120` và giữ dư `0.2`) và chuỗi 4 sự kiện nguyên tử `Alt+Left`/`Alt+Right` của `navigate`.

## Danh sách phụ thuộc và lý do

Giữ số lượng crate ở mức tối thiểu.
Không dùng `clap`, `tokio`, `eframe`, hay crate dựng font TrueType.

| Crate | Trạng thái | Lý do sử dụng |
|---|---|---|
| `ort` (`2.0.0-rc.15`, giữ cấu hình spike) | Có sẵn từ spike | Chạy suy luận ONNX cho `hand_detector.onnx` và `hand_landmarks.onnx`, liên kết tĩnh ONNX Runtime vào tệp exe. |
| `nokhwa` (`0.10`, `input-msmf`) | Có sẵn từ spike | Đọc webcam Windows qua Media Foundation (MSMF) và giải mã sang khung RGB. |
| `minifb` (`0.29`) | Có sẵn từ spike | Mở cửa sổ xem trước nhỏ gọn, luôn trên cùng (`topmost: true`), nhận phím `q`/`Esc` và sự kiện đóng cửa sổ. |
| `serde` (`1`, feature `derive`) | Thêm mới | Giải tuần tự `AppConfig` với `#[serde(default)]` và tự động bỏ qua các khóa cũ/lạ. |
| `serde_json` (`1`) | Thêm mới | Đọc và phân tích `config.json`, báo lỗi cú pháp rõ ràng. |
| `windows-sys` (`0.59`, feature `Win32_UI_Input_KeyboardAndMouse`) | Thêm mới | Gọi trực tiếp Win32 `SendInput` với đúng bố cục struct `INPUT`/`MOUSEINPUT`/`KEYBDINPUT` trên x64, không kéo thêm DLL. |

Ghi chú tối giản phụ thuộc:

- Font thanh trạng thái: dùng bảng bitmap `5x7` ASCII (`0x20..=0x7E`, khoảng 475 byte) đặt trực tiếp trong `src/font.rs`. Không cần crate font ngoài. Với bước ngang 6 pixel, dòng dài nhất (`DIR: DOWN (IDX) | SPD: 0.0 (LOCKED)`, 35 ký tự) chỉ tốn 210 pixel trên cửa sổ rộng 320 pixel.
- Bỏ crate `image` khỏi phụ thuộc mặc định vì ứng dụng chính đọc trực tiếp từ `nokhwa`. Nếu muốn giữ cờ `--image` để chạy `rust/compare.py`, đưa `image` vào optional feature `image-cli` mặc định tắt.
- Phân tích tham số CLI (`--config`, `--models-dir`, `--verbose`) viết thủ công khoảng 35 dòng như spike, không cần `clap`.
- Dùng `std::env::temp_dir()` với tên tệp tạm duy nhất (theo PID và bộ đếm nguyên tử) cho unit test `config.rs`, không cần `tempfile`.

## Đóng gói phát hành

Tạo script `rust/build-release.ps1` (mô phỏng theo `packaging/build.ps1`).
Chạy từ thư mục gốc của kho mã nguồn:

```powershell
powershell -ExecutionPolicy Bypass -File rust\build-release.ps1
```

Các bước trong `rust/build-release.ps1`:

1. Chạy kiểm tra bắt buộc trong `rust/`: `cargo test --release` và `cargo clippy -- -D warnings`.
2. Biên dịch bản phát hành: `cargo build --release` trong `rust/`.
3. Tạo thư mục sạch `build/rust-dist/gesture-scroll/` và thư mục con `models/`.
4. Sao chép các tệp vào thư mục phát hành:
   - `rust/target/release/gesture-scroll.exe` -> `gesture-scroll.exe`
   - `rust/target/release/onnxruntime*.dll` (chỉ sao chép nếu tồn tại, vì `ort` `2.0.0-rc.15` hiện liên kết tĩnh)
   - `rust/models/hand_detector.onnx` -> `models/hand_detector.onnx`
   - `rust/models/hand_landmarks.onnx` -> `models/hand_landmarks.onnx`
   - `config.json` (từ thư mục gốc kho mã nguồn) -> `config.json`
   - `packaging/README-windows.txt` -> `README.txt`
5. Không đóng gói `DirectML.dll` (17.7 MiB) vì pipeline chỉ chạy CPU EP, trừ khi cấu hình biên dịch sau này bật DirectML. Trước khi đóng gói, script kiểm tra exe chạy được khi không có `DirectML.dll` cạnh bên.
6. Nén thư mục thành `build/gesture-scroll-rust-windows-x64.zip` bằng `Compress-Archive` và in kích thước tệp kết quả.

Cơ chế tìm đường dẫn lúc chạy (`app_base_dir`):

- Lấy thư mục chứa tệp exe qua `std::env::current_exe()?.parent()`.
- Nếu thư mục này có `models/` hoặc `config.json`, chọn làm thư mục gốc (đảm bảo lối tắt chạy từ thư mục khác vẫn tìm thấy tệp cạnh exe).
- Nếu không (trường hợp chạy `cargo run` trong `rust/`), rơi về `std::env::current_dir()`.
- Tệp `config.json` mặc định là `<base>/config.json`. Nếu thiếu tệp cấu hình, dùng `AppConfig::default()`.
- Thư mục mô hình mặc định là `<base>/models`, chứa `hand_detector.onnx` và `hand_landmarks.onnx`.

## Rủi ro và cách giảm thiểu

| Rủi ro | Mức độ | Cách giảm thiểu |
|---|---|---|
| Lệch màu BGR (OpenCV) sang `0x00RRGGBB` (`minifb`) làm sai màu nhãn trạng thái và đường dẫn hướng | Cao | Lập bảng quy đổi RGB tường minh khi port `preview.py` (ví dụ nhãn `SLEEPING` OpenCV `(255, 180, 60)` là `0x003CB4FF`). |
| Độ phân giải `nokhwa` MSMF chọn mặc định quá lớn (1080p) gây chậm khi lật gương và giải mã RGB | Trung bình | Chọn định dạng ưu tiên gần `640x480` ở `30 fps` trước khi rơi về `AbsoluteHighestFrameRate`. Giữ bộ đệm tái sử dụng, tránh cấp phát mỗi khung hình. |
| Khác biệt nhỏ giữa giá trị mặc định trong `config.py` (`1.0s`) và `config.json` của repo (`0.5s`) | Trung bình | Giữ `AppConfig::default()` khớp tuyệt đối với `config.py` để toàn bộ test khớp 1-1. Bản phát hành vẫn đóng gói `config.json` của repo (`0.5s`). |
| `ort` bản `2.0.0-rc.15` là release candidate, API hoặc hành vi copy DLL có thể đổi nếu nâng cấp | Trung bình | Ghim chính xác phiên bản trong `Cargo.toml` và giữ nguyên `Cargo.lock`. Script đóng gói tự kiểm tra điều kiện sao chép `onnxruntime*.dll`. |
| Phím tắt `q`/`Esc` của `minifb` chỉ nhận khi cửa sổ xem trước đang lấy tiêu điểm, khác nhỏ với OpenCV | Thấp | Kiểm tra cả `Key::Q`, `Key::Escape` và `!window.is_open()` trong mỗi vòng lặp `render`. Đảm bảo đóng cửa sổ bằng nút X thoát sạch luồng camera. |
| Sai số dấu phẩy động ở các mốc giữ (`0.3s`, `0.5s`, `1.0s`, `10.0s`) khi tính hiệu hai số `f64` | Thấp | Giữ hằng số `TIME_EPS = 1e-9` ở mọi phép so sánh ngưỡng giữ và tự ngủ, đồng bộ hoàn toàn với `modes.py`. |
| Cấp phát bộ nhớ lặp lại khi tạo `Tensor` trong `tracker.rs` (`det_buf.clone()`) | Thấp | Giữ nguyên từ spike ở bước đầu để ổn định hành vi. Tối ưu sang mượn slice (`TensorRef`) ở bước tinh chỉnh sau khi mọi kiểm thử đã xanh. |
| Khóa `config.json` có kiểu số nguyên/thực lẫn nhau (ví dụ `10` thay vì `10.0` cho trường `f64`) | Thấp | `serde_json` tự chuyển số nguyên JSON sang `f64`. Thêm kiểm tra rõ trong `test_config` để xác nhận. |

## Thứ tự thực hiện

Thực hiện theo 8 bước tuần tự. Sau mỗi bước, chạy `cargo test --release` và `cargo clippy -- -D warnings`.

1. **Chuẩn hóa cấu trúc crate và kiểu dữ liệu nền tảng**
   - Đổi tên gói trong `rust/Cargo.toml` sang `gesture-scroll`.
   - Thêm phụ thuộc `serde`, `serde_json`, `windows-sys`. Tách `image` sang feature tùy chọn (hoặc gỡ bỏ).
   - Tạo `src/lib.rs`, `src/types.rs`, `src/config.rs`, `src/pacing.rs`.
   - Port toàn bộ 11 bài kiểm thử của `tests/test_config.py`, 2 bài `test_app_paths.py` và bài `FrameRateLimiter` / `target_fps_for_action`.

2. **Port hình học bàn tay và bộ tạo dữ liệu kiểm thử**
   - Tạo `src/geometry.rs` chứa toàn bộ hàm hình học thuần từ `gesture.py`, `pinch.py` và `modes.py`.
   - Tạo `src/test_helpers.rs` dưới `#[cfg(test)]` port đầy đủ các hàm `make_*` từ `tests/conftest.py`.
   - Kiểm tra độ khớp tọa độ của `make_bunch`, `make_pinch_hand`, `make_thumbs_up`, `make_one_finger_middle_on_thumb`.

3. **Port máy trạng thái `PinchGestureEngine`**
   - Tạo `src/pinch.rs`.
   - Port toàn bộ 13 bài kiểm thử từ `tests/test_pinch_state_machine.py` (trừ nhánh kiểm tra `win_input` sẽ nối ở bước 5).

4. **Port máy trạng thái `ModesGestureEngine`**
   - Tạo `src/modes.rs` gồm `BunchClutch`, `ArrowsSubEngine`, `NavigateSubEngine`, `ModesGestureEngine`.
   - Port 23 bài kiểm thử thuần logic từ `tests/test_modes_state_machine.py`.

5. **Port `Win32 SendInput`**
   - Tạo `src/win_input.rs` với trait `InputController`, hàm `SendInput` trừu tượng hóa để mock, và `WindowsSendInputController`.
   - Hoàn thiện bài kiểm thử `press_key` (từ `test_modes_state_machine.py`), bài kiểm thử dấu và `WHEEL_DELTA` của `scroll` (từ `test_pinch_state_machine.py`), bài tích lũy phần lẻ và bài `navigate` (`Alt+Left/Right`).

6. **Tách module theo dõi tay và luồng nền camera**
   - Tách `HandPipeline` từ `main.rs` cũ thành `src/tracker.rs`, giữ nguyên `src/palm.rs` và `src/landmark.rs`.
   - Tạo `src/camera.rs` với `FrameSource`, `CameraStream` (luồng nền giữ khung mới nhất) và `NokhwaCapture`.
   - Port 5 bài kiểm thử từ `tests/test_camera.py`.

7. **Nâng cấp cửa sổ xem trước và ghép vòng lặp chính**
   - Tạo `src/font.rs` với font bitmap 5x7 ASCII nhúng sẵn.
   - Nâng cấp `src/preview.rs` để vẽ đủ khung xương, đường dẫn hướng `SCROLL`/`ARROWS`/`NAVIGATE`, thanh tiến trình giữ, thanh thông tin dưới và thanh trạng thái trên kèm FPS.
   - Tạo `src/app.rs` và viết lại `src/main.rs` gọi `app::run()`.
   - Kiểm thử thủ công trực tiếp với webcam: đánh thức bằng ngón cái, chọn từng chế độ `1/2/3`, cuộn, bấm mũi tên, Back/Forward, `Esc`, nắm tay thoát và tự ngủ sau 10 giây.

8. **Đóng gói phát hành và nghiệm thu**
   - Viết `rust/build-release.ps1` xuất thư mục và file `build/gesture-scroll-rust-windows-x64.zip`.
   - Chạy kiểm tra tổng hợp `cargo test --release && cargo clippy -- -D warnings`.
   - Giải nén file zip vào một thư mục riêng không có mã nguồn và chạy thử `gesture-scroll.exe` từ một thư mục làm việc khác để xác nhận đường dẫn tương đối cạnh exe hoạt động đúng.
