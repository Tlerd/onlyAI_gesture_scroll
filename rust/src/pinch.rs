use crate::config::AppConfig;
use crate::geometry::{
    PinchPair, apply_ema, detect_pinch_pair, hand_size, is_fist_pose, pair_ratio,
    validate_landmarks,
};
use crate::types::{ActionType, AppMode, GestureAction, GestureEngine, GesturePhase, Landmark};

/// Map locked pair spread ratio above pinch_close_ratio to scroll speed (notches/s).
pub fn compute_pinch_scroll_speed(spread_ratio: f64, cfg: &AppConfig) -> f64 {
    let raw = (spread_ratio - cfg.pinch_close_ratio).max(0.0) * cfg.pinch_sensitivity;
    cfg.pinch_max_speed.min(raw)
}

/// Stateful dual-pair pinch gesture state machine for continuous scrolling.
pub struct PinchGestureEngine {
    pub config: AppConfig,
    mode: AppMode,
    phase: GesturePhase,
    locked_direction: Option<i8>,
    smoothed_speed: f64,
    step_entered_at: Option<f64>,
    last_hand_seen_ts: Option<f64>,
    prev_timestamp: Option<f64>,
}

impl PinchGestureEngine {
    pub fn new(config: AppConfig) -> Self {
        Self {
            config,
            mode: AppMode::Enabled,
            phase: GesturePhase::Idle,
            locked_direction: None,
            smoothed_speed: 0.0,
            step_entered_at: None,
            last_hand_seen_ts: None,
            prev_timestamp: None,
        }
    }

    pub fn reset(&mut self) {
        self.phase = GesturePhase::Idle;
        self.locked_direction = None;
        self.smoothed_speed = 0.0;
        self.step_entered_at = None;
        self.last_hand_seen_ts = None;
    }

    fn idle_action(&self, status_text: &str) -> GestureAction {
        GestureAction {
            action_type: ActionType::None,
            scroll_delta: 0.0,
            phase: GesturePhase::Idle,
            mode: self.mode,
            locked_direction: None,
            scroll_speed: 0.0,
            status_text: status_text.to_string(),
            ..Default::default()
        }
    }

