<div align="center">

<img src="assets/logo.png" alt="RustyTwinkles logo" width="96" height="96" />

<h1>RustyTwinkles</h1>

<p>
  <strong>Native Rust brightness &amp; contrast tray controller for Windows 10/11.</strong><br />
  Permanently fixes missing laptop displays and external DDC/CI dropouts in a single ~3.5 MB portable <code>.exe</code>.
</p>

<p>
  <a href="https://github.com/SalihEfeTosunBayraktar/RustyTwinkles/releases/latest"><img src="https://img.shields.io/badge/release-v0.1.14-4CC2FF?style=flat-square" alt="Release v0.1.14" /></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-0067C0?style=flat-square" alt="Windows 10 / 11" />
  <img src="https://img.shields.io/badge/size-~3.5%20MB-2ea043?style=flat-square" alt="Size ~3.5 MB" />
  <img src="https://img.shields.io/badge/built%20with-Rust-dea584?style=flat-square" alt="Built with Rust" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-8b949e?style=flat-square" alt="MIT License" /></a>
  <a href="https://rustyard.store/apps/twinkle-rs/"><img src="https://rustyard.store/badge.svg" alt="Listed on Rustyard"></a>
</p>

<p>
  <strong>English</strong> &middot; <a href="README.tr.md">Türkçe</a>
</p>

<p>
  <a href="https://github.com/SalihEfeTosunBayraktar/RustyTwinkles/releases/latest">
    <img src="https://img.shields.io/badge/Download-RustyTwinkles.exe%20(v0.1.14)-0067C0?style=for-the-badge" alt="Download RustyTwinkles.exe (v0.1.14)" />
  </a>
</p>

</div>

<p align="center">
  A native Rust rewrite of <a href="https://github.com/xanderfrangos/twinkle-tray">Twinkle Tray</a> by Xander Frangos. See <a href="NOTICE.md">NOTICE</a>.
</p>

---

## Star History

<p align="center">
  <a href="https://star-history.com/#SalihEfeTosunBayraktar/RustyTwinkles&Date">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=SalihEfeTosunBayraktar/RustyTwinkles&type=Date&theme=dark" />
      <img src="https://api.star-history.com/svg?repos=SalihEfeTosunBayraktar/RustyTwinkles&type=Date" alt="Star history chart" width="600" />
    </picture>
  </a>
</p>

---

## Screenshots

<table align="center">
  <tr>
    <td align="center" valign="top" width="50%">
      <img src="assets/gallery/main-dark.png" alt="Main Panel (Dark)" width="380" /><br />
      <sub><strong>Main Panel (Dark)</strong> &mdash; Dual WMI + DDC/CI displays</sub>
    </td>
    <td align="center" valign="top" width="50%">
      <img src="assets/gallery/main-light.png" alt="Light Theme" width="380" /><br />
      <sub><strong>Light Theme</strong> &mdash; Native Windows 11 Light / Dark / System</sub>
    </td>
  </tr>
  <tr>
    <td align="center" valign="top" width="50%">
      <img src="assets/gallery/contrast-dark.png" alt="Expandable DDC/CI Contrast" width="380" /><br />
      <sub><strong>Expandable DDC/CI Contrast</strong> &mdash; Per-monitor VCP 0x12 &amp; tooltips</sub>
    </td>
    <td align="center" valign="top" width="50%">
      <img src="assets/gallery/settings-dark.png" alt="Settings window" width="380" /><br />
      <sub><strong>Settings Window</strong> &mdash; Windows 11 style categories: General, Schedule, Presets, App profiles, Idle dimming</sub>
    </td>
  </tr>
  <tr>
    <td align="center" valign="top" width="50%">
      <img src="assets/gallery/tray-menu.png" alt="Tray menu" width="380" /><br />
      <sub><strong>Tray Menu</strong> &mdash; Follows the theme, presets in their own colors</sub>
    </td>
    <td align="center" valign="top" width="50%">
      <img src="assets/gallery/tray-icons.png" alt="Tray icon choices" width="380" /><br />
      <sub><strong>Tray Icon</strong> &mdash; Pick one of eight, drawn to match the taskbar</sub>
    </td>
  </tr>
  <tr>
    <td align="center" valign="top" width="50%">
      <img src="assets/gallery/power-switch.png" alt="Screen power switch" width="380" /><br />
      <sub><strong>Screen Power Switch</strong> &mdash; Click an external monitor's icon to turn it off or on</sub>
    </td>
    <td align="center" valign="top" width="50%">
      <img src="assets/gallery/bug-report.png" alt="Bug report" width="380" /><br />
      <sub><strong>Bug Report</strong> &mdash; Shows what goes into the file before it is created</sub>
    </td>
  </tr>
</table>

---

## Why `RustyTwinkles`?

Most Windows brightness tools break on hybrid laptop + external monitor setups: the built-in laptop panel disappears from the list, or external DDC/CI monitors stop responding after sleep or dock reconnects. `RustyTwinkles` is built from scratch in pure Rust + Win32 to solve both reliably:

