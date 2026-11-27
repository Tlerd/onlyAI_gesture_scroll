use minifb::{Key, Window, WindowOptions};

use crate::font::{GLYPH_ADVANCE, GLYPH_HEIGHT, GLYPH_WIDTH, glyph};
use crate::types::{AppMode, GestureAction, GesturePhase, Landmark, LockedMode};

const HAND_CONNECTIONS: [(usize, usize); 21] = [
    (0, 1),
    (1, 2),
    (2, 3),
    (3, 4),
    (0, 5),
    (5, 6),
    (6, 7),
    (7, 8),
    (5, 9),
    (9, 10),
    (10, 11),
    (11, 12),
    (9, 13),
    (13, 14),
    (14, 15),
    (15, 16),
    (13, 17),
    (17, 18),
    (18, 19),
    (19, 20),
    (0, 17),
];

// Explicit OpenCV BGR -> minifb 0x00RRGGBB color mapping.
const COLOR_SKELETON: u32 = 0x00B4_DC00; // BGR (0, 220, 180)
const COLOR_LANDMARK: u32 = 0x00FF_A500; // BGR (0, 165, 255)
const COLOR_SCROLL_DEADZONE: u32 = 0x00FF_7878; // BGR (120, 120, 255)
const COLOR_ANCHOR: u32 = 0x0000_FF00; // BGR (0, 255, 0)
const COLOR_ARROW_BOX: u32 = 0x00FF_B478; // BGR (120, 180, 255)
const COLOR_HOLD_BORDER: u32 = 0x00C8_C8C8; // BGR (200, 200, 200)
const COLOR_HOLD_FILL: u32 = 0x0064_DC00; // BGR (0, 220, 100)
const COLOR_PINCH_SCROLLING: u32 = 0x0078_FF00; // BGR (0, 255, 120)
const COLOR_PINCH_PINCHED: u32 = 0x0000_C8FF; // BGR (255, 200, 0)
const COLOR_BAR_BG: u32 = 0x0014_1414; // BGR (20, 20, 20)
const COLOR_INFO_TEXT: u32 = 0x00FF_FF00; // BGR (0, 255, 255)
const COLOR_BADGE_SLEEPING: u32 = 0x003C_B4FF; // BGR (255, 180, 60)
const COLOR_BADGE_ENABLED: u32 = 0x0000_DC00; // BGR (0, 220, 0)
const COLOR_BADGE_DISABLED: u32 = 0x00FF_5000; // BGR (0, 80, 255)
const COLOR_FPS_TEXT: u32 = 0x00DC_DCDC; // BGR (220, 220, 220)

pub struct Preview {
    window: Window,
    width: usize,
    height: usize,
    deadzone: f64,
    arrow_threshold: f64,
    buf: Vec<u32>,
}

impl Preview {
    pub fn new(
        width: usize,
        height: usize,
        deadzone: f64,
        arrow_threshold: f64,
    ) -> Result<Self, minifb::Error> {
        let mut window = Window::new(
            "Gesture Scroll (q/Esc to quit)",
            width,
            height,
            WindowOptions {
                resize: false,
                topmost: true,
                ..WindowOptions::default()
            },
        )?;
        window.set_target_fps(0);
        Ok(Self {
            window,
            width,
            height,
            deadzone,
            arrow_threshold,
            buf: vec![0u32; width * height],
        })
    }

    pub fn render(
        &mut self,
        rgb: &[u8],
        src_w: usize,
        src_h: usize,
        landmarks: Option<&[Landmark; 21]>,
        action: &GestureAction,
        fps_actual: f64,
    ) -> bool {
        if self.should_quit() {
            return false;
        }

        // Nearest-neighbor resize RGB -> 0x00RRGGBB
        for y in 0..self.height {
            let sy = y * src_h / self.height;
            for x in 0..self.width {
                let sx = x * src_w / self.width;
                let idx = (sy * src_w + sx) * 3;
                let r = rgb[idx] as u32;
                let g = rgb[idx + 1] as u32;
                let b = rgb[idx + 2] as u32;
                self.buf[y * self.width + x] = (r << 16) | (g << 8) | b;
            }
        }

        if action.phase == GesturePhase::Scrolling
            && let Some(anchor_y) = action.anchor_y
        {
            self.draw_scroll_guides(anchor_y);
        } else if matches!(
            action.active_mode,
            Some(LockedMode::Arrows | LockedMode::Navigate)
        ) && let (Some(ax), Some(ay)) = (action.anchor_x, action.anchor_y)
        {
            self.draw_arrow_guides(ax, ay);
        }

        if let Some(lms) = landmarks {
            self.draw_landmarks(lms);
            if action.anchor_y.is_none()
                && matches!(
                    action.phase,
                    GesturePhase::Pinched | GesturePhase::Scrolling
                )
            {
                self.draw_pinch_guides(lms, action);
            }
        }

        if matches!(
            action.phase,
            GesturePhase::HoldingPalm | GesturePhase::Selecting
        ) || action.hold_progress > 0.0
        {
            self.draw_hold_bar(action.hold_progress);
        } else if action.anchor_y.is_none() {
            self.draw_pinch_info_bar(action);
        }

        self.draw_status_bar(action, fps_actual);

        if self
            .window
            .update_with_buffer(&self.buf, self.width, self.height)
            .is_err()
        {
            return false;
        }

        !self.should_quit()
    }

