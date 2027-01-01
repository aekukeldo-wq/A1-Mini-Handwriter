#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
A1 Mini Handwriter v3.2 - Native Desktop Entry Point.
Uses pywebview (Edge WebView2 on Windows) with custom icon.ico
and a stable %LOCALAPPDATA% path so localStorage NEVER resets
across restarts or .exe updates.
"""

import os
import pathlib
import shutil
import subprocess
import sys
import webbrowser


APP_NAME = "A1 Mini Handwriter v3.2"


def resource_path(*parts: str) -> str:
    """Resolve asset paths both from source and inside a PyInstaller .exe."""
    base = getattr(sys, "_MEIPASS", os.path.dirname(os.path.abspath(__file__)))
    return os.path.join(base, *parts)


def get_app_data_dir() -> str:
    """Return a fixed per-user data directory that survives .exe updates."""
    if sys.platform.startswith("win"):
        root = os.environ.get("LOCALAPPDATA") or os.path.expanduser("~")
    else:
        root = os.environ.get("XDG_DATA_HOME") or os.path.join(os.path.expanduser("~"), ".local", "share")
    path = os.path.join(root, "A1MiniHandwriter")
    os.makedirs(path, exist_ok=True)
    return path


def get_stable_html_path(bundled_html: str) -> str:
    """
    Copy ui/app.html into a fixed path so the file:// origin does NOT change
    when PyInstaller unpacks into a random Temp\\_MEIxxxxx folder.
    """
    stable_ui_dir = os.path.join(get_app_data_dir(), "ui")
    os.makedirs(stable_ui_dir, exist_ok=True)
    stable_html = os.path.join(stable_ui_dir, "app.html")
    try:
        shutil.copyfile(bundled_html, stable_html)
        return stable_html
    except OSError:
        return bundled_html


def set_windows_app_id() -> None:
    """Ensure Windows taskbar uses our custom .ico instead of the generic Python icon."""
    if sys.platform.startswith("win"):
        try:
            import ctypes
            ctypes.windll.shell32.SetCurrentProcessExplicitAppUserModelID("A1Mini.Handwriter.Studio.32")
        except Exception:
            pass


def launch_fallback(url: str) -> None:
    candidates = [
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
    ]
    browser = next((p for p in candidates if os.path.exists(p)), None)
    if not browser:
        for cmd in ("msedge", "chrome", "google-chrome", "chromium"):
            found = shutil.which(cmd)
            if found:
                browser = found
                break
    if browser:
        subprocess.Popen(
            [browser, f"--app={url}", "--window-size=1360,840"],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
    else:
        webbrowser.open(url)


def main() -> None:
    set_windows_app_id()
    bundled_html = resource_path("ui", "app.html")
    icon_path = resource_path("assets", "icon.ico")

    if not os.path.exists(bundled_html):
        raise FileNotFoundError(f"UI file not found: {bundled_html}")

    html_path = get_stable_html_path(bundled_html)
    storage_dir = os.path.join(get_app_data_dir(), "webview")
    os.makedirs(storage_dir, exist_ok=True)
    url = pathlib.Path(html_path).resolve().as_uri()

    try:
        import webview  # type: ignore

        webview.create_window(
            APP_NAME,
            url=url,
            width=1360,
            height=840,
            min_size=(1020, 660),
            resizable=True,
            text_select=True,
        )
        webview.start(
            gui="edgechromium" if sys.platform.startswith("win") else None,
            icon=icon_path if os.path.exists(icon_path) else None,
            private_mode=False,
            storage_path=storage_dir,
        )
    except ImportError:
        launch_fallback(url)


if __name__ == "__main__":
    main()
