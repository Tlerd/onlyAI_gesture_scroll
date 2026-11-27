use std::f32::consts::FRAC_PI_2;

use crate::palm::{HandRoi, normalize_angle, sample_rgb_bilinear};

pub const LANDMARK_INPUT_SIZE: usize = 224;

/// Crop/warp rotated square ROI from RGB image into 224x224x3 NHWC f32 in [0, 1].
pub fn warp_roi_to_224(rgb: &[u8], width: u32, height: u32, roi: &HandRoi, out: &mut Vec<f32>) {
    let w = width as usize;
    let h = height as usize;
    out.clear();
    out.resize(LANDMARK_INPUT_SIZE * LANDMARK_INPUT_SIZE * 3, 0.0);

    let cos_r = roi.rotation_rad.cos();
    let sin_r = roi.rotation_rad.sin();
    let step = roi.size_px / LANDMARK_INPUT_SIZE as f32;
    let half = LANDMARK_INPUT_SIZE as f32 * 0.5;

    for y in 0..LANDMARK_INPUT_SIZE {
        let dy = (y as f32 + 0.5 - half) * step;
        for x in 0..LANDMARK_INPUT_SIZE {
            let dx = (x as f32 + 0.5 - half) * step;
            let src_x = roi.cx_px + dx * cos_r - dy * sin_r;
            let src_y = roi.cy_px + dx * sin_r + dy * cos_r;
            let c = sample_rgb_bilinear(rgb, w, h, src_x - 0.5, src_y - 0.5);
            let dst = (y * LANDMARK_INPUT_SIZE + x) * 3;
            out[dst] = c[0];
            out[dst + 1] = c[1];
            out[dst + 2] = c[2];
        }
    }
}

/// Map 21 landmarks from 224x224 crop pixel coordinates back to normalized [0, 1] image coords.
pub fn unproject_landmarks(
    raw_63: &[f32],
    roi: &HandRoi,
    img_w: f32,
    img_h: f32,
) -> [[f32; 3]; 21] {
    let cos_r = roi.rotation_rad.cos();
    let sin_r = roi.rotation_rad.sin();
    let inv_size = 1.0 / LANDMARK_INPUT_SIZE as f32;
    let z_scale = roi.size_px / img_w;

    let mut out = [[0.0f32; 3]; 21];
    for i in 0..21 {
        let u = raw_63[i * 3] * inv_size - 0.5;
        let v = raw_63[i * 3 + 1] * inv_size - 0.5;
        let z_norm = raw_63[i * 3 + 2] * inv_size;

        let dx = u * roi.size_px;
        let dy = v * roi.size_px;
        let img_x = roi.cx_px + dx * cos_r - dy * sin_r;
        let img_y = roi.cy_px + dx * sin_r + dy * cos_r;

        out[i] = [img_x / img_w, img_y / img_h, z_norm * z_scale];
    }
    out
}

/// Landmarks MediaPipe uses for the tracking ROI: wrist, thumb base and the two lower joints of
/// each finger. Fingertips are left out, so a curled or mis-predicted fingertip cannot warp the ROI.
/// Smallest tracking crop side, in pixels.
pub const MIN_ROI_SIZE_PX: f32 = 32.0;

pub const ROI_LANDMARKS: [usize; 12] = [0, 1, 2, 3, 5, 6, 9, 10, 13, 14, 17, 18];

/// Derive the next frame's rotated square ROI from the previous 21 normalized landmarks.
/// Matches MediaPipe `HandLandmarksToRectCalculator` plus `RectTransformationCalculator`
/// (shift_y -0.1, scale 2.0, square long side).
pub fn landmarks_to_roi(landmarks: &[[f32; 3]; 21], img_w: f32, img_h: f32) -> HandRoi {
    let x0 = landmarks[0][0] * img_w;
    let y0 = landmarks[0][1] * img_h;
    let x1 = (0.5 * (landmarks[5][0] + landmarks[13][0]) + landmarks[9][0]) * 0.5 * img_w;
    let y1 = (0.5 * (landmarks[5][1] + landmarks[13][1]) + landmarks[9][1]) * 0.5 * img_h;

    let rotation = normalize_angle(FRAC_PI_2 - (-(y1 - y0)).atan2(x1 - x0));
    let cos_neg = (-rotation).cos();
    let sin_neg = (-rotation).sin();

    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;

    for &i in &ROI_LANDMARKS {
        let lm = landmarks[i];
        let px = lm[0] * img_w;
        let py = lm[1] * img_h;
        let rx = px * cos_neg - py * sin_neg;
        let ry = px * sin_neg + py * cos_neg;
        min_x = min_x.min(rx);
        max_x = max_x.max(rx);
        min_y = min_y.min(ry);
        max_y = max_y.max(ry);
    }

    let box_w = max_x - min_x;
    let box_h = max_y - min_y;
    let cx_rot = 0.5 * (min_x + max_x);
    let cy_rot = 0.5 * (min_y + max_y) - 0.1 * box_h;

    let cos_r = rotation.cos();
    let sin_r = rotation.sin();
    let cx_px = cx_rot * cos_r - cy_rot * sin_r;
    let cy_px = cx_rot * sin_r + cy_rot * cos_r;
    // A collapsed landmark set would give a zero-size crop and wedge tracking.
    let size_px = (box_w.max(box_h) * 2.0).max(MIN_ROI_SIZE_PX);

    HandRoi {
        cx_px,
        cy_px,
        size_px,
        rotation_rad: rotation,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn upright_hand() -> [[f32; 3]; 21] {
        // Wrist at the bottom, fingers pointing up, in normalized image coordinates.
        let mut lm = [[0.5f32, 0.5, 0.0]; 21];
        lm[0] = [0.50, 0.80, 0.0];
        for (finger, x) in [
            (1usize, 0.40f32),
            (5, 0.45),
            (9, 0.50),
            (13, 0.55),
            (17, 0.60),
        ] {
            for j in 0..4 {
                lm[finger + j] = [x, 0.65 - 0.05 * j as f32, 0.0];
            }
        }
        lm
    }

    #[test]
    fn roi_ignores_fingertips() {
        let base = upright_hand();
        let mut stretched = base;
        // A bad fingertip prediction far away must not move or grow the ROI.
        stretched[8] = [0.95, 0.05, 0.0];
        stretched[20] = [0.05, 0.95, 0.0];
        let a = landmarks_to_roi(&base, 640.0, 480.0);
        let b = landmarks_to_roi(&stretched, 640.0, 480.0);
        assert!((a.cx_px - b.cx_px).abs() < 1e-3);
        assert!((a.cy_px - b.cy_px).abs() < 1e-3);
        assert!((a.size_px - b.size_px).abs() < 1e-3);
    }

    #[test]
    fn roi_never_collapses_to_zero_size() {
        let lm = [[0.5f32, 0.5, 0.0]; 21];
        let roi = landmarks_to_roi(&lm, 640.0, 480.0);
        assert!(roi.size_px >= MIN_ROI_SIZE_PX);
        assert!(roi.cx_px.is_finite() && roi.cy_px.is_finite());
    }

    #[test]
    fn roi_upright_hand_has_no_rotation() {
        let roi = landmarks_to_roi(&upright_hand(), 640.0, 480.0);
        assert!(roi.rotation_rad.abs() < 1e-3);
    }
}
