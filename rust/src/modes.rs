use crate::config::AppConfig;
use crate::geometry::{
    count_extended_fingers, fingertip_centroid, hand_anchor_point, hand_size, is_bunched_pose,
    is_finger_extended, is_fist_pose, is_thumb_pinch_clutch, is_thumbs_up, pair_ratio,
};
use crate::pinch::PinchGestureEngine;
use crate::types::{
    ActionType, AppMode, GestureAction, GestureEngine, GesturePhase, KeyName, Landmark, LockedMode,
};

const TIME_EPS: f64 = 1e-9;
const UNBUNCH_RELEASE_FRAMES: usize = 2;

fn is_active_action_type(action_type: ActionType) -> bool {
    matches!(
        action_type,
        ActionType::Scroll
            | ActionType::KeyPress
            | ActionType::SwipeBack
            | ActionType::SwipeForward
    )
}

fn mode_by_finger_count(count: usize) -> Option<LockedMode> {
    match count {
        1 => Some(LockedMode::Scroll),
        2 => Some(LockedMode::Arrows),
        3 => Some(LockedMode::Navigate),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ClutchState {
    Wait,
    Holding,
    Armed,
}

#[derive(Clone, Copy, Debug)]
enum ClutchStep {
    NoHand,
    Wait,
    Holding {
        hold_progress: f64,
    },
    Armed {
        direction: Option<KeyName>,
        dom_offset: f64,
        dx: f64,
    },
    Released {
        direction: Option<KeyName>,
        dom_offset: f64,
        dx: f64,
    },
}

struct BunchClutch {
    config: AppConfig,
    allow_thumb_pinch: bool,
    state: ClutchState,
    hold_start: Option<f64>,
    hold_origin: Option<(f64, f64)>,
    anchor: Option<(f64, f64)>,
    smoothed_x: Option<f64>,
    smoothed_y: Option<f64>,
    unbunch_frames: usize,
    last_hand_seen_ts: Option<f64>,
}

impl BunchClutch {
    fn new(config: AppConfig, allow_thumb_pinch: bool) -> Self {
        Self {
            config,
            allow_thumb_pinch,
            state: ClutchState::Wait,
            hold_start: None,
            hold_origin: None,
            anchor: None,
            smoothed_x: None,
            smoothed_y: None,
            unbunch_frames: 0,
            last_hand_seen_ts: None,
        }
    }

    fn is_busy(&self) -> bool {
        matches!(self.state, ClutchState::Holding | ClutchState::Armed)
    }

    fn is_armed(&self) -> bool {
        self.state == ClutchState::Armed
    }

    fn reset(&mut self) {
        self.state = ClutchState::Wait;
        self.hold_start = None;
        self.hold_origin = None;
        self.anchor = None;
        self.smoothed_x = None;
        self.smoothed_y = None;
        self.unbunch_frames = 0;
        self.last_hand_seen_ts = None;
    }

    fn mark_hand_seen(&mut self, timestamp_s: f64) {
        self.last_hand_seen_ts = Some(timestamp_s);
    }

    /// Signed horizontal drag from the anchor, in screen direction (positive is right).
    fn horizontal_offset(&self) -> f64 {
        let anchor = self.anchor.expect("anchor set when armed");
        let raw_dx = self.smoothed_x.expect("smoothed_x set when armed") - anchor.0;
        if self.config.flip_horizontal {
            raw_dx
        } else {
            -raw_dx
        }
    }

    fn compute_direction(&self) -> (KeyName, f64) {
        let anchor = self.anchor.expect("anchor set when armed");
        let sx = self.smoothed_x.expect("smoothed_x set when armed");
        let sy = self.smoothed_y.expect("smoothed_y set when armed");
        let raw_dx = sx - anchor.0;
        let dy = sy - anchor.1;
        let dx = if self.config.flip_horizontal {
            raw_dx
        } else {
            -raw_dx
        };
        if dx.abs() >= dy.abs() {
            let dir = if dx > 0.0 {
                KeyName::Right
            } else {
                KeyName::Left
            };
            (dir, dx.abs())
        } else {
            let dir = if dy > 0.0 { KeyName::Down } else { KeyName::Up };
            (dir, dy.abs())
        }
    }

    fn update(&mut self, landmarks: Option<&[Landmark]>, timestamp_s: f64) -> ClutchStep {
        let Some(lms) = landmarks else {
            if self.state == ClutchState::Holding {
                self.reset();
            } else if self.state == ClutchState::Armed
                && let Some(seen) = self.last_hand_seen_ts
            {
                let absence = (timestamp_s - seen).max(0.0);
                if absence > self.config.lost_hand_grace_s {
                    self.reset();
                }
            }
            return ClutchStep::NoHand;
        };

        self.last_hand_seen_ts = Some(timestamp_s);
        let mut bunched = is_bunched_pose(lms, self.config.bunch_ratio);
        if !bunched && self.allow_thumb_pinch {
            bunched = is_thumb_pinch_clutch(lms, &self.config, self.state == ClutchState::Armed);
        }

        match self.state {
            ClutchState::Wait => {
                if !bunched {
                    return ClutchStep::Wait;
                }
                let centroid = fingertip_centroid(lms);
                self.state = ClutchState::Holding;
                self.hold_start = Some(timestamp_s);
                self.hold_origin = Some(centroid);
                ClutchStep::Holding { hold_progress: 0.0 }
            }
            ClutchState::Holding => {
                if !bunched {
                    self.reset();
                    self.last_hand_seen_ts = Some(timestamp_s);
                    return ClutchStep::Wait;
                }

                let centroid = fingertip_centroid(lms);
                let (ox, oy) = self.hold_origin.expect("hold_origin set when holding");
                if (centroid.0 - ox).abs() > self.config.palm_stability_threshold
                    || (centroid.1 - oy).abs() > self.config.palm_stability_threshold
                {
                    self.hold_start = Some(timestamp_s);
                    self.hold_origin = Some(centroid);
                }

                let hold_start = self.hold_start.expect("hold_start set when holding");
                let elapsed = (timestamp_s - hold_start).max(0.0);
                let progress = (elapsed / self.config.clutch_hold_s).min(1.0);
                if elapsed + TIME_EPS < self.config.clutch_hold_s {
                    return ClutchStep::Holding {
                        hold_progress: progress,
                    };
                }

                self.state = ClutchState::Armed;
                self.hold_start = None;
                self.hold_origin = None;
                self.anchor = Some(centroid);
                self.smoothed_x = Some(centroid.0);
                self.smoothed_y = Some(centroid.1);
                self.unbunch_frames = 0;
                ClutchStep::Armed {
                    direction: None,
                    dom_offset: 0.0,
                    dx: 0.0,
                }
            }
            ClutchState::Armed => {
                if bunched {
                    self.unbunch_frames = 0;
                    let (cx, cy) = fingertip_centroid(lms);
                    // Landmarks are already One Euro smoothed in app.rs. A second EMA
                    // here added lag and cancelled quick drags.
                    self.smoothed_x = Some(cx);
                    self.smoothed_y = Some(cy);
                    let (direction, dom_offset) = self.compute_direction();
                    return ClutchStep::Armed {
                        direction: Some(direction),
                        dom_offset,
                        dx: self.horizontal_offset(),
                    };
                }

                self.unbunch_frames += 1;
                let (direction, dom_offset) = self.compute_direction();
                let dx = self.horizontal_offset();
                if self.unbunch_frames < UNBUNCH_RELEASE_FRAMES {
                    return ClutchStep::Armed {
                        direction: Some(direction),
                        dom_offset,
                        dx,
                    };
                }

                self.reset();
                self.last_hand_seen_ts = Some(timestamp_s);
                ClutchStep::Released {
                    direction: Some(direction),
                    dom_offset,
                    dx,
                }
            }
        }
    }
}

struct ArrowsSubEngine {
    config: AppConfig,
    clutch: BunchClutch,
    just_released: bool,
}

impl ArrowsSubEngine {
    fn new(config: AppConfig) -> Self {
        let clutch = BunchClutch::new(config.clone(), true);
        Self {
            config,
            clutch,
            just_released: false,
        }
    }

    fn is_busy(&self) -> bool {
        self.clutch.is_busy() || self.just_released
    }

    fn action(
        &self,
        action_type: ActionType,
        key_name: Option<KeyName>,
        hold_progress: f64,
        status_text: String,
    ) -> GestureAction {
        GestureAction {
            action_type,
            phase: GesturePhase::Active,
            mode: AppMode::Enabled,
            active_mode: Some(LockedMode::Arrows),
            anchor_x: self.clutch.anchor.map(|a| a.0),
            anchor_y: self.clutch.anchor.map(|a| a.1),
            hold_progress,
            key_name,
            status_text,
            ..Default::default()
        }
    }

    fn on_fist_hold(&mut self, timestamp_s: f64, exit_progress: f64) -> GestureAction {
        self.clutch.reset();
        self.clutch.mark_hand_seen(timestamp_s);
        self.just_released = false;
        self.action(
            ActionType::None,
            None,
            exit_progress,
            format!("ARROWS | EXIT {}%", (exit_progress * 100.0) as i32),
        )
    }

    fn update(&mut self, landmarks: Option<&[Landmark]>, timestamp_s: f64) -> GestureAction {
        self.just_released = false;
        match self.clutch.update(landmarks, timestamp_s) {
            ClutchStep::NoHand => {
                self.action(ActionType::None, None, 0.0, "ARROWS | NO HAND".to_string())
            }
            ClutchStep::Wait => {
                self.action(ActionType::None, None, 0.0, "ARROWS | WAIT".to_string())
            }
            ClutchStep::Holding { hold_progress } => self.action(
                ActionType::None,
                None,
                hold_progress,
                format!("ARROWS | HOLD {}%", (hold_progress * 100.0) as i32),
            ),
            ClutchStep::Armed {
                direction,
                dom_offset,
                ..
            } => {
                if let Some(dir) = direction
                    && dom_offset > self.config.arrow_threshold
                {
                    return self.action(
                        ActionType::None,
                        None,
                        0.0,
                        format!("ARROWS | ARMED -> {}", dir.upper_str()),
                    );
                }
                self.action(
                    ActionType::None,
                    None,
                    0.0,
                    "ARROWS | ARMED -> CANCEL".to_string(),
                )
            }
            ClutchStep::Released {
                direction,
                dom_offset,
                ..
            } => {
                self.just_released = true;
                if let Some(dir) = direction
                    && dom_offset > self.config.arrow_threshold
                {
                    return self.action(
                        ActionType::KeyPress,
                        Some(dir),
                        0.0,
                        format!("ARROWS | {}", dir.upper_str()),
                    );
                }
                self.action(ActionType::None, None, 0.0, "ARROWS | CANCEL".to_string())
            }
        }
    }
}

struct NavigateSubEngine {
    config: AppConfig,
    clutch: BunchClutch,
    /// Last frame where index and middle fingertips touched in the two-finger pose.
    esc_touch_ts: Option<f64>,
    just_released: bool,
}

/// Index and middle fingers out, ring and pinky folded.
fn is_two_finger_pose(lms: &[Landmark]) -> bool {
    is_finger_extended(lms, 8, 6, 0)
        && is_finger_extended(lms, 12, 10, 0)
        && !is_finger_extended(lms, 16, 14, 0)
        && !is_finger_extended(lms, 20, 18, 0)
}

/// Navigate label for a signed horizontal drag: left is Back, right is Forward.
fn navigate_label(dx: f64, threshold: f64) -> Option<&'static str> {
    if dx.abs() <= threshold {
        None
    } else if dx < 0.0 {
        Some("BACK")
    } else {
        Some("FWD")
    }
}

impl NavigateSubEngine {
    fn new(config: AppConfig) -> Self {
        let clutch = BunchClutch::new(config.clone(), true);
        Self {
            config,
            clutch,
            esc_touch_ts: None,
            just_released: false,
        }
    }

    fn is_busy(&self) -> bool {
        self.clutch.is_busy() || self.esc_touch_ts.is_some() || self.just_released
    }

    fn action(
        &self,
        action_type: ActionType,
        key_name: Option<KeyName>,
        hold_progress: f64,
        status_text: String,
    ) -> GestureAction {
        GestureAction {
            action_type,
            phase: GesturePhase::Active,
            mode: AppMode::Enabled,
            active_mode: Some(LockedMode::Navigate),
            anchor_x: self.clutch.anchor.map(|a| a.0),
            anchor_y: self.clutch.anchor.map(|a| a.1),
            hold_progress,
            key_name,
            status_text,
            ..Default::default()
        }
    }

    fn on_fist_hold(&mut self, timestamp_s: f64, exit_progress: f64) -> GestureAction {
        self.clutch.reset();
        self.clutch.mark_hand_seen(timestamp_s);
        self.esc_touch_ts = None;
        self.just_released = false;
        self.action(
            ActionType::None,
            None,
            exit_progress,
            format!("NAVIGATE | EXIT {}%", (exit_progress * 100.0) as i32),
        )
    }

    /// Esc: touch index and middle fingertips together, then spread them into a V.
    /// Fires once per touch. The spread must come within `esc_window_s` of the last touch.
    fn update_esc(&mut self, lms: &[Landmark], timestamp_s: f64) -> Option<GestureAction> {
        let two = is_two_finger_pose(lms);
        let ratio = pair_ratio(lms, 8, 12);
        let spread_status = "NAVIGATE | ESC: SPREAD".to_string();
        // Leaving the two-finger pose or waiting too long drops the touch, so an
        // unrelated V sign later cannot fire Esc. The current frame can still re-arm.
        if self.esc_touch_ts.is_some_and(|touch_ts| {
            !two || timestamp_s - touch_ts > self.config.esc_window_s + TIME_EPS
        }) {
            self.esc_touch_ts = None;
        }
        match self.esc_touch_ts {
            None => {
                let thumb_clear = pair_ratio(lms, 4, 8) >= self.config.pinch_close_ratio
                    && pair_ratio(lms, 4, 12) >= self.config.pinch_close_ratio;
                if two && thumb_clear && ratio < self.config.esc_touch_ratio {
                    self.esc_touch_ts = Some(timestamp_s);
                    return Some(self.action(ActionType::None, None, 0.0, spread_status));
                }
                None
            }
            Some(_) => {
                if ratio > self.config.esc_spread_ratio {
                    self.esc_touch_ts = None;
                    return Some(self.action(
                        ActionType::KeyPress,
                        Some(KeyName::Esc),
                        0.0,
                        "NAVIGATE | ESC".to_string(),
                    ));
                }
                if ratio < self.config.esc_touch_ratio {
                    self.esc_touch_ts = Some(timestamp_s);
                }
                Some(self.action(ActionType::None, None, 0.0, spread_status))
            }
        }
    }

    fn update(&mut self, landmarks: Option<&[Landmark]>, timestamp_s: f64) -> GestureAction {
        self.just_released = false;
        let Some(lms) = landmarks else {
            self.esc_touch_ts = None;
            self.clutch.update(None, timestamp_s);
            return self.action(
                ActionType::None,
                None,
                0.0,
                "NAVIGATE | NO HAND".to_string(),
            );
        };

        let step = self.clutch.update(Some(lms), timestamp_s);
        if matches!(step, ClutchStep::Wait) {
            if let Some(action) = self.update_esc(lms, timestamp_s) {
                return action;
            }
        } else {
            self.esc_touch_ts = None;
        }

        let threshold = self.config.arrow_threshold;
        match step {
            ClutchStep::Wait | ClutchStep::NoHand => {
                self.action(ActionType::None, None, 0.0, "NAVIGATE | WAIT".to_string())
            }
            ClutchStep::Holding { hold_progress } => self.action(
                ActionType::None,
                None,
                hold_progress,
                format!("NAVIGATE | HOLD {}%", (hold_progress * 100.0) as i32),
            ),
            ClutchStep::Armed { dx, .. } => {
                let target = navigate_label(dx, threshold).unwrap_or("CANCEL");
                self.action(
                    ActionType::None,
                    None,
                    0.0,
                    format!("NAVIGATE | ARMED -> {target}"),
                )
            }
            ClutchStep::Released { dx, .. } => {
                self.just_released = true;
                match navigate_label(dx, threshold) {
                    Some("BACK") => self.action(
                        ActionType::SwipeBack,
                        None,
                        0.0,
                        "NAVIGATE | BACK".to_string(),
                    ),
                    Some(_) => self.action(
                        ActionType::SwipeForward,
                        None,
                        0.0,
                        "NAVIGATE | FWD".to_string(),
                    ),
                    None => {
                        self.action(ActionType::None, None, 0.0, "NAVIGATE | CANCEL".to_string())
                    }
                }
            }
        }
    }
}

/// Sleep/wake wrapper around finger-count mode selector for SCROLL, ARROWS, and NAVIGATE.
pub struct ModesGestureEngine {
    pub config: AppConfig,
    awake: bool,
    wake_hold_start: Option<f64>,
    wake_hold_origin: Option<(f64, f64)>,
    last_activity_ts: Option<f64>,
    sleep_fist_hold_start: Option<f64>,
    sleep_fist_latched: bool,
    locked_mode: Option<LockedMode>,
    select_finger_count: Option<usize>,
    select_hold_start: Option<f64>,
    fist_hold_start: Option<f64>,
    /// Last frame that looked like a fist. A short misread inside a fist hold is ignored.
    last_fist_ts: Option<f64>,
    last_hand_seen_ts: Option<f64>,
    scroll_engine: Option<PinchGestureEngine>,
    arrows_engine: Option<ArrowsSubEngine>,
    navigate_engine: Option<NavigateSubEngine>,
}

impl ModesGestureEngine {
    pub fn new(config: AppConfig) -> Self {
        Self {
            config,
            awake: false,
            wake_hold_start: None,
            wake_hold_origin: None,
            last_activity_ts: None,
            sleep_fist_hold_start: None,
            sleep_fist_latched: false,
            locked_mode: None,
            select_finger_count: None,
            select_hold_start: None,
            fist_hold_start: None,
            last_fist_ts: None,
            last_hand_seen_ts: None,
            scroll_engine: None,
            arrows_engine: None,
            navigate_engine: None,
        }
    }

    pub fn reset(&mut self) {
        self.awake = false;
        self.clear_wake_hold();
        self.last_activity_ts = None;
        self.sleep_fist_hold_start = None;
        self.sleep_fist_latched = false;
        self.last_fist_ts = None;
        self.clear_mode_state();
    }

    /// True while the last fist frame is at most `fist_grace_s` old.
    fn within_fist_grace(&self, timestamp_s: f64) -> bool {
        self.last_fist_ts
            .is_some_and(|last| timestamp_s - last <= self.config.fist_grace_s + TIME_EPS)
    }

    fn clear_wake_hold(&mut self) {
        self.wake_hold_start = None;
        self.wake_hold_origin = None;
    }

    fn clear_selection(&mut self) {
        self.select_finger_count = None;
        self.select_hold_start = None;
    }

    fn clear_mode_state(&mut self) {
        self.locked_mode = None;
        self.clear_selection();
        self.fist_hold_start = None;
        self.last_hand_seen_ts = None;
        self.scroll_engine = None;
        self.arrows_engine = None;
        self.navigate_engine = None;
    }

    fn enter_sleep(&mut self) -> GestureAction {
        self.reset();
        GestureAction {
            action_type: ActionType::None,
            phase: GesturePhase::Sleeping,
            mode: AppMode::Disabled,
            active_mode: None,
            hold_progress: 0.0,
            status_text: "SLEEP | Thumbs up 1s".to_string(),
            ..Default::default()
        }
    }

    fn exit_to_idle(&mut self, status_text: &str, latch_sleep_fist: bool) -> GestureAction {
        self.clear_mode_state();
        self.sleep_fist_hold_start = None;
        self.sleep_fist_latched = latch_sleep_fist;
        GestureAction {
            action_type: ActionType::None,
            phase: GesturePhase::Idle,
            mode: AppMode::Enabled,
            active_mode: None,
            hold_progress: 0.0,
            status_text: status_text.to_string(),
            ..Default::default()
        }
    }

    fn should_auto_sleep(&self, timestamp_s: f64) -> bool {
        if self.config.sleep_after_idle_s <= 0.0 {
            return false;
        }
        let Some(last_ts) = self.last_activity_ts else {
            return false;
        };
        let idle = (timestamp_s - last_ts).max(0.0);
        idle + TIME_EPS >= self.config.sleep_after_idle_s
    }

    fn is_active_frame(&self, action: &GestureAction) -> bool {
        if is_active_action_type(action.action_type) {
            return true;
        }
        match self.locked_mode {
            Some(LockedMode::Scroll) => {
                matches!(
                    action.phase,
                    GesturePhase::Pinched | GesturePhase::Scrolling
                )
            }
            Some(LockedMode::Arrows) => self
                .arrows_engine
                .as_ref()
                .is_some_and(ArrowsSubEngine::is_busy),
            Some(LockedMode::Navigate) => self
                .navigate_engine
                .as_ref()
                .is_some_and(NavigateSubEngine::is_busy),
            None => false,
        }
    }

    fn delegate(&mut self, landmarks: Option<&[Landmark]>, timestamp_s: f64) -> GestureAction {
        match self.locked_mode.expect("locked_mode set") {
            LockedMode::Scroll => {
                let mut inner = self
                    .scroll_engine
                    .as_mut()
                    .expect("scroll_engine set")
                    .update(landmarks, timestamp_s);
                inner.active_mode = Some(LockedMode::Scroll);
                inner.hold_progress = 0.0;
                inner.status_text = format!("SCROLL | {}", inner.status_text);
                inner
            }
            LockedMode::Arrows => self
                .arrows_engine
                .as_mut()
                .expect("arrows_engine set")
                .update(landmarks, timestamp_s),
            LockedMode::Navigate => self
                .navigate_engine
                .as_mut()
                .expect("navigate_engine set")
                .update(landmarks, timestamp_s),
        }
    }

    fn handle_sleep(&mut self, landmarks: Option<&[Landmark]>, timestamp_s: f64) -> GestureAction {
        let Some(lms) = landmarks
            .filter(|l| hand_size(l) >= self.config.pinch_min_hand_size && is_thumbs_up(l))
        else {
            self.clear_wake_hold();
            return GestureAction {
                action_type: ActionType::None,
                phase: GesturePhase::Sleeping,
                mode: AppMode::Disabled,
                active_mode: None,
                hold_progress: 0.0,
                status_text: "SLEEP | Thumbs up 1s".to_string(),
                ..Default::default()
            };
        };

        let origin = hand_anchor_point(lms);
        match (self.wake_hold_start, self.wake_hold_origin) {
            (Some(_), Some((ox, oy))) => {
                if (origin.0 - ox).abs() > self.config.palm_stability_threshold
                    || (origin.1 - oy).abs() > self.config.palm_stability_threshold
                {
                    self.wake_hold_start = Some(timestamp_s);
                    self.wake_hold_origin = Some(origin);
                }
            }
            _ => {
                self.wake_hold_start = Some(timestamp_s);
                self.wake_hold_origin = Some(origin);
            }
        }

        let hold_start = self.wake_hold_start.expect("wake_hold_start set");
        let elapsed = (timestamp_s - hold_start).max(0.0);
        let progress = (elapsed / self.config.wake_hold_s).min(1.0);
        if elapsed + TIME_EPS < self.config.wake_hold_s {
            return GestureAction {
                action_type: ActionType::None,
                phase: GesturePhase::Sleeping,
                mode: AppMode::Disabled,
                active_mode: None,
                hold_progress: progress,
                status_text: format!("SLEEP | WAKE {}%", (progress * 100.0) as i32),
                ..Default::default()
            };
        }

        self.awake = true;
        self.clear_wake_hold();
        self.last_activity_ts = Some(timestamp_s);
        self.sleep_fist_hold_start = None;
        self.sleep_fist_latched = false;
        GestureAction {
            action_type: ActionType::None,
            phase: GesturePhase::Idle,
            mode: AppMode::Enabled,
            active_mode: None,
            hold_progress: 0.0,
            status_text: "AWAKE | SELECT".to_string(),
            ..Default::default()
        }
    }

    fn handle_unlocked(
        &mut self,
        landmarks: Option<&[Landmark]>,
        timestamp_s: f64,
    ) -> GestureAction {
        let Some(lms) = landmarks.filter(|l| hand_size(l) >= self.config.pinch_min_hand_size)
        else {
            self.clear_selection();
            if !self.within_fist_grace(timestamp_s) {
                self.sleep_fist_hold_start = None;
                self.sleep_fist_latched = false;
            }
            if self.should_auto_sleep(timestamp_s) {
                return self.enter_sleep();
            }
            return GestureAction {
                action_type: ActionType::None,
                phase: GesturePhase::Idle,
                mode: AppMode::Enabled,
                status_text: if landmarks.is_none() {
                    "AWAKE | NO HAND".to_string()
                } else {
                    "AWAKE | SELECT".to_string()
                },
                ..Default::default()
            };
        };

        let fist_now = is_fist_pose(lms, self.config.pinch_close_ratio);
        if fist_now {
            self.last_fist_ts = Some(timestamp_s);
        }
        let fist_in_progress = self.sleep_fist_latched || self.sleep_fist_hold_start.is_some();
        if fist_now || (fist_in_progress && self.within_fist_grace(timestamp_s)) {
            self.clear_selection();
            if self.sleep_fist_latched {
                if self.should_auto_sleep(timestamp_s) {
                    return self.enter_sleep();
                }
                return GestureAction {
                    action_type: ActionType::None,
                    phase: GesturePhase::Idle,
                    mode: AppMode::Enabled,
                    status_text: "AWAKE | SELECT".to_string(),
                    ..Default::default()
                };
            }

            let hold_start = *self.sleep_fist_hold_start.get_or_insert(timestamp_s);
            let elapsed = (timestamp_s - hold_start).max(0.0);
            let progress = (elapsed / self.config.sleep_fist_hold_s).min(1.0);
            if (fist_now && elapsed + TIME_EPS >= self.config.sleep_fist_hold_s)
                || self.should_auto_sleep(timestamp_s)
            {
                return self.enter_sleep();
            }
            return GestureAction {
                action_type: ActionType::None,
                phase: GesturePhase::Idle,
                mode: AppMode::Enabled,
                hold_progress: progress,
                status_text: format!("AWAKE | SLEEP {}%", (progress * 100.0) as i32),
                ..Default::default()
            };
        }

        self.sleep_fist_hold_start = None;
        self.sleep_fist_latched = false;

        let count = count_extended_fingers(lms);
        let Some(target_mode) = mode_by_finger_count(count) else {
            self.clear_selection();
            if self.should_auto_sleep(timestamp_s) {
                return self.enter_sleep();
            }
            return GestureAction {
                action_type: ActionType::None,
                phase: GesturePhase::Idle,
                mode: AppMode::Enabled,
                status_text: "AWAKE | SELECT".to_string(),
                ..Default::default()
            };
        };

        self.last_activity_ts = Some(timestamp_s);
        if self.select_finger_count != Some(count) || self.select_hold_start.is_none() {
            self.select_finger_count = Some(count);
            self.select_hold_start = Some(timestamp_s);
        }

        let hold_start = self.select_hold_start.expect("select_hold_start set");
        let elapsed = (timestamp_s - hold_start).max(0.0);
        let progress = (elapsed / self.config.mode_select_hold_s).min(1.0);
        if elapsed + TIME_EPS < self.config.mode_select_hold_s {
            let noun = if count == 1 { "finger" } else { "fingers" };
            return GestureAction {
                action_type: ActionType::None,
                phase: GesturePhase::Selecting,
                mode: AppMode::Enabled,
                hold_progress: progress,
                status_text: format!("SELECT: {count} {noun} {}%", (progress * 100.0) as i32),
                ..Default::default()
            };
        }

        self.locked_mode = Some(target_mode);
        self.clear_selection();
        self.fist_hold_start = None;
        self.last_hand_seen_ts = Some(timestamp_s);

        match target_mode {
            LockedMode::Scroll => {
                self.scroll_engine = Some(PinchGestureEngine::new(self.config.clone()));
                self.arrows_engine = None;
                self.navigate_engine = None;
            }
            LockedMode::Arrows => {
                self.arrows_engine = Some(ArrowsSubEngine::new(self.config.clone()));
                self.scroll_engine = None;
                self.navigate_engine = None;
            }
            LockedMode::Navigate => {
                self.navigate_engine = Some(NavigateSubEngine::new(self.config.clone()));
                self.scroll_engine = None;
                self.arrows_engine = None;
            }
        }

        GestureAction {
            action_type: ActionType::None,
            phase: GesturePhase::Active,
            mode: AppMode::Enabled,
            active_mode: Some(target_mode),
            hold_progress: 0.0,
            status_text: format!("{} | LOCKED", target_mode.name()),
            ..Default::default()
        }
    }

    fn handle_locked(&mut self, landmarks: Option<&[Landmark]>, timestamp_s: f64) -> GestureAction {
        let Some(lms) = landmarks.filter(|l| hand_size(l) >= self.config.pinch_min_hand_size)
        else {
            if !self.within_fist_grace(timestamp_s) {
                self.fist_hold_start = None;
            }
            if self.config.mode_timeout_s > 0.0
                && let Some(seen) = self.last_hand_seen_ts
            {
                let absence = (timestamp_s - seen).max(0.0);
                if absence > self.config.mode_timeout_s {
                    if self.should_auto_sleep(timestamp_s) {
                        return self.enter_sleep();
                    }
                    return self.exit_to_idle("AWAKE | NO HAND", false);
                }
            }
            let action = self.delegate(None, timestamp_s);
            if self.is_active_frame(&action) {
                self.last_activity_ts = Some(timestamp_s);
            } else if self.should_auto_sleep(timestamp_s) {
                return self.enter_sleep();
            }
            return action;
        };

        self.last_hand_seen_ts = Some(timestamp_s);

        // While a clutch is armed, a fist-like frame is the release of the drag: the
        // sub-engine must see it and press the key before a fist can start an exit.
        let clutch_armed = match self.locked_mode {
            Some(LockedMode::Arrows) => self
                .arrows_engine
                .as_ref()
                .is_some_and(|e| e.clutch.is_armed()),
            Some(LockedMode::Navigate) => self
                .navigate_engine
                .as_ref()
                .is_some_and(|e| e.clutch.is_armed()),
            _ => false,
        };
        let suppress_fist = clutch_armed
            || (matches!(
                self.locked_mode,
                Some(LockedMode::Arrows | LockedMode::Navigate)
            ) && is_bunched_pose(lms, self.config.bunch_ratio));

        let fist_now = !suppress_fist && is_fist_pose(lms, self.config.pinch_close_ratio);
        if fist_now {
            self.last_fist_ts = Some(timestamp_s);
        }
        if fist_now
            || (!suppress_fist
                && self.fist_hold_start.is_some()
                && self.within_fist_grace(timestamp_s))
        {
            self.last_activity_ts = Some(timestamp_s);
            let hold_start = *self.fist_hold_start.get_or_insert(timestamp_s);
            let elapsed = (timestamp_s - hold_start).max(0.0);
            if fist_now && elapsed + TIME_EPS >= self.config.mode_exit_hold_s {
                return self.exit_to_idle("AWAKE | SELECT", true);
            }

            let exit_progress = (elapsed / self.config.mode_exit_hold_s).min(1.0);
            return match self.locked_mode.expect("locked_mode set") {
                LockedMode::Scroll => {
                    let scroll = self.scroll_engine.as_mut().expect("scroll_engine set");
                    let mut inner = if fist_now {
                        scroll.update(Some(lms), timestamp_s)
                    } else {
                        // A misread frame inside the fist grace must never reach the pinch
                        // engine: it could look like a pinch and scroll during the exit.
                        scroll.reset();
                        GestureAction {
                            action_type: ActionType::None,
                            phase: GesturePhase::Idle,
                            mode: AppMode::Enabled,
                            ..Default::default()
                        }
                    };
                    inner.active_mode = Some(LockedMode::Scroll);
                    inner.hold_progress = exit_progress;
                    inner.status_text =
                        format!("SCROLL | EXIT {}%", (exit_progress * 100.0) as i32);
                    inner
                }
                LockedMode::Arrows => self
                    .arrows_engine
                    .as_mut()
                    .expect("arrows_engine set")
                    .on_fist_hold(timestamp_s, exit_progress),
                LockedMode::Navigate => self
                    .navigate_engine
                    .as_mut()
                    .expect("navigate_engine set")
                    .on_fist_hold(timestamp_s, exit_progress),
            };
        }

        self.fist_hold_start = None;
        let action = self.delegate(Some(lms), timestamp_s);
        if self.is_active_frame(&action) {
            self.last_activity_ts = Some(timestamp_s);
        } else if self.should_auto_sleep(timestamp_s) {
            return self.enter_sleep();
        }
        action
    }

    pub fn update(&mut self, landmarks: Option<&[Landmark]>, timestamp_s: f64) -> GestureAction {
        if !self.awake {
            return self.handle_sleep(landmarks, timestamp_s);
        }
        if self.locked_mode.is_none() {
            return self.handle_unlocked(landmarks, timestamp_s);
        }
        self.handle_locked(landmarks, timestamp_s)
    }
}

impl GestureEngine for ModesGestureEngine {
    fn update(&mut self, landmarks: Option<&[Landmark]>, timestamp_s: f64) -> GestureAction {
        ModesGestureEngine::update(self, landmarks, timestamp_s)
    }

    fn reset(&mut self) {
        ModesGestureEngine::reset(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::default_config;
    use crate::geometry::{is_fist_pose, is_thumbs_up};
    use crate::test_helpers::{
        make_bunch, make_fingers, make_fist, make_one_finger_middle_on_thumb, make_open_palm,
        make_pinch_hand, make_thumbs_up, make_v_sign,
    };
    use crate::types::{ActionType, AppMode, GesturePhase, KeyName, LockedMode};

    fn approx_eq(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    fn wake_engine(engine: &mut ModesGestureEngine, t0: f64) -> f64 {
        let thumb = make_thumbs_up(0.5, 0.5, 1.0);
        let a0 = engine.update(Some(&thumb), t0);
        assert_eq!(a0.phase, GesturePhase::Sleeping);
        let t_awake = t0 + engine.config.wake_hold_s;
        let a1 = engine.update(Some(&thumb), t_awake);
        assert_eq!(a1.phase, GesturePhase::Idle);
        assert_eq!(a1.mode, AppMode::Enabled);
        t_awake
    }

    fn lock_mode(engine: &mut ModesGestureEngine, finger_count: usize, t0: f64) -> f64 {
        let t_awake = wake_engine(engine, t0);
        let t_sel = t_awake + 0.1;
        let hand = make_fingers(finger_count, true, 0.5, 0.5, 1.0);
        let a0 = engine.update(Some(&hand), t_sel);
        assert_eq!(a0.phase, GesturePhase::Selecting);
        let t_locked = t_sel + engine.config.mode_select_hold_s;
        let a1 = engine.update(Some(&hand), t_locked);
        assert!(a1.active_mode.is_some());
        t_locked
    }

    fn arm_bunch_clutch(engine: &mut ModesGestureEngine, cx: f64, cy: f64, t0: f64) -> f64 {
        let bunch = make_bunch(cx, cy, 0.12, 1.0);
        let a0 = engine.update(Some(&bunch), t0);
        assert_eq!(a0.action_type, ActionType::None);
        assert!(a0.status_text.contains("HOLD"));
        let t_armed = t0 + engine.config.clutch_hold_s;
        let a1 = engine.update(Some(&bunch), t_armed);
        assert_eq!(a1.action_type, ActionType::None);
        assert!(approx_eq(a1.anchor_x.unwrap(), cx));
        assert!(approx_eq(a1.anchor_y.unwrap(), cy));
        assert!(a1.status_text.contains("ARMED"));
        t_armed
    }

    #[test]
    fn test_starts_asleep_and_ignores_all_gestures() {
        let mut engine = ModesGestureEngine::new(default_config());
        let poses = [
            None,
            Some(make_fingers(1, true, 0.5, 0.5, 1.0)),
            Some(make_fingers(2, true, 0.5, 0.5, 1.0)),
            Some(make_fingers(3, true, 0.5, 0.5, 1.0)),
            Some(make_fingers(4, true, 0.5, 0.5, 1.0)),
            Some(make_fist(0.5, 0.5, 1.0)),
            Some(make_pinch_hand(0.20, 0.70, false, 0.5, 0.5, 1.0)),
            Some(make_bunch(0.5, 0.5, 0.12, 1.0)),
        ];
        let mut t = 0.0;
        for pose in poses {
            for dt in [0.0, 1.5] {
                let act = engine.update(pose.as_ref().map(|p| p.as_slice()), t + dt);
                assert_eq!(act.phase, GesturePhase::Sleeping);
                assert_eq!(act.mode, AppMode::Disabled);
                assert_eq!(act.action_type, ActionType::None);
                assert_eq!(act.active_mode, None);
                assert!(act.status_text.contains("Thumbs up 1s"));
            }
            t += 2.0;
        }
    }

    #[test]
    fn test_thumbs_up_hold_wakes_and_shorter_hold_does_not() {
        let mut engine = ModesGestureEngine::new(default_config());
        let a0 = engine.update(Some(&make_thumbs_up(0.5, 0.5, 1.0)), 0.0);
        assert_eq!(a0.phase, GesturePhase::Sleeping);
        assert!(approx_eq(a0.hold_progress, 0.0));

        let a_mid = engine.update(Some(&make_thumbs_up(0.5, 0.5, 1.0)), 0.5);
        assert_eq!(a_mid.phase, GesturePhase::Sleeping);
        assert!(approx_eq(a_mid.hold_progress, 0.5));

        let a_almost = engine.update(Some(&make_thumbs_up(0.5, 0.5, 1.0)), 0.9);
        assert_eq!(a_almost.phase, GesturePhase::Sleeping);
        assert!(approx_eq(a_almost.hold_progress, 0.9));

        let a_moved = engine.update(Some(&make_thumbs_up(0.7, 0.5, 1.0)), 1.0);
        assert_eq!(a_moved.phase, GesturePhase::Sleeping);
        assert!(approx_eq(a_moved.hold_progress, 0.0));

        let a_drop = engine.update(Some(&make_fingers(4, true, 0.5, 0.5, 1.0)), 1.5);
        assert_eq!(a_drop.phase, GesturePhase::Sleeping);
        assert!(approx_eq(a_drop.hold_progress, 0.0));

        engine.update(Some(&make_thumbs_up(0.5, 0.5, 1.0)), 2.0);
        let a_awake = engine.update(Some(&make_thumbs_up(0.5, 0.5, 1.0)), 3.0);
        assert_eq!(a_awake.phase, GesturePhase::Idle);
        assert_eq!(a_awake.mode, AppMode::Enabled);
        assert_eq!(a_awake.active_mode, None);
        assert_eq!(a_awake.status_text, "AWAKE | SELECT");
    }

    #[test]
    fn test_thumbs_up_is_not_treated_as_fist() {
        assert!(is_thumbs_up(&make_thumbs_up(0.5, 0.5, 1.0)));
        assert!(!is_fist_pose(&make_thumbs_up(0.5, 0.5, 1.0), 0.35));
        assert!(!is_thumbs_up(&make_fist(0.5, 0.5, 1.0)));
        assert!(is_fist_pose(&make_fist(0.5, 0.5, 1.0), 0.35));

        let mut eng = ModesGestureEngine::new(default_config());
        let t = wake_engine(&mut eng, 0.0);
        for dt in [0.5, 1.0, 2.0] {
            let act = eng.update(Some(&make_thumbs_up(0.5, 0.5, 1.0)), t + dt);
            assert_eq!(act.phase, GesturePhase::Idle);
            assert_eq!(act.mode, AppMode::Enabled);
        }

        for (count, expected_mode) in [
            (1, LockedMode::Scroll),
            (2, LockedMode::Arrows),
            (3, LockedMode::Navigate),
        ] {
            let mut eng_m = ModesGestureEngine::new(default_config());
            let t_locked = lock_mode(&mut eng_m, count, 0.0);
            for dt in [0.2, 0.5, 1.0] {
                let act = eng_m.update(Some(&make_thumbs_up(0.5, 0.5, 1.0)), t_locked + dt);
                assert_eq!(act.active_mode, Some(expected_mode));
                assert_ne!(act.phase, GesturePhase::Sleeping);
            }
        }
    }

    #[test]
    fn test_auto_sleep_after_idle_drops_locked_mode() {
        let mut eng = ModesGestureEngine::new(default_config());
        let t_awake = wake_engine(&mut eng, 0.0);
        let still_awake = eng.update(Some(&make_fingers(4, true, 0.5, 0.5, 1.0)), t_awake + 9.9);
        assert_eq!(still_awake.phase, GesturePhase::Idle);
        let slept = eng.update(Some(&make_fingers(4, true, 0.5, 0.5, 1.0)), t_awake + 10.0);
        assert_eq!(slept.phase, GesturePhase::Sleeping);
        assert_eq!(slept.active_mode, None);

        for (count, expected_mode) in [
            (1, LockedMode::Scroll),
            (2, LockedMode::Arrows),
            (3, LockedMode::Navigate),
        ] {
            let mut eng_m = ModesGestureEngine::new(default_config());
            assert_eq!(eng_m.config.mode_timeout_s, 0.0);
            let t_locked = lock_mode(&mut eng_m, count, 0.0);

            let keep = eng_m.update(None, t_locked + 9.9);
            assert_eq!(keep.active_mode, Some(expected_mode));
            assert_ne!(keep.phase, GesturePhase::Sleeping);

            let auto_slept = eng_m.update(None, t_locked + 10.0);
            assert_eq!(auto_slept.phase, GesturePhase::Sleeping);
            assert_eq!(auto_slept.active_mode, None);
            assert_eq!(auto_slept.mode, AppMode::Disabled);
        }
    }

    #[test]
    fn test_auto_sleep_paused_while_clutch_armed_or_pinch_active() {
        let cfg = AppConfig {
            smoothing_alpha: 1.0,
            ..default_config()
        };

        let mut eng_sel = ModesGestureEngine::new(cfg.clone());
        let t_awake = wake_engine(&mut eng_sel, 0.0);
        eng_sel.update(Some(&make_fingers(4, true, 0.5, 0.5, 1.0)), t_awake + 9.0);
        let sel = eng_sel.update(Some(&make_fingers(1, true, 0.5, 0.5, 1.0)), t_awake + 9.5);
        assert_eq!(sel.phase, GesturePhase::Selecting);
        let sel2 = eng_sel.update(Some(&make_fingers(2, true, 0.5, 0.5, 1.0)), t_awake + 10.2);
        assert_eq!(sel2.phase, GesturePhase::Selecting);

        for count in [2, 3] {
            let mut eng_c = ModesGestureEngine::new(cfg.clone());
            let t_locked = lock_mode(&mut eng_c, count, 0.0);
            let hold1 = eng_c.update(Some(&make_bunch(0.5, 0.5, 0.12, 1.0)), t_locked + 9.5);
            assert!(hold1.status_text.contains("HOLD"));
            let armed = eng_c.update(Some(&make_bunch(0.5, 0.5, 0.12, 1.0)), t_locked + 10.5);
            assert!(armed.status_text.contains("ARMED"));
            let still_armed = eng_c.update(Some(&make_bunch(0.5, 0.5, 0.12, 1.0)), t_locked + 25.0);
            assert_eq!(still_armed.phase, GesturePhase::Active);
            assert!(still_armed.status_text.contains("ARMED"));

            eng_c.update(Some(&make_bunch(0.5, 0.5, 0.40, 1.0)), t_locked + 25.1);
            eng_c.update(Some(&make_bunch(0.5, 0.5, 0.40, 1.0)), t_locked + 25.2);
            let not_yet =
                eng_c.update(Some(&make_fingers(4, true, 0.5, 0.5, 1.0)), t_locked + 35.1);
            assert_eq!(not_yet.phase, GesturePhase::Active);
            let slept = eng_c.update(Some(&make_fingers(4, true, 0.5, 0.5, 1.0)), t_locked + 35.2);
            assert_eq!(slept.phase, GesturePhase::Sleeping);
        }

        let mut eng_s = ModesGestureEngine::new(cfg);
        let t_s = lock_mode(&mut eng_s, 1, 0.0);
        let pinched = eng_s.update(
            Some(&make_pinch_hand(0.20, 0.70, false, 0.5, 0.5, 1.0)),
            t_s + 9.5,
        );
        assert_eq!(pinched.phase, GesturePhase::Pinched);
        let scrolling = eng_s.update(
            Some(&make_pinch_hand(0.60, 0.70, false, 0.5, 0.5, 1.0)),
            t_s + 10.5,
        );
        assert_eq!(scrolling.phase, GesturePhase::Scrolling);
        let paused_zero = eng_s.update(
            Some(&make_pinch_hand(0.30, 0.70, false, 0.5, 0.5, 1.0)),
            t_s + 25.5,
        );
        assert_eq!(paused_zero.phase, GesturePhase::Scrolling);
        assert_eq!(paused_zero.scroll_speed, 0.0);

        eng_s.update(Some(&make_fingers(4, true, 0.5, 0.5, 1.0)), t_s + 25.6);
        eng_s.update(None, t_s + 26.0);
        let still_in_scroll = eng_s.update(None, t_s + 35.5);
        assert_eq!(still_in_scroll.active_mode, Some(LockedMode::Scroll));
        let slept_s = eng_s.update(None, t_s + 35.6);
        assert_eq!(slept_s.phase, GesturePhase::Sleeping);
    }

    #[test]
    fn test_fist_hold_1s_when_unlocked_sleeps_and_shorter_does_not() {
        let mut eng = ModesGestureEngine::new(default_config());
        let t_awake = wake_engine(&mut eng, 0.0);

        let f0 = eng.update(Some(&make_fist(0.5, 0.5, 1.0)), t_awake + 0.1);
        assert_eq!(f0.phase, GesturePhase::Idle);
        assert!(approx_eq(f0.hold_progress, 0.0));

        let f_mid = eng.update(Some(&make_fist(0.5, 0.5, 1.0)), t_awake + 0.6);
        assert_eq!(f_mid.phase, GesturePhase::Idle);
        assert!(approx_eq(f_mid.hold_progress, 0.5));
        assert!(f_mid.status_text.contains("SLEEP"));

        let rel = eng.update(Some(&make_fingers(4, true, 0.5, 0.5, 1.0)), t_awake + 0.9);
        assert_eq!(rel.phase, GesturePhase::Idle);
        assert!(approx_eq(rel.hold_progress, 0.0));

        eng.update(Some(&make_fist(0.5, 0.5, 1.0)), t_awake + 1.0);
        let f_almost = eng.update(Some(&make_fist(0.5, 0.5, 1.0)), t_awake + 1.9);
        assert_eq!(f_almost.phase, GesturePhase::Idle);
        let slept = eng.update(Some(&make_fist(0.5, 0.5, 1.0)), t_awake + 2.0);
        assert_eq!(slept.phase, GesturePhase::Sleeping);
        assert_eq!(slept.active_mode, None);
    }

    #[test]
    fn test_fist_hold_0_3s_in_locked_mode_exits_to_selection_only() {
        for (finger_count, expected_mode) in [
            (1, LockedMode::Scroll),
            (2, LockedMode::Arrows),
            (3, LockedMode::Navigate),
        ] {
            let mut eng = ModesGestureEngine::new(default_config());
            let t_locked = lock_mode(&mut eng, finger_count, 0.0);

            let f0 = eng.update(Some(&make_fist(0.5, 0.5, 1.0)), t_locked + 0.1);
            assert_eq!(f0.active_mode, Some(expected_mode));
            assert_eq!(f0.action_type, ActionType::None);

            let f_short = eng.update(Some(&make_fist(0.5, 0.5, 1.0)), t_locked + 0.3);
            assert_eq!(f_short.active_mode, Some(expected_mode));
            assert_eq!(f_short.action_type, ActionType::None);

            let rel = eng.update(Some(&make_fingers(4, true, 0.5, 0.5, 1.0)), t_locked + 0.6);
            assert_eq!(rel.active_mode, Some(expected_mode));

            eng.update(Some(&make_fist(0.5, 0.5, 1.0)), t_locked + 0.7);
            let f_mid = eng.update(Some(&make_fist(0.5, 0.5, 1.0)), t_locked + 0.9);
            assert_eq!(f_mid.active_mode, Some(expected_mode));
            assert!(f_mid.hold_progress > 0.0);

            let exited = eng.update(Some(&make_fist(0.5, 0.5, 1.0)), t_locked + 1.0);
            assert_eq!(exited.phase, GesturePhase::Idle);
            assert_eq!(exited.mode, AppMode::Enabled);
            assert_eq!(exited.active_mode, None);
            assert_eq!(exited.action_type, ActionType::None);

            for dt in [1.1, 1.5, 2.5] {
                let latched = eng.update(Some(&make_fist(0.5, 0.5, 1.0)), t_locked + dt);
                assert_eq!(latched.phase, GesturePhase::Idle);
                assert_eq!(latched.mode, AppMode::Enabled);
            }

            eng.update(Some(&make_fingers(4, true, 0.5, 0.5, 1.0)), t_locked + 2.8);
            eng.update(Some(&make_fist(0.5, 0.5, 1.0)), t_locked + 2.9);
            let slept = eng.update(Some(&make_fist(0.5, 0.5, 1.0)), t_locked + 3.9);
            assert_eq!(slept.phase, GesturePhase::Sleeping);
        }

        let mut eng_pinch = ModesGestureEngine::new(default_config());
        let t_p = lock_mode(&mut eng_pinch, 1, 0.0);
        for (idx_r, mid_r) in [(0.20, 0.70), (0.70, 0.20)] {
            let hand = make_pinch_hand(idx_r, mid_r, false, 0.5, 0.5, 1.0);
            for dt in [0.1, 0.3, 0.5, 0.7] {
                let act = eng_pinch.update(Some(&hand), t_p + dt);
                assert_eq!(act.active_mode, Some(LockedMode::Scroll));
            }
        }
    }

    #[test]
    fn test_mode_selection_requires_1_0s_hold() {
        let mut engine = ModesGestureEngine::new(default_config());
        let t_awake = wake_engine(&mut engine, 0.0);
        let hand2 = make_fingers(2, true, 0.5, 0.5, 1.0);

        let a0 = engine.update(Some(&hand2), t_awake + 0.1);
        assert_eq!(a0.phase, GesturePhase::Selecting);
        assert_eq!(a0.active_mode, None);
        assert!(approx_eq(a0.hold_progress, 0.0));
        assert_eq!(a0.status_text, "SELECT: 2 fingers 0%");

        let a_half = engine.update(Some(&hand2), t_awake + 0.6);
        assert_eq!(a_half.phase, GesturePhase::Selecting);
        assert!(approx_eq(a_half.hold_progress, 0.5));
        assert_eq!(a_half.status_text, "SELECT: 2 fingers 50%");

        let a_nine = engine.update(Some(&hand2), t_awake + 1.0);
        assert_eq!(a_nine.phase, GesturePhase::Selecting);
        assert!(approx_eq(a_nine.hold_progress, 0.9));

        let hand1 = make_fingers(1, true, 0.5, 0.5, 1.0);
        let a_switch = engine.update(Some(&hand1), t_awake + 1.1);
        assert_eq!(a_switch.phase, GesturePhase::Selecting);
        assert_eq!(a_switch.active_mode, None);
        assert!(approx_eq(a_switch.hold_progress, 0.0));
        assert_eq!(a_switch.status_text, "SELECT: 1 finger 0%");

        let a_not_yet = engine.update(Some(&hand1), t_awake + 2.0);
        assert_eq!(a_not_yet.phase, GesturePhase::Selecting);
        assert_eq!(a_not_yet.active_mode, None);

        let a_locked = engine.update(Some(&hand1), t_awake + 2.1);
        assert_eq!(a_locked.active_mode, Some(LockedMode::Scroll));
        assert_eq!(a_locked.action_type, ActionType::None);
    }

    #[test]
    fn test_each_finger_count_selects_expected_mode() {
        for (finger_count, expected_mode) in [
            (1, LockedMode::Scroll),
            (2, LockedMode::Arrows),
            (3, LockedMode::Navigate),
        ] {
            let mut eng = ModesGestureEngine::new(default_config());
            let t_awake = wake_engine(&mut eng, 0.0);
            let a0 = eng.update(
                Some(&make_fingers(finger_count, true, 0.5, 0.5, 1.0)),
                t_awake + 0.1,
            );
            assert_eq!(a0.phase, GesturePhase::Selecting);
            assert_eq!(a0.active_mode, None);

            let a_lock = eng.update(
                Some(&make_fingers(finger_count, true, 0.5, 0.5, 1.0)),
                t_awake + 1.1,
            );
            assert_eq!(a_lock.active_mode, Some(expected_mode));
            assert_eq!(a_lock.action_type, ActionType::None);
        }
    }

    #[test]
    fn test_zero_and_four_fingers_select_nothing() {
        let mut engine = ModesGestureEngine::new(default_config());
        let t_awake = wake_engine(&mut engine, 0.0);
        let mut t = t_awake + 0.1;
        for pose in [
            make_fingers(4, true, 0.5, 0.5, 1.0),
            make_thumbs_up(0.5, 0.5, 1.0),
        ] {
            for step in [0.0, 0.5, 1.0, 1.5] {
                let act = engine.update(Some(&pose), t + step);
                assert_eq!(act.phase, GesturePhase::Idle);
                assert_eq!(act.active_mode, None);
                assert_eq!(act.action_type, ActionType::None);
            }
            t += 2.0;
        }

        let fist = make_fingers(0, true, 0.5, 0.5, 1.0);
        for step in [0.0, 0.5, 0.9] {
            let act = engine.update(Some(&fist), t + step);
            assert_eq!(act.phase, GesturePhase::Idle);
            assert_eq!(act.active_mode, None);
            assert_eq!(act.action_type, ActionType::None);
        }
        let slept = engine.update(Some(&fist), t + 1.0);
        assert_eq!(slept.phase, GesturePhase::Sleeping);
    }

    #[test]
    fn test_locked_mode_ignores_hand_shape_changes_including_one_finger_middle_on_thumb() {
        let mut eng_scroll = ModesGestureEngine::new(default_config());
        let t_awake = wake_engine(&mut eng_scroll, 0.0);
        let tricky = make_one_finger_middle_on_thumb(0.5, 0.5, 1.0);
        let s0 = eng_scroll.update(Some(&tricky), t_awake + 0.1);
        assert_eq!(s0.phase, GesturePhase::Selecting);
        assert_ne!(s0.phase, GesturePhase::Pinched);
        assert!(!s0.status_text.contains("PINCHED"));

        let s_mid = eng_scroll.update(Some(&tricky), t_awake + 0.6);
        assert_eq!(s_mid.phase, GesturePhase::Selecting);
        assert!(!s_mid.status_text.contains("PINCHED"));

        let s_lock = eng_scroll.update(Some(&tricky), t_awake + 1.1);
        assert_eq!(s_lock.active_mode, Some(LockedMode::Scroll));
        assert_eq!(s_lock.action_type, ActionType::None);
        assert!(!s_lock.status_text.contains("PINCHED"));

        for (finger_count, expected_mode) in [
            (1, LockedMode::Scroll),
            (2, LockedMode::Arrows),
            (3, LockedMode::Navigate),
        ] {
            let mut eng = ModesGestureEngine::new(default_config());
            let mut ts = lock_mode(&mut eng, finger_count, 0.0) + 0.1;
            for pose in [
                make_fingers(1, true, 0.5, 0.5, 1.0),
                make_fingers(2, true, 0.5, 0.5, 1.0),
                make_fingers(3, true, 0.5, 0.5, 1.0),
                make_fingers(4, true, 0.5, 0.5, 1.0),
                make_open_palm(0.5, 0.5, 1.0),
                make_pinch_hand(0.20, 0.70, false, 0.5, 0.5, 1.0),
                make_pinch_hand(0.70, 0.20, false, 0.5, 0.5, 1.0),
                make_one_finger_middle_on_thumb(0.5, 0.5, 1.0),
            ] {
                let act = eng.update(Some(&pose), ts);
                assert_eq!(act.active_mode, Some(expected_mode));
                ts += 0.1;
            }
        }
    }

    #[test]
    fn test_default_only_fist_exits_mode_never_hand_absence() {
        let cfg = AppConfig {
            smoothing_alpha: 1.0,
            ..default_config()
        };
        assert_eq!(cfg.mode_timeout_s, 0.0);
        let mut eng = ModesGestureEngine::new(cfg.clone());
        let t_locked = lock_mode(&mut eng, 1, 0.0);

        for dt in [1.0, 5.0, 9.5] {
            let lost = eng.update(None, t_locked + dt);
            assert_eq!(lost.active_mode, Some(LockedMode::Scroll));
        }

        for (i, count) in [2usize, 3, 2, 3].iter().enumerate() {
            let back = eng.update(
                Some(&make_fingers(*count, true, 0.5, 0.5, 1.0)),
                t_locked + 9.6 + (i as f64) * 0.05,
            );
            assert_eq!(back.active_mode, Some(LockedMode::Scroll));
        }

        let slept = eng.update(None, t_locked + 10.0);
        assert_eq!(slept.phase, GesturePhase::Sleeping);
        assert_eq!(slept.active_mode, None);

        let cfg_no_sleep = AppConfig {
            sleep_after_idle_s: 0.0,
            ..cfg
        };
        let mut eng_ns = ModesGestureEngine::new(cfg_no_sleep);
        let t_ns = lock_mode(&mut eng_ns, 1, 0.0);
        for dt in [1.0, 10.0, 30.0] {
            assert_eq!(
                eng_ns.update(None, t_ns + dt).active_mode,
                Some(LockedMode::Scroll)
            );
        }
        for (i, count) in [2usize, 3, 2, 3].iter().enumerate() {
            assert_eq!(
                eng_ns
                    .update(
                        Some(&make_fingers(*count, true, 0.5, 0.5, 1.0)),
                        t_ns + 30.1 + (i as f64) * 0.4
                    )
                    .active_mode,
                Some(LockedMode::Scroll)
            );
        }
        eng_ns.update(Some(&make_fist(0.5, 0.5, 1.0)), t_ns + 32.0);
        let exited = eng_ns.update(Some(&make_fist(0.5, 0.5, 1.0)), t_ns + 32.3);
        assert_eq!(exited.active_mode, None);
        assert_eq!(exited.phase, GesturePhase::Idle);
    }

    #[test]
    fn test_hand_absence_short_keeps_mode_and_long_exits() {
        let cfg = AppConfig {
            smoothing_alpha: 1.0,
            mode_timeout_s: 3.0,
            ..default_config()
        };

        let mut eng_s = ModesGestureEngine::new(cfg.clone());
        let t_s = lock_mode(&mut eng_s, 1, 0.0);
        let pinched = eng_s.update(
            Some(&make_pinch_hand(0.20, 0.70, false, 0.5, 0.5, 1.0)),
            t_s + 0.1,
        );
        assert_eq!(pinched.phase, GesturePhase::Pinched);
        assert_eq!(pinched.active_mode, Some(LockedMode::Scroll));

        let short_lost = eng_s.update(None, t_s + 0.3);
        assert_eq!(short_lost.active_mode, Some(LockedMode::Scroll));
        assert_eq!(short_lost.phase, GesturePhase::Pinched);

        let med_lost = eng_s.update(None, t_s + 1.6);
        assert_eq!(med_lost.active_mode, Some(LockedMode::Scroll));
        assert_eq!(med_lost.phase, GesturePhase::Idle);

        let long_lost = eng_s.update(None, t_s + 3.2);
        assert_eq!(long_lost.active_mode, None);
        assert_eq!(long_lost.phase, GesturePhase::Idle);

        let mut eng_a = ModesGestureEngine::new(cfg);
        let t_a = lock_mode(&mut eng_a, 2, 0.0);
        let t_armed = arm_bunch_clutch(&mut eng_a, 0.5, 0.5, t_a + 0.1);
        let med_a = eng_a.update(None, t_armed + 1.5);
        assert_eq!(med_a.active_mode, Some(LockedMode::Arrows));
        assert_eq!(med_a.action_type, ActionType::None);
        assert_eq!(med_a.anchor_x, None);

        let back_a = eng_a.update(Some(&make_bunch(0.8, 0.5, 0.40, 1.0)), t_armed + 1.6);
        assert_eq!(back_a.active_mode, Some(LockedMode::Arrows));
        assert_eq!(back_a.action_type, ActionType::None);

        let long_a = eng_a.update(None, t_armed + 4.7);
        assert_eq!(long_a.active_mode, None);
        assert_eq!(long_a.phase, GesturePhase::Idle);
    }

    #[test]
    fn test_arrows_bunch_hold_drag_each_direction_and_release_once() {
        let cases = [
            (0.10, 0.00, KeyName::Right),
            (-0.10, 0.00, KeyName::Left),
            (0.00, 0.10, KeyName::Down),
            (0.00, -0.10, KeyName::Up),
            (0.12, 0.09, KeyName::Right),
            (0.09, -0.12, KeyName::Up),
            (-0.12, -0.09, KeyName::Left),
            (-0.09, 0.12, KeyName::Down),
        ];

        for (dx, dy, expected_key) in cases {
            let cfg = AppConfig {
                smoothing_alpha: 1.0,
                flip_horizontal: true,
                ..default_config()
            };
            let mut eng = ModesGestureEngine::new(cfg);
            let t_locked = lock_mode(&mut eng, 2, 0.0);

            let h0 = eng.update(Some(&make_bunch(0.5, 0.5, 0.12, 1.0)), t_locked + 0.1);
            assert!(h0.status_text.contains("HOLD"));
            assert_eq!(h0.anchor_x, None);
            let h_mid = eng.update(Some(&make_bunch(0.5, 0.5, 0.12, 1.0)), t_locked + 0.6);
            assert!(approx_eq(h_mid.hold_progress, 0.5));
            assert_eq!(h_mid.anchor_x, None);

            let armed = eng.update(Some(&make_bunch(0.5, 0.5, 0.12, 1.0)), t_locked + 1.1);
            assert!(armed.status_text.contains("ARMED"));
            assert!(approx_eq(armed.anchor_x.unwrap(), 0.5));
            assert!(approx_eq(armed.anchor_y.unwrap(), 0.5));
            assert_eq!(armed.action_type, ActionType::None);

            let drag = eng.update(
                Some(&make_bunch(0.5 + dx, 0.5 + dy, 0.12, 1.0)),
                t_locked + 1.2,
            );
            assert_eq!(drag.action_type, ActionType::None);
            let expected_preview = format!("ARMED -> {}", expected_key.upper_str());
            assert!(drag.status_text.contains(&expected_preview));

            let unb1 = eng.update(
                Some(&make_bunch(0.5 + dx, 0.5 + dy, 0.40, 1.0)),
                t_locked + 1.3,
            );
            assert_eq!(unb1.action_type, ActionType::None);

            let unb2 = eng.update(
                Some(&make_bunch(0.5 + dx, 0.5 + dy, 0.40, 1.0)),
                t_locked + 1.4,
            );
            assert_eq!(unb2.action_type, ActionType::KeyPress);
            assert_eq!(unb2.key_name, Some(expected_key));
            assert_eq!(unb2.anchor_x, None);

            let after = eng.update(Some(&make_fingers(4, true, 0.5, 0.5, 1.0)), t_locked + 1.5);
            assert_eq!(after.action_type, ActionType::None);
            assert!(after.status_text.contains("WAIT"));
        }
    }

    #[test]
    fn test_arrows_thumb_pinch_hold_drag_release() {
        for pair in ["index", "middle"] {
            let cfg = AppConfig {
                smoothing_alpha: 1.0,
                flip_horizontal: true,
                ..default_config()
            };
            let mut eng = ModesGestureEngine::new(cfg);
            let t = lock_mode(&mut eng, 2, 0.0);

            let make_hand = |ratio: f64, cx: f64| {
                if pair == "index" {
                    make_pinch_hand(ratio, 0.8, false, cx, 0.5, 1.0)
                } else {
                    make_pinch_hand(0.8, ratio, false, cx, 0.5, 1.0)
                }
            };

            let h0 = eng.update(Some(&make_hand(0.06, 0.5)), t + 0.1);
            assert!(h0.status_text.contains("HOLD"));
            let armed = eng.update(Some(&make_hand(0.06, 0.5)), t + 1.2);
            assert!(armed.status_text.contains("ARMED"));

            let drag = eng.update(Some(&make_hand(0.40, 0.62)), t + 1.3);
            assert_eq!(drag.action_type, ActionType::None);
            assert!(drag.status_text.contains("ARMED -> RIGHT"));

            eng.update(Some(&make_hand(0.8, 0.62)), t + 1.4);
            let fired = eng.update(Some(&make_hand(0.8, 0.62)), t + 1.5);
            assert_eq!(fired.action_type, ActionType::KeyPress);
            assert_eq!(fired.key_name, Some(KeyName::Right));

            eng.update(Some(&make_fist(0.5, 0.5, 1.0)), t + 2.0);
            let exited = eng.update(Some(&make_fist(0.5, 0.5, 1.0)), t + 2.4);
            assert_eq!(exited.active_mode, None);
        }
    }

    #[test]
    fn test_arrows_short_drag_cancels_mirror_and_other_poses_ignored() {
        let cfg = AppConfig {
            smoothing_alpha: 1.0,
            flip_horizontal: true,
            ..default_config()
        };
        let mut eng = ModesGestureEngine::new(cfg);
        let t_locked = lock_mode(&mut eng, 2, 0.0);
        let t_armed = arm_bunch_clutch(&mut eng, 0.5, 0.5, t_locked + 0.1);

        let short_drag = eng.update(Some(&make_bunch(0.56, 0.5, 0.12, 1.0)), t_armed + 0.1);
        assert_eq!(short_drag.action_type, ActionType::None);
        assert!(short_drag.status_text.contains("CANCEL"));
        let u1 = eng.update(Some(&make_bunch(0.56, 0.5, 0.40, 1.0)), t_armed + 0.2);
        let u2 = eng.update(Some(&make_bunch(0.56, 0.5, 0.40, 1.0)), t_armed + 0.3);
        assert_eq!(u1.action_type, ActionType::None);
        assert_eq!(u2.action_type, ActionType::None);

        let cfg_no_flip = AppConfig {
            smoothing_alpha: 1.0,
            flip_horizontal: false,
            ..default_config()
        };
        let mut eng_nf = ModesGestureEngine::new(cfg_no_flip);
        let t_nf = lock_mode(&mut eng_nf, 2, 0.0);
        let t_nf_arm = arm_bunch_clutch(&mut eng_nf, 0.5, 0.5, t_nf + 0.1);
        eng_nf.update(Some(&make_bunch(0.38, 0.5, 0.12, 1.0)), t_nf_arm + 0.1);
        eng_nf.update(Some(&make_bunch(0.38, 0.5, 0.40, 1.0)), t_nf_arm + 0.2);
        let fired_right = eng_nf.update(Some(&make_bunch(0.38, 0.5, 0.40, 1.0)), t_nf_arm + 0.3);
        assert_eq!(fired_right.action_type, ActionType::KeyPress);
        assert_eq!(fired_right.key_name, Some(KeyName::Right));

        let cfg_ema = AppConfig {
            smoothing_alpha: 0.35,
            flip_horizontal: true,
            ..default_config()
        };
        let mut eng_ema = ModesGestureEngine::new(cfg_ema);
        let t_ema = lock_mode(&mut eng_ema, 2, 0.0);
        let t_ema_arm = arm_bunch_clutch(&mut eng_ema, 0.5, 0.5, t_ema + 0.1);
        // Landmarks are smoothed before the engine, so the clutch adds no EMA:
        // a quick one-frame drag still counts.
        let quick = eng_ema.update(Some(&make_bunch(0.62, 0.5, 0.12, 1.0)), t_ema_arm + 0.1);
        assert!(quick.status_text.contains("RIGHT"), "{}", quick.status_text);
        eng_ema.update(Some(&make_bunch(0.62, 0.5, 0.40, 1.0)), t_ema_arm + 0.2);
        let rel_quick = eng_ema.update(Some(&make_bunch(0.62, 0.5, 0.40, 1.0)), t_ema_arm + 0.3);
        assert_eq!(rel_quick.key_name, Some(KeyName::Right));

        let mut ts = t_armed + 0.4;
        for pose in [
            make_fingers(1, true, 0.5, 0.5, 1.0),
            make_fingers(2, true, 0.7, 0.5, 1.0),
            make_fingers(3, true, 0.5, 0.5, 1.0),
            make_fingers(4, true, 0.5, 0.5, 1.0),
            make_pinch_hand(0.20, 0.70, false, 0.5, 0.5, 1.0),
        ] {
            let act = eng.update(Some(&pose), ts);
            assert_eq!(act.action_type, ActionType::None);
            ts += 0.1;
        }
    }

    #[test]
    fn test_navigate_bunch_drag_left_right_release_and_vertical_cancel() {
        let cfg = AppConfig {
            smoothing_alpha: 1.0,
            flip_horizontal: true,
            ..default_config()
        };
        let mut eng = ModesGestureEngine::new(cfg);
        let t_locked = lock_mode(&mut eng, 3, 0.0);

        let t1 = arm_bunch_clutch(&mut eng, 0.5, 0.5, t_locked + 0.1);
        let drag_l = eng.update(Some(&make_bunch(0.38, 0.5, 0.12, 1.0)), t1 + 0.1);
        assert!(drag_l.status_text.contains("BACK"));
        assert_eq!(
            eng.update(Some(&make_bunch(0.38, 0.5, 0.40, 1.0)), t1 + 0.2)
                .action_type,
            ActionType::None
        );
        let back = eng.update(Some(&make_bunch(0.38, 0.5, 0.40, 1.0)), t1 + 0.3);
        assert_eq!(back.action_type, ActionType::SwipeBack);
        assert_eq!(back.active_mode, Some(LockedMode::Navigate));

        let mut t2 = arm_bunch_clutch(&mut eng, 0.5, 0.5, t1 + 0.4);
        let drag_r = eng.update(Some(&make_bunch(0.62, 0.5, 0.12, 1.0)), t2 + 0.1);
        assert!(drag_r.status_text.contains("FWD"));
        assert_eq!(
            eng.update(Some(&make_bunch(0.62, 0.5, 0.40, 1.0)), t2 + 0.2)
                .action_type,
            ActionType::None
        );
        let fwd = eng.update(Some(&make_bunch(0.62, 0.5, 0.40, 1.0)), t2 + 0.3);
        assert_eq!(fwd.action_type, ActionType::SwipeForward);
        assert_eq!(fwd.active_mode, Some(LockedMode::Navigate));

        for (dx, dy) in [(0.0, -0.15), (0.0, 0.15), (0.06, 0.0)] {
            let t_v = arm_bunch_clutch(&mut eng, 0.5, 0.5, t2 + 0.5);
            let d = eng.update(Some(&make_bunch(0.5 + dx, 0.5 + dy, 0.12, 1.0)), t_v + 0.1);
            assert!(d.status_text.contains("CANCEL"));
            eng.update(Some(&make_bunch(0.5 + dx, 0.5 + dy, 0.40, 1.0)), t_v + 0.2);
            let rel = eng.update(Some(&make_bunch(0.5 + dx, 0.5 + dy, 0.40, 1.0)), t_v + 0.3);
            assert_eq!(rel.action_type, ActionType::None);
            t2 = t_v;
        }

        let cfg_nf = AppConfig {
            smoothing_alpha: 1.0,
            flip_horizontal: false,
            ..default_config()
        };
        let mut eng_nf = ModesGestureEngine::new(cfg_nf);
        let t_nf = lock_mode(&mut eng_nf, 3, 0.0);
        let t_nf_arm = arm_bunch_clutch(&mut eng_nf, 0.5, 0.5, t_nf + 0.1);
        eng_nf.update(Some(&make_bunch(0.62, 0.5, 0.12, 1.0)), t_nf_arm + 0.1);
        eng_nf.update(Some(&make_bunch(0.62, 0.5, 0.40, 1.0)), t_nf_arm + 0.2);
        let nf_back = eng_nf.update(Some(&make_bunch(0.62, 0.5, 0.40, 1.0)), t_nf_arm + 0.3);
        assert_eq!(nf_back.action_type, ActionType::SwipeBack);

        eng.update(Some(&make_fingers(3, true, 0.7, 0.5, 1.0)), t2 + 1.0);
        let no_swipe = eng.update(Some(&make_fingers(3, true, 0.3, 0.5, 1.0)), t2 + 1.15);
        assert_eq!(no_swipe.action_type, ActionType::None);
    }

    /// Two-finger pose (index + middle out) with the two fingertips `gap` apart in x.
    fn two_finger_gap(gap: f64) -> [Landmark; 21] {
        let mut lm = make_v_sign(0.5, 0.5, 1.0);
        let center = 0.5 - 0.04;
        lm[8].x = center - gap / 2.0;
        lm[12].x = center + gap / 2.0;
        lm
    }

    #[test]
    fn test_navigate_esc_touch_then_spread_fires_once() {
        let mut eng = ModesGestureEngine::new(default_config());
        let t = lock_mode(&mut eng, 3, 0.0) + 0.1;

        let touch = eng.update(Some(&two_finger_gap(0.02)), t);
        assert_eq!(touch.action_type, ActionType::None);
        assert!(touch.status_text.contains("ESC: SPREAD"));
        let mid = eng.update(Some(&two_finger_gap(0.06)), t + 0.1);
        assert_eq!(mid.action_type, ActionType::None);

        let esc = eng.update(Some(&two_finger_gap(0.12)), t + 0.2);
        assert_eq!(esc.action_type, ActionType::KeyPress);
        assert_eq!(esc.key_name, Some(KeyName::Esc));
        assert_eq!(esc.active_mode, Some(LockedMode::Navigate));

        // Holding the V open does not repeat Esc.
        for k in 1..6 {
            let a = eng.update(Some(&two_finger_gap(0.12)), t + 0.2 + 0.1 * k as f64);
            assert_eq!(a.action_type, ActionType::None);
        }

        // A new touch arms Esc again.
        eng.update(Some(&two_finger_gap(0.02)), t + 1.0);
        let esc2 = eng.update(Some(&two_finger_gap(0.12)), t + 1.1);
        assert_eq!(esc2.key_name, Some(KeyName::Esc));
    }

    #[test]
    fn test_navigate_esc_needs_spread_within_window_and_two_finger_pose() {
        let mut eng = ModesGestureEngine::new(default_config());
        let t = lock_mode(&mut eng, 3, 0.0) + 0.1;

        // Spread after the window ends: no Esc.
        eng.update(Some(&two_finger_gap(0.02)), t);
        eng.update(Some(&two_finger_gap(0.06)), t + 1.0);
        let late = eng.update(Some(&two_finger_gap(0.12)), t + 1.6);
        assert_eq!(late.action_type, ActionType::None);

        // Open palm with index and middle together, then spread: no Esc.
        for (k, gap) in [0.02, 0.06, 0.12, 0.12].into_iter().enumerate() {
            let mut palm = make_open_palm(0.5, 0.5, 1.0);
            palm[8].x = 0.46 - gap / 2.0;
            palm[12].x = 0.46 + gap / 2.0;
            let a = eng.update(Some(&palm), t + 2.0 + 0.1 * k as f64);
            assert_ne!(a.key_name, Some(KeyName::Esc));
        }

        // V sign that never touched: no Esc.
        for k in 0..5 {
            let a = eng.update(Some(&two_finger_gap(0.12)), t + 3.0 + 0.1 * k as f64);
            assert_eq!(a.action_type, ActionType::None);
        }
    }

    #[test]
    fn test_navigate_thumb_pinch_drag_uses_horizontal_part_only() {
        let cfg = AppConfig {
            smoothing_alpha: 1.0,
            flip_horizontal: true,
            ..default_config()
        };
        let mut eng = ModesGestureEngine::new(cfg);
        let mut t = lock_mode(&mut eng, 3, 0.0) + 0.1;

        // Thumb-index pinch arms the clutch, like ARROWS.
        let pinch = |x: f64, y: f64| make_pinch_hand(0.20, 0.80, true, x, y, 1.0);
        eng.update(Some(&pinch(0.5, 0.5)), t);
        let armed = eng.update(Some(&pinch(0.5, 0.5)), t + 1.1);
        assert!(armed.status_text.contains("ARMED"), "{}", armed.status_text);

        // Mostly vertical but 0.12 to the left still counts as Back.
        let drag = eng.update(Some(&pinch(0.38, 0.65)), t + 1.2);
        assert!(drag.status_text.contains("BACK"), "{}", drag.status_text);
        let open = make_pinch_hand(0.80, 0.80, true, 0.38, 0.65, 1.0);
        eng.update(Some(&open), t + 1.3);
        let back = eng.update(Some(&open), t + 1.4);
        assert_eq!(back.action_type, ActionType::SwipeBack);

        t += 2.0;
        eng.update(Some(&pinch(0.5, 0.5)), t);
        eng.update(Some(&pinch(0.5, 0.5)), t + 1.1);
        eng.update(Some(&pinch(0.62, 0.40)), t + 1.2);
        let open = make_pinch_hand(0.80, 0.80, true, 0.62, 0.40, 1.0);
        eng.update(Some(&open), t + 1.3);
        let fwd = eng.update(Some(&open), t + 1.4);
        assert_eq!(fwd.action_type, ActionType::SwipeForward);
    }

    #[test]
    fn test_navigate_thumb_pinch_turning_into_bunch_never_fires_esc() {
        let mut eng = ModesGestureEngine::new(default_config());
        let t_locked = lock_mode(&mut eng, 3, 0.0);

        let pinch = make_pinch_hand(0.25, 0.80, true, 0.5, 0.5, 1.0);
        let a0 = eng.update(Some(&pinch), t_locked + 0.1);
        assert_eq!(a0.action_type, ActionType::None);
        let a1 = eng.update(Some(&pinch), t_locked + 0.3);
        assert_eq!(a1.action_type, ActionType::None);

        let bunch = make_bunch(0.5, 0.5, 0.12, 1.0);
        for dt in [0.35, 0.45, 0.65, 1.0, 1.35] {
            let b = eng.update(Some(&bunch), t_locked + dt);
            assert_eq!(b.action_type, ActionType::None);
            assert_ne!(b.key_name, Some(KeyName::Esc));
        }

        let u1 = eng.update(Some(&make_bunch(0.5, 0.5, 0.40, 1.0)), t_locked + 1.45);
        let u2 = eng.update(Some(&make_bunch(0.5, 0.5, 0.40, 1.0)), t_locked + 1.55);
        assert_eq!(u1.action_type, ActionType::None);
        assert_ne!(u1.key_name, Some(KeyName::Esc));
        assert_eq!(u2.action_type, ActionType::None);
        assert_ne!(u2.key_name, Some(KeyName::Esc));
    }

    #[test]
    fn test_short_fist_misread_does_not_reset_exit_or_sleep_hold() {
        let open = make_fingers(3, true, 0.5, 0.5, 1.0);
        let fist = make_fist(0.5, 0.5, 1.0);

        // Locked mode: fist 0.0-0.1, misread for 0.1 s, fist again: exits at 0.3 s.
        let mut eng = ModesGestureEngine::new(default_config());
        let t = lock_mode(&mut eng, 1, 0.0) + 0.1;
        eng.update(Some(&fist), t);
        eng.update(Some(&fist), t + 0.1);
        let misread = eng.update(Some(&open), t + 0.2);
        assert_eq!(misread.active_mode, Some(LockedMode::Scroll));
        assert!(
            misread.status_text.contains("EXIT"),
            "{}",
            misread.status_text
        );
        let exited = eng.update(Some(&fist), t + 0.3);
        assert_eq!(exited.active_mode, None);
        assert_eq!(exited.phase, GesturePhase::Idle);

        // Keeping the fist after the exit stays latched through a misread: no sleep.
        let mut ts = t + 0.3;
        for k in 1..=20 {
            ts = t + 0.3 + 0.1 * k as f64;
            let pose = if k % 4 == 0 { &open } else { &fist };
            let a = eng.update(Some(pose), ts);
            assert_ne!(a.phase, GesturePhase::Sleeping, "slept at {ts}");
        }

        // Unlocked: open hand for longer than the grace, then fist with misreads sleeps in 1 s.
        eng.update(Some(&open), ts + 0.3);
        let t2 = ts + 0.6;
        let mut slept_at = None;
        for k in 0..=12 {
            let tk = t2 + 0.1 * k as f64;
            let pose = if k % 3 == 2 { &open } else { &fist };
            if eng.update(Some(pose), tk).phase == GesturePhase::Sleeping {
                slept_at = Some(tk - t2);
                break;
            }
        }
        let slept_at = slept_at.expect("fist with short misreads must sleep");
        assert!((1.0..=1.15).contains(&slept_at), "slept after {slept_at}");
    }

    #[test]
    fn test_fist_grace_frame_never_completes_hold_or_scrolls() {
        let cfg = AppConfig {
            smoothing_alpha: 1.0,
            ..default_config()
        };
        let fist = make_fist(0.5, 0.5, 1.0);
        let mut eng = ModesGestureEngine::new(cfg);
        let t = lock_mode(&mut eng, 1, 0.0) + 0.1;
        eng.update(Some(&fist), t);
        eng.update(Some(&fist), t + 0.25);

        // Misread frames that look like an index pinch then a pull, inside the grace,
        // past the 0.3 s exit time: no exit, no scroll.
        for (k, idx_ratio) in [(1, 0.20), (2, 0.65)] {
            let pinch = make_pinch_hand(idx_ratio, 0.80, false, 0.5, 0.5, 1.0);
            let a = eng.update(Some(&pinch), t + 0.25 + 0.05 * k as f64);
            assert_eq!(a.action_type, ActionType::None);
            assert_eq!(a.active_mode, Some(LockedMode::Scroll));
            assert!(a.status_text.contains("EXIT"), "{}", a.status_text);
        }
        let exited = eng.update(Some(&fist), t + 0.4);
        assert_eq!(exited.active_mode, None);

        // Unlocked sleep hold: a misread at the 1 s mark does not sleep; the next fist does.
        let open = make_fingers(3, true, 0.5, 0.5, 1.0);
        let t2 = t + 1.0;
        eng.update(Some(&open), t2);
        eng.update(Some(&fist), t2 + 0.5);
        eng.update(Some(&fist), t2 + 1.4);
        let misread = eng.update(Some(&open), t2 + 1.55);
        assert_ne!(misread.phase, GesturePhase::Sleeping);
        let slept = eng.update(Some(&fist), t2 + 1.6);
        assert_eq!(slept.phase, GesturePhase::Sleeping);
    }

    #[test]
    fn test_navigate_esc_cancelled_by_leaving_two_finger_pose() {
        let mut eng = ModesGestureEngine::new(default_config());
        let t = lock_mode(&mut eng, 3, 0.0) + 0.1;
        eng.update(Some(&two_finger_gap(0.02)), t);
        let left = eng.update(Some(&make_open_palm(0.5, 0.5, 1.0)), t + 0.2);
        assert!(left.status_text.contains("WAIT"), "{}", left.status_text);
        let v = eng.update(Some(&two_finger_gap(0.12)), t + 0.4);
        assert_eq!(v.action_type, ActionType::None);

        // Re-touch refreshes the window: touch, touch 1.0 s later, spread 1.0 s after that.
        eng.update(Some(&two_finger_gap(0.02)), t + 1.0);
        eng.update(Some(&two_finger_gap(0.02)), t + 2.0);
        let esc = eng.update(Some(&two_finger_gap(0.12)), t + 3.0);
        assert_eq!(esc.key_name, Some(KeyName::Esc));

        // Exact window boundary still fires.
        eng.update(Some(&two_finger_gap(0.02)), t + 4.1);
        let edge = eng.update(Some(&two_finger_gap(0.12)), t + 5.6);
        assert_eq!(edge.key_name, Some(KeyName::Esc));
    }

    #[test]
    fn test_navigate_middle_finger_pinch_drag() {
        let cfg = AppConfig {
            smoothing_alpha: 1.0,
            flip_horizontal: true,
            ..default_config()
        };
        let mut eng = ModesGestureEngine::new(cfg);
        let t = lock_mode(&mut eng, 3, 0.0) + 0.1;
        let pinch = |x: f64| make_pinch_hand(0.80, 0.20, true, x, 0.5, 1.0);
        eng.update(Some(&pinch(0.5)), t);
        eng.update(Some(&pinch(0.5)), t + 1.1);
        eng.update(Some(&pinch(0.62)), t + 1.2);
        let open = make_pinch_hand(0.80, 0.80, true, 0.62, 0.5, 1.0);
        eng.update(Some(&open), t + 1.3);
        let fwd = eng.update(Some(&open), t + 1.4);
        assert_eq!(fwd.action_type, ActionType::SwipeForward);
    }

    #[test]
    fn test_armed_clutch_released_by_fist_like_pose_presses_key_then_fist_exits() {
        let cfg = AppConfig {
            flip_horizontal: true,
            ..default_config()
        };
        let mut eng = ModesGestureEngine::new(cfg);
        let t = lock_mode(&mut eng, 2, 0.0) + 0.1;
        let pinch = |x: f64| make_pinch_hand(0.20, 0.80, false, x, 0.5, 1.0);
        eng.update(Some(&pinch(0.5)), t);
        eng.update(Some(&pinch(0.5)), t + 1.1);
        let drag = eng.update(Some(&pinch(0.38)), t + 1.2);
        assert!(drag.status_text.contains("LEFT"), "{}", drag.status_text);

        // Thumb lifts, other fingers stay curled: reads as a fist. The drag must fire.
        let fist = make_fist(0.38, 0.5, 1.0);
        let a1 = eng.update(Some(&fist), t + 1.25);
        assert_eq!(a1.active_mode, Some(LockedMode::Arrows));
        let a2 = eng.update(Some(&fist), t + 1.3);
        assert_eq!(a2.key_name, Some(KeyName::Left), "{}", a2.status_text);

        // Holding the fist afterwards still exits the mode.
        let mut exited = false;
        for k in 1..=8 {
            if eng
                .update(Some(&fist), t + 1.3 + 0.05 * k as f64)
                .active_mode
                .is_none()
            {
                exited = true;
                break;
            }
        }
        assert!(exited);
    }

    #[test]
    fn test_fist_grace_does_not_reset_a_bunch_clutch() {
        let mut eng = ModesGestureEngine::new(default_config());
        let t = lock_mode(&mut eng, 3, 0.0) + 0.1;
        eng.update(Some(&make_fist(0.5, 0.5, 1.0)), t);
        let bunch = make_bunch(0.5, 0.5, 0.12, 1.0);
        eng.update(Some(&bunch), t + 0.05);
        let held = eng.update(Some(&bunch), t + 0.15);
        assert!(held.status_text.contains("HOLD"), "{}", held.status_text);
        assert!(held.hold_progress > 0.05, "{}", held.hold_progress);
    }

    #[test]
    fn test_one_frame_hand_drop_keeps_exit_fist_latched() {
        let fist = make_fist(0.5, 0.5, 1.0);
        let mut eng = ModesGestureEngine::new(default_config());
        let t = lock_mode(&mut eng, 1, 0.0) + 0.1;
        eng.update(Some(&fist), t);
        let exited = eng.update(Some(&fist), t + 0.3);
        assert_eq!(exited.active_mode, None);
        eng.update(None, t + 0.35);
        for k in 1..=20 {
            let a = eng.update(Some(&fist), t + 0.35 + 0.1 * k as f64);
            assert_ne!(a.phase, GesturePhase::Sleeping, "slept at step {k}");
        }
    }

    #[test]
    fn test_scroll_mode_delegates_to_pinch_engine() {
        let cfg = AppConfig {
            smoothing_alpha: 1.0,
            ..default_config()
        };
        let mut eng = ModesGestureEngine::new(cfg);
        let t_locked = lock_mode(&mut eng, 1, 0.0);

        let p_down = eng.update(
            Some(&make_pinch_hand(0.20, 0.70, false, 0.5, 0.5, 1.0)),
            t_locked + 0.1,
        );
        assert_eq!(p_down.active_mode, Some(LockedMode::Scroll));
        assert_eq!(p_down.phase, GesturePhase::Pinched);
        assert_eq!(p_down.locked_direction, Some(-1));

        let s_down = eng.update(
            Some(&make_pinch_hand(0.65, 0.70, false, 0.5, 0.5, 1.0)),
            t_locked + 0.2,
        );
        assert_eq!(s_down.active_mode, Some(LockedMode::Scroll));
        assert_eq!(s_down.phase, GesturePhase::Scrolling);
        assert_eq!(s_down.action_type, ActionType::Scroll);
        assert!(s_down.scroll_delta < 0.0);

        let s_stop = eng.update(
            Some(&make_pinch_hand(0.30, 0.70, false, 0.5, 0.5, 1.0)),
            t_locked + 0.3,
        );
        assert_eq!(s_stop.phase, GesturePhase::Scrolling);
        assert_eq!(s_stop.scroll_speed, 0.0);
        assert_eq!(s_stop.scroll_delta, 0.0);

        let p_up = eng.update(
            Some(&make_pinch_hand(0.55, 0.20, false, 0.5, 0.5, 1.0)),
            t_locked + 0.4,
        );
        assert_eq!(p_up.active_mode, Some(LockedMode::Scroll));
        assert_eq!(p_up.phase, GesturePhase::Pinched);
        assert_eq!(p_up.locked_direction, Some(1));

        let s_up = eng.update(
            Some(&make_pinch_hand(0.70, 0.65, false, 0.5, 0.5, 1.0)),
            t_locked + 0.5,
        );
        assert_eq!(s_up.active_mode, Some(LockedMode::Scroll));
        assert_eq!(s_up.phase, GesturePhase::Scrolling);
        assert_eq!(s_up.action_type, ActionType::Scroll);
        assert!(s_up.scroll_delta > 0.0);
        assert_eq!(s_up.mode, AppMode::Enabled);
    }
}
