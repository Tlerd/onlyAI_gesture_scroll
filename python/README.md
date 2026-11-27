# gesture-scroll (bản Python cũ)

Bản Python đầu tiên của gesture-scroll. Bản chính hiện nay là bản Rust trong [`../rust/`](../rust/README.md).

Bản Python khác bản Rust ở các điểm sau:

- Có thêm bộ cử chỉ `"pinch"` và `"classic"` (khóa `gesture_mode` trong `config.json`).
- Chế độ `NAVIGATE` dùng cách cũ: chụm 5 ngón rồi kéo để Back/Forward, chụm cái và trỏ giữ 0.3 giây (`esc_hold_s`) để bấm `Esc`.
- Không có bộ lọc chống rung và không bỏ qua khung đọc nhầm nắm tay.

## Chạy và kiểm thử

Cần [`uv`](https://docs.astral.sh/uv/). `uv` tự tải Python 3.12.
Chạy các lệnh ở thư mục gốc của repo, để ứng dụng tìm thấy `config.json` và `models/`.

Cài các gói:

```powershell
uv sync --project python --extra dev
```

Chạy ứng dụng. Lần đầu, ứng dụng tải mô hình `hand_landmarker.task` (khoảng 7.8 MB) vào `models/`:

```powershell
uv run --project python python -m gesture_scroll
```

Chạy kiểm thử (không cần webcam):

```powershell
uv run --project python pytest -q python/tests
```

Đóng gói exe và file zip (kết quả nằm trong `build/`):

```powershell
powershell -ExecutionPolicy Bypass -File python\packaging\build.ps1
```

## Cấu trúc

| Tệp trong `src/gesture_scroll/` | Vai trò |
|---|---|
| `app.py` | Vòng lặp chính: đọc camera, nhận diện tay, gửi lệnh |
| `camera.py` | Đọc webcam trên một luồng riêng |
| `tracker.py` | Gọi MediaPipe Hand Landmarker |
| `modes.py` | Bộ cử chỉ `modes` |
| `pinch.py` | Bộ cử chỉ cuộn bằng chụm ngón |
| `gesture.py` | Bộ cử chỉ `classic` |
| `win_input.py` | Gửi lệnh cuộn và phím bằng Win32 `SendInput` |
| `preview.py` | Cửa sổ xem trước và thanh trạng thái |
| `config.py` | Đọc và kiểm tra `config.json` |
