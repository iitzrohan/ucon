//! `ucon-core` — Universal multi-controller core library (macOS, Windows, Linux).
//!
//! Architecture:
//! - [`driver`]: Plugin-style [`ActiveController`] & [`ControllerDriver`] traits and [`DriverRegistry`].
//! - [`manager`]: Multi-controller [`DeviceManager`] with per-instance `DeviceId`s and hot-plug sync.
//! - [`transport`]: Cross-platform HID layer (macOS `IOHIDManager`, Windows `hid.dll`, Linux `hidraw`, `nusb`).
//! - [`devices`]: Vendor drivers (`gamesir::cyclone2`, `sony::ds4`, `sony::dualsense`, `generic`).
//! - [`firmware`]: JieLi AC695X/BR23 UFW parser, CDN fetcher, and hardware-gated SPI NOR flasher.

pub mod devices;
pub mod driver;
pub mod firmware;
pub mod manager;
pub mod transport;

pub use devices::gamesir::cyclone2::{
    constants, controller, keycodes, lighting, profile, protocol, state,
};
pub use devices::generic::GenericGamepad;
pub use devices::sony::{ds4::Ds4Controller, dualsense::DualSenseController};

pub use controller::{ControllerError, Cyclone2, FullBackup};
pub use driver::{
    ActiveController, ConnectionBus, ControllerCapabilities, ControllerDescriptor,
    ControllerDriver, ControllerMode, ControllerVendor, DriverRegistry,
};
pub use lighting::{LightAnimation, LightFrame, LightPreset, LightProfile, Rgb};
pub use manager::{DeviceManager, SyncDiff, connect_by_selector};
pub use profile::{GameProfile, ProfileResetSection};
pub use protocol::FirmwareVersion;
pub use state::{ControllerState, Cyclone2State};
pub use transport::{DiscoveredDevice, HidTransport, TransportError, list_devices};
