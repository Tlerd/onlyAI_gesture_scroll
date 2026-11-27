use crate::config::AppConfig;
use crate::types::Landmark;

pub const EXPECTED_LANDMARK_COUNT: usize = 21;
pub const ANCHOR_INDICES: [usize; 5] = [0, 5, 9, 13, 17];
pub const FINGER_INDICES: [(usize, usize); 4] = [(8, 6), (12, 10), (16, 14), (20, 18)];
pub const FINGERTIP_INDICES: [usize; 5] = [4, 8, 12, 16, 20];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinchPair {
    Index,
    Middle,
    Ambiguous,
}

pub fn validate_landmarks(landmarks: &[Landmark]) {
    assert_eq!(
        landmarks.len(),
        EXPECTED_LANDMARK_COUNT,
        "Expected {EXPECTED_LANDMARK_COUNT} hand landmarks, got {}",
        landmarks.len()
    );
}

#[inline]
pub fn dist_2d(a: Landmark, b: Landmark) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// Return True when the tip is farther from the wrist than the PIP joint.
pub fn is_finger_extended(
    landmarks: &[Landmark],
    tip_idx: usize,
    pip_idx: usize,
    wrist_idx: usize,
) -> bool {
    let wrist = landmarks[wrist_idx];
    let tip = landmarks[tip_idx];
    let pip = landmarks[pip_idx];
    let dist_tip_sq = (tip.x - wrist.x).powi(2) + (tip.y - wrist.y).powi(2);
    let dist_pip_sq = (pip.x - wrist.x).powi(2) + (pip.y - wrist.y).powi(2);
    dist_tip_sq > dist_pip_sq
}

/// Compute a stable palm center (x, y) from wrist and finger MCP joints.
pub fn hand_anchor_point(landmarks: &[Landmark]) -> (f64, f64) {
    validate_landmarks(landmarks);
    let count = ANCHOR_INDICES.len() as f64;
    let xs: f64 = ANCHOR_INDICES.iter().map(|&idx| landmarks[idx].x).sum();
    let ys: f64 = ANCHOR_INDICES.iter().map(|&idx| landmarks[idx].y).sum();
    (xs / count, ys / count)
}

/// Apply exponential moving average smoothing to a scalar signal.
pub fn apply_ema(prev: Option<f64>, raw: f64, alpha: f64) -> f64 {
    match prev {
        None => raw,
        Some(p) => alpha * raw + (1.0 - alpha) * p,
    }
}

/// Return the 2D vector from wrist (0) to middle finger MCP (9).
pub fn hand_axis_vector(landmarks: &[Landmark]) -> (f64, f64) {
    validate_landmarks(landmarks);
    let wrist = landmarks[0];
    let mcp9 = landmarks[9];
    (mcp9.x - wrist.x, mcp9.y - wrist.y)
}

/// Return the 2D Euclidean length of the 0 -> 9 hand axis.
pub fn hand_size(landmarks: &[Landmark]) -> f64 {
    let (dx, dy) = hand_axis_vector(landmarks);
    dx.hypot(dy)
}

/// Return the 2D distance between two landmarks normalized by hand_size.
pub fn pair_ratio(landmarks: &[Landmark], tip_a: usize, tip_b: usize) -> f64 {
    let size = hand_size(landmarks);
    if size <= 0.0 {
        return 0.0;
    }
    dist_2d(landmarks[tip_a], landmarks[tip_b]) / size
}

/// Classify thumb-index and thumb-middle pinch ratios using ambiguity margin.
pub fn detect_pinch_pair(
    index_ratio: f64,
    middle_ratio: f64,
    cfg: &AppConfig,
) -> Option<PinchPair> {
    let close_threshold = cfg.pinch_close_ratio;
    let clear_other = close_threshold + cfg.pinch_ambiguity_margin;

    let index_closed = index_ratio < close_threshold;
    let middle_closed = middle_ratio < close_threshold;

    if !index_closed && !middle_closed {
        return None;
    }
    if index_closed && middle_ratio >= clear_other {
        return Some(PinchPair::Index);
    }
    if middle_closed && index_ratio >= clear_other {
        return Some(PinchPair::Middle);
    }
    Some(PinchPair::Ambiguous)
}