    fn direction_label(direction: Option<i8>) -> &'static str {
        match direction {
            Some(d) if d <= 0 => "DOWN",
            _ => "UP",
        }
    }

    fn pinched_action(&self) -> GestureAction {
        let dir_label = Self::direction_label(self.locked_direction);
        GestureAction {
            action_type: ActionType::None,
            scroll_delta: 0.0,
            phase: GesturePhase::Pinched,
            mode: self.mode,
            locked_direction: self.locked_direction,
            scroll_speed: 0.0,
            status_text: format!("PINCHED ({dir_label})"),
            ..Default::default()
        }
    }

    fn emit_scrolling(&mut self, locked_ratio: f64, dt: f64) -> GestureAction {
        let dir = self
            .locked_direction
            .expect("locked_direction must be set while scrolling");
        let dir_label = Self::direction_label(Some(dir));

        if locked_ratio <= self.config.pinch_close_ratio {
            self.smoothed_speed = 0.0;
            return GestureAction {
                action_type: ActionType::None,
                scroll_delta: 0.0,
                phase: GesturePhase::Scrolling,
                mode: self.mode,
                locked_direction: Some(dir),
                scroll_speed: 0.0,
                status_text: format!("SCROLLING ({dir_label}) 0.0"),
                ..Default::default()
            };
        }

        let raw_speed = compute_pinch_scroll_speed(locked_ratio, &self.config);
        self.smoothed_speed = apply_ema(
            Some(self.smoothed_speed),
            raw_speed,
            self.config.smoothing_alpha,
        );
        let effective_direction = if self.config.invert_scroll { -dir } else { dir } as f64;
        let delta = effective_direction * self.smoothed_speed * dt;
        let action_type = if delta != 0.0 {
            ActionType::Scroll
        } else {
            ActionType::None
        };
        GestureAction {
            action_type,
            scroll_delta: delta,
            phase: GesturePhase::Scrolling,
            mode: self.mode,
            locked_direction: Some(dir),
            scroll_speed: self.smoothed_speed,
            status_text: format!("SCROLLING ({dir_label}) {:.1}", self.smoothed_speed),
            ..Default::default()
        }
    }

    fn update_inner(&mut self, landmarks: Option<&[Landmark]>, timestamp_s: f64) -> GestureAction {
        let dt = self
            .prev_timestamp
            .map_or(0.0, |prev| (timestamp_s - prev).max(0.0));

        let Some(lms) = landmarks else {
            if matches!(self.phase, GesturePhase::Pinched | GesturePhase::Scrolling)
                && let Some(seen_ts) = self.last_hand_seen_ts
            {
                let absence = (timestamp_s - seen_ts).max(0.0);
                if absence <= self.config.lost_hand_grace_s {
                    return GestureAction {
                        action_type: ActionType::None,
                        scroll_delta: 0.0,
                        phase: self.phase,
                        mode: self.mode,
                        locked_direction: self.locked_direction,
                        scroll_speed: 0.0,
                        status_text: format!("{} (NO HAND)", self.phase.name()),
                        ..Default::default()
                    };
                }
            }
            self.reset();
            return self.idle_action("IDLE");
        };

        validate_landmarks(lms);
        self.last_hand_seen_ts = Some(timestamp_s);

        let size = hand_size(lms);
        if size < self.config.pinch_min_hand_size
            || is_fist_pose(lms, self.config.pinch_close_ratio)
        {
            self.reset();
            return self.idle_action("IDLE");
        }

        let index_ratio = pair_ratio(lms, 4, 8);
        let middle_ratio = pair_ratio(lms, 4, 12);

        if self.phase == GesturePhase::Pinched
            && let Some(entered_at) = self.step_entered_at
            && timestamp_s - entered_at >= self.config.step_timeout_s
        {
            self.reset();
            return self.idle_action("IDLE");
        }

        if self.phase == GesturePhase::Idle {
            return match detect_pinch_pair(index_ratio, middle_ratio, &self.config) {
                Some(PinchPair::Index) => {
                    self.phase = GesturePhase::Pinched;
                    self.locked_direction = Some(-1);
                    self.step_entered_at = Some(timestamp_s);
                    self.smoothed_speed = 0.0;
                    self.pinched_action()
                }
                Some(PinchPair::Middle) => {
                    self.phase = GesturePhase::Pinched;
                    self.locked_direction = Some(1);
                    self.step_entered_at = Some(timestamp_s);
                    self.smoothed_speed = 0.0;
                    self.pinched_action()
                }
                Some(PinchPair::Ambiguous) => self.idle_action("AMBIGUOUS"),
                None => self.idle_action("IDLE"),
            };
        }

        let dir = self
            .locked_direction
            .expect("locked_direction must be set when not Idle");
        let (locked_ratio, other_ratio, switch_direction) = if dir == -1 {
            (index_ratio, middle_ratio, 1i8)
        } else {
            (middle_ratio, index_ratio, -1i8)
        };

        let clear_locked = self.config.pinch_close_ratio + self.config.pinch_ambiguity_margin;
        if other_ratio < self.config.pinch_close_ratio && locked_ratio >= clear_locked {
            self.locked_direction = Some(switch_direction);
            self.phase = GesturePhase::Pinched;
            self.smoothed_speed = 0.0;
            self.step_entered_at = Some(timestamp_s);
            return self.pinched_action();
        }

        if self.phase == GesturePhase::Pinched {
            if locked_ratio >= self.config.pinch_open_ratio {
                self.phase = GesturePhase::Scrolling;
                self.smoothed_speed = 0.0;
                return self.emit_scrolling(locked_ratio, dt);
            }
            return self.pinched_action();
        }

        self.emit_scrolling(locked_ratio, dt)
    }

    pub fn update(&mut self, landmarks: Option<&[Landmark]>, timestamp_s: f64) -> GestureAction {
        let action = self.update_inner(landmarks, timestamp_s);
        self.prev_timestamp = Some(timestamp_s);
        action
    }
}

