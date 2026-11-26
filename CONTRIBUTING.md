# Contributing to ucon

Contributions are welcome—especially new controller drivers, Windows/Linux hardware verification, and UI improvements.

## Architecture Overview

`ucon` separates OS transports, controller protocol drivers, the multi-device manager, and frontends cleanly:

- `crates/ucon-core/src/transport/` — Native HID backends (`macos_iohid`, `windows_hid`, `linux_hidraw`, `nusb_hid`)
- `crates/ucon-core/src/driver.rs` — `ControllerDriver` & `ActiveController` traits + capability flags
- `crates/ucon-core/src/devices/` — Per-vendor / per-model drivers (`gamesir/cyclone2`, `sony/ds4`, `sony/dualsense`, `generic`)
- `crates/ucon-core/src/manager.rs` — Multi-controller `DeviceManager` with per-instance `DeviceId` & hot-plug
- `crates/ucon-bridge/` — Local HTTP + 60 Hz WebSocket bridge
- `crates/ucon-cli/` — `ucon` CLI
- `crates/ucon-desktop/` — Native WebView app (`tao` + `wry`)
- `web/` — React + TypeScript + Tailwind UI

## Adding a New Controller Driver

1. Create a driver module under `crates/ucon-core/src/devices/<vendor>/<model>.rs` implementing `ControllerDriver` and `ActiveController`.
2. Populate accurate `ControllerCapabilities` (`profiles`, `lighting`, `rumble`, `gyro`, `macros`, `calibration`, `firmware_update`, `back_buttons_telemetry`) so the UI automatically adapts.
3. Register the driver in `default_registry()` inside `crates/ucon-core/src/devices/mod.rs`.
4. Add unit tests for packet parsing/serialization in your driver module.
5. Optionally add hardware button combos to `web/src/views/ShortcutsView.tsx`.

## Local Development & Verification

```bash
# Build & type-check the web UI
cd web && npm ci && npm run build && cd ..

# Run Rust linter & tests
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Run the live bridge + UI
cargo run -p ucon-cli -- serve --open
```

## Legal & Binary Hygiene

- **Never commit proprietary vendor binaries, firmware `.ufw` dumps, or extracted SDK blobs.**
- Clean-room protocol implementations and reverse-engineered packet structures only.
- Keep commits focused and include what hardware/OS/mode you tested on in your pull request description.
