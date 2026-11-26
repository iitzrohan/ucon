//! GameSir controller family drivers.

pub mod cyclone2;

use crate::driver::DriverRegistry;

pub fn register_all(registry: &mut DriverRegistry) {
    registry.register(cyclone2::Cyclone2Driver);
}
