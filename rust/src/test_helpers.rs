use std::f64::consts::FRAC_PI_2;

use crate::types::Landmark;

/// Generate 21 synthetic hand landmarks centered at (cx, cy).
pub fn make_hand(
    extended_fingers: [bool; 4],
    cx: f64,
    cy: f64,
    scale: f64,
    thumb_extended: bool,
) -> [Landmark; 21] {
    let mut landmarks = [Landmark::new(0.0, 0.0, 0.0); 21];

    landmarks[0] = Landmark::new(cx, cy + 0.12 * scale, 0.0);

    if thumb_extended {
        landmarks[1] = Landmark::new(cx - 0.06 * scale, cy + 0.08 * scale, 0.0);
        landmarks[2] = Landmark::new(cx - 0.09 * scale, cy + 0.04 * scale, 0.0);
        landmarks[3] = Landmark::new(cx - 0.11 * scale, cy + 0.01 * scale, 0.0);
        landmarks[4] = Landmark::new(cx - 0.13 * scale, cy - 0.02 * scale, 0.0);
    } else {
        landmarks[1] = Landmark::new(cx - 0.04 * scale, cy + 0.08 * scale, 0.0);
        landmarks[2] = Landmark::new(cx - 0.05 * scale, cy + 0.04 * scale, 0.0);
        landmarks[3] = Landmark::new(cx - 0.03 * scale, cy + 0.02 * scale, 0.0);
        landmarks[4] = Landmark::new(cx - 0.01 * scale, cy + 0.04 * scale, 0.0);
    }

    let finger_x_offsets = [-0.06, -0.02, 0.02, 0.06];
    let finger_bases = [5usize, 9, 13, 17];

    for ((&base_idx, &dx), &is_ext) in finger_bases
        .iter()
        .zip(finger_x_offsets.iter())
        .zip(extended_fingers.iter())
    {
        let x = cx + dx * scale;
        let mcp_y = cy - 0.03 * scale;
        let pip_y = cy - 0.10 * scale;
        let (dip_y, tip_y) = if is_ext {
            (cy - 0.16 * scale, cy - 0.22 * scale)
        } else {
            (cy - 0.02 * scale, cy + 0.04 * scale)
        };

        landmarks[base_idx] = Landmark::new(x, mcp_y, 0.0);
        landmarks[base_idx + 1] = Landmark::new(x, pip_y, 0.0);
        landmarks[base_idx + 2] = Landmark::new(x, dip_y, 0.0);
        landmarks[base_idx + 3] = Landmark::new(x, tip_y, 0.0);
    }

    landmarks
}

pub fn make_v_sign(cx: f64, cy: f64, scale: f64) -> [Landmark; 21] {
    make_hand([true, true, false, false], cx, cy, scale, true)
}

pub fn make_fist(cx: f64, cy: f64, scale: f64) -> [Landmark; 21] {
    make_hand([false, false, false, false], cx, cy, scale, true)
}

pub fn make_open_palm(cx: f64, cy: f64, scale: f64) -> [Landmark; 21] {
    make_hand([true, true, true, true], cx, cy, scale, true)
}

pub fn make_other(cx: f64, cy: f64, scale: f64) -> [Landmark; 21] {
    make_hand([true, false, false, false], cx, cy, scale, true)
}

pub fn make_thumbs_up(cx: f64, cy: f64, scale: f64) -> [Landmark; 21] {
    let mut landmarks = make_hand([false, false, false, false], cx, cy, scale, false);
    landmarks[1] = Landmark::new(cx - 0.05 * scale, cy + 0.05 * scale, 0.0);
    landmarks[2] = Landmark::new(cx - 0.07 * scale, cy - 0.01 * scale, 0.0);
    landmarks[3] = Landmark::new(cx - 0.07 * scale, cy - 0.07 * scale, 0.0);
    landmarks[4] = Landmark::new(cx - 0.07 * scale, cy - 0.13 * scale, 0.0);
    landmarks
}

