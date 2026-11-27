use std::mem::size_of;

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP, MOUSEEVENTF_WHEEL,
    MOUSEINPUT, SendInput, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_MENU, VK_RIGHT, VK_UP,
};

use crate::types::KeyName;

pub const WHEEL_DELTA: i32 = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavigateDirection {
    Back,
    Forward,
}

/// Abstract OS input injector for scrolling, browser navigation, and key presses.
pub trait InputController {
    fn scroll(&mut self, delta: f64);
    fn navigate(&mut self, direction: NavigateDirection);
    fn press_key(&mut self, key: KeyName);
}

/// Low-level sink for Win32 `INPUT` batches, enabling hardware-free unit tests.
pub trait InputSink {
    fn send(&mut self, inputs: &[INPUT]);
}

/// Production `SendInput` sink backed by Win32 user32.
#[derive(Default)]
pub struct Win32SendInputSink;

impl InputSink for Win32SendInputSink {
    fn send(&mut self, inputs: &[INPUT]) {
        if inputs.is_empty() {
            return;
        }
        // SAFETY: `inputs` is a valid slice of initialized Win32 `INPUT` structs
        // and `size_of::<INPUT>()` matches the exact x64/x86 struct stride.
        unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                size_of::<INPUT>() as i32,
            );
        }
    }
}

fn key_vk(key: KeyName) -> u16 {
    match key {
        KeyName::Left => VK_LEFT,
        KeyName::Right => VK_RIGHT,
        KeyName::Up => VK_UP,
        KeyName::Down => VK_DOWN,
        KeyName::Esc => VK_ESCAPE,
    }
}

