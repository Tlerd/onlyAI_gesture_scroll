use std::fmt;

/// Normalized 3D hand landmark in [0.0, 1.0] image coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landmark {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Landmark {
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }
}

/// Global application active mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppMode {
    Enabled,
    Disabled,
}

impl AppMode {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Enabled => "ENABLED",
            Self::Disabled => "DISABLED",
        }
    }
}

/// Detailed gesture state machine phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GesturePhase {
    Idle,
    Pinched,
    Scrolling,
    Paused,
    HoldingPalm,
    Disabled,
    Selecting,
    Active,
    Sleeping,
}

impl GesturePhase {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Idle => "IDLE",
            Self::Pinched => "PINCHED",
            Self::Scrolling => "SCROLLING",
            Self::Paused => "PAUSED",
            Self::HoldingPalm => "HOLDING_PALM",
            Self::Disabled => "DISABLED",
            Self::Selecting => "SELECTING",
            Self::Active => "ACTIVE",
            Self::Sleeping => "SLEEPING",
        }
    }
}

/// Locked sub-mode within the modes gesture engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockedMode {
    Scroll,
    Arrows,
    Navigate,
}

impl LockedMode {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Scroll => "SCROLL",
            Self::Arrows => "ARROWS",
            Self::Navigate => "NAVIGATE",
        }
    }
}

/// Output action emitted by the gesture state machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionType {
    None,
    Scroll,
    SwipeBack,
    SwipeForward,
    ToggleEnabled,
    KeyPress,
}

/// Logical key names emitted by gesture engines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyName {
    Left,
    Right,
    Up,
    Down,
    Esc,
}

impl KeyName {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Up => "up",
            Self::Down => "down",
            Self::Esc => "esc",
        }
    }

    pub const fn upper_str(self) -> &'static str {
        match self {
            Self::Left => "LEFT",
            Self::Right => "RIGHT",
            Self::Up => "UP",
            Self::Down => "DOWN",
            Self::Esc => "ESC",
        }
    }
}

impl fmt::Display for KeyName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Result of processing a single frame through a gesture engine.
#[derive(Clone, Debug, PartialEq)]
pub struct GestureAction {
    pub action_type: ActionType,
    pub scroll_delta: f64,
    pub phase: GesturePhase,
    pub mode: AppMode,
    pub anchor_y: Option<f64>,
    pub hold_progress: f64,
    pub status_text: String,
    pub locked_direction: Option<i8>,
    pub scroll_speed: f64,
    pub key_name: Option<KeyName>,
    pub active_mode: Option<LockedMode>,
    pub anchor_x: Option<f64>,
}

impl Default for GestureAction {
    fn default() -> Self {
        Self {
            action_type: ActionType::None,
            scroll_delta: 0.0,
            phase: GesturePhase::Idle,
            mode: AppMode::Enabled,
            anchor_y: None,
            hold_progress: 0.0,
            status_text: String::new(),
            locked_direction: None,
            scroll_speed: 0.0,
            key_name: None,
            active_mode: None,
            anchor_x: None,
        }
    }
}

/// Common interface for gesture state machine engines.
pub trait GestureEngine {
    fn update(&mut self, landmarks: Option<&[Landmark]>, timestamp_s: f64) -> GestureAction;
    fn reset(&mut self);
}
