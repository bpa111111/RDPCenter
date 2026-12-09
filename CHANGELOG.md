# Changelog

All notable changes to **RDP Center** will be documented in this file.

## [0.2.0] - 2026-12-09

### Added
- **Windows 11 Fluent / WinUI 3 Tray Popup Menu** (`src/tray_menu.rs`):
  - Native Windows 11 Desktop Acrylic backdrop (`DWMWA_SYSTEMBACKDROP_TYPE` = `DWMSBT_TRANSIENTWINDOW`) with calibrated Quick Settings-level milky tint overlay, DWM rounded corners (`DWMWCP_ROUND`), native drop shadow, and Windows 10 `SetWindowCompositionAttribute` fallback.
  - Light / Dark / System theme synchronization synced with app settings and Windows personalization.
  - Crisp `Segoe UI Variable Text` (Windows 11, fallback `Segoe UI`) with polarity-matched ClearType subpixel rendering (`CLEARTYPE_QUALITY`), per-window DPI scaling (`GetDpiForWindow`), and anti-aliased premultiplied BGRA rounded hover/pressed pills.
  - Protocol badges (`RDP`, `SSH`, `WEB`) paired with right-aligned host/IP addresses.
  - Quick Remote launcher list (up to 15 items, dynamically trimmed to fit the monitor work area height, with a `+N more in RDP Center` shortcut).
  - Keyboard navigation (`Up`, `Down`, `Enter`, `Space`, `Esc`) and click-outside dismissal (`WA_INACTIVE`).
- **MIT License** (`LICENSE`).

### Changed
- Replaced the classic Win32 `TrackPopupMenuEx` system tray context menu with the custom Fluent popup in `src/tray.rs`.
- Synced `ThemeMode` updates from `src/main.rs` (`LauncherApp::create` and `Msg::ToggleTheme`) to the tray popup menu.

## [0.1.0] - 2026-11-23

### Added
- Initial release of **RDP Center** — a native Windows 10/11 IT Asset & Remote Launcher built with Rust and WinUI 3 (`windows-reactor`).
- Multi-token fuzzy search (English & Thai) with highlighted matches.
- Instant launch for **RDP** (`mstsc.exe`), **SSH** (`wt.exe` / `ssh.exe`), and **Web Admin** (`ShellExecuteW`).
- Live concurrent TCP online status probes (`3389`, `22`, `80`/`443`, or custom ports) with latency readout (ms).
- Drag-and-drop and folder `.rdp` importer with deduplication, UTF-16/UTF-8 parsing, and `server port:i:` extraction.
- System / Light / Dark themes (Windows 11 Mica), adaptive monochrome tray icon, Quick Remote tray actions, and Windows startup options.
- Persistent JSON config (`assets.json` and `settings.json`) under `%APPDATA%\RDPCenter\`.
