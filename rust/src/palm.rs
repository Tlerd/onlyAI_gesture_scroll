use std::f32::consts::{FRAC_PI_2, PI};

pub const DETECTOR_INPUT_SIZE: usize = 192;
pub const NUM_ANCHORS: usize = 2016;

#[derive(Clone, Copy, Debug)]
pub struct Anchor {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Letterbox {
    pub pad_x: f32,
    pub pad_y: f32,
    pub scale_x: f32,
    pub scale_y: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct PalmDetection {
    #[allow(dead_code)]
    pub score: f32,
    pub cx: f32,
    pub cy: f32,
    pub w: f32,
    pub h: f32,
    pub keypoints: [(f32, f32); 7],
}

#[derive(Clone, Copy, Debug)]
pub struct HandRoi {
    pub cx_px: f32,
    pub cy_px: f32,
    pub size_px: f32,
    pub rotation_rad: f32,
}

pub fn normalize_angle(mut angle: f32) -> f32 {
    while angle > PI {
        angle -= 2.0 * PI;
    }
    while angle < -PI {
        angle += 2.0 * PI;
    }
    angle
}

/// Generate the 2016 MediaPipe SSD anchors for 192x192 with strides [8, 16, 16, 16].
/// Consecutive same-stride layers (16, 16, 16) are grouped as in SsdAnchorsCalculator.
pub fn generate_palm_anchors() -> Vec<Anchor> {
    let strides = [8usize, 16, 16, 16];
    let mut anchors = Vec::with_capacity(NUM_ANCHORS);
    let mut layer_idx = 0;

    while layer_idx < strides.len() {
        let stride = strides[layer_idx];
        let mut same_stride_count = 0;
        while layer_idx + same_stride_count < strides.len()
            && strides[layer_idx + same_stride_count] == stride
        {
            same_stride_count += 1;
        }
        let anchors_per_cell = same_stride_count * 2;
        let grid = DETECTOR_INPUT_SIZE / stride;

        for y in 0..grid {
            let cy = (y as f32 + 0.5) / grid as f32;
            for x in 0..grid {
                let cx = (x as f32 + 0.5) / grid as f32;
                for _ in 0..anchors_per_cell {
                    anchors.push(Anchor { x: cx, y: cy });
                }
            }
        }
        layer_idx += same_stride_count;
    }

    debug_assert_eq!(anchors.len(), NUM_ANCHORS);
    anchors
}

#[inline]
pub fn sample_rgb_bilinear(rgb: &[u8], width: usize, height: usize, px: f32, py: f32) -> [f32; 3] {
    let x0 = (px.floor() as isize).clamp(0, width as isize - 1) as usize;
    let y0 = (py.floor() as isize).clamp(0, height as isize - 1) as usize;
    let x1 = (x0 + 1).min(width - 1);
    let y1 = (y0 + 1).min(height - 1);

    let fx = (px - px.floor()).clamp(0.0, 1.0);
    let fy = (py - py.floor()).clamp(0.0, 1.0);
    let w00 = (1.0 - fx) * (1.0 - fy);
    let w10 = fx * (1.0 - fy);
    let w01 = (1.0 - fx) * fy;
    let w11 = fx * fy;

    let i00 = (y0 * width + x0) * 3;
    let i10 = (y0 * width + x1) * 3;
    let i01 = (y1 * width + x0) * 3;
    let i11 = (y1 * width + x1) * 3;

    const INV_255: f32 = 1.0 / 255.0;
    [
        (rgb[i00] as f32 * w00
            + rgb[i10] as f32 * w10
            + rgb[i01] as f32 * w01
            + rgb[i11] as f32 * w11)
            * INV_255,
        (rgb[i00 + 1] as f32 * w00
            + rgb[i10 + 1] as f32 * w10
            + rgb[i01 + 1] as f32 * w01
            + rgb[i11 + 1] as f32 * w11)
            * INV_255,
        (rgb[i00 + 2] as f32 * w00
            + rgb[i10 + 2] as f32 * w10
            + rgb[i01 + 2] as f32 * w01
            + rgb[i11 + 2] as f32 * w11)
            * INV_255,
    ]
}

/// Letterbox-resize RGB image into 192x192x3 NHWC f32 in [0, 1].
pub fn prepare_detector_input(
    rgb: &[u8],
    width: u32,
    height: u32,
    out: &mut Vec<f32>,
) -> Letterbox {
    let w = width as usize;
    let h = height as usize;
    let max_dim = w.max(h) as f32;
    let scale_x = w as f32 / max_dim;
    let scale_y = h as f32 / max_dim;
    let pad_x = 0.5 * (1.0 - scale_x);
    let pad_y = 0.5 * (1.0 - scale_y);

    out.clear();
    out.resize(DETECTOR_INPUT_SIZE * DETECTOR_INPUT_SIZE * 3, 0.0);

    let inv_size = 1.0 / DETECTOR_INPUT_SIZE as f32;
    for y in 0..DETECTOR_INPUT_SIZE {
        let v = (y as f32 + 0.5) * inv_size;
        let img_yn = (v - pad_y) / scale_y;
        if img_yn < 0.0 || img_yn >= 1.0 {
            continue;
        }
        let py = img_yn * h as f32 - 0.5;
        for x in 0..DETECTOR_INPUT_SIZE {
            let u = (x as f32 + 0.5) * inv_size;
            let img_xn = (u - pad_x) / scale_x;
            if img_xn < 0.0 || img_xn >= 1.0 {
                continue;
            }
            let px = img_xn * w as f32 - 0.5;
            let c = sample_rgb_bilinear(rgb, w, h, px, py);
            let dst = (y * DETECTOR_INPUT_SIZE + x) * 3;
            out[dst] = c[0];
            out[dst + 1] = c[1];
            out[dst + 2] = c[2];
        }
    }

    Letterbox {
        pad_x,
        pad_y,
        scale_x,
        scale_y,
    }
}

#[inline]
fn sigmoid(x: f32) -> f32 {
    let clamped = x.clamp(-100.0, 100.0);
    1.0 / (1.0 + (-clamped).exp())
}

#[derive(Clone, Copy)]
struct RawDet {
    score: f32,
    ymin: f32,
    xmin: f32,
    ymax: f32,
    xmax: f32,
    keypoints: [(f32, f32); 7],
}

fn iou(a: &RawDet, b: &RawDet) -> f32 {
    let inter_xmin = a.xmin.max(b.xmin);
    let inter_ymin = a.ymin.max(b.ymin);
    let inter_xmax = a.xmax.min(b.xmax);
    let inter_ymax = a.ymax.min(b.ymax);
    let inter_w = (inter_xmax - inter_xmin).max(0.0);
    let inter_h = (inter_ymax - inter_ymin).max(0.0);
    let inter_area = inter_w * inter_h;
    if inter_area <= 0.0 {
        return 0.0;
    }
    let area_a = (a.xmax - a.xmin).max(0.0) * (a.ymax - a.ymin).max(0.0);
    let area_b = (b.xmax - b.xmin).max(0.0) * (b.ymax - b.ymin).max(0.0);
    let union = area_a + area_b - inter_area;
    if union > 0.0 {
        inter_area / union
    } else {
        0.0
    }
}

/// Decode palm detector outputs and run weighted NMS; return best palm in normalized image coords.
pub fn decode_and_nms(
    regressors: &[f32],
    scores: &[f32],
    anchors: &[Anchor],
    lb: &Letterbox,
    min_score: f32,
) -> Option<PalmDetection> {
    const SCALE: f32 = DETECTOR_INPUT_SIZE as f32;
    const NMS_IOU_THRESH: f32 = 0.3;

    let mut candidates = Vec::new();
    for i in 0..NUM_ANCHORS {
        let score = sigmoid(scores[i]);
        if score < min_score {
            continue;
        }
        let reg = &regressors[i * 18..(i + 1) * 18];
        let a = anchors[i];
        let cx = reg[0] / SCALE + a.x;
        let cy = reg[1] / SCALE + a.y;
        let w = reg[2] / SCALE;
        let h = reg[3] / SCALE;

        let mut kps = [(0.0f32, 0.0f32); 7];
        for k in 0..7 {
            kps[k] = (
                reg[4 + 2 * k] / SCALE + a.x,
                reg[4 + 2 * k + 1] / SCALE + a.y,
            );
        }

        candidates.push(RawDet {
            score,
            ymin: cy - 0.5 * h,
            xmin: cx - 0.5 * w,
            ymax: cy + 0.5 * h,
            xmax: cx + 0.5 * w,
            keypoints: kps,
        });
    }

    if candidates.is_empty() {
        return None;
    }

    candidates.sort_by(|a, b| b.score.total_cmp(&a.score));

    // Weighted NMS: pick highest scoring cluster
    let mut suppressed = vec![false; candidates.len()];
    let mut best: Option<RawDet> = None;

    for i in 0..candidates.len() {
        if suppressed[i] {
            continue;
        }
        let anchor_det = candidates[i];
        let mut w_sum = 0.0f32;
        let mut ymin = 0.0f32;
        let mut xmin = 0.0f32;
        let mut ymax = 0.0f32;
        let mut xmax = 0.0f32;
        let mut kps = [(0.0f32, 0.0f32); 7];

        for j in i..candidates.len() {
            if suppressed[j] {
                continue;
            }
            if iou(&anchor_det, &candidates[j]) > NMS_IOU_THRESH {
                let s = candidates[j].score;
                w_sum += s;
                ymin += candidates[j].ymin * s;
                xmin += candidates[j].xmin * s;
                ymax += candidates[j].ymax * s;
                xmax += candidates[j].xmax * s;
                for k in 0..7 {
                    kps[k].0 += candidates[j].keypoints[k].0 * s;
                    kps[k].1 += candidates[j].keypoints[k].1 * s;
                }
                suppressed[j] = true;
            }
        }

        if w_sum > 0.0 {
            ymin /= w_sum;
            xmin /= w_sum;
            ymax /= w_sum;
            xmax /= w_sum;
            for kp in &mut kps {
                kp.0 /= w_sum;
                kp.1 /= w_sum;
            }
            best = Some(RawDet {
                score: anchor_det.score,
                ymin,
                xmin,
                ymax,
                xmax,
                keypoints: kps,
            });
            break;
        }
    }

    let det = best?;
    let det_cx = 0.5 * (det.xmin + det.xmax);
    let det_cy = 0.5 * (det.ymin + det.ymax);
    let det_w = det.xmax - det.xmin;
    let det_h = det.ymax - det.ymin;

    let mut unpadded_kps = [(0.0f32, 0.0f32); 7];
    for (k, kp) in det.keypoints.iter().enumerate() {
        unpadded_kps[k] = (
            (kp.0 - lb.pad_x) / lb.scale_x,
            (kp.1 - lb.pad_y) / lb.scale_y,
        );
    }

    Some(PalmDetection {
        score: det.score,
        cx: (det_cx - lb.pad_x) / lb.scale_x,
        cy: (det_cy - lb.pad_y) / lb.scale_y,
        w: det_w / lb.scale_x,
        h: det_h / lb.scale_y,
        keypoints: unpadded_kps,
    })
}

/// Convert palm detection into a rotated square ROI (in image pixel coordinates).
pub fn palm_to_roi(det: &PalmDetection, img_w: f32, img_h: f32) -> HandRoi {
    let x0 = det.keypoints[0].0 * img_w;
    let y0 = det.keypoints[0].1 * img_h;
    let x2 = det.keypoints[2].0 * img_w;
    let y2 = det.keypoints[2].1 * img_h;

    let rotation = normalize_angle(FRAC_PI_2 - (-(y2 - y0)).atan2(x2 - x0));

    let bw = det.w * img_w;
    let bh = det.h * img_h;
    let bcx = det.cx * img_w;
    let bcy = det.cy * img_h;

    let shift_x = 0.0f32;
    let shift_y = -0.5f32;
    let cos_r = rotation.cos();
    let sin_r = rotation.sin();

    let cx_px = bcx + bw * shift_x * cos_r - bh * shift_y * sin_r;
    let cy_px = bcy + bw * shift_x * sin_r + bh * shift_y * cos_r;
    let size_px = bw.max(bh) * 2.6;

    HandRoi {
        cx_px,
        cy_px,
        size_px,
        rotation_rad: rotation,
    }
}