fn all_non_thumb_folded(landmarks: &[Landmark]) -> bool {
    FINGER_INDICES
        .iter()
        .all(|&(tip_idx, pip_idx)| !is_finger_extended(landmarks, tip_idx, pip_idx, 0))
}

/// Detect a thumbs-up pose with four folded fingers and thumb extended upward.
pub fn is_thumbs_up(landmarks: &[Landmark]) -> bool {
    validate_landmarks(landmarks);
    let size = hand_size(landmarks);
    if size <= 0.0 {
        return false;
    }
    if !all_non_thumb_folded(landmarks) {
        return false;
    }

    let wrist = landmarks[0];
    let thumb_mcp = landmarks[2];
    let thumb_ip = landmarks[3];
    let thumb_tip = landmarks[4];

    if dist_2d(thumb_tip, wrist) <= dist_2d(thumb_ip, wrist) {
        return false;
    }
    if dist_2d(thumb_tip, thumb_mcp) <= dist_2d(thumb_ip, thumb_mcp) {
        return false;
    }
    if thumb_tip.y >= thumb_ip.y {
        return false;
    }
    if thumb_mcp.y - thumb_tip.y < 0.25 * size {
        return false;
    }

    let min_knuckle_y = [5usize, 9, 13, 17]
        .iter()
        .map(|&idx| landmarks[idx].y)
        .fold(f64::INFINITY, f64::min);
    min_knuckle_y - thumb_tip.y >= 0.05 * size
}

/// Detect a true fist without misclassifying an index/middle pinch or thumbs-up.
pub fn is_fist_pose(landmarks: &[Landmark], pinch_close_ratio: f64) -> bool {
    validate_landmarks(landmarks);
    if is_thumbs_up(landmarks) {
        return false;
    }
    if !all_non_thumb_folded(landmarks) {
        return false;
    }

    let wrist = landmarks[0];
    if pair_ratio(landmarks, 4, 8) < pinch_close_ratio
        && dist_2d(landmarks[8], wrist) > dist_2d(landmarks[5], wrist)
    {
        return false;
    }
    if pair_ratio(landmarks, 4, 12) < pinch_close_ratio
        && dist_2d(landmarks[12], wrist) > dist_2d(landmarks[9], wrist)
    {
        return false;
    }

    true
}

/// Count extended non-thumb fingers (index, middle, ring, pinky).
pub fn count_extended_fingers(landmarks: &[Landmark]) -> usize {
    validate_landmarks(landmarks);
    FINGER_INDICES
        .iter()
        .filter(|&&(tip_idx, pip_idx)| is_finger_extended(landmarks, tip_idx, pip_idx, 0))
        .count()
}

/// Compute the 2D centroid (x, y) of all five fingertips (4, 8, 12, 16, 20).
pub fn fingertip_centroid(landmarks: &[Landmark]) -> (f64, f64) {
    validate_landmarks(landmarks);
    let count = FINGERTIP_INDICES.len() as f64;
    let cx: f64 = FINGERTIP_INDICES.iter().map(|&idx| landmarks[idx].x).sum();
    let cy: f64 = FINGERTIP_INDICES.iter().map(|&idx| landmarks[idx].y).sum();
    (cx / count, cy / count)
}

/// Return True when all five fingertips lie within bunch_ratio * hand_size of their centroid.
pub fn is_bunched_pose(landmarks: &[Landmark], bunch_ratio: f64) -> bool {
    validate_landmarks(landmarks);
    let size = hand_size(landmarks);
    if size <= 0.0 {
        return false;
    }
    let (cx, cy) = fingertip_centroid(landmarks);
    let max_radius = bunch_ratio * size;
    FINGERTIP_INDICES
        .iter()
        .all(|&idx| (landmarks[idx].x - cx).hypot(landmarks[idx].y - cy) <= max_radius)
}