- **Internal laptop panels (WMI + LCD IOCTL):** Normalizes `DisplayConfig` paths and `WmiMonitorBrightness.InstanceName` IDs, uses strict `VT_I4`/`VT_UI1` COM automation types for `WmiSetBrightness`, keeps unmatched active panels controllable, and falls back to `\\.\LCD` IOCTL.
- **External monitors (DDC/CI):** Opens fresh RAII-guarded `PHYSICAL_MONITOR` handles per call (never caching stale handles across sleep), retries transient I2C errors with exponential backoff and rate limiting, and auto-recovers on `WM_DISPLAYCHANGE`, `WM_POWERBROADCAST`, and `WM_DEVICECHANGE`.

| Feature | Twinkle Tray (Electron) | `RustyTwinkles` (Native Rust) |
| :--- | :--- | :--- |
| **Memory / Footprint** | ~150 MB RAM &middot; ~200 MB install | **~19 MB RAM &middot; ~3.5 MB single `.exe`** |
| **UI Rendering** | Electron / Chromium | **Win32 + Direct2D1 + DirectWrite** |
| **Laptop WMI Detection** | Can miss panels on ID mismatch | **Normalized DisplayConfig + WMI + `\\.\LCD` fallback** |
| **DDC/CI Wake / Hotplug** | Stale handles after sleep/reconnect | **Fresh RAII handles + backoff retry + live watcher** |
| **Contrast Control** | Global / limited | **Expandable per-monitor DDC/CI contrast (`0x12`)** |
| **Tray Scroll** | Basic global scroll | **Lock-free hook, middle-click cycle, `Ctrl+1..9 + Scroll` (key can be changed)** |
| **Time-of-Day Schedules** | Yes | **Direct `HH:MM` + `%` rules (never fights manual edits)** |

Also in the Settings window: sunrise/sunset schedule entries with a smooth transition, named brightness + contrast presets (panel and tray menu), per-app brightness rules (optionally only while full screen), idle dimming and a choice of eight tray icons.

**Screen power switch:** the icon next to an external monitor's name turns that screen off and on over DDC/CI (VCP `0xD6`). The only display that is on cannot be switched off, and whatever the app switched off is switched back on when it exits. Not every monitor supports this, and some stop listening once they are off: the monitor's own power button always works.

**Bug report:** if something doesn't work, choose **Settings > General > Bug report** and attach the `.txt` file it creates to your [issue](https://github.com/SalihEfeTosunBayraktar/RustyTwinkles/issues). It holds the app and Windows versions, your monitors and their replies, and recent events with error codes. It leaves out your name, serial numbers, location and app names, and the app never sends it on its own.

---

## Controls & Shortcuts

| Input | Action |
| :--- | :--- |
| **Left-click tray icon** | Open or close the brightness flyout |
| **Right-click tray icon** | Context menu (Open, Refresh, Link/Unlink, Presets, Settings, Exit) |
| **Middle-click tray icon** | Cycle scroll target (`All Displays -> Monitor 1 -> Monitor 2 -> ...`) |
| **Scroll over tray icon** | Step brightness of the active target without opening the flyout |
| **`Ctrl + 1..9` + Scroll over tray icon** | Step only that monitor, regardless of link mode. The key can be changed to `Shift` or `Alt` in Settings > General |
| **Keyboard (`Tab`, Arrows, `Esc`)** | Full keyboard navigation across sliders, buttons, and schedule inputs |
| **Click an external monitor's icon** | Switch that screen off or on (DDC/CI monitors only) |

---

## Quick Start

1. Download **`RustyTwinkles.exe`** from the [Latest Release](https://github.com/SalihEfeTosunBayraktar/RustyTwinkles/releases/latest).
2. Run it from any folder &mdash; no installer, runtime, or external DLLs required.
3. Optional: enable **Start automatically with Windows** inside Settings (`HKCU\...\Run`). Settings persist in `%APPDATA%\RustyTwinkles\settings.json`.
   Upgrading from `twinkle-rs`: settings and the autostart entry are migrated automatically on first start (the old folder is left untouched).
4. Optional CLI hardware probe:

```powershell
.\RustyTwinkles.exe --probe
```

---

## Build from Source

Requires Windows 10/11 and Rust (MSVC toolchain):

```powershell
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
```

Output binary: `target\release\RustyTwinkles.exe`

---

## Architecture

```text
src/
  model/     # Domain types (MonitorInfo, BrightnessLevel, UserSettings, AppError)
  config/    # Embedded TOML defaults + optional disk overrides (app, theme, EN/TR locales)
  ports.rs   # Dependency-injected traits (DisplayBackend, SettingsRepository, AutostartGateway, Clock)
  backend/   # Win32 DisplayConfig, COM WMI, LCD IOCTL, DXVA2 DDC/CI, power/hotplug watcher
  diagnostics/ # Bug report file: recent events, monitor replies, removal of personal data
  service/   # BrightnessCoordinator, TimeOfDayScheduler, WindowsAutostartGateway, FileSettingsRepository
  ui/        # Win32 flyout, Direct2D1/DirectWrite renderer, Fluent icons, tray wheel hook, async worker
```

## Credits

- [Twinkle Tray](https://github.com/xanderfrangos/twinkle-tray) by Xander Frangos (MIT). The idea and the user-facing behaviour of RustyTwinkles come from this project. If you like it, please star the original.
- Preset glyphs are from [Fluent UI System Icons](https://github.com/microsoft/fluentui-system-icons) by Microsoft (MIT).

## License

Licensed under the [MIT License](LICENSE).
