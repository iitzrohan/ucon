//! Modular controller driver registry.
//!
//! Register new vendors/models here (e.g. `gamesir::tarantula_pro`, `eightbitdo::ultimate2`,
//! `sony::dualsense`) to make them automatically discoverable across CLI, bridge, and UI.

pub mod gamesir;
pub mod generic;
pub mod sony;

use crate::driver::DriverRegistry;

pub fn default_registry() -> DriverRegistry {
    let mut reg = DriverRegistry::new();
    gamesir::register_all(&mut reg);
    sony::register_all(&mut reg);
    generic::register_all(&mut reg);
    reg
}