fn make_key_input(vk_code: u16, key_up: bool) -> INPUT {
    let flags = if key_up { KEYEVENTF_KEYUP } else { 0 };
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk_code,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn make_wheel_input(mouse_data: u32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: mouse_data,
                dwFlags: MOUSEEVENTF_WHEEL,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

/// Windows `SendInput`-based controller avoiding fail-safe screen corners.
pub struct WindowsSendInputController<S: InputSink = Win32SendInputSink> {
    sink: S,
    scroll_accumulator: f64,
}

impl WindowsSendInputController<Win32SendInputSink> {
    pub fn new() -> Self {
        Self::with_sink(Win32SendInputSink)
    }
}

impl Default for WindowsSendInputController<Win32SendInputSink> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S: InputSink> WindowsSendInputController<S> {
    pub fn with_sink(sink: S) -> Self {
        Self {
            sink,
            scroll_accumulator: 0.0,
        }
    }

    pub fn sink(&self) -> &S {
        &self.sink
    }
}

impl<S: InputSink> InputController for WindowsSendInputController<S> {
    fn scroll(&mut self, delta: f64) {
        self.scroll_accumulator += delta * f64::from(WHEEL_DELTA);
        let wheel_units = self.scroll_accumulator as i32;
        if wheel_units == 0 {
            return;
        }
        self.scroll_accumulator -= f64::from(wheel_units);
        let event = make_wheel_input(wheel_units as u32);
        self.sink.send(&[event]);
    }

    fn navigate(&mut self, direction: NavigateDirection) {
        let vk_dir = match direction {
            NavigateDirection::Back => VK_LEFT,
            NavigateDirection::Forward => VK_RIGHT,
        };
        let events = [
            make_key_input(VK_MENU, false),
            make_key_input(vk_dir, false),
            make_key_input(vk_dir, true),
            make_key_input(VK_MENU, true),
        ];
        self.sink.send(&events);
    }

    fn press_key(&mut self, key: KeyName) {
        let vk_code = key_vk(key);
        let events = [
            make_key_input(vk_code, false),
            make_key_input(vk_code, true),
        ];
        self.sink.send(&events);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{AppConfig, default_config};
    use crate::pinch::PinchGestureEngine;
    use crate::test_helpers::make_pinch_hand;

    #[derive(Default)]
    struct MockSink {
        batches: Vec<Vec<INPUT>>,
    }

    impl InputSink for MockSink {
        fn send(&mut self, inputs: &[INPUT]) {
            self.batches.push(inputs.to_vec());
        }
    }

    #[test]
    fn test_win_input_press_key_sends_atomic_down_and_up() {
        let cases = [
            (KeyName::Left, VK_LEFT),
            (KeyName::Right, VK_RIGHT),
            (KeyName::Up, VK_UP),
            (KeyName::Down, VK_DOWN),
            (KeyName::Esc, VK_ESCAPE),
        ];

        for (key_name, expected_vk) in cases {
            let mut ctrl = WindowsSendInputController::with_sink(MockSink::default());
            ctrl.press_key(key_name);
            let batches = &ctrl.sink().batches;
            assert_eq!(batches.len(), 1);
            assert_eq!(batches[0].len(), 2);
            // SAFETY: Both entries were constructed as keyboard inputs.
            unsafe {
                assert_eq!(batches[0][0].r#type, INPUT_KEYBOARD);
                assert_eq!(batches[0][0].Anonymous.ki.wVk, expected_vk);
                assert_eq!(batches[0][0].Anonymous.ki.dwFlags, 0);
                assert_eq!(batches[0][1].r#type, INPUT_KEYBOARD);
                assert_eq!(batches[0][1].Anonymous.ki.wVk, expected_vk);
                assert_eq!(batches[0][1].Anonymous.ki.dwFlags, KEYEVENTF_KEYUP);
            }
        }
    }

    #[test]
    fn test_scroll_delta_sign_and_unit_matches_win_input() {
        let cfg = AppConfig {
            smoothing_alpha: 1.0,
            deadzone: 0.04,
            sensitivity: 18.0,
            ..default_config()
        };

        let mut pinch_up_eng = PinchGestureEngine::new(cfg.clone());
        pinch_up_eng.update(
            Some(&make_pinch_hand(0.70, 0.20, false, 0.5, 0.5, 1.0)),
            0.0,
        );
        let pinch_up = pinch_up_eng.update(
            Some(&make_pinch_hand(0.70, 0.85, false, 0.5, 0.5, 1.0)),
            0.1,
        );

        let mut pinch_down_eng = PinchGestureEngine::new(cfg);
        pinch_down_eng.update(
            Some(&make_pinch_hand(0.20, 0.70, false, 0.5, 0.5, 1.0)),
            0.0,
        );
        let pinch_down = pinch_down_eng.update(
            Some(&make_pinch_hand(0.85, 0.70, false, 0.5, 0.5, 1.0)),
            0.1,
        );

        assert_eq!(pinch_up.locked_direction, Some(1));
        assert!(pinch_up.scroll_delta > 0.0);
        assert_eq!(pinch_down.locked_direction, Some(-1));
        assert!(pinch_down.scroll_delta < 0.0);

        let mut ctrl = WindowsSendInputController::with_sink(MockSink::default());
        ctrl.scroll(1.0);
        ctrl.scroll(-1.0);

        let batches = &ctrl.sink().batches;
        assert_eq!(batches.len(), 2);
        // SAFETY: Both entries were constructed as mouse wheel inputs.
        unsafe {
            assert_eq!(batches[0][0].r#type, INPUT_MOUSE);
            assert_eq!(batches[0][0].Anonymous.mi.dwFlags, MOUSEEVENTF_WHEEL);
            assert_eq!(batches[0][0].Anonymous.mi.mouseData, WHEEL_DELTA as u32);
            assert_eq!(batches[1][0].r#type, INPUT_MOUSE);
            assert_eq!(batches[1][0].Anonymous.mi.dwFlags, MOUSEEVENTF_WHEEL);
            assert_eq!(batches[1][0].Anonymous.mi.mouseData, (-WHEEL_DELTA) as u32);
            assert_eq!(batches[1][0].Anonymous.mi.mouseData, 0xFFFF_FF88);
        }
    }

    #[test]
    fn test_scroll_fractional_accumulator() {
        let mut ctrl = WindowsSendInputController::with_sink(MockSink::default());
        // +0.6 * 120 = 72 -> emits 72? Wait: 72 >= 1 so 72 emits immediately!
        // Let's test sub-unit (< 1/120) AND multi-step remainder accumulation:
        // 0.005 * 120 = 0.6 units -> no SendInput yet
        // + 0.005 * 120 = 1.2 units -> emits 1 unit, keeps 0.2 remainder
        // + 0.007 * 120 = 0.84 + 0.2 = 1.04 units -> emits 1 unit, keeps 0.04 remainder
        ctrl.scroll(0.005);
        assert_eq!(ctrl.sink().batches.len(), 0);
        ctrl.scroll(0.005);
        assert_eq!(ctrl.sink().batches.len(), 1);
        ctrl.scroll(0.007);
        assert_eq!(ctrl.sink().batches.len(), 2);

        // SAFETY: Entries were constructed as mouse wheel inputs.
        unsafe {
            assert_eq!(ctrl.sink().batches[0][0].Anonymous.mi.mouseData, 1);
            assert_eq!(ctrl.sink().batches[1][0].Anonymous.mi.mouseData, 1);
        }
    }

    #[test]
    fn test_navigate_sends_atomic_alt_arrow_sequence() {
        let mut ctrl = WindowsSendInputController::with_sink(MockSink::default());
        ctrl.navigate(NavigateDirection::Back);
        ctrl.navigate(NavigateDirection::Forward);

        let batches = &ctrl.sink().batches;
        assert_eq!(batches.len(), 2);
        assert_eq!(batches[0].len(), 4);
        assert_eq!(batches[1].len(), 4);

        // SAFETY: All entries were constructed as keyboard inputs.
        unsafe {
            let seq_back: Vec<(u32, u16, u32)> = batches[0]
                .iter()
                .map(|i| (i.r#type, i.Anonymous.ki.wVk, i.Anonymous.ki.dwFlags))
                .collect();
            assert_eq!(
                seq_back,
                vec![
                    (INPUT_KEYBOARD, VK_MENU, 0),
                    (INPUT_KEYBOARD, VK_LEFT, 0),
                    (INPUT_KEYBOARD, VK_LEFT, KEYEVENTF_KEYUP),
                    (INPUT_KEYBOARD, VK_MENU, KEYEVENTF_KEYUP),
                ]
            );

            let seq_fwd: Vec<(u32, u16, u32)> = batches[1]
                .iter()
                .map(|i| (i.r#type, i.Anonymous.ki.wVk, i.Anonymous.ki.dwFlags))
                .collect();
            assert_eq!(
                seq_fwd,
                vec![
                    (INPUT_KEYBOARD, VK_MENU, 0),
                    (INPUT_KEYBOARD, VK_RIGHT, 0),
                    (INPUT_KEYBOARD, VK_RIGHT, KEYEVENTF_KEYUP),
                    (INPUT_KEYBOARD, VK_MENU, KEYEVENTF_KEYUP),
                ]
            );
        }
    }
}
