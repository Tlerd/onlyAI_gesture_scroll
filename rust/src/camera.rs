use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use nokhwa::Camera;
use nokhwa::pixel_format::RgbFormat;
use nokhwa::utils::{
    CameraFormat, CameraIndex, FrameFormat, RequestedFormat, RequestedFormatType, Resolution,
};

#[derive(Clone, Debug)]
pub struct RgbFrame {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

/// Abstract synchronous capture source consumed by `CameraStream`.
pub trait FrameSource {
    type Frame: Send + 'static;
    fn read(&mut self) -> Option<Self::Frame>;
    fn release(&mut self);
}

/// Production `nokhwa` camera capture source.
pub struct NokhwaCapture {
    camera: Camera,
}

impl NokhwaCapture {
    pub fn open(camera_index: u32, target_fps: u32) -> Result<Self, String> {
        let preferred = RequestedFormat::new::<RgbFormat>(RequestedFormatType::Closest(
            CameraFormat::new(Resolution::new(640, 480), FrameFormat::MJPEG, target_fps),
        ));
        let mut camera = Camera::new(CameraIndex::Index(camera_index), preferred)
            .or_else(|_| {
                let fallback = RequestedFormat::new::<RgbFormat>(
                    RequestedFormatType::AbsoluteHighestFrameRate,
                );
                Camera::new(CameraIndex::Index(camera_index), fallback)
            })
            .map_err(|e| format!("Could not open webcam at camera_index={camera_index}: {e}"))?;

        camera
            .open_stream()
            .map_err(|e| format!("Could not start camera stream: {e}"))?;
        Ok(Self { camera })
    }
}

impl FrameSource for NokhwaCapture {
    type Frame = RgbFrame;

    fn read(&mut self) -> Option<Self::Frame> {
        let buf = self.camera.frame().ok()?;
        let res = buf.resolution();
        let decoded = buf.decode_image::<RgbFormat>().ok()?;
        Some(RgbFrame {
            width: res.width(),
            height: res.height(),
            data: decoded.into_raw(),
        })
    }

