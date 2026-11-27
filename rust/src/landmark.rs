use std::f32::consts::FRAC_PI_2;

use crate::palm::{HandRoi, normalize_angle, sample_rgb_bilinear};

pub const LANDMARK_INPUT_SIZE: usize = 224;

/// Crop/warp rotated square ROI from RGB image into 224x224x3 NHWC f32 in [0, 1].
pub fn warp_roi_to_224(
    rgb: &[u8],
    width: u32,
    height: u32,
    roi: &HandRoi,
    out: &mut Vec<f32>,
) {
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

/// Derive the next frame's rotated square ROI from the previous 21 normalized landmarks.
pub fn landmarks_to_roi(landmarks: &[[f32; 3]; 21], img_w: f32, img_h: f32) -> HandRoi {
    let x0 = landmarks[0][0] * img_w;
    let y0 = landmarks[0][1] * img_h;
    let x1 = (0.5 * (landmarks[5][0] + landmarks[17][0]) + landmarks[9][0]) * 0.5 * img_w;
    let y1 = (0.5 * (landmarks[5][1] + landmarks[17][1]) + landmarks[9][1]) * 0.5 * img_h;

    let rotation = normalize_angle(FRAC_PI_2 - (-(y1 - y0)).atan2(x1 - x0));
    let cos_neg = (-rotation).cos();
    let sin_neg = (-rotation).sin();

    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;

    for lm in landmarks {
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
    let size_px = box_w.max(box_h) * 2.0;

    HandRoi {
        cx_px,
        cy_px,
        size_px,
        rotation_rad: rotation,
    }
}