/// Return True when the thumb tip touches the index or middle tip and it is not a fist.
pub fn is_thumb_pinch_clutch(landmarks: &[Landmark], config: &AppConfig, loose: bool) -> bool {
    let threshold = if loose {
        config.pinch_open_ratio
    } else {
        config.pinch_close_ratio
    };
    let closest = pair_ratio(landmarks, 4, 8).min(pair_ratio(landmarks, 4, 12));
    if closest >= threshold {
        return false;
    }
    !is_fist_pose(landmarks, config.pinch_close_ratio)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::default_config;
    use crate::test_helpers::{
        make_bunch, make_fingers, make_fist, make_one_finger_middle_on_thumb, make_pinch_hand,
        make_thumbs_up,
    };

    fn approx_eq(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn test_finger_counting_ignores_thumb() {
        for count in 0..=4 {
            assert_eq!(
                count_extended_fingers(&make_fingers(count, true, 0.5, 0.5, 1.0)),
                count
            );
            assert_eq!(
                count_extended_fingers(&make_fingers(count, false, 0.5, 0.5, 1.0)),
                count
            );
        }
    }

    #[test]
    fn test_bunch_geometry_helpers() {
        let b = make_bunch(0.62, 0.45, 0.12, 1.0);
        let (cx, cy) = fingertip_centroid(&b);
        assert!(approx_eq(cx, 0.62));
        assert!(approx_eq(cy, 0.45));
        assert!(is_bunched_pose(&b, 0.25));
        assert!(!is_bunched_pose(&make_bunch(0.62, 0.45, 0.40, 1.0), 0.25));
    }

    #[test]
    fn test_pinch_hand_and_one_finger_middle_on_thumb_coordinates() {
        let lm = make_pinch_hand(0.25, 0.75, false, 0.5, 0.5, 1.0);
        let (dx, dy) = hand_axis_vector(&lm);
        assert!(approx_eq(dx, 0.0));
        assert!(dy < 0.0);
        assert!(approx_eq(hand_size(&lm), 0.16));
        assert!(approx_eq(pair_ratio(&lm, 4, 8), 0.25));
        assert!(approx_eq(pair_ratio(&lm, 4, 12), 0.75));

        let cfg = default_config();
        assert_eq!(detect_pinch_pair(0.25, 0.75, &cfg), Some(PinchPair::Index));
        assert_eq!(detect_pinch_pair(0.75, 0.25, &cfg), Some(PinchPair::Middle));
        assert_eq!(
            detect_pinch_pair(0.20, 0.42, &cfg),
            Some(PinchPair::Ambiguous)
        );
        assert_eq!(
            detect_pinch_pair(0.42, 0.20, &cfg),
            Some(PinchPair::Ambiguous)
        );
        assert_eq!(
            detect_pinch_pair(0.20, 0.25, &cfg),
            Some(PinchPair::Ambiguous)
        );
        assert_eq!(detect_pinch_pair(0.40, 0.70, &cfg), None);

        let tricky = make_one_finger_middle_on_thumb(0.5, 0.5, 1.0);
        assert_eq!(count_extended_fingers(&tricky), 1);
        assert!(approx_eq(hand_size(&tricky), 0.16));
    }

    #[test]
    fn test_thumbs_up_and_fist_classification() {
        let thumb = make_thumbs_up(0.5, 0.5, 1.0);
        assert!(is_thumbs_up(&thumb));
        assert!(!is_fist_pose(&thumb, 0.35));

        let fist = make_fist(0.5, 0.5, 1.0);
        assert!(!is_thumbs_up(&fist));
        assert!(is_fist_pose(&fist, 0.35));
    }
}