    fn release(&mut self) {
        let _ = self.camera.stop_stream();
    }
}

/// Horizontally mirror an RGB24 buffer into `dst`.
pub fn mirror_rgb_horizontal(src: &[u8], width: usize, height: usize, dst: &mut Vec<u8>) {
    dst.resize(src.len(), 0);
    let row_bytes = width * 3;
    for y in 0..height {
        let row_in = &src[y * row_bytes..(y + 1) * row_bytes];
        let row_out = &mut dst[y * row_bytes..(y + 1) * row_bytes];
        for x in 0..width {
            let sx = (width - 1 - x) * 3;
            let dx = x * 3;
            row_out[dx] = row_in[sx];
            row_out[dx + 1] = row_in[sx + 1];
            row_out[dx + 2] = row_in[sx + 2];
        }
    }
}

struct StreamState<F> {
    frame: Option<F>,
    seq: u64,
    read_seq: u64,
    ended: bool,
}

/// Read webcam frames on a background thread and keep only the latest one.
pub struct CameraStream<F: Send + 'static> {
    shared: Arc<(Mutex<StreamState<F>>, Condvar)>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl<F: Send + 'static> CameraStream<F> {
    pub fn start<S: FrameSource<Frame = F> + Send + 'static>(capture: S) -> Self {
        Self::start_with(move || Ok(capture)).expect("infallible capture opener")
    }

    pub fn start_with<S, FOpen>(opener: FOpen) -> Result<Self, String>
    where
        S: FrameSource<Frame = F>,
        FOpen: FnOnce() -> Result<S, String> + Send + 'static,
    {
        let shared = Arc::new((
            Mutex::new(StreamState {
                frame: None,
                seq: 0,
                read_seq: 0,
                ended: false,
            }),
            Condvar::new(),
        ));
        let stop = Arc::new(AtomicBool::new(false));
        let (init_tx, init_rx) = mpsc::sync_channel::<Result<(), String>>(1);

        let thread_shared = Arc::clone(&shared);
        let thread_stop = Arc::clone(&stop);
        let handle = thread::Builder::new()
            .name("camera-reader".to_string())
            .spawn(move || {
                let mut capture = match opener() {
                    Ok(cap) => {
                        let _ = init_tx.send(Ok(()));
                        cap
                    }
                    Err(err) => {
                        let _ = init_tx.send(Err(err));
                        return;
                    }
                };

                let (lock, cond) = &*thread_shared;
                while !thread_stop.load(Ordering::Acquire) {
                    let Some(frame) = capture.read() else {
                        break;
                    };
                    if let Ok(mut state) = lock.lock() {
                        state.frame = Some(frame);
                        state.seq += 1;
                        cond.notify_all();
                    }
                }
                if let Ok(mut state) = lock.lock() {
                    state.ended = true;
                    cond.notify_all();
                }
                capture.release();
            })
            .map_err(|e| format!("Failed to spawn camera-reader thread: {e}"))?;

        match init_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                shared,
                stop,
                thread: Some(handle),
            }),
            Ok(Err(err)) => {
                let _ = handle.join();
                Err(err)
            }
            Err(_) => {
                let _ = handle.join();
                Err("Camera reader thread terminated during initialization".to_string())
            }
        }
    }

    /// Wait for a frame newer than the last one returned.
    /// Returns `None` when the camera stops or no frame arrives in time.
    pub fn read(&self, timeout: Duration) -> Option<F> {
        let (lock, cond) = &*self.shared;
        let guard = lock.lock().ok()?;
        let (mut state, _) = cond
            .wait_timeout_while(guard, timeout, |s| s.seq <= s.read_seq && !s.ended)
            .ok()?;
        if state.seq <= state.read_seq {
            return None;
        }
        state.read_seq = state.seq;
        state.frame.take()
    }

    /// Stop the reader thread and release the camera.
    pub fn close(&mut self) {
        self.stop.store(true, Ordering::Release);
        let (_, cond) = &*self.shared;
        cond.notify_all();
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

impl<F: Send + 'static> Drop for CameraStream<F> {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    struct FakeCapture {
        left: usize,
        next: u64,
        delay: Duration,
        released: Arc<(Mutex<bool>, Condvar)>,
    }

    impl FakeCapture {
        fn new(frames: usize, delay: Duration) -> (Self, Arc<(Mutex<bool>, Condvar)>) {
            let released = Arc::new((Mutex::new(false), Condvar::new()));
            (
                Self {
                    left: frames,
                    next: 0,
                    delay,
                    released: Arc::clone(&released),
                },
                released,
            )
        }
    }

    impl FrameSource for FakeCapture {
        type Frame = u64;

        fn read(&mut self) -> Option<u64> {
            if !self.delay.is_zero() {
                thread::sleep(self.delay);
            }
            if self.left == 0 {
                return None;
            }
            self.left -= 1;
            self.next += 1;
            Some(self.next)
        }

        fn release(&mut self) {
            let (lock, cond) = &*self.released;
            if let Ok(mut done) = lock.lock() {
                *done = true;
                cond.notify_all();
            }
        }
    }

    #[test]
    fn test_read_returns_frames_in_increasing_order() {
        let (cap, _) = FakeCapture::new(50, Duration::from_millis(2));
        let mut stream = CameraStream::start(cap);
        let first = stream.read(Duration::from_secs(1));
        let second = stream.read(Duration::from_secs(1));
        stream.close();
        assert!(first.is_some() && second.is_some());
        assert!(second.unwrap() > first.unwrap());
    }

    #[test]
    fn test_read_never_returns_same_frame_twice() {
        let (cap, _) = FakeCapture::new(3, Duration::from_millis(10));
        let mut stream = CameraStream::start(cap);
        let mut seen = Vec::new();
        while let Some(frame) = stream.read(Duration::from_millis(500)) {
            seen.push(frame);
        }
        stream.close();
        let unique: HashSet<u64> = seen.iter().copied().collect();
        assert_eq!(seen.len(), unique.len());
    }

    #[test]
    fn test_read_skips_stale_frames_when_consumer_is_slow() {
        let (cap, _) = FakeCapture::new(1000, Duration::from_millis(1));
        let mut stream = CameraStream::start(cap);
        let _ = stream.read(Duration::from_secs(1));
        thread::sleep(Duration::from_millis(100));
        let latest = stream.read(Duration::from_secs(1));
        stream.close();
        assert!(latest.is_some_and(|n| n > 10));
    }

    #[test]
    fn test_read_returns_none_after_camera_ends() {
        let (cap, _) = FakeCapture::new(0, Duration::ZERO);
        let mut stream = CameraStream::start(cap);
        assert_eq!(stream.read(Duration::from_secs(1)), None);
        stream.close();
    }

    #[test]
    fn test_close_releases_capture() {
        let (cap, released) = FakeCapture::new(1000, Duration::from_millis(1));
        let mut stream = CameraStream::start(cap);
        stream.close();
        let (lock, cond) = &*released;
        let guard = lock.lock().unwrap();
        let (done, _) = cond
            .wait_timeout_while(guard, Duration::from_secs(1), |d| !*d)
            .unwrap();
        assert!(*done);
    }
}