pub fn make_bunch(cx: f64, cy: f64, spread_ratio: f64, scale: f64) -> [Landmark; 21] {
    let mut landmarks = [Landmark::new(0.0, 0.0, 0.0); 21];

    let size = 0.15 * scale;
    landmarks[0] = Landmark::new(cx, cy + 0.18 * scale, 0.0);

    let finger_x_offsets = [-0.06, -0.02, 0.02, 0.06];
    let finger_bases = [5usize, 9, 13, 17];
    for (&base_idx, &dx) in finger_bases.iter().zip(finger_x_offsets.iter()) {
        landmarks[base_idx] = Landmark::new(cx + dx * scale, cy + 0.03 * scale, 0.0);
    }

    let radius = spread_ratio * size;
    let tip_indices = [4usize, 8, 12, 16, 20];
    let mut tips = [Landmark::new(0.0, 0.0, 0.0); 5];
    for (k, tip) in tips.iter_mut().enumerate() {
        let angle = 2.0 * std::f64::consts::PI * (k as f64) / 5.0 - FRAC_PI_2;
        *tip = Landmark::new(cx + radius * angle.cos(), cy + radius * angle.sin(), 0.0);
    }
    for (&idx, &tip) in tip_indices.iter().zip(tips.iter()) {
        landmarks[idx] = tip;
    }

    let cmc = Landmark::new(cx - 0.05 * scale, cy + 0.10 * scale, 0.0);
    landmarks[1] = cmc;
    landmarks[2] = Landmark::new(
        cmc.x + 0.35 * (tips[0].x - cmc.x),
        cmc.y + 0.35 * (tips[0].y - cmc.y),
        0.0,
    );
    landmarks[3] = Landmark::new(
        cmc.x + 0.70 * (tips[0].x - cmc.x),
        cmc.y + 0.70 * (tips[0].y - cmc.y),
        0.0,
    );

    for (&base_idx, &tip) in finger_bases.iter().zip(tips[1..].iter()) {
        let mcp = landmarks[base_idx];
        landmarks[base_idx + 1] = Landmark::new(
            mcp.x + 0.40 * (tip.x - mcp.x),
            mcp.y + 0.40 * (tip.y - mcp.y),
            0.0,
        );
        landmarks[base_idx + 2] = Landmark::new(
            mcp.x + 0.75 * (tip.x - mcp.x),
            mcp.y + 0.75 * (tip.y - mcp.y),
            0.0,
        );
    }

    landmarks
}

pub fn make_fingers(
    count: usize,
    thumb_extended: bool,
    cx: f64,
    cy: f64,
    scale: f64,
) -> [Landmark; 21] {
    assert!(count <= 4, "count must be in 0..=4, got {count}");
    let flags = [count >= 1, count >= 2, count >= 3, count >= 4];
    make_hand(flags, cx, cy, scale, thumb_extended)
}

pub fn make_one_finger_middle_on_thumb(cx: f64, cy: f64, scale: f64) -> [Landmark; 21] {
    let mut landmarks = [Landmark::new(0.0, 0.0, 0.0); 21];

    let axis_len = 0.16 * scale;
    let wrist = Landmark::new(cx, cy + 0.5 * axis_len, 0.0);
    let mcp5 = Landmark::new(cx - 0.25 * axis_len, cy - 0.5 * axis_len, 0.0);
    let mcp9 = Landmark::new(cx, cy - 0.5 * axis_len, 0.0);
    let mcp13 = Landmark::new(cx + 0.20 * axis_len, cy - 0.5 * axis_len, 0.0);
    let mcp17 = Landmark::new(cx + 0.40 * axis_len, cy - 0.5 * axis_len, 0.0);

    landmarks[0] = wrist;
    landmarks[5] = mcp5;
    landmarks[9] = mcp9;
    landmarks[13] = mcp13;
    landmarks[17] = mcp17;

    landmarks[1] = Landmark::new(cx - 0.20 * axis_len, cy + 0.30 * axis_len, 0.0);
    landmarks[2] = Landmark::new(cx - 0.15 * axis_len, cy, 0.0);
    landmarks[3] = Landmark::new(cx - 0.08 * axis_len, cy - 0.25 * axis_len, 0.0);
    landmarks[4] = Landmark::new(cx - 0.10 * axis_len, cy - 0.45 * axis_len, 0.0);

    landmarks[6] = Landmark::new(cx - 0.25 * axis_len, cy - 0.90 * axis_len, 0.0);
    landmarks[7] = Landmark::new(cx - 0.25 * axis_len, cy - 1.20 * axis_len, 0.0);
    landmarks[8] = Landmark::new(cx - 0.25 * axis_len, cy - 1.50 * axis_len, 0.0);

    landmarks[10] = Landmark::new(cx, cy - 1.00 * axis_len, 0.0);
    landmarks[11] = Landmark::new(cx, cy - 0.70 * axis_len, 0.0);
    landmarks[12] = Landmark::new(cx, cy - 0.45 * axis_len, 0.0);

    for (base_idx, mcp) in [(13usize, mcp13), (17usize, mcp17)] {
        landmarks[base_idx + 1] = Landmark::new(mcp.x, mcp.y - 0.45 * axis_len, 0.0);
        landmarks[base_idx + 2] = Landmark::new(mcp.x, mcp.y - 0.10 * axis_len, 0.0);
        landmarks[base_idx + 3] = Landmark::new(mcp.x, mcp.y + 0.15 * axis_len, 0.0);
    }

    landmarks
}

