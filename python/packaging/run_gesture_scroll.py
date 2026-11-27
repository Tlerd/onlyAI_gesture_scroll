"""Entry script for the PyInstaller build (see packaging/build.ps1)."""

from gesture_scroll.app import main

if __name__ == "__main__":
    raise SystemExit(main())