    fn should_quit(&self) -> bool {
        !self.window.is_open()
            || self.window.is_key_down(Key::Escape)
            || self.window.is_key_down(Key::Q)
    }

    fn draw_landmarks(&mut self, landmarks: &[Landmark; 21]) {
        let pts: [(i32, i32); 21] = std::array::from_fn(|i| {
            (
                (landmarks[i].x * self.width as f64) as i32,
                (landmarks[i].y * self.height as f64) as i32,
            )
        });
        for (a, b) in HAND_CONNECTIONS {
            self.draw_line(pts[a].0, pts[a].1, pts[b].0, pts[b].1, COLOR_SKELETON);
        }
        for (px, py) in pts {
            self.draw_circle(px, py, 3, COLOR_LANDMARK);
        }
    }

    fn draw_scroll_guides(&mut self, anchor_y: f64) {
        let w = self.width as i32;
        let h = self.height as i32;
        let ay = (anchor_y * self.height as f64) as i32;
        let dz_px = (self.deadzone * self.height as f64) as i32;
        let top_y = (ay - dz_px).max(0);
        let bot_y = (ay + dz_px).min(h - 1);
        self.draw_line(0, top_y, w - 1, top_y, COLOR_SCROLL_DEADZONE);
        self.draw_line(0, bot_y, w - 1, bot_y, COLOR_SCROLL_DEADZONE);
        self.draw_line(0, ay, w - 1, ay, COLOR_ANCHOR);
        self.draw_line(0, ay + 1, w - 1, ay + 1, COLOR_ANCHOR);
    }

    fn draw_arrow_guides(&mut self, anchor_x: f64, anchor_y: f64) {
        let w = self.width as i32;
        let h = self.height as i32;
        let ax = (anchor_x * self.width as f64) as i32;
        let ay = (anchor_y * self.height as f64) as i32;
        let tx = (self.arrow_threshold * self.width as f64) as i32;
        let ty = (self.arrow_threshold * self.height as f64) as i32;
        let x0 = (ax - tx).max(0);
        let y0 = (ay - ty).max(0);
        let x1 = (ax + tx).min(w - 1);
        let y1 = (ay + ty).min(h - 1);
        self.draw_rect_outline(x0, y0, x1, y1, COLOR_ARROW_BOX);
        self.draw_line((ax - 8).max(0), ay, (ax + 8).min(w - 1), ay, COLOR_ANCHOR);
        self.draw_line(ax, (ay - 8).max(0), ax, (ay + 8).min(h - 1), COLOR_ANCHOR);
    }

    fn draw_hold_bar(&mut self, progress: f64) {
        let w = self.width as i32;
        let h = self.height as i32;
        let bar_w = (self.width as f64 * 0.6) as i32;
        let bar_h = 10;
        let x0 = (w - bar_w) / 2;
        let y0 = h - 22;
        self.draw_rect_outline(x0, y0, x0 + bar_w, y0 + bar_h, COLOR_HOLD_BORDER);
        let fill_w = ((bar_w as f64) * progress).clamp(0.0, bar_w as f64) as i32;
        self.fill_rect(x0, y0, x0 + fill_w, y0 + bar_h, COLOR_HOLD_FILL);
    }