pub fn make_pinch_hand(
    index_ratio: f64,
    middle_ratio: f64,
    other_fingers_extended: bool,
    cx: f64,
    cy: f64,
    scale: f64,
) -> [Landmark; 21] {
    let mut landmarks = [Landmark::new(0.0, 0.0, 0.0); 21];

    let axis_len = 0.16 * scale;
    let wrist = Landmark::new(cx, cy + 0.5 * axis_len, 0.0);
    let mcp9 = Landmark::new(cx, cy - 0.5 * axis_len, 0.0);
    let mcp5 = Landmark::new(cx - 0.25 * axis_len, cy - 0.5 * axis_len, 0.0);
    let mcp13 = Landmark::new(cx + 0.20 * axis_len, cy - 0.5 * axis_len, 0.0);
    let mcp17 = Landmark::new(cx + 0.40 * axis_len, cy - 0.5 * axis_len, 0.0);

    landmarks[0] = wrist;
    landmarks[5] = mcp5;
    landmarks[9] = mcp9;
    landmarks[13] = mcp13;
    landmarks[17] = mcp17;

    let tip4 = Landmark::new(cx, cy - 1.2 * axis_len, 0.0);
    let thumb_cmc = Landmark::new(cx - 0.20 * axis_len, cy + 0.30 * axis_len, 0.0);
    landmarks[1] = thumb_cmc;
    landmarks[2] = Landmark::new(
        thumb_cmc.x + 0.35 * (tip4.x - thumb_cmc.x),
        thumb_cmc.y + 0.35 * (tip4.y - thumb_cmc.y),
        0.0,
    );
    landmarks[3] = Landmark::new(
        thumb_cmc.x + 0.70 * (tip4.x - thumb_cmc.x),
        thumb_cmc.y + 0.70 * (tip4.y - thumb_cmc.y),
        0.0,
    );
    landmarks[4] = tip4;

    let tip8 = Landmark::new(tip4.x - index_ratio * axis_len, tip4.y, 0.0);
    landmarks[6] = Landmark::new(
        mcp5.x + 0.35 * (tip8.x - mcp5.x),
        mcp5.y + 0.35 * (tip8.y - mcp5.y),
        0.0,
    );
    landmarks[7] = Landmark::new(
        mcp5.x + 0.70 * (tip8.x - mcp5.x),
        mcp5.y + 0.70 * (tip8.y - mcp5.y),
        0.0,
    );
    landmarks[8] = tip8;

    let tip12 = Landmark::new(tip4.x + middle_ratio * axis_len, tip4.y, 0.0);
    landmarks[10] = Landmark::new(
        mcp9.x + 0.35 * (tip12.x - mcp9.x),
        mcp9.y + 0.35 * (tip12.y - mcp9.y),
        0.0,
    );
    landmarks[11] = Landmark::new(
        mcp9.x + 0.70 * (tip12.x - mcp9.x),
        mcp9.y + 0.70 * (tip12.y - mcp9.y),
        0.0,
    );
    landmarks[12] = tip12;

    for (base_idx, mcp) in [(13usize, mcp13), (17usize, mcp17)] {
        if other_fingers_extended {
            landmarks[base_idx + 1] = Landmark::new(mcp.x, mcp.y - 0.45 * axis_len, 0.0);
            landmarks[base_idx + 2] = Landmark::new(mcp.x, mcp.y - 0.70 * axis_len, 0.0);
            landmarks[base_idx + 3] = Landmark::new(mcp.x, mcp.y - 0.95 * axis_len, 0.0);
        } else {
            landmarks[base_idx + 1] = Landmark::new(mcp.x, mcp.y - 0.25 * axis_len, 0.0);
            landmarks[base_idx + 2] = Landmark::new(mcp.x, mcp.y - 0.10 * axis_len, 0.0);
            landmarks[base_idx + 3] = Landmark::new(mcp.x, mcp.y + 0.15 * axis_len, 0.0);
        }
    }

    landmarks
}
