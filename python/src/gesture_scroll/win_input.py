from __future__ import annotations

import ctypes
import sys
from ctypes import wintypes
from typing import Literal, Protocol

WHEEL_DELTA = 120
INPUT_MOUSE = 0
INPUT_KEYBOARD = 1
MOUSEEVENTF_WHEEL = 0x0800
KEYEVENTF_KEYUP = 0x0002
VK_MENU = 0x12
VK_ESCAPE = 0x1B
VK_LEFT = 0x25
VK_UP = 0x26
VK_RIGHT = 0x27
VK_DOWN = 0x28

KeyName = Literal["left", "right", "up", "down", "esc"]

_KEY_VK_MAP: dict[KeyName, int] = {
    "left": VK_LEFT,
    "right": VK_RIGHT,
    "up": VK_UP,
    "down": VK_DOWN,
    "esc": VK_ESCAPE,
}

_ULONG_PTR = (
    ctypes.c_uint64 if ctypes.sizeof(ctypes.c_void_p) == 8 else ctypes.c_uint32
)


class MOUSEINPUT(ctypes.Structure):
    _fields_ = [
        ("dx", wintypes.LONG),
        ("dy", wintypes.LONG),
        ("mouseData", wintypes.DWORD),
        ("dwFlags", wintypes.DWORD),
        ("time", wintypes.DWORD),
        ("dwExtraInfo", _ULONG_PTR),
    ]


class KEYBDINPUT(ctypes.Structure):
    _fields_ = [
        ("wVk", wintypes.WORD),
        ("wScan", wintypes.WORD),
        ("dwFlags", wintypes.DWORD),
        ("time", wintypes.DWORD),
        ("dwExtraInfo", _ULONG_PTR),
    ]


class HARDWAREINPUT(ctypes.Structure):
    _fields_ = [
        ("uMsg", wintypes.DWORD),
        ("wParamL", wintypes.WORD),
        ("wParamH", wintypes.WORD),
    ]


class _INPUT_UNION(ctypes.Union):
    _fields_ = [
        ("mi", MOUSEINPUT),
        ("ki", KEYBDINPUT),
        ("hi", HARDWAREINPUT),
    ]


class INPUT(ctypes.Structure):
    _fields_ = [
        ("type", wintypes.DWORD),
        ("union", _INPUT_UNION),
    ]


class InputController(Protocol):
    """Abstract OS input injector for scrolling and browser navigation."""

    def scroll(self, delta: float) -> None:
        """Scroll vertically by delta wheel notches (+ up, - down)."""

    def navigate(self, direction: Literal["back", "forward"]) -> None:
        """Trigger browser history navigation back or forward."""

    def press_key(self, key: KeyName) -> None:
        """Send a single key press and release event."""


def _make_key_input(vk_code: int, key_up: bool = False) -> INPUT:
    flags = KEYEVENTF_KEYUP if key_up else 0
    return INPUT(
        type=INPUT_KEYBOARD,
        union=_INPUT_UNION(
            ki=KEYBDINPUT(
                wVk=vk_code,
                wScan=0,
                dwFlags=flags,
                time=0,
                dwExtraInfo=0,
            )
        ),
    )


class WindowsSendInputController:
    """Windows SendInput-based controller avoiding pyautogui fail-safe corners."""

    def __init__(self) -> None:
        if sys.platform != "win32":
            raise RuntimeError(
                "WindowsSendInputController is only supported on Windows."
            )
        self._user32 = ctypes.windll.user32
        self._scroll_accumulator = 0.0

    def _send(self, inputs: ctypes.Array[INPUT]) -> None:
        self._user32.SendInput(len(inputs), inputs, ctypes.sizeof(INPUT))

    def scroll(self, delta: float) -> None:
        """Accumulate fractional wheel notches and send MOUSEEVENTF_WHEEL."""
        self._scroll_accumulator += delta * WHEEL_DELTA
        wheel_units = int(self._scroll_accumulator)
        if wheel_units == 0:
            return
        self._scroll_accumulator -= wheel_units

        mouse_data = wheel_units & 0xFFFFFFFF
        event = INPUT(
            type=INPUT_MOUSE,
            union=_INPUT_UNION(
                mi=MOUSEINPUT(
                    dx=0,
                    dy=0,
                    mouseData=mouse_data,
                    dwFlags=MOUSEEVENTF_WHEEL,
                    time=0,
                    dwExtraInfo=0,
                )
            ),
        )
        array_type = INPUT * 1
        self._send(array_type(event))

    def navigate(self, direction: Literal["back", "forward"]) -> None:
        """Send an atomic Alt+Left or Alt+Right key sequence via SendInput."""
        vk_dir = VK_LEFT if direction == "back" else VK_RIGHT
        array_type = INPUT * 4
        events = array_type(
            _make_key_input(VK_MENU, key_up=False),
            _make_key_input(vk_dir, key_up=False),
            _make_key_input(vk_dir, key_up=True),
            _make_key_input(VK_MENU, key_up=True),
        )
        self._send(events)

    def press_key(self, key: KeyName) -> None:
        """Send an atomic key down + key up sequence via SendInput."""
        vk_code = _KEY_VK_MAP.get(key)
        if vk_code is None:
            raise ValueError(f"Unsupported key: {key!r}")
        array_type = INPUT * 2
        events = array_type(
            _make_key_input(vk_code, key_up=False),
            _make_key_input(vk_code, key_up=True),
        )
        self._send(events)
