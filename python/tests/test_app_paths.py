from __future__ import annotations

import sys
from pathlib import Path

import pytest

from gesture_scroll.app import app_base_dir


def test_base_dir_is_cwd_when_running_from_source(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    monkeypatch.delattr(sys, "frozen", raising=False)
    monkeypatch.chdir(tmp_path)
    assert app_base_dir() == tmp_path


def test_base_dir_is_exe_folder_when_frozen(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    # A PyInstaller exe may be started from a shortcut with another working
    # folder; config.json and models/ must still be found next to the exe.
    exe = tmp_path / "gesture-scroll" / "gesture-scroll.exe"
    monkeypatch.setattr(sys, "frozen", True, raising=False)
    monkeypatch.setattr(sys, "executable", str(exe))
    monkeypatch.chdir(tmp_path)
    assert app_base_dir() == exe.parent