impl GestureEngine for PinchGestureEngine {
    fn update(&mut self, landmarks: Option<&[Landmark]>, timestamp_s: f64) -> GestureAction {
        PinchGestureEngine::update(self, landmarks, timestamp_s)
    }

    fn reset(&mut self) {
        PinchGestureEngine::reset(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::default_config;
    use crate::geometry::{
        FINGER_INDICES, PinchPair, detect_pinch_pair, hand_axis_vector, hand_size,
        is_finger_extended, is_fist_pose, pair_ratio,
    };
    use crate::test_helpers::{
        make_fist, make_open_palm, make_other, make_pinch_hand, make_v_sign,
    };
    use crate::types::{ActionType, AppMode};

    fn approx_eq(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    fn enter_pinched(engine: &mut PinchGestureEngine, direction: i8, t0: f64) {
        let hand = if direction < 0 {
            make_pinch_hand(0.20, 0.70, false, 0.5, 0.5, 1.0)
        } else {
            make_pinch_hand(0.70, 0.20, false, 0.5, 0.5, 1.0)
        };
        let action = engine.update(Some(&hand), t0);
        assert_eq!(action.phase, GesturePhase::Pinched);
        assert_eq!(action.locked_direction, Some(direction));
    }

    fn enter_scrolling(
        engine: &mut PinchGestureEngine,
        direction: i8,
        spread_ratio: f64,
        t0: f64,
    ) {
        enter_pinched(engine, direction, t0);
        let hand = if direction < 0 {
            make_pinch_hand(spread_ratio, 0.70, false, 0.5, 0.5, 1.0)
        } else {
            make_pinch_hand(0.70, spread_ratio, false, 0.5, 0.5, 1.0)
        };
        let action = engine.update(Some(&hand), t0 + 0.1);
        assert_eq!(action.phase, GesturePhase::Scrolling);
        assert_eq!(action.locked_direction, Some(direction));
    }

    #[test]
    fn test_geometry_pair_ratios_and_speed() {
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

        assert_eq!(compute_pinch_scroll_speed(0.2, &cfg), 0.0);
        assert_eq!(compute_pinch_scroll_speed(0.35, &cfg), 0.0);
        assert!(approx_eq(
            compute_pinch_scroll_speed(0.55, &cfg),
            (0.55 - cfg.pinch_close_ratio) * cfg.pinch_sensitivity
        ));
        assert!(approx_eq(
            compute_pinch_scroll_speed(5.0, &cfg),
            cfg.pinch_max_speed
        ));
    }

    #[test]
    fn test_index_pinch_then_spread_scrolls_down() {
        let mut engine = PinchGestureEngine::new(default_config());
        let pinched = engine.update(
            Some(&make_pinch_hand(0.20, 0.70, false, 0.5, 0.5, 1.0)),
            0.0,
        );
        assert_eq!(pinched.phase, GesturePhase::Pinched);
        assert_eq!(pinched.locked_direction, Some(-1));
        assert_eq!(pinched.scroll_delta, 0.0);
        assert_eq!(pinched.action_type, ActionType::None);
        assert_eq!(pinched.status_text, "PINCHED (DOWN)");

        let scrolling = engine.update(
            Some(&make_pinch_hand(0.60, 0.70, false, 0.5, 0.5, 1.0)),
            0.1,
        );
        assert_eq!(scrolling.phase, GesturePhase::Scrolling);
        assert_eq!(scrolling.locked_direction, Some(-1));
        assert_eq!(scrolling.action_type, ActionType::Scroll);
        assert!(scrolling.scroll_delta < 0.0);
        assert!(scrolling.status_text.starts_with("SCROLLING (DOWN) "));
    }

    #[test]
    fn test_middle_pinch_then_spread_scrolls_up() {
        let mut engine = PinchGestureEngine::new(default_config());
        let pinched = engine.update(
            Some(&make_pinch_hand(0.70, 0.20, false, 0.5, 0.5, 1.0)),
            0.0,
        );
        assert_eq!(pinched.phase, GesturePhase::Pinched);
        assert_eq!(pinched.locked_direction, Some(1));
        assert_eq!(pinched.scroll_delta, 0.0);
        assert_eq!(pinched.action_type, ActionType::None);
        assert_eq!(pinched.status_text, "PINCHED (UP)");

        let scrolling = engine.update(
            Some(&make_pinch_hand(0.70, 0.60, false, 0.5, 0.5, 1.0)),
            0.1,
        );
        assert_eq!(scrolling.phase, GesturePhase::Scrolling);
        assert_eq!(scrolling.locked_direction, Some(1));
        assert_eq!(scrolling.action_type, ActionType::Scroll);
        assert!(scrolling.scroll_delta > 0.0);
        assert!(scrolling.status_text.starts_with("SCROLLING (UP) "));
    }

    #[test]
    fn test_bunched_fingers_ambiguous_waits_without_direction() {
        for (index_ratio, middle_ratio) in [(0.20, 0.25), (0.20, 0.42), (0.42, 0.20)] {
            let mut engine = PinchGestureEngine::new(default_config());
            let act = engine.update(
                Some(&make_pinch_hand(index_ratio, middle_ratio, false, 0.5, 0.5, 1.0)),
                0.0,
            );
            assert_eq!(act.phase, GesturePhase::Idle);
            assert_eq!(act.locked_direction, None);
            assert_eq!(act.scroll_delta, 0.0);
            assert_eq!(act.action_type, ActionType::None);
            assert_eq!(act.status_text, "AMBIGUOUS");
        }
    }

    #[test]
    fn test_spread_increases_speed_with_ema_and_cap() {
        let raw_cfg = AppConfig {
            smoothing_alpha: 1.0,
            pinch_max_speed: 12.0,
            ..default_config()
        };
        let smooth_cfg = AppConfig {
            smoothing_alpha: 0.35,
            ..raw_cfg.clone()
        };
        let inv_cfg = AppConfig {
            invert_scroll: true,
            ..raw_cfg.clone()
        };

        let mut eng_small = PinchGestureEngine::new(raw_cfg.clone());
        enter_pinched(&mut eng_small, 1, 0.0);
        let a_small = eng_small.update(
            Some(&make_pinch_hand(0.70, 0.55, false, 0.5, 0.5, 1.0)),
            0.1,
        );

        let mut eng_large = PinchGestureEngine::new(raw_cfg.clone());
        enter_pinched(&mut eng_large, 1, 0.0);
        let a_large = eng_large.update(
            Some(&make_pinch_hand(0.70, 0.95, false, 0.5, 0.5, 1.0)),
            0.1,
        );

        assert!(a_small.scroll_speed > 0.0);
        assert!(a_large.scroll_speed > a_small.scroll_speed);
        assert!(a_large.scroll_delta > a_small.scroll_delta && a_small.scroll_delta > 0.0);

        let mut e_smooth = PinchGestureEngine::new(smooth_cfg);
        let mut e_raw = PinchGestureEngine::new(raw_cfg);
        let mut e_inv = PinchGestureEngine::new(inv_cfg);

        enter_pinched(&mut e_smooth, 1, 0.0);
        enter_pinched(&mut e_raw, 1, 0.0);
        enter_pinched(&mut e_inv, 1, 0.0);

        let huge = make_pinch_hand(0.70, 5.0, false, 0.5, 0.5, 1.0);
        let a_smooth = e_smooth.update(Some(&huge), 0.1);
        let a_raw = e_raw.update(Some(&huge), 0.1);
        let a_inv = e_inv.update(Some(&huge), 0.1);

        assert!(approx_eq(a_raw.scroll_speed, 12.0));
        assert!(approx_eq(a_raw.scroll_delta, 12.0 * 0.1));
        assert!(approx_eq(a_smooth.scroll_speed, 12.0 * 0.35));
        assert!(approx_eq(a_smooth.scroll_delta, a_raw.scroll_delta * 0.35));
        assert!(approx_eq(a_inv.scroll_delta, -a_raw.scroll_delta));
    }

    #[test]
    fn test_close_locked_pair_sets_speed_zero_and_keeps_lock() {
        for direction in [1i8, -1i8] {
            let mut engine = PinchGestureEngine::new(default_config());
            enter_scrolling(&mut engine, direction, 0.80, 0.0);

            let mut t = 0.2;
            while t <= 3.0 {
                let closed_hand = if direction < 0 {
                    make_pinch_hand(0.30, 0.70, false, 0.5, 0.5, 1.0)
                } else {
                    make_pinch_hand(0.70, 0.30, false, 0.5, 0.5, 1.0)
                };
                let paused = engine.update(Some(&closed_hand), t);
                assert_eq!(paused.phase, GesturePhase::Scrolling);
                assert_eq!(paused.locked_direction, Some(direction));
                assert_eq!(paused.scroll_speed, 0.0);
                assert_eq!(paused.scroll_delta, 0.0);
                assert_eq!(paused.action_type, ActionType::None);
                t += 0.5;
            }

            let reopen_hand = if direction < 0 {
                make_pinch_hand(0.80, 0.70, false, 0.5, 0.5, 1.0)
            } else {
                make_pinch_hand(0.70, 0.80, false, 0.5, 0.5, 1.0)
            };
            let resumed = engine.update(Some(&reopen_hand), 3.5);
            assert_eq!(resumed.phase, GesturePhase::Scrolling);
            assert_eq!(resumed.locked_direction, Some(direction));
            assert_eq!(resumed.action_type, ActionType::Scroll);
            if direction > 0 {
                assert!(resumed.scroll_delta > 0.0);
            } else {
                assert!(resumed.scroll_delta < 0.0);
            }
        }
    }

    #[test]
    fn test_switch_pair_from_pinched_and_scrolling() {
        let mut eng1 = PinchGestureEngine::new(default_config());
        enter_pinched(&mut eng1, -1, 0.0);
        let switched_up = eng1.update(
            Some(&make_pinch_hand(0.55, 0.20, false, 0.5, 0.5, 1.0)),
            1.5,
        );
        assert_eq!(switched_up.phase, GesturePhase::Pinched);
        assert_eq!(switched_up.locked_direction, Some(1));
        assert_eq!(switched_up.scroll_speed, 0.0);
        assert_eq!(switched_up.status_text, "PINCHED (UP)");

        let still_pinched = eng1.update(
            Some(&make_pinch_hand(0.55, 0.20, false, 0.5, 0.5, 1.0)),
            2.5,
        );
        assert_eq!(still_pinched.phase, GesturePhase::Pinched);
        assert_eq!(still_pinched.locked_direction, Some(1));

        let switched_scroll = eng1.update(
            Some(&make_pinch_hand(0.70, 0.80, false, 0.5, 0.5, 1.0)),
            2.6,
        );
        assert_eq!(switched_scroll.phase, GesturePhase::Scrolling);
        assert_eq!(switched_scroll.locked_direction, Some(1));

        let switched_down = eng1.update(
            Some(&make_pinch_hand(0.20, 0.55, false, 0.5, 0.5, 1.0)),
            2.7,
        );
        assert_eq!(switched_down.phase, GesturePhase::Pinched);
        assert_eq!(switched_down.locked_direction, Some(-1));
        assert_eq!(switched_down.scroll_speed, 0.0);
        assert_eq!(switched_down.status_text, "PINCHED (DOWN)");

        let mut eng2 = PinchGestureEngine::new(default_config());
        enter_scrolling(&mut eng2, -1, 0.80, 0.0);
        let back_to_up = eng2.update(
            Some(&make_pinch_hand(0.55, 0.20, false, 0.5, 0.5, 1.0)),
            0.2,
        );
        assert_eq!(back_to_up.phase, GesturePhase::Pinched);
        assert_eq!(back_to_up.locked_direction, Some(1));
        assert_eq!(back_to_up.scroll_speed, 0.0);

        let mut eng3 = PinchGestureEngine::new(default_config());
        enter_scrolling(&mut eng3, -1, 0.80, 0.0);
        let both_closed = eng3.update(
            Some(&make_pinch_hand(0.30, 0.30, false, 0.5, 0.5, 1.0)),
            0.2,
        );
        assert_eq!(both_closed.phase, GesturePhase::Scrolling);
        assert_eq!(both_closed.locked_direction, Some(-1));
        assert_eq!(both_closed.scroll_speed, 0.0);
        assert_eq!(both_closed.scroll_delta, 0.0);
        assert_eq!(both_closed.action_type, ActionType::None);
    }

    #[test]
    fn test_fist_cancels_from_every_state() {
        let cases: [(&str, Option<i8>); 5] = [
            ("AMBIGUOUS", None),
            ("PINCHED", Some(-1)),
            ("PINCHED", Some(1)),
            ("SCROLLING", Some(-1)),
            ("SCROLLING", Some(1)),
        ];

        for (phase_name, direction) in cases {
            let mut eng = PinchGestureEngine::new(default_config());
            match phase_name {
                "AMBIGUOUS" => {
                    let act = eng.update(
                        Some(&make_pinch_hand(0.20, 0.25, false, 0.5, 0.5, 1.0)),
                        0.0,
                    );
                    assert_eq!(act.status_text, "AMBIGUOUS");
                }
                "PINCHED" => enter_pinched(&mut eng, direction.unwrap(), 0.0),
                _ => enter_scrolling(&mut eng, direction.unwrap(), 0.80, 0.0),
            }

            let reset_act = eng.update(Some(&make_fist(0.5, 0.5, 1.0)), 0.5);
            assert_eq!(reset_act.phase, GesturePhase::Idle);
            assert_eq!(reset_act.locked_direction, None);
            assert_eq!(reset_act.scroll_delta, 0.0);
            assert_eq!(reset_act.action_type, ActionType::None);
            assert_eq!(reset_act.status_text, "IDLE");
        }
    }

    #[test]
    fn test_pinch_poses_not_misclassified_as_fist() {
        let cfg = default_config();

        // Case 1: Index pinch (4, 8) where all 4 fingers appear folded by PIP/tip distance,
        // while index tip (8) stays outside MCP (5).
        let mut lm_idx = make_pinch_hand(0.15, 0.75, false, 0.5, 0.5, 1.0);
        lm_idx[10] = Landmark::new(lm_idx[9].x, lm_idx[9].y - 0.04, 0.0);
        lm_idx[12] = Landmark::new(lm_idx[9].x, lm_idx[9].y + 0.02, 0.0);
        lm_idx[6] = Landmark::new(
            lm_idx[5].x + (lm_idx[8].x - lm_idx[5].x) * 1.15,
            lm_idx[5].y + (lm_idx[8].y - lm_idx[5].y) * 1.15,
            0.0,
        );
        assert!(
            FINGER_INDICES
                .iter()
                .all(|&(tip, pip)| !is_finger_extended(&lm_idx, tip, pip, 0))
        );
        assert!(!is_fist_pose(&lm_idx, cfg.pinch_close_ratio));

        let mut eng_idx = PinchGestureEngine::new(cfg.clone());
        let act_idx = eng_idx.update(Some(&lm_idx), 0.0);
        assert_eq!(act_idx.phase, GesturePhase::Pinched);
        assert_eq!(act_idx.locked_direction, Some(-1));

        // Case 2: Middle pinch (4, 12) where all 4 fingers appear folded,
        // while middle tip (12) stays outside MCP (9).
        let mut lm_mid = make_pinch_hand(0.75, 0.15, false, 0.5, 0.5, 1.0);
        lm_mid[6] = Landmark::new(lm_mid[5].x, lm_mid[5].y - 0.04, 0.0);
        lm_mid[8] = Landmark::new(lm_mid[5].x, lm_mid[5].y + 0.02, 0.0);
        lm_mid[10] = Landmark::new(
            lm_mid[9].x + (lm_mid[12].x - lm_mid[9].x) * 1.15,
            lm_mid[9].y + (lm_mid[12].y - lm_mid[9].y) * 1.15,
            0.0,
        );
        assert!(
            FINGER_INDICES
                .iter()
                .all(|&(tip, pip)| !is_finger_extended(&lm_mid, tip, pip, 0))
        );
        assert!(!is_fist_pose(&lm_mid, cfg.pinch_close_ratio));

        let mut eng_mid = PinchGestureEngine::new(cfg);
        let act_mid = eng_mid.update(Some(&lm_mid), 0.0);
        assert_eq!(act_mid.phase, GesturePhase::Pinched);
        assert_eq!(act_mid.locked_direction, Some(1));
    }

    #[test]
    fn test_hand_lost_grace_period_keeps_then_resets() {
        let cfg = AppConfig {
            smoothing_alpha: 1.0,
            ..default_config()
        };

        let mut eng_pinch = PinchGestureEngine::new(cfg.clone());
        enter_pinched(&mut eng_pinch, -1, 0.0);
        let lost_pinch = eng_pinch.update(None, 0.25);
        assert_eq!(lost_pinch.phase, GesturePhase::Pinched);
        assert_eq!(lost_pinch.locked_direction, Some(-1));
        assert_eq!(lost_pinch.scroll_delta, 0.0);
        assert_eq!(lost_pinch.action_type, ActionType::None);

        let mut eng_scroll = PinchGestureEngine::new(cfg.clone());
        enter_scrolling(&mut eng_scroll, 1, 0.85, 0.0);

        let lost1 = eng_scroll.update(None, 0.25);
        let lost2 = eng_scroll.update(None, 0.35);
        assert_eq!(lost1.phase, GesturePhase::Scrolling);
        assert_eq!(lost2.phase, GesturePhase::Scrolling);
        assert_eq!(lost2.locked_direction, Some(1));
        assert_eq!(lost2.scroll_delta, 0.0);
        assert_eq!(lost2.action_type, ActionType::None);

        let resumed = eng_scroll.update(
            Some(&make_pinch_hand(0.70, 0.85, false, 0.5, 0.5, 1.0)),
            0.40,
        );
        let expected_speed = compute_pinch_scroll_speed(0.85, &cfg);
        assert_eq!(resumed.phase, GesturePhase::Scrolling);
        assert_eq!(resumed.locked_direction, Some(1));
        assert!(approx_eq(resumed.scroll_delta, expected_speed * 0.05));

        let expired = eng_scroll.update(None, 0.75);
        assert_eq!(expired.phase, GesturePhase::Idle);
        assert_eq!(expired.locked_direction, None);
        assert_eq!(expired.scroll_delta, 0.0);
    }

    #[test]
    fn test_step_timeout_applies_only_to_pinched() {
        let mut engine = PinchGestureEngine::new(default_config());
        enter_pinched(&mut engine, -1, 0.0);
        let pinched_hand = make_pinch_hand(0.20, 0.70, false, 0.5, 0.5, 1.0);

        let still_pinched = engine.update(Some(&pinched_hand), 1.5);
        assert_eq!(still_pinched.phase, GesturePhase::Pinched);

        let timed_out = engine.update(Some(&pinched_hand), 2.0);
        assert_eq!(timed_out.phase, GesturePhase::Idle);
        assert_eq!(timed_out.locked_direction, None);
        assert_eq!(timed_out.scroll_delta, 0.0);

        let mut eng_scroll = PinchGestureEngine::new(default_config());
        enter_scrolling(&mut eng_scroll, 1, 0.85, 0.0);

        let mut t = 0.2;
        while t <= 5.5 {
            let act = eng_scroll.update(
                Some(&make_pinch_hand(0.70, 0.85, false, 0.5, 0.5, 1.0)),
                t,
            );
            assert_eq!(act.phase, GesturePhase::Scrolling);
            assert_eq!(act.action_type, ActionType::Scroll);
            t += 0.5;
        }

        while t <= 11.0 {
            let paused = eng_scroll.update(
                Some(&make_pinch_hand(0.70, 0.25, false, 0.5, 0.5, 1.0)),
                t,
            );
            assert_eq!(paused.phase, GesturePhase::Scrolling);
            assert_eq!(paused.locked_direction, Some(1));
            assert_eq!(paused.scroll_speed, 0.0);
            t += 0.5;
        }
    }

    #[test]
    fn test_scroll_delta_sign_convention() {
        let cfg = AppConfig {
            smoothing_alpha: 1.0,
            deadzone: 0.04,
            sensitivity: 18.0,
            ..default_config()
        };

        let mut pinch_up_eng = PinchGestureEngine::new(cfg.clone());
        enter_pinched(&mut pinch_up_eng, 1, 0.0);
        let pinch_up = pinch_up_eng.update(
            Some(&make_pinch_hand(0.70, 0.85, false, 0.5, 0.5, 1.0)),
            0.1,
        );

        let mut pinch_down_eng = PinchGestureEngine::new(cfg);
        enter_pinched(&mut pinch_down_eng, -1, 0.0);
        let pinch_down = pinch_down_eng.update(
            Some(&make_pinch_hand(0.85, 0.70, false, 0.5, 0.5, 1.0)),
            0.1,
        );

        assert_eq!(pinch_up.locked_direction, Some(1));
        assert!(pinch_up.scroll_delta > 0.0);
        assert_eq!(pinch_down.locked_direction, Some(-1));
        assert!(pinch_down.scroll_delta < 0.0);
    }

    #[test]
    fn test_tiny_hand_and_classic_gestures_ignored() {
        let mut engine = PinchGestureEngine::new(default_config());
        enter_scrolling(&mut engine, 1, 0.85, 0.0);
        let tiny = make_pinch_hand(0.70, 0.85, false, 0.5, 0.5, 0.1);
        assert!(hand_size(&tiny) < default_config().pinch_min_hand_size);
        let act_tiny = engine.update(Some(&tiny), 0.2);
        assert_eq!(act_tiny.phase, GesturePhase::Idle);
        assert_eq!(act_tiny.locked_direction, None);

        let mut t = 1.0;
        while t <= 3.0 {
            let act = engine.update(Some(&make_open_palm(0.5, 0.5, 1.0)), t);
            assert_ne!(act.action_type, ActionType::ToggleEnabled);
            assert_eq!(act.mode, AppMode::Enabled);
            t += 0.1;
        }

        let mut t = 4.0;
        while t <= 6.0 {
            let act = engine.update(
                Some(&make_pinch_hand(0.8, 0.8, true, 0.5, 0.5, 1.0)),
                t,
            );
            assert_ne!(act.action_type, ActionType::ToggleEnabled);
            assert_eq!(act.mode, AppMode::Enabled);
            t += 0.1;
        }

        for factory in [make_open_palm, make_other] {
            for (x_pos, ts) in [(0.2, 7.0), (0.7, 7.1), (0.2, 7.2)] {
                let act = engine.update(Some(&factory(x_pos, 0.5, 1.0)), ts);
                assert!(!matches!(
                    act.action_type,
                    ActionType::SwipeBack | ActionType::SwipeForward
                ));
            }
        }

        for (y_pos, ts) in [(0.5, 8.0), (0.2, 8.1), (0.8, 8.2)] {
            let act = engine.update(Some(&make_v_sign(0.5, y_pos, 1.0)), ts);
            assert_ne!(act.action_type, ActionType::Scroll);
            assert_eq!(act.scroll_delta, 0.0);
        }

        let fist_act = engine.update(Some(&make_fist(0.5, 0.5, 1.0)), 9.0);
        assert_ne!(fist_act.phase, GesturePhase::Paused);
        assert_eq!(fist_act.phase, GesturePhase::Idle);
    }
}
