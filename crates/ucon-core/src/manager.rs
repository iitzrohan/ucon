//! Multi-controller session manager handling multiple simultaneous controllers
//! (both different models/vendors and multiple identical units) with hot-plug sync.

use crate::controller::ControllerError;
use crate::driver::{ActiveController, DriverRegistry};
use crate::transport::{DiscoveredDevice, TransportError, list_devices};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, Default)]
pub struct SyncDiff {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub devices: Vec<DiscoveredDevice>,
}

/// Manages any number of simultaneously connected controllers across all registered drivers.
pub struct DeviceManager {
    registry: DriverRegistry,
    sessions: Mutex<HashMap<String, Arc<dyn ActiveController>>>,
    discovered: Mutex<Vec<DiscoveredDevice>>,
    last_errors: Mutex<HashMap<String, String>>,
}

impl DeviceManager {
    pub fn new() -> Self {
        Self {
            registry: DriverRegistry::default(),
            sessions: Mutex::new(HashMap::new()),
            discovered: Mutex::new(Vec::new()),
            last_errors: Mutex::new(HashMap::new()),
        }
    }

    pub fn supported_controllers(&self) -> Vec<crate::driver::ControllerDescriptor> {
        self.registry.supported_controllers()
    }

    /// Re-scan USB & Bluetooth hardware, prune disconnected sessions, and auto-open
    /// every newly attached supported controller without disrupting existing sessions.
    pub fn sync(&self) -> Result<SyncDiff, TransportError> {
        let devices = list_devices()?;
        let present_ids: HashSet<String> = devices.iter().map(|d| d.id.clone()).collect();

        let mut removed = Vec::new();
        let mut to_open = Vec::new();

        {
            let mut sessions = self.sessions.lock().unwrap();
            let stale: Vec<String> = sessions
                .iter()
                .filter(|(id, ctrl)| !present_ids.contains(*id) || !ctrl.is_connected())
                .map(|(id, _)| id.clone())
                .collect();
            for id in stale {
                sessions.remove(&id);
                removed.push(id);
            }

            for dev in &devices {
                if dev.is_uboot || dev.is_idle_dongle || dev.driver_id.is_none() {
                    continue;
                }
                if !sessions.contains_key(&dev.id) {
                    to_open.push(dev.clone());
                }
            }
        }

        let mut added = Vec::new();
        for dev in to_open {
            match self.registry.open_device(&dev) {
                Ok(ctrl) => {
                    let id = dev.id.clone();
                    self.sessions.lock().unwrap().insert(id.clone(), ctrl);
                    self.last_errors.lock().unwrap().remove(&id);
                    added.push(id);
                }
                Err(e) => {
                    self.last_errors
                        .lock()
                        .unwrap()
                        .insert(dev.id.clone(), e.to_string());
                }
            }
        }

        *self.discovered.lock().unwrap() = devices.clone();

        Ok(SyncDiff {
            added,
            removed,
            devices,
        })
    }

    /// Open a specific discovered device by ID (or refresh and open it).
    pub fn open_by_id(&self, device_id: &str) -> Result<Arc<dyn ActiveController>, ControllerError> {
        if let Some(existing) = self.get(device_id)
            && existing.is_connected()
        {
            return Ok(existing);
        }
        let devices = list_devices()?;
        let target = devices
            .iter()
            .find(|d| d.id == device_id)
            .ok_or(ControllerError::Transport(TransportError::NotFound))?;
        let ctrl = self.registry.open_device(target)?;
        self.sessions
            .lock()
            .unwrap()
            .insert(device_id.to_string(), Arc::clone(&ctrl));
        *self.discovered.lock().unwrap() = devices;
        Ok(ctrl)
    }

    pub fn close(&self, device_id: &str) -> bool {
        self.sessions.lock().unwrap().remove(device_id).is_some()
    }

    pub fn close_all(&self) {
        self.sessions.lock().unwrap().clear();
    }

    pub fn take(&self, device_id: &str) -> Option<Arc<dyn ActiveController>> {
        self.sessions.lock().unwrap().remove(device_id)
    }

    pub fn get(&self, device_id: &str) -> Option<Arc<dyn ActiveController>> {
        let g = self.sessions.lock().unwrap();
        g.get(device_id)
            .filter(|c| c.is_connected())
            .cloned()
    }

    pub fn active_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self
            .sessions
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, c)| c.is_connected())
            .map(|(id, _)| id.clone())
            .collect();
        ids.sort();
        ids
    }

    pub fn active_sessions(&self) -> Vec<Arc<dyn ActiveController>> {
        let mut list: Vec<(String, Arc<dyn ActiveController>)> = self
            .sessions
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, c)| c.is_connected())
            .map(|(id, c)| (id.clone(), Arc::clone(c)))
            .collect();
        list.sort_by(|a, b| a.0.cmp(&b.0));
        list.into_iter().map(|(_, c)| c).collect()
    }

    pub fn discovered_devices(&self) -> Vec<DiscoveredDevice> {
        self.discovered.lock().unwrap().clone()
    }

    pub fn last_error_for(&self, device_id: &str) -> Option<String> {
        self.last_errors.lock().unwrap().get(device_id).cloned()
    }

    pub fn any_last_error(&self) -> Option<String> {
        self.last_errors.lock().unwrap().values().next().cloned()
    }
}

impl Default for DeviceManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Convenience helper for CLI commands: connect to a controller selected by
/// exact `DeviceId`, ID prefix, 1-based index (`"1"`, `"2"`), or first available when `None`.
pub fn connect_by_selector(
    selector: Option<&str>,
) -> Result<Arc<dyn ActiveController>, ControllerError> {
    let registry = DriverRegistry::default();
    let devices = list_devices()?;
    let candidates: Vec<DiscoveredDevice> = devices
        .into_iter()
        .filter(|d| !d.is_uboot && !d.is_idle_dongle && d.driver_id.is_some())
        .collect();

    if candidates.is_empty() {
        return Err(ControllerError::Transport(TransportError::NotFound));
    }

    if let Some(sel) = selector {
        let trimmed = sel.trim();
        if let Ok(idx) = trimmed.parse::<usize>()
            && idx >= 1
            && idx <= candidates.len()
        {
            return registry.open_device(&candidates[idx - 1]);
        }
        if let Some(dev) = candidates
            .iter()
            .find(|d| d.id == trimmed || d.id.starts_with(trimmed))
        {
            return registry.open_device(dev);
        }
        return Err(ControllerError::Unsupported(format!(
            "No connected controller matching selector `{trimmed}`"
        )));
    }

    // Prefer full-config drivers (profiles=true) before live-only drivers when no selector is specified.
    let mut ordered = candidates;
    ordered.sort_by_key(|d| {
        let has_profiles = d.capabilities.as_ref().is_some_and(|c| c.profiles);
        let has_rumble = d.capabilities.as_ref().is_some_and(|c| c.rumble);
        (!has_profiles, !has_rumble, d.id.clone())
    });

    let mut last_err: Option<ControllerError> = None;
    for dev in ordered {
        match registry.open_device(&dev) {
            Ok(ctrl) => return Ok(ctrl),
            Err(e) => last_err = Some(e),
        }
    }
    Err(last_err.unwrap_or(ControllerError::Transport(TransportError::NotFound)))
}