    fn draw_pinch_guides(&mut self, landmarks: &[Landmark; 21], action: &GestureAction) {
        let Some(dir) = action.locked_direction else {
            return;
        };
        let tx0 = (landmarks[4].x * self.width as f64) as i32;
        let ty0 = (landmarks[4].y * self.height as f64) as i32;
        let target_idx = if dir < 0 { 8 } else { 12 };
        let tx1 = (landmarks[target_idx].x * self.width as f64) as i32;
        let ty1 = (landmarks[target_idx].y * self.height as f64) as i32;
        let color = if action.phase == GesturePhase::Scrolling {
            COLOR_PINCH_SCROLLING
        } else {
            COLOR_PINCH_PINCHED
        };
        self.draw_line(tx0, ty0, tx1, ty1, color);
        self.draw_line(tx0, ty0 + 1, tx1, ty1 + 1, color);
    }

    fn draw_pinch_info_bar(&mut self, action: &GestureAction) {
        let Some(dir) = action.locked_direction else {
            return;
        };
        let dir_label = if dir > 0 { "UP" } else { "DOWN" };
        let pair_label = if dir > 0 { "MID" } else { "IDX" };
        let info = if action.phase == GesturePhase::Scrolling && action.scroll_speed == 0.0 {
            format!("DIR: {dir_label} ({pair_label}) | SPD: 0.0 (LOCKED)")
        } else {
            format!(
                "DIR: {dir_label} ({pair_label}) | SPD: {:.1}",
                action.scroll_speed
            )
        };
        let w = self.width as i32;
        let h = self.height as i32;
        self.fill_rect(0, h - 22, w, h, COLOR_BAR_BG);
        self.draw_text(6, h - 15, &info, COLOR_INFO_TEXT);
    }

    fn draw_status_bar(&mut self, action: &GestureAction, fps_actual: f64) {
        let badge_color = if action.phase == GesturePhase::Sleeping {
            COLOR_BADGE_SLEEPING
        } else if action.mode == AppMode::Enabled {
            COLOR_BADGE_ENABLED
        } else {
            COLOR_BADGE_DISABLED
        };

        let status = if action.status_text.is_empty() {
            action.phase.name().to_string()
        } else {
            action.status_text.clone()
        };
        let is_modes_status = action.active_mode.is_some()
            || matches!(
                action.phase,
                GesturePhase::Selecting | GesturePhase::Sleeping
            )
            || status.starts_with("AWAKE");
        let title_text = if is_modes_status {
            status
        } else {
            format!("{} | {status}", action.mode.name())
        };

        self.fill_rect(0, 0, self.width as i32, 26, COLOR_BAR_BG);
        self.draw_text(6, 9, &title_text, badge_color);
        let fps_text = format!("{fps_actual:4.1}fps");
        let fps_x = (self.width as i32 - 48).max(0);
        self.draw_text(fps_x, 9, &fps_text, COLOR_FPS_TEXT);
    }

    fn set_px(&mut self, x: i32, y: i32, color: u32) {
        if x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height {
            self.buf[y as usize * self.width + x as usize] = color;
        }
    }

    fn fill_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: u32) {
        let rx0 = x0.max(0);
        let ry0 = y0.max(0);
        let rx1 = x1.min(self.width as i32);
        let ry1 = y1.min(self.height as i32);
        for y in ry0..ry1 {
            for x in rx0..rx1 {
                self.buf[y as usize * self.width + x as usize] = color;
            }
        }
    }

    fn draw_rect_outline(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: u32) {
        self.draw_line(x0, y0, x1, y0, color);
        self.draw_line(x0, y1, x1, y1, color);
        self.draw_line(x0, y0, x0, y1, color);
        self.draw_line(x1, y0, x1, y1, color);
    }

    fn draw_text(&mut self, x: i32, y: i32, text: &str, color: u32) {
        for (idx, ch) in text.chars().enumerate() {
            let gx = x + (idx * GLYPH_ADVANCE) as i32;
            let cols = glyph(ch);
            for (cx, &bits) in cols.iter().enumerate().take(GLYPH_WIDTH) {
                for ry in 0..GLYPH_HEIGHT {
                    if (bits & (1 << ry)) != 0 {
                        self.set_px(gx + cx as i32, y + ry as i32, color);
                    }
                }
            }
        }
    }

    fn draw_circle(&mut self, cx: i32, cy: i32, r: i32, color: u32) {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy <= r * r {
                    self.set_px(cx + dx, cy + dy, color);
                }
            }
        }
    }

    fn draw_line(&mut self, mut x0: i32, mut y0: i32, x1: i32, y1: i32, color: u32) {
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.set_px(x0, y0, color);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }
}
