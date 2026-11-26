# ucon — Universal Controller

[![License: MIT](https://img.shields.io/badge/License-MIT-teal.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-2024%20Edition-orange.svg)](https://www.rust-lang.org/)
[![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue.svg)](#platform-support-status)

An open-source, cross-platform **universal controller studio**, **CLI (`ucon`)**, **local multi-device bridge (`ucon serve`)**, and **native desktop app (`ucon.app` / `ucon-desktop`)** built in **Rust + React**.

Built to bring full controller configuration, live telemetry, RGB customization, onboard macros, hardware shortcut guides, and safe firmware updates to **macOS, Linux, and Windows**—starting with deep **GameSir Cyclone 2** support alongside native **DualShock 4**, **DualSense**, and **generic HID gamepads**, including **multiple simultaneous controllers**.

![ucon Overview — GameSir Cyclone 2](docs/screenshots/overview.png)

<details>
<summary><strong>More Screenshots</strong> (Sticks &amp; Triggers, 5-Zone RGB Studio, Hardware Shortcuts)</summary>

| Sticks & Triggers | RGB & Power Studio |
| :---: | :---: |
| ![Sticks & Triggers](docs/screenshots/sticks.png) | ![RGB & Power](docs/screenshots/lighting.png) |

![Hardware Shortcuts](docs/screenshots/shortcuts.png)

</details>

---

## Highlights

- **Full GameSir Cyclone 2 Configuration (No Windows VM Needed):**
  - 4 onboard profiles + Shift layer, custom names, `250 / 500 / 1000 Hz` polling, D-Pad 4-way lock, ABXY swap, per-motor rumble controls & live test
  - Stick deadzones, anti-deadzones, radial/raw trajectory, 5-point response curves, Hall & Hair Trigger modes (`Rapid` / `Fixed`), live dual-stick radar
  - Full button remapping, Turbo (`8 / 12 / 20 Hz`), `L4` / `R4` back paddles, and onboard macro editor + live hardware macro recording
  - 6-axis Gyroscope & IMU live telemetry, 3D tilt preview, Gyro Aim & Tilt mapping
  - 5-zone RGB animation studio (4 custom slots + charging animation), live preview, Raise-to-Wake, and standby sleep presets
  - Per-section and full-profile factory reset matching official defaults, plus portable JSON backup & restore
- **Safe Native Firmware Inspection, Backup & Flashing (GameSir Cyclone 2):**
  - Inspects `.ufw` packages (CRC-16, chipkey, JLFS partition map), checks official GameSir CDN releases, backs up full 1 MB SPI NOR flash automatically before writing, protects `BTIF` / `VM` / `key_mac`, and verifies written flash via hardware CRC-16 readback
  - **Zero proprietary binaries in git:** the JieLi BR23 SRAM loader (`br23loader.bin`) is fetched on demand at runtime from a pinned commit and verified by exact byte size and MD5 checksum
- **Built-in Hardware Shortcuts Reference:** Searchable, controller-aware cheat sheet for onboard button combos (`M + ...`, mode LEDs, calibration, pairing)
- **Universal Multi-Controller Architecture:** Non-exclusive OS HID access on macOS (`IOHIDManager`), Windows (`hid.dll`), and Linux (`/dev/hidraw*`), plus direct USB (`nusb`)—supports multiple simultaneous controllers (same or different brands) with hot-plug switching

---

## Supported Controllers & Modes

| Controller / Mode | Bus | Live Sticks, Buttons, IMU | Rumble & LED | Onboard Profiles, Macros & FW |
| :--- | :--- | :---: | :---: | :---: |
| **GameSir Cyclone 2** (XInput / 2.4G / Android HID) | USB, 2.4G, Bluetooth | Yes | Yes (5-zone RGB) | Yes (FW via USB-C) |
| **GameSir Cyclone 2** (Blue DS4 mode) | USB & Bluetooth | Yes (non-exclusive) | Yes (Lightbar) | Hold `View + Menu` 2s for XInput |
| **Sony DualShock 4** (`054C:09CC` / `05C4`) | USB & Bluetooth | Yes (6-axis IMU) | Yes (Lightbar) | — |
| **Sony DualSense / Edge** (`054C:0CE6` / `0DF2`) | USB & Bluetooth | Yes (6-axis IMU) | Yes (Lightbar) | — |
| **8BitDo / Switch Pro / Xbox / Generic HID** | USB & Bluetooth | Yes | Planned | Planned |

---

## Platform Support Status

| Platform | Status | Notes |
| :--- | :--- | :--- |
| **macOS (Apple Silicon)** | **Hardware-verified** | Tested live on Cyclone 2 (USB XInput, USB DS4, profiles, 5-zone RGB, live IMU, BR23 flash backup & v3.5.6 firmware update) |
| **Windows (x86_64)** | **Preview (CI-built)** | Native Win32 `hid.dll` + `setupapi.dll` + `nusb` implemented and CI-compiled; community hardware testing welcome |
| **Linux (x86_64)** | **Preview (CI-built)** | Native `/dev/hidraw*` + `nusb` implemented and CI-compiled; requires udev permissions for `hidraw`/USB; community testing welcome |

---

## Quick Start

Download pre-built binaries from [**GitHub Releases**](https://github.com/iitzrohan/ucon/releases/latest), or expand your platform below to build from source.

| Platform | Pre-built Release | Run |
| :--- | :--- | :--- |
| **macOS** (Apple Silicon) | `ucon-macos-arm64.zip` | Unzip, run `xattr -cr ucon.app`, open `ucon.app` |
| **Windows** (x86_64) | `ucon-windows-x86_64.zip` | Unzip (keep `web/` next to exe), run `ucon-desktop.exe` |
| **Linux** (x86_64) | `ucon-linux-x86_64.tar.gz` | Extract, add udev rule below, run `./ucon-desktop` |

<details>
<summary><strong>macOS</strong> — Gatekeeper, firmware extraction &amp; build from source</summary>

- **Pre-built app:** Releases are ad-hoc signed (not Apple-notarized). If macOS warns on first launch, run `xattr -cr ucon.app` before opening.
- **Optional (`.ufw` auto-extraction):** `brew install p7zip`
- **Build from source** *(requires Rust + Node.js 20+)*:
  ```bash
  cd web && npm ci && cd ..
  ./scripts/bundle-macos.sh
  open ucon.app
  ```

</details>

<details>
<summary><strong>Windows</strong> — Pre-built &amp; build from source</summary>

- **Pre-built app:** Extract `ucon-windows-x86_64.zip` and keep the `web/` folder in the same directory as `ucon-desktop.exe` and `ucon.exe`. Uses native Win32 `hid.dll`—no Zadig driver swap needed for normal configuration/telemetry.
- **Optional (`.ufw` auto-extraction):** Install [7-Zip](https://www.7-zip.org/) and ensure `7z` is on `PATH`.
- **Build from source** *(requires Rust, Node.js 20+, and WebView2 runtime)*:
  ```powershell
  cd web; npm ci; npm run build; cd ..
  cargo build --release -p ucon-desktop -p ucon-cli
  .\target\release\ucon-desktop.exe
  ```

</details>

<details>
<summary><strong>Linux</strong> — udev permissions, WebKitGTK &amp; build from source</summary>

- **Grant non-root HID/USB access** *(save as `/etc/udev/rules.d/99-ucon.rules`, then reload &amp; replug)*:
  ```udev
  # GameSir (3537), Sony DS4/DualSense (054c), JieLi BR23 UBOOT (4c4a)
  SUBSYSTEM=="hidraw", ATTRS{idVendor}=="3537|054c", MODE="0660", TAG+="uaccess"
  SUBSYSTEM=="usb", ATTR{idVendor}=="3537|054c|4c4a", MODE="0660", TAG+="uaccess"
  ```
  ```bash
  sudo udevadm control --reload-rules && sudo udevadm trigger
  ```
- **Desktop runtime / build deps** *(Ubuntu/Debian)*:
  ```bash
  sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev p7zip-full
  ```
- **Build from source** *(requires Rust + Node.js 20+)*:
  ```bash
  cd web && npm ci && npm run build && cd ..
  cargo build --release -p ucon-desktop -p ucon-cli
  ./target/release/ucon-desktop
  ```

</details>

<details>
<summary><strong>Web UI &amp; CLI</strong> — Browser studio, WebHID, Cloudflare Workers &amp; CLI</summary>

- **Local Bridge + Browser UI** *(works in any browser across macOS, Windows, Linux)*:
  ```bash
  ucon serve --open
  ```
- **Direct Web UI / WebHID** *(Chrome/Edge on Windows &amp; Linux can connect over WebHID without the local bridge; preview mode works everywhere)*:
  ```bash
  cd web && npm ci
  npm run dev          # local Vite dev server
  npm run cf:deploy    # deploy static app + worker to Cloudflare Workers
  ```
- **Multi-Controller CLI:**
  ```bash
  ucon list                                     # list all connected controllers & IDs
  ucon info                                     # inspect active controller
  ucon --device 2 info                          # target a second controller by index or ID
  ucon --device 1 vibrate 180 180 --duration-ms 300
  ucon --device 1 monitor                       # live terminal telemetry stream
  ```

</details>

---

## Architecture

```text
ucon/
├── crates/
│   ├── ucon-core/
│   │   ├── src/driver.rs                 # ActiveController & ControllerDriver traits + DriverRegistry
│   │   ├── src/manager.rs                # Multi-controller DeviceManager (per-instance DeviceId + hot-plug)
│   │   ├── src/transport/
│   │   │   ├── mod.rs                    # Cross-OS unified discovery & exact-instance HID opener
│   │   │   ├── macos_iohid.m / .rs       # macOS non-exclusive IOHIDManager (USB/BT + kernel element reader)
│   │   │   ├── windows_hid.rs            # Windows native hid.dll + setupapi.dll (USB/BT, zero Zadig)
│   │   │   ├── linux_hidraw.rs           # Linux native /dev/hidraw* (USB/BT, zero libudev)
│   │   │   └── nusb_hid.rs               # Direct USB HID transport (wired XInput & 2.4G dongle)
│   │   ├── src/devices/
│   │   │   ├── gamesir/cyclone2/         # GameSir Cyclone 2 (profiles, curves, macros, gyro, 5-zone RGB)
│   │   │   ├── sony/ds4.rs               # Sony DualShock 4 & DS4-mode controllers (USB & BT)
│   │   │   ├── sony/dualsense.rs         # Sony DualSense & DualSense Edge (USB & BT)
│   │   │   └── generic.rs                # Universal HID Gamepad fallback
│   │   └── src/firmware/                 # Official CDN checker, .ufw verifier, JieLi BR23 UBOOT flasher
│   ├── ucon-bridge/                      # Axum HTTP + 60 Hz WebSocket multi-device daemon with hot-plug
│   ├── ucon-desktop/                     # Native desktop shell (tao + wry -> ucon.app / ucon-desktop.exe)
│   └── ucon-cli/                         # Multi-controller CLI (`ucon --device <id> ...`)
├── web/                                  # React + TypeScript + Tailwind UI + Cloudflare Worker
├── scripts/bundle-macos.sh               # Native macOS .app packager + generated AppIcon.icns
└── .github/workflows/build.yml           # macOS, Windows, Linux & Web CI + tagged GitHub Releases
```

Want to add support for another controller (8BitDo, Flydigi, Razer, other GameSir models)? See [CONTRIBUTING.md](CONTRIBUTING.md).

---

## Disclaimers & Acknowledgements

> **Firmware Flashing Risk:** Updating controller firmware over USB bootloaders carries inherent risk. Although `ucon` enforces 6 hardware safety checks (UBOOT inquiry, live chipkey match, live flash PID match, automatic 1 MB flash backup, protected upper flash region, and post-write CRC-16 verification), **firmware flashing is provided as-is—use at your own risk** and keep your automatic flash backup safe.

> **Independence & Trademarks:** `ucon` is an independent, unofficial open-source project and is **not affiliated with, endorsed by, or sponsored by** GameSir (Guangzhou Chicken Run Network Technology), Sony Interactive Entertainment, Nintendo, 8BitDo, Microsoft, or JieLi Technology. All product names, logos, and trademarks are the property of their respective owners.

### Acknowledgements
- JieLi BR23 USB UBOOT protocol documentation and runtime-fetched loader (`br23loader.bin`, verified by pinned commit and MD5) from [kagaimiq/jl-uboot-tool](https://github.com/kagaimiq/jl-uboot-tool) (MIT).
- Community GameSir protocol research and reverse-engineering efforts.

---

## License

Released under the [MIT License](LICENSE).
