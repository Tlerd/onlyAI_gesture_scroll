//! One Euro filter for the 21 hand landmarks, like MediaPipe's `LandmarksSmoothingCalculator`.
//!
//! Slow motion gets a low cutoff (strong smoothing, no jitter). Fast motion raises the cutoff
//! (little lag). Velocity is measured in hand-size units, so the same settings work for a hand
//! near the camera and a hand far away.

use std::f64::consts::PI;

use crate::types::Landmark;

const DERIVATE_CUTOFF_HZ: f64 = 1.0;
/// A gap longer than this restarts the filter, so a hand that comes back is not dragged.
const MAX_GAP_S: f64 = 0.5;

fn smoothing_factor(cutoff_hz: f64, dt: f64) -> f64 {
    let tau = 1.0 / (2.0 * PI * cutoff_hz);
    1.0 / (1.0 + tau / dt)
}

pub struct LandmarkSmoother {
    min_cutoff: f64,
    beta: f64,
    prev: Option<[Landmark; 21]>,
    prev_velocity: [[f64; 3]; 21],
    prev_ts: f64,
}

impl LandmarkSmoother {
    pub fn new(min_cutoff: f64, beta: f64) -> Self {
        Self {
            min_cutoff,
            beta,
            prev: None,
            prev_velocity: [[0.0; 3]; 21],
            prev_ts: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.prev = None;
    }

    /// Filter one frame. Pass `None` when no hand is found; that restarts the filter.
    pub fn apply(
        &mut self,
        raw: Option<&[Landmark; 21]>,
        timestamp_s: f64,
    ) -> Option<[Landmark; 21]> {
        let Some(raw) = raw else {
            self.reset();
            return None;
        };
        let dt = timestamp_s - self.prev_ts;
        let prev = match self.prev {
            Some(p) if dt > 0.0 && dt <= MAX_GAP_S => p,
            _ => {
                self.prev = Some(*raw);
                self.prev_velocity = [[0.0; 3]; 21];
                self.prev_ts = timestamp_s;
                return Some(*raw);
            }
        };

        let scale = bbox_scale(raw).max(1e-6);
        let alpha_d = smoothing_factor(DERIVATE_CUTOFF_HZ, dt);
        let mut out = *raw;
        for i in 0..21 {
            let r = [raw[i].x, raw[i].y, raw[i].z];
            let p = [prev[i].x, prev[i].y, prev[i].z];
            let mut s = [0.0; 3];
            for k in 0..3 {
                let velocity = (r[k] - p[k]) / dt / scale;
                let v = self.prev_velocity[i][k] + alpha_d * (velocity - self.prev_velocity[i][k]);
                self.prev_velocity[i][k] = v;
                let cutoff = self.min_cutoff + self.beta * v.abs();
                s[k] = p[k] + smoothing_factor(cutoff, dt) * (r[k] - p[k]);
            }
            out[i] = Landmark::new(s[0], s[1], s[2]);
        }
        self.prev = Some(out);
        self.prev_ts = timestamp_s;
        Some(out)
    }
}

/// Mean of the landmark bounding box width and height.
fn bbox_scale(lms: &[Landmark; 21]) -> f64 {
    let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for p in lms {
        x0 = x0.min(p.x);
        x1 = x1.max(p.x);
        y0 = y0.min(p.y);
        y1 = y1.max(p.y);
    }
    0.5 * ((x1 - x0) + (y1 - y0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hand(offset_x: f64) -> [Landmark; 21] {
        std::array::from_fn(|i| {
            Landmark::new(
                0.4 + offset_x + 0.01 * (i % 5) as f64,
                0.4 + 0.01 * (i / 5) as f64,
                0.0,
            )
        })
    }

    #[test]
    fn first_frame_passes_through() {
        let mut s = LandmarkSmoother::new(0.5, 10.0);
        let out = s.apply(Some(&hand(0.0)), 0.0).unwrap();
        assert!((out[3].x - hand(0.0)[3].x).abs() < 1e-12);
    }

    #[test]
    fn small_jitter_is_damped() {
        let mut s = LandmarkSmoother::new(0.5, 10.0);
        let mut max_dev: f64 = 0.0;
        for f in 0..60 {
            let jitter = if f % 2 == 0 { 0.002 } else { -0.002 };
            let out = s.apply(Some(&hand(jitter)), f as f64 / 30.0).unwrap();
            if f > 10 {
                max_dev = max_dev.max((out[0].x - hand(0.0)[0].x).abs());
            }
        }
        assert!(max_dev < 0.001, "jitter left: {max_dev}");
    }

    #[test]
    fn fast_move_follows_quickly() {
        let mut s = LandmarkSmoother::new(0.5, 10.0);
        s.apply(Some(&hand(0.0)), 0.0);
        let mut out = hand(0.0);
        // Move 0.3 in 5 frames, then hold still.
        for f in 1..=10 {
            let x = 0.06 * f.min(5) as f64;
            out = s.apply(Some(&hand(x)), f as f64 / 30.0).unwrap();
        }
        assert!(
            (out[0].x - hand(0.3)[0].x).abs() < 0.02,
            "lag: {}",
            out[0].x
        );
    }

    #[test]
    fn lost_hand_restarts_filter() {
        let mut s = LandmarkSmoother::new(0.5, 10.0);
        s.apply(Some(&hand(0.0)), 0.0);
        assert!(s.apply(None, 0.033).is_none());
        let out = s.apply(Some(&hand(0.3)), 0.066).unwrap();
        assert!((out[0].x - hand(0.3)[0].x).abs() < 1e-12);
    }
}
